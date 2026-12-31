//! Card 2 on the screen (second-card 3.2): the notices, the Card panel by state, the safe
//! removal, the question before the games' options are cleared and the invitation of a game that
//! is on both cards. With LUME_SHOTS, the pictures of every new screen in the three languages.

mod common;

use std::fs;
use std::os::unix::fs::OpenOptionsExt;
use std::path::PathBuf;
use std::time::Duration;

use common::{draw, press};
use lume_core::cardreq;
use lume_core::catalog::Catalog;
use lume_core::link::{Console, LinkState, Member, Mode, Offer, Phase, Play};
use lume_core::testdir::TestDir;
use lume_ui::app::{App, DockItem, Ev, SetRow};
use lume_ui::canvas::FakeCanvas;
use lume_ui::input::Action;
use lume_ui::system::FakeSystem;

const LANGS: [&str; 3] = ["en", "pt", "es"];
const FOLDER: &str = "card2-3f9c0a17be52d846-20261229-143502-1";

struct Cards {
    dir: TestDir,
    catalog: Catalog,
}

impl Cards {
    /// SNES: "Game X" on both cards, one more game on each alone. `empty`: card 2 with none.
    fn new(name: &str) -> Cards {
        Cards::with(name, &["Game X", "Game Z"])
    }

    fn with(name: &str, two: &[&str]) -> Cards {
        let c = Cards { dir: TestDir::new(&format!("lume-ui-card2-{name}")), catalog: common::catalog() };
        for (card, games) in [("storage", &["Game X", "Game Y"][..]), ("storage2", two)] {
            let dir = c.dir.join(card).join("roms/snes");
            fs::create_dir_all(&dir).unwrap();
            for g in games {
                fs::write(dir.join(format!("{g}.sfc")), g).unwrap();
            }
        }
        common::index(&c.dir, &c.catalog);
        fs::create_dir_all(c.service()).unwrap();
        let cmd = c.service().join("cmd");
        let p = std::ffi::CString::new(cmd.to_str().unwrap()).unwrap();
        assert_eq!(unsafe { libc::mkfifo(p.as_ptr(), 0o620) }, 0);
        std::mem::forget(fs::OpenOptions::new().read(true).custom_flags(libc::O_NONBLOCK).open(cmd).unwrap());
        c
    }

    fn service(&self) -> PathBuf {
        self.dir.join("run-card")
    }

    fn requests(&self) -> String {
        use std::io::Read;
        let mut s = String::new();
        let mut f = fs::OpenOptions::new().read(true).custom_flags(libc::O_NONBLOCK).open(self.service().join("cmd")).unwrap();
        let _ = f.read_to_string(&mut s);
        s
    }

    /// The state of lume-card with `keys` (one a line).
    fn state(&self, keys: &str) {
        let id = if keys.contains("slot2-id") { "" } else { "\nslot2-id 3f9c0a17be52d846 1" };
        let text = format!("version 1\n{keys}{id}\nslot2-size 31900000000\npid 1\n");
        lume_core::atomic::write(&self.service().join("state"), text.as_bytes()).unwrap();
    }

    fn app(&self, lang: &str) -> App<FakeSystem> {
        let sys = FakeSystem { batt: Some((82, false)), free: Some(58_400_000_000), card2: Some(31_900_000_000), card2_free: Some(21_400_000_000), ..Default::default() };
        let mut a = App::new(common::paths(&self.dir), self.catalog.clone(), common::runners(), "aarch64", sys);
        a.settings.language = lang.into();
        a.texts = common::texts(lang);
        a.clock_fixed = Some("14:35".into());
        a.card_run = self.service();
        a.info_dir = self.dir.join("info");
        a.power_state = self.dir.join("no-power-state");
        a.power_fifo = self.dir.join("no-power");
        a.link_cmd = self.dir.join("no-link");
        a
    }

    /// What the watch of card 2 sends for a new state: the lists, then the state.
    fn says(&self, a: &mut App<FakeSystem>, keys: &str) {
        // (the scan of common::card2 needs a ready card, and leaves its own state)
        let lists = keys.starts_with("slot2 ready").then(|| common::card2(&self.dir, &self.catalog)).flatten();
        self.state(keys);
        let lists = lists.and_then(|_| lume_ui::library::Card2Lists::load(&self.service(), &self.dir.join("storage2"), &self.catalog).map(std::sync::Arc::new));
        a.handle(Ev::Card2(lists));
        a.handle(Ev::Slot2(cardreq::read_card2_seen(&self.service())));
    }

    /// A launcher that saw these states, one after the other.
    fn after(&self, lang: &str, states: &[&str]) -> App<FakeSystem> {
        let _ = fs::remove_file(self.dir.join("run/card2-seen"));
        let mut a = self.app(lang);
        for s in states {
            self.says(&mut a, s);
        }
        a
    }

    /// The Card panel of the Settings, the focus on the item.
    fn panel(&self, lang: &str, keys: &str) -> App<FakeSystem> {
        let mut a = self.after(lang, &[keys]);
        open_card_item(&mut a);
        a
    }
}

fn open_card_item(a: &mut App<FakeSystem>) {
    while a.dock[a.dock_focus] != DockItem::Settings {
        press(a, Action::Right);
    }
    press(a, Action::A);
    while a.set_rows()[a.settings_focus] != SetRow::Card {
        press(a, Action::Down);
    }
}

/// The texts of the frame in one line, in the order drawn.
fn all(cv: &FakeCanvas) -> String {
    cv.texts.iter().map(|t| t.0.as_str()).collect::<Vec<_>>().join(" ")
}

/// Whether `s` is on the frame, also broken into lines at spaces or inside a path.
fn says(cv: &FakeCanvas, s: &str) -> bool {
    let bare = |t: &str| t.split_whitespace().collect::<String>();
    cv.texts.iter().map(|t| bare(&t.0)).collect::<String>().contains(&bare(s))
}

fn shown(a: &mut App<FakeSystem>, key: &'static str) -> bool {
    let text = a.texts.get(key).to_string();
    says(&draw(a), &text)
}

fn too_wide_only_for_the_stand_in(t: &str) -> bool {
    let lines = ["Última optimización", "Última verificación", "Retirar la tarjeta 2 con seguridad", "Instalar en la tarjeta 2", "Formatear la tarjeta 2"];
    lume_ui::font::Font::bundled().is_none() && lines.contains(&t)
}

/// Nothing cut. Without the image's Roboto the stand-in widths (0.55 em a character) are wider
/// than it on the Spanish lines of the panel, so those are only checked with the font
/// (LUME_FONT, tests/ui.rs).
fn fits(cv: &FakeCanvas, what: &str) {
    let cut: Vec<_> = cv.clipped.iter().filter(|t| !too_wide_only_for_the_stand_in(t)).collect();
    assert!(cut.is_empty(), "{what}: cut {cut:?}");
    assert!(cv.texts.iter().all(|(_, r)| r.x >= 0 && r.right() <= 640 && r.y >= 0 && r.bottom() <= 480), "{what}: {:?}", cv.texts);
}

/// The prototype's ruler: the notice is centered, its foot at y 412.9, and the line of the buttons
/// (the lowest texts of the frame) is all below it.
fn above_the_buttons(cv: &FakeCanvas, a: &App<FakeSystem>, what: &str) {
    let r = cv.fills.iter().find(|(_, col)| *col == a.theme.color("toast_bg")).map(|(r, _)| *r).unwrap_or_else(|| panic!("{what}: no notice"));
    assert!((r.bottom() as f32 - 412.9).abs() <= 1.0 && (r.x - (640 - r.right())).abs() <= 1, "{what}: {r:?}");
    let buttons = cv.texts.iter().map(|t| t.1.y).max().unwrap();
    assert!(buttons > r.bottom(), "{what}: the buttons at {buttons} are under {r:?}");
}

const READY: &str = "slot2 ready";
const ABSENT: &str = "slot2 absent";

#[test]
fn the_notices_of_the_slot_in_the_three_languages() {
    let c = Cards::new("notices");
    for lang in LANGS {
        let mut a = c.after(lang, &[ABSENT, "slot2 mounting", READY]);
        let count = a.texts.get("s2_in").replace("{n}", "2");
        let cv = draw(&mut a);
        assert!(says(&cv, &count), "{lang}: {}", all(&cv));
        fits(&cv, lang);
        for (states, key) in [
            (&[ABSENT, "slot2 checking"][..], "s2_checking"),
            (&[ABSENT, "slot2 mounting", "slot2 refused badfs"], "s2_bad"),
            // the launcher came up when the card had already been refused: said once
            (&["slot2 refused damaged"], "s2_bad"),
            (&["slot2 checking"], "s2_checking"),
            (&["slot2 mounting", READY, "slot2 gone"], "s2_out"),
            (&["slot2 mounting", READY, ABSENT], "s2_out"),
            (&["slot2 mounting", READY, "slot2 ejecting", "slot2 safe"], "s2_safe"),
        ] {
            let mut a = c.after(lang, states);
            assert!(shown(&mut a, key), "{lang} {states:?}: {}", all(&draw(&mut a)));
            let cv = draw(&mut a);
            fits(&cv, &format!("{lang} {key}"));
            above_the_buttons(&cv, &a, &format!("{lang} {key}"));
        }
        // the power button with a job on card 2 (2.15)
        let mut a = c.after(lang, &[READY]);
        a.dismiss_notice();
        // and a new tap, which cancels the sleep
        for (n, key) in [(lume_core::sleep::Notice::Wait(7), "s2_sleepWait"), (lume_core::sleep::Notice::Stay(8), "s2_sleepStay")] {
            assert!(a.handle(Ev::Sleep(n)));
            let cv = draw(&mut a);
            assert!(says(&cv, a.texts.get(key)), "{lang}: {}", all(&cv));
            fits(&cv, &format!("{lang} {key}"));
            above_the_buttons(&cv, &a, &format!("{lang} {key}"));
            assert_eq!(a.suspend_reply, None, "nothing to answer, nothing stops");
        }
    }
}

/// The notice that is on the screen (the toast), if any.
fn any_notice(a: &mut App<FakeSystem>) -> bool {
    let cv = draw(a);
    let bg = a.theme.color("toast_bg");
    cv.fills.iter().any(|(_, col)| *col == bg)
}

#[test]
fn no_notice_at_boot_nor_for_what_the_player_did() {
    let c = Cards::new("quiet");
    // the card was in the slot when the console came up
    let mut a = c.after("en", &["slot2 mounting", READY]);
    assert!(!any_notice(&mut a), "{}", all(&draw(&mut a)));
    // no card, or one released before this launcher started
    // (or the system's own, when the console started from slot 2)
    for first in [ABSENT, "slot2 safe", "slot2 mounting", "slot2 refused system"] {
        let mut a = c.after("en", &[first]);
        assert!(!any_notice(&mut a), "{first}");
    }
    // released then taken out, or a refused one taken out: nothing more to say
    for states in [&["slot2 safe", ABSENT][..], &["slot2 refused badfs", ABSENT]] {
        let mut a = c.after("en", states);
        assert!(!shown(&mut a, "s2_out"), "{states:?}");
    }
    // a launcher that starts again after a game sees the same card: nothing
    let mut a = c.after("en", &["slot2 mounting", READY]);
    drop(a);
    a = c.app("en");
    c.says(&mut a, READY);
    assert!(!any_notice(&mut a));
}

#[test]
fn a_card_that_changed_during_a_game_is_said_on_the_way_back() {
    let c = Cards::new("back");
    drop(c.after("en", &[ABSENT]));
    let mut a = c.app("en");
    c.says(&mut a, READY);
    assert!(says(&draw(&mut a), "Card 2: 2 games in the list"), "{}", all(&draw(&mut a)));
    drop(a);
    let mut a = c.app("en");
    c.says(&mut a, "slot2 gone");
    assert!(shown(&mut a, "s2_out"));
}

/// gone, mounting, ready with another slot2-id, with nobody at the slot (a sleep in which another
/// device wrote the card): "came out" does not stay on screen once the card is back.
#[test]
fn a_card_that_comes_back_by_itself_is_not_said_to_be_out() {
    let c = Cards::new("woke");
    let again = "slot2 ready\nslot2-id 7b21e04c99aa1350 2";
    for lang in LANGS {
        let mut a = c.after(lang, &["slot2 mounting", READY]);
        c.says(&mut a, "slot2 gone");
        assert!(shown(&mut a, "s2_out"), "{lang}");
        c.says(&mut a, "slot2 mounting\nslot2-id 7b21e04c99aa1350 2");
        assert!(!shown(&mut a, "s2_out"), "{lang}: {}", all(&draw(&mut a)));
        c.says(&mut a, again);
        let cv = draw(&mut a);
        assert!(!says(&cv, a.texts.get("s2_out")), "{lang}");
        assert!(says(&cv, &a.texts.get("s2_in").replace("{n}", "2")), "{lang}: {}", all(&cv));
        // back, but not writable again: refused, not out
        c.says(&mut a, "slot2 gone");
        c.says(&mut a, "slot2 refused read");
        assert!(shown(&mut a, "s2_bad") && !shown(&mut a, "s2_out"), "{lang}: {}", all(&draw(&mut a)));
    }
    // with no game listed yet, the old notice leaves all the same
    let c = Cards::with("woke-none", &[]);
    let mut a = c.after("en", &["slot2 mounting", READY]);
    c.says(&mut a, "slot2 gone");
    c.says(&mut a, "slot2 mounting");
    c.says(&mut a, again);
    assert!(!any_notice(&mut a), "{}", all(&draw(&mut a)));
}

#[test]
fn a_card_with_one_game_or_none() {
    let c = Cards::with("one", &["Game Z"]);
    let mut a = c.after("pt", &[ABSENT, READY]);
    assert!(shown(&mut a, "s2_in1"), "{}", all(&draw(&mut a)));
    let c = Cards::with("none", &[]);
    let mut a = c.app("pt");
    c.says(&mut a, ABSENT);
    a.card2_scan_wait = Duration::from_millis(200);
    c.says(&mut a, READY);
    assert!(!any_notice(&mut a), "the scan may still bring games");
    assert!(a.wait().is_some_and(|d| d <= a.card2_scan_wait), "one wake-up for it");
    std::thread::sleep(Duration::from_millis(250));
    assert!(a.handle(Ev::Tick));
    assert!(shown(&mut a, "s2_in0"), "{}", all(&draw(&mut a)));
    // the scan ends later: the count
    fs::write(c.dir.join("storage2/roms/snes/Game Z.sfc"), "z").unwrap();
    c.says(&mut a, READY);
    assert!(shown(&mut a, "s2_in1"), "{}", all(&draw(&mut a)));
}

#[test]
fn a_repair_says_what_changed_and_where_the_copy_is() {
    let c = Cards::new("repair");
    for lang in LANGS {
        for (value, counts, folder) in [
            (format!("2 1 {FOLDER}"), Some(("2", "1")), true),
            ("3 0".to_string(), Some(("3", "0")), false),
            (format!("unknown {FOLDER}"), None, true),
            ("unknown".to_string(), None, false),
        ] {
            let ready = format!("{READY}\nslot2-repair {value}");
            let mut a = c.after(lang, &["slot2 checking", &ready]);
            let cv = draw(&mut a);
            let did = match counts {
                Some((g, o)) => a.texts.get("s2_repair").replace("{g}", g).replace("{o}", o),
                None => a.texts.get("s2_repairUnknown").to_string(),
            };
            let copy = match folder {
                true => format!("{} recovery/{FOLDER}", a.texts.get("s2_repairCopy")),
                false => a.texts.get("s2_repairNoCopy").to_string(),
            };
            assert!(says(&cv, &did) && says(&cv, &copy), "{lang} {value}: {}", all(&cv));
            fits(&cv, &format!("{lang} {value}"));
            // the panel keeps it after the notice goes
            open_card_item(&mut a);
            let cv = draw(&mut a);
            assert!(says(&cv, &copy), "{lang} {value}: {}", all(&cv));
            fits(&cv, &format!("{lang} panel {value}"));
        }
        // refused with a copy: not "repaired", only where the copy is
        let refused = format!("slot2 refused damaged\nslot2-repair unknown {FOLDER}");
        let mut a = c.after(lang, &["slot2 checking", &refused]);
        let cv = draw(&mut a);
        let copy = format!("{} recovery/{FOLDER}", a.texts.get("s2_repairCopy"));
        assert!(says(&cv, a.texts.get("s2_bad")) && says(&cv, &copy) && !says(&cv, a.texts.get("s2_repairUnknown")), "{lang}: {}", all(&cv));
        fits(&cv, lang);
        open_card_item(&mut a);
        let cv = draw(&mut a);
        assert!(says(&cv, a.texts.get("s2_rDamagedNote")) && says(&cv, &copy), "{lang}: {}", all(&cv));
        fits(&cv, lang);
    }
}

/// The panel: the value beside "Card 2", the action of card 2, whether "Install" is offered and
/// the note.
const PANELS: [(&str, &str, Option<&str>, bool, Option<&str>); 19] = [
    ("slot2 ready", "s2_free", Some("s2_eject"), true, None),
    ("slot2 mounting", "s2_rMounting", None, false, None),
    ("slot2 checking", "s2_rChecking", None, false, None),
    ("slot2 ejecting", "s2_rEjecting", None, false, None),
    ("slot2 safe", "s2_rSafe", Some("s2_again"), true, None),
    ("slot2 refused badfs", "s2_rFormat", None, true, Some("s2_rFormatNote")),
    ("slot2 refused size", "s2_rSize", None, true, Some("s2_rSizeNote")),
    ("slot2 refused damaged", "s2_rDamaged", None, true, Some("s2_rDamagedNote")),
    ("slot2 refused samecid", "s2_rTwin", None, false, Some("s2_rTwinNote")),
    ("slot2 refused readonly", "s2_rReadOnly", None, true, Some("s2_rReadOnlyNote")),
    ("slot2 refused read", "s2_rRead", Some("s2_again"), true, Some("s2_rReadNote")),
    ("slot2 refused system", "s2_rSystem", None, false, Some("s2_rSystemNote")),
    ("slot2 refused notsd", "s2_rNotSd", None, false, Some("s2_rNotSdNote")),
    ("slot2 refused busy", "s2_rBusy", Some("s2_again"), true, Some("s2_rBusyNote")),
    ("slot2 refused write", "s2_rFull", Some("s2_again"), true, Some("s2_rFullNote")),
    ("slot2 refused other", "s2_rNotRead", Some("s2_again"), true, Some("s2_rNotReadNote")),
    ("slot2 failed write", "s2_rFailed", None, true, Some("s2_rFailedNote")),
    ("slot2 installing", "s2_rInstalling", None, false, None),
    ("slot2 formatting 1 3", "s2_rFormatting", None, false, None),
];

#[test]
fn the_card_panel_by_state_in_the_three_languages() {
    let c = Cards::new("panel");
    let m = c.dir.join("storage/system/card");
    fs::create_dir_all(&m).unwrap();
    for (f, v) in [("last-trim", "150"), ("last-check", "150"), ("last-trim-result", "ok 1288490188")] {
        fs::write(m.join(f), format!("{v}\n")).unwrap();
    }
    for lang in LANGS {
        for (keys, value, action, install, note) in PANELS {
            let what = format!("{lang} {keys}");
            let mut a = c.panel(lang, keys);
            a.dismiss_notice();
            let cv = draw(&mut a);
            fits(&cv, &what);
            let has = |k: &'static str| cv.has_text(a.texts.get(k));
            assert!(has(value), "{what}: {}", all(&cv));
            if keys == READY {
                assert!(cv.has_text(if lang == "en" { "21.4 GB" } else { "21,4 GB" }), "{what}");
            } else {
                assert!(has("s2_row"), "{what}");
            }
            for k in ["s2_eject", "s2_again"] {
                assert_eq!(has(k), action == Some(k), "{what} {k}: {}", all(&cv));
            }
            assert_eq!((has("fmt2_row"), has("card2_row")), (install, install), "{what}: {}", all(&cv));
            if let Some(k) = note {
                assert!(says(&cv, a.texts.get(k)), "{what}: {}", all(&cv));
            }
            // inside the panel
            let panel = cv.fills.iter().find(|(r, col)| *col == a.theme.color("panel_bg") && r.w > 300).map(|(r, _)| *r).unwrap();
            for (t, r) in cv.texts.iter().filter(|(t, r)| r.x > 280 && r.y > panel.y && r.y < panel.bottom() && !too_wide_only_for_the_stand_in(t)) {
                assert!(r.right() <= panel.right() && r.bottom() <= panel.bottom(), "{what}: {t} {r:?} past {panel:?}");
            }
        }
        // no card: no line of it
        for keys in [ABSENT, "slot2 gone"] {
            let mut a = c.panel(lang, keys);
            assert!(!draw(&mut a).has_text(a.texts.get("s2_row")), "{keys}");
        }
    }
}

/// The action lines where the prototype has them (design-das-telas.md, second-card, at 640x480):
/// x 298.5, 311.1 wide; the card 2 line under "Free space", the removal before "Install".
#[test]
fn the_panel_against_the_prototype_ruler() {
    let near = |a: i32, b: f32| (a as f32 - b).abs() <= 1.0;
    let c = Cards::new("ruler");
    for lang in LANGS {
        let mut a = c.panel(lang, READY);
        a.dismiss_notice();
        press(&mut a, Action::A);
        press(&mut a, Action::Down);
        let cv = draw(&mut a);
        let pill = cv.fills.iter().find(|(r, col)| *col == a.theme.color("sel_bg") && r.x > 280).map(|(r, _)| *r).unwrap();
        assert!(near(pill.x, 298.5) && near(pill.w, 311.1), "{lang}: {pill:?}");
        let y = |k: &'static str| cv.texts.iter().find(|t| t.0 == a.texts.get(k) && t.1.x > 280).map(|t| t.1).unwrap_or_else(|| panic!("{lang} {k}: {}", all(&cv)));
        let (free, two, opt, eject, install) = (y("card_free"), y("s2_free"), y("card_trim_now"), y("s2_eject"), y("card2_row"));
        assert!(free.y < two.y && two.y - free.y <= 30 && two.y < opt.y && opt.y < eject.y && eject.y < install.y, "{lang}");
        assert!(eject.y >= pill.y && eject.bottom() <= pill.bottom(), "{lang}: one line, in the pill");
        assert!(says(&cv, a.texts.get("s2_ejectNote")), "{lang}: {}", all(&cv));
        fits(&cv, lang);
    }
}

#[test]
fn safe_to_take_out_only_when_the_service_says_so() {
    let c = Cards::new("eject");
    for lang in LANGS {
        let mut a = c.panel(lang, READY);
        a.dismiss_notice();
        c.requests();
        press(&mut a, Action::A);
        press(&mut a, Action::Down);
        press(&mut a, Action::A);
        assert_eq!(c.requests(), "eject-card2\n", "{lang}");
        for _ in 0..3 {
            a.handle(Ev::Tick);
        }
        assert!(!shown(&mut a, "s2_safe"), "{lang}: nothing assumed");
        c.says(&mut a, "slot2 ready\neject-card2 running");
        c.says(&mut a, "slot2 ejecting\neject-card2 running");
        assert!(!shown(&mut a, "s2_safe"), "{lang}");
        c.says(&mut a, "slot2 safe\neject-card2 ok");
        let cv = draw(&mut a);
        assert!(says(&cv, a.texts.get("s2_safe")) && cv.has_text(a.texts.get("s2_again")), "{lang}: {}", all(&cv));
        // the focus stays on the line, now "Use card 2 again"
        assert_eq!(a.panel_focus, Some(1), "{lang}");
        press(&mut a, Action::A);
        assert_eq!(c.requests(), "mount-card2\n", "{lang}");
        a.dismiss_notice();
        c.says(&mut a, "slot2 mounting\nmount-card2 running");
        c.says(&mut a, "slot2 ready\nmount-card2 ok");
        assert!(says(&draw(&mut a), &a.texts.get("s2_in").replace("{n}", "2")), "{lang}: {}", all(&draw(&mut a)));
    }
}

#[test]
fn a_removal_that_is_refused_says_why() {
    let c = Cards::new("busy");
    for lang in LANGS {
        for (word, why) in [("game", "s2_wGame"), ("copy", "s2_wCopy"), ("pc", "s2_wPc"), ("busy", "s2_wBusy"), ("write", "s2_wWrite"), ("other", "s2_wOther")] {
            // the same answer twice in a row is two answers
            let mut a = c.panel(lang, &format!("{READY}\neject-card2 fail {word}"));
            a.dismiss_notice();
            press(&mut a, Action::A);
            press(&mut a, Action::Down);
            press(&mut a, Action::A);
            assert!(!any_notice(&mut a), "{lang} {word}: the old answer is not the new one");
            c.says(&mut a, &format!("{READY}\neject-card2 fail {word}"));
            let text = a.texts.get("s2_inUse").replace("{x}", a.texts.get(why));
            let cv = draw(&mut a);
            assert!(says(&cv, &text) && !says(&cv, a.texts.get("s2_safe")), "{lang} {word}: {}", all(&cv));
            fits(&cv, &format!("{lang} {word}"));
        }
        let mut a = c.panel(lang, "slot2 safe");
        press(&mut a, Action::A);
        press(&mut a, Action::Down);
        press(&mut a, Action::A);
        c.says(&mut a, "slot2 safe\nmount-card2 fail busy");
        let text = a.texts.get("s2_notUsed").replace("{x}", a.texts.get("s2_wBusy"));
        assert!(says(&draw(&mut a), &text), "{lang}: {}", all(&draw(&mut a)));
    }
    // no service to take the request
    let mut a = c.panel("en", READY);
    a.dismiss_notice();
    fs::remove_file(c.service().join("cmd")).unwrap();
    press(&mut a, Action::A);
    press(&mut a, Action::Down);
    press(&mut a, Action::A);
    assert!(shown(&mut a, "s2_noService"));
}

#[test]
fn each_reason_of_an_install_has_its_text() {
    let c = Cards::new("install");
    for lang in LANGS {
        for code in ["game", "copy", "pc", "busy", "samecid", "gone", "source"] {
            let mut a = c.panel(lang, &format!("{READY}\ncard2 fail {code}"));
            a.dismiss_notice();
            let cv = draw(&mut a);
            let key = format!("card2_f_{code}");
            assert!(cv.has_text(a.texts.get(&key)), "{lang} {code}: {}", all(&cv));
            fits(&cv, &format!("{lang} {code}"));
        }
    }
}

/// On the line "Format card 2" of the panel, the focus on it.
fn on_format(a: &mut App<FakeSystem>) {
    press(a, Action::A);
    let row = a.texts.get("fmt2_row").to_string();
    for _ in 0..5 {
        if sel(a, &row) {
            return;
        }
        press(a, Action::Down);
    }
    panic!("no line {row}: {}", all(&draw(a)));
}

/// The focused line has the text `s`.
fn sel(a: &mut App<FakeSystem>, s: &str) -> bool {
    let cv = draw(a);
    let pills = cv.fills.iter().filter(|(_, col)| *col == a.theme.color("sel_bg")).map(|(r, _)| *r);
    let holds = |p: lume_ui::canvas::Rect| cv.texts.iter().any(|(t, r)| t == s && r.x >= p.x && r.right() <= p.right() && r.y >= p.y && r.bottom() <= p.bottom());
    pills.into_iter().any(holds)
}

#[test]
fn format_card_2_asks_with_what_is_on_it_and_the_focus_on_cancel() {
    let c = Cards::new("format");
    let saves = c.dir.join("storage2/saves/snes");
    fs::create_dir_all(&saves).unwrap();
    for f in ["Game X.srm", "Game Z.srm", "sub.dat", ".hidden"] {
        fs::write(saves.join(f), "x").unwrap();
    }
    for lang in LANGS {
        let size = if lang == "en" { "31.9 GB" } else { "31,9 GB" };
        let mut a = c.panel(lang, READY);
        a.dismiss_notice();
        c.requests();
        on_format(&mut a);
        let cv = draw(&mut a);
        assert!(says(&cv, a.texts.get("fmt2_note")), "{lang}: {}", all(&cv));
        fits(&cv, lang);
        press(&mut a, Action::A);
        let cv = draw(&mut a);
        let words = match lang {
            "en" => ("2 games", "3 saves"),
            "pt" => ("2 jogos", "3 saves"),
            _ => ("2 juegos", "3 partidas"),
        };
        let ask = a.texts.get("fmt2_ask").replace("{x}", size).replace("{g}", words.0).replace("{s}", words.1);
        assert!(says(&cv, &ask) && cv.has_text(a.texts.get("fmt2_title")), "{lang}: {}", all(&cv));
        fits(&cv, &format!("{lang} question"));
        // the affirmative on top, the focus on Cancel
        let (yes, no) = (a.texts.get("fmt2_yes").to_string(), a.texts.get("cancel").to_string());
        let y = |s: &str| cv.texts.iter().find(|t| t.0 == s).unwrap().1.y;
        assert!(y(&yes) < y(&no) && sel(&mut a, &no), "{lang}");
        // Cancel, B, and left or right: nothing is asked of the service
        press(&mut a, Action::A);
        let row = a.texts.get("fmt2_row").to_string();
        assert!(sel(&mut a, &row), "{lang}: back on the line");
        press(&mut a, Action::A);
        press(&mut a, Action::Left);
        assert!(sel(&mut a, &no), "{lang}");
        press(&mut a, Action::B);
        assert_eq!(c.requests(), "", "{lang}");
        press(&mut a, Action::A);
        press(&mut a, Action::Up);
        press(&mut a, Action::A);
        assert_eq!((c.requests().as_str(), a.exit.is_none()), ("format-card2\n", true), "{lang}");
    }
    // one of each
    let c = Cards::with("format-one", &["Game Z"]);
    fs::create_dir_all(c.dir.join("storage2/saves")).unwrap();
    fs::write(c.dir.join("storage2/saves/a.srm"), "x").unwrap();
    let mut a = c.panel("pt", READY);
    on_format(&mut a);
    press(&mut a, Action::A);
    assert!(says(&draw(&mut a), "tem 1 jogo e 1 save."), "{}", all(&draw(&mut a)));
}

#[test]
fn a_card_that_was_not_read_can_be_formatted_and_the_question_says_so() {
    let c = Cards::new("format-blind");
    for lang in LANGS {
        for keys in ["slot2 refused badfs", "slot2 refused damaged", "slot2 refused read", "slot2 failed verify", "slot2 safe", "slot2 ready\ncheck-card2 fail read"] {
            let mut a = c.panel(lang, keys);
            a.dismiss_notice();
            on_format(&mut a);
            press(&mut a, Action::A);
            let cv = draw(&mut a);
            let ask = a.texts.get("fmt2_ask_blind").replace("{x}", if lang == "en" { "31.9 GB" } else { "31,9 GB" });
            assert!(says(&cv, &ask), "{lang} {keys}: {}", all(&cv));
            fits(&cv, &format!("{lang} {keys}"));
        }
    }
}

/// Another card, or the same one in another state, with a question about erasing it on the screen.
#[test]
fn a_question_about_a_card_goes_when_the_card_changes() {
    let c = Cards::new("format-swap");
    for (row, verb) in [("fmt2_row", "format-card2\n"), ("card2_row", "build-card2\n")] {
        for (now, stays) in [(READY, true), ("slot2 gone", false), (ABSENT, false), ("slot2 ready\nslot2-id 7b21e04c99aa1350 1", false), ("slot2 mounting", false), ("slot2 refused read", false)] {
            let mut a = c.panel("en", READY);
            a.dismiss_notice();
            on_format(&mut a);
            if row == "card2_row" {
                press(&mut a, Action::Down);
            }
            press(&mut a, Action::A);
            press(&mut a, Action::Up);
            c.requests();
            c.says(&mut a, now);
            assert_eq!(draw(&mut a).has_text("Cancel"), stays, "{row} {now}: {}", all(&draw(&mut a)));
            if stays {
                press(&mut a, Action::A);
                assert_eq!(c.requests(), verb);
            }
        }
    }
}

#[test]
fn a_format_ends_with_its_free_space_or_why_not() {
    let c = Cards::new("format-end");
    for lang in LANGS {
        let mut a = c.panel(lang, READY);
        a.dismiss_notice();
        // the service's own steps cover the launcher, by their name
        let p = lume_core::progress::Progress::steps(2, 3, "ld_f2").with_title("ld_tformat2");
        assert!(a.handle(Ev::LongTask(Some(("format2".into(), p)))));
        let cv = draw(&mut a);
        for k in ["ld_tformat2", "ld_f2"] {
            assert!(cv.has_text(&lume_core::loading::text(lang, k)), "{lang} {k}: {}", all(&cv));
        }
        c.state(&format!("{READY}\nformat-card2 ok 31900000000"));
        a.handle(Ev::LongTask(None));
        let ok = a.texts.get("fmt2_ok").replace("{x}", if lang == "en" { "21.4 GB" } else { "21,4 GB" });
        let cv = draw(&mut a);
        assert!(says(&cv, &ok), "{lang}: {}", all(&cv));
        fits(&cv, lang);
        // each reason; the note says the card is unreadable only when the format had begun
        for (code, slot, key, note) in [
            ("game", READY, "card2_f_game", "fmt2_note"),
            ("copy", READY, "card2_f_copy", "fmt2_note"),
            ("pc", READY, "card2_f_pc", "fmt2_note"),
            ("busy", READY, "card2_f_busy", "fmt2_note"),
            ("small", READY, "card2_f_small", "fmt2_note"),
            ("readonly", "slot2 refused readonly", "s2_rReadOnly", "fmt2_note"),
            ("other", READY, "fmt2_f_other", "fmt2_note"),
            ("write", "slot2 failed write", "card2_f_write", "fmt2_fail_note"),
            ("verify", "slot2 failed verify", "card2_f_verify", "fmt2_fail_note"),
        ] {
            let mut a = c.panel(lang, &format!("{slot}\nformat-card2 fail {code}"));
            a.dismiss_notice();
            on_format(&mut a);
            let cv = draw(&mut a);
            assert!(cv.has_text(a.texts.get(key)) && says(&cv, a.texts.get(note)), "{lang} {code}: {}", all(&cv));
            fits(&cv, &format!("{lang} {code}"));
        }
    }
}

/// The fullest panel with the format's line and a result, in the image's font (LUME_FONT).
#[test]
fn the_format_line_against_the_prototype_ruler() {
    let near = |a: i32, b: f32| (a as f32 - b).abs() <= 1.0;
    let c = Cards::new("format-ruler");
    let m = c.dir.join("storage/system/card");
    fs::create_dir_all(&m).unwrap();
    for (f, v) in [("last-trim", "150"), ("last-check", "150"), ("last-trim-result", "ok 1288490188"), ("last-boot-check", "ok 0"), ("last-expand", "160"), ("last-expand-result", "ok 3700000000")] {
        fs::write(m.join(f), format!("{v}\n")).unwrap();
    }
    for lang in LANGS {
        for keys in ["slot2 ready", "slot2 ready\nformat-card2 ok 31900000000", "slot2 failed write\nformat-card2 fail write", "slot2 refused badfs"] {
            let what = format!("{lang} {keys}");
            let mut a = c.panel(lang, keys);
            a.dismiss_notice();
            on_format(&mut a);
            let cv = draw(&mut a);
            let pill = cv.fills.iter().find(|(r, col)| *col == a.theme.color("sel_bg") && r.x > 280).map(|(r, _)| *r).unwrap();
            assert!(near(pill.x, 298.5) && near(pill.w, 311.1) && (pill.h as f32 - 25.8).abs() <= 1.5, "{what}: {pill:?}");
            let y = |k: &'static str| cv.texts.iter().find(|t| t.0 == a.texts.get(k) && t.1.x > 280).map(|t| t.1.y);
            assert!(y("fmt2_row") < y("card2_row") && y("s2_eject") < y("fmt2_row") && y("card_trim_now") < y("fmt2_row"), "{what}");
            fits(&cv, &what);
            let panel = cv.fills.iter().find(|(r, col)| *col == a.theme.color("panel_bg") && r.w > 300).map(|(r, _)| *r).unwrap();
            for (t, r) in cv.texts.iter().filter(|(t, r)| r.x > 280 && r.y > panel.y && r.y < panel.bottom() && !too_wide_only_for_the_stand_in(t)) {
                assert!(r.right() <= panel.right() && r.bottom() <= panel.bottom(), "{what}: {t} {r:?} past {panel:?}");
            }
            // the whole note, under the last line
            let note = a.texts.get(if keys.contains("failed") { "fmt2_fail_note" } else { "fmt2_note" });
            assert!(says(&cv, note), "{what}: {}", all(&cv));
        }
    }
}

#[test]
fn the_launcher_says_why_a_game_of_card_2_was_closed_or_not_opened() {
    let c = Cards::new("closed");
    for lang in LANGS {
        for (word, key, slot) in [
            ("card2_out", "s2_outGame", "slot2 gone"),
            ("card2_out", "s2_errGame", "slot2 refused read"),
            // already back when the launcher starts
            ("card2_out", "s2_backGame", READY),
            ("card2_port", "s2_port", READY),
            ("card2_not_ready", "s2_notReady", "slot2 ejecting"),
            ("card2_not_saved", "s2_lostSave", READY),
            // the check after the game was faster than the launcher
            ("card2_closed", "s2_lostSave", "slot2 refused read"),
            ("card2_closed", "s2_doubtSave", &format!("{READY}\nslot2-unsaved 100 io")),
            ("card2_closed", "s2_fullSave", &format!("{READY}\nslot2-unsaved 100 full")),
        ] {
            let _ = fs::remove_file(c.dir.join("run/card2-told"));
            // the notice is read as the launcher starts, in the language of its settings
            let before = c.after(lang, &["slot2 mounting", READY]);
            before.settings.save(&c.dir.join("storage/system/lume/settings.toml")).unwrap();
            drop(before);
            c.state(slot);
            fs::write(c.dir.join("run/link-notice"), format!("{word}\n")).unwrap();
            let mut a = c.app(lang);
            c.says(&mut a, slot);
            let cv = draw(&mut a);
            assert!(says(&cv, a.texts.get(key)), "{lang} {word} {slot}: {}", all(&cv));
            assert!(!says(&cv, a.texts.get("s2_out")), "{lang} {word}: one notice, the fuller one");
            fits(&cv, &format!("{lang} {key}"));
            above_the_buttons(&cv, &a, &format!("{lang} {key}"));
            // the card comes back by itself (a sleep, or one put in again): no longer "came out"
            if key == "s2_outGame" {
                c.says(&mut a, "slot2 mounting");
                c.says(&mut a, READY);
                let cv = draw(&mut a);
                assert!(says(&cv, a.texts.get("s2_backGame")) && !says(&cv, a.texts.get("s2_outGame")), "{lang}: {}", all(&cv));
                fits(&cv, &format!("{lang} s2_backGame"));
                above_the_buttons(&cv, &a, &format!("{lang} s2_backGame"));
            }
        }
    }
}

/// A launcher that opens after a game of card 2, with what lume-run left for it.
fn after_a_game(c: &Cards, word: &str) -> App<FakeSystem> {
    drop(c.after("en", &["slot2 mounting", READY]));
    fs::write(c.dir.join("run/link-notice"), format!("{word}\n")).unwrap();
    let mut a = c.app("en");
    c.says(&mut a, READY);
    a
}

/// A save that did not reach a card that answers: told once, by the game that was open or here.
#[test]
fn a_save_that_did_not_reach_the_card_is_said_once() {
    let c = Cards::new("doubt-save");
    let lost = |at: u32| format!("{READY}\nslot2-unsaved {at} io");
    let mut a = after_a_game(&c, "card2_closed");
    c.says(&mut a, &lost(100));
    assert!(shown(&mut a, "s2_doubtSave"), "{}", all(&draw(&mut a)));
    // the launcher opens again, after another game, with the same word still in the state
    let mut a = after_a_game(&c, "card2_closed");
    c.says(&mut a, &lost(100));
    assert!(!any_notice(&mut a), "{}", all(&draw(&mut a)));
    // told over the game, by lume-run
    fs::write(c.dir.join("run/card2-told"), "250 io\n").unwrap();
    c.says(&mut a, &lost(250));
    assert!(!any_notice(&mut a), "{}", all(&draw(&mut a)));
    c.says(&mut a, &lost(300));
    assert!(shown(&mut a, "s2_doubtSave"));
}

/// "Remove" pressed again while the card is checked: the refusal of the first is still in the state.
#[test]
fn a_lost_save_is_not_covered_by_the_answer_of_a_removal() {
    let c = Cards::new("doubt-eject");
    let refused = format!("{READY}\neject-card2 fail write");
    let mut a = c.panel("en", &refused);
    a.dismiss_notice();
    press(&mut a, Action::A);
    press(&mut a, Action::Down);
    press(&mut a, Action::A);
    c.says(&mut a, &format!("{refused}\nslot2-unsaved 100 io"));
    assert!(shown(&mut a, "s2_doubtSave"), "{}", all(&draw(&mut a)));
}

/// Step 12 of 6.8: only a card that failed takes the last save with it.
#[test]
fn the_last_save_is_said_to_be_lost_only_when_the_card_failed() {
    let c = Cards::new("lost-save");
    // a game that closed, well or badly, and a card that works
    let mut a = after_a_game(&c, "card2_closed");
    assert!(!any_notice(&mut a), "{}", all(&draw(&mut a)));
    // the first failure of the check is not the answer yet
    c.says(&mut a, &format!("{READY}\ncheck-card2 fail read"));
    assert!(!any_notice(&mut a));
    c.says(&mut a, "slot2 refused read");
    assert!(shown(&mut a, "s2_lostSave") && !shown(&mut a, "s2_bad"), "{}", all(&draw(&mut a)));
    // taken out by the player: nothing was lost
    let mut a = after_a_game(&c, "card2_closed");
    c.says(&mut a, "slot2 gone");
    assert!(shown(&mut a, "s2_out") && !shown(&mut a, "s2_lostSave"));
    // no game before it: a card that failed, and no save to speak of
    let mut a = c.after("en", &["slot2 mounting", READY, "slot2 refused read"]);
    assert!(shown(&mut a, "s2_bad") && !shown(&mut a, "s2_lostSave"));
    // what was pending could not be written: said at once, and again with the card refused
    let mut a = after_a_game(&c, "card2_not_saved");
    assert!(shown(&mut a, "s2_lostSave"));
    c.says(&mut a, "slot2 refused read");
    assert!(shown(&mut a, "s2_lostSave") && !shown(&mut a, "s2_bad"));
}

#[test]
fn the_panel_has_the_card_checked_and_shows_no_space_of_one_that_fails() {
    let c = Cards::new("panel-check");
    c.requests();
    let mut a = c.panel("en", READY);
    let free = "21.4 GB";
    assert!(says(&draw(&mut a), free), "{}", all(&draw(&mut a)));
    assert_eq!(c.requests().matches("check-card2").count(), 1);
    // out of the item and back, several times: one a minute
    for _ in 0..3 {
        press(&mut a, Action::Up);
        press(&mut a, Action::Down);
    }
    assert_eq!(c.requests().matches("check-card2").count(), 0);
    c.says(&mut a, &format!("{READY}\ncheck-card2 fail read"));
    a.dismiss_notice();
    assert!(!says(&draw(&mut a), free), "{}", all(&draw(&mut a)));
    c.says(&mut a, READY);
    assert!(says(&draw(&mut a), free), "it answered the second time");
    c.says(&mut a, "slot2 refused read");
    assert!(!says(&draw(&mut a), free) && shown(&mut a, "s2_rRead"));
    // an empty slot, or a card that is not in use: nothing is asked
    for slot in [ABSENT, "slot2 safe", "slot2 refused badfs"] {
        c.panel("en", slot);
        assert!(!c.requests().contains("check-card2"), "{slot}");
    }
    // opened with the first failure already there
    let mut a = c.panel("en", &format!("{READY}\ncheck-card2 fail read"));
    assert!(!says(&draw(&mut a), free));
}

#[test]
fn clearing_the_games_options_asks_and_leaves_saves_and_states_alone() {
    let c = Cards::new("clear");
    let nothing = lume_core::options::Layer { aspect: Some("4:3".into()), ..Default::default() };
    let snes = c.catalog.system("snes").unwrap();
    let kept: Vec<PathBuf> = ["storage", "storage2"]
        .iter()
        .flat_map(|card| ["saves/snes/Game X.srm", "states/snes/Game X.state1", "states/snes/Game X.state.auto"].map(|f| c.dir.join(card).join(f)))
        .collect();
    for f in &kept {
        fs::create_dir_all(f.parent().unwrap()).unwrap();
        fs::write(f, f.to_string_lossy().as_bytes()).unwrap();
    }
    let files = [c.dir.join("storage/system/lume/games/snes.toml"), c.dir.join("storage2/system/lume/games/snes.toml")];
    let write = || {
        for card in ["storage", "storage2"] {
            let o = lume_core::options::Options::new(c.dir.join(card).join("system/lume"));
            o.set_game(snes, "aarch64", "Game X.sfc", nothing.clone()).unwrap();
        }
        assert!(files.iter().all(|f| f.is_file()));
    };
    // Y on the grid: the console's options; "Clear" is their last line
    let open = |a: &mut App<FakeSystem>| {
        a.focus_game("snes", "Game Y.sfc").unwrap();
        press(a, Action::Y);
        press(a, Action::Up);
        press(a, Action::A);
    };
    for lang in LANGS {
        write();
        let mut a = c.after(lang, &[READY]);
        a.dismiss_notice();
        open(&mut a);
        let cv = draw(&mut a);
        let ask = a.texts.get("clear_ask2").replace("{a}", "1").replace("{b}", "1");
        assert!(says(&cv, &ask), "{lang}: {}", all(&cv));
        fits(&cv, lang);
        let y = |s: &str| cv.texts.iter().find(|t| t.0 == s).map(|t| t.1.y).unwrap_or_else(|| panic!("{lang} {s}: {}", all(&cv)));
        assert!(y(a.texts.get("clear_yes")) < y(a.texts.get("cancel")), "{lang}");
        // A at once is Cancel; B is too
        press(&mut a, Action::A);
        assert!(files.iter().all(|f| f.is_file()), "{lang}: Cancel had the focus");
        assert!(a.overlay_open(), "back on the console's options");
        press(&mut a, Action::A);
        press(&mut a, Action::B);
        assert!(files.iter().all(|f| f.is_file()), "{lang}");
        press(&mut a, Action::A);
        press(&mut a, Action::Up);
        press(&mut a, Action::A);
        assert!(files.iter().all(|f| !f.is_file()), "{lang}: cleared on both cards");
        assert!(!a.overlay_open() && shown(&mut a, "cleared"), "{lang}");
        for f in &kept {
            assert_eq!(fs::read(f).unwrap(), f.to_string_lossy().as_bytes(), "{f:?}");
        }

        // one card: its count alone
        write();
        let mut a = c.after(lang, &[ABSENT]);
        open(&mut a);
        let ask = a.texts.get("clear_ask").replace("{n}", &a.games_count(1));
        assert!(says(&draw(&mut a), &ask), "{lang}: {}", all(&draw(&mut a)));
        press(&mut a, Action::Up);
        press(&mut a, Action::A);
        assert!(!files[0].is_file() && files[1].is_file(), "{lang}: card 2 is not there");

        // card 2 leaves with the question open: it closes, nothing cleared
        write();
        let mut a = c.after(lang, &[READY]);
        open(&mut a);
        c.says(&mut a, "slot2 gone");
        press(&mut a, Action::Up);
        assert!(!draw(&mut a).has_text(a.texts.get("clear_yes")), "{lang}");
        assert!(files.iter().all(|f| f.is_file()), "{lang}");
    }
}

fn session() -> LinkState {
    let console = |model: &str| Console { name: format!("Lume {model}"), model: model.into(), build: "20261221-120000".into(), arch: String::new() };
    LinkState { me: 2, pid: 77, session: "5f3a".into(), members: vec![Member { n: 1, console: console("r36s") }, Member { n: 2, console: console("ga36") }], ..LinkState::new(Phase::Session) }
}

fn invited(title: &str) -> Ev {
    let offer = Offer { system: "snes".into(), core: "snes9x2005_plus_lume".into(), core_version: "1.36".into(), modes: vec![Mode { id: "pads".into(), max: 2 }], game: "unknown".into(), title: title.into(), no_game: false, bios: String::new(), options: String::new() };
    Ev::Link(Some(Box::new(LinkState { phase: Phase::Invite, play: Some(Play { invite: 7, from: 1, offer, start: None, auto: false }), ..session() })))
}

#[test]
fn an_invitation_says_that_the_copy_of_card_1_opens() {
    let c = Cards::new("invite");
    fs::create_dir_all(c.dir.join("info")).unwrap();
    fs::write(c.dir.join("info/snes9x2005_plus_lume_libretro.info"), "display_version = \"1.36\"\n").unwrap();
    for lang in LANGS {
        let text = |a: &App<FakeSystem>, name: &str| a.texts.get("link_inv_x").replace("{c}", "R36S").replace("{g}", name);
        for (title, name) in [("Game X", "Game X (SD1)"), ("Game Y", "Game Y"), ("Another", "Another")] {
            let mut a = c.after(lang, &[READY]);
            a.dismiss_notice();
            a.handle(Ev::Link(Some(Box::new(session()))));
            a.handle(invited(title));
            let cv = draw(&mut a);
            assert!(says(&cv, &text(&a, name)), "{lang} {title}: {}", all(&cv));
            fits(&cv, &format!("{lang} {title}"));
        }
        // card 2 arrives, then leaves, with the question on the screen
        let mut a = c.after(lang, &[ABSENT]);
        a.handle(Ev::Link(Some(Box::new(session()))));
        a.handle(invited("Game X"));
        assert!(says(&draw(&mut a), &text(&a, "Game X")) && !all(&draw(&mut a)).contains("SD1"), "{lang}");
        c.says(&mut a, READY);
        assert!(says(&draw(&mut a), &text(&a, "Game X (SD1)")), "{lang}: {}", all(&draw(&mut a)));
        c.says(&mut a, "slot2 gone");
        assert!(!all(&draw(&mut a)).contains("SD1"), "{lang}");
    }
}

/// The pictures to look at (LUME_SHOTS).
#[test]
#[cfg(feature = "sdl")]
fn the_pictures_to_look_at() {
    let Some(dir) = common::shots_dir() else { return };
    let c = Cards::new("shots");
    fs::create_dir_all(c.dir.join("info")).unwrap();
    fs::write(c.dir.join("info/snes9x2005_plus_lume_libretro.info"), "display_version = \"1.36\"\n").unwrap();
    let m = c.dir.join("storage/system/card");
    fs::create_dir_all(&m).unwrap();
    for (f, v) in [("last-trim", "150"), ("last-check", "150"), ("last-trim-result", "ok 1288490188")] {
        fs::write(m.join(f), format!("{v}\n")).unwrap();
    }
    for lang in LANGS {
        let grid = |a: &mut App<FakeSystem>| a.focus_game("snes", "Game Y.sfc").unwrap();
        let ready = format!("{READY}\nslot2-repair 2 1 {FOLDER}");
        let nocopy = format!("{READY}\nslot2-repair 2 1");
        let refused = format!("slot2 refused damaged\nslot2-repair unknown {FOLDER}");
        for (name, states) in [
            ("notice-in", vec![ABSENT, READY]),
            ("notice-checking", vec![ABSENT, "slot2 checking"]),
            ("notice-refused", vec![ABSENT, "slot2 refused badfs"]),
            ("notice-out", vec![READY, "slot2 gone"]),
            ("notice-safe", vec![READY, "slot2 safe"]),
            ("notice-repair", vec!["slot2 checking", ready.as_str()]),
            ("notice-repair-nocopy", vec!["slot2 checking", nocopy.as_str()]),
            ("notice-repair-refused", vec!["slot2 checking", refused.as_str()]),
        ] {
            // the grid first, so the notice is over it
            let _ = fs::remove_file(c.dir.join("run/card2-seen"));
            let mut a = c.app(lang);
            c.says(&mut a, states[0]);
            a.dismiss_notice();
            grid(&mut a);
            for s in &states[1..] {
                c.says(&mut a, s);
            }
            let mut eye = common::Eye::new(&dir);
            eye.shot(&mut a, &format!("{lang}-{name}"));
        }
        for (word, slot, name) in [("card2_not_saved", READY, "lost-save"), ("card2_out", READY, "back-game"), ("card2_out", "slot2 gone", "out-game"), ("card2_out", "slot2 refused read", "error-game"), ("card2_port", READY, "port"), ("card2_not_ready", "slot2 ejecting", "not-ready")] {
            let before = c.after(lang, &[READY]);
            before.settings.save(&c.dir.join("storage/system/lume/settings.toml")).unwrap();
            drop(before);
            c.state(slot);
            fs::write(c.dir.join("run/link-notice"), format!("{word}\n")).unwrap();
            let mut a = c.app(lang);
            c.says(&mut a, slot);
            grid(&mut a);
            let mut eye = common::Eye::new(&dir);
            eye.shot(&mut a, &format!("{lang}-notice-{name}"));
        }
        let mut a = c.after(lang, &[READY]);
        a.dismiss_notice();
        grid(&mut a);
        a.handle(Ev::Sleep(lume_core::sleep::Notice::Wait(7)));
        common::Eye::new(&dir).shot(&mut a, &format!("{lang}-notice-sleep-waits"));
        a.handle(Ev::Sleep(lume_core::sleep::Notice::Stay(8)));
        common::Eye::new(&dir).shot(&mut a, &format!("{lang}-notice-sleep-cancelled"));
        let failed = format!("{READY}\ncard2 fail game");
        for (keys, name) in PANELS.iter().map(|p| (p.0, p.0.replace("slot2 ", "").replace(' ', "-"))).chain([(ready.as_str(), "repair".to_string()), (refused.as_str(), "repair-refused".to_string()), (failed.as_str(), "install-refused".to_string())]) {
            let mut a = c.panel(lang, keys);
            a.dismiss_notice();
            let mut eye = common::Eye::new(&dir);
            eye.shot(&mut a, &format!("{lang}-panel-{name}"));
            if keys == READY {
                press(&mut a, Action::A);
                press(&mut a, Action::Down);
                eye.shot(&mut a, &format!("{lang}-panel-focus-remove"));
                press(&mut a, Action::Down);
                eye.shot(&mut a, &format!("{lang}-panel-focus-format"));
                press(&mut a, Action::A);
                eye.shot(&mut a, &format!("{lang}-format-question"));
                press(&mut a, Action::B);
                press(&mut a, Action::Down);
                eye.shot(&mut a, &format!("{lang}-panel-focus-install"));
                press(&mut a, Action::A);
                eye.shot(&mut a, &format!("{lang}-install-question"));
            }
        }
        for (keys, name) in [("slot2 ready\nformat-card2 ok 31900000000", "ok"), ("slot2 failed write\nformat-card2 fail write", "failed"), ("slot2 refused badfs", "blind")] {
            let mut a = c.panel(lang, keys);
            a.dismiss_notice();
            on_format(&mut a);
            let mut eye = common::Eye::new(&dir);
            eye.shot(&mut a, &format!("{lang}-format-{name}"));
            if name == "blind" {
                press(&mut a, Action::A);
                eye.shot(&mut a, &format!("{lang}-format-blind-question"));
            }
        }
        let mut a = c.panel(lang, READY);
        a.handle(Ev::LongTask(Some(("format2".into(), lume_core::progress::Progress::steps(2, 3, "ld_f2").with_title("ld_tformat2")))));
        common::Eye::new(&dir).shot(&mut a, &format!("{lang}-format-running"));
        let o = lume_core::options::Options::new(c.dir.join("storage/system/lume"));
        o.set_game(c.catalog.system("snes").unwrap(), "aarch64", "Game X.sfc", lume_core::options::Layer { aspect: Some("4:3".into()), ..Default::default() }).unwrap();
        for (keys, name) in [(READY, "clear-two-cards"), (ABSENT, "clear-one-card")] {
            let mut a = c.after(lang, &[keys]);
            a.dismiss_notice();
            grid(&mut a);
            press(&mut a, Action::Y);
            press(&mut a, Action::Up);
            press(&mut a, Action::A);
            let mut eye = common::Eye::new(&dir);
            eye.shot(&mut a, &format!("{lang}-{name}"));
        }
        let mut a = c.after(lang, &[READY]);
        a.dismiss_notice();
        grid(&mut a);
        a.handle(Ev::Link(Some(Box::new(session()))));
        a.handle(invited("Game X"));
        let mut eye = common::Eye::new(&dir);
        eye.shot(&mut a, &format!("{lang}-invitation"));
    }
}

/// emulator-code-tuning 8.8: the board of an arcade game of card 2 is read from the archive there.
#[test]
fn an_arcade_board_on_card_2_opens_in_the_core_that_runs_it_well() {
    for (label, missing, core) in [("whole", 0, "mame2003_plus_pgo_lume"), ("other", 1, "fbalpha2012_lume")] {
        let c = Cards::new(&format!("board-{label}"));
        let (name, crcs) = common::board_game(&c.dir);
        let roms = c.dir.join("storage2/roms/arcade");
        fs::create_dir_all(&roms).unwrap();
        fs::write(roms.join(format!("{name}.zip")), lume_core::zipnames::fake_crcs(&crcs[missing..])).unwrap();
        let mut a = c.after("en", &["slot2 ready"]);
        a.focus_game("arcade", &format!("{name}.zip")).unwrap();
        press(&mut a, Action::A);
        press(&mut a, Action::A); // Start game
        let file = fs::read_to_string(c.dir.join("run/launch")).unwrap();
        assert!(file.lines().any(|l| l == format!("core={core}")), "{label}: {file}");
        assert!(file.contains("storage2/roms/arcade"), "{file}");
    }
}
