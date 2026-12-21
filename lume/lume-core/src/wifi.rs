//! Wi-Fi of the Settings (openspec launcher-adjustments 6.2, docs/LAUNCHER.md "Pedidos de
//! Wi-Fi"): the client of the root helper `lume-netd` and a fake backend for the screen tests.
//!
//! The launcher runs as the user `game`. NetworkManager would take its orders, but the root
//! layer is RAM: a network saved by `nmcli` and the radio state are gone after a reboot. The
//! root service `lume-netd` keeps them on the card (`ROMS/system/network/`) and serves fixed
//! verbs through the service folder `$LUME_RUN/net` (default `/run/lume/net`) of the contract
//! of the service channels (docs/SERVICOS.md section 19, lume-integration 3.3):
//!
//! - request: one line on the FIFO `cmd`, `<verb> <key>=<value>... id=<n> by=<n>`, with the
//!   fields `ssid=<hex>` (connect, forget) and `psk=<hex of the password>` (connect,
//!   optional); [`Request::render`], and [`crate::reqstate`] adds `id` and `by`;
//! - answer: in the `state` file (`version 1`), the lines `reply <id> ok` or
//!   `reply <id> fail <reason>` and `data <id> <line>` ([`crate::reqstate::Reply::of`]); the
//!   state also holds the last known `radio`, `device`, `state`, `ssid` and `ip` and the word
//!   of the WPS job.
//!
//! The password only travels inside the request line, on the FIFO the helper reads (a FIFO
//! root reads: nothing of it is ever on disk), as hex so a space at either end of it stays: never
//! a process argument, never a log line, never in the state. [`Secret`] wipes its bytes on
//! drop and never prints them.
//!
//! [`Wifi`] mirrors the prototype's `Lume.system.wifi` (status, setOn, saved, scan, connect,
//! disconnect, forget). Every call blocks until the answer or its timeout (scan a few seconds,
//! connect up to ~45 s), so lume-ui runs them off the render loop with [`in_thread`].
//!
//! The revision of 6.1 (task 6.4) adds: [`Wifi::import_card`] (the networks the user wrote in
//! `ROMS/system/network/*.txt`, format in [`parse_card_file`]; the panel calls it when it opens,
//! after turning the Wi-Fi on, and on "Read the card now"), the WPS by the router's button
//! ([`Wifi::wps_start`], [`Wifi::wps_status`], [`Wifi::wps_cancel`], or [`wps_run`] for the
//! whole wait in one thread) and [`Wifi::forget_all`].

use std::fmt;
use std::io;
use std::path::PathBuf;
use std::sync::atomic::{AtomicBool, AtomicU64, Ordering};
use std::sync::{mpsc, Mutex};
use std::thread;
use std::time::{Duration, Instant};

use crate::contract::{SendError, Service};
use crate::reqstate::{CallError, Caller};

/// The versions of the `net/state` this build reads (the writer, `lume-netd`, writes the last).
pub const VERSIONS: &[u32] = &[1];

/// Longest SSID (IEEE 802.11): 32 bytes.
pub const SSID_MAX: usize = 32;

// ---- secrets and fields --------------------------------------------------------------------

/// A password: wiped when dropped, shown as `***` by `Debug`.
pub struct Secret(String);

impl Secret {
    pub fn new(s: impl Into<String>) -> Secret {
        Secret(s.into())
    }

    pub fn expose(&self) -> &str {
        &self.0
    }
}

impl Drop for Secret {
    fn drop(&mut self) {
        // zero bytes are valid UTF-8, so the String stays valid while it is wiped
        unsafe { self.0.as_bytes_mut() }.iter_mut().for_each(|b| unsafe { std::ptr::write_volatile(b, 0) });
    }
}

impl fmt::Debug for Secret {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str("Secret(***)")
    }
}

/// A WPA-PSK password the helper accepts: 8 to 63 printable ASCII characters, or 64 hex
/// digits. The screen keyboard can check it before sending.
pub fn valid_psk(p: &str) -> bool {
    let b = p.as_bytes();
    if !b.iter().all(|c| (0x20..=0x7e).contains(c)) {
        return false;
    }
    match b.len() {
        8..=63 => true,
        64 => b.iter().all(|c| c.is_ascii_hexdigit()),
        _ => false,
    }
}

/// The SSID bytes in lowercase hex, as the helper takes them.
pub fn hex(bytes: &[u8]) -> String {
    bytes.iter().map(|b| format!("{b:02x}")).collect()
}

/// Hex (either case) back to bytes; `None` for anything else.
pub fn unhex(s: &str) -> Option<Vec<u8>> {
    if s.len() % 2 != 0 || !s.bytes().all(|c| c.is_ascii_hexdigit()) {
        return None;
    }
    (0..s.len()).step_by(2).map(|i| u8::from_str_radix(&s[i..i + 2], 16).ok()).collect()
}

/// The name of a network to show: the SSID as UTF-8, invalid bytes replaced.
pub fn ssid_name(ssid: &[u8]) -> String {
    String::from_utf8_lossy(ssid).into_owned()
}

// ---- protocol ------------------------------------------------------------------------------

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Verb {
    Status,
    On,
    Off,
    Scan,
    Connect,
    Disconnect,
    Forget,
    Saved,
    /// The networks written on the card (`ROMS/system/network/*.txt`).
    Import,
    /// Starts the WPS by the router's button (answers at once).
    Wps,
    WpsStatus,
    WpsCancel,
    ForgetAll,
}

impl Verb {
    pub fn name(self) -> &'static str {
        match self {
            Verb::Status => "status",
            Verb::On => "on",
            Verb::Off => "off",
            Verb::Scan => "scan",
            Verb::Connect => "connect",
            Verb::Disconnect => "disconnect",
            Verb::Forget => "forget",
            Verb::Saved => "saved",
            Verb::Import => "import",
            Verb::Wps => "wps",
            Verb::WpsStatus => "wps-status",
            Verb::WpsCancel => "wps-cancel",
            Verb::ForgetAll => "forget-all",
        }
    }
}

/// One request to the helper.
#[derive(Debug)]
pub struct Request {
    pub verb: Verb,
    pub ssid: Option<Vec<u8>>,
    pub psk: Option<Secret>,
}

impl Request {
    pub fn new(verb: Verb) -> Request {
        Request { verb, ssid: None, psk: None }
    }

    /// The request line (no `id` and no `by`), checked the way the helper checks it (it
    /// refuses anything else): `<verb>` and its `key=value` fields. A [`Secret`], since it
    /// may hold the password (as hex).
    pub fn render(&self) -> io::Result<Secret> {
        let bad = |m: &str| Err(io::Error::new(io::ErrorKind::InvalidInput, m.to_string()));
        let needs_ssid = matches!(self.verb, Verb::Connect | Verb::Forget);
        match &self.ssid {
            Some(_) if !needs_ssid => return bad(&format!("{}: no ssid expected", self.verb.name())),
            Some(s) if s.is_empty() || s.len() > SSID_MAX => return bad("ssid of 1 to 32 bytes"),
            None if needs_ssid => return bad(&format!("{}: ssid needed", self.verb.name())),
            _ => {}
        }
        if let Some(p) = &self.psk {
            if self.verb != Verb::Connect {
                return bad(&format!("{}: no password expected", self.verb.name()));
            }
            if !valid_psk(p.expose()) {
                return bad("password of 8 to 63 printable characters or 64 hex digits");
            }
        }
        let mut out = self.verb.name().to_string();
        if let Some(s) = &self.ssid {
            out.push_str(&format!(" ssid={}", hex(s)));
        }
        if let Some(p) = &self.psk {
            out.push_str(" psk=");
            out.push_str(&hex(p.expose().as_bytes()));
        }
        Ok(Secret(out))
    }
}

pub use crate::reqstate::Reply;

/// State of the Wi-Fi device (NetworkManager's word).
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum State {
    Connected,
    Connecting,
    Disconnected,
    /// No dongle, or the radio is off.
    Unavailable,
    Other(String),
}

impl State {
    fn parse(s: &str) -> State {
        match s {
            "connected" => State::Connected,
            "connecting" => State::Connecting,
            "disconnected" => State::Disconnected,
            "unavailable" | "unmanaged" => State::Unavailable,
            o => State::Other(o.to_string()),
        }
    }
}

/// The prototype's `status()`: `{ on, conn, ip }`, plus the device.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Status {
    pub radio_on: bool,
    /// The Wi-Fi interface; `None` without a dongle.
    pub device: Option<String>,
    pub state: State,
    /// The connected network.
    pub ssid: Option<Vec<u8>>,
    pub ip: Option<String>,
}

impl Status {
    pub fn parse(lines: &[String]) -> Status {
        let mut st = Status { radio_on: false, device: None, state: State::Unavailable, ssid: None, ip: None };
        for l in lines {
            let (k, v) = l.split_once(' ').unwrap_or((l, ""));
            match k {
                "radio" => st.radio_on = v == "on",
                "device" if v != "-" && !v.is_empty() => st.device = Some(v.to_string()),
                "state" => st.state = State::parse(v),
                "ssid" => st.ssid = unhex(v),
                "ip" if !v.is_empty() => st.ip = Some(v.to_string()),
                _ => {}
            }
        }
        st
    }
}

/// A network of a scan or of the saved list (the prototype's `{ ssid, sig, lock, saved }`).
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Network {
    pub ssid: Vec<u8>,
    /// 0 to 100 (0 for a saved network out of range).
    pub signal: u8,
    /// Has a password (the padlock).
    pub secure: bool,
    pub in_use: bool,
    pub saved: bool,
}

impl Network {
    pub fn name(&self) -> String {
        ssid_name(&self.ssid)
    }

    /// Signal bars, 0 to 4, as the prototype draws them (0 = out of range).
    pub fn bars(&self) -> u8 {
        match self.signal {
            0 => 0,
            1..=29 => 1,
            30..=54 => 2,
            55..=74 => 3,
            _ => 4,
        }
    }
}

/// Scan lines (`net <signal> <secure> <in use> <hex>`) into one entry per SSID (the strongest
/// access point), marked saved, strongest first.
pub fn merge_scan(lines: &[String], saved: &[Vec<u8>]) -> Vec<Network> {
    let mut out: Vec<Network> = Vec::new();
    for l in lines {
        let f: Vec<&str> = l.split(' ').collect();
        let [tag, sig, sec, used, h] = f[..] else { continue };
        let (Ok(sig), Some(ssid)) = (sig.parse::<u8>(), unhex(h)) else { continue };
        if tag != "net" || ssid.is_empty() || ssid.len() > SSID_MAX {
            continue;
        }
        let n = Network { saved: saved.contains(&ssid), ssid, signal: sig.min(100), secure: sec == "1", in_use: used == "1" };
        match out.iter_mut().find(|o| o.ssid == n.ssid) {
            Some(o) => {
                o.in_use |= n.in_use;
                if n.signal > o.signal {
                    o.signal = n.signal;
                    o.secure = n.secure;
                }
            }
            None => out.push(n),
        }
    }
    out.sort_by(|a, b| b.signal.cmp(&a.signal).then_with(|| a.ssid.cmp(&b.ssid)));
    out
}

/// Saved lines (`saved <hex>`) into SSIDs.
pub fn parse_saved(lines: &[String]) -> Vec<Vec<u8>> {
    lines.iter().filter_map(|l| unhex(l.strip_prefix("saved ")?)).filter(|s| !s.is_empty()).collect()
}

/// The prototype's `connect` callback values, plus the device ones.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum ConnectResult {
    Ok,
    /// Wrong password (`auth`): nothing is saved.
    Auth,
    /// Out of range (`range`).
    Range,
    /// NetworkManager gave up waiting.
    Timeout,
    /// No dongle.
    NoDevice,
}

impl ConnectResult {
    /// A `fail` reason of the helper; `None` for a reason that is not a connection result.
    fn from_reason(r: &str) -> Option<ConnectResult> {
        match r {
            "auth" => Some(ConnectResult::Auth),
            "range" => Some(ConnectResult::Range),
            "timeout" => Some(ConnectResult::Timeout),
            "nodevice" => Some(ConnectResult::NoDevice),
            _ => None,
        }
    }
}

// ---- networks written on the card ----------------------------------------------------------

/// Why a card file was refused (it stays on the card, the panel says why).
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum CardFileError {
    /// A password out of the rule ([`valid_psk`]): "8 to 63 ordinary characters".
    Password,
    /// A name line with no name, or one longer than [`SSID_MAX`] bytes.
    Name,
    /// Anything else the helper says (it could not save the network, for example).
    Other(String),
}

impl CardFileError {
    fn parse(s: &str) -> CardFileError {
        match s {
            "password" => CardFileError::Password,
            "name" => CardFileError::Name,
            o => CardFileError::Other(o.to_string()),
        }
    }
}

/// One network of a card file.
#[derive(Debug)]
pub struct CardNet {
    pub ssid: Vec<u8>,
    /// `None`: an open network.
    pub psk: Option<Secret>,
}

/// The keys of a name line and of a password line, in English, Portuguese and Spanish (any
/// case), as the helper takes them.
pub const CARD_NAME_KEYS: [&str; 7] = ["name", "ssid", "network", "nome", "rede", "nombre", "red"];
pub const CARD_PSK_KEYS: [&str; 8] = ["password", "pass", "psk", "key", "senha", "contraseña", "contrasena", "clave"];

/// The card file format of the 6.1 revision, the same rules as `lume-netd` (which is what
/// reads the card on the console; this copy serves the fake and documents the format):
/// lines `key = value` or `key: value` (the first `=` or `:` splits), keys of
/// [`CARD_NAME_KEYS`] and [`CARD_PSK_KEYS`], spaces and tabs trimmed, one pair of quotes
/// removed, UTF-8 with or without BOM, CRLF or LF, `#` lines, lines without a separator and
/// other keys ignored. Each name line starts a network; a password line belongs to the network
/// above it (the last one counts; one before the first name goes to the first network); no
/// password line = an open network. An empty list: not a network file (no name line), left
/// alone. The first bad network refuses the whole file.
pub fn parse_card_file(text: &[u8]) -> std::result::Result<Vec<CardNet>, CardFileError> {
    fn trim(mut s: &[u8]) -> &[u8] {
        while let [b' ' | b'\t', rest @ ..] = s {
            s = rest;
        }
        while let [rest @ .., b' ' | b'\t'] = s {
            s = rest;
        }
        s
    }
    fn unquote(s: &[u8]) -> &[u8] {
        match s {
            [b'"', mid @ .., b'"'] | [b'\'', mid @ .., b'\''] => mid,
            _ => s,
        }
    }
    struct Cur {
        name: Vec<u8>,
        psk: Option<Vec<u8>>,
    }
    fn flush(cur: Option<Cur>, out: &mut Vec<CardNet>) -> std::result::Result<(), CardFileError> {
        let Some(c) = cur else { return Ok(()) };
        if c.name.is_empty() || c.name.len() > SSID_MAX {
            return Err(CardFileError::Name);
        }
        let psk = match c.psk {
            None => None,
            Some(p) => {
                let p = String::from_utf8(p).map_err(|_| CardFileError::Password)?;
                if !valid_psk(&p) {
                    return Err(CardFileError::Password);
                }
                Some(Secret::new(p))
            }
        };
        out.push(CardNet { ssid: c.name, psk });
        Ok(())
    }
    let text = text.strip_prefix(b"\xef\xbb\xbf").unwrap_or(text);
    let mut out = Vec::new();
    let mut cur: Option<Cur> = None;
    let mut pending: Option<Vec<u8>> = None;
    for raw in text.split(|&b| b == b'\n') {
        let line = trim(raw.strip_suffix(b"\r").unwrap_or(raw));
        if line.is_empty() || line[0] == b'#' {
            continue;
        }
        let Some(at) = line.iter().position(|&b| b == b'=' || b == b':') else { continue };
        let key = String::from_utf8_lossy(trim(&line[..at])).to_lowercase();
        let val = unquote(trim(&line[at + 1..])).to_vec();
        if CARD_NAME_KEYS.contains(&key.as_str()) {
            flush(cur.take(), &mut out)?;
            cur = Some(Cur { name: val, psk: pending.take() });
        } else if CARD_PSK_KEYS.contains(&key.as_str()) {
            match cur.as_mut() {
                Some(c) => c.psk = Some(val),
                None => pending = Some(val),
            }
        }
    }
    flush(cur, &mut out)?;
    Ok(out)
}

/// A card file the helper refused.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct BadCardFile {
    /// The file name, as UTF-8 (invalid bytes replaced), for the panel's error line.
    pub file: String,
    pub reason: CardFileError,
}

/// What [`Wifi::import_card`] did.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct ImportResult {
    /// Networks saved from the card (their files left the card).
    pub added: Vec<Vec<u8>>,
    /// Files that stay on the card, with the reason.
    pub bad: Vec<BadCardFile>,
    /// The imported network that connected (it replaces the one that was connected).
    pub connected: Option<Vec<u8>>,
    /// Imported networks in range that did not connect (they stay saved): `Auth` is the
    /// "wrong password" of the panel.
    pub failed: Vec<(Vec<u8>, ConnectResult)>,
}

impl ImportResult {
    /// The helper's lines: `added <hex>`, `bad <reason> <file name hex>`, `connected <hex>`,
    /// `failed <hex> <reason>`.
    pub fn parse(lines: &[String]) -> ImportResult {
        let mut r = ImportResult::default();
        for l in lines {
            let f: Vec<&str> = l.split(' ').collect();
            match f[..] {
                ["added", h] => r.added.extend(unhex(h).filter(|s| !s.is_empty())),
                ["bad", reason, h] => {
                    if let Some(name) = unhex(h) {
                        r.bad.push(BadCardFile { file: ssid_name(&name), reason: CardFileError::parse(reason) });
                    }
                }
                ["connected", h] => r.connected = unhex(h).filter(|s| !s.is_empty()),
                ["failed", h, reason] => {
                    if let (Some(s), Some(c)) = (unhex(h), ConnectResult::from_reason(reason)) {
                        r.failed.push((s, c));
                    }
                }
                _ => {}
            }
        }
        r
    }

    /// Nothing on the card: no network and no error.
    pub fn is_empty(&self) -> bool {
        self.added.is_empty() && self.bad.is_empty()
    }
}

// ---- WPS -----------------------------------------------------------------------------------

/// How long the helper waits for the router's button (the WPS walk time): the panel's
/// countdown and bar.
pub const WPS_SECONDS: u32 = 120;

/// Why a WPS ended without a network.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum WpsFail {
    /// No answer from a router within [`WPS_SECONDS`].
    Timeout,
    /// The router refused (or two routers had the button pressed at once).
    Refused,
    Cancelled,
    NoDevice,
    /// Anything else (no supplicant, a network the console cannot use such as WEP).
    Error,
}

/// The WPS job of the helper.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum WpsState {
    /// None since the service started.
    Idle,
    /// Waiting for the router: seconds left.
    Running { left: u32 },
    /// The router gave a network: saved like any other; `connected` when it came up.
    Done { ssid: Vec<u8>, connected: bool },
    Failed(WpsFail),
}

impl WpsState {
    /// The `wps ...` line of `wps-status`.
    pub fn parse(lines: &[String]) -> Option<WpsState> {
        let l = lines.iter().find(|l| l.starts_with("wps "))?;
        let f: Vec<&str> = l.split(' ').collect();
        Some(match f[1..] {
            ["idle"] => WpsState::Idle,
            ["running", left] => WpsState::Running { left: left.parse().ok()? },
            ["ok", h, c] => WpsState::Done { ssid: unhex(h).filter(|s| !s.is_empty())?, connected: c == "1" },
            ["fail", r] => WpsState::Failed(match r {
                "timeout" => WpsFail::Timeout,
                "refused" => WpsFail::Refused,
                "cancelled" => WpsFail::Cancelled,
                "nodevice" => WpsFail::NoDevice,
                _ => WpsFail::Error,
            }),
            _ => return None,
        })
    }

    pub fn running(&self) -> bool {
        matches!(self, WpsState::Running { .. })
    }
}

#[derive(Debug)]
pub enum WifiError {
    /// No request folder: the service is not running.
    NoService,
    /// No answer within the call's time.
    Timeout,
    /// `fail <reason>` for anything but a connection result.
    Refused(String),
    /// A request the helper would refuse (checked before sending).
    Invalid(String),
    Io(io::Error),
}

impl fmt::Display for WifiError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            WifiError::NoService => f.write_str("wifi service not running"),
            WifiError::Timeout => f.write_str("wifi service did not answer in time"),
            WifiError::Refused(r) => write!(f, "wifi request refused: {r}"),
            WifiError::Invalid(r) => write!(f, "invalid wifi request: {r}"),
            WifiError::Io(e) => write!(f, "wifi request: {e}"),
        }
    }
}

impl std::error::Error for WifiError {}

pub type Result<T> = std::result::Result<T, WifiError>;

/// What the Wi-Fi panel needs: the prototype's `Lume.system.wifi`. Every call may block (see
/// [`in_thread`]).
pub trait Wifi: Send + Sync {
    fn status(&self) -> Result<Status>;
    fn set_on(&self, on: bool) -> Result<()>;
    fn saved(&self) -> Result<Vec<Vec<u8>>>;
    /// Networks in range, one per SSID, strongest first, with `saved` set.
    fn scan(&self) -> Result<Vec<Network>>;
    /// `psk` `None` for a saved or an open network.
    fn connect(&self, ssid: &[u8], psk: Option<Secret>) -> Result<ConnectResult>;
    fn disconnect(&self) -> Result<()>;
    fn forget(&self, ssid: &[u8]) -> Result<()>;
    /// Reads the network files of the card: saves the good ones (their files leave the card),
    /// reports the bad ones (they stay) and connects the first imported network in range, even
    /// over the connected one. Up to [`Timeouts::import`].
    fn import_card(&self) -> Result<ImportResult>;
    /// Starts the WPS and returns at once: `Running` (also when one was running already) or
    /// `Failed(NoDevice)`. Follow it with [`Wifi::wps_status`] (or use [`wps_run`]).
    fn wps_start(&self) -> Result<WpsState>;
    fn wps_status(&self) -> Result<WpsState>;
    /// Stops a running WPS (its status turns `Failed(Cancelled)`); nothing when none runs.
    fn wps_cancel(&self) -> Result<()>;
    /// Every saved network, on the card and in NetworkManager (the Wi-Fi disconnects); the
    /// number of networks the card held.
    fn forget_all(&self) -> Result<u32>;
}

/// The whole WPS in one call, for a thread of the panel: starts it, polls the status every
/// `poll`, gives `tick` the seconds left (the countdown and the bar), cancels when `cancel`
/// turns true, and returns the end state. Bounded: past [`WPS_SECONDS`] and a margin with no
/// end from the helper it cancels and returns `Failed(Timeout)`.
pub fn wps_run(w: &dyn Wifi, cancel: &AtomicBool, poll: Duration, tick: &mut dyn FnMut(u32)) -> Result<WpsState> {
    let mut st = w.wps_start()?;
    let deadline = Instant::now() + Duration::from_secs(u64::from(WPS_SECONDS) + 30);
    loop {
        match st {
            WpsState::Running { left } => tick(left),
            WpsState::Idle => return Ok(WpsState::Failed(WpsFail::Error)),
            end => return Ok(end),
        }
        let user = cancel.load(Ordering::Relaxed);
        if user || Instant::now() >= deadline {
            // the helper stops the job within about a second and waits for it
            w.wps_cancel()?;
            return Ok(match w.wps_status()? {
                // a network that came in just before the cancel is kept
                done @ WpsState::Done { .. } => done,
                _ if user => WpsState::Failed(WpsFail::Cancelled),
                _ => WpsState::Failed(WpsFail::Timeout),
            });
        }
        thread::sleep(poll);
        st = w.wps_status()?;
    }
}

/// Runs `f` in its own thread: the render loop polls the receiver (`try_recv`) and never
/// waits for the network. The call's own timeout bounds the thread.
pub fn in_thread<T, F>(f: F) -> mpsc::Receiver<T>
where
    T: Send + 'static,
    F: FnOnce() -> T + Send + 'static,
{
    let (tx, rx) = mpsc::channel();
    thread::spawn(move || {
        let _ = tx.send(f());
    });
    rx
}

// ---- the client of lume-netd ---------------------------------------------------------------

/// Service folder (`state` and `cmd`): `$LUME_RUN/net` (default `/run/lume/net`).
pub fn request_dir() -> PathBuf {
    crate::paths::NET.path()
}

impl From<CallError> for WifiError {
    fn from(e: CallError) -> WifiError {
        match e {
            CallError::NotRunning => WifiError::NoService,
            CallError::Timeout => WifiError::Timeout,
            CallError::Busy => WifiError::Refused("busy".into()),
            CallError::Invalid(what) => WifiError::Invalid(what.into()),
            CallError::Unavailable(why) => WifiError::Refused(why),
            CallError::Io(e) => WifiError::Io(e),
        }
    }
}

/// The service folder of `ssh-wifi` (`$LUME_RUN/ssh-wifi`): its `cmd` takes the `wake` request.
pub fn ssh_dir() -> PathBuf {
    crate::paths::SSH_WIFI.path()
}

/// Tells the root service `ssh-wifi` that its option or its code changed (the launcher just
/// saved them): the one request it takes, `wake`. The service sleeps a minute between looks, so
/// this is what makes the change take effect at once. Never waits; `NotRunning` when the
/// service is not there (a build without SSH over Wi-Fi, the VM), which the caller may ignore.
pub fn wake_ssh() -> std::result::Result<(), SendError> {
    wake_ssh_in(ssh_dir())
}

/// [`wake_ssh`] for the service folder `dir` (the tests).
pub fn wake_ssh_in(dir: PathBuf) -> std::result::Result<(), SendError> {
    Service::at("ssh-wifi", dir, VERSIONS).send("wake")
}

/// How long each kind of call waits for its answer. The helper serves one request at a time,
/// so a status asked during a connection waits for it.
#[derive(Debug, Clone, Copy)]
pub struct Timeouts {
    pub quick: Duration,
    pub scan: Duration,
    /// The helper lets NetworkManager try for 30 s.
    pub connect: Duration,
    /// The card files, then up to two connection tries of 30 s.
    pub import: Duration,
}

impl Default for Timeouts {
    fn default() -> Timeouts {
        Timeouts {
            quick: Duration::from_secs(10),
            scan: Duration::from_secs(25),
            connect: Duration::from_secs(45),
            import: Duration::from_secs(80),
        }
    }
}

/// The client of `lume-netd`.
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
        Client { timeouts: Timeouts::default(), caller: Caller::new("net", dir, VERSIONS, poll) }
    }

    /// One request and its answer, within `timeout`.
    pub fn call(&self, req: &Request, timeout: Duration) -> Result<Reply> {
        let body = req.render().map_err(|e| WifiError::Invalid(e.to_string()))?;
        Ok(self.caller.call(&NEXT_ID, body.expose(), timeout)?)
    }

    fn ok(&self, req: &Request, timeout: Duration) -> Result<Vec<String>> {
        match self.call(req, timeout)? {
            Reply::Ok(lines) => Ok(lines),
            Reply::Fail(r) => Err(WifiError::Refused(r)),
        }
    }
}

impl Wifi for Client {
    fn status(&self) -> Result<Status> {
        Ok(Status::parse(&self.ok(&Request::new(Verb::Status), self.timeouts.quick)?))
    }

    fn set_on(&self, on: bool) -> Result<()> {
        self.ok(&Request::new(if on { Verb::On } else { Verb::Off }), self.timeouts.quick).map(|_| ())
    }

    fn saved(&self) -> Result<Vec<Vec<u8>>> {
        Ok(parse_saved(&self.ok(&Request::new(Verb::Saved), self.timeouts.quick)?))
    }

    fn scan(&self) -> Result<Vec<Network>> {
        let lines = self.ok(&Request::new(Verb::Scan), self.timeouts.scan)?;
        let saved = self.saved()?;
        Ok(merge_scan(&lines, &saved))
    }

    fn connect(&self, ssid: &[u8], psk: Option<Secret>) -> Result<ConnectResult> {
        let req = Request { verb: Verb::Connect, ssid: Some(ssid.to_vec()), psk };
        match self.call(&req, self.timeouts.connect)? {
            Reply::Ok(_) => Ok(ConnectResult::Ok),
            Reply::Fail(r) => ConnectResult::from_reason(&r).ok_or(WifiError::Refused(r)),
        }
    }

    fn disconnect(&self) -> Result<()> {
        self.ok(&Request::new(Verb::Disconnect), self.timeouts.quick).map(|_| ())
    }

    fn forget(&self, ssid: &[u8]) -> Result<()> {
        let req = Request { verb: Verb::Forget, ssid: Some(ssid.to_vec()), psk: None };
        self.ok(&req, self.timeouts.quick).map(|_| ())
    }

    fn import_card(&self) -> Result<ImportResult> {
        Ok(ImportResult::parse(&self.ok(&Request::new(Verb::Import), self.timeouts.import)?))
    }

    fn wps_start(&self) -> Result<WpsState> {
        match self.call(&Request::new(Verb::Wps), self.timeouts.quick)? {
            Reply::Ok(_) => Ok(WpsState::Running { left: WPS_SECONDS }),
            Reply::Fail(r) if r == "nodevice" => Ok(WpsState::Failed(WpsFail::NoDevice)),
            Reply::Fail(r) => Err(WifiError::Refused(r)),
        }
    }

    fn wps_status(&self) -> Result<WpsState> {
        let lines = self.ok(&Request::new(Verb::WpsStatus), self.timeouts.quick)?;
        WpsState::parse(&lines).ok_or_else(|| WifiError::Refused("unreadable answer".into()))
    }

    fn wps_cancel(&self) -> Result<()> {
        self.ok(&Request::new(Verb::WpsCancel), self.timeouts.quick).map(|_| ())
    }

    fn forget_all(&self) -> Result<u32> {
        let lines = self.ok(&Request::new(Verb::ForgetAll), self.timeouts.quick)?;
        Ok(lines.iter().find_map(|l| l.strip_prefix("forgot ")?.parse().ok()).unwrap_or(0))
    }
}

// ---- fake backend (screen tests, the prototype's simulation) --------------------------------

/// A made-up network of the fake.
#[derive(Debug, Clone)]
pub struct FakeNet {
    pub ssid: String,
    /// 0 to 100; 0 = out of range.
    pub signal: u8,
    /// The password; `None` = open network.
    pub key: Option<String>,
    pub saved: bool,
    pub ip: String,
}

#[derive(Debug)]
pub struct FakeState {
    pub on: bool,
    pub device: bool,
    pub conn: Option<String>,
    pub nets: Vec<FakeNet>,
    /// Every call, in order, without passwords (for the tests).
    pub calls: Vec<String>,
    /// The files of `ROMS/system/network/` (name, bytes), for [`Wifi::import_card`].
    pub card: Vec<(String, Vec<u8>)>,
    /// What the router does on the next WPS (the prototype's `sim.wps`).
    pub wps_outcome: FakeWps,
    pub wps: WpsState,
    /// Status polls left before a running WPS ends (one "running" answer by default).
    pub wps_polls: u32,
}

/// The router of the fake WPS.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum FakeWps {
    /// Gives this network (made up, out of the list, when unknown).
    Ok(String),
    Timeout,
    Refused,
}

/// The fake: the prototype's simulated backend (`WIFI_SIM` in `system.js`), with no delay.
#[derive(Debug)]
pub struct Fake(pub Mutex<FakeState>);

impl Fake {
    /// The prototype's made-up networks: "Casa" saved and connected, "Cafe_5G" (`cafe1234`),
    /// "Biblioteca" open, "Vizinho" (`vizinho9`), "Escritorio" saved and out of range.
    pub fn prototype() -> Fake {
        let n = |ssid: &str, signal, key: Option<&str>, saved, ip: &str| FakeNet {
            ssid: ssid.into(),
            signal,
            key: key.map(str::to_string),
            saved,
            ip: ip.into(),
        };
        Fake(Mutex::new(FakeState {
            on: true,
            device: true,
            conn: Some("Casa".into()),
            nets: vec![
                n("Casa", 90, Some("casa-saved"), true, "192.168.0.42"),
                n("Cafe_5G", 70, Some("cafe1234"), false, "10.0.8.23"),
                n("Biblioteca", 45, None, false, "172.16.4.117"),
                n("Vizinho", 20, Some("vizinho9"), false, "192.168.1.15"),
                n("Escritorio", 0, Some("office-saved"), true, "10.1.0.9"),
            ],
            calls: Vec::new(),
            card: Vec::new(),
            wps_outcome: FakeWps::Ok("Cafe_5G".into()),
            wps: WpsState::Idle,
            wps_polls: 1,
        }))
    }

    fn with<T>(&self, call: &str, f: impl FnOnce(&mut FakeState) -> T) -> T {
        let mut s = self.0.lock().unwrap_or_else(|e| e.into_inner());
        s.calls.push(call.to_string());
        f(&mut s)
    }
}

impl Wifi for Fake {
    fn status(&self) -> Result<Status> {
        Ok(self.with("status", |s| {
            let net = s.conn.as_ref().and_then(|c| s.nets.iter().find(|n| &n.ssid == c));
            Status {
                radio_on: s.on,
                device: s.device.then(|| "wlan0".into()),
                state: match (s.device && s.on, net.is_some()) {
                    (false, _) => State::Unavailable,
                    (true, true) => State::Connected,
                    (true, false) => State::Disconnected,
                },
                ssid: net.map(|n| n.ssid.as_bytes().to_vec()),
                ip: net.map(|n| n.ip.clone()),
            }
        }))
    }

    fn set_on(&self, on: bool) -> Result<()> {
        self.with(if on { "on" } else { "off" }, |s| {
            s.on = on;
            if !on {
                s.conn = None;
            }
        });
        Ok(())
    }

    fn saved(&self) -> Result<Vec<Vec<u8>>> {
        Ok(self.with("saved", |s| s.nets.iter().filter(|n| n.saved).map(|n| n.ssid.as_bytes().to_vec()).collect()))
    }

    fn scan(&self) -> Result<Vec<Network>> {
        self.with("scan", |s| {
            if !s.device {
                return Err(WifiError::Refused("nodevice".into()));
            }
            let mut v: Vec<Network> = if s.on {
                s.nets
                    .iter()
                    .filter(|n| n.signal > 0)
                    .map(|n| Network {
                        ssid: n.ssid.as_bytes().to_vec(),
                        signal: n.signal,
                        secure: n.key.is_some(),
                        in_use: s.conn.as_deref() == Some(n.ssid.as_str()),
                        saved: n.saved,
                    })
                    .collect()
            } else {
                Vec::new()
            };
            v.sort_by(|a, b| b.signal.cmp(&a.signal));
            Ok(v)
        })
    }

    fn connect(&self, ssid: &[u8], psk: Option<Secret>) -> Result<ConnectResult> {
        if let Some(p) = &psk {
            if !valid_psk(p.expose()) {
                return Err(WifiError::Invalid("password".into()));
            }
        }
        Ok(self.with("connect", |s| {
            if !s.device {
                return ConnectResult::NoDevice;
            }
            s.conn = None;
            let Some(n) = s.nets.iter_mut().find(|n| n.ssid.as_bytes() == ssid) else {
                return ConnectResult::Range;
            };
            if n.signal == 0 || !s.on {
                return ConnectResult::Range;
            }
            let given = psk.as_ref().map(Secret::expose);
            if n.key.is_some() && !(n.saved && given.is_none()) && given != n.key.as_deref() {
                return ConnectResult::Auth;
            }
            n.saved = true;
            s.conn = Some(n.ssid.clone());
            ConnectResult::Ok
        }))
    }

    fn disconnect(&self) -> Result<()> {
        self.with("disconnect", |s| s.conn = None);
        Ok(())
    }

    fn forget(&self, ssid: &[u8]) -> Result<()> {
        self.with("forget", |s| {
            if let Some(n) = s.nets.iter_mut().find(|n| n.ssid.as_bytes() == ssid) {
                n.saved = false;
                if s.conn.as_deref() == Some(n.ssid.as_str()) {
                    s.conn = None;
                }
            }
        });
        Ok(())
    }

    fn import_card(&self) -> Result<ImportResult> {
        Ok(self.with("import", |s| {
            let mut r = ImportResult::default();
            let mut kept = Vec::new();
            // the password each imported network was given in its file
            let mut given: Vec<(Vec<u8>, Option<Secret>)> = Vec::new();
            for (name, bytes) in std::mem::take(&mut s.card) {
                if !name.to_ascii_lowercase().ends_with(".txt") {
                    kept.push((name, bytes));
                    continue;
                }
                match parse_card_file(&bytes) {
                    Err(reason) => {
                        r.bad.push(BadCardFile { file: name.clone(), reason });
                        kept.push((name, bytes));
                    }
                    Ok(nets) if nets.is_empty() => kept.push((name, bytes)),
                    Ok(nets) => {
                        for n in nets {
                            let ssid = ssid_name(&n.ssid);
                            let key = n.psk.as_ref().map(|p| p.expose().to_string());
                            match s.nets.iter_mut().find(|f| f.ssid == ssid) {
                                Some(f) => f.saved = true,
                                None => s.nets.push(FakeNet { ssid: ssid.clone(), signal: 0, key, saved: true, ip: "10.9.9.9".into() }),
                            }
                            if !r.added.contains(&n.ssid) {
                                r.added.push(n.ssid.clone());
                            }
                            given.retain(|(g, _)| *g != n.ssid);
                            given.push((n.ssid, n.psk));
                        }
                    }
                }
            }
            s.card = kept;
            // the first imported network in range, over the connected one; the fake only
            // knows the router's password, so a file with another one fails as Auth
            if s.on && s.device {
                for (ssid, psk) in &given {
                    let Some(n) = s.nets.iter().find(|n| n.ssid.as_bytes() == ssid.as_slice() && n.signal > 0) else { continue };
                    if n.key.is_none() || n.key.as_deref() == psk.as_ref().map(Secret::expose) {
                        s.conn = Some(n.ssid.clone());
                        r.connected = Some(ssid.clone());
                        break;
                    }
                    r.failed.push((ssid.clone(), ConnectResult::Auth));
                }
            }
            r
        }))
    }

    fn wps_start(&self) -> Result<WpsState> {
        Ok(self.with("wps", |s| {
            if !s.device {
                return WpsState::Failed(WpsFail::NoDevice);
            }
            if !s.wps.running() {
                s.wps = WpsState::Running { left: WPS_SECONDS };
                s.wps_polls = s.wps_polls.max(1);
            }
            s.wps.clone()
        }))
    }

    fn wps_status(&self) -> Result<WpsState> {
        Ok(self.with("wps-status", |s| {
            if let WpsState::Running { left } = s.wps {
                if s.wps_polls > 0 {
                    s.wps_polls -= 1;
                    s.wps = WpsState::Running { left: left.saturating_sub(6) };
                    return s.wps.clone();
                }
                s.wps = match s.wps_outcome.clone() {
                    FakeWps::Ok(name) => {
                        match s.nets.iter_mut().find(|n| n.ssid == name) {
                            Some(n) => n.saved = true,
                            None => s.nets.push(FakeNet { ssid: name.clone(), signal: 60, key: None, saved: true, ip: "10.9.9.10".into() }),
                        }
                        s.conn = Some(name.clone());
                        WpsState::Done { ssid: name.into_bytes(), connected: true }
                    }
                    FakeWps::Timeout => WpsState::Failed(WpsFail::Timeout),
                    FakeWps::Refused => WpsState::Failed(WpsFail::Refused),
                };
            }
            s.wps.clone()
        }))
    }

    fn wps_cancel(&self) -> Result<()> {
        self.with("wps-cancel", |s| {
            if s.wps.running() {
                s.wps = WpsState::Failed(WpsFail::Cancelled);
            }
        });
        Ok(())
    }

    fn forget_all(&self) -> Result<u32> {
        Ok(self.with("forget-all", |s| {
            let mut n = 0;
            for net in s.nets.iter_mut().filter(|n| n.saved) {
                net.saved = false;
                n += 1;
            }
            s.conn = None;
            n
        }))
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::reqstate;
    use std::fs;
    use std::os::unix::fs::OpenOptionsExt;
    use std::path::Path;

    fn tmpdir(name: &str) -> crate::testdir::TestDir {
        crate::testdir::TestDir::create(&format!("lume-wifi-{name}"))
    }

    #[test]
    fn hex_round_trip() {
        assert_eq!(hex(b"Casa"), "43617361");
        assert_eq!(unhex("43617361").unwrap(), b"Casa");
        assert_eq!(unhex("4A4b").unwrap(), vec![0x4a, 0x4b]);
        for bad in ["4", "zz", "4 3", "+1"] {
            assert_eq!(unhex(bad), None, "{bad:?}");
        }
        assert_eq!(ssid_name(&[0x43, 0xff]), "C\u{fffd}");
    }

    #[test]
    fn psk_rules_match_the_helper() {
        assert!(valid_psk("12345678"));
        assert!(valid_psk("s3cret pass\\word"));
        assert!(valid_psk(&"a".repeat(63)));
        assert!(valid_psk(&"0".repeat(64)));
        assert!(!valid_psk("1234567"));
        assert!(!valid_psk(&"z".repeat(64)));
        assert!(!valid_psk(&"a".repeat(65)));
        assert!(!valid_psk("abc\tdefgh"));
        assert!(!valid_psk("senha-çãoxx"));
    }

    #[test]
    fn secret_is_never_printed() {
        let s = Secret::new("cafe1234");
        assert_eq!(format!("{s:?}"), "Secret(***)");
        let r = Request { verb: Verb::Connect, ssid: Some(b"Cafe".to_vec()), psk: Some(Secret::new("cafe1234")) };
        assert!(!format!("{r:?}").contains("cafe1234"));
    }

    /// The request lines of the contract (docs/SERVICOS.md section 8): the same ones
    /// tests/net/test_netd.sh feeds the helper, the two sides of the format. The password is
    /// hex ("cafe1234"), so a space at either end of one travels whole.
    #[test]
    fn requests_are_the_lines_the_helper_reads() {
        let r = Request { verb: Verb::Connect, ssid: Some(b"Cafe_5G".to_vec()), psk: Some(Secret::new("cafe1234")) };
        assert_eq!(r.render().unwrap().expose(), "connect ssid=436166655f3547 psk=6361666531323334");
        assert_eq!(Request::new(Verb::Status).render().unwrap().expose(), "status");
        let f = Request { verb: Verb::Forget, ssid: Some(b"x".to_vec()), psk: None };
        assert_eq!(f.render().unwrap().expose(), "forget ssid=78");
        // a password with spaces at both ends, and the longest line, are lines of the contract
        let long = Request { verb: Verb::Connect, ssid: Some(vec![b'x'; SSID_MAX]), psk: Some(Secret::new(format!(" {} ", "p".repeat(61)))) };
        let line = long.render().unwrap();
        assert!(line.expose().contains(" psk=20"), "{}", line.expose().len());
        assert!(crate::contract::check_request(&format!("{} id=18446744073709551615 by=18446744073709551615", line.expose())).is_ok());
        assert!(line.expose().len() + 50 < 512, "inside the 512 bytes the helper takes");
        // the contract's own reader splits it
        let rendered = r.render().unwrap();
        let (verb, rest) = crate::contract::parse_request(rendered.expose()).unwrap();
        assert_eq!((verb, rest), ("connect", "ssid=436166655f3547 psk=6361666531323334"));
    }

    #[test]
    fn requests_the_helper_would_refuse_are_not_sent() {
        let bad = [
            Request { verb: Verb::Connect, ssid: None, psk: None },
            Request { verb: Verb::Connect, ssid: Some(Vec::new()), psk: None },
            Request { verb: Verb::Connect, ssid: Some(vec![b'a'; 33]), psk: None },
            Request { verb: Verb::Status, ssid: Some(b"a".to_vec()), psk: None },
            Request { verb: Verb::Forget, ssid: Some(b"a".to_vec()), psk: Some(Secret::new("12345678")) },
            Request { verb: Verb::Connect, ssid: Some(b"a".to_vec()), psk: Some(Secret::new("short")) },
            Request { verb: Verb::Connect, ssid: Some(b"a".to_vec()), psk: Some(Secret::new("two\nlines1")) },
        ];
        for r in bad {
            assert!(r.render().is_err(), "{r:?}");
        }
    }

    /// The state of the contract as `lume-netd` writes it in the example of
    /// tests/net/test_netd.sh and docs/SERVICOS.md section 8: the last status, the WPS word and
    /// the answers of three requests.
    const STATE: &str = "version 1\npid 640\nradio on\ndevice wlan0\nstate connected\nssid 43617361\nip 192.168.0.42\nwps fail timeout\nreply 8 ok\ndata 8 net 80 1 1 43617361\ndata 8 net 55 0 0 4f70656e\nreply 9 fail auth\nreply 10 ok\ndata 10 saved 43617361\n";

    #[test]
    fn the_state_of_the_contract_is_read_as_the_helper_writes_it() {
        let s = crate::contract::State::parse(STATE).unwrap();
        assert_eq!(s.get("wps"), Some("fail timeout"));
        let lines = |id| match Reply::of(&s, id) {
            Some(Reply::Ok(l)) => l,
            r => panic!("{r:?}"),
        };
        // the data lines of an answer are what the parsers of each verb read
        let st = Status::parse(&[s.get("radio").map(|v| format!("radio {v}")).unwrap(), format!("device {}", s.get("device").unwrap()), format!("state {}", s.get("state").unwrap()), format!("ssid {}", s.get("ssid").unwrap()), format!("ip {}", s.get("ip").unwrap())]);
        assert_eq!((st.radio_on, st.state, st.ssid.as_deref(), st.ip.as_deref()), (true, State::Connected, Some(&b"Casa"[..]), Some("192.168.0.42")));
        let nets = merge_scan(&lines(8), &parse_saved(&lines(10)));
        assert_eq!(nets.iter().map(Network::name).collect::<Vec<_>>(), ["Casa", "Open"]);
        assert!(nets[0].in_use && nets[0].secure && nets[0].saved && !nets[1].secure);
        assert_eq!(Reply::of(&s, 9), Some(Reply::Fail("auth".into())));
        assert_eq!(ConnectResult::from_reason("auth"), Some(ConnectResult::Auth));
        // the password is never a line of the state
        assert!(!STATE.contains("psk"));
        // an old reader: a state of another version is unavailable, not a misread
        let d = tmpdir("state");
        std::fs::write(d.join("state"), STATE.replace("version 1", "version 2")).unwrap();
        let c = Client::with_poll(d.to_path_buf(), Duration::from_millis(5));
        assert!(matches!(c.caller.state(), Err(crate::contract::Unavailable::Version(2))));
    }

    #[test]
    fn status_parses() {
        let l = |v: &[&str]| v.iter().map(|s| s.to_string()).collect::<Vec<_>>();
        let st = Status::parse(&l(&["radio on", "device wlan0", "state connected", "ssid 43617361", "ip 192.168.0.42"]));
        assert_eq!(st, Status { radio_on: true, device: Some("wlan0".into()), state: State::Connected, ssid: Some(b"Casa".to_vec()), ip: Some("192.168.0.42".into()) });
        let st = Status::parse(&l(&["radio off", "device -", "state unavailable"]));
        assert_eq!(st, Status { radio_on: false, device: None, state: State::Unavailable, ssid: None, ip: None });
    }

    #[test]
    fn scan_merges_sorts_and_marks_saved() {
        let l = |v: &[&str]| v.iter().map(|s| s.to_string()).collect::<Vec<_>>();
        let lines = l(&[
            "net 40 0 0 4f70656e",
            "net 80 1 1 43617361",
            "net 55 1 0 43414645",
            "net 20 0 0 4f70656e",
            "net 70 0 0 4f70656e",
            "net x 1 0 41",
            "garbage",
            "net 10 1 0 zz",
        ]);
        let v = merge_scan(&lines, &[b"CAFE".to_vec()]);
        let names: Vec<_> = v.iter().map(Network::name).collect();
        assert_eq!(names, ["Casa", "Open", "CAFE"]);
        assert_eq!(v[1].signal, 70);
        assert!(v[0].in_use && v[0].secure && !v[0].saved);
        assert!(v[2].saved);
        assert_eq!(v.iter().map(Network::bars).collect::<Vec<_>>(), [4, 3, 3]);
        assert_eq!(parse_saved(&l(&["saved 43617361", "saved zz", "other"])), vec![b"Casa".to_vec()]);
    }

    fn client(dir: &Path) -> Client {
        Client::with_poll(dir.to_path_buf(), Duration::from_millis(5))
    }

    #[test]
    fn client_talks_to_the_helper() {
        let d = tmpdir("client");
        let h = reqstate::fakesvc::serve("net", d.to_path_buf(), 4, |line| {
            if line.starts_with("status ") {
                Reply::Ok(vec!["radio on".into(), "device wlan0".into(), "state connected".into(), "ssid 43617361".into(), "ip 10.0.0.2".into()])
            } else if line.contains(" psk=77726f6e672d70617373 ") {
                Reply::Fail("auth".into())
            } else if line.starts_with("connect ") {
                Reply::Ok(vec![])
            } else {
                Reply::Fail("unknown verb".into())
            }
        });
        let c = client(&d);
        let st = c.status().unwrap();
        assert_eq!(st.ssid.as_deref(), Some(&b"Casa"[..]));
        assert_eq!(c.connect(b"Casa", Some(Secret::new("right-pass"))).unwrap(), ConnectResult::Ok);
        assert_eq!(c.connect(b"Casa", Some(Secret::new("wrong-pass"))).unwrap(), ConnectResult::Auth);
        assert!(matches!(c.disconnect(), Err(WifiError::Refused(r)) if r == "unknown verb"));
        let seen = h.join().unwrap();
        // the password travelled only in the request line, as hex, with the id and the time
        assert!(seen[1].starts_with("connect ssid=43617361 psk=72696768742d70617373 id="), "{seen:?}");
        assert!(seen[1].contains(" by="), "{seen:?}");
        // and is in no state the helper wrote (the fake writes the answers the way the shell does)
        let state = fs::read_to_string(d.join("state")).unwrap();
        assert!(!state.contains("right-pass") && !state.contains("psk") && !state.contains("72696768742d70617373"), "{state}");
        assert!(state.starts_with("version 1\npid "), "{state}");
    }

    #[test]
    fn client_without_service_or_answer() {
        let d = tmpdir("noanswer");
        let c = client(&d.join("missing"));
        assert!(matches!(c.status(), Err(WifiError::NoService)));
        // a helper that never answers
        let svc = crate::contract::Service::at("net", d.to_path_buf(), VERSIONS);
        svc.write_state(&crate::contract::State::new(1)).unwrap();
        reqstate::fakesvc::mkfifo(&svc.cmd_path());
        let _held = fs::OpenOptions::new().read(true).write(true).open(svc.cmd_path()).unwrap();
        let mut c = client(&d);
        c.timeouts.quick = Duration::from_millis(60);
        assert!(matches!(c.status(), Err(WifiError::Timeout)));
        // a call in a thread: the caller gets the answer through the channel
        let rx = in_thread(move || c.status().is_err());
        assert!(rx.recv_timeout(Duration::from_secs(5)).unwrap());
        // a request the helper would refuse is not sent
        let c = client(&d);
        assert!(matches!(c.forget(&[b'a'; 40]), Err(WifiError::Invalid(_))));
    }

    #[test]
    fn the_launcher_wakes_ssh_wifi_by_one_request_line() {
        let d = tmpdir("wake");
        let dir = d.join("ssh-wifi");
        // no service: back at once, the folder is never made
        let t = Instant::now();
        assert!(matches!(wake_ssh_in(dir.clone()), Err(SendError::NotRunning)));
        assert!(t.elapsed() < Duration::from_secs(1) && !dir.exists());
        let svc = Service::at("ssh-wifi", dir.clone(), VERSIONS);
        reqstate::fakesvc::mkfifo(&svc.cmd_path());
        let mut fifo = fs::OpenOptions::new().read(true).write(true).custom_flags(libc::O_NONBLOCK).open(svc.cmd_path()).unwrap();
        wake_ssh_in(dir).unwrap();
        let mut got = String::new();
        std::io::Read::read_to_string(&mut fifo, &mut got).ok();
        // the line tests/net/test_ssh_wifi.sh sends the service
        assert_eq!(got, "wake\n");
        assert_eq!(crate::contract::parse_request(got.trim_end()), Some(("wake", "")));
    }

    #[test]
    fn fake_plays_the_prototype() {
        let f = Fake::prototype();
        let st = f.status().unwrap();
        assert_eq!((st.radio_on, st.state.clone(), st.ssid.as_deref()), (true, State::Connected, Some(&b"Casa"[..])));
        let names: Vec<_> = f.scan().unwrap().iter().map(Network::name).collect();
        assert_eq!(names, ["Casa", "Cafe_5G", "Biblioteca", "Vizinho"]);
        assert_eq!(f.saved().unwrap(), vec![b"Casa".to_vec(), b"Escritorio".to_vec()]);
        assert_eq!(f.connect(b"Cafe_5G", Some(Secret::new("wrongpass"))).unwrap(), ConnectResult::Auth);
        assert_eq!(f.status().unwrap().ssid, None);
        assert_eq!(f.connect(b"Escritorio", None).unwrap(), ConnectResult::Range);
        assert_eq!(f.connect(b"Cafe_5G", Some(Secret::new("cafe1234"))).unwrap(), ConnectResult::Ok);
        assert!(f.saved().unwrap().contains(&b"Cafe_5G".to_vec()));
        assert_eq!(f.connect(b"Biblioteca", None).unwrap(), ConnectResult::Ok);
        assert_eq!(f.connect(b"Casa", None).unwrap(), ConnectResult::Ok);
        f.forget(b"Casa").unwrap();
        assert_eq!(f.status().unwrap().ssid, None);
        assert!(!f.saved().unwrap().contains(&b"Casa".to_vec()));
        f.set_on(false).unwrap();
        assert!(f.scan().unwrap().is_empty());
        assert_eq!(f.status().unwrap().state, State::Unavailable);
        f.0.lock().unwrap().device = false;
        assert_eq!(f.connect(b"Casa", None).unwrap(), ConnectResult::NoDevice);
        // the call log never holds a password
        assert!(!f.0.lock().unwrap().calls.iter().any(|c| c.contains("cafe1234")));
    }

    // ---- 6.4: card files, WPS, forget all ----------------------------------------------------

    fn nets(text: &[u8]) -> Vec<(String, Option<String>)> {
        parse_card_file(text).unwrap().into_iter().map(|n| (ssid_name(&n.ssid), n.psk.map(|p| p.expose().to_string()))).collect()
    }

    #[test]
    fn card_file_valid_with_bom_and_crlf() {
        assert_eq!(nets(b"\xef\xbb\xbfrede = MinhaRede\r\nsenha = minhasenha\r\n"), [("MinhaRede".into(), Some("minhasenha".into()))]);
        assert_eq!(nets(b"name: Home\npassword: 12345678"), [("Home".into(), Some("12345678".into()))]);
        assert_eq!(nets("NOMBRE = Casa\nContraseña = clave-1234\n".as_bytes()), [("Casa".into(), Some("clave-1234".into()))]);
        assert_eq!(nets("red=Casa\nCONTRASEÑA=clave-1234".as_bytes()), [("Casa".into(), Some("clave-1234".into()))]);
    }

    #[test]
    fn card_file_open_several_quotes_and_order() {
        let text = b"# my networks\n\tName: \"Two Words \"\nPassword: 'pw with spaces'\njust a line\n\nSSID=OpenOne\npass = early=pass:1\nnetwork = Early\n";
        assert_eq!(
            nets(text),
            [
                ("Two Words ".into(), Some("pw with spaces".into())),
                ("OpenOne".into(), Some("early=pass:1".into())),
                ("Early".into(), None),
            ]
        );
        // a password before the first name goes to the first network; the last one counts
        assert_eq!(nets(b"key = first-pass\nssid = A\nkey = second-pass\n"), [("A".into(), Some("second-pass".into()))]);
        // a lone quote stays
        assert_eq!(nets(b"rede = \"\n"), [("\"".into(), None)]);
    }

    #[test]
    fn card_file_refused_or_not_a_network_file() {
        assert_eq!(parse_card_file(b"red = Vizinho\nclave = 1234\n").unwrap_err(), CardFileError::Password);
        assert_eq!(parse_card_file(b"rede = X\nsenha =\n").unwrap_err(), CardFileError::Password);
        assert_eq!(parse_card_file("rede = X\nsenha = senha-ção-123\n".as_bytes()).unwrap_err(), CardFileError::Password);
        assert_eq!(parse_card_file(format!("ssid = {}\n", "a".repeat(33)).as_bytes()).unwrap_err(), CardFileError::Name);
        assert_eq!(parse_card_file(b"nome =\nsenha = 12345678\n").unwrap_err(), CardFileError::Name);
        // one bad network refuses the file
        assert_eq!(parse_card_file(b"rede = Good\nsenha = 12345678\nrede = Bad\nsenha = 1\n").unwrap_err(), CardFileError::Password);
        // no name line: not a network file
        assert!(parse_card_file(b"hello: world\npassword = notanetwork\n").unwrap().is_empty());
        assert!(parse_card_file(b"").unwrap().is_empty());
    }

    #[test]
    fn the_card_guide_is_not_a_network_file() {
        let guide = Path::new(env!("CARGO_MANIFEST_DIR")).join("../../aports/lume-net/files/usr/share/lume/LEIA-ME-rede.txt");
        let text = fs::read(&guide).unwrap();
        assert!(parse_card_file(&text).unwrap().is_empty());
        // and its three examples, without the "#", are good files
        let s = String::from_utf8(text).unwrap();
        let examples: Vec<&str> = s.lines().filter_map(|l| l.strip_prefix("#   ")).collect();
        assert_eq!(examples.len(), 6);
        for pair in examples.chunks(2) {
            let n = nets(pair.join("\n").as_bytes());
            assert_eq!(n.len(), 1, "{pair:?}");
            assert!(n[0].1.is_some());
        }
    }

    #[test]
    fn import_and_wps_answers_parse() {
        let l = |v: &[&str]| v.iter().map(|s| s.to_string()).collect::<Vec<_>>();
        let r = ImportResult::parse(&l(&[
            "added 43617361",
            "added 4f70656e",
            "bad password 76697a696e686f2e747874",
            "bad name 6c6f6e672e747874",
            "bad save 782e747874",
            "connected 43617361",
            "failed 4f70656e auth",
            "added zz",
            "garbage",
        ]));
        assert_eq!(r.added, [b"Casa".to_vec(), b"Open".to_vec()]);
        assert_eq!(
            r.bad,
            [
                BadCardFile { file: "vizinho.txt".into(), reason: CardFileError::Password },
                BadCardFile { file: "long.txt".into(), reason: CardFileError::Name },
                BadCardFile { file: "x.txt".into(), reason: CardFileError::Other("save".into()) },
            ]
        );
        assert_eq!(r.connected.as_deref(), Some(&b"Casa"[..]));
        assert_eq!(r.failed, [(b"Open".to_vec(), ConnectResult::Auth)]);
        assert!(ImportResult::parse(&[]).is_empty());

        let w = |s: &str| WpsState::parse(&l(&[s]));
        assert_eq!(w("wps idle"), Some(WpsState::Idle));
        assert_eq!(w("wps running 87"), Some(WpsState::Running { left: 87 }));
        assert_eq!(w("wps ok 43617361 1"), Some(WpsState::Done { ssid: b"Casa".to_vec(), connected: true }));
        assert_eq!(w("wps ok 43617361 0"), Some(WpsState::Done { ssid: b"Casa".to_vec(), connected: false }));
        assert_eq!(w("wps fail timeout"), Some(WpsState::Failed(WpsFail::Timeout)));
        assert_eq!(w("wps fail refused"), Some(WpsState::Failed(WpsFail::Refused)));
        assert_eq!(w("wps fail cancelled"), Some(WpsState::Failed(WpsFail::Cancelled)));
        assert_eq!(w("wps fail what"), Some(WpsState::Failed(WpsFail::Error)));
        for bad in ["wps running x", "wps ok zz 1", "wps", "other"] {
            assert_eq!(w(bad), None, "{bad:?}");
        }
    }

    #[test]
    fn client_new_verbs() {
        let d = tmpdir("newverbs");
        let h = reqstate::fakesvc::serve("net", d.to_path_buf(), 6, |line| {
            let ok = |l: &[&str]| Reply::Ok(l.iter().map(|s| s.to_string()).collect());
            match line.split(' ').next().unwrap_or_default() {
                "import" => ok(&["added 43617361", "bad password 612e747874", "connected 43617361"]),
                "wps" | "wps-cancel" => ok(&[]),
                "wps-status" => ok(&["wps ok 43617361 1"]),
                "forget-all" => ok(&["forgot 3"]),
                _ => Reply::Fail("unknown verb".into()),
            }
        });
        let c = client(&d);
        let r = c.import_card().unwrap();
        assert_eq!((r.added.len(), r.bad.len(), r.connected.is_some()), (1, 1, true));
        assert_eq!(r.bad[0].file, "a.txt");
        assert_eq!(c.wps_start().unwrap(), WpsState::Running { left: WPS_SECONDS });
        assert_eq!(c.wps_status().unwrap(), WpsState::Done { ssid: b"Casa".to_vec(), connected: true });
        c.wps_cancel().unwrap();
        assert_eq!(c.forget_all().unwrap(), 3);
        assert!(c.saved().is_err());
        let seen = h.join().unwrap();
        let verbs: Vec<_> = seen.iter().map(|l| l.split(' ').next().unwrap()).collect();
        assert_eq!(verbs, ["import", "wps", "wps-status", "wps-cancel", "forget-all", "saved"]);

        let d = tmpdir("wpsnodev");
        let h = reqstate::fakesvc::serve("net", d.to_path_buf(), 1, |_| Reply::Fail("nodevice".into()));
        assert_eq!(client(&d).wps_start().unwrap(), WpsState::Failed(WpsFail::NoDevice));
        h.join().unwrap();
    }

    #[test]
    fn fake_imports_the_card() {
        let f = Fake::prototype();
        f.0.lock().unwrap().card = vec![
            ("cafe.txt".into(), b"rede = Cafe_5G\nsenha = cafe1234\n".to_vec()),
            ("vizinho.txt".into(), b"rede = Vizinho\nsenha = 123\n".to_vec()),
            ("LEIA-ME.txt".into(), b"# rede = Exemplo\n".to_vec()),
            ("abc123.wifi".into(), b"ssid 61\n".to_vec()),
        ];
        let r = f.import_card().unwrap();
        assert_eq!(r.added, [b"Cafe_5G".to_vec()]);
        assert_eq!(r.bad, [BadCardFile { file: "vizinho.txt".into(), reason: CardFileError::Password }]);
        // it connects over "Casa"
        assert_eq!(r.connected.as_deref(), Some(&b"Cafe_5G"[..]));
        assert_eq!(f.status().unwrap().ssid.as_deref(), Some(&b"Cafe_5G"[..]));
        assert!(f.saved().unwrap().contains(&b"Cafe_5G".to_vec()));
        let left: Vec<_> = f.0.lock().unwrap().card.iter().map(|(n, _)| n.clone()).collect();
        assert_eq!(left, ["vizinho.txt", "LEIA-ME.txt", "abc123.wifi"]);
        // a wrong password in the file: saved, the connection fails as Auth
        f.0.lock().unwrap().card = vec![("v.txt".into(), b"red = Vizinho\nclave = not-the-one\n".to_vec())];
        let r = f.import_card().unwrap();
        assert_eq!((r.added.len(), r.connected.clone(), r.failed.clone()), (1, None, vec![(b"Vizinho".to_vec(), ConnectResult::Auth)]));
        assert!(f.import_card().unwrap().is_empty());
        assert!(!f.0.lock().unwrap().calls.iter().any(|c| c.contains("cafe1234") || c.contains("not-the-one")));
    }

    #[test]
    fn fake_wps_outcomes_and_wps_run() {
        fn no_tick(_: u32) {}
        let stop = AtomicBool::new(false);
        let f = Fake::prototype();
        f.0.lock().unwrap().conn = None;
        let mut ticks = Vec::new();
        let end = wps_run(&f, &stop, Duration::ZERO, &mut |s| ticks.push(s)).unwrap();
        assert_eq!(end, WpsState::Done { ssid: b"Cafe_5G".to_vec(), connected: true });
        assert_eq!(ticks, [120, 114]);
        assert_eq!(f.status().unwrap().ssid.as_deref(), Some(&b"Cafe_5G"[..]));
        assert!(f.saved().unwrap().contains(&b"Cafe_5G".to_vec()));

        f.0.lock().unwrap().wps_outcome = FakeWps::Timeout;
        assert_eq!(wps_run(&f, &stop, Duration::ZERO, &mut no_tick).unwrap(), WpsState::Failed(WpsFail::Timeout));
        f.0.lock().unwrap().wps_outcome = FakeWps::Refused;
        assert_eq!(wps_run(&f, &stop, Duration::ZERO, &mut no_tick).unwrap(), WpsState::Failed(WpsFail::Refused));

        // cancelled by the user while it waits
        f.0.lock().unwrap().wps_polls = 1000;
        let stop = AtomicBool::new(false);
        let mut n = 0;
        let end = wps_run(&f, &stop, Duration::ZERO, &mut |_| {
            n += 1;
            if n == 3 {
                stop.store(true, Ordering::Relaxed);
            }
        })
        .unwrap();
        assert_eq!(end, WpsState::Failed(WpsFail::Cancelled));
        assert!(f.0.lock().unwrap().calls.contains(&"wps-cancel".to_string()));

        f.0.lock().unwrap().device = false;
        assert_eq!(wps_run(&f, &stop, Duration::ZERO, &mut no_tick).unwrap(), WpsState::Failed(WpsFail::NoDevice));
    }

    #[test]
    fn fake_forgets_all() {
        let f = Fake::prototype();
        assert_eq!(f.forget_all().unwrap(), 2);
        assert!(f.saved().unwrap().is_empty());
        assert_eq!(f.status().unwrap().ssid, None);
        assert_eq!(f.forget_all().unwrap(), 0);
    }
}
