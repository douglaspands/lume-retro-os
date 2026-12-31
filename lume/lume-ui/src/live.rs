//! The games that live by the console's clock (`needs_clock` of the catalog; tamagotchi-core D4)
//! live the time they were closed while the player is in the menu, so opening one is quick:
//! `lume-pet-live CORE SAVES_DIR ROMS_DIR`, once per system, one at a time.
//!
//! A thread of its own checks the card, starts the program and sleeps in the kernel until it
//! ends; it sends nothing to the main loop, so an idle launcher is never woken or redrawn. With
//! nothing to do there is no thread.

use std::collections::VecDeque;
use std::os::unix::process::ExitStatusExt;
use std::path::{Path, PathBuf};
use std::process::{Command, Stdio};
use std::sync::{Arc, Condvar, Mutex, MutexGuard};
use std::time::{Duration, Instant};

use lume_core::catalog::Catalog;

use crate::launch::Dirs;

pub const BIN: &str = "/usr/bin/lume-pet-live";
/// From the first frame, the wake or the new time to the start: the card and the CPU go first to
/// what the player does then.
pub const SETTLE: Duration = Duration::from_secs(2);

/// One run of the program.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Job {
    pub core: PathBuf,
    pub saves: PathBuf,
    pub roms: PathBuf,
}

/// The runs the catalog asks for; the card is not read here.
pub fn jobs(catalog: &Catalog, dirs: &Dirs, arch: &str) -> Vec<Job> {
    let job = |s: &lume_core::catalog::System| {
        let core = catalog.core_path(&dirs.cores, s.default_core(arch)?);
        Some(Job { core, saves: dirs.storage.join("saves"), roms: dirs.roms().join(&s.id) })
    };
    catalog.systems.iter().filter(|s| s.needs_clock).filter_map(job).collect()
}

/// There may be time to live: the program, games, their saves and a clock that can be believed.
fn due(bin: &Path, storage: &Path, job: &Job) -> bool {
    let filled = |d: &Path| std::fs::read_dir(d).is_ok_and(|mut e| e.next().is_some());
    let saves = job.roms.file_name().map(|n| job.saves.join(n));
    bin.exists() && filled(&job.roms) && saves.is_some_and(|d| filled(&d)) && lume_core::clock::clock_is_right_at(storage)
}

#[derive(Default)]
struct State {
    queue: VecDeque<Job>,
    /// nothing starts before it
    at: Option<Instant>,
    /// the worker thread is there
    working: bool,
    /// the program running, not reaped yet: its pid is still its own
    pid: Option<libc::pid_t>,
}

struct Inner {
    bin: PathBuf,
    storage: PathBuf,
    settle: Duration,
    state: Mutex<State>,
    changed: Condvar,
}

#[derive(Clone)]
pub struct Live(Arc<Inner>);

impl Live {
    pub fn new(bin: PathBuf, storage: PathBuf, settle: Duration) -> Live {
        Live(Arc::new(Inner { bin, storage, settle, state: Mutex::default(), changed: Condvar::new() }))
    }

    /// Runs `jobs` after the settle time; a program still running ends first.
    pub fn start(&self, jobs: Vec<Job>) {
        if jobs.is_empty() {
            return;
        }
        let mut st = self.0.lock();
        st.queue = jobs.into();
        st.at = Some(Instant::now() + self.0.settle);
        if !st.working {
            st.working = true;
            let inner = self.0.clone();
            std::thread::spawn(move || inner.work());
        }
    }

    /// Nothing more starts, and the running program is told to end. Does not wait for it: it saves
    /// and leaves by itself, and is reaped by the thread (by init once the launcher is gone).
    pub fn stop(&self) {
        let mut st = self.0.lock();
        st.queue.clear();
        if let Some(pid) = st.pid {
            // SAFETY: not reaped yet (`pid` is cleared first, under this lock)
            unsafe { libc::kill(pid, libc::SIGTERM) };
        }
        self.0.changed.notify_all();
    }

    /// [`Self::stop`], and until it saved and left: before the saves are copied or moved. Not from the
    /// interface's thread.
    /// False: it still runs after `most`.
    pub fn stop_and_wait(&self, most: Duration) -> bool {
        self.stop();
        let until = Instant::now() + most;
        while self.busy() && Instant::now() < until {
            std::thread::sleep(Duration::from_millis(20));
        }
        !self.busy()
    }

    /// Work is waiting or running.
    pub fn busy(&self) -> bool {
        self.0.lock().working
    }
}

impl Inner {
    fn lock(&self) -> MutexGuard<'_, State> {
        self.state.lock().unwrap_or_else(|e| e.into_inner())
    }

    fn work(&self) {
        let mut st = self.lock();
        loop {
            let Some(job) = st.queue.front().cloned() else {
                st.working = false;
                return;
            };
            let left = st.at.map_or(Duration::ZERO, |t| t.saturating_duration_since(Instant::now()));
            if !left.is_zero() {
                st = self.changed.wait_timeout(st, left).unwrap_or_else(|e| e.into_inner()).0;
                continue;
            }
            // the card is read without the lock: `stop` never waits for it
            drop(st);
            let due = due(&self.bin, &self.storage, &job);
            st = self.lock();
            if st.queue.front() != Some(&job) {
                continue;
            }
            st.queue.pop_front();
            if due {
                st = self.run(st, &job);
            }
        }
    }

    fn run<'a>(&'a self, mut st: MutexGuard<'a, State>, job: &Job) -> MutexGuard<'a, State> {
        let log = |m: String| lume_core::log::line("lume-ui", &format!("{}: {m}", self.bin.display()));
        let mut cmd = Command::new(&self.bin);
        cmd.arg(&job.core).arg(&job.saves).arg(&job.roms).stdin(Stdio::null()).stdout(Stdio::null());
        let mut child = match cmd.spawn() {
            Ok(c) => c,
            Err(e) => {
                log(format!("not started: {e}"));
                return st;
            }
        };
        let pid = child.id();
        st.pid = Some(pid as libc::pid_t);
        drop(st);
        // waits without reaping, so the pid cannot be another process's while `stop` may use it
        // SAFETY: siginfo_t is plain data, written by the kernel
        let mut info: libc::siginfo_t = unsafe { std::mem::zeroed() };
        while unsafe { libc::waitid(libc::P_PID, pid, &mut info, libc::WEXITED | libc::WNOWAIT) } == -1
            && std::io::Error::last_os_error().kind() == std::io::ErrorKind::Interrupted
        {}
        let mut st = self.lock();
        st.pid = None;
        match child.wait() {
            // SIGTERM: stopped before it was ready to take the signal
            Ok(s) if s.success() || s.signal() == Some(libc::SIGTERM) => {}
            Ok(s) => log(format!("failed: {s}")),
            Err(e) => log(format!("not waited for: {e}")),
        }
        st
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::fs;

    #[test]
    fn only_with_the_program_games_saves_and_the_right_time() {
        let d = lume_core::testdir::TestDir::create("lume-ui-live-due");
        let job = Job { core: "core.so".into(), saves: d.join("saves"), roms: d.join("roms/pets") };
        let bin = d.join("bin");
        let check = || due(&bin, &d, &job);
        for dir in ["saves/pets", "roms/pets", "system"] {
            fs::create_dir_all(d.join(dir)).unwrap();
        }
        // each file is needed: all but one is never enough
        let files = ["bin", "saves/pets/a.srm", "roms/pets/a.b", "system/clock-set"];
        let write = |f: &str| fs::write(d.join(f), "ntp 1798334912\n").unwrap();
        files.iter().for_each(|f| write(f));
        assert!(check());
        for f in files {
            fs::remove_file(d.join(f)).unwrap();
            assert!(!check(), "without {f}");
            write(f);
        }
        write("system/clock-lost");
        assert!(!check(), "the time was lost");
        fs::remove_file(d.join("system/clock-lost")).unwrap();
        fs::remove_dir_all(d.join("saves/pets")).unwrap();
        assert!(!check(), "no saves folder");
    }
}
