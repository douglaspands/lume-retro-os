//! The scan of the background and the games (emulator-code-tuning 7.10): it sleeps while a game is
//! open, holding nothing, and the lists are right when the launcher is back.

use std::fs;
use std::os::fd::AsRawFd;
use std::path::{Path, PathBuf};
use std::process::{Child, Command, Stdio};
use std::time::{Duration, Instant};

use lume_core::gamelock::GameLock;

const LIMIT: Duration = Duration::from_secs(60);

fn repo() -> PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR")).join("../..")
}

struct Card(lume_core::testdir::TestDir);

impl Card {
    /// A card with one game of nes and one of snes.
    fn new(name: &str) -> Card {
        let c = Card(lume_core::testdir::TestDir::new(&format!("lume-turn-{name}")));
        for d in ["storage/roms/nes", "storage/roms/snes", "run/logs", "xdg"] {
            fs::create_dir_all(c.0.join(d)).unwrap();
        }
        fs::write(c.0.join("run/logs/boot-n"), "7\n").unwrap();
        c.game("nes", "A.nes");
        c.game("snes", "B.sfc");
        c
    }

    fn game(&self, system: &str, file: &str) {
        fs::write(self.0.join("storage/roms").join(system).join(file), b"x").unwrap();
    }

    /// Covers that take long to decode, for a system done in seconds and not in an instant.
    fn covers(&self, system: &str, n: usize) {
        let dir = self.0.join("storage/roms").join(system);
        fs::create_dir_all(dir.join("images")).unwrap();
        let one = dir.join("images/0.png");
        image::RgbImage::from_fn(1400, 1400, |x, y| image::Rgb([(x * y) as u8, x as u8, y as u8])).save(&one).unwrap();
        let mut gl = String::from("<?xml version=\"1.0\"?>\n<gameList>\n");
        for i in 0..n {
            if i > 0 {
                fs::copy(&one, dir.join(format!("images/{i}.png"))).unwrap();
            }
            self.game(system, &format!("G{i}.nes"));
            gl.push_str(&format!("\t<game>\n\t\t<path>./G{i}.nes</path>\n\t\t<name>G{i}</name>\n\t\t<image>./images/{i}.png</image>\n\t</game>\n"));
        }
        fs::write(dir.join("gamelist.xml"), gl + "</gameList>\n").unwrap();
    }

    fn open_game(&self) -> GameLock {
        GameLock::take(&self.0.join("xdg")).unwrap()
    }

    fn command(&self, args: &[&str]) -> Command {
        let mut c = Command::new(env!("CARGO_BIN_EXE_lume-index"));
        c.args(args)
            .env("LUME_STORAGE", self.0.join("storage"))
            .env("LUME_CATALOG", repo().join("aports/lume-games/files/usr/share/lume/systems.json"))
            .env("LUME_SHARE", repo().join("aports/lume-games/files/usr/share/lume"))
            .env("LUME_RUN", self.0.join("run"));
        c
    }

    /// The scan as the service starts it.
    fn scan(&self, ids: &[&str]) -> Child {
        let lock = self.0.join("xdg/game-lock");
        let mut args = vec!["--wait-game", lock.to_str().unwrap()];
        args.extend(ids);
        self.command(&args).stderr(Stdio::piped()).spawn().unwrap()
    }

    fn names(&self, id: &str) -> Vec<String> {
        match lume_index::index::Index::open(&self.0.join(format!("storage/system/lume/cache/index/{id}.bin"))) {
            Ok(i) => (0..i.len()).map(|n| i.name(n).to_string()).collect(),
            Err(_) => Vec::new(),
        }
    }

    fn gen(&self) -> Option<Vec<u8>> {
        fs::read(self.0.join("storage/system/lume/cache/index/GEN")).ok()
    }

    /// Somebody holds the lock of the cache.
    fn scanning(&self) -> bool {
        fs::File::open(self.0.join("storage/system/lume/cache/lock"))
            .is_ok_and(|f| unsafe { libc::flock(f.as_raw_fd(), libc::LOCK_EX | libc::LOCK_NB) } != 0)
    }

    /// Files a write left behind (hidden, or of a temporary name).
    fn left_over(&self) -> Vec<PathBuf> {
        let (mut all, mut todo) = (Vec::new(), vec![self.0.join("storage")]);
        while let Some(d) = todo.pop() {
            for p in fs::read_dir(d).unwrap().map(|e| e.unwrap().path()) {
                let name = p.file_name().unwrap().to_string_lossy().into_owned();
                if p.is_dir() {
                    todo.push(p);
                } else if name.starts_with('.') || name.contains("tmp") {
                    all.push(p);
                }
            }
        }
        all
    }
}

fn until(what: &str, mut done: impl FnMut() -> bool) {
    let end = Instant::now() + LIMIT;
    while !done() {
        assert!(Instant::now() < end, "never: {what}");
        std::thread::sleep(Duration::from_millis(5));
    }
}

fn ended(mut c: Child) -> String {
    until("the scan ends", || c.try_wait().unwrap().is_some());
    let o = c.wait_with_output().unwrap();
    let err = String::from_utf8_lossy(&o.stderr).into_owned();
    assert!(o.status.success(), "{err}");
    err
}

/// The state of a process, `S` asleep; the scan has no thread besides the first.
fn asleep(c: &Child) -> bool {
    fs::read_to_string(format!("/proc/{}/stat", c.id())).unwrap().rsplit(") ").next().unwrap().starts_with('S')
}

#[test]
fn it_waits_with_nothing_held_and_finds_what_came_during_the_game() {
    let c = Card::new("waits");
    let game = c.open_game();
    let mut scan = c.scan(&[]);
    std::thread::sleep(Duration::from_millis(700));
    assert!(scan.try_wait().unwrap().is_none() && asleep(&scan));
    assert!(!c.scanning() && c.names("nes").is_empty() && c.gen().is_none());
    // the game before this one still gets its --touch, at once
    let start = Instant::now();
    assert!(c.command(&["--touch", "nes", "A.nes"]).status().unwrap().success());
    assert!(start.elapsed() < Duration::from_secs(5));
    let gen = c.gen();
    // a game copied to the card meanwhile
    c.game("snes", "Copied.sfc");
    assert!(c.left_over().is_empty(), "{:?}", c.left_over());
    drop(game);
    let err = ended(scan);
    assert_eq!(c.names("nes"), ["A"]);
    assert_eq!(c.names("snes"), ["B", "Copied"]);
    assert_ne!(c.gen(), gen, "the launcher is told");
    assert!(err.contains("waiting: a game is open") && err.contains("for a game to end"), "{err}");
    assert!(fs::read_to_string(c.0.join("storage/roms/nes/gamelist.xml")).unwrap().contains("<playcount>1</playcount>"));
    // the time asleep is not the scan's
    let ms: u64 = err.split(" ms=").nth(1).unwrap().split(' ').next().unwrap().parse().unwrap();
    assert!(ms < 1000, "{err}");
}

#[test]
fn a_game_that_opens_in_the_middle_of_a_system_makes_it_leave() {
    let c = Card::new("leaves");
    c.covers("nes", 40);
    let mut scan = c.scan(&["snes", "nes"]);
    until("the scan is in nes", || !c.names("snes").is_empty() || c.scanning());
    std::thread::sleep(Duration::from_millis(100));
    let game = c.open_game();
    until("the scan lets the cache go", || !c.scanning());
    std::thread::sleep(Duration::from_millis(300));
    assert!(scan.try_wait().unwrap().is_none(), "the machine is too fast for this test: more covers");
    assert!(asleep(&scan) && !c.scanning() && c.left_over().is_empty());
    assert!(c.names("nes").is_empty());
    drop(game);
    ended(scan);
    assert_eq!((c.names("snes").len(), c.names("nes").len()), (1, 41));
}

#[test]
fn games_opened_and_closed_in_a_row_do_not_keep_the_lists_old() {
    let c = Card::new("row");
    c.covers("nes", 40);
    let mut game = Some(c.open_game());
    let scan = c.scan(&["nes"]);
    for _ in 0..lume_index::turn::MAX_LEFT {
        drop(game.take());
        until("the scan is back", || c.scanning());
        game = Some(c.open_game());
        until("the scan leaves", || !c.scanning());
        assert!(c.names("nes").is_empty());
    }
    // the last short visit to the launcher: this time it is finished, with the next game open
    drop(game.take());
    until("the scan is back", || c.scanning());
    let _game = c.open_game();
    ended(scan);
    assert_eq!(c.names("nes").len(), 41);
}

#[test]
fn a_scan_that_waits_ends_when_told_to() {
    // index-card2 stop before the card leaves, the restart of the service when the PC lets go
    let c = Card::new("stop");
    let _game = c.open_game();
    let mut scan = c.scan(&[]);
    std::thread::sleep(Duration::from_millis(300));
    let start = Instant::now();
    unsafe { libc::kill(scan.id() as i32, libc::SIGTERM) };
    scan.wait().unwrap();
    assert!(start.elapsed() < Duration::from_secs(1));
}

#[test]
fn without_the_lock_it_runs_as_before() {
    let c = Card::new("nolock");
    // no lock file
    let err = ended(c.scan(&[]));
    assert!(!err.contains("waiting"), "{err}");
    assert_eq!(c.names("nes"), ["A"]);
    // and a scan asked for by hand waits for no game
    let _game = c.open_game();
    c.game("nes", "New.nes");
    assert!(c.command(&["nes"]).status().unwrap().success());
    assert_eq!(c.names("nes"), ["A", "New"]);
    assert_eq!(c.command(&["--wait-game"]).status().unwrap().code(), Some(2));
}

#[test]
fn a_launcher_that_left_does_not_end_the_scan_it_asked_for() {
    let c = Card::new("reader");
    let lock = c.0.join("xdg/game-lock");
    let game = c.open_game();
    let mut scan = c.command(&["--progress", "--wait-game", lock.to_str().unwrap()]).stdout(Stdio::piped()).stderr(Stdio::piped()).spawn().unwrap();
    drop(scan.stdout.take());
    drop(game);
    ended(scan);
    assert_eq!((c.names("nes").len(), c.names("snes").len()), (1, 1));
}
