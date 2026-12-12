//! The pictures of the boot splash (launcher-adjustments 11.2, D9, P-12), made from the
//! launcher's Roboto with fontdue, the rasterizer of this crate.
//!
//! The splash runs in the initramfs as a small static C program (`aports/lume-bootsel/
//! lume-splash.c`): no font file, no rasterizer and no theme parser on the boot path (P-58).
//! Its texts are pre-rendered here into `aports/lume-bootsel/splash-assets.h` as 4-bit alpha
//! masks already placed at 640x480, with the ruler of the approved prototype
//! (`docs/lume-launcher/design-das-telas.md`, screen 1 of 5.1 and section 11.1): the "lume"
//! wordmark with the accent dot, the step text and the step number under the bar, and the
//! discreet "R2 console" hint at the bottom, in en, pt and es. The splash fills the colours of
//! the image's default theme (`themes/base.toml`, the same tokens as draw.rs).
//!
//! `cargo test -p lume-menu splash_assets -- --ignored` writes the header again; the normal
//! test fails when the committed header is not what the fonts give (skipped without Roboto).

use crate::draw::{ACCENT, FG, MUTED};
use std::fmt::Write as _;
use std::path::PathBuf;

/// `bg` of themes/base.toml
pub const BG: u32 = 0x14161a;

/// The languages of the masks, in the order of the C tables.
const LANGS: [&str; 3] = ["en", "pt", "es"];
/// ld_b1..ld_b4 of the approved prototype (docs/lume-launcher/prototipo/src/i18n.js);
/// tests/unit/test_lume_splash.py keeps the two equal.
const STEPS: [[&str; 4]; 3] = [
    ["Starting the system", "Mounting the card", "Starting services", "Opening the launcher"],
    ["Iniciando o sistema", "Montando o cartão", "Iniciando os serviços", "Abrindo o launcher"],
    ["Iniciando el sistema", "Montando la tarjeta", "Iniciando los servicios", "Abriendo el launcher"],
];
/// ld_r2 of the prototype: the word after the R2 key in the hint
const HINT: [&str; 3] = ["console", "console", "consola"];

/// Ruler of the prototype at 640x480 (1em = 16 px).
mod px {
    pub const SCREEN_W: f32 = 640.0;
    pub const SCREEN_H: f32 = 480.0;
    /// the wordmark: 3.5em (56 px), weight 800 (Roboto has 700 at most), letter spacing
    /// .03em, line height 1.1; the dot .42em with a gap of .3em, centred on the line
    pub const BRAND_SIZE: f32 = 56.0;
    pub const BRAND_Y: f32 = 162.4;
    pub const BRAND_LH: f32 = 61.6;
    pub const BRAND_SPACING: f32 = 1.68;
    pub const DOT: f32 = 23.52;
    pub const DOT_GAP: f32 = 16.8;
    /// the bar: 24em x .75em, fully rounded
    pub const BAR_X: f32 = 128.0;
    pub const BAR_Y: f32 = 248.0;
    pub const BAR_W: f32 = 384.0;
    pub const BAR_H: f32 = 12.0;
    /// the line under the bar: 19.2 px, line height 24, step text left, number right at 512
    pub const INFO_Y: f32 = 269.6;
    pub const INFO_SIZE: f32 = 19.2;
    pub const INFO_LH: f32 = 24.0;
    pub const NUM_RIGHT: f32 = 512.0;
    /// the hint: 16 px, line height 20, 1em above the bottom; "R2" bold in a 1 px outline
    /// with .3em padding, .3em radius, .2em after it
    pub const HINT_SIZE: f32 = 16.0;
    pub const HINT_LH: f32 = 20.0;
    pub const HINT_BOTTOM: f32 = 16.0;
    pub const BADGE_PAD: f32 = 4.8;
    pub const BADGE_RADIUS: f32 = 4.8;
    pub const BADGE_GAP: f32 = 3.2;
}

struct Fonts {
    regular: fontdue::Font,
    bold: fontdue::Font,
}

/// Coverage 0..1 on a pixel grid placed at (ox, oy) of the screen.
struct Mask {
    ox: i32,
    oy: i32,
    w: usize,
    h: usize,
    a: Vec<f32>,
}

impl Mask {
    /// The mask that holds the box (x, y, w, h) of the screen.
    fn covering(x: f32, y: f32, w: f32, h: f32) -> Mask {
        let (ox, oy) = (x.floor() as i32, y.floor() as i32);
        let w = ((x + w).ceil() as i32 - ox).max(1) as usize;
        let h = ((y + h).ceil() as i32 - oy).max(1) as usize;
        Mask { ox, oy, w, h, a: vec![0.0; w * h] }
    }

    fn put(&mut self, x: i32, y: i32, v: f32) {
        let (x, y) = (x - self.ox, y - self.oy);
        if x >= 0 && y >= 0 && (x as usize) < self.w && (y as usize) < self.h {
            let p = &mut self.a[y as usize * self.w + x as usize];
            *p = (*p + v).min(1.0);
        }
    }

    /// A glyph bitmap with its top left corner at the screen pixel (x, y).
    fn glyph(&mut self, x: i32, y: i32, gw: usize, gh: usize, bitmap: &[u8]) {
        for j in 0..gh {
            for i in 0..gw {
                let v = bitmap[j * gw + i] as f32 / 255.0;
                if v > 0.0 {
                    self.put(x + i as i32, y + j as i32, v);
                }
            }
        }
    }

    /// A shape by 8x8 supersampling of `inside(x, y)` (screen coordinates).
    fn shape(&mut self, inside: impl Fn(f32, f32) -> bool) {
        const N: usize = 8;
        for j in 0..self.h {
            for i in 0..self.w {
                let mut n = 0;
                for sy in 0..N {
                    for sx in 0..N {
                        let x = (self.ox + i as i32) as f32 + (sx as f32 + 0.5) / N as f32;
                        let y = (self.oy + j as i32) as f32 + (sy as f32 + 0.5) / N as f32;
                        n += inside(x, y) as usize;
                    }
                }
                let v = n as f32 / (N * N) as f32;
                self.a[j * self.w + i] = (self.a[j * self.w + i] + v).min(1.0);
            }
        }
    }

    /// 4-bit alpha, two pixels a byte (high nibble first), each row starting on a byte.
    fn packed(&self) -> Vec<u8> {
        let stride = self.w.div_ceil(2);
        let mut out = vec![0u8; stride * self.h];
        for y in 0..self.h {
            for x in 0..self.w {
                let q = (self.a[y * self.w + x] * 15.0).round().clamp(0.0, 15.0) as u8;
                out[y * stride + x / 2] |= if x % 2 == 0 { q << 4 } else { q };
            }
        }
        out
    }
}

fn inside_rrect(x: f32, y: f32, rx: f32, ry: f32, w: f32, h: f32, r: f32) -> bool {
    if x < rx || y < ry || x >= rx + w || y >= ry + h {
        return false;
    }
    let cx = x.clamp(rx + r, rx + w - r);
    let cy = y.clamp(ry + r, ry + h - r);
    (x - cx).powi(2) + (y - cy).powi(2) <= r * r
}

/// The CSS baseline of a line box of height `lh` from its top: half the leading, then the
/// ascent (hhea metrics, as the browser of the prototype).
fn baseline(font: &fontdue::Font, size: f32, lh: f32) -> f32 {
    let m = font.horizontal_line_metrics(size).expect("horizontal metrics");
    (lh - (m.ascent - m.descent)) / 2.0 + m.ascent
}

/// The content area (ascent - descent) of a line of text.
fn content_h(font: &fontdue::Font, size: f32) -> f32 {
    let m = font.horizontal_line_metrics(size).expect("horizontal metrics");
    m.ascent - m.descent
}

/// The advance of a run: glyph advances, kerning, and the letter spacing after each letter
/// (CSS adds it after the last one too).
fn run_width(font: &fontdue::Font, s: &str, size: f32, spacing: f32) -> f32 {
    let mut w = 0.0;
    let mut prev = None;
    for c in s.chars() {
        if let Some(p) = prev {
            w += font.horizontal_kern(p, c, size).unwrap_or(0.0);
        }
        w += font.metrics(c, size).advance_width + spacing;
        prev = Some(c);
    }
    w
}

/// Draws a run with its pen starting at x and the baseline at `base` (screen coordinates).
fn draw_run(m: &mut Mask, font: &fontdue::Font, s: &str, size: f32, x: f32, base: f32, spacing: f32) {
    let mut pen = x;
    let mut prev = None;
    for c in s.chars() {
        if let Some(p) = prev {
            pen += font.horizontal_kern(p, c, size).unwrap_or(0.0);
        }
        let (gm, bitmap) = font.rasterize(c, size);
        let gx = (pen + gm.xmin as f32).round() as i32;
        let gy = (base - gm.ymin as f32 - gm.height as f32).round() as i32;
        m.glyph(gx, gy, gm.width, gm.height, &bitmap);
        pen += gm.advance_width + spacing;
        prev = Some(c);
    }
}

/// One line of text in its line box, the box's left edge at x and top at y.
fn text(font: &fontdue::Font, s: &str, size: f32, lh: f32, x: f32, y: f32, spacing: f32) -> Mask {
    let w = run_width(font, s, size, spacing);
    let mut m = Mask::covering(x, y, w, lh);
    draw_run(&mut m, font, s, size, x, y + baseline(font, size, lh), spacing);
    m
}

struct Assets {
    dot: Mask,
    word: Mask,
    steps: Vec<Vec<Mask>>,
    nums: Vec<Mask>,
    hints: Vec<Mask>,
}

fn make(f: &Fonts) -> Assets {
    // the wordmark, centred: dot, gap, "lume"
    let word_w = run_width(&f.bold, "lume", px::BRAND_SIZE, px::BRAND_SPACING);
    let brand_w = px::DOT + px::DOT_GAP + word_w;
    let bx = (px::SCREEN_W - brand_w) / 2.0;
    let dy = px::BRAND_Y + (px::BRAND_LH - px::DOT) / 2.0;
    let mut dot = Mask::covering(bx, dy, px::DOT, px::DOT);
    let (cx, cy, r) = (bx + px::DOT / 2.0, dy + px::DOT / 2.0, px::DOT / 2.0);
    dot.shape(|x, y| (x - cx).powi(2) + (y - cy).powi(2) <= r * r);
    let word = text(&f.bold, "lume", px::BRAND_SIZE, px::BRAND_LH, bx + px::DOT + px::DOT_GAP, px::BRAND_Y, px::BRAND_SPACING);

    let steps = STEPS
        .iter()
        .map(|lang| lang.iter().map(|s| text(&f.regular, s, px::INFO_SIZE, px::INFO_LH, px::BAR_X, px::INFO_Y, 0.0)).collect())
        .collect();
    let nums = (1..=4)
        .map(|k| {
            let s = format!("{k}/4");
            let w = run_width(&f.regular, &s, px::INFO_SIZE, 0.0);
            text(&f.regular, &s, px::INFO_SIZE, px::INFO_LH, px::NUM_RIGHT - w, px::INFO_Y, 0.0)
        })
        .collect();

    // the hint: [R2] word, centred, its line box 1em above the bottom
    let hints = HINT
        .iter()
        .map(|word| {
            let key_w = run_width(&f.bold, "R2", px::HINT_SIZE, 0.0);
            let badge_w = 2.0 + 2.0 * px::BADGE_PAD + key_w;
            let total = badge_w + px::BADGE_GAP + run_width(&f.regular, word, px::HINT_SIZE, 0.0);
            let x = (px::SCREEN_W - total) / 2.0;
            let line_top = px::SCREEN_H - px::HINT_BOTTOM - px::HINT_LH;
            let base = line_top + baseline(&f.regular, px::HINT_SIZE, px::HINT_LH);
            // the inline box of the key: its content area around the baseline, then the border
            let content = content_h(&f.bold, px::HINT_SIZE);
            let ctop = line_top + (px::HINT_LH - content) / 2.0;
            let (by, bh) = (ctop - 1.0, content + 2.0);
            let mut m = Mask::covering(x, by, total, bh);
            let r = px::BADGE_RADIUS;
            m.shape(|px_, py| {
                inside_rrect(px_, py, x, by, badge_w, bh, r) && !inside_rrect(px_, py, x + 1.0, by + 1.0, badge_w - 2.0, bh - 2.0, r - 1.0)
            });
            draw_run(&mut m, &f.bold, "R2", px::HINT_SIZE, x + 1.0 + px::BADGE_PAD, base, 0.0);
            draw_run(&mut m, &f.regular, word, px::HINT_SIZE, x + badge_w + px::BADGE_GAP, base, 0.0);
            m
        })
        .collect();
    Assets { dot, word, steps, nums, hints }
}

/// The C header.
fn header(a: &Assets) -> String {
    let mut out = String::new();
    let mut arrays = String::new();
    let mut n = 0;
    let mut mask = |m: &Mask| -> String {
        let name = format!("sa_a{n}");
        n += 1;
        let bytes = m.packed();
        let _ = writeln!(arrays, "static const unsigned char {name}[{}] = {{", bytes.len());
        for chunk in bytes.chunks(24) {
            let line: Vec<String> = chunk.iter().map(|b| format!("0x{b:02x}")).collect();
            let _ = writeln!(arrays, "\t{},", line.join(", "));
        }
        let _ = writeln!(arrays, "}};");
        format!("{{ {}, {}, {}, {}, {name} }}", m.ox, m.oy, m.w, m.h)
    };
    let dot = mask(&a.dot);
    let word = mask(&a.word);
    let steps: Vec<String> = a.steps.iter().map(|l| format!("\t{{ {} }}", l.iter().map(&mut mask).collect::<Vec<_>>().join(", "))).collect();
    let nums: Vec<String> = a.nums.iter().map(&mut mask).collect();
    let hints: Vec<String> = a.hints.iter().map(&mut mask).collect();

    let _ = writeln!(
        out,
        "/* Generated by lume/lume-menu/src/splash_assets.rs from the launcher's Roboto\n \
         * (cargo test -p lume-menu splash_assets -- --ignored): do not edit.\n \
         *\n \
         * The boot splash at 640x480 (launcher-adjustments 11.2; ruler of design-das-telas.md,\n \
         * screen 1 of 5.1 and 11.1): 4-bit alpha masks, two pixels a byte (high nibble first),\n \
         * each row starting on a byte, placed at (x, y) of a 640x480 screen. Languages in the\n \
         * order en, pt, es. */"
    );
    let _ = writeln!(out, "#define SA_W {}\n#define SA_H {}", px::SCREEN_W, px::SCREEN_H);
    let _ = writeln!(out, "/* tokens of themes/base.toml */");
    for (name, v) in [("BG", BG), ("FG", FG), ("MUTED", MUTED), ("ACCENT", ACCENT)] {
        let _ = writeln!(out, "#define SA_{name} 0x{v:06x}");
    }
    let _ = writeln!(
        out,
        "#define SA_BAR_X {}\n#define SA_BAR_Y {}\n#define SA_BAR_W {}\n#define SA_BAR_H {}",
        px::BAR_X,
        px::BAR_Y,
        px::BAR_W,
        px::BAR_H
    );
    let _ = writeln!(out, "#define SA_LANGS {}\n#define SA_STEPS 4\n", LANGS.len());
    let _ = writeln!(out, "struct sa_mask {{\n\tshort x, y;\n\tunsigned short w, h;\n\tconst unsigned char *a;\n}};\n");
    out.push_str(&arrays);
    let _ = writeln!(out, "\nstatic const struct sa_mask sa_dot = {dot};");
    let _ = writeln!(out, "static const struct sa_mask sa_word = {word};");
    let _ = writeln!(out, "static const struct sa_mask sa_step[SA_LANGS][SA_STEPS] = {{\n{}\n}};", steps.join(",\n"));
    let _ = writeln!(out, "static const struct sa_mask sa_num[SA_STEPS] = {{ {} }};", nums.join(", "));
    let _ = writeln!(out, "static const struct sa_mask sa_hint[SA_LANGS] = {{ {} }};", hints.join(", "));
    out
}

fn header_path() -> PathBuf {
    std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("../../aports/lume-bootsel/splash-assets.h")
}

fn fonts() -> Option<Fonts> {
    let f = crate::bar::tests::fonts()?;
    Some(Fonts { regular: (*f.regular).clone(), bold: (*f.bold).clone() })
}

#[test]
#[ignore = "writes aports/lume-bootsel/splash-assets.h"]
fn write_splash_assets() {
    let f = fonts().expect("Roboto (cache/tmp/fonts or LUME_TEST_FONTS)");
    std::fs::write(header_path(), header(&make(&f))).unwrap();
}

#[test]
fn splash_assets_are_up_to_date() {
    let Some(f) = fonts() else {
        eprintln!("skipped: no Roboto on this host (LUME_TEST_FONTS)");
        return;
    };
    let got = std::fs::read_to_string(header_path()).unwrap_or_default();
    assert!(got == header(&make(&f)), "splash-assets.h is stale: cargo test -p lume-menu splash_assets -- --ignored");
}

#[test]
fn splash_layout_follows_the_ruler() {
    let Some(f) = fonts() else {
        eprintln!("skipped: no Roboto on this host (LUME_TEST_FONTS)");
        return;
    };
    let a = make(&f);
    // the wordmark block of the ruler: x 226.9, width 186.3, measured with the browser's
    // system-ui at weight 800; Roboto Bold is ~14 px narrower, still centred
    let left = a.dot.ox as f32;
    let right = (a.word.ox + a.word.w as i32) as f32;
    assert!((left - 226.9).abs() <= 10.0 && (right - 413.2).abs() <= 10.0, "brand {left}..{right}");
    assert!(((left + right) / 2.0 - 320.0).abs() <= 1.0);
    // the step text and number on the line at y 269.6, inside the bar's 384 px
    for lang in &a.steps {
        for m in lang {
            assert_eq!((m.ox, m.oy), (128, 269));
            assert!(m.w as i32 + 128 < 480 - 19, "step text runs into the number");
        }
    }
    for m in &a.nums {
        assert!(m.ox + m.w as i32 <= 513 && m.oy == 269);
    }
    // the hint: centred, 95 px wide in the browser (system-ui), the line box 1em above the
    // bottom edge plus the outline
    for m in &a.hints {
        let centre = m.ox as f32 + m.w as f32 / 2.0;
        assert!((centre - 320.0).abs() <= 1.5 && (m.w as i32 - 96).abs() <= 6, "hint {} {}", m.ox, m.w);
        assert!(m.oy == 443 && m.oy + m.h as i32 <= 466);
    }
    // every mask fits the screen
    let all = [&a.dot, &a.word].into_iter().chain(a.steps.iter().flatten()).chain(&a.nums).chain(&a.hints);
    for m in all {
        assert!(m.ox >= 0 && m.oy >= 0 && m.ox as usize + m.w <= 640 && m.oy as usize + m.h <= 480);
        assert!(m.a.iter().any(|&v| v > 0.5), "an empty mask");
    }
}
