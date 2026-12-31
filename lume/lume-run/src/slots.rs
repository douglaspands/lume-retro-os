//! The save state slot of a game and the notices after each state action (launcher-adjustments
//! 12.3, design D10; screens in `docs/lume-launcher/design-das-telas.md`, "Slots de save state,
//! avisos no jogo e troca de slot pelo Fn").
//!
//! lume-run owns the current slot: the one Fn+R1, Fn+L1 and the Lume menu's "Save state" and
//! "Load state" use, changed by Fn+◀▶ and by ◀▶ on the menu's slot row. Shown numbers start at
//! 1 ("Slot 1" is RetroArch's slot 0, the file `<game>.state`). The cycle goes up to one empty
//! slot after the last used one, then back to Slot 1 (the Auto slot is not in it).
//!
//! RetroArch 1.22.2 has no network command that sets the slot by number: only the hotkeys
//! `STATE_SLOT_PLUS` and `STATE_SLOT_MINUS` (command.h), checked on the rising edge of each
//! frame (runloop.c, "Check save state slot hotkeys"). So lume-run moves RetroArch's slot one
//! step at a time, with a gap between the commands so no two land in consecutive frames, and
//! only while the game runs (the Lume menu stops it). Every command of this module goes through
//! one queue with that gap: the steps first, then SAVE_STATE or LOAD_STATE.
//!
//! After each action lume-run checks the slot's file (saved: the file changed; load: the file
//! exists) and sends `note KIND MS TITLE|SUB|PICTURE` to lume-menu, which draws the card at the
//! bottom left of the screen for MS milliseconds.

use std::collections::VecDeque;
use std::os::unix::fs::MetadataExt;
use std::path::PathBuf;
use std::time::{Duration, Instant};

use lume_core::gametext::{text, Text};

/// RetroArch's network commands that move its current slot (verified in the pinned 1.22.2:
/// command.h maps them to RARCH_STATE_SLOT_PLUS / RARCH_STATE_SLOT_MINUS)
pub const PLUS: &str = "STATE_SLOT_PLUS";
pub const MINUS: &str = "STATE_SLOT_MINUS";

/// Between two commands of the queue: more than two frames even at 20 fps, so the rising edge
/// of each slot step is seen (a command sets its hotkey for one frame only)
pub const GAP: Duration = Duration::from_millis(100);
/// How long a save may take before it counts as failed (LUME_SAVE_WAIT_MS overrides it). A
/// PSP state of a heavy game (12.8 MB, the game at about 7 fps on the R36S) took more than 5 s
/// and got the failure notice although PPSSPP wrote it (2026-12-03); a longer wait only delays
/// the notice of a real failure.
pub const SAVE_WAIT: Duration = Duration::from_secs(15);
/// After the state file changed, how long the notice waits for the new picture
/// (`savestate_thumbnail_enable` writes `<state>.png` after the state)
pub const PICTURE_GRACE: Duration = Duration::from_millis(700);
/// How often a pending save looks at its file
pub const CHECK_EVERY: Duration = Duration::from_millis(100);

/// The notices' time on the screen (design-das-telas.md, the table of (b))
pub const SAVED_MS: u32 = 2000;
pub const LOADED_MS: u32 = 2000;
pub const SLOT_MS: u32 = 1500;
pub const FAIL_MS: u32 = 3000;

/// With less than this free, a state that was not written is said to have had no room: the
/// largest ones measured (PSP) have 12.8 MB
const STATE_ROOM: u64 = 16 << 20;

/// The bytes a program may still write where `dir` is (the kernel answers from memory).
fn free_bytes(dir: &std::path::Path) -> Option<u64> {
    use std::os::unix::ffi::OsStrExt;
    let c = std::ffi::CString::new(dir.as_os_str().as_bytes()).ok()?;
    let mut st: libc::statvfs = unsafe { std::mem::zeroed() };
    (unsafe { libc::statvfs(c.as_ptr(), &mut st) } == 0).then(|| st.f_bavail as u64 * st.f_frsize as u64)
}

/// mtime (s, ns) and size of a file
pub type Stamp = (i64, i64, u64);

fn stamp(p: &std::path::Path) -> Option<Stamp> {
    std::fs::metadata(p).ok().filter(|m| m.is_file()).map(|m| (m.mtime(), m.mtime_nsec(), m.len()))
}

/// The slot the game starts on (RetroArch's index): `-e N` (the entry slot, which RetroArch
/// makes the current one), else `--lume-set state_slot=N`, else 0 (lume-ui's launch.rs).
pub fn start_slot(argv: &[String]) -> u32 {
    let after = |flag: &str| argv.windows(2).filter(|w| w[0] == flag).map(|w| w[1].as_str()).collect::<Vec<_>>();
    if let Some(n) = after("-e").into_iter().find_map(|v| v.parse().ok()) {
        return n;
    }
    after("--lume-set").into_iter().filter_map(|v| v.strip_prefix("state_slot=")?.parse().ok()).next_back().unwrap_or(0)
}

/// "Slot N" with N from 1.
pub fn label(lang: &str, slot: u32) -> String {
    format!("{} {}", text(lang, Text::Slot, ""), slot + 1)
}

// local time of `t` (seconds since the epoch), and now
use lume_core::time::{local_tm as local, now};
// "dd/mm hh:mm", the date of a slot in the three languages (as the prototype); "hh:mm", the
// time of a save just made
pub use lume_core::time::{day_time, time_of_day};

/// The local time now, "hh:mm" (24 h), for the header of the Lume menu (15.6).
pub fn clock_now() -> String {
    time_of_day(&local(now()))
}

/// Where the states of a game are.
#[derive(Debug, Clone)]
enum Naming {
    /// RetroArch's names from the states prefix of the launch file
    RetroArch(String),
    /// A standalone emulator (psp-n64-portmaster 2.16, PPSSPP): it writes at boot, to `info`,
    /// the state and picture paths with `{slot}` in them and its slot count, and before each
    /// save or load reads the slot lume-run wrote to `slot` (no slot commands to step)
    External { info: PathBuf, slot: PathBuf },
}

/// The paths an external emulator announced: state and picture patterns, slot count.
#[derive(Debug, Clone, PartialEq, Eq)]
struct Announced {
    state: String,
    picture: String,
    slots: u32,
}

/// `state=...`, `picture=...`, `slots=N` lines; None until the emulator wrote them.
fn announced(info: &std::path::Path) -> Option<Announced> {
    let text = std::fs::read_to_string(info).ok()?;
    let get = |k: &str| text.lines().find_map(|l| l.strip_prefix(k)).map(str::to_string);
    let state = get("state=").filter(|s| s.contains("{slot}"))?;
    let picture = get("picture=").unwrap_or_default();
    let slots = get("slots=").and_then(|s| s.parse().ok()).filter(|n| *n >= 1).unwrap_or(1);
    Some(Announced { state, picture, slots })
}

/// The slots of one game.
#[derive(Debug, Clone)]
pub struct Slots {
    naming: Naming,
    /// the current slot (RetroArch's index)
    pub cur: u32,
    /// where RetroArch's slot is, as far as the commands sent so far go
    ra: u32,
}

impl Slots {
    pub fn new(prefix: &str, start: u32) -> Slots {
        Slots { naming: Naming::RetroArch(prefix.into()), cur: start, ra: start }
    }

    /// The slots of a standalone emulator that follows LUME_STATE_INFO / LUME_STATE_SLOT;
    /// the game starts on slot 1 (index 0), which is written for it now.
    pub fn external(info: &std::path::Path, slot: &std::path::Path) -> Slots {
        let s = Slots { naming: Naming::External { info: info.into(), slot: slot.into() }, cur: 0, ra: 0 };
        s.write_slot();
        s
    }

    fn write_slot(&self) {
        if let Naming::External { slot, .. } = &self.naming {
            let tmp = slot.with_extension("tmp");
            if std::fs::write(&tmp, format!("{}\n", self.cur)).is_ok() {
                let _ = std::fs::rename(&tmp, slot);
            }
        }
    }

    /// `<prefix>.state` for slot 0, `<prefix>.stateN` after it (RetroArch's names); an external
    /// emulator's announced state path (a path that does not exist before it announced one)
    pub fn file(&self, slot: u32) -> PathBuf {
        match &self.naming {
            Naming::RetroArch(prefix) => {
                PathBuf::from(if slot == 0 { format!("{prefix}.state") } else { format!("{prefix}.state{slot}") })
            }
            Naming::External { info, .. } => match announced(info) {
                Some(a) => PathBuf::from(a.state.replace("{slot}", &slot.to_string())),
                None => info.with_extension("none"),
            },
        }
    }

    /// The picture RetroArch writes next to the state; an external emulator's announced one
    pub fn picture(&self, slot: u32) -> PathBuf {
        if let Naming::External { info, .. } = &self.naming {
            return match announced(info).filter(|a| a.picture.contains("{slot}")) {
                Some(a) => PathBuf::from(a.picture.replace("{slot}", &slot.to_string())),
                None => info.with_extension("none"),
            };
        }
        let mut p = self.file(slot).into_os_string();
        p.push(".png");
        PathBuf::from(p)
    }

    pub fn stamp(&self, slot: u32) -> Option<Stamp> {
        stamp(&self.file(slot))
    }

    /// RetroArch's own slot as far as the commands sent so far go: where a SAVE_STATE sent now
    /// writes (lume-link 5.5); None for an external emulator.
    pub fn ra_slot(&self) -> Option<u32> {
        matches!(self.naming, Naming::RetroArch(_)).then_some(self.ra)
    }

    /// How the emulator named this game's files (second-card 4.2), for the app that copies them.
    pub fn code(&self) -> Option<lume_core::gamefiles::Code> {
        match &self.naming {
            Naming::RetroArch(_) => None,
            Naming::External { info, .. } => lume_core::gamefiles::Code::of_info(&std::fs::read_to_string(info).ok()?),
        }
    }

    fn picture_if_any(&self, slot: u32) -> Option<PathBuf> {
        let p = self.picture(slot);
        p.is_file().then_some(p)
    }

    /// The slots of the cycle: up to one empty slot after the last used one (at least one).
    pub fn count(&self) -> u32 {
        match &self.naming {
            Naming::RetroArch(prefix) => {
                let last = crate::states::snapshot(prefix).keys().filter_map(|s| s.parse::<u32>().ok()).max();
                last.map_or(1, |l| l + 2)
            }
            // the same cycle, within the emulator's slot count
            Naming::External { info, .. } => {
                let max = announced(info).map_or(1, |a| a.slots);
                let last = (0..max).rev().find(|s| self.stamp(*s).is_some());
                last.map_or(1, |l| (l + 2).min(max))
            }
        }
    }

    /// ◀ (-1) or ▶ (+1) in the cycle.
    pub fn step(&mut self, d: i32) {
        let n = self.count() as i64;
        self.cur = (self.cur as i64 + d as i64).rem_euclid(n) as u32;
    }

    /// The commands that bring RetroArch's slot to the current one (none when it is there);
    /// an external emulator gets the slot written instead (no commands).
    pub fn sync(&mut self) -> Vec<&'static str> {
        if matches!(self.naming, Naming::External { .. }) {
            self.write_slot();
            self.ra = self.cur;
            return Vec::new();
        }
        let (cmd, n) = if self.cur >= self.ra { (PLUS, self.cur - self.ra) } else { (MINUS, self.ra - self.cur) };
        self.ra = self.cur;
        vec![cmd; n as usize]
    }

    /// The date of a slot's file, or None for an empty slot.
    pub fn date(&self, slot: u32) -> Option<String> {
        self.stamp(slot).map(|s| day_time(&local(s.0)))
    }

    /// The value at the right of the menu's slot row: the date, or "Empty".
    pub fn row_value(&self, lang: &str) -> String {
        self.date(self.cur).unwrap_or_else(|| text(lang, Text::Empty, ""))
    }

    pub fn notice_saved(&self, lang: &str, slot: u32) -> Notice {
        Notice {
            kind: Kind::Ok,
            ms: SAVED_MS,
            title: text(lang, Text::StateSaved, ""),
            sub: format!("{} · {}", label(lang, slot), time_of_day(&local(now()))),
            pic: self.picture_if_any(slot),
        }
    }

    pub fn notice_loaded(&self, lang: &str, slot: u32) -> Notice {
        Notice {
            kind: Kind::Ok,
            ms: LOADED_MS,
            title: text(lang, Text::StateLoaded, ""),
            sub: format!("{} · {}", label(lang, slot), self.date(slot).unwrap_or_default()),
            pic: self.picture_if_any(slot),
        }
    }

    /// After Fn+◀▶: "◀ Slot N ▶" and the date or "Empty", the slot's picture.
    pub fn notice_slot(&self, lang: &str) -> Notice {
        let has = self.stamp(self.cur).is_some();
        Notice {
            kind: Kind::Slot,
            ms: SLOT_MS,
            title: format!("◀ {} ▶", label(lang, self.cur)),
            sub: self.row_value(lang),
            pic: if has { self.picture_if_any(self.cur) } else { None },
        }
    }

    pub fn notice_nothing_to_load(&self, lang: &str, slot: u32) -> Notice {
        Notice {
            kind: Kind::Fail,
            ms: FAIL_MS,
            title: text(lang, Text::NothingToLoad, ""),
            sub: format!("{} · {}", label(lang, slot), text(lang, Text::Empty, "").to_lowercase()),
            pic: None,
        }
    }

    /// The card of the states has less room than a state may need ([`STATE_ROOM`]).
    fn no_room(&self, slot: u32) -> bool {
        let file = self.file(slot);
        file.parent().and_then(free_bytes).is_some_and(|b| b < STATE_ROOM)
    }

    pub fn notice_not_saved(&self, lang: &str, slot: u32) -> Notice {
        // a card that is full is not a bad one
        let why = if self.no_room(slot) { text(lang, Text::CardFullT, "").to_lowercase() } else { text(lang, Text::CardError, "") };
        self.failed(lang, slot, &why)
    }

    fn failed(&self, lang: &str, slot: u32, why: &str) -> Notice {
        Notice {
            kind: Kind::Fail,
            ms: FAIL_MS,
            title: text(lang, Text::CouldNotSave, ""),
            sub: format!("{} · {why}", label(lang, slot)),
            pic: None,
        }
    }
}

/// The card's look: success (accent stripe), failure ("!" and the warning stripe), the slot
/// changed (accent stripe; a dashed frame for an empty slot)
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Kind {
    Ok,
    Fail,
    Slot,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Notice {
    pub kind: Kind,
    pub ms: u32,
    pub title: String,
    pub sub: String,
    pub pic: Option<PathBuf>,
}

impl Notice {
    /// The line for lume-menu: `note ok|fail|slot MS TITLE|SUB|PICTURE` (the picture last: a
    /// path may hold anything but a newline).
    pub fn line(&self) -> String {
        let kind = match self.kind {
            Kind::Ok => "ok",
            Kind::Fail => "fail",
            Kind::Slot => "slot",
        };
        let clean = |s: &str| s.replace(['|', '\n'], "/");
        let pic = self.pic.as_ref().map(|p| p.to_string_lossy().replace('\n', "")).unwrap_or_default();
        format!("note {kind} {} {}|{}|{pic}", self.ms, clean(&self.title), clean(&self.sub))
    }
}

/// One command of the queue.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Job {
    /// a slot step (PLUS or MINUS)
    Step(&'static str),
    /// SAVE_STATE into this slot, then the wait for its file
    Save(u32),
    /// LOAD_STATE of this slot when its file exists, the failure notice otherwise
    Load(u32),
}

/// The commands of the slots, one every GAP.
#[derive(Debug, Default)]
pub struct Queue {
    jobs: VecDeque<Job>,
    next: Option<Instant>,
}

impl Queue {
    pub fn push(&mut self, j: Job) {
        self.jobs.push_back(j);
    }

    /// Nothing before `t` (the unpause of the menu goes first).
    pub fn hold_until(&mut self, t: Instant) {
        self.next = Some(self.next.map_or(t, |n| n.max(t)));
    }

    /// When the next command is due (None: nothing queued).
    pub fn due(&self) -> Option<Instant> {
        if self.jobs.is_empty() {
            None
        } else {
            Some(self.next.unwrap_or_else(Instant::now))
        }
    }

    /// The next command when it is due; the one after it waits GAP.
    pub fn pop_due(&mut self, now: Instant) -> Option<Job> {
        if self.next.is_some_and(|n| now < n) {
            return None;
        }
        let j = self.jobs.pop_front()?;
        self.next = Some(now + GAP);
        Some(j)
    }
}

/// A SAVE_STATE sent, waiting for its file.
#[derive(Debug, Clone)]
pub struct SaveWait {
    pub slot: u32,
    before: Option<Stamp>,
    pic_before: Option<Stamp>,
    until: Instant,
    changed_at: Option<Instant>,
}

impl SaveWait {
    pub fn new(slots: &Slots, slot: u32, now: Instant, wait: Duration) -> SaveWait {
        SaveWait { slot, before: slots.stamp(slot), pic_before: stamp(&slots.picture(slot)), until: now + wait, changed_at: None }
    }

    /// Some(true): saved (the file changed, and the picture too or its grace is over);
    /// Some(false): the file never changed in time; None: keep waiting.
    pub fn check(&mut self, slots: &Slots, now: Instant) -> Option<bool> {
        let cur = slots.stamp(self.slot);
        if cur.is_some() && cur != self.before {
            let since = *self.changed_at.get_or_insert(now);
            if stamp(&slots.picture(self.slot)) != self.pic_before || now >= since + PICTURE_GRACE {
                return Some(true);
            }
            return None;
        }
        (now >= self.until).then_some(false)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn dir(name: &str) -> lume_core::testdir::TestDir {
        lume_core::testdir::TestDir::create(&format!("lume-slots-{name}"))
    }

    fn argv(a: &[&str]) -> Vec<String> {
        a.iter().map(|s| s.to_string()).collect()
    }

    #[test]
    fn the_start_slot_comes_from_the_launch() {
        assert_eq!(start_slot(&argv(&["ra", "--lume-set", "state_slot=0", "-L", "x"])), 0);
        assert_eq!(start_slot(&argv(&["ra", "--lume-keep", "state_slot", "-e", "3", "rom"])), 3);
        assert_eq!(start_slot(&argv(&["ra", "--lume-set", "state_slot=4", "rom"])), 4);
        assert_eq!(start_slot(&argv(&["ra", "--lume-set", "state_slot=4", "-e", "2"])), 2, "the entry slot wins");
        assert_eq!(start_slot(&argv(&["/bin/game"])), 0);
    }

    #[test]
    fn files_and_labels_number_from_one() {
        let s = Slots::new("/storage/states/snes/My Game", 0);
        assert_eq!(s.file(0), PathBuf::from("/storage/states/snes/My Game.state"));
        assert_eq!(s.file(4), PathBuf::from("/storage/states/snes/My Game.state4"));
        assert_eq!(s.picture(0), PathBuf::from("/storage/states/snes/My Game.state.png"));
        assert_eq!(s.picture(4), PathBuf::from("/storage/states/snes/My Game.state4.png"));
        assert_eq!(label("pt", 0), "Slot 1");
        assert_eq!(label("es", 8), "Slot 9");
    }

    #[test]
    fn the_cycle_goes_one_past_the_last_used_slot_and_back_to_slot_1() {
        let d = dir("cycle");
        let prefix = d.join("G").to_string_lossy().into_owned();
        let mut s = Slots::new(&prefix, 0);
        // no state at all: only Slot 1
        assert_eq!(s.count(), 1);
        s.step(1);
        assert_eq!(s.cur, 0);
        // the prototype's example: slots 1, 2, 3, 5 and 8 saved (RetroArch 0, 1, 2, 4, 7), and
        // the Auto slot, which is not in the cycle
        for f in ["G.state", "G.state1", "G.state2", "G.state4", "G.state7", "G.state.auto", "G.state7.png"] {
            std::fs::write(d.join(f), b"x").unwrap();
        }
        assert_eq!(s.count(), 9);
        let mut seen = vec![];
        for _ in 0..10 {
            s.step(1);
            seen.push(s.cur);
        }
        assert_eq!(seen, [1, 2, 3, 4, 5, 6, 7, 8, 0, 1]);
        s.cur = 0;
        s.step(-1);
        assert_eq!(s.cur, 8, "◀ on Slot 1 goes to the empty slot after the last");
    }

    #[test]
    fn retroarch_follows_one_step_at_a_time() {
        let mut s = Slots::new("/x/G", 2);
        assert!(s.sync().is_empty());
        s.cur = 5;
        assert_eq!(s.sync(), [PLUS, PLUS, PLUS]);
        s.cur = 0;
        assert_eq!(s.sync(), [MINUS; 5]);
        assert!(s.sync().is_empty());
    }

    #[test]
    fn dates_and_notices_in_three_languages() {
        let mut tm: libc::tm = unsafe { std::mem::zeroed() };
        (tm.tm_mday, tm.tm_mon, tm.tm_hour, tm.tm_min) = (28, 10, 21, 40);
        assert_eq!(day_time(&tm), "28/11 21:40");
        assert_eq!(time_of_day(&tm), "21:40");
        let d = dir("notices");
        let s = Slots::new(&d.join("G").to_string_lossy(), 5);
        for (lang, fail, write, slot) in [
            ("pt", "Nada para carregar|Slot 6 · vazio", "Não foi possível gravar|Slot 6 · erro no cartão", "◀ Slot 6 ▶|Vazio"),
            ("en", "Nothing to load|Slot 6 · empty", "Could not save|Slot 6 · card error", "◀ Slot 6 ▶|Empty"),
            ("es", "Nada que cargar|Slot 6 · vacío", "No se pudo guardar|Slot 6 · error en la tarjeta", "◀ Slot 6 ▶|Vacío"),
        ] {
            assert_eq!(s.notice_nothing_to_load(lang, 5).line(), format!("note fail 3000 {fail}|"));
            assert_eq!(s.failed(lang, 5, &text(lang, Text::CardError, "")).line(), format!("note fail 3000 {write}|"));
            let full = s.failed(lang, 5, &text(lang, Text::CardFullT, "").to_lowercase()).sub;
            assert_eq!(full, match lang { "pt" => "Slot 6 · cartão cheio", "es" => "Slot 6 · tarjeta llena", _ => "Slot 6 · card full" });
            assert_eq!(s.notice_slot(lang).line(), format!("note slot 1500 {slot}|"), "empty: no picture");
        }
        // no folder at all: nothing is known of its room, so it is an error of the card
        let gone = Slots::new(&d.join("none/G").to_string_lossy(), 0);
        assert!(!gone.no_room(0) && gone.notice_not_saved("en", 0).sub.ends_with("card error"));
        // a saved slot: its date and its picture
        std::fs::write(s.file(5), b"state").unwrap();
        std::fs::write(s.picture(5), b"png").unwrap();
        let n = s.notice_slot("pt");
        assert_eq!(n.pic.as_deref(), Some(s.picture(5).as_path()));
        assert!(n.sub.len() == "28/11 21:40".len() && n.sub.contains('/') && n.sub.contains(':'), "{}", n.sub);
        let saved = s.notice_saved("pt", 5);
        assert_eq!((saved.kind, saved.ms, saved.title.as_str()), (Kind::Ok, 2000, "Estado gravado"));
        assert!(saved.sub.starts_with("Slot 6 · ") && saved.sub.len() == "Slot 6 · 21:40".len(), "{}", saved.sub);
        let loaded = s.notice_loaded("en", 5);
        assert_eq!((loaded.title.as_str(), loaded.ms), ("State loaded", 2000));
        assert!(loaded.line().ends_with(&format!("|{}", s.picture(5).display())), "{}", loaded.line());
    }

    #[test]
    fn the_queue_keeps_a_gap_between_commands() {
        let mut q = Queue::default();
        assert_eq!(q.due(), None);
        let t = Instant::now();
        q.push(Job::Step(PLUS));
        q.push(Job::Save(1));
        assert_eq!(q.pop_due(t), Some(Job::Step(PLUS)));
        assert_eq!(q.pop_due(t + GAP / 2), None, "not before the gap");
        assert_eq!(q.due(), Some(t + GAP));
        assert_eq!(q.pop_due(t + GAP), Some(Job::Save(1)));
        assert_eq!(q.due(), None);
        // held: nothing before the unpause of the menu
        q.hold_until(t + 3 * GAP);
        q.push(Job::Load(0));
        assert_eq!(q.pop_due(t + 2 * GAP), None);
        assert_eq!(q.pop_due(t + 3 * GAP), Some(Job::Load(0)));
    }

    #[test]
    fn a_save_is_seen_by_its_file() {
        let d = dir("save");
        let s = Slots::new(&d.join("G").to_string_lossy(), 0);
        let t = Instant::now();
        // never written: failed after the wait
        let mut w = SaveWait::new(&s, 0, t, Duration::from_secs(1));
        assert_eq!(w.check(&s, t), None);
        assert_eq!(w.check(&s, t + Duration::from_secs(1)), Some(false));
        // written with its picture: saved
        let mut w = SaveWait::new(&s, 0, t, Duration::from_secs(1));
        std::fs::write(s.file(0), b"state").unwrap();
        std::fs::write(s.picture(0), b"png").unwrap();
        assert_eq!(w.check(&s, t), Some(true));
        // the state changes but no picture comes: saved after the grace
        let mut w = SaveWait::new(&s, 0, t, Duration::from_secs(5));
        std::fs::write(s.file(0), b"state, longer").unwrap();
        assert_eq!(w.check(&s, t), None);
        assert_eq!(w.check(&s, t + PICTURE_GRACE), Some(true));
    }

    #[test]
    fn an_external_emulator_gets_the_slot_written_and_announces_its_files() {
        // psp-n64-portmaster 2.16: PPSSPP's patch writes the info at boot, reads the slot file
        let d = dir("external");
        let (info, slot) = (d.join("state-info"), d.join("state-slot"));
        let mut s = Slots::external(&info, &slot);
        assert_eq!(std::fs::read_to_string(&slot).unwrap(), "0\n");
        // before the boot: no file to load, one slot in the cycle
        assert!(s.stamp(0).is_none());
        assert_eq!(s.count(), 1);
        std::fs::write(&info, format!("state={0}/G_1.00_{{slot}}.ppst\npicture={0}/G_1.00_{{slot}}.jpg\nslots=5\n",
                                      d.display())).unwrap();
        assert_eq!(s.file(2), d.join("G_1.00_2.ppst"));
        assert_eq!(s.picture(2), d.join("G_1.00_2.jpg"));
        // the cycle: one past the last used slot, within the emulator's count
        std::fs::write(s.file(1), b"x").unwrap();
        assert_eq!(s.count(), 3);
        std::fs::write(s.file(4), b"x").unwrap();
        assert_eq!(s.count(), 5);
        // a slot change is written for the emulator, with no commands to send
        s.step(1);
        s.step(1);
        assert!(s.sync().is_empty());
        assert_eq!(std::fs::read_to_string(&slot).unwrap(), "2\n");
    }
}
