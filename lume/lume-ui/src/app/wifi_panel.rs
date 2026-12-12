//! The Wi-Fi panel of the Settings and the password keyboard (launcher-adjustments 6.3), as
//! the approved prototype 6.1 with its revision of 2026-12-01 (`design-das-telas.md`, "Wi-Fi
//! nas Configurações e teclado da senha"; `prototipo/src/wifi.js`).
//!
//! Every call to the system goes through [`lume_core::wifi::Wifi`] in a thread of its own
//! ([`lume_core::wifi::in_thread`], [`lume_core::wifi::wps_run`]): the render loop only polls
//! the answers on its ticks (`wait` asks for one every 50 ms while a call is out) and gives up
//! on a call past its time limit, so the screen never waits for the network. The scan runs
//! only on demand: when the panel is entered and from "Scan for networks". The card files
//! (`ROMS/system/network/*.txt`) are read when the panel is entered, after the Wi-Fi is turned
//! on and from "Read the card now".
//!
//! The password is visible while typed (Select hides it), lives in a buffer wiped when
//! dropped, goes to the backend only as a [`Secret`] and is never logged.

use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::mpsc::{Receiver, TryRecvError};
use std::sync::Arc;
use std::time::{Duration, Instant};

use lume_core::wifi::{self, BadCardFile, CardFileError, ConnectResult, ImportResult, Network, Secret, Status, Timeouts, Wifi, WifiError, WpsFail, WpsState, WPS_SECONDS};

use super::{back_icon, triangle, wrap, App, Dir, NAV_UD};
use crate::canvas::{Align, Canvas, Color, Rect};
use crate::input::{Action, KeyPress, KEY_BACKSPACE, KEY_ENTER, KEY_ESC, KEY_KPENTER};
use crate::system::SystemAdapter;

/// Shortest and longest WPA passphrase the keyboard takes (8 to 63 printable characters).
pub const PASS_MIN: usize = 8;
pub const PASS_MAX: usize = 63;
/// The field shows the last characters, with "…" before them.
const SHOW_TAIL: usize = 22;

/// The keyboard's layers: lower case (upper case with ⇧) and symbols, the last row the same in
/// both; the 95 printable ASCII characters are all reachable.
const ROWS_ABC: [&str; 4] = ["1234567890", "qwertyuiop", "asdfghjkl", "zxcvbnm"];
// (the double quote as \u{22}: the i18n test splits the sources at quotes)
const ROWS_SYM: [&str; 4] = ["1234567890", "!@#$%^&*()~", "-_=+[]{}\\|`", ";:'\u{22},.<>/?"];

/// The keys of the last row.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum LastKey {
    Shift,
    Sym,
    Space,
    Back,
    Ok,
}

const LAST: [LastKey; 5] = [LastKey::Shift, LastKey::Sym, LastKey::Space, LastKey::Back, LastKey::Ok];

/// A focusable line of the panel; the focus follows the item, not the position.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum WItem {
    Toggle,
    /// the connected (or connecting) network
    Current(Vec<u8>),
    Saved(Vec<u8>),
    Near(Vec<u8>),
    Scan,
    Wps,
    Card,
    /// SSH over Wi-Fi (D18): the switch, then "Generate a new code" while it is on
    Ssh,
    SshNew,
    ForgetAll,
}

/// The sheets over the panel.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum WSheet {
    /// Connect (or Disconnect for the connected one), Forget: narrow, from the first option
    Actions { ssid: Vec<u8>, current: bool },
    /// "Forget network X": Forget on top, Cancel below and focused
    Forget(Vec<u8>),
    /// "Wrong password": Try again on top, Cancel below and focused
    Wrong(Vec<u8>),
    /// "Forget all networks?" with the number of saved ones: Forget all on top, Cancel focused
    ForgetAll(usize),
    /// "Add from the card": Read the card now (focused), Close
    Card,
    /// the WPS countdown: Cancel, the one option
    Wps,
    /// the WPS ended without a network: Try again on top, Cancel below and focused
    WpsFail { refused: bool },
}

impl WSheet {
    fn options(&self) -> usize {
        match self {
            WSheet::Wps => 1,
            _ => 2,
        }
    }
}

/// A password being typed: its bytes are wiped when it is dropped (the buffer is made once at
/// its largest size, so it never moves and leaves a copy behind).
pub struct Typed(String);

impl Default for Typed {
    fn default() -> Typed {
        Typed(String::with_capacity(PASS_MAX + 1))
    }
}

impl Typed {
    pub fn as_str(&self) -> &str {
        &self.0
    }

    pub fn len(&self) -> usize {
        self.0.len()
    }

    pub fn is_empty(&self) -> bool {
        self.0.is_empty()
    }

    fn push(&mut self, ch: char) {
        if (' '..='~').contains(&ch) && self.0.len() < PASS_MAX {
            self.0.push(ch);
        }
    }

    fn pop(&mut self) {
        if self.0.pop().is_some() {
            // the removed byte stays in the buffer's spare room: zero it
            // SAFETY: the byte at `len` was the one just popped (ASCII only), inside the capacity
            unsafe {
                let v = self.0.as_mut_vec();
                std::ptr::write_volatile(v.as_mut_ptr().add(v.len()), 0);
            }
        }
    }

    fn secret(&self) -> Secret {
        Secret::new(self.0.clone())
    }

    fn copy(&self) -> Typed {
        let mut t = Typed::default();
        t.0.push_str(&self.0);
        t
    }
}

impl Drop for Typed {
    fn drop(&mut self) {
        // zero bytes are valid UTF-8, so the String stays valid while it is wiped
        unsafe { self.0.as_bytes_mut() }.iter_mut().for_each(|b| unsafe { std::ptr::write_volatile(b, 0) });
    }
}

/// The password keyboard (full screen).
pub struct PassKb {
    pub ssid: Vec<u8>,
    text: Typed,
    pub row: usize,
    pub col: usize,
    pub upper: bool,
    pub sym: bool,
    /// the password in text (the default since 2026-12-01) or as dots (Select)
    pub show: bool,
}

impl PassKb {
    fn new(ssid: Vec<u8>, text: Typed) -> PassKb {
        PassKb { ssid, text, row: 1, col: 0, upper: false, sym: false, show: true }
    }

    pub fn typed(&self) -> &str {
        self.text.as_str()
    }

    fn rows(&self) -> [&'static str; 4] {
        if self.sym {
            ROWS_SYM
        } else {
            ROWS_ABC
        }
    }

    fn row_len(&self, r: usize) -> usize {
        if r < 4 {
            self.rows()[r].chars().count()
        } else {
            LAST.len()
        }
    }

    /// The character key at (row, col) as it types (upper case with ⇧), or None for the last row.
    fn char_at(&self, r: usize, c: usize) -> Option<char> {
        let ch = self.rows().get(r)?.chars().nth(c)?;
        Some(if self.upper && !self.sym { ch.to_ascii_uppercase() } else { ch })
    }
}

/// A call to the backend and the data its answer comes with.
enum Out {
    State(wifi::Result<Status>, wifi::Result<Vec<Vec<u8>>>),
    Scan(wifi::Result<Vec<Network>>),
    Connect(Vec<u8>, wifi::Result<ConnectResult>),
    Radio(bool, wifi::Result<()>),
    Disconnect(Vec<u8>, wifi::Result<()>),
    Forget(wifi::Result<()>),
    ForgetAll(wifi::Result<u32>),
    Import(bool, wifi::Result<ImportResult>),
    Wps(wifi::Result<WpsState>),
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Job {
    State,
    Scan,
    Connect,
    Radio,
    Disconnect,
    Forget,
    ForgetAll,
    Import,
    Wps,
}

impl Job {
    fn name(self) -> &'static str {
        match self {
            Job::State => "status",
            Job::Scan => "scan",
            Job::Connect => "connect",
            Job::Radio => "radio",
            Job::Disconnect => "disconnect",
            Job::Forget => "forget",
            Job::ForgetAll => "forget-all",
            Job::Import => "import",
            Job::Wps => "wps",
        }
    }

    /// How long the screen waits for the answer: the client's own time for that call
    /// (`Timeouts`), plus a margin; the thread is bounded by the client itself.
    fn limit(self) -> Duration {
        let t = Timeouts::default();
        let margin = Duration::from_secs(5);
        margin
            + match self {
                Job::State => t.quick * 2,
                Job::Scan => t.scan + t.quick,
                Job::Connect => t.connect,
                Job::Import => t.import,
                Job::Wps => Duration::from_secs(u64::from(WPS_SECONDS) + 30) + t.quick * 3,
                Job::Radio | Job::Disconnect | Job::Forget | Job::ForgetAll => t.quick,
            }
    }
}

struct Pending {
    job: Job,
    ssid: Vec<u8>,
    flag: bool,
    rx: Receiver<Out>,
    deadline: Instant,
}

impl Pending {
    /// The answer of a call that gave no answer in time (or whose thread died).
    fn timed_out(&self) -> Out {
        let e = || WifiError::Timeout;
        let s = self.ssid.clone();
        match self.job {
            Job::State => Out::State(Err(e()), Err(e())),
            Job::Scan => Out::Scan(Err(e())),
            Job::Connect => Out::Connect(s, Err(e())),
            Job::Radio => Out::Radio(self.flag, Err(e())),
            Job::Disconnect => Out::Disconnect(s, Err(e())),
            Job::Forget => Out::Forget(Err(e())),
            Job::ForgetAll => Out::ForgetAll(Err(e())),
            Job::Import => Out::Import(self.flag, Err(e())),
            Job::Wps => Out::Wps(Err(e())),
        }
    }
}

/// The panel's state, kept while the launcher runs (the lists stay between visits).
pub struct WifiUi {
    backend: Arc<dyn Wifi>,
    /// one time limit for every call (the tests), in place of [`Job::limit`]
    limit: Option<Duration>,
    /// how often the WPS thread asks for the job's state
    wps_poll: Duration,
    status: Option<Status>,
    /// the last status call failed (no service, or no answer)
    service_down: bool,
    saved: Vec<Vec<u8>>,
    near: Vec<Network>,
    scanned: bool,
    scanning: bool,
    connecting: Option<Vec<u8>>,
    /// the password of the connection in flight, for "Try again"
    connect_pass: Option<Typed>,
    focus: WItem,
    /// the focused line's place, kept when its item goes away (the list changed under it)
    focus_i: usize,
    scroll: f32,
    sheet: Option<(WSheet, usize)>,
    retry_pass: Option<Typed>,
    kb: Option<PassKb>,
    /// the WPS in flight: when it started and its cancel flag
    wps: Option<(Instant, Arc<AtomicBool>)>,
    card_err: Option<BadCardFile>,
    jobs: Vec<Pending>,
}

impl WifiUi {
    pub fn new(backend: Arc<dyn Wifi>) -> WifiUi {
        WifiUi {
            backend,
            limit: None,
            wps_poll: Duration::from_secs(1),
            status: None,
            service_down: false,
            saved: Vec::new(),
            near: Vec::new(),
            scanned: false,
            scanning: false,
            connecting: None,
            connect_pass: None,
            focus: WItem::Toggle,
            focus_i: 0,
            scroll: 0.0,
            sheet: None,
            retry_pass: None,
            kb: None,
            wps: None,
            card_err: None,
            jobs: Vec::new(),
        }
    }

    fn pending(&self, job: Job) -> bool {
        self.jobs.iter().any(|p| p.job == job)
    }

    fn on(&self) -> bool {
        self.status.as_ref().is_some_and(|s| s.radio_on)
    }

    /// The connected network (by the status), unless a connection is in flight.
    fn current(&self) -> Option<Vec<u8>> {
        if let Some(s) = &self.connecting {
            return Some(s.clone());
        }
        let st = self.status.as_ref()?;
        (st.state == wifi::State::Connected).then(|| st.ssid.clone()).flatten()
    }

    /// The signal of a network by the last scan (None: not seen by it).
    fn seen(&self, ssid: &[u8]) -> Option<&Network> {
        self.near.iter().find(|n| n.ssid == ssid)
    }

    fn cancel_wps(&mut self) {
        if let Some((_, flag)) = self.wps.take() {
            flag.store(true, Ordering::Relaxed);
        }
    }
}

/// What the panel's body holds, top to bottom.
enum Entry {
    /// a section's name (muted)
    Label(String),
    Row(WItem),
    /// the connected network: its name and signal, the address below
    Current(Vec<u8>),
    /// a muted line in place of a list ("Scanning…", "No networks found.")
    Msg(String),
    /// a line that is only read: a muted label and its value (the SSH command and code)
    Info(String, String),
    /// a note (muted, broken into lines)
    Note(String),
    Gap(f32),
}

/// A part of a sheet's body, under the title.
enum Block {
    /// muted 1.2 em lines
    Sub(String),
    /// lines on a box (the folder and the file's two lines)
    Code(Vec<String>),
    /// a 0.9 em muted note
    Note(String),
    /// a 0.9 em line in the `warn` color
    Err(String),
    /// "Waiting for the router…", the seconds left on the right and the progress bar
    Wait { label: String, count: String, share: f32 },
}

impl<S: SystemAdapter> App<S> {
    // ---- backend and calls ----

    /// The Wi-Fi backend: the `lume-netd` client on the console, the fake in the tests.
    pub fn set_wifi_backend(&mut self, b: Arc<dyn Wifi>) {
        self.wifi = WifiUi::new(b);
    }

    /// One time limit for every Wi-Fi call (the tests; the default is each call's own).
    pub fn set_wifi_limit(&mut self, d: Duration) {
        self.wifi.limit = Some(d);
    }

    /// How often the WPS asks the service for its state (1 s; the tests make it shorter).
    pub fn set_wifi_wps_poll(&mut self, d: Duration) {
        self.wifi.wps_poll = d;
    }

    /// A Wi-Fi call is out (its answer is polled on the ticks).
    pub fn wifi_busy(&self) -> bool {
        !self.wifi.jobs.is_empty()
    }

    pub fn wifi_focus(&self) -> &WItem {
        &self.wifi.focus
    }

    pub fn wifi_sheet(&self) -> Option<(&WSheet, usize)> {
        self.wifi.sheet.as_ref().map(|(s, f)| (s, *f))
    }

    pub fn wifi_kb(&self) -> Option<&PassKb> {
        self.wifi.kb.as_ref()
    }

    /// The panel's scanning state (a scan in flight).
    pub fn wifi_scanning(&self) -> bool {
        self.wifi.scanning
    }

    fn spawn(&mut self, job: Job, ssid: Vec<u8>, flag: bool, f: impl FnOnce(&dyn Wifi) -> Out + Send + 'static) {
        let b = self.wifi.backend.clone();
        let rx = wifi::in_thread(move || f(&*b));
        let deadline = Instant::now() + self.wifi.limit.unwrap_or_else(|| job.limit());
        self.wifi.jobs.push(Pending { job, ssid, flag, rx, deadline });
    }

    /// The status and the saved networks, again (one call at a time).
    pub(super) fn wifi_refresh(&mut self) {
        if !self.wifi.pending(Job::State) {
            self.spawn(Job::State, Vec::new(), false, |w| Out::State(w.status(), w.saved()));
        }
    }

    fn wifi_scan(&mut self) {
        if self.wifi.scanning {
            return;
        }
        self.wifi.scanning = true;
        self.spawn(Job::Scan, Vec::new(), false, |w| Out::Scan(w.scan()));
    }

    fn wifi_import(&mut self, manual: bool) {
        if !self.wifi.pending(Job::Import) {
            self.spawn(Job::Import, Vec::new(), manual, move |w| Out::Import(manual, w.import_card()));
        }
    }

    fn wifi_connect(&mut self, ssid: Vec<u8>, pass: Option<Typed>) {
        if self.wifi.connecting.is_some() {
            return;
        }
        self.wifi.connecting = Some(ssid.clone());
        self.wifi.focus = WItem::Current(ssid.clone());
        let psk = pass.as_ref().map(Typed::secret);
        self.wifi.connect_pass = pass;
        let s = ssid.clone();
        self.spawn(Job::Connect, ssid, false, move |w| Out::Connect(s.clone(), w.connect(&s, psk)));
    }

    /// Turns the radio on or off: off hides the lists at once and stops a WPS; on, the
    /// answer starts a scan and the card's import.
    fn wifi_set_on(&mut self, on: bool) {
        if let Some(st) = self.wifi.status.as_mut() {
            st.radio_on = on;
        }
        if !on {
            self.wifi.cancel_wps();
            self.wifi.near.clear();
            self.wifi.scanned = false;
            self.wifi.focus = WItem::Toggle;
        }
        self.spawn(Job::Radio, Vec::new(), on, move |w| Out::Radio(on, w.set_on(on)));
    }

    fn wifi_start_wps(&mut self) {
        // a WPS still ending (cancelled a moment ago) is left to end first
        if self.wifi.pending(Job::Wps) {
            return;
        }
        let flag = Arc::new(AtomicBool::new(false));
        self.wifi.wps = Some((Instant::now(), flag.clone()));
        self.wifi.sheet = Some((WSheet::Wps, 0));
        let poll = self.wifi.wps_poll;
        self.spawn(Job::Wps, Vec::new(), false, move |w| Out::Wps(wifi::wps_run(w, &flag, poll, &mut |_| {})));
    }

    /// Takes the answers that came (and gives up on the calls past their time); true when
    /// the screen changed.
    pub(super) fn wifi_poll(&mut self, now: Instant) -> bool {
        let mut changed = false;
        let mut i = 0;
        while i < self.wifi.jobs.len() {
            let p = &self.wifi.jobs[i];
            let out = match p.rx.try_recv() {
                Ok(out) => Some(out),
                Err(TryRecvError::Empty) if now < p.deadline => None,
                Err(e) => {
                    // no answer in time (or the thread died): the call is given up; the client
                    // withdraws a request not taken yet
                    let why = if e == TryRecvError::Empty { "no answer in time" } else { "call lost" };
                    lume_core::log::line("lume-ui", &format!("wifi {}: {why}", p.job.name()));
                    Some(p.timed_out())
                }
            };
            match out {
                Some(out) => {
                    self.wifi.jobs.remove(i);
                    self.wifi_answer(out);
                    changed = true;
                }
                None => i += 1,
            }
        }
        // the WPS countdown: a new second is a new frame
        changed || matches!(self.wifi.sheet, Some((WSheet::Wps, _)))
    }

    /// How long the loop may sleep for the Wi-Fi: the answers are polled every 50 ms; the WPS
    /// countdown wants the next second.
    pub(super) fn wifi_wait(&self) -> Option<Duration> {
        let mut w = (!self.wifi.jobs.is_empty()).then_some(Duration::from_millis(50));
        if let (Some((WSheet::Wps, _)), Some((start, _))) = (&self.wifi.sheet, &self.wifi.wps) {
            let into = start.elapsed().as_millis() as u64 % 1000;
            let next = Duration::from_millis(1000 - into);
            w = Some(w.map_or(next, |x| x.min(next)));
        }
        w
    }

    fn wifi_toast(&mut self, text: String) {
        self.toast = Some((text, Instant::now() + super::TOAST));
    }

    /// One answer of the backend.
    fn wifi_answer(&mut self, out: Out) {
        let name = |s: &[u8]| wifi::ssid_name(s);
        match out {
            Out::State(st, saved) => {
                match st {
                    Ok(st) => {
                        self.wifi.status = Some(st);
                        self.wifi.service_down = false;
                    }
                    Err(e) => {
                        if !self.wifi.service_down {
                            lume_core::log::line("lume-ui", &format!("wifi status: {e}"));
                        }
                        self.wifi.service_down = true;
                    }
                }
                if let Ok(s) = saved {
                    self.wifi.saved = s;
                }
            }
            Out::Scan(r) => {
                self.wifi.scanning = false;
                match r {
                    Ok(list) => {
                        self.wifi.near = list;
                        self.wifi.scanned = true;
                    }
                    Err(e) => lume_core::log::line("lume-ui", &format!("wifi scan: {e}")),
                }
                self.wifi_refresh();
            }
            Out::Connect(ssid, r) => {
                self.wifi.connecting = None;
                let pass = self.wifi.connect_pass.take();
                let back = if self.wifi.saved.contains(&ssid) { WItem::Saved(ssid.clone()) } else { WItem::Near(ssid.clone()) };
                match r {
                    Ok(ConnectResult::Ok) => {
                        if !self.wifi.saved.contains(&ssid) {
                            self.wifi.saved.push(ssid.clone());
                        }
                        if let Some(n) = self.wifi.near.iter_mut().find(|n| n.ssid == ssid) {
                            n.saved = true;
                        }
                        // the answer shows at once; the status call confirms it
                        if let Some(st) = self.wifi.status.as_mut() {
                            st.state = wifi::State::Connected;
                            st.ssid = Some(ssid.clone());
                        }
                        self.wifi.focus = WItem::Current(ssid.clone());
                        self.wifi_toast(self.texts.n("wifi_conn_to", name(&ssid)));
                    }
                    Ok(ConnectResult::Auth) => {
                        self.wifi.focus = back;
                        self.wifi.retry_pass = pass;
                        self.wifi.sheet = Some((WSheet::Wrong(ssid), 1));
                    }
                    Ok(ConnectResult::Range) => {
                        self.wifi.focus = back;
                        self.wifi_toast(self.texts.n("wifi_out_of_range", name(&ssid)));
                    }
                    Err(WifiError::Timeout) => {
                        self.wifi.focus = back;
                        self.wifi_toast(self.tr("wifi_no_answer"));
                    }
                    other => {
                        if let Err(e) = &other {
                            lume_core::log::line("lume-ui", &format!("wifi connect: {e}"));
                        }
                        self.wifi.focus = back;
                        self.wifi_toast(self.texts.n("wifi_conn_fail", name(&ssid)));
                    }
                }
                self.wifi_refresh();
            }
            Out::Radio(on, r) => {
                match r {
                    Ok(()) if on => {
                        // on: one scan, and the networks written on the card
                        self.wifi_scan();
                        self.wifi_import(false);
                    }
                    Ok(()) => {}
                    Err(e) => {
                        lume_core::log::line("lume-ui", &format!("wifi radio: {e}"));
                        self.wifi_toast(self.tr("wifi_no_answer"));
                    }
                }
                self.wifi_refresh();
            }
            Out::Disconnect(ssid, r) => {
                match r {
                    Ok(()) => {
                        if let Some(st) = self.wifi.status.as_mut() {
                            st.state = wifi::State::Disconnected;
                            st.ssid = None;
                            st.ip = None;
                        }
                        self.wifi.focus = WItem::Saved(ssid.clone());
                        self.wifi_toast(self.texts.n("wifi_disc_from", name(&ssid)));
                    }
                    Err(e) => {
                        lume_core::log::line("lume-ui", &format!("wifi disconnect: {e}"));
                        self.wifi_toast(self.tr("wifi_no_answer"));
                    }
                }
                self.wifi_refresh();
            }
            Out::Forget(r) => {
                match r {
                    Ok(()) => self.wifi_toast(self.tr("wifi_forgot")),
                    Err(e) => {
                        lume_core::log::line("lume-ui", &format!("wifi forget: {e}"));
                        self.wifi_toast(self.tr("wifi_no_answer"));
                    }
                }
                self.wifi_refresh();
            }
            Out::ForgetAll(r) => {
                match r {
                    Ok(_) => self.wifi_toast(self.tr("wifi_forgot_all")),
                    Err(e) => {
                        lume_core::log::line("lume-ui", &format!("wifi forget-all: {e}"));
                        self.wifi_toast(self.tr("wifi_no_answer"));
                    }
                }
                self.wifi_refresh();
            }
            Out::Import(manual, r) => {
                self.wifi_imported(manual, r);
                self.wifi_refresh();
            }
            Out::Wps(r) => {
                self.wifi.wps = None;
                let showing = matches!(self.wifi.sheet, Some((WSheet::Wps, _)));
                match r {
                    Ok(WpsState::Done { ssid, connected }) => {
                        if showing {
                            self.wifi.sheet = None;
                        }
                        if !self.wifi.saved.contains(&ssid) {
                            self.wifi.saved.push(ssid.clone());
                        }
                        self.wifi.focus = if connected { WItem::Current(ssid.clone()) } else { WItem::Saved(ssid.clone()) };
                        if connected {
                            self.wifi_toast(self.texts.n("wifi_conn_to", name(&ssid)));
                        }
                    }
                    Ok(WpsState::Failed(WpsFail::Cancelled)) => {}
                    Ok(WpsState::Failed(why)) if showing => {
                        self.wifi.sheet = Some((WSheet::WpsFail { refused: why == WpsFail::Refused }, 1));
                    }
                    Ok(_) => {}
                    Err(e) => {
                        lume_core::log::line("lume-ui", &format!("wifi wps: {e}"));
                        if showing {
                            self.wifi.sheet = None;
                            self.wifi_toast(self.tr("wifi_no_answer"));
                        }
                    }
                }
                self.wifi_refresh();
            }
        }
    }

    /// The card's import answered: saved networks (the card sheet closes), the files with an
    /// error (the sheet stays open and says why), a network that connected or did not.
    fn wifi_imported(&mut self, manual: bool, r: wifi::Result<ImportResult>) {
        let on_card = matches!(self.wifi.sheet, Some((WSheet::Card, _)));
        let r = match r {
            Ok(r) => r,
            Err(e) => {
                lume_core::log::line("lume-ui", &format!("wifi import: {e}"));
                if manual {
                    self.wifi_toast(self.tr("wifi_no_answer"));
                }
                return;
            }
        };
        self.wifi.card_err = r.bad.first().cloned();
        for f in &r.bad {
            let why = match &f.reason {
                CardFileError::Password => "password",
                CardFileError::Name => "name",
                CardFileError::Other(o) => o.as_str(),
            };
            lume_core::log::line("lume-ui", &format!("wifi card file refused ({why})"));
        }
        if let Some(last) = r.added.last().cloned() {
            for s in &r.added {
                if !self.wifi.saved.contains(s) {
                    self.wifi.saved.push(s.clone());
                }
            }
            for n in self.wifi.near.iter_mut().filter(|n| r.added.contains(&n.ssid)) {
                n.saved = true;
            }
            if on_card && r.bad.is_empty() {
                self.wifi.sheet = None;
            }
            self.wifi_toast(self.texts.n("wifi_card_added", wifi::ssid_name(&last)));
            self.wifi.focus = match &r.connected {
                Some(c) => {
                    if let Some(st) = self.wifi.status.as_mut() {
                        st.state = wifi::State::Connected;
                        st.ssid = Some(c.clone());
                    }
                    WItem::Current(c.clone())
                }
                None => WItem::Saved(last),
            };
        } else if !r.bad.is_empty() {
            self.wifi_toast(self.tr("wifi_card_bad"));
        } else if manual {
            self.wifi_toast(self.tr("wifi_card_none"));
        }
        // an imported network with the router's password wrong: as a wrong typed one
        if let Some((ssid, _)) = r.failed.iter().find(|(_, c)| *c == ConnectResult::Auth) {
            if self.wifi.sheet.is_none() {
                self.wifi.retry_pass = None;
                self.wifi.sheet = Some((WSheet::Wrong(ssid.clone()), 1));
            }
        }
    }

    // ---- input ----

    /// The Wi-Fi item of the Settings got the focus: its status for the preview.
    pub(super) fn wifi_preview(&mut self) {
        self.wifi_refresh();
    }

    /// A on the Wi-Fi item (with an adapter): the focus on the switch, one scan (unless the
    /// radio is known to be off) and one look at the card.
    pub(super) fn wifi_open(&mut self) {
        self.wifi.focus = WItem::Toggle;
        self.wifi.scroll = 0.0;
        self.wifi.sheet = None;
        self.wifi.kb = None;
        self.wifi_refresh();
        if self.wifi.status.as_ref().is_none_or(|s| s.radio_on) {
            self.wifi_scan();
        }
        self.wifi_import(false);
    }

    /// Back to the Settings list: a WPS stops, the sheets and the keyboard close.
    fn wifi_leave(&mut self) {
        self.wifi.cancel_wps();
        self.wifi.sheet = None;
        self.wifi.kb = None;
        self.wifi.retry_pass = None;
        self.panel_focus = None;
    }

    /// The focusable lines, in order (the entries' rows).
    fn wifi_items(&self) -> Vec<WItem> {
        self.wifi_entries(false)
            .into_iter()
            .filter_map(|e| match e {
                Entry::Row(i) => Some(i),
                Entry::Current(s) => Some(WItem::Current(s)),
                _ => None,
            })
            .collect()
    }

    /// Keeps the focus on its item when the list changes under it, or on the same place when
    /// the item went away (the prototype's `focusFix`); returns the items and the index.
    fn wifi_fix_focus(&mut self) -> (Vec<WItem>, usize) {
        let items = self.wifi_items();
        let i = items.iter().position(|x| *x == self.wifi.focus).unwrap_or_else(|| self.wifi.focus_i.min(items.len() - 1));
        self.wifi.focus = items[i].clone();
        self.wifi.focus_i = i;
        (items, i)
    }

    /// The keys with the panel focused (the keyboard and the sheets first).
    pub(super) fn wifi_input(&mut self, a: Action) {
        if self.wifi.kb.is_some() {
            self.wifi_kb_input(a);
            return;
        }
        if let Some((sheet, focus)) = self.wifi.sheet.take() {
            self.wifi_sheet_input(sheet, focus, a);
            return;
        }
        if a == Action::B {
            self.wifi_leave();
            return;
        }
        if !self.sys.wifi_present() {
            return;
        }
        let (items, i) = self.wifi_fix_focus();
        let n = items.len();
        let item = items[i].clone();
        match a {
            Action::Up | Action::Down => {
                let j = if a == Action::Up { (i + n - 1) % n } else { (i + 1) % n };
                self.wifi.focus = items[j].clone();
                self.wifi.focus_i = j;
            }
            Action::Left | Action::Right => match item {
                WItem::Toggle => self.wifi_set_on(a == Action::Right),
                WItem::Ssh => self.toggle_ssh(),
                _ => {}
            },
            Action::A => match item {
                WItem::Toggle => self.wifi_set_on(!self.wifi.on()),
                WItem::Current(s) => {
                    if self.wifi.connecting.is_none() {
                        self.wifi.sheet = Some((WSheet::Actions { ssid: s, current: true }, 0));
                    }
                }
                WItem::Saved(s) => self.wifi.sheet = Some((WSheet::Actions { ssid: s, current: false }, 0)),
                WItem::Near(s) => {
                    if self.wifi.seen(&s).is_some_and(|n| n.secure) {
                        self.wifi.kb = Some(PassKb::new(s, Typed::default()));
                    } else {
                        self.wifi_connect(s, None);
                    }
                }
                WItem::Scan => self.wifi_scan(),
                WItem::Wps => self.wifi_start_wps(),
                WItem::Card => self.wifi.sheet = Some((WSheet::Card, 0)),
                WItem::Ssh => self.toggle_ssh(),
                WItem::SshNew => self.new_ssh_code(),
                WItem::ForgetAll => self.wifi.sheet = Some((WSheet::ForgetAll(self.wifi.saved.len()), 1)),
            },
            _ => {}
        }
    }

    /// A sheet's keys: only ▲▼ move (D8), B closes (a WPS is cancelled), A runs the option.
    fn wifi_sheet_input(&mut self, sheet: WSheet, mut focus: usize, a: Action) {
        let n = sheet.options();
        match a {
            Action::Up => focus = focus.saturating_sub(1),
            Action::Down => focus = (focus + 1).min(n - 1),
            Action::B => {
                if sheet == WSheet::Wps {
                    self.wifi.cancel_wps();
                }
                self.wifi.retry_pass = None;
                return;
            }
            Action::A => {
                self.wifi_sheet_choose(sheet, focus);
                return;
            }
            _ => {}
        }
        self.wifi.sheet = Some((sheet, focus));
    }

    fn wifi_sheet_choose(&mut self, sheet: WSheet, focus: usize) {
        match (sheet, focus) {
            (WSheet::Actions { ssid, current: true }, 0) => {
                let s = ssid.clone();
                self.spawn(Job::Disconnect, ssid, false, move |w| Out::Disconnect(s.clone(), w.disconnect()));
            }
            (WSheet::Actions { ssid, .. }, 0) => self.wifi_connect(ssid, None),
            (WSheet::Actions { ssid, .. }, _) => self.wifi.sheet = Some((WSheet::Forget(ssid), 1)),
            (WSheet::Forget(ssid), 0) => {
                self.wifi.saved.retain(|s| *s != ssid);
                if let Some(st) = self.wifi.status.as_mut().filter(|st| st.ssid.as_ref() == Some(&ssid)) {
                    st.state = wifi::State::Disconnected;
                    st.ssid = None;
                }
                for n in self.wifi.near.iter_mut().filter(|n| n.ssid == ssid) {
                    n.saved = false;
                }
                self.wifi.focus = WItem::Toggle;
                let s = ssid.clone();
                self.spawn(Job::Forget, ssid, false, move |w| Out::Forget(w.forget(&s)));
            }
            (WSheet::Wrong(ssid), 0) => {
                let text = self.wifi.retry_pass.take().unwrap_or_default();
                self.wifi.kb = Some(PassKb::new(ssid, text));
            }
            (WSheet::ForgetAll(_), 0) => {
                // everything goes at once on the screen; the answer only confirms it
                self.wifi.saved.clear();
                self.wifi.connecting = None;
                if let Some(st) = self.wifi.status.as_mut() {
                    st.state = wifi::State::Disconnected;
                    st.ssid = None;
                    st.ip = None;
                }
                for n in self.wifi.near.iter_mut() {
                    n.saved = false;
                    n.in_use = false;
                }
                self.wifi.focus = WItem::Toggle;
                self.spawn(Job::ForgetAll, Vec::new(), false, |w| Out::ForgetAll(w.forget_all()));
            }
            (WSheet::Card, 0) => {
                // the sheet stays open until a network is saved (or with the error)
                self.wifi.sheet = Some((WSheet::Card, 0));
                self.wifi_import(true);
            }
            (WSheet::Wps, _) => self.wifi.cancel_wps(),
            (WSheet::WpsFail { .. }, 0) => self.wifi_start_wps(),
            // Cancel, Close
            _ => self.wifi.retry_pass = None,
        }
    }

    /// The password keyboard's buttons: the D-pad moves (◀▶ wrap, ▲▼ keep the relative place
    /// between rows of different lengths), A types, B erases (empty: back to the panel), Y
    /// upper case, X symbols, Start connects, Select hides or shows the password.
    fn wifi_kb_input(&mut self, a: Action) {
        let Some(mut kb) = self.wifi.kb.take() else { return };
        let len = kb.row_len(kb.row);
        let move_row = |kb: &mut PassKb, dr: i32| {
            let from = kb.row_len(kb.row) - 1;
            kb.row = (kb.row as i32 + dr).clamp(0, 4) as usize;
            let to = kb.row_len(kb.row) - 1;
            kb.col = if from == 0 { 0 } else { ((kb.col as f32 / from as f32) * to as f32).round() as usize };
        };
        match a {
            Action::Left => kb.col = (kb.col + len - 1) % len,
            Action::Right => kb.col = (kb.col + 1) % len,
            Action::Up => move_row(&mut kb, -1),
            Action::Down => move_row(&mut kb, 1),
            Action::Y => {
                if !kb.sym {
                    kb.upper = !kb.upper;
                }
            }
            Action::X => {
                kb.sym = !kb.sym;
                kb.col = kb.col.min(kb.row_len(kb.row) - 1);
            }
            Action::Select => kb.show = !kb.show,
            Action::Start => return self.wifi_kb_ok(kb),
            Action::B => {
                if kb.text.is_empty() {
                    return; // back to the panel, on the same network
                }
                kb.text.pop();
            }
            Action::A => {
                if kb.row < 4 {
                    if let Some(ch) = kb.char_at(kb.row, kb.col) {
                        kb.text.push(ch);
                    }
                } else {
                    match LAST[kb.col] {
                        LastKey::Ok => return self.wifi_kb_ok(kb),
                        LastKey::Back => kb.text.pop(),
                        LastKey::Space => kb.text.push(' '),
                        LastKey::Shift => {
                            if !kb.sym {
                                kb.upper = !kb.upper;
                            }
                        }
                        LastKey::Sym => {
                            kb.sym = !kb.sym;
                        }
                    }
                }
            }
            _ => {}
        }
        self.wifi.kb = Some(kb);
    }

    /// OK (or Start, or Enter): with 8 characters or more, the keyboard closes and the
    /// connection starts; with fewer nothing happens (OK is dimmed).
    fn wifi_kb_ok(&mut self, kb: PassKb) {
        if kb.text.len() < PASS_MIN {
            self.wifi.kb = Some(kb);
            return;
        }
        let (ssid, pass) = (kb.ssid.clone(), kb.text.copy());
        drop(kb);
        self.wifi_connect(ssid, Some(pass));
    }

    /// The password keyboard is on screen and takes a physical keyboard's keys.
    pub(super) fn wifi_typing(&self) -> bool {
        self.wifi.kb.is_some() && self.system.is_none() && self.screen == super::Screen::Settings
    }

    /// A key of a USB or Bluetooth keyboard while the password keyboard is open: a printable
    /// key types, Backspace erases, Enter is OK, Esc goes back to the panel; the arrows move
    /// on the screen's keys. Shift and Caps Lock are only modifiers here.
    pub(super) fn wifi_key(&mut self, k: KeyPress) {
        if k.is_modifier() {
            return;
        }
        match k.code {
            KEY_ESC => self.wifi.kb = None,
            KEY_BACKSPACE => {
                if let Some(kb) = self.wifi.kb.as_mut() {
                    kb.text.pop();
                }
            }
            KEY_ENTER | KEY_KPENTER => {
                if let Some(kb) = self.wifi.kb.take() {
                    self.wifi_kb_ok(kb);
                }
            }
            _ => match (k.ch, k.action) {
                (Some(ch), _) => {
                    if let Some(kb) = self.wifi.kb.as_mut() {
                        kb.text.push(ch);
                    }
                }
                (None, Some(a @ (Action::Up | Action::Down | Action::Left | Action::Right))) => self.wifi_kb_input(a),
                _ => {}
            },
        }
    }

    // ---- drawing ----

    /// The panel's body, top to bottom (`preview`: the focus is on the Settings list, no
    /// action lines).
    fn wifi_entries(&self, preview: bool) -> Vec<Entry> {
        let mut out = vec![Entry::Row(WItem::Toggle)];
        let w = &self.wifi;
        let ssh = |out: &mut Vec<Entry>| {
            out.push(Entry::Row(WItem::Ssh));
            if let Some(state) = self.ssh_state() {
                out.push(Entry::Info(state, String::new()));
                let code = self.ssh_code().unwrap_or_else(|| "—".into());
                out.push(Entry::Info(self.tr("ssh_code"), code));
                if !preview {
                    out.push(Entry::Row(WItem::SshNew));
                }
            }
        };
        if w.status.is_none() {
            if w.service_down {
                out.push(Entry::Note(self.tr("wifi_no_service")));
            }
            ssh(&mut out);
            return out;
        }
        if !w.on() {
            out.push(Entry::Note(self.tr("wifi_off_note")));
            ssh(&mut out);
            if preview {
                out.push(Entry::Note(self.tr("time_open")));
            }
            return out;
        }
        let cur = w.current();
        if let Some(c) = &cur {
            out.push(Entry::Label(self.tr(if w.connecting.is_some() { "wifi_connecting" } else { "connected" })));
            out.push(Entry::Current(c.clone()));
        }
        let saved: Vec<&Vec<u8>> = w.saved.iter().filter(|s| Some(*s) != cur.as_ref()).collect();
        if !saved.is_empty() {
            out.push(Entry::Label(self.tr("wifi_saved")));
            out.extend(saved.into_iter().map(|s| Entry::Row(WItem::Saved(s.clone()))));
        }
        let near: Vec<&Network> = w.near.iter().filter(|n| !w.saved.contains(&n.ssid) && Some(&n.ssid) != cur.as_ref()).collect();
        if !near.is_empty() {
            out.push(Entry::Label(self.tr("wifi_near")));
            out.extend(near.into_iter().map(|n| Entry::Row(WItem::Near(n.ssid.clone()))));
        } else if w.scanning || w.scanned {
            out.push(Entry::Label(self.tr("wifi_near")));
            out.push(Entry::Msg(self.tr(if w.scanning { "wifi_scanning" } else { "wifi_none" })));
        }
        if !preview {
            out.push(Entry::Row(WItem::Scan));
            out.push(Entry::Label(self.tr("wifi_add")));
            out.push(Entry::Row(WItem::Wps));
            out.push(Entry::Row(WItem::Card));
        }
        ssh(&mut out);
        if preview {
            out.push(Entry::Note(self.tr("time_open")));
        } else if !w.saved.is_empty() {
            out.push(Entry::Gap(0.5));
            out.push(Entry::Row(WItem::ForgetAll));
        }
        out
    }

    /// The Wi-Fi panel (the Settings' panel area, under its title "Wi-Fi"), in the Settings'
    /// line metrics (1.669 em lines every 1.769 em, 1.05 em text, 0.84 em in): the switch,
    /// "Connected" with the name and signal over `IP <address>`, "Saved networks", "Nearby
    /// networks" (padlock and four signal bars), "Scan for networks", "Add a network" (WPS,
    /// card file), SSH over Wi-Fi and, last, "Forget all networks". The body scrolls to keep
    /// the focused line in sight. Then the hints.
    pub(super) fn draw_wifi_panel(&mut self, c: &mut dyn Canvas, w: i32, h: i32, inner: Rect, body_top: f32) {
        let th = self.theme.clone();
        let em = w as f32 / 40.0;
        let ef = |v: f32| v * em;
        let e = |v: f32| (v * em).round() as i32;
        let (line_h, pitch, px) = (ef(1.669), ef(1.769), ef(1.05));
        let (pad_x, pad_y) = (e(0.84), e(0.21));
        let preview = self.panel_focus.is_none();
        let adapter = self.sys.wifi_present();
        let muted = th.color("muted");
        let body_bottom = inner.bottom() as f32 - ef(0.6);
        let text_w = inner.w - 2 * pad_x;
        if !adapter {
            c.text(&self.tr("wifi_no_adapter"), inner.x + pad_x, body_top.round() as i32 + pad_y, px, th.color("fg"), Align::Left, text_w);
            let mut y = body_top + pitch;
            for l in wrap(c, &self.tr("wifi_no_adapter_note"), px, text_w) {
                c.text(&l, inner.x + pad_x, y.round() as i32 + pad_y, px, muted, Align::Left, text_w);
                y += px * 1.3;
            }
            self.wifi_hints(c, w, h, preview, false);
            return;
        }
        if !preview {
            self.wifi_fix_focus();
        }
        let entries = self.wifi_entries(preview);
        // each entry's height
        let heights: Vec<f32> = entries
            .iter()
            .map(|en| match en {
                Entry::Current(_) => pitch + line_h,
                Entry::Gap(g) => ef(*g),
                Entry::Note(t) => wrap(c, t, px, text_w).len() as f32 * px * 1.3 + ef(0.3),
                _ => pitch,
            })
            .collect();
        let mut tops = Vec::with_capacity(entries.len());
        let mut y = 0.0f32;
        for hgt in &heights {
            tops.push(y);
            y += hgt;
        }
        // the body scrolls to keep the focused line inside it (4 px of margin), none on the
        // switch; the preview shows the top
        let body_h = body_bottom - body_top;
        let focus = self.wifi.focus.clone();
        let focused = |en: &Entry| {
            !preview
                && match en {
                    Entry::Row(i) => *i == focus,
                    Entry::Current(s) => matches!(&focus, WItem::Current(f) if f == s),
                    _ => false,
                }
        };
        let fi = entries.iter().position(focused);
        let mut scroll = if preview { 0.0 } else { self.wifi.scroll };
        if let Some(i) = fi {
            let (top, bot) = (tops[i], tops[i] + if matches!(entries[i], Entry::Current(_)) { pitch + line_h } else { line_h });
            if i == 0 {
                scroll = 0.0;
            } else if bot > scroll + body_h - 4.0 {
                scroll = bot - body_h + 4.0;
            } else if top < scroll + 4.0 {
                scroll = (top - 4.0).max(0.0);
            }
        }
        if !preview {
            self.wifi.scroll = scroll;
        }
        let clip = Rect::new(inner.x, body_top.round() as i32, inner.w, (body_bottom - body_top).round() as i32);
        c.set_clip(Some(clip));
        for (i, en) in entries.iter().enumerate() {
            let y0 = body_top + tops[i] - scroll;
            if y0 + heights[i] < body_top || y0 > body_bottom {
                continue;
            }
            let sel = focused(en);
            let r = Rect::new(inner.x, y0.round() as i32, inner.w, (y0 + line_h).round() as i32 - y0.round() as i32);
            let fg = th.color(if sel { "sel_fg" } else { "fg" });
            let soft = if sel { fg } else { muted };
            let ty = r.y + pad_y;
            match en {
                Entry::Label(t) | Entry::Msg(t) => {
                    c.text(t, inner.x + pad_x, ty, px, muted, Align::Left, text_w);
                }
                Entry::Note(t) => {
                    for (k, l) in wrap(c, t, px, text_w).iter().enumerate() {
                        c.text(l, inner.x + pad_x, ty + (k as f32 * px * 1.3).round() as i32, px, muted, Align::Left, text_w);
                    }
                }
                Entry::Gap(_) => {}
                Entry::Info(label, value) => {
                    let vw = if value.is_empty() { 0 } else { c.text_width(value, px) };
                    if vw > 0 {
                        c.text(value, inner.right() - pad_x, ty, px, th.color("fg"), Align::Right, vw + 1);
                    }
                    c.text(label, inner.x + pad_x, ty, px, muted, Align::Left, text_w - vw - if vw > 0 { e(0.5) } else { 0 });
                }
                Entry::Current(s) => {
                    let block = Rect::new(r.x, r.y, r.w, (y0 + pitch + line_h).round() as i32 - r.y);
                    if sel {
                        c.fill(block, th.em("radius_item", w).min(block.h / 2), th.color("sel_bg"));
                    }
                    let right = self.wifi_signal_right(c, w, r, s, fg, sel);
                    let name = wifi::ssid_name(s);
                    c.text_bold(&name, inner.x + pad_x, ty, px, fg, Align::Left, right - (inner.x + pad_x) - e(0.5));
                    let ip = match (&self.wifi.connecting, self.wifi.status.as_ref().and_then(|s| s.ip.clone())) {
                        (None, Some(ip)) => format!("IP {ip}"),
                        _ => "IP —".to_string(),
                    };
                    c.text(&ip, inner.x + pad_x, (y0 + pitch).round() as i32 + pad_y, px, soft, Align::Left, text_w);
                }
                Entry::Row(item) => {
                    if sel {
                        c.fill(r, r.h / 2, th.color("sel_bg"));
                    }
                    let (label, right) = match item {
                        WItem::Toggle => {
                            let on = self.wifi.on();
                            let value = if self.wifi.status.is_none() { "—".to_string() } else { self.tr(if on { "on" } else { "off" }) };
                            let vw = c.text_width(&value, px);
                            let vx = inner.right() - pad_x;
                            c.text(&value, vx, ty, px, fg, Align::Right, vw + 1);
                            let mut left = vx - vw;
                            if self.wifi.status.is_some() {
                                left = self.wifi_switch(c, w, left - e(0.45), r, on, sel);
                            }
                            (self.tr("wifi"), left)
                        }
                        WItem::Saved(s) | WItem::Near(s) => {
                            let right = self.wifi_signal_right(c, w, r, s, fg, sel);
                            (wifi::ssid_name(s), right)
                        }
                        WItem::Scan => {
                            let mut left = inner.right() - pad_x;
                            if self.wifi.scanning {
                                let t = self.tr("wifi_scanning");
                                let tw = c.text_width(&t, px);
                                c.text(&t, left, ty, px, soft, Align::Right, tw + 1);
                                left -= tw;
                            }
                            (self.tr("wifi_scan"), left)
                        }
                        WItem::Ssh => {
                            let v = self.tr(if self.settings.ssh_wifi { "on" } else { "off" });
                            let vw = c.text_width(&v, px);
                            c.text(&v, inner.right() - pad_x, ty, px, fg, Align::Right, vw + 1);
                            (self.tr("ssh_wifi"), inner.right() - pad_x - vw)
                        }
                        WItem::Wps => (self.tr("wifi_wps"), inner.right() - pad_x),
                        WItem::Card => (self.tr("wifi_card"), inner.right() - pad_x),
                        WItem::SshNew => (self.tr("ssh_new_code"), inner.right() - pad_x),
                        WItem::ForgetAll => (self.tr("wifi_forget_all"), inner.right() - pad_x),
                        WItem::Current(_) => (String::new(), inner.right() - pad_x),
                    };
                    let room = right - (inner.x + pad_x) - if right < inner.right() - pad_x { e(0.5) } else { 0 };
                    c.text(&label, inner.x + pad_x, ty, px, fg, Align::Left, room);
                }
            }
        }
        c.set_clip(None);
        // the SSH code shown: nothing wakes the loop for it any more (lume-ssh-wifi makes it)
        self.ssh_code_drawn = if self.settings.ssh_wifi { self.ssh_code() } else { None };
        self.wifi_hints(c, w, h, preview, true);
    }

    fn wifi_hints(&self, c: &mut dyn Canvas, w: i32, h: i32, preview: bool, adapter: bool) {
        let mut hints = vec![(NAV_UD, self.tr("hint_navigate"))];
        if preview {
            if adapter {
                hints.push(("A", self.tr("hint_open")));
            }
        } else {
            hints.push(("A", self.tr("hint_select")));
        }
        hints.push(("B", self.tr("hint_back")));
        self.draw_hints(c, w, h, &hints);
    }

    /// The padlock (a secured network) and the four signal bars at the right of a line, as
    /// the prototype (bars 18 x 14.4 px at 640x480, the unlit ones at 28%; the padlock 11.6 x
    /// 13.6 px, 0.45 em before them), or "out of range" for a saved network the last scan
    /// did not see. Returns where they start.
    fn wifi_signal_right(&self, c: &mut dyn Canvas, w: i32, r: Rect, ssid: &[u8], fg: Color, sel: bool) -> i32 {
        let th = &self.theme;
        let em = w as f32 / 40.0;
        let ef = |v: f32| v * em;
        let pad_x = (0.84 * em).round() as i32;
        let px = ef(1.05);
        let right = r.right() - pad_x;
        let Some(n) = self.wifi.seen(ssid) else {
            // a saved network: out of range when a scan ran and did not see it
            if self.wifi.scanned && self.wifi.saved.iter().any(|s| s == ssid) {
                let t = self.tr("wifi_out");
                let tw = c.text_width(&t, px);
                let col = if sel { fg } else { th.color("muted") };
                c.text(&t, right, r.y + (0.21 * em).round() as i32, px, col, Align::Right, tw + 1);
                return right - tw;
            }
            return right;
        };
        // the bars: 4 of 3/20 of the box, 5/20 apart, 4/16 to 13/16 tall, on its bottom
        let (bw, bh) = (ef(1.125), ef(0.9));
        let bx = right as f32 - bw;
        let by = r.y as f32 + (r.h as f32 - bh) / 2.0;
        let lit = n.bars();
        for (i, hh) in [4.0f32, 7.0, 10.0, 13.0].iter().enumerate() {
            let x = bx + (1.0 + i as f32 * 5.0) / 20.0 * bw;
            let top = by + (15.0 - hh) / 16.0 * bh;
            let col = if (i as u8) < lit { fg } else { Color { a: 71, ..fg } };
            let rr = Rect::new(x.round() as i32, top.round() as i32, (3.0 / 20.0 * bw).round().max(2.0) as i32, (hh / 16.0 * bh).round() as i32);
            c.fill(rr, 1, col);
        }
        let mut left = bx.round() as i32;
        if n.secure {
            let (lw, lh) = (ef(0.725), ef(0.85));
            let lx = bx - ef(0.45) - lw;
            let ly = r.y as f32 + (r.h as f32 - lh) / 2.0;
            lock_icon(c, lx, ly, lw, lh, fg);
            left = lx.round() as i32;
        }
        left
    }

    /// The on/off switch ending at `right` (2.1 x 1.15 em; on: `accent` with an `accent_fg`
    /// knob on the right; off: `muted` at 45% with an `fg` knob on the left; on the focused
    /// line, whose pill is `sel_bg` (the accent in every theme), in `sel_fg`). Returns its left.
    fn wifi_switch(&self, c: &mut dyn Canvas, w: i32, right: i32, r: Rect, on: bool, sel: bool) -> i32 {
        let th = &self.theme;
        let em = w as f32 / 40.0;
        let (sw, sh) = (2.1 * em, 1.15 * em);
        let x = right as f32 - sw;
        let y = r.y as f32 + (r.h as f32 - sh) / 2.0;
        let track = Rect::new(x.round() as i32, y.round() as i32, sw.round() as i32, sh.round() as i32);
        let (bg, knob) = match (on, sel) {
            (true, false) => (th.color("accent"), th.color("accent_fg")),
            (false, false) => (Color { a: 115, ..th.color("muted") }, th.color("fg")),
            (true, true) => (th.color("sel_fg"), th.color("sel_bg")),
            (false, true) => (Color { a: 90, ..th.color("sel_fg") }, th.color("sel_fg")),
        };
        c.fill(track, track.h / 2, bg);
        let d = 0.8 * em;
        let kx = x + if on { 1.1 * em } else { 0.2 * em };
        c.fill(Rect::new(kx.round() as i32, (y + 0.175 * em).round() as i32, d.round() as i32, d.round() as i32), (d / 2.0).round() as i32, knob);
        track.x
    }

    /// A sheet of the panel (the prototype's `.sheet` at 640x480, 1 em = 16 px): centered,
    /// `panel_bg`, padding 0.9 em, the confirmations' width (36 em at most) or, narrow, the
    /// width of its content between 16 and 22 em; the title 1.75 em bold (line 2.0125 em),
    /// the blocks, and the options in the sheets' rows (2.45 em, the label 1.25 em, the
    /// focused one a `sel_bg` pill).
    #[allow(clippy::too_many_arguments)]
    fn draw_wsheet(&mut self, c: &mut dyn Canvas, w: i32, h: i32, narrow: bool, title: &str, blocks: &[Block], opts: &[String], focus: usize) {
        let th = self.theme.clone();
        let em = w as f32 / 40.0;
        let ef = |v: f32| v * em;
        let r_ = |x: f32, y: f32, rw: f32, rh: f32| Rect::new(x.round() as i32, y.round() as i32, (x + rw).round() as i32 - x.round() as i32, (y + rh).round() as i32 - y.round() as i32);
        let (pad, row_h) = (ef(0.9), ef(2.45));
        let (title_px, sub_px, small_px, code_px) = (ef(1.75), ef(1.2), ef(0.9), ef(1.0));
        let (title_line, sub_line, small_line, code_line) = (ef(2.0125), ef(1.6875), ef(1.1875), ef(1.35));
        let sw = if narrow {
            let mut widest = c.text_width_bold(title, title_px);
            for b in blocks {
                if let Block::Sub(t) = b {
                    widest = widest.max(c.text_width(t, sub_px));
                }
            }
            for o in opts {
                widest = widest.max(c.text_width(o, ef(1.25)) + 2 * ef(1.0).round() as i32);
            }
            // (one pixel more: the widths are whole pixels, the sheet's edges fractions)
            (widest as f32 + 1.0 + 2.0 * pad).clamp(ef(16.0), ef(22.0))
        } else {
            (w as f32 * 0.94).min(ef(36.0))
        };
        let bw = sw - 2.0 * pad;
        // the blocks broken into lines, and the gap before each (by what comes before it)
        #[derive(Clone, Copy, PartialEq)]
        enum K {
            Title,
            Sub,
            Code,
            Note,
            Err,
            Wait,
        }
        let kind = |b: &Block| match b {
            Block::Sub(_) => K::Sub,
            Block::Code(_) => K::Code,
            Block::Note(_) => K::Note,
            Block::Err(_) => K::Err,
            Block::Wait { .. } => K::Wait,
        };
        let gap = |prev: K, next: Option<K>| {
            ef(match (prev, next) {
                (K::Title, _) => 0.175,
                (K::Sub, Some(K::Code)) => 0.3,
                (K::Code, Some(_)) => 0.4,
                (K::Note, Some(K::Err)) => 0.3,
                (K::Sub, Some(K::Wait)) | (K::Sub, None) => 0.725,
                (K::Wait, None) => 0.8,
                _ => 0.45,
            })
        };
        let lines: Vec<Vec<String>> = blocks
            .iter()
            .map(|b| match b {
                Block::Sub(t) => wrap(c, t, sub_px, bw as i32),
                Block::Note(t) | Block::Err(t) => wrap(c, t, small_px, bw as i32),
                Block::Code(l) => l.clone(),
                Block::Wait { .. } => Vec::new(),
            })
            .collect();
        let block_h = |i: usize| match &blocks[i] {
            Block::Sub(_) => lines[i].len() as f32 * sub_line,
            Block::Note(_) | Block::Err(_) => lines[i].len() as f32 * small_line,
            Block::Code(l) => l.len() as f32 * code_line + ef(0.5),
            Block::Wait { .. } => sub_line + ef(0.35) + ef(0.55),
        };
        let mut body = title_line;
        let mut prev = K::Title;
        for (i, b) in blocks.iter().enumerate() {
            body += gap(prev, Some(kind(b))) + block_h(i);
            prev = kind(b);
        }
        body += gap(prev, None) + opts.len() as f32 * row_h;
        let sh = body + 2.0 * pad;
        let sx = (w as f32 - sw) / 2.0;
        let sy = ((h as f32 - sh) / 2.0).max(0.0);
        c.fill(Rect::new(0, 0, w, h), 0, th.color("overlay"));
        let panel_bg = th.color("panel_bg");
        c.fill(r_(sx, sy, sw, sh), th.em("radius_panel", w), panel_bg);
        let (fg, muted) = (th.color("fg"), th.color("muted"));
        let bx = sx + pad;
        let text_y = |top: f32, line: f32, px: f32| (top + (line - px * 1.172) / 2.0).round() as i32;
        let mut y = sy + pad;
        c.text_bold(title, bx.round() as i32, text_y(y, title_line, title_px), title_px, fg, Align::Left, bw as i32);
        y += title_line;
        let mut prev = K::Title;
        for (i, b) in blocks.iter().enumerate() {
            y += gap(prev, Some(kind(b)));
            prev = kind(b);
            match b {
                Block::Sub(_) => {
                    for (k, l) in lines[i].iter().enumerate() {
                        c.text(l, bx.round() as i32, text_y(y + k as f32 * sub_line, sub_line, sub_px), sub_px, muted, Align::Left, bw as i32);
                    }
                }
                Block::Note(_) | Block::Err(_) => {
                    let col = if matches!(b, Block::Err(_)) { th.color("warn") } else { muted };
                    for (k, l) in lines[i].iter().enumerate() {
                        c.text(l, bx.round() as i32, text_y(y + k as f32 * small_line, small_line, small_px), small_px, col, Align::Left, bw as i32);
                    }
                }
                Block::Code(l) => {
                    let boxr = r_(bx, y, bw, block_h(i));
                    c.fill(boxr, th.em("radius_item", w).min(boxr.h / 2), th.color("tile_bg_opaque"));
                    for (k, t) in l.iter().enumerate() {
                        c.text(t, (bx + ef(0.6)).round() as i32, text_y(y + ef(0.25) + k as f32 * code_line, code_line, code_px), code_px, fg, Align::Left, (bw - ef(1.2)) as i32);
                    }
                }
                Block::Wait { label, count, share } => {
                    let cw = c.text_width(count, sub_px);
                    c.text(count, (bx + bw).round() as i32, text_y(y, sub_line, sub_px), sub_px, muted, Align::Right, cw + 1);
                    c.text(label, bx.round() as i32, text_y(y, sub_line, sub_px), sub_px, fg, Align::Left, bw as i32 - cw - ef(1.0) as i32);
                    let bar = r_(bx, y + sub_line + ef(0.35), bw, ef(0.55));
                    self.draw_level_bar(c, bar, (share.clamp(0.0, 1.0) * 10000.0).round() as u32);
                }
            }
            y += block_h(i);
        }
        y += gap(prev, None);
        for (i, o) in opts.iter().enumerate() {
            let rr = r_(bx, y + i as f32 * row_h, bw, row_h);
            let sel = i == focus;
            if sel {
                c.fill(rr, rr.h / 2, th.color("sel_bg"));
            }
            let col = if sel { th.color("sel_fg") } else { fg };
            c.text(o, rr.x + ef(1.0).round() as i32, rr.y + ef(0.475).round() as i32, ef(1.25), col, Align::Left, rr.w - 2 * ef(1.0).round() as i32);
        }
    }

    /// The open sheet of the panel, over the Settings.
    pub(super) fn draw_wifi_sheet(&mut self, c: &mut dyn Canvas, w: i32, h: i32) {
        let Some((sheet, focus)) = self.wifi.sheet.clone() else { return };
        let name = |s: &[u8]| wifi::ssid_name(s);
        let cancel = self.tr("cancel");
        match &sheet {
            WSheet::Actions { ssid, current } => {
                let sub = if *current {
                    let ip = self.wifi.status.as_ref().and_then(|s| s.ip.clone()).unwrap_or_else(|| "—".into());
                    format!("{} · IP {ip}", self.tr("connected"))
                } else {
                    let state = match self.wifi.seen(ssid) {
                        Some(n) if n.secure => self.tr("wifi_secured"),
                        Some(_) => self.tr("wifi_open_net"),
                        None if self.wifi.scanned => self.tr("wifi_out"),
                        None => String::new(),
                    };
                    if state.is_empty() {
                        self.tr("wifi_saved_tag")
                    } else {
                        format!("{} · {state}", self.tr("wifi_saved_tag"))
                    }
                };
                let first = self.tr(if *current { "wifi_disconnect" } else { "wifi_connect" });
                self.draw_wsheet(c, w, h, true, &name(ssid), &[Block::Sub(sub)], &[first, self.tr("wifi_forget")], focus);
            }
            WSheet::Forget(ssid) => {
                let title = self.texts.n("wifi_forget_q", name(ssid));
                self.draw_wsheet(c, w, h, false, &title, &[Block::Sub(self.tr("wifi_forget_ask"))], &[self.tr("wifi_forget"), cancel], focus);
            }
            WSheet::Wrong(ssid) => {
                let ask = self.texts.n("wifi_wrong_ask", name(ssid));
                self.draw_wsheet(c, w, h, false, &self.tr("wifi_wrong"), &[Block::Sub(ask)], &[self.tr("wifi_retry"), cancel], focus);
            }
            WSheet::ForgetAll(n) => {
                let ask = self.texts.n("wifi_forget_all_ask", n);
                self.draw_wsheet(c, w, h, false, &self.tr("wifi_forget_all_q"), &[Block::Sub(ask)], &[self.tr("wifi_forget_all_yes"), cancel], focus);
            }
            WSheet::Card => {
                let mut blocks = vec![
                    Block::Sub(self.tr("wifi_card_how")),
                    Block::Code(vec![CARD_DIR.into()]),
                    Block::Sub(self.tr("wifi_card_lines")),
                    Block::Code(vec![
                        format!("{} = {}", self.tr("wifi_card_k_name"), self.tr("wifi_card_v_name")),
                        format!("{} = {}", self.tr("wifi_card_k_pass"), self.tr("wifi_card_v_pass")),
                    ]),
                    Block::Note(self.tr("wifi_card_note")),
                ];
                if let Some(err) = &self.wifi.card_err {
                    let why = match err.reason {
                        CardFileError::Name => self.tr("wifi_err_name"),
                        CardFileError::Password => self.tr("wifi_err_pass"),
                        CardFileError::Other(_) => self.tr("wifi_err_other"),
                    };
                    blocks.push(Block::Err(format!("{}: {why}", err.file)));
                }
                self.draw_wsheet(c, w, h, false, &self.tr("wifi_card_title"), &blocks, &[self.tr("wifi_card_read"), self.tr("wifi_close")], focus);
            }
            WSheet::Wps => {
                let elapsed = self.wifi.wps.as_ref().map_or(0, |(t, _)| t.elapsed().as_secs()).min(u64::from(WPS_SECONDS));
                let left = u64::from(WPS_SECONDS) - elapsed;
                let wait = Block::Wait { label: self.tr("wifi_wps_wait"), count: format!("{left} s"), share: elapsed as f32 / WPS_SECONDS as f32 };
                self.draw_wsheet(c, w, h, false, &self.tr("wifi_wps_title"), &[Block::Sub(self.tr("wifi_wps_how")), wait], &[cancel], 0);
            }
            WSheet::WpsFail { refused } => {
                let why = self.tr(if *refused { "wifi_wps_refused" } else { "wifi_wps_timeout" });
                self.draw_wsheet(c, w, h, false, &self.tr("wifi_wps_fail"), &[Block::Sub(why)], &[self.tr("wifi_retry"), cancel], focus);
            }
        }
    }

    /// The password keyboard, the whole screen (ruler of 2026-12-01 at 640x480, 1 em = 16 px):
    /// "Password for <network>" and a padlock at (1 em, 0.7 em), 1.4 em; the field (1 em,
    /// 3.0875 em, 38 em x 3.6 em, `panel_bg_opaque`) with the password in text (or dots) at
    /// 1.75 em, the cursor, and "n / 63" (· "min. 8") on the right; under it the note
    /// "Select hides the password · ..." (0.9 em, centered); the keys (1.3 em text, 2.92 em
    /// tall every 3.22 em, 0.3 em apart, centered between the note and the hints); the hints
    /// A Type, B Delete (Back when empty), Y Aa, X #+=, Start OK in the Nintendo order.
    pub(super) fn draw_wifi_keyboard(&mut self, c: &mut dyn Canvas, w: i32, h: i32) {
        let Some(kb) = self.wifi.kb.as_ref() else { return };
        let th = self.theme.clone();
        let em = w as f32 / 40.0;
        let ef = |v: f32| v * em;
        let e = |v: f32| (v * em).round() as i32;
        let (fg, muted) = (th.color("fg"), th.color("muted"));
        let r_ = |x: f32, y: f32, rw: f32, rh: f32| Rect::new(x.round() as i32, y.round() as i32, (x + rw).round() as i32 - x.round() as i32, (y + rh).round() as i32 - y.round() as i32);
        // header: "Password for" (muted), the network (bold), the padlock
        let hpx = ef(1.4);
        let mut x = e(1.0);
        let hy = e(0.7);
        let lead = self.tr("wifi_pass_for");
        x += c.text(&lead, x, hy, hpx, muted, Align::Left, w - 2 * e(1.0)) + e(0.4);
        let name = wifi::ssid_name(&kb.ssid);
        x += c.text_bold(&name, x, hy, hpx, fg, Align::Left, w - e(1.0) - x - e(1.6)) + e(0.4);
        let (lw, lh) = (hpx * 0.8 * 12.0 / 14.0, hpx * 0.8);
        lock_icon(c, x as f32, hy as f32 + (hpx * 1.172 - lh) / 2.0, lw, lh, muted);
        // the field
        let field = r_(ef(1.0), ef(3.0875), w as f32 - ef(2.0), ef(3.6));
        c.fill(field, th.em("radius_item", w).min(field.h / 2), th.color("panel_bg_opaque"));
        let n = kb.text.len();
        let count = if n < PASS_MIN { format!("{n} / {PASS_MAX} · {}", self.tr("wifi_min")) } else { format!("{n} / {PASS_MAX}") };
        let cpx = ef(1.2);
        let cw = c.text_width(&count, cpx);
        let cright = field.right() - e(1.6);
        c.text(&count, cright, field.y + ((field.h as f32 - cpx * 1.172) / 2.0).round() as i32, cpx, muted, Align::Right, cw + 1);
        let tpx = ef(1.75);
        let shown: String = if kb.show { kb.text.as_str().to_string() } else { "•".repeat(n) };
        let tail = if shown.chars().count() > SHOW_TAIL { format!("…{}", shown.chars().skip(shown.chars().count() - SHOW_TAIL).collect::<String>()) } else { shown };
        let tx = field.x + e(1.0);
        let ty = field.y + ((field.h as f32 - tpx * 1.172) / 2.0).round() as i32;
        let room = cright - cw - e(1.0) - tx;
        let tw = if tail.is_empty() { 0 } else { c.text(&tail, tx, ty, tpx, fg, Align::Left, room) };
        c.fill(Rect::new(tx + tw + 2, ty + e(0.2), (tpx / 12.0).max(2.0) as i32, (tpx * 0.95).round() as i32), 0, th.color("accent"));
        // the note: "Select" (fg, medium) and what it does, then the keyboard's note
        let npx = ef(0.9);
        let note_y = field.bottom() as f32 + ef(0.45);
        let rest = format!("{} · {}", self.tr(if kb.show { "wifi_hide" } else { "wifi_show" }), self.tr("wifi_kb_note"));
        let sel_w = c.text_width_medium("Select", npx);
        let space = c.text_width(" ", npx);
        let rest_w = c.text_width(&rest, npx);
        let total = sel_w + space + rest_w;
        let nx = (w - total) / 2;
        let nty = (note_y + (ef(1.1875) - npx * 1.172) / 2.0).round() as i32;
        c.text_medium("Select", nx, nty, npx, fg, Align::Left, sel_w + 1);
        c.text(&rest, nx + sel_w + space, nty, npx, muted, Align::Left, rest_w + 1);
        // the keys: centered between the note and the hints
        let kpx = ef(1.3);
        let kem = kpx; // the keys' own em (20.8 px)
        let (key_h, key_gap, pitch) = (ef(2.91875), ef(0.3), ef(3.21875));
        let block = 5.0 * key_h + 4.0 * key_gap;
        let avail_top = note_y + ef(1.1875) + ef(0.45);
        let avail_bottom = h as f32 - ef(2.725) - ef(0.45);
        let top = avail_top + ((avail_bottom - avail_top - block) / 2.0).max(0.0);
        let min_w = 2.3 * kem;
        let radius = th.em("radius_item", w).min((key_h / 2.0) as i32);
        let base = th.color("bg");
        let fade = |col: Color| base.under(Color { a: 102, ..col });
        for r in 0..5 {
            let y = top + r as f32 * pitch;
            // (label, width, kind)
            let keys: Vec<(String, f32, Option<LastKey>)> = if r < 4 {
                (0..kb.row_len(r))
                    .map(|ci| {
                        let ch = kb.char_at(r, ci).unwrap_or(' ').to_string();
                        let tw = c.text_width(&ch, kpx) as f32;
                        (ch, min_w.max(tw + 0.3 * kem), None)
                    })
                    .collect()
            } else {
                LAST.iter()
                    .map(|k| {
                        let (label, tw) = match k {
                            LastKey::Shift => (String::new(), 1.053 * kem),
                            LastKey::Back => (String::new(), 1.21 * kem),
                            LastKey::Sym => {
                                let l = if kb.sym { "ABC".to_string() } else { "#+=".to_string() };
                                let tw = c.text_width(&l, kpx) as f32;
                                (l, tw)
                            }
                            LastKey::Space => {
                                let l = self.tr("key_space");
                                let tw = c.text_width(&l, kpx) as f32;
                                (l, tw)
                            }
                            LastKey::Ok => {
                                let l = self.tr("key_done");
                                let tw = c.text_width(&l, kpx) as f32;
                                (l, tw)
                            }
                        };
                        let wd = (tw + 1.6 * kem).max(min_w).max(if *k == LastKey::Space { 6.5 * kem } else { 0.0 });
                        (label, wd, Some(*k))
                    })
                    .collect()
            };
            let total: f32 = keys.iter().map(|k| k.1).sum::<f32>() + key_gap * (keys.len() as f32 - 1.0);
            let mut kx = (w as f32 - total) / 2.0;
            for (ci, (label, kw, last)) in keys.iter().enumerate() {
                let rect = r_(kx, y, *kw, key_h);
                let sel = r == kb.row && ci == kb.col;
                let on = matches!(last, Some(LastKey::Shift)) && kb.upper || matches!(last, Some(LastKey::Sym)) && kb.sym;
                let dis = matches!(last, Some(LastKey::Ok)) && n < PASS_MIN || matches!(last, Some(LastKey::Shift)) && kb.sym;
                let (mut bg, mut col) = if sel { (th.color("sel_bg"), th.color("sel_fg")) } else { (th.color("tile_bg_opaque"), fg) };
                if dis && !sel {
                    bg = fade(bg);
                    col = fade(col);
                }
                if on && !sel {
                    c.fill(rect, radius, th.color("accent"));
                    let k = (0.12 * kem).round().max(1.0) as i32;
                    c.fill(rect.inset(k), (radius - k).max(0), bg);
                } else {
                    c.fill(rect, radius, bg);
                }
                let (cx, cy) = (rect.x + rect.w / 2, rect.y + rect.h / 2);
                match last {
                    Some(LastKey::Shift) => shift_icon(c, cx, cy, (kpx * 0.9) as i32, col),
                    Some(LastKey::Back) => back_icon(c, cx, cy, (kpx * 0.9) as i32, col),
                    _ => {
                        c.text(label, cx, rect.y + ((rect.h as f32 - kpx * 1.172) / 2.0).round() as i32, kpx, col, Align::Center, rect.w - 4);
                    }
                }
                kx += kw + key_gap;
            }
        }
        let del = self.tr(if n > 0 { "wifi_del" } else { "hint_back" });
        let sym = if kb.sym { "ABC" } else { "#+=" };
        // (draw_hints puts them in the Nintendo order: Start, then Y, X, B, A)
        let hints = [("A", self.tr("wifi_type")), ("B", del), ("Y", "Aa".to_string()), ("X", sym.to_string()), ("Start", self.tr("key_done"))];
        self.draw_hints(c, w, h, &hints);
    }
}

/// The folder of the card files, as the user sees it on the PC.
const CARD_DIR: &str = "ROMS/system/network/";

/// A padlock in the box (x, y, w, h): the shackle (an arch of three bars) over the body.
fn lock_icon(c: &mut dyn Canvas, x: f32, y: f32, w: f32, h: f32, col: Color) {
    let r = |x0: f32, y0: f32, x1: f32, y1: f32| Rect::new((x + x0 * w).round() as i32, (y + y0 * h).round() as i32, (((x1 - x0) * w).round() as i32).max(1), (((y1 - y0) * h).round() as i32).max(1));
    // body: 10 x 7.4 of the 12 x 14 box, from 6
    let body = r(1.0 / 12.0, 6.0 / 14.0, 11.0 / 12.0, 13.4 / 14.0);
    c.fill(body, (body.w / 6).max(1), col);
    // shackle: the two legs and the top
    let t = 1.6 / 12.0;
    c.fill(r(2.5 / 12.0, 3.0 / 14.0, 2.5 / 12.0 + t, 6.5 / 14.0), 0, col);
    c.fill(r(9.5 / 12.0 - t, 3.0 / 14.0, 9.5 / 12.0, 6.5 / 14.0), 0, col);
    c.fill(r(2.5 / 12.0, 1.0 / 14.0, 9.5 / 12.0, 1.0 / 14.0 + t * 12.0 / 14.0), 2, col);
    c.fill(r(2.5 / 12.0, 1.4 / 14.0, 2.5 / 12.0 + t, 3.2 / 14.0), 0, col);
    c.fill(r(9.5 / 12.0 - t, 1.4 / 14.0, 9.5 / 12.0, 3.2 / 14.0), 0, col);
}

/// The ⇧ of the keyboard (the font has none): an arrow head up over a stem, `size` tall.
fn shift_icon(c: &mut dyn Canvas, cx: i32, cy: i32, size: i32, col: Color) {
    let size = size.max(8);
    let head_h = size / 2;
    triangle(c, cx, cy - size / 2 + head_h / 2, size * 4 / 5, head_h, Dir::Up, col);
    let stem = (size * 2 / 5).max(3);
    c.fill(Rect::new(cx - stem / 2, cy - size / 2 + head_h, stem, size - head_h), 0, col);
}
