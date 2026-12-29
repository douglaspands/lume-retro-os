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
use std::sync::Arc;

use lume_core::cardreq::{self, Card2Seen};
use lume_core::catalog::Catalog;

use crate::library::{Card2Key, Card2Lists};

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

/// What the watch of card 2 tells: its lists, or what lume-card says of it (the notices and the
/// Card panel, second-card 3.2).
#[derive(Debug)]
pub enum Card2Change {
    Lists(Option<Arc<Card2Lists>>),
    Seen(Option<Card2Seen>),
}

/// Follows card 2 (second-card 2.3): `send` gets its lists each time they change, and None when it
/// is not in use any more; then the state of the slot each time the service writes it. `known` is
/// what the interface already has.
///
/// Two things are watched with inotify: the state of lume-card, in RAM, which tells that the card
/// came or left, and, only while it is ready, the folder of its index, where lume-index writes GEN.
/// The card is never polled, and a watch keeps no file of it open: it does not hold an eject, and
/// the kernel drops it with the file system.
pub fn card2(service: &Path, root: &Path, catalog: &Catalog, known: Option<Card2Key>, mut send: impl FnMut(Card2Change)) {
    let mut known = known;
    let mut said = None;
    let mut look = || {
        // the lists first: a notice of the arrival counts them
        let now = Card2Lists::key_now(service, root);
        if now != known {
            let lists = now.and_then(|_| Card2Lists::load(service, root, catalog)).map(Arc::new);
            let key = lists.as_ref().map(|l| l.key().clone());
            // (a card that left while it was read: nothing, as before it came)
            if key != known {
                known = key;
                send(Card2Change::Lists(lists));
            }
        }
        let seen = cardreq::read_card2_seen(service);
        if seen != said {
            said = seen.clone();
            send(Card2Change::Seen(seen));
        }
    };
    loop {
        if !service.is_dir() {
            look();
            // lume-card makes its folder when it starts, after the first frame
            let waited = match (service.parent(), service.file_name()) {
                (Some(p), Some(n)) if p.is_dir() => wait_for(p, n.as_encoded_bytes(), service),
                _ => false,
            };
            if !waited {
                std::thread::sleep(std::time::Duration::from_secs(5));
            }
            continue;
        }
        let fd = unsafe { libc::inotify_init1(libc::IN_CLOEXEC) };
        if fd < 0 {
            return;
        }
        let watch = |dir: &Path, mask: u32| -> i32 {
            match std::ffi::CString::new(dir.as_os_str().as_encoded_bytes()) {
                Ok(c) => unsafe { libc::inotify_add_watch(fd, c.as_ptr(), mask | libc::IN_ONLYDIR) },
                Err(_) => -1,
            }
        };
        let state = watch(service, libc::IN_MOVED_TO | libc::IN_CLOSE_WRITE | libc::IN_DELETE | libc::IN_DELETE_SELF);
        if state < 0 {
            unsafe { libc::close(fd) };
            return;
        }
        // The folder of the index, or the deepest one above it that is there: a card new to Lume
        // gets it with its first scan. Seen again after each event, as a folder may appear between
        // the look and the watch.
        let arm = || {
            if Card2Lists::key_now(service, root).is_none() {
                return;
            }
            let mask = libc::IN_MOVED_TO | libc::IN_CLOSE_WRITE | libc::IN_CREATE;
            let mut dir = root.to_path_buf();
            for next in ["system", "lume", "cache", "index"] {
                let below = dir.join(next);
                if !below.is_dir() {
                    watch(&dir, mask);
                    if !below.is_dir() {
                        return;
                    }
                }
                dir = below;
            }
            watch(&dir, mask);
        };
        arm();
        look();
        let mut buf = [0u8; 4096];
        'read: loop {
            let n = unsafe { libc::read(fd, buf.as_mut_ptr().cast(), buf.len()) };
            if n <= 0 {
                break;
            }
            let mut at = 0usize;
            let mut hit = false;
            while at + 16 <= n as usize {
                let wd = i32::from_ne_bytes(buf[at..at + 4].try_into().unwrap());
                let mask = u32::from_ne_bytes(buf[at + 4..at + 8].try_into().unwrap());
                let len = u32::from_ne_bytes(buf[at + 12..at + 16].try_into().unwrap()) as usize;
                let name = buf[at + 16..at + 16 + len].split(|b| *b == 0).next().unwrap_or(&[]);
                if wd == state && mask & (libc::IN_DELETE_SELF | libc::IN_IGNORED) != 0 {
                    break 'read;
                }
                hit |= mask & libc::IN_IGNORED != 0 || matches!(name, b"state" | b"GEN" | b"system" | b"lume" | b"cache" | b"index");
                at += 16 + len;
            }
            if hit {
                arm();
                look();
            }
        }
        unsafe { libc::close(fd) };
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
    fn card_2_is_followed_from_its_arrival_to_its_eject() {
        let root = lume_core::testdir::TestDir::create("lume-ui-watch-card2");
        let (service, card) = (root.join("run/card"), root.join("storage2"));
        std::fs::create_dir_all(root.join("run")).unwrap();
        std::fs::create_dir_all(&card).unwrap();
        let catalog = lume_core::catalog::Catalog::load(&lume_core::testdir::repo_catalog()).unwrap();
        let (tx, rx) = mpsc::channel();
        let (s, c, cat) = (service.clone(), card.clone(), catalog.clone());
        std::thread::spawn(move || super::card2(&s, &c, &cat, None, move |l| {
            if let super::Card2Change::Lists(l) = l {
                let _ = tx.send(l.map(|l| l.key().clone()));
            }
        }));
        let slot = |state: &str| {
            std::fs::create_dir_all(&service).unwrap();
            let text = format!("version 1\nslot2 {state}\nslot2-id 3f9c0a17be52d846 1\npid 1\n");
            lume_core::atomic::write(&service.join("state"), text.as_bytes()).unwrap();
        };
        let next = || rx.recv_timeout(Duration::from_secs(8));
        let quiet = || rx.recv_timeout(Duration::from_millis(300)).is_err();
        // no service: nothing is said; another state of the slot neither
        assert!(quiet());
        slot("mounting");
        assert!(quiet());
        // ready, never scanned
        slot("ready");
        let first = next().unwrap().expect("lists of card 2");
        // the scan makes the folders and writes the generation
        let gen = card.join("system/lume/cache/index/GEN");
        lume_core::atomic::write(&gen, b"1\n").unwrap();
        let second = next().unwrap().expect("scanned");
        assert_ne!(second, first);
        assert!(quiet());
        lume_core::atomic::write(&gen, b"2\n").unwrap();
        assert_ne!(next().unwrap().expect("scanned again"), second);
        // ejected, then back
        slot("ejecting");
        assert_eq!(next().unwrap(), None);
        slot("safe");
        assert!(quiet(), "said once");
        slot("ready");
        assert!(next().unwrap().is_some());
    }

    #[test]
    fn checks_once_when_the_watch_starts_then_on_each_new_gen() {
        let dir = lume_core::testdir::TestDir::create("lume-ui-watch");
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
