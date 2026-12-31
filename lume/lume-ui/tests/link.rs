//! Playing with another console in the launcher (openspec lume-link 5.2), driven with the fake
//! backend against the prototype approved in 5.1 (`docs/lume-launcher/prototipo/src/link.js`,
//! `link.css`; 640x480, 1 em = 16 px). The state of `lume-link` is given as the events its
//! watcher sends; the requests are read back from a FIFO in place of `/run/lume/link/cmd`.
//!
//! Runs as tests/ui.rs (both font runs, see its header).

mod common;

use std::collections::BTreeMap;
use std::fs;
use std::io::Read;
use std::os::unix::fs::OpenOptionsExt;
use std::path::PathBuf;
use std::time::{Duration, Instant};

use common::{draw, press, repo};
use lume_core::catalog::Catalog;
use lume_core::link::{Console, LinkState, Member, Mode, Offer, Phase, Play, Reason, Request, Start};
use lume_core::runner::Runner;
use lume_ui::app::{App, DockItem, Ev, Exit, LinkStep, Screen};
use lume_ui::canvas::{FakeCanvas, Rect};
use lume_ui::input::Action;
use lume_ui::system::FakeSystem;

struct Card {
    root: PathBuf,
    catalog: Catalog,
    runners: BTreeMap<String, Runner>,
    /// removes `root` when the card goes out of scope
    _guard: lume_core::testdir::TestDir,
}

/// A card with SNES games (they link: `pads` on snes9x2005_plus_lume) and a port (it does not).
fn card(name: &str, snes_games: usize) -> Card {
    card_with(name, snes_games, 0)
}

/// The same with GBA games too (P-150).
fn card_with(name: &str, snes_games: usize, gba_games: usize) -> Card {
    let guard = lume_core::testdir::TestDir::new(&format!("lume-ui-link-{name}"));
    let root = guard.to_path_buf();
    let roms = root.join("storage/roms");
    fs::create_dir_all(roms.join("snes")).unwrap();
    for i in 0..snes_games {
        fs::write(roms.join("snes").join(format!("Game {i:04}.sfc")), format!("g{i}")).unwrap();
    }
    if gba_games > 0 {
        fs::create_dir_all(roms.join("gba")).unwrap();
        for i in 0..gba_games {
            fs::write(roms.join("gba").join(format!("Pocket {i:04}.gba")), vec![0u8; 0xC0]).unwrap();
        }
    }
    fs::create_dir_all(roms.join("ports")).unwrap();
    fs::write(roms.join("ports/Tool.sh"), "echo").unwrap();
    let catalog = common::catalog();
    common::index(&root, &catalog);
    let runners = common::runners();
    fs::create_dir_all(root.join("info")).unwrap();
    fs::write(root.join("info/snes9x2005_plus_lume_libretro.info"), "display_version = \"1.36\"\n").unwrap();
    fs::write(root.join("info/gpsp_lume_libretro.info"), "display_version = \"0.91\"\n").unwrap();
    Card { root, catalog, runners, _guard: guard }
}

/// The launcher with its requests going to a FIFO of the card's folder, and the reader of it.
fn app(c: &Card, lang: &str) -> (App<FakeSystem>, fs::File) {
    let mut a = App::new(common::paths(&c.root), c.catalog.clone(), c.runners.clone(), "aarch64", FakeSystem::default());
    a.settings.language = lang.into();
    a.texts = common::texts(lang);
    a.info_dir = c.root.join("info");
    a.power_state = c.root.join("no-power-state");
    a.power_fifo = c.root.join("no-power");
    a.usb_role_class = c.root.join("usb_role");
    a.usb_state_file = c.root.join("usb-state");
    fs::write(&a.usb_state_file, lume_core::usb::UsbState::default().to_state(std::process::id()).format().unwrap()).unwrap();
    a.link_cmd = c.root.join("cmd");
    let _ = fs::remove_file(&a.link_cmd);
    let path = std::ffi::CString::new(a.link_cmd.to_str().unwrap()).unwrap();
    assert_eq!(unsafe { libc::mkfifo(path.as_ptr(), 0o600) }, 0);
    let fifo = fs::OpenOptions::new().read(true).custom_flags(libc::O_NONBLOCK).open(&a.link_cmd).unwrap();
    (a, fifo)
}

/// The requests the launcher wrote since the last call.
fn requests(fifo: &mut fs::File) -> Vec<Request> {
    let mut buf = Vec::new();
    let _ = fifo.read_to_end(&mut buf);
    String::from_utf8(buf).unwrap().lines().map(|l| Request::decode(l.as_bytes()).unwrap()).collect()
}

/// What the watcher of the state file sends.
fn link(st: Option<LinkState>) -> Ev {
    Ev::Link(st.map(Box::new))
}

fn console(model: &str) -> Console {
    Console { name: format!("Lume {}", model.to_uppercase()), model: model.into(), build: "20261221-120000".into(), arch: String::new() }
}

/// A session of the R36S (the center, 1) and the GA36 (2); `me` is this console.
fn session(me: u8) -> LinkState {
    LinkState { me, pid: 77, session: "5f3a".into(), members: vec![Member { n: 1, console: console("r36s") }, Member { n: 2, console: console("ga36") }], ..LinkState::new(Phase::Session) }
}

fn offer(title: &str) -> Offer {
    Offer { system: "snes".into(), core: "snes9x2005_plus_lume".into(), core_version: "1.36".into(), modes: vec![Mode { id: "pads".into(), max: 2 }], game: "unknown".into(), title: title.into(), no_game: false, bios: String::new(), options: String::new() }
}

fn with_play(me: u8, phase: Phase, invite: u32, from: u8, start: Option<Start>) -> LinkState {
    with_title(me, phase, invite, from, start, "Game 0001")
}

/// An invitation for the game `title` of the other console.
fn with_title(me: u8, phase: Phase, invite: u32, from: u8, start: Option<Start>, title: &str) -> LinkState {
    LinkState { phase, play: Some(Play { invite, from, offer: offer(title), start, auto: false }), ..session(me) }
}

fn start(server: &str) -> Option<Start> {
    Some(Start { mode: "pads".into(), players: vec![1, 2], server: server.parse().unwrap() })
}

fn ended(me: u8, r: Reason) -> LinkState {
    LinkState { reason: Some(r), ..session(me) }
}

/// The game menu of the first SNES game, from wherever the launcher is.
fn open_game_menu(a: &mut App<FakeSystem>) {
    for _ in 0..4 {
        if a.screen == Screen::Dock && !a.overlay_open() {
            break;
        }
        press(a, Action::B);
    }
    a.dock_focus = a.dock.iter().position(|d| *d == DockItem::System(a.lib.system_index("snes").unwrap())).unwrap();
    press(a, Action::A);
    press(a, Action::A);
}

fn launch_file(c: &Card) -> String {
    fs::read_to_string(c.root.join("run/launch")).unwrap()
}

/// Every text of the frame in one line (a sentence may be drawn in pieces: its names bold, its
/// lines broken).
fn all_text(cv: &FakeCanvas) -> String {
    cv.texts.iter().map(|(t, _)| t.as_str()).collect::<Vec<_>>().join(" ")
}

fn text(cv: &FakeCanvas, s: &str) -> Rect {
    cv.texts.iter().rev().find(|(t, _)| t == s).map(|(_, r)| *r).unwrap_or_else(|| panic!("{s:?} not drawn: {:?}", cv.texts.iter().map(|t| &t.0).collect::<Vec<_>>()))
}

#[test]
fn the_line_shows_with_a_game_that_links_and_names_the_other_console() {
    let c = card("row", 2);
    let (mut a, _f) = app(&c, "en");
    open_game_menu(&mut a);
    let cv = draw(&mut a);
    assert!(cv.has_text("Play with another console") && !cv.has_text("GA36"), "no cable: the line searches");
    // a match of others going on in the session: nothing to ask
    a.handle(link(Some(with_play(1, Phase::Match, 3, 2, start("10.55.8.214:55435")))));
    assert!(!draw(&mut a).has_text("Play with another console"));
    // another console in the session: right after Start, with its name
    assert!(a.handle(link(Some(session(1)))), "the line comes: a new frame");
    let cv = draw(&mut a);
    let (start, line, states) = (text(&cv, "Start game"), text(&cv, "Play with another console"), text(&cv, "Save states"));
    assert!(start.y < line.y && line.y < states.y, "{start:?} {line:?} {states:?}");
    assert!(cv.has_text("GA36"));
    // Save states, Settings and Favorite keep working one row lower
    press(&mut a, Action::Down);
    press(&mut a, Action::Down);
    press(&mut a, Action::Down);
    press(&mut a, Action::A);
    press(&mut a, Action::B);
    assert!(draw(&mut a).has_text("Play with another console"), "B in Settings is back on the game menu");
    // searching, or no lume-link: the line stays, with nobody to name
    a.handle(link(Some(LinkState::new(Phase::Search))));
    let cv = draw(&mut a);
    assert!(cv.has_text("Play with another console") && !cv.has_text("GA36"));
    a.handle(link(Some(session(1))));
    a.handle(link(None));
    assert!(draw(&mut a).has_text("Play with another console"));
    // no USB service: nobody would answer a search
    fs::remove_file(&a.usb_state_file).unwrap();
    assert!(!draw(&mut a).has_text("Play with another console"));
    // a game whose core has no link mode (a port): never
    a.handle(link(Some(session(1))));
    press(&mut a, Action::B);
    press(&mut a, Action::B);
    a.dock_focus = a.dock.iter().position(|d| *d == DockItem::System(a.lib.system_index("ports").unwrap())).unwrap();
    press(&mut a, Action::A);
    press(&mut a, Action::A);
    let cv = draw(&mut a);
    assert!(cv.has_text("Start game") && !cv.has_text("Play with another console"));
}

#[test]
fn a_game_on_a_core_without_a_match_plays_it_on_the_core_of_its_system() {
    // the player picked another core for one game (faster alone, no match): the match opens it
    // on the system's core, and the choice stays for the game alone (lume-link 11.10)
    let mut c = card("fallback", 2);
    c.catalog.systems.iter_mut().find(|s| s.id == "snes").unwrap().alt_cores = vec!["snes9x".into()];
    let games = c.root.join("storage/system/lume/games");
    fs::create_dir_all(&games).unwrap();
    fs::write(games.join("snes.toml"), "[\"Game 0000.sfc\".emulator]\nrunner = \"retroarch\"\ncore = \"snes9x\"\n").unwrap();
    let (mut a, mut f) = app(&c, "en");
    a.handle(link(Some(session(1))));
    open_game_menu(&mut a);
    assert!(draw(&mut a).has_text("Play with another console"));
    press(&mut a, Action::Down);
    press(&mut a, Action::A);
    let sent = requests(&mut f);
    let Request::Invite { offer: o, .. } = &sent[0] else { panic!("{sent:?}") };
    assert_eq!(o.core, "snes9x2005_plus_lume");
    let st = LinkState { play: Some(Play { invite: 0x0100_0001, from: 1, offer: offer("Game 0000"), start: start("10.55.237.17:0"), auto: false }), ..LinkState { phase: Phase::Starting, ..session(1) } };
    a.handle(link(Some(st)));
    let file = launch_file(&c);
    assert!(file.lines().any(|l| l == "core=snes9x2005_plus_lume"), "{file}");
    assert!(file.lines().any(|l| l == "link=center 10.55.237.17:55435 pads"), "{file}");
    assert!(fs::read_to_string(games.join("snes.toml")).unwrap().contains("snes9x\""), "the game's choice stays");
}

#[test]
fn an_arcade_board_on_a_core_without_a_match_plays_it_on_the_core_of_its_system() {
    // emulator-code-tuning 8.8: alone in MAME, by its board or by the player's choice; in a match
    // in FB Alpha, for who invites and for who accepts
    for chosen in [false, true] {
        let c = card(&format!("board-{chosen}"), 1);
        let (name, crcs) = common::board_game(&c.root);
        let roms = c.root.join("storage/roms/arcade");
        fs::create_dir_all(&roms).unwrap();
        fs::write(roms.join(format!("{name}.zip")), lume_core::zipnames::fake_crcs(&crcs)).unwrap();
        common::index(&c.root, &c.catalog);
        fs::write(c.root.join("info/fbalpha2012_lume_libretro.info"), "display_version = \"0.2.97.29\"\n").unwrap();
        if chosen {
            let games = c.root.join("storage/system/lume/games");
            fs::create_dir_all(&games).unwrap();
            fs::write(games.join("arcade.toml"), format!("[\"{name}.zip\".emulator]\nrunner = \"retroarch\"\ncore = \"mame2003_plus_pgo_lume\"\n")).unwrap();
        }
        let core = |want: &str| {
            let file = launch_file(&c);
            assert!(file.lines().any(|l| l == format!("core={want}")), "{want}: {file}");
            file
        };
        let menu = |a: &mut App<FakeSystem>| {
            a.focus_game("arcade", &format!("{name}.zip")).unwrap();
            press(a, Action::A);
        };
        // alone
        let (mut a, _f) = app(&c, "en");
        menu(&mut a);
        press(&mut a, Action::A);
        assert_eq!(a.exit, Some(Exit::Launch));
        core("mame2003_plus_pgo_lume");
        // inviting
        let (mut a, mut f) = app(&c, "en");
        a.handle(link(Some(session(1))));
        menu(&mut a);
        assert!(draw(&mut a).has_text("Play with another console"));
        press(&mut a, Action::Down);
        press(&mut a, Action::A);
        let sent = requests(&mut f);
        let Request::Invite { offer: o, .. } = &sent[0] else { panic!("{sent:?}") };
        assert_eq!((o.system.as_str(), o.core.as_str()), ("arcade", "fbalpha2012_lume"));
        let play = |from, start| Some(Play { invite: 0x0100_0001, from, offer: o.clone(), start, auto: false });
        a.handle(link(Some(LinkState { play: play(1, start("10.55.237.17:0")), ..LinkState { phase: Phase::Starting, ..session(1) } })));
        assert!(core("fbalpha2012_lume").lines().any(|l| l == "link=center 10.55.237.17:55435 pads"));
        // accepting the same invitation on the other console
        fs::remove_file(c.root.join("run/launch")).unwrap();
        let (mut a, mut f) = app(&c, "en");
        a.handle(link(Some(session(2))));
        a.handle(link(Some(LinkState { phase: Phase::Invite, play: play(1, None), ..session(2) })));
        press(&mut a, Action::Up);
        press(&mut a, Action::A);
        let sent = requests(&mut f);
        let [Request::Accept { offer: mine, .. }] = &sent[..] else { panic!("{sent:?}") };
        assert_eq!((mine.core.as_str(), mine.title.as_str()), ("fbalpha2012_lume", o.title.as_str()));
        a.handle(link(Some(LinkState { phase: Phase::Match, play: play(1, start("10.55.8.214:55435")), ..session(2) })));
        assert_eq!(a.exit, Some(Exit::Launch));
        assert!(core("fbalpha2012_lume").lines().any(|l| l == "link=member 10.55.8.214:55435 pads"));
    }
}

#[test]
fn a_cartridge_with_a_chip_plays_a_match_on_the_core_of_its_system() {
    // emulator-code-tuning 7.7: alone in the core of the chip; who invites and who accepts, in the
    // core of the system, which has the match
    let c = card("cart-chip", 1);
    let roms = c.root.join("storage/roms/megadrive");
    fs::create_dir_all(&roms).unwrap();
    fs::write(roms.join("chip.md"), lume_core::cartchip::fake_svp()).unwrap();
    common::index(&c.root, &c.catalog);
    fs::write(c.root.join("info/genesis_plus_gx_lume_libretro.info"), "display_version = \"v1.7.4\"\n").unwrap();
    let core = |want: &str| {
        let file = launch_file(&c);
        assert!(file.lines().any(|l| l == format!("core={want}")), "{want}: {file}");
    };
    let menu = |a: &mut App<FakeSystem>| {
        a.focus_game("megadrive", "chip.md").unwrap();
        press(a, Action::A);
    };
    let (mut a, _f) = app(&c, "en");
    menu(&mut a);
    press(&mut a, Action::A);
    assert_eq!(a.exit, Some(Exit::Launch));
    core("picodrive_lume");
    let (mut a, mut f) = app(&c, "en");
    a.handle(link(Some(session(1))));
    menu(&mut a);
    press(&mut a, Action::Down);
    press(&mut a, Action::A);
    let sent = requests(&mut f);
    let Request::Invite { offer: o, .. } = &sent[0] else { panic!("{sent:?}") };
    assert_eq!((o.system.as_str(), o.core.as_str()), ("megadrive", "genesis_plus_gx_lume"));
    let play = |from, start| Some(Play { invite: 0x0100_0001, from, offer: o.clone(), start, auto: false });
    a.handle(link(Some(LinkState { play: play(1, start("10.55.237.17:0")), ..LinkState { phase: Phase::Starting, ..session(1) } })));
    core("genesis_plus_gx_lume");
    fs::remove_file(c.root.join("run/launch")).unwrap();
    let (mut a, mut f) = app(&c, "en");
    a.handle(link(Some(session(2))));
    a.handle(link(Some(LinkState { phase: Phase::Invite, play: play(1, None), ..session(2) })));
    press(&mut a, Action::Up);
    press(&mut a, Action::A);
    let sent = requests(&mut f);
    let [Request::Accept { offer: mine, .. }] = &sent[..] else { panic!("{sent:?}") };
    assert_eq!((mine.core.as_str(), mine.title.as_str()), ("genesis_plus_gx_lume", o.title.as_str()));
    a.handle(link(Some(LinkState { phase: Phase::Match, play: play(1, start("10.55.8.214:55435")), ..session(2) })));
    assert_eq!(a.exit, Some(Exit::Launch));
    core("genesis_plus_gx_lume");
}

#[test]
fn a_love_game_invites_and_opens_as_the_host_of_its_own_network() {
    // 13.2: LÖVE has no core; its runner's own link mode (`runner_links`, how = game) makes a
    // match like the others, the runner's id standing for the core
    let c = card("love", 0);
    let love = c.root.join("storage/roms/love");
    fs::create_dir_all(&love).unwrap();
    fs::write(love.join("Link Pong.love"), b"PK").unwrap();
    common::index(&c.root, &c.catalog);
    let (mut a, mut f) = app(&c, "en");
    a.handle(link(Some(session(1))));
    a.dock_focus = a.dock.iter().position(|d| *d == DockItem::System(a.lib.system_index("love").unwrap())).unwrap();
    press(&mut a, Action::A);
    press(&mut a, Action::A);
    assert!(draw(&mut a).has_text("Play with another console"));
    press(&mut a, Action::Down);
    press(&mut a, Action::A);
    let sent = requests(&mut f);
    let Request::Invite { offer: o, port: None } = &sent[0] else { panic!("{sent:?}") };
    assert_eq!((o.system.as_str(), o.core.as_str(), o.game.as_str(), o.title.as_str()), ("love", "love", "Link-Pong", "Link Pong"));
    assert_eq!(o.modes, [Mode { id: "lan".into(), max: 4 }]);
    let st = LinkState {
        play: Some(Play { invite: 0x0100_0001, from: 1, offer: o.clone(), start: Some(Start { mode: "lan".into(), players: vec![1, 2], server: "10.55.237.17:0".parse().unwrap() }), auto: false }),
        ..LinkState { phase: Phase::Starting, ..session(1) }
    };
    a.handle(link(Some(st)));
    assert_eq!(a.exit, Some(Exit::Launch));
    let file = launch_file(&c);
    assert!(file.lines().any(|l| l == "runner=love") && file.lines().any(|l| l == "core="), "{file}");
    assert!(file.lines().any(|l| l == "link=center 10.55.237.17:55435 lan"), "{file}");
}

#[test]
fn the_idle_launcher_never_wakes_for_the_link() {
    let c = card("idle", 1);
    let (mut a, _f) = app(&c, "en");
    a.idle_after = None;
    for st in [None, Some(LinkState::new(Phase::Search)), Some(session(2)), Some(with_play(2, Phase::Invite, 5, 1, None))] {
        a.handle(link(st));
        draw(&mut a);
        assert_eq!(a.wait(), None, "no timer: the dots of the sheet stand still");
    }
}

#[test]
fn the_center_invites_copies_the_save_and_opens_as_the_host() {
    let c = card("center", 2);
    let saves = c.root.join("storage/saves/snes");
    fs::create_dir_all(&saves).unwrap();
    fs::write(saves.join("Game 0000.srm"), b"sram").unwrap();
    let (mut a, mut f) = app(&c, "en");
    a.handle(link(Some(session(1))));
    open_game_menu(&mut a);
    press(&mut a, Action::Down);
    press(&mut a, Action::A);
    // the offer of this game: its system, core, version, modes and title (never a file name)
    let sent = requests(&mut f);
    let Request::Invite { offer: o, port: None } = &sent[0] else { panic!("{sent:?}") };
    assert_eq!((o.system.as_str(), o.core.as_str(), o.core_version.as_str(), o.title.as_str()), ("snes", "snes9x2005_plus_lume", "1.36", "Game 0000"));
    assert_eq!(o.modes, [Mode { id: "pads".into(), max: 2 }]);
    assert_eq!(a.link_step(), Some(LinkStep::Waiting));
    let cv = draw(&mut a);
    assert!(cv.has_text("Invitation sent") && cv.has_text("Cancel") && cv.has_text("GA36") && cv.has_text("Game 0000"), "{:?}", cv.texts);
    assert!(!a.overlay_open(), "the game menu gave way to the sheet");
    // the invitation shows in the state, then the other accepts: the save is copied, `ready`
    // said, and the game opens as the server of the match (its port 0 still)
    a.handle(link(Some(LinkState { play: Some(Play { invite: 0x0100_0001, from: 1, offer: offer("Game 0000"), start: None, auto: false }), ..LinkState { phase: Phase::Invite, ..session(1) } })));
    assert_eq!(a.link_step(), Some(LinkStep::Waiting));
    let st = LinkState { play: Some(Play { invite: 0x0100_0001, from: 1, offer: offer("Game 0000"), start: start("10.55.237.17:0"), auto: false }), ..LinkState { phase: Phase::Starting, ..session(1) } };
    a.handle(link(Some(st)));
    assert_eq!(requests(&mut f), [Request::Ready { invite: 0x0100_0001 }]);
    assert_eq!(a.exit, Some(Exit::Launch));
    let file = launch_file(&c);
    assert!(file.lines().any(|l| l == "link=center 10.55.237.17:55435 pads"), "{file}");
    assert!(file.contains("path=Game 0000.sfc"));
    let copies = lume_core::savecopy::SaveSet::of_content(&c.root.join("storage/saves"), "snes", "Game 0000").list();
    assert_eq!(copies.len(), 1, "one copy of the save before the match");
}

#[test]
fn a_match_of_a_game_that_lacks_its_bios_ends_and_says_the_files() {
    // msx-core 2.4: no system that links asks for a BIOS today; the check holds for one that does
    let mut c = card("bios", 1);
    let snes = c.catalog.systems.iter_mut().find(|s| s.id == "snes").unwrap();
    snes.bios.push(lume_core::catalog::Bios { files: vec!["needed.bin".into()], required: true, extensions: vec!["sfc".into()], set: None });
    let (mut a, mut f) = app(&c, "en");
    a.handle(link(Some(session(1))));
    open_game_menu(&mut a);
    press(&mut a, Action::Down);
    press(&mut a, Action::A);
    requests(&mut f);
    a.handle(link(Some(LinkState { play: Some(Play { invite: 0x0100_0001, from: 1, offer: offer("Game 0000"), start: start("10.55.237.17:0"), auto: false }), ..LinkState { phase: Phase::Starting, ..session(1) } })));
    assert_eq!(a.exit, None);
    assert!(!c.root.join("run/launch").exists());
    assert!(requests(&mut f).contains(&Request::End { invite: 0x0100_0001, reason: Reason::StartFailed }));
    // the notice of the invitation first, then the files
    assert_eq!(a.link_step(), Some(LinkStep::Refused));
    press(&mut a, Action::B);
    assert_eq!(a.link_step(), None);
    assert!(draw(&mut a).has_text("needed.bin"));
    press(&mut a, Action::B);
    assert!(!a.overlay_open());
}

#[test]
fn a_member_that_invites_waits_for_the_start_and_connects() {
    let c = card("member", 2);
    let (mut a, mut f) = app(&c, "en");
    a.handle(link(Some(session(2))));
    open_game_menu(&mut a);
    press(&mut a, Action::Down);
    press(&mut a, Action::A);
    requests(&mut f);
    let mine = |phase, start| LinkState { play: Some(Play { invite: 0x0200_0001, from: 2, offer: offer("Game 0000"), start, auto: false }), ..LinkState { phase, ..session(2) } };
    a.handle(link(Some(mine(Phase::Invite, None))));
    // accepted: the center hosts; this console copies, says ready and waits
    a.handle(link(Some(mine(Phase::Starting, None))));
    assert_eq!(requests(&mut f), [Request::Ready { invite: 0x0200_0001 }]);
    assert_eq!(a.link_step(), Some(LinkStep::Copying));
    assert_eq!(a.exit, None);
    let cv = draw(&mut a);
    assert!(cv.has_text("Getting the match ready"), "{:?}", cv.texts);
    // the match: opened as a member, at the address the state gives
    a.handle(link(Some(mine(Phase::Match, start("10.55.8.214:55435")))));
    assert_eq!(a.exit, Some(Exit::Launch));
    assert!(launch_file(&c).lines().any(|l| l == "link=member 10.55.8.214:55435 pads"));
    assert!(requests(&mut f).is_empty(), "ready only once");
}

#[test]
fn the_errors_of_an_invitation_and_invite_again() {
    let c = card("errors", 2);
    for (reason, step, title) in [
        (Reason::Refused, LinkStep::Refused, "The GA36 did not accept"),
        (Reason::Timeout, LinkStep::Refused, "The GA36 did not accept"),
        (Reason::Busy, LinkStep::Busy, "The GA36 is in another game"),
        (Reason::NoMode, LinkStep::NoMode, "These games do not link"),
        (Reason::CoreVersion, LinkStep::NoMode, "These games do not link"),
    ] {
        let (mut a, mut f) = app(&c, "en");
        a.handle(link(Some(session(1))));
        open_game_menu(&mut a);
        press(&mut a, Action::Down);
        press(&mut a, Action::A);
        requests(&mut f);
        // a refusal may come before the invitation was ever seen in the state
        a.handle(link(Some(ended(1, reason))));
        assert_eq!(a.link_step(), Some(step), "{reason:?}");
        let cv = draw(&mut a);
        assert!(all_text(&cv).contains(title) && cv.has_text("Back"), "{reason:?}: {:?}", cv.texts);
        // the title in the warning red (its first line: 28 px at the sheet's content edge)
        let first = cv.texts.iter().position(|(_, r)| r.h == 28 && r.x == 110).expect("the title");
        assert_eq!(cv.text_colors[first], lume_ui::app::warn_color(a.theme.color("fg")), "{reason:?}");
        if step == LinkStep::Refused {
            // Invite again over Back, the focus on Back
            let again = text(&cv, "Invite again");
            assert!(again.y < text(&cv, "Back").y);
            press(&mut a, Action::A);
            assert_eq!(a.link_step(), None, "Back closes");
            a.handle(link(Some(session(1))));
            open_game_menu(&mut a);
            press(&mut a, Action::Down);
            press(&mut a, Action::A);
            requests(&mut f);
            a.handle(link(Some(ended(1, reason))));
            press(&mut a, Action::Up);
            press(&mut a, Action::A);
            assert!(matches!(requests(&mut f)[..], [Request::Invite { .. }]), "invited again");
            assert_eq!(a.link_step(), Some(LinkStep::Waiting));
        } else {
            press(&mut a, Action::B);
            assert_eq!(a.link_step(), None);
        }
    }
}

#[test]
fn another_version_and_a_port_without_power_say_so() {
    let c = card("version", 1);
    // the events log of this test (lume-link 3.3: the guidance is an event of the `link` category)
    std::env::set_var("LUME_RUN", c.root.join("run"));
    for (lang, old, old_x, pow, pow_x) in [
        ("en", "The GA36 needs an update", "Both consoles need the same version of Lume to play together.", "The cable has no power", "Move the USB adapter to the other console, or plug in a powered hub."),
        ("pt", "O GA36 precisa ser atualizado", "Os dois consoles precisam da mesma versão do Lume para jogar juntos.", "O cabo está sem energia", "Passe o adaptador USB para o outro console ou ligue um hub com fonte."),
        ("es", "La GA36 necesita actualizarse", "Las dos consolas necesitan la misma versión de Lume para jugar juntas.", "El cable no tiene energía", "Pasa el adaptador USB a la otra consola o conecta un hub con fuente."),
    ] {
        let (mut a, mut f) = app(&c, lang);
        let st = LinkState { pid: 41, other: Some(lume_core::link::Other { v: 0, console: Some(console("ga36")) }), ..LinkState::new(Phase::Version) };
        // 3.3: the guidance comes on its own as the cable shows the other version, once
        a.handle(link(Some(st.clone())));
        assert_eq!(a.link_step(), Some(LinkStep::Old), "{lang}");
        let text = all_text(&draw(&mut a));
        assert!(text.contains(old) && text.contains(old_x), "{lang}: {text}");
        press(&mut a, Action::A);
        assert_eq!(a.link_step(), None);
        a.handle(link(Some(st)));
        assert_eq!(a.link_step(), None, "shown once per cable");
        // the line of the game menu still says it
        open_game_menu(&mut a);
        press(&mut a, Action::Down);
        press(&mut a, Action::A);
        assert_eq!(a.link_step(), Some(LinkStep::Old));
        assert!(requests(&mut f).is_empty(), "nothing asked of lume-link");
        press(&mut a, Action::A);
        // a host port without power (a GA36 with the adapter and no powered hub)
        a.handle(link(Some(LinkState { pid: 42, ..LinkState::new(Phase::NoPower) })));
        assert_eq!(a.link_step(), Some(LinkStep::Power), "{lang}");
        let text = all_text(&draw(&mut a));
        assert!(text.contains(pow) && text.contains(pow_x), "{lang}: {text}");
        press(&mut a, Action::B);
        assert_eq!(a.link_step(), None);
        // a new cable (a new lume-link) shows it again
        a.handle(link(None));
        a.handle(link(Some(LinkState { pid: 43, ..LinkState::new(Phase::NoPower) })));
        assert_eq!(a.link_step(), Some(LinkStep::Power));
    }
    let ev = fs::read_to_string(c.root.join("run/logs/events.pending")).unwrap();
    assert!(ev.contains(" link FAIL guidance: the other console speaks protocol 0, this one 1: the other console needs an update"), "{ev}");
    assert!(ev.contains(" link FAIL guidance: this console is the host of the cable and gives it no power (no_power)"), "{ev}");
}

#[test]
fn the_guidance_waits_for_an_invitation_going_on() {
    let c = card("guide-busy", 1);
    let (mut a, mut f) = app(&c, "en");
    a.handle(link(Some(session(1))));
    open_game_menu(&mut a);
    press(&mut a, Action::Down);
    press(&mut a, Action::A);
    requests(&mut f);
    assert_eq!(a.link_step(), Some(LinkStep::Waiting));
    // the invitation ends with the cable: its notice, then the guidance of the new state
    a.handle(link(Some(LinkState { pid: 50, ..LinkState::new(Phase::NoPower) })));
    assert_eq!(a.link_step(), Some(LinkStep::Power));
}

#[test]
fn cancel_while_waiting_and_the_other_console_gone() {
    let c = card("cancel", 1);
    let (mut a, mut f) = app(&c, "en");
    a.handle(link(Some(session(1))));
    open_game_menu(&mut a);
    press(&mut a, Action::Down);
    press(&mut a, Action::A);
    requests(&mut f);
    a.handle(link(Some(with_play(1, Phase::Invite, 9, 1, None))));
    press(&mut a, Action::B);
    assert_eq!(requests(&mut f), [Request::Cancel { invite: 9 }]);
    assert_eq!(a.link_step(), None);
    // the cancelled end comes back: nothing shows
    a.handle(link(Some(ended(1, Reason::Cancelled))));
    assert_eq!(a.link_step(), None);
    // invited again, and the cable goes: the sheet goes with the notice
    open_game_menu(&mut a);
    press(&mut a, Action::Down);
    press(&mut a, Action::A);
    a.handle(link(Some(with_play(1, Phase::Invite, 10, 1, None))));
    a.handle(link(Some(LinkState::new(Phase::Search))));
    assert_eq!(a.link_step(), None);
    assert!(draw(&mut a).has_text("The GA36 disconnected"));
}

#[test]
fn an_invitation_received_opens_on_decline_and_declining_answers_once() {
    let c = card("decline", 2);
    let (mut a, mut f) = app(&c, "en");
    a.handle(link(Some(session(2))));
    // shown wherever the user is (here the Dock), the focus on Decline
    a.handle(link(Some(with_play(2, Phase::Invite, 0x0100_0005, 1, None))));
    assert_eq!(a.link_step(), Some(LinkStep::Invite));
    let cv = draw(&mut a);
    assert!(cv.has_text("Play with R36S?") && cv.has_text("R36S") && cv.has_text("Game 0001"), "{:?}", cv.texts);
    let pill = cv.fills.iter().rev().find(|(_, col)| *col == a.theme.color("sel_bg")).map(|(r, _)| *r).unwrap();
    let (accept, decline) = (text(&cv, "Accept"), text(&cv, "Decline"));
    assert!(accept.y < decline.y && pill.y < decline.y && decline.y < pill.bottom(), "the affirmative on top, the focus on Decline");
    press(&mut a, Action::A);
    assert_eq!(requests(&mut f), [Request::Refuse { invite: 0x0100_0005 }]);
    assert_eq!(a.link_step(), None);
    // the same invitation again (another write of the state): not shown twice
    a.handle(link(Some(with_play(2, Phase::Invite, 0x0100_0005, 1, None))));
    assert_eq!(a.link_step(), None);
    // B declines too
    a.handle(link(Some(with_play(2, Phase::Invite, 0x0100_0006, 1, None))));
    press(&mut a, Action::B);
    assert_eq!(requests(&mut f), [Request::Refuse { invite: 0x0100_0006 }]);
    // an automatic call of the direct cable (5.5) never shows
    let mut auto = with_play(2, Phase::Invite, 0x0100_0007, 1, None);
    auto.play.as_mut().unwrap().auto = true;
    a.handle(link(Some(auto)));
    assert_eq!(a.link_step(), None);
}

/// The game menu's line with nobody on the cable: A starts the search.
fn search(a: &mut App<FakeSystem>) {
    open_game_menu(a);
    press(a, Action::Down);
    press(a, Action::A);
}

#[test]
fn the_line_searches_the_cable_and_invites_when_the_other_console_answers() {
    let c = card("search", 2);
    fs::create_dir_all(c.root.join("usb_role/ff300000.usb-role-switch")).unwrap();
    let (mut a, mut f) = app(&c, "en");
    let flag = c.root.join("run/link-search");
    search(&mut a);
    assert_eq!(a.link_step(), Some(LinkStep::Search));
    assert_eq!(fs::read_to_string(&flag).unwrap(), format!("{}\n", std::process::id()));
    let cv = draw(&mut a);
    assert!(cv.has_text("Looking on the cable") && cv.has_text("Cancel") && all_text(&cv).contains("up to 20 seconds"), "{:?}", cv.texts);
    assert!(a.wait().is_some_and(|w| w <= Duration::from_secs(25)), "the search ends by itself");
    // lume-link starts and looks around: the search goes on
    a.handle(link(Some(LinkState::new(Phase::Search))));
    assert_eq!(a.link_step(), Some(LinkStep::Search));
    assert!(requests(&mut f).is_empty());
    // the session: the invitation goes out with no other button
    a.handle(link(Some(session(1))));
    assert_eq!(a.link_step(), Some(LinkStep::Waiting));
    assert!(!flag.exists());
    let sent = requests(&mut f);
    assert!(matches!(&sent[..], [Request::Invite { offer, port: None }] if offer.title == "Game 0000"), "{sent:?}");
    // cancelled: the flag goes, and a session that comes later invites nobody
    a.handle(link(Some(ended(1, Reason::Cancelled))));
    a.handle(link(None));
    requests(&mut f);
    let _ = draw(&mut a);
    search(&mut a);
    assert_eq!(a.link_step(), Some(LinkStep::Search));
    press(&mut a, Action::B);
    assert_eq!(a.link_step(), None);
    assert!(!flag.exists());
    a.handle(link(Some(session(1))));
    assert_eq!(a.link_step(), None);
    assert!(requests(&mut f).is_empty());
}

#[test]
fn a_search_that_finds_nobody_says_so_and_the_other_console_may_be_faster() {
    let c = card("nobody", 2);
    // no role switch: the GA36, which does not power the cable
    let (mut a, mut f) = app(&c, "en");
    a.link_search_for = Duration::ZERO;
    search(&mut a);
    assert_eq!(a.link_step(), Some(LinkStep::SearchOther));
    assert!(all_text(&draw(&mut a)).contains("does not power the cable"));
    assert!(a.handle(Ev::Tick));
    assert_eq!(a.link_step(), Some(LinkStep::NotFound));
    assert!(draw(&mut a).has_text("No console on the cable"));
    assert!(!c.root.join("run/link-search").exists());
    press(&mut a, Action::A);
    assert_eq!(a.link_step(), None);
    // the other console invites while this one searches: its question, and no invitation of ours
    a.link_search_for = Duration::from_secs(25);
    search(&mut a);
    a.handle(link(Some(with_play(2, Phase::Invite, 0x0100_0020, 1, None))));
    assert_eq!(a.link_step(), Some(LinkStep::Invite));
    press(&mut a, Action::B);
    assert_eq!(requests(&mut f), [Request::Refuse { invite: 0x0100_0020 }]);
    // both invitations crossed and the other's came first
    a.handle(link(Some(session(2))));
    search(&mut a);
    assert_eq!(a.link_step(), Some(LinkStep::Waiting));
    a.handle(link(Some(with_play(2, Phase::Invite, 0x0100_0021, 1, None))));
    assert_eq!(a.link_step(), Some(LinkStep::Invite));
}

/// lume-run's word and flag of an invitation accepted over a game, then the launcher.
fn after_a_game(c: &Card, invite: u32) -> (App<FakeSystem>, fs::File) {
    let run = common::paths(&c.root).runtime;
    fs::create_dir_all(&run).unwrap();
    lume_core::signals::write_accept(&run, invite).unwrap();
    lume_core::signals::set_auto(&run, 1).unwrap();
    app(c, "en")
}

#[test]
fn an_invitation_accepted_over_a_game_opens_the_match_with_no_more_buttons() {
    let c = card("accepted", 3);
    let (mut a, mut f) = after_a_game(&c, 0x0100_0030);
    let auto = common::paths(&c.root).runtime.join("link-auto");
    a.handle(link(Some(with_play(2, Phase::Invite, 0x0100_0030, 1, None))));
    assert_eq!(a.link_step(), Some(LinkStep::Copying));
    let sent = requests(&mut f);
    assert!(matches!(&sent[..], [Request::Accept { invite: 0x0100_0030, offer }] if offer.title == "Game 0001"), "{sent:?}");
    a.handle(link(Some(with_play(2, Phase::Starting, 0x0100_0030, 1, start("10.55.8.214:55435")))));
    assert_eq!(requests(&mut f), [Request::Ready { invite: 0x0100_0030 }]);
    a.handle(link(Some(with_play(2, Phase::Match, 0x0100_0030, 1, start("10.55.8.214:55435")))));
    assert_eq!(a.exit, Some(Exit::Launch));
    assert!(launch_file(&c).contains("Game 0001.sfc"), "{}", launch_file(&c));
    assert!(auto.exists(), "the cable's link is held for the match");
}

#[test]
fn an_accepted_invitation_that_is_gone_frees_the_cable_and_another_one_asks() {
    let c = card("gone", 2);
    let auto = common::paths(&c.root).runtime.join("link-auto");
    // withdrawn meanwhile
    let (mut a, mut f) = after_a_game(&c, 0x0100_0031);
    a.handle(link(Some(ended(2, Reason::Cancelled))));
    assert_eq!(a.link_step(), None);
    assert!(!auto.exists());
    // another number: a new invitation, a new question
    let (mut b, mut g) = after_a_game(&c, 0x0100_0032);
    b.handle(link(Some(with_play(2, Phase::Invite, 0x0100_0033, 1, None))));
    assert_eq!(b.link_step(), Some(LinkStep::Invite));
    assert!(auto.exists());
    press(&mut b, Action::A);
    assert_eq!(requests(&mut g), [Request::Refuse { invite: 0x0100_0033 }]);
    assert!(!auto.exists());
    assert!(requests(&mut f).is_empty());
    // no state of lume-link at all: given up after a few seconds
    let (d, _h) = after_a_game(&c, 0x0100_0034);
    assert!(d.wait().is_some_and(|w| w <= Duration::from_secs(5)));
}

#[test]
fn accepting_with_no_game_that_links_says_so() {
    let c = card("nonehere", 0);
    let (mut a, mut f) = app(&c, "en");
    a.handle(link(Some(session(2))));
    a.handle(link(Some(with_play(2, Phase::Invite, 0x0100_0040, 1, None))));
    press(&mut a, Action::Up);
    press(&mut a, Action::A);
    assert_eq!(requests(&mut f), [Request::Refuse { invite: 0x0100_0040 }]);
    assert_eq!(a.link_step(), Some(LinkStep::NoneHere));
    assert!(draw(&mut a).has_text("No game for this match"));
    a.handle(link(Some(ended(2, Reason::Refused))));
    assert_eq!(a.link_step(), Some(LinkStep::NoneHere), "read before it goes");
}

#[test]
fn accepting_takes_the_game_of_the_same_name_without_a_list() {
    // the user's rule of 2026-12-23: a game of the same name is the one, no list
    let c = card("samename", 3);
    let (mut a, mut f) = app(&c, "en");
    a.handle(link(Some(session(2))));
    a.handle(link(Some(with_title(2, Phase::Invite, 0x0100_0009, 1, None, "game 0001 "))));
    press(&mut a, Action::Up);
    press(&mut a, Action::A);
    let sent = requests(&mut f);
    let [Request::Accept { invite: 0x0100_0009, offer: o }] = &sent[..] else { panic!("{sent:?}") };
    assert_eq!(o.title, "Game 0001", "the case and the spaces at the ends do not count");
    assert_eq!(a.link_step(), Some(LinkStep::Copying));
    assert!(!draw(&mut a).has_text("With which game?"));
}

#[test]
fn accepting_finds_the_game_by_its_file_name_region_and_punctuation_apart() {
    // a call from the running game carries the file's name, not the list's (lume-run)
    let c = card("samefile", 3);
    let roms = c.root.join("storage/roms/snes");
    fs::write(roms.join("Example Quest, The - Part 2 (USA).sfc"), b"q").unwrap();
    fs::write(roms.join("gamelist.xml"), "<gameList><game><path>./Game 0002.sfc</path><name>A Pretty Name</name></game></gameList>").unwrap();
    common::index(&c.root, &c.catalog);
    for (title, want) in [("Game 0002", "A Pretty Name"), ("A pretty name (Europe)", "A Pretty Name"), ("The Example Quest: Part 2", "Example Quest, The - Part 2 (USA)")] {
        let (mut a, mut f) = app(&c, "en");
        a.handle(link(Some(session(2))));
        a.handle(link(Some(with_title(2, Phase::Invite, 0x0100_0009, 1, None, title))));
        press(&mut a, Action::Up);
        press(&mut a, Action::A);
        let sent = requests(&mut f);
        let [Request::Accept { offer: o, .. }] = &sent[..] else { panic!("{title}: {sent:?}") };
        assert_eq!(o.title, want, "{title}");
        assert_eq!(a.link_step(), Some(LinkStep::Copying));
    }
}

#[test]
fn the_list_of_games_starts_with_the_closest_and_up_goes_to_its_end() {
    let c = card("pickends", 30);
    fs::write(c.root.join("storage/roms/snes/Zebra Quest.sfc"), b"z").unwrap();
    common::index(&c.root, &c.catalog);
    let picked = |keys: &[(Action, bool)]| {
        let (mut a, mut f) = app(&c, "en");
        a.handle(link(Some(session(2))));
        a.handle(link(Some(with_title(2, Phase::Invite, 7, 1, None, "Zebra Racing"))));
        press(&mut a, Action::Up);
        press(&mut a, Action::A);
        assert_eq!(a.link_step(), Some(LinkStep::Pick));
        for (k, repeat) in keys {
            a.handle(Ev::Input(*k, *repeat));
        }
        press(&mut a, Action::A);
        match requests(&mut f).remove(0) {
            Request::Accept { offer, .. } => offer.title,
            r => format!("{r:?}"),
        }
    };
    assert_eq!(picked(&[]), "Zebra Quest", "a word in common comes first");
    assert_eq!(picked(&[(Action::Up, false)]), "Game 0029", "the last game, not Decline");
    assert_eq!(picked(&[(Action::Up, true)]), "Zebra Quest", "a held button stops at the top");
    assert!(picked(&[(Action::Up, false), (Action::Down, false), (Action::Down, true)]).starts_with("Refuse"), "Decline under the last");
}

#[test]
fn accepting_picks_a_game_copies_its_save_and_joins_the_match() {
    let c = card("accept", 3);
    let (mut a, mut f) = app(&c, "en");
    a.handle(link(Some(session(2))));
    // no game here has the name of the invitation's: the list of the games that link
    a.handle(link(Some(with_title(2, Phase::Invite, 0x0100_0008, 1, None, "Another Game"))));
    press(&mut a, Action::Up);
    press(&mut a, Action::A);
    // the games that link with it, then Decline
    assert_eq!(a.link_step(), Some(LinkStep::Pick));
    let cv = draw(&mut a);
    assert!(cv.has_text("With which game?"));
    let (first, other, decline) = (text(&cv, "Game 0000"), text(&cv, "Game 0001"), text(&cv, "Decline"));
    assert!(first.y < other.y && other.y < decline.y && cv.has_text("Game 0002"), "{:?}", cv.texts);
    press(&mut a, Action::A); // Game 0000
    let sent = requests(&mut f);
    let [Request::Accept { invite: 0x0100_0008, offer: o }] = &sent[..] else { panic!("{sent:?}") };
    assert_eq!(o.title, "Game 0000");
    assert_eq!(a.link_step(), Some(LinkStep::Copying));
    a.handle(link(Some(with_play(2, Phase::Starting, 0x0100_0008, 1, None))));
    assert_eq!(requests(&mut f), [Request::Ready { invite: 0x0100_0008 }]);
    a.handle(link(Some(with_play(2, Phase::Match, 0x0100_0008, 1, start("10.55.8.214:55435")))));
    assert_eq!(a.exit, Some(Exit::Launch));
    let file = launch_file(&c);
    assert!(file.contains("path=Game 0000.sfc") && file.lines().any(|l| l == "link=member 10.55.8.214:55435 pads"), "{file}");
}

#[test]
fn accepted_with_a_game_that_does_not_fit_says_so() {
    let c = card("nofit", 1);
    let (mut a, mut f) = app(&c, "en");
    a.handle(link(Some(session(2))));
    a.handle(link(Some(with_play(2, Phase::Invite, 3, 1, None))));
    press(&mut a, Action::Up);
    press(&mut a, Action::A);
    press(&mut a, Action::A);
    requests(&mut f);
    a.handle(link(Some(ended(2, Reason::NoMode))));
    assert_eq!(a.link_step(), Some(LinkStep::NoMode));
    // the other console has no game that links with the one chosen here
    let cv = draw(&mut a);
    assert!(all_text(&cv).contains("These games do not link") && cv.has_text("Game 0000") && cv.has_text("R36S"), "{:?}", cv.texts);
    // who invited gave up: the sheet just goes
    press(&mut a, Action::A);
    a.handle(link(Some(with_play(2, Phase::Invite, 4, 1, None))));
    a.handle(link(Some(ended(2, Reason::Cancelled))));
    assert_eq!(a.link_step(), None);
}

#[test]
fn a_save_that_cannot_be_copied_ends_the_start() {
    let c = card("copyfail", 1);
    let saves = c.root.join("storage/saves");
    fs::create_dir_all(saves.join("snes")).unwrap();
    fs::write(saves.join("snes/Game 0000.srm"), b"sram").unwrap();
    // the copies' folder is a file: the copy cannot be written
    fs::write(saves.join(".link-copies"), b"").unwrap();
    let (mut a, mut f) = app(&c, "en");
    a.handle(link(Some(session(2))));
    a.handle(link(Some(with_play(2, Phase::Invite, 6, 1, None))));
    press(&mut a, Action::Up);
    press(&mut a, Action::A);
    press(&mut a, Action::A);
    requests(&mut f);
    a.handle(link(Some(with_play(2, Phase::Starting, 6, 1, None))));
    assert_eq!(requests(&mut f), [Request::End { invite: 6, reason: Reason::SaveCopy }]);
    assert_eq!(a.link_step(), Some(LinkStep::CopyFail));
    assert_eq!(a.exit, None);
    assert!(all_text(&draw(&mut a)).contains("The save could not be copied"));
}

#[test]
fn the_idle_launcher_does_not_suspend_while_an_invitation_waits() {
    let c = card("hold", 1);
    let (mut a, _f) = app(&c, "en");
    a.sleep_dir = c.root.join("sleep");
    fs::create_dir_all(&a.sleep_dir).unwrap();
    a.handle(link(Some(session(2))));
    a.handle(link(Some(with_play(2, Phase::Invite, 6, 1, None))));
    a.idle = true;
    a.suspend_at = Some(Instant::now());
    a.handle(Ev::Tick);
    assert!(!c.root.join("sleep/suspend").exists() && a.suspend_wait().unwrap() > Duration::from_secs(50));
}

#[test]
fn the_copies_of_the_save_live_in_save_states_and_one_goes_back() {
    let c = card("copies", 1);
    let saves = c.root.join("storage/saves");
    fs::create_dir_all(saves.join("snes")).unwrap();
    let set = lume_core::savecopy::SaveSet::of_content(&saves, "snes", "Game 0000");
    fs::write(saves.join("snes/Game 0000.srm"), b"before").unwrap();
    set.backup("20261220-164000").unwrap();
    fs::write(saves.join("snes/Game 0000.srm"), b"after").unwrap();
    set.backup("20261221-090500").unwrap();
    let (mut a, _f) = app(&c, "pt");
    open_game_menu(&mut a);
    // no save state, but copies: "Save states" opens (below the line of the other console)
    press(&mut a, Action::Down);
    press(&mut a, Action::Down);
    press(&mut a, Action::A);
    let cv = draw(&mut a);
    assert!(cv.has_text("Cópias do save") && cv.has_text("2026-12-21 09:05"), "the row with the newest copy: {:?}", cv.texts);
    press(&mut a, Action::Up); // the last row
    let cv = draw(&mut a);
    assert!(cv.has_text("Guardadas antes de cada partida") && cv.has_text("Abrir"), "{:?}", cv.texts);
    press(&mut a, Action::A);
    // the list: the game's cover sheet, newest first, date and time
    let cv = draw(&mut a);
    let (newer, older) = (text(&cv, "2026-12-21"), text(&cv, "2026-12-20"));
    assert!(newer.y < older.y && cv.has_text("09:05") && cv.has_text("16:40"));
    press(&mut a, Action::Down);
    press(&mut a, Action::A);
    // the question: the affirmative on top, No focused; B back to the list
    let cv = draw(&mut a);
    // (the date never broken)
    assert!(cv.has_text("Voltar a esta cópia?") && cv.texts.iter().any(|(t, _)| t.contains("2026-12-20 16:40")), "{:?}", cv.texts);
    let (yes, no) = (text(&cv, "Voltar à cópia"), text(&cv, "Não"));
    assert!(yes.y < no.y);
    press(&mut a, Action::A);
    assert_eq!(fs::read(saves.join("snes/Game 0000.srm")).unwrap(), b"after", "No keeps the save");
    press(&mut a, Action::A);
    press(&mut a, Action::Up);
    press(&mut a, Action::A);
    assert_eq!(fs::read(saves.join("snes/Game 0000.srm")).unwrap(), b"before");
    assert!(draw(&mut a).has_text("Save de antes da partida de volta"));
    assert!(!a.overlay_open());
    // B from the copies goes back to the save states, on the copies' row
    open_game_menu(&mut a);
    press(&mut a, Action::Down);
    press(&mut a, Action::Down);
    press(&mut a, Action::A);
    press(&mut a, Action::Up);
    press(&mut a, Action::A);
    press(&mut a, Action::B);
    assert!(draw(&mut a).has_text("Guardadas antes de cada partida"));
}

/// The ruler of the approved prototype at 640x480 (`link.css` on `base.css`, 1 em = 16 px): the
/// sheet 448 wide at x 96 (28 em, centered), 14.4 of padding; the title 28 px bold on a 32.2 line;
/// 6.72 lower the text 22.4 px on 30.24 lines; 17.92 lower the rows of 39.2 (the label 20 px at
/// 16, 7.6), or first the dots (8 px, 6.4 apart, 14.4 above the rows); the sheet centered.
#[test]
fn the_link_sheets_match_the_prototype_ruler() {
    let c = card("ruler", 2);
    for lang in ["pt", "en", "es"] {
        let (mut a, _f) = app(&c, lang);
        a.handle(link(Some(session(2))));
        a.handle(link(Some(with_play(2, Phase::Invite, 1, 1, None))));
        let cv = draw(&mut a);
        let near = |v: i32, b: f32| (v as f32 - b).abs() <= 1.0;
        let sheet = cv.fills.iter().rev().find(|(r, col)| *col == a.theme.color("panel_bg") && r.w > 300).map(|(r, _)| *r).expect("sheet");
        assert!(near(sheet.x, 96.0) && near(sheet.w, 448.0), "{lang}: {sheet:?}");
        assert!((sheet.y + sheet.bottom() - 480).abs() <= 1, "{lang}: centered {sheet:?}");
        // the title's lines (28 px), the text's (22 px): each starts at the sheet's content edge
        // (110.4), where nothing under the sheet starts
        let ys = |px: i32| {
            let mut v: Vec<i32> = cv.texts.iter().filter(|(_, r)| r.h == px && r.x == 110 && r.y > sheet.y && r.y < sheet.bottom()).map(|(_, r)| r.y).collect();
            v.sort();
            v.dedup();
            v
        };
        let (title, body) = (ys(28), ys(22));
        assert!(!title.is_empty() && !body.is_empty(), "{lang}: {:?}", cv.texts);
        let top = sheet.y as f32 + 14.4;
        let glyph = |line: f32, px: f32| (line - px * 1.172) / 2.0;
        assert!(near(title[0], top + glyph(32.2, 28.0)), "{lang}: title at {} {sheet:?}", title[0]);
        let text_top = top + title.len() as f32 * 32.2 + 6.72;
        for (i, y) in body.iter().enumerate() {
            assert!(near(*y, text_top + i as f32 * 30.24 + glyph(30.24, 22.4)), "{lang}: text line {i} at {y}");
        }
        let rows_top = text_top + body.len() as f32 * 30.24 + 17.92;
        let (accept, decline) = (a.texts.get("link_accept").to_string(), a.texts.get("link_refuse").to_string());
        let (ra, rd) = (text(&cv, &accept), text(&cv, &decline));
        assert!(near(ra.x, 110.4 + 16.0) && near(ra.y, rows_top + 7.6) && near(rd.y, rows_top + 39.2 + 7.6) && ra.h == 20, "{lang}: {ra:?} {rd:?}");
        let pill = cv.fills.iter().rev().find(|(_, col)| *col == a.theme.color("sel_bg")).map(|(r, _)| *r).unwrap();
        assert!(near(pill.x, 110.4) && near(pill.w, 419.2) && near(pill.h, 39.2) && near(pill.y, rows_top + 39.2), "{lang}: {pill:?}");
        assert!(near(sheet.bottom(), rows_top + 2.0 * 39.2 + 14.4), "{lang}: {sheet:?}");
        // the waiting sheet: the three dots 8 px, 6.4 apart, 17.92 under the text, 14.4 over Cancel
        press(&mut a, Action::B);
        a.handle(link(Some(session(2))));
        open_game_menu(&mut a);
        press(&mut a, Action::Down);
        press(&mut a, Action::A);
        let cv = draw(&mut a);
        let sheet = cv.fills.iter().rev().find(|(r, col)| *col == a.theme.color("panel_bg") && r.w > 300).map(|(r, _)| *r).unwrap();
        let dots: Vec<Rect> = cv.fills.iter().filter(|(r, col)| *col == a.theme.color("accent") && r.w == 8 && r.h == 8).map(|(r, _)| *r).collect();
        assert_eq!(dots.len(), 3, "{lang}");
        assert!(near(dots[0].x, 110.4) && near(dots[1].x, 110.4 + 14.4) && near(dots[2].x, 110.4 + 28.8), "{lang}: {dots:?}");
        let body: Vec<i32> = {
            let mut v: Vec<i32> = cv.texts.iter().filter(|(_, r)| r.h == 22 && r.x == 110 && r.y > sheet.y && r.y < sheet.bottom()).map(|(_, r)| r.y).collect();
            v.sort();
            v.dedup();
            v
        };
        let last_line_top = *body.last().unwrap() as f32 - glyph(30.24, 22.4);
        assert!(near(dots[0].y, last_line_top + 30.24 + 17.92), "{lang}: {dots:?} {body:?}");
        let cancel = text(&cv, a.texts.get("cancel"));
        assert!(near(cancel.y, dots[0].y as f32 + 8.0 + 14.4 + 7.6), "{lang}: {cancel:?}");
    }
}

/// Every sheet in the three languages: its texts with the names, inside the sheet.
#[test]
fn every_link_sheet_in_the_three_languages() {
    let c = card("langs", 2);
    let cases: [(Reason, &str); 6] = [(Reason::Bios, "link_bios_t"), (Reason::Options, "link_opts_t"), (Reason::Refused, "link_ref_t"), (Reason::Busy, "link_busy_t"), (Reason::NoMode, "link_no_t"), (Reason::SaveCopy, "link_ref_t")];
    for lang in ["en", "pt", "es"] {
        for (reason, key) in cases {
            let (mut a, _f) = app(&c, lang);
            a.handle(link(Some(session(1))));
            open_game_menu(&mut a);
            press(&mut a, Action::Down);
            press(&mut a, Action::A);
            let cv = draw(&mut a);
            let waiting = a.texts.get("link_wait_t").to_string();
            assert!(cv.has_text(&waiting), "{lang}");
            a.handle(link(Some(ended(1, reason))));
            let cv = draw(&mut a);
            let title = a.texts.get(key).replace("{c}", "GA36");
            assert!(all_text(&cv).contains(&title), "{lang} {reason:?}: {title:?} in {:?}", cv.texts);
            assert!(cv.clipped.is_empty(), "{lang} {reason:?}: {:?}", cv.clipped);
        }
        // the search on the cable, from the console that powers it and from the other one
        for power in [true, false] {
            let (mut a, _f) = app(&c, lang);
            if power {
                fs::create_dir_all(c.root.join("role/switch")).unwrap();
                a.usb_role_class = c.root.join("role");
            }
            a.link_search_for = Duration::ZERO;
            search(&mut a);
            for step in [if power { LinkStep::Search } else { LinkStep::SearchOther }, LinkStep::NotFound] {
                assert_eq!(a.link_step(), Some(step));
                let cv = draw(&mut a);
                assert!(cv.has_text(a.texts.get(if step == LinkStep::NotFound { "link_find_no_t" } else { "link_find_t" })), "{lang}: {:?}", cv.texts);
                assert!(cv.clipped.is_empty(), "{lang} {step:?}: {:?}", cv.clipped);
                a.handle(Ev::Tick);
            }
        }
        let (mut a, _f) = app(&c, lang);
        a.handle(link(Some(session(2))));
        // a title no game here has: the list to pick from shows
        a.handle(link(Some(with_title(2, Phase::Invite, 1, 1, None, "Elsewhere"))));
        let cv = draw(&mut a);
        assert!(cv.has_text("R36S") && cv.has_text("Elsewhere") && cv.has_text(a.texts.get("link_refuse")), "{lang}: {:?}", cv.texts);
        assert!(cv.clipped.is_empty(), "{lang}: {:?}", cv.clipped);
        press(&mut a, Action::Up);
        press(&mut a, Action::A);
        let cv = draw(&mut a);
        assert!(cv.has_text(a.texts.get("link_pick_t")), "{lang}");
        press(&mut a, Action::A);
        let cv = draw(&mut a);
        assert!(cv.has_text(a.texts.get("link_copy_t")) && cv.has_text(a.texts.get("cancel")), "{lang}: {:?}", cv.texts);
        assert!(cv.clipped.is_empty(), "{lang}: {:?}", cv.clipped);
    }
}

// ---- P-150: joining without the game (the GBA single-pak start) ----

/// The invitation of a GBA game from the R36S (1): the cable, then the single-pak start.
fn gba_play(phase: Phase, invite: u32, start: Option<Start>) -> LinkState {
    let offer = Offer {
        system: "gba".into(),
        core: "gpsp_lume".into(),
        core_version: "0.91".into(),
        modes: vec![Mode { id: "cable".into(), max: 4 }, Mode { id: "single-pak".into(), max: 4 }],
        game: "AKRT".into(),
        title: "Kart Race".into(),
        no_game: false,
        bios: String::new(),
        options: String::new(),
    };
    LinkState { phase, play: Some(Play { invite, from: 1, offer, start, auto: false }), ..session(2) }
}

fn single_pak_start() -> Option<Start> {
    Some(Start { mode: "single-pak".into(), players: vec![1, 2], server: "10.55.8.214:55435".parse().unwrap() })
}

fn with_bios(c: &Card) {
    fs::create_dir_all(c.root.join("storage/bios")).unwrap();
    fs::write(c.root.join("storage/bios/gba_bios.bin"), [0u8; 16]).unwrap();
}

#[test]
fn an_invitation_for_a_game_this_console_lacks_joins_without_the_game() {
    let c = card("nogame", 1);
    with_bios(&c);
    let (mut a, mut f) = app(&c, "en");
    a.handle(link(Some(session(2))));
    a.handle(link(Some(gba_play(Phase::Invite, 0x0100_0011, None))));
    press(&mut a, Action::Up);
    press(&mut a, Action::A);
    // no GBA game here: the note of the other console's single-pak menu, the focus on Decline
    assert_eq!(a.link_step(), Some(LinkStep::NoGame));
    let cv = draw(&mut a);
    let all = all_text(&cv);
    assert!(all.contains("Join without the game?") && all.contains("single-pak mode") && cv.has_text("R36S") && cv.has_text("Kart Race"), "{all}");
    let (join, decline) = (text(&cv, "Join without the game"), text(&cv, "Decline"));
    let pill = cv.fills.iter().rev().find(|(_, col)| *col == a.theme.color("sel_bg")).map(|(r, _)| *r).unwrap();
    assert!(join.y < decline.y && pill.y < decline.y && decline.y < pill.bottom(), "the affirmative on top, the focus on Decline");
    assert!(cv.clipped.is_empty(), "{:?}", cv.clipped);
    press(&mut a, Action::Up);
    press(&mut a, Action::A);
    // the answer without the game: the invitation's code, only the single-pak mode
    let sent = requests(&mut f);
    let [Request::Accept { invite: 0x0100_0011, offer: o }] = &sent[..] else { panic!("{sent:?}") };
    assert!(o.no_game);
    assert_eq!((o.system.as_str(), o.core.as_str(), o.core_version.as_str(), o.game.as_str()), ("gba", "gpsp_lume", "0.91", "AKRT"));
    assert_eq!(o.modes, [Mode { id: "single-pak".into(), max: 4 }]);
    assert_eq!(a.link_step(), Some(LinkStep::Copying));
    assert!(all_text(&draw(&mut a)).contains("single-pak mode"), "the wait says what to do on the other console");
    // no save to copy: ready at once, then the core opens with no content as the member
    a.handle(link(Some(gba_play(Phase::Starting, 0x0100_0011, None))));
    assert_eq!(requests(&mut f), [Request::Ready { invite: 0x0100_0011 }]);
    assert_eq!(a.exit, None);
    a.handle(link(Some(gba_play(Phase::Match, 0x0100_0011, single_pak_start()))));
    assert_eq!(a.exit, Some(Exit::Launch));
    let file = launch_file(&c);
    let lines: Vec<&str> = file.lines().collect();
    for l in ["system=gba", "core=gpsp_lume", "path=", "states=", "link=member 10.55.8.214:55435 single-pak"] {
        assert!(lines.contains(&l), "{l}: {file}");
    }
    let args: Vec<&str> = lines.iter().filter_map(|l| l.strip_prefix("arg=")).collect();
    assert_eq!(args[args.len() - 2..], ["-L", "/usr/lib/libretro/gpsp_lume_libretro.so"], "no content after the core: {file}");
    assert!(args.contains(&"state_slot=0"));
    assert!(lume_core::linkmatch::MatchInput::from_launch("member 10.55.8.214:55435 single-pak", "gba", "gpsp_lume", "").is_ok());
}

/// second-card D17: the BIOS of card 2 serves the console without the game too.
#[test]
fn the_bios_of_card_2_lets_this_console_join_without_the_game() {
    let c = card("nogame-bios2", 1);
    fs::create_dir_all(c.root.join("storage2/bios")).unwrap();
    fs::write(c.root.join("storage2/bios/gba_bios.bin"), [0u8; 16]).unwrap();
    let (mut a, mut f) = app(&c, "en");
    a.handle(link(Some(session(2))));
    a.handle(link(Some(gba_play(Phase::Invite, 0x0100_0014, None))));
    for b in [Action::Up, Action::A, Action::Up, Action::A] {
        press(&mut a, b);
    }
    assert!(matches!(&requests(&mut f)[..], [Request::Accept { .. }]));
    a.handle(link(Some(gba_play(Phase::Starting, 0x0100_0014, None))));
    a.handle(link(Some(gba_play(Phase::Match, 0x0100_0014, single_pak_start()))));
    assert_eq!(a.exit, Some(Exit::Launch));
    let want = format!("arg=system_directory={}", c.root.join("storage2/bios").display());
    assert!(launch_file(&c).lines().any(|l| l == want), "{}", launch_file(&c));
}

#[test]
fn without_the_bios_the_invitation_is_declined_and_the_sheet_says_what_is_missing() {
    let c = card("nobios", 1);
    let (mut a, mut f) = app(&c, "en");
    a.handle(link(Some(session(2))));
    a.handle(link(Some(gba_play(Phase::Invite, 0x0100_0012, None))));
    press(&mut a, Action::Up);
    press(&mut a, Action::A);
    press(&mut a, Action::Up);
    press(&mut a, Action::A);
    assert_eq!(requests(&mut f), [Request::Refuse { invite: 0x0100_0012 }]);
    assert_eq!(a.link_step(), Some(LinkStep::NoBios));
    let cv = draw(&mut a);
    let all = all_text(&cv);
    assert!(all.contains("The GBA BIOS is missing") && all.contains("gba_bios.bin"), "{all}");
    let first = cv.texts.iter().position(|(_, r)| r.h == 28 && r.x == 110).expect("the title");
    assert_eq!(cv.text_colors[first], lume_ui::app::warn_color(a.theme.color("fg")), "a warning");
    press(&mut a, Action::A);
    assert_eq!(a.link_step(), None);
}

#[test]
fn a_console_with_other_gba_games_picks_one_or_joins_without_the_game() {
    let c = card_with("nogame-pick", 1, 2);
    with_bios(&c);
    let (mut a, mut f) = app(&c, "en");
    a.handle(link(Some(session(2))));
    a.handle(link(Some(gba_play(Phase::Invite, 0x0100_0013, None))));
    press(&mut a, Action::Up);
    press(&mut a, Action::A);
    assert_eq!(a.link_step(), Some(LinkStep::Pick));
    let cv = draw(&mut a);
    let (game, join, decline) = (text(&cv, "Pocket 0000"), text(&cv, "Join without the game"), text(&cv, "Decline"));
    assert!(game.y < join.y && join.y < decline.y, "the games, then Join without the game, then Decline");
    // the third line: the note first, then the answer
    press(&mut a, Action::Down);
    press(&mut a, Action::Down);
    press(&mut a, Action::A);
    assert_eq!(a.link_step(), Some(LinkStep::NoGame));
    assert!(requests(&mut f).is_empty(), "nothing answered yet");
    // B declines
    press(&mut a, Action::B);
    assert_eq!(requests(&mut f), [Request::Refuse { invite: 0x0100_0013 }]);
    assert_eq!(a.link_step(), None);
}

#[test]
fn an_invitation_without_a_single_pak_mode_offers_no_join_without_the_game() {
    // a SNES game: every console needs its own copy
    let c = card_with("nogame-snes", 0, 1);
    with_bios(&c);
    let (mut a, mut f) = app(&c, "en");
    a.handle(link(Some(session(2))));
    a.handle(link(Some(with_play(2, Phase::Invite, 0x0100_0014, 1, None))));
    press(&mut a, Action::Up);
    press(&mut a, Action::A);
    assert_eq!(requests(&mut f), [Request::Refuse { invite: 0x0100_0014 }], "no game links with it: declined");
    assert_eq!(a.link_step(), Some(LinkStep::NoneHere), "and this console says why");
}

#[test]
fn the_launcher_shows_why_lume_run_did_not_open_the_game_less_start() {
    let c = card("nogame-notice", 1);
    fs::create_dir_all(c.root.join("run")).unwrap();
    fs::write(c.root.join("run/link-notice"), "no_bios\n").unwrap();
    let (mut a, _f) = app(&c, "pt");
    assert_eq!(a.link_step(), Some(LinkStep::NoBios));
    assert!(!c.root.join("run/link-notice").exists(), "shown once");
    a.texts = lume_ui::i18n::Texts::load(&repo().join("aports/lume-launcher-data/files/usr/share/lume/i18n"), "pt");
    assert!(all_text(&draw(&mut a)).contains("Falta a BIOS do GBA"));
}

/// second-card 2.4: lume-run closed a game because card 2 came out, or opened none.
#[test]
fn the_launcher_says_what_happened_to_a_game_of_card_2() {
    for (word, key) in [("card2_out", Some("s2_outGame")), ("card2_port", Some("s2_port")), ("card2_not_ready", Some("s2_notReady")), ("card2_not_saved", Some("s2_lostSave")), ("card2_closed", None), ("newer", None)] {
        let c = card(&format!("card2-{word}"), 1);
        fs::create_dir_all(c.root.join("run")).unwrap();
        fs::write(c.root.join("run/link-notice"), format!("{word}\n")).unwrap();
        // the text is made as the launcher starts, in its language then (English)
        let (mut a, _f) = app(&c, "en");
        assert_eq!(a.link_step(), None);
        assert!(!c.root.join("run/link-notice").exists(), "shown once");
        let cv = draw(&mut a);
        // (a long notice takes more than one line)
        let all = cv.texts.iter().map(|t| t.0.as_str()).collect::<Vec<_>>().join(" ");
        for k in ["s2_outGame", "s2_port", "s2_notReady", "s2_lostSave"] {
            assert_eq!(all.contains(a.texts.get(k)), key == Some(k), "{word} {k}: {:?}", cv.texts);
        }
        assert!(cv.clipped.is_empty(), "{:?}", cv.clipped);
    }
}

#[test]
fn the_sheets_without_the_game_in_the_three_languages_fit() {
    let c = card("nogame-langs", 1);
    for (lang, t, bios) in [("en", "Join without the game?", "The GBA BIOS is missing"), ("pt", "Entrar sem o jogo?", "Falta a BIOS do GBA"), ("es", "¿Entrar sin el juego?", "Falta la BIOS de GBA")] {
        let (mut a, _f) = app(&c, lang);
        a.handle(link(Some(session(2))));
        a.handle(link(Some(gba_play(Phase::Invite, 0x0100_0020, None))));
        press(&mut a, Action::Up);
        press(&mut a, Action::A);
        let cv = draw(&mut a);
        assert!(all_text(&cv).contains(t) && cv.has_text(a.texts.get("link_nogame")), "{lang}: {:?}", cv.texts);
        assert!(cv.clipped.is_empty(), "{lang}: {:?}", cv.clipped);
        // the sheet inside the 640x480 screen, clear of the status bar and the hints
        let sheet = cv.fills.iter().rev().find(|(r, col)| *col == a.theme.color("panel_bg") && r.w > 300).map(|(r, _)| *r).unwrap();
        assert!(sheet.x == 96 && sheet.w == 448 && sheet.y > 48 && sheet.bottom() < 432, "{lang}: {sheet:?}");
        press(&mut a, Action::Up);
        press(&mut a, Action::A);
        let cv = draw(&mut a);
        assert!(all_text(&cv).contains(bios), "{lang}: {:?}", cv.texts);
        assert!(cv.clipped.is_empty(), "{lang}: {:?}", cv.clipped);
    }
}
