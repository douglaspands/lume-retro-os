//! A console with one card is what it was before the second card (openspec second-card, D6): the
//! files the launcher leaves, byte for byte, and, with LUME_SHOTS, a picture of every screen that
//! shows the name of a game, to compare with the same walk on another version of the code.

mod common;

use std::fs;
use std::path::Path;

use common::press;
use image::{ImageFormat, Rgb, RgbImage};
use lume_core::link::{Console, LinkState, Member, Mode, Offer, Phase, Play};
use lume_core::testdir::TestDir;
use lume_ui::app::{App, DockItem, Ev, Exit};
use lume_ui::input::Action::{self, *};
use lume_ui::system::FakeSystem;

const LONG: &str = "Game X and the Long Road Through the Seven Valleys of the North, Second Part";

fn card(name: &str) -> TestDir {
    let d = TestDir::new(&format!("lume-ui-single-{name}"));
    let snes = d.join("storage/roms/snes");
    fs::create_dir_all(snes.join("images")).unwrap();
    let mut list = String::from("<gameList>");
    for (i, g) in ["Alpha Field", "Game X", LONG, "Omega Run"].iter().enumerate() {
        fs::write(snes.join(format!("{g}.sfc")), g).unwrap();
        // the last one has no cover
        if i < 3 {
            RgbImage::from_pixel(90, 120, Rgb([60 + 60 * i as u8, 90, 160])).save_with_format(snes.join(format!("images/{i}.png")), ImageFormat::Png).unwrap();
            let favorite = if i == 1 { "<favorite>true</favorite><lastplayed>20261201T100000</lastplayed>" } else { "" };
            list += &format!("<game><path>./{g}.sfc</path><name>{g}</name><image>./images/{i}.png</image>{favorite}</game>");
        }
    }
    fs::write(snes.join("gamelist.xml"), list + "</gameList>").unwrap();
    let states = d.join("storage/states/snes/Game X");
    fs::create_dir_all(&states).unwrap();
    for dir in [states.clone(), states.parent().unwrap().to_path_buf()] {
        // a fixed time: the list of the save states shows it
        let state = fs::File::create(dir.join("Game X.state1")).unwrap();
        state.set_modified(std::time::UNIX_EPOCH + std::time::Duration::from_secs(1_780_000_000)).unwrap();
    }
    let saves = d.join("storage/saves");
    fs::create_dir_all(saves.join("snes")).unwrap();
    fs::write(saves.join("snes/Game X.srm"), "sram").unwrap();
    lume_core::savecopy::SaveSet::of_content(&saves, "snes", "Game X").backup("20261220-164000").unwrap();
    fs::create_dir_all(d.join("info")).unwrap();
    fs::write(d.join("info/snes9x2005_plus_lume_libretro.info"), "display_version = \"1.36\"\n").unwrap();
    common::index(&d, &common::catalog());
    d
}

fn app(d: &Path, lang: &str) -> App<FakeSystem> {
    let mut a = App::new(common::paths(d), common::catalog(), common::runners(), "aarch64", FakeSystem { batt: Some((82, false)), ..Default::default() });
    a.settings.language = lang.into();
    a.texts = common::texts(lang);
    a.clock_fixed = Some("14:35".into());
    a.info_dir = d.join("info");
    a.power_state = d.join("no-power-state");
    a.power_fifo = d.join("no-power");
    a.link_cmd = d.join("no-link");
    a.card_run = d.join("run-card");
    a
}

fn session() -> LinkState {
    let console = |model: &str| Console { name: format!("Lume {model}"), model: model.into(), build: "20261221-120000".into(), arch: String::new() };
    LinkState { me: 2, pid: 77, session: "5f3a".into(), members: vec![Member { n: 1, console: console("r36s") }, Member { n: 2, console: console("ga36") }], ..LinkState::new(Phase::Session) }
}

fn invited(title: &str) -> LinkState {
    let offer = Offer { system: "snes".into(), core: "snes9x2005_plus_lume".into(), core_version: "1.36".into(), modes: vec![Mode { id: "pads".into(), max: 2 }], game: "unknown".into(), title: title.into(), no_game: false, bios: String::new(), options: String::new() };
    LinkState { phase: Phase::Invite, play: Some(Play { invite: 7, from: 1, offer, start: None, auto: false }), ..session() }
}

/// The files the launcher leaves when it opens a game: no word of a card in any of them.
#[test]
fn the_files_of_a_game_are_the_ones_of_before() {
    let d = card("files");
    let mut a = app(&d, "en");
    a.focus_game("snes", "Game X.sfc").unwrap();
    press(&mut a, A);
    press(&mut a, A);
    assert_eq!(a.exit, Some(Exit::Launch));
    a.current_state().save(&a.runtime).unwrap();
    let system = &a.lib.systems[0].name;
    let mut seen = Vec::new();
    for e in fs::read_dir(d.join("run")).unwrap().chain(fs::read_dir(d.join("run/lume")).into_iter().flatten()) {
        let p = e.unwrap().path();
        let Ok(text) = fs::read_to_string(&p) else { continue };
        match p.file_name().unwrap().to_str().unwrap() {
            "loading-game" => assert_eq!(text, format!("name=Game X\nsystem={system}\n")),
            "state" => assert_eq!(text, "screen=grid\ndock=sys:snes\nlist=sys:snes\ngame_system=snes\ngame_path=Game X.sfc\nfilter=\nsettings=0\n"),
            "launch" => assert!(!text.contains("card=") && !text.contains("SD1") && text.contains("\npath=Game X.sfc\n"), "{text}"),
            _ => continue,
        }
        seen.push(p);
    }
    assert_eq!(seen.len(), 3, "{seen:?}");
}

/// Every screen with the name of a game, on the real drawing. The same walk on the code of before
/// gives the same files.
#[test]
#[cfg(feature = "sdl")]
fn the_screens_to_compare() {
    let Some(dir) = common::shots_dir() else { return };
    let d = card("screens");
    for lang in ["en", "pt", "es"] {
        let mut eye = common::Eye::new(&dir.join("single"));
        let mut a = app(&d, lang);
        let mut n = 0;
        let mut shot = |a: &mut App<FakeSystem>, what: &str| {
            n += 1;
            eye.shot(a, &format!("{lang}-{n:02}-{what}"));
        };
        let keys = |a: &mut App<FakeSystem>, keys: &[Action]| keys.iter().for_each(|k| press(a, *k));
        shot(&mut a, "dock");
        for (path, what) in [("Alpha Field.sfc", "grid"), ("Game X.sfc", "grid"), ("Omega Run.sfc", "nocover")] {
            a.focus_game("snes", path).unwrap();
            shot(&mut a, what);
        }
        a.focus_game("snes", &format!("{LONG}.sfc")).unwrap();
        shot(&mut a, "long");
        keys(&mut a, &[A]);
        shot(&mut a, "long-menu");
        keys(&mut a, &[B, X]);
        a.search("game");
        shot(&mut a, "search");
        keys(&mut a, &[B]);
        shot(&mut a, "filtered");
        a.focus_game("snes", "Game X.sfc").unwrap();
        a.search("");
        keys(&mut a, &[A]);
        shot(&mut a, "menu");
        keys(&mut a, &[Down, Down, A]);
        shot(&mut a, "settings");
        keys(&mut a, &[B, Up, A]);
        shot(&mut a, "states");
        keys(&mut a, &[Down, X]);
        shot(&mut a, "delete");
        keys(&mut a, &[B, Up, Up, A]);
        shot(&mut a, "copies");
        keys(&mut a, &[A]);
        shot(&mut a, "copy-back");
        assert_eq!(a.exit, None, "the walk is still in the lists");
        for item in [DockItem::Favorites, DockItem::Recent] {
            keys(&mut a, &[B, B, B, B, B, B]);
            a.dock_focus = a.dock.iter().position(|i| *i == item).unwrap();
            keys(&mut a, &[A]);
            shot(&mut a, "list");
        }
        for title in ["Another Game", "Game X"] {
            let mut a2 = app(&d, lang);
            let mut eye = common::Eye::new(&dir.join("single"));
            a2.handle(Ev::Link(Some(Box::new(session()))));
            a2.handle(Ev::Link(Some(Box::new(invited(title)))));
            eye.shot(&mut a2, &format!("{lang}-invite-{title}"));
            keys(&mut a2, &[Up, A]);
            eye.shot(&mut a2, &format!("{lang}-accepted-{title}"));
        }
        a.focus_game("snes", "Game X.sfc").unwrap();
        keys(&mut a, &[A, A]);
        assert_eq!(a.exit, Some(Exit::Launch));
        a.indet_phase = Some(0.5);
        a.clock_cs = Some(0);
        shot(&mut a, "opening");
    }
}
