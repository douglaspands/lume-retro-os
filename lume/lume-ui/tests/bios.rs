//! The sheet of the missing BIOS files in place of a game (openspec msx-core 2.4, D5, D6, D10),
//! driven with the fake backend against the prototype approved in 2.3
//! (`docs/lume-launcher/prototipo/src/bios.js`; the ruler is in
//! `docs/lume-launcher/design-das-telas.md`, 640x480, 1 em = 16 px).
//!
//! Runs as tests/ui.rs (both font runs, see its header).

mod common;

use std::fs;
use std::path::PathBuf;

use common::{draw, press};
use lume_core::catalog::Catalog;
use lume_core::testdir::TestDir;
use lume_core::zipnames::fake;
use lume_ui::app::{warn_color, App, DockItem, Ev, Exit, Screen};
use lume_ui::canvas::{FakeCanvas, Rect};
use lume_ui::input::Action;
use lume_ui::system::FakeSystem;

const DISK: [&str; 3] = ["MSX2P.rom", "MSX2PEXT.rom", "PANASONICDISK.rom"];
const COL: &str = "coleco.rom";

struct Card {
    root: PathBuf,
    catalog: Catalog,
    /// removes `root` when the card goes out of scope
    _guard: TestDir,
}

impl Card {
    /// A BIOS file at `path` under `bios/`.
    fn bios(&self, path: &str) {
        let p = self.root.join("storage/bios").join(path);
        fs::create_dir_all(p.parent().unwrap()).unwrap();
        fs::write(p, b"x").unwrap();
    }
}

/// A card with one MSX game of each type, loose and zipped (`textdisk.zip` has a text before the
/// disk), ColecoVision games and a system that asks for a BIOS without naming game types.
fn card(name: &str) -> Card {
    let guard = TestDir::new(&format!("lume-ui-bios-{name}"));
    let root = guard.to_path_buf();
    let roms = root.join("storage/roms");
    for s in ["msx", "colecovision", "segacd"] {
        fs::create_dir_all(roms.join(s)).unwrap();
    }
    for ext in ["rom", "dsk", "cas", "m3u"] {
        fs::write(roms.join(format!("msx/{ext}.{ext}")), b"x").unwrap();
        fs::write(roms.join(format!("msx/{ext}zip.zip")), fake(&[&format!("inside.{ext}")], "")).unwrap();
    }
    fs::write(roms.join("msx/textdisk.zip"), fake(&["read me.txt", "inside.dsk"], "")).unwrap();
    fs::write(roms.join("msx/textrom.zip"), fake(&["read me.txt", "inside.rom"], "")).unwrap();
    fs::write(roms.join("msx/seven.7z"), b"7z").unwrap();
    fs::write(roms.join("colecovision/loose.col"), b"x").unwrap();
    fs::write(roms.join("colecovision/zipped.zip"), fake(&["read me.txt", "inside.col"], "")).unwrap();
    fs::write(roms.join("colecovision/seven.7z"), b"7z").unwrap();
    fs::write(roms.join("segacd/disc.chd"), b"x").unwrap();
    let catalog = common::catalog();
    common::index(&root, &catalog);
    Card { root, catalog, _guard: guard }
}

fn app(c: &Card, lang: &str) -> App<FakeSystem> {
    let mut a = App::new(common::paths(&c.root), c.catalog.clone(), common::runners(), "aarch64", FakeSystem::default());
    a.settings.language = lang.into();
    a.texts = common::texts(lang);
    a
}

/// "Start game" of the menu of `file`, from its system's list, in a launcher just started.
fn start(c: &Card, lang: &str, system: &str, file: &str) -> App<FakeSystem> {
    let mut a = app(c, lang);
    a.focus_game(system, file).unwrap_or_else(|e| panic!("{system}/{file}: {e}"));
    press(&mut a, Action::A);
    press(&mut a, Action::A);
    a
}

fn opened(c: &Card, a: &App<FakeSystem>) -> bool {
    let file = c.root.join("run/launch").exists();
    assert_eq!(a.exit == Some(Exit::Launch), file, "the exit and the launch file go together");
    file
}

/// The files the sheet lists (what follows each bullet); empty when it is not on the screen.
fn listed(cv: &FakeCanvas) -> Vec<String> {
    cv.texts.windows(2).filter(|w| w[0].0 == "•").map(|w| w[1].0.clone()).collect()
}

/// The game opens (and its launch file is taken away for the next one).
fn opens(c: &Card, system: &str, file: &str) {
    let a = start(c, "en", system, file);
    assert!(opened(c, &a) && !a.overlay_open(), "{system}/{file} should open");
    fs::remove_file(c.root.join("run/launch")).unwrap();
}

/// The sheet asks for `files`, the game does not open, and A or B go back to it.
fn asks(c: &Card, system: &str, file: &str, files: &[&str]) {
    for close in [Action::A, Action::B] {
        let mut a = start(c, "en", system, file);
        assert!(!opened(c, &a) && a.overlay_open(), "{system}/{file} should not open");
        assert_eq!(listed(&draw(&mut a)), files, "{system}/{file}");
        // the other buttons do nothing
        for other in [Action::Up, Action::Down, Action::X, Action::Y] {
            press(&mut a, other);
        }
        assert_eq!(listed(&draw(&mut a)), files, "{system}/{file}");
        press(&mut a, close);
        assert!(!a.overlay_open() && !opened(c, &a) && a.screen == Screen::Grid);
        assert_eq!((a.current_state().game_system.as_str(), a.current_state().game_path.as_str()), (system, file));
        assert!(listed(&draw(&mut a)).is_empty());
    }
}

#[test]
fn a_disk_or_a_tape_without_the_bios_shows_the_sheet_and_a_cartridge_opens() {
    let c = card("none");
    for f in ["rom.rom", "romzip.zip", "textrom.zip"] {
        opens(&c, "msx", f);
    }
    for f in ["dsk.dsk", "m3u.m3u", "dskzip.zip", "m3uzip.zip", "textdisk.zip"] {
        asks(&c, "msx", f, &DISK);
    }
    for f in ["cas.cas", "caszip.zip"] {
        asks(&c, "msx", f, &DISK[..2]);
    }
    // the names inside a .7z are not read
    opens(&c, "msx", "seven.7z");
    // a BIOS that names no game type is not checked: as before
    opens(&c, "segacd", "disc.chd");
}

#[test]
fn a_complete_generation_opens_everything() {
    // the MSX2+ loose in bios/, and the MSX2 alone in the blueMSX folder
    let shared = "Machines/Shared Roms/";
    for (name, dir, files) in [("msx2p", "", DISK), ("msx2", shared, ["MSX2.rom", "MSX2EXT.rom", "PHILIPSDISK.rom"])] {
        let c = card(name);
        for f in files {
            c.bios(&format!("{dir}{f}"));
        }
        for f in ["rom.rom", "dsk.dsk", "m3u.m3u", "cas.cas", "romzip.zip", "dskzip.zip", "m3uzip.zip", "caszip.zip", "textdisk.zip"] {
            opens(&c, "msx", f);
        }
    }
}

#[test]
fn a_partial_generation_asks_only_for_what_is_missing() {
    let c = card("partial");
    c.bios("MSX2P.rom");
    c.bios("MSX2.rom");
    asks(&c, "msx", "dsk.dsk", &DISK[1..]);
    asks(&c, "msx", "caszip.zip", &DISK[1..2]);
    opens(&c, "msx", "rom.rom");
    // the tape's set is complete, the disk's still lacks one
    c.bios("MSX2PEXT.rom");
    opens(&c, "msx", "cas.cas");
    asks(&c, "msx", "textdisk.zip", &DISK[2..]);
}

#[test]
fn colecovision_never_opens_without_its_bios() {
    let games = ["loose.col", "zipped.zip", "seven.7z"];
    for (name, place) in [("col", COL.to_string()), ("colown", format!("Machines/COL - ColecoVision/{COL}"))] {
        let c = card(name);
        for f in games {
            asks(&c, "colecovision", f, &[COL]);
        }
        c.bios(&place);
        for f in games {
            opens(&c, "colecovision", f);
        }
    }
}

#[test]
fn favorites_recents_search_and_save_states_go_through_the_check() {
    let c = card("paths");
    let ctx = lume_index::Ctx { storage: c.root.join("storage"), catalog: c.catalog.clone(), tile: lume_index::DEFAULT_TILE };
    lume_index::set_favorite(&ctx, "msx", "dsk.dsk", true).unwrap();
    lume_index::touch(&ctx, "msx", "dsk.dsk", 1000).unwrap();
    for item in [DockItem::Favorites, DockItem::Recent] {
        let mut a = app(&c, "en");
        a.dock_focus = a.dock.iter().position(|d| *d == item).unwrap();
        for _ in 0..3 {
            press(&mut a, Action::A);
        }
        assert_eq!(listed(&draw(&mut a)), DISK, "{item:?}");
        press(&mut a, Action::B);
        assert!(!opened(&c, &a) && a.focused_name().as_deref() == Some("dsk"), "{item:?}");
    }
    // a filtered list: closing the sheet keeps the search
    let mut a = app(&c, "en");
    a.focus_system("msx").unwrap();
    press(&mut a, Action::A);
    a.search("textdisk");
    press(&mut a, Action::A);
    press(&mut a, Action::A);
    assert_eq!(listed(&draw(&mut a)), DISK);
    press(&mut a, Action::A);
    assert_eq!((a.current_state().filter.as_str(), a.focused_name().as_deref()), ("textdisk", Some("textdisk")));
    // from a save state
    let states = c.root.join("storage/states/msx");
    fs::create_dir_all(&states).unwrap();
    fs::write(states.join("dsk.state1"), b"x").unwrap();
    let mut a = app(&c, "en");
    a.focus_game("msx", "dsk.dsk").unwrap();
    for b in [Action::A, Action::Down, Action::A, Action::A] {
        press(&mut a, b);
    }
    assert_eq!(listed(&draw(&mut a)), DISK);
    assert!(!opened(&c, &a));
    // a request of the launcher's `cmd` does not jump over the sheet
    a.handle(Ev::Control("focus colecovision".into()));
    assert_eq!(listed(&draw(&mut a)), DISK);
}

/// All the texts of the frame joined, in drawing order.
fn all_text(cv: &FakeCanvas) -> String {
    cv.texts.iter().map(|(t, _)| t.as_str()).collect::<Vec<_>>().join(" ")
}

#[test]
fn the_texts_in_the_three_languages() {
    let c = card("langs");
    let two = card("langs-one");
    two.bios(DISK[0]);
    two.bios(DISK[1]);
    for (lang, disk, tape, one, col) in [
        (
            "pt",
            "Faltam arquivos do MSX|Jogos em disquete precisam da BIOS original. Copie estes arquivos para a pasta bios/ do cartão:",
            "Faltam arquivos do MSX|Jogos em fita precisam da BIOS original. Copie estes arquivos para a pasta bios/ do cartão:",
            "Falta um arquivo do MSX|Jogos em disquete precisam da BIOS original. Copie este arquivo para a pasta bios/ do cartão:",
            "Falta um arquivo do ColecoVision|O ColecoVision precisa da BIOS original. Copie este arquivo para a pasta bios/ do cartão:",
        ),
        (
            "en",
            "MSX files are missing|Disk games need the original BIOS. Copy these files to the bios/ folder of the card:",
            "MSX files are missing|Tape games need the original BIOS. Copy these files to the bios/ folder of the card:",
            "An MSX file is missing|Disk games need the original BIOS. Copy this file to the bios/ folder of the card:",
            "A ColecoVision file is missing|ColecoVision needs the original BIOS. Copy this file to the bios/ folder of the card:",
        ),
        (
            "es",
            "Faltan archivos del MSX|Los juegos en disquete necesitan la BIOS original. Copia estos archivos en la carpeta bios/ de la tarjeta:",
            "Faltan archivos del MSX|Los juegos en cinta necesitan la BIOS original. Copia estos archivos en la carpeta bios/ de la tarjeta:",
            "Falta un archivo del MSX|Los juegos en disquete necesitan la BIOS original. Copia este archivo en la carpeta bios/ de la tarjeta:",
            "Falta un archivo del ColecoVision|El ColecoVision necesita la BIOS original. Copia este archivo en la carpeta bios/ de la tarjeta:",
        ),
    ] {
        for (card, system, file, want) in [(&c, "msx", "dsk.dsk", disk), (&c, "msx", "cas.cas", tape), (&two, "msx", "dsk.dsk", one), (&c, "colecovision", "zipped.zip", col)] {
            let mut a = start(card, lang, system, file);
            let cv = draw(&mut a);
            assert!(all_text(&cv).contains(&want.replace('|', " ")), "{lang} {file}: {:?}", cv.texts);
            assert!(cv.clipped.is_empty(), "{lang} {file}: {:?}", cv.clipped);
        }
    }
}

/// second-card D17: the files of a set divided between the two cards.
#[test]
fn a_bios_divided_between_the_cards_asks_to_put_it_together() {
    let c = card("apart");
    c.bios(DISK[0]);
    let two = c.root.join("storage2/bios");
    fs::create_dir_all(&two).unwrap();
    for (more, want, texts) in [
        (DISK[1], &DISK[1..], ["Ponha estes arquivos junto dos outros, na pasta bios/ do mesmo cartão:", "Put these files with the others, in the bios/ folder of the same card:", "Pon estos archivos junto a los otros, en la carpeta bios/ de la misma tarjeta:"]),
        (DISK[2], &DISK[..1], ["Ponha este arquivo junto dos outros, na pasta bios/ do mesmo cartão:", "Put this file with the others, in the bios/ folder of the same card:", "Pon este archivo junto a los otros, en la carpeta bios/ de la misma tarjeta:"]),
    ] {
        fs::write(two.join(more), b"x").unwrap();
        for (lang, text) in ["pt", "en", "es"].iter().zip(texts) {
            let mut a = start(&c, lang, "msx", "dsk.dsk");
            let cv = draw(&mut a);
            assert_eq!(listed(&cv), want);
            assert!(all_text(&cv).contains(text), "{lang}: {:?}", cv.texts);
            assert!(cv.clipped.is_empty(), "{lang}: {:?}", cv.clipped);
        }
    }
    // whole on card 2: the game opens
    fs::write(two.join(DISK[0]), b"x").unwrap();
    opens(&c, "msx", "dsk.dsk");
}

/// One pixel of room: both edges of a box are rounded (and the table to a tenth).
fn near(what: &str, got: i32, want: f32) {
    assert!((got as f32 - want).abs() <= 1.1, "{what}: {got}, the prototype has {want}");
}

#[test]
fn the_sheet_follows_the_ruler_of_the_prototype() {
    let c = card("ruler");
    let one = card("ruler-one");
    one.bios(DISK[0]);
    one.bios(DISK[1]);
    // the table of design-das-telas.md: sheet y and height, title y, text y, files y, OK y
    let screens: [(&Card, &str, &str, usize, [f32; 6]); 4] = [
        (&c, "msx", "dsk.dsk", 3, [84.3, 311.4, 98.7, 137.6, 235.0, 339.1]),
        (&c, "msx", "cas.cas", 2, [99.4, 281.2, 113.8, 152.7, 250.1, 324.0]),
        (&one, "msx", "dsk.dsk", 1, [114.5, 251.0, 128.9, 167.8, 265.2, 308.9]),
        (&c, "colecovision", "loose.col", 1, [114.5, 251.0, 128.9, 167.8, 265.2, 308.9]),
    ];
    // what a line of text adds above the glyphs' box (its line height minus 1.172 of the size)
    let lead = |line: f32, px: f32| (line - px * 1.172) / 2.0;
    for lang in ["pt", "en", "es"] {
        for (card, system, file, files, [sheet_y, sheet_h, title_y, text_y, files_y, ok_y]) in screens {
            let mut a = start(card, lang, system, file);
            let (bg, sel, fg, muted, accent) = (a.theme.color("panel_bg"), a.theme.color("sel_bg"), a.theme.color("fg"), a.theme.color("muted"), a.theme.color("accent"));
            let cv = draw(&mut a);
            let at = |i: usize| (cv.texts[i].1, cv.text_colors[i]);
            let first = cv.texts.iter().position(|(t, _)| t == "•").unwrap();
            // the title is in the warning red, the paragraph runs from it up to the list
            let title = cv.text_colors.iter().position(|k| *k == warn_color(fg)).unwrap();
            let titles = cv.text_colors.iter().filter(|k| **k == warn_color(fg)).count();
            let text = title + titles;
            let mut tops: Vec<i32> = cv.texts[text..first].iter().map(|(_, r)| r.y).collect();
            tops.dedup();
            // the prototype's table holds for a title of 1 line and a text of 3: a line more or
            // less (the stand-in widths; the shorter English in Roboto) moves the centered sheet by
            // half of it
            if lume_ui::font::Font::bundled().is_some() && system == "msx" && lang != "en" {
                assert_eq!((titles, tops.len()), (1, 3), "{lang} {file}: {:?}", cv.texts);
            }
            let title_more = (titles as f32 - 1.0) * 32.2;
            let more = (tops.len() as f32 - 3.0) * 30.24 + title_more;
            let (up, down) = (-more / 2.0, more / 2.0);
            let sheet: Rect = cv.fills.iter().rev().find(|(r, k)| *k == bg && r.w > 300).unwrap().0;
            assert_eq!((sheet.x, sheet.w), (96, 448), "{lang} {file}");
            near("sheet y", sheet.y, sheet_y + up);
            near("sheet height", sheet.h, sheet_h + more);
            near("title x", at(title).0.x, 110.4);
            near("title y", at(title).0.y, title_y + up + lead(32.2, 28.0));
            assert_eq!(at(title).0.h, 28);
            near("text y", tops[0], text_y + up + title_more + lead(30.24, 22.4));
            assert_eq!((at(text).0.h, at(text).1), (22, muted));
            let folder = cv.texts.iter().position(|(t, _)| t == "bios/").unwrap();
            assert_eq!(at(folder).1, fg);
            for i in 0..files {
                let y = files_y + down + i as f32 * 30.24 + lead(30.24, 22.4);
                let (dot, name) = (at(first + 2 * i), at(first + 2 * i + 1));
                near("bullet x", dot.0.x, 114.9);
                near("bullet y", dot.0.y, y);
                near("file x", name.0.x, 132.8);
                near("file y", name.0.y, y);
                assert_eq!((name.0.h, name.1, dot.1), (22, fg, accent));
            }
            let ok: Rect = cv.fills.iter().rev().find(|(r, k)| *k == sel && r.w > 300).unwrap().0;
            near("OK x", ok.x, 110.4);
            near("OK y", ok.y, ok_y + down);
            near("OK width", ok.w, 419.2);
            near("OK height", ok.h, 42.2);
            let label = cv.texts.iter().rposition(|(t, _)| t == "OK").unwrap();
            assert_eq!((at(label).0.h, at(label).1), (20, a.theme.color("sel_fg")));
            assert!(cv.clipped.is_empty(), "{lang} {file}: {:?}", cv.clipped);
            // every text of the sheet inside it
            for (t, r) in &cv.texts[title..=label] {
                assert!(r.x >= sheet.x && r.right() <= sheet.right() && r.y >= sheet.y && r.bottom() <= sheet.bottom(), "{lang} {file}: {t} {r:?}");
            }
        }
    }
}
