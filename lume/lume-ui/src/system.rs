//! The device behind the Settings (lume-launcher D10), kept apart from the screens so tests
//! use a fake one. Nothing here runs unless the user is on that item: Wi-Fi with nmcli,
//! Bluetooth's presence in /sys (the rest goes through the helper lume-btd, `app::bt`),
//! the mixer with amixer (the control of the board's
//! lume-input profile), the backlight in /sys/class/backlight (writable by the video group,
//! udev rule 90-lume-backlight.rules), and /proc and /sys for the System panel.

use std::path::{Path, PathBuf};
use std::process::Command;

use crate::volume;

pub trait SystemAdapter {
    fn wifi_present(&self) -> bool;
    fn bluetooth_present(&self) -> bool;
    /// e.g. "Connected: home" or "Disconnected", already in the user's language by the caller
    fn wifi_connected(&self) -> Option<String>;
    fn volume(&self) -> Option<u8>;
    fn set_volume(&mut self, pct: u8);
    fn brightness(&self) -> Option<u8>;
    fn set_brightness(&mut self, pct: u8);
    /// Saves the current brightness on the card for the next boot (lume-input re-applies it).
    /// Only the user's choice goes through here, never the idle dimming (device-fixes 9.15).
    fn save_brightness(&mut self);
    /// (text key, value) pairs of the System panel
    fn info(&self) -> Vec<(&'static str, String)>;
    /// The console's name (the device tree's model, else the board)
    fn model(&self) -> Option<String>;
    /// The versions of the About item (launcher-adjustments 17.3), read from the files of the
    /// system; only called when the item gets the focus
    fn about(&self) -> lume_core::about::About;
    /// battery level in percent and whether it is charging; None without a battery
    fn battery(&self) -> Option<(u8, bool)>;
    /// (Wi-Fi connected, Bluetooth connected), for the status bar
    fn network(&self) -> (bool, bool);
    /// The IPv4 address of the Wi-Fi interface (not a Wi-Fi Direct one), for SSH over Wi-Fi
    fn wifi_address(&self) -> Option<String>;
    /// A PC holds the USB gadget configured (a `state` of class/udc): the launcher never
    /// suspends by itself then, `lume push` and `lume dev` would lose the console
    fn pc_connected(&self) -> bool;
    /// Free bytes of the games partition (`statvfs` of /storage), for the Card panel
    fn card_free(&self) -> Option<u64>;
    /// Bytes of the card after the end of the games partition, unused by any partition
    /// (launcher-adjustments 15.4: shown with the way through the PC, never touched here)
    fn card_spare(&self) -> Option<u64>;
    /// Bytes of the card in slot 2 that "Install on card 2" may format (launcher-adjustments
    /// 20.2): an SD card none of whose partitions is mounted; None without one
    fn card2(&self) -> Option<u64>;
    /// Free bytes of card 2 (`statvfs` of its mount), asked only while it is in use
    fn card2_free(&self) -> Option<u64> {
        None
    }
    /// The brightness risk zone of the board (launcher-adjustments 2.4, P-95): None unless its
    /// lume-input profile declares `backlight_warn`.
    fn brightness_zone(&self) -> Option<BrightnessZone> {
        None
    }
    /// What the display chip does with the colours (launcher-adjustments D14); None: no colours
    /// on this console, or not on the screen yet
    fn color_support(&self) -> Option<lume_core::colors::Support> {
        None
    }
    /// The colours to the display chip, once per choice.
    fn set_colors(&mut self, _plan: &lume_core::colors::Plan) {}
}

/// Where the brightness bars show the risk zone (launcher-adjustments 2.4): the levels from the
/// profile's `backlight_warn` up may break the panel picture (GA36, P-95). Only a warning.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct BrightnessZone {
    /// The edge line's percent where the zone starts: the percent of the level under the limit,
    /// as lume-input rounds it (each level is a band of the line; GA36, 8 of 10: 70)
    pub edge: u8,
    /// The Settings bar's percent where the zone starts: the 5% step under the first risky one
    /// (GA36: 75)
    pub bar: u8,
    /// The first Settings percent whose raw level is in the zone (GA36: 80, as `backlight_value`
    /// truncates: 75% is level 7)
    pub first: u8,
}

impl BrightnessZone {
    /// A Settings percent whose raw level is in the zone.
    pub fn risky(&self, pct: u8) -> bool {
        pct >= self.first
    }
}

/// The risk zone of a raw limit `warn` on a backlight of `max` with the profile's `ceiling`:
/// None when the limit is 0 or above the top (it can never be reached).
pub fn brightness_zone(warn: u64, max: u64, ceiling: Option<u64>) -> Option<BrightnessZone> {
    let top = ceiling.map_or(max, |c| c.min(max));
    if warn == 0 || top == 0 || warn > top {
        return None;
    }
    // lume-input's percent of a level, rounded (input.c, backlight_zone)
    let edge = (((warn - 1) * 100 + top / 2) / top) as u8;
    let first = (1..=100u8).find(|p| backlight_value(*p, max, ceiling) >= warn)?;
    Some(BrightnessZone { edge, bar: (first - 1) / 5 * 5, first })
}

/// The unused bytes after partition `part` of /sys/class/block (sysfs `start`/`size` in
/// 512-byte sectors; the disk is the partition's parent folder).
pub fn spare_after(class_block: &Path, part: &str) -> Option<u64> {
    let num = |p: &Path| -> Option<u64> { std::fs::read_to_string(p).ok()?.trim().parse().ok() };
    let dir = class_block.join(part).canonicalize().ok()?;
    let (start, size) = (num(&dir.join("start"))?, num(&dir.join("size"))?);
    let disk = num(&dir.parent()?.join("size"))?;
    Some(disk.saturating_sub(start + size) * 512)
}

/// The partition mounted at `mnt` in a /proc/mounts text ("mmcblk0p2").
pub fn mounted_partition(mounts: &str, mnt: &str) -> Option<String> {
    mounts
        .lines()
        .filter_map(|l| {
            let mut f = l.split_whitespace();
            Some((f.next()?, f.next()?))
        })
        .filter(|(dev, at)| *at == mnt && dev.starts_with("/dev/"))
        .last()
        .map(|(dev, _)| dev.trim_start_matches("/dev/").to_string())
}

/// The Wi-Fi interface: one with `wireless/` or `phy80211`, not a Wi-Fi Direct group
/// (`p2p-*`), the same choice as lume-ssh-wifi.
pub fn wifi_interface(sys: &Path) -> Option<String> {
    let mut names: Vec<String> = std::fs::read_dir(sys.join("class/net"))
        .ok()?
        .flatten()
        .filter(|e| e.path().join("wireless").exists() || e.path().join("phy80211").exists())
        .map(|e| e.file_name().to_string_lossy().into_owned())
        .filter(|n| !n.starts_with("p2p"))
        .collect();
    names.sort();
    names.into_iter().next()
}

/// The address of an `ip -4 -o addr show` line ("... inet 192.168.1.20/24 ...").
pub fn parse_inet(out: &str) -> Option<String> {
    let rest = out.split(" inet ").nth(1)?;
    rest.split('/').next().map(|a| a.trim().to_string()).filter(|a| !a.is_empty())
}

/// Whether a Wi-Fi interface is up and a Bluetooth link is open, from /sys only (no nmcli
/// or bluetoothctl: a process costs 7 to 41 ms on the A33). Wi-Fi: an interface with
/// `wireless/` whose operstate is "up". Bluetooth: each open link is a `hci<N>:<handle>`
/// entry in class/bluetooth.
pub fn read_network(sys: &Path) -> (bool, bool) {
    let wifi = std::fs::read_dir(sys.join("class/net"))
        .map(|d| {
            d.flatten().any(|e| {
                let p = e.path();
                (p.join("wireless").exists() || p.join("phy80211").exists())
                    && std::fs::read_to_string(p.join("operstate")).map(|s| s.trim() == "up").unwrap_or(false)
            })
        })
        .unwrap_or(false);
    let bt = std::fs::read_dir(sys.join("class/bluetooth"))
        .map(|d| d.flatten().any(|e| e.file_name().to_string_lossy().contains(':')))
        .unwrap_or(false);
    (wifi, bt)
}

/// Whether a USB device controller is in the state `configured`: a PC uses the gadget.
pub fn udc_configured(sys: &Path) -> bool {
    std::fs::read_dir(sys.join("class/udc"))
        .map(|d| d.flatten().any(|e| std::fs::read_to_string(e.path().join("state")).is_ok_and(|s| s.trim() == "configured")))
        .unwrap_or(false)
}

/// The CPU temperature in millidegrees: the thermal zone whose type names the CPU or the SoC
/// (GA36 `cpu-thermal`, R36S `soc-thermal`), else the first zone. One sysfs read while the
/// System item is shown.
pub fn read_cpu_temp(sys: &Path) -> Option<i64> {
    let mut zones: Vec<PathBuf> = std::fs::read_dir(sys.join("class/thermal"))
        .ok()?
        .flatten()
        .map(|e| e.path())
        .filter(|p| p.file_name().is_some_and(|n| n.to_string_lossy().starts_with("thermal_zone")))
        .collect();
    zones.sort();
    let kind = |p: &PathBuf| std::fs::read_to_string(p.join("type")).unwrap_or_default();
    let zone = zones.iter().find(|p| {
        let k = kind(p);
        k.contains("cpu") || k.contains("soc")
    });
    let zone = zone.or(zones.first())?;
    std::fs::read_to_string(zone.join("temp")).ok()?.trim().parse().ok()
}

/// The battery of /sys/class/power_supply (the first supply of type Battery): level and
/// charging. Two small sysfs reads; the status bar asks every 5 s from its own thread.
pub fn read_battery(sys: &Path) -> Option<(u8, bool)> {
    let bat = std::fs::read_dir(sys.join("class/power_supply"))
        .ok()?
        .flatten()
        .map(|e| e.path())
        .find(|p| std::fs::read_to_string(p.join("type")).map(|t| t.trim() == "Battery").unwrap_or(false))?;
    let cap = read_num(&bat.join("capacity"))?.min(100) as u8;
    let status = std::fs::read_to_string(bat.join("status")).unwrap_or_default();
    // only "Charging" draws the bolt: "Full" is a full icon without one (design D9)
    Some((cap, status.trim() == "Charging"))
}

pub struct RealSystem {
    pub sys: PathBuf,
    pub proc_: PathBuf,
    pub mixer: Option<Mixer>,
    /// the backlight's raw ceiling from the board's lume-input profile (100% of the launcher)
    pub backlight_max: Option<u64>,
    /// where the brightness level is saved (`BRIGHTNESS_FILE`)
    pub brightness_file: PathBuf,
    /// the risk zone of the profile's `backlight_warn` (launcher-adjustments 2.4), read once
    pub zone: Option<BrightnessZone>,
    /// the display output, once the launcher has the screen (`output::Output::find`)
    pub output: Option<crate::output::Output>,
}

/// The saved brightness (`ROMS/system/display/brightness`, frozen in docs/LAUNCHER.md): an
/// integer 0-100 and a newline, in percent of the launcher's scale (the ceiling is 100%).
pub const BRIGHTNESS_FILE: &str = "/storage/system/display/brightness";

/// The `backlight_max` line of a lume-input profile (GA36: 8 of 10, the panel flickers
/// above it).
pub fn board_backlight_max(profile: &Path) -> Option<u64> {
    profile_level(profile, "backlight_max")
}

/// The `backlight_warn` line of a lume-input profile (GA36: 8 of 10; launcher-adjustments 2.4):
/// the raw level from which the brightness bars show the risk zone.
pub fn board_backlight_warn(profile: &Path) -> Option<u64> {
    profile_level(profile, "backlight_warn")
}

/// A `<key> <raw level>` line of a lume-input profile (a level above 0).
fn profile_level(profile: &Path, key: &str) -> Option<u64> {
    let text = std::fs::read_to_string(profile).ok()?;
    let line = text.lines().find(|l| l.split_whitespace().next() == Some(key))?;
    line.split_whitespace().nth(1)?.parse().ok().filter(|v| *v > 0)
}

/// The level in percent of a raw backlight value, with the ceiling as 100%.
pub fn backlight_percent(cur: u64, max: u64, ceiling: Option<u64>) -> Option<u8> {
    let top = ceiling.map_or(max, |c| c.min(max));
    (top > 0).then(|| ((cur.min(top) * 100 + top / 2) / top) as u8)
}

/// The raw backlight value of a percent, with the ceiling as 100% (never dark: 5% at least,
/// and at least level 1). Truncated, so a coarse backlight (GA36) still moves on a 5% step.
pub fn backlight_value(pct: u8, max: u64, ceiling: Option<u64>) -> u64 {
    let top = ceiling.map_or(max, |c| c.min(max));
    (top * pct.clamp(5, 100) as u64 / 100).max(1)
}

/// The level folder on the card (`ROMS/system/audio`, frozen in docs/LAUNCHER.md).
pub const LEVEL_DIR: &str = "/storage/system/audio";
/// The program that applies a level to the Bluetooth headset ("btaudio volume <pct>").
pub const BTAUDIO: &str = "/usr/libexec/lume/btaudio";

/// The mixer of the board, from the lume-input profile (the same lines lume-input reads, so
/// the Settings row and the volume keys move the same control on the same scale).
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Mixer {
    pub card: String,
    pub ctl: String,
    /// `mixer_scale` (device-fixes 7.2): the control on the perceptual scale of volume.rs,
    /// with one level per output; None: amixer's own percent (the vm)
    pub scale: Option<volume::Control>,
    /// `mixer_scale_headphones` (R36S, task 13.4): the control description while the active
    /// output is the headphones; None: `scale` serves every output
    pub scale_headphones: Option<volume::Control>,
    /// `mixer_switch`: 0% turns the control's switch off, any other level on
    pub switch: bool,
    /// `mixer_keep <control> <values>`: set again with every level (GA36: DAC 160 on)
    pub keep: Option<(String, Vec<String>)>,
    /// `mixer_amp <control>` (device-fixes 7.5): the amplifier switch, off at 0%, on otherwise
    pub amp: Option<String>,
    /// `mixer_old <control> <lo> <hi> <ref> <mdb step>`: the old volume, for the one-time
    /// conversion
    pub old: Option<(String, volume::Control)>,
    pub level_dir: PathBuf,
    pub output_file: PathBuf,
    /// `btaudio`: applies the level while the output is a Bluetooth headset
    pub btaudio: PathBuf,
}

/// The words of a profile line after its key: the control (every word before the first
/// number) and the numbers or values after it.
fn ctl_and_rest(rest: &str) -> Option<(String, Vec<String>)> {
    let words: Vec<&str> = rest.split_whitespace().collect();
    let n = words.iter().position(|w| w.starts_with(|c: char| c.is_ascii_digit()))?;
    let ctl = words[..n].join(" ");
    (!ctl.is_empty()).then(|| (ctl, words[n..].iter().map(|w| w.to_string()).collect()))
}

/// "<lo> <hi> <ref> <mdB per step> [curve]": the optional fifth word picks an R36S curve
/// (`r36s-speaker` or `r36s-headphones`, tasks 13.2 and 13.4); without it the control uses the
/// GA36 curve. Any other word is no control.
fn control_of(v: &[String]) -> Option<volume::Control> {
    let (nums, curve) = match v {
        [a @ .., w] if a.len() == 4 => (
            a,
            match w.as_str() {
                "r36s-speaker" => volume::Curve::R36sSpeaker,
                "r36s-headphones" => volume::Curve::R36sHeadphones,
                _ => return None,
            },
        ),
        _ => (v, volume::Curve::Ga36),
    };
    let n: Vec<i32> = nums.iter().map(|w| w.parse().ok()).collect::<Option<_>>()?;
    let [lo, hi, reference, mdb_step] = n[..] else { return None };
    (lo < reference && reference <= hi && mdb_step > 0).then_some(volume::Control { lo, hi, reference, mdb_step, curve })
}

/// The mixer lines of the lume-input profile of this board ("mixer <card> <control, may
/// have spaces> <step>", "mixer_scale", "mixer_switch", "mixer_keep", "mixer_old").
pub fn board_mixer(profile: &Path) -> Option<Mixer> {
    let text = std::fs::read_to_string(profile).ok()?;
    let mut m: Option<Mixer> = None;
    let (mut scale, mut switch, mut keep, mut old, mut amp) = (None, false, None, None, None);
    let mut scale_hp = None;
    for line in text.lines().map(|l| l.split('#').next().unwrap_or("").trim()) {
        let (key, rest) = line.split_once(char::is_whitespace).unwrap_or((line, ""));
        match key {
            "mixer" => {
                let (card, rest) = rest.trim().split_once(char::is_whitespace)?;
                let (ctl, _) = ctl_and_rest(rest)?;
                m = Some(Mixer {
                    card: card.to_string(),
                    ctl,
                    scale: None,
                    scale_headphones: None,
                    switch: false,
                    keep: None,
                    amp: None,
                    old: None,
                    level_dir: LEVEL_DIR.into(),
                    output_file: lume_core::audio::state_path(),
                    btaudio: BTAUDIO.into(),
                });
            }
            "mixer_scale" => scale = control_of(&rest.split_whitespace().map(String::from).collect::<Vec<_>>()),
            "mixer_scale_headphones" => {
                scale_hp = control_of(&rest.split_whitespace().map(String::from).collect::<Vec<_>>())
            }
            "mixer_switch" => switch = true,
            "mixer_keep" => keep = ctl_and_rest(rest),
            "mixer_amp" => amp = Some(rest.trim().to_string()).filter(|c| !c.is_empty()),
            "mixer_old" => old = ctl_and_rest(rest).and_then(|(c, v)| Some((c, control_of(&v)?))),
            _ => {}
        }
    }
    m.map(|m| Mixer { scale, scale_headphones: scale_hp, switch, keep, amp, old, ..m })
}

/// The first channel's raw value of an `amixer sget` output ("Playback 160 [83%]").
pub fn parse_raw(out: &str) -> Option<i32> {
    out.lines()
        .filter(|l| !l.contains("Limits:"))
        .find_map(|l| l.split_once("Playback ").and_then(|(_, r)| r.split_whitespace().next()?.parse().ok()))
}

/// A saved level: one integer 0-100 (anything else is no level).
pub fn parse_level(text: &str) -> Option<u8> {
    text.trim().parse::<u8>().ok().filter(|v| *v <= 100)
}

/// The mixer of the board this runs on (/etc/lume/board names the profile).
pub fn this_board_mixer() -> Option<Mixer> {
    let board = std::fs::read_to_string("/etc/lume/board").unwrap_or_default();
    board_mixer(Path::new(&format!("/usr/share/lume/input/{}.conf", board.trim())))
}

impl Mixer {
    /// The active output: "headphones" when the jack service says so, "bluetooth" while a
    /// headset is the output (btaudio, launcher-adjustments 7.2), else "speaker".
    pub fn output_name(&self) -> &'static str {
        lume_core::audio::read_output(&self.output_file).name()
    }

    /// The control description of the active output (task 13.4): the headphones one while the
    /// output is the headphones and the profile has it, else `scale`.
    fn scale_of_output(&self) -> Option<&volume::Control> {
        match (&self.scale_headphones, self.output_name()) {
            (Some(h), "headphones") => Some(h),
            _ => self.scale.as_ref(),
        }
    }

    fn bluetooth(&self) -> bool {
        self.output_name() == "bluetooth"
    }

    fn level_file(&self) -> PathBuf {
        self.level_dir.join(format!("level-{}", self.output_name()))
    }

    /// The level in percent of the active output, the one the volume keys move.
    pub fn level(&self) -> Option<u8> {
        self.level_with(|ctl| output("amixer", &["-c", &self.card, "sget", ctl]))
    }

    /// The level with `sget` standing for "amixer sget <control>": with a scale, the saved
    /// level of the output, else (one-time conversion, as lume-input) the old control while
    /// it is not at its 0 dB, else the control's own position, else 70%; without a scale,
    /// amixer's own percent.
    pub fn level_with(&self, sget: impl Fn(&str) -> Option<String>) -> Option<u8> {
        if self.bluetooth() {
            // a headset (7.2): its saved level, 70% the first time; the board's mixer is not it
            let saved = std::fs::read_to_string(self.level_file()).ok();
            return Some(saved.as_deref().and_then(parse_level).unwrap_or(volume::DEFAULT_PCT as u8));
        }
        let Some(scale) = self.scale_of_output() else { return parse_percent(&sget(&self.ctl)?) };
        if let Some(v) = std::fs::read_to_string(self.level_file()).ok().as_deref().and_then(parse_level) {
            return Some(v);
        }
        if let Some((ctl, old)) = &self.old {
            if let Some(raw) = sget(ctl).as_deref().and_then(parse_raw).filter(|r| *r != old.reference) {
                return Some(volume::convert_old(old, raw) as u8);
            }
        }
        let own = sget(&self.ctl).as_deref().and_then(parse_raw);
        Some(own.map_or(volume::DEFAULT_PCT, |raw| volume::pct_from_raw(scale, raw)) as u8)
    }

    /// The amixer "sset" argument lists that apply a level (after "-c <card> -q sset"); none
    /// while the output is a Bluetooth headset (btaudio applies it, `set`).
    pub fn set_args(&self, pct: u8) -> Vec<Vec<String>> {
        if self.bluetooth() {
            return Vec::new();
        }
        let Some(scale) = self.scale_of_output() else {
            return vec![vec![self.ctl.clone(), format!("{}%", pct.min(100))]];
        };
        let mut first = vec![self.ctl.clone(), volume::raw(scale, pct.min(100) as i32).to_string()];
        if self.switch {
            first.push(if pct > 0 { "on" } else { "off" }.into());
        }
        let mut v = vec![first];
        if let Some((ctl, values)) = &self.keep {
            v.push([vec![ctl.clone()], values.clone()].concat());
        }
        if let Some(amp) = &self.amp {
            // off at 0%, and (R36S, 2026-11-22) never on while the output is the headphones
            let on = pct > 0 && self.output_name() == "speaker";
            v.push(vec![amp.clone(), if on { "on" } else { "off" }.into()]);
        }
        v
    }

    /// Applies a level to the mixer and, with a scale, saves it for the active output.
    pub fn set(&self, pct: u8) {
        if self.bluetooth() {
            let _ = Command::new(&self.btaudio).args(["volume", &pct.min(100).to_string()]).status();
            if let Err(e) = self.save(pct) {
                lume_core::log::line("lume-ui", &format!("volume not saved: {e}"));
            }
            return;
        }
        for args in self.set_args(pct) {
            let _ = Command::new("amixer").args(["-c", &self.card, "-q", "sset"]).args(&args).status();
        }
        if self.scale.is_some() {
            if let Err(e) = self.save(pct) {
                lume_core::log::line("lume-ui", &format!("volume not saved: {e}"));
            }
        }
    }

    /// Writes level-<output> through a hidden file and a rename (as lume-input does).
    pub fn save(&self, pct: u8) -> std::io::Result<()> {
        std::fs::create_dir_all(&self.level_dir)?;
        let path = self.level_file();
        let tmp = self.level_dir.join(format!(".{}.tmp", path.file_name().unwrap_or_default().to_string_lossy()));
        std::fs::write(&tmp, format!("{}\n", pct.min(100)))?;
        std::fs::rename(&tmp, &path)
    }
}

impl RealSystem {
    pub fn new() -> RealSystem {
        let board = std::fs::read_to_string("/etc/lume/board").unwrap_or_default();
        let profile = PathBuf::from(format!("/usr/share/lume/input/{}.conf", board.trim()));
        let mut s = RealSystem {
            sys: "/sys".into(),
            proc_: "/proc".into(),
            mixer: this_board_mixer(),
            backlight_max: board_backlight_max(&profile),
            brightness_file: BRIGHTNESS_FILE.into(),
            zone: None,
            output: None,
        };
        s.zone = s.read_zone(&profile);
        s
    }

    /// The risk zone of the profile's `backlight_warn` on this backlight (one sysfs read, at
    /// start: the zone of a board does not change).
    pub fn read_zone(&self, profile: &Path) -> Option<BrightnessZone> {
        let warn = board_backlight_warn(profile)?;
        let max = read_num(&self.backlight()?.join("max_brightness"))?;
        brightness_zone(warn, max, self.backlight_max)
    }

    fn backlight(&self) -> Option<PathBuf> {
        std::fs::read_dir(self.sys.join("class/backlight")).ok()?.flatten().map(|e| e.path()).next()
    }
}

impl Default for RealSystem {
    fn default() -> Self {
        RealSystem::new()
    }
}

/// The first "[NN%]" of an `amixer sget` output.
pub fn parse_percent(out: &str) -> Option<u8> {
    let at = out.find("%]")?;
    let start = out[..at].rfind('[')? + 1;
    out[start..at].parse().ok()
}

fn read_num(p: &Path) -> Option<u64> {
    std::fs::read_to_string(p).ok()?.trim().parse().ok()
}

fn output(cmd: &str, args: &[&str]) -> Option<String> {
    let o = Command::new(cmd).args(args).output().ok()?;
    o.status.success().then(|| String::from_utf8_lossy(&o.stdout).into_owned())
}

impl SystemAdapter for RealSystem {
    fn wifi_present(&self) -> bool {
        std::fs::read_dir(self.sys.join("class/net"))
            .map(|d| d.flatten().any(|e| e.path().join("wireless").exists() || e.path().join("phy80211").exists()))
            .unwrap_or(false)
    }

    fn bluetooth_present(&self) -> bool {
        std::fs::read_dir(self.sys.join("class/bluetooth")).map(|d| d.flatten().next().is_some()).unwrap_or(false)
    }

    fn wifi_connected(&self) -> Option<String> {
        let out = output("nmcli", &["-t", "-f", "ACTIVE,SSID", "dev", "wifi"])?;
        out.lines().find_map(|l| l.strip_prefix("yes:").map(str::to_string))
    }

    fn volume(&self) -> Option<u8> {
        self.mixer.as_ref()?.level()
    }

    fn set_volume(&mut self, pct: u8) {
        if let Some(m) = &self.mixer {
            m.set(pct);
        }
    }

    fn brightness(&self) -> Option<u8> {
        let b = self.backlight()?;
        let (cur, max) = (read_num(&b.join("brightness"))?, read_num(&b.join("max_brightness"))?);
        // rounded, as lume-input steps it (Fn + volume keys), the ceiling as 100%
        backlight_percent(cur, max, self.backlight_max)
    }

    fn set_brightness(&mut self, pct: u8) {
        if let Some(b) = self.backlight() {
            if let Some(max) = read_num(&b.join("max_brightness")) {
                // never fully dark, never above the board's ceiling (GA36: level 8)
                let v = backlight_value(pct, max, self.backlight_max);
                let _ = std::fs::write(b.join("brightness"), v.to_string());
            }
        }
    }

    fn save_brightness(&mut self) {
        // the level as it reads back, so lume-input applies the same raw value at boot
        if let Some(pct) = self.brightness() {
            if let Err(e) = lume_core::atomic::write(&self.brightness_file, format!("{pct}\n").as_bytes()) {
                lume_core::log::line("lume-ui", &format!("brightness not saved: {e}"));
            }
        }
    }

    fn info(&self) -> Vec<(&'static str, String)> {
        let mut out = Vec::new();
        out.push(("model", self.model().unwrap_or_default()));
        let cores = std::fs::read_to_string(self.proc_.join("cpuinfo")).map(|t| t.matches("processor").count()).unwrap_or(0);
        let mhz = read_num(&self.sys.join("devices/system/cpu/cpu0/cpufreq/scaling_cur_freq")).map(|k| format!(" · {} MHz", k / 1000)).unwrap_or_default();
        out.push(("cpu", format!("{cores} × {}{mhz}", std::env::consts::ARCH)));
        if let Some(t) = read_cpu_temp(&self.sys) {
            out.push(("temperature", format!("{:.1} °C", t as f64 / 1000.0)));
        }
        let mem = std::fs::read_to_string(self.proc_.join("meminfo")).unwrap_or_default();
        let kb = |k: &str| mem.lines().find(|l| l.starts_with(k)).and_then(|l| l.split_whitespace().nth(1)).and_then(|v| v.parse::<u64>().ok()).unwrap_or(0);
        out.push(("memory", format!("{} / {} MB", (kb("MemTotal:") - kb("MemAvailable:")) / 1024, kb("MemTotal:") / 1024)));
        let rss = std::fs::read_to_string(self.proc_.join("self/status")).unwrap_or_default();
        let rss = rss.lines().find(|l| l.starts_with("VmRSS:")).and_then(|l| l.split_whitespace().nth(1)).and_then(|k| k.parse::<u64>().ok());
        out.push(("launcher_rss", rss.map(|k| format!("{} MB", (k + 512) / 1024)).unwrap_or_else(|| "?".into())));
        let mut st: libc::statvfs = unsafe { std::mem::zeroed() };
        let storage = std::ffi::CString::new("/storage").unwrap();
        if unsafe { libc::statvfs(storage.as_ptr(), &mut st) } == 0 {
            let gb = |blocks: u64| blocks as f64 * st.f_frsize as f64 / 1e9;
            out.push(("storage", format!("{:.1} / {:.1} GB", gb(st.f_blocks as u64 - st.f_bavail as u64), gb(st.f_blocks as u64))));
        }
        if let Some((cap, charging)) = read_battery(&self.sys) {
            out.push(("battery", format!("{cap}%{}", if charging { " +" } else { "" })));
        }
        out
    }

    fn model(&self) -> Option<String> {
        std::fs::read_to_string(self.proc_.join("device-tree/model"))
            .or_else(|_| std::fs::read_to_string("/etc/lume/board"))
            .ok()
            .map(|s| s.trim_end_matches('\0').trim().to_string())
    }

    fn about(&self) -> lume_core::about::About {
        lume_core::about::read(Path::new("/"))
    }

    fn battery(&self) -> Option<(u8, bool)> {
        read_battery(&self.sys)
    }

    fn pc_connected(&self) -> bool {
        udc_configured(&self.sys)
    }

    fn card_free(&self) -> Option<u64> {
        let mut st: libc::statvfs = unsafe { std::mem::zeroed() };
        let storage = std::ffi::CString::new("/storage").ok()?;
        (unsafe { libc::statvfs(storage.as_ptr(), &mut st) } == 0).then(|| st.f_bavail as u64 * st.f_frsize as u64)
    }

    fn card2_free(&self) -> Option<u64> {
        let mut st: libc::statvfs = unsafe { std::mem::zeroed() };
        let root = std::ffi::CString::new(lume_core::paths::storage2().into_os_string().into_encoded_bytes()).ok()?;
        (unsafe { libc::statvfs(root.as_ptr(), &mut st) } == 0).then(|| st.f_bavail as u64 * st.f_frsize as u64)
    }

    fn card_spare(&self) -> Option<u64> {
        let mounts = std::fs::read_to_string("/proc/mounts").ok()?;
        spare_after(&self.sys.join("class/block"), &mounted_partition(&mounts, "/storage")?)
    }

    fn card2(&self) -> Option<u64> {
        lume_core::cardreq::slot2_card(&self.sys.join("class/block"), &std::fs::read_to_string("/proc/mounts").ok()?)
    }

    fn network(&self) -> (bool, bool) {
        read_network(&self.sys)
    }

    fn wifi_address(&self) -> Option<String> {
        let iface = wifi_interface(&self.sys)?;
        parse_inet(&output("ip", &["-4", "-o", "addr", "show", "dev", &iface])?)
    }

    fn brightness_zone(&self) -> Option<BrightnessZone> {
        self.zone
    }

    fn color_support(&self) -> Option<lume_core::colors::Support> {
        self.output.as_ref().map(|o| o.support())
    }

    fn set_colors(&mut self, plan: &lume_core::colors::Plan) {
        if let Some(Err(e)) = self.output.as_mut().map(|o| o.apply(plan)) {
            lume_core::log::line("lume-ui", &format!("screen colors not set: {e}"));
        }
    }
}

/// Writes `user_language` into the user's RetroArch config (lume-core, shared with lume-run's
/// reconciliation before each RetroArch run).
pub use lume_core::settings::set_retroarch_language;

/// The test adapter.
#[derive(Default)]
pub struct FakeSystem {
    pub wifi: bool,
    pub bluetooth: bool,
    pub vol: u8,
    pub bri: u8,
    pub info_reads: std::cell::Cell<u32>,
    pub about: lume_core::about::About,
    pub about_reads: std::cell::Cell<u32>,
    pub batt: Option<(u8, bool)>,
    pub net: (bool, bool),
    pub addr: Option<String>,
    /// a PC on the USB cable
    pub pc: bool,
    pub free: Option<u64>,
    pub spare: Option<u64>,
    /// the card in slot 2 (its bytes)
    pub card2: Option<u64>,
    pub card2_free: Option<u64>,
    /// the brightness last saved with `save_brightness` (the dimming never saves)
    pub saved_bri: Option<u8>,
    /// the board's brightness risk zone (the GA36's: `brightness_zone(8, 10, None)`)
    pub zone: Option<BrightnessZone>,
    /// what the display chip does with the colours, and every plan sent to it
    pub colors: Option<lume_core::colors::Support>,
    pub color_plans: Vec<lume_core::colors::Plan>,
}

impl SystemAdapter for FakeSystem {
    fn wifi_present(&self) -> bool {
        self.wifi
    }
    fn bluetooth_present(&self) -> bool {
        self.bluetooth
    }
    fn wifi_connected(&self) -> Option<String> {
        self.wifi.then(|| "home".into())
    }
    fn volume(&self) -> Option<u8> {
        Some(self.vol)
    }
    fn set_volume(&mut self, pct: u8) {
        self.vol = pct;
    }
    fn brightness(&self) -> Option<u8> {
        Some(self.bri)
    }
    fn set_brightness(&mut self, pct: u8) {
        self.bri = pct;
    }
    fn save_brightness(&mut self) {
        self.saved_bri = Some(self.bri);
    }
    fn info(&self) -> Vec<(&'static str, String)> {
        self.info_reads.set(self.info_reads.get() + 1);
        vec![("model", "Fake".into()), ("launcher_rss", "1234 KB".into())]
    }
    fn model(&self) -> Option<String> {
        Some("Fake".into())
    }
    fn about(&self) -> lume_core::about::About {
        self.about_reads.set(self.about_reads.get() + 1);
        self.about.clone()
    }
    fn battery(&self) -> Option<(u8, bool)> {
        self.batt
    }
    fn network(&self) -> (bool, bool) {
        self.net
    }
    fn wifi_address(&self) -> Option<String> {
        self.addr.clone()
    }
    fn pc_connected(&self) -> bool {
        self.pc
    }
    fn card_free(&self) -> Option<u64> {
        self.free
    }
    fn card_spare(&self) -> Option<u64> {
        self.spare
    }
    fn card2(&self) -> Option<u64> {
        self.card2
    }
    fn card2_free(&self) -> Option<u64> {
        self.card2_free
    }
    fn brightness_zone(&self) -> Option<BrightnessZone> {
        self.zone
    }
    fn color_support(&self) -> Option<lume_core::colors::Support> {
        self.colors
    }
    fn set_colors(&mut self, plan: &lume_core::colors::Plan) {
        self.color_plans.push(*plan);
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_pc_on_the_cable_is_a_configured_controller() {
        let d = lume_core::testdir::TestDir::new("lume-udc");
        assert!(!udc_configured(&d), "no controller");
        let udc = d.join("class/udc/ff300000.usb");
        std::fs::create_dir_all(&udc).unwrap();
        for (state, want) in [("not attached\n", false), ("powered\n", false), ("configured\n", true), ("suspended\n", false)] {
            std::fs::write(udc.join("state"), state).unwrap();
            assert_eq!(udc_configured(&d), want, "{state:?}");
        }
        std::fs::remove_dir_all(&d).unwrap();
    }

    #[test]
    fn unused_space_after_the_games_partition() {
        let d = lume_core::testdir::TestDir::new("lume-spare");
        // sysfs: the disk folder holds its partitions; class/block links to both
        let disk = d.join("devices/mmcblk0");
        std::fs::create_dir_all(disk.join("mmcblk0p2")).unwrap();
        std::fs::write(disk.join("size"), "124735488\n").unwrap();
        std::fs::write(disk.join("mmcblk0p2/start"), "2129920\n").unwrap();
        std::fs::write(disk.join("mmcblk0p2/size"), "115000000\n").unwrap();
        std::fs::create_dir_all(d.join("class/block")).unwrap();
        std::os::unix::fs::symlink(disk.join("mmcblk0p2"), d.join("class/block/mmcblk0p2")).unwrap();
        assert_eq!(spare_after(&d.join("class/block"), "mmcblk0p2"), Some((124735488 - 2129920 - 115000000) * 512));
        // to the end of the disk: none
        std::fs::write(disk.join("mmcblk0p2/size"), "122605568\n").unwrap();
        assert_eq!(spare_after(&d.join("class/block"), "mmcblk0p2"), Some(0));
        assert_eq!(spare_after(&d.join("class/block"), "vda2"), None);
        let _ = std::fs::remove_dir_all(&d);
        let mounts = "/dev/mmcblk0p1 /boot vfat rw 0 0\n/dev/mmcblk0p2 /storage exfat rw 0 0\ntmpfs /run tmpfs rw 0 0\n";
        assert_eq!(mounted_partition(mounts, "/storage").as_deref(), Some("mmcblk0p2"));
        assert_eq!(mounted_partition(mounts, "/roms"), None);
        assert_eq!(mounted_partition("tmpfs /storage tmpfs rw 0 0\n", "/storage"), None);
    }

    #[test]
    fn backlight_ceiling_from_the_profile_is_100_percent() {
        let p = lume_core::testdir::TestDir::new("lume-bl-conf");
        std::fs::write(&p, "name X\nmixer C DAC 3 160\nbacklight_max 8\n").unwrap();
        assert_eq!(board_backlight_max(&p), Some(8));
        std::fs::write(&p, "name X\n").unwrap();
        assert_eq!(board_backlight_max(&p), None);
        // GA36: 0-10 with the ceiling at 8
        assert_eq!(backlight_percent(8, 10, Some(8)), Some(100));
        assert_eq!(backlight_percent(10, 10, Some(8)), Some(100), "above the ceiling reads 100%");
        assert_eq!(backlight_percent(4, 10, Some(8)), Some(50));
        assert_eq!(backlight_value(100, 10, Some(8)), 8);
        assert_eq!(backlight_value(95, 10, Some(8)), 7);
        assert_eq!(backlight_value(5, 10, Some(8)), 1);
        // without a ceiling, as before
        assert_eq!(backlight_value(100, 10, None), 10);
        assert_eq!(backlight_percent(9, 10, None), Some(90));
    }

    #[test]
    fn the_risk_zone_follows_backlight_warn() {
        // launcher-adjustments 2.4: the GA36 (0-10, backlight_warn 8, no ceiling)
        let dir = lume_core::testdir::TestDir::new("lume-zone");
        let panel = dir.join("sys/class/backlight/panel");
        std::fs::create_dir_all(&panel).unwrap();
        std::fs::write(panel.join("max_brightness"), "10\n").unwrap();
        let p = dir.join("ga36.conf");
        std::fs::write(&p, "name X\nbacklight_boot 7\nbacklight_warn 8\n").unwrap();
        assert_eq!(board_backlight_warn(&p), Some(8));
        assert_eq!(board_backlight_max(&p), None, "the key is its own");
        let s = RealSystem { sys: dir.join("sys"), proc_: dir.join("proc"), mixer: None, backlight_max: None, brightness_file: dir.join("b"), zone: None, output: None };
        let z = s.read_zone(&p).expect("a zone");
        // the edge line: level 8 is the band from 70% (lume-input sends level x 10); the
        // Settings: 75% is still level 7 (truncated), 80% is the first in the zone
        assert_eq!(z, BrightnessZone { edge: 70, bar: 75, first: 80 });
        assert!(!z.risky(75) && z.risky(80) && z.risky(100) && !z.risky(70));
        assert_eq!(backlight_value(75, 10, None), 7);
        assert_eq!(backlight_value(80, 10, None), 8);
        // the R36S declares nothing: no zone
        std::fs::write(&p, "name X\n").unwrap();
        assert_eq!(s.read_zone(&p), None);
        // a limit the ceiling never reaches is no zone; a bad line neither
        assert_eq!(brightness_zone(8, 10, Some(7)), None);
        assert_eq!(brightness_zone(0, 10, None), None);
        std::fs::write(&p, "backlight_warn 0\n").unwrap();
        assert_eq!(board_backlight_warn(&p), None);
        // a fine backlight (0-255): the zone of raw 200 starts at the 5% step under 79%
        assert_eq!(brightness_zone(200, 255, None), Some(BrightnessZone { edge: 78, bar: 75, first: 79 }));
        std::fs::remove_dir_all(&dir).unwrap();
    }

    #[test]
    fn cpu_temperature_from_the_cpu_zone() {
        let sys = lume_core::testdir::TestDir::new("lume-thermal");
        assert_eq!(read_cpu_temp(&sys), None, "no thermal class");
        for (z, kind, temp) in [("thermal_zone0", "gpu-thermal", "51000"), ("thermal_zone1", "cpu-thermal", "42606")] {
            let d = sys.join("class/thermal").join(z);
            std::fs::create_dir_all(&d).unwrap();
            std::fs::write(d.join("type"), format!("{kind}\n")).unwrap();
            std::fs::write(d.join("temp"), format!("{temp}\n")).unwrap();
        }
        // a cooling device is not a zone; the CPU's zone wins over the first one
        std::fs::create_dir_all(sys.join("class/thermal/cooling_device0")).unwrap();
        assert_eq!(read_cpu_temp(&sys), Some(42606));
    }

    #[test]
    fn wifi_interface_and_address() {
        let root = lume_core::testdir::TestDir::new("lume-wifi-if");
        for (n, wireless) in [("eth0", false), ("wlan0", true), ("p2p-wlan0-0", true)] {
            std::fs::create_dir_all(root.join("class/net").join(n)).unwrap();
            if wireless {
                std::fs::create_dir_all(root.join("class/net").join(n).join("wireless")).unwrap();
            }
        }
        // the Wi-Fi Direct group is never the one
        assert_eq!(wifi_interface(&root).as_deref(), Some("wlan0"));
        let line = "3: wlan0    inet 192.168.1.20/24 brd 192.168.1.255 scope global dynamic wlan0\\       valid_lft 86000sec";
        assert_eq!(parse_inet(line).as_deref(), Some("192.168.1.20"));
        assert_eq!(parse_inet(""), None);
    }

    #[test]
    fn network_from_sysfs() {
        let sys = lume_core::testdir::TestDir::new("lume-net");
        std::fs::create_dir_all(sys.join("class/net/eth0")).unwrap();
        std::fs::write(sys.join("class/net/eth0/operstate"), "up\n").unwrap();
        std::fs::create_dir_all(sys.join("class/net/wlan0/wireless")).unwrap();
        std::fs::write(sys.join("class/net/wlan0/operstate"), "down\n").unwrap();
        std::fs::create_dir_all(sys.join("class/bluetooth/hci0")).unwrap();
        // a wired link up and an idle adapter: nothing to show
        assert_eq!(read_network(&sys), (false, false));
        std::fs::write(sys.join("class/net/wlan0/operstate"), "up\n").unwrap();
        std::fs::create_dir_all(sys.join("class/bluetooth/hci0:12")).unwrap();
        assert_eq!(read_network(&sys), (true, true));
        assert_eq!(read_network(Path::new("/nonexistent")), (false, false));
    }

    #[test]
    fn battery_from_sysfs() {
        let sys = lume_core::testdir::TestDir::new("lume-sys");
        let ps = sys.join("class/power_supply");
        for (name, kind) in [("axp20x-usb", "USB"), ("axp20x-battery", "Battery")] {
            std::fs::create_dir_all(ps.join(name)).unwrap();
            std::fs::write(ps.join(name).join("type"), format!("{kind}\n")).unwrap();
        }
        assert_eq!(read_battery(&sys), None, "no capacity yet");
        std::fs::write(ps.join("axp20x-battery/capacity"), "82\n").unwrap();
        std::fs::write(ps.join("axp20x-battery/status"), "Discharging\n").unwrap();
        assert_eq!(read_battery(&sys), Some((82, false)));
        std::fs::write(ps.join("axp20x-battery/status"), "Charging\n").unwrap();
        assert_eq!(read_battery(&sys), Some((82, true)));
        std::fs::write(ps.join("axp20x-battery/status"), "Full\n").unwrap();
        assert_eq!(read_battery(&sys), Some((82, false)), "full: no charge mark");
        assert_eq!(read_battery(Path::new("/nonexistent")), None);
    }

    #[test]
    fn the_brightness_is_saved_as_it_reads_back() {
        // GA36: 0-10 with the ceiling 7; 3 of 7 reads back as 43% and is saved as 43
        let dir = lume_core::testdir::TestDir::new("lume-bri");
        let panel = dir.join("sys/class/backlight/panel");
        std::fs::create_dir_all(&panel).unwrap();
        std::fs::write(panel.join("max_brightness"), "10\n").unwrap();
        std::fs::write(panel.join("brightness"), "8\n").unwrap();
        let mut s = RealSystem { sys: dir.join("sys"), proc_: dir.join("proc"), mixer: None, backlight_max: Some(7), brightness_file: dir.join("display/brightness"), zone: None, output: None };
        s.set_brightness(50);
        assert!(!s.brightness_file.exists(), "setting alone saves nothing (the dimming uses it)");
        s.save_brightness();
        assert_eq!(std::fs::read_to_string(&s.brightness_file).unwrap(), "43\n");
        assert_eq!(std::fs::read_to_string(panel.join("brightness")).unwrap().trim(), "3");
        std::fs::remove_dir_all(&dir).unwrap();
    }

    #[test]
    fn language_is_written_for_retroarch() {
        let p = lume_core::testdir::TestDir::new("lume-ra-cfg");
        std::fs::write(&p, "video_driver = \"gl\"\nuser_language = \"0\"\n").unwrap();
        set_retroarch_language(&p, 3).unwrap();
        let text = std::fs::read_to_string(&p).unwrap();
        assert_eq!(text, "video_driver = \"gl\"\nuser_language = \"3\"\n");
        // the line as RetroArch reads it: user_language = "N" -> es
        let v = text.lines().find_map(|l| l.strip_prefix("user_language = \"")).unwrap().trim_end_matches('"');
        assert_eq!(v, "3");
        std::fs::remove_file(&p).unwrap();
        set_retroarch_language(&p, 7).unwrap();
        assert_eq!(std::fs::read_to_string(&p).unwrap(), "user_language = \"7\"\n");
    }

    #[test]
    fn amixer_percent() {
        let out = "Simple mixer control 'Master',0\n  Front Left: Playback 52 [82%] [-6.00dB] [on]\n";
        assert_eq!(parse_percent(out), Some(82));
        assert_eq!(parse_percent("nothing"), None);
    }

    fn profile_mixer(board: &str) -> Mixer {
        let prof = Path::new(env!("CARGO_MANIFEST_DIR")).join("../../aports/lume-input");
        board_mixer(&prof.join(format!("{board}.conf"))).unwrap()
    }

    #[test]
    fn mixer_from_the_input_profile() {
        // the same lines lume-input reads (device-fixes 7.2)
        let ga36 = profile_mixer("ga36");
        assert_eq!((ga36.card.as_str(), ga36.ctl.as_str()), ("GA36MB", "Headphone"));
        assert_eq!(ga36.scale, Some(volume::GA36_HEADPHONE));
        assert!(ga36.switch);
        assert_eq!(ga36.keep, Some(("DAC".into(), vec!["160".into(), "on".into()])));
        assert_eq!(ga36.old, Some(("DAC".into(), volume::GA36_DAC_OLD)));
        let r36s = profile_mixer("r36s");
        assert_eq!((r36s.card.as_str(), r36s.ctl.as_str()), ("rk817int", "Master"));
        assert_eq!(r36s.scale, Some(volume::R36S_SPEAKER));
        assert_eq!(r36s.scale_headphones, Some(volume::R36S_HEADPHONES));
        assert_eq!(ga36.scale_headphones, None);
        assert!(!r36s.switch && r36s.keep.is_none() && r36s.old.is_none());
        let vm = profile_mixer("vm");
        assert_eq!((vm.card.as_str(), vm.ctl.as_str(), vm.scale), ("0", "Master", None));
        assert_eq!((ga36.level_dir.as_path(), ga36.output_file.clone()), (Path::new(LEVEL_DIR), lume_core::audio::state_path()));
        assert!(ga36.output_file.ends_with("audio/state"));
        // a control name with spaces
        let p = lume_core::testdir::TestDir::new("lume-mixer-conf");
        std::fs::write(&p, "name X\nmixer card0 AIF1 DA0 5\nmixer_scale 0 63 64 1500\n").unwrap();
        let m = board_mixer(&p).unwrap();
        assert_eq!((m.ctl.as_str(), m.scale), ("AIF1 DA0", None), "a bad scale is no scale");
        std::fs::remove_file(&p).unwrap();
    }

    #[test]
    fn amixer_raw_value() {
        let out = "Simple mixer control 'DAC',0\n  Limits: Playback 0 - 192\n  Front Left: Playback 160 [83%] [0.00dB] [on]\n";
        assert_eq!(parse_raw(out), Some(160));
        assert_eq!(parse_raw("  Limits: Playback 0 - 192\n"), None);
        assert_eq!((parse_level("85\n"), parse_level("101"), parse_level("x")), (Some(85), None, None));
    }

    fn sget(raw: i32) -> String {
        format!("  Limits: Playback 0 - 192\n  Front Left: Playback {raw} [83%] [0.00dB] [on]\n")
    }

    /// The mixer and the guard of its folder (keep it until the end of the test).
    fn temp_mixer(board: &str, tag: &str) -> (Mixer, lume_core::testdir::TestDir) {
        let dir = lume_core::testdir::TestDir::create(&format!("lume-vol-{tag}"));
        (Mixer { level_dir: dir.join("audio"), output_file: dir.join("state"), ..profile_mixer(board) }, dir)
    }

    /// The state of the audio service naming `output` as the active one, as jack and btaudio
    /// write it (docs/SERVICOS.md, section 4).
    fn put_output(m: &Mixer, output: &str) {
        std::fs::write(&m.output_file, format!("version 1\noutput {output}\nwired speaker\n")).unwrap();
    }

    #[test]
    fn level_of_the_active_output_on_the_user_scale() {
        let (m, _d) = temp_mixer("ga36", "ga36");
        // no file: the old DAC while it holds an old level (154 = -4.5 dB is 85%) ...
        let read = |dac: i32, hp: Option<i32>| {
            move |ctl: &str| match ctl {
                "DAC" => Some(sget(dac)),
                _ => hp.map(sget),
            }
        };
        assert_eq!(m.level_with(read(154, Some(43))), Some(85));
        // ... else the Headphone's own position (43 = -11 dB under the clean top 54 is 67%),
        // else 70%
        assert_eq!(m.level_with(read(160, Some(43))), Some(67));
        assert_eq!(m.level_with(read(160, None)), Some(70));
        // the saved file wins and the mixer is not needed
        m.save(35).unwrap();
        assert_eq!(std::fs::read_to_string(m.level_dir.join("level-speaker")).unwrap(), "35\n");
        assert_eq!(m.level_with(|_| None), Some(35));
        assert!(!m.level_dir.join(".level-speaker.tmp").exists());
        // R36S: each output its own file, chosen by the jack service's output file
        let (r, _d) = temp_mixer("r36s", "r36s");
        r.save(70).unwrap();
        put_output(&r, "headphones");
        assert_eq!(r.output_name(), "headphones");
        r.save(30).unwrap();
        assert_eq!(r.level_with(|_| None), Some(30));
        put_output(&r, "speaker");
        assert_eq!(r.level_with(|_| None), Some(70));
        // a state this build does not read is the speaker (the launcher never stops for it)
        std::fs::write(&r.output_file, "version 2\noutput headphones\n").unwrap();
        assert_eq!(r.output_name(), "speaker");
        // the vm: amixer's own percent
        let vm = profile_mixer("vm");
        assert_eq!(vm.level_with(|_| Some(sget(160))), Some(83));
    }

    #[test]
    fn a_level_sets_the_control_the_switch_and_the_kept_control() {
        let ga36 = profile_mixer("ga36");
        let s = |v: &[&str]| v.iter().map(|w| w.to_string()).collect::<Vec<_>>();
        assert_eq!(ga36.amp.as_deref(), Some("Speaker"));
        assert_eq!(ga36.set_args(50), vec![s(&["Headphone", "36", "on"]), s(&["DAC", "160", "on"]), s(&["Speaker", "on"])]);
        assert_eq!(ga36.set_args(100), vec![s(&["Headphone", "54", "on"]), s(&["DAC", "160", "on"]), s(&["Speaker", "on"])]);
        assert_eq!(ga36.set_args(5)[2], s(&["Speaker", "on"]));
        // 0% is mute: the minimum and the switch off, the amplifier off too (7.5); the DAC
        // stays on at 0 dB
        assert_eq!(ga36.set_args(0), vec![s(&["Headphone", "0", "off"]), s(&["DAC", "160", "on"]), s(&["Speaker", "off"])]);
        // R36S: the Master on the scale of the active output, no switch (tasks 13.2, 13.4,
        // 2026-11-22). Speaker: ref raw 215, 70% is -11 dB = raw 186, 5% is raw 94. Headphones:
        // ref raw 231, 70% is -11 dB = raw 202, 5% is raw 105. The "Internal Speakers"
        // amplifier is off at 0% and while the output is the headphones, on otherwise.
        let sp = |on: &str| s(&["Internal Speakers", on]);
        let (r, _d) = temp_mixer("r36s", "amp");
        assert_eq!(r.set_args(70), vec![s(&["Master", "186"]), sp("on")]);
        assert_eq!(r.set_args(100), vec![s(&["Master", "215"]), sp("on")]);
        assert_eq!(r.set_args(5), vec![s(&["Master", "94"]), sp("on")]);
        assert_eq!(r.set_args(0), vec![s(&["Master", "0"]), sp("off")]);
        put_output(&r, "headphones");
        assert_eq!(r.set_args(70), vec![s(&["Master", "202"]), sp("off")]);
        assert_eq!(r.set_args(100), vec![s(&["Master", "231"]), sp("off")]);
        assert_eq!(r.set_args(5), vec![s(&["Master", "105"]), sp("off")]);
        // the read-back of an unsaved level uses the curve of the active output: Master raw
        // 172 is 46% on the headphones and 58% on the speaker
        let sget = |_: &str| Some("  Front Left: Playback 172 [67%]\n".to_string());
        assert_eq!(r.level_with(sget), Some(46));
        put_output(&r, "speaker");
        assert_eq!(r.level_with(sget), Some(58));
        assert_eq!(profile_mixer("vm").set_args(40), vec![s(&["Master", "40%"])]);
    }

    #[test]
    fn a_bluetooth_headset_has_its_own_level_applied_by_btaudio() {
        // launcher-adjustments 7.2: "bluetooth" in the output file (btaudio) is one more output
        // on the same scale: level-bluetooth, 70% the first time, applied by "btaudio volume"
        // and never by the board's amixer
        use std::os::unix::fs::PermissionsExt;
        for board in ["ga36", "r36s"] {
            let (mut m, _d) = temp_mixer(board, &format!("bt-{board}"));
            let dir = m.output_file.parent().unwrap().to_path_buf();
            let log = dir.join("btaudio.log");
            let fake = dir.join("btaudio");
            std::fs::write(&fake, format!("#!/bin/sh\necho \"$*\" >> \"{}\"\n", log.display())).unwrap();
            std::fs::set_permissions(&fake, std::fs::Permissions::from_mode(0o755)).unwrap();
            m.btaudio = fake;
            m.save(40).unwrap();                       // the wired output's level
            put_output(&m, "bluetooth");
            assert_eq!(m.output_name(), "bluetooth");
            assert_eq!(m.level_with(|_| panic!("no amixer for the headset")), Some(70));
            assert!(m.set_args(55).is_empty());
            m.set(55);
            assert_eq!(std::fs::read_to_string(&log).unwrap(), "volume 55\n");
            assert_eq!(std::fs::read_to_string(m.level_dir.join("level-bluetooth")).unwrap(), "55\n");
            assert_eq!(m.level_with(|_| None), Some(55));
            // the headset dropped: the wired level is untouched
            put_output(&m, "speaker");
            assert_eq!(m.level_with(|_| None), Some(40));
        }
    }
}
