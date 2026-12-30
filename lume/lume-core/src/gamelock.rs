//! The lock of a running game (`game-lock` of the runtime folder, emulator-code-tuning 7.10): the
//! background work that can wait (the game lists) stops while a game is open and goes on in the
//! launcher.
//!
//! lume-run holds it shared from before the game starts until its last process is gone. It is a
//! kernel lock (`flock`): when lume-run dies, however it dies, the lock is gone too, so nobody can
//! wait for a game that is not there. The one who waits sleeps in the kernel, with no polling.
//!
//! Without the file, or with any error, there is no game to wait for: the work runs as if this did
//! not exist.

use std::fs::File;
use std::io;
use std::os::fd::AsRawFd;
use std::path::{Path, PathBuf};
use std::time::{Duration, Instant};

use crate::paths::GAME_LOCK;

/// A waiter holds the lock for an instant, to see that it is free: the game tries again for this
/// long, then opens without the lock (it never waits for the background).
const TAKE_TRIES: u32 = 50;
const TAKE_EVERY: Duration = Duration::from_millis(2);

/// The lock of the game that runs, held until dropped. No process of the game inherits it (std
/// opens with O_CLOEXEC).
pub struct GameLock(#[allow(dead_code)] File);

impl GameLock {
    /// Takes the lock in `runtime`, making its file.
    pub fn take(runtime: &Path) -> io::Result<GameLock> {
        let f = File::options().create(true).truncate(false).write(true).open(GAME_LOCK.under(runtime))?;
        let mut tries = TAKE_TRIES;
        loop {
            match flock(&f, libc::LOCK_SH | libc::LOCK_NB) {
                Ok(()) => return Ok(GameLock(f)),
                Err(e) if e.kind() == io::ErrorKind::WouldBlock && tries > 0 => {
                    tries -= 1;
                    std::thread::sleep(TAKE_EVERY);
                }
                Err(e) => return Err(e),
            }
        }
    }
}

fn flock(f: &File, how: i32) -> io::Result<()> {
    if unsafe { libc::flock(f.as_raw_fd(), how) } == 0 {
        Ok(())
    } else {
        Err(io::Error::last_os_error())
    }
}

/// The side that waits: the file of the lock.
pub struct GameWait(PathBuf);

impl GameWait {
    pub fn new(file: impl Into<PathBuf>) -> GameWait {
        GameWait(file.into())
    }

    /// A game is open now.
    pub fn game_open(&self) -> bool {
        // read only: the file is lume-run's, never made here
        File::open(&self.0).is_ok_and(|f| flock(&f, libc::LOCK_EX | libc::LOCK_NB).is_err_and(|e| e.kind() == io::ErrorKind::WouldBlock))
    }

    /// Sleeps until no game is open; how long it took.
    pub fn wait(&self) -> Duration {
        let start = Instant::now();
        if let Ok(f) = File::open(&self.0) {
            while flock(&f, libc::LOCK_EX).is_err_and(|e| e.kind() == io::ErrorKind::Interrupted) {}
        }
        start.elapsed()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn no_file_is_no_game() {
        let d = crate::testdir::TestDir::create("lume-gamelock-none");
        let w = GameWait::new(d.join("game-lock"));
        assert!(!w.game_open());
        assert!(w.wait() < Duration::from_secs(1));
        assert!(!d.join("game-lock").exists(), "the waiter makes no file");
        // nor is something that cannot be locked
        assert!(!GameWait::new(d.join("no/such/folder")).game_open());
        assert!(GameLock::take(&d.join("missing")).is_err());
    }

    #[test]
    fn the_waiter_goes_on_when_the_game_ends() {
        let d = crate::testdir::TestDir::create("lume-gamelock-wait");
        let game = GameLock::take(&d).unwrap();
        let w = GameWait::new(d.join("game-lock"));
        assert!(w.game_open());
        let t = std::thread::spawn(move || w.wait());
        std::thread::sleep(Duration::from_millis(200));
        assert!(!t.is_finished());
        drop(game);
        assert!(t.join().unwrap() >= Duration::from_millis(150));
        assert!(!GameWait::new(d.join("game-lock")).game_open());
        GameLock::take(&d).unwrap();
    }

    #[test]
    fn a_game_opens_whatever_the_waiters_do() {
        let d = crate::testdir::TestDir::create("lume-gamelock-busy");
        drop(GameLock::take(&d).unwrap());
        // one that looks all the time never keeps the game from its lock
        let stop = std::sync::atomic::AtomicBool::new(false);
        std::thread::scope(|s| {
            s.spawn(|| {
                let w = GameWait::new(d.join("game-lock"));
                while !stop.load(std::sync::atomic::Ordering::Relaxed) {
                    w.game_open();
                }
            });
            let taken = (0..100).filter(|_| GameLock::take(&d).is_ok()).count();
            stop.store(true, std::sync::atomic::Ordering::Relaxed);
            assert_eq!(taken, 100);
        });
        // one that keeps it is waited for only a little
        let f = File::open(d.join("game-lock")).unwrap();
        flock(&f, libc::LOCK_EX).unwrap();
        let start = Instant::now();
        assert!(GameLock::take(&d).is_err());
        assert!(start.elapsed() < Duration::from_secs(2));
    }
}
