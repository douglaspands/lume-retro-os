//! The About item of the Settings (launcher-adjustments 17.3, P-92, the prototype of 17.1): the
//! system, its build, the console, the kernel and the main libraries, and "All packages", the
//! scrollable list of every installed package.
//!
//! The data is read when the item gets the focus and dropped when it loses it: nothing at boot
//! (P-58) and nothing kept in memory away from the item. The lines are the prototype's, denser than
//! the other panels' (13 lines of the list have to fit with the position under them).

use super::{App, SetRow, NAV_UD};
use crate::canvas::{Align, Canvas, Rect};
use crate::input::Action;
use crate::system::SystemAdapter;

/// Lines of the package list in sight.
pub const ROWS: usize = 13;
/// L1/R1 in the list.
const JUMP: usize = 10;
/// The line in em: every 1.55, 1.47 tall, the text 1 em (shrunk down to 0.7 for a long name).
const PITCH: f32 = 1.55;
const LINE: f32 = 1.47;
const MIN_PX: f32 = 0.7;

/// The package list: the focused package and the first line in sight.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub struct PackageList {
    pub focus: usize,
    pub top: usize,
}

impl PackageList {
    /// Moves the focus in a list of `n`: ▲▼ wrap, L1/R1 jump ten and stop at the ends.
    fn step(&mut self, a: Action, n: usize) {
        if n == 0 {
            return;
        }
        self.focus = match a {
            Action::Up => (self.focus + n - 1) % n,
            Action::Down => (self.focus + 1) % n,
            Action::L1 => self.focus.saturating_sub(JUMP),
            Action::R1 => (self.focus + JUMP).min(n - 1),
            _ => self.focus,
        };
        self.top = self.top.max((self.focus + 1).saturating_sub(ROWS)).min(self.focus);
    }
}

impl<S: SystemAdapter> App<S> {
    pub(super) fn on_about_row(&self) -> bool {
        self.screen == super::Screen::Settings && self.overlay.is_none() && self.set_rows().get(self.settings_focus) == Some(&SetRow::About)
    }

    /// After each key: the versions are read when the item gets the focus and dropped with it.
    pub(super) fn about_follow(&mut self) {
        if !self.on_about_row() {
            self.about = None;
            self.packages = None;
        } else if self.about.is_none() {
            self.about = Some(self.sys.about());
        }
    }

    /// The keys in "All packages" (A or ▶ on the item opens it at once, as the prototype): ▲▼,
    /// L1/R1, and B back to the item.
    pub(super) fn about_input(&mut self, a: Action) {
        let n = self.about.as_ref().map_or(0, |i| i.packages.len());
        match self.packages.as_mut() {
            Some(l) if a != Action::B => l.step(a, n),
            _ => {
                self.packages = None;
                self.panel_focus = None;
            }
        }
    }

    /// The panel's title: the item's, or the list's while it is open.
    pub(super) fn about_title(&self) -> String {
        self.tr(if self.packages.is_some() { "about_packages" } else { "about" })
    }

    pub(super) fn draw_about_panel(&self, c: &mut dyn Canvas, w: i32, h: i32, inner: Rect, mut y: f32) {
        let th = &self.theme;
        let em = w as f32 / 40.0;
        let e = |v: f32| (v * em).round() as i32;
        let info = self.about.clone().unwrap_or_default();
        // one line: the label, `inset` em in, and its value on the right; both at the size at
        // which they fit side by side
        let line = |c: &mut dyn Canvas, y: f32, label: &str, value: &str, inset: f32, pill: bool, muted: (bool, bool)| {
            let r = Rect::new(inner.x, y.round() as i32, inner.w, e(LINE));
            if pill {
                c.fill(r, r.h / 2, th.color("sel_bg"));
            }
            let color = |m: bool| th.color(if pill { "sel_fg" } else if m { "muted" } else { "fg" });
            let (left, right) = (r.x + e(0.5 + inset), r.right() - e(0.5));
            let room = right - left - if value.is_empty() { 0 } else { e(0.5) };
            let mut px = em;
            while px > em * MIN_PX && c.text_width(label, px) + c.text_width(value, px) > room {
                px -= 0.5;
            }
            let ty = r.y + ((r.h as f32 - px * 1.172) / 2.0).round() as i32;
            let vw = c.text_width(value, px);
            c.text(label, left, ty, px, color(muted.0), Align::Left, room - vw);
            if !value.is_empty() {
                c.text(value, right, ty, px, color(muted.1), Align::Right, vw + 1);
            }
        };
        let note = |c: &mut dyn Canvas, y: f32, text: &str| {
            // broken into lines, at the size of the others (one text size in every panel)
            let max_w = inner.w - e(1.0);
            for (i, l) in super::wrap(c, text, em, max_w).iter().enumerate() {
                c.text(l, inner.x + e(0.5), (y + (0.15 + i as f32 * 1.3) * em).round() as i32, em, th.color("muted"), Align::Left, max_w);
            }
        };
        if let Some(l) = self.packages {
            let n = info.packages.len();
            for (i, p) in info.packages.iter().enumerate().skip(l.top).take(ROWS) {
                line(c, y, &p.name, &p.version, 0.0, i == l.focus, (false, true));
                y += PITCH * em;
            }
            let pos = self.tr("about_position").replace("{i}", &(l.focus + 1).min(n).to_string()).replace("{n}", &n.to_string());
            note(c, y, &pos);
            let keys = [(NAV_UD, self.tr("hint_navigate")), ("L1 R1", self.tr("about_jump")), ("B", self.tr("hint_back"))];
            self.draw_hints(c, w, h, &keys);
            return;
        }
        let or_dash = |v: &Option<String>| v.clone().unwrap_or_else(|| "—".into());
        let version = match (&info.build, &info.date) {
            (Some(b), Some(d)) => format!("{b} · {d}"),
            (b, _) => or_dash(b),
        };
        for (key, value) in [("system", or_dash(&info.system)), ("about_version", version), ("model", or_dash(&self.about_model())), ("about_kernel", or_dash(&info.kernel))] {
            line(c, y, &self.tr(key), &value, 0.0, false, (true, false));
            y += PITCH * em;
        }
        line(c, y, &self.tr("about_libs"), "", 0.0, false, (true, false));
        y += PITCH * em;
        for (label, v) in &info.libs {
            line(c, y, label, &or_dash(v), 0.8, false, (true, false));
            y += PITCH * em;
        }
        line(c, y, &self.tr("about_ports"), &or_dash(&info.ports_base), 0.8, false, (true, false));
        y += PITCH * em;
        line(c, y, &self.tr("about_packages"), &info.packages.len().to_string(), 0.0, false, (false, true));
        y += PITCH * em;
        note(c, y, &self.tr("about_note"));
        let mut keys = vec![(NAV_UD, self.tr("hint_navigate"))];
        if !info.packages.is_empty() {
            keys.push(("A", self.tr("hint_open")));
        }
        keys.push(("B", self.tr("hint_back")));
        self.draw_hints(c, w, h, &keys);
    }

    /// The console's name, as the System panel shows it.
    fn about_model(&self) -> Option<String> {
        self.sys.model().filter(|m| !m.is_empty())
    }
}
