//! `lume-menu --serve PGID`: one process per game, started by lume-run with the game
//! (device-fixes 9.14). It allocates every buffer it draws into once, as soon as the game has
//! a screen, and reuses them: the menu (two full screens, also used by the chord hint) and the
//! status bar (two strips). After that it blocks on its stdin: nothing runs while the menu,
//! the hint and the bar are off.
//!
//! ```text
//! stdin   menu TITLE|ITEM|...|FOCUS   open the menu (the game already stopped) or redraw it
//!         keys LIST|GRID...           the Controls screens over the open menu (keys.rs)
//!         pads TITLE|HINTS|...        the button profile over the open menu (pads.rs)
//!         menu -                      give the screen back to the game
//!         bar TEXT | bar -            the status bar, renewed every second, or off
//!         hint TEXT | hint -          the chord hint ("Fn+B\tName|..."), or off
//!         level left|right PCT RRGGBB the volume (right) or brightness (left) line along the
//!               [ZONE RRGGBB]         edge, gone LEVEL_SHOWN after the last one (18.5); the
//!                                     brightness risk zone from ZONE % up (2.4)
//!         note ok|fail|slot MS T|S|P  the save state notice at the bottom left, gone after MS
//!         note -                      (launcher-adjustments 12.3, note.rs), or off
//!         end of stdin                everything off and given back, exit
//! stdout  "menu ok" once the menu's first picture is on the screen, "menu fail WHY" when it
//!         is not (lume-run then uses RetroArch's widget), "menu closed" after "menu -"
//! ```
//!
//! The bar, the hint, the level and the notice answer nothing: their failures go to the log,
//! once per new reason. The hint, the level line and the notice share one plane (a third one
//! may not exist on the consoles): the plane shows the box around them, drawn together into a
//! menu buffer, the space between them transparent. The level line and the notice end on their
//! own: the caller polls stdin until `deadline` and calls `expire`, and without them it waits
//! without a timeout as before.

use crate::bar;
use crate::draw::{self, Fonts, Image};
use crate::keys::{self, Keys};
use crate::note;
use crate::pads::{self, Pads};
use crate::drm::{self, Buffer, Card, FbCmd2, GameFile, PlaneSet};
use std::time::{Duration, Instant};

/// How long the level line stays after the last `level`: RetroArch's LUME_LEVEL widget's
/// (patch 0011), so the line looks the same over every runner
pub const LEVEL_SHOWN: Duration = Duration::from_millis(1500);
/// The track under the level: the launcher's muted gray at 30% (patch 0011, lume-ui)
const LEVEL_TRACK: u32 = 0x9aa0aa;
const LEVEL_TRACK_ALPHA: u32 = 77;
/// The track in the risk zone: the risk color at 40% (launcher-adjustments 2.4, as lume-ui
/// and patch 0019)
const LEVEL_RISK_ALPHA: u32 = 102;

/// The level line on the screen and when it goes.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
struct LevelLine {
    left: bool,
    pct: u32,
    rgb: u32,
    /// the risk zone: from this percent up, in this color (the brightness of a board whose
    /// profile declares backlight_warn, launcher-adjustments 2.4)
    zone: Option<(u32, u32)>,
    until: Instant,
}

/// A level line's words.
type Level = (bool, u32, u32, Option<(u32, u32)>);

/// `left|right PCT RRGGBB [ZONE RRGGBB]`; None for a broken line. A percent above 100 is 100;
/// a zone above 100 is no zone (as patch 0019).
fn parse_level(arg: &str) -> Option<Level> {
    let hex = |h: &str| (h.len() == 6).then(|| u32::from_str_radix(h, 16).ok()).flatten();
    let mut w = arg.split_whitespace();
    let left = match w.next()? {
        "left" => true,
        "right" => false,
        _ => return None,
    };
    let pct = w.next()?.parse::<u8>().ok()?.min(100) as u32;
    let rgb = hex(w.next()?)?;
    let zone = match w.next() {
        None => None,
        Some(z) => {
            let z = z.parse::<u8>().ok()? as u32;
            let risk = hex(w.next()?)?;
            (z <= 100).then_some((z, risk))
        }
    };
    w.next().is_none().then_some((left, pct, rgb, zone))
}

/// The line's width: 5 px at 640 wide, never thinner than 3 (patch 0011, lume-ui's edge_w).
pub fn level_width(screen_w: u32) -> u32 {
    (screen_w / 128).max(3)
}

/// The line's box on the plane (x, y, w, h): its width rounded up to an even size (some display
/// engines want them, as the hint's), the extra column transparent, on the inner side.
fn level_box(sw: u32, sh: u32, left: bool) -> (u32, u32, u32, u32) {
    let w = (level_width(sw) + 1) & !1;
    (if left { 0 } else { sw - w }, 0, w, sh)
}

/// Premultiplied ARGB8888, little endian (B G R A).
fn premul(rgb: u32, a: u32) -> [u8; 4] {
    let c = |shift: u32| (((rgb >> shift) & 0xff) * a / 255) as u8;
    [c(0), c(8), c(16), a as u8]
}

/// The level line into a buffer: a faint track the full height, filled from the bottom in its
/// color (patch 0011, lume-ui's draw_edge_level). With a risk zone (2.4, patch 0019) the
/// track from the zone up is the risk color at 40% and the fill above the zone that color.
fn draw_level(px: &mut [u8], pitch: usize, sw: u32, sh: u32, l: &LevelLine) {
    let lw = level_width(sw);
    let x = if l.left { 0 } else { sw - lw };
    let filled = (sh * l.pct + 50) / 100;
    let (track, fill) = (premul(LEVEL_TRACK, LEVEL_TRACK_ALPHA), premul(l.rgb, 255));
    // the rows of the zone: above `zone_top`; without a zone, none
    let (zone_top, risk) = match l.zone {
        Some((z, rgb)) => (sh - (sh * z + 50) / 100, rgb),
        None => (0, 0),
    };
    let (risk_track, risk_fill) = (premul(risk, LEVEL_RISK_ALPHA), premul(risk, 255));
    for y in 0..sh {
        let in_zone = y < zone_top;
        let c = match (y >= sh - filled, in_zone) {
            (true, false) => fill,
            (true, true) => risk_fill,
            (false, false) => track,
            (false, true) => risk_track,
        };
        let o = y as usize * pitch + x as usize * 4;
        for p in px[o..o + lw as usize * 4].chunks_exact_mut(4) {
            p.copy_from_slice(&c);
        }
    }
}

/// The two overlays of ours, each on a plane of its own above the game's.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Slot {
    Bar = 0,
    Hint = 1,
}

/// What an overlay shows: `w x h` pixels of buffer `buf` from `(src_x, src_y)`, at `(x, y)`.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Pic {
    pub buf: usize,
    pub x: i32,
    pub y: i32,
    pub w: u32,
    pub h: u32,
    pub src_x: u32,
    pub src_y: u32,
}

/// The display side, a trait so the server's logic is tested without a screen.
pub trait Gpu {
    /// The screen's size once the game has one (None: not yet).
    fn screen(&mut self) -> Result<Option<(u32, u32)>, String>;
    /// A new buffer of `w x h` pixels (4 bytes each); its index.
    fn alloc(&mut self, w: u32, h: u32) -> Result<usize, String>;
    /// Frees every buffer (a failed preparation, or a new screen size).
    fn free_all(&mut self);
    /// The pixels of a buffer and its pitch.
    fn pixels(&mut self, buf: usize) -> (&mut [u8], usize);
    /// Takes the game's screen for the menu, copying its last picture into `frame`
    /// (`w x h`, XRGB8888). `live`: the game goes on (a match, lume-link D8), so its plane stays its
    /// own and ours is a free one above it.
    fn take(&mut self, frame: &mut [u8], w: usize, h: usize, live: bool) -> Result<(), String>;
    /// Puts our buffer on the game's plane, or on the one above it (after take).
    fn show(&mut self, buf: usize) -> Result<(), String>;
    /// The game's picture back on its plane.
    fn give_back(&mut self);
    /// Shows an overlay, or takes it away (None).
    fn overlay(&mut self, slot: Slot, pic: Option<Pic>) -> Result<(), String>;
}

pub struct Server<G: Gpu> {
    pub gpu: G,
    fonts: Fonts,
    hints: (String, String),
    warn: Option<String>,
    /// the screen the buffers were made for (None: not prepared yet)
    size: Option<(u32, u32)>,
    menu_bufs: [usize; 2],
    bar_bufs: [usize; 2],
    /// the game's last picture, the dimmed base of the current list, the next picture
    frame: Vec<u8>,
    base: Vec<u8>,
    next: Vec<u8>,
    menu_open: bool,
    /// which of the two buffers is on the screen (index into menu_bufs / bar_bufs)
    menu_front: Option<usize>,
    bar_front: Option<usize>,
    hint_front: Option<usize>,
    base_key: Option<String>,
    /// the last failure logged for each overlay (a new line only when it changes)
    last_err: [Option<String>; 2],
    /// the hint's text while it shows (drawn again when the level line comes or goes)
    hint_text: Option<String>,
    /// the level line while it shows, on the hint's plane
    level: Option<LevelLine>,
    /// the save state notice while it shows (12.3), on the hint's plane too
    note: Option<note::Note>,
}

/// A picture that covers the stopped game: the menu, or the screens it opens.
enum Picture {
    Menu(draw::MenuState),
    Keys(Keys),
    Pads(Pads),
}

impl Picture {
    /// What the base drawn once depends on. A sheet of the call (lume-link 5.4) may keep the title
    /// and change its line under it.
    fn base_key(&self) -> String {
        match self {
            Picture::Menu(st) => format!("{}\t{}\t{}|{}", st.title, st.mark.as_deref().unwrap_or(""), st.sub.as_deref().unwrap_or(""), st.items.join("|")),
            Picture::Keys(k) => k.base_key(),
            Picture::Pads(p) => p.base_key(),
        }
    }
}

fn other(i: Option<usize>) -> usize {
    if i == Some(0) { 1 } else { 0 }
}

impl<G: Gpu> Server<G> {
    pub fn new(gpu: G, fonts: Fonts, hints: (String, String), warn: Option<String>) -> Server<G> {
        Server {
            gpu,
            fonts,
            hints,
            warn,
            size: None,
            menu_bufs: [0; 2],
            bar_bufs: [0; 2],
            frame: Vec::new(),
            base: Vec::new(),
            next: Vec::new(),
            menu_open: false,
            menu_front: None,
            bar_front: None,
            hint_front: None,
            base_key: None,
            last_err: [None, None],
            hint_text: None,
            level: None,
            note: None,
        }
    }

    /// When the level line or the notice goes (None: nothing ends on its own, wait without a
    /// timeout).
    pub fn deadline(&self) -> Option<Instant> {
        let a = self.level.map(|l| l.until);
        let b = self.note.as_ref().map(|n| n.until);
        match (a, b) {
            (Some(a), Some(b)) => Some(a.min(b)),
            (a, b) => a.or(b),
        }
    }

    /// The level line and the notice off once their time is over (the hint, if any, stays).
    pub fn expire(&mut self, now: Instant) {
        let mut gone = false;
        if self.level.is_some_and(|l| now >= l.until) {
            self.level = None;
            gone = true;
        }
        if self.note.as_ref().is_some_and(|n| now >= n.until) {
            self.note = None;
            gone = true;
        }
        if gone {
            self.draw_top();
        }
    }

    pub fn prepared(&self) -> bool {
        self.size.is_some()
    }

    /// Allocates the buffers for the game's screen, once; again only if the screen's size
    /// changes. Ok(false): the game has no screen yet.
    pub fn prepare(&mut self) -> Result<bool, String> {
        let Some((w, h)) = self.gpu.screen()? else { return Ok(false) };
        if self.size == Some((w, h)) {
            return Ok(true);
        }
        if self.size.is_some() {
            eprintln!("lume-menu: the screen is now {w}x{h}: buffers made again");
            self.release();
        }
        let t = Instant::now();
        let bh = bar::height(h);
        let made = (|| -> Result<([usize; 2], [usize; 2]), String> {
            let m = [self.gpu.alloc(w, h)?, self.gpu.alloc(w, h)?];
            let b = [self.gpu.alloc(w, bh)?, self.gpu.alloc(w, bh)?];
            Ok((m, b))
        })();
        match made {
            Ok((m, b)) => {
                self.menu_bufs = m;
                self.bar_bufs = b;
                // calloc'd: the pages are only touched by the first menu
                let n = w as usize * h as usize * 4;
                self.frame = vec![0; n];
                self.base = vec![0; n];
                self.next = vec![0; n];
                self.size = Some((w, h));
                eprintln!("lume-menu: buffers ready for {w}x{h} in {} ms (menu 2x{} KiB, bar 2x{} KiB)", t.elapsed().as_millis(), n / 1024, w as usize * bh as usize * 4 / 1024);
                Ok(true)
            }
            Err(e) => {
                self.gpu.free_all();
                Err(format!("our buffer: {e}"))
            }
        }
    }

    fn ready(&mut self) -> Result<(u32, u32), String> {
        match self.prepare()? {
            true => Ok(self.size.expect("prepared")),
            false => Err("the game has no screen yet".into()),
        }
    }

    /// Everything off, the buffers freed (a new screen size).
    fn release(&mut self) {
        self.hint_text = None;
        self.level = None;
        self.note = None;
        self.overlay_off(Slot::Hint);
        self.overlay_off(Slot::Bar);
        if self.menu_open {
            self.gpu.give_back();
            self.menu_open = false;
        }
        self.menu_front = None;
        self.gpu.free_all();
        self.size = None;
    }

    /// One line of stdin; `out` gets the answers.
    pub fn handle(&mut self, line: &str, out: &mut dyn FnMut(&str)) {
        let line = line.trim_end_matches(['\n', '\r']);
        let (cmd, arg) = line.split_once(' ').unwrap_or((line, ""));
        self.fonts.cover(arg);
        match cmd {
            "menu" => self.menu(arg, false, out),
            // over a game that goes on: a match, where nobody stops (lume-link D8)
            "menu-live" => self.menu(arg, true, out),
            "keys" => match keys::parse(arg) {
                Some(k) if self.menu_open => self.paint(&Picture::Keys(k), false, out),
                _ => eprintln!("lume-menu: keys line not drawn (broken, or no menu open)"),
            },
            "pads" => match pads::parse(arg) {
                Some(p) if self.menu_open => self.paint(&Picture::Pads(p), false, out),
                _ => eprintln!("lume-menu: pads line not drawn (broken, or no menu open)"),
            },
            "bar" => self.bar(arg),
            "hint" => self.hint(arg),
            "level" => self.level(arg, Instant::now()),
            "note" => self.note(arg, Instant::now()),
            "" => {}
            _ => eprintln!("lume-menu: unknown command {cmd:?}"),
        }
    }

    /// The end of stdin: the screen back as the game left it. True when the menu was open,
    /// that is lume-run ended (killed) while the game was stopped for it: the caller wakes
    /// the game up, nobody else will (lume-hud-actions 3.5).
    pub fn finish(&mut self) -> bool {
        self.hint_text = None;
        self.level = None;
        self.note = None;
        self.overlay_off(Slot::Hint);
        self.overlay_off(Slot::Bar);
        if self.menu_open {
            self.gpu.give_back();
            self.menu_open = false;
            return true;
        }
        false
    }

    fn menu(&mut self, arg: &str, live: bool, out: &mut dyn FnMut(&str)) {
        if arg.trim() == "-" {
            if self.menu_open {
                self.gpu.give_back();
                self.menu_open = false;
                self.menu_front = None;
            }
            out("menu closed");
            return;
        }
        let Some(st) = draw::parse(arg) else {
            if !self.menu_open {
                out("menu fail bad menu line");
            }
            return;
        };
        self.paint(&Picture::Menu(st), live, out);
    }

    /// A picture over the game, which the first one takes the screen from (`live`: only covers).
    fn paint(&mut self, pic: &Picture, live: bool, out: &mut dyn FnMut(&str)) {
        let t = Instant::now();
        let first = !self.menu_open;
        let (w, h) = if first {
            let (w, h) = match self.ready() {
                Ok(s) => s,
                Err(e) => return out(&format!("menu fail {e}")),
            };
            // the hint, the level line and the notice share the menu's buffers, and the menu
            // covers the screen anyway (the game is stopped under it); opening the menu hides
            // a notice for good (12.1)
            self.hint_text = None;
            self.level = None;
            self.note = None;
            self.overlay_off(Slot::Hint);
            if let Err(e) = self.gpu.take(&mut self.frame, w as usize, h as usize, live) {
                self.gpu.give_back();
                return out(&format!("menu fail {e}"));
            }
            self.menu_open = true;
            self.base_key = None;
            (w as usize, h as usize)
        } else {
            let (w, h) = self.size.expect("open menu has buffers");
            (w as usize, h as usize)
        };
        let key = pic.base_key();
        if self.base_key.as_ref() != Some(&key) {
            self.base.copy_from_slice(&self.frame);
            let mut img = Image { px: &mut self.base, w, h, pitch: w * 4 };
            match pic {
                Picture::Menu(st) => draw::draw_base(&mut img, &self.fonts, st),
                Picture::Keys(k) => k.draw_base(&mut img, &self.fonts),
                Picture::Pads(p) => p.draw_base(&mut img, &self.fonts),
            }
            self.base_key = Some(key);
        }
        self.next.copy_from_slice(&self.base);
        let mut img = Image { px: &mut self.next, w, h, pitch: w * 4 };
        match pic {
            Picture::Menu(st) => draw::draw_items(&mut img, &self.fonts, st, (&self.hints.0, &self.hints.1), self.warn.as_deref()),
            Picture::Keys(k) => k.draw_over(&mut img, &self.fonts),
            Picture::Pads(p) => p.draw_over(&mut img, &self.fonts),
        }
        // the first picture fades in over a few frames (the user asked for a smoother
        // appearance, J2 on the GA36); later ones are drawn off the screen and swapped in
        let steps: &[u32] = if first { &[72, 140, 200, 256] } else { &[256] };
        for (i, &a) in steps.iter().enumerate() {
            let back = other(self.menu_front);
            let buf = self.menu_bufs[back];
            {
                let (px, pitch) = self.gpu.pixels(buf);
                for y in 0..h {
                    let row = &mut px[y * pitch..y * pitch + w * 4];
                    let to = &self.next[y * w * 4..(y + 1) * w * 4];
                    if a == 256 {
                        row.copy_from_slice(to);
                    } else {
                        draw::mix_into(row, &self.frame[y * w * 4..(y + 1) * w * 4], to, a);
                    }
                }
            }
            match self.gpu.show(buf) {
                Ok(()) => self.menu_front = Some(back),
                Err(e) if first && i == 0 => {
                    self.gpu.give_back();
                    self.menu_open = false;
                    self.menu_front = None;
                    return out(&format!("menu fail SETPLANE: {e}"));
                }
                Err(e) => {
                    eprintln!("lume-menu: menu not redrawn: {e}");
                    break;
                }
            }
            if first && i == 0 {
                out("menu ok");
                eprintln!("lume-menu: first picture in {} ms", t.elapsed().as_millis());
            }
        }
        eprintln!("lume-menu: {} in {} ms", if first { "shown" } else { "redraw" }, t.elapsed().as_millis());
    }

    /// A failure of an overlay in the log, once per new reason.
    fn log_err(&mut self, slot: Slot, err: Option<String>) {
        let i = slot as usize;
        match err {
            Some(e) if self.last_err[i].as_ref() != Some(&e) => {
                eprintln!("lume-menu: {} not shown: {e}", if slot == Slot::Bar { "bar" } else { "hint" });
                self.last_err[i] = Some(e);
            }
            Some(_) => {}
            None => {
                if self.last_err[i].take().is_some() {
                    eprintln!("lume-menu: {} shown again", if slot == Slot::Bar { "bar" } else { "hint" });
                }
            }
        }
    }

    fn overlay_off(&mut self, slot: Slot) {
        let front = match slot {
            Slot::Bar => &mut self.bar_front,
            Slot::Hint => &mut self.hint_front,
        };
        if front.take().is_some() {
            if let Err(e) = self.gpu.overlay(slot, None) {
                eprintln!("lume-menu: {slot:?} not taken away: {e}");
            }
        }
        self.last_err[slot as usize] = None;
    }

    fn bar(&mut self, text: &str) {
        if text.trim() == "-" {
            return self.overlay_off(Slot::Bar);
        }
        let (w, h) = match self.ready() {
            Ok(s) => s,
            Err(e) => return self.log_err(Slot::Bar,Some(e)),
        };
        let bh = bar::height(h);
        let back = other(self.bar_front);
        let buf = self.bar_bufs[back];
        {
            let (px, pitch) = self.gpu.pixels(buf);
            let mut s = bar::Strip { px, w: w as usize, h: bh as usize, pitch };
            bar::draw(&mut s, &self.fonts, text, h as f32);
        }
        match self.gpu.overlay(Slot::Bar, Some(Pic { buf, x: 0, y: 0, w, h: bh, src_x: 0, src_y: 0 })) {
            Ok(()) => {
                self.bar_front = Some(back);
                self.log_err(Slot::Bar,None);
            }
            Err(e) => self.log_err(Slot::Bar,Some(e)),
        }
    }

    fn hint(&mut self, text: &str) {
        if text.trim() == "-" {
            self.hint_text = None;
        } else if self.menu_open {
            return;
        } else {
            self.hint_text = Some(text.to_string());
        }
        self.draw_top();
    }

    /// `level left|right PCT RRGGBB [ZONE RRGGBB]` (task 18.5, the zone 2.4): the line,
    /// renewed for LEVEL_SHOWN. Not over the menu, which covers the stopped game.
    fn level(&mut self, arg: &str, now: Instant) {
        let Some((left, pct, rgb, zone)) = parse_level(arg) else {
            return eprintln!("lume-menu: bad level line {arg:?}");
        };
        if self.menu_open {
            return;
        }
        self.level = Some(LevelLine { left, pct, rgb, zone, until: now + LEVEL_SHOWN });
        self.draw_top();
    }

    /// `note ok|fail|slot MS TITLE|SUB|PICTURE` (12.3): the save state notice, at the bottom
    /// left for MS; a new one replaces it (one notice, no queue); `note -` takes it away. Not
    /// over the menu, which hides the notices.
    fn note(&mut self, arg: &str, now: Instant) {
        if arg.trim() == "-" {
            self.note = None;
            return self.draw_top();
        }
        let Some(n) = note::parse(arg, now) else {
            return eprintln!("lume-menu: bad note line {arg:?}");
        };
        if self.menu_open {
            return;
        }
        self.note = Some(n);
        self.draw_top();
    }

    /// The hint's plane with what it shows now: the hint's box, the level line, the notice, or
    /// the box around them (transparent between them); off when none shows.
    fn draw_top(&mut self) {
        if self.hint_text.is_none() && self.level.is_none() && self.note.is_none() {
            return self.overlay_off(Slot::Hint);
        }
        if self.menu_open {
            return;
        }
        let (sw, sh) = match self.ready() {
            Ok(s) => s,
            Err(e) => return self.log_err(Slot::Hint, Some(e)),
        };
        let rows = self.hint_text.as_deref().map(bar::hint_rows);
        let hint_box = rows.as_ref().map(|rows| {
            let (w, h) = bar::hint_size(&self.fonts, rows, sh as f32);
            let (w, h) = (w.min(sw), h.min(sh));
            ((sw - w) / 2, (sh - h) / 2, w, h)
        });
        let line = self.level;
        let line_box = line.map(|l| level_box(sw, sh, l.left));
        let note_box = self.note.as_ref().map(|n| note::rect(&self.fonts, n, sw, sh));
        let (x0, y0, x1, y1) = hint_box
            .into_iter()
            .chain(line_box)
            .chain(note_box)
            .fold((u32::MAX, u32::MAX, 0, 0), |(a, b, c, d), (x, y, w, h)| (a.min(x), b.min(y), c.max(x + w), d.max(y + h)));
        // a box of the menu's buffer that is not on the screen (the menu is closed)
        let back = other(self.hint_front);
        let buf = self.menu_bufs[back];
        {
            let (px, pitch) = self.gpu.pixels(buf);
            if line.is_some() || note_box.is_some() {
                // transparent first: the line's spare column, the notice's corners and the
                // space between the pieces
                for y in y0..y1 {
                    let o = y as usize * pitch + x0 as usize * 4;
                    px[o..o + (x1 - x0) as usize * 4].fill(0);
                }
            }
            if let (Some(rows), Some((x, y, w, h))) = (&rows, hint_box) {
                let off = y as usize * pitch + x as usize * 4;
                let mut s = bar::Strip { px: &mut px[off..], w: w as usize, h: h as usize, pitch };
                bar::draw_hint(&mut s, &self.fonts, rows, sh as f32);
            }
            if let (Some(n), Some((x, y, w, h))) = (&self.note, note_box) {
                let off = y as usize * pitch + x as usize * 4;
                let mut s = bar::Strip { px: &mut px[off..], w: w as usize, h: h as usize, pitch };
                note::draw(&mut s, &self.fonts, n, sh as f32);
            }
            if let Some(l) = &line {
                draw_level(px, pitch, sw, sh, l);
            }
        }
        let pic = Pic { buf, x: x0 as i32, y: y0 as i32, w: x1 - x0, h: y1 - y0, src_x: x0, src_y: y0 };
        match self.gpu.overlay(Slot::Hint, Some(pic)) {
            Ok(()) => {
                self.hint_front = Some(back);
                self.log_err(Slot::Hint, None);
            }
            Err(e) => self.log_err(Slot::Hint, Some(e)),
        }
    }
}

/// The game's screen while the menu is on it.
struct Taken {
    file: GameFile,
    /// ours is on this one (0: none yet, a menu over a running game)
    plane: u32,
    game: FbCmd2,
    live: bool,
}

/// The real display: our card for the buffers, the game's file for each change.
pub struct DrmGpu {
    pgid: i32,
    // dropped in this order: our framebuffers, the game's file, our card
    bufs: Vec<Buffer>,
    menu: Option<Taken>,
    card: Option<Card>,
    /// the CRTC of the screen: (id, its bit in possible_crtcs)
    crtc: Option<(u32, u32)>,
    /// where the game's master file was last time (pid, fd number)
    last: Option<(i32, i32)>,
    /// each overlay's plane and format
    overlays: [Option<(u32, u32)>; 2],
}

impl DrmGpu {
    pub fn new(pgid: i32) -> DrmGpu {
        DrmGpu { pgid, bufs: Vec::new(), menu: None, card: None, crtc: None, last: None, overlays: [None, None] }
    }

    fn our_fbs(&self) -> Vec<u32> {
        self.bufs.iter().flat_map(|b| [b.xrgb, b.argb]).filter(|&f| f != 0).collect()
    }
}

impl Gpu for DrmGpu {
    fn screen(&mut self) -> Result<Option<(u32, u32)>, String> {
        if self.card.is_none() {
            // only once the game has its card open, so the game is the master and our own
            // open never takes the screen from it
            self.card = Card::of_group(self.pgid);
        }
        let Some(card) = &self.card else { return Ok(None) };
        Ok(card.active_crtc().map(|(id, bit, w, h)| {
            self.crtc = Some((id, bit));
            (w, h)
        }))
    }

    fn alloc(&mut self, w: u32, h: u32) -> Result<usize, String> {
        let card = self.card.as_ref().ok_or("no DRM card")?;
        let b = Buffer::new(card, w, h).map_err(|e| e.to_string())?;
        self.bufs.push(b);
        Ok(self.bufs.len() - 1)
    }

    fn free_all(&mut self) {
        // the kernel takes a plane off when its framebuffer goes
        self.overlays = [None, None];
        self.bufs.clear();
    }

    fn pixels(&mut self, buf: usize) -> (&mut [u8], usize) {
        let b = &mut self.bufs[buf];
        let pitch = b.pitch;
        (b.pixels(), pitch)
    }

    fn take(&mut self, frame: &mut [u8], w: usize, h: usize, live: bool) -> Result<(), String> {
        let card = self.card.as_ref().ok_or("no DRM card")?;
        let (crtc, _) = self.crtc.ok_or("no screen")?;
        let file = GameFile::find(self.pgid, Some(card), &mut self.last)?;
        let ours = self.our_fbs();
        let planes = card.planes();
        let gp = drm::game_plane(&planes, crtc, &ours).ok_or("no plane with the game's picture")?;
        let plane = if live { 0 } else { gp.id };
        let game = {
            let fr = file.frame(gp.fb_id).ok_or("cannot read the game's framebuffer")?;
            let mut img = Image { px: frame, w, h, pitch: w * 4 };
            match fr.map() {
                Some(m) => draw::copy_frame(&mut img, m.bytes(), fr.fb.pitches[0] as usize, fr.fb.pixel_format),
                None => img.px.fill(0),
            }
            fr.fb
        };
        self.menu = Some(Taken { file, plane, game, live });
        Ok(())
    }

    fn show(&mut self, buf: usize) -> Result<(), String> {
        let (crtc, bit) = self.crtc.ok_or("no screen")?;
        let taken: Vec<u32> = self.overlays.iter().flatten().map(|o| o.0).collect();
        let t = self.menu.as_mut().ok_or("the screen is not taken")?;
        let b = &self.bufs[buf];
        if t.live && t.plane == 0 {
            // opaque: the A33 blends two planes with alpha at most, and this one hides the game
            let planes = self.card.as_ref().ok_or("no DRM card")?.planes();
            let mut tried = Vec::new();
            for (plane, _) in drm::overlay_choices(&planes, bit, None, &taken).into_iter().filter(|c| c.1 == drm::XRGB8888) {
                let s = PlaneSet { plane, crtc, fb: b.xrgb, x: 0, y: 0, w: b.width, h: b.height, src_x: 0, src_y: 0 };
                match t.file.set_plane(&s) {
                    Ok(()) => {
                        eprintln!("lume-menu: over the running game on plane {plane}");
                        t.plane = plane;
                        return Ok(());
                    }
                    Err(e) => tried.push(format!("plane {plane}: {e}")),
                }
            }
            return Err(if tried.is_empty() { "no free plane over the running game".into() } else { tried.join("; ") });
        }
        let s = PlaneSet { plane: t.plane, crtc, fb: b.xrgb, x: 0, y: 0, w: b.width, h: b.height, src_x: 0, src_y: 0 };
        t.file.set_plane(&s).map_err(|e| e.to_string())
    }

    fn give_back(&mut self) {
        let (Some(t), Some((crtc, _))) = (self.menu.take(), self.crtc) else { return };
        if t.live {
            if t.plane != 0 {
                if let Err(e) = t.file.set_plane(&PlaneSet { plane: t.plane, ..Default::default() }) {
                    eprintln!("lume-menu: not taken away from over the game: {e}");
                }
            }
            return;
        }
        let s = PlaneSet { plane: t.plane, crtc, fb: t.game.fb_id, x: 0, y: 0, w: t.game.width, h: t.game.height, src_x: 0, src_y: 0 };
        if let Err(e) = t.file.set_plane(&s) {
            eprintln!("lume-menu: the game's picture not put back: {e}");
        }
    }

    fn overlay(&mut self, slot: Slot, pic: Option<Pic>) -> Result<(), String> {
        let card = self.card.as_ref().ok_or("no DRM card")?;
        let (crtc, bit) = self.crtc.ok_or("no screen")?;
        let i = slot as usize;
        // with the menu open the game is stopped and its file is at hand
        let fresh;
        let file = match &self.menu {
            Some(t) => &t.file,
            None => {
                fresh = GameFile::find(self.pgid, Some(card), &mut self.last)?;
                &fresh
            }
        };
        let Some(p) = pic else {
            if let Some((plane, _)) = self.overlays[i].take() {
                file.set_plane(&PlaneSet { plane, ..Default::default() }).map_err(|e| e.to_string())?;
            }
            return Ok(());
        };
        let b = &self.bufs[p.buf];
        let set = |plane: u32, fmt: u32| PlaneSet { plane, crtc, fb: b.fb(fmt), x: p.x, y: p.y, w: p.w, h: p.h, src_x: p.src_x, src_y: p.src_y };
        let current = self.overlays[i];
        if let Some((plane, fmt)) = current {
            if b.fb(fmt) != 0 && file.set_plane(&set(plane, fmt)).is_ok() {
                return Ok(());
            }
        }
        // a plane again: free ones, never the other overlay's nor the menu's
        let mut skip: Vec<u32> = self.overlays[1 - i].map(|o| o.0).into_iter().collect();
        if let Some(t) = &self.menu {
            skip.push(t.plane);
        }
        let planes = card.planes();
        let mut tried = Vec::new();
        for (plane, fmt) in drm::overlay_choices(&planes, bit, current.map(|c| c.0), &skip) {
            if b.fb(fmt) == 0 {
                continue;
            }
            match file.set_plane(&set(plane, fmt)) {
                Ok(()) => {
                    if let Some((old, _)) = current.filter(|c| c.0 != plane) {
                        let _ = file.set_plane(&PlaneSet { plane: old, ..Default::default() });
                    }
                    let after = if tried.is_empty() { String::new() } else { format!(" (refused: {})", tried.join("; ")) };
                    eprintln!("lume-menu: {slot:?} on plane {plane} {}{after}", drm::fourcc(fmt));
                    self.overlays[i] = Some((plane, fmt));
                    return Ok(());
                }
                Err(e) => tried.push(format!("plane {plane} {}: {e}", drm::fourcc(fmt))),
            }
        }
        self.overlays[i] = None;
        Err(if tried.is_empty() { "no free plane on the game's CRTC".into() } else { tried.join("; ") })
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// A display in memory that counts what the server asks for.
    #[derive(Default)]
    struct Fake {
        screen: Option<(u32, u32)>,
        bufs: Vec<Vec<u8>>,
        allocs: usize,
        fail_alloc_at: Option<usize>,
        takes: usize,
        shown: Vec<usize>,
        given_back: usize,
        overlays: Vec<(Slot, Option<Pic>)>,
        refuse_overlay: bool,
        refuse_take: bool,
        /// how each menu took the screen: over a running game or not
        live: Vec<bool>,
    }

    impl Gpu for Fake {
        fn screen(&mut self) -> Result<Option<(u32, u32)>, String> {
            Ok(self.screen)
        }
        fn alloc(&mut self, w: u32, h: u32) -> Result<usize, String> {
            if self.fail_alloc_at == Some(self.allocs) {
                return Err("Out of memory (os error 12)".into());
            }
            self.allocs += 1;
            self.bufs.push(vec![0; (w * h * 4) as usize]);
            Ok(self.bufs.len() - 1)
        }
        fn free_all(&mut self) {
            self.bufs.clear();
        }
        fn pixels(&mut self, buf: usize) -> (&mut [u8], usize) {
            let pitch = self.screen.unwrap().0 as usize * 4;
            (&mut self.bufs[buf], pitch)
        }
        fn take(&mut self, frame: &mut [u8], _w: usize, _h: usize, live: bool) -> Result<(), String> {
            if self.refuse_take {
                return Err("no process of the group has a DRM card open".into());
            }
            self.takes += 1;
            self.live.push(live);
            frame.fill(0x40);
            Ok(())
        }
        fn show(&mut self, buf: usize) -> Result<(), String> {
            self.shown.push(buf);
            Ok(())
        }
        fn give_back(&mut self) {
            self.given_back += 1;
        }
        fn overlay(&mut self, slot: Slot, pic: Option<Pic>) -> Result<(), String> {
            if self.refuse_overlay && pic.is_some() {
                return Err("plane 45 AR24: Invalid argument (os error 22)".into());
            }
            self.overlays.push((slot, pic));
            Ok(())
        }
    }

    fn server(screen: Option<(u32, u32)>) -> Option<Server<Fake>> {
        let Some(fonts) = crate::bar::tests::fonts() else {
            eprintln!("skipped: no Roboto on this host (LUME_TEST_FONTS)");
            return None;
        };
        let fake = Fake { screen, ..Default::default() };
        Some(Server::new(fake, fonts, ("Select".into(), "Back".into()), Some("Force close".into())))
    }

    fn run(s: &mut Server<Fake>, line: &str) -> Vec<String> {
        let mut got = Vec::new();
        s.handle(line, &mut |l| got.push(l.to_string()));
        got
    }

    const MENU: &str = "menu Alpha|Back to game|End game|0";

    #[test]
    fn buffers_are_made_once_when_the_game_has_a_screen() {
        let Some(mut s) = server(None) else { return };
        // no screen yet: nothing made, the server keeps waiting
        assert_eq!(s.prepare(), Ok(false));
        assert_eq!(s.gpu.allocs, 0);
        s.gpu.screen = Some((64, 48));
        assert_eq!(s.prepare(), Ok(true));
        // two for the menu (and the hint), two for the bar
        assert_eq!(s.gpu.allocs, 4);
        assert_eq!(s.prepare(), Ok(true));
        assert_eq!(s.gpu.allocs, 4, "a second preparation makes nothing");
    }

    #[test]
    fn a_second_open_of_the_menu_allocates_nothing() {
        let Some(mut s) = server(Some((64, 48))) else { return };
        s.prepare().unwrap();
        for _ in 0..2 {
            assert_eq!(run(&mut s, MENU), ["menu ok"]);
            assert!(run(&mut s, "menu Alpha|Back to game|End game|1").is_empty(), "a redraw answers nothing");
            assert_eq!(run(&mut s, "menu -"), ["menu closed"]);
        }
        assert_eq!(s.gpu.allocs, 4);
        assert_eq!(s.gpu.takes, 2);
        assert_eq!(s.gpu.given_back, 2);
        // the fade of each opening (4 pictures) and one redraw, alternating the two buffers
        // (after a close the game's picture is on the plane, so the next opening may start
        // on either buffer)
        assert_eq!(s.gpu.shown.len(), 10);
        for open in s.gpu.shown.chunks(5) {
            assert!(open.windows(2).all(|w| w[0] != w[1]), "{:?}", s.gpu.shown);
        }
        // the bar and the hint reuse theirs too
        for t in ["bar FPS 60|CPU 9%", "bar FPS 59|CPU 9%", "hint Fn+B\tMenu", "hint -", "hint Fn+B\tMenu"] {
            run(&mut s, t);
        }
        assert_eq!(s.gpu.allocs, 4);
    }

    #[test]
    fn the_menu_of_a_match_leaves_the_game_its_plane() {
        let Some(mut s) = server(Some((64, 48))) else { return };
        assert_eq!(run(&mut s, "menu-live Alpha|Back to game|End game|0"), ["menu ok"]);
        // the redraws are the usual ones, on the plane the opening chose
        assert!(run(&mut s, "menu Alpha|Back to game|End game|1").is_empty());
        assert_eq!(run(&mut s, "menu -"), ["menu closed"]);
        assert_eq!(run(&mut s, MENU), ["menu ok"]);
        assert_eq!(s.gpu.live, [true, false]);
        assert_eq!(s.gpu.given_back, 1);
        // no game to cover: said, and the caller draws it another way
        let Some(mut s) = server(Some((64, 48))) else { return };
        s.gpu.refuse_take = true;
        assert!(run(&mut s, "menu-live Alpha|End game|0")[0].starts_with("menu fail "));
    }

    #[test]
    fn the_controls_screens_are_drawn_over_the_open_menu() {
        let Some(mut s) = server(Some((640, 480))) else { return };
        let list = "keys list Controls\tThis game only|B\tBack\tA\tChange|A\tButton 1\t|Back to default\t\to|0";
        let grid = "keys board Key for A\tQ|B\tBack|4sQ\t4cW";
        // no menu open: nothing to draw over, the screen stays the game's
        assert!(run(&mut s, list).is_empty());
        assert_eq!((s.gpu.takes, s.gpu.shown.len()), (0, 0));
        run(&mut s, MENU);
        let n = s.gpu.shown.len();
        let front = |s: &Server<Fake>| s.gpu.bufs[*s.gpu.shown.last().unwrap()].clone();
        let mut seen = vec![front(&s)];
        for line in [list, grid, "keys board Key for A\tW|B\tBack|4.Q\t4bW"] {
            assert!(run(&mut s, line).is_empty());
            assert!(!seen.contains(&front(&s)), "{line}");
            seen.push(front(&s));
        }
        // back to a screen drawn before: the same picture, nothing left of the others
        run(&mut s, list);
        assert!(front(&s) == seen[1]);
        run(&mut s, MENU);
        assert!(front(&s) == seen[0]);
        assert_eq!(s.gpu.shown.len(), n + 5);
        // a broken line changes nothing
        run(&mut s, "keys board Key");
        assert_eq!(s.gpu.shown.len(), n + 5);
        assert_eq!(s.gpu.allocs, 4, "nothing new allocated");
        assert_eq!(run(&mut s, "menu -"), ["menu closed"]);
    }

    #[test]
    fn the_menu_is_made_at_the_first_open_if_the_screen_came_late() {
        let Some(mut s) = server(Some((64, 48))) else { return };
        assert_eq!(run(&mut s, MENU), ["menu ok"]);
        assert_eq!(s.gpu.allocs, 4);
    }

    #[test]
    fn failures_answer_fail_and_leave_the_screen_to_the_game() {
        let Some(mut s) = server(None) else { return };
        assert_eq!(run(&mut s, MENU), ["menu fail the game has no screen yet"]);
        s.gpu.screen = Some((64, 48));
        s.gpu.fail_alloc_at = Some(2);
        assert_eq!(run(&mut s, MENU), ["menu fail our buffer: Out of memory (os error 12)"]);
        assert!(!s.prepared() && s.gpu.bufs.is_empty(), "a half preparation is freed");
        s.gpu.fail_alloc_at = None;
        s.gpu.refuse_take = true;
        assert_eq!(run(&mut s, MENU), ["menu fail no process of the group has a DRM card open"]);
        assert_eq!(run(&mut s, "menu -"), ["menu closed"], "a close always answers");
        s.gpu.refuse_take = false;
        assert_eq!(run(&mut s, MENU), ["menu ok"]);
    }

    #[test]
    fn the_hint_goes_away_when_the_menu_opens_and_waits_while_it_is_open() {
        let Some(mut s) = server(Some((64, 48))) else { return };
        run(&mut s, "hint Fn+B\tMenu");
        assert!(matches!(s.gpu.overlays.last(), Some((Slot::Hint, Some(_)))));
        run(&mut s, MENU);
        assert_eq!(s.gpu.overlays.last(), Some(&(Slot::Hint, None)));
        let n = s.gpu.overlays.len();
        run(&mut s, "hint Fn+B\tMenu");
        assert_eq!(s.gpu.overlays.len(), n, "no hint over the menu");
        // the end of stdin gives everything back
        run(&mut s, "bar FPS 60");
        assert!(s.finish(), "the menu was open: the caller wakes the game up");
        assert_eq!(s.gpu.overlays.last(), Some(&(Slot::Bar, None)));
        assert_eq!(s.gpu.given_back, 1);
        // a second end (nothing open) asks for nothing
        assert!(!s.finish());
    }

    #[test]
    fn the_hint_is_a_box_in_the_middle_of_a_menu_buffer() {
        let Some(mut s) = server(Some((640, 480))) else { return };
        run(&mut s, "hint Fn+B\tMenu|Fn+Start\tEnd game");
        let Some((Slot::Hint, Some(p))) = s.gpu.overlays.last().cloned() else { panic!("{:?}", s.gpu.overlays) };
        assert!(s.menu_bufs.contains(&p.buf));
        assert_eq!((p.x as u32, p.y as u32), (p.src_x, p.src_y));
        assert_eq!((p.x as u32 * 2 + p.w, p.y as u32 * 2 + p.h), (640, 480), "centred");
    }

    fn px_at(s: &Server<Fake>, buf: usize, x: u32, y: u32) -> [u8; 4] {
        let o = (y * s.gpu.screen.unwrap().0 + x) as usize * 4;
        s.gpu.bufs[buf][o..o + 4].try_into().unwrap()
    }

    fn top(s: &Server<Fake>) -> Option<Pic> {
        s.gpu.overlays.iter().rev().find(|o| o.0 == Slot::Hint).expect("the hint's plane was used").1
    }

    #[test]
    fn level_lines_parse_like_retroarchs() {
        assert_eq!(parse_level("right 40 4db3ff"), Some((false, 40, 0x4db3ff, None)));
        assert_eq!(parse_level("left 100 FFFFFF"), Some((true, 100, 0xffffff, None)));
        assert_eq!(parse_level("left 250 ffffff"), Some((true, 100, 0xffffff, None)), "above 100 is 100");
        // the risk zone (2.4): two more words; a zone above 100 is none, as patch 0019
        assert_eq!(parse_level("left 80 ffffff 70 ffb74d"), Some((true, 80, 0xffffff, Some((70, 0xffb74d)))));
        assert_eq!(parse_level("left 80 ffffff 101 ffb74d"), Some((true, 80, 0xffffff, None)));
        for bad in ["", "up 40 ffffff", "right x ffffff", "right 40", "right 40 fff", "right 40 4db3fg", "right 40 4db3ff x", "right -1 ffffff",
                    "left 80 ffffff 70", "left 80 ffffff 70 ffb7", "left 80 ffffff x ffb74d", "left 80 ffffff 70 ffb74d x"] {
            assert_eq!(parse_level(bad), None, "{bad:?}");
        }
        assert_eq!((level_width(640), level_width(320), level_width(1280)), (5, 3, 10));
    }

    #[test]
    fn the_level_line_is_drawn_on_its_edge_and_goes_after_its_time() {
        let Some(mut s) = server(Some((640, 480))) else { return };
        assert_eq!(s.deadline(), None, "nothing to wait for");
        let t = Instant::now();
        run(&mut s, "level right 40 4db3ff");
        let p = top(&s).expect("shown");
        // 5 px on the right edge, in an even box of 6 (the inner column transparent)
        assert_eq!((p.x, p.y, p.w, p.h, p.src_x, p.src_y), (634, 0, 6, 480, 634, 0));
        assert!(s.menu_bufs.contains(&p.buf));
        assert_eq!(px_at(&s, p.buf, 634, 240), [0, 0, 0, 0]);
        // filled from the bottom: 40% of 480 = 192 rows in the color, the track above
        assert_eq!(px_at(&s, p.buf, 639, 479), [0xff, 0xb3, 0x4d, 0xff]);
        assert_eq!(px_at(&s, p.buf, 635, 288), [0xff, 0xb3, 0x4d, 0xff]);
        assert_eq!(px_at(&s, p.buf, 635, 287), premul(LEVEL_TRACK, 77));
        assert_eq!(px_at(&s, p.buf, 639, 0)[3], 77);
        let end = s.deadline().expect("a line ends on its own");
        assert!(end >= t + LEVEL_SHOWN && end <= Instant::now() + LEVEL_SHOWN);
        // not yet: nothing changes
        let n = s.gpu.overlays.len();
        s.expire(end - Duration::from_millis(1));
        assert_eq!(s.gpu.overlays.len(), n);
        // a new key renews it; the brightness goes on the left edge
        run(&mut s, "level left 65 ffffff");
        let p = top(&s).unwrap();
        assert_eq!((p.x, p.w, p.h), (0, 6, 480));
        assert_eq!(px_at(&s, p.buf, 4, 479), [0xff; 4]);
        assert_eq!(px_at(&s, p.buf, 5, 479), [0, 0, 0, 0]);
        s.expire(s.deadline().unwrap());
        assert_eq!(top(&s), None, "gone after its time");
        assert_eq!(s.deadline(), None);
        // nothing new allocated for it
        assert_eq!(s.gpu.allocs, 4);
    }

    #[test]
    fn the_brightness_line_shows_the_risk_zone_from_its_percent_up() {
        // launcher-adjustments 2.4 (GA36, backlight_warn 8): the zone from 70% up, amber
        let Some(mut s) = server(Some((640, 480))) else { return };
        let amber = 0xffb74d;
        run(&mut s, "level left 90 ffffff 70 ffb74d");
        let p = top(&s).expect("shown");
        assert_eq!((p.x, p.w, p.h), (0, 6, 480), "the same box: nothing moves");
        // 90% of 480 = 432 rows filled (from y 48), the zone above 70% = 336 rows (y < 144)
        assert_eq!(px_at(&s, p.buf, 2, 479), [0xff; 4], "the fill under the zone");
        assert_eq!(px_at(&s, p.buf, 2, 144), [0xff; 4]);
        assert_eq!(px_at(&s, p.buf, 2, 143), premul(amber, 255), "the fill in the zone");
        assert_eq!(px_at(&s, p.buf, 2, 48), premul(amber, 255));
        assert_eq!(px_at(&s, p.buf, 2, 47), premul(amber, LEVEL_RISK_ALPHA), "the track in the zone");
        assert_eq!(px_at(&s, p.buf, 2, 0), premul(amber, LEVEL_RISK_ALPHA));
        assert_eq!(px_at(&s, p.buf, 5, 100), [0, 0, 0, 0], "the extra column stays clear");
        // under the zone: the fill and the faint track as before, the zone still tinted
        run(&mut s, "level left 50 ffffff 70 ffb74d");
        let p = top(&s).unwrap();
        assert_eq!(px_at(&s, p.buf, 2, 240), [0xff; 4]);
        assert_eq!(px_at(&s, p.buf, 2, 239), premul(LEVEL_TRACK, LEVEL_TRACK_ALPHA));
        assert_eq!(px_at(&s, p.buf, 2, 144), premul(LEVEL_TRACK, LEVEL_TRACK_ALPHA));
        assert_eq!(px_at(&s, p.buf, 2, 143), premul(amber, LEVEL_RISK_ALPHA));
        // without the zone words (the R36S): no amber anywhere on the line
        run(&mut s, "level left 90 ffffff");
        let p = top(&s).unwrap();
        for y in [0, 47, 48, 143, 479] {
            let c = px_at(&s, p.buf, 2, y);
            assert!(c == [0xff; 4] || c == premul(LEVEL_TRACK, LEVEL_TRACK_ALPHA), "y {y}: {c:?}");
        }
        assert_eq!(s.gpu.allocs, 4, "nothing new allocated");
    }

    #[test]
    fn the_level_line_shares_the_plane_with_the_hint_and_leaves_the_bar_alone() {
        let Some(mut s) = server(Some((640, 480))) else { return };
        run(&mut s, "bar FPS 60");
        run(&mut s, "hint Fn+B\tMenu|Fn+Start\tEnd game");
        let hint = top(&s).unwrap();
        run(&mut s, "level right 50 4db3ff");
        // one box around both, from the hint's left to the right edge, the full height
        let both = top(&s).unwrap();
        assert_eq!((both.x as u32, both.y, both.x as u32 + both.w, both.h), (hint.x as u32, 0, 640, 480));
        let mid = (hint.x as u32 + hint.w / 2, hint.y as u32 + hint.h / 2);
        assert!(px_at(&s, both.buf, mid.0, mid.1)[3] >= 200, "the hint's panel");
        assert_eq!(px_at(&s, both.buf, hint.x as u32 + hint.w + 2, 10), [0, 0, 0, 0], "transparent between them");
        assert_eq!(px_at(&s, both.buf, 639, 479), [0xff, 0xb3, 0x4d, 0xff]);
        // the bar goes on renewing on its own plane meanwhile
        run(&mut s, "bar FPS 59");
        assert!(matches!(s.gpu.overlays.last(), Some((Slot::Bar, Some(_)))));
        // the line goes: the hint alone again, as before
        s.expire(Instant::now() + LEVEL_SHOWN);
        let after = top(&s).unwrap();
        assert_eq!((after.x, after.y, after.w, after.h), (hint.x, hint.y, hint.w, hint.h));
        // the hint goes while a line shows: the line alone
        run(&mut s, "level left 20 ffffff");
        run(&mut s, "hint -");
        let p = top(&s).unwrap();
        assert_eq!((p.x, p.w, p.h), (0, 6, 480));
        s.expire(Instant::now() + LEVEL_SHOWN);
        assert_eq!(top(&s), None);
        assert!(!s.gpu.overlays.iter().any(|o| o.0 == Slot::Bar && o.1.is_none()), "the bar was never taken away");
        assert_eq!(s.gpu.allocs, 4);
    }

    #[test]
    fn no_level_line_over_the_menu() {
        let Some(mut s) = server(Some((64, 48))) else { return };
        run(&mut s, "level right 50 4db3ff");
        assert!(top(&s).is_some());
        // the menu takes the line away with the hint, and none comes while it is open
        run(&mut s, MENU);
        assert_eq!(top(&s), None);
        assert_eq!(s.deadline(), None, "no timer left behind");
        let n = s.gpu.overlays.len();
        run(&mut s, "level left 50 ffffff");
        assert_eq!(s.gpu.overlays.len(), n);
        assert_eq!(s.deadline(), None);
        run(&mut s, "menu -");
        // broken lines draw nothing
        run(&mut s, "level up 50 ffffff");
        assert_eq!(s.gpu.overlays.len(), n);
        // the end of stdin takes a line away
        run(&mut s, "level right 10 4db3ff");
        s.finish();
        assert_eq!(top(&s), None);
        assert_eq!(s.deadline(), None);
    }

    #[test]
    fn the_notice_is_a_card_at_the_bottom_left_gone_after_its_time() {
        let Some(mut s) = server(Some((640, 480))) else { return };
        assert_eq!(s.deadline(), None);
        let t = Instant::now();
        run(&mut s, "note ok 2000 Estado gravado|Slot 1 · 21:40|");
        let p = top(&s).expect("shown");
        assert!(s.menu_bufs.contains(&p.buf));
        // design-das-telas.md: x 12, y 409.2, 58.8 high (even box)
        assert_eq!((p.x, p.y, p.h, p.src_x, p.src_y), (12, 408, 60, 12, 408));
        assert!(p.w > 150 && p.w <= 384, "{}", p.w);
        assert_eq!(px_at(&s, p.buf, 12, 408)[3], 0, "the rounded corner is transparent");
        assert_eq!(px_at(&s, p.buf, 13, 438), [(ACCENT_B), (ACCENT_G), (ACCENT_R), 0xff], "the stripe");
        let end = s.deadline().unwrap();
        assert!(end >= t + Duration::from_millis(2000) && end <= Instant::now() + Duration::from_millis(2000));
        // a new notice replaces it (one notice, no queue) and restarts its time
        run(&mut s, "note slot 1500 ◀ Slot 2 ▶|Vazio|");
        let end2 = s.deadline().unwrap();
        assert!(end2 < end, "1.5 s from now is before the 2 s of the first one");
        s.expire(end2);
        assert_eq!(top(&s), None, "gone after its time");
        assert_eq!(s.deadline(), None);
        // a failure: the warning stripe
        run(&mut s, "note fail 3000 Nada para carregar|Slot 6 · vazio|");
        let p = top(&s).unwrap();
        assert_eq!(px_at(&s, p.buf, 13, 438), [0x80, 0x8a, 0xff, 0xff]);
        run(&mut s, "note -");
        assert_eq!(top(&s), None);
        assert_eq!(s.gpu.allocs, 4, "nothing allocated for it");
    }

    const ACCENT_R: u8 = (draw::ACCENT >> 16) as u8;
    const ACCENT_G: u8 = (draw::ACCENT >> 8) as u8;
    const ACCENT_B: u8 = draw::ACCENT as u8;

    #[test]
    fn the_menu_hides_the_notice_and_none_comes_over_it() {
        let Some(mut s) = server(Some((640, 480))) else { return };
        run(&mut s, "note ok 2000 Estado gravado|Slot 1 · 21:40|");
        assert!(top(&s).is_some());
        run(&mut s, MENU);
        assert_eq!(top(&s), None);
        assert_eq!(s.deadline(), None, "no timer left behind");
        let n = s.gpu.overlays.len();
        run(&mut s, "note fail 3000 Nada para carregar|Slot 6 · vazio|");
        assert_eq!(s.gpu.overlays.len(), n, "not over the menu");
        run(&mut s, "menu -");
        assert_eq!(s.deadline(), None, "and not later either");
        // broken lines draw nothing
        run(&mut s, "note maybe 2000 A|B|");
        run(&mut s, "note ok 2000");
        assert_eq!(s.gpu.overlays.len(), n);
    }

    #[test]
    fn the_notice_shares_the_plane_with_the_hint() {
        let Some(mut s) = server(Some((640, 480))) else { return };
        run(&mut s, "hint Fn+B\tMenu|Fn+Start\tEnd game");
        let hint = top(&s).unwrap();
        run(&mut s, "note slot 1500 ◀ Slot 3 ▶|Vazio|");
        let both = top(&s).unwrap();
        // one box from the notice's left to the hint's right, down to the notice's bottom
        assert_eq!((both.x, both.y as u32), (12, hint.y as u32));
        assert_eq!(both.y as u32 + both.h, 468);
        assert_eq!(both.x as u32 + both.w, (hint.x as u32 + hint.w).max(both.x as u32 + both.w));
        assert_eq!(px_at(&s, both.buf, 13, 300), [0, 0, 0, 0], "transparent above the notice");
        // the hint goes: the notice alone
        run(&mut s, "hint -");
        let p = top(&s).unwrap();
        assert_eq!((p.x, p.y, p.h), (12, 408, 60));
    }

    #[test]
    fn a_refused_bar_is_logged_once_and_tried_again() {
        let Some(mut s) = server(Some((64, 48))) else { return };
        s.gpu.refuse_overlay = true;
        run(&mut s, "bar FPS 60");
        run(&mut s, "bar FPS 59");
        assert!(s.last_err[0].as_deref().unwrap().contains("Invalid argument"));
        s.gpu.refuse_overlay = false;
        run(&mut s, "bar FPS 58");
        assert!(s.last_err[0].is_none());
        assert_eq!(s.bar_front.map(|i| s.bar_bufs[i]), s.gpu.overlays.last().and_then(|o| o.1).map(|p| p.buf));
    }
}
