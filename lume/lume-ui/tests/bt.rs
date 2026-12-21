//! The Bluetooth panel of the Settings (launcher-adjustments 7.3) driven with fake backends:
//! `lume_core::bluetooth::Fake` (the prototype's simulation, a job one step per read) for the
//! flows, and `Script` below (a backend frozen in one state) for the states of the ruler
//! table of 2026-12-01 in `docs/lume-launcher/design-das-telas.md`.

use std::collections::BTreeMap;
use std::fs;
use std::path::{Path, PathBuf};
use std::sync::{Arc, Mutex};
use std::time::{Duration, Instant};

use lume_core::bluetooth::{Bluetooth, BtError, Device, Fake, Job, JobState, JobWhat, Kind, Reconnect, ReconnectState, Status};
use lume_core::catalog::Catalog;
use lume_core::runner::Runner;
use lume_ui::app::bt::{Key, Phase, RowState, Search, Sheet};
use lume_ui::app::{App, DockItem, Ev, Paths, SetRow};
use lume_ui::canvas::{FakeCanvas, Rect};
use lume_ui::input::Action;
use lume_ui::system::FakeSystem;

fn repo() -> PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR")).join("../..")
}

struct Card {
    root: PathBuf,
    catalog: Catalog,
    runners: BTreeMap<String, Runner>,
    /// removes `root` when the card goes out of scope
    _guard: lume_core::testdir::TestDir,
}

fn card(name: &str) -> Card {
    let guard = lume_core::testdir::TestDir::new(&format!("lume-ui-bt-{name}"));
    let root = guard.to_path_buf();
    let roms = root.join("storage/roms");
    fs::create_dir_all(roms.join("nes")).unwrap();
    fs::write(roms.join("nes/Game.nes"), "x").unwrap();
    let catalog = Catalog::load(&repo().join("aports/lume-games/files/usr/share/lume/systems.json")).unwrap();
    let ctx = lume_index::Ctx { storage: root.join("storage"), catalog: catalog.clone(), tile: lume_index::DEFAULT_TILE };
    for (_, r) in lume_index::update_all(&ctx, &[], false, |_, _, _| {}) {
        r.unwrap();
    }
    let (runners, _) = lume_core::runner::load(&[repo().join("aports/lume-games/files/usr/share/lume/runners.d")], false);
    Card { root, catalog, runners, _guard: guard }
}

/// The launcher with Bluetooth present, in `lang`, on `backend`.
fn app(c: &Card, lang: &str, backend: Arc<dyn Bluetooth>) -> App<FakeSystem> {
    let p = Paths {
        storage: c.root.join("storage"),
        share: repo().join("aports/lume-launcher-data/files/usr/share/lume"),
        cores: "/usr/lib/libretro".into(),
        runtime: c.root.join("run"),
        ra_cfg: c.root.join("home/.config/retroarch/retroarch.cfg"),
    };
    fs::create_dir_all(&p.runtime).unwrap();
    let mut a = App::new(p, c.catalog.clone(), c.runners.clone(), "aarch64", FakeSystem { bluetooth: true, batt: Some((82, false)), ..Default::default() });
    a.settings.language = lang.into();
    a.texts = lume_ui::i18n::Texts::load(&repo().join("aports/lume-launcher-data/files/usr/share/lume/i18n"), lang);
    a.set_bluetooth(backend, Duration::from_millis(2));
    a
}

fn press(a: &mut App<FakeSystem>, act: Action) {
    a.handle(Ev::Input(act, false));
}

/// Ticks until `until` holds (5 s at most).
fn pump(a: &mut App<FakeSystem>, until: impl Fn(&App<FakeSystem>) -> bool) -> bool {
    let end = Instant::now() + Duration::from_secs(5);
    while Instant::now() < end {
        a.handle(Ev::Tick);
        if until(a) {
            return true;
        }
        std::thread::sleep(Duration::from_millis(2));
    }
    false
}

/// Ticks until no answer is awaited.
fn settle(a: &mut App<FakeSystem>) {
    assert!(pump(a, |a| !a.bt_busy()), "Bluetooth still busy");
}

/// The Settings, with the Bluetooth item focused: the second one with a Wi-Fi adapter, the
/// first without (the Wi-Fi item only shows with its adapter since 6.5).
fn open_settings(a: &mut App<FakeSystem>) {
    a.dock_focus = a.dock.iter().position(|d| *d == DockItem::Settings).unwrap();
    press(a, Action::A);
    if a.set_rows()[a.settings_focus] != SetRow::Bluetooth {
        press(a, Action::Down);
    }
    assert_eq!(a.set_rows()[a.settings_focus], SetRow::Bluetooth);
}

fn open_panel(a: &mut App<FakeSystem>) {
    open_settings(a);
    press(a, Action::A);
    assert!(a.bt_panel().is_some() && a.panel_focus.is_some());
}

fn panel(a: &App<FakeSystem>) -> &lume_ui::app::bt::Panel {
    a.bt_panel().expect("the panel is open")
}

fn focus_on(a: &mut App<FakeSystem>, key: Key) {
    for _ in 0..30 {
        if panel(a).focus == key {
            return;
        }
        press(a, Action::Down);
    }
    panic!("{key:?} not in {:?}", panel(a).keys());
}

fn draw(a: &mut App<FakeSystem>) -> FakeCanvas {
    let mut cv = FakeCanvas::new(640, 480);
    a.draw(&mut cv);
    cv
}

fn at(cv: &FakeCanvas, s: &str) -> Rect {
    cv.texts.iter().find(|(t, _)| t == s).map(|(_, r)| *r).unwrap_or_else(|| panic!("no text {s:?} in {:?}", cv.texts.iter().map(|t| &t.0).collect::<Vec<_>>()))
}

/// A text that may be broken into lines: its first line is drawn.
fn has_start(cv: &FakeCanvas, s: &str) -> bool {
    cv.texts.iter().any(|(t, _)| !t.is_empty() && s.starts_with(t.as_str()) && s.split_whitespace().next() == t.split_whitespace().next())
}

/// The first `sel_bg` pill (wider than an icon: in the lume theme the accent is `sel_bg`).
fn pill_in(a: &App<FakeSystem>, cv: &FakeCanvas, min_x: i32, last: bool) -> Rect {
    let sel = a.theme.color("sel_bg");
    let mut it = cv.fills.iter().filter(|(r, col)| *col == sel && r.x > min_x && r.w > 100 && r.h > 20 && r.y < 440).map(|(r, _)| *r);
    if last {
        it.next_back().expect("pill")
    } else {
        it.next().expect("pill")
    }
}

fn dev(mac: &str, kind: Kind, name: &str, connected: bool) -> Device {
    Device { mac: mac.into(), kind, name: name.into(), connected }
}

const HS1: &str = "11:11:11:11:11:01";
const HS2: &str = "11:11:11:11:11:02";
const PAD1: &str = "22:22:22:22:22:01";
const PAD2: &str = "22:22:22:22:22:02";

// ---- a backend frozen in one state ---------------------------------------------------------------

#[derive(Default)]
struct ScriptState {
    on: bool,
    paired: Vec<Device>,
    /// the job each verb starts (kept as is: a frozen state)
    scan: Option<Job>,
    pair_first: Option<Job>,
    pair: Option<Job>,
    job: Option<Job>,
    reconnect: Option<Reconnect>,
    refuse_scan: bool,
    next: u64,
    calls: Vec<String>,
}

struct Script(Mutex<ScriptState>);

impl Script {
    fn new(f: impl FnOnce(&mut ScriptState)) -> Arc<Script> {
        let mut s = ScriptState { on: true, ..Default::default() };
        f(&mut s);
        Arc::new(Script(Mutex::new(s)))
    }

    fn count(&self, call: &str) -> usize {
        self.0.lock().unwrap().calls.iter().filter(|c| *c == call).count()
    }

    fn start(&self, call: &str, t: Option<Job>) -> lume_core::bluetooth::Result<u64> {
        let mut s = self.0.lock().unwrap();
        s.calls.push(call.into());
        s.next += 1;
        let mut j = t.unwrap_or_else(|| job(JobWhat::Scan, JobState::Searching, Some(15), None, vec![]));
        j.id = Some(s.next);
        s.job = Some(j);
        Ok(s.next)
    }

    fn log(&self, call: &str) {
        self.0.lock().unwrap().calls.push(call.into());
    }
}

fn job(what: JobWhat, state: JobState, left: Option<u32>, device: Option<Device>, found: Vec<Device>) -> Job {
    Job { id: None, what: Some(what), state, left, device, found }
}

impl Bluetooth for Script {
    fn status(&self) -> lume_core::bluetooth::Result<Status> {
        let s = self.0.lock().unwrap();
        Ok(Status { on: s.on, adapter: Some("00:1A:7D:DA:71:13".into()), last_headset: None })
    }
    fn set_on(&self, on: bool) -> lume_core::bluetooth::Result<()> {
        let mut s = self.0.lock().unwrap();
        s.calls.push(if on { "on" } else { "off" }.into());
        s.on = on;
        Ok(())
    }
    fn paired(&self) -> lume_core::bluetooth::Result<Vec<Device>> {
        Ok(self.0.lock().unwrap().paired.clone())
    }
    fn scan(&self) -> lume_core::bluetooth::Result<u64> {
        if self.0.lock().unwrap().refuse_scan {
            self.log("scan");
            return Err(BtError::Refused("busy".into()));
        }
        let t = self.0.lock().unwrap().scan.clone();
        self.start("scan", t)
    }
    fn pair_first(&self, _kind: Kind) -> lume_core::bluetooth::Result<u64> {
        let t = self.0.lock().unwrap().pair_first.clone();
        self.start("pair-first", t)
    }
    fn pair(&self, _mac: &str) -> lume_core::bluetooth::Result<u64> {
        let t = self.0.lock().unwrap().pair.clone();
        self.start("pair", t)
    }
    fn job(&self) -> lume_core::bluetooth::Result<Option<Job>> {
        Ok(self.0.lock().unwrap().job.clone())
    }
    fn cancel(&self) -> lume_core::bluetooth::Result<()> {
        let mut s = self.0.lock().unwrap();
        s.calls.push("cancel".into());
        if let Some(j) = s.job.as_mut() {
            if !j.state.finished() {
                j.state = JobState::Cancelled;
            }
        }
        Ok(())
    }
    fn connect(&self, _mac: &str) -> lume_core::bluetooth::Result<()> {
        self.log("connect");
        Ok(())
    }
    fn disconnect(&self, _mac: &str) -> lume_core::bluetooth::Result<()> {
        self.log("disconnect");
        Ok(())
    }
    fn forget(&self, _mac: &str) -> lume_core::bluetooth::Result<()> {
        self.log("forget");
        Ok(())
    }
    fn forget_all(&self) -> lume_core::bluetooth::Result<()> {
        self.log("forget-all");
        Ok(())
    }
    fn reconnect(&self) -> lume_core::bluetooth::Result<()> {
        self.log("reconnect");
        Ok(())
    }
    fn reconnect_status(&self) -> lume_core::bluetooth::Result<Option<Reconnect>> {
        Ok(self.0.lock().unwrap().reconnect.clone())
    }
}

/// A helper that answers nothing for `delay`, then says "on" (a late answer).
struct Slow(Duration);

impl Bluetooth for Slow {
    fn status(&self) -> lume_core::bluetooth::Result<Status> {
        std::thread::sleep(self.0);
        Ok(Status { on: true, adapter: None, last_headset: None })
    }
    fn set_on(&self, _: bool) -> lume_core::bluetooth::Result<()> {
        std::thread::sleep(self.0);
        Ok(())
    }
    fn paired(&self) -> lume_core::bluetooth::Result<Vec<Device>> {
        Ok(Vec::new())
    }
    fn scan(&self) -> lume_core::bluetooth::Result<u64> {
        Err(BtError::Timeout)
    }
    fn pair_first(&self, _: Kind) -> lume_core::bluetooth::Result<u64> {
        Err(BtError::Timeout)
    }
    fn pair(&self, _: &str) -> lume_core::bluetooth::Result<u64> {
        Err(BtError::Timeout)
    }
    fn job(&self) -> lume_core::bluetooth::Result<Option<Job>> {
        Ok(None)
    }
    fn cancel(&self) -> lume_core::bluetooth::Result<()> {
        Ok(())
    }
    fn connect(&self, _: &str) -> lume_core::bluetooth::Result<()> {
        Ok(())
    }
    fn disconnect(&self, _: &str) -> lume_core::bluetooth::Result<()> {
        Ok(())
    }
    fn forget(&self, _: &str) -> lume_core::bluetooth::Result<()> {
        Ok(())
    }
    fn forget_all(&self) -> lume_core::bluetooth::Result<()> {
        Ok(())
    }
    fn reconnect(&self) -> lume_core::bluetooth::Result<()> {
        Ok(())
    }
    fn reconnect_status(&self) -> lume_core::bluetooth::Result<Option<Reconnect>> {
        Ok(None)
    }
}

/// The prototype's devices for the frozen states.
fn proto_paired() -> Vec<Device> {
    vec![dev(HS1, Kind::Headset, "Fone sem fio", true), dev(PAD1, Kind::Controller, "Controle", false)]
}

fn proto_found() -> Vec<Device> {
    vec![
        dev(PAD2, Kind::Controller, "Controle sem fio", false),
        dev(HS2, Kind::Headset, "Fone esportivo", false),
        dev("33:33:33:33:33:01", Kind::Other, "Teclado", false),
        dev("11:11:11:11:11:03", Kind::Headset, "Caixa de som", false),
    ]
}

// ---- flows with the prototype's simulation ------------------------------------------------------------

#[test]
fn the_item_previews_and_the_panel_starts_the_search_by_itself() {
    // states `bt` and `bt-autoscan`, then `bt-found`
    let c = card("preview");
    let fake = Arc::new(Fake::prototype());
    let mut a = app(&c, "en", fake.clone());
    open_settings(&mut a);
    settle(&mut a);
    let cv = draw(&mut a);
    // the preview: on, who is connected, how to open; nothing asked of bluetoothctl
    assert!(cv.has_text("On") && cv.has_text("Fone sem fio") && cv.has_text("A to open"), "{:?}", cv.texts);
    assert!(cv.has_text("Open"), "the list's footer: A Open");
    // A opens the panel and the search starts by itself (the focus stays on the switch)
    press(&mut a, Action::A);
    settle(&mut a);
    let p = panel(&a);
    assert_eq!(p.focus, Key::Power);
    assert_eq!(p.search, Search::Done);
    // headphones first, then controllers, then the rest
    let kinds: Vec<Kind> = p.found.iter().map(|d| d.kind).collect();
    assert_eq!(kinds, [Kind::Headset, Kind::Controller, Kind::Other]);
    assert_eq!(fake.0.lock().unwrap().calls.iter().filter(|c| *c == "scan").count(), 1);
    let cv = draw(&mut a);
    for t in ["PAIRED", "FOUND", "Pair headphones", "Pair controller", "Search for devices", "Fone esportivo"] {
        assert!(cv.has_text(t), "{t}");
    }
    assert_eq!(panel(&a).keys().last(), Some(&Key::ForgetAll), "the last row (under the fold here)");
    // the footer by the focus, B left of A
    assert!(at(&cv, "Back").x < at(&cv, "Select").x && cv.has_text("Navigate"));
}

#[test]
fn the_found_list_is_headphones_then_controllers_then_the_rest_in_the_order_found() {
    let c = card("order");
    let s = Script::new(|s| {
        s.paired = proto_paired();
        s.scan = Some(job(JobWhat::Scan, JobState::Done, None, None, proto_found()));
    });
    let mut a = app(&c, "en", s);
    open_panel(&mut a);
    settle(&mut a);
    let names: Vec<&str> = panel(&a).found.iter().map(|d| d.name.as_str()).collect();
    assert_eq!(names, ["Fone esportivo", "Caixa de som", "Controle sem fio", "Teclado"]);
}

#[test]
fn pair_headphones_pairs_the_first_headset_and_ignores_the_controller() {
    // `bt-pair-phones` -> `bt-pair-pairing` -> paired, focused, with the toast
    let c = card("pairfirst");
    let fake = Arc::new(Fake::prototype());
    let mut a = app(&c, "en", fake.clone());
    open_panel(&mut a);
    settle(&mut a);
    focus_on(&mut a, Key::Pair(Kind::Headset));
    press(&mut a, Action::A);
    assert!(matches!(panel(&a).sheet, Some(Sheet::Pair { kind: Kind::Headset, .. })));
    // during the search the only option is Cancel, with the focus
    let cv = draw(&mut a);
    assert!(cv.has_text("Cancel") && !cv.has_text("Try again") && has_start(&cv, "Put the headphones in pairing mode."));
    settle(&mut a);
    let p = panel(&a);
    assert_eq!(p.sheet, None);
    assert_eq!(p.focus, Key::Paired(HS2.into()));
    let new = p.paired.iter().find(|d| d.mac == HS2).expect("in Paired");
    assert!(new.connected);
    // one headset at a time: the other one is no longer connected
    assert!(!p.paired.iter().find(|d| d.mac == HS1).unwrap().connected);
    assert!(!p.paired.iter().any(|d| d.mac == PAD2), "the controller in pairing mode was ignored");
    let cv = draw(&mut a);
    assert!(cv.has_text("Connected to Fone esportivo"));
    assert!(has_start(&cv, "When connected, sound goes to the headphones."), "the note follows the focus");
}

#[test]
fn a_controller_paired_here_is_announced_as_the_next_player() {
    // `bt-pad`: the controller connected, its note and the short notice, one line in pt
    let c = card("pad");
    let fake = Arc::new(Fake::prototype());
    let mut a = app(&c, "pt", fake);
    open_panel(&mut a);
    settle(&mut a);
    focus_on(&mut a, Key::Pair(Kind::Controller));
    press(&mut a, Action::A);
    settle(&mut a);
    assert_eq!(panel(&a).focus, Key::Paired(PAD2.into()));
    let cv = draw(&mut a);
    assert!(has_start(&cv, "Um controle conectado vira o próximo jogador."));
    let toast = at(&cv, "Controle: próximo jogador");
    assert!(!cv.clipped.contains(&"Controle: próximo jogador".to_string()), "the notice is one line");
    // centered at the bottom, as every notice
    assert!((toast.x + toast.w / 2 - 320).abs() <= 2 && toast.y > 380, "{toast:?}");
}

#[test]
fn nothing_found_offers_try_again_with_the_focus_and_cancel_below() {
    // `bt-pair-fail-pad`
    let c = card("pairfail");
    let fake = Arc::new(Fake::prototype());
    fake.0.lock().unwrap().devices.retain(|d| d.kind != Kind::Controller || d.paired);
    let mut a = app(&c, "en", fake.clone());
    open_panel(&mut a);
    settle(&mut a);
    focus_on(&mut a, Key::Pair(Kind::Controller));
    press(&mut a, Action::A);
    settle(&mut a);
    assert_eq!(panel(&a).sheet, Some(Sheet::Pair { kind: Kind::Controller, phase: Phase::Nothing, focus: 0 }));
    let cv = draw(&mut a);
    let msg = "Nothing found. Put it in pairing mode and try again.";
    let first = cv.texts.iter().position(|(t, _)| msg.starts_with(t.as_str()) && !t.is_empty()).expect("the message");
    assert_eq!(cv.text_colors[first], a.theme.color("warn"));
    let (retry, cancel) = (at(&cv, "Try again"), at(&cv, "Cancel"));
    assert!(retry.y < cancel.y, "Try again on top");
    let pill = pill_in(&a, &cv, 80, true);
    assert!(pill.y <= retry.y && pill.bottom() >= retry.bottom(), "the focus on Try again: {pill:?}");
    // only ▲▼ move; A on Try again starts the 15 s again
    press(&mut a, Action::Down);
    assert!(matches!(panel(&a).sheet, Some(Sheet::Pair { focus: 1, .. })));
    press(&mut a, Action::Up);
    let before = fake.0.lock().unwrap().calls.iter().filter(|c| *c == "pair-first").count();
    press(&mut a, Action::A);
    assert!(matches!(panel(&a).sheet, Some(Sheet::Pair { phase: Phase::Search(15), .. })));
    assert!(pump(&mut a, |_| fake.0.lock().unwrap().calls.iter().filter(|c| *c == "pair-first").count() == before + 1));
    settle(&mut a);
    // Cancel (A on the second option) closes the sheet
    press(&mut a, Action::Down);
    press(&mut a, Action::A);
    assert_eq!(panel(&a).sheet, None);
}

#[test]
fn b_closes_the_pair_sheet_and_cancelling_while_pairing_undoes_it() {
    let c = card("pairb");
    let s = Script::new(|s| {
        s.paired = proto_paired();
        s.refuse_scan = true;
        s.pair_first = Some(job(JobWhat::PairFirst(Kind::Headset), JobState::Pairing, None, Some(dev(HS2, Kind::Headset, "Fone esportivo", false)), vec![]));
    });
    let mut a = app(&c, "pt", s.clone());
    open_panel(&mut a);
    assert!(pump(&mut a, |a| a.bt_panel().is_some_and(|p| p.status.is_some())));
    focus_on(&mut a, Key::Pair(Kind::Headset));
    press(&mut a, Action::A);
    assert!(pump(&mut a, |a| matches!(&panel(a).sheet, Some(Sheet::Pair { phase: Phase::Pairing(n), .. }) if n == "Fone esportivo")));
    // `bt-pair-pairing`: the name and "Pareando…" in place of the countdown
    let cv = draw(&mut a);
    assert!(cv.has_text("Fone esportivo") && cv.has_text("Pareando…") && !cv.has_text("Tentar de novo"));
    press(&mut a, Action::B);
    assert_eq!(panel(&a).sheet, None);
    // the helper is asked to stop: it undoes the half-done pairing
    assert!(pump(&mut a, |_| s.count("cancel") == 1));
}

#[test]
fn a_paired_device_sheet_connects_disconnects_and_forgets_after_asking() {
    // `bt-actions`, `bt-forget`
    let c = card("actions");
    let fake = Arc::new(Fake::prototype());
    let mut a = app(&c, "en", fake.clone());
    open_panel(&mut a);
    settle(&mut a);
    focus_on(&mut a, Key::Paired(HS1.into()));
    press(&mut a, Action::A);
    assert_eq!(panel(&a).sheet, Some(Sheet::Device { mac: HS1.into(), focus: 0, confirm: false }));
    let cv = draw(&mut a);
    assert!(cv.has_text("Headphones · Connected") && cv.has_text("Disconnect") && cv.has_text("Forget"));
    // Forget asks: Forget on top, Cancel below with the focus; Cancel and B go back to the sheet
    press(&mut a, Action::Down);
    press(&mut a, Action::A);
    assert_eq!(panel(&a).sheet, Some(Sheet::Device { mac: HS1.into(), focus: 1, confirm: true }));
    let cv = draw(&mut a);
    let (forget, cancel) = (at(&cv, "Forget"), at(&cv, "Cancel"));
    assert!(forget.y < cancel.y && cv.has_text("Forget: Fone sem fio"));
    let pill = pill_in(&a, &cv, 80, true);
    assert!(pill.y <= cancel.y && pill.bottom() >= cancel.bottom(), "Cancel focused");
    // ◀▶ change nothing in a confirmation
    press(&mut a, Action::Left);
    press(&mut a, Action::Right);
    assert_eq!(panel(&a).sheet, Some(Sheet::Device { mac: HS1.into(), focus: 1, confirm: true }));
    press(&mut a, Action::B);
    assert_eq!(panel(&a).sheet, Some(Sheet::Device { mac: HS1.into(), focus: 1, confirm: false }));
    press(&mut a, Action::Up);
    // Disconnect
    press(&mut a, Action::A);
    assert_eq!(panel(&a).sheet, None);
    settle(&mut a);
    assert!(draw(&mut a).has_text("Disconnected from Fone sem fio"));
    assert!(!fake.0.lock().unwrap().devices[0].connected);
    // Forget, confirmed
    press(&mut a, Action::A);
    press(&mut a, Action::Down);
    press(&mut a, Action::A);
    press(&mut a, Action::Up);
    press(&mut a, Action::A);
    settle(&mut a);
    assert!(!panel(&a).paired.iter().any(|d| d.mac == HS1));
    assert!(draw(&mut a).has_text("Device forgotten"));
    // the focus went to the row now in its place (the controller)
    assert_eq!(panel(&a).focus, Key::Paired(PAD1.into()));
    // a controller that is switched off: Connect fails without a notice, the row goes back
    press(&mut a, Action::A);
    assert!(draw(&mut a).has_text("Connect"));
    press(&mut a, Action::A);
    assert_eq!(panel(&a).rows.get(PAD1), Some(&RowState::Connecting));
    settle(&mut a);
    assert_eq!(panel(&a).rows.get(PAD1), None);
    assert!(fake.0.lock().unwrap().calls.contains(&"connect".to_string()));
}

#[test]
fn forget_all_asks_with_cancel_focused_then_the_focus_goes_to_pair_headphones() {
    // `bt-forget-all`
    let c = card("forgetall");
    let fake = Arc::new(Fake::prototype());
    let mut a = app(&c, "pt", fake.clone());
    open_panel(&mut a);
    settle(&mut a);
    // ▲ on the switch wraps to "Esquecer todos os aparelhos", the last row
    press(&mut a, Action::Up);
    assert_eq!(panel(&a).focus, Key::ForgetAll);
    press(&mut a, Action::A);
    assert_eq!(panel(&a).sheet, Some(Sheet::ForgetAll { focus: 1 }));
    let cv = draw(&mut a);
    let (yes, cancel) = (at(&cv, "Esquecer todos"), at(&cv, "Cancelar"));
    assert!(yes.y < cancel.y);
    assert!(cv.texts.iter().any(|(t, _)| t.starts_with("Apaga os 2 pareamentos")), "{:?}", cv.texts);
    // A on Cancel and B go back to the panel, nothing forgotten
    press(&mut a, Action::A);
    assert_eq!(panel(&a).sheet, None);
    press(&mut a, Action::A);
    press(&mut a, Action::B);
    assert_eq!(panel(&a).sheet, None);
    assert!(!fake.0.lock().unwrap().calls.contains(&"forget-all".to_string()));
    press(&mut a, Action::A);
    press(&mut a, Action::Up);
    press(&mut a, Action::A);
    settle(&mut a);
    let p = panel(&a);
    assert!(p.paired.is_empty() && !p.keys().contains(&Key::ForgetAll));
    assert_eq!(p.focus, Key::Pair(Kind::Headset));
    assert!(draw(&mut a).has_text("Todos os aparelhos esquecidos"));
}

#[test]
fn turning_off_hides_the_lists_and_turning_on_reconnects_and_searches() {
    // `bt-off`, then on again
    let c = card("power");
    let fake = Arc::new(Fake::prototype());
    let mut a = app(&c, "en", fake.clone());
    open_panel(&mut a);
    settle(&mut a);
    press(&mut a, Action::A);
    // at once: only the switch and the note, no question
    assert_eq!(panel(&a).keys(), [Key::Power]);
    settle(&mut a);
    let cv = draw(&mut a);
    assert!(cv.has_text("Off") && has_start(&cv, "Turn Bluetooth on to see and pair devices.") && !cv.has_text("PAIRED"), "{:?}", cv.texts);
    assert!(fake.0.lock().unwrap().devices.iter().all(|d| !d.connected));
    let scans = fake.0.lock().unwrap().calls.iter().filter(|c| *c == "scan").count();
    press(&mut a, Action::A);
    settle(&mut a);
    let calls = fake.0.lock().unwrap().calls.clone();
    assert!(calls.contains(&"on".to_string()) && calls.contains(&"reconnect-status".to_string()));
    assert_eq!(calls.iter().filter(|c| *c == "scan").count(), scans + 1, "turning on also starts the search");
    // the last headset came back by itself (the helper's reconnection)
    assert!(panel(&a).paired.iter().find(|d| d.mac == HS1).unwrap().connected);
    assert!(has_start(&draw(&mut a), "When on, it reconnects the last headphones and the controllers."));
}

#[test]
fn reconnecting_rows_show_their_state_and_their_note() {
    // `bt-reconnect`: both paired devices reconnecting, the search already running
    let c = card("reconnect");
    let s = Script::new(|s| {
        s.paired = vec![dev(HS1, Kind::Headset, "Fone sem fio", false), dev(PAD1, Kind::Controller, "Controle", false)];
        s.scan = Some(job(JobWhat::Scan, JobState::Searching, Some(14), None, vec![]));
        s.reconnect = Some(Reconnect { devices: vec![(HS1.into(), Kind::Headset, ReconnectState::Reconnecting), (PAD1.into(), Kind::Controller, ReconnectState::Reconnecting)], done: false });
    });
    let mut a = app(&c, "pt", s.clone());
    open_panel(&mut a);
    assert!(pump(&mut a, |a| panel(a).reconnecting.len() == 2 && panel(a).search == Search::Running(14)));
    focus_on(&mut a, Key::Paired(HS1.into()));
    let cv = draw(&mut a);
    assert_eq!(cv.texts.iter().filter(|(t, _)| t == "Reconectando…").count(), 2);
    assert!(cv.has_text("Aguardando aparelhos…") && cv.has_text("14 s"));
    assert!(cv.texts.iter().any(|(t, _)| t.starts_with("Reconectando sozinho.")), "the reconnection's note");
    // A on a reconnecting row waits for it
    press(&mut a, Action::A);
    assert_eq!(panel(&a).sheet, None);
    // the headset came back: the rows end, and it is announced
    {
        let mut st = s.0.lock().unwrap();
        st.paired[0].connected = true;
        st.reconnect = Some(Reconnect { devices: vec![(HS1.into(), Kind::Headset, ReconnectState::Connected), (PAD1.into(), Kind::Controller, ReconnectState::Failed)], done: true });
    }
    assert!(pump(&mut a, |a| panel(a).reconnecting.is_empty() && panel(a).paired[0].connected));
    assert!(draw(&mut a).has_text("Conectado a Fone sem fio"));
    press(&mut a, Action::B);
}

#[test]
fn b_leaves_the_panel_and_stops_the_search_a_on_the_search_stops_and_restarts_it() {
    let c = card("leave");
    let s = Script::new(|s| {
        s.paired = proto_paired();
        s.scan = Some(job(JobWhat::Scan, JobState::Searching, Some(9), None, proto_found()[..3].to_vec()));
    });
    let mut a = app(&c, "en", s.clone());
    open_panel(&mut a);
    assert!(pump(&mut a, |a| panel(a).search == Search::Running(9) && panel(a).found.len() == 3));
    // `bt-scan`: "Searching…", "9 s", and the bar at 6 / 15
    focus_on(&mut a, Key::Scan);
    let cv = draw(&mut a);
    assert!(cv.has_text("Searching…") && cv.has_text("9 s") && has_start(&cv, "A to stop the search."));
    press(&mut a, Action::A);
    assert_eq!(panel(&a).search, Search::Done);
    assert!(pump(&mut a, |_| s.count("cancel") == 1));
    // the found list stays; A again starts a new search
    assert_eq!(panel(&a).found.len(), 3);
    press(&mut a, Action::A);
    assert!(pump(&mut a, |a| s.count("scan") == 2 && panel(a).search == Search::Running(9)));
    // B: back to the item of the list, the search stopped, the preview read again
    press(&mut a, Action::B);
    assert!(a.bt_panel().is_none() && a.panel_focus.is_none());
    assert!(pump(&mut a, |_| s.count("cancel") == 2));
    assert_eq!(a.set_rows()[a.settings_focus], SetRow::Bluetooth);
    // leaving the item closes nothing more and asks nothing more
    press(&mut a, Action::Down);
    settle(&mut a);
    assert_eq!(s.count("cancel"), 2);
}

#[test]
fn choosing_a_found_device_stops_the_search_and_pairs_it() {
    // `bt-pairing`, then `bt-failed`
    let c = card("found");
    let s = Script::new(|s| {
        s.paired = proto_paired();
        s.scan = Some(job(JobWhat::Scan, JobState::Searching, Some(9), None, proto_found()));
        s.pair = Some(job(JobWhat::Pair, JobState::Pairing, None, Some(dev(HS2, Kind::Headset, "Fone esportivo", false)), vec![]));
    });
    let mut a = app(&c, "pt", s.clone());
    open_panel(&mut a);
    assert!(pump(&mut a, |a| panel(a).found.len() == 4));
    focus_on(&mut a, Key::Found(HS2.into()));
    press(&mut a, Action::A);
    assert_eq!(panel(&a).search, Search::Done, "the search stops: BlueZ pairs better without it");
    assert!(pump(&mut a, |_| s.count("pair") == 1));
    assert_eq!(panel(&a).rows.get(HS2), Some(&RowState::Pairing));
    assert!(draw(&mut a).has_text("Pareando…"));
    // it failed: "Falhou" in `warn` out of the focus, the note, the notice
    s.0.lock().unwrap().job.as_mut().unwrap().state = JobState::Failed("pair".into());
    assert!(pump(&mut a, |a| panel(a).rows.get(HS2) == Some(&RowState::Failed)));
    let cv = draw(&mut a);
    assert!(cv.has_text("Não foi possível parear"));
    assert!(cv.texts.iter().any(|(t, _)| t.starts_with("Não pareou.")), "the failure's note");
    press(&mut a, Action::Down);
    let cv = draw(&mut a);
    assert_eq!(cv.text_color("Falhou"), Some(a.theme.color("warn")));
    // A tries again
    press(&mut a, Action::Up);
    press(&mut a, Action::A);
    assert!(pump(&mut a, |_| s.count("pair") == 2));
    press(&mut a, Action::B);
}

#[test]
fn the_focus_wraps_and_follows_the_device() {
    let c = card("wrap");
    let fake = Arc::new(Fake::prototype());
    let mut a = app(&c, "en", fake);
    open_panel(&mut a);
    settle(&mut a);
    let keys = panel(&a).keys();
    assert_eq!(&keys[..3], [Key::Power, Key::Pair(Kind::Headset), Key::Pair(Kind::Controller)]);
    assert_eq!(keys[3..5], [Key::Paired(HS1.into()), Key::Paired(PAD1.into())]);
    assert_eq!(keys[5], Key::Scan);
    assert_eq!(*keys.last().unwrap(), Key::ForgetAll);
    press(&mut a, Action::Up);
    assert_eq!(panel(&a).focus, Key::ForgetAll);
    press(&mut a, Action::Down);
    assert_eq!(panel(&a).focus, Key::Power);
    // ◀▶ do nothing in the panel
    press(&mut a, Action::Right);
    press(&mut a, Action::Left);
    assert_eq!((panel(&a).focus.clone(), panel(&a).sheet.clone()), (Key::Power, None));
    // a new search reorders the found list: the focus stays on its device
    focus_on(&mut a, Key::Found("33:33:33:33:33:01".into()));
    focus_on(&mut a, Key::Scan);
    press(&mut a, Action::A);
    settle(&mut a);
    focus_on(&mut a, Key::Found("33:33:33:33:33:01".into()));
    assert_eq!(panel(&a).focus, Key::Found("33:33:33:33:33:01".into()));
}

#[test]
fn a_slow_or_absent_helper_never_holds_a_frame_and_a_late_answer_is_dropped() {
    let c = card("slow");
    let mut a = app(&c, "en", Arc::new(Slow(Duration::from_millis(600))));
    a.set_bluetooth_limits(Duration::from_millis(150), Duration::from_millis(150));
    let t = Instant::now();
    open_panel(&mut a);
    let cv = draw(&mut a);
    assert!(t.elapsed() < Duration::from_millis(300), "the keys and the frame do not wait for the helper");
    assert!(cv.has_text("—"), "the switch has no value yet");
    assert_eq!(a.wait().map(|d| d <= Duration::from_millis(100)), Some(true), "the loop wakes to read the answer");
    // past the limit: given up, said so
    assert!(pump(&mut a, |a| panel(a).unavailable));
    assert!(has_start(&draw(&mut a), "Bluetooth is not available right now."));
    // the late answer ("on") comes and is ignored
    std::thread::sleep(Duration::from_millis(700));
    a.handle(Ev::Tick);
    assert!(panel(&a).status.is_none() && panel(&a).unavailable);
    // without the service at all (the real client, no folder): the same note, quickly
    let mut b = app(&c, "en", Arc::new(lume_core::bluetooth::Client::new(c.root.join("no-such-dir"))));
    open_panel(&mut b);
    settle(&mut b);
    assert!(panel(&b).unavailable);
}

// ---- the ruler (2026-12-01 revision) -------------------------------------------------------------------

/// The panel's rows in lume-ui against the prototype's (the revision's ruler, Chrome at 1:1):
/// lume-ui's Settings panel starts 5.5 px lower (49.6, the user's margins of 2026-11-15) and its
/// lines are the list's items (26.7 tall every 28.3, the user's one text size), 0.9 px more
/// per row than the prototype's 27.4; the section labels are 1 px taller (0.85 of the 16.8 px
/// text). So an element's top is the ruler's plus 5.5, plus 0.9 per row and 1 per label above
/// it (±1.5 px).
fn from_ruler(y: f32, rows: f32, labels: f32) -> f32 {
    y + 5.5 + 0.9 * rows + 1.0 * labels
}

fn near(a: f32, b: f32, tol: f32) -> bool {
    (a - b).abs() <= tol
}

/// A plain row's top from its text (0.21 em under the row's top).
fn row_top(cv: &FakeCanvas, text: &str) -> f32 {
    at(cv, text).y as f32 - 3.0
}

#[test]
fn the_panel_matches_the_revision_ruler() {
    // `bt-panel` (no search: the helper refused it), in pt
    let c = card("ruler");
    let s = Script::new(|s| {
        s.paired = proto_paired();
        s.refuse_scan = true;
    });
    let mut a = app(&c, "pt", s);
    open_panel(&mut a);
    settle(&mut a);
    assert_eq!(panel(&a).search, Search::Idle);
    let cv = draw(&mut a);
    // the switch focused: the pill (298.5, 81.6, 311.1 wide)
    let pill = pill_in(&a, &cv, 280, false);
    assert!(near(pill.x as f32, 298.5, 1.0) && near(pill.w as f32, 311.1, 1.0) && near(pill.y as f32, from_ruler(81.6, 0.0, 0.0), 1.5), "switch {pill:?}");
    assert!(near(pill.h as f32, 26.7, 1.0), "lume-ui's line height {pill:?}");
    assert_eq!(cv.text_color("Ligado"), Some(a.theme.color("sel_fg")), "the value in sel-fg on the focus");
    // the two "Pair" rows, with their icon (20 x 20, accent) before the text
    let pair = at(&cv, "Parear fone");
    assert!(near(pair.y as f32 - 3.0, from_ruler(109.0, 1.0, 0.0), 1.5), "Parear fone {pair:?}");
    assert!(near(row_top(&cv, "Parear controle"), from_ruler(136.4, 2.0, 0.0), 1.5));
    let icons: Vec<Rect> = cv.fills.iter().filter(|(r, col)| *col == a.theme.color("accent") && r.w == 20 && r.h == 20).map(|(r, _)| *r).collect();
    assert_eq!(icons.len(), 4, "two Pair rows and two paired devices: {icons:?}");
    // the icon 0.84 em in, as lume-ui's panel text (the prototype's 0.3 em: 303.3)
    assert!(icons.iter().all(|r| r.x == 312), "{icons:?}");
    assert!(icons[0].y >= pair.y - 6 && icons[0].bottom() <= pair.y + 22, "centered on the row");
    assert!(pair.x == 312 + 20 + 8, "the text after the icon: {pair:?}");
    // "PAREADOS": 13.6 px in the prototype, 0.85 of the line's text here (14.3)
    let label = at(&cv, "PAREADOS");
    assert_eq!(cv.text_color("PAREADOS"), Some(a.theme.color("muted")));
    assert!(near(label.y as f32 - 1.6, from_ruler(168.5, 3.0, 0.0), 1.5), "label {label:?}");
    assert!(label.h == 14, "{label:?}");
    // the paired devices: their state on the right in muted
    let first = at(&cv, "Fone sem fio");
    assert!(near(first.y as f32 - 3.0, from_ruler(189.1, 3.0, 1.0), 1.5), "first paired {first:?}");
    assert!(near(row_top(&cv, "Controle"), from_ruler(216.5, 4.0, 1.0), 1.5));
    let state = at(&cv, "Conectado");
    assert_eq!(cv.text_color("Conectado"), Some(a.theme.color("muted")));
    assert!(state.right() == 299 + 311 - 13 && state.y == first.y, "{state:?}");
    // the search, and "Esquecer todos os aparelhos" 0.35 em lower, as a section
    assert!(near(row_top(&cv, "Procurar aparelhos"), from_ruler(243.9, 5.0, 1.0), 1.5));
    assert!(near(row_top(&cv, "Esquecer todos os aparelhos"), from_ruler(276.9, 6.0, 1.0), 1.5));
    // the note at the panel's foot: its last line ends 0.6 em above the panel's bottom (435.3)
    let note: Vec<Rect> = cv.texts.iter().filter(|(_, r)| r.x == 312 && r.y > 350).map(|(_, r)| *r).collect();
    assert!(!note.is_empty() && note.len() <= 3, "{note:?}");
    let last = note.last().unwrap();
    assert!(near(last.y as f32 + 16.8 * 1.172 + (16.8 * 1.3 - 16.8 * 1.172) / 2.0, 435.3 - 9.6, 1.5), "{last:?}");
    assert!(cv.clipped.is_empty(), "{:?}", cv.clipped);
}

#[test]
fn the_search_and_its_bar_match_the_revision_ruler() {
    // `bt-autoscan`: just opened, 12 s left, two found, the focus on the switch
    let c = card("ruler-scan");
    let s = Script::new(|s| {
        s.paired = proto_paired();
        s.scan = Some(job(JobWhat::Scan, JobState::Searching, Some(12), None, proto_found()[..2].to_vec()));
    });
    let mut a = app(&c, "pt", s);
    open_panel(&mut a);
    assert!(pump(&mut a, |a| panel(a).search == Search::Running(12) && panel(a).found.len() == 2));
    assert_eq!(panel(&a).focus, Key::Power);
    let cv = draw(&mut a);
    let scan = at(&cv, "Procurando…");
    let top = from_ruler(243.9, 5.0, 1.0);
    assert!(near(scan.y as f32 - 3.0, top, 1.5));
    assert!(cv.has_text("12 s"), "the countdown");
    // the bar: 0.2 em under the row, 0.3 em in on each side, 0.55 em tall (303.3, 301.5 x 8.8)
    let track = cv.fills.iter().find(|(r, _)| r.h == 9 && r.w > 290 && r.x > 280).map(|(r, _)| *r).expect("bar");
    assert!(near(track.x as f32, 303.3, 1.0) && near(track.w as f32, 301.5, 1.0), "{track:?}");
    assert!(near(track.y as f32, top + 26.7 + 1.6 + 3.2, 1.5), "bar {track:?}");
    let fill = cv.fills.iter().find(|(r, col)| *col == a.theme.color("accent") && r.h == 9).map(|(r, _)| *r).expect("fill");
    assert!(near(fill.w as f32, 301.0 * 3.0 / 15.0, 2.0), "3 of 15 s: {fill:?}");
    assert!(cv.has_text("ENCONTRADOS") && cv.has_text("Fone esportivo"));
    // the content is taller than the list: the rows stop 0.45 em above the note (the last one
    // cut by the list's edge until the focus goes down)
    let note: Vec<(String, Rect)> = cv.texts.iter().filter(|(t, r)| r.x == 312 && r.y > 330 && "Ao ligar, reconecta sozinho o último fone e os controles.".contains(t.as_str())).cloned().collect();
    let note_top = note.iter().map(|(_, r)| r.y).min().expect("the note");
    let rows: Vec<&(String, Rect)> = cv.texts.iter().filter(|(t, r)| r.x >= 312 && r.y > 87 && r.y < 440 && !note.iter().any(|(n, _)| n == t)).collect();
    // (a row cut by the edge is clipped on screen; the fake canvas records its text whole)
    assert!(rows.iter().all(|(_, r)| r.y < note_top - 4), "{rows:?} with the note at {note_top}");
    let sel = a.theme.color("sel_bg");
    assert!(!cv.fills.iter().any(|(r, col)| *col == sel && r.x > 280 && r.y < note_top && r.bottom() > note_top), "nothing over the note");
}

#[test]
fn the_worst_case_list_scrolls_just_enough_to_show_forget_all() {
    // `bt-full`: 3 paired, the search near its end with 4 found, the focus on "Forget all"
    let c = card("ruler-full");
    let s = Script::new(|s| {
        s.paired = proto_paired();
        s.paired.push(dev("22:22:22:22:22:09", Kind::Controller, "Controle 2", true));
        s.scan = Some(job(JobWhat::Scan, JobState::Searching, Some(4), None, proto_found()));
    });
    let mut a = app(&c, "pt", s);
    open_panel(&mut a);
    assert!(pump(&mut a, |a| panel(a).found.len() == 4));
    press(&mut a, Action::Up);
    assert_eq!(panel(&a).focus, Key::ForgetAll);
    let cv = draw(&mut a);
    let pill = pill_in(&a, &cv, 280, false);
    // the note's first line: the list ends 0.45 em above it, and the focused row ends there
    let note_top = cv.texts.iter().filter(|(t, r)| r.x == 312 && r.y > 330 && t.starts_with("Os pareamentos")).map(|(_, r)| r.y).min().expect("the note");
    assert!(pill.bottom() <= note_top && pill.bottom() >= note_top - 14, "scrolled just enough: {pill:?}, note at {note_top}");
    // the switch and the "Pair" rows scrolled out of the list (a row cut by its top edge is
    // clipped on screen at the list's top, 87)
    assert!(!cv.has_text("Ligado") && !cv.has_text("Parear fone"), "{:?}", cv.texts);
    assert!(cv.texts.iter().filter(|(_, r)| r.x > 300 && r.y < 87 && r.y > 60).all(|(_, r)| r.y + 26 > 87));
    // and back up: the switch in sight again
    press(&mut a, Action::Down);
    assert!(draw(&mut a).has_text("Ligado"));
}

/// The sheet's box (the 30 em sheet over the dimmed screen).
fn sheet(a: &App<FakeSystem>, cv: &FakeCanvas) -> Rect {
    cv.fills.iter().rev().find(|(r, col)| *col == a.theme.color("panel_bg") && r.x == 80 && r.w == 480).map(|(r, _)| *r).expect("sheet")
}

#[test]
fn the_sheets_match_the_revision_ruler() {
    let c = card("ruler-sheets");
    let fake = Arc::new(Fake::prototype());
    let mut a = app(&c, "pt", fake);
    open_panel(&mut a);
    settle(&mut a);
    // a paired headset's sheet: 480 x 177.7 at (80, 151.2), the icon in a 96 px column
    focus_on(&mut a, Key::Paired(HS1.into()));
    press(&mut a, Action::A);
    let cv = draw(&mut a);
    let sh = sheet(&a, &cv);
    assert!(near(sh.y as f32, 151.2, 1.0) && near(sh.h as f32, 177.7, 1.0), "{sh:?}");
    let col = cv.fills.iter().find(|(r, col)| *col == a.theme.color("tile_bg_opaque") && r.x == 94).map(|(r, _)| *r).expect("column");
    assert!(near(col.w as f32, 96.0, 1.0) && near(col.h as f32, 148.9, 1.0), "{col:?}");
    let icon = cv.fills.iter().find(|(r, c)| *c == a.theme.color("accent") && r.w == 58).map(|(r, _)| *r).expect("big icon");
    assert!(col.contains(&icon));
    let title = cv.texts.iter().filter(|(t, r)| t == "Fone sem fio" && r.h == 28).map(|(_, r)| *r).next().expect("title");
    assert!(near(title.x as f32, 204.8, 1.0) && near(title.y as f32, 165.6, 1.0) && title.h == 28, "{title:?}");
    let sub = at(&cv, "Fone de ouvido · Conectado");
    assert!(near(sub.y as f32, 200.5 + 2.5, 2.5), "{sub:?}");
    let (disc, forget) = (at(&cv, "Desconectar"), at(&cv, "Esquecer"));
    assert!(near(disc.y as f32 - 7.6, 236.1, 1.0) && near(forget.y as f32 - 7.6, 275.2, 1.0), "{disc:?} {forget:?}");
    // its Forget confirmation: no column, Forget (94.4, 451.2 wide) over Cancel with the focus
    press(&mut a, Action::Down);
    press(&mut a, Action::A);
    let cv = draw(&mut a);
    let sh = sheet(&a, &cv);
    assert!(near(sh.y as f32, 151.2, 1.0) && near(sh.h as f32, 177.7, 1.0), "{sh:?}");
    let cancel_pill = pill_in(&a, &cv, 80, true);
    assert!(near(cancel_pill.x as f32, 94.4, 1.0) && near(cancel_pill.w as f32, 451.2, 1.0) && near(cancel_pill.y as f32, 275.2, 1.0), "{cancel_pill:?}");
    assert!(at(&cv, "Esquecer").y < at(&cv, "Cancelar").y && cv.has_text("Esquecer: Fone sem fio"));
    press(&mut a, Action::B);
    press(&mut a, Action::B);
    // the controller's sheet, with the note: 235.2 tall at 122.4, the note 2 lines at 295.2
    focus_on(&mut a, Key::Paired(PAD1.into()));
    press(&mut a, Action::A);
    let cv = draw(&mut a);
    let sh = sheet(&a, &cv);
    let note: Vec<Rect> = cv.texts.iter().filter(|(_, r)| r.x == 205 && r.y > 280).map(|(_, r)| *r).collect();
    let lines = note.len() as f32;
    assert!((1.0..=3.0).contains(&lines), "{note:?}");
    // 2 lines as on the ruler; 24 px a line here (the ruler's Chrome: the same 24)
    assert!(near(sh.h as f32, 235.2 + (lines - 2.0) * 24.0, 1.0), "{sh:?}");
    assert!(near(note[0].y as f32, 295.2 + 1.0 - (lines - 2.0) * 12.0, 2.0), "{note:?}");
    press(&mut a, Action::B);
    // "Esquecer todos": the confirmation 480 wide, the question in 2 lines, the options 451.2
    // wide; "Esquecer todos" over "Cancelar" (248.1 on the ruler) with the focus on Cancel
    press(&mut a, Action::Up);
    focus_on(&mut a, Key::ForgetAll);
    press(&mut a, Action::A);
    let cv = draw(&mut a);
    let yes = at(&cv, "Esquecer todos");
    // 2 lines of question as on the ruler (the font's widths may give 3: the sheet, centered,
    // grows 24 px and the options move 12 down)
    let ask = cv.texts.iter().filter(|(_, r)| r.x == 94 && r.h == 19).count() as f32;
    let shift = (ask - 2.0) * 12.0;
    assert!(near(yes.y as f32 - 7.6, 248.1 + shift, 1.5), "{yes:?} ({ask} lines)");
    let pill = pill_in(&a, &cv, 80, true);
    // the ruler's Chrome rows are 42.2 tall, lume-ui's sheets 39.2
    assert!(near(pill.y as f32, 248.1 + shift + 39.2, 1.5) && near(pill.w as f32, 451.2, 1.0), "{pill:?}");
    let title = cv.texts.iter().filter(|(t, r)| t == "Esquecer todos os aparelhos" && r.h == 28).map(|(_, r)| *r).next().expect("title");
    assert!(title.x == 94, "{title:?}");
}

#[test]
fn the_pair_sheets_match_the_revision_ruler() {
    // `bt-pair-phones` (11 s), then `bt-pair-fail` and `bt-pair-fail-pad`, in pt, en and es
    for lang in ["pt", "en", "es"] {
        let c = card(&format!("ruler-pair-{lang}"));
        let s = Script::new(|s| {
            s.paired = proto_paired();
            s.refuse_scan = true;
            s.pair_first = Some(job(JobWhat::PairFirst(Kind::Headset), JobState::Searching, Some(11), None, vec![]));
        });
        let mut a = app(&c, lang, s.clone());
        open_panel(&mut a);
        assert!(pump(&mut a, |a| panel(a).status.is_some()));
        focus_on(&mut a, Key::Pair(Kind::Headset));
        press(&mut a, Action::A);
        assert!(pump(&mut a, |a| matches!(panel(a).sheet, Some(Sheet::Pair { phase: Phase::Search(11), .. }))));
        let cv = draw(&mut a);
        let sh = sheet(&a, &cv);
        // centered, 480 wide, the column 96 wide at 94.4, the body from 204.8
        assert!(near((sh.y + sh.h / 2) as f32, 240.0, 1.0), "{sh:?}");
        let col = cv.fills.iter().find(|(r, col)| *col == a.theme.color("tile_bg_opaque") && r.x == 94).map(|(r, _)| *r).expect("column");
        assert!(near(col.w as f32, 96.0, 1.0));
        let title = cv.texts.iter().find(|(_, r)| r.h == 28).map(|(_, r)| *r).unwrap();
        assert!(near(title.x as f32, 204.8, 1.0) && near(title.y as f32 - sh.y as f32, 14.4, 1.0), "{title:?}");
        // the step (fg) 2.18 em under the title's top, then how (muted), the countdown and the bar
        let body: Vec<(String, Rect)> = cv.texts.iter().filter(|(_, r)| r.x == 205 && r.h == 19).cloned().collect();
        assert!(body.len() >= 4, "{body:?}");
        assert!(near(body[0].1.y as f32 - title.y as f32, 35.0 + 0.75, 1.5), "{body:?}");
        assert!(cv.has_text("11 s"));
        let bar = cv.fills.iter().find(|(r, _)| r.h == 9 && r.x == 205).map(|(r, _)| *r).expect("bar");
        assert!(near(bar.w as f32, 340.8, 1.0), "{bar:?}");
        let cancel = cv.texts.iter().find(|(_, r)| r.h == 20 && r.x == 221).map(|(_, r)| *r).expect("Cancel");
        assert!(cancel.y > bar.bottom(), "Cancel under the bar");
        let pill = pill_in(&a, &cv, 80, true);
        assert!(near(pill.w as f32, 340.8, 1.0) && pill.y <= cancel.y, "the only option, focused");
        assert!(sh.y >= 40 && sh.bottom() <= 440, "{sh:?}");
        assert!(cv.clipped.is_empty(), "{lang}: {:?}", cv.clipped);
        // nothing found: the message in warn, "Try again" (focused) over "Cancel"
        s.0.lock().unwrap().job.as_mut().unwrap().state = JobState::Nothing;
        assert!(pump(&mut a, |a| matches!(panel(a).sheet, Some(Sheet::Pair { phase: Phase::Nothing, .. }))));
        let cv = draw(&mut a);
        let sh = sheet(&a, &cv);
        assert!(sh.y >= 40 && sh.bottom() <= 440, "{lang} fail sheet {sh:?}");
        let opts: Vec<Rect> = cv.texts.iter().filter(|(_, r)| r.h == 20 && r.x == 221).map(|(_, r)| *r).collect();
        assert_eq!(opts.len(), 2);
        let pill = pill_in(&a, &cv, 80, true);
        assert!(pill.y <= opts[0].y && pill.bottom() >= opts[0].bottom() && opts[0].y < opts[1].y, "Try again focused on top");
        assert!(cv.text_colors.contains(&a.theme.color("warn")));
        assert!(cv.clipped.is_empty(), "{lang}: {:?}", cv.clipped);
        // B closes it; the job had ended, nothing to cancel
        press(&mut a, Action::B);
        assert_eq!(panel(&a).sheet, None);
        assert_eq!(s.count("cancel"), 0);
    }
}

#[test]
fn every_state_fits_in_every_language_and_theme() {
    // the states of the table with the prototype's simulation, in en, pt and es and the three
    // image themes: nothing cut (the names of the devices may take an ellipsis)
    for lang in ["en", "pt", "es"] {
        for theme in ["lume", "material-dark", "material-light"] {
            let c = card(&format!("fit-{lang}-{theme}"));
            let dir = c.root.join("storage/system/lume");
            fs::create_dir_all(&dir).unwrap();
            fs::write(dir.join("settings.toml"), format!("theme = \"{theme}\"\n")).unwrap();
            let fake = Arc::new(Fake::prototype());
            let mut a = app(&c, lang, fake);
            assert_eq!(a.theme.id, theme);
            open_settings(&mut a);
            settle(&mut a);
            // without the image's Roboto (LUME_FONT) the fake canvas measures 0.55 of the size a
            // character: wider than Roboto Bold for the longest sheet title (es, one line on
            // the ruler), so only then that title may be cut
            let approx = lume_ui::font::Font::bundled().is_none();
            let check = |a: &mut App<FakeSystem>, what: &str| {
                let cv = draw(a);
                let names = ["Fone sem fio", "Controle", "Fone esportivo", "Controle sem fio", "Teclado"];
                let cut: Vec<&String> = cv.clipped.iter().filter(|t| !names.contains(&t.as_str()) && !(approx && t.as_str() == "Olvidar todos los dispositivos")).collect();
                assert!(cut.is_empty(), "{lang} {theme} {what}: {cut:?}");
                assert!(cv.fills.iter().all(|(r, _)| r.x >= 0 && r.y >= 0 && r.right() <= 640 && r.bottom() <= 480), "{what}");
            };
            check(&mut a, "bt");
            press(&mut a, Action::A);
            settle(&mut a);
            for _ in 0..panel(&a).keys().len() {
                let what = format!("{:?}", panel(&a).focus);
                check(&mut a, &what);
                press(&mut a, Action::Down);
            }
            focus_on(&mut a, Key::Paired(PAD1.into()));
            press(&mut a, Action::A);
            check(&mut a, "pad sheet");
            press(&mut a, Action::Down);
            press(&mut a, Action::A);
            check(&mut a, "forget");
            press(&mut a, Action::B);
            press(&mut a, Action::B);
            press(&mut a, Action::Up);
            focus_on(&mut a, Key::ForgetAll);
            press(&mut a, Action::A);
            check(&mut a, "forget all");
            press(&mut a, Action::B);
            press(&mut a, Action::A);
            settle(&mut a);
            check(&mut a, "bt-off");
        }
    }
}
