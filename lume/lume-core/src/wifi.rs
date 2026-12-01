//! Wi-Fi of the Settings (openspec launcher-adjustments 6.2, docs/LAUNCHER.md "Pedidos de
//! Wi-Fi"): the client of the root helper `lume-netd` and a fake backend for the screen tests.
//!
//! The launcher runs as the user `game`. NetworkManager would take its orders, but the root
//! layer is RAM: a network saved by `nmcli` and the radio state are gone after a reboot. The
//! root service `lume-netd` keeps them on the card (`ROMS/system/network/`) and serves fixed
//! verbs through the folder `$LUME_RUN/net` (default `/run/lume/net`, root:game 0770):
//!
//! - request `req.<id>` (written as a hidden temporary, mode 0600, renamed into place): lines
//!   `verb <verb>`, `ssid <hex>` (connect, forget), `psk <password>` (connect, optional);
//! - answer `reply.<id>`: `ok` or `fail <reason>` on the first line, then data lines.
//!
//! The password only travels inside the 0600 request file: never a process argument, never a
//! log line. [`Secret`] wipes its bytes on drop and never prints them.
//!
//! [`Wifi`] mirrors the prototype's `Lume.system.wifi` (status, setOn, saved, scan, connect,
//! disconnect, forget). Every call blocks until the answer or its timeout (scan a few seconds,
//! connect up to ~45 s), so lume-ui runs them off the render loop with [`in_thread`].

use std::fmt;
use std::fs::{self, OpenOptions};
use std::io::{self, Write};
use std::os::unix::fs::OpenOptionsExt;
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicU64, Ordering};
use std::sync::{mpsc, Mutex};
use std::thread;
use std::time::{Duration, Instant};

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

    /// The request file, checked the way the helper checks it (it refuses anything else).
    /// A [`Secret`], since it may hold the password.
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
        let mut out = format!("verb {}\n", self.verb.name());
        if let Some(s) = &self.ssid {
            out.push_str(&format!("ssid {}\n", hex(s)));
        }
        if let Some(p) = &self.psk {
            out.push_str("psk ");
            out.push_str(p.expose());
            out.push('\n');
        }
        Ok(Secret(out))
    }
}

/// The helper's answer.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Reply {
    /// `ok`, with the data lines after it.
    Ok(Vec<String>),
    /// `fail <reason>`.
    Fail(String),
}

impl Reply {
    pub fn parse(text: &str) -> Option<Reply> {
        let mut lines = text.lines();
        let first = lines.next()?.trim_end();
        if first == "ok" {
            return Some(Reply::Ok(lines.filter(|l| !l.is_empty()).map(str::to_string).collect()));
        }
        let reason = first.strip_prefix("fail ")?.trim();
        (!reason.is_empty()).then(|| Reply::Fail(reason.to_string()))
    }
}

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

/// Request folder: `$LUME_RUN/net` (default `/run/lume/net`).
pub fn request_dir() -> PathBuf {
    std::env::var_os("LUME_RUN").map(PathBuf::from).unwrap_or_else(|| PathBuf::from("/run/lume")).join("net")
}

/// How long each kind of call waits for its answer. The helper serves one request at a time,
/// so a status asked during a connection waits for it.
#[derive(Debug, Clone, Copy)]
pub struct Timeouts {
    pub quick: Duration,
    pub scan: Duration,
    /// The helper lets NetworkManager try for 30 s.
    pub connect: Duration,
}

impl Default for Timeouts {
    fn default() -> Timeouts {
        Timeouts { quick: Duration::from_secs(10), scan: Duration::from_secs(25), connect: Duration::from_secs(45) }
    }
}

/// The client of `lume-netd`.
#[derive(Debug, Clone)]
pub struct Client {
    pub dir: PathBuf,
    pub timeouts: Timeouts,
    pub poll: Duration,
}

impl Default for Client {
    fn default() -> Client {
        Client { dir: request_dir(), timeouts: Timeouts::default(), poll: Duration::from_millis(50) }
    }
}

static NEXT_ID: AtomicU64 = AtomicU64::new(1);

fn next_id() -> u64 {
    // unique per process and call; the helper takes 1 to 20 digits
    (u64::from(std::process::id()) % 1_000_000) * 1_000_000 + NEXT_ID.fetch_add(1, Ordering::Relaxed) % 1_000_000
}

/// Writes the request: a hidden temporary of mode 0600, renamed to `req.<id>` (the helper
/// watches for moved-in files).
fn write_request(dir: &Path, id: u64, body: &Secret) -> io::Result<()> {
    let tmp = dir.join(format!(".req.{id}.tmp"));
    let _ = fs::remove_file(&tmp);
    let r = (|| {
        let mut f = OpenOptions::new().write(true).create_new(true).mode(0o600).open(&tmp)?;
        f.write_all(body.expose().as_bytes())?;
        drop(f);
        fs::rename(&tmp, dir.join(format!("req.{id}")))
    })();
    if r.is_err() {
        let _ = fs::remove_file(&tmp);
    }
    r
}

impl Client {
    pub fn new(dir: PathBuf) -> Client {
        Client { dir, ..Client::default() }
    }

    /// One request and its answer, within `timeout`.
    pub fn call(&self, req: &Request, timeout: Duration) -> Result<Reply> {
        let body = req.render().map_err(|e| WifiError::Invalid(e.to_string()))?;
        if !self.dir.is_dir() {
            return Err(WifiError::NoService);
        }
        let id = next_id();
        write_request(&self.dir, id, &body).map_err(WifiError::Io)?;
        drop(body);
        let reply = self.dir.join(format!("reply.{id}"));
        let deadline = Instant::now() + timeout;
        loop {
            match fs::read_to_string(&reply) {
                Ok(text) => {
                    let _ = fs::remove_file(&reply);
                    return Reply::parse(&text).ok_or_else(|| WifiError::Refused("unreadable answer".into()));
                }
                Err(e) if e.kind() == io::ErrorKind::NotFound => {}
                Err(e) => return Err(WifiError::Io(e)),
            }
            if Instant::now() >= deadline {
                // not taken yet: withdrawn, so it does not run after the screen gave up
                let _ = fs::remove_file(self.dir.join(format!("req.{id}")));
                return Err(WifiError::Timeout);
            }
            thread::sleep(self.poll);
        }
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
            Reply::Fail(r) => match r.as_str() {
                "auth" => Ok(ConnectResult::Auth),
                "range" => Ok(ConnectResult::Range),
                "timeout" => Ok(ConnectResult::Timeout),
                "nodevice" => Ok(ConnectResult::NoDevice),
                _ => Err(WifiError::Refused(r)),
            },
        }
    }

    fn disconnect(&self) -> Result<()> {
        self.ok(&Request::new(Verb::Disconnect), self.timeouts.quick).map(|_| ())
    }

    fn forget(&self, ssid: &[u8]) -> Result<()> {
        let req = Request { verb: Verb::Forget, ssid: Some(ssid.to_vec()), psk: None };
        self.ok(&req, self.timeouts.quick).map(|_| ())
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
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::os::unix::fs::PermissionsExt;

    fn tmpdir(name: &str) -> PathBuf {
        let d = std::env::temp_dir().join(format!("lume-wifi-{name}-{}", std::process::id()));
        let _ = fs::remove_dir_all(&d);
        fs::create_dir_all(&d).unwrap();
        d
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

    #[test]
    fn requests_render_like_the_helper_reads_them() {
        let r = Request { verb: Verb::Connect, ssid: Some(b"Cafe_5G".to_vec()), psk: Some(Secret::new("cafe1234")) };
        assert_eq!(r.render().unwrap().expose(), "verb connect\nssid 436166655f3547\npsk cafe1234\n");
        assert_eq!(Request::new(Verb::Status).render().unwrap().expose(), "verb status\n");
        let f = Request { verb: Verb::Forget, ssid: Some(b"x".to_vec()), psk: None };
        assert_eq!(f.render().unwrap().expose(), "verb forget\nssid 78\n");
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

    #[test]
    fn replies_parse() {
        assert_eq!(Reply::parse("ok\n"), Some(Reply::Ok(vec![])));
        assert_eq!(Reply::parse("ok\nradio on\nstate connected\n"), Some(Reply::Ok(vec!["radio on".into(), "state connected".into()])));
        assert_eq!(Reply::parse("fail auth\n"), Some(Reply::Fail("auth".into())));
        for bad in ["", "fail", "fail \n", "OK", "done"] {
            assert_eq!(Reply::parse(bad), None, "{bad:?}");
        }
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

    /// A stand-in for lume-netd in a thread: answers every request with `answer(body)`, and
    /// keeps the request bodies and modes it saw.
    fn serve(dir: PathBuf, n: usize, answer: fn(&str) -> String) -> thread::JoinHandle<Vec<(String, u32)>> {
        thread::spawn(move || {
            let mut seen = Vec::new();
            let deadline = Instant::now() + Duration::from_secs(10);
            while seen.len() < n && Instant::now() < deadline {
                for e in fs::read_dir(&dir).unwrap().flatten() {
                    let name = e.file_name().to_string_lossy().into_owned();
                    let Some(id) = name.strip_prefix("req.") else { continue };
                    let body = fs::read_to_string(e.path()).unwrap();
                    let mode = e.metadata().unwrap().permissions().mode() & 0o777;
                    fs::remove_file(e.path()).unwrap();
                    fs::write(dir.join(format!(".r{id}")), answer(&body)).unwrap();
                    fs::rename(dir.join(format!(".r{id}")), dir.join(format!("reply.{id}"))).unwrap();
                    seen.push((body, mode));
                }
                thread::sleep(Duration::from_millis(5));
            }
            seen
        })
    }

    fn client(dir: &Path) -> Client {
        Client { dir: dir.to_path_buf(), timeouts: Timeouts::default(), poll: Duration::from_millis(5) }
    }

    #[test]
    fn client_talks_to_the_helper() {
        let d = tmpdir("client");
        let h = serve(d.clone(), 4, |body| {
            if body.contains("verb status") {
                "ok\nradio on\ndevice wlan0\nstate connected\nssid 43617361\nip 10.0.0.2\n".into()
            } else if body.contains("psk wrong-pass") {
                "fail auth\n".into()
            } else if body.contains("verb connect") {
                "ok\n".into()
            } else {
                "fail unknown verb\n".into()
            }
        });
        let c = client(&d);
        let st = c.status().unwrap();
        assert_eq!(st.ssid.as_deref(), Some(&b"Casa"[..]));
        assert_eq!(c.connect(b"Casa", Some(Secret::new("right-pass"))).unwrap(), ConnectResult::Ok);
        assert_eq!(c.connect(b"Casa", Some(Secret::new("wrong-pass"))).unwrap(), ConnectResult::Auth);
        assert!(matches!(c.disconnect(), Err(WifiError::Refused(r)) if r == "unknown verb"));
        let seen = h.join().unwrap();
        // every request was 0600 and the password only travelled in it
        assert!(seen.iter().all(|(_, m)| *m == 0o600), "{seen:?}");
        assert_eq!(seen[1].0, "verb connect\nssid 43617361\npsk right-pass\n");
        // nothing left behind: requests taken, answers read and removed
        assert_eq!(fs::read_dir(&d).unwrap().count(), 0);
        let _ = fs::remove_dir_all(&d);
    }

    #[test]
    fn client_without_service_or_answer() {
        let d = tmpdir("noanswer");
        let c = client(&d.join("missing"));
        assert!(matches!(c.status(), Err(WifiError::NoService)));
        let mut c = client(&d);
        c.timeouts.quick = Duration::from_millis(60);
        assert!(matches!(c.status(), Err(WifiError::Timeout)));
        // the request is withdrawn on the timeout
        assert_eq!(fs::read_dir(&d).unwrap().count(), 0);
        // a call in a thread: the caller gets the answer through the channel
        let rx = in_thread(move || c.status().is_err());
        assert!(rx.recv_timeout(Duration::from_secs(5)).unwrap());
        let _ = fs::remove_dir_all(&d);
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
}
