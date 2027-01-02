//! System catalog, schema 3 (docs/CATALOG.md), plus the card extension
//! `ROMS/system/lume/systems.d/*.toml` (lume-launcher D5):
//!
//! ```toml
//! [[system]]              # changes an existing system: emulators and extensions are added,
//! id = "snes"             # the other fields take the place of the image's
//! name = "Super Famicom"
//! emulators = [{ runner = "snes9x-sa" }]
//!
//! [[system]]              # or creates a new one
//! id = "pico8"
//! name = "PICO-8"
//! abbr = "P8"
//! extensions = ["p8", "png"]
//! emulators = [{ runner = "pico8" }]
//! smooth = "soft"         # optional, as scan_depth, screen_aspect, needs_clock and bios
//! ```
//!
//! The emulator list of a system follows `lume_tool.catalog.emulators()`: the libretro cores
//! (default core of the architecture, then `core` and `alt_cores`), then `emulators` of the
//! image, then the ones of the card. A card file that breaks a rule is refused whole, with one
//! log line, and the image catalog keeps working.

use std::collections::BTreeMap;
use std::path::{Path, PathBuf};

use serde::{Deserialize, Serialize};

use crate::keymap::KeyMap;
use crate::pads::Pad;
use crate::runner::{Kind, Runner};
use crate::screentype::ScreenType;

/// The libretro runner the core fields expand to.
pub const LIBRETRO_RUNNER: &str = "retroarch";

#[derive(Debug, Clone, PartialEq, Eq, PartialOrd, Ord, Hash, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Emulator {
    pub runner: String,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub core: Option<String>,
}

impl Emulator {
    pub fn libretro(core: &str) -> Emulator {
        Emulator { runner: LIBRETRO_RUNNER.into(), core: Some(core.into()) }
    }
}

/// How the picture of a game is smoothed when it is scaled to the screen (picture-smoothing D1).
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum Smooth {
    #[default]
    Off,
    /// the bilinear filter of the GPU (D2)
    Soft,
}

impl Smooth {
    /// In the order of the menu.
    pub const ALL: [Smooth; 2] = [Smooth::Off, Smooth::Soft];

    /// The form used in the options files and in the catalog.
    pub fn as_str(self) -> &'static str {
        match self {
            Smooth::Off => "off",
            Smooth::Soft => "soft",
        }
    }

    pub fn parse(s: &str) -> Option<Smooth> {
        Smooth::ALL.into_iter().find(|v| v.as_str() == s)
    }
}

/// The lines drawn over the picture (game-integrity-effects D23), the same choice in every system that
/// runs in RetroArch. A new one is a line here and its name in the texts.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum Lines {
    #[default]
    Off,
    Rows,
    Cols,
    /// both: the pixels apart
    Grid,
}

impl Lines {
    /// In the order of the menu.
    pub const ALL: [Lines; 4] = [Lines::Off, Lines::Rows, Lines::Cols, Lines::Grid];

    /// The form used in the options files and in `lume_lines` of RetroArch.
    pub fn as_str(self) -> &'static str {
        match self {
            Lines::Off => "off",
            Lines::Rows => "rows",
            Lines::Cols => "cols",
            Lines::Grid => "grid",
        }
    }

    pub fn parse(s: &str) -> Option<Lines> {
        Lines::ALL.into_iter().find(|v| v.as_str() == s)
    }
}

#[derive(Debug, Clone, Deserialize)]
pub struct Core {
    pub package: String,
    pub file: String,
    /// the ways this core links consoles, the preferred first (lume-link D5); the build
    /// validates them (`lume_tool.catalog.link_errors`)
    #[serde(default)]
    pub link: Vec<LinkMode>,
}

/// A link mode of a core (lume-link D5, docs/CATALOG.md).
#[derive(Debug, Clone, PartialEq, Eq, Deserialize)]
pub struct LinkMode {
    pub id: String,
    /// the most consoles in one match
    pub max: u8,
    /// `input` (RetroArch's netplay sends the buttons), `netpacket` (the core's own packets)
    /// or `core_options` (the core's own link, set by its options)
    pub how: String,
    /// what must be equal on every console: `core_version`, `game`, `arch` (the CPU
    /// architecture, for a core whose state or timing differs between armv7 and aarch64)
    pub same: Vec<String>,
    /// the systems of the core the mode serves; empty = all of them
    #[serde(default)]
    pub systems: Vec<String>,
    /// RetroArch settings of the match, only for its session (D6)
    #[serde(default)]
    pub retroarch: BTreeMap<String, String>,
    /// a `core_options` mode: the core options of each role ("center", "member") in the match,
    /// with `{server_ip}` or `{server_ip_digit_N}` for the server's address (core_options_cfg)
    #[serde(default)]
    pub core_options: BTreeMap<String, BTreeMap<String, String>>,
    /// who needs the game (P-150): `all` (absent: every console opens its own) or `host` (only
    /// the console that hosts has it; the others open the core with no content and get the
    /// program over the link: the GBA single-pak start)
    #[serde(default = "content_all")]
    pub content: String,
    /// a `host` mode: the files of the BIOS folder a console without the game needs
    #[serde(default)]
    pub bios: Vec<String>,
    /// systems of the mode whose match is paused: kept in the catalog, offered nowhere (a
    /// match that does not reach full speed yet, lume-link 11.11)
    #[serde(default)]
    pub paused: Vec<String>,
    /// `content`: `game` in `same` compares the game's bytes, not the code of its header
    /// (neogeo-pocket-core 4.4, a lockstep of the whole machine)
    #[serde(default)]
    pub game_id: String,
    /// per system, the BIOS files that must be equal, or missing, on every console
    #[serde(default)]
    pub bios_same: BTreeMap<String, Vec<String>>,
    /// the core options that must be equal on every console, each with the value of an options
    /// file without it
    #[serde(default)]
    pub options_same: BTreeMap<String, String>,
}

fn content_all() -> String {
    "all".into()
}

/// The role of a console in a match: the center runs the server, a member connects to it.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum LinkRole {
    Center,
    Member,
}

impl LinkRole {
    pub fn as_str(self) -> &'static str {
        match self {
            LinkRole::Center => "center",
            LinkRole::Member => "member",
        }
    }
}

impl LinkMode {
    pub fn serves(&self, system: &str) -> bool {
        !self.paused.iter().any(|s| s == system) && (self.systems.is_empty() || self.systems.iter().any(|s| s == system))
    }

    /// Only consoles of the same CPU architecture play together (`arch` in `same`): RetroArch
    /// refuses the core between armv7 and aarch64, or the two would drift apart.
    pub fn same_arch(&self) -> bool {
        self.same.iter().any(|s| s == "arch")
    }

    /// Only the console that hosts has the game (`content = "host"`, P-150): the others open the
    /// core with no content. An unknown value reads as `all`.
    pub fn host_only(&self) -> bool {
        self.content == "host"
    }

    /// The game is compared by its bytes (`game_id = "content"`).
    pub fn by_content(&self) -> bool {
        self.game_id == "content"
    }

    /// The match can begin in the running game: the core's own packets, and no RetroArch setting
    /// of the mode, which only counts from the start of RetroArch.
    pub fn in_running_game(&self) -> bool {
        self.how == "netpacket" && self.retroarch.is_empty()
    }

    /// The BIOS files of the mode missing in `bios_dir` (a console without the game needs them).
    pub fn missing_bios(&self, bios_dir: &Path) -> Vec<String> {
        self.bios.iter().filter(|f| !bios_dir.join(f).is_file()).cloned().collect()
    }

    /// The mode as an offer carries it (link.rs).
    pub fn offer(&self) -> crate::link::Mode {
        crate::link::Mode { id: self.id.clone(), max: self.max }
    }

    /// The RetroArch settings as lines of a .cfg, in key order.
    pub fn retroarch_cfg(&self) -> String {
        self.retroarch.iter().map(|(k, v)| format!("{k} = \"{v}\"\n")).collect()
    }

    /// The core options of `role` in a match, as lines of a core options file (.opt), in key
    /// order, with the server's address filled in: for the center its own address on the link
    /// (where it listens), for a member the address it reaches the center at. Empty for a mode
    /// without core options; the build validates the placeholders
    /// (`lume_tool.catalog.link_errors`), and an unknown one is left as it is.
    pub fn core_options_cfg(&self, role: LinkRole, server: std::net::Ipv4Addr) -> String {
        let digits: String = server.octets().iter().map(|o| format!("{o:03}")).collect();
        let fill = |v: &str| {
            let mut out = v.replace("{server_ip}", &server.to_string());
            for n in 1..=12 {
                out = out.replace(&format!("{{server_ip_digit_{n}}}"), &digits[n - 1..n]);
            }
            out
        };
        self.core_options
            .get(role.as_str())
            .map_or_else(String::new, |opts| opts.iter().map(|(k, v)| format!("{k} = \"{}\"\n", fill(v))).collect())
    }
}

#[derive(Debug, Clone, Deserialize)]
pub struct System {
    pub id: String,
    pub name: String,
    pub abbr: String,
    pub extensions: Vec<String>,
    pub core: Option<String>,
    #[serde(default)]
    pub core_by_arch: BTreeMap<String, String>,
    #[serde(default)]
    pub alt_cores: Vec<String>,
    #[serde(default)]
    pub emulators: Vec<Emulator>,
    /// more emulators, only on the architecture named (saturn-emulator 3.1): as `core_by_arch`,
    /// for runners that are not libretro. A system with no emulator on an architecture is not
    /// offered there ([`Catalog::retain_offered`])
    #[serde(default)]
    pub emulators_by_arch: BTreeMap<String, Vec<Emulator>>,
    /// chip -> architecture -> core: the default core of a cartridge that declares the chip
    /// (cartchip.rs); absent = none
    #[serde(default)]
    pub chip_cores: BTreeMap<String, BTreeMap<String, String>>,
    #[serde(default)]
    pub romset: Option<String>,
    /// How many folder levels below `roms/<id>/` the scan enters (0 = only the folder itself);
    /// absent = the default of 8
    #[serde(default)]
    pub scan_depth: Option<u32>,
    /// Shape of the console's screen ("4:3" for the TV consoles), used to draw pictures the
    /// core saves at its raw size (save state pictures: 160x228 on the Atari 2600); absent =
    /// square pixels, the picture keeps its own shape (handhelds, ports)
    #[serde(default)]
    pub screen_aspect: Option<String>,
    /// The factory default of the picture smoothing (picture-smoothing D5); absent = off. An
    /// invalid value refuses the catalog
    #[serde(default)]
    pub smooth: Smooth,
    /// `smooth` holds only for a game file of this many bytes or more, a smaller one starts off:
    /// the Tamagotchi (the user, 2026-12-28), whose monochrome models have ROMs of up to 640 KB
    /// and the colour ones of 4 MB or more; absent = every game
    #[serde(default)]
    pub smooth_min_size: Option<u64>,
    /// The keys of the system's keyboard or keypad: the Lume menu has the Controls line (msx-core
    /// 5.3); absent = no line. An invalid value refuses the catalog
    #[serde(default, deserialize_with = "key_map")]
    pub key_map: Option<KeyMap>,
    /// The games live by the console's clock: they do not open while it is wrong
    /// (tamagotchi-core D4); absent = no
    #[serde(default)]
    pub needs_clock: bool,
    /// X and Y are the turbo of A and B: the pad of the system has two buttons on the front (the
    /// user, 2026-12-27); absent = no
    #[serde(default)]
    pub turbo_xy: bool,
    /// The art around the picture of a handheld, `borders/<name>.png` (the user, 2026-12-28);
    /// absent or empty = none
    #[serde(default)]
    pub border: Option<String>,
    /// The pads of the original console and their button profiles (controller-profiles D1, pads.rs),
    /// the factory one first; empty = nothing to choose
    #[serde(default)]
    pub pads: Vec<Pad>,
    /// The emulator is told the factory pad and profile also when nobody chose one (the Nintendo 64,
    /// controller-profiles D4); absent = no
    #[serde(default)]
    pub pads_always: bool,
    /// emulator (a core, or a native runner) -> button or stick of the original pad -> where it is
    /// on RetroArch's pad in that emulator
    #[serde(default)]
    pub pad_wires: BTreeMap<String, BTreeMap<String, String>>,
    /// emulator -> kind of screen -> the core option of it, as `name=value` (screentype.rs); absent = no
    /// choice
    #[serde(default)]
    pub screen_type: BTreeMap<String, BTreeMap<String, String>>,
    /// the kinds of the catalog that `screen_type` names, in the order of the catalog
    #[serde(skip)]
    pub screen_types: Vec<ScreenType>,
    /// the BIOS the system takes, in the catalog's order
    #[serde(default)]
    pub bios: Vec<Bios>,
    /// BIOS files of the folder itself (neogeo.zip in roms/neogeo/): not games
    #[serde(skip)]
    pub folder_bios: Vec<String>,
}

/// A `key_map` that is there has a value: null is as wrong as an unknown one.
fn key_map<'de, D: serde::Deserializer<'de>>(d: D) -> Result<Option<KeyMap>, D::Error> {
    KeyMap::deserialize(d).map(Some)
}

/// A file's extension in lower case; empty when it has none.
fn ext_of(p: &Path) -> String {
    p.extension().map(|e| e.to_string_lossy().to_lowercase()).unwrap_or_default()
}

/// Archive extensions: never a game type of a `bios` item (lume_tool.catalog.ARCHIVES).
pub const ARCHIVES: [&str; 2] = ["zip", "7z"];

/// One `bios` item of a system: any one of its `files` satisfies it.
#[derive(Debug, Clone, PartialEq, Eq, Deserialize)]
pub struct Bios {
    pub files: Vec<String>,
    #[serde(default)]
    pub required: bool,
    /// the game types that need it (msx-core D6); empty = nothing is checked before a launch
    #[serde(default)]
    pub extensions: Vec<String>,
    /// alternative groups: the items of one set are needed together and one complete set is
    /// enough (MSX2+, MSX2 or MSX); items without a set are all needed
    #[serde(default)]
    pub set: Option<String>,
}

/// Where the BIOS files of a blueMSX folder the user already has are, under `bios/` (msx-core D5,
/// D10).
const BLUEMSX_DIRS: [&str; 2] = ["Machines/Shared Roms", "Machines/COL - ColecoVision"];

/// The folders a BIOS file counts in: `bios` itself, then the ones of blueMSX.
pub fn bios_dirs(bios: &Path) -> Vec<PathBuf> {
    std::iter::once(bios.to_path_buf()).chain(BLUEMSX_DIRS.iter().map(|d| bios.join(d))).collect()
}

/// The BIOS folders of the two cards. A core takes one folder, so one is picked at each opening
/// (second-card D17): card 1's when it has what the game asks, else card 2's when that one has,
/// else card 1's. Without a card 2 its folder is not there, and nothing is looked for.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct BiosDirs {
    pub one: PathBuf,
    pub two: PathBuf,
}

/// One card only (the tests).
impl From<PathBuf> for BiosDirs {
    fn from(one: PathBuf) -> BiosDirs {
        BiosDirs { one, two: PathBuf::new() }
    }
}

impl BiosDirs {
    /// The folders of this console.
    pub fn console() -> BiosDirs {
        let of = |card| crate::paths::Root::of(card).bios();
        BiosDirs { one: of(crate::gameid::Card::One), two: of(crate::gameid::Card::Two) }
    }

    /// The folder for the game file `game` of `system`, whatever card the game is on. Card 2's
    /// when card 1's lacks something required that it has, or has less of the optional ones: the
    /// free BIOS inside a core is no reason to leave the original on card 2 unused.
    pub fn of(&self, system: &System, game: &Path) -> &Path {
        if system.bios.is_empty() || !self.two.is_dir() {
            return &self.one;
        }
        let ext = system.game_type(game);
        let has = |dir: &Path| system.bios_there(&ext, &bios_dirs(dir));
        let two = has(&self.two);
        if two.0 && two > has(&self.one) { &self.two } else { &self.one }
    }

    /// The folder with all of `files`, in the same order; card 1's when neither has them.
    pub fn with(&self, files: &[String]) -> &Path {
        let all = |dir: &Path| files.iter().all(|f| dir.join(f).is_file());
        if !all(&self.one) && self.two.is_dir() && all(&self.two) { &self.two } else { &self.one }
    }

    /// What the game lacks in the folder of [`BiosDirs::of`] ([`System::missing_for`]). With files
    /// on both cards and neither complete, it is what the card with the most of them lacks.
    pub fn missing(&self, system: &System, game: &Path) -> Option<MissingBios> {
        let mut one = system.missing_for(game, self.of(system, game))?;
        if !self.two.is_dir() {
            return Some(one);
        }
        let there = |dir: &Path, files: &[String]| files.iter().any(|f| bios_dirs(dir).iter().any(|d| d.join(f).is_file()));
        match system.missing_for(game, &self.two) {
            Some(mut two) if two.files.len() < one.files.len() => {
                two.apart = there(&self.one, &two.files);
                Some(two)
            }
            _ => {
                one.apart = there(&self.two, &one.files);
                Some(one)
            }
        }
    }
}

/// The BIOS files a game lacks ([`System::missing_for`]); never empty.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct MissingBios {
    /// some of them are on the other card: all have to be on the same one (second-card D17)
    pub apart: bool,
    /// the game's type: the one inside an archive, or the archive's own when every type of the
    /// system lacks the same files
    pub ext: String,
    pub files: Vec<String>,
}

#[derive(Debug, Deserialize)]
struct RawCatalog {
    schema: u32,
    systems: Vec<System>,
    cores: BTreeMap<String, Core>,
    #[serde(default)]
    runner_links: BTreeMap<String, Vec<LinkMode>>,
    #[serde(default)]
    screen_types: Vec<ScreenType>,
}

#[derive(Debug, Clone)]
pub struct Catalog {
    pub systems: Vec<System>,
    pub cores: BTreeMap<String, Core>,
    /// the link modes of native runners by runner id (lume-link 13.2, `how = "game"`: the game
    /// plays over the network itself); in a match the runner id stands for the core
    pub runner_links: BTreeMap<String, Vec<LinkMode>>,
    /// ids of the systems [`Catalog::retain_offered`] took out of `systems`
    pub not_offered: Vec<String>,
}

/// One console of a systems.d file: only what is written there counts.
#[derive(Debug, Deserialize)]
#[serde(deny_unknown_fields)]
struct CardSystem {
    id: String,
    name: Option<String>,
    abbr: Option<String>,
    extensions: Option<Vec<String>>,
    #[serde(default)]
    emulators: Vec<Emulator>,
    scan_depth: Option<u32>,
    screen_aspect: Option<String>,
    smooth: Option<Smooth>,
    needs_clock: Option<bool>,
    turbo_xy: Option<bool>,
    border: Option<String>,
    bios: Option<Vec<Bios>>,
}

#[derive(Debug, Deserialize)]
#[serde(deny_unknown_fields)]
struct CardFile {
    #[serde(default)]
    system: Vec<CardSystem>,
}

fn valid_system_id(id: &str) -> bool {
    !id.is_empty() && id.chars().all(|c| c.is_ascii_lowercase() || c.is_ascii_digit())
}

impl System {
    /// Default scan depth below `roms/<id>/`.
    pub const DEFAULT_SCAN_DEPTH: u32 = 8;

    /// Folder levels the indexer enters below the system folder.
    pub fn max_scan_depth(&self) -> u32 {
        self.scan_depth.unwrap_or(Self::DEFAULT_SCAN_DEPTH)
    }

    /// The factory smoothing of a game whose file has `size` bytes (see `smooth_min_size`).
    pub fn smooth_for(&self, size: Option<u64>) -> Smooth {
        match (self.smooth_min_size, size) {
            (Some(min), Some(size)) if size < min => Smooth::Off,
            _ => self.smooth,
        }
    }

    /// The screen shape as (width, height), when the catalog gives a valid "W:H" (both from
    /// 1 to 100); `None` = square pixels.
    pub fn screen_aspect(&self) -> Option<(u32, u32)> {
        let (w, h) = self.screen_aspect.as_deref()?.split_once(':')?;
        let (w, h): (u32, u32) = (w.parse().ok()?, h.parse().ok()?);
        ((1..=100).contains(&w) && (1..=100).contains(&h)).then_some((w, h))
    }

    /// The BIOS files a game of type `ext` lacks in all of `bios_dirs` (msx-core D6); an empty
    /// list = it can open. Only required items that name `ext` count. With alternative sets and
    /// none complete, the files of the first set (the preferred one) are listed.
    ///
    /// `None` for an archive (`ARCHIVES`): it is not a game type and says nothing about the
    /// BIOS; ask again with the extension of the game inside it.
    pub fn missing_bios(&self, ext: &str, bios_dirs: &[PathBuf]) -> Option<Vec<String>> {
        let ext = ext.to_lowercase();
        if ARCHIVES.contains(&ext.as_str()) {
            return None;
        }
        let needed: Vec<&Bios> = self.bios.iter().filter(|b| b.required && b.extensions.iter().any(|e| *e == ext)).collect();
        let missing = |set: Option<&str>| -> Vec<String> {
            needed
                .iter()
                .filter(|b| b.set.as_deref() == set)
                .filter(|b| !b.files.iter().any(|f| bios_dirs.iter().any(|d| d.join(f).is_file())))
                // any one of the files would do: name the first
                .filter_map(|b| b.files.first().cloned())
                .collect()
        };
        let mut out = missing(None);
        let sets: Vec<&str> = needed.iter().filter_map(|b| b.set.as_deref()).collect();
        if let Some(first) = sets.first() {
            if sets.iter().all(|s| !missing(Some(s)).is_empty()) {
                out.extend(missing(Some(first)));
            }
        }
        Some(out)
    }

    /// What the game file `game` lacks to open (msx-core D6, D10), with the card's BIOS folder
    /// `bios`; `None` = it can open, or nothing is known about it.
    ///
    /// Asked once per launch. A system whose BIOS items name no game type answers without touching
    /// the card. When every type of the system lacks the same files (or none), that is the answer
    /// for an archive too; only when it depends on the type are the names inside a `.zip` read
    /// ([`crate::zipnames`]): the first game of the system by name counts. The names inside a `.7z`
    /// are not read: such a game opens unchecked.
    pub fn missing_for(&self, game: &Path, bios: &Path) -> Option<MissingBios> {
        if self.bios.iter().all(|b| b.extensions.is_empty()) {
            return None;
        }
        let dirs = bios_dirs(bios);
        let found = |ext: String, files: Vec<String>| (!files.is_empty()).then_some(MissingBios { apart: false, ext, files });
        let ext = ext_of(game);
        if let Some(files) = self.missing_bios(&ext, &dirs) {
            return found(ext, files);
        }
        let mut types: Vec<(&String, Vec<String>)> = self.extensions.iter().filter_map(|e| Some((e, self.missing_bios(e, &dirs)?))).collect();
        if types.windows(2).all(|w| w[0].1 == w[1].1) {
            return found(ext, types.pop()?.1);
        }
        let inside = self.type_in_zip(game)?;
        let at = types.iter().position(|(t, _)| **t == inside)?;
        found(inside, types.swap_remove(at).1)
    }

    /// The type of the game inside a `.zip`; None when it has none, or for another file.
    fn type_in_zip(&self, game: &Path) -> Option<String> {
        if ext_of(game) != "zip" {
            return None;
        }
        // RetroArch sorts the games it knows by their whole name, ignoring ASCII case, and opens
        // the first one (content_file_get_path, tasks/task_content.c)
        let game_of = |n: &String| Some((n.to_ascii_lowercase(), ext_of(Path::new(n)))).filter(|(_, e)| !ARCHIVES.contains(&e.as_str()) && self.extensions.contains(e));
        crate::zipnames::list(game)?.iter().filter_map(game_of).min().map(|(_, e)| e)
    }

    /// The type of `game` for its BIOS: the one inside a `.zip` when the items tell the types
    /// apart, else the file's own.
    fn game_type(&self, game: &Path) -> String {
        let named = self.bios.iter().any(|b| !b.extensions.is_empty());
        named.then(|| self.type_in_zip(game)).flatten().unwrap_or_else(|| ext_of(game))
    }

    /// What `dirs` have for a game of type `ext`: whether all that it requires is there, and how
    /// many of the system's items, optional ones included. The alternative sets are one item, for
    /// a type they do not name too: an MSX cartridge opens with the free BIOS, but the original
    /// comes first.
    fn bios_there(&self, ext: &str, dirs: &[PathBuf]) -> (bool, usize) {
        let has = |b: &Bios| b.files.iter().any(|f| dirs.iter().any(|d| d.join(f).is_file()));
        let names = |b: &Bios, ext: &str| b.extensions.iter().any(|e| e == ext);
        let (sets, alone): (Vec<&Bios>, Vec<&Bios>) = self.bios.iter().partition(|b| b.set.is_some());
        let mut all = alone.iter().all(|b| has(b) || !b.required || !(b.extensions.is_empty() || names(b, ext)));
        let mut n = alone.iter().filter(|b| has(b)).count();
        if !sets.is_empty() {
            let named = sets.iter().any(|b| names(b, ext));
            let types: Vec<&str> = if named { vec![ext] } else { sets.iter().flat_map(|b| &b.extensions).map(String::as_str).collect() };
            let whole = |set: &Option<String>, ext: &str| {
                let mut items = sets.iter().filter(|b| b.set == *set && names(b, ext)).peekable();
                items.peek().is_some() && items.all(|b| has(b))
            };
            let there = sets.iter().any(|b| types.iter().any(|t| whole(&b.set, t)));
            all &= there || !named;
            n += there as usize;
        }
        (all, n)
    }

    /// Default libretro core on `arch`.
    pub fn default_core(&self, arch: &str) -> Option<&str> {
        self.core_by_arch.get(arch).or(self.core.as_ref()).map(String::as_str)
    }

    /// This system with `core` as its default on `arch`; the emulators it offers are the same.
    pub fn with_core(&self, arch: &str, core: &str) -> System {
        let mut own = self.clone();
        // a core of `core_by_arch` that is nowhere else in the lists stays offered
        if let Some(old) = own.core_by_arch.insert(arch.into(), core.into()) {
            if own.core.as_ref() != Some(&old) && !own.alt_cores.contains(&old) {
                own.alt_cores.insert(0, old);
            }
        }
        own
    }

    /// Ordered emulators on `arch`; the first one is the default.
    pub fn emulators(&self, arch: &str) -> Vec<Emulator> {
        let mut out: Vec<Emulator> = Vec::new();
        if let Some(default) = self.default_core(arch) {
            let cores = std::iter::once(default)
                .chain(self.core.as_deref())
                .chain(self.alt_cores.iter().map(String::as_str));
            for core in cores {
                let e = Emulator::libretro(core);
                if !out.contains(&e) {
                    out.push(e);
                }
            }
        }
        for e in self.emulators.iter().chain(self.emulators_by_arch.get(arch).into_iter().flatten()) {
            if !out.contains(e) {
                out.push(e.clone());
            }
        }
        out
    }

    /// Whether a file name is a game of this system (extension in the catalog, not a BIOS of
    /// the folder, not hidden).
    pub fn accepts(&self, file_name: &str) -> bool {
        if file_name.starts_with('.') {
            return false;
        }
        let lower = file_name.to_lowercase();
        if self.folder_bios.contains(&lower) {
            return false;
        }
        match lower.rsplit_once('.') {
            Some((_, ext)) => self.extensions.iter().any(|e| *e == ext),
            None => false,
        }
    }
}

impl System {
    fn empty(id: &str) -> System {
        System {
            id: id.into(),
            name: String::new(),
            abbr: String::new(),
            extensions: Vec::new(),
            core: None,
            core_by_arch: BTreeMap::new(),
            alt_cores: Vec::new(),
            emulators: Vec::new(),
            emulators_by_arch: BTreeMap::new(),
            chip_cores: BTreeMap::new(),
            romset: None,
            scan_depth: None,
            screen_aspect: None,
            smooth: Smooth::Off,
            smooth_min_size: None,
            key_map: None,
            needs_clock: false,
            turbo_xy: false,
            border: None,
            pads: Vec::new(),
            pads_always: false,
            pad_wires: BTreeMap::new(),
            screen_type: BTreeMap::new(),
            screen_types: Vec::new(),
            bios: Vec::new(),
            folder_bios: Vec::new(),
        }
    }

    /// What a systems.d file says of this system: emulators and extensions are added to the ones
    /// there, any other field takes the place of the image's.
    fn take_card(&mut self, cs: CardSystem) -> Result<(), String> {
        let bad = |what: &str| Err(format!("{}: {what}", cs.id));
        if let Some(name) = cs.name {
            if name.trim().is_empty() {
                return bad("name must not be empty");
            }
            if self.abbr.is_empty() {
                self.abbr = name.chars().take(5).collect::<String>().to_uppercase();
            }
            self.name = name;
        }
        if let Some(abbr) = cs.abbr {
            if abbr.is_empty() || abbr.chars().count() > 5 {
                return bad("abbr must be 1 to 5 characters");
            }
            self.abbr = abbr;
        }
        if let Some(extensions) = cs.extensions {
            if extensions.is_empty()
                || extensions.iter().any(|e| e.is_empty() || !e.chars().all(|c| c.is_ascii_lowercase() || c.is_ascii_digit()))
            {
                return bad("extensions must be lowercase, without a dot");
            }
            for e in extensions {
                if !self.extensions.contains(&e) {
                    self.extensions.push(e);
                }
            }
        }
        for e in cs.emulators {
            if !self.emulators.contains(&e) {
                self.emulators.push(e);
            }
        }
        if let Some(depth) = cs.scan_depth {
            if depth > 8 {
                return bad("scan_depth must be 0 to 8");
            }
            self.scan_depth = Some(depth);
        }
        if let Some(aspect) = cs.screen_aspect {
            let side = |v: &str| v.parse::<u32>().is_ok_and(|n| (1..=999).contains(&n));
            if !aspect.split_once(':').is_some_and(|(w, h)| side(w) && side(h)) {
                return bad("screen_aspect must be like \"4:3\"");
            }
            self.screen_aspect = Some(aspect);
        }
        if let Some(bios) = cs.bios {
            if bios.iter().any(|b| b.files.is_empty() || b.files.iter().any(|f| f.is_empty() || f.contains('/'))) {
                return bad("bios files must be file names");
            }
            self.folder_bios = folder_bios(&bios);
            self.bios = bios;
        }
        if let Some(smooth) = cs.smooth {
            // the card's own choice holds for every game
            (self.smooth, self.smooth_min_size) = (smooth, None);
        }
        self.needs_clock = cs.needs_clock.unwrap_or(self.needs_clock);
        self.turbo_xy = cs.turbo_xy.unwrap_or(self.turbo_xy);
        if let Some(border) = cs.border {
            if !border.chars().all(|c| c.is_ascii_lowercase() || c.is_ascii_digit()) {
                return bad("border must be the name of an art, or empty for none");
            }
            self.border = Some(border).filter(|b| !b.is_empty());
        }
        Ok(())
    }
}

/// BIOS listed for a system and found in its own folder (neogeo.zip).
fn folder_bios(bios: &[Bios]) -> Vec<String> {
    bios.iter().flat_map(|b| b.files.iter()).filter(|f| f.ends_with(".zip")).map(|f| f.to_lowercase()).collect()
}

impl Catalog {
    pub fn parse(text: &str) -> Result<Catalog, String> {
        let raw: RawCatalog = serde_json::from_str(text).map_err(|e| e.to_string())?;
        if raw.schema != 3 {
            return Err(format!("catalog schema {} (expected 3)", raw.schema));
        }
        let screens = raw.screen_types;
        let systems = raw
            .systems
            .into_iter()
            .map(|mut s| {
                s.folder_bios = folder_bios(&s.bios);
                s.screen_types = screens.iter().filter(|t| s.screen_type.values().any(|o| o.contains_key(&t.id))).cloned().collect();
                s
            })
            .collect();
        Ok(Catalog { systems, cores: raw.cores, runner_links: raw.runner_links, not_offered: Vec::new() })
    }

    pub fn load(path: &Path) -> Result<Catalog, String> {
        let text = std::fs::read_to_string(path).map_err(|e| format!("{}: {e}", path.display()))?;
        Catalog::parse(&text)
    }

    /// Takes out the systems with no emulator on `arch` (saturn-emulator 3.1): the console
    /// does not index them, so the launcher does not show them even with games in the folder.
    /// The folder is still created at boot.
    pub fn retain_offered(&mut self, arch: &str) {
        let (offered, hidden): (Vec<System>, Vec<System>) = std::mem::take(&mut self.systems).into_iter().partition(|s| !s.emulators(arch).is_empty());
        self.systems = offered;
        self.not_offered = hidden.into_iter().map(|s| s.id).collect();
    }

    pub fn system(&self, id: &str) -> Option<&System> {
        self.systems.iter().find(|s| s.id == id)
    }

    /// The link modes of `core` for `system`, the preferred first; empty = no link. `core` is the
    /// link key: a libretro core, or the id of a native runner with `runner_links` (13.2).
    pub fn link_modes(&self, system: &str, core: &str) -> Vec<&LinkMode> {
        let modes = match self.cores.get(core) {
            Some(c) => &c.link,
            None => match self.runner_links.get(core) {
                Some(m) => m,
                None => return Vec::new(),
            },
        };
        modes.iter().filter(|m| m.serves(system)).collect()
    }

    /// The key a match of `e` goes by (13.2): its core for a libretro emulator, the runner's id
    /// for a native runner with link modes in `runner_links`; None for a native runner without.
    pub fn link_key(&self, e: &Emulator) -> Option<String> {
        match &e.core {
            Some(c) => Some(c.clone()),
            None => self.runner_links.contains_key(&e.runner).then(|| e.runner.clone()),
        }
    }

    /// Path of a libretro core: the file of the catalog entry, or `<core>_libretro.so` for a
    /// core cited only by the card.
    pub fn core_path(&self, cores_dir: &Path, core: &str) -> PathBuf {
        match self.cores.get(core) {
            Some(c) => cores_dir.join(&c.file),
            None => cores_dir.join(format!("{core}_libretro.so")),
        }
    }

    fn check_card_emulators(
        &self,
        emulators: &[Emulator],
        runners: &BTreeMap<String, Runner>,
    ) -> Result<(), String> {
        for e in emulators {
            let Some(r) = runners.get(&e.runner) else {
                return Err(format!("runner {} is not installed", e.runner));
            };
            match (r.kind, &e.core) {
                (Kind::Libretro, None) => {
                    return Err(format!("libretro runner {} needs a core", e.runner))
                }
                (Kind::Native, Some(_)) => {
                    return Err(format!("runner {} is not libretro and takes no core", e.runner))
                }
                _ => {}
            }
        }
        Ok(())
    }

    /// Applies one systems.d file; on error nothing of the file is applied.
    pub fn apply_card_text(
        &mut self,
        text: &str,
        runners: &BTreeMap<String, Runner>,
    ) -> Result<(), String> {
        let file: CardFile = toml::from_str(text).map_err(|e| e.message().to_string())?;
        let mut next = self.clone();
        for cs in file.system {
            if !valid_system_id(&cs.id) {
                return Err(format!("system id {:?} must be [a-z0-9]+", cs.id));
            }
            next.check_card_emulators(&cs.emulators, runners)?;
            let at = match next.systems.iter().position(|s| s.id == cs.id) {
                Some(at) => at,
                None => {
                    if cs.name.is_none() || cs.extensions.is_none() {
                        return Err(format!("{}: a new system needs name and extensions", cs.id));
                    }
                    if cs.emulators.is_empty() {
                        return Err(format!("{}: a new system needs emulators", cs.id));
                    }
                    next.systems.push(System::empty(&cs.id));
                    next.systems.len() - 1
                }
            };
            next.systems[at].take_card(cs)?;
        }
        *self = next;
        Ok(())
    }

    /// Applies every `*.toml` of a systems.d folder, in name order. Returns the refused files.
    pub fn apply_card_dir(
        &mut self,
        dir: &Path,
        runners: &BTreeMap<String, Runner>,
    ) -> Vec<(PathBuf, String)> {
        let mut errors = Vec::new();
        let Ok(entries) = std::fs::read_dir(dir) else { return errors };
        let mut files: Vec<PathBuf> = entries
            .filter_map(|e| e.ok().map(|e| e.path()))
            .filter(|p| p.extension().is_some_and(|x| x == "toml"))
            .collect();
        files.sort();
        for f in files {
            let r = std::fs::read_to_string(&f)
                .map_err(|e| e.to_string())
                .and_then(|t| self.apply_card_text(&t, runners));
            if let Err(e) = r {
                errors.push((f, e));
            }
        }
        errors
    }
}

/// The catalog of the image with the runners and systems of the card, logging every refused
/// file. This is what the indexer and the interface use.
pub struct Loaded {
    pub catalog: Catalog,
    pub runners: BTreeMap<String, Runner>,
}

pub fn load_all(prog: &str, check_exec: bool) -> Result<Loaded, String> {
    let mut catalog = Catalog::load(&crate::paths::catalog())?;
    let card = crate::paths::card();
    let (runners, errors) = crate::runner::load(
        &[crate::paths::share().join("runners.d"), card.join("runners.d")],
        check_exec,
    );
    for e in errors {
        crate::log::line(prog, &e.to_string());
    }
    for (file, e) in catalog.apply_card_dir(&card.join("systems.d"), &runners) {
        crate::log::line(prog, &format!("systems file {} refused: {e}", file.display()));
    }
    // after the card: a card that gives a hidden system an emulator of its own shows it
    catalog.retain_offered(&crate::paths::arch());
    Ok(Loaded { catalog, runners })
}

#[cfg(test)]
mod tests {
    use super::*;

    fn image_catalog() -> Catalog {
        Catalog::load(&crate::testdir::repo_catalog()).unwrap()
    }

    fn image_runners() -> BTreeMap<String, Runner> {
        let dir = Path::new(env!("CARGO_MANIFEST_DIR"))
            .join("../../aports/lume-games/files/usr/share/lume/runners.d");
        let (runners, errors) = crate::runner::load(&[dir], false);
        assert!(errors.is_empty(), "{errors:?}");
        runners
    }

    #[test]
    fn screen_aspect_of_tv_consoles_and_handhelds() {
        let cat = image_catalog();
        assert_eq!(cat.system("atari2600").unwrap().screen_aspect(), Some((4, 3)));
        assert_eq!(cat.system("snes").unwrap().screen_aspect(), Some((4, 3)));
        assert_eq!(cat.system("gba").unwrap().screen_aspect(), None);
        assert_eq!(cat.system("arcade").unwrap().screen_aspect(), None);
        let mut s = cat.system("nes").unwrap().clone();
        for bad in ["4x3", "0:3", "4:", "200:1"] {
            s.screen_aspect = Some(bad.into());
            assert_eq!(s.screen_aspect(), None, "{bad}");
        }
    }

    #[test]
    fn smoothing_of_the_tamagotchi_only_in_colour() {
        let cat = image_catalog();
        let tama = cat.system("tamagotchi").unwrap();
        for (size, want) in [(12_288, Smooth::Off), (655_360, Smooth::Off), (4 << 20, Smooth::Soft), (16 << 20, Smooth::Soft)] {
            assert_eq!(tama.smooth_for(Some(size)), want, "{size}");
        }
        // a file that cannot be read keeps the value of the system, as every other system
        assert_eq!(tama.smooth_for(None), Smooth::Soft);
        assert_eq!(cat.system("gb").unwrap().smooth_for(Some(1)), Smooth::Soft);
        assert_eq!(cat.system("atari2600").unwrap().smooth_for(Some(1 << 30)), Smooth::Off);
    }

    #[test]
    fn smoothing_defaults_of_the_systems() {
        let cat = image_catalog();
        for s in &cat.systems {
            let want = match s.id.as_str() {
                // the Atari by the user's choice (2026-12-28), the others are not RetroArch's
                "atari2600" | "psp" | "love" | "ports" => Smooth::Off,
                _ => Smooth::Soft,
            };
            assert_eq!(s.smooth, want, "{}", s.id);
        }
    }

    #[test]
    fn only_the_bluemsx_systems_have_a_map_of_keys() {
        for s in &image_catalog().systems {
            let want = match s.id.as_str() {
                "msx" | "msx2" => Some(KeyMap::Msx),
                "colecovision" => Some(KeyMap::ColecoVision),
                _ => None,
            };
            assert_eq!(s.key_map, want, "{}", s.id);
        }
        let catalog = |value: &str| {
            Catalog::parse(&format!(
                r#"{{"schema": 3, "cores": {{}}, "systems": [{{"id": "a", "name": "A", "abbr": "A", "extensions": ["a"], "core": null, "key_map": {value}}}]}}"#
            ))
        };
        assert_eq!(catalog("\"msx\"").unwrap().systems[0].key_map, Some(KeyMap::Msx));
        for bad in ["\"MSX\"", "\"zx\"", "true", "null"] {
            assert!(catalog(bad).is_err(), "{bad}");
        }
    }

    #[test]
    fn smoothing_field_valid_absent_and_invalid() {
        let catalog = |field: &str| {
            Catalog::parse(&format!(
                r#"{{"schema": 3, "cores": {{}}, "systems": [{{"id": "a", "name": "A", "abbr": "A", "extensions": ["a"], "core": null{field}}}]}}"#
            ))
        };
        assert_eq!(catalog("").unwrap().systems[0].smooth, Smooth::Off);
        for v in Smooth::ALL {
            let cat = catalog(&format!(r#", "smooth": "{}""#, v.as_str())).unwrap();
            assert_eq!(cat.systems[0].smooth, v);
            assert_eq!(Smooth::parse(v.as_str()), Some(v));
        }
        for bad in [r#", "smooth": "blurry""#, r#", "smooth": "Soft""#, r#", "smooth": "sharp""#, r#", "smooth": true"#, r#", "smooth": null"#] {
            assert!(catalog(bad).is_err(), "{bad}");
        }
        assert_eq!(Smooth::parse("blurry"), None);
    }

    #[test]
    fn image_catalog_matches_python_rules() {
        let cat = image_catalog();
        let nes = cat.system("nes").unwrap();
        // one core per system outside the arcade (the user, 2026-12-21)
        assert_eq!(nes.emulators("x86_64"), vec![Emulator::libretro("fceumm_lume")]);
        let scd = cat.system("segacd").unwrap();
        // same core on both consoles (2026-11-19): genesis_plus_gx (its CPU-flag build since
        // game-experience-tuning 11.5), no alternative
        assert_eq!(scd.emulators("armv7"), vec![Emulator::libretro("genesis_plus_gx_lume")]);
        assert_eq!(scd.emulators("aarch64"), vec![Emulator::libretro("genesis_plus_gx_lume")]);
        // the arcade keeps its alternatives: some boards open on one core only
        assert!(cat.system("neogeo").unwrap().emulators("armv7").len() > 1);
        for s in &cat.systems {
            if !["arcade", "cps1", "cps2", "cps3", "neogeo"].contains(&s.id.as_str()) {
                assert!(s.alt_cores.is_empty(), "{}", s.id);
            }
        }
        let love = cat.system("love").unwrap();
        assert_eq!(love.emulators("armv7"), vec![Emulator { runner: "love".into(), core: None }]);
        // every runner cited by the image exists
        let runners = image_runners();
        for s in &cat.systems {
            for e in s.emulators("aarch64") {
                assert!(runners.contains_key(&e.runner), "{} {}", s.id, e.runner);
            }
        }
    }

    #[test]
    fn two_pad_systems_link_by_input_sync() {
        let cat = image_catalog();
        // (system, core, same CPU architecture only, minimum input latency in frames);
        // genesis_plus_gx_lume writes the same state on 32 and 64 bits since lume-link 11.7
        for (system, core, same_arch, min) in [
            ("nes", "fceumm_lume", false, "1"),
            ("snes", "snes9x2005_plus_lume", false, "1"),
            ("mastersystem", "genesis_plus_gx_lume", false, "1"),
            ("megadrive", "genesis_plus_gx_lume", false, "1"),
            ("sg1000", "genesis_plus_gx_lume", false, "1"),
            ("pcengine", "mednafen_pce_fast", false, "1"),
            ("pcenginecd", "mednafen_pce_fast", false, "1"),
            ("atari2600", "stella_lume", false, "1"),
            ("arcade", "fbneo", false, "2"),
            ("cps3", "fbneo", false, "2"),
            ("neogeo", "fbneo_pgo_lume", false, "2"),
        ] {
            let modes = cat.link_modes(system, core);
            assert_eq!(modes.len(), 1, "{system} {core}");
            let m = modes[0];
            assert_eq!(m.how, "input");
            assert_eq!(m.same[..2], ["core_version".to_string(), "game".into()], "{system} {core}");
            assert_eq!(m.same_arch(), same_arch, "{system} {core}");
            assert_eq!(m.offer(), crate::link::Mode { id: "pads".into(), max: 2 });
            let cfg = m.retroarch_cfg();
            assert!(cfg.contains("run_ahead_enabled = \"false\"\n"), "{cfg}");
            assert!(cfg.contains("netplay_input_latency_frames_range = \"2\"\n"), "{cfg}");
            assert!(cfg.contains(&format!("netplay_input_latency_frames_min = \"{min}\"\n")), "{cfg}");
        }
        // paused (lume-link 11.11): the mode stays in the catalog, no system offers it
        for (system, core) in [("segacd", "genesis_plus_gx_lume"), ("psx", "pcsx_rearmed_lume")] {
            assert!(cat.link_modes(system, core).is_empty(), "{system}");
            assert!(cat.cores[core].link.iter().any(|m| m.paused.iter().any(|s| s == system)), "{system}");
        }
        // the 32X came back (11.12: picodrive's patch 0002 and its profile), between any two
        // consoles since 11.6 (2026-12-23)
        let x32 = cat.link_modes("sega32x", "picodrive_lume");
        assert_eq!(x32.len(), 1);
        assert!(!x32[0].same_arch());
        // LÖVE (13.2): the runner's own mode, the game plays over the network itself
        let love = cat.link_modes("love", "love");
        assert_eq!(love.len(), 1);
        assert_eq!((love[0].how.as_str(), love[0].max), ("game", 4));
        let e = Emulator { runner: "love".into(), core: None };
        assert_eq!(cat.link_key(&e).as_deref(), Some("love"));
        assert_eq!(cat.link_key(&Emulator { runner: "sh".into(), core: None }), None);
        assert_eq!(cat.link_key(&Emulator::libretro("fceumm_lume")).as_deref(), Some("fceumm_lume"));
        // same core, a system without a second pad; a core only the card names; the arcade
        // default refused by RetroArch's netplay. GBA links by the gpsp cable (netpacket)
        assert!(cat.link_modes("gamegear", "genesis_plus_gx_lume").is_empty());
        assert_eq!(cat.link_modes("gba", "gpsp_lume").len(), 2);
        // N64: the input lockstep of parallel_n64_lume over the netpacket, up to 4 consoles
        let n64 = cat.link_modes("n64", "parallel_n64_lume");
        assert_eq!(n64.len(), 1);
        assert_eq!(n64[0].how, "netpacket");
        assert_eq!(n64[0].same[..2], ["core_version".to_string(), "game".into()]);
        assert_eq!(n64[0].offer(), crate::link::Mode { id: "pads".into(), max: 4 });
        assert!(n64[0].retroarch_cfg().is_empty());
        assert!(cat.link_modes("snes", "snes9x").is_empty());
        // a core that left the image has no mode (a card file may still name it)
        assert!(cat.link_modes("megadrive", "picodrive").is_empty());
        assert!(cat.link_modes("nes", "nestopia").is_empty());
        assert!(!cat.link_modes("arcade", "fbalpha2012_lume").is_empty());
        assert!(cat.link_modes("arcade", "mame2003_plus").is_empty());
        assert!(cat.link_modes("doom", "prboom_lto_lume").is_empty());
    }

    #[test]
    fn the_new_matches_are_offered_with_their_mode() {
        // neogeo-pocket-core 4.4: on since 2026-12-26 (the user)
        let cat = image_catalog();
        let all = [("ngp", "mednafen_ngp_lto_lume"), ("ngpc", "mednafen_ngp_lto_lume"), ("wonderswan", "mednafen_wswan_lume"), ("msx", "bluemsx_lto_lume"), ("msx2", "bluemsx_lto_lume"), ("colecovision", "bluemsx_lto_lume")];
        for (system, core) in all {
            let modes = cat.link_modes(system, core);
            assert_eq!(modes.len(), 1, "{system}");
            let (m, msx) = (modes[0], core.starts_with("bluemsx"));
            assert_eq!((m.id.as_str(), m.max, m.how.as_str()), (if msx { "pads" } else { "cable" }, 2, "netpacket"), "{system}");
            // the cables begin in the running game; the MSX match has settings of RetroArch
            assert_eq!(m.in_running_game(), !msx, "{system}");
            assert_eq!((m.by_content(), m.bios_same.contains_key(system), !m.options_same.is_empty()), (msx, msx, msx), "{system}");
        }
        assert_eq!(cat.link_modes("ngp", all[0].1), cat.link_modes("ngpc", all[1].1), "one cable for both");
        for key in ["savestate_auto_save", "run_ahead_enabled", "preemptive_frames_enable"] {
            assert_eq!(cat.link_modes("msx", "bluemsx_lto_lume")[0].retroarch.get(key).map(String::as_str), Some("false"), "{key}");
        }
    }

    #[test]
    fn gb_and_gbc_link_by_the_gambatte_cable() {
        let cat = image_catalog();
        for system in ["gb", "gbc"] {
            let s = cat.system(system).unwrap();
            assert_eq!(s.emulators("armv7"), vec![Emulator::libretro("gambatte_lume")]);
            assert_eq!(s.emulators("aarch64"), vec![Emulator::libretro("gambatte_lume")]);
            let modes = cat.link_modes(system, "gambatte_lume");
            assert_eq!(modes.len(), 1, "{system}");
            let m = modes[0];
            assert_eq!((m.how.as_str(), m.same.as_slice()), ("core_options", ["core_version".to_string()].as_slice()));
            assert_eq!(m.offer(), crate::link::Mode { id: "cable".into(), max: 2 });
            assert!(m.retroarch_cfg().is_empty());
        }
        let m = cat.link_modes("gb", "gambatte_lume")[0];
        let center = m.core_options_cfg(LinkRole::Center, "10.55.8.213".parse().unwrap());
        let member = m.core_options_cfg(LinkRole::Member, "10.55.8.214".parse().unwrap());
        assert!(center.contains("gambatte_gb_link_mode = \"Network Server\"\n"), "{center}");
        assert!(member.contains("gambatte_gb_link_mode = \"Network Client\"\n"), "{member}");
        assert!(center.contains("gambatte_gb_link_network_port = \"56400\"\n"));
        // 010.055.008.213 in 12 one-digit options
        let digits = |cfg: &str| -> String {
            (1..=12)
                .map(|n| {
                    let key = format!("gambatte_gb_link_network_server_ip_{n} = \"");
                    let at = cfg.find(&key).unwrap() + key.len();
                    cfg[at..at + 1].to_string()
                })
                .collect()
        };
        assert_eq!(digits(&center), "010055008213");
        assert_eq!(digits(&member), "010055008214");
        assert_eq!(center.lines().count(), 14);
        assert!(!center.contains('{') && !member.contains('{'));
    }

    #[test]
    fn the_gba_single_pak_mode_needs_the_game_on_the_host_only() {
        let cat = image_catalog();
        let modes = cat.link_modes("gba", "gpsp_lume");
        // the cable of every console's own game first, then the single-pak start (P-150)
        assert_eq!(modes.iter().map(|m| m.id.as_str()).collect::<Vec<_>>(), ["cable", "single-pak"]);
        assert!(!modes[0].host_only() && modes[0].bios.is_empty());
        let m = modes[1];
        assert!(m.host_only());
        assert_eq!((m.how.as_str(), m.max, m.same.as_slice()), ("netpacket", 4, ["core_version".to_string()].as_slice()));
        assert_eq!(m.bios, ["gba_bios.bin"]);
        let d = crate::testdir::TestDir::create("lume-catalog-bios");
        assert_eq!(m.missing_bios(&d), ["gba_bios.bin"]);
        std::fs::write(d.join("gba_bios.bin"), [0u8; 16]).unwrap();
        assert!(m.missing_bios(&d).is_empty());
        let _ = std::fs::remove_dir_all(&d);
        // no other mode of the image is a single-pak one
        for (core, c) in &cat.cores {
            for l in &c.link {
                assert_eq!(l.host_only(), core == "gpsp_lume" && l.id == "single-pak", "{core} {}", l.id);
            }
        }
    }

    #[test]
    fn a_mode_without_core_options_has_none() {
        let cat = image_catalog();
        let m = cat.link_modes("nes", "fceumm_lume")[0];
        assert!(m.core_options.is_empty());
        assert_eq!(m.core_options_cfg(LinkRole::Center, std::net::Ipv4Addr::LOCALHOST), "");
    }

    #[test]
    fn a_core_without_link_reads_as_before() {
        let text = r#"{"schema":3,"systems":[],"cores":{"a":{"package":"p","file":"a_libretro.so"},
            "b":{"package":"q","file":"b_libretro.so","link":[{"id":"cable","max":4,"how":"netpacket","same":["core_version"]}]}}}"#;
        let cat = Catalog::parse(text).unwrap();
        assert!(cat.cores["a"].link.is_empty());
        let m = &cat.link_modes("gba", "b")[0];
        assert!(m.serves("anything") && m.retroarch_cfg().is_empty());
    }

    #[test]
    fn accepts_extensions_and_skips_folder_bios() {
        let cat = image_catalog();
        let neo = cat.system("neogeo").unwrap();
        assert!(neo.accepts("mslug.zip"));
        assert!(!neo.accepts("NEOGEO.ZIP"));
        let nes = cat.system("nes").unwrap();
        assert!(nes.accepts("Game (U).NES"));
        assert!(!nes.accepts("notes.txt"));
        assert!(!nes.accepts("._Game.nes"));
        assert!(!nes.accepts("noext"));
    }

    #[test]
    fn msx_and_msx2_are_two_systems_on_the_bluemsx_core() {
        let cat = image_catalog();
        for (id, name, cart, other) in [("msx", "MSX", "mx1", "mx2"), ("msx2", "MSX2", "mx2", "mx1")] {
            let s = cat.system(id).unwrap();
            assert_eq!((s.name.as_str(), s.abbr.as_str()), (name, name));
            assert_eq!(s.extensions, ["rom", cart, "dsk", "cas", "m3u", "zip", "7z"]);
            assert!(!s.accepts(&format!("game.{other}")));
            for arch in ["armv7", "aarch64"] {
                assert_eq!(s.emulators(arch), vec![Emulator::libretro("bluemsx_lto_lume")]);
            }
            assert!(s.accepts("Game.DSK") && s.accepts("game.rom") && s.accepts("game.zip") && s.accepts("game.7z"));
            assert!(s.folder_bios.is_empty());
        }
        // a disk of the MSX2 does not run on the BIOS of the first MSX
        let d = crate::testdir::TestDir::create("lume-catalog-msx2-bios");
        for f in ["MSX.rom", "PHILIPSDISK.rom"] {
            std::fs::write(d.join(f), b"x").unwrap();
        }
        let dirs = [d.to_path_buf()];
        assert_eq!(cat.system("msx").unwrap().missing_bios("dsk", &dirs), Some(vec![]));
        assert_eq!(cat.system("msx2").unwrap().missing_bios("dsk", &dirs).unwrap().len(), 3);
        assert_eq!(cat.system("msx2").unwrap().missing_bios("rom", &dirs), Some(vec![]));
    }

    #[test]
    fn msx_disk_and_tape_need_one_complete_original_bios() {
        let cat = image_catalog();
        let msx = cat.system("msx").unwrap();
        let d = crate::testdir::TestDir::create("lume-catalog-msx-bios");
        let sub = d.join("Machines/Shared Roms");
        std::fs::create_dir_all(&sub).unwrap();
        let dirs = [d.to_path_buf(), sub.clone()];
        let missing = |ext: &str, dirs: &[PathBuf]| msx.missing_bios(ext, dirs).unwrap();
        // cartridges open with the free C-BIOS
        for ext in ["rom", "mx1", "mx2"] {
            assert!(missing(ext, &dirs).is_empty(), "{ext}");
        }
        // an archive answers nothing: the type is that of the file inside
        for ext in ["zip", "7z", "ZIP"] {
            assert_eq!(msx.missing_bios(ext, &dirs), None, "{ext}");
        }
        // nothing on the card: the files of the preferred generation
        assert_eq!(missing("dsk", &dirs), ["MSX2P.rom", "MSX2PEXT.rom", "PANASONICDISK.rom"]);
        assert_eq!(missing("M3U", &dirs), missing("dsk", &dirs));
        assert_eq!(missing("cas", &dirs), ["MSX2P.rom", "MSX2PEXT.rom"]);
        let put = |dir: &Path, name: &str| std::fs::write(dir.join(name), [0u8; 16]).unwrap();
        // files of two generations do not make one
        put(&d, "MSX2P.rom");
        put(&d, "MSX2EXT.rom");
        assert_eq!(missing("cas", &dirs), ["MSX2PEXT.rom"]);
        // a complete MSX2 is enough, loose or in the blueMSX folder
        put(&sub, "MSX2.rom");
        assert!(missing("cas", &dirs).is_empty());
        // no set is complete for a disk yet: the preferred one's files
        assert_eq!(missing("dsk", &dirs), ["MSX2PEXT.rom", "PANASONICDISK.rom"]);
        put(&sub, "PHILIPSDISK.rom");
        assert!(missing("dsk", &dirs).is_empty());
        let _ = std::fs::remove_dir_all(&d);

        // MSX alone
        let d = crate::testdir::TestDir::create("lume-catalog-msx1-bios");
        let dirs = [d.to_path_buf()];
        put(&d, "MSX.rom");
        assert!(missing("cas", &dirs).is_empty());
        assert!(!missing("dsk", &dirs).is_empty());
        put(&d, "PHILIPSDISK.rom");
        assert!(missing("dsk", &dirs).is_empty());
        let _ = std::fs::remove_dir_all(&d);
    }

    #[test]
    fn wonderswan_is_one_handheld_system_with_no_bios() {
        let cat = image_catalog();
        let ws = cat.system("wonderswan").unwrap();
        assert_eq!((ws.name.as_str(), ws.abbr.as_str()), ("WonderSwan", "WS"));
        assert_eq!(ws.extensions, ["ws", "wsc", "zip", "7z"]);
        assert!(ws.accepts("Game.ws") && ws.accepts("game.WSC") && ws.accepts("game.zip"));
        // square pixels: the picture keeps its own shape, lying or standing
        assert_eq!(ws.screen_aspect(), None);
        for arch in ["armv7", "aarch64"] {
            assert_eq!(ws.emulators(arch), vec![Emulator::libretro("mednafen_wswan_lume")]);
        }
        assert!(ws.bios.is_empty() && ws.folder_bios.is_empty());
    }

    #[test]
    fn neo_geo_pocket_and_color_are_two_handheld_systems_with_no_bios() {
        let cat = image_catalog();
        let (ngp, ngpc) = (cat.system("ngp").unwrap(), cat.system("ngpc").unwrap());
        assert_eq!((ngp.name.as_str(), ngp.abbr.as_str()), ("Neo Geo Pocket", "NGP"));
        assert_eq!((ngpc.name.as_str(), ngpc.abbr.as_str()), ("Neo Geo Pocket Color", "NGPC"));
        assert_eq!(ngp.extensions, ["ngp", "zip", "7z"]);
        assert_eq!(ngpc.extensions, ["ngc", "ngpc", "npc", "zip", "7z"]);
        assert!(ngp.accepts("Game.ngp") && !ngp.accepts("game.ngc") && ngp.accepts("game.zip"));
        assert!(ngpc.accepts("game.NGC") && !ngpc.accepts("Game.ngp") && ngpc.accepts("game.zip"));
        for s in [ngp, ngpc] {
            assert_eq!(s.screen_aspect(), None);
            for arch in ["armv7", "aarch64"] {
                assert_eq!(s.emulators(arch), vec![Emulator::libretro("mednafen_ngp_lto_lume")]);
            }
            assert!(s.bios.is_empty() && s.folder_bios.is_empty());
        }
    }

    #[test]
    fn colecovision_runs_on_the_msx_core_and_takes_one_bios_for_every_game() {
        let cat = image_catalog();
        let col = cat.system("colecovision").unwrap();
        assert_eq!((col.name.as_str(), col.abbr.as_str()), ("ColecoVision", "COL"));
        assert_eq!(col.extensions, ["col", "zip", "7z"]);
        assert_eq!(col.screen_aspect(), Some((4, 3)));
        for arch in ["armv7", "aarch64"] {
            assert_eq!(col.emulators(arch), cat.system("msx").unwrap().emulators(arch));
        }
        assert!(col.accepts("Game.col") && col.accepts("game.zip") && !col.accepts("coleco.rom"));
        let [bios] = col.bios.as_slice() else { panic!("{:?}", col.bios) };
        assert_eq!(bios.files, ["coleco.rom"]);
        // required by its only game type: there is no free fallback
        assert!(bios.required && bios.set.is_none());
        assert_eq!(bios.extensions, ["col"]);
    }

    #[test]
    fn a_game_file_lacks_the_bios_of_its_type_or_of_the_type_in_its_zip() {
        let cat = image_catalog();
        let msx = cat.system("msx").unwrap();
        let d = crate::testdir::TestDir::create("lume-catalog-missing-for");
        let bios = d.join("bios");
        let shared = bios.join("Machines/Shared Roms");
        std::fs::create_dir_all(&shared).unwrap();
        let file = |name: &str, bytes: &[u8]| {
            std::fs::write(d.join(name), bytes).unwrap();
            d.join(name)
        };
        let zip = |name: &str, inside: &[&str]| file(name, &crate::zipnames::fake(inside, ""));
        let disk = ["MSX2P.rom", "MSX2PEXT.rom", "PANASONICDISK.rom"];
        let asks = |p: &Path| msx.missing_for(p, &bios).map(|m| (m.ext, m.files));
        let some = |ext: &str, files: &[&str]| Some((ext.to_string(), files.iter().map(|f| f.to_string()).collect::<Vec<_>>()));
        assert_eq!(asks(Path::new("a.dsk")), some("dsk", &disk));
        assert_eq!(asks(Path::new("a.M3U")), some("m3u", &disk));
        assert_eq!(asks(Path::new("a.cas")), some("cas", &disk[..2]));
        assert_eq!(asks(Path::new("a.rom")), None);
        // the type inside the zip, past a text and a folder
        assert_eq!(asks(&zip("d.zip", &["read.txt", "x/", "x/A.DSK"])), some("dsk", &disk));
        assert_eq!(asks(&zip("t.zip", &["a.cas", "read.txt"])), some("cas", &disk[..2]));
        assert_eq!(asks(&zip("m.zip", &["a.m3u"])), some("m3u", &disk));
        assert_eq!(asks(&zip("r.zip", &["read.html", "a.rom"])), None);
        // the first game by name counts, whatever the order in the archive and the case
        assert_eq!(asks(&zip("two.zip", &["b.dsk", "A.rom"])), None);
        assert_eq!(asks(&zip("disk.zip", &["B.rom", "a.dsk"])), some("dsk", &disk));
        // nothing known: it opens
        assert_eq!(asks(&zip("none.zip", &["read.txt"])), None);
        assert_eq!(asks(&file("bad.zip", b"not a zip")), None);
        assert_eq!(asks(&file("a.7z", b"7z")), None);
        // a complete generation, in the blueMSX folder: every type opens
        for f in ["MSX2.rom", "MSX2EXT.rom", "PHILIPSDISK.rom"] {
            std::fs::write(shared.join(f), b"x").unwrap();
        }
        for p in ["d.zip", "t.zip", "m.zip", "a.dsk", "a.cas"] {
            assert_eq!(asks(&d.join(p)), None, "{p}");
        }
    }

    #[test]
    fn every_colecovision_game_lacks_coleco_rom_in_an_archive_too() {
        let cat = image_catalog();
        let col = cat.system("colecovision").unwrap();
        let d = crate::testdir::TestDir::create("lume-catalog-missing-col");
        let own = d.join("Machines/COL - ColecoVision");
        std::fs::create_dir_all(&own).unwrap();
        // one BIOS for every game: an archive is not even opened (these files do not exist)
        let games = ["a.col", "a.zip", "a.7z"];
        for p in games {
            assert_eq!(col.missing_for(Path::new(p), &d).unwrap().files, ["coleco.rom"], "{p}");
        }
        for dir in [own.as_path(), d.path()] {
            std::fs::write(dir.join("coleco.rom"), b"x").unwrap();
            for p in games {
                assert_eq!(col.missing_for(Path::new(p), &d), None, "{p}");
            }
            std::fs::remove_file(dir.join("coleco.rom")).unwrap();
        }
    }

    /// second-card D17: the BIOS folder of each opening.
    #[test]
    fn the_bios_folder_is_card_1_unless_only_card_2_has_what_the_game_asks() {
        let d = crate::testdir::TestDir::create("lume-catalog-bios-dirs");
        let cat = image_catalog();
        let dirs = BiosDirs { one: d.join("one"), two: d.join("two") };
        let game = |name: &str| d.join(name);
        std::fs::write(game("disk.zip"), crate::zipnames::fake(&["read me.txt", "a.dsk"], "")).unwrap();
        let clean = |with: &[&str]| {
            for (i, dir) in [&dirs.one, &dirs.two].iter().enumerate() {
                let _ = std::fs::remove_dir_all(dir);
                for f in with.iter().filter_map(|f| f.strip_prefix(["1/", "2/"][i])) {
                    std::fs::create_dir_all(dir.join(f).parent().unwrap()).unwrap();
                    std::fs::write(dir.join(f), b"x").unwrap();
                }
            }
        };
        for (system, file, with, want) in [
            // one required file: on 1, on 2, on both, on none
            ("pcenginecd", "a.chd", &["1/syscard3.pce", "2/other"][..], 1),
            ("pcenginecd", "a.chd", &["2/syscard3.pce"], 2),
            ("pcenginecd", "a.chd", &["1/syscard3.pce", "2/syscard3.pce"], 1),
            ("pcenginecd", "a.chd", &["1/other", "2/other"], 1),
            ("colecovision", "a.zip", &["2/coleco.rom"], 2),
            ("colecovision", "a.col", &["2/Machines/COL - ColecoVision/coleco.rom"], 2),
            // optional: the free one inside the core does not hide the original of card 2
            ("psx", "a.cue", &["2/scph5501.bin"], 2),
            ("psx", "a.cue", &["1/scph1001.bin", "2/scph5501.bin"], 1),
            ("gba", "a.zip", &["2/gba_bios.bin"], 2),
            ("saturn", "a.chd", &["2/sega_101.bin"], 2),
            // sets: one complete on card 1 is enough, whatever the generation
            ("msx", "a.dsk", &["2/MSX2P.rom", "2/MSX2PEXT.rom", "2/PANASONICDISK.rom"], 2),
            ("msx", "disk.zip", &["2/MSX2P.rom", "2/MSX2PEXT.rom", "2/PANASONICDISK.rom"], 2),
            ("msx", "a.dsk", &["1/MSX.rom", "1/PHILIPSDISK.rom", "2/MSX2P.rom", "2/MSX2PEXT.rom", "2/PANASONICDISK.rom"], 1),
            // the disk needs more than the tape
            ("msx", "a.dsk", &["1/MSX.rom", "2/MSX.rom", "2/PHILIPSDISK.rom"], 2),
            ("msx", "a.cas", &["1/MSX.rom", "2/MSX.rom", "2/PHILIPSDISK.rom"], 1),
            // a cartridge needs none, and takes the original
            ("msx", "a.rom", &["1/other", "2/MSX2.rom", "2/MSX2EXT.rom"], 2),
            ("msx", "a.7z", &["1/other", "2/MSX2.rom", "2/MSX2EXT.rom"], 2),
            ("msx", "a.rom", &["1/MSX.rom", "2/MSX2.rom", "2/MSX2EXT.rom"], 1),
            // divided: neither has all, so card 1
            ("msx", "a.dsk", &["1/MSX2P.rom", "2/MSX2PEXT.rom", "2/PANASONICDISK.rom"], 1),
            ("msx", "a.dsk", &["2/MSX2P.rom", "2/MSX2PEXT.rom"], 1),
            // no BIOS item at all
            ("snes", "a.sfc", &["2/anything.bin"], 1),
        ] {
            clean(with);
            let got = dirs.of(cat.system(system).unwrap(), &game(file));
            assert_eq!(got, [&dirs.one, &dirs.two][want - 1], "{system} {file} {with:?}");
        }
        // no card 2
        clean(&[]);
        assert_eq!(dirs.of(cat.system("psx").unwrap(), &game("a.cue")), dirs.one);
        // the files of a match without the game
        let files = ["gba_bios.bin".to_string()];
        for (with, want) in [(&["2/gba_bios.bin"][..], &dirs.two), (&["1/gba_bios.bin", "2/gba_bios.bin"], &dirs.one), (&["2/x"], &dirs.one), (&[], &dirs.one)] {
            clean(with);
            assert_eq!(dirs.with(&files), want, "{with:?}");
        }
    }

    #[test]
    fn a_bios_divided_between_the_cards_says_so() {
        let d = crate::testdir::TestDir::create("lume-catalog-bios-apart");
        let cat = image_catalog();
        let (msx, disk) = (cat.system("msx").unwrap(), Path::new("a.dsk"));
        let dirs = BiosDirs { one: d.join("one"), two: d.join("two") };
        let put = |dir: &Path, f: &str| {
            std::fs::create_dir_all(dir).unwrap();
            std::fs::write(dir.join(f), b"x").unwrap();
        };
        let said = |dirs: &BiosDirs| dirs.missing(msx, disk).map(|m| (m.apart, m.files.join(" ")));
        put(&dirs.one, "MSX2P.rom");
        assert_eq!(said(&dirs), Some((false, "MSX2PEXT.rom PANASONICDISK.rom".into())));
        put(&dirs.two, "MSX2PEXT.rom");
        assert_eq!(said(&dirs), Some((true, "MSX2PEXT.rom PANASONICDISK.rom".into())));
        put(&dirs.two, "PANASONICDISK.rom");
        assert_eq!(said(&dirs), Some((true, "MSX2P.rom".into())), "the card with the most of them");
        put(&dirs.two, "MSX2P.rom");
        assert_eq!(said(&dirs), None);
    }

    #[test]
    fn bios_without_extensions_is_not_checked_before_a_launch() {
        let cat = image_catalog();
        let none = [PathBuf::from("/nonexistent")];
        for s in cat.systems.iter().filter(|s| !["msx", "msx2", "colecovision"].contains(&s.id.as_str())) {
            assert!(s.bios.iter().all(|b| b.extensions.is_empty() && b.set.is_none()), "{}", s.id);
            for ext in &s.extensions {
                assert_eq!(s.missing_for(Path::new(&format!("a.{ext}")), &none[0]), None, "{} {ext}", s.id);
                assert!(s.missing_bios(ext, &none).unwrap_or_default().is_empty(), "{} {ext}", s.id);
            }
        }
        // the other readings of `bios` stay as before
        let neo = cat.system("neogeo").unwrap();
        assert_eq!(neo.folder_bios, ["neogeo.zip"]);
        assert_eq!(cat.system("segacd").unwrap().bios[0].files.len(), 3);
    }

    #[test]
    fn card_adds_emulator_and_new_system() {
        let mut cat = image_catalog();
        let mut runners = image_runners();
        runners.insert(
            "snes9x-sa".into(),
            crate::runner::parse(
                "[runner]\nid = \"snes9x-sa\"\nkind = \"native\"\nexec = [\"/bin/true\", \"{rom}\"]\nquit = \"sigterm\"\ntimeout = 2\n",
                false,
            )
            .unwrap(),
        );
        let text = r#"
[[system]]
id = "snes"
emulators = [{ runner = "snes9x-sa" }, { runner = "retroarch", core = "snes9x" }]

[[system]]
id = "pico8"
name = "PICO-8"
extensions = ["p8"]
emulators = [{ runner = "sh" }]
"#;
        cat.apply_card_text(text, &runners).unwrap();
        let snes = cat.system("snes").unwrap().emulators("aarch64");
        assert_eq!(snes[0], Emulator::libretro("snes9x2005_plus_lume"));
        assert_eq!(snes[1].runner, "snes9x-sa");
        assert_eq!(snes[2], Emulator::libretro("snes9x"));
        assert_eq!(cat.core_path(Path::new("/c"), "snes9x"), PathBuf::from("/c/snes9x_libretro.so"));
        let pico = cat.system("pico8").unwrap();
        assert_eq!(pico.abbr, "PICO-");
        assert!(pico.accepts("cart.p8"));
    }

    #[test]
    fn the_card_describes_a_console_without_a_new_build() {
        let mut cat = image_catalog();
        let runners = image_runners();
        let text = r#"
[[system]]
id = "ports"
name = "My ports"
abbr = "MP"

[[system]]
id = "snes"
extensions = ["sfc", "fig2"]
smooth = "soft"

[[system]]
id = "vectrex"
name = "Vectrex"
abbr = "VEC"
extensions = ["vec", "zip"]
emulators = [{ runner = "retroarch", core = "vecx" }]
scan_depth = 2
screen_aspect = "3:4"
smooth = "soft"
needs_clock = true
bios = [{ files = ["fast.zip"], required = true }]
"#;
        let (depth, cores) = (cat.system("ports").unwrap().scan_depth, cat.system("snes").unwrap().emulators("armv7"));
        cat.apply_card_text(text, &runners).unwrap();
        let ports = cat.system("ports").unwrap();
        assert_eq!((ports.name.as_str(), ports.abbr.as_str(), ports.scan_depth), ("My ports", "MP", depth));
        let snes = cat.system("snes").unwrap();
        assert_eq!((snes.name.as_str(), snes.smooth), ("Super Nintendo", Smooth::Soft));
        assert!(snes.accepts("a.sfc") && snes.accepts("a.smc") && snes.accepts("a.fig2"));
        assert_eq!(snes.emulators("armv7"), cores);
        let v = cat.system("vectrex").unwrap();
        assert_eq!((v.scan_depth, v.screen_aspect.as_deref(), v.smooth, v.needs_clock), (Some(2), Some("3:4"), Smooth::Soft, true));
        assert_eq!(v.emulators("aarch64"), [Emulator::libretro("vecx")]);
        assert!(v.accepts("a.zip") && !v.accepts("fast.zip"));
    }

    #[test]
    fn the_handhelds_have_a_border() {
        let mut cat = image_catalog();
        let on: Vec<_> = cat.systems.iter().filter(|s| s.border.is_some()).map(|s| s.id.as_str()).collect();
        assert_eq!(on, ["gb", "gbc", "gba", "wonderswan", "ngp", "ngpc", "tamagotchi"]);
        // a file of the card turns it off, or gives an art to another system
        cat.apply_card_text("[[system]]\nid = \"gb\"\nborder = \"\"\n[[system]]\nid = \"nes\"\nborder = \"gb\"\n", &BTreeMap::new()).unwrap();
        assert_eq!(cat.system("gb").unwrap().border, None);
        assert_eq!(cat.system("nes").unwrap().border.as_deref(), Some("gb"));
        assert!(cat.apply_card_text("[[system]]\nid = \"gb\"\nborder = \"../x\"\n", &BTreeMap::new()).is_err());
    }

    #[test]
    fn x_and_y_are_the_turbo_where_the_pad_has_two_buttons() {
        let mut cat = image_catalog();
        let on = |cat: &Catalog, id: &str| cat.system(id).unwrap().turbo_xy;
        assert!(on(&cat, "nes") && on(&cat, "gba") && on(&cat, "mastersystem"));
        assert!(!on(&cat, "megadrive") && !on(&cat, "snes") && !on(&cat, "wonderswan") && !on(&cat, "msx"));
        // the card changes it for a console
        cat.apply_card_text("[[system]]\nid = \"nes\"\nturbo_xy = false\n[[system]]\nid = \"wonderswan\"\nturbo_xy = true\n", &BTreeMap::new()).unwrap();
        assert!(!on(&cat, "nes") && on(&cat, "wonderswan"));
    }

    #[test]
    fn a_system_with_no_emulator_on_the_architecture_is_not_offered() {
        // the image offers the Saturn on both consoles, each with its own emulator, and not on x86_64
        let mut image = image_catalog();
        let saturn = image.systems.iter_mut().find(|s| s.id == "saturn").unwrap();
        assert_eq!(saturn.extensions, ["chd", "cue", "ccd", "mds", "m3u"]);
        assert_eq!(saturn.emulators("aarch64"), [Emulator { runner: "saturn".into(), core: None }]);
        assert_eq!(saturn.emulators("armv7"), [Emulator::libretro("yabause")]);
        assert!(saturn.emulators("x86_64").is_empty());
        // with no emulator in the catalog, it is hidden on every console
        saturn.emulators_by_arch.clear();
        saturn.core_by_arch.clear();
        for arch in ["x86_64", "aarch64", "armv7"] {
            let mut cat = image.clone();
            cat.retain_offered(arch);
            assert!(cat.system("saturn").is_none(), "{arch}");
            assert_eq!(cat.not_offered, ["saturn"], "{arch}");
            assert_eq!(cat.systems.len(), image.systems.len() - 1, "{arch}");
        }
        // turned on for one console: the R36S by a runner, the GA36 by a core
        let runner = Emulator { runner: "saturn".into(), core: None };
        let mut r36s = image.clone();
        let s = r36s.systems.iter_mut().find(|s| s.id == "saturn").unwrap();
        s.emulators_by_arch.insert("aarch64".into(), vec![runner.clone()]);
        let mut ga36 = image.clone();
        let s = ga36.systems.iter_mut().find(|s| s.id == "saturn").unwrap();
        s.core_by_arch.insert("armv7".into(), "standin".into());
        for (cat, on, off, emulator) in [(r36s, "aarch64", "armv7", runner), (ga36, "armv7", "aarch64", Emulator::libretro("standin"))] {
            let mut shown = cat.clone();
            shown.retain_offered(on);
            assert_eq!(shown.system("saturn").unwrap().emulators(on), [emulator]);
            assert!(shown.not_offered.is_empty(), "{on}");
            let mut hidden = cat.clone();
            hidden.retain_offered(off);
            assert!(hidden.system("saturn").is_none(), "{off}");
        }
    }

    #[test]
    fn card_file_with_error_is_refused_whole() {
        let mut cat = image_catalog();
        let runners = image_runners();
        let before = cat.systems.len();
        let text = r#"
[[system]]
id = "gb"
emulators = [{ runner = "sh" }]

[[system]]
id = "x"
name = "X"
extensions = ["x"]
emulators = [{ runner = "missing" }]
"#;
        let err = cat.apply_card_text(text, &runners).unwrap_err();
        assert!(err.contains("missing"));
        assert_eq!(cat.systems.len(), before);
        assert_eq!(cat.system("gb").unwrap().emulators.len(), 0);
        // a value that is not valid, or a field that does not exist, refuses the file too
        for bad in ["name = \" \"", "abbr = \"TOOLONG\"", "extensions = [\".NES\"]", "scan_depth = 9", "screen_aspect = \"wide\"",
            "smooth = \"strong\"", "bios = [{ files = [\"../x\"] }]", "nome = \"N\""] {
            assert!(cat.apply_card_text(&format!("[[system]]\nid = \"nes\"\n{bad}\n"), &runners).is_err(), "{bad}");
        }
        assert_eq!(cat.system("nes").unwrap().name, "NES");
        assert!(cat
            .apply_card_text("[[system]]\nid = \"nes\"\nemulators = [{ runner = \"retroarch\" }]\n", &runners)
            .unwrap_err()
            .contains("needs a core"));
    }
}
