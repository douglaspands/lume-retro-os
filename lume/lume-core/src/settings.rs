//! Launcher settings (`ROMS/system/lume/settings.toml`, lume-launcher D6, D10): language,
//! theme, the display options (the battery's percent). Unknown or invalid values fall back to
//! the default, so an old or hand-edited file never stops the launcher.

use std::io;
use std::path::Path;

use serde::{Deserialize, Serialize};

pub const LANGUAGES: &[&str] = &["en", "pt", "es"];

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(default)]
pub struct Settings {
    pub language: String,
    /// theme id; empty: the default theme of the image (themes/base.toml)
    pub theme: String,
    /// Display: the battery's percent next to its icon in the status bar
    pub battery_percent: bool,
    /// Display: "Show clock" (launcher-adjustments 3.1, 15.6), on from the factory; the clock
    /// still waits for the mark of a real time source (`clock::clock_was_set`). Read by
    /// lume-ui and by lume-run (the time in the header of the Lume menu over a game).
    pub show_clock: bool,
    /// Wi-Fi: SSH over the Wi-Fi network, key only (lume-launcher D18); off from the factory.
    /// The root service lume-ssh-wifi reads it from this file.
    pub ssh_wifi: bool,
    /// The USB option (lume-link D13): SSH, file copies and MTP over the USB cable, on from the
    /// factory; off, the cable only serves the link between consoles. The root service lume-usb
    /// (usb-gadget) reads it from this file, off only for a top-level `usb_ssh = false` in a
    /// well-formed file; `load_or` reads it the same way, so the screen never shows another
    /// state than the one in force.
    pub usb_ssh: bool,
    /// "Advanced mode" (launcher-adjustments 8.2, P-101), off from the factory: the full
    /// RetroArch menu during a game, its own notifications and the Settings' RetroArch item.
    /// The RetroArch frontend script reads it from this file at every start (the next game).
    pub advanced_mode: bool,
    /// Energy: "Suspend when idle" (launcher-adjustments 18.1), on from the factory.
    pub idle_suspend: bool,
    /// Energy: "Suspend after", in minutes counted from the idle state ([`SUSPEND_AFTER`]); read
    /// it with [`Settings::suspend_after`], which refuses a value edited by hand.
    pub idle_suspend_min: u32,
    /// Display: the look of the screen colours ([`crate::colors::LOOKS`]); read it with
    /// [`Settings::color_look`], which refuses an unknown one
    pub color: String,
    /// The adjustments of the "Custom" look, from -10 to 10; kept while another look is chosen
    pub color_saturation: i8,
    pub color_contrast: i8,
    pub color_temperature: i8,
}

/// The choices of "Suspend after", in minutes, and the factory one (the user, 2026-12-19).
pub const SUSPEND_AFTER: [u32; 4] = [5, 10, 15, 30];
pub const SUSPEND_AFTER_DEFAULT: u32 = 5;

impl Default for Settings {
    fn default() -> Self {
        Settings {
            language: "en".into(),
            theme: String::new(),
            battery_percent: true,
            show_clock: true,
            ssh_wifi: false,
            usb_ssh: true,
            advanced_mode: false,
            idle_suspend: true,
            idle_suspend_min: SUSPEND_AFTER_DEFAULT,
            color: crate::colors::FACTORY.into(),
            color_saturation: 0,
            color_contrast: 0,
            color_temperature: 0,
        }
    }
}

impl Settings {
    /// The minutes of "Suspend after": one of [`SUSPEND_AFTER`], else the factory value.
    pub fn suspend_after(&self) -> u32 {
        if SUSPEND_AFTER.contains(&self.idle_suspend_min) { self.idle_suspend_min } else { SUSPEND_AFTER_DEFAULT }
    }

    /// The chosen look, as its place in [`crate::colors::LOOKS`]; the factory one when unknown.
    pub fn color_look(&self) -> usize {
        crate::colors::LOOKS.iter().position(|l| l.0 == self.color).unwrap_or(0)
    }

    /// The adjustments of the "Custom" look, inside their limits.
    pub fn color_custom(&self) -> crate::colors::Adjust {
        let fit = |v: i8| v.clamp(-crate::colors::MAX, crate::colors::MAX);
        crate::colors::Adjust {
            saturation: fit(self.color_saturation),
            contrast: fit(self.color_contrast),
            temperature: fit(self.color_temperature),
        }
    }

    /// The next (`dir` +1) or previous (-1) choice of "Suspend after", wrapping.
    pub fn suspend_after_step(&self, dir: i32) -> u32 {
        let n = SUSPEND_AFTER.len() as i32;
        let i = SUSPEND_AFTER.iter().position(|m| *m == self.suspend_after()).unwrap_or(0) as i32;
        SUSPEND_AFTER[(i + dir).rem_euclid(n) as usize]
    }

    /// The settings of the file; without a valid `language` in it, the build's language (the
    /// factory RetroArch config, `lume build --lang`), English without one.
    pub fn load(path: &Path) -> Settings {
        Settings::load_or(path, || build_language(&crate::paths::retroarch_factory_cfg()))
    }

    /// `load` with the language used when the file names none (read only then).
    pub fn load_or(path: &Path, default_language: impl FnOnce() -> &'static str) -> Settings {
        let text = std::fs::read_to_string(path).ok();
        let table = text.as_deref().and_then(|t| toml::from_str::<toml::Table>(t).ok());
        let explicit = table
            .as_ref()
            .and_then(|t| t.get("language").and_then(|v| v.as_str().map(String::from)))
            .filter(|l| LANGUAGES.contains(&l.as_str()));
        let mut s: Settings = text.and_then(|t| toml::from_str(&t).ok()).unwrap_or_default();
        // on its own: a wrong type in another key puts every other setting back to the default,
        // but usb-gadget still obeys this one
        s.usb_ssh = table.and_then(|t| t.get("usb_ssh").and_then(|v| v.as_bool())).unwrap_or(true);
        s.language = match explicit {
            Some(l) => l,
            None => default_language().into(),
        };
        s
    }

    pub fn save(&self, path: &Path) -> io::Result<()> {
        crate::atomic::write(path, toml::to_string(self).expect("settings serialize").as_bytes())
    }
}

/// RetroArch `user_language` value of a launcher language (RETRO_LANGUAGE_*: 0 English,
/// 3 Spanish, 7 Portuguese of Brazil), the same mapping as `lume_tool.lang`.
pub fn retroarch_language(lang: &str) -> u32 {
    match lang {
        "es" => 3,
        "pt" => 7,
        _ => 0,
    }
}

/// Launcher language of a RetroArch `user_language` value: 7 and 8 (Portuguese of Brazil and
/// of Portugal) use the Portuguese texts, 3 the Spanish ones, any other value English. The
/// same table as `ui_lang` in lib.sh.
pub fn language_of_retroarch(value: u32) -> &'static str {
    match value {
        7 | 8 => "pt",
        3 => "es",
        _ => "en",
    }
}

/// The `user_language` value of a RetroArch config text (`user_language = "N"`, quotes
/// optional; the last line wins, as RetroArch reads it); None without a valid one.
pub fn retroarch_language_in(text: &str) -> Option<u32> {
    text.lines()
        .filter_map(|l| {
            let (k, v) = l.split_once('=')?;
            (k.trim() == "user_language").then(|| v.trim().trim_matches('"').parse().ok())?
        })
        .last()
}

/// The build's language: the `user_language` of the factory RetroArch config, English when
/// the file or the line is missing.
pub fn build_language(factory_cfg: &Path) -> &'static str {
    let v = std::fs::read_to_string(factory_cfg).ok().and_then(|t| retroarch_language_in(&t));
    language_of_retroarch(v.unwrap_or(0))
}

/// Writes `user_language` into the user's RetroArch config, atomically (every `user_language`
/// line replaced in place, appended when missing), so the next game and the system messages
/// follow the launcher language (lume-launcher D10).
pub fn set_retroarch_language(cfg: &Path, value: u32) -> io::Result<()> {
    let text = std::fs::read_to_string(cfg).unwrap_or_default();
    let line = format!("user_language = \"{value}\"");
    let mut found = false;
    let mut out: Vec<String> = text
        .lines()
        .map(|l| {
            if l.split('=').next().map(str::trim) == Some("user_language") {
                found = true;
                line.clone()
            } else {
                l.to_string()
            }
        })
        .collect();
    if !found {
        out.push(line);
    }
    crate::atomic::write(cfg, (out.join("\n") + "\n").as_bytes())
}

/// What `reconcile_retroarch_language` did.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Reconciled {
    /// the config already had the launcher's value: nothing written
    Equal,
    /// no config yet: nothing written (the frontend script makes it from the factory copy,
    /// which carries the build's language, the launcher's default)
    NoConfig,
    /// `user_language` rewritten (`from`: the old value, None when the line was missing)
    Rewritten { from: Option<u32>, to: u32 },
}

/// The launcher language rules, RetroArch follows (launcher-adjustments 9.1): when the
/// config's `user_language` is not the value of `lang` (a factory-restored config, a card
/// from another console, a change made in RetroArch's own menu), it is rewritten with
/// `set_retroarch_language`. Equal, nothing is written.
pub fn reconcile_retroarch_language(cfg: &Path, lang: &str) -> io::Result<Reconciled> {
    let text = match std::fs::read_to_string(cfg) {
        Ok(t) => t,
        Err(e) if e.kind() == io::ErrorKind::NotFound => return Ok(Reconciled::NoConfig),
        Err(e) => return Err(e),
    };
    let want = retroarch_language(lang);
    let have = retroarch_language_in(&text);
    // the value of `lang` exactly: 8 (Portugal) is rewritten for a launcher in pt (7)
    if have == Some(want) {
        return Ok(Reconciled::Equal);
    }
    set_retroarch_language(cfg, want)?;
    Ok(Reconciled::Rewritten { from: have, to: want })
}

/// `reconcile_retroarch_language` with its log line (one when it wrote or failed, none
/// when equal), for the launcher start (lume-ui) and before each RetroArch run (lume-run).
pub fn reconcile_and_log(program: &str, cfg: &Path, lang: &str) {
    match reconcile_retroarch_language(cfg, lang) {
        Ok(Reconciled::Rewritten { from, to }) => {
            let from = from.map(|v| v.to_string()).unwrap_or_else(|| "none".into());
            crate::log::line(program, &format!("RetroArch user_language {from} -> {to} (launcher language {lang})"));
        }
        Ok(_) => {}
        Err(e) => crate::log::line(program, &format!("RetroArch language not reconciled: {e}")),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn round_trip_and_fallbacks() {
        let p = crate::testdir::TestDir::new("lume-settings-file.toml");
        let s = Settings { language: "es".into(), ..Default::default() };
        s.save(&p).unwrap();
        assert_eq!(Settings::load(&p), s);
        // a file from before the lite mode was removed still loads
        std::fs::write(&p, "language = \"pt\"\nlite = true\n").unwrap();
        assert_eq!(Settings::load(&p).language, "pt");
        // the battery percent: on unless the file says otherwise
        assert!(Settings::load(&p).battery_percent);
        std::fs::write(&p, "battery_percent = false\n").unwrap();
        assert!(!Settings::load(&p).battery_percent);
        // the clock (launcher-adjustments 15.6): on unless the file says otherwise
        assert!(Settings::load(&p).show_clock);
        std::fs::write(&p, "show_clock = false\n").unwrap();
        assert!(!Settings::load(&p).show_clock);
        // SSH over Wi-Fi: off unless the file says otherwise; saved as the service reads it
        assert!(!Settings::load(&p).ssh_wifi);
        Settings { ssh_wifi: true, ..Default::default() }.save(&p).unwrap();
        assert!(std::fs::read_to_string(&p).unwrap().lines().any(|l| l == "ssh_wifi = true"));
        // the Advanced mode (8.2): off unless the file says otherwise; saved as the frontend
        // script reads it (`advanced_mode = true`, one line)
        assert!(!Settings::load(&p).advanced_mode);
        Settings { advanced_mode: true, ..Default::default() }.save(&p).unwrap();
        assert!(std::fs::read_to_string(&p).unwrap().lines().any(|l| l == "advanced_mode = true"));
        assert!(Settings::load(&p).advanced_mode);
        std::fs::write(&p, "language = \"pt\"\n").unwrap();
        assert!(!Settings::load(&p).advanced_mode);
        // "Suspend when idle" (18.1): on and 5 min unless the file says otherwise; a time that is
        // not a choice is the factory one
        let l = Settings::load(&p);
        assert!(l.idle_suspend && l.suspend_after() == 5);
        assert_eq!((l.suspend_after_step(1), l.suspend_after_step(-1)), (10, 30));
        std::fs::write(&p, "idle_suspend = false\nidle_suspend_min = 30\n").unwrap();
        let l = Settings::load(&p);
        assert!(!l.idle_suspend && l.suspend_after() == 30 && l.suspend_after_step(1) == 5);
        std::fs::write(&p, "idle_suspend_min = 0\n").unwrap();
        assert_eq!(Settings::load(&p).suspend_after(), 5);
        // the screen colours: the factory ones unless the file says otherwise, never past the ends
        let l = Settings::load(&p);
        assert_eq!((l.color_look(), l.color_custom()), (0, Default::default()));
        std::fs::write(&p, "color = \"custom\"\ncolor_saturation = 99\ncolor_temperature = -4\n").unwrap();
        let l = Settings::load(&p);
        assert_eq!(crate::colors::LOOKS[l.color_look()].0, "custom");
        assert_eq!(l.color_custom(), crate::colors::Adjust { saturation: 10, contrast: 0, temperature: -4 });
        std::fs::write(&p, "color = \"neon\"\n").unwrap();
        assert_eq!(Settings::load(&p).color_look(), 0);
        std::fs::write(&p, "language = \"xx\"\nvolume = 250\nunknown = 1\n").unwrap();
        let l = Settings::load(&p);
        assert_eq!(l.language, "en");
        // the old volume and brightness fields nobody read are ignored, and not written back
        std::fs::write(&p, "volume = 70\nbrightness = 40\n").unwrap();
        Settings::load(&p).save(&p).unwrap();
        let text = std::fs::read_to_string(&p).unwrap();
        assert!(!text.contains("volume") && !text.contains("brightness"));
        std::fs::write(&p, "not toml [").unwrap();
        assert_eq!(Settings::load_or(&p, || "en"), Settings::default());
    }

    fn tmp(name: &str) -> crate::testdir::TestDir {
        crate::testdir::TestDir::create(&format!("lume-settings-{name}"))
    }

    /// The cases of tests/usb/usb_ssh_cases.txt, shared with the suite of usb-gadget: the
    /// launcher and the service must agree on every file, and on means on.
    #[test]
    fn usb_ssh_is_read_as_usb_gadget_reads_it() {
        let d = tmp("usb-ssh");
        let p = d.join("settings.toml");
        assert!(Settings::load_or(&p, || "en").usb_ssh, "no file");
        let mut seen = [0, 0];
        for case in include_str!("../../../tests/usb/usb_ssh_cases.txt").lines().filter(|l| !l.starts_with('#') && !l.is_empty()) {
            let (want, text) = case.split_once(' ').unwrap();
            std::fs::write(&p, text.replace("\\n", "\n").replace("\\r", "\r")).unwrap();
            assert_eq!(Settings::load_or(&p, || "en").usb_ssh, want == "on", "{case}");
            seen[(want == "on") as usize] += 1;
        }
        assert!(seen[0] >= 5 && seen[1] >= 10, "{seen:?}");
        // saved as the service reads it, one line; a file that was malformed comes back on
        Settings { usb_ssh: false, ..Default::default() }.save(&p).unwrap();
        assert!(std::fs::read_to_string(&p).unwrap().lines().any(|l| l == "usb_ssh = false"));
        assert!(!Settings::load_or(&p, || "en").usb_ssh);
        let _ = std::fs::remove_dir_all(&d);
    }

    #[test]
    fn without_a_language_the_build_language_is_the_default() {
        let d = tmp("build");
        let (p, factory) = (d.join("settings.toml"), d.join("retroarch.cfg"));
        std::fs::write(&factory, "video_driver = \"gl\"\nuser_language = \"7\"\n").unwrap();
        assert_eq!(build_language(&factory), "pt");
        let build = || build_language(&factory);
        // no file, a file without the key, an invalid value: the build's language
        assert_eq!(Settings::load_or(&p, build).language, "pt");
        std::fs::write(&p, "battery_percent = false\n").unwrap();
        assert_eq!(Settings::load_or(&p, build).language, "pt");
        std::fs::write(&p, "language = \"xx\"\n").unwrap();
        assert_eq!(Settings::load_or(&p, build).language, "pt");
        // a language picked in the launcher wins, English included
        std::fs::write(&p, "language = \"en\"\n").unwrap();
        assert_eq!(Settings::load_or(&p, build).language, "en");
        // no factory config, or one without the line: English
        assert_eq!(build_language(&d.join("missing.cfg")), "en");
        std::fs::write(&factory, "video_driver = \"gl\"\n").unwrap();
        assert_eq!(build_language(&factory), "en");
        for (v, l) in [(0, "en"), (3, "es"), (7, "pt"), (8, "pt"), (4, "en")] {
            assert_eq!(language_of_retroarch(v), l, "{v}");
        }
        let _ = std::fs::remove_dir_all(&d);
    }

    #[test]
    fn retroarch_language_line_is_read_as_retroarch_reads_it() {
        assert_eq!(retroarch_language_in("user_language = \"7\"\n"), Some(7));
        assert_eq!(retroarch_language_in("user_language=3\n"), Some(3));
        assert_eq!(retroarch_language_in("user_language = \"0\"\nuser_language = \"3\"\n"), Some(3));
        assert_eq!(retroarch_language_in("user_language_x = \"3\"\n"), None);
        assert_eq!(retroarch_language_in("user_language = \"\"\n"), None);
        assert_eq!(retroarch_language_in(""), None);
    }

    #[test]
    fn reconcile_rewrites_only_a_different_language() {
        let d = tmp("reconcile");
        let cfg = d.join("retroarch.cfg");
        // no config yet: nothing is created (the frontend makes it from the factory copy)
        assert_eq!(reconcile_retroarch_language(&cfg, "pt").unwrap(), Reconciled::NoConfig);
        assert!(!cfg.exists());
        // a factory-restored config ("0") with the launcher in pt: rewritten to "7", the rest kept
        std::fs::write(&cfg, "video_driver = \"gl\"\nuser_language = \"0\"\nmenu_driver = \"ozone\"\n").unwrap();
        assert_eq!(reconcile_retroarch_language(&cfg, "pt").unwrap(), Reconciled::Rewritten { from: Some(0), to: 7 });
        assert_eq!(std::fs::read_to_string(&cfg).unwrap(), "video_driver = \"gl\"\nuser_language = \"7\"\nmenu_driver = \"ozone\"\n");
        // already equal: nothing is written (the file is not touched)
        let before = std::fs::metadata(&cfg).unwrap().modified().unwrap();
        std::thread::sleep(std::time::Duration::from_millis(20));
        assert_eq!(reconcile_retroarch_language(&cfg, "pt").unwrap(), Reconciled::Equal);
        assert_eq!(std::fs::metadata(&cfg).unwrap().modified().unwrap(), before);
        // a change made in RetroArch's menu (Portuguese of Portugal, German) is undone
        std::fs::write(&cfg, "user_language = \"8\"\n").unwrap();
        assert_eq!(reconcile_retroarch_language(&cfg, "pt").unwrap(), Reconciled::Rewritten { from: Some(8), to: 7 });
        std::fs::write(&cfg, "user_language = \"4\"\n").unwrap();
        assert_eq!(reconcile_retroarch_language(&cfg, "es").unwrap(), Reconciled::Rewritten { from: Some(4), to: 3 });
        assert_eq!(std::fs::read_to_string(&cfg).unwrap(), "user_language = \"3\"\n");
        // a card from another console without the line: appended
        std::fs::write(&cfg, "video_driver = \"gl\"\n").unwrap();
        assert_eq!(reconcile_retroarch_language(&cfg, "en").unwrap(), Reconciled::Rewritten { from: None, to: 0 });
        assert_eq!(std::fs::read_to_string(&cfg).unwrap(), "video_driver = \"gl\"\nuser_language = \"0\"\n");
        let _ = std::fs::remove_dir_all(&d);
    }
}
