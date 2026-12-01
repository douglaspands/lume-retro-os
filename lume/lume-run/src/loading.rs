//! Progress of a game's start and end for the loading screens (launcher-adjustments 5.2,
//! format in lume_core::progress and docs/LAUNCHER.md).
//!
//! The start (task `load`, 3 steps): the emulator opens (at the spawn), the game loads (the
//! runner answers but has no content yet), the game starts (content loaded, no frame yet);
//! done at the first frame. RetroArch tells it all through GET_STATUS on its network port:
//! `CONTENTLESS`, then `PLAYING|PAUSED ...,frames=<n>` (patch 0004 adds the frame counter).
//! While the start lasts, lume-run asks every ASK_EVERY on a socket of its own; it stops at the
//! first frame, after LOAD_LIMIT, or when the game ends. A RetroArch without the counter is
//! done once its content is loaded. A runner without a network port has nothing to ask: done
//! right after the spawn.
//!
//! The end (task `exit`, 3 steps): saving (the request to end, or the end seen), writing to
//! the card (the game-end hook and the syncfs), back to the launcher (the interface starts;
//! the interface ends it at its first frame, task 5.3).
//!
//! Nothing is published when the progress folder does not exist (no session made it).

use std::net::UdpSocket;
use std::os::fd::{AsRawFd, RawFd};
use std::path::Path;
use std::time::{Duration, Instant};

use lume_core::progress::{Publisher, State};

pub const LOAD_STEPS: [&str; 3] = ["ld_l1", "ld_l2", "ld_l3"];
pub const EXIT_STEPS: [&str; 3] = ["ld_e1", "ld_e2", "ld_e3"];
/// How often GET_STATUS is asked while the game starts
pub const ASK_EVERY: Duration = Duration::from_millis(50);
/// After this, the start is given up on (done, so no screen waits forever)
pub const LOAD_LIMIT: Duration = Duration::from_secs(60);

/// What one GET_STATUS reply says about the start.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Status {
    /// the runner is up, no content yet
    Contentless,
    /// content loaded; the frame counter when the runner has it
    Content(Option<u64>),
}

/// Parses a GET_STATUS reply. The content name in it is never kept.
pub fn parse_status(reply: &str) -> Option<Status> {
    let rest = reply.trim_end().strip_prefix("GET_STATUS ")?;
    if rest.starts_with("CONTENTLESS") {
        return Some(Status::Contentless);
    }
    if !(rest.starts_with("PLAYING") || rest.starts_with("PAUSED")) {
        return None;
    }
    let frames = rest.rsplit_once(",frames=").and_then(|(_, n)| n.trim().parse().ok());
    Some(Status::Content(frames))
}

/// The step a status means (2: loading, 3: starting), or None when it is the first frame.
pub fn step_of(s: Status) -> Option<u32> {
    match s {
        Status::Contentless => Some(2),
        Status::Content(Some(0)) => Some(3),
        Status::Content(_) => None,
    }
}

pub struct LoadWatch {
    publ: Publisher,
    sock: Option<UdpSocket>,
    step: u32,
    next_ask: Instant,
    until: Instant,
    finished: bool,
}

impl LoadWatch {
    /// Starts the watch of a game just spawned: step 1 now. `port` is the runner's network
    /// port (None: a runner without one, done at once).
    pub fn start(mut publ: Publisher, port: Option<u16>, now: Instant) -> LoadWatch {
        if let Err(e) = publ.step(1, 3, LOAD_STEPS[0]) {
            crate::log(&format!("progress not written: {e}"));
        }
        let sock = port.and_then(|p| {
            let s = UdpSocket::bind("127.0.0.1:0").ok()?;
            s.connect(("127.0.0.1", p)).ok()?;
            s.set_nonblocking(true).ok()?;
            Some(s)
        });
        let mut w = LoadWatch { publ, sock, step: 1, next_ask: now, until: now + LOAD_LIMIT, finished: false };
        if w.sock.is_none() {
            w.finish(State::Done);
        }
        w
    }

    #[cfg(test)]
    pub fn finished(&self) -> bool {
        self.finished
    }

    /// The socket to wait on for replies (None once finished).
    pub fn fd(&self) -> Option<RawFd> {
        self.sock.as_ref().filter(|_| !self.finished).map(|s| s.as_raw_fd())
    }

    /// When the loop must wake for the next question (None once finished).
    pub fn wake(&self) -> Option<Instant> {
        (!self.finished).then_some(self.next_ask.min(self.until))
    }

    /// One reply: moves the step forward, or ends at the first frame.
    pub fn on_reply(&mut self, reply: &str) {
        if self.finished {
            return;
        }
        let Some(s) = parse_status(reply) else { return };
        match step_of(s) {
            Some(n) if n > self.step => {
                self.step = n;
                if let Err(e) = self.publ.step(n, 3, LOAD_STEPS[n as usize - 1]) {
                    crate::log(&format!("progress not written: {e}"));
                }
            }
            Some(_) => {}
            None => self.finish(State::Done),
        }
    }

    /// Reads every reply waiting on the socket.
    pub fn on_readable(&mut self) {
        let mut buf = [0u8; 512];
        while let Some(s) = &self.sock {
            match s.recv(&mut buf) {
                Ok(n) => {
                    let reply = String::from_utf8_lossy(&buf[..n]).into_owned();
                    self.on_reply(&reply);
                }
                // nothing more, or the port not open yet (ECONNREFUSED): the next tick asks again
                Err(_) => break,
            }
            if self.finished {
                break;
            }
        }
    }

    /// At each wake: asks again when due; gives up after LOAD_LIMIT.
    pub fn tick(&mut self, now: Instant) {
        if self.finished {
            return;
        }
        if now >= self.until {
            crate::log(&format!("loading: no first frame within {} s", LOAD_LIMIT.as_secs()));
            self.finish(State::Done);
            return;
        }
        if now >= self.next_ask {
            if let Some(s) = &self.sock {
                let _ = s.send(b"GET_STATUS");
            }
            self.next_ask = now + ASK_EVERY;
        }
    }

    /// Ends the start: done (first frame, or given up) or fail (the game ended before).
    pub fn finish(&mut self, state: State) {
        if self.finished {
            return;
        }
        self.finished = true;
        self.sock = None;
        if let Err(e) = self.publ.end(state) {
            crate::log(&format!("progress not written: {e}"));
        }
    }
}

/// The end of a game, step by step (task `exit`).
pub struct ExitSteps {
    publ: Publisher,
    step: u32,
}

impl ExitSteps {
    pub fn new(publ: Publisher) -> ExitSteps {
        ExitSteps { publ, step: 0 }
    }

    /// Step `n` (1 to 3); a step already shown is not written again.
    pub fn to(&mut self, n: u32) {
        if n <= self.step || n as usize > EXIT_STEPS.len() {
            return;
        }
        self.step = n;
        if let Err(e) = self.publ.step(n, 3, EXIT_STEPS[n as usize - 1]) {
            crate::log(&format!("progress not written: {e}"));
        }
    }
}

/// The publishers of one game: None for both when there is no progress folder.
pub fn publishers(dir: &Path) -> (Option<Publisher>, Option<Publisher>) {
    let mut load = Publisher::new(dir, "load");
    let mut exit = Publisher::new(dir, "exit");
    // what a previous game left is gone before this one starts
    if let Some(p) = load.as_mut() {
        let _ = p.clear();
    }
    if let Some(p) = exit.as_mut() {
        let _ = p.clear();
    }
    (load, exit)
}

#[cfg(test)]
mod tests {
    use super::*;
    use lume_core::progress::{Progress, Reader};
    use std::cell::Cell;
    use std::fs;
    use std::path::PathBuf;
    use std::rc::Rc;

    fn tmpdir(name: &str) -> PathBuf {
        let d = std::env::temp_dir().join(format!("lume-run-loading-{name}-{}", std::process::id()));
        let _ = fs::remove_dir_all(&d);
        fs::create_dir_all(&d).unwrap();
        d
    }

    fn clocked(d: &Path, task: &str) -> (Rc<Cell<u64>>, Publisher) {
        let c = Rc::new(Cell::new(1000));
        let c2 = c.clone();
        (c, Publisher::with_clock(d, task, Box::new(move || c2.get())).unwrap())
    }

    fn read(d: &Path, task: &str) -> Progress {
        let mut r = Reader::new(d, task);
        r.poll();
        r.current().cloned().unwrap()
    }

    #[test]
    fn status_replies() {
        assert_eq!(parse_status("GET_STATUS CONTENTLESS"), Some(Status::Contentless));
        assert_eq!(parse_status("GET_STATUS PLAYING snes,Secret Name,crc32=1a2b,frames=0\n"), Some(Status::Content(Some(0))));
        assert_eq!(parse_status("GET_STATUS PAUSED snes,x,crc32=0,frames=42"), Some(Status::Content(Some(42))));
        assert_eq!(parse_status("GET_STATUS PLAYING snes,x,crc32=0"), Some(Status::Content(None)), "RetroArch without patch 0004");
        assert_eq!(parse_status("SOMETHING ELSE"), None);
        assert_eq!(step_of(Status::Contentless), Some(2));
        assert_eq!(step_of(Status::Content(Some(0))), Some(3));
        assert_eq!(step_of(Status::Content(Some(1))), None);
        assert_eq!(step_of(Status::Content(None)), None);
    }

    #[test]
    fn steps_follow_the_replies_with_the_fake_clock() {
        let d = tmpdir("steps");
        let (clock, publ) = clocked(&d, "load");
        let t0 = Instant::now();
        let mut w = LoadWatch::start(publ, Some(9), t0);
        assert_eq!((read(&d, "load").step, read(&d, "load").t), (1, 1000));
        assert_eq!(w.wake(), Some(t0), "asks at once");
        w.tick(t0);
        assert_eq!(w.wake(), Some(t0 + ASK_EVERY));
        clock.set(1010);
        w.on_reply("GET_STATUS CONTENTLESS");
        let p = read(&d, "load");
        assert_eq!((p.step, p.t, p.state), (2, 1010, State::Run));
        w.on_reply("GET_STATUS CONTENTLESS");
        clock.set(1030);
        w.on_reply("GET_STATUS PLAYING snes,Secret Name,crc32=0,frames=0");
        assert_eq!(read(&d, "load").step, 3);
        assert!(!fs::read_to_string(d.join("load")).unwrap().contains("Secret"), "never the game name");
        clock.set(1040);
        w.on_reply("GET_STATUS PLAYING snes,x,crc32=0,frames=1");
        let p = read(&d, "load");
        assert_eq!((p.state, p.step, p.t), (State::Done, 3, 1040));
        assert!(w.finished() && w.fd().is_none() && w.wake().is_none());
    }

    #[test]
    fn a_runner_without_the_counter_is_done_with_its_content() {
        let d = tmpdir("nocounter");
        let (_c, publ) = clocked(&d, "load");
        let mut w = LoadWatch::start(publ, Some(9), Instant::now());
        w.on_reply("GET_STATUS PLAYING snes,x,crc32=0");
        assert_eq!(read(&d, "load").state, State::Done);
    }

    #[test]
    fn a_runner_without_a_port_is_done_at_once() {
        let d = tmpdir("noport");
        let (_c, publ) = clocked(&d, "load");
        let w = LoadWatch::start(publ, None, Instant::now());
        assert!(w.finished());
        let p = read(&d, "load");
        assert_eq!((p.state, p.step), (State::Done, 1));
    }

    #[test]
    fn the_start_is_given_up_after_the_limit() {
        let d = tmpdir("limit");
        let (_c, publ) = clocked(&d, "load");
        let t0 = Instant::now();
        let mut w = LoadWatch::start(publ, Some(9), t0);
        w.tick(t0 + LOAD_LIMIT - Duration::from_millis(1));
        assert!(!w.finished());
        w.tick(t0 + LOAD_LIMIT);
        assert!(w.finished());
        assert_eq!(read(&d, "load").state, State::Done);
    }

    #[test]
    fn a_game_that_ends_while_starting_fails_the_start() {
        let d = tmpdir("ended");
        let (_c, publ) = clocked(&d, "load");
        let mut w = LoadWatch::start(publ, Some(9), Instant::now());
        w.finish(State::Fail);
        w.finish(State::Done);
        assert_eq!(read(&d, "load").state, State::Fail);
    }

    #[test]
    fn a_real_socket_gets_the_answers() {
        let d = tmpdir("socket");
        let ra = UdpSocket::bind("127.0.0.1:0").unwrap();
        let port = ra.local_addr().unwrap().port();
        let (_c, publ) = clocked(&d, "load");
        let t0 = Instant::now();
        let mut w = LoadWatch::start(publ, Some(port), t0);
        w.tick(t0);
        let mut buf = [0u8; 64];
        let (n, from) = ra.recv_from(&mut buf).unwrap();
        assert_eq!(&buf[..n], b"GET_STATUS");
        ra.send_to(b"GET_STATUS PLAYING snes,x,crc32=0,frames=0", from).unwrap();
        std::thread::sleep(Duration::from_millis(50));
        w.on_readable();
        assert_eq!(read(&d, "load").step, 3);
    }

    #[test]
    fn exit_steps_only_forward() {
        let d = tmpdir("exit");
        let (clock, publ) = clocked(&d, "exit");
        let mut x = ExitSteps::new(publ);
        x.to(1);
        clock.set(1100);
        x.to(2);
        x.to(1);
        let p = read(&d, "exit");
        assert_eq!((p.step, p.t), (2, 1100));
        x.to(3);
        assert_eq!(read(&d, "exit").step, 3);
        x.to(4);
        assert_eq!(read(&d, "exit").step, 3);
    }

    #[test]
    fn publishers_need_the_folder_and_clear_what_a_game_left() {
        let d = tmpdir("pubs");
        assert!(matches!(publishers(&d.join("missing")), (None, None)));
        fs::write(d.join("exit"), "old").unwrap();
        let (l, x) = publishers(&d);
        assert!(l.is_some() && x.is_some());
        assert!(!d.join("exit").exists());
    }
}
