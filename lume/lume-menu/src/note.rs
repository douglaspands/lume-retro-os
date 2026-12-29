//! The notice after a save state action (launcher-adjustments 12.3, D10): a small card at the
//! bottom left, over the game that keeps running, gone after its time. lume-run checks the
//! slot's file and sends `note ok|fail|slot MS TITLE|SUB|PICTURE`; the card is drawn here, on
//! the hint's plane, with the measurements of the prototype (`docs/lume-launcher/
//! design-das-telas.md`, "(b) Os avisos sobre o jogo", 640x480):
//!
//! ```text
//!  x 12, y 409.2, 58.8 high, up to 384 wide; a 4 px stripe at the left (accent, or #ff8a80 on
//!  a failure); the slot's picture 57.6 x 43.2 at x 22.4 (a dashed frame for an empty slot, a
//!  "!" in a #ff8a80 circle on a failure); two lines of 19.2 px from x 89.6: the result in
//!  bold, "Slot N · ..." in the muted color
//! ```
//!
//! The pixels are premultiplied ARGB, like the bar and the hint.

use std::path::Path;
use std::time::{Duration, Instant};

use crate::bar::Strip;
use crate::draw::{text_width, Fonts, ACCENT, FG, MUTED, PANEL, WARN};

/// Measurements at 640x480, scaled with the screen height
pub mod px {
    pub const MARGIN: f32 = 12.0;
    pub const H: f32 = 58.8;
    pub const MAX_W: f32 = 384.0;
    pub const RADIUS: f32 = 12.8;
    pub const STRIPE: f32 = 4.0;
    pub const PIC_X: f32 = 10.4;
    pub const PIC_W: f32 = 57.6;
    pub const PIC_H: f32 = 43.2;
    pub const PIC_RADIUS: f32 = 4.0;
    /// the "!" circle of a failure (2.2em of 19.2 px)
    pub const MARK: f32 = 42.24;
    pub const TEXT_GAP: f32 = 9.6;
    pub const TEXT: f32 = 19.2;
    pub const LINE: f32 = 23.04;
    pub const RIGHT_PAD: f32 = 12.8;
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Kind {
    Ok,
    Fail,
    Slot,
}

/// A picture decoded to RGB
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Picture {
    pub w: usize,
    pub h: usize,
    pub rgb: Vec<u8>,
}

#[derive(Debug, Clone, PartialEq)]
pub struct Note {
    pub kind: Kind,
    pub title: String,
    pub sub: String,
    pub pic: Option<Picture>,
    pub until: Instant,
}

/// `ok|fail|slot MS TITLE|SUB|PICTURE` (the picture may be empty or unreadable: none).
pub fn parse(arg: &str, now: Instant) -> Option<Note> {
    let (kind, rest) = arg.split_once(' ')?;
    let kind = match kind {
        "ok" => Kind::Ok,
        "fail" => Kind::Fail,
        "slot" => Kind::Slot,
        _ => return None,
    };
    let (ms, rest) = rest.split_once(' ')?;
    let ms: u64 = ms.parse().ok().filter(|m| (1..=10_000).contains(m))?;
    let mut f = rest.splitn(3, '|');
    let (title, sub, pic) = (f.next()?, f.next()?, f.next().unwrap_or(""));
    let pic = if kind == Kind::Fail || pic.is_empty() { None } else { load_png(Path::new(pic)) };
    Some(Note { kind, title: title.into(), sub: sub.into(), pic, until: now + Duration::from_millis(ms) })
}

/// A PNG as RGB (RetroArch's state pictures: RGB or RGBA, 8 bits); None when unreadable.
pub fn load_png(path: &Path) -> Option<Picture> {
    let file = std::fs::File::open(path).ok()?;
    let mut dec = png::Decoder::new(std::io::BufReader::new(file));
    dec.set_transformations(png::Transformations::EXPAND | png::Transformations::STRIP_16);
    let mut reader = dec.read_info().ok()?;
    let mut buf = vec![0; reader.output_buffer_size()?];
    let info = reader.next_frame(&mut buf).ok()?;
    let (w, h) = (info.width as usize, info.height as usize);
    let ch = match info.color_type {
        png::ColorType::Rgb => 3,
        png::ColorType::Rgba => 4,
        png::ColorType::Grayscale => 1,
        png::ColorType::GrayscaleAlpha => 2,
        png::ColorType::Indexed => return None,
    };
    if w == 0 || h == 0 || buf.len() < info.line_size * h {
        return None;
    }
    let mut rgb = Vec::with_capacity(w * h * 3);
    for y in 0..h {
        let row = &buf[y * info.line_size..];
        for x in 0..w {
            let p = &row[x * ch..];
            if ch >= 3 {
                rgb.extend_from_slice(&p[..3]);
            } else {
                rgb.extend_from_slice(&[p[0]; 3]);
            }
        }
    }
    Some(Picture { w, h, rgb })
}

/// Where the text starts, from the card's left edge.
fn text_x(note: &Note, s: f32) -> f32 {
    let left = if note.kind == Kind::Fail { px::MARK } else { px::PIC_W };
    (px::PIC_X + left + px::TEXT_GAP) * s
}

/// The card's size (w, h) in pixels, even (some display engines want them).
pub fn size(fonts: &Fonts, note: &Note, screen_h: f32) -> (u32, u32) {
    let s = screen_h / 480.0;
    let size = px::TEXT * s;
    let text = text_width(&fonts.bold, &note.title, size).max(text_width(&fonts.regular, &note.sub, size));
    let w = (text_x(note, s) + text + px::RIGHT_PAD * s).min(px::MAX_W * s);
    let h = px::H * s;
    (((w.ceil() as u32) + 1) & !1, ((h.ceil() as u32) + 1) & !1)
}

/// The card's box on a `sw` x `sh` screen: at the bottom left, even position.
pub fn rect(fonts: &Fonts, note: &Note, sw: u32, sh: u32) -> (u32, u32, u32, u32) {
    let s = sh as f32 / 480.0;
    let (w, h) = size(fonts, note, sh as f32);
    let (w, h) = (w.min(sw), h.min(sh));
    let m = (px::MARGIN * s).round() as u32;
    let y = sh.saturating_sub(m + h) & !1;
    ((m & !1).min(sw - w), y, w, h)
}

/// The coverage (0-1) of a rounded rectangle of `w x h` and radius `r` at the pixel (x, y).
fn cover(x: usize, y: usize, w: f32, h: f32, r: f32) -> f32 {
    let (cx, cy) = (x as f32 + 0.5, y as f32 + 0.5);
    let dx = (r - cx).max(cx - (w - r)).max(0.0);
    let dy = (r - cy).max(cy - (h - r)).max(0.0);
    if r > 0.0 && dx > 0.0 && dy > 0.0 {
        (r - (dx * dx + dy * dy).sqrt() + 0.5).clamp(0.0, 1.0)
    } else {
        1.0
    }
}

/// One premultiplied pixel of `rgb` at alpha `a` (0-255).
fn put(strip: &mut Strip, x: usize, y: usize, rgb: u32, a: u32) {
    let o = y * strip.pitch + x * 4;
    let c = |shift: u32| (((rgb >> shift) & 0xff) * a / 255) as u8;
    strip.px[o..o + 4].copy_from_slice(&[c(0), c(8), c(16), a as u8]);
}

/// Draws the card filling the strip (its box): the opaque panel with the stripe, the picture
/// or its mark, the two lines.
pub fn draw(strip: &mut Strip, fonts: &Fonts, note: &Note, screen_h: f32) {
    let s = screen_h / 480.0;
    let (w, h, r) = (strip.w as f32, strip.h as f32, px::RADIUS * s);
    let stripe = if note.kind == Kind::Fail { WARN } else { ACCENT };
    for y in 0..strip.h {
        for x in 0..strip.w {
            let a = (255.0 * cover(x, y, w, h, r)).round() as u32;
            put(strip, x, y, if (x as f32) < px::STRIPE * s { stripe } else { PANEL }, a);
        }
    }
    let size = px::TEXT * s;
    match (note.kind, &note.pic) {
        (Kind::Fail, _) => {
            // "!" in a circle
            let d = px::MARK * s;
            let (x0, y0) = (px::PIC_X * s, (h - d) / 2.0);
            for y in y0.floor() as usize..((y0 + d).ceil() as usize).min(strip.h) {
                for x in x0.floor() as usize..((x0 + d).ceil() as usize).min(strip.w) {
                    let (cx, cy) = (x as f32 + 0.5 - x0 - d / 2.0, y as f32 + 0.5 - y0 - d / 2.0);
                    let c = (d / 2.0 - (cx * cx + cy * cy).sqrt() + 0.5).clamp(0.0, 1.0);
                    strip.blend(x as i32, y as i32, WARN, (c * 256.0).round() as u32);
                }
            }
            let ms = size * 1.2;
            let mw = text_width(&fonts.bold, "!", ms);
            strip.text_in_row(fonts, &fonts.bold, "!", ms, x0 + (d - mw) / 2.0, y0, d, 0x000000);
        }
        (_, Some(p)) => draw_picture(strip, p, s),
        (_, None) => draw_dashed(strip, s),
    }
    let tx = text_x(note, s);
    let top = (h - 2.0 * px::LINE * s) / 2.0;
    strip.text_in_row(fonts, &fonts.bold, &note.title, size, tx, top, px::LINE * s, FG);
    strip.text_in_row(fonts, &fonts.regular, &note.sub, size, tx, top + px::LINE * s, px::LINE * s, MUTED);
}

/// The picture's box in the strip (x, y, w, h).
fn pic_box(strip: &Strip, s: f32) -> (f32, f32, f32, f32) {
    let (pw, ph) = (px::PIC_W * s, px::PIC_H * s);
    (px::PIC_X * s, (strip.h as f32 - ph) / 2.0, pw, ph)
}

/// The slot's picture, cropped to 4:3 around its middle (the prototype's "slice"), with
/// rounded corners.
fn draw_picture(strip: &mut Strip, p: &Picture, s: f32) {
    let (bx, by, bw, bh) = pic_box(strip, s);
    // the largest 4:3 window of the picture
    let (cw, ch) = if p.w as f32 * bh > p.h as f32 * bw { (p.h as f32 * bw / bh, p.h as f32) } else { (p.w as f32, p.w as f32 * bh / bw) };
    let (ox, oy) = ((p.w as f32 - cw) / 2.0, (p.h as f32 - ch) / 2.0);
    let (x0, y0) = (bx.round() as usize, by.round() as usize);
    let (w, h) = (bw.round() as usize, bh.round() as usize);
    for y in 0..h.min(strip.h.saturating_sub(y0)) {
        for x in 0..w.min(strip.w.saturating_sub(x0)) {
            let sx = ((ox + (x as f32 + 0.5) * cw / w as f32) as usize).min(p.w - 1);
            let sy = ((oy + (y as f32 + 0.5) * ch / h as f32) as usize).min(p.h - 1);
            let i = (sy * p.w + sx) * 3;
            let rgb = (p.rgb[i] as u32) << 16 | (p.rgb[i + 1] as u32) << 8 | p.rgb[i + 2] as u32;
            let a = (255.0 * cover(x, y, w as f32, h as f32, px::PIC_RADIUS * s)).round() as u32;
            // over the opaque panel: the panel's color where the corner is cut
            let o = (y0 + y) * strip.pitch + (x0 + x) * 4;
            let mix = |shift: u32, panel: u32| ((((rgb >> shift) & 0xff) * a + ((panel >> shift) & 0xff) * (255 - a)) / 255) as u8;
            strip.px[o..o + 4].copy_from_slice(&[mix(0, PANEL), mix(8, PANEL), mix(16, PANEL), 255]);
        }
    }
}

/// An empty slot: the picture's box as a dashed frame in the muted color at 70%.
fn draw_dashed(strip: &mut Strip, s: f32) {
    let (bx, by, bw, bh) = pic_box(strip, s);
    let (x0, y0, x1, y1) = (bx.round() as i32, by.round() as i32, (bx + bw).round() as i32 - 1, (by + bh).round() as i32 - 1);
    let t = (2.0 * s).round().max(1.0) as i32;
    let dash = (4.0 * s).round().max(2.0) as i32;
    let on = |i: i32| (i / dash) % 2 == 0;
    for x in x0..=x1 {
        for k in 0..t {
            if on(x - x0) {
                strip.blend(x, y0 + k, MUTED, 179);
                strip.blend(x, y1 - k, MUTED, 179);
            }
        }
    }
    for y in y0..=y1 {
        for k in 0..t {
            if on(y - y0) {
                strip.blend(x0 + k, y, MUTED, 179);
                strip.blend(x1 - k, y, MUTED, 179);
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn notes_parse_with_their_time_and_picture() {
        let t = Instant::now();
        let n = parse("fail 3000 Nada para carregar|Slot 6 · vazio|", t).unwrap();
        assert_eq!((n.kind, n.title.as_str(), n.sub.as_str(), n.pic.is_none()), (Kind::Fail, "Nada para carregar", "Slot 6 · vazio", true));
        assert_eq!(n.until, t + Duration::from_millis(3000));
        let n = parse("slot 1500 ◀ Slot 3 ▶|Vazio|", t).unwrap();
        assert_eq!((n.kind, n.title.as_str()), (Kind::Slot, "◀ Slot 3 ▶"));
        // a picture that does not exist (or is not a PNG): no picture, the card still shows
        let n = parse("ok 2000 Estado gravado|Slot 1 · 21:40|/nowhere/G.state.png", t).unwrap();
        assert!(n.pic.is_none());
        for bad in ["", "ok", "ok 2000", "maybe 2000 A|B|", "ok x A|B|", "ok 0 A|B|", "ok 99999 A|B|", "ok 2000 A"] {
            assert!(parse(bad, t).is_none(), "{bad:?}");
        }
    }

    #[test]
    fn the_slot_picture_is_read_from_its_png() {
        let d = lume_core::testdir::TestDir::create("lume-note");
        let p = d.join("G.state1.png");
        {
            let f = std::fs::File::create(&p).unwrap();
            let mut enc = png::Encoder::new(std::io::BufWriter::new(f), 4, 2);
            enc.set_color(png::ColorType::Rgba);
            enc.set_depth(png::BitDepth::Eight);
            let mut wr = enc.write_header().unwrap();
            let mut px = Vec::new();
            for i in 0..8u8 {
                px.extend_from_slice(&[i * 10, 1, 2, 255]);
            }
            wr.write_image_data(&px).unwrap();
        }
        let pic = load_png(&p).unwrap();
        assert_eq!((pic.w, pic.h, pic.rgb.len()), (4, 2, 24));
        assert_eq!(&pic.rgb[3..6], &[10, 1, 2]);
        let n = parse(&format!("ok 2000 A|B|{}", p.display()), Instant::now()).unwrap();
        assert_eq!(n.pic, Some(pic));
    }

    #[test]
    fn the_card_sits_at_the_bottom_left_as_measured() {
        let Some(f) = crate::bar::tests::fonts() else {
            eprintln!("skipped: no Roboto on this host (LUME_TEST_FONTS)");
            return;
        };
        let t = Instant::now();
        // design-das-telas.md: x 12, y 409.2, 58.8 high, up to 384 wide; around the text the
        // card has the stripe (4), the padding (6.4), the picture (57.6) or the "!" (42.24),
        // the gap (9.6) and the right padding (12.8): pt 190.5 for an empty slot, 236.3 saved,
        // 275.7 loaded, 290.2 write error with the prototype's Roboto
        for (line, around) in [
            ("slot 1500 ◀ Slot 4 ▶|Vazio|", 90.4),
            ("ok 2000 Estado gravado|Slot 1 · 21:40|", 90.4),
            ("ok 2000 Estado carregado|Slot 2 · 27/11 19:05|", 90.4),
            ("fail 3000 Nada para carregar|Slot 6 · vazio|", 75.04),
            ("fail 3000 Não foi possível gravar|Slot 3 · erro no cartão|", 75.04),
            ("fail 3000 No se pudo guardar|Slot 3 · error en la tarjeta|", 75.04),
        ] {
            let n = parse(line, t).unwrap();
            let (x, y, w, h) = rect(&f, &n, 640, 480);
            assert_eq!((x, y, h), (12, 408, 60), "{line}");
            let text = text_width(&f.bold, &n.title, px::TEXT).max(text_width(&f.regular, &n.sub, px::TEXT));
            let want = (((around + text).ceil() as u32 + 1) & !1).min(384);
            assert_eq!(w, want, "{line}");
            assert!(w <= 384 && w % 2 == 0);
        }
        // a title longer than the card's maximum is cut at 384
        let n = parse(&format!("ok 2000 {}|x|", "W".repeat(60)), t).unwrap();
        assert_eq!(rect(&f, &n, 640, 480).2, 384);
    }

    /// second-card D11, D12: a save that did not reach card 2, the sleep that waits for it, whole in the three
    /// languages. LUME_MENU_PNG=<folder>: the pictures at 640x480, over a plain "game".
    #[test]
    fn the_notices_of_card_2_are_never_cut() {
        use lume_core::gametext::{text, Text};
        let Some(f) = crate::bar::tests::fonts() else {
            eprintln!("skipped: no Roboto on this host (LUME_TEST_FONTS)");
            return;
        };
        let mut cut = Vec::new();
        for lang in ["pt", "es", "en"] {
            for (name, kind, title, sub) in [
                ("sleep-waits", "ok", Text::SleepWaitT, Text::SleepWaitX),
                ("sleep-cancelled", "ok", Text::SleepOffT, Text::SleepOffX),
                ("card2-unsaved", "fail", Text::SaveDoubt, Text::SaveAgain),
                ("card2-full", "fail", Text::CardFullT, Text::SaveDoubt),
            ] {
                let line = format!("{kind} 6000 {}|{}|", text(lang, title, ""), text(lang, sub, ""));
                let n = parse(&line, Instant::now()).unwrap();
                for (font, t) in [(&f.bold, &n.title), (&f.regular, &n.sub)] {
                    let need = text_x(&n, 1.0) + text_width(font, t, px::TEXT) + px::RIGHT_PAD;
                    eprintln!("{lang} {name}: {need:.1} of {} {t}", px::MAX_W);
                    if need > px::MAX_W {
                        cut.push(format!("{lang}: {t}: {need:.1}"));
                    }
                }
                let Some(dir) = std::env::var_os("LUME_MENU_PNG") else { continue };
                let (x, y, w, h) = rect(&f, &n, 640, 480);
                let mut buf = vec![0u8; (w * h * 4) as usize];
                draw(&mut Strip { px: &mut buf, w: w as usize, h: h as usize, pitch: w as usize * 4 }, &f, &n, 480.0);
                let mut rgb = [0x4a, 0x6a, 0x5a].repeat(640 * 480);
                for (i, p) in buf.chunks(4).enumerate() {
                    let o = ((y as usize + i / w as usize) * 640 + x as usize + i % w as usize) * 3;
                    for c in 0..3 {
                        rgb[o + c] = (p[2 - c] as u32 + rgb[o + c] as u32 * (255 - p[3] as u32) / 255) as u8;
                    }
                }
                let file = std::fs::File::create(Path::new(&dir).join(format!("game-{name}-{lang}.png"))).unwrap();
                let mut enc = png::Encoder::new(std::io::BufWriter::new(file), 640, 480);
                enc.set_color(png::ColorType::Rgb);
                enc.set_depth(png::BitDepth::Eight);
                enc.write_header().unwrap().write_image_data(&rgb).unwrap();
            }
        }
        assert!(cut.is_empty(), "cut: {cut:#?}");
    }

    #[test]
    fn the_card_has_its_stripe_picture_and_mark() {
        let Some(f) = crate::bar::tests::fonts() else { return };
        let t = Instant::now();
        let pic = Picture { w: 8, h: 6, rgb: [0x20u8, 0x40, 0x60].repeat(48) };
        for (kind, stripe) in [(Kind::Ok, ACCENT), (Kind::Fail, WARN)] {
            let mut n = parse("ok 2000 Estado gravado|Slot 1 · 21:40|", t).unwrap();
            n.kind = kind;
            n.pic = Some(pic.clone());
            let (_, _, w, h) = rect(&f, &n, 640, 480);
            let mut buf = vec![0u8; (w * h * 4) as usize];
            let mut s = Strip { px: &mut buf, w: w as usize, h: h as usize, pitch: w as usize * 4 };
            draw(&mut s, &f, &n, 480.0);
            let at = |x: usize, y: usize| -> [u8; 4] { let o = y * w as usize * 4 + x * 4; buf[o..o + 4].try_into().unwrap() };
            let bgra = |c: u32| [(c & 0xff) as u8, (c >> 8 & 0xff) as u8, (c >> 16) as u8, 255];
            assert_eq!(at(0, 0)[3], 0, "rounded corner");
            assert_eq!(at(1, h as usize / 2), bgra(stripe));
            if kind == Kind::Ok {
                assert_eq!(at(40, h as usize / 2), [0x60, 0x40, 0x20, 255], "the picture");
            } else {
                assert_eq!(at(31, 10), bgra(WARN), "the mark's circle");
            }
        }
    }
}
