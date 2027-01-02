//! The runner's actions during a game (lume-hud-actions D3, D10): RetroArch network commands,
//! a key tapped on the virtual device, a signal to the game's group, and the pause.

use std::net::UdpSocket;
use std::os::fd::RawFd;
use std::time::Duration;

use lume_core::runner::ActionForm;

/// How long the pause waits for RetroArch's GET_STATUS (D10)
pub const STATUS_WAIT: Duration = Duration::from_secs(1);
/// Checks of the PAUSED state after PAUSE_TOGGLE, and the gap before each one
const PAUSE_CHECKS: usize = 8;
const PAUSE_CHECK_GAP: Duration = Duration::from_millis(15);

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Status {
    Playing,
    Paused,
    Contentless,
}

/// One UDP command to RetroArch on 127.0.0.1 (the port of QUIT).
pub fn ra_send(port: u16, cmd: &str) {
    if let Ok(s) = UdpSocket::bind("127.0.0.1:0") {
        let _ = s.send_to(cmd.as_bytes(), ("127.0.0.1", port));
    }
}

/// GET_STATUS: "GET_STATUS PLAYING ...", "GET_STATUS PAUSED ..." or "GET_STATUS
/// CONTENTLESS"; None when nothing answers within `wait`.
pub fn ra_status(port: u16, wait: Duration) -> Option<Status> {
    let s = UdpSocket::bind("127.0.0.1:0").ok()?;
    s.set_read_timeout(Some(wait)).ok()?;
    s.send_to(b"GET_STATUS", ("127.0.0.1", port)).ok()?;
    let mut buf = [0u8; 512];
    let (n, _) = s.recv_from(&mut buf).ok()?;
    let reply = String::from_utf8_lossy(&buf[..n]);
    let word = reply.strip_prefix("GET_STATUS")?.split_whitespace().next()?;
    Some(match word {
        "PLAYING" => Status::Playing,
        "PAUSED" => Status::Paused,
        "CONTENTLESS" => Status::Contentless,
        _ => return None,
    })
}

/// RetroArch's answer to a button map for the open game (patch 0045, docs/CATALOG.md).
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum MapAnswer {
    Ok,
    /// "map" or "no-game"
    Refused(String),
    Silent,
}

/// LUME_PAD_MAP: the map acts from RetroArch's next frame on, paused or not.
pub fn ra_pad_map(port: u16, map: &str, wait: Duration) -> MapAnswer {
    let ask = || -> std::io::Result<String> {
        let s = UdpSocket::bind("127.0.0.1:0")?;
        s.set_read_timeout(Some(wait))?;
        s.send_to(format!("LUME_PAD_MAP {map}").as_bytes(), ("127.0.0.1", port))?;
        let mut buf = [0u8; 128];
        let (n, _) = s.recv_from(&mut buf)?;
        Ok(String::from_utf8_lossy(&buf[..n]).trim().into())
    };
    match ask() {
        Err(_) => MapAnswer::Silent,
        Ok(a) if a == "LUME_PAD_MAP OK" => MapAnswer::Ok,
        Ok(a) => MapAnswer::Refused(a.trim_start_matches("LUME_PAD_MAP ERROR").trim().into()),
    }
}

/// Who paused the game for the menu, so the menu undoes only its own pause.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Paused {
    /// the game was already paused (or has no content): nothing to undo
    Already,
    /// PAUSE_TOGGLE by the menu
    Toggle,
    /// SIGSTOP to the game's group (no pause declared, or RetroArch silent)
    Stopped,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct PauseResult {
    pub paused: Paused,
    /// the application did not answer its pause: the menu offers "Force close"
    pub unresponsive: bool,
}

/// Pauses the game for the menu (D10). `pause` is the runner's pause action.
pub fn pause(pause: Option<&ActionForm>, port: u16, pgid: libc::pid_t, log: &dyn Fn(&str)) -> PauseResult {
    match pause {
        Some(ActionForm::RetroarchPause) => match ra_status(port, STATUS_WAIT) {
            Some(Status::Playing) => {
                ra_send(port, "PAUSE_TOGGLE");
                // RetroArch toggles on its next frame: a few short checks before the warning
                // (one answer right after the toggle still said PLAYING in the vm)
                let paused = (0..PAUSE_CHECKS).any(|_| {
                    std::thread::sleep(PAUSE_CHECK_GAP);
                    ra_status(port, STATUS_WAIT) == Some(Status::Paused)
                });
                if !paused {
                    log("pause: RetroArch did not report PAUSED after PAUSE_TOGGLE");
                }
                PauseResult { paused: Paused::Toggle, unresponsive: false }
            }
            Some(_) => PauseResult { paused: Paused::Already, unresponsive: false },
            None => {
                log("pause: no answer from RetroArch in 1 s: the game is stopped");
                stop_group(pgid, true);
                PauseResult { paused: Paused::Stopped, unresponsive: true }
            }
        },
        Some(other @ (ActionForm::RetroarchCmd(_) | ActionForm::Key(_) | ActionForm::Pad(_) | ActionForm::Signal(_))) => {
            // a pause action of another form toggles; it cannot tell if the game was paused
            log(&format!("pause: {} (no status to check)", other.to_value()));
            PauseResult { paused: Paused::Already, unresponsive: false }
        }
        None => {
            stop_group(pgid, true);
            PauseResult { paused: Paused::Stopped, unresponsive: false }
        }
    }
}

/// Waits until RetroArch reports `want`, with the same short checks as the pause; false when
/// it never does. RetroArch acts on a network command on its next frame, so two commands sent
/// back to back land in the same frame: the menu's Reset waits for PLAYING before the RESET.
pub fn wait_status(port: u16, want: Status) -> bool {
    (0..PAUSE_CHECKS).any(|_| {
        std::thread::sleep(PAUSE_CHECK_GAP);
        ra_status(port, STATUS_WAIT) == Some(want)
    })
}

/// How long RetroArch takes to pause again after a RESET received while paused: it runs 8
/// frames to blank the core's output (`run_frames_and_pause`, retroarch.c CMD_EVENT_RESET),
/// about 150 ms at 54 Hz; waited with margin.
const RESET_SETTLE: Duration = Duration::from_millis(300);

/// The menu's Reset on a RetroArch runner, with the game still paused by the menu (the caller
/// closed the menu without resuming): the RESET while paused, which RetroArch handles by
/// running 8 frames and pausing again, then, when the menu had paused it, the unpause and a
/// check that the game runs (GA36 2026-11-23: an unpause and a RESET sent together left the
/// game paused, because the RESET landed while paused and RetroArch paused again).
pub fn reset_retroarch(port: u16, cmd: &str, menu_paused: bool, log: &dyn Fn(&str)) {
    ra_send(port, cmd);
    std::thread::sleep(RESET_SETTLE);
    if !menu_paused {
        return;
    }
    if !wait_status(port, Status::Paused) {
        log("reset: RetroArch not PAUSED again after the RESET");
    }
    for _ in 0..2 {
        ra_send(port, "PAUSE_TOGGLE");
        if wait_status(port, Status::Playing) {
            return;
        }
    }
    log("reset: the game stays paused after the RESET");
}

/// How long a resume waits for each answer, and how many times it may send the toggle
const RESUME_WAIT: Duration = Duration::from_millis(300);
const RESUME_TRIES: usize = 3;

/// Undoes our own pause; false when RetroArch still says PAUSED at the end. RetroArch takes a toggle
/// only when its frame before had none, and two in one frame are one: a toggle can be lost, and the
/// game stayed paused with the menu closed (the user, 2026-12-30). So it is sent again, but only after
/// three answers of PAUSED: each one is asked for after the one before came, so the toggle was read by
/// then and a second one cannot undo a late first.
pub fn resume(how: Paused, port: u16, pgid: libc::pid_t, log: &dyn Fn(&str)) -> bool {
    match how {
        Paused::Already => return true,
        Paused::Stopped => {
            stop_group(pgid, false);
            return true;
        }
        Paused::Toggle => {}
    }
    for n in 0..RESUME_TRIES {
        ra_send(port, "PAUSE_TOGGLE");
        let paused = (0..3).all(|_| {
            std::thread::sleep(PAUSE_CHECK_GAP);
            ra_status(port, RESUME_WAIT) == Some(Status::Paused)
        });
        // PLAYING, or no answer: a toggle sent blindly could pause the game
        if !paused {
            if n > 0 {
                log(&format!("resume: the game went on after {} PAUSE_TOGGLE", n + 1));
            }
            return true;
        }
    }
    log("resume: the game stays paused");
    false
}

fn stop_group(pgid: libc::pid_t, stop: bool) {
    unsafe {
        libc::kill(-pgid, if stop { libc::SIGSTOP } else { libc::SIGCONT });
    }
}

/// Sends a `tap` (a keyboard key or a pad button) to the input daemon.
fn send_tap(input: Option<RawFd>, code: &str, msg: Result<String, String>, log: &dyn Fn(&str)) {
    match (input, msg) {
        (Some(fd), Ok(msg)) => {
            let sent = unsafe { libc::send(fd, msg.as_ptr().cast(), msg.len(), libc::MSG_NOSIGNAL | libc::MSG_DONTWAIT) };
            if sent != msg.len() as isize {
                log(&format!("tap {code} not sent to the input daemon"));
            }
        }
        (None, _) => log(&format!("tap {code}: no input daemon")),
        (_, Err(e)) => log(&e),
    }
}

/// Carries out one action by the runner's form; false when the runner does not declare it
/// (the caller logs `action <a> not supported by runner <id>`).
pub fn run(form: Option<&ActionForm>, port: u16, pgid: libc::pid_t, input: Option<RawFd>, log: &dyn Fn(&str)) -> bool {
    match form {
        None => false,
        Some(ActionForm::RetroarchCmd(cmd)) => {
            ra_send(port, cmd);
            true
        }
        Some(ActionForm::Key(key)) => {
            send_tap(input, key, lume_core::input::tap(key), log);
            true
        }
        Some(ActionForm::Pad(button)) => {
            send_tap(input, button, lume_core::input::pad_tap(button), log);
            true
        }
        Some(ActionForm::Signal(name)) => {
            if let Some(sig) = ActionForm::signal_number(name) {
                unsafe { libc::kill(-pgid, sig) };
            }
            true
        }
        Some(ActionForm::RetroarchPause) => {
            // only valid for pause, which goes through pause()
            false
        }
    }
}

/// A message to the input daemon (`capture on`, `capture off`).
pub fn to_daemon(input: Option<RawFd>, msg: &str) {
    if let Some(fd) = input {
        unsafe { libc::send(fd, msg.as_ptr().cast(), msg.len(), libc::MSG_NOSIGNAL | libc::MSG_DONTWAIT) };
    }
}
