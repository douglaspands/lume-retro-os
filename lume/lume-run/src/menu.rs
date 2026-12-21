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
//! No "Back to game" and no "<App> menu" rows (user, 2026-12-01: the Fn tap already goes back
//! to the game; the app's own menu stays on its chord, Fn+B). The list remembers its last
//! item while the game runs: the next Fn tap opens on it (lume-run lives as long as the
//! game, so a new game opens on the first item).
//!
//! The drawing is a text line: `title|item|...|focus` for the menu and `b\tl|...` for the
//! hint, both for lume-menu (the system draws them). Only the menu has a reserve path (D14):
//! when lume-menu fails, the same menu line goes to RetroArch's `LUME_MENU` widget (patch
//! 0012); the hint has no RetroArch widget since launcher-adjustments 10.1.

use lume_core::gametext::{text, Text};
use lume_core::input::{HoldEntry, Nav};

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
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum State {
    Closed,
    List { focus: usize },
    /// Reset or End waiting for Yes; `yes` is the focus (false: No, the default)
    Confirm { item: Item, yes: bool },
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
    lang: String,
    app: String,
    title: String,
    /// the time at the right of the title ("21:40", launcher-adjustments 15.6): None when the
    /// clock is off or the time was never set
    clock: Option<String>,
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
            lang: lang.into(),
            app: app.into(),
            title: title.into(),
            clock: None,
        }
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

    /// The order the user chose (2026-12-01, launcher-adjustments 12.4): End, Reset, then the
    /// save state items at the end in this order: Save state, Load state, ◀ Slot N ▶. In a
    /// match, without Reset and Load state.
    pub fn items(&self) -> Vec<Item> {
        if self.unresponsive {
            return vec![Item::End, Item::ForceClose];
        }
        let mut v = vec![Item::End];
        if self.has_reset && !self.linked {
            v.push(Item::Reset);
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
            State::Closed => None,
        }
    }

    /// The Fn tap: opens (on the item it last closed on, else the first), or closes from any
    /// state.
    pub fn tap(&mut self) -> Vec<Effect> {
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
                            item @ (Item::Reset | Item::End) => {
                                self.state = State::Confirm { item, yes: false };
                                vec![]
                            }
                        }
                    }
                    Nav::Left | Nav::Right if items[focus.min(last)] == Item::Slot => {
                        return vec![Effect::Slot(if n == Nav::Left { -1 } else { 1 })];
                    }
                    Nav::Left | Nav::Right => {}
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
                Nav::Left | Nav::Right => vec![],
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
        };
        text(&self.lang, t, &self.app)
    }

    /// The argument of `LUME_MENU`: `title|item|...|focus`; empty when closed (hides it).
    pub fn draw_text(&self) -> String {
        let title = if self.unresponsive {
            text(&self.lang, Text::NotResponding, &self.app)
        } else {
            self.title.replace('|', "/").replace('\t', " ")
        };
        match self.state {
            State::Closed => String::new(),
            State::List { focus } => {
                // the time after a tab, drawn at the right by lume-menu; never in RetroArch's
                // widget (the reserve) nor over "not responding"
                let title = match &self.clock {
                    Some(t) if !self.reserve && !self.unresponsive => format!("{title}\t{}", t.replace(['|', '\t'], " ")),
                    _ => title,
                };
                let mut parts = vec![title];
                parts.extend(self.items().into_iter().map(|i| self.label(i)));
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
