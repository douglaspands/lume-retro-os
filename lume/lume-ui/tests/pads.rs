//! The pad and the button profile in the launcher (openspec controller-profiles 3.1): the rows
//! "Pad" and "Buttons" of the console's and of the game's options, and the screen with the drawing
//! of what each button does, against the prototype measured at 640x480
//! (`docs/lume-launcher/design-das-telas.md`, "Controle e botões").

mod common;

use std::fs;

use common::{draw, press};
use lume_core::catalog::Catalog;
use lume_core::options::{Layer, Options};
use lume_core::testdir::TestDir;
use lume_ui::app::App;
use lume_ui::canvas::{FakeCanvas, Rect};
use lume_ui::input::Action;
use lume_ui::system::FakeSystem;

/// The systems with pads, each with a game of its own kind, and one without.
const GAMES: [(&str, &str); 8] =
    [("megadrive", "a.md"), ("sega32x", "a.32x"), ("saturn", "a.cue"), ("n64", "a.z64"), ("pcengine", "a.pce"), ("psx", "a.cue"), ("segacd", "a.cue"), ("nes", "a.nes")];

struct Card {
    root: TestDir,
    catalog: Catalog,
}

fn card(name: &str) -> Card {
    let root = TestDir::new(&format!("lume-ui-pads-{name}"));
    for (system, file) in GAMES {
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

    fn console(&self, system: &str, pad: &str, profile: &str) {
        self.options().set_system(system, &layer(pad, profile)).unwrap();
    }
}

fn layer(pad: &str, profile: &str) -> Layer {
    Layer { pad: Some(pad.into()), profile: Some(profile.into()), ..Default::default() }
}

fn file(system: &str) -> &'static str {
    GAMES.iter().find(|g| g.0 == system).unwrap().1
}

/// The game's Settings submenu, from the grid.
fn game_options(a: &mut App<FakeSystem>, system: &str) {
    a.focus_game(system, file(system)).unwrap();
    press(a, Action::A);
    press(a, Action::Down);
    press(a, Action::Down);
    press(a, Action::A);
}

/// The console's options, from the grid.
fn console_options(a: &mut App<FakeSystem>, system: &str) {
    a.focus_game(system, file(system)).unwrap();
    press(a, Action::Y);
}

/// Down to the row named `label` (the sheet opens on its first one).
fn go_row(a: &mut App<FakeSystem>, label: &str) {
    for _ in 0..12 {
        let cv = draw(a);
        let pill = pill(a, &cv);
        if rect(&cv, label).is_some_and(|r| r.y >= pill.y && r.y < pill.bottom() && r.x >= pill.x) {
            return;
        }
        press(a, Action::Down);
    }
    panic!("no row {label}: {:?}", draw(a).texts);
}

fn rect(cv: &FakeCanvas, s: &str) -> Option<Rect> {
    // the last one: the sheet is drawn over the grid
    cv.texts.iter().rev().find(|(t, _)| t == s).map(|(_, r)| *r)
}

fn text(cv: &FakeCanvas, s: &str) -> Rect {
    rect(cv, s).unwrap_or_else(|| panic!("no text {s}: {:?}", cv.texts))
}

fn pill(a: &App<FakeSystem>, cv: &FakeCanvas) -> Rect {
    cv.fills.iter().rev().find(|(r, c)| *c == a.theme.color("sel_bg") && r.w > 300 && r.h < 60).map(|(r, _)| *r).expect("focused row")
}

fn sheet(a: &App<FakeSystem>, cv: &FakeCanvas) -> Rect {
    cv.fills.iter().rev().find(|(r, c)| *c == a.theme.color("panel_bg") && r.w > 500).map(|(r, _)| *r).expect("sheet")
}

/// The value at the right of the row of `label`, without the ‹ › of the focused one. A value with
/// ◀▶ is several texts, joined here.
fn value(cv: &FakeCanvas, label: &str) -> String {
    let l = text(cv, label);
    let found: Vec<&str> = cv.texts.iter().filter(|(t, r)| *t != label && r.x > l.x && (r.y - l.y).abs() <= 6).map(|(t, _)| t.as_str()).collect();
    found.join("|").trim_start_matches("‹ ").trim_end_matches(" ›").trim().to_string()
}

fn near(a: i32, b: f32) -> bool {
    (a as f32 - b).abs() <= 1.5
}

#[test]
fn the_rows_show_only_where_there_is_a_choice() {
    let c = card("rows");
    let mut a = c.app("en");
    let has = |a: &mut App<FakeSystem>| {
        let cv = draw(a);
        (cv.has_text("Pad"), cv.has_text("Buttons"))
    };
    for (system, want) in [
        ("nes", (false, false)),
        // Automatic has one profile
        ("megadrive", (true, false)),
        ("segacd", (true, false)),
        ("sega32x", (true, true)),
        ("saturn", (true, true)),
        // one pad only
        ("n64", (false, true)),
        ("pcengine", (true, false)),
        ("psx", (true, false)),
    ] {
        game_options(&mut a, system);
        assert_eq!(has(&mut a), want, "game {system}");
        press(&mut a, Action::B);
        press(&mut a, Action::B);
        console_options(&mut a, system);
        assert_eq!(has(&mut a), want, "console {system}");
        press(&mut a, Action::B);
    }
}

#[test]
fn the_console_and_the_game_choose_with_the_inherited_value_shown() {
    let c = card("layers");
    let mut a = c.app("en");
    // the console: the catalog's value is shown plainly
    console_options(&mut a, "megadrive");
    go_row(&mut a, "Pad");
    assert_eq!(value(&draw(&mut a), "Pad"), "Automatic");
    press(&mut a, Action::Right); // Default -> 3 buttons (Automatic is what Default gives)
    assert_eq!(c.options().system("megadrive"), layer("3btn", "place"));
    press(&mut a, Action::Right);
    assert_eq!(c.options().system("megadrive"), layer("6btn", "fight"));
    assert_eq!(value(&draw(&mut a), "Pad"), "6 buttons");
    assert_eq!(value(&draw(&mut a), "Buttons"), "Fighting");
    go_row(&mut a, "Buttons");
    press(&mut a, Action::Right);
    assert_eq!(c.options().system("megadrive"), layer("6btn", "fight_block"));
    press(&mut a, Action::B);

    // the game inherits
    game_options(&mut a, "megadrive");
    assert_eq!(value(&draw(&mut a), "Pad"), "Default (6 buttons)");
    assert_eq!(value(&draw(&mut a), "Buttons"), "Default (Fighting with block)");
    // its own profile: Default, then the others of the pad
    go_row(&mut a, "Buttons");
    press(&mut a, Action::Right);
    assert_eq!(c.options().game("megadrive", "a.md"), layer("6btn", "fight"), "{:?}", draw(&mut a).texts);
    assert_eq!(value(&draw(&mut a), "Buttons"), "Fighting");
    assert_eq!(value(&draw(&mut a), "Pad"), "6 buttons");
    press(&mut a, Action::Left);
    assert_eq!(c.options().game("megadrive", "a.md"), Layer::default());
    // its own pad: another one starts in its first profile, and its profiles have no Default
    go_row(&mut a, "Pad");
    press(&mut a, Action::Right);
    assert_eq!(c.options().game("megadrive", "a.md"), layer("auto", "place"));
    press(&mut a, Action::Right);
    assert_eq!(c.options().game("megadrive", "a.md"), layer("3btn", "place"));
    go_row(&mut a, "Buttons");
    for want in ["action", "place", "action"] {
        press(&mut a, Action::Right);
        assert_eq!(c.options().game("megadrive", "a.md"), layer("3btn", want));
    }
    // Default on the pad drops both
    go_row(&mut a, "Pad");
    press(&mut a, Action::Right);
    assert_eq!(c.options().game("megadrive", "a.md"), Layer::default());
    assert_eq!(value(&draw(&mut a), "Pad"), "Default (6 buttons)");
    assert_eq!(c.options().system("megadrive"), layer("6btn", "fight_block"));
}

#[test]
fn the_screen_keeps_with_a_and_drops_with_b() {
    let c = card("panel");
    let mut a = c.app("en");
    game_options(&mut a, "megadrive");
    go_row(&mut a, "Pad");
    press(&mut a, Action::A);
    let cv = draw(&mut a);
    assert!(cv.has_text("Buttons") && cv.has_text("Only this game"), "{:?}", cv.texts);
    // Automatic has no profile row; 6 buttons brings it
    assert!(!cv.has_text("Profile"));
    press(&mut a, Action::Left);
    let cv = draw(&mut a);
    assert!(cv.has_text("Profile") && cv.has_text("6 buttons") && cv.has_text("Fighting"), "{:?}", cv.texts);
    press(&mut a, Action::Down);
    press(&mut a, Action::Right);
    assert!(draw(&mut a).has_text("Fighting with block"));
    // nothing is written while the screen is open, and B writes nothing
    assert_eq!(c.options().game("megadrive", "a.md"), Layer::default());
    press(&mut a, Action::B);
    assert_eq!(c.options().game("megadrive", "a.md"), Layer::default());
    // back on the row that opened it
    let cv = draw(&mut a);
    assert!(near(text(&cv, "Pad").y, pill(&a, &cv).y as f32 + 7.6));
    // A without a change makes no exception
    press(&mut a, Action::A);
    press(&mut a, Action::A);
    assert_eq!(c.options().game("megadrive", "a.md"), Layer::default());
    // A keeps
    press(&mut a, Action::A);
    press(&mut a, Action::Left);
    press(&mut a, Action::Down);
    press(&mut a, Action::Left);
    press(&mut a, Action::A);
    assert_eq!(c.options().game("megadrive", "a.md"), layer("6btn", "place"));
    // back to what the console gives: the exception goes away
    press(&mut a, Action::A);
    press(&mut a, Action::Right);
    press(&mut a, Action::A);
    assert_eq!(c.options().game("megadrive", "a.md"), Layer::default());

    // the console's screen writes the console's layer
    press(&mut a, Action::B);
    press(&mut a, Action::B);
    console_options(&mut a, "megadrive");
    go_row(&mut a, "Pad");
    press(&mut a, Action::A);
    assert!(draw(&mut a).has_text("All games"));
    press(&mut a, Action::Left);
    press(&mut a, Action::A);
    assert_eq!(c.options().system("megadrive"), layer("6btn", "fight"));
}

/// The value of a row of the screen: its text, and the triangles at both sides.
fn panel_row(cv: &FakeCanvas, label: &str, name: &str) -> (Rect, Rect) {
    (text(cv, label), text(cv, name))
}

#[test]
fn the_screen_matches_the_prototype_ruler() {
    let c = card("ruler");
    c.console("megadrive", "6btn", "fight");
    let mut a = c.app("pt");
    game_options(&mut a, "megadrive");
    go_row(&mut a, "Controle");
    press(&mut a, Action::A);
    let cv = draw(&mut a);
    // the sheet: 32; 50.9; 576 x 378.1
    let s = sheet(&a, &cv);
    assert!(near(s.x, 32.0) && near(s.y, 50.9) && near(s.w, 576.0) && near(s.h, 378.1), "{s:?}");
    // the title 28 px at (46.4, 65.3), the scope 24 px ending at 593.6, 4 px lower
    let title = text(&cv, "Botões");
    assert!(near(title.x, 46.4) && near(title.y, 65.3) && near(title.h, 28.0), "{title:?}");
    let scope = text(&cv, "Só neste jogo");
    assert!(near(scope.right(), 593.6) && near(scope.y, 69.3) && near(scope.h, 24.0), "{scope:?}");
    // the rows 42.2 tall from 100.3, 547.2 wide
    let p = pill(&a, &cv);
    assert!(near(p.x, 46.4) && near(p.y, 100.3) && near(p.w, 547.2) && near(p.h, 42.2), "{p:?}");
    let (l, v) = panel_row(&cv, "Controle", "6 botões");
    assert!(near(l.x, 62.4) && near(l.y, 107.9) && near(l.h, 20.0) && near(v.y, 109.9) && near(v.h, 17.0), "{l:?} {v:?}");
    assert!(near(v.right(), 563.4), "the triangle up to 577.6 after it: {v:?}");
    let (l, v) = panel_row(&cv, "Perfil", "Luta");
    assert!(near(l.y, 150.1) && near(v.y, 152.1), "{l:?} {v:?}");
    // the drawing, 544 x 222 at (48, 192.7): the shapes of the prototype
    let shape = |x: f32, y: f32, w: f32, h: f32| assert!(cv.fills.iter().any(|(r, _)| near(r.x, x) && near(r.y, y) && near(r.w, w) && near(r.h, h)), "no shape at {x}, {y} {w}x{h}");
    shape(50.0, 254.7, 540.0, 156.0);
    shape(228.0, 268.7, 148.0, 120.0);
    for x in [68.0, 160.0, 428.0, 520.0] {
        shape(x, 196.7, 52.0, 26.0);
    }
    shape(155.0, 359.7, 38.0, 38.0);
    shape(415.0, 359.7, 38.0, 38.0);
    for (x, y) in [(486.0, 320.7), (486.0, 284.7), (460.0, 302.7), (512.0, 302.7)] {
        shape(x, y, 32.0, 32.0);
    }
    // L1 is Z and R1 is C (6 buttons, Fighting); 19 px in the accent, under the shoulders
    let center = |r: Rect| (r.x as f32 + r.w as f32 / 2.0, r.y as f32 + r.h as f32 / 2.0);
    let label = |s: &str, x: f32, y: f32| {
        let found = cv.texts.iter().enumerate().find(|(_, (t, r))| t == s && (center(*r).0 - x).abs() <= 2.0 && (center(*r).1 - y).abs() <= 2.0);
        let (i, (_, r)) = found.unwrap_or_else(|| panic!("no {s} at {x}, {y}: {:?}", cv.texts));
        (cv.text_colors[i], r.h)
    };
    let (accent, muted) = (a.theme.color("accent"), a.theme.color("muted"));
    assert_eq!(label("Z", 186.0, 236.7), (accent, 19));
    assert_eq!(label("C", 454.0, 236.7), (accent, 19));
    assert_eq!(label("–", 94.0, 236.7), (muted, 19));
    assert_eq!(label("–", 546.0, 236.7), (muted, 19));
    // the sticks do nothing here
    assert_eq!(label("–", 174.0, 345.7), (muted, 19));
    assert_eq!(label("–", 434.0, 345.7), (muted, 19));
    // the console's names of the buttons, 16 px in the shapes
    assert_eq!(label("L1", 186.0, 209.7), (muted, 16));
    // the four in front: the button's name inside, what it does outside
    assert_eq!(label("X", 502.0, 300.7), (muted, 16));
    assert_eq!(label("Y", 502.0, 273.7), (accent, 19));
    assert_eq!(label("A", 502.0, 367.7), (accent, 19));
    assert_eq!(label("X", 447.8, 317.7), (accent, 19));
    assert_eq!(label("B", 556.3, 317.7), (accent, 19));
}

#[test]
fn psx_symbols_and_n64_arrows_are_drawn() {
    let c = card("symbols");
    let mut a = c.app("en");
    game_options(&mut a, "psx");
    go_row(&mut a, "Pad");
    press(&mut a, Action::A);
    let cv = draw(&mut a);
    let accent = a.theme.color("accent");
    // □ left of Y, △ over X, ✕ under B, ○ right of A: fills in the accent, no text
    for (x, y) in [(447.8, 296.6), (502.0, 252.6), (502.0, 346.6), (556.3, 296.6)] {
        let dots = cv.fills.iter().filter(|(r, col)| *col == accent && (r.x as f32 - x).abs() <= 10.0 && (r.y as f32 - y).abs() <= 10.0).count();
        assert!(dots > 6, "no symbol at {x}, {y}: {dots}");
    }
    assert!(!cv.texts.iter().any(|(t, _)| t.chars().any(|ch| "□△○✕◀▶▲▼".contains(ch))), "{:?}", cv.texts);
    press(&mut a, Action::B);
    press(&mut a, Action::B);
    press(&mut a, Action::B);
    c.console("n64", "standard", "fight");
    game_options(&mut a, "n64");
    go_row(&mut a, "Buttons");
    press(&mut a, Action::A);
    let cv = draw(&mut a);
    // one pad: one row, and the sheet 336 tall from 72
    let s = sheet(&a, &cv);
    assert!(near(s.y, 72.0) && near(s.h, 336.0), "{s:?}");
    assert!(cv.has_text("Stick") && !cv.texts.iter().any(|(t, _)| t.contains('▲') || t.contains('◀')), "{:?}", cv.texts);
}

#[test]
fn two_buttons_show_the_turbo() {
    let c = card("turbo");
    let mut a = c.app("en");
    game_options(&mut a, "pcengine");
    go_row(&mut a, "Pad");
    press(&mut a, Action::A);
    let cv = draw(&mut a);
    assert!(cv.has_text("I turbo") && cv.has_text("II turbo"), "{:?}", cv.texts);
    press(&mut a, Action::Right);
    let cv = draw(&mut a);
    assert!(!cv.texts.iter().any(|(t, _)| t.contains("turbo")) && cv.has_text("VI"), "{:?}", cv.texts);
}

/// Every pad and profile of every system, in the three languages: the rows of the options and the
/// screen, with no text cut, out of its sheet or over another one of the drawing. Only with the
/// image's font (LUME_FONT): the stand-in widths are wider than it and cut what it does not.
#[test]
fn no_text_overflows_in_the_three_languages() {
    if lume_ui::font::Font::bundled().is_none() {
        return;
    }
    let c = card("languages");
    let catalog = common::catalog();
    let mut bad = std::collections::BTreeSet::new();
    for lang in ["en", "pt", "es"] {
        let mut a = c.app(lang);
        let (pad_row, map_row) = (a.texts.get("pads_pad").to_string(), a.texts.get("pads_map").to_string());
        for s in catalog.systems.iter().filter(|s| !s.pads.is_empty() && GAMES.iter().any(|g| g.0 == s.id)) {
            for p in &s.pads {
                for f in &p.profiles {
                    c.console(&s.id, &p.id, &f.id);
                    for game in [true, false] {
                        if game {
                            game_options(&mut a, &s.id);
                        } else {
                            console_options(&mut a, &s.id);
                        }
                        let label = if s.pads.len() > 1 { &pad_row } else { &map_row };
                        press(&mut a, Action::B);
                        if game {
                            press(&mut a, Action::B);
                        }
                        // what the screen under the sheet writes
                        let under = draw(&mut a).texts;
                        if game {
                            game_options(&mut a, &s.id);
                        } else {
                            console_options(&mut a, &s.id);
                        }
                        go_row(&mut a, label);
                        let mut check = |a: &mut App<FakeSystem>, what: &str| {
                            let cv = draw(a);
                            let sh = sheet(a, &cv);
                            let shown: Vec<&(String, Rect)> = cv.texts.iter().filter(|x| sh.contains(&x.1) && !under.contains(x)).collect();
                            assert!(shown.len() > 4, "{:?}", cv.texts);
                            for (i, (t, r)) in shown.iter().enumerate() {
                                if cv.clipped.contains(t) {
                                    bad.insert(format!("{lang} {} {} {} {what} game={game}: cut {t}", s.id, p.id, f.id));
                                }
                                for (u, q) in &shown[i + 1..] {
                                    if r.x < q.right() && q.x < r.right() && r.y + 2 < q.bottom() && q.y + 2 < r.bottom() {
                                        bad.insert(format!("{lang} {} {} {} {what} game={game}: {t} over {u}", s.id, p.id, f.id));
                                    }
                                }
                            }
                        };
                        check(&mut a, "options");
                        press(&mut a, Action::A);
                        check(&mut a, "screen");
                        press(&mut a, Action::B);
                        press(&mut a, Action::B);
                        if game {
                            press(&mut a, Action::B);
                        }
                    }
                }
            }
        }
    }
    assert!(bad.is_empty(), "{} problems:\n{}", bad.len(), bad.into_iter().collect::<Vec<_>>().join("\n"));
}

/// The pictures of the screens, to look at (LUME_SHOTS and the fonts; see tests/common).
#[cfg(feature = "sdl")]
#[test]
fn pictures() {
    let Some(dir) = common::shots_dir() else { return };
    let c = card("pictures");
    for lang in ["en", "pt", "es"] {
        let mut eye = common::Eye::new(&dir.join(lang));
        let mut a = c.app(lang);
        for (system, pad, profile, name) in [
            ("megadrive", "6btn", "fight", "megadrive"),
            ("n64", "standard", "fight", "n64"),
            ("n64", "standard", "platform", "n64-platform"),
            ("pcengine", "2btn", "place", "pcengine-turbo"),
            ("psx", "dualshock", "same", "psx"),
            ("saturn", "3d", "fight_right", "saturn"),
        ] {
            c.console(system, pad, profile);
            game_options(&mut a, system);
            let row = a.texts.get(if system == "n64" { "pads_map" } else { "pads_pad" }).to_string();
            go_row(&mut a, &row);
            eye.shot(&mut a, &format!("{name}-game-options"));
            press(&mut a, Action::A);
            eye.shot(&mut a, &format!("{name}-screen"));
            press(&mut a, Action::B);
            press(&mut a, Action::B);
            press(&mut a, Action::B);
            console_options(&mut a, system);
            go_row(&mut a, &row);
            eye.shot(&mut a, &format!("{name}-console-options"));
            press(&mut a, Action::B);
        }
    }
}
