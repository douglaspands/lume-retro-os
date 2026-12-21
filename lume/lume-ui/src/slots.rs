//! The save state list of the game menu (launcher-adjustments 12.2, D10), as approved on the
//! prototype (12.1, `docs/lume-launcher/prototipo/src/slots.js`): a scrollable list with no
//! maximum, "New slot" on top (the first free RetroArch slot: the game starts from the
//! beginning with it as the current slot), then Auto, then the saved slots by number; X asks
//! to delete the focused slot (the standard vertical confirmation: Yes on top, No below and
//! focused). The shown numbers start at 1: "Slot 1" is RetroArch's slot 0.
//!
//! This module is the list's state and its keys; drawing and the files are in `app.rs` and
//! `lume_core::states`.

use lume_core::states::Stamp;

use crate::input::Action;
use crate::launch::Slot;
use crate::library::GameRef;

/// Rows on screen at once (640x480 and any size: the rows keep their height).
pub const ROWS: usize = 6;

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum SlotRow {
    /// "New slot": RetroArch's slot number the game will save to
    New(u32),
    /// a saved state: RetroArch's key ("0", "3", "auto") and the file date
    Saved { key: String, stamp: Option<Stamp> },
    /// "Copies of the save" (lume-link 5.1, D7): the copies made before the matches, how
    /// many; the last row, only when there is one
    Copies(usize),
}

impl SlotRow {
    /// RetroArch's key of the row's slot ("New slot": its free number; none for the copies).
    pub fn key(&self) -> String {
        match self {
            SlotRow::New(n) => n.to_string(),
            SlotRow::Saved { key, .. } => key.clone(),
            SlotRow::Copies(_) => String::new(),
        }
    }
}

/// The number shown for a RetroArch slot key (RetroArch's 0 is "Slot 1"); None for Auto.
pub fn shown_number(key: &str) -> Option<u64> {
    key.parse::<u64>().ok().map(|n| n + 1)
}

/// What a key asks of the launcher.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Outcome {
    /// moved, or nothing to do
    Stay,
    /// B: back to the game menu
    Back,
    /// A: start the game (from a state, or from the beginning on a new slot)
    Start(Slot),
    /// Yes in the confirmation: delete this RetroArch slot ("0", "auto")
    Delete(String),
    /// A on "Copies of the save": their list
    Copies,
}

#[derive(Debug, Clone)]
pub struct SlotList {
    pub game: GameRef,
    pub rows: Vec<SlotRow>,
    pub focus: usize,
    /// the delete confirmation, when open: 0 Yes (on top), 1 No (below, the default)
    pub ask: Option<usize>,
}

impl SlotList {
    pub fn new(game: GameRef, rows: Vec<SlotRow>) -> SlotList {
        SlotList { game, rows, focus: 0, ask: None }
    }

    pub fn focused(&self) -> Option<&SlotRow> {
        self.rows.get(self.focus)
    }

    /// The first row on screen: the focus stays in sight with one row of context below it
    /// (the prototype's `top`).
    pub fn top(&self) -> usize {
        let n = self.rows.len();
        (self.focus + 2).saturating_sub(ROWS).min(n.saturating_sub(ROWS))
    }

    /// The list after a change of the files (a delete): the focus keeps its position, which
    /// is now the next slot, or the new last one.
    pub fn replace_rows(&mut self, rows: Vec<SlotRow>) {
        self.rows = rows;
        self.focus = self.focus.min(self.rows.len().saturating_sub(1));
        self.ask = None;
    }

    pub fn key(&mut self, a: Action) -> Outcome {
        let n = self.rows.len();
        if n == 0 {
            return if a == Action::B { Outcome::Back } else { Outcome::Stay };
        }
        if let Some(choice) = self.ask {
            // only ▲▼ change the choice (as every confirmation); B is No
            match a {
                Action::Up => self.ask = Some(0),
                Action::Down => self.ask = Some(1),
                Action::B => self.ask = None,
                Action::A => {
                    self.ask = None;
                    if choice == 0 {
                        return Outcome::Delete(self.rows[self.focus].key());
                    }
                }
                _ => {}
            }
            return Outcome::Stay;
        }
        match a {
            Action::B => return Outcome::Back,
            Action::A => {
                return match &self.rows[self.focus] {
                    SlotRow::New(n) => Outcome::Start(Slot::Fresh(*n)),
                    SlotRow::Saved { key, .. } if key == "auto" => Outcome::Start(Slot::Auto),
                    SlotRow::Saved { key, .. } => Outcome::Start(Slot::N(key.parse().unwrap_or(0))),
                    SlotRow::Copies(_) => Outcome::Copies,
                }
            }
            // "New slot" has nothing to delete; the focus starts on No
            Action::X if matches!(self.rows[self.focus], SlotRow::Saved { .. }) => self.ask = Some(1),
            Action::Up => self.focus = (self.focus + n - 1) % n,
            Action::Down => self.focus = (self.focus + 1) % n,
            Action::L1 => self.focus = self.focus.saturating_sub(ROWS),
            Action::R1 => self.focus = (self.focus + ROWS).min(n - 1),
            _ => {}
        }
        Outcome::Stay
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn saved(key: &str) -> SlotRow {
        SlotRow::Saved { key: key.into(), stamp: None }
    }

    /// "New slot" + Auto + slots 0..count
    fn list(count: usize) -> SlotList {
        let mut rows = vec![SlotRow::New(count as u32), saved("auto")];
        rows.extend((0..count).map(|i| saved(&i.to_string())));
        SlotList::new(GameRef { sys: 0, i: 0 }, rows)
    }

    #[test]
    fn numbers_start_at_one() {
        assert_eq!(shown_number("0"), Some(1));
        assert_eq!(shown_number("9"), Some(10));
        assert_eq!(shown_number("auto"), None);
    }

    #[test]
    fn up_down_wrap_and_l1_r1_jump_six() {
        let mut l = list(14); // 16 rows
        l.key(Action::Up);
        assert_eq!(l.focus, 15, "up from the top wraps to the last");
        l.key(Action::Down);
        assert_eq!(l.focus, 0, "down from the last wraps to the top");
        l.key(Action::R1);
        assert_eq!(l.focus, 6);
        l.key(Action::R1);
        l.key(Action::R1);
        assert_eq!(l.focus, 15, "R1 stops at the last");
        l.key(Action::L1);
        assert_eq!(l.focus, 9);
        l.key(Action::L1);
        l.key(Action::L1);
        assert_eq!(l.focus, 0, "L1 stops at the top");
        // left and right do nothing
        l.key(Action::Left);
        l.key(Action::Right);
        assert_eq!(l.focus, 0);
    }

    #[test]
    fn scrolling_keeps_one_row_below_the_focus() {
        let mut l = list(14);
        for (focus, top) in [(0, 0), (4, 0), (5, 1), (11, 7), (14, 10), (15, 10)] {
            l.focus = focus;
            assert_eq!(l.top(), top, "focus {focus}");
        }
        // a short list never scrolls
        let mut s = list(2);
        s.focus = 3;
        assert_eq!(s.top(), 0);
    }

    #[test]
    fn a_starts_from_the_slot_or_fresh_on_the_new_one() {
        let mut l = list(3);
        assert_eq!(l.key(Action::A), Outcome::Start(Slot::Fresh(3)));
        l.focus = 1;
        assert_eq!(l.key(Action::A), Outcome::Start(Slot::Auto));
        l.focus = 2;
        assert_eq!(l.key(Action::A), Outcome::Start(Slot::N(0)));
        assert_eq!(l.key(Action::B), Outcome::Back);
    }

    #[test]
    fn delete_asks_first_with_no_focused() {
        let mut l = list(3);
        // nothing to delete on "New slot"
        l.key(Action::X);
        assert_eq!(l.ask, None);
        l.focus = 3; // Slot 2 (RetroArch 1)
        l.key(Action::X);
        assert_eq!(l.ask, Some(1));
        // A on No: back to the list, nothing deleted, the same focus
        assert_eq!(l.key(Action::A), Outcome::Stay);
        assert_eq!((l.ask, l.focus), (None, 3));
        // B is No too; left/right do not change the choice
        l.key(Action::X);
        l.key(Action::Left);
        l.key(Action::Right);
        assert_eq!(l.ask, Some(1));
        assert_eq!(l.key(Action::B), Outcome::Stay);
        assert_eq!(l.ask, None);
        // up picks Yes, down goes back to No, up and A delete
        l.key(Action::X);
        l.key(Action::Up);
        l.key(Action::Down);
        assert_eq!(l.ask, Some(1));
        l.key(Action::Up);
        assert_eq!(l.key(Action::A), Outcome::Delete("1".into()));
        assert_eq!(l.ask, None);
        // Auto can be deleted
        l.focus = 1;
        l.key(Action::X);
        l.key(Action::Up);
        assert_eq!(l.key(Action::A), Outcome::Delete("auto".into()));
    }

    #[test]
    fn focus_after_a_delete_keeps_the_position_or_takes_the_new_last() {
        let mut l = list(3);
        l.focus = 3;
        l.replace_rows(vec![SlotRow::New(1), saved("auto"), saved("0"), saved("2")]);
        assert_eq!(l.focus, 3, "the next slot moved up into the place");
        l.focus = 3;
        l.replace_rows(vec![SlotRow::New(1), saved("auto"), saved("0")]);
        assert_eq!(l.focus, 2, "the last one was deleted: the new last");
    }

    #[test]
    fn the_copies_of_the_save_open_their_list_and_are_never_deleted_here() {
        let mut rows = list(1).rows;
        rows.push(SlotRow::Copies(3));
        let mut l = SlotList::new(GameRef { sys: 0, i: 0 }, rows);
        l.key(Action::Up);
        assert_eq!(l.focused(), Some(&SlotRow::Copies(3)), "the last row");
        l.key(Action::X);
        assert_eq!(l.ask, None, "nothing to delete");
        assert_eq!(l.key(Action::A), Outcome::Copies);
    }

    #[test]
    fn an_empty_list_has_only_new_slot() {
        let mut l = SlotList::new(GameRef { sys: 0, i: 0 }, vec![SlotRow::New(0)]);
        l.key(Action::Down);
        l.key(Action::X);
        assert_eq!((l.focus, l.ask), (0, None));
        assert_eq!(l.key(Action::A), Outcome::Start(Slot::Fresh(0)));
    }
}
