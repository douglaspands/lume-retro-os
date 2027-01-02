//! The interface driven with the fake backend (lume-launcher tasks 7.1 and 7.3 to 7.7).
//!
//! Two runs, both must pass (the merge check of a lume-ui change runs both):
//! - with the stand-in widths (no font: the fake canvas estimates 0.55 em a character):
//!   `cargo test --manifest-path lume/Cargo.toml -p lume-ui`
//! - with the image's Roboto (what the device draws; the fonts are not in git: the
//!   lume-launcher package installs them in /usr/share/lume/fonts from Alpine's font-roboto,
//!   so extract that folder from a built package, below `<fonts>`), the variables given
//!   through cargo's `[env]` so no shell wrapper is needed:
//!   `cargo test --manifest-path lume/Cargo.toml -p lume-ui
//!   --config 'env.LUME_FONT="<fonts>/Roboto-Regular.ttf"'
//!   --config 'env.LUME_FONT_MEDIUM="<fonts>/Roboto-Medium.ttf"'
//!   --config 'env.LUME_FONT_BOLD="<fonts>/Roboto-Bold.ttf"'`
//!   (the inner double quotes are TOML's; `<fonts>` an absolute path). Only this run checks
//!   the glyphs (`i18n::tests::the_font_has_every_glyph_the_launcher_draws`), so a test
//!   must not count lines or pixels that only one of the two fonts gives.

mod common;

use std::collections::BTreeMap;
use std::fs;
use std::path::{Path, PathBuf};
use std::time::{Duration, Instant};

use common::{press, repo};
use image::{ImageFormat, Rgb, RgbImage};
use lume_core::catalog::Catalog;
use lume_core::runner::Runner;
use lume_core::testdir::TestDir;
use lume_ui::app::{App, DockItem, Ev, Exit, Screen, SetRow, WItem, WSheet};
use lume_ui::canvas::{Canvas, FakeCanvas};
use lume_ui::input::Action;
use lume_ui::system::FakeSystem;

// one frame on a new 640x480 fake canvas
use common::draw as draw_texts;
use common::draw as drawn;

struct Card {
    root: PathBuf,
    catalog: Catalog,
    runners: BTreeMap<String, Runner>,
    /// removes `root` when the card goes out of scope
    _guard: TestDir,
}

fn card(name: &str, snes_games: usize, covers: bool) -> Card {
    let guard = TestDir::new(&format!("lume-ui-{name}"));
    let root = guard.to_path_buf();
    let roms = root.join("storage/roms");
    fs::create_dir_all(roms.join("nes")).unwrap();
    for g in ["Super Mario Bros", "Súper Bros Ação", "Zelda"] {
        fs::write(roms.join("nes").join(format!("{g}.nes")), g).unwrap();
    }
    fs::create_dir_all(roms.join("snes/images")).unwrap();
    let mut gl = String::from("<?xml version=\"1.0\"?>\n<gameList>\n");
    for i in 0..snes_games {
        let n = format!("Game {i:04}");
        fs::write(roms.join("snes").join(format!("{n}.sfc")), &n).unwrap();
        let fav = if i == 7 { "<favorite>true</favorite>" } else { "" };
        let img = if covers {
            RgbImage::from_pixel(8, 8, Rgb([i as u8, 0, 0])).save_with_format(roms.join("snes/images").join(format!("{n}.png")), ImageFormat::Png).unwrap();
            format!("<image>./images/{n}.png</image>")
        } else {
            String::new()
        };
        gl.push_str(&format!("<game><path>./{n}.sfc</path><name>{n}</name>{fav}{img}</game>\n"));
    }
    gl.push_str("</gameList>\n");
    fs::write(roms.join("snes/gamelist.xml"), gl).unwrap();
    fs::create_dir_all(roms.join("ports")).unwrap();
    fs::write(roms.join("ports/Tool.sh"), "echo").unwrap();
    let mut catalog = common::catalog();
    // the tests of the options start from a console with no smoothing
    catalog.systems.iter_mut().find(|s| s.id == "snes").unwrap().smooth = lume_core::catalog::Smooth::Off;
    common::index(&root, &catalog);
    let runners = common::runners();
    Card { root, catalog, runners, _guard: guard }
}

fn app(c: &Card, sys: FakeSystem) -> App<FakeSystem> {
    App::new(common::paths(&c.root), c.catalog.clone(), c.runners.clone(), "aarch64", sys)
}

/// Ticks until the Wi-Fi calls in flight answered (their threads; 3 s at most).
fn settle(a: &mut App<FakeSystem>) {
    let t0 = Instant::now();
    while a.wifi_busy() && t0.elapsed() < Duration::from_secs(3) {
        a.handle(Ev::Tick);
        std::thread::sleep(Duration::from_millis(1));
    }
    assert!(!a.wifi_busy(), "the Wi-Fi calls did not answer");
}

fn go_dock(a: &mut App<FakeSystem>, want: DockItem) {
    a.dock_focus = a.dock.iter().position(|d| *d == want).unwrap();
}

/// The place of a system in the console list, by its id: the list is alphabetical, so a test
/// never counts on a position.
fn sys(a: &App<FakeSystem>, id: &str) -> usize {
    a.lib.system_index(id).unwrap_or_else(|| panic!("{id} is not on the console list"))
}

/// The Dock on the system `id`.
fn go_system(a: &mut App<FakeSystem>, id: &str) {
    let s = sys(a, id);
    go_dock(a, DockItem::System(s));
}

/// The list of `system` open on the game `file` (the file name in its folder): the same way the
/// `focus` request of the launcher's `cmd` goes there.
#[allow(dead_code)]
fn go_game(a: &mut App<FakeSystem>, system: &str, file: &str) {
    a.focus_game(system, file).unwrap_or_else(|e| panic!("{system}/{file}: {e}"));
}

#[test]
fn a_console_and_a_game_are_reached_by_their_names() {
    let c = card("goto", 20, false);
    let mut a = app(&c, FakeSystem::default());
    go_game(&mut a, "snes", "Game 0013.sfc");
    assert_eq!(a.screen, Screen::Grid);
    assert_eq!(a.focused_name().as_deref(), Some("Game 0013"));
    go_game(&mut a, "nes", "Zelda.nes");
    assert_eq!(a.focused_name().as_deref(), Some("Zelda"));
    a.focus_system("ports").unwrap();
    assert_eq!((a.screen, a.dock[a.dock_focus]), (Screen::Dock, DockItem::System(sys(&a, "ports"))));
    assert_eq!(a.focus_system("psx"), Err("no such console on the list"), "a console with no game is not on the list");
    // the Dock's own items
    a.focus_system("favorites").unwrap();
    assert_eq!(a.dock[a.dock_focus], DockItem::Favorites);
    a.focus_system("settings").unwrap();
    assert_eq!(a.dock[a.dock_focus], DockItem::Settings);
    assert_eq!(a.focus_game("snes", "Game 9999.sfc"), Err("no such game on the card"));
}

#[test]
fn the_launcher_takes_requests_and_tells_their_outcome_in_its_state() {
    let c = card("control", 20, false);
    let mut a = app(&c, FakeSystem::default());
    let st = a.control_state();
    assert_eq!((st.get("screen"), st.get("requests"), st.get("last")), (Some("dock"), Some("0"), None));
    assert!(a.handle(Ev::Control("focus snes Game 0007.sfc".into())));
    let st = a.control_state();
    assert_eq!(st.get("screen"), Some("grid"));
    assert_eq!((st.get("game_system"), st.get("game_path")), (Some("snes"), Some("Game 0007.sfc")));
    assert_eq!((st.get("requests"), st.get("last")), (Some("1"), Some("ok")));
    // search on the list on the screen
    assert!(a.handle(Ev::Control("search game 001".into())));
    assert_eq!(a.grid.as_ref().unwrap().items.len(), 11, "Game 0001 and 0010 to 0019");
    assert_eq!(a.control_state().get("filter"), Some("game 001"));
    // refused: the outcome says why, nothing moves
    assert!(!a.handle(Ev::Control("focus snes Nothing.sfc".into())));
    assert_eq!(a.control_state().get("last"), Some("fail no such game on the card"));
    assert!(!a.handle(Ev::Control("jump snes".into())));
    assert_eq!(a.control_state().get("last"), Some("fail unknown request"));
    // a dialog on the screen is never jumped over
    a.focus_game("snes", "Game 0003.sfc").unwrap();
    press(&mut a, Action::A);
    assert!(a.overlay_open());
    assert!(!a.handle(Ev::Control("focus nes".into())));
    assert_eq!(a.control_state().get("last"), Some("fail a dialog is open"));
    assert!(a.overlay_open());
    assert_eq!(a.control_state().get("requests"), Some("5"));
    // the state is one of the contract
    assert!(a.control_state().format().is_ok());
}

/// The tile colors of the Dock (`icon_bg`, or `icon_sel_bg` for the focused one): the
/// general one and every system's own (launcher-adjustments D6).
fn tile_colors(a: &App<FakeSystem>, focused: bool) -> Vec<lume_ui::canvas::Color> {
    let token = if focused { "icon_sel_bg" } else { "icon_bg" };
    let mut v = vec![a.theme.color(token)];
    v.extend(a.lib.systems.iter().map(|s| a.theme.system_color(&s.id, token)));
    v
}

fn is_tile(a: &App<FakeSystem>, col: lume_ui::canvas::Color) -> bool {
    tile_colors(a, false).contains(&col) || tile_colors(a, true).contains(&col)
}

#[test]
fn dock_rotates_and_skips_empty_systems() {
    let c = card("dock", 3, false);
    let mut a = app(&c, FakeSystem::default());
    let names: Vec<String> = a.lib.systems.iter().map(|s| s.id.clone()).collect();
    // alphabetical by name (NES, PortMaster, Super Nintendo); psx and the others have no game
    assert_eq!(names, ["nes", "ports", "snes"]);
    assert_eq!(a.dock.first(), Some(&DockItem::Favorites));
    assert_eq!(a.dock.last(), Some(&DockItem::Settings));
    assert_eq!(a.dock[a.dock.len() - 2], DockItem::Storage);
    assert_eq!(a.dock[a.dock.len() - 3], DockItem::Recent);
    go_dock(&mut a, DockItem::Settings);
    press(&mut a, Action::Right);
    assert_eq!(a.dock[a.dock_focus], DockItem::Favorites);
    press(&mut a, Action::Left);
    assert_eq!(a.dock[a.dock_focus], DockItem::Settings);
}

#[test]
fn console_list_is_alphabetical_with_the_case_ignored() {
    use lume_ui::library::alphabetical;
    use std::cmp::Ordering::Less;
    let c = card("alpha", 3, false);
    let a = app(&c, FakeSystem::default());
    let names: Vec<&str> = a.lib.systems.iter().map(|s| s.name.as_str()).collect();
    assert!(names.windows(2).all(|w| alphabetical(w[0], w[1]) != std::cmp::Ordering::Greater), "{names:?}");
    // the case does not count: "atari" before "NES"
    assert_eq!(alphabetical("atari", "NES"), Less);
    assert_eq!(alphabetical("NES", "nintendo 64"), Less);
}

#[test]
fn dock_motion_is_the_prototype_spring() {
    use lume_ui::app::cubic_bezier;
    let spring = |t: f32| cubic_bezier(0.22, 1.25, 0.36, 1.0, t);
    assert!(spring(0.0).abs() < 1e-3 && (spring(1.0) - 1.0).abs() < 1e-3);
    // it passes the mark a little and settles (the prototype's "light spring")
    let peak = (1..100).map(|i| spring(i as f32 / 100.0)).fold(0.0f32, f32::max);
    assert!(peak > 1.0 && peak < 1.1, "peak {peak}");
    // and most of the way is done early: smooth, not slow
    assert!(spring(0.3) > 0.75, "{}", spring(0.3));
    // the solver against the browsers' value of the standard "ease" at the middle
    assert!((cubic_bezier(0.25, 0.1, 0.25, 1.0, 0.5) - 0.8024).abs() < 0.002);
}

#[test]
fn no_frame_without_an_event() {
    let c = card("frames", 3, false);
    let mut a = app(&c, FakeSystem::default());
    let mut canvas = FakeCanvas::new(640, 480);
    a.draw(&mut canvas);
    assert_eq!(canvas.frames, 1);
    // idle on the Dock: the loop may sleep until an event comes
    assert_eq!(a.wait(), None);
    assert!(a.handle(Ev::Input(Action::Right, false)));
    a.draw(&mut canvas);
    assert_eq!(canvas.frames, 2);
    // the animation of that move asks for frames only until it ends (30 fps cap)
    if let Some(d) = a.wait() {
        assert!(d <= Duration::from_millis(33));
        std::thread::sleep(Duration::from_millis(250));
        a.handle(Ev::Tick);
        assert_eq!(a.wait(), None);
    }
}

#[test]
fn suspend_stops_drawing_answers_with_its_sequence_and_resume_redraws_once() {
    use lume_core::sleep::Notice;
    let c = card("sleep", 3, false);
    let mut a = app(&c, FakeSystem::default());
    let mut canvas = FakeCanvas::new(640, 480);
    a.draw(&mut canvas);
    let frames = canvas.frames;
    let focus = a.dock_focus;

    // suspend: no frame, the answer is queued with the same sequence
    assert!(!a.handle(Ev::Sleep(Notice::Suspend(4))));
    assert_eq!(a.suspend_reply.take(), Some(4));
    assert!(a.sleeping);
    assert_eq!(a.wait(), None);
    assert_eq!(a.idle_wait(), None);

    // between suspend and resume nothing asks for a frame and the input does nothing
    for ev in [Ev::Input(Action::Right, false), Ev::Tick, Ev::Volume(30), Ev::Brightness(30), Ev::FnTap] {
        assert!(!a.handle(ev));
    }
    assert!(!a.handle(Ev::Battery(50, false)), "data events update the state without a frame");
    assert_eq!(a.dock_focus, focus);
    assert_eq!(a.suspend_reply, None);
    assert_eq!(canvas.frames, frames);

    // resume: one redraw of the current screen, no answer
    assert!(!a.start_live);
    assert!(a.handle(Ev::Sleep(Notice::Resume(4))));
    assert!(std::mem::take(&mut a.start_live), "the time asleep is lived");
    assert!(!a.sleeping);
    assert_eq!(a.suspend_reply, None);
    a.draw(&mut canvas);
    assert_eq!(canvas.frames, frames + 1);
    assert!(!a.handle(Ev::Sleep(Notice::Resume(4))), "a second resume has nothing to redraw");
    assert!(!a.start_live);
    // the input works again
    assert!(a.handle(Ev::Input(Action::Right, false)));
}

#[test]
fn the_grid_goes_round_at_its_ends_but_a_held_button_stops() {
    let c = card("ends", 21, false);
    let mut a = app(&c, FakeSystem::default());
    go_system(&mut a, "snes");
    press(&mut a, Action::A);
    a.draw(&mut FakeCanvas::new(640, 480));
    let focus = |a: &App<FakeSystem>| a.grid.as_ref().unwrap().focus;
    let last = a.grid.as_ref().unwrap().items.len() - 1;
    a.handle(Ev::Input(Action::Up, true));
    assert_eq!(focus(&a), 0, "held: stops at the top");
    press(&mut a, Action::Up);
    assert_eq!(focus(&a), last);
    a.handle(Ev::Input(Action::Down, true));
    assert_eq!(focus(&a), last, "held: stops at the end");
    press(&mut a, Action::Down);
    assert_eq!(focus(&a), 0);
}

#[test]
fn grid_jump_filter_and_back() {
    let c = card("grid", 1000, false);
    let mut a = app(&c, FakeSystem::default());
    let mut canvas = FakeCanvas::new(640, 480);
    go_system(&mut a, "snes");
    press(&mut a, Action::A);
    a.draw(&mut canvas);
    assert_eq!(a.screen, Screen::Grid);
    let page = a.cols * a.rows;
    press(&mut a, Action::R1);
    let first = a.grid.as_ref().unwrap().focus;
    assert!(first > page, "one R1 moved {first}, a page is {page}");
    press(&mut a, Action::R1);
    let second = a.grid.as_ref().unwrap().focus - first;
    assert!(second > first, "a quick second R1 jumps further ({second} after {first})");
    std::thread::sleep(Duration::from_millis(750));
    a.jump.step(Instant::now() + Duration::from_secs(2), 1, 1000, page);
    // filter: case and accents ignored, every word required
    go_back(&mut a);
    go_dock(&mut a, DockItem::System(0));
    press(&mut a, Action::A);
    a.search("super bros");
    assert_eq!(a.grid.as_ref().unwrap().items.len(), 2);
    a.search("SUPER acao");
    assert_eq!(a.focused_name().as_deref(), Some("Súper Bros Ação"));
    // B clears the filter before leaving the list
    press(&mut a, Action::B);
    assert_eq!(a.screen, Screen::Grid);
    assert_eq!(a.grid.as_ref().unwrap().items.len(), 3);
    press(&mut a, Action::B);
    assert_eq!(a.screen, Screen::Dock);
    assert_eq!(a.dock[a.dock_focus], DockItem::System(0));
}

#[test]
fn card_logo_on_the_dock_in_the_icon_color() {
    let c = card("logo", 3, false);
    // an icons-only folder on the card for the default theme: a white disc on transparency
    let icons = c.root.join("storage/system/lume/themes/lume/icons");
    fs::create_dir_all(&icons).unwrap();
    let logo = image::RgbaImage::from_fn(200, 100, |x, y| {
        let inside = (x as i32 - 100).pow(2) + (y as i32 - 50).pow(2) < 45 * 45;
        image::Rgba([255, 255, 255, if inside { 255 } else { 0 }])
    });
    logo.save_with_format(icons.join("nes.png"), ImageFormat::Png).unwrap();
    let mut a = app(&c, FakeSystem::default());
    go_dock(&mut a, DockItem::System(0));
    let mut canvas = FakeCanvas::new(640, 480);
    a.draw(&mut canvas);
    // the focused tile shows the logo (2:1, inside 78% x 56% of the tile) in its icon color
    // (the system's own, D6)
    let sel = a.theme.system_color("nes", "icon_sel_fg");
    let logo = canvas.fills.iter().find(|(r, col)| *col == sel && r.w > 50 && r.w < 300).map(|(r, _)| *r).expect("logo drawn");
    assert_eq!(logo.w, logo.h * 2, "{logo:?}");
    let tile = canvas.fills.iter().find(|(r, col)| *col == a.theme.system_color("nes", "icon_sel_bg") && r.contains(&logo)).map(|(r, _)| *r).expect("on its tile");
    assert!(logo.w <= tile.w * 78 / 100 + 1 && logo.h <= tile.h * 56 / 100 + 1, "{logo:?} in {tile:?}");
    // a system without a logo keeps its abbreviation
    assert!(canvas.has_text("SNES"));
}

/// A red disc on transparency, `w` x `h` (2:1 when w = 2h), as an RGBA PNG.
fn disc_png(path: &Path, w: u32, h: u32, rgb: [u8; 3]) {
    let r = h as i32 * 45 / 100;
    let logo = image::RgbaImage::from_fn(w, h, |x, y| {
        let inside = (x as i32 - w as i32 / 2).pow(2) + (y as i32 - h as i32 / 2).pow(2) < r * r;
        // transparent black around it: a straight shrink would darken the soft edge
        if inside { image::Rgba([rgb[0], rgb[1], rgb[2], 255]) } else { image::Rgba([0, 0, 0, 0]) }
    });
    logo.save_with_format(path, ImageFormat::Png).unwrap();
}

#[test]
fn colored_card_logo_before_the_mask_and_nes_as_mask() {
    // launcher-adjustments D7: snes.color.png wins over snes.png of the same theme and is
    // drawn with its own colors; nes has only the mask and stays flat in the icon color
    let c = card("colorlogo", 3, false);
    let icons = c.root.join("storage/system/lume/themes/lume/icons");
    fs::create_dir_all(&icons).unwrap();
    disc_png(&icons.join("snes.color.png"), 200, 100, [220, 20, 20]);
    disc_png(&icons.join("snes.png"), 100, 100, [255, 255, 255]);
    disc_png(&icons.join("nes.png"), 200, 100, [255, 255, 255]);
    let mut a = app(&c, FakeSystem::default());
    go_system(&mut a, "snes");
    assert_eq!(a.lib.systems[sys(&a, "snes")].id, "snes");
    let mut canvas = FakeCanvas::new(640, 480);
    a.draw(&mut canvas);
    // the colored logo is a texture (recorded with no color), 2:1, inside 78% x 56% of the
    // focused tile, which keeps its icon_sel_bg (the system's own, D6; the only square of
    // the focused size)
    let sel_tile = canvas.fills.iter().find(|(r, col)| *col == a.theme.system_color("snes", "icon_sel_bg") && r.w > 150 && r.w == r.h).map(|(r, _)| *r).expect("focused tile");
    let logo = canvas.fills.iter().find(|(r, col)| *col == lume_ui::canvas::Color::default() && sel_tile.contains(r)).map(|(r, _)| *r).expect("colored logo drawn");
    assert_eq!(logo.w, logo.h * 2, "the 2:1 colored logo, not the 1:1 mask: {logo:?}");
    assert!(logo.w <= sel_tile.w * 78 / 100 + 1 && logo.h <= sel_tile.h * 56 / 100 + 1, "{logo:?} in {sel_tile:?}");
    // no mask in the focused tile: the colored logo replaced it
    let sel_fg = a.theme.system_color("snes", "icon_sel_fg");
    assert!(!canvas.fills.iter().any(|(r, col)| *col == sel_fg && sel_tile.contains(r) && r.w > 20), "mask drawn over the colored logo");
    // NES (not focused): its mask in its icon_fg, on a tile in its icon_bg
    let fg = a.theme.system_color("nes", "icon_fg");
    let nes = canvas
        .fills
        .iter()
        .find(|(r, col)| *col == fg && r.w > 10 && (r.w - 2 * r.h).abs() <= 1 && canvas.fills.iter().any(|(t, tc)| *tc == a.theme.system_color("nes", "icon_bg") && t.contains(r)))
        .map(|(r, _)| *r);
    assert!(nes.is_some(), "nes mask drawn in the icon color on its tile: {:?}", canvas.fills);
    assert_eq!(a.icon_count(), 2);
}

#[test]
fn preloaded_logos_give_the_same_first_frame_without_reading_the_card_again() {
    // fast-boot 5.2: the logos the Dock shows first are decoded while the video opens
    let c = card("preload", 3, false);
    let icons = c.root.join("storage/system/lume/themes/lume/icons");
    fs::create_dir_all(&icons).unwrap();
    disc_png(&icons.join("snes.color.png"), 200, 100, [220, 20, 20]);
    disc_png(&icons.join("nes.png"), 200, 100, [255, 255, 255]);
    fs::write(icons.join("gba.png"), b"not a picture").unwrap();
    let mut plain = app(&c, FakeSystem::default());
    go_system(&mut plain, "snes");
    let mut want = FakeCanvas::new(640, 480);
    plain.draw(&mut want);
    let mut a = app(&c, FakeSystem::default());
    go_system(&mut a, "snes");
    a.preload_logos();
    fs::remove_dir_all(&icons).unwrap();
    let mut got = FakeCanvas::new(640, 480);
    a.draw(&mut got);
    assert_eq!(got.fills, want.fills);
    assert_eq!((a.icon_count(), plain.icon_count()), (2, 2));
}

#[test]
fn lume_marcas_card_logo_replaces_the_acronym_and_others_keep_it() {
    // launcher-adjustments 14.2: the image brings no logo; the user's colored logo in the
    // card folder themes/lume-marcas/icons/ (no theme.toml there) replaces the acronym, and
    // a system without one keeps its acronym. The PNG is synthetic (a red disc).
    let c = card("marcaslogo", 3, false);
    choose_theme(&c, "lume-marcas");
    let icons = c.root.join("storage/system/lume/themes/lume-marcas/icons");
    fs::create_dir_all(&icons).unwrap();
    disc_png(&icons.join("snes.color.png"), 200, 100, [220, 20, 20]);
    let mut a = app(&c, FakeSystem::default());
    assert_eq!(a.theme.id, "lume-marcas");
    // the theme's colors: the general Lume tiles, the brand color on the symbol
    let lume = lume_ui::theme::Themes::new(&c.root.join("storage/system/lume"), &repo().join("aports/lume-launcher-data/files/usr/share/lume")).load("lume").unwrap();
    for sys in ["nes", "snes"] {
        assert_eq!(a.theme.system_color(sys, "icon_bg"), lume.color("icon_bg"), "{sys}");
        assert_eq!(a.theme.system_color(sys, "icon_sel_bg"), lume.color("icon_sel_bg"), "{sys}");
    }
    assert_eq!(a.theme.system_color("nes", "icon_fg"), lume.system_color("nes", "icon_bg"));
    go_system(&mut a, "snes");
    assert_eq!(a.lib.systems[sys(&a, "snes")].id, "snes");
    let mut canvas = FakeCanvas::new(640, 480);
    a.draw(&mut canvas);
    let sel_tile = canvas.fills.iter().find(|(r, col)| *col == a.theme.color("icon_sel_bg") && r.w > 100).map(|(r, _)| *r).expect("focused tile");
    let logo = canvas.fills.iter().find(|(r, col)| *col == lume_ui::canvas::Color::default() && sel_tile.contains(r)).map(|(r, _)| *r).expect("colored logo drawn");
    assert_eq!(logo.w, logo.h * 2, "{logo:?}");
    assert!(!canvas.has_text("SNES"), "the logo replaces the acronym");
    assert!(canvas.has_text("NES"), "a system without a logo keeps its acronym");
    assert_eq!(a.icon_count(), 1);
}

#[test]
fn icon_cache_stays_under_its_ceiling_with_large_logos() {
    use lume_ui::app::{icon_rgba, ICON_CACHE_BYTES};
    let c = card("biglogo", 3, false);
    let icons = c.root.join("storage/system/lume/themes/lume/icons");
    fs::create_dir_all(&icons).unwrap();
    // large logos, a colored one and a mask: decoded already shrunk to the tile (192 px)
    disc_png(&icons.join("snes.color.png"), 2400, 1200, [220, 20, 20]);
    disc_png(&icons.join("nes.png"), 1600, 1600, [255, 255, 255]);
    let mut a = app(&c, FakeSystem::default());
    let mut canvas = FakeCanvas::new(640, 480);
    for sys in [0, 1, 2, 0] {
        go_dock(&mut a, DockItem::System(sys));
        a.draw(&mut canvas);
        assert!(a.icon_bytes() <= ICON_CACHE_BYTES, "{}", a.icon_bytes());
    }
    assert_eq!(a.icon_count(), 2);
    assert_eq!(a.icon_bytes(), 192 * 96 * 4 + 192 * 192 * 4);
    // the shrunk colored logo keeps its color, also at the soft edge (no dark fringe)
    let (w, h, px) = icon_rgba(&icons.join("snes.color.png"), 192).unwrap();
    assert_eq!((w, h, px.len()), (192, 96, 192 * 96 * 4));
    let at = |x: u32, y: u32| &px[((y * w + x) * 4) as usize..((y * w + x) * 4 + 4) as usize];
    assert_eq!(at(96, 48), [220, 20, 20, 255]);
    let edge = px.chunks(4).find(|p| p[3] >= 64 && p[3] < 255).expect("a soft edge");
    assert!(edge[0] >= 200 && edge[1] <= 40, "edge {edge:?}");
}

#[test]
fn footer_centered_and_counter_above_the_hints_on_the_right() {
    // launcher-adjustments 2.3 (approved 2026-12-01): the counter leaves the header for its
    // own line between the focused name and the hints, right-aligned at x 620.8
    let c = card("footer", 12, false);
    let mut a = app(&c, FakeSystem { batt: Some((82, false)), ..Default::default() });
    go_system(&mut a, "snes");
    press(&mut a, Action::A);
    let mut canvas = FakeCanvas::new(640, 480);
    a.draw(&mut canvas);
    // the hints as a whole: as much room on the left as on the right
    let row: Vec<_> = canvas.texts.iter().filter(|(_, r)| r.y > 440).map(|(_, r)| *r).collect();
    let (left, right) = (row.iter().map(|r| r.x).min().unwrap(), row.iter().map(|r| r.right()).max().unwrap());
    // the first button's chip starts a little left of its letter
    assert!((left - (640 - right)).abs() <= 12, "left {left}, right {}", 640 - right);
    let count = canvas.texts.iter().find(|(t, _)| t == "1 / 12").unwrap().1;
    assert!((count.right() as f32 - 620.8).abs() <= 1.0, "right edge {count:?}");
    // inside its line (418.7 to 441.7): under the focused name, over the hints
    assert!(count.y >= 418 && count.bottom() <= 442, "{count:?}");
    let name = canvas.texts.iter().find(|(s, _)| s == "Game 0000").unwrap().1;
    assert!(name.bottom() <= 419, "name {name:?} over the counter's line");
    // nothing of it left in the header
    assert!(!canvas.texts.iter().any(|(t, r)| t.contains(" / ") && r.y < 50));
    // the search results (a filter on, keyboard closed) keep the same line
    a.search("game 000");
    assert_eq!(a.grid.as_ref().unwrap().items.len(), 10);
    let mut cv = FakeCanvas::new(640, 480);
    a.draw(&mut cv);
    let n = cv.texts.iter().find(|(t, _)| t == "1 / 10").map(|(_, r)| *r).expect("counter in the results");
    assert!((n.right() as f32 - 620.8).abs() <= 1.0 && n.y >= 418, "{n:?}");
}

#[test]
fn battery_in_the_status_bar_of_every_screen() {
    let c = card("battery", 3, false);
    let mut a = app(&c, FakeSystem { batt: Some((82, false)), ..Default::default() });
    let mut canvas = FakeCanvas::new(640, 480);
    a.draw(&mut canvas);
    assert!(canvas.has_text("82%"), "Dock");
    // one spot on every screen: the Dock, a list and the Settings draw it in the same rect
    let spot = |a: &mut App<FakeSystem>| {
        let mut cv = FakeCanvas::new(640, 480);
        a.draw(&mut cv);
        cv.texts.iter().find(|(t, _)| t == "82%").map(|(_, r)| *r).unwrap()
    };
    let on_dock = spot(&mut a);
    go_dock(&mut a, DockItem::System(0));
    press(&mut a, Action::A);
    let on_list = spot(&mut a);
    // the search keeps it in its spot (the bar ends before it)
    press(&mut a, Action::X);
    assert_eq!(spot(&mut a), on_list, "search");
    let mut cv = FakeCanvas::new(640, 480);
    a.draw(&mut cv);
    let bar = cv.fills.iter().find(|(r, col)| *col == a.theme.color("panel_bg_opaque") && r.y < 20 && r.w > 300).map(|(r, _)| *r).unwrap();
    // (the percent is the battery's left part since 2026-12-02: the bar ends 1 em before it)
    assert!(bar.right() <= on_list.x - 16, "the bar {bar:?} ends before the battery {on_list:?}");
    press(&mut a, Action::B);
    // over a menu it stays, undimmed: drawn after the dimming layer, the inside of its
    // stroke in the dimmed background
    press(&mut a, Action::A);
    assert!(a.overlay_open());
    let mut cv = FakeCanvas::new(640, 480);
    a.draw(&mut cv);
    let dim = cv.fills.iter().position(|(r, col)| r.w == 640 && r.h == 480 && *col == a.theme.color("overlay")).expect("the dimming layer");
    let pct = cv.texts.iter().find(|(t, _)| t == "82%").map(|(_, r)| *r).unwrap();
    assert_eq!(pct, on_list, "menu");
    let dimmed = a.theme.color("bg").under(a.theme.color("overlay"));
    let hole = cv.fills.iter().rposition(|(r, col)| *col == dimmed && r.y < 40 && r.x > 500).expect("battery drawn over the dimming");
    assert!(hole > dim);
    press(&mut a, Action::B);
    go_back(&mut a);
    go_dock(&mut a, DockItem::Settings);
    press(&mut a, Action::A);
    let on_settings = spot(&mut a);
    assert_eq!((on_dock, on_list), (on_settings, on_settings));
    go_back(&mut a);
    // the prototype's icon at 19.2 px (1 icon unit = 19.2 * 0.95 / 14 px): the outer body
    // 26.6 x 13.6 units, the level 20 units at 100%, all in the text color, also charging
    a.battery = Some((82, true));
    let mut cv = FakeCanvas::new(640, 480);
    a.draw(&mut cv);
    let u = 19.2 * 0.95 / 14.0;
    let fg = a.theme.color("fg");
    let body = cv.fills.iter().filter(|(r, col)| *col == fg && r.y < 40 && r.x > 500).map(|(r, _)| *r).max_by_key(|r| r.w * r.h).unwrap();
    assert!((body.w as f32 - 26.6 * u).abs() <= 1.0 && (body.h as f32 - 13.6 * u).abs() <= 1.0, "body {body:?}");
    let level = cv.fills.iter().filter(|(r, col)| *col == fg && r.y < 40 && r.x > body.x && r.right() < body.right() && r.h > 5 && r.w > 5).map(|(r, _)| *r).next().unwrap();
    assert!((level.w as f32 - 20.0 * 0.82 * u).abs() <= 1.0 && (level.h as f32 - 7.0 * u).abs() <= 1.0, "level {level:?}");
    assert!(!cv.fills.iter().any(|(r, col)| *col == a.theme.color("accent") && r.y < 40 && r.x > 500), "one color, no charging mark");
    go_dock(&mut a, DockItem::System(0));
    press(&mut a, Action::A);
    a.draw(&mut canvas);
    assert!(canvas.has_text("82%"), "list");
    // the battery on the header line; the counter is in its line above the hints (2.3)
    let pct = canvas.texts.iter().find(|(t, _)| t == "82%").unwrap().1;
    let count = canvas.texts.iter().find(|(t, _)| t == "1 / 3").unwrap().1;
    assert!(pct.right() <= 640 && pct.y < 40 && count.y > 400, "{count:?} {pct:?}");
    // a change redraws; the same reading does not
    assert!(a.handle(Ev::Battery(81, true)));
    assert!(!a.handle(Ev::Battery(81, true)));
    go_back(&mut a);
    go_dock(&mut a, DockItem::Settings);
    press(&mut a, Action::A);
    a.draw(&mut canvas);
    assert!(canvas.has_text("81%"), "Settings");
    // no battery (the VM): nothing drawn
    let mut b = app(&c, FakeSystem::default());
    let mut canvas = FakeCanvas::new(640, 480);
    b.draw(&mut canvas);
    assert!(!canvas.texts.iter().any(|(t, _)| t.ends_with('%')));
}

/// The game list against the prototype measured in the browser at 640x480 (2026-11-15):
/// header title at (28, 11.2) 28 px bold, counter and battery at y 16 (19.2 px), tiles
/// 143.6 x 167 from (16, 56.4) 11.2 apart, the focused name band 408-441.7 (22.4 px), the
/// hint circles 23.7 px at y 449.6. One pixel of rounding allowed.
#[test]
fn grid_matches_the_prototype_ruler() {
    let c = card("ruler", 12, true);
    let mut a = app(&c, FakeSystem { batt: Some((82, false)), ..Default::default() });
    go_system(&mut a, "snes");
    press(&mut a, Action::A);
    press(&mut a, Action::Right);
    let mut canvas = FakeCanvas::new(640, 480);
    a.draw(&mut canvas);
    let near = |a: i32, b: f32| (a as f32 - b).abs() <= 1.0;
    let title = a.lib.systems[sys(&a, "snes")].name.clone();
    let t = canvas.texts.iter().find(|(s, _)| *s == title).unwrap().1;
    // the one header style since 2026-12-02 (was 28 px bold at 28, 11.2): 19.2 px on the
    // battery's line (y 16), from 1 em, the tiles' left edge
    assert!(near(t.x, 16.0) && near(t.y, 16.0) && near(t.h, 19.2), "title {t:?}");
    // the counter (2.3): its own line 418.7-441.7, right edge at 620.8, 19.2 px
    let count = canvas.texts.iter().find(|(s, _)| s == "2 / 12").unwrap().1;
    assert!(near(count.right(), 620.8) && near(count.h, 19.2) && count.y >= 418 && count.bottom() <= 442, "counter {count:?}");
    let batt = canvas.texts.iter().find(|(s, _)| s == "82%").unwrap().1;
    // since 2026-12-02 the icon ends 1 em from the right (624) and the percent sits left of
    // it: 0.35 of the text before the icon's 29 units (1.303 px each) -> right edge 579.5
    assert!(near(batt.right(), 579.5) && near(batt.y, 16.0), "battery {batt:?}");
    // the unfocused tiles: the first and the third of the first row; the grid lost the
    // counter's 23 px line, still 2 rows (tiles 155.9 tall instead of 167.0)
    let tiles: Vec<_> = canvas.fills.iter().filter(|(_, col)| *col == a.theme.color("tile_bg")).map(|(r, _)| *r).collect();
    let first = tiles.iter().find(|r| near(r.x, 16.0)).copied().expect("first tile");
    assert!(near(first.y, 56.4) && near(first.w, 143.6) && near(first.h, 155.9), "tile {first:?}");
    let third = tiles.iter().find(|r| r.y == first.y && r.x > 300).copied().unwrap();
    assert!(near(third.x, 16.0 + 2.0 * (143.6 + 11.2)), "third {third:?}");
    let second_row = tiles.iter().find(|r| r.y > 200).copied().unwrap();
    assert!(near(second_row.y, 56.4 + 155.9 + 11.2), "second row {second_row:?}");
    assert_eq!(a.rows, 2);
    // the focused tile: 3% larger, about its center
    let sel = canvas.fills.iter().find(|(_, col)| *col == a.theme.color("tile_bg_sel")).map(|(r, _)| *r).unwrap();
    assert!(near(sel.w, 147.9) && near(sel.h, 160.6) && near(sel.y, 54.1), "focused {sel:?}");
    // the focused name, 22.4 px in the band 385.0-418.7
    let name = canvas.texts.iter().find(|(s, _)| s == "Game 0001").unwrap().1;
    assert!(near(name.h, 22.4) && name.y >= 385 && name.bottom() <= 419, "name {name:?}");
    // the hint circles
    let chip = canvas.fills.iter().find(|(r, col)| *col == a.theme.color("accent") && r.w == r.h && r.y > 440).map(|(r, _)| *r).unwrap();
    assert!(near(chip.w, 23.7) && near(chip.y, 449.6), "chip {chip:?}");
}

/// The Dock against the prototype measured in the browser at 640x480 (2026-11-15), Favorites
/// focused: the icons 172.8 at (233.6, 89.1), 130.1 at (414.4, 116.9) and 81.5 at
/// (552.5, 148.5), 8 px apart; the name 33.6 px at y 306.3, its subtitle 22.4 px at 348.2;
/// the battery ending at 622.7; the arrows' chip 39.2 x 23.7 at y 449.6. One pixel allowed.
#[test]
fn dock_matches_the_prototype_ruler() {
    dock_ruler("dockruler", None);
}

/// Lume Marcas (launcher-adjustments 14.2) keeps the Dock of Lume: the same ruler.
#[test]
fn dock_of_lume_marcas_matches_the_prototype_ruler() {
    dock_ruler("dockruler-marcas", Some("lume-marcas"));
}

/// Chooses the theme `id` on the card's settings, as Settings > Theme saves it.
fn choose_theme(c: &Card, id: &str) {
    let dir = c.root.join("storage/system/lume");
    fs::create_dir_all(&dir).unwrap();
    fs::write(dir.join("settings.toml"), format!("theme = \"{id}\"\n")).unwrap();
}

fn dock_ruler(name: &str, theme: Option<&str>) {
    let c = card(name, 12, false);
    if let Some(id) = theme {
        choose_theme(&c, id);
    }
    let mut a = app(&c, FakeSystem { batt: Some((82, false)), ..Default::default() });
    assert_eq!(a.theme.id, theme.unwrap_or("lume"));
    go_dock(&mut a, DockItem::Favorites);
    a.handle(Ev::Tick);
    let mut canvas = FakeCanvas::new(640, 480);
    a.draw(&mut canvas);
    let near = |a: i32, b: f32| (a as f32 - b).abs() <= 1.0;
    let fills = |col: &str| canvas.fills.iter().filter(|(_, c)| *c == a.theme.color(col)).map(|(r, _)| *r).collect::<Vec<_>>();
    let sel = fills("icon_sel_bg").into_iter().find(|r| r.w > 100).unwrap();
    assert!(near(sel.x, 233.6) && near(sel.y, 89.1) && near(sel.w, 172.8), "focused {sel:?}");
    // the neighbors are consoles: each tile in its own color (D6)
    let bgs = tile_colors(&a, false);
    let icons: Vec<_> = canvas.fills.iter().filter(|(_, c)| bgs.contains(c)).map(|(r, _)| *r).collect();
    let n1 = icons.iter().find(|r| r.x > 400 && r.w > 100).copied().unwrap();
    assert!(near(n1.x, 414.4) && near(n1.y, 116.9) && near(n1.w, 130.1), "neighbor {n1:?}");
    let n2 = icons.iter().find(|r| r.x > 540 && r.x < 600).copied().unwrap();
    assert!(near(n2.x, 552.5) && near(n2.y, 148.5) && near(n2.w, 81.5), "second {n2:?}");
    assert!(near(n1.x - sel.right(), 8.0), "gap {}", n1.x - sel.right());
    // the star on the focused icon: 0.42 of it, in the icon's color
    let star = canvas.fills.iter().find(|(r, col)| *col == a.theme.color("icon_sel_fg") && sel.contains(r) && r.w > 40).map(|(r, _)| *r).unwrap();
    assert!(near(star.w, 172.8 * 0.42), "star {star:?}");
    let name = canvas.texts.iter().find(|(s, _)| s == "Favorites").unwrap().1;
    assert!(near(name.y, 306.3) && near(name.h, 33.6), "name {name:?}");
    let sub = canvas.texts.iter().find(|(s, _)| s.ends_with(" games") || s.ends_with(" game")).unwrap().1;
    assert!(near(sub.y, 348.2) && near(sub.h, 22.4), "subtitle {sub:?}");
    // the battery: the one spot of every screen (the list's), not the prototype's Dock spot
    let batt = canvas.texts.iter().find(|(s, _)| s == "82%").unwrap().1;
    // since 2026-12-02 the icon ends 1 em from the right (624) and the percent sits left of
    // it: 0.35 of the text before the icon's 29 units (1.303 px each) -> right edge 579.5
    assert!(near(batt.right(), 579.5) && near(batt.y, 16.0), "battery {batt:?}");
    let nav = fills("nav_bg").into_iter().find(|r| r.y > 440).unwrap();
    assert!(near(nav.w, 39.2) && near(nav.h, 23.7) && near(nav.y, 449.6), "nav chip {nav:?}");
    assert!(canvas.has_text("Navigate") && canvas.has_text("Select"));
}

#[test]
fn dock_symbols_have_one_size() {
    // the star, the gear and the clock: 0.42 of the focused icon each (user's request,
    // 2026-11-15: the gear and the clock were smaller)
    let c = card("docksym", 3, false);
    let mut a = app(&c, FakeSystem::default());
    for item in [DockItem::Favorites, DockItem::Settings, DockItem::Recent] {
        go_dock(&mut a, item);
        let mut cv = FakeCanvas::new(640, 480);
        a.draw(&mut cv);
        let sel = cv.fills.iter().find(|(r, col)| *col == a.theme.color("icon_sel_bg") && r.w > 100).map(|(r, _)| *r).unwrap();
        let sym = cv.fills.iter().find(|(r, col)| *col == a.theme.color("icon_sel_fg") && sel.contains(r) && r.w > 40).map(|(r, _)| *r).unwrap();
        assert!((sym.w as f32 - 172.8 * 0.42).abs() <= 1.0, "{item:?}: {sym:?}");
    }
}

/// The Dock of `theme` with a Mega Drive game added to the card, focused on `focus`.
fn dock_colors_app(name: &str, theme: Option<&str>) -> (Card, App<FakeSystem>) {
    let c = card(name, 3, false);
    let md = c.root.join("storage/roms/megadrive");
    fs::create_dir_all(&md).unwrap();
    fs::write(md.join("Game A.md"), "md").unwrap();
    let ctx = lume_index::Ctx { storage: c.root.join("storage"), catalog: c.catalog.clone(), tile: lume_index::DEFAULT_TILE };
    for (_, r) in lume_index::update_all(&ctx, &[], false, |_, _, _| {}) {
        r.unwrap();
    }
    if let Some(id) = theme {
        choose_theme(&c, id);
    }
    let a = app(&c, FakeSystem::default());
    (c, a)
}

/// The tile (a square fill) under the text `abbr`, and the text's color.
fn tile_of(cv: &FakeCanvas, abbr: &str) -> (lume_ui::canvas::Rect, lume_ui::canvas::Color, lume_ui::canvas::Color) {
    let (_, t) = cv.texts.iter().find(|(s, _)| s == abbr).unwrap_or_else(|| panic!("{abbr} drawn"));
    let mid = lume_ui::canvas::Rect::new(t.x + t.w / 2, t.y + t.h / 2, 1, 1);
    // the smallest square holding the text's center: the tile, not a background behind it
    let (r, col) = cv.fills.iter().filter(|(r, _)| r.w == r.h && r.w > 40 && r.contains(&mid)).min_by_key(|(r, _)| r.w).copied().unwrap_or_else(|| panic!("tile of {abbr}"));
    (r, col, cv.text_color(abbr).unwrap())
}

#[test]
fn dock_colors_per_console_in_the_lume_theme() {
    // launcher-adjustments 2.1 (D6): the tile and the acronym use the system's resolved
    // tokens, normal and focused, as the table approved in 1.3 (2026-12-01)
    use lume_ui::canvas::Color;
    let hex = |s: &str| Color::parse(s).unwrap();
    let (_c, mut a) = dock_colors_app("dockcolors", None);
    assert_eq!(a.theme.id, "lume");
    let snes = a.lib.systems.iter().position(|s| s.id == "snes").unwrap();
    let md = a.lib.systems.iter().position(|s| s.id == "megadrive").expect("megadrive on the Dock");
    // each focused (the list is alphabetical: Mega Drive, NES, PortMaster, Super Nintendo)
    go_dock(&mut a, DockItem::System(snes));
    let mut cv = FakeCanvas::new(640, 480);
    a.draw(&mut cv);
    let (sel, bg, fg) = tile_of(&cv, "SNES");
    assert!(sel.w > 150, "focused {sel:?}");
    assert_eq!((bg, fg), (hex("#ffffff"), hex("#4f43ae")), "SNES focused");
    go_dock(&mut a, DockItem::System(md));
    let mut cv = FakeCanvas::new(640, 480);
    a.draw(&mut cv);
    let (sel, bg, fg) = tile_of(&cv, "MD");
    assert!(sel.w > 150, "focused {sel:?}");
    assert_eq!((bg, fg), (hex("#ffffff"), hex("#117bbd")), "Mega Drive focused");
    // and beside the focus: Mega Drive beside NES, SNES beside PortMaster
    go_system(&mut a, "nes");
    let mut cv = FakeCanvas::new(640, 480);
    a.draw(&mut cv);
    let (r, bg, fg) = tile_of(&cv, "MD");
    assert!(r.w < 150, "neighbor {r:?}");
    assert_eq!((bg, fg), (hex("#117bbd"), hex("#ffffff")), "Mega Drive");
    go_system(&mut a, "ports");
    let mut cv = FakeCanvas::new(640, 480);
    a.draw(&mut cv);
    let (r, bg, fg) = tile_of(&cv, "SNES");
    assert!(r.w < 150, "neighbor {r:?}");
    assert_eq!((bg, fg), (hex("#4f43ae"), hex("#ffffff")), "SNES");
    // the launcher's own items keep the general colors
    go_dock(&mut a, DockItem::Favorites);
    let mut cv = FakeCanvas::new(640, 480);
    a.draw(&mut cv);
    let general = (a.theme.color("icon_sel_bg"), a.theme.color("icon_sel_fg"));
    assert_eq!(general, (hex("#4DB3FF"), hex("#0F171E")));
    let sel = cv.fills.iter().find(|(r, col)| *col == general.0 && r.w > 150 && r.w == r.h).map(|(r, _)| *r).expect("Favorites in the general focus color");
    assert!(cv.fills.iter().any(|(r, col)| *col == general.1 && sel.contains(r) && r.w > 40), "the star in the general color");
}

#[test]
fn dock_in_one_color_without_a_systems_table() {
    // a theme with no [systems.*] (Material dark) draws every console as before: the
    // general tokens, normal and focused
    let (_c, mut a) = dock_colors_app("dockcolors-material", Some("material-dark"));
    assert_eq!(a.theme.id, "material-dark");
    let snes = a.lib.systems.iter().position(|s| s.id == "snes").unwrap();
    go_dock(&mut a, DockItem::System(snes));
    let mut cv = FakeCanvas::new(640, 480);
    a.draw(&mut cv);
    let (_, bg, fg) = tile_of(&cv, "SNES");
    assert_eq!((bg, fg), (a.theme.color("icon_sel_bg"), a.theme.color("icon_sel_fg")));
    // the others beside a focus (alphabetical: Mega Drive, NES, PortMaster, Super Nintendo)
    go_system(&mut a, "nes");
    let mut cv = FakeCanvas::new(640, 480);
    a.draw(&mut cv);
    for abbr in ["MD", "PM"] {
        let (_, bg, fg) = tile_of(&cv, abbr);
        assert_eq!((bg, fg), (a.theme.color("icon_bg"), a.theme.color("icon_fg")), "{abbr}");
    }
}

#[test]
fn ssh_over_wifi_switch_in_the_wifi_panel() {
    let c = card("sshwifi", 3, false);
    let mut a = app(&c, FakeSystem { wifi: true, addr: Some("192.168.1.20".into()), ..Default::default() });
    a.set_wifi_backend(std::sync::Arc::new(lume_core::wifi::Fake::prototype()));
    assert!(!a.settings.ssh_wifi, "off from the factory");
    go_dock(&mut a, DockItem::Settings);
    press(&mut a, Action::A);
    a.settings_focus = a.set_rows().iter().position(|r| *r == SetRow::Wifi).unwrap();
    settle(&mut a);
    let mut cv = FakeCanvas::new(640, 480);
    a.draw(&mut cv);
    assert!(cv.has_text("SSH over Wi-Fi") && cv.has_text("Off") && !cv.texts.iter().any(|(t, _)| t.starts_with("ssh console@")));
    // ▶ enters the Wi-Fi panel (6.3) on its switch; the SSH line is near the end (▲ wraps to
    // "Forget all networks", ▲ again); ◀▶ turn it on, saved for the root service
    press(&mut a, Action::Right);
    settle(&mut a);
    press(&mut a, Action::Up);
    press(&mut a, Action::Up);
    assert_eq!(a.wifi_focus(), &WItem::Ssh);
    press(&mut a, Action::Right);
    assert!(a.settings.ssh_wifi);
    let saved = fs::read_to_string(c.root.join("storage/system/lume/settings.toml")).unwrap();
    assert!(saved.lines().any(|l| l == "ssh_wifi = true"), "{saved}");
    // the service has not made the code yet: a dash, and the panel wakes up to show it (the
    // command and the code under the switch; ▼ to "Generate a new code" scrolls them in)
    press(&mut a, Action::Down);
    assert_eq!(a.wifi_focus(), &WItem::SshNew);
    let mut cv = FakeCanvas::new(640, 480);
    a.draw(&mut cv);
    assert!(cv.has_text("ssh console@192.168.1.20") && cv.has_text("Code") && cv.has_text("—"));
    assert_eq!(a.wait(), Some(Duration::from_millis(1000)));
    // the code on the card (made by lume-ssh-wifi): shown as it is; nothing wakes the loop now
    let code_file = c.root.join("storage/system/ssh/wifi-code");
    fs::create_dir_all(code_file.parent().unwrap()).unwrap();
    fs::write(&code_file, "7K4M-9Q2X\n").unwrap();
    assert!(a.handle(Ev::Tick));
    let mut cv = FakeCanvas::new(640, 480);
    a.draw(&mut cv);
    assert!(cv.has_text("7K4M-9Q2X") && cv.has_text("Generate a new code"));
    assert_eq!(a.wait(), None);
    // the code stays the same until asked: "Generate a new code" (A on it)
    assert!(cv.has_text("Select"), "the action line's hint");
    press(&mut a, Action::A);
    let new = fs::read_to_string(&code_file).unwrap().trim().to_string();
    assert!(lume_ui::app::is_ssh_code(&new) && new != "7K4M-9Q2X", "{new}");
    assert_eq!(a.ssh_code().as_deref(), Some(new.as_str()));
    // a broken file is never shown as a code
    fs::write(&code_file, "x; rm\n").unwrap();
    assert_eq!(a.ssh_code(), None);
    // back on the switch: off, and the action line goes away with it
    press(&mut a, Action::Up);
    press(&mut a, Action::A);
    assert!(!a.settings.ssh_wifi && a.ssh_state().is_none() && a.wifi_focus() == &WItem::Ssh);
}

#[test]
fn ssh_codes_use_the_alphabet() {
    for _ in 0..50 {
        let code = lume_ui::app::random_ssh_code().unwrap();
        assert!(lume_ui::app::is_ssh_code(&code), "{code}");
    }
    assert!(!lume_ui::app::is_ssh_code("7K4M-9Q2O"), "no O");
    assert!(!lume_ui::app::is_ssh_code("7K4M9Q2X"));
}

#[test]
fn level_colors_follow_the_theme_for_the_line_over_a_game() {
    // lume-input reads them to draw the same lines over a game (RetroArch LUME_LEVEL)
    let c = card("levelcolors", 3, false);
    let mut a = app(&c, FakeSystem::default());
    let path = c.root.join("storage/system/lume/level-colors");
    let hex = |col: lume_ui::canvas::Color| format!("{:02x}{:02x}{:02x}", col.r, col.g, col.b);
    let expect = |a: &App<FakeSystem>| format!("volume={}\nbrightness=ffffff\ncaution={}\n", hex(a.theme.color("accent")), hex(a.theme.color("caution")));
    assert_eq!(fs::read_to_string(&path).unwrap(), expect(&a));
    // no zone line on a board without backlight_warn (the R36S)
    assert!(!fs::read_to_string(&path).unwrap().contains("brightness_zone"));
    assert_eq!(a.theme.color("caution"), lume_ui::canvas::Color::parse("#ffb74d").unwrap());
    // another theme: the file follows
    go_dock(&mut a, DockItem::Settings);
    press(&mut a, Action::A);
    a.settings_focus = a.set_rows().iter().position(|r| *r == SetRow::Theme).unwrap();
    press(&mut a, Action::Right);
    press(&mut a, Action::Right); // Lume Brands: the same accent as Lume
    assert_eq!(a.theme.id, "lume-marcas");
    assert_eq!(fs::read_to_string(&path).unwrap(), expect(&a));
    press(&mut a, Action::Right);
    assert_eq!(a.theme.id, "material-dark");
    assert_eq!(fs::read_to_string(&path).unwrap(), expect(&a));
    assert_eq!(a.theme.color("accent"), lume_ui::canvas::Color::parse("#D0BCFF").unwrap());
    assert_eq!(a.theme.color("caution"), lume_ui::canvas::Color::parse("#FFB95C").unwrap());
    assert_eq!(a.theme.color("warn"), lume_ui::canvas::Color::parse("#F2B8B5").unwrap());
    // the light theme: its own darker amber and red
    press(&mut a, Action::Right);
    assert_eq!(a.theme.id, "material-light");
    assert_eq!(a.theme.color("caution"), lume_ui::canvas::Color::parse("#8B5000").unwrap());
    assert_eq!(a.theme.color("warn"), lume_ui::canvas::Color::parse("#B3261E").unwrap());
    assert_eq!(fs::read_to_string(&path).unwrap(), expect(&a));
}

/// The GA36's risk zone (launcher-adjustments 2.4): backlight_warn 8 on a 0-10 backlight.
fn ga36_zone() -> Option<lume_ui::system::BrightnessZone> {
    lume_ui::system::brightness_zone(8, 10, None)
}

#[test]
fn the_risk_zone_is_written_for_the_line_over_a_game() {
    // lume-run gives the zone and the caution color to lume-menu with the brightness line
    let c = card("levelzone", 3, false);
    let a = app(&c, FakeSystem { zone: ga36_zone(), ..Default::default() });
    let text = fs::read_to_string(c.root.join("storage/system/lume/level-colors")).unwrap();
    assert!(text.ends_with("caution=ffb74d\nbrightness_zone=70\n"), "{text:?}");
    assert_eq!(lume_core::input::level_zone(&text), Some((70, "ffb74d".into())));
    drop(a);
}

#[test]
fn the_brightness_line_shows_the_risk_zone_on_the_launcher() {
    // variation A (approved 2026-12-11): from 70% (level 7's top) up the track is caution at
    // 40% and the fill caution; under it the white line as before; the box does not move
    let c = card("edgezone", 3, false);
    let mut a = app(&c, FakeSystem { vol: 50, bri: 60, zone: ga36_zone(), ..Default::default() });
    let white = lume_ui::canvas::Color::rgb(255, 255, 255);
    let amber = a.theme.color("caution");
    let faint = lume_ui::canvas::Color { a: 102, ..amber };
    assert!(a.handle(Ev::Brightness(90)));
    let mut cv = FakeCanvas::new(640, 480);
    a.draw(&mut cv);
    let line: Vec<_> = cv.fills.iter().filter(|(r, _)| r.x == 0 && r.w == 5).copied().collect();
    // 70% of 480 = 336 rows from the bottom (y 144), 90% = 432 (y 48)
    let at = |col| line.iter().find(|(_, c)| *c == col).map(|(r, _)| *r);
    assert_eq!(at(white).map(|r| (r.y, r.bottom())), Some((144, 480)), "white under the zone");
    assert_eq!(at(amber).map(|r| (r.y, r.bottom())), Some((48, 144)), "the fill in the zone");
    assert_eq!(at(faint).map(|r| (r.y, r.bottom())), Some((0, 144)), "the track in the zone");
    let mut track = a.theme.color("muted");
    track.a = 77;
    assert_eq!(at(track).map(|r| (r.y, r.bottom())), Some((144, 480)), "the faint track under it");
    assert!(line.iter().all(|(r, _)| r.x == 0 && r.w == 5 && r.y >= 0 && r.bottom() <= 480));
    // under the zone: no amber fill, the zone still tinted
    assert!(a.handle(Ev::Brightness(50)));
    let mut cv = FakeCanvas::new(640, 480);
    a.draw(&mut cv);
    let line: Vec<_> = cv.fills.iter().filter(|(r, _)| r.x == 0 && r.w == 5).copied().collect();
    assert!(!line.iter().any(|(_, c)| *c == amber));
    assert!(line.iter().any(|(r, c)| *c == faint && r.h == 144));
    assert!(line.iter().any(|(r, c)| *c == white && r.y == 240));
    // the volume line on the right never has a zone
    a.handle(Ev::Volume(90));
    let mut cv = FakeCanvas::new(640, 480);
    a.draw(&mut cv);
    assert!(!cv.fills.iter().any(|(r, c)| r.x >= 600 && (*c == amber || *c == faint)));
}

#[test]
fn no_risk_zone_without_backlight_warn() {
    // the R36S: the brightness line and the Settings bar as before, nothing in caution
    let c = card("nozone", 3, false);
    let mut a = app(&c, FakeSystem { vol: 50, bri: 90, ..Default::default() });
    let amber = a.theme.color("caution");
    let faint = lume_ui::canvas::Color { a: 102, ..amber };
    assert!(a.handle(Ev::Brightness(90)));
    let mut cv = FakeCanvas::new(640, 480);
    a.draw(&mut cv);
    assert!(!cv.fills.iter().any(|(_, c)| *c == amber || *c == faint));
    go_dock(&mut a, DockItem::Settings);
    press(&mut a, Action::A);
    a.settings_focus = a.set_rows().iter().position(|r| *r == SetRow::Brightness).unwrap();
    let mut cv = FakeCanvas::new(640, 480);
    a.draw(&mut cv);
    assert!(cv.has_text("90%") && cv.text_color("90%") == Some(a.theme.color("fg")));
    assert!(!cv.fills.iter().any(|(_, c)| *c == amber || *c == faint));
}

#[test]
fn the_settings_brightness_bar_shows_the_risk_zone() {
    // variation A in the Settings: the zone from 75% of the bar (the step under 80%, the first
    // percent that sets level 8: 75% is still level 7, truncated); the value in caution from
    // 80%; the bar and the value line where they were (ruler of design-das-telas.md)
    let c = card("setzone", 3, false);
    let mut a = app(&c, FakeSystem { vol: 50, bri: 90, zone: ga36_zone(), ..Default::default() });
    go_dock(&mut a, DockItem::Settings);
    press(&mut a, Action::A);
    a.settings_focus = a.set_rows().iter().position(|r| *r == SetRow::Brightness).unwrap();
    let amber = a.theme.color("caution");
    let faint = lume_ui::canvas::Color { a: 102, ..amber };
    let accent = a.theme.color("accent");
    let near = |a: i32, b: f32| (a as f32 - b).abs() <= 1.0;
    let draw = |a: &mut App<FakeSystem>| {
        let mut cv = FakeCanvas::new(640, 480);
        a.draw(&mut cv);
        cv
    };
    let cv = draw(&mut a);
    assert_eq!(cv.text_color("90%"), Some(amber), "the value in the zone");
    let value = cv.texts.iter().find(|(t, _)| t == "90%").unwrap().1;
    // the bar: 8.8 tall, from 298.5, 311.1 wide (the same rects as without the zone)
    let bar: Vec<_> = cv.fills.iter().filter(|(r, _)| r.h == 9 && r.x >= 290 && r.y > value.y).copied().collect();
    let zx = 298.6 + 311.0 * 0.75;
    let track_l = bar.iter().find(|(_, c)| c.a == 77).unwrap().0;
    let track_r = bar.iter().find(|(_, c)| *c == faint).unwrap().0;
    assert!(near(track_l.x, 298.6) && near(track_l.right(), zx), "track {track_l:?}");
    assert!(near(track_r.x, zx) && near(track_r.right(), 298.6 + 311.0), "zone {track_r:?}");
    let fill_l = bar.iter().find(|(_, c)| *c == accent).unwrap().0;
    let fill_r = bar.iter().find(|(_, c)| *c == amber).unwrap().0;
    assert!(near(fill_l.x, 298.6) && near(fill_l.right(), zx), "fill {fill_l:?}");
    assert!(near(fill_r.x, zx) && near(fill_r.right(), 298.6 + 311.0 * 0.9), "fill in the zone {fill_r:?}");
    assert_eq!(track_l.y, fill_r.y);
    // adjusting (the panel has the focus): the value line is on its pill, in sel_fg for the
    // contrast (amber on the Lume blue pill cannot be read); the bar keeps the zone
    press(&mut a, Action::Right);
    assert_eq!(a.sys.bri, 90, "the first press enters the panel");
    let cv = draw(&mut a);
    assert_eq!(cv.text_color("90%"), Some(a.theme.color("sel_fg")));
    assert!(cv.fills.iter().any(|(_, c)| *c == amber) && cv.fills.iter().any(|(_, c)| *c == faint));
    // 75%: level 7, out of the zone: the value in the text color, the fill ends at the zone
    press(&mut a, Action::Left);
    press(&mut a, Action::Left);
    press(&mut a, Action::Left);
    assert_eq!(a.sys.bri, 75);
    press(&mut a, Action::B);
    let cv = draw(&mut a);
    assert_eq!(cv.text_color("75%"), Some(a.theme.color("fg")));
    assert_eq!(cv.texts.iter().find(|(t, _)| t == "75%").unwrap().1.y, value.y, "the value line does not move");
    assert!(!cv.fills.iter().any(|(_, c)| *c == amber), "no fill in the zone");
    assert!(cv.fills.iter().any(|(_, c)| *c == faint), "the zone is still shown");
    // 80%: level 8, the first in the zone
    press(&mut a, Action::Right);
    press(&mut a, Action::Right);
    press(&mut a, Action::B);
    assert_eq!(a.sys.bri, 80);
    let cv = draw(&mut a);
    assert_eq!(cv.text_color("80%"), Some(amber));
    // the volume bar has no zone
    a.settings_focus = a.set_rows().iter().position(|r| *r == SetRow::Volume).unwrap();
    let cv = draw(&mut a);
    assert!(!cv.fills.iter().any(|(_, c)| *c == amber || *c == faint));
    assert_eq!(cv.text_color("50%"), Some(a.theme.color("fg")));
}

#[test]
fn fn_volume_keys_show_a_white_line_on_the_left() {
    let c = card("brightbar", 3, false);
    let mut a = app(&c, FakeSystem { vol: 50, bri: 60, ..Default::default() });
    // on the Dock: the left edge, white, filled from the bottom; no number
    let shown = Instant::now();
    assert!(a.handle(Ev::Brightness(65)));
    let mut cv = FakeCanvas::new(640, 480);
    a.draw(&mut cv);
    let white = lume_ui::canvas::Color::rgb(255, 255, 255);
    assert_eq!(a.theme.color("brightness_bar"), white);
    let level = cv.fills.iter().find(|(r, col)| r.x == 0 && r.w == 5 && *col == white).map(|(r, _)| *r).expect("left line");
    assert_eq!((level.h, level.bottom()), (480 * 65 / 100, 480));
    assert!(cv.fills.iter().any(|(r, _)| r.x == 0 && r.w == 5 && r.h == 480), "the track");
    assert!(!cv.has_text("65%"));
    // the Dock's icons keep clear of it (5 px line and the 8 px gap)
    let icons: Vec<_> = cv.fills.iter().filter(|(r, col)| is_tile(&a, *col) && r.w > 40 && r.y < 400).map(|(r, _)| *r).collect();
    assert!(!icons.is_empty() && icons.iter().all(|r| r.x >= 13), "{icons:?}");
    // it goes away after its time, like the volume's
    let wait = a.wait().unwrap();
    assert!(wait <= lume_ui::app::VOLUME_BAR && wait + shown.elapsed() >= lume_ui::app::VOLUME_BAR);
    a.brightness_bar = a.brightness_bar.map(|(v, _)| (v, Instant::now()));
    assert!(a.handle(Ev::Tick));
    assert_eq!((a.brightness_bar, a.wait()), (None, None));
    // in the Settings: the Brightness panel shows it, no line
    go_dock(&mut a, DockItem::Settings);
    press(&mut a, Action::A);
    a.handle(Ev::Brightness(70));
    a.settings_focus = a.set_rows().iter().position(|r| *r == SetRow::Brightness).unwrap();
    let mut cv = FakeCanvas::new(640, 480);
    a.draw(&mut cv);
    assert!(cv.has_text("70%") && !cv.fills.iter().any(|(r, col)| r.x == 0 && *col == white));
}

/// The Settings against the prototype measured in the browser at 640x480 (2026-11-15), Theme
/// focused: title 22.4 px bold at (22.4, 9), battery ending at 617.6; the list from (16, 44.1),
/// 255.4 wide, items 26.7 tall every 28.3, text 16.8 px at +13.44/+3.36; the panel
/// (284.2, 44.1) 339.8 x 391.2, title 19.2 px at (298.6, 53.7), option rows 23.8 tall from
/// 81.6 (text 16 px at +4.8/+1.9), the note 14.4 px 7 px under them; the ▲▼ chip 42.3 wide.
#[test]
fn settings_match_the_prototype_ruler() {
    let c = card("setruler", 3, false);
    // a Wi-Fi adapter plugged: the list of the prototype starts with Wi-Fi (6.5 hides it
    // without one)
    let mut a = app(&c, FakeSystem { wifi: true, batt: Some((82, false)), vol: 60, bri: 80, ..Default::default() });
    go_dock(&mut a, DockItem::Settings);
    press(&mut a, Action::A);
    a.settings_focus = a.set_rows().iter().position(|r| *r == SetRow::Theme).unwrap();
    let mut canvas = FakeCanvas::new(640, 480);
    a.draw(&mut canvas);
    let near = |a: i32, b: f32| (a as f32 - b).abs() <= 1.0;
    let text = |s: &str| canvas.texts.iter().filter(|(t, _)| t == s).map(|(_, r)| *r).collect::<Vec<_>>();
    let title = text("Settings")[0];
    // the one header style since 2026-12-02 (was 22.4 px bold at 22.4, 9): 19.2 px medium on
    // the battery's line, from 1 em (the list's left edge)
    assert!(near(title.x, 16.0) && near(title.y, 16.0) && near(title.h, 19.2), "title {title:?}");
    // the battery: the one spot of every screen (the list's)
    let batt = text("82%")[0];
    // since 2026-12-02 the icon ends 1 em from the right (624) and the percent sits left of
    // it: 0.35 of the text before the icon's 29 units (1.303 px each) -> right edge 579.5
    assert!(near(batt.right(), 579.5) && near(batt.y, 16.0), "battery {batt:?}");
    // the list: Wi-Fi first (with its adapter, as the prototype), Language second, Theme third
    // and focused
    // the list and the panel from 49.6 (user's request, 2026-11-15: the same 14.3 px under
    // the header line, 35.25, as between the panel and the hints' chips; the prototype: 44.1)
    let top = 49.6;
    let sel = canvas.fills.iter().filter(|(r, col)| *col == a.theme.color("sel_bg") && r.x < 100).map(|(r, _)| *r).next().unwrap();
    assert!(near(sel.x, 16.0) && near(sel.y, top + 2.0 * 28.3) && near(sel.w, 255.4) && near(sel.h, 26.7), "focused item {sel:?}");
    let wifi = text("Wi-Fi")[0];
    assert!(near(wifi.x, 16.0 + 13.44) && near(wifi.y, top + 3.36) && near(wifi.h, 16.8), "item text {wifi:?}");
    let lang = text("Language")[0];
    assert!(near(lang.x, 16.0 + 13.44) && near(lang.y, top + 28.3 + 3.36) && near(lang.h, 16.8), "item text {lang:?}");
    // the panel
    let panel = canvas.fills.iter().find(|(r, col)| *col == a.theme.color("panel_bg") && r.w > 300).map(|(r, _)| *r).unwrap();
    assert!(near(panel.x, 284.2) && near(panel.y, top) && near(panel.w, 339.8) && near(panel.bottom(), 435.3), "panel {panel:?}");
    let ptitle = text("Theme").into_iter().find(|r| r.x > 280).unwrap();
    assert!(near(ptitle.x, 298.6) && near(ptitle.y, top + 9.6) && near(ptitle.h, 19.2), "panel title {ptitle:?}");
    // the options are lines like the list's items (user's request: one text size): Lume
    // chosen (the default), a pill 37.5 under the panel's top, 26.7 tall every 28.3, the
    // text 16.8 px at +13.44/+3.36, as on the left
    let opt = top + 37.5;
    let chosen = canvas.fills.iter().find(|(r, col)| *col == a.theme.color("sel_bg") && r.x > 280).map(|(r, _)| *r).unwrap();
    assert!(near(chosen.y, opt) && near(chosen.h, 26.7) && near(chosen.x, 298.6) && near(chosen.w, 311.0), "chosen {chosen:?}");
    let lume = text("Lume")[0];
    assert!(near(lume.x, 298.6 + 13.44) && near(lume.y, opt + 3.36) && near(lume.h, 16.8), "option {lume:?}");
    assert_eq!(lume.h, lang.h, "the panel's text is the list's size");
    let brands = text("Lume Brands")[0];
    assert!(near(brands.y, opt + 28.3 + 3.36), "second option {brands:?}");
    let dark = text("Dark")[0];
    // two pitches from the first option (the panel's top, 49.6 + 37.5, is a fraction of a
    // pixel above the ruler's, so measured from the first line)
    assert!(near(dark.y - lume.y, 2.0 * 28.3), "third option {dark:?} after {lume:?}");
    // the note: one more line under the four options, the same size
    let note = text("to adjust").into_iter().find(|r| r.x > 280).unwrap();
    assert!(near(note.y, opt + 4.0 * 28.3 + 3.36) && near(note.h, 16.8), "note {note:?}");
    // the hints: ▲▼ Navigate, ◀▶ to adjust, B Back
    let ud = canvas.fills.iter().find(|(r, col)| *col == a.theme.color("nav_bg") && r.y > 440 && r.w > 41).map(|(r, _)| *r).unwrap();
    assert!(near(ud.w, 42.3) && near(ud.y, 449.6), "▲▼ chip {ud:?}");
    // equal margins: header line (title box) to the panel, the panel to the chips
    // (the fake canvas gives the text's size as its height; the line is 1.172 of it)
    // since the one header style (2026-12-02) the header line is the battery's (it ends at
    // 38.5, the bold title ended at 35.3) and the panel kept its place: 3 px less above
    let above = panel.y - (title.y as f32 + title.h as f32 * 1.172).round() as i32;
    let below = ud.y - panel.bottom();
    assert!((above + 3 - below).abs() <= 1, "margins {above} above, {below} below");
    assert!(canvas.has_text("Navigate") && canvas.has_text("Back"));
}

#[test]
fn search_bar_on_top_keyboard_below_and_the_list_between() {
    let c = card("tvsearch", 12, true);
    let mut a = app(&c, FakeSystem::default());
    go_system(&mut a, "snes");
    press(&mut a, Action::A);
    press(&mut a, Action::X);
    // type "1" (numbers row, first key): the list filters as the user types
    press(&mut a, Action::Up);
    press(&mut a, Action::A);
    assert_eq!(a.grid.as_ref().unwrap().filter, "1");
    let mut canvas = FakeCanvas::new(640, 480);
    a.draw(&mut canvas);
    let n = a.grid.as_ref().unwrap().items.len();
    assert!(n > 0 && n < 12, "{n}");
    // the bar in the header band, with the text and the count; no title, no battery
    let typed = canvas.texts.iter().find(|(s, _)| s == "1").map(|(_, r)| *r).filter(|r| r.y < 53).expect("typed text in the bar");
    assert!(canvas.has_text(&format!("{n} games")) && typed.y < 53);
    assert!(!canvas.has_text(&a.lib.systems[sys(&a, "snes")].name));
    // the keyboard at the bottom, above the hints; the tiles between the bar and it
    let q = canvas.texts.iter().find(|(s, _)| s == "Q").unwrap().1;
    assert!(q.y > 240, "{q:?}");
    // (the keyboard panel may share the tiles' color: the tiles are the tall, narrow ones)
    let tiles: Vec<_> = canvas.fills.iter().filter(|(r, col)| *col == a.theme.color("tile_bg") && r.w > 100 && r.w < 300 && r.h > 100).map(|(r, _)| *r).collect();
    assert!(!tiles.is_empty() && tiles.iter().all(|r| r.y >= 53 && r.bottom() < q.y), "{tiles:?}");
    assert!(canvas.has_text("Close") && !canvas.has_text("Search"));
    // B lowers the keyboard and the bar goes away; the filter stays on the list
    press(&mut a, Action::B);
    assert!(!a.overlay_open());
    let mut canvas = FakeCanvas::new(640, 480);
    a.draw(&mut canvas);
    assert!(!canvas.has_text("Q") && !canvas.has_text(&format!("{n} games")));
    // the list name stays whole; the filter shows on the right of the header
    assert!(canvas.has_text(&a.lib.systems[sys(&a, "snes")].name) && canvas.has_text("“1”"));
    assert_eq!(a.grid.as_ref().unwrap().items.len(), n);
}

#[test]
fn settings_panel_text_is_one_size_on_every_item() {
    let c = card("panelsize", 3, false);
    let mut a = app(&c, FakeSystem { vol: 60, bri: 80, wifi: true, ..Default::default() });
    go_dock(&mut a, DockItem::Settings);
    press(&mut a, Action::A);
    for (i, row) in a.set_rows().into_iter().enumerate() {
        a.settings_focus = i;
        a.handle(Ev::Tick);
        let mut cv = FakeCanvas::new(640, 480);
        a.draw(&mut cv);
        let list_h = cv.texts.iter().find(|(_, r)| r.x < 100 && r.y > 40 && r.y < 400).map(|(_, r)| r.h).unwrap();
        // the panel's texts under its title (and above the hints): all the list's size
        let sizes: Vec<_> = cv.texts.iter().filter(|(_, r)| r.x > 280 && r.y > 75 && r.y < 430).map(|(t, r)| (t.clone(), r.h)).collect();
        // the one exception: the date and time fields of "Set the time", 24 px bold in the
        // approved 3.1 table (their labels and note keep the list's size)
        let sizes: Vec<_> = if row == SetRow::SetTime {
            sizes.into_iter().filter(|(t, _)| !t.chars().all(|ch| ch.is_ascii_digit() || ch == '-' || ch == ':')).collect()
        } else {
            sizes
        };
        assert!(sizes.iter().all(|(_, h)| *h == list_h), "{row:?}: {sizes:?} vs {list_h}");
    }
}

#[test]
fn the_settings_brightness_row_saves_the_level_and_the_volume_row_does_not() {
    // device-fixes 9.15: the user's brightness goes to the card; the volume has its own file
    let c = card("brisave", 3, false);
    let mut a = app(&c, FakeSystem { vol: 50, bri: 80, ..Default::default() });
    go_dock(&mut a, DockItem::Settings);
    press(&mut a, Action::A);
    let rows = a.set_rows();
    a.settings_focus = rows.iter().position(|r| *r == SetRow::Volume).unwrap();
    press(&mut a, Action::Right);
    press(&mut a, Action::Right);
    assert_eq!((a.sys.vol, a.sys.saved_bri), (55, None), "the volume row saves no brightness");
    press(&mut a, Action::B);
    a.settings_focus = rows.iter().position(|r| *r == SetRow::Brightness).unwrap();
    press(&mut a, Action::Right);
    press(&mut a, Action::Right);
    assert_eq!((a.sys.bri, a.sys.saved_bri), (85, Some(85)));
    press(&mut a, Action::Left);
    assert_eq!((a.sys.bri, a.sys.saved_bri), (80, Some(80)));
    // nothing about the levels is written to settings.toml any more
    assert!(!card_settings_written(&c) || !fs::read_to_string(c.root.join("storage/system/lume/settings.toml")).unwrap().contains("brightness"));
}

#[test]
fn settings_panel_takes_the_focus() {
    let c = card("panelfocus", 3, false);
    let mut a = app(&c, FakeSystem { vol: 50, bri: 80, ..Default::default() });
    go_dock(&mut a, DockItem::Settings);
    press(&mut a, Action::A);
    let vol = a.set_rows().iter().position(|r| *r == SetRow::Volume).unwrap();
    a.settings_focus = vol;
    // ◀▶ on the list change nothing
    press(&mut a, Action::Left);
    press(&mut a, Action::Right);
    assert_eq!((a.sys.vol, a.panel_focus), (50, Some(0)), "▶ entered the panel, nothing changed");
    // in the panel: ◀▶ adjust, ▲▼ stay on the one line, the hints are the line's
    press(&mut a, Action::Right);
    assert_eq!(a.sys.vol, 55);
    press(&mut a, Action::Down);
    assert_eq!(a.panel_focus, Some(0));
    let mut cv = FakeCanvas::new(640, 480);
    a.draw(&mut cv);
    assert!(cv.has_text("to adjust") && !cv.has_text("Navigate") && !cv.has_text("Open"));
    // the owner item: a tonal pill, not the focus pill; the panel's line has the focus
    let sel = a.theme.color("sel_bg");
    assert!(!cv.fills.iter().any(|(r, col)| *col == sel && r.x < 100), "no focus pill on the list");
    let line = cv.fills.iter().find(|(r, col)| *col == sel && r.x > 280).map(|(r, _)| *r).expect("focused line");
    let tonal = cv.fills.iter().find(|(r, col)| r.x == 16 && r.w > 250 && r.h < 30 && *col != sel).map(|(r, _)| *r).expect("owner mark");
    assert!(tonal.y > 49 && line.y > tonal.y - 300);
    // B goes back to the same item of the list
    press(&mut a, Action::B);
    assert_eq!((a.screen, a.settings_focus, a.panel_focus), (Screen::Settings, vol, None));
    let mut cv = FakeCanvas::new(640, 480);
    a.draw(&mut cv);
    assert!(cv.has_text("Navigate") && cv.has_text("Open"));
    // a choice list: entering lands on the chosen one; ▲▼ wrap; A picks
    a.settings_focus = a.set_rows().iter().position(|r| *r == SetRow::Language).unwrap();
    press(&mut a, Action::A);
    assert_eq!(a.panel_focus, Some(0));
    press(&mut a, Action::Up);
    assert_eq!(a.panel_focus, Some(2), "wraps to the last");
    assert_eq!(a.settings.language, "en", "moving does not pick");
    let mut cv = FakeCanvas::new(640, 480);
    a.draw(&mut cv);
    assert!(cv.has_text("Navigate") && cv.has_text("Select"));
    press(&mut a, Action::A);
    assert_eq!(a.settings.language, "es");
    // items without lines: System is only read, Power off is its own action
    press(&mut a, Action::B);
    a.settings_focus = a.set_rows().iter().position(|r| *r == SetRow::System).unwrap();
    press(&mut a, Action::Right);
    press(&mut a, Action::A);
    assert_eq!(a.panel_focus, None);
    // B on the list leaves the Settings
    press(&mut a, Action::B);
    assert_eq!(a.screen, Screen::Dock);
}

#[test]
fn settings_panel_focus_matches_the_ruler() {
    let c = card("panelruler", 3, false);
    let mut a = app(&c, FakeSystem { batt: Some((82, false)), ..Default::default() });
    go_dock(&mut a, DockItem::Settings);
    press(&mut a, Action::A);
    let theme = a.set_rows().iter().position(|r| *r == SetRow::Theme).unwrap();
    a.settings_focus = theme;
    press(&mut a, Action::A);
    press(&mut a, Action::Down); // the focus on the second theme, Lume still chosen
    let mut cv = FakeCanvas::new(640, 480);
    a.draw(&mut cv);
    let near = |a: i32, b: f32| (a as f32 - b).abs() <= 1.0;
    let top = 49.6;
    // the owner item where the focus pill was (16, top + 28.3 per item above it, 255.4 x
    // 26.7), tonal (Theme is the third item since Wi-Fi is always in the list, 6.3)
    let owner = cv.fills.iter().find(|(r, _)| near(r.x, 16.0) && near(r.y, top + 28.3 * theme as f32) && near(r.w, 255.4)).map(|(r, col)| (*r, *col)).expect("owner");
    assert!(near(owner.0.h, 26.7) && owner.1 != a.theme.color("sel_bg"), "{owner:?}");
    // the focused line: the second option's pill (one pitch under the first)
    let opt = top + 37.5;
    let pill = cv.fills.iter().find(|(r, col)| *col == a.theme.color("sel_bg") && r.x > 280).map(|(r, _)| *r).unwrap();
    assert!(near(pill.y, opt + 28.3) && near(pill.h, 26.7) && near(pill.x, 298.6) && near(pill.w, 311.0), "{pill:?}");
    // the chosen one keeps its ✓ but no pill; the hints are the line's
    assert!(cv.has_text("Select") && cv.has_text("Navigate") && cv.has_text("Back"));
}

#[test]
fn game_menu_sheet_matches_the_prototype_ruler() {
    let c = card("sheet", 3, true);
    let mut a = app(&c, FakeSystem::default());
    go_system(&mut a, "snes"); // snes, with covers
    press(&mut a, Action::A);
    press(&mut a, Action::A);
    let name = a.focused_name().unwrap();
    let mut cv = FakeCanvas::new(640, 480);
    a.draw(&mut cv);
    let near = |a: i32, b: f32| (a as f32 - b).abs() <= 1.0;
    let text = |cv: &FakeCanvas, s: &str| cv.texts.iter().find(|(t, _)| t == s).map(|(_, r)| *r).unwrap_or_else(|| panic!("{s}"));
    // the sheet: 576 wide from 32, centered; the cover column 160 wide from 46.4
    let sheet = cv.fills.iter().find(|(r, col)| *col == a.theme.color("panel_bg") && r.w > 500).map(|(r, _)| *r).unwrap();
    assert!(near(sheet.x, 32.0) && near(sheet.w, 576.0) && (sheet.y + sheet.bottom() - 480).abs() <= 1, "{sheet:?}");
    let cover = cv.fills.iter().find(|(r, col)| *col == a.theme.color("tile_bg_opaque") && near(r.x, 46.4)).map(|(r, _)| *r).expect("cover column");
    assert!(near(cover.w, 160.0) && near(cover.y, sheet.y as f32 + 14.4) && near(cover.bottom(), sheet.bottom() as f32 - 14.4), "{cover:?}");
    // the title 28 px bold, the subtitle (the system) 19.2 px 35 lower
    // (the grid under the sheet shows the same name above its hints)
    let title = cv.texts.iter().find(|(t, r)| *t == name && r.x > 200 && r.y < 300).map(|(_, r)| *r).unwrap();
    assert!(near(title.x, 220.8) && near(title.h, 28.0), "{title:?}");
    let sub = text(&cv, &a.lib.systems[sys(&a, "snes")].abbr);
    assert!(near(sub.y, title.y as f32 + 35.0) && near(sub.h, 19.2), "{sub:?}");
    // the rows 39.2 tall from 70.5 under the title, the label 20 px at (16, 7.6)
    let pill = cv.fills.iter().find(|(r, col)| *col == a.theme.color("sel_bg") && r.x > 200 && r.w > 300).map(|(r, _)| *r).unwrap();
    assert!(near(pill.x, 220.8) && near(pill.w, 372.8) && near(pill.h, 39.2) && near(pill.y, title.y as f32 + 70.5), "{pill:?}");
    let start = text(&cv, "Start game");
    assert!(near(start.x, 236.8) && near(start.y, pill.y as f32 + 7.6) && near(start.h, 20.0), "{start:?}");
    let fav = text(&cv, "Add to favorites");
    assert!(near(fav.y, pill.y as f32 + 3.0 * 39.2 + 7.6), "{fav:?}");
    // no states: the row says so, faded
    assert!(cv.has_text("no save states"));
    // the Settings submenu: "Default (value)", ‹ › only on the focused row
    press(&mut a, Action::Down);
    press(&mut a, Action::Down);
    press(&mut a, Action::A);
    let mut cv = FakeCanvas::new(640, 480);
    a.draw(&mut cv);
    assert!(cv.has_text(&format!("{} · Settings", a.lib.systems[sys(&a, "snes")].abbr)));
    let focused = cv.texts.iter().filter(|(t, _)| t.starts_with("‹ Default (") && t.ends_with(") ›")).count();
    let others = cv.texts.iter().filter(|(t, _)| t.starts_with("Default (") && !t.contains('‹')).count();
    assert_eq!((focused, others), (1, 4), "{:?}", cv.texts);
    assert!(cv.has_text("Default (Core)") && cv.has_text("Default (Off)") && !cv.has_text("Shader"));
    // (five rows, Emulator, Aspect, Smoothing, Screen lines and Performance: the sheet stays centered;
    // horizontally as the prototype's `suave-jogo`: the labels at 236.8, the values ending at 577.6)
    let sheet = panel(&a, &cv, 500);
    assert!(near(sheet.x, 32.0) && near(sheet.w, 576.0) && (sheet.y + sheet.bottom() - 480).abs() <= 1, "{sheet:?}");
    for (i, label) in ["Emulator", "Aspect", "Smoothing", "Screen lines", "Performance"].into_iter().enumerate() {
        let l = text(&cv, label);
        let first = text(&cv, "Emulator");
        assert!(near(l.x, 236.8) && near(l.y, first.y as f32 + i as f32 * 39.2), "{label}: {l:?} {first:?}");
    }
    let at = text(&cv, "Smoothing").y as f32 + 2.0;
    assert!(cv.texts.iter().any(|(t, r)| t == "Default (Off)" && near(r.right(), 577.6) && near(r.y, at)), "{:?}", cv.texts);
    let title = cv.texts.iter().find(|(t, r)| *t == name && r.x > 200 && r.y < 300).map(|(_, r)| *r).unwrap();
    let value = cv.texts.iter().find(|(t, _)| t.starts_with("‹ Default")).map(|(_, r)| *r).unwrap();
    assert!(near(value.right(), 593.6 - 16.0) && near(value.h, 17.0) && near(value.y, title.y as f32 + 70.5 + 9.6), "{value:?} {title:?}");
    // a value of the game's own: plain (no "Default"), and the console options count it
    press(&mut a, Action::Down);
    press(&mut a, Action::Right); // Aspect: Default -> the first one
    press(&mut a, Action::Up); // the focus off it: no arrows
    let mut cv = FakeCanvas::new(640, 480);
    a.draw(&mut cv);
    assert!(!cv.has_text("Default (Core)") && cv.texts.iter().filter(|(t, _)| t.starts_with("Default (")).count() == 3, "{:?}", cv.texts);
    press(&mut a, Action::B); // the game menu
    press(&mut a, Action::B); // the grid
    assert!(!a.overlay_open());
    press(&mut a, Action::Y);
    let mut cv = FakeCanvas::new(640, 480);
    a.draw(&mut cv);
    assert!(cv.has_text(&a.lib.systems[sys(&a, "snes")].name) && cv.has_text("Console options"));
    assert!(cv.has_text("1") && cv.has_text("Clear game options"));
    // the console column shows its abbreviation when the theme has no logo
    assert!(cv.texts.iter().any(|(t, r)| *t == a.lib.systems[sys(&a, "snes")].abbr && r.x < 220));
}

// ---- the system menu of the Fn button (device-fixes 9.11, D19) ----

fn fn_tap(a: &mut App<FakeSystem>) {
    assert!(a.handle(Ev::FnTap));
}

/// The sheet of the system menu: the panel_bg fill that is not the whole width.
fn panel(a: &App<FakeSystem>, cv: &FakeCanvas, min_w: i32) -> lume_ui::canvas::Rect {
    cv.fills.iter().find(|(r, col)| *col == a.theme.color("panel_bg") && r.w > min_w).map(|(r, _)| *r).expect("sheet")
}

#[test]
fn system_menu_over_the_grid_and_back_on_the_same_game() {
    let c = card("sys-grid", 12, false);
    let mut a = app(&c, FakeSystem::default());
    go_system(&mut a, "snes");
    press(&mut a, Action::A);
    press(&mut a, Action::Right);
    press(&mut a, Action::Right);
    let name = a.focused_name().unwrap();
    fn_tap(&mut a);
    let mut cv = FakeCanvas::new(640, 480);
    a.draw(&mut cv);
    assert!(cv.has_text("System menu") && cv.has_text("Settings") && cv.has_text("Restart") && cv.has_text("Power off"));
    assert!(!cv.has_text("Suspend"), "no Suspend item (15.7)");
    // the buttons go to the menu, not to the grid: Down moves the menu's focus
    press(&mut a, Action::Down);
    press(&mut a, Action::Right);
    assert_eq!(a.focused_name().unwrap(), name);
    // another tap closes it; the grid is as it was
    fn_tap(&mut a);
    assert_eq!(a.screen, Screen::Grid);
    assert_eq!(a.focused_name().unwrap(), name);
    let mut cv = FakeCanvas::new(640, 480);
    a.draw(&mut cv);
    assert!(!cv.has_text("System menu"));
    // B closes it too
    fn_tap(&mut a);
    press(&mut a, Action::B);
    assert_eq!(a.screen, Screen::Grid);
    assert_eq!(a.focused_name().unwrap(), name);
}

#[test]
fn system_menu_over_an_open_sheet_keeps_it() {
    let c = card("sys-sheet", 3, true);
    let mut a = app(&c, FakeSystem::default());
    go_system(&mut a, "snes");
    press(&mut a, Action::A);
    press(&mut a, Action::A); // the game sheet
    assert!(a.overlay_open());
    fn_tap(&mut a);
    let mut cv = FakeCanvas::new(640, 480);
    a.draw(&mut cv);
    assert!(cv.has_text("System menu") && cv.has_text("Start game"), "both layers are drawn");
    fn_tap(&mut a);
    assert!(a.overlay_open(), "the sheet stays open under the menu");
    // the sheet takes the buttons again
    press(&mut a, Action::B);
    assert!(!a.overlay_open());
}

#[test]
fn system_menu_focus_starts_on_power_off_and_wraps() {
    // launcher-adjustments 15.2 and 15.7 (user, 2026-12-01): Power off, Restart, Settings;
    // no Suspend
    let c = card("sys-focus", 3, false);
    let mut a = app(&c, FakeSystem::default());
    fn_tap(&mut a);
    let mut cv = FakeCanvas::new(640, 480);
    a.draw(&mut cv);
    assert!(!cv.has_text("Suspend"), "no Suspend item");
    // A on the first item asks to power off
    press(&mut a, Action::A);
    let mut cv = FakeCanvas::new(640, 480);
    a.draw(&mut cv);
    assert!(cv.has_text("The device will be turned off."));
    assert_eq!(a.exit, None);
    // up from Power off wraps to Settings
    let mut b = app(&c, FakeSystem::default());
    fn_tap(&mut b);
    press(&mut b, Action::Up);
    press(&mut b, Action::A);
    assert_eq!(b.screen, Screen::Settings);
}

#[test]
fn restart_and_power_off_confirmations_default_to_cancel_and_only_up_down_change_it() {
    let c = card("sys-confirm", 3, false);
    // (the item index, the exit code the action gives, the question)
    for (downs, exit, ask) in [(1, Exit::Restart, "The device will restart."), (0, Exit::Shutdown, "The device will be turned off.")] {
        let mut a = app(&c, FakeSystem::default());
        fn_tap(&mut a);
        for _ in 0..downs {
            press(&mut a, Action::Down);
        }
        press(&mut a, Action::A);
        let mut cv = FakeCanvas::new(640, 480);
        a.draw(&mut cv);
        assert!(cv.has_text(ask) && cv.has_text("Cancel"));
        // the focus starts on Cancel: A does nothing and the menu is back
        press(&mut a, Action::A);
        assert_eq!(a.exit, None);
        let mut cv = FakeCanvas::new(640, 480);
        a.draw(&mut cv);
        assert!(cv.has_text("System menu"), "Cancel goes back to the menu");
        // reopen: left and right change nothing, A still cancels
        press(&mut a, Action::A);
        press(&mut a, Action::Left);
        press(&mut a, Action::Right);
        press(&mut a, Action::A);
        assert_eq!(a.exit, None);
        // reopen: Up picks the action (left/right again do nothing), Down gets back to Cancel
        press(&mut a, Action::A);
        press(&mut a, Action::Up);
        press(&mut a, Action::Down);
        press(&mut a, Action::A);
        assert_eq!(a.exit, None, "Down went back to Cancel");
        press(&mut a, Action::A);
        press(&mut a, Action::Up);
        press(&mut a, Action::Left);
        press(&mut a, Action::Right);
        press(&mut a, Action::A);
        assert_eq!(a.exit, Some(exit));
    }
    assert_eq!(Exit::Restart as i32, 66);
    assert_eq!(Exit::Shutdown as i32, 0);
}

#[test]
fn confirmation_has_the_action_above_cancel_and_matches_the_prototype_ruler() {
    let c = card("sys-confirm-ruler", 3, false);
    let mut a = app(&c, FakeSystem::default());
    fn_tap(&mut a);
    press(&mut a, Action::Down);
    press(&mut a, Action::A);
    let mut cv = FakeCanvas::new(640, 480);
    a.draw(&mut cv);
    let near = |v: i32, b: f32| (v as f32 - b).abs() <= 1.0;
    // the sheet 576 x 177.7 at (32, 151.2)
    let sheet = panel(&a, &cv, 500);
    assert!(near(sheet.x, 32.0) && near(sheet.y, 151.2) && near(sheet.w, 576.0) && near(sheet.h, 177.7), "{sheet:?}");
    let t = |s: &str| cv.texts.iter().find(|(x, _)| x == s).map(|(_, r)| *r).unwrap_or_else(|| panic!("{s}"));
    let (action, cancel) = (t("Restart"), t("Cancel"));
    assert!(action.y < cancel.y);
    // the rows 39.2 tall from 236.1: the action, then Cancel (the focused pill) at 275.3
    let pill = cv.fills.iter().find(|(r, col)| *col == a.theme.color("sel_bg") && r.w > 500).map(|(r, _)| *r).unwrap();
    assert!(near(pill.x, 46.4) && near(pill.y, 275.3) && near(pill.w, 547.2) && near(pill.h, 39.2), "{pill:?}");
    assert!(near(action.y, 236.1 + 7.6) && near(cancel.y, 275.3 + 7.6), "{action:?} {cancel:?}");
}

#[test]
fn system_menu_sheet_matches_the_prototype_ruler() {
    let c = card("sys-ruler", 3, false);
    let mut a = app(&c, FakeSystem::default());
    // the table was measured in Portuguese
    a.settings.language = "pt".into();
    a.texts = lume_ui::i18n::Texts::load(&repo().join("aports/lume-launcher-data/files/usr/share/lume/i18n"), "pt");
    fn_tap(&mut a);
    let mut cv = FakeCanvas::new(640, 480);
    a.draw(&mut cv);
    let near = |v: i32, b: f32| (v as f32 - b).abs() <= 1.0;
    // the measured sheet had 4 items, 259.6 x 220.5 at (190.2, 129.7); with the 3 items of 15.7
    // it is one row (39.2) shorter and stays centred: 259.6 x 181.3 at (190.2, 149.35)
    // (the last one drawn: the Dock's icons come before the sheet)
    let sheet = cv.fills.iter().rev().find(|(r, col)| *col == a.theme.color("panel_bg") && r.w > 200 && r.h > 150).map(|(r, _)| *r).expect("sheet");
    assert!(near(sheet.x, 190.2) && near(sheet.y, 149.35) && near(sheet.w, 259.6) && near(sheet.h, 181.3), "{sheet:?}");
    // the first item in focus (the pill) 230.8 x 39.2, 49.4 below the sheet's top
    let pill = cv.fills.iter().rev().find(|(r, col)| *col == a.theme.color("sel_bg") && r.w > 100).map(|(r, _)| *r).unwrap();
    assert!(near(pill.x, 204.6) && near(pill.y, 198.7) && near(pill.w, 230.8) && near(pill.h, 39.2), "{pill:?}");
    // the items every 39.2 (+ the 7.6 of the text); the order of 15.2 without Suspend (15.7)
    let items: Vec<(String, i32)> = ["Desligar", "Reiniciar", "Configurações"]
        .iter()
        .map(|s| (s.to_string(), cv.texts.iter().filter(|(t, r)| t == s && r.x > 200 && r.y > 170).map(|(_, r)| r.y).min().unwrap_or_else(|| panic!("{s}"))))
        .collect();
    for (i, (s, y)) in items.iter().enumerate() {
        assert!(near(*y, 198.7 + i as f32 * 39.2 + 7.6), "{s} at {y}");
    }
}

// ---- the Fn hold hint (device-fixes 9.13, D19) ----

fn hold_table() -> Vec<lume_core::input::HoldEntry> {
    ["B=app_menu", "Vol=brightness", "Start=quit"]
        .iter()
        .map(|p| {
            let (b, a) = p.split_once('=').unwrap();
            lume_core::input::HoldEntry { button: b.into(), action: a.into() }
        })
        .collect()
}

fn lang_app(c: &Card, lang: &str) -> App<FakeSystem> {
    let mut a = app(c, FakeSystem::default());
    a.settings.language = lang.into();
    a.texts = lume_ui::i18n::Texts::load(&repo().join("aports/lume-launcher-data/files/usr/share/lume/i18n"), lang);
    a
}

/// The Fn hold hint's panel: the opaque panel fill that holds the "Fn" chord. Found by its
/// content, not by a width: with one row and the real Roboto it is narrower than 300 px
/// (launcher-adjustments 16.1), and the search field shares its colour.
fn hint_panel(a: &App<FakeSystem>, cv: &FakeCanvas) -> Option<lume_ui::canvas::Rect> {
    let holds_fn = |r: &lume_ui::canvas::Rect| cv.texts.iter().any(|(t, tr)| t == "Fn" && tr.x >= r.x && tr.right() <= r.right() && tr.y >= r.y && tr.bottom() <= r.bottom());
    cv.fills.iter().rev().find(|(r, col)| *col == a.theme.color("panel_bg_opaque") && r.h < 120 && holds_fn(r)).map(|(r, _)| *r)
}

#[test]
fn hold_hint_matches_the_prototype_ruler_in_pt_and_es() {
    let near = |v: i32, b: f32| (v as f32 - b).abs() <= 1.0;
    // The prototype's widths (pt 352.5, es 358.3; rows 303.2) come from the browser's font; the
    // bundled one is wider, so the width is checked as the widest row plus the 1.1 em paddings
    // (24.64 px each side) and the panel centred. Heights, y and the paddings are font-free.
    for (lang, tap, bri) in [("pt", "(toque): Menu do sistema", ": Brilho"), ("es", "(toque): Menú del sistema", ": Brillo")] {
        let c = card("hold-ruler", 3, false);
        let mut a = lang_app(&c, lang);
        assert!(a.handle(Ev::FnHold(hold_table())));
        let mut cv = FakeCanvas::new(640, 480);
        a.draw(&mut cv);
        let p = hint_panel(&a, &cv).expect("hint panel");
        assert!(near(p.y, 193.4) && near(p.h, 93.2), "{lang} {p:?}");
        assert!(((p.x + p.w / 2) - 320).abs() <= 1, "centred {p:?}");
        // the two rows at y 209.1 and 243.9 (27 high, 22.4 px text: the text top 2.3 below), x 168.4
        let text = |s: &str| cv.texts.iter().find(|(t, r)| t == s && r.y >= p.y && r.y < p.bottom()).map(|(_, r)| *r).unwrap_or_else(|| panic!("{s}"));
        let (fn1, t1, fn2, t2) = (text("Fn"), text(tap), text("Fn+Vol"), text(bri));
        assert!(near(fn1.x, p.x as f32 + 24.64) && near(fn2.x, p.x as f32 + 24.64), "{fn1:?} {fn2:?}");
        assert!(near(fn1.y, 209.1 + 2.3) && near(t1.y, 209.1 + 2.3) && near(fn2.y, 243.9 + 2.3) && near(t2.y, 243.9 + 2.3));
        // the panel is the widest row (the first here) plus the paddings
        assert!(near(p.w, (t1.right() - fn1.x) as f32 + 49.28), "{p:?} {fn1:?} {t1:?}");
        assert!(t1.x > fn1.x + fn1.w - 1 && t2.x >= fn2.x + fn2.w - 1);
    }
}

#[test]
fn hold_hint_shows_the_two_items_and_hides_on_release_without_opening_the_menu() {
    let c = card("hold-release", 3, false);
    let mut a = lang_app(&c, "en");
    assert!(a.handle(Ev::FnHold(hold_table())));
    let mut cv = FakeCanvas::new(640, 480);
    a.draw(&mut cv);
    assert!(cv.has_text("Fn") && cv.has_text("(tap): System menu") && cv.has_text("Fn+Vol") && cv.has_text(": Brightness"));
    assert!(!cv.has_text("System menu"), "no menu");
    assert!(a.handle(Ev::FnRelease), "the hint needs a frame to go");
    let mut cv = FakeCanvas::new(640, 480);
    a.draw(&mut cv);
    assert!(!cv.has_text("Fn+Vol") && hint_panel(&a, &cv).is_none());
    assert!(!cv.has_text("System menu") && !cv.has_text("Suspend"), "the release is not a tap");
    // a release without a hint changes nothing
    assert!(!a.handle(Ev::FnRelease));
}

#[test]
fn hold_hint_lists_only_the_chords_the_launcher_handles() {
    let c = card("hold-chords", 3, false);
    let mut a = lang_app(&c, "en");
    assert!(a.handle(Ev::FnHold(vec![])));
    let mut cv = FakeCanvas::new(640, 480);
    a.draw(&mut cv);
    assert!(hint_panel(&a, &cv).is_some() && !cv.has_text("Fn+Vol"));
}

#[test]
fn hold_hint_hides_on_brightness() {
    let c = card("hold-bri", 3, false);
    let mut a = lang_app(&c, "en");
    assert!(a.handle(Ev::FnHold(hold_table())));
    assert!(a.handle(Ev::Brightness(40)));
    let mut cv = FakeCanvas::new(640, 480);
    a.draw(&mut cv);
    assert!(!cv.has_text("Fn+Vol") && hint_panel(&a, &cv).is_none());
}

#[test]
fn hold_hint_is_ignored_with_the_system_menu_open_and_goes_when_it_opens() {
    let c = card("hold-menu", 3, false);
    let mut a = lang_app(&c, "en");
    fn_tap(&mut a);
    assert!(!a.handle(Ev::FnHold(hold_table())));
    let mut cv = FakeCanvas::new(640, 480);
    a.draw(&mut cv);
    assert!(cv.has_text("System menu") && !cv.has_text("Fn+Vol"));
    fn_tap(&mut a);
    // a hint that is up when the menu opens (a tap event while held) goes away
    assert!(a.handle(Ev::FnHold(hold_table())));
    fn_tap(&mut a);
    let mut cv = FakeCanvas::new(640, 480);
    a.draw(&mut cv);
    assert!(cv.has_text("System menu") && !cv.has_text("Fn+Vol"));
}


#[test]
fn settings_from_the_menu_and_b_back_to_the_grid_and_to_a_sheet() {
    let c = card("sys-settings", 12, false);
    let mut a = app(&c, FakeSystem::default());
    go_system(&mut a, "snes");
    press(&mut a, Action::A);
    press(&mut a, Action::Right);
    press(&mut a, Action::Down);
    let name = a.focused_name().unwrap();
    fn_tap(&mut a);
    press(&mut a, Action::Down); // Settings is third (15.2)
    press(&mut a, Action::Down);
    press(&mut a, Action::A);
    assert_eq!(a.screen, Screen::Settings);
    assert_eq!(a.settings_focus, 0);
    // B on the list: back to the grid, on the same game
    press(&mut a, Action::B);
    assert_eq!(a.screen, Screen::Grid);
    assert_eq!(a.focused_name().unwrap(), name);
    // with a game sheet open: it comes back open
    press(&mut a, Action::A);
    assert!(a.overlay_open());
    fn_tap(&mut a);
    press(&mut a, Action::Down); // Settings is third (15.2)
    press(&mut a, Action::Down);
    press(&mut a, Action::A);
    assert_eq!(a.screen, Screen::Settings);
    assert!(!a.overlay_open(), "the sheet waits behind the Settings");
    press(&mut a, Action::B);
    assert_eq!(a.screen, Screen::Grid);
    assert!(a.overlay_open());
    press(&mut a, Action::B);
    assert!(!a.overlay_open());
    // from the Dock, B goes to the Dock as before
    press(&mut a, Action::B);
    assert_eq!(a.screen, Screen::Dock);
    fn_tap(&mut a);
    press(&mut a, Action::Down); // Settings is third (15.2)
    press(&mut a, Action::Down);
    press(&mut a, Action::A);
    assert_eq!(a.screen, Screen::Settings);
    press(&mut a, Action::B);
    assert_eq!(a.screen, Screen::Dock);
}

#[test]
fn settings_lose_power_suspend_and_retroarch_and_wrap_at_games() {
    // Games is the last item since launcher-adjustments 8.4: the full RetroArch menu and Open
    // RetroArch live in it (full_menu_* tests)
    let c = card("sys-setrows", 3, false);
    let a = app(&c, FakeSystem::default());
    // lume-link 4.2: USB after the Card
    assert_eq!(&a.set_rows()[a.set_rows().len() - 3..], [SetRow::Card, SetRow::Usb, SetRow::Games]);
    let mut a = app(&c, FakeSystem { wifi: true, bluetooth: true, ..Default::default() });
    assert_eq!(&a.set_rows()[..2], [SetRow::Wifi, SetRow::Bluetooth]);
    go_dock(&mut a, DockItem::Settings);
    press(&mut a, Action::A);
    let n = a.set_rows().len();
    assert_eq!(a.set_rows()[n - 1], SetRow::Games);
    // down on the last item goes to the first item; up on the first goes to the last
    a.settings_focus = n - 1;
    press(&mut a, Action::Down);
    assert_eq!(a.settings_focus, 0);
    press(&mut a, Action::Up);
    assert_eq!(a.settings_focus, n - 1);
    // no text of the removed items on any row of the list
    let mut cv = FakeCanvas::new(640, 480);
    a.draw(&mut cv);
    assert!(!cv.has_text("Power off") && !cv.has_text("Suspend") && !cv.has_text("RetroArch") && !cv.has_text("Advanced mode"));
}

#[test]
fn dock_footer_shows_the_fn_hint_in_the_middle() {
    // launcher-adjustments 13.2 (P-106, approved in 13.1 on 2026-12-01): the whole "Fn Menu"
    // hint centered on the screen, over the Fn button; "◀▶ Navigate" on its left and
    // "A Select" on its right at the usual gap, in the three languages
    let c = card("sys-hint", 3, false);
    // at 640: 1 em = 16 px; chip 1.48 em, chip-text 0.36 em, gap 1.44 em, ◀▶ chip 2.45 em
    let (d, inner, between, nav_w) = (24, 6, 23, 39);
    for lang in ["en", "pt", "es"] {
        let mut a = lang_app(&c, lang);
        let mut cv = FakeCanvas::new(640, 480);
        a.draw(&mut cv);
        let fn_label = cv.texts.iter().find(|(s, _)| s == "Fn").map(|(_, r)| *r).expect("the Fn chip");
        let mut row: Vec<_> = cv.texts.iter().filter(|(_, r)| (r.y - 448).abs() <= 2).map(|(s, r)| (s.clone(), *r)).collect();
        row.sort_by_key(|(_, r)| r.x);
        assert_eq!(row.len(), 3, "{lang}: {row:?}");
        let (nav, menu, sel) = (row[0].1, row[1].1, row[2].1);
        // the Fn hint: its chip (centered on the label) and its text
        let chip_left = fn_label.x + fn_label.w / 2 - d / 2;
        assert_eq!(menu.x, chip_left + d + inner, "{lang}: the Fn hint's text right after its chip");
        let center = (chip_left + menu.right()) as f32 / 2.0;
        assert!((center - 320.0).abs() <= 1.0, "{lang}: Fn hint centered at {center}");
        // the sides at the usual gap, nothing over the Fn hint, nothing off the screen
        assert!((chip_left - nav.right() - between).abs() <= 1, "{lang}: left gap {}", chip_left - nav.right());
        assert!((sel.x - d - inner - menu.right() - between).abs() <= 1, "{lang}: right gap {}", sel.x - d - inner - menu.right());
        assert!(nav.x - inner - nav_w >= 0 && sel.right() <= 640, "{lang}: {nav:?} {sel:?}");
        assert!(row[0].0 != row[1].0 && row[1].0 != row[2].0, "{lang}: {row:?}");
    }
}


#[test]
fn games_item_holds_update_lists() {
    let c = card("games-item", 3, false);
    let mut a = app(&c, FakeSystem::default());
    go_dock(&mut a, DockItem::Settings);
    press(&mut a, Action::A);
    // "Update lists" is no longer an item of its own: it lives in Games
    let rows = a.set_rows();
    let games = rows.iter().position(|r| *r == SetRow::Games).unwrap();
    a.settings_focus = games;
    let mut cv = FakeCanvas::new(640, 480);
    a.draw(&mut cv);
    let list_texts: Vec<_> = cv.texts.iter().filter(|(_, r)| r.x < 280).map(|(t, _)| t.clone()).collect();
    assert!(list_texts.contains(&"Games".to_string()) && !list_texts.contains(&"Update lists".to_string()), "{list_texts:?}");
    let in_panel = cv.texts.iter().any(|(t, r)| t == "Update lists" && r.x > 280);
    assert!(in_panel, "Update lists is a line of the Games panel");
    assert!(cv.has_text("A to open") && cv.has_text("Open"));
    // A on Games enters its panel; A there starts the update
    press(&mut a, Action::A);
    assert!(!a.start_update && a.panel_focus == Some(0));
    let mut cv = FakeCanvas::new(640, 480);
    a.draw(&mut cv);
    assert!(cv.has_text("Update") && cv.has_text("A to update") && cv.has_text("Navigate"));
    press(&mut a, Action::A);
    assert!(a.start_update && a.updating.is_some());
}

/// The Settings on the Card item with its panel entered (focus on "Optimize now"), the
/// service's folders inside the test card.
fn open_card(c: &Card, free: Option<u64>) -> App<FakeSystem> {
    let mut a = app(c, FakeSystem { free, ..Default::default() });
    a.card_run = c.root.join("cardrun");
    go_dock(&mut a, DockItem::Settings);
    press(&mut a, Action::A);
    while a.set_rows()[a.settings_focus] != SetRow::Card {
        press(&mut a, Action::Down);
    }
    a
}

#[test]
fn card_item_sits_between_system_and_games() {
    let c = card("card-order", 3, false);
    let a = app(&c, FakeSystem::default());
    let rows = a.set_rows();
    let i = rows.iter().position(|r| *r == SetRow::Card).unwrap();
    assert_eq!((rows[i - 2], rows[i - 1], rows[i + 1], rows[i + 2]), (SetRow::System, SetRow::About, SetRow::Usb, SetRow::Games));
}

fn all_texts(cv: &FakeCanvas) -> String {
    cv.texts.iter().map(|(t, _)| t.as_str()).collect::<Vec<_>>().join(" ")
}

#[test]
fn usb_item_switches_pc_access_at_once_and_shows_the_address() {
    // lume-link 4.2, the approved prototype ?tela=usbssh and usbssh-off (5.1, link.js `panel`)
    for (lang, on_line, off_line, addr, on_note, off_note) in [
        ("en", "PC access by cable", "Off", "Address", "A PC on the USB cable reaches", "The USB cable only serves to play with another console."),
        ("pt", "Acesso do PC pelo cabo", "Desligado", "Endereço", "Um PC no cabo USB acessa", "O cabo USB só serve para jogar com outro console."),
        ("es", "Acceso por cable", "Desactivado", "Dirección", "Un PC en el cable USB accede", "El cable USB solo sirve para jugar con otra consola."),
    ] {
        let c = card(&format!("usb-{lang}"), 3, false);
        let mut a = app(&c, FakeSystem::default());
        a.settings.language = lang.into();
        a.texts = lume_ui::i18n::Texts::load(&repo().join("aports/lume-launcher-data/files/usr/share/lume/i18n"), lang);
        // usb-gadget's state (lume-integration 3.1): written by a living run loop
        a.usb_state_file = c.root.join("usb-state");
        let state = lume_core::usb::UsbState { address: Some("10.55.237.17".parse().unwrap()), host: None };
        fs::write(&a.usb_state_file, state.to_state(std::process::id()).format().unwrap()).unwrap();
        go_dock(&mut a, DockItem::Settings);
        press(&mut a, Action::A);
        while a.set_rows()[a.settings_focus] != SetRow::Usb {
            press(&mut a, Action::Down);
        }
        // on by default: the switch, the address and the note of what a PC reaches
        let cv = draw_texts(&mut a);
        // the ruler at 640x480: the panel's texts start right of the list (17.76 em + 0.9 em of
        // pad = 299.2 px) and every text stays on the screen
        let pc = cv.texts.iter().find(|(t, _)| t == on_line).map(|(_, r)| *r).unwrap();
        assert!(pc.x >= 299 && pc.x <= 320, "{lang}: the switch line at x {}", pc.x);
        for (t, r) in &cv.texts {
            assert!(r.x >= 0 && r.right() <= 640 && r.bottom() <= 480, "{lang}: {t:?} at {r:?}");
        }
        let t = all_texts(&cv);
        assert!(t.contains("USB") && t.contains(on_line) && t.contains(addr) && t.contains("10.55.237.17") && t.contains(on_note), "{lang}: {t}");
        assert_eq!(a.panel_rows(SetRow::Usb).len(), 1);
        // into the panel, A switches it off at once (no confirmation), the file says so
        press(&mut a, Action::Right);
        press(&mut a, Action::A);
        assert!(!a.settings.usb_ssh, "no confirmation: off at once");
        let saved = fs::read_to_string(c.root.join("storage/system/lume/settings.toml")).unwrap();
        assert!(saved.lines().any(|l| l == "usb_ssh = false"), "{saved}");
        assert!(!lume_core::settings::Settings::load(&c.root.join("storage/system/lume/settings.toml")).usb_ssh, "read as usb-gadget reads it");
        let t = all_texts(&draw_texts(&mut a));
        assert!(t.contains(off_line) && t.contains(off_note) && !t.contains("10.55.237.17"), "{lang}: off hides the address: {t}");
        // ◀▶ switch it back on
        press(&mut a, Action::Left);
        assert!(a.settings.usb_ssh);
        let saved = fs::read_to_string(c.root.join("storage/system/lume/settings.toml")).unwrap();
        assert!(!saved.contains("usb_ssh = false"), "{saved}");
        // no address (the USB service has not started, or stopped and took its state away): a dash
        fs::remove_file(&a.usb_state_file).unwrap();
        assert!(all_texts(&draw_texts(&mut a)).contains("—"));
    }
}

/// The versions of a console, with `n` packages and one of the longest names of the image.
fn about_info(n: usize) -> lume_core::about::About {
    let mut packages: Vec<_> = (1..n).map(|i| lume_core::about::Package { name: format!("pkg-{i:03}"), version: format!("1.{i}-r0") }).collect();
    packages.insert(0, lume_core::about::Package { name: "libretro-mame2003-plus-pgo-lume".into(), version: "0_git20261119-r3".into() });
    lume_core::about::About {
        system: Some("Lume Retro OS 0.1.0".into()),
        build: Some("20261218-125957".into()),
        date: Some("2026-12-18".into()),
        kernel: Some("7.3.9-lume".into()),
        libs: vec![("SDL3", Some("3.4.20".into())), ("sdl2-compat", Some("2.32.74".into())), ("Mesa", Some("26.3.1".into())), ("RetroArch", Some("1.22.2".into())), ("Alpine", None)],
        ports_base: Some("Debian 13 · glibc 2.41".into()),
        packages,
    }
}

/// The Settings with the focus on About (reached with the keys, as on the console).
fn open_about(c: &Card, lang: &str, n: usize) -> App<FakeSystem> {
    let mut a = app(c, FakeSystem { about: about_info(n), ..Default::default() });
    a.settings.language = lang.into();
    a.texts = lume_ui::i18n::Texts::load(&repo().join("aports/lume-launcher-data/files/usr/share/lume/i18n"), lang);
    go_dock(&mut a, DockItem::Settings);
    press(&mut a, Action::A);
    while a.set_rows()[a.settings_focus] != SetRow::About {
        press(&mut a, Action::Down);
    }
    a
}

#[test]
fn about_is_read_only_when_its_item_gets_the_focus() {
    let c = card("about-lazy", 3, false);
    let mut a = app(&c, FakeSystem { about: about_info(5), ..Default::default() });
    draw_texts(&mut a);
    go_dock(&mut a, DockItem::Settings);
    press(&mut a, Action::A);
    while a.set_rows()[a.settings_focus] != SetRow::System {
        press(&mut a, Action::Down);
        draw_texts(&mut a);
    }
    assert_eq!(a.sys.about_reads.get(), 0, "nothing read before the item is focused");
    press(&mut a, Action::Down);
    assert_eq!(a.sys.about_reads.get(), 1);
    // the screen redrawn and the list used: no second read
    draw_texts(&mut a);
    for k in [Action::A, Action::Down, Action::R1, Action::B] {
        press(&mut a, k);
        draw_texts(&mut a);
    }
    assert_eq!(a.sys.about_reads.get(), 1);
    // left and back: read again, so an update is seen
    press(&mut a, Action::Down);
    press(&mut a, Action::Up);
    assert_eq!(a.sys.about_reads.get(), 2);
}

#[test]
fn about_shows_every_version_and_fits_in_the_three_languages() {
    let c = card("about-fit", 3, false);
    for lang in ["en", "pt", "es"] {
        let mut a = open_about(&c, lang, 220);
        let cv = draw_texts(&mut a);
        for s in ["Lume Retro OS 0.1.0", "20261218-125957 · 2026-12-18", "Fake", "7.3.9-lume", "SDL3", "3.4.20", "sdl2-compat", "2.32.74", "Mesa", "26.3.1", "RetroArch", "1.22.2", "Alpine", "—", "Debian 13 · glibc 2.41", "220"] {
            assert!(cv.has_text(s), "{lang}: {s}");
        }
        let check = |cv: &FakeCanvas, what: &str| {
            assert!(cv.clipped.is_empty(), "{lang} {what}: {:?}", cv.clipped);
            let panel = cv.fills.iter().find(|(r, col)| *col == a.theme.color("panel_bg") && r.w > 300).map(|(r, _)| *r).unwrap();
            for (t, r) in cv.texts.iter().filter(|(_, r)| r.x > panel.x && r.y > panel.y && r.y < panel.bottom()) {
                assert!(r.right() <= panel.right() && r.bottom() <= panel.bottom(), "{lang} {what}: {t} {r:?} in {panel:?}");
            }
        };
        check(&cv, "versions");
        let mut b = open_about(&c, lang, 220);
        press(&mut b, Action::A);
        let cv = draw_texts(&mut b);
        check(&cv, "packages");
        assert!(cv.has_text("libretro-mame2003-plus-pgo-lume") && cv.has_text("0_git20261119-r3"));
    }
}

#[test]
fn about_package_list_scrolls_wraps_and_jumps_ten() {
    let c = card("about-list", 3, false);
    let rows = lume_ui::app::PACKAGE_ROWS;
    let mut a = open_about(&c, "en", 40);
    press(&mut a, Action::Right); // ▶ opens it as A
    let shown = |a: &mut App<FakeSystem>| {
        let cv = draw_texts(a);
        let first = cv.texts.iter().filter(|(t, r)| r.x > 280 && (t.starts_with("pkg-") || t.starts_with("libretro-"))).count();
        let pos = cv.texts.iter().find(|(t, _)| t.contains(" of 40")).map(|(t, _)| t.clone()).unwrap();
        (first, pos)
    };
    assert_eq!(shown(&mut a), (rows, "1 of 40".into()));
    press(&mut a, Action::Up); // wraps to the last one, in sight
    assert_eq!(shown(&mut a), (rows, "40 of 40".into()));
    assert_eq!(a.packages.unwrap().top, 40 - rows);
    press(&mut a, Action::Down);
    assert_eq!((shown(&mut a).1.as_str(), a.packages.unwrap().top), ("1 of 40", 0));
    for (k, want) in [(Action::R1, "11 of 40"), (Action::R1, "21 of 40"), (Action::R1, "31 of 40"), (Action::R1, "40 of 40"), (Action::L1, "30 of 40")] {
        press(&mut a, k);
        assert_eq!(shown(&mut a).1, want);
    }
    // B goes back to the versions, on the same item; B again leaves the Settings
    press(&mut a, Action::B);
    assert!(a.packages.is_none() && a.panel_focus.is_none() && a.set_rows()[a.settings_focus] == SetRow::About);
    assert!(draw_texts(&mut a).has_text("3.4.20"));
    // no package read: nothing to open
    let mut b = open_about(&c, "en", 40);
    b.sys.about.packages.clear();
    press(&mut b, Action::Down);
    press(&mut b, Action::Up);
    press(&mut b, Action::A);
    assert!(b.packages.is_none() && b.panel_focus.is_none());
}

#[test]
fn card_panel_without_history_says_never() {
    let c = card("card-never", 3, false);
    let mut a = open_card(&c, Some(58_400_000_000));
    let cv = draw_texts(&mut a);
    assert!(cv.has_text("Free space") && cv.has_text("58.4 GB"));
    assert!(cv.has_text("Last optimization") && cv.has_text("Last check"));
    assert_eq!(cv.texts.iter().filter(|(t, _)| t == "never").count(), 2);
    assert!(cv.has_text("Optimize now"));
    // launcher-adjustments 15.4: no "Check on next boot", no result line, no unused space
    assert!(!cv.has_text("Check on next boot") && !cv.texts.iter().any(|(t, _)| t.contains("freed")));
    assert!(!cv.has_text("Unused at the end of the card"));
}

#[test]
fn card_panel_with_history_shows_the_boot_numbers() {
    let c = card("card-history", 3, false);
    let m = c.root.join("storage/system/card");
    fs::create_dir_all(&m).unwrap();
    fs::write(m.join("last-trim"), "150\n").unwrap();
    fs::write(m.join("last-check"), "140\n").unwrap();
    let mut a = open_card(&c, None);
    let cv = draw_texts(&mut a);
    assert!(cv.has_text("boot 150") && cv.has_text("boot 140") && !cv.has_text("never"));
    // free space unreadable: a dash
    assert!(cv.has_text("—"));
    // garbage reads as never
    fs::write(m.join("last-trim"), "junk").unwrap();
    let mut a = open_card(&c, None);
    let cv = draw_texts(&mut a);
    assert!(cv.has_text("never") && cv.has_text("boot 140") && !cv.has_text("boot 150"));
}

#[test]
fn card_result_of_the_last_optimization_on_its_own_line() {
    let c = card("card-result", 3, false);
    let m = c.root.join("storage/system/card");
    fs::create_dir_all(&m).unwrap();
    fs::write(m.join("last-trim"), "152\n").unwrap();
    fs::write(m.join("last-trim-result"), "ok 1288490188\n").unwrap();
    let mut a = open_card(&c, Some(1_000_000_000));
    let cv = draw_texts(&mut a);
    // the ✓ is drawn, never sent to the font (it has none: a box on the R36S, 2026-11-19)
    assert!(cv.has_text("1.3 GB freed") && cv.has_text("boot 152"));
    assert!(!cv.texts.iter().any(|(t, _)| t.contains('✓')));
    // its own line: between the last optimization and the last check
    let y = |s: &str| cv.texts.iter().find(|(t, r)| t == s && r.x > 280).map(|(_, r)| r.y).unwrap();
    assert!(y("Last optimization") < y("1.3 GB freed") && y("1.3 GB freed") < y("Last check"));
    // fail: the card's message, in red
    fs::write(m.join("last-trim-result"), "fail the discard operation is not supported\n").unwrap();
    let mut a = open_card(&c, None);
    let cv = draw_texts(&mut a);
    assert!(cv.has_text("Card not supported") && !cv.texts.iter().any(|(t, _)| t.contains("freed")));
}

/// The Card item in `lang`, with no unused space after ROMS.
fn open_card_lang(c: &Card, lang: &str) -> App<FakeSystem> {
    let mut a = open_card(c, Some(1_000_000_000));
    a.settings.language = lang.into();
    a.texts = lume_ui::i18n::Texts::load(&repo().join("aports/lume-launcher-data/files/usr/share/lume/i18n"), lang);
    a
}

#[test]
fn card_result_of_the_boot_check_in_the_place_of_the_last_check() {
    // launcher-adjustments 15.12: the optimization also repairs BOOT; its result, value only, takes
    // the line of the last check (the same boot as the optimization's)
    let c = card("card-bootcheck", 3, false);
    let m = c.root.join("storage/system/card");
    fs::create_dir_all(&m).unwrap();
    fs::write(m.join("last-trim"), "152\n").unwrap();
    fs::write(m.join("last-check"), "152\n").unwrap();
    fs::write(m.join("last-trim-result"), "ok 1288490188\n").unwrap();
    fs::write(m.join("last-boot-check"), "ok 297795584\n").unwrap();
    let mut a = open_card(&c, Some(1_000_000_000));
    let cv = draw_texts(&mut a);
    assert!(cv.has_text("System: +298 MB recovered") && !cv.has_text("Last check"), "{}", all_texts(&cv));
    assert!(!cv.texts.iter().any(|(t, _)| t.contains('✓')));
    let y = |cv: &FakeCanvas, s: &str| cv.texts.iter().find(|(t, r)| t == s && r.x > 280).map(|(_, r)| r.y).unwrap_or_else(|| panic!("{s}"));
    assert!(y(&cv, "1.3 GB freed") < y(&cv, "System: +298 MB recovered") && y(&cv, "System: +298 MB recovered") < y(&cv, "Optimize now"));
    // the row of the last check: the action stays where it was
    fs::remove_file(m.join("last-boot-check")).unwrap();
    let mut b = open_card(&c, Some(1_000_000_000));
    let before = draw_texts(&mut b);
    assert!(before.has_text("Last check") && y(&before, "Optimize now") == y(&cv, "Optimize now"));
    for (text, want) in [
        ("ok 0\n", "System partition without errors"),
        ("ok\n", "System partition without errors"),
        ("ok 1500000000\n", "System: +1.5 GB recovered"),
        ("ok 400000\n", "System: +1 MB recovered"),
        ("fail errors left\n", "System partition not repaired"),
    ] {
        fs::write(m.join("last-boot-check"), text).unwrap();
        let mut a = open_card(&c, Some(1_000_000_000));
        let cv = draw_texts(&mut a);
        assert!(cv.has_text(want) && !cv.has_text("Last check"), "{text:?}: {}", all_texts(&cv));
    }
    // every state fits the panel in the three languages, with the font of the console
    if std::env::var_os("LUME_FONT").is_none() {
        return;
    }
    for lang in ["en", "pt", "es"] {
        for text in ["ok 297795584\n", "ok 0\n", "fail errors left\n"] {
            fs::write(m.join("last-boot-check"), text).unwrap();
            let mut a = open_card_lang(&c, lang);
            let cv = draw_texts(&mut a);
            assert!(cv.clipped.is_empty(), "{lang} {text:?}: {:?}", cv.clipped);
            let panel = cv.fills.iter().find(|(r, col)| *col == a.theme.color("panel_bg") && r.w > 300).map(|(r, _)| *r).unwrap();
            assert!(cv.texts.iter().filter(|(_, r)| r.x > 280 && r.y > panel.y && r.y < panel.bottom()).all(|(_, r)| r.x >= panel.x && r.right() <= panel.right()), "{lang} {text:?}");
        }
    }
}

#[test]
fn card_optimize_now_asks_then_restarts_with_the_request_on_the_card() {
    let c = card("card-optimize", 3, false);
    let m = c.root.join("storage/system/card");
    fs::create_dir_all(c.root.join("storage/logs")).unwrap();
    fs::write(c.root.join("storage/logs/.boot"), "151\n").unwrap();
    let mut a = open_card(&c, None);
    press(&mut a, Action::A); // enter the panel
    press(&mut a, Action::A); // "Optimize now": the confirmation
    let cv = draw_texts(&mut a);
    assert!(cv.has_text("Restart and optimize") && cv.has_text("Cancel"));
    // 15.12: the same optimization repairs the BOOT partition
    assert!(all_texts(&cv).contains("The console restarts, optimizes the card and repairs the system partition before opening the games."), "{}", all_texts(&cv));
    assert!(!m.join("check-next-boot").exists(), "asking writes nothing");
    // the focus starts on Cancel: A closes it, back on the panel (no system menu)
    press(&mut a, Action::A);
    assert_eq!(a.exit, None);
    let cv = draw_texts(&mut a);
    assert!(!cv.has_text("System menu") && !cv.has_text("Restart and optimize") && cv.has_text("Optimize now"));
    // B closes it as well
    press(&mut a, Action::A);
    press(&mut a, Action::B);
    assert_eq!(a.exit, None);
    assert!(!draw_texts(&mut a).has_text("System menu"));
    assert!(!m.join("check-next-boot").exists());
    // Up, A: the request with the number of this boot, then the restart
    press(&mut a, Action::A);
    press(&mut a, Action::Up);
    press(&mut a, Action::A);
    assert_eq!(fs::read_to_string(m.join("check-next-boot")).unwrap(), "151\n");
    assert_eq!(a.exit, Some(Exit::Restart));
}

#[test]
fn card_optimize_request_not_written_stays_and_says_so() {
    let c = card("card-optimize-fail", 3, false);
    // the marker folder is a file: the request cannot be written
    fs::create_dir_all(c.root.join("storage/system")).unwrap();
    fs::write(c.root.join("storage/system/card"), "").unwrap();
    let mut a = open_card(&c, None);
    press(&mut a, Action::A);
    press(&mut a, Action::A);
    press(&mut a, Action::Up);
    press(&mut a, Action::A);
    assert_eq!(a.exit, None, "no restart without the request");
    assert!(draw_texts(&mut a).has_text("Could not write to the card"));
}

#[test]
fn card_unused_space_after_roms_with_the_way_through_the_pc() {
    let c = card("card-spare", 3, false);
    let mut a = app(&c, FakeSystem { free: Some(58_400_000_000), spare: Some(3_700_000_000), ..Default::default() });
    go_dock(&mut a, DockItem::Settings);
    press(&mut a, Action::A);
    while a.set_rows()[a.settings_focus] != SetRow::Card {
        press(&mut a, Action::Down);
    }
    let cv = draw_texts(&mut a);
    assert!(cv.has_text("Unused at the end of the card") && cv.has_text("3.7 GB"));
    // the note, broken into lines inside the panel
    let first = cv.texts.iter().position(|(t, r)| r.x > 280 && t.starts_with("For the games")).expect("the note");
    let note: Vec<&str> = cv.texts[first..].iter().take_while(|(_, r)| r.x > 280 && r.y < 430).map(|(t, _)| t.as_str()).collect();
    assert!(note.len() > 1 && note.join(" ") == "For the games to use this space: on a PC, copy the ROMS folder, write the card again with Lume and copy the folder back.", "{note:?}");
    let panel = cv.fills.iter().find(|(r, col)| *col == a.theme.color("panel_bg") && r.w > 300).map(|(r, _)| *r).unwrap();
    assert!(cv.texts.iter().all(|(_, r)| r.x < 280 || r.right() <= panel.right()), "nothing past the panel");
    // the alignment slack after ROMS is no line
    let mut a = app(&c, FakeSystem { spare: Some(4 << 20), ..Default::default() });
    go_dock(&mut a, DockItem::Settings);
    press(&mut a, Action::A);
    while a.set_rows()[a.settings_focus] != SetRow::Card {
        press(&mut a, Action::Down);
    }
    assert!(!draw_texts(&mut a).has_text("Unused at the end of the card"));
}

/// lume-card running in `dir`: its request FIFO `cmd`, with a reader that stays open for as long
/// as the test process lives (without a reader a request finds no service). `card_requests`
/// takes what the launcher wrote to it.
fn card_service(dir: &Path) {
    use std::os::unix::ffi::OsStrExt;
    use std::os::unix::fs::OpenOptionsExt;
    fs::create_dir_all(dir).unwrap();
    let p = dir.join("cmd");
    if !p.exists() {
        let cp = std::ffi::CString::new(p.as_os_str().as_bytes()).unwrap();
        assert_eq!(unsafe { libc::mkfifo(cp.as_ptr(), 0o620) }, 0);
    }
    std::mem::forget(fs::OpenOptions::new().read(true).custom_flags(libc::O_NONBLOCK).open(&p).unwrap());
}

/// The lines the launcher wrote to the request FIFO of `card_service` since the last call.
fn card_requests(dir: &Path) -> String {
    use std::os::unix::fs::OpenOptionsExt;
    let mut rd = fs::OpenOptions::new().read(true).custom_flags(libc::O_NONBLOCK).open(dir.join("cmd")).unwrap();
    drain(&mut rd)
}

/// The state lume-card publishes in `dir`, as its shell writes it (docs/SERVICOS.md, section 9):
/// the contract's version line, `keys` (each line ending in a newline) and the pid of the service.
fn card_state(dir: &Path, keys: &str) {
    fs::create_dir_all(dir).unwrap();
    fs::write(dir.join("state"), format!("version 1\n{keys}pid {}\n", std::process::id())).unwrap();
}

/// The Card item with 3.7 GB unused after ROMS and the service's folder present, in `lang`.
fn open_card_spare(c: &Card, lang: &str) -> App<FakeSystem> {
    let mut a = app(c, FakeSystem { free: Some(58_400_000_000), spare: Some(3_700_000_000), ..Default::default() });
    a.card_run = c.root.join("cardrun");
    card_service(&a.card_run);
    a.settings.language = lang.into();
    a.texts = lume_ui::i18n::Texts::load(&repo().join("aports/lume-launcher-data/files/usr/share/lume/i18n"), lang);
    go_dock(&mut a, DockItem::Settings);
    press(&mut a, Action::A);
    while a.set_rows()[a.settings_focus] != SetRow::Card {
        press(&mut a, Action::Down);
    }
    a
}

/// The service's answer, taken by the next tick.
fn answer_plan(a: &mut App<FakeSystem>, text: &str) {
    card_state(&a.card_run, &format!("plan {text}"));
    assert!(a.handle(Ev::Tick), "the answer changes the panel");
}

#[test]
fn card_expansion_asks_the_service_and_waits_without_a_note() {
    let c = card("card-plan", 3, false);
    let mut a = open_card_spare(&c, "en");
    assert_eq!(card_requests(&a.card_run), "plan-expand\n", "the question is one line of the FIFO");
    assert!(a.wait().is_some_and(|d| d <= std::time::Duration::from_millis(50)), "looks for the answer");
    let cv = draw_texts(&mut a);
    assert!(cv.has_text("Unused at the end of the card") && cv.has_text("3.7 GB"));
    assert!(!cv.has_text("Expand to the end of the card") && !cv.texts.iter().any(|(t, _)| t.starts_with("For the games")));
    answer_plan(&mut a, "all 3700000000\n");
    assert!(a.wait().is_none_or(|d| d > std::time::Duration::from_millis(50)), "nothing wakes the panel any more");
    assert!(draw_texts(&mut a).has_text("Expand to the end of the card"));
    // leaving the item before an answer stops the waiting
    let mut a = open_card_spare(&c, "en");
    press(&mut a, Action::Up);
    assert!(a.wait().is_none_or(|d| d > std::time::Duration::from_millis(50)));
    // no unused space: nothing is asked
    card_requests(&c.root.join("cardrun"));
    open_card(&c, None);
    assert_eq!(card_requests(&c.root.join("cardrun")), "");
    // no service: nothing is asked, and nothing is waited for
    let c = card("card-plan-down", 3, false);
    let mut a = app(&c, FakeSystem { free: Some(58_400_000_000), spare: Some(3_700_000_000), ..Default::default() });
    a.card_run = c.root.join("cardrun");
    go_dock(&mut a, DockItem::Settings);
    press(&mut a, Action::A);
    while a.set_rows()[a.settings_focus] != SetRow::Card {
        press(&mut a, Action::Down);
    }
    assert!(!a.card_run.exists(), "the FIFO is never made by the launcher");
    assert!(a.wait().is_none_or(|d| d > std::time::Duration::from_millis(50)));
}

#[test]
fn card_expansion_all_part_and_only_through_the_pc() {
    let c = card("card-grow", 3, false);
    let m = c.root.join("storage/system/card");
    fs::create_dir_all(&m).unwrap();
    // the fullest panel: an optimization's result, and the last expansion failed
    fs::write(m.join("last-trim"), "152\n").unwrap();
    fs::write(m.join("last-check"), "152\n").unwrap();
    for full in [false, true] {
        if full {
            fs::write(m.join("last-trim-result"), "ok 1288490188\n").unwrap();
            fs::write(m.join("last-expand"), "160\n").unwrap();
            fs::write(m.join("last-expand-result"), "fail the volume is dirty\n").unwrap();
        }
        for lang in ["en", "pt", "es"] {
            for (answer, key, x, action) in [
                ("all 3700000000\n", "card_expand_note", "", true),
                ("part 1200000000\n", "card_expand_part", if lang == "en" { "1.2 GB" } else { "1,2 GB" }, true),
                ("part 1000000\n", "card_spare_note", "", false), // less than a line is worth
                ("none 0\n", "card_spare_note", "", false),
                ("fail refused: not exFAT\n", "card_spare_note", "", false),
            ] {
                let mut a = open_card_spare(&c, lang);
                answer_plan(&mut a, answer);
                let what = format!("{lang} {answer:?} full {full}");
                assert_eq!(a.panel_rows(SetRow::Card).len(), if action { 2 } else { 1 }, "{what}");
                let cv = draw_texts(&mut a);
                assert_eq!(cv.has_text(a.texts.get("card_expand")), action, "{what}");
                assert_eq!(cv.has_text(a.texts.get("card_expand_fail")), full, "{what}");
                // the fit, with the font of the console (the stand-in's letters are wider)
                if std::env::var_os("LUME_FONT").is_none() {
                    continue;
                }
                assert!(cv.clipped.is_empty(), "{what}: {:?}", cv.clipped);
                let panel = cv.fills.iter().find(|(r, col)| *col == a.theme.color("panel_bg") && r.w > 300).map(|(r, _)| *r).unwrap();
                assert!(cv.texts.iter().filter(|(_, r)| r.x > 280 && r.y > panel.y && r.y < panel.bottom()).all(|(_, r)| r.right() <= panel.right() && r.bottom() <= panel.bottom()), "{what}");
                // the whole note, word by word
                let want = a.texts.get(key).replace("{x}", x);
                let all = cv.texts.iter().filter(|(_, r)| r.x > 280 && r.y < panel.bottom()).map(|(t, _)| t.as_str()).collect::<Vec<_>>().join(" ");
                assert!(all.contains(&want), "{what}: {want:?} in {all:?}");
            }
        }
    }
}

#[test]
fn card_expansion_confirms_then_restarts_with_its_own_request() {
    let c = card("card-expand", 3, false);
    let m = c.root.join("storage/system/card");
    fs::create_dir_all(c.root.join("storage/logs")).unwrap();
    fs::write(c.root.join("storage/logs/.boot"), "151\n").unwrap();
    let mut a = open_card_spare(&c, "en");
    answer_plan(&mut a, "all 3700000000\n");
    press(&mut a, Action::A); // the panel, on "Optimize now"
    press(&mut a, Action::Down);
    let cv = draw_texts(&mut a);
    let pill = cv.fills.iter().find(|(r, col)| *col == a.theme.color("sel_bg") && r.x > 280).map(|(r, _)| *r).unwrap();
    let row = cv.texts.iter().find(|(t, _)| t == "Expand to the end of the card").map(|(_, r)| *r).unwrap();
    assert!(row.y >= pill.y && row.bottom() <= pill.bottom(), "the focus is on the expansion");
    assert!(cv.has_text("Navigate") && cv.has_text("Select"));
    press(&mut a, Action::A);
    let cv = draw_texts(&mut a);
    assert!(cv.has_text("Restart and expand") && cv.has_text("Cancel"));
    // Cancel has the focus: nothing happens, back on the panel
    press(&mut a, Action::A);
    assert!(a.exit.is_none() && !m.join("expand-next-boot").exists() && !draw_texts(&mut a).has_text("System menu"));
    press(&mut a, Action::A);
    press(&mut a, Action::B);
    assert!(a.exit.is_none() && !m.join("expand-next-boot").exists());
    press(&mut a, Action::A);
    press(&mut a, Action::Up);
    press(&mut a, Action::A);
    assert_eq!(fs::read_to_string(m.join("expand-next-boot")).unwrap(), "151\n");
    assert!(!m.join("check-next-boot").exists(), "only its own request");
    assert_eq!(a.exit, Some(Exit::Restart));
}

#[test]
fn card_result_of_the_last_expansion() {
    let c = card("card-expanded", 3, false);
    let m = c.root.join("storage/system/card");
    fs::create_dir_all(&m).unwrap();
    fs::write(m.join("last-expand"), "161\n").unwrap();
    fs::write(m.join("last-expand-result"), "ok 3700000000\n").unwrap();
    let mut a = open_card(&c, Some(62_100_000_000)); // all used: no unused space any more
    let cv = draw_texts(&mut a);
    assert!(cv.has_text("Last expansion") && cv.has_text("boot 161") && cv.has_text("+3.7 GB for the games"));
    assert!(!cv.has_text("Unused at the end of the card") && !cv.has_text("Expand to the end of the card"));
    let y = |s: &str| cv.texts.iter().find(|(t, r)| t == s && r.x > 280).map(|(_, r)| r.y).unwrap();
    assert!(y("Optimize now") < y("Last expansion") && y("Last expansion") < y("+3.7 GB for the games"));
}

/// The Card panel against the prototype's table (task 4.1) at 640x480, in the layout of the
/// other panels (lines like the list's items, panel from 49.6): x 298.6, 311.0 wide, title
/// 19.2 px, info rows and the action every 28.3 from 37.5 under the panel's top, the
/// pill 26.7 tall, the text 16.8 px at +13.44/+3.36.
#[test]
fn card_matches_the_prototype_ruler() {
    let c = card("card-ruler", 3, false);
    let mut a = open_card(&c, Some(58_400_000_000));
    press(&mut a, Action::A); // the pill on "Optimize now"
    let cv = draw_texts(&mut a);
    let near = |a: i32, b: f32| (a as f32 - b).abs() <= 1.0;
    let text = |s: &str| cv.texts.iter().filter(|(t, _)| t == s).map(|(_, r)| *r).collect::<Vec<_>>();
    let top = 49.6;
    let panel = cv.fills.iter().find(|(r, col)| *col == a.theme.color("panel_bg") && r.w > 300).map(|(r, _)| *r).unwrap();
    assert!(near(panel.x, 284.2) && near(panel.y, top) && near(panel.w, 339.8) && near(panel.bottom(), 435.3), "panel {panel:?}");
    let title = text("Card").into_iter().find(|r| r.x > 280).unwrap();
    assert!(near(title.x, 298.6) && near(title.y, top + 9.6) && near(title.h, 19.2), "title {title:?}");
    let first = top + 37.5;
    for (i, label) in ["Free space", "Last optimization", "Last check", "Optimize now"].into_iter().enumerate() {
        let t = text(label).into_iter().find(|r| r.x > 280).unwrap_or_else(|| panic!("{label}"));
        // (the pitch is 1.769 em = 28.304 px, the text inset 0.21 em rounded to 3 px)
        let y = first + i as f32 * 28.304;
        assert!(near(t.x, 298.6 + 13.44) && near(t.y, y + 3.0) && near(t.h, 16.8), "{label} {t:?}");
    }
    // the focused action: the pill of the same measures as the other panels' lines
    let pill = cv.fills.iter().find(|(r, col)| *col == a.theme.color("sel_bg") && r.x > 280).map(|(r, _)| *r).unwrap();
    assert!(near(pill.x, 298.6) && near(pill.y, first + 3.0 * 28.3) && near(pill.w, 311.0) && near(pill.h, 26.7), "pill {pill:?}");
    // the values end at the same inset on the right
    let free = text("58.4 GB")[0];
    assert!(near(free.right(), 298.6 + 311.0 - 13.44), "value {free:?}");
    // one action: no ▲▼ hint
    assert!(cv.has_text("Select") && !cv.has_text("Navigate") && cv.has_text("Back"));
}

/// The Card item with a card of 31.9 GB in slot 2 (launcher-adjustments 20.2), in `lang`, with
/// `spare` bytes unused after ROMS and the service's folder present.
fn open_card2(c: &Card, lang: &str, spare: Option<u64>) -> App<FakeSystem> {
    let mut a = app(c, FakeSystem { free: Some(58_400_000_000), spare, card2: Some(31_900_000_000), ..Default::default() });
    a.card_run = c.root.join("cardrun");
    card_service(&a.card_run);
    a.settings.language = lang.into();
    a.texts = lume_ui::i18n::Texts::load(&repo().join("aports/lume-launcher-data/files/usr/share/lume/i18n"), lang);
    go_dock(&mut a, DockItem::Settings);
    press(&mut a, Action::A);
    while a.set_rows()[a.settings_focus] != SetRow::Card {
        press(&mut a, Action::Down);
    }
    a
}

/// The panel's pill holds the line `text`.
fn pill_on(a: &App<FakeSystem>, cv: &FakeCanvas, text: &str) -> bool {
    let Some(pill) = cv.fills.iter().find(|(r, col)| *col == a.theme.color("sel_bg") && r.x > 280).map(|(r, _)| *r) else { return false };
    cv.texts.iter().any(|(t, r)| t == text && r.y >= pill.y && r.bottom() <= pill.bottom())
}

#[test]
fn card2_line_only_with_a_card_in_slot_2() {
    // launcher-adjustments 20.1/20.2: the last line of the Card panel, with the card's size
    let c = card("card2-line", 3, false);
    let mut a = open_card(&c, Some(58_400_000_000));
    assert!(!draw_texts(&mut a).has_text("Install on card 2"));
    assert_eq!(a.panel_rows(SetRow::Card).len(), 1);
    let mut a = open_card2(&c, "en", None);
    assert_eq!(a.panel_rows(SetRow::Card).len(), 3, "Optimize now, Format card 2 and Install on card 2");
    let cv = draw_texts(&mut a);
    assert!(cv.has_text("Install on card 2") && cv.has_text("31.9 GB"));
    let y = |cv: &FakeCanvas, s: &str| cv.texts.iter().find(|(t, r)| t == s && r.x > 280).map(|(_, r)| r.y).unwrap_or_else(|| panic!("{s}"));
    assert!(y(&cv, "Optimize now") < y(&cv, "Install on card 2"));
    assert!(!all_texts(&cv).contains("Erases everything"), "its note only with the focus on it");
    // the focus on it: its note at the foot, the hint to select it
    press(&mut a, Action::A);
    press(&mut a, Action::Down);
    press(&mut a, Action::Down);
    let cv = draw_texts(&mut a);
    assert!(pill_on(&a, &cv, "Install on card 2"), "{}", all_texts(&cv));
    assert!(all_texts(&cv).contains("Erases everything on card 2"), "{}", all_texts(&cv));
    assert!(cv.has_text("Navigate") && cv.has_text("Select"));
    // with the expansion offered too, it is the fourth action
    let mut a = open_card2(&c, "en", Some(3_700_000_000));
    answer_plan(&mut a, "all 3700000000\n");
    assert_eq!(a.panel_rows(SetRow::Card).len(), 4);
    press(&mut a, Action::A);
    press(&mut a, Action::Down);
    let cv = draw_texts(&mut a);
    assert!(pill_on(&a, &cv, "Expand to the end of the card"));
    press(&mut a, Action::Down);
    let cv = draw_texts(&mut a);
    assert!(pill_on(&a, &cv, "Format card 2"));
    press(&mut a, Action::Down);
    let cv = draw_texts(&mut a);
    assert!(pill_on(&a, &cv, "Install on card 2"));
    assert!(all_texts(&cv).contains("Erases everything") && !all_texts(&cv).contains("The games start using this space"), "its note in the place of the expansion's");
}

#[test]
fn card2_confirms_then_asks_the_service_without_a_restart() {
    let c = card("card2-ask", 3, false);
    let mut a = open_card2(&c, "en", None);
    card_state(&a.card_run, "card2 fail write\n"); // an earlier run
    card_requests(&a.card_run);
    press(&mut a, Action::A);
    press(&mut a, Action::Down);
    press(&mut a, Action::Down);
    press(&mut a, Action::A);
    let cv = draw_texts(&mut a);
    assert!(cv.has_text("Format and install") && cv.has_text("Cancel"));
    assert!(all_texts(&cv).contains("Everything on card 2 (31.9 GB) will be erased."), "{}", all_texts(&cv));
    // the affirmative on top, Cancel below with the focus
    let y = |s: &str| cv.texts.iter().find(|(t, _)| t == s).map(|(_, r)| r.y).unwrap();
    assert!(y("Format and install") < y("Cancel"));
    assert!(pill_on(&a, &cv, "Cancel") || cv.fills.iter().any(|(r, col)| *col == a.theme.color("sel_bg") && r.y <= y("Cancel") && r.bottom() >= y("Cancel")));
    // Cancel: back on the panel, nothing asked
    press(&mut a, Action::A);
    assert!(!card_requests(&a.card_run).contains("build-card2") && a.exit.is_none());
    assert!(draw_texts(&mut a).has_text("Install on card 2"));
    // B closes it as well
    press(&mut a, Action::A);
    press(&mut a, Action::B);
    assert!(!card_requests(&a.card_run).contains("build-card2"));
    // Up, A: the request to lume-card, one line of its FIFO; no restart, the old result goes from
    // the panel (the service replaces it in its state with "running" at once)
    press(&mut a, Action::A);
    press(&mut a, Action::Up);
    press(&mut a, Action::A);
    assert_eq!(card_requests(&a.card_run), "build-card2\n", "the request");
    assert_eq!(a.exit, None);
    assert!(!draw_texts(&mut a).has_text("Could not write to card 2"));
}

#[test]
fn card2_runs_as_a_long_task_then_shows_its_result() {
    let c = card("card2-run", 3, false);
    let mut a = open_card2(&c, "en", None);
    a.clock_cs = Some(1000);
    press(&mut a, Action::A);
    press(&mut a, Action::Down);
    press(&mut a, Action::Down);
    // the service's steps cover the launcher (the task card2 of lume-card)
    let p = Progress::steps(2, 4, "ld_c2").with_title("ld_tcard2");
    assert!(a.handle(Ev::LongTask(Some(("card2".into(), p)))));
    let cv = draw_texts(&mut a);
    assert!(cv.has_text("Installing on card 2") && cv.has_text("Copying the system") && cv.has_text("2/4"), "{:?}", cv.texts);
    assert!(!a.handle(Ev::Input(Action::B, false)), "no input while it runs");
    // it failed: the screen goes at once, the panel reads the result
    card_state(&a.card_run, "card2 fail write\n");
    assert!(a.handle(Ev::LongTask(None)));
    let cv = draw_texts(&mut a);
    assert!(cv.has_text("Could not write to card 2") && all_texts(&cv).contains("Nothing changed on the system card."), "{}", all_texts(&cv));
    // done: the bar runs to full, then the panel with the size of the new ROMS
    let p = Progress::steps(4, 4, "ld_c4").with_title("ld_tcard2");
    a.handle(Ev::LongTask(Some(("card2".into(), p.clone()))));
    card_state(&a.card_run, "card2 ok 29700000000\n");
    let mut done = p.clone();
    done.state = lume_core::progress::State::Done;
    a.handle(Ev::LongTask(Some(("card2".into(), done))));
    let mut n = 0;
    while a.long_task.is_some() && n < 100 {
        a.clock_cs = Some(1000 + n * 5);
        draw_texts(&mut a);
        std::thread::sleep(Duration::from_millis(10));
        a.handle(Ev::Tick);
        n += 1;
    }
    assert!(a.long_task.is_none(), "the screen went");
    let cv = draw_texts(&mut a);
    assert!(cv.has_text("29.7 GB for the games") && all_texts(&cv).contains("Card 2 now boots from slot 1 of both consoles."), "{}", all_texts(&cv));
    // every reason of the service has its text; running is no result
    for (status, want) in [
        ("fail small\n", "Card 2 is too small"),
        ("fail mounted\n", "Card 2 is in use"),
        ("fail system\n", "That is the system card"),
        ("fail nocard\n", "Card 2 not found"),
        ("fail verify\n", "The check failed"),
        ("fail notsd\n", "Could not install"),
        ("fail source\n", "The system is incomplete"),
    ] {
        card_state(&c.root.join("cardrun"), &format!("card2 {status}"));
        let mut a = open_card2(&c, "en", None);
        assert!(draw_texts(&mut a).has_text(want), "{status:?}");
    }
    card_state(&c.root.join("cardrun"), "card2 running\n");
    let mut a = open_card2(&c, "en", None);
    let cv = draw_texts(&mut a);
    assert!(!cv.texts.iter().any(|(t, r)| r.x > 280 && (t.contains("for the games") || t.contains("Could not"))));
}

#[test]
fn card2_fits_the_panel_in_every_language() {
    // the fullest panels: an optimization's result and the BOOT check, the unused space with the
    // expansion offered (its last run good or failed), card 2 with a result; with the console's
    // font, nothing clipped, nothing past the panel, the whole note of the focused card 2
    if std::env::var_os("LUME_FONT").is_none() {
        return;
    }
    let c = card("card2-fit", 3, false);
    let m = c.root.join("storage/system/card");
    fs::create_dir_all(&m).unwrap();
    fs::write(m.join("last-trim"), "152\n").unwrap();
    fs::write(m.join("last-check"), "152\n").unwrap();
    fs::write(m.join("last-trim-result"), "ok 1288490188\n").unwrap();
    fs::write(m.join("last-boot-check"), "fail errors left\n").unwrap();
    fs::write(m.join("last-expand"), "160\n").unwrap();
    for expanded in ["ok 3700000000\n", "fail the volume is dirty\n"] {
        fs::write(m.join("last-expand-result"), expanded).unwrap();
        for status in ["", "ok 29700000000\n", "fail write\n"] {
            for lang in ["en", "pt", "es"] {
                if status.is_empty() {
                    let _ = fs::remove_file(c.root.join("cardrun/state"));
                } else {
                    card_state(&c.root.join("cardrun"), &format!("card2 {status}"));
                }
                let mut a = open_card2(&c, lang, Some(3_700_000_000));
                answer_plan(&mut a, "all 3700000000\n");
                press(&mut a, Action::A);
                for _ in 0..3 {
                    press(&mut a, Action::Down);
                }
                let what = format!("{lang} expansion {expanded:?} card2 {status:?}");
                let cv = draw_texts(&mut a);
                assert!(pill_on(&a, &cv, a.texts.get("card2_row")), "{what}");
                assert!(cv.clipped.is_empty(), "{what}: {:?}", cv.clipped);
                let panel = cv.fills.iter().find(|(r, col)| *col == a.theme.color("panel_bg") && r.w > 300).map(|(r, _)| *r).unwrap();
                assert!(cv.texts.iter().filter(|(_, r)| r.x > 280 && r.y > panel.y && r.y < panel.bottom()).all(|(_, r)| r.right() <= panel.right() && r.bottom() <= panel.bottom()), "{what}");
                let key = match status.split(' ').next().unwrap() {
                    "ok" => "card2_ok_note",
                    "fail" => "card2_fail_note",
                    _ => "card2_note",
                };
                let all = cv.texts.iter().filter(|(_, r)| r.x > 280 && r.y < panel.bottom()).map(|(t, _)| t.as_str()).collect::<Vec<_>>().join(" ");
                assert!(all.contains(a.texts.get(key)), "{what}: the whole note in {all:?}");
                // the confirmation fits too
                press(&mut a, Action::A);
                let cv = draw_texts(&mut a);
                assert!(cv.clipped.is_empty() && cv.has_text(a.texts.get("card2_yes")), "{what} confirmation: {:?}", cv.clipped);
            }
        }
    }
}

#[test]
fn display_option_hides_the_battery_percent() {
    let c = card("display", 3, false);
    let mut a = app(&c, FakeSystem { batt: Some((82, false)), ..Default::default() });
    assert!(a.settings.battery_percent, "on by default");
    go_dock(&mut a, DockItem::Settings);
    press(&mut a, Action::A);
    // the item right after Theme, with its option and value in the panel
    let rows = a.set_rows();
    let display = rows.iter().position(|r| *r == SetRow::Display).unwrap();
    assert_eq!(rows[display - 1], SetRow::Theme);
    a.settings_focus = display;
    let mut cv = FakeCanvas::new(640, 480);
    a.draw(&mut cv);
    assert!(cv.has_text("Display") && cv.has_text("Battery percentage") && cv.has_text("On"));
    // ◀▶ turns it off: no percent, the icon stays where it was (the percent is on its left
    // since 2026-12-02), ending 1 em from the right
    let fg = a.theme.color("fg");
    let icon_end = |cv: &FakeCanvas| cv.fills.iter().filter(|(r, col)| *col == fg && r.y < 45 && r.x > 500).map(|(r, _)| r.right()).max().unwrap();
    let with_pct = icon_end(&cv);
    assert!((with_pct - 624).abs() <= 1, "icon ends at {with_pct}");
    press(&mut a, Action::A); // into the panel
    press(&mut a, Action::Right);
    assert!(!a.settings.battery_percent);
    let mut cv = FakeCanvas::new(640, 480);
    a.draw(&mut cv);
    assert!(!cv.has_text("82%") && cv.has_text("Off"));
    assert_eq!(icon_end(&cv), with_pct, "the icon does not move");
    // saved: a new start keeps it off; ◀▶ again turns it back on
    let b = app(&c, FakeSystem { batt: Some((82, false)), ..Default::default() });
    assert!(!b.settings.battery_percent);
    press(&mut a, Action::Left);
    assert!(a.settings.battery_percent);
}

#[test]
fn show_clock_switch_lives_in_display_with_the_never_set_note() {
    // launcher-adjustments 15.6: "Show clock" is the second switch of Display, on from the
    // factory; without the mark of a real time source the panel says the clock waits for it
    let c = card("display-clock", 3, false);
    let mut a = app(&c, FakeSystem::default());
    assert!(a.settings.show_clock, "on by default");
    go_dock(&mut a, DockItem::Settings);
    press(&mut a, Action::A);
    a.settings_focus = a.set_rows().iter().position(|r| *r == SetRow::Display).unwrap();
    let cv = draw_texts(&mut a);
    assert!(cv.has_text("Battery percentage") && cv.has_text("Show clock"));
    assert!(cv.texts.iter().any(|(t, r)| r.x > 280 && t.starts_with("The time has not been set yet")));
    // into the panel, down to the clock: ◀▶ and A switch it, the battery's percent stays
    press(&mut a, Action::A);
    press(&mut a, Action::Down);
    press(&mut a, Action::Right);
    assert!(!a.settings.show_clock && a.settings.battery_percent);
    press(&mut a, Action::A);
    assert!(a.settings.show_clock);
    press(&mut a, Action::Left);
    let saved = app(&c, FakeSystem::default());
    assert!(!saved.settings.show_clock, "saved on the card");
    // with the mark (a real source set the time): the ◀▶ hint instead of the note
    fs::write(c.root.join("storage/system/clock-set"), "manual 1795000000\n").unwrap();
    assert!(a.clock_was_set());
    let cv = draw_texts(&mut a);
    assert!(!cv.texts.iter().any(|(t, _)| t.starts_with("The time has not been set yet")));
    // the list shows no single value for Display (two switches inside)
    press(&mut a, Action::B);
    let cv = draw_texts(&mut a);
    let display = cv.texts.iter().find(|(t, r)| t == "Display" && r.x < 280).map(|(_, r)| r.y).unwrap();
    assert!(!cv.texts.iter().any(|(t, r)| r.x < 280 && r.y == display && (t == "On" || t == "Off")));
}

#[test]
fn network_icons_next_to_the_battery_on_every_screen() {
    let c = card("netbar", 3, false);
    let mut a = app(&c, FakeSystem { batt: Some((82, false)), net: (true, true), ..Default::default() });
    // the icons of the status bar: since 2026-12-02 right of the battery, at the right end
    // (the text-colored marks past the battery's body, which starts 0.35 of the text after
    // the percent and is 35 px wide)
    let marks = |a: &mut App<FakeSystem>| {
        let mut cv = FakeCanvas::new(640, 480);
        a.draw(&mut cv);
        let fg = a.theme.color("fg");
        let pct = cv.texts.iter().find(|(t, _)| t == "82%").map(|(_, r)| *r).unwrap();
        let mut icons: Vec<_> = cv.fills.iter().filter(|(r, col)| *col == fg && r.y < 45 && r.x > pct.right() + 45 && r.h > 10).map(|(r, _)| *r).collect();
        icons.sort_by_key(|r| r.x);
        icons.dedup();
        icons
    };
    let on_dock = marks(&mut a);
    // Wi-Fi then Bluetooth, 0.9 of the 19.2 px text tall, 20:14 and 10:14
    assert_eq!(on_dock.len(), 2, "{on_dock:?}");
    let (wifi, bt) = (on_dock[0], on_dock[1]);
    assert!((wifi.h - 17).abs() <= 1 && (wifi.w - 25).abs() <= 1, "wifi {wifi:?}");
    assert!((bt.h - 17).abs() <= 1 && (bt.w - 12).abs() <= 1, "bt {bt:?}");
    assert!((bt.x - wifi.right() - 10).abs() <= 1, "0.5 of the text between them");
    assert!((bt.right() - 624).abs() <= 1, "the icons end 1 em from the right: {bt:?}");
    // the same rects on a list, over a menu, and in the Settings
    go_dock(&mut a, DockItem::System(0));
    press(&mut a, Action::A);
    assert_eq!(marks(&mut a), on_dock, "list");
    press(&mut a, Action::A);
    assert_eq!(marks(&mut a), on_dock, "menu");
    press(&mut a, Action::B);
    go_back(&mut a);
    go_dock(&mut a, DockItem::Settings);
    press(&mut a, Action::A);
    assert_eq!(marks(&mut a), on_dock, "Settings");
    // a connection that drops takes its icon away (an event only when it changes)
    assert!(a.handle(Ev::Network(true, false)));
    assert!(!a.handle(Ev::Network(true, false)));
    assert_eq!(marks(&mut a).len(), 1);
    assert!(a.handle(Ev::Network(false, false)));
    assert!(marks(&mut a).is_empty());
}

#[test]
fn grid_shows_covers_only_and_the_focused_name_above_the_hints() {
    let c = card("covers-grid", 12, true);
    let mut a = app(&c, FakeSystem::default());
    let mut canvas = FakeCanvas::new(640, 480);
    go_system(&mut a, "snes");
    press(&mut a, Action::A);
    press(&mut a, Action::Right);
    a.draw(&mut canvas);
    // only the focused game has its name written, once, between the tiles and the hints
    let names: Vec<_> = canvas.texts.iter().filter(|(t, _)| t.starts_with("Game ")).collect();
    assert_eq!(names.len(), 1, "{names:?}");
    assert_eq!(names[0].0, "Game 0001");
    let hint = canvas.texts.iter().find(|(t, _)| t == "Select").unwrap();
    // (the counter's 23 px line sits between the name and the hints since 2.3)
    assert!(names[0].1.y < hint.1.y && hint.1.y - names[0].1.y < 64, "{:?} {:?}", names[0].1, hint.1);
    assert!(canvas.has_text("2 / 12"));
    // a tile is a box: portrait, at least as tall as wide
    let tiles: Vec<_> = canvas.fills.iter().filter(|(r, col)| r.y > 40 && r.w > 100 && *col == a.theme.color("tile_bg")).collect();
    assert!(!tiles.is_empty() && tiles.iter().all(|(r, _)| r.h >= r.w), "{tiles:?}");
}

#[test]
fn default_theme_comes_from_the_image_and_cycles() {
    let c = card("theme", 3, false);
    let mut a = app(&c, FakeSystem::default());
    // nothing chosen: the default of themes/base.toml
    assert_eq!(a.settings.theme, "");
    assert_eq!(a.theme.id, "lume");
    assert_eq!(a.set_row_texts(SetRow::Theme).1, "‹Lume ›");
    go_dock(&mut a, DockItem::Settings);
    press(&mut a, Action::A);
    a.settings_focus = a.set_rows().iter().position(|r| *r == SetRow::Theme).unwrap();
    press(&mut a, Action::Right); // into the panel, on the chosen theme
    assert_eq!(a.settings.theme, "", "entering changes nothing");
    press(&mut a, Action::Right);
    assert_eq!(a.settings.theme, "lume-marcas");
    assert_eq!(a.set_row_texts(SetRow::Theme).1, "‹Lume Brands ›");
    press(&mut a, Action::Right);
    assert_eq!(a.settings.theme, "material-dark");
    assert_eq!(a.theme.id, "material-dark");
    assert_eq!(a.set_row_texts(SetRow::Theme).1, "‹Dark ›");
    // the choice is saved and read back
    let b = app(&c, FakeSystem::default());
    assert_eq!(b.theme.id, "material-dark");
}

#[test]
fn search_screen_types_erases_and_closes() {
    let c = card("search", 3, false);
    let mut a = app(&c, FakeSystem::default());
    let mut canvas = FakeCanvas::new(640, 480);
    go_dock(&mut a, DockItem::System(0));
    press(&mut a, Action::A);
    press(&mut a, Action::X);
    assert!(a.overlay_open());
    // opens on Q; Z is two rows down; the D-pad stops at the edges
    press(&mut a, Action::Left);
    press(&mut a, Action::Down);
    press(&mut a, Action::Down);
    press(&mut a, Action::A);
    assert_eq!(a.grid.as_ref().unwrap().filter, "Z");
    assert_eq!(a.grid.as_ref().unwrap().items.len(), 1);
    // the screen shows the typed text, the live count and its own hints
    a.draw(&mut canvas);
    assert!(canvas.has_text("Z"));
    assert!(canvas.has_text("1 game"), "one result: singular");
    assert!(!canvas.has_text("1 games"));
    assert!(canvas.has_text("OK"));
    assert!(!canvas.has_text("Search"), "the grid hints are not drawn under the search");
    // last row: space, backspace, clear, OK
    press(&mut a, Action::Down);
    press(&mut a, Action::Down);
    press(&mut a, Action::Right);
    press(&mut a, Action::A);
    assert_eq!(a.grid.as_ref().unwrap().filter, "");
    assert_eq!(a.grid.as_ref().unwrap().items.len(), 3);
    // the text stops at 24 characters
    press(&mut a, Action::Up);
    for _ in 0..30 {
        press(&mut a, Action::A);
    }
    assert_eq!(a.grid.as_ref().unwrap().filter.chars().count(), 24);
    for _ in 0..24 {
        press(&mut a, Action::Down);
        press(&mut a, Action::A); // backspace (the column stays on it)
        press(&mut a, Action::Up);
    }
    assert_eq!(a.grid.as_ref().unwrap().filter, "");
    // type "S", then B closes the search and keeps the filter, from the first game
    press(&mut a, Action::Up);
    press(&mut a, Action::A);
    assert_eq!(a.grid.as_ref().unwrap().filter, "S");
    press(&mut a, Action::B);
    assert!(!a.overlay_open());
    assert_eq!(a.screen, Screen::Grid);
    let g = a.grid.as_ref().unwrap();
    assert_eq!((g.items.len(), g.focus), (2, 0));
    // then B in the grid clears the filter before leaving the list
    press(&mut a, Action::B);
    assert_eq!(a.grid.as_ref().unwrap().items.len(), 3);
}

/// From a list: the focused game's menu, then its Settings (Start game, Save states,
/// Settings, Favorites).
fn open_game_settings(a: &mut App<FakeSystem>) {
    press(a, Action::A);
    press(a, Action::Down);
    press(a, Action::Down);
    press(a, Action::A);
}

fn go_back(a: &mut App<FakeSystem>) {
    while a.screen != Screen::Dock {
        press(a, Action::B);
    }
}

#[test]
fn launch_and_come_back_to_the_same_game() {
    let c = card("launch", 40, false);
    let mut a = app(&c, FakeSystem::default());
    go_system(&mut a, "snes");
    press(&mut a, Action::A);
    for _ in 0..9 {
        press(&mut a, Action::Down);
    }
    let name = a.focused_name().unwrap();
    press(&mut a, Action::A); // game menu
    assert!(a.overlay_open());
    press(&mut a, Action::A); // Start
    assert_eq!(a.exit, Some(Exit::Launch));
    let launch = fs::read_to_string(c.root.join("run/launch")).unwrap();
    assert!(launch.contains("system=snes\nrunner=retroarch\ncore=snes9x2005_plus_lume\n"), "{launch}");
    assert!(launch.contains(&format!("arg={}/storage/roms/snes/{name}.sfc\n", c.root.display())));
    a.current_state().save(&a.runtime).unwrap();
    // lume-run runs the game, then opens the interface again
    let b = app(&c, FakeSystem::default());
    assert_eq!(b.screen, Screen::Grid);
    assert_eq!(b.focused_name(), Some(name));
}

#[test]
fn native_runner_has_no_aspect_or_smoothing() {
    let c = card("native", 3, false);
    let mut a = app(&c, FakeSystem::default());
    let mut canvas = FakeCanvas::new(640, 480);
    go_system(&mut a, "ports"); // ports
    press(&mut a, Action::A);
    open_game_settings(&mut a);
    a.draw(&mut canvas);
    assert!(canvas.has_text("Emulator"));
    assert!(!canvas.has_text("Aspect") && !canvas.has_text("Smoothing") && !canvas.has_text("Shader"));
    // a RetroArch game shows both, and no Shader until the image has one (P-68)
    go_back(&mut a);
    go_dock(&mut a, DockItem::System(0));
    press(&mut a, Action::A);
    open_game_settings(&mut a);
    a.draw(&mut canvas);
    assert!(canvas.has_text("Aspect") && canvas.has_text("Smoothing") && !canvas.has_text("Shader"));
}

/// picture-smoothing: the row cycles as Aspect does, in the console options and in the game's
/// own, and the game is opened with the effective value.
#[test]
fn smoothing_row_in_both_sheets() {
    let c = card("smooth", 3, false);
    let mut a = app(&c, FakeSystem::default());
    let system = c.root.join("storage/system/lume/systems/snes.toml");
    let games = c.root.join("storage/system/lume/games/snes.toml");
    let saved = |p: &Path| fs::read_to_string(p).unwrap_or_default();
    go_system(&mut a, "snes");
    press(&mut a, Action::A);
    press(&mut a, Action::Y); // console options
    press(&mut a, Action::Down);
    press(&mut a, Action::Down);
    // the catalog's value, plainly; then Off, Soft and "Default" again
    assert!(draw_texts(&mut a).has_text("‹ Off ›"));
    for (file, shown) in [("off", "‹ Off ›"), ("soft", "‹ Soft ›")] {
        press(&mut a, Action::Right);
        assert_eq!(saved(&system), format!("smooth = \"{file}\"\n"));
        assert!(draw_texts(&mut a).has_text(shown), "{file}");
    }
    press(&mut a, Action::A); // A steps too
    assert!(!system.exists());
    press(&mut a, Action::Left); // Soft for the whole console
    press(&mut a, Action::B);

    // the game follows its console, then has its own choice
    open_game_settings(&mut a);
    press(&mut a, Action::Down);
    press(&mut a, Action::Down);
    assert!(draw_texts(&mut a).has_text("‹ Default (Soft) ›"));
    // the value it would have anyway is "Default" itself: the only step is Off
    press(&mut a, Action::Right);
    assert!(saved(&games).contains("smooth = \"off\""), "{}", saved(&games));
    assert!(draw_texts(&mut a).has_text("‹ Off ›"));
    press(&mut a, Action::Right);
    assert!(!games.exists());
    assert!(draw_texts(&mut a).has_text("‹ Default (Soft) ›"));
    press(&mut a, Action::Left); // Off
    press(&mut a, Action::B);
    press(&mut a, Action::B);
    press(&mut a, Action::A);
    press(&mut a, Action::A); // Start
    let launch = fs::read_to_string(c.root.join("run/launch")).unwrap();
    assert!(launch.contains("arg=video_smooth=false\n") && !launch.contains("--set-shader"), "{launch}");
}

/// The Tamagotchi (the user, 2026-12-28): the monochrome models start with sharp dots, the
/// colour ones smoothed; the size of the ROM tells them apart.
#[test]
fn tamagotchi_is_smoothed_only_in_colour() {
    let c = card("tama-smooth", 3, false);
    let roms = c.root.join("storage/roms/tamagotchi");
    fs::create_dir_all(&roms).unwrap();
    fs::write(roms.join("a.bin"), vec![0u8; 12_288]).unwrap();
    fs::File::create(roms.join("b.bin")).unwrap().set_len(16 << 20).unwrap();
    common::index(&c.root, &c.catalog);
    let mut a = app(&c, FakeSystem::default());
    go_system(&mut a, "tamagotchi");
    press(&mut a, Action::A);
    for shown in ["Default (Off)", "Default (Soft)"] {
        open_game_settings(&mut a);
        press(&mut a, Action::Down);
        press(&mut a, Action::Down);
        let cv = draw_texts(&mut a);
        assert!(cv.has_text(&format!("‹ {shown} ›")), "{:?}", cv.texts);
        press(&mut a, Action::B);
        press(&mut a, Action::B);
        press(&mut a, Action::Right);
    }
}

/// The texts of the row in the three languages, in both sheets, at the three screen shapes.
#[test]
fn smoothing_row_in_three_languages() {
    let texts = |lang: &str| lume_ui::i18n::Texts::load(&repo().join("aports/lume-launcher-data/files/usr/share/lume/i18n"), lang);
    let mut roboto = lume_ui::font::Font::bundled();
    for (w, h) in [(640, 480), (854, 480), (720, 720)] {
        let mut c = card(&format!("smooth-lang-{w}x{h}"), 1, false);
        // a default to show; the widest value, Off, is measured below with the real font (the test
        // canvas counts every letter as wide)
        c.catalog.systems.iter_mut().find(|s| s.id == "snes").unwrap().smooth = lume_core::catalog::Smooth::Soft;
        let mut a = app(&c, FakeSystem::default());
        go_system(&mut a, "snes");
        press(&mut a, Action::A);
        for game in [false, true] {
            if game {
                open_game_settings(&mut a);
            } else {
                press(&mut a, Action::Y);
            }
            press(&mut a, Action::Down);
            press(&mut a, Action::Down);
            for (lang, label, default, off, soft) in [
                ("en", "Smoothing", "Default", "Off", "Soft"),
                ("pt", "Suavizar", "Padrão", "Desligado", "Suave"),
                ("es", "Suavizado", "Predet.", "Desactivado", "Suave"),
            ] {
                let tx = texts(lang);
                assert_eq!(
                    [tx.get("smooth"), tx.get("smooth_off"), tx.get("smooth_soft")],
                    [label, off, soft],
                    "{lang}"
                );
                a.settings.language = lang.into();
                a.texts = tx;
                let mut cv = FakeCanvas::new(w, h);
                a.draw(&mut cv);
                let value = if game { format!("‹ {default} ({soft}) ›") } else { format!("‹ {soft} ›") };
                assert!(cv.has_text(label) && cv.has_text(&value), "{lang} {w}x{h}: {:?}", cv.texts);
                assert!(!cv.clipped.iter().any(|t| t == label || *t == value), "cut in {lang} {w}x{h}: {:?}", cv.clipped);
                if let (Some(f), true) = (roboto.as_mut(), (w, h) == (640, 480)) {
                    // the widest value of the row beside the label, 340 px of the 372.8
                    let widest = format!("‹ {default} ({off}) ›");
                    let used = f.width(label, 20.0) + f.width(&widest, 17.0);
                    assert!(used < 340, "{lang}: {used}");
                }
            }
            a.settings.language = "en".into();
            a.texts = texts("en");
            if !game {
                press(&mut a, Action::B); // the grid
            }
        }
    }
}

#[test]
fn console_default_then_game_exception() {
    let mut c = card("options", 3, false);
    // the image offers one core per system outside the arcade (2026-12-21), and the card has
    // no arcade game: the NES gets a second core here, only to exercise the choice
    c.catalog.systems.iter_mut().find(|s| s.id == "nes").unwrap().alt_cores = vec!["nestopia".into()];
    let mut a = app(&c, FakeSystem::default());
    go_dock(&mut a, DockItem::System(0)); // nes: fceumm, nestopia
    press(&mut a, Action::A);
    press(&mut a, Action::Y); // console options: Emulator first
    press(&mut a, Action::Right); // Default -> fceumm
    press(&mut a, Action::Right); // -> nestopia
    press(&mut a, Action::B);
    let sys = fs::read_to_string(c.root.join("storage/system/lume/systems/nes.toml")).unwrap();
    assert!(sys.contains("nestopia"), "{sys}");
    // one game back on fceumm: an exception with a badge
    open_game_settings(&mut a); // Emulator first
    press(&mut a, Action::Right); // Default -> fceumm (differs from the console)
    let games = fs::read_to_string(c.root.join("storage/system/lume/games/nes.toml")).unwrap();
    assert!(games.contains("fceumm"), "{games}");
    let g = a.grid.as_ref().unwrap().items[0];
    assert!(a.has_badge(g));
    press(&mut a, Action::Left); // back to Default: the exception goes away
    assert!(!a.has_badge(g));
    assert!(!c.root.join("storage/system/lume/games/nes.toml").exists());
}

/// launcher-adjustments 29: an arcade game that the default core does not list opens in the first
/// core of the catalog that lists it; nothing is written, and the choice of the player wins.
#[test]
fn an_arcade_game_the_default_core_does_not_list_gets_one_that_does() {
    let c = card("arcade-pick", 1, false);
    let roms = c.root.join("storage/roms/arcade");
    fs::create_dir_all(&roms).unwrap();
    for g in ["both", "newer", "nobody"] {
        fs::write(roms.join(format!("{g}.zip")), g).unwrap();
    }
    common::index(&c.root, &c.catalog);
    // the data of the image with a table of the test
    let repo_share = common::paths(&c.root).share;
    let share = c.root.join("share");
    fs::create_dir_all(&share).unwrap();
    for e in fs::read_dir(&repo_share).unwrap().flatten() {
        std::os::unix::fs::symlink(e.path(), share.join(e.file_name())).unwrap();
    }
    let table = share.join(lume_core::romsets::FILE);
    let _ = fs::remove_file(&table);
    fs::write(&table, "# test\nboth\tan\nnewer\tn\n").unwrap();
    let start = || {
        let paths = lume_ui::app::Paths { share: share.clone(), ..common::paths(&c.root) };
        App::new(paths, c.catalog.clone(), c.runners.clone(), "aarch64", FakeSystem::default())
    };
    // the launcher leaves when a game opens: one for each game
    let core = |game: &str| {
        let mut a = start();
        go_game(&mut a, "arcade", game);
        press(&mut a, Action::A);
        press(&mut a, Action::A); // Start game
        assert!(a.exit.is_some());
        fs::read_to_string(c.root.join("run/launch")).unwrap()
    };
    assert!(core("both.zip").contains("fbalpha2012_lume"));
    assert!(core("nobody.zip").contains("fbalpha2012_lume"));
    assert!(core("newer.zip").contains("fbneo_pgo_lume"));
    // the menu shows the core that opens, as the default
    let mut a = start();
    go_game(&mut a, "arcade", "newer.zip");
    open_game_settings(&mut a);
    let shown = draw_texts(&mut a);
    assert!(shown.texts.iter().any(|(t, _)| t.contains("Default (fbneo_pgo_lume)")), "{:?}", shown.texts);
    // nothing was written as if the player had chosen it
    assert!(!c.root.join("storage/system/lume/games/arcade.toml").exists());
    // the choice of the player for the whole folder wins over the table
    fs::create_dir_all(c.root.join("storage/system/lume/systems")).unwrap();
    fs::write(c.root.join("storage/system/lume/systems/arcade.toml"), "[emulator]\nrunner = \"retroarch\"\ncore = \"mame2003_plus\"\n").unwrap();
    assert!(core("newer.zip").contains("mame2003_plus"));
}

/// emulator-code-tuning 8.8: a game of a board that the default core runs too slowly opens in the
/// core that runs it well, when the archive has its files; the choice of the player wins both ways.
#[test]
fn an_arcade_board_opens_in_the_core_that_runs_it_well() {
    let c = card("arcade-board", 1, false);
    let (name, crcs) = common::board_game(&c.root);
    let file = format!("{name}.zip");
    let roms = c.root.join("storage/roms/arcade");
    fs::create_dir_all(&roms).unwrap();
    fs::write(roms.join(&file), lume_core::zipnames::fake_crcs(&crcs)).unwrap();
    common::index(&c.root, &c.catalog);
    let opens = |core: &str| {
        let mut a = app(&c, FakeSystem::default());
        go_game(&mut a, "arcade", &file);
        press(&mut a, Action::A);
        press(&mut a, Action::A); // Start game
        assert!(a.exit.is_some());
        let launch = fs::read_to_string(c.root.join("run/launch")).unwrap();
        assert!(launch.lines().any(|l| l == format!("core={core}")), "{core}: {launch}");
    };
    opens("mame2003_plus_pgo_lume");
    let mut a = app(&c, FakeSystem::default());
    go_game(&mut a, "arcade", &file);
    open_game_settings(&mut a);
    let shown = draw_texts(&mut a);
    assert!(shown.texts.iter().any(|(t, _)| t.contains("Default (mame2003_plus_pgo_lume)")), "{:?}", shown.texts);
    // the player goes back to the core of the system in the menu, and it stays
    let games = c.root.join("storage/system/lume/games/arcade.toml");
    assert!(!games.exists(), "nothing written as if the player had chosen it");
    for _ in 0..8 {
        if fs::read_to_string(&games).unwrap_or_default().contains("\"fbalpha2012_lume\"") {
            break;
        }
        press(&mut a, Action::Right);
    }
    opens("fbalpha2012_lume");
    // the choice of MAME for the game, with an archive of another version: it wins all the same
    fs::write(roms.join(&file), lume_core::zipnames::fake_crcs(&crcs[1..])).unwrap();
    fs::write(&games, format!("[\"{file}\".emulator]\nrunner = \"retroarch\"\ncore = \"mame2003_plus_pgo_lume\"\n")).unwrap();
    opens("mame2003_plus_pgo_lume");
    // without a choice that archive, and one that cannot be read, stay on the core of the system
    fs::remove_file(&games).unwrap();
    opens("fbalpha2012_lume");
    fs::write(roms.join(&file), "not an archive").unwrap();
    opens("fbalpha2012_lume");
    // the choice for the whole folder wins over the board
    fs::write(roms.join(&file), lume_core::zipnames::fake_crcs(&crcs)).unwrap();
    fs::create_dir_all(c.root.join("storage/system/lume/systems")).unwrap();
    fs::write(c.root.join("storage/system/lume/systems/arcade.toml"), "[emulator]\nrunner = \"retroarch\"\ncore = \"fbneo_pgo_lume\"\n").unwrap();
    opens("fbneo_pgo_lume");
}

/// emulator-code-tuning 7.7: a cartridge that declares a chip opens in the core that runs it well, on
/// the console where that was measured. The player's choice wins, and no state of the old core is
/// written over.
#[test]
fn a_cartridge_with_a_chip_opens_in_the_core_that_runs_it_well() {
    let c = card("cart-chip", 1, false);
    let roms = c.root.join("storage/roms/megadrive");
    fs::create_dir_all(&roms).unwrap();
    fs::write(roms.join("chip.md"), lume_core::cartchip::fake_svp()).unwrap();
    fs::write(roms.join("chip.zip"), lume_core::zipnames::one("chip.md", &lume_core::cartchip::fake_svp(), true)).unwrap();
    fs::write(roms.join("plain.md"), vec![0u8; 0x4000]).unwrap();
    common::index(&c.root, &c.catalog);
    let opens = |arch: &str, game: &str| {
        let mut a = App::new(common::paths(&c.root), c.catalog.clone(), c.runners.clone(), arch, FakeSystem::default());
        go_game(&mut a, "megadrive", game);
        press(&mut a, Action::A);
        press(&mut a, Action::A); // Start game
        assert!(a.exit.is_some());
        let launch = fs::read_to_string(c.root.join("run/launch")).unwrap();
        let of = |k: &str| launch.lines().find_map(|l| l.strip_prefix(k)).map(str::to_string);
        (of("core=").unwrap(), of("arg=state_slot=").unwrap())
    };
    let got = |core: &str, slot: &str| (core.to_string(), slot.to_string());
    let (pico, gpgx) = ("picodrive_lume", "genesis_plus_gx_lume");
    for game in ["chip.md", "chip.zip"] {
        assert_eq!(opens("aarch64", game), got(pico, "0"));
        assert_eq!(opens("armv7", game), got(gpgx, "0"));
    }
    assert_eq!(opens("aarch64", "plain.md"), got(gpgx, "0"));
    // the states of the core of before: a new one goes past them, then to the slot of this core
    let states = c.root.join("storage/states/megadrive");
    fs::create_dir_all(&states).unwrap();
    let lume = c.root.join("storage/system/lume");
    for f in ["chip.state", "chip.state1"] {
        fs::write(states.join(f), "old").unwrap();
    }
    lume_core::states::record(&lume, "megadrive", "chip.md", gpgx, &["0", "1"]).unwrap();
    assert_eq!(opens("aarch64", "chip.md"), got(pico, "2"));
    assert_eq!(opens("armv7", "chip.md"), got(gpgx, "0"));
    fs::write(states.join("chip.state2"), "new").unwrap();
    fs::write(states.join("chip.state3"), "new").unwrap();
    lume_core::states::record(&lume, "megadrive", "chip.md", pico, &["2", "3"]).unwrap();
    assert_eq!(opens("aarch64", "chip.md"), got(pico, "2"));
    // the player's choice, and back to the slots of that core
    let games = lume.join("games");
    fs::create_dir_all(&games).unwrap();
    fs::write(games.join("megadrive.toml"), format!("[\"chip.md\".emulator]\nrunner = \"retroarch\"\ncore = \"{gpgx}\"\n")).unwrap();
    assert_eq!(opens("aarch64", "chip.md"), got(gpgx, "0"));
    for f in ["chip.state", "chip.state1"] {
        assert_eq!(fs::read_to_string(states.join(f)).unwrap(), "old");
    }
}

#[test]
fn favorites_and_recents() {
    let c = card("favs", 12, false);
    let mut a = app(&c, FakeSystem::default());
    assert_eq!(a.lib.favorites().len(), 1); // Game 0007 from the gamelist
    go_dock(&mut a, DockItem::System(0));
    press(&mut a, Action::A);
    press(&mut a, Action::A);
    // Start game, Save states, Settings, Favorites
    for _ in 0..3 {
        press(&mut a, Action::Down);
    }
    press(&mut a, Action::A);
    assert_eq!(a.lib.favorites().len(), 2);
    // recents: lume-run touches after each game, newest first
    let ctx = lume_index::Ctx { storage: c.root.join("storage"), catalog: c.catalog.clone(), tile: lume_index::DEFAULT_TILE };
    lume_index::touch(&ctx, "snes", "Game 0003.sfc", 1000).unwrap();
    lume_index::touch(&ctx, "nes", "Zelda.nes", 2000).unwrap();
    a.handle(Ev::Reload);
    let rec: Vec<String> = a.lib.recents(10).iter().map(|r| a.lib.name(*r).to_string()).collect();
    assert_eq!(rec, ["Zelda", "Game 0003"]);
}

#[test]
fn retroarch_language_follows_the_launcher_at_start() {
    // launcher-adjustments 9.1: the launcher in pt and a factory-restored RetroArch config ("0")
    let c = card("ra-lang", 1, false);
    let settings = c.root.join("storage/system/lume/settings.toml");
    fs::create_dir_all(settings.parent().unwrap()).unwrap();
    fs::write(&settings, "language = \"pt\"\n").unwrap();
    let ra = c.root.join("home/.config/retroarch/retroarch.cfg");
    fs::create_dir_all(ra.parent().unwrap()).unwrap();
    fs::write(&ra, "video_driver = \"gl\"\nuser_language = \"0\"\n").unwrap();
    let a = app(&c, FakeSystem::default());
    a.reconcile_language();
    assert_eq!(fs::read_to_string(&ra).unwrap(), "video_driver = \"gl\"\nuser_language = \"7\"\n");
    // already equal: the file is not written again
    let before = fs::metadata(&ra).unwrap().modified().unwrap();
    std::thread::sleep(Duration::from_millis(20));
    app(&c, FakeSystem::default()).reconcile_language();
    assert_eq!(fs::metadata(&ra).unwrap().modified().unwrap(), before);
    // no RetroArch config yet: none is created (the frontend makes it from the factory copy)
    fs::remove_file(&ra).unwrap();
    app(&c, FakeSystem::default()).reconcile_language();
    assert!(!ra.exists());
}

#[test]
fn settings_adapters_and_language() {
    let c = card("settings", 3, false);
    let mut a = app(&c, FakeSystem { vol: 50, bri: 80, ..Default::default() });
    // Wi-Fi and Bluetooth only with their adapter (6.5)
    assert!(!a.set_rows().contains(&SetRow::Wifi) && !a.set_rows().contains(&SetRow::Bluetooth));
    let b = app(&c, FakeSystem { wifi: true, bluetooth: true, ..Default::default() });
    assert_eq!(&b.set_rows()[..2], [SetRow::Wifi, SetRow::Bluetooth]);

    go_dock(&mut a, DockItem::Settings);
    press(&mut a, Action::A);
    assert_eq!(a.screen, Screen::Settings);
    // no adapter: the first item is Language (6.5)
    assert_eq!(a.set_rows()[a.settings_focus], SetRow::Language);
    // Language: ▶ enters the panel, then en -> pt -> es; RetroArch gets user_language 3
    press(&mut a, Action::Right);
    press(&mut a, Action::Right);
    press(&mut a, Action::Right);
    assert_eq!(a.settings.language, "es");
    let ra = fs::read_to_string(c.root.join("home/.config/retroarch/retroarch.cfg")).unwrap();
    assert_eq!(ra, "user_language = \"3\"\n");
    press(&mut a, Action::B);
    // no text of the Settings is cut at 640x480 in Spanish (every row, System panel too)
    let mut canvas = FakeCanvas::new(640, 480);
    for _ in 0..a.set_rows().len() {
        a.draw(&mut canvas);
        assert!(canvas.clipped.is_empty(), "cut in Spanish: {:?}", canvas.clipped);
        press(&mut a, Action::Down);
    }
    // the System panel reads only while it is focused
    a.settings_focus = a.set_rows().iter().position(|r| *r == SetRow::System).unwrap();
    press(&mut a, Action::Up);
    press(&mut a, Action::Down);
    let reads = a.sys.info_reads.get();
    assert!(reads >= 1 && a.wait().is_some());
    press(&mut a, Action::Down);
    assert_eq!(a.wait(), None);
    a.handle(Ev::Tick);
    assert_eq!(a.sys.info_reads.get(), reads);
    // Volume in steps of 5
    a.settings_focus = a.set_rows().iter().position(|r| *r == SetRow::Volume).unwrap();
    press(&mut a, Action::Right);
    press(&mut a, Action::Left);
    assert_eq!(a.sys.vol, 45);
    press(&mut a, Action::B);
    assert_eq!(a.exit, None);
}

#[test]
fn settings_list_ignores_left() {
    let c = card("confirm-nav", 3, false);
    let mut a = app(&c, FakeSystem::default());
    go_dock(&mut a, DockItem::Settings);
    press(&mut a, Action::A);
    // in the list, Left does not change the item or enter the panel
    let f = a.settings_focus;
    press(&mut a, Action::Left);
    assert_eq!(a.settings_focus, f);
}

#[test]
fn settings_list_wraps_and_the_panel_takes_half_the_screen() {
    let c = card("setwrap", 3, false);
    let mut a = app(&c, FakeSystem { vol: 50, bri: 80, ..Default::default() });
    go_dock(&mut a, DockItem::Settings);
    press(&mut a, Action::A);
    let n = a.set_rows().len();
    assert!(!a.set_rows().iter().any(|r| format!("{r:?}") == "Lite"), "no lite mode");
    // up on the first item goes to the last; down on the last to the first
    press(&mut a, Action::Up);
    assert_eq!(a.settings_focus, n - 1);
    press(&mut a, Action::Down);
    assert_eq!(a.settings_focus, 0);
    // the panel on the right is a little more than half the screen
    let mut canvas = FakeCanvas::new(640, 480);
    a.draw(&mut canvas);
    let panel = canvas.fills.iter().filter(|(r, col)| *col == a.theme.color("panel_bg") && r.h > 200).map(|(r, _)| *r).next().unwrap();
    assert!(panel.w > 320 && panel.w < 400 && panel.right() >= 600, "{panel:?}");
    // the list keeps to the left of it
    let lang = canvas.texts.iter().find(|(t, r)| t == "Language" && r.x < 100).unwrap().1;
    assert!(lang.right() < panel.x, "{lang:?}");
}

#[test]
fn game_menu_start_states_settings_favorite() {
    let c = card("gamemenu", 3, false);
    let mut a = app(&c, FakeSystem::default());
    go_dock(&mut a, DockItem::System(0));
    press(&mut a, Action::A);
    press(&mut a, Action::A);
    let mut canvas = FakeCanvas::new(640, 480);
    a.draw(&mut canvas);
    for t in ["Start game", "Save states", "Settings", "Add to favorites"] {
        assert!(canvas.has_text(t), "{t}");
    }
    assert!(!canvas.has_text("Emulator"), "the core is in Settings now");
    // Settings opens core, aspect and smoothing; B goes back to the game menu
    press(&mut a, Action::Down);
    press(&mut a, Action::Down);
    press(&mut a, Action::A);
    a.draw(&mut canvas);
    assert!(canvas.has_text("Emulator") && canvas.has_text("Aspect") && canvas.has_text("Smoothing"));
    press(&mut a, Action::B);
    assert!(a.overlay_open());
    a.draw(&mut canvas);
    assert!(canvas.has_text("Start game"));
    // the menu wraps too: up from Start game is Favorites
    press(&mut a, Action::B);
    press(&mut a, Action::A);
    press(&mut a, Action::Up);
    press(&mut a, Action::A);
    assert_eq!(a.lib.favorites().len(), 1);
}

// ---- the save state list (launcher-adjustments 12.2) ----

/// The states folder and file stem of the first NES game of the grid (its name is never
/// written in the tests), with `files` made in it ("<stem><suffix>"; a ".png" suffix is a
/// picture); the dock is left on NES.
fn nes_states(c: &Card, a: &mut App<FakeSystem>, files: &[&str]) -> (PathBuf, String) {
    go_dock(a, DockItem::System(0));
    press(a, Action::A);
    let g = a.grid.as_ref().unwrap().items[0];
    a.grid.as_mut().unwrap().focus = 0;
    let stem = Path::new(a.lib.path(g)).file_stem().unwrap().to_string_lossy().into_owned();
    let dir = c.root.join("storage/states/nes");
    fs::create_dir_all(&dir).unwrap();
    for f in files {
        let p = dir.join(format!("{stem}{f}"));
        if f.ends_with(".png") {
            RgbImage::from_pixel(256, 224, Rgb([200, 30, 30])).save_with_format(&p, ImageFormat::Png).unwrap();
        } else {
            fs::write(&p, "x").unwrap();
        }
    }
    (dir, stem)
}

/// From the grid on the game: its menu, then "Save states".
fn open_slots(a: &mut App<FakeSystem>) {
    press(a, Action::A);
    press(a, Action::Down);
    press(a, Action::A);
}

fn set_mtime(p: &Path, secs: u64) -> std::time::SystemTime {
    let t = std::time::UNIX_EPOCH + Duration::from_secs(secs);
    fs::File::options().write(true).open(p).unwrap().set_modified(t).unwrap();
    t
}

#[test]
fn save_states_show_their_picture() {
    let c = card("statepic", 3, false);
    let mut a = app(&c, FakeSystem::default());
    // two states (RetroArch 1 and 2: "Slot 2" and "Slot 3"); one has a picture
    nes_states(&c, &mut a, &[".state1", ".state2", ".state1.png"]);
    // one canvas all along: it counts the textures alive (from the game menu, with its star)
    let mut canvas = FakeCanvas::new(640, 480);
    press(&mut a, Action::A);
    a.draw(&mut canvas);
    let base = canvas.live_textures;
    press(&mut a, Action::Down);
    press(&mut a, Action::A);
    a.draw(&mut canvas);
    // "New slot" is RetroArch 0, the first free one; its big frame has the note
    assert!(canvas.has_text("New slot") && canvas.has_text("Slot 1 · Empty") && canvas.has_text("Slot 2") && canvas.has_text("Slot 3"));
    assert!(canvas.texts.iter().any(|(t, _)| t.contains("Fn+R1")), "{:?}", canvas.texts);
    // the row picture of slot 2 is a texture
    assert_eq!(canvas.live_textures, base + 1);
    // slot 2: its picture big too
    press(&mut a, Action::Down);
    a.draw(&mut canvas);
    assert!(!canvas.has_text("No picture"));
    assert_eq!(canvas.live_textures, base + 2);
    // slot 3 has none: a note, and the big picture is freed (the row's stays)
    press(&mut a, Action::Down);
    a.draw(&mut canvas);
    assert!(canvas.has_text("No picture"));
    assert_eq!(canvas.live_textures, base + 1);
    // the list wraps; B goes back to the game menu on Save states, and the pictures go
    press(&mut a, Action::Down);
    a.draw(&mut canvas);
    assert!(canvas.has_text("1 / 3"));
    press(&mut a, Action::B);
    a.draw(&mut canvas);
    assert!(canvas.has_text("Start game"));
    assert_eq!(canvas.live_textures, base);
    press(&mut a, Action::A);
    assert!(drawn(&mut a).has_text("Slot 1 · Empty"), "A on Save states opens the list again");
}

#[test]
fn save_state_picture_in_the_screen_shape_of_the_system() {
    // launcher-adjustments 15.5: the core saves the picture at its raw size (160x228 on the
    // Atari 2600, wide pixels); a TV console (screen_aspect 4:3 in the catalog, as the NES)
    // draws it in 4:3, not tall and narrow as the file
    let c = card("statepic-shape", 3, false);
    let mut a = app(&c, FakeSystem::default());
    let (dir, stem) = nes_states(&c, &mut a, &[".state1"]);
    RgbImage::from_pixel(160, 228, Rgb([30, 200, 30])).save_with_format(dir.join(format!("{stem}.state1.png")), ImageFormat::Png).unwrap();
    open_slots(&mut a);
    press(&mut a, Action::Down);
    let cv = drawn(&mut a);
    let ratio = |r: &lume_ui::canvas::Rect| r.w as f32 / r.h as f32;
    // the big picture (the largest box) and the row picture's part of the texture are 4:3
    let big = cv.pictures.iter().max_by_key(|(_, d)| d.w * d.h).expect("a picture is drawn");
    assert!((ratio(&big.1) - 4.0 / 3.0).abs() < 0.02, "big picture {:?}", big.1);
    assert!((ratio(&big.0) - 4.0 / 3.0).abs() < 0.02, "texture part {:?}", big.0);
    assert!(cv.pictures.iter().all(|(s, _)| (ratio(s) - 4.0 / 3.0).abs() < 0.03), "{:?}", cv.pictures);
}

#[test]
fn save_state_list_matches_the_prototype_ruler() {
    let c = card("slots-ruler", 3, false);
    let mut a = lang_app(&c, "pt");
    let (dir, stem) = nes_states(&c, &mut a, &[".state", ".state1", ".state4", ".state.auto", ".state.png"]);
    let t1 = set_mtime(&dir.join(format!("{stem}.state1")), 1_780_000_000);
    open_slots(&mut a);
    let cv = drawn(&mut a);
    let near = |v: i32, b: f32| (v as f32 - b).abs() <= 1.0;
    let t = |cv: &FakeCanvas, s: &str| cv.texts.iter().rev().find(|(x, _)| x == s).map(|(_, r)| *r).unwrap_or_else(|| panic!("{s}: {:?}", cv.texts));
    // the sheet 608 x 420.4 at (16, 53.2): under the header band, 0.4 em above the bottom
    let sheet = panel(&a, &cv, 500);
    assert!(near(sheet.x, 16.0) && near(sheet.y, 53.2) && near(sheet.w, 608.0) && near(sheet.h, 420.4), "{sheet:?}");
    // header at (28, 62.8), 24 tall (19.2 px text): the game, then "Save states · core", "n / N" ending at 612
    let name = a.lib.name(a.grid.as_ref().unwrap().items[0]).to_string();
    let head = t(&cv, &name);
    assert!(near(head.x, 28.0) && near(head.y, 62.8 + (24.0 - 19.2 * 1.172) / 2.0) && near(head.h, 19.2), "{head:?}");
    let count = t(&cv, "1 / 5");
    assert!(near(count.right(), 612.0) && count.y == head.y, "{count:?}");
    let sub = cv.texts.iter().find(|(s, _)| s.starts_with("Save states · ")).map(|(_, r)| *r).expect("Save states · core");
    assert!(sub.x > head.right() && sub.y == head.y && sub.right() < count.x, "{sub:?}");
    // rows: "Novo slot" (RetroArch 2 is free: "Slot 3"), Auto, Slot 1, Slot 2, Slot 5
    for s in ["Novo slot", "Slot 3 · Vazio", "Auto", "Slot 1", "Slot 2", "Slot 5"] {
        assert!(cv.has_text(s), "{s}");
    }
    // the focused row (the pill) 268.6 x 54.1 at (28, 93.2); the next ones every 57.2
    let sel_bg = a.theme.color("sel_bg");
    let pill = |cv: &FakeCanvas| cv.fills.iter().rev().find(|(r, col)| *col == sel_bg && r.w > 200 && r.w < 300).map(|(r, _)| *r).expect("pill");
    let p = pill(&cv);
    assert!(near(p.x, 28.0) && near(p.y, 93.2) && near(p.w, 268.6) && near(p.h, 54.1), "{p:?}");
    // the row's name and date: after the 57.6 x 43.2 thumbnail at x 34.4 (0.6 em gap)
    let new = t(&cv, "Novo slot");
    assert!(near(new.x, 34.4 + 57.6 + 9.6) && near(new.y, 93.2 + 4.0 + (23.04 - 19.2 * 1.172) / 2.0), "{new:?}");
    let row_date = cv.texts.iter().find(|(s, r)| s == "Slot 3 · Vazio" && r.x < 300).map(|(_, r)| *r).unwrap();
    assert!(near(row_date.y, new.y as f32 + 23.04), "{row_date:?}");
    // the same under the big frame (the caption)
    assert!(cv.texts.iter().any(|(s, r)| s == "Slot 3 · Vazio" && near(r.x, 309.4)));
    // "Novo slot": no X hint, A is "Começar aqui"; the big frame has the note
    assert!(cv.has_text("Começar aqui") && !cv.has_text("Apagar") && cv.has_text("Navegar") && cv.has_text("Voltar"));
    assert!(cv.texts.iter().any(|(s, _)| s.contains("Fn+R1")), "the note of the new slot");
    // the slot 2 row: its file date (dd/mm hh:mm)
    let stamp = lume_core::states::Stamp::local(t1).unwrap();
    let date = t(&cv, &stamp.short());
    assert!(near(date.y, t(&cv, "Slot 2").y as f32 + 23.04), "{date:?}");
    // focus on Auto: the pill one pitch lower, the big picture's box and the hints with X
    press(&mut a, Action::Down);
    let cv = drawn(&mut a);
    let p = pill(&cv);
    assert!(near(p.y, 93.2 + 57.28), "{p:?}");
    let big = cv.fills.iter().find(|(r, col)| *col == a.theme.color("tile_bg_opaque") && r.w > 250).map(|(r, _)| *r).expect("big picture");
    assert!(near(big.x, 309.4) && near(big.y, 93.2) && near(big.w, 302.6) && near(big.h, 226.9), "{big:?}");
    assert!(cv.has_text("Iniciar") && cv.has_text("Apagar") && !cv.has_text("Começar aqui"));
    assert!(cv.has_text("2 / 5"));
    // the caption under it at (309.4, 325.7): "Slot N · dd/mm/aaaa hh:mm"
    press(&mut a, Action::Down);
    press(&mut a, Action::Down);
    let cv = drawn(&mut a);
    let cap = t(&cv, &format!("Slot 2 · {}", stamp.full()));
    assert!(near(cap.x, 309.4) && near(cap.y, 325.7 + (24.0 - 19.2 * 1.172) / 2.0), "{cap:?}");
    // the hint chips inside the sheet's footer (y 439.9, 30.6 tall), centered as a whole
    // (the grid's own chips under the sheet sit lower, at 450)
    let chips: Vec<_> = cv.fills.iter().filter(|(r, col)| *col == a.theme.color("accent") && r.w < 30 && r.y > 430 && r.y < 448).map(|(r, _)| *r).collect();
    assert_eq!(chips.len(), 3, "A, X, B: {chips:?}");
    assert!(chips.iter().all(|r| near(r.y, 439.9 + 3.2 + (25.8 - 23.68) / 2.0) && r.bottom() <= 470), "{chips:?}");
    // (15.8: the face buttons in the Nintendo order, X, B, A: "Iniciar" (A) is now the last)
    let (l, r) = (t(&cv, "Navegar").x - 50, t(&cv, "Iniciar").right());
    assert!(((l + r) / 2 - 320).abs() <= 8, "{l} {r}");
    let x_of = |s: &str| t(&cv, s).x;
    assert!(x_of("Apagar") < x_of("Voltar") && x_of("Voltar") < x_of("Iniciar"), "X, B, A left to right");
    // nothing of the list is cut (the grid under it may cut its own names)
    assert!(!cv.clipped.iter().any(|s| s.starts_with("Slot")), "{:?}", cv.clipped);
}

#[test]
fn save_state_list_scrolls_and_jumps_six() {
    let c = card("slots-scroll", 3, false);
    let mut a = app(&c, FakeSystem::default());
    let mut files: Vec<String> = (0..14).map(|i| if i == 0 { ".state".to_string() } else { format!(".state{i}") }).collect();
    files.push(".state.auto".into());
    let refs: Vec<&str> = files.iter().map(String::as_str).collect();
    nes_states(&c, &mut a, &refs);
    open_slots(&mut a);
    // 16 rows: New slot (RetroArch 14: "Slot 15"), Auto, Slot 1..14; six on screen
    let visible = |cv: &FakeCanvas| -> Vec<u32> { (1..=15).filter(|n| cv.has_text(&format!("Slot {n}"))).collect() };
    let cv = drawn(&mut a);
    assert!(cv.has_text("1 / 16") && cv.has_text("New slot") && cv.has_text("Slot 15 · Empty"));
    assert_eq!(visible(&cv), [1, 2, 3, 4]);
    // only ▼ at the list's foot: the small triangle in the muted color
    let marks = |cv: &FakeCanvas| cv.fills.iter().filter(|(r, col)| *col == a.theme.color("muted") && r.x > 250 && r.x < 300 && r.y > 410 && r.y < 440).count();
    assert!(marks(&cv) > 0);
    press(&mut a, Action::R1);
    let cv = drawn(&mut a);
    assert!(cv.has_text("7 / 16"));
    assert_eq!(visible(&cv), [1, 2, 3, 4, 5, 6]);
    press(&mut a, Action::R1);
    press(&mut a, Action::R1);
    let cv = drawn(&mut a);
    assert!(cv.has_text("16 / 16"));
    assert_eq!(visible(&cv), [9, 10, 11, 12, 13, 14]);
    press(&mut a, Action::L1);
    assert!(drawn(&mut a).has_text("10 / 16"));
    press(&mut a, Action::L1);
    press(&mut a, Action::L1);
    assert!(drawn(&mut a).has_text("1 / 16"));
    press(&mut a, Action::Up);
    let cv = drawn(&mut a);
    assert!(cv.has_text("16 / 16") && cv.has_text("Slot 14"), "up wraps to the last");
    press(&mut a, Action::Down);
    assert!(drawn(&mut a).has_text("1 / 16"), "down wraps to the top");
}

#[test]
fn deleting_a_slot_asks_first_and_removes_only_its_files() {
    let c = card("slots-del", 3, false);
    let mut a = app(&c, FakeSystem::default());
    let (dir, stem) = nes_states(&c, &mut a, &[".state", ".state.png", ".state1", ".state.auto"]);
    let f = |s: &str| dir.join(format!("{stem}{s}"));
    let when = set_mtime(&f(".state"), 1_780_000_000);
    let path = a.lib.path(a.grid.as_ref().unwrap().items[0]).to_string();
    let lume = c.root.join("storage/system/lume");
    // recorded before the core took the _lume name: they are still this core's
    lume_core::states::record(&lume, "nes", &path, "fceumm", &["0", "1"]).unwrap();
    open_slots(&mut a);
    // rows: New slot (Slot 3), Auto, Slot 1, Slot 2; X on "New slot" does nothing
    press(&mut a, Action::X);
    assert!(!drawn(&mut a).has_text("Yes"));
    press(&mut a, Action::Down);
    press(&mut a, Action::Down); // Slot 1
    press(&mut a, Action::X);
    let cv = drawn(&mut a);
    let stamp = lume_core::states::Stamp::local(when).unwrap();
    assert!(cv.has_text("Delete Slot 1?") && cv.has_text(&format!("{} · The state and its picture leave the card.", stamp.full())));
    // the standard confirmation: Yes on top, No below and focused, the sheet of every confirmation
    let near = |v: i32, b: f32| (v as f32 - b).abs() <= 1.0;
    let t = |s: &str| cv.texts.iter().find(|(x, _)| x == s).map(|(_, r)| *r).unwrap();
    assert!(t("Yes").y < t("No").y);
    let sheet = cv.fills.iter().rev().find(|(r, col)| *col == a.theme.color("panel_bg") && r.w == 576).map(|(r, _)| *r).expect("confirmation");
    assert!(near(sheet.x, 32.0) && near(sheet.y, 151.2) && near(sheet.h, 177.7), "{sheet:?}");
    let pill = cv.fills.iter().rev().find(|(r, col)| *col == a.theme.color("sel_bg") && r.w > 500).map(|(r, _)| *r).unwrap();
    assert!(near(pill.x, 46.4) && near(pill.y, 275.3) && near(pill.h, 39.2), "No is focused: {pill:?}");
    // A on No: nothing deleted, the list with the same focus
    press(&mut a, Action::A);
    let cv = drawn(&mut a);
    assert!(!cv.has_text("Yes") && cv.has_text("3 / 4"));
    assert!(f(".state").exists() && f(".state.png").exists());
    // B is No too; left and right do not move the choice
    press(&mut a, Action::X);
    press(&mut a, Action::Left);
    press(&mut a, Action::Right);
    press(&mut a, Action::A);
    assert!(f(".state").exists());
    press(&mut a, Action::X);
    press(&mut a, Action::B);
    assert!(f(".state").exists() && a.overlay_open());
    assert!(drawn(&mut a).has_text("3 / 4"), "B in the confirmation stays in the list");
    // Yes: the state and its picture leave the card, nothing else
    press(&mut a, Action::X);
    press(&mut a, Action::Up);
    press(&mut a, Action::A);
    assert!(!f(".state").exists() && !f(".state.png").exists());
    assert!(f(".state1").exists() && f(".state.auto").exists());
    let rec = lume_core::states::cores(&lume, "nes", &path);
    assert!(!rec.contains_key("0") && rec.contains_key("1"), "{rec:?}");
    // the notice, the focus in the same place (now Slot 2), and "New slot" is Slot 1 again
    let cv = drawn(&mut a);
    assert!(cv.has_text("Slot 1 deleted"));
    assert!(cv.has_text("3 / 3") && cv.has_text("Slot 1 · Empty") && cv.texts.iter().any(|(s, _)| s.starts_with("Slot 2 · ")), "{:?}", cv.texts);
    // the last row deleted: the focus goes to the new last one
    press(&mut a, Action::X);
    press(&mut a, Action::Up);
    press(&mut a, Action::A);
    assert!(!f(".state1").exists());
    assert!(drawn(&mut a).has_text("2 / 2"));
    // Auto can be deleted too; then only "New slot" is left
    press(&mut a, Action::X);
    press(&mut a, Action::Up);
    press(&mut a, Action::A);
    assert!(!f(".state.auto").exists());
    let cv = drawn(&mut a);
    assert!(cv.has_text("1 / 1") && cv.has_text("New slot") && cv.has_text("Auto deleted"));
    // back in the game menu, "Save states" is dimmed again: A does not open the list
    press(&mut a, Action::B);
    assert!(drawn(&mut a).has_text("no save states"));
    press(&mut a, Action::A);
    assert!(drawn(&mut a).has_text("Start game"));
}

#[test]
fn new_slot_starts_from_the_beginning_on_the_free_slot() {
    let c = card("slots-new", 3, false);
    let mut a = app(&c, FakeSystem::default());
    nes_states(&c, &mut a, &[".state", ".state1", ".state3"]);
    open_slots(&mut a);
    press(&mut a, Action::A);
    assert_eq!(a.exit, Some(Exit::Launch));
    let launch = fs::read_to_string(c.root.join("run/launch")).unwrap();
    // RetroArch 2 ("Slot 3") is the first free one: the current slot, nothing loaded
    assert!(launch.lines().any(|l| l == "arg=state_slot=2"), "{launch}");
    assert!(!launch.lines().any(|l| l == "arg=-e"), "{launch}");
}

#[test]
fn save_state_texts_in_every_language() {
    for (lang, new, empty, fresh, ask, yes, no, del) in [
        ("en", "New slot", "Slot 2 · Empty", "Start here", "Delete Slot 1?", "Yes", "No", "Delete"),
        ("pt", "Novo slot", "Slot 2 · Vazio", "Começar aqui", "Apagar o Slot 1?", "Sim", "Não", "Apagar"),
        ("es", "Slot nuevo", "Slot 2 · Vacío", "Empezar aquí", "¿Borrar el Slot 1?", "Sí", "No", "Borrar"),
    ] {
        let c = card("slots-lang", 3, false);
        let mut a = lang_app(&c, lang);
        nes_states(&c, &mut a, &[".state"]);
        open_slots(&mut a);
        let cv = drawn(&mut a);
        assert!(cv.has_text(new) && cv.has_text(empty) && cv.has_text(fresh) && !cv.has_text(del), "{lang}: {:?}", cv.texts);
        press(&mut a, Action::Down);
        assert!(drawn(&mut a).has_text(del), "{lang}");
        press(&mut a, Action::X);
        let cv = drawn(&mut a);
        assert!(cv.has_text(ask) && cv.has_text(yes) && cv.has_text(no), "{lang}: {:?}", cv.texts);
        // the longest line of the confirmation (es) fits; only with the image's Roboto (LUME_FONT):
        // the stand-in width of the tests is wider than any real font
        if lume_ui::font::Font::bundled().is_some() {
            assert!(!cv.clipped.iter().any(|s| s == ask || s.contains(" · ")), "{lang}: {:?}", cv.clipped);
        }
    }
}

#[test]
fn settings_come_back_with_the_levels_read() {
    let c = card("ramenu", 3, false);
    let mut a = app(&c, FakeSystem::default());
    go_dock(&mut a, DockItem::Settings);
    press(&mut a, Action::A);
    a.current_state().save(&a.runtime).unwrap();
    // back from a restart of the launcher: the Settings again, with the volume and brightness
    // read (not "—", seen on the GA36 on 2026-11-14)
    let mut b = app(&c, FakeSystem { vol: 60, bri: 70, ..Default::default() });
    assert_eq!(b.screen, Screen::Settings);
    // the panel of each level shows it
    for (row, text) in [(SetRow::Volume, "60%"), (SetRow::Brightness, "70%")] {
        b.settings_focus = b.set_rows().iter().position(|r| *r == row).unwrap();
        let mut canvas = FakeCanvas::new(640, 480);
        b.draw(&mut canvas);
        assert!(canvas.has_text(text) && !canvas.has_text("—"), "{text}");
    }
}

#[test]
fn volume_keys_show_a_bar_or_the_settings_percent() {
    let c = card("volbar", 3, false);
    let mut a = app(&c, FakeSystem { vol: 50, bri: 80, ..Default::default() });
    let mut canvas = FakeCanvas::new(640, 480);
    // on the Dock: the bar on the right edge, no number, gone after its time
    assert!(a.handle(Ev::Volume(35)));
    a.draw(&mut canvas);
    assert!(!canvas.has_text("35%"));
    // the bar's shapes (the Dock itself runs off both edges on purpose)
    let screen = lume_ui::canvas::Rect::new(0, 0, 640, 480);
    let bar: Vec<_> = canvas.fills.iter().filter(|(r, _)| r.x > 560 && r.h >= 100).collect();
    assert!(!bar.is_empty() && bar.iter().all(|(r, _)| screen.contains(r)), "{bar:?}");
    // the whole right edge: a 5 px track the full height, the level filled from the bottom
    let track = canvas.fills.iter().find(|(r, _)| r.x == 635 && r.h == 480).map(|(r, _)| *r).expect("track");
    assert_eq!((track.w, track.y), (5, 0));
    let level = canvas.fills.iter().find(|(r, col)| r.x == 635 && *col == a.theme.color("accent")).map(|(r, _)| *r).unwrap();
    assert_eq!((level.h, level.bottom()), (480 * 35 / 100, 480));
    // the Dock's icons stop a gap (8 px) before the line
    // (the focused icon may share the accent with the hint circles and the line: the icons
    // are the large shapes of the Dock band)
    let icons: Vec<_> = canvas.fills.iter().filter(|(r, col)| is_tile(&a, *col) && r.w > 40 && r.y < 400 && r.x < 630).map(|(r, _)| *r).collect();
    assert!(!icons.is_empty() && icons.iter().all(|r| r.right() <= 640 - 5 - 8), "{icons:?}");
    // at 100% the line runs the full height
    a.handle(Ev::Volume(100));
    let mut full = FakeCanvas::new(640, 480);
    a.draw(&mut full);
    assert!(full.fills.iter().any(|(r, col)| r.x == 635 && r.h == 480 && *col == a.theme.color("accent")));
    a.handle(Ev::Volume(35));
    // in a list: the bar stays in the right margin, clear of the tiles and their focus ring
    go_system(&mut a, "snes");
    press(&mut a, Action::A);
    for _ in 0..3 {
        press(&mut a, Action::Right); // the focus on the last column
    }
    assert!(a.handle(Ev::Volume(60)));
    let mut canvas = FakeCanvas::new(640, 480);
    a.draw(&mut canvas);
    let bar: Vec<_> = canvas.fills.iter().filter(|(r, c)| r.h >= 100 && r.w <= 8 && *c == a.theme.color("accent")).collect();
    let tiles_right = canvas.fills.iter().filter(|(r, _)| r.w > 100 && r.w < 300 && r.h > 100).map(|(r, _)| r.right()).max().unwrap();
    assert!(!bar.is_empty() && bar.iter().all(|(r, _)| r.x >= tiles_right), "{bar:?} vs {tiles_right}");
    go_back(&mut a);
    let wait = a.wait().unwrap();
    assert!(wait <= lume_ui::app::VOLUME_BAR && wait > Duration::from_millis(1000));
    a.volume_bar = a.volume_bar.map(|(v, _)| (v, Instant::now()));
    assert!(a.handle(Ev::Tick));
    assert_eq!(a.volume_bar, None);
    assert_eq!(a.wait(), None);
    // in the Settings: the Volume row changes, no bar
    go_dock(&mut a, DockItem::Settings);
    press(&mut a, Action::A);
    assert!(a.handle(Ev::Volume(100)));
    assert_eq!(a.volume_bar, None);
    a.settings_focus = a.set_rows().iter().position(|r| *r == SetRow::Volume).unwrap();
    let mut canvas = FakeCanvas::new(640, 480);
    a.draw(&mut canvas);
    // the Volume panel shows the level, large; no bar on the right edge
    assert!(canvas.has_text("100%"), "the Volume panel shows it");
    assert!(!canvas.fills.iter().any(|(r, col)| r.x > 620 && r.h >= 100 && *col == a.theme.color("accent")), "no volume bar in the Settings");
    // and the next step of the row starts from there
    press(&mut a, Action::A);
    press(&mut a, Action::Left);
    assert_eq!(a.sys.vol, 95);
}

#[test]
fn cover_cache_stays_under_its_ceiling() {
    let c = card("covers", 220, true);
    let mut a = app(&c, FakeSystem::default());
    let mut canvas = FakeCanvas::new(640, 480);
    go_system(&mut a, "snes");
    press(&mut a, Action::A);
    let cap = a.theme.num("cache_bytes") as usize;
    for _ in 0..80 {
        a.draw(&mut canvas);
        assert!(a.thumb_bytes() <= cap);
        press(&mut a, Action::Down);
    }
    // what the cache let go was given back to the backend
    assert!(canvas.live_textures as usize * 128 * 96 * 2 <= cap);
    assert!(canvas.textures > (cap / (128 * 96 * 2)) as u32);
}

/// A power FIFO for the app to write to, and its reader (non-blocking).
fn power_fifo(c: &Card) -> (PathBuf, fs::File) {
    use std::os::unix::ffi::OsStrExt;
    use std::os::unix::fs::OpenOptionsExt;
    let p = c.root.join("power-fifo");
    let cp = std::ffi::CString::new(p.as_os_str().as_bytes()).unwrap();
    assert_eq!(unsafe { libc::mkfifo(cp.as_ptr(), 0o660) }, 0);
    let rd = fs::OpenOptions::new().read(true).custom_flags(libc::O_NONBLOCK).open(&p).unwrap();
    (p, rd)
}

fn drain(rd: &mut fs::File) -> String {
    use std::io::Read;
    let mut s = String::new();
    let _ = rd.read_to_string(&mut s); // WouldBlock once the pipe is empty
    s
}

/// The Energy panel (battery-tracking 6.5): each switch is one `power.conf` line and one
/// `reload`; "Stop charging at" hides with the protection off and on a console with the cap
/// only (the R36S); no text is cut in any language.
#[test]
fn energy_panel_writes_power_conf_and_hides_the_level() {
    let c = card("energy", 1, false);
    let (fifo, mut rd) = power_fifo(&c);
    let state = c.root.join("power.state");
    let conf = c.root.join("storage/system/lume/power.conf");
    let publish = |pause: &str| {
        fs::write(&state, format!("version 1\nbattery default warn=10 critical=5\nshutdown off\ncharge default limit=80 cap=on\ncharge_pause {pause}\n")).unwrap();
    };
    publish("on");
    let mut a = app(&c, FakeSystem::default());
    a.power_fifo = fifo;
    a.power_state = state.clone();
    go_dock(&mut a, DockItem::Settings);
    press(&mut a, Action::A);
    let at = a.set_rows().iter().position(|r| *r == SetRow::Energy).expect("the Energy item");
    assert_eq!(a.set_rows()[at - 1], SetRow::Brightness, "between Brightness and System");
    assert_eq!(a.set_rows()[at + 1], SetRow::System);
    a.settings_focus = at - 1;
    press(&mut a, Action::Down);
    assert_eq!(a.panel_rows(SetRow::Energy).len(), 6, "protection, level, power off, performance, the suspension's two");
    // every language, every line focused: nothing cut at 640x480 with the image's Roboto (the
    // stand-in's 0.55 em a character is wider than Roboto on these labels; the Spanish
    // Settings check of settings_adapters_and_language runs in both)
    let langs: &[&str] = if std::env::var_os("LUME_FONT").is_some() { &["en", "pt", "es"] } else { &[] };
    for &lang in langs {
        a.settings.language = lang.into();
        a.texts = lume_ui::i18n::Texts::load(&repo().join("aports/lume-launcher-data/files/usr/share/lume/i18n"), lang);
        for f in [None, Some(0), Some(1), Some(2)] {
            a.panel_focus = f;
            let mut canvas = FakeCanvas::new(640, 480);
            a.draw(&mut canvas);
            assert!(canvas.clipped.is_empty(), "cut in {lang} at {f:?}: {:?}", canvas.clipped);
        }
    }
    a.panel_focus = None;
    // in: the protection off charges to 100% and the level goes away
    press(&mut a, Action::Right);
    assert_eq!(a.panel_focus, Some(0));
    press(&mut a, Action::Right);
    assert_eq!(fs::read_to_string(&conf).unwrap(), "charge limit=100 cap=off\n");
    assert_eq!(drain(&mut rd), "reload\n");
    assert_eq!(a.panel_rows(SetRow::Energy).len(), 5);
    // the automatic power off, without a card battery line: warn and critical from the state
    press(&mut a, Action::Down);
    press(&mut a, Action::A);
    assert_eq!(fs::read_to_string(&conf).unwrap(), "charge limit=100 cap=off\nbattery warn=10 critical=5 shutdown=on\n");
    assert!(a.energy.shutdown);
    // the protection back on at 80%, the focus stays on its line, then 85% on the level line
    press(&mut a, Action::Up);
    press(&mut a, Action::A);
    assert_eq!(a.panel_focus, Some(0));
    press(&mut a, Action::Down);
    press(&mut a, Action::Right);
    assert!(fs::read_to_string(&conf).unwrap().starts_with("charge limit=85 cap=on\n"));
    assert_eq!(drain(&mut rd), "reload\nreload\nreload\n");
    // a console with the cap only: no level line, even with the protection on
    publish("off");
    press(&mut a, Action::B);
    press(&mut a, Action::Down);
    press(&mut a, Action::Up);
    assert!(a.energy.protect && !a.energy.pause);
    assert_eq!(a.panel_rows(SetRow::Energy).len(), 5, "protection, power off, performance and the two of the suspension");
}

/// "Performance mode" (overclock-and-factory-settings 8.4): the Energy line, the row of the
/// console options and the row of the game's Settings, each one `power.conf` line and one
/// `reload`, with no dialog. "Default" removes the line and shows the level above (game,
/// system, global). Nothing of it cut in the three languages.
#[test]
fn performance_mode_by_energy_console_and_game() {
    use lume_ui::app::EnergyLine;
    let c = card("perf", 3, false);
    let (fifo, mut rd) = power_fifo(&c);
    let state = c.root.join("power.state");
    let conf = c.root.join("storage/system/lume/power.conf");
    let base = "version 1\nbattery default warn=10 critical=5\nshutdown off\ncharge default limit=80 cap=on\ncharge_pause on\noverclock default off\noverclock_points cpu=1344000\n";
    let publish = |perf: &str| fs::write(&state, format!("{base}performance {perf}\n")).unwrap();
    let saved = || fs::read_to_string(&conf).unwrap();
    publish("image off");
    let mut a = app(&c, FakeSystem::default());
    a.power_fifo = fifo;
    a.power_state = state.clone();

    // the Energy line, right after Overclock
    go_dock(&mut a, DockItem::Settings);
    press(&mut a, Action::A);
    a.settings_focus = a.set_rows().iter().position(|r| *r == SetRow::Energy).unwrap();
    a.read_energy();
    let at = a.energy.lines().iter().position(|l| *l == EnergyLine::Performance).expect("the line");
    assert_eq!(a.energy.lines()[at - 1], EnergyLine::Overclock);
    a.panel_focus = Some(at);
    let _ = drain(&mut rd);
    press(&mut a, Action::A);
    assert_eq!(saved(), "performance on\n");
    assert_eq!(drain(&mut rd), "reload\n");
    assert!(a.energy.performance && a.panel_focus == Some(at));
    press(&mut a, Action::Left);
    assert_eq!(saved(), "performance off\n");
    for (lang, label, note) in [
        ("en", "Performance mode", "Processor always at full speed in games: more heat and much less battery."),
        ("pt", "Modo desempenho", "Processador sempre no máximo nos jogos: mais calor e bem menos bateria."),
        ("es", "Modo rendimiento", "Procesador siempre al máximo en los juegos: más calor y mucha menos batería."),
    ] {
        a.settings.language = lang.into();
        a.texts = lume_ui::i18n::Texts::load(&repo().join("aports/lume-launcher-data/files/usr/share/lume/i18n"), lang);
        assert_eq!(a.texts.get("perf_note"), note);
        let cv = draw_texts(&mut a);
        assert!(cv.has_text(label), "{lang}: {:?}", cv.texts);
        assert!(!cv.clipped.iter().any(|t| t == label || note.contains(t.as_str())), "cut in {lang}: {:?}", cv.clipped);
        if std::env::var_os("LUME_FONT").is_some() {
            assert!(cv.clipped.is_empty(), "cut in {lang}: {:?}", cv.clipped);
        }
    }
    a.settings.language = "en".into();
    a.texts = lume_ui::i18n::Texts::load(&repo().join("aports/lume-launcher-data/files/usr/share/lume/i18n"), "en");
    press(&mut a, Action::B);
    go_back(&mut a);
    fs::write(&conf, "").unwrap();
    let _ = drain(&mut rd);

    // the console options: Emulator, Aspect, Smoothing, Screen lines, Overclock, Performance, Clear
    go_system(&mut a, "snes"); // snes
    press(&mut a, Action::A);
    press(&mut a, Action::Y);
    for _ in 0..5 {
        press(&mut a, Action::Down);
    }
    assert!(draw_texts(&mut a).has_text("‹ Default (Off) ›"));
    press(&mut a, Action::A);
    assert_eq!(saved(), "performance_system snes on\n");
    assert_eq!(drain(&mut rd), "reload\n");
    assert!(a.overlay_open() && draw_texts(&mut a).has_text("‹ On ›"));
    press(&mut a, Action::B);

    // the game follows its console, then has its own choice
    open_game_settings(&mut a);
    for _ in 0..5 {
        press(&mut a, Action::Down); // Emulator, Aspect, Smoothing, Screen lines, Overclock, Performance
    }
    let cv = draw_texts(&mut a);
    assert!(cv.has_text("Performance") && cv.has_text("‹ Default (On) ›"), "{:?}", cv.texts);
    let g = a.grid.as_ref().unwrap().items[0];
    let key = lume_core::power::game_key_of("snes", a.lib.path(g));
    press(&mut a, Action::Left); // Default -> Off
    assert_eq!(saved(), format!("performance_system snes on\nperformance_game {key} off\n"));
    assert!(draw_texts(&mut a).has_text("‹ Off ›"));
    press(&mut a, Action::Right); // back to Default
    assert_eq!(saved(), "performance_system snes on\n");
    for (lang, label, value) in [("pt", "Desempenho", "‹ Padrão (Ligado) ›"), ("es", "Rendimiento", "‹ Predet. (Activado) ›")] {
        a.texts = lume_ui::i18n::Texts::load(&repo().join("aports/lume-launcher-data/files/usr/share/lume/i18n"), lang);
        let cv = draw_texts(&mut a);
        assert!(cv.has_text(label) && cv.has_text(value), "{lang}: {:?}", cv.texts);
        assert!(!cv.clipped.iter().any(|t| t == label || t == value), "cut in {lang}: {:?}", cv.clipped);
    }
    a.texts = lume_ui::i18n::Texts::load(&repo().join("aports/lume-launcher-data/files/usr/share/lume/i18n"), "en");
    press(&mut a, Action::B);
    press(&mut a, Action::B);

    // the console back to "Default": the global mode published by the service applies
    publish("card on");
    press(&mut a, Action::Y);
    for _ in 0..5 {
        press(&mut a, Action::Down);
    }
    press(&mut a, Action::Left); // On -> Default
    assert_eq!(saved(), "");
    assert!(draw_texts(&mut a).has_text("‹ Default (On) ›"));
}

/// The "Overclock" line of the Energy panel (overclock-and-factory-settings 2.6): the last line,
/// only on a console with a factory point (`overclock_points`), its value from `power.state`;
/// A and the arrows write one `overclock on|off` line and one `reload`, with no confirmation.
#[test]
fn energy_panel_overclock_line() {
    let c = card("energy-oc", 1, false);
    let (fifo, mut rd) = power_fifo(&c);
    let state = c.root.join("power.state");
    let conf = c.root.join("storage/system/lume/power.conf");
    let base = "version 1\nbattery default warn=10 critical=5\nshutdown off\ncharge default limit=80 cap=on\ncharge_pause on\n";
    let mut a = app(&c, FakeSystem::default());
    a.power_fifo = fifo;
    a.power_state = state.clone();
    go_dock(&mut a, DockItem::Settings);
    press(&mut a, Action::A);
    let at = a.set_rows().iter().position(|r| *r == SetRow::Energy).expect("the Energy item");
    a.settings_focus = at - 1;

    // a console without a point (the vm): no line, no write
    fs::write(&state, base).unwrap();
    press(&mut a, Action::Down);
    assert_eq!(a.panel_rows(SetRow::Energy).len(), 6, "no overclock point: the line hides");
    assert!(!a.energy.lines().contains(&lume_ui::app::EnergyLine::Overclock));

    // the R36S's GPU point, the mode off: the line is the fourth, after the power off
    fs::write(&state, format!("{base}overclock default off\noverclock_points gpu=520000000\n")).unwrap();
    press(&mut a, Action::Down);
    press(&mut a, Action::Up);
    assert_eq!(a.panel_rows(SetRow::Energy).len(), 7, "protection, level, power off, overclock, performance, the suspension's two");
    assert_eq!(a.energy.lines()[3], lume_ui::app::EnergyLine::Overclock);
    assert!(!a.energy.overclock);
    press(&mut a, Action::Right);
    assert_eq!(a.panel_focus, Some(0));
    for _ in 0..3 {
        press(&mut a, Action::Down);
    }
    assert_eq!(a.panel_focus, Some(3));
    let _ = drain(&mut rd);
    // A turns it on: the card's file, one reload, no dialog
    press(&mut a, Action::A);
    assert_eq!(fs::read_to_string(&conf).unwrap(), "overclock on\n");
    assert_eq!(drain(&mut rd), "reload\n");
    assert!(a.energy.overclock && a.screen == Screen::Settings, "no dialog: the screen is still the Settings");
    // the arrows turn it off and on again
    press(&mut a, Action::Left);
    assert_eq!(fs::read_to_string(&conf).unwrap(), "overclock off\n");
    press(&mut a, Action::Right);
    assert_eq!(fs::read_to_string(&conf).unwrap(), "overclock on\n");
    assert_eq!(drain(&mut rd), "reload\nreload\n");
    assert_eq!(a.panel_focus, Some(3), "the focus stays on its line");

    // the value comes from the published state: on, with the CPU point of the GA36
    press(&mut a, Action::B);
    fs::write(&state, format!("{base}overclock card on\noverclock_points cpu=1344000\n")).unwrap();
    a.read_energy();
    assert!(a.energy.overclock && a.energy.oc_point);

    // the three languages: the label, the note of the focused line, nothing cut; with the
    // image's Roboto the label and the longest value (es "Desactivado") fit one line of the
    // panel (the prototype's row is 311.1 px wide)
    let mut roboto = lume_ui::font::Font::bundled();
    let texts = |lang: &str| lume_ui::i18n::Texts::load(&repo().join("aports/lume-launcher-data/files/usr/share/lume/i18n"), lang);
    for (lang, label, off, note) in [
        ("en", "Overclock", "Off", "More performance in games, more heat and less battery."),
        ("pt", "Overclock", "Desligado", "Mais desempenho nos jogos, mais calor e menos bateria."),
        ("es", "Overclock", "Desactivado", "Más rendimiento en los juegos, más calor y menos batería."),
    ] {
        let tx = texts(lang);
        assert_eq!(tx.get("oclock"), label);
        assert_eq!(tx.get("oclock_note"), note, "{lang}");
        assert_eq!(tx.get("off"), off, "{lang}");
        a.settings.language = lang.into();
        a.texts = tx;
        a.energy.overclock = false;
        a.panel_focus = Some(3);
        let mut canvas = FakeCanvas::new(640, 480);
        a.draw(&mut canvas);
        assert!(canvas.has_text(label) && canvas.has_text(off), "{lang}: {:?}", canvas.texts);
        // the stand-in's 0.55 em a character is wider than Roboto (the older "Desligamento
        // automático" line is cut by it), so the new line alone is checked without the font
        assert!(!canvas.clipped.iter().any(|t| t.contains("Overclock") || t.contains(note)), "cut in {lang}: {:?}", canvas.clipped);
        if let Some(f) = roboto.as_mut() {
            let (w_label, w_off) = (f.width(label, 16.8), f.width(off, 16.8));
            eprintln!("overclock row {lang}: label {w_label} px + value {w_off} px = {} px of 311", w_label + w_off);
            assert!(w_label + w_off < 311, "{lang}: {w_label} + {w_off}");
            for f in [None, Some(0), Some(1), Some(2), Some(3)] {
                a.panel_focus = f;
                let mut canvas = FakeCanvas::new(640, 480);
                a.draw(&mut canvas);
                assert!(canvas.clipped.is_empty(), "cut in {lang} at {f:?}: {:?}", canvas.clipped);
            }
        }
    }
}

/// The game's "Overclock" row (overclock-and-factory-settings 6.4): the last row of the game's
/// Settings, for a libretro core and a native runner alike, only when `power.state` publishes
/// `overclock_points`. Default -> On -> Off writes or removes the card's `overclock_game <key>`
/// line (the key `lume-run` sends) and sends one `reload`, with no dialog; Default shows the
/// Energy panel's value.
#[test]
fn game_settings_overclock_row() {
    let c = card("game-oc", 3, false);
    let (fifo, mut rd) = power_fifo(&c);
    let state = c.root.join("power.state");
    let conf = c.root.join("storage/system/lume/power.conf");
    let base = "version 1\nbattery default warn=10 critical=5\nshutdown off\ncharge default limit=80 cap=on\ncharge_pause on\n";
    let mut a = app(&c, FakeSystem::default());
    a.power_fifo = fifo;
    a.power_state = state.clone();

    // no published state, then a state without a point (the vm): the row is not there
    go_system(&mut a, "snes"); // snes: a libretro core
    press(&mut a, Action::A);
    open_game_settings(&mut a);
    let mut cv = FakeCanvas::new(640, 480);
    a.draw(&mut cv);
    assert!(cv.has_text("Emulator") && cv.has_text("Aspect") && !cv.has_text("Overclock"), "{:?}", cv.texts);
    press(&mut a, Action::B);
    press(&mut a, Action::B);
    fs::write(&state, base).unwrap();
    open_game_settings(&mut a);
    a.draw(&mut cv);
    assert!(!cv.texts.iter().any(|(t, _)| t.contains("Overclock")));
    press(&mut a, Action::B);
    press(&mut a, Action::B);

    // a point: the row is the fifth (Emulator, Aspect, Smoothing, Screen lines, Overclock), Default (Off)
    fs::write(&state, format!("{base}overclock default off\noverclock_points gpu=520000000\n")).unwrap();
    open_game_settings(&mut a);
    for _ in 0..4 {
        press(&mut a, Action::Down);
    }
    let mut cv = FakeCanvas::new(640, 480);
    a.draw(&mut cv);
    assert!(cv.has_text("Overclock") && cv.has_text("‹ Default (Off) ›"), "{:?}", cv.texts);
    let g = a.grid.as_ref().unwrap().items[0];
    let key = lume_core::power::game_key_of("snes", a.lib.path(g));
    // the key is the one lume-run sends for "./Game 0000.sfc" under ROMS/roms/
    assert_eq!(key, lume_core::power::game_key("/storage/roms/snes/Game 0000.sfc"));
    let _ = drain(&mut rd);
    // A: Default -> On (a line for this game, one reload, still in the Settings)
    press(&mut a, Action::A);
    assert_eq!(fs::read_to_string(&conf).unwrap(), format!("overclock_game {key} on\n"));
    assert_eq!(drain(&mut rd), "reload\n");
    assert!(a.overlay_open());
    let mut cv = FakeCanvas::new(640, 480);
    a.draw(&mut cv);
    assert!(cv.has_text("‹ On ›"), "the game's own value, no Default: {:?}", cv.texts);
    // -> Off, then back to Default: the line goes away and the Default shows the global value
    press(&mut a, Action::Right);
    assert_eq!(fs::read_to_string(&conf).unwrap(), format!("overclock_game {key} off\n"));
    press(&mut a, Action::Right);
    assert_eq!(fs::read_to_string(&conf).unwrap(), "");
    assert_eq!(drain(&mut rd), "reload\nreload\n");
    // ◀ goes the other way round: Default -> Off
    press(&mut a, Action::Left);
    assert_eq!(fs::read_to_string(&conf).unwrap(), format!("overclock_game {key} off\n"));
    // the game's choice is the game's: another game of the console has none
    press(&mut a, Action::B);
    press(&mut a, Action::B);
    press(&mut a, Action::Right);
    open_game_settings(&mut a);
    for _ in 0..4 {
        press(&mut a, Action::Down);
    }
    let mut cv = FakeCanvas::new(640, 480);
    a.draw(&mut cv);
    assert!(cv.has_text("‹ Default (Off) ›"), "{:?}", cv.texts);
    // the global mode on (the card's value wins in the state): the Default says so
    press(&mut a, Action::B);
    press(&mut a, Action::B);
    fs::write(&state, format!("{base}overclock card on\noverclock_points gpu=520000000\n")).unwrap();
    open_game_settings(&mut a);
    for _ in 0..4 {
        press(&mut a, Action::Down);
    }
    let mut cv = FakeCanvas::new(640, 480);
    a.draw(&mut cv);
    assert!(cv.has_text("‹ Default (On) ›"), "{:?}", cv.texts);

    // a native runner (ports) has no Aspect or Smoothing and still has the row, after Emulator
    go_back(&mut a);
    go_system(&mut a, "ports");
    press(&mut a, Action::A);
    open_game_settings(&mut a);
    press(&mut a, Action::Down);
    let mut cv = FakeCanvas::new(640, 480);
    a.draw(&mut cv);
    assert!(!cv.has_text("Aspect") && !cv.has_text("Smoothing") && !cv.has_text("Screen lines"));
    assert!(cv.has_text("Overclock") && cv.has_text("‹ Default (On) ›"), "{:?}", cv.texts);
    let g = a.grid.as_ref().unwrap().items[0];
    let pkey = lume_core::power::game_key_of("ports", a.lib.path(g));
    press(&mut a, Action::Right);
    assert_eq!(fs::read_to_string(&conf).unwrap(), format!("overclock_game {key} off\noverclock_game {pkey} on\n"));
}

/// Overclock by console (overclock-and-factory-settings 9.2): the row of the console options
/// writes `overclock_system <id>`; its "Default" is the image's line of that console (the PSP
/// and the N64 come on), else the Energy panel's value, and a game follows its console.
#[test]
fn console_overclock_row_follows_the_image_and_the_game_follows_it() {
    let c = card("console-oc", 3, false);
    let (fifo, mut rd) = power_fifo(&c);
    let state = c.root.join("power.state");
    let conf = c.root.join("storage/system/lume/power.conf");
    let image = c.root.join("power-image");
    fs::create_dir_all(&image).unwrap();
    fs::write(image.join("ga36.conf"), "overclock off\noverclock_system snes on\n").unwrap();
    fs::write(&state, "version 1\nconsole ga36\nbattery default warn=10 critical=5\noverclock image off\noverclock_points cpu=1344000\n").unwrap();
    let mut a = app(&c, FakeSystem::default());
    a.power_fifo = fifo;
    a.power_state = state;
    a.power_image = image;
    let saved = || fs::read_to_string(&conf).unwrap();

    go_system(&mut a, "snes"); // snes: on in this image
    press(&mut a, Action::A);
    press(&mut a, Action::Y);
    for _ in 0..4 {
        press(&mut a, Action::Down); // Emulator, Aspect, Smoothing, Screen lines, Overclock
    }
    let cv = draw_texts(&mut a);
    assert!(cv.has_text("Overclock") && cv.has_text("‹ Default (On) ›"), "{:?}", cv.texts);
    let _ = drain(&mut rd);
    press(&mut a, Action::Left); // Default -> Off
    assert_eq!(saved(), "overclock_system snes off\n");
    assert_eq!(drain(&mut rd), "reload\n");
    assert!(draw_texts(&mut a).has_text("‹ Off ›"));
    press(&mut a, Action::B);

    // the game follows its console: off now, on again with the console back to "Default"
    open_game_settings(&mut a);
    for _ in 0..4 {
        press(&mut a, Action::Down);
    }
    assert!(draw_texts(&mut a).has_text("‹ Default (Off) ›"));
    press(&mut a, Action::B);
    press(&mut a, Action::B);
    press(&mut a, Action::Y);
    for _ in 0..4 {
        press(&mut a, Action::Down);
    }
    press(&mut a, Action::Right); // Off -> Default
    assert_eq!(saved(), "");
    press(&mut a, Action::B);
    open_game_settings(&mut a);
    for _ in 0..4 {
        press(&mut a, Action::Down);
    }
    assert!(draw_texts(&mut a).has_text("‹ Default (On) ›"));
    go_back(&mut a);

    // a console the image does not turn on: the global value
    go_system(&mut a, "ports");
    press(&mut a, Action::A);
    press(&mut a, Action::Y);
    press(&mut a, Action::Down);
    assert!(draw_texts(&mut a).has_text("‹ Default (Off) ›"));
}

/// The row's texts in the three languages (the approved table): the label, the three values,
/// and "Default (value)", nothing of this row cut (the Emulator row's long core id is the
/// sheet's own, older cut). With Roboto the widths are measured too, with the widest value.
#[test]
fn game_settings_overclock_row_in_three_languages() {
    let c = card("game-oc-lang", 1, false);
    let state = c.root.join("power.state");
    fs::write(
        &state,
        "version 1\nbattery default warn=10 critical=5\nshutdown off\ncharge default limit=80 cap=on\ncharge_pause on\noverclock card on\noverclock_points cpu=1344000\n",
    )
    .unwrap();
    let mut a = app(&c, FakeSystem::default());
    a.power_state = state;
    go_system(&mut a, "snes");
    press(&mut a, Action::A);
    open_game_settings(&mut a);
    for _ in 0..4 {
        press(&mut a, Action::Down);
    }
    let mut roboto = lume_ui::font::Font::bundled();
    let texts = |lang: &str| lume_ui::i18n::Texts::load(&repo().join("aports/lume-launcher-data/files/usr/share/lume/i18n"), lang);
    for (lang, default, on, off) in [
        ("en", "Default", "On", "Off"),
        ("pt", "Padrão", "Ligado", "Desligado"),
        ("es", "Predet.", "Activado", "Desactivado"),
    ] {
        let tx = texts(lang);
        assert_eq!((tx.get("default"), tx.get("on"), tx.get("off"), tx.get("oclock")), (default, on, off, "Overclock"), "{lang}");
        a.settings.language = lang.into();
        a.texts = tx;
        let mut canvas = FakeCanvas::new(640, 480);
        a.draw(&mut canvas);
        assert!(canvas.has_text("Overclock"), "{lang}: {:?}", canvas.texts);
        assert!(canvas.has_text(&format!("‹ {default} ({on}) ›")), "{lang}: {:?}", canvas.texts);
        assert!(!canvas.clipped.iter().any(|t| t.contains("Overclock") || t.contains(default)), "cut in {lang}: {:?}", canvas.clipped);
        if let Some(f) = roboto.as_mut() {
            // the widest value: "Default (Off)", with the arrows, beside the label (the sheet's row
            // is 372.8 px; the label starts 16 px in and the value ends 16 px before the edge)
            let label = f.width("Overclock", 20.0);
            let value = f.width(&format!("‹ {default} ({off}) ›"), 17.0);
            eprintln!("game overclock row {lang}: label {label} px + value {value} px of 340");
            assert!(label + value < 340, "{lang}: {label} + {value}");
            // (the Emulator row above is left out: its value, the long core id, is what the sheet cuts)
            let own = format!("{default} ({on})");
            assert!(!canvas.clipped.iter().any(|t| t.contains("Overclock") || t.contains(&own)), "cut in {lang}: {:?}", canvas.clipped);
        }
    }
}

#[test]
fn idle_dims_without_saving_and_the_first_button_is_consumed() {
    let c = card("idle", 3, false);
    let (fifo, mut rd) = power_fifo(&c);
    let mut a = app(&c, FakeSystem { bri: 80, ..Default::default() });
    a.power_fifo = fifo;
    // default: 120 s, one wake-up at the end of the timer; the screen itself asks for none
    let d = a.idle_wait().expect("idle timer");
    assert!(d <= Duration::from_secs(120) && d > Duration::from_secs(100), "{d:?}");
    assert_eq!(a.wait(), None);
    // before the time is up a Tick does nothing and draws nothing
    assert!(!a.handle(Ev::Tick));
    assert!(!a.idle && a.sys.bri == 80);
    // the first screen and the return from the idle state tell the service `menu`
    a.announce_menu();
    assert_eq!(drain(&mut rd), "menu\n");
    // time up: dimmed to 10%, `idle` sent, the saved brightness untouched, no more timer
    a.idle_after = Some(Duration::ZERO);
    a.handle(Ev::Tick);
    assert!(a.idle);
    assert_eq!(a.sys.bri, 10);
    assert_eq!(a.sys.saved_bri, None, "the dimming is never saved");
    assert!(!card_settings_written(&c), "no settings file written");
    assert_eq!(drain(&mut rd), "idle\n");
    assert_eq!(a.idle_wait(), None);
    // the first button brings the light back, tells `menu` and does nothing else
    let focus = a.dock_focus;
    assert!(!a.handle(Ev::Input(Action::Right, false)));
    assert_eq!(a.dock_focus, focus, "the button is consumed");
    assert!(!a.idle);
    assert_eq!(a.sys.bri, 80);
    assert_eq!(drain(&mut rd), "menu\n");
    // the next button works, and restarts the timer
    a.idle_after = Some(Duration::from_secs(120));
    press(&mut a, Action::Right);
    assert_ne!(a.dock_focus, focus);
    assert!(a.idle_wait().unwrap() > Duration::from_secs(100));
    // a user brightness below 10% is kept as it is
    a.sys.bri = 4;
    a.idle_after = Some(Duration::ZERO);
    a.handle(Ev::Tick);
    assert_eq!(a.sys.bri, 4);
    // the Fn + volume brightness key is a first button too (the daemon already moved the light)
    a.sys.bri = 15;
    assert!(!a.handle(Ev::Brightness(15)));
    assert!(!a.idle);
    assert_eq!(a.sys.bri, 4, "the user's level is put back");
    assert_eq!(a.brightness_bar, None, "and the key does nothing else");
    let _ = drain(&mut rd);
    // `idle after=0` switches it off
    a.idle_after = None;
    assert_eq!(a.idle_wait(), None);
    a.handle(Ev::Tick);
    assert!(!a.idle);
}

/// The launcher dimmed (idle), with the suspension's request folder inside the test card.
fn idle_app(c: &Card, sys: FakeSystem) -> App<FakeSystem> {
    let mut a = app(c, sys);
    a.power_fifo = c.root.join("no-power");
    a.sleep_dir = c.root.join("sleep");
    fs::create_dir_all(&a.sleep_dir).unwrap();
    a.idle_after = Some(Duration::ZERO);
    a.handle(Ev::Tick);
    assert!(a.idle);
    a
}

/// "Suspend when idle" (launcher-adjustments 18.2): counted from the idle state, the same request
/// file as the power button's tap, once; any button before it starts over.
#[test]
fn idle_launcher_asks_for_the_suspension_once_after_the_chosen_time() {
    let c = card("idle-suspend", 3, false);
    let mut a = idle_app(&c, FakeSystem { bri: 80, ..Default::default() });
    let asked = c.root.join("sleep/suspend");
    // from the factory: on, 5 min after the idle state, one timeout of the main loop
    let d = a.suspend_wait().expect("the suspension's timer");
    assert!(d <= Duration::from_secs(300) && d > Duration::from_secs(290), "{d:?}");
    a.handle(Ev::Tick);
    assert!(!asked.exists(), "not before the time");
    // a button before it: the light is back, nothing pending, and the next idle state counts anew
    a.handle(Ev::Input(Action::Down, false));
    assert!(!a.idle && a.suspend_wait().is_none());
    a.handle(Ev::Tick);
    assert!(a.idle && a.suspend_wait().unwrap() > Duration::from_secs(290));
    // the time is up: one request, nothing drawn, no more timer
    a.suspend_at = Some(Instant::now());
    assert!(!a.handle(Ev::Tick));
    assert!(asked.exists());
    assert_eq!(a.suspend_wait(), None);
    fs::remove_file(&asked).unwrap();
    a.handle(Ev::Tick);
    assert!(!asked.exists(), "asked once in each idle state");
    // the suspension and the wake by the power button: the light and the timers are back
    use lume_core::sleep::Notice;
    a.handle(Ev::Sleep(Notice::Suspend(1)));
    assert_eq!((a.suspend_reply.take(), a.suspend_wait()), (Some(1), None));
    assert_eq!(a.sys.bri, 10);
    a.idle_after = Some(Duration::from_secs(120));
    assert!(a.handle(Ev::Sleep(Notice::Resume(1))), "one redraw");
    assert!(!a.idle && a.sys.bri == 80 && a.idle_wait().unwrap() > Duration::from_secs(100));
}

#[test]
fn idle_suspension_waits_for_the_pc_cable_and_a_long_task_and_never_comes_when_off() {
    let c = card("idle-suspend-held", 3, false);
    let asked = c.root.join("sleep/suspend");
    let mut a = idle_app(&c, FakeSystem { bri: 80, pc: true, ..Default::default() });
    let due = |a: &mut App<FakeSystem>| {
        a.suspend_at = Some(Instant::now());
        a.handle(Ev::Tick);
    };
    // a PC on the cable: looked at again a minute later, and asked once it is gone
    due(&mut a);
    assert!(!asked.exists() && a.suspend_wait().unwrap() > Duration::from_secs(50));
    a.sys.pc = false;
    // the lists being rebuilt
    a.updating = Some((1, 4));
    due(&mut a);
    assert!(!asked.exists() && a.suspend_wait().is_some());
    a.updating = None;
    due(&mut a);
    assert!(asked.exists() && a.suspend_wait().is_none());
    fs::remove_file(&asked).unwrap();
    // without lume-sleep (no folder): logged, not asked again and again
    let mut b = idle_app(&c, FakeSystem::default());
    b.sleep_dir = c.root.join("absent");
    due(&mut b);
    assert_eq!(b.suspend_wait(), None);
    // off: dimmed as today, no timer
    let mut b = app(&c, FakeSystem { bri: 80, ..Default::default() });
    b.power_fifo = c.root.join("no-power");
    b.settings.idle_suspend = false;
    b.idle_after = Some(Duration::ZERO);
    b.handle(Ev::Tick);
    assert!(b.idle && b.suspend_wait().is_none());
}

#[test]
fn energy_panel_suspend_lines_save_on_the_card_and_fit_in_every_language() {
    let c = card("energy-suspend", 1, false);
    for lang in ["en", "pt", "es"] {
        let _ = fs::remove_file(c.root.join("storage/system/lume/settings.toml"));
        let mut a = app(&c, FakeSystem::default());
        a.settings.language = lang.into();
        a.texts = lume_ui::i18n::Texts::load(&repo().join("aports/lume-launcher-data/files/usr/share/lume/i18n"), lang);
        a.energy.oc_point = true;
        go_dock(&mut a, DockItem::Settings);
        press(&mut a, Action::A);
        a.settings_focus = a.set_rows().iter().position(|r| *r == SetRow::Energy).unwrap();
        press(&mut a, Action::A);
        let n = a.energy.lines().len();
        let saved = || lume_core::settings::Settings::load(&c.root.join("storage/system/lume/settings.toml"));
        // "Suspend after" is the last line: 5 -> 10 -> 5 -> 30 (◀▶ and A)
        a.panel_focus = Some(n - 1);
        let cv = draw_texts(&mut a);
        assert!(cv.has_text("5 min"), "{lang}");
        press(&mut a, Action::A);
        assert_eq!(saved().suspend_after(), 10);
        press(&mut a, Action::Left);
        press(&mut a, Action::Left);
        assert_eq!(saved().suspend_after(), 30);
        // the switch off: the time stays in its place and the keys do nothing on it
        press(&mut a, Action::Up);
        press(&mut a, Action::A);
        assert!(!saved().idle_suspend);
        let with = draw_texts(&mut a);
        let i = with.texts.iter().position(|(t, _)| t == "30 min").expect("the time still shows");
        assert_eq!(with.text_colors[i], a.theme.color("muted"), "{lang}");
        press(&mut a, Action::Down);
        press(&mut a, Action::Right);
        assert_eq!(saved().suspend_after(), 30, "no effect while off");
        // the panel's longest case fits (the labels with the image's Roboto only: the stand-in
        // is wider, see energy_panel_overclock_line)
        for f in [None, Some(n - 2), Some(n - 1)] {
            for on in [true, false] {
                a.panel_focus = f;
                a.settings.idle_suspend = on;
                let cv = draw_texts(&mut a);
                let panel = cv.fills.iter().find(|(r, col)| *col == a.theme.color("panel_bg") && r.w > 300).map(|(r, _)| *r).unwrap();
                assert!(cv.texts.iter().filter(|(_, r)| r.x > 280 && r.y < 440).all(|(_, r)| r.bottom() <= panel.bottom()), "{lang} {f:?}");
                if std::env::var_os("LUME_FONT").is_some() {
                    assert!(cv.clipped.is_empty(), "{lang} {f:?}: {:?}", cv.clipped);
                }
            }
        }
    }
}

fn card_settings_written(c: &Card) -> bool {
    c.root.join("storage/system/lume/settings.toml").exists()
}

#[test]
fn idle_timeout_comes_from_the_state_then_power_conf_then_120() {
    let d = TestDir::create("lume-ui-idlecfg");
    let (state, conf) = (d.join("power.state"), d.join("power.conf"));
    assert_eq!(lume_ui::app::idle_config(&state, &conf), (120, 10));
    fs::write(&conf, "idle after=45\nbattery warn=8 critical=3\n").unwrap();
    assert_eq!(lume_ui::app::idle_config(&state, &conf), (45, 8));
    fs::write(&conf, "idle after=0\n").unwrap();
    assert_eq!(lume_ui::app::idle_config(&state, &conf), (0, 10));
    // the service's merged state wins (also with the voltage key of game-experience-tuning 14.2)
    // the file of a lume-power from before the contract (no version) is not its state: the card
    fs::write(&state, "idle card after=300\nbattery card warn=12 critical=4 critical_mv=3450\n").unwrap();
    assert_eq!(lume_ui::app::idle_config(&state, &conf), (0, 10));
    fs::write(&state, "version 1\nidle card after=300\nbattery card warn=12 critical=4 critical_mv=3450\n").unwrap();
    assert_eq!(lume_ui::app::idle_config(&state, &conf), (300, 12));
    let _ = fs::remove_dir_all(&d);
}

#[test]
fn low_battery_warning_once_per_discharge() {
    let c = card("lowbat", 3, false);
    let mut a = app(&c, FakeSystem { batt: Some((50, false)), ..Default::default() });
    // the default level: the lume-power default (game-experience-tuning 14.2)
    assert_eq!(a.warn_level, 10);
    let mut canvas = FakeCanvas::new(640, 480);
    a.draw(&mut canvas);
    assert!(!canvas.texts.iter().any(|(t, _)| t.starts_with("Low battery")));
    // above the level: nothing
    a.handle(Ev::Battery(11, false));
    assert_eq!(a.wait(), None, "no toast at 11%");
    // at the level while discharging: the toast, 4 s, with the level
    assert!(a.handle(Ev::Battery(10, false)));
    let mut cv = FakeCanvas::new(640, 480);
    a.draw(&mut cv);
    assert!(cv.has_text("Low battery 10%"), "{:?}", cv.texts);
    let wait = a.wait().expect("toast timer");
    assert!(wait > Duration::from_millis(3500) && wait <= Duration::from_secs(4), "{wait:?}");
    // once: the next readings of the same discharge show nothing new
    a.handle(Ev::Tick);
    assert!(a.handle(Ev::Battery(9, false)), "the level changed: a frame");
    let mut cv = FakeCanvas::new(640, 480);
    a.draw(&mut cv);
    assert!(cv.texts.iter().any(|(t, _)| t == "Low battery 10%"), "still the first toast, not a second one");
    assert!(!cv.texts.iter().any(|(t, _)| t == "Low battery 9%"));
    // charging arms it again; the next discharge at the level warns again
    assert!(a.handle(Ev::Battery(9, true)));
    a.handle(Ev::Battery(9, false));
    let mut cv = FakeCanvas::new(640, 480);
    a.draw(&mut cv);
    assert!(cv.has_text("Low battery 9%"), "{:?}", cv.texts);
    // a level above the limit arms it too
    a.handle(Ev::Battery(30, false));
    a.handle(Ev::Battery(10, false));
    let mut cv = FakeCanvas::new(640, 480);
    a.draw(&mut cv);
    assert!(cv.has_text("Low battery 10%"));
    // the service's level
    let mut b = app(&c, FakeSystem { batt: Some((14, false)), ..Default::default() });
    b.warn_level = 15;
    b.handle(Ev::Battery(14, false));
    let mut cv = FakeCanvas::new(640, 480);
    b.draw(&mut cv);
    assert!(cv.has_text("Low battery 14%"));
    // starting already low shows it from the first frame; charging does not
    let d = app(&c, FakeSystem { batt: Some((3, false)), ..Default::default() });
    assert!(d.wait().is_some());
    let e = app(&c, FakeSystem { batt: Some((3, true)), ..Default::default() });
    assert_eq!(e.wait(), None);
}

#[test]
fn low_battery_texts_in_every_language() {
    let c = card("lowbat-lang", 3, false);
    for (lang, text) in [("pt", "Bateria fraca 5%"), ("es", "Batería baja 5%"), ("en", "Low battery 5%")] {
        let mut a = app(&c, FakeSystem { batt: Some((50, false)), ..Default::default() });
        a.settings.language = lang.into();
        a.texts = lume_ui::i18n::Texts::load(&repo().join("aports/lume-launcher-data/files/usr/share/lume/i18n"), lang);
        a.handle(Ev::Battery(5, false));
        let mut cv = FakeCanvas::new(640, 480);
        a.draw(&mut cv);
        assert!(cv.has_text(text), "{lang}: {:?}", cv.texts);
    }
}

/// The charge mark against the prototype measured at 640x480 (2026-11-17, design-das-telas.md):
/// the bolt 9.5 x 11.5 px at (13.6, 3.4) from the icon's origin, in the text color with a halo
/// in the background color; none when discharging or full; the percent and the icon keep
/// their width. One pixel of rounding allowed.
#[test]
fn charge_mark_matches_the_prototype_ruler() {
    let c = card("bolt", 3, false);
    let mut a = app(&c, FakeSystem { batt: Some((82, true)), ..Default::default() });
    let (fg, bg) = (a.theme.color("fg"), a.theme.color("bg"));
    let mut cv = FakeCanvas::new(640, 480);
    a.draw(&mut cv);
    let body = cv.fills.iter().filter(|(r, col)| *col == fg && r.y < 40 && r.x > 500).map(|(r, _)| *r).max_by_key(|r| r.w * r.h).unwrap();
    let inside = |r: &lume_ui::canvas::Rect| r.x > body.x && r.right() < body.right() && r.y > body.y && r.bottom() < body.bottom();
    let bolt = cv.fills.iter().filter(|(r, col)| *col == fg && inside(r) && r.h > 9 && r.w < 12).map(|(r, _)| *r).next().expect("the bolt");
    // the icon's origin is the body's left edge less 0.2 unit (1 unit = 19.2 * 0.95 / 14 px)
    let u = 19.2 * 0.95 / 14.0;
    let (ox, oy) = (body.x as f32 - 0.2 * u, body.y as f32 - 0.2 * u);
    let near = |a: f32, b: f32| (a - b).abs() <= 1.0;
    assert!(near(bolt.x as f32 - ox, 13.6) && near(bolt.y as f32 - oy, 3.4), "{bolt:?} body {body:?}");
    assert!(near(bolt.w as f32, 9.5) && near(bolt.h as f32, 11.5), "{bolt:?}");
    // the halo: the background color around it, a little larger (1.1 unit stroke)
    let halo = cv.fills.iter().filter(|(r, col)| *col == bg && inside(r) && r.w > bolt.w && r.h > bolt.h && r.w < 14).map(|(r, _)| *r).last().expect("the halo");
    assert!(halo.x < bolt.x && halo.y < bolt.y && halo.right() > bolt.right() && halo.bottom() > bolt.bottom(), "{halo:?} around {bolt:?}");
    assert!(near(halo.w as f32 - bolt.w as f32, 1.1 * u) && near(halo.h as f32 - bolt.h as f32, 1.1 * u), "{halo:?}");
    let pct = cv.texts.iter().find(|(t, _)| t == "82%").unwrap().1;
    // discharging and full: no bolt, and the text and the icon stay where they were
    for charging in [false] {
        a.battery = Some((82, charging));
        let mut cv2 = FakeCanvas::new(640, 480);
        a.draw(&mut cv2);
        assert_eq!(cv2.texts.iter().find(|(t, _)| t == "82%").unwrap().1, pct, "the text does not move");
        let b2 = cv2.fills.iter().filter(|(r, col)| *col == fg && r.y < 40 && r.x > 500).map(|(r, _)| *r).max_by_key(|r| r.w * r.h).unwrap();
        assert_eq!(b2, body, "the icon does not move");
        assert!(!cv2.fills.iter().any(|(r, col)| *col == fg && inside(r) && r.h > 9 && r.w < 12), "no bolt");
    }
    a.battery = Some((100, false));
    let mut cv3 = FakeCanvas::new(640, 480);
    a.draw(&mut cv3);
    assert!(!cv3.fills.iter().any(|(r, col)| *col == fg && r.w < 12 && r.h > 9 && r.y < 40 && r.x > 500 && r.w > 8), "full: no bolt");
}

#[test]
fn layouts_fit_three_resolutions() {
    let c = card("layout", 50, false);
    for (w, h) in [(640, 480), (854, 480), (720, 720)] {
        let mut a = app(&c, FakeSystem::default());
        let mut canvas = FakeCanvas::new(w, h);
        go_system(&mut a, "snes");
        press(&mut a, Action::A);
        a.draw(&mut canvas);
        let screen = lume_ui::canvas::Rect::new(0, 0, w, h);
        assert!(canvas.fills.iter().all(|(r, _)| screen.contains(r)), "{w}x{h}");
        if (w, h) == (720, 720) {
            assert!(a.rows > 2, "a square screen gets more rows");
        }
        // the search screen: every key on screen and no key label cut
        press(&mut a, Action::X);
        a.draw(&mut canvas);
        assert!(canvas.fills.iter().all(|(r, _)| screen.contains(r)), "search {w}x{h}");
        assert!(canvas.clipped.is_empty(), "search {w}x{h}: cut {:?}", canvas.clipped);
        let _ = canvas.size();
    }
}

// ---- the button order of the Nintendo layout (launcher-adjustments 15.8) ----

#[test]
fn hints_follow_the_nintendo_layout_b_left_of_a() {
    use lume_ui::app::order_hints;
    let h = |v: &[&'static str]| v.iter().map(|b| (*b, b.to_string())).collect::<Vec<_>>();
    let keys = |v: Vec<(&'static str, String)>| v.into_iter().map(|(b, _)| b).collect::<Vec<&'static str>>();
    // arrows, Fn and the others first, as they came; then Y, X, B, A
    assert_eq!(keys(order_hints(&h(&["◀▶", "A", "B"]))), ["◀▶", "B", "A"]);
    assert_eq!(keys(order_hints(&h(&["A", "X", "B", "Y", "▲▼"]))), ["▲▼", "Y", "X", "B", "A"]);
    assert_eq!(keys(order_hints(&h(&["◀▶", "A", "Fn"]))), ["◀▶", "Fn", "A"]);
    // on a real screen: the list's footer has B before A
    let c = card("hint-order", 3, false);
    let mut a = app(&c, FakeSystem::default());
    go_dock(&mut a, DockItem::Settings);
    press(&mut a, Action::A);
    // (Wi-Fi first, without an adapter here: nothing to open; Language next)
    press(&mut a, Action::Down);
    let cv = draw_texts(&mut a);
    let x = |s: &str| cv.texts.iter().find(|(t, r)| t == s && r.y > 430).map(|(_, r)| r.x).unwrap();
    assert!(x("Back") < x("Open"), "B left of A in the Settings footer");
}

// ---- the clock and "Set the time" (launcher-adjustments 3.3) ----

/// A card whose time was set by a real source (the 3.2 mark), the clock fixed at 14:35.
fn clock_app(c: &Card) -> App<FakeSystem> {
    fs::create_dir_all(c.root.join("storage/system")).unwrap();
    fs::write(c.root.join("storage/system/clock-set"), "manual 1795000000\n").unwrap();
    let mut a = app(c, FakeSystem { batt: Some((82, false)), ..Default::default() });
    a.clock_fixed = Some("14:35".into());
    a
}

fn clock_rect(cv: &FakeCanvas) -> Option<lume_ui::canvas::Rect> {
    cv.texts.iter().find(|(t, r)| t == "14:35" && r.y < 40).map(|(_, r)| *r)
}

#[test]
fn clock_centered_on_every_screen_and_the_left_side_ends_before_it() {
    // position C of 3.1 (the user's choice, 2026-12-02): centered, on the battery's line
    let c = card("clock-place", 3, false);
    let mut a = clock_app(&c);
    let centered = |r: lume_ui::canvas::Rect| (r.x + r.w / 2 - 320).abs() <= 1;
    let cv = draw_texts(&mut a);
    let r = clock_rect(&cv).expect("clock on the Dock");
    let batt = cv.texts.iter().find(|(t, _)| t == "82%").map(|(_, r)| *r).unwrap();
    assert!(centered(r) && r.y == batt.y && (r.h as f32 - 19.2).abs() <= 1.0, "dock {r:?} battery {batt:?}");
    // the game list: the list name where it always was, ending 1 em before the clock
    go_system(&mut a, "snes");
    press(&mut a, Action::A);
    let cv = draw_texts(&mut a);
    let r = clock_rect(&cv).expect("clock on the list");
    assert!(centered(r) && r.y == batt.y, "grid {r:?}");
    let title = cv.texts.iter().find(|(t, tr)| tr.y < 30 && tr.x < 100 && t != "82%").map(|(_, r)| *r).unwrap();
    // (at 1 em, the tiles' left edge, since 2026-12-02)
    assert!(title.x == 16 && title.right() <= r.x - 16, "title {title:?}");
    // the search bar ends before it
    press(&mut a, Action::X);
    let cv = draw_texts(&mut a);
    let r = clock_rect(&cv).expect("clock on the search");
    let bar = cv.fills.iter().find(|(f, col)| *col == a.theme.color("panel_bg_opaque") && f.y < 20 && f.w > 100).map(|(f, _)| *f).unwrap();
    assert!(centered(r) && bar.right() < r.x, "search bar {bar:?} before the clock {r:?}");
    press(&mut a, Action::B);
    press(&mut a, Action::B);
    // the Settings: the title at 1 em on the clock's line, the clock centered
    go_dock(&mut a, DockItem::Settings);
    press(&mut a, Action::A);
    let cv = draw_texts(&mut a);
    let r = clock_rect(&cv).expect("clock on the Settings");
    assert!(centered(r), "settings {r:?}");
    let title = cv.texts.iter().find(|(t, _)| t == "Settings").map(|(_, r)| *r).unwrap();
    assert!(title.x == 16 && title.y == r.y && title.h == r.h && title.right() < r.x, "title {title:?}");
}

#[test]
fn clock_hidden_when_off_or_never_set() {
    let c = card("clock-hide", 3, false);
    // no mark: no clock, the title where it always was, nothing wakes the loop for it
    let mut a = app(&c, FakeSystem::default());
    a.clock_fixed = Some("14:35".into());
    assert!(a.settings.show_clock);
    assert!(clock_rect(&draw_texts(&mut a)).is_none());
    assert_eq!(a.wait(), None);
    // with the mark it shows; "Show clock" off hides it
    let mut a = clock_app(&c);
    assert!(clock_rect(&draw_texts(&mut a)).is_some());
    a.settings.show_clock = false;
    assert!(clock_rect(&draw_texts(&mut a)).is_none());
}

#[test]
fn clock_wakes_the_loop_once_a_minute_and_redraws_on_a_new_minute() {
    let c = card("clock-minute", 3, false);
    let mut a = clock_app(&c);
    a.clock_fixed = None;
    draw_texts(&mut a);
    let w = a.wait().expect("the next minute");
    assert!(w <= Duration::from_millis(60_050) && w > Duration::ZERO, "{w:?}");
    // the same minute: no new frame for the clock
    assert!(!a.handle(Ev::Tick));
    // the text changed (a new minute): a new frame
    a.clock_fixed = Some("00:00".into());
    assert!(a.handle(Ev::Tick));
    draw_texts(&mut a);
    assert!(!a.handle(Ev::Tick));
}

/// The Settings on "Set the time", fields opened.
fn open_set_time(a: &mut App<FakeSystem>) {
    go_dock(a, DockItem::Settings);
    press(a, Action::A);
    a.settings_focus = a.set_rows().iter().position(|r| *r == SetRow::SetTime).unwrap();
    press(a, Action::A);
}

#[test]
fn set_time_item_after_display_with_its_fields() {
    let c = card("settime-fields", 3, false);
    let mut a = app(&c, FakeSystem::default());
    let rows = a.set_rows();
    let i = rows.iter().position(|r| *r == SetRow::SetTime).unwrap();
    assert_eq!(rows[i - 1], SetRow::Display);
    go_dock(&mut a, DockItem::Settings);
    press(&mut a, Action::A);
    a.settings_focus = i;
    let cv = draw_texts(&mut a);
    assert!(cv.has_text("Set the time") && cv.has_text("Date") && cv.has_text("Time") && cv.has_text("A to open"));
    press(&mut a, Action::A);
    let t = a.time_edit.expect("the fields open on A");
    assert_eq!(t.field, 0, "the year first");
    let cv = draw_texts(&mut a);
    assert!(cv.has_text(&t.v[0].to_string()));
    // the note's ▲▼ and ◀▶ are triangles (Roboto has no such glyphs, 16.1): no text drawn
    // holds them, and muted 1 px lines stand just before "change the value"
    assert!(!cv.texts.iter().any(|(s, _)| s.contains(['▲', '▼', '◀', '▶'])), "{:?}", cv.texts);
    let note = cv.texts.iter().find(|(s, _)| s.trim_start().starts_with("change the value")).map(|(_, r)| *r).expect("the note");
    let muted = a.theme.color("muted");
    let arrows = cv.fills.iter().filter(|(r, col)| *col == muted && r.right() <= note.x && r.x >= note.x - 40 && r.y >= note.y && r.bottom() <= note.bottom() + 2).count();
    assert!(arrows >= 8, "two triangles before the note: {arrows}");
    assert!(cv.has_text("Change") && cv.has_text("Field") && cv.has_text("Set time") && cv.has_text("Cancel"));
    // the focused field in a sel_bg box, inside the panel
    let sel = cv.fills.iter().find(|(r, col)| *col == a.theme.color("sel_bg") && r.x > 400 && r.y < 120).map(|(r, _)| *r).expect("focused field");
    assert!(sel.right() <= 610 && sel.h >= 29 && sel.h <= 31, "{sel:?}");
    // B leaves the fields
    press(&mut a, Action::B);
    assert!(a.time_edit.is_none() && a.panel_focus.is_none());
}

#[test]
fn set_time_keys_wrap_clamp_and_follow_the_month() {
    use lume_ui::app::TimeEdit;
    let mut t = TimeEdit { v: [2026, 1, 31, 23, 59], field: 0 };
    t.change(1000);
    assert_eq!(t.v[0], 2099, "the year stops at 2099");
    t.change(-1000);
    assert_eq!(t.v[0], 2025, "and at 2025");
    t.v[0] = 2028;
    t.field = 1;
    t.change(1); // January 31 -> February: the day follows (2028 is a leap year)
    assert_eq!((t.v[1], t.v[2]), (2, 29));
    t.change(-2); // February -> December, wrapping
    assert_eq!(t.v[1], 12);
    t.field = 3;
    t.change(1);
    assert_eq!(t.v[3], 0, "the hour wraps");
    t.field = 4;
    t.change(1);
    assert_eq!(t.v[4], 0, "the minute wraps");
    assert_eq!(t.jump(), 10);
    t.field = 2;
    t.v[2] = 31;
    t.change(1);
    assert_eq!(t.v[2], 1, "the day wraps in its month");
    assert_eq!(TimeEdit { v: [2026, 12, 2, 21, 40], field: 0 }.text(), "2026-12-02  21:40");
    // the local time back from the fields
    let e = TimeEdit { v: [2026, 12, 2, 21, 40], field: 0 }.epoch().unwrap();
    assert_eq!(TimeEdit::at(e as i64).v, [2026, 12, 2, 21, 40]);
}

#[test]
fn set_time_asks_then_requests_and_shows_the_answer() {
    let c = card("settime-request", 3, false);
    let mut a = app(&c, FakeSystem::default());
    let run = c.root.join("clockrun");
    let mut asked = clock_service(&run);
    a.clock_run = run.clone();
    open_set_time(&mut a);
    a.time_edit = Some(lume_ui::app::TimeEdit { v: [2026, 12, 2, 21, 40], field: 4 });
    // ▲ on the minute, ◀ to the hour, ▼: 20:41
    press(&mut a, Action::Up);
    press(&mut a, Action::Left);
    press(&mut a, Action::Down);
    assert_eq!(a.time_edit.unwrap().v, [2026, 12, 2, 20, 41]);
    // R1 jumps the hour by 6
    press(&mut a, Action::R1);
    assert_eq!(a.time_edit.unwrap().v[3], 2);
    press(&mut a, Action::L1);
    // A: the vertical confirmation, Cancel focused, the new date and time under the title
    press(&mut a, Action::A);
    let cv = draw_texts(&mut a);
    assert!(cv.has_text("2026-12-02  20:41") && cv.has_text("Set time") && cv.has_text("Cancel"));
    // Cancel: back to the fields as they were, nothing written
    press(&mut a, Action::A);
    assert_eq!(a.time_edit.unwrap().v, [2026, 12, 2, 20, 41]);
    assert_eq!(drain(&mut asked), "");
    assert!(!draw_texts(&mut a).has_text("System menu"));
    // Up, A: the request with the epoch of the fields, one line of the FIFO
    press(&mut a, Action::A);
    press(&mut a, Action::Up);
    press(&mut a, Action::A);
    let want = lume_ui::app::TimeEdit { v: [2026, 12, 2, 20, 41], field: 0 }.epoch().unwrap();
    assert_eq!(drain(&mut asked), format!("set {want}\n"));
    assert!(a.time_edit.is_none() && a.panel_focus.is_none(), "back on the list");
    assert!(a.wait().is_some_and(|w| w <= Duration::from_millis(1000)), "waiting for the answer");
    // the answer of an earlier request is not this one's
    fs::write(run.join("state"), format!("version 1\nresult {} ok\npid {}\n", want - 60, std::process::id())).unwrap();
    assert!(!a.handle(Ev::Tick));
    // the service answers: the toast, the mark read, the clock appears
    fs::write(run.join("state"), format!("version 1\nresult {want} ok\npid {}\n", std::process::id())).unwrap();
    fs::write(c.root.join("storage/system/clock-set"), format!("manual {want}\n")).unwrap();
    assert!(!a.start_live);
    assert!(a.handle(Ev::Tick));
    assert!(a.start_live, "the games that live by the clock catch up");
    a.clock_fixed = Some("14:35".into());
    let cv = draw_texts(&mut a);
    assert!(cv.has_text("Time set") && clock_rect(&cv).is_some());
}

#[test]
fn set_time_without_the_service_or_refused_says_so() {
    let c = card("settime-fail", 3, false);
    let mut a = app(&c, FakeSystem::default());
    // no service (no FIFO, nothing made): the request is not sent, the failure is said at once
    a.clock_run = c.root.join("no-service");
    open_set_time(&mut a);
    press(&mut a, Action::A);
    press(&mut a, Action::Up);
    press(&mut a, Action::A);
    assert!(draw_texts(&mut a).has_text("The time could not be set"));
    assert!(a.time_edit.is_some(), "the fields stay");
    assert!(!c.root.join("no-service").exists());
    // refused by the service
    let run = c.root.join("clockrun");
    let mut asked = clock_service(&run);
    a.clock_run = run.clone();
    press(&mut a, Action::A);
    press(&mut a, Action::Up);
    press(&mut a, Action::A);
    let line = drain(&mut asked);
    let want: u64 = line.strip_prefix("set ").and_then(|n| n.trim().parse().ok()).unwrap_or_else(|| panic!("{line:?}"));
    fs::write(run.join("state"), format!("version 1\nresult {want} fail before the build date\npid {}\n", std::process::id())).unwrap();
    assert!(a.handle(Ev::Tick));
    assert!(draw_texts(&mut a).has_text("The time could not be set"));
}

/// lume-clock running in `dir`: its request FIFO `cmd` and a reader of what the launcher writes.
fn clock_service(dir: &Path) -> fs::File {
    use std::os::unix::ffi::OsStrExt;
    use std::os::unix::fs::OpenOptionsExt;
    fs::create_dir_all(dir).unwrap();
    let p = dir.join("cmd");
    let cp = std::ffi::CString::new(p.as_os_str().as_bytes()).unwrap();
    assert_eq!(unsafe { libc::mkfifo(cp.as_ptr(), 0o620) }, 0);
    fs::OpenOptions::new().read(true).custom_flags(libc::O_NONBLOCK).open(&p).unwrap()
}

// ---- the full RetroArch menu in Games (launcher-adjustments 8.2 and 8.4, approved 2026-12-19) ----

/// The Settings on Games with its panel entered, the focus on "Full menu", in `lang`.
fn open_full_menu(c: &Card, lang: &str) -> App<FakeSystem> {
    let mut a = lang_app(c, lang);
    go_dock(&mut a, DockItem::Settings);
    press(&mut a, Action::A);
    a.settings_focus = a.set_rows().len() - 1;
    assert_eq!(a.set_rows()[a.settings_focus], SetRow::Games);
    press(&mut a, Action::A);
    press(&mut a, Action::Down);
    assert_eq!(a.panel_focus, Some(1));
    a
}

fn settings_file(c: &Card) -> String {
    fs::read_to_string(c.root.join("storage/system/lume/settings.toml")).unwrap_or_default()
}

/// The texts of the confirmation of turning it on, in each language: the title, the three items
/// of the warning, "Also unlocks:" and the two approved extras, the action.
const ADV_CONFIRM: [(&str, [&str; 8]); 3] = [
    ("en", ["Turn on the full RetroArch menu?", "Full RetroArch menu during a game, by Fn+B.",
            "A wrong change in RetroArch affects every game.", "Takes effect from the next game.",
            "Also unlocks:", "\"Open RetroArch\" in Games", "RetroArch notifications", "Turn on"]),
    ("pt", ["Ligar o menu completo do RetroArch?", "Menu completo do RetroArch durante o jogo, pelo Fn+B.",
            "Uma mudança errada no RetroArch afeta todos os jogos.", "Vale a partir do próximo jogo.",
            "Também libera:", "\"Abrir o RetroArch\" em Games", "Avisos do RetroArch", "Ligar"]),
    ("es", ["¿Activar el menú completo de RetroArch?", "Menú completo de RetroArch durante el juego, con Fn+B.",
            "Un cambio erróneo en RetroArch afecta a todos los juegos.", "Se aplica desde el próximo juego.",
            "También libera:", "\"Abrir RetroArch\" en Juegos", "Avisos de RetroArch", "Activar"]),
];

/// The texts of the last frame joined in drawing order (wrapped lines come back together).
fn joined(cv: &FakeCanvas) -> String {
    cv.texts.iter().map(|(t, _)| t.as_str()).collect::<Vec<_>>().join(" ")
}

#[test]
fn full_menu_line_is_off_from_the_factory_and_fits_in_every_language() {
    let c = card("adv-panel", 3, false);
    for (lang, label, off, note) in [
        ("en", "Full menu", "Off", "During a game, the RetroArch menu is hidden. Takes effect from the next game."),
        ("pt", "Menu completo", "Desligado", "Durante o jogo, o menu do RetroArch fica escondido. Vale a partir do próximo jogo."),
        ("es", "Menú completo", "Desactivado", "Durante el juego, el menú de RetroArch queda oculto. Se aplica desde el próximo juego."),
    ] {
        let mut a = open_full_menu(&c, lang);
        assert!(!a.settings.advanced_mode, "off from the factory");
        assert_eq!(a.panel_rows(SetRow::Games).len(), 2, "no Open RetroArch while off");
        let cv = draw_texts(&mut a);
        let at = |s: &str| cv.texts.iter().find(|(t, r)| t == s && r.x > 280).map(|(_, r)| *r).unwrap_or_else(|| panic!("{lang}: {s}"));
        assert_eq!(at(label).y, at(off).y, "{lang}: the name and the value in one line");
        assert!(joined(&cv).contains(note), "{lang}: {}", joined(&cv));
        assert!(cv.clipped.is_empty(), "{lang}: {:?}", cv.clipped);
    }
}

#[test]
fn turning_the_full_menu_on_asks_first_and_cancel_or_b_keep_it_off() {
    let c = card("adv-on", 3, false);
    let mut a = open_full_menu(&c, "en");
    press(&mut a, Action::Right); // the confirmation
    let (_, texts) = ADV_CONFIRM[0];
    let cv = draw_texts(&mut a);
    let all = joined(&cv);
    for t in texts {
        assert!(all.contains(t), "{t}: {all}");
    }
    assert!(cv.has_text("Cancel") && !all.contains("decided"), "no placeholder: {all}");
    assert!(!a.settings.advanced_mode && !settings_file(&c).contains("advanced_mode = true"), "asking writes nothing");
    // the focus starts on Cancel; ◀▶ do nothing; A on Cancel: still off, back on the line
    press(&mut a, Action::Left);
    press(&mut a, Action::Right);
    press(&mut a, Action::A);
    assert!(!a.settings.advanced_mode);
    assert_eq!(a.panel_focus, Some(1));
    let cv = draw_texts(&mut a);
    assert!(!cv.has_text(texts[0]) && !cv.has_text("System menu"));
    // A on the line asks too; B keeps it off
    press(&mut a, Action::A);
    assert!(draw_texts(&mut a).has_text(texts[0]));
    press(&mut a, Action::B);
    assert!(!a.settings.advanced_mode && !draw_texts(&mut a).has_text(texts[0]));
    // Up then Down goes back to Cancel
    press(&mut a, Action::A);
    press(&mut a, Action::Up);
    press(&mut a, Action::Down);
    press(&mut a, Action::A);
    assert!(!a.settings.advanced_mode);
    // Up, A: on, saved on the card, the short toast, the focus still on the line
    press(&mut a, Action::A);
    press(&mut a, Action::Up);
    press(&mut a, Action::A);
    assert!(a.settings.advanced_mode);
    assert!(settings_file(&c).lines().any(|l| l == "advanced_mode = true"), "{}", settings_file(&c));
    assert_eq!(a.panel_focus, Some(1));
    let cv = draw_texts(&mut a);
    assert!(cv.has_text("RetroArch menu: full") && cv.has_text("Open RetroArch"));
    assert!(joined(&cv).contains("Full RetroArch menu during a game. Takes effect from the next game."));
    // the list of the Settings does not change; the value survives a restart of the launcher
    assert_eq!(a.set_rows().last(), Some(&SetRow::Games));
    assert!(app(&c, FakeSystem::default()).settings.advanced_mode);
}

#[test]
fn turning_the_full_menu_off_needs_no_confirmation() {
    let c = card("adv-off", 3, false);
    let mut a = open_full_menu(&c, "en");
    for key in [Action::Left, Action::A] {
        a.settings.advanced_mode = true;
        press(&mut a, key);
        assert!(!a.settings.advanced_mode, "{key:?}");
        assert!(settings_file(&c).lines().any(|l| l == "advanced_mode = false"));
        let cv = draw_texts(&mut a);
        assert!(cv.has_text("RetroArch menu: hidden") && !cv.has_text("Cancel") && !cv.has_text("Open RetroArch"));
        assert_eq!((a.panel_focus, a.set_rows()[a.settings_focus]), (Some(1), SetRow::Games), "the focus stays");
    }
    assert!(!app(&c, FakeSystem::default()).settings.advanced_mode);
}

#[test]
fn full_menu_toasts_are_one_short_line_in_every_language() {
    let c = card("adv-toast", 3, false);
    for (lang, on, off) in [("en", "RetroArch menu: full", "RetroArch menu: hidden"), ("pt", "Menu do RetroArch: completo", "Menu do RetroArch: escondido"),
                            ("es", "Menú de RetroArch: completo", "Menú de RetroArch: oculto")] {
        let mut a = open_full_menu(&c, lang);
        a.settings.advanced_mode = false;
        press(&mut a, Action::Right);
        press(&mut a, Action::Up);
        press(&mut a, Action::A);
        let cv = draw_texts(&mut a);
        let r = cv.texts.iter().find(|(t, _)| t == on).map(|(_, r)| *r).unwrap_or_else(|| panic!("{lang}: {on}"));
        assert!(r.w < 320, "{lang}: one line");
        press(&mut a, Action::Left);
        assert!(draw_texts(&mut a).has_text(off), "{lang}: {off}");
    }
}

#[test]
fn advanced_confirmation_matches_the_prototype_ruler() {
    // the ruler of 2026-11-30 (pt, en), with the two approved extras in one line of tags (the
    // prototype had five placeholders in two lines: 29.3 px more)
    let c = card("adv-ruler", 3, false);
    let near = |v: i32, b: f32| (v as f32 - b).abs() <= 1.5;
    for (lang, texts) in ADV_CONFIRM {
        let mut a = open_full_menu(&c, lang);
        press(&mut a, Action::Right);
        let cv = draw_texts(&mut a);
        assert!(cv.clipped.is_empty(), "{lang}: {:?}", cv.clipped);
        let sheet = cv.fills.iter().rev().find(|(r, col)| *col == a.theme.color("panel_bg") && r.w > 500).map(|(r, _)| *r).unwrap();
        // the warning's lines (19.2 px text, 24 px apart) follow the font's widths: 4 in en
        // on the browser's ruler (48 / 24 / 24), 3 with the image's Roboto, more with the
        // tests' stand-in; the ruler's sheet is 339.2 tall with 4 lines and two lines of tags,
        // so the expected height comes from the lines actually drawn (16.1)
        let lines = cv.texts.iter().filter(|(_, r)| r.h == 19 && r.x > 46 && r.y > sheet.y && r.y < sheet.bottom()).count();
        assert!(lines >= 3, "{lang}: one line per item at least {:?}", cv.texts);
        let h = 339.2 - 29.3 + (lines as f32 - 4.0) * 24.0;
        assert!(near(sheet.x, 32.0) && near(sheet.w, 576.0) && near(sheet.h, h), "{lang}: {sheet:?} {:?}", cv.texts);
        assert!(near(sheet.y, (480.0 - h) / 2.0), "{lang}: centered {sheet:?}");
        let t = |s: &str| cv.texts.iter().find(|(x, _)| x == s).map(|(_, r)| *r).unwrap_or_else(|| panic!("{lang}: {s}"));
        let title = t(texts[0]);
        // 28 px with the image's Roboto; the stand-in is wider and shrinks the Spanish title
        let title_h = if lang == "es" { 24..=28 } else { 28..=28 };
        assert!(near(title.x, 46.4) && near(title.y, sheet.y as f32 + 14.4) && title_h.contains(&title.h), "{lang}: {title:?}");
        // the warning 35 px under the title's top, 19.2 px text on 24 px lines, after the mark
        let first = cv.texts.iter().filter(|(_, r)| r.h == 19 && r.y > title.y).map(|(_, r)| *r).min_by_key(|r| r.y).unwrap();
        assert!(near(first.y, title.y as f32 + 35.0 + 0.75) && first.x > 46, "{lang}: {first:?}");
        let marks: Vec<_> = cv.fills.iter().filter(|(r, col)| *col == a.theme.color("accent") && (5..=6).contains(&r.w) && (5..=6).contains(&r.h)).collect();
        assert_eq!(marks.len(), 3, "{lang}: one mark per item");
        // the tags in one line, inside the sheet
        let (ra, notif) = (t(texts[5]), t(texts[6]));
        assert_eq!(ra.y, notif.y, "{lang}");
        assert!(notif.x > ra.x + ra.w && notif.x + notif.w < sheet.right(), "{lang}");
        // the choices: "Turn on" on top, Cancel below with the focus, rows of 39.2 at the end
        let pill = cv.fills.iter().rev().find(|(r, col)| *col == a.theme.color("sel_bg") && r.w > 500).map(|(r, _)| *r).unwrap();
        assert!(near(pill.x, 46.4) && near(pill.w, 547.2) && near(pill.h, 39.2), "{lang}: {pill:?}");
        assert!(near(pill.bottom(), sheet.bottom() as f32 - 14.4), "{lang}: {pill:?} {sheet:?}");
        let (on, cancel) = (t(texts[7]), t(if lang == "en" { "Cancel" } else { "Cancelar" }));
        assert!(near(on.y, pill.y as f32 - 39.2 + 7.6) && near(cancel.y, pill.y as f32 + 7.6), "{lang}: {on:?} {cancel:?}");
        assert!(near(t(texts[4]).y, ra.y as f32 - 4.0 - 20.0 + 0.6 - 3.1), "{lang}: Also unlocks over the tags");
    }
}

#[test]
fn open_retroarch_in_games_opens_the_menu_without_a_game() {
    let c = card("adv-ra", 3, false);
    let mut a = open_full_menu(&c, "en");
    a.settings.advanced_mode = true;
    press(&mut a, Action::Down);
    assert_eq!(a.panel_focus, Some(2));
    let cv = draw_texts(&mut a);
    assert!(cv.texts.iter().any(|(t, r)| t == "Open RetroArch" && r.x > 280) && cv.has_text("Open"));
    assert!(joined(&cv).contains("The RetroArch menu without a game: cores, options and controls."));
    // ◀▶ do nothing; A: the menu request, exit 65, and no list update
    press(&mut a, Action::Right);
    assert_eq!(a.exit, None);
    press(&mut a, Action::A);
    assert_eq!(a.exit, Some(Exit::RetroArch));
    assert!(!a.start_update);
    assert_eq!(Exit::RetroArch as i32, 65);
    let launch = fs::read_to_string(c.root.join("run/launch")).unwrap();
    assert!(launch.starts_with("kind=menu\nsystem=-\nrunner=retroarch\n"), "{launch}");
}

// ---- loading screens (launcher-adjustments 5.3) ----

use lume_core::progress::{Bar, Label, Progress, Publisher, Reader, State};
use lume_ui::canvas::Rect;

/// The fake progress of 5.2: published by a real publisher, read back by the launcher's
/// reader of the long tasks.
fn long_task(dir: &Path, task: &str, p: Progress) -> Option<(String, Progress)> {
    fs::create_dir_all(dir).unwrap();
    let mut w = Publisher::with_clock(dir, task, Box::new(|| 4321)).unwrap();
    w.publish(p).unwrap();
    let mut readers: Vec<(&'static str, Reader)> = lume_core::loading::LONG_TASKS.iter().map(|t| (*t, Reader::new(dir, t))).collect();
    let got = lume_ui::loading::running_task(&mut readers);
    fs::remove_file(dir.join(task)).unwrap();
    got
}

fn fill_at(cv: &FakeCanvas, r: Rect) -> Option<lume_ui::canvas::Color> {
    cv.fills.iter().find(|(f, _)| *f == r).map(|(_, c)| *c)
}

/// The text's box centred on x 320 (a centred line of the prototype).
fn centred_at(cv: &FakeCanvas, s: &str, y: i32) -> bool {
    cv.texts.iter().any(|(t, r)| t == s && (r.x + r.w / 2 - 320).abs() <= 1 && (r.y - y).abs() <= 3)
}

#[test]
fn long_tasks_cover_the_launcher_with_the_ruler_of_5_1_in_the_three_themes() {
    // the tasks that have a writer (lume-integration 3.4): the card service's trim and card2, the
    // last one by a counted unit and by bytes; the screen of the lists is the launcher's own
    // (`updating_the_lists_is_the_long_task_screen_by_console_folder`)
    let mut counted = Progress::steps(2, 3, "ld_part").with_title("ld_tcard2");
    counted.label = Label::Unit("ld_part".into());
    let mut trim = Progress::steps(0, 0, "ld_wait").with_title("ld_ttrim");
    trim.bar = Bar::Indet;
    let mut by_bytes = Progress::steps(1, 3, "ld_c2").with_title("ld_tcard2");
    by_bytes.bar = Bar::Bytes;
    by_bytes.bytes = 216_000_000;
    by_bytes.bytes_total = 432_000_000;
    // no title in the file: the task's own
    let untitled = Progress::steps(2, 4, "ld_c2");
    // (the case, task, progress, title, the step line, the number, the bytes line)
    let cases = [
        ("counted", "card2", counted, "Installing on card 2", "Partition 2 of 3", "", ""),
        ("trim", "trim", trim, "Optimizing the card", "Please wait…", "", ""),
        ("bytes", "card2", by_bytes, "Installing on card 2", "Copying the system", "50%", "216 MB of 432 MB"),
        ("untitled", "card2", untitled, "Installing on card 2", "Copying the system", "2/4", ""),
    ];
    let c = card("loading-tasks", 3, false);
    let bar = Rect::new(128, 218, 384, 12);
    for (case, task, p, title, step, num, bytes) in cases {
        let mut rects: Option<Vec<Rect>> = None;
        for theme in ["lume", "material-dark", "material-light"] {
            choose_theme(&c, theme);
            let mut a = app(&c, FakeSystem::default());
            // the indeterminate segment at a fixed phase: the same frame in every theme,
            // however slow the draw (with the real Roboto it drifted 1 or 2 px, 16.1)
            a.indet_phase = Some(0.3);
            // the smooth bar by steps at a fixed uptime (task 16.7): 1.5 s into the step
            // published at 4321
            a.clock_cs = Some(4321 + 150);
            let t = long_task(&c.root.join("progress"), task, p.clone());
            assert_eq!(t.as_ref().map(|(n, _)| n.as_str()), Some(task));
            let published = t.as_ref().unwrap().1.clone();
            assert!(a.handle(Ev::LongTask(t)));
            let cv = draw_texts(&mut a);
            // design-das-telas.md: title at y 160.6 (28 px in its 33.6 line: top 163), bar
            // 128/218.2 384x12, step text from x 128 at y 239.8, number ending at 512, bytes
            // at y 263.8, "Do not turn off the device." at y 310.8
            assert!(centred_at(&cv, title, 163), "{task} {theme}: title {:?}", cv.texts);
            assert_eq!(fill_at(&cv, bar).map(|c| c.a), Some(77), "{task} {theme}: the track, muted at 30%");
            let (txt, r) = cv.texts.iter().find(|(t, _)| t == step).unwrap_or_else(|| panic!("{task}: {step} in {:?}", cv.texts));
            assert_eq!((r.x, r.y), (128, 242), "{task}: {txt}");
            if num.is_empty() {
                assert!(!cv.texts.iter().any(|(_, r)| r.y == 242 && r.x > 300), "{task}: no number");
            } else {
                let (_, r) = cv.texts.iter().find(|(t, _)| t == num).unwrap();
                assert_eq!(r.x + r.w, 512, "{task}: the number ends at x 512");
            }
            if !bytes.is_empty() {
                let (_, r) = cv.texts.iter().find(|(t, _)| t == bytes).unwrap();
                assert_eq!((r.x, r.y), (128, 266));
            }
            assert!(centred_at(&cv, "Do not turn off the device.", 313), "{task}: the note");
            assert!(cv.clipped.is_empty(), "{task}: nothing cut {:?}", cv.clipped);
            // the same rectangles in every theme
            let now: Vec<Rect> = cv.fills.iter().map(|(r, _)| *r).chain(cv.texts.iter().map(|(_, r)| *r)).collect();
            match &rects {
                None => rects = Some(now),
                Some(r) => assert_eq!(r, &now, "{task} {theme}: the theme moved something"),
            }
            // the accent fill by the steps done, or the segment of the indeterminate bar
            let accent = a.theme.color("accent");
            let fills: Vec<&(Rect, lume_ui::canvas::Color)> = cv.fills.iter().filter(|(r, col)| *col == accent && r.y == 218).collect();
            match case {
                "counted" => {
                    // step 2 of 3, smooth (16.7): past 1/3 (x 128 of the bar), short of 2/3
                    let want = (384.0 * published.fill_at("card2", 4321 + 150).unwrap()).round() as i32;
                    assert_eq!(fills[0].0.w, want, "2 of 3 at 1.5 s");
                    assert!(want > 128 && want < 256, "{want}: within the share of step 2");
                    assert!(a.wait().is_some_and(|d| d <= Duration::from_millis(100)), "the bar moves at 10 fps");
                    // later on, the bar moved forward and a tick asks for the frame
                    a.clock_cs = Some(4321 + 250);
                    assert!(a.handle(Ev::Tick), "a smooth frame");
                    let cv = draw_texts(&mut a);
                    let later = cv.fills.iter().find(|(r, col)| *col == accent && r.y == 218).unwrap().0.w;
                    assert!(later > want, "forward: {later} after {want}");
                    assert!(!a.handle(Ev::Tick), "the same uptime: nothing new to draw");
                }
                "bytes" => {
                    assert_eq!(fills[0].0.w, 192, "half the bytes");
                    assert!(a.wait().is_none_or(|d| d >= Duration::from_secs(1)), "bytes move only with the file");
                }
                "trim" => assert!(fills.len() <= 1 && a.wait().is_some_and(|d| d <= Duration::from_millis(33)), "the segment moves at 30 fps"),
                _ => {}
            }
            // while it runs the launcher takes no button
            assert!(!a.handle(Ev::Input(Action::Down, false)));
            assert!(!a.handle(Ev::FnTap));
            assert!(a.handle(Ev::LongTask(None)), "the task ended: the launcher again");
            assert!(!draw_texts(&mut a).has_text(title));
        }
    }
}

#[test]
fn a_long_task_whose_process_died_does_not_hold_the_launcher() {
    let c = card("loading-orphan", 3, false);
    let mut a = app(&c, FakeSystem::default());
    let procs = c.root.join("proc");
    fs::create_dir_all(procs.join("777")).unwrap();
    a.proc_root = procs.clone();
    let mut p = Progress::steps(1, 3, "ld_part").with_title("ld_tcard2");
    p.pid = 777;
    a.handle(Ev::LongTask(Some(("card2".into(), p))));
    assert!(a.wait().is_some_and(|d| d <= Duration::from_secs(2)), "looked at again in 2 s");
    assert!(!a.handle(Ev::Tick) || a.long_task.is_some());
    assert!(a.long_task.is_some());
    fs::remove_dir(procs.join("777")).unwrap();
    assert!(a.handle(Ev::Tick));
    assert!(a.long_task.is_none());
}

#[test]
fn updating_the_lists_is_the_long_task_screen_by_console_folder() {
    let c = card("loading-index", 3, false);
    let mut a = app(&c, FakeSystem::default());
    a.clock_cs = Some(1000);
    a.handle(Ev::Progress(4, 18));
    let cv = draw_texts(&mut a);
    assert!(cv.has_text("Refreshing the lists") && cv.has_text("Folder 5 of 18"), "{:?}", cv.texts);
    assert!(!a.handle(Ev::Input(Action::A, false)));
    // the folder's step fills smoothly from 4/18 (task 16.7): forward with the clock, the
    // count the same; a new folder starts its own time
    let accent = a.theme.color("accent");
    let fill_w = |cv: &FakeCanvas| cv.fills.iter().find(|(r, col)| *col == accent && r.y == 218).map(|(r, _)| r.w);
    let start = fill_w(&cv).unwrap();
    assert_eq!(start, (384.0f32 * 4.0 / 18.0).round() as i32, "the start of folder 5: 4 of 18 done");
    a.clock_cs = Some(1100);
    assert!(a.handle(Ev::Tick));
    let cv = draw_texts(&mut a);
    assert!(fill_w(&cv).unwrap() > start && fill_w(&cv).unwrap() < (384.0f32 * 5.0 / 18.0).round() as i32);
    assert!(cv.has_text("Folder 5 of 18"));
    a.handle(Ev::Progress(5, 18));
    assert_eq!(fill_w(&draw_texts(&mut a)), Some((384.0f32 * 5.0 / 18.0).round() as i32), "folder 6 from its start");
    // done (task 16.9): the bar runs from where it is to full in 0.25 s, then the launcher
    a.handle(Ev::UpdateDone(true));
    let cv = draw_texts(&mut a);
    assert!(cv.has_text("Refreshing the lists"));
    assert_eq!(fill_w(&cv), Some((384.0f32 * 5.0 / 18.0).round() as i32), "the run starts where the bar is");
    assert!(a.wait().is_some_and(|d| d <= lume_core::loading::FINISH_FRAME), "the run's frames");
    a.clock_cs = Some(1112);
    assert!(a.handle(Ev::Tick));
    let mid = fill_w(&draw_texts(&mut a)).unwrap();
    assert!(mid > (384.0f32 * 5.0 / 18.0).round() as i32 && mid < 384, "half way: {mid}");
    a.clock_cs = Some(1125);
    assert!(a.handle(Ev::Tick));
    let cv = draw_texts(&mut a);
    assert!(cv.has_text("Refreshing the lists"), "still there at the end of the run");
    assert_eq!(fill_w(&cv), Some(384), "the full bar before the screen goes");
    assert!(a.wait().is_some_and(|d| d <= lume_core::loading::FULL_SHOWN), "shown a panel frame, then gone");
    assert!(a.handle(Ev::Tick));
    assert!(!draw_texts(&mut a).has_text("Refreshing the lists"));
    assert!(!a.handle(Ev::Tick), "nothing drawn after the end");
}

/// Task 16.7 and 16.9: a long task that ends done runs its bar to full in 0.25 s, shows it,
/// then the launcher; one that fails goes at once.
#[test]
fn a_long_task_ends_with_the_full_bar_for_one_frame() {
    let c = card("loading-done", 3, false);
    let mut a = app(&c, FakeSystem::default());
    a.clock_cs = Some(5000);
    let accent = a.theme.color("accent");
    let mut p = Progress::steps(2, 3, "ld_part").with_title("ld_tcard2").with_expect(300);
    p.label = Label::Unit("ld_part".into());
    p.t = 4900;
    assert!(a.handle(Ev::LongTask(Some(("card2".into(), p.clone())))));
    let w = |cv: &FakeCanvas| cv.fills.iter().find(|(r, col)| *col == accent && r.y == 218).map(|(r, _)| r.w);
    assert!(w(&draw_texts(&mut a)).unwrap() < 256);
    let before = w(&draw_texts(&mut a)).unwrap();
    p.state = State::Done;
    assert!(a.handle(Ev::LongTask(Some(("card2".into(), p.clone())))));
    assert!(a.wait().is_some_and(|d| d <= lume_core::loading::FINISH_FRAME));
    assert_eq!(w(&draw_texts(&mut a)), Some(before), "the run starts where the bar is, never a jump");
    // nothing of the launcher before the full bar: every tick of the run keeps the screen
    for cs in [5004, 5008, 5012, 5016, 5020] {
        a.clock_cs = Some(cs);
        assert!(a.handle(Ev::Tick));
        assert!(a.long_task.is_some(), "{cs}: the screen stays during the run");
        let now = w(&draw_texts(&mut a)).unwrap();
        assert!(now < 384 && now >= before, "{cs}: {now}");
    }
    a.clock_cs = Some(5025);
    assert!(a.handle(Ev::Tick));
    assert!(a.long_task.is_some());
    assert_eq!(w(&draw_texts(&mut a)), Some(384), "full at the end of the run");
    assert!(a.handle(Ev::Tick));
    assert!(a.long_task.is_none());
    assert!(!draw_texts(&mut a).has_text("Installing on card 2"));
    // a done file with nothing on the screen draws nothing
    assert!(!a.handle(Ev::LongTask(Some(("card2".into(), p.clone())))));
    assert!(a.long_task.is_none());
    // a failed task: the screen goes with the None that follows
    p.state = State::Run;
    a.handle(Ev::LongTask(Some(("card2".into(), p.clone()))));
    assert!(a.handle(Ev::LongTask(None)));
    assert!(!draw_texts(&mut a).has_text("Installing on card 2"));
}

#[test]
fn opening_a_game_leaves_with_its_loading_screen_and_its_cover() {
    let c = card("loading-load", 12, true);
    let mut a = app(&c, FakeSystem::default());
    go_system(&mut a, "snes");
    press(&mut a, Action::A);
    let name = a.focused_name().unwrap();
    press(&mut a, Action::A); // game menu
    press(&mut a, Action::A); // Start
    assert_eq!(a.exit, Some(Exit::Launch));
    let cv = draw_texts(&mut a);
    // design-das-telas.md: cover 268/88.7 104x136, name at 240.1 (28 px), console at 273.7,
    // bar at 321.7, step at 343.3
    let system = a.lib.systems[sys(&a, "snes")].name.clone();
    assert!(centred_at(&cv, &name, 243) && centred_at(&cv, &system, 274), "{:?}", cv.texts);
    assert_eq!(fill_at(&cv, Rect::new(268, 89, 104, 136)), Some(a.theme.color("tile_bg_opaque")));
    assert_eq!(cv.pictures.len(), 1, "the cover's texture");
    let (_, dst) = cv.pictures[0];
    assert!(Rect::new(268, 89, 104, 136).contains(&dst), "the cover fitted in its box: {dst:?}");
    assert!(fill_at(&cv, Rect::new(128, 322, 384, 12)).is_some(), "the bar");
    let (_, r) = cv.texts.iter().find(|(t, _)| t == "Opening the emulator").unwrap();
    assert_eq!((r.x, r.y), (128, 346));
    let (_, r) = cv.texts.iter().find(|(t, _)| t == "1/3").unwrap();
    assert_eq!(r.x + r.w, 512);
    // the game for lume-menu's screens (opening, then closing it), in the runtime folder
    let g = lume_core::loading::GameInfo::load(&c.root.join("run")).unwrap();
    assert_eq!((g.name.as_str(), g.system.as_str()), (name.as_str(), system.as_str()));
    assert!(g.cover.is_some_and(|cv| !cv.pixels.is_empty()));
    // and the theme's colors for them, on the card
    let colors = lume_core::loading::Colors::load(&c.root.join("storage/system/lume/screen-colors"));
    let accent = a.theme.color("accent");
    assert_eq!(colors.accent, (accent.r as u32) << 16 | (accent.g as u32) << 8 | accent.b as u32);
}

#[test]
fn power_off_and_restart_leave_with_the_power_screen() {
    let c = card("loading-power", 3, false);
    for (downs, title) in [(0, "Shutting down…"), (1, "Restarting…")] {
        let mut a = app(&c, FakeSystem::default());
        fn_tap(&mut a);
        for _ in 0..downs {
            press(&mut a, Action::Down);
        }
        press(&mut a, Action::A);
        press(&mut a, Action::Up);
        press(&mut a, Action::A);
        assert!(a.exit.is_some());
        let cv = draw_texts(&mut a);
        // design-das-telas.md: icon 292/140.7 56x56, title at 212.1, bar at 269.7
        assert!(centred_at(&cv, title, 215), "{:?}", cv.texts);
        assert_eq!(fill_at(&cv, Rect::new(292, 141, 56, 56)), Some(a.theme.color("accent")), "the power symbol");
        assert!(fill_at(&cv, Rect::new(128, 270, 384, 12)).is_some());
        assert!(cv.has_text("Closing apps") && cv.has_text("1/3"));
    }
}

#[test]
fn the_launcher_ends_the_exit_of_a_game_at_its_first_frame() {
    let d = TestDir::create("lume-ui-exit-first");
    let mut w = Publisher::new(&d, "exit").unwrap();
    w.step(3, 3, "ld_e3").unwrap();
    lume_ui::loading::end_exit_task(&d, &d.join("step-times"));
    let mut r = Reader::new(&d, "exit");
    r.poll();
    assert_eq!(r.current().unwrap().state, State::Done);
    fs::remove_dir_all(&d).ok();
}

// ---- the Wi-Fi panel and the password keyboard (launcher-adjustments 6.3) ----

use lume_core::wifi::{Fake, FakeWps, Wifi};
use lume_ui::input::KeyPress;
use std::sync::{Arc, Condvar, Mutex};

/// The Settings on the Wi-Fi item with the prototype's networks (Casa connected, Escritorio
/// saved out of range, Cafe_5G and Vizinho with a padlock, Biblioteca open), its status read.
fn wifi_app(c: &Card, lang: &str, backend: Arc<dyn Wifi>) -> App<FakeSystem> {
    let mut a = app(c, FakeSystem { wifi: true, batt: Some((82, false)), addr: Some("192.168.0.42".into()), ..Default::default() });
    a.settings.language = lang.into();
    a.texts = lume_ui::i18n::Texts::load(&repo().join("aports/lume-launcher-data/files/usr/share/lume/i18n"), lang);
    a.set_wifi_backend(backend);
    a.set_wifi_wps_poll(Duration::from_millis(1));
    go_dock(&mut a, DockItem::Settings);
    press(&mut a, Action::A);
    assert_eq!(a.set_rows()[a.settings_focus], SetRow::Wifi, "the first item");
    settle(&mut a);
    a
}

/// The panel entered (A), its scan and card import answered.
fn wifi_open(c: &Card, lang: &str) -> (App<FakeSystem>, Arc<Fake>) {
    let f = Arc::new(Fake::prototype());
    let mut a = wifi_app(c, lang, f.clone());
    press(&mut a, Action::A);
    settle(&mut a);
    (a, f)
}

fn calls(f: &Fake) -> Vec<String> {
    f.0.lock().unwrap().calls.clone()
}

/// ▼ until the focus is on `want` (the list wraps).
fn wifi_goto(a: &mut App<FakeSystem>, want: WItem) {
    for _ in 0..40 {
        if *a.wifi_focus() == want {
            return;
        }
        press(a, Action::Down);
    }
    panic!("{want:?} is not in the panel");
}

fn net(s: &str) -> Vec<u8> {
    s.as_bytes().to_vec()
}

/// A physical keyboard types `s` (US layout), as lume-input's reader hands the keys.
fn type_keys(a: &mut App<FakeSystem>, s: &str) {
    for ch in s.chars() {
        let (code, shift) = (0..0x100u16)
            .flat_map(|k| [(k, false), (k, true)])
            .find(|(k, sh)| lume_ui::input::key_char(*k, *sh, false) == Some(ch))
            .unwrap();
        a.handle(Ev::Key(KeyPress::new(code, shift, false)));
    }
}

fn key(a: &mut App<FakeSystem>, code: u16) {
    a.handle(Ev::Key(KeyPress::new(code, false, false)));
}

/// A backend that holds the calls named in `hold` until released (a slow router, a dongle
/// that does not answer), the fake behind it.
struct Gate {
    inner: Fake,
    hold: Mutex<Vec<&'static str>>,
    open: Mutex<bool>,
    cv: Condvar,
}

impl Gate {
    fn new(hold: &[&'static str]) -> Gate {
        Gate { inner: Fake::prototype(), hold: Mutex::new(hold.to_vec()), open: Mutex::new(false), cv: Condvar::new() }
    }

    fn wait(&self, call: &str) {
        if self.hold.lock().unwrap().contains(&call) {
            let mut open = self.open.lock().unwrap();
            while !*open {
                open = self.cv.wait(open).unwrap();
            }
        }
    }

    fn release(&self) {
        *self.open.lock().unwrap() = true;
        self.cv.notify_all();
    }
}

impl Wifi for Gate {
    fn status(&self) -> lume_core::wifi::Result<lume_core::wifi::Status> {
        self.wait("status");
        self.inner.status()
    }
    fn set_on(&self, on: bool) -> lume_core::wifi::Result<()> {
        self.inner.set_on(on)
    }
    fn saved(&self) -> lume_core::wifi::Result<Vec<Vec<u8>>> {
        self.inner.saved()
    }
    fn scan(&self) -> lume_core::wifi::Result<Vec<lume_core::wifi::Network>> {
        self.wait("scan");
        self.inner.scan()
    }
    fn connect(&self, ssid: &[u8], psk: Option<lume_core::wifi::Secret>) -> lume_core::wifi::Result<lume_core::wifi::ConnectResult> {
        self.wait("connect");
        self.inner.connect(ssid, psk)
    }
    fn disconnect(&self) -> lume_core::wifi::Result<()> {
        self.inner.disconnect()
    }
    fn forget(&self, ssid: &[u8]) -> lume_core::wifi::Result<()> {
        self.inner.forget(ssid)
    }
    fn import_card(&self) -> lume_core::wifi::Result<lume_core::wifi::ImportResult> {
        self.inner.import_card()
    }
    fn wps_start(&self) -> lume_core::wifi::Result<lume_core::wifi::WpsState> {
        self.inner.wps_start()
    }
    fn wps_status(&self) -> lume_core::wifi::Result<lume_core::wifi::WpsState> {
        self.wait("wps-status");
        self.inner.wps_status()
    }
    fn wps_cancel(&self) -> lume_core::wifi::Result<()> {
        self.inner.wps_cancel()
    }
    fn forget_all(&self) -> lume_core::wifi::Result<u32> {
        self.inner.forget_all()
    }
}

/// The `sel_bg` pills of the Settings' right side (the panel's focused line, a sheet's option).
fn pills(a: &App<FakeSystem>, cv: &FakeCanvas) -> Vec<lume_ui::canvas::Rect> {
    cv.fills.iter().filter(|(r, col)| *col == a.theme.color("sel_bg") && r.x > 20 && r.h > 20).map(|(r, _)| *r).collect()
}

fn text_at(cv: &FakeCanvas, s: &str) -> lume_ui::canvas::Rect {
    cv.texts.iter().rev().find(|(t, _)| t == s).map(|(_, r)| *r).unwrap_or_else(|| panic!("{s:?} not drawn: {:?}", cv.texts.iter().map(|t| &t.0).collect::<Vec<_>>()))
}

#[test]
fn wifi_item_only_with_an_adapter_and_the_focus_follows_the_item() {
    // 6.5 (the user, 2026-12-17): no adapter, no Wi-Fi item; plugging or pulling the dongle
    // with the Settings open keeps the focus on the same item
    let c = card("wifi-noad", 3, false);
    let mut a = app(&c, FakeSystem::default());
    a.set_wifi_backend(Arc::new(Fake::prototype()));
    go_dock(&mut a, DockItem::Settings);
    press(&mut a, Action::A);
    assert!(!a.set_rows().contains(&SetRow::Wifi));
    assert!(!draw_texts(&mut a).has_text("No Wi-Fi adapter"));
    // the focus on Language (the first item now); the dongle comes in above it
    let lang = a.set_rows().iter().position(|r| *r == SetRow::Language).unwrap();
    a.settings_focus = lang;
    press(&mut a, Action::Up);
    press(&mut a, Action::Down);
    assert_eq!(a.set_rows()[a.settings_focus], SetRow::Language);
    a.sys.wifi = true;
    draw_texts(&mut a);
    assert_eq!(a.set_rows()[0], SetRow::Wifi);
    assert_eq!(a.set_rows()[a.settings_focus], SetRow::Language, "the focus stays on its item");
    // the focus on the Wi-Fi item, the dongle pulled: the focus goes to the line after it
    press(&mut a, Action::Up);
    assert_eq!(a.set_rows()[a.settings_focus], SetRow::Wifi);
    a.sys.wifi = false;
    draw_texts(&mut a);
    assert_eq!((a.set_rows()[a.settings_focus], a.panel_focus), (SetRow::Language, None));
}

#[test]
fn wifi_scans_only_on_demand_and_reads_the_card_when_the_panel_opens() {
    let c = card("wifi-demand", 3, false);
    let f = Arc::new(Fake::prototype());
    let mut a = wifi_app(&c, "en", f.clone());
    // the preview (the focus on the list) only asks the status: no scan, no card
    assert_eq!(calls(&f), ["status", "saved"]);
    let cv = draw_texts(&mut a);
    assert!(cv.has_text("Casa") && cv.has_text("IP 192.168.0.42") && cv.has_text("A to open"));
    assert!(!cv.has_text("Scan for networks") && !cv.has_text("Forget all networks"), "no action lines in the preview");
    // A enters: one scan and one look at the card
    press(&mut a, Action::A);
    settle(&mut a);
    let n = |f: &Fake, call: &str| calls(f).iter().filter(|c| *c == call).count();
    assert_eq!((n(&f, "scan"), n(&f, "import")), (1, 1));
    assert_eq!(a.wifi_focus(), &WItem::Toggle);
    // the lists: connected, saved (the one out of range says so), nearby
    let cv = draw_texts(&mut a);
    for t in ["Connected", "Casa", "IP 192.168.0.42", "Saved networks", "Escritorio", "out of range", "Nearby networks", "Cafe_5G", "Biblioteca", "Vizinho", "Scan for networks"] {
        assert!(cv.has_text(t), "{t}");
    }
    // nothing more until asked: "Scan for networks" scans again
    for _ in 0..5 {
        a.handle(Ev::Tick);
    }
    assert_eq!(n(&f, "scan"), 1);
    wifi_goto(&mut a, WItem::Scan);
    press(&mut a, Action::A);
    settle(&mut a);
    assert_eq!(n(&f, "scan"), 2);
    // B back to the list, on the same item
    press(&mut a, Action::B);
    assert_eq!((a.panel_focus, a.set_rows()[a.settings_focus]), (None, SetRow::Wifi));
}

#[test]
fn wifi_scanning_shows_in_the_section_and_on_the_action_while_the_screen_stays_free() {
    let c = card("wifi-scanning", 3, false);
    let g = Arc::new(Gate::new(&["scan"]));
    let mut a = wifi_app(&c, "en", g.clone());
    let t0 = Instant::now();
    press(&mut a, Action::A);
    a.handle(Ev::Tick);
    assert!(t0.elapsed() < Duration::from_millis(500), "the scan runs in its thread");
    assert!(a.wifi_scanning() && a.wifi_busy());
    // the loop wakes to poll the answer, never blocks on it
    assert!(a.wait().is_some_and(|d| d <= Duration::from_millis(50)));
    wifi_goto(&mut a, WItem::Scan);
    let cv = draw_texts(&mut a);
    let scanning: Vec<_> = cv.texts.iter().filter(|(t, _)| t == "Scanning…").collect();
    assert_eq!(scanning.len(), 2, "in the empty section and on the action: {scanning:?}");
    g.release();
    settle(&mut a);
    let cv = draw_texts(&mut a);
    assert!(!cv.has_text("Scanning…") && cv.has_text("Cafe_5G"));
}

#[test]
fn wifi_password_keyboard_layers_visible_password_and_select_hides_it() {
    let c = card("wifi-kb", 3, false);
    let (mut a, _) = wifi_open(&c, "en");
    wifi_goto(&mut a, WItem::Near(net("Cafe_5G")));
    // A on a network with a padlock: the keyboard, on "q"
    press(&mut a, Action::A);
    let kb = a.wifi_kb().expect("the keyboard");
    assert_eq!((kb.row, kb.col, kb.show, kb.upper, kb.sym), (1, 0, true, false, false));
    press(&mut a, Action::A); // q
    press(&mut a, Action::Y); // upper case
    press(&mut a, Action::Right);
    press(&mut a, Action::A); // W
    press(&mut a, Action::X); // symbols: row 1 is ! @ # ...
    press(&mut a, Action::A); // @
    assert_eq!(a.wifi_kb().unwrap().typed(), "qW@");
    // ◀ wraps on the row; ▼ keeps the relative place on rows of other lengths
    press(&mut a, Action::Left);
    press(&mut a, Action::Left);
    assert_eq!(a.wifi_kb().unwrap().col, 10, "the 11 symbols of the row, wrapped");
    press(&mut a, Action::Down);
    press(&mut a, Action::Down);
    press(&mut a, Action::Down);
    assert_eq!((a.wifi_kb().unwrap().row, a.wifi_kb().unwrap().col), (4, 4), "the last row's OK");
    // the password in text by default, the count and "min. 8"; the note says Select hides it
    let cv = draw_texts(&mut a);
    assert!(cv.has_text("qW@") && cv.has_text("3 / 63 · min. 8") && cv.has_text("Select"));
    assert!(cv.has_text("hides the password · A USB or Bluetooth keyboard also types here."));
    assert!(cv.has_text("Password for") && cv.has_text("Cafe_5G"));
    // below 8 characters OK (and Start) do nothing, dimmed
    press(&mut a, Action::A);
    press(&mut a, Action::Start);
    assert!(a.wifi_kb().is_some());
    // Select: dots, and the note says Select shows it
    press(&mut a, Action::Select);
    let cv = draw_texts(&mut a);
    assert!(cv.has_text("•••") && !cv.has_text("qW@") && cv.has_text("shows the password · A USB or Bluetooth keyboard also types here."));
    press(&mut a, Action::Select);
    // the five hints in the Nintendo order: Start, then Y, X, B, A
    let cv = draw_texts(&mut a);
    let x = |s: &str| cv.texts.iter().find(|(t, r)| t == s && r.y > 430).map(|(_, r)| r.x).unwrap();
    assert!(x("Aa") < x("ABC") && x("ABC") < x("Delete") && x("Delete") < x("Type"));
    assert!(cv.texts.iter().any(|(t, r)| t == "OK" && r.y > 430 && r.x < x("Aa")), "Start first");
    // B erases, and on an empty field goes back to the panel on the same network
    for _ in 0..3 {
        press(&mut a, Action::B);
    }
    assert_eq!(a.wifi_kb().unwrap().typed(), "");
    let cv = draw_texts(&mut a);
    assert!(cv.has_text("Back"), "B's hint with the field empty");
    press(&mut a, Action::B);
    assert!(a.wifi_kb().is_none() && a.wifi_focus() == &WItem::Near(net("Cafe_5G")));
}

#[test]
fn wifi_physical_keyboard_types_into_the_password_and_enter_connects() {
    let c = card("wifi-keys", 3, false);
    let (mut a, f) = wifi_open(&c, "en");
    // outside the password a keyboard's keys are the buttons (the VM's X is A)
    wifi_goto(&mut a, WItem::Near(net("Cafe_5G")));
    key(&mut a, 45);
    assert!(a.wifi_kb().is_some());
    // printable keys type (Shift too), Backspace erases, Shift alone and the right Shift
    // (Select elsewhere) do nothing
    type_keys(&mut a, "Cafe 1234x");
    key(&mut a, lume_ui::input::KEY_BACKSPACE);
    key(&mut a, 54);
    key(&mut a, 42);
    assert_eq!(a.wifi_kb().unwrap().typed(), "Cafe 1234");
    assert!(a.wifi_kb().unwrap().show, "the right Shift is no Select while typing");
    // Esc goes back to the panel; Enter is OK
    key(&mut a, lume_ui::input::KEY_ESC);
    assert!(a.wifi_kb().is_none());
    press(&mut a, Action::A);
    type_keys(&mut a, "cafe1234");
    key(&mut a, lume_ui::input::KEY_ENTER);
    assert!(a.wifi_kb().is_none());
    settle(&mut a);
    assert_eq!(f.0.lock().unwrap().conn.as_deref(), Some("Cafe_5G"));
    assert!(calls(&f).contains(&"connect".to_string()));
    let cv = draw_texts(&mut a);
    assert!(cv.has_text("Connected to Cafe_5G") && cv.has_text("IP 10.0.8.23"));
    assert_eq!(a.wifi_focus(), &WItem::Current(net("Cafe_5G")));
}

#[test]
fn wifi_connecting_shows_in_the_section_then_connected_with_the_address() {
    let c = card("wifi-connecting", 3, false);
    let g = Arc::new(Gate::new(&["connect"]));
    let mut a = wifi_app(&c, "en", g.clone());
    press(&mut a, Action::A);
    settle(&mut a);
    wifi_goto(&mut a, WItem::Near(net("Cafe_5G")));
    press(&mut a, Action::A);
    type_keys(&mut a, "cafe1234");
    press(&mut a, Action::Start);
    // the keyboard closed, the network in "Connecting…" with no address, the focus on it
    assert!(a.wifi_kb().is_none());
    assert_eq!(a.wifi_focus(), &WItem::Current(net("Cafe_5G")));
    let cv = draw_texts(&mut a);
    assert!(cv.has_text("Connecting…") && cv.has_text("IP —") && cv.has_text("Cafe_5G"));
    // A on it does nothing while connecting
    press(&mut a, Action::A);
    assert!(a.wifi_sheet().is_none());
    g.release();
    settle(&mut a);
    let cv = draw_texts(&mut a);
    assert!(cv.has_text("Connected") && cv.has_text("IP 10.0.8.23") && cv.has_text("Connected to Cafe_5G"));
}

#[test]
fn wifi_wrong_password_asks_with_cancel_focused_and_try_again_reopens_the_text() {
    let c = card("wifi-wrong", 3, false);
    let (mut a, _) = wifi_open(&c, "en");
    wifi_goto(&mut a, WItem::Near(net("Cafe_5G")));
    press(&mut a, Action::A);
    type_keys(&mut a, "cafe1235");
    press(&mut a, Action::Start);
    settle(&mut a);
    assert_eq!(a.wifi_sheet(), Some((&WSheet::Wrong(net("Cafe_5G")), 1)), "Cancel focused");
    let cv = draw_texts(&mut a);
    assert!(cv.has_text("Wrong password") && cv.has_text("Could not connect to Cafe_5G."));
    let (retry, cancel) = (text_at(&cv, "Try again"), text_at(&cv, "Cancel"));
    assert!(retry.y < cancel.y, "the affirmative on top");
    let pill = pills(&a, &cv).into_iter().last().unwrap();
    assert!(pill.y <= cancel.y && pill.bottom() > cancel.y, "the pill on Cancel");
    // only ▲▼ move; ◀▶ do nothing
    press(&mut a, Action::Left);
    press(&mut a, Action::Right);
    assert_eq!(a.wifi_sheet().unwrap().1, 1);
    press(&mut a, Action::Up);
    assert_eq!(a.wifi_sheet().unwrap().1, 0);
    // Try again: the keyboard with the typed password, visible
    press(&mut a, Action::A);
    let kb = a.wifi_kb().unwrap();
    assert_eq!((kb.typed(), kb.show), ("cafe1235", true));
    // and Cancel (or B) closes, back on the network
    press(&mut a, Action::Start);
    settle(&mut a);
    press(&mut a, Action::A);
    assert!(a.wifi_sheet().is_none() && a.wifi_focus() == &WItem::Near(net("Cafe_5G")));
}

#[test]
fn wifi_saved_network_sheet_and_the_forget_confirmation() {
    let c = card("wifi-saved", 3, false);
    let (mut a, f) = wifi_open(&c, "en");
    wifi_goto(&mut a, WItem::Saved(net("Escritorio")));
    press(&mut a, Action::A);
    // the narrow sheet: Connect (focused) and Forget
    assert_eq!(a.wifi_sheet(), Some((&WSheet::Actions { ssid: net("Escritorio"), current: false }, 0)));
    let cv = draw_texts(&mut a);
    assert!(cv.has_text("Saved network · out of range") && cv.has_text("Connect") && cv.has_text("Forget"));
    // Forget asks: Forget on top, Cancel focused; Cancel goes back to the panel
    press(&mut a, Action::Down);
    press(&mut a, Action::A);
    assert_eq!(a.wifi_sheet(), Some((&WSheet::Forget(net("Escritorio")), 1)));
    let cv = draw_texts(&mut a);
    assert!(cv.has_text("Forget network Escritorio") && cv.has_text("The saved password will be erased."));
    assert!(text_at(&cv, "Forget").y < text_at(&cv, "Cancel").y);
    press(&mut a, Action::A);
    assert!(a.wifi_sheet().is_none());
    assert!(f.0.lock().unwrap().nets.iter().any(|n| n.ssid == "Escritorio" && n.saved), "nothing forgotten");
    // again, confirmed: forgotten, with its toast; the line goes away
    press(&mut a, Action::A);
    press(&mut a, Action::Down);
    press(&mut a, Action::A);
    press(&mut a, Action::Up);
    press(&mut a, Action::A);
    settle(&mut a);
    assert!(f.0.lock().unwrap().nets.iter().any(|n| n.ssid == "Escritorio" && !n.saved));
    let cv = draw_texts(&mut a);
    assert!(cv.has_text("Network forgotten") && !cv.has_text("Escritorio"));
    // the connected one: Disconnect, Forget
    wifi_goto(&mut a, WItem::Current(net("Casa")));
    press(&mut a, Action::A);
    assert_eq!(a.wifi_sheet(), Some((&WSheet::Actions { ssid: net("Casa"), current: true }, 0)));
    let cv = draw_texts(&mut a);
    assert!(cv.has_text("Connected · IP 192.168.0.42") && cv.has_text("Disconnect"));
    press(&mut a, Action::A);
    settle(&mut a);
    assert_eq!(f.0.lock().unwrap().conn, None);
    assert!(draw_texts(&mut a).has_text("Disconnected from Casa"));
}

#[test]
fn wifi_card_sheet_saves_a_good_file_and_stays_open_with_a_bad_one() {
    let c = card("wifi-card", 3, false);
    let (mut a, f) = wifi_open(&c, "pt");
    // the add section: WPS and the card file, after "Scan for networks"
    wifi_goto(&mut a, WItem::Card);
    let cv = draw_texts(&mut a);
    assert!(cv.has_text("Adicionar rede") && cv.has_text("Botão WPS do roteador") && cv.has_text("Arquivo no cartão"));
    press(&mut a, Action::A);
    // the sheet: the folder, the two lines in Portuguese, the note; "Read the card now" focused
    assert_eq!(a.wifi_sheet(), Some((&WSheet::Card, 0)));
    let cv = draw_texts(&mut a);
    for t in ["Adicionar pelo cartão", "ROMS/system/network/", "rede = MinhaRede", "senha = minhasenha", "Ler o cartão agora", "Fechar"] {
        assert!(cv.has_text(t), "{t}");
    }
    assert!(text_at(&cv, "Ler o cartão agora").y < text_at(&cv, "Fechar").y);
    // a bad file: the sheet stays open with the error line (warn), the file stays on the card
    f.0.lock().unwrap().card = vec![("vizinho.txt".into(), b"name = Vizinho\npassword = viz9\n".to_vec())];
    press(&mut a, Action::A);
    settle(&mut a);
    assert_eq!(a.wifi_sheet(), Some((&WSheet::Card, 0)));
    let cv = draw_texts(&mut a);
    let err = "vizinho.txt: a senha precisa ter de 8 a 63 caracteres comuns.";
    assert!(cv.has_text(err) && cv.has_text("Arquivo do cartão com erro"));
    assert_eq!(cv.text_color(err), Some(a.theme.color("warn")));
    assert_eq!(f.0.lock().unwrap().card.len(), 1);
    // a good one: saved and connected, the sheet closes by itself, the toast says so
    f.0.lock().unwrap().card = vec![("cafe.txt".into(), b"rede = Cafe_5G\r\nsenha = cafe1234\r\n".to_vec())];
    press(&mut a, Action::A);
    settle(&mut a);
    assert!(a.wifi_sheet().is_none());
    assert!(f.0.lock().unwrap().card.is_empty(), "the file left the card");
    assert_eq!(f.0.lock().unwrap().conn.as_deref(), Some("Cafe_5G"));
    assert_eq!(a.wifi_focus(), &WItem::Current(net("Cafe_5G")));
    assert!(draw_texts(&mut a).has_text("Cartão: Cafe_5G salva"));
    // nothing on the card: "Read the card now" says so; Close (and B) close the sheet
    wifi_goto(&mut a, WItem::Card);
    press(&mut a, Action::A);
    press(&mut a, Action::A);
    settle(&mut a);
    assert!(draw_texts(&mut a).has_text("Nenhuma rede nova no cartão"));
    press(&mut a, Action::Down);
    press(&mut a, Action::A);
    assert!(a.wifi_sheet().is_none());
}

#[test]
fn wifi_card_files_are_read_when_the_panel_opens_and_when_wifi_turns_on() {
    let c = card("wifi-card-open", 3, false);
    let f = Arc::new(Fake::prototype());
    f.0.lock().unwrap().card = vec![("cafe.txt".into(), b"name = Cafe_5G\npassword = cafe1234\n".to_vec())];
    let mut a = wifi_app(&c, "en", f.clone());
    press(&mut a, Action::A);
    settle(&mut a);
    assert!(f.0.lock().unwrap().card.is_empty() && f.0.lock().unwrap().conn.as_deref() == Some("Cafe_5G"));
    assert!(draw_texts(&mut a).has_text("Card: Cafe_5G saved"));
    // off, then on: the scan and the card again
    wifi_goto(&mut a, WItem::Toggle);
    press(&mut a, Action::A);
    settle(&mut a);
    let cv = draw_texts(&mut a);
    assert!(cv.has_text("Wi-Fi is off.") && !cv.has_text("Nearby networks") && !cv.has_text("Forget all networks"));
    let before = calls(&f).len();
    press(&mut a, Action::Right);
    settle(&mut a);
    let after: Vec<String> = calls(&f)[before..].to_vec();
    for call in ["on", "scan", "import"] {
        assert!(after.contains(&call.to_string()), "{call}: {after:?}");
    }
}

#[test]
fn wifi_wps_counts_down_connects_fails_or_is_refused_with_cancel_focused() {
    let c = card("wifi-wps", 3, false);
    let g = Arc::new(Gate::new(&["wps-status"]));
    let mut a = wifi_app(&c, "en", g.clone());
    press(&mut a, Action::A);
    settle(&mut a);
    wifi_goto(&mut a, WItem::Wps);
    press(&mut a, Action::A);
    // running: the countdown from 120 s, the bar, Cancel the one option, focused
    assert_eq!(a.wifi_sheet(), Some((&WSheet::Wps, 0)));
    let cv = draw_texts(&mut a);
    assert!(cv.has_text("Connect with WPS") && cv.has_text("Waiting for the router…") && cv.has_text("120 s") && cv.has_text("Cancel"));
    assert!(a.wait().is_some_and(|d| d <= Duration::from_millis(1000)), "a frame each second");
    // the router answered: connected, the sheet closes
    g.release();
    settle(&mut a);
    assert!(a.wifi_sheet().is_none());
    assert_eq!(a.wifi_focus(), &WItem::Current(net("Cafe_5G")));
    assert!(draw_texts(&mut a).has_text("Connected to Cafe_5G"));
    // no answer in 2 min: "Try again" on top, Cancel focused; Try again starts it again
    let f = Arc::new(Fake::prototype());
    f.0.lock().unwrap().wps_outcome = FakeWps::Timeout;
    let mut a = wifi_app(&c, "en", f.clone());
    press(&mut a, Action::A);
    settle(&mut a);
    wifi_goto(&mut a, WItem::Wps);
    press(&mut a, Action::A);
    settle(&mut a);
    assert_eq!(a.wifi_sheet(), Some((&WSheet::WpsFail { refused: false }, 1)));
    let cv = draw_texts(&mut a);
    assert!(cv.has_text("WPS did not connect") && joined(&cv).contains("The router did not answer in 2 min."));
    assert!(text_at(&cv, "Try again").y < text_at(&cv, "Cancel").y);
    press(&mut a, Action::Left);
    assert_eq!(a.wifi_sheet().unwrap().1, 1, "◀▶ do not move");
    press(&mut a, Action::Up);
    f.0.lock().unwrap().wps_outcome = FakeWps::Refused;
    press(&mut a, Action::A);
    assert_eq!(a.wifi_sheet(), Some((&WSheet::Wps, 0)), "counting again");
    settle(&mut a);
    assert_eq!(a.wifi_sheet(), Some((&WSheet::WpsFail { refused: true }, 1)));
    assert!(joined(&draw_texts(&mut a)).contains("The router refused."));
    // B closes it
    press(&mut a, Action::B);
    assert!(a.wifi_sheet().is_none());
    // B while it runs cancels it on the service
    let g = Arc::new(Gate::new(&["wps-status"]));
    let mut a = wifi_app(&c, "en", g.clone());
    press(&mut a, Action::A);
    settle(&mut a);
    wifi_goto(&mut a, WItem::Wps);
    press(&mut a, Action::A);
    press(&mut a, Action::B);
    assert!(a.wifi_sheet().is_none());
    g.release();
    settle(&mut a);
    assert!(g.inner.0.lock().unwrap().calls.contains(&"wps-cancel".to_string()));
    assert_eq!(g.inner.0.lock().unwrap().conn.as_deref(), Some("Casa"), "nothing changed");
}

#[test]
fn wifi_forget_all_is_the_last_line_with_saved_networks_and_asks_with_cancel_focused() {
    let c = card("wifi-forget-all", 3, false);
    let (mut a, f) = wifi_open(&c, "en");
    // ▲ on the switch wraps to the last line: "Forget all networks"
    press(&mut a, Action::Up);
    assert_eq!(a.wifi_focus(), &WItem::ForgetAll);
    press(&mut a, Action::A);
    assert_eq!(a.wifi_sheet(), Some((&WSheet::ForgetAll(2), 1)));
    let cv = draw_texts(&mut a);
    assert!(cv.has_text("Forget all networks?") && joined(&cv).contains("Saved networks: 2."));
    let (yes, cancel) = (text_at(&cv, "Forget all"), text_at(&cv, "Cancel"));
    assert!(yes.y < cancel.y);
    // only ▲▼ move; Cancel (and B) go back to the panel, nothing forgotten
    press(&mut a, Action::Left);
    press(&mut a, Action::Right);
    assert_eq!(a.wifi_sheet().unwrap().1, 1);
    press(&mut a, Action::A);
    assert!(a.wifi_sheet().is_none() && f.0.lock().unwrap().nets.iter().filter(|n| n.saved).count() == 2);
    press(&mut a, Action::A);
    press(&mut a, Action::B);
    assert!(a.wifi_sheet().is_none());
    // confirmed: every saved network and the connection go, the focus on the switch, the
    // line goes away (nothing left to forget)
    press(&mut a, Action::A);
    press(&mut a, Action::Up);
    press(&mut a, Action::A);
    settle(&mut a);
    assert!(f.0.lock().unwrap().nets.iter().all(|n| !n.saved) && f.0.lock().unwrap().conn.is_none());
    assert_eq!(a.wifi_focus(), &WItem::Toggle);
    let cv = draw_texts(&mut a);
    assert!(cv.has_text("All networks forgotten") && !cv.has_text("Forget all networks") && !cv.has_text("Saved networks"));
    press(&mut a, Action::Up);
    assert_ne!(a.wifi_focus(), &WItem::ForgetAll);
}

#[test]
fn wifi_calls_never_block_the_screen_and_give_up_after_their_time() {
    let c = card("wifi-timeout", 3, false);
    let g = Arc::new(Gate::new(&["connect"]));
    let mut a = wifi_app(&c, "en", g.clone());
    a.set_wifi_limit(Duration::from_millis(150));
    press(&mut a, Action::A);
    settle(&mut a);
    // an open network: A connects at once, in a thread; the router never answers
    wifi_goto(&mut a, WItem::Near(net("Biblioteca")));
    // (the events only: drawing with a real font is slow in a debug build)
    let t0 = Instant::now();
    press(&mut a, Action::A);
    for _ in 0..5 {
        a.handle(Ev::Tick);
    }
    assert!(t0.elapsed() < Duration::from_millis(100), "the screen kept going: {:?}", t0.elapsed());
    assert!(a.wifi_busy() && draw_texts(&mut a).has_text("Connecting…"));
    // past the time limit the call is given up: the panel says so and is free again
    std::thread::sleep(Duration::from_millis(200));
    assert!(a.handle(Ev::Tick));
    // (the status is asked again: it answers)
    settle(&mut a);
    let cv = draw_texts(&mut a);
    assert!(cv.has_text("Wi-Fi did not answer") && !cv.has_text("Connecting…"));
    assert_eq!(a.wifi_focus(), &WItem::Near(net("Biblioteca")));
    // the late answer is dropped with its thread
    g.release();
    std::thread::sleep(Duration::from_millis(20));
    a.handle(Ev::Tick);
    assert!(!a.wifi_busy());
    // no service at all: the panel says so, nothing waits
    let mut b = wifi_app(&c, "en", Arc::new(lume_core::wifi::Client::new(c.root.join("no-such-dir"))));
    let cv = draw_texts(&mut b);
    assert!(joined(&cv).contains("The Wi-Fi service is not answering.") && b.wait().is_none());
}

#[test]
fn wifi_panel_focus_stays_inside_its_scrolling_body() {
    let c = card("wifi-scroll", 3, false);
    let (mut a, _) = wifi_open(&c, "es");
    // every line, both ways: the focused pill always whole inside the body (87 to 425.7)
    for dir in [Action::Down, Action::Up] {
        for _ in 0..16 {
            press(&mut a, dir);
            let cv = draw_texts(&mut a);
            let pill = pills(&a, &cv).into_iter().find(|r| r.x > 280).expect("the focused line");
            assert!(pill.y >= 86 && pill.bottom() <= 426, "{:?}: {pill:?}", a.wifi_focus());
            assert!(cv.clipped.is_empty() || cv.clipped.iter().all(|t| t.starts_with("IP")), "cut: {:?}", cv.clipped);
        }
    }
}

#[test]
fn wifi_texts_fit_in_every_language() {
    let c = card("wifi-langs", 3, false);
    for lang in ["en", "pt", "es"] {
        let (mut a, f) = wifi_open(&c, lang);
        let check = |a: &mut App<FakeSystem>, what: &str| {
            let cv = draw_texts(a);
            assert!(cv.clipped.is_empty(), "{lang} {what}: cut {:?}", cv.clipped);
            for (t, r) in &cv.texts {
                assert!(r.x >= 0 && r.right() <= 640 && r.y >= 0 && r.bottom() <= 480, "{lang} {what}: {t:?} {r:?}");
            }
        };
        check(&mut a, "panel");
        wifi_goto(&mut a, WItem::Card);
        press(&mut a, Action::A);
        check(&mut a, "card");
        f.0.lock().unwrap().card = vec![("vizinho.txt".into(), b"name = Vizinho\npassword = viz9\n".to_vec())];
        press(&mut a, Action::A);
        settle(&mut a);
        check(&mut a, "card error");
        press(&mut a, Action::B);
        press(&mut a, Action::Up);
        press(&mut a, Action::A);
        check(&mut a, "wps");
        press(&mut a, Action::B);
        settle(&mut a);
        wifi_goto(&mut a, WItem::ForgetAll);
        press(&mut a, Action::A);
        check(&mut a, "forget all");
        press(&mut a, Action::B);
        wifi_goto(&mut a, WItem::Near(net("Vizinho")));
        press(&mut a, Action::A);
        check(&mut a, "keyboard");
        type_keys(&mut a, "vizinho0");
        press(&mut a, Action::Start);
        settle(&mut a);
        check(&mut a, "wrong");
    }
}

#[test]
fn wifi_panel_and_sheets_match_the_prototype_ruler() {
    // the ruler of 2026-12-01 (design-das-telas.md, 640x480), in the Settings' own line
    // metrics (the documented differences: 1.669 em lines every 1.769 em and the 0.84 em
    // inset of every Settings panel, one text size; 2.45 em sheet rows as every lume-ui
    // sheet; positions that depend on a text's width allow the font's difference)
    let c = card("wifi-ruler", 3, false);
    let (mut a, f) = wifi_open(&c, "pt");
    let near = |v: i32, want: f32, tol: f32| (v as f32 - want).abs() <= tol;
    let cv = draw_texts(&mut a);
    // the panel and its title, as every Settings panel
    let title = cv.texts.iter().find(|(t, r)| t == "Wi-Fi" && r.x > 280 && r.y < 70).map(|(_, r)| *r).unwrap();
    assert!(near(title.x, 298.6, 1.0) && near(title.y, 59.2, 1.0), "title {title:?}");
    // the switch's line, focused: the body's first line
    let toggle = pills(&a, &cv)[0];
    assert!(near(toggle.x, 298.6, 1.0) && near(toggle.y, 87.0, 1.0) && near(toggle.w, 311.1, 1.0) && near(toggle.h, 26.7, 1.0), "toggle {toggle:?}");
    // the switch: 33.6 x 18.4, centered on the line, 7.2 px before "Ligado"
    let on = text_at(&cv, "Ligado");
    let switch = cv.fills.iter().map(|(r, _)| *r).find(|r| near(r.w, 33.6, 1.0) && near(r.h, 18.4, 1.0)).expect("the switch");
    assert!(near(switch.right(), on.x as f32 - 7.2, 1.0) && near(switch.y, 87.0 + (26.7 - 18.4) / 2.0, 1.0), "switch {switch:?}");
    // the section labels and the lines under them, one line each
    let conn = text_at(&cv, "Conectado");
    assert!(near(conn.x, 298.6 + 13.44, 1.0) && near(conn.y, 87.0 + 28.3 + 3.36, 1.0), "label {conn:?}");
    assert_eq!(cv.text_color("Conectado"), Some(a.theme.color("muted")));
    let ip = text_at(&cv, "IP 192.168.0.42");
    assert!(near(ip.y - text_at(&cv, "Casa").y, 28.3, 1.0), "the address under the name {ip:?}");
    // the padlock (11.6 x 13.6) 7.2 px before the 4 signal bars (18 x 14.4) at the line's end
    let cafe = text_at(&cv, "Cafe_5G");
    let row_y = cafe.y - 3;
    let bars: Vec<_> = cv.fills.iter().map(|(r, _)| *r).filter(|r| r.y >= row_y && r.bottom() <= row_y + 27 && r.x >= 578 && r.w <= 4).collect();
    assert_eq!(bars.len(), 4, "{bars:?}");
    let (bx0, bx1) = (bars.iter().map(|r| r.x).min().unwrap(), bars.iter().map(|r| r.right()).max().unwrap());
    assert!(near(bx1, 597.0 - 18.0 * 0.05, 1.5) && near(bx1 - bx0, 18.0 * 0.9, 1.5), "bars {bars:?}");
    let lock_body = cv.fills.iter().map(|(r, _)| *r).find(|r| r.y >= row_y && r.x > 560 && r.x < bx0 && near(r.w, 11.6 * 10.0 / 12.0, 1.0)).expect("padlock");
    assert!(near(lock_body.right(), bx0 as f32 - 18.0 * 0.05 - 7.2 - 11.6 / 12.0, 1.5), "padlock {lock_body:?}");
    // "Esquecer todas as redes": the last line, 8 px apart, inside the body when focused
    press(&mut a, Action::Up);
    let cv = draw_texts(&mut a);
    let last = pills(&a, &cv)[0];
    assert!(near(last.h, 26.7, 1.0) && last.bottom() <= 426, "{last:?}");
    let card_line = text_at(&cv, "Arquivo no cartão");
    let ssh = text_at(&cv, "SSH pela rede");
    assert!(near(ssh.y - card_line.y, 28.3, 1.0) && near(last.y + 3 - ssh.y, 28.3 + 8.0, 1.5), "gap above the last line");
    // a confirmation: 576 wide from x 32, the options 547.2 x 39.2 from x 46.4, the
    // affirmative on top and the focus on Cancel below
    press(&mut a, Action::A);
    let cv = draw_texts(&mut a);
    let sheet = cv.fills.iter().map(|(r, _)| *r).rev().find(|r| near(r.x, 32.0, 1.0) && near(r.w, 576.0, 1.0)).expect("sheet");
    let pill = pills(&a, &cv).into_iter().last().unwrap();
    assert!(near(pill.x, 46.4, 1.0) && near(pill.w, 547.2, 1.0) && near(pill.h, 39.2, 1.0), "Cancel {pill:?}");
    let yes = text_at(&cv, "Esquecer todas");
    // (a row's label sits 0.475 em, 8 px, under its top)
    assert!(near(pill.y - (yes.y - 8), 39.2, 1.5), "Esquecer todas one row above Cancel");
    // title 28 px, the question 19.2 px in two lines (27 each), as the 2026-12-01 table
    let q = text_at(&cv, "Esquecer todas as redes?");
    assert!(near(q.h, 28.0, 0.5) && q.x == 46 && near(q.y - sheet.y, 14.4 + (32.2 - 28.0 * 1.172) / 2.0, 1.5), "title {q:?}");
    let ask: Vec<_> = cv.texts.iter().filter(|(_, r)| r.h == 19 && r.y > q.y && r.y < pill.y).map(|(_, r)| *r).collect();
    assert_eq!(ask.len(), 2, "two lines: {ask:?}");
    assert!(near(ask[1].y - ask[0].y, 27.0, 1.0));
    assert!(sheet.y > 100 && sheet.bottom() < 380, "{sheet:?}");
    press(&mut a, Action::B);
    // the narrow sheet of a saved network: 16 em (256 px) wide from x 192, its rows 227.2 wide
    {
        let mut s = f.0.lock().unwrap();
        s.nets.iter_mut().find(|n| n.ssid == "Escritorio").unwrap().signal = 30;
    }
    wifi_goto(&mut a, WItem::Scan);
    press(&mut a, Action::A);
    settle(&mut a);
    wifi_goto(&mut a, WItem::Saved(net("Escritorio")));
    press(&mut a, Action::A);
    let cv = draw_texts(&mut a);
    assert!(cv.has_text("Rede salva · protegida"));
    let pill = pills(&a, &cv).into_iter().last().unwrap();
    let sheet = cv.fills.iter().map(|(r, _)| *r).rev().find(|r| r.w >= 255 && r.w <= 353 && r.x > 100 && r.y > 100).expect("narrow sheet");
    // 16 em (256 px) from x 192 with Roboto (its rows 227.2 wide from 206.4); a wider stand-in
    // font widens it up to 22 em, still centered
    if lume_ui::font::Font::bundled().is_some() {
        assert!(near(sheet.x, 192.0, 1.0) && near(sheet.w, 256.0, 1.0), "narrow {sheet:?}");
    }
    assert!((sheet.x - (640 - sheet.right())).abs() <= 1, "centered {sheet:?}");
    assert!(near(pill.x - sheet.x, 14.4, 1.0) && near(pill.w, sheet.w as f32 - 28.8, 1.0) && near(pill.h, 39.2, 1.0), "narrow {pill:?}");
    press(&mut a, Action::B);
    // the WPS sheet: the waiting line with "120 s" on the right, the bar 547.2 x 8.8 under it,
    // 5.6 px apart, and Cancel 12.8 px under the bar
    wifi_goto(&mut a, WItem::Wps);
    f.0.lock().unwrap().wps_polls = 100_000;
    press(&mut a, Action::A);
    let cv = draw_texts(&mut a);
    let wait = text_at(&cv, "Esperando o roteador…");
    let count = text_at(&cv, "120 s");
    assert!(wait.x == 46 && near(count.right(), 593.6, 1.0) && count.y == wait.y, "{wait:?} {count:?}");
    let track = cv.fills.iter().map(|(r, _)| *r).find(|r| near(r.w, 547.2, 1.0) && near(r.h, 8.8, 1.0)).expect("bar");
    // (the line is 27 px, its text centered in it)
    let wait_top = wait.y as f32 - (27.0 - 19.2 * 1.172) / 2.0;
    assert!(near(track.x, 46.4, 1.0) && near(track.y, wait_top + 27.0 + 5.6, 1.5), "bar {track:?}");
    let pill = pills(&a, &cv).into_iter().last().unwrap();
    assert!(near(pill.y - track.bottom(), 12.8, 1.5) && near(pill.w, 547.2, 1.0), "Cancel {pill:?}");
    press(&mut a, Action::B);
    settle(&mut a);
    // the card sheet: the folder in a box 547.2 x 29.6, the two lines in one 51.2 tall; the
    // sheet 350.5 tall with the browser's 42.2 px rows, 6 px less with 39.2 px ones
    wifi_goto(&mut a, WItem::Card);
    press(&mut a, Action::A);
    let cv = draw_texts(&mut a);
    let boxes: Vec<_> = cv.fills.iter().filter(|(r, col)| *col == a.theme.color("tile_bg_opaque") && near(r.w, 547.2, 1.0)).map(|(r, _)| *r).collect();
    assert_eq!(boxes.len(), 2, "{boxes:?}");
    assert!(near(boxes[0].h, 29.6, 1.0) && near(boxes[1].h, 51.2, 1.0) && near(boxes[0].x, 46.4, 1.0), "{boxes:?}");
    let sheet = cv.fills.iter().map(|(r, _)| *r).rev().find(|r| near(r.x, 32.0, 1.0) && near(r.w, 576.0, 1.0)).unwrap();
    assert!(near(sheet.h, 350.5 - 6.0, 2.0) && near(boxes[1].y - boxes[0].y, 213.7 - 145.9, 1.5), "card sheet {sheet:?}");
}

#[test]
fn wifi_keyboard_matches_the_prototype_ruler() {
    let c = card("wifi-kb-ruler", 3, false);
    let (mut a, _) = wifi_open(&c, "pt");
    wifi_goto(&mut a, WItem::Near(net("Cafe_5G")));
    press(&mut a, Action::A);
    type_keys(&mut a, "cafe12");
    let near = |v: i32, want: f32, tol: f32| (v as f32 - want).abs() <= tol;
    let cv = draw_texts(&mut a);
    // header "Senha de" (22.4 px, muted) at (16, 11.2), the network bold after it
    let head = text_at(&cv, "Senha de");
    assert!(near(head.x, 16.0, 0.5) && near(head.y, 11.2, 1.0) && near(head.h, 22.4, 0.5), "{head:?}");
    assert!(text_at(&cv, "Cafe_5G").x > head.right());
    // the field (16, 49.4, 608 x 57.6) with the password in text (28 px) and the count
    let field = cv.fills.iter().map(|(r, _)| *r).find(|r| near(r.w, 608.0, 1.0) && near(r.h, 57.6, 1.0)).expect("field");
    assert!(near(field.x, 16.0, 0.5) && near(field.y, 49.4, 1.0), "{field:?}");
    let pass = text_at(&cv, "cafe12");
    assert!(near(pass.h, 28.0, 0.5) && pass.y > field.y && pass.bottom() < field.bottom());
    assert!(cv.has_text("6 / 63 · mín. 8"));
    // the note under the field, at 114.2, 14.4 px, centered
    let sel = text_at(&cv, "Select");
    assert!(near(sel.h, 14.4, 0.5) && near(sel.y, 114.2 + (19.0 - 14.4 * 1.172) / 2.0, 1.0), "{sel:?}");
    // the keys: rows from 158.4 every 51.5, 46.7 tall; the 10 numbers 47.8 wide from 59.3
    let keys: Vec<_> = cv.fills.iter().map(|(r, _)| *r).filter(|r| near(r.h, 46.7, 1.0)).collect();
    let mut tops: Vec<i32> = keys.iter().map(|r| r.y).collect();
    tops.dedup();
    assert_eq!(tops.len(), 5, "{tops:?}");
    for (i, t) in tops.iter().enumerate() {
        assert!(near(*t, 158.4 + i as f32 * 51.5, 1.5), "row {i} at {t}");
    }
    let first = keys.iter().find(|r| r.y == tops[0]).unwrap();
    assert!(near(first.x, 59.3, 1.0) && near(first.w, 47.8, 1.0), "{first:?}");
    // the symbols' widest row (11 keys) from 33.0 to 607.0
    press(&mut a, Action::X);
    let cv = draw_texts(&mut a);
    let row1: Vec<_> = cv.fills.iter().map(|(r, _)| *r).filter(|r| near(r.h, 46.7, 1.0) && near(r.y, 158.4 + 51.5, 1.5)).collect();
    assert_eq!(row1.len(), 11);
    assert!(near(row1.iter().map(|r| r.x).min().unwrap(), 33.0, 1.0) && near(row1.iter().map(|r| r.right()).max().unwrap(), 607.0, 1.0), "{row1:?}");
    // the last row: ⇧ 55.2 wide, Espaço at least 6.5 of the keys' em (135.2), centered as a whole
    let last: Vec<_> = cv.fills.iter().map(|(r, _)| *r).filter(|r| near(r.h, 46.7, 1.0) && near(r.y, 158.4 + 4.0 * 51.5, 1.5)).collect();
    assert!(last.iter().any(|r| near(r.w, 55.2, 1.0)) && last.iter().any(|r| r.w >= 135), "{last:?}");
    let (l0, l1) = (last.iter().map(|r| r.x).min().unwrap(), last.iter().map(|r| r.right()).max().unwrap());
    assert!((l0 - (640 - l1)).abs() <= 2, "centered {l0} {l1}");
    // the hints on the band of every screen, in one line
    let hint_ys: Vec<i32> = cv.texts.iter().filter(|(_, r)| r.y > 430 && r.h == 19).map(|(_, r)| r.y).collect();
    assert!(hint_ys.len() >= 5 && hint_ys.iter().all(|y| *y == hint_ys[0]));
}

// --- Display > Colors (launcher-adjustments 23.4, the prototype approved on 2026-12-27) ---

const R36S_COLORS: lume_core::colors::Support = lume_core::colors::Support { contrast: true };
const GA36_COLORS: lume_core::colors::Support = lume_core::colors::Support { contrast: false };

/// The Settings on the "Colors" line of Display, in `lang`.
fn at_colors(c: &Card, lang: &str, support: lume_core::colors::Support) -> App<FakeSystem> {
    let mut a = app(c, FakeSystem { colors: Some(support), ..Default::default() });
    a.settings.language = lang.into();
    a.texts = lume_ui::i18n::Texts::load(&repo().join("aports/lume-launcher-data/files/usr/share/lume/i18n"), lang);
    go_dock(&mut a, DockItem::Settings);
    press(&mut a, Action::A);
    a.settings_focus = a.set_rows().iter().position(|r| *r == SetRow::Display).unwrap();
    press(&mut a, Action::A);
    press(&mut a, Action::Up);
    a
}

#[test]
fn colors_only_where_the_display_chip_does_them() {
    let c = card("colors-none", 3, false);
    let mut a = app(&c, FakeSystem::default());
    a.apply_colors();
    assert!(a.sys.color_plans.is_empty());
    assert_eq!(a.panel_rows(SetRow::Display).len(), 2);
    a.sys.colors = Some(R36S_COLORS);
    assert_eq!(a.panel_rows(SetRow::Display).len(), 3);
    // the start with the factory look: every block off
    a.apply_colors();
    assert_eq!(a.sys.color_plans, [lume_core::colors::Plan::default()]);
}

#[test]
fn the_look_follows_the_focus_and_stays() {
    let c = card("colors-looks", 3, false);
    let mut a = at_colors(&c, "en", R36S_COLORS);
    let cv = draw_texts(&mut a);
    assert!(cv.has_text("Colors") && cv.has_text("Default"));
    press(&mut a, Action::Right);
    assert!(a.colors.is_some() && a.sys.color_plans.is_empty(), "opening writes nothing");
    press(&mut a, Action::Down);
    assert_eq!(a.settings.color, "vivid");
    let vivid = lume_core::colors::plan(lume_core::colors::LOOKS[1].1.unwrap(), R36S_COLORS);
    assert_eq!(a.sys.color_plans, [vivid]);
    // A on a look changes nothing, B goes back to the line and keeps it; the next start has it
    press(&mut a, Action::A);
    press(&mut a, Action::B);
    assert!(a.colors.is_none() && a.panel_focus == Some(2));
    assert!(draw_texts(&mut a).has_text("Vivid"));
    let mut b = app(&c, FakeSystem { colors: Some(R36S_COLORS), ..Default::default() });
    b.apply_colors();
    assert_eq!(b.sys.color_plans, [vivid]);
    // the list wraps, up from the first to "Custom", which starts from zero
    press(&mut a, Action::A);
    press(&mut a, Action::Up);
    press(&mut a, Action::Up);
    assert_eq!((a.settings.color.as_str(), a.sys.color_plans.last()), ("custom", Some(&Default::default())));
}

#[test]
fn own_colors_and_back_to_the_default() {
    let c = card("colors-own", 3, false);
    let mut a = at_colors(&c, "en", R36S_COLORS);
    press(&mut a, Action::A);
    press(&mut a, Action::Up);
    press(&mut a, Action::A);
    assert_eq!(a.colors.unwrap().line, Some(0));
    for _ in 0..12 {
        press(&mut a, Action::Right);
    }
    press(&mut a, Action::Down);
    press(&mut a, Action::Left);
    press(&mut a, Action::Down);
    press(&mut a, Action::Left);
    assert_eq!((a.settings.color_saturation, a.settings.color_contrast, a.settings.color_temperature), (10, -1, -1));
    let cv = draw_texts(&mut a);
    assert!(cv.has_text("+10") && cv.has_text("−1") && cv.has_text("Cool 1"));
    // back to the default zeroes them, with no question
    press(&mut a, Action::Down);
    press(&mut a, Action::A);
    assert_eq!((a.settings.color.as_str(), a.settings.color_custom()), ("std", Default::default()));
    assert_eq!(a.colors, Some(Default::default()));
    assert_eq!(a.sys.color_plans.last(), Some(&Default::default()));
    // the GA36: no contrast line
    let mut a = at_colors(&c, "en", GA36_COLORS);
    press(&mut a, Action::A);
    press(&mut a, Action::Up);
    press(&mut a, Action::A);
    let cv = draw_texts(&mut a);
    assert!(cv.has_text("Saturation") && cv.has_text("Temperature") && !cv.has_text("Contrast"));
    press(&mut a, Action::Down);
    press(&mut a, Action::Right);
    assert_eq!((a.settings.color_contrast, a.settings.color_temperature), (0, 1));
}

#[test]
fn colors_have_the_places_of_the_prototype() {
    // the ruler of docs/lume-launcher/design-das-telas.md, at 640x480; the launcher's panel is
    // 0.341 em under the prototype's (the user, 2026-11-15, draw_settings)
    const DOWN: f32 = 0.341 * 16.0;
    let c = card("colors-ruler", 3, false);
    let near = |a: i32, b: f32| (a as f32 - b).abs() <= 1.5;
    for lang in ["en", "pt", "es"] {
        let _ = fs::remove_file(c.root.join("storage/system/lume/settings.toml"));
        let mut a = at_colors(&c, lang, R36S_COLORS);
        let pill = |a: &App<FakeSystem>, cv: &FakeCanvas| {
            let sel = a.theme.color("sel_bg");
            cv.fills.iter().filter(|(r, col)| *col == sel && r.x > 280 && r.y < 424).map(|(r, _)| *r).next_back().unwrap()
        };
        let cv = draw_texts(&mut a);
        assert!(near(pill(&a, &cv).y, 138.0 + DOWN), "{lang}: the Colors line at {}", pill(&a, &cv).y);
        press(&mut a, Action::A);
        for i in 0..7 {
            let cv = draw_texts(&mut a);
            let p = pill(&a, &cv);
            assert!(near(p.y, DOWN + 178.8 + i as f32 * 28.2) && near(p.x, 298.5) && near(p.w, 311.1), "{lang}: look {i} at {p:?}");
            let panel = cv.fills.iter().find(|(r, col)| *col == a.theme.color("panel_bg") && r.w > 300).map(|(r, _)| *r).unwrap();
            let pic = cv.pictures.iter().map(|p| p.1).find(|r| r.w > 300).unwrap();
            assert!(near(pic.y, 81.6 + DOWN) && near(pic.h, 94.0) && near(pic.x, 298.5), "{lang}: {pic:?}");
            assert!(cv.clipped.is_empty(), "{lang}: {:?}", cv.clipped);
            assert!(cv.texts.iter().filter(|(_, r)| r.x > 280 && r.y < 440).all(|(_, r)| r.bottom() <= panel.bottom()), "{lang}: look {i}");
            if i < 6 {
                press(&mut a, Action::Down);
            }
        }
        press(&mut a, Action::A);
        for (i, y) in [178.8, 221.3, 263.9, 306.5].into_iter().enumerate() {
            let cv = draw_texts(&mut a);
            assert!(near(pill(&a, &cv).y, y + DOWN), "{lang}: line {i} at {}", pill(&a, &cv).y);
            assert!(cv.clipped.is_empty(), "{lang}: {:?}", cv.clipped);
            press(&mut a, Action::Down);
        }
        press(&mut a, Action::B);
        press(&mut a, Action::B);
        let cv = draw_texts(&mut a);
        assert_eq!(cv.pictures.iter().filter(|p| p.1.w > 300).count(), 0);
        assert!(a.colors.is_none());
    }
}
