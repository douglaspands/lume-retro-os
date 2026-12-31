//! Editor of `ROMS/system/lume/power.conf` for the settings screen (openspec game-governor,
//! D16, P-85). It parses the file into raw lines, replaces or appends ONE setting, validates it
//! against the state the service publishes (`powerstate`) and writes atomically. Comments,
//! order, blank lines and lines it does not know stay byte for byte.

use crate::powerstate::PowerState;
use std::io::Write;
use std::path::Path;

/// One setting the screen may change (the grammar of docs/LOGS.md, "power.conf").
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Setting {
    Profile { name: String, params: Vec<(String, String)> },
    Class { system: String, profile: String },
    Core { core: String, profile: String },
    /// Profile of one game (D18): `key` is `power::game_key` of the ROM, never its name.
    Game { key: String, profile: String },
    /// `warn` and `critical`; the other keys of an existing `battery` line (`critical_mv`,
    /// `ir_mohm`, `shutdown`) stay as they are.
    Battery { warn: u32, critical: u32 },
    /// The `shutdown=on|off` key of the `battery` line (the automatic power off at critical),
    /// every other key of the line stays. Without a card `battery` line, `warn` and `critical`
    /// are taken from the published state.
    Shutdown(bool),
    /// The `charge` line (charge protection): `limit` 50..=100 (100: no pause), `cap` the
    /// charger's lower voltage. A `None` key is left as the line has it (or left out).
    Charge { limit: Option<u32>, cap: Option<bool> },
    /// The `overclock on|off` line (the overclock mode, overclock-and-factory-settings D2).
    Overclock(bool),
    /// The `overclock_system <system> on|off` line (D10): the overclock mode of one system.
    /// `Some` writes or replaces the line, `None` REMOVES it (the "Default" choice: the image's
    /// line of the system, else the global `overclock`).
    SystemOverclock { system: String, on: Option<bool> },
    /// The `overclock_game <key> on|off` line (the overclock mode of one game, D7): `key` is
    /// `power::game_key` of the ROM. `Some` writes or replaces the line, `None` REMOVES it
    /// (the "Default" choice: the game follows its system, then the global `overclock`).
    GameOverclock { key: String, on: Option<bool> },
    /// The `performance on|off` line (the performance mode, overclock-and-factory-settings D9):
    /// on, a game runs on the `performance` governor at the top allowed clock.
    Performance(bool),
    /// The `performance_system <system> on|off` line (D9): the mode of one system of the list.
    /// `Some` writes or replaces the line, `None` REMOVES it (the "Default" choice).
    SystemPerformance { system: String, on: Option<bool> },
    /// The `performance_game <key> on|off` line (D9): `key` is `power::game_key` of the ROM,
    /// never its name. `None` removes the line, like `GameOverclock`.
    GamePerformance { key: String, on: Option<bool> },
    Idle { after: u32 },
    Enabled(bool),
}

#[derive(Debug, PartialEq, Eq)]
pub enum ConfError {
    /// A name or value that cannot be written as one token of a line.
    BadToken(String),
    UnknownKey(String),
    NotANumber(String),
    /// A value the console does not accept (clock outside the table, governor, cores...).
    OutOfState(String),
    /// A game profile with a `min` (or `max`) below the console's game floor.
    BelowFloor { min: u32, floor: u32 },
    /// The class or core points to a profile the service does not know.
    UnknownProfile(String),
    /// The service has not published its state, so nothing can be validated.
    NoState,
}

impl Setting {
    /// The line key that identifies the setting (the one a new value replaces).
    fn key(&self) -> String {
        match self {
            Setting::Profile { name, .. } => format!("profile {name}"),
            Setting::Class { system, .. } => format!("class {system}"),
            Setting::Core { core, .. } => format!("core {core}"),
            Setting::Game { key, .. } => format!("game {key}"),
            Setting::Battery { .. } | Setting::Shutdown(_) => "battery".into(),
            Setting::Charge { .. } => "charge".into(),
            Setting::Overclock(_) => "overclock".into(),
            Setting::SystemOverclock { system, .. } => format!("overclock_system {system}"),
            Setting::GameOverclock { key, .. } => format!("overclock_game {key}"),
            Setting::Performance(_) => "performance".into(),
            Setting::SystemPerformance { system, .. } => format!("performance_system {system}"),
            Setting::GamePerformance { key, .. } => format!("performance_game {key}"),
            Setting::Idle { .. } => "idle".into(),
            Setting::Enabled(_) => "enabled".into(),
        }
    }

    fn line(&self) -> String {
        match self {
            Setting::Profile { name, params } => {
                let mut l = format!("profile {name}");
                for (k, v) in params {
                    l.push_str(&format!(" {k}={v}"));
                }
                l
            }
            Setting::Class { system, profile } => format!("class {system} {profile}"),
            Setting::Core { core, profile } => format!("core {core} {profile}"),
            Setting::Game { key, profile } => format!("game {key} {profile}"),
            Setting::Battery { .. } | Setting::Shutdown(_) | Setting::Charge { .. } => Self::merge(self, &[]),
            Setting::Overclock(on) => format!("overclock {}", onoff(*on)),
            Setting::SystemOverclock { system, on } => format!("overclock_system {system} {}", onoff(on.unwrap_or(false))),
            Setting::GameOverclock { key, on } => format!("overclock_game {key} {}", onoff(on.unwrap_or(false))),
            Setting::Performance(on) => format!("performance {}", onoff(*on)),
            Setting::SystemPerformance { system, on } => {
                format!("performance_system {system} {}", onoff(on.unwrap_or(false)))
            }
            Setting::GamePerformance { key, on } => format!("performance_game {key} {}", onoff(on.unwrap_or(false))),
            Setting::Idle { after } => format!("idle after={after}"),
            Setting::Enabled(on) => format!("enabled {}", if *on { 1 } else { 0 }),
        }
    }

    /// The `key=value` pairs a keyed-line setting writes (`None` for the other settings).
    fn updates(&self) -> Option<(&'static str, Vec<(&'static str, String)>)> {
        match self {
            Setting::Battery { warn, critical } => {
                Some(("battery", vec![("warn", warn.to_string()), ("critical", critical.to_string())]))
            }
            Setting::Shutdown(on) => Some(("battery", vec![("shutdown", onoff(*on).into())])),
            Setting::Charge { limit, cap } => {
                let mut u = Vec::new();
                if let Some(l) = limit {
                    u.push(("limit", l.to_string()));
                }
                if let Some(c) = cap {
                    u.push(("cap", onoff(*c).into()));
                }
                Some(("charge", u))
            }
            _ => None,
        }
    }

    /// The line of a keyed-line setting on top of the `key=value` words of the old line: the
    /// keys the setting writes are replaced in place or appended, every other word stays.
    /// The per-item `on|off` lines whose `None` removes them ("Default"), with their item: one
    /// line per item, the first valid one wins in the shell.
    fn item_choice(&self) -> Option<(&str, Option<bool>)> {
        match self {
            Setting::GameOverclock { key, on } | Setting::GamePerformance { key, on } => Some((key, *on)),
            Setting::SystemOverclock { system, on } | Setting::SystemPerformance { system, on } => Some((system, *on)),
            _ => None,
        }
    }

    /// Whether the item word is well formed: a game key for the game lines, one token for a
    /// system.
    fn item_ok(&self) -> bool {
        match self {
            Setting::GameOverclock { key, .. } | Setting::GamePerformance { key, .. } => crate::power::is_game_key(key),
            Setting::SystemOverclock { system, .. } | Setting::SystemPerformance { system, .. } => token_ok(system),
            _ => true,
        }
    }

    fn merge(&self, old: &[&str]) -> String {
        let (kind, ups) = self.updates().expect("keyed-line setting");
        let mut words: Vec<String> = old.iter().map(|w| w.to_string()).collect();
        for (k, v) in ups {
            let new = format!("{k}={v}");
            match words.iter().position(|w| w.split_once('=').is_some_and(|(a, _)| a == k)) {
                Some(i) => words[i] = new,
                None => words.push(new),
            }
        }
        let mut l = kind.to_string();
        for w in words {
            l.push(' ');
            l.push_str(&w);
        }
        l
    }
}

fn onoff(on: bool) -> &'static str {
    if on { "on" } else { "off" }
}

fn token_ok(s: &str) -> bool {
    !s.is_empty() && !s.chars().any(|c| c.is_whitespace() || c == '#' || c == '=' || c.is_control())
}

fn num<T: std::str::FromStr>(k: &str, v: &str) -> Result<T, ConfError> {
    v.parse().map_err(|_| ConfError::NotANumber(format!("{k}={v}")))
}

/// Validates a setting against the published state (same rules as the shell validator).
pub fn validate(setting: &Setting, st: &PowerState) -> Result<(), ConfError> {
    match setting {
        Setting::Profile { name, params } => {
            if !token_ok(name) {
                return Err(ConfError::BadToken(name.clone()));
            }
            let (mut min, mut max, mut gmin, mut gmax) = (None, None, None, None);
            // the overclock ceilings (overclock-and-factory-settings D2): max/gpu_max of a game
            // with the mode on, so the same checks
            let (mut max_oc, mut gmax_oc) = (None, None);
            for (k, v) in params {
                if !token_ok(k) || !token_ok(v) {
                    return Err(ConfError::BadToken(format!("{k}={v}")));
                }
                match k.as_str() {
                    "governor" => {
                        if !st.cpu_governors.iter().any(|g| g == v) {
                            return Err(ConfError::OutOfState(format!("governor {v}")));
                        }
                    }
                    "min" | "max" | "max_oc" => {
                        let khz: u32 = num(k, v)?;
                        if !st.cpu_freqs.is_empty() && !st.cpu_freqs.contains(&khz) {
                            return Err(ConfError::OutOfState(format!("{k}={v}")));
                        }
                        match k.as_str() {
                            "min" => min = Some(khz),
                            "max" => max = Some(khz),
                            _ => max_oc = Some(khz),
                        }
                    }
                    "cores" => {
                        let n: u32 = num(k, v)?;
                        if n < 1 || n > st.cpu_cores {
                            return Err(ConfError::OutOfState(format!("cores={v}")));
                        }
                    }
                    "gpu_min" | "gpu_max" | "gpu_max_oc" => {
                        let hz: u64 = num(k, v)?;
                        if !st.gpu_freqs.contains(&hz) {
                            return Err(ConfError::OutOfState(format!("{k}={v}")));
                        }
                        match k.as_str() {
                            "gpu_min" => gmin = Some(hz),
                            "gpu_max" => gmax = Some(hz),
                            _ => gmax_oc = Some(hz),
                        }
                    }
                    "up_threshold" | "sampling_down_factor" | "rate_limit_us" => {
                        let _: u32 = num(k, v)?;
                    }
                    "controller" => {
                        if v != "load" && v != "auto" {
                            return Err(ConfError::OutOfState(format!("controller={v}")));
                        }
                    }
                    _ => return Err(ConfError::UnknownKey(k.clone())),
                }
            }
            if let Some(floor) = st.game_min {
                if st.is_game_profile(name) {
                    if let Some(m) = min.filter(|m| *m < floor) {
                        return Err(ConfError::BelowFloor { min: m, floor });
                    }
                    if let Some(m) = max.filter(|m| *m < floor) {
                        return Err(ConfError::BelowFloor { min: m, floor });
                    }
                    if let Some(m) = max_oc.filter(|m| *m < floor) {
                        return Err(ConfError::BelowFloor { min: m, floor });
                    }
                }
            }
            if let (Some(a), Some(b)) = (min, max) {
                if a > b {
                    return Err(ConfError::OutOfState(format!("min {a} above max {b}")));
                }
            }
            if let (Some(a), Some(b)) = (min, max_oc) {
                if a > b {
                    return Err(ConfError::OutOfState(format!("min {a} above max_oc {b}")));
                }
            }
            if let (Some(a), Some(b)) = (gmin, gmax) {
                if a > b {
                    return Err(ConfError::OutOfState(format!("gpu_min {a} above gpu_max {b}")));
                }
            }
            if let (Some(a), Some(b)) = (gmin, gmax_oc) {
                if a > b {
                    return Err(ConfError::OutOfState(format!("gpu_min {a} above gpu_max_oc {b}")));
                }
            }
            Ok(())
        }
        Setting::Class { system: n, profile } | Setting::Core { core: n, profile } | Setting::Game { key: n, profile } => {
            if !token_ok(n) {
                return Err(ConfError::BadToken(n.clone()));
            }
            if matches!(setting, Setting::Game { .. }) && !crate::power::is_game_key(n) {
                return Err(ConfError::BadToken(n.clone()));
            }
            let p = st.profile(profile).ok_or_else(|| ConfError::UnknownProfile(profile.clone()))?;
            // a class/core target is a game profile: its floor must hold (the service adds a
            // missing `min`, so only an explicit lower one can break it)
            if let (Some(floor), Some(m)) = (st.game_min, p.get("min").and_then(|m| m.parse::<u32>().ok())) {
                if m < floor {
                    return Err(ConfError::BelowFloor { min: m, floor });
                }
            }
            Ok(())
        }
        Setting::Battery { warn, critical } => {
            if *warn > 100 || critical > warn {
                return Err(ConfError::OutOfState(format!("battery warn={warn} critical={critical}")));
            }
            Ok(())
        }
        Setting::Charge { limit, .. } => match limit {
            Some(l) if !(50..=100).contains(l) => Err(ConfError::OutOfState(format!("charge limit={l}"))),
            _ => Ok(()),
        },
        Setting::SystemOverclock { .. }
        | Setting::GameOverclock { .. }
        | Setting::SystemPerformance { .. }
        | Setting::GamePerformance { .. } => {
            match setting.item_choice() {
                Some((item, _)) if !setting.item_ok() => Err(ConfError::BadToken(item.to_string())),
                _ => Ok(()),
            }
        }
        Setting::Shutdown(_) | Setting::Overclock(_) | Setting::Performance(_) | Setting::Idle { .. } | Setting::Enabled(_) => {
            Ok(())
        }
    }
}

/// The file as raw lines; `to_text` gives back exactly what `parse` got.
#[derive(Debug, Clone, PartialEq, Eq, Default)]
pub struct PowerConf {
    /// Split on `\n`: a file ending in a newline ends with an empty element.
    lines: Vec<String>,
}

impl PowerConf {
    pub fn parse(text: &str) -> PowerConf {
        PowerConf { lines: text.split('\n').map(String::from).collect() }
    }

    pub fn to_text(&self) -> String {
        self.lines.join("\n")
    }

    /// Reads the file; a missing file is an empty configuration.
    pub fn load(path: &Path) -> std::io::Result<PowerConf> {
        match std::fs::read(path) {
            Ok(b) => Ok(PowerConf::parse(&String::from_utf8_lossy(&b))),
            Err(e) if e.kind() == std::io::ErrorKind::NotFound => Ok(PowerConf::parse("")),
            Err(e) => Err(e),
        }
    }

    /// The value of `key` on the last `<kind>` line of the file (`idle after=N`,
    /// `battery warn=N critical=N`), `None` when the line or the value is missing.
    fn value(&self, kind: &str, key: &str) -> Option<u32> {
        let line = self.lines.iter().rev().find(|l| Self::line_key(l).as_deref() == Some(kind))?;
        let code = line.split('#').next().unwrap_or("");
        code.split_whitespace().find_map(|w| w.strip_prefix(key)?.strip_prefix('=')?.parse().ok())
    }

    /// Seconds of the `idle after=` line (`0` switches the idle state off).
    pub fn idle_after(&self) -> Option<u32> {
        self.value("idle", "after")
    }

    /// Percent of the `battery warn=` line.
    pub fn battery_warn(&self) -> Option<u32> {
        self.value("battery", "warn")
    }

    /// The raw word of `key=` on the last `<kind>` line.
    fn word(&self, kind: &str, key: &str) -> Option<&str> {
        let line = self.lines.iter().rev().find(|l| Self::line_key(l).as_deref() == Some(kind))?;
        let code = line.split('#').next().unwrap_or("");
        code.split_whitespace().find_map(|w| w.strip_prefix(key)?.strip_prefix('='))
    }

    /// Percent of the `charge limit=` key (50..=100, no leading zero like the shell).
    pub fn charge_limit(&self) -> Option<u32> {
        let v = self.word("charge", "limit")?;
        if v.starts_with('0') || v.len() > 3 {
            return None;
        }
        v.parse().ok().filter(|l| (50..=100).contains(l))
    }

    /// The `charge cap=` key.
    pub fn charge_cap(&self) -> Option<bool> {
        match self.word("charge", "cap")? {
            "on" => Some(true),
            "off" => Some(false),
            _ => None,
        }
    }

    /// The `shutdown=` key of the `battery` line.
    pub fn battery_shutdown(&self) -> Option<bool> {
        match self.word("battery", "shutdown")? {
            "on" => Some(true),
            "off" => Some(false),
            _ => None,
        }
    }

    /// A global `<kind> on|off` line (the last one wins, exactly `on` or `off`, like the shell).
    fn global_switch(&self, kind: &str) -> Option<bool> {
        let line = self.lines.iter().rev().find(|l| Self::line_key(l).as_deref() == Some(kind))?;
        let code = line.split('#').next().unwrap_or("");
        let mut w = code.split_whitespace().skip(1);
        let v = w.next()?;
        if w.next().is_some() {
            return None;
        }
        match v {
            "on" => Some(true),
            "off" => Some(false),
            _ => None,
        }
    }

    /// The choice of one item (`<kind> <item> on|off`): `Some(true|false)` for a valid line,
    /// `None` for "Default" (no line, or only invalid ones). Like the shell validator, the first
    /// valid line of the item wins (`set` never leaves two).
    fn item_switch(&self, kind: &str, item: &str) -> Option<bool> {
        let want = format!("{kind} {item}");
        self.lines.iter().filter(|l| Self::line_key(l).as_deref() == Some(want.as_str())).find_map(|l| {
            let code = l.split('#').next().unwrap_or("");
            let w: Vec<&str> = code.split_whitespace().collect();
            match w.as_slice() {
                [_, _, "on"] => Some(true),
                [_, _, "off"] => Some(false),
                _ => None,
            }
        })
    }

    /// The `overclock on|off` line.
    pub fn overclock(&self) -> Option<bool> {
        self.global_switch("overclock")
    }

    /// The overclock choice of one system on the card (`overclock_system <system> on|off`),
    /// `None` for "Default" (the image's own file, the same format, may still have a line).
    pub fn system_overclock(&self, system: &str) -> Option<bool> {
        if !token_ok(system) {
            return None;
        }
        self.item_switch("overclock_system", system)
    }

    /// The overclock choice of one game (`overclock_game <key> on|off`), `None` for "Default".
    pub fn game_overclock(&self, key: &str) -> Option<bool> {
        if !crate::power::is_game_key(key) {
            return None;
        }
        self.item_switch("overclock_game", key)
    }

    /// The `performance on|off` line (the performance mode, D9).
    pub fn performance(&self) -> Option<bool> {
        self.global_switch("performance")
    }

    /// The performance choice of one system (`performance_system <system> on|off`), `None` for
    /// "Default".
    pub fn system_performance(&self, system: &str) -> Option<bool> {
        if !token_ok(system) {
            return None;
        }
        self.item_switch("performance_system", system)
    }

    /// The performance choice of one game (`performance_game <key> on|off`), `None` for
    /// "Default".
    pub fn game_performance(&self, key: &str) -> Option<bool> {
        if !crate::power::is_game_key(key) {
            return None;
        }
        self.item_switch("performance_game", key)
    }

    /// Key of a raw line (`profile x`, `class x`, `battery`...), `None` for comments, blanks
    /// and anything that is not a setting line.
    fn line_key(line: &str) -> Option<String> {
        let code = line.split('#').next().unwrap_or("");
        let mut w = code.split_whitespace();
        let kind = w.next()?;
        match kind {
            "profile" | "class" | "core" | "game" | "overclock_system" | "overclock_game" | "performance_system"
            | "performance_game" => {
                Some(format!("{kind} {}", w.next()?))
            }
            "battery" | "charge" | "overclock" | "performance" | "idle" | "enabled" => Some(kind.to_string()),
            _ => None,
        }
    }

    /// The two lines of a game for its copy: the ones of `from`, or none. `overclock_on`: whether a
    /// choice that turns the overclock on goes too. False when nothing changed.
    pub fn copy_game(&mut self, from: &PowerConf, from_key: &str, to_key: &str, overclock_on: bool) -> bool {
        let choices = [
            ("overclock_game", from.game_overclock(from_key).filter(|on| overclock_on || !on), self.game_overclock(to_key)),
            ("performance_game", from.game_performance(from_key), self.game_performance(to_key)),
        ];
        let mut changed = false;
        for (kind, new, old) in choices {
            if new == old {
                continue;
            }
            changed = true;
            let key = format!("{kind} {to_key}");
            self.lines.retain(|l| Self::line_key(l).as_deref() != Some(key.as_str()));
            if let Some(on) = new {
                let at = self.lines.len() - usize::from(self.lines.last().is_some_and(|l| l.is_empty()));
                self.lines.insert(at, format!("{key} {}", if on { "on" } else { "off" }));
                if self.lines.last().is_some_and(|l| !l.is_empty()) {
                    self.lines.push(String::new());
                }
            }
        }
        changed
    }

    /// Validates, then replaces the line with the same key (keeping its trailing comment) or
    /// appends a new line at the end. Nothing changes on error.
    pub fn set(&mut self, setting: &Setting, state: Option<&PowerState>) -> Result<(), ConfError> {
        if let Some((item, None)) = setting.item_choice() {
            // "Default": the item's lines go away (all of them, so the wider choice applies
            // again); needs no published state, only a well-formed item. Everything else stays.
            if !setting.item_ok() {
                return Err(ConfError::BadToken(item.to_string()));
            }
            let key = setting.key();
            self.lines.retain(|l| Self::line_key(l).as_deref() != Some(key.as_str()));
            return Ok(());
        }
        validate(setting, state.ok_or(ConfError::NoState)?)?;
        let key = setting.key();
        if setting.item_choice().is_some() {
            // one line per item: drop the repeated ones after the first (the shell takes the first)
            let mut seen = false;
            self.lines.retain(|l| {
                if Self::line_key(l).as_deref() != Some(key.as_str()) {
                    return true;
                }
                !std::mem::replace(&mut seen, true)
            });
        }
        let at = self.lines.iter().position(|l| Self::line_key(l).as_deref() == Some(key.as_str()));
        let new = if setting.updates().is_some() {
            let old_code = at.map(|i| self.lines[i].split('#').next().unwrap_or("").to_string()).unwrap_or_default();
            let mut words: Vec<&str> = old_code.split_whitespace().skip(1).collect();
            let base;
            if let Setting::Shutdown(_) = setting {
                // a card `battery` line needs warn and critical: take the ones in force
                if !words.iter().any(|w| w.starts_with("warn=")) || !words.iter().any(|w| w.starts_with("critical=")) {
                    let (w, c) = state
                        .and_then(|s| s.battery)
                        .ok_or_else(|| ConfError::OutOfState("shutdown needs a battery line".into()))?;
                    base = [format!("warn={w}"), format!("critical={c}")];
                    words.retain(|x| !x.starts_with("warn=") && !x.starts_with("critical="));
                    words.splice(0..0, base.iter().map(|s| s.as_str()));
                }
            }
            setting.merge(&words)
        } else {
            setting.line()
        };
        if let Some(i) = at {
            let old = &self.lines[i];
            let comment = old.find('#').map(|p| {
                let before = &old[..p];
                let ws = before.len() - before.trim_end().len();
                old[p - ws..].to_string()
            });
            self.lines[i] = match comment {
                Some(c) => format!("{new}{}{}", if c.starts_with(char::is_whitespace) { "" } else { " " }, c),
                None => new,
            };
        } else if self.lines.last().is_some_and(|l| l.is_empty()) {
            let at = self.lines.len() - 1;
            self.lines.insert(at, new);
        } else {
            // no final newline (or an empty file): keep the file shape and end it with one
            self.lines.push(new);
            self.lines.push(String::new());
        }
        Ok(())
    }

    /// Atomic write: a temporary file in the same directory, `fsync`, `rename`, `fsync` of the
    /// directory. A power cut leaves the old file or the new one, never half of it.
    pub fn save(&self, path: &Path) -> std::io::Result<()> {
        let dir = path.parent().filter(|d| !d.as_os_str().is_empty()).unwrap_or_else(|| Path::new("."));
        let name = path.file_name().map(|n| n.to_string_lossy().into_owned()).unwrap_or_else(|| "power.conf".into());
        let tmp = dir.join(format!(".{name}.tmp{}", std::process::id()));
        let res = (|| {
            let mut f = std::fs::OpenOptions::new().write(true).create(true).truncate(true).open(&tmp)?;
            if let Ok(meta) = std::fs::metadata(path) {
                let _ = f.set_permissions(meta.permissions());
            }
            f.write_all(self.to_text().as_bytes())?;
            f.sync_all()?;
            drop(f);
            std::fs::rename(&tmp, path)?;
            crate::atomic::settle(path)
        })();
        if res.is_err() {
            let _ = std::fs::remove_file(&tmp);
            return res;
        }
        if let Ok(d) = std::fs::File::open(dir) {
            let _ = d.sync_all();
        }
        Ok(())
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::powerstate::SAMPLE;

    const FILE: &str = "# my tuning\n\nprofile heavy governor=performance cores=4 # keep\nclass snes heavy\nfuture_line x y\nidle after=300\n";

    fn st() -> PowerState {
        PowerState::parse(SAMPLE)
    }

    fn tmpdir(name: &str) -> crate::testdir::TestDir {
        crate::testdir::TestDir::create(&format!("lume-powerconf-test-{name}"))
    }

    #[test]
    fn round_trip_is_identical() {
        for t in [FILE, "", "no newline at end", "a\r\nb\r\n", "\n\n", "# only a comment\n"] {
            assert_eq!(PowerConf::parse(t).to_text(), t);
        }
    }

    #[test]
    fn replace_keeps_comments_order_and_unknown_lines() {
        let mut c = PowerConf::parse(FILE);
        let s = Setting::Profile { name: "heavy".into(), params: vec![("governor".into(), "schedutil".into()), ("min".into(), "1008000".into()), ("cores".into(), "4".into())] };
        c.set(&s, Some(&st())).unwrap();
        assert_eq!(
            c.to_text(),
            "# my tuning\n\nprofile heavy governor=schedutil min=1008000 cores=4 # keep\nclass snes heavy\nfuture_line x y\nidle after=300\n"
        );
    }

    #[test]
    fn new_setting_is_appended_before_the_final_newline() {
        let mut c = PowerConf::parse(FILE);
        c.set(&Setting::Enabled(false), Some(&st())).unwrap();
        assert!(c.to_text().ends_with("idle after=300\nenabled 0\n"));
        let mut d = PowerConf::parse("# x");
        d.set(&Setting::Idle { after: 60 }, Some(&st())).unwrap();
        assert_eq!(d.to_text(), "# x\nidle after=60\n");
    }

    #[test]
    fn values_outside_the_state_are_refused_and_nothing_changes() {
        let mut c = PowerConf::parse(FILE);
        let bad = |k: &str, v: &str| Setting::Profile { name: "p".into(), params: vec![(k.into(), v.into())] };
        assert!(matches!(c.set(&bad("min", "700000"), Some(&st())), Err(ConfError::OutOfState(_))));
        assert!(matches!(c.set(&bad("governor", "conservative"), Some(&st())), Err(ConfError::OutOfState(_))));
        assert!(matches!(c.set(&bad("cores", "5"), Some(&st())), Err(ConfError::OutOfState(_))));
        assert!(matches!(c.set(&bad("cores", "0"), Some(&st())), Err(ConfError::OutOfState(_))));
        assert!(matches!(c.set(&bad("gpu_max", "1"), Some(&st())), Err(ConfError::OutOfState(_))));
        assert!(matches!(c.set(&bad("bogus", "1"), Some(&st())), Err(ConfError::UnknownKey(_))));
        assert!(matches!(c.set(&bad("min", "x"), Some(&st())), Err(ConfError::NotANumber(_))));
        assert!(matches!(c.set(&Setting::Class { system: "gba".into(), profile: "nope".into() }, Some(&st())), Err(ConfError::UnknownProfile(_))));
        assert!(matches!(c.set(&Setting::Battery { warn: 3, critical: 5 }, Some(&st())), Err(ConfError::OutOfState(_))));
        assert_eq!(c.set(&Setting::Idle { after: 1 }, None), Err(ConfError::NoState));
        assert_eq!(c.to_text(), FILE);
    }

    #[test]
    fn overclock_ceilings_get_the_checks_of_max_and_gpu_max() {
        let mut c = PowerConf::parse("");
        let p = |name: &str, kv: &[(&str, &str)]| Setting::Profile {
            name: name.into(),
            params: kv.iter().map(|(k, v)| (k.to_string(), v.to_string())).collect(),
        };
        // in the tables: accepted
        c.set(&p("oc", &[("max_oc", "1008000"), ("gpu_max_oc", "432000000")]), Some(&st())).unwrap();
        assert!(c.to_text().contains("profile oc max_oc=1008000 gpu_max_oc=432000000\n"));
        // out of the tables, not a number, under a min: refused like max / gpu_max
        assert!(matches!(c.set(&p("x", &[("max_oc", "700000")]), Some(&st())), Err(ConfError::OutOfState(_))));
        assert!(matches!(c.set(&p("x", &[("gpu_max_oc", "1")]), Some(&st())), Err(ConfError::OutOfState(_))));
        assert!(matches!(c.set(&p("x", &[("max_oc", "x")]), Some(&st())), Err(ConfError::NotANumber(_))));
        assert!(matches!(c.set(&p("x", &[("gpu_max_oc", "x")]), Some(&st())), Err(ConfError::NotANumber(_))));
        assert!(matches!(
            c.set(&p("x", &[("min", "1008000"), ("max_oc", "600000")]), Some(&st())),
            Err(ConfError::OutOfState(_))
        ));
        assert!(matches!(
            c.set(&p("x", &[("gpu_min", "432000000"), ("gpu_max_oc", "144000000")]), Some(&st())),
            Err(ConfError::OutOfState(_))
        ));
        // under the game floor in a game profile
        assert!(matches!(
            c.set(&p("game", &[("max_oc", "240000")]), Some(&st())),
            Err(ConfError::BelowFloor { min: 240000, floor: 600000 })
        ));
    }

    #[test]
    fn min_below_the_game_floor_is_refused_for_game_profiles_only() {
        let mut c = PowerConf::parse("");
        // `heavy` is a class target, `game` is the default game profile: floor applies
        for name in ["heavy", "game"] {
            let s = Setting::Profile { name: name.into(), params: vec![("min".into(), "240000".into())] };
            assert_eq!(c.set(&s, Some(&st())), Err(ConfError::BelowFloor { min: 240000, floor: 600000 }));
        }
        // `menu` is not a game profile: a low min is fine
        let s = Setting::Profile { name: "menu".into(), params: vec![("min".into(), "120000".into())] };
        assert!(c.set(&s, Some(&st())).is_ok());
        // above the floor is fine
        let s = Setting::Profile { name: "heavy".into(), params: vec![("min".into(), "1008000".into())] };
        assert!(c.set(&s, Some(&st())).is_ok());
    }

    #[test]
    fn per_resource_and_per_game_settings() {
        let mut c = PowerConf::parse(FILE);
        // GPU locked at one clock, CPU left to the bottleneck controller
        let s = Setting::Profile {
            name: "mine".into(),
            params: vec![("controller".into(), "auto".into()), ("gpu_min".into(), "432000000".into()), ("gpu_max".into(), "432000000".into())],
        };
        c.set(&s, Some(&st())).unwrap();
        let key = crate::power::game_key("/storage/roms/gba/x.gba");
        c.set(&Setting::Game { key: key.clone(), profile: "heavy".into() }, Some(&st())).unwrap();
        let t = c.to_text();
        assert!(t.ends_with(&format!("profile mine controller=auto gpu_min=432000000 gpu_max=432000000\ngame {key} heavy\n")));
        // replaced in place, not appended twice
        c.set(&Setting::Game { key: key.clone(), profile: "game".into() }, Some(&st())).unwrap();
        assert_eq!(c.to_text().matches(&format!("game {key}")).count(), 1);
        let bad = |k: &str, v: &str| Setting::Profile { name: "p".into(), params: vec![(k.into(), v.into())] };
        assert!(matches!(c.set(&bad("gpu_min", "1"), Some(&st())), Err(ConfError::OutOfState(_))));
        assert!(matches!(c.set(&bad("controller", "turbo"), Some(&st())), Err(ConfError::OutOfState(_))));
        let inverted = Setting::Profile {
            name: "p".into(),
            params: vec![("gpu_min".into(), "432000000".into()), ("gpu_max".into(), "144000000".into())],
        };
        assert!(matches!(c.set(&inverted, Some(&st())), Err(ConfError::OutOfState(_))));
        // a game is never written by name
        let named = Setting::Game { key: "Some-Game".into(), profile: "heavy".into() };
        assert!(matches!(c.set(&named, Some(&st())), Err(ConfError::BadToken(_))));
    }

    #[test]
    fn atomic_save_leaves_the_new_file_and_no_temporary() {
        let d = tmpdir("save");
        let p = d.join("power.conf");
        std::fs::write(&p, FILE).unwrap();
        let mut c = PowerConf::load(&p).unwrap();
        c.set(&Setting::Idle { after: 0 }, Some(&st())).unwrap();
        c.save(&p).unwrap();
        assert_eq!(std::fs::read_to_string(&p).unwrap(), FILE.replace("idle after=300", "idle after=0"));
        let names: Vec<_> = std::fs::read_dir(&d).unwrap().map(|e| e.unwrap().file_name()).collect();
        assert_eq!(names.len(), 1);
        let _ = std::fs::remove_dir_all(&d);
    }

    #[test]
    fn failed_save_keeps_the_old_file() {
        let d = tmpdir("fail");
        let p = d.join("power.conf");
        std::fs::write(&p, FILE).unwrap();
        // renaming a file over a directory fails after the temporary was written
        let target = d.join("dirtarget");
        std::fs::create_dir(&target).unwrap();
        assert!(PowerConf::parse("x\n").save(&target).is_err());
        assert_eq!(std::fs::read_to_string(&p).unwrap(), FILE);
        assert!(!d.join(format!(".dirtarget.tmp{}", std::process::id())).exists());
        // a missing directory fails without creating anything
        assert!(PowerConf::parse("x\n").save(&d.join("no/such/power.conf")).is_err());
        let _ = std::fs::remove_dir_all(&d);
    }

    #[test]
    fn idle_and_battery_values_are_read_back() {
        let c = PowerConf::parse("# x\nidle after=45 # note\nbattery warn=8 critical=3\n");
        assert_eq!((c.idle_after(), c.battery_warn()), (Some(45), Some(8)));
        let c = PowerConf::parse("idle after=0\n");
        assert_eq!((c.idle_after(), c.battery_warn()), (Some(0), None));
        assert_eq!(PowerConf::parse("idle after=x\n").idle_after(), None);
        assert_eq!(PowerConf::parse("").idle_after(), None);
    }

    const CARD: &str = "# mine\nbattery warn=8 critical=3 critical_mv=3500 # keep\n\ncharge limit=90 cap=off\nfuture x\n";

    #[test]
    fn charge_is_set_key_by_key_keeping_the_rest() {
        let mut c = PowerConf::parse(CARD);
        c.set(&Setting::Charge { limit: Some(70), cap: None }, Some(&st())).unwrap();
        assert_eq!(c.to_text(), CARD.replace("limit=90", "limit=70"));
        c.set(&Setting::Charge { limit: None, cap: Some(true) }, Some(&st())).unwrap();
        assert_eq!(c.to_text(), CARD.replace("limit=90 cap=off", "limit=70 cap=on"));
        assert_eq!((c.charge_limit(), c.charge_cap()), (Some(70), Some(true)));
        c.set(&Setting::Charge { limit: Some(100), cap: Some(false) }, Some(&st())).unwrap();
        assert_eq!((c.charge_limit(), c.charge_cap()), (Some(100), Some(false)));
        // a new line is appended
        let mut d = PowerConf::parse("# x\n");
        d.set(&Setting::Charge { limit: Some(60), cap: Some(true) }, Some(&st())).unwrap();
        assert_eq!(d.to_text(), "# x\ncharge limit=60 cap=on\n");
        assert_eq!(PowerConf::parse("").charge_limit(), None);
    }

    #[test]
    fn invalid_charge_values_are_refused() {
        let mut c = PowerConf::parse(CARD);
        for l in [0, 40, 49, 101, 1000] {
            let r = c.set(&Setting::Charge { limit: Some(l), cap: None }, Some(&st()));
            assert!(matches!(r, Err(ConfError::OutOfState(_))), "limit {l}");
        }
        assert_eq!(c.to_text(), CARD);
        // text read back follows the shell: no leading zero, 50..100, exactly on|off
        for t in ["charge limit=080\n", "charge limit=40\n", "charge limit=101\n", "charge limit=x\n"] {
            assert_eq!(PowerConf::parse(t).charge_limit(), None, "{t}");
        }
        for t in ["charge cap=yes\n", "charge cap=ON\n", "charge cap=\n"] {
            assert_eq!(PowerConf::parse(t).charge_cap(), None, "{t}");
        }
        assert_eq!(PowerConf::parse("battery warn=5 critical=3 shutdown=maybe\n").battery_shutdown(), None);
    }

    #[test]
    fn shutdown_keeps_the_other_battery_keys() {
        let mut c = PowerConf::parse(CARD);
        c.set(&Setting::Shutdown(true), Some(&st())).unwrap();
        assert_eq!(c.battery_shutdown(), Some(true));
        assert_eq!(c.to_text(), CARD.replace("critical_mv=3500", "critical_mv=3500 shutdown=on"));
        c.set(&Setting::Shutdown(false), Some(&st())).unwrap();
        assert_eq!(c.battery_shutdown(), Some(false));
        assert_eq!(c.battery_warn(), Some(8));
        // warn and critical changes keep shutdown and the voltage
        c.set(&Setting::Battery { warn: 10, critical: 4 }, Some(&st())).unwrap();
        assert_eq!(c.to_text(), CARD.replace("warn=8 critical=3 critical_mv=3500", "warn=10 critical=4 critical_mv=3500 shutdown=off"));
    }

    #[test]
    fn shutdown_without_a_card_battery_line_uses_the_state_levels() {
        let mut c = PowerConf::parse("# x\n");
        c.set(&Setting::Shutdown(true), Some(&st())).unwrap();
        assert_eq!(c.to_text(), "# x\nbattery warn=5 critical=3 shutdown=on\n");
        // no battery levels anywhere: nothing can be written
        let mut none = st();
        none.battery = None;
        let mut d = PowerConf::parse("# x\n");
        assert!(matches!(d.set(&Setting::Shutdown(true), Some(&none)), Err(ConfError::OutOfState(_))));
        assert_eq!(d.to_text(), "# x\n");
    }

    #[test]
    fn overclock_is_set_keeping_the_rest_of_the_file() {
        let mut c = PowerConf::parse(CARD);
        assert_eq!(c.overclock(), None);
        // a new line is appended before the final newline, the rest stays byte for byte
        c.set(&Setting::Overclock(true), Some(&st())).unwrap();
        assert_eq!(c.to_text(), format!("{CARD}overclock on\n"));
        assert_eq!(c.overclock(), Some(true));
        // replaced in place, keeping the trailing comment, not appended twice
        let mut d = PowerConf::parse("# mine\noverclock on # fast\nfuture x\ncharge limit=90\n");
        d.set(&Setting::Overclock(false), Some(&st())).unwrap();
        assert_eq!(d.to_text(), "# mine\noverclock off # fast\nfuture x\ncharge limit=90\n");
        assert_eq!(d.overclock(), Some(false));
        // an invalid line reads as unset
        for t in ["overclock yes\n", "overclock ON\n", "overclock\n", "overclock on off\n"] {
            assert_eq!(PowerConf::parse(t).overclock(), None, "{t}");
        }
        // needs the published state like every setting
        assert_eq!(c.set(&Setting::Overclock(false), None), Err(ConfError::NoState));
    }

    fn go(key: &str, on: Option<bool>) -> Setting {
        Setting::GameOverclock { key: key.into(), on }
    }

    #[test]
    fn game_overclock_is_written_replaced_and_removed_keeping_the_rest() {
        const A: &str = "0123456789abcdef";
        const B: &str = "fedcba9876543210";
        let mut c = PowerConf::parse(CARD);
        assert_eq!(c.game_overclock(A), None);
        // a new line is appended before the final newline, the rest stays byte for byte
        c.set(&go(A, Some(true)), Some(&st())).unwrap();
        assert_eq!(c.to_text(), format!("{CARD}overclock_game {A} on\n"));
        assert_eq!(c.game_overclock(A), Some(true));
        assert_eq!(c.game_overclock(B), None);
        // another game gets its own line; the first stays
        c.set(&go(B, Some(false)), Some(&st())).unwrap();
        assert_eq!(c.to_text(), format!("{CARD}overclock_game {A} on\noverclock_game {B} off\n"));
        // replaced in place, keeping the trailing comment, not appended twice; the global line is untouched
        c.set(&Setting::Overclock(true), Some(&st())).unwrap();
        c.set(&go(A, Some(false)), Some(&st())).unwrap();
        assert_eq!(
            c.to_text(),
            format!("{CARD}overclock_game {A} off\noverclock_game {B} off\noverclock on\n")
        );
        assert_eq!(c.game_overclock(A), Some(false));
        assert_eq!(c.overclock(), Some(true));
        let mut d = PowerConf::parse(&format!("# mine\noverclock_game {A} on # fast\nfuture x\n"));
        d.set(&go(A, Some(false)), Some(&st())).unwrap();
        assert_eq!(d.to_text(), format!("# mine\noverclock_game {A} off # fast\nfuture x\n"));
        // Default removes only that game's line
        c.set(&go(A, None), None).unwrap();
        assert_eq!(c.to_text(), format!("{CARD}overclock_game {B} off\noverclock on\n"));
        assert_eq!(c.game_overclock(A), None);
        assert_eq!(c.game_overclock(B), Some(false));
        c.set(&go(B, None), None).unwrap();
        c.set(&Setting::Overclock(false), Some(&st())).unwrap();
        assert_eq!(c.to_text(), format!("{CARD}overclock off\n"));
        // removing a line that is not there changes nothing
        let mut e = PowerConf::parse(CARD);
        e.set(&go(A, None), None).unwrap();
        assert_eq!(e.to_text(), CARD);
        // duplicates collapse into the first line on write, and all go on removal
        let dup = format!("overclock_game {A} on\nfuture x\noverclock_game {A} off\n");
        let mut f = PowerConf::parse(&dup);
        assert_eq!(f.game_overclock(A), Some(true));
        f.set(&go(A, Some(false)), Some(&st())).unwrap();
        assert_eq!(f.to_text(), format!("overclock_game {A} off\nfuture x\n"));
        let mut g = PowerConf::parse(&dup);
        g.set(&go(A, None), None).unwrap();
        assert_eq!(g.to_text(), "future x\n");
    }

    #[test]
    fn system_overclock_is_written_replaced_and_removed_apart_from_the_other_lines() {
        let sys = |on| Setting::SystemOverclock { system: "psp".into(), on };
        let mut c = PowerConf::parse("overclock off\nperformance_system psp on\noverclock_system n64 on\n");
        assert_eq!((c.system_overclock("psp"), c.system_overclock("n64")), (None, Some(true)));
        c.set(&sys(Some(false)), Some(&st())).unwrap();
        assert_eq!(c.to_text(), "overclock off\nperformance_system psp on\noverclock_system n64 on\noverclock_system psp off\n");
        assert_eq!((c.system_overclock("psp"), c.system_performance("psp"), c.overclock()), (Some(false), Some(true), Some(false)));
        c.set(&sys(None), None).unwrap(); // "Default": the line goes away
        assert_eq!(c.to_text(), "overclock off\nperformance_system psp on\noverclock_system n64 on\n");
        assert!(matches!(
            c.set(&Setting::SystemOverclock { system: "a b".into(), on: Some(true) }, Some(&st())),
            Err(ConfError::BadToken(_))
        ));
    }

    #[test]
    fn game_overclock_refuses_a_bad_key_and_reads_invalid_lines_as_default() {
        let mut c = PowerConf::parse(CARD);
        for k in ["", "short", "0123456789ABCDEF", "0123456789abcdeg", "0123456789abcdef0", "my game name"] {
            assert_eq!(c.set(&go(k, Some(true)), Some(&st())), Err(ConfError::BadToken(k.into())), "{k}");
            assert_eq!(c.set(&go(k, None), None), Err(ConfError::BadToken(k.into())), "{k}");
        }
        assert_eq!(c.to_text(), CARD);
        // writing needs the published state like every setting
        assert_eq!(c.set(&go("0123456789abcdef", Some(true)), None), Err(ConfError::NoState));
        // invalid lines read as Default; a valid line after an invalid one still counts (the shell skips the bad one)
        for t in [
            "overclock_game 0123456789abcdef yes\n",
            "overclock_game 0123456789abcdef ON\n",
            "overclock_game 0123456789abcdef\n",
            "overclock_game 0123456789abcdef on off\n",
        ] {
            assert_eq!(PowerConf::parse(t).game_overclock("0123456789abcdef"), None, "{t}");
        }
        let c = PowerConf::parse("overclock_game 0123456789abcdef maybe\noverclock_game 0123456789abcdef on\n");
        assert_eq!(c.game_overclock("0123456789abcdef"), Some(true));
        assert_eq!(c.game_overclock("not-a-key"), None);
    }

    #[test]
    fn performance_lines_are_written_replaced_and_removed_keeping_the_rest() {
        const A: &str = "0123456789abcdef";
        let mut c = PowerConf::parse(CARD);
        assert_eq!((c.performance(), c.system_performance("psp"), c.game_performance(A)), (None, None, None));
        c.set(&Setting::Performance(true), Some(&st())).unwrap();
        c.set(&Setting::SystemPerformance { system: "psp".into(), on: Some(true) }, Some(&st())).unwrap();
        c.set(&Setting::GamePerformance { key: A.into(), on: Some(false) }, Some(&st())).unwrap();
        assert_eq!(
            c.to_text(),
            format!("{CARD}performance on\nperformance_system psp on\nperformance_game {A} off\n")
        );
        assert_eq!((c.performance(), c.system_performance("psp"), c.game_performance(A)), (Some(true), Some(true), Some(false)));
        assert_eq!(c.system_performance("n64"), None);
        // the overclock lines are other lines: same item, nothing shared
        c.set(&go(A, Some(true)), Some(&st())).unwrap();
        assert_eq!((c.game_overclock(A), c.game_performance(A)), (Some(true), Some(false)));
        // replaced in place, keeping the trailing comment
        let mut d = PowerConf::parse("# mine\nperformance_system psp off # hot\nperformance off\n");
        d.set(&Setting::SystemPerformance { system: "psp".into(), on: Some(true) }, Some(&st())).unwrap();
        d.set(&Setting::Performance(true), Some(&st())).unwrap();
        assert_eq!(d.to_text(), "# mine\nperformance_system psp on # hot\nperformance on\n");
        // Default removes only that item's lines, without the published state
        c.set(&Setting::SystemPerformance { system: "psp".into(), on: None }, None).unwrap();
        c.set(&Setting::GamePerformance { key: A.into(), on: None }, None).unwrap();
        assert_eq!(c.to_text(), format!("{CARD}performance on\noverclock_game {A} on\n"));
        // the global line and an on/off needs the state like every setting
        assert_eq!(c.set(&Setting::Performance(false), None), Err(ConfError::NoState));
        // invalid lines read as Default (or unset for the global one)
        for t in ["performance yes\n", "performance\n", "performance on off\n"] {
            assert_eq!(PowerConf::parse(t).performance(), None, "{t}");
        }
        for t in ["performance_system psp ON\n", "performance_system psp\n", "performance_system psp on x\n"] {
            assert_eq!(PowerConf::parse(t).system_performance("psp"), None, "{t}");
        }
        let dup = PowerConf::parse("performance_game 0123456789abcdef maybe\nperformance_game 0123456789abcdef on\n");
        assert_eq!(dup.game_performance(A), Some(true));
    }

    #[test]
    fn performance_refuses_a_bad_key_or_system() {
        let mut c = PowerConf::parse(CARD);
        for k in ["", "short", "0123456789ABCDEF", "my game name"] {
            let s = Setting::GamePerformance { key: k.into(), on: Some(true) };
            assert_eq!(c.set(&s, Some(&st())), Err(ConfError::BadToken(k.into())), "{k}");
            let s = Setting::GamePerformance { key: k.into(), on: None };
            assert_eq!(c.set(&s, None), Err(ConfError::BadToken(k.into())), "{k}");
        }
        for s in ["", "two words", "a=b", "x#y"] {
            let set = Setting::SystemPerformance { system: s.into(), on: Some(true) };
            assert_eq!(c.set(&set, Some(&st())), Err(ConfError::BadToken(s.into())), "{s}");
        }
        assert_eq!(c.to_text(), CARD);
        assert_eq!(c.game_performance("not-a-key"), None);
    }

    #[test]
    fn missing_file_loads_empty() {
        assert_eq!(PowerConf::load(Path::new("/nonexistent/power.conf")).unwrap().to_text(), "");
    }
}
