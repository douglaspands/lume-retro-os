//! "Buttons" in the Lume menu (controller-profiles 3.2, D7): the button profile of the open game.
//!
//! The pad in use is the one the game was opened with, found by the keys of the launch file. In a
//! match it is the one both consoles agreed on (D6), which may not be the one on the card. The pad
//! never changes here.
//!
//! RetroArch is stopped under the menu and answers nothing, so the profile the player chose goes to
//! it when the menu closes, and to the card only after its `LUME_PAD_MAP OK`. A native runner reads
//! its map when it opens: the choice is kept for the next opening.

use std::collections::BTreeMap;

use lume_core::catalog::{Catalog, Emulator, System, LIBRETRO_RUNNER};
use lume_core::gametext::{text, Text};
use lume_core::options::Options;
use lume_core::pads::{PadKeys, Profile};

use crate::launch::Launch;
use crate::menu::{Pads, Shown};
use crate::slots::{Kind, Notice, FAIL_MS};
use crate::{actions, log, Overlay, Run};

/// The open game, where its choice is kept.
pub(crate) struct Buttons {
    system: System,
    arch: String,
    options: Options,
    path: String,
    pad: String,
    /// each profile of the pad: its id and its map
    profiles: Vec<(String, String)>,
}

/// Where a choice went.
#[derive(Debug, PartialEq, Eq)]
enum Kept {
    Saved,
    /// the game has another pad of its own (a match on the host's): a profile of this one would
    /// change it
    OtherPad,
}

/// The keys of the pad in a launch: the `--lume-set` of RetroArch, or the environment of a native
/// runner.
fn told(l: &Launch) -> BTreeMap<String, String> {
    if l.runner == LIBRETRO_RUNNER {
        let sets = l.argv.windows(2).filter(|w| w[0] == "--lume-set").filter_map(|w| w[1].split_once('='));
        return sets.filter(|(k, _)| k.starts_with("lume_pad_") || *k == "lume_core_options").map(|(k, v)| (k.into(), v.into())).collect();
    }
    l.env.iter().filter(|(k, _)| k.starts_with("LUME_PAD_")).cloned().collect()
}

/// The same keys as the emulator `l` would get for `k`.
fn keys_of(l: &Launch, k: &PadKeys) -> BTreeMap<String, String> {
    if l.runner == LIBRETRO_RUNNER {
        k.sets().iter().filter_map(|s| s.split_once('=')).map(|(k, v)| (k.into(), v.into())).collect()
    } else {
        k.env().into_iter().collect()
    }
}

/// What the drawing says at each place, in the order of [`Shown::labels`]; empty = nothing.
fn labels(p: &Profile, lang: &str, turbo: bool) -> [String; 10] {
    let get = |k: &str| match p.map.get(k).map(String::as_str) {
        Some("stick" | "lstick" | "rstick") => text(lang, Text::PadsStick, ""),
        v => v.unwrap_or_default().to_string(),
    };
    ["y", "x", "b", "a", "l1", "r1", "l2", "r2", "ls", "rs"].map(|k| {
        let of = match k {
            "y" => "b",
            "x" => "a",
            _ => "",
        };
        if turbo && !get(of).is_empty() { format!("{} {}", get(of), text(lang, Text::PadsTurbo, "")) } else { get(k) }
    })
}

impl Buttons {
    /// None: no line, since the pad in use has one profile, or none is known. `agreed`: the pad of
    /// the match (`LinkSession`).
    pub(crate) fn of(image: Option<&Catalog>, l: &Launch, agreed: Option<&str>, lang: &str) -> Option<(Buttons, Pads)> {
        // `image`, when the caller has it, saves the second reading for most systems: the card adds no pad
        let none = |c: &Catalog| c.system(&l.system).is_none_or(|s| s.pads.is_empty());
        if l.menu || l.path.is_empty() || image.is_some_and(none) {
            return None;
        }
        // with the files of the card, as the launcher reads it: they may take the turbo away
        let catalog = lume_core::catalog::load_all("lume-run", false).ok()?.catalog;
        let arch = lume_core::paths::arch();
        let options = Options::of_card(lume_core::paths::card(), l.root().lume());
        Buttons::with(&catalog, l, agreed, lang, arch, options)
    }

    fn with(catalog: &Catalog, l: &Launch, agreed: Option<&str>, lang: &str, arch: String, options: Options) -> Option<(Buttons, Pads)> {
        let emulator = Emulator { runner: l.runner.clone(), core: (!l.core.is_empty()).then(|| l.core.clone()) };
        let system = catalog.system(&l.system)?;
        let pads = system.pads_in(&emulator);
        let told = told(l);
        let (pad, now) = if let Some(id) = agreed {
            // the factory pad of a match says nothing of its profile in the launch
            let m = options.match_pad(system, &emulator, &l.path, Some(id))?;
            let pad = pads.iter().find(|p| p.id == m.pad)?;
            (pad, pad.profiles.iter().position(|f| f.id == m.profile)?)
        } else if told.is_empty() {
            (pads.first()?, 0)
        } else {
            let found = pads.iter().find_map(|p| {
                let same = |f: &Profile| system.pad_keys(&emulator, &p.id, &f.id).is_some_and(|k| keys_of(l, &k) == told);
                p.profiles.iter().position(same).map(|i| (p, i))
            });
            if found.is_none() && !pads.is_empty() {
                log("buttons: the profile the game opened with is not in the catalog: no line in the menu");
            }
            found?
        };
        if pad.profiles.len() < 2 {
            return None;
        }
        let turbo = pad.turbo && system.turbo_xy;
        let maps: Option<Vec<(String, String)>> = pad.profiles.iter().map(|f| Some((f.id.clone(), system.pad_keys(&emulator, &pad.id, &f.id)?.map))).collect();
        let shown = pad.profiles.iter().map(|f| Shown { name: f.name.get(lang).into(), labels: labels(f, lang, turbo) }).collect();
        // the core of a cartridge with a chip is the default of that game, as in the launcher
        let own = match &emulator.core {
            Some(core) if !system.emulators(&arch).contains(&emulator) => system.with_core(&arch, core),
            _ => system.clone(),
        };
        let b = Buttons { system: own, arch, options, path: l.path.clone(), pad: pad.id.clone(), profiles: maps? };
        Some((b, Pads::new(shown, now, l.runner == LIBRETRO_RUNNER)))
    }

    /// The profile as the game's own choice; the same as the console's leaves the game without one.
    fn keep(&self, profile: usize) -> std::io::Result<Kept> {
        let now = self.options.resolve(&self.system, &self.arch, &self.path).pad;
        if now.is_some_and(|c| c.pad != self.pad) {
            return Ok(Kept::OtherPad);
        }
        let mut layer = self.options.game(&self.system.id, &self.path);
        (layer.pad, layer.profile) = (Some(self.pad.clone()), Some(self.profiles[profile].0.clone()));
        self.options.set_game(&self.system, &self.arch, &self.path, layer).map(|()| Kept::Saved)
    }
}

/// The profile for the next opening, on the card; the notice says it, or that it was not kept.
fn next_time(lang: &str, name: &str, kept: &std::io::Result<Kept>) -> Notice {
    let t = |x| text(lang, x, "");
    match kept {
        Ok(Kept::Saved) => Notice { kind: Kind::Ok, ms: FAIL_MS, title: name.into(), sub: t(Text::PadsNext), pic: None },
        _ => Notice { kind: Kind::Fail, ms: FAIL_MS, title: t(Text::CouldNotSave), sub: t(Text::CardError), pic: None },
    }
}

impl Run {
    /// The menu closed and the game goes on: the profile chosen in it, when it is another one.
    pub(crate) fn pads_commit(&self, ov: &mut Overlay, pid: libc::pid_t) {
        let (Some(b), Some((from, to, live))) = (ov.buttons.as_ref(), ov.menu.pads_change()) else { return };
        let (id, name) = (b.profiles[to].0.clone(), ov.menu.pads_name(to));
        if live {
            let answer = actions::ra_pad_map(self.ra_port, &b.profiles[to].1, actions::STATUS_WAIT);
            if answer != actions::MapAnswer::Ok {
                log(&format!("buttons: the profile {id} was not taken ({answer:?}): nothing saved"));
                if answer == actions::MapAnswer::Silent {
                    // one that comes late would leave the game with a profile the menu does not show
                    actions::ra_send(self.ra_port, &format!("LUME_PAD_MAP {}", b.profiles[from].1));
                }
                ov.menu.pads_settle(false);
                let t = |x| text(&ov.lang, x, "");
                let n = Notice { kind: Kind::Fail, ms: FAIL_MS, title: t(Text::PadsFailedT), sub: t(Text::PadsFailedX), pic: None };
                return self.notice(ov, pid, &n);
            }
        }
        let kept = b.keep(to);
        let notice = match &kept {
            Ok(Kept::Saved) if live => None,
            Ok(Kept::OtherPad) if live => Some(Notice { kind: Kind::Ok, ms: FAIL_MS, title: name.clone(), sub: text(&ov.lang, Text::PadsMatch, ""), pic: None }),
            _ => Some(next_time(&ov.lang, &name, &kept)),
        };
        log(&match &kept {
            Ok(Kept::Saved) => format!("buttons: profile {id} saved for the game{}", if live { ", in use now" } else { ", for the next opening" }),
            Ok(Kept::OtherPad) => format!("buttons: profile {id} not saved: the game has another pad of its own"),
            Err(e) => format!("buttons: profile {id} not saved: {e}"),
        });
        // RetroArch has it, saved or not
        ov.menu.pads_settle(live || matches!(kept, Ok(Kept::Saved)));
        if let Some(n) = notice {
            self.notice(ov, pid, &n);
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use lume_core::options::Layer;
    use lume_core::testdir::TestDir;

    fn catalog() -> Catalog {
        Catalog::load(&lume_core::testdir::repo_catalog()).unwrap()
    }

    /// A launch file as the launcher writes it for a pad and a profile (None: nothing chosen).
    fn launch(cat: &Catalog, system: &str, e: &Emulator, choice: Option<(&str, &str)>) -> Launch {
        let core = e.core.clone().unwrap_or_default();
        let keys = choice.map(|(p, f)| cat.system(system).unwrap().pad_keys(e, p, f).unwrap());
        let extra: String = match (&keys, e.runner.as_str()) {
            (None, _) => String::new(),
            (Some(k), LIBRETRO_RUNNER) => k.sets().iter().map(|s| format!("arg=--lume-set\narg={s}\n")).collect(),
            (Some(k), _) => k.env().iter().map(|(n, v)| format!("env={n}={v}\n")).collect(),
        };
        crate::launch::parse(&format!("system={system}\nrunner={}\ncore={core}\npath=a.bin\narg=/bin/x\narg=--lume-set\narg=aspect_ratio_index=22\n{extra}arg=/r/a.bin\n", e.runner)).unwrap()
    }

    fn open(d: &TestDir, cat: &Catalog, arch: &str, l: &Launch) -> Option<(Buttons, Pads)> {
        Buttons::with(cat, l, None, "en", arch.into(), Options::new(d.path()))
    }

    /// Every pad and profile of the catalog is found again from the keys of its launch.
    #[test]
    fn the_profile_in_use_is_found_from_the_launch() {
        let (cat, d) = (catalog(), TestDir::create("run-pads-found"));
        let mut lines = 0;
        for s in &cat.systems {
            for name in s.pad_wires.keys() {
                let e = if name == "saturn" { Emulator { runner: name.clone(), core: None } } else { Emulator::libretro(name) };
                for p in &s.pads {
                    for (i, f) in p.profiles.iter().enumerate() {
                        let got = open(&d, &cat, "aarch64", &launch(&cat, &s.id, &e, Some((&p.id, &f.id))));
                        if p.profiles.len() < 2 {
                            assert!(got.is_none(), "{} {} {name}: one profile, no line", s.id, p.id);
                            continue;
                        }
                        let (b, m) = got.unwrap_or_else(|| panic!("{} {} {} {name}", s.id, p.id, f.id));
                        assert_eq!((b.pad.as_str(), m.now(), b.profiles[i].0.as_str()), (p.id.as_str(), i, f.id.as_str()), "{} {name}", s.id);
                        lines += 1;
                    }
                }
            }
        }
        assert!(lines > 20, "{lines}");
    }

    #[test]
    fn a_game_without_a_choice_has_the_factory_pad() {
        let (cat, d) = (catalog(), TestDir::create("run-pads-factory"));
        // one profile in the factory pad; no pads at all; a profile that is not in the catalog
        let md = launch(&cat, "megadrive", &Emulator::libretro("genesis_plus_gx_lume"), None);
        assert!(open(&d, &cat, "aarch64", &md).is_none());
        let snes = &cat.system("snes").unwrap().emulators("aarch64")[0];
        assert!(open(&d, &cat, "aarch64", &launch(&cat, "snes", snes, None)).is_none());
        let mut other = launch(&cat, "megadrive", &Emulator::libretro("genesis_plus_gx_lume"), Some(("6btn", "fight")));
        for a in other.argv.iter_mut().filter(|a| a.starts_with("lume_pad_map=")) {
            *a = "lume_pad_map=y:b".into();
        }
        assert!(open(&d, &cat, "aarch64", &other).is_none());
        let n64 = &cat.system("n64").unwrap().emulators("aarch64")[0];
        let (_, m) = open(&d, &cat, "aarch64", &launch(&cat, "n64", n64, None)).unwrap();
        assert_eq!(m.now(), 0);
    }

    #[test]
    fn the_choice_is_the_games_and_the_systems_one_leaves_no_exception() {
        let (cat, d) = (catalog(), TestDir::create("run-pads-keep"));
        let md = cat.system("megadrive").unwrap();
        let o = Options::new(d.path());
        let set = |pad: &str, profile: &str| Layer { pad: Some(pad.into()), profile: Some(profile.into()), ..Default::default() };
        o.set_system("megadrive", &set("6btn", "fight")).unwrap();
        o.set_game(md, "aarch64", "a.bin", Layer { aspect: Some("4:3".into()), ..Default::default() }).unwrap();
        let (b, m) = open(&d, &cat, "aarch64", &launch(&cat, "megadrive", &Emulator::libretro("genesis_plus_gx_lume"), Some(("6btn", "fight")))).unwrap();
        let at = |id: &str| b.profiles.iter().position(|p| p.0 == id).unwrap();
        assert_eq!(m.now(), at("fight"));
        assert_eq!(b.keep(at("place")).unwrap(), Kept::Saved);
        let c = o.resolve(md, "aarch64", "a.bin").pad.unwrap();
        assert_eq!((c.pad.as_str(), c.profile.as_str()), ("6btn", "place"));
        // back to the system's: no exception of the pad, the other choices of the game stay
        assert_eq!(b.keep(at("fight")).unwrap(), Kept::Saved);
        assert_eq!(o.game("megadrive", "a.bin"), Layer { aspect: Some("4:3".into()), ..Default::default() });
        // a match on the host's pad: the game keeps its own
        o.set_game(md, "aarch64", "a.bin", set("3btn", "action")).unwrap();
        assert_eq!(b.keep(at("place")).unwrap(), Kept::OtherPad);
        assert_eq!(o.game("megadrive", "a.bin"), set("3btn", "action"));
    }

    /// The pad of a match is the agreed one, whatever the card and the launch say.
    #[test]
    fn a_match_shows_the_profiles_of_the_agreed_pad() {
        let (cat, d) = (catalog(), TestDir::create("run-pads-agreed"));
        let md = cat.system("megadrive").unwrap();
        let o = Options::new(d.path());
        let set = |pad: &str, profile: &str| Layer { pad: Some(pad.into()), profile: Some(profile.into()), ..Default::default() };
        let l = launch(&cat, "megadrive", &Emulator::libretro("genesis_plus_gx_lume"), None);
        let agreed = |pad: &str| {
            let (b, m) = Buttons::with(&cat, &l, Some(pad), "en", "aarch64".into(), Options::new(d.path())).unwrap();
            (b.profiles[m.now()].0.clone(), b)
        };
        // nothing chosen: the first profile of the host's pad, and a choice here is not saved
        let (now, b) = agreed("6btn");
        assert_eq!((b.pad.as_str(), now.as_str()), ("6btn", "fight"));
        assert_eq!(b.keep(1).unwrap(), Kept::OtherPad);
        assert_eq!(o.game("megadrive", "a.bin"), Layer::default());
        // the profile this console has for that pad, with another pad in the game
        o.set_system("megadrive", &set("6btn", "place")).unwrap();
        o.set_game(md, "aarch64", "a.bin", set("3btn", "action")).unwrap();
        let (now, b) = agreed("6btn");
        assert_eq!((now.as_str(), b.keep(0).unwrap()), ("place", Kept::OtherPad));
        // the pad of the game: its profile, and the choice is the game's
        let (now, b) = agreed("3btn");
        assert_eq!((b.pad.as_str(), now.as_str()), ("3btn", "action"));
        let place = b.profiles.iter().position(|p| p.0 == "place").unwrap();
        assert_eq!(b.keep(place).unwrap(), Kept::Saved);
        assert_eq!(o.game("megadrive", "a.bin"), set("3btn", "place"));
    }

    #[test]
    fn the_saturn_of_the_r36s_is_not_live_and_the_ga36s_is() {
        let (cat, d) = (catalog(), TestDir::create("run-pads-saturn"));
        for (arch, live) in [("aarch64", false), ("armv7", true)] {
            let e = cat.system("saturn").unwrap().emulators(arch)[0].clone();
            let (b, m) = open(&d, &cat, arch, &launch(&cat, "saturn", &e, Some(("3d", "fight")))).unwrap();
            assert_eq!((b.pad.as_str(), m.live()), ("3d", live), "{arch}");
            // nothing chosen: the factory pad
            assert_eq!(open(&d, &cat, arch, &launch(&cat, "saturn", &e, None)).unwrap().1.now(), 0);
        }
    }
}
