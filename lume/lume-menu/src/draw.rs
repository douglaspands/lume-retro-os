//! The Lume menu drawn in software into an XRGB8888 buffer (lume-hud-actions 3.4, D14), with
//! the measurements approved in the prototype (`docs/lume-launcher/design-das-telas.md`,
//! "Sobre o jogo", 640x480, 1em = 16 px). Sizes scale with the screen height.
//!
//! The state comes as the text of `LUME_MENU`: `title|item|...|focus`.

/// The tokens of the image's default theme (`themes/base.toml`).
pub const OVERLAY: (u32, f32) = (0x000000, 0.667);
pub const PANEL: u32 = 0x1b1f25;
pub const ACCENT: u32 = 0x4cc2ff;
pub const ACCENT_FG: u32 = 0x001018;
pub const FG: u32 = 0xf0f0f0;
pub const MUTED: u32 = 0x9aa0aa;
/// "Force close" out of focus (prototype `.warn`)
pub const WARN: u32 = 0xff8a80;

/// Prototype measurements at 640x480 (design-das-telas.md)
pub mod px {
    pub const PANEL_MIN_W: f32 = 300.0;
    pub const PANEL_RADIUS: f32 = 12.8;
    pub const TITLE_H: f32 = 58.0;
    pub const TITLE_SIZE: f32 = 22.4;
    pub const ITEMS_TOP: f32 = 68.0;
    pub const ROW_STEP: f32 = 47.6;
    pub const ROW_H: f32 = 46.0;
    pub const ROW_INSET: f32 = 8.0;
    pub const ROW_RADIUS: f32 = 5.0;
    pub const ITEM_SIZE: f32 = 20.0;
    pub const TEXT_X: f32 = 24.0;
    /// 276 px for 4 items in the measured panel: 68 + 3 x 47.6 + 46 + 19.2
    pub const BOTTOM_PAD: f32 = 19.2;
    /// More than 4 items (the save state items, launcher-adjustments 12.1 f): rows of 41.2 px
    /// (line height 1.3 instead of 1.6) and a smaller margin below, so the 7-item panel (y 57.8
    /// to 422.3, 364.5 high) stays clear of the hints at y 433.8 (design-das-telas.md, ruler of
    /// 2026-12-01): 68 + 6 x 41.2 + 39.6 + 9.7 = 364.5
    pub const ROW_STEP_MANY: f32 = 41.2;
    pub const ROW_H_MANY: f32 = 39.6;
    pub const BOTTOM_PAD_MANY: f32 = 9.7;
    /// the value at the right of a row (the slot's date): 17 px, at least 16 px from the label
    pub const VALUE_SIZE: f32 = 17.0;
    pub const VALUE_GAP: f32 = 16.0;
    pub const HINT_Y: f32 = 443.0;
    pub const HINT_SIZE: f32 = 19.2;
    pub const HINT_BADGE: f32 = 23.0;
    /// The line under the title of a sheet of the call to another console (lume-link 5.4, the
    /// prototype's `?tela=link-call-*`): 17 px muted, lines of 22 px, broken at the spaces, at
    /// most 3 lines; 6 px under the title's rule and 8 px over the first row; the panel 440 px
    /// wide at least so the text keeps to 2 or 3 lines
    pub const SUB_SIZE: f32 = 17.0;
    pub const SUB_LINE: f32 = 22.0;
    pub const SUB_TOP: f32 = 6.0;
    pub const SUB_BOTTOM: f32 = 8.0;
    pub const SUB_MAX_LINES: usize = 3;
    pub const SUB_PANEL_MIN_W: f32 = 440.0;
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct MenuState {
    pub title: String,
    /// the time at the right of the title, muted (launcher-adjustments 15.6): the title comes
    /// as `name\tHH:MM`; none without the tab
    pub time: Option<String>,
    /// the line under the title of a sheet (lume-link 5.4): the title comes as
    /// `name\ttime\tline` (the time may be empty); none without it
    pub sub: Option<String>,
    /// the card of a game that both cards have ("(SD2)", second-card D6), after the title and
    /// never cut: the title comes as `name\ttime\t\t(SD2)`; none without it
    pub mark: Option<String>,
    /// `label`, or `label\tvalue\thint` for a row with a value at its right and its own footer
    /// hint in place of A's while focused (the slot row: "◀ Slot 1 ▶", the date, "Change slot")
    pub items: Vec<String>,
    pub focus: usize,
}

/// The label, the value and the focused hint of an item.
pub fn cells(item: &str) -> (&str, Option<&str>, Option<&str>) {
    let mut it = item.splitn(3, '\t');
    let label = it.next().unwrap_or("");
    let value = it.next().filter(|v| !v.is_empty());
    let hint = it.next().filter(|h| !h.is_empty());
    (label, value, hint)
}

/// The rows' step, height and bottom margin for `n` items.
fn rows(n: usize) -> (f32, f32, f32) {
    if n > 4 {
        (px::ROW_STEP_MANY, px::ROW_H_MANY, px::BOTTOM_PAD_MANY)
    } else {
        (px::ROW_STEP, px::ROW_H, px::BOTTOM_PAD)
    }
}

/// Where a drawn triangle points.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Way {
    Left,
    Right,
    Up,
    Down,
}

/// ◀ and ▶ (the slot row, the hint of Fn+◀▶, the notice), ▲ and ▼ (the Controls screens): drawn as
/// triangles when the font has no glyph for them (Roboto has none, as for ★ in lume-ui's
/// glyphs.rs).
fn triangle_of(c: char) -> Option<Way> {
    match c {
        '◀' => Some(Way::Left),
        '▶' => Some(Way::Right),
        '▲' => Some(Way::Up),
        '▼' => Some(Way::Down),
        _ => None,
    }
}

/// The advance of a drawn triangle at `size`.
fn triangle_advance(size: f32) -> f32 {
    (0.55 * size).round() + 0.2 * size
}

/// A filled triangle, as a glyph: its bitmap sits on the middle of the
/// lower-case letters (4x4 supersampled).
fn triangle(way: Way, size: f32) -> (fontdue::Metrics, Vec<u8>) {
    let (w, h) = ((0.55 * size).round().max(3.0) as usize, (0.62 * size).round().max(3.0) as usize);
    let mut bitmap = Vec::with_capacity(w * h);
    for y in 0..h {
        for x in 0..w {
            let mut hits = 0u32;
            for sy in 0..4 {
                for sx in 0..4 {
                    let fx = (x as f32 + (sx as f32 + 0.5) / 4.0) / w as f32;
                    let fy = (y as f32 + (sy as f32 + 0.5) / 4.0) / h as f32;
                    // the point's distance along the arrow, 0 at the base, 1 at the tip
                    let (along, across) = match way {
                        Way::Left => (1.0 - fx, fy),
                        Way::Right => (fx, fy),
                        Way::Up => (1.0 - fy, fx),
                        Way::Down => (fy, fx),
                    };
                    hits += ((across - 0.5).abs() <= 0.5 * (1.0 - along)) as u32;
                }
            }
            bitmap.push((hits * 255 / 16) as u8);
        }
    }
    let m = fontdue::Metrics {
        xmin: (0.1 * size).round() as i32,
        ymin: (0.02 * size).round() as i32,
        width: w,
        height: h,
        advance_width: triangle_advance(size),
        ..Default::default()
    };
    (m, bitmap)
}

/// The symbols of a pad's buttons (controller-profiles): drawn, since Roboto lacks them.
fn is_symbol(c: char) -> bool {
    matches!(c, '□' | '△' | '○' | '✕')
}

fn symbol_advance(size: f32) -> f32 {
    (0.68 * size).round() + 0.1 * size
}

/// A symbol in lines, as a glyph as high as a capital letter (4x4 supersampled).
fn symbol(c: char, size: f32) -> (fontdue::Metrics, Vec<u8>) {
    let side = (0.68 * size).round().max(3.0);
    let half = (0.13 * size / 2.0).max(0.5);
    // the lines between the corners, inside the square by half their width
    let (lo, hi, mid) = (half, side - half, side / 2.0);
    let low = lo + (hi - lo) * 0.9;
    let lines: &[[f32; 4]] = match c {
        '□' => &[[lo, lo, hi, lo], [hi, lo, hi, hi], [hi, hi, lo, hi], [lo, hi, lo, lo]],
        '△' => &[[mid, lo, hi, low], [hi, low, lo, low], [lo, low, mid, lo]],
        '✕' => &[[lo, lo, hi, hi], [hi, lo, lo, hi]],
        _ => &[],
    };
    let from_line = |x: f32, y: f32, l: &[f32; 4]| {
        let (dx, dy) = (l[2] - l[0], l[3] - l[1]);
        let t = (((x - l[0]) * dx + (y - l[1]) * dy) / (dx * dx + dy * dy)).clamp(0.0, 1.0);
        (x - l[0] - t * dx).hypot(y - l[1] - t * dy)
    };
    let inside = |x: f32, y: f32| match lines {
        [] => ((x - mid).hypot(y - mid) - (hi - mid)).abs() <= half,
        _ => lines.iter().any(|l| from_line(x, y, l) <= half),
    };
    let n = side as usize;
    let mut bitmap = Vec::with_capacity(n * n);
    for i in 0..n * n {
        let at = |o: usize, s: usize| o as f32 + (s as f32 + 0.5) / 4.0;
        let hits = (0..16).filter(|s| inside(at(i % n, s % 4), at(i / n, s / 4))).count() as u32;
        bitmap.push((hits * 255 / 16) as u8);
    }
    let m = fontdue::Metrics { xmin: (0.05 * size).round() as i32, ymin: 0, width: n, height: n, advance_width: symbol_advance(size), ..Default::default() };
    (m, bitmap)
}

/// Parses `title|item|...|focus`; None for anything shorter or a bad focus.
pub fn parse(line: &str) -> Option<MenuState> {
    let parts: Vec<&str> = line.trim_end_matches(['\n', '\r']).split('|').collect();
    if parts.len() < 3 {
        return None;
    }
    let focus: usize = parts[parts.len() - 1].trim().parse().ok()?;
    let items: Vec<String> = parts[1..parts.len() - 1].iter().map(|s| s.to_string()).collect();
    let mut head = parts[0].splitn(4, '\t');
    let title = head.next().unwrap_or("").to_string();
    let time = head.next().map(|tm| tm.trim().to_string()).filter(|tm| !tm.is_empty());
    let sub = head.next().map(|s| s.trim().to_string()).filter(|s| !s.is_empty());
    let mark = head.next().map(|s| s.trim().to_string()).filter(|s| !s.is_empty());
    Some(MenuState { title, time, sub, mark, focus: focus.min(items.len() - 1), items })
}

/// The line under the title broken into lines of at most `max` px at `size` (a word wider keeps
/// its own line, cut with "…"); at most `px::SUB_MAX_LINES`, the last one cut with "…".
pub fn wrap(font: &fontdue::Font, s: &str, size: f32, max: f32) -> Vec<String> {
    let mut lines: Vec<String> = Vec::new();
    let mut cur = String::new();
    for word in s.split(' ').filter(|w| !w.is_empty()) {
        let next = if cur.is_empty() { word.to_string() } else { format!("{cur} {word}") };
        if cur.is_empty() || text_width(font, &next, size) <= max {
            cur = next;
        } else {
            lines.push(std::mem::replace(&mut cur, word.to_string()));
        }
    }
    if !cur.is_empty() {
        lines.push(cur);
    }
    if lines.len() > px::SUB_MAX_LINES {
        let rest = lines[px::SUB_MAX_LINES - 1..].join(" ");
        lines.truncate(px::SUB_MAX_LINES - 1);
        lines.push(format!("{rest}…"));
    }
    lines.into_iter().map(|l| fit(font, &l, size, max)).collect()
}

/// The lines of the sub-title in a panel `pw` px wide at scale `s`, and the height they take
/// (unscaled, 0 without a sub-title).
fn sub_block(fonts: &Fonts, st: &MenuState, pw: f32, s: f32) -> (Vec<String>, f32) {
    let Some(sub) = &st.sub else { return (Vec::new(), 0.0) };
    let lines = wrap(&fonts.regular, sub, px::SUB_SIZE * s, pw - 2.0 * px::TEXT_X * s);
    let h = px::SUB_TOP + lines.len() as f32 * px::SUB_LINE + px::SUB_BOTTOM;
    (lines, h)
}

/// `s` cut with "…" to fit `max` at `size` (the whole text when it fits).
pub fn fit(font: &fontdue::Font, s: &str, size: f32, max: f32) -> String {
    if text_width(font, s, size) <= max {
        return s.to_string();
    }
    let mut chars: Vec<char> = s.chars().collect();
    while !chars.is_empty() {
        chars.pop();
        let t = format!("{}…", chars.iter().collect::<String>().trim_end());
        if text_width(font, &t, size) <= max {
            return t;
        }
    }
    "…".to_string()
}

pub struct Fonts {
    /// shared: a face missing (or not needed) is another one, without a copy
    pub regular: Rc<fontdue::Font>,
    pub medium: Rc<fontdue::Font>,
    pub bold: Rc<fontdue::Font>,
    /// glyphs rasterized once (a move of the focus redraws the same letters; rasterizing them
    /// again on the Cortex-A7 made the menu slow to answer, J2 on the GA36)
    cache: std::cell::RefCell<std::collections::HashMap<(usize, char, u32), (fontdue::Metrics, Vec<u8>)>>,
    /// the folder of the whole faces and whether the bold one is used, while these may be the
    /// small copies ([`Fonts::cover`])
    whole: Option<(std::path::PathBuf, bool)>,
}

use std::rc::Rc;

/// The faces of the image (the launcher's Roboto).
pub const FONT_DIR: &str = "/usr/share/lume/fonts";

fn load(env: &str, path: std::path::PathBuf) -> Option<fontdue::Font> {
    let p = std::env::var_os(env).map(std::path::PathBuf::from).unwrap_or(path);
    let bytes = std::fs::read(p).ok()?;
    fontdue::Font::from_bytes(bytes, fontdue::FontSettings::default()).ok()
}

/// The bundled faces being parsed, one thread each ([`Fonts::start`]).
pub struct PendingFonts {
    regular: std::thread::JoinHandle<Option<fontdue::Font>>,
    medium: std::thread::JoinHandle<Option<fontdue::Font>>,
    bold: Option<std::thread::JoinHandle<Option<fontdue::Font>>>,
    whole: Option<(std::path::PathBuf, bool)>,
}

impl PendingFonts {
    /// Waits for the faces: None without the regular one; a missing medium is the regular,
    /// a missing (or not asked) bold the medium.
    pub fn finish(self) -> Option<Fonts> {
        let regular = Rc::new(self.regular.join().ok().flatten()?);
        let medium = self.medium.join().ok().flatten().map(Rc::new).unwrap_or_else(|| regular.clone());
        let bold = self.bold.and_then(|b| b.join().ok().flatten()).map(Rc::new).unwrap_or_else(|| medium.clone());
        Some(Fonts { whole: self.whole, ..Fonts::shared(regular, medium, bold) })
    }
}

impl Fonts {
    /// Roboto from /usr/share/lume/fonts (the launcher's), or LUME_FONT* for the tests.
    pub fn bundled() -> Option<Fonts> {
        Fonts::start(true).finish()
    }

    /// Starts parsing the bundled faces, each in its own thread: fontdue builds every glyph of
    /// a face when it parses it (about 17 ms per Roboto face on the PC, several hundred on the
    /// Cortex-A7), the slow part of a start of lume-menu. `bold` false: the bold face is not
    /// read (the loading screens of a game and of power never draw it). The faces are the small
    /// copies of `latin/` when the image has them (fast-boot 5.2): the whole ones held a loading
    /// screen for 0.6 s on the R36S. A text with other letters needs [`Fonts::cover`] first.
    pub fn start(bold: bool) -> PendingFonts {
        Fonts::start_in(std::path::Path::new(FONT_DIR), bold)
    }

    /// [`Fonts::start`] from the folder `dir` (LUME_FONT* still win).
    pub fn start_in(dir: &std::path::Path, bold: bool) -> PendingFonts {
        Fonts::start_faces(dir, bold, true)
    }

    fn start_faces(dir: &std::path::Path, bold: bool, small: bool) -> PendingFonts {
        let face = |env: &'static str, name: &str| {
            let (path, latin) = (dir.join(name), dir.join("latin").join(name));
            std::thread::spawn(move || small.then(|| load(env, latin)).flatten().or_else(|| load(env, path)))
        };
        PendingFonts {
            whole: small.then(|| (dir.to_path_buf(), bold)),
            regular: face("LUME_FONT", "Roboto-Regular.ttf"),
            medium: face("LUME_FONT_MEDIUM", "Roboto-Medium.ttf"),
            bold: bold.then(|| face("LUME_FONT_BOLD", "Roboto-Bold.ttf")),
        }
    }

    /// Before drawing `text`: the whole faces take the place of the small ones if it has a
    /// character they lack (a game's name in Greek or Cyrillic).
    pub fn cover(&mut self, text: &str) {
        let lacks = |c: char| !c.is_control() && triangle_of(c).is_none() && !is_symbol(c) && self.regular.lookup_glyph_index(c) == 0;
        if self.whole.is_none() || !text.chars().any(lacks) {
            return;
        }
        if let Some(f) = self.whole.take().and_then(|(dir, bold)| Fonts::start_faces(&dir, bold, false).finish()) {
            // with an empty glyph cache too: its keys are the addresses of the old faces
            *self = f;
        }
    }

    pub fn new(regular: fontdue::Font, medium: fontdue::Font, bold: fontdue::Font) -> Fonts {
        Fonts::shared(Rc::new(regular), Rc::new(medium), Rc::new(bold))
    }

    pub fn shared(regular: Rc<fontdue::Font>, medium: Rc<fontdue::Font>, bold: Rc<fontdue::Font>) -> Fonts {
        Fonts { regular, medium, bold, cache: Default::default(), whole: None }
    }

    /// A glyph of `font`, rasterized once per size.
    pub(crate) fn glyph<R>(&self, font: &fontdue::Font, c: char, size: f32, f: impl FnOnce(&fontdue::Metrics, &[u8]) -> R) -> R {
        let key = (font as *const fontdue::Font as usize, c, (size * 8.0).round() as u32);
        let mut cache = self.cache.borrow_mut();
        let (m, bitmap) = cache.entry(key).or_insert_with(|| match triangle_of(c) {
            Some(way) if font.lookup_glyph_index(c) == 0 => triangle(way, size),
            _ if is_symbol(c) => symbol(c, size),
            _ => font.rasterize(c, size),
        });
        f(m, bitmap)
    }
}

/// An XRGB8888 image in memory: our dumb buffer, or a test's.
pub struct Image<'a> {
    pub px: &'a mut [u8],
    pub w: usize,
    pub h: usize,
    pub pitch: usize,
}

fn rgb(c: u32) -> (u32, u32, u32) {
    ((c >> 16) & 0xff, (c >> 8) & 0xff, c & 0xff)
}

impl Image<'_> {
    /// The whole image in one color.
    pub fn clear(&mut self, color: u32) {
        let (r, g, b) = rgb(color);
        let px = [b as u8, g as u8, r as u8, 0xff];
        for y in 0..self.h {
            for p in self.px[y * self.pitch..y * self.pitch + self.w * 4].chunks_exact_mut(4) {
                p.copy_from_slice(&px);
            }
        }
    }

    /// One pixel blended at `a` (0-256), for the painters of other modules.
    pub fn blend_px(&mut self, x: i32, y: i32, color: u32, a: u32) {
        self.blend(x, y, color, a);
    }

    #[cfg(test)]
    pub fn get(&self, x: usize, y: usize) -> u32 {
        let o = y * self.pitch + x * 4;
        u32::from_le_bytes([self.px[o], self.px[o + 1], self.px[o + 2], self.px[o + 3]]) & 0xffffff
    }

    /// Blends `color` at `a` (0-256) into one pixel; integer math (the Cortex-A7 of the GA36).
    fn blend(&mut self, x: i32, y: i32, color: u32, a: u32) {
        if x < 0 || y < 0 || x as usize >= self.w || y as usize >= self.h || a == 0 {
            return;
        }
        let o = y as usize * self.pitch + x as usize * 4;
        let (r, g, b) = rgb(color);
        let a = a.min(256);
        let mix = |old: u8, new: u32| ((old as u32 * (256 - a) + new * a) >> 8) as u8;
        // XRGB8888 little endian: B G R X
        self.px[o] = mix(self.px[o], b);
        self.px[o + 1] = mix(self.px[o + 1], g);
        self.px[o + 2] = mix(self.px[o + 2], r);
        self.px[o + 3] = 0xff;
    }

    /// The whole image darkened toward black at `a` (0-1): the menu's background.
    pub fn dim(&mut self, a: f32) {
        let k = ((1.0 - a) * 256.0).round() as u32;
        for y in 0..self.h {
            let row = &mut self.px[y * self.pitch..y * self.pitch + self.w * 4];
            for p in row.chunks_exact_mut(4) {
                p[0] = ((p[0] as u32 * k) >> 8) as u8;
                p[1] = ((p[1] as u32 * k) >> 8) as u8;
                p[2] = ((p[2] as u32 * k) >> 8) as u8;
            }
        }
    }

    /// A rectangle with rounded corners (radius in px), blended at `a`.
    pub fn round_rect(&mut self, x: f32, y: f32, w: f32, h: f32, r: f32, color: u32, a: f32) {
        let (x0, y0, x1, y1) = (x.floor() as i32, y.floor() as i32, (x + w).ceil() as i32, (y + h).ceil() as i32);
        for py in y0..y1 {
            for px in x0..x1 {
                let (cx, cy) = (px as f32 + 0.5, py as f32 + 0.5);
                // distance into the nearest corner circle (only near the corners)
                let dx = (x + r - cx).max(cx - (x + w - r)).max(0.0);
                let dy = (y + r - cy).max(cy - (y + h - r)).max(0.0);
                let cover = if r > 0.0 && dx > 0.0 && dy > 0.0 {
                    (r - (dx * dx + dy * dy).sqrt() + 0.5).clamp(0.0, 1.0)
                } else {
                    1.0
                };
                let inside = (cx - x).min(x + w - cx).min(cy - y).min(y + h - cy).clamp(0.0, 1.0);
                let cov = a * cover.min(inside + 0.5).min(1.0);
                self.blend(px, py, color, (cov * 256.0).round() as u32);
            }
        }
    }

    /// Text with its top-left corner of the line at (x, line_top), line height `line_h`
    /// (the text is centred in it, like the prototype's line boxes).
    pub fn text(&mut self, fonts: &Fonts, font: &fontdue::Font, s: &str, size: f32, x: f32, line_top: f32, line_h: f32, color: u32) {
        let lm = font.horizontal_line_metrics(size);
        let (asc, desc) = lm.map(|m| (m.ascent, m.descent)).unwrap_or((size * 0.93, -size * 0.24));
        let baseline = line_top + (line_h - (asc - desc)) / 2.0 + asc;
        let mut pen = x;
        for c in s.chars() {
            pen += fonts.glyph(font, c, size, |m, bitmap| {
                let gx = pen.round() as i32 + m.xmin;
                let gy = baseline.round() as i32 - m.height as i32 - m.ymin;
                for row in 0..m.height {
                    for col in 0..m.width {
                        let cov = bitmap[row * m.width + col] as u32;
                        self.blend(gx + col as i32, gy + row as i32, color, cov + (cov >> 7));
                    }
                }
                m.advance_width
            });
        }
    }
}

/// `dst = from + (to - from) * a` per byte, a in 0-256: one step of the fade-in.
pub fn mix_into(dst: &mut [u8], from: &[u8], to: &[u8], a: u32) {
    for ((d, f), t) in dst.iter_mut().zip(from).zip(to) {
        *d = ((*f as u32 * (256 - a) + *t as u32 * a) >> 8) as u8;
    }
}

pub fn text_width(font: &fontdue::Font, s: &str, size: f32) -> f32 {
    s.chars()
        .map(|c| match triangle_of(c) {
            Some(_) if font.lookup_glyph_index(c) == 0 => triangle_advance(size),
            _ if is_symbol(c) => symbol_advance(size),
            _ => font.metrics(c, size).advance_width,
        })
        .sum()
}

/// The room of the card's mark after the title, with its gap (0 without one).
fn mark_width(fonts: &Fonts, st: &MenuState, size: f32) -> f32 {
    st.mark.as_ref().map_or(0.0, |m| lume_core::loading::SUFFIX_GAP * size + text_width(&fonts.medium, m, size))
}

/// The panel's rectangle for a state (x, y, w, h) on a w x h screen.
pub fn panel_rect(fonts: &Fonts, st: &MenuState, w: f32, h: f32) -> (f32, f32, f32, f32) {
    let s = h / 480.0;
    let mut content = text_width(&fonts.medium, &st.title, px::TITLE_SIZE * s);
    content += mark_width(fonts, st, px::TITLE_SIZE * s);
    if let Some(t) = &st.time {
        content += px::VALUE_GAP * s + text_width(&fonts.regular, t, px::TITLE_SIZE * s);
    }
    for i in &st.items {
        let (label, value, _) = cells(i);
        let mut iw = text_width(&fonts.regular, label, px::ITEM_SIZE * s);
        if let Some(v) = value {
            iw += px::VALUE_GAP * s + text_width(&fonts.regular, v, px::VALUE_SIZE * s);
        }
        content = content.max(iw);
    }
    let (step, row_h, bottom) = rows(st.items.len());
    let min_w = if st.sub.is_some() { px::SUB_PANEL_MIN_W } else { px::PANEL_MIN_W };
    let pw = (content + 2.0 * px::TEXT_X * s).max(min_w * s).min(w - 32.0 * s);
    let (_, sub_h) = sub_block(fonts, st, pw.round(), s);
    let ph = (px::ITEMS_TOP + sub_h + step * (st.items.len() as f32 - 1.0) + row_h + bottom) * s;
    (((w - pw) / 2.0).round(), ((h - ph) / 2.0).round(), pw.round(), ph.round())
}

/// Draws the menu over `img` (which already holds the game's last frame). `hints` are the
/// words of A and B ("Escolher", "Voltar"); `warn` is the item drawn in the warning color
/// out of focus ("Force close").
pub fn draw(img: &mut Image, fonts: &Fonts, st: &MenuState, hints: (&str, &str), warn: Option<&str>) {
    draw_base(img, fonts, st);
    draw_items(img, fonts, st, hints, warn);
}

/// What does not change with the focus: the dimmed game, the panel, the title. Drawn once per
/// list; a move of the focus only redraws the items and the hints over a copy.
pub fn draw_base(img: &mut Image, fonts: &Fonts, st: &MenuState) {
    let (w, h) = (img.w as f32, img.h as f32);
    let s = h / 480.0;
    img.dim(OVERLAY.1);
    let (x, y, pw, ph) = panel_rect(fonts, st, w, h);
    img.round_rect(x, y, pw, ph, px::PANEL_RADIUS * s, PANEL, 1.0);
    let size = px::TITLE_SIZE * s;
    match &st.time {
        // the time at the right, muted; a long name is cut with "…" before it
        Some(t) => {
            let tw = text_width(&fonts.regular, t, size);
            let tx = x + pw - px::TEXT_X * s - tw;
            let name = fit(&fonts.medium, &st.title, size, tx - px::VALUE_GAP * s - (x + px::TEXT_X * s) - mark_width(fonts, st, size));
            img.text(fonts, &fonts.medium, &name, size, x + px::TEXT_X * s, y, px::TITLE_H * s, FG);
            draw_mark(img, fonts, st, &name, size, x + px::TEXT_X * s, y, px::TITLE_H * s);
            img.text(fonts, &fonts.regular, t, size, tx, y, px::TITLE_H * s, MUTED);
        }
        None if st.mark.is_some() => {
            let name = fit(&fonts.medium, &st.title, size, pw - 2.0 * px::TEXT_X * s - mark_width(fonts, st, size));
            img.text(fonts, &fonts.medium, &name, size, x + px::TEXT_X * s, y, px::TITLE_H * s, FG);
            draw_mark(img, fonts, st, &name, size, x + px::TEXT_X * s, y, px::TITLE_H * s);
        }
        None => img.text(fonts, &fonts.medium, &st.title, size, x + px::TEXT_X * s, y, px::TITLE_H * s, FG),
    }
    img.round_rect(x + px::ROW_INSET * s, y + px::TITLE_H * s - 1.0, pw - 2.0 * px::ROW_INSET * s, 1.0, 0.0, MUTED, 0.35);
    // a sheet's line under the title, muted (lume-link 5.4)
    let (lines, _) = sub_block(fonts, st, pw, s);
    for (i, l) in lines.iter().enumerate() {
        let top = y + (px::TITLE_H + px::SUB_TOP + px::SUB_LINE * i as f32) * s;
        img.text(fonts, &fonts.regular, l, px::SUB_SIZE * s, x + px::TEXT_X * s, top, px::SUB_LINE * s, MUTED);
    }
}

/// The card's mark in the accent color, right after the title `name` drawn at `x`.
#[allow(clippy::too_many_arguments)]
fn draw_mark(img: &mut Image, fonts: &Fonts, st: &MenuState, name: &str, size: f32, x: f32, y: f32, h: f32) {
    if let Some(m) = &st.mark {
        let at = x + text_width(&fonts.medium, name, size) + lume_core::loading::SUFFIX_GAP * size;
        img.text(fonts, &fonts.medium, m, size, at, y, h, ACCENT);
    }
}

/// The items, the focused row and the footer hints, over the base. A row with a value shows
/// it at its right; a focused row with its own hint ("◀▶ Change slot") puts it in place of
/// A's in the footer.
pub fn draw_items(img: &mut Image, fonts: &Fonts, st: &MenuState, hints: (&str, &str), warn: Option<&str>) {
    let (w, h) = (img.w as f32, img.h as f32);
    let s = h / 480.0;
    let (x, y, pw, _) = panel_rect(fonts, st, w, h);
    let (step, row_h, _) = rows(st.items.len());
    let (_, sub_h) = sub_block(fonts, st, pw, s);
    let mut first = ("A", hints.0);
    for (i, item) in st.items.iter().enumerate() {
        let (label, value, hint) = cells(item);
        let ry = y + (px::ITEMS_TOP + sub_h + step * i as f32) * s;
        let focused = i == st.focus;
        if focused {
            img.round_rect(x + px::ROW_INSET * s, ry, pw - 2.0 * px::ROW_INSET * s, row_h * s, px::ROW_RADIUS * s, ACCENT, 1.0);
            if let Some(hint) = hint {
                first = ("◀▶", hint);
            }
        }
        let color = if focused { ACCENT_FG } else if Some(item.as_str()) == warn { WARN } else { FG };
        img.text(fonts, &fonts.regular, label, px::ITEM_SIZE * s, x + px::TEXT_X * s, ry, row_h * s, color);
        if let Some(v) = value {
            let vs = px::VALUE_SIZE * s;
            let vx = x + pw - px::TEXT_X * s - text_width(&fonts.regular, v, vs);
            img.text(fonts, &fonts.regular, v, vs, vx, ry, row_h * s, if focused { ACCENT_FG } else { MUTED });
        }
    }
    draw_hints(img, fonts, &footer(first, hints.1));
}

/// The footer's two hints in the Nintendo layout's order (launcher-adjustments 15.8): B left
/// of A; the slot row's ◀▶ stays first, as the arrows of every footer.
fn footer<'a>(first: (&'a str, &'a str), back: &'a str) -> [(&'a str, &'a str); 2] {
    if first.0 == "A" {
        [("B", back), first]
    } else {
        [first, ("B", back)]
    }
}

/// The footer hints at the bottom, like the launcher's: a round badge with the button's
/// letter, or a pill with the arrows, then the word.
pub(crate) fn draw_hints(img: &mut Image, fonts: &Fonts, hints: &[(&str, &str)]) {
    let (w, h) = (img.w as f32, img.h as f32);
    let s = h / 480.0;
    let size = px::HINT_SIZE * s;
    let badge = px::HINT_BADGE * s;
    let gap = 0.35 * 16.0 * s;
    let space = 1.2 * 16.0 * s;
    let key_size = size * 0.85;
    let badge_w = |key: &str| (text_width(&fonts.bold, key, key_size) + 0.5 * badge).max(badge);
    let total: f32 = hints.iter().map(|(k, word)| badge_w(k) + gap + text_width(&fonts.regular, word, size)).sum::<f32>() + space * hints.len().saturating_sub(1) as f32;
    let mut pen = (w - total) / 2.0;
    let top = px::HINT_Y * s;
    for &(key, word) in hints {
        let bw = badge_w(key);
        img.round_rect(pen, top, bw, badge, badge / 2.0, ACCENT, 1.0);
        let lw = text_width(&fonts.bold, key, key_size);
        img.text(fonts, &fonts.bold, key, key_size, pen + (bw - lw) / 2.0, top, badge, ACCENT_FG);
        pen += bw + gap;
        img.text(fonts, &fonts.regular, word, size, pen, top, badge, MUTED);
        pen += text_width(&fonts.regular, word, size) + space;
    }
}

/// Copies the game's frame into our XRGB8888 buffer (formats seen: XR24, AR24; RG16 too).
pub fn copy_frame(dst: &mut Image, src: &[u8], src_pitch: usize, fourcc: u32) {
    const XR24: u32 = u32::from_le_bytes(*b"XR24");
    const AR24: u32 = u32::from_le_bytes(*b"AR24");
    const RG16: u32 = u32::from_le_bytes(*b"RG16");
    for y in 0..dst.h {
        for x in 0..dst.w {
            let o = y * dst.pitch + x * 4;
            let px = match fourcc {
                XR24 | AR24 => {
                    let i = y * src_pitch + x * 4;
                    if i + 3 < src.len() { [src[i], src[i + 1], src[i + 2], 0xff] } else { [0, 0, 0, 0xff] }
                }
                RG16 => {
                    let i = y * src_pitch + x * 2;
                    if i + 1 < src.len() {
                        let v = u16::from_le_bytes([src[i], src[i + 1]]);
                        let (r, g, b) = ((v >> 11) & 31, (v >> 5) & 63, v & 31);
                        [(b << 3) as u8, (g << 2) as u8, (r << 3) as u8, 0xff]
                    } else {
                        [0, 0, 0, 0xff]
                    }
                }
                _ => [0, 0, 0, 0xff],
            };
            dst.px[o..o + 4].copy_from_slice(&px);
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn fonts() -> Option<Fonts> {
        // the launcher's Roboto when the host has it (LUME_FONT* or the Alpine path)
        Fonts::bundled().or_else(|| {
            let p = ["/usr/share/fonts/roboto/Roboto-Regular.ttf", "/usr/share/fonts/google-roboto/Roboto-Regular.ttf"]
                .into_iter()
                .find(|p| std::path::Path::new(p).exists())?;
            let f = fontdue::Font::from_bytes(std::fs::read(p).ok()?, fontdue::FontSettings::default()).ok()?;
            Some(Fonts::new(f.clone(), f.clone(), f))
        })
        // the fonts of the other tests (cache/tmp/fonts or LUME_TEST_FONTS)
        .or_else(crate::bar::tests::fonts)
    }

    /// With LUME_FONT_DIR, a folder as the image's (the whole faces and `latin/`): the fonts are
    /// not in git.
    #[test]
    fn a_text_out_of_the_small_faces_brings_the_whole_ones() {
        let Some(dir) = std::env::var_os("LUME_FONT_DIR") else { return };
        let dir = std::path::Path::new(&dir);
        let mut f = Fonts::start_in(dir, true).finish().unwrap();
        let whole = Fonts::start_faces(dir, true, false).finish().unwrap();
        let ours = "Pok\u{e9}mon: a\u{e7}\u{e3}o \u{25c0}\u{25b6}\u{2026}";
        f.cover(ours);
        f.cover("Fn+B\tMenu");
        assert!(f.whole.is_some(), "our own letters brought the whole faces");
        assert_eq!(text_width(&f.bold, ours, 24.0), text_width(&whole.bold, ours, 24.0));
        assert_eq!(f.regular.lookup_glyph_index('\u{3a9}'), 0);
        f.cover("\u{3a9}\u{3bc}\u{3ad}\u{3b3}\u{3b1}");
        assert!(f.whole.is_none() && f.regular.lookup_glyph_index('\u{3a9}') != 0 && f.bold.lookup_glyph_index('\u{3a9}') != 0);
        // nothing more to load for a letter that no face has
        f.cover("\u{65e5}");
    }

    #[test]
    fn parse_the_menu_line() {
        let s = parse("Alpha|Voltar ao jogo|Encerrar jogo|Reiniciar|1\n").unwrap();
        assert_eq!(s.title, "Alpha");
        assert_eq!(s.items, ["Voltar ao jogo", "Encerrar jogo", "Reiniciar"]);
        assert_eq!(s.focus, 1);
        assert_eq!(parse("A|B|9").unwrap().focus, 0, "focus past the end: the last item");
        for bad in ["", "-", "A|1", "A|B|x"] {
            assert!(parse(bad).is_none(), "{bad:?}");
        }
        assert_eq!(s.time, None);
        // launcher-adjustments 15.6: the time after a tab in the title
        let s = parse("Alpha\t21:40|End game|0").unwrap();
        assert_eq!((s.title.as_str(), s.time.as_deref()), ("Alpha", Some("21:40")));
        assert_eq!(parse("Alpha\t|End game|0").unwrap().time, None, "an empty time is none");
    }

    #[test]
    fn footer_has_b_left_of_a_and_the_arrows_first() {
        assert_eq!(footer(("A", "Escolher"), "Voltar"), [("B", "Voltar"), ("A", "Escolher")]);
        assert_eq!(footer(("◀▶", "Trocar slot"), "Voltar"), [("◀▶", "Trocar slot"), ("B", "Voltar")]);
    }

    #[test]
    fn time_at_the_right_of_the_title_and_a_long_name_cut() {
        let Some(f) = fonts() else {
            eprintln!("skipped: no Roboto on this host");
            return;
        };
        let with = parse("Exemplo de Jogo (Rev 1)\t21:40|Encerrar jogo|Reiniciar|0").unwrap();
        let without = parse("Exemplo de Jogo (Rev 1)|Encerrar jogo|Reiniciar|0").unwrap();
        let (_, _, w1, _) = panel_rect(&f, &with, 640.0, 480.0);
        let (_, _, w0, _) = panel_rect(&f, &without, 640.0, 480.0);
        assert!(w1 > w0, "the panel makes room for the time: {w0} -> {w1}");
        let mut buf = vec![0u8; 640 * 480 * 4];
        let mut img = Image { px: &mut buf, w: 640, h: 480, pitch: 640 * 4 };
        draw(&mut img, &f, &with, ("Escolher", "Voltar"), None);
        let (x, y, pw, _) = panel_rect(&f, &with, 640.0, 480.0);
        // some pixel of the time in the title line, in the last 70 px before the right margin,
        // muted (never the title's white)
        let right = (x + pw - 24.0) as usize;
        let line: Vec<u32> = (right - 70..right).flat_map(|xx| (y as usize + 15..y as usize + 45).map(move |yy| (xx, yy))).map(|(xx, yy)| img.get(xx, yy)).collect();
        assert!(line.iter().any(|&p| p != PANEL), "the time is drawn");
        assert!(!line.contains(&FG), "the time is muted, not white");
        // a name longer than the screen: cut with "…", the time still fits
        let long = "Um Nome de Jogo Muito Comprido Que Nao Cabe Na Largura Da Tela De Jeito Nenhum";
        let cut = fit(&f.medium, long, 22.4, 300.0);
        assert!(cut.ends_with('…') && text_width(&f.medium, &cut, 22.4) <= 300.0, "{cut}");
        assert_eq!(fit(&f.medium, "Alpha", 22.4, 300.0), "Alpha");
        let st = parse(&format!("{long}\t21:40|Encerrar jogo|0")).unwrap();
        let (_, _, pw, _) = panel_rect(&f, &st, 640.0, 480.0);
        assert!(pw <= 640.0 - 32.0, "the panel stays on the screen");
    }

    /// second-card D6: the title of a game on both cards says which one, whole after a cut name.
    #[test]
    fn the_card_of_a_repeated_game_after_the_title() {
        let s = parse("Game X\t21:40\t\t(SD2)|End game|0").unwrap();
        assert_eq!((s.title.as_str(), s.time.as_deref(), s.sub.as_deref(), s.mark.as_deref()), ("Game X", Some("21:40"), None, Some("(SD2)")));
        assert_eq!(parse("Game X\t21:40|End game|0").unwrap().mark, None);
        let Some(f) = fonts() else { return };
        let long = "Game X and the Long Road Through the Seven Valleys of the North, Second Part";
        let sw = text_width(&f.medium, "(SD2)", 22.4);
        for name in ["Game X", long] {
            for time in ["", "21:40"] {
                let st = parse(&format!("{name}\t{time}\t\t(SD2)|End game|Restart|1")).unwrap();
                let mut buf = vec![0u8; 640 * 480 * 4];
                let mut img = Image { px: &mut buf, w: 640, h: 480, pitch: 640 * 4 };
                draw(&mut img, &f, &st, ("Choose", "Back"), None);
                let (x, y, pw, _) = panel_rect(&f, &st, 640.0, 480.0);
                let xs: Vec<usize> = (0..640).filter(|xx| (y as usize + 5..y as usize + 45).any(|yy| img.get(*xx, yy) == ACCENT)).collect();
                let (x0, x1) = (xs[0] as f32, xs[xs.len() - 1] as f32);
                assert!((x1 - x0 - sw).abs() < 6.0 && x1 <= x + pw - 24.0, "{name:?} {time:?}: {x0}..{x1}, {sw} wide");
            }
        }
    }

    #[test]
    fn copy_converts_the_formats() {
        let mut buf = vec![0u8; 2 * 1 * 4];
        let mut img = Image { px: &mut buf, w: 2, h: 1, pitch: 8 };
        copy_frame(&mut img, &[0x10, 0x20, 0x30, 0x00, 0x40, 0x50, 0x60, 0x00], 8, u32::from_le_bytes(*b"XR24"));
        assert_eq!(img.get(0, 0), 0x302010);
        copy_frame(&mut img, &[0x00, 0xf8, 0xe0, 0x07], 4, u32::from_le_bytes(*b"RG16"));
        assert_eq!(img.get(0, 0), 0xf80000, "pure red in RGB565");
        assert_eq!(img.get(1, 0), 0x00fc00, "pure green in RGB565");
    }

    #[test]
    fn layout_matches_the_prototype_table() {
        let Some(f) = fonts() else {
            eprintln!("skipped: no Roboto on this host");
            return;
        };
        let st = parse("Exemplo de Jogo (Rev 1)|Voltar ao jogo|Encerrar jogo|Reiniciar|Menu do RetroArch|0").unwrap();
        // design-das-telas.md: panel of 4 items, 163/102 313x276 (pt)
        let (x, y, w, h) = panel_rect(&f, &st, 640.0, 480.0);
        assert_eq!(h, 276.0);
        assert_eq!(y, 102.0);
        // 313 px in the capture, made with Noto (the font of the capture's container); with
        // Roboto the title fits the 300 px minimum width of the panel
        assert!((300.0..=320.0).contains(&w), "width {w}");
        assert_eq!(x, ((640.0 - w) / 2.0).round(), "centred");
        let mut buf = vec![0u8; 640 * 480 * 4];
        let mut img = Image { px: &mut buf, w: 640, h: 480, pitch: 640 * 4 };
        draw(&mut img, &f, &st, ("Escolher", "Voltar"), None);
        // the background dimmed (black at 67%), the panel, the focused row in the accent
        assert_eq!(img.get(5, 5), 0x000000);
        assert_eq!(img.get(x as usize + 4, y as usize + 40), PANEL);
        assert_eq!(img.get(x as usize + 12, y as usize + 68 + 3), ACCENT, "row 0 at y+68");
        assert_ne!(img.get(x as usize + 12, y as usize + 68 + 47 + 3), ACCENT, "row 1 is not focused");
        // some text pixel of the title (not the plain panel) in the title line
        let title_has_text = (0..200).any(|dx| img.get(x as usize + 24 + dx, y as usize + 29) != PANEL);
        assert!(title_has_text);
        // the A badge of the footer in the accent at y 443..466
        let badge = (0..640).any(|xx| img.get(xx, 454) == ACCENT);
        assert!(badge);
        // LUME_MENU_PNG=<dir>: the picture, to look at (not part of the check)
        if let Ok(dir) = std::env::var("LUME_MENU_PNG") {
            write_ppm(&img, &std::path::Path::new(&dir).join("menu-pt.ppm"));
        }
    }

    /// A PPM, which the review converts or opens as it is (no image crate here).
    fn write_ppm(img: &Image, path: &std::path::Path) {
        let mut out = format!("P6\n{} {}\n255\n", img.w, img.h).into_bytes();
        for y in 0..img.h {
            for x in 0..img.w {
                let c = img.get(x, y);
                out.extend_from_slice(&[(c >> 16) as u8, (c >> 8) as u8, c as u8]);
            }
        }
        std::fs::write(path, out).unwrap();
    }

    #[test]
    fn items_carry_a_value_and_a_hint() {
        assert_eq!(cells("Voltar ao jogo"), ("Voltar ao jogo", None, None));
        assert_eq!(cells("◀ Slot 1 ▶\t28/11 21:40\tTrocar de slot"), ("◀ Slot 1 ▶", Some("28/11 21:40"), Some("Trocar de slot")));
        assert_eq!(cells("◀ Slot 2 ▶\tVazio"), ("◀ Slot 2 ▶", Some("Vazio"), None));
        // the 7 rows of 12.1 f; 4 or fewer keep the rows of 2026-11-17
        assert_eq!(rows(7), (41.2, 39.6, 9.7));
        assert_eq!(rows(4), (47.6, 46.0, 19.2));
        assert_eq!(rows(2), (47.6, 46.0, 19.2));
    }

    #[test]
    fn the_arrows_are_drawn_when_the_font_has_none() {
        let (m, b) = triangle(Way::Left, 20.0);
        assert_eq!((m.width, m.height), (11, 12));
        assert_eq!(b.len(), 11 * 12);
        // pointing left: the tip on the left edge's middle, the base on the right
        let at = |x: usize, y: usize| b[y * 11 + x];
        assert!(at(10, 2) == 255 && at(10, 9) == 255, "the base, full height on the right");
        assert!(at(0, 0) == 0 && at(0, 11) == 0, "the corners left of the tip are empty");
        assert!(at(1, 6) > 0, "the tip");
        let (_, r) = triangle(Way::Right, 20.0);
        assert!(r[2 * 11] == 255 && r[10] == 0, "▶ mirrors it");
        assert!((triangle_advance(20.0) - 15.0).abs() < 0.01);
        let (_, u) = triangle(Way::Up, 20.0);
        let (_, d) = triangle(Way::Down, 20.0);
        let row = |b: &[u8], y: usize| b[y * 11..(y + 1) * 11].iter().map(|p| u32::from(*p)).sum::<u32>();
        assert!(row(&u, 11) > row(&u, 6) && row(&u, 6) > row(&u, 0), "▲: the base below");
        assert!(row(&d, 0) > row(&d, 6) && row(&d, 6) > row(&d, 11), "▼ mirrors it");
    }

    #[test]
    fn layout_with_the_state_items_matches_the_ruler() {
        let Some(f) = fonts().or_else(crate::bar::tests::fonts) else {
            eprintln!("skipped: no Roboto on this host");
            return;
        };
        let line = "Exemplo de Jogo (Rev 1)|Voltar ao jogo|Gravar estado|Carregar estado|◀ Slot 1 ▶\t28/11 21:40\tTrocar de slot|Encerrar jogo|Reiniciar|Menu do RetroArch";
        let st = parse(&format!("{line}|3")).unwrap();
        // design-das-telas.md, ruler of 2026-12-01: the 7-item panel from y 57.8, 364.5 high,
        // ending 11.5 px above the hints (y 433.8)
        let (x, y, w, h) = panel_rect(&f, &st, 640.0, 480.0);
        assert_eq!((y, h), (58.0, 365.0));
        assert!(y + h < 433.8 - 8.0);
        assert!(w >= 300.0 && x == ((640.0 - w) / 2.0).round());
        let mut buf = vec![0u8; 640 * 480 * 4];
        let mut img = Image { px: &mut buf, w: 640, h: 480, pitch: 640 * 4 };
        draw(&mut img, &f, &st, ("Escolher", "Voltar"), None);
        // the focused slot row (4th, step 41.2) in the accent; the 3rd row is not
        let row = |i: f32| (y + 68.0 + 41.2 * i) as usize;
        assert_eq!(img.get(x as usize + 12, row(3.0) + 3), ACCENT);
        assert_ne!(img.get(x as usize + 12, row(2.0) + 3), ACCENT);
        // the date at the right of the row: text pixels near the panel's right edge, none in
        // the middle between the label and the date
        let right = (x + w) as usize - 24;
        let ink = |x0: usize, x1: usize| (x0..x1).any(|xx| (row(3.0)..row(3.0) + 39).any(|yy| img.get(xx, yy) != ACCENT));
        assert!(ink(right - 40, right), "the date");
        // the footer: "◀▶" in a pill instead of the A badge, the B badge after it
        let accent = |img: &Image| (443..466).map(|yy| (0..640).filter(|&xx| img.get(xx, yy) == ACCENT).count()).sum::<usize>();
        let pill = accent(&img);
        if let Ok(dir) = std::env::var("LUME_MENU_PNG") {
            write_ppm(&img, &std::path::Path::new(&dir).join("menu-slots-pt.ppm"));
        }
        // the same list with the focus on Back: the round A badge again, smaller than the pill
        let st = parse(&format!("{line}|0")).unwrap();
        let mut buf2 = vec![0u8; 640 * 480 * 4];
        let mut img2 = Image { px: &mut buf2, w: 640, h: 480, pitch: 640 * 4 };
        draw(&mut img2, &f, &st, ("Escolher", "Voltar"), None);
        let badges = accent(&img2);
        assert!(badges < pill, "{badges} < {pill}");
    }

    #[test]
    fn a_sheet_line_comes_after_the_time_field() {
        // lume-link 5.4: `title\ttime\tline`; the time may be empty
        let s = parse("Convite enviado\t\tEsperando o GA36 aceitar.|Cancelar|0").unwrap();
        assert_eq!((s.title.as_str(), s.time.as_deref(), s.sub.as_deref()), ("Convite enviado", None, Some("Esperando o GA36 aceitar.")));
        assert_eq!(s.items, ["Cancelar"]);
        let s = parse("Alpha\t21:40|End game|0").unwrap();
        assert_eq!(s.sub, None, "the menu of a game has no line under its title");
        assert_eq!(parse("A\t\t |B|0").unwrap().sub, None, "a blank line is none");
    }

    #[test]
    fn the_sheets_of_the_call_match_the_ruler() {
        let Some(f) = fonts() else {
            eprintln!("skipped: no Roboto on this host");
            return;
        };
        // the prototype's ?tela=link-call-wait and link-call-refused (jogo.html, 640x480): the panel
        // 440 px wide, the line under the title in 2 or 3 lines of 22 px, the rows after it
        for (line, rows_n) in [
            ("Convite enviado\t\tEsperando o GA36 aceitar. O jogo continua de onde parou.|Cancelar|0", 1usize),
            ("O GA36 não aceitou\t\tO convite foi recusado ou ninguém respondeu.|Chamar de novo|OK|1", 2),
            ("Procurando pelo cabo\t\tLigue o cabo USB-C nos dois consoles. Leva até 20 segundos.|Cancelar|0", 1),
            // lume-link 5.10, ?tela=link-invited: the question over a game, with a long name
            ("La R36S quiere jugar contigo\t\tSi aceptas, este juego se cierra y se abre Un Juego de Nombre Largo.|Aceptar|Rechazar|1", 2),
            ("Nenhuma consola en el cable\t\tRevisa el cable y que la otra consola esté encendida.|OK|0", 1),
        ] {
            let st = parse(line).unwrap();
            let (x, y, w, h) = panel_rect(&f, &st, 640.0, 480.0);
            assert_eq!(w, 440.0, "{line}");
            assert_eq!(x, 100.0);
            let lines = wrap(&f.regular, st.sub.as_deref().unwrap(), px::SUB_SIZE, w - 2.0 * px::TEXT_X);
            assert!((1..=3).contains(&lines.len()), "{lines:?}");
            let want = px::ITEMS_TOP + px::SUB_TOP + px::SUB_LINE * lines.len() as f32 + px::SUB_BOTTOM + px::ROW_STEP * (rows_n as f32 - 1.0) + px::ROW_H + px::BOTTOM_PAD;
            assert_eq!(h, want.round(), "{line}");
            assert!(y >= 40.0 && y + h <= 433.0, "clear of the hints: {y} {h}");
            let mut buf = vec![0u8; 640 * 480 * 4];
            let mut img = Image { px: &mut buf, w: 640, h: 480, pitch: 640 * 4 };
            draw(&mut img, &f, &st, ("Escolher", "Voltar"), None);
            // the line under the title is drawn muted in its band; the focused row lower down
            let band = (y + px::TITLE_H + px::SUB_TOP) as usize;
            let ink: Vec<u32> = (x as usize + 24..x as usize + 200).flat_map(|xx| (band..band + 22).map(move |yy| (xx, yy))).map(|(xx, yy)| img.get(xx, yy)).filter(|&p| p != PANEL).collect();
            assert!(!ink.is_empty() && !ink.contains(&FG), "muted text under the title");
            let first_row = y + px::ITEMS_TOP + px::SUB_TOP + px::SUB_LINE * lines.len() as f32 + px::SUB_BOTTOM;
            let focus_row = first_row + px::ROW_STEP * st.focus as f32;
            assert_eq!(img.get(x as usize + 12, focus_row as usize + 3), ACCENT, "{line}");
            if let Ok(dir) = std::env::var("LUME_MENU_PNG") {
                write_ppm(&img, &std::path::Path::new(&dir).join(format!("sheet-{}.ppm", st.title.len())));
            }
        }
        // a line too long for 3 lines ends with "…"
        let long = "palavra ".repeat(60);
        let l = wrap(&f.regular, &long, px::SUB_SIZE, 392.0);
        assert_eq!(l.len(), 3);
        assert!(l[2].ends_with('…'));
    }

    #[test]
    fn the_fade_mixes_toward_the_menu() {
        let mut dst = [0u8; 4];
        mix_into(&mut dst, &[0, 100, 200, 255], &[200, 100, 0, 255], 128);
        assert_eq!(dst, [100, 100, 100, 255]);
        mix_into(&mut dst, &[0, 100, 200, 255], &[200, 100, 0, 255], 256);
        assert_eq!(dst, [200, 100, 0, 255]);
    }
}
