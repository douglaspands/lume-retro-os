//! The arcade core of a game nobody chose a core for (launcher-adjustments 29).
//!
//! An arcade file is a romset, and each core lists the ones it knows. A game that the default core
//! of its system does not list does not open in it, so its default is the first emulator of the
//! catalog that lists it. Everything else stays: a game the default core lists, one no core lists,
//! and above all the player's own choice (of the game or of the system), which this only comes under.
//!
//! The table (`/usr/share/lume/arcade-cores.tsv`, lume_tool.arcade_titles) is made from the lists
//! inside the pinned sources of the cores: `<romset>\t<families>`, sorted by romset, one letter per
//! family. It is read the first time a list or a menu asks for it, never at the start.

use std::path::Path;

use crate::catalog::System;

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
        system.emulators(arch).into_iter().filter_map(|e| e.core).find(|c| family(c).is_some_and(|f| known.contains(f)))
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
            assert_eq!(t.families(k), Some(v));
            n += 1;
        }
        assert!(n > 5000);
        assert!(Romsets::load(Path::new("/nonexistent")).families("1941").is_none());
    }
}
