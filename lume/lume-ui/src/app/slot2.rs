//! Card 2 on the screen (openspec second-card D11, D15, D21): the notices when it arrives, is
//! checked, is refused, is taken out or may be taken out, and what the Card panel says of it,
//! with its safe removal. Everything comes from the state of lume-card; nothing is assumed: "you
//! can take it out" is said only when the service wrote `safe`, never after a wait.

use std::path::PathBuf;
use std::time::{Duration, Instant};

use lume_core::cardreq::{self, Card2Seen, Reason, Repair, Slot2, Status, Verb};
use lume_core::gameid::Card;

use super::{text_width_arrows, wrap, App, CardAction, CardPanel, ConfirmKind};
use crate::canvas::Canvas;
use crate::system::SystemAdapter;

/// How long a notice of card 2 stays (design-das-telas.md, second-card).
const NOTICE: Duration = Duration::from_secs(4);
/// The one of a repair: several lines, with a folder to read.
const REPAIR_NOTICE: Duration = Duration::from_secs(10);
/// How long a card that arrived with no game listed waits for its first scan before it is said
/// to have none, and how long a later list still corrects the count.
pub(super) const SCAN_WAIT: Duration = Duration::from_secs(10);
const SCAN_WINDOW: Duration = Duration::from_secs(60);
/// The check that follows a game of card 2, with its second try, ends well within it.
pub(super) const AFTER_GAME: Duration = Duration::from_secs(60);
/// The Card panel asks for a check of card 2 once in this time.
const CHECK_EVERY: Duration = Duration::from_secs(60);

/// What was last seen of the slot.
#[derive(Debug, Clone, Default, PartialEq)]
pub(super) struct Memory {
    last: Option<Slot2>,
    /// the last state that is not a passing one
    settled: Option<Slot2>,
    repair: Option<String>,
}

impl Memory {
    pub(super) fn load(runtime: &std::path::Path) -> Memory {
        let text = std::fs::read_to_string(lume_core::paths::CARD2_SEEN.under(runtime)).unwrap_or_default();
        let line = |key: &str| text.lines().find_map(|l| l.strip_prefix(key));
        Memory {
            last: line("last ").and_then(Slot2::parse),
            settled: line("settled ").and_then(Slot2::parse),
            repair: line("repair ").map(str::to_string),
        }
    }

    fn text(&self) -> String {
        let mut t = String::new();
        for (k, v) in [("last", self.last.map(Slot2::render)), ("settled", self.settled.map(Slot2::render)), ("repair", self.repair.clone())] {
            if let Some(v) = v {
                t += &format!("{k} {v}\n");
            }
        }
        t
    }
}

/// A card that just arrived: the count said, and until when a list may still change it.
#[derive(Debug, Clone, Copy)]
pub(super) struct Arrival {
    said: Option<usize>,
    none_at: Instant,
    end: Instant,
}

/// A request made from the panel, and the state it was made over.
#[derive(Debug, Clone, Copy)]
pub(super) struct Asked {
    verb: Verb,
    over: Option<(u64, i64, i64)>,
}

/// A state the card only goes through.
fn passing(s: Slot2) -> bool {
    matches!(s, Slot2::Mounting | Slot2::Checking | Slot2::Ejecting | Slot2::Installing | Slot2::Formatting(..))
}

/// Asking to use the card again can help: nothing on it has to change first.
fn may_retry(r: Reason) -> bool {
    matches!(r, Reason::Busy | Reason::Mounted | Reason::Read | Reason::Gone | Reason::Write | Reason::Other)
}

/// "Format card 2" and "Install on card 2" are offered in this state: not while it is being worked on, and never on a
/// card that cannot be told from the system's or is not an SD card.
pub(super) fn may_install(s: Option<Slot2>) -> bool {
    match s {
        None => true,
        Some(Slot2::Refused(r)) => !matches!(r, Reason::SameCid | Reason::System | Reason::NotSd),
        Some(s) => !passing(s),
    }
}

/// How long the count of the saves of card 2 may take before the question is asked without it.
const COUNT_WAIT: Duration = Duration::from_millis(1500);

/// The files of a folder of saves and of the folders in it, but for the hidden ones; None when a
/// folder does not answer.
fn count_files(dir: &std::path::Path) -> Option<usize> {
    let mut n = 0;
    for e in std::fs::read_dir(dir).ok()? {
        let e = e.ok()?;
        if e.file_name().as_encoded_bytes().starts_with(b".") {
            continue;
        }
        n += if e.file_type().ok()?.is_dir() { count_files(&e.path())? } else { 1 };
    }
    Some(n)
}

/// The end of the last format; `running` is none.
pub(super) fn format_done(seen: Option<&Card2Seen>) -> Option<Status> {
    seen.and_then(|s| s.format.clone()).filter(|s| *s != Status::Running)
}

/// The action of the panel that releases card 2 or takes it back, when there is one.
pub(super) fn release_action(s: Option<Slot2>) -> Option<Verb> {
    match s? {
        Slot2::Ready => Some(Verb::EjectCard2),
        Slot2::Safe => Some(Verb::MountCard2),
        Slot2::Refused(r) if may_retry(r) => Some(Verb::MountCard2),
        _ => None,
    }
}

/// The reason in a few words, beside "Card 2" on the panel.
fn short_key(r: Reason) -> &'static str {
    match r {
        Reason::BadFs => "s2_rFormat",
        Reason::Size => "s2_rSize",
        Reason::Damaged => "s2_rDamaged",
        Reason::SameCid => "s2_rTwin",
        Reason::ReadOnly => "s2_rReadOnly",
        Reason::Read => "s2_rRead",
        Reason::System => "s2_rSystem",
        Reason::NotSd => "s2_rNotSd",
        Reason::Busy | Reason::Mounted => "s2_rBusy",
        Reason::Write => "s2_rFull",
        _ => "s2_rNotRead",
    }
}

/// And what to do about it, at the panel's foot.
fn note_key(r: Reason) -> &'static str {
    match r {
        Reason::BadFs => "s2_rFormatNote",
        Reason::Size => "s2_rSizeNote",
        Reason::Damaged => "s2_rDamagedNote",
        Reason::SameCid => "s2_rTwinNote",
        Reason::ReadOnly => "s2_rReadOnlyNote",
        Reason::Read => "s2_rReadNote",
        Reason::System => "s2_rSystemNote",
        Reason::NotSd => "s2_rNotSdNote",
        Reason::Busy | Reason::Mounted => "s2_rBusyNote",
        Reason::Write => "s2_rFullNote",
        _ => "s2_rNotReadNote",
    }
}

/// Why a removal or a new use was refused.
fn why_key(r: Reason) -> &'static str {
    match r {
        Reason::Game => "s2_wGame",
        Reason::Copy => "s2_wCopy",
        Reason::Pc => "s2_wPc",
        Reason::Busy | Reason::Mounted => "s2_wBusy",
        Reason::Write => "s2_wWrite",
        _ => "s2_wOther",
    }
}

/// `text` in lines no wider than `max_w`: at spaces and at its line ends, and a path longer
/// than a line after one of its `/` or `-`.
pub(super) fn wrap_paths(c: &mut dyn Canvas, text: &str, px: f32, max_w: i32) -> Vec<String> {
    let mut out = Vec::new();
    let lines: Vec<String> = text.split('\n').flat_map(|p| wrap(c, p, px, max_w)).collect();
    for line in lines {
        let mut cur = String::new();
        if text_width_arrows(c, &line, px) <= max_w {
            out.push(line);
            continue;
        }
        for part in line.split_inclusive(['/', '-']) {
            if !cur.is_empty() && text_width_arrows(c, &format!("{cur}{part}"), px) > max_w {
                out.push(std::mem::take(&mut cur));
            }
            cur += part;
        }
        out.push(cur);
    }
    out
}

impl<S: SystemAdapter> App<S> {
    /// The sentences about a repair: what it did and where the copy is, or that there is none.
    /// A card that could not be repaired says only where the copy is.
    fn repair_text(&self, r: &Repair, slot: Slot2) -> String {
        let copy = match &r.folder {
            Some(d) => format!("{}\nrecovery/{d}", self.tr("s2_repairCopy")),
            None => self.tr("s2_repairNoCopy"),
        };
        if !matches!(slot, Slot2::Ready) {
            return copy;
        }
        let did = match r.counts {
            Some((gone, changed)) => self.tr("s2_repair").replace("{g}", &gone.to_string()).replace("{o}", &changed.to_string()),
            None => self.tr("s2_repairUnknown"),
        };
        format!("{did} {copy}")
    }

    /// A notice about card 2: above the hints, which it never covers.
    pub(super) fn notice(&mut self, text: String, stay: Duration) {
        self.card2_notice = Some(text.clone());
        self.toast = Some((text, Instant::now() + stay));
    }

    /// Whether the notice on screen is the text of `key`.
    fn toast_is(&self, key: &'static str) -> bool {
        self.toast.as_ref().is_some_and(|(t, _)| *t == self.tr(key))
    }

    fn games_on_card_2(&self) -> usize {
        (0..self.lib.systems.len()).map(|s| self.lib.games_of(s).into_iter().filter(|g| self.lib.card(*g) == Card::Two).count()).sum()
    }

    fn count_text(&self, n: usize) -> String {
        match n {
            0 => self.tr("s2_in0"),
            1 => self.tr("s2_in1"),
            n => self.tr("s2_in").replace("{n}", &n.to_string()),
        }
    }

    /// The count of an arrived card, said once its games are listed (or after the wait for the
    /// scan), and again if a later list changes it. True when a notice shows.
    pub(super) fn arrival_tick(&mut self, now: Instant) -> bool {
        let Some(mut a) = self.arrival else { return false };
        if now >= a.end {
            self.arrival = None;
            return false;
        }
        let n = self.games_on_card_2();
        if a.said == Some(n) || (n == 0 && (a.said.is_some() || now < a.none_at)) {
            return false;
        }
        a.said = Some(n);
        self.arrival = Some(a);
        let text = self.count_text(n);
        self.notice(text, NOTICE);
        true
    }

    /// How long until the wait for the scan of an arrived card ends.
    pub(super) fn arrival_wait(&self, now: Instant) -> Option<Duration> {
        self.arrival.filter(|a| a.said.is_none()).map(|a| a.none_at.saturating_duration_since(now))
    }

    /// The state of card 2 changed (None: lume-card says nothing, which is no news of the card).
    pub(super) fn on_slot2(&mut self, seen: Option<Card2Seen>) -> bool {
        self.panel_slot2(seen.clone());
        let Some(s) = seen else { return true };
        let slot = s.card.slot;
        let old = self.card2_memory.clone();
        let repair = s.repair.as_ref().map(Repair::render);
        let was = old.settled;
        // a game lume-run closed with the card: its notice is on the screen already, and says
        // more than the card's own; still in the slot, it was not taken out but stopped reading
        let closed = std::mem::take(&mut self.card2_closed_game);
        // no notice goes on saying the card is out once it is back: it may come back by itself,
        // as after a sleep in which another device wrote it (second-card 2.5)
        if !matches!(slot, Slot2::Gone | Slot2::Absent) && self.toast_is("s2_out") {
            self.toast = None;
        }
        let out_game = self.toast_is("s2_outGame");
        let back_game = out_game && slot == Slot2::Ready;
        let lost_save = matches!(slot, Slot2::Refused(Reason::Read)) && self.card2_after_game.take().is_some_and(|t| Instant::now() < t);
        // one the player was not told of over the game: it closed before the check ended
        let unsaved = s.card.unsaved.as_ref().filter(|u| u.take(&self.runtime));
        if let Some(u) = unsaved {
            self.notice(self.tr(if u.full { "s2_fullSave" } else { "s2_doubtSave" }), super::WARN_TOAST);
            // said once only: the answer of a removal refused for this same loss does not cover it
            self.card2_asked = None;
        } else if lost_save {
            self.notice(self.tr("s2_lostSave"), super::WARN_TOAST);
        } else if (closed || out_game) && matches!(slot, Slot2::Refused(_)) {
            self.notice(self.tr("s2_errGame"), super::WARN_TOAST);
        } else if let Some(r) = s.repair.as_ref().filter(|_| repair != old.repair) {
            let mut text = self.repair_text(r, slot);
            if matches!(slot, Slot2::Refused(_)) {
                text = format!("{}\n{text}", self.tr("s2_bad"));
            }
            self.notice(text, REPAIR_NOTICE);
        } else if back_game {
            self.notice(self.tr("s2_backGame"), super::WARN_TOAST);
        } else {
            match slot {
                Slot2::Checking if old.last != Some(slot) => self.notice(self.tr("s2_checking"), NOTICE),
                // the console started from slot 2: that card is the system's, and nothing is wrong with it
                Slot2::Refused(Reason::System) => {}
                Slot2::Refused(_) if old.last != Some(slot) && was != Some(slot) => self.notice(self.tr("s2_bad"), NOTICE),
                Slot2::Safe if was.is_some_and(|w| w != Slot2::Safe) => self.notice(self.tr("s2_safe"), NOTICE),
                // taken out without being released (lume-run's notice says more of a game's card)
                Slot2::Gone | Slot2::Absent if !closed && (was == Some(Slot2::Ready) || old.last == Some(Slot2::Checking)) => self.notice(self.tr("s2_out"), NOTICE),
                _ => {}
            }
        }
        if slot == Slot2::Ready {
            // (the notice of the closed game is not written over with the count)
            if !back_game && matches!(was, Some(Slot2::Absent | Slot2::Gone | Slot2::Safe | Slot2::Refused(_) | Slot2::Failed(_))) {
                let now = Instant::now();
                self.arrival = Some(Arrival { said: None, none_at: now + self.card2_scan_wait, end: now + SCAN_WINDOW });
                // a repair is the more important notice
                if repair.is_none() {
                    self.arrival_tick(now);
                }
            }
        } else {
            self.arrival = None;
        }
        self.answer_of(&s);
        let new = Memory { last: Some(slot), settled: if passing(slot) { was } else { Some(slot) }, repair };
        if new != old {
            self.card2_memory = new;
            if let Err(e) = lume_core::atomic::write(&self.seen_file(), self.card2_memory.text().as_bytes()) {
                lume_core::log::line("lume-ui", &format!("state of card 2 not kept: {e}"));
            }
        }
        true
    }

    /// The Card panel opens: a card that died with no game open is still `ready`, so it is checked.
    /// The answer comes as any other change of the state.
    pub(super) fn check_card2(&mut self, seen: Option<&Card2Seen>) {
        if !seen.is_some_and(|s| s.card.slot == Slot2::Ready) || self.card2_checked.is_some_and(|t| t.elapsed() < CHECK_EVERY) {
            return;
        }
        match cardreq::request_in(&self.card_run, Verb::CheckCard2) {
            Ok(()) => self.card2_checked = Some(Instant::now()),
            Err(e) => lume_core::log::line("lume-ui", &format!("check-card2 request not written: {e}")),
        }
    }

    fn seen_file(&self) -> PathBuf {
        lume_core::paths::CARD2_SEEN.under(&self.runtime)
    }

    /// The answer to a request of the panel: a refusal is said, with why.
    fn answer_of(&mut self, s: &Card2Seen) {
        let Some(asked) = self.card2_asked.filter(|a| a.over != Some(s.stamp)) else { return };
        let status = if asked.verb == Verb::EjectCard2 { &s.eject } else { &s.mount };
        match status {
            Some(Status::Fail(code)) => {
                // a card refused or gone has its own notice
                if matches!(s.card.slot, Slot2::Ready | Slot2::Safe) {
                    let key = if asked.verb == Verb::EjectCard2 { "s2_inUse" } else { "s2_notUsed" };
                    let text = self.tr(key).replace("{x}", &self.tr(why_key(Reason::parse(code))));
                    self.notice(text, NOTICE);
                }
                self.card2_asked = None;
            }
            Some(Status::Ok(_)) => self.card2_asked = None,
            _ => {}
        }
    }

    /// A on "Remove card 2 safely" or "Use card 2 again": the request; what happens is what the
    /// state says next.
    pub(super) fn ask_slot2(&mut self, verb: Verb) {
        let over = cardreq::read_card2_seen(&self.card_run).map(|s| s.stamp);
        match cardreq::request_in(&self.card_run, verb) {
            Ok(()) => self.card2_asked = Some(Asked { verb, over }),
            Err(e) => {
                lume_core::log::line("lume-ui", &format!("{} request not written: {e}", verb.name()));
                self.notice(self.tr("s2_noService"), NOTICE);
            }
        }
    }

    /// The question before card 2 is formatted: how many games and saves it has, or that it could not
    /// be read.
    pub(super) fn format_text(&self) -> String {
        let Some(ci) = &self.card_info else { return String::new() };
        let size = ci.card2.map_or_else(String::new, |b| super::gb_text(b, &self.settings.language));
        let saves = ci.slot2.as_ref().filter(|s| s.answers()).and_then(|_| {
            // in a thread: a card that fails may take long to answer
            let (tx, rx) = std::sync::mpsc::channel();
            let dir = self.dirs.root(Card::Two).saves();
            std::thread::spawn(move || tx.send(if dir.exists() { count_files(&dir) } else { Some(0) }));
            rx.recv_timeout(COUNT_WAIT).ok().flatten()
        });
        match saves {
            Some(n) => {
                let saves = format!("{n} {}", self.tr(if n == 1 { "fmt2_save" } else { "fmt2_saves" }));
                self.tr("fmt2_ask").replace("{x}", &size).replace("{g}", &self.games_count(self.games_on_card_2())).replace("{s}", &saves)
            }
            None => self.tr("fmt2_ask_blind").replace("{x}", &size),
        }
    }

    /// A question about erasing card 2 is only answered for the card it was asked about.
    fn drop_card2_question(&mut self, now: Option<&Card2Seen>) {
        let asked = self.system.and_then(|m| m.confirm).is_some_and(|c| matches!(c.kind, ConfirmKind::Card2 | ConfirmKind::Format2));
        let what = |s: &Card2Seen| (s.card.slot, s.card.size, s.card.mark.clone());
        if asked && self.card_info.as_ref().and_then(|ci| ci.slot2.as_ref()).map(what) != now.map(what) {
            self.system = None;
        }
    }

    /// The Card panel on screen follows the card.
    fn panel_slot2(&mut self, seen: Option<Card2Seen>) {
        self.drop_card2_question(seen.as_ref());
        if self.card_info.is_none() {
            return;
        }
        let card2 = self.sys.card2();
        let free = seen.as_ref().filter(|s| s.answers()).and_then(|_| self.sys.card2_free());
        let done = self.read_card2_done();
        let format = format_done(seen.as_ref());
        let Some(ci) = &mut self.card_info else { return };
        let held = self.panel_focus.and_then(|f| ci.actions().get(f).copied());
        (ci.slot2, ci.card2, ci.card2_free, ci.card2_done, ci.format_done) = (seen, card2, free, done, format);
        // the focus stays on the same action; "Remove" and "Use again" are the same line
        let actions = ci.actions();
        let is_release = |a: &CardAction| matches!(a, CardAction::Eject | CardAction::UseAgain);
        let release = actions.iter().position(is_release);
        let on_release = held.is_some_and(|a| is_release(&a)) || (ci.release_held && held == Some(CardAction::Optimize));
        ci.release_held = on_release && release.is_none();
        self.panel_focus = self.panel_focus.map(|f| match held {
            _ if on_release => release.unwrap_or(0),
            Some(a) => actions.iter().position(|x| *x == a).unwrap_or_else(|| f.min(actions.len() - 1)),
            None => f.min(actions.len() - 1),
        });
    }

    /// The line of card 2 under "Free space": its label, its value and whether it is a fault.
    pub(super) fn slot2_line(&self, ci: &CardPanel, lang: &str) -> Option<(String, String, bool)> {
        let row = |value: &'static str, bad| Some((self.tr("s2_row"), self.tr(value), bad));
        match ci.slot2.as_ref()?.card.slot {
            Slot2::Ready => Some((self.tr("s2_free"), ci.card2_free.map_or_else(|| "—".into(), |b| super::size_text(b, lang)), false)),
            Slot2::Mounting => row("s2_rMounting", false),
            Slot2::Checking => row("s2_rChecking", false),
            Slot2::Ejecting => row("s2_rEjecting", false),
            Slot2::Installing => row("s2_rInstalling", false),
            Slot2::Formatting(..) => row("s2_rFormatting", false),
            Slot2::Safe => row("s2_rSafe", false),
            Slot2::Refused(r) => row(short_key(r), r != Reason::System),
            Slot2::Failed(_) => row("s2_rFailed", true),
            Slot2::Absent | Slot2::Gone => None,
        }
    }

    /// What the panel says at its foot about card 2 with the focus elsewhere: a repair, or why
    /// it is not used.
    pub(super) fn slot2_note(&self, ci: &CardPanel) -> Option<String> {
        let s = ci.slot2.as_ref()?;
        let why = match s.card.slot {
            Slot2::Refused(r) => Some(self.tr(note_key(r))),
            Slot2::Failed(_) => Some(self.tr("s2_rFailedNote")),
            Slot2::Ready => None,
            _ => return None,
        };
        let repair = s.repair.as_ref().map(|r| self.repair_text(r, s.card.slot));
        let text = [why, repair].into_iter().flatten().collect::<Vec<_>>().join("\n");
        (!text.is_empty()).then_some(text)
    }
}
