//! The pad and the button profile (controller-profiles 3.1, D2, D5): the values of the two rows of
//! the options, and the screen "Buttons" with the drawing of the console and what each of its
//! buttons does. Measured on the prototype at 640x480 (`pads.js`, `pads.css`; 1 em = 16 px).

use lume_core::catalog::System;
use lume_core::options::{Layer, Options, PadChoice};
use lume_core::pads::{Pad, Profile};

use super::{arrow_box, arrow_dir, triangle, App, Dir, Overlay, Row};
use crate::canvas::{Align, Canvas, Color, Rect};
use crate::library::GameRef;
use crate::system::SystemAdapter;

/// The screen over the options: a choice of its own until A keeps it (B drops it).
#[derive(Debug, Clone)]
pub(super) struct PadsPanel {
    sys: usize,
    game: Option<GameRef>,
    /// the sheet it came from: the game's Settings submenu or not, and the row that opened it
    sub: bool,
    from: Row,
    row: usize,
    pad: String,
    profile: String,
    /// as it was when the screen opened
    old: (String, String),
}

/// The rows of the screen: the pad only with more than one, the profile too.
fn panel_rows(pads: &[Pad], pad: &str) -> Vec<Row> {
    let mut rows = Vec::new();
    if pads.len() > 1 {
        rows.push(Row::Pad);
    }
    if pads.iter().any(|p| p.id == pad && p.profiles.len() > 1) {
        rows.push(Row::Map);
    }
    rows
}

/// The next of `values` after `cur`, going round.
fn step<'a>(values: &[&'a str], cur: &str, dir: i32) -> Option<&'a str> {
    let i = values.iter().position(|v| *v == cur).unwrap_or(0) as i32;
    values.get((i + dir).rem_euclid(values.len().max(1) as i32) as usize).copied()
}

impl<S: SystemAdapter> App<S> {
    /// The pads the player chooses from, in the emulator the game (or the console) runs with.
    fn pads_of(&self, sys: usize, game: Option<GameRef>) -> Vec<Pad> {
        let eff = self.effective(sys, game);
        self.system_for(sys, game).pads_in(&eff.emulator).to_vec()
    }

    /// The rows "Pad" and "Buttons" of an options sheet.
    pub(super) fn pad_rows(&self, sys: usize, game: Option<GameRef>) -> Vec<Row> {
        match self.effective(sys, game).pad {
            Some(c) => panel_rows(&self.pads_of(sys, game), &c.pad),
            None => Vec::new(),
        }
    }

    /// What "Default" gives: the choice of the layers under this one.
    fn pad_below(&self, sys: usize, game: Option<GameRef>) -> Option<PadChoice> {
        let s = self.system_for(sys, game);
        let console = match game {
            Some(_) => self.options.system(&s.id),
            None => Layer::default(),
        };
        // in the emulator this sheet runs with, not the one the layers below would pick
        let emulator = Some(self.effective(sys, game).emulator);
        Options::resolve_layers(&s, &self.arch, &Layer { emulator, ..console }, &Layer::default()).pad
    }

    /// The choice this sheet itself made (the game's, or the console's without a game).
    fn own_pad(&self, sys: usize, game: Option<GameRef>) -> Option<PadChoice> {
        use lume_core::options::Source;
        let here = if game.is_some() { Source::Game } else { Source::Console };
        self.effective(sys, game).pad.filter(|c| c.from == here)
    }

    /// The values ◀▶ go through on the row: None is "Default". What "Default" gives is not
    /// offered again, as on the other rows of a game; and a profile of a pad that is not the
    /// inherited one has no "Default", which would change the pad too.
    pub(super) fn pad_values(&self, sys: usize, game: Option<GameRef>, row: Row) -> Vec<Option<String>> {
        let (Some(eff), below, own) = (self.effective(sys, game).pad, self.pad_below(sys, game), self.own_pad(sys, game)) else {
            return vec![None];
        };
        let pads = self.pads_of(sys, game);
        let mut values = vec![None];
        if row == Row::Pad {
            let cur = own.as_ref().map(|c| c.pad.as_str());
            let skip = |id: &str| cur != Some(id) && below.as_ref().is_some_and(|b| b.pad == id);
            values.extend(pads.iter().filter(|p| !skip(&p.id)).map(|p| Some(p.id.clone())));
        } else {
            let cur = own.as_ref().map(|c| c.profile.as_str());
            let inherited = below.filter(|b| b.pad == eff.pad);
            if inherited.is_none() {
                values.clear();
            }
            let skip = |id: &str| cur != Some(id) && inherited.as_ref().is_some_and(|b| b.profile == id);
            let profiles = pads.iter().filter(|p| p.id == eff.pad).flat_map(|p| &p.profiles);
            values.extend(profiles.filter(|f| !skip(&f.id)).map(|f| Some(f.id.clone())));
        }
        values
    }

    /// The value of the row in the sheet's own layer.
    pub(super) fn pad_current(&self, sys: usize, game: Option<GameRef>, row: Row) -> Option<String> {
        self.own_pad(sys, game).map(|c| if row == Row::Pad { c.pad } else { c.profile })
    }

    /// `layer` with `next` on the row; None is "Default", which drops both.
    pub(super) fn pad_apply(&self, layer: &mut Layer, sys: usize, game: Option<GameRef>, row: Row, next: Option<String>) {
        match (row, next) {
            (Row::Pad, next) => layer.set_pad(&self.system_for(sys, game), next.as_deref()),
            (_, Some(profile)) => {
                layer.pad = self.effective(sys, game).pad.map(|c| c.pad);
                layer.profile = Some(profile);
            }
            (_, None) => (layer.pad, layer.profile) = (None, None),
        }
    }

    /// The name of the pad or of the profile in force, in the language of the screen.
    pub(super) fn pad_label(&self, sys: usize, game: Option<GameRef>, row: Row) -> String {
        let Some(c) = self.effective(sys, game).pad else { return String::new() };
        self.choice_name(&self.system_for(sys, game), &c.pad, &c.profile, row)
    }

    fn choice_name(&self, s: &System, pad: &str, profile: &str, row: Row) -> String {
        let lang = &self.settings.language;
        let Some(p) = s.pad(pad) else { return String::new() };
        match row {
            Row::Pad => p.name.get(lang).to_string(),
            _ => p.profile(profile).map(|f| f.name.get(lang).to_string()).unwrap_or_default(),
        }
    }

    /// A on one of the two rows.
    pub(super) fn open_pads(&self, sys: usize, game: Option<GameRef>, sub: bool, from: Row) -> Option<Overlay> {
        let c = self.effective(sys, game).pad?;
        let row = panel_rows(&self.pads_of(sys, game), &c.pad).iter().position(|r| *r == from).unwrap_or(0);
        let old = (c.pad.clone(), c.profile.clone());
        Some(Overlay::Pads(PadsPanel { sys, game, sub, from, row, pad: c.pad, profile: c.profile, old }))
    }

    /// ▲▼ the row, ◀▶ its value; A keeps the choice and B drops it, both back to the options.
    pub(super) fn pads_input(&mut self, mut p: PadsPanel, a: crate::input::Action) -> Option<Overlay> {
        use crate::input::Action;
        let pads = self.pads_of(p.sys, p.game);
        let rows = panel_rows(&pads, &p.pad);
        let n = rows.len().max(1);
        p.row = p.row.min(n - 1);
        match a {
            Action::Up => p.row = (p.row + n - 1) % n,
            Action::Down => p.row = (p.row + 1) % n,
            Action::Left | Action::Right if !rows.is_empty() => {
                let dir = if a == Action::Left { -1 } else { 1 };
                if rows[p.row] == Row::Pad {
                    let ids: Vec<&str> = pads.iter().map(|x| x.id.as_str()).collect();
                    if let Some(next) = step(&ids, &p.pad, dir).and_then(|id| pads.iter().find(|x| x.id == id)) {
                        // another pad: its first profile
                        p.pad = next.id.clone();
                        p.profile = next.profiles.first().map(|f| f.id.clone()).unwrap_or_default();
                        // the profile row may come or go: the focus stays on the pad
                        p.row = 0;
                    }
                } else if let Some(cur) = pads.iter().find(|x| x.id == p.pad) {
                    let ids: Vec<&str> = cur.profiles.iter().map(|f| f.id.as_str()).collect();
                    if let Some(next) = step(&ids, &p.profile, dir) {
                        p.profile = next.to_string();
                    }
                }
            }
            Action::A | Action::B => {
                if a == Action::A && (&p.pad, &p.profile) != (&p.old.0, &p.old.1) {
                    let (pad, profile) = (p.pad.clone(), p.profile.clone());
                    self.save_option(p.sys, p.game, Row::Pad, |_, layer| (layer.pad, layer.profile) = (Some(pad), Some(profile)));
                }
                let rows = self.menu_rows(p.sys, p.game, p.sub);
                let focus = rows.iter().position(|r| *r == p.from).or_else(|| rows.iter().position(|r| *r == Row::Pad)).unwrap_or(0);
                return Some(Overlay::Menu { sys: p.sys, game: p.game, focus, sub: p.sub });
            }
            _ => {}
        }
        Some(Overlay::Pads(p))
    }

    pub(super) fn draw_pads(&mut self, c: &mut dyn Canvas, panel: &PadsPanel, w: i32, h: i32) {
        let th = self.theme.clone();
        let system = self.system_for(panel.sys, panel.game).into_owned();
        let pads = self.pads_of(panel.sys, panel.game);
        let rows = panel_rows(&pads, &panel.pad);
        let (Some(pad), em) = (system.pad(&panel.pad), w as f32 / 40.0) else { return };
        let Some(profile) = pad.profile(&panel.profile) else { return };
        let ef = |v: f32| v * em;
        let r_ = |x: f32, y: f32, rw: f32, rh: f32| Rect::new(x.round() as i32, y.round() as i32, (x + rw).round() as i32 - x.round() as i32, (y + rh).round() as i32 - y.round() as i32);
        let (head, row_h, draw_h) = (ef(2.1875), ef(2.6375), ef(13.875));
        let sw = (w as f32 * 0.94).min(ef(36.0));
        let sh = ef(0.9) + head + rows.len() as f32 * row_h + ef(0.5) + draw_h + ef(0.9);
        let (sx, sy) = ((w as f32 - sw) / 2.0, (h as f32 - sh) / 2.0);
        c.fill(Rect::new(0, 0, w, h), 0, th.color("overlay"));
        let panel_bg = th.color("panel_bg");
        c.fill(r_(sx, sy, sw, sh), th.em("radius_panel", w), panel_bg);
        let (x, y, inner) = (sx + ef(0.9), sy + ef(0.9), sw - ef(1.8));
        let scope = self.tr(if panel.game.is_some() { "pads_here" } else { "pads_all" });
        let scope_w = c.text_width(&scope, ef(1.5));
        c.text(&scope, (x + inner).round() as i32, (y + ef(0.25)).round() as i32, ef(1.5), th.color("muted"), Align::Right, scope_w + 1);
        c.text_bold(&self.tr("pads_map"), x.round() as i32, y.round() as i32, ef(1.75), th.color("fg"), Align::Left, inner as i32 - scope_w - ef(1.0) as i32);
        for (i, row) in rows.iter().enumerate() {
            let rr = r_(x, y + head + i as f32 * row_h, inner, row_h);
            let sel = i == panel.row.min(rows.len() - 1);
            if sel {
                c.fill(rr, rr.h / 2, th.color("sel_bg"));
            }
            let fg = th.color(if sel { "sel_fg" } else { "fg" });
            let label = self.tr(if *row == Row::Pad { "pads_pad" } else { "pads_profile" });
            // ◀ value ▶ on both rows, the triangles drawn
            let value = self.choice_name(&system, &panel.pad, &panel.profile, *row);
            let (pad_x, vpx) = (ef(1.0).round() as i32, ef(1.0625));
            let (aw, ah, adv) = arrow_box(Dir::Left, vpx);
            let (tw, vy) = (c.text_width(&value, vpx), rr.y + ef(0.6).round() as i32);
            let (vw, cy) = (tw + 2 * adv, vy + (vpx * 0.6).round() as i32);
            let vx = rr.right() - pad_x - vw;
            triangle(c, vx + aw / 2, cy, aw, ah, Dir::Left, fg);
            c.text(&value, vx + adv, vy, vpx, fg, Align::Left, tw + 1);
            triangle(c, vx + vw - aw / 2, cy, aw, ah, Dir::Right, fg);
            c.text(&label, rr.x + pad_x, rr.y + ef(0.475).round() as i32, ef(1.25), fg, Align::Left, rr.w - 3 * pad_x - vw);
        }
        // the sheet as it shows on the screen: the drawing's grays are laid over it
        let base = th.color("bg").under(th.color("overlay")).under(panel_bg);
        let drawing = Drawing { x: sx + (sw - ef(34.0)) / 2.0, y: y + head + rows.len() as f32 * row_h + ef(0.5), k: em / 16.0 };
        let stick = self.tr("pads_stick");
        let turbo = (pad.turbo && system.turbo_xy).then(|| self.tr("pads_turbo"));
        drawing.draw(c, base, th.color("muted"), th.color("accent"), &labels(profile, &stick, turbo.as_deref()));
    }
}

/// What the screen says at each place of the drawing; empty = the button does nothing.
struct Labels {
    y: String,
    x: String,
    b: String,
    a: String,
    l1: String,
    r1: String,
    l2: String,
    r2: String,
    ls: String,
    rs: String,
}

/// `turbo`: the word, when X and Y are the turbo of A and B.
fn labels(profile: &Profile, stick: &str, turbo: Option<&str>) -> Labels {
    let get = |k: &str| match profile.map.get(k).map(String::as_str) {
        Some("stick" | "lstick" | "rstick") => stick.to_string(),
        v => v.unwrap_or_default().to_string(),
    };
    let turbo_of = |own: &str, of: &str| match turbo {
        Some(t) if !get(of).is_empty() => format!("{} {t}", get(of)),
        _ => get(own),
    };
    Labels { y: turbo_of("y", "b"), x: turbo_of("x", "a"), b: get("b"), a: get("a"), l1: get("l1"), r1: get("r1"), l2: get("l2"), r2: get("r2"), ls: get("ls"), rs: get("rs") }
}

/// The drawing, 544 x 222 at 640x480, in the coordinates of the prototype's `viewBox`.
struct Drawing {
    x: f32,
    y: f32,
    k: f32,
}

/// Where a text stands relative to its point.
#[derive(Clone, Copy)]
enum Anchor {
    Start,
    Middle,
    End,
}

impl Drawing {
    fn rect(&self, x: f32, y: f32, w: f32, h: f32) -> Rect {
        let (a, b) = ((self.x + x * self.k).round() as i32, (self.y + y * self.k).round() as i32);
        Rect::new(a, b, (self.x + (x + w) * self.k).round() as i32 - a, (self.y + (y + h) * self.k).round() as i32 - b)
    }

    /// A shape with its 1 px line around it.
    fn shape(&self, c: &mut dyn Canvas, r: Rect, radius: f32, fill: Color, line: Color) {
        let radius = (radius * self.k).round() as i32;
        c.fill(r.inset(-1), radius + 1, line);
        c.fill(r, radius, fill);
    }

    /// `text` centered on the line `cy`. The catalog's arrows and the PlayStation's symbols are
    /// not in the font: they are drawn.
    #[allow(clippy::too_many_arguments)]
    fn text(&self, c: &mut dyn Canvas, text: &str, x: f32, cy: f32, px: f32, color: Color, bold: bool, anchor: Anchor) {
        let px = px * self.k;
        let (x, cy) = ((self.x + x * self.k).round() as i32, (self.y + cy * self.k).round() as i32);
        let left = |w: i32| match anchor {
            Anchor::Start => x,
            Anchor::Middle => x - w / 2,
            Anchor::End => x - w,
        };
        let top = cy - (px * 1.172 / 2.0).round() as i32;
        if let Some(symbol) = text.chars().next().filter(|ch| "□△○✕".contains(*ch)) {
            let size = (13.0 * self.k).round() as i32;
            draw_symbol(c, symbol, left(size), cy - size / 2, size, (2.5 * self.k).round().max(1.0) as i32, color);
            return;
        }
        let arrow = text.chars().last().and_then(|ch| arrow_dir(ch).map(|d| (ch, d)));
        let word = arrow.map_or(text, |(ch, _)| &text[..text.len() - ch.len_utf8()]);
        let ww = if bold { c.text_width_bold(word, px) } else { c.text_width(word, px) };
        let total = ww + arrow.map_or(0, |(_, d)| arrow_box(d, px).0 + 1);
        let tx = left(total);
        if bold {
            c.text_bold(word, tx, top, px, color, Align::Left, ww + 1);
        } else {
            c.text(word, tx, top, px, color, Align::Left, ww + 1);
        }
        if let Some((_, dir)) = arrow {
            let (aw, ah, _) = arrow_box(dir, px);
            triangle(c, tx + ww + 1 + aw / 2, cy, aw, ah, dir, color);
        }
    }

    fn draw(&self, c: &mut dyn Canvas, base: Color, muted: Color, accent: Color, l: &Labels) {
        let mix = |under: Color, share: f32| under.under(Color { a: (share * 255.0).round() as u8, ..muted });
        let body = mix(base, 0.12);
        self.shape(c, self.rect(2.0, 62.0, 540.0, 156.0), 26.0, body, mix(base, 0.45));
        c.fill(self.rect(180.0, 76.0, 148.0, 120.0), (6.0 * self.k).round() as i32, mix(body, 0.18));
        let (on_body, line) = (mix(body, 0.28), mix(body, 0.6));
        let label = |c: &mut dyn Canvas, v: &str, x: f32, cy: f32, anchor: Anchor| {
            if v.is_empty() {
                self.text(c, "–", x, cy, 19.0, muted, false, anchor);
            } else {
                self.text(c, v, x, cy, 19.0, accent, true, anchor);
            }
        };
        // the shoulders, over the console
        for (x, name, v) in [(20.0, "L2", &l.l2), (112.0, "L1", &l.l1), (380.0, "R1", &l.r1), (472.0, "R2", &l.r2)] {
            self.shape(c, self.rect(x, 4.0, 52.0, 26.0), 8.0, mix(base, 0.28), mix(base, 0.6));
            self.text(c, name, x + 26.0, 17.0, 16.0, muted, true, Anchor::Middle);
            label(c, v, x + 26.0, 44.0, Anchor::Middle);
        }
        // the cross
        let cross = [self.rect(64.0, 76.0, 18.0, 54.0), self.rect(46.0, 94.0, 54.0, 18.0)];
        for r in cross {
            c.fill(r.inset(-1), 0, line);
        }
        for r in cross {
            c.fill(r, 0, on_body);
        }
        for (x, v) in [(126.0, &l.ls), (386.0, &l.rs)] {
            self.shape(c, self.rect(x - 19.0, 167.0, 38.0, 38.0), 19.0, on_body, line);
            c.fill(self.rect(x - 10.0, 176.0, 20.0, 20.0), (10.0 * self.k).round() as i32, mix(body, 0.45));
            label(c, v, x, 153.0, Anchor::Middle);
        }
        let face = [
            (454.0, 144.0, "B", &l.b, 454.0, 175.0, Anchor::Middle),
            (454.0, 108.0, "X", &l.x, 454.0, 81.0, Anchor::Middle),
            (428.0, 126.0, "Y", &l.y, 406.0, 125.0, Anchor::End),
            (480.0, 126.0, "A", &l.a, 502.0, 125.0, Anchor::Start),
        ];
        for (x, y, name, v, lx, ly, anchor) in face {
            self.shape(c, self.rect(x - 16.0, y - 16.0, 32.0, 32.0), 16.0, on_body, line);
            self.text(c, name, x, y, 16.0, muted, true, Anchor::Middle);
            label(c, v, lx, ly, anchor);
        }
    }
}

/// □ △ ○ ✕ in a `size` square at (x, y), in lines `t` px thick made of fills.
fn draw_symbol(c: &mut dyn Canvas, symbol: char, x: i32, y: i32, size: i32, t: i32, color: Color) {
    let s = (size - t) as f32;
    let mut line = |from: (f32, f32), to: (f32, f32)| {
        let steps = ((to.0 - from.0).abs().max((to.1 - from.1).abs()) * s).ceil().max(1.0) as i32;
        for i in 0..=steps {
            let at = i as f32 / steps as f32;
            let (px, py) = (from.0 + (to.0 - from.0) * at, from.1 + (to.1 - from.1) * at);
            c.fill(Rect::new(x + (px * s).round() as i32, y + (py * s).round() as i32, t, t), 0, color);
        }
    };
    match symbol {
        '□' => {
            for (a, b) in [((0.0, 0.0), (1.0, 0.0)), ((1.0, 0.0), (1.0, 1.0)), ((1.0, 1.0), (0.0, 1.0)), ((0.0, 1.0), (0.0, 0.0))] {
                line(a, b);
            }
        }
        '△' => {
            for (a, b) in [((0.5, 0.0), (1.0, 0.9)), ((1.0, 0.9), (0.0, 0.9)), ((0.0, 0.9), (0.5, 0.0))] {
                line(a, b);
            }
        }
        '○' => {
            let at = |i: i32| {
                let turn = i as f32 / 16.0 * std::f32::consts::TAU;
                (0.5 + 0.5 * turn.cos(), 0.5 + 0.5 * turn.sin())
            };
            for i in 0..16 {
                line(at(i), at(i + 1));
            }
        }
        _ => {
            line((0.0, 0.0), (1.0, 1.0));
            line((1.0, 0.0), (0.0, 1.0));
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn profile(map: &[(&str, &str)]) -> Profile {
        let name = lume_core::pads::Name { en: "n".into(), pt: "n".into(), es: "n".into() };
        Profile { id: "p".into(), name, right_stick: false, map: map.iter().map(|(k, v)| (k.to_string(), v.to_string())).collect() }
    }

    #[test]
    fn the_turbo_and_the_sticks_in_words() {
        let two = profile(&[("b", "II"), ("a", "I")]);
        let l = labels(&two, "Stick", Some("turbo"));
        assert_eq!([l.y, l.x, l.b, l.a, l.l1, l.ls], ["II turbo", "I turbo", "II", "I", "", ""]);
        assert_eq!(labels(&two, "Stick", None).x, "");
        let l = labels(&profile(&[("ls", "lstick"), ("rs", "C")]), "Analóg.", None);
        assert_eq!([l.ls, l.rs], ["Analóg.", "C"]);
    }
}
