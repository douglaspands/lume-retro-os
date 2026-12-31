//! A game of card 2 (openspec second-card D5, D11, D19; docs/SERVICOS.md, section 9.3). Before
//! anything of it is written or started: the lock `card/use/game` is taken **shared**, and only
//! then `slot2 ready` is asked of lume-card. The lock is held until nothing of the game runs, so
//! lume-card, which takes it exclusive to release the card, never does it under a game. A card that
//! comes out waits for no lock: `slot2` stops being `ready`, seen here without polling, and the game
//! ends.
//!
//! lume-card stopped is not the card out: the player keeps the game while the card itself is there.
//! Then, and only then, it is looked at every [`PACE`]: the same mount (its id and device number in
//! mountinfo), the block device still in the kernel, and the first block of the game's file read
//! with O_DIRECT. A folder, or a file read the usual way, comes from the cache long after the card
//! left; this read has to come from the card, and the file is one the player may read for sure. It
//! runs in a child (proc.rs), so one that hangs stops neither the game nor its end.
//!
//! Above all: no save of card 2 is written on card 1 or on the system, nor the other way around. A
//! request of a game of card 2 that does not name the folders of card 2 is refused.

use std::fs::File;
use std::os::fd::{AsRawFd, OwnedFd, RawFd};
use std::path::{Path, PathBuf};
use std::time::{Duration, Instant};

use lume_core::cardmark::Mark;
use lume_core::cardreq::{self, Slot2};
use lume_core::gameid::{card_1_only, Card, GameId};
use lume_core::paths::Root;
use lume_core::signals;

use crate::launch::Launch;
use crate::proc;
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
    /// lume-card says nothing (it stopped), and the card is there
    Silent,
}

/// How often the card is looked at while lume-card says nothing.
const PACE: Duration = Duration::from_secs(3);
/// How long the card may take to answer a read: a slow card under a loading game takes its time.
const ANSWER: Duration = Duration::from_secs(10);
/// How long the notice of a save that did not reach the card stays.
const UNSAVED_MS: u32 = 5000;
/// How often the answer is looked for.
const ANSWER_LOOK: Duration = Duration::from_millis(200);

/// Where a game of card 2 finds its card (another tree in the tests).
pub struct Places {
    /// the folder of lume-card
    pub dir: PathBuf,
    /// where the card is mounted
    pub root: PathBuf,
    /// the file of the game
    pub rom: PathBuf,
    /// `/proc/self/mountinfo` and `/sys/dev/block`
    pub mountinfo: PathBuf,
    pub blocks: PathBuf,
}

/// A mount: its id and its device number (`MAJ:MIN`).
type Mount = (String, String);

/// The mount on `root` in the text of mountinfo; the last one covers the others.
fn mount_of(text: &str, root: &Path) -> Option<Mount> {
    text.lines().rev().find_map(|l| {
        let f: Vec<&str> = l.split(' ').collect();
        (f.len() > 4 && Path::new(f[4]) == root).then(|| (f[0].to_string(), f[2].to_string()))
    })
}

/// lume-card says nothing: when the card is looked at again, and the read on its way.
struct Silence {
    next: Instant,
    read: Option<(proc::Child, Instant)>,
}

/// Card 2 in use by the game: the lock, and the watch of lume-card.
pub struct Use {
    /// closed at `exec` (std opens with O_CLOEXEC): no process of the game holds the lock
    _lock: File,
    watch: StateWatch,
    at: Places,
    mark: Option<Mark>,
    mount: Option<Mount>,
    /// readable once lume-card is gone: one that is killed leaves its state as it was
    service: Option<OwnedFd>,
    silence: Option<Silence>,
    told: bool,
    /// what the last look saw of a save that did not reach the card
    pub unsaved: Option<cardreq::Unsaved>,
}

/// The notice of it over the game: a card that is full says so, it is not a bad one.
pub fn unsaved_notice(lang: &str, u: &cardreq::Unsaved) -> crate::slots::Notice {
    use lume_core::gametext::{text, Text};
    let (title, sub) = if u.full { (Text::CardFullT, Text::SaveDoubt) } else { (Text::SaveDoubt, Text::SaveAgain) };
    crate::slots::Notice { kind: crate::slots::Kind::Fail, ms: UNSAVED_MS, title: text(lang, title, ""), sub: text(lang, sub, ""), pic: None }
}

/// The process of lume-card, from its state.
fn service_of(dir: &Path) -> Option<OwnedFd> {
    let state = cardreq::service_in(dir).reader("lume").read().ok()?;
    proc::pidfd_open(state.get(lume_core::contract::PID_KEY)?.parse().ok()?).ok()
}

impl Use {
    /// The lock, then the state (in this order: 9.3).
    pub fn take(at: Places) -> Result<Use, Refusal> {
        let lock = File::open(at.dir.join("use/game")).map_err(|e| refusal(format!("no lock of card 2 ({e})")))?;
        if unsafe { libc::flock(lock.as_raw_fd(), libc::LOCK_SH | libc::LOCK_NB) } != 0 {
            return Err(refusal(format!("card 2 is being released ({})", std::io::Error::last_os_error())));
        }
        // before the state is read: a change after the reading is an event
        let watch = StateWatch::new(&at.dir.join("state")).ok_or_else(|| refusal("the state of card 2 cannot be watched"))?;
        match cardreq::read_card2(&at.dir) {
            Some(c) if c.slot == Slot2::Ready => {
                let mut u = Use { _lock: lock, watch, at, mark: c.mark, mount: None, service: None, silence: None, told: false, unsaved: None };
                u.mount = u.mount_now();
                u.service = service_of(&u.at.dir);
                if u.service.is_none() {
                    // gone since: looked at in the first round of the game
                    u.silence = Some(Silence { next: Instant::now(), read: None });
                }
                Ok(u)
            }
            Some(c) => Err(refusal(format!("slot2 {}", c.slot.render()))),
            None => Err(refusal("lume-card says nothing of card 2")),
        }
    }

    fn mount_now(&self) -> Option<Mount> {
        mount_of(&std::fs::read_to_string(&self.at.mountinfo).ok()?, &self.at.root)
    }

    /// The same mount, and its device still in the kernel. Neither touches the card.
    fn mounted(&self) -> bool {
        self.mount.as_ref().is_some_and(|m| self.at.blocks.join(&m.1).exists()) && self.mount_now() == self.mount
    }

    /// The card now. The mark counts the times the card was put in use, so one that came out and
    /// is back is not the one of this game. `helpers` gets a read given up on, to be reaped.
    pub fn look(&mut self, helpers: &mut Vec<libc::pid_t>) -> Look {
        match cardreq::read_card2(&self.at.dir) {
            Some(c) if c.slot == Slot2::Ready && c.mark == self.mark => {
                self.give_up(helpers);
                self.silence = None;
                self.unsaved = c.unsaved;
                if self.service.is_none() {
                    self.service = service_of(&self.at.dir);
                    if self.service.is_none() {
                        self.silence = Some(Silence { next: Instant::now() + PACE, read: None });
                    }
                }
                Look::Ready
            }
            Some(_) => {
                self.give_up(helpers);
                Look::Out
            }
            None => self.look_at_the_card(helpers),
        }
    }

    fn look_at_the_card(&mut self, helpers: &mut Vec<libc::pid_t>) -> Look {
        // readable for ever from now on; the next lume-card has another one
        self.service = None;
        if !self.mounted() {
            self.give_up(helpers);
            return Look::Out;
        }
        let now = Instant::now();
        let s = self.silence.get_or_insert(Silence { next: now, read: None });
        match s.read.take() {
            Some((c, since)) => {
                if proc::poll(&[c.pidfd_raw()], Some(Duration::ZERO))[0] {
                    if proc::reap(c.pid) != proc::Exit::Code(0) {
                        return Look::Out;
                    }
                    s.next = now + PACE;
                } else {
                    s.read = Some((c, since));
                    s.next = now + ANSWER_LOOK;
                    if since.elapsed() >= ANSWER {
                        self.give_up(helpers);
                        return Look::Out;
                    }
                }
            }
            None if now >= s.next => {
                s.read = proc::probe_read(&self.at.rom).ok().map(|c| (c, now));
                s.next = now + if s.read.is_some() { ANSWER_LOOK } else { PACE };
            }
            None => {}
        }
        Look::Silent
    }

    /// The read on its way is not waited for any more.
    pub fn give_up(&mut self, helpers: &mut Vec<libc::pid_t>) {
        if let Some((c, _)) = self.silence.as_mut().and_then(|s| s.read.take()) {
            unsafe { libc::kill(c.pid, libc::SIGKILL) };
            helpers.push(c.pid);
        }
    }

    /// True once in a game: lume-card stopped, to be told in the log.
    pub fn tell(&mut self) -> bool {
        !std::mem::replace(&mut self.told, true)
    }

    /// Readable when the state changed or lume-card is gone ([`Use::drain`], then [`Use::look`]).
    pub fn fds(&self) -> Vec<RawFd> {
        std::iter::once(self.watch.fd()).chain(self.service.as_ref().map(|s| s.as_raw_fd())).collect()
    }

    /// When to look with nothing readable: never, unless lume-card says nothing.
    pub fn wake(&self) -> Option<Instant> {
        self.silence.as_ref().map(|s| s.next)
    }

    pub fn drain(&self) {
        self.watch.drain();
    }
}

/// The request of a game of card 2, before anything else: a plain script is refused (D19), and so is one
/// whose game, saves or states are not on `root`. The launcher writes it right; this is the second
/// lock on the same door.
pub fn check(l: &Launch, root: &Root) -> Result<(), Refusal> {
    if card_1_only(&l.system, &l.runner) {
        return Err(Refusal { word: signals::NOTICE_CARD2_PORT, why: "a plain script opens from card 1 only".into() });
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
        // the options and the mappings too: without them the game would change the ones of card 1 (D19)
        if !set("rgui_config_directory", &root.retroarch_config()) || !set("input_remapping_directory", &root.retroarch_remaps()) {
            return Err(refusal("the settings of the request are not on card 2"));
        }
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

    fn at(d: &Path) -> Places {
        Places { dir: d.into(), root: d.join("card"), rom: d.join("card/rom"), mountinfo: d.join("mountinfo"), blocks: d.join("blocks") }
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
            assert_eq!(Use::take(at(&d)).err().map(|r| r.word), Some("card2_not_ready"), "{lines:?}");
            assert!(flock(&other, libc::LOCK_EX), "{lines:?}: released");
            flock(&other, libc::LOCK_UN);
        }
        state(&d, "slot2 ready\n");
        let u = Use::take(at(&d)).ok().unwrap();
        assert!(!flock(&other, libc::LOCK_EX), "the card cannot be released under the game");
        assert!(flock(&other, libc::LOCK_SH), "another user of the card is fine");
        flock(&other, libc::LOCK_UN);
        drop(u);
        // lume-card releasing the card: refused although the state still says ready
        assert!(flock(&other, libc::LOCK_EX));
        assert!(Use::take(at(&d)).is_err());
        flock(&other, libc::LOCK_UN);
        // a lume-card that makes no locks, or none at all
        std::fs::remove_file(d.join("use/game")).unwrap();
        assert!(Use::take(at(&d)).is_err());
        assert!(Use::take(at(&d.join("none"))).is_err());
    }

    #[test]
    fn a_card_that_came_out_and_is_back_is_not_the_one_of_the_game() {
        let d = card("mark");
        state(&d, "slot2 ready\nslot2-id 3f9c0a17be52d846 42\n");
        let mut u = Use::take(at(&d)).ok().unwrap();
        let no = &mut Vec::new();
        assert_eq!(u.look(no), Look::Ready);
        // another key of the state changed: an event, and the game goes on
        state(&d, "slot2 ready\nslot2-id 3f9c0a17be52d846 42\ntrim running\n");
        assert!(crate::proc::poll(&[u.fds()[0]], Some(std::time::Duration::from_secs(5)))[0]);
        // a program started by another test may hold the file for a moment: its close is one more event
        let quiet = (0..100).any(|_| {
            u.drain();
            !crate::proc::poll(&[u.fds()[0]], Some(std::time::Duration::from_millis(20)))[0]
        });
        assert!(quiet);
        assert_eq!(u.look(no), Look::Ready);
        for (lines, want) in [("slot2 ready\nslot2-id 3f9c0a17be52d846 43\n", Look::Out), ("slot2 gone\n", Look::Out), ("", Look::Out)] {
            state(&d, lines);
            assert_eq!(u.look(no), want, "{lines:?}");
        }
        std::fs::remove_file(d.join("state")).unwrap();
        assert_eq!(u.look(no), Look::Out);
    }

    #[test]
    fn the_mount_is_the_last_one_on_the_root() {
        let text = "22 1 179:2 / /storage rw - exfat /dev/a rw\n40 1 0:5 / /storage2 rw - tmpfs t rw\n41 1 179:98 / /storage2 rw - exfat /dev/b rw\n42 1 0:9 / /storage2/x rw - tmpfs t rw\n";
        assert_eq!(mount_of(text, Path::new("/storage2")), Some(("41".into(), "179:98".into())));
        assert_eq!(mount_of(text, Path::new("/storage3")), None);
    }

    #[test]
    fn a_request_must_name_the_folders_of_card_2() {
        let root = Root::at(Card::Two, "/storage2");
        let word = |t: &str| check(&parse(t).unwrap(), &root).err().map(|r| r.word);
        let ra = "system=snes\nrunner=retroarch\npath=sub/a.sfc\nstates=/storage2/states/sub/a\ncard=2\narg=/ra\n\
                  arg=--lume-set\narg=savefile_directory=/storage2/saves\narg=--lume-set\narg=savestate_directory=/storage2/states\n\
                  arg=--lume-set\narg=rgui_config_directory=/storage2/system/retroarch/config\n\
                  arg=--lume-set\narg=input_remapping_directory=/storage2/system/retroarch/config/remaps\narg=/storage2/roms/snes/sub/a.sfc\n";
        assert_eq!(word(ra), None);
        for (from, to) in [
            ("savefile_directory=/storage2/saves", "savefile_directory=/storage/saves"),
            ("savefile_directory=/storage2/saves", "aspect_ratio_index=22"),
            ("savestate_directory=/storage2/states", "savestate_directory=/storage/states"),
            ("rgui_config_directory=/storage2/", "rgui_config_directory=/storage/"),
            ("rgui_config_directory=/storage2/system/retroarch/config", "aspect_ratio_index=22"),
            ("input_remapping_directory=/storage2/", "input_remapping_directory=/storage/"),
            ("input_remapping_directory=/storage2/system/retroarch/config/remaps", "aspect_ratio_index=22"),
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
        // port-run gives a port everything of its card (2.12); another program of `ports` does not
        let port = own.replace("love", "ports").replace("runner=ports", "runner=port");
        assert_eq!(word(&port), None);
        assert_eq!(word(&port.replace("env=LUME_SAVES=/storage2/saves\n", "")), Some("card2_not_ready"));
        for port in [own.replace("system=love", "system=ports"), own.replace("runner=love", "runner=sh")] {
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
