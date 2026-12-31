//! Emulator, aspect, shader and smoothing in 3 layers (lume-launcher D6, picture-smoothing D1):
//! the game's choice, then the console default, then the catalog default (first emulator, core
//! aspect, no shader, the smoothing of the system).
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

use std::collections::BTreeMap;
use std::io;
use std::path::{Path, PathBuf};

use serde::{Deserialize, Deserializer, Serialize};

use crate::atomic;
use crate::catalog::{Emulator, Smooth, System};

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
}

/// An unknown value reads as no choice, instead of refusing the file.
fn known_smooth<'de, D: Deserializer<'de>>(d: D) -> Result<Option<Smooth>, D::Error> {
    Ok(toml::Value::deserialize(d)?.as_str().and_then(Smooth::parse))
}

impl Layer {
    pub fn is_empty(&self) -> bool {
        self.emulator.is_none() && self.aspect.is_none() && self.shader.is_none() && self.smooth.is_none()
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Field {
    Emulator,
    Aspect,
    Shader,
    Smooth,
}

/// Where an effective value came from.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Source {
    Game,
    Console,
    Catalog,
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
    /// The game has at least one exception (badge on the grid)
    pub has_game_options: bool,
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
        Effective {
            emulator,
            emulator_from,
            aspect: game.aspect.clone().or_else(|| console.aspect.clone()),
            shader: game.shader.clone().or_else(|| console.shader.clone()),
            smooth: game.smooth.or(console.smooth).unwrap_or(system.smooth),
            has_game_options: !game.is_empty(),
        }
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
