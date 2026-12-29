//! The background run of the games that live by the clock (src/live.rs), with a stand-in program:
//! it starts, ends, is stopped and is reaped, never two at once.

mod common;

use std::fs;
use std::path::{Path, PathBuf};
use std::time::{Duration, Instant};

use lume_core::testdir::TestDir;
use lume_ui::launch::Dirs;
use lume_ui::live::{jobs, Job, Live};

const BIN: &str = concat!(env!("CARGO_MANIFEST_DIR"), "/tests/stand-ins/lume-pet-live");

struct Card {
    root: TestDir,
    job: Job,
}

fn card(name: &str) -> Card {
    let root = TestDir::new(&format!("lume-ui-live-{name}"));
    for (f, text) in [("roms/pets/a.b", "x"), ("saves/pets/a.srm", "x"), ("system/clock-set", "ntp 1798334912\n")] {
        fs::create_dir_all(root.join(f).parent().unwrap()).unwrap();
        fs::write(root.join(f), text).unwrap();
    }
    let job = Job { core: "core.so".into(), saves: root.join("saves"), roms: root.join("roms/pets") };
    Card { root, job }
}

impl Card {
    fn live(&self, settle: Duration) -> Live {
        Live::new(BIN.into(), self.root.to_path_buf(), settle)
    }

    fn flag(&self, name: &str) -> PathBuf {
        let p = self.root.join("saves").join(name);
        fs::write(&p, "").unwrap();
        p
    }

    fn log(&self) -> Vec<String> {
        fs::read_to_string(self.root.join("saves/log")).unwrap_or_default().lines().map(String::from).collect()
    }

    /// The first word of each line, and the pids: each must be gone, not a zombie.
    fn ended(&self) -> Vec<String> {
        let log = self.log();
        for l in &log {
            let pid = l.split(' ').nth(1).unwrap();
            assert!(!Path::new("/proc").join(pid).exists(), "not reaped: {l}");
        }
        log.iter().map(|l| l.split(' ').next().unwrap().to_string()).collect()
    }
}

fn until(what: &str, f: impl Fn() -> bool) {
    let t = Instant::now();
    while !f() {
        assert!(t.elapsed() < Duration::from_secs(10), "{what}");
        std::thread::sleep(Duration::from_millis(5));
    }
}

#[test]
fn the_jobs_are_the_systems_of_the_clock_with_the_catalog_core() {
    let mut catalog = common::catalog();
    let dirs = Dirs { storage: "/storage".into(), storage2: "/storage2".into(), cores: "/cores".into() };
    let got = jobs(&catalog, &dirs, "aarch64");
    let want: Vec<Job> = catalog
        .systems
        .iter()
        .filter(|s| s.needs_clock)
        .map(|s| Job {
            core: catalog.core_path(Path::new("/cores"), s.default_core("aarch64").unwrap()),
            saves: "/storage/saves".into(),
            roms: Path::new("/storage/roms").join(&s.id),
        })
        .collect();
    assert!(!want.is_empty());
    assert_eq!(got, want);
    catalog.systems.iter_mut().for_each(|s| s.needs_clock = false);
    assert_eq!(jobs(&catalog, &dirs, "aarch64"), []);
}

#[test]
fn it_runs_with_its_arguments_and_is_reaped() {
    let c = card("run");
    let live = c.live(Duration::ZERO);
    live.start(vec![c.job.clone()]);
    until("ends", || !live.busy());
    let log = c.log();
    let args = format!(" core.so {} {}", c.job.saves.display(), c.job.roms.display());
    assert!(log[0].starts_with("start ") && log[0].ends_with(&args), "{log:?}");
    assert_eq!(c.ended(), ["start", "end"]);
    // nothing to live by: nothing runs
    fs::remove_file(c.root.join("system/clock-set")).unwrap();
    live.start(vec![c.job.clone()]);
    until("looked", || !live.busy());
    assert_eq!(c.log().len(), 2);
}

#[test]
fn stop_ends_the_running_program_at_once_and_the_next_one() {
    let c = card("stop");
    c.flag("hold");
    let live = c.live(Duration::ZERO);
    live.start(vec![c.job.clone(), Job { core: "other.so".into(), ..c.job.clone() }]);
    until("starts", || c.log().len() == 1);
    let t = Instant::now();
    live.stop();
    assert!(t.elapsed() < Duration::from_millis(100), "the launch does not wait: {:?}", t.elapsed());
    until("ends", || !live.busy());
    assert_eq!(c.ended(), ["start", "term"]);
    live.stop();
}

#[test]
fn stop_in_the_settle_time_starts_nothing() {
    let c = card("settle");
    let live = c.live(Duration::from_secs(60));
    live.start(vec![c.job.clone()]);
    assert!(live.busy());
    live.stop();
    until("gives up", || !live.busy());
    assert_eq!(c.log(), Vec::<String>::new());
}

#[test]
fn a_new_start_waits_for_the_program_still_running() {
    let c = card("again");
    let hold = c.flag("hold");
    let live = c.live(Duration::ZERO);
    live.start(vec![c.job.clone()]);
    until("starts", || c.log().len() == 1);
    // suspended and awake again before the first one left
    live.stop();
    live.start(vec![c.job.clone()]);
    until("starts again", || c.log().len() == 3);
    // asked again while it runs: once more after it, not next to it
    live.start(vec![c.job.clone()]);
    fs::remove_file(hold).unwrap();
    until("ends", || !live.busy());
    assert_eq!(c.ended(), ["start", "term", "start", "end", "start", "end"]);
}

#[test]
fn a_failure_ends_quietly() {
    let c = card("fail");
    c.flag("fail");
    let live = c.live(Duration::ZERO);
    live.start(vec![c.job.clone()]);
    until("ends", || !live.busy());
    assert_eq!(c.ended(), ["start"]);
    // a program that cannot be run at all
    let live = Live::new(c.root.join("roms/pets/a.b"), c.root.to_path_buf(), Duration::ZERO);
    live.start(vec![c.job.clone()]);
    until("gives up", || !live.busy());
}
