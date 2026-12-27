//! "Colors" of the Display item (launcher-adjustments 23.4, the prototype approved on
//! 2026-12-27, `?tela=cores-lista` and `cores-ajuste`): the looks over a sample picture, and
//! "Custom" with one line per adjustment.
//!
//! The look follows the focus and is saved at once, so the whole screen shows it while the player
//! goes through the list; B only goes back. The line is there only on a console whose display chip
//! does the colours (`output.rs`), and the contrast only where the chip has it.

use lume_core::colors::{plan, Adjust, Support, CUSTOM, FACTORY, LOOKS, MAX};

use super::{App, SetRow, NAV_LR, NAV_UD};
use crate::canvas::{Align, Canvas, Rect, TextureId};
use crate::input::Action;
use crate::system::SystemAdapter;

/// The sample: skin, sky, strong colours, greys and hues (tools in the prototype's colors.js),
/// drawn at twice its size on a 640x480 screen.
const SAMPLE: &[u8] = include_bytes!("colors_sample.png");
/// The name of each look of [`LOOKS`] and what it does.
const TEXTS: [(&str, &str); LOOKS.len()] = [
    ("col_std", "col_std_n"),
    ("col_vivid", "col_vivid_n"),
    ("col_film", "col_film_n"),
    ("col_water", "col_water_n"),
    ("col_ice", "col_ice_n"),
    ("col_noir", "col_noir_n"),
    ("col_custom", "col_custom_n"),
];
/// The place of "Colors" among the lines of Display.
pub(super) const LINE: usize = 2;

/// The open list of looks.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub struct ColorsUi {
    /// the focused look
    pub look: usize,
    /// the focused line of "Custom", when open (the last one: back to the default)
    pub line: Option<usize>,
}

/// The adjustments of "Custom".
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Adj {
    Saturation,
    Contrast,
    Temperature,
}

/// The adjustments this console's chip does, in the order of the panel.
fn adjustments(s: Support) -> Vec<Adj> {
    [Adj::Saturation, Adj::Contrast, Adj::Temperature].into_iter().filter(|a| *a != Adj::Contrast || s.contrast).collect()
}

impl<S: SystemAdapter> App<S> {
    /// The steps of the chosen look.
    fn color_adjust(&self) -> Adjust {
        LOOKS[self.settings.color_look()].1.unwrap_or(self.settings.color_custom())
    }

    /// The chosen colours to the display output; nothing on a console without them.
    pub fn apply_colors(&mut self) {
        if let Some(s) = self.sys.color_support() {
            let p = plan(self.color_adjust(), s);
            self.sys.set_colors(&p);
        }
    }

    fn choose_look(&mut self, i: usize) {
        self.settings.color = LOOKS[i].0.into();
        self.save_settings();
        self.apply_colors();
    }

    /// Whether the keys and the panel are those of the colours now.
    pub(super) fn on_colors(&self, row: SetRow) -> bool {
        row == SetRow::Display && self.panel_focus == Some(LINE) && self.colors.is_some() && self.sys.color_support().is_some()
    }

    pub(super) fn open_colors(&mut self) {
        self.colors = Some(ColorsUi { look: self.settings.color_look(), line: None });
    }

    pub(super) fn colors_input(&mut self, a: Action) {
        let (Some(mut ui), Some(support)) = (self.colors, self.sys.color_support()) else { return };
        let dir = |a| if matches!(a, Action::Down | Action::Right) { 1 } else { -1 };
        let step = |at: usize, d: i32, n: usize| (at as i32 + d).rem_euclid(n as i32) as usize;
        match (ui.line, a) {
            (None, Action::B) => {
                self.colors = None;
                return;
            }
            (None, Action::A) if LOOKS[ui.look].0 == CUSTOM => ui.line = Some(0),
            (None, Action::Up | Action::Down | Action::Left | Action::Right) => {
                ui.look = step(ui.look, dir(a), LOOKS.len());
                self.choose_look(ui.look);
            }
            (Some(_), Action::B) => ui.line = None,
            (Some(l), _) => {
                let adj = adjustments(support);
                match a {
                    Action::Up | Action::Down => ui.line = Some(step(l, dir(a), adj.len() + 1)),
                    Action::Left | Action::Right if l < adj.len() => {
                        let v = self.custom_value(adj[l]);
                        *v = ((*v).clamp(-MAX, MAX) + dir(a) as i8).clamp(-MAX, MAX);
                        self.save_settings();
                        self.apply_colors();
                    }
                    // the own values go back to zero too
                    Action::A if l == adj.len() => {
                        for x in [Adj::Saturation, Adj::Contrast, Adj::Temperature] {
                            *self.custom_value(x) = 0;
                        }
                        ui = ColorsUi { look: LOOKS.iter().position(|l| l.0 == FACTORY).unwrap_or(0), line: None };
                        self.choose_look(ui.look);
                    }
                    _ => {}
                }
            }
            _ => {}
        }
        self.colors = Some(ui);
    }

    fn custom_value(&mut self, a: Adj) -> &mut i8 {
        match a {
            Adj::Saturation => &mut self.settings.color_saturation,
            Adj::Contrast => &mut self.settings.color_contrast,
            Adj::Temperature => &mut self.settings.color_temperature,
        }
    }

    /// The name of the chosen look, on the "Colors" line.
    pub(super) fn look_name(&self) -> String {
        self.tr(TEXTS[self.settings.color_look()].0)
    }

    pub(super) fn colors_title(&self) -> String {
        self.tr(if self.colors.is_some_and(|u| u.line.is_some()) { "col_custom" } else { "colors" })
    }

    /// The sample's texture and size, made the first time and freed with the panel.
    fn colors_sample(&mut self, c: &mut dyn Canvas) -> Option<(TextureId, Rect)> {
        if self.colors_pic.is_none() {
            let img = image::load_from_memory_with_format(SAMPLE, image::ImageFormat::Png).ok()?.to_rgba8();
            let t = c.texture_rgba(img.width(), img.height(), img.as_raw())?;
            self.colors_pic = Some((t, Rect::new(0, 0, img.width() as i32, img.height() as i32)));
        }
        self.colors_pic
    }

    pub(super) fn colors_free(&mut self, c: &mut dyn Canvas) {
        if let Some((t, _)) = self.colors_pic.take() {
            c.free_texture(t);
        }
    }

    /// In em, as the panel's other lines (draw_settings): the sample 5.875 tall, the lines from
    /// 0.2 under it; a bar 0.5625 tall under each adjustment, growing from the middle.
    pub(super) fn draw_colors_panel(&mut self, c: &mut dyn Canvas, w: i32, h: i32, inner: Rect, mut y: f32) {
        let (Some(ui), Some(support)) = (self.colors, self.sys.color_support()) else { return };
        let th = self.theme.clone();
        let em = w as f32 / 40.0;
        let e = |v: f32| (v * em).round() as i32;
        let (line_h, pitch, px) = (1.669 * em, 1.769 * em, 1.05 * em);
        let (pad_x, pad_y) = (e(0.84), e(0.21));
        if let Some((t, src)) = self.colors_sample(c) {
            c.draw_texture(t, src, Rect::new(inner.x, y.round() as i32, inner.w, e(5.875)));
        }
        y += 6.075 * em;
        // the label; its value, or the mark of the chosen look, on the right
        let line = |me: &mut Self, c: &mut dyn Canvas, y: f32, label: &str, value: &str, sel: bool, check: bool| {
            let r = Rect::new(inner.x, y.round() as i32, inner.w, (y + line_h).round() as i32 - y.round() as i32);
            if sel {
                c.fill(r, r.h / 2, th.color("sel_bg"));
            }
            let fg = th.color(if sel { "sel_fg" } else { "fg" });
            let vw = c.text_width(value, px);
            c.text(label, r.x + pad_x, r.y + pad_y, px, fg, Align::Left, r.w - 2 * pad_x - vw - e(0.5));
            if !value.is_empty() {
                c.text(value, r.right() - pad_x, r.y + pad_y, px, fg, Align::Right, vw + 1);
            }
            if check {
                let d = (px * 0.8).round() as i32;
                if let Some((t, _)) = me.symbol(c, "@check") {
                    c.draw_mask(t, Rect::new(r.right() - pad_x - d, r.y + (r.h - d) / 2, d, d), fg);
                }
            }
        };
        let note;
        let mut hints = vec![(NAV_UD, self.tr("hint_navigate"))];
        match ui.line {
            None => {
                let chosen = self.settings.color_look();
                for (i, (name, _)) in TEXTS.iter().enumerate() {
                    line(self, c, y, &self.tr(name), "", i == ui.look, i == chosen);
                    y += pitch;
                }
                note = TEXTS[ui.look].1;
                if LOOKS[ui.look].0 == CUSTOM {
                    hints.push(("A", self.tr("hint_open")));
                }
            }
            Some(focus) => {
                let adj = adjustments(support);
                for (i, a) in adj.iter().enumerate() {
                    let own = self.settings.color_custom();
                    let (key, v) = match a {
                        Adj::Saturation => ("col_sat", own.saturation),
                        Adj::Contrast => ("col_con", own.contrast),
                        Adj::Temperature => ("col_temp", own.temperature),
                    };
                    let value = match (a, v) {
                        (Adj::Temperature, 1..) => format!("{} {v}", self.tr("col_warm")),
                        (Adj::Temperature, ..=-1) => format!("{} {}", self.tr("col_cool"), -v),
                        (_, 1..) => format!("+{v}"),
                        (_, 0) => "0".into(),
                        (_, _) => format!("−{}", -v),
                    };
                    line(self, c, y, &self.tr(key), &value, i == focus, false);
                    y += pitch;
                    self.draw_mid_bar(c, Rect::new(inner.x, y.round() as i32, inner.w, e(0.5625)), v, e(0.125));
                    y += (0.5625 + 0.35) * em;
                }
                line(self, c, y, &self.tr("col_reset"), "", focus == adj.len(), false);
                y += pitch;
                note = "col_all";
                hints.push(if focus < adj.len() { (NAV_LR, self.tr("hint_adjust")) } else { ("A", self.tr("hint_select")) });
            }
        }
        let max_w = inner.w - 2 * pad_x;
        for (i, l) in super::wrap(c, &self.tr(note), px, max_w).iter().enumerate() {
            c.text(l, inner.x + pad_x, y.round() as i32 + pad_y + (i as f32 * px * 1.3).round() as i32, px, th.color("muted"), Align::Left, max_w);
        }
        hints.push(("B", self.tr("hint_back")));
        self.draw_hints(c, w, h, &hints);
    }

    /// The bar of an adjustment: from the middle, the factory value, which has a mark.
    fn draw_mid_bar(&self, c: &mut dyn Canvas, r: Rect, v: i8, mark: i32) {
        let th = &self.theme;
        let mut track = th.color("muted");
        track.a = 77;
        c.fill(r, r.h / 2, track);
        let (mid, len) = (r.x + r.w / 2, r.w / 2 * v.unsigned_abs() as i32 / MAX as i32);
        if len > 0 {
            c.fill(Rect::new(if v < 0 { mid - len } else { mid }, r.y, len, r.h), 0, th.color("accent"));
        }
        c.fill(Rect::new(mid - mark / 2, r.y, mark.max(1), r.h), 0, th.color("fg"));
    }
}
