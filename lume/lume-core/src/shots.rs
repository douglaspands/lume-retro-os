//! The pictures of Fn+Y in `ROMS/screenshots/` (launcher-adjustments 21.2): their file name,
//! read back by the launcher's Photos, and the list of the folder.
//!
//! lume-run names a picture `<game>-YYMMDD-HHMMSS.<system>.png` (local time). The pictures from
//! before 21.2 and RetroArch's own are `<game>-YYMMDD-HHMMSS.png`: the game and the date, no
//! system. Any other name (a picture copied from a PC) has only the date of the file. The name
//! carries everything: no file beside the picture, so copying or deleting it on a PC keeps the
//! folder consistent.

use std::os::unix::fs::MetadataExt;
use std::path::{Path, PathBuf};

use crate::states::Stamp;

/// The folder of the pictures under the storage root (ROMS).
pub const DIR: &str = "screenshots";

/// The extensions listed (any case): what lume-menu and RetroArch write, and what the
/// thumbnails decode.
const EXTENSIONS: [&str; 4] = ["png", "jpg", "jpeg", "webp"];

/// The file name of a new picture: the game's title, lume-run's `YYMMDD-HHMMSS` and the system
/// id (only its letters, digits, `_` and `-`; none: the old form).
pub fn file_name(game: &str, stamp: &str, system: &str) -> String {
    let sys: String = system.chars().filter(|c| c.is_ascii_alphanumeric() || *c == '_' || *c == '-').collect();
    if sys.is_empty() {
        format!("{game}-{stamp}.png")
    } else {
        format!("{game}-{stamp}.{sys}.png")
    }
}

/// What a file name says.
#[derive(Debug, Clone, PartialEq, Eq, Default)]
pub struct Parsed {
    pub game: Option<String>,
    pub system: Option<String>,
    /// the time in the name, and its seconds
    pub when: Option<(Stamp, u8)>,
}

fn system_id(s: &str) -> bool {
    !s.is_empty() && s.len() <= 32 && s.chars().all(|c| c.is_ascii_alphanumeric() || c == '_' || c == '-')
}

/// `<game>-YYMMDD-HHMMSS` at the end of `base`: the game (None when empty) and the time.
fn stamped(base: &str) -> Option<(Option<String>, (Stamp, u8))> {
    let b = base.as_bytes();
    if b.len() < 14 || !base.is_char_boundary(b.len() - 14) {
        return None;
    }
    let tail = &b[b.len() - 14..];
    let digits = |r: std::ops::Range<usize>| r.clone().all(|i| tail[i].is_ascii_digit());
    if tail[0] != b'-' || tail[7] != b'-' || !digits(1..7) || !digits(8..14) {
        return None;
    }
    let n = |i: usize| (tail[i] - b'0') * 10 + (tail[i + 1] - b'0');
    let (yy, mo, d, h, mi, s) = (n(1), n(3), n(5), n(8), n(10), n(12));
    if !(1..=12).contains(&mo) || !(1..=31).contains(&d) || h > 23 || mi > 59 || s > 59 {
        return None;
    }
    let game = &base[..base.len() - 14];
    let game = (!game.trim().is_empty()).then(|| game.to_string());
    Some((game, (Stamp { year: 2000 + yy as i32, month: mo, day: d, hour: h, minute: mi }, s)))
}

/// Reads a picture's file name (with its extension).
pub fn parse(name: &str) -> Parsed {
    let stem = name.rsplit_once('.').map_or(name, |(s, _)| s);
    // the new form: the system after the time
    if let Some((base, sys)) = stem.rsplit_once('.') {
        if system_id(sys) {
            if let Some((game, when)) = stamped(base) {
                return Parsed { game, system: Some(sys.to_string()), when: Some(when) };
            }
        }
    }
    match stamped(stem) {
        Some((game, when)) => Parsed { game, system: None, when: Some(when) },
        None => Parsed::default(),
    }
}

/// A picture of the folder.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Shot {
    pub path: PathBuf,
    pub game: Option<String>,
    pub system: Option<String>,
    /// from the name, else the file's date (local time)
    pub when: Stamp,
    pub second: u8,
    /// the file's size and date (ns): the key of its cached thumbnail
    pub size: u64,
    pub mtime_ns: i64,
}

impl Shot {
    pub fn name(&self) -> String {
        self.path.file_name().map(|n| n.to_string_lossy().into_owned()).unwrap_or_default()
    }

    fn key(&self) -> (i32, u8, u8, u8, u8, u8) {
        let w = self.when;
        (w.year, w.month, w.day, w.hour, w.minute, self.second)
    }
}

/// Whether a file name is a picture the Photos list.
pub fn is_picture(name: &str) -> bool {
    !name.starts_with('.') && name.rsplit_once('.').is_some_and(|(_, e)| EXTENSIONS.iter().any(|x| e.eq_ignore_ascii_case(x)))
}

/// The pictures of `dir`, newest first (by the time in the name, else the file's date; the
/// same time by name). No folder: none.
pub fn scan(dir: &Path) -> Vec<Shot> {
    let Ok(rd) = std::fs::read_dir(dir) else { return Vec::new() };
    let mut out = Vec::new();
    for e in rd.flatten() {
        let name = e.file_name().to_string_lossy().into_owned();
        if !is_picture(&name) {
            continue;
        }
        let Ok(m) = e.metadata() else { continue };
        if !m.is_file() {
            continue;
        }
        let p = parse(&name);
        let (when, second) = match p.when {
            Some(w) => w,
            None => {
                let Some(st) = m.modified().ok().and_then(Stamp::local) else { continue };
                let s = (m.mtime().rem_euclid(60)) as u8;
                (st, s)
            }
        };
        out.push(Shot { path: e.path(), game: p.game, system: p.system, when, second, size: m.len(), mtime_ns: m.mtime() * 1_000_000_000 + m.mtime_nsec() });
    }
    out.sort_by(|a, b| b.key().cmp(&a.key()).then_with(|| b.path.cmp(&a.path)));
    out
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn new_names_carry_the_game_and_the_system() {
        let n = file_name("Secret Name", "261221-143502", "snes");
        assert_eq!(n, "Secret Name-261221-143502.snes.png");
        let p = parse(&n);
        assert_eq!(p.game.as_deref(), Some("Secret Name"));
        assert_eq!(p.system.as_deref(), Some("snes"));
        let (w, s) = p.when.unwrap();
        assert_eq!((w.full(), s), ("21/12/2026 14:35".to_string(), 2));
        // a system id with other characters keeps only the safe ones
        assert_eq!(file_name("A", "261221-143502", "a/b c"), "A-261221-143502.abc.png");
        assert_eq!(file_name("A", "261221-143502", ""), "A-261221-143502.png");
    }

    #[test]
    fn old_names_give_the_game_and_others_nothing() {
        // lume-run before 21.2 and RetroArch: the game and the time
        let p = parse("Some Game (USA) v1.1-251130-090807.png");
        assert_eq!(p.game.as_deref(), Some("Some Game (USA) v1.1"));
        assert_eq!(p.system, None);
        assert_eq!(p.when.unwrap().0.full(), "30/11/2025 09:08");
        // a game with dots and dashes stays whole
        assert_eq!(parse("A.B-C-261221-143502.gba.png").game.as_deref(), Some("A.B-C"));
        assert_eq!(parse("A.B-C-261221-143502.png").game.as_deref(), Some("A.B-C"));
        // only a time: no game
        assert_eq!(parse("-261221-143502.png").game, None);
        // not a time (month 13), a photo from a PC, too short
        for n in ["X-261321-143502.png", "IMG_0001.jpg", "a.png", "261221-143502.png"] {
            assert_eq!(parse(n), Parsed::default(), "{n}");
        }
    }

    #[test]
    fn the_folder_lists_pictures_newest_first() {
        let dir = std::env::temp_dir().join(format!("lume-core-shots-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        assert!(scan(&dir).is_empty(), "no folder, no picture");
        std::fs::create_dir_all(dir.join("sub.png")).unwrap();
        for n in ["Old-251130-090807.png", "New-261221-143502.snes.png", "Mid-260101-000000.PNG", "notes.txt", ".hidden.png", "pc.jpg"] {
            std::fs::write(dir.join(n), b"x").unwrap();
        }
        // a picture from a PC: its file's date (2020-09-13), the oldest
        let pc = std::fs::File::options().write(true).open(dir.join("pc.jpg")).unwrap();
        pc.set_modified(std::time::UNIX_EPOCH + std::time::Duration::from_secs(1_600_000_000)).unwrap();
        drop(pc);
        let shots = scan(&dir);
        let names: Vec<String> = shots.iter().map(|s| s.name()).collect();
        // the folder, the text and the hidden file are not listed
        assert_eq!(names, ["New-261221-143502.snes.png", "Mid-260101-000000.PNG", "Old-251130-090807.png", "pc.jpg"]);
        assert_eq!(shots[3].when.year, 2020);
        assert_eq!((shots[3].game.as_deref(), shots[0].system.as_deref()), (None, Some("snes")));
        std::fs::remove_dir_all(&dir).unwrap();
    }
}
