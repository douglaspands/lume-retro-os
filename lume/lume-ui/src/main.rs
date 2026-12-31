//! lume-ui: the interface of the lume-launcher (lume-launcher D1, D3). Run by lume-run;
//! exits with 0 (Shut down), 64 (open the game of $XDG_RUNTIME_DIR/lume/launch) or 65 (the
//! RetroArch menu). Any other code is a failure.
//!
//! The loop sleeps on a channel: with no input and no animation nothing is drawn. Threads
//! only wake it up: the gamepad reader, the volume watcher (the input daemon's socket), the
//! index watcher (inotify on cache/index/GEN) and,
//! while "Update game lists" runs, the reader of lume-index's progress. SDL's queue is only
//! drained, never waited on (SDL_WaitEvent polls every millisecond on KMSDRM).

use std::process::ExitCode;

#[cfg(feature = "sdl")]
fn main() -> ExitCode {
    use std::io::BufRead;
    use std::time::Duration;

    use lume_ui::app::{App, Ev, Paths};
    use lume_ui::library::Card2Lists;
    use lume_ui::sdl::{render_drivers, sdl2_driver_name, SdlCanvas};
    use lume_ui::system::RealSystem;
    use lume_ui::watch::Card2Change;

    let log = |m: &str| lume_core::log::line("lume-ui", m);
    use lume_core::steptimes::monotonic_us;
    let mut marks = lume_ui::startmarks::StartMarks::new(monotonic_us());
    // The three faces of the text, each in its own thread from the first moment: preparing one
    // takes 0.3 to 0.5 s of a core on the R36S, and nothing needs them before the canvas
    // (fast-boot 5.2)
    let regular = std::thread::spawn(lume_ui::font::Font::bundled);
    let medium = std::thread::spawn(lume_ui::font::Font::bundled_medium);
    let bold = std::thread::spawn(lume_ui::font::Font::bundled_bold);
    // The catalog, the settings and the game lists too, next to the opening of the video, which
    // needs none of them
    let load = std::thread::spawn(|| {
        let loaded = lume_core::catalog::load_all("lume-ui", true)?;
        let paths = Paths {
            storage: lume_core::paths::storage(),
            storage2: lume_core::paths::storage2(),
            share: lume_core::paths::share(),
            cores: lume_core::paths::cores_dir(),
            runtime: lume_core::paths::runtime(),
            ra_cfg: lume_core::paths::retroarch_cfg(),
        };
        let _ = std::fs::create_dir_all(&paths.runtime);
        let mut app = App::new(paths, loaded.catalog, loaded.runners, &lume_core::paths::arch(), RealSystem::new());
        app.preload_logos();
        // back from a game, card 2 is there already: its lists come with the first frame. At boot
        // lume-card starts after that frame and this is one look in RAM (second-card 2.3). A card
        // that does not answer in time comes later, from its own thread (D21)
        let (service, catalog) = app.card2_source();
        if let Some(lists) = Card2Lists::load_within(&service, &lume_core::paths::storage2(), &catalog, Duration::from_millis(500)) {
            app.handle(Ev::Card2(Some(std::sync::Arc::new(lists))));
        }
        app.handle(Ev::Slot2(lume_core::cardreq::read_card2_seen(&service)));
        Ok::<_, String>(app)
    });
    let loaded = |load: std::thread::JoinHandle<Result<App<RealSystem>, String>>| match load.join() {
        Ok(Ok(app)) => Some(app),
        Ok(Err(e)) => {
            log(&format!("catalog not loaded: {e}"));
            None
        }
        // the panic is already in the log
        Err(_) => None,
    };
    let card = lume_core::paths::storage().join("system/lume");
    // linear scaling (SDL2's SDL_RENDER_SCALE_QUALITY=1, removed in SDL3): set on each texture
    // by lume_ui::sdl, as the Dock's logos and symbols are masks drawn smaller than decoded
    // LUME_SCREENSHOT=out.png [LUME_KEYS=Right,A,...] [LUME_SIZE=640x480]: draws one frame in
    // software after those buttons and saves it (documentation and visual checks; no screen)
    if let Some(out) = std::env::var_os("LUME_SCREENSHOT") {
        let Some(font) = regular.join().ok().flatten() else {
            log("no font in /usr/share/lume/fonts");
            return ExitCode::FAILURE;
        };
        let Some(mut app) = loaded(load) else { return ExitCode::FAILURE };
        return screenshot(&mut app, font, std::path::Path::new(&out));
    }
    // GLES first: on lima (GA36) the default "opengl" renderer only clears the screen, no
    // tiles and no text (seen with lume-shot, 2026-11-14). SDL3 only tries the renderers the
    // hint lists, so the list is GLES and then the others in SDL's own order, as SDL2 fell
    // back; without "software", which SDL2's accelerated flag left out. SDL_RENDER_DRIVER in
    // the environment still wins.
    if std::env::var_os("SDL_RENDER_DRIVER").is_none() {
        sdl3::hint::set("SDL_RENDER_DRIVER", &render_drivers(sdl3::render::drivers()));
    }
    // SDL turns SIGTERM into a quit event, which this loop does not act on: the process would
    // outlive a plain kill and keep the display (an orphan held the GA36 screen, 2026-11-14)
    sdl3::hint::set("SDL_NO_SIGNAL_HANDLERS", "1");
    let sdl = match sdl3::init() {
        Ok(s) => s,
        Err(e) => {
            log(&format!("SDL: {e}"));
            return ExitCode::FAILURE;
        }
    };
    let video = sdl.video().expect("SDL video");
    marks.mark("sdl", monotonic_us());
    // without the display (KMSDRM busy right after a restart) SDL falls back to a driver that
    // shows nothing: fail, so the session starts the frontend again (seen on the GA36)
    // ("evdev" is SDL3's dummy driver with evdev input)
    if matches!(video.current_video_driver(), "offscreen" | "dummy" | "evdev") {
        log(&format!("no display: SDL chose the {} video driver", video.current_video_driver()));
        return ExitCode::FAILURE;
    }
    let (w, h) = video.get_primary_display().and_then(|d| d.get_mode()).map(|m| (m.w as u32, m.h as u32)).unwrap_or((640, 480));
    // SDL3's fullscreen without a display mode is SDL2's fullscreen desktop
    let window = match video.window("lume", w, h).fullscreen().build() {
        Ok(win) => win,
        Err(e) => {
            log(&format!("no window: {e}"));
            return ExitCode::FAILURE;
        }
    };
    marks.mark("window", monotonic_us());
    // The screen before the launcher (the boot splash, the end of a game) leaves only with its
    // bar full (launcher-adjustments 16.9): the exit task ends done and the splash is asked to
    // finish. Asked here, before the renderer (Mesa, the longest step of the start), so the
    // bar's last run goes on meanwhile and the first frame does not wait for it (fast-boot 5.2);
    // the first frame still goes to the screen (where SDL's KMSDRM takes the CRTC) only after
    // the answer, FINISH_WAIT at most.
    // The boot's step 4 ends here, before that last run (16.7, 16.9).
    let ready_us = monotonic_us();
    let handover = lume_ui::loading::Handover::begin(&lume_core::progress::dir(), &lume_core::steptimes::path());
    let canvas = sdl3::render::create_renderer(window, None).expect("SDL renderer");
    marks.mark("renderer", monotonic_us());
    // SDL2's present_vsync: SDL_RenderPresent waits for the vertical blank
    // SAFETY: the renderer is alive (owned by `canvas`)
    if !unsafe { sdl3::sys::render::SDL_SetRenderVSync(canvas.raw(), 1) } {
        log(&format!("vsync not set: {}", sdl3::get_error()));
    }
    // read by the VM self-test (KMSDRM and a GLES renderer, not software) and the logs
    log(&format!("video {}, renderer {}, {w}x{h}", sdl2_driver_name(video.current_video_driver()), canvas.renderer_name));
    sdl.mouse().show_cursor(false);
    let creator = canvas.texture_creator();
    let Some(mut app) = loaded(load) else { return ExitCode::FAILURE };
    // RetroArch's language follows the launcher's (9.1); not in a screenshot run on a PC
    app.reconcile_language();
    marks.mark("library", monotonic_us());
    let Some(font) = regular.join().ok().flatten() else {
        log("no font in /usr/share/lume/fonts");
        return ExitCode::FAILURE;
    };
    let mut c = SdlCanvas::new(canvas, creator, font).with_faces(medium.join().ok().flatten(), bold.join().ok().flatten());
    marks.mark("fonts", monotonic_us());
    let mut pump = sdl.event_pump().expect("SDL event pump");
    // The threads wake the loop through this channel, not SDL's queue: SDL_WaitEvent has no
    // real wait on KMSDRM and polls every millisecond (42% of a core on the GA36, 2026-11-14).
    // `tx` stays alive here, so recv never fails with Disconnected and never spins.
    let (tx, rx) = std::sync::mpsc::channel::<Ev>();

    // gamepad reader; a keyboard's keys come as keys (they type the Wi-Fi password, 6.3)
    let t = tx.clone();
    std::thread::spawn(move || lume_ui::input::run_keys(move |i| {
        let _ = t.send(match i {
            lume_ui::input::Input::Action(a, rep) => Ev::Input(a, rep),
            lume_ui::input::Input::Key(k) => Ev::Key(k),
        });
    }));
    // the connection to the input daemon, to answer `suspend <seq>` (D11)
    let link: lume_ui::input::Link = Default::default();
    // volume keys (and Fn + volume keys, the brightness): lume-input applies them and tells
    // its socket clients; the level is read here as the Settings read it
    {
        use lume_ui::input::Level;
        use lume_ui::system::SystemAdapter;
        let mixer = lume_ui::system::this_board_mixer();
        let backlight = RealSystem::new();
        let t = tx.clone();
        let link = link.clone();
        let sock = lume_core::paths::input_sock();
        std::thread::spawn(move || {
            use lume_ui::input::Sock;
            lume_ui::input::watch_socket(
                &sock,
                link,
                |k| match k {
                    Level::Volume => mixer.as_ref().and_then(|m| m.level()),
                    Level::Brightness => backlight.brightness(),
                },
                move |s| {
                    let _ = t.send(match s {
                        Sock::Level(Level::Volume, v) => Ev::Volume(v),
                        Sock::Level(Level::Brightness, v) => Ev::Brightness(v),
                        Sock::FnTap => Ev::FnTap,
                        Sock::FnHold(table) => Ev::FnHold(table),
                        Sock::FnRelease => Ev::FnRelease,
                        Sock::Sleep(n) => Ev::Sleep(n),
                    });
                },
            )
        });
    }
    // the status bar: Wi-Fi, Bluetooth and the battery (level and charging, for the charge
    // mark and the low-battery warning) every 5 s; a few sysfs reads, no process, an event
    // only when something changes (the loop stays asleep otherwise)
    let t = tx.clone();
    std::thread::spawn(move || {
        let sys = std::path::Path::new("/sys");
        let mut battery = lume_ui::system::read_battery(sys);
        let mut network = lume_ui::system::read_network(sys);
        loop {
            std::thread::sleep(Duration::from_secs(5));
            let now = lume_ui::system::read_network(sys);
            if now != network {
                let _ = t.send(Ev::Network(now.0, now.1));
                network = now;
            }
            let now = lume_ui::system::read_battery(sys);
            if now != battery {
                if let Some((level, charging)) = now {
                    let _ = t.send(Ev::Battery(level, charging));
                }
                battery = now;
            }
        }
    });
    // index watcher: lume-index bumps cache/index/GEN after a scan
    let t = tx.clone();
    let index_dir = card.join("cache/index");
    std::thread::spawn(move || lume_ui::watch::gen(&index_dir, move || {
        let _ = t.send(Ev::Reload);
    }));
    // card 2 (second-card 2.3): its lists each time it arrives, leaves or is scanned, read in this
    // thread; inotify, nothing runs while nothing changes
    let t = tx.clone();
    app.covers_apart(move || {
        let _ = t.send(Ev::Cover);
    });
    let t = tx.clone();
    let (service, catalog) = app.card2_source();
    let known = app.lib.card2().map(|l| l.key().clone());
    std::thread::spawn(move || {
        lume_ui::watch::card2(&service, &lume_core::paths::storage2(), &catalog, known, move |change| {
            let _ = t.send(match change {
                Card2Change::Lists(lists) => Ev::Card2(lists),
                Card2Change::Seen(seen) => Ev::Slot2(seen),
            });
        })
    });
    // the long tasks' progress files (launcher-adjustments 5.3): their screen while one runs;
    // inotify, nothing runs while no file changes
    let t = tx.clone();
    std::thread::spawn(move || lume_ui::loading::watch_tasks(&lume_core::progress::dir(), move |task| {
        let _ = t.send(Ev::LongTask(task));
    }));

    // the state of lume-link (lume-link 5.2): inotify on its folder in RAM, one read per change
    // of the file (lume-link writes it only when it changes); no cable, no folder: the thread
    // only looks for the folder every 5 s, the loop is never woken
    let t = tx.clone();
    let link_state = lume_core::link::state_path();
    std::thread::spawn(move || {
        let Some(dir) = link_state.parent().map(std::path::Path::to_path_buf) else { return };
        let mut last: Option<Option<lume_core::link::LinkState>> = None;
        lume_ui::watch::files(&dir, |n| n == b"state", move || {
            let now = lume_core::link::LinkState::read(&link_state);
            // the first look with nothing there says nothing
            if last.is_none() && now.is_none() {
                last = Some(None);
                return;
            }
            last = Some(now.clone());
            let _ = t.send(Ev::Link(now.map(Box::new)));
        })
    });

    // the launcher's service folder (lume-integration 4.3): the requests of its `cmd` (`focus`,
    // `search`), read blocked in the kernel; no folder (a PC, the VM without lume-session): no
    // thread, and the state is not written
    let ui_dir = lume_core::ui::dir();
    let ui_svc = ui_dir.is_dir().then(|| lume_core::ui::service_in(&ui_dir));
    if ui_svc.is_some() {
        let t = tx.clone();
        let dir = ui_dir.clone();
        std::thread::spawn(move || {
            if let Err(e) = lume_core::ui::serve(&dir, move |line| {
                let _ = t.send(Ev::Control(line));
            }) {
                lume_core::log::line("lume-ui", &format!("ui cmd not served: {e}"));
            }
        });
    }
    let mut ui_written: Option<lume_core::contract::State> = None;
    let live = lume_ui::live::Live::new(lume_ui::live::BIN.into(), lume_core::paths::storage(), lume_ui::live::SETTLE);
    // the Storage app (second-card 4.3): its reading and its copies in threads
    let t = std::sync::Mutex::new(tx.clone());
    let pets = live.clone();
    app.storage_apart(
        move |a| {
            let _ = t.lock().unwrap_or_else(|e| e.into_inner()).send(Ev::Storage(a));
        },
        move || pets.stop_and_wait(Duration::from_secs(10)),
    );

    const IDLE: Duration = Duration::from_secs(1);
    marks.mark("ready", monotonic_us());
    // asked for before the renderer was made (above): the first frame goes to the screen only
    // once the screen before it showed its full bar
    c.before_next_present(move || {
        if let Some(m) = handover.wait() {
            lume_core::log::line("lume-ui", &m);
        }
    });
    // The chosen screen colours: a few registers of the display chip, before the first frame, and
    // nothing with the factory look (launcher-adjustments D14). The games draw under them too.
    let colors_us = monotonic_us();
    app.sys.output = lume_ui::output::Output::find();
    app.apply_colors();
    log(&format!("screen colors: {} in {} us", if app.sys.output.is_some() { &app.settings.color } else { "no support" }, monotonic_us() - colors_us));
    // The first frame twice: on the GA36 (KMSDRM, lima) the first swap after a game leaves the
    // screen black until the next one, so the launcher only showed on the first key press
    // (2026-11-17). One extra frame at start costs a few ms.
    app.draw(&mut c);
    let mut redraw = true;
    marks.mark("frame", monotonic_us());
    let mut first_frame = true;
    let code = loop {
        if redraw && !app.sleeping {
            app.draw(&mut c);
        }
        // the launcher drew: the screen before it (the exit screen, the splash) leaves as the
        // launcher's picture replaces it (launcher-adjustments 5.3; the exit task already
        // ended done before the first frame, 16.9)
        if std::mem::take(&mut first_frame) {
            // the picture was presented twice (above): it is on the screen, whatever the first
            // swap did. The moment goes to RAM for the boot log (fast-boot D1), in the thread
            // below: the loop is not held
            let shown_us = lume_core::steptimes::monotonic_us();
            marks.mark("shown", shown_us);
            log(&marks.line());
            // the first screen is the menu scenario for the power service (D9): said now that it
            // is up, as the boot scenario keeps the clock at the top (fast-boot)
            app.announce_menu();
            // the boot's splash ends here: its step times are learned once a boot, in a thread,
            // after the launcher is on the screen (launcher-adjustments 16.7); step 4 counts
            // until the launcher was ready, without the bar's last run (16.9)
            std::thread::spawn(move || {
                lume_core::steptimes::mark_first_frame(shown_us);
                if let Some(m) = lume_core::steptimes::learn_boot(ready_us) {
                    lume_core::log::line("lume-ui", &m);
                }
            });
            // the pictures of Fn+Y (launcher-adjustments 21.2): read after the first frame,
            // then again on each change of their folder (inotify; no folder: inotify on its
            // parent until it is made). Nothing on the boot path, nothing while nothing changes.
            let t = tx.clone();
            let dir = app.shots.dir.clone();
            std::thread::spawn(move || {
                let read = dir.clone();
                lume_ui::watch::folder(&dir, |n| lume_core::shots::is_picture(&String::from_utf8_lossy(n)), move || {
                    let _ = t.send(Ev::Shots(lume_core::shots::scan(&read)));
                })
            });
            // a copy between the cards that a power cut left in the middle
            app.storage_recover();
            // the boot and every return from a game come through here
            app.start_live = true;
        }
        // suspended: the last frame is out, the answer to `suspend <seq>` goes now
        if let Some(seq) = app.suspend_reply.take() {
            live.stop();
            if !lume_ui::input::answer_suspend(&link, seq) {
                log(&format!("suspend_ok {seq} not sent"));
            }
        }
        // the launcher's state, rewritten only when the screen or the focus changed
        if let Some(svc) = &ui_svc {
            let now = app.control_state();
            if ui_written.as_ref() != Some(&now) {
                if let Err(e) = svc.write_state(&now) {
                    lume_core::log::line("lume-ui", &format!("ui state not written: {e}"));
                }
                ui_written = Some(now);
            }
        }
        if let Some(exit) = app.exit {
            // whatever comes next (a game, RetroArch, power off) gets the whole CPU
            live.stop();
            if matches!(exit, lume_ui::app::Exit::Launch) {
                app.announce_loading();
            }
            break exit;
        }
        if std::mem::take(&mut app.start_live) {
            live.start(app.live_jobs());
        }
        if app.start_update {
            app.start_update = false;
            let tx = tx.clone();
            std::thread::spawn(move || {
                // it outlives the interface: a game opened meanwhile has the console to itself
                let lock = lume_core::paths::GAME_LOCK.path();
                let child = std::process::Command::new("/usr/bin/lume-index").args(["--progress", "--card", "all", "--wait-game"]).arg(lock).stdout(std::process::Stdio::piped()).spawn();
                let ok = match child {
                    Ok(mut ch) => {
                        if let Some(out) = ch.stdout.take() {
                            for line in std::io::BufReader::new(out).lines().map_while(Result::ok) {
                                let f: Vec<&str> = line.split(' ').collect();
                                if f.len() >= 3 && f[0] == "progress" {
                                    let _ = tx.send(Ev::Progress(f[1].parse().unwrap_or(0), f[2].parse().unwrap_or(0)));
                                }
                            }
                        }
                        ch.wait().map(|s| s.success()).unwrap_or(false)
                    }
                    Err(_) => false,
                };
                let _ = tx.send(Ev::UpdateDone(ok));
            });
        }
        // idle: wake once a second only to drain SDL's queue; an animation: its next frame
        // The idle timer is a timeout of this wait, not a polling loop: one wake-up when its
        // time is up (zero: a Tick enters the idle state), nothing while the screen is dimmed.
        let event = match app.wait().into_iter().chain(app.idle_wait()).chain(app.suspend_wait()).min() {
            None => rx.recv_timeout(IDLE).ok(),
            Some(d) => Some(rx.recv_timeout(d.max(Duration::from_millis(1))).unwrap_or(Ev::Tick)),
        };
        redraw = event.map(|ev| app.handle(ev)).unwrap_or(false);
        // SDL's own events, without waiting: a window exposed again (VT switch back) draws
        for e in pump.poll_iter() {
            redraw |= matches!(e, sdl3::event::Event::Window { .. }) && !app.sleeping;
        }
    };
    if let Err(e) = app.current_state().save(&app.runtime) {
        log(&format!("state not saved: {e}"));
    }
    // the last frame is a loading screen (a game opening, power off, restart): lume-menu keeps
    // it on the screen until the next program draws (launcher-adjustments 5.3), so the screen
    // never goes black between them
    if let Some((screen, _)) = &app.leaving {
        let (kind, reboot) = match screen {
            lume_core::loading::Screen::Power { reboot } => ("power", *reboot),
            _ => ("load", false),
        };
        let bin = std::env::var_os("LUME_MENU_BIN").map(std::path::PathBuf::from).unwrap_or_else(|| "/usr/bin/lume-menu".into());
        lume_ui::loading::hand_over(&bin, kind, reboot);
    }
    // Leave without destructors and without atexit handlers. On the R36S (panfrost) Mesa's
    // EGL exit handler runs after SDL has torn the KMSDRM video down and crashes inside
    // libEGL (SIGSEGV, core of 2026-11-15), so every exit (power off, open a game, the
    // RetroArch menu) looked like a failure to lume-run (P-71). The kernel releases the
    // display and the input devices when the process ends; the state is already saved.
    use std::io::Write;
    let _ = std::io::stdout().flush();
    let _ = std::io::stderr().flush();
    // SAFETY: _exit ends the process at once; nothing runs after it
    unsafe { libc::_exit(code as i32) }
}

#[cfg(feature = "sdl")]
fn screenshot(app: &mut lume_ui::app::App<lume_ui::system::RealSystem>, font: lume_ui::font::Font, out: &std::path::Path) -> ExitCode {
    use lume_ui::app::Ev;
    use lume_ui::input::Action;

    let (w, h) = std::env::var("LUME_SIZE")
        .ok()
        .and_then(|s| s.split_once('x').and_then(|(w, h)| Some((w.parse().ok()?, h.parse().ok()?))))
        .unwrap_or((640u32, 480u32));
    // XRGB8888 is SDL2's RGB888 (the same layout under SDL3's name)
    let surface = sdl3::surface::Surface::new(w, h, sdl3::pixels::PixelFormat::XRGB8888).expect("surface");
    let canvas = surface.into_canvas().expect("software canvas");
    let creator = canvas.texture_creator();
    let mut c = lume_ui::sdl::SdlCanvas::new(canvas, creator, font).with_faces(lume_ui::font::Font::bundled_medium(), lume_ui::font::Font::bundled_bold());
    // LUME_BATTERY=82 (or 82+ for charging): a battery for screenshots on a PC without one
    // LUME_NETWORK=wifi,bt: the network icons for screenshots
    if let Ok(n) = std::env::var("LUME_NETWORK") {
        app.network = (n.contains("wifi"), n.contains("bt"));
    }
    if let Ok(b) = std::env::var("LUME_BATTERY") {
        let charging = b.ends_with('+');
        if let Ok(level) = b.trim_end_matches('+').parse::<u8>() {
            app.battery = Some((level.min(100), charging));
        }
    }
    // the pictures of Fn+Y, as the watcher thread reads them on the device (21.2)
    app.handle(Ev::Shots(lume_core::shots::scan(&app.shots.dir)));
    for k in std::env::var("LUME_KEYS").unwrap_or_default().split(',').filter(|k| !k.is_empty()) {
        let a = match k {
            "Up" => Action::Up,
            "Down" => Action::Down,
            "Left" => Action::Left,
            "Right" => Action::Right,
            "A" => Action::A,
            "B" => Action::B,
            "X" => Action::X,
            "Y" => Action::Y,
            "L1" => Action::L1,
            "R1" => Action::R1,
            "Start" => Action::Start,
            _ => Action::Select,
        };
        app.handle(Ev::Input(a, false));
        app.draw(&mut c); // the covers get their textures as on the device
    }
    // let a running animation end, as it would on the device
    while let Some(d) = app.wait().filter(|d| *d <= std::time::Duration::from_millis(40)) {
        std::thread::sleep(d);
        app.handle(Ev::Tick);
    }
    app.draw(&mut c);
    let surf = c.canvas.surface();
    let pitch = surf.pitch() as usize;
    let mut rgb = Vec::with_capacity((w * h * 3) as usize);
    surf.with_lock(|px| {
        for y in 0..h as usize {
            for x in 0..w as usize {
                let p = &px[y * pitch + x * 4..y * pitch + x * 4 + 4];
                rgb.extend_from_slice(&[p[2], p[1], p[0]]);
            }
        }
    });
    match image::save_buffer(out, &rgb, w, h, image::ColorType::Rgb8) {
        Ok(()) => ExitCode::SUCCESS,
        Err(e) => {
            lume_core::log::line("lume-ui", &format!("screenshot not saved: {e}"));
            ExitCode::FAILURE
        }
    }
}

#[cfg(not(feature = "sdl"))]
fn main() -> ExitCode {
    eprintln!("lume-ui: built without the sdl feature");
    ExitCode::FAILURE
}
