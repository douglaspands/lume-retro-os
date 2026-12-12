//! Progress of the waits for the loading screens (launcher-adjustments 5.2, P-100; format
//! frozen in docs/LAUNCHER.md, "Protocolo do progresso").
//!
//! One file per task in `$LUME_RUN/progress/` (`/run/lume/progress/<task>`, tmpfs), rewritten
//! whole and renamed in, so a reader never sees half of it. `key=value` lines:
//!
//! ```text
//! v=1                 format version (a reader skips any other)
//! state=run           run | done | fail
//! bar=steps           steps | bytes | indet: the bar the screen draws
//! step=2              current step, 1-based (0 when there are no steps)
//! total=3             number of steps (0 when there are no steps)
//! text=ld_l2          translation key of the current step, or
//! unit=ld_part        translation key of a counted unit ("Partition 2 of 3"); one of the two
//! title=ld_tfsck      optional translation key of the screen title
//! bytes=270000000     with bar=bytes: done and total
//! bytes_total=540000000
//! t=1234              uptime of the write in centiseconds (/proc/uptime, the publisher's clock)
//! pid=345             the publisher (a reader can tell a task that died)
//! ```
//!
//! Texts are translation keys (`[a-z][a-z0-9_]*`, up to 32 characters), never a game name or
//! a path: the screen translates them. Unknown keys are skipped (later fields stay readable by
//! older readers). The folder exists only once the session made it (a reader may run); without
//! it, a publisher does nothing.
//!
//! The boot has no file: in the initramfs there is no /run yet, and OpenRC mounts a new tmpfs
//! over /run that would hide anything written there before. Its steps are the kernel log lines
//! the boot already writes (nothing new on the boot path, P-58); [`boot_mark`] turns a
//! `/dev/kmsg` record into a step, and [`BootTracker`] into a [`Progress`] like the others.

use std::fs::{self, OpenOptions};
use std::io::{self, Write};
use std::path::{Path, PathBuf};

pub const VERSION: u32 = 1;

/// `$LUME_RUN/progress` (`/run/lume/progress`).
pub fn dir() -> PathBuf {
    std::env::var_os("LUME_RUN").map(PathBuf::from).unwrap_or_else(|| PathBuf::from("/run/lume")).join("progress")
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum State {
    Run,
    Done,
    Fail,
}

impl State {
    pub fn as_str(self) -> &'static str {
        match self {
            State::Run => "run",
            State::Done => "done",
            State::Fail => "fail",
        }
    }
    fn parse(s: &str) -> Option<State> {
        Some(match s {
            "run" => State::Run,
            "done" => State::Done,
            "fail" => State::Fail,
            _ => return None,
        })
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Bar {
    Steps,
    Bytes,
    Indet,
}

impl Bar {
    pub fn as_str(self) -> &'static str {
        match self {
            Bar::Steps => "steps",
            Bar::Bytes => "bytes",
            Bar::Indet => "indet",
        }
    }
    fn parse(s: &str) -> Option<Bar> {
        Some(match s {
            "steps" => Bar::Steps,
            "bytes" => Bar::Bytes,
            "indet" => Bar::Indet,
            _ => return None,
        })
    }
}

/// The line under the bar: a named step, or a counted unit with the step numbers.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Label {
    Step(String),
    Unit(String),
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Progress {
    pub state: State,
    pub bar: Bar,
    pub step: u32,
    pub total: u32,
    pub label: Label,
    pub title: Option<String>,
    pub bytes: u64,
    pub bytes_total: u64,
    /// uptime of the write, centiseconds
    pub t: u64,
    pub pid: u32,
}

/// A translation key: `[a-z][a-z0-9_]*`, 1 to 32 characters.
pub fn is_key(s: &str) -> bool {
    let b = s.as_bytes();
    !b.is_empty() && b.len() <= 32 && b[0].is_ascii_lowercase() && b.iter().all(|c| c.is_ascii_lowercase() || c.is_ascii_digit() || *c == b'_')
}

/// A task name (the file name): the same rule as a key.
pub fn is_task(s: &str) -> bool {
    is_key(s)
}

impl Progress {
    /// Step `step` of `total` named by the key `text`, running.
    pub fn steps(step: u32, total: u32, text: &str) -> Progress {
        Progress {
            state: State::Run,
            bar: Bar::Steps,
            step,
            total,
            label: Label::Step(text.into()),
            title: None,
            bytes: 0,
            bytes_total: 0,
            t: 0,
            pid: 0,
        }
    }

    pub fn with_title(mut self, title: &str) -> Progress {
        self.title = Some(title.into());
        self
    }

    /// Valid for the format: keys, step within total, bytes within their total.
    pub fn valid(&self) -> bool {
        let label_ok = match &self.label {
            Label::Step(k) | Label::Unit(k) => is_key(k),
        };
        label_ok
            && self.title.as_deref().map_or(true, is_key)
            && self.step <= self.total
            && (self.bar != Bar::Steps || (self.total > 0 && self.step >= 1))
            && (self.bar != Bar::Bytes || (self.bytes_total > 0 && self.bytes <= self.bytes_total))
    }

    /// Filled fraction of the bar: done is full; steps fill with the number shown (step 2 of
    /// 3 is 2/3, 3 of 3 is full; the user's decision of 2026-12-12, task 16.6: the bar follows
    /// the number); bytes by the bytes; indeterminate has none.
    pub fn fraction(&self) -> Option<f32> {
        if self.state == State::Done {
            return Some(1.0);
        }
        match self.bar {
            Bar::Steps if self.total > 0 => Some(self.step.min(self.total) as f32 / self.total as f32),
            Bar::Bytes if self.bytes_total > 0 => Some((self.bytes as f64 / self.bytes_total as f64) as f32),
            _ => None,
        }
    }

    /// The file contents.
    pub fn format(&self) -> String {
        let mut s = format!(
            "v={VERSION}\nstate={}\nbar={}\nstep={}\ntotal={}\n",
            self.state.as_str(),
            self.bar.as_str(),
            self.step,
            self.total
        );
        match &self.label {
            Label::Step(k) => s.push_str(&format!("text={k}\n")),
            Label::Unit(k) => s.push_str(&format!("unit={k}\n")),
        }
        if let Some(t) = &self.title {
            s.push_str(&format!("title={t}\n"));
        }
        if self.bar == Bar::Bytes {
            s.push_str(&format!("bytes={}\nbytes_total={}\n", self.bytes, self.bytes_total));
        }
        s.push_str(&format!("t={}\npid={}\n", self.t, self.pid));
        s
    }

    /// Parses a file; None when the version is not 1, a field is missing or invalid, or the
    /// file is cut (no end of line at the end).
    pub fn parse(text: &str) -> Option<Progress> {
        if !text.ends_with('\n') {
            return None;
        }
        let (mut v, mut state, mut bar, mut step, mut total) = (None, None, None, None, None);
        let (mut label, mut title, mut bytes, mut bytes_total, mut t, mut pid) = (None, None, 0u64, 0u64, 0u64, 0u32);
        for line in text.lines() {
            let Some((k, val)) = line.split_once('=') else { continue };
            match k {
                "v" => v = val.parse::<u32>().ok(),
                "state" => state = Some(State::parse(val)?),
                "bar" => bar = Some(Bar::parse(val)?),
                "step" => step = Some(val.parse::<u32>().ok()?),
                "total" => total = Some(val.parse::<u32>().ok()?),
                "text" => label = Some(Label::Step(val.into())),
                "unit" => label = Some(Label::Unit(val.into())),
                "title" => title = Some(val.to_string()),
                "bytes" => bytes = val.parse().ok()?,
                "bytes_total" => bytes_total = val.parse().ok()?,
                "t" => t = val.parse().ok()?,
                "pid" => pid = val.parse().ok()?,
                _ => {}
            }
        }
        if v != Some(VERSION) {
            return None;
        }
        let p = Progress { state: state?, bar: bar?, step: step?, total: total?, label: label?, title, bytes, bytes_total, t, pid };
        p.valid().then_some(p)
    }
}

/// Uptime in centiseconds (CLOCK_BOOTTIME, the clock of /proc/uptime).
pub fn uptime_cs() -> u64 {
    let mut ts = libc::timespec { tv_sec: 0, tv_nsec: 0 };
    unsafe { libc::clock_gettime(libc::CLOCK_BOOTTIME, &mut ts) };
    ts.tv_sec as u64 * 100 + ts.tv_nsec as u64 / 10_000_000
}

/// Writes the progress of one task. Never in the way of the task: every error is returned for
/// the log and nothing else happens.
pub struct Publisher {
    dir: PathBuf,
    task: String,
    clock: Box<dyn Fn() -> u64>,
    last: Option<Progress>,
}

impl Publisher {
    /// None when the folder does not exist (nobody reads) or the task name is not valid.
    pub fn new(dir: &Path, task: &str) -> Option<Publisher> {
        Publisher::with_clock(dir, task, Box::new(uptime_cs))
    }

    /// The same, with the clock of the `t` field (the tests use a fake one).
    pub fn with_clock(dir: &Path, task: &str, clock: Box<dyn Fn() -> u64>) -> Option<Publisher> {
        (is_task(task) && dir.is_dir()).then(|| Publisher { dir: dir.to_path_buf(), task: task.into(), clock, last: None })
    }

    pub fn path(&self) -> PathBuf {
        self.dir.join(&self.task)
    }

    pub fn last(&self) -> Option<&Progress> {
        self.last.as_ref()
    }

    /// Writes `p` (with the time and our pid) to a new temporary and renames it in.
    pub fn publish(&mut self, mut p: Progress) -> io::Result<()> {
        p.t = (self.clock)();
        p.pid = std::process::id();
        if !p.valid() {
            return Err(io::Error::new(io::ErrorKind::InvalidInput, "progress not valid (keys only, step within total)"));
        }
        let tmp = self.dir.join(format!(".{}.tmp.{}", self.task, p.pid));
        let _ = fs::remove_file(&tmp);
        // create_new: never through a link or a file someone else left under that name
        let r = (|| {
            let mut f = OpenOptions::new().write(true).create_new(true).open(&tmp)?;
            f.write_all(p.format().as_bytes())?;
            drop(f);
            fs::rename(&tmp, self.path())
        })();
        if r.is_err() {
            let _ = fs::remove_file(&tmp);
        }
        self.last = Some(p);
        r
    }

    /// Step `step` of `total` (named by `text`), keeping the title of the previous write.
    pub fn step(&mut self, step: u32, total: u32, text: &str) -> io::Result<()> {
        let mut p = Progress::steps(step, total, text);
        p.title = self.last.as_ref().and_then(|l| l.title.clone());
        self.publish(p)
    }

    /// The last write again with the state `state` (done or fail).
    pub fn end(&mut self, state: State) -> io::Result<()> {
        match self.last.clone() {
            Some(mut p) => {
                p.state = state;
                self.publish(p)
            }
            None => Ok(()),
        }
    }

    /// Removes the file (the task is over and its screen gone).
    pub fn clear(&mut self) -> io::Result<()> {
        self.last = None;
        match fs::remove_file(self.path()) {
            Err(e) if e.kind() != io::ErrorKind::NotFound => Err(e),
            _ => Ok(()),
        }
    }
}

/// What [`Reader::poll`] saw.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Update {
    Unchanged,
    /// a new state, or None when the file went away
    Changed(Option<Progress>),
}

/// Reads the progress of one task. `poll` reads the file (a few hundred bytes on tmpfs) and
/// reports only changes, so the screen redraws only when something moved; call it at the
/// screen's own pace (a frame, or a few times a second for a bar by bytes).
pub struct Reader {
    path: PathBuf,
    raw: Option<Vec<u8>>,
    current: Option<Progress>,
}

impl Reader {
    pub fn new(dir: &Path, task: &str) -> Reader {
        Reader { path: dir.join(task), raw: None, current: None }
    }

    pub fn current(&self) -> Option<&Progress> {
        self.current.as_ref()
    }

    pub fn poll(&mut self) -> Update {
        let raw = fs::read(&self.path).ok();
        if raw == self.raw {
            return Update::Unchanged;
        }
        let Some(bytes) = raw else {
            self.raw = None;
            self.current = None;
            return Update::Changed(None);
        };
        // a file that does not parse (another version) keeps the last good state
        match std::str::from_utf8(&bytes).ok().and_then(Progress::parse) {
            Some(p) => {
                self.raw = Some(bytes);
                if self.current.as_ref() == Some(&p) {
                    return Update::Unchanged;
                }
                self.current = Some(p.clone());
                Update::Changed(Some(p))
            }
            None => {
                self.raw = Some(bytes);
                Update::Unchanged
            }
        }
    }

    /// The publisher of the current state is gone (`<proc>/<pid>` missing): a task that died
    /// without its end. `proc_root` is `/proc` (the tests use a fake one).
    pub fn orphan(&self, proc_root: &Path) -> bool {
        match &self.current {
            Some(p) if p.state == State::Run && p.pid != 0 => !proc_root.join(p.pid.to_string()).exists(),
            _ => false,
        }
    }
}

// ---- the boot: the kernel log lines it already writes ----

/// Translation keys of the four boot steps (prototype, task 5.1).
pub const BOOT_STEPS: [&str; 4] = ["ld_b1", "ld_b2", "ld_b3", "ld_b4"];

/// The lines (after `lume: `) that start each boot step, each the phase its text names (task
/// 16.5): the system until the root is mounted, the card until the initramfs hands ROMS over,
/// the services until the frontend. They are written today by initramfs/init (`console:`,
/// `ROMS mounted at`), initramfs/lib/slots.sh (`root:`) and the session (`frontend started:`);
/// tests/unit/test_progress_boot.py checks that they still are.
pub const BOOT_MARKS: [(&str, u32); 4] = [("console: ", 1), ("root: ", 2), ("ROMS mounted at ", 3), ("frontend started: ", 4)];

/// Lines after which the boot does not go on by itself: the emergency shell of the
/// initramfs and the session giving up on the frontend.
pub const BOOT_FATAL: [&str; 2] = ["opening emergency shell", "frontend stopped after "];

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum BootMark {
    /// the step (1 to 4) starts
    Step(u32),
    /// an `ERROR:` line: the boot goes on (the splash decides what to show, task 11.2)
    Error(String),
    /// the boot stopped: emergency shell, or the frontend given up
    Fatal(String),
}

/// The message of a kernel log record: a `/dev/kmsg` record (`6,339,5000,-;text`), a dmesg
/// line (`[    1.234567] text`) or the bare text.
fn kmsg_text(line: &str) -> &str {
    let line = line.trim_end_matches('\n');
    let line = match line.split_once(';') {
        Some((head, rest)) if head.split(',').count() >= 3 && head.split(',').next().is_some_and(|p| p.parse::<u32>().is_ok()) => rest,
        _ => line,
    };
    let line = if line.starts_with('[') { line.split_once("] ").map_or(line, |(_, r)| r) } else { line };
    line.trim_start()
}

/// The boot step, error or stop a kernel log record means; None for any other record.
pub fn boot_mark(line: &str) -> Option<BootMark> {
    let msg = kmsg_text(line).strip_prefix("lume: ")?;
    if BOOT_FATAL.iter().any(|f| msg.starts_with(f)) {
        return Some(BootMark::Fatal(msg.into()));
    }
    if msg.starts_with("ERROR: ") {
        return Some(BootMark::Error(msg.into()));
    }
    BOOT_MARKS.iter().find(|(p, _)| msg.starts_with(p)).map(|&(_, n)| BootMark::Step(n))
}

/// The boot as a [`Progress`] (task `boot`, 4 steps): only forward, a fatal mark fails it.
pub struct BootTracker {
    step: u32,
    failed: bool,
}

impl Default for BootTracker {
    fn default() -> Self {
        BootTracker { step: 1, failed: false }
    }
}

impl BootTracker {
    pub fn progress(&self) -> Progress {
        let n = self.step.clamp(1, BOOT_STEPS.len() as u32);
        let mut p = Progress::steps(n, BOOT_STEPS.len() as u32, BOOT_STEPS[n as usize - 1]);
        if self.failed {
            p.state = State::Fail;
        }
        p
    }

    /// Feeds one kernel log record; Some(progress) when the screen should change.
    pub fn feed(&mut self, line: &str) -> Option<Progress> {
        match boot_mark(line)? {
            BootMark::Step(n) if n > self.step && !self.failed => self.step = n,
            BootMark::Fatal(_) if !self.failed => self.failed = true,
            _ => return None,
        }
        Some(self.progress())
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::cell::Cell;
    use std::rc::Rc;

    fn tmpdir(name: &str) -> PathBuf {
        let d = std::env::temp_dir().join(format!("lume-progress-{name}-{}", std::process::id()));
        let _ = fs::remove_dir_all(&d);
        fs::create_dir_all(&d).unwrap();
        d
    }

    fn fake_clock(start: u64) -> (Rc<Cell<u64>>, Box<dyn Fn() -> u64>) {
        let c = Rc::new(Cell::new(start));
        let c2 = c.clone();
        (c, Box::new(move || c2.get()))
    }

    #[test]
    fn format_is_frozen() {
        let mut p = Progress::steps(2, 3, "ld_l2").with_title("ld_tpush");
        p.t = 1234;
        p.pid = 345;
        assert_eq!(p.format(), "v=1\nstate=run\nbar=steps\nstep=2\ntotal=3\ntext=ld_l2\ntitle=ld_tpush\nt=1234\npid=345\n");
        assert_eq!(Progress::parse(&p.format()), Some(p));
    }

    #[test]
    fn bytes_and_unit_round_trip() {
        let p = Progress {
            state: State::Run,
            bar: Bar::Bytes,
            step: 1,
            total: 3,
            label: Label::Unit("ld_part".into()),
            title: None,
            bytes: 270,
            bytes_total: 540,
            t: 9,
            pid: 1,
        };
        assert!(p.format().contains("unit=ld_part\n") && p.format().contains("bytes=270\nbytes_total=540\n"));
        assert_eq!(Progress::parse(&p.format()), Some(p.clone()));
        assert_eq!(p.fraction(), Some(0.5));
    }

    #[test]
    fn fraction_follows_the_number_shown() {
        assert_eq!(Progress::steps(1, 3, "ld_l1").fraction(), Some(1.0 / 3.0));
        assert_eq!(Progress::steps(2, 4, "ld_b2").fraction(), Some(0.5));
        assert_eq!(Progress::steps(3, 3, "ld_p3").fraction(), Some(1.0), "3/3 is a full bar");
        let mut done = Progress::steps(3, 3, "ld_l3");
        done.state = State::Done;
        assert_eq!(done.fraction(), Some(1.0));
        let mut indet = Progress::steps(0, 0, "ld_wait");
        indet.bar = Bar::Indet;
        assert!(indet.valid());
        assert_eq!(indet.fraction(), None);
    }

    #[test]
    fn parse_refuses_what_is_not_the_format() {
        let ok = "v=1\nstate=run\nbar=steps\nstep=1\ntotal=3\ntext=ld_l1\nt=0\npid=1\n";
        assert!(Progress::parse(ok).is_some());
        // later fields are skipped
        assert!(Progress::parse(&format!("{ok}new=thing\n")).is_some());
        // another version, a cut file, a name instead of a key, a step past the total
        assert!(Progress::parse(&ok.replace("v=1", "v=2")).is_none());
        assert!(Progress::parse(&ok[..ok.len() - 1]).is_none());
        assert!(Progress::parse(&ok.replace("text=ld_l1", "text=Secret Name")).is_none());
        assert!(Progress::parse(&ok.replace("text=ld_l1", "text=/storage/roms/x.bin")).is_none());
        assert!(Progress::parse(&ok.replace("step=1", "step=4")).is_none());
        assert!(Progress::parse(&ok.replace("state=run", "state=maybe")).is_none());
        assert!(Progress::parse(&ok.replace("text=ld_l1\n", "")).is_none());
        assert!(Progress::parse("").is_none());
    }

    #[test]
    fn keys_only() {
        assert!(is_key("ld_b1") && is_key("off1"));
        for bad in ["", "Ld", "1ld", "ld-b1", "ld b1", "ld.b1", &"a".repeat(33)] {
            assert!(!is_key(bad), "{bad}");
        }
    }

    #[test]
    fn publisher_writes_with_the_fake_clock_and_leaves_no_temporary() {
        let d = tmpdir("pub");
        let (clock, f) = fake_clock(500);
        let mut p = Publisher::with_clock(&d, "load", f).unwrap();
        p.publish(Progress::steps(1, 3, "ld_l1").with_title("ld_tpush")).unwrap();
        clock.set(512);
        p.step(2, 3, "ld_l2").unwrap();
        let text = fs::read_to_string(d.join("load")).unwrap();
        let got = Progress::parse(&text).unwrap();
        assert_eq!((got.step, got.t, got.pid), (2, 512, std::process::id()));
        assert_eq!(got.title.as_deref(), Some("ld_tpush"), "the title stays");
        clock.set(530);
        p.end(State::Done).unwrap();
        let got = Progress::parse(&fs::read_to_string(d.join("load")).unwrap()).unwrap();
        assert_eq!((got.state, got.step, got.t), (State::Done, 2, 530));
        assert_eq!(fs::read_dir(&d).unwrap().count(), 1, "no temporary left");
        p.clear().unwrap();
        assert!(!d.join("load").exists());
        p.clear().unwrap();
    }

    #[test]
    fn publisher_refuses_names_and_needs_the_folder() {
        let d = tmpdir("refuse");
        assert!(Publisher::new(&d.join("missing"), "load").is_none(), "no folder, nobody reads");
        assert!(Publisher::new(&d, "../x").is_none());
        let mut p = Publisher::new(&d, "load").unwrap();
        assert!(p.publish(Progress::steps(1, 3, "Secret Name")).is_err());
        assert!(!d.join("load").exists());
    }

    #[test]
    fn publisher_does_not_write_through_a_planted_link() {
        let d = tmpdir("link");
        let target = d.join("target");
        fs::write(&target, "keep").unwrap();
        let tmp = d.join(format!(".load.tmp.{}", std::process::id()));
        std::os::unix::fs::symlink(&target, &tmp).unwrap();
        let mut p = Publisher::new(&d, "load").unwrap();
        p.step(1, 3, "ld_l1").unwrap();
        assert_eq!(fs::read_to_string(&target).unwrap(), "keep");
        assert!(Progress::parse(&fs::read_to_string(d.join("load")).unwrap()).is_some());
    }

    #[test]
    fn reader_reports_only_changes() {
        let d = tmpdir("reader");
        let (clock, f) = fake_clock(100);
        let mut w = Publisher::with_clock(&d, "exit", f).unwrap();
        let mut r = Reader::new(&d, "exit");
        assert_eq!(r.poll(), Update::Unchanged, "nothing yet");
        w.step(1, 3, "ld_e1").unwrap();
        assert!(matches!(r.poll(), Update::Changed(Some(p)) if p.step == 1));
        assert_eq!(r.poll(), Update::Unchanged);
        clock.set(150);
        w.step(2, 3, "ld_e2").unwrap();
        assert!(matches!(r.poll(), Update::Changed(Some(p)) if p.step == 2 && p.t == 150));
        // a file of another version keeps the last good state
        fs::write(d.join("exit"), "v=9\n").unwrap();
        assert_eq!(r.poll(), Update::Unchanged);
        assert_eq!(r.current().unwrap().step, 2);
        fs::remove_file(d.join("exit")).unwrap();
        assert_eq!(r.poll(), Update::Changed(None));
        assert!(r.current().is_none());
    }

    #[test]
    fn reader_tells_an_orphan_task() {
        let d = tmpdir("orphan");
        let procs = d.join("proc");
        fs::create_dir_all(procs.join("345")).unwrap();
        let mut p = Progress::steps(1, 3, "ld_p1");
        p.pid = 345;
        fs::write(d.join("power"), p.format()).unwrap();
        let mut r = Reader::new(&d, "power");
        r.poll();
        assert!(!r.orphan(&procs));
        fs::remove_dir(procs.join("345")).unwrap();
        assert!(r.orphan(&procs));
    }

    #[test]
    fn kernel_log_records_become_boot_steps() {
        assert_eq!(boot_mark("6,339,1520000,-;lume: console: GA36"), Some(BootMark::Step(1)));
        assert_eq!(boot_mark("lume: root: ga36/SLOTS (lume, runtime, base; read-only) + 32 MiB RAM layer"), Some(BootMark::Step(2)));
        assert_eq!(boot_mark("[    8.151810] lume: ROMS mounted at /storage"), Some(BootMark::Step(3)));
        assert_eq!(boot_mark("5,900,20000000,-;lume: frontend started: lume"), Some(BootMark::Step(4)));
        assert!(matches!(boot_mark("lume: ERROR: failed to mount ROMS; continuing without games partition"), Some(BootMark::Error(_))));
        assert!(matches!(boot_mark("lume: opening emergency shell on console"), Some(BootMark::Fatal(_))));
        assert!(matches!(boot_mark("lume: frontend stopped after 3 failures in 60s (x)"), Some(BootMark::Fatal(_))));
        for other in ["lume: searching for boot disk (PARTUUID=1-01)...", "lume: boot disk at /dev/mmcblk0","6,1,2,-;lume-bootsel: soc a33", "6,1,2,-;mmc0: new card", "", "lume:"] {
            assert_eq!(boot_mark(other), None, "{other}");
        }
    }

    #[test]
    fn boot_tracker_goes_only_forward_and_stops_on_a_fatal_mark() {
        let mut b = BootTracker::default();
        assert_eq!(b.progress(), Progress::steps(1, 4, "ld_b1"));
        assert_eq!(b.feed("lume: console: GA36"), None, "already step 1");
        assert_eq!(b.feed("lume: root: x").unwrap(), Progress::steps(2, 4, "ld_b2"));
        assert_eq!(b.feed("lume: ROMS mounted at /storage").unwrap(), Progress::steps(3, 4, "ld_b3"));
        assert_eq!(b.feed("lume: root: x"), None, "never back");
        assert_eq!(b.feed("lume: ERROR: something"), None, "an error alone changes nothing here");
        let f = b.feed("lume: opening emergency shell on console").unwrap();
        assert_eq!((f.state, f.step), (State::Fail, 3));
        assert_eq!(b.feed("lume: frontend started: lume"), None);
    }
}
