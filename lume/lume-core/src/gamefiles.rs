//! The files of a game, and where a copy of it goes (openspec second-card, D7 and D8). The rules of
//! each system are the table of the change's design (task 1.2), proved with the emulators themselves.
//!
//! - **The game:** the file of the list and the ones it cites (`cue`, `m3u`...), and what an emulator
//!   looks for beside it.
//! - **Its save:** named after the game in `saves/<folder>/`, where `<folder>` is the last folder of
//!   the game's path. PPSSPP and the Saturn of the R36S name by the code of the disc, which is known
//!   once the game was opened ([`record_code`]).
//! - **Shared files:** a few emulators keep the saves of many games in one file. It is copied only to a
//!   card that has none, and never leaves its card.
//! - **A second copy** has its own name, so its own save: a loose file gets a number, a disc of several
//!   files goes whole to a folder with a number. A system where that would not open, or would share the
//!   save, refuses it.
//!
//! Every path here is relative to the root of its card, with `/`.

use std::collections::{BTreeMap, BTreeSet};
use std::io;
use std::path::{Component, Path, PathBuf};

use serde::{Deserialize, Serialize};

use crate::cardjob::{Item, Job, Seen};
use crate::catalog::System;
use crate::paths::Root;
use crate::savecopy::{self, SaveSet};
use crate::states;

/// A card as the engine uses it: its folders, and RetroArch's own options (`config/`), which for card
/// 1 are used from the RAM.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Place {
    pub root: Root,
    pub config: PathBuf,
}

impl Place {
    pub fn of(root: Root) -> Place {
        let config = match root.card {
            crate::gameid::Card::One => crate::paths::retroarch_cfg().with_file_name("config"),
            crate::gameid::Card::Two => root.retroarch_config(),
        };
        Place { root, config }
    }
}

/// A game of a list.
#[derive(Debug, Clone)]
pub struct Game<'a> {
    pub system: &'a System,
    pub arch: &'a str,
    /// in the folder of the system, the key of the list
    pub path: &'a str,
    /// its name in the list
    pub name: &'a str,
    /// its pictures and films in the list: the field and the path in the folder of the system
    pub media: Vec<(String, String)>,
    /// already a numbered copy: its number is replaced, not added to
    pub copied: bool,
}

/// Why it cannot be done. Nothing was written.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Refused {
    /// a second copy on the same card would not open, or would share the save
    Twin,
    /// a port has the paths of card 1 in it
    Port,
    /// the game cites a file outside its folder
    Outside,
    /// the file belongs to this other game of the list, which would not open without it
    PartOf(String),
    /// this other game uses the same save and the same states: they are not taken from it, nor replaced
    SharedWith(String),
    /// the card did not read
    Read(io::ErrorKind),
}

/// What the player should know before the yes.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Note {
    /// the save is in a file of many games and the destination has its own: it does not go
    SharedSave,
    /// the same for an extra file (the second memory card, the clock of the MSX): the save itself goes
    SharedExtra,
    /// another game of the origin uses the same save and states: they are copied, and stay there too
    SaveStays,
    /// the destination had a save: it is kept, and the player can go back to it
    SaveKept,
    /// the save cannot be told apart yet: the game was never opened since this version
    SaveUnknown,
    /// the program keeps its saves elsewhere
    SaveElsewhere,
    /// an arcade game may need the file of another one
    Parent,
    /// states without a free slot at the destination
    StatesLeft(usize),
}

#[derive(Debug, Clone)]
pub struct Plan {
    pub what: What,
    pub job: Job,
    /// the game in the folder of the system, at the destination
    pub path: String,
    /// its name in the list there
    pub name: String,
    pub numbered: bool,
    /// the fields of the list with the pictures at the destination
    pub media: Vec<(String, String)>,
    pub notes: Vec<Note>,
    /// the slot of each state before and after
    pub slots: Vec<(String, String)>,
    /// the save and the states leave the origin
    pub leaves: bool,
    /// the save of the destination to be kept before it is replaced
    old_save: Option<SaveSet>,
    /// for the settings of the game
    system: String,
    from_path: String,
}

impl Plan {
    /// What the copy takes, for the screen.
    pub fn bytes(&self) -> u64 {
        self.job.items.iter().map(|i| i.size).sum()
    }
}

// ---- names ----

/// The folder and the name (without the extension) RetroArch makes the names of a game with.
fn folder_and_stem(system: &str, path: &str) -> (String, String) {
    let p = Path::new(path);
    let text = |s: Option<&std::ffi::OsStr>| s.map(|s| s.to_string_lossy().into_owned()).unwrap_or_default();
    let folder = text(p.parent().and_then(Path::file_name));
    (if folder.is_empty() { system.into() } else { folder }, text(p.file_stem()))
}

fn ext(path: &str) -> String {
    Path::new(path).extension().map(|e| e.to_string_lossy().to_lowercase()).unwrap_or_default()
}

fn base(path: &str) -> &str {
    path.rsplit('/').next().unwrap_or(path)
}

/// The names in a folder; none when it is not there.
fn names_in(dir: &Path) -> io::Result<Vec<(String, bool)>> {
    let entries = match std::fs::read_dir(dir) {
        Ok(e) => e,
        Err(e) if e.kind() == io::ErrorKind::NotFound => return Ok(Vec::new()),
        Err(e) => return Err(e),
    };
    let mut v = Vec::new();
    for e in entries {
        let e = e?;
        if let Ok(name) = e.file_name().into_string() {
            v.push((name, e.file_type()?.is_dir()));
        }
    }
    v.sort();
    Ok(v)
}

/// The files under `dir`, relative to it.
fn files_under(dir: &Path) -> io::Result<Vec<String>> {
    let mut v = Vec::new();
    for (name, is_dir) in names_in(dir)? {
        if is_dir {
            v.extend(files_under(&dir.join(&name))?.into_iter().map(|f| format!("{name}/{f}")));
        } else {
            v.push(name);
        }
    }
    Ok(v)
}

fn same_name(a: &str, b: &str) -> bool {
    a.to_lowercase() == b.to_lowercase()
}

/// `<stem>.<one of extensions>`, the case ignored as the cards do.
fn named(name: &str, stem: &str, extensions: &[&str]) -> bool {
    name.rsplit_once('.').is_some_and(|(s, e)| same_name(s, stem) && extensions.iter().any(|x| x.eq_ignore_ascii_case(e)))
}

// ---- the game's own files ----

/// Lists that cite other files.
const LISTS: &[&str] = &["cue", "m3u", "toc", "ccd", "mds", "gdi"];
/// What an emulator looks for beside the game, `<name>.<extension>`: the protection of a PlayStation
/// disc, the patches RetroArch applies.
const BESIDE: &[&str] = &["sbi", "lsd", "ips", "bps", "ups"];

/// What a list cites, as it is written there.
fn cited(list: &Path) -> io::Result<Vec<String>> {
    let kind = ext(&list.to_string_lossy());
    if matches!(kind.as_str(), "ccd" | "mds") {
        // these name nothing: the image has the name of the list
        let stem = list.file_stem().map(|s| s.to_string_lossy().into_owned()).unwrap_or_default();
        let wanted: &[&str] = if kind == "ccd" { &["img", "sub", "cue"] } else { &["mdf"] };
        let dir = list.parent().unwrap_or(Path::new(""));
        return Ok(names_in(dir)?.into_iter().filter(|(n, d)| !d && named(n, &stem, wanted)).map(|(n, _)| n).collect());
    }
    // a list is a short text; the bytes of an old one may be of any code page
    let bytes = std::fs::read(list)?;
    let text = String::from_utf8_lossy(&bytes);
    let text = text.trim_start_matches('\u{feff}');
    let quoted = |l: &str| l.split('"').nth(1).map(str::to_string);
    Ok(text
        .lines()
        .map(str::trim)
        .filter_map(|l| match kind.as_str() {
            "m3u" => (!l.is_empty() && !l.starts_with('#')).then(|| l.split('|').next().unwrap_or(l).to_string()),
            "cue" => {
                let rest = l.get(..5).filter(|k| k.eq_ignore_ascii_case("FILE ")).map(|_| l[5..].trim())?;
                // FILE name BINARY, without the quotes
                quoted(rest).or_else(|| rest.rsplit_once(' ').map(|(n, _)| n.trim().to_string()))
            }
            "toc" => ["FILE", "DATAFILE", "AUDIOFILE"].iter().any(|k| l.starts_with(k)).then(|| quoted(l)).flatten(),
            _ => quoted(l).or_else(|| l.split_whitespace().nth(4).map(str::to_string)),
        })
        .collect())
}

/// Whether the list `from` cites the file `file`, both in the folder of the system. A path that leaves
/// that folder may come back to it, and one from the root of a card is known by its end only: here a
/// doubt is a yes.
fn cites(from: &str, cited: &str, file: &str) -> bool {
    let cited = cited.replace('\\', "/");
    if cited.starts_with('/') || cited.contains(':') {
        return same_name(base(&cited), base(file));
    }
    let mut parts: Vec<&str> = from.split('/').collect();
    parts.pop();
    for c in cited.split('/') {
        match c {
            "" | "." => {}
            ".." if parts.is_empty() => return same_name(base(&cited), base(file)),
            ".." => {
                parts.pop();
            }
            n => parts.push(n),
        }
    }
    same_name(&parts.join("/"), file)
}

/// `cited` of the list `from`, both in the folder of the system. None when it leaves it.
fn cited_path(from: &str, cited: &str) -> Option<String> {
    let cited = cited.replace('\\', "/");
    let mut parts: Vec<String> = Path::new(from).parent().map(|p| p.components().map(|c| c.as_os_str().to_string_lossy().into_owned()).collect()).unwrap_or_default();
    for c in Path::new(&cited).components() {
        match c {
            Component::Normal(n) => parts.push(n.to_string_lossy().into_owned()),
            Component::CurDir => {}
            _ => return None,
        }
    }
    Some(parts.join("/"))
}

/// The file of the list and every one it cites, that is there. `dir` is the folder of the system.
fn rom_files(dir: &Path, path: &str) -> Result<Vec<String>, Refused> {
    let mut v = vec![path.to_string()];
    let mut n = 0;
    while n < v.len() {
        let f = v[n].clone();
        n += 1;
        let mut more = Vec::new();
        if LISTS.contains(&ext(&f).as_str()) {
            for c in cited(&dir.join(&f)).map_err(|e| Refused::Read(e.kind()))? {
                more.push(cited_path(&f, &c).ok_or(Refused::Outside)?);
            }
        }
        // <name>.sbi of each disc; the key of a Tamagotchi is <game with its extension>.key
        let (folder, stem) = (Path::new(&f).parent().unwrap_or(Path::new("")).to_path_buf(), Path::new(&f).file_stem().unwrap_or_default().to_string_lossy().into_owned());
        for (n, is_dir) in names_in(&dir.join(&folder)).map_err(|e| Refused::Read(e.kind()))? {
            if !is_dir && (named(&n, &stem, BESIDE) || same_name(&n, &format!("{}.key", base(&f)))) {
                more.push(folder.join(n).to_string_lossy().into_owned());
            }
        }
        for m in more {
            if !v.iter().any(|x| same_name(x, &m)) && dir.join(&m).is_file() {
                v.push(m);
            }
        }
    }
    Ok(v)
}

/// The files of `set` that a list outside it cites too: whose list, and the file.
fn cited_by_others(dir: &Path, set: &[String]) -> io::Result<Vec<(String, String)>> {
    let mut v = Vec::new();
    for f in files_under(dir)? {
        if LISTS.contains(&ext(&f).as_str()) && !f.starts_with('.') && !set.iter().any(|s| same_name(s, &f)) {
            for c in cited(&dir.join(&f))? {
                v.extend(set.iter().filter(|s| cites(&f, &c, s)).map(|s| (f.clone(), s.clone())));
            }
        }
    }
    Ok(v)
}

// ---- the code of the disc ----

/// How PPSSPP, or the Saturn of the R36S, names what it writes for a game.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct Code {
    /// the start of the name of its states, up to `_<slot>`
    pub states: String,
    pub slots: u32,
}

impl Code {
    /// From what the emulator said when the game opened (`state=<folder>/<code>_{slot}.<ext>`).
    pub fn of_info(text: &str) -> Option<Code> {
        let get = |k: &str| text.lines().find_map(|l| l.strip_prefix(k));
        let states = base(get("state=")?).split_once("_{slot}.")?.0.to_string();
        let ok = !states.is_empty() && !states.starts_with('.') && !states.chars().any(|c| c.is_control() || c == '/');
        ok.then(|| Code { states, slots: get("slots=").and_then(|s| s.parse().ok()).unwrap_or(1) })
    }

    /// The code of a PSP game alone: `<DISC_ID>_<version>`.
    fn disc(&self) -> &str {
        self.states.split('_').next().unwrap_or(&self.states)
    }
}

fn codes_file(root: &Root, system: &str) -> PathBuf {
    root.lume().join("codes").join(format!("{system}.toml"))
}

fn codes(root: &Root, system: &str) -> BTreeMap<String, Code> {
    states::read_kept(&codes_file(root, system)).unwrap_or_default()
}

/// [`codes`], for what deletes: a card that does not read is an error. A table that is damaged is an empty
/// one, and then every game that was played is a doubt ([`doubts`]).
fn codes_read(root: &Root, system: &str) -> io::Result<BTreeMap<String, Code>> {
    match states::read_kept(&codes_file(root, system)) {
        Err(e) if e.kind() == io::ErrorKind::InvalidData => Ok(BTreeMap::new()),
        r => r,
    }
}

/// Keeps the code of a game that was just played. The same code is not written again.
pub fn record_code(root: &Root, system: &str, path: &str, code: &Code) -> io::Result<()> {
    let mut all: BTreeMap<String, Code> = states::read_to_add(&codes_file(root, system))?;
    if all.get(path) == Some(code) {
        return Ok(());
    }
    all.insert(path.into(), code.clone());
    crate::atomic::write(&codes_file(root, system), toml::to_string(&all).expect("codes serialize").as_bytes())
}

const PSP: &str = "saves/psp/ppsspp/PSP";
const SATURN: &str = "saves/saturn/.yabasanshiro";

/// The emulator of the game names by the code of the disc.
fn by_code(system: &str, arch: &str) -> bool {
    system == "psp" || (system == "saturn" && arch == "aarch64")
}

// ---- saves ----

/// `<name>.<extension>` in the folder of the saves, whatever the system.
const SAVES: &[&str] = &["srm", "rtc", "flash", "sram", "fs", "nv", "tama", "pdzsav", "tgo", "cnv", "colsav", "mtsav", "smsav"];
/// The folders FBNeo and MAME 2003-Plus make in the folder of the saves.
const ARCADE: &[&str] = &["fbneo", "mame2003-plus/nvram", "mame2003-plus/hi", "mame2003-plus/cfg", "mame2003-plus/memcard", "mame2003-plus/diff"];
/// The memory cards and the backup memory of the Sega CD: `scd_U.brm`, `64bit_cart.brm`.
fn shared_name(system: &str, name: &str) -> bool {
    let n = name.to_lowercase();
    match system {
        "segacd" => n.ends_with(".brm"),
        "psx" => n == "pcsx-card2.mcd",
        "msx" | "msx2" | "colecovision" => n.ends_with(".cmos") || n == "s1985.sram" || n == "pac.sram",
        _ => false,
    }
}

/// blueMSX names what a game in a `.zip` writes after the file inside.
fn msx_zip(system: &str, path: &str) -> bool {
    matches!(system, "msx" | "msx2" | "colecovision") && matches!(ext(path).as_str(), "zip" | "7z")
}

/// The save files of a game on a card, and the ones it shares.
#[derive(Debug, Default, Clone, PartialEq, Eq)]
pub struct Saves {
    pub own: Vec<String>,
    /// only what an emulator would read if the save were not there: never copied, deleted with it
    pub spare: Vec<String>,
    pub shared: Vec<String>,
    /// there may be one, but which is not known
    pub unknown: bool,
}

/// The names (without the extension) and the disks (with it) a game's save may have.
fn save_names(known: &Root, g: &Game, set: &[String]) -> (Vec<String>, Vec<String>) {
    let (_, stem) = folder_and_stem(&g.system.id, g.path);
    let mut disks: Vec<String> = set.iter().map(|f| base(f).to_string()).collect();
    if !msx_zip(&g.system.id, g.path) {
        return (vec![stem], disks);
    }
    let inside = crate::linkfit::name_in_zip(&known.rom(&g.system.id, g.path), &g.system.extensions);
    disks.extend(inside.clone());
    let inner = inside.as_deref().and_then(|n| Path::new(n).file_stem()).map(|s| s.to_string_lossy().into_owned());
    (std::iter::once(stem).chain(inner).collect(), disks)
}

pub fn saves(root: &Root, g: &Game) -> io::Result<Saves> {
    saves_beside(root, None, g)
}

/// [`saves`] of a card that may have the save and not the game, which is then on the card `other`.
pub fn saves_beside(root: &Root, other: Option<&Root>, g: &Game) -> io::Result<Saves> {
    let k = other.map_or(root, |o| known(root, o, g));
    let set = rom_files(&k.roms().join(&g.system.id), g.path).unwrap_or_else(|_| vec![g.path.into()]);
    saves_of(root, k, g, &set)
}

/// What the files of a game take on its card.
pub fn rom_size(root: &Root, g: &Game) -> u64 {
    let set = rom_files(&root.roms().join(&g.system.id), g.path).unwrap_or_else(|_| vec![g.path.into()]);
    set.iter().filter_map(|f| size(root, &format!("roms/{}/{f}", g.system.id)).ok()).sum()
}

/// The names of the save and of the states of the game all begin with the name of its file, so a look
/// at the names of the card says whether there is one.
pub fn named_by_file(g: &Game) -> bool {
    !by_code(&g.system.id, g.arch) && !msx_zip(&g.system.id, g.path) && !LISTS.contains(&ext(g.path).as_str())
}

/// The save of the game on the card `root`; `known` is the card that has the game, for its code and
/// for what is inside its `.zip`.
fn saves_of(root: &Root, known: &Root, g: &Game, set: &[String]) -> io::Result<Saves> {
    let id = g.system.id.as_str();
    let mut s = Saves::default();
    if id == "psp" {
        let dir = format!("{PSP}/SAVEDATA");
        let folders = names_in(&root.dir.join(&dir))?;
        match codes(known, id).get(g.path) {
            Some(code) => {
                for (n, _) in folders.iter().filter(|(n, d)| *d && n.starts_with(code.disc())) {
                    s.own.extend(files_under(&root.dir.join(&dir).join(n))?.into_iter().map(|f| format!("{dir}/{n}/{f}")));
                }
            }
            None => s.unknown = !folders.is_empty(),
        }
        return Ok(s);
    }
    let (folder, stem) = folder_and_stem(id, g.path);
    let dir = format!("saves/{folder}");
    let (stems, disks) = save_names(known, g, set);
    for (n, is_dir) in names_in(&root.dir.join(&dir))? {
        let path = format!("{dir}/{n}");
        if is_dir {
            // PrBoom: a folder with the name of the game
            if id == "doom" && same_name(&n, &stem) {
                s.own.extend(files_under(&root.dir.join(&path))?.into_iter().map(|f| format!("{path}/{f}")));
            }
        } else if stems.iter().any(|x| named(&n, x, SAVES)) || disks.iter().any(|d| same_name(&n, &format!("{d}.sav"))) {
            s.own.push(path);
        } else if id == "tamagotchi" && SAVES.iter().any(|e| n.to_lowercase().starts_with(&format!("{}.{e}.", stem.to_lowercase()))) {
            s.spare.push(path);
        } else if shared_name(id, &n) {
            s.shared.push(path);
        }
    }
    if g.system.romset.is_some() {
        for sub in ARCADE {
            for (n, is_dir) in names_in(&root.dir.join(&dir).join(sub))? {
                let mine = n.rsplit_once('.').map_or(n.as_str(), |(s, _)| s);
                if !is_dir && same_name(mine, &stem) {
                    s.own.push(format!("{dir}/{sub}/{n}"));
                }
            }
        }
        let common = format!("{dir}/fbneo/shared.memcard");
        if root.dir.join(&common).is_file() {
            s.shared.push(common);
        }
    }
    if id == "saturn" {
        let all = format!("{SATURN}/backup.bin");
        if root.dir.join(&all).is_file() {
            s.shared.push(all);
        }
    }
    Ok(s)
}

// ---- whose save it is ----

/// Files that are no game, whatever the system: what may lie beside a game with its name.
const NO_GAME: &[&str] = &["txt", "nfo", "xml", "png", "jpg", "jpeg", "gif", "webp", "bmp", "pdf", "mp4", "avi", "mkv", "dat", "sbi", "lsd", "ips", "bps", "ups", "key", "srm", "sav", "sub", "cht", "opt", "cfg", "md5", "sha1", "bak"];

/// The files of the card in a folder of the name `folder`, of any system, that may be a game, as
/// `<system>/<path>`: the emulators name a save by the last folder only. What is in a port is none.
fn beside_everywhere(root: &Root, folder: &str) -> io::Result<Vec<String>> {
    let roms = root.roms();
    let mut v = Vec::new();
    // folders still to look in, relative to `roms`
    let mut todo: Vec<String> = names_in(&roms)?.into_iter().filter(|(n, d)| *d && !n.starts_with('.') && !crate::gameid::is_port(n)).map(|(n, _)| n).collect();
    while let Some(dir) = todo.pop() {
        let here = same_name(base(&dir), folder);
        for (n, is_dir) in names_in(&roms.join(&dir))? {
            let path = format!("{dir}/{n}");
            if n.starts_with('.') {
                continue;
            } else if is_dir {
                if path.matches('/').count() < 9 {
                    todo.push(path);
                }
            } else if here && n.contains('.') && !NO_GAME.contains(&ext(&n).as_str()) {
                v.push(path);
            }
        }
    }
    v.sort();
    Ok(v)
}

/// The other games of the card `root` that use the save and the states of `g`: the emulators name them
/// by the last folder and the name of the game, whatever the system and the extension, or by the code of
/// the disc. `set` are the files of `g`; `known` is the card that has it. As `<system>/<path>`.
fn sharers(root: &Root, known: &Root, g: &Game, set: &[String]) -> io::Result<Vec<String>> {
    let id = g.system.id.as_str();
    let mut v = Vec::new();
    if by_code(id, g.arch) {
        if let Some(mine) = codes_read(known, id)?.get(g.path) {
            let same = |c: &Code| if id == "psp" { c.disc() == mine.disc() } else { c.states == mine.states };
            v.extend(codes_read(root, id)?.into_iter().filter(|(p, c)| !same_name(p, g.path) && same(c) && root.rom(id, p).is_file()).map(|(p, _)| format!("{id}/{p}")));
        }
        if id == "psp" {
            return Ok(v);
        }
    }
    let (folder, _) = folder_and_stem(id, g.path);
    let (stems, disks) = save_names(known, g, set);
    let mine = |stem: &str| stems.iter().any(|s| same_name(s, stem));
    for path in beside_everywhere(root, &folder)? {
        let n = base(&path);
        let own = path.strip_prefix(id).and_then(|p| p.strip_prefix('/'));
        if own.is_some_and(|p| set.iter().any(|f| same_name(f, p)) || !g.system.accepts(n)) {
            continue;
        }
        let same = mine(n.rsplit_once('.').map_or(n, |(s, _)| s)) || matches!(path.split('/').next(), Some("msx" | "msx2" | "colecovision")) && {
            // blueMSX names a save by the file inside the archive, and by each disk of a list
            let disk = |d: &str| disks.iter().any(|x| same_name(x, d));
            let file = root.roms().join(&path);
            disk(n) || match ext(n).as_str() {
                // one that does not read is a doubt
                "zip" => crate::zipnames::entries(&file).is_none_or(|v| v.iter().map(|e| base(&e.name)).any(|e| disk(e) || mine(e.rsplit_once('.').map_or(e, |(s, _)| s)))),
                // not looked into
                "7z" => true,
                e if LISTS.contains(&e) => cited(&file)?.iter().any(|c| disk(base(&c.replace('\\', "/")))),
                _ => false,
            }
        };
        if same {
            v.push(path);
        }
    }
    v.sort();
    Ok(v)
}

/// The games of the list of a system that were played, by their paths.
fn played(root: &Root, id: &str) -> io::Result<Vec<String>> {
    let bytes = match std::fs::read(root.roms().join(id).join("gamelist.xml")) {
        Err(e) if e.kind() == io::ErrorKind::NotFound => return Ok(Vec::new()),
        r => r?,
    };
    let text = String::from_utf8_lossy(&bytes);
    let field = |g: &str, name: &str| {
        let rest = &g[g.find(&format!("<{name}>"))? + name.len() + 2..];
        Some(rest[..rest.find('<')?].trim().to_string())
    };
    let plain = |s: String| s.replace("&lt;", "<").replace("&gt;", ">").replace("&quot;", "\"").replace("&apos;", "'").replace("&#39;", "'").replace("&amp;", "&");
    Ok(text
        .split("<game")
        .filter(|g| field(g, "playcount").is_some_and(|n| n != "0" && !n.is_empty()) || field(g, "lastplayed").is_some_and(|t| !t.is_empty()))
        .filter_map(|g| field(g, "path"))
        .map(|p| plain(p).trim_start_matches("./").to_string())
        .collect())
}

/// The games of the card `root` that may use the save of `g`, named by the code of the disc: they were
/// played, and their code was never recorded. Playing one of them once settles it.
fn doubts(root: &Root, known: &Root, g: &Game) -> io::Result<Vec<String>> {
    let id = g.system.id.as_str();
    if !by_code(id, g.arch) || !codes_read(known, id)?.contains_key(g.path) {
        return Ok(Vec::new());
    }
    let all = codes_read(root, id)?;
    Ok(played(root, id)?.into_iter().filter(|p| !same_name(p, g.path) && !all.contains_key(p) && root.rom(id, p).is_file()).map(|p| format!("{id}/{p}")).collect())
}

/// Who may lose something when the save or the states of `g` leave the card `root`.
fn users(root: &Root, known: &Root, g: &Game, set: &[String]) -> io::Result<Vec<String>> {
    let mut v = sharers(root, known, g, set)?;
    v.extend(doubts(root, known, g)?);
    Ok(v)
}

/// The other game that uses, or may use, the save and the states of `g` on its card, if any.
pub fn shared_with(root: &Root, other: Option<&Root>, g: &Game) -> io::Result<Option<String>> {
    let k = other.map_or(root, |o| known(root, o, g));
    let set = rom_files(&k.roms().join(&g.system.id), g.path).unwrap_or_else(|_| vec![g.path.into()]);
    Ok(users(root, k, g, &set)?.into_iter().next())
}

/// Refuses what would take the save or the states from another game: of the destination, where they are
/// replaced, or of the origin, which they leave.
fn alone_there(a: &Root, b: &Root, k: &Root, g: &Game, set: &[String], moving: bool) -> Result<(), Refused> {
    let mut all = sharers(b, k, g, set).map_err(|e| Refused::Read(e.kind()))?;
    if moving {
        all.extend(users(a, k, g, set).map_err(|e| Refused::Read(e.kind()))?);
    }
    match all.into_iter().next() {
        Some(other) => Err(Refused::SharedWith(other)),
        None => Ok(()),
    }
}

// ---- states ----

/// A save state: its slot, its file and its picture.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct State {
    pub key: String,
    pub file: String,
    pub picture: Option<String>,
}

/// Where the states of a game are, and their names.
#[derive(Debug, Clone, PartialEq, Eq)]
enum Naming {
    /// `<prefix>.state<N>`, the prefix relative to the card
    RetroArch(String),
    /// `<dir>/<code>_<N>.<ext>` with the picture beside it, N below `slots`
    Coded { dir: String, code: Code, ext: &'static str, picture: &'static str },
}

impl Naming {
    fn of(root: &Root, g: &Game) -> Option<Naming> {
        let id = g.system.id.as_str();
        if by_code(id, g.arch) {
            let code = codes(root, id).remove(g.path)?;
            return Some(match id {
                "psp" => Naming::Coded { dir: format!("{PSP}/PPSSPP_STATE"), code, ext: "ppst", picture: "jpg" },
                _ => Naming::Coded { dir: SATURN.into(), code, ext: "yss", picture: "png" },
            });
        }
        let (folder, stem) = folder_and_stem(id, g.path);
        Some(Naming::RetroArch(format!("states/{folder}/{stem}")))
    }

    fn file(&self, key: &str) -> Option<String> {
        match self {
            Naming::RetroArch(p) => states::state_file(Path::new(p), key).map(|f| f.to_string_lossy().into_owned()),
            Naming::Coded { dir, code, ext, .. } => Some(format!("{dir}/{}_{key}.{ext}", code.states)),
        }
    }

    fn picture(&self, key: &str) -> Option<String> {
        match self {
            Naming::RetroArch(p) => states::picture_file(Path::new(p), key).map(|f| f.to_string_lossy().into_owned()),
            Naming::Coded { dir, code, picture, .. } => Some(format!("{dir}/{}_{key}.{picture}", code.states)),
        }
    }

    fn existing(&self, root: &Root) -> Vec<State> {
        let keys: Vec<String> = match self {
            Naming::RetroArch(p) => states::existing(&root.dir.join(p)).into_iter().map(|s| s.key).collect(),
            Naming::Coded { code, .. } => (0..code.slots).map(|n| n.to_string()).collect(),
        };
        keys.into_iter()
            .filter_map(|key| {
                let file = self.file(&key).filter(|f| root.dir.join(f).is_file())?;
                Some(State { picture: self.picture(&key).filter(|p| root.dir.join(p).is_file()), key, file })
            })
            .collect()
    }

    fn slots(&self) -> u32 {
        match self {
            Naming::RetroArch(_) => u32::MAX,
            Naming::Coded { code, .. } => code.slots,
        }
    }
}

/// The states of a game on a card; none when they are named by a code not known yet.
pub fn states(root: &Root, g: &Game) -> Vec<State> {
    states_beside(root, None, g)
}

/// [`states`] of a card that may have them and not the game, which is then on the card `other`.
pub fn states_beside(root: &Root, other: Option<&Root>, g: &Game) -> Vec<State> {
    let k = other.map_or(root, |o| known(root, o, g));
    Naming::of(k, g).map(|n| n.existing(root)).unwrap_or_default()
}

/// The card has a save or states that may be of the game: which, only its code says, and it was never
/// opened with this version.
pub fn unknown(root: &Root, g: &Game) -> bool {
    let id = g.system.id.as_str();
    by_code(id, g.arch) && !codes(root, id).contains_key(g.path) && (has_states(root, id) || saves(root, g).is_ok_and(|s| s.unknown))
}

// ---- a second copy ----

/// Whether a copy on a card that has the game opens and has its own save (the table of 1.2).
fn twin(g: &Game) -> Result<(), Refused> {
    let id = g.system.id.as_str();
    let refused = g.system.romset.is_some() || matches!(id, "segacd" | "psp" | "love") || by_code(id, g.arch) || msx_zip(id, g.path);
    if refused { Err(Refused::Twin) } else { Ok(()) }
}

/// "Game X 2" without its number, for a game that is a copy already.
fn without_number(stem: &str) -> &str {
    match stem.rsplit_once(' ') {
        Some((s, n)) if !s.is_empty() && !n.is_empty() && n.bytes().all(|b| b.is_ascii_digit()) => s,
        _ => stem,
    }
}

/// The numbers of the copies.
const NUMBERS: std::ops::RangeInclusive<u32> = 2..=999;

/// `<stem> N` that no game, save, state or option of the card uses, in the folder `folder`.
fn free_stem(place: &Place, system: &str, dir: &str, folder: &str, stem: &str) -> io::Result<Option<String>> {
    let root = &place.root;
    let mut used: Vec<String> = Vec::new();
    let mut add = |p: PathBuf| -> io::Result<()> {
        used.extend(names_in(&p)?.into_iter().map(|(n, _)| n.to_lowercase()));
        Ok(())
    };
    add(root.roms().join(system).join(dir))?;
    // a game of another system in a folder of this name would share the save
    used.extend(beside_everywhere(root, folder)?.iter().map(|p| base(p).to_lowercase()));
    let mut add = |p: PathBuf| -> io::Result<()> {
        used.extend(names_in(&p)?.into_iter().map(|(n, _)| n.to_lowercase()));
        Ok(())
    };
    add(root.saves().join(folder))?;
    for sub in ARCADE {
        add(root.saves().join(folder).join(sub))?;
    }
    add(root.states().join(folder))?;
    add(root.saves().join(savecopy::DIR_NAME).join(folder))?;
    for f in setting_folders(&place.config)? {
        add(place.config.join(f))?;
    }
    Ok(NUMBERS.map(|n| format!("{stem} {n}")).find(|s| {
        let (alone, dot) = (s.to_lowercase(), format!("{}.", s.to_lowercase()));
        !used.iter().any(|u| *u == alone || u.starts_with(&dot))
    }))
}

/// A folder name nothing of the card uses: RetroArch names saves and states by the last folder only,
/// so two systems with a folder of the same name share them.
fn free_folder(root: &Root, systems: &[String], stem: &str) -> io::Result<Option<String>> {
    fn folders(dir: &Path, depth: u32, out: &mut BTreeSet<String>) -> io::Result<()> {
        for (n, is_dir) in names_in(dir)? {
            if is_dir && depth > 0 {
                folders(&dir.join(&n), depth - 1, out)?;
            }
            // a file of that name is in the way too
            if is_dir || depth == ROM_DEPTH - 1 {
                out.insert(n.to_lowercase());
            }
        }
        Ok(())
    }
    const ROM_DEPTH: u32 = 9;
    let mut used: BTreeSet<String> = systems.iter().map(|s| s.to_lowercase()).collect();
    folders(&root.roms(), ROM_DEPTH, &mut used)?;
    for d in [root.saves(), root.states(), root.saves().join(savecopy::DIR_NAME)] {
        used.extend(names_in(&d)?.into_iter().map(|(n, _)| n.to_lowercase()));
    }
    Ok(NUMBERS.map(|n| format!("{stem} {n}")).find(|s| !used.contains(&s.to_lowercase())))
}

/// The folders with an options file per game: `<core>` and `remaps/<core>`.
fn setting_folders(config: &Path) -> io::Result<Vec<String>> {
    let mut v = Vec::new();
    for (n, is_dir) in names_in(config)? {
        if is_dir && n == "remaps" {
            v.extend(names_in(&config.join(&n))?.into_iter().filter(|(_, d)| *d).map(|(m, _)| format!("remaps/{m}")));
        } else if is_dir {
            v.push(n);
        }
    }
    Ok(v)
}

// ---- the plan of a copy ----

/// Where the copy of a file goes.
enum Rename {
    Same,
    /// another name in the same folder: from, to
    Stem(String, String),
    /// the same names in this new folder of the system
    Folder(String),
}

impl Rename {
    /// A file of the game, in the folder of the system.
    fn rom(&self, path: &str) -> String {
        match self {
            Rename::Same => path.into(),
            Rename::Stem(a, b) => {
                let (dir, name) = path.rsplit_once('/').map_or(("", path), |(d, n)| (d, n));
                let new = format!("{b}{}", name.get(a.len()..).unwrap_or_default());
                if dir.is_empty() { new } else { format!("{dir}/{new}") }
            }
            // what the list cites keeps its place beside it
            Rename::Folder(b) => format!("{b}/{path}"),
        }
    }

    /// `saves/<folder>/<stem>...` or `states/<folder>/<stem>...`
    fn save(&self, path: &str) -> String {
        let mut p = path.splitn(3, '/');
        let (Some(top), Some(folder), Some(rest)) = (p.next(), p.next(), p.next()) else { return path.into() };
        match self {
            Rename::Same => path.into(),
            Rename::Stem(a, b) => format!("{top}/{folder}/{b}{}", rest.get(a.len()..).unwrap_or_default()),
            Rename::Folder(b) => format!("{top}/{b}/{rest}"),
        }
    }
}

fn size(root: &Root, path: &str) -> Result<u64, Refused> {
    root.dir.join(path).metadata().map(|m| m.len()).map_err(|e| Refused::Read(e.kind()))
}

fn same_bytes(a: &Path, b: &Path) -> bool {
    let len = |p: &Path| p.metadata().ok().filter(|m| m.is_file()).map(|m| m.len());
    len(a).is_some() && len(a) == len(b) && std::fs::read(a).ok() == std::fs::read(b).ok()
}

/// Copies and moves of a game, with everything of it. `systems` are the ids of the catalog. Reads
/// only: the caller looks at the room ([`crate::cardjob::check_room`]) and asks the player.
pub fn plan(from: &Place, to: &Place, g: &Game, moving: bool, systems: &[String]) -> Result<Plan, Refused> {
    let read = |e: io::Error| Refused::Read(e.kind());
    let id = g.system.id.as_str();
    if crate::gameid::is_port(id) {
        return Err(Refused::Port);
    }
    let (a, b) = (&from.root, &to.root);
    let same_card = a.dir == b.dir;
    let (from_dir, to_dir) = (a.roms().join(id), b.roms().join(id));
    let set = rom_files(&from_dir, g.path)?;
    let others = if moving { cited_by_others(&from_dir, &set).map_err(read)? } else { Vec::new() };
    if let Some((list, _)) = others.iter().find(|(_, f)| *f == g.path) {
        return Err(Refused::PartOf(list.clone()));
    }
    let (folder, stem) = folder_and_stem(id, g.path);
    let dir = Path::new(g.path).parent().map(|p| p.to_string_lossy().into_owned()).unwrap_or_default();
    // the destination has the game, a part of it, or another file that would use its save
    let there = same_card
        || !sharers(b, a, g, &set).map_err(read)?.is_empty()
        || set.iter().any(|f| to_dir.join(f).exists())
        || names_in(&to_dir.join(&dir)).map_err(read)?.iter().any(|(n, d)| !d && g.system.accepts(n) && same_name(&folder_and_stem(id, n).1, &stem));
    let clean = if g.copied { without_number(&stem) } else { &stem };
    let rename = if !there {
        Rename::Same
    } else {
        twin(g)?;
        // a loose file, with what has its name; a list names files that must keep their names
        let mine = format!("{}.", stem.to_lowercase());
        let loose = set.len() == 1 || !LISTS.contains(&ext(g.path).as_str()) && set.iter().all(|f| base(f).to_lowercase().starts_with(&mine));
        if loose {
            Rename::Stem(stem.clone(), free_stem(to, id, &dir, &folder, clean).map_err(read)?.ok_or(Refused::Twin)?)
        } else {
            Rename::Folder(free_folder(b, systems, clean).map_err(read)?.ok_or(Refused::Twin)?)
        }
    };
    // a set in its own folder keeps its files together: only what is beside the list moves
    let inner = |f: &str| match (&rename, dir.is_empty()) {
        (Rename::Folder(..), false) => f.strip_prefix(&format!("{dir}/")).unwrap_or(f).to_string(),
        _ => f.to_string(),
    };
    let mut p = Parts::new(a, b);
    let item = |f: &str, t: String| -> Result<Item, Refused> { Ok(Item { from: f.into(), to: t, size: size(a, f)?, over: None }) };
    let here = p.save(a, g, &set, &rename)?;
    if !same_card {
        let main = matches!(id, "segacd" | "saturn");
        for f in &here.shared {
            if !b.dir.join(f).exists() {
                p.items.push(item(f, f.clone())?);
            } else if !same_bytes(&a.dir.join(f), &b.dir.join(f)) {
                let n = if main { Note::SharedSave } else { Note::SharedExtra };
                if !p.notes.contains(&n) {
                    p.notes.push(n);
                }
            }
        }
        if id == "love" {
            p.notes.push(Note::SaveElsewhere);
        }
        if g.system.romset.is_some() {
            p.notes.push(Note::Parent);
        }
    }

    let states = states(a, g);
    if !here.unknown && unknown(a, g) {
        p.notes.push(Note::SaveUnknown);
    }
    p.states(a, g, &states, &rename)?;

    // the pictures of the list
    let (pictures, media) = media_items(a, b, id, &g.media)?;
    p.items.extend(pictures);
    // the table of keys of this very game (by its bytes), if the destination has none
    if !same_card && g.system.key_map.is_some() {
        if let Some(k) = crate::keymap::Game::of(&from_dir.join(g.path)) {
            let f = format!("system/lume/keys/{}.keys", k.code);
            if a.dir.join(&f).is_file() && !b.dir.join(&f).exists() {
                p.items.push(item(&f, f.clone())?);
            }
        }
    }

    // the game, the file of the list the last
    for f in set.iter().rev() {
        p.items.push(item(&format!("roms/{id}/{f}"), format!("roms/{id}/{}", rename.rom(&inner(f))))?);
    }

    let names: BTreeSet<String> = p.items.iter().map(|i| i.to.to_lowercase()).collect();
    if names.len() != p.items.len() {
        // two files would get one name
        return Err(Refused::Outside);
    }

    let mut remove = Vec::new();
    let stays = moving && !p.leaves.is_empty() && !users(a, a, g, &set).map_err(read)?.is_empty();
    if stays {
        p.notes.push(Note::SaveStays);
        p.leaves.clear();
    }
    if moving {
        remove.extend(set.iter().filter(|f| !others.iter().any(|(_, o)| o == *f)).map(|f| format!("roms/{id}/{f}")));
        remove.append(&mut p.leaves);
    }
    let path = rename.rom(&inner(g.path));
    let name = match &rename {
        Rename::Same => g.name.to_string(),
        Rename::Stem(_, n) | Rename::Folder(n) => {
            let number = n.rsplit(' ').next().unwrap_or_default();
            format!("{} {number}", if g.copied { without_number(g.name) } else { g.name })
        }
    };
    Ok(Plan { numbered: there, media, leaves: moving && !stays, ..p.plan(What::Game, id, g.path, path, name, remove) })
}

/// What a plan is of.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum What {
    Game,
    Save,
    State,
}

/// The save and the states of a plan, for the game with everything and for one of them alone.
struct Parts<'a> {
    a: &'a Root,
    b: &'a Root,
    items: Vec<Item>,
    drop: Vec<String>,
    notes: Vec<Note>,
    slots: Vec<(String, String)>,
    old_save: Option<SaveSet>,
    /// what leaves the origin when it is moved
    leaves: Vec<String>,
}

impl<'a> Parts<'a> {
    fn new(a: &'a Root, b: &'a Root) -> Parts<'a> {
        Parts { a, b, items: Vec::new(), drop: Vec::new(), notes: Vec::new(), slots: Vec::new(), old_save: None, leaves: Vec::new() }
    }

    /// The save; `known` is the card that has the game. One that is at the destination is kept first.
    fn save(&mut self, known: &Root, g: &Game, set: &[String], rename: &Rename) -> Result<Saves, Refused> {
        let read = |e: io::Error| Refused::Read(e.kind());
        let (a, b) = (self.a, self.b);
        let here = saves_of(a, known, g, set).map_err(read)?;
        if here.unknown {
            self.notes.push(Note::SaveUnknown);
        }
        let own: Vec<(String, String)> = here.own.iter().map(|f| (f.clone(), rename.save(f))).collect();
        let mut seen = Vec::new();
        if matches!(rename, Rename::Same) && !own.is_empty() {
            // what the game would read there: the same names, or the ones of its code
            let there = saves_of(b, known, g, set).map_err(read)?.own;
            // before they are compared
            for t in &there {
                seen.push((t.clone(), Seen::at(&b.dir.join(t)).map_err(read)?));
            }
            let same = there.len() == own.len() && own.iter().all(|(f, t)| same_bytes(&a.dir.join(f), &b.dir.join(t)));
            if !there.is_empty() && !same {
                self.notes.push(Note::SaveKept);
                self.old_save = Some(save_set(b, g, &there));
                self.drop.extend(there.iter().filter(|t| !own.iter().any(|(_, o)| same_name(o, t))).cloned());
            }
        }
        for (f, t) in own {
            let over = seen.iter().find(|(x, _)| same_name(x, &t)).and_then(|(_, s)| *s);
            self.items.push(Item { size: size(a, &f)?, from: f, to: t, over });
        }
        self.leaves.extend(here.own.iter().cloned());
        Ok(here)
    }

    /// `states` of the game, each to its slot or to the first free one.
    fn states(&mut self, known: &Root, g: &Game, states: &[State], rename: &Rename) -> Result<(), Refused> {
        let (Some(naming), false) = (Naming::of(known, g), states.is_empty()) else { return Ok(()) };
        let (a, b) = (self.a, self.b);
        // one that is there with the same bytes keeps its slot
        let look = |p: &str| Seen::at(&b.dir.join(p)).map_err(|e| Refused::Read(e.kind()));
        // before they are compared
        let mut seen = BTreeMap::new();
        for f in states.iter().flat_map(|s| [naming.file(&s.key), naming.picture(&s.key)]).flatten() {
            seen.insert(f.clone(), look(&f)?);
        }
        let same = |s: &State| naming.file(&s.key).is_some_and(|f| same_bytes(&a.dir.join(&f), &b.dir.join(&f)));
        let there: Vec<State> = if matches!(rename, Rename::Same) { naming.existing(b) } else { Vec::new() };
        let taken: Vec<String> = there.iter().filter(|s| !same(s)).map(|s| s.key.clone()).collect();
        let (moves, left) = free_slots(states, &taken, naming.slots());
        if left > 0 {
            self.notes.push(Note::StatesLeft(left));
        }
        for (s, key) in moves {
            for (f, t) in [(Some(&s.file), naming.file(&key)), (s.picture.as_ref(), naming.picture(&key))] {
                if let (Some(f), Some(t)) = (f, t) {
                    let to = rename.save(&t);
                    // the state of the same bytes, or a picture that lost its state
                    let gives = there.iter().any(|s| s.key == key) || (Some(f) == s.picture.as_ref() && b.dir.join(&to).is_file());
                    let over = match seen.get(&to) {
                        _ if !gives => None,
                        Some(s) => *s,
                        None => look(&to)?,
                    };
                    self.items.push(Item { size: size(a, f)?, from: f.clone(), to, over });
                }
            }
            self.leaves.extend(std::iter::once(s.file.clone()).chain(s.picture.clone()));
            self.slots.push((s.key.clone(), key));
        }
        Ok(())
    }

    fn plan(self, what: What, system: &str, from_path: &str, path: String, name: String, remove: Vec<String>) -> Plan {
        Plan {
            what,
            job: Job { from: self.a.clone(), to: self.b.clone(), items: self.items, drop: self.drop, remove },
            path,
            name,
            numbered: false,
            media: Vec::new(),
            notes: self.notes,
            slots: self.slots,
            leaves: false,
            old_save: self.old_save,
            system: system.into(),
            from_path: from_path.into(),
        }
    }

    /// The plan of the save or of the state alone: the names do not change.
    fn alone(mut self, what: What, g: &Game, moving: bool) -> Plan {
        let remove = if moving { std::mem::take(&mut self.leaves) } else { Vec::new() };
        Plan { leaves: moving, ..self.plan(what, &g.system.id, g.path, g.path.into(), g.name.into(), remove) }
    }
}

/// Of the two cards, the one that says how the save of the game is named: by its code, or by what is
/// inside its `.zip`. The game may be on one of them only.
fn known<'a>(a: &'a Root, b: &'a Root, g: &Game) -> &'a Root {
    let id = g.system.id.as_str();
    let says = |r: &Root| if by_code(id, g.arch) { codes(r, id).contains_key(g.path) } else { r.rom(id, g.path).is_file() };
    if !says(a) && says(b) { b } else { a }
}

/// Copies and moves of the save alone, to the other card. None: the game has no save of its own here
/// (one in a file of many games goes only with the game, to a card that has none).
pub fn plan_save(from: &Place, to: &Place, g: &Game, moving: bool) -> Result<Option<Plan>, Refused> {
    let (a, b) = (&from.root, &to.root);
    let k = known(a, b, g);
    let set = rom_files(&k.roms().join(&g.system.id), g.path).unwrap_or_else(|_| vec![g.path.into()]);
    let mut p = Parts::new(a, b);
    p.save(k, g, &set, &Rename::Same)?;
    if a.dir != b.dir && !p.items.is_empty() {
        alone_there(a, b, k, g, &set, moving)?;
    }
    Ok((a.dir != b.dir && !p.items.is_empty()).then(|| p.alone(What::Save, g, moving)))
}

/// Copies and moves of the state `key` alone, to the other card. None: it is not here. With no free
/// slot there the plan has nothing to copy and says [`Note::StatesLeft`].
pub fn plan_state(from: &Place, to: &Place, g: &Game, key: &str, moving: bool) -> Result<Option<Plan>, Refused> {
    let (a, b) = (&from.root, &to.root);
    let k = known(a, b, g);
    let one: Vec<State> = Naming::of(k, g).map(|n| n.existing(a)).unwrap_or_default().into_iter().filter(|s| s.key == key).collect();
    if a.dir == b.dir || one.is_empty() {
        return Ok(None);
    }
    let mut p = Parts::new(a, b);
    let set = rom_files(&k.roms().join(&g.system.id), g.path).unwrap_or_else(|_| vec![g.path.into()]);
    alone_there(a, b, k, g, &set, moving)?;
    p.states(k, g, &one, &Rename::Same)?;
    Ok(Some(p.alone(What::State, g, moving)))
}

/// The files of the save alone, or of one state, to delete them. Refused when another game uses them.
pub fn removal_save(root: &Root, other: Option<&Root>, g: &Game) -> Result<Vec<String>, Refused> {
    let read = |e: io::Error| Refused::Read(e.kind());
    let s = saves_beside(root, other, g).map_err(read)?;
    if let Some(o) = shared_with(root, other, g).map_err(read)? {
        return Err(Refused::SharedWith(o));
    }
    Ok(s.own.into_iter().chain(s.spare).collect())
}

pub fn removal_state(root: &Root, other: Option<&Root>, g: &Game, key: &str) -> Result<Vec<String>, Refused> {
    if let Some(o) = shared_with(root, other, g).map_err(|e| Refused::Read(e.kind()))? {
        return Err(Refused::SharedWith(o));
    }
    Ok(states_beside(root, other, g).into_iter().filter(|s| s.key == key).flat_map(|s| std::iter::once(s.file).chain(s.picture)).collect())
}

/// The last save of the game that was kept when another one took its place, and how to go back to it:
/// the two change places.
pub fn old_save(root: &Root, other: Option<&Root>, g: &Game) -> io::Result<Option<(SaveSet, savecopy::Copy)>> {
    let set = save_set(root, g, &saves_beside(root, other, g)?.own);
    Ok(set.list().into_iter().next().map(|c| (set, c)))
}

fn has_states(root: &Root, system: &str) -> bool {
    let (dir, e) = if system == "psp" { (format!("{PSP}/PPSSPP_STATE"), "ppst") } else { (SATURN.to_string(), "yss") };
    names_in(&root.dir.join(dir)).is_ok_and(|v| v.iter().any(|(n, _)| ext(n) == e))
}

/// The slot of each state at a destination where `taken` are used: its own, or the first free one.
/// The rest is how many found none.
fn free_slots<'a>(states: &'a [State], taken: &[String], slots: u32) -> (Vec<(&'a State, String)>, usize) {
    let mut used: BTreeSet<String> = taken.iter().cloned().collect();
    // the ones that keep their slot first, so none of them is taken by another
    let (stay, go): (Vec<&State>, Vec<&State>) = states.iter().partition(|s| !used.contains(&s.key));
    let mut v: Vec<(&State, String)> = stay.into_iter().map(|s| (s, s.key.clone())).collect();
    used.extend(v.iter().map(|(_, k)| k.clone()));
    let mut left = 0;
    for s in go {
        match (0..slots).map(|n| n.to_string()).find(|k| !used.contains(k)) {
            Some(k) => {
                used.insert(k.clone());
                v.push((s, k));
            }
            None => left += 1,
        }
    }
    (v, left)
}

/// The pictures of the list: one that is there with the same bytes is used, one with others is left
/// alone and the new one gets a number.
#[allow(clippy::type_complexity)]
fn media_items(a: &Root, b: &Root, id: &str, media: &[(String, String)]) -> Result<(Vec<Item>, Vec<(String, String)>), Refused> {
    let (mut items, mut out): (Vec<Item>, Vec<(String, String)>) = Default::default();
    for (field, path) in media {
        // a picture of the list outside the system's folder is not the game's to take
        if !Path::new(path).components().all(|c| matches!(c, Component::Normal(_))) || !a.rom(id, path).is_file() {
            continue;
        }
        let from = format!("roms/{id}/{path}");
        if let Some(i) = items.iter().find(|i| i.from == from) {
            out.push((field.clone(), i.to[format!("roms/{id}/").len()..].to_string()));
            continue;
        }
        let (stem, e) = path.rsplit_once('.').unwrap_or((path, ""));
        let free = std::iter::once(path.clone()).chain(NUMBERS.map(|n| format!("{stem} {n}.{e}"))).find_map(|p| {
            let there = b.rom(id, &p);
            if same_bytes(&a.rom(id, path), &there) {
                return Some((p, false));
            }
            (!there.exists() && !items.iter().any(|i| i.to == format!("roms/{id}/{p}"))).then_some((p, true))
        });
        if let Some((p, copy)) = free {
            if copy {
                items.push(Item { size: size(a, &from)?, from, to: format!("roms/{id}/{p}"), over: None });
            }
            out.push((field.clone(), p));
        }
    }
    Ok((items, out))
}

/// The save files `files` of a game, for [`SaveSet::backup`] and [`SaveSet::restore`].
fn save_set(root: &Root, g: &Game, files: &[String]) -> SaveSet {
    let (folder, stem) = folder_and_stem(&g.system.id, g.path);
    let folder = if g.system.id == "psp" { "psp".into() } else { folder };
    let under = format!("saves/{folder}/");
    SaveSet::of_files(&root.saves(), &folder, &stem, files.iter().filter_map(|f| f.strip_prefix(&under)).map(PathBuf::from).collect())
}

/// Between the check and the names ([`crate::cardjob::run`]): the save of before is kept, and the
/// choices of the game are written for the copy. All of it is harmless if the copy does not come.
/// The entry of the list is the caller's.
pub fn before_names(p: &Plan, from: &Place, to: &Place, stamp: &str) -> io::Result<()> {
    if let Some(s) = &p.old_save {
        s.backup(stamp).map_err(|e| io::Error::other(e.to_string()))?;
    }
    let (a, b) = (from.root.lume(), to.root.lume());
    if p.what == What::Game {
        crate::options::copy_game(&a, &b, &p.system, &p.from_path, &p.path)?;
        copy_power(from, to, p)?;
        copy_retroarch(from, to, p)?;
    }
    let cores = states::cores(&a, &p.system, &p.from_path);
    for (old, new) in &p.slots {
        match cores.get(old) {
            Some(core) => states::record(&b, &p.system, &p.path, core, &[new])?,
            // not the core of a state that was there before
            None => states::forget(&b, &p.system, &p.path, new)?,
        }
    }
    if let Some(code) = codes(&from.root, &p.system).get(&p.from_path) {
        record_code(&to.root, &p.system, &p.path, code)?;
    }
    Ok(())
}

/// The overclock and performance lines. Card 2 never turns an overclock on (D19), so a copy from it
/// does not either.
fn copy_power(from: &Place, to: &Place, p: &Plan) -> io::Result<()> {
    use crate::power::game_key_of;
    use crate::powerconf::PowerConf;
    let path = to.root.power_conf();
    let src = PowerConf::load(&from.root.power_conf())?;
    let mut dst = PowerConf::load(&path)?;
    let trusted = from.root.card == crate::gameid::Card::One && to.root.card == from.root.card;
    if dst.copy_game(&src, &game_key_of(&p.system, &p.from_path), &game_key_of(&p.system, &p.path), trusted) {
        std::fs::create_dir_all(to.root.lume())?;
        dst.save(&path)?;
    }
    Ok(())
}

/// RetroArch's files for one game: `config/<core>/<name>.opt` and `.cfg`, `remaps/<core>/<name>.rmp`.
fn copy_retroarch(from: &Place, to: &Place, p: &Plan) -> io::Result<()> {
    let (_, a) = folder_and_stem(&p.system, &p.from_path);
    let (_, b) = folder_and_stem(&p.system, &p.path);
    if from.config == to.config && a == b {
        return Ok(());
    }
    for folder in setting_folders(&from.config)? {
        for (n, is_dir) in names_in(&from.config.join(&folder))? {
            if !is_dir && named(&n, &a, &["opt", "cfg", "rmp"]) {
                let data = std::fs::read(from.config.join(&folder).join(&n))?;
                crate::atomic::write(&to.config.join(&folder).join(format!("{b}.{}", ext(&n))), &data)?;
            }
        }
    }
    Ok(())
}

/// After a move: the slots of the states that left are not of any core at the origin.
pub fn after_move(p: &Plan) -> io::Result<()> {
    if !p.leaves {
        return Ok(());
    }
    for (old, _) in &p.slots {
        states::forget(&p.job.from.lume(), &p.system, &p.from_path, old)?;
    }
    Ok(())
}

// ---- removal ----

/// The files that go with a game that is deleted: the game first, then, with `all`, its save and its
/// states, unless another game uses the same ones ([`shared_with`]). `media` are the pictures no other game of the list uses; they go with `all` only.
pub fn removal(root: &Root, g: &Game, all: bool, media: &[String]) -> Result<Vec<String>, Refused> {
    let read = |e: io::Error| Refused::Read(e.kind());
    let id = g.system.id.as_str();
    if crate::gameid::is_port(id) {
        return Err(Refused::Port);
    }
    let dir = root.roms().join(id);
    let set = rom_files(&dir, g.path)?;
    let others = cited_by_others(&dir, &set).map_err(read)?;
    if let Some((list, _)) = others.iter().find(|(_, f)| *f == g.path) {
        return Err(Refused::PartOf(list.clone()));
    }
    let mut v: Vec<String> = set.iter().filter(|f| !others.iter().any(|(_, o)| o == *f)).map(|f| format!("roms/{id}/{f}")).collect();
    if all {
        if users(root, root, g, &set).map_err(read)?.is_empty() {
            let s = saves_of(root, root, g, &set).map_err(read)?;
            v.extend(s.own);
            v.extend(s.spare);
            for s in states(root, g) {
                v.extend(std::iter::once(s.file).chain(s.picture));
            }
        }
        v.extend(media.iter().filter(|m| Path::new(m).components().all(|c| matches!(c, Component::Normal(_)))).map(|m| format!("roms/{id}/{m}")).filter(|m| root.dir.join(m).is_file()));
    }
    Ok(v)
}
