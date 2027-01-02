//! The launcher's lists over two cards (second-card 2.3): the loading layer, not the drawing.

mod common;

use std::collections::BTreeMap;
use std::fs;
use std::path::PathBuf;
use std::sync::Arc;
use std::time::{Duration, Instant};

use common::press;
use image::{ImageFormat, Rgb, RgbImage};
use lume_core::catalog::Catalog;
use lume_core::gameid::Card;
use lume_core::testdir::TestDir;
use lume_index::card2::Card2;
use lume_ui::app::{App, DockItem, Ev, Exit, Screen};
use lume_ui::input::Action;
use lume_ui::library::{Card2Lists, Library};
use lume_ui::system::FakeSystem;

struct Cards {
    dir: TestDir,
    catalog: Catalog,
}

impl Cards {
    /// SNES on both cards with "Game B" repeated, NES only on card 2.
    fn new(name: &str) -> Cards {
        let c = Cards { dir: TestDir::new(&format!("lume-ui-cards-{name}")), catalog: common::catalog() };
        for g in ["snes/Game A.sfc", "snes/Game B.sfc", "snes/Game D.sfc"] {
            c.game("storage", g);
        }
        for g in ["snes/GAME B.sfc", "snes/Game C.sfc", "nes/Game N.nes"] {
            c.game("storage2", g);
        }
        let images = c.dir.join("storage2/roms/snes/images");
        fs::create_dir_all(&images).unwrap();
        RgbImage::from_pixel(8, 8, Rgb([255, 0, 0])).save_with_format(images.join("c.png"), ImageFormat::Png).unwrap();
        fs::write(
            c.dir.join("storage2/roms/snes/gamelist.xml"),
            "<gameList><game><path>./Game C.sfc</path><name>Game C</name><image>./images/c.png</image></game></gameList>",
        )
        .unwrap();
        c.slot("ready", 1);
        common::index(&c.dir, &c.catalog);
        c.scan2();
        c
    }

    fn game(&self, card: &str, rel: &str) {
        let p = self.dir.join(card).join("roms").join(rel);
        fs::create_dir_all(p.parent().unwrap()).unwrap();
        fs::write(p, rel).unwrap();
    }

    fn service(&self) -> PathBuf {
        self.dir.join("run-card")
    }

    fn slot(&self, slot: &str, count: u32) {
        fs::create_dir_all(self.service()).unwrap();
        fs::write(self.service().join("state"), format!("version 1\nslot2 {slot}\nslot2-id 3f9c0a17be52d846 {count}\npid 1\n")).unwrap();
    }

    fn card2(&self) -> Card2 {
        let ctx = lume_index::Ctx { storage: self.dir.join("storage2"), catalog: self.catalog.clone(), tile: lume_index::DEFAULT_TILE };
        Card2::open(&self.service(), ctx).unwrap()
    }

    fn scan2(&self) {
        for (_, r) in self.card2().update(&[], false, |_, _, _| {}).unwrap() {
            r.unwrap();
        }
    }

    fn lists(&self) -> Option<Arc<Card2Lists>> {
        Card2Lists::load(&self.service(), &self.dir.join("storage2"), &self.catalog).map(Arc::new)
    }

    fn app(&self) -> App<FakeSystem> {
        let mut a = App::new(common::paths(&self.dir), self.catalog.clone(), common::runners(), "aarch64", FakeSystem::default());
        a.card_run = self.service();
        a
    }

    /// With the lists of card 2 in.
    fn app2(&self) -> App<FakeSystem> {
        let mut a = self.app();
        assert!(a.handle(Ev::Card2(self.lists())));
        a
    }

    fn launch_file(&self) -> String {
        fs::read_to_string(self.dir.join("run/launch")).or_else(|_| fs::read_to_string(self.dir.join("run/lume/launch"))).unwrap()
    }
}

/// The rows of a system: `card:path`, `*` when repeated.
fn rows(l: &Library, sys: &str) -> Vec<String> {
    let s = l.system_index(sys).unwrap();
    l.games_of(s).into_iter().map(|r| format!("{}:{}{}", l.card(r).name(), l.path(r), if l.repeated(r) { "*" } else { "" })).collect()
}

fn systems(l: &Library) -> Vec<&str> {
    l.systems.iter().map(|s| s.id.as_str()).collect()
}

fn focused(a: &App<FakeSystem>) -> String {
    let g = a.grid.as_ref().unwrap();
    let r = g.items[g.focus];
    format!("{}:{}", a.lib.card(r).name(), a.lib.path(r))
}

#[test]
fn both_cards_in_one_library() {
    let c = Cards::new("library");
    let card = c.dir.join("storage/system/lume");
    let mut l = Library::load(&card, &c.catalog);
    assert_eq!((systems(&l), rows(&l, "snes")), (vec!["snes"], vec!["1:Game A.sfc".to_string(), "1:Game B.sfc".into(), "1:Game D.sfc".into()]));
    assert!(l.card2().is_none());
    l.set_card2(c.lists(), &c.catalog);
    assert_eq!(systems(&l), ["nes", "snes"]);
    assert_eq!(rows(&l, "snes"), ["1:Game A.sfc", "1:Game B.sfc*", "2:GAME B.sfc*", "2:Game C.sfc", "1:Game D.sfc"]);
    assert_eq!(rows(&l, "nes"), ["2:Game N.nes"]);
    // the card is part of who the game is
    assert!(l.find(Card::One, "snes", "Game C.sfc").is_none());
    let g = l.find(Card::Two, "snes", "Game C.sfc").unwrap();
    assert_eq!(l.id(g).unwrap().to_string(), "2:snes/Game C.sfc");
    assert_eq!(l.find_key(&l.key(g)), Some(g));
    // its cover is read from the card, and not from another file in its place
    assert_eq!(l.thumb(g).unwrap().pixels.len(), lume_index::DEFAULT_TILE.pixel_bytes());
    let bin = c.dir.join("storage2/system/lume/cache/thumbs/snes.bin");
    let bytes = fs::read(&bin).unwrap();
    fs::write(&bin, &bytes[..bytes.len() - 1]).unwrap();
    assert!(l.thumb(g).is_none());
    // out again: card 1 as it was
    l.set_card2(None, &c.catalog);
    assert_eq!((systems(&l), rows(&l, "snes").len()), (vec!["snes"], 3));
}

#[test]
fn a_card_that_is_not_ready_has_no_lists() {
    let c = Cards::new("notready");
    for s in ["absent", "refused damaged", "ejecting", "safe", "gone"] {
        c.slot(s, 1);
        assert!(c.lists().is_none(), "{s}");
    }
    c.slot("ready", 2);
    assert!(c.lists().is_some());
}

#[test]
fn favorites_and_recents_of_both_cards() {
    let c = Cards::new("favorites");
    let one = lume_index::Ctx { storage: c.dir.join("storage"), catalog: c.catalog.clone(), tile: lume_index::DEFAULT_TILE };
    for g in ["Game B.sfc", "Game D.sfc"] {
        lume_index::set_favorite(&one, "snes", g, true).unwrap();
    }
    // the copy has a name that sorts far from its card 1 copy
    let gl = c.dir.join("storage2/roms/snes/gamelist.xml");
    fs::write(&gl, fs::read_to_string(&gl).unwrap().replace("<name>GAME B</name>", "<name>Zzz</name>")).unwrap();
    for (sys, g) in [("snes", "GAME B.sfc"), ("snes", "Game C.sfc"), ("nes", "Game N.nes")] {
        c.card2().set_favorite(sys, g, true).unwrap();
    }
    lume_index::touch(&one, "snes", "Game A.sfc", 1_700_000_100).unwrap();
    c.card2().touch("nes", "Game N.nes", 1_700_000_200).unwrap();
    let mut l = Library::load(&c.dir.join("storage/system/lume"), &c.catalog);
    l.set_card2(c.lists(), &c.catalog);
    let show = |v: Vec<lume_ui::library::GameRef>| -> Vec<String> { v.into_iter().map(|r| format!("{}:{}", l.card(r).name(), l.path(r))).collect() };
    assert_eq!(show(l.favorites()), ["1:Game B.sfc", "2:GAME B.sfc", "2:Game C.sfc", "1:Game D.sfc", "2:Game N.nes"]);
    assert_eq!(show(l.recents(10)), ["2:Game N.nes", "1:Game A.sfc"]);
}

/// A game of card 2 is opened with its card and that card's folders, the one of the same name on
/// card 1 as before.
#[test]
fn a_game_is_opened_with_its_card() {
    let c = Cards::new("launch");
    let open = |down: usize| {
        let mut a = c.app2();
        a.focus_game("snes", "Game B.sfc").unwrap();
        for _ in 0..down {
            press(&mut a, Action::Right);
        }
        press(&mut a, Action::A);
        press(&mut a, Action::A);
        assert_eq!(a.exit, Some(Exit::Launch));
        a.current_state().save(&a.runtime).unwrap();
        c.launch_file()
    };
    let one = open(0);
    assert!(!one.contains("card="), "{one}");
    assert!(one.contains("\npath=Game B.sfc\n") && !one.contains("storage2"), "{one}");
    let two = open(1);
    assert!(two.contains("\ncard=2\n") && two.contains("\npath=GAME B.sfc\n"), "{two}");
    assert!(two.contains(&format!("arg={}\n", c.dir.join("storage2/roms/snes/GAME B.sfc").display())), "{two}");
    assert!(two.contains(&format!("states={}\n", c.dir.join("storage2/states/snes/GAME B").display())), "{two}");

    // back from it: the lists of card 1 first, on its copy there, then the game once card 2 is read
    let mut a = c.app();
    assert_eq!((a.screen, focused(&a).as_str()), (Screen::Grid, "1:Game B.sfc"));
    a.handle(Ev::Card2(c.lists()));
    assert_eq!(focused(&a), "2:GAME B.sfc");
    // the user moved before it came: left alone
    let mut a = c.app();
    press(&mut a, Action::Right);
    let at = focused(&a);
    a.handle(Ev::Card2(c.lists()));
    assert_eq!(focused(&a), at);
}

/// Card 2 leaves and comes back with everything open on it.
#[test]
fn what_is_open_follows_its_game_or_closes() {
    let c = Cards::new("leaves");
    let mut a = c.app2();
    let lists = c.lists();
    assert!(!a.handle(Ev::Card2(lists.clone())), "the same lists: nothing to draw");
    // a menu on a game of card 1 stays on it while the rows move
    a.focus_game("snes", "Game D.sfc").unwrap();
    press(&mut a, Action::A);
    assert!(a.handle(Ev::Card2(None)));
    assert!(a.overlay_open());
    assert_eq!(focused(&a), "1:Game D.sfc");
    common::draw(&mut a);
    press(&mut a, Action::A);
    assert_eq!(a.exit, Some(Exit::Launch));
    assert!(c.launch_file().contains("\npath=Game D.sfc\n"));

    // a menu on a game of card 2 closes with the card
    let mut a = c.app2();
    a.focus_game("snes", "Game C.sfc").unwrap();
    press(&mut a, Action::A);
    a.handle(Ev::Card2(None));
    assert!(!a.overlay_open());
    common::draw(&mut a);
    // the list of a console only card 2 has: back to the Dock, with and without a menu or a search
    for open in [None, Some(Action::A), Some(Action::X), Some(Action::Y)] {
        let mut a = c.app2();
        a.focus_game("nes", "Game N.nes").unwrap();
        if let Some(b) = open {
            press(&mut a, b);
        }
        a.handle(Ev::Card2(None));
        assert_eq!((a.screen, a.overlay_open()), (Screen::Dock, false), "{open:?}");
        common::draw(&mut a);
        press(&mut a, Action::Right);
        // and there again
        a.handle(Ev::Card2(lists.clone()));
        assert!(a.dock.iter().any(|d| matches!(d, DockItem::System(s) if a.lib.systems[*s].id == "nes")));
        common::draw(&mut a);
    }
}

/// A new index of card 1 keeps card 2's games, and the options of a game are the ones of its card.
#[test]
fn reload_and_options_with_two_cards() {
    let c = Cards::new("options");
    let mut a = c.app2();
    c.game("storage", "snes/Game E.sfc");
    common::index(&c.dir, &c.catalog);
    assert!(a.handle(Ev::Reload));
    assert_eq!(rows(&a.lib, "snes").len(), 6);
    // the settings of the card 2 copy: the third line of its menu, then the first choice
    a.focus_game("snes", "GAME B.sfc").unwrap();
    press(&mut a, Action::A);
    press(&mut a, Action::Down);
    press(&mut a, Action::Down);
    press(&mut a, Action::A);
    press(&mut a, Action::Down);
    press(&mut a, Action::Right);
    let own = |card: &str| fs::read_to_string(c.dir.join(card).join("system/lume/games/snes.toml")).unwrap_or_default();
    assert!(own("storage2").contains("GAME B.sfc"), "{}", own("storage2"));
    assert_eq!(own("storage"), "");
    let find = |card, p| a.lib.find(card, "snes", p).unwrap();
    assert!(a.has_badge(find(Card::Two, "GAME B.sfc")) && !a.has_badge(find(Card::One, "Game B.sfc")));
}

/// Every file under a folder with its content.
fn tree(root: &std::path::Path) -> BTreeMap<PathBuf, Vec<u8>> {
    let mut out = BTreeMap::new();
    let mut todo = vec![root.to_path_buf()];
    while let Some(d) = todo.pop() {
        for e in fs::read_dir(d).unwrap().map(|e| e.unwrap().path()) {
            if e.is_dir() {
                todo.push(e);
            } else {
                out.insert(e.clone(), fs::read(&e).unwrap());
            }
        }
    }
    out
}

/// The files that are new, gone or different.
fn changed(a: &BTreeMap<PathBuf, Vec<u8>>, b: &BTreeMap<PathBuf, Vec<u8>>) -> Vec<PathBuf> {
    a.keys().chain(b.keys().filter(|k| !a.contains_key(*k))).filter(|k| a.get(*k) != b.get(*k)).cloned().collect()
}

/// The launcher on "Game A" of a card, which both have under the same path, in its Settings.
fn settings_of(c: &Cards, card: Card) -> App<FakeSystem> {
    let mut a = c.app2();
    a.power_state = c.dir.join("power.state");
    a.power_fifo = c.dir.join("no-power");
    a.power_image = c.dir.join("no-image");
    a.focus_game("snes", "Game A.sfc").unwrap();
    while focused(&a) != format!("{}:Game A.sfc", card.name()) {
        press(&mut a, Action::Right);
    }
    for b in [Action::A, Action::Down, Action::Down, Action::A] {
        press(&mut a, b);
    }
    a
}

fn same_game(name: &str) -> Cards {
    let c = Cards::new(name);
    c.game("storage2", "snes/Game A.sfc");
    c.scan2();
    fs::write(c.dir.join("power.state"), "version 1\nconsole ga36\nbattery default warn=10 critical=5\noverclock default off\noverclock_points cpu=1344000\n").unwrap();
    c
}

/// second-card D19: the settings of a game are written on its card only, with the same game on
/// both, and each has its own.
#[test]
fn the_settings_of_a_game_never_change_the_other_card() {
    let c = same_game("settings");
    let (one, two) = (c.dir.join("storage"), c.dir.join("storage2"));
    let key = lume_core::power::game_key_of("snes", "Game A.sfc");
    let read = |p: PathBuf| fs::read_to_string(p).unwrap_or_default();
    let no_files: Vec<PathBuf> = Vec::new();
    // Emulator, Aspect, Smoothing, Screen lines, Overclock, Performance
    let mut a = settings_of(&c, Card::Two);
    // the launcher writes its own files (the colors of the theme) as it starts
    let before = tree(&one);
    press(&mut a, Action::Down);
    press(&mut a, Action::Right);
    press(&mut a, Action::Down);
    press(&mut a, Action::Down);
    press(&mut a, Action::Down);
    press(&mut a, Action::Right);
    assert!(common::draw(&mut a).has_text("‹ Off ›"), "no On for a game of card 2");
    press(&mut a, Action::Right);
    assert!(common::draw(&mut a).has_text("‹ Default (Off) ›"));
    press(&mut a, Action::Right);
    press(&mut a, Action::Down);
    press(&mut a, Action::Right);
    assert_eq!(changed(&before, &tree(&one)), no_files);
    assert_eq!(read(two.join("system/lume/power.conf")), format!("overclock_game {key} off\nperformance_game {key} on\n"));
    let own = read(two.join("system/lume/games/snes.toml"));
    assert!(own.contains("Game A.sfc"), "{own}");

    // the one of card 1: another aspect, the overclock on, as before this change
    let before = tree(&two);
    let mut a = settings_of(&c, Card::One);
    press(&mut a, Action::Down);
    press(&mut a, Action::Right);
    press(&mut a, Action::Right);
    press(&mut a, Action::Down);
    press(&mut a, Action::Down);
    press(&mut a, Action::Down);
    press(&mut a, Action::Right);
    assert_eq!(changed(&before, &tree(&two)), no_files);
    assert_eq!(read(one.join("system/lume/power.conf")), format!("overclock_game {key} on\n"));
    let first = read(one.join("system/lume/games/snes.toml"));
    assert!(first.contains("Game A.sfc") && first != own, "{first}");
}

/// A card of another console: its overclock and its emulator are no choice here, and stay in its
/// files; its own emulators and cores are never offered.
#[test]
fn a_foreign_card_gives_nothing_this_console_does_not_have() {
    let c = same_game("foreign");
    let lume = c.dir.join("storage2/system/lume");
    let key = lume_core::power::game_key_of("snes", "Game A.sfc");
    let conf = format!("overclock on\nfuture line\noverclock_game {key} on\n");
    fs::create_dir_all(lume.join("games")).unwrap();
    fs::create_dir_all(lume.join("runners.d")).unwrap();
    fs::create_dir_all(lume.join("cores")).unwrap();
    fs::write(lume.join("power.conf"), &conf).unwrap();
    fs::write(lume.join("runners.d/own.toml"), "name = \"own\"\nkind = \"native\"\nexec = \"/bin/true\"\n").unwrap();
    fs::write(lume.join("cores/own_libretro.so"), "x").unwrap();
    let toml = "[\"Game A.sfc\".emulator]\nrunner = \"own\"\ncore = \"own\"\n";
    fs::write(lume.join("games/snes.toml"), toml).unwrap();
    let before = tree(&lume);
    let mut a = settings_of(&c, Card::Two);
    for _ in 0..4 {
        press(&mut a, Action::Down);
    }
    assert!(common::draw(&mut a).has_text("‹ Default (Off) ›"));
    // back in the menu of the game, on Settings: up to Start
    for b in [Action::B, Action::Up, Action::Up, Action::A] {
        press(&mut a, b);
    }
    assert_eq!(a.exit, Some(Exit::Launch));
    let file = c.launch_file();
    assert!(file.contains("\ncard=2\n") && file.contains("\nrunner=retroarch\n") && !file.contains("own_libretro") && !file.contains("cores/own"), "{file}");
    assert_eq!(tree(&lume), before);
    // the user picks: that line only
    let mut a = settings_of(&c, Card::Two);
    for _ in 0..4 {
        press(&mut a, Action::Down);
    }
    press(&mut a, Action::Right);
    assert_eq!(fs::read_to_string(lume.join("power.conf")).unwrap(), format!("overclock on\nfuture line\noverclock_game {key} off\n"));
}

/// With the card out the panel may still be up for a moment: nothing is written in its place.
#[test]
fn nothing_is_written_for_a_card_that_left() {
    let c = same_game("left");
    let mut a = settings_of(&c, Card::Two);
    c.slot("gone", 1);
    let (one, two) = (tree(&c.dir.join("storage")), tree(&c.dir.join("storage2")));
    for _ in 0..6 {
        press(&mut a, Action::Right);
        press(&mut a, Action::Down);
    }
    assert_eq!((tree(&c.dir.join("storage")), tree(&c.dir.join("storage2"))), (one, two));
}

/// "Clear the options of all games" is about the list on the screen: both cards when both are in
/// it, and card 1 alone otherwise.
#[test]
fn clearing_the_games_of_a_console_reaches_the_cards_in_use() {
    let c = same_game("clear");
    let file = |card: &str| c.dir.join(card).join("system/lume/games/snes.toml");
    let fill = || {
        for card in ["storage", "storage2"] {
            fs::create_dir_all(file(card).parent().unwrap()).unwrap();
            fs::write(file(card), "[\"Game A.sfc\"]\naspect = \"full\"\n").unwrap();
        }
    };
    let clear = |a: &mut App<FakeSystem>, count: &str| {
        a.power_state = c.dir.join("no-state");
        a.focus_game("snes", "Game A.sfc").unwrap();
        press(a, Action::Y);
        assert!(common::draw(a).has_text(count), "{:?}", common::draw(a).texts);
        press(a, Action::Up);
        press(a, Action::A);
        // the question, with the focus on Cancel
        press(a, Action::Up);
        press(a, Action::A);
    };
    fill();
    clear(&mut c.app2(), "2");
    assert!(!file("storage").exists() && !file("storage2").exists());
    fill();
    clear(&mut c.app(), "1");
    assert!(!file("storage").exists() && file("storage2").exists());
}

/// A FIFO in the place of a file: whoever opens it waits, as for a card that does not answer.
fn hang(p: &std::path::Path) {
    fs::remove_file(p).unwrap();
    let c = std::ffi::CString::new(p.as_os_str().as_encoded_bytes()).unwrap();
    assert_eq!(unsafe { libc::mkfifo(c.as_ptr(), 0o600) }, 0);
}

/// second-card D21: a card 2 that does not answer holds neither the start nor a frame.
#[test]
fn a_card_that_does_not_answer_never_holds_the_launcher() {
    let c = Cards::new("hangs");
    let cache = c.dir.join("storage2/system/lume/cache");
    let load = |ms| Card2Lists::load_within(&c.service(), &c.dir.join("storage2"), &c.catalog, Duration::from_millis(ms));
    assert_eq!(load(5000).map(Arc::new), c.lists());
    let mut a = c.app2();
    let (tx, late) = std::sync::mpsc::channel();
    a.covers_apart(move || tx.send(()).unwrap());
    // a card that answers: its cover is in the first frame, and nothing is late
    a.focus_game("snes", "Game C.sfc").unwrap();
    common::draw(&mut a);
    assert!(a.thumb_bytes() > 0);
    assert!(late.try_recv().is_err());
    // what the same frames take on this machine, as busy as it is now
    let t = Instant::now();
    for _ in 0..20 {
        common::draw(&mut a);
        press(&mut a, Action::Right);
        press(&mut a, Action::Left);
    }
    let answering = t.elapsed();

    // the covers stop answering
    let thumbs = cache.join("thumbs/snes.bin");
    let mut a = c.app2();
    let (tx, late) = std::sync::mpsc::channel();
    a.covers_apart(move || tx.send(()).unwrap());
    let kept = fs::read(&thumbs).unwrap();
    hang(&thumbs);
    a.focus_game("snes", "Game C.sfc").unwrap();
    let t = Instant::now();
    for _ in 0..20 {
        common::draw(&mut a);
        press(&mut a, Action::Right);
        press(&mut a, Action::Left);
    }
    let hung = t.elapsed();
    assert!(hung < answering * 2 + Duration::from_secs(2), "{hung:?}, and {answering:?} with a card that answers");
    assert_eq!(a.thumb_bytes(), 0);
    // it answers at last: the launcher is told to draw
    // (the reader may leave the FIFO before the write: to have been opened is the answer)
    let _ = fs::write(&thumbs, kept);
    late.recv_timeout(Duration::from_secs(5)).unwrap();
    assert!(a.handle(Ev::Cover));

    // and the lists
    hang(&cache.join("index/snes.bin"));
    let t = Instant::now();
    assert!(load(100).is_none());
    assert!(t.elapsed() < Duration::from_secs(2));
    c.slot("absent", 1);
    assert!(load(5000).is_none());
}

/// The screens show the options of card 2 from memory, and a change starts from what is on the card.
#[test]
fn the_options_of_card_2_are_kept_in_memory_and_written_over_the_ones_of_the_card() {
    let c = same_game("memory");
    let file = c.dir.join("storage2/system/lume/games/snes.toml");
    let mut a = settings_of(&c, Card::Two);
    let g = a.lib.find(Card::Two, "snes", "Game A.sfc").unwrap();
    // changed behind the launcher, as by lists read a moment before a write
    fs::create_dir_all(file.parent().unwrap()).unwrap();
    fs::write(&file, "[\"Game A.sfc\"]\nsmooth = \"off\"\n").unwrap();
    assert!(!a.has_badge(g));
    press(&mut a, Action::Down);
    press(&mut a, Action::Right);
    let text = fs::read_to_string(&file).unwrap();
    assert!(text.contains("smooth = \"off\"") && text.contains("aspect"), "{text}");
    assert!(a.has_badge(g));
}

/// Lists read just before a change of the player and delivered after it do not bring the old value back.
#[test]
fn a_change_made_while_the_lists_were_read_stays() {
    let c = same_game("race");
    let mut a = settings_of(&c, Card::Two);
    let g = a.lib.find(Card::Two, "snes", "Game A.sfc").unwrap();
    c.scan2();
    fs::write(c.dir.join("storage2/system/lume/cache/index/GEN"), "99\n").unwrap();
    let old = c.lists();
    press(&mut a, Action::Down);
    press(&mut a, Action::Right);
    assert!(a.has_badge(g));
    assert!(a.handle(Ev::Card2(old)));
    let g = a.lib.find(Card::Two, "snes", "Game A.sfc").unwrap();
    assert!(a.has_badge(g));
    // read after it: what the card says
    fs::remove_file(c.dir.join("storage2/system/lume/games/snes.toml")).unwrap();
    fs::write(c.dir.join("storage2/system/lume/cache/index/GEN"), "100\n").unwrap();
    assert!(a.handle(Ev::Card2(c.lists())));
    let g = a.lib.find(Card::Two, "snes", "Game A.sfc").unwrap();
    assert!(!a.has_badge(g));
}

#[test]
fn a_favorite_of_card_2_goes_to_card_2() {
    let c = Cards::new("star");
    let mut a = c.app2();
    let before = fs::read(c.dir.join("storage/roms/snes/gamelist.xml")).unwrap();
    a.focus_game("snes", "GAME B.sfc").unwrap();
    press(&mut a, Action::A);
    press(&mut a, Action::Up);
    press(&mut a, Action::A);
    let t = Instant::now();
    let on = |l: Option<Arc<Card2Lists>>| {
        let mut lib = Library::load(&c.dir.join("storage/system/lume"), &c.catalog);
        lib.set_card2(l, &c.catalog);
        lib.is_favorite(lib.find(Card::Two, "snes", "GAME B.sfc").unwrap())
    };
    while !on(c.lists()) {
        assert!(t.elapsed() < Duration::from_secs(5), "not saved");
        std::thread::sleep(Duration::from_millis(10));
    }
    assert_eq!(fs::read(c.dir.join("storage/roms/snes/gamelist.xml")).unwrap(), before);
}
