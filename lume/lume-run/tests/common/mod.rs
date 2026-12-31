//! The harness of lume-run's tests: a fake interface that plays `step-<n>` files, the folders
//! and environment of one lume-run, a cgroup of the test's own when it may make one, and the
//! small waits and fakes every test file shares (lume-input's socket, launch files).

#![allow(dead_code)]

use std::fs;
use std::os::fd::{AsRawFd, FromRawFd, OwnedFd};
use std::os::unix::ffi::OsStrExt;
use std::os::unix::fs::PermissionsExt;
use std::path::{Path, PathBuf};
use std::process::{Child, Command, Stdio};
use std::time::{Duration, Instant};

pub const FAKE_UI: &str = r#"#!/bin/sh
n=$(cat "$FAKE/n" 2>/dev/null || echo 0)
n=$((n + 1))
echo "$n" > "$FAKE/n"
f="$FAKE/step-$n"
[ -f "$f" ] || exit 99
code=$(head -n 1 "$f")
case "$code" in 64|65) tail -n +2 "$f" > "$XDG_RUNTIME_DIR/lume/launch" ;; esac
exit "$code"
"#;

pub struct Env {
    pub dir: PathBuf,
    pub cgroup: Option<PathBuf>,
    /// removes `dir` after `Drop for Env` has stopped what runs in it
    _guard: lume_core::testdir::TestDir,
}

pub fn setup(name: &str, cgroup: bool) -> Env {
    let guard = lume_core::testdir::TestDir::new(&format!("lume-run-{name}"));
    let dir = guard.to_path_buf();
    fs::create_dir_all(dir.join("xdg/lume")).unwrap();
    fs::create_dir_all(dir.join("run/logs")).unwrap();
    let ui = dir.join("ui");
    fs::write(&ui, FAKE_UI).unwrap();
    make_program(&ui);
    let cgroup = if cgroup { test_cgroup(name) } else { None };
    Env { dir, cgroup, _guard: guard }
}

/// A child of our own cgroup v2, if we may create it and it has cgroup.kill.
pub fn test_cgroup(name: &str) -> Option<PathBuf> {
    let own = fs::read_to_string("/proc/self/cgroup").ok()?;
    let rel = own.lines().find_map(|l| l.strip_prefix("0::"))?;
    let base = Path::new("/sys/fs/cgroup").join(rel.trim_start_matches('/')).join(format!("lume-test-{name}-{}", std::process::id()));
    let _ = fs::remove_dir(&base);
    fs::create_dir(&base).ok()?;
    if !base.join("cgroup.kill").exists() {
        let _ = fs::remove_dir(&base);
        return None;
    }
    Some(base)
}

/// Makes the script `path`, just written here, a program. The file that runs is written by another
/// process: a thread of these tests that forks at that moment would keep it open for writing in its
/// child, and the kernel refuses to run such a file ("Text file busy", an exit of 127).
pub fn make_program(path: &Path) {
    let text = path.with_extension("text");
    fs::rename(path, &text).unwrap();
    assert!(Command::new("cp").arg(&text).arg(path).status().unwrap().success());
    fs::set_permissions(path, fs::Permissions::from_mode(0o755)).unwrap();
}

impl Env {
    pub fn step(&self, n: u32, code: i32, launch: &str) {
        fs::write(self.dir.join(format!("step-{n}")), format!("{code}\n{launch}")).unwrap();
    }

    pub fn spawn(&self, extra: &[(&str, String)]) -> Child {
        let mut c = Command::new(env!("CARGO_BIN_EXE_lume-run"));
        c.env("FAKE", &self.dir)
            .env("XDG_RUNTIME_DIR", self.dir.join("xdg"))
            .env("LUME_UI", self.dir.join("ui"))
            .env("LUME_INDEX", "/bin/true")
            .env("LUME_RUN", self.dir.join("run"))
            .env("LUME_INPUT_SOCK", self.dir.join("input.sock"))
            .env("LUME_CGROUP", self.cgroup.clone().unwrap_or_else(|| self.dir.join("no-cgroup")))
            .stdin(Stdio::null());
        for (k, v) in extra {
            c.env(k, v);
        }
        c.spawn().unwrap()
    }

    pub fn events(&self) -> String {
        fs::read_to_string(self.dir.join("run/logs/events.pending")).unwrap_or_default()
    }

    pub fn ui_runs(&self) -> u32 {
        fs::read_to_string(self.dir.join("n")).unwrap().trim().parse().unwrap()
    }
}

impl Drop for Env {
    fn drop(&mut self) {
        if let Some(c) = &self.cgroup {
            let _ = fs::write(c.join("cgroup.kill"), "1");
            std::thread::sleep(Duration::from_millis(50));
            if let Ok(entries) = fs::read_dir(c) {
                for e in entries.flatten() {
                    if e.path().is_dir() {
                        let _ = fs::remove_dir(e.path());
                    }
                }
            }
            let _ = fs::remove_dir(c);
        }
    }
}

pub fn wait(child: &mut Child, limit: Duration) -> i32 {
    let end = Instant::now() + limit;
    loop {
        if let Some(s) = child.try_wait().unwrap() {
            return s.code().unwrap_or(-1);
        }
        if Instant::now() > end {
            let _ = child.kill();
            panic!("lume-run did not end in {limit:?}");
        }
        std::thread::sleep(Duration::from_millis(20));
    }
}

pub fn launch(system: &str, quit: &str, timeout: u32, argv: &[&str]) -> String {
    let mut s = format!("kind=game\nsystem={system}\nrunner=fake\ncore=fakecore\nquit={quit}\ntimeout={timeout}\npath=Secret Name.bin\n");
    for a in argv {
        s.push_str(&format!("arg={a}\n"));
    }
    s
}

pub fn alive(pid: i32) -> bool {
    // a zombie waiting for its reaper is dead for us
    match fs::read_to_string(format!("/proc/{pid}/stat")) {
        Ok(stat) => !stat.rsplit(')').next().unwrap_or("").trim_start().starts_with('Z'),
        Err(_) => false,
    }
}

pub fn read_pid(path: &Path, limit: Duration) -> i32 {
    let end = Instant::now() + limit;
    loop {
        if let Some(p) = fs::read_to_string(path).ok().and_then(|t| t.trim().parse().ok()) {
            return p;
        }
        // what lume-run said tells why the game did not open
        assert!(Instant::now() < end, "no pid in {}\n{}", path.display(), fs::read_to_string(path.with_file_name("stderr")).unwrap_or_default());
        std::thread::sleep(Duration::from_millis(20));
    }
}

/// A SOCK_SEQPACKET listener standing in for lume-input.
pub fn listen(path: &Path) -> OwnedFd {
    unsafe {
        let fd = libc::socket(libc::AF_UNIX, libc::SOCK_SEQPACKET, 0);
        assert!(fd >= 0);
        let mut addr: libc::sockaddr_un = std::mem::zeroed();
        addr.sun_family = libc::AF_UNIX as libc::sa_family_t;
        for (i, b) in path.as_os_str().as_bytes().iter().enumerate() {
            addr.sun_path[i] = *b as libc::c_char;
        }
        let len = std::mem::size_of::<libc::sa_family_t>() + path.as_os_str().len() + 1;
        assert_eq!(libc::bind(fd, &addr as *const _ as *const libc::sockaddr, len as libc::socklen_t), 0);
        assert_eq!(libc::listen(fd, 4), 0);
        OwnedFd::from_raw_fd(fd)
    }
}

pub fn accept_and_quit(listener: &OwnedFd) {
    unsafe {
        let c = libc::accept(listener.as_raw_fd(), std::ptr::null_mut(), std::ptr::null_mut());
        assert!(c >= 0);
        assert_eq!(libc::send(c, b"quit".as_ptr().cast(), 4, 0), 4);
        // kept open: lume-run closes its side when the game ends
        std::mem::forget(OwnedFd::from_raw_fd(c));
    }
}

/// Card 2 as lume-card leaves it in use (docs/SERVICOS.md, 9.3): its root, the lock of a game and
/// `slot2 ready`. The variables lume-run finds both cards by.
pub fn card2(e: &Env) -> Vec<(&'static str, String)> {
    fs::create_dir_all(e.dir.join("storage2")).unwrap();
    fs::create_dir_all(e.dir.join("run/card/use")).unwrap();
    fs::write(e.dir.join("run/card/use/game"), "").unwrap();
    slot2(e, "slot2 ready");
    let at = |d: &str| e.dir.join(d).display().to_string();
    // the card in the kernel: its mount and its block device
    fs::create_dir_all(e.dir.join("blocks/179:98")).unwrap();
    fs::write(e.dir.join("mountinfo"), format!("41 1 179:98 / {} rw - exfat /dev/mmcblk1p1 rw\n", at("storage2"))).unwrap();
    vec![("LUME_MOUNTINFO", at("mountinfo")), ("LUME_SYS_DEV_BLOCK", at("blocks")), ("LUME_STORAGE", at("storage")), ("LUME_STORAGE2", at("storage2")), ("LUME_RA_CFG", at("ra.cfg"))]
}

/// lume-card publishes its state, with `line` (the test is the service that lives).
pub fn slot2(e: &Env, line: &str) {
    slot2_of(e, line, std::process::id());
}

/// The same from the service `pid`.
pub fn slot2_of(e: &Env, line: &str, pid: u32) {
    let d = e.dir.join("run/card");
    fs::write(d.join("state.tmp"), format!("version 1\n{line}\npid {pid}\n")).unwrap();
    fs::rename(d.join("state.tmp"), d.join("state")).unwrap();
}

/// The image's catalog in the repository, for LUME_CATALOG.
pub fn repo_catalog() -> String {
    lume_core::testdir::repo_catalog().display().to_string()
}
