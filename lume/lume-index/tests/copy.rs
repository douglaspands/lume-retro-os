//! Copying, moving and removing a game with everything of it (openspec second-card 4.1): the table of
//! the design (1.2), system by system, on two cards made of folders. The files hold their own path, so
//! a file that lands on another one is seen.

use std::cell::Cell;
use std::collections::{BTreeMap, BTreeSet};
use std::fs;
use std::io;
use std::path::Path;

use lume_core::cardjob::{self, Cards, Disk, JobError, Room, Step};
use lume_core::catalog::Catalog;
use lume_core::gamefiles::{self, Code, Game, Note, Place, Plan, Refused};
use lume_core::gameid::Card;
use lume_core::options::Options;
use lume_core::paths::Root;
use lume_core::testdir::{repo_catalog, TestDir};
use lume_core::{savecopy, states};
use lume_index::card2::Card2;
use lume_index::entry::{self, Lists, Side};
use lume_index::gamelist::Gamelist;
use lume_index::{Ctx, DEFAULT_TILE};

type Tree = BTreeMap<String, Vec<u8>>;

struct Two {
    d: TestDir,
    cat: Catalog,
    ids: Vec<String>,
    one: Place,
    two: Place,
    ctx: Ctx,
    card2: Card2,
}

impl Two {
    fn new(name: &str) -> Two {
        let d = TestDir::create(&format!("lume-copy-{name}"));
        let service = d.join("run/card");
        fs::create_dir_all(&service).unwrap();
        fs::create_dir_all(d.join("2")).unwrap();
        fs::write(service.join("state"), "version 1\nslot2 ready\nslot2-id 3f9c0a17be52d846 1\npid 1\n").unwrap();
        let cat = || Catalog::load(&repo_catalog()).unwrap();
        let ctx = |n: &str| Ctx { storage: d.join(n), catalog: cat(), tile: DEFAULT_TILE };
        let place = |card, n: &str| Place { root: Root::at(card, d.join(n)), config: d.join(n).join("system/retroarch/config") };
        Two {
            ids: cat().systems.iter().map(|s| s.id.clone()).collect(),
            cat: cat(),
            one: place(Card::One, "1"),
            two: place(Card::Two, "2"),
            ctx: ctx("1"),
            card2: Card2::open(&service, ctx("2")).unwrap(),
            d,
        }
    }

    fn put(&self, n: u8, path: &str) {
        self.write(n, path, path.as_bytes());
    }

    fn write(&self, n: u8, path: &str, data: &[u8]) {
        let p = self.d.join(n.to_string()).join(path);
        fs::create_dir_all(p.parent().unwrap()).unwrap();
        fs::write(p, data).unwrap();
    }

    fn tree(&self, n: u8) -> Tree {
        fn walk(dir: &Path, root: &Path, t: &mut Tree) {
            for e in fs::read_dir(dir).into_iter().flatten().flatten() {
                if e.path().is_dir() {
                    walk(&e.path(), root, t);
                } else {
                    t.insert(e.path().strip_prefix(root).unwrap().to_str().unwrap().into(), fs::read(e.path()).unwrap());
                }
            }
        }
        let (mut t, root) = (Tree::new(), self.d.join(n.to_string()));
        walk(&root, &root, &mut t);
        t
    }

    fn side(&self, n: u8) -> Side<'_> {
        match n {
            1 => Side { place: &self.one, lists: Lists::One(&self.ctx) },
            _ => Side { place: &self.two, lists: Lists::Two(&self.card2) },
        }
    }

    fn game<'a>(&'a self, n: u8, id: &str, arch: &'a str, path: &'a str, said: &'a entry::Said) -> Game<'a> {
        let _ = n;
        Game { system: self.cat.system(id).unwrap(), arch, path, name: &said.name, media: said.media.clone(), copied: said.copied }
    }

    fn plan(&self, from: u8, to: u8, id: &str, arch: &str, path: &str, moving: bool) -> Result<Plan, Refused> {
        let said = self.side(from).lists.said(id, path).unwrap();
        gamefiles::plan(self.side(from).place, self.side(to).place, &self.game(from, id, arch, path, &said), moving, &self.ids)
    }

    fn go(&self, from: u8, to: u8, id: &str, path: &str, plan: &Plan) -> Result<(), JobError> {
        entry::copy(plan, id, path, self.side(from), self.side(to), &Cards, &mut |_| true)
    }

    /// Plan and copy, on the 64-bit console.
    fn copy(&self, from: u8, to: u8, id: &str, path: &str, moving: bool) -> Plan {
        let p = self.plan(from, to, id, "aarch64", path, moving).unwrap();
        self.go(from, to, id, path, &p).unwrap();
        p
    }

    fn field(&self, n: u8, id: &str, path: &str, field: &str) -> Option<String> {
        let dir = self.d.join(n.to_string()).join("roms").join(id);
        let g = Gamelist::load(&dir.join("gamelist.xml"), &dir).unwrap()?;
        g.find(path).and_then(|e| e.field(field)).map(str::to_string)
    }
}

/// The new files of a tree, without the lists and the settings.
fn new_files(before: &Tree, after: &Tree) -> BTreeMap<String, String> {
    after
        .iter()
        .filter(|(p, _)| !before.contains_key(*p) && !p.contains("gamelist.xml") && !p.starts_with("system/"))
        .map(|(p, b)| (p.clone(), String::from_utf8_lossy(b).into_owned()))
        .collect()
}

/// A system of the table: the game, its files (the first is the game), what is shared, and where the
/// second copy puts each file, or None when it is refused.
struct Case {
    id: &'static str,
    arch: &'static str,
    own: &'static [(&'static str, &'static str)],
    shared: &'static [&'static str],
    twin: bool,
}

const fn case(id: &'static str, own: &'static [(&'static str, &'static str)], shared: &'static [&'static str], twin: bool) -> Case {
    Case { id, arch: "aarch64", own, shared, twin }
}

const TABLE: &[Case] = &[
    case("snes", &[
        ("roms/snes/Game X (USA).sfc", "roms/snes/Game X (USA) 2.sfc"),
        ("saves/snes/Game X (USA).srm", "saves/snes/Game X (USA) 2.srm"),
        ("saves/snes/Game X (USA).rtc", "saves/snes/Game X (USA) 2.rtc"),
        ("states/snes/Game X (USA).state", "states/snes/Game X (USA) 2.state"),
        ("states/snes/Game X (USA).state.png", "states/snes/Game X (USA) 2.state.png"),
        ("states/snes/Game X (USA).state12", "states/snes/Game X (USA) 2.state12"),
        ("states/snes/Game X (USA).state.auto", "states/snes/Game X (USA) 2.state.auto"),
    ], &[], true),
    case("ngpc", &[
        ("roms/ngpc/sub/Game v1.1.ngc", "roms/ngpc/sub/Game v1.1 2.ngc"),
        ("saves/sub/Game v1.1.flash", "saves/sub/Game v1.1 2.flash"),
        ("states/sub/Game v1.1.state3", "states/sub/Game v1.1 2.state3"),
    ], &[], true),
    case("tamagotchi", &[
        ("roms/tamagotchi/Pet.bin", "roms/tamagotchi/Pet 2.bin"),
        ("roms/tamagotchi/Pet.bin.key", "roms/tamagotchi/Pet 2.bin.key"),
        ("saves/tamagotchi/Pet.pdzsav", "saves/tamagotchi/Pet 2.pdzsav"),
    ], &[], true),
    case("doom", &[
        ("roms/doom/Game.wad", "roms/doom/Game 2.wad"),
        ("saves/doom/Game/prboom.cfg", "saves/doom/Game 2/prboom.cfg"),
        ("saves/doom/Game/prbmsav0.dsg", "saves/doom/Game 2/prbmsav0.dsg"),
    ], &[], true),
    case("psx", &[
        ("roms/psx/Game.cue", "roms/psx/Game 2/Game.cue"),
        ("roms/psx/Game (Track 1).bin", "roms/psx/Game 2/Game (Track 1).bin"),
        ("roms/psx/Game (Track 2).bin", "roms/psx/Game 2/Game (Track 2).bin"),
        ("roms/psx/Game.sbi", "roms/psx/Game 2/Game.sbi"),
        ("saves/psx/Game.srm", "saves/Game 2/Game.srm"),
        ("states/psx/Game.state2", "states/Game 2/Game.state2"),
        ("states/psx/Game.state2.png", "states/Game 2/Game.state2.png"),
    ], &["saves/psx/pcsx-card2.mcd"], true),
    case("msx", &[
        ("roms/msx/Game.rom", "roms/msx/Game 2.rom"),
        ("saves/msx/Game.sram", "saves/msx/Game 2.sram"),
    ], &["saves/msx/MSX2+.cmos", "saves/msx/S1985.SRAM", "saves/msx/Pac.sram"], true),
    case("msx2", &[
        ("roms/msx2/Disk.dsk", "roms/msx2/Disk 2.dsk"),
        ("saves/msx2/Disk.dsk.sav", "saves/msx2/Disk 2.dsk.sav"),
    ], &[], true),
    case("n64", &[
        ("roms/n64/Game.z64", "roms/n64/Game 2.z64"),
        ("saves/n64/Game.srm", "saves/n64/Game 2.srm"),
    ], &[], true),
    case("segacd", &[
        ("roms/segacd/Game.chd", ""),
        ("states/segacd/Game.state1", ""),
    ], &["saves/segacd/scd_U.brm", "saves/segacd/64bit_cart.brm"], false),
    case("neogeo", &[
        ("roms/neogeo/gamex.zip", ""),
        ("saves/neogeo/gamex.fs", ""),
        ("saves/neogeo/fbneo/gamex.nv", ""),
        ("saves/neogeo/mame2003-plus/hi/gamex.hi", ""),
    ], &["saves/neogeo/fbneo/shared.memcard"], false),
    case("saturn", &[
        ("roms/saturn/Game.chd", ""),
        ("saves/saturn/.yabasanshiro/T-0000G_0.yss", ""),
        ("saves/saturn/.yabasanshiro/T-0000G_0.png", ""),
        ("saves/saturn/.yabasanshiro/T-0000G_4.yss", ""),
    ], &["saves/saturn/.yabasanshiro/backup.bin"], false),
    Case { id: "saturn", arch: "armv7", own: &[
        ("roms/saturn/Game.chd", "roms/saturn/Game 2.chd"),
        ("saves/saturn/Game.srm", "saves/saturn/Game 2.srm"),
        ("states/saturn/Game.state1", "states/saturn/Game 2.state1"),
    ], shared: &[], twin: true },
    case("psp", &[
        ("roms/psp/Game.iso", ""),
        ("saves/psp/ppsspp/PSP/SAVEDATA/ABCD00001DATA00/DATA.BIN", ""),
        ("saves/psp/ppsspp/PSP/SAVEDATA/ABCD00001DATA00/PARAM.SFO", ""),
        ("saves/psp/ppsspp/PSP/SAVEDATA/ABCD00001SYS/ICON0.PNG", ""),
        ("saves/psp/ppsspp/PSP/PPSSPP_STATE/ABCD00001_1.00_2.ppst", ""),
        ("saves/psp/ppsspp/PSP/PPSSPP_STATE/ABCD00001_1.00_2.jpg", ""),
    ], &[], false),
    case("love", &[("roms/love/Game.love", "")], &[], false),
];

/// Files of other games that look like the game's.
const OTHERS: &[&str] = &[
    "Game X (USA) 2b.srm", "Game.srm", "Game v1.srm", "Game v1.1.1.flash", "Game X.srm", "Pet2.pdzsav", "Game.ldci", "Other.cue.sav",
];

fn table_card(name: &str, c: &Case) -> (Two, String) {
    let t = Two::new(name);
    for (f, _) in c.own {
        t.put(1, f);
    }
    for f in c.shared {
        t.put(1, f);
    }
    let game = c.own[0].0.strip_prefix(&format!("roms/{}/", c.id)).unwrap().to_string();
    if c.id == "psx" {
        t.write(1, c.own[0].0, b"FILE \"Game (Track 1).bin\" BINARY\r\n  TRACK 01 MODE2/2352\r\nfile \"Game (Track 2).bin\" BINARY\r\n");
    }
    for (id, code) in [("psp", "ABCD00001_1.00"), ("saturn", "T-0000G")] {
        if c.id == id && c.arch == "aarch64" {
            gamefiles::record_code(&t.one.root, id, &game, &Code { states: code.into(), slots: 5 }).unwrap();
        }
    }
    let folder = Path::new(&game).parent().and_then(Path::file_name).map_or(c.id.into(), |f| f.to_string_lossy().into_owned());
    let stem = Path::new(&game).file_stem().unwrap().to_owned();
    for o in OTHERS.iter().filter(|o| Path::new(o).file_stem() != Some(&stem) || o.ends_with(".ldci")) {
        t.put(1, &format!("saves/{folder}/{o}"));
    }
    (t, game)
}

#[test]
fn every_system_goes_whole_to_a_card_without_the_game() {
    for (n, c) in TABLE.iter().enumerate() {
        let (t, game) = table_card(&format!("cross-{n}"), c);
        let before = t.tree(1);
        let p = t.plan(1, 2, c.id, c.arch, &game, false).unwrap_or_else(|e| panic!("{} {}: {e:?}", c.id, c.arch));
        assert!(!p.numbered && !p.notes.contains(&Note::SharedSave), "{}: {:?}", c.id, p.notes);
        assert_eq!(p.job.items.last().unwrap().from, c.own[0].0, "the game is the last");
        t.go(1, 2, c.id, &game, &p).unwrap();
        assert_eq!(t.tree(1), before, "{}: the origin is the same", c.id);
        let want: BTreeSet<&str> = c.own.iter().map(|(f, _)| *f).chain(c.shared.iter().copied()).collect();
        let got = new_files(&Tree::new(), &t.tree(2));
        assert_eq!(got.keys().map(String::as_str).collect::<BTreeSet<_>>(), want, "{} {}", c.id, c.arch);
        assert!(got.iter().all(|(f, b)| before[f] == b.as_bytes()));
        assert_eq!(t.field(2, c.id, &game, "path").as_deref(), Some(format!("./{game}").as_str()));
        // and back, on a card that has it: the save there is not touched by a copy of the game
        let back = t.plan(2, 1, c.id, c.arch, &game, false);
        assert_eq!(back.is_ok(), c.twin, "{} {}: {:?}", c.id, c.arch, back.err());
    }
}

#[test]
fn a_second_copy_on_the_card_has_its_own_files_or_is_refused() {
    for (n, c) in TABLE.iter().enumerate() {
        let (t, game) = table_card(&format!("twin-{n}"), c);
        let before = t.tree(1);
        let p = match t.plan(1, 1, c.id, c.arch, &game, false) {
            Err(e) => {
                assert!(!c.twin && e == Refused::Twin, "{} {}: {e:?}", c.id, c.arch);
                continue;
            }
            Ok(p) => p,
        };
        assert!(c.twin, "{} {}", c.id, c.arch);
        t.go(1, 1, c.id, &game, &p).unwrap();
        let after = t.tree(1);
        assert!(before.iter().all(|(f, b)| after.get(f) == Some(b)), "{}: nothing of the original changes", c.id);
        let want: BTreeMap<String, String> = c.own.iter().map(|(a, b)| (b.to_string(), String::from_utf8(before[*a].clone()).unwrap())).collect();
        assert_eq!(new_files(&before, &after), want, "{} {}", c.id, c.arch);
        assert!(p.numbered && p.name.ends_with(" 2"), "{}", p.name);
        assert_eq!(t.field(1, c.id, &p.path, "lumecopy").as_deref(), Some("true"));
    }
}

#[test]
fn a_move_takes_the_game_and_leaves_what_is_of_others() {
    for (n, c) in TABLE.iter().enumerate() {
        let (t, game) = table_card(&format!("move-{n}"), c);
        let before = t.tree(1);
        let p = t.plan(1, 2, c.id, c.arch, &game, true).unwrap();
        assert_eq!(p.job.remove[0], c.own[0].0, "the game is the first to go");
        t.go(1, 2, c.id, &game, &p).unwrap();
        let gone: BTreeSet<String> = before.keys().filter(|f| !t.d.join("1").join(f).exists()).cloned().collect();
        assert_eq!(gone, c.own.iter().map(|(f, _)| f.to_string()).collect(), "{} {}", c.id, c.arch);
        // back to where it was: every byte of the game and of its save
        let p = t.plan(2, 1, c.id, c.arch, &game, true).unwrap();
        assert!(!p.numbered && !p.notes.contains(&Note::SaveKept), "{}: {:?}", c.id, p.notes);
        t.go(2, 1, c.id, &game, &p).unwrap();
        let after = t.tree(1);
        assert!(before.iter().filter(|(f, _)| !f.starts_with("system/")).all(|(f, b)| after.get(f) == Some(b)), "{} {}", c.id, c.arch);
    }
}

#[test]
fn the_number_is_one_that_nothing_uses() {
    let t = Two::new("number");
    for f in ["roms/snes/Game.sfc", "saves/snes/Game.srm",
              // a sequel, a save and a state of games that are gone, a picture of the save
              "roms/snes/GAME 2.smc", "saves/snes/game 3.srm", "states/snes/Game 4.state1.png",
              "saves/.link-copies/snes/Game 5/000001-20261220-164000/Game 5.srm", "system/retroarch/config/Core/Game 6.opt"] {
        t.put(1, f);
    }
    let p = t.copy(1, 1, "snes", "Game.sfc", false);
    assert_eq!((p.path.as_str(), p.name.as_str()), ("Game 7.sfc", "Game 7"));
    // the copy of a copy takes the next number, not a second one
    let p = t.copy(1, 1, "snes", "Game 7.sfc", false);
    assert_eq!((p.path.as_str(), p.name.as_str()), ("Game 8.sfc", "Game 8"));
    // a sequel is not a copy
    let p = t.copy(1, 1, "snes", "GAME 2.smc", false);
    assert_eq!(p.path, "GAME 2 2.smc");
    // another file with the same name would use the same save
    t.put(2, "roms/snes/game.zip");
    t.put(2, "saves/snes/game.srm");
    let p = t.copy(1, 2, "snes", "Game.sfc", false);
    assert_eq!(p.path, "Game 2.sfc");
    assert_eq!(fs::read_to_string(t.d.join("2/saves/snes/game.srm")).unwrap(), "saves/snes/game.srm");
}

#[test]
fn a_folder_name_is_free_in_every_system() {
    let t = Two::new("folder");
    t.write(1, "roms/psx/set/Game.m3u", b"#EXTM3U\r\nGame (Disc 1).chd\r\nGame (Disc 2).chd\r\n");
    for f in ["roms/psx/set/Game (Disc 1).chd", "roms/psx/set/Game (Disc 2).chd", "saves/set/Game.srm",
              "roms/segacd/game 2/x.chd", "saves/Game 3/x.srm", "states/GAME 4/x.state", "roms/pcenginecd/deep/Game 5/x.chd"] {
        t.put(1, f);
    }
    let p = t.copy(1, 1, "psx", "set/Game.m3u", false);
    assert_eq!(p.path, "Game 6/Game.m3u");
    assert!(t.d.join("1/roms/psx/Game 6/Game (Disc 2).chd").is_file());
    assert_eq!(fs::read_to_string(t.d.join("1/saves/Game 6/Game.srm")).unwrap(), "saves/set/Game.srm");
}

#[test]
fn a_save_at_the_destination_is_kept_and_can_come_back() {
    let t = Two::new("kept");
    for f in ["roms/snes/Game.sfc", "saves/snes/Game.srm", "states/snes/Game.state1", "states/snes/Game.state2"] {
        t.put(1, f);
    }
    // "game only" was deleted there: the save, its clock and two states stayed, one of them the same
    t.write(2, "saves/snes/Game.srm", b"old");
    t.write(2, "saves/snes/Game.rtc", b"old clock");
    t.write(2, "states/snes/Game.state1", b"old state");
    t.put(2, "states/snes/Game.state2");
    states::record(&t.one.root.lume(), "snes", "Game.sfc", "core_new", &["1", "2"]).unwrap();
    states::record(&t.two.root.lume(), "snes", "Game.sfc", "core_old", &["1", "0"]).unwrap();
    let p = t.copy(1, 2, "snes", "Game.sfc", false);
    assert!(!p.numbered && p.notes.contains(&Note::SaveKept));
    assert_eq!(p.slots, [("2".into(), "2".into()), ("1".into(), "0".into())]);
    let read = |f: &str| fs::read_to_string(t.d.join("2").join(f)).ok();
    assert_eq!(read("saves/snes/Game.srm").as_deref(), Some("saves/snes/Game.srm"));
    assert_eq!(read("saves/snes/Game.rtc"), None, "the clock of the other save");
    assert_eq!(read("states/snes/Game.state1").as_deref(), Some("old state"));
    assert_eq!(read("states/snes/Game.state").as_deref(), Some("states/snes/Game.state1"));
    let cores = states::cores(&t.two.root.lume(), "snes", "Game.sfc");
    assert_eq!((cores["0"].as_str(), cores["1"].as_str(), cores["2"].as_str()), ("core_new", "core_old", "core_new"));
    // the way back
    let set = savecopy::SaveSet::of_content(&t.two.root.saves(), "snes", "Game");
    set.restore(&set.list()[0], "20261231-120000").unwrap();
    assert_eq!((read("saves/snes/Game.srm").as_deref(), read("saves/snes/Game.rtc").as_deref()), (Some("old"), Some("old clock")));
}

#[test]
fn a_shared_save_of_the_destination_is_never_touched() {
    for (n, (id, arch, game, shared, note)) in [
        ("segacd", "armv7", "Game.chd", "saves/segacd/scd_U.brm", Note::SharedSave),
        ("saturn", "aarch64", "Game.chd", "saves/saturn/.yabasanshiro/backup.bin", Note::SharedSave),
        ("psx", "aarch64", "Game.chd", "saves/psx/pcsx-card2.mcd", Note::SharedExtra),
    ].into_iter().enumerate() {
        let t = Two::new(&format!("shared-{n}"));
        t.put(1, &format!("roms/{id}/{game}"));
        t.put(1, shared);
        t.write(2, shared, b"of the games there");
        let p = t.plan(1, 2, id, arch, game, true).unwrap();
        assert!(p.notes.contains(&note), "{id}: {:?}", p.notes);
        t.go(1, 2, id, game, &p).unwrap();
        assert_eq!(fs::read(t.d.join("2").join(shared)).unwrap(), b"of the games there", "{id}");
        assert_eq!(fs::read_to_string(t.d.join("1").join(shared)).unwrap(), shared, "{id}: the origin keeps it");
    }
}

#[test]
fn a_disc_of_a_list_is_not_taken_from_it() {
    let t = Two::new("part");
    t.write(1, "roms/psx/Game.m3u", b"Game (Disc 1).cue\nGame (Disc 2).cue\n");
    t.write(1, "roms/psx/Game (Disc 1).cue", b"FILE \"Game (Disc 1).bin\" BINARY\n");
    t.write(1, "roms/psx/Game (Disc 2).cue", b"FILE Game (Disc 2).bin BINARY\n");
    t.put(1, "roms/psx/Game (Disc 1).bin");
    t.put(1, "roms/psx/Game (Disc 2).bin");
    // a copy of one disc is fine, a move or a removal would break the list
    assert_eq!(t.plan(1, 2, "psx", "armv7", "Game (Disc 1).cue", false).unwrap().job.items.len(), 2);
    assert_eq!(t.plan(1, 2, "psx", "armv7", "Game (Disc 1).cue", true).unwrap_err(), Refused::PartOf("Game.m3u".into()));
    let said = entry::Said::default();
    let g = t.game(1, "psx", "armv7", "Game (Disc 1).cue", &said);
    assert_eq!(gamefiles::removal(&t.one.root, &g, false, &[]), Err(Refused::PartOf("Game.m3u".into())));
    // the list takes them all
    let p = t.copy(1, 2, "psx", "Game.m3u", true);
    assert_eq!(p.job.items.len(), 5);
    assert_eq!(new_files(&Tree::new(), &t.tree(1)).len(), 0);
    // a disc of two lists stays for the other
    for l in ["A.m3u", "B.m3u"] {
        t.write(1, &format!("roms/psx/{l}"), b"Both.chd\n");
    }
    t.put(1, "roms/psx/Both.chd");
    t.copy(1, 2, "psx", "A.m3u", true);
    assert!(t.d.join("1/roms/psx/Both.chd").is_file() && !t.d.join("1/roms/psx/A.m3u").exists());
    // a list that leaves its folder is not followed
    for bad in ["../../saves/psx/x.srm", "/etc/passwd"] {
        t.write(1, "roms/psx/Bad.m3u", bad.as_bytes());
        assert_eq!(t.plan(1, 2, "psx", "armv7", "Bad.m3u", true).unwrap_err(), Refused::Outside);
    }
    // a port has the paths of card 1 in it
    t.put(1, "roms/ports/Port.sh");
    assert_eq!(t.plan(1, 2, "ports", "armv7", "Port.sh", false).unwrap_err(), Refused::Port);
}

#[test]
fn a_game_in_a_zip_is_found_by_its_inside_on_the_msx() {
    let t = Two::new("zip");
    t.write(1, "roms/msx/Pack.zip", &lume_core::zipnames::fake(&["Inner Game.rom", "readme.txt"], ""));
    for f in ["saves/msx/Inner Game.sram", "saves/msx/Other.sram", "states/msx/Pack.state1"] {
        t.put(1, f);
    }
    assert_eq!(t.plan(1, 1, "msx", "armv7", "Pack.zip", false).unwrap_err(), Refused::Twin);
    t.write(2, "saves/msx/Inner Game.sram", b"old");
    let p = t.copy(1, 2, "msx", "Pack.zip", false);
    assert!(p.notes.contains(&Note::SaveKept));
    let got: Vec<String> = new_files(&Tree::new(), &t.tree(2)).into_keys().filter(|f| !f.contains(".link-copies")).collect();
    assert_eq!(got, ["roms/msx/Pack.zip", "saves/msx/Inner Game.sram", "states/msx/Pack.state1"]);
}

const LIST: &str = r#"<?xml version="1.0"?>
<gameList>
	<game id="7">
		<path>./Game.sfc</path>
		<name>The &amp; Game</name>
		<desc>About it</desc>
		<image>./images/game.png</image>
		<video>./videos/shared.mp4</video>
		<rating>0.8</rating>
		<playcount>9</playcount>
		<favorite>true</favorite>
	</game>
	<game><path>./Other.sfc</path><name>Other</name><video>./videos/shared.mp4</video><image>../../../secret.png</image></game>
</gameList>
"#;

#[test]
fn the_entry_the_pictures_and_the_choices_go_along() {
    let t = Two::new("entry");
    t.write(1, "roms/snes/gamelist.xml", LIST.as_bytes());
    for f in ["roms/snes/Game.sfc", "roms/snes/Other.sfc", "roms/snes/images/game.png", "roms/snes/videos/shared.mp4",
              "system/retroarch/config/Core/Game.opt", "system/retroarch/config/Core/Core.opt", "system/retroarch/config/remaps/Core/Game.rmp"] {
        t.put(1, f);
    }
    let key = lume_core::power::game_key_of("snes", "Game.sfc");
    t.write(1, "system/lume/power.conf", format!("idle after=120\noverclock_game {key} on\nperformance_game {key} off\n").as_bytes());
    t.write(1, "system/lume/games/snes.toml", b"[\"Game.sfc\"]\naspect = \"4:3\"\n");
    // another picture of that name is there
    t.write(2, "roms/snes/images/game.png", b"another");
    t.put(2, "roms/snes/videos/shared.mp4");
    let p = t.copy(1, 2, "snes", "Game.sfc", false);
    let f = |n, path: &str, field: &str| t.field(n, "snes", path, field);
    assert_eq!(p.media, [("image".to_string(), "images/game 2.png".to_string()), ("video".into(), "videos/shared.mp4".into())]);
    for (field, want) in [("name", "The & Game"), ("desc", "About it"), ("image", "./images/game 2.png"), ("rating", "0.8"), ("playcount", "9"), ("favorite", "true")] {
        assert_eq!(f(2, "Game.sfc", field).as_deref(), Some(want), "{field}");
    }
    assert_eq!(f(2, "Game.sfc", "lumecopy"), None);
    assert_eq!(fs::read(t.d.join("2/roms/snes/images/game.png")).unwrap(), b"another");
    let two = |f: &str| fs::read_to_string(t.d.join("2/system").join(f)).ok();
    // card 2 never turns an overclock on
    assert_eq!(two("lume/power.conf").as_deref(), Some(format!("performance_game {key} off\n").as_str()));
    assert_eq!(Options::new(t.two.root.lume()).game("snes", "Game.sfc").aspect.as_deref(), Some("4:3"));
    assert!(two("retroarch/config/Core/Game.opt").is_some() && two("retroarch/config/remaps/Core/Game.rmp").is_some());
    assert_eq!(two("retroarch/config/Core/Core.opt"), None, "the options of the core are the card's");
    // a second copy: a name with its number, never played, and the same picture
    let p = t.copy(1, 1, "snes", "Game.sfc", false);
    assert_eq!(p.name, "The & Game 2");
    for (field, want) in [("name", Some("The & Game 2")), ("image", Some("./images/game.png")), ("playcount", None), ("favorite", None), ("lumecopy", Some("true"))] {
        assert_eq!(f(1, "Game 2.sfc", field).as_deref(), want, "{field}");
    }
    assert!(fs::read_to_string(t.d.join("1/roms/snes/gamelist.xml")).unwrap().contains(&LIST[LIST.find("<game id").unwrap()..LIST.find("</gameList>").unwrap()]), "the entries there are as they were");
    let key2 = lume_core::power::game_key_of("snes", "Game 2.sfc");
    assert!(fs::read_to_string(t.d.join("1/system/lume/power.conf")).unwrap().ends_with(&format!("overclock_game {key2} on\nperformance_game {key2} off\n")));
    assert!(t.d.join("1/system/retroarch/config/Core/Game 2.opt").is_file());
    // what is not in the way of another game may go
    let l = t.side(1).lists;
    assert_eq!(l.media_alone("snes", "Game.sfc").unwrap(), Vec::<String>::new(), "the copy uses the picture");
    fs::remove_file(t.d.join("1/roms/snes/Game 2.sfc")).unwrap();
    assert_eq!(l.media_alone("snes", "Game.sfc").unwrap(), ["images/game.png"]);
}

#[test]
fn only_the_game_or_all_of_it_is_removed() {
    for all in [false, true] {
        for (n, c) in TABLE.iter().enumerate() {
            let (t, game) = table_card(&format!("remove-{all}-{n}"), c);
            if c.id == "tamagotchi" {
                t.put(1, "saves/tamagotchi/Pet.pdzsav.before");
            }
            let before = t.tree(1);
            let said = entry::Said::default();
            let files = gamefiles::removal(&t.one.root, &t.game(1, c.id, c.arch, &game, &said), all, &[]).unwrap();
            cardjob::remove(&t.one.root, &files, &Cards).unwrap();
            let gone: BTreeSet<String> = before.keys().filter(|f| !t.d.join("1").join(f).exists()).cloned().collect();
            let mut want: BTreeSet<String> = c.own.iter().map(|(f, _)| f.to_string()).filter(|f| all || f.starts_with("roms/")).collect();
            if c.id == "tamagotchi" && all {
                // the core would bring the pet back from it
                want.insert("saves/tamagotchi/Pet.pdzsav.before".into());
            }
            assert_eq!(gone, want, "{} {} all {all}", c.id, c.arch);
            if !all {
                // the game comes back and has the save it had
                t.put(2, c.own[0].0);
                let p = t.plan(2, 1, c.id, c.arch, &game, false).unwrap();
                assert!(!p.numbered && !p.notes.contains(&Note::SaveKept), "{}: {:?}", c.id, p.notes);
                t.go(2, 1, c.id, &game, &p).unwrap();
                let after = t.tree(1);
                assert!(before.iter().filter(|(f, _)| f.starts_with("saves/") || f.starts_with("states/")).all(|(f, b)| after.get(f) == Some(b)), "{}", c.id);
            }
        }
    }
}

#[test]
fn a_disc_code_not_known_yet_is_said() {
    for (n, (id, f)) in [("psp", "saves/psp/ppsspp/PSP/SAVEDATA/ABCD00001DATA/DATA.BIN"), ("saturn", "saves/saturn/.yabasanshiro/T-0000G_0.yss")].into_iter().enumerate() {
        let t = Two::new(&format!("code-{n}"));
        let game = "Game.chd";
        t.put(1, &format!("roms/{id}/{game}"));
        assert_eq!(t.plan(1, 2, id, "aarch64", game, true).unwrap().notes, [], "{id}: no save of anyone");
        t.put(1, f);
        assert_eq!(t.plan(1, 2, id, "aarch64", game, true).unwrap().notes, [Note::SaveUnknown], "{id}");
        t.copy(1, 2, id, game, true);
        assert!(t.d.join("1").join(f).is_file(), "{id}: it stays");
    }
    // what the emulators say when a game opens
    let said = |t: &str| Code::of_info(t);
    assert_eq!(said("state=/s/PPSSPP_STATE/ABCD00001_1.00_{slot}.ppst\npicture=/x\nslots=5\n"), Some(Code { states: "ABCD00001_1.00".into(), slots: 5 }));
    assert_eq!(said("state=/s/.yabasanshiro/T-0000G_{slot}.yss\n"), Some(Code { states: "T-0000G".into(), slots: 1 }));
    for bad in ["", "state=/s/x.ppst\n", "state=/s/_{slot}.yss\n", "state=/s/.._{slot}.yss\n"] {
        assert_eq!(said(bad), None, "{bad}");
    }
}

/// The cut of `cardjob`, over a whole game with its settings and its entry.
#[test]
fn a_cut_while_a_game_moves_leaves_it_whole_on_one_card() {
    struct Cut {
        at: usize,
        n: Cell<usize>,
    }
    impl Disk for Cut {
        fn room(&self, _: &Path) -> io::Result<Room> {
            Ok(Room { free: 1 << 40, fat32: false })
        }
        fn step(&self, _: Step) -> io::Result<()> {
            self.n.set(self.n.get() + 1);
            if self.n.get() > self.at { Err(io::Error::other("cut")) } else { Ok(()) }
        }
    }
    let c = &TABLE[4];
    for at in 0.. {
        let (t, game) = table_card(&format!("cut-{at}"), c);
        let before = t.tree(1);
        let p = t.plan(1, 2, c.id, c.arch, &game, true).unwrap();
        let r = entry::copy(&p, c.id, &game, t.side(1), t.side(2), &Cut { at, n: Cell::new(0) }, &mut |_| true);
        cardjob::recover(&[t.one.root.clone(), t.two.root.clone()], &Cards);
        let whole = |n: u8| {
            let now = t.tree(n);
            c.own.iter().all(|(f, _)| now.get(*f) == Some(&before[*f]))
        };
        assert!(whole(1) != whole(2), "step {at}: on one card, and on one only");
        if whole(1) {
            assert!(!t.d.join("2/roms/psx/Game.cue").exists());
        }
        assert!(!cardjob::pending(&t.one.root) && !cardjob::pending(&t.two.root));
        if r.is_ok() {
            assert!(at > 20);
            break;
        }
    }
}

#[test]
fn the_room_is_asked_for_everything_that_goes() {
    struct Full;
    impl Disk for Full {
        fn room(&self, _: &Path) -> io::Result<Room> {
            Ok(Room { free: 0, fat32: true })
        }
        fn step(&self, s: Step) -> io::Result<()> {
            panic!("{s:?}")
        }
    }
    let (t, game) = table_card("full", &TABLE[0]);
    let p = t.plan(1, 2, "snes", "aarch64", &game, true).unwrap();
    assert_eq!(p.bytes(), TABLE[0].own.iter().map(|(f, _)| f.len() as u64).sum::<u64>());
    assert!(matches!(entry::copy(&p, "snes", &game, t.side(1), t.side(2), &Full, &mut |_| true), Err(JobError::NoRoom(n)) if n > p.bytes()));
    assert_eq!(t.tree(2).len(), 0);
}

/// The files of the game's own save in a case of the table.
fn save_files(c: &Case) -> BTreeSet<String> {
    c.own.iter().map(|(f, _)| *f).filter(|f| f.starts_with("saves/") && !f.contains("STATE/") && !f.contains(".yabasanshiro")).map(str::to_string).collect()
}

/// The slots of the game's states in a case of the table.
fn state_keys(t: &Two, c: &Case, game: &str) -> Vec<gamefiles::State> {
    gamefiles::states(&t.one.root, &t.game(1, c.id, c.arch, game, &entry::Said::default()))
}

#[test]
fn a_save_goes_alone_in_every_system() {
    let said = entry::Said::default();
    for (n, c) in TABLE.iter().enumerate() {
        let (t, game) = table_card(&format!("save-{n}"), c);
        let before = t.tree(1);
        let g = t.game(1, c.id, c.arch, &game, &said);
        let mine = save_files(c);
        let Some(p) = gamefiles::plan_save(&t.one, &t.two, &g, false).unwrap() else {
            // only in a file of many games, or not by this system
            assert!(mine.is_empty(), "{} {}", c.id, c.arch);
            assert_eq!(gamefiles::removal_save(&t.one.root, None, &g).unwrap(), Vec::<String>::new());
            continue;
        };
        assert_eq!(p.notes, [], "{}", c.id);
        t.go(1, 2, c.id, &game, &p).unwrap();
        assert_eq!(t.tree(1), before, "{}", c.id);
        assert_eq!(new_files(&Tree::new(), &t.tree(2)).into_keys().collect::<BTreeSet<_>>(), mine, "{} {}", c.id, c.arch);
        assert_eq!(t.field(2, c.id, &game, "path"), None, "no entry of a game that did not go");
        // the same save again asks nothing; another one is kept and comes back
        assert_eq!(gamefiles::plan_save(&t.one, &t.two, &g, true).unwrap().unwrap().notes, []);
        for f in &mine {
            t.write(2, f, b"of card 2");
        }
        let p = gamefiles::plan_save(&t.one, &t.two, &g, true).unwrap().unwrap();
        assert_eq!(p.notes, [Note::SaveKept], "{}", c.id);
        t.go(1, 2, c.id, &game, &p).unwrap();
        let two = t.tree(2);
        assert!(mine.iter().all(|f| two[f] == before[f] && !t.d.join("1").join(f).exists()), "{}", c.id);
        assert!(t.d.join("1").join(c.own[0].0).is_file(), "{}: the game stays", c.id);
        for want in ["of card 2".as_bytes().to_vec(), Vec::new()] {
            let (set, old) = gamefiles::old_save(&t.two.root, Some(&t.one.root), &g).unwrap().unwrap_or_else(|| panic!("{}: no old save", c.id));
            set.restore(&old, "20261231-120000").unwrap();
            let two = t.tree(2);
            for f in &mine {
                assert_eq!(two[f], if want.is_empty() { before[f].clone() } else { want.clone() }, "{}: the two change places", c.id);
            }
        }
        // deleted, with nothing else
        cardjob::remove(&t.two.root, &gamefiles::removal_save(&t.two.root, Some(&t.one.root), &g).unwrap(), &Cards).unwrap();
        let left: Vec<String> = new_files(&Tree::new(), &t.tree(2)).into_keys().filter(|f| !f.contains(".link-copies")).collect();
        assert_eq!(left, Vec::<String>::new(), "{}", c.id);
    }
}

#[test]
fn the_save_of_a_disc_code_is_known_from_the_other_card() {
    let c = TABLE.iter().find(|c| c.id == "psp").unwrap();
    let (t, game) = table_card("known", c);
    let g_said = entry::Said::default();
    let g = t.game(1, "psp", "aarch64", &game, &g_said);
    // the save alone on card 2; the game was only opened on card 1
    let p = gamefiles::plan_save(&t.one, &t.two, &g, true).unwrap().unwrap();
    t.go(1, 2, "psp", &game, &p).unwrap();
    fs::remove_dir_all(t.d.join("2/system")).unwrap();
    let back = gamefiles::plan_save(&t.two, &t.one, &g, true).unwrap().unwrap();
    assert_eq!(back.job.items.len(), 3);
    // the same for the save of a game in a .zip
    let t = Two::new("known-zip");
    t.write(1, "roms/msx/Pack.zip", &lume_core::zipnames::fake(&["Inner.rom"], ""));
    t.put(2, "saves/msx/Inner.sram");
    let g = t.game(1, "msx", "armv7", "Pack.zip", &g_said);
    assert_eq!(gamefiles::plan_save(&t.two, &t.one, &g, false).unwrap().unwrap().job.items[0].to, "saves/msx/Inner.sram");
}

#[test]
fn a_state_goes_alone_to_a_free_slot() {
    let said = entry::Said::default();
    for (n, c) in TABLE.iter().enumerate() {
        let (t, game) = table_card(&format!("state-{n}"), c);
        let g = t.game(1, c.id, c.arch, &game, &said);
        for s in state_keys(&t, c, &game) {
            states::record(&t.one.root.lume(), c.id, &game, "the_core", &[&s.key]).unwrap();
            let p = gamefiles::plan_state(&t.one, &t.two, &g, &s.key, false).unwrap().unwrap();
            assert_eq!((p.slots.as_slice(), p.job.items.len()), ([(s.key.clone(), s.key.clone())].as_slice(), 1 + usize::from(s.picture.is_some())), "{}", c.id);
            t.go(1, 2, c.id, &game, &p).unwrap();
            assert_eq!(states::cores(&t.two.root.lume(), c.id, &game)[&s.key], "the_core");
            // the slot has another one now: this goes beside it
            t.write(2, &s.file, b"of card 2");
            let p = gamefiles::plan_state(&t.one, &t.two, &g, &s.key, true).unwrap().unwrap();
            let to = p.slots[0].1.clone();
            assert_ne!(to, s.key, "{}", c.id);
            t.go(1, 2, c.id, &game, &p).unwrap();
            assert_eq!(fs::read(t.d.join("2").join(&s.file)).unwrap(), b"of card 2", "{}", c.id);
            assert_eq!(fs::read_to_string(t.d.join("2").join(&p.job.items[0].to)).unwrap(), s.file);
            assert!(!t.d.join("1").join(&s.file).exists() && !states::cores(&t.one.root.lume(), c.id, &game).contains_key(&s.key));
            // deleted with its picture
            cardjob::remove(&t.two.root, &gamefiles::removal_state(&t.two.root, Some(&t.one.root), &t.game(2, c.id, c.arch, &game, &said), &to).unwrap(), &Cards).unwrap();
            assert!(p.job.items.iter().all(|i| !t.d.join("2").join(&i.to).exists()));
        }
        assert!(t.d.join("1").join(c.own[0].0).is_file());
        assert_eq!(gamefiles::plan_state(&t.one, &t.two, &g, "77", false).unwrap().map(|p| p.slots), None);
    }
}

#[test]
fn an_emulator_with_every_slot_used_takes_no_state() {
    let c = TABLE.iter().find(|c| c.id == "psp").unwrap();
    let (t, game) = table_card("slots", c);
    for n in 0..5 {
        t.write(2, &format!("saves/psp/ppsspp/PSP/PPSSPP_STATE/ABCD00001_1.00_{n}.ppst"), b"full");
    }
    let said = entry::Said::default();
    let p = gamefiles::plan_state(&t.one, &t.two, &t.game(1, "psp", "aarch64", &game, &said), "2", true).unwrap().unwrap();
    assert!(p.notes == [Note::StatesLeft(1)] && p.job.items.is_empty() && p.job.remove.is_empty(), "{p:?}");
}

// ---- games that share a save (review 6.9) ----

/// Another game of the same name (its extension, or the system of a folder of the same name) uses the
/// same save and states: it never loses them.
#[test]
fn a_save_of_two_games_is_never_taken_from_the_other() {
    let said = entry::Said::default();
    for (n, (mine, other, folder)) in [("snes/Game.sfc", "snes/Game.smc", "snes"), ("snes/RPG/Game.sfc", "gba/RPG/GAME.gba", "RPG")].into_iter().enumerate() {
        let (save, state) = (format!("saves/{folder}/Game.srm"), format!("states/{folder}/Game.state1"));
        let path = mine.strip_prefix("snes/").unwrap();
        let start = |name: &str| {
            let t = Two::new(&format!("share-{name}-{n}"));
            for f in [&format!("roms/{mine}"), &format!("roms/{other}"), &save, &state] {
                t.put(1, f);
            }
            t
        };
        let has = |t: &Two, n: u8, f: &str| t.d.join(n.to_string()).join(f).is_file();
        // moved: copied, and the originals stay
        let t = start("move");
        let p = t.copy(1, 2, "snes", path, true);
        assert_eq!(p.notes, [Note::SaveStays]);
        assert!(!has(&t, 1, &format!("roms/{mine}")) && has(&t, 1, &format!("roms/{other}")) && has(&t, 1, &save) && has(&t, 1, &state));
        assert!(has(&t, 2, &save) && has(&t, 2, &state));
        // deleted with everything, or its save or state alone
        let t = start("delete");
        let g = t.game(1, "snes", "aarch64", path, &said);
        assert_eq!(gamefiles::shared_with(&t.one.root, None, &g).unwrap().as_deref(), Some(other));
        assert_eq!(gamefiles::removal(&t.one.root, &g, true, &[]).unwrap(), [format!("roms/{mine}")]);
        let refused = Refused::SharedWith(other.to_string());
        assert_eq!(gamefiles::removal_save(&t.one.root, None, &g).unwrap_err(), refused);
        assert_eq!(gamefiles::removal_state(&t.one.root, None, &g, "1").unwrap_err(), refused);
        assert_eq!(gamefiles::plan_save(&t.one, &t.two, &g, true).unwrap_err(), refused);
        assert_eq!(gamefiles::plan_state(&t.one, &t.two, &g, "1", true).unwrap_err(), refused);
        assert!(gamefiles::plan_save(&t.one, &t.two, &g, false).unwrap().is_some(), "a copy takes nothing");
        // the destination has the other game, with a save of its own: a number, and that save stays
        let t = start("there");
        t.put(2, &format!("roms/{other}"));
        t.write(2, &save, b"of the other game");
        let g = t.game(1, "snes", "aarch64", path, &said);
        assert_eq!(gamefiles::plan_save(&t.one, &t.two, &g, false).unwrap_err(), refused);
        let p = t.copy(1, 2, "snes", path, false);
        assert!(p.numbered && p.notes.is_empty(), "{:?}", p.notes);
        assert_eq!(fs::read(t.d.join("2").join(&save)).unwrap(), b"of the other game");
        assert!(has(&t, 2, &save.replace("Game", "Game 2")) && has(&t, 2, &state.replace("Game", "Game 2")));
    }
}

/// What lies beside a game with its name is no other game.
#[test]
fn a_picture_or_a_text_of_the_same_name_is_no_other_game() {
    let t = Two::new("beside");
    for f in ["roms/snes/Game.sfc", "roms/snes/Game.txt", "roms/snes/Game.png", "roms/gba/Game.gba", "saves/snes/Game.srm"] {
        t.put(1, f);
    }
    assert_eq!(t.plan(1, 2, "snes", "aarch64", "Game.sfc", true).unwrap().notes, []);
}

/// Two copies of one disc have one save, by the code of the disc.
#[test]
fn two_games_of_one_disc_code_share_the_save() {
    let c = TABLE.iter().find(|c| c.id == "psp").unwrap();
    let (t, game) = table_card("one-code", c);
    t.put(1, "roms/psp/Other name.chd");
    gamefiles::record_code(&t.one.root, "psp", "Other name.chd", &Code { states: "ABCD00001_1.01".into(), slots: 5 }).unwrap();
    let files = gamefiles::removal(&t.one.root, &t.game(1, "psp", "aarch64", &game, &entry::Said::default()), true, &[]).unwrap();
    assert!(files.iter().all(|f| f.starts_with("roms/")), "{files:?}");
}

#[test]
fn a_disc_that_a_list_cites_from_anywhere_is_part_of_it() {
    for (n, cited) in ["../Disc 1.chd", "..\\Disc 1.chd", "../../psx/Disc 1.chd", "/storage/roms/psx/Disc 1.chd"].iter().enumerate() {
        let t = Two::new(&format!("cited-{n}"));
        t.put(1, "roms/psx/Disc 1.chd");
        t.write(1, "roms/psx/Lists/Game.m3u", format!("{cited}\n").as_bytes());
        let part = Refused::PartOf("Lists/Game.m3u".into());
        let g_said = entry::Said::default();
        assert_eq!(gamefiles::removal(&t.one.root, &t.game(1, "psx", "aarch64", "Disc 1.chd", &g_said), false, &[]), Err(part.clone()), "{cited}");
        assert_eq!(t.plan(1, 2, "psx", "aarch64", "Disc 1.chd", true).unwrap_err(), part, "{cited}");
    }
}

/// A picture that lost its state gives its place.
#[test]
fn a_picture_without_its_state_stops_no_copy() {
    let t = Two::new("alone");
    for f in ["roms/snes/Game.sfc", "states/snes/Game.state1", "states/snes/Game.state1.png"] {
        t.put(1, f);
    }
    t.write(2, "states/snes/Game.state1.png", b"left alone");
    t.copy(1, 2, "snes", "Game.sfc", true);
    assert_eq!(fs::read(t.d.join("2/states/snes/Game.state1.png")).unwrap(), b"states/snes/Game.state1.png");
    assert_eq!(new_files(&Tree::new(), &t.tree(1)), BTreeMap::new());
}

/// The cards make one file of two names that differ by case only: going back to a save does not delete it.
#[test]
fn going_back_deletes_no_name_that_differs_by_case() {
    let t = Two::new("case");
    let saves = t.d.join("1/saves");
    t.write(1, "saves/snes/game.srm", b"old");
    let set = |f: &str| savecopy::SaveSet::of_files(&saves, "snes", "Game", vec![f.into()]);
    let savecopy::Backup::Copied(old) = set("game.srm").backup("20261231-120000").unwrap() else { panic!() };
    t.write(1, "saves/snes/Game.srm", b"new");
    set("Game.srm").restore(&old, "20261231-120001").unwrap();
    // here they are two files: neither was deleted
    assert!(saves.join("snes/Game.srm").exists() && fs::read(saves.join("snes/game.srm")).unwrap() == b"old");
}

// ---- second reading of 6.9 ----

/// blueMSX names a save by the file inside the archive, and by each disk of a list.
#[test]
fn what_is_inside_an_archive_or_a_list_shares_the_save_too() {
    let said = entry::Said::default();
    let zip = lume_core::zipnames::fake(&["folder/Inner.rom"], "");
    let t = Two::new("inside");
    t.write(1, "roms/msx/Pack A.zip", &zip);
    t.write(1, "roms/msx/Pack B.zip", &zip);
    t.put(1, "saves/msx/Inner.sram");
    let files = |t: &Two, id: &str, game: &str| gamefiles::removal(&t.one.root, &t.game(1, id, "aarch64", game, &said), true, &[]).unwrap();
    assert_eq!(files(&t, "msx", "Pack A.zip"), ["roms/msx/Pack A.zip"]);
    fs::remove_file(t.d.join("1/roms/msx/Pack A.zip")).unwrap();
    assert_eq!(files(&t, "msx", "Pack B.zip"), ["roms/msx/Pack B.zip", "saves/msx/Inner.sram"]);
    t.put(1, "roms/msx/Inner.rom");
    assert_eq!(files(&t, "msx", "Inner.rom"), ["roms/msx/Inner.rom"]);
    // an archive that does not read is a doubt
    let t = Two::new("inside-bad");
    t.put(1, "roms/msx/Broken.zip");
    t.put(1, "roms/msx/Inner.rom");
    t.put(1, "saves/msx/Inner.sram");
    assert_eq!(files(&t, "msx", "Inner.rom"), ["roms/msx/Inner.rom"]);
    // two lists, each with a disk of the same name in its own folder
    let t = Two::new("inside-disks");
    for n in ["A", "B"] {
        t.write(1, &format!("roms/msx/{n}.m3u"), format!("{n} disks\\Disk1.dsk\n").as_bytes());
        t.put(1, &format!("roms/msx/{n} disks/Disk1.dsk"));
    }
    t.put(1, "saves/msx/Disk1.dsk.sav");
    assert!(files(&t, "msx", "A.m3u").iter().all(|f| f.starts_with("roms/")));
}

/// An image that was played before the codes were recorded may be of the same disc.
#[test]
fn a_played_game_without_its_code_is_a_doubt() {
    let c = TABLE.iter().find(|c| c.id == "psp").unwrap();
    let said = entry::Said::default();
    let (t, game) = table_card("doubt", c);
    t.put(1, "roms/psp/Me & you.cso");
    let all = |t: &Two| gamefiles::removal(&t.one.root, &t.game(1, "psp", "aarch64", &game, &said), true, &[]).unwrap();
    assert!(all(&t).iter().any(|f| f.starts_with("saves/")), "never played: it has no save");
    let list = |n: &str| t.write(1, "roms/psp/gamelist.xml", format!("<?xml version=\"1.0\"?>\n<gameList>\n<game>\n<path>./Me &amp; you.cso</path>\n<playcount>{n}</playcount>\n</game>\n</gameList>\n").as_bytes());
    list("0");
    assert!(all(&t).iter().any(|f| f.starts_with("saves/")));
    list("2");
    assert!(all(&t).iter().all(|f| f.starts_with("roms/")));
    let g = t.game(1, "psp", "aarch64", &game, &said);
    assert_eq!(gamefiles::shared_with(&t.one.root, None, &g).unwrap().as_deref(), Some("psp/Me & you.cso"));
    assert!(gamefiles::removal_save(&t.one.root, None, &g).is_err());
    assert!(gamefiles::plan_save(&t.one, &t.two, &g, true).is_err());
    assert!(gamefiles::plan_save(&t.one, &t.two, &g, false).unwrap().is_some(), "a copy takes nothing");
    // played once more, it says that it is another disc
    gamefiles::record_code(&t.one.root, "psp", "Me & you.cso", &Code { states: "WXYZ00009_1.00".into(), slots: 5 }).unwrap();
    assert!(all(&t).iter().any(|f| f.starts_with("saves/")));
}

/// A damaged table is kept beside, and the games it named are doubts.
#[test]
fn a_damaged_table_is_kept() {
    let t = Two::new("damaged");
    let bad = b"[\"A.iso\"]\nstates = \"ABCD00001_1.00\"\nslots = 5\n\n[\"B.iso\"]\nsta\x01\x02";
    t.write(1, "system/lume/codes/psp.toml", bad);
    gamefiles::record_code(&t.one.root, "psp", "C.iso", &Code { states: "ABCD00003_1.00".into(), slots: 5 }).unwrap();
    assert_eq!(fs::read(t.d.join("1/system/lume/codes/psp.toml.bad")).unwrap(), bad);
    assert!(fs::read_to_string(t.d.join("1/system/lume/codes/psp.toml")).unwrap().contains("C.iso"));
}

/// The number of a copy is not the one of a game of another system that would share its save.
#[test]
fn a_number_is_free_for_every_system() {
    let t = Two::new("number");
    t.put(1, "roms/snes/RPG/Game.sfc");
    t.put(2, "roms/gba/RPG/Game.gba");
    t.put(2, "roms/gba/RPG/Game 2.gba");
    assert_eq!(t.plan(1, 2, "snes", "aarch64", "RPG/Game.sfc", false).unwrap().path, "RPG/Game 3.sfc");
}

/// Both cards had the same save, or state, when the question was asked, and the one there changed before
/// the answer.
#[test]
fn what_changed_since_the_question_is_not_replaced() {
    let said = entry::Said::default();
    for f in ["saves/snes/Game.srm", "states/snes/Game.state1"] {
        let t = Two::new(&format!("since-{}", &f[..5]));
        for n in [1, 2] {
            t.put(n, "roms/snes/Game.sfc");
            t.put(n, f);
        }
        let g = t.game(1, "snes", "aarch64", "Game.sfc", &said);
        let p = if f.starts_with("saves") { gamefiles::plan_save(&t.one, &t.two, &g, false) } else { gamefiles::plan_state(&t.one, &t.two, &g, "1", false) }.unwrap().unwrap();
        t.write(2, f, b"newer");
        let r = cardjob::run(&p.job, &Cards, &mut |_| true, &mut || gamefiles::before_names(&p, &t.one, &t.two, "20261231-120000"));
        assert_eq!(r, Err(JobError::Taken));
        assert_eq!(fs::read(t.d.join("2").join(f)).unwrap(), b"newer");
    }
}
