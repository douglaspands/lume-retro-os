//! The services `lume-ctl` knows: one row of [`table`] each, built only on the clients of
//! `lume-core` (lume-integration D4: no rule of its own).
//!
//! A row says where the service lives, which state versions of the contract this build reads
//! (`lume_core::contract`, docs/SERVICOS.md section 19), how its state shows until the service
//! is migrated to the contract, and how a request is sent to it. A migrated service needs no new
//! code here: once `/run/lume/<service>/state` exists it is read through the contract reader,
//! and once `/run/lume/<service>/cmd` is a FIFO a request goes there as one `verb args` line.
//! A new channel (the clients of task 2.1) is one more row.

use std::fs;
use std::io;
use std::os::unix::fs::FileTypeExt;
use std::path::{Path, PathBuf};

use lume_core::contract::{self, SendError, Service, Unavailable};
use lume_core::{bluetooth, cardreq, clock, link, paths, power, powerstate, progress, sleep, wifi};

/// What `status` shows of one service.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Block {
    /// it runs: its state, one line each
    Running(Vec<String>),
    NotRunning,
    /// it may run, but its state cannot be read by this build (why, never the text read)
    Unavailable(String),
}

impl Block {
    /// The block as printed: `<name>: running` and its lines indented, or one line.
    pub fn render(&self, name: &str) -> String {
        match self {
            Block::Running(lines) => {
                let mut s = format!("{name}: running\n");
                for l in lines {
                    s.push_str("  ");
                    s.push_str(l);
                    s.push('\n');
                }
                s
            }
            Block::NotRunning => format!("{name}: not running\n"),
            Block::Unavailable(why) => format!("{name}: unavailable ({why})\n"),
        }
    }
}

/// How a service shows its state until it follows the contract.
#[derive(Debug, Clone, Copy)]
pub enum Legacy {
    /// The state files of its folder, `<file> <line>` for each line; no folder = not running.
    /// Requests and answers (`req.*`, `reply.*`), hidden temporaries, FIFOs and sockets are
    /// never shown (a Wi-Fi request may hold a password).
    Folder,
    /// The same, one line per file (the `key=value` lines of a progress task joined).
    FolderJoined,
    /// One file of `key value` lines (`power.state`); no file = not running.
    File(fn() -> PathBuf),
    /// The JSON state of `lume-link`, a frozen exception of the contract (D2).
    Link,
}

/// What came of a request.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Outcome {
    /// delivered; its outcome shows in the state or the events
    Sent,
    /// the request folder services (Bluetooth, Wi-Fi) answer at once: the answer's lines
    Answer(Vec<String>),
    NotRunning,
    /// the service refused it, or was too busy to take it
    Refused(String),
    /// not a request this service takes
    Usage(String),
}

/// One service.
pub struct View {
    /// the folder name under `/run/lume` (`lume-ctl <name> ...`)
    pub name: &'static str,
    pub about: &'static str,
    /// the service folder, from its client: where a migrated service keeps `state` and `cmd`
    pub dir: fn() -> PathBuf,
    /// the state versions of the contract this build reads; None: the service never follows
    /// the line contract (a JSON exception, or a format of its own)
    pub contract: Option<&'static [u32]>,
    pub legacy: Legacy,
    /// the requests it takes, for the help; empty = none
    pub requests: &'static str,
    /// how a request goes before the service has a contract `cmd`
    pub send: Option<fn(&[String]) -> Outcome>,
}

/// Version 1 of the contract. A migration (tasks 3.1 to 3.4) that gives the client its own
/// constant puts that constant in the row instead.
const V1: &[u32] = &[1];

/// Every service lume-ctl shows, in the order of `status`.
pub fn table() -> Vec<View> {
    vec![
        View {
            name: "power",
            about: "lume-power: power profile of the scenario (power.state)",
            dir: || paths::service_dir("power"),
            contract: Some(V1),
            legacy: Legacy::File(powerstate::state_path),
            requests: "menu | idle | end | reload | suspend | resume | match on|off | game <system> <core> [<key>]",
            send: Some(send_power),
        },
        View {
            name: "sleep",
            about: "lume-sleep: suspend and power off by the power button",
            dir: sleep::dir,
            contract: Some(V1),
            legacy: Legacy::Folder,
            requests: "suspend | poweroff (only the power button wakes the console)",
            send: Some(send_sleep),
        },
        View {
            name: "link",
            about: "lume-link: the session between consoles on the cable (JSON state)",
            dir: || link::state_path().parent().map(Path::to_path_buf).unwrap_or_default(),
            contract: None,
            legacy: Legacy::Link,
            requests: "<req> [<key>=<value>...], e.g. cancel invite=7 (docs/LUME-LINK.md)",
            send: Some(send_link),
        },
        View {
            name: "bt",
            about: "lume-btd: Bluetooth (answers at once)",
            dir: bluetooth::request_dir,
            contract: Some(V1),
            legacy: Legacy::Folder,
            requests: "status | on | off | paired | scan | cancel | reconnect | forget-all | save | pair-first headset|controller | pair|connect|disconnect|forget <mac>",
            send: Some(send_bt),
        },
        View {
            name: "net",
            about: "lume-netd: Wi-Fi (answers at once)",
            dir: wifi::request_dir,
            contract: Some(V1),
            legacy: Legacy::Folder,
            requests: "status | on | off | scan | disconnect | saved | import | wps | wps-status | wps-cancel | forget-all | forget <ssid> (connect only from the launcher: a password on the command line shows in the process list)",
            send: Some(send_net),
        },
        View {
            name: "card",
            about: "lume-card: card maintenance",
            dir: cardreq::request_dir,
            contract: Some(V1),
            legacy: Legacy::Folder,
            requests: "trim",
            send: Some(send_card),
        },
        View {
            name: "clock",
            about: "lume-clock: setting the time",
            dir: clock::request_dir,
            contract: Some(V1),
            legacy: Legacy::Folder,
            requests: "set <epoch seconds, UTC>",
            send: Some(send_clock),
        },
        View {
            name: "progress",
            about: "progress of the loading screens, one file per task (v=1)",
            dir: progress::dir,
            contract: None,
            legacy: Legacy::FolderJoined,
            requests: "",
            send: None,
        },
    ]
}

/// Reads the state of the services, keeping one contract reader per service, so an unknown
/// version is logged once per run (`watch` reads many times).
#[derive(Default)]
pub struct States {
    readers: Vec<(&'static str, contract::Reader)>,
}

impl States {
    pub fn block(&mut self, v: &View) -> Block {
        if let Some(versions) = v.contract {
            let svc = Service::at(v.name, (v.dir)(), versions);
            if svc.state_path().exists() {
                let i = match self.readers.iter().position(|(n, _)| *n == v.name) {
                    Some(i) => i,
                    None => {
                        self.readers.push((v.name, svc.reader("lume-ctl")));
                        self.readers.len() - 1
                    }
                };
                return match self.readers[i].1.read() {
                    Ok(state) => {
                        let mut lines = vec![format!("version {}", state.version)];
                        lines.extend(state.lines().map(|(k, val)| if val.is_empty() { k.to_string() } else { format!("{k} {val}") }));
                        Block::Running(lines)
                    }
                    Err(Unavailable::NotRunning) => Block::NotRunning,
                    Err(e) => Block::Unavailable(e.to_string()),
                };
            }
        }
        match v.legacy {
            Legacy::Folder => folder(&(v.dir)(), false),
            Legacy::FolderJoined => folder(&(v.dir)(), true),
            Legacy::File(path) => file(&path()),
            Legacy::Link => link_block(),
        }
    }
}

/// Where a view is followed by `watch`: its folder, and the file of a [`Legacy::File`] (whose
/// folder is watched for that name only).
pub fn watched(v: &View) -> (PathBuf, Option<PathBuf>) {
    let file = match v.legacy {
        Legacy::File(path) => Some(path()),
        _ => None,
    };
    ((v.dir)(), file)
}

/// A request to `v`: the contract `cmd` when the service has one, else its own way.
pub fn request(v: &View, args: &[String]) -> Outcome {
    if args.is_empty() {
        return Outcome::Usage("no request".into());
    }
    if let Some(versions) = v.contract {
        let svc = Service::at(v.name, (v.dir)(), versions);
        let fifo = fs::metadata(svc.cmd_path()).is_ok_and(|m| m.file_type().is_fifo());
        if fifo || v.send.is_none() {
            return match svc.send(&args.join(" ")) {
                Ok(()) => Outcome::Sent,
                Err(SendError::NotRunning) => Outcome::NotRunning,
                Err(SendError::Invalid(what)) => Outcome::Usage(format!("invalid request: {what}")),
                Err(e) => Outcome::Refused(e.to_string()),
            };
        }
    }
    match v.send {
        Some(send) => send(args),
        None => Outcome::Usage(format!("{} takes no requests", v.name)),
    }
}

// ---- the state until the contract ----------------------------------------------------------

/// Longest line shown, and most lines of one file: a state file is small; anything else is cut.
const MAX_LINE: usize = 200;
const MAX_LINES: usize = 40;

fn cut(line: &str) -> String {
    match line.char_indices().nth(MAX_LINE) {
        Some((i, _)) => format!("{}...", &line[..i]),
        None => line.to_string(),
    }
}

/// A file of a service folder that is state, not a request, an answer or a temporary.
fn shown(name: &str) -> bool {
    !name.starts_with('.') && !name.starts_with("req.") && !name.starts_with("reply.")
}

fn folder(dir: &Path, joined: bool) -> Block {
    let Ok(rd) = fs::read_dir(dir) else { return Block::NotRunning };
    let mut names: Vec<String> = rd
        .flatten()
        .filter(|e| e.file_type().is_ok_and(|t| t.is_file()))
        .filter_map(|e| e.file_name().into_string().ok())
        .filter(|n| shown(n))
        .collect();
    names.sort();
    let mut lines = Vec::new();
    for name in names {
        // gone in between (a request taken), or not text
        let Ok(text) = fs::read_to_string(dir.join(&name)) else { continue };
        let body: Vec<String> = text.lines().filter(|l| !l.trim().is_empty()).take(MAX_LINES).map(cut).collect();
        if body.is_empty() {
            lines.push(name);
        } else if joined {
            lines.push(format!("{name} {}", body.join(" ")));
        } else {
            lines.extend(body.into_iter().map(|l| format!("{name} {l}")));
        }
    }
    Block::Running(lines)
}

fn file(path: &Path) -> Block {
    match fs::read_to_string(path) {
        Ok(text) => Block::Running(text.lines().filter(|l| !l.trim().is_empty()).take(MAX_LINES).map(cut).collect()),
        Err(e) if e.kind() == io::ErrorKind::NotFound => Block::NotRunning,
        Err(e) => Block::Unavailable(format!("state not readable: {}", e.kind())),
    }
}

fn link_block() -> Block {
    let path = link::state_path();
    let text = match fs::read_to_string(&path) {
        Ok(t) => t,
        Err(e) if e.kind() == io::ErrorKind::NotFound => return Block::NotRunning,
        Err(e) => return Block::Unavailable(format!("state not readable: {}", e.kind())),
    };
    let Some(state) = link::LinkState::parse(&text) else {
        return Block::Unavailable("state not readable by this build: another version, or out of the format".into());
    };
    // a file left by a lume-link that died
    if link::LinkState::read(&path).is_none() {
        return Block::NotRunning;
    }
    let Ok(serde_json::Value::Object(mut fields)) = serde_json::to_value(&state) else {
        return Block::Unavailable("state not shown".into());
    };
    // the game's title is for the other screens only (never logged, never off the console)
    if let Some(play) = fields.get_mut("play").and_then(serde_json::Value::as_object_mut) {
        play.remove("title");
    }
    Block::Running(
        fields
            .into_iter()
            .map(|(k, val)| match val {
                serde_json::Value::String(s) => format!("{k} {s}"),
                other => format!("{k} {other}"),
            })
            .collect(),
    )
}

// ---- the requests until the contract ------------------------------------------------------

fn words(args: &[String]) -> Vec<&str> {
    args.iter().map(String::as_str).collect()
}

/// A line written to a FIFO: no FIFO or no reader is "not running", a full one "busy".
fn fifo_outcome(r: io::Result<()>) -> Outcome {
    match r {
        Ok(()) => Outcome::Sent,
        Err(e) if matches!(e.raw_os_error(), Some(libc::ENOENT) | Some(libc::ENXIO)) => Outcome::NotRunning,
        Err(e) if e.raw_os_error() == Some(libc::EAGAIN) => Outcome::Refused("service busy, request dropped".into()),
        Err(e) if e.kind() == io::ErrorKind::InvalidInput => Outcome::Usage(e.to_string()),
        Err(e) => Outcome::Refused(e.to_string()),
    }
}

fn send_power(args: &[String]) -> Outcome {
    use power::Message;
    let game = |system: &str, core: &str, key: &str| Message::Game { system: system.into(), core: core.into(), key: key.into() };
    let msg = match words(args).as_slice() {
        ["menu"] => Message::Menu,
        ["idle"] => Message::Idle,
        ["end"] => Message::End,
        ["reload"] => Message::Reload,
        ["suspend"] => Message::Suspend,
        ["resume"] => Message::Resume,
        ["match", "on"] => Message::Match(true),
        ["match", "off"] => Message::Match(false),
        ["game", system, core] => game(system, core, ""),
        ["game", system, core, key] if power::is_game_key(key) => game(system, core, key),
        _ => return Outcome::Usage("not a power request".into()),
    };
    fifo_outcome(power::send_to(&power::fifo_path(), &msg))
}

fn send_sleep(args: &[String]) -> Outcome {
    let req = match words(args).as_slice() {
        ["suspend"] => sleep::Request::Suspend,
        ["poweroff"] => sleep::Request::Poweroff,
        _ => return Outcome::Usage("not a sleep request".into()),
    };
    match sleep::request_in(&sleep::dir(), req) {
        Ok(_) => Outcome::Sent,
        Err(e) if e.kind() == io::ErrorKind::NotFound => Outcome::NotRunning,
        Err(e) => Outcome::Refused(e.to_string()),
    }
}

/// `<req> [<key>=<value>...]`: a number, `true`, `false` or a JSON object or list is that JSON
/// value, anything else a string. The client checks the whole request.
fn send_link(args: &[String]) -> Outcome {
    let mut obj = serde_json::Map::new();
    obj.insert("v".into(), link::REQUEST_VERSION.into());
    obj.insert("req".into(), args[0].clone().into());
    for kv in &args[1..] {
        let Some((k, val)) = kv.split_once('=') else { return Outcome::Usage(format!("{kv}: not <key>=<value>")) };
        let json = if val.starts_with(['{', '[']) || val.parse::<u64>().is_ok() || val == "true" || val == "false" {
            match serde_json::from_str(val) {
                Ok(j) => j,
                Err(_) => return Outcome::Usage(format!("{k}: not JSON")),
            }
        } else {
            serde_json::Value::String(val.into())
        };
        obj.insert(k.into(), json);
    }
    let line = serde_json::Value::Object(obj).to_string();
    match link::Request::decode(line.as_bytes()) {
        Ok(req) => fifo_outcome(link::send_to(&link::cmd_path(), &req)),
        Err(e) => Outcome::Usage(e.to_string()),
    }
}

const BT_VERBS: [bluetooth::Verb; 14] = {
    use bluetooth::Verb::*;
    [Status, On, Off, Paired, Scan, PairFirst, Pair, Cancel, Connect, Disconnect, Forget, ForgetAll, Reconnect, Save]
};

fn send_bt(args: &[String]) -> Outcome {
    use bluetooth::{BtError, Kind, Request, Verb};
    let Some(&verb) = BT_VERBS.iter().find(|v| v.name() == args[0]) else { return Outcome::Usage("not a bt request".into()) };
    let mut req = Request::new(verb);
    match (verb, &args[1..]) {
        (_, []) => {}
        (Verb::PairFirst, [kind]) => req.kind = Some(Kind::parse(kind)),
        (_, [mac]) => req.mac = Some(mac.clone()),
        _ => return Outcome::Usage("too many words".into()),
    }
    let client = bluetooth::Client::default();
    let timeout = if matches!(verb, Verb::Connect | Verb::ForgetAll) { client.timeouts.slow } else { client.timeouts.quick };
    match client.call(&req, timeout) {
        Ok(bluetooth::Reply::Ok(lines)) => Outcome::Answer(lines),
        Ok(bluetooth::Reply::Fail(why)) => Outcome::Refused(why),
        Err(BtError::NoService) => Outcome::NotRunning,
        Err(BtError::Invalid(m)) => Outcome::Usage(m),
        Err(e) => Outcome::Refused(e.to_string()),
    }
}

const NET_VERBS: [wifi::Verb; 12] = {
    use wifi::Verb::*;
    [Status, On, Off, Scan, Disconnect, Forget, Saved, Import, Wps, WpsStatus, WpsCancel, ForgetAll]
};

fn send_net(args: &[String]) -> Outcome {
    use wifi::{Request, Verb, WifiError};
    let Some(&verb) = NET_VERBS.iter().find(|v| v.name() == args[0]) else { return Outcome::Usage("not a net request".into()) };
    let mut req = Request::new(verb);
    match &args[1..] {
        [] => {}
        // a network name may have spaces: the rest of the words
        rest => req.ssid = Some(rest.join(" ").into_bytes()),
    }
    let client = wifi::Client::default();
    let t = client.timeouts;
    let timeout = match verb {
        Verb::Scan => t.scan,
        Verb::Import => t.import,
        _ => t.quick,
    };
    match client.call(&req, timeout) {
        Ok(wifi::Reply::Ok(lines)) => Outcome::Answer(lines),
        Ok(wifi::Reply::Fail(why)) => Outcome::Refused(why),
        Err(WifiError::NoService) => Outcome::NotRunning,
        Err(WifiError::Invalid(m)) => Outcome::Usage(m),
        Err(e) => Outcome::Refused(e.to_string()),
    }
}

fn send_card(args: &[String]) -> Outcome {
    if words(args).as_slice() != ["trim"] {
        return Outcome::Usage("not a card request".into());
    }
    // the client makes the folder; without the service nobody would take the request
    if !cardreq::request_dir().is_dir() {
        return Outcome::NotRunning;
    }
    match cardreq::request(cardreq::Verb::Trim) {
        Ok(()) => Outcome::Sent,
        Err(e) => Outcome::Refused(e.to_string()),
    }
}

fn send_clock(args: &[String]) -> Outcome {
    let epoch = match words(args).as_slice() {
        ["set", n] => match n.parse::<u64>() {
            Ok(n) => n,
            Err(_) => return Outcome::Usage("set <epoch seconds>".into()),
        },
        _ => return Outcome::Usage("not a clock request".into()),
    };
    match clock::request_clock_set(epoch) {
        Ok(()) => Outcome::Sent,
        Err(e) if e.kind() == io::ErrorKind::NotFound => Outcome::NotRunning,
        Err(e) if e.kind() == io::ErrorKind::InvalidInput => Outcome::Usage(e.to_string()),
        Err(e) => Outcome::Refused(e.to_string()),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn every_row_is_one_service_folder() {
        let t = table();
        let mut names: Vec<&str> = t.iter().map(|v| v.name).collect();
        names.sort();
        names.dedup();
        assert_eq!(names.len(), t.len(), "one row per service");
        for v in &t {
            assert!(contract::is_key(v.name), "{}", v.name);
            assert!((v.dir)().ends_with(v.name), "{}: the folder is /run/lume/<name>", v.name);
            assert_eq!(v.requests.is_empty(), v.send.is_none() && v.contract.is_none(), "{}", v.name);
        }
    }

    #[test]
    fn requests_and_answers_are_never_shown() {
        for name in ["req.12", "reply.12", ".req.12.tmp", ".state.tmp.3"] {
            assert!(!shown(name), "{name}");
        }
        for name in ["job", "reconnect", "status", "card2-status", "load"] {
            assert!(shown(name), "{name}");
        }
        assert_eq!(cut(&"x".repeat(MAX_LINE)), "x".repeat(MAX_LINE));
        assert_eq!(cut(&"é".repeat(MAX_LINE + 1)), format!("{}...", "é".repeat(MAX_LINE)));
    }

    #[test]
    fn blocks_render_one_per_service() {
        assert_eq!(Block::Running(vec!["phase awake".into()]).render("sleep"), "sleep: running\n  phase awake\n");
        assert_eq!(Block::NotRunning.render("net"), "net: not running\n");
        assert_eq!(Block::Unavailable("unknown state version 9".into()).render("clock"), "clock: unavailable (unknown state version 9)\n");
    }
}
