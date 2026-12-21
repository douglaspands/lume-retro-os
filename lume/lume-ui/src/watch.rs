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

/// The pictures of Fn+Y (launcher-adjustments 21.2): `changed` once at the start, then on each
/// file of `dir` that `wanted` names (written whole, renamed in, deleted). Unlike `files`, a
/// missing folder is not looked for every few seconds: `changed` runs once (no picture) and
/// the thread waits on inotify in the parent folder for the folder to be made (lume-menu makes
/// it on the first Fn+Y, a PC may copy it). No parent either: nothing more is watched.
pub fn folder(dir: &Path, wanted: impl Fn(&[u8]) -> bool, mut changed: impl FnMut()) {
    let mut told = false;
    loop {
        if !dir.is_dir() {
            if !std::mem::replace(&mut told, true) {
                changed();
            }
            let (Some(parent), Some(name)) = (dir.parent(), dir.file_name()) else { return };
            if !wait_for(parent, name.as_encoded_bytes(), dir) {
                return;
            }
            continue;
        }
        let fd = unsafe { libc::inotify_init1(libc::IN_CLOEXEC) };
        if fd < 0 {
            return;
        }
        let c = std::ffi::CString::new(dir.as_os_str().as_encoded_bytes()).unwrap();
        if unsafe { libc::inotify_add_watch(fd, c.as_ptr(), libc::IN_MOVED_TO | libc::IN_MOVED_FROM | libc::IN_CLOSE_WRITE | libc::IN_DELETE | libc::IN_DELETE_SELF | libc::IN_MOVE_SELF) } < 0 {
            unsafe { libc::close(fd) };
            return;
        }
        changed();
        let mut buf = [0u8; 4096];
        'read: loop {
            let n = unsafe { libc::read(fd, buf.as_mut_ptr().cast(), buf.len()) };
            if n <= 0 {
                break;
            }
            let mut at = 0usize;
            let mut hit = false;
            while at + 16 <= n as usize {
                let mask = u32::from_ne_bytes(buf[at + 4..at + 8].try_into().unwrap());
                let len = u32::from_ne_bytes(buf[at + 12..at + 16].try_into().unwrap()) as usize;
                let name = buf[at + 16..at + 16 + len].split(|b| *b == 0).next().unwrap_or(&[]);
                if mask & (libc::IN_DELETE_SELF | libc::IN_MOVE_SELF | libc::IN_IGNORED) != 0 {
                    break 'read;
                }
                hit |= wanted(name);
                at += 16 + len;
            }
            // one look per batch of events (a PC copying many pictures)
            if hit {
                changed();
            }
        }
        unsafe { libc::close(fd) };
        // the folder went away: say so once, then wait for it again
        told = false;
    }
}

/// Blocks until `name` appears in `parent` (made or renamed in) or `dir` already exists;
/// false when the parent cannot be watched.
fn wait_for(parent: &Path, name: &[u8], dir: &Path) -> bool {
    let fd = unsafe { libc::inotify_init1(libc::IN_CLOEXEC) };
    if fd < 0 {
        return false;
    }
    let Ok(c) = std::ffi::CString::new(parent.as_os_str().as_encoded_bytes()) else {
        unsafe { libc::close(fd) };
        return false;
    };
    if unsafe { libc::inotify_add_watch(fd, c.as_ptr(), libc::IN_CREATE | libc::IN_MOVED_TO | libc::IN_DELETE_SELF) } < 0 {
        unsafe { libc::close(fd) };
        return false;
    }
    let mut buf = [0u8; 4096];
    // made between the first look and the watch
    let mut found = dir.is_dir();
    while !found {
        let n = unsafe { libc::read(fd, buf.as_mut_ptr().cast(), buf.len()) };
        if n <= 0 {
            break;
        }
        let mut at = 0usize;
        while at + 16 <= n as usize {
            let mask = u32::from_ne_bytes(buf[at + 4..at + 8].try_into().unwrap());
            let len = u32::from_ne_bytes(buf[at + 12..at + 16].try_into().unwrap()) as usize;
            let got = buf[at + 16..at + 16 + len].split(|b| *b == 0).next().unwrap_or(&[]);
            if mask & libc::IN_DELETE_SELF != 0 {
                unsafe { libc::close(fd) };
                return false;
            }
            found |= got == name;
            at += 16 + len;
        }
    }
    unsafe { libc::close(fd) };
    found
}

#[cfg(test)]
mod tests {
    use std::sync::mpsc;
    use std::time::Duration;

    #[test]
    fn the_pictures_folder_is_waited_for_without_polling_then_watched() {
        let root = std::env::temp_dir().join(format!("lume-ui-watch-shots-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&root);
        std::fs::create_dir_all(&root).unwrap();
        let dir = root.join("screenshots");
        let (tx, rx) = mpsc::channel();
        let d = dir.clone();
        std::thread::spawn(move || super::folder(&d, |n| n.ends_with(b".png"), move || {
            let _ = tx.send(());
        }));
        // no folder: one call (no picture), then nothing until it is made
        rx.recv_timeout(Duration::from_secs(5)).expect("first look");
        assert!(rx.recv_timeout(Duration::from_millis(300)).is_err());
        std::fs::create_dir(&dir).unwrap();
        rx.recv_timeout(Duration::from_secs(5)).expect("the folder was made");
        std::fs::write(dir.join("a.txt"), b"x").unwrap();
        assert!(rx.recv_timeout(Duration::from_millis(300)).is_err(), "not a picture");
        std::fs::write(dir.join("a-261221-143502.snes.png"), b"x").unwrap();
        rx.recv_timeout(Duration::from_secs(5)).expect("a new picture");
        std::fs::remove_file(dir.join("a-261221-143502.snes.png")).unwrap();
        rx.recv_timeout(Duration::from_secs(5)).expect("a deleted picture");
        std::fs::remove_dir_all(&root).unwrap();
    }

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
