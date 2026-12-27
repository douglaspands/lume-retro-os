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
//! title=ld_tcard2     optional translation key of the screen title
//! bytes=270000000     with bar=bytes: done and total
//! bytes_total=540000000
//! expect=320          optional (task 16.7): the expected time of the current step, centiseconds
//! t=1234              uptime of the write in centiseconds (/proc/uptime, the publisher's clock)
//! pid=345             the publisher (a reader can tell a task that died)
//! ```
//!
//! Texts are translation keys (`[a-z][a-z0-9_]*`, up to 32 characters), never a game name or
//! a path: the screen translates them. Unknown keys are skipped (later fields stay readable by
//! older readers, so `expect=` kept `v=1`). The folder exists only once the session made it (a
//! reader may run); without it, a publisher does nothing.
//!
//! Where it stands in the contract of docs/SERVICOS.md (lume-integration 3.4): the files are
//! whole by rename and versioned (`v=1`; a reader skips any other version, `Reader`), as the
//! contract asks, but they stay `key=value` and one per task, in the folder of the service, and
//! there is no `state` or `cmd`: the writers are many (the shell `progress` of `lib.sh`, lume-run,
//! lume-ui) and it is the frozen format of the loading screens. The tasks that have a writer are
//! the [`crate::loading::LONG_TASKS`] (`trim`, `card2`) and the ones of the launcher and
//! `lume-run` (`load`, `exit`, `power`); the shell writer's sample is in
//! `tests/progress/test_progress.sh` (see `progress::tests::the_text_the_shell_writes_is_read`).
//!
//! # The bar by steps: smooth progress (task 16.7)
//!
//! A screen draws [`Progress::fill_at`] with the uptime of now ([`uptime_cs`]): during step k
//! of n the bar goes from (k-1)/n towards k/n at the pace
//! the step usually takes, `((k-1) + ease(x)) / n` with x = (now - t) / expected and
//! [`ease`]`(x) = 0.95 (1 - e^(-2x))` (0.82 of the share at the expected time, 0.93 at twice,
//! never the whole share), so a full bar means the step really ended (`state=done`). `t` is
//! when the step started (the publisher writes the file when the step changes); the expected
//! time is `expect=`, or without it the factory default of the task and step
//! ([`crate::steptimes::default_cs`]). The number stays the current step, `k/n`. A screen that
//! draws the smooth bar redraws a few times a second while a step runs, even when the file did
//! not change (`loading::SMOOTH_FRAME`, 10 a second), and stops when the state ends.
//!
//! The publisher writes `expect=` at each new step from the learned times on the card
//! ([`crate::steptimes`]; [`Publisher::learning`]) or the default, measures each step, and at
//! `end(Done)` records the measures there in one write.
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
    crate::paths::PROGRESS.path()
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
    /// the expected time of the current step, centiseconds (None: unknown, the default)
    pub expect: Option<u64>,
    /// uptime of the write, centiseconds
    pub t: u64,
    pub pid: u32,
}

/// The share of a step's part of the bar after `x` times its expected time:
/// `0.95 (1 - e^(-2x))`, 0 at the start, 0.82 at the expected time, 0.93 at twice, never 1.
pub fn ease(x: f32) -> f32 {
    if x.is_nan() || x <= 0.0 {
        return 0.0;
    }
    0.95 * (1.0 - (-2.0 * x).exp())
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
            expect: None,
            t: 0,
            pid: 0,
        }
    }

    pub fn with_expect(mut self, cs: u64) -> Progress {
        self.expect = Some(cs);
        self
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

    /// The expected time of the current step of `task`, centiseconds: `expect=`, else the
    /// factory default of that task and step (never 0).
    pub fn expected_cs(&self, task: &str) -> u64 {
        self.expect.unwrap_or_else(|| crate::steptimes::default_cs(task, self.step)).max(1)
    }

    /// Filled fraction of the bar at the uptime `now_cs` (task 16.7; [`uptime_cs`] on the
    /// same console as the publisher). A running bar by steps: ((k-1) + ease(x)) / n, with
    /// x = (now - t) / [`Progress::expected_cs`]; done is full; a failed bar by steps stays at
    /// the number (k/n, where it stopped); bytes by the bytes; indeterminate has none.
    pub fn fill_at(&self, task: &str, now_cs: u64) -> Option<f32> {
        if self.state == State::Done {
            return Some(1.0);
        }
        match self.bar {
            Bar::Steps if self.state == State::Run && self.total > 0 => {
                let k = self.step.clamp(1, self.total);
                let x = now_cs.saturating_sub(self.t) as f32 / self.expected_cs(task) as f32;
                Some(((k - 1) as f32 + ease(x)) / self.total as f32)
            }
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
        if let Some(e) = self.expect {
            s.push_str(&format!("expect={e}\n"));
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
        let mut expect = None;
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
                // optional: a bad value is only unknown, never a refused file
                "expect" => expect = val.parse::<u64>().ok().filter(|e| *e > 0),
                "t" => t = val.parse().ok()?,
                "pid" => pid = val.parse().ok()?,
                _ => {}
            }
        }
        if v != Some(VERSION) {
            return None;
        }
        let p = Progress { state: state?, bar: bar?, step: step?, total: total?, label: label?, title, bytes, bytes_total, expect, t, pid };
        p.valid().then_some(p)
    }
}

/// CLOCK_BOOTTIME now, in seconds and nanoseconds.
fn boottime() -> (u64, u64) {
    // SAFETY: an all-zero timespec is valid (musl on armv7 has private padding fields, so it
    // cannot be written field by field), and clock_gettime fills the one given
    let mut ts: libc::timespec = unsafe { std::mem::zeroed() };
    unsafe { libc::clock_gettime(libc::CLOCK_BOOTTIME, &mut ts) };
    (ts.tv_sec as u64, ts.tv_nsec as u64)
}

/// Uptime in centiseconds (CLOCK_BOOTTIME, the clock of /proc/uptime).
pub fn uptime_cs() -> u64 {
    let (s, ns) = boottime();
    s * 100 + ns / 10_000_000
}

/// Uptime in milliseconds, the same clock as [`uptime_cs`] (the last run of a bar, task 16.9:
/// a file's `t` times 10 is on this clock).
pub fn uptime_ms() -> u64 {
    let (s, ns) = boottime();
    s * 1000 + ns / 1_000_000
}

/// Writes `text` to `dir/name` through a new temporary `.<name>.tmp.<pid>` renamed in.
fn write_whole(dir: &Path, name: &str, text: &str) -> io::Result<()> {
    let tmp = dir.join(format!(".{}.tmp.{}", name.trim_start_matches('.'), std::process::id()));
    let _ = fs::remove_file(&tmp);
    // create_new: never through a link or a file someone else left under that name
    let r = (|| {
        let mut f = OpenOptions::new().write(true).create_new(true).open(&tmp)?;
        f.write_all(text.as_bytes())?;
        drop(f);
        fs::rename(&tmp, dir.join(name))
    })();
    if r.is_err() {
        let _ = fs::remove_file(&tmp);
    }
    r
}

/// The learning of a publisher's step times (task 16.7): where they are kept, the variant, the
/// steps measured so far and the one running.
struct Learning {
    store_path: PathBuf,
    variant: String,
    /// the learned times, for `expect=` (read once, when the learning starts)
    store: crate::steptimes::StepTimes,
    /// (step, centiseconds) of the steps that ended
    took: Vec<(u32, u64)>,
}

impl Learning {
    /// The hand-over file `.<task>.learn` (tmpfs): the variant, the steps measured and the
    /// running one, for a process that ends the task without having published it (the
    /// launcher ends lume-run's `exit`). Never a name or a path: ids and numbers.
    fn handover(&self, cur: Option<(u32, u64)>) -> String {
        let mut s = format!("variant={}\n", self.variant);
        for (step, cs) in &self.took {
            s.push_str(&format!("took={step} {cs}\n"));
        }
        if let Some((step, t0)) = cur {
            s.push_str(&format!("step={step} {t0}\n"));
        }
        s
    }
}

/// Parses a hand-over file: (variant, took, running step).
fn parse_handover(text: &str) -> Option<(String, Vec<(u32, u64)>, Option<(u32, u64)>)> {
    let pair = |v: &str| {
        let (a, b) = v.split_once(' ')?;
        Some((a.parse::<u32>().ok()?, b.parse::<u64>().ok()?))
    };
    let (mut variant, mut took, mut cur) = (None, Vec::new(), None);
    for line in text.lines() {
        match line.split_once('=') {
            Some(("variant", v)) if crate::steptimes::is_variant(v) => variant = Some(v.to_string()),
            Some(("took", v)) => took.extend(pair(v)),
            Some(("step", v)) => cur = pair(v),
            _ => {}
        }
    }
    Some((variant?, took, cur))
}

/// Writes the progress of one task. Never in the way of the task: every error is returned for
/// the log and nothing else happens.
///
/// Every write of a running bar by steps carries `expect=` (task 16.7): the learned time of
/// the step with [`Publisher::learning`], else the factory default. With learning, the
/// publisher measures each step (from the write that started it to the one that started the
/// next) and records the measures on the card at `end(Done)`, in one write; `fail` records
/// nothing.
pub struct Publisher {
    dir: PathBuf,
    task: String,
    clock: Box<dyn Fn() -> u64>,
    last: Option<Progress>,
    /// the running step and when it started
    cur: Option<(u32, u64)>,
    learn: Option<Learning>,
}

impl Publisher {
    /// None when the folder does not exist (nobody reads) or the task name is not valid.
    pub fn new(dir: &Path, task: &str) -> Option<Publisher> {
        Publisher::with_clock(dir, task, Box::new(uptime_cs))
    }

    /// The same, with the clock of the `t` field (the tests use a fake one).
    pub fn with_clock(dir: &Path, task: &str, clock: Box<dyn Fn() -> u64>) -> Option<Publisher> {
        (is_task(task) && dir.is_dir()).then(|| Publisher { dir: dir.to_path_buf(), task: task.into(), clock, last: None, cur: None, learn: None })
    }

    /// Learns the step times of this task in the store at `store` (`steptimes::path()`, on the
    /// card) under `variant` (`steptimes::variant(runner, core)`, `reboot`, `-`...). Reads the
    /// store once, now. An invalid variant (not ids) learns nothing.
    pub fn learning(mut self, store: &Path, variant: &str) -> Publisher {
        if crate::steptimes::is_variant(variant) {
            self.learn = Some(Learning { store_path: store.to_path_buf(), variant: variant.into(), store: crate::steptimes::StepTimes::load(store), took: Vec::new() });
        }
        self
    }

    /// Takes over a task another process published (its last state and, when it learns, its
    /// hand-over file), to end it: the launcher ends lume-run's `exit` at its first frame.
    /// Without a hand-over file nothing is learned.
    pub fn adopt(mut self, store: &Path) -> Publisher {
        let mut r = Reader::new(&self.dir, &self.task);
        r.poll();
        self.last = r.current().cloned();
        let handover = fs::read_to_string(self.handover_path()).ok().and_then(|t| parse_handover(&t));
        if let (Some(last), Some((variant, took, cur))) = (self.last.as_ref(), handover) {
            // the running step is the one of the file (else the hand-over is stale)
            if let Some((step, t0)) = cur.filter(|(s, _)| *s == last.step) {
                self.cur = Some((step, t0));
                self.learn = Some(Learning { store_path: store.to_path_buf(), variant, store: Default::default(), took });
            }
        }
        self
    }

    pub fn path(&self) -> PathBuf {
        self.dir.join(&self.task)
    }

    fn handover_path(&self) -> PathBuf {
        self.dir.join(format!(".{}.learn", self.task))
    }

    pub fn last(&self) -> Option<&Progress> {
        self.last.as_ref()
    }

    /// The expected time of `step` for `expect=`: learned, else the default.
    fn expected(&self, step: u32) -> u64 {
        match &self.learn {
            Some(l) => l.store.expected(&self.task, &l.variant, step),
            None => crate::steptimes::default_cs(&self.task, step),
        }
    }

    /// Writes `p` (with the time and our pid) to a new temporary and renames it in. A running
    /// bar by steps without `expect` gets it; a new step ends the running one (measured).
    pub fn publish(&mut self, mut p: Progress) -> io::Result<()> {
        let now = (self.clock)();
        p.t = now;
        p.pid = std::process::id();
        if !p.valid() {
            return Err(io::Error::new(io::ErrorKind::InvalidInput, "progress not valid (keys only, step within total)"));
        }
        let mut new_step = false;
        if p.bar == Bar::Steps && p.state == State::Run {
            if p.expect.is_none() {
                p.expect = Some(self.expected(p.step));
            }
            if self.cur.map(|(s, _)| s) != Some(p.step) {
                if let (Some((s, t0)), Some(l)) = (self.cur, self.learn.as_mut()) {
                    // forward only: a step shown again starts over, nothing measured
                    if p.step > s {
                        l.took.push((s, now.saturating_sub(t0)));
                    }
                }
                self.cur = Some((p.step, now));
                new_step = true;
            }
        }
        let r = write_whole(&self.dir, &self.task, &p.format());
        self.last = Some(p);
        if new_step {
            if let Some(l) = &self.learn {
                let _ = write_whole(&self.dir, &format!(".{}.learn", self.task), &l.handover(self.cur));
            }
        }
        r
    }

    /// Step `step` of `total` (named by `text`), keeping the title of the previous write.
    pub fn step(&mut self, step: u32, total: u32, text: &str) -> io::Result<()> {
        let mut p = Progress::steps(step, total, text);
        p.title = self.last.as_ref().and_then(|l| l.title.clone());
        self.publish(p)
    }

    /// The last write again with the state `state` (done or fail). `done` records the step
    /// times measured (with learning): one write of the store on the card; `fail` drops them.
    pub fn end(&mut self, state: State) -> io::Result<()> {
        let Some(mut p) = self.last.clone() else { return Ok(()) };
        p.state = state;
        let r = self.publish(p);
        let learned = match (state, self.learn.take()) {
            (State::Done, Some(l)) => {
                let now = self.last.as_ref().map_or(0, |p| p.t);
                self.save_learning(l, now)
            }
            _ => Ok(()),
        };
        self.cur = None;
        let _ = fs::remove_file(self.handover_path());
        r.and(learned)
    }

    /// Drops what was measured, so the end records nothing (a start given up on after its
    /// limit is not a time to learn).
    pub fn forget(&mut self) {
        if let Some(l) = self.learn.as_mut() {
            l.took.clear();
        }
        self.learn = None;
        let _ = fs::remove_file(self.handover_path());
    }

    /// The running step is not measured (its time says nothing of the next start), only the ones
    /// before it.
    pub fn unmeasured(&mut self) {
        self.cur = None;
    }

    fn save_learning(&self, mut l: Learning, now: u64) -> io::Result<()> {
        if let Some((s, t0)) = self.cur {
            l.took.push((s, now.saturating_sub(t0)));
        }
        if l.took.is_empty() {
            return Ok(());
        }
        // read again: another process may have learned in between
        let mut store = crate::steptimes::StepTimes::load(&l.store_path);
        for (step, cs) in &l.took {
            store.record(&self.task, &l.variant, *step, *cs);
        }
        store.save(&l.store_path)
    }

    /// Removes the file (the task is over and its screen gone), and what was measured.
    pub fn clear(&mut self) -> io::Result<()> {
        self.last = None;
        self.cur = None;
        if let Some(l) = self.learn.as_mut() {
            l.took.clear();
        }
        let _ = fs::remove_file(self.handover_path());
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

    fn tmpdir(name: &str) -> crate::testdir::TestDir {
        crate::testdir::TestDir::create(&format!("lume-progress-{name}"))
    }

    fn fake_clock(start: u64) -> (Rc<Cell<u64>>, Box<dyn Fn() -> u64>) {
        let c = Rc::new(Cell::new(start));
        let c2 = c.clone();
        (c, Box::new(move || c2.get()))
    }

    #[test]
    fn format_is_frozen() {
        let mut p = Progress::steps(2, 3, "ld_l2").with_title("ld_tcard2");
        p.t = 1234;
        p.pid = 345;
        assert_eq!(p.format(), "v=1\nstate=run\nbar=steps\nstep=2\ntotal=3\ntext=ld_l2\ntitle=ld_tcard2\nt=1234\npid=345\n");
        assert_eq!(Progress::parse(&p.format()), Some(p));
    }

    /// The text the shell `progress` of lib.sh writes for a step of `card2` (the sample of
    /// tests/progress/test_progress.sh, there with the pid of the shell, here 345): the writer and
    /// the reader of the frozen format meet on the same lines.
    #[test]
    fn the_text_the_shell_writes_is_read() {
        let text = "v=1\nstate=run\nbar=steps\nstep=2\ntotal=4\ntext=ld_c2\ntitle=ld_tcard2\nt=1234\npid=345\n";
        let mut want = Progress::steps(2, 4, "ld_c2").with_title("ld_tcard2");
        want.t = 1234;
        want.pid = 345;
        assert_eq!(Progress::parse(text), Some(want.clone()));
        assert_eq!(want.format(), text);
        // another version is skipped, as the contract asks of a reader
        assert_eq!(Progress::parse(&text.replace("v=1", "v=2")), None);
        // the tasks that have a writer
        for task in crate::loading::LONG_TASKS {
            assert!(is_task(task));
        }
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
            expect: None,
            t: 9,
            pid: 1,
        };
        assert!(p.format().contains("unit=ld_part\n") && p.format().contains("bytes=270\nbytes_total=540\n"));
        assert_eq!(Progress::parse(&p.format()), Some(p.clone()));
        assert_eq!(p.fill_at("card2",0), Some(0.5));
    }

    #[test]
    fn only_done_fills_the_bar_by_steps() {
        let mut last = Progress::steps(3, 3, "ld_p3").with_expect(10);
        last.t = 0;
        assert!(last.fill_at("power", 1_000_000).unwrap() < 1.0, "3/3 running is not full");
        let mut done = Progress::steps(3, 3, "ld_l3");
        done.state = State::Done;
        assert_eq!(done.fill_at("load", 0), Some(1.0));
        let mut indet = Progress::steps(0, 0, "ld_wait");
        indet.bar = Bar::Indet;
        assert!(indet.valid());
        assert_eq!(indet.fill_at("trim", 0), None);
    }

    fn close(a: f32, b: f32) -> bool {
        (a - b).abs() < 1e-3
    }

    #[test]
    fn ease_values() {
        assert_eq!(ease(0.0), 0.0);
        assert_eq!(ease(-1.0), 0.0);
        assert_eq!(ease(f32::NAN), 0.0);
        assert!(close(ease(1.0), 0.8214), "{}", ease(1.0));
        assert!(close(ease(2.0), 0.9326), "{}", ease(2.0));
        assert!(ease(100.0) <= 0.95 && ease(100.0) > 0.949, "never the whole share");
        assert!(ease(0.5) < ease(1.0) && ease(1.0) < ease(1.5), "only forward");
    }

    #[test]
    fn fill_at_moves_through_the_share_of_the_step() {
        // step 2 of 3 started at 1000, expected to take 200 cs
        let mut p = Progress::steps(2, 3, "ld_l2").with_expect(200);
        p.t = 1000;
        assert!(close(p.fill_at("load", 1000).unwrap(), 1.0 / 3.0), "the start: the steps before");
        assert!(close(p.fill_at("load", 900).unwrap(), 1.0 / 3.0), "a clock behind the write: the start");
        assert!(close(p.fill_at("load", 1100).unwrap(), (1.0 + ease(0.5)) / 3.0), "the middle");
        assert!(close(p.fill_at("load", 1200).unwrap(), (1.0 + 0.8214) / 3.0), "the expected time");
        assert!(close(p.fill_at("load", 1400).unwrap(), (1.0 + 0.9326) / 3.0), "twice the expected time");
        assert!(p.fill_at("load", 1_000_000).unwrap() < 2.0 / 3.0, "never the next step before it starts");
        // the last step never fills the bar while it runs
        let mut last = Progress::steps(3, 3, "ld_l3").with_expect(320);
        last.t = 50;
        assert!(last.fill_at("load", 100_000).unwrap() < 1.0);
        assert!(last.fill_at("load", 100_000).unwrap() > 0.98);
    }

    #[test]
    fn fill_at_without_expect_takes_the_default_of_the_task_and_step() {
        let mut p = Progress::steps(3, 3, "ld_l3");
        p.t = 0;
        assert_eq!(p.expected_cs("load"), crate::steptimes::default_cs("load", 3));
        let at = crate::steptimes::default_cs("load", 3);
        assert!(close(p.fill_at("load", at).unwrap(), (2.0 + 0.8214) / 3.0));
        assert_eq!(p.expected_cs("unknown_task"), crate::steptimes::FALLBACK_CS);
    }

    #[test]
    fn fill_at_done_fail_bytes_and_indeterminate() {
        let mut done = Progress::steps(1, 3, "ld_l1").with_expect(100);
        done.state = State::Done;
        assert_eq!(done.fill_at("load", 0), Some(1.0), "done is full");
        let mut fail = Progress::steps(2, 3, "ld_l2").with_expect(100);
        fail.state = State::Fail;
        assert_eq!(fail.fill_at("load", 10_000), Some(2.0 / 3.0), "fail stays at the number, still");
        let mut bytes = Progress::steps(1, 3, "ld_c1");
        bytes.bar = Bar::Bytes;
        bytes.bytes = 1;
        bytes.bytes_total = 4;
        assert_eq!(bytes.fill_at("card2",10_000), Some(0.25));
        let mut indet = Progress::steps(0, 0, "ld_wait");
        indet.bar = Bar::Indet;
        assert_eq!(indet.fill_at("trim", 10_000), None);
    }

    #[test]
    fn expect_round_trips_and_is_optional() {
        let mut p = Progress::steps(2, 3, "ld_l2").with_title("ld_tcard2").with_expect(320);
        p.t = 1234;
        p.pid = 345;
        let text = p.format();
        assert_eq!(text, "v=1\nstate=run\nbar=steps\nstep=2\ntotal=3\ntext=ld_l2\ntitle=ld_tcard2\nexpect=320\nt=1234\npid=345\n");
        assert_eq!(Progress::parse(&text), Some(p.clone()));
        let without = text.replace("expect=320\n", "");
        assert_eq!(Progress::parse(&without).unwrap().expect, None);
        // a bad expect is only unknown: the file stays readable
        assert_eq!(Progress::parse(&text.replace("expect=320", "expect=soon")).unwrap().expect, None);
        assert_eq!(Progress::parse(&text.replace("expect=320", "expect=0")).unwrap().expect, None);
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
        p.publish(Progress::steps(1, 3, "ld_l1").with_title("ld_tcard2")).unwrap();
        clock.set(512);
        p.step(2, 3, "ld_l2").unwrap();
        let text = fs::read_to_string(d.join("load")).unwrap();
        let got = Progress::parse(&text).unwrap();
        assert_eq!((got.step, got.t, got.pid), (2, 512, std::process::id()));
        assert_eq!(got.title.as_deref(), Some("ld_tcard2"), "the title stays");
        clock.set(530);
        p.end(State::Done).unwrap();
        let got = Progress::parse(&fs::read_to_string(d.join("load")).unwrap()).unwrap();
        assert_eq!((got.state, got.step, got.t), (State::Done, 2, 530));
        assert_eq!(fs::read_dir(&d).unwrap().count(), 1, "no temporary left");
        p.clear().unwrap();
        assert!(!d.join("load").exists());
        p.clear().unwrap();
    }

    fn read(d: &Path, task: &str) -> Progress {
        Progress::parse(&fs::read_to_string(d.join(task)).unwrap()).unwrap()
    }

    #[test]
    fn publisher_writes_expect_without_a_store_from_the_defaults() {
        let d = tmpdir("expectdef");
        let (_c, f) = fake_clock(10);
        let mut p = Publisher::with_clock(&d, "load", f).unwrap();
        p.step(1, 3, "ld_l1").unwrap();
        assert_eq!(read(&d, "load").expect, Some(crate::steptimes::default_cs("load", 1)));
        p.step(3, 3, "ld_l3").unwrap();
        assert_eq!(read(&d, "load").expect, Some(crate::steptimes::default_cs("load", 3)));
        p.end(State::Done).unwrap();
        assert_eq!(read(&d, "load").expect, Some(crate::steptimes::default_cs("load", 3)), "the end keeps it");
        assert!(!d.join(".load.learn").exists(), "no learning, no hand-over");
        // an indeterminate bar has no expected time
        let mut t = Publisher::new(&d, "trim").unwrap();
        let mut indet = Progress::steps(0, 0, "ld_wait");
        indet.bar = Bar::Indet;
        t.publish(indet).unwrap();
        assert_eq!(read(&d, "trim").expect, None);
    }

    #[test]
    fn publisher_learns_the_steps_and_saves_them_once_at_done() {
        let d = tmpdir("learn");
        let store = d.join("card/step-times");
        fs::create_dir_all(d.join("card")).unwrap();
        fs::write(&store, "load retroarch/snes9x 1 400\n").unwrap();
        let prog = d.join("progress");
        fs::create_dir_all(&prog).unwrap();
        let (clock, f) = fake_clock(1000);
        let mut p = Publisher::with_clock(&prog, "load", f).unwrap().learning(&store, "retroarch/snes9x");
        p.step(1, 3, "ld_l1").unwrap();
        assert_eq!(read(&prog, "load").expect, Some(400), "the learned time");
        clock.set(1300);
        p.step(2, 3, "ld_l2").unwrap();
        assert_eq!(read(&prog, "load").expect, Some(crate::steptimes::default_cs("load", 2)), "not learned yet: the default");
        let handover = fs::read_to_string(prog.join(".load.learn")).unwrap();
        assert_eq!(handover, "variant=retroarch/snes9x\ntook=1 300\nstep=2 1300\n");
        clock.set(1310);
        p.step(2, 3, "ld_l2").unwrap();
        clock.set(1320);
        p.step(3, 3, "ld_l3").unwrap();
        assert_eq!(fs::read_to_string(&store).unwrap(), "load retroarch/snes9x 1 400\n", "nothing written to the card before the end");
        clock.set(1820);
        p.end(State::Done).unwrap();
        let s = crate::steptimes::StepTimes::load(&store);
        assert_eq!(s.get("load", "retroarch/snes9x", 1), Some(370), "0.7 x 400 + 0.3 x 300");
        assert_eq!(s.get("load", "retroarch/snes9x", 2), Some(20));
        assert_eq!(s.get("load", "retroarch/snes9x", 3), Some(500));
        assert!(!prog.join(".load.learn").exists(), "the hand-over is gone");
        let after = fs::read_to_string(&store).unwrap();
        // a second end writes nothing more
        p.end(State::Done).unwrap();
        assert_eq!(fs::read_to_string(&store).unwrap(), after);
    }

    #[test]
    fn publisher_records_nothing_on_fail_or_when_forgotten() {
        let d = tmpdir("learnfail");
        let store = d.join("step-times");
        let prog = d.join("progress");
        fs::create_dir_all(&prog).unwrap();
        let (clock, f) = fake_clock(0);
        let mut p = Publisher::with_clock(&prog, "load", f).unwrap().learning(&store, "ppsspp/-");
        p.step(1, 3, "ld_l1").unwrap();
        clock.set(500);
        p.step(2, 3, "ld_l2").unwrap();
        p.end(State::Fail).unwrap();
        assert!(!store.exists(), "fail: no write");
        assert!(!prog.join(".load.learn").exists());
        let (clock, f) = fake_clock(0);
        let mut p = Publisher::with_clock(&prog, "load", f).unwrap().learning(&store, "ppsspp/-");
        p.step(1, 3, "ld_l1").unwrap();
        clock.set(6000);
        p.forget();
        p.end(State::Done).unwrap();
        assert!(!store.exists(), "given up: no write");
    }

    #[test]
    fn publisher_without_a_card_folder_still_publishes() {
        let d = tmpdir("nocard");
        let (clock, f) = fake_clock(0);
        let mut p = Publisher::with_clock(&d, "exit", f).unwrap().learning(&d.join("missing/step-times"), "retroarch/snes9x");
        p.step(1, 3, "ld_e1").unwrap();
        clock.set(50);
        assert!(p.end(State::Done).is_err(), "the store's error goes to the log");
        assert_eq!(read(&d, "exit").state, State::Done, "the end is published anyway");
        assert!(!d.join("missing").exists());
        // an invalid variant learns nothing
        let mut q = Publisher::new(&d, "exit").unwrap().learning(&d.join("step-times"), "Secret Name");
        q.step(1, 3, "ld_e1").unwrap();
        q.end(State::Done).unwrap();
        assert!(!d.join("step-times").exists());
    }

    #[test]
    fn another_process_ends_the_task_and_learns_its_steps() {
        let d = tmpdir("adopt");
        let store = d.join("step-times");
        let prog = d.join("progress");
        fs::create_dir_all(&prog).unwrap();
        let (clock, f) = fake_clock(100);
        let mut run = Publisher::with_clock(&prog, "exit", f).unwrap().learning(&store, "retroarch/snes9x");
        run.step(1, 3, "ld_e1").unwrap();
        clock.set(220);
        run.step(2, 3, "ld_e2").unwrap();
        clock.set(250);
        run.step(3, 3, "ld_e3").unwrap();
        drop(run);
        // the launcher, at its first frame
        let mut ui = Publisher::with_clock(&prog, "exit", Box::new(|| 340)).unwrap().adopt(&store);
        assert_eq!(ui.last().map(|p| p.step), Some(3));
        ui.end(State::Done).unwrap();
        assert_eq!(read(&prog, "exit").state, State::Done);
        let s = crate::steptimes::StepTimes::load(&store);
        assert_eq!((s.get("exit", "retroarch/snes9x", 1), s.get("exit", "retroarch/snes9x", 2), s.get("exit", "retroarch/snes9x", 3)), (Some(120), Some(30), Some(90)));
        assert!(!prog.join(".exit.learn").exists());
        // no hand-over (no learning, or a stale one): only the end
        let mut w = Publisher::new(&prog, "exit").unwrap();
        w.step(3, 3, "ld_e3").unwrap();
        fs::write(prog.join(".exit.learn"), "variant=retroarch/snes9x\nstep=2 10\n").unwrap();
        let mut ui = Publisher::new(&prog, "exit").unwrap().adopt(&store);
        let before = fs::read_to_string(&store).unwrap();
        ui.end(State::Done).unwrap();
        assert_eq!(fs::read_to_string(&store).unwrap(), before, "a stale hand-over learns nothing");
    }

    #[test]
    fn clear_drops_the_measures() {
        let d = tmpdir("learnclear");
        let store = d.join("step-times");
        let (clock, f) = fake_clock(0);
        let mut p = Publisher::with_clock(&d, "load", f).unwrap().learning(&store, "-");
        p.step(1, 3, "ld_l1").unwrap();
        clock.set(100);
        p.step(2, 3, "ld_l2").unwrap();
        p.clear().unwrap();
        assert!(!d.join(".load.learn").exists());
        p.step(1, 3, "ld_l1").unwrap();
        clock.set(130);
        p.end(State::Done).unwrap();
        let s = crate::steptimes::StepTimes::load(&store);
        assert_eq!((s.get("load", "-", 1), s.get("load", "-", 2)), (Some(30), None), "only the steps after the clear");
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
