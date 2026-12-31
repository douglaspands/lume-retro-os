//! Core of each save state slot (lume-launcher D7, "registro do lume").
//!
//! RetroArch writes `states/<content folder>/<game>.state<N>` with no core in the path or in
//! the file. After each libretro game, lume-run hands the slots that changed to
//! `lume-index --touch ... --core C --slots 3,auto`, which records them here:
//!
//! ```toml
//! # ROMS/system/lume/states/<system>.toml
//! ["Alpha (USA).sfc"]
//! "3" = "snes9x"
//! auto = "snes9x2005_plus"
//! ```
//!
//! The game menu lists the slots of the effective core; slots of another core only count in
//! "N in another core"; a slot with no record (older than the launcher) is listed for any core.
//!
//! The state files themselves (launcher-adjustments D10): [`existing`] lists the slots of one
//! game with the file date, [`delete`] removes one state and its picture, only inside the
//! game's states folder. Slot keys are RetroArch's: "0" is `<game>.state`, "3" is
//! `<game>.state3`, "auto" is `<game>.state.auto`; the screens show "Slot 1" for "0".

use std::collections::BTreeMap;
use std::io;
use std::path::{Component, Path, PathBuf};
use std::time::SystemTime;

type Registry = BTreeMap<String, BTreeMap<String, String>>;

fn file(root: &Path, system: &str) -> PathBuf {
    root.join("states").join(format!("{system}.toml"))
}

fn read(root: &Path, system: &str) -> Registry {
    read_kept(&file(root, system)).unwrap_or_default()
}

/// A small table of the card, to be written again with one more line: a card that does not read is an
/// error, so what is in the table is not lost.
pub(crate) fn read_kept<T: serde::de::DeserializeOwned + Default>(path: &Path) -> io::Result<T> {
    match std::fs::read(path) {
        Ok(b) => std::str::from_utf8(&b).ok().and_then(|t| toml::from_str(t).ok()).ok_or_else(|| io::ErrorKind::InvalidData.into()),
        Err(e) if e.kind() == io::ErrorKind::NotFound => Ok(T::default()),
        Err(e) => Err(e),
    }
}

/// [`read_kept`] of a table about to be written. One that is damaged (a worn card gives wrong bytes) is
/// kept beside as `<name>.bad`, and a new one begins.
pub(crate) fn read_to_add<T: serde::de::DeserializeOwned + Default>(path: &Path) -> io::Result<T> {
    let damaged = |e: &io::Error| e.kind() == io::ErrorKind::InvalidData;
    // a wrong read may be right the next time
    match read_kept(path).or_else(|e| if damaged(&e) { read_kept(path) } else { Err(e) }) {
        Err(e) if damaged(&e) => {
            let mut bad = path.as_os_str().to_owned();
            bad.push(".bad");
            std::fs::rename(path, bad)?;
            Ok(T::default())
        }
        r => r,
    }
}

/// Records `core` as the core of `slots` of one game. `root` is `ROMS/system/lume`.
pub fn record(root: &Path, system: &str, path: &str, core: &str, slots: &[&str]) -> io::Result<()> {
    if slots.is_empty() || core.is_empty() {
        return Ok(());
    }
    let mut reg: Registry = read_to_add(&file(root, system))?;
    let game = reg.entry(path.to_string()).or_default();
    for s in slots {
        game.insert(s.to_string(), core.to_string());
    }
    crate::atomic::write(&file(root, system), toml::to_string(&reg).expect("registry serializes").as_bytes())
}

/// Recorded core of each slot of one game.
pub fn cores(root: &Path, system: &str, path: &str) -> BTreeMap<String, String> {
    read(root, system).remove(path).unwrap_or_default()
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Slots {
    /// Slots that open with the effective core (recorded for it, or unknown), sorted
    pub usable: Vec<String>,
    /// Slots recorded for another core
    pub other_core: usize,
}

/// Cores that changed their id and kept their state format: (was, is). A state recorded under the
/// old id is the player's and still opens.
const RENAMED: &[(&str, &str)] = &[("fceumm", "fceumm_lume")];

fn same_core(recorded: &str, core: &str) -> bool {
    recorded == core || RENAMED.contains(&(recorded, core))
}

/// Splits the existing `slots` of a game by the effective `core`.
pub fn usable(existing: &[String], recorded: &BTreeMap<String, String>, core: &str) -> Slots {
    let mut usable: Vec<String> = Vec::new();
    let mut other_core = 0;
    for s in existing {
        match recorded.get(s) {
            Some(c) if !same_core(c, core) => other_core += 1,
            _ => usable.push(s.clone()),
        }
    }
    usable.sort_by_key(|s| s.parse::<u32>().unwrap_or(u32::MAX));
    Slots { usable, other_core }
}

/// Removes the record of one slot (after the slot was deleted).
pub fn forget(root: &Path, system: &str, path: &str, slot: &str) -> io::Result<()> {
    let mut reg: Registry = read_to_add(&file(root, system))?;
    let Some(game) = reg.get_mut(path) else { return Ok(()) };
    if game.remove(slot).is_none() {
        return Ok(());
    }
    if game.is_empty() {
        reg.remove(path);
    }
    crate::atomic::write(&file(root, system), toml::to_string(&reg).expect("registry serializes").as_bytes())
}

/// A slot number as RetroArch writes it: digits, no leading zero (bounded, so it parses).
fn canonical_number(s: &str) -> bool {
    !s.is_empty() && s.len() <= 9 && s.bytes().all(|b| b.is_ascii_digit()) && !s.starts_with('0')
}

/// The suffix of a slot's state file after the game's name; None for an invalid key.
fn suffix(key: &str) -> Option<String> {
    match key {
        "auto" => Some(".state.auto".into()),
        "0" => Some(".state".into()),
        n if canonical_number(n) => Some(format!(".state{n}")),
        _ => None,
    }
}

/// The game's name in the states folder (the last part of the prefix), when it is a plain
/// file name.
fn base(prefix: &Path) -> Option<&str> {
    let b = prefix.file_name()?.to_str()?;
    (!b.is_empty() && b != "." && b != ".." && !b.contains('/')).then_some(b)
}

/// The slot key of a file name of the states folder, for the game `base`; None for any other
/// file (pictures, other games, names RetroArch does not write).
fn key_of(base: &str, name: &str) -> Option<String> {
    // the cards make no difference of case
    let (mine, rest) = (name.get(..base.len())?, name.get(base.len()..)?);
    if mine.to_lowercase() != base.to_lowercase() {
        return None;
    }
    match rest.strip_prefix(".state")? {
        "" => Some("0".into()),
        ".auto" => Some("auto".into()),
        n if canonical_number(n) => Some(n.into()),
        _ => None,
    }
}

/// The state file of a slot of the game at `prefix` (states/<folder>/<game>).
pub fn state_file(prefix: &Path, key: &str) -> Option<PathBuf> {
    Some(prefix.with_file_name(format!("{}{}", base(prefix)?, suffix(key)?)))
}

/// The picture RetroArch saves next to a state (savestate_thumbnail_enable): the state file
/// plus ".png".
pub fn picture_file(prefix: &Path, key: &str) -> Option<PathBuf> {
    Some(prefix.with_file_name(format!("{}{}.png", base(prefix)?, suffix(key)?)))
}

/// One saved state of a game.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Saved {
    /// RetroArch's slot ("0", "3") or "auto"
    pub key: String,
    /// the file's date (when the state was written)
    pub modified: Option<SystemTime>,
}

/// The order of the slot list: Auto first, then the numbers.
fn order(key: &str) -> u64 {
    key.parse::<u64>().map_or(0, |n| n + 1)
}

/// The states of the game at `prefix` that exist (regular files only: a link or a folder
/// with a state's name is not a slot), Auto first, then by number.
pub fn existing(prefix: &Path) -> Vec<Saved> {
    let (Some(base), Some(dir)) = (base(prefix), prefix.parent()) else { return Vec::new() };
    let mut out: Vec<Saved> = std::fs::read_dir(dir)
        .map(|d| {
            d.flatten()
                .filter(|e| e.file_type().is_ok_and(|t| t.is_file()))
                .filter_map(|e| {
                    let key = key_of(base, e.file_name().to_str()?)?;
                    Some(Saved { key, modified: e.metadata().ok().and_then(|m| m.modified().ok()) })
                })
                .collect()
        })
        .unwrap_or_default();
    out.sort_by_key(|s| order(&s.key));
    out
}

/// The first RetroArch slot with no state (of any core: a new state never overwrites one).
pub fn first_free(saved: &[Saved]) -> u32 {
    let used: std::collections::BTreeSet<u32> = saved.iter().filter_map(|s| s.key.parse().ok()).collect();
    (0..).find(|n| !used.contains(n)).unwrap_or(0)
}

fn refuse(why: &str) -> io::Error {
    io::Error::new(io::ErrorKind::InvalidInput, why.to_string())
}

/// Deletes the state of one slot and its picture. Only a regular file of the game's states
/// folder, under `states_root`, is removed: an invalid key, a prefix with "..", a folder
/// outside `states_root` (also through a link) or a state or picture that is a link or a
/// folder is refused and nothing is removed. A missing picture is fine.
pub fn delete(states_root: &Path, prefix: &Path, key: &str) -> io::Result<()> {
    if prefix.components().any(|c| matches!(c, Component::ParentDir | Component::CurDir)) {
        return Err(refuse("relative part in the states path"));
    }
    let state = state_file(prefix, key).ok_or_else(|| refuse("not a slot"))?;
    let picture = picture_file(prefix, key).ok_or_else(|| refuse("not a slot"))?;
    let dir = prefix.parent().ok_or_else(|| refuse("no states folder"))?;
    let (dir, root) = (std::fs::canonicalize(dir)?, std::fs::canonicalize(states_root)?);
    if !dir.starts_with(&root) {
        return Err(refuse("outside the states folder"));
    }
    if !std::fs::symlink_metadata(&state)?.file_type().is_file() {
        return Err(refuse("the state is not a regular file"));
    }
    let pic = match std::fs::symlink_metadata(&picture) {
        Ok(m) if m.file_type().is_file() => true,
        Ok(_) => return Err(refuse("the picture is not a regular file")),
        Err(e) if e.kind() == io::ErrorKind::NotFound => false,
        Err(e) => return Err(e),
    };
    std::fs::remove_file(&state)?;
    if pic {
        std::fs::remove_file(&picture)?;
    }
    Ok(())
}

/// A file date in local time, as the slot screens show it (the same in the three languages).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Stamp {
    pub year: i32,
    pub month: u8,
    pub day: u8,
    pub hour: u8,
    pub minute: u8,
}

impl Stamp {
    /// The local time of `t` (the system's time zone).
    pub fn local(t: SystemTime) -> Option<Stamp> {
        let secs = t.duration_since(SystemTime::UNIX_EPOCH).ok()?.as_secs();
        let t = libc::time_t::try_from(secs).ok()?;
        let tm = crate::time::try_local_tm(t)?;
        Some(Stamp { year: tm.tm_year + 1900, month: (tm.tm_mon + 1) as u8, day: tm.tm_mday as u8, hour: tm.tm_hour as u8, minute: tm.tm_min as u8 })
    }

    /// "dd/mm hh:mm" (the list rows)
    pub fn short(&self) -> String {
        format!("{:02}/{:02} {:02}:{:02}", self.day, self.month, self.hour, self.minute)
    }

    /// "dd/mm/yyyy hh:mm" (the caption of the big picture and the delete confirmation)
    pub fn full(&self) -> String {
        format!("{:02}/{:02}/{:04} {:02}:{:02}", self.day, self.month, self.year, self.hour, self.minute)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn record_and_split() {
        let root = crate::testdir::TestDir::new("lume-states-reg");
        record(&root, "snes", "Alpha.sfc", "snes9x", &["1", "2"]).unwrap();
        record(&root, "snes", "Alpha.sfc", "snes9x2005_plus", &["2"]).unwrap();
        let rec = cores(&root, "snes", "Alpha.sfc");
        assert_eq!(rec["1"], "snes9x");
        assert_eq!(rec["2"], "snes9x2005_plus");
        let existing: Vec<String> = ["auto", "1", "2", "5"].iter().map(|s| s.to_string()).collect();
        // spec scenario: 2 states of Snes9x, effective core Snes9x 2010 -> "2 in another core"
        let two_other = usable(&existing[1..2], &rec, "snes9x2005_plus");
        assert_eq!(two_other.other_core, 1);
        let s = usable(&existing, &rec, "snes9x");
        assert_eq!(s.usable, ["1", "5", "auto"]);
        assert_eq!(s.other_core, 1);
        assert!(cores(&root, "snes", "Other.sfc").is_empty());
        // forgetting a deleted slot leaves the others; the last one drops the game
        forget(&root, "snes", "Alpha.sfc", "1").unwrap();
        assert_eq!(cores(&root, "snes", "Alpha.sfc").len(), 1);
        forget(&root, "snes", "Alpha.sfc", "2").unwrap();
        assert!(cores(&root, "snes", "Alpha.sfc").is_empty());
        forget(&root, "snes", "Nothing.sfc", "2").unwrap();
        let _ = std::fs::remove_dir_all(&root);
    }

    fn scratch(name: &str) -> crate::testdir::TestDir {
        let d = crate::testdir::TestDir::new(&format!("lume-states-{name}"));
        std::fs::create_dir_all(d.join("states/snes")).unwrap();
        d
    }

    fn touch(p: &Path) {
        std::fs::write(p, "x").unwrap();
    }

    #[test]
    fn state_and_picture_names_follow_retroarch() {
        let p = Path::new("/storage/states/snes/Alpha (USA)");
        assert_eq!(state_file(p, "0").unwrap(), Path::new("/storage/states/snes/Alpha (USA).state"));
        assert_eq!(state_file(p, "12").unwrap(), Path::new("/storage/states/snes/Alpha (USA).state12"));
        assert_eq!(state_file(p, "auto").unwrap(), Path::new("/storage/states/snes/Alpha (USA).state.auto"));
        assert_eq!(picture_file(p, "0").unwrap(), Path::new("/storage/states/snes/Alpha (USA).state.png"));
        assert_eq!(picture_file(p, "auto").unwrap(), Path::new("/storage/states/snes/Alpha (USA).state.auto.png"));
        for bad in ["", "01", "-1", "1/../x", "../x", "a", "1.png", "9999999999"] {
            assert!(state_file(p, bad).is_none(), "{bad}");
        }
        assert!(state_file(Path::new("/storage/states/.."), "1").is_none());
    }

    #[test]
    fn existing_lists_the_slots_with_their_date() {
        let d = scratch("list");
        let dir = d.join("states/snes");
        for f in ["Alpha.state", "Alpha.state10", "Alpha.state2", "Alpha.state.auto", "Alpha.state2.png", "Alpha.state01",
                  "Alpha.statex", "Beta.state3", "Alpha.state.auto.png"] {
            touch(&dir.join(f));
        }
        // a folder with a state's name is not a slot
        std::fs::create_dir_all(dir.join("Alpha.state7")).unwrap();
        let when = SystemTime::UNIX_EPOCH + std::time::Duration::from_secs(1_780_000_000);
        std::fs::File::options().write(true).open(dir.join("Alpha.state2")).unwrap().set_modified(when).unwrap();
        let s = existing(&dir.join("Alpha"));
        let keys: Vec<&str> = s.iter().map(|s| s.key.as_str()).collect();
        assert_eq!(keys, ["auto", "0", "2", "10"]);
        assert_eq!(s[2].modified, Some(when));
        assert_eq!(first_free(&s), 1);
        assert_eq!(first_free(&[]), 0);
        assert!(existing(&d.join("states/none/Alpha")).is_empty());
        let _ = std::fs::remove_dir_all(&d);
    }

    #[test]
    fn delete_removes_the_state_and_its_picture_only() {
        let d = scratch("del");
        let root = d.join("states");
        let dir = root.join("snes");
        for f in ["Alpha.state", "Alpha.state.png", "Alpha.state1", "Alpha.state.auto", "Alpha.state.auto.png", "Beta.state"] {
            touch(&dir.join(f));
        }
        let prefix = dir.join("Alpha");
        delete(&root, &prefix, "0").unwrap();
        assert!(!dir.join("Alpha.state").exists() && !dir.join("Alpha.state.png").exists());
        // no picture is fine
        delete(&root, &prefix, "1").unwrap();
        assert!(!dir.join("Alpha.state1").exists());
        delete(&root, &prefix, "auto").unwrap();
        assert!(!dir.join("Alpha.state.auto").exists() && !dir.join("Alpha.state.auto.png").exists());
        assert!(dir.join("Beta.state").exists(), "another game is untouched");
        // a slot that is gone: an error, nothing else changes
        assert!(delete(&root, &prefix, "0").is_err());
        let _ = std::fs::remove_dir_all(&d);
    }

    #[test]
    fn delete_refuses_anything_outside_the_states_folder() {
        let d = scratch("guard");
        let root = d.join("states");
        let outside = d.join("outside");
        std::fs::create_dir_all(&outside).unwrap();
        touch(&outside.join("Alpha.state"));
        touch(&outside.join("Alpha.state.png"));
        // a prefix outside the root, and one that climbs out with ".."
        assert!(delete(&root, &outside.join("Alpha"), "0").is_err());
        assert!(delete(&root, &root.join("snes/../../outside/Alpha"), "0").is_err());
        // a states folder that is a link to the outside
        std::os::unix::fs::symlink(&outside, root.join("linked")).unwrap();
        assert!(delete(&root, &root.join("linked/Alpha"), "0").is_err());
        // a state that is a link: the link is not followed (nor removed)
        std::os::unix::fs::symlink(outside.join("Alpha.state"), root.join("snes/Gamma.state")).unwrap();
        assert!(delete(&root, &root.join("snes/Gamma"), "0").is_err());
        assert!(root.join("snes/Gamma.state").symlink_metadata().is_ok());
        // a picture that is a link: refused before anything is removed
        touch(&root.join("snes/Delta.state"));
        std::os::unix::fs::symlink(outside.join("Alpha.state.png"), root.join("snes/Delta.state.png")).unwrap();
        assert!(delete(&root, &root.join("snes/Delta"), "0").is_err());
        assert!(root.join("snes/Delta.state").exists());
        // invalid keys
        touch(&root.join("snes/Alpha.state"));
        for bad in ["../outside/Alpha", "", "01", "x"] {
            assert!(delete(&root, &root.join("snes/Alpha"), bad).is_err(), "{bad}");
        }
        assert!(root.join("snes/Alpha.state").exists());
        assert!(outside.join("Alpha.state").exists() && outside.join("Alpha.state.png").exists(), "nothing outside was touched");
        let _ = std::fs::remove_dir_all(&d);
    }

    #[test]
    fn stamps_in_the_slot_formats() {
        let s = Stamp { year: 2026, month: 11, day: 7, hour: 9, minute: 5 };
        assert_eq!(s.short(), "07/11 09:05");
        assert_eq!(s.full(), "07/11/2026 09:05");
        // mid-year, any time zone: the same year and month
        let t = Stamp::local(SystemTime::UNIX_EPOCH + std::time::Duration::from_secs(1_781_000_000)).unwrap();
        assert_eq!((t.year, t.month), (2026, 6));
    }
}
