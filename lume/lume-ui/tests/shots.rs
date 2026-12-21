//! The Photos: the pictures of Fn+Y in the launcher (launcher-adjustments 21.2, against the
//! prototype of 21.1, `?tela=fotos*`, ruler of 2026-12-21 in docs/lume-launcher/design-das-telas.md).
//!
//! Runs with the stand-in widths and with the image's Roboto, as tests/ui.rs (its header says
//! how). Every test removes its folder at the end, also when it fails.

use std::collections::BTreeMap;
use std::fs;
use std::path::{Path, PathBuf};

use image::{ImageFormat, Rgb, RgbImage};
use lume_core::catalog::Catalog;
use lume_core::runner::Runner;
use lume_ui::app::{App, DockItem, Ev, Paths, Screen};
use lume_ui::canvas::{FakeCanvas, Rect};
use lume_ui::input::Action;
use lume_ui::system::FakeSystem;

fn repo() -> PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR")).join("../..")
}

/// A card with a few NES games and the pictures folder; removed when dropped.
struct Card {
    root: PathBuf,
    catalog: Catalog,
    runners: BTreeMap<String, Runner>,
}

impl Drop for Card {
    fn drop(&mut self) {
        let _ = fs::remove_dir_all(&self.root);
    }
}

impl Card {
    fn shots(&self) -> PathBuf {
        self.root.join("storage/screenshots")
    }

    fn cache(&self) -> PathBuf {
        self.root.join("storage/system/lume/cache/shots")
    }

    /// A picture `w` x `h` of one color under `name`.
    fn picture(&self, name: &str, w: u32, h: u32, rgb: [u8; 3]) -> PathBuf {
        fs::create_dir_all(self.shots()).unwrap();
        let p = self.shots().join(name);
        RgbImage::from_pixel(w, h, Rgb(rgb)).save_with_format(&p, ImageFormat::Png).unwrap();
        p
    }
}

fn card(name: &str) -> Card {
    let root = std::env::temp_dir().join(format!("lume-ui-shots-{name}-{}", std::process::id()));
    let _ = fs::remove_dir_all(&root);
    let roms = root.join("storage/roms");
    fs::create_dir_all(roms.join("nes")).unwrap();
    for g in ["Alpha", "Beta"] {
        fs::write(roms.join("nes").join(format!("{g}.nes")), g).unwrap();
    }
    let catalog = Catalog::load(&repo().join("aports/lume-games/files/usr/share/lume/systems.json")).unwrap();
    let ctx = lume_index::Ctx { storage: root.join("storage"), catalog: catalog.clone(), tile: lume_index::DEFAULT_TILE };
    for (_, r) in lume_index::update_all(&ctx, &[], false, |_, _, _| {}) {
        r.unwrap();
    }
    let (runners, _) = lume_core::runner::load(&[repo().join("aports/lume-games/files/usr/share/lume/runners.d")], false);
    Card { root, catalog, runners }
}

fn app(c: &Card, lang: &str) -> App<FakeSystem> {
    let p = Paths {
        storage: c.root.join("storage"),
        share: repo().join("aports/lume-launcher-data/files/usr/share/lume"),
        cores: "/usr/lib/libretro".into(),
        runtime: c.root.join("run"),
        ra_cfg: c.root.join("home/.config/retroarch/retroarch.cfg"),
    };
    fs::create_dir_all(&p.runtime).unwrap();
    let mut a = App::new(p, c.catalog.clone(), c.runners.clone(), "aarch64", FakeSystem { batt: Some((82, false)), ..Default::default() });
    a.settings.language = lang.into();
    a.texts = lume_ui::i18n::Texts::load(&repo().join("aports/lume-launcher-data/files/usr/share/lume/i18n"), lang);
    a
}

/// What the watcher thread sends after the first frame and on each change.
fn read_folder(a: &mut App<FakeSystem>, c: &Card) -> bool {
    a.handle(Ev::Shots(lume_core::shots::scan(&c.shots())))
}

fn press(a: &mut App<FakeSystem>, act: Action) {
    a.handle(Ev::Input(act, false));
}

fn drawn(a: &mut App<FakeSystem>) -> FakeCanvas {
    let mut cv = FakeCanvas::new(640, 480);
    a.draw(&mut cv);
    cv
}

/// Draws on the same canvas (the textures live across frames, as on the device).
fn frame(a: &mut App<FakeSystem>, cv: &mut FakeCanvas) {
    a.draw(cv);
}

fn open_photos(a: &mut App<FakeSystem>) {
    a.dock_focus = a.dock.iter().position(|d| *d == DockItem::Shots).expect("the Photos item");
    press(a, Action::A);
    assert_eq!(a.screen, Screen::Shots);
}

fn text(cv: &FakeCanvas, s: &str) -> Rect {
    cv.texts.iter().find(|(x, _)| x == s).map(|(_, r)| *r).unwrap_or_else(|| panic!("no text {s:?} in {:?}", cv.texts.iter().map(|t| &t.0).collect::<Vec<_>>()))
}

fn near(v: i32, want: f32) -> bool {
    (v as f32 - want).abs() <= 1.0
}

#[test]
fn photos_item_only_with_a_picture_right_before_settings() {
    let c = card("item");
    let mut a = app(&c, "en");
    let before = a.dock.clone();
    assert!(!before.contains(&DockItem::Shots));
    // no folder, then an empty folder: no item, nothing to draw again
    assert!(!read_folder(&mut a, &c));
    fs::create_dir_all(c.shots()).unwrap();
    fs::write(c.shots().join("notes.txt"), b"x").unwrap();
    assert!(!read_folder(&mut a, &c));
    assert_eq!(a.dock, before);
    // one picture: the item between Recent and Settings, the focus kept on its item
    a.dock_focus = a.dock.len() - 1;
    c.picture("Alpha-261221-143502.nes.png", 64, 48, [10, 200, 30]);
    assert!(read_folder(&mut a, &c));
    let n = a.dock.len();
    assert_eq!(&a.dock[n - 3..], [DockItem::Recent, DockItem::Shots, DockItem::Settings]);
    assert_eq!(a.dock[a.dock_focus], DockItem::Settings);
    press(&mut a, Action::Left);
    let cv = drawn(&mut a);
    assert!(cv.has_text("Screenshots") && cv.has_text("1 screenshot"), "{:?}", cv.texts);
    // the same folder again: nothing changes
    assert!(!read_folder(&mut a, &c));
}

#[test]
fn grid_and_full_view_match_the_prototype_ruler() {
    let c = card("ruler");
    let mut a = app(&c, "pt");
    for i in 0..4u8 {
        c.picture(&format!("Alpha-26122{i}-143502.nes.png"), 640, 480, [i * 40, 120, 200]);
    }
    read_folder(&mut a, &c);
    open_photos(&mut a);
    let mut cv = FakeCanvas::new(640, 480);
    frame(&mut a, &mut cv);
    // the header: "Fotos" at (1 em, 1 em), 19.2 px, as the game grid's title
    let t = text(&cv, "Fotos");
    assert!(near(t.x, 16.0) && near(t.y, 16.0) && near(t.h, 19.2), "title {t:?}");
    // the tiles: 3 a row, 195.2 wide, 11.2 apart from x 16 (the prototype's), y 56.4; the
    // height follows the game grid of the launcher (155.9; the prototype's 152.4 comes from
    // its 4 px taller name band)
    let tiles: Vec<Rect> = cv.fills.iter().filter(|(_, col)| *col == a.theme.color("tile_bg")).map(|(r, _)| *r).collect();
    assert_eq!(tiles.len(), 3, "{tiles:?}");
    let second = tiles.iter().find(|r| r.y < 100 && r.x > 200 && r.x < 300).copied().expect("second tile");
    assert!(near(second.x, 222.4) && near(second.y, 56.4) && near(second.w, 195.2) && (second.h as f32 - 152.4).abs() <= 4.0, "{second:?}");
    let third = tiles.iter().find(|r| r.y < 100 && r.x > 400).copied().expect("third tile");
    assert!(near(third.x, 428.8), "{third:?}");
    let below = tiles.iter().find(|r| r.y > 200).copied().expect("second row");
    assert!(near(below.x, 16.0) && (below.y as f32 - 220.0).abs() <= 4.0, "{below:?}");
    // the focused one: 3% larger about its center (201.1 wide at x 13.1)
    let sel = cv.fills.iter().find(|(_, col)| *col == a.theme.color("tile_bg_sel")).map(|(r, _)| *r).unwrap();
    assert!(near(sel.x, 13.1) && near(sel.w, 201.1), "{sel:?}");
    // each picture drawn inside its tile, its shape kept (4:3)
    assert_eq!(cv.pictures.len(), 4);
    for (src, dst) in &cv.pictures {
        assert!(((dst.w as f32 / dst.h as f32) - src.w as f32 / src.h as f32).abs() < 0.03, "{src:?} {dst:?}");
    }
    // the name band, the date on the left and "1 / 4" on the right of the counter line
    let band = text(&cv, "Alpha · NES");
    assert!(band.y >= 385 && band.bottom() <= 419 && near(band.x + band.w / 2, 320.0), "{band:?}");
    let count = text(&cv, "1 / 4");
    assert!(near(count.right(), 620.8) && count.y >= 418 && count.bottom() <= 442, "{count:?}");
    let date = text(&cv, "23/12/2026 14:35");
    assert!(near(date.x, 16.0) && date.y == count.y, "{date:?}");
    // the hints: X Apagar, B Voltar, A Ver (Nintendo order)
    let (x, b, ver) = (text(&cv, "Apagar"), text(&cv, "Voltar"), text(&cv, "Ver"));
    assert!(x.x < b.x && b.x < ver.x && ver.y > 440);
    // the thumbnails: made once and kept on the card
    assert_eq!(a.shots.decoded, 4);
    assert_eq!(fs::read_dir(c.cache()).unwrap().count(), 4);
    // the full view: the picture on the whole screen, the caption and the hints over it
    press(&mut a, Action::A);
    frame(&mut a, &mut cv);
    assert!(cv.pictures.iter().any(|(_, d)| *d == Rect::new(0, 0, 640, 480)), "{:?}", cv.pictures);
    let cap = text(&cv, "Alpha · NES");
    let pos = text(&cv, "23/12/2026 14:35 · 1 / 4");
    assert!(near(cap.x, 16.0) && near(pos.right(), 624.0) && cap.y == pos.y && cap.bottom() <= 442 && cap.y > 400, "{cap:?} {pos:?}");
    assert!(cv.has_text("Passar") && cv.has_text("Apagar") && cv.has_text("Voltar"));
    // only the full picture holds a texture now; ◀▶ pass, wrapping
    assert_eq!(a.shots.textures(), 1);
    press(&mut a, Action::Left);
    frame(&mut a, &mut cv);
    assert!(cv.has_text("20/12/2026 14:35 · 4 / 4"));
    press(&mut a, Action::Right);
    press(&mut a, Action::Right);
    frame(&mut a, &mut cv);
    assert!(cv.has_text("22/12/2026 14:35 · 2 / 4"));
    // B: the grid, on the picture seen last
    press(&mut a, Action::B);
    frame(&mut a, &mut cv);
    assert!(cv.has_text("2 / 4"));
    // out of the screen every texture goes; back in, the thumbnails come from the card
    press(&mut a, Action::B);
    frame(&mut a, &mut cv);
    assert_eq!(a.shots.textures(), 0);
    let decoded = a.shots.decoded;
    press(&mut a, Action::A);
    frame(&mut a, &mut cv);
    assert_eq!(a.shots.decoded, decoded, "the thumbnails are read back, not decoded again");
}

#[test]
fn many_pictures_scroll_newest_first_and_keep_only_the_tiles_on_screen() {
    let c = card("many");
    let mut a = app(&c, "en");
    for d in 1..=14u8 {
        c.picture(&format!("Beta-2612{d:02}-090000.nes.png"), 32, 24, [d * 10, 0, 0]);
    }
    read_folder(&mut a, &c);
    open_photos(&mut a);
    let mut cv = FakeCanvas::new(640, 480);
    frame(&mut a, &mut cv);
    assert!(cv.has_text("1 / 14") && cv.has_text("14/12/2026 09:00"), "newest first");
    // down a row (3), right, down again: the grid scrolls one row
    press(&mut a, Action::Down);
    press(&mut a, Action::Down);
    frame(&mut a, &mut cv);
    assert!(cv.has_text("7 / 14") && cv.has_text("08/12/2026 09:00"));
    assert_eq!(a.shots.top, 1);
    // R1: a page (6) on; at the last row down stays; up a row
    press(&mut a, Action::R1);
    frame(&mut a, &mut cv);
    assert!(cv.has_text("13 / 14"));
    press(&mut a, Action::Down);
    frame(&mut a, &mut cv);
    assert!(cv.has_text("13 / 14"), "the last row has no tile below");
    press(&mut a, Action::Right);
    press(&mut a, Action::Right);
    frame(&mut a, &mut cv);
    assert!(cv.has_text("14 / 14") && cv.has_text("01/12/2026 09:00"));
    // the textures: only the tiles on screen (2 rows of 3, the last row has 2 tiles)
    assert!(a.shots.textures() <= 6, "{}", a.shots.textures());
    press(&mut a, Action::L1);
    press(&mut a, Action::L1);
    press(&mut a, Action::L1);
    frame(&mut a, &mut cv);
    assert!(cv.has_text("1 / 14") && a.shots.top == 0);
    assert!(a.shots.textures() <= 6);
}

#[test]
fn a_corrupt_picture_says_so_is_not_decoded_twice_and_can_be_deleted() {
    let c = card("corrupt");
    let mut a = app(&c, "en");
    c.picture("Alpha-261220-100000.nes.png", 64, 48, [0, 0, 200]);
    fs::write(c.shots().join("Beta-261221-100000.nes.png"), b"not a picture").unwrap();
    read_folder(&mut a, &c);
    open_photos(&mut a);
    let cv = drawn(&mut a);
    // the corrupt one is the newest: focused, its tile says so
    assert!(cv.has_text("Unreadable picture") && cv.has_text("Beta · NES"));
    assert_eq!(cv.pictures.len(), 1, "only the good one has a picture");
    press(&mut a, Action::A);
    let cv = drawn(&mut a);
    assert!(cv.has_text("This image could not be opened") && cv.pictures.is_empty());
    press(&mut a, Action::B);
    press(&mut a, Action::B);
    drawn(&mut a);
    let decoded = a.shots.decoded;
    press(&mut a, Action::A);
    drawn(&mut a);
    assert_eq!(a.shots.decoded, decoded, "the bad file is marked in the cache");
    // deleted like any other
    press(&mut a, Action::X);
    press(&mut a, Action::Up);
    press(&mut a, Action::A);
    assert!(!c.shots().join("Beta-261221-100000.nes.png").exists());
    assert!(drawn(&mut a).has_text("1 / 1"));
}

#[test]
fn delete_asks_with_cancel_focused_and_the_last_one_takes_the_item_away() {
    let c = card("delete");
    let mut a = app(&c, "en");
    let old = c.picture("Alpha-261220-100000.nes.png", 64, 48, [0, 200, 0]);
    let new = c.picture("Beta-261221-100000.nes.png", 64, 48, [200, 0, 0]);
    read_folder(&mut a, &c);
    open_photos(&mut a);
    drawn(&mut a);
    assert_eq!(fs::read_dir(c.cache()).unwrap().count(), 2);
    press(&mut a, Action::X);
    let cv = drawn(&mut a);
    // the standard vertical confirmation: the question, what goes, Delete on top, Cancel focused
    assert!(cv.has_text("Delete this screenshot?"));
    let joined: String = cv.texts.iter().map(|t| t.0.as_str()).collect::<Vec<_>>().join(" ");
    assert!(joined.contains("Beta · NES · 21/12/2026 10:00 ·") && joined.contains("leaves the card."), "{joined}");
    // (the last "Delete": the first one is the X hint under the sheet)
    let del = cv.texts.iter().rev().find(|(x, _)| x == "Delete").map(|(_, r)| *r).unwrap();
    let cancel = text(&cv, "Cancel");
    assert!(del.y < cancel.y);
    let sheet = cv.fills.iter().rev().find(|(r, col)| *col == a.theme.color("panel_bg") && r.w == 576).map(|(r, _)| *r).expect("sheet");
    assert!(near(sheet.x, 32.0) && sheet.y > 100 && sheet.bottom() < 380, "{sheet:?}");
    let pill = cv.fills.iter().rev().find(|(r, col)| *col == a.theme.color("sel_bg") && r.w > 500).map(|(r, _)| *r).unwrap();
    assert!(pill.y <= cancel.y && pill.bottom() >= cancel.bottom(), "Cancel is focused: {pill:?} {cancel:?}");
    // A on Cancel, B, left and right: nothing deleted
    press(&mut a, Action::A);
    press(&mut a, Action::X);
    press(&mut a, Action::Left);
    press(&mut a, Action::Right);
    press(&mut a, Action::B);
    assert!(new.exists() && a.shots.ask.is_none());
    // Delete: the picture and its thumbnail leave the card; the next one moves into the place
    press(&mut a, Action::X);
    press(&mut a, Action::Up);
    press(&mut a, Action::A);
    assert!(!new.exists() && old.exists());
    assert_eq!(fs::read_dir(c.cache()).unwrap().count(), 1);
    let cv = drawn(&mut a);
    assert!(cv.has_text("Screenshot deleted") && cv.has_text("1 / 1") && cv.has_text("Alpha · NES"));
    // the watcher sees the same folder: nothing changes
    assert!(!read_folder(&mut a, &c));
    // the last one, from the full view: back to the Dock, without the item, on Settings
    press(&mut a, Action::A);
    press(&mut a, Action::X);
    press(&mut a, Action::Up);
    press(&mut a, Action::A);
    assert!(!old.exists());
    assert_eq!(a.screen, Screen::Dock);
    assert!(!a.dock.contains(&DockItem::Shots));
    assert_eq!(a.dock[a.dock_focus], DockItem::Settings);
    assert!(drawn(&mut a).has_text("Settings"));
}

#[test]
fn old_names_show_the_game_and_other_names_only_the_date() {
    let c = card("names");
    let mut a = app(&c, "en");
    c.picture("Gamma-261221-100000.png", 32, 24, [1, 2, 3]);
    let pc = c.picture("IMG_0001.png", 32, 24, [1, 2, 3]);
    let f = fs::File::options().write(true).open(&pc).unwrap();
    // 2025-12-17: older than the other
    f.set_modified(std::time::UNIX_EPOCH + std::time::Duration::from_secs(1_766_000_000)).unwrap();
    drop(f);
    read_folder(&mut a, &c);
    open_photos(&mut a);
    let cv = drawn(&mut a);
    // a picture from before 21.2 (or RetroArch's): the game, no system; the date beside
    assert!(cv.has_text("Gamma") && cv.has_text("21/12/2026 10:00"));
    press(&mut a, Action::Right);
    let cv = drawn(&mut a);
    // a name that says nothing: its file's date in the name band, none on the left
    let stamp = lume_core::states::Stamp::local(std::time::UNIX_EPOCH + std::time::Duration::from_secs(1_766_000_000)).unwrap().full();
    assert_eq!(cv.texts.iter().filter(|t| t.0 == stamp).count(), 1, "{:?}", cv.texts);
    assert!(cv.has_text("2 / 2"));
}

#[test]
fn the_saved_focus_on_photos_comes_back_once_the_folder_is_read() {
    let c = card("state");
    c.picture("Alpha-261221-100000.nes.png", 32, 24, [1, 2, 3]);
    fs::create_dir_all(c.root.join("run")).unwrap();
    let st = lume_ui::state::State { screen: "dock".into(), dock: "shots".into(), ..Default::default() };
    st.save(&c.root.join("run")).unwrap();
    let mut a = app(&c, "en");
    // the item is not there before the folder is read (after the first frame)
    assert_eq!(a.dock[a.dock_focus], DockItem::Favorites);
    read_folder(&mut a, &c);
    assert_eq!(a.dock[a.dock_focus], DockItem::Shots);
}

#[test]
fn photos_texts_fit_in_the_three_languages() {
    let c = card("langs");
    // (a longer game name ends with an ellipsis in the name band and the caption, as the
    // prototype's text-overflow)
    for (i, name) in ["Long Game Name-261221-100000.psx.png", "Alpha-261220-100000.nes.png"].iter().enumerate() {
        c.picture(name, 32, 24, [i as u8, 0, 0]);
    }
    for (lang, item, sub, del) in [("en", "Screenshots", "2 screenshots", "Delete this screenshot?"), ("pt", "Fotos", "2 fotos", "Apagar esta foto?"), ("es", "Capturas", "2 capturas", "¿Borrar esta captura?")] {
        let mut a = app(&c, lang);
        read_folder(&mut a, &c);
        a.dock_focus = a.dock.iter().position(|d| *d == DockItem::Shots).unwrap();
        let cv = drawn(&mut a);
        assert!(cv.has_text(item) && cv.has_text(sub), "{lang}: {:?}", cv.texts);
        press(&mut a, Action::A);
        let cv = drawn(&mut a);
        assert!(cv.clipped.is_empty(), "{lang} grid: {:?}", cv.clipped);
        press(&mut a, Action::A);
        let cv = drawn(&mut a);
        assert!(cv.clipped.is_empty(), "{lang} view: {:?}", cv.clipped);
        press(&mut a, Action::X);
        let cv = drawn(&mut a);
        assert!(cv.has_text(del) && cv.clipped.is_empty(), "{lang} confirmation: {:?}", cv.clipped);
        for (s, r) in &cv.texts {
            assert!(r.x >= 0 && r.right() <= 640 && r.y >= 0 && r.bottom() <= 480, "{lang}: {s:?} {r:?}");
        }
    }
}
