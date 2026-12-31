//! The index over two cards (second-card 2.3): card 2 on its own, absent, refused, gone in the
//! middle and back; card 1 exactly as before.

use std::collections::BTreeMap;
use std::fs;
use std::path::{Path, PathBuf};
use std::process::{Command, Output};

use image::{ImageFormat, Rgb, RgbImage};
use lume_core::catalog::Catalog;
use lume_core::gameid::Card;
use lume_core::testdir::{repo_catalog, repo_share, TestDir};
use lume_index::card2::Card2;
use lume_index::index::{read_gen, Index, FLAG_FAVORITE, NO_THUMB};
use lume_index::merge::merge;
use lume_index::{update_all, Ctx, DEFAULT_TILE};

struct Cards {
    dir: TestDir,
}

impl Cards {
    /// Card 1 with two SNES games, card 2 mounted (its folder) with one of them, another and a NES
    /// game.
    fn new(name: &str) -> Cards {
        let c = Cards { dir: TestDir::new(&format!("lume-cards-{name}")) };
        c.game(Card::One, "snes/Game A.sfc");
        c.game(Card::One, "snes/Game C.sfc");
        c.game(Card::Two, "snes/GAME A.SFC");
        c.game(Card::Two, "snes/Jogo Ação.sfc");
        c.game(Card::Two, "nes/Game N.nes");
        c.slot("ready", "1");
        c
    }

    fn root(&self, card: Card) -> PathBuf {
        self.dir.join(if card == Card::One { "storage" } else { "storage2" })
    }

    fn game(&self, card: Card, rel: &str) {
        let p = self.root(card).join("roms").join(rel);
        fs::create_dir_all(p.parent().unwrap()).unwrap();
        fs::write(p, rel).unwrap();
    }

    fn cover(&self, game: &str, rgb: [u8; 3]) {
        let dir = self.root(Card::Two).join("roms/snes");
        fs::create_dir_all(dir.join("images")).unwrap();
        RgbImage::from_pixel(20 + rgb[0] as u32 % 7, 20, Rgb(rgb)).save_with_format(dir.join(format!("images/{game}.png")), ImageFormat::Png).unwrap();
    }

    fn slot(&self, slot: &str, count: &str) {
        let d = self.dir.join("run/card");
        fs::create_dir_all(&d).unwrap();
        fs::write(d.join("state"), format!("version 1\nslot2 {slot}\nslot2-id 3f9c0a17be52d846 {count}\npid 1\n")).unwrap();
    }

    fn ctx(&self, card: Card) -> Ctx {
        Ctx { storage: self.root(card), catalog: Catalog::load(&repo_catalog()).unwrap(), tile: DEFAULT_TILE }
    }

    fn open(&self) -> Result<Card2, String> {
        Card2::open(&self.dir.join("run/card"), self.ctx(Card::Two))
    }

    fn run(&self, args: &[&str]) -> Output {
        self.run_as(Path::new(env!("CARGO_BIN_EXE_lume-index")), args)
    }

    fn run_as(&self, program: &Path, args: &[&str]) -> Output {
        Command::new(program)
            .args(args)
            .env("LUME_STORAGE", self.root(Card::One))
            .env("LUME_STORAGE2", self.root(Card::Two))
            .env("LUME_CATALOG", repo_catalog())
            .env("LUME_SHARE", repo_share())
            .env("LUME_RUN", self.dir.join("run"))
            .output()
            .unwrap()
    }

    fn ok(&self, args: &[&str]) -> Output {
        let o = self.run(args);
        assert!(o.status.success(), "{args:?}: {}", String::from_utf8_lossy(&o.stderr));
        o
    }

    fn index(&self, card: Card, id: &str) -> Index {
        Index::read(&self.ctx(card).index_path(id)).unwrap()
    }

    fn gen(&self, card: Card) -> u64 {
        read_gen(&self.ctx(card).gen_path())
    }

    /// Every file of a card with its content, but the lock (always empty).
    fn files(&self, card: Card) -> BTreeMap<String, Vec<u8>> {
        fn walk(dir: &Path, root: &Path, out: &mut BTreeMap<String, Vec<u8>>) {
            for e in fs::read_dir(dir).unwrap().flatten() {
                let rel = e.path().strip_prefix(root).unwrap().to_string_lossy().into_owned();
                if e.path().is_dir() {
                    out.insert(format!("{rel}/"), Vec::new());
                    walk(&e.path(), root, out);
                } else {
                    out.insert(rel, fs::read(e.path()).unwrap());
                }
            }
        }
        let mut out = BTreeMap::new();
        if self.root(card).exists() {
            walk(&self.root(card), &self.root(card), &mut out);
        }
        out
    }
}

fn err(o: &Output) -> String {
    String::from_utf8_lossy(&o.stderr).into_owned()
}

#[test]
fn each_card_keeps_its_own_index() {
    let c = Cards::new("own");
    let (one, two) = (c.files(Card::One), c.files(Card::Two));
    c.ok(&[]);
    assert_eq!(c.files(Card::Two), two, "card 1 is the default and touches nothing of card 2");
    let one_done = c.files(Card::One);
    assert_ne!(one_done, one);
    let o = c.ok(&["--card", "2"]);
    assert!(err(&o).contains("card2 scan systems="), "{}", err(&o));
    assert!(!err(&o).contains("lume-index: scan "), "the self-test reads card 1's line only: {}", err(&o));
    assert_eq!(c.files(Card::One), one_done, "card 2's scan touches nothing of card 1");
    assert_eq!((c.index(Card::Two, "snes").len(), c.index(Card::Two, "nes").len()), (2, 1));
    assert!(fs::read_to_string(c.root(Card::Two).join("roms/snes/gamelist.xml")).unwrap().contains("Jogo Ação.sfc"));
    // no folder and no index for the systems card 2 does not have
    assert!(!c.root(Card::Two).join("roms/psx").exists() && !c.ctx(Card::Two).index_path("psx").exists());
    // a second scan has nothing to do
    let (done, gen) = (c.files(Card::Two), c.gen(Card::Two));
    assert_eq!(gen, 1);
    c.ok(&["--card", "2"]);
    assert_eq!(c.files(Card::Two), done);

    // one list: the copy right after card 1's, a system only on card 2 there
    let (a, b) = (c.index(Card::One, "snes"), c.index(Card::Two, "snes"));
    let list: Vec<(String, bool)> = merge(Some(&a), Some(&b)).iter().map(|r| (r.id("snes", Some(&a), Some(&b)).unwrap().to_string(), r.repeated)).collect();
    assert_eq!(
        list,
        [("snes/Game A.sfc".to_string(), true), ("2:snes/GAME A.SFC".into(), true), ("snes/Game C.sfc".into(), false), ("2:snes/Jogo Ação.sfc".into(), false)]
    );
    let nes = c.index(Card::Two, "nes");
    assert_eq!(merge(Index::read(&c.ctx(Card::One).index_path("nes")).ok().as_ref(), Some(&nes)).len(), 1);

    // the folder removed on the card: the system leaves the list
    fs::remove_dir_all(c.root(Card::Two).join("roms/nes")).unwrap();
    c.ok(&["--card", "2"]);
    assert_eq!(c.index(Card::Two, "nes").len(), 0);
    assert!(!c.root(Card::Two).join("roms/nes").exists());
}

/// The files card 1 gets are the same bytes whatever is in slot 2. With an older lume-index in
/// LUME_INDEX_BASE (`cargo test --config 'env.LUME_INDEX_BASE="<path>"'`), also the bytes and the
/// output of that one.
#[test]
fn one_card_is_byte_for_byte_the_same() {
    let make = |name: &str| {
        let c = Cards::new(name);
        // the same dates on every copy: they are in the index's hash
        let t = std::time::UNIX_EPOCH + std::time::Duration::from_secs(1_700_000_000);
        for f in ["Game A.sfc", "Game C.sfc"] {
            fs::File::options().write(true).open(c.root(Card::One).join("roms/snes").join(f)).unwrap().set_modified(t).unwrap();
        }
        // a gamelist that is complete, so it is not written and keeps its date
        let gl = c.root(Card::One).join("roms/snes/gamelist.xml");
        fs::write(&gl, "<?xml version=\"1.0\"?>\n<gameList>\n<game><path>./Game C.sfc</path><name>A First</name><favorite>true</favorite></game>\n<game><path>./Game A.sfc</path><name>Game A</name></game>\n</gameList>\n").unwrap();
        fs::File::options().write(true).open(&gl).unwrap().set_modified(t).unwrap();
        c
    };
    let alone = make("bytes-alone");
    fs::remove_dir_all(alone.root(Card::Two)).unwrap();
    fs::remove_dir_all(alone.dir.join("run/card")).unwrap();
    let o = alone.ok(&["--progress"]);
    let both = make("bytes-both");
    both.ok(&["--card", "all"]);
    assert!(alone.files(Card::One) == both.files(Card::One));
    if let Some(base) = std::env::var_os("LUME_INDEX_BASE") {
        let old = make("bytes-old");
        let was = old.run_as(Path::new(&base), &["--progress"]);
        assert!(was.status.success(), "{}", err(&was));
        assert!(alone.files(Card::One) == old.files(Card::One));
        assert_eq!(was.stdout, o.stdout);
        // the closing line has the time it took
        let line = |o: &Output| err(o).split(' ').filter(|w| !w.starts_with("ms=")).collect::<Vec<_>>().join(" ");
        assert_eq!(line(&was), line(&o));
        eprintln!("compared with {}", base.to_string_lossy());
    }
    assert!(!alone.root(Card::Two).exists());
    // the output too: the numbers of the progress and the closing line
    let out = String::from_utf8_lossy(&o.stdout).into_owned();
    let n = out.lines().count() - 1;
    assert!(n > 20 &&out.starts_with(&format!("progress 0 {n} ")) && out.ends_with(&format!("progress {n} {n} \n")), "{out}");
    assert!(err(&o).contains(&format!("scan systems={n} games=2 added=0 failed=0 ms=")), "{}", err(&o));
    // the order of the merged list is the index's
    let i = alone.index(Card::One, "snes");
    assert_eq!(merge(Some(&i), None).iter().map(|r| i.path(r.at as usize)).collect::<Vec<_>>(), ["Game C.sfc", "Game A.sfc"]);
}

#[test]
fn a_card_that_is_not_ready_is_an_error_and_nothing_is_written() {
    let c = Cards::new("notready");
    let before = (c.files(Card::One), c.files(Card::Two));
    for slot in ["absent", "mounting", "checking", "refused damaged", "ejecting", "safe", "gone", "failed write"] {
        c.slot(slot, "1");
        for args in [
            &["--card", "2"][..],
            &["--touch", "snes", "Game A.sfc", "--card", "2", "--core", "snes9x", "--slots", "1"],
            &["--favorite", "snes", "Game A.sfc", "--card", "2", "on"],
        ] {
            let o = c.run(args);
            assert_eq!(o.status.code(), Some(1), "{slot}: {args:?}");
            assert!(err(&o).contains(&format!("card 2 is not ready: {slot}")), "{}", err(&o));
        }
        assert_eq!((c.files(Card::One), c.files(Card::Two)), before, "{slot}");
    }
    // no service at all, and a ready card whose folder is not there
    fs::remove_file(c.dir.join("run/card/state")).unwrap();
    assert_eq!(c.run(&["--card", "2"]).status.code(), Some(1));
    c.slot("ready", "1");
    fs::remove_dir_all(c.root(Card::Two)).unwrap();
    assert_eq!(c.run(&["--card", "2"]).status.code(), Some(1));
    assert!(!c.root(Card::Two).exists(), "no folder is made under an absent card");
    // both cards asked: card 1 alone is a success
    c.slot("absent", "1");
    c.ok(&["--card", "all"]);
    assert_eq!(c.index(Card::One, "snes").len(), 2);
    assert!(!c.root(Card::Two).exists());
}

#[test]
fn the_command_line_of_a_game() {
    let c = Cards::new("touch");
    c.ok(&["--card", "all"]);
    let one = c.files(Card::One);
    // exactly what lume-run sends for a game of card 2
    c.ok(&["--touch", "snes", "Jogo Ação.sfc", "--card", "2", "--core", "snes9x", "--slots", "1,auto"]);
    c.ok(&["--touch", "snes", "Jogo Ação.sfc", "--card", "2", "--code", "T-0000G", "--code-slots", "10"]);
    let codes = c.root(Card::Two).join("system/lume/codes/snes.toml");
    assert_eq!(fs::read_to_string(codes).unwrap(), "[\"Jogo Ação.sfc\"]\nstates = \"T-0000G\"\nslots = 10\n");
    assert!(!c.root(Card::One).join("system/lume/codes").exists());
    c.ok(&["--favorite", "snes", "Jogo Ação.sfc", "--card", "2", "on"]);
    assert_eq!(c.files(Card::One), one);
    let g = c.index(Card::Two, "snes").games().into_iter().find(|g| g.path == "Jogo Ação.sfc").unwrap();
    assert_eq!((g.playcount, g.flags & FLAG_FAVORITE), (2, FLAG_FAVORITE));
    assert!(g.lastplayed > 0);
    assert!(fs::read_to_string(c.root(Card::Two).join("system/lume/states/snes.toml")).unwrap().contains("snes9x"));
    assert_eq!(c.gen(Card::Two), 4);
    // the game of the same name on card 1, with and without the card
    c.ok(&["--touch", "snes", "Game A.sfc", "--card", "1"]);
    c.ok(&["--touch", "snes", "Game A.sfc"]);
    assert_eq!(c.index(Card::One, "snes").game(0).playcount, 2);
    assert_eq!(c.index(Card::Two, "snes").game(0).playcount, 0);
    for bad in [
        &["--card", "3"][..],
        &["--card"],
        &["--touch", "snes", "x", "--card", "all"],
        &["--touch", "snes", "x", "--card", "2", "--core", "y"],
        &["--favorite", "snes", "x", "--card", "2"],
        &["--favorite", "snes", "x", "--card", "2", "maybe"],
    ] {
        assert_eq!(c.run(bad).status.code(), Some(2), "{bad:?}");
    }
    // the progress goes over both cards
    let out = String::from_utf8(c.ok(&["--card", "all", "--progress", "snes", "nes"]).stdout).unwrap();
    let steps: Vec<&str> = out.lines().map(|l| l.trim_end()).collect();
    assert_eq!(steps.len(), 6);
    assert!(steps[0].starts_with("progress 0 4 ") && steps[3].starts_with("progress 2 4 "), "{out}");
    assert_eq!(steps[5], "progress 4 4");
}

#[test]
fn a_card_gone_in_the_middle_stops_the_scan() {
    let c = Cards::new("gone");
    let done = c.ctx(Card::One);
    for (_, r) in update_all(&done, &[], false, |_, _, _| {}) {
        r.unwrap();
    }
    let one = c.files(Card::One);
    let ids = ["nes".to_string(), "snes".to_string()];
    // each way a card leaves before the second system: its state, another card, its folder
    let ways: [(&str, fn(&Cards)); 3] = [
        ("gone", |c| c.slot("gone", "1")),
        ("another mount", |c| c.slot("ready", "2")),
        ("no folder", |c| fs::rename(c.root(Card::Two), c.dir.join("out")).unwrap()),
    ];
    for (way, leave) in ways {
        c.slot("ready", "1");
        fs::remove_dir_all(c.root(Card::Two).join("system")).ok();
        let card = c.open().unwrap();
        let (mut asked, mut second) = (0, String::new());
        let r = card.update(&ids, false, |i, _, id| {
            asked += 1;
            if i == 1 {
                second = id.to_string();
                leave(&c);
            }
        });
        assert!(r.is_err(), "{way}");
        assert_eq!(asked, 2, "{way}: the scan ends there");
        if way == "no folder" {
            assert!(!c.root(Card::Two).exists(), "nothing is made where the card was");
            fs::rename(c.dir.join("out"), c.root(Card::Two)).unwrap();
        }
        assert!(!c.ctx(Card::Two).index_path(&second).exists(), "{way}: no index of what was not read");
        assert_eq!(c.gen(Card::Two), 0, "{way}");
        assert_eq!(c.files(Card::One), one, "{way}: card 1 untouched");
        // the same object never writes on the card that came after
        assert!(card.touch("snes", "GAME A.SFC", 5).is_err() || way == "no folder");
    }
    // back again: the scan finishes the rest
    c.slot("ready", "3");
    c.ok(&["--card", "2"]);
    assert_eq!((c.index(Card::Two, "snes").len(), c.index(Card::Two, "nes").len()), (2, 1));
}

#[test]
fn an_unreadable_folder_or_cover_never_makes_a_shorter_list() {
    use std::os::unix::fs::PermissionsExt;
    if unsafe { libc::geteuid() } == 0 {
        return; // root reads everything
    }
    let c = Cards::new("unread");
    c.game(Card::Two, "snes/sub/Game S.sfc");
    c.cover("a", [200, 10, 10]);
    fs::write(c.root(Card::Two).join("roms/snes/gamelist.xml"), "<gameList><game><path>./GAME A.SFC</path><name>Game A</name><image>./images/a.png</image><favorite>true</favorite></game></gameList>").unwrap();
    let mode = |rel: &str, m: u32| fs::set_permissions(c.root(Card::Two).join("roms/snes").join(rel), fs::Permissions::from_mode(m)).unwrap();
    // a cover the card does not read: the game is listed, and the next scan tries again
    mode("images/a.png", 0);
    c.ok(&["--card", "2"]);
    assert_eq!((c.index(Card::Two, "snes").len(), c.index(Card::Two, "snes").game(0).thumb), (3, NO_THUMB));
    mode("images/a.png", 0o644);
    c.ok(&["--card", "2"]);
    assert_ne!(c.index(Card::Two, "snes").game(0).thumb, NO_THUMB);
    // a folder or the gamelist: the system fails, the others go on, the old index stays
    let before = c.files(Card::Two);
    for (rel, back) in [("sub", 0o755), ("gamelist.xml", 0o644)] {
        mode(rel, 0);
        let o = c.run(&["--card", "2", "--force"]);
        mode(rel, back);
        assert_eq!(o.status.code(), Some(1), "{rel}");
        assert!(err(&o).contains("failed=1") && err(&o).contains("nes=1"), "{}", err(&o));
        assert_eq!(c.files(Card::Two), before, "{rel}");
    }
}

#[test]
fn a_broken_gamelist_of_card_2_is_left_alone() {
    let c = Cards::new("broken");
    let gl = c.root(Card::Two).join("roms/snes/gamelist.xml");
    fs::write(&gl, "<gameList><game><path>./GAME").unwrap();
    c.ok(&["--card", "2"]);
    assert_eq!(fs::read_to_string(&gl).unwrap(), "<gameList><game><path>./GAME");
    let i = c.index(Card::Two, "snes");
    assert_eq!((0..i.len()).map(|n| i.name(n)).collect::<Vec<_>>(), ["GAME A", "Jogo Ação"]);
    // a favourite cannot be kept there: an error, the file as it was
    assert_eq!(c.run(&["--favorite", "snes", "GAME A.SFC", "--card", "2", "on"]).status.code(), Some(1));
    assert_eq!(fs::read_to_string(&gl).unwrap(), "<gameList><game><path>./GAME");
}

#[test]
fn a_bad_list_comes_back_on_its_own_card_and_says_so() {
    let c = Cards::new("prev");
    c.ok(&["--card", "all"]);
    c.ok(&["--favorite", "snes", "GAME A.SFC", "--card", "2", "on"]);
    c.ok(&["--favorite", "snes", "Game A.sfc", "on"]);
    c.ok(&["--touch", "snes", "GAME A.SFC", "--card", "2"]);
    c.ok(&["--touch", "snes", "Game A.sfc"]);
    for (card, other, args, word) in [(Card::Two, Card::One, &["--card", "2"][..], "card2 list snes: "), (Card::One, Card::Two, &[], "list snes: ")] {
        let dir = c.root(card).join("roms/snes");
        let rest = c.files(other);
        fs::write(dir.join("gamelist.xml"), [0u8, 255, 7]).unwrap();
        fs::remove_file(c.dir.join("run/logs/events.pending")).unwrap();
        c.ok(args);
        assert_eq!(c.files(other), rest);
        assert_eq!(fs::read(dir.join("gamelist.xml.bad")).unwrap(), [0u8, 255, 7]);
        assert_eq!(fs::read(dir.join("gamelist.xml")).unwrap(), fs::read(dir.join("gamelist.xml.prev")).unwrap());
        assert_eq!(c.index(card, "snes").game(0).flags & FLAG_FAVORITE, FLAG_FAVORITE);
        let events = fs::read_to_string(c.dir.join("run/logs/events.pending")).unwrap();
        let line = events.lines().find(|l| l.contains(" index FAIL ")).unwrap();
        assert!(line.ends_with(&format!(" index FAIL {word}unreadable, the version before is back; the bad one is gamelist.xml.bad")), "{line}");
        assert_eq!(events.matches(" index FAIL ").count(), 1);
    }
}

/// The thumbnails are written before the index: a card that leaves between them has an index with
/// no cover, not with another game's.
#[test]
fn a_cut_between_covers_and_index_shows_no_wrong_cover() {
    let c = Cards::new("cut");
    c.cover("a", [200, 10, 10]);
    c.cover("b", [10, 200, 10]);
    fs::write(
        c.root(Card::Two).join("roms/snes/gamelist.xml"),
        "<gameList><game><path>./GAME A.SFC</path><name>Game A</name><image>./images/a.png</image></game><game><path>./Jogo Ação.sfc</path><name>Jogo</name><image>./images/b.png</image></game></gameList>",
    )
    .unwrap();
    c.ok(&["--card", "2"]);
    let done = fs::read(c.ctx(Card::Two).index_path("snes")).unwrap();
    // the index cannot be written the second time: a folder is in the place of the thumbnails' keys
    let keys = c.ctx(Card::Two).thumbs_dir().join("snes.keys");
    fs::remove_file(&keys).unwrap();
    fs::create_dir(&keys).unwrap();
    fs::remove_file(c.root(Card::Two).join("roms/snes/images/a.png")).unwrap();
    assert_eq!(c.run(&["--card", "2"]).status.code(), Some(1));
    let i = c.index(Card::Two, "snes");
    assert_eq!(i.len(), 2);
    assert!(i.games().iter().all(|g| g.thumb == NO_THUMB));
    fs::remove_dir(&keys).unwrap();
    c.cover("a", [200, 10, 10]);
    c.ok(&["--card", "2"]);
    assert!(c.index(Card::Two, "snes").games().iter().all(|g| g.thumb != NO_THUMB));
    assert_eq!(fs::read(c.ctx(Card::Two).index_path("snes")).unwrap().len(), done.len());
}
