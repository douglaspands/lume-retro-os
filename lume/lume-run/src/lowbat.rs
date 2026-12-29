//! The low battery notice over a game (the user's request of 2026-12-23): at the power
//! service's warning level (`battery warn=`, 10% by default), once per discharge, lume-menu's
//! notice at the bottom left ("Low battery 10%" / "Connect the charger"), over the game that
//! keeps running, gone after NOTICE_MS. It looks the same over every runner (RetroArch, PPSSPP,
//! the ports); lume-power only sends its RetroArch message when no game of lume-run is open.
//!
//! One sysfs read every CHECK_EVERY while a game runs: the capacity and the status of the
//! battery, and the warning level from the power service's state.

use std::fs;
use std::path::{Path, PathBuf};
use std::time::{Duration, Instant};

/// How often the battery is read during a game.
pub const CHECK_EVERY: Duration = Duration::from_secs(30);
/// How long the notice stays.
pub const NOTICE_MS: u32 = 6000;
/// The level when the power service says none (its default, P-122).
const DEFAULT_WARN: u32 = 10;

pub struct LowBattery {
    /// the sysfs root (`/`, a test tree)
    root: PathBuf,
    power_state: PathBuf,
    next: Instant,
    /// warned in this discharge: again only after a charge or above the level
    warned: bool,
    battery: Option<Option<PathBuf>>,
}

impl LowBattery {
    pub fn new(root: &Path, power_state: &Path, now: Instant) -> LowBattery {
        // the first look at once: a game opened already low says so
        LowBattery { root: root.into(), power_state: power_state.into(), next: now, warned: false, battery: None }
    }

    /// When the next look is due.
    pub fn wake(&self) -> Instant {
        self.next
    }

    fn find_battery(&self) -> Option<PathBuf> {
        let dir = self.root.join("sys/class/power_supply");
        let mut entries: Vec<PathBuf> = fs::read_dir(dir).ok()?.flatten().map(|e| e.path()).collect();
        entries.sort();
        entries.into_iter().find(|p| fs::read_to_string(p.join("type")).is_ok_and(|t| t.trim() == "Battery"))
    }

    fn warn_level(&self) -> u32 {
        lume_core::powerstate::PowerState::read(&self.power_state).and_then(|s| s.battery).map_or(DEFAULT_WARN, |(w, _)| w)
    }

    /// The percent to warn about when the notice is due now (at most once per discharge).
    pub fn check(&mut self, now: Instant) -> Option<u32> {
        if now < self.next {
            return None;
        }
        self.next = now + CHECK_EVERY;
        if self.battery.is_none() {
            self.battery = Some(self.find_battery());
        }
        let d = self.battery.clone().flatten()?;
        let cap: u32 = fs::read_to_string(d.join("capacity")).ok()?.trim().parse().ok()?;
        let status = fs::read_to_string(d.join("status")).unwrap_or_default();
        let discharging = !matches!(status.trim(), "Charging" | "Full");
        if !discharging || cap > self.warn_level() {
            self.warned = false;
            return None;
        }
        if self.warned {
            return None;
        }
        self.warned = true;
        Some(cap.min(100))
    }
}

/// The notice of a sleep that waits for a job on card 2 (second-card D12): the button did work.
pub fn sleep_waits(lang: &str) -> crate::slots::Notice {
    use lume_core::gametext::Text;
    said(lang, Text::SleepWaitT, Text::SleepWaitX)
}

/// A new tap of the button cancelled it.
pub fn sleep_cancelled(lang: &str) -> crate::slots::Notice {
    use lume_core::gametext::Text;
    said(lang, Text::SleepOffT, Text::SleepOffX)
}

fn said(lang: &str, title: lume_core::gametext::Text, sub: lume_core::gametext::Text) -> crate::slots::Notice {
    use lume_core::gametext::text;
    crate::slots::Notice { kind: crate::slots::Kind::Ok, ms: NOTICE_MS, title: text(lang, title, ""), sub: text(lang, sub, ""), pic: None }
}

/// The notice for `pct` in `lang`.
pub fn notice(lang: &str, pct: u32) -> crate::slots::Notice {
    use lume_core::gametext::{text, Text};
    crate::slots::Notice {
        kind: crate::slots::Kind::Fail,
        ms: NOTICE_MS,
        title: text(lang, Text::LowBattery, &pct.to_string()),
        sub: text(lang, Text::ConnectCharger, ""),
        pic: None,
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn tree(name: &str) -> lume_core::testdir::TestDir {
        let d = lume_core::testdir::TestDir::create(&format!("lume-run-lowbat-{name}"));
        let b = d.join("sys/class/power_supply/battery");
        fs::create_dir_all(&b).unwrap();
        fs::write(b.join("type"), "Battery\n").unwrap();
        let ac = d.join("sys/class/power_supply/ac");
        fs::create_dir_all(&ac).unwrap();
        fs::write(ac.join("type"), "Mains\n").unwrap();
        d
    }

    fn set(d: &Path, cap: u32, status: &str) {
        let b = d.join("sys/class/power_supply/battery");
        fs::write(b.join("capacity"), format!("{cap}\n")).unwrap();
        fs::write(b.join("status"), format!("{status}\n")).unwrap();
    }

    #[test]
    fn once_per_discharge_at_the_service_level() {
        let d = tree("once");
        let state = d.join("power-state");
        fs::write(&state, "version 1\nbattery image warn=15 critical=5\n").unwrap();
        let t = Instant::now();
        let mut lb = LowBattery::new(&d, &state, t);
        set(&d, 40, "Discharging");
        assert_eq!(lb.check(t), None);
        // not before its time
        set(&d, 14, "Discharging");
        assert_eq!(lb.check(t + Duration::from_secs(10)), None);
        assert_eq!(lb.check(t + CHECK_EVERY), Some(14), "the service's level, 15");
        // once per discharge
        set(&d, 12, "Discharging");
        assert_eq!(lb.check(t + CHECK_EVERY * 2), None);
        // charged, then discharging under the level again: again
        set(&d, 12, "Charging");
        assert_eq!(lb.check(t + CHECK_EVERY * 3), None);
        set(&d, 11, "Discharging");
        assert_eq!(lb.check(t + CHECK_EVERY * 4), Some(11));
        assert_eq!(lb.wake(), t + CHECK_EVERY * 5);
    }

    #[test]
    fn the_default_level_and_no_battery() {
        let d = tree("default");
        let t = Instant::now();
        let mut lb = LowBattery::new(&d, &d.join("missing"), t);
        set(&d, 10, "Discharging");
        assert_eq!(lb.check(t), Some(10), "10% when the service says nothing");
        let e = lume_core::testdir::TestDir::create("lume-run-lowbat-none");
        let mut none = LowBattery::new(&e, &e.join("missing"), t);
        assert_eq!(none.check(t), None);
    }

    #[test]
    fn the_notice_in_three_languages() {
        assert_eq!(notice("pt", 10).line(), "note fail 6000 Bateria fraca 10%|Ligue o carregador|");
        assert_eq!(notice("en", 8).line(), "note fail 6000 Low battery 8%|Connect the charger|");
        assert_eq!(notice("es", 9).title, "Batería baja 9%");
        assert_eq!(sleep_waits("pt").line(), "note ok 6000 Cartão 2 em uso: dorme ao terminar|Toque no botão de novo para cancelar|");
        assert_eq!(sleep_cancelled("pt").line(), "note ok 6000 O console não vai mais dormir|Pedido cancelado|");
        assert_eq!(sleep_waits("en").line(), "note ok 6000 Card 2 in use: sleeps when it ends|Tap the button again to cancel|");
        assert_eq!(sleep_cancelled("en").line(), "note ok 6000 The console will not sleep any more|Request cancelled|");
        assert_eq!(sleep_waits("es").line(), "note ok 6000 Tarjeta 2 en uso: se duerme al terminar|Pulsa el botón otra vez para cancelar|");
        assert_eq!(sleep_cancelled("es").line(), "note ok 6000 La consola ya no se dormirá|Petición cancelada|");
    }
}
