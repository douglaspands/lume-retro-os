//! Fixed paths of the image and of the ROMS card (lume-launcher D4-D6, docs/CATALOG.md).
//! Every path can be moved with an environment variable so tests and the VM can point the
//! programs at a fixture tree.

use std::path::PathBuf;

use crate::gameid::Card;

fn env_or(var: &str, default: &str) -> PathBuf {
    std::env::var_os(var).map(PathBuf::from).unwrap_or_else(|| PathBuf::from(default))
}

/// ROMS partition (`/storage`).
pub fn storage() -> PathBuf {
    env_or("LUME_STORAGE", "/storage")
}

/// Where the card of slot 2 is mounted (`/storage2`, openspec second-card D1). The folder may be
/// there without a card: ask the state of `lume-card` ([`crate::cardreq::read_card2`]) before use.
pub fn storage2() -> PathBuf {
    env_or("LUME_STORAGE2", "/storage2")
}

/// Image data (`/usr/share/lume`): runners.d, themes, fonts, texts.
pub fn share() -> PathBuf {
    env_or("LUME_SHARE", "/usr/share/lume")
}

/// System catalog.
pub fn catalog() -> PathBuf {
    env_or("LUME_CATALOG", "/usr/share/lume/systems.json")
}

/// Folder of the libretro cores.
pub fn cores_dir() -> PathBuf {
    env_or("LUME_CORES", "/usr/lib/libretro")
}

/// Runtime folder of the launcher (`$XDG_RUNTIME_DIR/lume`): launch and state files.
pub fn runtime() -> PathBuf {
    match std::env::var_os("XDG_RUNTIME_DIR") {
        Some(d) => PathBuf::from(d).join("lume"),
        None => PathBuf::from("/tmp/lume"),
    }
}

/// Runtime folder of the system services (`$LUME_RUN`, default `/run/lume`, tmpfs): the
/// request folders, FIFOs and state files of the services.
pub fn run() -> PathBuf {
    env_or("LUME_RUN", "/run/lume")
}

/// The folder (or file) of one service in [`run`]: `/run/lume/<name>`.
pub fn service_dir(name: &str) -> PathBuf {
    run().join(name)
}

/// The .info files of the installed cores (`$LUME_INFO`, default
/// `/usr/share/lume/libretro-info`).
pub fn info_dir() -> PathBuf {
    env_or("LUME_INFO", "/usr/share/lume/libretro-info")
}

/// The socket of the input daemon (`$LUME_INPUT_SOCK`, default `/run/lume/input.sock`).
pub fn input_sock() -> PathBuf {
    std::env::var_os("LUME_INPUT_SOCK").map(PathBuf::from).unwrap_or_else(|| INPUT_SOCK.path())
}

/// The request folder of `lume-sleep` (`$LUME_SLEEP_DIR`, default `/run/lume/sleep`).
pub fn sleep_dir() -> PathBuf {
    std::env::var_os("LUME_SLEEP_DIR").map(PathBuf::from).unwrap_or_else(|| SLEEP.path())
}

// ---- the channels (docs/SERVICOS.md) ----
//
// Every path of `/run/lume/` and `/run/user/<uid>/lume/` that the Rust side names is one of the
// constants below; the clients in this crate build their paths from them and the programs use
// the clients. tests/unit/test_service_inventory.py reads this list and checks it against the
// inventory, so a name is written here once and nowhere else.

/// Which RAM folder a channel lives in.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Base {
    /// the services' folder, [`run`] (`/run/lume`)
    Run,
    /// the launcher's runtime folder, [`runtime`] (`/run/user/<uid>/lume`)
    Runtime,
}

/// A channel of the inventory: its folder and its name in it (a file, a FIFO, a socket or a
/// folder; `/` inside the name for one in a service's folder).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Channel {
    pub base: Base,
    pub name: &'static str,
}

impl Channel {
    pub const fn run(name: &'static str) -> Channel {
        Channel { base: Base::Run, name }
    }

    pub const fn runtime(name: &'static str) -> Channel {
        Channel { base: Base::Runtime, name }
    }

    /// The path now: under [`run`] or [`runtime`] (both moved by the environment).
    pub fn path(&self) -> PathBuf {
        match self.base {
            Base::Run => run().join(self.name),
            Base::Runtime => runtime().join(self.name),
        }
    }

    /// The same channel under `base`, a folder the caller was given for its base (lume-run's
    /// runtime folder, a test tree).
    pub fn under(&self, base: &std::path::Path) -> PathBuf {
        base.join(self.name)
    }
}

/// The folder of `lume-power` (the contract's `state` and `cmd`, lume-integration 3.2).
pub const POWER: Channel = Channel::run("power");
/// The request FIFO of `lume-power` ([`crate::power`]).
pub const POWER_CMD: Channel = Channel::run("power/cmd");
/// The state of `lume-power` ([`crate::powerstate`]).
pub const POWER_STATE: Channel = Channel::run("power/state");
/// The request folder of `lume-sleep` ([`sleep_dir`], [`crate::sleep`]).
pub const SLEEP: Channel = Channel::run("sleep");
/// The socket of `lume-input` ([`input_sock`], [`crate::input`]).
pub const INPUT_SOCK: Channel = Channel::run("input.sock");
/// The service folder of the sound output, with the `state` of `jack` and `btaudio` ([`crate::audio`]).
pub const AUDIO: Channel = Channel::run("audio");
/// The folder of `usb-gadget`, with its contract `state` ([`crate::usb`]).
pub const USB: Channel = Channel::run("usb");
/// The state of `lume-link` ([`crate::link`]).
pub const LINK_STATE: Channel = Channel::run("link/state");
/// The request FIFO of `lume-link` ([`crate::link`]).
pub const LINK_CMD: Channel = Channel::run("link/cmd");
/// The service folder of `lume-btd`, `state` and `cmd` ([`crate::bluetooth`]).
pub const BT: Channel = Channel::run("bt");
/// The service folder of `lume-netd`, `state` and `cmd` ([`crate::wifi`]).
pub const NET: Channel = Channel::run("net");
/// The service folder of `ssh-wifi`, whose `cmd` takes `wake` ([`crate::wifi::wake_ssh`]).
pub const SSH_WIFI: Channel = Channel::run("ssh-wifi");
/// The request folder of `lume-card` ([`crate::cardreq`]).
pub const CARD: Channel = Channel::run("card");
/// The request folder of `lume-clock` ([`crate::clock`]).
pub const CLOCK: Channel = Channel::run("clock");
/// The loading screens' tasks ([`crate::progress`]).
pub const PROGRESS: Channel = Channel::run("progress");
/// The launcher's service folder, `state` and `cmd` ([`crate::ui`]).
pub const UI: Channel = Channel::run("ui");
/// The RAM of the log collectors ([`crate::events`]).
pub const LOGS: Channel = Channel::run("logs");
/// The shader capture switch of `lume gpu` (lume-run's `gameenv`).
pub const GPU_CAPTURE: Channel = Channel::run("gpu-capture");

/// The game the launcher asks lume-run to open ([`crate::rundir`]).
pub const LAUNCH: Channel = Channel::runtime("launch");
/// Where the launcher was, to come back to it ([`crate::rundir`]).
pub const UI_STATE: Channel = Channel::runtime("state");
/// the last state of card 2 that the launcher saw: a card that came or left during a game is said after it
pub const CARD2_SEEN: Channel = Channel::runtime("card2-seen");
/// the last `slot2-unsaved` the player was told of, by lume-run or by the launcher
pub const CARD2_TOLD: Channel = Channel::runtime("card2-told");
/// What lume-run runs now, for `lume-logd` ([`crate::rundir`]).
pub const STATUS: Channel = Channel::runtime("status");
/// The kernel lock held while a game is open ([`crate::gamelock`]).
pub const GAME_LOCK: Channel = Channel::runtime("game-lock");
/// The status bar on or off across games ([`crate::rundir`]).
pub const HUD: Channel = Channel::runtime("hud");
/// The name and console of the game being opened ([`crate::loading`]).
pub const LOADING_GAME: Channel = Channel::runtime("loading-game");
/// Its cover ([`crate::loading`]).
pub const LOADING_COVER: Channel = Channel::runtime("loading-cover");
/// The boot's step times were learned ([`crate::steptimes`]).
pub const BOOT_STEPS_LEARNED: Channel = Channel::runtime("boot-steps-learned");
/// When the launcher's first frame of this boot was on the screen ([`crate::steptimes`]).
pub const BOOT_FIRST_FRAME: Channel = Channel::runtime("boot-first-frame");
/// Mesa's shader cache of the games, the RAM copy of the card folder.
pub const MESA: Channel = Channel::runtime("mesa");
/// Mesa's shader cache of the interface and the helpers.
pub const MESA_UI: Channel = Channel::runtime("mesa-ui");
/// A game that links by itself waits for a link ([`crate::signals`]).
pub const LINK_AUTO: Channel = Channel::runtime("link-auto");
/// The core says the game is in its link menu ([`crate::signals`]).
pub const LINK_WANT: Channel = Channel::runtime("link-want");
/// The core's own cable ([`crate::signals`]).
pub const LINK_CABLE: Channel = Channel::runtime("link-cable");
/// The address a RetroArch that hosts while it runs listens on ([`crate::rundir`]).
pub const LINK_BIND: Channel = Channel::runtime("link-bind");
/// Look for another console on the direct cable ([`crate::signals`]).
pub const LINK_SEARCH: Channel = Channel::runtime("link-search");
/// A start lume-run refused, for the launcher ([`crate::signals`]).
pub const LINK_NOTICE: Channel = Channel::runtime("link-notice");
/// The invitation accepted over a game, for the launcher ([`crate::signals`]).
pub const LINK_ACCEPT: Channel = Channel::runtime("link-accept");
/// The core options of a match ([`crate::rundir`]).
pub const LINK_CORE_OPTIONS: Channel = Channel::runtime("link-core-options.opt");
/// The saves of a match without the game, discarded ([`crate::rundir`]).
pub const SINGLE_PAK: Channel = Channel::runtime("single-pak");
/// Where a standalone emulator says its save states are ([`crate::rundir`]).
pub const STATE_INFO: Channel = Channel::runtime("state-info");
/// The slot lume-run wants for a standalone emulator's next save or load ([`crate::rundir`]).
pub const STATE_SLOT: Channel = Channel::runtime("state-slot");

/// Every channel above.
pub const CHANNELS: &[Channel] = &[
    CARD2_SEEN,
    CARD2_TOLD,
    POWER,
    POWER_CMD,
    POWER_STATE,
    SLEEP,
    INPUT_SOCK,
    AUDIO,
    USB,
    LINK_STATE,
    LINK_CMD,
    BT,
    NET,
    SSH_WIFI,
    CARD,
    CLOCK,
    PROGRESS,
    UI,
    LOGS,
    GPU_CAPTURE,
    LAUNCH,
    UI_STATE,
    STATUS,
    GAME_LOCK,
    HUD,
    LOADING_GAME,
    LOADING_COVER,
    BOOT_STEPS_LEARNED,
    BOOT_FIRST_FRAME,
    MESA,
    MESA_UI,
    LINK_AUTO,
    LINK_WANT,
    LINK_CABLE,
    LINK_BIND,
    LINK_SEARCH,
    LINK_NOTICE,
    LINK_ACCEPT,
    LINK_CORE_OPTIONS,
    SINGLE_PAK,
    STATE_INFO,
    STATE_SLOT,
];

/// RetroArch's user config, the one the frontend script gives it (`$HOME/.config/retroarch/
/// retroarch.cfg`, /home/game without HOME); LUME_RA_CFG moves it for the tests.
pub fn retroarch_cfg() -> PathBuf {
    if let Some(p) = std::env::var_os("LUME_RA_CFG") {
        return PathBuf::from(p);
    }
    let home = std::env::var_os("HOME").map(PathBuf::from).unwrap_or_else(|| PathBuf::from("/home/game"));
    home.join(".config/retroarch/retroarch.cfg")
}

/// RetroArch's factory user config, with the build's language (`lume build --lang`).
pub fn retroarch_factory_cfg() -> PathBuf {
    share().join("factory/retroarch/retroarch.cfg")
}

/// Launcher folder on the card (`ROMS/system/lume`).
pub fn card() -> PathBuf {
    storage().join("system/lume")
}

pub fn roms() -> PathBuf {
    storage().join("roms")
}

/// The folders of one card (openspec second-card, D1 and D19): the same names from the root of
/// either card. On card 2 only what is here is read or written; the rest of its `system/` is
/// left alone.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Root {
    pub card: Card,
    pub dir: PathBuf,
}

impl Root {
    /// The card where it is mounted: [`storage`] or [`storage2`].
    pub fn of(card: Card) -> Root {
        let dir = match card {
            Card::One => storage(),
            Card::Two => storage2(),
        };
        Root::at(card, dir)
    }

    /// The same card in another folder (a program given its folders, a test tree).
    pub fn at(card: Card, dir: impl Into<PathBuf>) -> Root {
        Root { card, dir: dir.into() }
    }

    pub fn roms(&self) -> PathBuf {
        self.dir.join("roms")
    }

    /// A game's file: `system` and `path` of its [`crate::gameid::GameId`].
    pub fn rom(&self, system: &str, path: &str) -> PathBuf {
        self.roms().join(system).join(path)
    }

    pub fn saves(&self) -> PathBuf {
        self.dir.join("saves")
    }

    pub fn states(&self) -> PathBuf {
        self.dir.join("states")
    }

    pub fn bios(&self) -> PathBuf {
        self.dir.join("bios")
    }

    /// The launcher's folder, the root of [`crate::options::Options`] and [`crate::states`].
    pub fn lume(&self) -> PathBuf {
        self.dir.join("system/lume")
    }

    /// The options of each game, `<system>.toml`.
    pub fn game_options(&self) -> PathBuf {
        self.lume().join("games")
    }

    /// The core that wrote each save state, `<system>.toml`.
    pub fn state_cores(&self) -> PathBuf {
        self.lume().join("states")
    }

    /// The index and the thumbnails.
    pub fn cache(&self) -> PathBuf {
        self.lume().join("cache")
    }

    /// The journal of the copy, move or removal in progress (second-card D9).
    pub fn journal(&self) -> PathBuf {
        self.lume().join("work-journal")
    }

    /// What RetroArch keeps on the card. On card 2 only its `config/`.
    pub fn retroarch(&self) -> PathBuf {
        self.dir.join("system/retroarch")
    }

    /// RetroArch's core options. The ones of card 1 are used from RAM (`lume-persist`).
    pub fn retroarch_config(&self) -> PathBuf {
        self.retroarch().join("config")
    }

    /// The key of each button of a computer's games, a file per game ([`crate::keymap`]).
    pub fn keys(&self) -> PathBuf {
        self.lume().join("keys")
    }

    /// The overclock and performance choices of each game ([`crate::powerconf`]). On card 2 only
    /// those lines count ([`crate::power::Message::card2_game`]).
    pub fn power_conf(&self) -> PathBuf {
        self.lume().join("power.conf")
    }

    /// RetroArch's button mappings.
    pub fn retroarch_remaps(&self) -> PathBuf {
        self.retroarch_config().join("remaps")
    }

    /// The card's mark ([`crate::cardmark`]), on card 2 only.
    pub fn mark(&self) -> PathBuf {
        self.dir.join(crate::cardmark::FILE)
    }
}

/// Machine architecture as the catalog names it (`x86_64`, `aarch64`, `armv7`).
pub fn arch() -> String {
    if let Some(a) = std::env::var_os("LUME_ARCH") {
        return a.to_string_lossy().into_owned();
    }
    match std::env::consts::ARCH {
        "arm" => "armv7".into(),
        other => other.into(),
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::path::Path;

    #[test]
    fn both_cards_have_the_same_folders() {
        let rel = |r: Root| {
            let all = [r.roms(), r.rom("snes", "sub/Game X é.sfc"), r.saves(), r.states(), r.bios(), r.lume(), r.game_options(), r.state_cores(), r.cache(), r.journal(), r.retroarch_config(), r.retroarch_remaps(), r.mark(), r.retroarch(), r.keys(), r.power_conf()];
            all.map(|p| p.strip_prefix(&r.dir).unwrap().to_str().unwrap().to_string())
        };
        let two = rel(Root::at(Card::Two, "/storage2"));
        assert_eq!(rel(Root::at(Card::One, "/storage")), two);
        assert_eq!(two, [
            "roms", "roms/snes/sub/Game X é.sfc", "saves", "states", "bios", "system/lume", "system/lume/games", "system/lume/states",
            "system/lume/cache", "system/lume/work-journal", "system/retroarch/config", "system/retroarch/config/remaps", ".lume-card",
            "system/retroarch", "system/lume/keys", "system/lume/power.conf",
        ]);
    }

    #[test]
    fn every_channel_is_named_once_and_lands_in_its_folder() {
        let mut seen: Vec<(Base, &str)> = Vec::new();
        for c in CHANNELS {
            assert!(!seen.contains(&(c.base, c.name)), "{} twice", c.name);
            seen.push((c.base, c.name));
            assert!(!c.name.is_empty() && !c.name.starts_with('/') && !c.name.ends_with('/') && !c.name.contains(".."), "{}", c.name);
            let base = match c.base {
                Base::Run => run(),
                Base::Runtime => runtime(),
            };
            assert_eq!(c.path(), base.join(c.name));
            assert_eq!(c.under(Path::new("/x")), Path::new("/x").join(c.name));
        }
        assert_eq!(AUDIO.under(Path::new("/run/lume")), Path::new("/run/lume/audio"));
        assert_eq!(HUD.under(Path::new("/run/user/1000/lume")), Path::new("/run/user/1000/lume/hud"));
        // lume-power follows the contract (lume-integration 3.2): its folder, `state` and `cmd`
        assert_eq!(POWER_STATE.under(Path::new("/run/lume")), Path::new("/run/lume/power/state"));
        assert_eq!(POWER_CMD.under(Path::new("/run/lume")), Path::new("/run/lume/power/cmd"));
        assert_eq!(POWER.path().join(crate::contract::STATE), POWER_STATE.path());
        assert_eq!(POWER.path().join(crate::contract::CMD), POWER_CMD.path());
    }
}
