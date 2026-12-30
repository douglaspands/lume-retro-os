//! The arcade core of a game nobody chose a core for (launcher-adjustments 29).
//!
//! An arcade file is a romset, and each core lists the ones it knows. A game that the default core
//! of its system does not list does not open in it, so its default is the first emulator of the
//! catalog that lists it. Everything else stays: a game the default core lists, one no core lists,
//! and above all the player's own choice (of the game or of the system), which this only comes under.
//!
//! A few boards run too slowly on the default core and well on another one that lists them too
//! (emulator-code-tuning 8.8): a game of such a board has that core ([`Romsets::board`]), but only
//! when the archive has every file it loads. Being listed is not enough: a romset of another version
//! has the same name and does not open there.
//!
//! The table (`/usr/share/lume/arcade-cores.tsv`, lume_tool.arcade_titles) is made from the lists
//! inside the pinned sources of the cores: `<romset>\t<families>[\t<board>]`, sorted by romset, one
//! letter per family; the board is `<letter> <parent romset or -> <CRC-32>...`. It is read the first
//! time a list or a menu asks for it, never at the start.

use std::collections::HashSet;
use std::path::Path;

use crate::catalog::System;
use crate::zipnames;

pub const FILE: &str = "arcade-cores.tsv";

/// The letter of the core's family in the table; None for a core with no list there.
pub fn family(core: &str) -> Option<char> {
    [("fbalpha2012", 'a'), ("fbneo", 'n'), ("mame2003_plus", 'm')].into_iter().find(|(p, _)| core.strip_prefix(p).is_some_and(|r| r.is_empty() || r.starts_with('_'))).map(|(_, f)| f)
}

#[derive(Debug, Default)]
pub struct Romsets {
    text: String,
}

impl Romsets {
    /// Empty (nothing changes) without the table.
    pub fn load(table: &Path) -> Romsets {
        Romsets { text: std::fs::read_to_string(table).unwrap_or_default() }
    }

    /// The families that list `name`.
    pub fn families(&self, name: &str) -> Option<&str> {
        self.columns(name).map(|v| v.split('\t').next().unwrap_or(v))
    }

    /// The line of `name` without its key.
    fn columns(&self, name: &str) -> Option<&str> {
        let t = self.text.as_str();
        let (mut lo, mut hi) = (0, t.len());
        while lo < hi {
            let mid = lo + (hi - lo) / 2;
            // the line that has the byte `mid` (bytes: a header may have any character)
            let b = t.as_bytes();
            let start = b[..mid].iter().rposition(|c| *c == b'\n').map_or(0, |i| i + 1);
            let end = b[mid..].iter().position(|c| *c == b'\n').map_or(t.len(), |i| mid + i);
            let line = t.get(start..end)?;
            let (key, value) = line.split_once('\t').unwrap_or((line, ""));
            match if line.starts_with('#') { std::cmp::Ordering::Less } else { key.cmp(name) } {
                std::cmp::Ordering::Equal => return Some(value),
                std::cmp::Ordering::Less => lo = end + 1,
                std::cmp::Ordering::Greater => hi = start,
            }
        }
        None
    }

    /// The core to put before the default one for the game `file` of `system`; None: the default stays.
    pub fn pick(&self, system: &System, arch: &str, file: &str) -> Option<String> {
        system.romset.as_ref()?;
        let default = family(system.default_core(arch)?)?;
        let name = Path::new(file).file_stem()?.to_str()?.to_ascii_lowercase();
        let known = self.families(&name)?;
        if known.contains(default) {
            return None;
        }
        Self::first_of(system, arch, |f| known.contains(f))
    }

    /// The core that runs the board of the game `rom` better than the default one of `system`, when
    /// `rom` is an archive that opens in it. Reads the directory of the archive, only for the few games
    /// of such a board; anything that cannot be read leaves the default.
    pub fn board(&self, system: &System, arch: &str, rom: &Path) -> Option<String> {
        system.romset.as_ref()?;
        if !rom.extension()?.eq_ignore_ascii_case("zip") {
            return None;
        }
        let name = rom.file_stem()?.to_str()?.to_ascii_lowercase();
        let mut words = self.columns(&name)?.split_once('\t')?.1.split(' ');
        let better = words.next()?.chars().next()?;
        if family(system.default_core(arch)?)? == better {
            return None;
        }
        let core = Self::first_of(system, arch, |f| f == better)?;
        let parent = words.next()?;
        let wanted: Vec<u32> = words.map(|w| u32::from_str_radix(w, 16)).collect::<Result<_, _>>().ok()?;
        let crcs = |p: &Path| zipnames::entries(p).map(|v| v.into_iter().map(|e| e.crc).collect::<HashSet<u32>>());
        let own = crcs(rom)?;
        let mut missing = wanted.iter().filter(|c| !own.contains(c)).peekable();
        if missing.peek().is_some() {
            // a clone may leave the files it shares in the archive of its parent
            let theirs = (parent != "-").then(|| crcs(&rom.with_file_name(format!("{parent}.zip")))).flatten()?;
            if missing.any(|c| !theirs.contains(c)) {
                return None;
            }
        }
        (!wanted.is_empty()).then_some(core)
    }

    fn first_of(system: &System, arch: &str, wanted: impl Fn(char) -> bool) -> Option<String> {
        system.emulators(arch).into_iter().filter_map(|e| e.core).find(|c| family(c).is_some_and(&wanted))
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::catalog::{Catalog, Emulator};

    fn table(text: &str) -> Romsets {
        Romsets { text: text.into() }
    }

    fn catalog() -> Catalog {
        Catalog::load(&crate::testdir::repo_catalog()).unwrap()
    }

    #[test]
    fn families_of_cores() {
        for (core, f) in [("fbalpha2012_lume", Some('a')), ("fbneo", Some('n')), ("fbneo_pgo_lume", Some('n')), ("mame2003_plus_pgo_lume", Some('m')),
                          ("mame2000_lume", None), ("fbneofork", None), ("gpsp_lume", None)] {
            assert_eq!(family(core), f, "{core}");
        }
    }

    #[test]
    fn every_line_is_found() {
        let text = "# note\n# ção\n1941\tamn\nb\tn\nbb\tm\nz\ta\n";
        for t in [table(text), table(text.trim_end())] {
            for (k, v) in [("1941", Some("amn")), ("b", Some("n")), ("bb", Some("m")), ("z", Some("a")), ("", None), ("0", None), ("ba", None), ("zz", None), ("# note", None)] {
                assert_eq!(t.families(k), v, "{k}");
            }
        }
        assert_eq!(table("").families("b"), None);
    }

    #[test]
    fn only_a_game_the_default_does_not_list_changes() {
        let (t, cat) = (table("both\tan\nneo\tn\nold\tm\nmany\tmn\n".split_inclusive('\n').collect::<std::collections::BTreeSet<_>>().into_iter().collect::<String>().as_str()), catalog());
        let s = cat.system("arcade").unwrap();
        for arch in ["armv7", "aarch64"] {
            assert_eq!(t.pick(s, arch, "./both.zip"), None);
            assert_eq!(t.pick(s, arch, "./unknown.zip"), None);
            assert_eq!(t.pick(s, arch, "./NEO.zip").as_deref(), Some("fbneo_pgo_lume"));
            // the order of the catalog
            assert_eq!(t.pick(s, arch, "./many.7z").as_deref(), Some("mame2003_plus_pgo_lume"));
            // a system without that core keeps its default
            assert_eq!(t.pick(cat.system("cps1").unwrap(), arch, "./old.zip"), None);
            // CPS-3 has another default
            assert_eq!(t.pick(cat.system("cps3").unwrap(), arch, "./neo.zip"), None);
            // no romsets, no table
            assert_eq!(t.pick(cat.system("snes").unwrap(), arch, "./neo.zip"), None);
        }
    }

    fn zip(path: &Path, crcs: &[u32]) {
        std::fs::write(path, zipnames::fake_crcs(crcs)).unwrap();
    }

    #[test]
    fn a_board_gets_its_core_only_with_an_archive_that_opens_there() {
        let d = crate::testdir::TestDir::create("romsets-board");
        let cat = catalog();
        let s = cat.system("arcade").unwrap();
        let t = table("clone\tam\tm slow 00000003 000000aa\nother\tamn\nslow\tamn\tm - 000000aa ffffffbb\n");
        assert_eq!((t.families("slow"), t.families("other"), t.families("clone")), (Some("amn"), Some("amn"), Some("am")));
        let mame = Some("mame2003_plus_pgo_lume");
        for arch in ["armv7", "aarch64"] {
            let slow = d.join("slow.zip");
            let _ = std::fs::remove_file(&slow);
            let core = |p: &Path| t.board(s, arch, p);
            assert_eq!(core(&slow), None, "no such file");
            zip(&slow, &[0xffff_ffbb, 7, 0xaa]);
            assert_eq!(core(&slow).as_deref(), mame, "every file, one more and another order");
            assert_eq!(t.pick(s, arch, "./slow.zip"), None, "the default core lists it");
            // the clone: its own files here, the shared ones in the parent
            let clone = d.join("CLONE.ZIP");
            zip(&clone, &[3]);
            assert_eq!(core(&clone).as_deref(), mame);
            zip(&slow, &[0xffff_ffbb, 7]);
            assert_eq!((core(&slow), core(&clone)), (None, None), "another version of the romset");
            std::fs::remove_file(&slow).unwrap();
            assert_eq!(core(&clone), None, "no parent");
            zip(&clone, &[3, 0xaa]);
            assert_eq!(core(&clone).as_deref(), mame, "whole, without the parent");
            for bad in [&b"not a zip"[..], b""] {
                std::fs::write(&slow, bad).unwrap();
                assert_eq!(core(&slow), None);
            }
            zip(&d.join("slow.7z"), &[0xffff_ffbb, 0xaa]);
            zip(&d.join("other.zip"), &[0xffff_ffbb, 0xaa]);
            zip(&slow, &[0xffff_ffbb, 0xaa]);
            assert_eq!((core(&d.join("slow.7z")), core(&d.join("other.zip"))), (None, None));
            // a system without that core, and one without romsets
            assert_eq!((t.board(cat.system("cps1").unwrap(), arch, &slow), t.board(cat.system("snes").unwrap(), arch, &slow)), (None, None));
            // it is the default already
            assert_eq!(t.board(&s.with_core(arch, "mame2003_plus"), arch, &slow), None);
        }
        // a damaged table changes nothing
        zip(&d.join("slow.zip"), &[0xaa]);
        for line in ["slow\tam\t", "slow\tam\tm", "slow\tam\tm -", "slow\tam\tm - xyz", "slow\tam\tz - 000000aa"] {
            assert_eq!(table(line).board(s, "aarch64", &d.join("slow.zip")), None, "{line:?}");
        }
    }

    #[test]
    fn the_picked_core_goes_first_and_the_others_stay() {
        let cat = catalog();
        let s = cat.system("arcade").unwrap();
        let own = s.with_core("armv7", "fbneo_pgo_lume");
        assert_eq!(own.default_core("armv7"), Some("fbneo_pgo_lume"));
        let (mut a, mut b) = (own.emulators("armv7"), s.emulators("armv7"));
        assert_eq!(a[0], Emulator::libretro("fbneo_pgo_lume"));
        a.sort_by_key(|e| e.core.clone());
        b.sort_by_key(|e| e.core.clone());
        assert_eq!(a, b);
    }

    #[test]
    fn the_table_of_the_image() {
        let t = Romsets::load(&Path::new(env!("CARGO_MANIFEST_DIR")).join("../../aports/lume-games/files/usr/share/lume").join(FILE));
        assert_eq!(t.families("1941"), Some("amn"));
        // the first and the last line, and every one between
        let mut n = 0;
        for l in t.text.lines().filter(|l| !l.starts_with('#')) {
            let (k, v) = l.split_once('\t').unwrap();
            assert_eq!(t.columns(k), Some(v));
            assert!(t.families(k).is_some_and(|f| f.len() <= 3 && f.chars().all(|c| "amn".contains(c))), "{k}");
            n += 1;
        }
        assert!(n > 5000);
        assert!(Romsets::load(Path::new("/nonexistent")).families("1941").is_none());
    }
}
