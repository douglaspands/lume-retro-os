//! Reader of `/run/lume/power/state`, the state the `lume-power` service publishes
//! (openspec game-governor, D16; format in docs/LOGS.md, "power.state"). Since lume-integration
//! 3.2 it is the `state` of the channel contract (docs/SERVICOS.md sections 1 and 19): first line
//! `version 1`, then `pid <service>` and the `key value...` lines; the old path
//! `/run/lume/power.state` is a link to it while an older reader may still look there.
//!
//! One `key value...` per line; unknown keys are ignored so the service may add keys. The
//! settings screen and the `power.conf` editor (`powerconf`) validate against this.

use std::path::{Path, PathBuf};
use std::sync::{Mutex, OnceLock};

use crate::contract::{Reader, Service};

/// The version of `power/state` this build writes and reads.
pub const VERSION: u32 = 1;
/// Every version this build reads.
pub const VERSIONS: &[u32] = &[VERSION];

/// Where a line came from: the image console file or the card `power.conf`.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum Origin {
    Image,
    Card,
    /// Built-in default (no line anywhere).
    #[default]
    Default,
}

impl Origin {
    fn parse(s: &str) -> Option<Origin> {
        match s {
            "image" => Some(Origin::Image),
            "card" => Some(Origin::Card),
            "default" => Some(Origin::Default),
            _ => None,
        }
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Profile {
    pub origin: Origin,
    pub name: String,
    /// `key=value` pairs in file order.
    pub params: Vec<(String, String)>,
}

impl Profile {
    pub fn get(&self, key: &str) -> Option<&str> {
        self.params.iter().find(|(k, _)| k == key).map(|(_, v)| v.as_str())
    }
}

/// A `class <system> <profile>` or `core <core> <profile>` line.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Binding {
    pub origin: Origin,
    pub name: String,
    pub profile: String,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Refused {
    pub origin: Origin,
    pub kind: String,
    /// `-` when the line had no name.
    pub name: String,
    pub reason: String,
}

#[derive(Debug, Clone, PartialEq, Eq, Default)]
pub struct PowerState {
    pub console: String,
    /// `false` when profiles are switched off (`enabled 0`).
    pub enabled: bool,
    pub cpu_freqs: Vec<u32>,
    pub cpu_governors: Vec<String>,
    pub cpu_cores: u32,
    pub gpu_freqs: Vec<u64>,
    /// Effective game floor in kHz, `None` without one (R36S).
    pub game_min: Option<u32>,
    pub profiles: Vec<Profile>,
    pub classes: Vec<Binding>,
    pub core_overrides: Vec<Binding>,
    /// `game <key> <profile>` lines (D18): `name` is the game key, never a game name.
    pub games: Vec<Binding>,
    /// `(warn, critical)` in percent, `None` when no `battery` line exists.
    pub battery: Option<(u32, u32)>,
    pub idle_after: u32,
    /// Charge protection in force (`charge <origin> limit=.. cap=..`): the pause level in
    /// percent (100: no pause), default 80.
    pub charge_limit: u32,
    /// The charger's lower charge voltage, default on.
    pub charge_cap: bool,
    /// Where the `charge` line came from (`Default` when the service printed none).
    pub charge_origin: Origin,
    /// The automatic power off at the critical level (`shutdown on|off`); off when the line is
    /// missing (the service always prints it).
    pub battery_shutdown: bool,
    /// The console can pause the charge at `charge_limit` (`charge_pause on|off`: the GA36
    /// can, the R36S has the cap only); on when the line is missing (an older service).
    pub charge_pause: bool,
    /// The overclock mode in force (`overclock <origin> on|off`); off when the line is missing.
    pub overclock: bool,
    /// The CPU point (kHz) the overclock mode unlocks on this console (`overclock_points cpu=`).
    pub overclock_cpu: Option<u32>,
    /// The GPU point (Hz) the overclock mode unlocks on this console (`overclock_points gpu=`).
    pub overclock_gpu: Option<u64>,
    /// The global performance mode in force (`performance <origin> on|off`, D9); off when the
    /// line is missing. The per-system and per-game choices are read from the card file.
    pub performance: bool,
    pub scenario: String,
    pub current_profile: String,
    pub refused: Vec<Refused>,
}

fn nums<T: std::str::FromStr>(s: &str) -> Vec<T> {
    s.split_whitespace().filter_map(|w| w.parse().ok()).collect()
}

fn pairs(s: &str) -> Vec<(String, String)> {
    s.split_whitespace()
        .filter_map(|w| w.split_once('=').map(|(k, v)| (k.to_string(), v.to_string())))
        .collect()
}

impl PowerState {
    pub fn parse(text: &str) -> PowerState {
        let mut st = PowerState {
            enabled: true,
            idle_after: 120,
            charge_limit: 80,
            charge_cap: true,
            charge_origin: Origin::Default,
            charge_pause: true,
            ..PowerState::default()
        };
        for line in text.lines() {
            let line = line.trim();
            let (key, rest) = line.split_once(' ').unwrap_or((line, ""));
            let rest = rest.trim();
            // `<origin> <a> <b...>` helper
            let origin_split = |r: &str| -> Option<(Origin, String)> {
                let (o, tail) = r.split_once(' ').unwrap_or((r, ""));
                Some((Origin::parse(o)?, tail.trim().to_string()))
            };
            match key {
                "console" => st.console = rest.to_string(),
                "enabled" => {
                    if let Some((_, v)) = origin_split(rest) {
                        st.enabled = v != "0";
                    }
                }
                "cpu_freqs" => st.cpu_freqs = nums(rest),
                "cpu_governors" => st.cpu_governors = rest.split_whitespace().map(String::from).collect(),
                "cpu_cores" => st.cpu_cores = rest.parse().unwrap_or(0),
                "gpu_freqs" => st.gpu_freqs = nums(rest),
                "game_min" => st.game_min = rest.parse().ok(),
                "profile" => {
                    if let Some((origin, tail)) = origin_split(rest) {
                        let (name, kv) = tail.split_once(' ').unwrap_or((tail.as_str(), ""));
                        st.profiles.push(Profile { origin, name: name.to_string(), params: pairs(kv) });
                    }
                }
                "class" | "core" | "game" => {
                    if let Some((origin, tail)) = origin_split(rest) {
                        let mut w = tail.split_whitespace();
                        if let (Some(n), Some(p)) = (w.next(), w.next()) {
                            let b = Binding { origin, name: n.to_string(), profile: p.to_string() };
                            match key {
                                "class" => st.classes.push(b),
                                "core" => st.core_overrides.push(b),
                                _ => st.games.push(b),
                            }
                        }
                    }
                }
                "battery" => {
                    if let Some((_, tail)) = origin_split(rest) {
                        let kv = pairs(&tail);
                        let get = |k: &str| kv.iter().find(|(a, _)| a == k).and_then(|(_, v)| v.parse().ok());
                        if let (Some(w), Some(c)) = (get("warn"), get("critical")) {
                            st.battery = Some((w, c));
                        }
                    }
                }
                "charge" => {
                    if let Some((origin, tail)) = origin_split(rest) {
                        st.charge_origin = origin;
                        for (k, v) in pairs(&tail) {
                            match k.as_str() {
                                "limit" => {
                                    if let Ok(n) = v.parse() {
                                        st.charge_limit = n;
                                    }
                                }
                                "cap" => st.charge_cap = v != "off",
                                _ => {}
                            }
                        }
                    }
                }
                "shutdown" => st.battery_shutdown = rest == "on",
                "charge_pause" => st.charge_pause = rest != "off",
                // `overclock <origin> on|off`; the last word is the value
                "overclock" => st.overclock = rest.split_whitespace().last() == Some("on"),
                // `performance <origin> on|off`, the same shape
                "performance" => st.performance = rest.split_whitespace().last() == Some("on"),
                "overclock_points" => {
                    for (k, v) in pairs(rest) {
                        match k.as_str() {
                            "cpu" => st.overclock_cpu = v.parse().ok(),
                            "gpu" => st.overclock_gpu = v.parse().ok(),
                            _ => {}
                        }
                    }
                }
                "idle" => {
                    if let Some((_, tail)) = origin_split(rest) {
                        if let Some((_, v)) = pairs(&tail).into_iter().find(|(k, _)| k == "after") {
                            st.idle_after = v.parse().unwrap_or(120);
                        }
                    }
                }
                "scenario" => st.scenario = rest.to_string(),
                "current" => st.current_profile = rest.to_string(),
                "refused" => {
                    if let Some((origin, tail)) = origin_split(rest) {
                        let mut w = tail.splitn(3, ' ');
                        let kind = w.next().unwrap_or("").to_string();
                        let name = w.next().unwrap_or("-").to_string();
                        let reason = w.next().unwrap_or("").to_string();
                        st.refused.push(Refused { origin, kind, name, reason });
                    }
                }
                _ => {}
            }
        }
        st
    }

    /// Reads and parses the file; `None` when the service has not published it, or when it is
    /// not readable as the contract says (see [`PowerState::from_state_text`]).
    pub fn read(path: &Path) -> Option<PowerState> {
        std::fs::read_to_string(path).ok().and_then(|t| PowerState::from_state_text(&t))
    }

    /// The state file's text through the contract reader: `None` for a file cut in the middle,
    /// out of the format, of a version this build does not know (logged once per process) or
    /// left by a service that died (its `pid`). The lines are then read as [`PowerState::parse`].
    pub fn from_state_text(text: &str) -> Option<PowerState> {
        let mut r = reader().lock().unwrap_or_else(|e| e.into_inner());
        r.parse(text).ok().map(|_| PowerState::parse(text))
    }

    pub fn profile(&self, name: &str) -> Option<&Profile> {
        self.profiles.iter().find(|p| p.name == name)
    }

    /// `true` when a game uses this profile (`game`, or a class/core/game target).
    pub fn is_game_profile(&self, name: &str) -> bool {
        name == "game"
            || self.classes.iter().any(|b| b.profile == name)
            || self.core_overrides.iter().any(|b| b.profile == name)
            || self.games.iter().any(|b| b.profile == name)
    }

    /// The profile of one game key, when the card has a `game` line for it.
    pub fn game_profile(&self, key: &str) -> Option<&str> {
        self.games.iter().find(|b| b.name == key).map(|b| b.profile.as_str())
    }
}

/// `$LUME_RUN/power/state` (default `/run/lume/power/state`).
pub fn state_path() -> PathBuf {
    crate::paths::POWER_STATE.path()
}

/// The folder of `lume-power`: `$LUME_RUN/power`.
pub fn dir() -> PathBuf {
    crate::paths::POWER.path()
}

/// `lume-power` as a service of the contract, in this build's versions.
pub fn service() -> Service {
    Service::at("power", dir(), VERSIONS)
}

/// One reader per process, so an unknown version is logged once (the launcher reads the state at
/// every visit of the Energy screen).
fn reader() -> &'static Mutex<Reader> {
    static READER: OnceLock<Mutex<Reader>> = OnceLock::new();
    READER.get_or_init(|| {
        let prog = std::env::args()
            .next()
            .and_then(|a| Path::new(&a).file_name().map(|n| n.to_string_lossy().into_owned()))
            .unwrap_or_else(|| "lume".into());
        Mutex::new(Reader::new(service(), Box::new(move |msg| crate::log::line(&prog, msg))))
    })
}

#[cfg(test)]
pub(crate) const SAMPLE: &str = "\
console ga36
enabled default 1
cpu_freqs 120000 240000 600000 1008000
cpu_governors performance schedutil ondemand
cpu_cores 4
gpu_freqs 144000000 432000000
game_min 600000
limit image game_min=600000
profile image boot governor=performance
profile image game governor=schedutil min=600000 cores=4
profile card heavy governor=performance cores=4 min=1008000
class image nes heavy
core card snes9x2005_plus heavy
game card 0123456789abcdef heavy
battery image warn=5 critical=3
shutdown off
charge card limit=90 cap=off
idle default after=120
scenario game
current heavy
refused card profile light min 120000 below game floor 600000
";

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn parses_every_key() {
        let s = PowerState::parse(SAMPLE);
        assert_eq!(s.console, "ga36");
        assert!(s.enabled);
        assert_eq!(s.cpu_freqs, vec![120000, 240000, 600000, 1008000]);
        assert_eq!(s.cpu_governors, vec!["performance", "schedutil", "ondemand"]);
        assert_eq!(s.cpu_cores, 4);
        assert_eq!(s.gpu_freqs.len(), 2);
        assert_eq!(s.game_min, Some(600000));
        assert_eq!(s.profiles.len(), 3);
        assert_eq!(s.profile("heavy").unwrap().origin, Origin::Card);
        assert_eq!(s.profile("heavy").unwrap().get("min"), Some("1008000"));
        assert_eq!(s.classes[0], Binding { origin: Origin::Image, name: "nes".into(), profile: "heavy".into() });
        assert_eq!(s.core_overrides[0].name, "snes9x2005_plus");
        assert_eq!(s.games[0], Binding { origin: Origin::Card, name: "0123456789abcdef".into(), profile: "heavy".into() });
        assert_eq!(s.game_profile("0123456789abcdef"), Some("heavy"));
        assert_eq!(s.game_profile("ffffffffffffffff"), None);
        assert_eq!(s.battery, Some((5, 3)));
        assert_eq!(s.idle_after, 120);
        assert_eq!((s.scenario.as_str(), s.current_profile.as_str()), ("game", "heavy"));
        assert_eq!(s.refused[0].kind, "profile");
        assert_eq!(s.refused[0].name, "light");
        assert_eq!(s.refused[0].reason, "min 120000 below game floor 600000");
        assert!(s.is_game_profile("heavy") && s.is_game_profile("game") && !s.is_game_profile("boot"));
    }

    #[test]
    fn disabled_and_unknown_keys() {
        let s = PowerState::parse("enabled card 0\nfuture_key x y\nidle card after=300\n");
        assert!(!s.enabled);
        assert_eq!(s.idle_after, 300);
        assert_eq!(s.game_min, None);
    }

    #[test]
    fn charge_and_shutdown_lines() {
        let s = PowerState::parse(SAMPLE);
        assert_eq!((s.charge_limit, s.charge_cap, s.charge_origin), (90, false, Origin::Card));
        assert!(!s.battery_shutdown);
        let s = PowerState::parse("charge default limit=80 cap=on\nshutdown on\n");
        assert_eq!((s.charge_limit, s.charge_cap, s.charge_origin), (80, true, Origin::Default));
        assert!(s.battery_shutdown);
        let s = PowerState::parse("charge image limit=100 cap=on\n");
        assert_eq!((s.charge_limit, s.charge_origin), (100, Origin::Image));
    }

    #[test]
    fn charge_and_shutdown_defaults_without_the_lines() {
        let s = PowerState::parse("console ga36\n");
        assert_eq!((s.charge_limit, s.charge_cap, s.charge_origin), (80, true, Origin::Default));
        assert!(!s.battery_shutdown);
        assert!(s.charge_pause);
    }

    #[test]
    fn charge_pause_line() {
        assert!(!PowerState::parse("charge_pause off\n").charge_pause);
        assert!(PowerState::parse("charge_pause on\n").charge_pause);
    }

    #[test]
    fn overclock_lines() {
        // without the lines: off, no points
        let s = PowerState::parse(SAMPLE);
        assert!(!s.overclock);
        assert_eq!((s.overclock_cpu, s.overclock_gpu), (None, None));
        let s = PowerState::parse("overclock default off\n");
        assert!(!s.overclock);
        let s = PowerState::parse("overclock card on\noverclock_points gpu=520000000\n");
        assert!(s.overclock);
        assert_eq!((s.overclock_cpu, s.overclock_gpu), (None, Some(520000000)));
        let s = PowerState::parse("overclock image off\noverclock_points cpu=1344000 future=1\n");
        assert!(!s.overclock);
        assert_eq!((s.overclock_cpu, s.overclock_gpu), (Some(1344000), None));
        let s = PowerState::parse("overclock image off\noverclock_system image psp on\n");
        assert!(!s.overclock, "the system lines are not the global one");
    }

    #[test]
    fn performance_line() {
        assert!(!PowerState::parse(SAMPLE).performance);
        assert!(!PowerState::parse("performance default off\n").performance);
        assert!(!PowerState::parse("performance image off\n").performance);
        assert!(PowerState::parse("performance card on\n").performance);
        // the per-item lines are not the global one
        let s = PowerState::parse("performance image off\nperformance_system card psp on\n");
        assert!(!s.performance);
    }

    #[test]
    fn missing_file_is_none() {
        assert!(PowerState::read(Path::new("/nonexistent/power/state")).is_none());
    }

    /// What `lume-power` writes (pw_state_write, tests/unit/test_power_service.py checks the same
    /// lines on the shell side): the contract's first line, the service's pid, the lines of
    /// before. `pid 1` is a living process in any test environment.
    const WRITTEN: &str = "\
version 1
pid 1
console ga36
enabled default 1
overclock default off
performance default off
cpu_freqs 120000 240000 600000 1008000
cpu_governors performance schedutil
cpu_cores 4
gpu_freqs
game_min 600000
profile image game min=600000
battery default warn=10 critical=5 critical_mv=3450 ir_mohm=110
shutdown off
charge default limit=80 cap=on
charge_pause on
idle default after=120
scenario game
current game
match on
";

    #[test]
    fn the_state_of_the_service_reads_through_the_contract() {
        let s = PowerState::from_state_text(WRITTEN).expect("the service's state");
        assert_eq!(s.console, "ga36");
        assert_eq!((s.scenario.as_str(), s.current_profile.as_str()), ("game", "game"));
        assert_eq!(s.cpu_freqs.len(), 4);
        assert!(s.gpu_freqs.is_empty());
        assert_eq!(s.game_min, Some(600000));
        assert_eq!(s.battery, Some((10, 5)));
        // the contract's own lines are not power keys
        assert_eq!(PowerState::parse(WRITTEN), s);
        let st = crate::contract::State::parse(WRITTEN).unwrap();
        assert_eq!((st.version, st.get("pid")), (VERSION, Some("1")));
    }

    #[test]
    fn a_state_the_contract_refuses_is_none() {
        // the file of an older service (no version), one cut in the middle, a newer version and
        // one left by a service that died
        assert!(PowerState::from_state_text("console ga36\nscenario menu\n").is_none());
        assert!(PowerState::from_state_text(&WRITTEN[..WRITTEN.len() - 1]).is_none());
        assert!(PowerState::from_state_text(&WRITTEN.replacen("version 1", "version 2", 1)).is_none());
        let mut dead = std::process::Command::new("/bin/true").spawn().unwrap();
        let pid = dead.id();
        dead.wait().unwrap();
        assert!(PowerState::from_state_text(&WRITTEN.replacen("pid 1", &format!("pid {pid}"), 1)).is_none());
        // read from a file the same way
        let d = crate::testdir::TestDir::create("lume-powerstate-read");
        let p = d.join("state");
        std::fs::write(&p, WRITTEN).unwrap();
        assert_eq!(PowerState::read(&p).map(|s| s.console), Some("ga36".into()));
        std::fs::write(&p, "console ga36\n").unwrap();
        assert!(PowerState::read(&p).is_none());
    }

    #[test]
    fn the_service_lives_in_its_folder() {
        let s = service();
        assert_eq!(s.state_path(), state_path());
        assert_eq!(s.cmd_path(), crate::power::fifo_path());
        assert_eq!(s.dir, crate::paths::service_dir("power"));
        assert_eq!(s.versions, VERSIONS);
    }
}
