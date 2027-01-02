//! What the system draws over a running game (lume-hud-actions D6, D14): the status bar, the
//! level line, the Lume menu and the hint through `lume-menu --serve`, the notices, the picture
//! of Fn+Y, and the renewal of every second.

use std::os::fd::RawFd;
use std::path::{Path, PathBuf};
use std::time::Instant;

use crate::launch::Launch;
use crate::{actions, draws_level_itself, env_path, game_title, hud, linkrun, log, menu, proc, slots, stamp, sysmenu, Overlay, Run, SERVER_RETRY};

impl Run {
    pub(crate) fn ra(&self, cmd: &str) {
        actions::ra_send(self.ra_port, cmd);
    }

    /// The status bar on or off (D6). Everything on it comes from the system (the user,
    /// 2026-11-17: no number and no drawing from the emulator, other emulators come later):
    /// lume-run samples it and `lume-menu --hud` draws it on an overlay plane over the game.
    pub(crate) fn hud_show(&self, ov: &mut Overlay, pid: libc::pid_t, on: bool) {
        if on {
            hud::panfrost_profiling(Path::new("/"), true);
            let mut h = hud::Hud::new(Path::new("/"), pid);
            let text = h.sample(0.0);
            ov.hud = Some((h, Instant::now()));
            self.bar_text(ov, pid, &text);
        } else {
            ov.hud = None;
            if std::mem::take(&mut ov.bar_drawn) {
                if let Some(s) = ov.server.as_mut() {
                    s.send("bar -");
                }
            }
            hud::panfrost_profiling(Path::new("/"), false);
        }
    }

    /// One text of the bar, to lume-menu (a game with no screen yet: lume-menu says so in the
    /// log once, and the next second tries again).
    fn bar_text(&self, ov: &mut Overlay, pid: libc::pid_t, text: &str) {
        match self.server(ov, pid).map(|s| s.send(&format!("bar {text}"))) {
            Some(true) => ov.bar_drawn = true,
            Some(false) => self.server_ended(ov, "status bar: lume-menu ended"),
            None if self.menu_bin().is_none() => log("status bar: no lume-menu, the bar is not drawn"),
            None => {}
        }
    }

    /// The volume (right edge) or brightness (left edge) line after a key of lume-input, over
    /// a game RetroArch does not draw it on (task 18.5): to lume-menu, in the theme's colors of
    /// `level-colors`. RetroArch gets LUME_LEVEL from lume-input itself (patch 0011), so it is
    /// left alone there: one line, never two. A message without the percent (an older
    /// lume-input) draws nothing.
    pub(crate) fn level_line(&self, l: &Launch, pid: libc::pid_t, ov: &mut Overlay, left: bool, pct: Option<u8>) {
        let Some(pct) = pct else { return };
        if draws_level_itself(l) {
            return;
        }
        let colors = std::fs::read_to_string(lume_core::input::level_colors_path()).unwrap_or_default();
        let side = if left { "left" } else { "right" };
        let mut line = format!("level {side} {pct} {}", lume_core::input::level_color(&colors, left));
        // the brightness risk zone of the board (launcher-adjustments 2.4), as lume-ui wrote it
        if let Some((zone, risk)) = left.then(|| lume_core::input::level_zone(&colors)).flatten() {
            line.push_str(&format!(" {zone} {risk}"));
        }
        match self.server(ov, pid).map(|s| s.send(&line)) {
            Some(false) => self.server_ended(ov, "level line: lume-menu ended"),
            None if self.menu_bin().is_none() => log("level line: no lume-menu, the line is not drawn"),
            _ => {}
        }
    }

    /// lume-menu (D14): LUME_MENU_BIN, else /usr/bin/lume-menu; None when it is not there.
    pub(crate) fn menu_bin(&self) -> Option<PathBuf> {
        let p = env_path("LUME_MENU_BIN", "/usr/bin/lume-menu");
        p.exists().then_some(p)
    }

    /// `lume-menu --serve` of this game: the running one, or a new one when it ended (not
    /// more than once every SERVER_RETRY); None without lume-menu.
    pub(crate) fn server<'a>(&self, ov: &'a mut Overlay, pid: libc::pid_t) -> Option<&'a mut sysmenu::SysMenu> {
        if ov.server.as_mut().is_some_and(|s| !s.alive()) {
            self.server_ended(ov, "lume-menu ended");
        }
        if ov.server.is_none() {
            if ov.server_retry.is_some_and(|t| Instant::now() < t) {
                return None;
            }
            let bin = self.menu_bin()?;
            use lume_core::gametext::{text, Text};
            let hints = (text(&ov.lang, Text::HintSelect, ""), text(&ov.lang, Text::HintBack, ""));
            let warn = text(&ov.lang, Text::ForceClose, "");
            match sysmenu::SysMenu::serve(&bin, pid, (&hints.0, &hints.1), &warn) {
                Ok(s) => ov.server = Some(s),
                Err(why) => {
                    log(&format!("lume-menu not started: {why}"));
                    ov.server_retry = Some(Instant::now() + SERVER_RETRY);
                    return None;
                }
            }
        }
        ov.server.as_mut()
    }

    /// lume-menu is gone or stuck: whatever it drew is forgotten, a new one comes later.
    pub(crate) fn server_ended(&self, ov: &mut Overlay, why: &str) {
        log(why);
        if let Some(s) = ov.server.take() {
            s.close();
        }
        ov.server_retry = Some(Instant::now() + SERVER_RETRY);
        ov.bar_drawn = false;
        ov.menu_drawn = false;
        ov.hint = None;
    }

    /// The menu's state on the screen: to lume-menu when it draws, else RetroArch's widget.
    pub(crate) fn draw_menu(&self, ov: &mut Overlay) {
        if ov.menu_drawn {
            let t = ov.menu.command();
            // the menu closes through close_sysmenu
            if t.is_empty() || ov.server.as_mut().is_some_and(|s| s.send(&t)) {
                return;
            }
            self.server_ended(ov, "lume-menu gone: the menu falls back to RetroArch's widget");
        }
        // the reserve menu has no save state items (D10)
        ov.menu.set_reserve(true);
        let t = ov.menu.draw_text();
        self.ra(&if t.is_empty() { "LUME_MENU -".to_string() } else { format!("LUME_MENU {t}") });
    }

    /// A notice to lume-menu (nothing to draw it with: the log says so).
    pub(crate) fn notice(&self, ov: &mut Overlay, pid: libc::pid_t, n: &slots::Notice) {
        match self.server(ov, pid).map(|s| s.send(&n.line())) {
            Some(true) => {}
            Some(false) => self.server_ended(ov, "notice not shown: lume-menu ended"),
            None => log(&format!("notice not shown (no lume-menu): {}", n.title)),
        }
    }

    /// Opens the system-drawn menu (D14): the group stopped, lume-menu on the game's screen.
    /// False when it could not (lume-menu missing or failing): the caller uses the widget.
    pub(crate) fn open_sysmenu(&self, pid: libc::pid_t, ov: &mut Overlay) -> bool {
        if self.menu_bin().is_none() {
            return false;
        }
        if ov.paused != Some(actions::Paused::Stopped) {
            // a paused RetroArch still presents frames and would cover the menu
            proc::kill_group(pid, libc::SIGSTOP);
            ov.stopped_for_menu = true;
        }
        let line = format!("menu {}", ov.menu.draw_text());
        let answer = match self.server(ov, pid) {
            Some(s) => s.ask(&line, "menu ", sysmenu::OPEN_WAIT),
            None => Err("not running".into()),
        };
        let why = match answer {
            Ok(a) if a == "ok" => {
                ov.menu_drawn = true;
                return true;
            }
            Ok(a) => a.strip_prefix("fail").unwrap_or(&a).trim().to_string(),
            Err(e) => {
                // stuck or gone: a late answer must never count for the next opening
                self.server_ended(ov, &format!("lume-menu: {e}"));
                e
            }
        };
        log(&format!("lume-menu: {why}: the menu falls back to RetroArch's widget"));
        if ov.stopped_for_menu {
            proc::kill_group(pid, libc::SIGCONT);
            ov.stopped_for_menu = false;
        }
        false
    }

    /// The system-drawn menu over a game that goes on: a match, where nobody stops (lume-link D8).
    /// False when it could not: the caller uses RetroArch's widget.
    pub(crate) fn open_live_menu(&self, pid: libc::pid_t, ov: &mut Overlay) -> bool {
        if self.menu_bin().is_none() {
            return false;
        }
        let line = format!("menu-live {}", ov.menu.draw_text());
        let answer = match self.server(ov, pid) {
            Some(s) => s.ask(&line, "menu ", sysmenu::OPEN_WAIT),
            None => Err("not running".into()),
        };
        let why = match answer {
            Ok(a) if a == "ok" => {
                ov.menu_drawn = true;
                return true;
            }
            Ok(a) => a.strip_prefix("fail").unwrap_or(&a).trim().to_string(),
            Err(e) => {
                self.server_ended(ov, &format!("lume-menu: {e}"));
                e
            }
        };
        log(&format!("lume-menu: {why}: the menu of the match falls back to RetroArch's widget"));
        false
    }

    /// The game's picture back from the system-drawn menu.
    pub(crate) fn undraw_menu(&self, ov: &mut Overlay) {
        if std::mem::take(&mut ov.menu_drawn) {
            let r = ov.server.as_mut().map(|s| s.ask("menu -", "menu closed", sysmenu::CLOSE_WAIT));
            if !matches!(r, Some(Ok(_))) {
                // the end of its stdin makes it put the game's picture back; killed when stuck
                self.server_ended(ov, "lume-menu did not give the screen back: ended");
            }
        }
    }

    /// Closes the system-drawn menu: the game's screen back, then the group continues.
    pub(crate) fn close_sysmenu(&self, pid: libc::pid_t, ov: &mut Overlay) {
        self.undraw_menu(ov);
        if ov.stopped_for_menu {
            proc::kill_group(pid, libc::SIGCONT);
            ov.stopped_for_menu = false;
        }
    }

    /// The hint goes away (lume-menu gives its plane back).
    pub(crate) fn hide_hint(&self, ov: &mut Overlay) {
        if ov.hint.take().is_some() {
            if let Some(s) = ov.server.as_mut() {
                s.send("hint -");
            }
        }
    }

    /// Fn+Y in any game (the user, 2026-11-17: from the system, not the emulator): the picture
    /// on the game's screen, without the bar or the hint, in ROMS/screenshots/ named by the game,
    /// the time and the system: `<game>-YYMMDD-HHMMSS.<system>.png` (launcher-adjustments 21.2:
    /// the launcher's Photos read the game and the system from the name, no file beside it).
    /// lume-menu --shot runs once and exits; the loop does not wait for it.
    pub(crate) fn screenshot(&self, l: &Launch, pid: libc::pid_t, ov: &mut Overlay) {
        let Some(bin) = self.menu_bin() else {
            log("screenshot: no lume-menu");
            return;
        };
        let dir = lume_core::paths::storage().join("screenshots");
        let out = dir.join(lume_core::shots::file_name(&game_title(l), &stamp(), &l.system));
        match std::process::Command::new(&bin)
            .arg("--shot")
            .arg(pid.to_string())
            .arg(&out)
            .stdin(std::process::Stdio::null())
            .stdout(std::process::Stdio::null())
            .spawn()
        {
            Ok(c) => ov.shots.push(c),
            Err(e) => log(&format!("screenshot: {}: {e}", bin.display())),
        }
    }

    /// Before the game ends: the menu closes (unpausing), the hint goes, the controls return.
    pub(crate) fn close_overlays(&self, l: &Launch, pid: libc::pid_t, input: Option<RawFd>, ov: &mut Overlay) {
        self.hide_hint(ov);
        if ov.menu.is_open() {
            ov.menu.state = menu::State::Closed;
            self.menu_effect(menu::Effect::Close, l, pid, input, ov);
        }
    }

    /// The renewal of every second: the bar's numbers, the menu and the hint (their widgets
    /// vanish after 3 s without one, so a dead lume-run leaves nothing on the screen), the
    /// capture (the daemon ends it after 2 s of silence).
    pub(crate) fn tick(&self, ov: &mut Overlay, pid: libc::pid_t, input: Option<RawFd>) {
        let text = ov.hud.as_mut().map(|(h, since)| h.sample(since.elapsed().as_secs_f64()));
        if let Some(text) = text {
            self.bar_text(ov, pid, &text);
        }
        if ov.menu.is_open() {
            actions::to_daemon(input, lume_core::input::CAPTURE_ON);
            // the widget vanishes after 3 s without a renewal; lume-menu keeps its picture
            if !ov.menu_drawn {
                self.draw_menu(ov);
            }
        }
        // the pictures of Fn+Y that ended (lume-menu --shot exits on its own)
        ov.shots.retain_mut(|c| !matches!(c.try_wait(), Ok(Some(_))));
        // a match: the other console gone or the game ended there (the game goes on here)
        let st = ov.link_watch.as_ref().map(|_| lume_core::link::LinkState::read(&lume_core::link::state_path()));
        if let Some(p) = st.as_ref().and_then(|s| s.as_ref()).and_then(|s| s.play.as_ref()) {
            ov.link_invite = Some(p.invite);
        }
        // the host of a match the launcher opened (5.2): `serving` once its server listens
        // (the other console's RetroArch tries to connect only once), or after SERVE_WAIT
        if let (false, Some(s), Some(Some(now))) = (ov.link_served, self.link.as_ref(), st.as_ref()) {
            if let Some(r) = linkrun::serve_request(now, &s.input, s.pad.as_deref()) {
                let since = *ov.link_serve_since.get_or_insert_with(Instant::now);
                let up = linkrun::port_listens(s.input.port());
                if up || since.elapsed() >= linkrun::SERVE_WAIT {
                    ov.link_served = true;
                    let sent = lume_core::link::send(&r);
                    let how = if up { "" } else { ", not seen listening" };
                    log(&format!("link: serving on port {}{how} told to lume-link{}", s.input.port(), if sent { "" } else { " (not delivered)" }));
                }
            }
        }
        if let (Some(st), Some(w)) = (st, ov.link_watch.as_mut()) {
            if let Some(ev) = w.observe(st.as_ref()) {
                log(&format!("link: {ev:?}"));
                let n = linkrun::event_notice(&ov.lang, &ev);
                self.notice(ov, pid, &n);
                if ov.call_match {
                    // the match of a call is over: a game alone again, which may call again
                    ov.call_match = false;
                    ov.link_watch = None;
                }
            }
        }
    }
}
