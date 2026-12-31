//! The work behind the Storage app (openspec second-card 4.3, D7 to D10): what is on the cards, what a
//! copy, a move or a removal would do, and doing it. Everything here may wait for a card, so it runs in
//! threads ([`Hands`]) and answers with an [`Answer`]; the screens are `app/storage_panel.rs`, the engine
//! is `lume_core::cardjob` and `lume_core::gamefiles`.
//!
//! A job holds the lock `use/copy` of lume-card (docs/SERVICOS.md 9.3) from its first look at the cards
//! to the end of the new lists: card 2 is not released meanwhile, and the console does not sleep.

use std::collections::BTreeSet;
use std::fs::File;
use std::os::fd::AsRawFd;
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::{Arc, Mutex};
use std::time::{Duration, Instant};

use lume_core::cardjob::{self, Cards, Disk, Found, JobError, Phase, Progress};
use lume_core::catalog::{Catalog, System};
use lume_core::gamefiles::{self, Game, Place, Plan, Refused};
use lume_core::gameid::{card_1_only, Card};
use lume_core::paths::Root;
use lume_core::states::Stamp;
use lume_index::card2::Card2;
use lume_index::entry::{self, Lists, Side};
use lume_index::Ctx;

use crate::library::{alphabetical, Card2Key, Card2Lists};

/// How long a job waits for the lock `use/copy`, which lume-sleep holds for an instant when it looks.
const LOCK_WAIT: Duration = Duration::from_secs(2);
/// The progress is told at most this often.
const TELL_EVERY: Duration = Duration::from_millis(100);

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Kind {
    Games,
    Saves,
    States,
}

impl Kind {
    pub const ALL: [Kind; 3] = [Kind::Games, Kind::Saves, Kind::States];
}

/// A row of a list: a game, a save or a state, on one card.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Item {
    pub card: Card,
    pub system: String,
    /// the game in the folder of its system
    pub path: String,
    pub name: String,
    pub size: u64,
    /// RetroArch's key of the slot, and the date of the file
    pub state: Option<(String, Option<Stamp>)>,
}

/// What is on the card besides the file of a game, for the options and the questions.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct Details {
    pub save: bool,
    /// a save of it may be in a file of many games
    pub shared: bool,
    /// it may have a save or states, but which is not known: it was never opened with this Lume
    pub unknown: bool,
    pub states: usize,
    /// a save that another one replaced is kept
    pub old: bool,
    /// another game of the card uses the same save and states: they stay when this one is deleted
    pub others: bool,
    /// the card did not say what the game has
    pub unread: bool,
}

/// A copy or a move ready to be asked about.
#[derive(Debug, Clone)]
pub struct Planned {
    pub plan: Arc<Plan>,
    pub item: Item,
    pub to: Card,
    pub moving: bool,
    /// free on the destination now
    pub free: u64,
}

impl PartialEq for Planned {
    fn eq(&self, o: &Planned) -> bool {
        Arc::ptr_eq(&self.plan, &o.plan)
    }
}

impl Eq for Planned {}

/// Why something was not done.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Fail {
    Refused(Refused),
    Job(JobError),
    /// card 2 is not there, or is another one
    Gone,
    /// the item is not there any more
    Nothing,
    /// no free slot at the destination
    Slots,
    /// a job of before on this card waits for the other card
    Unfinished,
    /// the lock is taken, or a game is open
    Busy,
    Other(String),
}

/// What the player said yes to.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Work {
    Copy(Planned),
    /// `all`: the game with its save and its states
    Delete { item: Item, kind: Kind, all: bool },
    /// the save that was kept and the one of now change places
    OldSave(Item),
}

/// What a thread answers. `seq` is the number of the question: an answer to an old one is dropped.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Answer {
    /// free and total bytes of each card
    Room(Vec<(Card, u64, u64)>),
    Items { seq: u64, items: Arc<Vec<Item>> },
    Details { seq: u64, details: Details },
    Planned { seq: u64, planned: Box<Result<Planned, Fail>> },
    Progress(Progress),
    Done(Result<(), Fail>),
    /// a job cut before was finished or undone
    Recovered,
}

/// Where everything is. A copy of it goes to each thread.
#[derive(Clone)]
pub struct Source {
    pub catalog: Arc<Catalog>,
    pub arch: String,
    pub one: PathBuf,
    pub two: PathBuf,
    /// RetroArch's own options of card 1, in RAM
    pub config: PathBuf,
    /// the folder of lume-card
    pub service: PathBuf,
    /// lume-run's lock while a game is open
    pub game_lock: PathBuf,
}

fn log(text: &str) {
    lume_core::log::line("lume-ui", &format!("storage: {text}"));
}

impl Source {
    pub fn root(&self, card: Card) -> Root {
        Root::at(card, if card == Card::One { &self.one } else { &self.two })
    }

    fn place(&self, card: Card) -> Place {
        let root = self.root(card);
        let config = if card == Card::One { self.config.clone() } else { root.retroarch_config() };
        Place { root, config }
    }

    fn ctx(&self, card: Card) -> Ctx {
        Ctx { storage: self.root(card).dir, catalog: (*self.catalog).clone(), tile: lume_index::DEFAULT_TILE }
    }

    fn card2(&self) -> Result<Card2, Fail> {
        Card2::open(&self.service, self.ctx(Card::Two)).map_err(|_| Fail::Gone)
    }

    /// Card 2 is still the one the screen shows.
    fn same_two(&self, two: Option<&Card2Key>) -> bool {
        match (two, Card2Lists::key_now(&self.service, &self.two)) {
            (Some(a), Some(b)) => a.same_card(&b),
            _ => false,
        }
    }

    fn system(&self, id: &str) -> Result<&System, Fail> {
        self.catalog.system(id).ok_or(Fail::Nothing)
    }

    fn game<'a>(&'a self, system: &'a System, item: &'a Item) -> Game<'a> {
        Game { system, arch: &self.arch, path: &item.path, name: &item.name, media: Vec::new(), copied: false }
    }

    /// The other card, when there are two: it may have the game of a save that is alone.
    fn other(&self, card: Card, two: bool) -> Option<Root> {
        two.then(|| self.root(if card == Card::One { Card::Two } else { Card::One }))
    }
}

// ---- reading ----

fn room(root: &Path) -> Option<(u64, u64)> {
    use std::os::unix::ffi::OsStrExt;
    let p = std::ffi::CString::new(root.as_os_str().as_bytes()).ok()?;
    // SAFETY: statvfs writes the struct it is given
    let v = unsafe {
        let mut v: libc::statvfs = std::mem::zeroed();
        if libc::statvfs(p.as_ptr(), &mut v) != 0 {
            return None;
        }
        v
    };
    #[allow(clippy::unnecessary_cast)] // the widths differ on armv7
    Some((v.f_bavail as u64 * v.f_frsize as u64, v.f_blocks as u64 * v.f_frsize as u64))
}

pub fn rooms(src: &Source, two: bool) -> Vec<(Card, u64, u64)> {
    let cards = if two { &Card::ALL[..] } else { &Card::ALL[..1] };
    cards.iter().filter_map(|c| room(&src.root(*c).dir).map(|(free, all)| (*c, free, all))).collect()
}

/// The names of the files and of the folders under `dir`, in lower case.
fn names_under(dir: &Path, out: &mut BTreeSet<String>) {
    for e in std::fs::read_dir(dir).into_iter().flatten().flatten() {
        out.insert(e.file_name().to_string_lossy().to_lowercase());
        if e.file_type().is_ok_and(|t| t.is_dir()) {
            names_under(&e.path(), out);
        }
    }
}

/// Whether a name begins with the name of the game's file.
fn may_have(names: &BTreeSet<String>, path: &str) -> bool {
    let stem = Path::new(path).file_stem().map(|s| s.to_string_lossy().to_lowercase()).unwrap_or_default();
    names.range(stem.clone()..).next().is_some_and(|n| n.starts_with(&stem))
}

fn sum(root: &Root, files: &[String]) -> u64 {
    files.iter().filter_map(|f| root.dir.join(f).metadata().ok()).map(|m| m.len()).sum()
}

/// The sizes of the games of a list.
pub fn weigh(src: &Source, mut items: Vec<Item>) -> Vec<Item> {
    for i in &mut items {
        if let Some(s) = src.catalog.system(&i.system) {
            i.size = gamefiles::rom_size(&src.root(i.card), &src.game(s, i));
        }
    }
    items
}

/// Every save, or every state, of the cards. A game that is not there any more may have left one, and
/// a save may be on a card without its game: the games are the ones of the lists of both cards.
pub fn saved(src: &Source, kind: Kind, two: bool) -> Vec<Item> {
    let ctx = src.ctx(Card::One);
    let card2 = if two { src.card2().ok() } else { None };
    let cards = if card2.is_some() { &Card::ALL[..] } else { &Card::ALL[..1] };
    let names: Vec<BTreeSet<String>> = cards
        .iter()
        .map(|c| {
            let (root, mut names) = (src.root(*c), BTreeSet::new());
            names_under(&if kind == Kind::Saves { root.saves() } else { root.states() }, &mut names);
            names
        })
        .collect();
    let mut out = Vec::new();
    for s in src.catalog.systems.iter().filter(|s| !card_1_only(&s.id, "")) {
        let list = |l: Lists| l.games(&s.id).unwrap_or_else(|e| {
            log(&format!("list not read: {e}"));
            Vec::new()
        });
        let lists: Vec<Vec<(String, String)>> = std::iter::once(list(Lists::One(&ctx))).chain(card2.as_ref().map(|c| list(Lists::Two(c)))).collect();
        for (at, card) in cards.iter().enumerate() {
            let (root, other) = (src.root(*card), src.other(*card, card2.is_some()));
            let own: BTreeSet<&str> = lists[at].iter().map(|g| g.0.as_str()).collect();
            let from_other = lists.iter().enumerate().filter(|(i, _)| *i != at).flat_map(|(_, l)| l).filter(|g| !own.contains(g.0.as_str()));
            // two games with one save: the row is of the one that is there
            let mut games: Vec<&(String, String)> = lists[at].iter().chain(from_other).collect();
            games.sort_by_key(|g| !root.rom(&s.id, &g.0).is_file());
            let mut seen = BTreeSet::new();
            for (path, name) in games {
                let item = |size, state| Item { card: *card, system: s.id.clone(), path: path.clone(), name: name.clone(), size, state };
                let probe = item(0, None);
                let g = src.game(s, &probe);
                if gamefiles::named_by_file(&g) && !may_have(&names[at], path) {
                    continue;
                }
                if kind == Kind::Saves {
                    let own = gamefiles::saves_beside(&root, other.as_ref(), &g).map(|s| s.own).unwrap_or_default();
                    if own.first().is_some_and(|f| seen.insert(f.clone())) {
                        out.push(item(sum(&root, &own), None));
                    }
                    continue;
                }
                for st in gamefiles::states_beside(&root, other.as_ref(), &g) {
                    if seen.insert(st.file.clone()) {
                        let date = root.dir.join(&st.file).metadata().and_then(|m| m.modified()).ok().and_then(Stamp::local);
                        let files: Vec<String> = std::iter::once(st.file).chain(st.picture).collect();
                        out.push(item(sum(&root, &files), Some((st.key, date))));
                    }
                }
            }
        }
    }
    sort(&mut out, false);
    out
}

/// By name, card 1 first and the slots in order (Auto before them), or the largest first.
pub fn sort(items: &mut [Item], by_size: bool) {
    let slot = |i: &Item| i.state.as_ref().map(|(k, _)| k.parse::<i64>().unwrap_or(-1));
    items.sort_by(|a, b| {
        let name = alphabetical(&a.name, &b.name).then_with(|| a.path.cmp(&b.path)).then_with(|| a.card.name().cmp(b.card.name())).then_with(|| slot(a).cmp(&slot(b)));
        if by_size { b.size.cmp(&a.size).then(name) } else { name }
    });
}

pub fn details(src: &Source, item: &Item, kind: Kind, two: bool) -> Details {
    let Ok(s) = src.system(&item.system) else { return Details::default() };
    let (root, other, g) = (src.root(item.card), src.other(item.card, two), src.game(s, item));
    if kind == Kind::Saves {
        return Details { save: true, old: gamefiles::old_save(&root, other.as_ref(), &g).is_ok_and(|o| o.is_some()), ..Default::default() };
    }
    let (Ok(saves), Ok(with)) = (gamefiles::saves_beside(&root, None, &g), gamefiles::shared_with(&root, None, &g)) else {
        return Details { unread: true, ..Default::default() };
    };
    Details {
        save: !saves.own.is_empty(),
        shared: !saves.shared.is_empty(),
        unknown: gamefiles::unknown(&root, &g),
        states: gamefiles::states(&root, &g).len(),
        others: with.is_some(),
        ..Default::default()
    }
}

/// What copying or moving `item` to `to` would do. Reads only.
pub fn plan(src: &Source, item: &Item, kind: Kind, to: Card, moving: bool, two: Option<&Card2Key>) -> Result<Planned, Fail> {
    if (item.card == Card::Two || to == Card::Two) && !src.same_two(two) {
        return Err(Fail::Gone);
    }
    let result = planned(src, item, kind, to, moving);
    match result {
        // what could not be read may be a card that left
        Err(Fail::Refused(Refused::Read(_)) | Fail::Other(_)) if two.is_some() && !src.same_two(two) => Err(Fail::Gone),
        r => r,
    }
}

fn planned(src: &Source, item: &Item, kind: Kind, to: Card, moving: bool) -> Result<Planned, Fail> {
    let s = src.system(&item.system)?;
    let (a, b) = (src.place(item.card), src.place(to));
    let mut g = src.game(s, item);
    let name;
    let plan = match kind {
        Kind::Games => {
            let said = with_lists(src, item.card, |l| l.said(&item.system, &item.path).map_err(Fail::Other))?;
            (name, g.media, g.copied) = (said.name, said.media, said.copied);
            g.name = &name;
            let ids: Vec<String> = src.catalog.systems.iter().map(|s| s.id.clone()).collect();
            gamefiles::plan(&a, &b, &g, moving, &ids).map_err(Fail::Refused)?
        }
        Kind::Saves => gamefiles::plan_save(&a, &b, &g, moving).map_err(Fail::Refused)?.ok_or(Fail::Nothing)?,
        Kind::States => {
            let key = item.state.as_ref().map(|s| s.0.as_str()).unwrap_or_default();
            let p = gamefiles::plan_state(&a, &b, &g, key, moving).map_err(Fail::Refused)?.ok_or(Fail::Nothing)?;
            if p.job.items.is_empty() {
                return Err(Fail::Slots);
            }
            p
        }
    };
    let room = Cards.room(&b.root.dir).map_err(|e| Fail::Other(e.to_string()))?;
    cardjob::check_room(&b.root, &plan.job.items, &Cards).map_err(Fail::Job)?;
    Ok(Planned { plan: Arc::new(plan), item: item.clone(), to, moving, free: room.free })
}

fn with_lists<T>(src: &Source, card: Card, f: impl FnOnce(Lists) -> Result<T, Fail>) -> Result<T, Fail> {
    match card {
        Card::One => f(Lists::One(&src.ctx(card))),
        Card::Two => f(Lists::Two(&src.card2()?)),
    }
}

// ---- doing ----

/// The lock `use/copy`, shared, for as long as it lives.
struct Hold(Option<File>);

impl Hold {
    /// Then the caller looks whether card 2 is ready (docs/SERVICOS.md 9.3: in this order). Without
    /// lume-card there is no file, and no card 2 to be kept.
    fn take(src: &Source) -> Result<Hold, Fail> {
        let Ok(f) = File::open(src.service.join("use/copy")) else { return Ok(Hold(None)) };
        let until = Instant::now() + LOCK_WAIT;
        // SAFETY: flock on a descriptor of ours
        while unsafe { libc::flock(f.as_raw_fd(), libc::LOCK_SH | libc::LOCK_NB) } != 0 {
            if Instant::now() >= until {
                return Err(Fail::Busy);
            }
            std::thread::sleep(Duration::from_millis(20));
        }
        Ok(Hold(Some(f)))
    }

    /// The job goes on: lume-sleep keeps the console awake for as long as this moves (SERVICOS.md 9.5).
    fn beat(&self) {
        if let Some(f) = &self.0 {
            // SAFETY: a descriptor of ours; no times = now, which the group of the file may set
            unsafe { libc::futimens(f.as_raw_fd(), std::ptr::null()) };
        }
    }
}

/// The lists of the system read again, so the screens show what changed.
fn rescan(src: &Source, card: Card, ids: &[String]) {
    let results = match card {
        Card::One => Ok(lume_index::update_all(&src.ctx(card), ids, false, |_, _, _| {})),
        Card::Two => src.card2().map_err(|_| "card 2 is not there".to_string()).and_then(|c| c.update(ids, false, |_, _, _| {})),
    };
    match results {
        Ok(v) => v.iter().filter_map(|(_, r)| r.as_ref().err()).for_each(|e| log(&format!("list not made again: {e}"))),
        Err(e) => log(&format!("lists not made again: {e}")),
    }
}

/// Does `work` and makes the lists again. `tell` gets the progress; `stop` cancels a copy until its files
/// get their names.
pub fn run(src: &Source, work: &Work, two: Option<&Card2Key>, stop: &AtomicBool, tell: &mut dyn FnMut(Progress)) -> Result<(), Fail> {
    let (item, cards) = match work {
        Work::Copy(p) => (&p.item, if p.item.card == p.to { vec![p.to] } else { vec![p.to, p.item.card] }),
        Work::Delete { item, .. } | Work::OldSave(item) => (item, vec![item.card]),
    };
    let hold = Hold::take(src)?;
    hold.beat();
    let uses_two = cards.contains(&Card::Two);
    if uses_two && !src.same_two(two) {
        return Err(Fail::Gone);
    }
    if lume_core::gamelock::GameWait::new(&src.game_lock).game_open() {
        return Err(Fail::Busy);
    }
    // a card that was cut in the middle of a job: that one ends first
    let roots: Vec<Root> = Card::ALL.iter().filter(|c| **c == Card::One || src.same_two(two)).map(|c| src.root(*c)).collect();
    if roots.iter().any(cardjob::pending) {
        cardjob::recover(&roots, &Cards);
        if cards.iter().any(|c| cardjob::pending(&src.root(*c))) {
            return Err(Fail::Unfinished);
        }
    }
    let result = match work {
        Work::Copy(p) => copy(src, p, stop, &mut |x| {
            hold.beat();
            tell(x);
        }),
        Work::Delete { item, kind, all } => delete(src, item, *kind, *all, two.is_some()),
        Work::OldSave(item) => old_save(src, item, two.is_some()),
    };
    if let Err(e) = &result {
        log(&format!("not done: {e:?}"));
        // the copy is there: the lists have one more game
        if *e == Fail::Job(JobError::Kept) {
            cards.iter().for_each(|c| rescan(src, *c, std::slice::from_ref(&item.system)));
        }
        let of_card = matches!(e, Fail::Job(JobError::From(_) | JobError::To(_)) | Fail::Refused(Refused::Read(_)) | Fail::Other(_));
        if of_card && uses_two && !src.same_two(two) {
            return Err(Fail::Gone);
        }
        return result;
    }
    for c in cards {
        rescan(src, c, std::slice::from_ref(&item.system));
    }
    result
}

fn copy(src: &Source, p: &Planned, stop: &AtomicBool, tell: &mut dyn FnMut(Progress)) -> Result<(), Fail> {
    let (a, b) = (src.place(p.item.card), src.place(p.to));
    let (one, two) = (src.ctx(Card::One), if p.item.card == Card::Two || p.to == Card::Two { Some(src.card2()?) } else { None });
    let lists = |c: Card| match (c, &two) {
        (Card::Two, Some(t)) => Lists::Two(t),
        _ => Lists::One(&one),
    };
    let mut last: Option<(Phase, Instant)> = None;
    entry::copy(&p.plan, &p.item.system, &p.item.path, Side { place: &a, lists: lists(p.item.card) }, Side { place: &b, lists: lists(p.to) }, &Cards, &mut |x| {
        if last.is_none_or(|(phase, t)| phase != x.phase || t.elapsed() >= TELL_EVERY || x.done == x.total) {
            last = Some((x.phase, Instant::now()));
            tell(x);
        }
        !stop.load(Ordering::Relaxed)
    })
    .map_err(Fail::Job)
}

fn delete(src: &Source, item: &Item, kind: Kind, all: bool, two: bool) -> Result<(), Fail> {
    let s = src.system(&item.system)?;
    let (root, g) = (src.root(item.card), src.game(s, item));
    let mut slots: Vec<String> = Vec::new();
    let files = match kind {
        Kind::Games => {
            let media = if all { with_lists(src, item.card, |l| l.media_alone(&item.system, &item.path).map_err(Fail::Other))? } else { Vec::new() };
            if all {
                slots = gamefiles::states(&root, &g).into_iter().map(|s| s.key).collect();
            }
            let files = gamefiles::removal(&root, &g, all, &media).map_err(Fail::Refused)?;
            // the ones of another game stay
            if all && !gamefiles::shared_with(&root, None, &g).is_ok_and(|o| o.is_none()) {
                slots.clear();
            }
            files
        }
        Kind::Saves => gamefiles::removal_save(&root, src.other(item.card, two).as_ref(), &g).map_err(Fail::Refused)?,
        Kind::States => {
            slots.extend(item.state.as_ref().map(|s| s.0.clone()));
            let key = slots.first().map(String::as_str).unwrap_or_default();
            gamefiles::removal_state(&root, src.other(item.card, two).as_ref(), &g, key).map_err(Fail::Refused)?
        }
    };
    if files.is_empty() {
        return Err(Fail::Nothing);
    }
    cardjob::remove(&root, &files, &Cards).map_err(Fail::Job)?;
    for k in slots {
        if let Err(e) = lume_core::states::forget(&root.lume(), &item.system, &item.path, &k) {
            log(&format!("core of a deleted state not forgotten: {e}"));
        }
    }
    Ok(())
}

fn old_save(src: &Source, item: &Item, two: bool) -> Result<(), Fail> {
    let s = src.system(&item.system)?;
    let g = src.game(s, item);
    let old = gamefiles::old_save(&src.root(item.card), src.other(item.card, two).as_ref(), &g);
    let (set, kept) = old.map_err(|e| Fail::Refused(Refused::Read(e.kind())))?.ok_or(Fail::Nothing)?;
    set.restore(&kept, &lume_core::savecopy::stamp_now()).map_err(|e| Fail::Other(e.to_string()))
}

/// Ends what a cut left on the cards in use, and makes their lists again. True when there was something.
pub fn recover(src: &Source, two: bool) -> bool {
    let Ok(_hold) = Hold::take(src) else { return false };
    let two = two && src.card2().is_ok();
    let cards = if two { &Card::ALL[..] } else { &Card::ALL[..1] };
    let roots: Vec<Root> = cards.iter().map(|c| src.root(*c)).collect();
    if !roots.iter().any(cardjob::pending) {
        return false;
    }
    let found = cardjob::recover(&roots, &Cards);
    log(&format!("a job cut before: {found:?}"));
    if found.iter().all(|f| matches!(f, Found::Later(_))) {
        return false;
    }
    cards.iter().for_each(|c| rescan(src, *c, &[]));
    true
}

// ---- the threads ----

type Tell = Arc<dyn Fn(Answer) + Send + Sync>;

/// Who does the work: a thread for each question, or, without [`Hands::apart`] (the tests, a screenshot),
/// the caller, whose answers wait in `ready`.
#[derive(Default)]
pub struct Hands {
    tell: Option<Tell>,
    /// stops what writes saves by itself, and waits for it; false: it still runs
    before: Option<Arc<dyn Fn() -> bool + Send + Sync>>,
    pub ready: Vec<Answer>,
    /// one job at a time, the recovery included
    turn: Arc<Mutex<()>>,
}

impl Hands {
    pub fn apart(tell: impl Fn(Answer) + Send + Sync + 'static, before: impl Fn() -> bool + Send + Sync + 'static) -> Hands {
        Hands { tell: Some(Arc::new(tell)), before: Some(Arc::new(before)), ..Default::default() }
    }

    /// `f` tells its answers.
    pub fn ask(&mut self, f: impl FnOnce(&dyn Fn(Answer)) + Send + 'static) {
        match self.tell.clone() {
            Some(tell) => {
                std::thread::spawn(move || f(&*tell));
            }
            None => {
                let got = std::cell::RefCell::new(Vec::new());
                f(&|a| got.borrow_mut().push(a));
                self.ready.append(&mut got.into_inner());
            }
        }
    }

    /// The same for what changes the cards: never two at once. `quiet`: the games that live by the clock
    /// stop first, as they write their saves; with one that does not stop, the answer is [`Fail::Busy`].
    pub fn job(&mut self, quiet: bool, f: impl FnOnce(&dyn Fn(Answer)) + Send + 'static) {
        let (turn, before) = (self.turn.clone(), self.before.clone());
        self.ask(move |tell| {
            let _turn = turn.lock().unwrap_or_else(|e| e.into_inner());
            if before.filter(|_| quiet).is_some_and(|b| !b()) {
                return tell(Answer::Done(Err(Fail::Busy)));
            }
            f(tell);
        });
    }
}
