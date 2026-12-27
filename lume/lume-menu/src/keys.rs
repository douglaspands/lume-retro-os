//! The Controls screens of the Lume menu (msx-core 5.3): the list of the buttons and the grid of
//! the keys, from the lines of `lume_core::keyscreen`, with the measurements of the approved
//! prototype (design-das-telas.md, "Controles"; 640x480, scaled with the screen's height). The
//! confirmation and the notices are sheets of the menu ([`crate::draw`]).

use crate::draw::{draw_hints, fit, px, text_width, Fonts, Image, ACCENT, ACCENT_FG, FG, MUTED, OVERLAY, PANEL};
use lume_core::keyscreen::LIST_ROWS;

/// The keys at rest (the default theme's `tile_bg_opaque`)
const KEY: u32 = 0x22262c;

const VALUE_SIZE: f32 = 19.2;
const LIST_W: f32 = 440.0;
const LIST_H: f32 = 364.5;
const ROW_W: f32 = 409.6;
const ROW_STEP: f32 = 41.2;
/// From the panel's top to the first row, of the list and of the grids
const ROWS_TOP: f32 = 68.1;
/// The text inside a row
const ROW_PAD: f32 = 16.0;
const DOT: f32 = 9.6;
const DOT_GAP: f32 = 8.6;

/// A row of the list.
#[derive(Debug, Clone, PartialEq, Eq)]
struct Row {
    label: String,
    value: String,
    changed: bool,
    /// "Back to default", which can do it or not
    reset: Option<bool>,
}

#[derive(Debug, Clone, PartialEq, Eq)]
struct Cell {
    width: u32,
    caption: String,
    /// text only, no key
    label: bool,
    current: bool,
    focused: bool,
}

#[derive(Debug, Clone, PartialEq, Eq)]
enum Body {
    List { rows: Vec<Row>, focus: usize },
    Grid { rows: Vec<Vec<Cell>>, look: Look },
}

/// The measurements of a grid.
#[derive(Debug, Clone, Copy, PartialEq)]
struct Look {
    w: f32,
    h: f32,
    row_h: f32,
    /// the font of the keys; the space around each one is a tenth of it
    size: f32,
}

impl Eq for Look {}

const BOARD: Look = Look { w: 608.0, h: 388.2, row_h: 39.0, size: 20.0 };
const PAD: Look = Look { w: 440.0, h: 360.1, row_h: 56.0, size: 22.4 };

/// What a `keys` line draws.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Keys {
    title: String,
    /// at the right of the title: the scope of the list, the focused key of a grid
    side: String,
    hints: Vec<(String, String)>,
    body: Body,
}

fn cell(s: &str) -> Option<Cell> {
    let digits = s.find(|c: char| !c.is_ascii_digit())?;
    let (width, rest) = (s[..digits].parse().ok()?, &s[digits..]);
    let kind = rest.chars().next()?;
    if width == 0 || !".csb=".contains(kind) {
        return None;
    }
    Some(Cell { width, caption: rest[1..].into(), label: kind == '=', current: "cb".contains(kind), focused: "sb".contains(kind) })
}

/// The argument of a `keys` line; None for a broken one.
pub fn parse(arg: &str) -> Option<Keys> {
    let (kind, rest) = arg.split_once(' ')?;
    let mut parts: Vec<&str> = rest.split('|').collect();
    if parts.len() < 3 {
        return None;
    }
    let words: Vec<&str> = parts[1].split('\t').collect();
    let (title, side) = parts[0].split_once('\t')?;
    let hints = words.chunks_exact(2).map(|h| (h[0].to_string(), h[1].to_string())).collect();
    let body = match kind {
        "list" => {
            let focus = parts.pop()?.parse().ok()?;
            let row = |r: &&str| {
                let mut f = r.split('\t');
                let (label, value, flag) = (f.next()?.into(), f.next()?.into(), f.next()?);
                let reset = match flag {
                    "r" => Some(true),
                    "o" => Some(false),
                    _ => None,
                };
                Some(Row { label, value, changed: flag == "c", reset })
            };
            let rows = parts[2..].iter().map(row).collect::<Option<Vec<_>>>().filter(|r| focus < r.len())?;
            Body::List { rows, focus }
        }
        "board" | "pad" => {
            let rows = parts[2..].iter().map(|r| r.split('\t').map(cell).collect()).collect::<Option<_>>()?;
            Body::Grid { rows, look: if kind == "board" { BOARD } else { PAD } }
        }
        _ => return None,
    };
    Some(Keys { title: title.into(), side: side.into(), hints, body })
}

/// The first row on the screen: one more is seen below the focus.
fn top(focus: usize, n: usize) -> usize {
    (focus + 2).saturating_sub(LIST_ROWS).min(n.saturating_sub(LIST_ROWS))
}

/// The panel (x, y, w, h), whole pixels.
fn panel(k: &Keys, sw: f32, sh: f32) -> (f32, f32, f32, f32) {
    let s = sh / 480.0;
    let (w, h) = match &k.body {
        Body::List { .. } => (LIST_W, LIST_H),
        Body::Grid { look, .. } => (look.w, look.h),
    };
    (((sw - w * s) / 2.0).round(), ((sh - h * s) / 2.0).round(), (w * s).round(), (h * s).round())
}

/// A key's box on the screen: the cell without the space around it.
fn key_box(k: &Keys, row: usize, i: usize, sw: f32, sh: f32) -> (f32, f32, f32, f32) {
    let s = sh / 480.0;
    let (x, y, w, _) = panel(k, sw, sh);
    let Body::Grid { rows, look } = &k.body else { return (x, y, 0.0, 0.0) };
    let unit = (w - 2.0 * px::ROW_INSET * s) / rows[row].iter().map(|c| c.width).sum::<u32>() as f32;
    let before = rows[row][..i].iter().map(|c| c.width).sum::<u32>() as f32;
    let gap = look.size * 0.1 * s;
    (
        x + px::ROW_INSET * s + before * unit + gap,
        y + (ROWS_TOP + look.row_h * row as f32) * s + gap,
        rows[row][i].width as f32 * unit - 2.0 * gap,
        look.row_h * s - 2.0 * gap,
    )
}

impl Keys {
    /// What the base depends on: moves of the focus keep it.
    pub fn base_key(&self) -> String {
        let kind = match &self.body {
            Body::List { .. } => "list",
            Body::Grid { look, .. } if *look == BOARD => "board",
            Body::Grid { .. } => "pad",
        };
        format!("keys {kind} {}", self.title)
    }

    /// The dimmed game, the panel, the title and the keys at rest.
    pub fn draw_base(&self, img: &mut Image, fonts: &Fonts) {
        let (sw, sh) = (img.w as f32, img.h as f32);
        let s = sh / 480.0;
        img.dim(OVERLAY.1);
        let (x, y, w, h) = panel(self, sw, sh);
        img.round_rect(x, y, w, h, px::PANEL_RADIUS * s, PANEL, 1.0);
        img.text(fonts, &fonts.medium, &self.title, px::TITLE_SIZE * s, x + px::TEXT_X * s, y, px::TITLE_H * s, FG);
        img.round_rect(x + px::ROW_INSET * s, y + px::TITLE_H * s - 1.0, w - 2.0 * px::ROW_INSET * s, 1.0, 0.0, MUTED, 0.35);
        if let Body::Grid { rows, look } = &self.body {
            for (r, row) in rows.iter().enumerate() {
                for (i, c) in row.iter().enumerate() {
                    let (kx, ky, kw, kh) = key_box(self, r, i, sw, sh);
                    if c.label {
                        img.text(fonts, &fonts.regular, &c.caption, VALUE_SIZE * s, kx + 4.0 * s, ky, kh, MUTED);
                    } else {
                        img.round_rect(kx, ky, kw, kh, px::ROW_RADIUS * s, KEY, 1.0);
                        caption(img, fonts, &fonts.medium, &c.caption, look.size * s, (kx, ky, kw, kh), FG);
                    }
                }
            }
        }
    }

    /// What changes with the focus, over the base.
    pub fn draw_over(&self, img: &mut Image, fonts: &Fonts) {
        let (sw, sh) = (img.w as f32, img.h as f32);
        let s = sh / 480.0;
        let (x, y, w, _) = panel(self, sw, sh);
        let grid = matches!(self.body, Body::Grid { .. });
        let (font, size, color) = if grid { (&fonts.bold, px::TITLE_SIZE * s, ACCENT) } else { (&fonts.regular, VALUE_SIZE * s, MUTED) };
        img.text(fonts, font, &self.side, size, x + w - px::TEXT_X * s - text_width(font, &self.side, size), y, px::TITLE_H * s, color);
        match &self.body {
            Body::List { rows, focus } => self.draw_list(img, fonts, rows, *focus),
            Body::Grid { rows, look } => {
                // the focus last: its ring goes over the keys around it
                let cells = || rows.iter().enumerate().flat_map(|(r, row)| row.iter().enumerate().map(move |(i, c)| (r, i, c)));
                for (r, i, c) in cells().filter(|c| c.2.current && !c.2.focused).chain(cells().filter(|c| c.2.focused)) {
                    let (kx, ky, kw, kh) = key_box(self, r, i, sw, sh);
                    if c.focused {
                        let ring = look.size * 0.13 * s;
                        img.round_rect(kx - ring, ky - ring, kw + 2.0 * ring, kh + 2.0 * ring, px::ROW_RADIUS * s + ring, ACCENT, 1.0);
                        caption(img, fonts, &fonts.bold, &c.caption, look.size * s, (kx, ky, kw, kh), ACCENT_FG);
                    }
                    if c.current {
                        // the key in use now: a bar at its foot
                        let bar = look.size * 0.16 * s;
                        let color = if c.focused { ACCENT_FG } else { ACCENT };
                        img.round_rect(kx + 0.18 * kw, ky + kh - look.size * 0.08 * s - bar, 0.64 * kw, bar, bar / 2.0, color, 1.0);
                    }
                }
            }
        }
        let hints: Vec<(&str, &str)> = self.hints.iter().map(|(b, w)| (b.as_str(), w.as_str())).collect();
        draw_hints(img, fonts, &hints);
    }

    fn draw_list(&self, img: &mut Image, fonts: &Fonts, rows: &[Row], focus: usize) {
        let (sw, sh) = (img.w as f32, img.h as f32);
        let s = sh / 480.0;
        let (x, y, _, _) = panel(self, sw, sh);
        let (rx, rw, rh) = (x + px::ROW_INSET * s, ROW_W * s, ROW_STEP * s);
        let first = top(focus, rows.len());
        for (j, r) in rows.iter().enumerate().skip(first).take(LIST_ROWS) {
            let ry = y + (ROWS_TOP + ROW_STEP * (j - first) as f32) * s;
            let focused = j == focus;
            if focused {
                img.round_rect(rx, ry, rw, rh, px::ROW_RADIUS * s, ACCENT, 1.0);
            } else if r.reset.is_some() {
                img.round_rect(rx, ry.round(), rw, 1.0, 0.0, MUTED, 0.35);
            }
            let color = |rest: u32| if focused { ACCENT_FG } else { rest };
            img.text(fonts, &fonts.regular, &r.label, px::ITEM_SIZE * s, rx + ROW_PAD * s, ry, rh, color(if r.reset == Some(false) { MUTED } else { FG }));
            let font = if r.changed { &fonts.bold } else { &fonts.regular };
            let (size, right) = (VALUE_SIZE * s, rx + rw - ROW_PAD * s);
            let value = fit(font, &r.value, size, rw / 2.0);
            let vx = right - text_width(font, &value, size);
            let vc = color(if r.changed { ACCENT } else { FG });
            img.text(fonts, font, &value, size, vx, ry, rh, vc);
            if r.changed {
                let d = DOT * s;
                img.round_rect(vx - DOT_GAP * s - d, ry + (rh - d) / 2.0, d, d, d / 2.0, vc, 1.0);
            }
        }
        // the scroll bar
        let (bx, by, bw, bh) = (x + 424.0 * s, y + 71.3 * s, 6.4 * s, 281.9 * s);
        let n = rows.len().max(LIST_ROWS) as f32;
        img.round_rect(bx, by, bw, bh, bw / 2.0, MUTED, 0.3);
        img.round_rect(bx, by + bh * first as f32 / n, bw, bh * LIST_ROWS as f32 / n, bw / 2.0, ACCENT, 1.0);
    }
}

/// A caption in the middle of its key.
fn caption(img: &mut Image, fonts: &Fonts, font: &fontdue::Font, s: &str, size: f32, (x, y, w, h): (f32, f32, f32, f32), color: u32) {
    img.text(fonts, font, s, size, x + (w - text_width(font, s, size)) / 2.0, y, h, color);
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::bar::tests::fonts;
    use lume_core::input::Nav::{self, *};
    use lume_core::keymap::KeyMap;
    use lume_core::keyscreen::{sample, Screen, Step, View};
    use lume_core::testdir::TestDir;

    const LANGS: [&str; 3] = ["pt", "en", "es"];

    /// A screen after some presses, the writes made at once.
    fn press(s: &mut Screen, mut v: View, keys: &[Nav]) -> View {
        for n in keys {
            v = match s.nav(v, *n) {
                Step::Stay(v) => v,
                Step::Leave => View::List,
                Step::Save(c) => s.save_now(c).0,
            };
        }
        v
    }

    fn state(kind: KeyMap, d: &TestDir, keys: &[Nav], lang: &str) -> String {
        let mut s = sample(kind, d);
        let v = press(&mut s, View::List, keys);
        s.command(v, lang)
    }

    fn keys_of(line: &str) -> Keys {
        parse(line.strip_prefix("keys ").unwrap()).unwrap_or_else(|| panic!("{line}"))
    }

    fn picture(f: &Fonts, k: &Keys, w: usize, h: usize) -> Vec<u8> {
        let mut buf = vec![0x60u8; w * h * 4];
        let mut img = Image { px: &mut buf, w, h, pitch: w * 4 };
        k.draw_base(&mut img, f);
        k.draw_over(&mut img, f);
        buf
    }

    fn at(buf: &[u8], x: f32, y: f32) -> u32 {
        let o = (y as usize * 640 + x as usize) * 4;
        u32::from_le_bytes([buf[o], buf[o + 1], buf[o + 2], 0])
    }

    /// LUME_MENU_PNG=<folder>: the pictures, to look at beside the prototype's.
    fn save(name: &str, buf: &[u8]) {
        let Some(dir) = std::env::var_os("LUME_MENU_PNG") else { return };
        let file = std::fs::File::create(std::path::Path::new(&dir).join(format!("{name}.png"))).unwrap();
        let mut e = png::Encoder::new(std::io::BufWriter::new(file), 640, 480);
        e.set_color(png::ColorType::Rgb);
        let rgb: Vec<u8> = buf.chunks_exact(4).flat_map(|p| [p[2], p[1], p[0]]).collect();
        e.write_header().unwrap().write_image_data(&rgb).unwrap();
    }

    fn near(got: (f32, f32, f32, f32), want: (f32, f32, f32, f32), what: &str) {
        let d = [got.0 - want.0, got.1 - want.1, got.2 - want.2, got.3 - want.3];
        assert!(d.iter().all(|d| d.abs() <= 0.6), "{what}: {got:?}, the prototype {want:?}");
    }

    #[test]
    fn a_broken_line_draws_nothing() {
        for bad in ["", "list", "list A\tB|B\tBack|0", "list A\tB|B\tBack|x\ty\t|1", "list A\tB|B\tBack|x\ty|0", "board A\tB|B\tBack|4Q", "board A\tB|B\tBack|0.Q",
                    "board A\tB|B\tBack|4?Q", "other A\tB|B\tBack|4.Q", "pad A|B\tBack|4.Q"] {
            assert_eq!(parse(bad), None, "{bad:?}");
        }
        let k = parse("board Key for X\t\\|B\tBack|4b\\\t8=Num\t4.1").unwrap();
        let Body::Grid { rows, .. } = &k.body else { panic!() };
        assert_eq!((rows[0][0].caption.as_str(), rows[0][0].current, rows[0][0].focused), ("\\", true, true));
        assert_eq!((rows[0][1].label, rows[0][2].caption.as_str()), (true, "1"));
    }

    #[test]
    fn the_list_scrolls_with_one_row_after_the_focus() {
        let tops: Vec<usize> = (0..12).map(|i| top(i, 12)).collect();
        assert_eq!(tops, [0, 0, 0, 0, 0, 0, 1, 2, 3, 4, 5, 5]);
        assert_eq!((top(16, 17), top(0, 17)), (10, 0));
    }

    /// The sizes of design-das-telas.md, "Controles", at 640x480.
    #[test]
    fn the_boxes_match_the_ruler() {
        let d = TestDir::create("lume-keys-ruler");
        for lang in LANGS {
            for kind in [KeyMap::Msx, KeyMap::ColecoVision] {
                let k = keys_of(&state(kind, &d, &[], lang));
                near(panel(&k, 640.0, 480.0), (100.0, 57.8, 440.0, 364.5), "list");
            }
            let k = keys_of(&state(KeyMap::Msx, &d, &[A], lang));
            near(panel(&k, 640.0, 480.0), (16.0, 45.9, 608.0, 388.2), "board");
            // Q, the first key and the first digit of the number pad
            near(key_box(&k, 3, 1, 640.0, 480.0), (110.6, 233.1, 38.3, 35.0), "Q");
            near(key_box(&k, 0, 0, 640.0, 480.0), (26.0, 116.1, 207.4, 35.0), "button 1 + space");
            near(key_box(&k, 7, 1, 640.0, 480.0), (110.6, 389.1, 27.7, 35.0), "Num 0");
            let k = keys_of(&state(KeyMap::ColecoVision, &d, &[A], lang));
            near(panel(&k, 640.0, 480.0), (100.0, 59.9, 440.0, 360.1), "pad");
            near(key_box(&k, 0, 0, 640.0, 480.0), (110.2, 130.2, 80.3, 51.5), "1");
        }
    }

    #[test]
    fn every_text_fits_in_the_three_languages() {
        let Some(f) = fonts() else { return eprintln!("skipped: no Roboto on this host") };
        let d = TestDir::create("lume-keys-fit");
        for lang in LANGS {
            for kind in [KeyMap::Msx, KeyMap::ColecoVision] {
                let k = keys_of(&state(kind, &d, &[A], lang));
                let Body::Grid { rows, look } = &k.body else { panic!() };
                for (r, row) in rows.iter().enumerate() {
                    for (i, c) in row.iter().enumerate() {
                        let w = key_box(&k, r, i, 640.0, 480.0).2;
                        assert!(text_width(&f.bold, &c.caption, look.size) <= w, "{lang}: {:?} in {w}", c.caption);
                    }
                }
                // the longest key of the system as a change beside each button
                let long = rows.iter().flatten().map(|c| text_width(&f.bold, &c.caption, VALUE_SIZE)).fold(0.0, f32::max);
                assert!(long <= ROW_W / 2.0);
                let Body::List { rows, .. } = keys_of(&state(kind, &d, &[], lang)).body else { panic!() };
                for r in rows.iter().filter(|r| r.reset.is_none()) {
                    let w = text_width(&f.regular, &r.label, px::ITEM_SIZE) + long + DOT + DOT_GAP + 2.0 * ROW_PAD + 16.0;
                    assert!(w <= ROW_W, "{lang}: {r:?} {w}");
                }
            }
            // the title of the grid and the name at its right, the longest of each
            for (kind, keys) in [(KeyMap::Msx, vec![A]), (KeyMap::ColecoVision, vec![Up, Up, A])] {
                let k = keys_of(&state(kind, &d, &keys, lang));
                let w = text_width(&f.medium, &k.title, px::TITLE_SIZE) + text_width(&f.bold, &k.side, px::TITLE_SIZE);
                assert!(w + 2.0 * px::TEXT_X + 16.0 <= panel(&k, 640.0, 480.0).2, "{lang}: {}", k.title);
            }
        }
    }

    #[test]
    fn the_pictures_show_the_focus_the_change_and_the_key_in_use() {
        let Some(f) = fonts() else { return eprintln!("skipped: no Roboto on this host") };
        for lang in LANGS {
            for (sys, kind) in [("msx", KeyMap::Msx), ("col", KeyMap::ColecoVision)] {
                let d = TestDir::create(&format!("lume-keys-pic-{sys}-{lang}"));
                let draw = |name: &str, line: &str| {
                    let buf = picture(&f, &keys_of(line), 640, 480);
                    save(&format!("{name}-{sys}-{lang}"), &buf);
                    buf
                };
                let row = |i: f32| 58.0 + 68.1 + 41.2 * i;
                let b = draw("list-default", &state(kind, &d, &[], lang));
                assert_eq!(at(&b, 112.0, row(0.0) + 6.0), ACCENT, "the focus");
                assert_eq!(at(&b, 112.0, row(1.0) + 6.0), PANEL);
                assert_eq!((at(&b, 527.0, 135.0), at(&b, 101.0, 200.0)), (ACCENT, PANEL), "the thumb at the top");
                assert_ne!(at(&b, 527.0, 405.0), ACCENT, "the track under it");
                assert_eq!(at(&b, 5.0, 5.0), 0x1f1f1f, "the game dimmed");
                draw("list-reset-off", &state(kind, &d, &[Up], lang));
                // X changed, the focus on it and off it
                let line = state(kind, &d, &[Down, Down, A, Down, A], lang);
                draw("list-changed-focus", &line);
                let b = draw("list-changed", &state(kind, &d, &[Down], lang));
                let accent = |r: f32| (300..502).flat_map(|x| (4..37).map(move |y| (x, y))).filter(|(x, y)| at(&b, *x as f32, row(r) + *y as f32) == ACCENT).count();
                assert!(accent(2.0) > 60, "the dot and the key in the accent colour");
                assert_eq!(accent(3.0), 0, "a button not changed");
                draw("list-end", &state(kind, &d, &[Up], lang));
                // the grid on the key in use, then moved away from it
                let k = state(kind, &d, &[Down, Down, Down, A], lang);
                let b = draw("pick", &k);
                let k = keys_of(&k);
                let Body::Grid { rows, look } = &k.body else { panic!() };
                let (r, i) = rows.iter().enumerate().find_map(|(r, row)| Some((r, row.iter().position(|c| c.focused)?))).unwrap();
                let (x, y, w, h) = key_box(&k, r, i, 640.0, 480.0);
                assert_eq!(at(&b, x + 6.0, y + 4.0), ACCENT, "the focused key");
                assert_eq!(at(&b, x + w / 2.0, y - 1.5), ACCENT, "its ring");
                assert_eq!(at(&b, x + w / 2.0, y + h - look.size * 0.16), ACCENT_FG, "in use: the bar in the dark colour");
                let b = draw("pick-moved", &state(kind, &d, &[Down, Down, Down, A, Up], lang));
                assert_eq!(at(&b, x + 6.0, y + 4.0), KEY);
                assert_eq!(at(&b, x + w / 2.0, y + h - look.size * 0.16), ACCENT, "in use: the bar in the accent colour");
                // the sheets, drawn by the menu
                let mut s = sample(kind, &d);
                let v = press(&mut s, View::List, &[Up, A]);
                assert_eq!(v, View::Ask { yes: false });
                for (name, view) in [("confirm", v), ("failed", View::Failed { full: false }), ("full", View::Failed { full: true })] {
                    let line = s.command(view, lang);
                    let st = crate::draw::parse(line.strip_prefix("menu ").unwrap()).unwrap();
                    let r = crate::draw::panel_rect(&f, &st, 640.0, 480.0);
                    assert_eq!((r.0, r.2), (100.0, 440.0));
                    if name == "confirm" {
                        // the prototype: y 135.2, 209.6 high; the sheets of the menu are 7 px taller
                        assert!((r.1 - 135.2).abs() < 5.0 && (r.3 - 209.6).abs() < 8.0, "{r:?}");
                    }
                    let mut buf = vec![0x60u8; 640 * 480 * 4];
                    let mut img = Image { px: &mut buf, w: 640, h: 480, pitch: 2560 };
                    crate::draw::draw(&mut img, &f, &st, ("Escolher", "Voltar"), None);
                    save(&format!("{name}-{sys}-{lang}"), &buf);
                }
            }
        }
    }

    /// The menu with the line "Controls", alone and with the other console on the cable.
    #[test]
    fn the_menu_with_the_line_matches_the_ruler() {
        let Some(f) = fonts() else { return eprintln!("skipped: no Roboto on this host") };
        for (lang, first, call, rest) in [
            ("pt", "Encerrar jogo|Reiniciar", "Chamar GA36", "Controles|Gravar estado|Carregar estado|◀ Slot 1 ▶"),
            ("en", "End game|Reset", "Call GA36", "Controls|Save state|Load state|◀ Slot 1 ▶"),
            ("es", "Terminar juego|Reiniciar", "Llamar a GA36", "Controles|Guardar estado|Cargar estado|◀ Slot 1 ▶"),
        ] {
            for (name, line, y, h) in [
                ("menu", format!("Alpha|{first}|{rest}|2"), 78.3, 323.3),
                ("menu-call", format!("Alpha|{first}|{call}|{rest}|3"), 57.8, 364.5),
            ] {
                let st = crate::draw::parse(&line).unwrap();
                let r = crate::draw::panel_rect(&f, &st, 640.0, 480.0);
                assert!((r.1 - y).abs() <= 1.0 && (r.3 - h).abs() <= 1.0, "{lang} {name}: {r:?}, the prototype {y} {h}");
                let mut buf = vec![0x60u8; 640 * 480 * 4];
                let mut img = Image { px: &mut buf, w: 640, h: 480, pitch: 2560 };
                crate::draw::draw(&mut img, &f, &st, ("Escolher", "Voltar"), None);
                save(&format!("{name}-{lang}"), &buf);
            }
        }
    }

    #[test]
    fn another_screen_size_scales() {
        let Some(f) = fonts() else { return eprintln!("skipped: no Roboto on this host") };
        let d = TestDir::create("lume-keys-scale");
        let k = keys_of(&state(KeyMap::Msx, &d, &[A], "pt"));
        assert_eq!(panel(&k, 960.0, 720.0), (24.0, 69.0, 912.0, 582.0));
        for (w, h) in [(960, 720), (320, 240), (64, 48)] {
            picture(&f, &k, w, h);
        }
    }

    #[test]
    fn moves_keep_the_base() {
        let d = TestDir::create("lume-keys-base");
        let key = |keys: &[Nav]| keys_of(&state(KeyMap::Msx, &d, keys, "en")).base_key();
        assert_eq!(key(&[]), key(&[Down, Down]));
        assert_eq!(key(&[A]), key(&[A, Right, Down]));
        assert_ne!(key(&[A]), key(&[Down, A]), "another button: another title");
        assert_ne!(key(&[]), key(&[A]));
    }
}
