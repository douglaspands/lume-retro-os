//! The loading screens the launcher draws itself (launcher-adjustments 5.3, P-100), through
//! the Canvas: the long tasks while they run (screen 5: the card's check and TRIM, the game
//! lists, an update received, the migrations), and the last frame before it leaves for a game
//! or to power off (screens 2 and 4), which `lume-menu --loading` then keeps on the screen
//! until the next program draws. The layout, the texts and the lines under the bar are
//! lume_core::loading's, the same as lume-menu's painter: the two draw the same rectangles.
//!
//! Also here: the watch of the long tasks' progress files (`watch_tasks`), the end of the
//! `exit` task at the launcher's first frame, and the hand-over to `lume-menu --loading`.

use std::path::Path;
use std::time::Duration;

use lume_core::loading::{self, Area, Lines, Screen};
use lume_core::progress::{self, Bar, Label, Progress, Reader, State};

use crate::canvas::{Align, Canvas, Color, Rect, TextureId};
use crate::theme::Theme;

fn rect(a: Area) -> Rect {
    Rect::new(a.x.round() as i32, a.y.round() as i32, a.w.round() as i32, a.h.round() as i32)
}

/// The top of a line of `px` centred in its line box.
fn line_top(a: Area, px: f32) -> i32 {
    (a.y + (a.h - px) / 2.0).round() as i32
}

/// The theme's colors of these screens, for the drawers that do not read themes.
pub fn colors(th: &Theme) -> loading::Colors {
    let hex = |k: &str| {
        let c = th.color(k);
        (c.r as u32) << 16 | (c.g as u32) << 8 | c.b as u32
    };
    loading::Colors { bg: hex("bg"), fg: hex("fg"), muted: hex("muted"), accent: hex("accent"), tile: hex("tile_bg_opaque"), icon_bg: hex("icon_bg") }
}

/// A whole loading screen: the head of `screen`, the bar and its lines. `cover`: the game's
/// cover texture and its image part (None: the prototype's placeholder blocks).
#[allow(clippy::too_many_arguments)]
pub fn draw(c: &mut dyn Canvas, th: &Theme, screen: &Screen, lines: &Lines, lang: &str, phase: f32, cover: Option<(TextureId, Rect)>) {
    let (w, h) = c.size();
    let l = loading::layout(screen.kind(), w as f32, h as f32);
    let (bg, fg, muted, accent) = (th.color("bg"), th.color("fg"), th.color("muted"), th.color("accent"));
    c.fill(Rect::new(0, 0, w, h), 0, bg);
    match screen {
        Screen::Boot => {
            if let Some(a) = l.logo {
                let px = l.logo_px();
                let (dot, gap) = (0.42 * px, 0.3 * px);
                let tw = c.text_width_bold("lume", px) as f32;
                let x = (w as f32 - (dot + gap + tw)) / 2.0;
                let d = dot.round() as i32;
                c.fill(Rect::new(x.round() as i32, (a.y + (a.h - dot) / 2.0).round() as i32, d, d), d / 2, accent);
                c.text_bold("lume", (x + dot + gap).round() as i32, line_top(a, px), px, fg, Align::Left, w);
            }
        }
        Screen::Game { system, .. } => {
            if let Some(a) = l.cover {
                let r = rect(a);
                let radius = l.cover_radius().round() as i32;
                c.fill(Rect::new(r.x, r.y + (0.4 * l.em) as i32, r.w, r.h), radius, Color { a: 0x40, ..Color::rgb(0, 0, 0) });
                c.fill(r, radius, th.color("tile_bg_opaque"));
                match cover {
                    Some((t, src)) => {
                        let k = (a.w / src.w.max(1) as f32).min(a.h / src.h.max(1) as f32);
                        let (dw, dh) = (src.w as f32 * k, src.h as f32 * k);
                        let dst = Area { x: a.x + (a.w - dw) / 2.0, y: a.y + (a.h - dh) / 2.0, w: dw, h: dh };
                        c.draw_texture(t, src, rect(dst));
                    }
                    None => {
                        let k = l.em / 16.0;
                        let blocks = [(12.0, 14.0, 80.0, 40.0, accent), (12.0, 62.0, 52.0, 10.0, muted), (12.0, 78.0, 36.0, 10.0, muted), (60.0, 96.0, 32.0, 32.0, th.color("icon_bg"))];
                        for (x, y, bw, bh, col) in blocks {
                            c.fill(rect(Area { x: a.x + x * k, y: a.y + y * k, w: bw * k, h: bh * k }), (0.2 * l.em).round() as i32, col);
                        }
                    }
                }
            }
            if let Some(a) = l.sub {
                c.text(system, w / 2, line_top(a, l.small_px()), l.small_px(), muted, Align::Center, a.w as i32);
            }
        }
        Screen::Power { .. } => {
            if let Some(a) = l.icon {
                let n = a.w.round() as u32;
                if let Some(t) = c.texture_mask(n, n, &loading::power_mask(n)) {
                    c.draw_mask(t, rect(a), accent);
                    c.free_texture(t);
                }
            }
        }
        Screen::Task { .. } => {}
    }
    if let (Some(t), Some(a)) = (screen.title(lang), l.title) {
        c.text_medium(&t, w / 2, line_top(a, l.title_px()), l.title_px(), fg, Align::Center, a.w as i32);
    }
    if let Some(a) = l.note {
        c.text(&loading::text(lang, "ld_keepon"), w / 2, line_top(a, l.small_px()), l.small_px(), muted, Align::Center, a.w as i32);
    }
    // the bar: the track (muted at 30% over the background), then the fill or the segment
    let b = rect(l.bar);
    let radius = b.h / 2;
    c.fill(b, radius, Color { a: 77, ..muted });
    match lines.fill {
        Some(f) if f > 0.0 => c.fill(Rect::new(b.x, b.y, ((b.w as f32 * f).round() as i32).max(b.h), b.h), radius, accent),
        Some(_) => {}
        None => {
            if let Some((x0, x1)) = loading::indet_segment(l.bar, phase) {
                c.fill(Rect::new(x0.round() as i32, b.y, (x1 - x0).round() as i32, b.h), radius, accent);
            }
        }
    }
    let px = l.small_px();
    let info = rect(l.info);
    let num_w = if lines.num.is_empty() { 0 } else { c.text(&lines.num, info.right(), line_top(l.info, px), px, fg, Align::Right, info.w) };
    let room = info.w - if lines.num.is_empty() { 0 } else { num_w + l.num_gap().round() as i32 };
    c.text(&lines.text, info.x, line_top(l.info, px), px, muted, Align::Left, room);
    if !lines.bytes.is_empty() {
        c.text(&lines.bytes, info.x, line_top(l.bytes, px), px, muted, Align::Left, info.w);
    }
}

/// The game lists being rebuilt (`lume-index --progress`: `i` systems of `n` done) as a long
/// task: one step a console folder; indeterminate before the count is known.
pub fn index_progress(i: usize, n: usize) -> Progress {
    let mut p = Progress::steps((i + 1).min(n.max(1)) as u32, n as u32, "ld_folder").with_title("ld_tindex");
    p.label = Label::Unit("ld_folder".into());
    if n == 0 {
        p.bar = Bar::Indet;
        p.step = 0;
        p.label = Label::Step("ld_wait".into());
    } else if i >= n {
        p.state = State::Done;
    }
    p
}

/// The first long task running in `dir`, with its progress (None: none runs).
pub fn running_task(readers: &mut [(&'static str, Reader)]) -> Option<(String, Progress)> {
    for (_, r) in readers.iter_mut() {
        r.poll();
    }
    readers.iter().find_map(|(name, r)| r.current().filter(|p| p.state == State::Run).map(|p| (name.to_string(), p.clone())))
}

/// The long task to show after a look at the files, `last` the one shown: the first that runs;
/// else, when the one shown has just ended done, that one done (its screen draws the full bar
/// once before it goes, task 16.7); else None.
pub fn task_to_show(readers: &mut [(&'static str, Reader)], last: Option<&(String, Progress)>) -> Option<(String, Progress)> {
    if let Some(run) = running_task(readers) {
        return Some(run);
    }
    let (name, _) = last.filter(|(_, p)| p.state == State::Run)?;
    let (_, r) = readers.iter().find(|(n, _)| n == name)?;
    r.current().filter(|p| p.state == State::Done).map(|p| (name.clone(), p.clone()))
}

/// Watches the progress folder for the long tasks: `changed` gets the one to show (or None)
/// each time a file of them changes ([`task_to_show`]). Nothing runs while no file changes
/// (inotify); without the folder (no session made it) it looks again every 5 s.
pub fn watch_tasks(dir: &Path, mut changed: impl FnMut(Option<(String, Progress)>)) {
    let mut readers: Vec<(&'static str, Reader)> = loading::LONG_TASKS.iter().map(|t| (*t, Reader::new(dir, t))).collect();
    let mut last: Option<(String, Progress)> = None;
    crate::watch::files(dir, |name| loading::LONG_TASKS.iter().any(|t| t.as_bytes() == name), || {
        let now = task_to_show(&mut readers, last.as_ref());
        if now != last {
            last = now.clone();
            changed(now);
        }
    });
}

/// The launcher is ready for its first frame: the end of a game (task `exit`, lume-run's
/// steps) is over, so its screen (`lume-menu --loading exit`) and the protocol both see it
/// done, and the times of its steps (lume-run's hand-over) are learned in `store` (task 16.7).
/// True when a running task was ended: its screen now runs the bar to full (task 16.9) and the
/// first frame waits for it ([`Handover`]).
pub fn end_exit_task(dir: &Path, store: &Path) -> bool {
    let mut r = Reader::new(dir, "exit");
    r.poll();
    if !r.current().is_some_and(|p| p.state == State::Run) {
        return false;
    }
    match progress::Publisher::new(dir, "exit").map(|w| w.adopt(store)) {
        Some(mut w) => match w.end(State::Done) {
            Ok(()) => true,
            Err(e) => {
                lume_core::log::line("lume-ui", &format!("exit progress not ended: {e}"));
                false
            }
        },
        None => false,
    }
}

/// The boot splash's socket (lume-splash.c, SPLASH_SOCKET): an abstract unix socket, which
/// both reach across switch_root (no file, no permission: the splash runs as root before the
/// new root, the launcher as the user after it).
pub const SPLASH_SOCKET: &str = "lume-splash";

/// Asks the splash on the abstract socket `name` to run its bar to full (task 16.9): `finish`.
/// None when no splash listens (a later start of the launcher, the vm, the R2 console, a
/// failure): nothing to wait for.
pub fn ask_splash(name: &str) -> Option<std::os::unix::net::UnixStream> {
    use std::io::Write;
    use std::os::linux::net::SocketAddrExt;
    let addr = std::os::unix::net::SocketAddr::from_abstract_name(name).ok()?;
    let mut s = std::os::unix::net::UnixStream::connect_addr(&addr).ok()?;
    s.write_all(b"finish\n").ok()?;
    Some(s)
}

/// The launcher's first frame waits for the screen before it to show the full bar (task 16.9):
/// the boot splash (its answer `full`, or its socket closed) and the end of a game (the exit
/// screen runs its bar from the done write, FINISH_MS, and shows it FULL_SHOWN). Begun before
/// the first frame is drawn, so the drawing runs during the bar's run; waited for right before
/// the first frame goes to the screen. Never longer than FINISH_WAIT from the start, and not at
/// all when no screen is there.
pub struct Handover {
    started: std::time::Instant,
    splash: Option<std::os::unix::net::UnixStream>,
    exit_ended: bool,
}

impl Handover {
    /// Ends the exit task and asks the splash.
    pub fn begin(dir: &Path, store: &Path) -> Handover {
        let exit_ended = end_exit_task(dir, store);
        Handover::with(ask_splash(SPLASH_SOCKET), exit_ended)
    }

    pub fn with(splash: Option<std::os::unix::net::UnixStream>, exit_ended: bool) -> Handover {
        Handover { started: std::time::Instant::now(), splash, exit_ended }
    }

    /// Waits as above; returns what it waited for, for the log (None: nothing).
    pub fn wait(self) -> Option<String> {
        use std::io::Read;
        let bound = self.started + loading::FINISH_WAIT;
        let mut what = Vec::new();
        if let Some(mut s) = self.splash {
            let mut got = Vec::new();
            let answer = loop {
                // past the bound (drawing the first frame takes ~600 ms on the GA36, longer than
                // the bound) an answer already in the socket still counts: one short read
                let left = bound.saturating_duration_since(std::time::Instant::now()).max(std::time::Duration::from_millis(1));
                if s.set_read_timeout(Some(left)).is_err() {
                    break "no answer in time";
                }
                let mut buf = [0u8; 64];
                match s.read(&mut buf) {
                    Ok(0) => break "gone",
                    Ok(n) => got.extend_from_slice(&buf[..n]),
                    Err(e) if e.kind() == std::io::ErrorKind::Interrupted => continue,
                    Err(_) => break "no answer in time",
                }
                if got.contains(&b'\n') {
                    break if got.starts_with(b"full\n") { "full" } else { "not shown" };
                }
            };
            what.push(format!("splash {answer}"));
        }
        if self.exit_ended {
            let until = (self.started + std::time::Duration::from_millis(loading::FINISH_MS) + loading::FULL_SHOWN).min(bound);
            std::thread::sleep(until.saturating_duration_since(std::time::Instant::now()));
            what.push("exit screen".into());
        }
        (!what.is_empty()).then(|| format!("first frame after the full bar ({}) in {} ms", what.join(", "), self.started.elapsed().as_millis()))
    }
}

/// How long lume-ui waits for `lume-menu --loading` to have its picture on the screen before
/// it exits anyway.
pub const HANDOVER_WAIT: Duration = Duration::from_millis(1500);

/// Starts `lume-menu --loading <kind> --over <our pid>` and waits until it says its picture is
/// on the screen (`loading ok`), at most HANDOVER_WAIT; false when it failed or is missing
/// (the launcher then leaves as before, the screen goes dark until the next program).
pub fn hand_over(bin: &Path, kind: &str, reboot: bool) -> bool {
    use std::io::Read;
    use std::os::fd::AsRawFd;
    if !bin.exists() {
        return false;
    }
    let mut cmd = std::process::Command::new(bin);
    cmd.arg("--loading").arg(kind).arg("--over").arg(std::process::id().to_string());
    if reboot {
        cmd.arg("--reboot");
    }
    let mut child = match cmd.stdin(std::process::Stdio::null()).stdout(std::process::Stdio::piped()).spawn() {
        Ok(c) => c,
        Err(e) => {
            lume_core::log::line("lume-ui", &format!("loading screen not started: {e}"));
            return false;
        }
    };
    let Some(mut out) = child.stdout.take() else { return false };
    let end = std::time::Instant::now() + HANDOVER_WAIT;
    let mut got = Vec::new();
    loop {
        let left = end.saturating_duration_since(std::time::Instant::now());
        let mut p = libc::pollfd { fd: out.as_raw_fd(), events: libc::POLLIN, revents: 0 };
        if left.is_zero() || unsafe { libc::poll(&mut p, 1, left.as_millis() as i32) } <= 0 {
            lume_core::log::line("lume-ui", "loading screen: no answer in time");
            return false;
        }
        let mut buf = [0u8; 256];
        match out.read(&mut buf) {
            Ok(0) | Err(_) => return false,
            Ok(n) => got.extend_from_slice(&buf[..n]),
        }
        if let Some(line) = got.split(|b| *b == b'\n').next().filter(|_| got.contains(&b'\n')) {
            let line = String::from_utf8_lossy(line).into_owned();
            if line != "loading ok" {
                lume_core::log::line("lume-ui", &format!("loading screen: {line}"));
            }
            // the child outlives us: the session's init reaps it
            return line == "loading ok";
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_lists_count_console_folders() {
        let p = index_progress(4, 18);
        assert_eq!((p.step, p.total, p.state, p.bar), (5, 18, State::Run, Bar::Steps));
        assert_eq!(loading::lines(&p, "pt", "index", 0).text, "Pasta 5 de 18");
        assert_eq!(index_progress(18, 18).state, State::Done);
        assert_eq!(loading::lines(&index_progress(18, 18), "pt", "index", 0).fill, Some(1.0));
        let first = index_progress(0, 0);
        assert_eq!((first.bar, loading::lines(&first, "en", "index", 0).text.as_str()), (Bar::Indet, "Please wait…"));
        assert!(first.valid() && p.valid());
    }

    #[test]
    fn a_task_that_ends_done_is_shown_done_once_and_a_failed_one_goes() {
        let d = std::env::temp_dir().join(format!("lume-ui-loading-done-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&d);
        std::fs::create_dir_all(&d).unwrap();
        let mut readers: Vec<(&'static str, Reader)> = loading::LONG_TASKS.iter().map(|t| (*t, Reader::new(&d, t))).collect();
        let mut w = progress::Publisher::new(&d, "fsck").unwrap();
        w.step(1, 2, "ld_part").unwrap();
        let shown = task_to_show(&mut readers, None);
        assert_eq!(shown.as_ref().map(|(t, p)| (t.as_str(), p.state)), Some(("fsck", State::Run)));
        w.end(State::Done).unwrap();
        let done = task_to_show(&mut readers, shown.as_ref());
        assert_eq!(done.as_ref().map(|(t, p)| (t.as_str(), p.state)), Some(("fsck", State::Done)), "the end, for its full bar");
        assert_eq!(task_to_show(&mut readers, done.as_ref()), None, "then nothing");
        // a file left done from before is never shown
        assert_eq!(task_to_show(&mut readers, None), None);
        // a failed task goes at once
        let mut w = progress::Publisher::new(&d, "push").unwrap();
        w.step(1, 3, "ld_pu1").unwrap();
        let shown = task_to_show(&mut readers, None);
        w.end(State::Fail).unwrap();
        assert_eq!(task_to_show(&mut readers, shown.as_ref()), None);
        std::fs::remove_dir_all(&d).ok();
    }

    #[test]
    fn the_running_task_is_found_and_a_finished_one_is_not() {
        let d = std::env::temp_dir().join(format!("lume-ui-loading-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&d);
        std::fs::create_dir_all(&d).unwrap();
        let mut readers: Vec<(&'static str, Reader)> = loading::LONG_TASKS.iter().map(|t| (*t, Reader::new(&d, t))).collect();
        assert_eq!(running_task(&mut readers), None);
        let mut w = progress::Publisher::new(&d, "trim").unwrap();
        let mut p = Progress::steps(0, 0, "ld_wait").with_title("ld_ttrim");
        p.bar = Bar::Indet;
        w.publish(p).unwrap();
        assert_eq!(running_task(&mut readers).map(|(t, _)| t), Some("trim".into()));
        w.end(State::Done).unwrap();
        assert_eq!(running_task(&mut readers), None);
        std::fs::remove_dir_all(&d).ok();
    }

    #[test]
    fn the_launcher_ends_the_exit_task_and_leaves_others_alone() {
        let d = std::env::temp_dir().join(format!("lume-ui-exit-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&d);
        std::fs::create_dir_all(&d).unwrap();
        let store = d.join("step-times");
        end_exit_task(&d, &store);
        assert!(!d.join("exit").exists(), "no task, nothing written");
        let mut w = progress::Publisher::new(&d, "exit").unwrap();
        w.step(3, 3, "ld_e3").unwrap();
        end_exit_task(&d, &store);
        let mut r = Reader::new(&d, "exit");
        r.poll();
        let p = r.current().unwrap();
        assert_eq!((p.state, p.step), (State::Done, 3));
        assert!(!store.exists(), "no hand-over, nothing learned");
        std::fs::remove_dir_all(&d).ok();
    }

    #[test]
    fn the_launcher_learns_the_steps_of_the_exit_task() {
        let d = std::env::temp_dir().join(format!("lume-ui-exitlearn-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&d);
        std::fs::create_dir_all(&d).unwrap();
        let store = d.join("step-times");
        // lume-run's end of a game, step by step, then the launcher's first frame
        let mut w = progress::Publisher::new(&d, "exit").unwrap().learning(&store, "retroarch/snes9x");
        for n in 1..=3 {
            w.step(n, 3, &format!("ld_e{n}")).unwrap();
        }
        end_exit_task(&d, &store);
        let s = lume_core::steptimes::StepTimes::load(&store);
        assert!((1..=3).all(|n| s.get("exit", "retroarch/snes9x", n).is_some()), "{s:?}");
        assert!(!d.join(".exit.learn").exists());
        std::fs::remove_dir_all(&d).ok();
    }

    /// A fake splash on its own abstract socket: reads `finish`, answers `answer` after
    /// `after` (None: never answers, keeps the connection open for a while).
    fn fake_splash(name: &str, answer: Option<(&'static str, Duration)>) -> std::thread::JoinHandle<Vec<u8>> {
        use std::io::{Read, Write};
        use std::os::linux::net::SocketAddrExt;
        let addr = std::os::unix::net::SocketAddr::from_abstract_name(name).unwrap();
        let l = std::os::unix::net::UnixListener::bind_addr(&addr).unwrap();
        std::thread::spawn(move || {
            let (mut s, _) = l.accept().unwrap();
            let mut got = [0u8; 7];
            s.read_exact(&mut got).unwrap();
            match answer {
                Some((a, after)) => {
                    std::thread::sleep(after);
                    let _ = s.write_all(a.as_bytes());
                }
                None => std::thread::sleep(Duration::from_millis(800)),
            }
            got.to_vec()
        })
    }

    /// Task 16.9: the first frame waits for the splash's full bar, up to its answer.
    #[test]
    fn the_first_frame_waits_for_the_splash_to_say_full() {
        let name = format!("lume-ui-test-splash-full-{}", std::process::id());
        let t = fake_splash(&name, Some(("full\n", Duration::from_millis(120))));
        let started = std::time::Instant::now();
        let h = Handover::with(ask_splash(&name), false);
        let said = h.wait().unwrap();
        let took = started.elapsed();
        assert!(took >= Duration::from_millis(120), "not before the full bar: {took:?}");
        assert!(took < loading::FINISH_WAIT, "no longer than the answer: {took:?}");
        assert!(said.contains("splash full"), "{said}");
        assert_eq!(t.join().unwrap(), b"finish\n");
    }

    /// Task 16.9 on the GA36 (boot 377): drawing the first frame took ~600 ms, past the bound,
    /// and the splash's `full` was already in the socket; it counts, with no extra wait.
    #[test]
    fn an_answer_already_there_counts_after_a_long_first_frame() {
        let name = format!("lume-ui-test-splash-late-{}", std::process::id());
        let t = fake_splash(&name, Some(("full\n", Duration::from_millis(50))));
        let h = Handover::with(ask_splash(&name), false);
        std::thread::sleep(loading::FINISH_WAIT + Duration::from_millis(100)); // the long draw
        let before = std::time::Instant::now();
        let said = h.wait().unwrap();
        assert!(said.contains("splash full"), "{said}");
        assert!(before.elapsed() < Duration::from_millis(20), "no extra wait");
        assert_eq!(t.join().unwrap(), b"finish\n");
    }

    /// Task 16.9: a splash that never answers holds the launcher at most FINISH_WAIT; one that
    /// is not there, not at all.
    #[test]
    fn the_wait_for_the_splash_is_bounded() {
        let name = format!("lume-ui-test-splash-mute-{}", std::process::id());
        let _t = fake_splash(&name, None);
        let started = std::time::Instant::now();
        let said = Handover::with(ask_splash(&name), false).wait().unwrap();
        let took = started.elapsed();
        assert!(took >= loading::FINISH_WAIT - Duration::from_millis(5) && took < loading::FINISH_WAIT + Duration::from_millis(150), "{took:?}");
        assert!(said.contains("no answer in time"), "{said}");
        // nobody on the socket (a later start, the vm, the R2 console): no wait
        assert!(ask_splash(&format!("lume-ui-test-splash-none-{}", std::process::id())).is_none());
        let started = std::time::Instant::now();
        assert_eq!(Handover::with(None, false).wait(), None);
        assert!(started.elapsed() < Duration::from_millis(20));
        // a splash that closes the connection (it left): no wait either
        let name = format!("lume-ui-test-splash-gone-{}", std::process::id());
        let _t = fake_splash(&name, Some(("", Duration::ZERO)));
        let started = std::time::Instant::now();
        let said = Handover::with(ask_splash(&name), false).wait().unwrap();
        assert!(started.elapsed() < Duration::from_millis(100) && said.contains("gone"), "{said}");
    }

    /// Task 16.9: after a game the first frame waits for the exit screen's run (from the done
    /// write) and its full bar on the panel, never longer than FINISH_WAIT; without a running
    /// exit task nothing is written and nothing waits.
    #[test]
    fn the_first_frame_after_a_game_waits_for_the_exit_screen() {
        let d = std::env::temp_dir().join(format!("lume-ui-handover-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&d);
        std::fs::create_dir_all(&d).unwrap();
        let store = d.join("step-times");
        let started = std::time::Instant::now();
        assert!(!end_exit_task(&d, &store));
        assert_eq!(Handover::with(None, false).wait(), None);
        assert!(started.elapsed() < Duration::from_millis(20));
        let mut w = progress::Publisher::new(&d, "exit").unwrap();
        w.step(3, 3, "ld_e3").unwrap();
        let started = std::time::Instant::now();
        let h = Handover::with(None, end_exit_task(&d, &store));
        let mut r = Reader::new(&d, "exit");
        r.poll();
        assert_eq!(r.current().unwrap().state, State::Done, "done written before the frame");
        let said = h.wait().unwrap();
        let took = started.elapsed();
        assert!(took >= Duration::from_millis(loading::FINISH_MS) + loading::FULL_SHOWN, "{took:?}");
        assert!(took <= loading::FINISH_WAIT + Duration::from_millis(30), "{took:?}");
        assert!(said.contains("exit screen"), "{said}");
        std::fs::remove_dir_all(&d).ok();
    }

    #[test]
    fn a_missing_lume_menu_hands_nothing_over() {
        assert!(!hand_over(Path::new("/nonexistent/lume-menu"), "load", false));
    }
}
