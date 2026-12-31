//! The core of a cartridge with a chip that the core of its system runs too slowly.
//!
//! The rule is the `chip_cores` of the system in the catalog, by chip and by architecture: only
//! where it was measured. The game is known by what its cartridge declares, never by its name, and
//! the choice of the player (of the game or of the system) comes first, as with the arcade boards
//! (romsets.rs). Only the first bytes of the file are read, also inside a `.zip`; a `.7z`, a file in
//! another order (`.smd`) and one that cannot be read keep the core of the system.

use std::io::Read;
use std::path::Path;

use crate::catalog::{System, ARCHIVES};
use crate::zipnames;

/// How much of a cartridge says its chip.
const HEAD: usize = 0x814;

/// The chip declared at the start of a cartridge, by its name in `chip_cores`.
fn chip(head: &[u8]) -> Option<&'static str> {
    let has = |at: usize, mark: &[u8]| head.get(at..at + mark.len()) == Some(mark);
    // SVP: the memory field of the Mega Drive header, the mark Genesis Plus GX goes by, and the one in
    // the program that PicoDrive asks for too: without it the game would not run there
    (has(0x100, b"SEGA") && has(0x1c8, b"SV") && has(0x810, b"OHMP")).then_some("svp")
}

fn head(system: &System, rom: &Path) -> Option<Vec<u8>> {
    let kind = |name: &str| Path::new(name).extension().map(|e| e.to_string_lossy().to_ascii_lowercase());
    let own = kind(rom.to_str()?)?;
    if own == "zip" {
        let game = |name: &str| kind(name).is_some_and(|k| system.extensions.contains(&k) && !ARCHIVES.contains(&k.as_str()));
        let e = zipnames::entries(rom)?.into_iter().find(|e| game(&e.name))?;
        return zipnames::head(rom, &e, HEAD);
    }
    let mut out = Vec::new();
    std::fs::File::open(rom).ok()?.take(HEAD as u64).read_to_end(&mut out).ok()?;
    Some(out)
}

/// The core for the chip of the game `rom` of `system` on `arch`; None: the default stays. A system
/// with no rule for the architecture reads nothing.
pub fn core(system: &System, arch: &str, rom: &Path) -> Option<String> {
    if !system.chip_cores.values().any(|by_arch| by_arch.contains_key(arch)) {
        return None;
    }
    system.chip_cores.get(chip(&head(system, rom)?)?)?.get(arch).cloned()
}

/// The start of a cartridge that declares the SVP, for the tests of every crate.
pub fn fake_svp() -> Vec<u8> {
    let mut b = vec![0u8; 0x4000];
    for (at, mark) in [(0x100, &b"SEGA MEGA DRIVE"[..]), (0x1c8, b"SV"), (0x810, b"OHMP")] {
        b[at..at + mark.len()].copy_from_slice(mark);
    }
    b
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::catalog::Catalog;

    #[test]
    fn the_chip_is_the_one_the_cartridge_declares() {
        let good = fake_svp();
        assert_eq!(chip(&good), Some("svp"));
        for at in [0x100, 0x1c8, 0x1c9, 0x810] {
            let mut b = good.clone();
            b[at] = b' ';
            assert_eq!(chip(&b), None, "{at:#x}");
        }
        assert_eq!((chip(&good[..HEAD]), chip(&good[..HEAD - 1]), chip(b"")), (Some("svp"), None, None));
    }

    #[test]
    fn only_that_cartridge_and_only_where_it_was_measured() {
        let d = crate::testdir::TestDir::create("cartchip");
        let cat = Catalog::load(&crate::testdir::repo_catalog()).unwrap();
        let s = cat.system("megadrive").unwrap();
        let (svp, plain) = (fake_svp(), vec![0u8; 0x4000]);
        let pico = Some("picodrive_lume");
        let of = |name: &str, bytes: &[u8]| {
            let p = d.join(name);
            std::fs::write(&p, bytes).unwrap();
            assert_eq!(core(s, "armv7", &p), None, "not measured on the GA36");
            assert_eq!(core(cat.system("snes").unwrap(), "aarch64", &p), None);
            core(s, "aarch64", &p)
        };
        for name in ["a.md", "A.BIN", "a.gen"] {
            assert_eq!((of(name, &svp).as_deref(), of(name, &plain)), (pico, None), "{name}");
        }
        // noise after the header, so that the packed file is long
        let noisy: Vec<u8> = svp.iter().copied().chain((0..200_000u32).map(|i| (i.wrapping_mul(2_654_435_761) >> 24) as u8)).collect();
        for deflated in [false, true] {
            for rom in [&svp, &noisy] {
                assert_eq!(of("a.zip", &zipnames::one("sub/a.MD", rom, deflated)).as_deref(), pico);
            }
            assert_eq!(of("a.zip", &zipnames::one("a.md", &plain, deflated)), None);
            assert_eq!(of("a.zip", &zipnames::one("a.txt", &svp, deflated)), None, "no game inside");
        }
        for bad in [&b""[..], b"SEGA", b"not a zip"] {
            assert_eq!((of("a.md", bad), of("b.zip", bad), of("a.7z", bad)), (None, None, None));
        }
        assert_eq!(core(s, "aarch64", &d.join("none.md")), None);
    }
}
