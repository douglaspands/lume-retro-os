//! `.lume-card`, the hidden file in the root of card 2 (openspec second-card, D3; docs/SERVICOS.md,
//! section 9): which card it is, and how many times it was mounted as card 2.
//!
//! ```text
//! version 1
//! id 3f9c0a17be52d846
//! count 42
//! ```
//!
//! `id` is 16 lowercase hex digits, random, made once per card (a format makes a new one). `count`
//! goes up by one at each mount as card 2, on any console: a card whose pair changed was used
//! elsewhere. The pair does not see a PC, nor a console that had the card in slot 1.
//!
//! `lume-card` (shell) is the only writer, with [`Mark::next`]'s rule, right after the mount and
//! before anything else is written: a temporary in the same folder, a sync, a rename.
//! `lume-cardid` (C) reads it from the raw device, so the file is one sector at most ([`MAX_LEN`]).
//! The launcher takes the pair from the state of `lume-card` (`cardreq::KEY_SLOT2_ID`).
//!
//! The file is good whole or not at all: missing, cut, or anything else out of the format is a
//! card without a mark, which gets a new id. A half that looks good is never kept, so an old pair
//! cannot come back.

use std::io::Read;
use std::path::Path;

/// The name in the root of the card.
pub const FILE: &str = ".lume-card";
/// Longest file: one sector.
pub const MAX_LEN: usize = 512;
/// The last count (nine digits, plain arithmetic in the shell and in C): then a new id.
pub const COUNT_MAX: u32 = 999_999_999;

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Mark {
    id: String,
    count: u32,
}

impl Mark {
    /// None for an id that is not 16 lowercase hex digits, or a count out of 1 to [`COUNT_MAX`].
    pub fn new(id: &str, count: u32) -> Option<Mark> {
        let hex = id.len() == 16 && id.bytes().all(|b| b.is_ascii_digit() || (b'a'..=b'f').contains(&b));
        (hex && (1..=COUNT_MAX).contains(&count)).then(|| Mark { id: id.into(), count })
    }

    pub fn id(&self) -> &str {
        &self.id
    }

    pub fn count(&self) -> u32 {
        self.count
    }

    /// Reads the pair `<id> <count>` (the value of the state's key). The count is decimal without
    /// a leading zero, which the shell would take for octal.
    pub fn parse_pair(text: &str) -> Option<Mark> {
        let (id, count) = text.split_once(' ')?;
        if count.starts_with('0') || !count.bytes().all(|b| b.is_ascii_digit()) {
            return None;
        }
        Mark::new(id, count.parse().ok()?)
    }

    /// The pair `<id> <count>`.
    pub fn pair(&self) -> String {
        format!("{} {}", self.id, self.count)
    }

    /// Reads the file text: the three lines, in this order. Lines after them are skipped.
    pub fn parse(text: &str) -> Option<Mark> {
        if text.len() > MAX_LEN || !text.ends_with('\n') {
            return None;
        }
        let mut lines = text.split('\n');
        if lines.next()? != "version 1" {
            return None;
        }
        let (id, count) = (lines.next()?.strip_prefix("id ")?, lines.next()?.strip_prefix("count ")?);
        Mark::parse_pair(&format!("{id} {count}"))
    }

    /// The file text.
    pub fn render(&self) -> String {
        format!("version 1\nid {}\ncount {}\n", self.id, self.count)
    }

    /// The mark in the root folder `root` of a mounted card; None without a good one.
    pub fn read(root: &Path) -> Option<Mark> {
        let mut data = Vec::new();
        std::fs::File::open(root.join(FILE)).ok()?.take(MAX_LEN as u64 + 1).read_to_end(&mut data).ok()?;
        Mark::parse(std::str::from_utf8(&data).ok()?)
    }

    /// What a mount writes: the same id and one more, or `fresh` (a new random id) from 1 on a
    /// card without a good mark, or past the last count. None when `fresh` is needed and is no id.
    pub fn next(old: Option<&Mark>, fresh: &str) -> Option<Mark> {
        match old {
            Some(m) if m.count < COUNT_MAX => Some(Mark { id: m.id.clone(), count: m.count + 1 }),
            _ => Mark::new(fresh, 1),
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    const ID: &str = "3f9c0a17be52d846";
    const FRESH: &str = "00112233445566ff";
    const SAMPLE: &str = "version 1\nid 3f9c0a17be52d846\ncount 42\n";

    #[test]
    fn the_file_is_frozen_and_round_trips() {
        let m = Mark::new(ID, 42).unwrap();
        assert_eq!(m.render(), SAMPLE);
        assert_eq!(Mark::parse(SAMPLE), Some(m.clone()));
        assert_eq!(m.pair(), "3f9c0a17be52d846 42");
        assert_eq!(Mark::parse_pair(&m.pair()), Some(m));
        assert!(Mark::new(ID, COUNT_MAX).unwrap().render().len() <= MAX_LEN);
        // a later build may add lines
        assert_eq!(Mark::parse(&format!("{SAMPLE}name x\n")).unwrap().count(), 42);
    }

    #[test]
    fn a_damaged_file_is_no_mark() {
        for n in 0..SAMPLE.len() {
            assert_eq!(Mark::parse(&SAMPLE[..n]), None, "cut at {n}");
        }
        for (a, b) in [
            ("version 1", "version 2"),
            ("version 1\n", ""),
            ("id 3f", "id 3F"),
            ("id 3f", "id 3"),
            ("id ", "id  "),
            ("count 42", "count 0"),
            ("count 42", "count 042"),
            ("count 42", "count -1"),
            ("count 42", "count +4"),
            ("count 42", "count 1000000000"),
            ("count 42", "count 99999999999999999999"),
            ("count 42", "count "),
            ("\n", "\r\n"),
        ] {
            let bad = SAMPLE.replace(a, b);
            assert_ne!(bad, SAMPLE);
            assert_eq!(Mark::parse(&bad), None, "{bad:?}");
        }
        assert_eq!(Mark::parse(&format!("{SAMPLE}{}\n", "x".repeat(MAX_LEN))), None);
    }

    #[test]
    fn the_count_goes_up_at_each_mount() {
        let d = crate::testdir::TestDir::create("lume-cardmark");
        assert_eq!(Mark::read(&d), None, "no file");
        let mount = |fresh| {
            let m = Mark::next(Mark::read(&d).as_ref(), fresh).unwrap();
            crate::atomic::write(&d.join(FILE), m.render().as_bytes()).unwrap();
            (m.id().to_string(), m.count())
        };
        assert_eq!(mount(ID), (ID.into(), 1));
        assert_eq!(mount(FRESH), (ID.into(), 2), "the id stays");
        // zeros, as a power cut can leave them; not UTF-8; a folder in its place
        for junk in [&[0u8; 48][..], &[0xff, 0xfe, 0x0a]] {
            std::fs::write(d.join(FILE), junk).unwrap();
            assert_eq!(Mark::read(&d), None);
        }
        assert_eq!(mount(FRESH), (FRESH.into(), 1), "a new card, never the old id again");
        std::fs::remove_file(d.join(FILE)).unwrap();
        std::fs::create_dir(d.join(FILE)).unwrap();
        assert_eq!(Mark::read(&d), None);
        assert_eq!(Mark::next(Mark::new(ID, COUNT_MAX).as_ref(), FRESH), Mark::new(FRESH, 1));
        assert_eq!(Mark::next(None, "not an id"), None);
    }

    /// The reading lines of docs/SERVICOS.md, section 9, on the same texts.
    #[test]
    fn the_shell_reads_the_same_pair() {
        const READ: &str = r#"id= n=
{ read -r k v && [ "$k $v" = "version 1" ] && read -r k id && [ "$k" = id ] &&
	read -r k n && [ "$k" = count ]; } < "$1" || id=
case $id in *[!0-9a-f]*) id= ;; esac
case $n in '' | 0* | *[!0-9]* | ??????????*) id= ;; esac
if [ ${#id} = 16 ] && [ "$n" -lt 999999999 ]; then echo "$id $((n + 1))"; else echo "new 1"; fi"#;
        let doc = std::fs::read_to_string(crate::testdir::repo().join("docs/SERVICOS.md")).unwrap();
        assert!(READ.lines().take(5).all(|l| doc.lines().any(|d| d == l)), "the document shows these lines");
        let d = crate::testdir::TestDir::create("lume-cardmark-sh");
        let sh = |text: &str| {
            std::fs::write(d.join("f"), text).unwrap();
            let out = std::process::Command::new("sh").args(["-c", READ, "sh"]).arg(d.join("f")).output().unwrap();
            String::from_utf8(out.stdout).unwrap().trim_end().to_string()
        };
        for text in [
            SAMPLE.to_string(),
            String::new(),
            "version 1\n".into(),
            "version 1\nid 3f9c0a17be52d846\n".into(),
            SAMPLE.replace("42", "042"),
            SAMPLE.replace("42", "4x"),
            SAMPLE.replace("42", "1000000000"),
            SAMPLE.replace("42", "999999999"),
            SAMPLE.replace("3f", "3F"),
            SAMPLE.replace("3f", "3"),
            SAMPLE.replace("version 1", "version 2"),
        ] {
            let want = Mark::next(Mark::parse(&text).as_ref(), FRESH).unwrap();
            let want = if want.id() == FRESH { "new 1".into() } else { want.pair() };
            assert_eq!(sh(&text), want, "{text:?}");
        }
    }
}
