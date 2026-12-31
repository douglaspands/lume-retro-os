//! lume-index (lume-launcher D4): keeps `roms/<id>/gamelist.xml`, the binary index and the
//! thumbnails of every system in step with the files of `roms/`.
//!
//! - New game: a `<game>` entry with the file name is added to the gamelist.
//! - Existing game: its entry is never rewritten.
//! - Missing game: its entry and images stay; it only leaves the index. Nothing is deleted.
//! - A gamelist that is not XML any more gives its place to the version before ([`keep`]).
//! - A gamelist with no change is not written, and a system whose input (files, gamelist,
//!   options) did not change since the last index is skipped without reading the XML.

//!
//! Each card is on its own: its files, its gamelists, its index and its thumbnails. The functions
//! here work on card 1; [`card2::Card2`] has the same ones for the card in slot 2, and
//! [`merge::merge`] makes one list out of both indexes (second-card 2.3).

pub mod card2;
pub mod entry;
pub mod gamelist;
pub mod index;
pub mod keep;
pub mod merge;
pub mod thumbs;
pub mod titles;
pub mod turn;

use std::collections::hash_map::DefaultHasher;
use std::collections::HashSet;
use std::fs::File;
use std::hash::{Hash, Hasher};
use std::io;
use std::os::fd::AsRawFd;
use std::os::unix::fs::MetadataExt;
use std::path::{Path, PathBuf};

use lume_core::catalog::{Catalog, System};
use lume_core::options::Options;

use card2::Medium;
use gamelist::Gamelist;
use index::{Game, FLAG_FAVORITE, FLAG_OPTIONS, NO_THUMB};
use thumbs::Tile;
use turn::Turn;

pub const PROG: &str = "lume-index";
/// Folders of a system that hold media, never games
pub const MEDIA_DIRS: &[&str] = &["images", "img", "media", "videos", "manuals", "downloaded_images"];
/// Square, so a box (portrait) and a cartridge label (landscape) both keep their shape
pub const DEFAULT_TILE: Tile = Tile { w: 128, h: 128 };

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct RomFile {
    /// Relative to the system folder, `/` separators
    pub rel: String,
    pub size: u64,
    pub mtime: i64,
}

/// Every game file of a system folder, recursively, skipping media folders and hidden
/// entries; sorted by path.
pub fn scan(system_dir: &Path, system: &System) -> Vec<RomFile> {
    scan_on(system_dir, system, Medium::Card1).unwrap_or_default()
}

/// [`scan`] on either card: on card 2 a folder that does not read is an error, never a shorter list.
fn scan_on(system_dir: &Path, system: &System, medium: Medium) -> Result<Vec<RomFile>, String> {
    fn walk(dir: &Path, rel: &str, system: &System, depth: u32, medium: Medium, out: &mut Vec<RomFile>) -> Result<(), String> {
        let entries = match std::fs::read_dir(dir) {
            Ok(e) => e,
            Err(e) => return medium.unread(dir, e),
        };
        for e in entries {
            let e = match e {
                Ok(e) => e,
                Err(e) => {
                    medium.unread(dir, e)?;
                    continue;
                }
            };
            let name = e.file_name().to_string_lossy().into_owned();
            if name.starts_with('.') {
                continue;
            }
            let meta = match e.metadata() {
                Ok(m) => m,
                Err(err) => {
                    medium.unread(&e.path(), err)?;
                    continue;
                }
            };
            let child_rel = if rel.is_empty() { name.clone() } else { format!("{rel}/{name}") };
            if meta.is_dir() {
                if depth == 0 && MEDIA_DIRS.contains(&name.to_lowercase().as_str()) {
                    continue;
                }
                if depth < system.max_scan_depth() {
                    walk(&e.path(), &child_rel, system, depth + 1, medium, out)?;
                }
            } else if meta.is_file() && system.accepts(&name) {
                out.push(RomFile { rel: child_rel, size: meta.len(), mtime: meta.mtime() });
            }
        }
        Ok(())
    }
    let mut out = Vec::new();
    walk(system_dir, "", system, 0, medium, &mut out)?;
    out.sort_by(|a, b| a.rel.cmp(&b.rel));
    Ok(out)
}

/// File name without the extension: the name of a new game.
pub fn default_name(rel: &str) -> String {
    let base = rel.rsplit('/').next().unwrap_or(rel);
    match base.rsplit_once('.') {
        Some((stem, _)) if !stem.is_empty() => stem.to_string(),
        _ => base.to_string(),
    }
}

pub struct Ctx {
    pub storage: PathBuf,
    pub catalog: Catalog,
    pub tile: Tile,
}

impl Ctx {
    pub fn roms(&self) -> PathBuf {
        self.storage.join("roms")
    }

    pub fn card(&self) -> PathBuf {
        self.storage.join("system/lume")
    }

    pub fn index_dir(&self) -> PathBuf {
        self.card().join("cache/index")
    }

    pub fn thumbs_dir(&self) -> PathBuf {
        self.card().join("cache/thumbs")
    }

    pub fn index_path(&self, id: &str) -> PathBuf {
        self.index_dir().join(format!("{id}.bin"))
    }

    pub fn gen_path(&self) -> PathBuf {
        self.index_dir().join("GEN")
    }

    /// Exclusive lock of the cache (`cache/lock`), held until the returned file is dropped.
    pub fn lock(&self) -> io::Result<File> {
        let dir = self.card().join("cache");
        std::fs::create_dir_all(&dir)?;
        let f = File::options().create(true).truncate(false).write(true).open(dir.join("lock"))?;
        if unsafe { libc::flock(f.as_raw_fd(), libc::LOCK_EX) } != 0 {
            return Err(io::Error::last_os_error());
        }
        Ok(f)
    }
}

fn meta_key(path: &Path) -> (u64, i64, i64) {
    std::fs::metadata(path).map(|m| (m.len(), m.mtime(), m.mtime_nsec())).unwrap_or((0, 0, 0))
}

/// `titles`: the title table, only for a system named by romset (another table, another index).
fn source_hash(files: &[RomFile], gamelist: &Path, options: &Path, tile: Tile, titles: Option<&Path>) -> u64 {
    let mut h = DefaultHasher::new();
    files.hash(&mut h);
    meta_key(gamelist).hash(&mut h);
    meta_key(options).hash(&mut h);
    tile.packed().hash(&mut h);
    if let Some(t) = titles {
        meta_key(t).hash(&mut h);
    }
    h.finish()
}

impl Hash for RomFile {
    fn hash<H: Hasher>(&self, h: &mut H) {
        self.rel.hash(h);
        self.size.hash(h);
        self.mtime.hash(h);
    }
}

#[derive(Debug, Default, Clone, PartialEq, Eq)]
pub struct SystemResult {
    pub games: usize,
    pub added: usize,
    pub skipped: bool,
    pub index_changed: bool,
    /// Left in the middle because a game opened: to be done again
    pub stopped: bool,
}

/// Updates one system; `force` reads the gamelist even if the input hash did not change.
pub fn update_system(ctx: &Ctx, system: &System, force: bool) -> Result<SystemResult, String> {
    update_system_on(ctx, system, force, Medium::Card1, &|| false)
}

/// `stop` true leaves the system before its next write, with every file whole.
fn update_system_on(ctx: &Ctx, system: &System, force: bool, medium: Medium, stop: &dyn Fn() -> bool) -> Result<SystemResult, String> {
    let dir = ctx.roms().join(&system.id);
    let gl_path = dir.join("gamelist.xml");
    let idx_path = ctx.index_path(&system.id);
    if medium.is_card2() {
        // card 2 has the folders it has: a system with none, and never listed, is not there
        if !dir.exists() && !idx_path.exists() {
            medium.check()?;
            return Ok(SystemResult { skipped: true, ..Default::default() });
        }
        // a gamelist the card does not read now is not a broken one: the index stays as it is
        if let Err(e) = std::fs::read(&gl_path) {
            medium.unread(&gl_path, e)?;
        }
    } else if !dir.exists() {
        // a system created by the card gets its folder (the image ones come from the boot)
        std::fs::create_dir_all(&dir).map_err(|e| format!("{}: {e}", dir.display()))?;
    }
    let opt_path = ctx.card().join("games").join(format!("{}.toml", system.id));
    let files = scan_on(&dir, system, medium)?;
    // an empty folder may be the mount point of a card that left
    medium.check()?;
    // arcade files are named after their romset: the title comes from the table (15.9)
    let table = system.romset.is_some().then(|| lume_core::paths::share().join(titles::FILE));
    let old_index = if medium.is_card2() { index::Index::read(&idx_path) } else { index::Index::open(&idx_path) }.ok();
    let (tbin, tkeys) = (ctx.thumbs_dir().join(format!("{}.bin", system.id)), ctx.thumbs_dir().join(format!("{}.keys", system.id)));
    if !force {
        if let Some(old) = &old_index {
            let same = old.header.source == source_hash(&files, &gl_path, &opt_path, ctx.tile, table.as_deref());
            if same && thumbs::up_to_date(&dir, &tkeys) {
                return Ok(SystemResult { games: old.len(), skipped: true, ..Default::default() });
            }
        }
    }

    let mut result = SystemResult::default();
    if stop() {
        result.stopped = true;
        return Ok(result);
    }
    let mut gl = match keep::load(&gl_path, &dir, &system.id, medium) {
        Ok(g) => g,
        Err(e) => {
            // a broken gamelist with no version before is never overwritten: the games are listed
            // by file name
            lume_core::log::line(PROG, &format!("{}: gamelist unreadable, left untouched: {e}", system.id));
            None
        }
    };
    let broken = gl.is_none() && gl_path.exists();
    let known: HashSet<String> = gl.as_ref().map(|g| g.entries.iter().map(|e| e.key.clone()).collect()).unwrap_or_default();
    let new: Vec<(String, String)> = files
        .iter()
        .filter(|f| !known.contains(&f.rel))
        .map(|f| (f.rel.clone(), default_name(&f.rel)))
        .collect();
    if !new.is_empty() && !broken {
        let old = gl.take();
        let text = old.as_ref().unwrap_or(&Gamelist::empty()).with_new_games(&new);
        keep::replace(&gl_path, old.as_ref(), &text, medium).map_err(|e| format!("{}: {e}", gl_path.display()))?;
        gl = Some(Gamelist::parse(text, &dir)?);
        result.added = new.len();
    }

    let shown = match &table {
        Some(t) => titles::shown(&titles::lookup(t, &files.iter().map(|f| default_name(&f.rel)).collect())),
        None => Default::default(),
    };
    let options = Options::new(ctx.card()).games(&system.id);
    let mut games = Vec::with_capacity(files.len());
    let mut images = Vec::new();
    for f in &files {
        let entry = gl.as_ref().and_then(|g| g.find(&f.rel));
        let field = |n: &str| entry.and_then(|e| e.field(n)).map(str::trim).filter(|v| !v.is_empty());
        let mut flags = 0;
        if field("favorite") == Some("true") {
            flags |= FLAG_FAVORITE;
        }
        if options.contains_key(&f.rel) {
            flags |= FLAG_OPTIONS;
        }
        let image = field("image").map(|i| gamelist::normalize(i, &dir));
        if let Some(i) = &image {
            images.push(i.clone());
        }
        // a name of the gamelist wins, except the file name this program put there itself
        let file_name = default_name(&f.rel);
        let name = match field("name") {
            Some(n) if n != file_name => n.to_string(),
            _ => shown.get(&file_name).cloned().unwrap_or(file_name),
        };
        games.push((
            Game {
                name,
                path: f.rel.clone(),
                flags,
                lastplayed: field("lastplayed").map(gamelist::parse_es_time).unwrap_or(0),
                playcount: field("playcount").and_then(|v| v.parse().ok()).unwrap_or(0),
                thumb: NO_THUMB,
            },
            image,
        ));
    }
    // card 2 may leave between the thumbnails and the index: until both are written the old index
    // has no cover (never another game's) and is not taken as up to date
    let before = || match &old_index {
        Some(old) if medium.is_card2() => {
            let plain: Vec<Game> = old.games().into_iter().map(|g| Game { thumb: NO_THUMB, ..g }).collect();
            medium.write(&idx_path, &index::encode(&plain, 0, old.header.thumbs))
        }
        _ => Ok(()),
    };
    let built = thumbs::build_on(&dir, &images, ctx.tile, &tbin, &tkeys, medium, stop, before)
        .map_err(|e| format!("thumbnails of {}: {e}", system.id))?;
    if built.stopped {
        result.stopped = true;
        return Ok(result);
    }
    let games: Vec<Game> = games
        .into_iter()
        .map(|(mut g, image)| {
            if let Some(slot) = image.and_then(|i| built.slots.get(&i).copied()) {
                g.thumb = slot;
            }
            g
        })
        .collect();
    let bytes = index::encode(&games, source_hash(&files, &gl_path, &opt_path, ctx.tile, table.as_deref()), ctx.tile.packed());
    let same = std::fs::read(&idx_path).map(|old| old == bytes).unwrap_or(false);
    if !same {
        medium.write(&idx_path, &bytes).map_err(|e| format!("{}: {e}", idx_path.display()))?;
    }
    result.games = games.len();
    // thumbnails moved to other slots also need the interface to reload
    result.index_changed = !same || built.changed;
    Ok(result)
}

/// Scans `ids` (all systems when empty), bumps GEN if an index changed and returns the
/// count per system. `progress` is called before each system.
pub fn update_all(ctx: &Ctx, ids: &[String], force: bool, progress: impl FnMut(usize, usize, &str)) -> Vec<(String, Result<SystemResult, String>)> {
    update_all_in_turn(ctx, ids, force, &Turn::now(), progress)
}

/// [`update_all`] behind the games: it stops while one is open ([`turn`]).
pub fn update_all_in_turn(ctx: &Ctx, ids: &[String], force: bool, turn: &Turn, progress: impl FnMut(usize, usize, &str)) -> Vec<(String, Result<SystemResult, String>)> {
    // card 1 is always there
    update_all_on(ctx, ids, force, Medium::Card1, turn, progress).unwrap_or_default()
}

/// The lock of the cache for a scan. Card 1 goes on without one, as always.
fn scan_lock(ctx: &Ctx, medium: Medium) -> Result<Option<File>, String> {
    match ctx.lock() {
        Err(e) if medium.is_card2() => Err(format!("card 2: lock: {e}")),
        l => Ok(l.ok()),
    }
}

/// Tells the interface that lists changed.
fn publish(ctx: &Ctx, medium: Medium) -> Result<(), String> {
    medium.check()?;
    if let Err(e) = index::bump_gen(&ctx.gen_path()) {
        lume_core::log::line(PROG, &format!("GEN not written: {e}"));
    }
    Ok(())
}

#[allow(clippy::type_complexity)]
fn update_all_on(ctx: &Ctx, ids: &[String], force: bool, medium: Medium, turn: &Turn, mut progress: impl FnMut(usize, usize, &str)) -> Result<Vec<(String, Result<SystemResult, String>)>, String> {
    medium.check()?;
    turn.wait();
    medium.check()?;
    let mut lock = scan_lock(ctx, medium)?;
    let mut changed = false;
    let systems: Vec<&System> = ctx.catalog.systems.iter().filter(|s| ids.is_empty() || ids.contains(&s.id)).collect();
    let mut out = Vec::new();
    for (i, s) in systems.iter().enumerate() {
        progress(i, systems.len(), &s.id);
        let (mut tries, mut added) = (0, 0);
        let r = loop {
            // a game is open: what is done goes to the interface, the lock of the cache goes to
            // whoever wants it (--touch, card 2 leaving) and the scan sleeps until the game ends
            if turn.game_open() {
                if std::mem::take(&mut changed) {
                    publish(ctx, medium)?;
                }
                drop(lock.take());
                turn.wait();
                medium.check()?;
                lock = scan_lock(ctx, medium)?;
            }
            let r = update_system_on(ctx, s, force, medium, &|| turn.leaves(tries));
            match r {
                Ok(r) if r.stopped => {
                    tries += 1;
                    added += r.added;
                }
                r => break r.map(|r| SystemResult { added: r.added + added, ..r }),
            }
        };
        if r.is_err() {
            medium.check()?;
        }
        changed |= matches!(&r, Ok(r) if r.index_changed);
        out.push((s.id.clone(), r));
    }
    progress(systems.len(), systems.len(), "");
    if changed {
        publish(ctx, medium)?;
    }
    drop(lock);
    Ok(out)
}

/// Changes fields of one game in its gamelist and refreshes the index of that system.
fn edit_game(ctx: &Ctx, id: &str, path: &str, medium: Medium, edit: impl FnOnce(Option<&gamelist::Entry>) -> Vec<(&'static str, String)>) -> Result<(), String> {
    let system = ctx.catalog.system(id).ok_or_else(|| format!("unknown system {id}"))?;
    medium.check()?;
    let dir = ctx.roms().join(id);
    if medium.is_card2() && !dir.is_dir() {
        return Err(format!("card 2 has no folder {id}"));
    }
    let _lock = ctx.lock().map_err(|e| e.to_string())?;
    let gl_path = dir.join("gamelist.xml");
    let key = gamelist::normalize(path, &dir);
    let old = keep::load(&gl_path, &dir, id, medium)?;
    let mut gl = old.clone().unwrap_or_else(Gamelist::empty);
    if gl.find(&key).is_none() {
        // a game opened before its first scan
        let text = gl.with_new_games(&[(key.clone(), default_name(&key))]);
        gl = Gamelist::parse(text, &dir)?;
    }
    let fields = edit(gl.find(&key));
    let text = gl.with_fields(&key, &fields).expect("entry exists");
    keep::replace(&gl_path, old.as_ref(), &text, medium).map_err(|e| e.to_string())?;
    let r = update_system_on(ctx, system, true, medium, &|| false)?;
    if r.index_changed {
        medium.check()?;
        index::bump_gen(&ctx.gen_path()).map_err(|e| e.to_string())?;
    }
    Ok(())
}

/// After a game: `playcount` + 1 and `lastplayed` now.
pub fn touch(ctx: &Ctx, id: &str, path: &str, now: u64) -> Result<(), String> {
    touch_on(ctx, id, path, now, Medium::Card1)
}

fn touch_on(ctx: &Ctx, id: &str, path: &str, now: u64, medium: Medium) -> Result<(), String> {
    edit_game(ctx, id, path, medium, |e| {
        let count = e.and_then(|e| e.field("playcount")).and_then(|v| v.trim().parse::<u32>().ok()).unwrap_or(0);
        vec![("playcount", (count + 1).to_string()), ("lastplayed", gamelist::format_es_time(now))]
    })
}

pub fn set_favorite(ctx: &Ctx, id: &str, path: &str, on: bool) -> Result<(), String> {
    set_favorite_on(ctx, id, path, on, Medium::Card1)
}

fn set_favorite_on(ctx: &Ctx, id: &str, path: &str, on: bool, medium: Medium) -> Result<(), String> {
    edit_game(ctx, id, path, medium, |_| vec![("favorite", if on { "true" } else { "false" }.to_string())])
}
