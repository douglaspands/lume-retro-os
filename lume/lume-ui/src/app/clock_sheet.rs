//! The sheet shown in place of a game that lives by the clock while the console does not know the
//! time (tamagotchi-core D4; the user, 2026-12-27: the game says so and does not start). It is the
//! sheet of the missing BIOS (`bios_sheet.rs`) with two buttons: "Set the time", on top, opens that
//! item of the Settings; "Not now", with the focus, and B go back to the same game.

use super::link_panel::{Middle, Seg};
use super::{now_epoch, App, SetRow, TimeEdit};
use crate::canvas::Canvas;
use crate::library::GameRef;
use crate::system::SystemAdapter;

/// The system whose game was asked to open, and the button with the focus.
#[derive(Debug, Clone)]
pub(super) struct ClockSheet {
    system: String,
    pub(super) focus: usize,
}

impl<S: SystemAdapter> App<S> {
    /// The sheet of the game `g` when it needs the time and the console lost it; None: it can open.
    pub(super) fn wrong_clock(&self, g: GameRef) -> Option<ClockSheet> {
        let s = self.system_of(g.sys);
        if !s.needs_clock || lume_core::clock::clock_is_right_at(&self.dirs.storage) {
            return None;
        }
        lume_core::log::line("lume-ui", &format!("game not opened: system {}, the console does not know the time", s.id));
        Some(ClockSheet { system: s.name.clone(), focus: 1 })
    }

    /// The runs that let these games catch up while the player is in the menu.
    pub fn live_jobs(&self) -> Vec<crate::live::Job> {
        crate::live::jobs(&self.catalog, &self.dirs, &self.arch)
    }

    /// "Set the time": the item of the Settings, already on its fields. B goes back to the game.
    pub(super) fn open_set_time(&mut self) {
        self.open_settings_from_menu();
        if let Some(i) = self.set_rows().iter().position(|r| *r == SetRow::SetTime) {
            self.settings_focus = i;
            self.settings_row = Some(SetRow::SetTime);
            self.panel_focus = Some(self.panel_start(SetRow::SetTime));
            self.time_edit = Some(TimeEdit::at(now_epoch()));
        }
    }

    pub(super) fn draw_wrong_clock(&mut self, c: &mut dyn Canvas, s: &ClockSheet, w: i32, h: i32) {
        let title = self.tr("clock_wrong_t");
        let text = [Seg { text: self.tr("clock_wrong_x").replace("{s}", &s.system), bold: false, nowrap: false }];
        let lines = [self.tr("clock_wrong_set"), self.tr("clock_wrong_no")];
        self.draw_link_body(c, w, h, &title, &text, true, Middle::Nothing, &lines, &[], s.focus);
    }
}
