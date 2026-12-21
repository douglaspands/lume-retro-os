//! Bluetooth of the Settings (openspec launcher-adjustments 7.4, docs/LAUNCHER.md "Pedidos de
//! Bluetooth"): the client of the root helper `lume-btd` and a fake backend for the screen
//! tests (the panel itself is task 7.3).
//!
//! The launcher runs as the user `game`. BlueZ keeps its pairings in `/var/lib/bluetooth`, in
//! the RAM layer of the root, so they were gone after a reboot. The root service `lume-btd`
//! keeps them on the card (`ROMS/system/bluetooth/`), puts them back before `bluetoothd`
//! starts, reconnects the last headset and the paired controllers, and serves fixed verbs
//! through the service folder `$LUME_RUN/bt` (default `/run/lume/bt`) of the contract of the
//! service channels (docs/SERVICOS.md section 19, lume-integration 3.3):
//!
//! - request: one line on the FIFO `cmd`, `<verb> <key>=<value>... id=<n> by=<n>`, with the
//!   fields `mac=<AA:BB:CC:DD:EE:FF>` (pair, connect, disconnect, forget),
//!   `kind=headset|controller` (pair-first) and `job=<id>` (cancel); [`Request::line`], and
//!   [`crate::reqstate`] adds `id` and `by`;
//! - answer: in the `state` file (`version 1`), the lines `reply <id> ok` or
//!   `reply <id> fail <reason>` and `data <id> <line>` ([`crate::reqstate::Reply::of`]);
//! - progress of the long verbs (scan, pair-first, pair), which answer at once with
//!   `job <id>`: the `job.*` lines of the state; the reconnection: its `reconnect.*` lines;
//!   the last known `power`, `adapter` and `headset` are there too.
//!
//! [`Bluetooth`] is what the panel needs: the prototype's `Lume.system.bt` plus the revision
//! of 2026-12-01 (pair the first device of a type, forget all, the reconnection rows). The
//! quick calls block until the answer or their timeout, so lume-ui runs them off the render
//! loop ([`crate::wifi::in_thread`]); a job is followed by reading [`Bluetooth::job`] on each
//! frame (one small file), or with [`wait_job`] in a thread.
//!
//! When the panel opens, and after `set_on(true)`, the panel calls [`Bluetooth::scan`] (the
//! search starts by itself, recommendations 2 and 3 of 7.1); `set_on(true)` already starts the
//! reconnection.

use std::fmt;
use std::io;
use std::path::PathBuf;
use std::sync::atomic::{AtomicBool, AtomicU64, Ordering};
use std::sync::Mutex;
use std::thread;
use std::time::{Duration, Instant};

use crate::reqstate::{self, CallError, Caller};

/// The versions of the `bt/state` this build reads (the writer, `lume-btd`, writes the last).
pub const VERSIONS: &[u32] = &[1];

/// The discovery of a search and of "pair the first": 15 s.
pub const SEARCH_SECS: u32 = 15;

// ---- fields --------------------------------------------------------------------------------

/// `AA:BB:CC:DD:EE:FF`, uppercase hex: the only form the helper takes.
pub fn valid_mac(s: &str) -> bool {
    let b = s.as_bytes();
    b.len() == 17
        && b.iter().enumerate().all(|(i, c)| if i % 3 == 2 { *c == b':' } else { c.is_ascii_digit() || (b'A'..=b'F').contains(c) })
}

/// A device name in hex (as the helper sends it) back to text; invalid bytes replaced.
pub fn unhex_name(s: &str) -> String {
    crate::wifi::unhex(s).map(|b| String::from_utf8_lossy(&b).into_owned()).unwrap_or_default()
}

/// What a device is, for the icon, the order of the found list and "pair the first".
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Kind {
    /// Headphones, a headset or a speaker (A2DP): one at a time is the sound output.
    Headset,
    /// A gamepad or a joystick: becomes the next player.
    Controller,
    Other,
}

impl Kind {
    pub fn name(self) -> &'static str {
        match self {
            Kind::Headset => "headset",
            Kind::Controller => "controller",
            Kind::Other => "other",
        }
    }

    pub fn parse(s: &str) -> Kind {
        match s {
            "headset" => Kind::Headset,
            "controller" => Kind::Controller,
            _ => Kind::Other,
        }
    }
}

/// A paired or a found device.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Device {
    pub mac: String,
    pub kind: Kind,
    pub name: String,
    pub connected: bool,
}

impl Device {
    /// `<mac> <kind> <name hex>` (job `device`, `found`) or `<mac> <kind> <0|1> <name hex>`
    /// (`paired`'s `dev`).
    fn parse(fields: &str, with_connected: bool) -> Option<Device> {
        let f: Vec<&str> = fields.split(' ').collect();
        let (mac, kind, connected, name) = match (with_connected, &f[..]) {
            (false, [m, k, n]) => (*m, *k, false, *n),
            (false, [m, k]) => (*m, *k, false, ""),
            (true, [m, k, c, n]) => (*m, *k, *c == "1", *n),
            (true, [m, k, c]) => (*m, *k, *c == "1", ""),
            _ => return None,
        };
        valid_mac(mac).then(|| Device { mac: mac.to_string(), kind: Kind::parse(kind), name: unhex_name(name), connected })
    }
}

// ---- protocol ------------------------------------------------------------------------------

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Verb {
    Status,
    On,
    Off,
    Paired,
    Scan,
    PairFirst,
    Pair,
    Cancel,
    Connect,
    Disconnect,
    Forget,
    ForgetAll,
    Reconnect,
    Save,
}

impl Verb {
    pub fn name(self) -> &'static str {
        match self {
            Verb::Status => "status",
            Verb::On => "on",
            Verb::Off => "off",
            Verb::Paired => "paired",
            Verb::Scan => "scan",
            Verb::PairFirst => "pair-first",
            Verb::Pair => "pair",
            Verb::Cancel => "cancel",
            Verb::Connect => "connect",
            Verb::Disconnect => "disconnect",
            Verb::Forget => "forget",
            Verb::ForgetAll => "forget-all",
            Verb::Reconnect => "reconnect",
            Verb::Save => "save",
        }
    }

    fn needs_mac(self) -> bool {
        matches!(self, Verb::Pair | Verb::Connect | Verb::Disconnect | Verb::Forget)
    }
}

/// One request to the helper.
#[derive(Debug, Clone)]
pub struct Request {
    pub verb: Verb,
    pub mac: Option<String>,
    pub kind: Option<Kind>,
    /// Only `cancel`: the job it may stop (a newer job is left alone).
    pub job: Option<u64>,
}

impl Request {
    /// `cancel` of the job `id` only.
    pub fn cancel_job(id: u64) -> Request {
        Request { verb: Verb::Cancel, mac: None, kind: None, job: Some(id) }
    }

    pub fn new(verb: Verb) -> Request {
        Request { verb, mac: None, kind: None, job: None }
    }

    pub fn with_mac(verb: Verb, mac: &str) -> Request {
        Request { verb, mac: Some(mac.to_string()), kind: None, job: None }
    }

    /// The request line (no `id` and no `by`), checked the way the helper checks it (it
    /// refuses anything else): `<verb>` and its `key=value` fields.
    pub fn line(&self) -> Result<String> {
        let bad = |m: String| Err(BtError::Invalid(m));
        match &self.mac {
            Some(_) if !self.verb.needs_mac() => return bad(format!("{}: no address expected", self.verb.name())),
            Some(m) if !valid_mac(m) => return bad("address AA:BB:CC:DD:EE:FF".into()),
            None if self.verb.needs_mac() => return bad(format!("{}: address needed", self.verb.name())),
            _ => {}
        }
        match (self.verb, self.kind) {
            (Verb::PairFirst, Some(Kind::Headset | Kind::Controller)) => {}
            (Verb::PairFirst, _) => return bad("pair-first: headset or controller".into()),
            (_, Some(_)) => return bad(format!("{}: no kind expected", self.verb.name())),
            _ => {}
        }
        if self.job.is_some() && self.verb != Verb::Cancel {
            return bad(format!("{}: no job expected", self.verb.name()));
        }
        let mut out = self.verb.name().to_string();
        if let Some(m) = &self.mac {
            out.push_str(&format!(" mac={m}"));
        }
        if let Some(k) = self.kind {
            out.push_str(&format!(" kind={}", k.name()));
        }
        if let Some(j) = self.job {
            out.push_str(&format!(" job={j}"));
        }
        Ok(out)
    }
}

pub use crate::reqstate::Reply;

/// The prototype's `status()`.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Status {
    pub on: bool,
    /// The controller's address; `None` without a dongle.
    pub adapter: Option<String>,
    /// The headset the reconnection brings back.
    pub last_headset: Option<String>,
}

impl Status {
    pub fn parse(lines: &[String]) -> Status {
        let mut st = Status { on: false, adapter: None, last_headset: None };
        for l in lines {
            let (k, v) = l.split_once(' ').unwrap_or((l, ""));
            match k {
                "power" => st.on = v == "on",
                "adapter" if valid_mac(v) => st.adapter = Some(v.to_string()),
                "headset" if valid_mac(v) => st.last_headset = Some(v.to_string()),
                _ => {}
            }
        }
        st
    }
}

/// `dev` lines of `paired`.
pub fn parse_paired(lines: &[String]) -> Vec<Device> {
    lines.iter().filter_map(|l| Device::parse(l.strip_prefix("dev ")?, true)).collect()
}

/// What a job does.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum JobWhat {
    /// The 15 s search of the panel (the found list).
    Scan,
    /// Pair, trust and connect the first device of that kind in pairing mode.
    PairFirst(Kind),
    /// Pair, trust and connect a device chosen in the found list.
    Pair,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum JobState {
    Starting,
    /// "Procurando… N s": [`Job::left`] holds the seconds.
    Searching,
    Pairing,
    Connecting,
    /// Paired and connected (or, for a scan, the search ended).
    Done,
    /// Pair the first: nothing of that kind in 15 s.
    Nothing,
    /// `pair` (the device refused) or `connect`.
    Failed(String),
    /// Cancelled (by [`Bluetooth::cancel`], by a new job or by turning Bluetooth off); a
    /// half-done pairing was undone.
    Cancelled,
}

impl JobState {
    fn parse(s: &str) -> JobState {
        match s {
            "starting" => JobState::Starting,
            "searching" => JobState::Searching,
            "pairing" => JobState::Pairing,
            "connecting" => JobState::Connecting,
            "done" => JobState::Done,
            "nothing" => JobState::Nothing,
            "cancelled" => JobState::Cancelled,
            o => JobState::Failed(o.strip_prefix("fail ").unwrap_or(o).to_string()),
        }
    }

    pub fn finished(&self) -> bool {
        matches!(self, JobState::Done | JobState::Nothing | JobState::Failed(_) | JobState::Cancelled)
    }
}

/// The job file.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Job {
    pub id: Option<u64>,
    pub what: Option<JobWhat>,
    pub state: JobState,
    /// Seconds left of the search.
    pub left: Option<u32>,
    /// The device being paired.
    pub device: Option<Device>,
    /// A scan: the devices found, headsets first, then controllers, then the rest.
    pub found: Vec<Device>,
}

impl Job {
    pub fn parse(text: &str) -> Option<Job> {
        let mut job = Job { id: None, what: None, state: JobState::Starting, left: None, device: None, found: Vec::new() };
        let mut has_state = false;
        for l in text.lines() {
            let (k, v) = l.split_once(' ').unwrap_or((l, ""));
            match k {
                "id" => job.id = v.parse().ok(),
                "what" => {
                    job.what = match v.split_once(' ').unwrap_or((v, "")) {
                        ("scan", _) => Some(JobWhat::Scan),
                        ("pair-first", k) => Some(JobWhat::PairFirst(Kind::parse(k))),
                        ("pair", _) => Some(JobWhat::Pair),
                        _ => None,
                    }
                }
                "state" => {
                    job.state = JobState::parse(v);
                    has_state = true;
                }
                "left" => job.left = v.parse().ok(),
                "device" => job.device = Device::parse(v, false),
                "found" => job.found.extend(Device::parse(v, false)),
                _ => {}
            }
        }
        has_state.then_some(job)
    }
}

/// One row of the reconnection ("Reconectando…").
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ReconnectState {
    Reconnecting,
    Connected,
    /// It did not answer: the row goes back to no state.
    Failed,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Reconnect {
    /// (address, kind, state): the last headset first, then the controllers.
    pub devices: Vec<(String, Kind, ReconnectState)>,
    pub done: bool,
}

impl Reconnect {
    pub fn parse(text: &str) -> Option<Reconnect> {
        let mut r = Reconnect { devices: Vec::new(), done: false };
        let mut has_state = false;
        for l in text.lines() {
            let f: Vec<&str> = l.split(' ').collect();
            match f[..] {
                ["device", mac, kind, st] if valid_mac(mac) => {
                    let st = match st {
                        "connected" => ReconnectState::Connected,
                        "failed" => ReconnectState::Failed,
                        _ => ReconnectState::Reconnecting,
                    };
                    r.devices.push((mac.to_string(), Kind::parse(kind), st));
                }
                ["state", s] => {
                    r.done = s == "done";
                    has_state = true;
                }
                _ => {}
            }
        }
        has_state.then_some(r)
    }

    /// The state of one address, for its row in Pareados.
    pub fn state_of(&self, mac: &str) -> Option<ReconnectState> {
        self.devices.iter().find(|d| d.0 == mac).map(|d| d.2)
    }
}

#[derive(Debug)]
pub enum BtError {
    /// No request folder: the service is not running.
    NoService,
    /// No answer within the call's time.
    Timeout,
    /// `fail <reason>`: `off`, `noadapter`, `not paired`, `not connected`, ...
    Refused(String),
    /// A request the helper would refuse (checked before sending).
    Invalid(String),
    Io(io::Error),
}

impl fmt::Display for BtError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            BtError::NoService => f.write_str("bluetooth service not running"),
            BtError::Timeout => f.write_str("bluetooth service did not answer in time"),
            BtError::Refused(r) => write!(f, "bluetooth request refused: {r}"),
            BtError::Invalid(r) => write!(f, "invalid bluetooth request: {r}"),
            BtError::Io(e) => write!(f, "bluetooth request: {e}"),
        }
    }
}

impl std::error::Error for BtError {}

pub type Result<T> = std::result::Result<T, BtError>;

/// What the Bluetooth panel needs. Every call but [`Bluetooth::job`] and
/// [`Bluetooth::reconnect_status`] (a file read) may block.
pub trait Bluetooth: Send + Sync {
    fn status(&self) -> Result<Status>;
    /// On also starts the reconnection; off stops the job, the reconnection and the headset
    /// output. The state goes to the card.
    fn set_on(&self, on: bool) -> Result<()>;
    fn paired(&self) -> Result<Vec<Device>>;
    /// Starts the 15 s search; the job id.
    fn scan(&self) -> Result<u64>;
    /// Starts "pair the first device of this kind" (headset or controller); the job id.
    fn pair_first(&self, kind: Kind) -> Result<u64>;
    /// Starts pairing a found device; the job id.
    fn pair(&self, mac: &str) -> Result<u64>;
    /// The progress of the last job, `None` before any.
    fn job(&self) -> Result<Option<Job>>;
    /// Stops the running job; a pairing in progress is undone.
    fn cancel(&self) -> Result<()>;
    /// Stops the job `id` only if it is still the running one: a newer job that replaced it is
    /// left alone. The client asks the helper (`cancel` with `job <id>`), which checks and stops
    /// in one request; this default checks the job file first (not atomic, for test backends).
    fn cancel_job(&self, id: u64) -> Result<()> {
        if self.job()?.is_some_and(|j| j.id == Some(id) && !j.state.finished()) {
            self.cancel()?;
        }
        Ok(())
    }
    fn connect(&self, mac: &str) -> Result<()>;
    fn disconnect(&self, mac: &str) -> Result<()>;
    /// From BlueZ and from the card.
    fn forget(&self, mac: &str) -> Result<()>;
    /// Every device, from BlueZ and from the card.
    fn forget_all(&self) -> Result<()>;
    fn reconnect(&self) -> Result<()>;
    /// The rows of the reconnection, `None` before any.
    fn reconnect_status(&self) -> Result<Option<Reconnect>>;
}

/// Follows the job `id` until it ends, `timeout` passes (the job is cancelled, `Timeout`) or
/// `cancel` is set (the job is cancelled and its last state returned). `progress` sees every
/// state read (the countdown). For a thread of the panel. Both cancels go through
/// [`Bluetooth::cancel_job`]: a newer job that replaced this one is never stopped by this
/// waiter (the cancel flag then returns this job as cancelled).
pub fn wait_job(
    bt: &dyn Bluetooth,
    id: u64,
    timeout: Duration,
    poll: Duration,
    cancel: &AtomicBool,
    mut progress: impl FnMut(&Job),
) -> Result<Job> {
    let deadline = Instant::now() + timeout;
    loop {
        if cancel.load(Ordering::Relaxed) {
            bt.cancel_job(id)?;
            return Ok(match bt.job()? {
                Some(job) if job.id == Some(id) => job,
                _ => Job { id: Some(id), what: None, state: JobState::Cancelled, left: None, device: None, found: Vec::new() },
            });
        }
        if let Some(job) = bt.job()? {
            if job.id == Some(id) || (job.id.is_none() && job.state == JobState::Cancelled) {
                progress(&job);
                if job.state.finished() {
                    return Ok(job);
                }
            }
        }
        if Instant::now() >= deadline {
            let _ = bt.cancel_job(id);
            return Err(BtError::Timeout);
        }
        thread::sleep(poll);
    }
}

// ---- the client of lume-btd ----------------------------------------------------------------

/// Service folder (`state` and `cmd`): `$LUME_RUN/bt` (default `/run/lume/bt`).
pub fn request_dir() -> PathBuf {
    crate::paths::BT.path()
}

impl From<CallError> for BtError {
    fn from(e: CallError) -> BtError {
        match e {
            CallError::NotRunning => BtError::NoService,
            CallError::Timeout => BtError::Timeout,
            CallError::Busy => BtError::Refused("busy".into()),
            CallError::Invalid(what) => BtError::Invalid(what.into()),
            CallError::Unavailable(why) => BtError::Refused(why),
            CallError::Io(e) => BtError::Io(e),
        }
    }
}

/// How long each kind of call waits for its answer. The helper serves one request at a time.
#[derive(Debug, Clone, Copy)]
pub struct Timeouts {
    pub quick: Duration,
    /// connect (10 s in the helper, plus the headset output), forget all.
    pub slow: Duration,
}

impl Default for Timeouts {
    fn default() -> Timeouts {
        Timeouts { quick: Duration::from_secs(10), slow: Duration::from_secs(30) }
    }
}

/// The client of `lume-btd`.
#[derive(Debug)]
pub struct Client {
    pub timeouts: Timeouts,
    caller: Caller,
}

impl Default for Client {
    fn default() -> Client {
        Client::new(request_dir())
    }
}

static NEXT_ID: AtomicU64 = AtomicU64::new(1);

impl Client {
    /// The helper whose service folder is `dir`, the answer looked for every 50 ms.
    pub fn new(dir: PathBuf) -> Client {
        Client::with_poll(dir, Duration::from_millis(50))
    }

    pub fn with_poll(dir: PathBuf, poll: Duration) -> Client {
        Client { timeouts: Timeouts::default(), caller: Caller::new("bt", dir, VERSIONS, poll) }
    }

    /// One request and its answer, within `timeout`.
    pub fn call(&self, req: &Request, timeout: Duration) -> Result<Reply> {
        let line = req.line()?;
        Ok(self.caller.call(&NEXT_ID, &line, timeout)?)
    }

    fn ok(&self, req: &Request, timeout: Duration) -> Result<Vec<String>> {
        match self.call(req, timeout)? {
            Reply::Ok(lines) => Ok(lines),
            Reply::Fail(r) => Err(BtError::Refused(r)),
        }
    }

    /// A job verb: the id of `job <id>`.
    fn start(&self, req: &Request) -> Result<u64> {
        let lines = self.ok(req, self.timeouts.quick)?;
        lines
            .iter()
            .find_map(|l| l.strip_prefix("job ")?.parse().ok())
            .ok_or_else(|| BtError::Refused("no job id".into()))
    }

    /// The lines of the state that start with `prefix` (`job.`, `reconnect.`) as the text
    /// the progress parsers read; `None` while the helper has no state (not running, or a
    /// version this build does not read, which the reader logged once).
    fn section(&self, prefix: &str) -> Option<String> {
        self.caller.state().ok().map(|s| reqstate::section(&s, prefix))
    }
}

impl Bluetooth for Client {
    fn status(&self) -> Result<Status> {
        Ok(Status::parse(&self.ok(&Request::new(Verb::Status), self.timeouts.quick)?))
    }

    fn set_on(&self, on: bool) -> Result<()> {
        self.ok(&Request::new(if on { Verb::On } else { Verb::Off }), self.timeouts.quick).map(|_| ())
    }

    fn paired(&self) -> Result<Vec<Device>> {
        Ok(parse_paired(&self.ok(&Request::new(Verb::Paired), self.timeouts.quick)?))
    }

    fn scan(&self) -> Result<u64> {
        self.start(&Request::new(Verb::Scan))
    }

    fn pair_first(&self, kind: Kind) -> Result<u64> {
        self.start(&Request { verb: Verb::PairFirst, mac: None, kind: Some(kind), job: None })
    }

    fn pair(&self, mac: &str) -> Result<u64> {
        self.start(&Request::with_mac(Verb::Pair, mac))
    }

    fn job(&self) -> Result<Option<Job>> {
        Ok(self.section("job.").and_then(|t| Job::parse(&t)))
    }

    fn cancel(&self) -> Result<()> {
        self.ok(&Request::new(Verb::Cancel), self.timeouts.quick).map(|_| ())
    }

    fn cancel_job(&self, id: u64) -> Result<()> {
        self.ok(&Request::cancel_job(id), self.timeouts.quick).map(|_| ())
    }

    fn connect(&self, mac: &str) -> Result<()> {
        self.ok(&Request::with_mac(Verb::Connect, mac), self.timeouts.slow).map(|_| ())
    }

    fn disconnect(&self, mac: &str) -> Result<()> {
        self.ok(&Request::with_mac(Verb::Disconnect, mac), self.timeouts.quick).map(|_| ())
    }

    fn forget(&self, mac: &str) -> Result<()> {
        self.ok(&Request::with_mac(Verb::Forget, mac), self.timeouts.quick).map(|_| ())
    }

    fn forget_all(&self) -> Result<()> {
        self.ok(&Request::new(Verb::ForgetAll), self.timeouts.slow).map(|_| ())
    }

    fn reconnect(&self) -> Result<()> {
        self.ok(&Request::new(Verb::Reconnect), self.timeouts.quick).map(|_| ())
    }

    fn reconnect_status(&self) -> Result<Option<Reconnect>> {
        Ok(self.section("reconnect.").and_then(|t| Reconnect::parse(&t)))
    }
}

// ---- fake backend (screen tests, the prototype's simulation) --------------------------------

/// A made-up device of the fake.
#[derive(Debug, Clone)]
pub struct FakeDev {
    pub mac: String,
    pub name: String,
    pub kind: Kind,
    pub paired: bool,
    pub connected: bool,
    /// In pairing mode (a search finds it).
    pub pairing_mode: bool,
    /// Switched off: a connection fails.
    pub away: bool,
}

#[derive(Debug)]
pub struct FakeJob {
    pub job: Job,
    /// Searching steps left before "nothing".
    pub search_steps: u32,
    target: Option<String>,
}

#[derive(Debug)]
pub struct FakeState {
    pub on: bool,
    pub adapter: bool,
    pub devices: Vec<FakeDev>,
    pub last_headset: Option<String>,
    /// The addresses saved on the card.
    pub card: Vec<String>,
    pub job: Option<FakeJob>,
    pub reconnect: Option<Reconnect>,
    /// Searching steps of "pair the first" before "nothing" (each [`Bluetooth::job`] call is
    /// one step).
    pub search_steps: u32,
    next_id: u64,
    /// Every call, in order.
    pub calls: Vec<String>,
}

/// The fake: the prototype's simulated backend (`BT_SIM` in `system.js`), with no delay. A job
/// moves one step per [`Bluetooth::job`] call: searching, then pairing, connecting and done
/// (or nothing after `search_steps` searching steps).
#[derive(Debug)]
pub struct Fake(pub Mutex<FakeState>);

impl Fake {
    /// The prototype's made-up devices: "Fone sem fio" (paired, connected, the last headset),
    /// "Controle" (paired, switched off), and in pairing mode "Fone esportivo", "Controle sem
    /// fio" and a keyboard.
    pub fn prototype() -> Fake {
        let d = |mac: &str, name: &str, kind, paired, connected, pairing_mode, away| FakeDev {
            mac: mac.into(),
            name: name.into(),
            kind,
            paired,
            connected,
            pairing_mode,
            away,
        };
        Fake(Mutex::new(FakeState {
            on: true,
            adapter: true,
            devices: vec![
                d("11:11:11:11:11:01", "Fone sem fio", Kind::Headset, true, true, false, false),
                d("22:22:22:22:22:01", "Controle", Kind::Controller, true, false, false, true),
                d("22:22:22:22:22:02", "Controle sem fio", Kind::Controller, false, false, true, false),
                d("11:11:11:11:11:02", "Fone esportivo", Kind::Headset, false, false, true, false),
                d("33:33:33:33:33:01", "Teclado", Kind::Other, false, false, true, false),
            ],
            last_headset: Some("11:11:11:11:11:01".into()),
            card: vec!["11:11:11:11:11:01".into(), "22:22:22:22:22:01".into()],
            job: None,
            reconnect: None,
            search_steps: 3,
            next_id: 1,
            calls: Vec::new(),
        }))
    }

    fn with<T>(&self, call: &str, f: impl FnOnce(&mut FakeState) -> T) -> T {
        let mut s = self.0.lock().unwrap_or_else(|e| e.into_inner());
        s.calls.push(call.to_string());
        f(&mut s)
    }
}

impl FakeState {
    fn dev(&self, mac: &str) -> Option<&FakeDev> {
        self.devices.iter().find(|d| d.mac == mac)
    }

    fn device(d: &FakeDev) -> Device {
        Device { mac: d.mac.clone(), kind: d.kind, name: d.name.clone(), connected: d.connected }
    }

    fn found(&self) -> Vec<Device> {
        let mut v: Vec<Device> = self.devices.iter().filter(|d| d.pairing_mode && !d.paired).map(FakeState::device).collect();
        v.sort_by_key(|d| match d.kind {
            Kind::Headset => 0,
            Kind::Controller => 1,
            Kind::Other => 2,
        });
        v
    }

    /// Connects, one headset at a time; the last headset remembered.
    fn connect(&mut self, mac: &str) -> bool {
        let Some(kind) = self.dev(mac).filter(|d| d.paired && !d.away && self.on).map(|d| d.kind) else {
            return false;
        };
        for d in self.devices.iter_mut() {
            if kind == Kind::Headset && d.kind == Kind::Headset && d.mac != mac {
                d.connected = false;
            }
            if d.mac == mac {
                d.connected = true;
            }
        }
        if kind == Kind::Headset {
            self.last_headset = Some(mac.to_string());
        }
        true
    }

    fn unpair(&mut self, mac: &str) {
        if let Some(d) = self.devices.iter_mut().find(|d| d.mac == mac) {
            d.paired = false;
            d.connected = false;
        }
        self.card.retain(|m| m != mac);
        if self.last_headset.as_deref() == Some(mac) {
            self.last_headset = None;
        }
    }

    fn start(&mut self, what: JobWhat, target: Option<String>) -> u64 {
        self.cancel_job();
        let id = self.next_id;
        self.next_id += 1;
        let job = Job { id: Some(id), what: Some(what), state: JobState::Starting, left: Some(SEARCH_SECS), device: None, found: Vec::new() };
        self.job = Some(FakeJob { job, search_steps: self.search_steps, target });
        id
    }

    fn cancel_job(&mut self) -> bool {
        let Some(mut fj) = self.job.take() else { return false };
        if fj.job.state.finished() {
            self.job = Some(fj);
            return false;
        }
        if matches!(fj.job.state, JobState::Pairing | JobState::Connecting) {
            if let Some(m) = fj.target.clone() {
                self.unpair(&m);
            }
        }
        fj.job.state = JobState::Cancelled;
        fj.job.left = None;
        self.job = Some(fj);
        true
    }

    /// One step of the running job.
    fn step(&mut self) {
        let Some(mut fj) = self.job.take() else { return };
        let what = fj.job.what;
        match (&fj.job.state, what) {
            (s, _) if s.finished() => {}
            (_, Some(JobWhat::Scan)) => {
                fj.job.found = self.found();
                fj.job.state = JobState::Done;
                fj.job.left = None;
            }
            (JobState::Starting | JobState::Searching, Some(JobWhat::PairFirst(kind))) => {
                let first = self.found().into_iter().find(|d| d.kind == kind);
                match first {
                    Some(d) if fj.job.state == JobState::Searching => {
                        fj.target = Some(d.mac.clone());
                        fj.job.device = Some(d);
                        fj.job.state = JobState::Pairing;
                        fj.job.left = None;
                    }
                    _ if fj.search_steps == 0 => {
                        fj.job.state = JobState::Nothing;
                        fj.job.left = None;
                    }
                    _ => {
                        fj.search_steps -= 1;
                        let left = fj.job.left.unwrap_or(SEARCH_SECS);
                        // the first searching step shows the whole 15 s
                        fj.job.left = Some(if fj.job.state == JobState::Searching { left.saturating_sub(1) } else { left });
                        fj.job.state = JobState::Searching;
                    }
                }
            }
            (JobState::Starting | JobState::Searching, Some(JobWhat::Pair)) => {
                let d = fj.target.as_deref().and_then(|m| self.dev(m)).map(FakeState::device);
                fj.job.device = d;
                fj.job.state = JobState::Pairing;
                fj.job.left = None;
            }
            (JobState::Pairing, _) => {
                let mac = fj.target.clone().unwrap_or_default();
                match self.devices.iter_mut().find(|d| d.mac == mac && d.pairing_mode) {
                    Some(d) => {
                        d.paired = true;
                        fj.job.state = JobState::Connecting;
                    }
                    None => fj.job.state = JobState::Failed("pair".into()),
                }
            }
            (JobState::Connecting, _) => {
                let mac = fj.target.clone().unwrap_or_default();
                if self.connect(&mac) {
                    if let Some(d) = self.devices.iter_mut().find(|d| d.mac == mac) {
                        d.pairing_mode = false;
                    }
                    self.card.push(mac.clone());
                    fj.job.device = self.dev(&mac).map(FakeState::device);
                    fj.job.state = JobState::Done;
                } else {
                    self.unpair(&mac);
                    fj.job.state = JobState::Failed("connect".into());
                }
            }
            _ => {}
        }
        self.job = Some(fj);
    }

    fn reconnect(&mut self) {
        let mut list: Vec<(String, Kind)> = Vec::new();
        if let Some(h) = self.last_headset.clone().filter(|h| self.dev(h).is_some_and(|d| d.paired && !d.connected)) {
            list.push((h, Kind::Headset));
        }
        list.extend(self.devices.iter().filter(|d| d.paired && !d.connected && d.kind == Kind::Controller).map(|d| (d.mac.clone(), d.kind)));
        let devices = list
            .into_iter()
            .map(|(m, k)| {
                let st = if self.connect(&m) { ReconnectState::Connected } else { ReconnectState::Failed };
                (m, k, st)
            })
            .collect();
        self.reconnect = Some(Reconnect { devices, done: true });
    }
}

impl Bluetooth for Fake {
    fn status(&self) -> Result<Status> {
        self.with("status", |s| {
            if !s.adapter {
                return Ok(Status { on: false, adapter: None, last_headset: s.last_headset.clone() });
            }
            Ok(Status { on: s.on, adapter: Some("00:1A:7D:DA:71:13".into()), last_headset: s.last_headset.clone() })
        })
    }

    fn set_on(&self, on: bool) -> Result<()> {
        self.with(if on { "on" } else { "off" }, |s| {
            if !s.adapter {
                return Err(BtError::Refused("noadapter".into()));
            }
            s.on = on;
            if on {
                s.reconnect();
            } else {
                s.cancel_job();
                s.devices.iter_mut().for_each(|d| d.connected = false);
            }
            Ok(())
        })
    }

    fn paired(&self) -> Result<Vec<Device>> {
        Ok(self.with("paired", |s| s.devices.iter().filter(|d| d.paired).map(FakeState::device).collect()))
    }

    fn scan(&self) -> Result<u64> {
        self.with("scan", |s| if s.on { Ok(s.start(JobWhat::Scan, None)) } else { Err(BtError::Refused("off".into())) })
    }

    fn pair_first(&self, kind: Kind) -> Result<u64> {
        if kind == Kind::Other {
            return Err(BtError::Invalid("pair-first: headset or controller".into()));
        }
        self.with("pair-first", |s| if s.on { Ok(s.start(JobWhat::PairFirst(kind), None)) } else { Err(BtError::Refused("off".into())) })
    }

    fn pair(&self, mac: &str) -> Result<u64> {
        if !valid_mac(mac) {
            return Err(BtError::Invalid("address".into()));
        }
        self.with("pair", |s| if s.on { Ok(s.start(JobWhat::Pair, Some(mac.to_string()))) } else { Err(BtError::Refused("off".into())) })
    }

    fn job(&self) -> Result<Option<Job>> {
        Ok(self.with("job", |s| {
            s.step();
            s.job.as_ref().map(|j| j.job.clone())
        }))
    }

    fn cancel(&self) -> Result<()> {
        self.with("cancel", |s| s.cancel_job());
        Ok(())
    }

    fn cancel_job(&self, id: u64) -> Result<()> {
        self.with("cancel-job", |s| {
            if s.job.as_ref().is_some_and(|j| j.job.id == Some(id)) {
                s.cancel_job();
            }
        });
        Ok(())
    }

    fn connect(&self, mac: &str) -> Result<()> {
        self.with("connect", |s| if s.connect(mac) { Ok(()) } else { Err(BtError::Refused("not connected".into())) })
    }

    fn disconnect(&self, mac: &str) -> Result<()> {
        self.with("disconnect", |s| s.devices.iter_mut().filter(|d| d.mac == mac).for_each(|d| d.connected = false));
        Ok(())
    }

    fn forget(&self, mac: &str) -> Result<()> {
        self.with("forget", |s| s.unpair(mac));
        Ok(())
    }

    fn forget_all(&self) -> Result<()> {
        self.with("forget-all", |s| {
            s.cancel_job();
            let all: Vec<String> = s.devices.iter().filter(|d| d.paired).map(|d| d.mac.clone()).collect();
            all.iter().for_each(|m| s.unpair(m));
            s.card.clear();
            s.last_headset = None;
        });
        Ok(())
    }

    fn reconnect(&self) -> Result<()> {
        self.with("reconnect", |s| s.reconnect());
        Ok(())
    }

    fn reconnect_status(&self) -> Result<Option<Reconnect>> {
        Ok(self.with("reconnect-status", |s| s.reconnect.clone()))
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::fs;

    fn tmpdir(name: &str) -> crate::testdir::TestDir {
        crate::testdir::TestDir::create(&format!("lume-bt-{name}"))
    }

    fn l(v: &[&str]) -> Vec<String> {
        v.iter().map(|s| s.to_string()).collect()
    }

    const HS: &str = "11:11:11:11:11:01";

    #[test]
    fn addresses_like_the_helper() {
        assert!(valid_mac(HS) && valid_mac("AB:CD:EF:01:23:45"));
        for bad in ["ab:cd:ef:01:23:45", "11:11:11:11:11", "11-11-11-11-11-01", "11:11:11:11:11:0G", "11:11:11:11:11:011"] {
            assert!(!valid_mac(bad), "{bad}");
        }
    }

    /// The request lines of the contract (docs/SERVICOS.md section 7): the same ones
    /// tests/net/test_btd.sh feeds the helper, the two sides of the format.
    #[test]
    fn requests_are_the_lines_the_helper_reads() {
        assert_eq!(Request::new(Verb::Status).line().unwrap(), "status");
        assert_eq!(Request::with_mac(Verb::Forget, HS).line().unwrap(), format!("forget mac={HS}"));
        let pf = Request { verb: Verb::PairFirst, mac: None, kind: Some(Kind::Controller), job: None };
        assert_eq!(pf.line().unwrap(), "pair-first kind=controller");
        assert_eq!(Request::new(Verb::ForgetAll).line().unwrap(), "forget-all");
        assert_eq!(Request::new(Verb::Cancel).line().unwrap(), "cancel");
        assert_eq!(Request::cancel_job(42).line().unwrap(), "cancel job=42");
        // every line is of the frozen format of the cmd channel (verb, then key=value words)
        for r in [Request::new(Verb::Scan), Request::with_mac(Verb::Pair, HS), Request::cancel_job(42), pf.clone()] {
            let line = r.line().unwrap();
            assert!(crate::contract::check_request(&format!("{line} id=7 by=1234")).is_ok(), "{line}");
            assert_eq!(crate::contract::parse_request(&line).unwrap().0, r.verb.name());
        }
        let bad = [
            Request::new(Verb::Connect),
            Request::with_mac(Verb::Connect, "aa:bb:cc:dd:ee:ff"),
            Request::with_mac(Verb::Status, HS),
            Request { verb: Verb::PairFirst, mac: None, kind: None, job: None },
            Request { verb: Verb::PairFirst, mac: None, kind: Some(Kind::Other), job: None },
            Request { verb: Verb::Scan, mac: None, kind: Some(Kind::Headset), job: None },
            Request { verb: Verb::Scan, mac: None, kind: None, job: Some(7) },
        ];
        for r in bad {
            assert!(r.line().is_err(), "{r:?}");
        }
    }

    #[test]
    fn answers_parse() {
        let st = Status::parse(&l(&["power on", "adapter 00:1A:7D:DA:71:13", &format!("headset {HS}")]));
        assert_eq!(st, Status { on: true, adapter: Some("00:1A:7D:DA:71:13".into()), last_headset: Some(HS.into()) });
        assert_eq!(Status::parse(&l(&["power off", "adapter -"])).adapter, None);
        let p = parse_paired(&l(&[&format!("dev {HS} headset 1 466f6e65"), "dev 22:22:22:22:22:01 controller 0 ", "dev bad"]));
        assert_eq!(p.len(), 2);
        assert_eq!(p[0], Device { mac: HS.into(), kind: Kind::Headset, name: "Fone".into(), connected: true });
        assert_eq!((p[1].kind, p[1].name.as_str(), p[1].connected), (Kind::Controller, "", false));
    }

    #[test]
    fn job_and_reconnect_files_parse() {
        let j = Job::parse(&format!(
            "id 42\nwhat pair-first headset\nstate pairing\ndevice {HS} headset 466f6e65\n"
        ))
        .unwrap();
        assert_eq!(j.id, Some(42));
        assert_eq!(j.what, Some(JobWhat::PairFirst(Kind::Headset)));
        assert_eq!(j.state, JobState::Pairing);
        assert_eq!(j.device.as_ref().unwrap().name, "Fone");
        let s = Job::parse("id 7\nwhat scan\nstate searching\nleft 12\nfound 11:11:11:11:11:02 headset 61\nfound 22:22:22:22:22:02 controller 62\n").unwrap();
        assert_eq!((s.left, s.found.len(), s.found[1].kind), (Some(12), 2, Kind::Controller));
        assert_eq!(Job::parse("id 7\nstate fail connect\n").unwrap().state, JobState::Failed("connect".into()));
        assert!(Job::parse("id 7\nstate nothing\n").unwrap().state.finished());
        assert!(!JobState::Searching.finished());
        assert_eq!(Job::parse("garbage\n"), None);
        let r = Reconnect::parse(&format!("device {HS} headset connected\ndevice 22:22:22:22:22:01 controller failed\ndevice 22:22:22:22:22:02 controller reconnecting\nstate running\n")).unwrap();
        assert!(!r.done);
        assert_eq!(r.state_of(HS), Some(ReconnectState::Connected));
        assert_eq!(r.state_of("22:22:22:22:22:01"), Some(ReconnectState::Failed));
        assert_eq!(r.state_of("22:22:22:22:22:02"), Some(ReconnectState::Reconnecting));
        assert!(Reconnect::parse("state done\n").unwrap().done);
    }

    fn fast_client(dir: PathBuf) -> Client {
        Client::with_poll(dir, Duration::from_millis(5))
    }

    /// The state of the contract, byte for byte what `lume-btd` writes in the example of
    /// tests/net/test_btd.sh and docs/SERVICOS.md section 7: the last status, a search in
    /// progress, the reconnection and the answers of three requests.
    const STATE: &str = "version 1\npid 812\npower on\nadapter 00:1A:7D:DA:71:13\nheadset 11:11:11:11:11:01\njob.id 7\njob.what scan\njob.state searching\njob.left 12\njob.found 11:11:11:11:11:02 headset 4361697861\njob.found 22:22:22:22:22:02 controller\nreconnect.device 11:11:11:11:11:01 headset connected\nreconnect.device 22:22:22:22:22:01 controller reconnecting\nreconnect.state running\nreply 7 ok\ndata 7 job 7\nreply 8 fail off\nreply 9 ok\ndata 9 power on\ndata 9 adapter 00:1A:7D:DA:71:13\ndata 9 headset 11:11:11:11:11:01\n";

    #[test]
    fn the_state_of_the_contract_is_read_as_the_helper_writes_it() {
        let d = tmpdir("state");
        fs::write(d.join("state"), STATE.replace("pid 812", &format!("pid {}", std::process::id()))).unwrap();
        let c = fast_client(d.to_path_buf());
        let job = c.job().unwrap().unwrap();
        assert_eq!((job.id, job.what, job.state.clone(), job.left), (Some(7), Some(JobWhat::Scan), JobState::Searching, Some(12)));
        assert_eq!(job.found.len(), 2);
        assert_eq!((job.found[0].name.as_str(), job.found[0].kind), ("Caixa", Kind::Headset));
        assert_eq!((job.found[1].name.as_str(), job.found[1].kind), ("", Kind::Controller));
        let r = c.reconnect_status().unwrap().unwrap();
        assert!(!r.done);
        assert_eq!(r.state_of("11:11:11:11:11:01"), Some(ReconnectState::Connected));
        assert_eq!(r.state_of("22:22:22:22:22:01"), Some(ReconnectState::Reconnecting));
        // the answers are the ones of the ids (the old reply files)
        let s = c.caller.state().unwrap();
        assert_eq!(s.get("power"), Some("on"));
        assert_eq!(Status::parse(&match Reply::of(&s, 9).unwrap() {
            Reply::Ok(l) => l,
            r => panic!("{r:?}"),
        }), Status { on: true, adapter: Some("00:1A:7D:DA:71:13".into()), last_headset: Some(HS.into()) });
        assert_eq!(Reply::of(&s, 8), Some(Reply::Fail("off".into())));
        // no job in the state: none; a state of a version this build does not read: none, logged once
        fs::write(d.join("state"), format!("version 1\npid {}\npower off\n", std::process::id())).unwrap();
        assert_eq!((c.job().unwrap(), c.reconnect_status().unwrap()), (None, None));
        fs::write(d.join("state"), "version 2\njob.id 1\njob.state done\n").unwrap();
        assert_eq!(c.job().unwrap(), None);
    }

    #[test]
    fn client_talks_to_the_helper_and_reads_the_progress() {
        let d = tmpdir("client");
        let h = reqstate::fakesvc::serve("bt", d.to_path_buf(), 3, |line| {
            if line.starts_with("pair-first ") {
                Reply::Ok(vec!["job 99".into()])
            } else if line.starts_with("status ") {
                Reply::Ok(vec!["power on".into(), "adapter 00:1A:7D:DA:71:13".into()])
            } else {
                Reply::Fail("off".into())
            }
        });
        let c = fast_client(d.to_path_buf());
        assert!(c.status().unwrap().on);
        assert_eq!(c.pair_first(Kind::Headset).unwrap(), 99);
        assert!(matches!(c.scan(), Err(BtError::Refused(r)) if r == "off"));
        let seen = h.join().unwrap();
        assert!(seen[1].starts_with("pair-first kind=headset id="), "{seen:?}");
        assert!(seen[0].starts_with("status id=") && seen[2].starts_with("scan id="), "{seen:?}");
        assert_eq!(c.job().unwrap(), None);
        assert_eq!(c.reconnect_status().unwrap(), None);
        let svc = c.caller.service().clone();
        svc.write_state(&crate::contract::State::new(1).with("pid", std::process::id().to_string()).with("job.id", "99").with("job.what", "pair-first headset").with("job.state", "done").with("reconnect.device", format!("{HS} headset connected")).with("reconnect.state", "done")).unwrap();
        assert_eq!(c.job().unwrap().unwrap().state, JobState::Done);
        assert!(c.reconnect_status().unwrap().unwrap().done);
    }

    #[test]
    fn client_without_service_or_answer() {
        let d = tmpdir("noanswer");
        let c = Client::new(d.join("missing"));
        assert!(matches!(c.status(), Err(BtError::NoService)));
        assert_eq!((c.job().unwrap(), c.reconnect_status().unwrap()), (None, None));
        // a helper that never answers
        let svc = crate::contract::Service::at("bt", d.to_path_buf(), VERSIONS);
        svc.write_state(&crate::contract::State::new(1)).unwrap();
        reqstate::fakesvc::mkfifo(&svc.cmd_path());
        let _held = fs::OpenOptions::new().read(true).write(true).open(svc.cmd_path()).unwrap();
        let mut c = fast_client(d.to_path_buf());
        c.timeouts.quick = Duration::from_millis(60);
        assert!(matches!(c.forget(HS), Err(BtError::Timeout)));
        // a request the helper would refuse is not sent
        assert!(matches!(c.forget("not-an-address"), Err(BtError::Invalid(_))));
    }

    fn fast() -> (Duration, Duration) {
        (Duration::from_secs(5), Duration::from_millis(1))
    }

    #[test]
    fn fake_pairs_the_first_headset_and_ignores_the_controller() {
        let f = Fake::prototype();
        let id = f.pair_first(Kind::Headset).unwrap();
        let mut seen = Vec::new();
        let (t, p) = fast();
        let job = wait_job(&f, id, t, p, &AtomicBool::new(false), |j| seen.push(j.state.clone())).unwrap();
        assert_eq!(job.state, JobState::Done);
        assert_eq!(job.device.as_ref().unwrap().name, "Fone esportivo");
        assert!(seen.contains(&JobState::Pairing) && seen.contains(&JobState::Connecting));
        let s = f.0.lock().unwrap();
        // the controller in pairing mode before it was left alone
        assert!(!s.dev("22:22:22:22:22:02").unwrap().paired);
        // one headset at a time: the old one disconnected, the new one is the last headset
        assert!(!s.dev(HS).unwrap().connected);
        assert_eq!(s.last_headset.as_deref(), Some("11:11:11:11:11:02"));
        assert!(s.card.contains(&"11:11:11:11:11:02".to_string()));
    }

    #[test]
    fn fake_pairs_the_first_controller_and_ignores_the_headset() {
        let f = Fake::prototype();
        let id = f.pair_first(Kind::Controller).unwrap();
        let (t, p) = fast();
        let job = wait_job(&f, id, t, p, &AtomicBool::new(false), |_| {}).unwrap();
        assert_eq!((job.state, job.device.unwrap().kind), (JobState::Done, Kind::Controller));
        assert!(!f.0.lock().unwrap().dev("11:11:11:11:11:02").unwrap().paired);
    }

    #[test]
    fn fake_finds_nothing_in_time() {
        let f = Fake::prototype();
        f.0.lock().unwrap().devices.retain(|d| d.kind != Kind::Controller || d.paired);
        let id = f.pair_first(Kind::Controller).unwrap();
        let (t, p) = fast();
        let mut lefts = Vec::new();
        let job = wait_job(&f, id, t, p, &AtomicBool::new(false), |j| lefts.extend(j.left)).unwrap();
        assert_eq!(job.state, JobState::Nothing);
        assert_eq!(lefts.first(), Some(&SEARCH_SECS));
        assert!(lefts.windows(2).all(|w| w[1] < w[0]), "{lefts:?}");
    }

    #[test]
    fn fake_cancel_while_pairing_undoes_it() {
        let f = Fake::prototype();
        f.pair_first(Kind::Headset).unwrap();
        while f.job().unwrap().unwrap().state != JobState::Connecting {}
        let cancel = AtomicBool::new(true);
        let (t, p) = fast();
        let job = wait_job(&f, 1, t, p, &cancel, |_| {}).unwrap();
        assert_eq!(job.state, JobState::Cancelled);
        let s = f.0.lock().unwrap();
        assert!(!s.dev("11:11:11:11:11:02").unwrap().paired);
        assert!(!s.card.contains(&"11:11:11:11:11:02".to_string()));
    }

    /// A Fake whose "pair the first controller" keeps searching (no controller in pairing mode).
    fn searching_fake() -> Fake {
        let f = Fake::prototype();
        {
            let mut s = f.0.lock().unwrap();
            s.devices.retain(|d| d.kind != Kind::Controller || d.paired);
            s.search_steps = 1000;
        }
        f
    }

    #[test]
    fn an_old_waiter_never_cancels_the_newer_job() {
        let f = searching_fake();
        let old = f.pair_first(Kind::Controller).unwrap();
        // a newer job takes the helper's one place (the old one is cancelled by it)
        let new = f.pair_first(Kind::Controller).unwrap();
        assert_ne!(old, new);
        // the old waiter's time runs out: the newer job keeps running
        let r = wait_job(&f, old, Duration::ZERO, Duration::from_millis(1), &AtomicBool::new(false), |_| {});
        assert!(matches!(r, Err(BtError::Timeout)), "{r:?}");
        let cur = f.job().unwrap().unwrap();
        assert_eq!(cur.id, Some(new));
        assert!(!cur.state.finished(), "{:?}", cur.state);
        // the old waiter's cancel flag: its own job reported cancelled, the newer one untouched
        let job = wait_job(&f, old, Duration::from_secs(5), Duration::from_millis(1), &AtomicBool::new(true), |_| {}).unwrap();
        assert_eq!((job.id, job.state), (Some(old), JobState::Cancelled));
        let cur = f.job().unwrap().unwrap();
        assert_eq!(cur.id, Some(new));
        assert!(!cur.state.finished(), "{:?}", cur.state);
        // the waiter of the job still running does cancel it when its time runs out
        let r = wait_job(&f, new, Duration::ZERO, Duration::from_millis(1), &AtomicBool::new(false), |_| {});
        assert!(matches!(r, Err(BtError::Timeout)), "{r:?}");
        let cur = f.job().unwrap().unwrap();
        assert_eq!((cur.id, cur.state), (Some(new), JobState::Cancelled));
    }

    #[test]
    fn a_current_waiter_cancel_flag_cancels_its_job() {
        let f = searching_fake();
        let id = f.pair_first(Kind::Controller).unwrap();
        let job = wait_job(&f, id, Duration::from_secs(5), Duration::from_millis(1), &AtomicBool::new(true), |_| {}).unwrap();
        assert_eq!((job.id, job.state), (Some(id), JobState::Cancelled));
        assert!(f.0.lock().unwrap().calls.contains(&"cancel-job".to_string()));
    }

    #[test]
    fn client_cancel_job_sends_the_job_id() {
        let d = tmpdir("canceljob");
        let h = reqstate::fakesvc::serve("bt", d.to_path_buf(), 2, |_| Reply::Ok(vec![]));
        let c = fast_client(d.to_path_buf());
        c.cancel_job(42).unwrap();
        c.cancel().unwrap();
        let seen = h.join().unwrap();
        assert!(seen[0].starts_with("cancel job=42 id="), "{seen:?}");
        assert!(seen[1].starts_with("cancel id="), "{seen:?}");
    }

    #[test]
    fn fake_search_lists_headsets_first() {
        let f = Fake::prototype();
        let id = f.scan().unwrap();
        let (t, p) = fast();
        let job = wait_job(&f, id, t, p, &AtomicBool::new(false), |_| {}).unwrap();
        let kinds: Vec<Kind> = job.found.iter().map(|d| d.kind).collect();
        assert_eq!(kinds, [Kind::Headset, Kind::Controller, Kind::Other]);
    }

    #[test]
    fn fake_reconnects_and_forgets_all() {
        let f = Fake::prototype();
        f.set_on(false).unwrap();
        assert!(f.paired().unwrap().iter().all(|d| !d.connected));
        f.set_on(true).unwrap();
        let r = f.reconnect_status().unwrap().unwrap();
        assert!(r.done);
        assert_eq!(r.state_of(HS), Some(ReconnectState::Connected));
        // the switched-off controller gives up
        assert_eq!(r.state_of("22:22:22:22:22:01"), Some(ReconnectState::Failed));
        f.forget_all().unwrap();
        assert!(f.paired().unwrap().is_empty());
        let s = f.0.lock().unwrap();
        assert!(s.card.is_empty() && s.last_headset.is_none());
    }

    #[test]
    fn fake_refuses_when_off() {
        let f = Fake::prototype();
        f.set_on(false).unwrap();
        assert!(matches!(f.pair_first(Kind::Headset), Err(BtError::Refused(r)) if r == "off"));
        assert!(matches!(f.pair_first(Kind::Other), Err(BtError::Invalid(_))));
    }
}
