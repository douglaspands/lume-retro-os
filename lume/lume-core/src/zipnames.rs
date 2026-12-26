//! The names inside a `.zip`, read from its central directory only (msx-core D6): nothing is
//! extracted and the games' bytes are never read, so the cost is two or three short reads at the
//! end of the file whatever its size. No dependency: the format's few fields are read here.
//!
//! A ZIP64 archive, a damaged one or one whose directory passes [`MAX_DIRECTORY`] gives `None`:
//! the caller then knows nothing about the content, which is not an error for the user.

use std::fs::File;
use std::io::{Read, Seek, SeekFrom};
use std::path::Path;

/// The end record without its comment.
const END: usize = 22;
/// The end record with the longest comment.
const END_MAX: usize = END + 0xffff;
/// One entry of the directory without its name, extra field and comment.
const ENTRY: usize = 46;
/// The largest directory read (some 40 thousand files: no package of one game).
const MAX_DIRECTORY: usize = 4 << 20;

fn u16_at(b: &[u8], i: usize) -> usize {
    u16::from_le_bytes([b[i], b[i + 1]]) as usize
}

fn u32_at(b: &[u8], i: usize) -> usize {
    u32::from_le_bytes([b[i], b[i + 1], b[i + 2], b[i + 3]]) as usize
}

/// The directory's offset and size, from the last `tail` bytes of the file: the end record is
/// the one whose comment runs exactly to the end.
fn directory(tail: &[u8]) -> Option<(usize, usize)> {
    let last = tail.len().checked_sub(END)?;
    let at = (0..=last).rev().find(|&i| tail[i..].starts_with(b"PK\x05\x06") && i + END + u16_at(tail, i + 20) == tail.len())?;
    let (size, offset) = (u32_at(tail, at + 12), u32_at(tail, at + 16));
    // ZIP64 keeps the real values elsewhere
    (size != 0xffff_ffff && offset != 0xffff_ffff).then_some((offset, size))
}

/// The files in the archive `path`, in the directory's order (folders left out), or `None` when
/// they cannot be read.
pub fn list(path: &Path) -> Option<Vec<String>> {
    Some(entries(path)?.into_iter().map(|e| e.name).collect())
}

/// A file of the archive as its directory describes it.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Entry {
    pub name: String,
    /// the CRC-32 and the size of the file unpacked
    pub crc: u32,
    pub size: u64,
}

/// [`list`], with what the directory says of each file.
pub fn entries(path: &Path) -> Option<Vec<Entry>> {
    let mut f = File::open(path).ok()?;
    let len = f.metadata().ok()?.len();
    let mut tail = |n: usize| -> Option<Vec<u8>> {
        let n = len.min(n as u64);
        f.seek(SeekFrom::Start(len - n)).ok()?;
        let mut b = vec![0u8; n as usize];
        f.read_exact(&mut b).ok()?;
        Some(b)
    };
    // nearly every archive has no comment: its end record is the last 22 bytes
    let (offset, size) = match directory(&tail(END)?) {
        Some(d) => d,
        None => directory(&tail(END_MAX)?)?,
    };
    if size > MAX_DIRECTORY || (offset + size) as u64 > len {
        return None;
    }
    f.seek(SeekFrom::Start(offset as u64)).ok()?;
    let mut dir = vec![0u8; size];
    f.read_exact(&mut dir).ok()?;
    let mut out = Vec::new();
    let mut i = 0;
    while i < dir.len() {
        if dir.len() < i + ENTRY || !dir[i..].starts_with(b"PK\x01\x02") {
            return None;
        }
        let name_end = i + ENTRY + u16_at(&dir, i + 28);
        let name = String::from_utf8_lossy(dir.get(i + ENTRY..name_end)?).into_owned();
        if !name.ends_with('/') {
            out.push(Entry { name, crc: u32_at(&dir, i + 16) as u32, size: u32_at(&dir, i + 24) as u64 });
        }
        i = name_end + u16_at(&dir, i + 30) + u16_at(&dir, i + 32);
    }
    Some(out)
}

/// A `.zip` with `names` and no content, for the tests of every crate (stored, empty files),
/// with `comment` at its end.
pub fn fake(names: &[&str], comment: &str) -> Vec<u8> {
    let mut out = Vec::new();
    let mut dir = Vec::new();
    let len = |s: &str| (s.len() as u16).to_le_bytes();
    for n in names {
        let at = (out.len() as u32).to_le_bytes();
        out.extend(b"PK\x03\x04");
        out.extend([0u8; 22]);
        out.extend(len(n));
        out.extend([0u8; 2]);
        out.extend(n.as_bytes());
        dir.extend(b"PK\x01\x02");
        dir.extend([0u8; 24]);
        dir.extend(len(n));
        dir.extend([0u8; 12]);
        dir.extend(at);
        dir.extend(n.as_bytes());
    }
    let (at, size, count) = ((out.len() as u32).to_le_bytes(), (dir.len() as u32).to_le_bytes(), (names.len() as u16).to_le_bytes());
    out.extend(dir);
    out.extend(b"PK\x05\x06");
    out.extend([0u8; 4]);
    out.extend(count);
    out.extend(count);
    out.extend(size);
    out.extend(at);
    out.extend(len(comment));
    out.extend(comment.as_bytes());
    out
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::testdir::TestDir;

    #[test]
    fn names_come_in_order_without_the_folders() {
        let d = TestDir::create("lume-zipnames");
        let p = d.join("a.zip");
        let read = |bytes: &[u8]| {
            std::fs::write(&p, bytes).unwrap();
            list(&p)
        };
        assert_eq!(read(&fake(&["read me.txt", "sub/", "sub/Game.DSK"], "")).unwrap(), ["read me.txt", "sub/Game.DSK"]);
        // a comment moves the end record, even one that holds the record's own mark
        assert_eq!(read(&fake(&["a.rom"], "made by PK\x05\x06 someone, with a long enough comment")).unwrap(), ["a.rom"]);
        assert_eq!(read(&fake(&[], "")).unwrap(), Vec::<String>::new());
    }

    #[test]
    fn a_file_that_is_not_a_sound_zip_says_nothing() {
        let d = TestDir::create("lume-zipnames-bad");
        let p = d.join("a.zip");
        assert_eq!(list(&p), None, "no file");
        let good = fake(&["a.dsk", "b.txt"], "");
        // empty, text, cut at the start, cut at the end
        for bytes in [&b""[..], b"not a zip at all, only some text", &good[40..], &good[..good.len() - 5]] {
            std::fs::write(&p, bytes).unwrap();
            assert_eq!(list(&p), None, "{} bytes", bytes.len());
        }
        // a directory that points past the end, and the ZIP64 mark
        for value in [good.len() as u32, u32::MAX] {
            let mut b = good.clone();
            let at = b.len() - 6;
            b[at..at + 4].copy_from_slice(&value.to_le_bytes());
            std::fs::write(&p, &b).unwrap();
            assert_eq!(list(&p), None, "{value}");
        }
    }
}
