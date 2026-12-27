//! The sheet of the lost time in place of a game that lives by the clock (openspec tamagotchi-core
//! D4): the game does not open until somebody sets the time. It is the sheet of tests/bios.rs with
//! the two rows of a question.

mod common;

use std::fs;

use common::{draw, press};
use lume_core::testdir::TestDir;
use lume_ui::app::{App, Exit, Screen};
use lume_ui::canvas::FakeCanvas;
use lume_ui::input::Action;
use lume_ui::system::FakeSystem;

struct Card {
    root: TestDir,
    catalog: lume_core::catalog::Catalog,
}

fn card(name: &str) -> Card {
    let root = TestDir::new(&format!("lume-ui-clock-{name}"));
    let roms = root.join("storage/roms");
    for s in ["tamagotchi", "nes"] {
        fs::create_dir_all(roms.join(s)).unwrap();
    }
    fs::write(roms.join("tamagotchi/pet.b"), b"x").unwrap();
    fs::write(roms.join("nes/game.nes"), b"x").unwrap();
    let catalog = common::catalog();
    common::index(&root, &catalog);
    Card { root, catalog }
}

impl Card {
    fn mark(&self, name: &str, there: bool) {
        let p = self.root.join("storage/system").join(name);
        fs::create_dir_all(p.parent().unwrap()).unwrap();
        match there {
            true => fs::write(p, "ntp 1798334912\n").unwrap(),
            false => fs::remove_file(p).unwrap(),
        }
    }

    fn start(&self, lang: &str, system: &str, file: &str) -> App<FakeSystem> {
        let mut a = App::new(common::paths(&self.root), self.catalog.clone(), common::runners(), "aarch64", FakeSystem::default());
        a.settings.language = lang.into();
        a.texts = common::texts(lang);
        a.focus_game(system, file).unwrap();
        press(&mut a, Action::A);
        press(&mut a, Action::A);
        a
    }
}

fn text(cv: &FakeCanvas) -> String {
    cv.texts.iter().map(|(t, _)| t.as_str()).collect::<Vec<_>>().join(" ")
}

fn opened(c: &Card, a: &App<FakeSystem>) -> bool {
    let file = c.root.join("run/launch").exists();
    assert_eq!(a.exit == Some(Exit::Launch), file);
    if file {
        fs::remove_file(c.root.join("run/launch")).unwrap();
    }
    file
}

#[test]
fn the_pet_opens_only_with_the_right_time() {
    let c = card("gate");
    // never set
    let a = c.start("en", "tamagotchi", "pet.b");
    assert!(!opened(&c, &a) && a.overlay_open());
    // set
    c.mark("clock-set", true);
    let a = c.start("en", "tamagotchi", "pet.b");
    assert!(opened(&c, &a) && !a.overlay_open());
    // the battery ran out: set once, lost since
    c.mark("clock-lost", true);
    let mut a = c.start("en", "tamagotchi", "pet.b");
    assert!(!opened(&c, &a));
    assert!(text(&draw(&mut a)).contains("The clock is wrong"));
    // any other system does not care
    let a = c.start("en", "nes", "game.nes");
    assert!(opened(&c, &a));
    c.mark("clock-lost", false);
    let a = c.start("en", "tamagotchi", "pet.b");
    assert!(opened(&c, &a));
}

#[test]
fn not_now_goes_back_to_the_game_and_set_the_time_to_its_fields() {
    let c = card("keys");
    // the focus starts on "Not now"
    for keys in [&[Action::A][..], &[Action::B], &[Action::Up, Action::Down, Action::A], &[Action::Up, Action::B]] {
        let mut a = c.start("en", "tamagotchi", "pet.b");
        keys.iter().for_each(|k| press(&mut a, *k));
        assert!(!a.overlay_open() && !opened(&c, &a) && a.screen == Screen::Grid, "{keys:?}");
        assert_eq!(a.current_state().game_path, "pet.b");
    }
    let mut a = c.start("en", "tamagotchi", "pet.b");
    press(&mut a, Action::Up);
    press(&mut a, Action::A);
    assert_eq!((a.screen, a.time_edit.is_some(), a.panel_focus.is_some()), (Screen::Settings, true, true));
    // out of the fields, out of the Settings: the game again
    press(&mut a, Action::B);
    press(&mut a, Action::B);
    assert_eq!((a.screen, a.current_state().game_path.as_str()), (Screen::Grid, "pet.b"));
}

#[test]
fn the_texts_fit_in_the_three_languages() {
    let c = card("langs");
    for (lang, want) in [
        ("pt", "O relógio está errado O console perdeu a hora, e o Tamagotchi vive por ela. Acerte a hora para jogar. Acertar a hora Agora não"),
        ("en", "The clock is wrong The console lost the time, and Tamagotchi lives by it. Set the time to play. Set the time Not now"),
        ("es", "El reloj está mal La consola perdió la hora, y Tamagotchi vive por ella. Ajusta la hora para jugar. Ajustar la hora Ahora no"),
    ] {
        let mut a = c.start(lang, "tamagotchi", "pet.b");
        let cv = draw(&mut a);
        assert!(text(&cv).contains(want), "{lang}: {:?}", cv.texts);
        assert!(cv.clipped.is_empty(), "{lang}: {:?}", cv.clipped);
        // the sheet holds all of it
        let bg = a.theme.color("panel_bg");
        let sheet = cv.fills.iter().rev().find(|(r, k)| *k == bg && r.w > 300).unwrap().0;
        let first = cv.texts.iter().position(|(t, _)| want.starts_with(t.as_str()) && t.len() > 1).unwrap();
        for (t, r) in &cv.texts[first..] {
            if want.contains(t.as_str()) && t.len() > 3 {
                assert!(r.x >= sheet.x && r.right() <= sheet.right() && r.y >= sheet.y && r.bottom() <= sheet.bottom(), "{lang}: {t} {r:?} {sheet:?}");
            }
        }
    }
}
