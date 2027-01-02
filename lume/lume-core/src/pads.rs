//! The pads of a system and their button profiles (controller-profiles D1 to D5), from the
//! catalog fields `pads` and `pad_wires`, and the keys an emulator gets for the chosen ones.
//! `lume_tool.pads` is the same in Python; tests/fixtures/pad-keys.txt freezes the keys for both.
//! The format is in docs/CATALOG.md, "Controles e perfis de botões":
//!
//! ```text
//! lume_pad_map=y:l,x:x,b:y,a:b,l:r,r:a,l2:-,r2:-     what each button of the console acts as
//! lume_pad_type_p1=513                               the libretro device of each port
//! lume_pad_type_p2=513
//! lume_core_options=name=value;name=value            only when the emulator needs them
//! ```
//!
//! With nothing chosen no key is sent and the emulator does what it always did, but for a system
//! with `pads_always` ([`crate::options::Effective::pad_keys`]).

use std::collections::BTreeMap;

use serde::Deserialize;

use crate::catalog::{Emulator, System};

/// A text of the screen in the three languages.
#[derive(Debug, Clone, PartialEq, Eq, Deserialize)]
pub struct Name {
    pub en: String,
    pub pt: String,
    pub es: String,
}

impl Name {
    /// English for any other language.
    pub fn get(&self, lang: &str) -> &str {
        match lang {
            "pt" => &self.pt,
            "es" => &self.es,
            _ => &self.en,
        }
    }
}

#[derive(Debug, Clone, PartialEq, Eq, Deserialize)]
pub struct Pad {
    pub id: String,
    pub name: Name,
    /// X and Y are the turbo of A and B with this pad: it has two buttons on the front
    #[serde(default)]
    pub turbo: bool,
    /// what selects the pad in each emulator: a libretro core, or a native runner by its id
    #[serde(rename = "use")]
    pub select: BTreeMap<String, Select>,
    /// never empty; the first is the one a newly chosen pad starts in
    pub profiles: Vec<Profile>,
}

#[derive(Debug, Clone, PartialEq, Eq, Deserialize)]
pub struct Select {
    /// the libretro device number
    #[serde(rename = "type")]
    pub device: u32,
    #[serde(default)]
    pub options: BTreeMap<String, String>,
}

#[derive(Debug, Clone, PartialEq, Eq, Deserialize)]
pub struct Profile {
    pub id: String,
    pub name: Name,
    /// it needs the right stick: not offered on a console without one
    #[serde(default)]
    pub right_stick: bool,
    /// button or stick of the console ([`BUTTONS`], `ls`, `rs`) -> what it is on the original pad,
    /// as the screen shows it; a button that is not here does nothing
    pub map: BTreeMap<String, String>,
}

/// The buttons of the console a profile speaks of, each with RetroArch's name, in the order of the map.
pub const BUTTONS: [(&str, &str); 8] = [("y", "y"), ("x", "x"), ("b", "b"), ("a", "a"), ("l1", "l"), ("r1", "r"), ("l2", "l2"), ("r2", "r2")];
/// The sticks of the console, each with the letter RetroArch's axes start with.
const STICKS: [(&str, &str); 2] = [("ls", "l"), ("rs", "r")];
/// A button that does nothing, in `lume_pad_map`.
const NOWHERE: &str = "-";

/// What the emulator is told about a chosen pad and profile.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct PadKeys {
    pub map: String,
    /// of port 1 and port 2
    pub types: [u32; 2],
    /// empty = none
    pub options: String,
    /// `lume_turbo_xy`: X and Y stay the turbo of A and B
    pub turbo: bool,
}

impl PadKeys {
    /// The `KEY=VALUE` of `--lume-set`, for RetroArch. The turbo has a key of its own, which the
    /// launcher already sends.
    pub fn sets(&self) -> Vec<String> {
        let mut out = vec![format!("lume_pad_map={}", self.map)];
        out.extend(self.types.iter().zip(1..).map(|(t, port)| format!("lume_pad_type_p{port}={t}")));
        if !self.options.is_empty() {
            out.push(format!("lume_core_options={}", self.options));
        }
        out
    }

    /// The environment of a native runner (saturn-run): the same map, and the type of player 1.
    pub fn env(&self) -> [(String, String); 2] {
        [("LUME_PAD_MAP".into(), self.map.clone()), ("LUME_PAD_TYPE".into(), self.types[0].to_string())]
    }
}

impl Pad {
    pub fn profile(&self, id: &str) -> Option<&Profile> {
        self.profiles.iter().find(|p| p.id == id)
    }
}

/// The name an emulator has in `pad_wires`, in `use` and in `screen_type`.
pub(crate) fn key_of(e: &Emulator) -> &str {
    e.core.as_deref().unwrap_or(&e.runner)
}

impl System {
    pub fn pad(&self, id: &str) -> Option<&Pad> {
        self.pads.iter().find(|p| p.id == id)
    }

    /// The pads the player chooses from in `emulator`; empty = no choice there.
    pub fn pads_in(&self, emulator: &Emulator) -> &[Pad] {
        if self.pad_wires.contains_key(key_of(emulator)) { &self.pads } else { &[] }
    }

    /// The keys of a chosen pad and profile in `emulator`, which already says the console: the
    /// consoles differ only where their emulators do. `None` = one of the three is not in the
    /// catalog.
    pub fn pad_keys(&self, emulator: &Emulator, pad: &str, profile: &str) -> Option<PadKeys> {
        let pad = self.pad(pad)?;
        let profile = pad.profile(profile)?;
        let wires = self.pad_wires.get(key_of(emulator))?;
        let select = pad.select.get(key_of(emulator))?;
        let turbo = pad.turbo && self.turbo_xy;
        let mut out: Vec<String> = Vec::new();
        for (button, own) in BUTTONS {
            let target = match profile.map.get(button) {
                // the turbo reads them after the map
                _ if turbo && matches!(button, "x" | "y") => own,
                Some(original) => wires.get(original)?,
                None => NOWHERE,
            };
            out.push(format!("{own}:{target}"));
        }
        // a button the profiles do not speak of (Select) does not press what it does not show
        let spoken = |w: &str| BUTTONS.iter().any(|(_, own)| *own == w) || STICKS.iter().any(|(s, _)| *s == w);
        let mut others: Vec<&String> = wires.values().filter(|w| !spoken(w)).collect();
        others.sort();
        out.extend(others.iter().map(|w| format!("{w}:{NOWHERE}")));
        for (stick, side) in STICKS {
            let Some(original) = profile.map.get(stick) else { continue };
            let target = wires.get(original)?;
            if target != stick {
                let (_, to) = STICKS.iter().find(|(s, _)| s == target)?;
                out.extend(["x+", "x-", "y+", "y-"].map(|axis| format!("{side}_{axis}:{to}_{axis}")));
            }
        }
        let options = select.options.iter().map(|(k, v)| format!("{k}={v}")).collect::<Vec<_>>().join(";");
        Some(PadKeys { map: out.join(","), types: [select.device; 2], options, turbo })
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::catalog::Catalog;

    fn catalog() -> Catalog {
        Catalog::load(&crate::testdir::repo_catalog()).unwrap()
    }

    fn emulator(name: &str) -> Emulator {
        if name == "saturn" { Emulator { runner: name.into(), core: None } } else { Emulator::libretro(name) }
    }

    /// The frozen keys, the same file tests/unit/test_pads.py reads: every pad and profile of every
    /// system in every emulator, in the order of the catalog.
    #[test]
    fn the_keys_are_the_frozen_ones() {
        let cat = catalog();
        let mut got = String::new();
        for s in &cat.systems {
            for e in s.pad_wires.keys() {
                for p in &s.pads {
                    for f in &p.profiles {
                        let k = s.pad_keys(&emulator(e), &p.id, &f.id).unwrap();
                        let turbo = if k.turbo { "turbo" } else { "no turbo" };
                        got += &format!("[{} {} {} {e}] {turbo}\n{}\n", s.id, p.id, f.id, k.sets().join("\n"));
                    }
                }
            }
        }
        let text = std::fs::read_to_string(crate::testdir::repo().join("tests/fixtures/pad-keys.txt")).unwrap();
        let want: String = text.lines().filter(|l| !l.starts_with('#')).map(|l| format!("{l}\n")).collect();
        assert_eq!(got, want);
    }

    #[test]
    fn the_emulator_of_each_console() {
        let cat = catalog();
        let saturn = cat.system("saturn").unwrap();
        for arch in ["armv7", "aarch64"] {
            let e = &saturn.emulators(arch)[0];
            assert_eq!(saturn.pads_in(e).len(), 2, "{arch}");
            let k = saturn.pad_keys(e, "3d", "race").unwrap();
            assert_eq!(k.env()[0], ("LUME_PAD_MAP".into(), "y:y,x:x,b:b,a:a,l:l2,r:r2,l2:l,r2:r".into()), "{arch}");
            assert_eq!(k.env()[1], ("LUME_PAD_TYPE".into(), "5".into()), "{arch}");
        }
        // the cartridges with a chip open in another core
        let md = cat.system("megadrive").unwrap();
        assert_eq!(md.pad_keys(&emulator("genesis_plus_gx_lume"), "6btn", "fight").unwrap().types, [513, 513]);
        let pico = md.pad_keys(&emulator("picodrive_lume"), "6btn", "fight").unwrap();
        assert_eq!(pico.options, "picodrive_input1=6 button pad;picodrive_input2=6 button pad");
    }

    #[test]
    fn what_the_catalog_does_not_have_has_no_keys() {
        let cat = catalog();
        let md = cat.system("megadrive").unwrap();
        let gp = emulator("genesis_plus_gx_lume");
        assert_eq!(md.pad_keys(&gp, "6btn", "race"), None);
        assert_eq!(md.pad_keys(&gp, "light_gun", "place"), None);
        // a core the card added
        assert_eq!(md.pad_keys(&emulator("other"), "6btn", "fight"), None);
        assert!(md.pads_in(&emulator("other")).is_empty());
        let snes = cat.system("snes").unwrap();
        assert!(snes.pads.is_empty() && snes.pad_keys(&snes.emulators("armv7")[0], "auto", "place").is_none());
    }

    #[test]
    fn the_turbo_of_the_two_button_pad_follows_the_card() {
        let mut cat = catalog();
        let e = emulator("mednafen_pce_fast");
        let keys = |cat: &Catalog, pad: &str| cat.system("pcengine").unwrap().pad_keys(&e, pad, "place").unwrap();
        assert!(keys(&cat, "2btn").turbo && !keys(&cat, "6btn").turbo);
        cat.apply_card_text("[[system]]\nid = \"pcengine\"\nturbo_xy = false\n", &BTreeMap::new()).unwrap();
        let k = keys(&cat, "2btn");
        assert!(!k.turbo && k.map.starts_with("y:-,x:-,b:b,a:a,"), "{}", k.map);
    }

    #[test]
    fn names_in_the_language_of_the_screen() {
        let cat = catalog();
        let pad = cat.system("megadrive").unwrap().pad("6btn").unwrap().clone();
        assert_eq!(["en", "pt", "es", "fr"].map(|l| pad.name.get(l)), ["6 buttons", "6 botões", "6 botones", "6 buttons"]);
    }
}
