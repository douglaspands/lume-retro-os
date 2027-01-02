//! The Lume menu over a game and the chord hint (lume-hud-actions D10, D13): pure state, so
//! the paths of the D10 figure are unit tests. lume-run owns it; what the menu asks for comes
//! back as `Effect`s that main.rs carries out (pause, the runner's actions, the polite quit).
//!
//! ```text
//!  closed --Fn tap--> list --A on Reset/End--> confirm (focus on No)
//!    ^                 |                          |       |
//!    |<--B or Fn tap---+                          |       |
//!    |<--Yes: reset (back to the game) or the polite quit; No/B: list
//!    |<--A on Save state / Load state: closes first, then the state action (12.3)
//!        ◀▶ on "◀ Slot N ▶": the current slot changes, the list stays
//! ```
//!
//! "Controls" (msx-core 5.3, only the systems with a map of keys) opens its own screens
//! (lume_core::keyscreen) in place of the list; B goes back to it, a Fn tap closes everything.
//!
//! "Buttons" (controller-profiles 3.2, only with more than one profile for the pad in use) opens the
//! drawing of the console, where ◀▶ go through the profiles, A keeps one and B does not. In
//! RetroArch's widget, which cannot draw it, ◀▶ change the profile on the line. What was chosen goes
//! to the game when the menu closes (run/pads.rs).
//!
//! No "Back to game" and no "<App> menu" rows (user, 2026-12-01: the Fn tap already goes back
//! to the game; the app's own menu stays on its chord, Fn+B). The list remembers its last
//! item while the game runs: the next Fn tap opens on it (lume-run lives as long as the
//! game, so a new game opens on the first item).
//!
//! The drawing is a text line: `title|item|...|focus` for the menu and `b\tl|...` for the
//! hint, both for lume-menu (the system draws them). Only the menu has a reserve path (D14):
//! when lume-menu fails, the same menu line goes to RetroArch's `LUME_MENU` widget (patch
//! 0012); the hint has no RetroArch widget since launcher-adjustments 10.1.

use crate::linkcall::{CallRow, Sheet};
use lume_core::gametext::{text, Text};
use lume_core::input::{HoldEntry, Nav};
use lume_core::keymap::Layer;
use lume_core::keyscreen::{Screen, Step, View};

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Item {
    Reset,
    End,
    ForceClose,
    /// the save state items (launcher-adjustments 12.3, D10)
    SaveState,
    LoadState,
    /// "◀ Slot N ▶": ◀▶ change the current slot, A does nothing
    Slot,
    /// "Call another console" (lume-link 5.3), with the other console's model at the right
    Call,
    /// "Look for another console" on the direct cable (lume-link 5.4)
    Find,
    /// the key of each button, for this game (msx-core 5.3)
    Controls,
    /// the button profile of the pad in use, its name at the right (controller-profiles 3.2)
    Pads,
}

/// A profile as the screen shows it.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Shown {
    pub name: String,
    /// what y x b a l1 r1 l2 r2 ls rs do; empty = nothing
    pub labels: [String; 10],
}

/// The button profiles of the pad in use: two or more.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Pads {
    profiles: Vec<Shown>,
    /// what the emulator has (or opens with, when it is not `live`)
    now: usize,
    /// what the player chose, for [`Menu::pads_change`]
    chosen: usize,
    /// the one on the screen, until A keeps it
    trying: usize,
    live: bool,
}

impl Pads {
    /// `live`: the emulator takes another profile with the game open.
    pub fn new(profiles: Vec<Shown>, now: usize, live: bool) -> Pads {
        Pads { profiles, now, chosen: now, trying: now, live }
    }

    #[cfg(test)]
    pub fn now(&self) -> usize {
        self.now
    }

    #[cfg(test)]
    pub fn live(&self) -> bool {
        self.live
    }

    /// The profile beside `i`, going round.
    fn beside(&self, i: usize, n: Nav) -> usize {
        let all = self.profiles.len();
        (i + if n == Nav::Left { all - 1 } else { 1 }) % all
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum State {
    Closed,
    List { focus: usize },
    /// Reset or End waiting for Yes; `yes` is the focus (false: No, the default)
    Confirm { item: Item, yes: bool },
    /// a sheet of the call to another console (lume-link 5.3, 5.4), in place of the list
    Sheet { sheet: Sheet, focus: usize },
    /// the Controls screens, and the game whose file could not be read for them
    Keys(View),
    KeysUnread,
    /// the drawing of the button profile
    Pads,
}

/// What lume-run does for the menu.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Effect {
    /// pause the game (the runner's pause, else SIGSTOP) and take the controls
    Open,
    /// give the controls back and unpause if the menu paused
    Close,
    /// unpause, then the runner's reset
    Reset,
    /// unpause, then the polite quit of the runner
    Quit,
    /// SIGKILL to the game, no grace
    ForceClose,
    /// after the Close (the game's picture back first): SAVE_STATE into the current slot
    SaveState,
    /// after the Close: LOAD_STATE of the current slot (or the notice of an empty one)
    LoadState,
    /// ◀ (-1) or ▶ (+1) on the slot row
    Slot(i32),
    /// A on "Call another console" (or "Call again"): the call goes out (linkcall.rs)
    Call,
    /// Cancel (or B) on the waiting sheet
    CallCancel,
    /// A on "Look for another console": the search on the direct cable
    Find,
    /// Cancel (or B) on the search sheet
    FindCancel,
    /// A on "Controls": the game is read, then [`Menu::show_keys`]
    Keys,
    /// a key changed: [`Menu::save_keys`] writes it
    KeysSave,
    /// Accept on another console's invitation: this game closes for the invited one
    InviteAccept,
    /// Decline (or B, or the Fn tap) on it
    InviteRefuse,
}

pub struct Menu {
    pub state: State,
    /// what the runner declares: Reset only when it can do it
    has_reset: bool,
    /// the item the list was on when it last closed (the next Fn tap opens on it)
    last: Option<Item>,
    /// the pause got no answer: "Force close" joins the list
    pub unresponsive: bool,
    /// the slot row's text ("Slot N", the date or "Empty") when the runner has save states
    /// that lume-run can check (None: a port, or no states folder): no state items
    slot_row: Option<(String, String)>,
    /// drawn by RetroArch's LUME_MENU widget (lume-menu failed): the reserve menu keeps its
    /// short path, without the state items (D10)
    reserve: bool,
    /// a match with another console (lume-link D8): no Reset and no Load state
    linked: bool,
    /// the line of the call to another console (lume-link 5.3, 5.4); none for a game without a
    /// link mode, with no cable for one that does not link by cable, or in a match
    call_row: Option<CallRow>,
    /// the game has a map of keys: the line "Controls", its open screens and the change to save
    controls: bool,
    keys: Option<Screen>,
    unsaved: Option<Layer>,
    /// the button profiles of the line "Buttons"
    pads: Option<Pads>,
    /// the other console as the sheets name it (its model)
    other: String,
    /// the game of another console's invitation
    invited_to: String,
    /// what the invitation covers: the menu, when it was open
    under: Option<State>,
    lang: String,
    app: String,
    title: String,
    /// the time at the right of the title ("21:40", launcher-adjustments 15.6): None when the
    /// clock is off or the time was never set
    clock: Option<String>,
    /// "(SD1)" or "(SD2)" after the title of a game that both cards have (second-card D6)
    mark: Option<String>,
}

impl Menu {
    pub fn new(lang: &str, app: &str, title: &str, has_reset: bool) -> Menu {
        Menu {
            state: State::Closed,
            has_reset,
            last: None,
            unresponsive: false,
            slot_row: None,
            reserve: false,
            linked: false,
            call_row: None,
            controls: false,
            keys: None,
            unsaved: None,
            pads: None,
            other: String::new(),
            invited_to: String::new(),
            under: None,
            lang: lang.into(),
            app: app.into(),
            title: title.into(),
            clock: None,
            mark: None,
        }
    }

    /// The card of a game that both cards have (None: no other copy).
    pub fn with_card(mut self, card: Option<lume_core::gameid::Card>) -> Menu {
        self.mark = card.map(|c| format!("({})", c.sd()));
        self
    }

    /// The time for the header, set when the menu opens (None: no time).
    pub fn set_clock(&mut self, clock: Option<String>) {
        self.clock = clock;
    }

    pub fn is_open(&self) -> bool {
        self.state != State::Closed
    }

    /// The slot row's label and value (None: the runner has no save state items).
    pub fn set_slot_row(&mut self, row: Option<(String, String)>) {
        self.slot_row = row;
    }

    /// The reserve menu (RetroArch's widget) or the system's; the focus goes back to the top
    /// when the items change under it.
    pub fn set_reserve(&mut self, reserve: bool) {
        let before = self.items();
        self.reserve = reserve;
        if reserve && matches!(self.state, State::Keys(_) | State::KeysUnread | State::Pads) {
            // the widget cannot draw these screens
            self.state = State::List { focus: 0 };
        }
        if self.items() != before {
            if let State::List { .. } = self.state {
                self.state = State::List { focus: 0 };
            }
        }
    }

    /// A match with another console (lume-link D8): Reset and Load state leave the list.
    pub fn set_linked(&mut self, linked: bool) {
        self.linked = linked;
    }

    /// Whether the game has the line "Controls".
    pub fn set_controls(&mut self, controls: bool) {
        self.controls = controls;
    }

    /// The list is open with the focus on "Controls".
    pub fn on_controls(&self) -> bool {
        self.focused_in_list() == Some(Item::Controls)
    }

    pub fn show_keys(&mut self, screen: Screen) {
        self.keys = Some(screen);
        self.state = State::Keys(View::List);
    }

    /// The game's file could not be read, so nothing could be saved for it: told, no screen.
    pub fn show_keys_unread(&mut self) {
        self.state = State::KeysUnread;
    }

    /// Writes the change of [`Effect::KeysSave`]; the screen says it when it fails.
    pub fn save_keys(&mut self) -> std::io::Result<()> {
        let (Some(s), Some(changes)) = (self.keys.as_mut(), self.unsaved.take()) else { return Ok(()) };
        let (view, r) = s.save_now(changes);
        self.state = State::Keys(view);
        r
    }

    fn to_controls(&mut self) {
        self.keys = None;
        self.state = State::List { focus: self.items().iter().position(|i| *i == Item::Controls).unwrap_or(0) };
    }

    /// The profiles of the line "Buttons" (None: no line).
    pub fn set_pads(&mut self, pads: Option<Pads>) {
        self.pads = pads;
    }

    /// The profile the player chose, when it is not the one in use: from, to, and whether the open
    /// game takes it.
    pub fn pads_change(&self) -> Option<(usize, usize, bool)> {
        self.pads.as_ref().filter(|p| p.chosen != p.now).map(|p| (p.now, p.chosen, p.live))
    }

    pub fn pads_name(&self, i: usize) -> String {
        self.pads.as_ref().map(|p| p.profiles[i].name.clone()).unwrap_or_default()
    }

    /// The change was taken, or the line goes back to what it was.
    pub fn pads_settle(&mut self, taken: bool) {
        if let Some(p) = self.pads.as_mut() {
            if taken {
                p.now = p.chosen;
            }
            p.chosen = p.now;
        }
    }

    fn to_pads(&mut self) {
        self.state = State::List { focus: self.items().iter().position(|i| *i == Item::Pads).unwrap_or(0) };
    }

    /// The line of the call (lume-link 5.3, 5.4) for the moment; the list keeps its focus on the
    /// same item when the line comes or goes under it. True when the list changed.
    pub fn set_call_row(&mut self, row: Option<CallRow>) -> bool {
        if let Some(CallRow::Call(other)) = &row {
            if !other.is_empty() {
                self.other = other.clone();
            }
        }
        if row == self.call_row {
            return false;
        }
        let at = self.focused_in_list();
        self.call_row = row;
        if let (State::List { .. }, Some(item)) = (self.state, at) {
            // the call line becomes the other one (the search found a console): the focus follows
            let item = match item {
                Item::Find | Item::Call if self.items().contains(&Item::Call) => Item::Call,
                Item::Find | Item::Call if self.items().contains(&Item::Find) => Item::Find,
                i => i,
            };
            self.state = State::List { focus: self.items().iter().position(|i| *i == item).unwrap_or(0) };
        }
        true
    }

    /// The other console as the sheets name it, when the call line does not say it (a search).
    pub fn set_other(&mut self, other: &str) {
        if !other.is_empty() {
            self.other = other.into();
        }
    }

    fn focused_in_list(&self) -> Option<Item> {
        match self.state {
            State::List { focus } => self.items().get(focus).copied(),
            _ => None,
        }
    }

    /// The sheet on the screen (None: the list, a confirmation or closed).
    pub fn sheet(&self) -> Option<Sheet> {
        match self.state {
            State::Sheet { sheet, .. } => Some(sheet),
            _ => None,
        }
    }

    /// A sheet of the call over the open menu; nothing when the menu is closed (lume-run shows a
    /// notice then). Refused opens on OK, the negative; the others on their only line.
    pub fn show_sheet(&mut self, sheet: Sheet) -> bool {
        if self.state == State::Closed {
            return false;
        }
        let focus = if matches!(sheet, Sheet::Refused | Sheet::Invited) { 1 } else { 0 };
        self.state = State::Sheet { sheet, focus };
        true
    }

    /// Another console's invitation to the game `title`, over the game or over the open menu.
    pub fn show_invited(&mut self, other: &str, title: &str) {
        self.back_to_list();
        self.under = self.is_open().then_some(self.state);
        self.set_other(other);
        self.invited_to = title.into();
        self.state = State::Sheet { sheet: Sheet::Invited, focus: 1 };
    }

    /// The invitation leaves the screen: what was under it. True when that is the open menu.
    pub fn leave_invited(&mut self) -> bool {
        if self.sheet() == Some(Sheet::Invited) {
            self.state = self.under.take().unwrap_or(State::Closed);
        }
        self.is_open()
    }

    /// Back to the list from a sheet, on the line of the call (or the first item).
    pub fn back_to_list(&mut self) {
        if let State::Sheet { sheet, .. } = self.state {
            let item = if matches!(sheet, Sheet::Search { .. } | Sheet::NotFound) { Item::Find } else { Item::Call };
            let items = self.items();
            let at = items.iter().position(|i| *i == item).or_else(|| items.iter().position(|i| matches!(i, Item::Call | Item::Find)));
            self.state = State::List { focus: at.unwrap_or(0) };
        }
    }

    /// The lines of a sheet and what A does on each.
    fn sheet_lines(&self, sheet: Sheet) -> Vec<(Text, Option<Effect>)> {
        match sheet {
            Sheet::Waiting => vec![(Text::Cancel, Some(Effect::CallCancel))],
            Sheet::Search { .. } => vec![(Text::Cancel, Some(Effect::FindCancel))],
            // the affirmative on top, the focus on the negative (confirm-yes-on-top)
            Sheet::Refused => vec![(Text::CallAgain, Some(Effect::Call)), (Text::Ok, Some(Effect::Close))],
            Sheet::Invited => vec![(Text::Accept, Some(Effect::InviteAccept)), (Text::Decline, Some(Effect::InviteRefuse))],
            // the call ended without a match: read, the game goes on (user, 2026-12-24)
            Sheet::Busy | Sheet::NoMode | Sheet::OtherBios | Sheet::OtherOptions | Sheet::Lost => vec![(Text::Ok, Some(Effect::Close))],
            _ => vec![(Text::Ok, None)],
        }
    }

    /// The title and the line under it of a sheet.
    fn sheet_texts(&self, sheet: Sheet) -> (String, String) {
        let other = match (self.other.is_empty(), self.lang.as_str()) {
            (false, _) => self.other.clone(),
            (true, "es") => "consola".into(),
            (true, _) => "console".into(),
        };
        let t = |x: Text| text(&self.lang, x, &other);
        match sheet {
            Sheet::Waiting => (t(Text::CallWaitT), t(Text::CallWaitX)),
            Sheet::Refused => (t(Text::CallRefusedT), t(Text::CallRefusedX)),
            Sheet::Busy => (t(Text::CallBusyT), t(Text::CallBusyX)),
            Sheet::NoMode => (t(Text::CallNoModeT), t(Text::CallNoModeX)),
            Sheet::OtherBios => (t(Text::CallBiosT), t(Text::CallBiosX)),
            Sheet::OtherOptions => (t(Text::CallOptionsT), t(Text::CallOptionsX)),
            Sheet::CardFull => (t(Text::CardFullT), t(Text::CardFullX)),
            Sheet::CopyFail => (t(Text::CopyFailT), t(Text::CopyFailX)),
            Sheet::Lost => (t(Text::LinkLost), t(Text::CallLostX)),
            Sheet::Search { power } => (t(Text::SearchT), t(if power { Text::SearchX } else { Text::SearchNoPowerX })),
            Sheet::NotFound => (t(Text::NotFoundT), t(Text::NotFoundX)),
            Sheet::Invited => (t(Text::InvitedT), text(&self.lang, Text::InvitedX, &self.invited_to)),
        }
    }

    /// The title and line of a sheet, for the notice shown when it comes with the menu closed.
    pub fn sheet_notice(&self, sheet: Sheet) -> (String, String) {
        self.sheet_texts(sheet)
    }

    /// The order the user chose (2026-12-01, launcher-adjustments 12.4): End, Reset, then the
    /// save state items at the end in this order: Save state, Load state, ◀ Slot N ▶. In a
    /// match, without Reset and Load state. The line of the call (lume-link 5.3) comes after
    /// Reset, before the save state items; never in a match nor in RetroArch's widget. "Controls"
    /// (msx-core 5.3) follows it, with the same limits: the widget cannot draw its screens. So does
    /// "Buttons" (no system has both), which is in a match and in the widget too.
    pub fn items(&self) -> Vec<Item> {
        if self.unresponsive {
            return vec![Item::End, Item::ForceClose];
        }
        let mut v = vec![Item::End];
        if self.has_reset && !self.linked {
            v.push(Item::Reset);
        }
        match &self.call_row {
            Some(_) if self.linked || self.reserve => {}
            Some(CallRow::Call(_)) => v.push(Item::Call),
            Some(CallRow::Find) => v.push(Item::Find),
            None => {}
        }
        if self.controls && !self.linked && !self.reserve {
            v.push(Item::Controls);
        }
        if self.pads.is_some() {
            v.push(Item::Pads);
        }
        if self.slot_row.is_some() && !self.reserve {
            v.push(Item::SaveState);
            if !self.linked {
                v.push(Item::LoadState);
            }
            v.push(Item::Slot);
        }
        v
    }

    /// The list closes on `item`: the next Fn tap opens on it.
    fn close_on(&mut self, item: Item) {
        self.last = Some(item);
        self.state = State::Closed;
    }

    /// The item under the list's focus (None: the list is not open).
    fn focused(&self) -> Option<Item> {
        match self.state {
            State::List { focus } => self.items().get(focus).copied(),
            State::Confirm { item, .. } => Some(item),
            State::Sheet { sheet: Sheet::Search { .. } | Sheet::NotFound, .. } => Some(Item::Find),
            State::Sheet { .. } => Some(Item::Call),
            State::Keys(_) | State::KeysUnread => Some(Item::Controls),
            State::Pads => Some(Item::Pads),
            State::Closed => None,
        }
    }

    /// The Fn tap: opens (on the item it last closed on, else the first), or closes from any
    /// state.
    pub fn tap(&mut self) -> Vec<Effect> {
        if self.sheet() == Some(Sheet::Invited) {
            // out of the question is no answer to it: declined, back to the game
            self.under = None;
            self.state = State::Closed;
            return vec![Effect::InviteRefuse, Effect::Close];
        }
        if let Some(item) = self.focused() {
            self.close_on(item);
            vec![Effect::Close]
        } else {
            let focus = self.last.and_then(|l| self.items().iter().position(|i| *i == l)).unwrap_or(0);
            self.state = State::List { focus };
            vec![Effect::Open]
        }
    }

    /// The pause found the application silent: "Force close" appears, with the focus on it.
    pub fn set_unresponsive(&mut self) {
        self.unresponsive = true;
        if let State::List { .. } = self.state {
            let items = self.items();
            self.state = State::List { focus: items.iter().position(|i| *i == Item::ForceClose).unwrap_or(0) };
        }
    }

    pub fn nav(&mut self, n: Nav) -> Vec<Effect> {
        match self.state {
            State::Closed => vec![],
            State::List { focus } => {
                let items = self.items();
                let last = items.len() - 1;
                match n {
                    Nav::Up => self.state = State::List { focus: focus.saturating_sub(1) },
                    Nav::Down => self.state = State::List { focus: (focus + 1).min(last) },
                    Nav::B => {
                        self.close_on(items[focus.min(last)]);
                        return vec![Effect::Close];
                    }
                    Nav::A => {
                        return match items[focus.min(last)] {
                            Item::ForceClose => {
                                self.close_on(Item::ForceClose);
                                vec![Effect::ForceClose]
                            }
                            // the menu closes first, so the slot's picture is the game's
                            Item::SaveState => {
                                self.close_on(Item::SaveState);
                                vec![Effect::Close, Effect::SaveState]
                            }
                            // an empty slot stays a normal item: its failure notice says so
                            Item::LoadState => {
                                self.close_on(Item::LoadState);
                                vec![Effect::Close, Effect::LoadState]
                            }
                            Item::Slot => vec![],
                            // lume-run sends the call and puts its sheet up (show_sheet)
                            Item::Call => vec![Effect::Call],
                            Item::Find => vec![Effect::Find],
                            // lume-run reads the game and puts the screen up (show_keys)
                            Item::Controls => vec![Effect::Keys],
                            Item::Pads => {
                                if let Some(p) = self.pads.as_mut().filter(|_| !self.reserve) {
                                    p.trying = p.chosen;
                                    self.state = State::Pads;
                                }
                                vec![]
                            }
                            item @ (Item::Reset | Item::End) => {
                                self.state = State::Confirm { item, yes: false };
                                vec![]
                            }
                        }
                    }
                    Nav::Left | Nav::Right if items[focus.min(last)] == Item::Slot => {
                        return vec![Effect::Slot(if n == Nav::Left { -1 } else { 1 })];
                    }
                    Nav::Left | Nav::Right if self.reserve && items[focus.min(last)] == Item::Pads => {
                        if let Some(p) = self.pads.as_mut() {
                            p.chosen = p.beside(p.chosen, n);
                        }
                    }
                    Nav::Left | Nav::Right | Nav::X => {}
                }
                vec![]
            }
            State::Pads => {
                if let Some(p) = self.pads.as_mut() {
                    match n {
                        Nav::Left | Nav::Right => p.trying = p.beside(p.trying, n),
                        Nav::A => p.chosen = p.trying,
                        _ => {}
                    }
                }
                if matches!(n, Nav::A | Nav::B) {
                    self.to_pads();
                }
                vec![]
            }
            State::Keys(view) => {
                match self.keys.as_mut().map_or(Step::Leave, |s| s.nav(view, n)) {
                    Step::Stay(v) => self.state = State::Keys(v),
                    Step::Leave => self.to_controls(),
                    Step::Save(changes) => {
                        self.unsaved = Some(changes);
                        return vec![Effect::KeysSave];
                    }
                }
                vec![]
            }
            State::KeysUnread => {
                if matches!(n, Nav::A | Nav::B) {
                    self.to_controls();
                }
                vec![]
            }
            // a sheet of the call: ▲▼ move (stopping at the ends), A does the line's action, B
            // is the negative: Cancel of a wait or a search, back to the list otherwise
            State::Sheet { sheet, focus } => {
                let lines = self.sheet_lines(sheet);
                let last = lines.len() - 1;
                match n {
                    Nav::Up => self.state = State::Sheet { sheet, focus: focus.saturating_sub(1) },
                    Nav::Down => self.state = State::Sheet { sheet, focus: (focus + 1).min(last) },
                    Nav::Left | Nav::Right | Nav::X => {}
                    Nav::A | Nav::B if sheet == Sheet::Invited => {
                        if n == Nav::A && focus == 0 {
                            self.under = None;
                            self.state = State::Closed;
                            return vec![Effect::InviteAccept];
                        }
                        return if self.leave_invited() { vec![Effect::InviteRefuse] } else { vec![Effect::InviteRefuse, Effect::Close] };
                    }
                    Nav::A | Nav::B => {
                        let act = match (n, sheet) {
                            (Nav::B, Sheet::Waiting) => Some(Effect::CallCancel),
                            (Nav::B, Sheet::Search { .. }) => Some(Effect::FindCancel),
                            (Nav::B, Sheet::Refused | Sheet::Busy | Sheet::NoMode | Sheet::Lost) => Some(Effect::Close),
                            (Nav::B, _) => None,
                            _ => lines[focus.min(last)].1,
                        };
                        // Call again keeps the sheet for lume-run to put the wait up
                        if act != Some(Effect::Call) {
                            self.back_to_list();
                        }
                        if act == Some(Effect::Close) {
                            self.close_on(self.focused().unwrap_or(Item::End));
                        }
                        return act.into_iter().collect();
                    }
                }
                vec![]
            }
            // Yes on top, No below: the project's rule for every confirmation (user,
            // 2026-11-17); the focus still starts on No. Only Up and Down move the focus;
            // Left and Right do nothing here (design D8)
            State::Confirm { item, yes } => match n {
                Nav::Up => {
                    self.state = State::Confirm { item, yes: true };
                    vec![]
                }
                Nav::Down => {
                    self.state = State::Confirm { item, yes: false };
                    vec![]
                }
                Nav::Left | Nav::Right | Nav::X => vec![],
                Nav::A if yes => {
                    self.close_on(item);
                    vec![if item == Item::Reset { Effect::Reset } else { Effect::Quit }]
                }
                Nav::A | Nav::B => {
                    // No (or back): the list again, on the item that asked
                    let focus = self.items().iter().position(|i| *i == item).unwrap_or(0);
                    self.state = State::List { focus };
                    vec![]
                }
            },
        }
    }

    fn label(&self, i: Item) -> String {
        let t = match i {
            Item::Reset => Text::Reset,
            Item::End => Text::EndGame,
            Item::ForceClose => Text::ForceClose,
            Item::SaveState => Text::SaveState,
            Item::LoadState => Text::LoadState,
            // `label\tvalue\thint` for lume-menu: the date (or "Empty") at the right of the
            // row, and the footer's "◀▶ Change slot" in place of "A Select" while focused
            Item::Slot => {
                let (label, value) = self.slot_row.clone().unwrap_or_default();
                let clean = |s: &str| s.replace(['|', '\t'], " ");
                return format!("◀ {} ▶\t{}\t{}", clean(&label), clean(&value), text(&self.lang, Text::ChangeSlot, ""));
            }
            // the other console's model at the right of the line, as the launcher's line
            Item::Call => {
                let other = self.other.replace(['|', '\t'], " ");
                let label = text(&self.lang, Text::CallOther, "");
                return if other.is_empty() { label } else { format!("{label}\t{other}") };
            }
            Item::Find => Text::FindOther,
            Item::Controls => Text::KeysTitle,
            // the widget draws one text and has no triangles
            Item::Pads => {
                let label = text(&self.lang, Text::PadsTitle, "");
                let name = self.pads.as_ref().map(|p| p.profiles[p.chosen].name.replace(['|', '\t'], " ")).unwrap_or_default();
                return if self.reserve { format!("{label}: < {name} >") } else { format!("{label}\t{name}") };
            }
        };
        text(&self.lang, t, &self.app)
    }

    /// The command that lume-menu draws the state from; empty when closed.
    pub fn command(&self) -> String {
        match (self.state, &self.keys) {
            (State::Closed, _) => String::new(),
            (State::Keys(view), Some(s)) => s.command(view, &self.lang),
            (State::Pads, _) => self.pads_command(),
            _ => format!("menu {}", self.draw_text()),
        }
    }

    /// `pads TITLE\tSCOPE|BUTTON\tWORD...|ROW\tPROFILE|labels|NOTE` (lume-menu's pads.rs).
    fn pads_command(&self) -> String {
        let Some(p) = &self.pads else { return String::new() };
        let t = |x| text(&self.lang, x, "");
        let shown = &p.profiles[p.trying];
        let clean = |s: &String| s.replace(['|', '\t'], " ");
        format!(
            "pads {}\t{}|◀▶\t{}\tB\t{}\tA\t{}|{}\t{}|{}|{}",
            t(Text::PadsTitle),
            t(Text::KeysScope),
            t(Text::KeysChange),
            t(Text::HintBack),
            t(Text::HintSelect),
            t(Text::PadsProfile),
            clean(&shown.name),
            shown.labels.each_ref().map(clean).join("\t"),
            if p.live { String::new() } else { t(Text::PadsNextX) },
        )
    }

    /// The argument of `LUME_MENU`: `title|item|...|focus`; empty when closed (hides it).
    pub fn draw_text(&self) -> String {
        let title = if self.unresponsive {
            text(&self.lang, Text::NotResponding, &self.app)
        } else {
            self.title.replace('|', "/").replace('\t', " ")
        };
        match self.state {
            // the Controls screens and the drawing have their own command
            State::Closed | State::Keys(_) | State::Pads => String::new(),
            State::KeysUnread => {
                let t = |x| text(&self.lang, x, "");
                format!("{}\t\t{}|{}|0", t(Text::KeysGameT), t(Text::KeysGameX), t(Text::Ok))
            }
            State::List { focus } => {
                // the time after a tab, drawn at the right by lume-menu; never in RetroArch's
                // widget (the reserve) nor over "not responding"
                let title = match &self.clock {
                    Some(t) if !self.reserve && !self.unresponsive => format!("{title}\t{}", t.replace(['|', '\t'], " ")),
                    _ => title,
                };
                // the card after the line of a sheet, which a list has not: `name\ttime\t\t(SD2)`
                let title = match &self.mark {
                    None => title,
                    Some(_) if self.unresponsive => title,
                    Some(m) if self.reserve => format!("{title} {m}"),
                    Some(m) if self.clock.is_some() => format!("{title}\t\t{m}"),
                    Some(m) => format!("{title}\t\t\t{m}"),
                };
                let mut parts = vec![title];
                parts.extend(self.items().into_iter().map(|i| self.label(i)));
                parts.push(focus.to_string());
                parts.join("|")
            }
            // `title\t\tline|line|...|focus`: lume-menu draws the line under the title; RetroArch's
            // widget (the reserve) gets the title and the lines only
            State::Sheet { sheet, focus } => {
                let clean = |s: String| s.replace(['|', '\t'], " ");
                let (title, sub) = self.sheet_texts(sheet);
                let head = if self.reserve { clean(title) } else { format!("{}\t\t{}", clean(title), clean(sub)) };
                let mut parts = vec![head];
                parts.extend(self.sheet_lines(sheet).into_iter().map(|(t, _)| text(&self.lang, t, "")));
                parts.push(focus.to_string());
                parts.join("|")
            }
            State::Confirm { item, yes } => {
                let q = if item == Item::Reset { Text::ConfirmReset } else { Text::ConfirmEnd };
                [
                    text(&self.lang, q, &self.app),
                    text(&self.lang, Text::Yes, &self.app),
                    text(&self.lang, Text::No, &self.app),
                    (!yes as u8).to_string(),
                ]
                .join("|")
            }
        }
    }
}

/// The hint of the chords (D13): the entries of the daemon's table whose action this runner
/// can do (`declared`), in the table's order, plus Fn+Start; `button\tname` joined by `|`.
/// `slot` is the current save state slot (RetroArch's index) when the runner has slots: the
/// two slot chords make one line, "Fn+◀▶ Change slot: Slot N" (12.3).
pub fn hint_text(lang: &str, app: &str, table: &[HoldEntry], declared: &dyn Fn(&str) -> bool, slot: Option<u32>) -> String {
    let mut lines = Vec::new();
    let mut slot_line = false;
    let has = |a: &str| table.iter().any(|e| e.action == a);
    for e in table {
        if let ("slot_prev" | "slot_next", Some(n)) = (e.action.as_str(), slot) {
            if !std::mem::replace(&mut slot_line, true) {
                let button = if has("slot_prev") && has("slot_next") { "◀▶".to_string() } else { e.button.clone() };
                let name = format!("{}: {}", text(lang, Text::ChangeSlot, ""), crate::slots::label(lang, n));
                lines.push(format!("Fn+{button}\t{name}"));
            }
            continue;
        }
        let t = match e.action.as_str() {
            "app_menu" if declared("app_menu") => text(lang, Text::AppMenu, app),
            "save_state" if declared("save_state") => text(lang, Text::SaveState, ""),
            "load_state" if declared("load_state") => text(lang, Text::LoadState, ""),
            "screenshot" if declared("screenshot") => text(lang, Text::Screenshot, ""),
            "hud" if declared("hud") => text(lang, Text::StatusBar, ""),
            "quit" => text(lang, Text::EndGame, ""),
            _ => continue,
        };
        lines.push(format!("Fn+{}\t{t}", e.button));
    }
    lines.join("|")
}

#[cfg(test)]
mod tests {
    use super::*;

    fn ra() -> Menu {
        Menu::new("en", "RetroArch", "Alpha", true)
    }

    #[test]
    fn tap_opens_and_closes_from_any_state() {
        let mut m = ra();
        assert_eq!(m.tap(), [Effect::Open]);
        assert_eq!(m.state, State::List { focus: 0 });
        assert_eq!(m.tap(), [Effect::Close]);
        m.tap();
        m.nav(Nav::A); // End -> confirm
        assert!(matches!(m.state, State::Confirm { .. }));
        assert_eq!(m.tap(), [Effect::Close]);
        assert_eq!(m.state, State::Closed);
    }

    #[test]
    fn list_paths() {
        let mut m = ra();
        m.tap();
        // the user's order (2026-12-01): End, Reset; no Back (the Fn tap goes back) and no
        // RetroArch menu (its chord stays)
        assert_eq!(m.items(), [Item::End, Item::Reset]);
        // B closes
        assert_eq!(m.nav(Nav::B), [Effect::Close]);
        // the focus stops at both ends
        m.tap();
        m.nav(Nav::Up);
        assert_eq!(m.state, State::List { focus: 0 });
        for _ in 0..9 {
            m.nav(Nav::Down);
        }
        assert_eq!(m.state, State::List { focus: 1 });
    }

    #[test]
    fn reset_and_end_ask_with_no_in_focus() {
        let mut m = ra();
        m.tap();
        m.nav(Nav::Down);
        assert!(m.nav(Nav::A).is_empty());
        assert_eq!(m.state, State::Confirm { item: Item::Reset, yes: false });
        // A without moving the focus is No: back to the list, nothing reset
        assert!(m.nav(Nav::A).is_empty());
        assert_eq!(m.state, State::List { focus: 1 });
        // Yes is on top: Up reaches it
        m.nav(Nav::A);
        m.nav(Nav::Up);
        assert_eq!(m.draw_text(), "Reset the game?|Yes|No|0");
        assert_eq!(m.nav(Nav::A), [Effect::Reset]);
        assert_eq!(m.state, State::Closed);
        // End: B is No, Yes quits (the menu reopens on Reset, its last item: back to End)
        m.tap();
        assert_eq!(m.state, State::List { focus: 1 });
        m.nav(Nav::Up);
        m.nav(Nav::A);
        assert_eq!(m.state, State::Confirm { item: Item::End, yes: false });
        m.nav(Nav::B);
        assert_eq!(m.state, State::List { focus: 0 });
        m.nav(Nav::A);
        m.nav(Nav::Up);
        // Down goes back to No; Left and Right never change the choice
        m.nav(Nav::Down);
        m.nav(Nav::Left);
        m.nav(Nav::Right);
        assert_eq!(m.state, State::Confirm { item: Item::End, yes: false });
        assert!(m.nav(Nav::A).is_empty(), "No stays No");
        m.nav(Nav::A);
        m.nav(Nav::Left);
        m.nav(Nav::Right);
        assert_eq!(m.state, State::Confirm { item: Item::End, yes: false }, "Left and Right do nothing");
        m.nav(Nav::Up);
        m.nav(Nav::Left);
        m.nav(Nav::Right);
        assert_eq!(m.state, State::Confirm { item: Item::End, yes: true }, "Yes stays Yes");
        assert_eq!(m.nav(Nav::A), [Effect::Quit]);
    }

    #[test]
    fn an_invitation_over_the_game_asks_with_decline_in_focus() {
        let mut m = Menu::new("pt", "RetroArch", "Alpha", true);
        m.show_invited("R36S", "Beta|x");
        assert_eq!(m.draw_text(), "O R36S quer jogar com você\t\tSe aceitar, este jogo fecha e abre Beta x.|Aceitar|Recusar|1");
        // A as it opens, B and the Fn tap: declined, back to the game
        assert_eq!(m.nav(Nav::A), [Effect::InviteRefuse, Effect::Close]);
        m.show_invited("R36S", "Beta");
        assert_eq!(m.nav(Nav::B), [Effect::InviteRefuse, Effect::Close]);
        m.show_invited("R36S", "Beta");
        assert_eq!(m.tap(), [Effect::InviteRefuse, Effect::Close]);
        assert_eq!(m.state, State::Closed);
        // Accept is on top
        m.show_invited("R36S", "Beta");
        m.nav(Nav::Up);
        assert_eq!(m.nav(Nav::A), [Effect::InviteAccept]);
        assert_eq!(m.state, State::Closed);
        // over the open menu: declined or withdrawn, the menu is where it was
        m.tap();
        m.nav(Nav::Down);
        let at = m.state;
        m.show_invited("R36S", "Beta");
        assert_eq!(m.nav(Nav::B), [Effect::InviteRefuse]);
        assert_eq!(m.state, at);
        m.show_invited("R36S", "Beta");
        assert!(m.leave_invited());
        assert_eq!(m.state, at);
    }

    #[test]
    fn a_match_leaves_reset_and_load_state_out() {
        let mut m = ra();
        m.set_slot_row(Some(("Slot 1".into(), "Empty".into())));
        assert_eq!(m.items(), [Item::End, Item::Reset, Item::SaveState, Item::LoadState, Item::Slot]);
        m.set_linked(true);
        assert_eq!(m.items(), [Item::End, Item::SaveState, Item::Slot]);
        m.tap();
        assert!(!m.draw_text().contains("Reset") && !m.draw_text().contains("Load state"));
        // the same game alone again: everything is back
        m.set_linked(false);
        assert_eq!(m.items().len(), 5);
    }

    #[test]
    fn native_runner_has_only_end() {
        let mut m = Menu::new("pt", "Sh", "x", false);
        m.tap();
        assert_eq!(m.items(), [Item::End]);
        assert_eq!(m.draw_text(), "x|Encerrar jogo|0");
    }

    #[test]
    fn silent_app_gets_force_close() {
        let mut m = ra();
        m.tap();
        m.set_unresponsive();
        assert_eq!(m.items(), [Item::End, Item::ForceClose]);
        assert_eq!(m.state, State::List { focus: 1 });
        assert_eq!(m.draw_text(), "RetroArch is not responding|End game|Force close|1");
        assert_eq!(m.nav(Nav::A), [Effect::ForceClose]);
    }

    #[test]
    fn draw_text_in_three_languages() {
        for (lang, line) in [
            ("en", "Alpha|End game|Reset|0"),
            ("pt", "Alpha|Encerrar jogo|Reiniciar|0"),
            ("es", "Alpha|Salir del juego|Reiniciar|0"),
        ] {
            let mut m = Menu::new(lang, "RetroArch", "Alpha", true);
            assert_eq!(m.draw_text(), "");
            m.tap();
            assert_eq!(m.draw_text(), line);
        }
        let mut m = Menu::new("pt", "RetroArch", "A|B", true);
        m.tap();
        m.nav(Nav::Down);
        m.nav(Nav::A);
        assert_eq!(m.draw_text(), "Reiniciar o jogo?|Sim|Não|1");
        assert!(Menu::new("en", "R", "A|B", false).title.contains('|'));
    }

    #[test]
    fn the_card_after_the_title_of_a_game_on_both_cards() {
        use lume_core::gameid::Card;
        let head = |m: &Menu| m.draw_text().split('|').next().unwrap().to_string();
        let mut m = Menu::new("en", "RetroArch", "Game X", false).with_card(Some(Card::Two));
        m.tap();
        assert_eq!(head(&m), "Game X\t\t\t(SD2)");
        m.set_clock(Some("21:40".into()));
        assert_eq!(head(&m), "Game X\t21:40\t\t(SD2)");
        m.set_reserve(true);
        assert_eq!(head(&m), "Game X (SD2)");
        m.set_reserve(false);
        m.unresponsive = true;
        assert!(!head(&m).contains("SD2"));
        let mut one = Menu::new("en", "RetroArch", "Game X", false).with_card(None);
        one.tap();
        assert_eq!(head(&one), "Game X");
    }

    #[test]
    fn the_time_after_the_title_only_in_the_systems_list() {
        // launcher-adjustments 15.6: "name\tHH:MM", drawn at the right by lume-menu
        let mut m = ra();
        m.set_clock(Some("21:40".into()));
        m.tap();
        assert_eq!(m.draw_text(), "Alpha\t21:40|End game|Reset|0");
        // not in the confirmation (its title is the question)
        m.nav(Nav::A);
        assert_eq!(m.draw_text(), "End the game?|Yes|No|1");
        m.nav(Nav::B);
        // not in RetroArch's widget (the reserve), not over "not responding"
        m.set_reserve(true);
        assert_eq!(m.draw_text(), "Alpha|End game|Reset|0");
        m.set_reserve(false);
        m.set_clock(None);
        assert_eq!(m.draw_text(), "Alpha|End game|Reset|0", "clock off or never set: no time");
        m.set_clock(Some("21:40".into()));
        m.set_unresponsive();
        assert!(!m.draw_text().contains('\t'));
        // a tab in the game's name never reads as the time
        let mut m = Menu::new("en", "R", "A\tB", false);
        m.tap();
        assert_eq!(m.draw_text(), "A B|End game|0");
    }

    #[test]
    fn the_menu_reopens_on_its_last_item_while_the_game_runs() {
        // user, 2026-12-01: the next Fn tap opens where the list was; a new game (a new
        // lume-run) starts on the first item
        let mut m = with_slots("en");
        m.tap();
        assert_eq!(m.state, State::List { focus: 0 });
        for _ in 0..4 {
            m.nav(Nav::Down);
        }
        assert_eq!(m.items()[4], Item::Slot);
        m.tap();
        assert_eq!(m.tap(), [Effect::Open]);
        assert_eq!(m.state, State::List { focus: 4 }, "Fn tap: back on the slot row");
        // Save state closes the menu; the next tap opens on it
        m.nav(Nav::Up);
        m.nav(Nav::Up);
        assert_eq!(m.nav(Nav::A), [Effect::Close, Effect::SaveState]);
        m.tap();
        assert_eq!(m.state, State::List { focus: 2 });
        // B too
        m.nav(Nav::Down);
        m.nav(Nav::B);
        m.tap();
        assert_eq!(m.state, State::List { focus: 3 });
        // a tap during a confirmation remembers the item that asked
        m.nav(Nav::Up);
        m.nav(Nav::Up);
        m.nav(Nav::Up);
        m.nav(Nav::A);
        assert_eq!(m.state, State::Confirm { item: Item::End, yes: false });
        m.tap();
        m.tap();
        assert_eq!(m.state, State::List { focus: 0 });
        // a new menu (a new game) opens on the first item
        let mut fresh = with_slots("en");
        fresh.tap();
        assert_eq!(fresh.state, State::List { focus: 0 });
        // the remembered item gone (not responding): the first item, then Force close
        let mut m = with_slots("en");
        m.tap();
        m.nav(Nav::Down);
        m.nav(Nav::Down);
        m.tap();
        m.set_unresponsive();
        m.tap();
        assert_eq!(m.state, State::List { focus: 0 });
    }

    fn table() -> Vec<HoldEntry> {
        "B=app_menu R1=save_state L1=load_state Y=screenshot X=hud Start=quit Vol=brightness"
            .split(' ')
            .map(|p| {
                let (b, a) = p.split_once('=').unwrap();
                HoldEntry { button: b.into(), action: a.into() }
            })
            .collect()
    }

    #[test]
    fn hint_lists_what_the_runner_declares_and_fn_start() {
        let all = hint_text("en", "RetroArch", &table(), &|_| true, None);
        assert_eq!(
            all,
            "Fn+B\tRetroArch menu|Fn+R1\tSave state|Fn+L1\tLoad state|Fn+Y\tScreenshot|Fn+X\tStatus bar|Fn+Start\tEnd game"
        );
        let only_menu = hint_text("pt", "RetroArch", &table(), &|a| a == "app_menu", None);
        assert_eq!(only_menu, "Fn+B\tMenu do RetroArch|Fn+Start\tEncerrar jogo");
        assert_eq!(hint_text("es", "RetroArch", &table(), &|_| false, None), "Fn+Start\tSalir del juego");
    }

    /// The table of the consoles since 12.3 (aports/lume-input/ga36.conf, r36s.conf)
    fn slot_table() -> Vec<HoldEntry> {
        "B=app_menu R1=save_state L1=load_state Left=slot_prev Right=slot_next Y=screenshot X=hud Start=quit Vol=brightness"
            .split(' ')
            .map(|p| {
                let (b, a) = p.split_once('=').unwrap();
                HoldEntry { button: b.into(), action: a.into() }
            })
            .collect()
    }

    #[test]
    fn hint_has_one_slot_line_between_fn_l1_and_fn_y() {
        // the order approved in 12.1: Fn+B, Fn+R1, Fn+L1, Fn+◀▶, Fn+Y, Fn+X, Fn+Start
        for (lang, line) in [
            ("pt", "Fn+B\tMenu do RetroArch|Fn+R1\tGravar estado|Fn+L1\tCarregar estado|Fn+◀▶\tTrocar de slot: Slot 1|Fn+Y\tCapturar a tela|Fn+X\tBarra de status|Fn+Start\tEncerrar jogo"),
            ("en", "Fn+B\tRetroArch menu|Fn+R1\tSave state|Fn+L1\tLoad state|Fn+◀▶\tChange slot: Slot 1|Fn+Y\tScreenshot|Fn+X\tStatus bar|Fn+Start\tEnd game"),
            ("es", "Fn+B\tMenú de RetroArch|Fn+R1\tGuardar estado|Fn+L1\tCargar estado|Fn+◀▶\tCambiar de slot: Slot 1|Fn+Y\tCapturar la pantalla|Fn+X\tBarra de estado|Fn+Start\tSalir del juego"),
        ] {
            assert_eq!(hint_text(lang, "RetroArch", &slot_table(), &|_| true, Some(0)), line);
        }
        // the current slot, numbered from 1
        assert!(hint_text("en", "RetroArch", &slot_table(), &|_| true, Some(4)).contains("Fn+◀▶\tChange slot: Slot 5|"));
        // a runner without save state slots (a port): no slot line
        let port = hint_text("en", "Sh", &slot_table(), &|a| a == "screenshot" || a == "hud", None);
        assert_eq!(port, "Fn+Y\tScreenshot|Fn+X\tStatus bar|Fn+Start\tEnd game");
    }

    fn with_slots(lang: &str) -> Menu {
        let mut m = Menu::new(lang, "RetroArch", "Alpha", true);
        m.set_slot_row(Some(("Slot 1".into(), "28/11 21:40".into())));
        m
    }

    #[test]
    fn the_state_items_come_last_in_three_languages() {
        // user, 2026-12-01: Save state, Load state and the slot at the end, in this order
        for (lang, line) in [
            ("pt", "Alpha|Encerrar jogo|Reiniciar|Gravar estado|Carregar estado|◀ Slot 1 ▶\t28/11 21:40\tTrocar de slot|0"),
            ("en", "Alpha|End game|Reset|Save state|Load state|◀ Slot 1 ▶\t28/11 21:40\tChange slot|0"),
            ("es", "Alpha|Salir del juego|Reiniciar|Guardar estado|Cargar estado|◀ Slot 1 ▶\t28/11 21:40\tCambiar de slot|0"),
        ] {
            let mut m = with_slots(lang);
            m.tap();
            assert_eq!(m.items(), [Item::End, Item::Reset, Item::SaveState, Item::LoadState, Item::Slot]);
            assert_eq!(m.draw_text(), line);
        }
    }

    #[test]
    fn save_and_load_close_the_menu_first() {
        let mut m = with_slots("en");
        m.tap();
        m.nav(Nav::Down);
        m.nav(Nav::Down);
        assert_eq!(m.nav(Nav::A), [Effect::Close, Effect::SaveState]);
        assert_eq!(m.state, State::Closed);
        m.tap();
        m.nav(Nav::Down);
        assert_eq!(m.nav(Nav::A), [Effect::Close, Effect::LoadState]);
        assert_eq!(m.state, State::Closed);
    }

    #[test]
    fn left_and_right_change_the_slot_only_on_its_row() {
        let mut m = with_slots("pt");
        m.tap();
        assert!(m.nav(Nav::Right).is_empty(), "on End: nothing");
        for _ in 0..4 {
            m.nav(Nav::Down);
        }
        assert_eq!(m.state, State::List { focus: 4 });
        assert_eq!(m.nav(Nav::Right), [Effect::Slot(1)]);
        assert_eq!(m.nav(Nav::Left), [Effect::Slot(-1)]);
        assert!(m.nav(Nav::A).is_empty(), "A does nothing on the slot row");
        assert_eq!(m.state, State::List { focus: 4 });
        // the slot row is the last: Down stays on it
        m.nav(Nav::Down);
        assert_eq!(m.state, State::List { focus: 4 });
        // End is first; its confirmation comes back to it
        for _ in 0..4 {
            m.nav(Nav::Up);
        }
        m.nav(Nav::A);
        assert_eq!(m.state, State::Confirm { item: Item::End, yes: false });
        m.nav(Nav::B);
        assert_eq!(m.state, State::List { focus: 0 });
    }

    #[test]
    fn the_call_line_comes_after_reset_with_the_other_console() {
        // lume-link 5.3, the prototype's ?tela=menu-call (jogo.html)
        for (lang, line) in [
            ("pt", "Alpha|Encerrar jogo|Reiniciar|Chamar outro console\tGA36|Gravar estado|Carregar estado|◀ Slot 1 ▶\t28/11 21:40\tTrocar de slot|2"),
            ("en", "Alpha|End game|Reset|Call another console\tGA36|Save state|Load state|◀ Slot 1 ▶\t28/11 21:40\tChange slot|2"),
            ("es", "Alpha|Salir del juego|Reiniciar|Llamar a otra consola\tGA36|Guardar estado|Cargar estado|◀ Slot 1 ▶\t28/11 21:40\tCambiar de slot|2"),
        ] {
            let mut m = with_slots(lang);
            m.set_call_row(Some(CallRow::Call("GA36".into())));
            m.tap();
            m.nav(Nav::Down);
            m.nav(Nav::Down);
            assert_eq!(m.draw_text(), line);
            assert_eq!(m.nav(Nav::A), [Effect::Call]);
        }
        // the search line of a game that links by cable, with no session (5.4)
        let mut m = ra();
        m.set_call_row(Some(CallRow::Find));
        m.tap();
        assert_eq!(m.draw_text(), "Alpha|End game|Reset|Look for another console|0");
        m.nav(Nav::Down);
        m.nav(Nav::Down);
        assert_eq!(m.nav(Nav::A), [Effect::Find]);
        // no line in a match, in RetroArch's widget, nor over a silent application
        let mut m = ra();
        m.set_call_row(Some(CallRow::Call("GA36".into())));
        m.set_linked(true);
        assert_eq!(m.items(), [Item::End]);
        m.set_linked(false);
        m.set_reserve(true);
        assert_eq!(m.items(), [Item::End, Item::Reset]);
        m.set_reserve(false);
        m.unresponsive = true;
        assert_eq!(m.items(), [Item::End, Item::ForceClose]);
    }

    fn with_controls(d: &lume_core::testdir::TestDir) -> Menu {
        let mut m = with_slots("en");
        m.set_controls(true);
        m.set_call_row(Some(CallRow::Call("GA36".into())));
        m.tap();
        for _ in 0..3 {
            m.nav(Nav::Down);
        }
        assert_eq!(m.nav(Nav::A), [Effect::Keys]);
        assert!(m.on_controls(), "the list stays until the game is read");
        m.show_keys(lume_core::keyscreen::sample(lume_core::keymap::KeyMap::Msx, d));
        m
    }

    #[test]
    fn controls_comes_after_the_call_and_never_in_a_match_nor_in_the_widget() {
        let mut m = with_slots("pt");
        assert!(!m.items().contains(&Item::Controls), "only a game with a map of keys");
        m.set_controls(true);
        m.tap();
        assert_eq!(m.draw_text(), "Alpha|Encerrar jogo|Reiniciar|Controles|Gravar estado|Carregar estado|◀ Slot 1 ▶\t28/11 21:40\tTrocar de slot|0");
        m.set_call_row(Some(CallRow::Call("GA36".into())));
        assert_eq!(m.items()[2..4], [Item::Call, Item::Controls]);
        m.set_linked(true);
        assert!(!m.items().contains(&Item::Controls));
        m.set_linked(false);
        m.set_reserve(true);
        assert!(!m.items().contains(&Item::Controls));
        m.set_reserve(false);
        m.unresponsive = true;
        assert!(!m.items().contains(&Item::Controls));
    }

    #[test]
    fn the_controls_screens_go_back_one_level_and_fn_closes() {
        let d = lume_core::testdir::TestDir::create("lume-menu-keys");
        let mut m = with_controls(&d);
        assert!(m.command().starts_with("keys list Controls\t"));
        m.nav(Nav::A);
        assert!(m.command().starts_with("keys board Key for A\t"));
        m.nav(Nav::B);
        assert_eq!(m.state, State::Keys(View::List));
        m.nav(Nav::B);
        assert_eq!(m.state, State::List { focus: 3 }, "on the line it came from");
        // a change is written, then the list shows it
        let mut m = with_controls(&d);
        m.nav(Nav::A);
        m.nav(Nav::Right);
        assert_eq!(m.nav(Nav::A), [Effect::KeysSave]);
        m.save_keys().unwrap();
        assert!(m.command().contains("|A\tButton 1\tc|"));
        assert_eq!(m.nav(Nav::X), [Effect::KeysSave]);
        m.save_keys().unwrap();
        assert!(m.command().contains("|A\tButton 1 + space\t|"));
        // Fn from any screen: the game; the next one opens on the line
        m.nav(Nav::A);
        assert_eq!(m.tap(), [Effect::Close]);
        assert_eq!(m.command(), "");
        m.tap();
        assert!(m.on_controls());
        // an invitation over the screen, declined: the screen as it was
        let mut m = with_controls(&d);
        m.nav(Nav::A);
        m.show_invited("GA36", "Beta");
        assert_eq!(m.nav(Nav::B), [Effect::InviteRefuse]);
        assert_eq!(m.state, State::Keys(View::Pick));
        // lume-menu gone: the widget gets the short list
        m.set_reserve(true);
        assert_eq!(m.draw_text(), "Alpha|End game|Reset|0");
    }

    fn shown(name: &str) -> Shown {
        Shown { name: name.into(), labels: ["X", "Y", "A", "B", "Z", "C", "", "", "", ""].map(String::from) }
    }

    fn with_pads(lang: &str, live: bool) -> Menu {
        let mut m = with_slots(lang);
        m.set_pads(Some(Pads::new(vec![shown("Fight"), shown("By position"), shown("Race")], 0, live)));
        m
    }

    #[test]
    fn buttons_comes_before_the_state_items_with_the_profile_at_the_right() {
        for (lang, line) in [
            ("pt", "Alpha|Encerrar jogo|Reiniciar|Botões\tFight|Gravar estado|Carregar estado|◀ Slot 1 ▶\t28/11 21:40\tTrocar de slot|0"),
            ("en", "Alpha|End game|Reset|Buttons\tFight|Save state|Load state|◀ Slot 1 ▶\t28/11 21:40\tChange slot|0"),
            ("es", "Alpha|Salir del juego|Reiniciar|Botones\tFight|Guardar estado|Cargar estado|◀ Slot 1 ▶\t28/11 21:40\tCambiar de slot|0"),
        ] {
            let mut m = with_pads(lang, true);
            m.tap();
            assert_eq!(m.draw_text(), line);
        }
        let mut m = with_pads("en", true);
        m.set_call_row(Some(CallRow::Call("GA36".into())));
        assert_eq!(m.items()[2..4], [Item::Call, Item::Pads]);
        m.unresponsive = true;
        assert!(!m.items().contains(&Item::Pads), "a silent emulator takes no profile");
        m.unresponsive = false;
        m.set_pads(None);
        assert!(!m.items().contains(&Item::Pads));
    }

    fn on_pads(live: bool) -> Menu {
        let mut m = with_pads("en", live);
        m.tap();
        m.nav(Nav::Down);
        m.nav(Nav::Down);
        m
    }

    #[test]
    fn the_drawing_keeps_with_a_and_drops_with_b() {
        let mut m = on_pads(true);
        assert!(m.nav(Nav::Right).is_empty());
        assert_eq!(m.pads_change(), None, "the list changes nothing: the drawing does");
        m.nav(Nav::A);
        assert_eq!(m.command(), "pads Buttons\tThis game only|◀▶\tChange\tB\tBack\tA\tSelect|Profile\tFight|X\tY\tA\tB\tZ\tC\t\t\t\t|");
        m.nav(Nav::Left);
        assert!(m.command().contains("|Profile\tRace|"), "round to the last");
        m.nav(Nav::Up);
        m.nav(Nav::B);
        assert_eq!((m.state, m.pads_change()), (State::List { focus: 2 }, None));
        m.nav(Nav::A);
        m.nav(Nav::Right);
        assert!(m.nav(Nav::A).is_empty());
        assert_eq!((m.state, m.pads_change()), (State::List { focus: 2 }, Some((0, 1, true))));
        assert!(m.draw_text().contains("|Buttons\tBy position|"));
        // refused: the old one again; taken: the new one, and nothing more to send
        let mut refused = on_pads(true);
        for n in [Nav::A, Nav::Right, Nav::A] {
            refused.nav(n);
        }
        refused.pads_settle(false);
        assert!(refused.draw_text().contains("|Buttons\tFight|") && refused.pads_change().is_none());
        m.pads_settle(true);
        assert!(m.draw_text().contains("|Buttons\tBy position|") && m.pads_change().is_none());
        // back to the first before the menu closes: nothing to send
        for n in [Nav::A, Nav::Right, Nav::A, Nav::A, Nav::Left, Nav::A] {
            m.nav(n);
        }
        assert_eq!(m.pads_change(), None);
        // the Fn tap closes the drawing without keeping what was on it
        m.nav(Nav::A);
        m.nav(Nav::Right);
        assert_eq!(m.tap(), [Effect::Close]);
        assert_eq!(m.pads_change(), None);
        m.tap();
        assert_eq!(m.state, State::List { focus: 2 });
    }

    #[test]
    fn an_emulator_that_reads_the_profile_at_its_start_says_so() {
        for (lang, note) in [
            ("pt", "|O perfil novo vale na próxima vez que o jogo abrir."),
            ("en", "|The new profile is used the next time the game opens."),
            ("es", "|El perfil nuevo se usa la próxima vez que se abra el juego."),
        ] {
            let mut m = with_pads(lang, false);
            m.tap();
            m.nav(Nav::Down);
            m.nav(Nav::Down);
            m.nav(Nav::A);
            assert!(m.command().ends_with(note), "{}", m.command());
        }
    }

    #[test]
    fn in_a_match_the_line_changes_the_profile_by_itself() {
        // drawn by RetroArch's widget: no drawing, no triangles, no tab
        let mut m = with_pads("pt", true);
        m.set_linked(true);
        m.set_reserve(true);
        assert_eq!(m.items(), [Item::End, Item::Pads]);
        m.tap();
        m.nav(Nav::Down);
        assert_eq!(m.draw_text(), "Alpha|Encerrar jogo|Botões: < Fight >|1");
        m.nav(Nav::A);
        assert_eq!(m.state, State::List { focus: 1 }, "A does nothing");
        m.nav(Nav::Right);
        assert_eq!(m.draw_text(), "Alpha|Encerrar jogo|Botões: < By position >|1");
        m.nav(Nav::Left);
        m.nav(Nav::Left);
        assert_eq!(m.pads_change(), Some((0, 2, true)));
        // lume-menu gone with the drawing open: the widget's list
        let mut m = on_pads(true);
        m.nav(Nav::A);
        m.set_reserve(true);
        assert!(m.draw_text().starts_with("Alpha|End game|Reset|Buttons: < Fight >|"));
    }

    #[test]
    fn a_game_that_cannot_be_read_has_no_screen() {
        let mut m = with_slots("en");
        m.set_controls(true);
        m.tap();
        m.nav(Nav::Down);
        m.nav(Nav::Down);
        m.nav(Nav::A);
        m.show_keys_unread();
        assert_eq!(m.command(), "menu Could not read the game\t\tThe controls are kept by game, and its file could not be read.|OK|0");
        m.nav(Nav::A);
        assert!(m.on_controls());
    }

    #[test]
    fn the_waiting_sheet_cancels_with_a_or_b_and_the_tap_closes_it() {
        let mut m = ra();
        m.set_call_row(Some(CallRow::Call("GA36".into())));
        m.tap();
        m.nav(Nav::Down);
        m.nav(Nav::Down);
        assert_eq!(m.nav(Nav::A), [Effect::Call]);
        assert!(m.show_sheet(Sheet::Waiting));
        assert_eq!(m.draw_text(), "Invitation sent\t\tWaiting for the GA36 to accept. The game goes on from where it stopped.|Cancel|0");
        assert_eq!(m.nav(Nav::B), [Effect::CallCancel]);
        assert_eq!(m.state, State::List { focus: 2 }, "back on the call line");
        m.nav(Nav::A);
        m.show_sheet(Sheet::Waiting);
        assert_eq!(m.nav(Nav::A), [Effect::CallCancel]);
        // the Fn tap closes the menu with the call going on; it opens again on its line
        m.nav(Nav::A);
        m.show_sheet(Sheet::Waiting);
        assert_eq!(m.tap(), [Effect::Close]);
        assert!(!m.show_sheet(Sheet::Refused), "no sheet with the menu closed: a notice");
        m.tap();
        assert_eq!(m.state, State::List { focus: 2 });
        // RetroArch's widget gets no line under the title
        m.nav(Nav::A);
        m.show_sheet(Sheet::Waiting);
        m.set_reserve(true);
        assert_eq!(m.draw_text(), "Invitation sent|Cancel|0");
    }

    #[test]
    fn the_refusal_puts_call_again_on_top_with_the_focus_on_ok() {
        for (lang, line) in [
            ("pt", "O GA36 não aceitou\t\tO convite foi recusado ou ninguém respondeu.|Chamar de novo|OK|1"),
            ("en", "The GA36 did not accept\t\tThe invitation was declined or nobody answered.|Call again|OK|1"),
            ("es", "La GA36 no aceptó\t\tLa invitación fue rechazada o nadie respondió.|Llamar de nuevo|OK|1"),
        ] {
            let mut m = Menu::new(lang, "RetroArch", "Alpha", true);
            m.set_call_row(Some(CallRow::Call("GA36".into())));
            m.tap();
            m.show_sheet(Sheet::Refused);
            assert_eq!(m.draw_text(), line);
            // A without moving: OK, back to the game (user, 2026-12-24); the menu opens again
            // on the line of the call
            assert_eq!(m.nav(Nav::A), [Effect::Close]);
            assert_eq!(m.state, State::Closed);
            m.tap();
            assert_eq!(m.state, State::List { focus: 2 });
            // Up reaches Call again, which calls again from the sheet
            m.show_sheet(Sheet::Refused);
            m.nav(Nav::Up);
            assert_eq!(m.nav(Nav::A), [Effect::Call]);
            assert_eq!(m.sheet(), Some(Sheet::Refused), "lume-run puts the wait up");
        }
    }

    #[test]
    fn the_sheets_of_the_call_in_three_languages() {
        let all = [Sheet::Busy, Sheet::NoMode, Sheet::OtherBios, Sheet::OtherOptions, Sheet::CardFull, Sheet::CopyFail, Sheet::Lost, Sheet::Search { power: true }, Sheet::Search { power: false }, Sheet::NotFound];
        for lang in ["pt", "en", "es"] {
            for s in all {
                let mut m = Menu::new(lang, "RetroArch", "Alpha", true);
                m.set_call_row(Some(CallRow::Find));
                m.set_other("R36S");
                m.tap();
                m.show_sheet(s);
                let t = m.draw_text();
                let (head, rest) = t.split_once('|').unwrap();
                let (title, sub) = head.split_once("\t\t").expect(&t);
                assert!(!title.is_empty() && !sub.is_empty() && !sub.contains('\t'), "{lang} {s:?}: {t}");
                assert!(rest.ends_with("|0") && rest.matches('|').count() == 1, "one line, focused: {t}");
            }
        }
        let mut m = Menu::new("pt", "RetroArch", "Alpha", true);
        m.set_call_row(Some(CallRow::Find));
        m.tap();
        m.show_sheet(Sheet::Search { power: true });
        assert_eq!(m.draw_text(), "Procurando pelo cabo\t\tLigue o cabo USB-C nos dois consoles. Leva até 20 segundos.|Cancelar|0");
        assert_eq!(m.nav(Nav::B), [Effect::FindCancel]);
        assert_eq!(m.state, State::List { focus: 2 });
        // the search found the other console: the line becomes the call, the focus stays on it
        assert!(m.set_call_row(Some(CallRow::Call("GA36".into()))));
        assert_eq!(m.state, State::List { focus: 2 });
        assert_eq!(m.draw_text(), "Alpha|Encerrar jogo|Reiniciar|Chamar outro console\tGA36|2");
        assert!(!m.set_call_row(Some(CallRow::Call("GA36".into()))), "nothing changed");
        // the session gone: no line; the focus stays on the item it was on, or the first
        m.nav(Nav::Up);
        m.set_call_row(None);
        assert_eq!(m.state, State::List { focus: 1 });
        // no console found
        let mut m = Menu::new("es", "RetroArch", "Alpha", true);
        m.set_call_row(Some(CallRow::Find));
        m.tap();
        m.show_sheet(Sheet::NotFound);
        assert_eq!(m.draw_text(), "Ninguna consola en el cable\t\tRevisa el cable y que la otra consola esté encendida.|OK|0");
        assert!(m.nav(Nav::A).is_empty());
        assert_eq!(m.state, State::List { focus: 2 });
    }

    #[test]
    fn no_state_items_for_a_port_the_silent_app_or_the_reserve_menu() {
        // a port: no slot row
        let mut m = Menu::new("pt", "Sh", "x", false);
        m.tap();
        assert_eq!(m.items(), [Item::End]);
        // not responding
        let mut m = with_slots("en");
        m.tap();
        m.set_unresponsive();
        assert_eq!(m.items(), [Item::End, Item::ForceClose]);
        // RetroArch's LUME_MENU (patch 0012) keeps its short list; the focus goes to the top
        let mut m = with_slots("en");
        m.tap();
        m.nav(Nav::Down);
        m.nav(Nav::Down);
        m.set_reserve(true);
        assert_eq!(m.state, State::List { focus: 0 });
        assert_eq!(m.draw_text(), "Alpha|End game|Reset|0");
        m.set_reserve(false);
        assert_eq!(m.items().len(), 5);
    }
}
