//! Copying and moving on the file systems of the cards (exFAT, FAT32), in the small virtual machine of
//! `tests/card/realfs_vm.py`: `LUME_TEST_CARDS` is the folder with the mount points `1` and `2`. Without it
//! nothing is tested here: a folder of the PC tells names apart by case and is never full.

use std::cell::Cell;
use std::collections::BTreeMap;
use std::fs;
use std::io;
use std::path::{Path, PathBuf};

use lume_core::cardjob::{self, Cards, Disk, JobError, Room, Step};
use lume_core::catalog::Catalog;
use lume_core::gamefiles::{self, Game, Note, Place, Plan, Refused};
use lume_core::gameid::Card;
use lume_core::paths::Root;
use lume_core::savecopy::{Backup, SaveSet};
use lume_core::testdir::repo_catalog;

const STAMP: &str = "20261231-120000";

struct Two {
    d: PathBuf,
    cat: Catalog,
    one: Place,
    two: Place,
}

/// Each test has a folder of its own on both cards, as `sub/1` and `sub/2` would be.
fn cards(name: &str) -> Option<Two> {
    let d = PathBuf::from(std::env::var_os("LUME_TEST_CARDS")?);
    let place = |card, n: &str| {
        let r = d.join(n).join(name);
        let _ = fs::create_dir_all(&r);
        Place { config: r.join("system/retroarch/config"), root: Root::at(card, r) }
    };
    Some(Two { cat: Catalog::load(&repo_catalog()).unwrap(), one: place(Card::One, "1"), two: place(Card::Two, "2"), d })
}

impl Two {
    fn root(&self, n: u8) -> &Root {
        if n == 1 { &self.one.root } else { &self.two.root }
    }

    fn put(&self, n: u8, path: &str, data: &[u8]) {
        let p = self.root(n).dir.join(path);
        fs::create_dir_all(p.parent().unwrap()).unwrap();
        fs::write(p, data).unwrap();
    }

    fn read(&self, n: u8, path: &str) -> Option<Vec<u8>> {
        fs::read(self.root(n).dir.join(path)).ok()
    }

    fn game<'a>(&'a self, id: &str, path: &'a str) -> Game<'a> {
        Game { system: self.cat.system(id).unwrap(), arch: "aarch64", path, name: "Game", media: vec![], copied: false }
    }

    fn plan(&self, path: &str, moving: bool) -> Result<Plan, Refused> {
        gamefiles::plan(&self.one, &self.two, &self.game("snes", path), moving, &["snes".into()])
    }

    fn go(&self, p: &Plan, disk: &dyn Disk) -> Result<(), JobError> {
        cardjob::run(&p.job, disk, &mut |_| true, &mut || gamefiles::before_names(p, &self.one, &self.two, STAMP))
    }

    fn roots(&self) -> [Root; 2] {
        [self.one.root.clone(), self.two.root.clone()]
    }

    fn free(&self, n: u8) -> u64 {
        Cards.room(&self.root(n).dir).unwrap().free
    }
}

#[test]
fn names_that_differ_by_case_are_one_file() {
    let Some(t) = cards("case") else { return };
    fs::write(t.d.join("1/probe"), b"x").unwrap();
    assert!(t.d.join("1/PROBE").exists(), "this is not the file system of a card");
    t.put(1, "roms/snes/Game.sfc", b"rom");
    t.put(1, "saves/snes/game.srm", b"card 1");
    t.put(1, "states/snes/GAME.state1", b"state 1");
    // the destination has a save and a state of it under other cases, without the game
    t.put(2, "saves/snes/GAME.SRM", b"card 2");
    t.put(2, "states/snes/game.state1", b"state 2");
    let p = t.plan("Game.sfc", true).unwrap();
    assert!(p.notes.contains(&Note::SaveKept), "{:?}", p.notes);
    t.go(&p, &Cards).unwrap();
    assert_eq!(t.read(2, "saves/snes/Game.srm").unwrap(), b"card 1");
    assert_eq!(t.read(2, "states/snes/Game.state1").unwrap(), b"state 2");
    assert!(fs::read_dir(t.root(2).dir.join("states/snes")).unwrap().flatten().any(|e| fs::read(e.path()).unwrap() == b"state 1"));
    assert!(t.read(1, "saves/snes/Game.srm").is_none() && t.read(1, "roms/snes/Game.sfc").is_none());
    // the kept one comes back, and the two change places
    for want in ["card 2", "card 1"] {
        let (set, old) = gamefiles::old_save(&t.two.root, Some(&t.one.root), &t.game("snes", "Game.sfc")).unwrap().unwrap();
        set.restore(&old, STAMP).unwrap();
        assert_eq!(t.read(2, "saves/snes/Game.srm").unwrap(), want.as_bytes());
    }
}

#[test]
fn going_back_to_a_save_of_another_case_keeps_it() {
    let Some(t) = cards("back") else { return };
    let saves = t.root(1).dir.join("saves");
    t.put(1, "saves/snes/game.srm", b"old");
    let set = |f: &str| SaveSet::of_files(&saves, "snes", "Game", vec![f.into()]);
    let Backup::Copied(old) = set("game.srm").backup(STAMP).unwrap() else { panic!() };
    fs::remove_file(saves.join("snes/game.srm")).unwrap();
    t.put(1, "saves/snes/Game.srm", b"new");
    set("Game.srm").restore(&old, STAMP).unwrap();
    assert_eq!(t.read(1, "saves/snes/Game.srm").unwrap(), b"old");
}

#[test]
fn a_game_there_under_another_case_gets_a_number() {
    let Some(t) = cards("number") else { return };
    t.put(1, "roms/snes/Game.sfc", b"rom");
    t.put(1, "saves/snes/Game.srm", b"card 1");
    t.put(2, "roms/snes/GAME.SMC", b"another");
    t.put(2, "saves/snes/GAME.srm", b"of another");
    let p = t.plan("Game.sfc", true).unwrap();
    assert!(p.numbered);
    t.go(&p, &Cards).unwrap();
    assert_eq!(t.read(2, "saves/snes/Game.srm").unwrap(), b"of another");
    assert_eq!(t.read(2, "saves/snes/Game 2.srm").unwrap(), b"card 1");
}

#[test]
fn long_names_and_letters_of_every_language() {
    let Some(t) = cards("names") else { return };
    // 251 letters and the extension: the most a card takes. Then the same with letters of two bytes
    for (stem, fits) in [("n".repeat(251), true), ("é".repeat(125), true), ("é".repeat(240), true)] {
        let rom = format!("roms/snes/{stem}.sfc");
        t.put(1, &rom, b"rom");
        let name = format!("{stem}.sfc");
        let r = t.go(&t.plan(&name, true).unwrap(), &Cards);
        assert_eq!(r.is_ok(), fits, "{} {r:?}", stem.len());
        assert_eq!((t.read(1, &rom).is_none(), t.read(2, &rom).is_some()), (fits, fits), "{}", stem.len());
        assert!(!cardjob::pending(t.root(2)));
        if fits {
            // a number does not fit in the longest one: refused, and nothing changes
            t.put(1, &rom, b"rom");
            let r = t.go(&t.plan(&name, true).unwrap(), &Cards);
            assert!(r.is_ok() || r == Err(JobError::Taken), "{r:?}");
            assert_eq!(t.read(1, &rom).is_some(), r.is_err());
            assert!(!cardjob::pending(t.root(2)) && t.read(2, &rom).unwrap() == b"rom");
        }
        let _ = fs::remove_file(t.root(1).dir.join(&rom));
    }
}

/// A card with no room left, told in time and not told.
#[test]
fn a_full_card_loses_nothing() {
    struct Lies;
    impl Disk for Lies {
        fn room(&self, _: &Path) -> io::Result<Room> {
            Ok(Room { free: 1 << 40, fat32: false })
        }
    }
    let Some(t) = cards("full") else { return };
    let rom: Vec<u8> = (0..40u32 << 18).flat_map(|n| n.to_le_bytes()).collect();
    t.put(1, "roms/snes/Game.sfc", &rom);
    t.put(1, "saves/snes/Game.srm", b"progress");
    t.put(2, "saves/snes/Game.srm", b"of card 2");
    let fill = t.root(2).dir.join("fill");
    let f = fs::File::create(&fill).unwrap();
    let mut left = t.free(2).saturating_sub(20 << 20);
    let block = vec![7u8; 1 << 20];
    while left > 0 {
        let n = left.min(1 << 20);
        io::Write::write_all(&mut &f, &block[..n as usize]).unwrap();
        left -= n;
    }
    f.sync_all().unwrap();
    let p = t.plan("Game.sfc", true).unwrap();
    assert!(matches!(t.go(&p, &Cards), Err(JobError::NoRoom(_))));
    let r = t.go(&p, &Lies);
    assert!(matches!(r, Err(JobError::To(io::ErrorKind::StorageFull))), "{r:?}");
    assert_eq!(t.read(1, "roms/snes/Game.sfc").unwrap(), rom);
    assert_eq!((t.read(1, "saves/snes/Game.srm").unwrap(), t.read(2, "saves/snes/Game.srm").unwrap()), (b"progress".to_vec(), b"of card 2".to_vec()));
    assert!(!cardjob::pending(t.root(2)) && t.free(2) > 15 << 20);
    drop(f);
    fs::remove_file(fill).unwrap();
    t.go(&p, &Cards).unwrap();
    assert!(t.read(2, "roms/snes/Game.sfc").unwrap() == rom && t.read(2, "saves/snes/Game.srm").unwrap() == b"progress");
}

// ---- the power goes, for real ----

const OWN: [&str; 4] = ["roms/snes/Game.sfc", "saves/snes/Game.srm", "states/snes/Game.state1", "states/snes/Game.state1.png"];

fn bytes(f: &str) -> Vec<u8> {
    f.bytes().cycle().take(if f.starts_with("roms") { 3_000_000 } else { 9_000 }).collect()
}

/// Resets the machine at the step `at`, with nothing more written.
struct Power {
    at: usize,
    n: Cell<usize>,
}

impl Disk for Power {
    fn step(&self, s: Step) -> io::Result<()> {
        if self.n.replace(self.n.get() + 1) == self.at {
            println!("POWER OFF at {} {s:?}", self.at);
            fs::write("/proc/sysrq-trigger", "b").unwrap();
            std::thread::sleep(std::time::Duration::from_secs(60));
        }
        Ok(())
    }
}

/// `LUME_TEST_COPY=1`: the machine stops right after a save with folders of its own was copied, the moment
/// before the player's choice of an older save replaces it. The next start must find the copy whole.
#[test]
fn a_real_cut_after_a_kept_copy() {
    const FILES: [&str; 3] = ["ppsspp/PSP/SAVEDATA/ABCD00001DATA00/DATA.BIN", "ppsspp/PSP/SAVEDATA/ABCD00001DATA00/PARAM.SFO", "ppsspp/PSP/SAVEDATA/ABCD00001SYS/A long name of a file.bin"];
    let (Some(t), Ok(cut), Some(_)) = (cards("copy"), std::env::var("LUME_TEST_CUT"), std::env::var_os("LUME_TEST_COPY")) else { return };
    for n in [1, 2] {
        let set = SaveSet::of_files(&t.root(n).dir.join("saves"), "psp", "Game", FILES.iter().map(PathBuf::from).collect());
        if cut != "after" {
            FILES.iter().for_each(|f| t.put(n, &format!("saves/psp/{f}"), &bytes(f)));
            unsafe { libc::sync() };
            assert!(matches!(set.backup(STAMP), Ok(Backup::Copied(_))));
            continue;
        }
        let kept = set.list();
        assert_eq!(kept.len(), 1, "card {n}");
        let whole = |f: &&str| kept[0].files().unwrap().iter().any(|p| p.ends_with(f) && fs::read(p).unwrap() == bytes(f));
        assert!(FILES.iter().all(|f| whole(&f)), "card {n}");
    }
    if cut != "after" {
        println!("POWER OFF after the copies");
        fs::write("/proc/sysrq-trigger", "b").unwrap();
        std::thread::sleep(std::time::Duration::from_secs(60));
    }
}

/// `LUME_TEST_CUT=N` moves (or, with `LUME_TEST_REMOVE`, deletes) a game and cuts at the step N; the next
/// start of the machine runs it with `after`. "ALL DONE" says that N was after the last step.
#[test]
fn a_real_cut() {
    let (Some(t), Ok(cut), None) = (cards("cut"), std::env::var("LUME_TEST_CUT"), std::env::var_os("LUME_TEST_COPY")) else { return };
    let remove = std::env::var_os("LUME_TEST_REMOVE").is_some();
    if let Ok(at) = cut.parse() {
        for f in OWN {
            t.put(1, f, &bytes(f));
        }
        t.put(2, "saves/snes/Game.srm", b"of card 2");
        fs::write("/proc/sys/vm/drop_caches", "1").unwrap();
        unsafe { libc::sync() };
        let disk = Power { at, n: Cell::new(0) };
        if remove {
            let files = gamefiles::removal(&t.one.root, &t.game("snes", "Game.sfc"), true, &[]).unwrap();
            cardjob::remove(&t.one.root, &files, &disk).unwrap();
        } else {
            t.go(&t.plan("Game.sfc", true).unwrap(), &disk).unwrap();
        }
        println!("ALL DONE");
        return;
    }
    let found = cardjob::recover(&t.roots(), &Cards);
    let has = |n: u8| -> BTreeMap<&str, bool> { OWN.iter().map(|f| (*f, t.read(n, f).is_some_and(|b| b == bytes(f)))).collect() };
    let (one, two) = (has(1), has(2));
    println!("found {found:?}\n1 {one:?}\n2 {two:?}");
    if remove {
        assert!(!cardjob::pending(t.root(1)) && !cardjob::pending(t.root(2)));
        // the save is there, or went before the cut: a cut of the first steps leaves the whole game
        assert!(one["roms/snes/Game.sfc"] <= one["saves/snes/Game.srm"]);
        return;
    }
    let whole = |m: &BTreeMap<&str, bool>| m.values().all(|x| *x);
    assert!(whole(&one) || whole(&two), "whole on one card");
    assert!(!cardjob::pending(t.root(1)) && !cardjob::pending(t.root(2)));
    if !whole(&two) {
        assert_eq!(t.read(2, "saves/snes/Game.srm").unwrap(), b"of card 2");
    } else {
        assert!(!one["roms/snes/Game.sfc"], "a finished move leaves no original");
        let kept = SaveSet::of_content(&t.root(2).dir.join("saves"), "snes", "Game").list();
        assert!(kept.iter().any(|c| c.files().unwrap().iter().any(|f| fs::read(f).unwrap() == b"of card 2")), "the save of before is kept");
    }
}
