//! The Storage app (second-card 4.3): every flow of the spec `library-manager` on two cards of a test
//! folder, with the texts in the three languages and the ruler of the prototype (`?tela=arm-*`). With
//! LUME_SHOTS, the pictures of its screens.

mod common;

use std::fs;
use std::path::PathBuf;
use std::sync::mpsc::{channel, Receiver, Sender};
use std::sync::Mutex;
use std::time::Duration;

use common::{draw, press};
use lume_core::cardjob::{JobError, Phase, Progress};
use lume_core::catalog::Catalog;
use lume_core::gamefiles::Refused;
use lume_core::testdir::TestDir;
use lume_ui::app::{App, DockItem, Ev, Screen};
use lume_ui::canvas::{FakeCanvas, Rect};
use lume_ui::input::Action::{self, Down, Left, Right, Up, A, B, X};
use lume_ui::library::Card2Lists;
use lume_ui::storage::{Answer, Fail};
use lume_ui::system::FakeSystem;

const LANGS: [&str; 3] = ["en", "pt", "es"];
const GAMES: usize = 0;
const SAVES: usize = 1;
const STATES: usize = 2;

struct Cards {
    dir: TestDir,
    catalog: Catalog,
}

impl Cards {
    /// SNES: "Game X" on both cards, "Game Y" on card 1 with a save and two states, "Game Z" on card 2.
    fn new(name: &str) -> Cards {
        let c = Cards { dir: TestDir::new(&format!("lume-ui-storage-{name}")), catalog: common::catalog() };
        for (path, size) in [
            ("storage/roms/snes/Game X.sfc", 2000),
            ("storage/roms/snes/Game Y.sfc", 5000),
            ("storage/saves/snes/Game Y.srm", 131_072),
            ("storage/states/snes/Game Y.state", 1000),
            ("storage/states/snes/Game Y.state3", 1100),
            ("storage/roms/nes/Game N.nes", 1500),
            ("storage2/roms/snes/Game X.sfc", 2000),
            ("storage2/roms/snes/Game Z.sfc", 3000),
        ] {
            c.write(path, &vec![path.len() as u8; size]);
        }
        fs::create_dir_all(c.service().join("use")).unwrap();
        fs::write(c.service().join("use/copy"), "").unwrap();
        c.index();
        c
    }

    fn index(&self) {
        common::index(&self.dir, &self.catalog);
        common::card2(&self.dir, &self.catalog).unwrap();
    }

    fn service(&self) -> PathBuf {
        self.dir.join("run-card")
    }

    fn write(&self, path: &str, bytes: &[u8]) {
        let p = self.dir.join(path);
        fs::create_dir_all(p.parent().unwrap()).unwrap();
        fs::write(p, bytes).unwrap();
    }

    fn there(&self, path: &str) -> bool {
        self.dir.join(path).exists()
    }

    fn app(&self, lang: &str, two: bool) -> App<FakeSystem> {
        let sys = FakeSystem { batt: Some((82, false)), ..Default::default() };
        let mut a = App::new(common::paths(&self.dir), self.catalog.clone(), common::runners(), "aarch64", sys);
        a.settings.language = lang.into();
        a.texts = common::texts(lang);
        a.clock_fixed = Some("14:35".into());
        a.card_run = self.service();
        a.power_state = self.dir.join("no-power-state");
        a.power_fifo = self.dir.join("no-power");
        a.link_cmd = self.dir.join("no-link");
        a.sleep_dir = self.dir.join("sleep");
        if two {
            self.sync(&mut a);
        }
        a.dismiss_notice();
        a
    }

    /// What the thread that follows card 2 sends when its lists change.
    fn sync(&self, a: &mut App<FakeSystem>) {
        a.handle(Ev::Card2(Card2Lists::load(&self.service(), &self.dir.join("storage2"), &self.catalog).map(std::sync::Arc::new)));
    }

    /// The app open on the list of a console.
    fn list(&self, lang: &str, kind: usize) -> App<FakeSystem> {
        let mut a = self.app(lang, true);
        open(&mut a);
        go(&mut a, kind, "Super Nintendo");
        a
    }
}

fn open(a: &mut App<FakeSystem>) {
    a.dock_focus = a.dock.iter().position(|d| *d == DockItem::Storage).unwrap();
    press(a, A);
    assert_eq!(a.screen, Screen::Storage);
}

fn go(a: &mut App<FakeSystem>, kind: usize, console: &str) {
    presses(a, &vec![Down; kind]);
    press(a, A);
    to(a, console);
    press(a, A);
}

fn presses(a: &mut App<FakeSystem>, keys: &[Action]) {
    keys.iter().for_each(|k| press(a, *k));
}

/// The pill of the focus: the last one drawn (the sheet's over the list's).
fn pill(a: &App<FakeSystem>, cv: &FakeCanvas) -> Rect {
    cv.fills.iter().rev().find(|(r, c)| *c == a.theme.color("sel_bg") && r.w > 200).map(|f| f.0).expect("a focus")
}

/// The first text on the focus.
fn focused(a: &mut App<FakeSystem>) -> String {
    let cv = draw(a);
    let p = pill(a, &cv);
    let on = |r: &Rect| r.y >= p.y && r.bottom() <= p.bottom() && r.x >= p.x && r.right() <= p.right();
    // (the row of the list may be under the row of the sheet: the last ones drawn are the sheet's)
    cv.texts.iter().rev().filter(|t| on(&t.1)).min_by_key(|t| t.1.x).unwrap_or_else(|| panic!("no text on {p:?}")).0.clone()
}

/// The focus on the row or option `text`.
fn to(a: &mut App<FakeSystem>, text: &str) {
    for _ in 0..12 {
        if focused(a) == text {
            return;
        }
        press(a, Down);
    }
    panic!("no {text}: {:?}", draw(a).texts);
}

fn t(a: &App<FakeSystem>, key: &str, n: u32) -> String {
    a.texts.get(key).replace("{n}", &n.to_string())
}

fn says(cv: &FakeCanvas, s: &str) -> bool {
    let bare = |t: &str| t.split_whitespace().collect::<String>();
    cv.texts.iter().map(|t| bare(&t.0)).collect::<String>().contains(&bare(s))
}

/// Nothing cut and nothing off the screen. The stand-in widths of a PC without the image's font are
/// wider than it, so there only the screen's edges count.
fn fits(cv: &FakeCanvas, what: &str) {
    if lume_ui::font::Font::bundled().is_some() {
        assert!(cv.clipped.is_empty(), "{what}: cut {:?}", cv.clipped);
    }
    assert!(cv.texts.iter().all(|(_, r)| r.x >= 0 && r.right() <= 640 && r.y >= 0 && r.bottom() <= 480), "{what}: {:?}", cv.texts);
}

fn near(a: i32, b: f32) -> bool {
    (a as f32 - b).abs() <= 1.6
}

fn shows(a: &mut App<FakeSystem>, text: &str, what: &str) -> FakeCanvas {
    let cv = draw(a);
    assert!(says(&cv, text), "{what}: no {text:?} in {:?}", cv.texts);
    fits(&cv, what);
    cv
}

fn shows_key(a: &mut App<FakeSystem>, key: &str, n: u32, what: &str) -> FakeCanvas {
    let text = t(a, key, n);
    shows(a, &text, &format!("{what} {key}"))
}

/// The focus is on "Cancel", under the action `yes`; then the action is chosen.
fn say_yes(a: &mut App<FakeSystem>, yes: &str) {
    let no = a.texts.get("no").to_string();
    assert_eq!(focused(a), no);
    let cv = draw(a);
    let y = pill(a, &cv).y;
    press(a, Up);
    assert_eq!(focused(a), yes);
    let cv = draw(a);
    assert!(pill(a, &cv).y < y);
    press(a, A);
}

#[test]
fn home_shows_the_room_of_each_card_on_the_ruler() {
    let c = Cards::new("home");
    for lang in LANGS {
        for two in [true, false] {
            let mut a = c.app(lang, two);
            a.dock_focus = a.dock.iter().position(|d| *d == DockItem::Storage).unwrap();
            shows_key(&mut a, "st_sub", 0, lang);
            press(&mut a, A);
            let cv = shows_key(&mut a, "st_card", 1, lang);
            assert_eq!(says(&cv, &t(&a, "st_card", 2)), two, "{lang}");
            let track = lume_ui::canvas::Color { a: 77, ..a.theme.color("muted") };
            let bars: Vec<Rect> = cv.fills.iter().filter(|f| f.1 == track).map(|f| f.0).collect();
            let want: &[f32] = if two { &[84.4, 132.3] } else { &[84.4] };
            assert_eq!(bars.len(), want.len());
            for (b, y) in bars.iter().zip(want) {
                assert!(near(b.x, 28.8) && near(b.y, *y) && near(b.w, 582.4) && near(b.h, 8.8), "{b:?}");
            }
            let p = pill(&a, &cv);
            assert!(near(p.x, 16.0) && near(p.y, if two { 161.1 } else { 113.2 }) && near(p.w, 608.0) && near(p.h, 42.2), "{p:?}");
            assert!(cv.texts.iter().filter(|x| x.0.contains("GB")).count() == want.len(), "{:?}", cv.texts);
            press(&mut a, B);
            assert_eq!(a.screen, Screen::Dock);
        }
    }
}

#[test]
fn the_lists_have_the_card_the_size_and_the_filter() {
    let c = Cards::new("lists");
    let mut a = c.app("en", true);
    open(&mut a);
    press(&mut a, A);
    let cv = shows(&mut a, "Super Nintendo", "consoles");
    assert!(cv.has_text("NES") && cv.has_text("4") && cv.has_text("1 / 2"), "{:?}", cv.texts);
    // the filter counts only its card, and a console without games there is not listed
    press(&mut a, Left);
    let cv = shows(&mut a, "Card 2", "filter");
    assert!(!cv.has_text("NES") && cv.has_text("2") && cv.has_text("1 / 1"), "{:?}", cv.texts);
    press(&mut a, A);
    let cv = draw(&mut a);
    assert!(!cv.has_text("Game Y") && cv.has_text("Game Z") && cv.has_text("3 KB"), "{:?}", cv.texts);
    press(&mut a, Right);
    let cv = shows(&mut a, "Both", "both");
    let tags: Vec<&str> = cv.texts.iter().filter(|x| x.0.starts_with("SD")).map(|x| x.0.as_str()).collect();
    assert_eq!(tags, ["SD1", "SD2", "SD1", "SD2"]);
    let names: Vec<(&str, i32)> = cv.texts.iter().filter(|x| x.0.starts_with("Game ")).map(|x| (x.0.as_str(), x.1.y)).collect();
    assert_eq!(names.iter().map(|n| n.0).collect::<Vec<_>>(), ["Game X", "Game X", "Game Y", "Game Z"]);
    assert!(near(names[3].1 - names[0].1, 44.6 * 3.0));
    let p = pill(&a, &cv);
    assert!(near(p.y, 54.8) && near(p.h, 42.2), "{p:?}");
    // the largest first
    press(&mut a, X);
    assert_eq!(focused(&mut a), "Game Y");
    let cv = draw(&mut a);
    assert!(cv.has_text("By name"));
    press(&mut a, X);
    assert_eq!(focused(&mut a), "Game X");
}

#[test]
fn a_long_list_scrolls_eight_rows_above_the_counter() {
    let c = Cards::new("long");
    for i in 0..20 {
        c.write(&format!("storage/roms/snes/Other Game With a Long Name Number {i:02}: The Return of the Test.sfc"), b"x");
    }
    c.index();
    let mut a = c.list("es", GAMES);
    let mut cv = draw(&mut a);
    let picker = a.storage_picker_width(&mut cv, 640);
    for i in 0..24 {
        let cv = draw(&mut a);
        let (p, count) = (pill(&a, &cv), cv.texts.iter().find(|x| x.0 == format!("{} / 24", i + 1)).unwrap_or_else(|| panic!("{i}: {:?}", cv.texts)).1);
        assert!(p.y >= 54 && p.bottom() <= 410 && count.y > p.bottom() && count.x > 16 + picker, "{i}: {p:?} {count:?}");
        press(&mut a, Down);
    }
    assert_eq!(focused(&mut a), "Game X");
    press(&mut a, Up);
    press(&mut a, Action::L1);
    assert!(says(&draw(&mut a), "16 / 24"));
}

#[test]
fn with_one_card_there_is_no_copy_to_the_other() {
    let c = Cards::new("one");
    let mut a = c.app("en", false);
    open(&mut a);
    go(&mut a, GAMES, "Super Nintendo");
    let cv = draw(&mut a);
    assert!(!says(&cv, "SD1") && !says(&cv, "Both"), "{:?}", cv.texts);
    press(&mut a, A);
    let cv = shows(&mut a, "Make another copy on card 1", "actions");
    assert!(!says(&cv, "card 2") && says(&cv, "Delete") && !says(&cv, "(SD1)"), "{:?}", cv.texts);
}

#[test]
fn a_game_is_copied_whole_after_the_question() {
    let c = Cards::new("copy");
    for (i, lang) in LANGS.into_iter().enumerate() {
        for f in ["roms/snes/Game Y.sfc", "saves/snes/Game Y.srm", "states/snes/Game Y.state", "states/snes/Game Y.state3"] {
            let _ = fs::remove_file(c.dir.join("storage2").join(f));
        }
        c.index();
        let mut a = c.list(lang, GAMES);
        to(&mut a, "Game Y");
        press(&mut a, A);
        let cv = shows(&mut a, "(SD1)", lang);
        assert!(says(&cv, &t(&a, "st_wStates", 2)) && says(&cv, a.texts.get("st_wSave")), "{:?}", cv.texts);
        let p = pill(&a, &cv);
        assert!(near(p.x, 46.4) && near(p.y, 191.3) && near(p.w, 547.2) && near(p.h, 42.2), "{p:?}");
        press(&mut a, A);
        let goes = a.texts.get("st_goes").to_string();
        let cv = shows(&mut a, &goes, lang);
        assert!(says(&cv, &t(&a, "st_askCopy", 2)));
        let panel = cv.fills.iter().find(|f| f.1 == a.theme.color("panel_bg")).unwrap().0;
        let tall = if lang == "pt" { 209.6 } else { panel.h as f32 };
        assert!(near(panel.x, 32.0) && near(panel.w, 576.0) && near(panel.h, tall) && near(panel.y, (480 - panel.h) as f32 / 2.0), "{lang}: {panel:?}");
        // B goes back to the actions, and nothing was written
        press(&mut a, B);
        let f = focused(&mut a);
        assert_eq!(f, t(&a, "st_copyTo", 2));
        assert!(!c.there("storage2/roms/snes/Game Y.sfc"));
        press(&mut a, A);
        let yes = a.texts.get("st_copy").to_string();
        say_yes(&mut a, &yes);
        shows_key(&mut a, "st_copied", 2, lang);
        for f in ["roms/snes/Game Y.sfc", "saves/snes/Game Y.srm", "states/snes/Game Y.state", "states/snes/Game Y.state3"] {
            assert_eq!(fs::read(c.dir.join("storage").join(f)).unwrap(), fs::read(c.dir.join("storage2").join(f)).unwrap(), "{lang} {f}");
        }
        c.sync(&mut a);
        assert_eq!(focused(&mut a), "Game Y", "the focus stays on the game");
        assert!(says(&draw(&mut a), "/ 5"), "{i}");
    }
}

#[test]
fn a_move_deletes_the_original_and_a_no_does_nothing() {
    let c = Cards::new("move");
    let mut a = c.list("pt", GAMES);
    to(&mut a, "Game Y");
    presses(&mut a, &[A, Down, A]);
    shows(&mut a, "O original só é apagado depois de a cópia ser conferida.", "move");
    press(&mut a, A);
    assert_eq!(focused(&mut a), "Copiar para o cartão 2", "No goes back");
    assert!(c.there("storage/roms/snes/Game Y.sfc"));
    presses(&mut a, &[Down, A]);
    say_yes(&mut a, "Mover");
    shows(&mut a, "Movido para o cartão 2", "moved");
    for f in ["roms/snes/Game Y.sfc", "saves/snes/Game Y.srm", "states/snes/Game Y.state", "states/snes/Game Y.state3"] {
        assert!(!c.there(&format!("storage/{f}")) && c.there(&format!("storage2/{f}")), "{f}");
    }
    c.sync(&mut a);
    let cv = draw(&mut a);
    assert_eq!(cv.texts.iter().filter(|x| x.0 == "Game Y").count(), 1);
    // back from card 2
    to(&mut a, "Game Y");
    presses(&mut a, &[A, Down, A]);
    say_yes(&mut a, "Mover");
    shows(&mut a, "Movido para o cartão 1", "back");
    assert!(c.there("storage/saves/snes/Game Y.srm") && !c.there("storage2/saves/snes/Game Y.srm"));
}

#[test]
fn the_focus_goes_with_what_was_moved() {
    let c = Cards::new("follow");
    let sd = |a: &mut App<FakeSystem>| {
        let cv = draw(a);
        let p = pill(a, &cv);
        let on = |r: &Rect| r.y >= p.y && r.bottom() <= p.bottom();
        cv.texts.iter().find(|t| t.0.starts_with("SD") && on(&t.1)).expect("a card").0.clone()
    };
    let mut a = c.list("en", GAMES);
    to(&mut a, "Game Y");
    // the list of card 1 is read at once, the one of card 2 comes later: each way has its order
    for (card, back) in [("SD2", false), ("SD1", true)] {
        presses(&mut a, &[A, Down, A]);
        say_yes(&mut a, "Move");
        c.sync(&mut a);
        assert_eq!((focused(&mut a).as_str(), sd(&mut a).as_str()), ("Game Y", card), "back: {back}");
    }
    // a button gives the focus back to the player
    press(&mut a, Down);
    c.sync(&mut a);
    assert_eq!(focused(&mut a), "Game Z");
    // one that gets a number there is followed by its new name, not to the one that had the name
    to(&mut a, "Game X");
    presses(&mut a, &[A, Down, A]);
    say_yes(&mut a, "Move");
    c.sync(&mut a);
    assert_eq!(focused(&mut a), "Game X 2");
}

#[test]
fn a_game_that_is_there_gets_a_number() {
    let c = Cards::new("number");
    for lang in LANGS {
        let mut a = c.list(lang, GAMES);
        presses(&mut a, &[A, A]);
        let warn = a.texts.get("st_number").replace("{x}", "Game X 2");
        let cv = shows(&mut a, &warn, lang);
        // the bar of the warning
        assert!(cv.fills.iter().any(|f| f.1 == a.theme.color("accent") && near(f.0.x, 46.4) && near(f.0.w, 3.84)), "{lang}");
        presses(&mut a, &[B, Down, Down, A]);
        shows_key(&mut a, "st_askHere", 1, lang);
        shows(&mut a, &warn, lang);
        press(&mut a, B);
    }
    let mut a = c.list("en", GAMES);
    presses(&mut a, &[A, Down, Down, A]);
    say_yes(&mut a, "Copy");
    assert!(c.there("storage/roms/snes/Game X 2.sfc") && !c.there("storage2/roms/snes/Game X 2.sfc"));
    assert!(says(&draw(&mut a), "Game X 2"), "the list has it");
}

#[test]
fn a_save_takes_the_place_of_another_and_goes_back() {
    let c = Cards::new("save");
    c.write("storage2/saves/snes/Game Y.srm", b"of card 2");
    let two = || fs::read(c.dir.join("storage2/saves/snes/Game Y.srm")).unwrap();
    for lang in LANGS {
        let mut a = c.list(lang, SAVES);
        let cv = draw(&mut a);
        // the save of card 2 is of a game that only card 1 has
        assert!(says(&cv, "1 / 2") && says(&cv, "131 KB") && says(&cv, "SD2"), "{:?}", cv.texts);
        press(&mut a, A);
        let cv = draw(&mut a);
        assert!(!says(&cv, a.texts.get("st_oldBack")));
        press(&mut a, A);
        shows_key(&mut a, "st_over", 2, lang);
        presses(&mut a, &[B, Down, A]);
        shows_key(&mut a, "st_over", 2, lang);
        let cv = draw(&mut a);
        assert!(says(&cv, a.texts.get("st_moveReplace")));
    }
    let mut a = c.list("es", SAVES);
    presses(&mut a, &[A, A]);
    say_yes(&mut a, "Copiar y cambiar");
    assert_eq!(two().len(), 131_072);
    press(&mut a, Down);
    press(&mut a, A);
    to(&mut a, "Volver a la partida anterior");
    press(&mut a, A);
    shows(&mut a, "Las dos cambian de lugar", "old");
    say_yes(&mut a, "Volver");
    shows(&mut a, "Partida anterior de vuelta", "old");
    assert_eq!(two(), b"of card 2");
    assert!(c.there("storage/saves/snes/Game Y.srm"), "the other card is not touched");
}

#[test]
fn a_state_goes_to_a_free_slot() {
    let c = Cards::new("state");
    c.write("storage2/states/snes/Game Y.state3", b"another");
    for lang in LANGS {
        let mut a = c.list(lang, STATES);
        let four = a.texts.n("slot", 4);
        let cv = shows(&mut a, &format!("Game Y · {four}"), lang);
        assert!(says(&cv, "1 / 3"), "{:?}", cv.texts);
        to(&mut a, &format!("Game Y · {four}"));
        presses(&mut a, &[A, A]);
        let slot = t(&a, "st_slot", 2).replace("{s}", "1");
        shows(&mut a, &slot, lang);
    }
    let mut a = c.list("pt", STATES);
    to(&mut a, "Game Y · Slot 4");
    presses(&mut a, &[A, A]);
    say_yes(&mut a, "Copiar");
    assert_eq!(fs::read(c.dir.join("storage2/states/snes/Game Y.state3")).unwrap(), b"another");
    assert_eq!(fs::read(c.dir.join("storage2/states/snes/Game Y.state")).unwrap().len(), 1100);
}

#[test]
fn deleting_asks_what_and_then_again() {
    let c = Cards::new("delete");
    for lang in LANGS {
        let mut a = c.list(lang, GAMES);
        to(&mut a, "Game Y");
        press(&mut a, A);
        let del = a.texts.get("st_del").to_string();
        to(&mut a, &del);
        press(&mut a, A);
        let cv = shows_key(&mut a, "st_delNote", 0, lang);
        assert!(says(&cv, "Game Y (SD1)"));
        let f = focused(&mut a);
        assert_eq!(f, a.texts.get("no"), "{lang}");
        // all: names the save and the states
        presses(&mut a, &[Up, Up, A]);
        let cv = shows_key(&mut a, "st_delAllAsk", 0, lang);
        let gone = format!("{}, {}, {}", a.texts.get("st_wGame"), a.texts.get("st_wSave"), t(&a, "st_wStates", 2));
        assert!(says(&cv, &t(&a, "st_delGone", 1).replace("{w}", &gone)), "{:?}", cv.texts);
        let f = focused(&mut a);
        assert_eq!(f, a.texts.get("no"), "{lang}");
        press(&mut a, B);
        to(&mut a, &del);
        presses(&mut a, &[A, Up, A]);
        let stays = format!("{}, {}", a.texts.get("st_wSave"), t(&a, "st_wStates", 2));
        let stay = a.texts.get("st_delStay").replace("{w}", &stays);
        shows(&mut a, &stay, lang);
    }
    let mut a = c.list("en", GAMES);
    to(&mut a, "Game Y");
    press(&mut a, A);
    to(&mut a, "Delete");
    presses(&mut a, &[A, Up, A]);
    say_yes(&mut a, "Delete");
    shows(&mut a, "Deleted", "game only");
    assert!(!c.there("storage/roms/snes/Game Y.sfc") && c.there("storage/saves/snes/Game Y.srm") && c.there("storage/states/snes/Game Y.state3"));
    assert_eq!(draw(&mut a).texts.iter().filter(|x| x.0 == "Game Y").count(), 0);
    // its save and its states are still listed, and are deleted one by one
    for (kind, left) in [(SAVES, 0), (STATES, 1)] {
        let mut a = c.list("en", kind);
        press(&mut a, A);
        to(&mut a, "Delete");
        press(&mut a, A);
        say_yes(&mut a, "Delete");
        assert_eq!(draw(&mut a).texts.iter().filter(|x| x.0.starts_with("Game Y")).count(), left);
    }
    assert!(!c.there("storage/saves/snes/Game Y.srm"));
}

/// Two files of the same name are two games with one save: it stays with the one that stays.
#[test]
fn a_save_that_another_game_uses_stays() {
    let c = Cards::new("both");
    c.write("storage/roms/snes/Game Y.smc", b"another");
    c.index();
    for lang in LANGS {
        let mut a = c.list(lang, GAMES);
        to(&mut a, "Game Y");
        press(&mut a, A);
        let del = a.texts.get("st_del").to_string();
        to(&mut a, &del);
        presses(&mut a, &[A, Up, Up, A]);
        let cv = shows_key(&mut a, "st_delOther", 0, lang);
        assert!(says(&cv, &t(&a, "st_delGone", 1).replace("{w}", a.texts.get("st_wGame"))), "{:?}", cv.texts);
        presses(&mut a, &[B, Down, A]);
        shows_key(&mut a, "st_nStays", 1, lang);
        // the save alone is not taken from it either
        let mut a = c.list(lang, SAVES);
        press(&mut a, A);
        to(&mut a, &del);
        press(&mut a, A);
        say_yes(&mut a, &del);
        let text = a.texts.get("st_fSharedT").replace("{x}", "Game Y");
        shows(&mut a, &text, lang);
    }
    let mut a = c.list("en", GAMES);
    to(&mut a, "Game Y");
    press(&mut a, A);
    to(&mut a, "Delete");
    presses(&mut a, &[A, Up, Up, A]);
    say_yes(&mut a, "Delete");
    let left = ["sfc", "smc"].iter().filter(|e| c.there(&format!("storage/roms/snes/Game Y.{e}"))).count();
    assert!(left == 1 && c.there("storage/saves/snes/Game Y.srm") && c.there("storage/states/snes/Game Y.state3"));
}

/// A game that lives by the clock and does not stop could write its save under the copy.
#[test]
fn nothing_is_done_while_a_program_still_writes_saves() {
    let c = Cards::new("stuck");
    let mut a = c.app("en", true);
    let (tx, rx) = channel();
    let tx = Mutex::new(tx);
    a.storage_apart(
        move |x| {
            let _ = tx.lock().unwrap().send(x);
        },
        || false,
    );
    begin(&mut a, &rx);
    until(&mut a, &rx, |x| matches!(x, Answer::Done(Err(Fail::Busy))));
    shows(&mut a, "The card is in use", "stuck");
    assert!(!c.there("storage2/roms/snes/Game Y.sfc"));
}

#[test]
fn all_of_a_game_is_deleted_from_its_card_only() {
    let c = Cards::new("all");
    c.write("storage2/roms/snes/Game Y.sfc", b"other");
    c.write("storage2/saves/snes/Game Y.srm", b"other");
    c.index();
    let mut a = c.list("en", GAMES);
    to(&mut a, "Game Y");
    press(&mut a, A);
    to(&mut a, "Delete");
    presses(&mut a, &[A, Up, Up, A]);
    say_yes(&mut a, "Delete");
    for f in ["roms/snes/Game Y.sfc", "saves/snes/Game Y.srm", "states/snes/Game Y.state", "states/snes/Game Y.state3"] {
        assert!(!c.there(&format!("storage/{f}")), "{f}");
    }
    assert!(c.there("storage2/roms/snes/Game Y.sfc") && c.there("storage2/saves/snes/Game Y.srm"));
}

/// The last game of a console leaves: back to the consoles.
#[test]
fn the_last_item_of_a_console_leaves_its_list() {
    let c = Cards::new("last");
    let mut a = c.app("en", true);
    open(&mut a);
    go(&mut a, GAMES, "NES");
    press(&mut a, A);
    to(&mut a, "Delete");
    presses(&mut a, &[A, Up, A]);
    say_yes(&mut a, "Delete");
    let cv = draw(&mut a);
    assert!(cv.has_text("Games") && cv.has_text("1 / 1") && focused(&mut a) == "Super Nintendo", "{:?}", cv.texts);
}

#[test]
fn a_port_and_an_arcade_twin_are_refused_with_the_reason() {
    let c = Cards::new("refused");
    c.write("storage/roms/ports/Some Port.sh", b"#!/bin/sh\n");
    c.write("storage/roms/fbneo/some.zip", b"PK");
    c.write("storage/roms/arcade/some.zip", b"PK");
    c.index();
    for lang in LANGS {
        let mut a = c.app(lang, true);
        open(&mut a);
        go(&mut a, GAMES, "PortMaster");
        press(&mut a, A);
        shows_key(&mut a, "st_fPortT", 0, lang);
        presses(&mut a, &[A, B, B]);
        let arcade = c.catalog.systems.iter().find(|s| s.romset.is_some() && c.there(&format!("storage/roms/{}/some.zip", s.id))).unwrap().name.clone();
        go(&mut a, GAMES, &arcade);
        press(&mut a, A);
        let here = t(&a, "st_copyHere", 1);
        to(&mut a, &here);
        press(&mut a, A);
        shows_key(&mut a, "st_fTwinT", 0, lang);
        press(&mut a, A);
        press(&mut a, A);
        press(&mut a, A);
        shows_key(&mut a, "st_nParent", 0, lang);
    }
}

/// Card 2 leaves or is another one between the question and the yes: nothing is done.
#[test]
fn another_card_2_answers_no_question_of_the_first() {
    let c = Cards::new("swap");
    let mut a = c.list("en", GAMES);
    to(&mut a, "Game Y");
    presses(&mut a, &[A, Down, A]);
    let state = c.service().join("state");
    let other = fs::read_to_string(&state).unwrap().replace("3f9c0a17be52d846 1", "7b21e04c99aa1350 2");
    fs::write(&state, &other).unwrap();
    // the launcher was not told yet
    say_yes(&mut a, "Move");
    shows(&mut a, "Card 2 came out", "swapped");
    assert!(c.there("storage/roms/snes/Game Y.sfc") && !c.there("storage2/roms/snes/Game Y.sfc"));
    press(&mut a, A);
    // told in the middle of a question: it closes
    c.sync(&mut a);
    to(&mut a, "Game Y");
    presses(&mut a, &[A, A]);
    a.handle(Ev::Card2(None));
    let cv = draw(&mut a);
    assert!(!says(&cv, "Copy to card 2?") && !says(&cv, "SD2") && says(&cv, "Game Y"), "{:?}", cv.texts);
}

#[test]
fn nothing_changes_with_a_game_open_or_card_2_being_released() {
    let c = Cards::new("busy");
    let mut a = c.list("en", GAMES);
    to(&mut a, "Game Y");
    let lock = lume_core::gamelock::GameLock::take(&c.dir.join("run")).unwrap();
    presses(&mut a, &[A, Down, A]);
    say_yes(&mut a, "Move");
    shows(&mut a, "The card is in use", "game open");
    drop(lock);
    press(&mut a, A);
    use std::os::fd::AsRawFd;
    let f = fs::File::open(c.service().join("use/copy")).unwrap();
    assert_eq!(unsafe { libc::flock(f.as_raw_fd(), libc::LOCK_EX | libc::LOCK_NB) }, 0);
    presses(&mut a, &[A, Down, A]);
    say_yes(&mut a, "Move");
    shows(&mut a, "The card is in use", "released");
    assert!(c.there("storage/roms/snes/Game Y.sfc"));
}

// ---- with threads ----

/// The launcher with its threads; a job begins only when told.
fn apart(c: &Cards, lang: &str) -> (App<FakeSystem>, Receiver<Answer>, Sender<()>) {
    let mut a = c.app(lang, true);
    let (tx, rx) = channel();
    let (go, wait) = channel::<()>();
    let (tx, wait) = (Mutex::new(tx), Mutex::new(wait));
    a.storage_apart(
        move |x| {
            let _ = tx.lock().unwrap().send(x);
        },
        move || {
            let _ = wait.lock().unwrap().recv();
            true
        },
    );
    (a, rx, go)
}

/// Gives the launcher every answer until `stop` says so.
fn until(a: &mut App<FakeSystem>, rx: &Receiver<Answer>, stop: impl Fn(&Answer) -> bool) {
    loop {
        let x = rx.recv_timeout(Duration::from_secs(20)).expect("an answer");
        let last = stop(&x);
        a.handle(Ev::Storage(x));
        if last {
            return;
        }
    }
}

/// To the start of a copy of "Game Y" to card 2.
fn begin(a: &mut App<FakeSystem>, rx: &Receiver<Answer>) {
    let answer = |a: &mut App<FakeSystem>, k: Action, f: fn(&Answer) -> bool| {
        press(a, k);
        until(a, rx, f);
    };
    a.dock_focus = a.dock.iter().position(|d| *d == DockItem::Storage).unwrap();
    answer(a, A, |x| matches!(x, Answer::Room(_)));
    press(a, A);
    to(a, "Super Nintendo");
    answer(a, A, |x| matches!(x, Answer::Items { .. }));
    to(a, "Game Y");
    answer(a, A, |x| matches!(x, Answer::Details { .. }));
    answer(a, A, |x| matches!(x, Answer::Planned { .. }));
    presses(a, &[Up, A]);
}

#[test]
fn the_copy_shows_its_progress_and_stops_only_after_a_question() {
    let c = Cards::new("progress");
    for lang in LANGS {
        let (mut a, rx, go) = apart(&c, lang);
        begin(&mut a, &rx);
        let part = |phase, done| Ev::Storage(Answer::Progress(Progress { phase, done, total: 400_000_000 }));
        assert!(a.handle(part(Phase::Copying, 100_000_000)));
        let cv = shows_key(&mut a, "st_copying", 2, lang);
        assert!(says(&cv, a.texts.get("st_writing")) && says(&cv, a.texts.get("st_keepOn")), "{:?}", cv.texts);
        let bar = |cv: &FakeCanvas, a: &App<FakeSystem>| cv.fills.iter().rev().find(|f| f.1 == a.theme.color("accent") && f.0.h == 9).unwrap().0;
        let r = bar(&cv, &a);
        assert!(near(r.x, 46.4) && near(r.y, 224.4) && near(r.w, 547.2 / 8.0), "{r:?}");
        let panel = cv.fills.iter().find(|f| f.1 == a.theme.color("panel_bg")).unwrap().0;
        assert!(near(panel.y, 138.6) && near(panel.h, 202.9), "{panel:?}");
        assert!(cv.texts.iter().filter(|x| x.1.y > panel.y && x.1.x > 32 && x.0 == a.texts.get("st_stop")).all(|x| x.1.bottom() < panel.bottom()));
        a.handle(part(Phase::Checking, 200_000_000));
        let cv = shows_key(&mut a, "st_checking", 0, lang);
        assert!(near(bar(&cv, &a).w, 547.2 * 0.75));
        // nothing else opens, and the console does not sleep by itself
        assert!(!a.handle(Ev::FnTap));
        assert_eq!(a.focus_system("snes"), Err("a task is running"));
        a.idle_after = Some(Duration::ZERO);
        a.settings.idle_suspend = true;
        a.handle(Ev::Tick);
        a.suspend_at = Some(std::time::Instant::now());
        a.handle(Ev::Tick);
        assert!(!c.dir.join("sleep/suspend").exists() && a.suspend_at.is_some());
        a.idle_after = None;
        press(&mut a, Right); // the light
        // the low battery is still told
        a.handle(Ev::Battery(3, false));
        assert!(says(&draw(&mut a), "3%"), "{lang}");
        // B asks, with the focus on going on; the job goes on under the question
        press(&mut a, B);
        shows_key(&mut a, "st_stopNote", 0, lang);
        let f = focused(&mut a);
        assert_eq!(f, a.texts.get("st_goOn"));
        a.handle(part(Phase::Checking, 300_000_000));
        press(&mut a, A);
        let cv = draw(&mut a);
        assert!(says(&cv, &t(&a, "st_copying", 2)));
        presses(&mut a, &[B, Up, A]);
        // the card still writes: the screen says so until the job ends, and B asks nothing more
        a.handle(part(Phase::Copying, 400_000_000));
        press(&mut a, B);
        let cv = shows_key(&mut a, "st_stopping", 0, lang);
        assert!(!says(&cv, a.texts.get("st_stopNote")) && cv.texts.iter().all(|x| x.0 != a.texts.get("st_writing") && x.0 != a.texts.get("st_stop")),"{:?}", cv.texts);
        go.send(()).unwrap();
        until(&mut a, &rx, |x| matches!(x, Answer::Done(_)));
        shows_key(&mut a, "st_stopped", 0, lang);
        assert!(!c.there("storage2/roms/snes/Game Y.sfc") && c.there("storage/roms/snes/Game Y.sfc"), "{lang}");
        assert!(a.start_live, "the games that live by the clock go on");
    }
}

#[test]
fn a_copy_in_its_thread_ends_with_the_console_still_answering() {
    let c = Cards::new("thread");
    let (mut a, rx, go) = apart(&c, "en");
    begin(&mut a, &rx);
    assert!(!c.there("storage2/roms/snes/Game Y.sfc"));
    let lock = c.service().join("use/copy");
    let old = std::time::SystemTime::UNIX_EPOCH + Duration::from_secs(1_700_000_000);
    fs::File::options().write(true).open(&lock).unwrap().set_modified(old).unwrap();
    go.send(()).unwrap();
    until(&mut a, &rx, |x| matches!(x, Answer::Done(Ok(()))));
    assert!(fs::metadata(&lock).unwrap().modified().unwrap() > old, "lume-sleep sees the copy advance");
    assert!(says(&draw(&mut a), "Copied to card 2"));
    assert!(c.there("storage2/roms/snes/Game Y.sfc"));
}

#[test]
fn every_failure_has_its_reason_in_the_three_languages() {
    use std::io::ErrorKind::{Other, ResourceBusy};
    let c = Cards::new("failures");
    let all: Vec<(Fail, &str)> = vec![
        (Fail::Job(JobError::NoRoom(412_000_000)), "st_fRoomT"),
        (Fail::Job(JobError::TooBig), "st_fFatT"),
        (Fail::Job(JobError::Differs), "st_fVerifyT"),
        (Fail::Job(JobError::From(Other)), "st_fReadT"),
        (Fail::Job(JobError::To(Other)), "st_fWriteT"),
        (Fail::Job(JobError::Taken), "st_fTakenT"),
        (Fail::Job(JobError::Kept), "st_fKeptT"),
        (Fail::Refused(Refused::SharedWith("snes/Some Other Game (Europe) (Disc 1).smc".into())), "st_fSharedT"),
        (Fail::Job(JobError::To(ResourceBusy)), "st_fBeforeT"),
        (Fail::Job(JobError::Unfinished(Other)), "st_fEndT"),
        (Fail::Unfinished, "st_fBeforeT"),
        (Fail::Gone, "st_fOutT"),
        (Fail::Busy, "st_fBusyT"),
        (Fail::Nothing, "st_fNoneT"),
        (Fail::Slots, "st_fSlotT"),
        (Fail::Refused(Refused::Outside), "st_fOutsideT"),
        (Fail::Refused(Refused::PartOf("Some Other Game (Europe) (Disc 1).m3u".into())), "st_fPartT"),
        (Fail::Other("x".into()), "st_fWriteT"),
    ];
    for lang in LANGS {
        let (mut a, rx, _go) = apart(&c, lang);
        begin(&mut a, &rx);
        for (i, (f, key)) in all.iter().enumerate() {
            if i > 0 {
                press(&mut a, A); // OK
                press(&mut a, A);
                until(&mut a, &rx, |x| matches!(x, Answer::Details { .. }));
                press(&mut a, A);
                until(&mut a, &rx, |x| matches!(x, Answer::Planned { .. }));
                presses(&mut a, &[Up, A]);
            }
            a.handle(Ev::Storage(Answer::Done(Err(f.clone()))));
            let text = a.texts.get(key).replace("{n}", "2").replace("{x}", if i == 0 { "412 MB" } else { "Some Other Game (Eur… 1)" });
            shows(&mut a, &text, &format!("{lang} {f:?}"));
            let f = focused(&mut a);
        assert_eq!(f, a.texts.get("st_ok"));
        }
    }
}

/// An answer that takes long shows that the card is being read, and B gives it up.
#[test]
fn a_slow_card_is_waited_for_with_a_word() {
    let c = Cards::new("slow");
    let mut a = c.app("en", true);
    // a thread that never answers
    a.storage_apart(|_| {}, || true);
    open(&mut a);
    draw(&mut a); // the fonts are ready
    let asked = std::time::Instant::now();
    presses(&mut a, &[Down, A]);
    let (early, wait) = (says(&draw(&mut a), "Reading"), a.wait());
    // (on a busy PC the picture alone may take longer than the wait)
    if asked.elapsed() < Duration::from_millis(250) {
        assert!(!early && wait.is_some_and(|d| d <= Duration::from_millis(250)));
    }
    std::thread::sleep(Duration::from_millis(260));
    assert!(a.handle(Ev::Tick));
    shows(&mut a, "Reading…", "slow");
    press(&mut a, B);
    assert!(says(&draw(&mut a), "free of") || says(&draw(&mut a), "Card 1"));
}

#[test]
fn what_a_cut_left_is_ended_when_the_launcher_starts() {
    let c = Cards::new("cut");
    // a copy that was cut before its files had names: undone
    c.write("storage2/system/lume/work/0", b"half");
    c.write("storage2/system/lume/work-journal", b"{ not json");
    let mut a = c.app("en", true);
    a.storage_recover();
    open(&mut a);
    assert!(c.there("storage/roms/snes/Game Y.sfc"));
}

#[cfg(feature = "sdl")]
#[test]
fn pictures() {
    let Some(dir) = common::shots_dir() else { return };
    let c = Cards::new("pictures");
    c.write("storage2/saves/snes/Game Y.srm", b"of card 2");
    for lang in LANGS {
        let mut eye = common::Eye::new(&dir);
        let mut a = c.app(lang, true);
        let mut shot = |a: &mut App<FakeSystem>, n: &str| eye.shot(a, &format!("storage-{n}-{lang}"));
        a.dock_focus = a.dock.iter().position(|d| *d == DockItem::Storage).unwrap();
        shot(&mut a, "dock");
        press(&mut a, A);
        shot(&mut a, "home");
        press(&mut a, A);
        shot(&mut a, "consoles");
        presses(&mut a, &[Down, A]);
        shot(&mut a, "games");
        to(&mut a, "Game Y");
        press(&mut a, A);
        shot(&mut a, "actions");
        presses(&mut a, &[Down, A]);
        shot(&mut a, "move");
        press(&mut a, B);
        let del = a.texts.get("st_del").to_string();
        to(&mut a, &del);
        press(&mut a, A);
        shot(&mut a, "delete");
        presses(&mut a, &[Up, Up, A]);
        shot(&mut a, "sure");
        let mut a = c.list(lang, STATES);
        shot(&mut a, "states");
        let mut a = c.list(lang, SAVES);
        presses(&mut a, &[A, A]);
        shot(&mut a, "over");
        let (mut a, rx, _go) = apart(&c, lang);
        begin(&mut a, &rx);
        a.handle(Ev::Storage(Answer::Progress(Progress { phase: Phase::Checking, done: 230_000_000, total: 412_000_000 })));
        shot(&mut a, "work");
        press(&mut a, B);
        shot(&mut a, "stop");
        press(&mut a, B);
        a.handle(Ev::Storage(Answer::Done(Err(Fail::Job(JobError::NoRoom(412_000_000))))));
        shot(&mut a, "room");
    }
}
