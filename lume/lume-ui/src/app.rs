//! The launcher itself (lume-launcher tasks 7.3 to 7.7): screens, overlays and navigation,
//! drawn through [`Canvas`]. Event driven: `handle` changes the state and says whether a
//! frame is needed, `draw` paints one frame, `wait` says how long the main loop may sleep
//! (forever unless an animation, the System panel or a toast needs a wake-up).

use std::borrow::Cow;
use std::collections::{BTreeMap, BTreeSet};
use std::path::PathBuf;
use std::time::{Duration, Instant};

use lume_core::catalog::{Catalog, Emulator, Lines, Smooth};
use lume_core::gameid::Card;
use lume_core::options::{Field, Layer, Options};
use lume_core::runner::{Kind, Runner};
use lume_core::settings::Settings;

use crate::canvas::{Align, Canvas, Color, Rect, TextureId};
use crate::i18n::{Texts, LANGUAGES};
use crate::input::Action;
use crate::launch::{self, Dirs, Slot, ASPECTS};
use crate::library::{GameRef, Library};
use crate::lru::Lru;
use crate::marked::{self, Look, Weight};
use crate::slots::{Outcome, SlotList, SlotRow};
use crate::state::State;
use crate::system::SystemAdapter;
use crate::theme::{IconFile, Theme, Themes};

/// The About item of the Settings and the package list (launcher-adjustments 17.3).
mod about_panel;
mod bios_sheet;
/// The games of the two cards (second-card 2.3).
mod cards;
mod slot2;
mod clock_sheet;
mod colors_panel;
mod control;
pub use colors_panel::ColorsUi;
pub use about_panel::{PackageList, ROWS as PACKAGE_ROWS};
/// The Bluetooth panel of the Settings (launcher-adjustments 7.3).
#[path = "bt.rs"]
pub mod bt;
/// Playing with another console: the game menu's line, the invitations, the copies of the save
/// (lume-link 5.2).
mod link_panel;
/// The pad and the button profile of a game (controller-profiles 3.1).
mod pads_panel;
pub use link_panel::{warn_color, LinkStep};
/// The Photos: the pictures of Fn+Y (launcher-adjustments 21.2).
mod shots_panel;
pub use shots_panel::{ShotsUi, SHOT_COLS};
/// The Storage app: games, saves and states between the cards (second-card 4.3).
mod storage_panel;
use storage_panel::StorageUi;
/// The Wi-Fi panel of the Settings and the password keyboard (launcher-adjustments 6.3).
mod wifi_panel;
pub use wifi_panel::{LastKey, PassKb, WItem, WSheet, PASS_MAX, PASS_MIN};

/// A console logo of a card theme, decoded for the Dock: its texture, its size, and its kind
/// (a colored image drawn with its own colors, or a mask painted in the icon color).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Logo {
    pub tex: TextureId,
    pub size: Rect,
    pub color: bool,
}

/// The small picture of a save state row: its file, the file's date and the texture with the
/// picture's part of it (None: no picture or not decodable).
type SlotThumb = (PathBuf, Option<std::time::SystemTime>, Option<(TextureId, Rect)>);

/// lume-run codes (D1)
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Exit {
    Shutdown = 0,
    Launch = 64,
    /// the RetroArch menu without a game: Settings > RetroArch, an item only in the Advanced
    /// mode (device-fixes D19 took it out, launcher-adjustments 8.2 brings it back there)
    RetroArch = 65,
    /// restart the session (frozen in the session contract, docs/FRONTEND.md; the system menu)
    Restart = 66,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Ev {
    Input(Action, bool),
    /// a key of a keyboard: it types into the Wi-Fi password when its keyboard is open, and
    /// is its action ([`crate::input::map_key`]) everywhere else (6.3)
    Key(crate::input::KeyPress),
    /// a timer of `wait` expired
    Tick,
    /// the index generation changed (scan finished)
    Reload,
    /// the lists of card 2, read by the thread that follows it (second-card 2.3); None: card 2 is
    /// not in use any more
    Card2(Option<std::sync::Arc<crate::library::Card2Lists>>),
    /// a cover of card 2 came that the frame did not wait for (second-card D21)
    Cover,
    /// what lume-card says of card 2, from the same thread (second-card 3.2)
    Slot2(Option<lume_core::cardreq::Card2Seen>),
    /// a line of `lume-index --progress`
    Progress(usize, usize),
    UpdateDone(bool),
    /// the long task that runs now, from its progress file (launcher-adjustments 5.3), or
    /// None when none runs any more
    LongTask(Option<(String, lume_core::progress::Progress)>),
    /// a volume key changed the level (percent), told by the input daemon
    Volume(u8),
    /// Fn + a volume key changed the screen brightness (percent), told by the input daemon
    Brightness(u8),
    /// the battery level (percent) or charging state changed
    Battery(u8, bool),
    /// Wi-Fi or Bluetooth connected or not any more (Wi-Fi, Bluetooth)
    Network(bool, bool),
    /// the Fn button was tapped (D19; used by 9.11)
    FnTap,
    /// Fn is held, with the table of the button actions (D19; used by 9.11 and 9.13)
    FnHold(Vec<lume_core::input::HoldEntry>),
    /// Fn was released
    FnRelease,
    /// a sleep notice of the input daemon (D11; used by 8.5)
    Sleep(lume_core::sleep::Notice),
    /// the state file of `lume-link` changed (lume-link 5.2): what it says now (None: no
    /// `lume-link` runs, or the file is not readable by this version)
    Link(Option<Box<lume_core::link::LinkState>>),
    /// the pictures of Fn+Y as the folder holds them now, newest first (launcher-adjustments
    /// 21.2): read by the watcher thread after the first frame and on each change of the folder
    Shots(Vec<lume_core::shots::Shot>),
    /// a request line read from the launcher's `cmd` (lume-integration 4.3, [`lume_core::ui`])
    Control(String),
    /// what a thread of the Storage app read or did (second-card 4.3)
    Storage(crate::storage::Answer),
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum DockItem {
    Favorites,
    System(usize),
    Recent,
    /// the pictures of Fn+Y (launcher-adjustments 21.2), only with at least one
    Shots,
    /// the games, saves and states of the cards (second-card 4.3)
    Storage,
    Settings,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ListKind {
    System(usize),
    Favorites,
    Recent,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Screen {
    Dock,
    Grid,
    Settings,
    /// the Photos: the grid of the pictures, their full view and the delete confirmation (21.2)
    Shots,
    /// the Storage app, with its sheets and the job that runs (second-card 4.3)
    Storage,
}

pub struct Grid {
    pub kind: ListKind,
    pub all: Vec<GameRef>,
    pub items: Vec<GameRef>,
    pub focus: usize,
    pub top: usize,
    pub filter: String,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Row {
    Start,
    /// "Play with another console" (lume-link 5.2): right after Start, only with another
    /// console on the cable and a game that links
    Link,
    StartState,
    /// opens the game's Settings submenu
    Settings,
    Emulator,
    Aspect,
    /// the smoothing of the picture (picture-smoothing), for a libretro core
    Smooth,
    /// what the slow screen of a handheld does with the frames before (game-integrity-effects D22)
    Screen,
    /// the lines over the picture (game-integrity-effects D23), for a libretro core
    Lines,
    /// the pad of the original console and its button profile (controller-profiles 3.1)
    Pad,
    Map,
    /// the overclock choice (Default, On, Off) of the game, or of the console in its options: any
    /// emulator, only on a console with a factory point to unlock
    /// (overclock-and-factory-settings 6.4, 9.2)
    Overclock,
    /// the performance choice (Default, On, Off) of the game, or of the console in its options
    /// (overclock-and-factory-settings 8.1)
    Performance,
    Favorite,
    ClearGames,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum SetRow {
    Wifi,
    Bluetooth,
    Language,
    Theme,
    /// display options: the battery's percent, Show clock
    Display,
    /// "Set the time" (launcher-adjustments 3.3): date and time fields, a vertical confirmation
    SetTime,
    Volume,
    Brightness,
    /// "Energy" (battery-tracking 6.5): Battery protection, Stop charging at, Power off at
    /// critical battery, written to the card's `power.conf` for lume-power
    Energy,
    System,
    /// "About" (launcher-adjustments 17.3): the versions of the system and every package
    About,
    /// the card's maintenance: free space, last runs, Optimize now, Check on next boot (D5)
    Card,
    /// "USB" (lume-link 4.2, prototype `?tela=usbssh*`): "PC access by cable" (`usb_ssh` in
    /// `settings.toml`, obeyed by usb-gadget at once, no confirmation), the console's address on
    /// the cable while it is on, and the note of what changes
    Usb,
    /// the last item: Update lists, "Full menu" (the full RetroArch menu, `advanced_mode` in
    /// `settings.toml`; turning it on asks a vertical confirmation, turning it off does not) and,
    /// with it on, the RetroArch menu without a game (exit 65) (launcher-adjustments 8.2, 8.4)
    Games,
}

/// "Set the time" (launcher-adjustments 3.1, 3.3): the fields year, month, day, hour and
/// minute (the same order in every language), and the focused one.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct TimeEdit {
    /// year, month (1-12), day, hour (0-23), minute
    pub v: [i32; 5],
    pub field: usize,
}

/// (lowest, highest, L1/R1 jump) of each field; the day's highest is the month's length.
const TIME_FIELDS: [(i32, i32, i32); 5] = [(2025, 2099, 10), (1, 12, 3), (1, 31, 7), (0, 23, 6), (0, 59, 10)];

fn days_in(year: i32, month: i32) -> i32 {
    match month {
        2 if (year % 4 == 0 && year % 100 != 0) || year % 400 == 0 => 29,
        2 => 28,
        4 | 6 | 9 | 11 => 30,
        _ => 31,
    }
}

impl TimeEdit {
    /// The local time of `epoch`, the year kept in the fields' range (a clock never set reads
    /// the build date or 1970).
    pub fn at(epoch: i64) -> TimeEdit {
        let tm = local_tm(epoch);
        let y = (tm.tm_year + 1900).clamp(TIME_FIELDS[0].0, TIME_FIELDS[0].1);
        let mut t = TimeEdit { v: [y, tm.tm_mon + 1, tm.tm_mday, tm.tm_hour, tm.tm_min], field: 0 };
        t.v[2] = t.v[2].min(days_in(t.v[0], t.v[1]));
        t
    }

    /// ▲▼ (`by` ±1) or L1/R1 (± the field's jump): the year stops at its ends, the others wrap;
    /// the day follows the month's length.
    pub fn change(&mut self, by: i32) {
        let f = self.field;
        let (lo, hi, _) = TIME_FIELDS[f];
        let hi = if f == 2 { days_in(self.v[0], self.v[1]) } else { hi };
        self.v[f] = if f == 0 { (self.v[0] + by).clamp(lo, hi) } else { lo + (self.v[f] - lo + by).rem_euclid(hi - lo + 1) };
        self.v[2] = self.v[2].min(days_in(self.v[0], self.v[1]));
    }

    pub fn jump(&self) -> i32 {
        TIME_FIELDS[self.field].2
    }

    /// "2026-12-02  21:40", the confirmation's line.
    pub fn text(&self) -> String {
        let v = self.v;
        format!("{}-{:02}-{:02}  {:02}:{:02}", v[0], v[1], v[2], v[3], v[4])
    }

    /// The fields as seconds since the epoch, in the local zone (mktime).
    pub fn epoch(&self) -> Option<u64> {
        let v = self.v;
        // SAFETY: mktime reads and normalizes the given struct only
        let t = unsafe {
            let mut tm: libc::tm = std::mem::zeroed();
            tm.tm_year = v[0] - 1900;
            tm.tm_mon = v[1] - 1;
            tm.tm_mday = v[2];
            tm.tm_hour = v[3];
            tm.tm_min = v[4];
            tm.tm_isdst = -1;
            libc::mktime(&mut tm)
        };
        u64::try_from(t).ok()
    }
}

use lume_core::time::local_tm;

fn now_epoch() -> i64 {
    std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).map_or(0, |d| d.as_secs() as i64)
}

/// How long the clock waits for the service's answer to "Set the time".
const TIME_ANSWER: Duration = Duration::from_secs(10);

/// Unused space after ROMS below this is the partition alignment, not worth a line.
const SPARE_MIN: u64 = 256 << 20;

/// How long the Card panel waits for the service to say how much ROMS can grow, and how often it
/// looks (only while it waits).
const PLAN_WAIT: Duration = Duration::from_secs(3);
const PLAN_TICK: Duration = Duration::from_millis(50);

/// What the Card panel shows (device-fixes D5, launcher-adjustments 15.4), read when the
/// item is focused: nothing runs while it is open, "Optimize now" restarts into it.
#[derive(Debug, Clone, Default)]
pub struct CardPanel {
    /// free bytes of the games partition
    pub free: Option<u64>,
    /// boot numbers of the last optimization (TRIM) and the last check (None: never)
    pub last_trim: Option<u64>,
    pub last_check: Option<u64>,
    /// the result of the last optimization: ok with the freed bytes, or fail
    pub result: Option<lume_core::cardreq::Status>,
    /// the BOOT check of the same optimization (15.12): ok with the bytes of lost clusters
    /// recovered (0: nothing to fix), or fail; None on cards optimized before it
    pub boot_check: Option<lume_core::cardreq::Status>,
    /// unused bytes after ROMS (None: none worth showing)
    pub spare: Option<u64>,
    /// how much ROMS can grow into them (15.11); None until the service answers
    pub growth: Option<lume_core::cardreq::Growth>,
    /// the last expansion: its boot and its result
    pub last_expand: Option<u64>,
    pub expanded: Option<lume_core::cardreq::Status>,
    /// the card in slot 2 (launcher-adjustments 20.2), its bytes: "Install on card 2"
    pub card2: Option<u64>,
    /// the result of this boot's run on card 2: ok with the bytes of its ROMS, or fail
    pub card2_done: Option<lume_core::cardreq::Status>,
    /// the result of the last format of card 2, the same way (second-card D16)
    pub format_done: Option<lume_core::cardreq::Status>,
    /// what lume-card says of card 2 (second-card D11); None while it says nothing
    pub slot2: Option<lume_core::cardreq::Card2Seen>,
    /// free bytes of card 2 while it is in use
    pub card2_free: Option<u64>,
    /// the focus was on the release of card 2, which has no line while the service works
    release_held: bool,
}

/// The action lines of the Card panel, in order.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum CardAction {
    Optimize,
    Expand,
    /// "Remove card 2 safely" (second-card D11)
    Eject,
    /// "Use card 2 again", after a removal or a refusal that may pass
    UseAgain,
    /// "Format card 2" (second-card D16)
    Format2,
    /// install on card 2 (20.2)
    Card2,
}

impl CardPanel {
    /// The panel offers "Expand to the end of the card".
    fn can_expand(&self) -> bool {
        self.spare.is_some() && self.growth.is_some_and(|g| g.bytes() >= SPARE_MIN)
    }

    /// The action lines: Optimize now, Expand (15.11), the removal of card 2 or its use again,
    /// Format card 2 (second-card D16), Install on card 2 (20.2).
    pub fn actions(&self) -> Vec<CardAction> {
        let mut a = vec![CardAction::Optimize];
        if self.can_expand() {
            a.push(CardAction::Expand);
        }
        let slot = self.slot2.as_ref().map(|s| s.card.slot);
        match slot2::release_action(slot) {
            Some(lume_core::cardreq::Verb::EjectCard2) => a.push(CardAction::Eject),
            Some(_) => a.push(CardAction::UseAgain),
            None => {}
        }
        if self.offers_install() {
            a.push(CardAction::Format2);
            a.push(CardAction::Card2);
        }
        a
    }

    /// "Format card 2" and "Install on card 2" are lines of the panel.
    fn offers_install(&self) -> bool {
        self.card2.is_some() && slot2::may_install(self.slot2.as_ref().map(|s| s.card.slot))
    }
}

/// The text of the reason of a failed run on card 2 (`fail <code>` of the service's worker
/// `card2`, launcher-adjustments 20.2); the codes the player cannot act on share one text.
fn card2_fail_key(code: &str) -> &'static str {
    match code.split_whitespace().next().unwrap_or("") {
        "small" => "card2_f_small",
        "mounted" => "card2_f_mounted",
        "system" => "card2_f_system",
        "nocard" => "card2_f_nocard",
        "write" => "card2_f_write",
        "verify" => "card2_f_verify",
        "game" => "card2_f_game",
        "copy" => "card2_f_copy",
        "pc" => "card2_f_pc",
        "busy" => "card2_f_busy",
        "samecid" => "card2_f_samecid",
        "gone" => "card2_f_gone",
        "source" => "card2_f_source",
        "readonly" => "s2_rReadOnly",
        _ => "card2_f_other",
    }
}

/// A byte count as GB with one decimal ("58,4 GB" outside English, as the prototype).
fn gb_text(bytes: u64, lang: &str) -> String {
    let t = format!("{:.1} GB", bytes as f64 / 1e9);
    if lang == "en" {
        t
    } else {
        t.replace('.', ",")
    }
}

/// A byte count as MB below 1 GB ("298 MB"), else as `gb_text`: the space the BOOT check
/// recovers is often a few hundred MB, which one decimal of GB would hide (15.12).
fn size_text(bytes: u64, lang: &str) -> String {
    if bytes >= 1_000_000_000 {
        return gb_text(bytes, lang);
    }
    format!("{} MB", (bytes as f64 / 1e6).round().max(1.0) as u64)
}

/// The levels "Stop charging at" cycles through (the approved prototype, 6.4).
pub const CHARGE_LEVELS: [u32; 3] = [80, 85, 90];

/// The Energy panel (battery-tracking 6.5, D9): what the power service has in force.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Energy {
    /// the charge protection (`charge cap=on`, or a pause level under 100)
    pub protect: bool,
    /// the pause level shown and written when the protection is on
    pub limit: u32,
    /// the console can pause the charge (`charge_pause`): without it "Stop charging at" hides
    pub pause: bool,
    /// the automatic power off at the critical level (`battery shutdown=`)
    pub shutdown: bool,
    /// the overclock mode in force (`power.state` `overclock`)
    pub overclock: bool,
    /// the console has a factory point to unlock (`overclock_points`): without it the
    /// "Overclock" line hides (the vm)
    pub oc_point: bool,
    /// the performance mode in force for every game (`power.state` `performance`)
    pub performance: bool,
}

impl Default for Energy {
    /// The factory values: protection on at 80%, no automatic power off (D6, 4.1), overclock
    /// off and no point to unlock until the service says so, performance mode off.
    fn default() -> Energy {
        Energy { protect: true, limit: 80, pause: true, shutdown: false, overclock: false, oc_point: false, performance: false }
    }
}

impl Energy {
    /// From the service's published state (already merged), else from the card's file, else
    /// the factory values.
    pub fn read(state: &std::path::Path, conf: &std::path::Path) -> Energy {
        let level = |l: u32| if l < 100 { l } else { 80 };
        if let Some(st) = lume_core::powerstate::PowerState::read(state) {
            return Energy {
                protect: st.charge_cap || st.charge_limit < 100,
                limit: level(st.charge_limit),
                pause: st.charge_pause,
                shutdown: st.battery_shutdown,
                overclock: st.overclock,
                oc_point: st.overclock_cpu.is_some() || st.overclock_gpu.is_some(),
                performance: st.performance,
            };
        }
        let d = Energy::default();
        match lume_core::powerconf::PowerConf::load(conf) {
            Ok(c) => {
                let limit = c.charge_limit();
                Energy {
                    protect: c.charge_cap().unwrap_or(true) || limit.is_some_and(|l| l < 100),
                    limit: limit.map_or(d.limit, level),
                    pause: d.pause,
                    shutdown: c.battery_shutdown().unwrap_or(d.shutdown),
                    overclock: c.overclock().unwrap_or(d.overclock),
                    // the card's file does not know the console: no point, no line
                    oc_point: d.oc_point,
                    performance: c.performance().unwrap_or(d.performance),
                }
            }
            Err(_) => d,
        }
    }

    /// The panel's lines: "Stop charging at" only with the protection on and a console that
    /// can pause (the approved prototype hides it; the R36S has the cap only); "Overclock"
    /// only on a console with a factory point to unlock; "Performance mode" always.
    pub fn lines(&self) -> Vec<EnergyLine> {
        let mut v = vec![EnergyLine::Protect];
        if self.protect && self.pause {
            v.push(EnergyLine::Level);
        }
        v.push(EnergyLine::Critical);
        if self.oc_point {
            v.push(EnergyLine::Overclock);
        }
        v.push(EnergyLine::Performance);
        // the launcher's own two (18.1), always there; the time without effect while it is off
        v.extend([EnergyLine::IdleSuspend, EnergyLine::SuspendAfter]);
        v
    }

    /// The level after `dir` (±1) in CHARGE_LEVELS, wrapping; a level outside the list (set by
    /// hand in the file) goes to the nearest one on that side.
    pub fn next_level(&self, dir: i32) -> u32 {
        let n = CHARGE_LEVELS.len() as i32;
        let i = match CHARGE_LEVELS.iter().position(|l| *l == self.limit) {
            Some(i) => (i as i32 + dir).rem_euclid(n),
            None if dir > 0 => CHARGE_LEVELS.iter().position(|l| *l > self.limit).unwrap_or(0) as i32,
            None => CHARGE_LEVELS.iter().rposition(|l| *l < self.limit).unwrap_or(n as usize - 1) as i32,
        };
        CHARGE_LEVELS[i as usize]
    }
}

/// A line of the Energy panel.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum EnergyLine {
    Protect,
    Level,
    Critical,
    Overclock,
    /// "Performance mode" (overclock-and-factory-settings 8.1): `performance on|off`
    Performance,
    /// "Suspend when idle" and "Suspend after" (launcher-adjustments 18.1): in the launcher's
    /// `settings.toml`, not in `power.conf`
    IdleSuspend,
    SuspendAfter,
}

/// What a menu sheet shows on its left (10.9).
#[derive(Debug, Clone, Copy)]
enum Cover {
    /// the game's cover
    Game(GameRef),
    /// the console's logo (or its abbreviation)
    Console(usize),
    /// no column: the confirmation questions
    None,
    /// no column, the subtitle on up to three lines: the confirmations of the system layer
    /// (restart, power off, the Card panel's actions; launcher-adjustments 20.1)
    Ask,
    /// no column and no subtitle, as wide as its content (16.2 to 20 em): the system menu
    Narrow,
}

/// The value on the right of a sheet row.
enum SheetValue {
    None,
    Text(String),
    /// the sheet's own value (not inherited): the accent, bold
    Own(String),
    /// the favorite star, filled when on
    Star(bool),
}

struct SheetRow {
    label: String,
    value: SheetValue,
    enabled: bool,
    /// ◀▶ cycle it: ‹ › around the value when focused
    cycle: bool,
}

/// A line of a Settings panel that takes the focus (D14).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum PanelRow {
    /// one of a list of choices (language, theme): A or ◀▶ pick it
    Choice(usize),
    /// a level (volume, brightness): ◀▶ adjust it
    Level,
    /// an on/off value (battery percent): ◀▶ or A switch it
    Toggle,
    /// an action (update the lists): A runs it
    Action,
}

enum Overlay {
    /// game menu (Some(game)) or console options (None) of a system; `sub`: the game's
    /// Settings submenu (emulator, aspect, smoothing)
    Menu { sys: usize, game: Option<GameRef>, focus: usize, sub: bool },
    /// save states of a game: the scrollable list, the picture of the focused one and the
    /// delete confirmation (launcher-adjustments 12.2)
    Slots(SlotList),
    /// the copies of a game's save made before the matches (lume-link 5.2, D7), from "Save
    /// states"; `ask`: the question of going back to the focused one (0 yes, 1 no)
    Copies { game: GameRef, focus: usize, ask: Option<usize> },
    Keyboard { focus: usize },
    /// the BIOS files a game lacks, in place of the game (msx-core 2.4)
    Bios(bios_sheet::BiosSheet),
    /// the console lost the time, in place of a game that needs it (tamagotchi-core D4)
    Clock(clock_sheet::ClockSheet),
    /// the drawing of what each button does, over the options (controller-profiles 3.1)
    Pads(pads_panel::PadsPanel),
}

/// The system menu layer of the Fn button (device-fixes D19): above any screen or sheet,
/// with the input before the rest.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
struct SystemMenu {
    focus: usize,
    /// the vertical confirmation of Restart or Power off, when open
    confirm: Option<SysConfirm>,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
struct SysConfirm {
    kind: ConfirmKind,
    /// 0 the action (on top), 1 Cancel (below, the default)
    focus: usize,
}

/// What a confirmation of the system layer does.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum ConfirmKind {
    Restart,
    PowerOff,
    /// "Optimize now" of the Card panel: the request on the card, then a restart (15.4);
    /// Cancel and B close it, back to the panel (no system menu behind it)
    Optimize,
    /// "Expand to the end of the card" of the same panel (15.11), the same way
    Expand,
    /// "Install on card 2" of the same panel (20.2): the request to lume-card, no restart; the
    /// long-task screen follows its progress
    Card2,
    /// "Format card 2" of the same panel (second-card D16), the same way; `format_question` is its text
    Format2,
    /// "Set the time" (3.3): the request to the clock service; Cancel and B go back to the
    /// fields as they were
    SetTime,
    /// "Clear the games' options" of a console (second-card 3.2): `clear_for` says which; B and
    /// Cancel go back to the console's options
    ClearGames,
    /// turning the Advanced mode on (8.2): the warning of what it unlocks; Cancel and B keep
    /// it off, back to the panel
    Advanced,
}

/// The items of the system menu, in order.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum SysItem {
    Settings,
    Restart,
    PowerOff,
}

/// Power off first, Restart second, then Settings (user, 2026-12-01, launcher-adjustments 15.2);
/// no Suspend item (15.7: the power button's tap still suspends).
const SYS_ITEMS: [SysItem; 3] = [SysItem::PowerOff, SysItem::Restart, SysItem::Settings];

/// Where the Settings opened by the system menu came from: B goes back there (screen and
/// the sheet that was open).
struct SettingsOrigin {
    screen: Screen,
    overlay: Option<Overlay>,
}

/// L1/R1: a share of the list, never less than a page, faster when repeated quickly.
pub struct Jump {
    last: Option<(Instant, i32)>,
    pub speed: usize,
}

impl Jump {
    pub fn step(&mut self, now: Instant, dir: i32, len: usize, page: usize) -> usize {
        self.speed = match self.last {
            Some((t, d)) if d == dir && now.duration_since(t) < Duration::from_millis(700) => (self.speed * 2).min(8),
            _ => 1,
        };
        self.last = Some((now, dir));
        (len / 20).max(page).max(1) * self.speed
    }
}

/// Search keyboard (prototype): numbers, then QWERTY; the filter ignores case.
const KEYS: &[&str] = &["1234567890", "QWERTYUIOP", "ASDFGHJKL", "ZXCVBNM"];
/// keys of the last keyboard row, after the characters: space, backspace, clear, OK
const KEY_ACTIONS: usize = 4;
/// the keyboard opens on Q (row 1, column 0); focus is row * 16 + column
const KEY_START: usize = 16;
/// longest search text (prototype)
const SEARCH_MAX: usize = 24;
/// games in Recent
const RECENT_MAX: usize = 50;
/// The "button" of a hint for the left/right arrows: drawn as two triangles in a tonal chip
/// (the font has no ◀▶).
pub const NAV_LR: &str = "◀▶";
/// The same for up/down (▲▼).
pub const NAV_UD: &str = "▲▼";
/// The share of a Dock icon its symbol takes (star, gear, clock), the same for all.
pub const DOCK_SYMBOL: f32 = 0.42;

pub struct App<S: SystemAdapter> {
    pub texts: Texts,
    pub theme: Theme,
    themes: Themes,
    pub settings: Settings,
    settings_path: PathBuf,
    share: PathBuf,
    card: PathBuf,
    pub runtime: PathBuf,
    ra_cfg: PathBuf,
    catalog: Catalog,
    /// the romsets each arcade core lists, read when the first arcade game asks (never at the start)
    romsets: std::cell::OnceCell<lume_core::romsets::Romsets>,
    /// the core of the board or of the chip of each game asked about, by its file (one read each)
    boards: std::cell::RefCell<std::collections::HashMap<PathBuf, Option<String>>>,
    runners: BTreeMap<String, Runner>,
    options: Options,
    pub lib: Library,
    dirs: Dirs,
    arch: String,
    pub sys: S,
    pub screen: Screen,
    overlay: Option<Overlay>,
    /// the requests read from the service folder's `cmd` since the start, and the outcome of the
    /// last one (`ok`, `fail <why>`): keys of the launcher's state (lume-integration 4.3)
    control_requests: u64,
    control_last: String,
    /// the Fn system menu, over everything (D19)
    system: Option<SystemMenu>,
    /// the Fn hold hint (D19): the chords of the `fn_hold` table the launcher handles, as the
    /// (chord label, text key) of each row; the panel takes no input
    hold_hint: Option<Vec<(&'static str, &'static str)>>,
    /// the screen the Settings were opened from by the system menu (None: from the Dock)
    settings_from: Option<SettingsOrigin>,
    toast: Option<(String, Instant)>,
    /// what was last seen of card 2, its arrival still to be counted, a request of the panel on
    /// its way, and a game lume-run closed with it (second-card 3.2)
    card2_memory: slot2::Memory,
    /// the text of the last notice about card 2, drawn above the hints
    card2_notice: Option<String>,
    /// how long an arrived card with no game listed waits for its first scan
    pub card2_scan_wait: Duration,
    arrival: Option<slot2::Arrival>,
    card2_asked: Option<slot2::Asked>,
    card2_closed_game: bool,
    /// a game of card 2 just closed: until when a card that fails may have lost its last save
    card2_after_game: Option<Instant>,
    /// when the Card panel last asked for a check of card 2
    card2_checked: Option<Instant>,
    /// the console whose games' options the open question clears
    clear_for: Option<String>,
    /// the question of "Format card 2", with what was counted on the card when it was asked
    format_question: String,
    /// the volume bar outside the Settings: level and when it goes away
    pub volume_bar: Option<(u8, Instant)>,
    /// the brightness line on the left edge outside the Settings: level and when it goes away
    pub brightness_bar: Option<(u8, Instant)>,
    /// the status bar's battery: level and charging (None: no battery, nothing drawn)
    pub battery: Option<(u8, bool)>,
    /// the status bar's network: (Wi-Fi connected, Bluetooth connected)
    pub network: (bool, bool),
    pub dock: Vec<DockItem>,
    pub dock_focus: usize,
    pub grid: Option<Grid>,
    pub settings_focus: usize,
    /// the Settings list and the item `settings_focus` was on, as last seen: the list changes
    /// under the focus when a Wi-Fi or Bluetooth adapter comes or goes (6.5), and then the
    /// focus follows the item, not the index
    settings_row: Option<SetRow>,
    settings_seen: Vec<SetRow>,
    /// the focused line of the Settings panel (D14); None: the focus is on the list
    pub panel_focus: Option<usize>,
    /// the SSH code last drawn in the Wi-Fi panel (None: none yet, the panel waits for it)
    ssh_code_drawn: Option<String>,
    info:Option<(Instant, Vec<(&'static str, String)>)>,
    /// the About item's data, only while it has the focus, and its package list while open (17.3)
    about: Option<lume_core::about::About>,
    pub packages: Option<PackageList>,
    /// "Colors" of Display, while open (23.4), and its sample picture
    pub colors: Option<ColorsUi>,
    colors_pic: Option<(TextureId, Rect)>,
    /// the Card panel's data (read while the Card item is focused)
    pub card_info: Option<CardPanel>,
    /// the request folder of lume-card (/run/lume/card)
    pub card_run: PathBuf,
    /// the options of the games of card 2, by console: read with its lists
    card2_own: BTreeMap<String, (BTreeMap<String, Layer>, Option<Instant>)>,
    /// and its power.conf; each with when it was last read around a write of the launcher
    card2_power: (lume_core::powerconf::PowerConf, Option<Instant>),
    /// the thread that reads the covers of card 2, and until when this frame waits for it
    covers: Option<crate::covers::Covers>,
    covers_until: Instant,
    /// the clock (launcher-adjustments 3.3): the mark of a real time source was seen (the
    /// clock shows only with it), read at the start, each minute and after "Set the time"
    pub clock_mark: bool,
    /// a fixed "HH:MM" for the tests and the ruler (None: the local time)
    pub clock_fixed: Option<String>,
    /// the clock text last drawn: the minute tick redraws only when it changes
    clock_drawn: std::cell::RefCell<Option<String>>,
    /// "Set the time": the fields being edited (None: the panel only shows the time now)
    pub time_edit: Option<TimeEdit>,
    /// the request folder of the clock service (/run/lume/clock)
    pub clock_run: PathBuf,
    /// a time request waits for the service's answer since then
    /// "Set the time" asked, and the epoch asked: the answer of the service names the request
    time_asked: Option<(Instant, u64)>,
    /// when the Card panel asked the service how much ROMS can grow (15.11)
    plan_asked: Option<Instant>,
    level: BTreeMap<&'static str, u8>,
    /// cover texture and the part of it that is the image
    thumbs: Lru<GameRef, (TextureId, Rect)>,
    free_list: Vec<TextureId>,
    /// the launcher's own symbols (`@star`, `@gear`, ...), made once; None: not made
    icons: BTreeMap<String, Option<(TextureId, Rect)>>,
    /// console logos of the card theme (masks and colored images), per system id, under the
    /// fixed ceiling [`ICON_CACHE_BYTES`] (least recently used freed first)
    logos: Lru<String, Logo>,
    /// logos decoded before the first frame, by system id (`preload_logos`): each is taken by
    /// the first draw that shows it
    ready_logos: BTreeMap<String, LogoPixels>,
    /// systems whose logo is missing or unreadable in the current theme (not looked up again)
    no_logo: BTreeSet<String>,
    /// the picture of the save state slot on screen: its file and texture (one at a time)
    slot_pic: Option<(PathBuf, Option<(TextureId, Rect)>)>,
    /// the small pictures of the slot rows on screen, by file and date (freed when they leave
    /// the screen or the list closes)
    slot_thumbs: Vec<SlotThumb>,
    pub jump: Jump,
    pub exit: Option<Exit>,
    /// suspended (D11): no frame until `resume`
    pub sleeping: bool,
    /// the `suspend <seq>` still to answer with `suspend_ok <seq>` (the main loop takes it)
    pub suspend_reply: Option<u32>,
    pub updating: Option<(usize, usize)>,
    /// asks the main loop to start `lume-index --progress`
    pub start_update: bool,
    /// asks the main loop to let the games that live by the clock catch up (`live.rs`): after a
    /// suspension and once the time was set (the main loop itself asks at the first frame)
    pub start_live: bool,
    /// a long task running (its progress file, launcher-adjustments 5.3): its screen covers
    /// the launcher until it ends; and since when (the indeterminate bar's phase)
    pub long_task: Option<(String, lume_core::progress::Progress)>,
    task_since: Instant,
    /// the indeterminate bar's phase (0..1) fixed instead of taken from the clock: the tests
    /// draw the same frame however long a draw takes (launcher-adjustments 16.1); None on
    /// the device
    pub indet_phase: Option<f32>,
    /// the uptime (centiseconds) of the smooth bar by steps fixed instead of taken from the
    /// clock (task 16.7; the tests); None on the device
    pub clock_cs: Option<u64>,
    /// when the current folder of the game lists started (uptime, centiseconds): its step's
    /// time for the smooth bar
    index_since_cs: u64,
    /// the fill of the loading screen's bar last drawn, in thousandths (a smooth frame is drawn
    /// only when it moved)
    loading_drawn: std::cell::Cell<Option<i32>>,
    /// a long task or the game lists ended done: the last run of the bar to full (task 16.9,
    /// FINISH_MS from the fill drawn last, on the uptime clock in ms) and whether the full bar
    /// was drawn; the tick after FULL_SHOWN takes the screen away
    ending: Option<(lume_core::loading::Finish, bool)>,
    /// `/proc` (the tests use a fake one): a long task's publisher still alive
    pub proc_root: PathBuf,
    /// the screen of the last frame before the launcher leaves (a game opening, power off or
    /// restart), with the game whose cover it shows
    pub leaving: Option<(lume_core::loading::Screen, Option<GameRef>)>,
    anim: Option<(Instant, f32)>,
    pub cols: usize,
    pub rows: usize,
    /// seconds without a button before the idle state (None: switched off, `idle after=0`)
    pub idle_after: Option<Duration>,
    /// the last button (or level key), the idle timer's start
    last_input: Instant,
    /// the screen is dimmed (idle state): the next button wakes it and does nothing else
    pub idle: bool,
    /// the user's brightness (percent) while dimmed, put back on waking; never saved
    idle_user: Option<u8>,
    /// when the idle launcher asks for the suspension (launcher-adjustments 18.2); None: awake,
    /// "Suspend when idle" off, or already asked in this idle state
    pub suspend_at: Option<Instant>,
    /// the request folder of lume-sleep (/run/lume/sleep)
    pub sleep_dir: PathBuf,
    /// the low-battery level (percent), the service's `battery warn=`
    pub warn_level: u8,
    /// the warning already shown in this discharge
    warned: bool,
    /// the power service's FIFO (`menu` and `idle` are written here)
    pub power_fifo: PathBuf,
    /// the power service's published state (`/run/lume/power/state`)
    pub power_state: PathBuf,
    /// the power profiles of the image (`<console>.conf`): its overclock by console
    pub power_image: PathBuf,
    /// the Energy panel, read when its item gets the focus (6.5)
    pub energy: Energy,
    /// Bluetooth (launcher-adjustments 7.3): the helper's client, its threads, the panel
    bt: bt::Bt,
    /// the Wi-Fi panel (6.3): its backend, the calls in flight, the lists, sheets and keyboard
    wifi: wifi_panel::WifiUi,
    /// the state of `lume-link` as last read (lume-link 5.2; None: no cable, nothing runs)
    pub link: Option<lume_core::link::LinkState>,
    /// its FIFO of requests (`/run/lume/link/cmd`)
    pub link_cmd: PathBuf,
    /// the state of usb-gadget, with the console's address on the USB cable
    /// (`/run/lume/usb/state`, lume-link 4.2, lume-integration 3.1)
    pub usb_state_file: PathBuf,
    /// the cores' .info files (the core's version in an offer)
    pub info_dir: PathBuf,
    /// the sheet of an invitation, over every screen but the system menu
    link_sheet: Option<link_panel::LinkSheet>,
    /// the invitation this console follows until its game opens
    link_flow: Option<link_panel::LinkFlow>,
    /// the last invitation received that was shown (never shown twice)
    link_answered: Option<u32>,
    /// the guidance of a cable that cannot link (another version, a host port without power,
    /// lume-link 3.3) already shown for this lume-link (its pid) and phase: once per cable
    link_guided: Option<(u32, lume_core::link::Phase)>,
    /// the invitation accepted over the game that just closed (lume-run's word, the user's rule
    /// of 2026-12-24), answered with no more questions when lume-link shows it; until when it is
    /// waited for
    link_accepted: Option<(u32, Instant)>,
    /// lume-run holds the cable's probe flag for that invitation: cleared here when it ends
    link_held: bool,
    /// the search on the cable from the game menu: the game it invites with, and its end
    link_search: Option<(crate::library::GameKey, Instant)>,
    /// how long that search lasts (the tests shorten it)
    pub link_search_for: Duration,
    /// the USB role switches: a console with one powers the cable
    pub usb_role_class: PathBuf,
    /// the Photos (21.2): the pictures as last read, the focus, the full view, the textures
    pub shots: ShotsUi,
    storage: StorageUi,
    /// the Dock item the saved state was on, still to come (the Photos item appears only once
    /// the folder was read, after the first frame)
    pending_dock: Option<String>,
    /// the saved state is on a list or a game of card 2, whose lists come after card 1's
    pending_state: Option<State>,
}

/// The idle timeout (seconds; 0 switches it off) and the low-battery level (percent):
/// from the service's published state when it exists (already merged and validated), else
/// from `power.conf`, else the defaults (120 s, 10%: the `lume-power` default and the image
/// profiles' `battery warn=10`, game-experience-tuning 14.2).
pub fn idle_config(state: &std::path::Path, conf: &std::path::Path) -> (u32, u8) {
    const DEFAULT: (u32, u8) = (120, 10);
    if let Some(st) = lume_core::powerstate::PowerState::read(state) {
        return (st.idle_after, st.battery.map_or(DEFAULT.1, |(w, _)| w.min(100) as u8));
    }
    match lume_core::powerconf::PowerConf::load(conf) {
        Ok(c) => (c.idle_after().unwrap_or(DEFAULT.0), c.battery_warn().map_or(DEFAULT.1, |w| w.min(100) as u8)),
        Err(_) => DEFAULT,
    }
}

/// The idle state's backlight: 10% of the panel, or the user's level when it is lower.
const IDLE_BRIGHTNESS: u8 = 10;
/// How long the idle launcher waits to look again when something held the suspension (18.2).
pub const SUSPEND_RETRY: Duration = Duration::from_secs(60);
/// the low-battery warning stays this long
const WARN_TOAST: Duration = Duration::from_secs(4);

pub struct Paths {
    pub storage: PathBuf,
    pub storage2: PathBuf,
    pub share: PathBuf,
    pub cores: PathBuf,
    pub runtime: PathBuf,
    pub ra_cfg: PathBuf,
}

const TOAST: Duration = Duration::from_millis(1800);
/// how long the opening of a game waits for its cover on card 2, when it is not there yet
const COVER_WAIT: Duration = Duration::from_millis(200);
/// the volume bar stays this long after the last volume key
pub const VOLUME_BAR: Duration = Duration::from_millis(1500);
/// Frame interval while an animation runs: 60 fps, the screen's rate (30 fps made the Dock
/// look jerky; the animation is still 0.2 s, only drawn with more steps)
const FRAME: Duration = Duration::from_millis(16);

impl<S: SystemAdapter> App<S> {
    pub fn new(p: Paths, catalog: Catalog, runners: BTreeMap<String, Runner>, arch: &str, sys: S) -> App<S> {
        let card = p.storage.join("system/lume");
        let settings_path = card.join("settings.toml");
        let settings = Settings::load(&settings_path);
        let themes = Themes::new(&card, &p.share).with_catalog(catalog.systems.iter().map(|s| s.id.clone()).chain(catalog.not_offered.iter().cloned()));
        let theme = themes.load_or_default(&settings.theme);
        let cache = theme.num("cache_bytes") as usize;
        let lib = Library::load(&card, &catalog);
        let shots = ShotsUi::new(p.storage.join(lume_core::shots::DIR), card.join("cache/shots"));
        let mut app = App {
            texts: Texts::load(&p.share.join("i18n"), &settings.language),
            theme,
            themes,
            settings,
            settings_path,
            share: p.share.clone(),
            options: Options::new(&card),
            card,
            runtime: p.runtime.clone(),
            ra_cfg: p.ra_cfg,
            catalog,
            romsets: Default::default(),
            boards: Default::default(),
            runners,
            lib,
            dirs: Dirs { storage: p.storage, storage2: p.storage2, cores: p.cores },
            arch: arch.into(),
            sys,
            screen: Screen::Dock,
            overlay: None,
            control_requests: 0,
            control_last: String::new(),
            system: None,
            hold_hint: None,
            settings_from: None,
            toast: None,
            card2_memory: slot2::Memory::default(),
            card2_notice: None,
            card2_scan_wait: slot2::SCAN_WAIT,
            arrival: None,
            card2_asked: None,
            card2_closed_game: false,
            card2_after_game: None,
            card2_checked: None,
            clear_for: None,
            format_question: String::new(),
            volume_bar: None,
            brightness_bar: None,
            battery: None,
            network: (false, false),
            dock: Vec::new(),
            dock_focus: 0,
            grid: None,
            settings_focus: 0,
            settings_row: None,
            settings_seen: Vec::new(),
            panel_focus: None,
            ssh_code_drawn: None,
            info: None,
            about: None,
            packages: None,
            colors: None,
            colors_pic: None,
            card_info: None,
            card_run: lume_core::cardreq::request_dir(),
            card2_own: BTreeMap::new(),
            card2_power: Default::default(),
            covers: None,
            covers_until: Instant::now(),
            clock_mark: false,
            clock_fixed: None,
            clock_drawn: std::cell::RefCell::new(None),
            time_edit: None,
            clock_run: lume_core::clock::request_dir(),
            time_asked: None,
            plan_asked: None,
            level: BTreeMap::new(),
            thumbs: Lru::new(cache),
            free_list: Vec::new(),
            icons: BTreeMap::new(),
            logos: Lru::new(ICON_CACHE_BYTES),
            ready_logos: BTreeMap::new(),
            no_logo: BTreeSet::new(),
            slot_pic: None,
            slot_thumbs: Vec::new(),
            jump: Jump { last: None, speed: 1 },
            exit: None,
            sleeping: false,
            suspend_reply: None,
            updating: None,
            start_update: false,
            start_live: false,
            long_task: None,
            task_since: Instant::now(),
            indet_phase: None,
            clock_cs: None,
            index_since_cs: 0,
            loading_drawn: std::cell::Cell::new(None),
            ending: None,
            proc_root: PathBuf::from("/proc"),
            leaving: None,
            anim: None,
            cols: 4,
            rows: 2,
            idle_after: None,
            last_input: Instant::now(),
            idle: false,
            idle_user: None,
            suspend_at: None,
            sleep_dir: lume_core::sleep::dir(),
            warn_level: 10,
            warned: false,
            power_fifo: lume_core::power::fifo_path(),
            power_state: lume_core::powerstate::state_path(),
            power_image: PathBuf::from("/usr/share/lume/power"),
            energy: Energy::default(),
            // only a path: nothing is asked until the item is focused
            bt: bt::Bt::new(std::sync::Arc::new(lume_core::bluetooth::Client::default())),
            wifi: wifi_panel::WifiUi::new(std::sync::Arc::new(lume_core::wifi::Client::default())),
            link: None,
            link_cmd: lume_core::link::cmd_path(),
            usb_state_file: lume_core::usb::state_path(),
            info_dir: lume_core::paths::info_dir(),
            link_sheet: None,
            link_flow: None,
            link_answered: None,
            link_guided: None,
            link_accepted: None,
            link_held: false,
            link_search: None,
            link_search_for: link_panel::SEARCH_FOR,
            usb_role_class: lume_core::usb::role_class(),
            shots,
            storage: StorageUi::default(),
            pending_dock: None,
            pending_state: None,
        };
        let (idle, warn) = idle_config(&lume_core::powerstate::state_path(), &app.card.join("power.conf"));
        app.idle_after = (idle > 0).then(|| Duration::from_secs(idle as u64));
        app.warn_level = warn;
        app.battery = app.sys.battery();
        app.check_low_battery();
        app.network = app.sys.network();
        app.clock_mark = app.clock_was_set();
        app.write_level_colors();
        app.build_dock();
        if let Some(st) = State::load(&app.runtime) {
            app.restore(&st);
            app.pending_state = Some(st).filter(|st| app.needs_card2(st));
        }
        app.card2_memory = slot2::Memory::load(&app.runtime);
        // a start lume-run refused (P-150, second-card), or a game it closed with card 2: why
        app.link_notice();
        app
    }

    pub fn tr(&self, key: &'static str) -> String {
        self.texts.get(key).to_string()
    }

    /// "1 game" / "N games" in the launcher's language (the three languages share the rule:
    /// singular only for exactly one).
    pub fn games_count(&self, n: usize) -> String {
        format!("{n} {}", self.tr(if n == 1 { "game" } else { "games" }))
    }

    /// The Dock: Favorites, the systems with games, Recent, the Photos (only with a picture,
    /// 21.2), Storage and Settings. The focus stays on its item when the list changes under it.
    fn build_dock(&mut self) {
        let was = self.dock.get(self.dock_focus).copied();
        self.dock = std::iter::once(DockItem::Favorites)
            .chain((0..self.lib.systems.len()).map(DockItem::System))
            .chain([DockItem::Recent])
            .chain((!self.shots.list.is_empty()).then_some(DockItem::Shots))
            .chain([DockItem::Storage, DockItem::Settings])
            .collect();
        match was.and_then(|w| self.dock.iter().position(|d| *d == w)) {
            // (a system index may name another system after a reload: restore() puts it right)
            Some(i) => self.dock_focus = i,
            // the Photos item went away: the focus on the item that took its place (Storage)
            None if was == Some(DockItem::Shots) => self.dock_focus = self.dock.len() - 2,
            None => self.dock_focus = self.dock_focus.min(self.dock.len() - 1),
        }
    }

    fn dock_id(&self, item: DockItem) -> String {
        match item {
            DockItem::Favorites => "favorites".into(),
            DockItem::Recent => "recent".into(),
            DockItem::Shots => "shots".into(),
            DockItem::Storage => "storage".into(),
            DockItem::Settings => "settings".into(),
            DockItem::System(s) => format!("sys:{}", self.lib.systems[s].id),
        }
    }

    fn list_id(&self, k: ListKind) -> String {
        match k {
            ListKind::Favorites => "favorites".into(),
            ListKind::Recent => "recent".into(),
            ListKind::System(s) => format!("sys:{}", self.lib.systems[s].id),
        }
    }

    fn kind_from_id(&self, id: &str) -> Option<ListKind> {
        match id {
            "favorites" => Some(ListKind::Favorites),
            "recent" => Some(ListKind::Recent),
            s => s.strip_prefix("sys:").and_then(|i| self.lib.system_index(i)).map(ListKind::System),
        }
    }

    pub fn current_state(&self) -> State {
        let mut st = State {
            screen: match self.screen {
                // the Photos and Storage open no game: the next start comes back to their Dock item
                Screen::Dock | Screen::Shots | Screen::Storage => "dock",
                Screen::Grid => "grid",
                Screen::Settings => "settings",
            }
            .into(),
            dock: self.dock_id(self.dock[self.dock_focus]),
            settings: self.settings_focus,
            ..Default::default()
        };
        if let Some(g) = &self.grid {
            st.list = self.list_id(g.kind);
            st.filter = g.filter.clone();
            if let Some(r) = g.items.get(g.focus) {
                st.game_system = self.lib.systems[r.sys].id.clone();
                st.game_path = self.lib.path(*r).into();
                st.game_card = self.lib.card(*r);
                if st.game_card == Card::Two {
                    st.near = self.nearest_on_card_1(&g.items, g.focus).map(|n| {
                        let (_, system, path) = self.lib.key(n);
                        (system, path)
                    });
                }
            }
        }
        st
    }

    /// Back to where the user was (after a game, or a reload of the index).
    pub fn restore(&mut self, st: &State) {
        match self.dock.iter().position(|d| self.dock_id(*d) == st.dock) {
            Some(i) => self.dock_focus = i,
            // the Photos item comes with the first read of its folder, after the first frame
            None if st.dock == "shots" => self.pending_dock = Some(st.dock.clone()),
            // the console was only on card 2: the one after it in the Dock's order
            None if st.game_card == Card::Two => self.dock_focus = self.dock_after(&st.dock),
            None => {}
        }
        self.settings_focus = st.settings;
        self.settings_row = None;
        match st.screen.as_str() {
            "grid" => {
                if let Some(k) = self.kind_from_id(&st.list) {
                    self.open_grid(k);
                    let g = self.grid.as_mut().unwrap();
                    g.filter = st.filter.clone();
                    self.apply_filter();
                    // the game of that card, never the one of the same name on the other (D4)
                    // while card 2 is not there, its neighbour of card 1
                    let near = || st.near.as_ref().and_then(|(s, p)| self.lib.find(Card::One, s, p));
                    if let Some(r) = self.lib.find(st.game_card, &st.game_system, &st.game_path).or_else(near) {
                        let g = self.grid.as_mut().unwrap();
                        if let Some(i) = g.items.iter().position(|x| *x == r) {
                            g.focus = i;
                        }
                    }
                    self.screen = Screen::Grid;
                    self.scroll_to_focus();
                }
            }
            "settings" => {
                // back from RetroArch opened by the Settings: the levels are read again, as
                // when the screen is opened from the Dock
                self.screen = Screen::Settings;
                self.read_levels();
                if self.on_wifi_row() {
                    self.wifi_preview();
                }
            }
            // (the lists changing under the Storage app do not close it)
            _ if self.screen == Screen::Storage => {}
            _ => self.screen = Screen::Dock,
        }
    }

    fn reload_library(&mut self) {
        let card = self.card.clone();
        self.change_library(|lib, catalog| {
            // card 1's lists read again, card 2's as they are in memory
            let two = lib.card2().cloned();
            *lib = Library::load(&card, catalog);
            if two.is_some() {
                lib.set_card2(two, catalog);
            }
        });
    }

    // ---- lists ----

    fn open_grid(&mut self, kind: ListKind) {
        let all = match kind {
            ListKind::System(s) => self.lib.games_of(s),
            ListKind::Favorites => self.lib.favorites(),
            ListKind::Recent => self.lib.recents(RECENT_MAX),
        };
        self.grid = Some(Grid { kind, items: all.clone(), all, focus: 0, top: 0, filter: String::new() });
    }

    /// Sets the search filter of the grid (what the on-screen keyboard types).
    pub fn search(&mut self, text: &str) {
        if let Some(g) = self.grid.as_mut() {
            g.filter = text.to_string();
        }
        self.apply_filter();
    }

    pub fn focused_name(&self) -> Option<String> {
        let g = self.grid.as_ref()?;
        g.items.get(g.focus).map(|r| self.lib.name(*r).to_string())
    }

    pub fn overlay_open(&self) -> bool {
        self.overlay.is_some()
    }

    /// Leaves the search: the text without edge spaces filters the list, from its first game.
    fn close_search(&mut self) {
        let Some(g) = self.grid.as_mut() else { return };
        g.filter = g.filter.trim().to_string();
        self.apply_filter();
        if let Some(g) = self.grid.as_mut() {
            g.focus = 0;
            g.top = 0;
        }
    }

    fn apply_filter(&mut self) {
        let Some(g) = self.grid.as_mut() else { return };
        let keep = g.items.get(g.focus).copied();
        g.items = g.all.iter().copied().filter(|r| lume_core::text::matches(self.lib.name(*r), &g.filter)).collect();
        g.focus = keep.and_then(|k| g.items.iter().position(|x| *x == k)).unwrap_or(0);
    }

    fn scroll_to_focus(&mut self) {
        let (cols, rows) = (self.cols, self.rows);
        if let Some(g) = self.grid.as_mut() {
            let row = g.focus / cols;
            if row < g.top {
                g.top = row;
            } else if row >= g.top + rows {
                g.top = row + 1 - rows;
            }
        }
    }

    /// The sleep notices (D11, task 8.5). `suspend <seq>`: nothing is drawn from now on and the
    /// answer `suspend_ok <seq>` is queued in `suspend_reply` (the main loop writes it to the
    /// input socket once this returns). `resume <seq>`: one redraw of the current screen.
    fn on_sleep_notice(&mut self, n: lume_core::sleep::Notice, now: Instant) -> bool {
        use lume_core::sleep::Notice;
        match n {
            Notice::Suspend(seq) => {
                self.sleeping = true;
                self.suspend_reply = Some(seq);
                false
            }
            Notice::Resume(_) => {
                let was = std::mem::replace(&mut self.sleeping, false);
                if was {
                    self.start_live = true;
                    self.last_input = now; // the idle timer starts from the wake
                    // asleep from the idle state (18.2, or the power button on a dimmed screen):
                    // the waking press brings the light back too
                    self.wake();
                }
                was
            }
            // the button did work: the sleep comes when the job on card 2 ends (second-card D12)
            Notice::Wait(_) => {
                self.notice(self.tr("s2_sleepWait"), WARN_TOAST);
                true
            }
            Notice::Stay(_) => {
                self.notice(self.tr("s2_sleepStay"), WARN_TOAST);
                true
            }
            Notice::PowerTap | Notice::PowerHold => false,
        }
    }

    /// An event while suspended: never a frame. Input and the timers are dropped (lume-input
    /// already drops the input; this is defence in depth), the data events still update the state.
    fn handle_asleep(&mut self, ev: Ev) -> bool {
        if matches!(ev, Ev::Battery(..) | Ev::Network(..) | Ev::Reload | Ev::Card2(_) | Ev::Slot2(_) | Ev::Progress(..) | Ev::UpdateDone(_) | Ev::LongTask(_) | Ev::Link(_) | Ev::Shots(_) | Ev::Storage(_)) {
            self.sleeping = false;
            self.handle(ev);
            self.sleeping = true;
        }
        false
    }

    fn page(&self) -> usize {
        self.cols * self.rows
    }

    // ---- events ----

    /// Handles one event; true when the screen must be drawn again.
    pub fn handle(&mut self, ev: Ev) -> bool {
        let now = Instant::now();
        if let Ev::Sleep(n) = ev {
            return self.on_sleep_notice(n, now);
        }
        if let Ev::Control(line) = ev {
            if self.sleeping {
                self.control_requests += 1;
                self.control_last = "fail the console is asleep".into();
                return false;
            }
            return self.control(&line);
        }
        if self.sleeping {
            return self.handle_asleep(ev);
        }
        if matches!(ev, Ev::Input(..) | Ev::Key(_)) {
            // the user moved: the saved place on card 2 no longer matters
            self.pending_state = None;
        }
        match ev {
            Ev::Tick => {
                let mut redraw = self.plan_poll(now);
                if self.link_expire(now) {
                    redraw = true;
                }
                // "Reading…" of the Storage app
                if self.screen == Screen::Storage && self.storage_wait(now).is_none() {
                    redraw = true;
                }
                if !self.idle && self.idle_wait().is_some_and(|d| d.is_zero()) {
                    self.enter_idle();
                }
                if self.suspend_wait().is_some_and(|d| d.is_zero()) {
                    self.idle_suspend(now);
                }
                if self.toast.as_ref().is_some_and(|(_, t)| now >= *t) {
                    self.toast = None;
                    redraw = true;
                }
                if self.arrival_tick(now) {
                    redraw = true;
                }
                if self.volume_bar.is_some_and(|(_, t)| now >= t) {
                    self.volume_bar = None;
                    redraw = true;
                }
                if self.brightness_bar.is_some_and(|(_, t)| now >= t) {
                    self.brightness_bar = None;
                    redraw = true;
                }
                if self.on_system_row() && self.info.as_ref().is_none_or(|(t, _)| now.duration_since(*t) >= Duration::from_millis(950)) {
                    self.info = Some((now, self.sys.info()));
                    redraw = true;
                }
                if self.waiting_for_ssh_code() && self.ssh_code().is_some() {
                    redraw = true;
                }
                if self.poll_time(now) {
                    redraw = true;
                }
                if self.bt_tick(now) {
                    redraw = true;
                }
                // the Wi-Fi calls' answers (and the WPS countdown)
                if self.wifi_poll(now) {
                    redraw = true;
                }
                // the clock: a new minute (or the mark come or gone) is a new frame
                if self.settings.show_clock {
                    // (not re-read at the 60 fps of an animation)
                    if self.anim.is_none() {
                        self.clock_mark = self.clock_was_set();
                    }
                    if self.clock_text() != *self.clock_drawn.borrow() {
                        redraw = true;
                    }
                }
                if let Some((t, _)) = self.anim {
                    if now.duration_since(t).as_millis() as f64 >= self.theme.num("anim_ms") {
                        self.anim = None;
                    }
                    redraw = true;
                }
                // the indeterminate bar of a long task moves while it shows; the smooth bar by
                // steps (task 16.7) while a step runs, when its fill moved a thousandth
                match self.loading_screen() {
                    Some((_, l, _)) if l.fill.is_none() => redraw = true,
                    Some((_, l, _)) if l.moving && self.loading_drawn.get() != Some(self.fill_mille(&l)) => redraw = true,
                    _ => {}
                }
                // a long task or the lists ended done (task 16.9): a frame each tick while the
                // bar runs to full; once the full bar was drawn (and shown), the screen goes
                match self.ending {
                    Some((_, true)) => {
                        self.ending = None;
                        self.long_task = None;
                        self.updating = None;
                        self.card_after_task();
                        redraw = true;
                    }
                    Some((_, false)) => redraw = true,
                    None => {}
                }
                // a long task whose process died without its end (killed): its screen goes
                if self.long_task.as_ref().is_some_and(|(_, p)| p.state == lume_core::progress::State::Run && p.pid != 0 && !self.proc_root.join(p.pid.to_string()).exists()) {
                    lume_core::log::line("lume-ui", "long task ended without its end: screen taken away");
                    self.long_task = None;
                    self.card_after_task();
                    redraw = true;
                }
                redraw
            }
            Ev::LongTask(t) => {
                if self.long_task.is_none() && t.is_some() {
                    self.task_since = now;
                }
                // ended done (task 16.9): its screen stays while the bar runs to full
                let done = t.as_ref().is_some_and(|(_, p)| p.state == lume_core::progress::State::Done);
                if done && self.long_task.is_none() {
                    // nothing was on the screen: nothing to finish
                    return false;
                }
                self.ending = if done { self.ending.or_else(|| Some(self.start_ending())) } else { None };
                let changed = self.long_task != t;
                self.long_task = t;
                // a task that ended without done (failed) leaves at once
                if changed && self.long_task.is_none() {
                    self.card_after_task();
                }
                changed
            }
            Ev::Reload => {
                if self.lib.changed() {
                    self.reload_library();
                    // (its own job reads the list again when it ends)
                    if !self.storage_working() {
                        self.storage_refresh();
                    }
                    return true;
                }
                false
            }
            Ev::Card2(lists) => self.set_card2(lists),
            Ev::Cover => true,
            Ev::Slot2(seen) => self.on_slot2(seen),
            Ev::Progress(i, n) => {
                // a new folder is a new step: its time runs from now
                if self.updating.map(|(j, _)| j) != Some(i) {
                    self.index_since_cs = self.now_cs();
                }
                self.updating = Some((i, n));
                self.ending = None;
                true
            }
            Ev::UpdateDone(ok) => {
                // the lists counted by folders: their screen stays while the bar runs to full
                // (task 16.9), then goes
                self.updating = match self.updating {
                    Some((_, n)) if ok && n > 0 => {
                        self.ending = Some(self.start_ending());
                        Some((n, n))
                    }
                    _ => None,
                };
                self.reload_library();
                if ok {
                    self.toast_key("updated");
                }
                true
            }
            Ev::Volume(v) => {
                // a volume key is a button: it wakes a dimmed screen and does nothing else
                if self.wake() {
                    return false;
                }
                // the Settings show it in the Volume row; elsewhere, the bar
                self.level.insert("volume", v);
                self.volume_bar = (self.screen != Screen::Settings).then_some((v, now + VOLUME_BAR));
                true
            }
            Ev::Brightness(v) => {
                // a brightness event hides the Fn hold hint
                let hid = self.hold_hint.take().is_some();
                // the first button too: the daemon already moved the backlight, wake puts the
                // user's level back and the key does nothing else
                if self.wake() {
                    return hid;
                }
                // the same: the Brightness row in the Settings, the left line elsewhere
                self.level.insert("brightness", v);
                self.brightness_bar = (self.screen != Screen::Settings).then_some((v, now + VOLUME_BAR));
                true
            }
            Ev::Battery(level, charging) => {
                let new = Some((level.min(100), charging));
                let changed = self.battery != new;
                self.battery = new;
                // the toast needs a frame too
                self.check_low_battery() || changed
            }
            // the Fn tap opens and closes the system menu (D19); a button like the others for
            // the idle state and the update
            Ev::FnTap => {
                if self.wake() || self.busy() {
                    return false;
                }
                self.hold_hint = None;
                self.system = match self.system {
                    Some(_) => None,
                    None => Some(SystemMenu { focus: 0, confirm: None }),
                };
                true
            }
            // Fn held: the hint of the chords the launcher handles (D19); with the system menu
            // open the table is ignored
            Ev::FnHold(table) => {
                if self.wake() || self.busy() || self.system.is_some() {
                    return false;
                }
                let mut rows = vec![("Fn", "hint_tap")];
                if table.iter().any(|e| e.button == "Vol" && e.action == "brightness") {
                    rows.push(("Fn+Vol", "hint_brightness"));
                }
                self.hold_hint = Some(rows);
                true
            }
            Ev::FnRelease => self.hold_hint.take().is_some(),
            // no behaviour yet: task 8.5 uses this
            Ev::Sleep(_) => false,
            Ev::Network(wifi, bt) => {
                let changed = self.network != (wifi, bt);
                self.network = (wifi, bt);
                changed
            }
            // the other console: the game menu's line, an invitation, the start of a match
            // while files are copied between the cards nothing opens: looked at when that ends
            Ev::Link(st) if self.storage_working() => {
                self.link = st.map(|s| *s);
                false
            }
            Ev::Link(st) => self.link_update(st.map(|s| *s)),
            Ev::Storage(a) => self.storage_answer(a),
            // the pictures folder read again (21.2): the Dock item, the grid, the full view
            Ev::Shots(list) => self.shots_update(list),
            // a keyboard's key: typed into the open password keyboard, else its action
            Ev::Key(k) => {
                if self.wifi_typing() {
                    if self.wake() || self.busy() {
                        return false;
                    }
                    self.wifi_key(k);
                    return true;
                }
                match k.action {
                    Some(a) => self.handle(Ev::Input(a, false)),
                    None => false,
                }
            }
            Ev::Input(a, repeat) => {
                // the first button after the idle state only brings the light back
                if self.wake() {
                    return false;
                }
                if self.storage_working() && self.long_task.is_none() && self.updating.is_none() {
                    self.storage_work_key(a);
                    return true;
                }
                if self.busy() {
                    return false; // the lists are being rebuilt, or a long task runs
                }
                let before = self.on_system_row();
                let before_card = self.on_card_row();
                let before_energy = self.on_energy_row();
                let before_bt = self.bt_on_row();
                let before_wifi = self.on_wifi_row();
                self.input(a, repeat, now);
                // the Bluetooth item: its preview is read when it gets the focus; leaving it
                // closes the panel (the search stops)
                if !self.bt_on_row() {
                    self.bt_close();
                } else if !before_bt {
                    self.bt_preview_load();
                }
                // the Wi-Fi item got the focus: its status for the preview (in a thread)
                if self.on_wifi_row() && !before_wifi {
                    self.wifi_preview();
                }
                // answers that came meanwhile (the ticks take them too)
                self.wifi_poll(now);
                if self.on_card_row() {
                    if !before_card {
                        self.read_card();
                    }
                } else {
                    self.card_info = None; // leaving the item stops the polling
                    self.plan_asked = None;
                }
                self.about_follow();
                // the Energy item got the focus: what the service has in force now
                if self.on_energy_row() && !before_energy {
                    self.read_energy();
                }
                if !self.on_system_row() {
                    self.info = None; // leaving the item stops the reading
                } else if !before {
                    self.info = Some((now, self.sys.info()));
                }
                true
            }
            // taken before the match (a request while asleep is refused there)
            Ev::Control(line) => self.control(&line),
        }
    }

    /// The Wi-Fi panel with SSH on (its lines show with an adapter).
    fn on_ssh_panel(&self) -> bool {
        self.on_wifi_row() && self.overlay.is_none() && self.settings.ssh_wifi && self.sys.wifi_present()
    }

    /// The Settings with the Wi-Fi item focused (its panel or its preview).
    fn on_wifi_row(&self) -> bool {
        self.screen == Screen::Settings && self.set_rows().get(self.settings_focus) == Some(&SetRow::Wifi)
    }

    /// SSH just turned on, before the service made the code: the panel wakes every second
    /// until a code is drawn (then nothing wakes the loop).
    fn waiting_for_ssh_code(&self) -> bool {
        self.on_ssh_panel() && self.ssh_code_drawn.is_none()
    }

    fn on_energy_row(&self) -> bool {
        self.screen == Screen::Settings && self.overlay.is_none() && self.set_rows().get(self.settings_focus) == Some(&SetRow::Energy)
    }

    /// The Energy panel's values from the service (or the card's file).
    pub fn read_energy(&mut self) {
        self.energy = Energy::read(&self.power_state, &self.card.join("power.conf"));
    }

    /// One change of the Energy panel: validated against the service's state, written to the
    /// card's `power.conf` (atomic, the rest of the file kept) and `reload` to lume-power,
    /// which applies it at once. False (a log line and a toast) when it was not written.
    fn energy_set(&mut self, setting: &lume_core::powerconf::Setting) -> bool {
        self.power_set(None, setting)
    }

    /// [`Self::energy_set`] for a sheet: the lines of a game of card 2 go to that card, which
    /// lume-power never reads (lume-run tells it the choices when the game opens): no `reload`.
    fn power_set(&mut self, game: Option<GameRef>, setting: &lume_core::powerconf::Setting) -> bool {
        let path = self.power_conf_of(game);
        let two = game.is_some_and(|g| self.card_of(g) == Card::Two);
        let state = lume_core::powerstate::PowerState::read(&self.power_state);
        let res = (if self.card_there(game) { Ok(()) } else { Err("card 2 is not there".to_string()) })
            // a new card has no folder for it yet
            .and_then(|_| if two { path.parent().map_or(Ok(()), std::fs::create_dir_all).map_err(|e| e.to_string()) } else { Ok(()) })
            .and_then(|_| lume_core::powerconf::PowerConf::load(&path).map_err(|e| e.to_string()))
            .and_then(|mut c| c.set(setting, state.as_ref()).map_err(|e| format!("{e:?}")).map(|_| c))
            .and_then(|c| c.save(&path).map(|_| c).map_err(|e| e.to_string()));
        match res {
            Ok(c) if two => {
                self.card2_power = (c, Some(Instant::now()));
                lume_core::log::line("lume-ui", &format!("energy: {setting:?} saved on card 2"));
                true
            }
            Ok(_) => {
                lume_core::log::line("lume-ui", &format!("energy: {setting:?} saved"));
                let _ = lume_core::power::send_to(&self.power_fifo, &lume_core::power::Message::Reload);
                true
            }
            Err(e) => {
                lume_core::log::line("lume-ui", &format!("energy: {setting:?} not saved: {e}"));
                self.toast_key("energy_failed");
                false
            }
        }
    }

    /// ◀▶ or A on the Energy line `pf`: the protection on/off (on with the level shown, off
    /// charges to 100%), the next level, or the automatic power off on/off. No confirmation
    /// (the approved prototype: reversible, in force at once).
    fn energy_adjust(&mut self, pf: usize, dir: i32) {
        use lume_core::powerconf::Setting;
        let e = self.energy;
        match e.lines().get(pf).copied() {
            Some(EnergyLine::Protect) => {
                let on = !e.protect;
                if self.energy_set(&Setting::Charge { limit: Some(if on { e.limit } else { 100 }), cap: Some(on) }) {
                    self.energy.protect = on;
                }
            }
            Some(EnergyLine::Level) => {
                let l = e.next_level(dir);
                if self.energy_set(&Setting::Charge { limit: Some(l), cap: None }) {
                    self.energy.limit = l;
                }
            }
            Some(EnergyLine::Critical) => {
                let on = !e.shutdown;
                if self.energy_set(&Setting::Shutdown(on)) {
                    self.energy.shutdown = on;
                }
            }
            Some(EnergyLine::Overclock) => {
                let on = !e.overclock;
                if self.energy_set(&Setting::Overclock(on)) {
                    self.energy.overclock = on;
                }
            }
            Some(EnergyLine::Performance) => {
                let on = !e.performance;
                if self.energy_set(&Setting::Performance(on)) {
                    self.energy.performance = on;
                }
            }
            Some(EnergyLine::IdleSuspend) => {
                self.settings.idle_suspend = !self.settings.idle_suspend;
                self.save_settings();
            }
            Some(EnergyLine::SuspendAfter) if self.settings.idle_suspend => {
                self.settings.idle_suspend_min = self.settings.suspend_after_step(dir);
                self.save_settings();
            }
            Some(EnergyLine::SuspendAfter) | None => {}
        }
        // the focus stays on its line when "Stop charging at" comes or goes
        if let Some(line) = e.lines().get(pf) {
            self.panel_focus = self.energy.lines().iter().position(|l| l == line).or(self.panel_focus);
        }
    }

    fn on_system_row(&self) -> bool {
        self.screen == Screen::Settings && self.overlay.is_none() && self.set_rows().get(self.settings_focus) == Some(&SetRow::System)
    }

    /// How long the main loop may wait for an event (None: until one comes).
    pub fn wait(&self) -> Option<Duration> {
        if self.sleeping {
            return None;
        }
        let now = Instant::now();
        let mut w: Option<Duration> = None;
        let mut min = |d: Duration| w = Some(w.map_or(d, |x: Duration| x.min(d)));
        if self.anim.is_some() {
            min(FRAME);
        }
        if let Some((_, t)) = &self.toast {
            min(t.saturating_duration_since(now));
        }
        if let Some(d) = self.arrival_wait(now) {
            min(d);
        }
        if let Some(d) = self.storage_wait(now) {
            min(d);
        }
        if let Some((_, t)) = &self.volume_bar {
            min(t.saturating_duration_since(now));
        }
        if let Some((_, t)) = &self.brightness_bar {
            min(t.saturating_duration_since(now));
        }
        if self.on_system_row() || self.waiting_for_ssh_code() || self.time_asked.is_some() {
            min(Duration::from_millis(1000));
        }
        if self.plan_asked.is_some() {
            min(PLAN_TICK);
        }
        if let Some(t) = self.link_deadline() {
            min(t.saturating_duration_since(now));
        }
        // a loading screen: the indeterminate bar's next frame, the smooth bar's while a step
        // runs (task 16.7, 10 a second); a long task that does not move only looks every 2 s
        // whether its process still lives
        // a task that ended: the frames of the bar's last run (task 16.9), the last one right at
        // its end; the full bar stays FULL_SHOWN, then goes
        match self.ending {
            Some((_, true)) => min(lume_core::loading::FULL_SHOWN),
            Some((f, false)) => min(lume_core::loading::FINISH_FRAME.min(f.left(self.now_ms())).max(Duration::from_millis(1))),
            None => {}
        }
        match self.loading_screen() {
            Some((_, l, _)) if l.fill.is_none() => min(lume_core::loading::INDET_FRAME),
            Some((_, l, _)) if l.moving => min(lume_core::loading::SMOOTH_FRAME),
            Some(_) if self.long_task.is_some() => min(Duration::from_secs(2)),
            _ => {}
        }
        // a Bluetooth answer awaited (only while the item or its panel is used)
        if self.bt.busy() {
            min(bt::TICK);
        }
        // a Wi-Fi call out (its answer is polled), the WPS countdown
        if let Some(d) = self.wifi_wait() {
            min(d);
        }
        // the clock on screen: one wake-up at the next minute (only with the screen on: a
        // sleeping launcher returned above)
        if self.clock_text().is_some() && self.clock_fixed.is_none() {
            min(Duration::from_millis(60_000 - (now_epoch().rem_euclid(60) as u64) * 1000 + 50));
        }
        w
    }

    fn on_card_row(&self) -> bool {
        self.screen == Screen::Settings && self.overlay.is_none() && self.set_rows().get(self.settings_focus) == Some(&SetRow::Card)
    }

    /// The mark of a real time source (launcher-adjustments 3.2) on this card: the clock is
    /// shown only with it. Read when the Display panel is drawn (one small file).
    pub fn clock_was_set(&self) -> bool {
        std::fs::read_to_string(self.dirs.storage.join("system/clock-set")).ok().and_then(|t| lume_core::clock::Mark::parse(&t)).is_some()
    }

    fn card_markers(&self) -> PathBuf {
        self.dirs.storage.join("system/card")
    }

    fn read_marker(&self, name: &str) -> Option<u64> {
        std::fs::read_to_string(self.card_markers().join(name)).ok()?.trim().parse().ok()
    }

    /// Reads what the Card panel shows: free space, the last runs and their result, and the
    /// unused space after ROMS.
    fn read_card(&mut self) {
        let slot2 = lume_core::cardreq::read_card2_seen(&self.card_run);
        self.check_card2(slot2.as_ref());
        let c = CardPanel {
            free: self.sys.card_free(),
            last_trim: self.read_marker("last-trim"),
            last_check: self.read_marker("last-check"),
            result: lume_core::cardreq::read_trim_result(&self.card_markers()),
            boot_check: lume_core::cardreq::read_boot_check_result(&self.card_markers()),
            spare: self.sys.card_spare().filter(|b| *b >= SPARE_MIN),
            growth: None,
            last_expand: self.read_marker(lume_core::cardreq::LAST_EXPAND),
            expanded: lume_core::cardreq::read_expand_result(&self.card_markers()),
            card2: self.sys.card2(),
            card2_done: self.read_card2_done(),
            format_done: slot2::format_done(slot2.as_ref()),
            card2_free: slot2.as_ref().filter(|s| s.answers()).and_then(|_| self.sys.card2_free()),
            slot2,
            release_held: false,
        };
        // only root reads the raw partition: the service says how much it can grow
        self.plan_asked = None;
        if c.spare.is_some() && lume_core::cardreq::ask_plan(&self.card_run).is_ok() {
            self.plan_asked = Some(Instant::now());
        }
        self.card_info = Some(c);
    }

    /// "Format and install" (20.2) or "Format and erase everything" (second-card D16) confirmed: the
    /// request to lume-card. The result of an earlier
    /// run goes from the panel at once; the long-task screen (task `card2` or `format2`) covers the launcher
    /// while the service works, and the panel reads the new result when it ends.
    fn request_card2(&mut self, format: bool) {
        if let Some(ci) = &mut self.card_info {
            (ci.card2_done, ci.format_done) = (None, None);
        }
        let (verb, fail) = match format {
            true => (lume_core::cardreq::Verb::FormatCard2, "fmt2_f_other"),
            false => (lume_core::cardreq::Verb::BuildCard2, "card2_f_other"),
        };
        if let Err(e) = lume_core::cardreq::request_in(&self.card_run, verb) {
            lume_core::log::line("lume-ui", &format!("{} request not written: {e}", verb.name()));
            self.toast_key(fail);
        }
    }

    /// A long task left the screen: the Card panel on screen reads card 2 again (the result of
    /// the run that just ended, and the card itself).
    fn card_after_task(&mut self) {
        if !self.on_card_row() || self.card_info.is_none() {
            return;
        }
        let card2 = self.sys.card2();
        let done = self.read_card2_done();
        let format = slot2::format_done(lume_core::cardreq::read_card2_seen(&self.card_run).as_ref());
        if let Some(ci) = &mut self.card_info {
            ci.card2 = card2;
            (ci.card2_done, ci.format_done) = (done, format);
        }
    }

    /// The end of this boot's run on card 2 (`card2-status` of the service; `running` is none).
    fn read_card2_done(&self) -> Option<lume_core::cardreq::Status> {
        lume_core::cardreq::read_card2_status(&self.card_run).filter(|s| *s != lume_core::cardreq::Status::Running)
    }

    /// The service's answer to the question of `read_card`: true when the panel changes. Without
    /// one in `PLAN_WAIT` the panel only shows the way through the PC.
    fn plan_poll(&mut self, now: Instant) -> bool {
        let Some(asked) = self.plan_asked else { return false };
        let answer = lume_core::cardreq::read_plan(&self.card_run);
        if answer.is_none() && now.duration_since(asked) < PLAN_WAIT {
            return false;
        }
        self.plan_asked = None;
        if let Some(ci) = &mut self.card_info {
            ci.growth = Some(answer.unwrap_or(lume_core::cardreq::Growth::None));
        }
        true
    }

    /// A on "Optimize now" (launcher-adjustments 15.4, option c of the user), "Expand to the end
    /// of the card" (15.11) or "Install on card 2" (20.2): the confirmation of the system menu,
    /// the affirmative on top, Cancel below and focused.
    fn card_action(&mut self, line: usize) {
        let actions = self.card_info.as_ref().map(|c| c.actions()).unwrap_or_else(|| vec![CardAction::Optimize]);
        let kind = match actions.get(line) {
            // no question: nothing is lost by either
            Some(CardAction::Eject) => return self.ask_slot2(lume_core::cardreq::Verb::EjectCard2),
            Some(CardAction::UseAgain) => return self.ask_slot2(lume_core::cardreq::Verb::MountCard2),
            Some(CardAction::Expand) => ConfirmKind::Expand,
            Some(CardAction::Card2) => ConfirmKind::Card2,
            Some(CardAction::Format2) => {
                self.format_question = self.format_text();
                ConfirmKind::Format2
            }
            _ => ConfirmKind::Optimize,
        };
        self.system = Some(SystemMenu { focus: 0, confirm: Some(SysConfirm { kind, focus: 1 }) });
    }

    /// Leaves a request on the card for the initramfs of the next boot
    /// (`ROMS/system/card/<name>` with the number of this boot), written here and not by the
    /// service so it is on the card before the restart.
    fn request_at_boot(&self, name: &str) -> std::io::Result<()> {
        let boot: u64 = std::fs::read_to_string(self.dirs.storage.join("logs/.boot")).ok().and_then(|t| t.trim().parse().ok()).unwrap_or(0);
        let dir = self.card_markers();
        std::fs::create_dir_all(&dir)?;
        lume_core::atomic::write(&dir.join(name), format!("{boot}\n").as_bytes())
    }

    /// Takes the notice off the screen, as its time does.
    pub fn dismiss_notice(&mut self) {
        self.toast = None;
    }

    fn toast_key(&mut self, key: &'static str) {
        self.toast = Some((self.tr(key), Instant::now() + TOAST));
    }

    /// Tells the power service the scenario is the menu (the first screen, and the return
    /// from the idle state). Without the service the message is dropped.
    pub fn announce_menu(&self) {
        let _ = lume_core::power::send_to(&self.power_fifo, &lume_core::power::Message::Menu);
    }

    /// A game was chosen: the top clock already while the launcher leaves (fast-boot D12);
    /// lume-run ends it at the game's first frame.
    pub fn announce_loading(&self) {
        let _ = lume_core::power::send_to(&self.power_fifo, &lume_core::power::Message::Loading(true));
    }

    /// How long until the idle state starts: None when it is off or already on, zero when the
    /// time is up. The main loop uses it as the timeout of its event wait, so the timer costs
    /// one wake-up at its end, not one per frame (`wait` stays None on an idle screen).
    pub fn idle_wait(&self) -> Option<Duration> {
        let after = self.idle_after.filter(|_| !self.idle && !self.sleeping)?;
        Some((self.last_input + after).saturating_duration_since(Instant::now()))
    }

    /// The idle state: the backlight to min(10%, the user's level) without saving it, and the
    /// service told (`idle`).
    fn enter_idle(&mut self) {
        self.idle = true;
        self.idle_user = self.sys.brightness();
        if let Some(user) = self.idle_user {
            self.sys.set_brightness(user.min(IDLE_BRIGHTNESS));
        }
        let _ = lume_core::power::send_to(&self.power_fifo, &lume_core::power::Message::Idle);
        self.suspend_at = self.settings.idle_suspend.then(|| Instant::now() + Duration::from_secs(self.settings.suspend_after() as u64 * 60));
    }

    /// How long until the idle launcher asks for the suspension (18.2), None when it will not:
    /// one more timeout of the main loop's wait, as [`App::idle_wait`].
    pub fn suspend_wait(&self) -> Option<Duration> {
        let at = self.suspend_at.filter(|_| self.idle && !self.sleeping)?;
        Some(at.saturating_duration_since(Instant::now()))
    }

    /// "Suspend after" is over with no button: the same request as the power button's tap. Not
    /// with a PC on the cable (`lume push` and `lume dev` would lose the console) nor with a long
    /// task on the screen: it looks again a minute later. A game never gets here, the launcher is
    /// not running then.
    fn idle_suspend(&mut self, now: Instant) {
        // nor while an invitation waits or a match starts (lume-link D8)
        if self.busy() || self.leaving.is_some() || self.sys.pc_connected() || self.link_holds_sleep() {
            self.suspend_at = Some(now + SUSPEND_RETRY);
            return;
        }
        self.suspend_at = None;
        match lume_core::sleep::request_in(&self.sleep_dir, lume_core::sleep::Request::Suspend) {
            Ok(_) => {
                let e = lume_core::sleep::Event::IdleSuspend(now.duration_since(self.last_input).as_secs());
                lume_core::events::append("sleep", e.ok(), &e.detail());
            }
            Err(e) => lume_core::log::line("lume-ui", &format!("idle suspend not asked: {e}")),
        }
    }

    /// A button (or a volume or brightness key) pressed: restarts the idle timer. From the idle
    /// state it puts the user's brightness back, tells the service `menu` and returns true:
    /// the press is consumed.
    fn wake(&mut self) -> bool {
        self.last_input = Instant::now();
        self.suspend_at = None;
        if !self.idle {
            return false;
        }
        self.idle = false;
        if let Some(user) = self.idle_user.take() {
            self.sys.set_brightness(user);
        }
        self.brightness_bar = None;
        self.announce_menu();
        true
    }

    /// The low-battery warning: a toast once per discharge, at or below the service's level
    /// while discharging; charging, or a level above it, arms it again. True when it shows.
    fn check_low_battery(&mut self) -> bool {
        let Some((level, charging)) = self.battery else { return false };
        if charging || level > self.warn_level {
            self.warned = false;
            return false;
        }
        if self.warned {
            return false;
        }
        self.warned = true;
        let text = format!("{} {level}%", self.tr("low_battery"));
        self.toast = Some((text, Instant::now() + WARN_TOAST));
        true
    }

    fn animate(&mut self, from: f32) {
        if self.theme.num("anim_ms") > 0.0 {
            self.anim = Some((Instant::now(), from));
        }
    }

    fn input(&mut self, a: Action, repeat: bool, now: Instant) {
        // the system menu takes the input before everything else (D19)
        if let Some(m) = self.system.take() {
            self.system = self.system_input(m, a);
            return;
        }
        // an invitation's sheet, over any screen or sheet (lume-link 5.2)
        if self.link_sheet.is_some() {
            self.link_input(a, repeat);
            return;
        }
        if let Some(ov) = self.overlay.take() {
            self.overlay = self.overlay_input(ov, a, repeat);
            return;
        }
        match self.screen {
            Screen::Dock => self.dock_input(a),
            Screen::Grid => self.grid_input(a, repeat, now),
            Screen::Settings => self.settings_input(a, repeat),
            Screen::Shots => self.shots_input(a),
            Screen::Storage => self.storage_input(a),
        }
    }

    /// A button with the system menu open; returns the menu to keep (None: closed). Up and
    /// down move (wrapping); B closes; in a confirmation only up and down change the choice
    /// (left and right do nothing, D8) and B goes back to the menu.
    fn system_input(&mut self, mut m: SystemMenu, a: Action) -> Option<SystemMenu> {
        if let Some(mut c) = m.confirm {
            let alone = matches!(c.kind, ConfirmKind::Optimize | ConfirmKind::Expand | ConfirmKind::Card2 | ConfirmKind::Format2 | ConfirmKind::SetTime | ConfirmKind::Advanced | ConfirmKind::ClearGames);
            match a {
                Action::Up => c.focus = 0,
                Action::Down => c.focus = 1,
                Action::B => {
                    m.confirm = None;
                    return (!alone).then_some(m);
                }
                Action::A => {
                    if c.focus == 0 {
                        // the last frame is the power screen (launcher-adjustments 5.3)
                        let power = |reboot| Some((lume_core::loading::Screen::Power { reboot }, None));
                        match c.kind {
                            ConfirmKind::Restart => {
                                self.exit = Some(Exit::Restart);
                                self.leaving = power(true);
                            }
                            ConfirmKind::PowerOff => {
                                self.exit = Some(Exit::Shutdown);
                                self.leaving = power(false);
                            }
                            ConfirmKind::Optimize | ConfirmKind::Expand => {
                                let name = if c.kind == ConfirmKind::Expand { lume_core::cardreq::EXPAND_REQUEST } else { lume_core::cardreq::CHECK_REQUEST };
                                match self.request_at_boot(name) {
                                    Ok(()) => {
                                        self.exit = Some(Exit::Restart);
                                        self.leaving = power(true);
                                    }
                                    Err(e) => {
                                        lume_core::log::line("lume-ui", &format!("{name} request not written: {e}"));
                                        self.toast_key("card_optimize_fail");
                                    }
                                }
                            }
                            ConfirmKind::Card2 => self.request_card2(false),
                            ConfirmKind::Format2 => self.request_card2(true),
                            ConfirmKind::SetTime => self.request_time(),
                            ConfirmKind::Advanced => self.set_advanced(true),
                            ConfirmKind::ClearGames => {
                                if self.clear_for.take().is_some_and(|id| self.clear_games(&id)) {
                                    self.toast_key("cleared");
                                }
                                self.overlay = None;
                            }
                        }
                        return None;
                    }
                    m.confirm = None;
                    return (!alone).then_some(m);
                }
                _ => {}
            }
            m.confirm = Some(c);
            return Some(m);
        }
        let n = SYS_ITEMS.len();
        match a {
            Action::Up => m.focus = (m.focus + n - 1) % n,
            Action::Down => m.focus = (m.focus + 1) % n,
            Action::B => return None,
            Action::A | Action::Start => match SYS_ITEMS[m.focus] {
                SysItem::Settings => {
                    self.open_settings_from_menu();
                    return None;
                }
                SysItem::Restart => m.confirm = Some(SysConfirm { kind: ConfirmKind::Restart, focus: 1 }),
                SysItem::PowerOff => m.confirm = Some(SysConfirm { kind: ConfirmKind::PowerOff, focus: 1 }),
            },
            _ => {}
        }
        Some(m)
    }

    /// Opens the Settings from wherever the user is, remembering the screen and the open
    /// sheet; B in the list goes back to them.
    fn open_settings_from_menu(&mut self) {
        if self.screen == Screen::Settings {
            return;
        }
        self.settings_from = Some(SettingsOrigin { screen: self.screen, overlay: self.overlay.take() });
        self.screen = Screen::Settings;
        self.settings_focus = 0;
        self.settings_row = None;
        self.panel_focus = None;
        self.read_levels();
    }

    /// B on the Settings list: back to the screen the system menu came from (with its sheet),
    /// or to the Dock.
    fn leave_settings(&mut self) {
        match self.settings_from.take() {
            Some(o) if o.screen != Screen::Settings && (o.screen != Screen::Grid || self.grid.is_some()) => {
                self.screen = o.screen;
                self.overlay = o.overlay;
            }
            _ => self.screen = Screen::Dock,
        }
    }

    fn dock_input(&mut self, a: Action) {
        let n = self.dock.len();
        match a {
            Action::Left => {
                self.dock_focus = (self.dock_focus + n - 1) % n;
                self.animate(-1.0);
            }
            Action::Right => {
                self.dock_focus = (self.dock_focus + 1) % n;
                self.animate(1.0);
            }
            _ => {}
        }
        if matches!(a, Action::Left | Action::Right) {
            // the user moved: the saved focus waiting for the Photos item no longer matters
            self.pending_dock = None;
            // the state file follows the Dock focus (tmpfs, one small write): the device test
            // scripts read it to find the focus (`dev run` open_game/home, virtual-gamepad D5)
            if let Err(e) = self.current_state().save(&self.runtime) {
                lume_core::log::line("lume-ui", &format!("state not saved: {e}"));
            }
            return;
        }
        match a {
            Action::A | Action::Start => match self.dock[self.dock_focus] {
                DockItem::Settings => {
                    self.settings_from = None;
                    self.screen = Screen::Settings;
                    self.settings_focus = 0;
                    self.settings_row = None;
                    self.panel_focus = None;
                    self.read_levels();
                }
                DockItem::Favorites => self.enter(ListKind::Favorites),
                DockItem::Recent => self.enter(ListKind::Recent),
                DockItem::System(s) => self.enter(ListKind::System(s)),
                DockItem::Shots => self.open_shots(),
                DockItem::Storage => self.open_storage(),
            },
            _ => {}
        }
    }

    fn enter(&mut self, k: ListKind) {
        self.open_grid(k);
        self.screen = Screen::Grid;
    }

    /// ▲ on the first row goes to the last game and ▼ on the last row to the first; a held
    /// button stops at the ends.
    fn grid_input(&mut self, a: Action, repeat: bool, now: Instant) {
        let cols = self.cols;
        let page = self.page();
        let Some(g) = self.grid.as_mut() else { return };
        let n = g.items.len();
        match a {
            Action::B => {
                if !g.filter.is_empty() {
                    g.filter.clear();
                    self.apply_filter();
                } else {
                    self.grid = None;
                    self.screen = Screen::Dock;
                }
                return;
            }
            Action::X => {
                self.overlay = Some(Overlay::Keyboard { focus: KEY_START });
                return;
            }
            Action::Y => {
                if let ListKind::System(s) = g.kind {
                    // the global mode in force now: what the Performance row's "Default" shows
                    self.read_energy();
                    self.overlay = Some(Overlay::Menu { sys: s, game: None, focus: 0, sub: false });
                }
                return;
            }
            _ => {}
        }
        if n == 0 {
            return;
        }
        let f = g.focus;
        g.focus = match a {
            Action::Left => f.saturating_sub(1),
            Action::Right => (f + 1).min(n - 1),
            Action::Up if f < cols => if repeat { f } else { n - 1 },
            Action::Up => f - cols,
            Action::Down => {
                if f + cols < n {
                    f + cols
                } else if f / cols < (n - 1) / cols {
                    n - 1
                } else if repeat {
                    f
                } else {
                    0
                }
            }
            Action::L1 => f.saturating_sub(self.jump.step(now, -1, n, page)),
            Action::R1 => (f + self.jump.step(now, 1, n, page)).min(n - 1),
            Action::A | Action::Start => {
                let game = g.items[f];
                self.overlay = Some(Overlay::Menu { sys: game.sys, game: Some(game), focus: 0, sub: false });
                f
            }
            _ => f,
        };
        self.scroll_to_focus();
    }

    // ---- game menu and console options ----

    fn runner_of(&self, e: &Emulator) -> Option<&Runner> {
        self.runners.get(&e.runner)
    }

    fn system_of(&self, sys: usize) -> &lume_core::catalog::System {
        self.catalog.system(&self.lib.systems[sys].id).expect("library systems come from the catalog")
    }

    /// The system with the factory values of this game: the smoothing may depend on its file, and an
    /// arcade game has the first core that lists it when the default one does not, or the core that runs
    /// its board better (romsets.rs); so does a cartridge with a chip (cartchip.rs).
    fn system_for(&self, sys: usize, game: Option<GameRef>) -> Cow<'_, lume_core::catalog::System> {
        self.system_with(sys, game, true)
    }

    /// [`Self::system_for`]; `boards` false leaves out the core of the board or of the chip, for a match between
    /// consoles: it plays on the core of the system (lume-link 11.10), which lists the game.
    fn system_with(&self, sys: usize, game: Option<GameRef>, boards: bool) -> Cow<'_, lume_core::catalog::System> {
        let s = self.system_of(sys);
        let Some(g) = game else { return Cow::Borrowed(s) };
        if s.romset.is_some() {
            let sets = self.romsets.get_or_init(|| lume_core::romsets::Romsets::load(&self.share.join(lume_core::romsets::FILE)));
            let board = || {
                let rom = self.rom_of(g);
                self.boards.borrow_mut().entry(rom).or_insert_with_key(|rom| sets.board(s, &self.arch, rom)).clone()
            };
            return match sets.pick(s, &self.arch, self.lib.path(g)).or_else(|| boards.then(board).flatten()) {
                Some(core) => Cow::Owned(s.with_core(&self.arch, &core)),
                None => Cow::Borrowed(s),
            };
        }
        if boards && !s.chip_cores.is_empty() {
            let rom = self.rom_of(g);
            let core = self.boards.borrow_mut().entry(rom).or_insert_with_key(|rom| lume_core::cartchip::core(s, &self.arch, rom)).clone();
            if let Some(core) = core {
                return Cow::Owned(s.with_core(&self.arch, &core));
            }
        }
        if s.smooth_min_size.is_none() {
            return Cow::Borrowed(s);
        }
        let size = std::fs::metadata(self.rom_of(g)).ok().map(|m| m.len());
        let mut own = s.clone();
        own.smooth = s.smooth_for(size);
        Cow::Owned(own)
    }

    fn effective(&self, sys: usize, game: Option<GameRef>) -> lume_core::options::Effective {
        let s = &*self.system_for(sys, game);
        match game {
            Some(g) => Options::resolve_layers(s, &self.arch, &self.options.system(&s.id), &self.own_layer(g)),
            None => Options::resolve_layers(s, &self.arch, &self.options.system(&s.id), &Layer::default()),
        }
    }

    /// Rows of a menu: the game menu (start, save states, settings, favorite), the game's
    /// Settings submenu, or the console options. Aspect and smoothing only for a libretro core;
    /// Overclock for any emulator, but only when the service published a factory point
    /// (`overclock_points`, read into `energy` when the sheet opens).
    fn menu_rows(&self, sys: usize, game: Option<GameRef>, sub: bool) -> Vec<Row> {
        if let (Some(g), false) = (game, sub) {
            let mut rows = vec![Row::Start];
            if self.link_row(g) {
                rows.push(Row::Link);
            }
            rows.extend([Row::StartState, Row::Settings, Row::Favorite]);
            return rows;
        }
        let eff = self.effective(sys, game);
        let libretro = self.runner_of(&eff.emulator).is_some_and(|r| r.kind == Kind::Libretro);
        let mut rows = vec![Row::Emulator];
        if libretro {
            rows.extend([Row::Aspect, Row::Smooth]);
        }
        if eff.screen.is_some() {
            rows.push(Row::Screen);
        }
        if libretro {
            rows.push(Row::Lines);
        }
        rows.extend(self.pad_rows(sys, game));
        if self.energy.oc_point {
            rows.push(Row::Overclock);
        }
        rows.push(Row::Performance);
        if game.is_none() {
            rows.push(Row::ClearGames);
        }
        rows
    }

    /// The power key of a game: the same one `lume-run` sends with `game` (system id and the
    /// gamelist path), so the card's `overclock_game` line is the one the service looks up.
    fn game_power_key(&self, g: GameRef) -> String {
        lume_core::power::game_key_of(&self.lib.systems[g.sys].id, self.lib.path(g))
    }

    /// The overclock choice of the sheet (the game's, or the console's without a game) and the
    /// value its "Default" gives, in the order lume-power resolves: the game, the console's line
    /// on the card, the console's line of the image (the PSP and the N64 come on), the Energy
    /// panel's value.
    fn overclock_choice(&self, sys: usize, game: Option<GameRef>) -> (Option<bool>, bool) {
        use lume_core::powerconf::PowerConf;
        let id = &self.lib.systems[sys].id;
        let conf = PowerConf::load(&self.card.join("power.conf")).unwrap_or_default();
        let image = lume_core::powerstate::PowerState::read(&self.power_state)
            .and_then(|st| PowerConf::load(&self.power_image.join(format!("{}.conf", st.console))).ok())
            .and_then(|c| c.system_overclock(id));
        let factory = image.unwrap_or(self.energy.overclock);
        let system = conf.system_overclock(id);
        match game {
            Some(g) => {
                // a card 2 asks for no overclock (power::Message::Card2Game): an "on" there, of
                // another console or written by hand, is no choice here and stays in the file
                let two = self.card_of(g) == Card::Two;
                let conf = if two { &self.card2_power.0 } else { &conf };
                (conf.game_overclock(&self.game_power_key(g)).filter(|on| !two || !*on), system.unwrap_or(factory))
            }
            None => (system, factory),
        }
    }

    /// A or ◀▶ on the Overclock row: Default -> On -> Off -> Default. Default removes the line
    /// of the game or of the console (the wider choice applies again); the others write it.
    /// Written and `reload`ed like the Energy panel, with no confirmation. A game of card 2 has no
    /// On: its card may only turn the overclock off ([`Self::overclock_choice`]).
    fn cycle_overclock(&mut self, sys: usize, game: Option<GameRef>, dir: i32) {
        use lume_core::powerconf::Setting;
        let two = game.is_some_and(|g| self.card_of(g) == Card::Two);
        let order: &[Option<bool>] = if two { &[None, Some(false)] } else { &[None, Some(true), Some(false)] };
        let cur = self.overclock_choice(sys, game).0;
        let i = order.iter().position(|v| *v == cur).unwrap_or(0) as i32;
        let on = order[(i + dir).rem_euclid(order.len() as i32) as usize];
        let setting = match game {
            Some(g) => Setting::GameOverclock { key: self.game_power_key(g), on },
            None => Setting::SystemOverclock { system: self.lib.systems[sys].id.clone(), on },
        };
        self.power_set(game, &setting);
    }

    /// The performance choice of the sheet (the game's, or the console's without a game) and
    /// the value its "Default" gives: the level above, the order lume-power resolves (game,
    /// system, then the Energy panel's line).
    fn performance_choice(&self, sys: usize, game: Option<GameRef>) -> (Option<bool>, bool) {
        use lume_core::powerconf::PowerConf;
        let global = self.energy.performance;
        let conf = PowerConf::load(&self.card.join("power.conf")).unwrap_or_default();
        let system = conf.system_performance(&self.lib.systems[sys].id);
        match game {
            Some(g) => {
                let conf = if self.card_of(g) == Card::Two { &self.card2_power.0 } else { &conf };
                (conf.game_performance(&self.game_power_key(g)), system.unwrap_or(global))
            }
            None => (system, global),
        }
    }

    /// A or ◀▶ on the Performance row: Default -> On -> Off -> Default, written as the
    /// Overclock row is (Default removes the line), with no confirmation.
    fn cycle_performance(&mut self, sys: usize, game: Option<GameRef>, dir: i32) {
        use lume_core::powerconf::Setting;
        let order = [None, Some(true), Some(false)];
        let cur = self.performance_choice(sys, game).0;
        let i = order.iter().position(|v| *v == cur).unwrap_or(0) as i32;
        let on = order[(i + dir).rem_euclid(order.len() as i32) as usize];
        let setting = match game {
            Some(g) => Setting::GamePerformance { key: self.game_power_key(g), on },
            None => Setting::SystemPerformance { system: self.lib.systems[sys].id.clone(), on },
        };
        self.power_set(game, &setting);
    }

    /// Save state slots of a game split by the effective core (D7, the lume registry).
    fn slots(&self, g: GameRef) -> lume_core::states::Slots {
        self.saved_states(g).1
    }

    /// The card a game is on: its save, its states and what is known of them are there too. Every
    /// path of a game goes through this one (second-card D5).
    fn card_of(&self, g: GameRef) -> Card {
        self.lib.card(g)
    }

    /// The folders of the card of a game.
    fn root_of(&self, g: GameRef) -> lume_core::paths::Root {
        self.dirs.root(self.card_of(g))
    }

    /// The file of a game.
    fn rom_of(&self, g: GameRef) -> PathBuf {
        self.dirs.rom(self.card_of(g), &self.lib.systems[g.sys].id, self.lib.path(g))
    }

    /// The states prefix of a game (states/<folder>/<game>).
    fn states_prefix(&self, g: GameRef) -> PathBuf {
        self.dirs.states_prefix(self.card_of(g), &self.rom_of(g))
    }

    /// A game of card 2 that must not open ([`launch::refused`]), said on the screen or in the log.
    fn refused_by_card(&mut self, g: GameRef, runner: &str) -> bool {
        let why = launch::refused(self.card_of(g), runner, &self.lib.systems[g.sys].id, self.lib.path(g));
        match why {
            None => return false,
            Some(launch::Refused::Port) => self.notice(self.tr("s2_port"), WARN_TOAST),
            Some(launch::Refused::Path) => {}
        }
        lume_core::log::line("lume-ui", &format!("game of card 2 not opened: {why:?}"));
        true
    }

    /// The state files of a game and their split by the effective core.
    fn saved_states(&self, g: GameRef) -> (Vec<lume_core::states::Saved>, lume_core::states::Slots) {
        let eff = self.effective(g.sys, Some(g));
        let saved = lume_core::states::existing(&self.states_prefix(g));
        let keys: Vec<String> = saved.iter().map(|s| s.key.clone()).collect();
        let recorded = lume_core::states::cores(&self.root_of(g).lume(), &self.lib.systems[g.sys].id, self.lib.path(g));
        let slots = lume_core::states::usable(&keys, &recorded, eff.emulator.core.as_deref().unwrap_or(""));
        (saved, slots)
    }

    /// The rows of the save state list: "New slot" (the first RetroArch slot with no state of
    /// any core, so a new state never overwrites another core's), Auto, then the slots of the
    /// effective core by number, each with its file date.
    fn slot_rows(&self, g: GameRef) -> Vec<SlotRow> {
        let (saved, slots) = self.saved_states(g);
        let mut rows = vec![SlotRow::New(lume_core::states::first_free(&saved))];
        // `saved` is already Auto first, then by number
        for s in saved.iter().filter(|s| slots.usable.contains(&s.key)) {
            rows.push(SlotRow::Saved { key: s.key.clone(), stamp: s.modified.and_then(lume_core::states::Stamp::local) });
        }
        // the copies of the save made before the matches (lume-link 5.2), last
        let copies = self.save_set(g).list().len();
        if copies > 0 {
            rows.push(SlotRow::Copies(copies));
        }
        rows
    }

    /// The slot a game starts on when Slot 1 has a state of another core, which Fn+R1 would write
    /// over (a core of the board or of the chip changes with an image): the first one of this core,
    /// else a free one. None: Slot 1, as always.
    fn slot_past_another_core(&self, g: GameRef) -> Option<Slot> {
        let (saved, slots) = self.saved_states(g);
        if !saved.iter().any(|s| s.key == "0") || slots.usable.iter().any(|k| k == "0") {
            return None;
        }
        let own = slots.usable.iter().filter_map(|k| k.parse().ok()).min();
        Some(Slot::Fresh(own.unwrap_or_else(|| lume_core::states::first_free(&saved))))
    }

    /// Deletes one slot of the list (state and picture, only inside the game's states folder),
    /// forgets its core and shows "Slot N deleted"; the list is read again.
    fn delete_slot(&mut self, list: &mut SlotList, key: &str) {
        let g = list.game;
        let (prefix, root) = (self.states_prefix(g), self.root_of(g));
        match lume_core::states::delete(&root.states(), &prefix, key) {
            Ok(()) => {
                let id = self.lib.systems[g.sys].id.clone();
                if let Err(e) = lume_core::states::forget(&root.lume(), &id, self.lib.path(g), key) {
                    lume_core::log::line("lume-ui", &format!("state registry not updated: {e}"));
                }
                let name = self.slot_name(key);
                self.toast = Some((self.texts.n("ss_deleted", name), Instant::now() + TOAST));
            }
            Err(e) => lume_core::log::line("lume-ui", &format!("save state not deleted: {e}")),
        }
        list.replace_rows(self.slot_rows(g));
    }

    /// "Slot N" (numbered from 1) or "Auto" for a RetroArch slot key.
    fn slot_name(&self, key: &str) -> String {
        match crate::slots::shown_number(key) {
            Some(n) => self.texts.n("slot", n),
            None => self.tr("slot_auto"),
        }
    }

    /// The values of a cycling row: None is "Default" (no exception at this layer).
    fn row_values(&self, sys: usize, game: Option<GameRef>, row: Row) -> Vec<Option<String>> {
        let mut v: Vec<Option<String>> = vec![None];
        match row {
            Row::Emulator => {
                for e in self.system_for(sys, game).emulators(&self.arch) {
                    v.push(Some(format!("{}|{}", e.runner, e.core.unwrap_or_default())));
                }
            }
            Row::Aspect => v.extend(ASPECTS.iter().map(|(n, _)| Some(n.to_string()))),
            Row::Smooth => v.extend(Smooth::ALL.iter().map(|s| Some(s.as_str().to_string()))),
            Row::Screen => {
                let emulator = self.effective(sys, game).emulator;
                v.extend(self.system_for(sys, game).screen_types_in(&emulator).iter().map(|t| Some(t.id.clone())));
            }
            Row::Lines => v.extend(Lines::ALL.iter().map(|l| Some(l.as_str().to_string()))),
            Row::Pad | Row::Map => return self.pad_values(sys, game, row),
            _ => {}
        }
        v
    }

    fn layer(&self, sys: usize, game: Option<GameRef>) -> Layer {
        match game {
            Some(g) => self.own_layer(g),
            None => self.options.system(&self.lib.systems[sys].id),
        }
    }

    fn row_current(&self, layer: &Layer, row: Row) -> Option<String> {
        match row {
            Row::Emulator => layer.emulator.as_ref().map(|e| format!("{}|{}", e.runner, e.core.clone().unwrap_or_default())),
            Row::Aspect => layer.aspect.clone(),
            Row::Smooth => layer.smooth.map(|s| s.as_str().to_string()),
            Row::Screen => layer.screen.clone(),
            Row::Lines => layer.lines.map(|l| l.as_str().to_string()),
            _ => None,
        }
    }

    fn cycle(&mut self, sys: usize, game: Option<GameRef>, row: Row, dir: i32) {
        self.save_option(sys, game, row, |app, layer| {
            let pads = matches!(row, Row::Pad | Row::Map);
            let mut values = app.row_values(sys, game, row);
            let cur = if pads { app.pad_current(sys, game, row) } else { app.row_current(layer, row) };
            // (the kinds of screen and the lines in the console's options too: the factory one is "Default")
            if (game.is_some() && !pads) || matches!(row, Row::Screen | Row::Lines) {
                // a game keeps only what differs: the value it would have anyway is "Default", and
                // stepping on it would not leave "Default"
                let s = &*app.system_for(sys, game);
                let console = if game.is_some() { app.options.system(&s.id) } else { Layer::default() };
                let above = Options::resolve_layers(s, &app.arch, &console, &Layer::default());
                let above = Layer { emulator: Some(above.emulator), aspect: above.aspect, shader: above.shader, smooth: Some(above.smooth), screen: above.screen.map(|c| c.id), lines: Some(above.lines), ..Default::default() };
                let same = app.row_current(&above, row);
                values.retain(|v| v.is_none() || *v == cur || *v != same);
            }
            let i = values.iter().position(|v| *v == cur).unwrap_or(0) as i32;
            let next = values[((i + dir).rem_euclid(values.len() as i32)) as usize].clone();
            match row {
                Row::Emulator => {
                    layer.emulator = next.map(|s| {
                        let (r, c) = s.split_once('|').unwrap();
                        Emulator { runner: r.into(), core: (!c.is_empty()).then(|| c.into()) }
                    })
                }
                Row::Aspect => layer.aspect = next,
                Row::Smooth => layer.smooth = next.as_deref().and_then(Smooth::parse),
                Row::Screen => layer.screen = next,
                Row::Lines => layer.lines = next.as_deref().and_then(Lines::parse),
                Row::Pad | Row::Map => app.pad_apply(layer, sys, game, row, next),
                _ => {}
            }
        });
    }

    /// The sheet's own layer (the game's, or the console's without a game) changed by `change`
    /// and written; a field of `row` left with no value is "Default".
    fn save_option(&mut self, sys: usize, game: Option<GameRef>, row: Row, change: impl FnOnce(&Self, &mut Layer)) {
        let on_card_2 = game.is_some_and(|g| self.card_of(g) == Card::Two);
        let id = self.lib.systems[sys].id.clone();
        if on_card_2 {
            self.reread_own(&id);
        }
        let mut layer = self.layer(sys, game);
        change(self, &mut layer);
        let r = match game {
            Some(_) if !self.card_there(game) => Err(std::io::Error::other("card 2 is not there")),
            Some(g) => {
                let path = self.lib.path(g).to_string();
                let options = self.options_of(g);
                let field = match row {
                    Row::Emulator => Field::Emulator,
                    Row::Aspect => Field::Aspect,
                    Row::Pad | Row::Map => Field::Pad,
                    Row::Screen => Field::Screen,
                    Row::Lines => Field::Lines,
                    _ => Field::Smooth,
                };
                let is_default = match field {
                    Field::Pad => layer.pad.is_none(),
                    _ => self.row_current(&layer, row).is_none(),
                };
                if is_default {
                    options.clear_game_field(&id, &path, field)
                } else {
                    let s = self.system_for(sys, game).into_owned();
                    options.set_game(&s, &self.arch, &path, layer)
                }
            }
            None => self.options.set_system(&id, &layer),
        };
        if on_card_2 {
            self.reread_own(&id);
        }
        if let Err(e) = r {
            lume_core::log::line("lume-ui", &format!("options not saved: {e}"));
        }
    }

    /// Own options badge: the index flag (set by lume-index) or the options file itself,
    /// which changes before the next scan.
    pub fn has_badge(&self, g: GameRef) -> bool {
        self.lib.has_options(g) || !self.own_layer(g).is_empty()
    }

    fn overlay_input(&mut self, ov: Overlay, a: Action, _repeat: bool) -> Option<Overlay> {
        match ov {
            Overlay::Menu { sys, game, mut focus, sub } => {
                let rows = self.menu_rows(sys, game, sub);
                focus = focus.min(rows.len() - 1);
                match a {
                    // B in the Settings submenu goes back to the game menu, on Settings
                    Action::B if sub => {
                        let at = self.menu_rows(sys, game, false).iter().position(|r| *r == Row::Settings).unwrap_or(0);
                        return Some(Overlay::Menu { sys, game, focus: at, sub: false });
                    }
                    Action::B => return None,
                    Action::Up => focus = (focus + rows.len() - 1) % rows.len(),
                    Action::Down => focus = (focus + 1) % rows.len(),
                    Action::Left | Action::Right => {
                        let dir = if a == Action::Left { -1 } else { 1 };
                        if matches!(rows[focus], Row::Emulator | Row::Aspect | Row::Smooth | Row::Screen | Row::Lines | Row::Pad | Row::Map) {
                            self.cycle(sys, game, rows[focus], dir);
                        } else if rows[focus] == Row::Overclock {
                            self.cycle_overclock(sys, game, dir);
                        } else if rows[focus] == Row::Performance {
                            self.cycle_performance(sys, game, dir);
                        }
                    }
                    Action::A => match rows[focus] {
                        Row::Start => {
                            return self.launch(game.unwrap(), None);
                        }
                        Row::Link => {
                            // the game menu gives way to the invitation's sheet
                            self.link_invite(game.unwrap());
                            return None;
                        }
                        Row::StartState => {
                            let g = game.unwrap();
                            let s = self.slots(g);
                            // dimmed when the effective core has no state (D7) and the game
                            // has no copy of its save (lume-link 5.2)
                            if !s.usable.is_empty() || !self.save_set(g).list().is_empty() {
                                return Some(Overlay::Slots(SlotList::new(g, self.slot_rows(g))));
                            }
                        }
                        Row::Settings => {
                            // what the service has in force now: decides if Overclock shows
                            self.read_energy();
                            return Some(Overlay::Menu { sys, game, focus: 0, sub: true });
                        }
                        Row::Favorite => {
                            let g = game.unwrap();
                            let on = !self.lib.is_favorite(g);
                            self.set_favorite(g, on);
                            self.toast_key(if on { "added" } else { "removed" });
                            return None;
                        }
                        Row::ClearGames => {
                            let id = self.lib.systems[sys].id.clone();
                            if self.games_with_options(&id) > 0 {
                                self.clear_for = Some(id);
                                self.system = Some(SystemMenu { focus: 0, confirm: Some(SysConfirm { kind: ConfirmKind::ClearGames, focus: 1 }) });
                            }
                        }
                        Row::Emulator | Row::Aspect | Row::Smooth | Row::Screen | Row::Lines => self.cycle(sys, game, rows[focus], 1),
                        Row::Overclock => self.cycle_overclock(sys, game, 1),
                        Row::Performance => self.cycle_performance(sys, game, 1),
                        Row::Pad | Row::Map => return self.open_pads(sys, game, sub, rows[focus]),
                    },
                    _ => {}
                }
                Some(Overlay::Menu { sys, game, focus, sub })
            }
            Overlay::Slots(mut list) => {
                let game = list.game;
                match list.key(a) {
                    Outcome::Stay => {}
                    // back on "Save states" of the game menu
                    Outcome::Back => {
                        let at = self.menu_rows(game.sys, Some(game), false).iter().position(|r| *r == Row::StartState).unwrap_or(0);
                        return Some(Overlay::Menu { sys: game.sys, game: Some(game), focus: at, sub: false });
                    }
                    Outcome::Start(slot) => {
                        return self.launch(game, Some(slot));
                    }
                    Outcome::Delete(key) => self.delete_slot(&mut list, &key),
                    Outcome::Copies => return Some(Overlay::Copies { game, focus: 0, ask: None }),
                }
                Some(Overlay::Slots(list))
            }
            Overlay::Copies { game, focus, ask } => self.copies_input(game, focus, ask, a),
            Overlay::Pads(panel) => self.pads_input(panel, a),
            Overlay::Bios(sheet) => (!matches!(a, Action::A | Action::B)).then_some(Overlay::Bios(sheet)),
            Overlay::Clock(mut sheet) => {
                match a {
                    Action::Up | Action::Down => sheet.focus = 1 - sheet.focus,
                    Action::B => return None,
                    Action::A => {
                        if sheet.focus == 0 {
                            self.open_set_time();
                        }
                        return None;
                    }
                    _ => {}
                }
                Some(Overlay::Clock(sheet))
            }
            Overlay::Keyboard { mut focus } => {
                let row_len = |r: usize| if r < KEYS.len() { KEYS[r].chars().count() } else { KEY_ACTIONS };
                let (mut r, mut c) = (focus / 16, focus % 16);
                // the D-pad stops at the edges (prototype); B and OK close and keep the text
                match a {
                    Action::Left => c = c.saturating_sub(1),
                    Action::Right => c = (c + 1).min(row_len(r) - 1),
                    Action::Up => r = r.saturating_sub(1),
                    Action::Down => r = (r + 1).min(KEYS.len()),
                    Action::B | Action::Start => {
                        self.close_search();
                        return None;
                    }
                    Action::A => {
                        let g = self.grid.as_mut()?;
                        let full = g.filter.chars().count() >= SEARCH_MAX;
                        if r < KEYS.len() {
                            if !full {
                                g.filter.push(KEYS[r].chars().nth(c).unwrap());
                            }
                        } else {
                            match c {
                                0 if !full => g.filter.push(' '),
                                1 => {
                                    g.filter.pop();
                                }
                                2 => g.filter.clear(),
                                3 => {
                                    self.close_search();
                                    return None;
                                }
                                _ => {}
                            }
                        }
                        self.apply_filter();
                    }
                    _ => {}
                }
                c = c.min(row_len(r) - 1);
                focus = r * 16 + c;
                Some(Overlay::Keyboard { focus })
            }
        }
    }

    fn set_favorite(&mut self, g: GameRef, on: bool) {
        let ctx = lume_index::Ctx { storage: self.root_of(g).dir, catalog: self.catalog.clone(), tile: lume_index::DEFAULT_TILE };
        let id = self.lib.systems[g.sys].id.clone();
        let path = self.lib.path(g).to_string();
        if self.card_of(g) == Card::Two {
            // not here: a scan of card 2 may hold its lists for minutes. The new index is seen by
            // the thread that follows card 2
            let service = self.card_run.clone();
            std::thread::spawn(move || {
                if let Err(e) = lume_index::card2::Card2::open(&service, ctx).and_then(|c| c.set_favorite(&id, &path, on)) {
                    lume_core::log::line("lume-ui", &format!("favorite not saved: {e}"));
                }
            });
            return;
        }
        if let Err(e) = lume_index::set_favorite(&ctx, &id, &path, on) {
            lume_core::log::line("lume-ui", &format!("favorite not saved: {e}"));
        }
        self.reload_library();
    }

    /// Opens a game alone: the game menu and its save states end here, from any list. Returns the
    /// sheet to show when the game lacks its BIOS (msx-core D6): nothing is started then.
    fn launch(&mut self, g: GameRef, slot: Option<Slot>) -> Option<Overlay> {
        let eff = self.effective(g.sys, Some(g));
        if self.refused_by_card(g, &eff.emulator.runner) {
            return None;
        }
        if let Some(sheet) = self.missing_bios(g) {
            return Some(Overlay::Bios(sheet));
        }
        if let Some(sheet) = self.wrong_clock(g) {
            return Some(Overlay::Clock(sheet));
        }
        let Some(runner) = self.runner_of(&eff.emulator).cloned() else {
            lume_core::log::line("lume-ui", &format!("runner {} missing", eff.emulator.runner));
            return None;
        };
        let slot = slot.or_else(|| self.slot_past_another_core(g));
        let mut req = self.request(g, &runner, &eff, slot);
        if !self.settings.advanced_mode {
            req.hide_retroarch_menu();
        }
        match req.write(&self.runtime, false) {
            Ok(()) => {
                self.exit = Some(Exit::Launch);
                self.leave_for_game(g);
            }
            Err(e) => lume_core::log::line("lume-ui", &format!("launch file not written: {e}")),
        }
        None
    }

    /// The game opened as part of a match (lume-link 5.2, 6.1): the launch of a game alone, from
    /// its current save (no state loaded), with the `link=` line lume-run opens the match by.
    /// False when the launch file was not written, or when the game lacks its BIOS (msx-core D6):
    /// the match ends as one that did not start, with the sheet of the files under its notice.
    fn launch_linked(&mut self, g: GameRef, link: String) -> bool {
        if let Some(sheet) = self.missing_bios(g) {
            self.overlay = Some(Overlay::Bios(sheet));
            return false;
        }
        // the core of the match: the game's own when it links, else the system's
        let eff = self.link_effective(g).unwrap_or_else(|| self.effective(g.sys, Some(g)));
        let Some(runner) = self.runner_of(&eff.emulator).cloned() else {
            lume_core::log::line("lume-ui", &format!("runner {} missing", eff.emulator.runner));
            return false;
        };
        if self.refused_by_card(g, &runner.id) {
            return false;
        }
        let mut req = self.request(g, &runner, &eff, None);
        req.link = Some(link);
        if !self.settings.advanced_mode {
            req.hide_retroarch_menu();
        }
        match req.write(&self.runtime, false) {
            Ok(()) => {
                self.link_sheet = None;
                self.overlay = None;
                self.system = None;
                self.exit = Some(Exit::Launch);
                self.leave_for_game(g);
                true
            }
            Err(e) => {
                lume_core::log::line("lume-ui", &format!("launch file not written: {e}"));
                false
            }
        }
    }

    /// P-150: the core of an invitation opened with no content, as a member of the match (the
    /// GBA single-pak start: the BIOS gets the game over the link). False when the launch file
    /// was not written.
    fn launch_no_game(&mut self, system: &str, core: &str, link: String) -> bool {
        let Some(runner) = self.runners.get(lume_core::catalog::LIBRETRO_RUNNER).cloned() else {
            lume_core::log::line("lume-ui", "runner retroarch missing");
            return false;
        };
        // no game, so no choice of a game: the console's smoothing and lines
        let (smooth, lines) = self.catalog.system(system).map_or_else(Default::default, |s| {
            let eff = Options::resolve_layers(s, &self.arch, &self.options.system(&s.id), &Layer::default());
            (eff.smooth, eff.lines)
        });
        let mut req = launch::no_game(&self.dirs, &self.catalog, &runner, system, core, (smooth, lines), link);
        if !self.settings.advanced_mode {
            req.hide_retroarch_menu();
        }
        match req.write(&self.runtime, false) {
            Ok(()) => {
                self.link_sheet = None;
                self.overlay = None;
                self.system = None;
                self.exit = Some(Exit::Launch);
                true
            }
            Err(e) => {
                lume_core::log::line("lume-ui", &format!("launch file not written: {e}"));
                false
            }
        }
    }

    /// The game opening (launcher-adjustments 5.3): the last frame is its loading screen, and
    /// its name, console and cover go to the runtime folder for the screens of lume-menu
    /// (opening, then closing the game).
    fn leave_for_game(&mut self, g: GameRef) {
        use lume_core::loading::{Cover, GameInfo, Screen};
        let name = self.lib.name(g).to_string();
        let system = self.lib.systems[g.sys].name.clone();
        let cover = self.cover_of(g, Instant::now() + COVER_WAIT).map(|s| Cover { w: s.tile.w, h: s.tile.h, content: s.content, pixels: s.pixels.to_vec() });
        let mark = self.lib.repeated(g).then(|| self.lib.card(g));
        let both = self.lib.repeated_names();
        if let Err(e) = (GameInfo { name: name.clone(), system: system.clone(), cover, mark, both }).save(&self.runtime) {
            lume_core::log::line("lume-ui", &format!("loading screen's game not saved: {e}"));
        }
        self.leaving = Some((Screen::Game { name, system, mark }, Some(g)));
    }

    // ---- settings ----

    /// Keeps the Settings focus on the same item when the list changes under it (an adapter
    /// plugged or pulled, 6.5). An item that is gone leaves the focus on the line that took its
    /// place (the next one) and closes its panel. Returns the rows of now.
    fn keep_settings_focus(&mut self) -> Vec<SetRow> {
        let rows = self.set_rows();
        // only a list that changed moves the focus; otherwise the index stands as it is
        match self.settings_row {
            Some(r) if rows != self.settings_seen && !self.settings_seen.is_empty() => {
                match rows.iter().position(|x| *x == r) {
                    Some(i) => self.settings_focus = i,
                    None => self.panel_focus = None,
                }
            }
            _ => {}
        }
        self.settings_focus = self.settings_focus.min(rows.len() - 1);
        self.settings_row = Some(rows[self.settings_focus]);
        self.settings_seen = rows.clone();
        rows
    }

    pub fn set_rows(&self) -> Vec<SetRow> {
        // Wi-Fi and Bluetooth only with their adapter plugged (6.5: the user, 2026-12-17; the
        // Wi-Fi item used to stay with a "no adapter" panel, 6.1)
        let mut v = Vec::new();
        if self.sys.wifi_present() {
            v.push(SetRow::Wifi);
        }
        if self.sys.bluetooth_present() {
            v.push(SetRow::Bluetooth);
        }
        v.extend([SetRow::Language, SetRow::Theme, SetRow::Display, SetRow::SetTime, SetRow::Volume, SetRow::Brightness, SetRow::Energy, SetRow::System, SetRow::About, SetRow::Card, SetRow::Usb, SetRow::Games]);
        v
    }

    fn read_levels(&mut self) {
        self.level.clear();
        if let Some(v) = self.sys.volume() {
            self.level.insert("volume", v);
        }
        if let Some(b) = self.sys.brightness() {
            self.level.insert("brightness", b);
        }
    }

    fn save_settings(&mut self) {
        if let Err(e) = self.settings.save(&self.settings_path) {
            lume_core::log::line("lume-ui", &format!("settings not saved: {e}"));
        }
    }

    /// The theme's level line colors for lume-input, which draws the same lines over a game
    /// through RetroArch (LUME_LEVEL): `level-colors` on the card, written only when they
    /// change. With the risk zone (launcher-adjustments 2.4) also the theme's `caution` and,
    /// on a board whose profile declares `backlight_warn`, `brightness_zone=<edge percent>`
    /// (lume-run gives both to lume-menu; lume-input computes the zone itself).
    fn write_level_colors(&self) {
        let hex = |c: Color| format!("{:02x}{:02x}{:02x}", c.r, c.g, c.b);
        let mut text = format!(
            "volume={}\nbrightness={}\ncaution={}\n",
            hex(self.theme.color("accent")),
            hex(self.theme.color("brightness_bar")),
            hex(self.theme.color("caution"))
        );
        if let Some(z) = self.sys.brightness_zone() {
            text.push_str(&format!("brightness_zone={}\n", z.edge));
        }
        let path = self.card.join("level-colors");
        if std::fs::read_to_string(&path).ok().as_deref() != Some(text.as_str()) {
            if let Err(e) = lume_core::atomic::write(&path, text.as_bytes()) {
                lume_core::log::line("lume-ui", &format!("level colors not saved: {e}"));
            }
        }
        // the loading screens drawn by lume-menu between programs (launcher-adjustments 5.3)
        let text = crate::loading::colors(&self.theme).format();
        let path = self.card.join("screen-colors");
        if std::fs::read_to_string(&path).ok().as_deref() != Some(text.as_str()) {
            if let Err(e) = lume_core::atomic::write(&path, text.as_bytes()) {
                lume_core::log::line("lume-ui", &format!("screen colors not saved: {e}"));
            }
        }
    }

    /// The loading screen on the screen now (launcher-adjustments 5.3): the one the launcher
    /// leaves with (its first step, before the next program publishes any), the game lists
    /// being rebuilt, or a long task; with the game whose cover it shows.
    /// The bar's lines are taken at the uptime of now ([`App::now_cs`]): a running bar by steps
    /// fills smoothly (task 16.7) and `Lines::moving` says it must be drawn again.
    pub fn loading_screen(&self) -> Option<(lume_core::loading::Screen, lume_core::loading::Lines, Option<GameRef>)> {
        use lume_core::loading::{self, Screen};
        let lang = &self.settings.language;
        let now = self.now_cs();
        if let Some((s, g)) = &self.leaving {
            // the first step starts now: lume-menu's screen takes over from this frame
            let task = if matches!(s, Screen::Power { .. }) { "power" } else { "load" };
            let mut first = loading::first(task, now);
            if let Screen::Power { reboot } = s {
                first = first.with_title(if *reboot { "reboot1" } else { "off1" });
            }
            return Some((s.clone(), loading::lines(&first, lang, task, now), *g));
        }
        // a task that ended done: its bar runs to full (task 16.9)
        let finish = |l: loading::Lines| match self.ending {
            Some((f, _)) => f.apply(l, self.now_ms()),
            None => l,
        };
        if let Some((i, n)) = self.updating {
            let mut p = crate::loading::index_progress(i, n);
            p.t = self.index_since_cs;
            return Some((Screen::Task { title: "ld_tindex".into() }, finish(loading::lines(&p, lang, "index", now)), None));
        }
        let (task, p) = self.long_task.as_ref()?;
        let title = p.title.clone().unwrap_or_else(|| loading::task_title(task).to_string());
        Some((Screen::Task { title }, finish(loading::lines(p, lang, task, now)), None))
    }

    /// The uptime of now, centiseconds (the clock of the progress files), or the tests' own.
    pub fn now_cs(&self) -> u64 {
        self.clock_cs.unwrap_or_else(lume_core::progress::uptime_cs)
    }

    /// The same clock in milliseconds (the tests' own times 10).
    pub fn now_ms(&self) -> u64 {
        self.clock_cs.map_or_else(lume_core::progress::uptime_ms, |c| c * 10)
    }

    /// The last run of the bar of a task that ended done, from the fill drawn last (task 16.9).
    fn start_ending(&self) -> (lume_core::loading::Finish, bool) {
        let from = self.loading_drawn.get().map(|m| m as f32 / 1000.0);
        (lume_core::loading::Finish::new(from, self.now_ms()), false)
    }

    /// The bar's fill in thousandths (about 0.4 px of the 384 px bar): a smooth frame is drawn
    /// only when it moved by one.
    fn fill_mille(&self, l: &lume_core::loading::Lines) -> i32 {
        (l.fill.unwrap_or(0.0) * 1000.0).round() as i32
    }

    /// The lists being rebuilt, a long task or a job of the Storage app running: the launcher takes no
    /// button, but for the ones of that job.
    fn busy(&self) -> bool {
        self.updating.is_some() || self.long_task.is_some() || self.storage_working()
    }

    fn apply_theme(&mut self) {
        self.theme = self.themes.load_or_default(&self.settings.theme);
        self.write_level_colors();
        for (_, icon) in std::mem::take(&mut self.icons) {
            if let Some((t, _)) = icon {
                self.free_list.push(t);
            }
        }
        for logo in self.logos.drain() {
            self.free_list.push(logo.tex);
        }
        self.ready_logos.clear();
        self.no_logo.clear();
    }

    /// The Dock logo of a system (D7 of launcher-adjustments): `icons/<system>.color.png`
    /// (drawn with its own colors) before `icons/<system>.png` (a mask, drawn flat in the
    /// icon color, as the prototype's logos), of the theme or a parent, card first (only the
    /// user's card brings them; the distro has none). Decoded once, already shrunk to the
    /// tile (at most ICON_PX a side), and kept in the logo cache under its byte ceiling.
    fn icon(&mut self, c: &mut dyn Canvas, id: &str) -> Option<Logo> {
        if let Some(l) = self.logos.get(&id.to_string()) {
            return Some(*l);
        }
        if self.no_logo.contains(id) {
            return None;
        }
        let pixels = self.ready_logos.remove(id).or_else(|| self.themes.icon_file(&self.theme.id, id).and_then(|f| LogoPixels::read(&f)));
        let made = pixels.and_then(|p| {
            let tex = if p.color { c.texture_rgba(p.w, p.h, &p.data) } else { c.texture_mask(p.w, p.h, &p.data) }?;
            Some(Logo { tex, size: Rect::new(0, 0, p.w as i32, p.h as i32), color: p.color })
        });
        match made {
            Some(l) => {
                // both kinds are RGBA textures in the backend (a mask is white with its alpha)
                let bytes = l.size.w as usize * l.size.h as usize * 4;
                let mut kept = true;
                for old in self.logos.insert(id.to_string(), l, bytes) {
                    // a logo larger than the whole ceiling comes straight back (cannot happen
                    // at ICON_PX, kept safe): freed, not drawn
                    kept &= old.tex != l.tex;
                    c.free_texture(old.tex);
                }
                if !kept {
                    return None;
                }
            }
            None => {
                self.no_logo.insert(id.to_string());
            }
        }
        made
    }

    /// Decodes the logos the Dock shows first, a few at a time in parallel, before there is a
    /// screen to draw on (fast-boot 5.2): one by one they were most of the first frame. One that
    /// is missing here is decoded by the draw, as always.
    pub fn preload_logos(&mut self) {
        let n = self.dock.len() as i32;
        let mut files: Vec<(String, IconFile)> = Vec::new();
        for off in -DOCK_REACH..=DOCK_REACH {
            if n == 0 {
                break;
            }
            let DockItem::System(s) = self.dock[(self.dock_focus as i32 + off).rem_euclid(n) as usize] else { continue };
            let id = &self.lib.systems[s].id;
            if files.iter().any(|(i, _)| i == id) {
                continue;
            }
            if let Some(f) = self.themes.icon_file(&self.theme.id, id) {
                files.push((id.clone(), f));
            }
        }
        let next = std::sync::atomic::AtomicUsize::new(0);
        let work = || {
            let mut out = Vec::new();
            while let Some((id, f)) = files.get(next.fetch_add(1, std::sync::atomic::Ordering::Relaxed)) {
                if let Some(p) = LogoPixels::read(f) {
                    out.push((id.clone(), p));
                }
            }
            out
        };
        let done: Vec<_> = std::thread::scope(|s| {
            let others: Vec<_> = (1..LOGO_THREADS).map(|_| s.spawn(work)).collect();
            let mut all = work();
            for o in others {
                all.extend(o.join().unwrap_or_default());
            }
            all
        });
        self.ready_logos.extend(done);
    }

    /// Bytes of the console logos in the cache (both kinds), never above ICON_CACHE_BYTES.
    pub fn icon_bytes(&self) -> usize {
        self.logos.used()
    }

    /// How many console logos are in the cache.
    pub fn icon_count(&self) -> usize {
        self.logos.len()
    }

    /// The lines of an item's panel that take the focus (D14). Empty: the item is only read
    /// (Wi-Fi and Bluetooth for now, System).
    pub fn panel_rows(&self, row: SetRow) -> Vec<PanelRow> {
        match row {
            SetRow::Language => (0..LANGUAGES.len()).map(PanelRow::Choice).collect(),
            SetRow::Theme => (0..self.themes.list().len()).map(PanelRow::Choice).collect(),
            SetRow::Volume | SetRow::Brightness => vec![PanelRow::Level],
            // the battery's percent, "Show clock" and, where the display chip does them, "Colors"
            SetRow::Display if self.sys.color_support().is_some() => vec![PanelRow::Toggle, PanelRow::Toggle, PanelRow::Action],
            SetRow::Display => vec![PanelRow::Toggle, PanelRow::Toggle],
            // Battery protection, [Stop charging at,] Power off at critical battery (6.5)
            SetRow::Energy => self.energy.lines().iter().map(|_| PanelRow::Toggle).collect(),
            // the Wi-Fi panel (6.3) has its own lines and keys (wifi_panel.rs): one token line
            // to enter it, none without an adapter
            SetRow::Wifi if self.sys.wifi_present() => vec![PanelRow::Action],
            SetRow::Wifi => Vec::new(),
            // the Bluetooth panel (7.3): its own rows and keys (bt_input) while it has the focus
            SetRow::Bluetooth => vec![PanelRow::Action],
            // Update lists, the full RetroArch menu (8.4) and, with it on, Open RetroArch
            SetRow::Games if self.settings.advanced_mode => vec![PanelRow::Action, PanelRow::Toggle, PanelRow::Action],
            SetRow::Games => vec![PanelRow::Action, PanelRow::Toggle],
            // All packages: the list has its own keys (about_input)
            SetRow::About if self.about.as_ref().is_some_and(|i| !i.packages.is_empty()) => vec![PanelRow::Action],
            // Optimize now, Expand to the end of the card when ROMS can grow (15.11), Install on
            // card 2 with a card in slot 2 (20.2)
            SetRow::Card => vec![PanelRow::Action; self.card_info.as_ref().map_or(1, |c| c.actions().len())],
            // the fields: their own keys (time_input) while the panel has the focus
            SetRow::SetTime => vec![PanelRow::Action],
            // "PC access by cable" (lume-link 4.2)
            SetRow::Usb => vec![PanelRow::Toggle],
            _ => Vec::new(),
        }
    }

    /// The line the focus lands on when the panel is entered: the chosen option of a list.
    fn panel_start(&self, row: SetRow) -> usize {
        match row {
            SetRow::Language => LANGUAGES.iter().position(|l| *l == self.settings.language).unwrap_or(0),
            SetRow::Theme => {
                let current = self.themes.chosen(&self.settings.theme).to_string();
                self.themes.list().iter().position(|t| *t == current).unwrap_or(0)
            }
            _ => 0,
        }
    }

    /// The console's address on the USB cable (lume-link 4.2), as usb-gadget computed it from the
    /// serial number; None while the USB service does not run (or without a USB controller).
    pub fn usb_address(&self) -> Option<String> {
        lume_core::usb::read_address(&self.usb_state_file).map(|a| a.to_string())
    }

    /// Games > "Full menu" (8.4): turning the full RetroArch menu on asks the vertical
    /// confirmation first (Turn on on top, Cancel below and focused); turning it off is applied
    /// at once, with no question (the way back to the safe state).
    fn toggle_advanced(&mut self) {
        if self.settings.advanced_mode {
            self.set_advanced(false);
        } else {
            self.system = Some(SystemMenu { focus: 0, confirm: Some(SysConfirm { kind: ConfirmKind::Advanced, focus: 1 }) });
        }
    }

    /// Saves the full RetroArch menu's switch on the card (the RetroArch frontend script reads it
    /// at the next game) and says so in a short toast; the focus stays on its line.
    fn set_advanced(&mut self, on: bool) {
        self.settings.advanced_mode = on;
        self.save_settings();
        lume_core::log::line("lume-ui", &format!("advanced mode {}", if on { "on" } else { "off" }));
        self.toast_key(if on { "adv_on_done" } else { "adv_off_done" });
    }

    /// Games > Open RetroArch (with the full menu on): the RetroArch menu without a game, through
    /// lume-run (exit 65); the launcher comes back to the Settings after it.
    fn open_retroarch_menu(&mut self) {
        let Some(r) = self.runners.get(lume_core::catalog::LIBRETRO_RUNNER) else {
            lume_core::log::line("lume-ui", "runner retroarch missing");
            return;
        };
        match launch::retroarch_menu(r).write(&self.runtime, true) {
            Ok(()) => self.exit = Some(Exit::RetroArch),
            Err(e) => lume_core::log::line("lume-ui", &format!("launch file not written: {e}")),
        }
    }

    /// At the launcher start: RetroArch's `user_language` follows the launcher language
    /// (launcher-adjustments 9.1); rewritten, with one log line, only when it differs.
    pub fn reconcile_language(&self) {
        lume_core::settings::reconcile_and_log("lume-ui", &self.ra_cfg, &self.settings.language);
    }

    /// Picks option `i` of a choice list (language, theme).
    fn choose(&mut self, row: SetRow, i: usize) {
        match row {
            SetRow::Language => {
                let Some(next) = LANGUAGES.get(i) else { return };
                if self.settings.language == *next {
                    return;
                }
                self.settings.language = (*next).into();
                self.texts = Texts::load(&self.share.join("i18n"), next);
                self.save_settings();
                if let Err(e) = crate::system::set_retroarch_language(&self.ra_cfg, lume_core::settings::retroarch_language(next)) {
                    lume_core::log::line("lume-ui", &format!("RetroArch language not saved: {e}"));
                }
            }
            SetRow::Theme => {
                let list = self.themes.list();
                let Some(id) = list.get(i) else { return };
                if *id != self.themes.chosen(&self.settings.theme) {
                    self.settings.theme = id.clone();
                    self.apply_theme();
                    self.save_settings();
                }
            }
            _ => {}
        }
    }

    /// ◀▶ on a level or on/off line: the level in steps of 5, or the value switched.
    fn adjust(&mut self, row: SetRow, dir: i32) {
        match row {
            SetRow::Display => {
                // line 0 the battery's percent, line 1 "Show clock" (15.6)
                if self.panel_focus == Some(1) {
                    self.settings.show_clock = !self.settings.show_clock;
                } else {
                    self.settings.battery_percent = !self.settings.battery_percent;
                }
                self.save_settings();
            }
            SetRow::Wifi => self.toggle_ssh(),
            SetRow::Games => self.toggle_advanced(),
            // lume-link 4.2: at once, no confirmation (approved prototype); usb-gadget follows the
            // file within a round, rebuilding the gadget (the PC sees the cable go and come back)
            SetRow::Usb => {
                self.settings.usb_ssh = !self.settings.usb_ssh;
                self.save_settings();
                lume_core::log::line("lume-ui", &format!("usb option: PC access by cable {}", if self.settings.usb_ssh { "on" } else { "off" }));
            }
            SetRow::Energy => self.energy_adjust(self.panel_focus.unwrap_or(0), dir),
            SetRow::Volume | SetRow::Brightness => {
                let key = if row == SetRow::Volume { "volume" } else { "brightness" };
                let cur = self.level.get(key).copied().unwrap_or(50) as i32;
                // the volume moves on the 5% grid of the volume keys (device-fixes 7.2)
                let v = if row == SetRow::Volume {
                    crate::volume::step(cur, dir > 0) as u8
                } else {
                    (cur + dir * 5).clamp(5, 100) as u8
                };
                self.level.insert(key, v);
                if row == SetRow::Volume {
                    self.sys.set_volume(v);
                } else {
                    // the user's choice is saved on the card (lume-input applies it at boot)
                    self.sys.set_brightness(v);
                    self.sys.save_brightness();
                }
            }
            _ => {}
        }
    }

    /// SSH over Wi-Fi on or off (D18), saved: lume-ssh-wifi (root) is woken at once by the
    /// `wake` request (lume-integration 3.3; its loop sleeps a minute between looks).
    fn toggle_ssh(&mut self) {
        self.settings.ssh_wifi = !self.settings.ssh_wifi;
        self.save_settings();
        wake_ssh_wifi();
    }

    /// SSH over Wi-Fi as the panel shows it (D18): None when off; else the command to type
    /// on the PC (or "Disconnected" without Wi-Fi).
    pub fn ssh_state(&self) -> Option<String> {
        if !self.settings.ssh_wifi {
            return None;
        }
        Some(match self.sys.wifi_address() {
            Some(a) => format!("ssh console@{a}"),
            None => self.tr("disconnected"),
        })
    }

    /// The SSH code (the password of "console") on the card; lume-ssh-wifi makes one when the
    /// option is turned on, and it stays until the user asks for a new one.
    pub fn ssh_code(&self) -> Option<String> {
        let text = std::fs::read_to_string(self.ssh_code_path()).ok()?;
        let code = text.lines().next()?.trim().to_string();
        is_ssh_code(&code).then_some(code)
    }

    fn ssh_code_path(&self) -> PathBuf {
        self.dirs.storage.join("system/ssh/wifi-code")
    }

    /// "Generate a new code": a fresh code on the card; the root service applies it as the
    /// password at once (woken by the `wake` request), and the old one stops working.
    fn new_ssh_code(&mut self) {
        let Some(code) = random_ssh_code() else { return };
        let path = self.ssh_code_path();
        if let Err(e) = lume_core::atomic::write(&path, format!("{code}\n").as_bytes()) {
            lume_core::log::line("lume-ui", &format!("ssh code not saved: {e}"));
            return;
        }
        wake_ssh_wifi();
    }

    /// Two focus levels (D14). On the list: ▲▼ change the item (wrapping), A or ▶ enter its
    /// panel, ◀▶ change nothing, B goes back to the screen the Settings were opened from
    /// (the Dock when opened from there). In the panel: ▲▼ change the line (wrapping), ◀▶ change the value, A runs
    /// the line, B goes back to the same item of the list.
    fn settings_input(&mut self, a: Action, _repeat: bool) {
        let rows = self.keep_settings_focus();
        let row = rows[self.settings_focus];
        let lines = self.panel_rows(row);
        let dir = if a == Action::Left { -1 } else { 1 };
        if row == SetRow::SetTime && self.panel_focus.is_some() {
            self.time_input(a);
            return;
        }
        if row == SetRow::Bluetooth && self.panel_focus.is_some() {
            self.bt_input(a);
            return;
        }
        if row == SetRow::About && self.panel_focus.is_some() {
            self.about_input(a);
            return;
        }
        // the Wi-Fi panel: its lines, sheets and keyboard (6.3)
        if row == SetRow::Wifi && self.panel_focus.is_some() {
            self.wifi_input(a);
            return;
        }
        if self.on_colors(row) {
            self.colors_input(a);
            return;
        }
        if let Some(pf) = self.panel_focus {
            if lines.is_empty() {
                self.panel_focus = None;
                return;
            }
            let n = lines.len();
            let pf = pf.min(n - 1);
            match a {
                Action::B => self.panel_focus = None,
                Action::Up => self.panel_focus = Some((pf + n - 1) % n),
                Action::Down => self.panel_focus = Some((pf + 1) % n),
                Action::Left | Action::Right => match lines[pf] {
                    // the neighbor option is picked and the focus goes with it
                    PanelRow::Choice(_) => {
                        let i = (pf as i32 + dir).rem_euclid(n as i32) as usize;
                        self.choose(row, i);
                        self.panel_focus = Some(i);
                    }
                    PanelRow::Level | PanelRow::Toggle => self.adjust(row, dir),
                    PanelRow::Action if row == SetRow::Display && dir > 0 => self.open_colors(),
                    PanelRow::Action => {}
                },
                Action::A => match lines[pf] {
                    PanelRow::Choice(i) => self.choose(row, i),
                    PanelRow::Toggle => self.adjust(row, 1),
                    PanelRow::Action if row == SetRow::Card => self.card_action(pf),
                    PanelRow::Action if row == SetRow::Display => self.open_colors(),
                    PanelRow::Action if row == SetRow::Games && pf == 2 => self.open_retroarch_menu(),
                    PanelRow::Action => {
                        // Games: Update lists
                        self.updating = Some((0, 0));
                        self.start_update = true;
                    }
                    PanelRow::Level => {}
                },
                _ => {}
            }
            return;
        }
        match a {
            Action::B => self.leave_settings(),
            // the list wraps: down on the last item goes to the first, up on the first to the last
            Action::Up => {
                self.settings_focus = (self.settings_focus + rows.len() - 1) % rows.len();
                self.settings_row = Some(rows[self.settings_focus]);
            }
            Action::Down => {
                self.settings_focus = (self.settings_focus + 1) % rows.len();
                self.settings_row = Some(rows[self.settings_focus]);
            }
            Action::A | Action::Right if !lines.is_empty() => {
                self.panel_focus = Some(self.panel_start(row));
                self.colors = None;
                if row == SetRow::SetTime {
                    self.time_edit = Some(TimeEdit::at(now_epoch()));
                }
                if row == SetRow::About {
                    self.packages = Some(PackageList::default());
                }
                if row == SetRow::Bluetooth {
                    self.bt_open();
                }
                if row == SetRow::Wifi {
                    self.wifi_open();
                }
            }
            _ => {}
        }
    }

    /// The keys of "Set the time" (3.1): ▲▼ change the focused field, ◀▶ move between the
    /// fields (wrapping), L1/R1 jump, A asks the vertical confirmation, B leaves the fields.
    fn time_input(&mut self, a: Action) {
        let Some(mut t) = self.time_edit else {
            self.panel_focus = None;
            return;
        };
        match a {
            Action::B => {
                self.time_edit = None;
                self.panel_focus = None;
                return;
            }
            Action::Up => t.change(1),
            Action::Down => t.change(-1),
            Action::R1 => t.change(t.jump()),
            Action::L1 => t.change(-t.jump()),
            Action::Left => t.field = (t.field + 4) % 5,
            Action::Right => t.field = (t.field + 1) % 5,
            Action::A => self.system = Some(SystemMenu { focus: 0, confirm: Some(SysConfirm { kind: ConfirmKind::SetTime, focus: 1 }) }),
            _ => {}
        }
        self.time_edit = Some(t);
    }

    /// "Set" confirmed: the request to the clock service (lume-clock set <epoch> manual); the
    /// answer comes in its state, read on the ticks.
    fn request_time(&mut self) {
        let Some(epoch) = self.time_edit.and_then(|t| t.epoch()) else { return };
        match lume_core::clock::request_at(&self.clock_run, epoch) {
            Ok(()) => {
                self.time_asked = Some((Instant::now(), epoch));
                self.time_edit = None;
                self.panel_focus = None;
            }
            Err(e) => {
                lume_core::log::line("lume-ui", &format!("time request not written: {e}"));
                self.toast_key("time_fail");
            }
        }
    }

    /// The answer to "Set the time" (each tick while one waits): true when it came.
    fn poll_time(&mut self, now: Instant) -> bool {
        let Some((asked, epoch)) = self.time_asked else { return false };
        match lume_core::clock::read_status_at(&self.clock_run, epoch) {
            Some(lume_core::clock::Status::Ok(_)) => {
                self.time_asked = None;
                self.clock_mark = self.clock_was_set();
                self.start_live = true;
                self.toast_key("time_done");
                true
            }
            Some(lume_core::clock::Status::Fail(why)) => {
                lume_core::log::line("lume-ui", &format!("time not set: {why}"));
                self.time_asked = None;
                self.toast_key("time_fail");
                true
            }
            None if now.duration_since(asked) >= TIME_ANSWER => {
                lume_core::log::line("lume-ui", "time not set: no answer from the clock service");
                self.time_asked = None;
                self.toast_key("time_fail");
                true
            }
            None => false,
        }
    }

    /// The clock's text, or None when it is off or the time was never set by a real source.
    pub fn clock_text(&self) -> Option<String> {
        if !self.settings.show_clock || !self.clock_mark {
            return None;
        }
        Some(self.clock_fixed.clone().unwrap_or_else(|| {
            let tm = local_tm(now_epoch());
            format!("{:02}:{:02}", tm.tm_hour, tm.tm_min)
        }))
    }

    /// The clock centered at the top (19.2 px bold, `fg`, its top at 1 em: the battery's
    /// line), position C of 3.1 (the user's choice, 2026-12-02, in place of B). Returns where
    /// the left part of the header must end with the clock on screen: 1 em before it (measured
    /// 2026-12-02 at 640x480: 251 px from the title's start, "Game Boy Advance" is 244 px in
    /// Roboto Bold 28 px and fits whole; a wider name ends in "…"); None without a clock (the
    /// header keeps its own limits).
    fn draw_clock(&self, c: &mut dyn Canvas, w: i32) -> Option<i32> {
        let em = w as f32 / 40.0;
        let Some(t) = self.clock_text() else {
            *self.clock_drawn.borrow_mut() = None;
            return None;
        };
        // the one header style (2026-12-02): medium, as the battery's percent and the titles
        let px = self.theme.num("status_px") as f32 * em;
        let tw = c.text_width_medium(&t, px);
        let x = w / 2 - tw / 2;
        c.text_medium(&t, x, em.round() as i32, px, self.theme.color("fg"), Align::Left, tw + 1);
        *self.clock_drawn.borrow_mut() = Some(t);
        Some(x - em.round() as i32)
    }

    /// Frees the textures the cache let go (call with the canvas before drawing).
    pub fn free_textures(&mut self, c: &mut dyn Canvas) {
        for t in self.free_list.drain(..) {
            c.free_texture(t);
        }
    }

    // ---- drawing ----

    pub fn draw(&mut self, c: &mut dyn Canvas) {
        self.free_textures(c);
        self.covers_until = Instant::now() + crate::covers::FRAME_WAIT;
        if self.screen == Screen::Settings {
            self.keep_settings_focus();
        }
        // a loading screen covers everything (launcher-adjustments 5.3)
        if let Some((screen, lines, game)) = self.loading_screen() {
            let cover = game.and_then(|g| self.texture(c, g));
            let th = self.theme.clone();
            c.clear(th.color("bg"));
            let phase = self.indet_phase.unwrap_or_else(|| lume_core::loading::indet_phase(self.task_since.elapsed()));
            crate::loading::draw(c, &th, &screen, &lines, &self.settings.language, phase, cover);
            c.present();
            self.loading_drawn.set(Some(self.fill_mille(&lines)));
            if let Some((_, full)) = &mut self.ending {
                *full |= lines.fill == Some(1.0);
            }
            return;
        }
        let (w, h) = c.size();
        let th = self.theme.clone();
        c.clear(th.color("bg"));
        c.fill(Rect::new(0, 0, w, h), 0, th.color("bg"));
        // (the search is drawn by the grid itself: bar on top, keyboard below, tiles between)
        match self.screen {
            Screen::Dock => self.draw_dock(c, w, h),
            Screen::Grid => self.draw_grid(c, w, h),
            Screen::Shots => self.draw_shots(c, w, h),
            Screen::Storage => self.draw_storage(c, w, h),
            // the Wi-Fi password keyboard takes the whole screen (6.3)
            Screen::Settings if self.wifi_kb().is_some() => self.draw_wifi_keyboard(c, w, h),
            Screen::Settings => {
                self.draw_settings(c, w, h);
                // a sheet of the Wi-Fi panel over it, the battery undimmed in its spot
                if self.wifi_sheet().is_some() {
                    self.draw_wifi_sheet(c, w, h);
                    let dimmed = th.color("bg").under(th.color("overlay"));
                    self.draw_status_battery_on(c, w, dimmed);
                }
            }
        }
        // the Photos' textures live only on their screen (21.2)
        if self.screen != Screen::Shots {
            self.shots_free(c);
        }
        if self.colors.is_none() {
            self.colors_free(c);
        }
        // the save state pictures live only while their list is open
        if !matches!(self.overlay, Some(Overlay::Slots(_))) {
            self.free_slot_pictures(c, &[]);
            if let Some((_, Some((t, _)))) = self.slot_pic.take() {
                c.free_texture(t);
            }
        }
        if let Some(ov) = &self.overlay {
            let ov = match ov {
                Overlay::Menu { sys, game, focus, sub } => Overlay::Menu { sys: *sys, game: *game, focus: *focus, sub: *sub },
                Overlay::Slots(list) => Overlay::Slots(list.clone()),
                Overlay::Copies { game, focus, ask } => Overlay::Copies { game: *game, focus: *focus, ask: *ask },
                Overlay::Keyboard { focus } => Overlay::Keyboard { focus: *focus },
                Overlay::Bios(sheet) => Overlay::Bios(sheet.clone()),
                Overlay::Clock(sheet) => Overlay::Clock(sheet.clone()),
                Overlay::Pads(panel) => Overlay::Pads(panel.clone()),
            };
            self.draw_overlay(c, &ov, w, h);
            // the battery stays in its spot and undimmed over the menus (the search draws it
            // itself, next to its bar); inside its stroke, the dimmed background
            if !matches!(ov, Overlay::Keyboard { .. }) {
                let dimmed = th.color("bg").under(th.color("overlay"));
                self.draw_status_battery_on(c, w, dimmed);
            }
        }
        // an invitation's sheet (lume-link 5.2): over the screens and sheets, the battery
        // undimmed in its spot as over the other sheets
        if self.link_sheet.is_some() {
            self.draw_link(c, w, h);
            let dimmed = th.color("bg").under(th.color("overlay"));
            let dimmed = if self.overlay.as_ref().is_some_and(|o| !matches!(o, Overlay::Keyboard { .. })) { dimmed.under(th.color("overlay")) } else { dimmed };
            self.draw_status_battery_on(c, w, dimmed);
        }
        // the system menu: above every screen and sheet, under the short notices
        if let Some(m) = self.system {
            self.draw_system(c, &m, w, h);
            let dimmed = th.color("bg").under(th.color("overlay"));
            let dimmed = if self.overlay.as_ref().is_some_and(|o| !matches!(o, Overlay::Keyboard { .. })) { dimmed.under(th.color("overlay")) } else { dimmed };
            self.draw_status_battery_on(c, w, dimmed);
        }
        if let Some(rows) = self.hold_hint.clone() {
            self.draw_hold_hint(c, &rows, w, h);
        }
        if let Some((text, _)) = &self.toast {
            let px = (th.em("label_px", w) as f32) * 0.9;
            // one line as always. Card 2's notices, and any that takes more lines, end where the
            // prototype has them (design-das-telas.md, second-card: y 413 of 480), over the hints
            let lines = slot2::wrap_paths(c, text, px, w - 56);
            let tw = lines.iter().map(|l| c.text_width(l, px)).max().unwrap_or(0).min(w - 32) + 32;
            let step = (px * 1.25).round() as i32;
            let more = step * (lines.len() as i32 - 1).max(0);
            let raised = lines.len() > 1 || self.card2_notice.as_ref() == Some(text);
            let rh = px as i32 * 2 + more;
            let top = if raised { h * 413 / 480 - rh } else { h - (px as i32) * 3 };
            let r = Rect::new((w - tw) / 2, top, tw, rh);
            c.fill(r, px as i32, th.color("toast_bg"));
            for (i, l) in lines.iter().enumerate() {
                c.text(l, w / 2, r.y + px as i32 / 2 + i as i32 * step, px, th.color("toast_fg"), Align::Center, tw - 24);
            }
        }
        // (the game lists being rebuilt: the long-task screen above, launcher-adjustments 5.3)
        if let Some((v, _)) = self.volume_bar.filter(|_| self.screen != Screen::Settings) {
            self.draw_volume_bar(c, w, h, v);
        }
        if let Some((v, _)) = self.brightness_bar.filter(|_| self.screen != Screen::Settings) {
            self.draw_edge_level(c, w, h, v, Edge::Left);
        }
        c.present();
    }

    /// The volume bar (user's choice, 2026-11-15): the whole right edge of the screen as a
    /// line, filled from the bottom with the accent; at 100% the line runs the full height.
    /// No number. A brightness shortcut, when it exists, is the same line on the left edge.
    fn draw_volume_bar(&self, c: &mut dyn Canvas, w: i32, h: i32, v: u8) {
        self.draw_edge_level(c, w, h, v, Edge::Right);
    }

    /// The width of an edge level line (5 px at 640x480).
    fn edge_w(w: i32) -> i32 {
        ((w as f32 / 40.0) * 0.3125).round().max(3.0) as i32
    }

    /// A level as a line along one edge of the screen: a faint track (the muted color at
    /// 30%) the full height, filled from the bottom: the volume on the right in the accent,
    /// the brightness on the left in `brightness_bar` (white, user's choice, 2026-11-15).
    /// The brightness of a board with a risk zone (launcher-adjustments 2.4, variation A):
    /// from the zone up the track is `caution` at 40% and the fill `caution`.
    fn draw_edge_level(&self, c: &mut dyn Canvas, w: i32, h: i32, v: u8, edge: Edge) {
        let th = &self.theme;
        let lw = Self::edge_w(w);
        let (x, fill) = match edge {
            Edge::Right => (w - lw, th.color("accent")),
            Edge::Left => (0, th.color("brightness_bar")),
        };
        let mut track = th.color("muted");
        track.a = 77;
        let filled = h * v.min(100) as i32 / 100;
        // the zone's height from the bottom; without one, above the top
        let zone = self.sys.brightness_zone().filter(|_| edge == Edge::Left).map(|z| h * z.edge.min(100) as i32 / 100);
        let below = zone.unwrap_or(h);
        if below > 0 {
            c.fill(Rect::new(x, h - below, lw, below), 0, track);
        }
        if filled.min(below) > 0 {
            c.fill(Rect::new(x, h - filled.min(below), lw, filled.min(below)), 0, fill);
        }
        if let Some(z) = zone.filter(|z| *z < h) {
            let risk = th.color("caution");
            c.fill(Rect::new(x, 0, lw, h - z), 0, Color { a: 102, ..risk });
            if filled > z {
                c.fill(Rect::new(x, h - filled, lw, filled - z), 0, risk);
            }
        }
    }

    /// The status bar's battery, in one place on every screen (user's choice, 2026-11-15:
    /// the prototype moved it per screen): the percent, the icon, then Wi-Fi and Bluetooth,
    /// ending 1 em from the right edge (the tiles' edge, 2026-12-02) with the text's top at
    /// 1 em, `status_px`, medium. Returns where it starts.
    fn draw_status_battery(&mut self, c: &mut dyn Canvas, w: i32) -> i32 {
        self.draw_status_battery_on(c, w, self.theme.color("bg"))
    }

    /// The same battery over a background other than `bg` (the dimmed screen under a menu):
    /// `under` is the color inside the icon's stroke.
    fn draw_status_battery_on(&mut self, c: &mut dyn Canvas, w: i32, under: crate::canvas::Color) -> i32 {
        let em = w as f32 / 40.0;
        let px = self.theme.num("status_px") as f32 * em;
        // the right end at 1 em, the tiles' right edge (the user, 2026-12-02: was 1.75 em)
        let (mut right, y) = (w - em.round() as i32, em.round() as i32);
        // Wi-Fi and Bluetooth, when connected, at the right end, right of the battery (the user,
        // 2026-12-02: they were left of it), in the text color: 0.9 of the text tall and
        // centered on its line, 0.5 of the text between them and 0.8 before the battery
        let (wifi, bt) = self.network;
        let ih = (px * 0.9).round() as i32;
        let iy = y + ((px * 1.1 - ih as f32) / 2.0).round() as i32;
        let fg = self.theme.color("fg");
        let mut drawn = false;
        for (on, key) in [(bt, "@bt"), (wifi, "@wifi")] {
            if !on {
                continue;
            }
            if let Some((t, size)) = self.symbol(c, key) {
                let iw = (ih as f32 * size.w as f32 / size.h as f32).round() as i32;
                if drawn {
                    right -= (px * 0.5).round() as i32;
                }
                right -= iw;
                c.draw_mask(t, Rect::new(right, iy, iw, ih), fg);
                drawn = true;
            }
        }
        if drawn && self.battery.is_some() {
            right -= (px * 0.8).round() as i32;
        }
        self.draw_battery(c, right, y, px, under)
    }

    /// The battery right-aligned at `right` with the text top at `y`, as the prototype: its
    /// SVG icon (a 30x14 box: body 25x12 at (1, 1) with a 1.6 stroke and 2.5 corners, a 2x5
    /// terminal at (27, 4.5), the level in a 20x7 bar at (3.5, 3.5)), all in the text color,
    /// 0.95 of the text tall and centered on its line, 0.35 of the text before the percent
    /// (medium). One color; the charge mark (a bolt) only while charging. Edges are rounded,
    /// not sizes, so the stroke stays even. Returns the x where it starts.
    fn draw_battery(&mut self, c: &mut dyn Canvas, right: i32, y: i32, px: f32, under: crate::canvas::Color) -> i32 {
        let Some((level, charging)) = self.battery else { return right };
        let th = &self.theme;
        let fg = th.color("fg");
        let s = px * 0.95 / 14.0; // icon units to pixels
        // the icon ends at `right`; the percent (Settings > Display) left of it (the user,
        // 2026-12-02: it was on the right of the icon)
        let x0 = right as f32 - 29.0 * s;
        let mut start = x0.round() as i32;
        if self.settings.battery_percent {
            let label = format!("{level}%");
            let tw = c.text_width_medium(&label, px);
            start = (x0 - px * 0.35).round() as i32 - tw;
            c.text_medium(&label, start, y, px, fg, Align::Left, tw + 1);
        }
        let y0 = y as f32 + (px * 1.1 - 14.0 * s) / 2.0;
        // a rect from icon units (left, top, right, bottom), its edges rounded
        let rect = |l: f32, t: f32, r: f32, b: f32| {
            let (l, t, r, b) = ((x0 + l * s).round() as i32, (y0 + t * s).round() as i32, (x0 + r * s).round() as i32, (y0 + b * s).round() as i32);
            Rect::new(l, t, (r - l).max(1), (b - t).max(1))
        };
        let rad = |v: f32| (v * s).round() as i32;
        // the stroke: the outer edge, then the inside cut back to the background
        c.fill(rect(0.2, 0.2, 26.8, 13.8), rad(3.3), fg);
        c.fill(rect(1.8, 1.8, 25.2, 12.2), rad(1.7), under);
        c.fill(rect(27.0, 4.5, 29.0, 9.5), rad(1.0), fg);
        let fill = 20.0 * level.min(100) as f32 / 100.0;
        if fill > 0.0 {
            c.fill(rect(3.5, 3.5, 3.5 + fill, 10.5), rad(1.0), fg);
        }
        // charging: the bolt inside the body (the icon and the text keep their width), in the
        // text color with a halo in the background color so it shows on the full and the
        // empty part; "full" has no bolt
        if charging {
            use crate::glyphs::{BOLT_BOX as B, BOLT_HALO as H};
            let halo = rect(B.0 - H, B.1 - H, B.2 + H, B.3 + H);
            let mark = rect(B.0, B.1, B.2, B.3);
            if let Some((t, _)) = self.symbol(c, "@bolt_halo") {
                c.draw_mask(t, halo, under);
            }
            if let Some((t, _)) = self.symbol(c, "@bolt") {
                c.draw_mask(t, mark, fg);
            }
        }
        start
    }

    fn label(&self, item: DockItem) -> (String, String) {
        match item {
            DockItem::Favorites => (self.tr("favorites"), self.tr("dock_favorites")),
            DockItem::Recent => (self.tr("recent"), self.tr("dock_recent")),
            DockItem::Shots => (self.tr("shots"), self.tr("dock_shots")),
            DockItem::Storage => (self.tr("st_title"), self.tr("dock_storage")),
            DockItem::Settings => (self.tr("settings"), self.tr("dock_settings")),
            DockItem::System(s) => (self.lib.systems[s].name.clone(), self.lib.systems[s].abbr.clone()),
        }
    }

    /// The Dock, measured on the prototype at 640x480 (1 em = 16 px): icons `icon` em at
    /// rest, magnified by a gaussian (`mag_*`: 10.8, 8.13 and 5.09 em next to the focus,
    /// 4.32 em further), `dock_gap` em apart; each icon passes at `dock_origin` of its height
    /// through the line at `dock_top` of the screen (201.6 px), so a larger icon rises; the
    /// corner radius and the content grow with the icon (the abbreviation 0.28 of it, bold;
    /// a logo 78% x 56%; the star, gear and clock 0.42 each). The name (`dock_name_px`) 6.54 em under
    /// that line, its subtitle (`dock_sub_px`, muted) 2.62 em lower; the battery 1.08 em from
    /// the right edge at 0.51 em; the hints ◀▶ Navigate, A Select.
    fn draw_dock(&mut self, c: &mut dyn Canvas, w: i32, h: i32) {
        let th = &self.theme.clone();
        let n = self.dock.len() as i32;
        let em = w as f32 / 40.0;
        let base = th.num("icon") as f32 * em;
        let gap = th.num("dock_gap") as f32 * em;
        let line = h as f32 * th.num("dock_top") as f32;
        let origin = th.num("dock_origin") as f32;
        let (peak, low, spread) = (th.num("mag_peak") as f32, th.num("mag_base") as f32, th.num("mag_spread") as f32);
        // the prototype's Dock motion: cubic-bezier(.22, 1.25, .36, 1) over `anim_ms` (0.2 s),
        // a light spring that passes the mark a little and settles
        let shift = match self.anim {
            Some((t, from)) => {
                let k = (t.elapsed().as_secs_f32() * 1000.0 / th.num("anim_ms").max(1.0) as f32).min(1.0);
                from * (1.0 - cubic_bezier(0.22, 1.25, 0.36, 1.0, k))
            }
            None => 0.0,
        };
        let scale = |d: f32| low + (peak - low) * (-(d * d) / (2.0 * spread * spread)).exp();
        // items at offsets -k..k around the focus, wrapping (only the visible ones are drawn)
        let reach = DOCK_REACH;
        let mut items = Vec::new();
        for off in -reach..=reach {
            if n < 2 * reach + 1 && (off < -(n / 2) || off > (n - 1) / 2) {
                continue;
            }
            let idx = ((self.dock_focus as i32 + off).rem_euclid(n)) as usize;
            items.push((off as f32 + shift, idx));
        }
        // x of each item from the center: the sizes and gaps in between, step by step
        let mut placed: Vec<(f32, f32, usize)> = Vec::new();
        for (d, idx) in &items {
            let (mut x, mut at) = (0.0f32, 0.0f32);
            while at < d.abs() {
                let next = (at + 1.0).min(d.abs());
                x += ((scale(at) + scale(next)) / 2.0 * base + gap) * (next - at);
                at = next;
            }
            placed.push((if *d < 0.0 { -x } else { x }, scale(*d) * base, *idx));
        }
        // the focused (largest) icon is drawn last, over its neighbors
        placed.sort_by(|a, b| a.1.partial_cmp(&b.1).unwrap());
        // while the volume line shows on the right edge, the icons stop `dock_gap` before it
        // (user's request: the console on the right never touches the line)
        // (and the brightness line on the left the same way)
        let room = Self::edge_w(w) + gap.round() as i32;
        let (left_cut, right_cut) = (if self.brightness_bar.is_some() { room } else { 0 }, if self.volume_bar.is_some() { room } else { 0 });
        let volume_on = left_cut + right_cut > 0;
        if volume_on {
            c.set_clip(Some(Rect::new(left_cut, 0, w - left_cut - right_cut, h)));
        }
        for (x, size, idx) in placed {
            let left = w as f32 / 2.0 + x - size / 2.0;
            let top = line - size * origin;
            let r = Rect::new(left.round() as i32, top.round() as i32, size.round() as i32, size.round() as i32);
            if r.right() < 0 || r.x > w {
                continue;
            }
            let focused = idx == self.dock_focus;
            // a console uses its own colors from the theme (`[systems.<id>]`, D6), resolved one
            // key at a time; the launcher's items and themes without the table use the general ones
            let (bg_key, fg_key) = if focused { ("icon_sel_bg", "icon_sel_fg") } else { ("icon_bg", "icon_fg") };
            let (bg, fg) = match self.dock[idx] {
                DockItem::System(s) => {
                    let id = &self.lib.systems[s].id;
                    (th.system_color(id, bg_key), th.system_color(id, fg_key))
                }
                _ => (th.color(bg_key), th.color(fg_key)),
            };
            c.fill(r, (th.num("radius_icon") as f32 * em * size / base).round() as i32, bg);
            // the content of the icon: a card logo, a symbol of the launcher, or the abbreviation
            // the launcher's own symbols all the same size, the star's (user's request,
            // 2026-11-15: the prototype had the gear at 0.2 and the clock at 0.3)
            let (key, share, lift) = match self.dock[idx] {
                DockItem::System(s) => (self.lib.systems[s].id.clone(), 0.0, 0.0),
                DockItem::Favorites => ("@star".to_string(), DOCK_SYMBOL, 0.01),
                DockItem::Settings => ("@gear".to_string(), DOCK_SYMBOL, 0.0),
                DockItem::Recent => ("@clock".to_string(), DOCK_SYMBOL, 0.0),
                DockItem::Shots => ("@photo".to_string(), DOCK_SYMBOL, 0.0),
                DockItem::Storage => ("@card".to_string(), DOCK_SYMBOL, 0.0),
            };
            let icon = if share > 0.0 { self.symbol(c, &key).map(|(tex, size)| Logo { tex, size, color: false }) } else { self.icon(c, &key) };
            match icon {
                Some(Logo { tex: t, size: isz, .. }) if share > 0.0 => {
                    let d = (size * share).round() as i32;
                    let cy = r.y as f32 + r.h as f32 * (0.5 - lift);
                    c.draw_mask(t, Rect::new(r.x + (r.w - d) / 2, (cy - d as f32 / 2.0).round() as i32, d, d * isz.h / isz.w.max(1)), fg);
                }
                Some(Logo { tex: t, size: isz, color }) => {
                    // the logo fits 78% x 56% of the tile (prototype): a colored one with its
                    // own colors, a mask flat in the icon color
                    let (bw, bh) = (r.w as f64 * 0.78, r.h as f64 * 0.56);
                    let k = f64::min(bw / isz.w as f64, bh / isz.h as f64);
                    let (dw, dh) = ((isz.w as f64 * k) as i32, (isz.h as f64 * k) as i32);
                    let dst = Rect::new(r.x + (r.w - dw) / 2, r.y + (r.h - dh) / 2, dw, dh);
                    if color {
                        c.draw_texture(t, isz, dst);
                    } else {
                        c.draw_mask(t, dst, fg);
                    }
                }
                None => {
                    let (_, abbr) = self.label(self.dock[idx]);
                    let px = (size * 0.28).max(8.0);
                    c.text_bold(&abbr, r.x + r.w / 2, r.y + (r.h - px as i32) / 2, px, fg, Align::Center, r.w - 8);
                }
            }
        }
        if volume_on {
            c.set_clip(None);
        }
        // the focused item's name and what it holds
        let (name, _) = self.label(self.dock[self.dock_focus]);
        let name_px = th.num("dock_name_px") as f32 * em;
        let sub_px = th.num("dock_sub_px") as f32 * em;
        let name_y = (line + 6.544 * em).round() as i32;
        c.text(&name, w / 2, name_y, name_px, th.color("fg"), Align::Center, w - 2 * em as i32);
        let sub = match self.dock[self.dock_focus] {
            DockItem::System(s) => self.games_count(self.lib.systems[s].len()),
            DockItem::Favorites => self.games_count(self.lib.favorites().len()),
            DockItem::Recent => self.games_count(self.lib.recents(RECENT_MAX).len()),
            DockItem::Shots => self.shots_count(self.shots.list.len()),
            DockItem::Storage => self.tr("st_sub"),
            DockItem::Settings => self.tr("dock_settings_sub"),
        };
        c.text(&sub, w / 2, name_y + (2.62 * em).round() as i32, sub_px, th.color("muted"), Align::Center, w - 2 * em as i32);
        // status bar: the battery at the top right (regular weight here, as the prototype)
        self.draw_status_battery(c, w);
        // the clock centered at the top (3.1, position C)
        self.draw_clock(c, w);
        // the Fn button opens the system menu (D19): the third hint, after ◀▶ and A
        self.draw_hints(c, w, h, &[(NAV_LR, self.tr("hint_navigate")), ("A", self.tr("hint_select")), ("Fn", self.tr("hint_menu"))]);
    }

    /// A symbol of the launcher (`@star`, `@gear`, `@clock`) as a mask texture, made once.
    fn symbol(&mut self, c: &mut dyn Canvas, key: &str) -> Option<(TextureId, Rect)> {
        if let Some(i) = self.icons.get(key) {
            return *i;
        }
        const N: u32 = 128;
        let (w, h, alpha) = match key {
            "@star" => (N, N, crate::glyphs::star(N)),
            "@star_o" => (N, N, crate::glyphs::star_outline(N)),
            "@gear" => (N, N, crate::glyphs::gear(N)),
            "@check" => (N, N, crate::glyphs::check(N)),
            // the status bar's icons, drawn about 17 px tall: made at 3x, scaled down
            "@wifi" => crate::glyphs::wifi(56),
            "@bt" => crate::glyphs::bluetooth(56),
            // the charge mark and its halo (battery icon, drawn about 11 px tall)
            "@bolt" => crate::glyphs::bolt(48),
            "@bolt_halo" => crate::glyphs::bolt_halo(52),
            // the Bluetooth panel's device icons (7.3), about 20 px in the rows, 58 in a sheet
            "@bt_headset" => (N, N, crate::glyphs::bt_headset(N)),
            "@bt_controller" => (N, N, crate::glyphs::bt_controller(N)),
            "@bt_other" => (N, N, crate::glyphs::bt_other(N)),
            // the Photos item of the Dock (21.2)
            "@photo" => (N, N, crate::glyphs::photo(N)),
            // the Storage item (second-card 4.3)
            "@card" => (N, N, crate::glyphs::card(N)),
            _ => (N, N, crate::glyphs::clock(N)),
        };
        let made = c.texture_mask(w, h, &alpha).map(|t| (t, Rect::new(0, 0, w as i32, h as i32)));
        self.icons.insert(key.to_string(), made);
        made
    }

    /// The button hints, as the prototype at 640x480 (1 em = 16 px): a band of 2.4 em at the
    /// bottom, centered as a whole; each hint is a 1.48 em circle in the accent with its
    /// letter bold (0.85 of the text), 0.36 em, then the text (`hint_px`, muted); 1.44 em
    /// between hints.
    fn draw_hints(&self, c: &mut dyn Canvas, w: i32, h: i32, hints: &[(&str, String)]) {
        self.draw_hints_shifted(c, w, h, hints, 0);
    }

    /// The hints `dy` pixels off their band (the save state list keeps them inside its sheet).
    fn draw_hints_shifted(&self, c: &mut dyn Canvas, w: i32, h: i32, hints: &[(&str, String)], dy: i32) {
        self.draw_hints_colored(c, w, h, hints, dy, self.theme.color("muted"));
    }

    /// The hints with their texts in `text_color` (the Photos' full view: light over the black
    /// band of the picture, 21.2).
    fn draw_hints_colored(&self, c: &mut dyn Canvas, w: i32, h: i32, hints: &[(&str, String)], dy: i32, text_color: Color) {
        let ordered = order_hints(hints);
        let hints = ordered.as_slice();
        let h = h + dy;
        let th = &self.theme;
        let em = w as f32 / 40.0;
        let px = th.num("hint_px") as f32 * em;
        let d = (1.48 * em).round() as i32;
        let lpx = px * 0.85;
        let inner = (0.36 * em).round() as i32;
        let between = (1.44 * em).round() as i32;
        let chip_y = h - (1.9 * em).round() as i32;
        // the text line starts 1.97 em from the bottom (448.5 at 480, measured)
        let ty = h - (1.97 * em).round() as i32;
        // the arrows' chips are wider (◀▶ 2.45 em, ▲▼ 2.64 em) and tonal (`nav_bg`, `nav_fg`)
        let nav_lr = (2.45 * em).round() as i32;
        let nav_ud = (2.64 * em).round() as i32;
        // a word for a button ("Start", the password keyboard's): a pill as wide as the word
        let chip_w = |c: &mut dyn Canvas, btn: &str| match btn {
            "" => 0,
            NAV_LR => nav_lr,
            NAV_UD => nav_ud,
            b if b.chars().count() > 2 => (c.text_width_bold(b, lpx) as f32 + d as f32 * 0.8).round().max(d as f32) as i32,
            _ => d,
        };
        let widths: Vec<i32> = hints.iter().map(|(btn, text)| c.text_width(text, px) + if btn.is_empty() { 0 } else { chip_w(c, btn) + inner }).collect();
        // the left edge of each hint: all of them centered as one row, or, when the Fn hint is
        // in the bar, the Fn hint centered on the screen (over the Fn button of both consoles,
        // P-106, launcher-adjustments 13.1) with the first half of the others to its left and
        // the rest to its right, at the usual gap
        let mut xs = vec![0; hints.len()];
        match hints.iter().position(|(btn, _)| *btn == "Fn") {
            Some(f) => {
                xs[f] = w / 2 - widths[f] / 2;
                let others: Vec<usize> = (0..hints.len()).filter(|&i| i != f).collect();
                let (left, right) = others.split_at(others.len() / 2);
                let mut x = xs[f];
                for &i in left.iter().rev() {
                    x -= between + widths[i];
                    xs[i] = x;
                }
                let mut x = xs[f] + widths[f];
                for &i in right {
                    xs[i] = x + between;
                    x = xs[i] + widths[i];
                }
            }
            None => {
                let total = widths.iter().sum::<i32>() + between * (hints.len() as i32 - 1).max(0);
                let mut x = (w - total) / 2;
                for (i, hw) in widths.iter().enumerate() {
                    xs[i] = x;
                    x += hw + between;
                }
            }
        }
        for ((btn, text), &x) in hints.iter().zip(&xs) {
            let mut tx = x;
            if *btn == NAV_LR || *btn == NAV_UD {
                let nav_w = chip_w(c, btn);
                c.fill(Rect::new(x, chip_y, nav_w, d), d / 2, th.color("nav_bg"));
                let (cx, cy) = (x + nav_w / 2, chip_y + d / 2);
                // two separate triangles, tips out (as ◀▶ in the prototype's font)
                let (tw, tht) = ((d as f32 * 0.42).round() as i32, (d as f32 * 0.55).round() as i32);
                let sep = (d / 8).max(2);
                let fg = th.color("nav_fg");
                if *btn == NAV_LR {
                    triangle(c, cx - sep / 2 - tw / 2, cy, tw, tht, Dir::Left, fg);
                    triangle(c, cx + sep / 2 + tw / 2, cy, tw, tht, Dir::Right, fg);
                } else {
                    triangle(c, cx - sep / 2 - tht / 2, cy, tht, tw, Dir::Up, fg);
                    triangle(c, cx + sep / 2 + tht / 2, cy, tht, tw, Dir::Down, fg);
                }
                tx += nav_w + inner;
            } else if !btn.is_empty() {
                let cw = chip_w(c, btn);
                c.fill(Rect::new(x, chip_y, cw, d), d / 2, th.color("accent"));
                // centered by Roboto's line height (1.172 of the size), as the browser does
                c.text_bold(btn, x + cw / 2, chip_y + ((d as f32 - lpx * 1.172) / 2.0).round() as i32, lpx, th.color("accent_fg"), Align::Center, cw);
                tx += cw + inner;
            }
            let tw = c.text_width(text, px);
            c.text(text, tx, ty, px, text_color, Align::Left, tw + 1);
        }
    }

    fn list_title(&self, k: ListKind) -> String {
        match k {
            ListKind::Favorites => self.tr("favorites"),
            ListKind::Recent => self.tr("recent"),
            ListKind::System(s) => self.lib.systems[s].name.clone(),
        }
    }

    /// The game list, measured on the prototype at 640x480 (1 em = 16 px, w / 40):
    /// - header band 3.325 em: one header style (2026-12-02): the list name, the centered
    ///   clock and the battery in `status_px` medium on one line at 1 em, the name from 1 em
    ///   on the left, the battery ending 1 em from the right;
    /// - tiles from (1 em, 3.525 em), 0.7 em apart, down to 0.4 em above the name band; the
    ///   cover only, 0.4 em inside its tile; the focused tile 3% larger with a 0.2 em accent
    ///   outline 0.05 em away;
    /// - the focused game's name centered in a 2.106 em band (`list_name_px`) above the
    ///   counter's line;
    /// - the counter "n / N" in its own 1.4375 em line just above the hints band (2.394 em),
    ///   its right edge 1.2 em from the right (`status_px`, muted; launcher-adjustments 2.3,
    ///   approved 2026-12-01: x 620.8, line y 418.7 at 640x480).
    ///
    /// While searching (TV launcher style) the header band is the search bar, the keyboard
    /// sits above the hints, and the tiles that are left fill the space between, filtered as
    /// the user types.
    fn draw_grid(&mut self, c: &mut dyn Canvas, w: i32, h: i32) {
        let th = self.theme.clone();
        let Some(kind) = self.grid.as_ref().map(|g| g.kind) else { return };
        let kb = match &self.overlay {
            Some(Overlay::Keyboard { focus }) => Some(*focus),
            _ => None,
        };
        let em = w as f32 / 40.0;
        let e = |v: f32| (v * em).round() as i32;
        let status_px = th.num("status_px") as f32 * em;
        let name_px = th.num("list_name_px") as f32 * em;
        let hints_top = h - e(2.394);
        let kb_rect = kb.map(|_| self.keyboard_rect(w, hints_top));
        // the counter's line sits on the hints band (none while the keyboard is open: the
        // search bar shows the live count)
        let counter_h = if kb.is_some() { 0.0 } else { 1.4375 * em };
        let counter_top = hints_top as f32 - counter_h;
        let name_top = kb_rect.map_or(counter_top.round() as i32, |r| r.y) - e(2.106);
        let top = e(3.525);
        let bottom = name_top - e(0.4);
        let cols = th.num("cols").max(1.0) as i32;
        // positions in fractions of a pixel, rounded only when drawn: the prototype's 143.6 px
        // tiles 11.2 px apart would drift a pixel per column otherwise
        let gap = 0.7 * em;
        let tile_w = (w as f32 - 2.0 * em - (cols - 1) as f32 * gap) / cols as f32;
        let avail = (bottom - top) as f32;
        // a taller screen gets more rows (spec: layout independent of the resolution), each
        // tile at least as tall as wide (a box is portrait); the search keeps what fits
        let min_rows = if kb.is_some() { 1 } else { th.num("rows") as i32 };
        let rows = min_rows.max((avail / (tile_w + gap)) as i32).max(1);
        let tile_h = (avail - (rows - 1) as f32 * gap) / rows as f32;
        let cell = |col: i32, row: i32| {
            let (x0, y0) = (em + col as f32 * (tile_w + gap), top as f32 + row as f32 * (tile_h + gap));
            let (x, y) = (x0.round() as i32, y0.round() as i32);
            Rect::new(x, y, (x0 + tile_w).round() as i32 - x, (y0 + tile_h).round() as i32 - y)
        };
        self.cols = cols as usize;
        self.rows = rows as usize;
        self.scroll_to_focus();
        let title = self.list_title(kind);
        let g = self.grid.as_ref().unwrap();
        let (filter, items, focus, gtop) = (g.filter.clone(), g.items.clone(), g.focus, g.top);
        if kb.is_some() {
            self.draw_search_bar(c, w, &filter, items.len());
        } else {
            // header: the list name on the left, the battery right and, with a filter on, the
            // filter just left of the battery (the counter is in its line above the hints)
            let batt_x = self.draw_status_battery(c, w);
            // the clock centered (3.1, position C): the title ends before it
            let end = self.draw_clock(c, w);
            if !filter.is_empty() {
                let right = if batt_x < w - e(1.0) { batt_x - e(1.0) } else { w - e(1.0) };
                // (it stops before the clock's right side, mirroring the title)
                let mid = if end.is_some() { e(3.2) } else { e(1.0) };
                c.text_medium(&format!("“{filter}”"), right, e(1.0), status_px, th.color("accent"), Align::Right, right - w / 2 - mid);
            }
            // the one header style (the user, 2026-12-02: the console name, the clock and the
            // battery alike): `status_px` medium on the battery's line; the title at 1 em,
            // aligned with the tiles' left edge
            let end = end.unwrap_or(w / 2 - e(1.0));
            c.text_medium(&title, e(1.0), e(1.0), status_px, th.color("fg"), Align::Left, end - e(1.0));
            if !items.is_empty() {
                let count = format!("{} / {}", focus + 1, items.len());
                let cw = c.text_width_medium(&count, status_px);
                // the text's top in its line, centered by Roboto's line height (1.172 of the size)
                let ty = (counter_top + (counter_h - status_px * 1.172) / 2.0).round() as i32;
                c.text_medium(&count, w - e(1.2), ty, status_px, th.color("muted"), Align::Right, cw + 1);
            }
        }
        if items.is_empty() {
            let key = if !filter.is_empty() {
                "no_results"
            } else if kind == ListKind::Favorites {
                "no_favorites"
            } else {
                "no_recent"
            };
            c.text(&self.tr(key), w / 2, (top + bottom) / 2 - status_px as i32 / 2, status_px, th.color("muted"), Align::Center, w - 2 * e(1.0));
        }
        let first = gtop * cols as usize;
        let radius = th.em("radius_tile", w);
        let pad = 0.4 * em;
        for (k, r) in items.iter().enumerate().skip(first).take((cols * rows) as usize) {
            let pos = (k - first) as i32;
            let focused = k == focus && kb.is_none();
            let mut tile = cell(pos % cols, pos / cols);
            let mut pad_px = pad;
            if focused {
                // 3% larger around its center, then the outline 0.05 em away, 0.2 em wide
                let (cx, cy) = (tile.x as f32 + tile.w as f32 / 2.0, tile.y as f32 + tile.h as f32 / 2.0);
                let (sw, sh) = (tile_w * 1.03, tile_h * 1.03);
                tile = Rect::new((cx - sw / 2.0).round() as i32, (cy - sh / 2.0).round() as i32, sw.round() as i32, sh.round() as i32);
                pad_px *= 1.03;
                let (off, ring) = (e(0.05).max(1), e(0.2).max(2));
                c.fill(tile.inset(-(off + ring)), radius + off + ring, th.color("accent"));
                c.fill(tile.inset(-off), radius + off, th.color("bg"));
                c.fill(tile, radius, th.color("tile_bg_sel"));
            } else {
                c.fill(tile, radius, th.color("tile_bg"));
            }
            let art = tile.inset(pad_px.round() as i32);
            match self.texture(c, *r) {
                Some((t, src)) => {
                    // only the cover: it keeps its shape, centered in the tile
                    let k = f64::min(art.w as f64 / src.w as f64, art.h as f64 / src.h as f64);
                    let (dw, dh) = ((src.w as f64 * k) as i32, (src.h as f64 * k) as i32);
                    c.draw_texture(t, src, Rect::new(art.x + (art.w - dw) / 2, art.y + (art.h - dh) / 2, dw, dh));
                }
                None => {
                    // no cover: the generated box, with the name on it
                    let name = self.lib.name(*r).to_string();
                    c.fill(art, radius / 2, th.color("icon_bg"));
                    c.text(&name, art.x + art.w / 2, art.y + art.h / 2 - status_px as i32 / 2, status_px, th.color("icon_fg"), Align::Center, art.w - 8);
                }
            }
            if self.has_badge(*r) {
                c.fill(Rect::new(tile.right() - e(1.0), tile.y + e(0.5), e(0.6), e(0.6)), e(0.3), th.color("accent"));
            }
            if self.lib.is_favorite(*r) && kind != ListKind::Favorites {
                // favorite: a dot in the text color, top left (the options badge is top right)
                c.fill(Rect::new(tile.x + e(0.4), tile.y + e(0.5), e(0.6), e(0.6)), e(0.3), th.color("fg"));
            }
            if let Some(m) = self.lib.mark(*r) {
                // on both cards: which one, bottom right (second-card D6). Of the size of the text:
                // 0.35 from the tile's edges, 0.4 and 0.05 of padding, a line of 1.2
                let px = status_px * if focused { 1.03 } else { 1.0 };
                let tw = c.text_width_bold(m, px);
                let (bw, bh, off) = (tw as f32 + 0.8 * px, 1.3 * px, 0.35 * px);
                let tag = Rect::new((tile.right() as f32 - off - bw).round() as i32, (tile.bottom() as f32 - off - bh).round() as i32, bw.round() as i32, bh.round() as i32);
                c.fill(tag, th.em("radius_item", w).min(tag.h / 2), th.color("panel_bg_opaque"));
                c.text_bold(m, tag.x + (0.4 * px).round() as i32, tag.y + ((bh - px * 1.172) / 2.0).round() as i32, px, th.color("fg"), Align::Left, tw + 1);
            }
        }
        // the focused game's name, centered in its band above the hints (or the keyboard)
        if let Some(r) = items.get(focus) {
            let name = self.lib.name(*r).to_string();
            // the band's top padding is 0.15 of the font (prototype)
            let ny = name_top + (name_px * 0.15).round() as i32;
            match self.lib.mark(*r) {
                None => {
                    c.text_medium(&name, w / 2, ny, name_px, th.color("fg"), Align::Center, w - 2 * e(1.0));
                }
                // its card after it, the two centered in the band (its padding is 1 of the font)
                Some(m) => {
                    let look = Look { weight: Weight::Medium, px: name_px, name: th.color("fg"), mark: th.color("accent"), gap: name_px * lume_core::loading::SUFFIX_GAP };
                    marked::draw(c, &look, &name, m, w / 2, ny, Align::Center, w - 2 * name_px.round() as i32);
                }
            }
        }
        if let (Some(f), Some(r)) = (kb, kb_rect) {
            self.draw_keyboard(c, r, f, w);
            self.draw_hints(c, w, h, &[("A", self.tr("hint_select")), ("B", self.tr("hint_close"))]);
            return;
        }
        // the prototype's order: A, X, Y, B
        let mut hints = vec![("A", self.tr("hint_select")), ("X", self.tr("hint_search"))];
        if matches!(kind, ListKind::System(_)) {
            hints.push(("Y", self.tr("hint_options")));
        }
        hints.push(("B", self.tr("hint_back")));
        self.draw_hints(c, w, h, &hints);
    }

    /// The search keyboard's place: the full width, ending at the hints band.
    fn keyboard_rect(&self, w: i32, hints_top: i32) -> Rect {
        let em = w as f32 / 40.0;
        let (key_h, gap, pad) = ((1.6 * em).round() as i32, (0.25 * em).round() as i32, (0.5 * em).round() as i32);
        let rows = KEYS.len() as i32 + 1;
        let kh = rows * key_h + (rows - 1) * gap + 2 * pad;
        Rect::new(0, hints_top - kh, w, kh)
    }

    /// The search bar in the header band: the typed text with a cursor, the live count.
    fn draw_search_bar(&mut self, c: &mut dyn Canvas, w: i32, text: &str, count: usize) {
        let th = self.theme.clone();
        let em = w as f32 / 40.0;
        let e = |v: f32| (v * em).round() as i32;
        let field_px = th.num("list_name_px") as f32 * em;
        let status_px = th.num("status_px") as f32 * em;
        // the battery keeps its spot; the bar ends 1 em before it (the whole width without one)
        let batt_x = self.draw_status_battery(c, w);
        let right = if batt_x < w - e(1.0) { batt_x - e(1.0) } else { w - e(1.0) };
        // the clock centered (3.1, position C): the bar ends 1 em before it
        let right = self.draw_clock(c, w).unwrap_or(right);
        let field = Rect::new(e(1.0), e(0.5), right - e(1.0), e(2.4));
        c.fill(field, th.em("radius_item", w).min(field.h / 2), th.color("panel_bg_opaque"));
        let count_txt = self.games_count(count);
        let cw = c.text_width(&count_txt, status_px);
        c.text(&count_txt, field.right() - e(1.0), field.y + (field.h - status_px as i32) / 2, status_px, th.color("muted"), Align::Right, cw + 1);
        let room = field.w - e(3.0) - cw;
        // the end of a long text stays visible
        let mut shown: &str = text;
        while !shown.is_empty() && c.text_width(shown, field_px) > room {
            let next = shown.char_indices().nth(1).map_or(shown.len(), |(i, _)| i);
            shown = &shown[next..];
        }
        let tx = field.x + e(1.0);
        let ty = field.y + (field.h - field_px as i32) / 2;
        let tw = if shown.is_empty() { 0 } else { c.text(shown, tx, ty, field_px, th.color("fg"), Align::Left, room) };
        c.fill(Rect::new(tx + tw + 2, ty + 2, (field_px / 12.0).max(2.0) as i32, field_px as i32), 0, th.color("accent"));
    }

    /// The on-screen keyboard (QWERTY with numbers, then space, backspace, clear and OK) in
    /// `r`, on its own panel.
    fn draw_keyboard(&mut self, c: &mut dyn Canvas, r: Rect, focus: usize, w: i32) {
        let th = self.theme.clone();
        let em = w as f32 / 40.0;
        let e = |v: f32| (v * em).round() as i32;
        let (key_h, gap, pad) = (e(1.6), e(0.25), e(0.5));
        let px = th.num("status_px") as f32 * em;
        // the panel a step darker than the keys, in every theme
        c.fill(r, 0, th.color("tile_bg_opaque"));
        let key_w = (w - 2 * e(1.0) - 9 * gap) / 10;
        let (fr, fc) = (focus / 16, focus % 16);
        let radius = th.em("radius_item", w).min(key_h / 2);
        let key = |c: &mut dyn Canvas, k: Rect, label: &str, sel: bool| {
            c.fill(k, radius, th.color(if sel { "sel_bg" } else { "tile_bg_sel" }));
            c.text(label, k.x + k.w / 2, k.y + (k.h - px as i32) / 2, px, th.color(if sel { "sel_fg" } else { "fg" }), Align::Center, k.w - 4);
        };
        for (ri, row) in KEYS.iter().enumerate() {
            let n = row.chars().count() as i32;
            let x0 = (w - (n * key_w + (n - 1) * gap)) / 2;
            let y = r.y + pad + ri as i32 * (key_h + gap);
            for (ci, ch) in row.chars().enumerate() {
                key(c, Rect::new(x0 + ci as i32 * (key_w + gap), y, key_w, key_h), &ch.to_string(), ri == fr && ci == fc);
            }
        }
        // backspace has no label: the bundled font has no ⌫ (nor ←), so it is drawn
        let labels = [self.tr("key_space"), String::new(), self.tr("key_clear"), self.tr("key_done")];
        let widths: Vec<i32> = labels.iter().map(|l| (c.text_width(l, px) + key_w).max(key_w * 3 / 2)).collect();
        let total: i32 = widths.iter().sum::<i32>() + gap * (widths.len() as i32 - 1);
        let mut x = (w - total) / 2;
        let y = r.y + pad + KEYS.len() as i32 * (key_h + gap);
        for (ci, l) in labels.iter().enumerate() {
            let sel = fr == KEYS.len() && fc == ci;
            let k = Rect::new(x, y, widths[ci], key_h);
            key(c, k, l, sel);
            if ci == 1 {
                back_icon(c, k.x + k.w / 2, k.y + k.h / 2, (px * 0.8) as i32, th.color(if sel { "sel_fg" } else { "fg" }));
            }
            x += widths[ci] + gap;
        }
    }

    /// The texture of a cover and its image part, from the LRU (made from the mapped slot
    /// when missing).
    fn texture(&mut self, c: &mut dyn Canvas, r: GameRef) -> Option<(TextureId, Rect)> {
        if let Some(t) = self.thumbs.get(&r) {
            return Some(*t);
        }
        let s = self.cover_of(r, self.covers_until)?;
        let (tw, th) = (s.tile.w as i32, s.tile.h as i32);
        let (cw, ch) = (s.content.0.max(1) as i32, s.content.1.max(1) as i32);
        let src = Rect::new((tw - cw) / 2, (th - ch) / 2, cw, ch);
        let bytes = s.tile.pixel_bytes();
        let t = c.texture_rgb565(tw as u32, th as u32, &s.pixels)?;
        for (old, _) in self.thumbs.insert(r, (t, src), bytes) {
            c.free_texture(old);
        }
        Some((t, src))
    }

    pub fn thumb_bytes(&self) -> usize {
        self.thumbs.used()
    }

    /// A menu sheet as the prototype at 640x480 (1 em = 16 px): centered, 94% of the width
    /// up to 36 em, `panel_bg`, `radius_panel`, padding and gap 0.9 em; the cover (or the
    /// console's mark) in a 10 em column on the left (`tile_bg_opaque`, `radius_tile`, 0.4 em
    /// inside, the picture at most 16 em tall), as tall as the sheet; on the right, vertically
    /// centered, the title (1.75 em bold, line 1.15), the subtitle 2.1875 em lower (1.2 em,
    /// muted), and from 4.4075 em the rows, 2.45 em each: a pill when focused, the label
    /// 1.25 em at (1 em, 0.475 em), the value 1.0625 em ending 1 em from the right at 0.6 em
    /// (the sheet's own value in the accent, bold; the others at 85%); a disabled row at 40%.
    ///
    /// The sheet of a game on both cards has its card after the name, in the accent color, a
    /// space after it; a long name is cut before it (second-card D6).
    #[allow(clippy::too_many_arguments)]
    fn draw_sheet(&mut self, c: &mut dyn Canvas, w: i32, h: i32, cover: Cover, title: &str, sub: &str, rows: &[SheetRow], focus: usize) {
        let th = self.theme.clone();
        let em = w as f32 / 40.0;
        let ef = |v: f32| v * em;
        let r_ = |x: f32, y: f32, rw: f32, rh: f32| Rect::new(x.round() as i32, y.round() as i32, (x + rw).round() as i32 - x.round() as i32, (y + rh).round() as i32 - y.round() as i32);
        c.fill(Rect::new(0, 0, w, h), 0, th.color("overlay"));
        let narrow = matches!(cover, Cover::Narrow);
        let (pad, row_h) = (ef(0.9), ef(2.45));
        // the narrow sheet (system menu): 16.2 em at least (259.6 px at 640, measured on the
        // prototype), more when a text needs it, 20 em at most; no subtitle, so the rows start
        // 2.1875 em under the title
        let (sw, mut head) = if narrow {
            let widest = rows.iter().map(|r| c.text_width(&r.label, ef(1.25)) + 2 * ef(1.0).round() as i32).max().unwrap_or(0).max(c.text_width_bold(title, ef(1.75)));
            ((widest as f32 + 2.0 * pad).max(ef(16.225)).min(ef(20.0)), ef(2.1875))
        } else {
            ((w as f32 * 0.94).min(ef(36.0)), ef(4.4075))
        };
        let sx = (w as f32 - sw) / 2.0;
        let cover_w = ef(10.0);
        // the confirmations (no cover): a subtitle wider than the sheet goes on more lines, three
        // at most (the prototype's line of 1.4: "Install on card 2" says what it erases,
        // launcher-adjustments 20.1); each line more moves the rows down
        let text_w = sw - 2.0 * pad;
        let sub_lines: Vec<String> = if !matches!(cover, Cover::Ask) || c.text_width(sub, ef(1.2)) <= text_w as i32 { vec![sub.to_string()] } else { wrap(c, sub, ef(1.2), text_w as i32).into_iter().take(3).collect() };
        head += sub_lines.len().saturating_sub(1) as f32 * ef(1.2) * 1.4;
        let body_h = head + rows.len() as f32 * row_h;
        let cpad = ef(0.4);
        // the cover's picture: a game's cover, or a console's logo of the card theme
        let mut console_color = false;
        let pic = match cover {
            Cover::Game(g) => self.texture(c, g),
            Cover::Console(s) => {
                let id = self.lib.systems[s].id.clone();
                self.icon(c, &id).map(|l| {
                    console_color = l.color;
                    (l.tex, l.size)
                })
            }
            Cover::None | Cover::Ask | Cover::Narrow => None,
        };
        // a game's cover sets its own height: fit to the column's width, at most 16 em
        let pic_h = match (cover, pic) {
            (Cover::Game(_), Some((_, src))) => ((cover_w - 2.0 * cpad) * src.h as f32 / src.w.max(1) as f32).min(ef(16.0)),
            _ => 0.0,
        };
        // the sheet keeps clear of the status bar and of the hints
        let inner_h = body_h.max(pic_h + 2.0 * cpad).min(h as f32 - ef(6.0) - 2.0 * pad);
        let sh = inner_h + 2.0 * pad;
        let sy = (h as f32 - sh) / 2.0;
        let panel_bg = th.color("panel_bg");
        c.fill(r_(sx, sy, sw, sh), th.em("radius_panel", w), panel_bg);
        // what a faded text shows over the sheet (no alpha on text in every backend)
        let base = th.color("bg").under(th.color("overlay")).under(panel_bg);
        let fade = |col: Color, k: f32| base.under(Color { a: (k * 255.0).round() as u8, ..col });
        let mut bx = sx + pad;
        if !matches!(cover, Cover::None | Cover::Ask | Cover::Narrow) {
            let cr =r_(sx + pad, sy + pad, cover_w, inner_h);
            c.fill(cr, th.em("radius_tile", w), th.color("tile_bg_opaque"));
            let (aw, ah) = (cover_w - 2.0 * cpad, inner_h - 2.0 * cpad);
            let (cx, cy) = (sx + pad + cover_w / 2.0, sy + pad + inner_h / 2.0);
            match (cover, pic) {
                (Cover::Game(_), Some((t, src))) => {
                    let k = f32::min(aw / src.w as f32, pic_h.min(ah) / src.h as f32);
                    let (dw, dh) = (src.w as f32 * k, src.h as f32 * k);
                    c.draw_texture(t, src, r_(cx - dw / 2.0, cy - dh / 2.0, dw, dh));
                }
                (Cover::Console(_), Some((t, isz))) => {
                    // the logo 90% of the column, at most 4 em tall: a mask flat in the text
                    // color, a colored logo with its own colors
                    let k = f32::min(aw * 0.9 / isz.w as f32, ef(4.0) / isz.h as f32);
                    let (dw, dh) = (isz.w as f32 * k, isz.h as f32 * k);
                    let dst = r_(cx - dw / 2.0, cy - dh / 2.0, dw, dh);
                    if console_color {
                        c.draw_texture(t, isz, dst);
                    } else {
                        c.draw_mask(t, dst, th.color("fg"));
                    }
                }
                (Cover::Game(_) | Cover::Console(_), None) => {
                    // no picture: the system's abbreviation, 2 em bold
                    let s = match cover {
                        Cover::Game(r) => r.sys,
                        Cover::Console(s) => s,
                        Cover::None | Cover::Ask | Cover::Narrow => unreachable!(),
                    };
                    let abbr = self.lib.systems[s].abbr.clone();
                    c.text_bold(&abbr, cx.round() as i32, (cy - ef(1.0) * 1.172).round() as i32, ef(2.0), th.color("fg"), Align::Center, aw as i32);
                }
                _ => {}
            }
            bx += cover_w + pad;
        }
        let bw = sx + sw - pad - bx;
        let by = sy + pad + (inner_h - body_h).max(0.0) / 2.0;
        match cover {
            // (the sheet of the save copies has a game's cover and a title of its own)
            Cover::Game(g) if title == self.lib.name(g) => self.draw_name(c, g, bx.round() as i32, by.round() as i32, ef(1.75), bw as i32),
            _ => c.text_bold(title, bx.round() as i32, by.round() as i32, ef(1.75), th.color("fg"), Align::Left, bw as i32),
        };
        if !narrow {
            for (i, l) in sub_lines.iter().enumerate() {
                c.text(l, bx.round() as i32, (by + ef(2.1875) + i as f32 * ef(1.2) * 1.4).round() as i32, ef(1.2), th.color("muted"), Align::Left, bw as i32);
            }
        }
        // more rows than room: the list scrolls to keep the focus in sight
        // (a hair over: a body that fits exactly must not lose its last row to rounding)
        let visible = (((inner_h - head) / row_h + 0.01) as usize).max(1);
        let first = focus.saturating_sub(visible - 1);
        let (lpx, vpx) = (ef(1.25), ef(1.0625));
        for (i, row) in rows.iter().enumerate().skip(first).take(visible) {
            let rr = r_(bx, by + head + (i - first) as f32 * row_h, bw, row_h);
            let sel = i == focus;
            if sel {
                c.fill(rr, rr.h / 2, th.color("sel_bg"));
            }
            let fg = if sel { th.color("sel_fg") } else { th.color("fg") };
            let fg = if row.enabled { fg } else { fade(fg, 0.4) };
            let vx = rr.right() - ef(1.0).round() as i32;
            let vy = rr.y + ef(0.6).round() as i32;
            // the value: its text (with ‹ › only on the focused row of a cycling one) or a star
            let vw = match &row.value {
                SheetValue::None => 0,
                SheetValue::Text(v) | SheetValue::Own(v) => {
                    let own = matches!(row.value, SheetValue::Own(_)) && !sel;
                    let shown = if row.cycle && sel { format!("‹ {v} ›") } else { v.clone() };
                    let col = if own { th.color("accent") } else if sel { fg } else { fade(fg, 0.85) };
                    let col = if row.enabled { col } else { fade(th.color("fg"), 0.4) };
                    if own {
                        let tw = c.text_width_bold(&shown, vpx);
                        c.text_bold(&shown, vx, vy, vpx, col, Align::Right, tw + 1)
                    } else {
                        let tw = c.text_width(&shown, vpx);
                        c.text(&shown, vx, vy, vpx, col, Align::Right, tw + 1)
                    }
                }
                SheetValue::Star(on) => {
                    let key = if *on { "@star" } else { "@star_o" };
                    let d = (vpx * 0.95).round() as i32;
                    if let Some((t, _)) = self.symbol(c, key) {
                        let col = if sel { fg } else if *on { th.color("accent") } else { fade(fg, 0.85) };
                        c.draw_mask(t, Rect::new(vx - d, vy + ((vpx * 1.172 - d as f32) / 2.0).round() as i32, d, d), col);
                    }
                    d
                }
            };
            let gap = if vw > 0 { ef(0.8).round() as i32 } else { 0 };
            c.text(&row.label, rr.x + ef(1.0).round() as i32, rr.y + ef(0.475).round() as i32, lpx, fg, Align::Left, rr.w - 2 * ef(1.0).round() as i32 - vw - gap);
        }
    }

    /// The name of a game in bold on a sheet, with its card after a space when both cards have it.
    /// Returns the drawn width.
    fn draw_name(&self, c: &mut dyn Canvas, g: GameRef, x: i32, y: i32, px: f32, max_w: i32) -> i32 {
        let (name, fg) = (self.lib.name(g), self.theme.color("fg"));
        match self.lib.mark(g) {
            None => c.text_bold(name, x, y, px, fg, Align::Left, max_w),
            Some(m) => {
                let gap = c.text_width_bold(" ", px) as f32;
                marked::draw(c, &Look { weight: Weight::Bold, px, name: fg, mark: self.theme.color("accent"), gap }, name, m, x, y, Align::Left, max_w)
            }
        }
    }

    /// The label of an effective option value (what the game runs with).
    fn option_label(&self, eff: &lume_core::options::Effective, row: Row) -> String {
        match row {
            Row::Emulator => launch::emulator_label(&eff.emulator),
            Row::Aspect => match eff.aspect.as_deref() {
                None | Some("core") => self.tr("aspect_core"),
                Some("square") => self.tr("aspect_square"),
                Some("full") => self.tr("aspect_full"),
                Some(a) => a.to_string(),
            },
            Row::Smooth => self.tr(match eff.smooth {
                Smooth::Off => "smooth_off",
                Smooth::Soft => "smooth_soft",
            }),
            Row::Lines => self.tr(match eff.lines {
                Lines::Off => "smooth_off",
                Lines::Rows => "lines_rows",
                Lines::Cols => "lines_cols",
                Lines::Grid => "lines_grid",
            }),
            _ => String::new(),
        }
    }

    /// The value of an option row: the sheet's own value (the game's, or the console's in the
    /// console options) highlighted; a game without one shows "Default (effective value)";
    /// the console options show the catalog's value plainly.
    fn row_value(&self, sys: usize, game: Option<GameRef>, row: Row) -> SheetValue {
        let layer = self.layer(sys, game);
        let eff = self.effective(sys, game);
        let v = match (row, &eff.screen) {
            (Row::Screen, Some(c)) => {
                let s = self.system_for(sys, game);
                s.screen_types.iter().find(|t| t.id == c.id).map(|t| t.name.get(&self.settings.language).to_string()).unwrap_or_default()
            }
            _ => self.option_label(&eff, row),
        };
        if self.row_current(&layer, row).is_some() {
            SheetValue::Own(v)
        } else if game.is_some() {
            SheetValue::Text(format!("{} ({v})", self.tr("default")))
        } else {
            SheetValue::Text(v)
        }
    }

    fn draw_overlay(&mut self, c: &mut dyn Canvas, ov: &Overlay, w: i32, h: i32) {
        match ov {
            Overlay::Menu { sys, game, focus, sub } => {
                let rows = self.menu_rows(*sys, *game, *sub);
                let mut out = Vec::new();
                for row in &rows {
                    let plain = |label: String| SheetRow { label, value: SheetValue::None, enabled: true, cycle: false };
                    out.push(match row {
                        Row::Start => plain(self.tr("start")),
                        Row::Link => SheetRow { label: self.tr("link_play"), value: SheetValue::Text(self.link_row_value()), enabled: true, cycle: false },
                        Row::Settings => plain(self.tr("settings")),
                        Row::StartState => {
                            // states belong to a core: say so when they are in another one
                            let s = self.slots(game.unwrap());
                            // the copies of the save live in the list too (lume-link 5.2)
                            let copies = !self.save_set(game.unwrap()).list().is_empty();
                            let v = if !s.usable.is_empty() || copies {
                                SheetValue::None
                            } else if s.other_core > 0 {
                                SheetValue::Text(self.texts.n("other_core", s.other_core))
                            } else {
                                SheetValue::Text(self.tr("no_states"))
                            };
                            SheetRow { label: self.tr("start_state"), value: v, enabled: !s.usable.is_empty() || copies, cycle: false }
                        }
                        Row::Emulator | Row::Aspect | Row::Smooth | Row::Screen | Row::Lines => {
                            let key = match row {
                                Row::Emulator => "emulator",
                                Row::Aspect => "aspect",
                                Row::Screen => "screen_type",
                                Row::Lines => "lines",
                                _ => "smooth",
                            };
                            SheetRow { label: self.tr(key), value: self.row_value(*sys, *game, *row), enabled: true, cycle: true }
                        }
                        Row::Pad | Row::Map => {
                            let v = self.pad_label(*sys, *game, *row);
                            let value = match (self.pad_current(*sys, *game, *row), game) {
                                (Some(_), _) => SheetValue::Own(v),
                                (None, Some(_)) => SheetValue::Text(format!("{} ({v})", self.tr("default"))),
                                (None, None) => SheetValue::Text(v),
                            };
                            let label = self.tr(if *row == Row::Pad { "pads_pad" } else { "pads_map" });
                            SheetRow { label, value, enabled: true, cycle: true }
                        }
                        Row::Overclock => {
                            // the sheet's own choice highlighted; "Default (value)" shows what
                            // the wider choice gives
                            let onoff = |on: bool| self.tr(if on { "on" } else { "off" });
                            let value = match self.overclock_choice(*sys, *game) {
                                (Some(on), _) => SheetValue::Own(onoff(on)),
                                (None, above) => SheetValue::Text(format!("{} ({})", self.tr("default"), onoff(above))),
                            };
                            SheetRow { label: self.tr("oclock"), value, enabled: true, cycle: true }
                        }
                        Row::Performance => {
                            let onoff = |on: bool| self.tr(if on { "on" } else { "off" });
                            let value = match self.performance_choice(*sys, *game) {
                                (Some(on), _) => SheetValue::Own(onoff(on)),
                                (None, above) => SheetValue::Text(format!("{} ({})", self.tr("default"), onoff(above))),
                            };
                            SheetRow { label: self.tr("perf_row"), value, enabled: true, cycle: true }
                        }
                        Row::Favorite => {
                            let on = self.lib.is_favorite(game.unwrap());
                            SheetRow { label: self.tr(if on { "fav_del" } else { "fav_add" }), value: SheetValue::Star(on), enabled: true, cycle: false }
                        }
                        Row::ClearGames => {
                            // how many games of the console have options of their own
                            let n = self.games_with_options(&self.lib.systems[*sys].id);
                            SheetRow { label: self.tr("clear_games"), value: SheetValue::Text(n.to_string()), enabled: n > 0, cycle: false }
                        }
                    });
                }
                let abbr = self.lib.systems[*sys].abbr.clone();
                let (cover, title, subtitle) = match game {
                    Some(g) if *sub => (Cover::Game(*g), self.lib.name(*g).to_string(), format!("{abbr} · {}", self.tr("settings"))),
                    Some(g) => (Cover::Game(*g), self.lib.name(*g).to_string(), abbr),
                    None => (Cover::Console(*sys), self.lib.systems[*sys].name.clone(), self.tr("console_options")),
                };
                self.draw_sheet(c, w, h, cover, &title, &subtitle, &out, *focus);
            }
            Overlay::Slots(list) => self.draw_slots(c, list, w, h),
            Overlay::Copies { game, focus, ask } => self.draw_copies(c, *game, *focus, *ask, w, h),
            Overlay::Keyboard { .. } => {}
            Overlay::Bios(sheet) => self.draw_bios(c, sheet, w, h),
            Overlay::Clock(sheet) => self.draw_wrong_clock(c, sheet, w, h),
            Overlay::Pads(panel) => self.draw_pads(c, panel, w, h),
        }
    }

    /// The system menu (D19): a narrow sheet with the four items, or the vertical
    /// confirmation of Restart / Power off. The project's rule for every confirmation (user,
    /// 2026-11-17): the affirmative on top, the safe choice (Cancel) below and focused.
    fn draw_system(&mut self, c: &mut dyn Canvas, m: &SystemMenu, w: i32, h: i32) {
        let plain = |label: String| SheetRow { label, value: SheetValue::None, enabled: true, cycle: false };
        match m.confirm {
            Some(conf) if conf.kind == ConfirmKind::Advanced => self.draw_advanced_confirm(c, conf.focus, w, h),
            Some(conf) => {
                let (action, title, ask) = match conf.kind {
                    ConfirmKind::Restart => (self.tr("restart"), self.tr("restart_title"), self.tr("restart_ask")),
                    ConfirmKind::PowerOff => (self.tr("power_off"), self.tr("power_title"), self.tr("power_ask")),
                    ConfirmKind::Optimize => (self.tr("card_optimize_yes"), self.tr("card_trim_now"), self.tr("card_optimize_ask")),
                    ConfirmKind::Expand => (self.tr("card_expand_yes"), self.tr("card_expand"), self.tr("card_expand_ask")),
                    ConfirmKind::Card2 => {
                        let size = self.card_info.as_ref().and_then(|ci| ci.card2).map_or_else(String::new, |b| gb_text(b, &self.settings.language));
                        (self.tr("card2_yes"), self.tr("card2_row"), self.tr("card2_ask").replace("{x}", &size))
                    }
                    ConfirmKind::Format2 => (self.tr("fmt2_yes"), self.tr("fmt2_title"), self.format_question.clone()),
                    ConfirmKind::SetTime => (self.tr("time_apply"), self.tr("set_time"), self.time_edit.map(|t| t.text()).unwrap_or_default()),
                    ConfirmKind::ClearGames => (self.tr("clear_yes"), self.tr("clear_games"), self.clear_question()),
                    ConfirmKind::Advanced => unreachable!("drawn by draw_advanced_confirm"),
                };
                let rows = [plain(action), plain(self.tr("cancel"))];
                self.draw_sheet(c, w, h, Cover::Ask, &title, &ask, &rows, conf.focus);
            }
            None => {
                let rows: Vec<SheetRow> = SYS_ITEMS
                    .iter()
                    .map(|i| {
                        plain(self.tr(match i {
                            SysItem::Settings => "settings",
                            SysItem::Restart => "restart",
                            SysItem::PowerOff => "power_off",
                        }))
                    })
                    .collect();
                let title = self.tr("sys_menu");
                self.draw_sheet(c, w, h, Cover::Narrow, &title, "", &rows, m.focus);
            }
        }
    }

    /// The confirmation of turning the Advanced mode on (launcher-adjustments 8.1, ruler at
    /// 640x480 in `design-das-telas.md`, 1 em = 16 px): the sheet of the other confirmations
    /// (centered, 36 em wide at most, `panel_bg`, 0.9 em of padding, over the `overlay`); the
    /// title 1.75 em bold (line 1.15); 0.175 em lower the warning, three items of 1.2 em
    /// (line 1.25, 1.08 em in, 0.18 em apart, broken into lines by the font's widths) with an
    /// `accent` mark; 0.54 em lower "Also unlocks:" 1 em muted (line 1.25), then 0.25 em lower
    /// the two extras in tags (1 em muted text, a 1 px muted border, `radius_item`, 1.53 em
    /// tall, 0.5 em in, 0.4 em apart, a new line 0.3 em lower when one does not fit); 0.55 em
    /// lower "Turn on" over "Cancel",
    /// the rows of the sheets (2.45 em, the label 1.25 em at (1 em, 0.475 em)), the focused
    /// one a `sel_bg` pill. The prototype's dashed tags were the placeholders of the
    /// candidates ("to be decided"); the approved two are drawn with a solid border.
    fn draw_advanced_confirm(&mut self, c: &mut dyn Canvas, focus: usize, w: i32, h: i32) {
        let th = self.theme.clone();
        let em = w as f32 / 40.0;
        let ef = |v: f32| v * em;
        let r_ = |x: f32, y: f32, rw: f32, rh: f32| Rect::new(x.round() as i32, y.round() as i32, (x + rw).round() as i32 - x.round() as i32, (y + rh).round() as i32 - y.round() as i32);
        let (pad, row_h) = (ef(0.9), ef(2.45));
        let sw = (w as f32 * 0.94).min(ef(36.0));
        let sx = (w as f32 - sw) / 2.0;
        let (bx, bw) = (sx + pad, sw - 2.0 * pad);
        let (title_px, warn_px, more_px) = (ef(1.75), ef(1.2), ef(1.0));
        let (warn_line, more_line, tag_h) = (warn_px * 1.25, more_px * 1.25, ef(1.53));
        let mark = ef(0.35);
        // the prototype's li: 0.9 of its 1.2 em in, 0.15 of it apart, 0.45 of it under the list
        let (indent, item_gap, list_gap) = (ef(1.08), ef(0.18), ef(0.54));
        let title = self.tr("adv_ask");
        let warn: Vec<Vec<String>> = ["adv_w1", "adv_w2", "adv_next"].iter().map(|k| wrap(c, &self.tr(k), warn_px, (bw - indent) as i32)).collect();
        let more = self.tr("adv_more");
        // the tags: 0.5 em in, 0.4 em apart, 0.3 em between their lines (prototype `.advx`)
        let (tag_pad, tag_gap, tag_row_gap) = (ef(0.5), ef(0.4), ef(0.3));
        let tags: Vec<(String, f32)> = ["adv_ra", "adv_notif"]
            .iter()
            .map(|k| {
                let t = self.tr(k);
                let tw = c.text_width(&t, more_px) as f32 + 2.0 * tag_pad;
                (t, tw.min(bw))
            })
            .collect();
        // the tags' places: left to right, a new line when one does not fit
        let mut places = Vec::new();
        let (mut tx, mut ty) = (0.0f32, 0.0f32);
        for (_, tw) in &tags {
            if tx > 0.0 && tx + tw > bw {
                tx = 0.0;
                ty += tag_h + tag_row_gap;
            }
            places.push((tx, ty));
            tx += tw + tag_gap;
        }
        let tags_h = ty + tag_h;
        let warn_h: f32 = warn.iter().map(|l| l.len() as f32 * warn_line).sum::<f32>() + (warn.len() as f32 - 1.0) * item_gap;
        let body_h = title_px * 1.15 + ef(0.175) + warn_h + list_gap + more_line + ef(0.25) + tags_h + ef(0.55) + 2.0 * row_h;
        let sh = body_h + 2.0 * pad;
        let sy = ((h as f32 - sh) / 2.0).max(0.0);
        c.fill(Rect::new(0, 0, w, h), 0, th.color("overlay"));
        let panel_bg = th.color("panel_bg");
        c.fill(r_(sx, sy, sw, sh), th.em("radius_panel", w), panel_bg);
        let (fg, muted, accent) = (th.color("fg"), th.color("muted"), th.color("accent"));
        let mut y = sy + pad;
        // a long title shrinks to fit (down to 0.7 of its size), its line keeps the height
        let title_w = c.text_width_bold(&title, title_px) as f32;
        let fit_px = if title_w > bw { (title_px * bw / title_w).floor().max(title_px * 0.7) } else { title_px };
        c.text_bold(&title, bx.round() as i32, y.round() as i32, fit_px, fg, Align::Left, bw as i32);
        y += title_px * 1.15 + ef(0.175);
        for (i, lines) in warn.iter().enumerate() {
            if i > 0 {
                y += item_gap;
            }
            // the mark: an accent dot on the middle of the first line (the prototype's "•")
            c.fill(r_(bx + ef(0.2), y + (warn_line - mark) / 2.0, mark, mark), (mark / 2.0).round() as i32, accent);
            for l in lines {
                c.text(l, (bx + indent).round() as i32, (y + (warn_line - warn_px * 1.172) / 2.0).round() as i32, warn_px, fg, Align::Left, (bw - indent) as i32);
                y += warn_line;
            }
        }
        y += list_gap;
        c.text(&more, bx.round() as i32, (y + (more_line - more_px * 1.172) / 2.0).round() as i32, more_px, muted, Align::Left, bw as i32);
        y += more_line + ef(0.25);
        let radius = th.em("radius_item", w);
        for ((text, tw), (px_, py_)) in tags.iter().zip(&places) {
            let outer = r_(bx + px_, y + py_, *tw, tag_h);
            c.fill(outer, radius, muted);
            c.fill(outer.inset(1), (radius - 1).max(0), panel_bg);
            c.text(text, (bx + px_ + tag_pad).round() as i32, (y + py_ + (tag_h - more_px * 1.172) / 2.0).round() as i32, more_px, muted, Align::Left, (tw - 2.0 * tag_pad) as i32);
        }
        y += tags_h + ef(0.55);
        for (i, label) in [self.tr("adv_on_btn"), self.tr("cancel")].iter().enumerate() {
            let rr = r_(bx, y + i as f32 * row_h, bw, row_h);
            let sel = i == focus;
            if sel {
                c.fill(rr, rr.h / 2, th.color("sel_bg"));
            }
            let col = if sel { th.color("sel_fg") } else { fg };
            c.text(label, rr.x + ef(1.0).round() as i32, rr.y + ef(0.475).round() as i32, ef(1.25), col, Align::Left, rr.w - 2 * ef(1.0).round() as i32);
        }
    }

    /// The Fn hold hint (D19): a small panel centred on the screen, 1.4 em text, 0.7 em x 1.1 em
    /// padding, 0.35 em between the rows, the chord in the accent and bold (prototype `hold`).
    fn draw_hold_hint(&mut self, c: &mut dyn Canvas, rows: &[(&'static str, &'static str)], w: i32, h: i32) {
        let th = self.theme.clone();
        let em = w as f32 / 40.0;
        let px = em * 1.4;
        let line = (px * 1.2).round();
        let space = c.text_width(" ", px) as f32;
        let parts: Vec<(&str, String, f32)> = rows
            .iter()
            .map(|(chord, key)| {
                let rest = self.tr(key);
                // the text after the chord starts with a space unless it is a colon
                let gap = if rest.starts_with(':') { 0.0 } else { space };
                let width = c.text_width_bold(chord, px) as f32 + gap + c.text_width(&rest, px) as f32;
                (*chord, rest, width)
            })
            .collect();
        let text_w = parts.iter().map(|p| p.2).fold(0.0, f32::max);
        // the paddings and the gap are in the panel's own em (the 1.4 em text size)
        let pw = (text_w + 2.2 * px).round();
        let ph = (rows.len() as f32 * line + (rows.len() as f32 - 1.0) * 0.35 * px + 1.4 * px).round();
        let panel = Rect::new(((w as f32 - pw) / 2.0).round() as i32, ((h as f32 - ph) / 2.0).round() as i32, pw as i32, ph as i32);
        c.fill(panel, th.em("radius_panel", w), th.color("panel_bg_opaque"));
        for (i, (chord, rest, _)) in parts.iter().enumerate() {
            let row_y = panel.y as f32 + 0.7 * px + i as f32 * (line + 0.35 * px);
            let ty = (row_y + (line - px) / 2.0).round() as i32;
            let x = panel.x + (1.1 * px).round() as i32;
            let used = c.text_bold(chord, x, ty, px, th.color("accent"), Align::Left, panel.w);
            let gap = if rest.starts_with(':') { 0 } else { space as i32 };
            c.text(rest, x + used + gap, ty, px, th.color("fg"), Align::Left, panel.w);
        }
    }

    /// The save state list (launcher-adjustments 12.2), as the approved prototype at 640x480
    /// (1 em = 16 px; ruler of 2026-11-30 in `design-das-telas.md`):
    /// - the sheet from (1 em, 3.325 em) to 1 em from the right and 0.4 em from the bottom
    ///   (608 x 420.4: the battery stays in sight), padding 0.6 / 0.75 / 0.2 em, 0.4 em gaps;
    /// - the header line (1.2 em text, line 1.5 em): the game bold, "Save states · core"
    ///   muted, "n / N" on the right;
    /// - the list 46% wide, 6 rows of 0.5 em + two 1.44 em lines (54.1), 0.2 em apart: the
    ///   thumbnail 3.6 x 2.7 em 0.4 em in, the name and the date 0.6 em after it; small ▲ ▼ at
    ///   its foot when more rows are off screen;
    /// - 0.8 em to the right, the focused slot's picture (4:3, the rest of the width) and its
    ///   caption 0.35 em under it; "New slot": a dashed frame with the note;
    /// - the hints inside the sheet, in its last 1.9125 em.
    ///
    /// X opens the standard vertical confirmation over it (Yes on top, No focused).
    fn draw_slots(&mut self, c: &mut dyn Canvas, l: &SlotList, w: i32, h: i32) {
        let th = self.theme.clone();
        let em = w as f32 / 40.0;
        let ef = |v: f32| v * em;
        let r_ = |x: f32, y: f32, rw: f32, rh: f32| Rect::new(x.round() as i32, y.round() as i32, (x + rw).round() as i32 - x.round() as i32, (y + rh).round() as i32 - y.round() as i32);
        let (fg, muted, sel_bg, sel_fg) = (th.color("fg"), th.color("muted"), th.color("sel_bg"), th.color("sel_fg"));
        let px = ef(1.2);
        // a text's top in a line box, centered by Roboto's line height (1.172 of the size)
        let text_y = |top: f32, line: f32| (top + (line - px * 1.172) / 2.0).round() as i32;
        c.fill(Rect::new(0, 0, w, h), 0, th.color("overlay"));
        let (sx, sy) = (ef(1.0), ef(3.325));
        let (sw, sh) = (w as f32 - 2.0 * sx, h as f32 - sy - ef(0.4));
        c.fill(r_(sx, sy, sw, sh), th.em("radius_panel", w), th.color("panel_bg"));
        let (cx, cy, cw) = (sx + ef(0.75), sy + ef(0.6), sw - ef(1.5));
        // header: the game, "Save states · core", and "n / N" on the right
        let head_h = ef(1.5);
        let n = l.rows.len();
        let count = format!("{} / {}", (l.focus + 1).min(n), n);
        let count_w = c.text_width(&count, px);
        let right = (cx + cw).round() as i32;
        c.text(&count, right, text_y(cy, head_h), px, muted, Align::Right, count_w + 1);
        let eff = self.effective(l.game.sys, Some(l.game));
        let sub = format!("{} · {}", self.tr("start_state"), launch::emulator_label(&eff.emulator));
        let gap = ef(0.5).round() as i32;
        let avail = cw.round() as i32 - count_w - gap;
        let sub_w = c.text_width(&sub, px);
        let name_max = (avail - gap - sub_w).max(avail / 2);
        let used = self.draw_name(c, l.game, cx.round() as i32, text_y(cy, head_h), px, name_max);
        c.text(&sub, cx.round() as i32 + used + gap, text_y(cy, head_h), px, muted, Align::Left, (avail - used - gap).max(0));
        // body and footer
        let by = cy + head_h + ef(0.4);
        let foot_h = ef(1.9125);
        let foot_y = sy + sh - ef(0.2) - foot_h;
        let body_bottom = foot_y - ef(0.4);
        let line = px * 1.2;
        let row_h = ef(0.5) + 2.0 * line;
        let pitch = row_h + ef(0.2);
        let lw = cw * 0.46;
        let top = l.top();
        let shown: Vec<usize> = (top..n.min(top + crate::slots::ROWS)).collect();
        // the small pictures of the rows on screen (the others are freed)
        let prefix = self.states_prefix(l.game);
        let thumbs: Vec<Option<(PathBuf, Option<std::time::SystemTime>)>> = shown
            .iter()
            .map(|&i| match &l.rows[i] {
                SlotRow::Saved { key, .. } => lume_core::states::picture_file(&prefix, key).map(|p| {
                    let m = std::fs::metadata(&p).ok().and_then(|m| m.modified().ok());
                    (p, m)
                }),
                SlotRow::New(_) | SlotRow::Copies(_) => None,
            })
            .collect();
        // the newest copy of the save, for the Copies row's date
        let newest = l.rows.iter().any(|r| matches!(r, SlotRow::Copies(_))).then(|| self.save_set(l.game).list().into_iter().next()).flatten();
        let keep: Vec<PathBuf> = thumbs.iter().flatten().map(|(p, _)| p.clone()).collect();
        self.free_slot_pictures(c, &keep);
        for (j, &i) in shown.iter().enumerate() {
            let row = &l.rows[i];
            let sel = i == l.focus;
            let ry = by + j as f32 * pitch;
            if sel {
                c.fill(r_(cx, ry, lw, row_h), th.em("radius_item", w), sel_bg);
            }
            let (name_col, date_col) = if sel { (sel_fg, sel_bg.under(Color { a: 217, ..sel_fg })) } else { (fg, muted) };
            let tb = r_(cx + ef(0.4), ry + (row_h - ef(2.7)) / 2.0, ef(3.6), ef(2.7));
            match row {
                SlotRow::New(_) => {
                    let col = if sel { sel_fg } else { muted };
                    dashed_frame(c, tb, ef(0.125).round().max(1.0) as i32, col);
                    let plus = ef(1.6);
                    c.text_bold("+", tb.x + tb.w / 2, tb.y + ((tb.h as f32 - plus * 1.172) / 2.0).round() as i32, plus, col, Align::Center, tb.w);
                }
                // the copies of the save: a plain box (no picture)
                SlotRow::Copies(_) => c.fill(tb, ef(0.25).round() as i32, th.color("tile_bg_opaque")),
                SlotRow::Saved { .. } => {
                    c.fill(tb, ef(0.25).round() as i32, th.color("tile_bg_opaque"));
                    if let Some(Some((p, m))) = thumbs.get(j) {
                        let shape = self.system_of(l.game.sys).screen_aspect();
                        if let Some((t, src)) = self.slot_thumb(c, p, *m, shape) {
                            // the picture fills the box (cropped to its shape)
                            let k = f32::max(tb.w as f32 / src.w as f32, tb.h as f32 / src.h as f32);
                            let (vw, vh) = ((tb.w as f32 / k).round() as i32, (tb.h as f32 / k).round() as i32);
                            let crop = Rect::new(src.x + (src.w - vw) / 2, src.y + (src.h - vh) / 2, vw.min(src.w), vh.min(src.h));
                            c.draw_texture(t, crop, tb);
                        }
                    }
                }
            }
            let (title, date) = match row {
                SlotRow::New(k) => (self.tr("ss_new"), format!("{} · {}", self.slot_name(&k.to_string()), self.tr("ss_empty"))),
                SlotRow::Saved { key, stamp } => (self.slot_name(key), stamp.map(|s| s.short()).unwrap_or_default()),
                SlotRow::Copies(_) => (self.tr("link_copies"), newest.as_ref().map(|k| format!("{} {}", k.date(), k.time())).unwrap_or_default()),
            };
            let tx = tb.right() + ef(0.6).round() as i32;
            let tw = (cx + lw - ef(0.4)).round() as i32 - tx;
            let ty0 = ry + ef(0.25);
            c.text_bold(&title, tx, text_y(ty0, line), px, name_col, Align::Left, tw);
            c.text(&date, tx, text_y(ty0 + line, line), px, date_col, Align::Left, tw);
        }
        // more rows above or below: small ▲ ▼ at the list's foot, on the right
        if n > crate::slots::ROWS {
            let (tw, tht) = (ef(0.6).round() as i32, ef(0.45).round() as i32);
            let y = (body_bottom - ef(0.35)).round() as i32;
            let x_down = (cx + lw - ef(0.55)).round() as i32;
            if top + crate::slots::ROWS < n {
                triangle(c, x_down, y, tw, tht, Dir::Down, muted);
            }
            if top > 0 {
                triangle(c, x_down - ef(0.95).round() as i32, y, tw, tht, Dir::Up, muted);
            }
        }
        // the focused slot's picture and its caption
        let rx = cx + lw + ef(0.8);
        let rw = cx + cw - rx;
        let big = r_(rx, by, rw, rw * 0.75);
        let caption = match l.focused() {
            Some(SlotRow::New(k)) => {
                dashed_frame(c, big, ef(0.125).round().max(1.0) as i32, muted);
                let slot = self.slot_name(&k.to_string());
                let note = self.texts.n("ss_new_note", &slot);
                let lines = wrap(c, &note, px, big.w - 2 * ef(1.0).round() as i32);
                let lh = px * 1.25;
                let y0 = big.y as f32 + (big.h as f32 - lines.len() as f32 * lh) / 2.0;
                for (k, ln) in lines.iter().enumerate() {
                    c.text(ln, big.x + big.w / 2, text_y(y0 + k as f32 * lh, lh), px, muted, Align::Center, big.w - 2 * ef(1.0).round() as i32);
                }
                format!("{slot} · {}", self.tr("ss_empty"))
            }
            Some(SlotRow::Saved { key, stamp }) => {
                c.fill(big, th.em("radius_tile", w), th.color("tile_bg_opaque"));
                match self.slot_picture(c, l.game, key) {
                    Some((t, src)) => {
                        // kept in its shape
                        let k = f32::min(big.w as f32 / src.w as f32, big.h as f32 / src.h as f32);
                        let (dw, dh) = ((src.w as f32 * k).round() as i32, (src.h as f32 * k).round() as i32);
                        c.draw_texture(t, src, Rect::new(big.x + (big.w - dw) / 2, big.y + (big.h - dh) / 2, dw, dh));
                    }
                    None => {
                        c.text(&self.tr("no_picture"), big.x + big.w / 2, text_y(big.y as f32 + (big.h as f32 - line) / 2.0, line), px, muted, Align::Center, big.w - 16);
                    }
                }
                match stamp {
                    Some(s) => format!("{} · {}", self.slot_name(key), s.full()),
                    None => self.slot_name(key),
                }
            }
            // the copies: what they are, in the picture's place
            Some(SlotRow::Copies(_)) => {
                c.fill(big, th.em("radius_tile", w), th.color("tile_bg_opaque"));
                let note = self.tr("link_copies_x");
                c.text(&note, big.x + big.w / 2, text_y(big.y as f32 + (big.h as f32 - line) / 2.0, line), px, muted, Align::Center, big.w - 16);
                self.tr("link_copies")
            }
            None => String::new(),
        };
        let cap_y = by + rw * 0.75 + ef(0.35);
        c.text(&caption, rx.round() as i32, text_y(cap_y, head_h), px, fg, Align::Left, rw.round() as i32);
        // the hints inside the sheet: X only where there is something to delete
        let focused_new = matches!(l.focused(), Some(SlotRow::New(_)) | None);
        let focused_copies = matches!(l.focused(), Some(SlotRow::Copies(_)));
        let a_hint = if focused_copies { "hint_open" } else if focused_new { "ss_fresh" } else { "ss_start" };
        let mut hints = vec![(NAV_UD, self.tr("hint_navigate")), ("A", self.tr(a_hint))];
        if !focused_new && !focused_copies {
            hints.push(("X", self.tr("ss_delete")));
        }
        hints.push(("B", self.tr("hint_back")));
        // the chips centered in the footer's content (0.2 em top padding, 0.1 em bottom)
        let chip_y = (foot_y + ef(0.2) + (foot_h - ef(0.3) - ef(1.48)) / 2.0).round() as i32;
        self.draw_hints_shifted(c, w, h, &hints, chip_y - (h - ef(1.9).round() as i32));
        // the delete confirmation: the standard vertical sheet over the list
        if let (Some(choice), Some(SlotRow::Saved { key, stamp })) = (l.ask, l.focused()) {
            let title = self.texts.n("ss_delete_ask", self.slot_name(key));
            let note = self.tr("ss_delete_note");
            let sub = match stamp {
                Some(s) => format!("{} · {note}", s.full()),
                None => note,
            };
            let plain = |label: String| SheetRow { label, value: SheetValue::None, enabled: true, cycle: false };
            let rows = [plain(self.tr("yes")), plain(self.tr("no"))];
            self.draw_sheet(c, w, h, Cover::None, &title, &sub, &rows, choice);
        }
    }

    /// The small picture of a slot row (`<state file>.png`, fit in 120 x 90, in the screen
    /// shape of the system: the core saves it at its raw size), decoded once while the row
    /// is on screen; a new date of the file decodes it again.
    fn slot_thumb(&mut self, c: &mut dyn Canvas, path: &std::path::Path, modified: Option<std::time::SystemTime>, shape: Option<(u32, u32)>) -> Option<(TextureId, Rect)> {
        if let Some(i) = self.slot_thumbs.iter().position(|(p, _, _)| p == path) {
            if self.slot_thumbs[i].1 == modified {
                return self.slot_thumbs[i].2;
            }
            if let (_, _, Some((t, _))) = self.slot_thumbs.remove(i) {
                c.free_texture(t);
            }
        }
        let tile = lume_index::thumbs::Tile { w: 120, h: 90 };
        let pic = lume_index::thumbs::render_shaped(path, tile, shape).and_then(|px| {
            let (cw, ch) = (u16::from_le_bytes([px[0], px[1]]) as i32, u16::from_le_bytes([px[2], px[3]]) as i32);
            let t = c.texture_rgb565(tile.w as u32, tile.h as u32, &px[4..])?;
            Some((t, Rect::new((tile.w as i32 - cw) / 2, (tile.h as i32 - ch) / 2, cw.max(1), ch.max(1))))
        });
        self.slot_thumbs.push((path.to_path_buf(), modified, pic));
        pic
    }

    /// Frees the small slot pictures whose file is not in `keep`.
    fn free_slot_pictures(&mut self, c: &mut dyn Canvas, keep: &[PathBuf]) {
        self.slot_thumbs.retain(|(p, _, pic)| {
            let stay = keep.contains(p);
            if let (false, Some((t, _))) = (stay, pic) {
                c.free_texture(*t);
            }
            stay
        });
    }

    /// The picture of one save state slot (`<state file>.png`, in the screen shape of the
    /// system), decoded once per slot shown; the previous one is freed.
    fn slot_picture(&mut self, c: &mut dyn Canvas, game: GameRef, slot: &str) -> Option<(TextureId, Rect)> {
        let path = launch::state_picture(&self.states_prefix(game), slot);
        if let Some((p, pic)) = &self.slot_pic {
            if *p == path {
                return *pic;
            }
        }
        if let Some((_, Some((t, _)))) = self.slot_pic.take() {
            c.free_texture(t);
        }
        let tile = lume_index::thumbs::Tile { w: 320, h: 240 };
        let shape = self.system_of(game.sys).screen_aspect();
        let pic = lume_index::thumbs::render_shaped(&path, tile, shape).and_then(|px| {
            let (cw, ch) = (u16::from_le_bytes([px[0], px[1]]) as i32, u16::from_le_bytes([px[2], px[3]]) as i32);
            let t = c.texture_rgb565(tile.w as u32, tile.h as u32, &px[4..])?;
            Some((t, Rect::new((tile.w as i32 - cw) / 2, (tile.h as i32 - ch) / 2, cw.max(1), ch.max(1))))
        });
        self.slot_pic = Some((path, pic));
        pic
    }

    pub fn set_row_texts(&self, row: SetRow) -> (String, String) {
        let pct = |k: &str| self.level.get(k).map(|v| format!("‹{v}% ›")).unwrap_or_else(|| "—".into());
        match row {
            // the panel's own status (no process here: this runs on every frame)
            SetRow::Wifi => (self.tr("wifi"), String::new()),
            SetRow::Bluetooth => (self.tr("bluetooth"), self.bt_preview_texts().0),
            SetRow::Language => {
                let key = match self.settings.language.as_str() {
                    "pt" => "lang_pt",
                    "es" => "lang_es",
                    _ => "lang_en",
                };
                (self.tr("language"), format!("‹{} ›", self.tr(key)))
            }
            SetRow::Theme => {
                // the name comes from the theme file (its id when it has none)
                let name = self.themes.name(&self.settings.theme, &self.settings.language);
                (self.tr("theme"), format!("‹{name} ›"))
            }
            // two switches inside (15.6): no single value to show in the list
            SetRow::Display => (self.tr("display"), String::new()),
            SetRow::SetTime => (self.tr("set_time"), String::new()),
            SetRow::Volume => (self.tr("volume"), pct("volume")),
            SetRow::Brightness => (self.tr("brightness"), pct("brightness")),
            // three switches inside, as Display
            SetRow::Energy => (self.tr("energy"), String::new()),
            SetRow::System => (self.tr("system"), String::new()),
            SetRow::About => (self.tr("about"), String::new()),
            SetRow::Card => (self.tr("card"), String::new()),
            SetRow::Usb => (self.tr("usb"), String::new()),
            SetRow::Games => (self.tr("games_item"), String::new()),
        }
    }

    /// The Settings, measured on the prototype at 640x480 (1 em = 16 px):
    /// - header band 2.656 em: "Settings" 1.4 em bold at (1.4 em, 0.5625 em); the battery
    ///   ending 1.4 em from the right at 0.669 em;
    /// - the list from (1 em, 3.1 em: as far under the header line as the panel ends above
    ///   the hints, 0.894 em), 15.96 em wide: items 1.669 em tall every 1.769 em,
    ///   the text 1.05 em, 0.84 em in and 0.21 em down; the focused one a `sel_bg` pill;
    /// - the panel from 17.76 em to 1 em from the right edge, down to 0.4 em above the hints,
    ///   `radius_panel`, `panel_bg`, padding 0.6 em on top and 0.9 em on the sides: its title
    ///   1.2 em bold; then 2.34 em from its top, the item's content in 1.4875 em rows (text
    ///   1 em, 0.3 em in, 0.12 em down): the options with a pill and ✓ on the chosen one
    ///   (language, theme), label and value lines (Wi-Fi, Bluetooth, System, with 0.5625 em
    ///   bars), or the level 1.6 em bold over a bar (volume, brightness); the note 0.9 em,
    ///   muted, 0.4375 em under the content;
    /// - hints ▲▼ Navigate, then ◀▶ to adjust or A Open, and B Back.
    fn draw_settings(&mut self, c: &mut dyn Canvas, w: i32, h: i32) {
        let th = self.theme.clone();
        let rows = self.set_rows();
        let focus = self.settings_focus.min(rows.len() - 1);
        let em = w as f32 / 40.0;
        let e = |v: f32| (v * em).round() as i32;
        let ef = |v: f32| v * em;
        // header
        let batt_x = self.draw_status_battery(c, w);
        // the clock centered (3.1, position C), on the battery's line; the title ends before it.
        // The one header style (2026-12-02): `status_px` medium on that line, from 1 em (the
        // list's left edge); the list below keeps its place
        let end = self.draw_clock(c, w).unwrap_or(batt_x - e(1.0));
        let status_px = th.num("status_px") as f32 * em;
        c.text_medium(&self.tr("settings"), e(1.0), e(1.0), status_px, th.color("fg"), Align::Left, end - e(1.0));
        // the list and the panel: as far under the header line (the title's 1.4 em at 0.5625 em,
        // Roboto's line 1.172 of the size: the battery ends there too) as they end above the
        // hints' chips (1.9 em from the bottom): 0.894 em both (user's request, 2026-11-15;
        // the prototype had 0.553 em on top)
        let bottom = (h - e(2.394) - e(0.4)) as f32;
        let gap = (h - e(1.9)) as f32 - bottom;
        let top = ef(0.5625 + 1.4 * 1.172) + gap;
        let (item_h, pitch) = (ef(1.669), ef(1.769));
        let list = Rect::new(e(1.0), top.round() as i32, e(15.96), (bottom - top).round() as i32);
        let visible = (((bottom - top) + (pitch - item_h)) / pitch).max(1.0) as usize;
        let first = focus.saturating_sub(visible - 1);
        let item_px = ef(1.05);
        // the focus in the panel (D14): the item that owns it keeps a tonal pill (the themes'
        // `nav_bg` is their `sel_bg`, so the tone is `sel_bg` at 35% over the background)
        let pf = self.panel_focus.filter(|_| !self.panel_rows(rows[focus]).is_empty());
        let tonal = th.color("bg").under(Color { a: 89, ..th.color("sel_bg") });
        for (i, row) in rows.iter().enumerate().skip(first).take(visible) {
            let y0 = top + (i - first) as f32 * pitch;
            let r = Rect::new(list.x, y0.round() as i32, list.w, (y0 + item_h).round() as i32 - y0.round() as i32);
            let sel = i == focus && pf.is_none();
            if sel {
                c.fill(r, r.h / 2, th.color("sel_bg"));
            } else if i == focus {
                c.fill(r, r.h / 2, tonal);
            }
            let (label, _) = self.set_row_texts(*row);
            c.text(&label, r.x + e(0.84), r.y + e(0.21), item_px, th.color(if sel { "sel_fg" } else { "fg" }), Align::Left, r.w - e(1.68));
        }
        // the panel of the focused item
        let panel = Rect::new(e(17.76), top.round() as i32, w - e(1.0) - e(17.76), (bottom - top).round() as i32);
        c.fill(panel, th.em("radius_panel", w), th.color("panel_bg"));
        // from the sums in em, rounded once (not the panel's rounded edge plus a rounded pad)
        let inner = Rect::new(e(17.76 + 0.9), (top + ef(0.6)).round() as i32, w - e(1.0 + 0.9) - e(17.76 + 0.9), panel.h - e(0.6));
        let row = rows[focus];
        let on_colors = self.on_colors(row);
        let label = match row {
            SetRow::About => self.about_title(),
            _ if on_colors => self.colors_title(),
            _ => self.set_row_texts(row).0,
        };
        c.text_bold(&label, inner.x, inner.y, ef(1.2), th.color("fg"), Align::Left, inner.w);
        // the panel's lines are the list's items (user's request, 2026-11-15: one text size):
        // 1.669 em tall every 1.769 em, the text 1.05 em, 0.84 em in and 0.21 em down
        let (line_h, pitch) = (item_h, pitch);
        let px = item_px;
        let (pad_x, pad_y) = (e(0.84), e(0.21));
        let mut y = top + ef(2.34);
        // one line of the panel: a pill (the focused line, or the chosen option while the
        // focus is on the list), the text, and a value or a ✓ (`check`) on the right
        let line = |me: &mut Self, c: &mut dyn Canvas, y: f32, text: &str, value: Option<&str>, pill: bool, check: bool, muted_label: bool| {
            let r = Rect::new(inner.x, y.round() as i32, inner.w, (y + line_h).round() as i32 - y.round() as i32);
            if pill {
                c.fill(r, r.h / 2, th.color("sel_bg"));
            }
            let fg = th.color(if pill { "sel_fg" } else { "fg" });
            let label_fg = if muted_label && !pill { th.color("muted") } else { fg };
            let ty = r.y + pad_y;
            // a value that starts with ✓ ("✓ Scheduled", "✓ 1.3 GB freed"): the font has no
            // ✓ (it showed as a box on the R36S, 2026-11-19), so it is drawn like the list's
            let (tick, value) = match value.and_then(|v| v.strip_prefix('✓')) {
                Some(rest) => (true, Some(rest.trim_start())),
                None => (false, value),
            };
            let d = (px * 0.8).round() as i32;
            let tw = value.map_or(0, |v| c.text_width(v, px));
            let gap = if tw > 0 { e(0.3) } else { 0 };
            let vw = tw + if tick { d + gap } else { 0 };
            c.text(text, r.x + pad_x, ty, px, label_fg, Align::Left, r.w - 2 * pad_x - vw - e(0.5));
            if let Some(v) = value {
                c.text(v, r.right() - pad_x, ty, px, fg, Align::Right, tw + 1);
            }
            if tick {
                if let Some((t, _)) = me.symbol(c, "@check") {
                    c.draw_mask(t, Rect::new(r.right() - pad_x - tw - gap - d, r.y + (r.h - d) / 2, d, d), fg);
                }
            }
            if check && value.is_none() {
                // the ✓, drawn (the font has none), the text's size
                if let Some((t, _)) = me.symbol(c, "@check") {
                    c.draw_mask(t, Rect::new(r.right() - pad_x - d, r.y + (r.h - d) / 2, d, d), fg);
                }
            }
        };
        // the pill of line `i`: the focused one in the panel, else (on the list) `fallback`
        let pill = |i: usize, fallback: bool| pf.map_or(fallback, |f| f == i);
        // a choice list taller than the panel scrolls to keep the focus (or the chosen one)
        // in sight, with room left for the note
        let fit = (((inner.bottom() as f32 - y) / pitch) as usize).saturating_sub(1).max(1);
        let mut note: Option<(&'static str, bool)> = None; // (text key, with the ◀▶ arrows)
        let mut note_x = String::new(); // what goes in the note's {x}
        let mut note_text: Option<String> = None; // a note made of parts, in place of the key's
        match row {
            SetRow::Language | SetRow::Theme => {
                let (names, chosen): (Vec<String>, usize) = if row == SetRow::Language {
                    let names = LANGUAGES
                        .iter()
                        .map(|l| {
                            self.tr(match *l {
                                "pt" => "lang_pt",
                                "es" => "lang_es",
                                _ => "lang_en",
                            })
                        })
                        .collect();
                    (names, self.panel_start(row))
                } else {
                    (self.themes.list().iter().map(|id| self.themes.name(id, &self.settings.language)).collect(), self.panel_start(row))
                };
                let first = pf.unwrap_or(chosen).saturating_sub(fit - 1);
                for (i, name) in names.iter().enumerate().skip(first).take(fit) {
                    line(self, c, y, name, None, pill(i, i == chosen), i == chosen, false);
                    y += pitch;
                }
                note = Some(("hint_adjust", true));
            }
            SetRow::Volume | SetRow::Brightness => {
                // the level as a line of the same size, then its bar
                let key = if row == SetRow::Volume { "volume" } else { "brightness" };
                let level = self.level.get(key).copied();
                let value = level.map_or_else(|| "—".to_string(), |v| format!("{v}%"));
                // the brightness risk zone (launcher-adjustments 2.4, variation A)
                let zone = self.sys.brightness_zone().filter(|_| row == SetRow::Brightness);
                if level.is_some_and(|v| zone.is_some_and(|z| z.risky(v))) && !pill(0, false) {
                    // in the zone: the value in `caution`, the line's place and size unchanged
                    // (as `line` draws a value line without a pill)
                    c.text(&value, inner.x + pad_x, y.round() as i32 + pad_y, px, th.color("caution"), Align::Left, inner.w - 2 * pad_x - e(0.5));
                } else {
                    line(self, c, y, &value, None, pill(0, false), false, false);
                }
                y += pitch;
                if let Some(v) = level {
                    let bar = Rect::new(inner.x, y.round() as i32, inner.w, e(0.5625));
                    match zone {
                        Some(z) => self.draw_zone_bar(c, bar, v as u32 * 100, z.bar as u32 * 100),
                        None => self.draw_level_bar(c, bar, v as u32 * 100),
                    }
                }
                y += ef(0.5625) + ef(0.35);
                note = Some(("hint_adjust", true));
            }
            SetRow::Display if on_colors => {
                // the looks over their sample, with their own hints (23.4, colors_panel.rs)
                self.draw_colors_panel(c, w, h, inner, y);
                return;
            }
            SetRow::Display => {
                // the switches as label/value lines: the battery's percent, then "Show clock"
                // (launcher-adjustments 15.6, the clock's switch lives in "Display")
                for (i, (key, on)) in [("battery_percent", self.settings.battery_percent), ("show_clock", self.settings.show_clock)].into_iter().enumerate() {
                    let value = self.tr(if on { "on" } else { "off" });
                    line(self, c, y, &self.tr(key), Some(&value), pill(i, false), false, false);
                    y += pitch;
                }
                if self.sys.color_support().is_some() {
                    line(self, c, y, &self.tr("colors"), Some(&self.look_name()), pill(colors_panel::LINE, false), false, false);
                    y += pitch;
                }
                // without the mark of a real time source the clock stays hidden: say why
                note = Some(if pf == Some(colors_panel::LINE) { ("col_all", false) } else if self.clock_was_set() { ("hint_adjust", true) } else { ("clock_never", false) });
            }
            SetRow::Energy => {
                // label/value lines as Display (the approved prototype, 6.4); the level only
                // with the protection on, on a console that can pause
                let en = self.energy;
                let onoff = |me: &Self, on: bool| me.tr(if on { "on" } else { "off" });
                let lines = en.lines();
                for (i, l) in lines.iter().enumerate() {
                    let (key, value) = match l {
                        EnergyLine::Protect => ("bprot", onoff(self, en.protect)),
                        EnergyLine::Level => ("blevel", format!("{}%", en.limit)),
                        EnergyLine::Critical => ("bcrit", onoff(self, en.shutdown)),
                        EnergyLine::Overclock => ("oclock", onoff(self, en.overclock)),
                        EnergyLine::Performance => ("perf", onoff(self, en.performance)),
                        EnergyLine::IdleSuspend => ("idle_suspend", onoff(self, self.settings.idle_suspend)),
                        EnergyLine::SuspendAfter => ("suspend_after", format!("{} min", self.settings.suspend_after())),
                    };
                    if *l == EnergyLine::SuspendAfter && !self.settings.idle_suspend && !pill(i, false) {
                        // without effect while the switch is off: in place, all in `muted`
                        let (ty, vw) = (y.round() as i32 + pad_y, c.text_width(&value, px));
                        c.text(&self.tr(key), inner.x + pad_x, ty, px, th.color("muted"), Align::Left, inner.w - 2 * pad_x - vw - e(0.5));
                        c.text(&value, inner.right() - pad_x, ty, px, th.color("muted"), Align::Right, vw + 1);
                    } else {
                        line(self, c, y, &self.tr(key), Some(&value), pill(i, false), false, false);
                    }
                    y += pitch;
                }
                // one note, the focused line's (the first two share the protection's)
                let focused = pf.and_then(|f| lines.get(f)).copied();
                note = Some(match (focused, en.pause) {
                    (Some(EnergyLine::Critical), _) => ("bcrit_note", false),
                    (Some(EnergyLine::Overclock), _) => ("oclock_note", false),
                    (Some(EnergyLine::Performance), _) => ("perf_note", false),
                    (Some(EnergyLine::SuspendAfter), _) if !self.settings.idle_suspend => ("suspend_after_off", false),
                    (Some(EnergyLine::IdleSuspend | EnergyLine::SuspendAfter), _) => ("idle_suspend_note", false),
                    (_, true) => ("bprot_note", false),
                    (_, false) => ("bprot_note_cap", false),
                });
            }
            SetRow::Wifi => {
                // its own body, notes and hints (6.3, wifi_panel.rs)
                self.draw_wifi_panel(c, w, h, inner, y);
                return;
            }
            SetRow::Bluetooth if pf.is_some() && self.bt.panel.is_some() => {
                // the panel (7.3): its list, its note at the foot, its footer and its sheets
                self.draw_bt_panel(c, inner, y);
                let hints = self.bt_hints();
                self.draw_hints(c, w, h, &hints);
                self.draw_bt_sheet(c, w, h);
                return;
            }
            SetRow::Bluetooth => {
                // the preview: on or off, who is connected, and how to open the panel
                let (on, who) = self.bt_preview_texts();
                line(self, c, y, &self.tr("bluetooth"), Some(&on), false, false, true);
                y += pitch;
                if let Some(who) = who {
                    line(self, c, y, &self.tr("connected"), Some(&who), false, false, true);
                    y += pitch;
                }
                if self.bt.preview.unavailable {
                    note = Some(("bt_unavailable", false));
                } else {
                    note = Some(("bt_open", false));
                }
            }
            SetRow::System => {
                let info = self.info.as_ref().map(|(_, i)| i.clone()).unwrap_or_default();
                for (k, v) in &info {
                    let label = self.texts.get(k).to_string();
                    line(self, c, y, &label, Some(v), false, false, true);
                    y += pitch;
                    if *k == "memory" {
                        if let Some(share) = used_share(v) {
                            self.draw_level_bar(c, Rect::new(inner.x, y.round() as i32, inner.w, e(0.5625)), share);
                            y += ef(0.5625) + ef(0.35);
                        }
                    }
                }
            }
            SetRow::About => {
                // its own lines, denser, and hints (17.3, about_panel.rs)
                self.draw_about_panel(c, w, h, inner, y);
                return;
            }
            SetRow::Card => {
                use lume_core::cardreq::Status;
                let ci = self.card_info.clone().unwrap_or_default();
                let lang = self.settings.language.clone();
                let boot = |n: Option<u64>, me: &Self| n.map_or_else(|| me.tr("card_never"), |n| format!("{} {n}", me.tr("card_boot")));
                let free = ci.free.map_or_else(|| "—".to_string(), |b| gb_text(b, &lang));
                line(self, c, y, &self.tr("card_free"), Some(&free), false, false, true);
                y += pitch;
                // the result of the last optimization on a line of its own, value only (the
                // label and the result do not fit one line at 640x480); it and the last check give
                // their lines to the note when the last expansion failed and another one is offered
                // (the fullest panel; the Spanish note takes five lines)
                // With a card in slot 2 (20.2) the same two lines go when the lines left and a note
                // of three lines would pass the panel's bottom.
                let n = |b: bool| b as usize;
                // free space, last optimization, its result, the check, Optimize now, the expansion's
                // two lines, the unused space and its action, card 2 and its result
                let two = self.slot2_line(&ci, &lang);
                let release = ci.actions().iter().position(|a| matches!(a, CardAction::Eject | CardAction::UseAgain));
                let install = ci.offers_install();
                // what card 2 says at the foot: the note of the focused action of it, else a
                // repair or why it is not used
                let card2_text = if release.is_some() && pf == release {
                    (ci.actions()[release.unwrap_or(0)] == CardAction::Eject).then(|| self.tr("s2_ejectNote"))
                } else if install && pf.is_some_and(|f| f + 2 >= ci.actions().len()) {
                    None
                } else {
                    self.slot2_note(&ci)
                };
                let extra = n(two.is_some()) + n(release.is_some());
                // (the last optimization's line is still to be drawn)
                let rest = 3 + n(matches!(ci.result, Some(Status::Ok(Some(_)) | Status::Fail(_)))) + 2 + 2 * n(ci.expanded.is_some())
                    + ci.spare.map_or(0, |_| 1 + n(ci.can_expand()))
                    + extra
                    + if install { 2 + n(ci.format_done.is_some()) + n(ci.card2_done.is_some()) } else { 0 };
                let note_lines = match &card2_text {
                    Some(t) => slot2::wrap_paths(c, t, px, inner.w - 2 * pad_x).len().max(3),
                    None => 3,
                };
                let note_h = note_lines as f32 * (px * 1.3);
                let full = y + rest as f32 * pitch + note_h > inner.bottom() as f32;
                let crowded = (ci.can_expand() && matches!(ci.expanded, Some(Status::Fail(_)))) || ((install || extra > 0) && full);
                // still too full with card 2's lines: the last optimization, the last expansion
                // and the unused space's size give their lines too, in this order
                let mut over = if extra > 0 {
                    let kept = rest - if crowded { 1 + n(matches!(ci.result, Some(Status::Ok(Some(_)) | Status::Fail(_)))) } else { 0 };
                    (y + kept as f32 * pitch + note_h - inner.bottom() as f32).max(0.0)
                } else {
                    0.0
                };
                let mut give = |lines: usize| {
                    let yes = lines > 0 && over > 0.0;
                    if yes {
                        over -= lines as f32 * pitch;
                    }
                    yes
                };
                let no_trim = give(1);
                let no_expanded = give(2 * n(ci.expanded.is_some()));
                let no_spare = give(n(ci.spare.is_some()));
                if let Some((label, value, bad)) = &two {
                    if *bad {
                        line(self, c, y, label, None, false, false, true);
                        let vw = c.text_width(value, px);
                        c.text(value, inner.right() - pad_x, y.round() as i32 + pad_y, px, Color { r: 0xff, g: 0x8a, b: 0x80, a: 255 }, Align::Right, vw + 1);
                    } else {
                        line(self, c, y, label, Some(value), false, false, true);
                    }
                    y += pitch;
                }
                if !no_trim {
                    line(self, c, y, &self.tr("card_last_trim"), Some(&boot(ci.last_trim, self)), false, false, true);
                    y += pitch;
                }
                match &ci.result {
                    _ if crowded => {}
                    Some(Status::Ok(Some(b))) => {
                        let t = format!("✓ {} {}", gb_text(*b, &lang), self.tr("card_freed"));
                        line(self, c, y, "", Some(&t), false, false, true);
                        y += pitch;
                    }
                    Some(Status::Fail(_)) => {
                        // the failure in red (the prototype's #ff8a80)
                        let t = self.tr("card_trim_fail");
                        let vw = c.text_width(&t, px);
                        c.text(&t, inner.right() - pad_x, y.round() as i32 + pad_y, px, Color { r: 0xff, g: 0x8a, b: 0x80, a: 255 }, Align::Right, vw + 1);
                        y += pitch;
                    }
                    _ => {}
                }
                // the BOOT check of the same optimization (15.12), value only, in the place of the
                // last check (the same boot as the optimization's): what it recovered, nothing to
                // fix, or the failure in red. Cards optimized before it keep the last check line
                if !crowded {
                    match &ci.boot_check {
                        Some(Status::Fail(_)) => {
                            let t = self.tr("card_boot_fail");
                            let vw = c.text_width(&t, px);
                            c.text(&t, inner.right() - pad_x, y.round() as i32 + pad_y, px, Color { r: 0xff, g: 0x8a, b: 0x80, a: 255 }, Align::Right, vw + 1);
                        }
                        Some(Status::Ok(Some(b))) if *b > 0 => {
                            let t = format!("✓ {}", self.tr("card_boot_fixed").replace("{x}", &size_text(*b, &lang)));
                            line(self, c, y, "", Some(&t), false, false, true);
                        }
                        Some(_) => {
                            let t = format!("✓ {}", self.tr("card_boot_clean"));
                            line(self, c, y, "", Some(&t), false, false, true);
                        }
                        None => line(self, c, y, &self.tr("card_last_check"), Some(&boot(ci.last_check, self)), false, false, true),
                    }
                    y += pitch;
                }
                // the confirmation, then a restart into the optimization
                line(self, c, y, &self.tr("card_trim_now"), None, pill(0, false), false, false);
                y += pitch;
                // the last expansion (15.10), its result on a line of its own as the optimization's
                if let Some(done) = ci.expanded.as_ref().filter(|_| !no_expanded) {
                    line(self, c, y, &self.tr("card_last_expand"), Some(&boot(ci.last_expand, self)), false, false, true);
                    y += pitch;
                    if let Status::Fail(_) = done {
                        let t = self.tr("card_expand_fail");
                        let vw = c.text_width(&t, px);
                        c.text(&t, inner.right() - pad_x, y.round() as i32 + pad_y, px, Color { r: 0xff, g: 0x8a, b: 0x80, a: 255 }, Align::Right, vw + 1);
                    } else {
                        let gained = if let Status::Ok(Some(b)) = done { *b } else { 0 };
                        let t = format!("✓ {}", self.tr("card_expand_ok").replace("{x}", &gb_text(gained, &lang)));
                        line(self, c, y, "", Some(&t), false, false, true);
                    }
                    y += pitch;
                }
                // the unused space after ROMS and how to use it: here, all or a part of it, or only
                // through the PC. While the service has not answered, no note
                if let Some(b) = ci.spare {
                    if !no_spare {
                        line(self, c, y, &self.tr("card_spare"), Some(&gb_text(b, &lang)), false, false, true);
                        y += pitch;
                    }
                    if ci.can_expand() {
                        line(self, c, y, &self.tr("card_expand"), None, pill(1, false), false, false);
                        y += pitch;
                    }
                    note = match ci.growth {
                        Some(lume_core::cardreq::Growth::All(_)) if ci.can_expand() => Some(("card_expand_note", false)),
                        Some(lume_core::cardreq::Growth::Part(g)) if ci.can_expand() => {
                            note_x = gb_text(g, &lang);
                            Some(("card_expand_part", false))
                        }
                        None if self.plan_asked.is_some() => None,
                        _ => Some(("card_spare_note", false)),
                    };
                }
                // install on card 2 (20.2), the last action: the card's size, and this boot's
                // result on a line of its own; with the focus on it, its note is the panel's
                if let Some(i) = release {
                    let key = if ci.actions()[i] == CardAction::Eject { "s2_eject" } else { "s2_again" };
                    line(self, c, y, &self.tr(key), None, pill(i, false), false, false);
                    y += pitch;
                }
                if let Some(b) = ci.card2.filter(|_| install) {
                    let i = ci.actions().len() - 1;
                    // "Format card 2" above it (second-card D16), the same way
                    line(self, c, y, &self.tr("fmt2_row"), Some(&gb_text(b, &lang)), pill(i - 1, false), false, false);
                    y += pitch;
                    match &ci.format_done {
                        Some(Status::Fail(code)) => {
                            let t = self.tr(match card2_fail_key(code) {
                                "card2_f_other" => "fmt2_f_other",
                                k => k,
                            });
                            let vw = c.text_width(&t, px);
                            c.text(&t, inner.right() - pad_x, y.round() as i32 + pad_y, px, Color { r: 0xff, g: 0x8a, b: 0x80, a: 255 }, Align::Right, vw + 1);
                            y += pitch;
                        }
                        Some(Status::Ok(bytes)) => {
                            let free = size_text(ci.card2_free.or(*bytes).unwrap_or(0), &lang);
                            line(self, c, y, "", Some(&format!("✓ {}", self.tr("fmt2_ok").replace("{x}", &free))), false, false, true);
                            y += pitch;
                        }
                        _ => {}
                    }
                    if pf == Some(i - 1) {
                        note_x.clear();
                        // a refusal wrote nothing: only a format that stopped leaves the card unreadable
                        let broken = matches!(ci.slot2.as_ref().map(|s| s.card.slot), Some(lume_core::cardreq::Slot2::Failed(_)));
                        note = Some((if broken && matches!(ci.format_done, Some(Status::Fail(_))) { "fmt2_fail_note" } else { "fmt2_note" }, false));
                    }
                    line(self, c, y, &self.tr("card2_row"), Some(&gb_text(b, &lang)), pill(i, false), false, false);
                    y += pitch;
                    match &ci.card2_done {
                        Some(Status::Ok(bytes)) => {
                            let t = format!("✓ {}", self.tr("card2_ok").replace("{x}", &gb_text(bytes.unwrap_or(0), &lang)));
                            line(self, c, y, "", Some(&t), false, false, true);
                            y += pitch;
                        }
                        Some(Status::Fail(code)) => {
                            let t = self.tr(card2_fail_key(code));
                            let vw = c.text_width(&t, px);
                            c.text(&t, inner.right() - pad_x, y.round() as i32 + pad_y, px, Color { r: 0xff, g: 0x8a, b: 0x80, a: 255 }, Align::Right, vw + 1);
                            y += pitch;
                        }
                        _ => {}
                    }
                    if pf == Some(i) {
                        note_x.clear();
                        note = Some((
                            match ci.card2_done {
                                Some(Status::Ok(_)) => "card2_ok_note",
                                Some(Status::Fail(_)) => "card2_fail_note",
                                _ => "card2_note",
                            },
                            false,
                        ));
                    }
                }
                if let Some(t) = card2_text {
                    note = Some(("s2_row", false));
                    note_text = Some(t);
                }
            }
            SetRow::SetTime => {
                // "Date" and "Time" (labels muted, at the lines' size), their fields at the right,
                // 1.5 em bold, the focused one in a `sel_bg` box (3.1 table: rows 1.87 em tall
                // every 2.12 em, fields 0.45 em of padding a side)
                let t = self.time_edit.unwrap_or_else(|| TimeEdit::at(now_epoch()));
                let editing = self.panel_focus.is_some() && self.time_edit.is_some();
                let vpx = ef(1.5);
                let (row_h, row_pitch, fpad) = (e(1.87), ef(2.12), ef(0.45));
                let sel_r = th.em("radius_item", w);
                for (label, fields, sep) in [("time_date", &[0usize, 1, 2][..], "-"), ("time_time", &[3usize, 4][..], ":")] {
                    let ry = y.round() as i32;
                    let ty = ry + ((row_h as f32 - vpx * 1.172) / 2.0).round() as i32;
                    c.text(&self.tr(label), inner.x + pad_x, ry + ((row_h as f32 - px * 1.172) / 2.0).round() as i32, px, th.color("muted"), Align::Left, inner.w / 3);
                    // right to left from the inner edge
                    let mut right = inner.right() as f32;
                    for (k, &f) in fields.iter().enumerate().rev() {
                        let text = if f == 0 { t.v[0].to_string() } else { format!("{:02}", t.v[f]) };
                        let tw = c.text_width_bold(&text, vpx) as f32;
                        let bx = right - tw - 2.0 * fpad;
                        let focused = editing && t.field == f;
                        if focused {
                            c.fill(Rect::new(bx.round() as i32, ry, (tw + 2.0 * fpad).round() as i32, row_h), sel_r, th.color("sel_bg"));
                        }
                        c.text_bold(&text, (bx + fpad).round() as i32, ty, vpx, th.color(if focused { "sel_fg" } else { "fg" }), Align::Left, tw as i32 + 1);
                        right = bx;
                        if k > 0 {
                            let sw = c.text_width_bold(sep, vpx) as f32;
                            right -= sw;
                            c.text_bold(sep, right.round() as i32, ty, vpx, th.color("fg"), Align::Left, sw as i32 + 1);
                        }
                    }
                    y += row_pitch;
                }
                y += ef(0.3);
                note = Some((if editing { "time_note" } else { "time_open" }, false));
            }
            SetRow::Usb => {
                // the approved prototype (5.1, `Lume.link.panel`): the switch, the address while it
                // is on (label muted), the note of what the cable does now
                let on = self.settings.usb_ssh;
                line(self, c, y, &self.tr("usb_pc"), Some(&self.tr(if on { "on" } else { "off" })), pill(0, false), false, false);
                y += pitch;
                if on {
                    let addr = self.usb_address().unwrap_or_else(|| "—".to_string());
                    line(self, c, y, &self.tr("usb_addr"), Some(&addr), false, false, true);
                    y += pitch;
                }
                note = Some((if on { "usb_on_note" } else { "usb_off_note" }, false));
            }
            SetRow::Games => {
                // Update lists, the full RetroArch menu on or off and, with it on, the RetroArch
                // menu without a game (8.4, the prototype approved on 2026-12-19)
                let on = self.settings.advanced_mode;
                line(self, c, y, &self.tr("update_lists"), None, pill(0, false), false, false);
                y += pitch;
                line(self, c, y, &self.tr("full_menu"), Some(&self.tr(if on { "on" } else { "off" })), pill(1, false), false, false);
                y += pitch;
                if on {
                    line(self, c, y, &self.tr("retroarch_open"), None, pill(2, false), false, false);
                    y += pitch;
                }
                match pf {
                    Some(1) => {
                        // what the state means and when it counts
                        let text = format!("{} {}", self.tr(if on { "adv_on_note" } else { "adv_off_note" }), self.tr("adv_next"));
                        let max_w = inner.w - 2 * pad_x;
                        for (i, l) in wrap(c, &text, px, max_w).iter().enumerate() {
                            let ly = y.round() as i32 + pad_y + (i as f32 * px * 1.3).round() as i32;
                            c.text(l, inner.x + pad_x, ly, px, th.color("muted"), Align::Left, max_w);
                        }
                    }
                    Some(2) => note = Some(("retroarch_note", false)),
                    Some(_) => note = Some(("note_update", false)),
                    None => note = Some(("time_open", false)),
                }
            }
        }
        if let Some((key, arrows)) = note {
            // the note: a line like the others (same size and inset), muted
            let npx = px;
            let ny = y.round() as i32 + pad_y;
            let mut nx = inner.x + pad_x;
            if arrows {
                // ◀ ▶ before the text (the font has no such glyphs)
                let (tw, tht) = ((npx * 0.62).round() as i32, (npx * 0.76).round() as i32);
                let cy = ny + (npx * 0.6).round() as i32;
                let muted = th.color("muted");
                triangle(c, nx + tw / 2, cy, tw, tht, Dir::Left, muted);
                nx += tw + e(0.25);
                triangle(c, nx + tw / 2, cy, tw, tht, Dir::Right, muted);
                nx += tw + e(0.35);
            }
            // broken into lines as the prototype (the card's note takes three)
            let max_w = inner.right() - pad_x - nx;
            let text = note_text.take().unwrap_or_else(|| self.tr(key).replace("{x}", &note_x));
            for (i, l) in slot2::wrap_paths(c, &text, npx, max_w).iter().enumerate() {
                let ly = ny + (i as f32 * npx * 1.3).round() as i32;
                if ly + npx.round() as i32 > inner.bottom() {
                    break;
                }
                // ▲▼◀▶ in the text (the clock's note) as triangles: Roboto has none
                text_arrows(c, l, nx, ly, npx, th.color("muted"), max_w);
            }
        }
        // the hints follow the focus: on the list ▲▼ Navigate, A Open (items with a panel to
        // enter, or an action), B Back; in the panel, those of the focused line
        let mut hints = Vec::new();
        let lines = self.panel_rows(row);
        if row == SetRow::SetTime && pf.is_some() {
            // the fields' keys (3.1): ▲▼ Change, ◀▶ Field, A Set time, B Cancel
            let keys = [(NAV_UD, self.tr("hint_change")), (NAV_LR, self.tr("hint_field")), ("A", self.tr("time_apply")), ("B", self.tr("cancel"))];
            self.draw_hints(c, w, h, &keys);
            return;
        }
        match pf.and_then(|f| lines.get(f).copied()) {
            None => {
                hints.push((NAV_UD, self.tr("hint_navigate")));
                if !lines.is_empty() {
                    hints.push(("A", self.tr("hint_open")));
                }
            }
            Some(l) => {
                if lines.len() > 1 {
                    hints.push((NAV_UD, self.tr("hint_navigate")));
                }
                match l {
                    PanelRow::Choice(_) => hints.push(("A", self.tr("hint_select"))),
                    PanelRow::Level | PanelRow::Toggle => hints.push((NAV_LR, self.tr("hint_adjust"))),
                    PanelRow::Action if matches!(row, SetRow::Wifi | SetRow::Card) => hints.push(("A", self.tr("hint_select"))),
                    PanelRow::Action if row == SetRow::Display || (row == SetRow::Games && pf == Some(2)) => hints.push(("A", self.tr("hint_open"))),
                    PanelRow::Action => hints.push(("A", self.tr("hint_update"))),
                }
            }
        }
        hints.push(("B", self.tr("hint_back")));
        self.draw_hints(c, w, h, &hints);
    }

    /// A horizontal level bar: the track (the muted color at 30%, as the prototype) and the
    /// accent part, `share` in 1/10000.
    fn draw_level_bar(&self, c: &mut dyn Canvas, r: Rect, share: u32) {
        let th = &self.theme;
        let mut track = th.color("muted");
        track.a = 77;
        c.fill(r, r.h / 2, track);
        let fw = (r.w as i64 * share.min(10000) as i64 / 10000) as i32;
        if fw > 0 {
            c.fill(Rect::new(r.x, r.y, fw.max(r.h), r.h), r.h / 2, th.color("accent"));
        }
    }

    /// The level bar with the brightness risk zone from `zone` (in 1/10000) to the right end
    /// (launcher-adjustments 2.4, variation A): the track is `caution` at 40% in the zone, and
    /// the part of the fill in the zone is `caution`. The same rounded shapes as
    /// `draw_level_bar`, cut at the zone's edge by a clip, so nothing moves.
    fn draw_zone_bar(&self, c: &mut dyn Canvas, r: Rect, share: u32, zone: u32) {
        let th = &self.theme;
        let zx = r.x + (r.w as i64 * zone.min(10000) as i64 / 10000) as i32;
        let (left, right) = (Rect::new(r.x, r.y, zx - r.x, r.h), Rect::new(zx, r.y, r.right() - zx, r.h));
        let risk = th.color("caution");
        let mut track = th.color("muted");
        track.a = 77;
        let fw = (r.w as i64 * share.min(10000) as i64 / 10000) as i32;
        let fill = Rect::new(r.x, r.y, fw.max(r.h), r.h);
        for (part, track, fill_color) in [(left, track, th.color("accent")), (right, Color { a: 102, ..risk }, risk)] {
            if part.w <= 0 {
                continue;
            }
            c.set_clip(Some(part));
            c.fill(r, r.h / 2, track);
            if fw > 0 {
                c.fill(fill, r.h / 2, fill_color);
            }
        }
        c.set_clip(None);
    }
}

/// Wakes lume-ssh-wifi after the option or the code changed (one request, never waits). No
/// service (a build without it) is nothing to report; only a full FIFO is logged.
fn wake_ssh_wifi() {
    use lume_core::contract::SendError;
    match lume_core::wifi::wake_ssh() {
        Ok(()) | Err(SendError::NotRunning) => {}
        Err(e) => lume_core::log::line("lume-ui", &format!("ssh-wifi not woken: {e}")),
    }
}

/// The SSH code's alphabet: no 0/O, 1/I/L (the same as lume-ssh-wifi).
pub const SSH_CODE_ALPHABET: &[u8] = b"23456789ABCDEFGHJKMNPQRSTUVWXYZ";

/// A code as "XXXX-XXXX" from the alphabet.
pub fn is_ssh_code(s: &str) -> bool {
    let b = s.as_bytes();
    b.len() == 9 && b[4] == b'-' && b.iter().enumerate().all(|(i, c)| i == 4 || SSH_CODE_ALPHABET.contains(c))
}

/// A new SSH code from /dev/urandom (rejection sampling, so every character is as likely).
pub fn random_ssh_code() -> Option<String> {
    use std::io::Read;
    let mut f = std::fs::File::open("/dev/urandom").ok()?;
    let n = SSH_CODE_ALPHABET.len() as u8;
    let limit = 256 - 256 % n as u16;
    let mut out = String::new();
    let mut byte = [0u8; 1];
    while out.len() < 9 {
        if out.len() == 4 {
            out.push('-');
            continue;
        }
        f.read_exact(&mut byte).ok()?;
        if (byte[0] as u16) < limit {
            out.push(SSH_CODE_ALPHABET[(byte[0] % n) as usize] as char);
        }
    }
    Some(out)
}

/// The used share (1/10000) of a "used / total ..." text of the System panel.
fn used_share(v: &str) -> Option<u32> {
    let (a, b) = v.split_once(" / ")?;
    let used: f64 = a.trim().parse().ok()?;
    let total: f64 = b.split_whitespace().next()?.parse().ok()?;
    (total > 0.0).then(|| (used / total * 10000.0).round() as u32)
}

/// Dock items drawn on each side of the focused one.
const DOCK_REACH: i32 = 4;

/// Threads that decode the first logos: the fourth core opens the video meanwhile.
const LOGO_THREADS: usize = 3;

/// A console logo decoded and shrunk, not yet a texture: RGBA with its own colors, or a mask
/// (one byte per pixel).
struct LogoPixels {
    w: u32,
    h: u32,
    data: Vec<u8>,
    color: bool,
}

impl LogoPixels {
    fn read(f: &IconFile) -> Option<LogoPixels> {
        let ((w, h, data), color) = match f {
            IconFile::Color(p) => (icon_rgba(p, ICON_PX)?, true),
            IconFile::Mask(p) => (icon_mask(p, ICON_PX)?, false),
        };
        Some(LogoPixels { w, h, data, color })
    }
}

/// Largest side of a decoded Dock icon (the focused tile is about 170 px at 640x480).
const ICON_PX: u32 = 192;

/// Ceiling in bytes of the console logo cache, masks and colored logos together (both are
/// 4-byte RGBA textures in the backend): about 28 logos at the largest decoded size, more
/// than the Dock shows at once.
pub const ICON_CACHE_BYTES: usize = 4 << 20;

/// A PNG decoded as RGBA (32 MiB at most) and its size fitting `max` x `max` (never enlarged).
fn icon_decode(path: &std::path::Path, max: u32) -> Option<(image::RgbaImage, u32, u32)> {
    let mut reader = image::ImageReader::open(path).ok()?.with_guessed_format().ok()?;
    let mut limits = image::Limits::default();
    limits.max_alloc = Some(32 << 20);
    reader.limits(limits);
    let img = reader.decode().ok()?.to_rgba8();
    let (iw, ih) = img.dimensions();
    let k = f64::min(max as f64 / iw.max(1) as f64, max as f64 / ih.max(1) as f64).min(1.0);
    let (w, h) = (((iw as f64 * k).round() as u32).max(1), ((ih as f64 * k).round() as u32).max(1));
    Some((img, w, h))
}

/// A colored logo (RGBA PNG) fitting `max` x `max`, with its own colors and transparency
/// (straight alpha, 4 bytes per pixel). The shrink is done on premultiplied colors, so the
/// transparent pixels around the logo do not darken its edges. None if it is not a valid
/// PNG or is too large to decode.
pub fn icon_rgba(path: &std::path::Path, max: u32) -> Option<(u32, u32, Vec<u8>)> {
    let (mut img, w, h) = icon_decode(path, max)?;
    if (w, h) == img.dimensions() {
        return Some((w, h, img.into_raw()));
    }
    for p in img.pixels_mut() {
        let a = p[3] as u32;
        for ch in 0..3 {
            p[ch] = ((p[ch] as u32 * a + 127) / 255) as u8;
        }
    }
    let mut small = image::imageops::resize(&img, w, h, image::imageops::FilterType::Triangle);
    for p in small.pixels_mut() {
        let a = p[3] as u32;
        for ch in 0..3 {
            p[ch] = if a == 0 { 0 } else { ((p[ch] as u32 * 255 + a / 2) / a).min(255) as u8 };
        }
    }
    Some((w, h, small.into_raw()))
}

/// A PNG as a mask fitting `max` x `max`: its alpha, or its brightness when it is opaque
/// (a white logo on black). None if it is not a valid PNG or is too large to decode.
pub fn icon_mask(path: &std::path::Path, max: u32) -> Option<(u32, u32, Vec<u8>)> {
    let (img, w, h) = icon_decode(path, max)?;
    let small = image::imageops::resize(&img, w, h, image::imageops::FilterType::Triangle);
    let opaque = small.pixels().all(|p| p[3] == 255);
    let alpha = small
        .pixels()
        .map(|p| if opaque { ((p[0] as u32 * 3 + p[1] as u32 * 6 + p[2] as u32) / 10) as u8 } else { p[3] })
        .collect();
    Some((w, h, alpha))
}

/// The CSS timing function cubic-bezier(x1, y1, x2, y2) at progress `t` (0..1): the curve's
/// x is solved for `t` (Newton, then bisection), and its y returned. y may pass 1 (a spring).
pub fn cubic_bezier(x1: f32, y1: f32, x2: f32, y2: f32, t: f32) -> f32 {
    let t = t.clamp(0.0, 1.0);
    let bez = |a: f32, b: f32, s: f32| 3.0 * a * s * (1.0 - s).powi(2) + 3.0 * b * s * s * (1.0 - s) + s.powi(3);
    let dbez = |a: f32, b: f32, s: f32| 3.0 * a * (1.0 - s).powi(2) + 6.0 * (b - a) * s * (1.0 - s) + 3.0 * (1.0 - b) * s * s;
    let mut s = t;
    for _ in 0..8 {
        let d = dbez(x1, x2, s);
        if d.abs() < 1e-6 {
            break;
        }
        s = (s - (bez(x1, x2, s) - t) / d).clamp(0.0, 1.0);
    }
    if (bez(x1, x2, s) - t).abs() > 1e-4 {
        let (mut lo, mut hi) = (0.0f32, 1.0f32);
        for _ in 0..30 {
            s = (lo + hi) / 2.0;
            if bez(x1, x2, s) < t {
                lo = s;
            } else {
                hi = s;
            }
        }
    }
    bez(y1, y2, s)
}

/// A side of the screen for a level line (volume right; brightness left).
#[derive(Clone, Copy, PartialEq, Eq)]
enum Edge {
    Left,
    Right,
}

#[derive(Clone, Copy)]
enum Dir {
    Left,
    Right,
    Up,
    Down,
}

/// A filled triangle `w` x `h` centered on (cx, cy), pointing to `dir`, made of 1 px lines
/// (fills only: any backend, any font).
fn triangle(c: &mut dyn Canvas, cx: i32, cy: i32, w: i32, h: i32, dir: Dir, color: crate::canvas::Color) {
    let (w, h) = (w.max(2), h.max(2));
    match dir {
        Dir::Left | Dir::Right => {
            for i in 0..w {
                // column i from the tip: its height grows to h at the base
                let hh = h * (i + 1) / w;
                let x = if matches!(dir, Dir::Left) { cx - w / 2 + i } else { cx + w / 2 - 1 - i };
                c.fill(Rect::new(x, cy - hh / 2, 1, hh.max(1)), 0, color);
            }
        }
        Dir::Up | Dir::Down => {
            for i in 0..h {
                let ww = w * (i + 1) / h;
                let y = if matches!(dir, Dir::Up) { cy - h / 2 + i } else { cy + h / 2 - 1 - i };
                c.fill(Rect::new(cx - ww / 2, y, ww.max(1), 1), 0, color);
            }
        }
    }
}

/// A dashed frame `t` px wide just inside `r` (the empty slot boxes), with fills only.
fn dashed_frame(c: &mut dyn Canvas, r: Rect, t: i32, color: crate::canvas::Color) {
    let dash = (t * 3).max(3);
    let mut x = r.x;
    while x < r.right() {
        let len = dash.min(r.right() - x);
        c.fill(Rect::new(x, r.y, len, t), 0, color);
        c.fill(Rect::new(x, r.bottom() - t, len, t), 0, color);
        x += 2 * dash;
    }
    let mut y = r.y + dash * 2;
    while y < r.bottom() - t {
        let len = dash.min(r.bottom() - t - y);
        c.fill(Rect::new(r.x, y, t, len), 0, color);
        c.fill(Rect::new(r.right() - t, y, t, len), 0, color);
        y += 2 * dash;
    }
}

/// The footer's order (launcher-adjustments 15.8, the user's rule of 2026-12-02): the face
/// buttons as they sit in the Nintendo layout, left to right Y, X, B, A (B left of A, Y left
/// of X), after the arrows, Fn and the other buttons, which keep the order they came in.
pub fn order_hints<'a>(hints: &[(&'a str, String)]) -> Vec<(&'a str, String)> {
    let rank = |b: &str| match b {
        "Y" => 1,
        "X" => 2,
        "B" => 3,
        "A" => 4,
        _ => 0,
    };
    let mut v = hints.to_vec();
    v.sort_by_key(|(b, _)| rank(b)); // stable: equal ranks keep their order
    v
}

/// The arrows the bundled Roboto has no glyph for (launcher-adjustments 16.1): a text that
/// holds them (the "Set the time" note) gets them drawn as triangles by `text_arrows`, the
/// same shapes as the footer's arrow chips. The i18n test lets only these through the font
/// check, and only in the keys of `ARROW_TEXT_KEYS`.
pub const VECTOR_ARROWS: &[char] = &['◀', '▶', '▲', '▼'];
/// The text keys that may hold `VECTOR_ARROWS`: all drawn by the Settings panel's note,
/// which goes through `text_arrows`.
pub const ARROW_TEXT_KEYS: &[&str] = &["time_note"];

fn arrow_dir(ch: char) -> Option<Dir> {
    match ch {
        '◀' => Some(Dir::Left),
        '▶' => Some(Dir::Right),
        '▲' => Some(Dir::Up),
        '▼' => Some(Dir::Down),
        _ => None,
    }
}

/// The triangle of an inline arrow at text size `px` (w, h) and the room it takes: as the
/// note's ◀▶ (0.62 x 0.76 of the size, 0.25 after it), turned for ▲▼.
fn arrow_box(dir: Dir, px: f32) -> (i32, i32, i32) {
    let (a, b) = ((px * 0.62).round() as i32, (px * 0.76).round() as i32);
    let (w, h) = if matches!(dir, Dir::Left | Dir::Right) { (a, b) } else { (b, a) };
    (w, h, w + (px * 0.25).round() as i32)
}

/// The width of `text` with its `VECTOR_ARROWS` counted as triangles.
fn text_width_arrows(c: &mut dyn Canvas, text: &str, px: f32) -> i32 {
    let mut w = 0;
    let mut run = String::new();
    for ch in text.chars() {
        match arrow_dir(ch) {
            Some(dir) => {
                w += c.text_width(&std::mem::take(&mut run), px) + arrow_box(dir, px).2;
            }
            None => run.push(ch),
        }
    }
    w + c.text_width(&run, px)
}

/// `text` at (x, y) as `Canvas::text` (left aligned), its `VECTOR_ARROWS` drawn as
/// triangles centered on the line (the font has no such glyphs).
#[allow(clippy::too_many_arguments)]
fn text_arrows(c: &mut dyn Canvas, text: &str, x: i32, y: i32, px: f32, color: crate::canvas::Color, max_w: i32) {
    if !text.chars().any(|ch| arrow_dir(ch).is_some()) {
        c.text(text, x, y, px, color, Align::Left, max_w);
        return;
    }
    let mut tx = x;
    let mut run = String::new();
    let cy = y + (px * 0.6).round() as i32;
    let flush = |c: &mut dyn Canvas, run: &mut String, tx: &mut i32| {
        if !run.is_empty() {
            let rw = c.text_width(run, px);
            c.text(run, *tx, y, px, color, Align::Left, rw + 1);
            *tx += rw;
            run.clear();
        }
    };
    for ch in text.chars() {
        match arrow_dir(ch) {
            Some(dir) => {
                flush(c, &mut run, &mut tx);
                let (w, h, adv) = arrow_box(dir, px);
                triangle(c, tx + w / 2, cy, w, h, dir, color);
                tx += adv;
            }
            None => run.push(ch),
        }
    }
    flush(c, &mut run, &mut tx);
}

/// `text` broken at spaces into lines no wider than `max_w` (a word wider than that keeps
/// its own line).
fn wrap(c: &mut dyn Canvas, text: &str, px: f32, max_w: i32) -> Vec<String> {
    let mut lines: Vec<String> = Vec::new();
    let mut cur = String::new();
    for word in text.split_whitespace() {
        let next = if cur.is_empty() { word.to_string() } else { format!("{cur} {word}") };
        if !cur.is_empty() && text_width_arrows(c, &next, px) > max_w {
            lines.push(std::mem::replace(&mut cur, word.to_string()));
        } else {
            cur = next;
        }
    }
    if !cur.is_empty() {
        lines.push(cur);
    }
    lines
}

/// The backspace icon centered on (cx, cy), `size` wide: a left arrow head made of 1 px
/// columns and a shaft, with fills only (works on any backend and font).
fn back_icon(c: &mut dyn Canvas, cx: i32, cy: i32, size: i32, color: crate::canvas::Color) {
    let size = size.max(8);
    let head = size * 2 / 5;
    let half = size * 2 / 5;
    let x0 = cx - size / 2;
    for i in 0..head {
        let hh = half * (i + 1) / head;
        c.fill(Rect::new(x0 + i, cy - hh, 1, 2 * hh + 1), 0, color);
    }
    let shaft = (size / 6).max(2);
    c.fill(Rect::new(x0 + head, cy - shaft / 2, size - head, shaft), 0, color);
}

/// Text keys built at run time: the System panel (the i18n test reads them). Theme names
/// come from each theme file.
pub const TEXT_KEYS: &[&str] = &["model", "cpu", "temperature", "memory", "launcher_rss", "storage", "battery"];
