//! The launch request (lume-launcher D1, D7): the interface resolves the 3 layers and the
//! runner, writes the argv for lume-run in $XDG_RUNTIME_DIR/lume/launch and exits with 64.
//!
//! For the RetroArch runner (kind libretro) the options of one run go first, read by the
//! frontend script (frontends/retroarch): `--lume-set aspect_ratio_index=N` (always),
//! `auto_overrides_enable=false` and `auto_shaders_enable=false` (the launcher's choices
//! win over what was saved in RetroArch), and `--lume-keep state_slot` with `-e N`
//! (RetroArch makes the entry slot the current one). The shader goes as `--set-shader`,
//! which RetroArch never saves, with `video_shader_enable=true`.
//!
//! The smoothing (picture-smoothing D2), for this run only: `video_smooth=true` for Soft,
//! `false` for Off.
//!
//! `lume_turbo_xy=true` (aports/retroarch patch 0033) in the systems with `turbo_xy` in the
//! catalog: X and Y are the turbo of A and B. With another pad chosen than the one of two buttons
//! they are not.
//!
//! The pad and the button profile of the game (controller-profiles D3, D4; the keys are in
//! docs/CATALOG.md): `lume_pad_map`, `lume_pad_type_p1`, `lume_pad_type_p2` and, when the core needs
//! them, `lume_core_options` (aports/retroarch patch 0045), LUME_PAD_MAP and LUME_PAD_TYPE for a native
//! program. Nothing with nothing chosen, but for the Nintendo 64 (`pads_always`).
//!
//! The kind of screen of a handheld (game-integrity-effects D22), when one was chosen: its core option in
//! the same `lume_core_options`, in systems with no pads to choose from.
//!
//! `lume_lines=rows`, `cols` or `grid` (aports/retroarch patch 0047) for the screen lines the player
//! chose (game-integrity-effects D23); nothing with them off.
//!
//! A game of card 2 (second-card D5) is told where its saves and states are: `savefile_directory`
//! and `savestate_directory` for RetroArch, LUME_SAVES and XDG_DATA_HOME for a native program
//! ([`card_env`]). RetroArch is also told where the core's options and the button mappings are
//! (`rgui_config_directory`, `input_remapping_directory`: D19). The emulator and its core are the
//! console's. A game of card 1 is told nothing: its request is byte for byte the one of a console
//! with one card.
//!
//! A game of either card whose BIOS is only on card 2 (D17, [`BiosDirs::of`]) is told that folder:
//! `system_directory` for RetroArch, LUME_BIOS for a native program.

use std::path::{Path, PathBuf};

use lume_core::catalog::{BiosDirs, Catalog, Emulator, Lines, Smooth};
use lume_core::gameid::{card_1_only, Card, GameId};
use lume_core::options::Effective;
use lume_core::paths::Root;
use lume_core::runner::{Context, Kind, Quit, Runner};

/// Aspect choices (value stored in the options, RetroArch aspect_ratio_index).
pub const ASPECTS: &[(&str, u32)] = &[("4:3", 0), ("16:9", 1), ("square", 21), ("core", 22), ("full", 24)];

pub fn aspect_index(name: &str) -> Option<u32> {
    ASPECTS.iter().find(|(n, _)| *n == name).map(|(_, i)| *i)
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Slot {
    /// start from the state of RetroArch slot N
    N(u32),
    /// start from the Auto state
    Auto,
    /// "New slot": from the beginning, with RetroArch slot N as the current one
    Fresh(u32),
}

pub struct Request {
    pub system: String,
    pub runner: Runner,
    pub core: String,
    pub path: String,
    pub states: String,
    /// the card the game, its save and its states are on: [`game`] gives the folders of that card
    pub card: Card,
    pub argv: Vec<String>,
    /// a game opened as part of a match with another console (lume-link 5.2): the value of
    /// the `link=` line, `MatchInput::launch_value()` (lume-run opens the game alone without it)
    pub link: Option<String>,
}

#[derive(Debug, Clone)]
pub struct Dirs {
    /// card 1, the system's: also everything of the console
    pub storage: PathBuf,
    /// card 2: only its games, with their saves and states, and its BIOS files
    pub storage2: PathBuf,
    pub cores: PathBuf,
}

impl Dirs {
    /// The folders of a card: where every path of a game comes from.
    pub fn root(&self, card: Card) -> Root {
        Root::at(card, match card {
            Card::One => &self.storage,
            Card::Two => &self.storage2,
        })
    }

    pub fn bios(&self) -> BiosDirs {
        BiosDirs { one: self.root(Card::One).bios(), two: self.root(Card::Two).bios() }
    }

    /// The games of card 1.
    pub fn roms(&self) -> PathBuf {
        self.root(Card::One).roms()
    }

    /// The full path of a gamelist path of a system. An absolute one is for card 1 only:
    /// [`refused`] keeps it from opening on card 2.
    pub fn rom(&self, card: Card, system: &str, path: &str) -> PathBuf {
        self.root(card).rom(system, path)
    }

    /// RetroArch state files prefix of a ROM of `card`: states/<folder of the content>/<name
    /// without extension> (sort_savestates_by_content_enable, checks of task 1.2).
    pub fn states_prefix(&self, card: Card, rom: &Path) -> PathBuf {
        let folder = rom.parent().and_then(|p| p.file_name()).map(|f| f.to_string_lossy().into_owned()).unwrap_or_default();
        let stem = rom.file_stem().map(|f| f.to_string_lossy().into_owned()).unwrap_or_default();
        self.root(card).states().join(folder).join(stem)
    }
}

/// Why a game of card 2 does not open. Nothing is written or started then.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Refused {
    /// a port opens from card 1 only (second-card D19)
    Port,
    /// the path leaves the folder of the system on the card
    Path,
}

/// A game of card 2 that must not open. Card 1 opens what it always did.
pub fn refused(card: Card, runner: &str, system: &str, path: &str) -> Option<Refused> {
    if card == Card::One {
        None
    } else if card_1_only(system, runner) {
        Some(Refused::Port)
    } else {
        GameId::new(card, system, path).err().map(|_| Refused::Path)
    }
}

/// The environment that keeps what a native program writes on the card of its game: LUME_SAVES for
/// the runners that take it (ppsspp-run, saturn-run) and XDG_DATA_HOME (LÖVE writes in
/// `$XDG_DATA_HOME/love/<identity>`), a folder of the runner in `saves/`, so savesync covers it.
/// Nothing for card 1.
fn card_env(root: &Root, runner: &str) -> Vec<(String, String)> {
    if root.card == Card::One {
        return Vec::new();
    }
    let saves = root.saves();
    let text = |p: &Path| p.to_string_lossy().into_owned();
    vec![("LUME_SAVES".into(), text(&saves)), ("XDG_DATA_HOME".into(), text(&saves.join(runner)))]
}

/// The picture RetroArch saves next to a state (savestate_thumbnail_enable): the state
/// file plus ".png" (`<game>.state3.png`, `<game>.state.png` for slot 0,
/// `<game>.state.auto.png`).
pub fn state_picture(prefix: &Path, slot: &str) -> PathBuf {
    let base = prefix.file_name().map(|b| b.to_string_lossy().into_owned()).unwrap_or_default();
    let name = match slot {
        "auto" => format!("{base}.state.auto.png"),
        "0" => format!("{base}.state.png"),
        n => format!("{base}.state{n}.png"),
    };
    prefix.with_file_name(name)
}

/// The picture of one run: whether RetroArch's bilinear filter is on, and the shader to load.
fn picture(shader: Option<&str>, smooth: Smooth) -> (bool, Option<String>) {
    (smooth == Smooth::Soft, shader.filter(|s| !s.is_empty()).map(String::from))
}

fn lines_set(lines: Lines) -> Option<String> {
    (lines != Lines::Off).then(|| format!("lume_lines={}", lines.as_str()))
}

/// Where the image keeps the art of `border` (aports/lume-games)
const BORDERS: &str = "/usr/share/lume/borders";

/// The art around the picture, for a run in the core's own shape: with another aspect chosen the
/// picture leaves other bars, which the art was not drawn for.
fn border(catalog: &Catalog, system: &str, aspect: u32) -> Option<String> {
    let name = catalog.system(system)?.border.as_deref()?;
    (Some(aspect) == aspect_index("core")).then(|| format!("lume_border={BORDERS}/{name}"))
}

/// RetroArch's setting for a BIOS folder that is not its own, card 1's (second-card D17).
fn system_directory(bios: &BiosDirs, dir: &Path) -> Option<String> {
    (dir != bios.one).then(|| format!("system_directory={}", dir.display()))
}

/// The request for a game of `card` with its effective options; `slot` for "Start from save
/// state". Ask [`refused`] first.
#[allow(clippy::too_many_arguments)]
pub fn game(dirs: &Dirs, card: Card, catalog: &Catalog, runner: &Runner, system: &str, path: &str, eff: &Effective, slot: Option<Slot>) -> Request {
    let root = dirs.root(card);
    let rom = dirs.rom(card, system, path);
    let bios = dirs.bios();
    let bios_dir = catalog.system(system).map_or(bios.one.as_path(), |s| bios.of(s, &rom));
    let mut runner = runner.clone();
    let core = eff.emulator.core.clone().unwrap_or_default();
    let ctx = Context {
        rom: rom.to_string_lossy().into_owned(),
        core: core.clone(),
        core_path: if core.is_empty() { String::new() } else { catalog.core_path(&dirs.cores, &core).to_string_lossy().into_owned() },
        system: system.into(),
        bios_dir: bios_dir.to_string_lossy().into_owned(),
        saves_dir: root.saves().to_string_lossy().into_owned(),
        states_dir: root.states().to_string_lossy().into_owned(),
    };
    let mut argv = runner.argv(&ctx);
    let mut states = String::new();
    let pad = catalog.system(system).and_then(|s| eff.pad_keys(s));
    if runner.kind != Kind::Libretro {
        // over a value of the runner's own: no save may leave the card of the game
        runner.env.extend(card_env(&root, &runner.id));
        if bios_dir != bios.one {
            runner.env.insert("LUME_BIOS".into(), ctx.bios_dir.clone());
        }
        runner.env.extend(pad.iter().flat_map(|k| k.env()));
    } else {
        let mut extra: Vec<String> = Vec::new();
        // the launcher's choices win on every run (user's request, 2026-11-15): the aspect
        // always (the core's when none is chosen), and for this run neither RetroArch's
        // core/game overrides (loaded after the config, they would set another aspect) nor
        // its automatic shader presets (they would load a shader saved in RetroArch's menu)
        let aspect = eff.aspect.as_deref().and_then(aspect_index).or_else(|| aspect_index("core")).unwrap_or(22);
        let set = |k: &str| ["--lume-set".to_string(), k.to_string()];
        extra.extend(set(&format!("aspect_ratio_index={aspect}")));
        extra.extend(set("auto_overrides_enable=false"));
        extra.extend(set("auto_shaders_enable=false"));
        extra.extend(system_directory(&bios, bios_dir).into_iter().flat_map(|kv| set(&kv)));
        if card != Card::One {
            // RetroArch's own setting is the folder of card 1
            extra.extend(set(&format!("savefile_directory={}", ctx.saves_dir)));
            extra.extend(set(&format!("savestate_directory={}", ctx.states_dir)));
            // the core's options and the button mappings (D19): the script starts them from card
            // 1's the first time, in the folder said here
            extra.extend(set(&format!("rgui_config_directory={}", root.retroarch_config().display())));
            extra.extend(set(&format!("input_remapping_directory={}", root.retroarch_remaps().display())));
            // the keys of a computer's game, which the core itself reads
            if catalog.system(system).is_some_and(|s| s.key_map.is_some()) {
                runner.env.extend(lume_core::keymap::core_env(&root));
            }
        }
        let (video_smooth, shader) = picture(eff.shader.as_deref(), eff.smooth);
        extra.extend(set(&format!("video_smooth={video_smooth}")));
        if catalog.system(system).is_some_and(|s| eff.turbo_xy(s)) {
            extra.extend(set("lume_turbo_xy=true"));
        }
        extra.extend(pad.iter().flat_map(|k| k.sets()).flat_map(|kv| set(&kv)));
        if let Some(option) = catalog.system(system).and_then(|s| eff.screen_option(s)) {
            extra.extend(set(&format!("lume_core_options={option}")));
        }
        if let Some(lines) = lines_set(eff.lines) {
            extra.extend(set(&lines));
        }
        if let Some(border) = border(catalog, system, aspect) {
            extra.extend(set(&border));
        }
        if shader.is_some() {
            // --set-shader only works with shaders on
            extra.extend(set("video_shader_enable=true"));
        }
        // the quick slot of Fn+R1/Fn+L1 (lume-hud-actions D4): the entry slot when opened
        // from a slot, slot 0 otherwise, whatever slot was last chosen in RetroArch's menu
        match &slot {
            Some(Slot::N(_)) => extra.extend(["--lume-keep".into(), "state_slot".into()]),
            Some(Slot::Auto) => {
                extra.extend(set("savestate_auto_load=true"));
                extra.extend(set("state_slot=0"));
            }
            // "New slot": nothing loaded, Fn+R1 saves to the new slot
            Some(Slot::Fresh(n)) => extra.extend(set(&format!("state_slot={n}"))),
            None => extra.extend(set("state_slot=0")),
        }
        // an empty shader is "None" chosen over a console default
        if let Some(sh) = shader {
            extra.extend(["--set-shader".into(), sh]);
        }
        if let Some(Slot::N(n)) = &slot {
            extra.extend(["-e".into(), n.to_string()]);
        }
        argv.splice(1..1, extra);
        states = dirs.states_prefix(card, &rom).to_string_lossy().into_owned();
    }
    Request { system: system.into(), runner, core, path: path.into(), states, card, argv, link: None }
}

/// P-150: a libretro core with no content, as a member of the match `link` (the GBA single-pak
/// start: the BIOS gets the game over the link). The runner's argv without the content, the
/// core's own aspect, the console's smoothing, slot 0; no path and no states (lume-run puts the
/// saves of the run in RAM).
pub fn no_game(dirs: &Dirs, catalog: &Catalog, runner: &Runner, system: &str, core: &str, (smooth, lines): (Smooth, Lines), link: String) -> Request {
    // the files of the modes that take a console without the game
    let files: Vec<String> = catalog.link_modes(system, core).into_iter().filter(|m| m.host_only()).flat_map(|m| m.bios.clone()).collect();
    let bios = dirs.bios();
    let bios_dir = bios.with(&files);
    let ctx = Context {
        rom: String::new(),
        core: core.into(),
        core_path: catalog.core_path(&dirs.cores, core).to_string_lossy().into_owned(),
        system: system.into(),
        bios_dir: bios_dir.to_string_lossy().into_owned(),
        saves_dir: dirs.storage.join("saves").to_string_lossy().into_owned(),
        states_dir: dirs.storage.join("states").to_string_lossy().into_owned(),
    };
    // the {rom} argument is the only empty one
    let mut argv: Vec<String> = runner.argv(&ctx).into_iter().filter(|a| !a.is_empty()).collect();
    let aspect = aspect_index("core").unwrap_or(22);
    let (video_smooth, shader) = picture(None, smooth);
    let mut sets = vec![format!("aspect_ratio_index={aspect}"), "auto_overrides_enable=false".into(), "auto_shaders_enable=false".into(), format!("video_smooth={video_smooth}")];
    sets.extend(system_directory(&bios, bios_dir));
    if catalog.system(system).is_some_and(|s| s.turbo_xy) {
        sets.push("lume_turbo_xy=true".into());
    }
    sets.extend(lines_set(lines));
    sets.extend(border(catalog, system, aspect));
    if shader.is_some() {
        sets.push("video_shader_enable=true".into());
    }
    sets.push("state_slot=0".into());
    let mut extra: Vec<String> = sets.into_iter().flat_map(|kv| ["--lume-set".to_string(), kv]).collect();
    if let Some(sh) = shader {
        extra.extend(["--set-shader".into(), sh]);
    }
    argv.splice(1..1, extra);
    Request { system: system.into(), runner: runner.clone(), core: core.into(), path: String::new(), states: String::new(), card: Card::One, argv, link: Some(link) }
}

/// The RetroArch menu without a game (Settings > RetroArch, exit code 65).
pub fn retroarch_menu(runner: &Runner) -> Request {
    Request {
        system: "-".into(),
        runner: runner.clone(),
        core: String::new(),
        path: String::new(),
        states: String::new(),
        card: Card::One,
        argv: vec![runner.exec[0].clone()],
        link: None,
    }
}

impl Request {
    /// RetroArch's own menu is not offered during a game (the user, 2026-12-28: the console is
    /// used through Lume). Without the action, the item of the Lume menu, the hint and Fn+B go
    /// together. A list of discs keeps it: the disc is changed only there. The other programs
    /// (PSP, Saturn) keep theirs.
    pub fn hide_retroarch_menu(&mut self) {
        let discs = self.path.rsplit('.').next().is_some_and(|e| e.eq_ignore_ascii_case("m3u"));
        if self.runner.id == lume_core::catalog::LIBRETRO_RUNNER && !discs {
            self.runner.actions.remove("app_menu");
        }
    }

    /// The launch file in the format of lume-run (launch.rs there).
    pub fn file(&self, menu: bool) -> String {
        let mut s = format!(
            "kind={}\nsystem={}\nrunner={}\ncore={}\nquit={}\ntimeout={}\npath={}\nstates={}\n",
            if menu { "menu" } else { "game" },
            self.system,
            self.runner.id,
            self.core,
            match self.runner.quit {
                Quit::RetroarchCmd => "retroarch-cmd",
                Quit::Sigterm => "sigterm",
            },
            self.runner.timeout,
            self.path,
            self.states
        );
        // second-card D4: only for a game that is not on card 1
        s.push_str(&self.card.line("card"));
        // lume-hud-actions D3: what the runner draws and how it carries out each action
        // (a lume-run that does not know these keys ignores them)
        if let Some(o) = &self.runner.overlay {
            s.push_str(&format!("overlay={o}\n"));
        }
        for (name, form) in self.runner.resolved_actions() {
            s.push_str(&format!("action={name} {}\n", form.to_value()));
        }
        // game-experience-tuning D5: the runner's variables, applied by lume-run last
        for (name, value) in self.runner.env_pairs() {
            s.push_str(&format!("env={name}={value}\n"));
        }
        // lume-link 6.1: the match this game opens in (lume-run's MatchInput::from_launch)
        if let Some(v) = &self.link {
            s.push_str(&format!("{}={v}\n", lume_core::linkmatch::LAUNCH_KEY));
        }
        for a in &self.argv {
            s.push_str(&format!("arg={a}\n"));
        }
        s
    }

    /// Writes the launch file; a value with a line break is refused (it would break the
    /// format), which only a strange file name can cause.
    pub fn write(&self, runtime: &Path, menu: bool) -> std::io::Result<()> {
        let text = self.file(menu);
        if self.argv.iter().chain([&self.path, &self.states]).chain(self.runner.env.values()).chain(&self.link).any(|v| v.contains('\n')) {
            return Err(std::io::Error::new(std::io::ErrorKind::InvalidInput, "line break in a path or a runner variable"));
        }
        lume_core::rundir::write_launch(runtime, &text)
    }
}

pub fn emulator_label(e: &Emulator) -> String {
    match &e.core {
        Some(c) => c.clone(),
        None => e.runner.clone(),
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use lume_core::options::{Layer, Options, PadChoice, Source};

    fn setup() -> (Dirs, Catalog, Runner) {
        let repo = Path::new(env!("CARGO_MANIFEST_DIR")).join("../..");
        let cat = Catalog::load(&lume_core::testdir::repo_catalog()).unwrap();
        let (runners, _) = lume_core::runner::load(&[repo.join("aports/lume-games/files/usr/share/lume/runners.d")], false);
        (Dirs { storage: "/storage".into(), storage2: "/storage2".into(), cores: "/usr/lib/libretro".into() }, cat, runners["retroarch"].clone())
    }

    /// A game of card 1.
    fn game(dirs: &Dirs, cat: &Catalog, runner: &Runner, system: &str, path: &str, eff: &Effective, slot: Option<Slot>) -> Request {
        super::game(dirs, Card::One, cat, runner, system, path, eff, slot)
    }

    fn repo_runners() -> std::collections::BTreeMap<String, Runner> {
        let repo = Path::new(env!("CARGO_MANIFEST_DIR")).join("../..");
        lume_core::runner::load(&[repo.join("aports/lume-games/files/usr/share/lume/runners.d")], false).0
    }

    /// second-card D5: what a game of card 2 says more than the same game on card 1, whose request
    /// is the one of a console with one card.
    #[test]
    fn retroarch_gets_the_folders_of_the_card_of_the_game() {
        let (d, cat, ra) = setup();
        let e = eff("snes9x2005_plus", None, None);
        for slot in [None, Some(Slot::N(3)), Some(Slot::Auto), Some(Slot::Fresh(2))] {
            let of = |card| super::game(&d, card, &cat, &ra, "snes", "sub/Game X.sfc", &e, slot.clone());
            let (one, two) = (of(Card::One), of(Card::Two));
            assert!(!one.file(false).contains("storage2") && !one.file(false).contains("_directory="));
            // card 2: the ROM, the states prefix, the card and the two folders of the run; the core
            // and everything else are the console's, the same
            let want = one
                .file(false)
                .replace("/storage/", "/storage2/")
                .replace("arg=auto_shaders_enable=false\n",
                         "arg=auto_shaders_enable=false\narg=--lume-set\narg=savefile_directory=/storage2/saves\narg=--lume-set\narg=savestate_directory=/storage2/states\n\
                          arg=--lume-set\narg=rgui_config_directory=/storage2/system/retroarch/config\narg=--lume-set\narg=input_remapping_directory=/storage2/system/retroarch/config/remaps\n")
                .replace("states=/storage2/states/sub/Game X\n", "states=/storage2/states/sub/Game X\ncard=2\n");
            assert_eq!(two.file(false), want);
            // the frontend script reads its pairs before any other argument
            let first_other = two.argv.iter().skip(1).step_by(2).position(|a| !a.starts_with("--lume-")).unwrap();
            assert!(two.argv.iter().rposition(|a| a.starts_with("input_remapping_directory=")).unwrap() < 1 + 2 * first_other);
        }
    }

    #[test]
    fn the_keys_of_a_computer_s_game_are_on_its_card() {
        let (d, cat, ra) = setup();
        let of = |card, system: &str| super::game(&d, card, &cat, &ra, system, "Game X.rom", &eff("bluemsx_lume", None, None), None).file(false);
        for system in ["msx", "coleco"].iter().filter(|s| cat.system(s).is_some()) {
            assert!(!of(Card::One, system).contains("LUME_KEYS"));
            let two = of(Card::Two, system);
            assert!(two.contains("env=LUME_KEYS_DIR=/storage2/system/lume/keys\n") && two.contains("env=LUME_KEYS_CARD_TABLE=/storage2/system/lume/keys/table.txt\n"), "{two}");
        }
        assert!(cat.system("msx").is_some() && !of(Card::Two, "snes").contains("LUME_KEYS"));
    }

    #[test]
    fn native_programs_save_on_the_card_of_the_game() {
        let (d, cat, _) = setup();
        let runners = repo_runners();
        for (system, runner, rom) in [("psp", "ppsspp", "Game X.iso"), ("saturn", "saturn", "Game X.chd"), ("love", "love", "Game X.love")] {
            let mut e = eff("", None, None);
            e.emulator = Emulator { runner: runner.into(), core: None };
            let mut own = runners[runner].clone();
            // even a value of the runner's own does not take the save out of the card
            own.env.insert("LUME_SAVES".into(), "/storage/saves".into());
            for r in [&runners[runner], &own] {
                let one = super::game(&d, Card::One, &cat, r, system, rom, &e, None);
                assert_eq!(one.runner, *r, "card 1: the runner as it is");
                assert!(!one.file(false).contains("storage2") && !one.file(false).contains("XDG_DATA_HOME"));
                let two = super::game(&d, Card::Two, &cat, r, system, rom, &e, None);
                let text = two.file(false);
                assert!(text.contains("card=2\n") && text.contains(&format!("arg=/storage2/roms/{system}/{rom}\n")), "{text}");
                assert!(text.contains("env=LUME_SAVES=/storage2/saves\n"), "{text}");
                assert!(text.contains(&format!("env=XDG_DATA_HOME=/storage2/saves/{runner}\n")), "{text}");
                assert!(!text.contains("/storage/"), "nothing of card 1: {text}");
                assert_eq!(two.argv[0], one.argv[0], "the program of the console");
            }
        }
    }

    /// second-card D17: a game of either card is told the BIOS folder of card 2 only when that is
    /// the one to use.
    #[test]
    fn the_bios_folder_is_card_2_when_only_that_one_has_it() {
        let (_, cat, mut ra) = setup();
        ra.exec.push("{bios_dir}".into());
        let t = lume_core::testdir::TestDir::create("lume-ui-launch-bios");
        let d = Dirs { storage: t.join("one"), storage2: t.join("two"), cores: "/cores".into() };
        let saturn = repo_runners()["saturn"].clone();
        let native = Effective { emulator: Emulator { runner: "saturn".into(), core: None }, ..eff("x", None, None) };
        let put = |dir: &Path, names: [&str; 2]| {
            std::fs::create_dir_all(dir.join("bios")).unwrap();
            for n in names {
                std::fs::write(dir.join("bios").join(n), b"x").unwrap();
            }
        };
        let files = ["gba_bios.bin", "saturn_bios.bin"];
        let all = |d: &Dirs| {
            let of = |card| {
                let gba = super::game(d, card, &cat, &ra, "gba", "a.gba", &eff("gpsp_lume", None, None), None);
                let disc = super::game(d, card, &cat, &saturn, "saturn", "a.chd", &native, None);
                (gba, disc)
            };
            [of(Card::One), of(Card::Two)]
        };
        let no_game = |d: &Dirs| super::no_game(d, &cat, &ra, "gba", "gpsp_lume", (Smooth::Off, Lines::Off), String::new()).file(false);
        let (one, two) = (d.storage.join("bios"), d.storage2.join("bios"));
        let set = format!("arg=--lume-set\narg=system_directory={}\n", two.display());
        let env = format!("env=LUME_BIOS={}\n", two.display());
        for (step, want) in [&one, &two, &one].into_iter().enumerate() {
            match step {
                0 => {}
                1 => put(&d.storage2, files),
                _ => put(&d.storage, files),
            }
            for (gba, disc) in all(&d) {
                assert_eq!(gba.argv.last().unwrap(), &want.to_string_lossy(), "{step}");
                assert_eq!(gba.file(false).contains(&set), want == &two, "{step}: {}", gba.file(false));
                assert_eq!(disc.file(false).contains(&env), want == &two, "{step}: {}", disc.file(false));
                assert!(want == &two || !(gba.file(false) + &disc.file(false)).contains("two/bios"));
                // the frontend script reads its pairs before any other argument
                let first_other = gba.argv.iter().skip(1).step_by(2).position(|a| !a.starts_with("--lume-")).unwrap();
                assert!(gba.argv.iter().position(|a| a.starts_with("system_directory=")).unwrap_or(0) < 1 + 2 * first_other);
            }
            assert_eq!(no_game(&d).contains(&set), want == &two, "{step}");
        }
    }

    #[test]
    fn a_port_or_a_path_out_of_card_2_is_refused() {
        for runner in ["port", "sh", "love"] {
            assert_eq!(refused(Card::Two, runner, "ports", "Game X.sh"), Some(Refused::Port));
            assert_eq!(refused(Card::One, runner, "ports", "Game X.sh"), None);
        }
        for path in ["/storage/roms/nes/a.nes", "../../../storage/roms/nes/a.nes", ""] {
            assert_eq!(refused(Card::Two, "retroarch", "nes", path), Some(Refused::Path), "{path:?}");
            assert_eq!(refused(Card::One, "retroarch", "nes", path), None, "as before on card 1");
        }
        assert_eq!(refused(Card::Two, "retroarch", "nes", "sub/a.nes"), None);
    }

    fn picture_of(argv: &[String]) -> (Vec<&str>, Vec<&str>) {
        let sets = argv.windows(2).filter(|w| w[0] == "--lume-set" && w[1].starts_with("video_")).map(|w| w[1].as_str()).collect();
        let shaders = argv.windows(2).filter(|w| w[0] == "--set-shader").map(|w| w[1].as_str()).collect();
        (sets, shaders)
    }

    #[test]
    fn the_border_only_in_the_shape_of_the_handheld() {
        let (dirs, cat, ra) = setup();
        let of = |system: &str, aspect| {
            let argv = game(&dirs, &cat, &ra, system, "./a.zip", &eff("x", aspect, None), None).argv;
            argv.into_iter().find(|a| a.starts_with("lume_border="))
        };
        let gb = Some("lume_border=/usr/share/lume/borders/gb".to_string());
        assert_eq!((of("gb", None), of("gb", Some("core"))), (gb.clone(), gb));
        assert_eq!((of("gb", Some("4:3")), of("gb", Some("full")), of("snes", None)), (None, None, None));
    }

    #[test]
    fn smoothing_of_one_run() {
        let (dirs, cat, ra) = setup();
        let run = |smooth, shader: Option<&str>| {
            let mut e = eff("snes9x", None, shader);
            e.smooth = smooth;
            game(&dirs, &cat, &ra, "snes", "./a.sfc", &e, None).argv
        };
        let off = run(Smooth::Off, None);
        assert_eq!(picture_of(&off), (vec!["video_smooth=false"], vec![]));
        assert_eq!(picture_of(&run(Smooth::Soft, None)), (vec!["video_smooth=true"], vec![]));
        // the frontend script reads its pairs before any other argument
        let crt = run(Smooth::Off, Some("/s/crt.glslp"));
        assert!(crt.iter().position(|a| a == "--set-shader") > crt.iter().rposition(|a| a == "--lume-set"));
        assert_eq!(picture_of(&crt), (vec!["video_smooth=false", "video_shader_enable=true"], vec!["/s/crt.glslp"]));
        assert_eq!(picture_of(&run(Smooth::Soft, Some("/s/crt.glslp"))), (vec!["video_smooth=true", "video_shader_enable=true"], vec!["/s/crt.glslp"]));
        // an empty one is "None" chosen
        assert!(picture_of(&run(Smooth::Soft, Some(""))).1.is_empty());
    }

    #[test]
    fn smoothing_of_a_core_without_content() {
        let (dirs, cat, ra) = setup();
        let link = || "member 10.55.237.17:55435 single-pak".to_string();
        let of = |smooth| no_game(&dirs, &cat, &ra, "gba", "gpsp_lume", (smooth, Lines::Off), link()).argv;
        assert_eq!(picture_of(&of(Smooth::Soft)), (vec!["video_smooth=true"], vec![]));
        assert_eq!(picture_of(&of(Smooth::Off)), (vec!["video_smooth=false"], vec![]));
    }

    #[test]
    fn a_native_runner_has_no_smoothing() {
        let (dirs, cat, _) = setup();
        let repo = Path::new(env!("CARGO_MANIFEST_DIR")).join("../..");
        let (runners, _) = lume_core::runner::load(&[repo.join("aports/lume-games/files/usr/share/lume/runners.d")], false);
        let mut e = eff("", None, None);
        e.emulator = Emulator { runner: "love".into(), core: None };
        e.smooth = Smooth::Soft;
        let r = game(&dirs, &cat, &runners["love"], "love", "./a.love", &e, None);
        assert!(!r.argv.iter().any(|a| a.starts_with("video_")), "{:?}", r.argv);
    }

    fn eff(core: &str, aspect: Option<&str>, shader: Option<&str>) -> Effective {
        Effective {
            emulator: Emulator::libretro(core),
            emulator_from: Source::Catalog,
            aspect: aspect.map(Into::into),
            shader: shader.map(Into::into),
            smooth: Default::default(),
            pad: None,
            screen: None,
            lines: Lines::Off,
            has_game_options: false,
        }
    }

    /// What the run says about the pad: (the turbo, the keys), in the order of the arguments.
    fn pad_of(r: &Request) -> (bool, Vec<&str>) {
        let sets: Vec<&str> = r.argv.windows(2).filter(|w| w[0] == "--lume-set").map(|w| w[1].as_str()).collect();
        let keys = sets.iter().copied().filter(|s| s.starts_with("lume_pad_") || s.starts_with("lume_core_options=")).collect();
        (sets.contains(&"lume_turbo_xy=true"), keys)
    }

    #[test]
    fn the_keys_of_every_pad_and_profile() {
        let (d, cat, ra) = setup();
        let runners = repo_runners();
        // the frozen keys, by "[system pad profile emulator] turbo"
        let text = std::fs::read_to_string(lume_core::testdir::repo().join("tests/fixtures/pad-keys.txt")).unwrap();
        let mut seen = 0;
        for block in text.split("\n[").skip(1) {
            let mut lines = block.lines();
            let (ids, turbo) = lines.next().unwrap().split_once("] ").unwrap();
            let keys: Vec<&str> = lines.collect();
            let [system, pad, profile, emulator] = ids.split(' ').collect::<Vec<_>>()[..] else { panic!("{ids}") };
            let native = emulator == "saturn";
            let emulator = if native { Emulator { runner: emulator.into(), core: None } } else { Emulator::libretro(emulator) };
            let choice = PadChoice { pad: pad.into(), profile: profile.into(), from: Source::Game };
            let e = Effective { emulator, pad: Some(choice), ..eff("x", None, None) };
            let r = game(&d, &cat, if native { &runners["saturn"] } else { &ra }, system, "a.bin", &e, None);
            if native {
                let env = r.runner.env_pairs().into_iter().filter(|(k, _)| k.starts_with("LUME_PAD_")).map(|(k, v)| format!("{k}={v}")).collect::<Vec<_>>();
                assert_eq!(env, [keys[0].replace("lume_pad_map", "LUME_PAD_MAP"), keys[1].replace("lume_pad_type_p1", "LUME_PAD_TYPE")], "{ids}");
                assert_eq!(pad_of(&r), (false, vec![]), "{ids}");
            } else {
                assert_eq!(pad_of(&r), (turbo == "turbo", keys), "{ids}");
            }
            // the frontend script reads its pairs before any other argument
            let first_other = r.argv.iter().skip(1).step_by(2).position(|a| !a.starts_with("--lume-")).unwrap_or(0);
            assert!(r.argv.iter().rposition(|a| a.starts_with("lume_")).unwrap_or(0) < 1 + 2 * first_other, "{ids}");
            seen += 1;
        }
        assert!(seen > 50, "{seen}");
    }

    #[test]
    fn the_kind_of_screen_goes_as_the_option_of_the_core() {
        let (d, cat, ra) = setup();
        let sent = |cat: &Catalog, system: &str, file: &str, id: &str| {
            let l = Layer { screen: Some(id.into()), ..Default::default() };
            let e = Options::resolve_layers(cat.system(system).unwrap(), "aarch64", &Layer::default(), &l);
            let r = game(&d, cat, &ra, system, file, &e, None);
            pad_of(&r).1.into_iter().map(String::from).collect::<Vec<_>>()
        };
        for (system, file, option, less) in [
            ("gamegear", "a.gg", "genesis_plus_gx_lcd_filter", "blend"),
            ("wonderswan", "a.ws", "wswan_lcd_ghosting", "enabled"),
            ("ngp", "a.ngp", "ngp_lcd_ghosting", "enabled"),
            ("ngpc", "a.ngc", "ngp_lcd_ghosting", "enabled"),
        ] {
            for (id, value) in [("more", "ghost"), ("less", less), ("steady", "steady")] {
                assert_eq!(sent(&cat, system, file, id), [format!("lume_core_options={option}={value}")]);
            }
            assert!(sent(&cat, system, file, "other").is_empty());
        }
        assert!(sent(&cat, "gb", "a.gb", "less").is_empty() && sent(&cat, "gba", "a.gba", "less").is_empty());
    }

    #[test]
    fn the_lines_chosen_are_sent_and_off_sends_nothing() {
        let (d, cat, ra) = setup();
        let sent = |argv: &[String]| argv.windows(2).filter(|w| w[0] == "--lume-set" && w[1].starts_with("lume_lines")).map(|w| w[1].clone()).collect::<Vec<_>>();
        let run = |runner: &Runner, system: &str, lines| sent(&game(&d, &cat, runner, system, "a.bin", &Effective { lines, ..eff("x", None, None) }, None).argv);
        for (lines, want) in Lines::ALL.into_iter().zip([&[][..], &["lume_lines=rows"], &["lume_lines=cols"], &["lume_lines=grid"]]) {
            for system in ["gbc", "megadrive"] {
                assert_eq!(run(&ra, system, lines), want);
            }
            // a console without the game
            assert_eq!(sent(&no_game(&d, &cat, &ra, "gba", "gpsp_lume", (Smooth::Off, lines), String::new()).argv), want);
            // a program of its own is told nothing
            assert!(run(&repo_runners()["saturn"], "saturn", lines).is_empty());
        }
    }

    #[test]
    fn nothing_chosen_sends_nothing_but_on_the_nintendo_64() {
        let (d, cat, ra) = setup();
        for s in &cat.systems {
            for arch in ["armv7", "aarch64"] {
                let e = Options::resolve_layers(s, arch, &Layer::default(), &Layer::default());
                if e.emulator.core.is_none() {
                    assert!(e.pad_keys(s).is_none(), "{}", s.id);
                    continue;
                }
                let r = game(&d, &cat, &ra, &s.id, "a.bin", &e, None);
                let (turbo, keys) = pad_of(&r);
                assert_eq!(turbo, s.turbo_xy, "{}", s.id);
                if s.id == "n64" {
                    assert!(keys[0].contains(",r2:l2,") && keys.len() == 4 && keys[3] == "lume_core_options=parallel-n64-alt-map=enabled", "{keys:?}");
                } else {
                    assert!(keys.is_empty(), "{}: {keys:?}", s.id);
                }
            }
        }
    }

    #[test]
    fn state_pictures_follow_retroarch_names() {
        let p = std::path::Path::new("/storage/states/snes/Alpha (USA)");
        assert_eq!(state_picture(p, "3"), PathBuf::from("/storage/states/snes/Alpha (USA).state3.png"));
        assert_eq!(state_picture(p, "0"), PathBuf::from("/storage/states/snes/Alpha (USA).state.png"));
        assert_eq!(state_picture(p, "auto"), PathBuf::from("/storage/states/snes/Alpha (USA).state.auto.png"));
    }

    #[test]
    fn default_game_is_the_plain_runner() {
        let (d, cat, ra) = setup();
        let r = game(&d, &cat, &ra, "snes", "Alpha (USA).sfc", &eff("snes9x2005_plus", None, None), None);
        // even with nothing chosen, the run says the core's aspect and ignores what was saved
        // in RetroArch (overrides, automatic shader presets)
        assert_eq!(r.argv, [
            "/usr/libexec/lume/frontends/retroarch",
            "--lume-set", "aspect_ratio_index=22", "--lume-set", "auto_overrides_enable=false",
            "--lume-set", "auto_shaders_enable=false", "--lume-set", "video_smooth=false", "--lume-set", "state_slot=0", "-L",
            "/usr/lib/libretro/snes9x2005_plus_libretro.so", "/storage/roms/snes/Alpha (USA).sfc"]);
        assert_eq!(r.states, "/storage/states/snes/Alpha (USA)");
    }

    #[test]
    fn game_options_and_slot() {
        let (d, cat, ra) = setup();
        let r = game(&d, &cat, &ra, "gba", "sub/G.gba", &eff("gpsp", Some("4:3"), Some("/usr/share/libretro/shaders/lume-shaders/gba/x.glslp")), Some(Slot::N(3)));
        assert_eq!(r.argv, [
            "/usr/libexec/lume/frontends/retroarch",
            "--lume-set", "aspect_ratio_index=0", "--lume-set", "auto_overrides_enable=false",
            "--lume-set", "auto_shaders_enable=false", "--lume-set", "video_smooth=false", "--lume-set", "lume_turbo_xy=true",
            "--lume-set", "video_shader_enable=true",
            "--lume-keep", "state_slot", "--set-shader", "/usr/share/libretro/shaders/lume-shaders/gba/x.glslp", "-e", "3",
            "-L", "/usr/lib/libretro/gpsp_libretro.so", "/storage/roms/gba/sub/G.gba"]);
        // RetroArch keeps states per content folder: the subfolder, not the system
        assert_eq!(r.states, "/storage/states/sub/G");
        // opened from slot 3, the quick slot is 3: no state_slot=0
        assert!(!r.argv.contains(&"state_slot=0".to_string()));
        let auto = game(&d, &cat, &ra, "gba", "G.gba", &eff("gpsp", None, None), Some(Slot::Auto));
        assert!(auto.argv.contains(&"savestate_auto_load=true".to_string()));
        assert!(auto.argv.contains(&"state_slot=0".to_string()));
        // "New slot": the current slot is the new one, nothing is loaded
        let fresh = game(&d, &cat, &ra, "gba", "G.gba", &eff("gpsp", None, None), Some(Slot::Fresh(4)));
        assert!(fresh.argv.contains(&"state_slot=4".to_string()));
        assert!(!fresh.argv.contains(&"-e".to_string()) && !fresh.argv.contains(&"savestate_auto_load=true".to_string()));
    }

    #[test]
    fn launch_file_carries_the_actions_and_the_overlay() {
        let (d, cat, ra) = setup();
        let text = game(&d, &cat, &ra, "nes", "a.nes", &eff("fceumm", None, None), None).file(false);
        for line in ["overlay=retroarch", "action=pause retroarch-pause", "action=app_menu retroarch-cmd:MENU_TOGGLE",
                     "action=reset retroarch-cmd:RESET", "action=save_state retroarch-cmd:SAVE_STATE",
                     "action=load_state retroarch-cmd:LOAD_STATE", "action=screenshot retroarch-cmd:SCREENSHOT"] {
            assert!(text.lines().any(|l| l == line), "{line}");
        }
        // a native runner declares nothing
        let repo = Path::new(env!("CARGO_MANIFEST_DIR")).join("../..");
        let (runners, _) = lume_core::runner::load(&[repo.join("aports/lume-games/files/usr/share/lume/runners.d")], false);
        let sh = Request { system: "ports".into(), runner: runners["sh"].clone(), core: String::new(),
                           path: "x.sh".into(), states: String::new(), card: Card::One, argv: vec!["/bin/sh".into()], link: None };
        assert!(!sh.file(false).contains("action=") && !sh.file(false).contains("overlay="));
        assert!(!sh.file(false).contains("env="));
    }

    #[test]
    fn the_retroarch_menu_is_hidden_but_for_a_list_of_discs() {
        let (d, cat, ra) = setup();
        let open = |system: &str, rom: &str| {
            let mut r = game(&d, &cat, &ra, system, rom, &eff("fceumm", None, None), None);
            r.hide_retroarch_menu();
            r.file(false)
        };
        let nes = open("nes", "a.nes");
        assert!(!nes.contains("app_menu") && nes.contains("action=reset ") && nes.contains("action=save_state "));
        assert!(open("psx", "a.M3U").contains("action=app_menu "));
        // a program with a menu of its own keeps it
        let mut other = game(&d, &cat, &ra, "nes", "a.nes", &eff("fceumm", None, None), None);
        other.runner.id = "ppsspp".into();
        other.hide_retroarch_menu();
        assert!(other.file(false).contains("action=app_menu "));
    }

    #[test]
    fn launch_file_carries_the_runner_env() {
        let repo = Path::new(env!("CARGO_MANIFEST_DIR")).join("../..");
        let (runners, _) = lume_core::runner::load(&[repo.join("aports/lume-games/files/usr/share/lume/runners.d")], false);
        let mut runner = runners["sh"].clone();
        runner.env.insert("ZED".into(), "a=b c".into());
        runner.env.insert("SDL_VIDEODRIVER".into(), "kmsdrm".into());
        let r = Request { system: "ports".into(), runner, core: String::new(),
                          path: "x.sh".into(), states: String::new(), card: Card::One, argv: vec!["/bin/sh".into()], link: None };
        let text = r.file(false);
        let env: Vec<&str> = text.lines().filter(|l| l.starts_with("env=")).collect();
        // sorted by name, the value kept whole (an `=` in it included)
        assert_eq!(env, ["env=SDL_VIDEODRIVER=kmsdrm", "env=ZED=a=b c"]);
        // a line break in a value would break the file: refused
        let mut bad = r;
        bad.runner.env.insert("X".into(), "a\nb".into());
        assert!(bad.write(&std::env::temp_dir(), false).is_err());
    }

    #[test]
    fn launch_file_carries_the_match() {
        let (d, cat, ra) = setup();
        let mut r = game(&d, &cat, &ra, "snes", "a.sfc", &eff("snes9x2005_plus_lume", None, None), None);
        assert!(!r.file(false).contains("link="), "a game alone has no link line");
        r.link = Some("member 10.55.8.214:55435 pads".into());
        let text = r.file(false);
        assert!(text.lines().any(|l| l == "link=member 10.55.8.214:55435 pads"), "{text}");
        // lume-run reads it back as the match of this launch
        let m = lume_core::linkmatch::MatchInput::from_launch("member 10.55.8.214:55435 pads", "snes", "snes9x2005_plus_lume", "a.sfc").unwrap();
        assert_eq!(m.port(), 55435);
        r.link = Some("member\n10.55.8.214:55435 pads".into());
        assert!(r.write(&std::env::temp_dir(), false).is_err());
    }

    #[test]
    fn launch_file_names_the_card_only_when_it_is_not_card_1() {
        let (d, cat, ra) = setup();
        let mut r = game(&d, &cat, &ra, "nes", "sub/Jogo Ação = 2.nes", &eff("fceumm", None, None), None);
        let one = r.file(false);
        assert!(!one.contains("card="), "{one}");
        r.card = Card::Two;
        let two = r.file(false);
        assert_eq!(two.replace("\ncard=2\n", "\n"), one, "one line more and nothing else");
        assert!(two.contains("\npath=sub/Jogo Ação = 2.nes\n"));
    }

    #[test]
    fn launch_file_and_menu() {
        let (d, cat, ra) = setup();
        let r = game(&d, &cat, &ra, "nes", "a.nes", &eff("fceumm", None, None), None);
        let text = r.file(false);
        assert!(text.starts_with("kind=game\nsystem=nes\nrunner=retroarch\ncore=fceumm\nquit=retroarch-cmd\ntimeout=3\npath=a.nes\n"));
        assert!(text.ends_with("arg=/storage/roms/nes/a.nes\n"));
        let m = retroarch_menu(&ra);
        assert!(m.file(true).starts_with("kind=menu\nsystem=-\n"));
        assert_eq!(m.argv, ["/usr/libexec/lume/frontends/retroarch"]);
        let bad = game(&d, &cat, &ra, "nes", "a\nb.nes", &eff("fceumm", None, None), None);
        assert!(bad.write(&std::env::temp_dir(), false).is_err());
    }
}
