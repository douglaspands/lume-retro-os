//! The client side of the root helpers that answer the launcher by the contract of the service
//! channels (openspec lume-integration 3.3; docs/SERVICOS.md sections 7, 8 and 19): `lume-btd`
//! (`/run/lume/bt`, [`crate::bluetooth`]) and `lume-netd` (`/run/lume/net`, [`crate::wifi`]).
//!
//! The request is one line on the `cmd` FIFO ([`crate::contract::Service::send`], never waits,
//! never creates the FIFO): `<verb> <key>=<value>... id=<n> by=<n>`. `id` names the request;
//! `by` is the uptime second after which nobody waits any more, so a request a busy helper
//! takes late is dropped (what withdrawing the request file did before). The answer is never on
//! `cmd`: the helper puts `reply <id> ok` or `reply <id> fail <reason>` and `data <id> <line>`
//! lines into its `state` ([`Reply::of`]), where the client looks for them ([`Caller::call`]).
//! The progress of the long jobs sits in the same state under a prefix (`job.`, `reconnect.`,
//! [`section`]). The password of a Wi-Fi request rides inside the line, as hex, and the line is
//! wiped after the send ([`crate::wifi::Secret`]); it is never in the state.

use std::fs;
use std::io;
use std::os::unix::fs::FileTypeExt;
use std::path::PathBuf;
use std::sync::atomic::{AtomicU64, Ordering};
use std::sync::Mutex;
use std::thread;
use std::time::{Duration, Instant};

use crate::contract::{Reader, SendError, Service, State, Unavailable};
use crate::wifi::Secret;

/// The key of the answer's first line: `reply <id> ok` or `reply <id> fail <reason>`.
pub const REPLY: &str = "reply";
/// The key of an answer's data lines: `data <id> <line>`.
pub const DATA: &str = "data";

/// A request id unique per process and call (the helpers take 1 to 20 digits); `counter` is
/// the client's own.
pub fn next_id(counter: &AtomicU64) -> u64 {
    (u64::from(std::process::id()) % 1_000_000) * 1_000_000 + counter.fetch_add(1, Ordering::Relaxed) % 1_000_000
}

/// The uptime in whole seconds, the clock of the `by` field (the same one the shell helpers read
/// from `/proc/uptime`); None when it cannot be read, and the request goes without `by`.
pub fn uptime_secs() -> Option<u64> {
    fs::read_to_string("/proc/uptime").ok()?.split(['.', ' ']).next()?.parse().ok()
}

/// The helper's answer.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Reply {
    /// `ok`, with the data lines after it.
    Ok(Vec<String>),
    /// `fail <reason>`.
    Fail(String),
}

impl Reply {
    /// The answer to request `id` in a state, or None while the helper has not answered it (or
    /// has pushed it out already): its `reply` line and its `data` lines, in order.
    pub fn of(state: &State, id: u64) -> Option<Reply> {
        let id = id.to_string();
        let mine = |v: &str| v.split_once(' ').filter(|(i, _)| *i == id).map(|(_, rest)| rest.to_string());
        let head = state.values(REPLY).find_map(mine)?;
        if head == "ok" {
            return Some(Reply::Ok(state.values(DATA).filter_map(mine).filter(|l| !l.is_empty()).collect()));
        }
        let reason = head.strip_prefix("fail ")?.trim();
        (!reason.is_empty()).then(|| Reply::Fail(reason.to_string()))
    }

    /// What a helper writes into its state for the request `id`: the lines [`Reply::of`] reads.
    #[cfg(test)]
    pub(crate) fn record(&self, state: &mut State, id: u64) {
        match self {
            Reply::Ok(lines) => {
                state.push(REPLY, format!("{id} ok"));
                for l in lines {
                    state.push(DATA, format!("{id} {l}"));
                }
            }
            Reply::Fail(why) => state.push(REPLY, format!("{id} fail {why}")),
        }
    }
}

/// The lines of the state whose key starts with `prefix` (the dot included, `job.`), as the
/// `key value` text of the old progress file: the prefix off, one line each.
pub fn section(state: &State, prefix: &str) -> String {
    let mut out = String::new();
    for (k, v) in state.lines() {
        if let Some(rest) = k.strip_prefix(prefix) {
            out.push_str(rest);
            if !v.is_empty() {
                out.push(' ');
                out.push_str(v);
            }
            out.push('\n');
        }
    }
    out
}

/// Why no answer came.
#[derive(Debug)]
pub enum CallError {
    /// no `cmd` FIFO, nobody reads it, or the state is gone: the service does not run
    NotRunning,
    /// no answer in time (the `by` second of the request makes the helper drop it)
    Timeout,
    /// the FIFO is full: the helper is behind and dropped the request
    Busy,
    /// the request is not one line of the contract
    Invalid(&'static str),
    /// the state is of a version this build does not read
    Unavailable(String),
    Io(io::Error),
}

/// One helper: its service folder, a reader of its state (which logs an unknown version once)
/// and how often the answer is looked for.
#[derive(Debug)]
pub struct Caller {
    svc: Service,
    reader: Mutex<Reader>,
    poll: Duration,
}

impl Caller {
    pub fn new(name: &'static str, dir: PathBuf, versions: &'static [u32], poll: Duration) -> Caller {
        let svc = Service::at(name, dir, versions);
        let reader = svc.reader("lume");
        Caller { svc, reader: Mutex::new(reader), poll }
    }

    pub fn service(&self) -> &Service {
        &self.svc
    }

    /// The helper runs: its `cmd` is a FIFO (the helper makes it, so a stopped service has none).
    pub fn present(&self) -> bool {
        fs::metadata(self.svc.cmd_path()).is_ok_and(|m| m.file_type().is_fifo())
    }

    /// The state now, or why the helper is unavailable.
    pub fn state(&self) -> Result<State, Unavailable> {
        self.reader.lock().unwrap_or_else(|e| e.into_inner()).read()
    }

    /// Sends `line` (a verb and its fields, no `id` or `by`) with a new id and the time the
    /// caller waits, then looks in the state for the answer until `timeout`.
    pub fn call(&self, counter: &AtomicU64, line: &str, timeout: Duration) -> Result<Reply, CallError> {
        let id = next_id(counter);
        let tail = match uptime_secs() {
            Some(up) => format!(" id={id} by={}", up + timeout.as_secs() + 1),
            None => format!(" id={id}"),
        };
        // the line may hold a password: wiped when it goes
        let full = Secret::new(format!("{line}{tail}"));
        self.svc.send(full.expose()).map_err(|e| match e {
            SendError::NotRunning => CallError::NotRunning,
            SendError::Busy => CallError::Busy,
            SendError::Invalid(what) => CallError::Invalid(what),
            SendError::Io(k) => CallError::Io(io::Error::from(k)),
        })?;
        drop(full);
        let deadline = Instant::now() + timeout;
        loop {
            match self.state() {
                Ok(state) => {
                    if let Some(r) = Reply::of(&state, id) {
                        return Ok(r);
                    }
                }
                Err(Unavailable::NotRunning) => return Err(CallError::NotRunning),
                Err(Unavailable::Version(v)) => return Err(CallError::Unavailable(format!("unknown state version {v}"))),
                // cut or out of the format: the next read is of a newer state
                Err(_) => {}
            }
            if Instant::now() >= deadline {
                return Err(CallError::Timeout);
            }
            thread::sleep(self.poll);
        }
    }
}

/// A stand-in for a helper in a thread, for the tests of [`crate::bluetooth`] and
/// [`crate::wifi`]: the service folder as the shell makes it (a state of version 1 with the
/// `pid`, a `cmd` FIFO), every request answered by `answer` and recorded in the state.
#[cfg(test)]
pub(crate) mod fakesvc {
    use super::*;
    use std::io::Read;
    use std::os::unix::fs::OpenOptionsExt;
    use std::path::Path;

    /// The request lines the thread saw, in order.
    pub type Seen = thread::JoinHandle<Vec<String>>;

    pub fn mkfifo(p: &Path) {
        fs::create_dir_all(p.parent().unwrap()).unwrap();
        let c = std::ffi::CString::new(p.to_str().unwrap()).unwrap();
        assert_eq!(unsafe { libc::mkfifo(c.as_ptr(), 0o620) }, 0);
    }

    /// The `id=<n>` of a request line.
    pub fn id_of(line: &str) -> Option<u64> {
        line.split(' ').find_map(|w| w.strip_prefix("id=")?.parse().ok())
    }

    /// Starts the helper for `n` requests (it gives up after 10 s); `dir` is its folder.
    pub fn serve(name: &'static str, dir: PathBuf, n: usize, answer: fn(&str) -> Reply) -> Seen {
        let svc = Service::at(name, dir, &[1]);
        let mut state = State::new(1).with("pid", std::process::id().to_string());
        svc.write_state(&state).unwrap();
        mkfifo(&svc.cmd_path());
        // read-write, as the shell helper holds its FIFO: the open never waits for a writer
        let mut fifo = fs::OpenOptions::new().read(true).write(true).custom_flags(libc::O_NONBLOCK).open(svc.cmd_path()).unwrap();
        thread::spawn(move || {
            let mut seen = Vec::new();
            let mut pending = String::new();
            let deadline = Instant::now() + Duration::from_secs(10);
            while seen.len() < n && Instant::now() < deadline {
                let mut buf = [0u8; 4096];
                if let Ok(k) = fifo.read(&mut buf) {
                    pending.push_str(&String::from_utf8_lossy(&buf[..k]));
                }
                while let Some(end) = pending.find('\n') {
                    let line: String = pending.drain(..=end).collect();
                    let line = line.trim_end().to_string();
                    let reply = answer(&line);
                    if let Some(id) = id_of(&line) {
                        reply.record(&mut state, id);
                        svc.write_state(&state).unwrap();
                    }
                    seen.push(line);
                }
                thread::sleep(Duration::from_millis(2));
            }
            seen
        })
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::testdir::TestDir;

    /// A state as a helper writes it: the same text the shell suites (tests/net/test_btd.sh,
    /// test_netd.sh) check for byte by byte, the two sides of the contract.
    const SAMPLE: &str = "version 1\npid 812\npower on\nadapter 00:1A:7D:DA:71:13\njob.id 7\njob.what scan\njob.state searching\njob.left 12\njob.found 11:11:11:11:11:02 headset 4361697861\nreply 7 ok\ndata 7 job 7\nreply 8 fail off\nreply 9 ok\ndata 9 power on\ndata 9 adapter 00:1A:7D:DA:71:13\n";

    #[test]
    fn answers_are_read_by_id() {
        let s = State::parse(SAMPLE).unwrap();
        assert_eq!(Reply::of(&s, 7), Some(Reply::Ok(vec!["job 7".into()])));
        assert_eq!(Reply::of(&s, 8), Some(Reply::Fail("off".into())));
        assert_eq!(Reply::of(&s, 9), Some(Reply::Ok(vec!["power on".into(), "adapter 00:1A:7D:DA:71:13".into()])));
        // not answered, and an id that only starts like another one
        assert_eq!(Reply::of(&s, 70), None);
        assert_eq!(Reply::of(&s, 1), None);
        // a reply line that is not the format is no answer
        for bad in ["reply 7 maybe\n", "reply 7 fail\n", "reply 7\n", "reply x ok\n"] {
            let t = State::parse(&format!("version 1\n{bad}")).unwrap();
            assert_eq!(Reply::of(&t, 7), None, "{bad:?}");
        }
        // what the writer side records is what the reader side reads
        let mut w = State::new(1);
        Reply::Ok(vec!["a b".into(), "c".into()]).record(&mut w, 5);
        Reply::Fail("not paired".into()).record(&mut w, 6);
        assert_eq!(w.format().unwrap(), "version 1\nreply 5 ok\ndata 5 a b\ndata 5 c\nreply 6 fail not paired\n");
        assert_eq!(Reply::of(&w, 5), Some(Reply::Ok(vec!["a b".into(), "c".into()])));
        assert_eq!(Reply::of(&w, 6), Some(Reply::Fail("not paired".into())));
    }

    #[test]
    fn a_section_is_the_old_progress_file() {
        let s = State::parse(SAMPLE).unwrap();
        assert_eq!(section(&s, "job."), "id 7\nwhat scan\nstate searching\nleft 12\nfound 11:11:11:11:11:02 headset 4361697861\n");
        assert_eq!(section(&s, "reconnect."), "");
    }

    #[test]
    fn a_call_sends_one_line_and_reads_the_answer_in_the_state() {
        let d = TestDir::create("lume-reqstate-call");
        let h = fakesvc::serve("demo", d.join("demo"), 2, |l| if l.starts_with("status ") { Reply::Ok(vec!["power on".into()]) } else { Reply::Fail("off".into()) });
        let c = Caller::new("demo", d.join("demo"), &[1], Duration::from_millis(2));
        assert!(c.present());
        let n = AtomicU64::new(1);
        assert_eq!(c.call(&n, "status", Duration::from_secs(5)).unwrap(), Reply::Ok(vec!["power on".into()]));
        assert_eq!(c.call(&n, "pair mac=AA:BB:CC:DD:EE:FF", Duration::from_secs(5)).unwrap(), Reply::Fail("off".into()));
        let seen = h.join().unwrap();
        // the line the helper reads: the verb and fields, then the id and the second it is
        // worth answering until (uptime + the wait + 1)
        let words: Vec<&str> = seen[1].split(' ').collect();
        assert_eq!(&words[..2], ["pair", "mac=AA:BB:CC:DD:EE:FF"]);
        assert!(words[2].starts_with("id=") && words[3].starts_with("by="), "{seen:?}");
        let by: u64 = words[3][3..].parse().unwrap();
        let up = uptime_secs().unwrap();
        assert!(by >= up + 5 && by <= up + 7, "by {by} uptime {up}");
        assert!(fakesvc::id_of(&seen[0]).unwrap() != fakesvc::id_of(&seen[1]).unwrap());
    }

    #[test]
    fn no_service_no_answer_and_a_new_version() {
        let d = TestDir::create("lume-reqstate-down");
        let c = Caller::new("demo", d.join("demo"), &[1], Duration::from_millis(2));
        let n = AtomicU64::new(1);
        let t = Instant::now();
        // never started: no FIFO
        assert!(!c.present());
        assert!(matches!(c.call(&n, "status", Duration::from_secs(5)), Err(CallError::NotRunning)));
        assert!(t.elapsed() < Duration::from_secs(1), "nothing waits");
        assert!(!c.service().dir.exists(), "the client never makes the folder");
        // a helper that never answers: Timeout, and the request stays on the FIFO for it (the
        // `by` second is what drops it)
        let svc = Service::at("demo", d.join("demo"), &[1]);
        svc.write_state(&State::new(1)).unwrap();
        fakesvc::mkfifo(&svc.cmd_path());
        let _keep = fs::OpenOptions::new().read(true).write(true).open(svc.cmd_path()).unwrap();
        assert!(matches!(c.call(&n, "status", Duration::from_millis(60)), Err(CallError::Timeout)));
        // a state of a version this build does not know: unavailable, not a misread
        fs::write(svc.state_path(), "version 2\nreply 1 ok\n").unwrap();
        assert!(matches!(c.call(&n, "status", Duration::from_secs(5)), Err(CallError::Unavailable(m)) if m.contains('2')));
        // a state left by a helper that died
        let mut dead = std::process::Command::new("/bin/true").spawn().unwrap();
        let pid = dead.id();
        dead.wait().unwrap();
        fs::write(svc.state_path(), format!("version 1\npid {pid}\n")).unwrap();
        assert!(matches!(c.call(&n, "status", Duration::from_secs(5)), Err(CallError::NotRunning)));
        // a request out of the contract is refused before the FIFO
        assert!(matches!(c.call(&n, "Status", Duration::from_secs(1)), Err(CallError::Invalid(_))));
    }
}
