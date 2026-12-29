//! The loading screens drawn in software into an XRGB8888 buffer (launcher-adjustments 5.3,
//! P-100): the screens between two programs, where the launcher does not run (a game opening
//! after the launcher left, a game closing until the launcher draws, power off and restart).
//! The layout, the texts and the lines under the bar are lume_core::loading's, the same as the
//! launcher's for the long tasks; this is only the painter.
//!
//! [`paint`] draws a whole screen; [`paint_bar`] only what changes with the progress (the bar
//! and the lines under it), for a new step or a frame of the indeterminate bar; [`paint_fill`]
//! only the bar, for a frame of the smooth bar by steps (task 16.7: the fill moves with the
//! clock while the texts stay). The boot splash (task 11.2) can call them with `Screen::Boot`.

use lume_core::loading::{self, Area, Colors, Cover, Layout, Lines, Screen};

use crate::draw::{self, Fonts, Image};

/// Everything above the bar and the bar with its lines.
pub fn paint(img: &mut Image, fonts: &Fonts, colors: &Colors, screen: &Screen, lines: &Lines, lang: &str, phase: f32, cover: Option<&Cover>) {
    let l = loading::layout(screen.kind(), img.w as f32, img.h as f32);
    img.clear(colors.bg);
    match screen {
        Screen::Boot => logo(img, fonts, colors, &l),
        Screen::Game { system, .. } => {
            cover_box(img, colors, &l, cover);
            if let Some(sub) = l.sub {
                centred(img, fonts, &fonts.regular, system, l.small_px(), sub, colors.muted);
            }
        }
        Screen::Power { .. } => power_icon(img, colors.accent, l.icon.expect("power layout has the icon")),
        Screen::Task { .. } => {}
    }
    if let (Some(t), Some(area)) = (screen.title(lang), l.title) {
        match screen.suffix() {
            None => centred(img, fonts, &fonts.medium, &t, l.title_px(), area, colors.fg),
            // the card of a game that both have: whole, the name cut before it
            Some(suffix) => {
                let (font, px) = (&fonts.medium, l.title_px());
                let (gap, sw) = (px * loading::SUFFIX_GAP, draw::text_width(font, &suffix, px));
                let name = draw::fit(font, &t, px, area.w - gap - sw);
                let nw = draw::text_width(font, &name, px);
                let x = area.x + (area.w - nw - gap - sw) / 2.0;
                img.text(fonts, font, &name, px, x, area.y, area.h, colors.fg);
                img.text(fonts, font, &suffix, px, x + nw + gap, area.y, area.h, colors.accent);
            }
        }
    }
    if let Some(note) = l.note {
        centred(img, fonts, &fonts.regular, &loading::text(lang, "ld_keepon"), l.small_px(), note, colors.muted);
    }
    paint_bar(img, fonts, colors, &l, lines, phase);
}

/// The rows of the bar alone (from its top, rounded down, to its bottom, rounded up): what
/// [`paint_fill`] changes, and so what a smooth frame copies to the screen.
pub fn bar_rows(l: &Layout, h: usize) -> std::ops::Range<usize> {
    let top = (l.bar.y.floor().max(0.0) as usize).min(h);
    top..(l.bar.bottom().ceil().max(0.0) as usize).clamp(top, h)
}

/// The bar alone over the background (the track, then the fill or the indeterminate segment):
/// a frame of the smooth bar by steps (task 16.7), which changes nothing else. Only the bar's
/// rows from x of the bar to its right end are touched.
pub fn paint_fill(img: &mut Image, colors: &Colors, l: &Layout, fill: Option<f32>, phase: f32) {
    let b = l.bar;
    let rows = bar_rows(l, img.h);
    let (x0, x1) = (b.x.floor().max(0.0), b.right().ceil().min(img.w as f32));
    img.round_rect(x0, rows.start as f32, x1 - x0, (rows.end - rows.start) as f32, 0.0, colors.bg, 1.0);
    let r = l.bar_radius();
    img.round_rect(b.x, b.y, b.w, b.h, r, loading::track(colors), 1.0);
    match fill {
        Some(f) if f > 0.0 => img.round_rect(b.x, b.y, (b.w * f).max(b.h), b.h, r, colors.accent, 1.0),
        Some(_) => {}
        None => {
            if let Some((x0, x1)) = loading::indet_segment(b, phase) {
                img.round_rect(x0, b.y, x1 - x0, b.h, r, colors.accent, 1.0);
            }
        }
    }
}

/// The bar and the lines under it, over the background: what a new step changes.
pub fn paint_bar(img: &mut Image, fonts: &Fonts, colors: &Colors, l: &Layout, lines: &Lines, phase: f32) {
    // the band from the bar to the bytes line, back to the background first
    let top = l.bar.y.floor();
    let band = Area { x: 0.0, y: top, w: img.w as f32, h: l.bytes.bottom().ceil() - top };
    img.round_rect(band.x, band.y, band.w, band.h, 0.0, colors.bg, 1.0);
    paint_fill(img, colors, l, lines.fill, phase);
    let px = l.small_px();
    let num_w = draw::text_width(&fonts.regular, &lines.num, px);
    if !lines.num.is_empty() {
        img.text(fonts, &fonts.regular, &lines.num, px, l.info.right() - num_w, l.info.y, l.info.h, colors.fg);
    }
    let room = l.info.w - if lines.num.is_empty() { 0.0 } else { num_w + l.num_gap() };
    let t = draw::fit(&fonts.regular, &lines.text, px, room);
    img.text(fonts, &fonts.regular, &t, px, l.info.x, l.info.y, l.info.h, colors.muted);
    if !lines.bytes.is_empty() {
        img.text(fonts, &fonts.regular, &lines.bytes, px, l.bytes.x, l.bytes.y, l.bytes.h, colors.muted);
    }
}

/// One line centred in its area, cut with "…" when it does not fit.
fn centred(img: &mut Image, fonts: &Fonts, font: &fontdue::Font, s: &str, px: f32, area: Area, color: u32) {
    let t = draw::fit(font, s, px, area.w);
    let w = draw::text_width(font, &t, px);
    img.text(fonts, font, &t, px, area.x + (area.w - w) / 2.0, area.y, area.h, color);
}

/// Boot: the accent dot and "lume" (bold, letters 0.03 em apart), centred.
fn logo(img: &mut Image, fonts: &Fonts, colors: &Colors, l: &Layout) {
    let Some(area) = l.logo else { return };
    let px = l.logo_px();
    let (dot, gap, spacing) = (0.42 * px, 0.3 * px, 0.03 * px);
    let word = "lume";
    let text_w: f32 = word.chars().map(|c| draw::text_width(&fonts.bold, &c.to_string(), px) + spacing).sum();
    let mut x = (img.w as f32 - (dot + gap + text_w)) / 2.0;
    img.round_rect(x, area.y + (area.h - dot) / 2.0, dot, dot, dot / 2.0, colors.accent, 1.0);
    x += dot + gap;
    for c in word.chars() {
        let s = c.to_string();
        img.text(fonts, &fonts.bold, &s, px, x, area.y, area.h, colors.fg);
        x += draw::text_width(&fonts.bold, &s, px) + spacing;
    }
}

/// The prototype's placeholder of a game without a cover: blocks in the theme's colors, in
/// px of the 16 px em (x, y, w, h), over the tile.
const PLACEHOLDER: [(f32, f32, f32, f32, usize); 4] = [(12.0, 14.0, 80.0, 40.0, 0), (12.0, 62.0, 52.0, 10.0, 1), (12.0, 78.0, 36.0, 10.0, 1), (60.0, 96.0, 32.0, 32.0, 2)];

/// The cover box: a soft shadow, the tile, then the cover fitted in it (or the placeholder).
fn cover_box(img: &mut Image, colors: &Colors, l: &Layout, cover: Option<&Cover>) {
    let Some(a) = l.cover else { return };
    let (e, r) = (l.em, l.cover_radius());
    // box-shadow 0 0.4em 1.2em #0006, in a few wider, fainter layers
    for i in (1..=4).rev() {
        let grow = 0.3 * e * i as f32;
        img.round_rect(a.x - grow, a.y + 0.4 * e - grow, a.w + 2.0 * grow, a.h + 2.0 * grow, r + grow, 0x000000, 0.1);
    }
    img.round_rect(a.x, a.y, a.w, a.h, r, colors.tile, 1.0);
    match cover {
        Some(c) => blit_cover(img, c, a, r),
        None => {
            let k = e / 16.0;
            for (x, y, w, h, c) in PLACEHOLDER {
                let color = [colors.accent, colors.muted, colors.icon_bg][c];
                img.round_rect(a.x + x * k, a.y + y * k, w * k, h * k, 0.2 * e, color, 1.0);
            }
        }
    }
}

fn rgb565(px: &[u8], i: usize) -> (f32, f32, f32) {
    let v = u16::from_le_bytes([px[i], px[i + 1]]);
    let (r, g, b) = ((v >> 11) & 31, (v >> 5) & 63, v & 31);
    (((r << 3) | (r >> 2)) as f32, ((g << 2) | (g >> 4)) as f32, ((b << 3) | (b >> 2)) as f32)
}

/// The cover's picture fitted in the box (bilinear), inside its rounded corners.
fn blit_cover(img: &mut Image, c: &Cover, a: Area, radius: f32) {
    let ((sx, sy, sw, sh), d) = loading::cover_fit(c, a);
    if sw == 0 || sh == 0 {
        return;
    }
    let inside = |x: f32, y: f32| {
        let dx = (a.x + radius - x).max(x - (a.right() - radius)).max(0.0);
        let dy = (a.y + radius - y).max(y - (a.bottom() - radius)).max(0.0);
        dx * dx + dy * dy <= radius * radius
    };
    let (x0, y0, x1, y1) = (d.x.floor() as i32, d.y.floor() as i32, d.right().ceil() as i32, d.bottom().ceil() as i32);
    for py in y0..y1 {
        for px in x0..x1 {
            let (cx, cy) = (px as f32 + 0.5, py as f32 + 0.5);
            if cx < d.x || cy < d.y || cx > d.right() || cy > d.bottom() || !inside(cx, cy) {
                continue;
            }
            // the source point, then the four pixels around it
            let u = ((cx - d.x) / d.w * sw as f32 - 0.5).clamp(0.0, sw as f32 - 1.0);
            let v = ((cy - d.y) / d.h * sh as f32 - 0.5).clamp(0.0, sh as f32 - 1.0);
            let (u0, v0) = (u.floor() as u32, v.floor() as u32);
            let (u1, v1) = ((u0 + 1).min(sw - 1), (v0 + 1).min(sh - 1));
            let (fu, fv) = (u - u0 as f32, v - v0 as f32);
            let at = |x: u32, y: u32| rgb565(&c.pixels, (((sy + y) * c.w as u32) + sx + x) as usize * 2);
            let (p00, p10, p01, p11) = (at(u0, v0), at(u1, v0), at(u0, v1), at(u1, v1));
            let mix = |a: f32, b: f32, c: f32, d: f32| ((a * (1.0 - fu) + b * fu) * (1.0 - fv) + (c * (1.0 - fu) + d * fu) * fv).round() as u32;
            let color = (mix(p00.0, p10.0, p01.0, p11.0) << 16) | (mix(p00.1, p10.1, p01.1, p11.1) << 8) | mix(p00.2, p10.2, p01.2, p11.2);
            img.blend_px(px, py, color.min(0xffffff), 256);
        }
    }
}

/// The power symbol in `color` over its area (the mask of lume_core::loading).
pub fn power_icon(img: &mut Image, color: u32, a: Area) {
    let n = a.w.round().max(1.0) as u32;
    let mask = loading::power_mask(n);
    let (x0, y0) = (a.x.round() as i32, a.y.round() as i32);
    for y in 0..n {
        for x in 0..n {
            let m = mask[(y * n + x) as usize] as u32;
            if m > 0 {
                img.blend_px(x0 + x as i32, y0 + y as i32, color, m + (m >> 7));
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use lume_core::gameid::Card;
    use lume_core::progress::{Bar, Label, Progress, Publisher, Reader, State};

    fn fonts() -> Option<Fonts> {
        crate::bar::tests::fonts()
    }

    fn canvas(w: usize, h: usize) -> Vec<u8> {
        vec![0u8; w * h * 4]
    }

    /// The fake progress of 5.2: a real publisher and reader on a temporary folder.
    fn published(task: &str, p: Progress) -> Progress {
        let d = lume_core::testdir::TestDir::create(&format!("lume-menu-loading-{task}"));
        let mut w = Publisher::with_clock(&d, task, Box::new(|| 1234)).unwrap();
        w.publish(p).unwrap();
        let mut r = Reader::new(&d, task);
        r.poll();
        let got = r.current().cloned().unwrap();
        std::fs::remove_dir_all(&d).ok();
        got
    }

    const THEMES: [Colors; 3] = [
        // the themes of the image: lume, material-dark, material-light (theme.toml of each)
        Colors { bg: 0x0f171e, fg: 0xf2f5f7, muted: 0xaeb9c2, accent: 0x4db3ff, tile: 0x17222c, icon_bg: 0x1a252f },
        Colors { bg: 0x141218, fg: 0xe6e0e9, muted: 0xcac4d0, accent: 0xd0bcff, tile: 0x211f26, icon_bg: 0x2b2930 },
        Colors { bg: 0xfef7ff, fg: 0x1d1b20, muted: 0x49454f, accent: 0x6750a4, tile: 0xf3edf7, icon_bg: 0xece6f0 },
    ];

    /// The pixels that are not the background: where something is drawn.
    fn ink(img: &Image, bg: u32) -> Vec<bool> {
        (0..img.h).flat_map(|y| (0..img.w).map(move |x| (x, y))).map(|(x, y)| img.get(x, y) != bg).collect()
    }

    fn any_ink(img: &Image, bg: u32, x0: usize, x1: usize, y0: usize, y1: usize) -> bool {
        (y0..y1).any(|y| (x0..x1).any(|x| img.get(x, y) != bg))
    }

    fn screens() -> Vec<(Screen, Progress, &'static str)> {
        // the tasks that have a writer: trim (indeterminate) and card2 (by steps, and by bytes)
        let mut counted = Progress::steps(2, 3, "ld_part").with_title("ld_tcard2");
        counted.label = Label::Unit("ld_part".into());
        let mut trim = Progress::steps(0, 0, "ld_wait").with_title("ld_ttrim");
        trim.bar = Bar::Indet;
        let mut card2 = Progress::steps(0, 0, "ld_p2").with_title("off1");
        card2.bar = Bar::Indet;
        let mut bytes = Progress::steps(1, 3, "ld_c2").with_title("ld_tcard2");
        bytes.bar = Bar::Bytes;
        bytes.bytes = 216_000_000;
        bytes.bytes_total = 432_000_000;
        vec![
            (Screen::Game { name: "Sample game".into(), system: "Sample console".into(), mark: None }, Progress::steps(2, 3, "ld_l2"), "load"),
            (Screen::Game { name: "Sample game".into(), system: "Sample console".into(), mark: None }, Progress::steps(2, 3, "ld_e2"), "exit"),
            (Screen::Power { reboot: false }, Progress::steps(2, 3, "ld_e2").with_title("off1"), "power"),
            (Screen::Power { reboot: true }, Progress::steps(3, 3, "ld_p3").with_title("reboot1"), "power"),
            (Screen::Power { reboot: false }, card2, "power"),
            (Screen::Task { title: "ld_tcard2".into() }, counted, "card2"),
            (Screen::Task { title: "ld_ttrim".into() }, trim, "trim"),
            (Screen::Task { title: "ld_tcard2".into() }, bytes, "card2"),
            (Screen::Boot, Progress::steps(3, 4, "ld_b3"), "boot"),
        ]
    }

    /// The two lines of a power off that waits for card 2 fit under the bar in every language.
    #[test]
    fn the_wait_for_card_2_fits_under_the_bar() {
        let Some(f) = fonts() else { return };
        let l = loading::layout(loading::Kind::Power, 640.0, 480.0);
        for lang in ["en", "pt", "es"] {
            for key in ["ld_p2", "ld_nohold"] {
                let w = draw::text_width(&f.regular, &loading::text(lang, key), l.small_px());
                assert!(w <= l.bar.w, "{lang} {key}: {w}");
            }
        }
    }

    /// Every screen with the fake progress of 5.2, at 640x480, against the ruler of 5.1: the
    /// bar's track and fill where the table puts them, the step text from x 128, the number
    /// ending at x 512, the head where the table puts it; the same rectangles in the three
    /// themes.
    #[test]
    fn every_screen_matches_the_ruler_in_the_three_themes() {
        let Some(f) = fonts() else {
            eprintln!("skipped: no Roboto on this host");
            return;
        };
        let (w, h) = (640usize, 480usize);
        for (screen, p, task) in screens() {
            let p = published(task, p);
            // at the step's expected time: a smooth bar part of the way through its step
            let lines = loading::lines(&p, "pt", task, p.t + p.expected_cs(task));
            let l = loading::layout(screen.kind(), w as f32, h as f32);
            let mut first_ink: Option<Vec<bool>> = None;
            for colors in THEMES {
                let mut buf = canvas(w, h);
                let mut img = Image { px: &mut buf, w, h, pitch: w * 4 };
                paint(&mut img, &f, &colors, &screen, &lines, "pt", 0.5, None);
                let (by, bx) = ((l.bar.y + l.bar.h / 2.0) as usize, l.bar.x as usize);
                // the bar: the track at its right end, the fill (or the segment) at its share
                assert_eq!(img.get(bx + 380, by), loading::track(&colors), "{task}: track at the right end");
                assert_eq!(img.get(bx - 2, by), colors.bg, "{task}: nothing left of x 128");
                match lines.fill {
                    Some(fr) if fr > 0.0 => assert_eq!(img.get(bx + (384.0 * fr) as usize - 4, by), colors.accent, "{task}: fill"),
                    Some(_) => assert_eq!(img.get(bx + 8, by), loading::track(&colors)),
                    None => assert_eq!(img.get(bx + (384.0 * 0.5) as usize, by), colors.accent, "{task}: the segment at the middle"),
                }
                // the step text from x 128, the number ending at 512, nothing past it
                let (iy0, iy1) = (l.info.y as usize, (l.info.y + l.info.h) as usize);
                assert!(any_ink(&img, colors.bg, 128, 150, iy0, iy1), "{task}: step text at x 128");
                assert!(!any_ink(&img, colors.bg, 513, 640, iy0, iy1), "{task}: nothing right of 512");
                if !lines.num.is_empty() {
                    assert!(any_ink(&img, colors.bg, 495, 512, iy0, iy1), "{task}: the number ends at 512");
                }
                assert_eq!(any_ink(&img, colors.bg, 128, 300, l.bytes.y as usize, l.bytes.bottom() as usize), !lines.bytes.is_empty(), "{task}: bytes line");
                // the head
                match &screen {
                    Screen::Game { .. } => {
                        let c = l.cover.unwrap();
                        assert_eq!(img.get(c.x as usize + 2, c.y as usize + 60), colors.tile, "{task}: cover tile at 268,88.7");
                        assert!(any_ink(&img, colors.bg, 200, 440, 241, 273), "{task}: the name");
                        assert!(any_ink(&img, colors.bg, 220, 420, 274, 297), "{task}: the console");
                    }
                    Screen::Power { .. } => {
                        // the stroke of the ring at the bottom of the 56 px icon (x 320, y ~193)
                        assert!((185..197).any(|y| img.get(320, y) == colors.accent), "{task}: the power ring");
                        assert!(any_ink(&img, colors.bg, 225, 415, 213, 245), "{task}: the title");
                    }
                    Screen::Task { .. } => {
                        assert!(any_ink(&img, colors.bg, 130, 510, 161, 194), "{task}: the title");
                        assert!(any_ink(&img, colors.bg, 206, 434, 311, 334), "{task}: keep the device on");
                    }
                    Screen::Boot => {
                        let lg = l.logo.unwrap();
                        assert!(any_ink(&img, colors.bg, 226, 414, lg.y as usize, lg.bottom() as usize), "the wordmark");
                        assert!((226..300).any(|x| img.get(x, (lg.y + lg.h / 2.0) as usize) == colors.accent), "the accent dot");
                    }
                }
                // nothing outside the column of the ruler (x 128 to 512 or the centred head)
                assert!(!any_ink(&img, colors.bg, 0, 60, 0, h), "{task}: the left margin stays empty");
                let mask = ink(&img, colors.bg);
                match &first_ink {
                    None => first_ink = Some(mask),
                    // the same pixels drawn in every theme (anti-aliasing aside: at least 99%)
                    Some(m) => {
                        let same = m.iter().zip(&mask).filter(|(a, b)| a == b).count();
                        assert!(same as f32 / mask.len() as f32 > 0.99, "{task}: the themes keep the rectangles");
                    }
                }
                // the pictures, to look at (not part of the check): LUME_MENU_PNG=<dir>, or the
                // folder cache/tmp/loading-shots of the tree when it exists
                let shots = std::env::var_os("LUME_MENU_PNG")
                    .map(std::path::PathBuf::from)
                    .or_else(|| Some(std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("../../cache/tmp/loading-shots")).filter(|d| d.is_dir()));
                if let Some(dir) = shots {
                    write_png(&img, &dir.join(format!("loading-{task}-{:06x}.png", colors.bg)));
                }
            }
        }
    }

    fn write_png(img: &Image, path: &std::path::Path) {
        let rgb: Vec<u8> = (0..img.h).flat_map(|y| (0..img.w).map(move |x| (x, y))).flat_map(|(x, y)| {
            let c = img.get(x, y);
            [(c >> 16) as u8, (c >> 8) as u8, c as u8]
        }).collect();
        let f = std::fs::File::create(path).unwrap();
        let mut enc = png::Encoder::new(std::io::BufWriter::new(f), img.w as u32, img.h as u32);
        enc.set_color(png::ColorType::Rgb);
        enc.set_depth(png::BitDepth::Eight);
        enc.write_header().unwrap().write_image_data(&rgb).unwrap();
    }

    /// second-card D6: a game on both cards says which one, in the accent color, whole after a
    /// name that is cut.
    #[test]
    fn the_card_of_a_repeated_game_is_never_cut() {
        let Some(f) = fonts() else { return };
        let (w, h) = (640usize, 480usize);
        let c = Colors::default();
        let l = loading::layout(loading::Kind::Game, w as f32, h as f32);
        let area = l.title.unwrap();
        let lines = loading::lines(&loading::first("load", 0), "en", "load", 0);
        // the accent pixels of the title's line: their columns
        let accent = |name: &str, mark: Option<Card>| {
            let mut buf = canvas(w, h);
            let mut img = Image { px: &mut buf, w, h, pitch: w * 4 };
            let screen = Screen::Game { name: name.into(), system: "Sample console".into(), mark };
            paint(&mut img, &f, &c, &screen, &lines, "en", 0.0, None);
            let xs: Vec<usize> = (0..w).filter(|x| (area.y as usize..area.bottom() as usize).any(|y| img.get(*x, y) == c.accent)).collect();
            (xs.first().copied().unwrap_or(0), xs.last().copied().unwrap_or(0))
        };
        let sw = draw::text_width(&f.medium, "(SD2)", l.title_px());
        let long = "Game X and the Long Road Through the Seven Valleys of the North, Second Part";
        for name in ["Game X", long] {
            assert_eq!(accent(name, None), (0, 0), "no card without a copy");
            let (x0, x1) = accent(name, Some(Card::Two));
            assert!(((x1 - x0) as f32 - sw).abs() < 6.0, "{name}: {x0}..{x1}, {sw} wide");
            assert!(x1 as f32 <= area.right() + 1.0 && x0 > 320, "{name}: {x0}..{x1}");
        }
        // the name is cut by whole letters: up to one of them is left over
        let end = accent(long, Some(Card::Two)).1 as f32;
        assert!(end > area.right() - l.title_px(), "at the end of the line: {end} of {}", area.right());
    }

    #[test]
    fn a_new_step_redraws_only_the_band_of_the_bar() {
        let Some(f) = fonts() else { return };
        let (w, h) = (640usize, 480usize);
        let screen = Screen::Game { name: "Sample game".into(), system: "Sample console".into(), mark: None };
        let c = Colors::default();
        let mut a = canvas(w, h);
        let mut img = Image { px: &mut a, w, h, pitch: w * 4 };
        paint(&mut img, &f, &c, &screen, &loading::lines(&loading::first("load", 0), "en", "load", 0), "en", 0.0, None);
        let before = a.clone();
        let mut img = Image { px: &mut a, w, h, pitch: w * 4 };
        let l = loading::layout(screen.kind(), w as f32, h as f32);
        let mut p = Progress::steps(3, 3, "ld_l3");
        p.state = State::Done;
        paint_bar(&mut img, &f, &c, &l, &loading::lines(&p, "en", "load", 0), 0.0);
        // above the bar nothing changed; the bar is full at done
        let row = |y: usize| y * w * 4;
        assert_eq!(&before[..row(l.bar.y as usize)], &a[..row(l.bar.y as usize)]);
        let img = Image { px: &mut a, w, h, pitch: w * 4 };
        assert_eq!(img.get(128 + 370, (l.bar.y + 6.0) as usize), c.accent);
        // the same picture as drawing the whole screen at that step
        let mut whole = canvas(w, h);
        let mut img = Image { px: &mut whole, w, h, pitch: w * 4 };
        paint(&mut img, &f, &c, &screen, &loading::lines(&p, "en", "load", 0), "en", 0.0, None);
        assert_eq!(whole, a);
    }

    /// Task 16.7: a frame of the smooth bar touches only the bar's rows and gives the same
    /// picture as drawing the whole screen at that moment; the texts do not move.
    #[test]
    fn a_smooth_frame_redraws_only_the_bar() {
        let Some(f) = fonts() else { return };
        let (w, h) = (640usize, 480usize);
        let c = Colors::default();
        for screen in [Screen::Game { name: "Sample game".into(), system: "Sample console".into(), mark: None }, Screen::Power { reboot: false }] {
            let l = loading::layout(screen.kind(), w as f32, h as f32);
            let mut p = Progress::steps(2, 3, "ld_e2").with_expect(200);
            p.t = 1000;
            let start = loading::lines(&p, "en", "exit", 1000);
            let mid = loading::lines(&p, "en", "exit", 1100);
            assert_eq!((&start.text, &start.num), (&mid.text, &mid.num), "only the fill moves");
            let mut a = canvas(w, h);
            let mut img = Image { px: &mut a, w, h, pitch: w * 4 };
            paint(&mut img, &f, &c, &screen, &start, "en", 0.0, None);
            let before = a.clone();
            let mut img = Image { px: &mut a, w, h, pitch: w * 4 };
            paint_fill(&mut img, &c, &l, mid.fill, 0.0);
            let rows = bar_rows(&l, h);
            assert_eq!(&before[..rows.start * w * 4], &a[..rows.start * w * 4], "nothing above the bar");
            assert_eq!(&before[rows.end * w * 4..], &a[rows.end * w * 4..], "nothing under the bar: the texts stay");
            assert_ne!(before, a, "the fill moved");
            // the fill's end at its share: from 1/3 (x 256) towards 2/3
            let img = Image { px: &mut a, w, h, pitch: w * 4 };
            let end = 128.0 + 384.0 * mid.fill.unwrap();
            let y = (l.bar.y + l.bar.h / 2.0) as usize;
            assert!(end > 256.0 + 10.0);
            assert_eq!(img.get(end as usize - 3, y), c.accent);
            assert_eq!(img.get(end as usize + 3, y), loading::track(&c));
            let mut whole = canvas(w, h);
            let mut img = Image { px: &mut whole, w, h, pitch: w * 4 };
            paint(&mut img, &f, &c, &screen, &mid, "en", 0.0, None);
            assert_eq!(whole, a, "the same as the whole screen at that moment");
        }
    }

    #[test]
    fn the_cover_is_drawn_fitted_in_its_box() {
        let (w, h) = (640usize, 480usize);
        let Some(f) = fonts() else { return };
        // a 2x2 red cover in a 4x4 slot: fitted to 104x104, centred in the 104x136 box
        let mut px = vec![0u8; 4 * 4 * 2];
        for y in 1..3 {
            for x in 1..3 {
                px[(y * 4 + x) * 2..(y * 4 + x) * 2 + 2].copy_from_slice(&0xf800u16.to_le_bytes());
            }
        }
        let cover = Cover { w: 4, h: 4, content: (2, 2), pixels: px };
        let mut buf = canvas(w, h);
        let mut img = Image { px: &mut buf, w, h, pitch: w * 4 };
        let screen = Screen::Game { name: "x".into(), system: "y".into(), mark: None };
        paint(&mut img, &f, &Colors::default(), &screen, &loading::lines(&loading::first("load", 0), "en", "load", 0), "en", 0.0, Some(&cover));
        assert_eq!(img.get(320, 156), 0xff0000, "the middle of the cover");
        assert_eq!(img.get(320, 92), Colors::default().tile, "the tile above the fitted image");
    }
}
