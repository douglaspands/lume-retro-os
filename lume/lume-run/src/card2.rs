//! A game of card 2 (openspec second-card D5, D11, D19; docs/SERVICOS.md, section 9.3). Before
//! anything of it is written or started: the lock `card/use/game` is taken **shared**, and only
//! then `slot2 ready` is asked of lume-card. The lock is held until nothing of the game runs, so
//! lume-card, which takes it exclusive to release the card, never does it under a game. A card that
//! comes out waits for no lock: `slot2` stops being `ready`, seen here without polling, and the game
//! ends.
//!
//! Above all: no save of card 2 is written on card 1 or on the system, nor the other way around. A
//! request of a game of card 2 that does not name the folders of card 2 is refused.

use std::fs::File;
use std::os::fd::{AsRawFd, RawFd};
use std::path::Path;

use lume_core::cardmark::Mark;
use lume_core::cardreq::{self, Slot2};
use lume_core::gameid::{card_1_only, Card, GameId};
use lume_core::paths::Root;
use lume_core::signals;

use crate::launch::Launch;
use crate::run::invited::StateWatch;

/// A game that is not opened: the word for the launcher and the line of the log (no game name).
#[derive(Debug, PartialEq, Eq)]
pub struct Refusal {
    pub word: &'static str,
    pub why: String,
}

fn refusal(why: impl Into<String>) -> Refusal {
    Refusal { word: signals::NOTICE_CARD2_NOT_READY, why: why.into() }
}

/// What the state of lume-card says of the card the game was opened from.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Look {
    Ready,
    /// it is not there any more, or it is another card
    Out,
    /// lume-card says nothing (it stopped): the card may be there still
    Silent,
}

/// Card 2 in use by the game: the lock, and the watch of the state of lume-card.
pub struct Use {
    /// closed at `exec` (std opens with O_CLOEXEC): no process of the game holds the lock
    _lock: File,
    watch: StateWatch,
    dir: std::path::PathBuf,
    mark: Option<Mark>,
}

impl Use {
    /// The lock, then the state (in this order: 9.3). `dir` is the folder of lume-card.
    pub fn take(dir: &Path) -> Result<Use, Refusal> {
        let lock = File::open(dir.join("use/game")).map_err(|e| refusal(format!("no lock of card 2 ({e})")))?;
        if unsafe { libc::flock(lock.as_raw_fd(), libc::LOCK_SH | libc::LOCK_NB) } != 0 {
            return Err(refusal(format!("card 2 is being released ({})", std::io::Error::last_os_error())));
        }
        // before the state is read: a change after the reading is an event
        let watch = StateWatch::new(&dir.join("state")).ok_or_else(|| refusal("the state of card 2 cannot be watched"))?;
        match cardreq::read_card2(dir) {
            Some(c) if c.slot == Slot2::Ready => Ok(Use { _lock: lock, watch, dir: dir.into(), mark: c.mark }),
            Some(c) => Err(refusal(format!("slot2 {}", c.slot.render()))),
            None => Err(refusal("lume-card says nothing of card 2")),
        }
    }

    /// The card now. The mark counts the times the card was put in use, so one that came out and
    /// is back is not the one of this game.
    pub fn look(&self) -> Look {
        match cardreq::read_card2(&self.dir) {
            Some(c) if c.slot == Slot2::Ready && c.mark == self.mark => Look::Ready,
            Some(_) => Look::Out,
            None => Look::Silent,
        }
    }

    /// Readable when the state changed ([`Use::drain`], then [`Use::look`]).
    pub fn fd(&self) -> RawFd {
        self.watch.fd()
    }

    pub fn drain(&self) {
        self.watch.drain();
    }
}

/// The request of a game of card 2, before anything else: a port is refused (D19), and so is one
/// whose game, saves or states are not on `root`. The launcher writes it right; this is the second
/// lock on the same door.
pub fn check(l: &Launch, root: &Root) -> Result<(), Refusal> {
    if card_1_only(&l.system, &l.runner) {
        return Err(Refusal { word: signals::NOTICE_CARD2_PORT, why: "a port opens from card 1 only".into() });
    }
    GameId::new(Card::Two, &l.system, &l.path).map_err(refusal)?;
    let rom = root.rom(&l.system, &l.path);
    if !l.argv.iter().any(|a| Path::new(a) == rom) {
        return Err(refusal("the game of the request is not on card 2"));
    }
    if !l.states.is_empty() && !Path::new(&l.states).starts_with(root.states()) {
        return Err(refusal("the states of the request are not on card 2"));
    }
    let on_card = if l.runner == lume_core::catalog::LIBRETRO_RUNNER {
        let set = |k: &str, dir: &Path| {
            let want = format!("{k}={}", dir.display());
            let mut of_key = l.argv.windows(2).filter(|w| w[0] == "--lume-set" && w[1].split('=').next() == Some(k)).peekable();
            of_key.peek().is_some() && of_key.all(|w| w[1] == want)
        };
        set("savefile_directory", &root.saves()) && set("savestate_directory", &root.states())
    } else {
        // the last one of a name is the one the game gets (gameenv.rs)
        let of = |name: &str| l.env.iter().rev().find(|(k, _)| k == name).map(|(_, v)| Path::new(v));
        of("LUME_SAVES") == Some(&root.saves()) && of("XDG_DATA_HOME").is_some_and(|p| p.starts_with(root.saves()))
    };
    if on_card {
        Ok(())
    } else {
        Err(refusal("the saves of the request are not on card 2"))
    }
}

/// `saves/` and `states/` of a card that has none yet. RetroArch ignores a folder that is not
/// there and goes back to its own, so without them the game does not open. One level only: with
/// the card out, its root is not there or is root's, and nothing is made.
pub fn folders(root: &Root) -> Result<(), Refusal> {
    for dir in [root.saves(), root.states()] {
        match std::fs::create_dir(&dir) {
            Err(e) if !dir.is_dir() => return Err(refusal(format!("no saves folder on card 2 ({e})"))),
            _ => {}
        }
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::launch::parse;

    fn state(dir: &Path, lines: &str) {
        lume_core::atomic::replace(&dir.join("state"), format!("version 1\n{lines}pid {}\n", std::process::id()).as_bytes()).unwrap();
    }

    fn card(name: &str) -> lume_core::testdir::TestDir {
        let d = lume_core::testdir::TestDir::new(&format!("lume-run-card2-{name}"));
        std::fs::create_dir_all(d.join("use")).unwrap();
        std::fs::write(d.join("use/game"), "").unwrap();
        d
    }

    fn flock(f: &File, how: i32) -> bool {
        unsafe { libc::flock(f.as_raw_fd(), how | libc::LOCK_NB) == 0 }
    }

    #[test]
    fn the_lock_is_shared_and_only_a_ready_card_keeps_it() {
        let d = card("lock");
        let other = File::open(d.join("use/game")).unwrap();
        for lines in ["", "slot2 absent\n", "slot2 ejecting\n", "slot2 safe\n", "slot2 gone\n", "slot2 refused badfs\n", "slot2 newer\n"] {
            state(&d, lines);
            assert_eq!(Use::take(&d).err().map(|r| r.word), Some("card2_not_ready"), "{lines:?}");
            assert!(flock(&other, libc::LOCK_EX), "{lines:?}: released");
            flock(&other, libc::LOCK_UN);
        }
        state(&d, "slot2 ready\n");
        let u = Use::take(&d).ok().unwrap();
        assert!(!flock(&other, libc::LOCK_EX), "the card cannot be released under the game");
        assert!(flock(&other, libc::LOCK_SH), "another user of the card is fine");
        flock(&other, libc::LOCK_UN);
        drop(u);
        // lume-card releasing the card: refused although the state still says ready
        assert!(flock(&other, libc::LOCK_EX));
        assert!(Use::take(&d).is_err());
        flock(&other, libc::LOCK_UN);
        // a lume-card that makes no locks, or none at all
        std::fs::remove_file(d.join("use/game")).unwrap();
        assert!(Use::take(&d).is_err());
        assert!(Use::take(&d.join("none")).is_err());
    }

    #[test]
    fn a_card_that_came_out_and_is_back_is_not_the_one_of_the_game() {
        let d = card("mark");
        state(&d, "slot2 ready\nslot2-id 3f9c0a17be52d846 42\n");
        let u = Use::take(&d).ok().unwrap();
        assert_eq!(u.look(), Look::Ready);
        // another key of the state changed: an event, and the game goes on
        state(&d, "slot2 ready\nslot2-id 3f9c0a17be52d846 42\ntrim running\n");
        assert!(crate::proc::poll(&[u.fd()], Some(std::time::Duration::from_secs(5)))[0]);
        u.drain();
        assert!(!crate::proc::poll(&[u.fd()], Some(std::time::Duration::ZERO))[0]);
        assert_eq!(u.look(), Look::Ready);
        for (lines, want) in [("slot2 ready\nslot2-id 3f9c0a17be52d846 43\n", Look::Out), ("slot2 gone\n", Look::Out), ("", Look::Silent)] {
            state(&d, lines);
            assert_eq!(u.look(), want, "{lines:?}");
        }
        std::fs::remove_file(d.join("state")).unwrap();
        assert_eq!(u.look(), Look::Silent);
    }

    #[test]
    fn a_request_must_name_the_folders_of_card_2() {
        let root = Root::at(Card::Two, "/storage2");
        let word = |t: &str| check(&parse(t).unwrap(), &root).err().map(|r| r.word);
        let ra = "system=snes\nrunner=retroarch\npath=sub/a.sfc\nstates=/storage2/states/sub/a\ncard=2\narg=/ra\n\
                  arg=--lume-set\narg=savefile_directory=/storage2/saves\narg=--lume-set\narg=savestate_directory=/storage2/states\narg=/storage2/roms/snes/sub/a.sfc\n";
        assert_eq!(word(ra), None);
        for (from, to) in [
            ("savefile_directory=/storage2/saves", "savefile_directory=/storage/saves"),
            ("savefile_directory=/storage2/saves", "aspect_ratio_index=22"),
            ("savestate_directory=/storage2/states", "savestate_directory=/storage/states"),
            ("states=/storage2/states/sub/a", "states=/storage/states/sub/a"),
            ("arg=/storage2/roms/", "arg=/storage/roms/"),
            ("path=sub/a.sfc", "path=../snes/sub/a.sfc"),
            ("arg=/ra\n", "arg=/ra\narg=--lume-set\narg=savefile_directory=/storage/saves\n"),
        ] {
            assert_eq!(word(&ra.replacen(from, to, 1)), Some("card2_not_ready"), "{to}");
        }
        let own = "system=love\nrunner=love\npath=a.love\ncard=2\nenv=LUME_SAVES=/storage2/saves\nenv=XDG_DATA_HOME=/storage2/saves/love\narg=/love\narg=/storage2/roms/love/a.love\n";
        assert_eq!(word(own), None);
        for from in ["env=LUME_SAVES=/storage2/saves\n", "env=XDG_DATA_HOME=/storage2/saves/love\n"] {
            assert_eq!(word(&own.replace(from, "")), Some("card2_not_ready"), "without {from}");
            assert_eq!(word(&own.replace(from, &from.replace("storage2", "storage"))), Some("card2_not_ready"), "card 1 in {from}");
        }
        for port in [own.replace("system=love", "system=ports"), own.replace("runner=love", "runner=port"), own.replace("runner=love", "runner=sh")] {
            assert_eq!(word(&port), Some("card2_port"));
        }
    }

    #[test]
    fn the_folders_are_made_on_a_card_and_never_without_one() {
        let d = lume_core::testdir::TestDir::new("lume-run-card2-folders");
        let root = Root::at(Card::Two, d.join("storage2"));
        assert!(folders(&root).is_err());
        assert!(!root.dir.exists(), "no folder of an absent card");
        std::fs::create_dir_all(&root.dir).unwrap();
        folders(&root).unwrap();
        folders(&root).unwrap();
        assert!(root.saves().is_dir() && root.states().is_dir());
    }
}
