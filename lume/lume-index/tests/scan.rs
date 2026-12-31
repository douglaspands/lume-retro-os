//! lume-index against a fixture card (tasks 5.1, 5.2 and 5.4 of lume-launcher).

use std::fs;
use std::path::{Path, PathBuf};

use image::{ImageFormat, Rgb, RgbImage};
use lume_core::catalog::Catalog;
use lume_core::testdir::TestDir;
use lume_index::gamelist::Gamelist;
use lume_index::index::{Index, FLAG_FAVORITE, NO_THUMB};
use lume_index::{update_all, Ctx, DEFAULT_TILE};

const FIXTURE: &str = include_str!("fixtures/snes-gamelist.xml");

/// The context of the fixture card; its folder goes away with it.
struct Card {
    ctx: Ctx,
    _guard: TestDir,
}

impl std::ops::Deref for Card {
    type Target = Ctx;
    fn deref(&self) -> &Ctx {
        &self.ctx
    }
}

fn card(name: &str) -> Card {
    let guard = TestDir::new(&format!("lume-scan-{name}"));
    let root = guard.to_path_buf();
    let snes = root.join("roms/snes");
    fs::create_dir_all(snes.join("images")).unwrap();
    fs::write(snes.join("gamelist.xml"), FIXTURE).unwrap();
    fs::write(snes.join("Alpha Quest (USA).sfc"), b"rom-a").unwrap();
    fs::write(snes.join("Beta Racer.smc"), b"rom-b").unwrap();
    RgbImage::from_pixel(20, 20, Rgb([200, 10, 10]))
        .save_with_format(snes.join("images/Alpha Quest (USA)-image.png"), ImageFormat::Png)
        .unwrap();
    // media folders are never games, even with a game extension
    fs::write(snes.join("images/stray.sfc"), b"x").unwrap();
    fs::create_dir_all(snes.join("media")).unwrap();
    fs::write(snes.join("media/other.sfc"), b"x").unwrap();
    fs::write(snes.join(".hidden.sfc"), b"x").unwrap();
    fs::write(snes.join("readme.txt"), b"x").unwrap();
    let catalog = Catalog::load(&Path::new(env!("CARGO_MANIFEST_DIR")).join("../../aports/lume-games/files/usr/share/lume/systems.json")).unwrap();
    Card { ctx: Ctx { storage: root, catalog, tile: DEFAULT_TILE }, _guard: guard }
}

fn snes_dir(ctx: &Ctx) -> PathBuf {
    ctx.roms().join("snes")
}

fn scan(ctx: &Ctx) {
    for (id, r) in update_all(ctx, &["snes".to_string()], false, |_, _, _| {}) {
        r.unwrap_or_else(|e| panic!("{id}: {e}"));
    }
}

fn index(ctx: &Ctx) -> Index {
    Index::open(&ctx.index_path("snes")).unwrap()
}

#[test]
fn scraper_entries_kept_and_new_game_added() {
    let ctx = card("scraper");
    fs::write(snes_dir(&ctx).join("Gamma (Rev 1).sfc"), b"rom-c").unwrap();
    scan(&ctx);
    let text = fs::read_to_string(snes_dir(&ctx).join("gamelist.xml")).unwrap();
    // the old document is a byte-for-byte prefix up to the last existing entry
    let cut = FIXTURE.rfind("</game>").unwrap() + "</game>".len();
    assert!(text.starts_with(&FIXTURE[..cut]));
    assert!(text.contains("<scraperextra lang=\"xx\">must stay</scraperextra>"));
    let gl = Gamelist::parse(text, &snes_dir(&ctx)).unwrap();
    assert_eq!(gl.find("Gamma (Rev 1).sfc").unwrap().field("name"), Some("Gamma (Rev 1)"));

    let idx = index(&ctx);
    let names: Vec<&str> = (0..idx.len()).map(|i| idx.name(i)).collect();
    assert_eq!(names, ["Alpha Quest", "Beta Racer", "Gamma (Rev 1)"]);
    let beta = idx.game(1);
    assert_eq!(beta.flags & FLAG_FAVORITE, FLAG_FAVORITE);
    assert_eq!(beta.playcount, 7);
    assert!(beta.lastplayed > 0);
    assert_ne!(idx.game(0).thumb, NO_THUMB);
    assert_eq!(idx.game(2).thumb, NO_THUMB);
    // the generation counter tells the interface
    assert_eq!(lume_index::index::read_gen(&ctx.gen_path()), 1);
}

#[test]
fn unchanged_gamelist_is_not_written() {
    let ctx = card("unchanged");
    let gl = snes_dir(&ctx).join("gamelist.xml");
    scan(&ctx);
    let before = fs::metadata(&gl).unwrap().modified().unwrap();
    let gen = lume_index::index::read_gen(&ctx.gen_path());
    std::thread::sleep(std::time::Duration::from_millis(20));
    scan(&ctx);
    // forced pass (reads the XML) also leaves it alone
    for (_, r) in update_all(&ctx, &["snes".to_string()], true, |_, _, _| {}) {
        r.unwrap();
    }
    assert_eq!(fs::metadata(&gl).unwrap().modified().unwrap(), before);
    assert_eq!(fs::read_to_string(&gl).unwrap(), FIXTURE);
    assert_eq!(lume_index::index::read_gen(&ctx.gen_path()), gen);
}

#[test]
fn a_cover_replaced_under_the_same_name_is_shown() {
    let ctx = card("cover");
    let result = || update_all(&ctx, &["snes".to_string()], false, |_, _, _| {}).remove(0).1.unwrap();
    let cover = snes_dir(&ctx).join("images/Alpha Quest (USA)-image.png");
    let paint = |rgb| RgbImage::from_pixel(24, 20, Rgb(rgb)).save_with_format(&cover, ImageFormat::Png).unwrap();
    result();
    assert!(result().skipped);
    paint([10, 200, 10]);
    let r = result();
    assert!(!r.skipped && r.index_changed, "{r:?}");
    assert!(result().skipped);
    // gone, and back
    fs::remove_file(&cover).unwrap();
    result();
    assert_eq!(index(&ctx).game(0).thumb, NO_THUMB);
    assert!(result().skipped);
    paint([10, 10, 200]);
    result();
    assert_ne!(index(&ctx).game(0).thumb, NO_THUMB);
}

#[test]
fn removed_rom_keeps_metadata_and_comes_back_with_cover() {
    let ctx = card("removed");
    scan(&ctx);
    let rom = snes_dir(&ctx).join("Alpha Quest (USA).sfc");
    fs::remove_file(&rom).unwrap();
    scan(&ctx);
    let idx = index(&ctx);
    assert_eq!(idx.len(), 1);
    assert_eq!(idx.name(0), "Beta Racer");
    // still in the XML, with its image; the image file is still there
    let text = fs::read_to_string(snes_dir(&ctx).join("gamelist.xml")).unwrap();
    assert_eq!(text, FIXTURE);
    assert!(snes_dir(&ctx).join("images/Alpha Quest (USA)-image.png").exists());

    fs::write(&rom, b"rom-a").unwrap();
    scan(&ctx);
    let idx = index(&ctx);
    assert_eq!(idx.len(), 2);
    assert_eq!(idx.name(0), "Alpha Quest");
    assert_ne!(idx.game(0).thumb, NO_THUMB);
}

#[test]
fn ports_scan_only_the_top_folder() {
    // a synthetic PortMaster layout: scripts directly in roms/ports are games, the helper
    // scripts of a port and the PortMaster folder are not
    let ctx = card("ports");
    let ports = ctx.roms().join("ports");
    fs::create_dir_all(ports.join("foo/bin")).unwrap();
    fs::create_dir_all(ports.join("PortMaster/utils")).unwrap();
    fs::write(ports.join("Foo.sh"), b"#!/bin/bash").unwrap();
    fs::write(ports.join("PortMaster.sh"), b"#!/bin/bash").unwrap();
    fs::write(ports.join("foo/helper.sh"), b"x").unwrap();
    fs::write(ports.join("foo/bin/run.sh"), b"x").unwrap();
    fs::write(ports.join("foo/foo.gptk"), b"x").unwrap();
    fs::write(ports.join("foo/port.json"), b"{}").unwrap();
    fs::write(ports.join("PortMaster/harbourmaster.sh"), b"x").unwrap();
    fs::write(ports.join("PortMaster/utils/pm.sh"), b"x").unwrap();
    let sys = ctx.catalog.systems.iter().find(|s| s.id == "ports").unwrap();
    let rels: Vec<String> = lume_index::scan(&ports, sys).into_iter().map(|f| f.rel).collect();
    assert_eq!(rels, ["Foo.sh", "PortMaster.sh"]);
    // other systems keep the default depth
    let snes = ctx.catalog.systems.iter().find(|s| s.id == "snes").unwrap();
    assert_eq!(snes.max_scan_depth(), 8);
    fs::create_dir_all(snes_dir(&ctx).join("a/b")).unwrap();
    fs::write(snes_dir(&ctx).join("a/b/Deep.sfc"), b"x").unwrap();
    let rels: Vec<String> = lume_index::scan(&snes_dir(&ctx), snes).into_iter().map(|f| f.rel).collect();
    assert!(rels.contains(&"a/b/Deep.sfc".to_string()));
}

#[test]
fn truncated_index_is_rebuilt() {
    let ctx = card("truncated");
    scan(&ctx);
    let p = ctx.index_path("snes");
    let bytes = fs::read(&p).unwrap();
    fs::write(&p, &bytes[..bytes.len() / 2]).unwrap();
    assert!(Index::open(&p).is_err());
    scan(&ctx);
    assert_eq!(index(&ctx).len(), 2);
}

#[test]
fn touch_and_favorite() {
    let ctx = card("touch");
    scan(&ctx);
    lume_index::touch(&ctx, "snes", "./Beta Racer.smc", 1_800_000_000).unwrap();
    lume_index::set_favorite(&ctx, "snes", "Alpha Quest (USA).sfc", true).unwrap();
    let gl = Gamelist::load(&snes_dir(&ctx).join("gamelist.xml"), &snes_dir(&ctx)).unwrap().unwrap();
    let beta = gl.find("Beta Racer.smc").unwrap();
    assert_eq!(beta.field("playcount"), Some("8"));
    assert_eq!(beta.field("lastplayed"), Some(lume_index::gamelist::format_es_time(1_800_000_000).as_str()));
    let alpha = gl.find("Alpha Quest (USA).sfc").unwrap();
    assert_eq!(alpha.field("favorite"), Some("true"));
    assert_eq!(alpha.field("scraperextra"), Some("must stay"));
    let idx = index(&ctx);
    assert_eq!(idx.game(0).flags & FLAG_FAVORITE, FLAG_FAVORITE);
    assert_eq!(idx.game(1).playcount, 8);
    assert_eq!(idx.game(1).lastplayed, 1_800_000_000);
    lume_index::set_favorite(&ctx, "snes", "Alpha Quest (USA).sfc", false).unwrap();
    assert_eq!(index(&ctx).game(0).flags & FLAG_FAVORITE, 0);
}

#[test]
fn new_system_without_gamelist() {
    let ctx = card("fresh");
    let nes = ctx.roms().join("nes");
    fs::create_dir_all(nes.join("sub")).unwrap();
    fs::write(nes.join("sub/Zed.NES"), b"x").unwrap();
    for (_, r) in update_all(&ctx, &["nes".to_string(), "psx".to_string()], false, |_, _, _| {}) {
        r.unwrap();
    }
    let gl = Gamelist::load(&nes.join("gamelist.xml"), &nes).unwrap().unwrap();
    assert_eq!(gl.find("sub/Zed.NES").unwrap().field("name"), Some("Zed"));
    assert_eq!(Index::open(&ctx.index_path("psx")).unwrap().len(), 0);
    assert!(!ctx.roms().join("psx/gamelist.xml").exists());
}

#[test]
fn broken_gamelist_is_left_untouched() {
    let ctx = card("broken");
    let gl = snes_dir(&ctx).join("gamelist.xml");
    fs::write(&gl, "<gameList><game><path>./a").unwrap();
    fs::write(snes_dir(&ctx).join("New.sfc"), b"x").unwrap();
    scan(&ctx);
    assert_eq!(fs::read_to_string(&gl).unwrap(), "<gameList><game><path>./a");
    assert_eq!(index(&ctx).len(), 3);
}

/// The files of the list and its copies: name and text.
fn lists(ctx: &Ctx) -> Vec<(String, String)> {
    let mut v: Vec<(String, String)> = fs::read_dir(snes_dir(ctx))
        .unwrap()
        .map(|e| e.unwrap().path())
        .filter(|p| p.is_file() && p.to_string_lossy().contains("gamelist"))
        .map(|p| (p.file_name().unwrap().to_string_lossy().into_owned(), String::from_utf8_lossy(&fs::read(&p).unwrap()).into_owned()))
        .collect();
    v.sort();
    v
}

const ALPHA: &str = "Alpha Quest (USA).sfc";
const JUNK: &[u8] = b"\x00\xff\x13junk of another file\x00";

#[test]
fn the_list_of_before_is_kept_by_every_change_and_only_by_a_change() {
    let ctx = card("prev");
    let gl = snes_dir(&ctx).join("gamelist.xml");
    let first = fs::read_to_string(&gl).unwrap();
    scan(&ctx);
    // a complete list is not written, so it has no copy
    assert_eq!(lists(&ctx).len(), 1);
    fs::write(snes_dir(&ctx).join("New.sfc"), b"x").unwrap();
    scan(&ctx);
    let mut now = fs::read_to_string(&gl).unwrap();
    assert_ne!(now, first);
    assert_eq!(fs::read_to_string(snes_dir(&ctx).join("gamelist.xml.prev")).unwrap(), first);
    let steps: [&dyn Fn(); 3] = [
        &|| lume_index::touch(&ctx, "snes", ALPHA, 1_800_000_000).unwrap(),
        &|| lume_index::set_favorite(&ctx, "snes", ALPHA, false).unwrap(),
        &|| lume_index::set_favorite(&ctx, "snes", ALPHA, true).unwrap(),
    ];
    for (n, step) in steps.iter().enumerate() {
        let before = now;
        step();
        now = fs::read_to_string(&gl).unwrap();
        assert_ne!(now, before, "{n}");
        assert_eq!(lists(&ctx), [("gamelist.xml".to_string(), now.clone()), ("gamelist.xml.prev".to_string(), before)], "{n}");
    }
    // no change: the version before is not lost to a copy of the same
    let same = lists(&ctx);
    lume_index::set_favorite(&ctx, "snes", ALPHA, true).unwrap();
    update_all(&ctx, &["snes".to_string()], true, |_, _, _| {});
    assert_eq!(lists(&ctx), same);
}

#[test]
fn a_list_that_is_not_xml_gives_its_place_to_the_one_before() {
    let ctx = card("restore");
    let gl = snes_dir(&ctx).join("gamelist.xml");
    scan(&ctx);
    lume_index::set_favorite(&ctx, "snes", ALPHA, true).unwrap();
    lume_index::touch(&ctx, "snes", ALPHA, 1_800_000_000).unwrap();
    let prev = fs::read_to_string(snes_dir(&ctx).join("gamelist.xml.prev")).unwrap();
    let names = |ctx: &Ctx| index(ctx).games().into_iter().map(|g| (g.name, g.flags, g.thumb == NO_THUMB)).collect::<Vec<_>>();
    let shown = names(&ctx);
    assert!(shown.iter().any(|(_, f, none)| f & FLAG_FAVORITE != 0 && !none));
    // junk, a list cut in the middle, an empty file: each one is kept in a file of its own
    let cut = prev[..prev.len() / 2].as_bytes();
    for (n, bad) in [JUNK, cut, b""].into_iter().enumerate() {
        fs::write(&gl, bad).unwrap();
        scan(&ctx);
        assert_eq!(fs::read_to_string(&gl).unwrap(), prev, "{n}");
        assert_eq!(names(&ctx), shown, "{n}");
        let name = if n == 0 { "gamelist.xml.bad".to_string() } else { format!("gamelist.xml.bad{}", n + 1) };
        assert_eq!(fs::read(snes_dir(&ctx).join(name)).unwrap(), bad, "{n}");
    }
    assert_eq!(fs::read(snes_dir(&ctx).join("gamelist.xml.bad")).unwrap(), JUNK);
    // the end of a game finds it too, with no scan before, and counts on what came back
    fs::write(&gl, JUNK).unwrap();
    lume_index::touch(&ctx, "snes", ALPHA, 1_800_000_000).unwrap();
    let l = Gamelist::load(&gl, &snes_dir(&ctx)).unwrap().unwrap();
    assert_eq!(l.find(ALPHA).unwrap().field("favorite"), Some("true"));
    assert_eq!(fs::read_to_string(snes_dir(&ctx).join("gamelist.xml.prev")).unwrap(), prev);
    // the same junk is not kept twice
    assert_eq!(lists(&ctx).len(), 5);
}

#[test]
fn a_cut_between_the_writes_loses_no_list() {
    let ctx = card("cuts");
    let (gl, at) = (snes_dir(&ctx).join("gamelist.xml"), |end: &str| snes_dir(&ctx).join(format!("gamelist.xml.{end}")));
    scan(&ctx);
    lume_index::set_favorite(&ctx, "snes", ALPHA, true).unwrap();
    let (now, prev) = (fs::read_to_string(&gl).unwrap(), fs::read_to_string(at("prev")).unwrap());
    // a change cut after the copy: both files hold the list of now
    fs::write(at("prev"), &now).unwrap();
    lume_index::touch(&ctx, "snes", ALPHA, 1_800_000_000).unwrap();
    assert_eq!(fs::read_to_string(at("prev")).unwrap(), now);
    // the power cut between the write and the swap: half of the new file beside the list, at each of
    // the two swaps of a change. What the launcher reads is the list of now, and the next change works
    for (end, half) in [("prev", &now[..now.len() / 2]), ("", &now[..now.len() / 3])] {
        let name = if end.is_empty() { ".gamelist.xml.tmp999999".to_string() } else { format!(".gamelist.xml.{end}.tmp999999") };
        fs::write(snes_dir(&ctx).join(&name), half).unwrap();
        let before = fs::read_to_string(&gl).unwrap();
        scan(&ctx);
        assert_eq!(fs::read_to_string(&gl).unwrap(), before);
        lume_index::touch(&ctx, "snes", ALPHA, 1_800_000_100 + half.len() as u64).unwrap();
        assert_ne!(fs::read_to_string(&gl).unwrap(), before);
        assert_eq!(fs::read_to_string(at("prev")).unwrap(), before);
        fs::remove_file(snes_dir(&ctx).join(&name)).unwrap();
    }
    // the recovery cut after the bad file was set aside, before the list came back
    fs::write(at("prev"), &prev).unwrap();
    fs::write(at("bad"), JUNK).unwrap();
    fs::write(&gl, JUNK).unwrap();
    scan(&ctx);
    assert_eq!(fs::read_to_string(&gl).unwrap(), prev);
    assert_eq!(lists(&ctx).len(), 3);
}

#[test]
fn with_no_good_version_before_the_bad_list_stays() {
    let ctx = card("noprev");
    let gl = snes_dir(&ctx).join("gamelist.xml");
    fs::write(&gl, JUNK).unwrap();
    // none, then one that is bad too
    for n in 1..=2 {
        scan(&ctx);
        assert_eq!(index(&ctx).len(), 2);
        assert!(lume_index::touch(&ctx, "snes", ALPHA, 5).is_err());
        assert_eq!(fs::read(&gl).unwrap(), JUNK);
        assert_eq!(lists(&ctx).len(), n);
        fs::write(snes_dir(&ctx).join("gamelist.xml.prev"), "<gameList><game>").unwrap();
    }
    // no room left for bad files: nothing is written over
    fs::write(snes_dir(&ctx).join("gamelist.xml.prev"), FIXTURE).unwrap();
    for n in 1..=9 {
        let end = if n == 1 { String::new() } else { n.to_string() };
        fs::write(snes_dir(&ctx).join(format!("gamelist.xml.bad{end}")), format!("bad {n}")).unwrap();
    }
    let before = lists(&ctx);
    scan(&ctx);
    assert_eq!(lists(&ctx), before);
}

#[test]
fn a_copy_that_cannot_be_written_stops_the_change() {
    use std::os::unix::fs::PermissionsExt;
    let ctx = card("nocopy");
    scan(&ctx);
    // a folder has the name of the copy
    fs::create_dir(snes_dir(&ctx).join("gamelist.xml.prev")).unwrap();
    let gl = snes_dir(&ctx).join("gamelist.xml");
    let now = fs::read(&gl).unwrap();
    assert!(lume_index::touch(&ctx, "snes", ALPHA, 5).is_err());
    assert_eq!(fs::read(&gl).unwrap(), now);
    if unsafe { libc::geteuid() } == 0 {
        return; // root reads everything
    }
    // a list that does not read is not a bad one: the version before stays where it is
    fs::remove_dir(snes_dir(&ctx).join("gamelist.xml.prev")).unwrap();
    fs::write(snes_dir(&ctx).join("gamelist.xml.prev"), FIXTURE).unwrap();
    fs::set_permissions(&gl, fs::Permissions::from_mode(0)).unwrap();
    update_all(&ctx, &["snes".to_string()], true, |_, _, _| {});
    assert!(lume_index::touch(&ctx, "snes", ALPHA, 5).is_err());
    fs::set_permissions(&gl, fs::Permissions::from_mode(0o644)).unwrap();
    assert_eq!(fs::read(&gl).unwrap(), now);
    assert_eq!(lists(&ctx).len(), 2);
}

#[test]
fn a_system_not_offered_on_this_console_is_not_indexed() {
    let guard = TestDir::new("lume-scan-hidden");
    let root = guard.to_path_buf();
    let saturn = root.join("roms/saturn");
    fs::create_dir_all(&saturn).unwrap();
    fs::write(saturn.join("Game.chd"), b"disc").unwrap();
    let mut catalog = Catalog::load(&Path::new(env!("CARGO_MANIFEST_DIR")).join("../../aports/lume-games/files/usr/share/lume/systems.json")).unwrap();
    // the image has no Saturn emulator for x86_64
    catalog.retain_offered("x86_64");
    let ctx = Ctx { storage: root, catalog, tile: DEFAULT_TILE };
    let ids: Vec<String> = update_all(&ctx, &[], false, |_, _, _| {}).into_iter().map(|(id, _)| id).collect();
    assert!(ids.contains(&"snes".to_string()) && !ids.contains(&"saturn".to_string()));
    assert!(!ctx.index_path("saturn").exists());
    assert!(!saturn.join("gamelist.xml").exists());
}
