//! Copies of a game's save before a match with another console (openspec lume-link D7, task
//! 6.2): before the game opens linked, each console copies the save of its game to the card and
//! confirms the copy; a copy that fails cancels the match. The last [`KEEP`] copies of each game
//! stay; the launcher lists them in "Save states" and puts one back on the user's request.
//! Nothing here restores by itself: after a cut the other console may already have written the
//! trade, and putting one side back alone would duplicate or lose items.
//!
//! ```text
//! /storage/saves/<content folder>/<stem>.srm             the save RetroArch reads and writes
//! /storage/saves/<content folder>/<stem>.rtc             (the clock of the cartridge, if any)
//! /storage/saves/.link-copies/<content folder>/<stem>/
//!         000007-20261220-164000/<stem>.srm              one copy: number, then local time
//!         000007-20261220-164000/<stem>.rtc
//!         000008-20261221-090512.part/                   a copy being written (or cut): never
//!                                                        listed, removed by the next copy
//! ```
//!
//! The number orders the copies (a clock that was never set does not mix them up); the time is
//! what the screen shows. A copy is written in a `.part` folder, each file synced and read back
//! against the save, and only then renamed to its name: a cut leaves the old copies and the save
//! as they were. The save itself is only read.

use std::fs::{self, File, OpenOptions};
use std::io::{self, Write};
use std::path::{Path, PathBuf};

/// Copies kept per game.
pub const KEEP: usize = 5;
/// The folder of the copies, in the saves folder (RetroArch never writes a dot folder there).
pub const DIR_NAME: &str = ".link-copies";
/// The files of a save: RetroArch's save RAM and the cartridge clock.
pub const EXTENSIONS: &[&str] = &["srm", "rtc"];
const PART: &str = ".part";

/// Why a copy, or a restoration, did not happen.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum CopyError {
    /// the card is full: the match does not open ("Card full" on the screen)
    NoSpace,
    /// what was read back is not the save
    Mismatch,
    /// any other failure of the card
    Io(io::ErrorKind),
}

impl std::fmt::Display for CopyError {
    fn fmt(&self, f: &mut std::fmt::Formatter) -> std::fmt::Result {
        match self {
            CopyError::NoSpace => write!(f, "no space on the card"),
            CopyError::Mismatch => write!(f, "the copy read back differs from the save"),
            CopyError::Io(k) => write!(f, "card error: {k}"),
        }
    }
}

impl From<io::Error> for CopyError {
    fn from(e: io::Error) -> CopyError {
        if e.raw_os_error() == Some(libc::ENOSPC) || e.kind() == io::ErrorKind::StorageFull {
            CopyError::NoSpace
        } else {
            CopyError::Io(e.kind())
        }
    }
}

/// One complete copy.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Copy {
    pub n: u32,
    /// `YYYYMMDD-HHMMSS`, local time when it was made
    pub stamp: String,
    pub dir: PathBuf,
}

impl Copy {
    fn parse(dir: PathBuf) -> Option<Copy> {
        let name = dir.file_name()?.to_str()?;
        let (n, stamp) = name.split_once('-')?;
        if n.len() != 6 || !n.bytes().all(|b| b.is_ascii_digit()) || !is_stamp(stamp) {
            return None;
        }
        Some(Copy { n: n.parse().ok()?, stamp: stamp.into(), dir })
    }

    /// `2026-12-20`, for the screen.
    pub fn date(&self) -> String {
        let s = &self.stamp;
        format!("{}-{}-{}", &s[0..4], &s[4..6], &s[6..8])
    }

    /// `16:40`, for the screen.
    pub fn time(&self) -> String {
        let s = &self.stamp;
        format!("{}:{}", &s[9..11], &s[11..13])
    }

    /// The files of the copy (names of the save's files).
    pub fn files(&self) -> io::Result<Vec<PathBuf>> {
        let mut v: Vec<PathBuf> = fs::read_dir(&self.dir)?.filter_map(|e| e.ok()).map(|e| e.path()).filter(|p| p.is_file()).collect();
        v.sort();
        Ok(v)
    }
}

fn is_stamp(s: &str) -> bool {
    s.len() == 15 && s.as_bytes()[8] == b'-' && s.bytes().enumerate().all(|(i, b)| i == 8 || b.is_ascii_digit())
}

/// What [`SaveSet::backup`] did.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Backup {
    Copied(Copy),
    /// the game has no save yet: nothing to protect, the match may open
    NoSave,
}

/// The save of one game and its copies.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct SaveSet {
    /// the folder of the save (`saves/<content folder>`)
    pub dir: PathBuf,
    /// the content's name without the extension
    pub stem: String,
    /// the folder of this game's copies
    pub copies: PathBuf,
}

/// How a file is written: [`write_synced`] on the console; a test puts a failure in its place.
pub type Writer<'a> = &'a mut dyn FnMut(&Path, &[u8]) -> io::Result<()>;

/// Writes and syncs a new file.
pub fn write_synced(path: &Path, data: &[u8]) -> io::Result<()> {
    let mut f = OpenOptions::new().write(true).create_new(true).open(path)?;
    f.write_all(data)?;
    f.sync_all()
}

fn sync_dir(dir: &Path) {
    if let Ok(d) = File::open(dir) {
        let _ = d.sync_all();
    }
}

impl SaveSet {
    /// The save of the content `rom` under `saves_root` (RetroArch's `savefile_directory` with
    /// `sort_savefiles_by_content_enable`: a folder per content folder).
    pub fn of_rom(saves_root: &Path, rom: &Path) -> SaveSet {
        let folder = rom.parent().and_then(|p| p.file_name()).map(|f| f.to_string_lossy().into_owned()).unwrap_or_default();
        let stem = rom.file_stem().map(|f| f.to_string_lossy().into_owned()).unwrap_or_default();
        SaveSet::of_content(saves_root, &folder, &stem)
    }

    /// From the states prefix lume-run gets in the launch file (`<states>/<folder>/<stem>`):
    /// the saves follow the same folders.
    pub fn of_states_prefix(saves_root: &Path, prefix: &Path) -> SaveSet {
        // the prefix has no extension: a dot in it belongs to the name ("v1.1")
        let folder = prefix.parent().and_then(|p| p.file_name()).map(|f| f.to_string_lossy().into_owned()).unwrap_or_default();
        let stem = prefix.file_name().map(|f| f.to_string_lossy().into_owned()).unwrap_or_default();
        SaveSet::of_content(saves_root, &folder, &stem)
    }

    pub fn of_content(saves_root: &Path, folder: &str, stem: &str) -> SaveSet {
        SaveSet { dir: saves_root.join(folder), stem: stem.into(), copies: saves_root.join(DIR_NAME).join(folder).join(stem) }
    }

    /// The save's files that exist.
    pub fn files(&self) -> Vec<PathBuf> {
        EXTENSIONS.iter().map(|e| self.dir.join(format!("{}.{e}", self.stem))).filter(|p| p.is_file()).collect()
    }

    /// The complete copies, newest first.
    pub fn list(&self) -> Vec<Copy> {
        let mut v: Vec<Copy> = match fs::read_dir(&self.copies) {
            Ok(rd) => rd.filter_map(|e| e.ok()).map(|e| e.path()).filter(|p| p.is_dir()).filter_map(Copy::parse).collect(),
            Err(_) => Vec::new(),
        };
        v.sort_by(|a, b| b.n.cmp(&a.n));
        v
    }

    /// Copies being written when the console went off, or failed ones: never listed.
    fn clean_parts(&self) {
        if let Ok(rd) = fs::read_dir(&self.copies) {
            for p in rd.filter_map(|e| e.ok()).map(|e| e.path()) {
                if p.file_name().and_then(|n| n.to_str()).is_some_and(|n| n.ends_with(PART)) {
                    let _ = fs::remove_dir_all(&p);
                }
            }
        }
    }

    /// Copies the save, confirms it and keeps the last [`KEEP`]. `stamp` is the local time
    /// ([`stamp_now`]).
    pub fn backup(&self, stamp: &str) -> Result<Backup, CopyError> {
        self.backup_with(stamp, &mut write_synced)
    }

    pub fn backup_with(&self, stamp: &str, write: Writer) -> Result<Backup, CopyError> {
        if !is_stamp(stamp) {
            return Err(CopyError::Io(io::ErrorKind::InvalidInput));
        }
        let files = self.files();
        if files.is_empty() {
            return Ok(Backup::NoSave);
        }
        let mut data = Vec::new();
        for f in &files {
            data.push((f.file_name().unwrap_or_default().to_owned(), fs::read(f)?));
        }
        let copy = self.write_copy(stamp, &data, write)?;
        self.prune();
        Ok(Backup::Copied(copy))
    }

    fn write_copy(&self, stamp: &str, data: &[(std::ffi::OsString, Vec<u8>)], write: Writer) -> Result<Copy, CopyError> {
        self.clean_parts();
        fs::create_dir_all(&self.copies)?;
        let n = self.list().first().map_or(1, |c| c.n + 1);
        let name = format!("{n:06}-{stamp}");
        let part = self.copies.join(format!("{name}{PART}"));
        let result = (|| -> Result<(), CopyError> {
            fs::create_dir(&part)?;
            for (file, bytes) in data {
                write(&part.join(file), bytes)?;
            }
            // confirmed only by what the card gives back
            for (file, bytes) in data {
                if fs::read(part.join(file))? != *bytes {
                    return Err(CopyError::Mismatch);
                }
            }
            sync_dir(&part);
            fs::rename(&part, self.copies.join(&name))?;
            sync_dir(&self.copies);
            Ok(())
        })();
        if let Err(e) = result {
            let _ = fs::remove_dir_all(&part);
            return Err(e);
        }
        Ok(Copy { n, stamp: stamp.into(), dir: self.copies.join(name) })
    }

    /// Only the last [`KEEP`] stay.
    fn prune(&self) {
        for old in self.list().into_iter().skip(KEEP) {
            let _ = fs::remove_dir_all(&old.dir);
        }
        sync_dir(&self.copies);
    }

    /// Puts `copy` back as the save (the user's choice in the launcher, with no game open). The
    /// save of the moment becomes a copy first, so the restoration can be undone; the files of
    /// `copy` are read before that, so the oldest copy can be restored even when the new one
    /// pushes it out. Each file is replaced whole (atomic write) and read back.
    pub fn restore(&self, copy: &Copy, stamp: &str) -> Result<(), CopyError> {
        let mut data = Vec::new();
        for f in copy.files()? {
            data.push((f.file_name().unwrap_or_default().to_owned(), fs::read(&f)?));
        }
        if data.is_empty() {
            return Err(CopyError::Io(io::ErrorKind::NotFound));
        }
        self.backup(stamp)?;
        for (file, bytes) in &data {
            let to = self.dir.join(file);
            crate::atomic::write(&to, bytes)?;
            if fs::read(&to)? != *bytes {
                return Err(CopyError::Mismatch);
            }
        }
        Ok(())
    }
}

/// The local time as `YYYYMMDD-HHMMSS`.
pub fn stamp_now() -> String {
    unsafe {
        let t = libc::time(std::ptr::null_mut());
        let mut tm: libc::tm = std::mem::zeroed();
        libc::localtime_r(&t, &mut tm);
        format!("{:04}{:02}{:02}-{:02}{:02}{:02}", tm.tm_year + 1900, tm.tm_mon + 1, tm.tm_mday, tm.tm_hour, tm.tm_min, tm.tm_sec)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn tmp(name: &str) -> PathBuf {
        let d = std::env::temp_dir().join(format!("lume-savecopy-{name}-{}", std::process::id()));
        let _ = fs::remove_dir_all(&d);
        fs::create_dir_all(&d).unwrap();
        d
    }

    fn game(root: &Path) -> SaveSet {
        let s = SaveSet::of_rom(&root.join("saves"), Path::new("/storage/roms/gba/Some Game (USA).gba"));
        fs::create_dir_all(&s.dir).unwrap();
        s
    }

    fn stamp(i: u32) -> String {
        format!("20261220-1640{i:02}")
    }

    #[test]
    fn paths_follow_retroarch() {
        let s = SaveSet::of_rom(Path::new("/storage/saves"), Path::new("/storage/roms/gba/sub/G.gba"));
        assert_eq!(s.dir, PathBuf::from("/storage/saves/sub"));
        assert_eq!(s.copies, PathBuf::from("/storage/saves/.link-copies/sub/G"));
        let p = SaveSet::of_states_prefix(Path::new("/storage/saves"), Path::new("/storage/states/gba/A (USA) v1.1"));
        assert_eq!((p.dir.clone(), p.stem.as_str()), (PathBuf::from("/storage/saves/gba"), "A (USA) v1.1"));
    }

    #[test]
    fn a_copy_is_confirmed_and_listed() {
        let d = tmp("copy");
        let s = game(&d);
        assert_eq!(s.backup(&stamp(0)), Ok(Backup::NoSave), "no save yet: nothing to copy");
        fs::write(s.dir.join("Some Game (USA).srm"), b"sram").unwrap();
        fs::write(s.dir.join("Some Game (USA).rtc"), b"clock").unwrap();
        fs::write(s.dir.join("Other.srm"), b"other").unwrap();
        let Backup::Copied(c) = s.backup(&stamp(1)).unwrap() else { panic!() };
        assert_eq!((c.n, c.date(), c.time()), (1, "2026-12-20".to_string(), "16:40".to_string()));
        let names: Vec<_> = c.files().unwrap().iter().map(|p| p.file_name().unwrap().to_string_lossy().into_owned()).collect();
        assert_eq!(names, ["Some Game (USA).rtc", "Some Game (USA).srm"]);
        assert_eq!(fs::read(c.dir.join("Some Game (USA).srm")).unwrap(), b"sram");
        assert_eq!(s.list(), [c]);
        // the save itself is untouched
        assert_eq!(fs::read(s.dir.join("Some Game (USA).srm")).unwrap(), b"sram");
        assert!(s.backup("yesterday").is_err());
        let _ = fs::remove_dir_all(&d);
    }

    #[test]
    fn the_sixth_copy_pushes_the_oldest_out() {
        let d = tmp("sixth");
        let s = game(&d);
        let save = s.dir.join("Some Game (USA).srm");
        for i in 1..=6u32 {
            fs::write(&save, format!("save {i}")).unwrap();
            s.backup(&stamp(i)).unwrap();
        }
        let l = s.list();
        assert_eq!(l.iter().map(|c| c.n).collect::<Vec<_>>(), [6, 5, 4, 3, 2], "newest first, five of them");
        assert_eq!(fs::read(l[4].dir.join("Some Game (USA).srm")).unwrap(), b"save 2");
        assert_eq!(fs::read_dir(&s.copies).unwrap().count(), KEEP, "the first one is gone from the card");
        // a clock set backwards does not reorder them: the number does
        fs::write(&save, "save 7").unwrap();
        let Backup::Copied(c) = s.backup("19700101-000001").unwrap() else { panic!() };
        assert_eq!((c.n, s.list()[0].n), (7, 7));
        let _ = fs::remove_dir_all(&d);
    }

    #[test]
    fn a_full_card_cancels_the_copy() {
        let d = tmp("full");
        let s = game(&d);
        fs::write(s.dir.join("Some Game (USA).srm"), b"sram").unwrap();
        fs::write(s.dir.join("Some Game (USA).rtc"), b"clock").unwrap();
        s.backup(&stamp(1)).unwrap();
        // the second file does not fit
        let mut calls = 0;
        let mut full = |p: &Path, b: &[u8]| {
            calls += 1;
            if calls == 2 { Err(io::Error::from_raw_os_error(libc::ENOSPC)) } else { write_synced(p, b) }
        };
        assert_eq!(s.backup_with(&stamp(2), &mut full), Err(CopyError::NoSpace));
        assert_eq!(s.list().len(), 1, "no half copy is listed");
        assert_eq!(fs::read_dir(&s.copies).unwrap().count(), 1, "and none is left on the card");
        assert_eq!(CopyError::NoSpace.to_string(), "no space on the card");
        // any other failure is a card error
        let mut broken = |_: &Path, _: &[u8]| Err(io::Error::from(io::ErrorKind::PermissionDenied));
        assert_eq!(s.backup_with(&stamp(3), &mut broken), Err(CopyError::Io(io::ErrorKind::PermissionDenied)));
        let _ = fs::remove_dir_all(&d);
    }

    #[test]
    fn a_copy_that_reads_back_wrong_is_refused() {
        // the USB reader of the bench wrote garbage into small writes: the read back catches it
        let d = tmp("mismatch");
        let s = game(&d);
        fs::write(s.dir.join("Some Game (USA).srm"), b"sram").unwrap();
        let mut garbage = |p: &Path, _: &[u8]| write_synced(p, b"USBC");
        assert_eq!(s.backup_with(&stamp(1), &mut garbage), Err(CopyError::Mismatch));
        assert!(s.list().is_empty());
        let _ = fs::remove_dir_all(&d);
    }

    #[test]
    fn an_interrupted_copy_is_never_listed_and_is_cleaned() {
        let d = tmp("cut");
        let s = game(&d);
        fs::write(s.dir.join("Some Game (USA).srm"), b"sram").unwrap();
        s.backup(&stamp(1)).unwrap();
        // the console went off while the second copy was written
        let cut = s.copies.join(format!("000002-{}{PART}", stamp(2)));
        fs::create_dir_all(&cut).unwrap();
        fs::write(cut.join("Some Game (USA).srm"), b"sr").unwrap();
        assert_eq!(s.list().iter().map(|c| c.n).collect::<Vec<_>>(), [1]);
        // folders that are not copies are ignored too
        fs::create_dir_all(s.copies.join("notes")).unwrap();
        let Backup::Copied(c) = s.backup(&stamp(3)).unwrap() else { panic!() };
        assert_eq!(c.n, 2, "the cut copy took no number");
        assert!(!cut.exists(), "removed by the next copy");
        let _ = fs::remove_dir_all(&d);
    }

    #[test]
    fn restore_puts_the_copy_back_and_keeps_the_current_save() {
        let d = tmp("restore");
        let s = game(&d);
        let save = s.dir.join("Some Game (USA).srm");
        for i in 1..=5u32 {
            fs::write(&save, format!("save {i}")).unwrap();
            s.backup(&stamp(i)).unwrap();
        }
        fs::write(&save, b"after the cut trade").unwrap();
        // the oldest of five: the copy of the current save pushes it out, and it still comes back
        let oldest = s.list().pop().unwrap();
        s.restore(&oldest, &stamp(6)).unwrap();
        assert_eq!(fs::read(&save).unwrap(), b"save 1");
        let l = s.list();
        assert_eq!(l.len(), KEEP);
        assert_eq!(fs::read(l[0].dir.join("Some Game (USA).srm")).unwrap(), b"after the cut trade", "undo is possible");
        assert!(!oldest.dir.exists());
        // nothing else in the folder was left behind (no temporary)
        assert_eq!(fs::read_dir(&s.dir).unwrap().count(), 1);
        // an empty copy restores nothing
        let empty = Copy { n: 99, stamp: stamp(9), dir: d.join("none") };
        fs::create_dir_all(&empty.dir).unwrap();
        assert!(s.restore(&empty, &stamp(9)).is_err());
        assert_eq!(fs::read(&save).unwrap(), b"save 1");
        let _ = fs::remove_dir_all(&d);
    }

    #[test]
    fn stamp_now_has_the_format() {
        assert!(is_stamp(&stamp_now()), "{}", stamp_now());
    }
}
