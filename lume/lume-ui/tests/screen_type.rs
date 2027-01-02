//! The rows "Screen type" of the handhelds and "Screen lines" of every system of RetroArch (openspec
//! game-integrity-effects 2.18, 2.19, D22, D23), in the options of
//! the console and of the game: where it is, what it keeps and its place at 640x480. The factory value
//! is the first of the catalog, whichever it is.

mod common;

use std::fs;

use common::{draw, press};
use lume_core::catalog::{Catalog, Lines};
use lume_core::options::{Layer, Options};
use lume_core::testdir::TestDir;
use lume_ui::app::App;
use lume_ui::canvas::{FakeCanvas, Rect};
use lume_ui::input::Action;
use lume_ui::system::FakeSystem;

const HAVE: [(&str, &str); 4] = [("gamegear", "a.gg"), ("wonderswan", "a.ws"), ("ngp", "a.ngp"), ("ngpc", "a.ngc")];
const HAVE_NOT: [(&str, &str); 4] = [("gb", "a.gb"), ("gbc", "a.gbc"), ("gba", "a.gba"), ("megadrive", "a.md")];

struct Card {
    root: TestDir,
    catalog: Catalog,
}

fn card(name: &str) -> Card {
    let root = TestDir::new(&format!("lume-ui-screen-{name}"));
    for (system, file) in HAVE.iter().chain(&HAVE_NOT) {
        let dir = root.join("storage/roms").join(system);
        fs::create_dir_all(&dir).unwrap();
        fs::write(dir.join(file), system).unwrap();
    }
    let catalog = common::catalog();
    common::index(&root, &catalog);
    Card { root, catalog }
}

impl Card {
    fn app(&self, lang: &str) -> App<FakeSystem> {
        let mut a = App::new(common::paths(&self.root), self.catalog.clone(), common::runners(), "aarch64", FakeSystem::default());
        a.settings.language = lang.into();
        a.texts = common::texts(lang);
        a
    }

    fn options(&self) -> Options {
        Options::new(self.root.join("storage/system/lume"))
    }

    /// (id, name in `lang`) of the kinds of screen, the factory one first.
    fn kinds(&self, lang: &str) -> Vec<(String, String)> {
        self.catalog.system("gamegear").unwrap().screen_types.iter().map(|t| (t.id.clone(), t.name.get(lang).to_string())).collect()
    }
}

fn kept(id: &str) -> Layer {
    Layer { screen: Some(id.into()), ..Default::default() }
}

/// The options of the game (`true`) or of the console, from the grid.
fn open(a: &mut App<FakeSystem>, system: &str, game: bool) {
    let file = HAVE.iter().chain(&HAVE_NOT).find(|g| g.0 == system).unwrap().1;
    a.focus_game(system, file).unwrap();
    for act in if game { &[Action::A, Action::Down, Action::Down, Action::A][..] } else { &[Action::Y] } {
        press(a, *act);
    }
}

fn close(a: &mut App<FakeSystem>, game: bool) {
    press(a, Action::B);
    if game {
        press(a, Action::B);
    }
}

fn rect(cv: &FakeCanvas, s: &str) -> Option<Rect> {
    cv.texts.iter().rev().find(|(t, _)| t == s).map(|(_, r)| *r)
}

fn pill(a: &App<FakeSystem>, cv: &FakeCanvas) -> Rect {
    cv.fills.iter().rev().find(|(r, c)| *c == a.theme.color("sel_bg") && r.w > 300 && r.h < 60).map(|(r, _)| *r).expect("focused row")
}

fn sheet(a: &App<FakeSystem>, cv: &FakeCanvas) -> Rect {
    cv.fills.iter().rev().find(|(r, c)| *c == a.theme.color("panel_bg") && r.w > 500).map(|(r, _)| *r).expect("sheet")
}

fn go_row(a: &mut App<FakeSystem>, label: &str) {
    for _ in 0..12 {
        let cv = draw(a);
        let p = pill(a, &cv);
        if rect(&cv, label).is_some_and(|r| r.y >= p.y && r.y < p.bottom() && r.x >= p.x) {
            return;
        }
        press(a, Action::Down);
    }
    panic!("no row {label}: {:?}", draw(a).texts);
}

fn near(a: i32, b: f32) -> bool {
    (a as f32 - b).abs() <= 1.5
}

#[test]
fn only_the_handhelds_that_are_not_game_boys_have_the_row() {
    let c = card("where");
    let mut a = c.app("pt");
    for (system, _) in HAVE.iter().chain(&HAVE_NOT) {
        for game in [true, false] {
            open(&mut a, system, game);
            assert_eq!(draw(&mut a).has_text("Tipo de tela"), HAVE.iter().any(|h| h.0 == *system), "{system} game={game}");
            close(&mut a, game);
        }
    }
}

#[test]
fn the_lines_in_every_system_of_retroarch_off_until_chosen() {
    let c = card("lines");
    let mut a = c.app("pt");
    let values = [(Lines::Rows, "Horizontais"), (Lines::Cols, "Verticais"), (Lines::Grid, "Pixels separados")];
    for system in ["gamegear", "gb", "megadrive"] {
        let file = HAVE.iter().chain(&HAVE_NOT).find(|g| g.0 == system).unwrap().1;
        // the console: off plainly, the three, and back to nothing chosen
        open(&mut a, system, false);
        go_row(&mut a, "Linhas");
        assert!(draw(&mut a).has_text("‹ Desligado ›"), "{:?}", draw(&mut a).texts);
        for (value, name) in values {
            press(&mut a, Action::Right);
            assert_eq!(c.options().system(system), lines(value));
            assert!(draw(&mut a).has_text(&format!("‹ {name} ›")), "{:?}", draw(&mut a).texts);
        }
        press(&mut a, Action::Right);
        assert_eq!(c.options().system(system), Layer::default());
        press(&mut a, Action::Right);
        close(&mut a, false);
        // the game inherits it, and can turn it off
        open(&mut a, system, true);
        go_row(&mut a, "Linhas");
        assert!(draw(&mut a).has_text("‹ Padrão (Horizontais) ›"), "{:?}", draw(&mut a).texts);
        for want in [lines(Lines::Off), lines(Lines::Cols), lines(Lines::Grid), Layer::default()] {
            press(&mut a, Action::Right);
            assert_eq!(c.options().game(system, file), want);
        }
        close(&mut a, true);
    }
}

fn lines(v: Lines) -> Layer {
    Layer { lines: Some(v), ..Default::default() }
}

#[test]
fn a_system_without_retroarch_has_no_lines() {
    let c = card("native");
    for (system, file) in [("saturn", "a.cue"), ("psp", "a.iso")] {
        let dir = c.root.join("storage/roms").join(system);
        fs::create_dir_all(&dir).unwrap();
        fs::write(dir.join(file), system).unwrap();
    }
    common::index(&c.root, &c.catalog);
    let mut a = c.app("pt");
    for (system, file) in [("saturn", "a.cue"), ("psp", "a.iso")] {
        a.focus_game(system, file).unwrap();
        press(&mut a, Action::Y);
        let cv = draw(&mut a);
        assert!(cv.has_text("Emulador") && !cv.has_text("Linhas"), "{system}: {:?}", cv.texts);
        press(&mut a, Action::B);
    }
}

#[test]
fn the_console_and_the_game_choose_with_the_inherited_value_shown() {
    let c = card("layers");
    let kinds = c.kinds("pt");
    let [(factory, factory_name), (second, second_name), (third, third_name)] = &kinds[..] else { panic!("{kinds:?}") };
    assert_eq!(factory_name, "Mais rastro");
    let mut a = c.app("pt");
    let row = |a: &mut App<FakeSystem>, game: bool| {
        open(a, "gamegear", game);
        go_row(a, "Tipo de tela");
    };
    // the console: the factory one plainly, and then the others, never the same one twice
    row(&mut a, false);
    assert!(draw(&mut a).has_text(&format!("‹ {factory_name} ›")), "{:?}", draw(&mut a).texts);
    for (id, name) in [(second, second_name), (third, third_name)] {
        press(&mut a, Action::Right);
        assert!(draw(&mut a).has_text(&format!("‹ {name} ›")), "{:?}", draw(&mut a).texts);
        assert_eq!(c.options().system("gamegear"), kept(id));
    }
    press(&mut a, Action::Right);
    assert_eq!(c.options().system("gamegear"), Layer::default());
    close(&mut a, false);
    // the game with nothing chosen anywhere
    row(&mut a, true);
    assert!(draw(&mut a).has_text(&format!("‹ Padrão ({factory_name}) ›")), "{:?}", draw(&mut a).texts);
    close(&mut a, true);
    // A steps too, as on the other rows
    row(&mut a, false);
    press(&mut a, Action::A);
    assert_eq!(c.options().system("gamegear"), kept(second));
    close(&mut a, false);
    // the game inherits it, and can go back to the factory one
    row(&mut a, true);
    assert!(draw(&mut a).has_text(&format!("‹ Padrão ({second_name}) ›")), "{:?}", draw(&mut a).texts);
    for want in [kept(factory), kept(third), Layer::default()] {
        press(&mut a, Action::Right);
        assert_eq!(c.options().game("gamegear", "a.gg"), want);
    }
    assert_eq!(c.options().system("gamegear"), kept(second));
}

/// The row stands right under Smoothing, one row (2.45 em, 39.2 px) lower, with its texts on the
/// same lines.
#[test]
fn the_row_matches_the_ruler_of_the_sheet() {
    let c = card("ruler");
    let factory = &c.kinds("pt")[0].1;
    let mut a = c.app("pt");
    for game in [true, false] {
        open(&mut a, "gamegear", game);
        go_row(&mut a, "Suavizar");
        let cv = draw(&mut a);
        let (above, smooth) = (pill(&a, &cv), rect(&cv, "Suavizar").unwrap());
        press(&mut a, Action::Down);
        let cv = draw(&mut a);
        let (p, label, s) = (pill(&a, &cv), rect(&cv, "Tipo de tela").unwrap(), sheet(&a, &cv));
        let value = cv.texts.iter().rev().find(|(t, _)| t.contains(factory)).unwrap().1;
        assert!(near(p.y, above.y as f32 + 39.2) && (p.x, p.w) == (above.x, above.w) && near(p.h, 39.2), "{p:?} {above:?}");
        assert!(label.x == smooth.x && near(label.x, p.x as f32 + 16.0) && near(label.y, p.y as f32 + 7.6) && near(label.h, 20.0), "{label:?}");
        assert!(near(value.right(), p.right() as f32 - 16.0) && near(value.y, p.y as f32 + 9.6) && near(value.h, 17.0), "{value:?}");
        // the lines, one row lower still
        press(&mut a, Action::Down);
        let cv = draw(&mut a);
        let (q, l) = (pill(&a, &cv), rect(&cv, "Linhas").unwrap());
        assert!(near(q.y, p.y as f32 + 39.2) && (q.x, q.w) == (p.x, p.w) && l.x == label.x && near(l.y, q.y as f32 + 7.6) && near(l.h, 20.0), "{q:?} {l:?}");
        // the sheet stays in the middle, clear of the status bar and of the hints
        assert!(near(s.y + s.h / 2, 240.0) && s.y >= 48 && s.bottom() <= 432, "{s:?}");
        close(&mut a, game);
    }
}

/// Every value in the three languages, chosen and inherited: nothing cut. Only with the image's
/// font (LUME_FONT), as the stand-in widths are wider than it.
#[test]
fn no_text_is_cut_in_the_three_languages() {
    if lume_ui::font::Font::bundled().is_none() {
        return;
    }
    let c = card("languages");
    let mut cut = Vec::new();
    for lang in ["en", "pt", "es"] {
        let mut a = c.app(lang);
        let labels = [a.texts.get("screen_type").to_string(), a.texts.get("lines").to_string()];
        let kinds = c.kinds(lang).into_iter().map(|(id, _)| ("wonderswan", &labels[0], kept(&id)));
        let all_lines = Lines::ALL.map(|v| ("megadrive", &labels[1], lines(v)));
        for (system, label, layer) in kinds.chain(all_lines) {
            c.options().set_system(system, &layer).unwrap();
            for game in [true, false] {
                open(&mut a, system, game);
                go_row(&mut a, label);
                let cv = draw(&mut a);
                let (l, p) = (rect(&cv, label).unwrap(), pill(&a, &cv));
                let value = cv.texts.iter().rev().find(|(_, r)| r.x > l.x && r.y > p.y && r.bottom() < p.bottom()).unwrap();
                if l.right() >= value.1.x || cv.clipped.contains(label) || cv.clipped.contains(&value.0) {
                    cut.push(format!("{lang} {system} game={game}: {value:?} {l:?}"));
                }
                close(&mut a, game);
            }
        }
    }
    assert!(cut.is_empty(), "{cut:#?}");
}

/// The pictures of the rows, to look at (LUME_SHOTS and the fonts; see tests/common).
#[cfg(feature = "sdl")]
#[test]
fn pictures() {
    let Some(dir) = common::shots_dir() else { return };
    let c = card("pictures");
    for lang in ["en", "pt", "es"] {
        let mut eye = common::Eye::new(&dir.join(lang));
        let mut a = c.app(lang);
        let label = a.texts.get("screen_type").to_string();
        for game in [true, false] {
            open(&mut a, "gamegear", game);
            go_row(&mut a, &label);
            eye.shot(&mut a, if game { "screen-type-game" } else { "screen-type-console" });
            close(&mut a, game);
        }
    }
}
