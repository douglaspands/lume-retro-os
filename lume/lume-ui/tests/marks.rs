//! The one list of two cards on the screen (second-card D6): SD1 and SD2 on a game that both
//! have, everywhere its name is, and nothing on any other; the cursor while card 2 comes and goes.

mod common;

use std::fs;
use std::os::unix::fs::OpenOptionsExt;

use common::{draw, press};
use image::{ImageFormat, Rgb, RgbImage};
use lume_core::catalog::Catalog;
use lume_core::gameid::Card;
use lume_core::link::{Console, LinkState, Member, Mode, Offer, Phase, Play, Reason};
use lume_core::testdir::TestDir;
use lume_ui::app::{App, DockItem, Ev, Exit, LinkStep, Screen};
use lume_ui::canvas::{FakeCanvas, Rect};
use lume_ui::input::Action::{self, *};
use lume_ui::system::FakeSystem;

const LONG: &str = "Game X and the Long Road Through the Seven Valleys of the North, Second Part";
const LANGS: [&str; 3] = ["en", "pt", "es"];

struct Cards {
    dir: TestDir,
    catalog: Catalog,
}

impl Cards {
    /// SNES: "Game X" and a long name on both cards, two games on each card alone; NES only on card
    /// 2. In the list: Alpha Field, Game X (1, 2), the long one (1, 2), Mid Valley (2), Omega Run,
    /// Zed Dash (2).
    fn new(name: &str) -> Cards {
        let c = Cards { dir: TestDir::new(&format!("lume-ui-marks-{name}")), catalog: common::catalog() };
        c.games("storage", "snes", &["Alpha Field", "Game X", LONG, "Omega Run"]);
        c.games("storage2", "snes", &["GAME X", LONG, "Mid Valley", "Zed Dash"]);
        c.games("storage2", "nes", &["Night Bus"]);
        common::index(&c.dir, &c.catalog);
        c
    }

    fn games(&self, card: &str, system: &str, names: &[&str]) {
        let dir = self.dir.join(card).join("roms").join(system);
        fs::create_dir_all(dir.join("images")).unwrap();
        let ext = if system == "nes" { "nes" } else { "sfc" };
        let mut list = String::from("<gameList>");
        for (i, g) in names.iter().enumerate() {
            fs::write(dir.join(format!("{g}.{ext}")), g).unwrap();
            // the files differ in case, the name on the screen does not
            let shown = if *g == "GAME X" { "Game X" } else { g };
            let k = (i % 5) as u8 * 40;
            RgbImage::from_fn(90, 120, |x, y| if (x / 15 + y / 15) % 2 == 0 { Rgb([50 + k, 90, 150]) } else { Rgb([40, 60 + k, 110]) })
                .save_with_format(dir.join(format!("images/{i}.png")), ImageFormat::Png)
                .unwrap();
            list += &format!("<game><path>./{g}.{ext}</path><name>{shown}</name><image>./images/{i}.png</image></game>");
        }
        fs::write(dir.join("gamelist.xml"), list + "</gameList>").unwrap();
    }

    fn app(&self, lang: &str) -> App<FakeSystem> {
        let mut a = App::new(common::paths(&self.dir), self.catalog.clone(), common::runners(), "aarch64", FakeSystem { batt: Some((82, false)), ..Default::default() });
        a.settings.language = lang.into();
        a.texts = common::texts(lang);
        a.clock_fixed = Some("14:35".into());
        a.card_run = self.dir.join("run-card");
        a.info_dir = self.dir.join("info");
        a.power_state = self.dir.join("no-power-state");
        a.power_fifo = self.dir.join("no-power");
        a.link_cmd = self.dir.join("no-link");
        a
    }

    fn arrives(&self, a: &mut App<FakeSystem>) {
        assert!(a.handle(Ev::Card2(common::card2(&self.dir, &self.catalog))));
    }

    /// With card 2 in.
    fn app2(&self, lang: &str) -> App<FakeSystem> {
        let mut a = self.app(lang);
        self.arrives(&mut a);
        a
    }

    /// A save state and a copy of the save of "Game X" on card 2, and a state on card 1.
    fn progress(&self) {
        for (card, stem) in [("storage", "Game X"), ("storage2", "GAME X")] {
            for dir in [self.dir.join(card).join("states/snes"), self.dir.join(card).join("states/snes").join(stem)] {
                fs::create_dir_all(&dir).unwrap();
                fs::write(dir.join(format!("{stem}.state1")), "s").unwrap();
            }
            let saves = self.dir.join(card).join("saves");
            fs::create_dir_all(saves.join("snes")).unwrap();
            fs::write(saves.join(format!("snes/{stem}.srm")), "sram").unwrap();
            lume_core::savecopy::SaveSet::of_content(&saves, "snes", stem).backup("20261220-164000").unwrap();
        }
    }
}

fn focused(a: &App<FakeSystem>) -> String {
    let g = a.grid.as_ref().unwrap();
    format!("{}:{}", a.lib.card(g.items[g.focus]).name(), a.lib.name(g.items[g.focus]))
}

/// The cursor on the `n`th game of the SNES list.
fn at(a: &mut App<FakeSystem>, n: usize) {
    a.focus_game("snes", "Alpha Field.sfc").unwrap();
    for _ in 0..n {
        press(a, Right);
    }
}

fn find<'a>(cv: &'a FakeCanvas, s: &str) -> &'a Rect {
    &cv.texts.iter().find(|(t, _)| t == s).unwrap_or_else(|| panic!("{s:?} not drawn: {:?}", cv.texts)).1
}

fn near(a: i32, b: f32) -> bool {
    (a as f32 - b).abs() <= 1.0
}

/// The marks on the screen: the tags of the covers, then the suffixes after a name.
fn marks(cv: &FakeCanvas) -> (Vec<&str>, Vec<&str>) {
    let of = |all: &[&str]| cv.texts.iter().map(|t| t.0.as_str()).filter(|t| all.contains(t)).collect();
    (of(&["SD1", "SD2"]), of(&["(SD1)", "(SD2)"]))
}

/// Nothing of the marks anywhere, in a text of its own or inside another.
fn unmarked(cv: &FakeCanvas) -> bool {
    !cv.texts.iter().any(|(t, _)| t.contains("SD1") || t.contains("SD2"))
}

/// The suffix right after the name and whole, the name cut when it has to be.
fn suffix_after(cv: &FakeCanvas, name: &str, suffix: &str) {
    let i = cv.texts.iter().position(|(t, _)| t == suffix).unwrap_or_else(|| panic!("no {suffix}: {:?}", cv.texts));
    let (n, s) = (&cv.texts[i - 1], cv.texts[i].1);
    assert_eq!(n.0, name);
    assert!(!cv.clipped.iter().any(|t| t == suffix) && s.right() <= 640, "{s:?}");
    if cv.clipped.iter().any(|t| t == name) {
        assert!(s.x > n.1.x, "after the cut name");
    } else {
        assert!(s.x >= n.1.right() && s.x <= n.1.right() + 10,"{:?} {s:?}", n.1);
    }
    assert_eq!(s.y, n.1.y, "on the same line");
}

/// The table of `design-das-telas.md` ("Cartão 2", 2026-12-29), at 640x480: the tag of the third
/// cover, focused, 52.5 x 25.7 at (412, 178.5); the long name from 22.4, 531.9 wide, its suffix from
/// 562.1 to 617.6. The widths of the letters are the ones of the font at hand (with LUME_FONT* the
/// prototype's own): what the prototype anchors is measured (edges, gaps, heights).
#[test]
fn the_grid_matches_the_prototype_ruler_in_the_three_languages() {
    let c = Cards::new("ruler");
    for lang in LANGS {
        let mut a = c.app2(lang);
        at(&mut a, 2);
        assert_eq!(focused(&a), "2:Game X");
        let mut cv = draw(&mut a);
        let bg = a.theme.color("panel_bg_opaque");
        let tag = cv.fills.iter().find(|(r, col)| *col == bg && near(r.right(), 464.5)).unwrap_or_else(|| panic!("{lang}: {:?}", cv.fills)).0;
        // from the bottom of its tile, as the prototype's: the launcher's tiles end 3.6 px lower
        // than the prototype's (they did before this)
        let tile = cv.fills.iter().find(|(_, col)| *col == a.theme.color("tile_bg_sel")).unwrap().0;
        assert!(near(tile.bottom() - tag.bottom(), 6.9) && near(tile.right() - tag.right(), 6.9) && near(tag.h, 25.7), "{lang}: tag {tag:?} in {tile:?}");
        let text = *find(&cv, "SD2");
        assert!(near(text.h, 19.2) && near(text.x, tag.x as f32 + 7.9) && near(tag.right() - text.right(), 7.9), "{lang}: {text:?} in {tag:?}");
        assert_eq!(cv.text_color("SD2"), Some(a.theme.color("fg")));
        // the other one's, not focused: a tile 3% smaller
        let one = *find(&cv, "SD1");
        assert!(near(text.x - one.x, 143.6 + 11.2 + 1.0) || (150..=160).contains(&(text.x - one.x)), "{lang}: {one:?} {text:?}");
        // the short name: both centered, 7.8 apart
        suffix_after(&cv, "Game X", "(SD2)");
        let (n, s) = (cv.texts.iter().rev().find(|t| t.0 == "Game X").unwrap().1, *find(&cv, "(SD2)"));
        assert!(near(s.x - n.right(), 7.8) && near((n.x + s.right()) / 2, 320.0), "{lang}: {n:?} {s:?}");
        assert_eq!(cv.text_color("(SD2)"), Some(a.theme.color("accent")));

        // the long one, on both cards
        for (n, suffix) in [(3, "(SD1)"), (4, "(SD2)")] {
            at(&mut a, n);
            cv = draw(&mut a);
            suffix_after(&cv, LONG, suffix);
            let (n, s) = (*find(&cv, LONG), *find(&cv, suffix));
            assert!(near(n.x, 22.4) && near(n.h, 22.4) && near(s.right(), 617.6), "{lang}: {n:?} {s:?}");
            assert!(n.y >= 382 && n.bottom() <= 414, "{lang}: the band 382.2 to 413.2: {n:?}");
            assert!(cv.clipped.iter().any(|t| t == LONG));
        }
    }
}

#[test]
fn only_a_repeated_game_has_a_mark() {
    let c = Cards::new("only");
    let mut a = c.app2("en");
    at(&mut a, 0);
    let mut names = Vec::new();
    for i in 0..8 {
        let cv = draw(&mut a);
        let (_, suffix) = marks(&cv);
        names.push(format!("{} {}", focused(&a), suffix.join("")));
        if i == 0 {
            // SD1 before SD2; Mid Valley, Alpha Field and Omega Run have nothing
            assert_eq!(marks(&cv).0, ["SD1", "SD2", "SD1", "SD2"]);
        }
        press(&mut a, Right);
    }
    let long = [format!("1:{LONG} (SD1)"), format!("2:{LONG} (SD2)")];
    assert_eq!(names, ["1:Alpha Field ", "1:Game X (SD1)", "2:Game X (SD2)", &long[0], &long[1], "2:Mid Valley ", "1:Omega Run ", "2:Zed Dash "]);
    // the list of a console that only card 2 has
    a.focus_game("nes", "Night Bus.nes").unwrap();
    assert!(unmarked(&draw(&mut a)));
}

#[test]
fn search_favorites_and_recents() {
    let c = Cards::new("lists");
    let mut a = c.app2("en");
    // the search: the name is what it was, and "sd2" finds nothing
    at(&mut a, 2);
    press(&mut a, X);
    a.search("game x");
    let cv = draw(&mut a);
    assert_eq!(marks(&cv), (vec!["SD1", "SD2", "SD1", "SD2"], vec!["(SD2)"]), "{:?}", cv.texts);
    suffix_after(&cv, "Game X", "(SD2)");
    a.search("sd2");
    assert!(a.grid.as_ref().unwrap().items.is_empty());
    a.search("game x");
    press(&mut a, B);
    assert_eq!(marks(&draw(&mut a)).0.len(), 4, "with the keyboard closed");

    // each card its own favorite and its own last time
    let two = lume_index::card2::Card2::open(&c.dir.join("run-card"), lume_index::Ctx { storage: c.dir.join("storage2"), catalog: c.catalog.clone(), tile: lume_index::DEFAULT_TILE }).unwrap();
    let one = lume_index::Ctx { storage: c.dir.join("storage"), catalog: c.catalog.clone(), tile: lume_index::DEFAULT_TILE };
    two.set_favorite("snes", "GAME X.sfc", true).unwrap();
    two.touch("snes", "GAME X.sfc", 1_700_000_200).unwrap();
    lume_index::touch(&one, "snes", "Game X.sfc", 1_700_000_100).unwrap();
    lume_index::touch(&one, "snes", "Omega Run.sfc", 1_700_000_300).unwrap();
    let list = |item: DockItem| {
        let mut a = c.app2("en");
        a.dock_focus = a.dock.iter().position(|d| *d == item).unwrap();
        press(&mut a, A);
        let shown: Vec<String> = a.grid.as_ref().unwrap().items.iter().map(|g| format!("{}:{}", a.lib.card(*g).name(), a.lib.name(*g))).collect();
        let cv = draw(&mut a);
        (shown, cv.texts.iter().filter(|t| t.0.contains("SD")).map(|t| t.0.clone()).collect::<Vec<_>>())
    };
    // only the SD2 is a favorite, and it still says so
    assert_eq!(list(DockItem::Favorites), (vec!["2:Game X".to_string()], vec!["SD2".to_string(), "(SD2)".into()]));
    assert_eq!(list(DockItem::Recent), (vec!["1:Omega Run".to_string(), "2:Game X".into(), "1:Game X".into()], vec!["SD2".to_string(), "SD1".into()]));
    lume_index::set_favorite(&one, "snes", "Game X.sfc", true).unwrap();
    assert_eq!(list(DockItem::Favorites).0, ["1:Game X", "2:Game X"]);
}

/// The sheets of a game: its menu, its Settings, its save states, the copies of its save.
#[test]
fn the_sheets_of_a_game_in_the_three_languages() {
    let c = Cards::new("sheets");
    c.progress();
    for lang in LANGS {
        for (n, name, suffix) in [(1, "Game X", "(SD1)"), (2, "Game X", "(SD2)"), (3, LONG, "(SD1)"), (4, LONG, "(SD2)")] {
            let mut a = c.app2(lang);
            at(&mut a, n);
            press(&mut a, A);
            let last = |cv: &FakeCanvas| {
                // the grid is under the sheet: its own name comes first
                let from = cv.texts.iter().rposition(|t| t.0 == suffix).unwrap();
                let (n, s) = (&cv.texts[from - 1], cv.texts[from].1);
                assert_eq!(n.0, name, "{lang}");
                assert!(s.x > n.1.x && !cv.clipped.iter().any(|t| t == suffix), "{lang}: {:?} {s:?}", n.1);
                (n.1, s)
            };
            // the sheet of 576 at x 32, 14.4 of padding: 28 px, the text ends at 593.6
            let cv = draw(&mut a);
            let (title, s) = last(&cv);
            assert!(near(title.h, 28.0) && near(title.x, 220.8) && s.right() <= 594, "{lang}: {title:?} {s:?}");
            assert_eq!(cv.text_colors[cv.texts.iter().rposition(|t| t.0 == suffix).unwrap()], a.theme.color("accent"));
            for k in [Down, Down, A] {
                press(&mut a, k);
            }
            assert!(last(&draw(&mut a)).1.right() <= 594, "{lang}: Settings");
            if name == LONG {
                continue;
            }
            for k in [B, Up, A] {
                press(&mut a, k);
            }
            // the save states: the game, its card, then "Save states · core", 8 px apart
            let cv = draw(&mut a);
            let (title, s) = last(&cv);
            assert!(near(title.x, 28.0) && near(title.h, 19.2), "{lang}: {title:?}");
            let sub = cv.texts.iter().rev().find(|t| t.0.contains(" · ") && t.1.y == s.y).unwrap().1;
            assert!(near(sub.x, s.right() as f32 + 8.0), "{lang}: {s:?} {sub:?}");
            // the copies, then the question of going back to one
            for k in [Up, A, A] {
                press(&mut a, k);
            }
            let all: Vec<String> = draw(&mut a).texts.into_iter().map(|t| t.0).collect();
            assert!(all.join(" ").contains(&format!("Game X {suffix}")), "{lang}: {all:?}");
        }
        // a game with no copy
        let mut a = c.app2(lang);
        at(&mut a, 5);
        press(&mut a, A);
        // (the tags of the covers stay under the sheet)
        assert!(marks(&draw(&mut a)).1.is_empty());
    }
}

/// The save states of a long name: the name gives way, never its card nor the line after it.
#[test]
fn the_save_states_of_a_long_name() {
    let c = Cards::new("states");
    for dir in [c.dir.join("storage2/states/snes"), c.dir.join(format!("storage2/states/snes/{LONG}"))] {
        fs::create_dir_all(&dir).unwrap();
        fs::write(dir.join(format!("{LONG}.state1")), "s").unwrap();
    }
    let mut a = c.app2("pt");
    at(&mut a, 4);
    for k in [A, Down, A] {
        press(&mut a, k);
    }
    let cv = draw(&mut a);
    let i = cv.texts.iter().rposition(|t| t.0 == "(SD2)").unwrap();
    assert_eq!(cv.texts[i - 1].0, LONG);
    assert!(cv.texts[i + 1].0.contains(" · ") && cv.texts[i + 1].1.x > cv.texts[i].1.right(), "{:?}", &cv.texts[i - 1..=i + 1]);
    assert!(!cv.clipped.iter().any(|t| t == "(SD2)"));
}

/// The screen of a game that opens, and what it leaves for the screens that lume-menu draws.
#[test]
fn a_game_that_opens_says_its_card() {
    let c = Cards::new("opens");
    for (n, name, mark) in [(0, "Alpha Field", None), (1, "Game X", Some(Card::One)), (2, "Game X", Some(Card::Two)), (4, LONG, Some(Card::Two)), (5, "Mid Valley", None)] {
        let mut a = c.app2("es");
        at(&mut a, n);
        press(&mut a, A);
        press(&mut a, A);
        assert_eq!(a.exit, Some(Exit::Launch));
        let cv = draw(&mut a);
        match mark {
            Some(m) => {
                suffix_after(&cv, name, &format!("({})", m.sd()));
                let (n, s) = (*find(&cv, name), *find(&cv, &format!("({})", m.sd())));
                // 28 px, 2 em of padding, the two centered
                assert!(near(n.h, 28.0) && n.x >= 32 && s.right() <= 608, "{n:?} {s:?}");
                assert!((n.x + s.right() - 640).abs() <= 2, "{n:?} {s:?}");
            }
            None => assert!(unmarked(&cv)),
        }
        let g = lume_core::loading::GameInfo::load(&a.runtime).unwrap();
        assert_eq!((g.name.as_str(), g.mark), (name, mark));
    }
}

fn session() -> LinkState {
    let console = |model: &str| Console { name: format!("Lume {model}"), model: model.into(), build: "20261221-120000".into(), arch: String::new() };
    LinkState { me: 2, pid: 77, session: "5f3a".into(), members: vec![Member { n: 1, console: console("r36s") }, Member { n: 2, console: console("ga36") }], ..LinkState::new(Phase::Session) }
}

fn invited(title: &str) -> LinkState {
    let offer = Offer { system: "snes".into(), core: "snes9x2005_plus_lume".into(), core_version: "1.36".into(), modes: vec![Mode { id: "pads".into(), max: 2 }], game: "unknown".into(), title: title.into(), no_game: false, bios: String::new(), options: String::new() };
    LinkState { phase: Phase::Invite, play: Some(Play { invite: 7, from: 1, offer, start: None, auto: false }), ..session() }
}

fn link(st: LinkState) -> Ev {
    Ev::Link(Some(Box::new(st)))
}

/// The matches: the list of games to pick from, and the sheets that name this console's game. What
/// the other console calls its game is written as it came.
#[test]
fn the_sheets_of_a_match_in_the_three_languages() {
    let c = Cards::new("link");
    fs::create_dir_all(c.dir.join("info")).unwrap();
    fs::write(c.dir.join("info/snes9x2005_plus_lume_libretro.info"), "display_version = \"1.36\"\n").unwrap();
    for lang in LANGS {
        let mut a = c.app2(lang);
        a.handle(link(session()));
        a.handle(link(invited("Another Game")));
        press(&mut a, Up);
        press(&mut a, A);
        assert_eq!(a.link_step(), Some(LinkStep::Pick));
        // the copies next to each other, SD1 first, and the ones of the long name whole
        let mut seen = Vec::new();
        for _ in 0..8 {
            let cv = draw(&mut a);
            assert!(!cv.clipped.iter().any(|t| t.starts_with("(SD")));
            for (i, (s, r)) in cv.texts.iter().enumerate().filter(|(_, t)| t.0.starts_with("(SD")) {
                assert!(r.right() <= 96 + 448 - 14 - 16, "{lang}: in the row: {r:?}");
                let row = format!("{} {s}", cv.texts[i - 1].0);
                if !seen.contains(&row) {
                    seen.push(row);
                }
            }
            press(&mut a, Down);
        }
        for w in [format!("Game X (SD1)|Game X (SD2)"), format!("{LONG} (SD1)|{LONG} (SD2)")] {
            let (one, two) = w.split_once('|').unwrap();
            let place = |s: &str| seen.iter().position(|x| x == s).unwrap_or_else(|| panic!("{lang}: {s} not in {seen:?}"));
            assert_eq!(place(two), place(one) + 1, "{lang}: {seen:?}");
        }

        // this console invites with the SD2: its sheet says so, and the end of it too
        let mut a = c.app2(lang);
        let fifo = c.dir.join(format!("cmd-{lang}"));
        let path = std::ffi::CString::new(fifo.to_str().unwrap()).unwrap();
        assert_eq!(unsafe { libc::mkfifo(path.as_ptr(), 0o600) }, 0);
        let mut requests = fs::OpenOptions::new().read(true).custom_flags(libc::O_NONBLOCK).open(&fifo).unwrap();
        a.link_cmd = fifo;
        a.handle(link(session()));
        at(&mut a, 2);
        for k in [A, Down, A] {
            press(&mut a, k);
        }
        assert_eq!(a.link_step(), Some(LinkStep::Waiting));
        let words = |a: &mut App<FakeSystem>| draw(a).texts.into_iter().map(|t| t.0).collect::<Vec<_>>().join(" ");
        assert!(words(&mut a).contains("Game X (SD2)"), "{lang}: {}", words(&mut a));
        // the other console gets the name alone
        let mut sent = String::new();
        let _ = std::io::Read::read_to_string(&mut requests, &mut sent);
        assert!(sent.contains("Game X") && !sent.contains("SD2"), "{sent}");
        // card 1's copy is taken away meanwhile: the name goes back to the plain one
        a.handle(link(LinkState { play: Some(Play { from: 2, ..invited("Game X").play.unwrap() }), ..invited("Game X") }));
        a.handle(link(LinkState { reason: Some(Reason::NoMode), ..session() }));
        assert_eq!(a.link_step(), Some(LinkStep::NoMode));
        assert!(words(&mut a).contains("Game X (SD2)"), "{lang}");
        fs::rename(c.dir.join("storage/roms/snes/Game X.sfc"), c.dir.join("away")).unwrap();
        common::index(&c.dir, &c.catalog);
        a.handle(Ev::Reload);
        let sheet = words(&mut a);
        assert!(sheet.contains("Game X") && !sheet.contains("(SD2)"), "{lang}: {sheet}");
        fs::rename(c.dir.join("away"), c.dir.join("storage/roms/snes/Game X.sfc")).unwrap();
        common::index(&c.dir, &c.catalog);
    }
}

/// With one card nothing changes: a launcher whose card 2 left draws what one that never saw a card
/// 2 draws, and a card 2 with no repeated game marks nothing.
#[test]
fn one_card_draws_what_it_drew() {
    let c = Cards::new("one");
    let walk: &[&[Action]] = &[&[], &[Right], &[Right], &[Right, A], &[Down, Down, A], &[B, B, X], &[B], &[B, B]];
    let (mut never, mut left) = (c.app("en"), c.app2("en"));
    left.handle(Ev::Card2(None));
    for a in [&mut never, &mut left] {
        a.focus_game("snes", "Alpha Field.sfc").unwrap();
    }
    for keys in walk {
        for k in *keys {
            press(&mut never, *k);
            press(&mut left, *k);
        }
        let (x, y) = (draw(&mut never), draw(&mut left));
        assert!(unmarked(&x));
        assert_eq!((&x.texts, &x.text_colors, &x.clipped), (&y.texts, &y.text_colors, &y.clipped), "{keys:?}");
        assert_eq!((&x.fills, &x.pictures), (&y.fills, &y.pictures), "{keys:?}");
        assert_eq!(never.current_state().to_text(), left.current_state().to_text());
    }
    // two cards, no copy
    for g in ["GAME X", LONG] {
        fs::remove_file(c.dir.join(format!("storage2/roms/snes/{g}.sfc"))).unwrap();
    }
    let mut a = c.app2("en");
    at(&mut a, 1);
    for _ in 0..4 {
        assert!(unmarked(&draw(&mut a)));
        press(&mut a, Right);
    }
}

/// After a game of card 2 the launcher starts with card 1's lists: the cursor waits next to the
/// game, goes to it when card 2 is read, and stays there if it never is.
#[test]
fn after_a_game_the_cursor_comes_back_to_its_card() {
    let c = Cards::new("back");
    for (n, waits, comes) in [(1, "1:Game X", "1:Game X"), (2, "1:Game X", "2:Game X"), (5, "1:Omega Run", "2:Mid Valley"), (7, "1:Omega Run", "2:Zed Dash"), (6, "1:Omega Run", "1:Omega Run")] {
        let mut a = c.app2("en");
        at(&mut a, n);
        a.current_state().save(&a.runtime).unwrap();
        let mut a = c.app("en");
        assert_eq!((a.screen, focused(&a).as_str()), (Screen::Grid, waits));
        c.arrives(&mut a);
        assert_eq!(focused(&a), comes);
        // and the same while the launcher is open
        a.handle(Ev::Card2(None));
        assert_eq!(focused(&a), waits);
    }
    // a console that only card 2 has: the one after it in the Dock, then its list
    let mut a = c.app2("en");
    a.focus_game("nes", "Night Bus.nes").unwrap();
    a.current_state().save(&a.runtime).unwrap();
    let mut a = c.app("en");
    let on = |a: &App<FakeSystem>| match a.dock[a.dock_focus] {
        DockItem::System(s) => a.lib.systems[s].id.clone(),
        d => format!("{d:?}"),
    };
    assert_eq!((a.screen, on(&a).as_str()), (Screen::Dock, "snes"));
    c.arrives(&mut a);
    assert_eq!((a.screen, focused(&a).as_str()), (Screen::Grid, "2:Night Bus"));
    a.handle(Ev::Card2(None));
    assert_eq!((a.screen, on(&a).as_str()), (Screen::Dock, "snes"));
    // the Dock on a console of card 1 stays on it
    c.arrives(&mut a);
    assert_eq!(on(&a), "snes");
}

/// Someone going through card 1 does not see the list jump: the game in focus and its row stay.
#[test]
fn the_list_does_not_jump_when_card_2_comes_or_goes() {
    let c = Cards::new("jump");
    let many: Vec<String> = (0..60).map(|i| format!("Story {i:02}")).collect();
    c.games("storage", "snes", &many.iter().map(String::as_str).collect::<Vec<_>>());
    c.games("storage2", "snes", &["Aaa", "Bbb", "Ccc", "Ddd", "Eee", "Story 10", "Story 11"]);
    common::index(&c.dir, &c.catalog);
    let mut a = c.app("en");
    for (steps, up) in [(30, 0), (30, 1), (59, 0), (0, 0)] {
        a.focus_game("snes", "Story 00.sfc").unwrap();
        for _ in 0..steps {
            press(&mut a, Right);
        }
        for _ in 0..up {
            press(&mut a, Up);
        }
        let place = |a: &mut App<FakeSystem>| {
            draw(a);
            let g = a.grid.as_ref().unwrap();
            (focused(a), g.focus / a.cols - g.top)
        };
        let before = place(&mut a);
        c.arrives(&mut a);
        let with = place(&mut a);
        a.handle(Ev::Card2(None));
        let after = place(&mut a);
        // (at the top of the list there is nothing above to keep the row with)
        assert_eq!((&with.0, &after), (&before.0, &before), "{steps} {up}");
        if steps == 30 {
            assert_eq!(with, before, "{steps} {up}");
        }
    }
}

/// The pictures to look at (LUME_SHOTS).
#[test]
#[cfg(feature = "sdl")]
fn the_pictures_to_look_at() {
    let Some(dir) = common::shots_dir() else { return };
    let c = Cards::new("shots");
    c.progress();
    for lang in LANGS {
        let mut a = c.app2(lang);
        let mut eye = common::Eye::new(&dir);
        let mut shot = |a: &mut App<FakeSystem>, what: &str| eye.shot(a, &format!("{lang}-{what}"));
        let keys = |a: &mut App<FakeSystem>, keys: &[Action]| keys.iter().for_each(|k| press(a, *k));
        at(&mut a, 2);
        shot(&mut a, "grid");
        at(&mut a, 4);
        shot(&mut a, "long");
        keys(&mut a, &[A]);
        shot(&mut a, "long-menu");
        keys(&mut a, &[B, X]);
        a.search("game");
        shot(&mut a, "search");
        keys(&mut a, &[B, B]);
        at(&mut a, 2);
        keys(&mut a, &[A]);
        shot(&mut a, "menu");
        keys(&mut a, &[Down, A]);
        shot(&mut a, "states");
        keys(&mut a, &[Up, A, A]);
        shot(&mut a, "copy-back");
        keys(&mut a, &[B, B, B, B]);
        at(&mut a, 2);
        keys(&mut a, &[A, A]);
        a.clock_cs = Some(0);
        shot(&mut a, "opening");
        let (mut a, mut eye) = (c.app2(lang), common::Eye::new(&dir));
        a.handle(link(session()));
        a.handle(link(invited("Another Game")));
        keys(&mut a, &[Up, A, Down]);
        eye.shot(&mut a, &format!("{lang}-pick"));
    }
}
