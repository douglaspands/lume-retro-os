//! "Buttons" of the Lume menu (controller-profiles 3.2): the button profile and the drawing of the
//! console with what each of its buttons does, from the `pads` line of lume-run, with the
//! measurements of the approved prototype (design-das-telas.md, "Controle e botões"; 640x480, scaled
//! with the screen's height). The launcher has the same screen (lume-ui, pads_panel.rs).

use crate::draw::{draw_hints, fit, px, text_width, Fonts, Image, ACCENT, ACCENT_FG, FG, MUTED, OVERLAY, PANEL};

const W: f32 = 576.0;
const H: f32 = 345.4;
/// The line of a profile that waits for the next opening, under the drawing
const NOTE_H: f32 = 28.1;
/// The panel stands this much above the middle, clear of the hints
const UP: f32 = 21.6;
const TITLE_H: f32 = 60.2;
const SCOPE_SIZE: f32 = 19.2;
/// From the panel's top: the row of the profile, and the drawing
const ROW_TOP: f32 = 69.2;
const ROW_H: f32 = 38.2;
const ROW_PAD: f32 = 16.0;
const DRAW_X: f32 = 16.0;
const DRAW_TOP: f32 = 115.4;
const DRAW_H: f32 = 222.0;
/// The console's button, and the original one beside it
const NAME: f32 = 16.0;
const LABEL: f32 = 19.0;
/// The places of a `pads` line's labels, in its order.
const PLACES: usize = 10;

/// What a `pads` line draws.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Pads {
    title: String,
    scope: String,
    hints: Vec<(String, String)>,
    row: String,
    profile: String,
    /// y x b a l1 r1 l2 r2 ls rs; empty = the button does nothing
    labels: Vec<String>,
    note: String,
}

/// Where a text stands relative to its point.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Anchor {
    Start,
    Middle,
    End,
}

/// Where each label goes, in the drawing: the point (the middle of the line) and the anchor.
const LABELS: [(f32, f32, Anchor); PLACES] = [
    (406.0, 125.0, Anchor::End),
    (454.0, 81.0, Anchor::Middle),
    (454.0, 175.0, Anchor::Middle),
    (502.0, 125.0, Anchor::Start),
    (138.0, 44.0, Anchor::Middle),
    (406.0, 44.0, Anchor::Middle),
    (46.0, 44.0, Anchor::Middle),
    (498.0, 44.0, Anchor::Middle),
    (126.0, 153.0, Anchor::Middle),
    (386.0, 153.0, Anchor::Middle),
];

/// The argument of a `pads` line; None for a broken one.
pub fn parse(arg: &str) -> Option<Pads> {
    let parts: Vec<&str> = arg.split('|').collect();
    let [head, hints, row, labels, note] = parts[..] else { return None };
    let (title, scope) = head.split_once('\t')?;
    let (row, profile) = row.split_once('\t')?;
    let words: Vec<&str> = hints.split('\t').collect();
    let labels: Vec<String> = labels.split('\t').map(String::from).collect();
    (labels.len() == PLACES).then(|| Pads {
        title: title.into(),
        scope: scope.into(),
        hints: words.chunks_exact(2).map(|h| (h[0].to_string(), h[1].to_string())).collect(),
        row: row.into(),
        profile: profile.into(),
        labels,
        note: note.into(),
    })
}

/// `over` at `share` on `under`, opaque.
fn mix(under: u32, over: u32, share: f32) -> u32 {
    [16, 8, 0].iter().fold(0, |c, s| {
        let (a, b) = (((under >> s) & 0xff) as f32, ((over >> s) & 0xff) as f32);
        c | ((a + (b - a) * share).round() as u32) << s
    })
}

/// The panel (x, y, w, h), whole pixels.
fn panel(p: &Pads, sw: f32, sh: f32) -> (f32, f32, f32, f32) {
    let s = sh / 480.0;
    let h = H + if p.note.is_empty() { 0.0 } else { NOTE_H };
    (((sw - W * s) / 2.0).round(), ((sh - h * s) / 2.0 - UP * s).round(), (W * s).round(), (h * s).round())
}

/// A text of the drawing, its box (x, y, w, h) on the screen.
fn label_box(p: &Pads, fonts: &Fonts, i: usize, sw: f32, sh: f32) -> (f32, f32, f32, f32) {
    let s = sh / 480.0;
    let (px, py, _, _) = panel(p, sw, sh);
    let (x, cy, anchor) = LABELS[i];
    let w = text_width(label_font(p, fonts, i), label(p, i), LABEL * s);
    let x = px + (DRAW_X + x) * s;
    let left = match anchor {
        Anchor::Start => x,
        Anchor::Middle => x - w / 2.0,
        Anchor::End => x - w,
    };
    (left, py + (DRAW_TOP + cy - LABEL / 2.0) * s, w, LABEL * s)
}

fn label(p: &Pads, i: usize) -> &str {
    if p.labels[i].is_empty() { "–" } else { &p.labels[i] }
}

fn label_font<'a>(p: &Pads, fonts: &'a Fonts, i: usize) -> &'a fontdue::Font {
    if p.labels[i].is_empty() { &fonts.regular } else { &fonts.bold }
}

/// The parts of the console, in the coordinates of the prototype's drawing.
struct Body<'a, 'b> {
    img: &'a mut Image<'b>,
    x: f32,
    y: f32,
    s: f32,
}

impl Body<'_, '_> {
    fn fill(&mut self, (x, y, w, h): (f32, f32, f32, f32), r: f32, color: u32) {
        let s = self.s;
        self.img.round_rect(self.x + x * s, self.y + y * s, w * s, h * s, r * s, color, 1.0);
    }

    /// A shape with a line around it.
    fn shape(&mut self, (x, y, w, h): (f32, f32, f32, f32), r: f32, color: u32, line: u32) {
        self.fill((x - 1.0, y - 1.0, w + 2.0, h + 2.0), r + 1.0, line);
        self.fill((x, y, w, h), r, color);
    }

    fn name(&mut self, fonts: &Fonts, name: &str, x: f32, cy: f32) {
        let (s, size) = (self.s, NAME * self.s);
        let left = self.x + x * s - text_width(&fonts.bold, name, size) / 2.0;
        self.img.text(fonts, &fonts.bold, name, size, left, self.y + cy * s - size / 2.0, size, MUTED);
    }

    fn draw(&mut self, fonts: &Fonts) {
        let on = |under: u32, share: f32| mix(under, MUTED, share);
        let body = on(PANEL, 0.12);
        self.shape((2.0, 62.0, 540.0, 156.0), 26.0, body, on(PANEL, 0.45));
        self.fill((180.0, 76.0, 148.0, 120.0), 6.0, on(body, 0.18));
        for (x, name) in [(20.0, "L2"), (112.0, "L1"), (380.0, "R1"), (472.0, "R2")] {
            self.shape((x, 4.0, 52.0, 26.0), 8.0, on(PANEL, 0.28), on(PANEL, 0.6));
            self.name(fonts, name, x + 26.0, 17.0);
        }
        let (button, line) = (on(body, 0.28), on(body, 0.6));
        let cross = [(64.0, 76.0, 18.0, 54.0), (46.0, 94.0, 54.0, 18.0)];
        for (x, y, w, h) in cross {
            self.fill((x - 1.0, y - 1.0, w + 2.0, h + 2.0), 0.0, line);
        }
        for r in cross {
            self.fill(r, 0.0, button);
        }
        for x in [126.0, 386.0] {
            self.shape((x - 19.0, 167.0, 38.0, 38.0), 19.0, button, line);
            self.fill((x - 10.0, 176.0, 20.0, 20.0), 10.0, on(body, 0.45));
        }
        for (x, y, name) in [(454.0, 144.0, "B"), (454.0, 108.0, "X"), (428.0, 126.0, "Y"), (480.0, 126.0, "A")] {
            self.shape((x - 16.0, y - 16.0, 32.0, 32.0), 16.0, button, line);
            self.name(fonts, name, x, y);
        }
    }
}

impl Pads {
    /// What the base depends on: another profile keeps it.
    pub fn base_key(&self) -> String {
        format!("pads {} {}", self.title, self.note)
    }

    /// The dimmed game, the panel, the title, the console and the line under it.
    pub fn draw_base(&self, img: &mut Image, fonts: &Fonts) {
        let (sw, sh) = (img.w as f32, img.h as f32);
        let s = sh / 480.0;
        img.dim(OVERLAY.1);
        let (x, y, w, h) = panel(self, sw, sh);
        img.round_rect(x, y, w, h, px::PANEL_RADIUS * s, PANEL, 1.0);
        img.text(fonts, &fonts.medium, &self.title, px::TITLE_SIZE * s, x + px::TEXT_X * s, y, TITLE_H * s, FG);
        let size = SCOPE_SIZE * s;
        img.text(fonts, &fonts.regular, &self.scope, size, x + w - px::TEXT_X * s - text_width(&fonts.regular, &self.scope, size), y, TITLE_H * s, MUTED);
        img.round_rect(x + px::ROW_INSET * s, y + TITLE_H * s - 1.0, w - 2.0 * px::ROW_INSET * s, 1.0, 0.0, MUTED, 0.35);
        Body { img, x: x + DRAW_X * s, y: y + DRAW_TOP * s, s }.draw(fonts);
        let size = px::SUB_SIZE * s;
        let left = x + (w - text_width(&fonts.regular, &self.note, size)) / 2.0;
        img.text(fonts, &fonts.regular, &self.note, size, left, y + (DRAW_TOP + DRAW_H) * s, NOTE_H * s, MUTED);
    }

    /// What changes with the profile, over the base.
    pub fn draw_over(&self, img: &mut Image, fonts: &Fonts) {
        let (sw, sh) = (img.w as f32, img.h as f32);
        let s = sh / 480.0;
        let (x, y, w, _) = panel(self, sw, sh);
        let (rx, ry, rw, rh) = (x + px::ROW_INSET * s, y + ROW_TOP * s, w - 2.0 * px::ROW_INSET * s, ROW_H * s);
        img.round_rect(rx, ry, rw, rh, px::ROW_RADIUS * s, ACCENT, 1.0);
        img.text(fonts, &fonts.regular, &self.row, px::ITEM_SIZE * s, rx + ROW_PAD * s, ry, rh, ACCENT_FG);
        let size = px::VALUE_SIZE * s;
        let value = format!("◀ {} ▶", fit(&fonts.regular, &self.profile, size, rw / 2.0));
        img.text(fonts, &fonts.regular, &value, size, rx + rw - ROW_PAD * s - text_width(&fonts.regular, &value, size), ry, rh, ACCENT_FG);
        for i in 0..PLACES {
            let (lx, ly, _, lh) = label_box(self, fonts, i, sw, sh);
            let color = if self.labels[i].is_empty() { MUTED } else { ACCENT };
            img.text(fonts, label_font(self, fonts, i), label(self, i), LABEL * s, lx, ly, lh, color);
        }
        let hints: Vec<(&str, &str)> = self.hints.iter().map(|(b, w)| (b.as_str(), w.as_str())).collect();
        draw_hints(img, fonts, &hints);
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::bar::tests::fonts;
    use lume_core::catalog::Catalog;
    use lume_core::gametext::{text, Text};

    const LANGS: [&str; 3] = ["pt", "en", "es"];

    /// A line as lume-run writes it (menu.rs, `pads_command`).
    fn line(lang: &str, profile: &str, labels: &[String], note: bool) -> String {
        let t = |x| text(lang, x, "");
        let note = if note { t(Text::PadsNextX) } else { String::new() };
        format!("{}\t{}|◀▶\t{}\tB\t{}\tA\t{}|{}\t{profile}|{}|{note}", t(Text::PadsTitle), t(Text::KeysScope), t(Text::KeysChange), t(Text::HintBack), t(Text::HintSelect), t(Text::PadsProfile), labels.join("\t"))
    }

    /// Every profile of the catalog that the screen may show: (system, profile, labels).
    fn all(lang: &str) -> Vec<(String, String, Vec<String>)> {
        let cat = Catalog::load(&lume_core::testdir::repo_catalog()).unwrap();
        let mut out = Vec::new();
        for s in &cat.systems {
            for p in s.pads.iter().filter(|p| p.profiles.len() > 1) {
                for f in &p.profiles {
                    let get = |k: &str| match f.map.get(k).map(String::as_str) {
                        Some("stick" | "lstick" | "rstick") => text(lang, Text::PadsStick, ""),
                        v => v.unwrap_or_default().to_string(),
                    };
                    let labels = ["y", "x", "b", "a", "l1", "r1", "l2", "r2", "ls", "rs"].map(get).to_vec();
                    out.push((format!("{}-{}-{}", s.id, p.id, f.id), f.name.get(lang).to_string(), labels));
                }
            }
        }
        out
    }

    fn picture(f: &Fonts, p: &Pads, w: usize, h: usize) -> Vec<u8> {
        let mut buf = vec![0x60u8; w * h * 4];
        let mut img = Image { px: &mut buf, w, h, pitch: w * 4 };
        p.draw_base(&mut img, f);
        p.draw_over(&mut img, f);
        buf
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

    fn at(buf: &[u8], x: f32, y: f32) -> u32 {
        let o = (y as usize * 640 + x as usize) * 4;
        u32::from_le_bytes([buf[o], buf[o + 1], buf[o + 2], 0])
    }

    #[test]
    fn a_broken_line_draws_nothing() {
        let good = line("en", "Fight", &vec![String::new(); 10], false);
        assert!(parse(&good).is_some());
        for bad in ["", "-", "A\tB|B\tBack|P\tF|a\tb|", "A|B\tBack|P\tF|\t\t\t\t\t\t\t\t\t|", "A\tB|B\tBack|P|\t\t\t\t\t\t\t\t\t|"] {
            assert_eq!(parse(bad), None, "{bad:?}");
        }
        assert_eq!(parse(&format!("{good}|more")), None);
    }

    /// The prototype in Google Chrome at 640x480 with one row (2027-01-02), and the two rows' ruler of
    /// design-das-telas.md less the row of the pad: the panel, the row and the drawing.
    #[test]
    fn the_boxes_match_the_ruler() {
        for lang in LANGS {
            for (note, y, h) in [(false, 45.7, 345.4), (true, 31.7, 373.5)] {
                let p = parse(&line(lang, "x", &vec![String::new(); 10], note)).unwrap();
                let r = panel(&p, 640.0, 480.0);
                let near = |a: f32, b: f32| (a - b).abs() <= 0.6;
                assert!(near(r.0, 32.0) && near(r.1, y) && near(r.2, 576.0) && near(r.3, h), "{lang}: {r:?}, the prototype {y} {h}");
                assert!(r.1 + r.3 < px::HINT_Y - 8.0, "clear of the hints");
            }
        }
    }

    #[test]
    fn no_text_is_cut_nor_over_another_in_the_three_languages() {
        let Some(f) = fonts() else { return eprintln!("skipped: no Roboto on this host") };
        let mut widest: f32 = 0.0;
        for lang in LANGS {
            for (id, name, labels) in all(lang) {
                let p = parse(&line(lang, &name, &labels, true)).unwrap();
                let w = text_width(&f.regular, &name, px::VALUE_SIZE);
                widest = widest.max(w);
                assert!(w <= 280.0, "{lang} {id}: {name} {w}");
                let boxes: Vec<_> = (0..PLACES).map(|i| label_box(&p, &f, i, 640.0, 480.0)).collect();
                let (px0, _, pw, _) = panel(&p, 640.0, 480.0);
                for (i, a) in boxes.iter().enumerate() {
                    assert!(a.0 >= px0 + DRAW_X && a.0 + a.2 <= px0 + pw - DRAW_X, "{lang} {id} {i}: {a:?}");
                    for b in &boxes[i + 1..] {
                        assert!(a.0 + a.2 <= b.0 || b.0 + b.2 <= a.0 || a.1 + a.3 <= b.1 || b.1 + b.3 <= a.1, "{lang} {id}: {a:?} over {b:?}");
                    }
                }
                let title = text_width(&f.medium, &p.title, px::TITLE_SIZE) + text_width(&f.regular, &p.scope, SCOPE_SIZE);
                assert!(title + 2.0 * px::TEXT_X + 16.0 <= W);
                assert!(text_width(&f.regular, &p.note, px::SUB_SIZE) <= W - 2.0 * px::TEXT_X, "{lang}: {}", p.note);
            }
        }
        assert!(widest > 60.0, "the names of the catalog were measured: {widest}");
    }

    #[test]
    fn the_pictures_show_the_row_and_what_each_button_does() {
        let Some(f) = fonts() else { return eprintln!("skipped: no Roboto on this host") };
        for lang in LANGS {
            for (id, name, labels) in all(lang) {
                let p = parse(&line(lang, &name, &labels, id.starts_with("saturn"))).unwrap();
                let buf = picture(&f, &p, 640, 480);
                save(&format!("pads-{id}-{lang}"), &buf);
                let (x, y, _, _) = panel(&p, 640.0, 480.0);
                assert_eq!(at(&buf, x + 12.0, y + ROW_TOP + 10.0), ACCENT, "the row of the profile");
                assert_eq!(at(&buf, x + 6.0, y + 200.0), PANEL);
                assert_eq!(at(&buf, 5.0, 5.0), 0x1f1f1f, "the game dimmed");
                for (i, l) in labels.iter().enumerate() {
                    let (bx, by, bw, bh) = label_box(&p, &f, i, 640.0, 480.0);
                    let accent = (0..bw as usize + 2).flat_map(|dx| (0..bh as usize + 2).map(move |dy| (dx, dy))).any(|(dx, dy)| at(&buf, bx + dx as f32, by + dy as f32) == ACCENT);
                    assert_eq!(accent, !l.is_empty(), "{lang} {id}: {l:?} at {i}");
                }
            }
            // the symbols of a pad with one profile today: drawn, not the box of a missing letter
            let labels = ["□", "△", "✕", "○", "L1", "R1", "L2", "R2", "", ""].map(String::from);
            let p = parse(&line(lang, "x", &labels, false)).unwrap();
            save(&format!("pads-symbols-{lang}"), &picture(&f, &p, 640, 480));
        }
    }

    /// The menu with the line "Buttons", as long as each name of the catalog, and with the other
    /// console on the cable: the prototype's boxes, and no value over its label.
    #[test]
    fn the_menu_with_the_line_matches_the_ruler() {
        let Some(f) = fonts() else { return eprintln!("skipped: no Roboto on this host") };
        for lang in LANGS {
            let t = |x| text(lang, x, "");
            let longest = all(lang).into_iter().map(|p| p.1).max_by_key(|n| n.chars().count());
            for (id, name, _) in all(lang) {
                let before = format!("{}|{}", t(Text::EndGame), t(Text::Reset));
                let rest = format!("{}\t{name}|{}|{}|◀ Slot 1 ▶\t28/11 21:40\t{}", t(Text::PadsTitle), t(Text::SaveState), t(Text::LoadState), t(Text::ChangeSlot));
                for (what, line, y, h) in [
                    ("menu", format!("Alpha|{before}|{rest}|2"), 78.3, 323.3),
                    ("menu-call", format!("Alpha|{before}|{}\tGA36|{rest}|3", t(Text::CallOther)), 57.8, 364.5),
                ] {
                    let st = crate::draw::parse(&line).unwrap();
                    let r = crate::draw::panel_rect(&f, &st, 640.0, 480.0);
                    assert!((r.1 - y).abs() <= 1.0 && (r.3 - h).abs() <= 1.0, "{lang} {what}: {r:?}, the prototype {y} {h}");
                    let need = text_width(&f.regular, &t(Text::PadsTitle), px::ITEM_SIZE) + px::VALUE_GAP + text_width(&f.regular, &name, px::VALUE_SIZE);
                    assert!(need + 2.0 * px::TEXT_X <= r.2 + 1.0, "{lang} {id}: {need} in {r:?}");
                    if longest.as_ref() != Some(&name) {
                        continue;
                    }
                    let mut buf = vec![0x60u8; 640 * 480 * 4];
                    let mut img = Image { px: &mut buf, w: 640, h: 480, pitch: 2560 };
                    crate::draw::draw(&mut img, &f, &st, (&t(Text::HintSelect), &t(Text::HintBack)), None);
                    save(&format!("{what}-pads-{id}-{lang}"), &buf);
                }
            }
        }
    }

    /// The notices of a change, whole in the three languages.
    #[test]
    fn the_notices_are_never_cut() {
        let Some(f) = fonts() else { return eprintln!("skipped: no Roboto on this host") };
        for lang in LANGS {
            let t = |x| text(lang, x, "");
            let mut lines = vec![format!("fail 3000 {}|{}|", t(Text::PadsFailedT), t(Text::PadsFailedX))];
            for (_, name, _) in all(lang) {
                lines.push(format!("ok 3000 {name}|{}|", t(Text::PadsNext)));
                lines.push(format!("ok 3000 {name}|{}|", t(Text::PadsMatch)));
            }
            for l in lines {
                let n = crate::note::parse(&l, std::time::Instant::now()).unwrap();
                // one at its widest was cut
                assert!(crate::note::rect(&f, &n, 640, 480).2 < 384, "{lang}: {l}");
            }
        }
    }

    #[test]
    fn another_screen_size_scales() {
        let Some(f) = fonts() else { return eprintln!("skipped: no Roboto on this host") };
        let p = parse(&line("pt", "x", &["A"; 10].map(String::from), false)).unwrap();
        assert_eq!(panel(&p, 960.0, 720.0).2, 864.0);
        for (w, h) in [(960, 720), (320, 240), (64, 48)] {
            picture(&f, &p, w, h);
        }
    }

    #[test]
    fn another_profile_keeps_the_base() {
        let key = |name: &str, note| parse(&line("en", name, &[name; 10].map(String::from), note)).unwrap().base_key();
        assert_eq!(key("A", false), key("B", false));
        assert_ne!(key("A", false), key("A", true));
    }
}
