//! `lume-ctl watch`: one inotify descriptor on the service folders, their parent (a service
//! that starts or stops makes or removes its folder) and the folder of the live events file.
//! The process sleeps in `poll` until the kernel says something changed: no loop that looks
//! again and again, and nothing left behind when it ends.

use std::collections::BTreeSet;
use std::ffi::CString;
use std::fs::File;
use std::io::{self, Read, Seek, SeekFrom};
use std::os::fd::{AsRawFd, FromRawFd, OwnedFd};
use std::os::unix::ffi::OsStrExt;
use std::path::{Path, PathBuf};

/// Something to print.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Change {
    /// the state of the view of this index may have changed: print its block again
    View(usize),
    /// a new line of the events
    Event(String),
}

/// What makes a view change: its whole folder, or one file (whose folder is watched).
struct Target {
    view: usize,
    path: PathBuf,
    whole: bool,
}

/// The events file, read from where the last read stopped.
struct Tail {
    path: PathBuf,
    offset: u64,
    partial: Vec<u8>,
}

/// The longest piece of an events line kept while its end has not come.
const MAX_PARTIAL: usize = 64 * 1024;

impl Tail {
    fn read(&mut self, mask: u32) -> Vec<String> {
        // lume-logd moved the file to the card: the next event makes it again
        if mask & (libc::IN_MOVED_FROM | libc::IN_DELETE) != 0 {
            self.offset = 0;
            self.partial.clear();
            return Vec::new();
        }
        if mask & (libc::IN_CREATE | libc::IN_MOVED_TO) != 0 {
            self.offset = 0;
            self.partial.clear();
        }
        let Ok(mut f) = File::open(&self.path) else { return Vec::new() };
        let len = f.metadata().map(|m| m.len()).unwrap_or(0);
        if len < self.offset {
            self.offset = 0;
            self.partial.clear();
        }
        let mut buf = Vec::new();
        if f.seek(SeekFrom::Start(self.offset)).is_err() || f.read_to_end(&mut buf).is_err() {
            return Vec::new();
        }
        self.offset += buf.len() as u64;
        self.partial.extend_from_slice(&buf);
        let mut lines = Vec::new();
        while let Some(i) = self.partial.iter().position(|b| *b == b'\n') {
            let line: Vec<u8> = self.partial.drain(..=i).collect();
            lines.push(String::from_utf8_lossy(&line[..line.len() - 1]).into_owned());
        }
        if self.partial.len() > MAX_PARTIAL {
            self.partial.clear();
        }
        lines
    }
}

const MASK: u32 = libc::IN_CREATE
    | libc::IN_DELETE
    | libc::IN_MOVED_TO
    | libc::IN_MOVED_FROM
    | libc::IN_CLOSE_WRITE
    | libc::IN_MODIFY
    | libc::IN_DELETE_SELF
    | libc::IN_ONLYDIR;

pub struct Watcher {
    fd: OwnedFd,
    /// watch descriptor -> folder
    wds: Vec<(i32, PathBuf)>,
    targets: Vec<Target>,
    /// the folders to watch, also when they appear later
    folders: Vec<PathBuf>,
    tail: Option<Tail>,
}

impl Watcher {
    /// `views`: (index, folder, file of the view if it is one file); `events`: the live events
    /// file, followed from its end.
    pub fn new(views: &[(usize, PathBuf, Option<PathBuf>)], events: Option<PathBuf>) -> io::Result<Watcher> {
        // SAFETY: inotify_init1 takes only flags and returns a new descriptor or -1
        let raw = unsafe { libc::inotify_init1(libc::IN_CLOEXEC) };
        if raw < 0 {
            return Err(io::Error::last_os_error());
        }
        // SAFETY: raw is a descriptor this process just opened and owns alone
        let fd = unsafe { OwnedFd::from_raw_fd(raw) };
        let mut targets = Vec::new();
        for (view, dir, file) in views {
            targets.push(Target { view: *view, path: dir.clone(), whole: true });
            if let Some(f) = file {
                targets.push(Target { view: *view, path: f.clone(), whole: false });
            }
        }
        let mut folders: Vec<PathBuf> = Vec::new();
        for t in &targets {
            if t.whole {
                folders.push(t.path.clone());
            }
            folders.extend(t.path.parent().map(Path::to_path_buf));
        }
        let tail = events.map(|path| {
            if let Some(dir) = path.parent() {
                folders.push(dir.to_path_buf());
                folders.extend(dir.parent().map(Path::to_path_buf));
            }
            let offset = std::fs::metadata(&path).map(|m| m.len()).unwrap_or(0);
            Tail { path, offset, partial: Vec::new() }
        });
        folders.sort();
        folders.dedup();
        let mut w = Watcher { fd, wds: Vec::new(), targets, folders, tail };
        for f in w.folders.clone() {
            w.add(&f);
        }
        Ok(w)
    }

    /// Watches `dir` if it is there (a missing one is watched when its parent sees it come).
    fn add(&mut self, dir: &Path) {
        if self.wds.iter().any(|(_, d)| d == dir) {
            return;
        }
        let Ok(c) = CString::new(dir.as_os_str().as_bytes()) else { return };
        // SAFETY: a valid descriptor and a NUL-terminated path
        let wd = unsafe { libc::inotify_add_watch(self.fd.as_raw_fd(), c.as_ptr(), MASK) };
        if wd >= 0 {
            self.wds.retain(|(w, _)| *w != wd);
            self.wds.push((wd, dir.to_path_buf()));
        }
    }

    /// Waits up to `timeout_ms` (-1: until something happens) and returns what changed; empty
    /// when the time ran out or a signal came.
    pub fn next(&mut self, timeout_ms: i32) -> io::Result<Vec<Change>> {
        let mut pfd = libc::pollfd { fd: self.fd.as_raw_fd(), events: libc::POLLIN, revents: 0 };
        // SAFETY: one pollfd that lives through the call
        let n = unsafe { libc::poll(&mut pfd, 1, timeout_ms) };
        if n < 0 {
            let e = io::Error::last_os_error();
            return if e.kind() == io::ErrorKind::Interrupted { Ok(Vec::new()) } else { Err(e) };
        }
        if n == 0 {
            return Ok(Vec::new());
        }
        let mut buf = vec![0u8; 16 * 1024];
        // SAFETY: the buffer is writable for its whole length
        let got = unsafe { libc::read(self.fd.as_raw_fd(), buf.as_mut_ptr().cast(), buf.len()) };
        if got < 0 {
            let e = io::Error::last_os_error();
            return if matches!(e.kind(), io::ErrorKind::Interrupted | io::ErrorKind::WouldBlock) { Ok(Vec::new()) } else { Err(e) };
        }
        let buf = &buf[..got as usize];
        let mut lines = Vec::new();
        let mut views = BTreeSet::new();
        let mut off = 0;
        // struct inotify_event: wd, mask, cookie, len, then len bytes of name (NUL padded)
        while off + 16 <= buf.len() {
            let word = |i: usize| <[u8; 4]>::try_from(&buf[off + i..off + i + 4]).unwrap();
            let wd = i32::from_ne_bytes(word(0));
            let mask = u32::from_ne_bytes(word(4));
            let len = u32::from_ne_bytes(word(12)) as usize;
            let raw_name = &buf[(off + 16).min(buf.len())..(off + 16 + len).min(buf.len())];
            off += 16 + len;
            let name = &raw_name[..raw_name.iter().position(|b| *b == 0).unwrap_or(raw_name.len())];
            self.event(wd, mask, name, &mut lines, &mut views);
        }
        let mut out: Vec<Change> = lines.into_iter().map(Change::Event).collect();
        out.extend(views.into_iter().map(Change::View));
        Ok(out)
    }

    fn event(&mut self, wd: i32, mask: u32, name: &[u8], lines: &mut Vec<String>, views: &mut BTreeSet<usize>) {
        if mask & libc::IN_IGNORED != 0 {
            self.wds.retain(|(w, _)| *w != wd);
            return;
        }
        let Some(dir) = self.wds.iter().find(|(w, _)| *w == wd).map(|(_, d)| d.clone()) else { return };
        // hidden temporaries of an atomic write: the rename that follows is what counts
        if name.first() == Some(&b'.') {
            return;
        }
        let full = if name.is_empty() { dir.clone() } else { dir.join(std::ffi::OsStr::from_bytes(name)) };
        if let Some(t) = self.tail.as_mut().filter(|t| t.path == full) {
            lines.extend(t.read(mask));
            return;
        }
        // a write in place shows at its close; IN_MODIFY is only for the events file
        if mask & !(libc::IN_MODIFY | libc::IN_ISDIR) == 0 {
            return;
        }
        if mask & (libc::IN_CREATE | libc::IN_MOVED_TO) != 0 && self.folders.contains(&full) {
            self.add(&full);
        }
        for t in &self.targets {
            let hit = if t.whole { dir == t.path || full == t.path } else { full == t.path };
            if hit {
                views.insert(t.view);
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use lume_core::testdir::TestDir;
    use std::time::{Duration, Instant};

    /// Every change within `within`, at most until `want` of them came.
    fn collect(w: &mut Watcher, want: usize, within: Duration) -> Vec<Change> {
        let end = Instant::now() + within;
        let mut got = Vec::new();
        while got.len() < want {
            let left = end.saturating_duration_since(Instant::now());
            if left.is_zero() {
                break;
            }
            for c in w.next(left.as_millis() as i32).unwrap() {
                if !got.contains(&c) {
                    got.push(c);
                }
            }
        }
        got
    }

    #[test]
    fn folders_files_and_events_are_followed() {
        let d = TestDir::create("lume-ctl-watch");
        std::fs::create_dir_all(d.join("logs")).unwrap();
        std::fs::write(d.join("logs/events.pending"), "old line\n").unwrap();
        let views = vec![(0, d.join("power"), Some(d.join("power.state"))), (1, d.join("bt"), None)];
        let mut w = Watcher::new(&views, Some(d.join("logs/events.pending"))).unwrap();
        let second = Duration::from_secs(1);
        assert_eq!(w.next(50).unwrap(), [], "nothing happened yet");
        // a state replaced by a rename (the hidden temporary is skipped)
        std::fs::write(d.join(".power.state.tmp"), "scenario menu\n").unwrap();
        std::fs::rename(d.join(".power.state.tmp"), d.join("power.state")).unwrap();
        assert_eq!(collect(&mut w, 1, second), [Change::View(0)]);
        // a service that starts makes its folder; its files are then followed too
        std::fs::create_dir(d.join("bt")).unwrap();
        assert_eq!(collect(&mut w, 1, second), [Change::View(1)]);
        std::fs::write(d.join("bt/job"), "id 9\n").unwrap();
        assert_eq!(collect(&mut w, 1, second), [Change::View(1)]);
        // new events from where the file was; a line without its end waits for it
        let mut f = std::fs::OpenOptions::new().append(true).open(d.join("logs/events.pending")).unwrap();
        std::io::Write::write_all(&mut f, b"a OK one\nb OK tw").unwrap();
        assert_eq!(collect(&mut w, 1, second), [Change::Event("a OK one".into())]);
        std::io::Write::write_all(&mut f, b"o\n").unwrap();
        assert_eq!(collect(&mut w, 1, second), [Change::Event("b OK two".into())]);
        drop(f);
        // lume-logd moves the file to the card; the next event starts a new one
        std::fs::rename(d.join("logs/events.pending"), d.join("logs/events.pending.flush.1")).unwrap();
        std::fs::write(d.join("logs/events.pending"), "c FAIL three\n").unwrap();
        assert_eq!(collect(&mut w, 1, second), [Change::Event("c FAIL three".into())]);
        // the service stops
        std::fs::remove_dir_all(d.join("bt")).unwrap();
        assert!(collect(&mut w, 1, second).contains(&Change::View(1)));
        // another file of the parent folder is no change of any view
        std::fs::write(d.join("other"), "x").unwrap();
        assert_eq!(collect(&mut w, 1, Duration::from_millis(200)), []);
    }
}
