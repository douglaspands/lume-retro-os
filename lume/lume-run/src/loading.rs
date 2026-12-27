//! Progress of a game's start and end for the loading screens (launcher-adjustments 5.2,
//! format in lume_core::progress and docs/LAUNCHER.md).
//!
//! The start (task `load`, 3 steps): the emulator opens (at the spawn), the game loads, the
//! game starts; done at the first frame.
//!
//! The steps come from the runner's processes, as the kernel shows them ([`ProcLook`], task
//! 16.4), the same for every runner: with a core (RetroArch), step 2 when the core's `.so` is
//! in `/proc/<pid>/maps` and step 3 when the game's file is open (`/proc/<pid>/fd`, or mapped);
//! without a core (PPSSPP, ports, LÖVE), step 2 when the game's file is open and step 3 when
//! the process opens the display (`/dev/dri/card*`). The processes are the game's cgroup
//! (`cgroup.procs`), else the child and its children (`task/*/children`), so a frontend script
//! that execs or forks the real program is followed. A step seen late is not lost: a later one
//! counts for the ones before. Only what is still missing is read, at the ASK_EVERY pace, and
//! nothing once every mark was seen or the start is over. The paths are compared, never written:
//! the progress file has keys only, the log the times.
//!
//! The first frame comes from RetroArch's GET_STATUS on its network port (RetroArch is launched
//! with the content, so it only answers once the content is loaded and its loop runs: its
//! replies alone moved the bar at the very end, the GA36 on 2026-12-12): `PLAYING|PAUSED
//! ...,frames=<n>` (patch 0004 adds the frame counter); `CONTENTLESS` (step 2) and `frames=0`
//! (step 3) still count. lume-run asks every ASK_EVERY on a socket of its own; it stops at the
//! first frame, after LOAD_LIMIT, or when the game ends. A RetroArch without the counter is
//! done once its content is loaded.
//!
//! A runner without a network port has no first frame to tell: it is done when it opens the
//! display (its picture comes right after, and the loading screen leaves when a picture of
//! another program is on the screen), or after NO_PORT_LIMIT; with nothing to look at in /proc
//! either (no pid), done right after the spawn.
//!
//! A game that lives by the clock (`needs_clock` of the catalog; tamagotchi-core D4) has a fourth
//! step: the time that went by with it closed, lived before the first frame. The core leaves
//! how long that takes, in hundredths of a second, in the file of the variable `LUME_LOAD_AWAY`
//! (`.load.away` in the progress folder); the bar of the step follows it, and nothing is learned
//! from it.
//!
//! The end (task `exit`, 3 steps): saving (the request to end, or the end seen), writing to
//! the card (the game-end hook and the syncfs), back to the launcher (the interface starts;
//! the interface ends it at its first frame, task 5.3).
//!
//! Nothing is published when the progress folder does not exist (no session made it).

use std::net::UdpSocket;
use std::os::fd::{AsRawFd, RawFd};
use std::os::unix::ffi::OsStrExt;
use std::path::{Path, PathBuf};
use std::time::{Duration, Instant};

use lume_core::progress::{Publisher, State};

pub const LOAD_STEPS: [&str; 3] = ["ld_l1", "ld_l2", "ld_l3"];
/// The fourth step of a game that lives by the clock, and the file its core announces it in.
pub const AWAY_STEP: &str = "ld_away";
pub const AWAY_FILE: &str = ".load.away";
pub const EXIT_STEPS: [&str; 3] = ["ld_e1", "ld_e2", "ld_e3"];
/// How often GET_STATUS is asked (and /proc looked at) while the game starts
pub const ASK_EVERY: Duration = Duration::from_millis(50);
/// After this, the start is given up on (done, so no screen waits forever)
pub const LOAD_LIMIT: Duration = Duration::from_secs(60);
/// A runner without a network port that never opens the display (a framebuffer program):
/// done after this, so /proc is not read for long
pub const NO_PORT_LIMIT: Duration = Duration::from_secs(15);
/// At most this many processes of the game are looked at
const MAX_PROCS: usize = 32;

/// The marks of a start seen in /proc.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub struct Seen {
    /// the core's `.so` is mapped
    pub core: bool,
    /// the game's file is open (or mapped)
    pub content: bool,
    /// the display (`/dev/dri/card*`) is open
    pub display: bool,
}

/// The core and the game's file of a launch, from its argv: the core is the argument after
/// `-L` (the libretro runners' exec, runners.d); the game's file is the argument that is the
/// launch's `path` (absolute) or ends with `/<path>` (`{rom}` is `<roms>/<system>/<path>`).
pub fn targets(argv: &[String], path: &str) -> (Option<String>, Option<String>) {
    let core = argv.windows(2).find(|w| w[0] == "-L").map(|w| w[1].clone()).filter(|c| !c.is_empty());
    let content = (!path.is_empty())
        .then(|| {
            let tail = format!("/{}", path.trim_start_matches('/'));
            argv.iter().skip(1).rev().find(|a| a.as_str() == path || a.ends_with(&tail)).cloned()
        })
        .flatten();
    (core, content)
}

/// The path as the kernel shows it in maps and fd links (symbolic links resolved); as given
/// when it cannot be resolved.
fn real(p: &str) -> Vec<u8> {
    std::fs::canonicalize(p).map(|r| r.into_os_string()).unwrap_or_else(|_| p.into()).as_bytes().to_vec()
}

/// The runner's processes under /proc while the game starts (task 16.4).
pub struct ProcLook {
    root: PathBuf,
    /// `cgroup.procs` of the game's cgroup
    procs: Option<PathBuf>,
    pid: i32,
    core: Option<Vec<u8>>,
    content: Option<Vec<u8>>,
    seen: Seen,
}

impl ProcLook {
    /// `root` is /proc (a folder of the tests); `procs` the cgroup's list of processes.
    pub fn new(root: &Path, procs: Option<PathBuf>, pid: i32, core: Option<&str>, content: Option<&str>) -> ProcLook {
        ProcLook { root: root.to_path_buf(), procs, pid, core: core.map(real), content: content.map(real), seen: Seen::default() }
    }

    pub fn has_core(&self) -> bool {
        self.core.is_some()
    }

    /// The game's processes: the cgroup's, else the child and its descendants.
    fn pids(&self) -> Vec<i32> {
        if let Some(t) = self.procs.as_ref().and_then(|p| std::fs::read_to_string(p).ok()) {
            let v: Vec<i32> = t.split_whitespace().filter_map(|s| s.parse().ok()).take(MAX_PROCS).collect();
            if !v.is_empty() {
                return v;
            }
        }
        let mut v = vec![self.pid];
        let mut i = 0;
        while i < v.len() && v.len() < MAX_PROCS {
            let p = v[i];
            let kids = std::fs::read_to_string(self.root.join(format!("{p}/task/{p}/children"))).unwrap_or_default();
            v.extend(kids.split_whitespace().filter_map(|s| s.parse::<i32>().ok()).filter(|k| !v.contains(k)).collect::<Vec<_>>());
            i += 1;
        }
        v.truncate(MAX_PROCS);
        v
    }

    /// Looks for what is still missing of `want` and returns everything seen so far.
    pub fn look(&mut self, want: Seen) -> Seen {
        let need = |want: bool, seen: bool| want && !seen;
        let maps = need(want.core && self.core.is_some(), self.seen.core);
        let fds = need(want.content && self.content.is_some(), self.seen.content) || need(want.display, self.seen.display);
        if !maps && !fds {
            return self.seen;
        }
        for pid in self.pids() {
            let dir = self.root.join(pid.to_string());
            if maps && !self.seen.core {
                if let Ok(t) = std::fs::read(dir.join("maps")) {
                    for line in t.split(|b| *b == b'\n') {
                        if self.core.as_deref().is_some_and(|c| ends_with_path(line, c)) {
                            self.seen.core = true;
                        }
                        if self.content.as_deref().is_some_and(|c| ends_with_path(line, c)) {
                            self.seen.content = true;
                        }
                    }
                }
            }
            if fds && !(self.seen.content && self.seen.display) {
                let Ok(rd) = std::fs::read_dir(dir.join("fd")) else { continue };
                for e in rd.flatten() {
                    let Ok(to) = std::fs::read_link(e.path()) else { continue };
                    let to = to.as_os_str().as_bytes();
                    if self.content.as_deref() == Some(to) {
                        self.seen.content = true;
                    }
                    if to.starts_with(b"/dev/dri/card") {
                        self.seen.display = true;
                    }
                }
            }
        }
        self.seen
    }
}

/// A maps line naming `path` (the last field, after a space).
fn ends_with_path(line: &[u8], path: &[u8]) -> bool {
    line.len() > path.len() && line.ends_with(path) && line[line.len() - path.len() - 1] == b' '
}

/// The step the marks mean: with a core, the core loaded (2) then the game's file (3); without
/// one, the game's file (2) then the display (3). A later mark counts for the ones before.
pub fn step_of_seen(s: Seen, has_core: bool) -> u32 {
    if has_core {
        if s.content {
            3
        } else if s.core {
            2
        } else {
            1
        }
    } else if s.display {
        3
    } else if s.content {
        2
    } else {
        1
    }
}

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
    total: u32,
    /// where the core announces the time away (None: not such a game, or announced already)
    away: Option<PathBuf>,
    sock: Option<UdpSocket>,
    /// the runner's processes, while a mark is still missing
    look: Option<ProcLook>,
    /// the runner has a network port (its first frame ends the start)
    port: bool,
    step: u32,
    started: Instant,
    next_ask: Instant,
    until: Instant,
    finished: bool,
}

impl LoadWatch {
    /// Starts the watch of a game just spawned: step 1 now. `port` is the runner's network
    /// port; `look` its processes (None: a runner with neither is done at once).
    /// `away` is the file of the fourth step of a game that lives by the clock.
    pub fn start(mut publ: Publisher, port: Option<u16>, look: Option<ProcLook>, away: Option<PathBuf>, now: Instant) -> LoadWatch {
        let total = 3 + u32::from(away.is_some());
        if let Err(e) = publ.step(1, total, LOAD_STEPS[0]) {
            crate::log(&format!("progress not written: {e}"));
        }
        let sock = port.and_then(|p| {
            let s = UdpSocket::bind("127.0.0.1:0").ok()?;
            s.connect(("127.0.0.1", p)).ok()?;
            s.set_nonblocking(true).ok()?;
            Some(s)
        });
        let has_port = sock.is_some();
        let limit = if has_port { LOAD_LIMIT } else { NO_PORT_LIMIT };
        let mut w = LoadWatch { publ, total, away, sock, look, port: has_port, step: 1, started: now, next_ask: now, until: now + limit, finished: false };
        if !w.port && w.look.is_none() {
            w.finish(State::Done);
        }
        w
    }

    /// The marks still worth looking for: the ones of the steps, and the display when it ends
    /// the start of a runner without a port.
    fn wanted(&self, has_core: bool) -> Seen {
        Seen { core: has_core && self.step < 2, content: self.step < 3, display: (!has_core && self.step < 3) || !self.port }
    }

    /// One look at /proc: the step forward, or the end of a runner without a port.
    fn look_proc(&mut self, now: Instant) {
        let Some(has_core) = self.look.as_ref().map(ProcLook::has_core) else { return };
        let want = self.wanted(has_core);
        let Some(seen) = self.look.as_mut().map(|l| l.look(want)) else { return };
        let ms = now.saturating_duration_since(self.started).as_millis();
        let n = step_of_seen(seen, has_core);
        if n > self.step {
            crate::log(&format!("loading: step {n} after {ms} ms"));
            self.to_step(n);
        }
        if !self.port && seen.display {
            crate::log(&format!("loading: display open after {ms} ms"));
            self.finish(State::Done);
            return;
        }
        // nothing more to find: /proc is not read again
        let want = self.wanted(has_core);
        let missing = (want.core && !seen.core) || (want.content && !seen.content && self.look.as_ref().is_some_and(|l| l.content.is_some())) || (want.display && !seen.display);
        if !missing {
            self.look = None;
        }
    }

    fn to_step(&mut self, n: u32) {
        if n <= self.step || n as usize > LOAD_STEPS.len() {
            return;
        }
        self.step = n;
        if let Err(e) = self.publ.step(n, self.total, LOAD_STEPS[n as usize - 1]) {
            crate::log(&format!("progress not written: {e}"));
        }
    }

    /// The step of the time away, once the core said how long it takes.
    fn look_away(&mut self) {
        let Some(cs) = self.away.as_ref().and_then(|p| std::fs::read_to_string(p).ok()).and_then(|t| t.strip_suffix('\n')?.parse::<u64>().ok()) else { return };
        self.drop_away();
        crate::log(&format!("loading: the time away after {} ms, {} ms to go", self.started.elapsed().as_millis(), cs.saturating_mul(10)));
        self.step = self.total;
        let p = lume_core::progress::Progress::steps(self.total, self.total, AWAY_STEP).with_expect(cs.clamp(1, 60_000));
        if let Err(e) = self.publ.publish(p) {
            crate::log(&format!("progress not written: {e}"));
        }
        self.publ.unmeasured();
    }

    fn drop_away(&mut self) {
        if let Some(p) = self.away.take() {
            let _ = std::fs::remove_file(p);
        }
    }

    /// The start is over: the first frame came, the watch gave up, or the game ended.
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
            Some(n) => self.to_step(n),
            None => {
                crate::log(&format!("loading: first frame after {} ms", self.started.elapsed().as_millis()));
                self.finish(State::Done)
            }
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
            let limit = if self.port { LOAD_LIMIT } else { NO_PORT_LIMIT };
            crate::log(&format!("loading: no first frame within {} s", limit.as_secs()));
            // a start given up on is not a time to learn (task 16.7)
            self.publ.forget();
            self.finish(State::Done);
            return;
        }
        if now >= self.next_ask {
            if let Some(s) = &self.sock {
                let _ = s.send(b"GET_STATUS");
            }
            self.look_proc(now);
            self.look_away();
            self.next_ask = now + ASK_EVERY;
        }
    }

    /// Ends the start: done (first frame, or given up) or fail (the game ended before).
    pub fn finish(&mut self, state: State) {
        if self.finished {
            return;
        }
        self.finished = true;
        self.drop_away();
        self.sock = None;
        self.look = None;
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

/// The publishers of one game: None for both when there is no progress folder. Both learn
/// their step times (task 16.7) in `store` (`steptimes::path()`, on the card) under `variant`
/// (`steptimes::variant(runner, core)`): the start records them at its first frame, the end
/// when the launcher ends it at its first frame (`Publisher::adopt`).
pub fn publishers(dir: &Path, store: &Path, variant: &str) -> (Option<Publisher>, Option<Publisher>) {
    let mut load = Publisher::new(dir, "load").map(|p| p.learning(store, variant));
    let mut exit = Publisher::new(dir, "exit").map(|p| p.learning(store, variant));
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

    fn tmpdir(name: &str) -> lume_core::testdir::TestDir {
        lume_core::testdir::TestDir::create(&format!("lume-run-loading-{name}"))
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
        let mut w = LoadWatch::start(publ, Some(9), None, None, t0);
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
    fn the_time_away_is_a_fourth_step_with_the_time_that_the_core_says() {
        let d = tmpdir("away");
        let (clock, publ) = clocked(&d, "load");
        let store = d.join("step-times");
        let publ = publ.learning(&store, "retroarch/tamalibretro");
        let file = d.join(AWAY_FILE);
        let t0 = Instant::now();
        let mut w = LoadWatch::start(publ, Some(9), None, Some(file.clone()), t0);
        assert_eq!((read(&d, "load").step, read(&d, "load").total), (1, 4));
        w.on_reply("GET_STATUS PLAYING tama,x,crc32=0,frames=0");
        assert_eq!((read(&d, "load").step, read(&d, "load").total), (3, 4));
        // half written, or nothing of ours: waits
        for bad in ["", "12", "x\n"] {
            fs::write(&file, bad).unwrap();
            w.look_away();
            assert_eq!(read(&d, "load").step, 3, "{bad:?}");
        }
        clock.set(1300);
        fs::write(&file, "450\n").unwrap();
        w.tick(t0 + ASK_EVERY * 2);
        let p = read(&d, "load");
        assert_eq!((p.step, p.total, p.expect, p.t), (4, 4, Some(450), 1300));
        assert_eq!(p.label, lume_core::progress::Label::Step(AWAY_STEP.into()));
        assert!(!file.exists());
        // a late answer of the steps before does not bring the bar back
        w.on_reply("GET_STATUS PLAYING tama,x,crc32=0,frames=0");
        assert_eq!(read(&d, "load").step, 4);
        clock.set(1800);
        w.on_reply("GET_STATUS PLAYING tama,x,crc32=0,frames=1");
        assert_eq!((read(&d, "load").state, w.finished()), (State::Done, true));
        let learned = fs::read_to_string(&store).unwrap();
        assert!(learned.contains("tamalibretro 3 ") && !learned.contains("tamalibretro 4 "), "{learned}");
        assert!(!lume_core::loading::text("pt", AWAY_STEP).is_empty() && lume_core::loading::text("pt", AWAY_STEP) != AWAY_STEP);
    }

    #[test]
    fn a_game_with_nothing_to_catch_up_ends_from_the_third_step() {
        let d = tmpdir("away-none");
        let (_c, publ) = clocked(&d, "load");
        let file = d.join(AWAY_FILE);
        let mut w = LoadWatch::start(publ, Some(9), None, Some(file.clone()), Instant::now());
        w.on_reply("GET_STATUS PLAYING tama,x,crc32=0,frames=1");
        assert_eq!((read(&d, "load").state, read(&d, "load").step), (State::Done, 1));
        assert!(!file.exists());
    }

    #[test]
    fn a_runner_without_the_counter_is_done_with_its_content() {
        let d = tmpdir("nocounter");
        let (_c, publ) = clocked(&d, "load");
        let mut w = LoadWatch::start(publ, Some(9), None, None, Instant::now());
        w.on_reply("GET_STATUS PLAYING snes,x,crc32=0");
        assert_eq!(read(&d, "load").state, State::Done);
    }

    #[test]
    fn a_runner_without_a_port_is_done_at_once() {
        let d = tmpdir("noport");
        let (_c, publ) = clocked(&d, "load");
        let w = LoadWatch::start(publ, None, None, None, Instant::now());
        assert!(w.finished());
        let p = read(&d, "load");
        assert_eq!((p.state, p.step), (State::Done, 1));
    }

    #[test]
    fn the_start_is_given_up_after_the_limit() {
        let d = tmpdir("limit");
        let (_c, publ) = clocked(&d, "load");
        let t0 = Instant::now();
        let mut w = LoadWatch::start(publ, Some(9), None, None, t0);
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
        let mut w = LoadWatch::start(publ, Some(9), None, None, Instant::now());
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
        let mut w = LoadWatch::start(publ, Some(port), None, None, t0);
        w.tick(t0);
        let mut buf = [0u8; 64];
        let (n, from) = ra.recv_from(&mut buf).unwrap();
        assert_eq!(&buf[..n], b"GET_STATUS");
        ra.send_to(b"GET_STATUS PLAYING snes,x,crc32=0,frames=0", from).unwrap();
        std::thread::sleep(Duration::from_millis(50));
        w.on_readable();
        assert_eq!(read(&d, "load").step, 3);
    }

    /// A fake /proc: `<root>/<pid>/{maps,fd/,task/<pid>/children}`, filled as the test goes.
    struct FakeProc {
        root: PathBuf,
        fds: u32,
    }

    impl FakeProc {
        fn new(d: &Path, pids: &[i32]) -> FakeProc {
            let root = d.join("proc");
            for p in pids {
                fs::create_dir_all(root.join(format!("{p}/fd"))).unwrap();
                fs::create_dir_all(root.join(format!("{p}/task/{p}"))).unwrap();
                fs::write(root.join(format!("{p}/maps")), "00400000-00500000 r-xp 00000000 b3:02 1234 /usr/bin/retroarch\n").unwrap();
            }
            FakeProc { root, fds: 3 }
        }

        fn map(&self, pid: i32, path: &Path) {
            let f = self.root.join(format!("{pid}/maps"));
            let mut t = fs::read_to_string(&f).unwrap();
            t.push_str(&format!("b6a00000-b6c00000 r-xp 00000000 b3:02 99 {}\n", path.display()));
            fs::write(f, t).unwrap();
        }

        fn open(&mut self, pid: i32, target: &Path) {
            std::os::unix::fs::symlink(target, self.root.join(format!("{pid}/fd/{}", self.fds))).unwrap();
            self.fds += 1;
        }

        fn child(&self, pid: i32, kid: i32) {
            fs::write(self.root.join(format!("{pid}/task/{pid}/children")), format!("{kid} ")).unwrap();
        }
    }

    /// A core and a game's file on disk (canonical paths, as the kernel shows them).
    fn files(d: &Path) -> (PathBuf, PathBuf) {
        let core = d.join("cores/snes9x_libretro.so");
        let rom = d.join("roms/snes/Secret Name (USA).zip");
        for f in [&core, &rom] {
            fs::create_dir_all(f.parent().unwrap()).unwrap();
            fs::write(f, "x").unwrap();
        }
        (fs::canonicalize(core).unwrap(), fs::canonicalize(rom).unwrap())
    }

    trait Key {
        fn text_key(&self) -> &str;
    }

    impl Key for Progress {
        fn text_key(&self) -> &str {
            match &self.label {
                lume_core::progress::Label::Step(k) | lume_core::progress::Label::Unit(k) => k,
            }
        }
    }

    fn no_path_leaks(d: &Path) {
        let t = fs::read_to_string(d.join("load")).unwrap();
        assert!(!t.contains("Secret") && !t.contains("roms") && !t.contains(".so"), "keys only: {t}");
    }

    #[test]
    fn targets_of_a_launch() {
        let ra: Vec<String> = ["/usr/libexec/lume/frontends/retroarch", "--lume-set", "state_slot=0", "-L", "/usr/lib/libretro/snes9x_libretro.so", "/storage/roms/snes/sub/A b.zip"]
            .map(String::from)
            .into();
        assert_eq!(targets(&ra, "sub/A b.zip"), (Some("/usr/lib/libretro/snes9x_libretro.so".into()), Some("/storage/roms/snes/sub/A b.zip".into())));
        let pp: Vec<String> = ["/usr/libexec/lume/ppsspp-run", "/storage/roms/psp/G.iso"].map(String::from).into();
        assert_eq!(targets(&pp, "G.iso"), (None, Some("/storage/roms/psp/G.iso".into())));
        assert_eq!(targets(&pp, "/storage/roms/psp/G.iso").1.as_deref(), Some("/storage/roms/psp/G.iso"), "an absolute path");
        // a name that is only the end of another name is not the file
        assert_eq!(targets(&pp, "o/G.iso").1, None);
        assert_eq!(targets(&pp, ""), (None, None));
        assert_eq!(targets(&["/bin/ra".to_string(), "-L".into()], "x"), (None, None));
    }

    #[test]
    fn steps_from_proc_with_a_core_then_the_first_frame() {
        let d = tmpdir("proccore");
        let (core, rom) = files(&d);
        let mut fp = FakeProc::new(&d, &[100, 101]);
        // the frontend script (100) forks the real program (101)
        fp.child(100, 101);
        let (clock, publ) = clocked(&d, "load");
        let look = ProcLook::new(&fp.root, None, 100, Some(core.to_str().unwrap()), Some(rom.to_str().unwrap()));
        let t0 = Instant::now();
        let mut w = LoadWatch::start(publ, Some(9), Some(look), None, t0);
        let mut t = t0;
        let mut tick = |w: &mut LoadWatch| {
            t += ASK_EVERY;
            w.tick(t);
        };
        tick(&mut w);
        assert_eq!(read(&d, "load").step, 1, "nothing yet");
        clock.set(1100);
        fp.map(101, &core);
        tick(&mut w);
        let p = read(&d, "load");
        assert_eq!((p.step, p.t, p.text_key()), (2, 1100, "ld_l2"));
        // RetroArch answers nothing before its content: the steps do not wait for it
        clock.set(1200);
        fp.open(101, Path::new("/dev/null"));
        tick(&mut w);
        assert_eq!(read(&d, "load").step, 2);
        fp.open(101, &rom);
        tick(&mut w);
        let p = read(&d, "load");
        assert_eq!((p.step, p.t, p.state), (3, 1200, State::Run));
        assert!(w.look.is_none(), "/proc is not read once every mark was seen");
        no_path_leaks(&d);
        clock.set(1300);
        w.on_reply("GET_STATUS PLAYING snes,Secret Name,crc32=0,frames=0");
        assert_eq!(read(&d, "load").state, State::Run);
        w.on_reply("GET_STATUS PLAYING snes,Secret Name,crc32=0,frames=2");
        let p = read(&d, "load");
        assert_eq!((p.state, p.step, p.t), (State::Done, 3, 1300));
        no_path_leaks(&d);
    }

    #[test]
    fn a_step_seen_late_counts_for_the_ones_before() {
        let d = tmpdir("proclate");
        let (core, rom) = files(&d);
        let mut fp = FakeProc::new(&d, &[200]);
        let (_c, publ) = clocked(&d, "load");
        let look = ProcLook::new(&fp.root, None, 200, Some(core.to_str().unwrap()), Some(rom.to_str().unwrap()));
        let t0 = Instant::now();
        let mut w = LoadWatch::start(publ, Some(9), Some(look), None, t0);
        // the core and the game's file both appear between two looks
        fp.map(200, &core);
        fp.open(200, &rom);
        w.tick(t0);
        assert_eq!(read(&d, "load").step, 3);
    }

    #[test]
    fn the_cgroup_lists_the_processes() {
        let d = tmpdir("proccg");
        let (core, rom) = files(&d);
        let fp = FakeProc::new(&d, &[300, 377]);
        fs::write(d.join("cgroup.procs"), "300\n377\n").unwrap();
        let (_c, publ) = clocked(&d, "load");
        let look = ProcLook::new(&fp.root, Some(d.join("cgroup.procs")), 300, Some(core.to_str().unwrap()), Some(rom.to_str().unwrap()));
        let t0 = Instant::now();
        let mut w = LoadWatch::start(publ, Some(9), Some(look), None, t0);
        // no children file: only the cgroup knows 377
        fp.map(377, &core);
        w.tick(t0);
        assert_eq!(read(&d, "load").step, 2);
    }

    #[test]
    fn a_runner_without_a_core_or_a_port_ends_at_the_display() {
        let d = tmpdir("procnative");
        let (_core, rom) = files(&d);
        let mut fp = FakeProc::new(&d, &[400]);
        let (clock, publ) = clocked(&d, "load");
        let look = ProcLook::new(&fp.root, None, 400, None, Some(rom.to_str().unwrap()));
        let t0 = Instant::now();
        let mut w = LoadWatch::start(publ, None, Some(look), None, t0);
        assert!(!w.finished(), "watched through /proc");
        assert_eq!(w.fd(), None, "no socket");
        assert_eq!(w.wake(), Some(t0));
        w.tick(t0);
        assert_eq!(read(&d, "load").step, 1);
        clock.set(1050);
        fp.open(400, &rom);
        w.tick(t0 + ASK_EVERY);
        assert_eq!((read(&d, "load").step, read(&d, "load").text_key()), (2, "ld_l2"));
        clock.set(1090);
        fp.open(400, Path::new("/dev/dri/card0"));
        w.tick(t0 + ASK_EVERY * 2);
        let p = read(&d, "load");
        assert_eq!((p.state, p.step, p.t), (State::Done, 3, 1090));
        assert!(w.finished() && w.wake().is_none());
        no_path_leaks(&d);
    }

    #[test]
    fn a_runner_without_a_port_that_never_opens_the_display_is_given_up() {
        let d = tmpdir("procnodisplay");
        let fp = FakeProc::new(&d, &[500]);
        let (_c, publ) = clocked(&d, "load");
        let t0 = Instant::now();
        let mut w = LoadWatch::start(publ, None, Some(ProcLook::new(&fp.root, None, 500, None, None)), None, t0);
        w.tick(t0 + NO_PORT_LIMIT - Duration::from_millis(1));
        assert!(!w.finished());
        w.tick(t0 + NO_PORT_LIMIT);
        assert_eq!(read(&d, "load").state, State::Done);
    }

    #[test]
    fn a_game_that_ends_while_loading_fails_and_proc_is_left_alone() {
        let d = tmpdir("procend");
        let (core, rom) = files(&d);
        let fp = FakeProc::new(&d, &[600]);
        let (_c, publ) = clocked(&d, "load");
        let look = ProcLook::new(&fp.root, None, 600, Some(core.to_str().unwrap()), Some(rom.to_str().unwrap()));
        let t0 = Instant::now();
        let mut w = LoadWatch::start(publ, Some(9), Some(look), None, t0);
        fp.map(600, &core);
        w.tick(t0);
        // the process is gone (its /proc folder too): the look finds nothing and fails nothing
        fs::remove_dir_all(fp.root.join("600")).unwrap();
        w.tick(t0 + ASK_EVERY);
        assert_eq!(read(&d, "load").step, 2);
        w.finish(State::Fail);
        let p = read(&d, "load");
        assert_eq!((p.state, p.step), (State::Fail, 2));
        assert!(w.look.is_none() && w.wake().is_none());
        no_path_leaks(&d);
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
        let store = d.join("step-times");
        assert!(matches!(publishers(&d.join("missing"), &store, "retroarch/snes9x"), (None, None)));
        fs::write(d.join("exit"), "old").unwrap();
        fs::write(d.join(".exit.learn"), "variant=x\nstep=3 1\n").unwrap();
        let (l, x) = publishers(&d, &store, "retroarch/snes9x");
        assert!(l.is_some() && x.is_some());
        assert!(!d.join("exit").exists());
        assert!(!d.join(".exit.learn").exists(), "a previous game's measures are gone");
    }

    fn learning(d: &Path, task: &str, store: &Path) -> (Rc<Cell<u64>>, Publisher) {
        let (c, p) = clocked(d, task);
        (c, p.learning(store, "retroarch/snes9x"))
    }

    #[test]
    fn the_start_learns_its_steps_at_the_first_frame() {
        let d = tmpdir("learnload");
        let store = d.join("step-times");
        let (clock, publ) = learning(&d, "load", &store);
        let mut w = LoadWatch::start(publ, Some(9), None, None, Instant::now());
        assert_eq!(read(&d, "load").expect, Some(lume_core::steptimes::default_cs("load", 1)), "expect= from the default");
        clock.set(1230);
        w.on_reply("GET_STATUS CONTENTLESS");
        clock.set(1240);
        w.on_reply("GET_STATUS PLAYING snes,Secret Name,crc32=0,frames=0");
        assert!(!store.exists(), "no card write before the end");
        clock.set(1560);
        w.on_reply("GET_STATUS PLAYING snes,Secret Name,crc32=0,frames=1");
        let s = lume_core::steptimes::StepTimes::load(&store);
        assert_eq!((s.get("load", "retroarch/snes9x", 1), s.get("load", "retroarch/snes9x", 2), s.get("load", "retroarch/snes9x", 3)), (Some(230), Some(10), Some(320)));
        assert!(!fs::read_to_string(&store).unwrap().contains("Secret"), "never the game name");
    }

    #[test]
    fn a_start_given_up_on_or_failed_learns_nothing() {
        let d = tmpdir("learngiveup");
        let store = d.join("step-times");
        let (_c, publ) = learning(&d, "load", &store);
        let t0 = Instant::now();
        let mut w = LoadWatch::start(publ, Some(9), None, None, t0);
        w.tick(t0 + LOAD_LIMIT);
        assert_eq!(read(&d, "load").state, State::Done);
        assert!(!store.exists(), "given up: nothing learned");
        let (_c, publ) = learning(&d, "load", &store);
        let mut w = LoadWatch::start(publ, Some(9), None, None, t0);
        w.finish(State::Fail);
        assert!(!store.exists(), "failed: nothing learned");
    }

    #[test]
    fn the_end_hands_its_measures_to_the_launcher() {
        let d = tmpdir("learnexit");
        let store = d.join("step-times");
        let (clock, publ) = learning(&d, "exit", &store);
        let mut x = ExitSteps::new(publ);
        x.to(1);
        clock.set(1100);
        x.to(2);
        clock.set(1140);
        x.to(3);
        assert_eq!(fs::read_to_string(d.join(".exit.learn")).unwrap(), "variant=retroarch/snes9x\ntook=1 100\ntook=2 40\nstep=3 1140\n");
        assert!(!store.exists(), "lume-run does not end the exit: the launcher does");
    }
}
