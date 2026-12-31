//! The Storage app (openspec second-card 4.3, D7 to D10; the prototype `src/storage.js`,
//! `?tela=arm-*`): the games, the saves and the save states of each card, and copying, moving and
//! removing one of them.
//!
//! - Home (the room of each card; Games, Saves, Save states), then the consoles, then the items, then
//!   the sheet of one item. ◀▶ picks the card, X orders by size.
//! - Every action asks first: the action on top, Cancel below with the focus. The answer yes does
//!   exactly the plan that was shown.
//! - Nothing here waits for a card: the asks and the jobs run in [`crate::storage::Hands`], and the
//!   answer to a question the player left is dropped by its number.
//! - While a job runs its sheet takes every button (B asks whether to stop, the job goes on
//!   meanwhile), no menu nor invitation opens, and the console does not sleep.

use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::Arc;
use std::time::{Duration, Instant};

use lume_core::cardjob::{JobError, Phase, Progress};
use lume_core::catalog::Catalog;
use lume_core::gamefiles::{Note, Refused};
use lume_core::gameid::{is_port, Card};

use super::{text_arrows, text_width_arrows, wrap, App, Screen, NAV_UD};
use crate::canvas::{Align, Canvas, Color, Rect};
use crate::input::Action;
use crate::library::{alphabetical, Card2Key};
use crate::marked::{self, Look, Weight};
use crate::storage::{self, Answer, Details, Fail, Hands, Item, Kind, Planned, Source, Work};
use crate::system::SystemAdapter;

/// Rows of a list in sight.
const ROWS: usize = 8;
/// An answer that takes less than this shows no "Reading…".
const READING_AFTER: Duration = Duration::from_millis(250);

#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
enum At {
    #[default]
    Home,
    Systems,
    Items,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Opt {
    Copy,
    Move,
    /// another copy on the same card
    Twin,
    Old,
    Delete,
    All,
    GameOnly,
    Yes,
    No,
}

/// What the sheet asks.
#[derive(Debug, Clone, PartialEq, Eq)]
enum Ask {
    Actions,
    /// the game only, or all of it
    Delete,
    /// yes does this
    Do(Work),
    Note,
}

/// The sheet of the focused item, its texts ready.
#[derive(Debug, Clone)]
struct Sheet {
    ask: Ask,
    title: String,
    /// the card after the title, when there are two
    mark: Option<&'static str>,
    text: Vec<String>,
    warn: Vec<String>,
    opts: Vec<(Opt, String)>,
    focus: usize,
}

struct Running {
    title: String,
    name: String,
    /// what is said when it ends
    done: String,
    copy: bool,
    to: Card,
    cards: Vec<Card>,
    progress: Option<Progress>,
    stop: Arc<AtomicBool>,
    /// "Stop?", with the focus on 0 "Stop" or 1 "Continue"
    ask: Option<usize>,
}

#[derive(Default)]
pub struct StorageUi {
    hands: Hands,
    catalog: Option<Arc<Catalog>>,
    /// the number of the last question; and when it was asked, while its answer did not come
    seq: u64,
    asked: Option<Instant>,
    at: At,
    kind: Option<Kind>,
    focus: usize,
    top: usize,
    system: String,
    card: Option<Card>,
    by_size: bool,
    room: Vec<(Card, u64, u64)>,
    /// the games of the console, or every save or state; None: being read
    items: Option<Arc<Vec<Item>>>,
    /// the sizes of the games came
    weighed: bool,
    details: Details,
    sheet: Option<Sheet>,
    work: Option<Running>,
    /// what a move took to the other card, as it is there: the focus goes with it, until a button
    moved: Option<Item>,
}

/// "412 MB", "1,4 GB", "128 KB".
fn size_text(bytes: u64, lang: &str) -> String {
    let b = bytes as f64;
    let (v, unit) = if b >= 1e9 { (b / 1e9, "GB") } else if b >= 1e6 { (b / 1e6, "MB") } else { ((b / 1e3).max(if bytes > 0 { 1.0 } else { 0.0 }), "KB") };
    let t = if unit == "KB" || v >= 100.0 { format!("{v:.0} {unit}") } else { format!("{v:.1} {unit}") };
    if lang == "en" { t } else { t.replace('.', ",") }
}

fn other(card: Card) -> Card {
    if card == Card::One { Card::Two } else { Card::One }
}

/// The name of a copy inside a sentence.
fn short(name: &str) -> String {
    if name.chars().count() <= 26 {
        return name.into();
    }
    // the end of the name has the number that tells the copy from the other
    let tail = name.rsplit_once(' ').map(|(_, t)| t).filter(|t| t.chars().count() <= 4).map(|t| format!(" {t}")).unwrap_or_default();
    format!("{}…{tail}", name.chars().take(20).collect::<String>().trim_end())
}

impl<S: SystemAdapter> App<S> {
    /// The work goes to threads from now on; `tell` gets the answers ([`super::Ev::Storage`]) and
    /// `before` runs in the thread of a job, first: false, and nothing is done. Without this call (the tests, a screenshot) it is
    /// done where it is asked.
    pub fn storage_apart(&mut self, tell: impl Fn(Answer) + Send + Sync + 'static, before: impl Fn() -> bool + Send + Sync + 'static) {
        self.storage.hands = Hands::apart(tell, before);
    }

    pub(super) fn storage_working(&self) -> bool {
        self.storage.work.is_some()
    }

    pub(super) fn storage_asking(&self) -> bool {
        self.screen == Screen::Storage && self.storage.sheet.is_some()
    }

    fn source(&mut self) -> Source {
        let catalog = self.storage.catalog.get_or_insert_with(|| Arc::new(self.catalog.clone())).clone();
        Source {
            catalog,
            arch: self.arch.clone(),
            one: self.dirs.storage.clone(),
            two: self.dirs.storage2.clone(),
            config: self.ra_cfg.with_file_name("config"),
            service: self.card_run.clone(),
            game_lock: lume_core::paths::GAME_LOCK.under(&self.runtime),
        }
    }

    fn two(&self) -> bool {
        self.lib.card2().is_some()
    }

    fn two_key(&self) -> Option<Card2Key> {
        self.lib.card2().map(|l| l.key().clone())
    }

    // ---- what the threads are asked ----

    /// Ends the jobs a power cut left (`lume_core::cardjob`), before anybody uses what they left. After
    /// the first frame, and when card 2 arrives.
    pub fn storage_recover(&mut self) {
        let (src, two) = (self.source(), self.two());
        self.storage.hands.job(false, move |tell| {
            if storage::recover(&src, two) {
                tell(Answer::Recovered);
            }
        });
        self.storage_pump();
    }

    fn next_question(&mut self) -> u64 {
        self.storage.seq += 1;
        self.storage.asked = Some(Instant::now());
        self.storage.seq
    }

    fn ask_room(&mut self) {
        let (src, two) = (self.source(), self.two());
        self.storage.hands.ask(move |tell| tell(Answer::Room(storage::rooms(&src, two))));
    }

    /// Reads the list of the screen again; what is shown stays until it comes.
    fn ask_items(&mut self) {
        let Some(kind) = self.storage.kind else { return };
        let (src, two) = (self.source(), self.two());
        if kind == Kind::Games {
            if self.storage.at != At::Items {
                return; // the consoles and their counts are in memory
            }
            let items = self.games_of_system();
            let old = self.storage.items.take();
            // the sizes already known stay while the others are read
            let items: Vec<Item> = items
                .into_iter()
                .map(|mut i| {
                    i.size = old.iter().flat_map(|o| o.iter()).find(|o| same(o, &i)).map_or(0, |o| o.size);
                    i
                })
                .collect();
            self.storage.items = Some(Arc::new(items.clone()));
            let seq = self.next_question();
            self.storage.asked = None;
            self.storage.hands.ask(move |tell| tell(Answer::Items { seq, items: Arc::new(storage::weigh(&src, items)) }));
        } else {
            let seq = self.next_question();
            self.storage.hands.ask(move |tell| tell(Answer::Items { seq, items: Arc::new(storage::saved(&src, kind, two)) }));
        }
    }

    fn ask_details(&mut self, item: Item) {
        let Some(kind) = self.storage.kind else { return };
        let (src, two, seq) = (self.source(), self.two(), self.next_question());
        self.storage.hands.ask(move |tell| tell(Answer::Details { seq, details: storage::details(&src, &item, kind, two) }));
    }

    fn ask_plan(&mut self, item: Item, to: Card, moving: bool) {
        let Some(kind) = self.storage.kind else { return };
        let (src, two, seq) = (self.source(), self.two_key(), self.next_question());
        self.storage.hands.ask(move |tell| tell(Answer::Planned { seq, planned: Box::new(storage::plan(&src, &item, kind, to, moving, two.as_ref())) }));
    }

    fn start_work(&mut self, work: Work) {
        let run = match &work {
            Work::Copy(p) => {
                let title = self.with_card(if p.moving { "st_moving" } else { "st_copying" }, p.to);
                let done = self.with_card(if p.moving { "st_moved" } else { "st_copied" }, p.to);
                Running { title, name: p.item.name.clone(), done, copy: true, to: p.to, cards: vec![p.to, p.item.card], progress: None, stop: Default::default(), ask: None }
            }
            Work::Delete { item, .. } | Work::OldSave(item) => {
                let done = self.tr(if matches!(work, Work::Delete { .. }) { "st_removed" } else { "st_oldDone" });
                Running { title: self.tr("st_wait"), name: item.name.clone(), done, copy: false, to: item.card, cards: vec![item.card], progress: None, stop: Default::default(), ask: None }
            }
        };
        self.storage.moved = match &work {
            Work::Copy(p) if p.moving => {
                let mut m = Item { card: p.to, ..p.item.clone() };
                // the name and the slot it has there
                if self.storage.kind == Some(Kind::Games) {
                    m.path = p.plan.path.clone();
                }
                if let (Some(s), Some((_, slot))) = (&mut m.state, p.plan.slots.first()) {
                    s.0 = slot.clone();
                }
                Some(m)
            }
            _ => None,
        };
        let (src, two, stop) = (self.source(), self.two_key(), run.stop.clone());
        self.storage.work = Some(run);
        self.storage.hands.job(true, move |tell| {
            let result = storage::run(&src, &work, two.as_ref(), &stop, &mut |p| tell(Answer::Progress(p)));
            tell(Answer::Done(result));
        });
    }

    /// The answers of the work done here, without threads.
    fn storage_pump(&mut self) {
        while !self.storage.hands.ready.is_empty() {
            for a in std::mem::take(&mut self.storage.hands.ready) {
                self.storage_answer(a);
            }
        }
    }

    // ---- what they answer ----

    /// True when the screen must be drawn again.
    pub(super) fn storage_answer(&mut self, a: Answer) -> bool {
        let here = self.screen == Screen::Storage;
        let current = |me: &mut Self, seq: u64| {
            let now = here && seq == me.storage.seq;
            if now {
                me.storage.asked = None;
            }
            now
        };
        match a {
            Answer::Room(v) => {
                self.storage.room = v;
                here && self.storage.at == At::Home
            }
            Answer::Items { seq, items } => {
                if !current(self, seq) {
                    return false;
                }
                self.storage.weighed = true;
                self.keep_focus(|me| me.storage.items = Some(items));
                true
            }
            Answer::Details { seq, details } => {
                if !current(self, seq) {
                    return false;
                }
                self.storage.details = details;
                if let Some(item) = self.focused_item() {
                    // a question about it would leave out what the card did not tell
                    let sheet = if self.storage.details.unread { self.failure(&Fail::Refused(Refused::Read(std::io::ErrorKind::Other)), true, item.card) } else { self.actions(&item) };
                    self.storage.sheet = Some(sheet);
                }
                true
            }
            Answer::Planned { seq, planned } => {
                if !current(self, seq) {
                    return false;
                }
                self.storage.sheet = Some(match *planned {
                    Ok(p) => self.question(p),
                    Err(f) => {
                        let to = self.focused_item().map_or(Card::Two, |i| if self.two() { other(i.card) } else { i.card });
                        self.failure(&f, true, to)
                    }
                });
                true
            }
            Answer::Progress(p) => {
                let Some(w) = &mut self.storage.work else { return false };
                w.progress = Some(p);
                here
            }
            Answer::Done(result) => {
                self.work_done(result);
                true
            }
            Answer::Recovered => {
                self.lists_changed();
                true
            }
        }
    }

    fn work_done(&mut self, result: Result<(), Fail>) {
        let Some(w) = self.storage.work.take() else { return };
        // the games that live by the clock were stopped for it
        self.start_live = true;
        self.last_input = Instant::now();
        if result.is_err() {
            self.storage.moved = None;
        }
        match result {
            Ok(()) => {
                self.toast = Some((w.done, Instant::now() + super::TOAST));
                if w.cards.contains(&Card::One) {
                    // the choices of a game in power.conf came or went
                    let _ = lume_core::power::send_to(&self.power_fifo, &lume_core::power::Message::Reload);
                }
            }
            Err(Fail::Job(JobError::Cancelled)) => self.toast_key("st_stopped"),
            Err(f) => self.storage.sheet = Some(self.failure(&f, w.copy, w.to)),
        }
        self.lists_changed();
        // an invitation that came meanwhile
        let link = self.link.take();
        self.link_update(link);
    }

    /// The lists of card 1 again if they changed (card 2's come with the thread that follows it), and
    /// what this screen shows.
    fn lists_changed(&mut self) {
        if self.lib.changed() {
            self.reload_library();
        }
        self.storage_refresh();
    }

    /// The games of a card changed: the list again, the focus on its item.
    pub(super) fn storage_refresh(&mut self) {
        if self.screen != Screen::Storage {
            return;
        }
        self.ask_room();
        // (a question on its way is about the item: its answer comes first, and stays right)
        if self.storage.asked.is_none() || self.storage.sheet.is_none() {
            self.keep_focus(|me| me.ask_items());
        }
        self.storage_pump();
    }

    /// Card 2 came, or left: no question about the cards as they were stays, and the filter goes.
    pub(super) fn storage_card2_changed(&mut self) {
        self.storage.card = None;
        if self.storage.work.is_none() && self.storage.sheet.as_ref().is_some_and(|s| s.ask != Ask::Note) {
            self.storage.sheet = None;
        }
        if self.storage.asked.take().is_some() {
            self.storage.seq += 1;
        }
    }

    // ---- the lists ----

    fn games_of_system(&self) -> Vec<Item> {
        let Some(s) = self.lib.system_index(&self.storage.system) else { return Vec::new() };
        let item = |g| Item { card: self.lib.card(g), system: self.storage.system.clone(), path: self.lib.path(g).into(), name: self.lib.name(g).into(), size: 0, state: None };
        self.lib.games_of(s).into_iter().map(item).collect()
    }

    fn in_filter(&self, card: Card) -> bool {
        self.storage.card.is_none_or(|c| c == card)
    }

    /// The consoles of the list: id, name and how many items.
    fn systems(&self) -> Vec<(String, String, usize)> {
        if self.storage.kind == Some(Kind::Games) {
            let count = |s: usize| self.lib.games_of(s).into_iter().filter(|g| self.in_filter(self.lib.card(*g))).count();
            return (0..self.lib.systems.len()).map(|s| (self.lib.systems[s].id.clone(), self.lib.systems[s].name.clone(), count(s))).filter(|x| x.2 > 0).collect();
        }
        let items = self.storage.items.iter().flat_map(|i| i.iter()).filter(|i| self.in_filter(i.card));
        let mut n = std::collections::BTreeMap::<&str, usize>::new();
        items.for_each(|i| *n.entry(&i.system).or_default() += 1);
        let mut v: Vec<(String, String, usize)> = n.into_iter().map(|(id, n)| (id.into(), self.catalog.system(id).map_or(id, |s| &s.name).into(), n)).collect();
        v.sort_by(|a, b| alphabetical(&a.1, &b.1));
        v
    }

    fn items(&self) -> Vec<Item> {
        let mut v: Vec<Item> = self.storage.items.iter().flat_map(|i| i.iter()).filter(|i| i.system == self.storage.system && self.in_filter(i.card)).cloned().collect();
        storage::sort(&mut v, self.storage.by_size);
        v
    }

    fn focused_item(&self) -> Option<Item> {
        (self.storage.at == At::Items).then(|| self.items().into_iter().nth(self.storage.focus)).flatten()
    }

    fn rows(&self) -> usize {
        match self.storage.at {
            At::Home => Kind::ALL.len(),
            At::Systems => self.systems().len(),
            At::Items => self.items().len(),
        }
    }

    /// Changes the lists and puts the focus back on its row, or on the one that took its place. A list
    /// that has nothing left, on any card, goes back to the one before.
    fn keep_focus(&mut self, change: impl FnOnce(&mut Self)) {
        let item = self.focused_item();
        let system = (self.storage.at == At::Systems).then(|| self.systems().into_iter().nth(self.storage.focus)).flatten();
        change(self);
        let at = match (item, system) {
            (Some(i), _) => self.items().iter().position(|x| same(x, &i)),
            (_, Some(s)) => self.systems().iter().position(|x| x.0 == s.0),
            _ => None,
        };
        // what was moved is followed to its new card, whichever of the two lists comes first
        let moved = self.storage.moved.as_ref().and_then(|m| self.items().iter().position(|x| same(x, m)));
        self.storage.focus = moved.or(at).unwrap_or(self.storage.focus).min(self.rows().saturating_sub(1));
        let left = self.storage.items.iter().flat_map(|i| i.iter()).any(|i| i.system == self.storage.system);
        if self.storage.at == At::Items && !left {
            self.back_to_systems();
        }
        self.keep_in_sight();
    }

    fn keep_in_sight(&mut self) {
        let ui = &mut self.storage;
        ui.top = ui.top.clamp((ui.focus + 1).saturating_sub(ROWS), ui.focus);
    }

    fn back_to_systems(&mut self) {
        self.storage.at = At::Systems;
        let id = self.storage.system.clone();
        let v = self.systems();
        self.storage.focus = v.iter().position(|x| x.0 == id).unwrap_or(0);
        self.storage.top = 0;
        self.keep_in_sight();
    }

    // ---- buttons ----

    pub(super) fn open_storage(&mut self) {
        let ui = &mut self.storage;
        (ui.at, ui.focus, ui.top, ui.card, ui.by_size, ui.sheet, ui.items) = (At::Home, 0, 0, None, false, None, None);
        ui.asked = None;
        ui.seq += 1;
        self.screen = Screen::Storage;
        self.ask_room();
        self.storage_pump();
    }

    pub(super) fn storage_input(&mut self, a: Action) {
        self.storage_key(a);
        self.storage_pump();
    }

    fn storage_key(&mut self, a: Action) {
        // from here on the focus is the player's
        self.storage.moved = None;
        // an answer about an item is on its way: B gives it up
        if self.storage.at == At::Items && self.storage.asked.is_some() {
            if a == Action::B {
                self.storage.asked = None;
                self.storage.seq += 1;
            }
            return;
        }
        if let Some(s) = self.storage.sheet.take() {
            self.storage.sheet = self.sheet_key(s, a);
            return;
        }
        let n = self.rows();
        match a {
            Action::Up if n > 0 => self.storage.focus = (self.storage.focus + n - 1) % n,
            Action::Down if n > 0 => self.storage.focus = (self.storage.focus + 1) % n,
            Action::L1 => self.storage.focus = self.storage.focus.saturating_sub(ROWS),
            Action::R1 => self.storage.focus = (self.storage.focus + ROWS).min(n.saturating_sub(1)),
            Action::Left | Action::Right if self.two() && self.storage.at != At::Home => {
                let order = [None, Some(Card::One), Some(Card::Two)];
                let i = order.iter().position(|c| *c == self.storage.card).unwrap_or(0);
                self.storage.card = order[(i + if a == Action::Right { 1 } else { 2 }) % 3];
                self.storage.focus = 0;
            }
            Action::X if self.storage.at == At::Items => {
                self.storage.by_size = !self.storage.by_size;
                self.storage.focus = 0;
            }
            Action::B => match self.storage.at {
                At::Home => self.screen = Screen::Dock,
                At::Systems => {
                    self.storage.at = At::Home;
                    self.storage.focus = Kind::ALL.iter().position(|k| Some(*k) == self.storage.kind).unwrap_or(0);
                    self.storage.items = None;
                    self.storage.asked = None;
                    self.storage.seq += 1;
                    self.ask_room();
                }
                At::Items => self.back_to_systems(),
            },
            Action::A => match self.storage.at {
                At::Home => {
                    self.storage.kind = Kind::ALL.get(self.storage.focus).copied();
                    self.storage.at = At::Systems;
                    (self.storage.focus, self.storage.items) = (0, None);
                    self.ask_items();
                }
                At::Systems => {
                    let Some((id, ..)) = self.systems().into_iter().nth(self.storage.focus) else { return };
                    self.storage.system = id;
                    self.storage.at = At::Items;
                    self.storage.focus = 0;
                    if self.storage.kind == Some(Kind::Games) {
                        (self.storage.items, self.storage.weighed) = (None, false);
                        self.ask_items();
                    }
                }
                At::Items => {
                    let Some(item) = self.focused_item() else { return };
                    if is_port(&item.system) {
                        self.storage.sheet = Some(self.note(self.tr("st_fPort"), self.tr("st_fPortT")));
                    } else {
                        self.ask_details(item);
                    }
                }
            },
            _ => {}
        }
        self.keep_in_sight();
    }

    /// A button with a sheet open; the sheet to keep.
    fn sheet_key(&mut self, mut s: Sheet, a: Action) -> Option<Sheet> {
        let n = s.opts.len();
        let (opt, item) = (s.opts.get(s.focus).map(|o| o.0), self.focused_item());
        match a {
            Action::Up => s.focus = (s.focus + n - 1) % n,
            Action::Down => s.focus = (s.focus + 1) % n,
            Action::B if matches!(s.ask, Ask::Actions | Ask::Note) => return None,
            Action::B => return item.map(|i| self.actions(&i)),
            Action::A => {
                let item = item?;
                return match (s.ask, opt?) {
                    (Ask::Note, _) => None,
                    (Ask::Do(work), Opt::Yes) => {
                        self.start_work(work);
                        None
                    }
                    (_, Opt::Copy | Opt::Move) => {
                        self.ask_plan(item.clone(), other(item.card), opt == Some(Opt::Move));
                        // the sheet stays under the wait, and is the one B goes back to
                        Some(self.actions(&item)).map(|k| Sheet { focus: s.focus, ..k })
                    }
                    (_, Opt::Twin) => {
                        self.ask_plan(item.clone(), item.card, false);
                        Some(self.actions(&item)).map(|k| Sheet { focus: s.focus, ..k })
                    }
                    (_, Opt::Old) => {
                        let text = vec![self.tr("st_oldNote")];
                        Some(self.yes_no(self.tr("st_oldAsk"), text, Vec::new(), self.tr("st_oldYes"), Work::OldSave(item)))
                    }
                    (_, Opt::Delete) if self.storage.kind == Some(Kind::Games) => Some(self.delete_what(&item)),
                    (_, Opt::Delete | Opt::All) => Some(self.delete_sure(&item, true)),
                    (_, Opt::GameOnly) => Some(self.delete_sure(&item, false)),
                    (_, Opt::Yes | Opt::No) => Some(self.actions(&item)),
                };
            }
            _ => {}
        }
        Some(s)
    }

    /// A button while a job runs.
    pub(super) fn storage_work_key(&mut self, a: Action) {
        let Some(w) = &mut self.storage.work else { return };
        match (w.ask, a) {
            // (told to stop, it ends when the card has written what it was given)
            (None, Action::B) if w.copy && !w.stop.load(Ordering::Relaxed) => w.ask = Some(1),
            (Some(_), Action::Up) => w.ask = Some(0),
            (Some(_), Action::Down) => w.ask = Some(1),
            (Some(_), Action::B) => w.ask = None,
            (Some(f), Action::A) => {
                w.ask = None;
                if f == 0 {
                    w.stop.store(true, Ordering::Relaxed);
                }
            }
            _ => {}
        }
    }

    // ---- the sheets ----

    fn with_card(&self, key: &'static str, card: Card) -> String {
        self.texts.n(key, card.name())
    }

    fn size(&self, bytes: u64) -> String {
        size_text(bytes, &self.settings.language)
    }

    /// The save and the states of the game, in words.
    fn belongings(&self) -> Vec<String> {
        let d = &self.storage.details;
        let states = (d.states > 0).then(|| self.texts.n(if d.states == 1 { "st_wState" } else { "st_wStates" }, d.states));
        d.save.then(|| self.tr("st_wSave")).into_iter().chain(states).collect()
    }

    fn mark(&self, item: &Item) -> Option<&'static str> {
        self.two().then(|| item.card.sd())
    }

    /// The name of an item in a sentence: with its slot and its card.
    fn named(&self, item: &Item) -> String {
        let slot = item.state.as_ref().map(|s| format!(" · {}", self.slot_name(&s.0))).unwrap_or_default();
        let card = self.mark(item).map(|m| format!(" ({m})")).unwrap_or_default();
        format!("{}{slot}{card}", item.name)
    }

    fn actions(&self, item: &Item) -> Sheet {
        let mut opts = Vec::new();
        if self.two() {
            opts.push((Opt::Copy, self.with_card("st_copyTo", other(item.card))));
            opts.push((Opt::Move, self.with_card("st_moveTo", other(item.card))));
        }
        if self.storage.kind == Some(Kind::Games) {
            opts.push((Opt::Twin, self.with_card("st_copyHere", item.card)));
        }
        if self.storage.details.old {
            opts.push((Opt::Old, self.tr("st_oldBack")));
        }
        opts.push((Opt::Delete, self.tr("st_del")));
        let mut what = vec![self.catalog.system(&item.system).map_or(&item.system, |s| &s.name).clone(), self.size(item.size)];
        if let Some((key, date)) = &item.state {
            what.push(self.slot_name(key));
            what.extend(date.map(|d| d.short()));
        }
        if self.storage.kind == Some(Kind::Games) {
            what.extend(self.belongings());
        }
        Sheet { ask: Ask::Actions, title: item.name.clone(), mark: self.mark(item), text: vec![what.join(" · ")], warn: Vec::new(), opts, focus: 0 }
    }

    fn note(&self, title: String, text: String) -> Sheet {
        Sheet { ask: Ask::Note, title, mark: None, text: vec![text], warn: Vec::new(), opts: vec![(Opt::Yes, self.tr("st_ok"))], focus: 0 }
    }

    fn yes_no(&self, title: String, text: Vec<String>, warn: Vec<String>, yes: String, work: Work) -> Sheet {
        Sheet { ask: Ask::Do(work), title, mark: None, text, warn, opts: vec![(Opt::Yes, yes), (Opt::No, self.tr("no"))], focus: 1 }
    }

    fn delete_what(&self, item: &Item) -> Sheet {
        let opts = vec![(Opt::All, self.tr("st_delAll")), (Opt::GameOnly, self.tr("st_delGame")), (Opt::No, self.tr("no"))];
        Sheet { ask: Ask::Delete, title: self.tr("st_delAsk"), mark: None, text: vec![self.named(item), self.tr("st_delNote")], warn: Vec::new(), opts, focus: 2 }
    }

    /// The last question before something is deleted: what goes, and what stays.
    fn delete_sure(&self, item: &Item, all: bool) -> Sheet {
        let kind = self.storage.kind.unwrap_or(Kind::Games);
        let (mut text, mut warn) = (vec![self.named(item)], Vec::new());
        let title = match kind {
            Kind::Games => {
                let (more, d) = (self.belongings(), &self.storage.details);
                let goes = all && !d.others;
                let gone: Vec<String> = std::iter::once(self.tr("st_wGame")).chain(more.iter().filter(|_| goes).cloned()).collect();
                text.push(self.with_card("st_delGone", item.card).replace("{w}", &gone.join(", ")));
                if !goes && !more.is_empty() {
                    text.push(self.tr("st_delStay").replace("{w}", &more.join(", ")));
                }
                if all && d.others {
                    warn.push(self.tr("st_delOther"));
                } else if all && d.unknown {
                    warn.push(self.tr("st_delUnknown"));
                } else if all && d.shared {
                    warn.push(self.tr("st_delShared"));
                }
                self.tr(if all { "st_delAllAsk" } else { "st_delGameAsk" })
            }
            Kind::Saves => self.tr("st_delSave"),
            Kind::States => self.tr("st_delState"),
        };
        text.push(self.tr("st_delOne"));
        self.yes_no(title, text, warn, self.tr("st_del"), Work::Delete { item: item.clone(), kind, all })
    }

    /// The question before a copy or a move: what goes, the room, and what the player should know.
    fn question(&self, p: Planned) -> Sheet {
        let kind = self.storage.kind.unwrap_or(Kind::Games);
        let has = |f: fn(&Note) -> bool| p.plan.notes.iter().any(f);
        let mut text = Vec::new();
        match kind {
            Kind::Games => {
                let stays = has(|n| matches!(n, Note::SharedSave | Note::SaveUnknown | Note::SaveElsewhere));
                text.push(self.tr(if stays { "st_goesNoSave" } else { "st_goes" }));
            }
            Kind::Saves => {}
            Kind::States => text.extend(p.plan.slots.first().map(|(_, to)| match crate::slots::shown_number(to) {
                Some(n) => self.with_card("st_slot", p.to).replace("{s}", &n.to_string()),
                None => self.with_card("st_slotAuto", p.to),
            })),
        }
        text.push(self.with_card("st_room", p.to).replace("{x}", &self.size(p.plan.bytes())).replace("{y}", &self.size(p.free)));
        if p.moving {
            text.push(self.tr("st_moveSafe"));
        }
        // the ones that matter most first: three at most fit
        let rank = |n: &Note| match n {
            Note::SharedSave => 0,
            Note::SaveUnknown => 1,
            Note::SaveElsewhere => 2,
            Note::StatesLeft(_) => 3,
            Note::SaveStays => 4,
            Note::SaveKept => 5,
            Note::Parent => 6,
            Note::SharedExtra => 7,
        };
        let mut notes: Vec<&Note> = p.plan.notes.iter().collect();
        notes.sort_by_key(|n| rank(n));
        let mut warn: Vec<String> = notes
            .into_iter()
            .map(|n| match n {
                Note::SharedSave => self.tr(if p.moving { "st_commonMove" } else { "st_common" }),
                Note::SaveUnknown => self.tr("st_nUnknown"),
                Note::SaveElsewhere => self.tr("st_nElse"),
                Note::StatesLeft(1) => self.tr("st_nState"),
                Note::StatesLeft(n) => self.texts.n("st_nStates", n),
                Note::SaveStays => self.with_card("st_nStays", p.item.card),
                Note::SaveKept => self.with_card("st_over", p.to),
                Note::Parent => self.tr("st_nParent"),
                Note::SharedExtra => self.tr("st_nExtra"),
            })
            .collect();
        if p.plan.numbered {
            warn.insert(warn.len().min(2), self.tr("st_number").replace("{x}", &short(&p.plan.name)));
        }
        warn.truncate(3);
        let over = kind == Kind::Saves && has(|n| *n == Note::SaveKept);
        let yes = self.tr(match (p.moving, over) {
            (false, false) => "st_copy",
            (false, true) => "st_replace",
            (true, false) => "st_move",
            (true, true) => "st_moveReplace",
        });
        let title = self.with_card(if p.to == p.item.card { "st_askHere" } else if p.moving { "st_askMove" } else { "st_askCopy" }, p.to);
        self.yes_no(title, text, warn, yes, Work::Copy(p))
    }

    /// Why it was not done. `copy`: it was a copy or a move, which leaves everything as it was.
    fn failure(&self, f: &Fail, copy: bool, to: Card) -> Sheet {
        let (title, text) = match f {
            Fail::Job(JobError::NoRoom(n)) => ("st_fRoom", self.tr("st_fRoomT").replace("{x}", &self.size(*n))),
            Fail::Job(JobError::TooBig) => ("st_fFat", self.tr("st_fFatT")),
            Fail::Job(JobError::Differs) => ("st_fVerify", self.tr("st_fVerifyT")),
            Fail::Job(JobError::Kept) => ("st_fKept", self.tr("st_fKeptT")),
            Fail::Job(JobError::Taken) if copy => ("st_fTaken", self.tr("st_fTakenT")),
            Fail::Job(JobError::Unfinished(_)) if !copy => ("st_fDel", self.tr("st_fDelT")),
            Fail::Job(JobError::Unfinished(_)) => ("st_fEnd", self.tr("st_fEndT")),
            Fail::Unfinished | Fail::Job(JobError::To(std::io::ErrorKind::ResourceBusy)) => ("st_fBefore", self.tr("st_fBeforeT")),
            Fail::Gone => {
                let text = self.tr(if copy { "st_fOutT" } else { "st_fDelT" });
                return self.note(self.with_card("st_fOut", Card::Two), text);
            }
            Fail::Busy => ("st_fBusy", self.tr("st_fBusyT")),
            Fail::Nothing => ("st_fNone", self.tr("st_fNoneT")),
            Fail::Slots => ("st_fSlot", self.tr("st_fSlotT")),
            Fail::Refused(Refused::Twin) => ("st_fTwin", self.tr("st_fTwinT")),
            Fail::Refused(Refused::Port) => ("st_fPort", self.tr("st_fPortT")),
            Fail::Refused(Refused::Outside) => ("st_fOutside", self.tr("st_fOutsideT")),
            Fail::Refused(Refused::PartOf(x)) => ("st_fPart", self.tr("st_fPartT").replace("{x}", &short(&lume_index::default_name(x)))),
            Fail::Refused(Refused::SharedWith(x)) => ("st_fShared", self.tr("st_fSharedT").replace("{x}", &short(&lume_index::default_name(x)))),
            Fail::Refused(Refused::Read(_)) | Fail::Job(JobError::From(_)) => ("st_fRead", self.tr("st_fReadT")),
            _ if !copy => ("st_fDel", self.tr("st_fDelT")),
            Fail::Job(_) | Fail::Other(_) => ("st_fWrite", self.tr("st_fWriteT")),
        };
        self.note(self.with_card(title, to), text.replace("{n}", to.name()))
    }

    // ---- time ----

    /// Until "Reading…" shows.
    pub(super) fn storage_wait(&self, now: Instant) -> Option<Duration> {
        let since = self.storage.asked.filter(|_| self.screen == Screen::Storage)?;
        let left = READING_AFTER.saturating_sub(now.duration_since(since));
        (!left.is_zero()).then_some(left)
    }

    fn reading(&self) -> bool {
        self.storage.asked.is_some_and(|t| t.elapsed() >= READING_AFTER)
    }

    // ---- drawing ----

    /// 1 em = 16 px at 640x480. The header as every screen's; the list from 54.8, eight rows of 42.2
    /// every 44.6 (text 1.4 em, the value 0.85 of it, the card of the row in the accent); under it, on
    /// the counter line of the Photos, the card picked and the place in the list.
    pub(super) fn draw_storage(&mut self, c: &mut dyn Canvas, w: i32, h: i32) {
        let th = self.theme.clone();
        let em = w as f32 / 40.0;
        let ef = |v: f32| v * em;
        let e = |v: f32| (v * em).round() as i32;
        let status_px = th.num("status_px") as f32 * em;
        let (fg, muted) = (th.color("fg"), th.color("muted"));
        let batt = self.draw_status_battery(c, w);
        let end = self.draw_clock(c, w).unwrap_or(batt - e(1.0));
        let title = match (self.storage.at, self.storage.kind) {
            (At::Home, _) | (_, None) => self.tr("st_title"),
            (At::Systems, Some(k)) => self.kind_name(k),
            (At::Items, _) => self.catalog.system(&self.storage.system).map_or(self.storage.system.clone(), |s| s.name.clone()),
        };
        c.text_medium(&title, e(1.0), e(1.0), status_px, fg, Align::Left, end - e(1.0));
        let row_h = ef(2.6375);
        let pitch = ef(2.7875);
        let mut top = ef(3.425);
        let lang = self.settings.language.clone();
        if self.storage.at == At::Home {
            let px = ef(1.2);
            for card in Card::ALL.into_iter().filter(|k| *k == Card::One || self.two()) {
                let ty = (top + ef(0.2 + 0.047)).round() as i32;
                let (x0, x1) = (e(1.8), w - e(1.8));
                let room = self.storage.room.iter().find(|r| r.0 == card);
                let space = room.map(|(_, free, all)| self.tr("st_free").replace("{x}", &size_text(*free, &lang)).replace("{y}", &size_text(*all, &lang))).unwrap_or_default();
                let sw = c.text_width(&space, px);
                c.text(&space, x1, ty, px, muted, Align::Right, sw + 1);
                c.text_bold(&self.with_card("st_card", card), x0, ty, px, fg, Align::Left, x1 - x0 - sw - e(1.0));
                let bar = Rect::new(x0, (top + ef(1.85)).round() as i32, x1 - x0, e(0.55));
                draw_bar(c, bar, room.map_or(0.0, |(_, free, all)| 1.0 - *free as f32 / (*all).max(1) as f32), muted, th.color("accent"));
                top += ef(2.995);
            }
            top += ef(0.655);
        }
        // name, card and value of each row
        let mut rows: Vec<(String, &'static str, String)> = match self.storage.at {
            At::Home => Kind::ALL.into_iter().map(|k| (self.kind_name(k), "", String::new())).collect(),
            At::Systems => self.systems().into_iter().map(|(_, name, n)| (name, "", n.to_string())).collect(),
            At::Items => {
                let known = self.storage.kind != Some(Kind::Games) || self.storage.weighed;
                let ports = is_port(&self.storage.system);
                let value = |i: &Item| if ports || (!known && i.size == 0) { String::new() } else { size_text(i.size, &lang) };
                self.items().iter().map(|i| (i.state.as_ref().map_or(i.name.clone(), |s| format!("{} · {}", i.name, self.slot_name(&s.0))), self.mark(i).unwrap_or(""), value(i))).collect()
            }
        };
        let (n, focus, first) = (rows.len(), self.storage.focus, self.storage.top);
        let px = ef(1.4);
        for (i, (name, tag, value)) in rows.drain(..).enumerate().skip(first).take(ROWS) {
            let y = top + (i - first) as f32 * pitch;
            let r = Rect::new(e(1.0), y.round() as i32, w - 2 * e(1.0), (y + row_h).round() as i32 - y.round() as i32);
            let sel = i == focus;
            if sel {
                c.fill(r, th.em("radius_item", w), th.color("sel_bg"));
            }
            let col = if sel { th.color("sel_fg") } else { fg };
            let under = if sel { th.color("sel_bg") } else { th.color("bg") };
            let faded = under.under(Color { a: 191, ..col });
            // each text centered on the row's line
            let ty = |p: f32| r.y + ((r.h as f32 - p * 1.172) / 2.0).round() as i32;
            let (pad, gap) = ((px * 0.8).round() as i32, (px * 0.6).round() as i32);
            let mut right = r.right() - pad;
            if !value.is_empty() {
                let vw = c.text_width(&value, px * 0.85);
                c.text(&value, right, ty(px * 0.85), px * 0.85, faded, Align::Right, vw + 1);
                right -= vw + gap;
            }
            if !tag.is_empty() {
                let tw = c.text_width_bold(tag, px * 0.8);
                c.text_bold(tag, right, ty(px * 0.8), px * 0.8, if sel { col } else { th.color("accent") }, Align::Right, tw + 1);
                right -= tw + gap;
            }
            c.text(&name, r.x + pad, ty(px), px, col, Align::Left, right - r.x - pad);
        }
        if self.storage.at != At::Home {
            let ty = ((h - e(2.394)) as f32 - ef(1.4375) + (ef(1.4375) - status_px * 1.172) / 2.0).round() as i32;
            if self.two() {
                let card = self.storage.card.map_or_else(|| self.tr("st_all"), |k| self.with_card("st_card", k));
                text_arrows(c, &format!("◀ {card} ▶"), e(1.0), ty, status_px, fg, w / 2);
            }
            if n > 0 {
                let count = format!("{} / {n}", focus + 1);
                let cw = c.text_width_medium(&count, status_px);
                c.text_medium(&count, w - e(1.2), ty, status_px, muted, Align::Right, cw + 1);
            } else {
                let waiting = self.storage.kind != Some(Kind::Games) && self.storage.items.is_none();
                if !waiting || self.reading() {
                    let text = self.tr(if waiting { "st_reading" } else { "st_empty" });
                    c.text(&text, w / 2, h / 2 - px as i32, px, muted, Align::Center, w - 2 * e(1.0));
                }
            }
        }
        let mut hints = vec![(NAV_UD, self.tr("hint_navigate"))];
        if self.storage.at == At::Items {
            hints.push(("X", self.tr(if self.storage.by_size { "st_byName" } else { "st_bySize" })));
        }
        hints.push(("B", self.tr("hint_back")));
        hints.push(("A", self.tr(if self.storage.at == At::Items { "st_opts" } else { "hint_open" })));
        self.draw_hints(c, w, h, &hints);

        let stop = self.storage.work.as_ref().and_then(|r| r.ask).map(|focus| Sheet {
            ask: Ask::Note,
            title: self.tr("st_stopAsk"),
            mark: None,
            text: vec![self.tr("st_stopNote")],
            warn: Vec::new(),
            opts: vec![(Opt::Yes, self.tr("st_stop")), (Opt::No, self.tr("st_goOn"))],
            focus,
        });
        let sheet = match (&self.storage.work, stop) {
            (Some(_), None) => {
                self.draw_work(c, w, h);
                None
            }
            (Some(_), stop) => stop,
            // the answer about an item is late: its name, and that it is being read
            (None, _) if self.storage.at == At::Items && self.reading() => self.focused_item().map(|i| Sheet {
                ask: Ask::Note,
                mark: self.mark(&i),
                title: i.name,
                text: vec![self.tr("st_reading")],
                warn: Vec::new(),
                opts: Vec::new(),
                focus: 0,
            }),
            (None, _) => self.storage.sheet.clone(),
        };
        if let Some(s) = &sheet {
            self.draw_storage_sheet(c, s, w, h);
        }
        if sheet.is_some() || self.storage.work.is_some() {
            let dimmed = th.color("bg").under(th.color("overlay"));
            self.draw_status_battery_on(c, w, dimmed);
        }
    }

    fn kind_name(&self, k: Kind) -> String {
        self.tr(match k {
            Kind::Games => "st_games",
            Kind::Saves => "st_saves",
            Kind::States => "st_states",
        })
    }

    /// The panel of a sheet `body` px tall inside, in the middle of the dimmed screen. Returns the box
    /// of its content.
    fn sheet_box(&self, c: &mut dyn Canvas, w: i32, h: i32, body: f32) -> (f32, f32, f32) {
        let em = w as f32 / 40.0;
        c.fill(Rect::new(0, 0, w, h), 0, self.theme.color("overlay"));
        let (sw, sh, pad) = (36.0 * em, body + 1.8 * em, 0.9 * em);
        let (x, y) = ((w as f32 - sw) / 2.0, (h as f32 - sh) / 2.0);
        c.fill(Rect::new(x.round() as i32, y.round() as i32, sw.round() as i32, sh.round() as i32), self.theme.em("radius_panel", w), self.theme.color("panel_bg"));
        (x + pad, y + pad, sw - 2.0 * pad)
    }

    /// A sheet: the title 1.75 em bold, the lines 1.2 em muted, each warning behind an accent bar, the
    /// options 1.25 em in rows of 2.6375 em. As tall as it needs, in the middle.
    fn draw_storage_sheet(&self, c: &mut dyn Canvas, s: &Sheet, w: i32, h: i32) {
        let th = &self.theme;
        let em = w as f32 / 40.0;
        let ef = |v: f32| v * em;
        let (title_h, px, line, row_h) = (ef(2.306), ef(1.2), ef(1.56), ef(2.6375));
        let (bar, indent) = (ef(0.24), ef(0.96));
        let inner = 34.2 * em;
        let text: Vec<String> = s.text.iter().flat_map(|t| wrap(c, t, px, inner as i32)).collect();
        let warn: Vec<Vec<String>> = s.warn.iter().map(|t| wrap(c, t, px, (inner - indent) as i32)).collect();
        let warn_h: f32 = warn.iter().map(|l| l.len() as f32 * line + ef(0.48)).sum();
        let body = title_h + text.len() as f32 * line + ef(0.6) + warn_h + s.opts.len() as f32 * row_h;
        let (x, mut y, bw) = self.sheet_box(c, w, h, body);
        let (ix, iw) = (x.round() as i32, bw.round() as i32);
        let fg = th.color("fg");
        match s.mark {
            Some(m) => {
                let gap = c.text_width_bold(" ", ef(1.75)) as f32;
                marked::draw(c, &Look { weight: Weight::Bold, px: ef(1.75), name: fg, mark: th.color("accent"), gap }, &s.title, m, ix, y.round() as i32, Align::Left, iw);
            }
            None => {
                c.text_bold(&s.title, ix, y.round() as i32, ef(1.75), fg, Align::Left, iw);
            }
        }
        y += title_h;
        for l in &text {
            c.text(l, ix, y.round() as i32, px, th.color("muted"), Align::Left, iw);
            y += line;
        }
        y += ef(0.6);
        if !warn.is_empty() {
            y -= ef(0.24);
        }
        for lines in &warn {
            let tall = lines.len() as f32 * line;
            c.fill(Rect::new(ix, y.round() as i32, bar.round() as i32, tall.round() as i32), 0, th.color("accent"));
            for l in lines {
                c.text(l, (x + indent).round() as i32, y.round() as i32 + 1, px, fg, Align::Left, (bw - indent).round() as i32);
                y += line;
            }
            y += ef(0.48);
        }
        if !warn.is_empty() {
            y += ef(0.24);
        }
        for (i, (_, label)) in s.opts.iter().enumerate() {
            let r = Rect::new(ix, y.round() as i32, iw, (y + row_h).round() as i32 - y.round() as i32);
            let sel = i == s.focus;
            if sel {
                c.fill(r, r.h / 2, th.color("sel_bg"));
            }
            c.text(label, r.x + ef(1.0) as i32, r.y + ((r.h as f32 - ef(1.25) * 1.172) / 2.0).round() as i32, ef(1.25), th.color(if sel { "sel_fg" } else { "fg" }), Align::Left, r.w - ef(2.0) as i32);
            y += row_h;
        }
    }

    /// The job that runs: its bar counts what was copied and then what was read back.
    fn draw_work(&self, c: &mut dyn Canvas, w: i32, h: i32) {
        let Some(r) = &self.storage.work else { return };
        let th = &self.theme;
        let em = w as f32 / 40.0;
        let ef = |v: f32| v * em;
        let (fg, muted) = (th.color("fg"), th.color("muted"));
        let px = ef(1.2);
        let (x, y, bw) = self.sheet_box(c, w, h, ef(if r.copy { 10.88 } else { 6.9 }));
        let (ix, iw) = (x.round() as i32, bw.round() as i32);
        c.text_bold(&r.title, ix, y.round() as i32, ef(1.75), fg, Align::Left, iw);
        c.text(&r.name, ix, (y + ef(2.306)).round() as i32, px, muted, Align::Left, iw);
        let mut ny = y + ef(4.6);
        if r.copy {
            let p = r.progress.unwrap_or(Progress { phase: Phase::Copying, done: 0, total: 0 });
            let part = if p.total == 0 { 0.0 } else { p.done as f32 / p.total as f32 };
            let checking = p.phase == Phase::Checking;
            let bar = Rect::new(ix, (y + ef(4.466)).round() as i32, iw, ef(0.55).round() as i32);
            draw_bar(c, bar, (part + if checking { 1.0 } else { 0.0 }) / 2.0, muted, th.color("accent"));
            let ty = (y + ef(5.45)).round() as i32;
            let of = self.tr("st_of").replace("{x}", &self.size(p.done)).replace("{y}", &self.size(p.total));
            let ow = c.text_width(&of, px);
            if p.total > 0 {
                c.text(&of, ix + iw, ty, px, muted, Align::Right, ow + 1);
            }
            let stopping = r.stop.load(Ordering::Relaxed);
            c.text(&self.tr(if stopping { "st_stopping" } else if checking { "st_checking" } else { "st_writing" }), ix, ty, px, fg, Align::Left, iw - ow - ef(1.0) as i32);
            ny = y + ef(7.45);
            let bottom = y + ef(10.88 + 0.9);
            if !stopping {
                self.draw_hints_shifted(c, w, h, &[("B", self.tr("st_stop"))], bottom.round() as i32 - h);
            }
        }
        c.text(&self.tr("st_keepOn"), ix, ny.round() as i32, ef(0.9), muted, Align::Left, iw);
    }

    /// How wide the picker of the card is at most, for the test of the counter line.
    pub fn storage_picker_width(&self, c: &mut dyn Canvas, w: i32) -> i32 {
        let px = self.theme.num("status_px") as f32 * w as f32 / 40.0;
        [self.tr("st_all"), self.with_card("st_card", Card::Two)].iter().map(|t| text_width_arrows(c, &format!("◀ {t} ▶"), px)).max().unwrap_or(0)
    }
}

/// The same row of a list read again.
fn same(a: &Item, b: &Item) -> bool {
    a.card == b.card && a.system == b.system && a.path == b.path && a.state.as_ref().map(|s| &s.0) == b.state.as_ref().map(|s| &s.0)
}

fn draw_bar(c: &mut dyn Canvas, r: Rect, part: f32, track: Color, fill: Color) {
    c.fill(r, r.h / 2, Color { a: 77, ..track });
    let done = (r.w as f32 * part.clamp(0.0, 1.0)).round() as i32;
    if done > 0 {
        c.fill(Rect { w: done.max(r.h), ..r }, r.h / 2, fill);
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn sizes_and_names_in_a_sentence() {
        assert_eq!(size_text(0, "en"), "0 KB");
        assert_eq!(size_text(300, "en"), "1 KB");
        assert_eq!(size_text(131_072, "pt"), "131 KB");
        assert_eq!(size_text(1_440_000, "pt"), "1,4 MB");
        assert_eq!(size_text(412_000_000, "en"), "412 MB");
        assert_eq!(size_text(1_440_000_000, "es"), "1,4 GB");
        assert_eq!(short("Game X 2"), "Game X 2");
        assert_eq!(short("A Very Long Name of a Game of This System 2"), "A Very Long Name of… 2");
    }
}
