//! What the interface shows, read from the files lume-index keeps (lume-launcher D4): one
//! binary index per system and its thumbnails. Systems without games are left out; Favorites and
//! Recent gather games of every system. Nothing here parses XML or decodes images.
//!
//! Two cards (second-card 2.3): each has its own files, and the rows of a system are the merge of
//! both ([`lume_index::merge`]). Card 1's files are mapped read-only. Card 2's are not: its indexes
//! are read into memory in one go ([`Card2Lists`]) and a cover is read when it is drawn, with no file
//! left open, so the card can be ejected or pulled out at any moment. With one card the rows are the
//! index's own and nothing is merged.

use std::borrow::Cow;
use std::collections::BTreeMap;
use std::io::{Read, Seek, SeekFrom};
use std::os::fd::AsRawFd;
use std::os::unix::fs::MetadataExt;
use std::path::{Path, PathBuf};
use std::sync::Arc;
use std::time::{Duration, Instant};

use lume_core::cardmark::Mark;
use lume_core::cardreq::{self, Slot2};
use lume_core::catalog::Catalog;
use lume_core::gameid::{Card, GameId};
use lume_core::options::{Layer, Options};
use lume_core::powerconf::PowerConf;
use lume_index::index::{Game, Index, FLAG_FAVORITE, FLAG_OPTIONS, NO_THUMB};
use lume_index::merge::{merge, Row};
use lume_index::thumbs::{self, Tile};

/// A read-only mapping of a whole file.
pub struct Mapped {
    ptr: *const u8,
    len: usize,
}

// SAFETY: a private read-only mapping with one owner, unmapped only when it is dropped: no thread
// writes to it, so it may be made in one thread and used in another (fast-boot 5.2)
unsafe impl Send for Mapped {}

impl Mapped {
    pub fn open(path: &Path) -> Option<Mapped> {
        let f = std::fs::File::open(path).ok()?;
        let len = f.metadata().ok()?.len() as usize;
        if len == 0 {
            return None;
        }
        let p = unsafe { libc::mmap(std::ptr::null_mut(), len, libc::PROT_READ, libc::MAP_PRIVATE, f.as_raw_fd(), 0) };
        (p != libc::MAP_FAILED).then_some(Mapped { ptr: p as *const u8, len })
    }

    pub fn bytes(&self) -> &[u8] {
        unsafe { std::slice::from_raw_parts(self.ptr, self.len) }
    }
}

impl Drop for Mapped {
    fn drop(&mut self) {
        unsafe { libc::munmap(self.ptr as *mut libc::c_void, self.len) };
    }
}

/// A cover as the interface draws it: [`thumbs::Slot`], with the pixels of card 2 owned.
pub struct Thumb<'a> {
    pub tile: Tile,
    /// size of the image inside the tile, centered
    pub content: (u16, u16),
    pub pixels: Cow<'a, [u8]>,
}

/// The thumbnails of a system on card 2, read one at a time.
#[derive(Debug, PartialEq, Eq)]
pub struct ThumbFile {
    path: PathBuf,
    tile: Tile,
    /// size and date when the index was read: another file has other covers in the same slots
    stamp: (u64, i64, i64),
}

fn stamp(f: &std::fs::File) -> Option<(u64, i64, i64)> {
    f.metadata().ok().map(|m| (m.len(), m.mtime(), m.mtime_nsec()))
}

impl ThumbFile {
    fn open(path: PathBuf) -> Option<ThumbFile> {
        let mut f = std::fs::File::open(&path).ok()?;
        let mut head = [0u8; thumbs::HEADER];
        f.read_exact(&mut head).ok()?;
        if &head[..8] != thumbs::MAGIC {
            return None;
        }
        let tile = Tile { w: u16::from_le_bytes([head[8], head[9]]), h: u16::from_le_bytes([head[10], head[11]]) };
        let stamp = stamp(&f)?;
        Some(ThumbFile { path, tile, stamp })
    }

    fn read(&self, slot: u32) -> Option<Thumb<'static>> {
        let mut f = std::fs::File::open(&self.path).ok()?;
        if stamp(&f)? != self.stamp {
            return None;
        }
        f.seek(SeekFrom::Start(thumbs::HEADER as u64 + slot as u64 * self.tile.slot_bytes() as u64)).ok()?;
        let mut size = [0u8; 4];
        f.read_exact(&mut size).ok()?;
        let mut pixels = vec![0u8; self.tile.pixel_bytes()];
        f.read_exact(&mut pixels).ok()?;
        let content = (u16::from_le_bytes([size[0], size[1]]).min(self.tile.w), u16::from_le_bytes([size[2], size[3]]).min(self.tile.h));
        Some(Thumb { tile: self.tile, content, pixels: pixels.into() })
    }
}

/// A cover of card 2 still to read.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct CoverJob {
    file: Arc<ThumbFile>,
    slot: u32,
}

impl CoverJob {
    pub fn read(&self) -> Option<Thumb<'static>> {
        self.file.read(self.slot)
    }
}

struct Card2List {
    id: String,
    index: Index,
    thumbs: Option<Arc<ThumbFile>>,
    /// the options of its games, for the screens: the card is not read while one is drawn
    options: BTreeMap<String, Layer>,
}

/// Which lists of card 2: the card and its mount, and the generation of its index.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Card2Key {
    mark: Option<Mark>,
    gen: u64,
}

impl Card2Key {
    /// The same card in the same mount, whatever its lists.
    pub fn same_card(&self, o: &Card2Key) -> bool {
        self.mark.is_some() && self.mark == o.mark
    }
}

/// The lists of the card in slot 2, whole in memory. Made off the interface's thread.
pub struct Card2Lists {
    root: PathBuf,
    key: Card2Key,
    lists: Vec<Card2List>,
    /// its power.conf, for the lines of its games
    power: PowerConf,
    /// when the reading began: what the launcher wrote since then is newer
    since: Instant,
}

impl std::fmt::Debug for Card2Lists {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("Card2Lists").field("key", &self.key).field("systems", &self.lists.len()).finish()
    }
}

/// The same card, mount and generation have the same lists.
impl PartialEq for Card2Lists {
    fn eq(&self, o: &Card2Lists) -> bool {
        self.key == o.key && self.root == o.root
    }
}

impl Eq for Card2Lists {}

impl Card2Lists {
    /// What [`Card2Lists::load`] would read now; None while card 2 is not ready. `service` is the
    /// folder of lume-card, `root` where card 2 is mounted: with no card nothing there is looked at.
    pub fn key_now(service: &Path, root: &Path) -> Option<Card2Key> {
        let c = cardreq::read_card2(service).filter(|c| c.slot == Slot2::Ready)?;
        Some(Card2Key { mark: c.mark, gen: lume_index::index::read_gen(&root.join("system/lume/cache/index/GEN")) })
    }

    /// None when card 2 is not ready, or left while it was read.
    pub fn load(service: &Path, root: &Path, catalog: &Catalog) -> Option<Card2Lists> {
        let since = Instant::now();
        let key = Card2Lists::key_now(service, root)?;
        let cache = root.join("system/lume/cache");
        let options = Options::new(root.join("system/lume"));
        let mut lists = Vec::new();
        for s in &catalog.systems {
            let Ok(index) = Index::read(&cache.join(format!("index/{}.bin", s.id))) else { continue };
            if !index.is_empty() {
                let thumbs = ThumbFile::open(cache.join(format!("thumbs/{}.bin", s.id)));
                lists.push(Card2List { id: s.id.clone(), index, thumbs: thumbs.map(Arc::new), options: options.games(&s.id) });
            }
        }
        let power = PowerConf::load(&root.join("system/lume/power.conf")).unwrap_or_default();
        // the generation may have moved on (the watcher sees that), the card may not
        (Card2Lists::key_now(service, root)?.mark == key.mark).then(|| Card2Lists { root: root.to_path_buf(), key, lists, power, since })
    }

    /// [`Card2Lists::load`], given up after `wait`: a card that fails may take seconds to answer, and
    /// the interface starts without it (the thread that follows card 2 brings it when it comes). With
    /// no card in use this is one look in RAM.
    pub fn load_within(service: &Path, root: &Path, catalog: &Catalog, wait: Duration) -> Option<Card2Lists> {
        cardreq::read_card2(service).filter(|c| c.slot == Slot2::Ready)?;
        let (tx, rx) = std::sync::mpsc::channel();
        let (service, root, catalog) = (service.to_path_buf(), root.to_path_buf(), catalog.clone());
        std::thread::spawn(move || tx.send(Card2Lists::load(&service, &root, &catalog)));
        rx.recv_timeout(wait).ok().flatten()
    }

    /// The options of the games of each console, as they were when the lists were read.
    pub fn options(&self) -> BTreeMap<String, BTreeMap<String, Layer>> {
        self.lists.iter().map(|l| (l.id.clone(), l.options.clone())).collect()
    }

    pub fn power(&self) -> &PowerConf {
        &self.power
    }

    pub fn since(&self) -> Instant {
        self.since
    }

    /// The same card in the same mount as these other lists.
    pub fn same_mount(&self, o: &Card2Lists) -> bool {
        self.key.mark.is_some() && self.key.mark == o.key.mark
    }

    pub fn key(&self) -> &Card2Key {
        &self.key
    }

    /// Where the card is mounted.
    pub fn root(&self) -> &Path {
        &self.root
    }

    /// The card of these lists is still in use, in the same mount.
    pub fn still_there(&self, service: &Path) -> bool {
        cardreq::read_card2(service).is_some_and(|c| c.slot == Slot2::Ready && c.mark == self.key.mark)
    }
}

pub struct SysList {
    pub id: String,
    pub name: String,
    pub abbr: String,
    /// card 1's index and covers; None: the system is only on card 2
    one: Option<(Index, Option<Mapped>)>,
    /// its place in the lists of card 2
    two: Option<usize>,
    /// the merged rows; None: card 1's index is the list
    rows: Option<Vec<Row>>,
}

impl SysList {
    pub fn len(&self) -> usize {
        match (&self.rows, &self.one) {
            (Some(r), _) => r.len(),
            (None, Some((i, _))) => i.len(),
            (None, None) => 0,
        }
    }

    pub fn is_empty(&self) -> bool {
        self.len() == 0
    }

    fn row(&self, i: usize) -> Row {
        match &self.rows {
            Some(r) => r[i],
            None => Row { card: Card::One, at: i as u32, repeated: false, pair: None },
        }
    }
}

/// A row of a system's list: good until the lists change ([`Library::key`] outlives them).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub struct GameRef {
    pub sys: usize,
    pub i: usize,
}

/// Which game: its card, its system and its path there.
pub type GameKey = (Card, String, String);

/// The order of the console list: the names compared with the case ignored.
pub fn alphabetical(a: &str, b: &str) -> std::cmp::Ordering {
    a.to_lowercase().cmp(&b.to_lowercase())
}

pub struct Library {
    pub systems: Vec<SysList>,
    pub gen: u64,
    cache: PathBuf,
    two: Option<Arc<Card2Lists>>,
}

impl Library {
    /// `card` is ROMS/system/lume of card 1; the systems in the alphabetical order of their names,
    /// case ignored (the user's rule of 2026-12-23), the id breaking a tie.
    pub fn load(card: &Path, catalog: &Catalog) -> Library {
        let cache = card.join("cache");
        let gen = lume_index::index::read_gen(&cache.join("index/GEN"));
        let mut systems = Vec::new();
        for s in &catalog.systems {
            let Ok(index) = Index::open(&cache.join(format!("index/{}.bin", s.id))) else { continue };
            if index.is_empty() {
                continue;
            }
            let thumbs = Mapped::open(&cache.join(format!("thumbs/{}.bin", s.id)));
            systems.push(SysList { id: s.id.clone(), name: s.name.clone(), abbr: s.abbr.clone(), one: Some((index, thumbs)), two: None, rows: None });
        }
        let mut lib = Library { systems, gen, cache, two: None };
        lib.sort();
        lib
    }

    fn sort(&mut self) {
        self.systems.sort_by(|a, b| alphabetical(&a.name, &b.name).then_with(|| a.id.cmp(&b.id)));
    }

    /// Puts the lists of card 2 in, or takes them out. Every [`GameRef`] changes meaning.
    pub fn set_card2(&mut self, lists: Option<Arc<Card2Lists>>, catalog: &Catalog) {
        self.systems.retain(|s| s.one.is_some());
        for s in &mut self.systems {
            (s.two, s.rows) = (None, None);
        }
        for (at, l) in lists.iter().flat_map(|l| l.lists.iter().enumerate()) {
            match self.systems.iter_mut().find(|s| s.id == l.id) {
                Some(s) => {
                    s.two = Some(at);
                    s.rows = Some(merge(s.one.as_ref().map(|o| &o.0), Some(&l.index)));
                }
                None => {
                    let Some(s) = catalog.system(&l.id) else { continue };
                    self.systems.push(SysList { id: s.id.clone(), name: s.name.clone(), abbr: s.abbr.clone(), one: None, two: Some(at), rows: Some(merge(None, Some(&l.index))) });
                }
            }
        }
        self.two = lists;
        self.sort();
    }

    /// The lists of card 2 in use.
    pub fn card2(&self) -> Option<&Arc<Card2Lists>> {
        self.two.as_ref()
    }

    /// Card 1's index was made again since it was read.
    pub fn changed(&self) -> bool {
        lume_index::index::read_gen(&self.cache.join("index/GEN")) != self.gen
    }

    pub fn system_index(&self, id: &str) -> Option<usize> {
        self.systems.iter().position(|s| s.id == id)
    }

    pub fn games_of(&self, sys: usize) -> Vec<GameRef> {
        (0..self.systems[sys].len()).map(|i| GameRef { sys, i }).collect()
    }

    fn card2_list(&self, s: &SysList) -> &Card2List {
        // a row of card 2 is only made from these lists
        &self.two.as_ref().expect("the lists of card 2").lists[s.two.expect("a system of card 2")]
    }

    /// The index a row comes from, and its place there.
    fn at(&self, r: GameRef) -> (&Index, usize) {
        let s = &self.systems[r.sys];
        let row = s.row(r.i);
        let index = match (row.card, &s.one) {
            (Card::One, Some((index, _))) => index,
            _ => &self.card2_list(s).index,
        };
        (index, row.at as usize)
    }

    pub fn card(&self, r: GameRef) -> Card {
        self.systems[r.sys].row(r.i).card
    }

    /// The game is on both cards: the row of card 2 is right after the one of card 1.
    pub fn repeated(&self, r: GameRef) -> bool {
        self.systems[r.sys].row(r.i).repeated
    }

    /// "SD1" or "SD2" for a game that is on both cards; None for every other. Known since the lists
    /// were merged: nothing is compared here.
    pub fn mark(&self, r: GameRef) -> Option<&'static str> {
        let row = self.systems[r.sys].row(r.i);
        row.repeated.then(|| row.card.sd())
    }

    /// The names of the games that are on both cards, once each.
    pub fn repeated_names(&self) -> Vec<String> {
        let all = (0..self.systems.len()).flat_map(|s| self.games_of(s));
        all.filter(|g| self.repeated(*g) && self.card(*g) == Card::One).map(|g| self.name(g).to_string()).collect()
    }

    /// The name with its card, "Name (SD2)", for a text that goes on more lines. Where the name is
    /// cut the two are drawn apart ([`crate::marked`]). Never for another console: it is only of
    /// this one's screens.
    pub fn shown_name(&self, r: GameRef) -> String {
        match self.mark(r) {
            Some(m) => format!("{} ({m})", self.name(r)),
            None => self.name(r).to_string(),
        }
    }

    /// The copy of a repeated game that comes first on the screen: the one of card 1 for a game of
    /// card 2, the game itself otherwise.
    pub fn first_copy(&self, r: GameRef) -> GameRef {
        self.systems[r.sys].row(r.i).pair.map_or(r, |i| GameRef { sys: r.sys, i: i as usize })
    }

    pub fn id(&self, r: GameRef) -> Option<GameId> {
        GameId::new(self.card(r), &self.systems[r.sys].id, self.path(r)).ok()
    }

    pub fn key(&self, r: GameRef) -> GameKey {
        (self.card(r), self.systems[r.sys].id.clone(), self.path(r).to_string())
    }

    pub fn name(&self, r: GameRef) -> &str {
        let (index, i) = self.at(r);
        index.name(i)
    }

    pub fn path(&self, r: GameRef) -> &str {
        let (index, i) = self.at(r);
        index.path(i)
    }

    pub fn game(&self, r: GameRef) -> Game {
        let (index, i) = self.at(r);
        index.game(i)
    }

    fn field(&self, r: GameRef, n: usize) -> u32 {
        let (index, i) = self.at(r);
        index.field(i, n)
    }

    pub fn is_favorite(&self, r: GameRef) -> bool {
        self.field(r, 0) & FLAG_FAVORITE != 0
    }

    pub fn has_options(&self, r: GameRef) -> bool {
        self.field(r, 0) & FLAG_OPTIONS != 0
    }

    /// Favorites of every system and card, sorted by name; a card 2 copy stays right after its card
    /// 1 copy when both are favorites, whatever their names.
    pub fn favorites(&self) -> Vec<GameRef> {
        let mut out: Vec<GameRef> = (0..self.systems.len())
            .flat_map(|s| self.games_of(s))
            .filter(|r| self.is_favorite(*r))
            .collect();
        out.sort_by_cached_key(|r| {
            let first = Some(self.first_copy(*r)).filter(|p| self.is_favorite(*p)).unwrap_or(*r);
            (lume_core::text::fold(self.name(first)), first.sys, first.i, r.i)
        });
        out
    }

    /// The games played, newest first.
    pub fn recents(&self, max: usize) -> Vec<GameRef> {
        let mut out: Vec<(u32, GameRef)> = (0..self.systems.len())
            .flat_map(|s| self.games_of(s))
            .map(|r| (self.field(r, 1), r))
            .filter(|(t, _)| *t > 0)
            .collect();
        out.sort_by_key(|r| std::cmp::Reverse(r.0));
        out.into_iter().take(max).map(|(_, r)| r).collect()
    }

    /// The RGB565 thumbnail of a game, if it has one.
    pub fn thumb(&self, r: GameRef) -> Option<Thumb<'_>> {
        let slot = self.field(r, 3);
        if slot == NO_THUMB {
            return None;
        }
        let s = &self.systems[r.sys];
        if self.card(r) == Card::Two {
            return self.card2_list(s).thumbs.as_ref()?.read(slot);
        }
        let t = thumbs::read_slot(s.one.as_ref()?.1.as_ref()?.bytes(), slot)?;
        Some(Thumb { tile: t.tile, content: t.content, pixels: t.pixels.into() })
    }

    /// The cover of a game of card 2, to be read elsewhere; None when it has none, or is of card 1.
    pub fn card2_cover(&self, r: GameRef) -> Option<CoverJob> {
        let slot = self.field(r, 3);
        if slot == NO_THUMB || self.card(r) != Card::Two {
            return None;
        }
        let file = self.card2_list(&self.systems[r.sys]).thumbs.clone()?;
        Some(CoverJob { file, slot })
    }

    /// Finds a game by card, system id and gamelist path (the launcher state after a game).
    pub fn find(&self, card: Card, sys: &str, path: &str) -> Option<GameRef> {
        let sys = self.system_index(sys)?;
        self.games_of(sys).into_iter().find(|r| self.card(*r) == card && self.path(*r) == path)
    }

    pub fn find_key(&self, (card, sys, path): &GameKey) -> Option<GameRef> {
        self.find(*card, sys, path)
    }
}
