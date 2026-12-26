//! The protocol of the input daemon's socket, `/run/lume/input.sock` (lume-hud-actions D2,
//! D11, D13). SOCK_SEQPACKET, one message per packet; the header of
//! `aports/lume-input/input.c` describes the same protocol and both change together.
//!
//! ```text
//! daemon -> client   quit | app_menu | save_state | load_state | screenshot | hud
//!                    slot_prev | slot_next
//!                    fn_tap | fn_hold <button>=<action>... | fn_release
//!                    volume [<pct>] | brightness [<pct>]
//!                    nav up|down|left|right|a|b|x        (only to the capturing client)
//!                    power_tap | power_hold | suspend <seq> | resume <seq>   (sleep, D11)
//! client -> daemon   tap KEY_<name> | capture on | capture off | suspend_ok <seq>
//! ```
//!
//! The sleep messages (device-fixes D11) are frozen in [`crate::sleep`]: `power_tap` and
//! `power_hold` are informational (lume-input already made the request), `suspend <seq>` is
//! answered with `suspend_ok <seq>` once the client paused and stopped drawing (deadline
//! [`crate::sleep::CLIENT_REPLY`]), `resume <seq>` has no answer.
//!
//! Unknown messages come from a newer daemon and are ignored by the reader (`parse` gives
//! None).

/// A chord action, by name (the profile's `chord <code> <action>`).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum Action {
    Quit,
    AppMenu,
    SaveState,
    LoadState,
    Screenshot,
    Hud,
    /// Fn+◀ / Fn+▶: the previous / next save state slot (launcher-adjustments 12.3, D10)
    SlotPrev,
    SlotNext,
}

impl Action {
    pub const ALL: [Action; 8] = [
        Action::AppMenu,
        Action::SaveState,
        Action::LoadState,
        Action::SlotPrev,
        Action::SlotNext,
        Action::Screenshot,
        Action::Hud,
        Action::Quit,
    ];

    pub fn as_str(self) -> &'static str {
        match self {
            Action::Quit => "quit",
            Action::AppMenu => "app_menu",
            Action::SaveState => "save_state",
            Action::LoadState => "load_state",
            Action::Screenshot => "screenshot",
            Action::Hud => "hud",
            Action::SlotPrev => "slot_prev",
            Action::SlotNext => "slot_next",
        }
    }

    pub fn parse(s: &str) -> Option<Action> {
        Action::ALL.into_iter().find(|a| a.as_str() == s)
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Nav {
    Up,
    Down,
    Left,
    Right,
    A,
    B,
    X,
}

/// One entry of the `fn_hold` table: the short name of the button (the glyph on the screen:
/// `B`, `R1`, `Start`, `Vol`) and the action's name as the daemon sent it (an action this
/// side does not know yet, like `brightness`, is kept as text).
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct HoldEntry {
    pub button: String,
    pub action: String,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Message {
    Action(Action),
    FnTap,
    FnHold(Vec<HoldEntry>),
    FnRelease,
    /// after a volume key: the new level in percent (game-experience-tuning 18.5), None from
    /// an older daemon or when it could not read the level
    Volume(Option<u8>),
    /// after Fn + a volume key: the new backlight level in percent, as Volume
    Brightness(Option<u8>),
    Nav(Nav),
    /// `power_tap`, `power_hold`, `suspend <seq>`, `resume <seq>` (device-fixes D11).
    Sleep(crate::sleep::Notice),
}

/// A message of the daemon; None for an unknown one (ignored).
pub fn parse(msg: &str) -> Option<Message> {
    if let Some(n) = crate::sleep::Notice::parse(msg) {
        return Some(Message::Sleep(n));
    }
    let msg = msg.trim();
    let (word, rest) = match msg.split_once(' ') {
        Some((w, r)) => (w, r.trim()),
        None => (msg, ""),
    };
    Some(match (word, rest) {
        ("fn_tap", "") => Message::FnTap,
        ("fn_release", "") => Message::FnRelease,
        ("volume", pct) => Message::Volume(level(pct)?),
        ("brightness", pct) => Message::Brightness(level(pct)?),
        ("fn_hold", table) => Message::FnHold(
            table
                .split_whitespace()
                .filter_map(|pair| {
                    let (b, a) = pair.split_once('=')?;
                    (!b.is_empty() && !a.is_empty()).then(|| HoldEntry { button: b.into(), action: a.into() })
                })
                .collect(),
        ),
        ("nav", dir) => Message::Nav(match dir {
            "up" => Nav::Up,
            "down" => Nav::Down,
            "left" => Nav::Left,
            "right" => Nav::Right,
            "a" => Nav::A,
            "b" => Nav::B,
            "x" => Nav::X,
            _ => return None,
        }),
        (w, "") => Message::Action(Action::parse(w)?),
        _ => return None,
    })
}

/// The percent after `volume` / `brightness`: Some(None) for the bare word, Some(Some(p))
/// for 0-100, None (an unknown message) for anything else.
fn level(arg: &str) -> Option<Option<u8>> {
    if arg.is_empty() {
        return Some(None);
    }
    arg.parse::<u8>().ok().filter(|p| *p <= 100).map(Some)
}

/// Where lume-ui leaves the theme's colors of the level lines (`volume=rrggbb`,
/// `brightness=rrggbb`), read by lume-input for RetroArch and by lume-run for lume-menu.
pub fn level_colors_path() -> std::path::PathBuf {
    crate::paths::storage().join("system/lume/level-colors")
}

/// The color of a level line from the text of `level-colors`: the brightness (`left`) or the
/// volume; the defaults of lume-input when the file has no valid one (white, the accent blue).
pub fn level_color(colors: &str, left: bool) -> String {
    let key = if left { "brightness=" } else { "volume=" };
    colors
        .lines()
        .filter_map(|l| l.strip_prefix(key))
        .filter_map(|v| v.get(..6).filter(|h| h.chars().all(|c| c.is_ascii_hexdigit())))
        .last()
        .map(str::to_ascii_lowercase)
        .unwrap_or_else(|| (if left { "ffffff" } else { "4db3ff" }).into())
}

/// The brightness line's risk zone from the text of `level-colors` (launcher-adjustments 2.4):
/// `brightness_zone=<percent>` (written by lume-ui only on a board whose profile declares
/// `backlight_warn`) and the theme's `caution=rrggbb` (the Lume amber when missing). None
/// without a valid zone: the line has none.
pub fn level_zone(colors: &str) -> Option<(u8, String)> {
    let zone = colors
        .lines()
        .filter_map(|l| l.strip_prefix("brightness_zone="))
        .filter_map(|v| v.trim().parse::<u8>().ok().filter(|p| *p <= 100))
        .last()?;
    let risk = colors
        .lines()
        .filter_map(|l| l.strip_prefix("caution="))
        .filter_map(|v| v.get(..6).filter(|h| h.chars().all(|c| c.is_ascii_hexdigit())))
        .last()
        .map(str::to_ascii_lowercase)
        .unwrap_or_else(|| "ffb74d".into());
    Some((zone, risk))
}

/// `tap KEY_<name>`: a press and a release of a keyboard key on the virtual device (a runner
/// action `key:KEY_F2`). Only `KEY_` followed by capitals, digits or `_` is accepted here;
/// the daemon also refuses names out of its table.
pub fn tap(key: &str) -> Result<String, String> {
    if is_key_name(key) {
        Ok(format!("tap {key}"))
    } else {
        Err(format!("{key:?} is not a KEY_ code"))
    }
}

pub fn is_key_name(key: &str) -> bool {
    code_name(key, "KEY_")
}

/// `tap BTN_<name>`: a press and a release of a button of the pad the game sees (a runner action
/// `pad:BTN_TRIGGER_HAPPY5`); lume-input takes it only for a button of the ArkOS persona, while
/// the persona is on (psp-n64-portmaster D9).
pub fn pad_tap(button: &str) -> Result<String, String> {
    if is_pad_name(button) {
        Ok(format!("tap {button}"))
    } else {
        Err(format!("{button:?} is not a BTN_ code"))
    }
}

pub fn is_pad_name(button: &str) -> bool {
    code_name(button, "BTN_")
}

fn code_name(name: &str, prefix: &str) -> bool {
    name.strip_prefix(prefix)
        .is_some_and(|n| !n.is_empty() && n.chars().all(|c| c.is_ascii_uppercase() || c.is_ascii_digit() || c == '_'))
}

pub const CAPTURE_ON: &str = "capture on";
pub const CAPTURE_OFF: &str = "capture off";

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn valid_messages() {
        assert_eq!(parse("quit"), Some(Message::Action(Action::Quit)));
        assert_eq!(parse("save_state\n"), Some(Message::Action(Action::SaveState)));
        assert_eq!(parse("slot_prev"), Some(Message::Action(Action::SlotPrev)));
        assert_eq!(parse("slot_next"), Some(Message::Action(Action::SlotNext)));
        for a in Action::ALL {
            assert_eq!(parse(a.as_str()), Some(Message::Action(a)));
        }
        assert_eq!(parse("fn_tap"), Some(Message::FnTap));
        assert_eq!(parse("fn_release"), Some(Message::FnRelease));
        assert_eq!(parse("volume"), Some(Message::Volume(None)));
        assert_eq!(parse("brightness"), Some(Message::Brightness(None)));
        assert_eq!(parse("volume 0"), Some(Message::Volume(Some(0))));
        assert_eq!(parse("volume 75\n"), Some(Message::Volume(Some(75))));
        assert_eq!(parse("brightness 100"), Some(Message::Brightness(Some(100))));
        assert_eq!(parse("brightness 5"), Some(Message::Brightness(Some(5))));
        assert_eq!(parse("nav up"), Some(Message::Nav(Nav::Up)));
        assert_eq!(parse("nav b"), Some(Message::Nav(Nav::B)));
        assert_eq!(parse("nav x"), Some(Message::Nav(Nav::X)));
    }

    #[test]
    fn fn_hold_reads_the_table_in_pairs() {
        let m = parse("fn_hold B=app_menu R1=save_state Start=quit Vol=brightness").unwrap();
        let Message::FnHold(t) = m else { panic!() };
        let pairs: Vec<(&str, &str)> = t.iter().map(|e| (e.button.as_str(), e.action.as_str())).collect();
        assert_eq!(pairs, [("B", "app_menu"), ("R1", "save_state"), ("Start", "quit"), ("Vol", "brightness")]);
        // broken pairs are skipped, an empty table is still a hold
        let Some(Message::FnHold(t)) = parse("fn_hold B= =x Y=screenshot junk") else { panic!() };
        assert_eq!(t, [HoldEntry { button: "Y".into(), action: "screenshot".into() }]);
        assert_eq!(parse("fn_hold"), Some(Message::FnHold(vec![])));
    }

    #[test]
    fn sleep_messages() {
        use crate::sleep::Notice;
        assert_eq!(parse("power_tap"), Some(Message::Sleep(Notice::PowerTap)));
        assert_eq!(parse("power_hold"), Some(Message::Sleep(Notice::PowerHold)));
        assert_eq!(parse("suspend 3"), Some(Message::Sleep(Notice::Suspend(3))));
        assert_eq!(parse("resume 3\n"), Some(Message::Sleep(Notice::Resume(3))));
        assert_eq!(crate::sleep::suspend_ok(3), "suspend_ok 3");
    }

    #[test]
    fn unknown_messages_are_ignored() {
        for m in ["", "reboot", "nav sideways", "quit now", "fn_tap 2", "QUIT", "suspend", "resume 0", "power_tap x",
                  "volume 101", "volume -1", "volume x", "brightness 50 x", "brightness 5.5"] {
            assert_eq!(parse(m), None, "{m:?}");
        }
    }

    #[test]
    fn level_colors_come_from_the_file_or_the_defaults() {
        let text = "volume=AABBCC\nbrightness=123456\n";
        assert_eq!(level_color(text, false), "aabbcc");
        assert_eq!(level_color(text, true), "123456");
        assert_eq!(level_color("", false), "4db3ff");
        assert_eq!(level_color("", true), "ffffff");
        // a broken value is skipped, as lume-input does
        assert_eq!(level_color("volume=12zz56\nbrightness=abc\n", false), "4db3ff");
        assert_eq!(level_color("volume=12zz56\nbrightness=abc\n", true), "ffffff");
    }

    #[test]
    fn the_risk_zone_comes_from_the_file_only_when_the_board_has_one() {
        let text = "volume=4cc2ff\nbrightness=ffffff\ncaution=FFB95C\nbrightness_zone=70\n";
        assert_eq!(level_zone(text), Some((70, "ffb95c".into())));
        // the caution color defaults to the Lume amber
        assert_eq!(level_zone("brightness_zone=70\n"), Some((70, "ffb74d".into())));
        // no zone line (the R36S), or a broken one: no zone
        for bad in ["volume=4cc2ff\nbrightness=ffffff\ncaution=ffb74d\n", "brightness_zone=101\n",
                    "brightness_zone=x\n", "brightness_zone=-1\n", ""] {
            assert_eq!(level_zone(bad), None, "{bad:?}");
        }
        // the brightness color is not taken for the zone
        assert_eq!(level_color(text, true), "ffffff");
    }

    #[test]
    fn tap_takes_only_key_codes() {
        assert_eq!(tap("KEY_F2").unwrap(), "tap KEY_F2");
        assert_eq!(tap("KEY_RIGHTSHIFT").unwrap(), "tap KEY_RIGHTSHIFT");
        for bad in ["BTN_A", "KEY_", "key_f2", "KEY_F2 x", "60", ""] {
            assert!(tap(bad).is_err(), "{bad:?}");
        }
    }

    #[test]
    fn pad_tap_takes_only_button_codes() {
        assert_eq!(pad_tap("BTN_TRIGGER_HAPPY5").unwrap(), "tap BTN_TRIGGER_HAPPY5");
        for bad in ["KEY_F2", "BTN_", "btn_a", "BTN_A x", ""] {
            assert!(pad_tap(bad).is_err(), "{bad:?}");
        }
    }
}
