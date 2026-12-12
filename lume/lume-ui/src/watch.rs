//! Index watcher (lume-launcher D4): inotify on cache/index/ for the GEN file that
//! lume-index rewrites (temporary + rename) after a scan; `changed` runs on each new
//! generation. The folder may not exist yet on a new card: then it waits for it.
//!
//! `changed` also runs once as soon as the watch is in place: a scan that bumped GEN between
//! the interface's first load and the watch (lume-run touches the index right after a game,
//! while the interface starts) would otherwise go unseen, and the interface would keep the
//! replaced index files mapped. A mapped file that was deleted keeps the card from going
//! read-only while the console sleeps (game-experience-tuning 9.6). The caller checks GEN, so
//! the extra call is harmless.

use std::path::Path;

pub fn gen(dir: &Path, changed: impl FnMut()) {
    files(dir, |name| name == b"GEN", changed)
}

/// The same watch for any file of `dir` that `wanted` names (written whole, renamed in or
/// deleted): `changed` once when the watch is in place, then on each such event. The progress
/// files of the long tasks use it too (launcher-adjustments 5.3).
pub fn files(dir: &Path, wanted: impl Fn(&[u8]) -> bool, mut changed: impl FnMut()) {
    loop {
        if !dir.exists() {
            std::thread::sleep(std::time::Duration::from_secs(5));
            continue;
        }
        let fd = unsafe { libc::inotify_init1(libc::IN_CLOEXEC) };
        if fd < 0 {
            return;
        }
        let c = std::ffi::CString::new(dir.as_os_str().as_encoded_bytes()).unwrap();
        if unsafe { libc::inotify_add_watch(fd, c.as_ptr(), libc::IN_MOVED_TO | libc::IN_CLOSE_WRITE | libc::IN_DELETE | libc::IN_DELETE_SELF) } < 0 {
            unsafe { libc::close(fd) };
            return;
        }
        // a GEN written before the watch existed
        changed();
        let mut buf = [0u8; 4096];
        loop {
            let n = unsafe { libc::read(fd, buf.as_mut_ptr().cast(), buf.len()) };
            if n <= 0 {
                break;
            }
            let mut at = 0usize;
            let mut gone = false;
            while at + 16 <= n as usize {
                let mask = u32::from_ne_bytes(buf[at + 4..at + 8].try_into().unwrap());
                let len = u32::from_ne_bytes(buf[at + 12..at + 16].try_into().unwrap()) as usize;
                let name = &buf[at + 16..at + 16 + len];
                let name = name.split(|b| *b == 0).next().unwrap_or(&[]);
                if mask & libc::IN_DELETE_SELF != 0 {
                    gone = true;
                } else if wanted(name) {
                    changed();
                }
                at += 16 + len;
            }
            if gone {
                break;
            }
        }
        unsafe { libc::close(fd) };
    }
}

#[cfg(test)]
mod tests {
    use std::sync::mpsc;
    use std::time::Duration;

    #[test]
    fn checks_once_when_the_watch_starts_then_on_each_new_gen() {
        let dir = std::env::temp_dir().join(format!("lume-ui-watch-{}", std::process::id()));
        std::fs::create_dir_all(&dir).unwrap();
        let (tx, rx) = mpsc::channel();
        let d = dir.clone();
        std::thread::spawn(move || super::gen(&d, move || {
            let _ = tx.send(());
        }));
        // the first call comes without any write: a GEN bumped before the watch is not missed
        rx.recv_timeout(Duration::from_secs(5)).expect("initial check");
        std::fs::write(dir.join("GEN"), b"2\n").unwrap();
        rx.recv_timeout(Duration::from_secs(5)).expect("call on GEN");
        std::fs::remove_dir_all(&dir).ok();
    }
}
