//! `lume-menu --loading load|exit|power [--over PID] [--reboot]`: a loading screen between two
//! programs (launcher-adjustments 5.3, P-100), so the screen never goes black between them.
//!
//! ```text
//! load   started by lume-ui right before it exits to open a game (--over its own pid): the
//!        game's cover, name and console and the steps of `load`, until the game draws
//! exit   started by lume-run when a game is asked to end, or ends (--over the game's pid):
//!        the same head and the steps of `exit`, until the launcher draws
//! power  started by lume-ui right before it exits to power off or restart (--over its own
//!        pid, --reboot): the power symbol and the steps of `power`, until the end
//! ```
//!
//! One buffer of ours, drawn in software ([`crate::loading`]) in the theme's colors
//! (`screen-colors`) and the launcher's language, shown full screen:
//!
//! - while a program holds the screen (the DRM master), through a duplicate of its master file
//!   (pidfd_getfd, as the Lume menu does), closed at once, so the program that comes next can
//!   become the master;
//! - while nobody holds it (the program before closed its card and the screen went dark),
//!   through a file of ours opened as the master, which gives the master up right after.
//!
//! The framebuffer stays on the screen after the program that held it ends, because it is
//! ours, and it stays until another program puts its own picture there: then this one leaves
//! (and frees its buffer). `exit` waits instead while the game still draws after it was asked
//! to end, and takes the screen again once the game is gone. A new step is drawn into the same
//! buffer, in place (the band of the bar and its lines): nothing else is drawn, and the
//! process sleeps on an inotify watch of the progress folder and a look at the screen every
//! `LOOK` (an ioctl). While a step runs the bar fills smoothly with the clock (task 16.7):
//! each turn, at most every `SMOOTH_FRAME` (10 a second), the bar's rows alone are drawn
//! again when the fill moved a quarter pixel or more ([`redraw`]); a state that ended (done,
//! full; fail) is drawn once and nothing moves after it. Each kind gives up after a limit (none
//! for power: the console ends).
//!
//! The screen only leaves with the bar full (task 16.9): when the wait ends (the task done,
//! or the game's first frame), the bar runs from where it is to full in `FINISH_MS` (0.25 s),
//! a frame every `FINISH_FRAME`. The next picture must not show before that:
//!
//! - `load`: ours is also on a free overlay plane (XRGB8888, through the master file, with the
//!   picture itself), so the game's first frames land on the primary plane under it
//!   (`Seen::Covered`); the screen leaves once the full bar was on the screen `FULL_SHOWN`,
//!   and our framebuffer removed at the exit takes the overlay off. Without a free plane, as
//!   before: the game's frame ends it at once.
//! - `exit` and `power`: the program after waits itself (the launcher holds its first frame,
//!   the session its power off) for the run, which starts at the time of the done write.
//!
//! Prints `loading ok` once the picture is on the screen (lume-ui waits for it before it
//! exits), or `loading fail WHY`.

use std::os::fd::AsRawFd;
use std::time::{Duration, Instant};

use lume_core::loading::{self, Colors, GameInfo, Screen};
use lume_core::progress::{self, Progress, Reader, Update};

use crate::draw::{Fonts, Image};
use crate::drm::{self, Buffer, Card, Display, GameFile, XRGB8888};

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Kind {
    Load,
    Exit,
    Power,
}

impl Kind {
    pub fn parse(s: &str) -> Option<Kind> {
        Some(match s {
            "load" => Kind::Load,
            "exit" => Kind::Exit,
            "power" => Kind::Power,
            _ => return None,
        })
    }

    /// The progress task of the screen.
    pub fn task(self) -> &'static str {
        match self {
            Kind::Load => "load",
            Kind::Exit => "exit",
            Kind::Power => "power",
        }
    }

    /// How long the screen may stay at most (the game's first frame is given up on after 60 s
    /// by lume-run; the end of a game waits for its save, the game-end hook and the launcher).
    pub fn limit(self) -> Option<Duration> {
        match self {
            Kind::Load => Some(Duration::from_secs(75)),
            Kind::Exit => Some(Duration::from_secs(45)),
            Kind::Power => None,
        }
    }
}

/// What the screen shows now.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Seen {
    Ours,
    /// another program's picture on the primary plane, under ours on the overlay (the game's
    /// first frames while the bar runs to full, task 16.9): nobody sees it yet
    Covered,
    /// another program's picture
    Other,
    /// nothing (the CRTC off: the program before closed its card)
    Dark,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Next {
    Stay,
    /// put ours on the screen again
    Retake,
    Leave,
}

/// What to do after a look at the screen: ours stays; a dark screen gets ours again; another
/// picture is the next program's, so this one leaves; except at the end of a game while the
/// game still runs: a game that still draws after it was asked to end keeps its picture (no
/// fight over the screen, which would flicker), and the screen comes back when the game is
/// gone (dark, then ours). The game's picture under our overlay (task 16.9) waits for the bar:
/// this screen leaves once the full bar has been on the screen (`full`), never before.
pub fn next(kind: Kind, seen: Seen, owner_alive: bool, full: bool) -> Next {
    match seen {
        Seen::Ours => Next::Stay,
        Seen::Dark => Next::Retake,
        Seen::Covered if full => Next::Leave,
        Seen::Covered => Next::Stay,
        Seen::Other if kind == Kind::Exit && owner_alive => Next::Stay,
        Seen::Other => Next::Leave,
    }
}

/// The steps of a game's opening without the time away.
const LOAD_STEPS: u32 = 3;

/// When the last run of the bar starts (task 16.9), on the uptime clock in ms; None while the
/// wait goes on. The task ended done: from the time of that write (the program that waits for
/// this screen, the launcher after a game or the session powering off, counts from it too).
/// The next program's picture came under our overlay first (a game's first frame before
/// lume-run wrote done): from now. A failed task has no run (it stops at its number).
///
/// A game that lives by the clock has one step more, the time away (tamagotchi-core D4), and
/// RetroArch puts a black picture on the screen before it: only done ends that wait. It
/// was black for up to 40 s (2026-12-27).
pub fn finish_start(p: &Progress, seen: Seen, now_ms: u64) -> Option<u64> {
    if p.state == progress::State::Done {
        Some((p.t * 10).min(now_ms))
    } else if seen == Seen::Covered && p.state == progress::State::Run && p.total <= LOAD_STEPS {
        Some(now_ms)
    } else {
        None
    }
}

use lume_core::loading::FULL_SHOWN;

/// A file of the task written before this screen started is another run's (the last game's
/// `load`): only what was written from `since` (uptime, centiseconds, less a second of slack)
/// is shown.
pub fn fresh(p: &Progress, since_cs: u64) -> bool {
    p.t + 100 >= since_cs
}

/// How often the screen is looked at.
const LOOK: Duration = Duration::from_millis(100);

/// What one turn of the loop draws, from the lines on the screen (`drawn`) and the lines of now.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Redraw {
    Nothing,
    /// only the bar: a frame of the smooth bar by steps (task 16.7), the texts the same
    Fill,
    /// the bar and the lines under it: a new step, a new state, or a frame of the
    /// indeterminate bar
    Band,
}

/// The fill's end on the screen, in quarter pixels of a bar `bar_w` wide: a smaller move is
/// not drawn (a slow step does not cost a frame every turn).
fn fill_q(fill: Option<f32>, bar_w: f32) -> Option<i64> {
    fill.map(|f| (f * bar_w * 4.0).round() as i64)
}

/// What to draw now: the texts changed or the bar is indeterminate, the band; only the fill
/// moved by a quarter pixel or more, the bar; else nothing (a state that ended, done or fail,
/// is drawn once and then stays: nothing moves any more).
pub fn redraw(drawn: &loading::Lines, now: &loading::Lines, bar_w: f32) -> Redraw {
    if now.fill.is_none() || (now.text.as_str(), now.num.as_str(), now.bytes.as_str()) != (drawn.text.as_str(), drawn.num.as_str(), drawn.bytes.as_str()) || drawn.fill.is_none() {
        Redraw::Band
    } else if fill_q(now.fill, bar_w) != fill_q(drawn.fill, bar_w) {
        Redraw::Fill
    } else {
        Redraw::Nothing
    }
}

/// How long the loop sleeps (an inotify event wakes it earlier): during the last run of the
/// bar (`finish_left`, task 16.9) its next frame, the last one right at its end; the full bar
/// waiting to be seen under a covered picture, FULL_SHOWN; a frame of the indeterminate bar, a
/// frame of the smooth bar while a step runs, else the next look at the screen.
pub fn wait(lines: &loading::Lines, finish_left: Option<Duration>, covered: bool) -> Duration {
    if let Some(left) = finish_left {
        if !left.is_zero() {
            return loading::FINISH_FRAME.min(left).max(Duration::from_millis(1));
        }
        if covered {
            return FULL_SHOWN;
        }
    }
    if lines.fill.is_none() {
        loading::INDET_FRAME
    } else if lines.moving {
        loading::SMOOTH_FRAME.min(LOOK)
    } else {
        LOOK
    }
}

/// The power screen copied into the fbdev buffer as well (task 16.6). At the end of a power off
/// the shutdown kills this process; with no DRM master left, the kernel shows the fbdev buffer
/// again, which held the boot splash ("Opening the launcher 4/4" over the power screen, GA36,
/// 2026-12-12). With our picture there, the last thing on the screen is our last step. `sys` is
/// the fbdev's sysfs folder (virtual_size, bits_per_pixel, stride, pan), `dev` its device; only
/// a 32-bit buffer as wide and as tall as the frame (XRGB8888 both) is written. Only the frame's
/// `rows` are written: a frame of the smooth bar (task 16.7) writes the bar's rows alone, so
/// the fbdev always holds the last picture on the screen.
pub fn mirror_fbdev(sys: &std::path::Path, dev: &std::path::Path, frame: &[u8], w: usize, h: usize, rows: std::ops::Range<usize>) -> Result<(), String> {
    use std::os::unix::fs::FileExt;
    let read = |f: &str| std::fs::read_to_string(sys.join(f)).map(|s| s.trim().to_string()).map_err(|e| format!("{f}: {e}"));
    let pair = |s: String| -> Option<(usize, usize)> {
        let (a, b) = s.split_once(',')?;
        Some((a.trim().parse().ok()?, b.trim().parse().ok()?))
    };
    let (vw, vh) = pair(read("virtual_size")?).ok_or("virtual_size: not W,H")?;
    let bpp: usize = read("bits_per_pixel")?.parse().map_err(|_| "bits_per_pixel: not a number")?;
    let stride: usize = read("stride")?.parse().map_err(|_| "stride: not a number")?;
    let (px, py) = read("pan").ok().and_then(pair).unwrap_or((0, 0));
    if bpp != 32 || vw < px + w || vh < py + h || stride < vw * 4 {
        return Err(format!("{vw}x{vh} at {px},{py}, {bpp} bits: not the frame's {w}x{h} XRGB8888"));
    }
    let f = std::fs::OpenOptions::new().write(true).open(dev).map_err(|e| format!("{}: {e}", dev.display()))?;
    for y in rows.start.min(h)..rows.end.min(h) {
        let at = ((py + y) * stride + px * 4) as u64;
        f.write_all_at(&frame[y * w * 4..(y + 1) * w * 4], at).map_err(|e| format!("write: {e}"))?;
    }
    Ok(())
}

fn say(s: &str) {
    use std::io::Write;
    let mut out = std::io::stdout().lock();
    let _ = writeln!(out, "{s}");
    let _ = out.flush();
}

struct Holder {
    /// before the card: a buffer is freed through its file
    buf: Buffer,
    card: Card,
    display: Display,
    /// the owner's process group (the program on the screen when we started)
    pgid: Option<i32>,
    last_master: Option<(i32, i32)>,
    /// put ours on an overlay plane as well (the game opening, task 16.9)
    want_cover: bool,
    /// the overlay plane ours is on
    cover: Option<u32>,
}

impl Holder {
    fn look(&self) -> Seen {
        let ours = self.buf.fb(XRGB8888);
        match drm::crtc_fb(self.card.raw(), self.display.crtc) {
            0 => Seen::Dark,
            fb if fb == ours => Seen::Ours,
            _ if self.cover.is_some_and(|p| drm::plane_fb(self.card.raw(), p) == ours) => Seen::Covered,
            _ => Seen::Other,
        }
    }

    fn owner_alive(&self) -> bool {
        self.pgid.is_some_and(|g| !drm::group_members(g).is_empty())
    }

    /// Ours on the screen: through the owner's master file while it has one, else as the
    /// master ourselves (nobody holds the screen). Err when neither is possible now.
    fn show(&mut self) -> Result<(), String> {
        let fb = self.buf.fb(XRGB8888);
        if let Some(g) = self.pgid {
            if let Ok(f) = GameFile::find(g, Some(&self.card), &mut self.last_master) {
                let r = drm::show_full(f.raw(), &self.display, fb).map_err(|e| format!("SETCRTC through the owner: {e}"));
                if r.is_ok() {
                    self.put_cover(f.raw());
                }
                return r;
            }
        }
        let Some(master) = self.card.open_master() else { return Err("another program holds the screen".into()) };
        let r = drm::show_full(master.as_raw_fd(), &self.display, fb).map_err(|e| format!("SETCRTC as the master: {e}"));
        if r.is_ok() {
            self.put_cover(master.as_raw_fd());
        }
        drm::drop_master(master.as_raw_fd());
        r
    }

    /// Ours on an overlay plane too, through the master file `fd`, when this screen wants it
    /// (task 16.9). Without a plane the screen works as before: the game's first frame ends it.
    fn put_cover(&mut self, fd: std::os::fd::RawFd) {
        if !self.want_cover {
            return;
        }
        let fb = self.buf.fb(XRGB8888);
        if self.cover.is_some_and(|p| drm::plane_fb(fd, p) == fb) {
            return;
        }
        match drm::cover(fd, &self.display, fb) {
            Ok(p) => {
                self.cover = Some(p);
                eprintln!("lume-menu: loading over plane {p}: the next picture comes under the full bar");
            }
            Err(e) => {
                self.cover = None;
                eprintln!("lume-menu: loading without an overlay ({e}): the next picture ends it at once");
            }
        }
    }
}

/// An inotify watch of the progress folder (None without the folder: only the looks).
fn watch(dir: &std::path::Path) -> Option<std::os::fd::OwnedFd> {
    use std::os::fd::FromRawFd;
    let fd = unsafe { libc::inotify_init1(libc::IN_CLOEXEC | libc::IN_NONBLOCK) };
    if fd < 0 {
        return None;
    }
    let fd = unsafe { std::os::fd::OwnedFd::from_raw_fd(fd) };
    let c = std::ffi::CString::new(dir.as_os_str().as_encoded_bytes()).ok()?;
    (unsafe { libc::inotify_add_watch(fd.as_raw_fd(), c.as_ptr(), libc::IN_MOVED_TO | libc::IN_CLOSE_WRITE | libc::IN_DELETE) } >= 0).then_some(fd)
}

pub fn run(kind: Kind, over: Option<i32>, reboot: bool) -> std::process::ExitCode {
    let fail = |why: &str| {
        say(&format!("loading fail {why}"));
        eprintln!("lume-menu: loading {}: {why}", kind.task());
        std::process::ExitCode::from(3)
    };
    // never keep the card's partition busy (the power screen outlives its unmounting)
    let _ = std::env::set_current_dir("/");
    let started = Instant::now();
    let since = progress::uptime_cs();
    // the faces are parsed in their own threads (the slow part, task 16.4) while this one opens
    // the card and makes the buffer; no screen here draws the bold face
    let pending = Fonts::start(false);
    let colors = Colors::load(&loading::colors_path());
    let lang = lume_core::gametext::language(&lume_core::paths::card());
    let runtime = lume_core::paths::runtime();
    let (screen, cover) = match kind {
        Kind::Power => (Screen::Power { reboot }, None),
        _ => {
            let g = GameInfo::load(&runtime).unwrap_or_default();
            (Screen::Game { name: g.name, system: g.system, mark: g.mark }, g.cover)
        }
    };
    let pgid = over.map(|p| match unsafe { libc::getpgid(p) } {
        g if g > 0 => g,
        _ => p,
    });
    let card = pgid.and_then(Card::of_group).or_else(Card::with_screen);
    let Some(card) = card else { return fail("no DRM card with a screen") };
    let Some(display) = card.display() else { return fail("no connected screen") };
    let (w, h) = display.size();
    let buf = match Buffer::new(&card, w, h) {
        Ok(b) => b,
        Err(e) => return fail(&format!("our buffer: {e}")),
    };
    // the game opening: its first frames come under ours until the bar is full (task 16.9);
    // the launcher and the session wait for the bar themselves (exit, power)
    let mut h_ = Holder { buf, card, display, pgid, last_master: None, want_cover: kind == Kind::Load, cover: None };
    let card_ms = started.elapsed().as_millis();
    let Some(mut fonts) = pending.finish() else { return fail("no font in /usr/share/lume/fonts") };
    // the only text here that is not one of ours
    if let Screen::Game { name, system, .. } = &screen {
        fonts.cover(name);
        fonts.cover(system);
    }
    let fonts_ms = started.elapsed().as_millis();
    let dir = progress::dir();
    let mut reader = Reader::new(&dir, kind.task());
    // the first step runs from when this screen started (the task has not written yet)
    let mut current = loading::first(kind.task(), since);
    reader.poll();
    if let Some(p) = reader.current().filter(|p| fresh(p, since)) {
        current = p.clone();
    }
    let (w, h) = (w as usize, h as usize);
    let mut frame = vec![0u8; w * h * 4];
    let l = loading::layout(screen.kind(), w as f32, h as f32);
    let mut lines = loading::lines(&current, &lang, kind.task(), progress::uptime_cs());
    {
        let mut img = Image { px: &mut frame, w, h, pitch: w * 4 };
        crate::loading::paint(&mut img, &fonts, &colors, &screen, &lines, &lang, 0.0, cover.as_ref());
    }
    let copy = |h_: &mut Holder, frame: &[u8], rows: std::ops::Range<usize>| {
        let pitch = h_.buf.pitch;
        let px = h_.buf.pixels();
        for y in rows {
            px[y * pitch..y * pitch + w * 4].copy_from_slice(&frame[y * w * 4..(y + 1) * w * 4]);
        }
    };
    // the power screen also into the fbdev buffer (task 16.6): what the kernel shows at the end
    let mirror = |frame: &[u8], rows: std::ops::Range<usize>| {
        if kind == Kind::Power {
            if let Err(e) = mirror_fbdev(std::path::Path::new("/sys/class/graphics/fb0"), std::path::Path::new("/dev/fb0"), frame, w, h, rows) {
                eprintln!("lume-menu: loading power: fbdev not written: {e}");
            }
        }
    };
    copy(&mut h_, &frame, 0..h);
    if let Err(e) = h_.show() {
        return fail(&e);
    }
    mirror(&frame, 0..h);
    say("loading ok");
    eprintln!(
        "lume-menu: loading {} shown in {} ms (card and buffer {card_ms} ms, fonts {fonts_ms} ms)",
        kind.task(),
        started.elapsed().as_millis()
    );
    let inotify = watch(&dir);
    let indet_since = Instant::now();
    let mut buf = [0u8; 1024];
    let band_rows = (l.bar.y.floor().max(0.0) as usize).min(h)..(l.bytes.bottom().ceil().max(0.0) as usize).min(h);
    let fill_rows = crate::loading::bar_rows(&l, h);
    // the last run of the bar (task 16.9) and when its full frame was drawn
    let mut finish: Option<loading::Finish> = None;
    let mut full_at: Option<Instant> = None;
    let mut seen = Seen::Ours;
    loop {
        let finish_left = finish.map(|f| f.left(progress::uptime_ms()));
        let mut p = libc::pollfd { fd: inotify.as_ref().map_or(-1, |f| f.as_raw_fd()), events: libc::POLLIN, revents: 0 };
        let r = unsafe { libc::poll(&mut p, 1, wait(&lines, finish_left, seen == Seen::Covered).as_millis() as i32) };
        if r > 0 {
            // drained: which file changed does not matter, the reader looks at ours
            while unsafe { libc::read(p.fd, buf.as_mut_ptr().cast(), buf.len()) } > 0 {}
        }
        if let Update::Changed(Some(p)) = reader.poll() {
            if fresh(&p, since) {
                current = p;
            }
        }
        seen = h_.look();
        let now_ms = progress::uptime_ms();
        if finish.is_none() {
            if let Some(start) = finish_start(&current, seen, now_ms) {
                finish = Some(loading::Finish::new(lines.fill, start));
                eprintln!("lume-menu: loading {}: the bar runs to full ({:?})", kind.task(), seen);
            }
        }
        // the smooth bar by steps moves with the clock (task 16.7): a frame of the bar alone
        // while a step runs; at the end, the last run to full (16.9), then nothing moves
        let mut now_lines = loading::lines(&current, &lang, kind.task(), progress::uptime_cs());
        if let Some(f) = finish {
            now_lines = f.apply(now_lines, now_ms);
        }
        let phase = loading::indet_phase(indet_since.elapsed());
        match redraw(&lines, &now_lines, l.bar.w) {
            Redraw::Nothing => {}
            Redraw::Fill => {
                lines = now_lines;
                let mut img = Image { px: &mut frame, w, h, pitch: w * 4 };
                crate::loading::paint_fill(&mut img, &colors, &l, lines.fill, phase);
                copy(&mut h_, &frame, fill_rows.clone());
                mirror(&frame, fill_rows.clone());
            }
            Redraw::Band => {
                lines = now_lines;
                let mut img = Image { px: &mut frame, w, h, pitch: w * 4 };
                crate::loading::paint_bar(&mut img, &fonts, &colors, &l, &lines, phase);
                copy(&mut h_, &frame, band_rows.clone());
                mirror(&frame, band_rows.clone());
            }
        }
        if full_at.is_none() && finish.is_some() && lines.fill == Some(1.0) {
            full_at = Some(Instant::now());
        }
        let full = full_at.is_some_and(|t| t.elapsed() >= FULL_SHOWN);
        match next(kind, seen, h_.owner_alive(), full) {
            Next::Stay => {}
            Next::Retake => {
                // nothing to do when it cannot (another program holds a dark screen): the next
                // look tries again
                let _ = h_.show();
            }
            Next::Leave => break,
        }
        if kind.limit().is_some_and(|lim| started.elapsed() >= lim) {
            eprintln!("lume-menu: loading {} given up after {} s", kind.task(), started.elapsed().as_secs());
            break;
        }
    }
    eprintln!("lume-menu: loading {} ended after {} ms", kind.task(), started.elapsed().as_millis());
    std::process::ExitCode::SUCCESS
}

#[cfg(test)]
mod tests {
    use super::*;
    use lume_core::progress::State;

    #[test]
    fn ours_stays_dark_is_taken_again_another_picture_ends_it() {
        for k in [Kind::Load, Kind::Exit, Kind::Power] {
            for full in [false, true] {
                assert_eq!(next(k, Seen::Ours, true, full), Next::Stay);
                assert_eq!(next(k, Seen::Dark, false, full), Next::Retake, "{k:?}: never a black screen while we wait");
                assert_eq!(next(k, Seen::Other, false, full), Next::Leave, "{k:?}: the next program drew");
            }
        }
        // the game opening draws its first frame with no overlay of ours: the load screen
        // leaves at once (nothing of ours is on the screen any more)
        assert_eq!(next(Kind::Load, Seen::Other, true, false), Next::Leave);
        // the game still draws while it ends: no fight (it would flicker); the screen is taken
        // again once the game is gone and the screen dark
        assert_eq!(next(Kind::Exit, Seen::Other, true, false), Next::Stay);
        assert_eq!(next(Kind::Exit, Seen::Dark, false, false), Next::Retake);
    }

    /// Task 16.9: the game's first frame comes under our overlay; the screen stays until the
    /// full bar has been on the screen, then leaves.
    #[test]
    fn a_covered_picture_waits_for_the_full_bar() {
        assert_eq!(next(Kind::Load, Seen::Covered, false, false), Next::Stay, "never before the full bar");
        assert_eq!(next(Kind::Load, Seen::Covered, false, true), Next::Leave);
    }

    /// Task 16.9: the last run starts at the time of the done write (the program waiting for
    /// this screen counts from it too), or when the game's frame came under ours first; never
    /// for a failed task; never in the future.
    #[test]
    fn the_last_run_starts_at_done_or_at_the_covered_picture() {
        let mut p = Progress::steps(3, 3, "ld_l3");
        p.t = 1_000;
        assert_eq!(finish_start(&p, Seen::Ours, 10_500), None, "still waiting");
        assert_eq!(finish_start(&p, Seen::Covered, 10_500), Some(10_500), "the game drew before lume-run wrote done");
        p.state = State::Done;
        p.t = 1_040;
        assert_eq!(finish_start(&p, Seen::Ours, 10_500), Some(10_400), "from the write");
        assert_eq!(finish_start(&p, Seen::Ours, 10_300), Some(10_300), "a clock behind the file: from now");
        p.state = State::Fail;
        assert_eq!(finish_start(&p, Seen::Covered, 10_500), None, "a failure has no run");
    }

    /// tamagotchi-core D4: RetroArch's black picture comes before the time away is lived; the
    /// screen stays over it until the first frame (done), before and during that step.
    #[test]
    fn the_time_away_is_not_a_black_screen() {
        let mut p = Progress::steps(3, 4, "ld_l3");
        p.t = 1_000;
        assert_eq!(finish_start(&p, Seen::Covered, 10_500), None, "the core has not said yet how long it takes");
        let mut p = Progress::steps(4, 4, "ld_away").with_expect(4_000);
        p.t = 1_100;
        assert_eq!(finish_start(&p, Seen::Covered, 40_000), None, "the time away is being lived");
        p.state = State::Done;
        p.t = 4_500;
        assert_eq!(finish_start(&p, Seen::Covered, 45_100), Some(45_000), "the first frame");
    }

    /// Task 16.9: the loop's turns at the end of a game opening, on a fake clock and screen:
    /// done arrives with the bar part way, the bar runs to full in FINISH_MS at FINISH_FRAME,
    /// the game's frame is covered all that time, and the screen leaves only after the full
    /// bar was drawn and shown. Nothing of the next screen before the full bar.
    #[test]
    fn the_game_is_not_seen_before_the_full_bar() {
        let bar_w = 384.0;
        let mut p = Progress::steps(3, 3, "ld_l3").with_expect(300);
        p.t = 1_000;
        let mut drawn = loading::lines(&p, "en", "load", 1_150);
        let before = drawn.fill.unwrap();
        assert!(before < 1.0);
        // lume-run writes done at the game's first frame, which lands under our overlay
        p.state = State::Done;
        p.t = 1_200;
        let mut now_ms = 12_000u64;
        let mut finish = None;
        let mut full_at: Option<u64> = None;
        let mut frames = 0;
        let mut left_at = None;
        for _ in 0..100 {
            let seen = Seen::Covered;
            if finish.is_none() {
                finish = finish_start(&p, seen, now_ms).map(|s| loading::Finish::new(drawn.fill, s));
            }
            let f = finish.unwrap();
            let l = f.apply(loading::lines(&p, "en", "load", now_ms / 10), now_ms);
            if redraw(&drawn, &l, bar_w) != Redraw::Nothing {
                assert!(l.fill >= drawn.fill, "only forward");
                drawn = l;
                frames += 1;
            }
            if full_at.is_none() && drawn.fill == Some(1.0) {
                full_at = Some(now_ms);
            }
            let full = full_at.is_some_and(|t| now_ms - t >= FULL_SHOWN.as_millis() as u64);
            if next(Kind::Load, seen, false, full) == Next::Leave {
                left_at = Some(now_ms);
                break;
            }
            assert!(drawn.fill.unwrap() < 1.0 || full_at.is_some());
            now_ms += wait(&drawn, Some(f.left(now_ms)), true).as_millis() as u64;
        }
        let (full_at, left_at) = (full_at.unwrap(), left_at.unwrap());
        assert_eq!(full_at, 12_000 + loading::FINISH_MS, "full right at the end of the run");
        assert!(left_at >= full_at + FULL_SHOWN.as_millis() as u64, "the full bar is seen before the game");
        assert!(left_at - 12_000 <= loading::FINISH_WAIT.as_millis() as u64, "never much longer: {} ms", left_at - 12_000);
        assert!(frames >= 5, "the run is drawn in frames: {frames}");
    }

    #[test]
    fn a_file_of_an_earlier_run_is_not_shown() {
        let mut p = Progress::steps(3, 3, "ld_l3");
        p.t = 5000;
        assert!(fresh(&p, 5000));
        assert!(fresh(&p, 5080), "written just before the screen started");
        assert!(!fresh(&p, 9000), "the last game's file");
    }

    /// Task 16.4: the start of a loading screen parses two faces (not the bold one) at the same
    /// time; the costs are printed (`--nocapture`) for the record, only the faces are checked.
    #[test]
    fn the_loading_screen_parses_two_faces_in_parallel() {
        let dir = std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("../../cache/tmp/fonts/usr/share/lume/fonts");
        if !dir.join("Roboto-Medium.ttf").exists() {
            eprintln!("skipped: no Roboto in cache/tmp/fonts");
            return;
        }
        let t = Instant::now();
        let all = Fonts::start_in(&dir, true).finish().unwrap();
        let all_ms = t.elapsed().as_secs_f32() * 1000.0;
        let t = Instant::now();
        let f = Fonts::start_in(&dir, false).finish().unwrap();
        let two_ms = t.elapsed().as_secs_f32() * 1000.0;
        let t = Instant::now();
        for n in ["Roboto-Regular.ttf", "Roboto-Medium.ttf", "Roboto-Bold.ttf"] {
            fontdue::Font::from_bytes(std::fs::read(dir.join(n)).unwrap(), fontdue::FontSettings::default()).unwrap();
        }
        let serial_ms = t.elapsed().as_secs_f32() * 1000.0;
        assert!(std::rc::Rc::ptr_eq(&f.bold, &f.medium), "no bold face read");
        assert!(!std::rc::Rc::ptr_eq(&f.regular, &f.medium));
        assert!(!std::rc::Rc::ptr_eq(&all.bold, &all.medium));
        let (w, h) = (640usize, 480usize);
        let mut frame = vec![0u8; w * h * 4];
        let screen = Screen::Game { name: "Sample game".into(), system: "Sample console".into(), mark: None };
        let t = Instant::now();
        let mut img = Image { px: &mut frame, w, h, pitch: w * 4 };
        crate::loading::paint(&mut img, &f, &Colors::default(), &screen, &loading::lines(&loading::first("load", 0), "en", "load", 0), "en", 0.0, None);
        let paint_ms = t.elapsed().as_secs_f32() * 1000.0;
        eprintln!("faces: 3 one after the other {serial_ms:.1} ms, 3 in parallel {all_ms:.1} ms, 2 in parallel {two_ms:.1} ms; first paint {paint_ms:.1} ms");
    }

    /// Task 16.6: the power screen lands in the fbdev buffer at its pan and stride; a buffer of
    /// another shape is left alone.
    #[test]
    fn the_power_screen_is_mirrored_into_the_fbdev_buffer() {
        let d = lume_core::testdir::TestDir::create("lume-menu-fbdev");
        let put = |f: &str, s: &str| std::fs::write(d.join(f), s).unwrap();
        // a 4x2 virtual buffer, stride 20 (4 bytes of padding a row), panned to row 1
        put("virtual_size", "4,3\n");
        put("bits_per_pixel", "32\n");
        put("stride", "20\n");
        put("pan", "0,1\n");
        let dev = d.join("fb0");
        std::fs::write(&dev, vec![0u8; 60]).unwrap();
        let frame: Vec<u8> = (1..=32).collect();
        mirror_fbdev(&d, &dev, &frame, 4, 2, 0..2).unwrap();
        let got = std::fs::read(&dev).unwrap();
        assert_eq!(&got[..20], &[0u8; 20], "row 0 is above the pan");
        assert_eq!(&got[20..36], &frame[..16]);
        assert_eq!(&got[36..40], &[0u8; 4], "the padding is kept");
        assert_eq!(&got[40..56], &frame[16..]);
        // a frame of the smooth bar (16.7): only its rows are written, the rest stays
        std::fs::write(&dev, vec![0u8; 60]).unwrap();
        mirror_fbdev(&d, &dev, &frame, 4, 2, 1..2).unwrap();
        let got = std::fs::read(&dev).unwrap();
        assert_eq!(&got[..40], &[0u8; 40], "row 0 of the frame not written");
        assert_eq!(&got[40..56], &frame[16..]);
        // 16 bits or a smaller buffer: an error, nothing written
        put("bits_per_pixel", "16\n");
        std::fs::write(&dev, vec![0u8; 60]).unwrap();
        assert!(mirror_fbdev(&d, &dev, &frame, 4, 2, 0..2).is_err());
        assert_eq!(std::fs::read(&dev).unwrap(), vec![0u8; 60]);
        put("bits_per_pixel", "32\n");
        assert!(mirror_fbdev(&d, &dev, &frame, 5, 2, 0..2).is_err());
        std::fs::remove_dir_all(&d).ok();
    }

    /// Task 16.7: the loop's turns over a step that runs, then its end. While the step runs the
    /// bar moves (a frame of the bar alone at most every SMOOTH_FRAME); done is drawn once,
    /// full; after it nothing is drawn and the loop only looks at the screen.
    #[test]
    fn the_smooth_bar_is_redrawn_only_while_a_step_runs() {
        let bar_w = 384.0;
        let mut p = Progress::steps(3, 3, "ld_p3").with_title("off1").with_expect(300);
        p.t = 10_000;
        let at = |p: &Progress, now: u64| loading::lines(p, "en", "power", now);
        let mut drawn = at(&p, 10_000);
        assert!(drawn.moving);
        assert_eq!(wait(&drawn, None, false), loading::SMOOTH_FRAME, "10 frames a second at most");
        assert!(wait(&drawn, None, false) >= Duration::from_millis(100));
        // a turn every 100 ms: each one moves the fill (a frame of the bar alone)
        let mut frames = 0;
        for now in (10_010..=10_300).step_by(10) {
            let l = at(&p, now);
            if redraw(&drawn, &l, bar_w) == Redraw::Fill {
                assert!(l.fill > drawn.fill, "only forward");
                assert_eq!((&l.text, &l.num), (&drawn.text, &drawn.num), "the texts stay");
                frames += 1;
                drawn = l;
            }
        }
        assert!(frames >= 25, "the bar moved {frames} times in 3 s");
        assert!(drawn.fill.unwrap() < 1.0, "never full while it runs");
        // long past its time, the slow end still moves now and then, never to full
        let late = at(&p, 1_000_000);
        assert!(late.fill.unwrap() < 1.0);
        // done: drawn once, full, then nothing
        p.state = State::Done;
        let done = at(&p, 10_400);
        assert_eq!(redraw(&drawn, &done, bar_w), Redraw::Fill);
        assert_eq!((done.fill, done.moving, done.num.as_str()), (Some(1.0), false, "3/3"));
        assert_eq!(wait(&done, None, false), LOOK);
        // after its last run (16.9) the full bar waits the same way, or FULL_SHOWN when the
        // next picture is already under it
        assert_eq!(wait(&done, Some(Duration::ZERO), false), LOOK);
        assert_eq!(wait(&done, Some(Duration::ZERO), true), FULL_SHOWN);
        assert_eq!(wait(&done, Some(Duration::from_millis(15)), true), Duration::from_millis(15), "the last frame right at the end");
        for now in [10_500, 11_000, 50_000] {
            assert_eq!(redraw(&done, &at(&p, now), bar_w), Redraw::Nothing, "nothing drawn after the end");
        }
        // a new step or the indeterminate bar redraws the band with its lines
        let mut next = Progress::steps(2, 3, "ld_e2");
        next.t = 10_000;
        assert_eq!(redraw(&at(&next, 10_000), &at(&p, 10_000), bar_w), Redraw::Band);
        let mut indet = Progress::steps(0, 0, "ld_wait");
        indet.bar = lume_core::progress::Bar::Indet;
        let il = at(&indet, 0);
        assert_eq!(redraw(&il, &il, bar_w), Redraw::Band);
        assert_eq!(wait(&il, None, false), loading::INDET_FRAME);
    }

    /// The first picture before the task wrote: step 1 from when the screen started, so the
    /// bar starts empty and moves, never at an old uptime's share.
    #[test]
    fn the_first_step_runs_from_the_start_of_the_screen() {
        let since = 123_456;
        let first = loading::first("power", since);
        let l = loading::lines(&first, "en", "power", since);
        assert_eq!((l.fill, l.num.as_str(), l.moving), (Some(0.0), "1/3", true));
        let later = loading::lines(&first, "en", "power", since + first.expected_cs("power"));
        assert!(later.fill.unwrap() > 0.2 && later.fill.unwrap() < 1.0 / 3.0);
    }

    #[test]
    fn kinds_and_limits() {
        assert_eq!(Kind::parse("load").map(Kind::task), Some("load"));
        assert_eq!(Kind::parse("exit").map(Kind::task), Some("exit"));
        assert_eq!(Kind::parse("power").map(Kind::task), Some("power"));
        assert_eq!(Kind::parse("boot"), None, "the boot screen is the splash (11.2)");
        // past lume-run's own limit for the first frame (60 s)
        assert!(Kind::Load.limit().unwrap() > Duration::from_secs(60));
        assert_eq!(Kind::Power.limit(), None);
    }
}
