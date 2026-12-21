//! The frozen contract of the service channels (openspec lume-integration, D1 and D2;
//! docs/SERVICOS.md, "Contrato dos canais").
//!
//! Each service owns `/run/lume/<service>/` ([`crate::paths::service_dir`]) with two channels:
//!
//! - `state`: the whole state, replaced at once (a temporary and a rename,
//!   [`crate::atomic::replace`]), so a reader sees the old state or the new one, never half. The
//!   first line is `version <n>`; every other line is `key value` (what busybox `read -r key
//!   value` splits), and every line ends with `\n`.
//! - `cmd`: a FIFO the service reads, one request per line (`verb [args]`), written with
//!   `O_NONBLOCK` and never created by who asks ([`crate::fifo::send_line`]). There is no answer
//!   on it: the outcome shows in `state` or in `events.log`.
//!
//! A reader knows the versions it understands. Another version means "service unavailable", and
//! it is logged once per version and reader, never a crash and never a misread. The optional key
//! `pid` names the process that writes the state: when it is there and that process is gone, the
//! file is a leftover and the service counts as not running.
//!
//! `link/state` and `link/cmd` stay JSON ([`crate::link`]): they are frozen with their own
//! version and cross consoles.

use std::fmt;
use std::io;
use std::os::unix::fs::FileTypeExt;
use std::path::PathBuf;

/// Name of the state file in the service folder.
pub const STATE: &str = "state";
/// Name of the request FIFO in the service folder.
pub const CMD: &str = "cmd";
/// Longest request, its end of line included: one write of up to `PIPE_BUF` bytes to a FIFO is
/// never mixed with another writer's.
pub const MAX_REQUEST: usize = 4096;
/// Longest key.
pub const MAX_KEY: usize = 64;
/// The reserved first key.
const VERSION_KEY: &str = "version";
/// The optional key with the writer's process.
pub const PID_KEY: &str = "pid";

/// A key: 1 to [`MAX_KEY`] of `[a-z0-9_.-]`.
pub fn is_key(s: &str) -> bool {
    !s.is_empty() && s.len() <= MAX_KEY && s.bytes().all(|b| b.is_ascii_lowercase() || b.is_ascii_digit() || b"_.-".contains(&b))
}

/// A value: no control character (tab and end of line included) and no space at either end, so
/// the shell's `read -r key value` and [`State::parse`] give the same text. May be empty.
pub fn is_value(s: &str) -> bool {
    !s.chars().any(char::is_control) && s.trim() == s
}

/// Why a state file is not read.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Unavailable {
    /// no state file, or the process of its `pid` is gone: the service does not run
    NotRunning,
    /// a version this reader does not know
    Version(u32),
    /// the file does not end with an end of line: cut in the middle (a writer that broke the
    /// rename rule, or no file at all yet)
    Cut,
    /// not the format; what is wrong, never the text read
    Malformed(&'static str),
    /// the file could not be read
    Io(io::ErrorKind),
}

impl fmt::Display for Unavailable {
    fn fmt(&self, f: &mut fmt::Formatter) -> fmt::Result {
        match self {
            Unavailable::NotRunning => write!(f, "service not running"),
            Unavailable::Version(v) => write!(f, "unknown state version {v}"),
            Unavailable::Cut => write!(f, "state cut"),
            Unavailable::Malformed(what) => write!(f, "malformed state: {what}"),
            Unavailable::Io(k) => write!(f, "state not readable: {k}"),
        }
    }
}

impl std::error::Error for Unavailable {}

/// A whole state: its version and its `key value` lines in order. A key may repeat (a list).
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct State {
    pub version: u32,
    lines: Vec<(String, String)>,
}

impl State {
    pub fn new(version: u32) -> State {
        State { version, lines: Vec::new() }
    }

    /// Adds a line (builder form). A key or value out of the format is refused by
    /// [`State::format`], not here.
    pub fn with(mut self, key: &str, value: impl Into<String>) -> State {
        self.push(key, value);
        self
    }

    /// Adds a line.
    pub fn push(&mut self, key: &str, value: impl Into<String>) {
        self.lines.push((key.to_string(), value.into()));
    }

    /// The value of the first line with `key`.
    pub fn get(&self, key: &str) -> Option<&str> {
        self.lines.iter().find(|(k, _)| k == key).map(|(_, v)| v.as_str())
    }

    /// Every value of `key`, in order.
    pub fn values<'a>(&'a self, key: &'a str) -> impl Iterator<Item = &'a str> + 'a {
        self.lines.iter().filter(move |(k, _)| k == key).map(|(_, v)| v.as_str())
    }

    /// The lines after the version, in order.
    pub fn lines(&self) -> impl Iterator<Item = (&str, &str)> {
        self.lines.iter().map(|(k, v)| (k.as_str(), v.as_str()))
    }

    /// The file text: `version <n>`, then `key value` (or `key` alone for an empty value), each
    /// with its end of line. An error names what breaks the format.
    pub fn format(&self) -> Result<String, &'static str> {
        let mut s = format!("{VERSION_KEY} {}\n", self.version);
        for (k, v) in &self.lines {
            if !is_key(k) || k == VERSION_KEY {
                return Err("key");
            }
            if !is_value(v) {
                return Err("value");
            }
            if k == PID_KEY && v.parse::<u32>().map_or(true, |p| p == 0) {
                return Err("pid");
            }
            s.push_str(k);
            if !v.is_empty() {
                s.push(' ');
                s.push_str(v);
            }
            s.push('\n');
        }
        Ok(s)
    }

    /// Reads the file text. Only the format is checked here; [`Reader`] checks the version.
    pub fn parse(text: &str) -> Result<State, Unavailable> {
        if text.is_empty() || !text.ends_with('\n') {
            return Err(Unavailable::Cut);
        }
        let mut lines = text[..text.len() - 1].split('\n');
        let first = lines.next().unwrap_or_default();
        let version = first
            .strip_prefix("version ")
            .filter(|n| !n.is_empty() && n.bytes().all(|b| b.is_ascii_digit()))
            .and_then(|n| n.parse::<u32>().ok())
            .ok_or(Unavailable::Malformed("version"))?;
        let mut state = State::new(version);
        for line in lines {
            let (k, v) = line.split_once(' ').unwrap_or((line, ""));
            if !is_key(k) || k == VERSION_KEY {
                return Err(Unavailable::Malformed("key"));
            }
            if !is_value(v) {
                return Err(Unavailable::Malformed("value"));
            }
            state.push(k, v);
        }
        Ok(state)
    }
}

/// Why a request was not delivered. It never waits: each comes back at once.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum SendError {
    /// no FIFO, or nobody reads it
    NotRunning,
    /// the FIFO is full: the service is behind; the request is dropped
    Busy,
    /// the request is not one line of the format
    Invalid(&'static str),
    Io(io::ErrorKind),
}

impl fmt::Display for SendError {
    fn fmt(&self, f: &mut fmt::Formatter) -> fmt::Result {
        match self {
            SendError::NotRunning => write!(f, "service not running"),
            SendError::Busy => write!(f, "service busy, request dropped"),
            SendError::Invalid(what) => write!(f, "invalid request: {what}"),
            SendError::Io(k) => write!(f, "request not sent: {k}"),
        }
    }
}

impl std::error::Error for SendError {}

/// Checks a request line (without its end): a verb of `[a-z0-9_.-]`, then arguments separated by
/// one space, no control character, at most [`MAX_REQUEST`] bytes with the end of line.
pub fn check_request(line: &str) -> Result<(), &'static str> {
    if line.chars().any(char::is_control) || line.trim_end() != line {
        return Err("line");
    }
    if !is_key(line.split(' ').next().unwrap_or_default()) {
        return Err("verb");
    }
    if line.len() + 1 > MAX_REQUEST {
        return Err("too long");
    }
    Ok(())
}

/// The service side of a request: its verb and the rest (empty without arguments). None for a
/// line out of the format (the end of line, if there, is taken off first).
pub fn parse_request(line: &str) -> Option<(&str, &str)> {
    let line = line.strip_suffix('\n').unwrap_or(line);
    check_request(line).ok()?;
    Some(line.split_once(' ').unwrap_or((line, "")))
}

/// One service of the contract: its folder and the state versions this program knows.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Service {
    pub name: &'static str,
    pub dir: PathBuf,
    /// the versions this side reads; the writer writes the last one
    pub versions: &'static [u32],
}

impl Service {
    /// `/run/lume/<name>` (`$LUME_RUN/<name>`).
    pub fn new(name: &'static str, versions: &'static [u32]) -> Service {
        Service::at(name, crate::paths::service_dir(name), versions)
    }

    /// The same service in another folder (tests, the VM).
    pub fn at(name: &'static str, dir: PathBuf, versions: &'static [u32]) -> Service {
        Service { name, dir, versions }
    }

    pub fn state_path(&self) -> PathBuf {
        self.dir.join(STATE)
    }

    pub fn cmd_path(&self) -> PathBuf {
        self.dir.join(CMD)
    }

    /// The writer's side: replaces `state` whole. A version this side does not know, or a line
    /// out of the format, is refused and the old state stays.
    pub fn write_state(&self, state: &State) -> io::Result<()> {
        if !self.versions.contains(&state.version) {
            return Err(io::Error::new(io::ErrorKind::InvalidInput, "state version not known to this side"));
        }
        let text = state.format().map_err(|what| io::Error::new(io::ErrorKind::InvalidInput, format!("state out of the format: {what}")))?;
        crate::atomic::replace(&self.state_path(), text.as_bytes())
    }

    /// Sends one request line (without its end) to `cmd`, never waiting: no FIFO or no reader is
    /// [`SendError::NotRunning`], a full FIFO [`SendError::Busy`]. The FIFO is never created, and
    /// a file there that is not a FIFO is never written.
    pub fn send(&self, line: &str) -> Result<(), SendError> {
        check_request(line).map_err(SendError::Invalid)?;
        let path = self.cmd_path();
        match std::fs::metadata(&path) {
            Ok(m) if m.file_type().is_fifo() => {}
            Ok(_) => return Err(SendError::Invalid("not a fifo")),
            Err(e) if e.kind() == io::ErrorKind::NotFound => return Err(SendError::NotRunning),
            Err(e) => return Err(SendError::Io(e.kind())),
        }
        crate::fifo::send_line(&path, &format!("{line}\n")).map_err(|e| match e.raw_os_error() {
            Some(libc::ENXIO) | Some(libc::ENOENT) => SendError::NotRunning,
            Some(libc::EAGAIN) => SendError::Busy,
            _ => SendError::Io(e.kind()),
        })
    }

    /// A reader of this service's state that logs on stderr as `prog`.
    pub fn reader(&self, prog: &'static str) -> Reader {
        Reader::new(self.clone(), Box::new(move |msg| crate::log::line(prog, msg)))
    }
}

/// The reader's side of a state: refuses a version it does not know and logs it once.
pub struct Reader {
    service: Service,
    log: Box<dyn FnMut(&str) + Send>,
    logged: Vec<u32>,
}

impl fmt::Debug for Reader {
    fn fmt(&self, f: &mut fmt::Formatter) -> fmt::Result {
        f.debug_struct("Reader").field("service", &self.service).field("logged", &self.logged).finish()
    }
}

impl Reader {
    /// `log` takes each line to log (English, never a value of the state).
    pub fn new(service: Service, log: Box<dyn FnMut(&str) + Send>) -> Reader {
        Reader { service, log, logged: Vec::new() }
    }

    pub fn service(&self) -> &Service {
        &self.service
    }

    /// The state now, or why the service is unavailable. Never blocks and never panics.
    pub fn read(&mut self) -> Result<State, Unavailable> {
        let text = match std::fs::read_to_string(self.service.state_path()) {
            Ok(t) => t,
            Err(e) if e.kind() == io::ErrorKind::NotFound => return Err(Unavailable::NotRunning),
            Err(e) if e.kind() == io::ErrorKind::InvalidData => return Err(Unavailable::Malformed("utf-8")),
            Err(e) => return Err(Unavailable::Io(e.kind())),
        };
        self.parse(&text)
    }

    /// [`Reader::read`] on a text already read (inotify readers, tests).
    pub fn parse(&mut self, text: &str) -> Result<State, Unavailable> {
        let state = State::parse(text)?;
        if !self.service.versions.contains(&state.version) {
            if !self.logged.contains(&state.version) {
                self.logged.push(state.version);
                let known: Vec<String> = self.service.versions.iter().map(u32::to_string).collect();
                let msg = format!("{} state version {} unknown (this side knows {}): service treated as unavailable", self.service.name, state.version, known.join(","));
                (self.log)(&msg);
            }
            return Err(Unavailable::Version(state.version));
        }
        if let Some(pid) = state.get(PID_KEY) {
            match pid.parse::<u32>() {
                Ok(p) if crate::link::running(p) => {}
                Ok(_) => return Err(Unavailable::NotRunning),
                Err(_) => return Err(Unavailable::Malformed("pid")),
            }
        }
        Ok(state)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::io::Read;
    use std::os::unix::fs::OpenOptionsExt;
    use std::path::Path;
    use std::sync::{Arc, Mutex};
    use std::time::{Duration, Instant};

    const V1: &[u32] = &[1];
    const V12: &[u32] = &[1, 2];

    fn service(d: &Path, versions: &'static [u32]) -> Service {
        Service::at("demo", d.join("demo"), versions)
    }

    /// A reader whose log lines land in the returned list.
    fn reader(s: &Service) -> (Reader, Arc<Mutex<Vec<String>>>) {
        let seen = Arc::new(Mutex::new(Vec::new()));
        let sink = seen.clone();
        (Reader::new(s.clone(), Box::new(move |m| sink.lock().unwrap().push(m.to_string()))), seen)
    }

    fn mkfifo(p: &Path) {
        std::fs::create_dir_all(p.parent().unwrap()).unwrap();
        let c = std::ffi::CString::new(p.to_str().unwrap()).unwrap();
        assert_eq!(unsafe { libc::mkfifo(c.as_ptr(), 0o620) }, 0);
    }

    /// The sample of the format: what the writer writes and the reader reads, byte for byte.
    fn sample() -> (State, &'static str) {
        let s = State::new(1).with("phase", "awake").with("seq", "3").with("member", "1 ga36").with("member", "2 r36s").with("note", "");
        (s, "version 1\nphase awake\nseq 3\nmember 1 ga36\nmember 2 r36s\nnote\n")
    }

    #[test]
    fn the_line_format_is_frozen() {
        let (s, text) = sample();
        assert_eq!(s.format().unwrap(), text);
        let back = State::parse(text).unwrap();
        assert_eq!(back, s);
        assert_eq!(back.version, 1);
        assert_eq!(back.get("phase"), Some("awake"));
        assert_eq!(back.get("member"), Some("1 ga36"), "the value is the rest of the line");
        assert_eq!(back.values("member").collect::<Vec<_>>(), ["1 ga36", "2 r36s"]);
        assert_eq!(back.get("note"), Some(""));
        assert_eq!(back.get("missing"), None);
        assert_eq!(back.lines().count(), 5);
        // the version alone is a whole state
        assert_eq!(State::parse("version 7\n"), Ok(State::new(7)));
    }

    #[test]
    fn the_writer_refuses_what_the_shell_would_read_otherwise() {
        for (s, what) in [
            (State::new(1).with("Phase", "a"), "key"),
            (State::new(1).with("a b", "a"), "key"),
            (State::new(1).with("", "a"), "key"),
            (State::new(1).with("version", "2"), "key"),
            (State::new(1).with(&"k".repeat(MAX_KEY + 1), "a"), "key"),
            (State::new(1).with("k", "a\nb"), "value"),
            (State::new(1).with("k", "a\tb"), "value"),
            (State::new(1).with("k", " a"), "value"),
            (State::new(1).with("k", "a "), "value"),
            (State::new(1).with("pid", "x"), "pid"),
            (State::new(1).with("pid", "0"), "pid"),
        ] {
            assert_eq!(s.format(), Err(what), "{s:?}");
        }
        assert!(State::new(1).with(&"k".repeat(MAX_KEY), "é ü").format().is_ok());
    }

    #[test]
    fn what_is_not_the_format_is_refused() {
        for (text, e) in [
            ("", Unavailable::Cut),
            ("version 1", Unavailable::Cut),
            ("\n", Unavailable::Malformed("version")),
            ("phase awake\nversion 1\n", Unavailable::Malformed("version")),
            ("version\n", Unavailable::Malformed("version")),
            ("version x\n", Unavailable::Malformed("version")),
            ("version +1\n", Unavailable::Malformed("version")),
            ("version 1 \n", Unavailable::Malformed("version")),
            ("version 99999999999\n", Unavailable::Malformed("version")),
            ("{\"v\":1}\n", Unavailable::Malformed("version")),
            ("version 1\n\n", Unavailable::Malformed("key")),
            ("version 1\nversion 2\n", Unavailable::Malformed("key")),
            ("version 1\nKey a\n", Unavailable::Malformed("key")),
            ("version 1\nk  a\n", Unavailable::Malformed("value")),
            ("version 1\nk a\r\n", Unavailable::Malformed("value")),
        ] {
            assert_eq!(State::parse(text), Err(e), "{text:?}");
        }
        // an error never repeats what was read
        let e = State::parse("version 1\nSecret x\n").unwrap_err();
        assert!(!format!("{e} {e:?}").contains("Secret"));
    }

    #[test]
    fn state_is_written_whole_and_read_back() {
        let d = crate::testdir::TestDir::create("lume-contract-rw");
        let s = service(&d, V1);
        let (mut r, log) = reader(&s);
        let (state, text) = sample();
        s.write_state(&state).unwrap();
        assert_eq!(std::fs::read_to_string(s.state_path()).unwrap(), text);
        assert_eq!(r.read(), Ok(state.clone()));
        // a refused state (out of the format, or a version this side does not know) leaves the
        // last one
        assert_eq!(s.write_state(&state.clone().with("k", "a\nb")).unwrap_err().kind(), io::ErrorKind::InvalidInput);
        assert_eq!(s.write_state(&State::new(2)).unwrap_err().kind(), io::ErrorKind::InvalidInput);
        assert_eq!(r.read(), Ok(state));
        assert_eq!(std::fs::read_dir(&s.dir).unwrap().count(), 1, "no temporary left");
        assert!(log.lock().unwrap().is_empty());
    }

    #[test]
    fn a_state_cut_in_the_middle_is_never_read() {
        let (state, text) = sample();
        // a writer that broke the rename rule: every cut that is not at a line end is refused
        for n in (0..text.len()).filter(|n| text.is_char_boundary(*n)) {
            let cut = &text[..n];
            match State::parse(cut) {
                Ok(s) => {
                    assert!(cut.ends_with('\n'), "{cut:?}");
                    assert_eq!(s.version, state.version);
                }
                Err(e) => assert_eq!(e, Unavailable::Cut, "{cut:?}"),
            }
        }
        // the rename rule: a reader racing the writer sees the old state or the new one, whole
        let d = crate::testdir::TestDir::create("lume-contract-race");
        let s = service(&d, V1);
        let states: Vec<State> = (0..4).map(|i| State::new(1).with("n", i.to_string()).with("pad", "x".repeat(1000 * (i + 1)))).collect();
        s.write_state(&states[0]).unwrap();
        let writer = {
            let (s, states) = (s.clone(), states.clone());
            std::thread::spawn(move || {
                for i in 0..2000 {
                    s.write_state(&states[i % states.len()]).unwrap();
                }
            })
        };
        let (mut r, _) = reader(&s);
        let mut reads = 0;
        while !writer.is_finished() {
            let got = r.read().unwrap();
            assert!(states.contains(&got), "a state that was never written");
            reads += 1;
        }
        writer.join().unwrap();
        assert!(reads > 0);
    }

    #[test]
    fn a_new_version_is_refused_and_logged_once() {
        let d = crate::testdir::TestDir::create("lume-contract-version");
        let new = service(&d, V12);
        let (mut old, log) = reader(&service(&d, V1));
        new.write_state(&State::new(2).with("phase", "awake")).unwrap();
        for _ in 0..3 {
            assert_eq!(old.read(), Err(Unavailable::Version(2)));
        }
        let lines = log.lock().unwrap().clone();
        assert_eq!(lines, ["demo state version 2 unknown (this side knows 1): service treated as unavailable"]);
        // a third version is a new line, once; the known one reads again with no log
        std::fs::write(new.state_path(), "version 3\n").unwrap();
        assert_eq!(old.read(), Err(Unavailable::Version(3)));
        assert_eq!(old.read(), Err(Unavailable::Version(3)));
        new.write_state(&State::new(1).with("phase", "awake")).unwrap();
        assert_eq!(old.read().unwrap().get("phase"), Some("awake"));
        assert_eq!(log.lock().unwrap().len(), 2);
        // a reader that knows both reads both
        let (mut both, log2) = reader(&new);
        new.write_state(&State::new(2).with("phase", "awake")).unwrap();
        assert_eq!(both.read().unwrap().version, 2);
        assert!(log2.lock().unwrap().is_empty());
        // new keys of a known version are skipped by who does not use them
        std::fs::write(new.state_path(), "version 1\nphase awake\nadded later\n").unwrap();
        assert_eq!(old.read().unwrap().get("phase"), Some("awake"));
    }

    #[test]
    fn a_stopped_service_is_not_running() {
        let d = crate::testdir::TestDir::create("lume-contract-stopped");
        let s = service(&d, V1);
        let (mut r, log) = reader(&s);
        // never started: no folder, no state, no FIFO
        assert_eq!(r.read(), Err(Unavailable::NotRunning));
        let t = Instant::now();
        assert_eq!(s.send("suspend"), Err(SendError::NotRunning));
        assert_eq!(SendError::NotRunning.to_string(), "service not running");
        assert!(!s.cmd_path().exists(), "the FIFO is never created by who asks");
        // the FIFO left by a service that stopped: nobody reads it
        mkfifo(&s.cmd_path());
        assert_eq!(s.send("suspend"), Err(SendError::NotRunning));
        assert!(t.elapsed() < Duration::from_secs(1), "nothing waits");
        // a state left by a process that is gone (a crash: no time to remove it)
        let mut dead = std::process::Command::new("/bin/true").spawn().unwrap();
        let pid = dead.id();
        dead.wait().unwrap();
        s.write_state(&State::new(1).with("pid", pid.to_string())).unwrap();
        assert_eq!(r.read(), Err(Unavailable::NotRunning));
        // the same state of a living writer reads; root's service (EPERM) counts as living
        s.write_state(&State::new(1).with("pid", std::process::id().to_string())).unwrap();
        assert!(r.read().is_ok());
        s.write_state(&State::new(1).with("pid", "1")).unwrap();
        assert!(r.read().is_ok());
        assert!(log.lock().unwrap().is_empty());
    }

    #[test]
    fn a_request_is_one_line_and_never_blocks() {
        let d = crate::testdir::TestDir::create("lume-contract-cmd");
        let s = service(&d, V1);
        mkfifo(&s.cmd_path());
        let mut r = std::fs::OpenOptions::new().read(true).custom_flags(libc::O_NONBLOCK).open(s.cmd_path()).unwrap();
        s.send("suspend").unwrap();
        s.send("game snes snes9x 1a2b3c4d5e6f7a8b").unwrap();
        let mut got = String::new();
        r.read_to_string(&mut got).ok();
        assert_eq!(got, "suspend\ngame snes snes9x 1a2b3c4d5e6f7a8b\n");
        // the service side splits the same lines
        let parsed: Vec<_> = got.lines().map(|l| parse_request(l).unwrap()).collect();
        assert_eq!(parsed, [("suspend", ""), ("game", "snes snes9x 1a2b3c4d5e6f7a8b")]);
        assert_eq!(parse_request("end\n"), Some(("end", "")));
        // out of the format: refused before the FIFO
        for (line, what) in [("", "verb"), ("Suspend", "verb"), (" suspend", "verb"), ("a\nb", "line"), ("a\tb", "line"), ("a ", "line")] {
            assert_eq!(s.send(line), Err(SendError::Invalid(what)), "{line:?}");
            assert_eq!(parse_request(line), None);
        }
        let long = format!("set {}", "x".repeat(MAX_REQUEST));
        assert_eq!(s.send(&long), Err(SendError::Invalid("too long")));
        assert!(s.send(&format!("set {}", "x".repeat(MAX_REQUEST - 5))).is_ok(), "exactly PIPE_BUF with its end");
        let mut drain = vec![0u8; 8192];
        let _ = r.read(&mut drain);
        // a full FIFO drops the request at once
        let t = Instant::now();
        let mut busy = false;
        for _ in 0..100_000 {
            match s.send("idle") {
                Ok(()) => {}
                Err(e) => {
                    assert_eq!(e, SendError::Busy);
                    busy = true;
                    break;
                }
            }
        }
        assert!(busy && t.elapsed() < Duration::from_secs(5));
        // a regular file where the FIFO should be is never written
        let other = service(&d.join("x"), V1);
        std::fs::create_dir_all(&other.dir).unwrap();
        std::fs::write(other.cmd_path(), "keep\n").unwrap();
        assert_eq!(other.send("suspend"), Err(SendError::Invalid("not a fifo")));
        assert_eq!(std::fs::read_to_string(other.cmd_path()).unwrap(), "keep\n");
    }

    #[test]
    fn the_layout_is_one_folder_per_service() {
        let s = Service::new("sleep", V1);
        assert!(s.state_path().ends_with("sleep/state"));
        assert!(s.cmd_path().ends_with("sleep/cmd"));
        assert_eq!(s.dir, crate::paths::service_dir("sleep"));
    }
}
