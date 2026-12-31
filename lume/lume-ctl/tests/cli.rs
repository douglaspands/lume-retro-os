//! lume-ctl as the user runs it, on fake `/run/lume` trees (LUME_RUN, LUME_SLEEP_DIR): every
//! service's block, a stopped service, an unknown state version, requests to a service that is
//! not running and to one that is, and `watch` printing a change within a second.

use std::fs;
use std::io::{BufRead, BufReader, Read};
use std::os::unix::fs::OpenOptionsExt;
use std::path::{Path, PathBuf};
use std::process::{Child, Command, Output, Stdio};
use std::sync::mpsc;
use std::time::{Duration, Instant};

use lume_core::link::{LinkState, Phase, Request};
use lume_core::testdir::TestDir;

const SECOND: Duration = Duration::from_secs(1);

fn tree(name: &str) -> TestDir {
    let d = TestDir::create(&format!("lume-ctl-{name}"));
    fs::create_dir_all(d.join("run/logs")).unwrap();
    d
}

fn command(root: &Path, args: &[&str]) -> Command {
    let mut c = Command::new(env!("CARGO_BIN_EXE_lume-ctl"));
    c.args(args).env("LUME_RUN", root.join("run")).env("LUME_SLEEP_DIR", root.join("run/sleep")).env("TZ", "UTC");
    c
}

fn ctl(root: &Path, args: &[&str]) -> Output {
    command(root, args).output().unwrap()
}

fn text(b: &[u8]) -> String {
    String::from_utf8_lossy(b).into_owned()
}

fn mkfifo(p: &Path) {
    fs::create_dir_all(p.parent().unwrap()).unwrap();
    let c = std::ffi::CString::new(p.to_str().unwrap()).unwrap();
    assert_eq!(unsafe { libc::mkfifo(c.as_ptr(), 0o620) }, 0);
}

/// The reading end of a FIFO, opened without waiting for a writer.
fn reader(p: &Path) -> fs::File {
    fs::OpenOptions::new().read(true).custom_flags(libc::O_NONBLOCK).open(p).unwrap()
}

fn drain(f: &mut fs::File) -> String {
    let mut s = String::new();
    let _ = f.read_to_string(&mut s);
    s
}

fn write(p: &Path, content: &str) {
    fs::create_dir_all(p.parent().unwrap()).unwrap();
    fs::write(p, content).unwrap();
}

/// A pid that no process has any more.
fn dead_pid() -> u32 {
    let mut c = Command::new("/bin/true").spawn().unwrap();
    let pid = c.id();
    c.wait().unwrap();
    pid
}

#[test]
fn status_prints_one_block_per_service_in_well_under_a_second() {
    let d = tree("status");
    let run = d.join("run");
    // lume-power and lume-sleep follow the contract (lume-integration 3.2): their `state`, as
    // the services write it; lume-sleep's other files are not its state
    write(&run.join("power/state"), &format!("version 1\npid {}\nconsole ga36\nscenario menu\ncurrent default\n", std::process::id()));
    write(&run.join("sleep/state"), "version 1\nphase resuming\nseq 3\n");
    write(&run.join("sleep/phase"), "resume 3\n");
    fs::create_dir_all(run.join("link")).unwrap();
    LinkState::new(Phase::Search).write(&run.join("link/state")).unwrap();
    // Bluetooth and Wi-Fi follow the contract (lume-integration 3.3): one state each, with the
    // answers of the requests among its lines; a password is never one of them
    let me = std::process::id();
    write(&run.join("bt/state"), &format!("version 1\npid {me}\npower on\njob.id 9\njob.what scan\njob.state done\nreply 5 ok\ndata 5 job 9\n"));
    write(&run.join("net/state"), &format!("version 1\npid {me}\nradio on\ndevice wlan0\nwps fail timeout\nreply 7 fail auth\n"));
    write(&run.join("card/state"), &format!("version 1\ncard2 ok 63887458304\npid {}\n", std::process::id()));
    // a state of a version this build does not know
    write(&run.join("clock/state"), "version 9\nphase awake\n");
    let t = Instant::now();
    let out = ctl(&d, &["status"]);
    assert!(t.elapsed() < SECOND, "{:?}", t.elapsed());
    assert!(out.status.success());
    let s = text(&out.stdout);
    assert_eq!(
        s,
        format!(
            "power: running\n  version 1\n  pid {me}\n  console ga36\n  scenario menu\n  current default\n\
             sleep: running\n  version 1\n  phase resuming\n  seq 3\n\
             link: running\n  me 0\n  phase search\n  pid {me}\n\
             bt: running\n  version 1\n  pid {me}\n  power on\n  job.id 9\n  job.what scan\n  job.state done\n  reply 5 ok\n  data 5 job 9\n\
             net: running\n  version 1\n  pid {me}\n  radio on\n  device wlan0\n  wps fail timeout\n  reply 7 fail auth\n\
             card: running\n  version 1\n  card2 ok 63887458304\n  pid {me}\n\
             clock: unavailable (unknown state version 9)\n\
             ui: not running\n\
             audio: not running\n\
             progress: not running\n"
        )
    );
    // the unknown version is logged once, never the state's text
    let err = text(&out.stderr);
    assert_eq!(err, "lume-ctl: clock state version 9 unknown (this side knows 1): service treated as unavailable\n");
    // one service, or a few
    let out = ctl(&d, &["status", "card", "power"]);
    assert_eq!(
        text(&out.stdout),
        format!("card: running\n  version 1\n  card2 ok 63887458304\n  pid {}\npower: running\n  version 1\n  pid {}\n  console ga36\n  scenario menu\n  current default\n", std::process::id(), std::process::id())
    );
}

#[test]
fn a_stopped_service_and_one_left_by_a_dead_process_are_not_running() {
    let d = tree("stopped");
    let run = d.join("run");
    // nothing at all: every service is down
    let out = ctl(&d, &["status"]);
    let s = text(&out.stdout);
    for name in ["power", "sleep", "link", "bt", "net", "card", "clock", "progress"] {
        assert!(s.contains(&format!("{name}: not running\n")), "{name}: {s}");
    }
    // a contract state and a link state whose writer died without removing them
    let dead = dead_pid();
    write(&run.join("card/state"), &format!("version 1\nphase trim\npid {dead}\n"));
    let mut st = LinkState::new(Phase::Search);
    st.pid = dead;
    fs::create_dir_all(run.join("link")).unwrap();
    st.write(&run.join("link/state")).unwrap();
    let out = ctl(&d, &["status", "card", "link"]);
    assert_eq!(text(&out.stdout), "card: not running\nlink: not running\n");
    assert_eq!(text(&out.stderr), "");
    // the same for lume-power and lume-sleep (a crash leaves the `state`; the FIFO is gone)
    write(&run.join("power/state"), &format!("version 1\npid {dead}\nconsole ga36\nscenario menu\n"));
    write(&run.join("sleep/state"), &format!("version 1\nphase awake\npid {dead}\n"));
    let out = ctl(&d, &["status", "power", "sleep"]);
    assert_eq!(text(&out.stdout), "power: not running\nsleep: not running\n");
    // the file of a lume-power from before the contract (no version) is not read as a state
    write(&run.join("power/state"), "console ga36\nscenario menu\n");
    let out = ctl(&d, &["status", "power"]);
    assert_eq!(text(&out.stdout), "power: unavailable (malformed state: version)\n");
    // a link state of another version is not read
    write(&run.join("link/state"), "{\"v\":2,\"phase\":\"search\",\"pid\":1}\n");
    let out = ctl(&d, &["status", "link"]);
    assert_eq!(text(&out.stdout), "link: unavailable (state not readable by this build: another version, or out of the format)\n");
    // a contract state of a living writer reads, with its version
    write(&run.join("card/state"), &format!("version 1\nphase trim\npid {}\nnote\n", std::process::id()));
    let out = ctl(&d, &["card"]);
    assert_eq!(
        text(&out.stdout),
        format!(
            "card: running\n  version 1\n  phase trim\n  pid {}\n  note\nrequests: trim | plan-expand | eject-card2 | mount-card2 | check-card2 (build-card2 and format-card2 erase the card in slot 2: from the launcher only)\n",
            std::process::id()
        )
    );
}

#[test]
fn a_request_to_a_service_that_is_not_running_returns_at_once() {
    let d = tree("down");
    let run = d.join("run");
    let not_running = |args: &[&str]| {
        let t = Instant::now();
        let out = ctl(&d, args);
        assert!(t.elapsed() < SECOND, "{args:?}: {:?}", t.elapsed());
        assert_eq!(out.status.code(), Some(3), "{args:?}");
        assert_eq!(text(&out.stderr), format!("{}: service not running\n", args[0]), "{args:?}");
        assert_eq!(text(&out.stdout), "");
    };
    for args in [
        &["power", "reload"][..],
        &["sleep", "suspend"],
        &["link", "cancel", "invite=7"],
        &["bt", "status"],
        &["net", "scan"],
        &["card", "trim"],
        &["clock", "set", "1766340000"],
    ] {
        not_running(args);
    }
    // the client never makes the folder of a service that is not there
    assert!(!run.join("card").exists() && !run.join("sleep").exists());
    // FIFOs left by services that stopped: nobody reads them
    mkfifo(&run.join("power/cmd"));
    mkfifo(&run.join("link/cmd"));
    mkfifo(&run.join("clock/cmd"));
    not_running(&["power", "reload"]);
    not_running(&["link", "cancel", "invite=7"]);
    not_running(&["clock", "set", "5"]);
}

#[test]
fn a_request_reaches_the_service_and_says_where_to_look() {
    let d = tree("up");
    let run = d.join("run");
    // power: the contract `cmd` of lume-power, through its client
    mkfifo(&run.join("power/cmd"));
    let mut power = reader(&run.join("power/cmd"));
    let out = ctl(&d, &["power", "reload"]);
    assert!(out.status.success(), "{}", text(&out.stderr));
    assert_eq!(
        text(&out.stdout),
        "power: request sent; its outcome shows in `lume-ctl status power`, `lume-ctl watch power` and the events log\n"
    );
    assert!(ctl(&d, &["power", "game", "snes", "snes9x"]).status.success());
    assert!(ctl(&d, &["power", "match", "on"]).status.success());
    assert_eq!(drain(&mut power), "reload\ngame snes snes9x\nmatch on\n");
    // link: one JSON request, checked by the client
    mkfifo(&run.join("link/cmd"));
    let mut link = reader(&run.join("link/cmd"));
    assert!(ctl(&d, &["link", "cancel", "invite=7"]).status.success());
    let got = drain(&mut link);
    assert_eq!(Request::decode(got.as_bytes()).unwrap(), Request::Cancel { invite: 7 });
    // the request file of lume-sleep
    fs::create_dir_all(run.join("sleep")).unwrap();
    assert!(ctl(&d, &["sleep", "suspend"]).status.success());
    assert!(run.join("sleep/suspend").is_file());
    // lume-card and lume-clock follow the contract: the request goes to the `cmd` FIFO as one line
    mkfifo(&run.join("card/cmd"));
    let mut card = reader(&run.join("card/cmd"));
    assert!(ctl(&d, &["card", "trim"]).status.success());
    assert!(ctl(&d, &["card", "plan-expand"]).status.success());
    assert_eq!(drain(&mut card), "trim\nplan-expand\n");
    mkfifo(&run.join("clock/cmd"));
    let mut cmd = reader(&run.join("clock/cmd"));
    assert!(ctl(&d, &["clock", "set", "1766340000"]).status.success());
    assert_eq!(drain(&mut cmd), "set 1766340000\n");
    // the service is the one that says no to a word that is no epoch
    assert!(ctl(&d, &["clock", "set", "soon"]).status.success());
    assert_eq!(drain(&mut cmd), "set soon\n");
    // Bluetooth and Wi-Fi: the same, one line each; their answer to a request without an id is
    // `reply 0` in the state (the helpers write it, tests/net/test_btd.sh)
    mkfifo(&run.join("bt/cmd"));
    let mut bt = reader(&run.join("bt/cmd"));
    let out = ctl(&d, &["bt", "pair", "mac=AA:BB:CC:DD:EE:FF"]);
    assert!(out.status.success(), "{}", text(&out.stderr));
    assert_eq!(
        text(&out.stdout),
        "bt: request sent; its outcome shows in `lume-ctl status bt`, `lume-ctl watch bt` and the events log\n"
    );
    mkfifo(&run.join("net/cmd"));
    let mut net = reader(&run.join("net/cmd"));
    assert!(ctl(&d, &["net", "scan"]).status.success());
    assert_eq!(drain(&mut bt), "pair mac=AA:BB:CC:DD:EE:FF\n");
    assert_eq!(drain(&mut net), "scan\n");
}

#[test]
fn what_is_not_a_request_is_refused_before_anything_is_sent() {
    let d = tree("usage");
    let run = d.join("run");
    // lume-power has its contract `cmd`: its client still checks the request before it
    mkfifo(&run.join("power/cmd"));
    let mut power = reader(&run.join("power/cmd"));
    for args in [
        &[][..],
        &["bogus"],
        &["status", "bogus"],
        &["power", "bogus"],
        &["power", "game", "snes"],
        &["power", "game", "snes", "snes9x", "not-a-key"],
        &["link", "cancel", "invite"],
        &["link", "bogus"],
        &["progress", "clear"],
    ] {
        let out = ctl(&d, args);
        assert_eq!(out.status.code(), Some(2), "{args:?}");
        assert!(!text(&out.stderr).is_empty(), "{args:?}");
    }
    assert_eq!(drain(&mut power), "");
    let out = ctl(&d, &["list"]);
    assert!(out.status.success());
    for name in ["power", "sleep", "link", "bt", "net", "card", "clock", "progress"] {
        assert!(text(&out.stdout).lines().any(|l| l.starts_with(name)), "{name}");
    }
    let out = ctl(&d, &["progress"]);
    assert_eq!(text(&out.stdout), "progress: not running\nrequests: none\n");
}

/// Lines of the child's stdout as they come.
fn lines_of(child: &mut Child) -> mpsc::Receiver<String> {
    let (tx, rx) = mpsc::channel();
    let out = child.stdout.take().unwrap();
    std::thread::spawn(move || {
        for l in BufReader::new(out).lines().map_while(Result::ok) {
            if tx.send(l).is_err() {
                break;
            }
        }
    });
    rx
}

/// Waits up to `within` for a line that `ok` accepts.
fn expect(rx: &mpsc::Receiver<String>, within: Duration, what: &str, ok: impl Fn(&str) -> bool) {
    let end = Instant::now() + within;
    let mut seen = Vec::new();
    while let Some(left) = end.checked_duration_since(Instant::now()) {
        match rx.recv_timeout(left) {
            Ok(l) if ok(&l) => return,
            Ok(l) => seen.push(l),
            Err(_) => break,
        }
    }
    panic!("no {what} within {within:?}; saw {seen:?}");
}

struct Killed(Child);

impl Drop for Killed {
    fn drop(&mut self) {
        let _ = self.0.kill();
        let _ = self.0.wait();
    }
}

#[test]
fn watch_prints_a_change_and_an_event_within_a_second() {
    let d = tree("watch");
    let run: PathBuf = d.join("run");
    write(&run.join("logs/events.pending"), "2026-12-21T10:00:00 7 old OK before the watch\n");
    // lume-power's folder, made at its start before any state
    fs::create_dir(run.join("power")).unwrap();
    let mut child = Killed(command(&d, &["watch"]).stdout(Stdio::piped()).stderr(Stdio::null()).spawn().unwrap());
    let rx = lines_of(&mut child.0);
    expect(&rx, Duration::from_secs(5), "start", |l| l.starts_with("watching: power sleep link bt net card clock ui audio progress"));
    // a state replaced by its writer
    fs::write(run.join("power/.state.tmp"), "version 1\nconsole ga36\nscenario game\n").unwrap();
    fs::rename(run.join("power/.state.tmp"), run.join("power/state")).unwrap();
    expect(&rx, SECOND, "power block", |l| l.starts_with('[') && l.ends_with("] power: running"));
    expect(&rx, SECOND, "power line", |l| l == "  scenario game");
    // an event, and only the new one
    let mut f = fs::OpenOptions::new().append(true).open(run.join("logs/events.pending")).unwrap();
    std::io::Write::write_all(&mut f, b"2026-12-21T10:00:01 7 test OK hello\n").unwrap();
    expect(&rx, SECOND, "event", |l| l == "event 2026-12-21T10:00:01 7 test OK hello");
    // a service that starts and stops
    fs::create_dir(run.join("bt")).unwrap();
    expect(&rx, SECOND, "bt up", |l| l.ends_with("] bt: running"));
    fs::remove_dir(run.join("bt")).unwrap();
    expect(&rx, SECOND, "bt down", |l| l.ends_with("] bt: not running"));
}
