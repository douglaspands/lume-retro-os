//! The names inside a `.zip`, read from its central directory only (msx-core D6): nothing is
//! extracted and the games' bytes are never read, so the cost is two or three short reads at the
//! end of the file whatever its size. No dependency: the format's few fields are read here.
//! Only [`read`] unpacks a file, for who needs its bytes (msx-core 5.3).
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
    method: usize,
    packed: usize,
    /// where its local header is
    at: usize,
}

/// The largest file unpacked: no game of the systems that ask for it comes near.
const MAX_FILE: u64 = 64 << 20;
/// The header before a file's data, without its name and extra field.
const LOCAL: usize = 30;

/// The bytes of a file of the archive, checked against its CRC. None for a damaged or too large
/// one, and for a method other than stored and deflate.
pub fn read(path: &Path, e: &Entry) -> Option<Vec<u8>> {
    if e.size > MAX_FILE || e.packed as u64 > MAX_FILE {
        return None;
    }
    let f = data_of(path, e)?;
    let mut data = Vec::new();
    f.take(e.packed as u64).read_to_end(&mut data).ok()?;
    if e.method == 8 {
        data = miniz_oxide::inflate::decompress_to_vec_with_limit(&data, e.size as usize).ok()?;
    } else if e.method != 0 {
        return None;
    }
    (data.len() as u64 == e.size && crate::linkfit::crc32(&data) == e.crc).then_some(data)
}

/// The first bytes of a file of the archive, `n` at most, reading little more than them. They are not
/// checked against the CRC, which is of the whole file.
pub fn head(path: &Path, e: &Entry, n: usize) -> Option<Vec<u8>> {
    let mut f = data_of(path, e)?;
    let mut data = Vec::new();
    // a deflated start is never much longer than the bytes it gives
    f.by_ref().take(e.packed.min(2 * n + 1024) as u64).read_to_end(&mut data).ok()?;
    if e.method == 8 {
        data = miniz_oxide::inflate::decompress_to_vec_with_limit(&data, n).unwrap_or_else(|cut| cut.output);
    } else if e.method != 0 {
        return None;
    }
    data.truncate(n);
    Some(data)
}

/// The archive open where the data of `e` begins.
fn data_of(path: &Path, e: &Entry) -> Option<File> {
    let mut f = File::open(path).ok()?;
    let mut head = [0u8; LOCAL];
    f.seek(SeekFrom::Start(e.at as u64)).ok()?;
    f.read_exact(&mut head).ok()?;
    if !head.starts_with(b"PK\x03\x04") {
        return None;
    }
    f.seek(SeekFrom::Current((u16_at(&head, 26) + u16_at(&head, 28)) as i64)).ok()?;
    Some(f)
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
            out.push(Entry {
                name,
                crc: u32_at(&dir, i + 16) as u32,
                size: u32_at(&dir, i + 24) as u64,
                method: u16_at(&dir, i + 10),
                packed: u32_at(&dir, i + 20),
                at: u32_at(&dir, i + 42),
            });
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

/// [`fake`] with one file for each of these CRCs in its directory, for the tests of every crate.
pub fn fake_crcs(crcs: &[u32]) -> Vec<u8> {
    let names: Vec<String> = (0..crcs.len()).map(|i| format!("r{i}")).collect();
    let mut out = fake(&names.iter().map(String::as_str).collect::<Vec<_>>(), "");
    let mut at = 0;
    for c in crcs {
        at += out[at..].windows(4).position(|w| w == b"PK\x01\x02").expect("one entry for each name");
        out[at + 16..at + 20].copy_from_slice(&c.to_le_bytes());
        at += 4;
    }
    out
}

/// A sound `.zip` with one file, stored or deflated, for the tests of every crate.
pub fn one(name: &str, data: &[u8], deflated: bool) -> Vec<u8> {
    let body = if deflated { miniz_oxide::deflate::compress_to_vec(data, 6) } else { data.to_vec() };
    let mut out = fake(&[name], "");
    let start = LOCAL + name.len();
    out.splice(start..start, body.iter().copied());
    let dir = start + body.len();
    let (packed, size) = ((body.len() as u32).to_le_bytes(), (data.len() as u32).to_le_bytes());
    out[dir + 10] = if deflated { 8 } else { 0 };
    out[dir + 16..dir + 20].copy_from_slice(&crate::linkfit::crc32(data).to_le_bytes());
    out[dir + 20..dir + 24].copy_from_slice(&packed);
    out[dir + 24..dir + 28].copy_from_slice(&size);
    let end = out.len() - END + 16;
    out[end..end + 4].copy_from_slice(&(dir as u32).to_le_bytes());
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
    fn a_file_is_unpacked_only_when_its_bytes_are_right() {
        let d = TestDir::create("lume-zipnames-read");
        let p = d.join("a.zip");
        let data: Vec<u8> = (0..50_000u32).map(|i| (i / 7) as u8).collect();
        let get = |bytes: &[u8]| {
            std::fs::write(&p, bytes).unwrap();
            read(&p, &entries(&p).unwrap()[0])
        };
        for deflated in [false, true] {
            let good = one("sub/a.rom", &data, deflated);
            assert_eq!(get(&good).as_deref(), Some(&data[..]));
            let mut bad = good.clone();
            bad[60] ^= 1;
            assert_eq!(get(&bad), None, "a changed byte");
            let mut bad = good.clone();
            bad[0] = 0;
            assert_eq!(get(&bad), None, "no local header");
        }
        // another method, and a size that would not fit
        let good = one("a.rom", &data, false);
        let dir = good.windows(4).rposition(|w| w == b"PK\x01\x02").unwrap();
        for (at, byte) in [(10, 12), (27, 0x7f)] {
            let mut bad = good.clone();
            bad[dir + at] = byte;
            assert_eq!(get(&bad), None);
        }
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
