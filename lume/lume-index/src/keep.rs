//! The version before of a `gamelist.xml` (second-card D13, P-111): kept as `gamelist.xml.prev` when
//! a good list is replaced, and put back when the list is not XML any more. The bad file stays beside
//! it (`gamelist.xml.bad`, `.bad2`, ...): what a scraper wrote may still be in it.
//!
//! Every step writes a whole file over an old one, so a cut leaves the list of before or the new one,
//! never none: the copy first, the list after it.

use std::fs::File;
use std::io::{self, Read};
use std::os::fd::AsRawFd;
use std::path::{Path, PathBuf};

use crate::card2::Medium;
use crate::gamelist::Gamelist;
use crate::PROG;

/// Bad files kept per system; with all of them there, a bad list is left as it is.
const BAD_MAX: usize = 9;

fn beside(list: &Path, end: &str) -> PathBuf {
    let name = list.file_name().map(|n| n.to_string_lossy().into_owned()).unwrap_or_default();
    list.with_file_name(format!("{name}.{end}"))
}

pub fn prev_path(list: &Path) -> PathBuf {
    beside(list, "prev")
}

fn bad_path(list: &Path, n: usize) -> PathBuf {
    beside(list, &if n == 1 { "bad".to_string() } else { format!("bad{n}") })
}

/// What a file holds: a list, or bytes that are not one and why.
enum Held {
    List(Gamelist),
    Bad(Vec<u8>, String),
}

fn parsed(bytes: Vec<u8>, dir: &Path) -> Held {
    match String::from_utf8(bytes) {
        Ok(text) => match Gamelist::parse(text.clone(), dir) {
            Ok(g) => Held::List(g),
            Err(e) => Held::Bad(text.into_bytes(), e),
        },
        Err(e) => Held::Bad(e.into_bytes(), "not UTF-8".into()),
    }
}

/// `None` without the file. A worn card may give a wrong page once and keep it in memory: bytes
/// that are not a list are read again, from the card.
fn read(path: &Path, dir: &Path) -> io::Result<Option<Held>> {
    let mut f = match File::open(path) {
        Ok(f) => f,
        Err(e) if e.kind() == io::ErrorKind::NotFound => return Ok(None),
        Err(e) => return Err(e),
    };
    let mut bytes = Vec::new();
    f.read_to_end(&mut bytes)?;
    if let Held::List(g) = parsed(bytes, dir) {
        return Ok(Some(Held::List(g)));
    }
    unsafe { libc::posix_fadvise(f.as_raw_fd(), 0, 0, libc::POSIX_FADV_DONTNEED) };
    Ok(Some(parsed(std::fs::read(path)?, dir)))
}

/// The list of system `id`; `None` without one. A list that is not XML gives its place to the
/// version before, with an event. An error leaves the list as it is: it does not read, there is no
/// good version before, or the card did not take the copies.
pub(crate) fn load(list: &Path, dir: &Path, id: &str, medium: Medium) -> Result<Option<Gamelist>, String> {
    let (bytes, why) = match read(list, dir).map_err(|e| e.to_string())? {
        None => return Ok(None),
        Some(Held::List(g)) => return Ok(Some(g)),
        Some(Held::Bad(bytes, why)) => (bytes, why),
    };
    let prev = match read(&prev_path(list), dir) {
        Ok(Some(Held::List(g))) => g,
        Ok(None) => return Err(format!("{why}; no version before")),
        Ok(Some(Held::Bad(_, e))) => return Err(format!("{why}; the version before too: {e}")),
        Err(e) => return Err(format!("{why}; the version before does not read: {e}")),
    };
    let bad = set_aside(list, &bytes, medium).map_err(|e| format!("{why}; not set aside: {e}"))?;
    medium.write(list, prev.text.as_bytes()).map_err(|e| format!("{why}; the version before not put back: {e}"))?;
    let card = if medium.is_card2() { "card2 " } else { "" };
    // events.log: the reason stays out, it may have text of the list
    lume_core::log::line(PROG, &format!("{id}: gamelist unreadable, the version before is back: {why}"));
    lume_core::events::append("index", false, &format!("{card}list {id}: unreadable, the version before is back; the bad one is {bad}"));
    Ok(Some(prev))
}

/// Keeps `bytes` in a file of its own, never over another; the name of it.
fn set_aside(list: &Path, bytes: &[u8], medium: Medium) -> io::Result<String> {
    for n in 1..=BAD_MAX {
        let path = bad_path(list, n);
        let name = path.file_name().map(|n| n.to_string_lossy().into_owned()).unwrap_or_default();
        match std::fs::read(&path) {
            // a cut after this step, before the list
            Ok(old) if old == bytes => return Ok(name),
            Err(e) if e.kind() == io::ErrorKind::NotFound => {
                medium.write(&path, bytes)?;
                return Ok(name);
            }
            _ => {}
        }
    }
    Err(io::Error::other(format!("{BAD_MAX} bad lists are kept already")))
}

/// Puts `text` in the place of the list; `old`, the good list it holds now, becomes the version
/// before. The same text is not written.
pub(crate) fn replace(list: &Path, old: Option<&Gamelist>, text: &str, medium: Medium) -> io::Result<()> {
    if let Some(old) = old {
        if old.text == text {
            return Ok(());
        }
        medium.write(&prev_path(list), old.text.as_bytes())?;
    }
    medium.write(list, text.as_bytes())
}
