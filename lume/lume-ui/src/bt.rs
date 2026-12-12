//! The Bluetooth panel of the Settings (launcher-adjustments 7.3, P-67): the approved prototype
//! of task 7.1 with its revision of 2026-12-01 (`docs/lume-launcher/design-das-telas.md`,
//! "Bluetooth nas Configurações"; `prototipo/src/bluetooth.js`), approved on 2026-12-11 with
//! the recommendations of its six questions.
//!
//! The panel talks to the device only through [`lume_core::bluetooth::Bluetooth`]: the client
//! of the root helper `lume-btd` on the consoles, a fake in the tests; never `bluetoothctl`.
//! Every call runs in a thread of its own with a time limit and answers through a channel
//! that the render loop drains on its ticks ([`App::bt_tick`]): a slow or dead helper never
//! holds a frame. The long verbs (the search, "pair the first", pairing a found device) are
//! followed in their thread by reading the helper's job file; the reconnection rows by
//! reading its reconnect file.
//!
//! Rows, top to bottom: the switch; "Pair headphones" and "Pair controller"; "Paired" (A opens
//! the device's sheet: Connect or Disconnect, and Forget with its vertical confirmation);
//! "Search for devices" (15 s with the countdown and the bar, started by itself when the panel
//! opens and when Bluetooth is turned on; A stops it and starts it again); "Found", headphones
//! first, then controllers, then the rest (A pairs, trusts and connects); "Forget all devices"
//! last, only with something paired. ▲▼ move and wrap, A acts, B leaves the panel and stops
//! the search. The focus follows the device, not the position. A controller paired here is
//! not given a player by the launcher: it is a new input device, and lume-input and RetroArch
//! give it the next free player port as for any pad that appears.

use std::collections::{BTreeMap, BTreeSet};
use std::sync::atomic::{AtomicU8, Ordering};
use std::sync::mpsc::{self, Receiver, Sender};
use std::sync::Arc;
use std::thread;
use std::time::{Duration, Instant};

use lume_core::bluetooth::{Bluetooth, Device, Job, JobState, Kind, Reconnect, ReconnectState, Status, SEARCH_SECS};

use super::{App, SetRow, NAV_UD, TOAST};
use crate::canvas::{Align, Canvas, Rect};
use crate::input::Action;
use crate::system::SystemAdapter;

/// The safety net of a quick call (the client's own limits are 10 s and 30 s): past it the
/// panel gives up on the answer and a late one is ignored.
const QUICK: Duration = Duration::from_secs(12);
/// Connecting (the helper waits 10 s, plus the headphones' sound output) and forgetting all.
const SLOW: Duration = Duration::from_secs(35);
/// How long a job is followed: the 15 s search, plus pairing, trusting and connecting.
const SCAN_TIME: Duration = Duration::from_secs(SEARCH_SECS as u64 + 10);
const PAIR_TIME: Duration = Duration::from_secs(SEARCH_SECS as u64 + 60);
/// How long the reconnection rows are followed, and the grace after turning Bluetooth on
/// before an old or missing reconnect file counts as the end.
const RECONNECT_TIME: Duration = Duration::from_secs(30);
const RECONNECT_GRACE: Duration = Duration::from_millis(1500);
/// The pace of the job and reconnect files on the consoles (the helper rewrites them every
/// second); the tests use a shorter one.
pub const POLL: Duration = Duration::from_millis(250);
/// The render loop's wake-up while an answer is awaited.
pub const TICK: Duration = Duration::from_millis(100);
/// "Controller: next player" stays longer than the other toasts (prototype: 3 s).
const PAD_TOAST: Duration = Duration::from_secs(3);

const RUN: u8 = 0;
/// Stop following, leave the job to the helper (a newer job already replaced it there).
const ABANDON: u8 = 1;
/// Stop following and ask the helper to stop it (a half-done pairing is undone).
const CANCEL: u8 = 2;

// ---- the worker: threads and their answers -----------------------------------------------------

/// A quick call of the panel.
#[derive(Debug, Clone)]
enum Op {
    /// status and the paired devices
    Load,
    SetOn(bool),
    Connect(Device),
    Disconnect(Device),
    Forget(Device),
    ForgetAll,
}

/// The status and the paired devices.
type Loaded = (Status, Vec<Device>);

enum Msg {
    Done { id: u64, op: Op, res: Result<Option<Loaded>, String> },
    Job { gen: u64, job: Job },
    /// `started`: the helper took the job (else `res` is its refusal)
    JobEnd { gen: u64, started: bool, res: Result<Job, String> },
    Reconnect { gen: u64, r: Option<Reconnect> },
    WatchEnd { gen: u64 },
}

/// What a job of the helper is for.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Purpose {
    /// the panel's 15 s search
    Scan,
    /// pairing a device of the found list
    PairFound(String),
    /// the sheet "Pair headphones" or "Pair controller"
    PairFirst(Kind),
}

struct RunningJob {
    gen: u64,
    purpose: Purpose,
    stop: Arc<AtomicU8>,
    /// past this the thread is taken as lost (it has its own, shorter limit)
    until: Instant,
}

/// The threads of the panel and their answers.
pub struct Worker {
    backend: Arc<dyn Bluetooth>,
    tx: Sender<Msg>,
    rx: Receiver<Msg>,
    next: u64,
    pending: Vec<(u64, Op, Instant)>,
    job: Option<RunningJob>,
    watch: Option<(u64, Arc<AtomicU8>)>,
    poll: Duration,
    /// the safety nets of the quick and the slow calls
    limits: (Duration, Duration),
}

impl Worker {
    fn new(backend: Arc<dyn Bluetooth>, poll: Duration) -> Worker {
        let (tx, rx) = mpsc::channel();
        Worker { backend, tx, rx, next: 0, pending: Vec::new(), job: None, watch: None, poll, limits: (QUICK, SLOW) }
    }

    /// Something is in flight: the loop wakes up to read the answers.
    fn busy(&self) -> bool {
        !self.pending.is_empty() || self.job.is_some() || self.watch.is_some()
    }

    fn call(&mut self, op: Op) {
        self.next += 1;
        let id = self.next;
        let limit = if matches!(op, Op::Connect(_) | Op::ForgetAll) { self.limits.1 } else { self.limits.0 };
        self.pending.push((id, op.clone(), Instant::now() + limit));
        let (b, tx) = (self.backend.clone(), self.tx.clone());
        thread::spawn(move || {
            let res = run(&*b, &op).map_err(|e| e.to_string());
            let _ = tx.send(Msg::Done { id, op, res });
        });
    }

    /// Starts a job; the one being followed is left to the helper, which stops it for the new
    /// one (one job at a time). Returns what that one was for.
    fn start_job(&mut self, purpose: Purpose) -> Option<Purpose> {
        let old = self.stop_job(false);
        self.next += 1;
        let gen = self.next;
        let stop = Arc::new(AtomicU8::new(RUN));
        let limit = if purpose == Purpose::Scan { SCAN_TIME } else { PAIR_TIME };
        self.job = Some(RunningJob { gen, purpose: purpose.clone(), stop: stop.clone(), until: Instant::now() + limit + self.limits.0 + Duration::from_secs(5) });
        let (b, tx, poll) = (self.backend.clone(), self.tx.clone(), self.poll);
        thread::spawn(move || {
            let started = match &purpose {
                Purpose::Scan => b.scan(),
                Purpose::PairFound(mac) => b.pair(mac),
                Purpose::PairFirst(k) => b.pair_first(*k),
            };
            let (started, res) = match started {
                Ok(id) => (
                    true,
                    follow(&*b, id, limit, poll, &stop, |j| {
                        let _ = tx.send(Msg::Job { gen, job: j.clone() });
                    }),
                ),
                Err(e) => (false, Err(e.to_string())),
            };
            let _ = tx.send(Msg::JobEnd { gen, started, res });
        });
        old
    }

    /// Stops following the job; `cancel` also asks the helper to stop it.
    fn stop_job(&mut self, cancel: bool) -> Option<Purpose> {
        let j = self.job.take()?;
        j.stop.store(if cancel { CANCEL } else { ABANDON }, Ordering::Relaxed);
        Some(j.purpose)
    }

    fn purpose(&self) -> Option<&Purpose> {
        self.job.as_ref().map(|j| &j.purpose)
    }

    /// Follows the reconnect file until it says done. `fresh`: Bluetooth was just turned on,
    /// so a missing file or the end of an older reconnection is waited past for a moment.
    fn watch_reconnect(&mut self, fresh: bool) {
        self.stop_watch();
        self.next += 1;
        let gen = self.next;
        let stop = Arc::new(AtomicU8::new(RUN));
        self.watch = Some((gen, stop.clone()));
        let (b, tx, poll) = (self.backend.clone(), self.tx.clone(), self.poll);
        thread::spawn(move || {
            let start = Instant::now();
            let mut last: Option<Option<Reconnect>> = None;
            while stop.load(Ordering::Relaxed) == RUN && start.elapsed() < RECONNECT_TIME {
                let Ok(r) = b.reconnect_status() else { break };
                if last.as_ref() != Some(&r) {
                    let _ = tx.send(Msg::Reconnect { gen, r: r.clone() });
                }
                let done = r.as_ref().is_none_or(|r| r.done);
                last = Some(r);
                if done && (!fresh || start.elapsed() >= RECONNECT_GRACE) {
                    break;
                }
                thread::sleep(poll);
            }
            let _ = tx.send(Msg::WatchEnd { gen });
        });
    }

    fn stop_watch(&mut self) {
        if let Some((_, stop)) = self.watch.take() {
            stop.store(ABANDON, Ordering::Relaxed);
        }
    }
}

fn run(b: &dyn Bluetooth, op: &Op) -> lume_core::bluetooth::Result<Option<Loaded>> {
    match op {
        Op::Load => {
            let st = b.status()?;
            // switched off the helper may refuse the list: nothing to show then
            let paired = if st.on { b.paired()? } else { b.paired().unwrap_or_default() };
            Ok(Some((st, paired)))
        }
        Op::SetOn(on) => b.set_on(*on).map(|_| None),
        Op::Connect(d) => b.connect(&d.mac).map(|_| None),
        Op::Disconnect(d) => b.disconnect(&d.mac).map(|_| None),
        Op::Forget(d) => b.forget(&d.mac).map(|_| None),
        Op::ForgetAll => b.forget_all().map(|_| None),
    }
}

fn cancelled(id: u64) -> Job {
    Job { id: Some(id), what: None, state: JobState::Cancelled, left: None, device: None, found: Vec::new() }
}

/// Follows the job `id` in the helper's job file until it ends, `limit` passes, or `stop`
/// says so. Unlike `lume_core::bluetooth::wait_job`, a job replaced by a newer one (the helper
/// keeps one) ends here at once as cancelled, without waiting for the time limit. As there, the
/// time limit cancels only a job that is still this one: a newer job is never stopped by an
/// older thread.
fn follow(bt: &dyn Bluetooth, id: u64, limit: Duration, poll: Duration, stop: &AtomicU8, mut progress: impl FnMut(&Job)) -> Result<Job, String> {
    let deadline = Instant::now() + limit;
    let mut seen = false;
    loop {
        match stop.load(Ordering::Relaxed) {
            CANCEL => {
                let ours = |j: &Job| j.id == Some(id);
                if bt.job().ok().flatten().is_some_and(|j| ours(&j) && !j.state.finished()) {
                    let _ = bt.cancel();
                }
                let job = bt.job().ok().flatten().filter(ours);
                return Ok(job.filter(|j| j.state.finished()).unwrap_or_else(|| cancelled(id)));
            }
            ABANDON => return Err("no longer followed".into()),
            _ => {}
        }
        match bt.job() {
            Ok(Some(job)) if job.id == Some(id) => {
                seen = true;
                progress(&job);
                if job.state.finished() {
                    return Ok(job);
                }
            }
            // another job took the helper's one place: this one was stopped by it
            Ok(Some(job)) if seen && job.id.is_some() => return Ok(cancelled(id)),
            Ok(_) => {}
            Err(e) => return Err(e.to_string()),
        }
        if Instant::now() >= deadline {
            if bt.job().ok().flatten().is_some_and(|j| j.id == Some(id) && !j.state.finished()) {
                let _ = bt.cancel();
            }
            return Err("no end in time".into());
        }
        thread::sleep(poll);
    }
}

// ---- the panel's state ---------------------------------------------------------------------------

/// A row that takes the focus.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Key {
    Power,
    Pair(Kind),
    Paired(String),
    Scan,
    Found(String),
    ForgetAll,
}

/// The panel's search.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Search {
    /// not started (no "Found" section)
    Idle,
    /// seconds left
    Running(u32),
    Done,
}

/// The state shown on a device's row.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum RowState {
    Pairing,
    Connecting,
    Failed,
}

/// Where the "Pair headphones" / "Pair controller" sheet is.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Phase {
    /// seconds left
    Search(u32),
    /// the device's name
    Pairing(String),
    Connecting(String),
    /// 15 s without a device of that kind
    Nothing,
    /// the pairing or the connection failed
    Failed,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Sheet {
    /// a paired device: Connect or Disconnect (0), Forget (1); `confirm`: Forget's vertical
    /// confirmation, Forget (0) over Cancel (1)
    Device { mac: String, focus: usize, confirm: bool },
    /// "Forget all" (0) over Cancel (1)
    ForgetAll { focus: usize },
    /// pair the first device of a kind; during the search the only option is Cancel, after a
    /// failure "Try again" (0) over Cancel (1)
    Pair { kind: Kind, phase: Phase, focus: usize },
}

/// The open panel.
#[derive(Debug)]
pub struct Panel {
    /// None until the first answer
    pub status: Option<Status>,
    /// the helper did not answer (no service)
    pub unavailable: bool,
    pub paired: Vec<Device>,
    /// headphones first, then controllers, then the rest, each kind in the order found
    pub found: Vec<Device>,
    pub search: Search,
    pub rows: BTreeMap<String, RowState>,
    pub reconnecting: BTreeSet<String>,
    pub focus: Key,
    last: usize,
    pub sheet: Option<Sheet>,
    /// the search starts by itself once the first answer says Bluetooth is on
    autoscan: bool,
    /// how far the list is scrolled (pixels), kept between frames
    scroll: f32,
}

impl Panel {
    fn new() -> Panel {
        Panel {
            status: None,
            unavailable: false,
            paired: Vec::new(),
            found: Vec::new(),
            search: Search::Idle,
            rows: BTreeMap::new(),
            reconnecting: BTreeSet::new(),
            focus: Key::Power,
            last: 0,
            sheet: None,
            autoscan: true,
            scroll: 0.0,
        }
    }

    pub fn on(&self) -> bool {
        self.status.as_ref().is_some_and(|s| s.on)
    }

    /// The rows that take the focus, in order.
    pub fn keys(&self) -> Vec<Key> {
        let mut v = vec![Key::Power];
        if !self.on() {
            return v;
        }
        v.extend([Key::Pair(Kind::Headset), Key::Pair(Kind::Controller)]);
        v.extend(self.paired.iter().map(|d| Key::Paired(d.mac.clone())));
        v.push(Key::Scan);
        v.extend(self.found.iter().map(|d| Key::Found(d.mac.clone())));
        if !self.paired.is_empty() {
            v.push(Key::ForgetAll);
        }
        v
    }

    /// The keys and the focused one's place; a focus whose row went away (a forgotten
    /// device) moves to the row now in its place.
    fn cur(&mut self) -> (Vec<Key>, usize) {
        let keys = self.keys();
        let i = match keys.iter().position(|k| *k == self.focus) {
            Some(i) => i,
            None => {
                let i = self.last.min(keys.len() - 1);
                self.focus = keys[i].clone();
                i
            }
        };
        self.last = i;
        (keys, i)
    }

    pub fn device(&self, mac: &str) -> Option<&Device> {
        self.paired.iter().chain(&self.found).find(|d| d.mac == mac)
    }

    fn set_found(&mut self, found: &[Device]) {
        let mut v: Vec<Device> = found.iter().filter(|d| !self.paired.iter().any(|p| p.mac == d.mac)).cloned().collect();
        v.sort_by_key(|d| kind_rank(d.kind));
        self.found = v;
    }

    /// Bluetooth off: the lists go away.
    fn clear(&mut self) {
        self.found.clear();
        self.search = Search::Idle;
        self.rows.clear();
        self.reconnecting.clear();
        self.paired.iter_mut().for_each(|d| d.connected = false);
    }

    /// A device just paired and connected: in Paired at once (the next answer confirms it),
    /// one headset at a time.
    fn add_paired(&mut self, d: &Device) {
        if d.kind == Kind::Headset {
            self.paired.iter_mut().filter(|p| p.kind == Kind::Headset).for_each(|p| p.connected = false);
        }
        match self.paired.iter_mut().find(|p| p.mac == d.mac) {
            Some(p) => p.connected = true,
            None => self.paired.push(Device { connected: true, ..d.clone() }),
        }
        self.found.retain(|f| f.mac != d.mac);
        self.rows.remove(&d.mac);
    }
}

fn kind_rank(k: Kind) -> u8 {
    match k {
        Kind::Headset => 0,
        Kind::Controller => 1,
        Kind::Other => 2,
    }
}

/// A device's name, its address when it has none.
pub fn shown_name(d: &Device) -> String {
    if d.name.trim().is_empty() {
        d.mac.clone()
    } else {
        d.name.clone()
    }
}

/// The list's preview, read when the item gets the focus.
#[derive(Debug, Default)]
pub struct Preview {
    pub status: Option<Status>,
    pub connected: Vec<String>,
    pub unavailable: bool,
}

/// Everything of Bluetooth the launcher keeps.
pub struct Bt {
    worker: Worker,
    pub panel: Option<Panel>,
    pub preview: Preview,
}

impl Bt {
    pub fn new(backend: Arc<dyn Bluetooth>) -> Bt {
        Bt { worker: Worker::new(backend, POLL), panel: None, preview: Preview::default() }
    }

    pub fn busy(&self) -> bool {
        self.worker.busy()
    }
}

/// A row of the drawn list.
enum Item {
    Row(Key),
    Label(&'static str),
    Empty(&'static str),
    Bar(u32),
}

/// A block of a sheet, under its title.
enum Part {
    /// muted, 1.2 em, broken into lines
    Sub(String),
    /// the pairing step: 1.2 em medium, `fg`
    Step(String),
    /// how to do it: muted, a little under the step
    How(String),
    /// the live state: a text on the left (ellipsis), one on the right
    Status(String, String),
    /// the search's bar, share in 1/10000
    Bar(u32),
    /// a failure, in `warn`
    Warn(String),
}

impl<S: SystemAdapter> App<S> {
    /// Uses `backend` for Bluetooth (the tests' fake), following its files every `poll`.
    pub fn set_bluetooth(&mut self, backend: Arc<dyn Bluetooth>, poll: Duration) {
        self.bt = Bt { worker: Worker::new(backend, poll), panel: None, preview: Preview::default() };
    }

    /// How long the panel waits for a quick and a slow answer (the tests shorten them).
    pub fn set_bluetooth_limits(&mut self, quick: Duration, slow: Duration) {
        self.bt.worker.limits = (quick, slow);
    }

    /// A Bluetooth answer is awaited.
    pub fn bt_busy(&self) -> bool {
        self.bt.busy()
    }

    /// The open Bluetooth panel.
    pub fn bt_panel(&self) -> Option<&Panel> {
        self.bt.panel.as_ref()
    }

    /// The Bluetooth item is the focused one of the Settings list.
    pub(super) fn bt_on_row(&self) -> bool {
        self.screen == crate::app::Screen::Settings && self.set_rows().get(self.settings_focus) == Some(&SetRow::Bluetooth)
    }

    /// The item got the focus: the preview's status, read off the loop.
    pub(super) fn bt_preview_load(&mut self) {
        self.bt.worker.call(Op::Load);
    }

    /// A or ▶ on the item: the panel opens and the search starts by itself (once the first
    /// answer says Bluetooth is on); the reconnection rows are followed if one is running.
    pub(super) fn bt_open(&mut self) {
        self.bt.panel = Some(Panel::new());
        self.bt.worker.call(Op::Load);
        self.bt.worker.watch_reconnect(false);
    }

    /// The panel closes: the search and a "pair the first" stop (a half-done pairing is
    /// undone); a found device being paired is left to finish.
    pub(super) fn bt_close(&mut self) {
        if self.bt.panel.take().is_none() {
            return;
        }
        let cancel = matches!(self.bt.worker.purpose(), Some(Purpose::Scan | Purpose::PairFirst(_)));
        self.bt.worker.stop_job(cancel);
        self.bt.worker.stop_watch();
    }

    /// B on the panel: back to the item of the list, with its preview read again.
    fn bt_leave(&mut self) {
        self.bt_close();
        self.panel_focus = None;
        self.bt_preview_load();
    }

    /// The answers that came (each tick); true when the screen changed.
    pub(super) fn bt_tick(&mut self, now: Instant) -> bool {
        let msgs: Vec<Msg> = self.bt.worker.rx.try_iter().collect();
        let mut changed = false;
        for m in msgs {
            changed |= self.bt_apply(m);
        }
        let (expired, kept): (Vec<_>, Vec<_>) = std::mem::take(&mut self.bt.worker.pending).into_iter().partition(|(_, _, until)| now >= *until);
        self.bt.worker.pending = kept;
        for (_, op, _) in expired {
            self.bt_done(op, Err("no answer in time".into()));
            changed = true;
        }
        if self.bt.worker.job.as_ref().is_some_and(|j| now >= j.until) {
            let purpose = self.bt.worker.stop_job(true);
            if let Some(p) = purpose {
                self.bt_job_end(p, true, Err("no answer in time".into()));
                changed = true;
            }
        }
        changed
    }

    fn bt_apply(&mut self, m: Msg) -> bool {
        match m {
            Msg::Done { id, op, res } => {
                let Some(i) = self.bt.worker.pending.iter().position(|(p, _, _)| *p == id) else { return false };
                self.bt.worker.pending.remove(i);
                self.bt_done(op, res);
                true
            }
            Msg::Job { gen, job } => {
                let Some(purpose) = self.bt.worker.job.as_ref().filter(|j| j.gen == gen).map(|j| j.purpose.clone()) else { return false };
                self.bt_progress(&purpose, &job);
                true
            }
            Msg::JobEnd { gen, started, res } => {
                if self.bt.worker.job.as_ref().is_none_or(|j| j.gen != gen) {
                    return false;
                }
                let purpose = self.bt.worker.job.take().map(|j| j.purpose).expect("checked above");
                self.bt_job_end(purpose, started, res);
                true
            }
            Msg::Reconnect { gen, r } => {
                if self.bt.worker.watch.as_ref().is_none_or(|w| w.0 != gen) {
                    return false;
                }
                self.bt_reconnect(r);
                true
            }
            Msg::WatchEnd { gen } => {
                if self.bt.worker.watch.as_ref().is_some_and(|w| w.0 == gen) {
                    self.bt.worker.watch = None;
                }
                false
            }
        }
    }

    fn bt_done(&mut self, op: Op, res: Result<Option<Loaded>, String>) {
        if let Err(e) = &res {
            lume_core::log::line("lume-ui", &format!("bluetooth {}: {e}", op_name(&op)));
        }
        match (op, res) {
            (Op::Load, Ok(Some((st, paired)))) => {
                self.bt.preview = Preview {
                    connected: if st.on { paired.iter().filter(|d| d.connected).map(shown_name).collect() } else { Vec::new() },
                    status: Some(st.clone()),
                    unavailable: false,
                };
                let mut scan = false;
                if let Some(p) = self.bt.panel.as_mut() {
                    p.unavailable = false;
                    let on = st.on;
                    p.status = Some(st);
                    p.paired = paired;
                    let found = std::mem::take(&mut p.found);
                    p.set_found(&found);
                    if !on {
                        p.clear();
                    }
                    if std::mem::take(&mut p.autoscan) && on && p.sheet.is_none() {
                        scan = self.bt.worker.job.is_none();
                    }
                }
                if scan {
                    self.bt_scan();
                }
            }
            (Op::Load, _) => {
                self.bt.preview = Preview { unavailable: true, ..Preview::default() };
                if let Some(p) = self.bt.panel.as_mut() {
                    p.autoscan = false;
                    if p.status.is_none() {
                        p.unavailable = true;
                    }
                }
            }
            (Op::SetOn(true), Ok(_)) => {
                self.bt.worker.call(Op::Load);
                if self.bt.panel.is_some() {
                    // turning on reconnects by itself (the helper) and starts the search
                    self.bt.worker.watch_reconnect(true);
                    self.bt_scan();
                }
            }
            (Op::SetOn(on), Err(_)) => {
                if on {
                    self.toast_key("bt_power_fail");
                }
                self.bt.worker.call(Op::Load);
            }
            (Op::SetOn(false), Ok(_)) => self.bt.worker.call(Op::Load),
            (Op::Connect(d), res) => {
                if let Some(p) = self.bt.panel.as_mut() {
                    p.rows.remove(&d.mac);
                }
                if res.is_ok() {
                    self.bt_toast_linked(&d);
                }
                self.bt.worker.call(Op::Load);
            }
            (Op::Disconnect(d), res) => {
                if res.is_ok() {
                    self.toast = Some((self.texts.n("bt_disc_from", shown_name(&d)), Instant::now() + TOAST));
                }
                self.bt.worker.call(Op::Load);
            }
            (Op::Forget(_), res) => {
                if res.is_ok() {
                    self.toast_key("bt_forgotten");
                }
                self.bt.worker.call(Op::Load);
            }
            (Op::ForgetAll, res) => {
                if res.is_ok() {
                    self.toast_key("bt_forgot_all");
                }
                self.bt.worker.call(Op::Load);
            }
        }
    }

    /// "Connected to <name>", or for a controller "Controller: next player" (longer).
    fn bt_toast_linked(&mut self, d: &Device) {
        self.toast = Some(if d.kind == Kind::Controller {
            (self.tr("bt_pad_toast"), Instant::now() + PAD_TOAST)
        } else {
            (self.texts.n("bt_conn_to", shown_name(d)), Instant::now() + TOAST)
        });
    }

    fn bt_progress(&mut self, purpose: &Purpose, job: &Job) {
        let Some(p) = self.bt.panel.as_mut() else { return };
        let name = || job.device.as_ref().map(shown_name).unwrap_or_default();
        match purpose {
            Purpose::Scan => {
                if matches!(job.state, JobState::Starting | JobState::Searching) {
                    p.search = Search::Running(job.left.unwrap_or(SEARCH_SECS).min(SEARCH_SECS));
                }
                p.set_found(&job.found);
            }
            Purpose::PairFound(mac) => match job.state {
                JobState::Pairing => {
                    p.rows.insert(mac.clone(), RowState::Pairing);
                }
                JobState::Connecting => {
                    p.rows.insert(mac.clone(), RowState::Connecting);
                }
                _ => {}
            },
            Purpose::PairFirst(kind) => {
                if let Some(Sheet::Pair { kind: k, phase, .. }) = p.sheet.as_mut() {
                    if k == kind {
                        match job.state {
                            JobState::Starting | JobState::Searching => *phase = Phase::Search(job.left.unwrap_or(SEARCH_SECS).min(SEARCH_SECS)),
                            JobState::Pairing => *phase = Phase::Pairing(name()),
                            JobState::Connecting => *phase = Phase::Connecting(name()),
                            _ => {}
                        }
                    }
                }
            }
        }
    }

    fn bt_job_end(&mut self, purpose: Purpose, started: bool, res: Result<Job, String>) {
        if let Err(e) = &res {
            lume_core::log::line("lume-ui", &format!("bluetooth {}: {e}", purpose_name(&purpose)));
        }
        let Some(p) = self.bt.panel.as_mut() else { return };
        let state = res.as_ref().map(|j| j.state.clone()).unwrap_or(JobState::Failed(String::new()));
        match purpose {
            Purpose::Scan => {
                // a search the helper refused never ran: no "Found" section
                p.search = if started || !p.found.is_empty() { Search::Done } else { Search::Idle };
                if let Ok(j) = &res {
                    if j.state == JobState::Done {
                        p.set_found(&j.found);
                    }
                }
            }
            Purpose::PairFound(mac) => match state {
                JobState::Done => {
                    let d = res.ok().and_then(|j| j.device).or_else(|| p.device(&mac).cloned());
                    if let Some(d) = d {
                        p.add_paired(&d);
                        if p.focus == Key::Found(mac.clone()) {
                            p.focus = Key::Paired(mac);
                        }
                        self.bt_toast_linked(&d);
                    }
                    self.bt.worker.call(Op::Load);
                }
                JobState::Failed(_) => {
                    p.rows.insert(mac, RowState::Failed);
                    self.toast_key("bt_fail_toast");
                }
                _ => {
                    p.rows.remove(&mac);
                }
            },
            Purpose::PairFirst(kind) => {
                if !matches!(&p.sheet, Some(Sheet::Pair { kind: k, .. }) if *k == kind) {
                    return;
                }
                match state {
                    JobState::Done => {
                        p.sheet = None;
                        if let Some(d) = res.ok().and_then(|j| j.device) {
                            p.add_paired(&d);
                            p.focus = Key::Paired(d.mac.clone());
                            self.bt_toast_linked(&d);
                        }
                        self.bt.worker.call(Op::Load);
                    }
                    JobState::Nothing => p.sheet = Some(Sheet::Pair { kind, phase: Phase::Nothing, focus: 0 }),
                    JobState::Cancelled => p.sheet = None,
                    _ => p.sheet = Some(Sheet::Pair { kind, phase: Phase::Failed, focus: 0 }),
                }
            }
        }
    }

    /// The reconnection rows: "Reconnecting…" while the helper tries; a device that comes
    /// back is announced and the list read again.
    fn bt_reconnect(&mut self, r: Option<Reconnect>) {
        let Some(r) = r else { return };
        let Some(p) = self.bt.panel.as_mut() else { return };
        let mut back = Vec::new();
        for (mac, _, st) in &r.devices {
            match st {
                ReconnectState::Reconnecting if !r.done => {
                    p.reconnecting.insert(mac.clone());
                }
                ReconnectState::Connected => {
                    if p.reconnecting.remove(mac) {
                        back.extend(p.paired.iter().find(|d| d.mac == *mac).cloned());
                    }
                }
                _ => {
                    p.reconnecting.remove(mac);
                }
            }
        }
        if r.done {
            p.reconnecting.clear();
        }
        let reload = !back.is_empty();
        if let Some(d) = back.last() {
            self.bt_toast_linked(d);
        }
        if reload {
            self.bt.worker.call(Op::Load);
        }
    }

    /// Starts a job; a found device whose pairing it replaces loses its row state, and a
    /// replaced search ends.
    fn bt_start(&mut self, purpose: Purpose) {
        if let Some(old) = self.bt.worker.start_job(purpose) {
            if let Some(p) = self.bt.panel.as_mut() {
                match old {
                    Purpose::Scan => p.search = Search::Done,
                    Purpose::PairFound(mac) => {
                        p.rows.remove(&mac);
                    }
                    Purpose::PairFirst(_) => {}
                }
            }
        }
    }

    /// The 15 s search: the found list starts again.
    fn bt_scan(&mut self) {
        let Some(p) = self.bt.panel.as_mut() else { return };
        p.found.clear();
        p.rows.clear();
        p.search = Search::Running(SEARCH_SECS);
        self.bt_start(Purpose::Scan);
    }

    /// A on a found device: pair, trust and connect it (the search stops: BlueZ pairs better
    /// without it).
    fn bt_pair_found(&mut self, mac: String) {
        let Some(p) = self.bt.panel.as_mut() else { return };
        if matches!(p.rows.get(&mac), Some(RowState::Pairing | RowState::Connecting)) {
            return;
        }
        if matches!(p.search, Search::Running(_)) {
            p.search = Search::Done;
        }
        p.rows.insert(mac.clone(), RowState::Pairing);
        self.bt_start(Purpose::PairFound(mac));
    }

    /// "Pair headphones" / "Pair controller": the panel's search stops and the sheet opens with
    /// its own 15 s search for the first device of that kind.
    fn bt_pair_first(&mut self, kind: Kind) {
        let Some(p) = self.bt.panel.as_mut() else { return };
        if matches!(p.search, Search::Running(_)) {
            p.search = Search::Done;
        }
        p.sheet = Some(Sheet::Pair { kind, phase: Phase::Search(SEARCH_SECS), focus: 0 });
        self.bt_start(Purpose::PairFirst(kind));
    }

    /// The keys of the panel (D14: it owns the focus while entered).
    pub(super) fn bt_input(&mut self, a: Action) {
        let Some(p) = self.bt.panel.as_mut() else {
            self.panel_focus = None;
            return;
        };
        if p.sheet.is_some() {
            self.bt_sheet_input(a);
            return;
        }
        let (keys, i) = p.cur();
        let n = keys.len();
        match a {
            Action::B => self.bt_leave(),
            Action::Up => p.focus = keys[(i + n - 1) % n].clone(),
            Action::Down => p.focus = keys[(i + 1) % n].clone(),
            Action::A => self.bt_act(keys[i].clone()),
            _ => {}
        }
    }

    fn bt_act(&mut self, key: Key) {
        let Some(p) = self.bt.panel.as_mut() else { return };
        match key {
            Key::Power => {
                let Some(st) = p.status.as_mut() else {
                    // no answer yet (or no service): ask again
                    self.bt.worker.call(Op::Load);
                    return;
                };
                let on = !st.on;
                st.on = on;
                if on {
                    p.autoscan = false;
                } else {
                    // off: everything disconnects and the lists go away, no question (A again
                    // turns it back on); the helper stops its job and the reconnection
                    p.clear();
                    self.bt.worker.stop_job(false);
                    self.bt.worker.stop_watch();
                }
                self.bt.worker.call(Op::SetOn(on));
            }
            Key::Pair(kind) => self.bt_pair_first(kind),
            Key::ForgetAll => p.sheet = Some(Sheet::ForgetAll { focus: 1 }),
            Key::Scan => {
                if matches!(p.search, Search::Running(_)) {
                    p.search = Search::Done;
                    self.bt.worker.stop_job(true);
                } else {
                    self.bt_scan();
                }
            }
            Key::Paired(mac) => {
                if p.rows.get(&mac) != Some(&RowState::Connecting) && !p.reconnecting.contains(&mac) {
                    p.sheet = Some(Sheet::Device { mac, focus: 0, confirm: false });
                }
            }
            Key::Found(mac) => self.bt_pair_found(mac),
        }
    }

    /// The keys of a sheet: two options swap with ▲▼ (only ▲▼, as every confirmation), B goes
    /// back one step (a confirmation to its sheet, a sheet to the panel; on "Pair" it cancels).
    fn bt_sheet_input(&mut self, a: Action) {
        let Some(p) = self.bt.panel.as_mut() else { return };
        let Some(sheet) = p.sheet.take() else { return };
        let toggle = |f: usize| if matches!(a, Action::Up | Action::Down) { 1 - f.min(1) } else { f };
        let mut retry = None;
        p.sheet = match sheet {
            Sheet::Device { mac, focus, confirm } => match a {
                Action::Up | Action::Down => Some(Sheet::Device { mac, focus: toggle(focus), confirm }),
                Action::B if confirm => Some(Sheet::Device { mac, focus: 1, confirm: false }),
                Action::B => None,
                // Forget asks first, with Cancel focused
                Action::A if !confirm && focus == 1 => Some(Sheet::Device { mac, focus: 1, confirm: true }),
                Action::A if confirm && focus == 1 => Some(Sheet::Device { mac, focus: 1, confirm: false }),
                Action::A => {
                    if let Some(d) = p.paired.iter().find(|d| d.mac == mac).cloned() {
                        if confirm {
                            p.paired.retain(|x| x.mac != mac);
                            p.reconnecting.remove(&mac);
                            self.bt.worker.call(Op::Forget(d));
                        } else if d.connected {
                            if let Some(x) = p.paired.iter_mut().find(|x| x.mac == mac) {
                                x.connected = false;
                            }
                            self.bt.worker.call(Op::Disconnect(d));
                        } else {
                            p.rows.insert(mac, RowState::Connecting);
                            self.bt.worker.call(Op::Connect(d));
                        }
                    }
                    None
                }
                _ => Some(Sheet::Device { mac, focus, confirm }),
            },
            Sheet::ForgetAll { focus } => match a {
                Action::Up | Action::Down => Some(Sheet::ForgetAll { focus: toggle(focus) }),
                Action::A if focus == 0 => {
                    // confirmed: everything disconnected and forgotten, the focus on "Pair
                    // headphones"
                    p.paired.clear();
                    p.reconnecting.clear();
                    p.focus = Key::Pair(Kind::Headset);
                    self.bt.worker.stop_watch();
                    self.bt.worker.call(Op::ForgetAll);
                    None
                }
                Action::A | Action::B => None,
                _ => Some(Sheet::ForgetAll { focus }),
            },
            Sheet::Pair { kind, phase, focus } => {
                let fail = matches!(phase, Phase::Nothing | Phase::Failed);
                match a {
                    Action::Up | Action::Down if fail => Some(Sheet::Pair { kind, phase, focus: toggle(focus) }),
                    // Try again: the 15 s again
                    Action::A if fail && focus == 0 => {
                        retry = Some(kind);
                        None
                    }
                    // Cancel (the only option while searching) and B: stop, undo a half-done pairing
                    Action::A | Action::B => {
                        if self.bt.worker.purpose() == Some(&Purpose::PairFirst(kind)) {
                            self.bt.worker.stop_job(true);
                        }
                        None
                    }
                    _ => Some(Sheet::Pair { kind, phase, focus }),
                }
            }
        };
        if let Some(kind) = retry {
            self.bt_pair_first(kind);
        }
    }

    // ---- drawing ------------------------------------------------------------------------------

    /// The preview of the list (the item focused, the panel not entered): on or off, and who
    /// is connected.
    pub(super) fn bt_preview_texts(&self) -> (String, Option<String>) {
        let pv = &self.bt.preview;
        match &pv.status {
            Some(st) if st.on => {
                let who = if pv.connected.is_empty() { self.tr("bt_none_conn") } else { pv.connected.join(", ") };
                (self.tr("on"), Some(who))
            }
            Some(_) => (self.tr("off"), None),
            None => ("—".into(), None),
        }
    }

    /// The note at the panel's foot, by the focus.
    fn bt_note(&self, p: &Panel) -> Option<String> {
        if p.status.is_none() {
            return p.unavailable.then(|| self.tr("bt_unavailable"));
        }
        let kind_note = |k: Kind| match k {
            Kind::Controller => Some(self.tr("bt_pad_note")),
            Kind::Headset => Some(self.tr("bt_audio_note")),
            Kind::Other => None,
        };
        match &p.focus {
            Key::Power => Some(self.tr(if p.on() { "bt_on_note" } else { "bt_off_note" })),
            Key::Pair(Kind::Headset) => Some(self.tr("bt_pair_headset_note")),
            Key::Pair(_) => Some(self.tr("bt_pair_pad_note")),
            Key::ForgetAll => Some(self.tr("bt_forget_all_note")),
            Key::Scan => Some(self.tr(if matches!(p.search, Search::Running(_)) { "bt_stop_note" } else { "bt_scan_note" })),
            Key::Paired(mac) if p.reconnecting.contains(mac) => Some(self.tr("bt_reconnect_note")),
            Key::Paired(mac) | Key::Found(mac) if p.rows.get(mac) == Some(&RowState::Failed) => Some(self.tr("bt_fail_note")),
            Key::Paired(mac) | Key::Found(mac) => p.device(mac).and_then(|d| kind_note(d.kind)),
        }
    }

    /// A row's state on the right: "Connected", "Pairing…", "Connecting…", "Reconnecting…",
    /// "Failed" (in `warn` out of the focus).
    fn bt_row_state(&self, p: &Panel, d: &Device, paired: bool) -> (String, bool) {
        if paired && p.reconnecting.contains(&d.mac) {
            return (self.tr("bt_reconnecting"), false);
        }
        match p.rows.get(&d.mac) {
            Some(RowState::Pairing) => (self.tr("bt_pairing"), false),
            Some(RowState::Connecting) => (self.tr("bt_connecting"), false),
            Some(RowState::Failed) => (self.tr("bt_failed"), true),
            None if paired && d.connected => (self.tr("connected"), false),
            None => (String::new(), false),
        }
    }

    fn bt_items(p: &Panel) -> Vec<Item> {
        let mut v = vec![Item::Row(Key::Power)];
        if !p.on() {
            return v;
        }
        v.push(Item::Row(Key::Pair(Kind::Headset)));
        v.push(Item::Row(Key::Pair(Kind::Controller)));
        if !p.paired.is_empty() {
            v.push(Item::Label("bt_paired"));
            v.extend(p.paired.iter().map(|d| Item::Row(Key::Paired(d.mac.clone()))));
        }
        v.push(Item::Row(Key::Scan));
        if let Search::Running(left) = p.search {
            v.push(Item::Bar((SEARCH_SECS.saturating_sub(left)) * 10000 / SEARCH_SECS));
        }
        if p.search != Search::Idle || !p.found.is_empty() {
            v.push(Item::Label("bt_found"));
            if p.found.is_empty() {
                v.push(Item::Empty(if matches!(p.search, Search::Running(_)) { "bt_wait" } else { "bt_none" }));
            }
            v.extend(p.found.iter().map(|d| Item::Row(Key::Found(d.mac.clone()))));
        }
        if !p.paired.is_empty() {
            v.push(Item::Row(Key::ForgetAll));
        }
        v
    }

    fn bt_icon_key(kind: Kind) -> &'static str {
        match kind {
            Kind::Headset => "@bt_headset",
            Kind::Controller => "@bt_controller",
            Kind::Other => "@bt_other",
        }
    }

    /// The open panel in the Settings' right column (ruler of 2026-12-01 in
    /// `design-das-telas.md`, with lume-ui's panel lines: the list's item size, 1.669 em tall
    /// every 1.769 em, the text 1.05 em, 0.84 em in): from 2.34 em under the panel's top the
    /// switch, the two "Pair" rows with their icon, "PAIRED" (0.85 of the text, bold, upper
    /// case, muted, 0.35 em of its size above), the paired devices, the search with its 0.55 em
    /// bar 0.2 em under it (0.3 em in from each side), "FOUND" and its devices, and "Forget all
    /// devices" 0.35 em apart as a section; the note at the foot (0.6 em from the panel's
    /// bottom, muted, the lines' size); the list scrolls only as far as the focus needs.
    pub(super) fn draw_bt_panel(&mut self, c: &mut dyn Canvas, inner: Rect, y0: f32) {
        let Some(mut p) = self.bt.panel.take() else { return };
        let th = self.theme.clone();
        let (w, _) = c.size();
        let em = w as f32 / 40.0;
        let ef = |v: f32| v * em;
        let e = |v: f32| (v * em).round() as i32;
        let (line_h, gap, px) = (ef(1.669), ef(1.769 - 1.669), ef(1.05));
        let (pad_x, pad_y) = (e(0.84), e(0.21));
        p.cur();
        // the note first: its lines decide where the list ends
        let note_w = inner.w - 2 * pad_x;
        let lines = self.bt_note(&p).map(|n| super::wrap(c, &n, px, note_w)).unwrap_or_default();
        let nline = px * 1.3;
        let foot = inner.bottom() as f32 - ef(0.6);
        let note_top = foot - lines.len() as f32 * nline;
        for (i, l) in lines.iter().enumerate() {
            let ly = (note_top + i as f32 * nline + (nline - px * 1.172) / 2.0).round() as i32;
            c.text(l, inner.x + pad_x, ly, px, th.color("muted"), Align::Left, note_w);
        }
        let list_bottom = if lines.is_empty() { foot } else { note_top - ef(0.45) };
        // the items' places from the list's top
        let lpx = px * 0.85;
        let items = Self::bt_items(&p);
        let mut placed: Vec<(f32, f32)> = Vec::with_capacity(items.len());
        let mut y = 0.0f32;
        for it in &items {
            let (margin, h) = match it {
                Item::Row(Key::ForgetAll) => (ef(0.35), line_h),
                Item::Row(_) => (0.0, line_h),
                Item::Label(_) => (lpx * 0.35, lpx * 1.4),
                Item::Bar(_) => (ef(0.2), ef(0.55) + ef(0.1)),
                Item::Empty(_) => (0.0, px * 1.172 + ef(0.24)),
            };
            y += margin;
            placed.push((y, h));
            y += h + gap;
        }
        let content = (y - gap).max(0.0);
        let area = (list_bottom - y0).max(line_h);
        // scrolled only as far as needed to show the focused row whole
        if let Some(k) = items.iter().position(|it| matches!(it, Item::Row(k) if *k == p.focus)) {
            let (top, h) = placed[k];
            if top < p.scroll {
                p.scroll = top;
            } else if top + h > p.scroll + area {
                p.scroll = top + h - area;
            }
        }
        p.scroll = p.scroll.clamp(0.0, (content - area).max(0.0));
        let clip = Rect::new(inner.x, y0.round() as i32, inner.w, (y0 + area).round() as i32 - y0.round() as i32);
        c.set_clip(Some(clip));
        let accent = th.color("accent");
        for (it, (top, h)) in items.iter().zip(&placed) {
            let ry = y0 + top - p.scroll;
            if ry + h <= y0 || ry >= y0 + area {
                continue;
            }
            let r = Rect::new(inner.x, ry.round() as i32, inner.w, (ry + h).round() as i32 - ry.round() as i32);
            match it {
                Item::Label(key) => {
                    let ty = (ry + (h - lpx * 1.172) / 2.0).round() as i32;
                    c.text_bold(&self.tr(key).to_uppercase(), inner.x + pad_x, ty, lpx, th.color("muted"), Align::Left, inner.w - 2 * pad_x);
                }
                Item::Empty(key) => {
                    c.text(&self.tr(key), inner.x + pad_x, r.y + e(0.12), px, th.color("muted"), Align::Left, inner.w - 2 * pad_x);
                }
                Item::Bar(share) => {
                    let bar = Rect::new(inner.x + e(0.3), ry.round() as i32, inner.w - 2 * e(0.3), e(0.55));
                    self.draw_level_bar(c, bar, *share);
                }
                Item::Row(key) => {
                    let sel = *key == p.focus;
                    if sel {
                        c.fill(r, r.h / 2, th.color("sel_bg"));
                    }
                    let fg = th.color(if sel { "sel_fg" } else { "fg" });
                    let ty = r.y + pad_y;
                    // the label, the icon (its kind) and the value on the right
                    let (label, icon, value, bad): (String, Option<Kind>, String, bool) = match key {
                        Key::Power => {
                            let v = match &p.status {
                                Some(st) => self.tr(if st.on { "on" } else { "off" }),
                                None => "—".into(),
                            };
                            (self.tr("bluetooth"), None, v, false)
                        }
                        Key::Pair(k) => (self.tr(if *k == Kind::Headset { "bt_pair_headset" } else { "bt_pair_pad" }), Some(*k), String::new(), false),
                        Key::Scan => match p.search {
                            Search::Running(left) => (self.tr("bt_scanning"), None, format!("{left} s"), false),
                            _ => (self.tr("bt_scan"), None, String::new(), false),
                        },
                        Key::ForgetAll => (self.tr("bt_forget_all"), None, String::new(), false),
                        Key::Paired(mac) | Key::Found(mac) => {
                            let paired = matches!(key, Key::Paired(_));
                            match p.device(mac).cloned() {
                                Some(d) => {
                                    let (v, bad) = self.bt_row_state(&p, &d, paired);
                                    (shown_name(&d), Some(d.kind), v, bad)
                                }
                                None => (mac.clone(), Some(Kind::Other), String::new(), false),
                            }
                        }
                    };
                    let vcol = if sel {
                        fg
                    } else if bad {
                        th.color("warn")
                    } else {
                        th.color("muted")
                    };
                    let vw = if value.is_empty() { 0 } else { c.text_width(&value, px) };
                    if vw > 0 {
                        c.text(&value, r.right() - pad_x, ty, px, vcol, Align::Right, vw + 1);
                    }
                    let mut tx = r.x + pad_x;
                    if let Some(k) = icon {
                        let d = e(1.25);
                        if let Some((t, _)) = self.symbol(c, Self::bt_icon_key(k)) {
                            c.draw_mask(t, Rect::new(tx, r.y + (r.h - d) / 2, d, d), if sel { fg } else { accent });
                        }
                        tx += d + e(0.5);
                    }
                    let room = r.right() - pad_x - tx - if vw > 0 { vw + e(0.8) } else { 0 };
                    c.text(&label, tx, ty, px, fg, Align::Left, room);
                }
            }
        }
        c.set_clip(None);
        self.bt.panel = Some(p);
    }

    /// The footer of the open panel, by what has the focus.
    pub(super) fn bt_hints(&self) -> Vec<(&'static str, String)> {
        let nav = (NAV_UD, self.tr("hint_navigate"));
        let sel = ("A", self.tr("hint_select"));
        match self.bt.panel.as_ref().and_then(|p| p.sheet.as_ref()) {
            Some(Sheet::Pair { phase, .. }) if !matches!(phase, Phase::Nothing | Phase::Failed) => vec![sel, ("B", self.tr("hint_close"))],
            Some(Sheet::Pair { .. }) => vec![nav, sel, ("B", self.tr("hint_close"))],
            Some(_) => vec![nav, sel, ("B", self.tr("hint_back"))],
            None => vec![nav, sel, ("B", self.tr("hint_back"))],
        }
    }

    /// The sheet over the panel (ruler of 2026-12-01): centered, 30 em wide at most,
    /// `panel_bg`, 0.9 em of padding, over the `overlay`; a device's (and the "Pair" sheet's)
    /// icon 3.6 em in the accent in a 6 em column in place of a cover; the title 1.75 em bold
    /// (line 1.15); the blocks 1.2 em from 2.1875 em under the title's top (lines of 1.25);
    /// the options 2.45 em each, the label 1.25 em at (1 em, 0.475 em), the focused one a
    /// `sel_bg` pill. The confirmations have no column: the affirmative on top, Cancel below
    /// with the focus.
    pub(super) fn draw_bt_sheet(&mut self, c: &mut dyn Canvas, w: i32, h: i32) {
        let Some(p) = self.bt.panel.as_ref() else { return };
        let Some(sheet) = p.sheet.clone() else { return };
        let missing = || Device { mac: String::new(), kind: Kind::Other, name: String::new(), connected: false };
        // (column icon, title, blocks, options, focus, the note under the options)
        let (cover, title, parts, options, focus, note): (Option<Kind>, String, Vec<Part>, Vec<String>, usize, Option<String>) = match &sheet {
            Sheet::Device { mac, focus, confirm: false } => {
                let d = p.paired.iter().find(|d| d.mac == *mac).cloned().unwrap_or_else(missing);
                let kind = self.tr(match d.kind {
                    Kind::Headset => "bt_headset",
                    Kind::Controller => "bt_controller",
                    Kind::Other => "bt_other",
                });
                let sub = if d.connected { format!("{kind} · {}", self.tr("connected")) } else { kind };
                let first = self.tr(if d.connected { "bt_disconnect" } else { "bt_connect" });
                let note = (d.kind == Kind::Controller).then(|| self.tr("bt_pad_note"));
                (Some(d.kind), shown_name(&d), vec![Part::Sub(sub)], vec![first, self.tr("bt_forget")], *focus, note)
            }
            Sheet::Device { mac, focus, confirm: true } => {
                let d = p.paired.iter().find(|d| d.mac == *mac).cloned().unwrap_or_else(missing);
                (None, self.texts.n("bt_forget_title", shown_name(&d)), vec![Part::Sub(self.tr("bt_forget_ask"))], vec![self.tr("bt_forget"), self.tr("cancel")], *focus, None)
            }
            Sheet::ForgetAll { focus } => {
                let ask = self.texts.n("bt_forget_all_ask", p.paired.len());
                (None, self.tr("bt_forget_all"), vec![Part::Sub(ask)], vec![self.tr("bt_forget_all_yes"), self.tr("cancel")], *focus, None)
            }
            Sheet::Pair { kind, phase, focus } => {
                let headset = *kind == Kind::Headset;
                let mut parts = vec![
                    Part::Step(self.tr(if headset { "bt_pm_step_headset" } else { "bt_pm_step_pad" })),
                    Part::How(self.tr(if headset { "bt_pm_how_headset" } else { "bt_pm_how_pad" })),
                ];
                let fail = matches!(phase, Phase::Nothing | Phase::Failed);
                match phase {
                    Phase::Search(left) => {
                        parts.push(Part::Status(self.tr("bt_scanning"), format!("{left} s")));
                        parts.push(Part::Bar(SEARCH_SECS.saturating_sub(*left) * 10000 / SEARCH_SECS));
                    }
                    Phase::Pairing(name) => parts.push(Part::Status(name.clone(), self.tr("bt_pairing"))),
                    Phase::Connecting(name) => parts.push(Part::Status(name.clone(), self.tr("bt_connecting"))),
                    Phase::Nothing => parts.push(Part::Warn(self.tr("bt_pm_none"))),
                    Phase::Failed => parts.push(Part::Warn(self.tr("bt_fail_note"))),
                }
                let options = if fail { vec![self.tr("bt_retry"), self.tr("cancel")] } else { vec![self.tr("cancel")] };
                let title = self.tr(if headset { "bt_pair_headset" } else { "bt_pair_pad" });
                (Some(*kind), title, parts, options, if fail { *focus } else { 0 }, None)
            }
        };
        let th = self.theme.clone();
        let em = w as f32 / 40.0;
        let ef = |v: f32| v * em;
        let r_ = |x: f32, y: f32, rw: f32, rh: f32| Rect::new(x.round() as i32, y.round() as i32, (x + rw).round() as i32 - x.round() as i32, (y + rh).round() as i32 - y.round() as i32);
        let (pad, row_h, spx, sline) = (ef(0.9), ef(2.45), ef(1.2), ef(1.2) * 1.25);
        let sw = (w as f32 * 0.94).min(ef(30.0));
        let sx = (w as f32 - sw) / 2.0;
        let col_w = if cover.is_some() { ef(6.0) } else { 0.0 };
        let bx = sx + pad + if cover.is_some() { col_w + pad } else { 0.0 };
        let bw = sx + sw - pad - bx;
        // the blocks' lines and places, from the title's top
        let mut laid: Vec<(f32, Vec<String>, &Part)> = Vec::new();
        let mut y = ef(2.1875);
        let mut first = true;
        for part in &parts {
            let margin = match part {
                _ if first => 0.0,
                Part::How(_) | Part::Bar(_) => ef(0.3),
                _ => ef(0.72),
            };
            first = false;
            y += margin;
            let lines = match part {
                Part::Sub(t) | Part::Step(t) | Part::How(t) | Part::Warn(t) => super::wrap(c, t, spx, bw as i32),
                Part::Status(..) => vec![String::new()],
                Part::Bar(_) => Vec::new(),
            };
            laid.push((y, lines.clone(), part));
            y += match part {
                Part::Bar(_) => ef(0.55) + ef(0.12),
                _ => lines.len() as f32 * sline,
            };
        }
        let pair_sheet = matches!(sheet, Sheet::Pair { .. });
        let opts_y = y + if pair_sheet { ef(0.625) } else { ef(0.72) };
        let mut body_h = opts_y + options.len() as f32 * row_h;
        let note_lines = note.as_ref().map(|n| super::wrap(c, n, spx, bw as i32)).unwrap_or_default();
        if !note_lines.is_empty() {
            body_h += ef(0.6) + note_lines.len() as f32 * sline;
        }
        let sh = body_h + 2.0 * pad;
        let sy = ((h as f32 - sh) / 2.0).max(0.0);
        let by = sy + pad;
        c.fill(Rect::new(0, 0, w, h), 0, th.color("overlay"));
        c.fill(r_(sx, sy, sw, sh), th.em("radius_panel", w), th.color("panel_bg"));
        if let Some(k) = cover {
            let col = r_(sx + pad, by, col_w, body_h);
            c.fill(col, th.em("radius_tile", w), th.color("tile_bg_opaque"));
            let d = ef(3.6).round() as i32;
            if let Some((t, _)) = self.symbol(c, Self::bt_icon_key(k)) {
                c.draw_mask(t, Rect::new(col.x + (col.w - d) / 2, col.y + (col.h - d) / 2, d, d), th.color("accent"));
            }
        }
        let (fg, muted) = (th.color("fg"), th.color("muted"));
        c.text_bold(&title, bx.round() as i32, by.round() as i32, ef(1.75), fg, Align::Left, bw as i32);
        let line_y = |top: f32, i: usize| (by + top + i as f32 * sline + (sline - spx * 1.172) / 2.0).round() as i32;
        for (top, lines, part) in &laid {
            match part {
                Part::Bar(share) => self.draw_level_bar(c, r_(bx, by + top, bw, ef(0.55)), *share),
                Part::Status(left, right) => {
                    let rw = c.text_width(right, spx);
                    c.text(right, (bx + bw).round() as i32, line_y(*top, 0), spx, fg, Align::Right, rw + 1);
                    c.text(left, bx.round() as i32, line_y(*top, 0), spx, fg, Align::Left, bw as i32 - rw - ef(0.8) as i32);
                }
                _ => {
                    let col = match part {
                        Part::Step(_) => fg,
                        Part::Warn(_) => th.color("warn"),
                        _ => muted,
                    };
                    for (i, l) in lines.iter().enumerate() {
                        if matches!(part, Part::Step(_)) {
                            c.text_medium(l, bx.round() as i32, line_y(*top, i), spx, col, Align::Left, bw as i32);
                        } else {
                            c.text(l, bx.round() as i32, line_y(*top, i), spx, col, Align::Left, bw as i32);
                        }
                    }
                }
            }
        }
        for (i, label) in options.iter().enumerate() {
            let rr = r_(bx, by + opts_y + i as f32 * row_h, bw, row_h);
            let sel = i == focus;
            if sel {
                c.fill(rr, rr.h / 2, th.color("sel_bg"));
            }
            let col = if sel { th.color("sel_fg") } else { fg };
            c.text(label, rr.x + ef(1.0).round() as i32, rr.y + ef(0.475).round() as i32, ef(1.25), col, Align::Left, rr.w - 2 * ef(1.0).round() as i32);
        }
        let note_top = opts_y + options.len() as f32 * row_h + ef(0.6);
        for (i, l) in note_lines.iter().enumerate() {
            c.text(l, bx.round() as i32, line_y(note_top, i), spx, muted, Align::Left, bw as i32);
        }
    }
}

fn op_name(op: &Op) -> &'static str {
    match op {
        Op::Load => "status",
        Op::SetOn(true) => "on",
        Op::SetOn(false) => "off",
        Op::Connect(_) => "connect",
        Op::Disconnect(_) => "disconnect",
        Op::Forget(_) => "forget",
        Op::ForgetAll => "forget-all",
    }
}

/// A job's name for the log (no address nor name of a device: docs/LOGS.md).
fn purpose_name(p: &Purpose) -> &'static str {
    match p {
        Purpose::Scan => "scan",
        Purpose::PairFound(_) => "pair",
        Purpose::PairFirst(_) => "pair-first",
    }
}
