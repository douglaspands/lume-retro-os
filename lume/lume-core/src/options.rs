//! Emulator, aspect, shader, smoothing, pad, kind of screen and screen lines in 3 layers (lume-launcher
//! D6, picture-smoothing D1, controller-profiles D2, game-integrity-effects D22 and D23):
//! the game's choice, then the console default, then the catalog default (first emulator, core
//! aspect, no shader, the smoothing of the system, its first pad and profile, its first kind of screen,
//! no lines).
//!
//! ```text
//! ROMS/system/lume/systems/<id>.toml   console default
//! ROMS/system/lume/games/<id>.toml     per-game exceptions, keyed by the gamelist <path>
//! ```
//!
//! A game keeps only what differs. "Default" removes the field from the game; an empty game
//! entry is removed, and an empty games file is deleted. Every write is atomic.
//!
//! A field or a smoothing value this version does not know (written by a newer one) is ignored;
//! the rest of the file counts.
//!
//! The pad and its button profile are one choice: a layer with a pad starts in the first profile of
//! that pad, whatever profile the layer below has, and a game keeps both or none.

use std::collections::BTreeMap;
use std::io;
use std::path::{Path, PathBuf};

use serde::{Deserialize, Deserializer, Serialize};

use crate::atomic;
use crate::catalog::{Emulator, Lines, Smooth, System};
use crate::pads::PadKeys;

#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct Layer {
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub emulator: Option<Emulator>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub aspect: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub shader: Option<String>,
    #[serde(default, deserialize_with = "known_smooth", skip_serializing_if = "Option::is_none")]
    pub smooth: Option<Smooth>,
    /// Id of a pad of the system; [`Layer::set_pad`] changes it
    #[serde(default, deserialize_with = "text", skip_serializing_if = "Option::is_none")]
    pub pad: Option<String>,
    /// Id of a button profile of the pad
    #[serde(default, deserialize_with = "text", skip_serializing_if = "Option::is_none")]
    pub profile: Option<String>,
    /// Id of a kind of screen of the catalog
    #[serde(default, deserialize_with = "text", skip_serializing_if = "Option::is_none")]
    pub screen: Option<String>,
    #[serde(default, deserialize_with = "known_lines", skip_serializing_if = "Option::is_none")]
    pub lines: Option<Lines>,
}

/// An unknown value reads as no choice, instead of refusing the file.
fn known_smooth<'de, D: Deserializer<'de>>(d: D) -> Result<Option<Smooth>, D::Error> {
    Ok(toml::Value::deserialize(d)?.as_str().and_then(Smooth::parse))
}

/// A value that is not a text reads as no choice.
fn text<'de, D: Deserializer<'de>>(d: D) -> Result<Option<String>, D::Error> {
    Ok(toml::Value::deserialize(d)?.as_str().map(String::from))
}

/// As [`known_smooth`].
fn known_lines<'de, D: Deserializer<'de>>(d: D) -> Result<Option<Lines>, D::Error> {
    Ok(toml::Value::deserialize(d)?.as_str().and_then(Lines::parse))
}

impl Layer {
    pub fn is_empty(&self) -> bool {
        self.emulator.is_none() && self.aspect.is_none() && self.shader.is_none() && self.smooth.is_none() && self.pad.is_none() && self.profile.is_none() && self.screen.is_none() && self.lines.is_none()
    }

    /// Another pad, in its first profile; `None`, or a pad the system does not have, is no choice.
    pub fn set_pad(&mut self, system: &System, pad: Option<&str>) {
        let pad = pad.and_then(|id| system.pad(id));
        self.profile = pad.and_then(|p| p.profiles.first()).map(|f| f.id.clone());
        self.pad = pad.map(|p| p.id.clone());
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Field {
    Emulator,
    Aspect,
    Shader,
    Smooth,
    /// the pad together with its profile
    Pad,
    Screen,
    Lines,
}

/// Where an effective value came from.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Source {
    Game,
    Console,
    Catalog,
}

/// The pad and the button profile of a game: ids that are in the catalog.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct PadChoice {
    pub pad: String,
    pub profile: String,
    /// `Catalog` = nobody chose: the emulator is told nothing, but for `pads_always`
    pub from: Source,
}

/// The kind of screen of a game: an id that is in the catalog.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ScreenChoice {
    pub id: String,
    /// `Catalog` = nobody chose: the emulator is told nothing
    pub from: Source,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Effective {
    pub emulator: Emulator,
    pub emulator_from: Source,
    /// `None` is the aspect of the core
    pub aspect: Option<String>,
    /// `None` is no shader
    pub shader: Option<String>,
    pub smooth: Smooth,
    /// `None` = the system has no pads to choose from in this emulator
    pub pad: Option<PadChoice>,
    /// `None` = the system has no kinds of screen to choose from in this emulator
    pub screen: Option<ScreenChoice>,
    pub lines: Lines,
    /// The game has at least one exception (badge on the grid)
    pub has_game_options: bool,
}

impl Effective {
    /// What the emulator is told about the pad; `None` when nobody chose one, and the game opens
    /// exactly as it did before there were pads. A system with `pads_always` is told the factory ones.
    pub fn pad_keys(&self, system: &System) -> Option<PadKeys> {
        let choice = self.pad.as_ref().filter(|c| c.from != Source::Catalog || system.pads_always)?;
        system.pad_keys(&self.emulator, &choice.pad, &choice.profile)
    }

    /// The core option of the kind of screen, `name=value` for `lume_core_options`; `None` when nobody
    /// chose one. A system has pads or kinds of screen, never both (lume_tool.catalog), so this is
    /// the whole value of the key.
    pub fn screen_option<'a>(&self, system: &'a System) -> Option<&'a str> {
        let choice = self.screen.as_ref().filter(|c| c.from != Source::Catalog)?;
        system.screen_option(&self.emulator, &choice.id)
    }

    /// X and Y are the turbo of A and B: as the system says, and only with a pad of two buttons
    /// when one was chosen.
    pub fn turbo_xy(&self, system: &System) -> bool {
        self.pad_keys(system).map_or(system.turbo_xy, |k| k.turbo)
    }
}

/// The pad of a game in a match with another console, and the profile of this one.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct MatchPad {
    /// ids of the catalog
    pub pad: String,
    pub profile: String,
    /// the `KEY=VALUE` of `--lume-set`, in place of the ones of a game alone
    pub sets: Vec<String>,
}

pub struct Options {
    root: PathBuf,
    /// the card with the games' own options
    games_root: PathBuf,
}

fn read_toml<T: for<'de> Deserialize<'de> + Default>(path: &Path) -> T {
    match std::fs::read_to_string(path) {
        Ok(text) => toml::from_str(&text).unwrap_or_else(|e| {
            crate::log::line("lume", &format!("options file {} ignored: {}", path.display(), e.message()));
            T::default()
        }),
        Err(_) => T::default(),
    }
}

/// The choices of a game for its copy: the same, or none when the game has none. `from` and `to` are the
/// `system/lume` of their cards. The text of the entry is kept, also what this version does not know.
pub fn copy_game(from: &Path, to: &Path, id: &str, from_path: &str, to_path: &str) -> io::Result<()> {
    let file = |root: &Path| root.join("games").join(format!("{id}.toml"));
    let layer = read_toml::<toml::Table>(&file(from)).remove(from_path);
    // a file that does not read is not replaced by one with this game alone
    let old = match std::fs::read_to_string(file(to)) {
        Ok(t) => Some(t),
        Err(e) if e.kind() == io::ErrorKind::NotFound => None,
        Err(e) => return Err(e),
    };
    let mut games: toml::Table = match &old {
        Some(t) => toml::from_str(t).map_err(|e| io::Error::new(io::ErrorKind::InvalidData, e.message().to_string()))?,
        None => toml::Table::new(),
    };
    let before = games.get(to_path).cloned();
    if before == layer {
        return Ok(());
    }
    match layer {
        Some(l) => games.insert(to_path.into(), l),
        None => games.remove(to_path),
    };
    if games.is_empty() {
        return atomic::remove(&file(to));
    }
    atomic::write(&file(to), toml::to_string(&games).expect("games serialize").as_bytes())
}

impl Options {
    /// `root` is `ROMS/system/lume`.
    pub fn new(root: impl Into<PathBuf>) -> Options {
        let root = root.into();
        Options { games_root: root.clone(), root }
    }

    /// The options of the games of another card, whose `system/lume` is `games_root`: a game's own
    /// are on its card, the console's stay the ones of `root` (second-card D19).
    pub fn of_card(root: impl Into<PathBuf>, games_root: impl Into<PathBuf>) -> Options {
        Options { root: root.into(), games_root: games_root.into() }
    }

    fn system_file(&self, id: &str) -> PathBuf {
        self.root.join("systems").join(format!("{id}.toml"))
    }

    fn games_file(&self, id: &str) -> PathBuf {
        self.games_root.join("games").join(format!("{id}.toml"))
    }

    pub fn system(&self, id: &str) -> Layer {
        read_toml(&self.system_file(id))
    }

    pub fn games(&self, id: &str) -> BTreeMap<String, Layer> {
        let mut games: BTreeMap<String, Layer> = read_toml(&self.games_file(id));
        // an entry with only what this version does not know is no exception
        games.retain(|_, layer| !layer.is_empty());
        games
    }

    pub fn game(&self, id: &str, path: &str) -> Layer {
        self.games(id).remove(path).unwrap_or_default()
    }

    pub fn set_system(&self, id: &str, layer: &Layer) -> io::Result<()> {
        let file = self.system_file(id);
        if layer.is_empty() {
            return atomic::remove(&file);
        }
        atomic::write(&file, toml::to_string(layer).expect("layer serializes").as_bytes())
    }

    fn write_games(&self, id: &str, games: &BTreeMap<String, Layer>) -> io::Result<()> {
        let file = self.games_file(id);
        if games.is_empty() {
            return atomic::remove(&file);
        }
        atomic::write(&file, toml::to_string(games).expect("games serialize").as_bytes())
    }

    /// Stores the game's layer, keeping only what differs from the console and catalog
    /// defaults (`system`, `arch`).
    pub fn set_game(&self, system: &System, arch: &str, path: &str, layer: Layer) -> io::Result<()> {
        let console = self.system(&system.id);
        let fallback = Self::resolve_layers(system, arch, &console, &Layer::default());
        let mut keep = layer;
        if keep.emulator.as_ref() == Some(&fallback.emulator) {
            keep.emulator = None;
        }
        if keep.aspect == fallback.aspect {
            keep.aspect = None;
        }
        if keep.shader == fallback.shader {
            keep.shader = None;
        }
        if keep.smooth == Some(fallback.smooth) {
            keep.smooth = None;
        }
        if keep.lines == Some(fallback.lines) {
            keep.lines = None;
        }
        if keep.screen.is_some() && keep.screen == fallback.screen.map(|c| c.id) {
            keep.screen = None;
        }
        if keep.pad.is_some() || keep.profile.is_some() {
            // both or none: a profile alone would change with the pad of the console
            let own = Self::resolve_layers(system, arch, &console, &keep).pad.filter(|c| c.from == Source::Game);
            let same = |a: &PadChoice, b: &PadChoice| (&a.pad, &a.profile) == (&b.pad, &b.profile);
            match (own, &fallback.pad) {
                (Some(own), Some(below)) if same(&own, below) => (keep.pad, keep.profile) = (None, None),
                (Some(own), _) => (keep.pad, keep.profile) = (Some(own.pad), Some(own.profile)),
                // not known here (a newer version, or an emulator without pads): as it came
                (None, _) => {}
            }
        }
        let mut games = self.games(&system.id);
        if keep.is_empty() {
            games.remove(path);
        } else {
            games.insert(path.to_string(), keep);
        }
        self.write_games(&system.id, &games)
    }

    /// "Default" on one field of a game: the exception goes away.
    pub fn clear_game_field(&self, id: &str, path: &str, field: Field) -> io::Result<()> {
        let mut games = self.games(id);
        if let Some(layer) = games.get_mut(path) {
            match field {
                Field::Emulator => layer.emulator = None,
                Field::Aspect => layer.aspect = None,
                Field::Shader => layer.shader = None,
                Field::Smooth => layer.smooth = None,
                Field::Pad => (layer.pad, layer.profile) = (None, None),
                Field::Screen => layer.screen = None,
                Field::Lines => layer.lines = None,
            }
            if layer.is_empty() {
                games.remove(path);
            }
        }
        self.write_games(id, &games)
    }

    /// "Clear game options" of a console.
    pub fn clear_games(&self, id: &str) -> io::Result<()> {
        atomic::remove(&self.games_file(id))
    }

    pub fn resolve(&self, system: &System, arch: &str, path: &str) -> Effective {
        Self::resolve_layers(system, arch, &self.system(&system.id), &self.game(&system.id, path))
    }

    /// Game, then console, then catalog. A stored emulator that the system no longer offers
    /// (runner removed from the card) is skipped.
    pub fn resolve_layers(system: &System, arch: &str, console: &Layer, game: &Layer) -> Effective {
        let available = system.emulators(arch);
        let valid = |e: &Option<Emulator>| e.as_ref().filter(|e| available.contains(e)).cloned();
        let (emulator, emulator_from) = match (valid(&game.emulator), valid(&console.emulator)) {
            (Some(e), _) => (e, Source::Game),
            (None, Some(e)) => (e, Source::Console),
            (None, None) => (
                available.first().cloned().unwrap_or_else(|| Emulator { runner: String::new(), core: None }),
                Source::Catalog,
            ),
        };
        let pad = Self::resolve_pad(system, &emulator, console, game);
        let screen = Self::resolve_screen(system, &emulator, console, game);
        Effective {
            emulator,
            emulator_from,
            aspect: game.aspect.clone().or_else(|| console.aspect.clone()),
            shader: game.shader.clone().or_else(|| console.shader.clone()),
            smooth: game.smooth.or(console.smooth).unwrap_or(system.smooth),
            pad,
            screen,
            lines: game.lines.or(console.lines).unwrap_or_default(),
            has_game_options: !game.is_empty(),
        }
    }

    fn resolve_screen(system: &System, emulator: &Emulator, console: &Layer, game: &Layer) -> Option<ScreenChoice> {
        let known = system.screen_types_in(emulator);
        // an id this version does not know: the layer says nothing
        let of = |l: &Layer, from| l.screen.clone().filter(|id| known.iter().any(|t| t.id == *id)).map(|id| ScreenChoice { id, from });
        let factory = || known.first().map(|t| ScreenChoice { id: t.id.clone(), from: Source::Catalog });
        of(game, Source::Game).or_else(|| of(console, Source::Console)).or_else(factory)
    }

    /// The pad this console chose for the game in `emulator`; `None` = no choice there.
    pub fn pad_choice(&self, system: &System, emulator: &Emulator, path: &str) -> Option<PadChoice> {
        Self::resolve_pad(system, emulator, &self.system(&system.id), &self.game(&system.id, path))
    }

    /// The pad of a match (controller-profiles D6): `pad`, the host's, or the factory one without it
    /// or with an id the catalog does not have for `emulator`. The profile stays this console's: the
    /// one in force when its pad is the same, else the one the console has for that pad, else the
    /// first of that pad; never one of another pad. The choices of the card are only read. `None` =
    /// the system has one pad, or none, to choose from: nothing to agree on.
    pub fn match_pad(&self, system: &System, emulator: &Emulator, path: &str, pad: Option<&str>) -> Option<MatchPad> {
        let pads = system.pads_in(emulator);
        if pads.len() < 2 {
            return None;
        }
        let factory = &pads[0];
        let same = |p: &&crate::pads::Pad| Some(p.id.as_str()) == pad;
        let usable = |p: &&crate::pads::Pad| p.profiles.first().is_some_and(|f| system.pad_keys(emulator, &p.id, &f.id).is_some());
        let pad = pads.iter().find(same).filter(usable).unwrap_or(factory);
        let (console, game) = (self.system(&system.id), self.game(&system.id, path));
        let own = [&game, &Layer::default()]
            .into_iter()
            .filter_map(|game| Self::resolve_pad(system, emulator, &console, game))
            .find(|c| c.pad == pad.id);
        let chosen = own.as_ref().is_some_and(|c| c.from != Source::Catalog);
        let profile = own.map_or_else(|| pad.profiles[0].id.clone(), |c| c.profile);
        let keys = system.pad_keys(emulator, &pad.id, &profile)?;
        // the factory pad that nobody chose: the buttons of a game alone, which has no map
        let plain = pad.id == factory.id && !chosen && !system.pads_always;
        let mut sets = if plain { Vec::new() } else { keys.sets() };
        if plain && !keys.options.is_empty() {
            // the card may have another value of the option
            sets.push(format!("lume_core_options={}", keys.options));
        }
        let turbo = if plain { system.turbo_xy } else { keys.turbo };
        if turbo {
            sets.push("lume_turbo_xy=true".into());
        }
        Some(MatchPad { pad: pad.id.clone(), profile, sets })
    }

    fn resolve_pad(system: &System, emulator: &Emulator, console: &Layer, game: &Layer) -> Option<PadChoice> {
        let mut pad = system.pads_in(emulator).first()?;
        let mut profile = pad.profiles.first()?;
        let mut from = Source::Catalog;
        for (layer, source) in [(console, Source::Console), (game, Source::Game)] {
            let named = |p: &'_ crate::pads::Pad| layer.profile.as_deref().and_then(|id| p.profiles.iter().position(|f| f.id == id));
            match &layer.pad {
                Some(id) => {
                    // a pad this version does not know: the layer says nothing
                    let Some(p) = system.pad(id) else { continue };
                    pad = p;
                    profile = p.profiles.get(named(p).unwrap_or(0))?;
                }
                None => {
                    let Some(i) = named(pad) else { continue };
                    profile = &pad.profiles[i];
                }
            }
            from = source;
        }
        Some(PadChoice { pad: pad.id.clone(), profile: profile.id.clone(), from })
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::catalog::Catalog;

    fn snes() -> System {
        let path = crate::testdir::repo_catalog();
        let mut cat = Catalog::load(&path).unwrap();
        let mut s = cat.systems.remove(cat.systems.iter().position(|s| s.id == "snes").unwrap());
        s.alt_cores = vec!["snes9x".into(), "bsnes".into()];
        // a default that is not "off", so that a test sees whether it came from the catalog
        s.smooth = Smooth::Soft;
        s
    }

    /// The options and the guard of their folder (keep it until the end of the test)
    fn tmp(name: &str) -> (Options, crate::testdir::TestDir) {
        let d = crate::testdir::TestDir::new(&format!("lume-options-{name}"));
        (Options::new(d.to_path_buf()), d)
    }

    #[test]
    fn a_game_of_another_card_has_its_own_options_and_the_console_s() {
        let (one, d) = tmp("two-cards");
        let s = snes();
        let two = Options::of_card(d.to_path_buf(), d.join("card2"));
        one.set_system("snes", &Layer { aspect: Some("4:3".into()), ..Default::default() }).unwrap();
        two.set_game(&s, "aarch64", "./a.sfc", Layer { emulator: Some(Emulator::libretro("bsnes")), ..Default::default() }).unwrap();
        let e = two.resolve(&s, "aarch64", "./a.sfc");
        assert_eq!((e.emulator, e.aspect.as_deref()), (Emulator::libretro("bsnes"), Some("4:3")));
        // the game of the same name on card 1 is another one
        assert!(!one.resolve(&s, "aarch64", "./a.sfc").has_game_options);
        assert!(d.join("card2/games/snes.toml").is_file() && !d.join("games").exists());
    }

    #[test]
    fn a_copy_of_a_game_has_its_choices_or_none() {
        let (_o, d) = tmp("copy-game");
        let (one, two) = (d.join("1"), d.join("2"));
        let put = |root: &Path, text: &str| atomic::write(&root.join("games/snes.toml"), text.as_bytes()).unwrap();
        let read = |root: &Path| std::fs::read_to_string(root.join("games/snes.toml")).ok();
        put(&one, "[\"a.sfc\"]\naspect = \"4:3\"\nfuture = 7\n");
        copy_game(&one, &two, "snes", "a.sfc", "a.sfc").unwrap();
        assert_eq!(read(&two).unwrap(), "[\"a.sfc\"]\naspect = \"4:3\"\nfuture = 7\n", "with what this version does not know");
        copy_game(&two, &two, "snes", "a.sfc", "a 2.sfc").unwrap();
        assert_eq!(Options::new(&two).games("snes").len(), 2);
        // a game without choices leaves none of an older game of that name
        copy_game(&one, &two, "snes", "other.sfc", "a.sfc").unwrap();
        assert_eq!(Options::new(&two).games("snes").keys().collect::<Vec<_>>(), ["a 2.sfc"]);
        copy_game(&one, &two, "snes", "other.sfc", "a 2.sfc").unwrap();
        assert_eq!(read(&two), None);
        copy_game(&one, &two, "snes", "other.sfc", "a.sfc").unwrap();
        // a broken file of the destination is not thrown away
        put(&two, "[broken");
        assert!(copy_game(&one, &two, "snes", "a.sfc", "a.sfc").is_err());
        assert_eq!(read(&two).unwrap(), "[broken");
    }

    #[test]
    fn game_then_console_then_catalog() {
        let (o, _d) = tmp("layers");
        let s = snes();
        let e = o.resolve(&s, "aarch64", "./a.sfc");
        assert_eq!(e.emulator, Emulator::libretro("snes9x2005_plus_lume"));
        assert_eq!(e.emulator_from, Source::Catalog);
        assert_eq!((e.aspect, e.shader), (None, None));

        o.set_system("snes", &Layer { emulator: Some(Emulator::libretro("snes9x")), aspect: Some("4:3".into()), ..Default::default() }).unwrap();
        o.set_game(&s, "aarch64", "./b.sfc", Layer { emulator: Some(Emulator::libretro("bsnes")), ..Default::default() }).unwrap();
        // the console default applies to every game without an exception
        let a = o.resolve(&s, "aarch64", "./a.sfc");
        assert_eq!(a.emulator, Emulator::libretro("snes9x"));
        assert_eq!(a.emulator_from, Source::Console);
        assert_eq!(a.aspect.as_deref(), Some("4:3"));
        assert!(!a.has_game_options);
        // that one game keeps its own
        let b = o.resolve(&s, "aarch64", "./b.sfc");
        assert_eq!(b.emulator, Emulator::libretro("bsnes"));
        assert_eq!(b.emulator_from, Source::Game);
        assert_eq!(b.aspect.as_deref(), Some("4:3"));
        assert!(b.has_game_options);
    }

    #[test]
    fn smoothing_game_then_console_then_catalog() {
        let (o, _d) = tmp("smooth");
        let s = snes();
        let of = |path: &str| o.resolve(&s, "aarch64", path).smooth;
        assert_eq!(of("./a.sfc"), Smooth::Soft);
        o.set_game(&s, "aarch64", "./b.sfc", Layer { smooth: Some(Smooth::Off), ..Default::default() }).unwrap();
        assert_eq!((of("./a.sfc"), of("./b.sfc")), (Smooth::Soft, Smooth::Off));
        assert!(!o.resolve(&s, "aarch64", "./a.sfc").has_game_options);
        assert!(o.resolve(&s, "aarch64", "./b.sfc").has_game_options);
        let text = std::fs::read_to_string(o.games_file("snes")).unwrap();
        assert!(text.contains(r#"smooth = "off""#), "{text}");
        // the value the game would have anyway is not kept
        o.set_system("snes", &Layer { smooth: Some(Smooth::Off), ..Default::default() }).unwrap();
        o.set_game(&s, "aarch64", "./b.sfc", Layer { smooth: Some(Smooth::Off), ..Default::default() }).unwrap();
        assert!(!o.games_file("snes").exists());
        assert_eq!((of("./a.sfc"), of("./b.sfc")), (Smooth::Off, Smooth::Off));
        // the console's choice differs from the catalog, so the catalog's value is an exception
        o.set_game(&s, "aarch64", "./b.sfc", Layer { smooth: Some(Smooth::Soft), ..Default::default() }).unwrap();
        assert_eq!(of("./b.sfc"), Smooth::Soft);
    }

    #[test]
    fn clearing_the_smoothing() {
        let (o, _d) = tmp("smooth-clear");
        let s = snes();
        let layer = Layer { aspect: Some("16:9".into()), smooth: Some(Smooth::Off), ..Default::default() };
        o.set_game(&s, "aarch64", "./a.sfc", layer).unwrap();
        o.clear_game_field("snes", "./a.sfc", Field::Smooth).unwrap();
        assert_eq!(o.game("snes", "./a.sfc"), Layer { aspect: Some("16:9".into()), ..Default::default() });
        o.clear_games("snes").unwrap();
        o.set_game(&s, "aarch64", "./a.sfc", Layer { smooth: Some(Smooth::Off), ..Default::default() }).unwrap();
        o.clear_game_field("snes", "./a.sfc", Field::Smooth).unwrap();
        assert!(!o.games_file("snes").exists());
        o.set_game(&s, "aarch64", "./a.sfc", Layer { smooth: Some(Smooth::Off), ..Default::default() }).unwrap();
        o.clear_games("snes").unwrap();
        assert_eq!(o.resolve(&s, "aarch64", "./a.sfc").smooth, Smooth::Soft);
    }

    fn write(path: PathBuf, text: &str) {
        std::fs::create_dir_all(path.parent().unwrap()).unwrap();
        std::fs::write(path, text).unwrap();
    }

    #[test]
    fn file_without_the_smoothing_field() {
        let (o, _d) = tmp("smooth-old");
        let s = snes();
        write(o.system_file("snes"), r#"aspect = "4:3""#);
        write(
            o.games_file("snes"),
            r#"
["./a.sfc"]
shader = "crt.glslp"
"#,
        );
        let e = o.resolve(&s, "aarch64", "./a.sfc");
        assert_eq!((e.aspect.as_deref(), e.shader.as_deref()), (Some("4:3"), Some("crt.glslp")));
        assert_eq!(e.smooth, Smooth::Soft);
    }

    #[test]
    fn unknown_values_and_keys_of_a_newer_version_are_ignored() {
        let (o, _d) = tmp("smooth-newer");
        let s = snes();
        write(
            o.system_file("snes"),
            r#"
aspect = "4:3"
smooth = "xbr"
later = 1
"#,
        );
        write(
            o.games_file("snes"),
            r#"
["./a.sfc"]
shader = "crt.glslp"
smooth = 2
later = "x"
["./b.sfc"]
smooth = "off"
["./c.sfc"]
smooth = "sharp"
"#,
        );
        let a = o.resolve(&s, "aarch64", "./a.sfc");
        assert_eq!((a.aspect.as_deref(), a.shader.as_deref(), a.smooth), (Some("4:3"), Some("crt.glslp"), Smooth::Soft));
        assert_eq!(o.resolve(&s, "aarch64", "./b.sfc").smooth, Smooth::Off);
        // nothing known in the entry (Sharp left the menu on 2026-12-27): no exception, no badge
        assert!(!o.games("snes").contains_key("./c.sfc"));
        // a write of another game keeps the rest
        o.set_game(&s, "aarch64", "./d.sfc", Layer { aspect: Some("16:9".into()), ..Default::default() }).unwrap();
        let games = o.games("snes");
        assert_eq!(games["./a.sfc"].shader.as_deref(), Some("crt.glslp"));
        assert_eq!(games["./b.sfc"].smooth, Some(Smooth::Off));
        assert_eq!(games.len(), 3);
    }

    #[test]
    fn game_keeps_only_what_differs() {
        let (o, _d) = tmp("differs");
        let s = snes();
        o.set_game(&s, "aarch64", "./a.sfc", Layer { emulator: Some(Emulator::libretro("snes9x2005_plus_lume")), ..Default::default() }).unwrap();
        assert!(o.games("snes").is_empty());
        assert!(!o.games_file("snes").exists());
    }

    #[test]
    fn default_removes_the_exception() {
        let (o, _d) = tmp("default");
        let s = snes();
        o.set_game(&s, "aarch64", "./a.sfc", Layer { emulator: Some(Emulator::libretro("bsnes")), shader: Some("crt.glslp".into()), ..Default::default() }).unwrap();
        o.clear_game_field("snes", "./a.sfc", Field::Emulator).unwrap();
        assert_eq!(o.game("snes", "./a.sfc"), Layer { shader: Some("crt.glslp".into()), ..Default::default() });
        o.clear_game_field("snes", "./a.sfc", Field::Shader).unwrap();
        // no exception left: the badge goes away and the file is gone
        assert!(!o.resolve(&s, "aarch64", "./a.sfc").has_game_options);
        assert!(!o.games_file("snes").exists());
    }

    #[test]
    fn clear_game_options() {
        let (o, _d) = tmp("clear");
        let s = snes();
        for p in ["./a.sfc", "./b.sfc"] {
            o.set_game(&s, "aarch64", p, Layer { aspect: Some("16:9".into()), ..Default::default() }).unwrap();
        }
        assert_eq!(o.games("snes").len(), 2);
        o.clear_games("snes").unwrap();
        assert!(o.games("snes").is_empty());
    }

    #[test]
    fn emulator_no_longer_offered_falls_back() {
        let (o, _d) = tmp("gone");
        let s = snes();
        o.set_system("snes", &Layer { emulator: Some(Emulator { runner: "removed".into(), core: None }), ..Default::default() }).unwrap();
        assert_eq!(o.resolve(&s, "aarch64", "./a.sfc").emulator_from, Source::Catalog);
    }

    #[test]
    fn core_that_left_the_image_falls_back_to_the_default() {
        // one core per system outside the arcade (2026-12-21): a card file of the console or of
        // a game that still names the old alternative (nestopia) resolves to the default core
        let path = crate::testdir::repo_catalog();
        let cat = Catalog::load(&path).unwrap();
        let nes = cat.system("nes").unwrap();
        let gone = Layer { emulator: Some(Emulator::libretro("nestopia")), ..Default::default() };
        let e = Options::resolve_layers(nes, "armv7", &gone, &Layer::default());
        assert_eq!((e.emulator, e.emulator_from), (Emulator::libretro("fceumm_lume"), Source::Catalog));
        let e = Options::resolve_layers(nes, "aarch64", &Layer::default(), &gone);
        assert_eq!((e.emulator, e.emulator_from), (Emulator::libretro("fceumm_lume"), Source::Catalog));
        // the arcade still offers its alternatives
        let neogeo = cat.system("neogeo").unwrap();
        let alt = Layer { emulator: Some(Emulator::libretro("fbneo")), ..Default::default() };
        let e = Options::resolve_layers(neogeo, "armv7", &alt, &Layer::default());
        assert_eq!((e.emulator, e.emulator_from), (Emulator::libretro("fbneo"), Source::Console));
    }

    fn system(id: &str) -> System {
        Catalog::load(&crate::testdir::repo_catalog()).unwrap().system(id).unwrap().clone()
    }

    fn pads(pad: &str, profile: &str) -> Layer {
        Layer { pad: Some(pad.into()), profile: Some(profile.into()), ..Default::default() }
    }

    fn pad_of(e: &Effective) -> (&str, &str, Source) {
        let c = e.pad.as_ref().unwrap();
        (&c.pad, &c.profile, c.from)
    }

    #[test]
    fn pad_game_then_console_then_catalog() {
        let (o, _d) = tmp("pad");
        let s = system("megadrive");
        let of = |path: &str| o.resolve(&s, "armv7", path);
        // a card from before the field, or one where nobody chose: the emulator is told nothing
        write(o.system_file("megadrive"), "aspect = \"4:3\"\n");
        let e = of("./a.md");
        assert_eq!(pad_of(&e), ("auto", "place", Source::Catalog));
        assert!(e.pad_keys(&s).is_none() && !e.turbo_xy(&s) && !e.has_game_options);

        o.set_game(&s, "armv7", "./b.md", pads("6btn", "fight_block")).unwrap();
        assert_eq!(std::fs::read_to_string(o.games_file("megadrive")).unwrap(), "[\"./b.md\"]\npad = \"6btn\"\nprofile = \"fight_block\"\n");
        assert_eq!(pad_of(&of("./b.md")), ("6btn", "fight_block", Source::Game));
        assert_eq!(of("./b.md").pad_keys(&s).unwrap().types, [513, 513]);
        assert_eq!(pad_of(&of("./a.md")), ("auto", "place", Source::Catalog));

        o.set_system("megadrive", &pads("6btn", "fight")).unwrap();
        assert_eq!(pad_of(&of("./a.md")), ("6btn", "fight", Source::Console));
        assert!(of("./a.md").pad_keys(&s).is_some());
        // the same pad as the console's in another profile: the game keeps both names
        o.set_game(&s, "armv7", "./b.md", pads("6btn", "fight_right")).unwrap();
        assert_eq!(o.game("megadrive", "./b.md"), pads("6btn", "fight_right"));
        // the factory pad is an exception now, and it is told to the emulator
        o.set_game(&s, "armv7", "./c.md", pads("auto", "place")).unwrap();
        assert_eq!(pad_of(&of("./c.md")), ("auto", "place", Source::Game));
        assert_eq!(of("./c.md").pad_keys(&s).unwrap().types, [1, 1]);
        // what the game would have anyway is not kept
        o.set_game(&s, "armv7", "./c.md", pads("6btn", "fight")).unwrap();
        assert!(!o.games("megadrive").contains_key("./c.md"));
        o.clear_game_field("megadrive", "./b.md", Field::Pad).unwrap();
        assert!(!o.games_file("megadrive").exists());
    }

    #[test]
    fn another_pad_starts_in_its_first_profile() {
        let s = system("megadrive");
        let mut l = pads("6btn", "fight_right");
        l.set_pad(&s, Some("3btn"));
        assert_eq!(l, pads("3btn", "place"));
        l.set_pad(&s, Some("6btn"));
        assert_eq!(l, pads("6btn", "fight"));
        l.set_pad(&s, Some("light_gun"));
        assert!(l.is_empty());
        // "place" is a profile of both: the one of the console does not pass to the pad of the game
        let game = Layer { pad: Some("6btn".into()), ..Default::default() };
        let e = Options::resolve_layers(&s, "armv7", &pads("3btn", "place"), &game);
        assert_eq!(pad_of(&e), ("6btn", "fight", Source::Game));
        // and a profile alone is of the pad below
        let game = Layer { profile: Some("action".into()), ..Default::default() };
        let e = Options::resolve_layers(&s, "armv7", &pads("3btn", "place"), &game);
        assert_eq!(pad_of(&e), ("3btn", "action", Source::Game));
    }

    #[test]
    fn unknown_pads_and_profiles_are_ignored() {
        let (o, _d) = tmp("pad-newer");
        let s = system("megadrive");
        write(o.system_file("megadrive"), "pad = \"light_gun\"\nprofile = \"place\"\naspect = \"4:3\"\n");
        write(o.games_file("megadrive"), "[\"a\"]\npad = \"6btn\"\nprofile = \"later\"\n[\"b\"]\npad = 6\nprofile = [1]\n[\"c\"]\npad = \"later\"\nprofile = \"fight\"\n");
        let of = |path: &str| o.resolve(&s, "aarch64", path);
        assert_eq!(pad_of(&of("x")), ("auto", "place", Source::Catalog));
        assert_eq!(of("x").aspect.as_deref(), Some("4:3"));
        assert_eq!(pad_of(&of("a")), ("6btn", "fight", Source::Game));
        assert!(!of("b").has_game_options);
        assert_eq!(pad_of(&of("c")), ("auto", "place", Source::Catalog));
        // another write keeps the names a newer version knows
        o.set_game(&s, "aarch64", "d", pads("3btn", "action")).unwrap();
        assert_eq!(o.game("megadrive", "c"), pads("later", "fight"));
        o.set_game(&s, "aarch64", "c", Layer { aspect: Some("16:9".into()), ..pads("later", "fight") }).unwrap();
        assert_eq!(o.game("megadrive", "c"), Layer { aspect: Some("16:9".into()), ..pads("later", "fight") });
    }

    #[test]
    fn the_nintendo_64_always_has_its_keys() {
        let cat = Catalog::load(&crate::testdir::repo_catalog()).unwrap();
        let always: Vec<&str> = cat.systems.iter().filter(|s| s.pads_always).map(|s| s.id.as_str()).collect();
        assert_eq!(always, ["n64"]);
        let s = cat.system("n64").unwrap();
        let of = |l: Layer| Options::resolve_layers(s, "aarch64", &l, &Layer::default());
        let e = of(Layer::default());
        assert_eq!(e.pad.as_ref().unwrap().from, Source::Catalog);
        assert_eq!(e.pad_keys(s), s.pad_keys(&e.emulator, "standard", "platform"));
        // both consoles of a match answer the core the same, whatever each player chose
        let options = e.pad_keys(s).unwrap().options;
        for f in &s.pads[0].profiles {
            assert_eq!(of(pads("standard", &f.id)).pad_keys(s).unwrap().options, options, "{}", f.id);
        }
        assert!(!options.is_empty());
        // a core of the card, which the catalog has no wires for, is told nothing
        let mut own = s.clone();
        own.alt_cores.push("other".into());
        let l = Layer { emulator: Some(Emulator::libretro("other")), ..Layer::default() };
        assert!(Options::resolve_layers(&own, "aarch64", &l, &Layer::default()).pad_keys(&own).is_none());
    }

    #[test]
    fn a_match_has_the_pad_of_the_host_and_the_buttons_of_this_console() {
        let (o, d) = tmp("match-pad");
        let s = system("pcengine");
        let e = Emulator::libretro("mednafen_pce_fast");
        let of = |path: &str, host: Option<&str>| {
            let m = o.match_pad(&s, &e, path, host).unwrap();
            (m.pad, m.profile, m.sets)
        };
        let ids = |path: &str, host: Option<&str>| {
            let (pad, profile, _) = of(path, host);
            format!("{pad} {profile}")
        };
        let two = "lume_core_options=pce_fast_default_joypad_type_p1=2 Buttons;pce_fast_default_joypad_type_p2=2 Buttons";
        let six = "lume_core_options=pce_fast_default_joypad_type_p1=6 Buttons;pce_fast_default_joypad_type_p2=6 Buttons";
        // nothing chosen here: the pad of the host in its first profile, which says everything
        assert_eq!(of("a", Some("6btn")), ("6btn".into(), "place".into(), s.pad_keys(&e, "6btn", "place").unwrap().sets()));
        assert!(of("a", Some("6btn")).2.contains(&six.to_string()));
        // the factory pad: the option all the same, and the buttons and the turbo of a game alone
        let factory = ("2btn".to_string(), "place".to_string(), vec![two.to_string(), "lume_turbo_xy=true".into()]);
        assert_eq!(of("a", None), factory);
        // what is not in the catalog is the factory pad
        for bad in ["", "3btn", "6BTN", "6btn ", "6btn;x=y", "../6btn", "fight"] {
            assert_eq!(of("a", Some(bad)), factory, "{bad}");
        }
        // the same pad as here: the profile in force, of the game or of the console
        o.set_system("pcengine", &pads("6btn", "fight")).unwrap();
        o.set_game(&s, "aarch64", "b", pads("6btn", "fight_right")).unwrap();
        o.set_game(&s, "aarch64", "c", pads("2btn", "place")).unwrap();
        let files = || [o.system_file("pcengine"), o.games_file("pcengine")].map(|p| std::fs::read(p).unwrap());
        let before = files();
        assert_eq!([ids("a", Some("6btn")), ids("b", Some("6btn"))], ["6btn fight", "6btn fight_right"]);
        // the game has another pad: the profile the console has for the pad of the host
        assert_eq!(ids("c", Some("6btn")), "6btn fight");
        // an older version on the other side, whatever is chosen here
        assert_eq!([ids("a", None), ids("b", None), ids("c", None)], ["2btn place"; 3]);
        assert!(!of("a", None).2.iter().any(|k| k.contains("6 Buttons")));
        // "fight" is not a profile of the 3 buttons: never one of another pad
        let md = system("megadrive");
        let gp = Emulator::libretro("genesis_plus_gx_lume");
        o.set_system("megadrive", &pads("6btn", "fight")).unwrap();
        let m = o.match_pad(&md, &gp, "a", Some("3btn")).unwrap();
        assert_eq!((m.pad.as_str(), m.profile.as_str()), ("3btn", "place"));
        // the port has the pad there: nothing to say of a factory one
        assert!(o.match_pad(&md, &gp, "a", None).unwrap().sets.is_empty());
        // one pad, no pad, and a core without pads: nothing to agree on
        for (id, core) in [("n64", "parallel_n64_lume"), ("snes", "snes9x2005_plus_lume"), ("pcengine", "other")] {
            assert_eq!(o.match_pad(&system(id), &Emulator::libretro(core), "a", Some("6btn")), None, "{id}");
        }
        assert_eq!(files(), before, "the choices are only read");
        drop(d);
    }

    #[test]
    fn the_turbo_goes_with_the_six_buttons() {
        let s = system("pcengine");
        let of = |l: Layer| Options::resolve_layers(&s, "armv7", &l, &Layer::default()).turbo_xy(&s);
        assert!(of(Layer::default()) && of(pads("2btn", "place")) && !of(pads("6btn", "fight")));
        // a system without pads, and a core of the card that the catalog has no wires for
        let nes = system("nes");
        let e = Options::resolve_layers(&nes, "armv7", &pads("6btn", "fight"), &Layer::default());
        assert!(e.pad.is_none() && e.pad_keys(&nes).is_none() && e.turbo_xy(&nes));
        let mut own = s.clone();
        own.alt_cores = vec!["other".into()];
        let l = Layer { emulator: Some(Emulator::libretro("other")), ..pads("6btn", "fight") };
        let e = Options::resolve_layers(&own, "armv7", &l, &Layer::default());
        assert!(e.pad.is_none() && e.turbo_xy(&own));
    }

    fn screen(id: &str) -> Layer {
        Layer { screen: Some(id.into()), ..Default::default() }
    }

    #[test]
    fn screen_game_then_console_then_catalog() {
        let (o, _d) = tmp("screen");
        let s = system("ngpc");
        let of = |path: &str| o.resolve(&s, "armv7", path);
        let seen = |e: &Effective| e.screen.as_ref().map(|c| (c.id.clone(), c.from)).unwrap();
        let factory = s.screen_types[0].id.clone();
        assert_ne!(factory, "less");
        // nobody chose: nothing is sent
        assert_eq!(seen(&of("a")), (factory.clone(), Source::Catalog));
        assert_eq!(of("a").screen_option(&s), None);

        o.set_game(&s, "armv7", "b", screen("less")).unwrap();
        assert_eq!(std::fs::read_to_string(o.games_file("ngpc")).unwrap(), "[b]\nscreen = \"less\"\n");
        assert_eq!(seen(&of("b")), ("less".into(), Source::Game));
        assert_eq!(of("b").screen_option(&s), Some("ngp_lcd_ghosting=enabled"));
        assert!(of("b").has_game_options && !of("a").has_game_options);

        o.set_system("ngpc", &screen("less")).unwrap();
        assert_eq!(seen(&of("a")), ("less".into(), Source::Console));
        // the factory one is an exception now, and it is told to the core
        o.set_game(&s, "armv7", "a", screen(&factory)).unwrap();
        assert_eq!(seen(&of("a")), (factory.clone(), Source::Game));
        assert!(of("a").screen_option(&s).is_some_and(|v| v == s.screen_option(&of("a").emulator, &factory).unwrap()));
        // what the game would have anyway is not kept
        o.set_game(&s, "armv7", "b", screen("less")).unwrap();
        assert!(!o.games("ngpc").contains_key("b"));
        o.clear_game_field("ngpc", "a", Field::Screen).unwrap();
        assert!(!o.games_file("ngpc").exists());
    }

    #[test]
    fn lines_game_then_console_then_off() {
        let (o, _d) = tmp("lines");
        let s = system("gbc");
        let of = |path: &str| o.resolve(&s, "armv7", path).lines;
        let with = |v| Layer { lines: Some(v), ..Default::default() };
        assert_eq!(of("a"), Lines::Off);
        o.set_game(&s, "armv7", "a", with(Lines::Grid)).unwrap();
        assert_eq!(std::fs::read_to_string(o.games_file("gbc")).unwrap(), "[a]\nlines = \"grid\"\n");
        assert_eq!((of("a"), of("b")), (Lines::Grid, Lines::Off));
        assert!(o.resolve(&s, "armv7", "a").has_game_options);
        o.set_system("gbc", &with(Lines::Cols)).unwrap();
        o.set_game(&s, "armv7", "b", with(Lines::Off)).unwrap();
        assert_eq!((of("a"), of("b"), of("c")), (Lines::Grid, Lines::Off, Lines::Cols));
        // what the game would have anyway is not kept
        o.set_game(&s, "armv7", "a", with(Lines::Cols)).unwrap();
        assert!(!o.games("gbc").contains_key("a"));
        o.clear_game_field("gbc", "b", Field::Lines).unwrap();
        assert!(!o.games_file("gbc").exists());
        // an unknown value is no choice, and keeps the others
        for bad in ["\"later\"", "true"] {
            let l: Layer = toml::from_str(&format!("lines = {bad}\nsmooth = \"soft\"")).unwrap();
            assert_eq!(l, Layer { smooth: Some(Smooth::Soft), ..Default::default() });
        }
    }

    #[test]
    fn a_kind_of_screen_that_is_not_there_says_nothing() {
        let s = system("gamegear");
        let of = |s: &System, l: &Layer| Options::resolve_layers(s, "armv7", &Layer::default(), l);
        let e = of(&s, &screen("later"));
        assert_eq!((e.screen.as_ref().map(|c| c.from), e.screen_option(&s)), (Some(Source::Catalog), None));
        // the Game Boys have none
        let gb = system("gb");
        let e = of(&gb, &screen("more"));
        assert!(e.screen.is_none() && e.screen_option(&gb).is_none());
    }

    #[test]
    fn interrupted_write_keeps_old_games_file() {
        use std::os::unix::fs::PermissionsExt;
        let (o, _d) = tmp("interrupted");
        let s = snes();
        o.set_game(&s, "aarch64", "./a.sfc", Layer { aspect: Some("4:3".into()), ..Default::default() }).unwrap();
        let dir = o.root.join("games");
        std::fs::set_permissions(&dir, std::fs::Permissions::from_mode(0o555)).unwrap();
        let r = o.set_game(&s, "aarch64", "./b.sfc", Layer { aspect: Some("16:9".into()), ..Default::default() });
        std::fs::set_permissions(&dir, std::fs::Permissions::from_mode(0o755)).unwrap();
        if r.is_err() {
            let games = o.games("snes");
            assert_eq!(games.len(), 1);
            assert_eq!(games["./a.sfc"].aspect.as_deref(), Some("4:3"));
        }
    }
}
