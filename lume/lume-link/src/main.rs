//! `lume-link`: the session between Lume consoles on the link cable (openspec lume-link D2, D3,
//! D4, D11; contract in docs/LUME-LINK.md, "Contrato do lume-link").
//!
//! It runs only while a link exists: `lume-usb` starts it when the network of the cable comes
//! up and stops it (SIGTERM) when it goes down. Nothing on the boot path.
//!
//! - `lume-link center --listen <ip>...`: the USB host. Listens on the link addresses only and
//!   numbers the consoles that come.
//! - `lume-link member --center <ip>`: the USB device. Opens no port: it looks for the center
//!   for `--search-ms` (30 s) and stops if nobody answers.
//! - `lume-link no-power`: this console is the host of the cable and the cable has no 5 V (a GA36
//!   with an adapter and no powered hub). No session: only the `no_power` phase in the state,
//!   for the launcher's sheet, until SIGTERM.
//!
//! State in `$LUME_RUN/link/state` (default `/run/lume/link/state`), requests in the FIFO
//! `$LUME_RUN/link/cmd`, both removed at the end. Log lines on stderr and events of the `link`
//! category in the events log, in English, never a game title nor a console name.

mod compat;
mod io;
mod node;

use std::net::{IpAddr, SocketAddr};
use std::path::Path;
use std::sync::mpsc::{self, RecvTimeoutError};
use std::time::{Duration, Instant};

use lume_core::link::{self, Body, Console, Message, NO_MEMBER, PORT};
use node::{Config, Node, Role, Timing};

const USAGE: &str = "usage: lume-link center --listen <ip> [--listen <ip>]... [options]
       lume-link member --center <ip> [options]
       lume-link no-power [--model <id>]
options: --port <n> (55430)  --model <id>  --name <text>  --build <id>  --group <name> (game)
         --search-ms <n> (member 30000, center 60000; 0: no limit)  --retry-ms <n> (1000)
         --answer-ms <n> (300000)  --start-ms <n> (30000)  --ping-ms <n> (1000)  --drop-ms <n> (4000)
environment: LUME_RUN (/run/lume), LUME_CATALOG, LUME_ARCH";

struct Opts {
    role: Role,
    listen: Vec<IpAddr>,
    center: Option<IpAddr>,
    port: u16,
    model: String,
    name: Option<String>,
    build: Option<String>,
    group: String,
    timing: Timing,
}

fn ms(v: &str) -> Result<Duration, String> {
    v.parse::<u64>().map(Duration::from_millis).map_err(|_| format!("not a number of milliseconds: {v}"))
}

fn parse(args: &[String]) -> Result<Opts, String> {
    let role = match args.first().map(String::as_str) {
        Some("center") => Role::Center,
        Some("member") => Role::Member,
        _ => return Err("center or member first".into()),
    };
    let search = if role == Role::Center { 60_000 } else { 30_000 };
    let mut o = Opts {
        role,
        listen: Vec::new(),
        center: None,
        port: PORT,
        model: "unknown".into(),
        name: None,
        build: None,
        group: "game".into(),
        timing: Timing {
            search: Duration::from_millis(search),
            retry: Duration::from_secs(1),
            // time to look for a game in a long list (the user, 2026-12-24); the one who
            // invited can cancel at any moment
            answer: Duration::from_secs(300),
            start: Duration::from_secs(30),
            ping: Duration::from_secs(1),
            drop: Duration::from_secs(4),
        },
    };
    let mut it = args[1..].iter();
    while let Some(k) = it.next() {
        let v = it.next().ok_or_else(|| format!("{k} needs a value"))?;
        let ip = || v.parse::<IpAddr>().map_err(|_| format!("not an address: {v}"));
        match k.as_str() {
            "--listen" => o.listen.push(ip()?),
            "--center" => o.center = Some(ip()?),
            "--port" => o.port = v.parse().ok().filter(|p| *p >= 1024).ok_or_else(|| format!("not a port from 1024: {v}"))?,
            "--model" => o.model = v.clone(),
            "--name" => o.name = Some(v.clone()),
            "--build" => o.build = Some(v.clone()),
            "--group" => o.group = v.clone(),
            "--search-ms" => o.timing.search = ms(v)?,
            "--retry-ms" => o.timing.retry = ms(v)?,
            "--answer-ms" => o.timing.answer = ms(v)?,
            "--start-ms" => o.timing.start = ms(v)?,
            "--ping-ms" => o.timing.ping = ms(v)?,
            "--drop-ms" => o.timing.drop = ms(v)?,
            _ => return Err(format!("unknown option {k}")),
        }
    }
    match role {
        Role::Center if o.listen.is_empty() => Err("a center needs --listen".into()),
        Role::Center if o.center.is_some() => Err("--center is for a member".into()),
        Role::Member if o.center.is_none() => Err("a member needs --center".into()),
        // D4: the device opens no port
        Role::Member if !o.listen.is_empty() => Err("a member listens on nothing".into()),
        _ if o.timing.ping >= o.timing.drop => Err("--ping-ms must be below --drop-ms".into()),
        _ => Ok(o),
    }
}

/// The build id in `/boot/VERSION` (`build: <id>`).
fn build_id() -> String {
    std::fs::read_to_string("/boot/VERSION")
        .ok()
        .and_then(|t| t.lines().find_map(|l| l.strip_prefix("build:").map(|b| b.trim().to_string())))
        .filter(|b| !b.is_empty())
        .unwrap_or_else(|| "unknown".into())
}

fn main() {
    std::process::exit(run());
}

/// The `no_power` phase in the state file until a signal: no port, no request, no session.
fn no_power(args: &[String]) -> i32 {
    match args {
        [] => {}
        [k, _] if k == "--model" => {}
        _ => {
            eprintln!("lume-link: no-power takes only --model\n{USAGE}");
            return 2;
        }
    }
    let (tx, rx) = mpsc::channel();
    io::signals(tx);
    let state = link::state_path();
    if let Some(dir) = state.parent() {
        let _ = std::fs::create_dir_all(dir);
    }
    if let Err(e) = link::LinkState::new(link::Phase::NoPower).write(&state) {
        eprintln!("lume-link: state not written: {e}");
        return 1;
    }
    let what = "no power: this console is the host of the cable and the cable has no 5 V";
    eprintln!("lume-link: {what}");
    lume_core::events::append("link", false, what);
    let _ = rx.recv();
    let _ = std::fs::remove_file(&state);
    lume_core::events::append("link", true, "stopped");
    0
}

fn run() -> i32 {
    let args: Vec<String> = std::env::args().skip(1).collect();
    if args.first().map(String::as_str) == Some("no-power") {
        return no_power(&args[1..]);
    }
    let o = match parse(&args) {
        Ok(o) => o,
        Err(e) => {
            eprintln!("lume-link: {e}\n{USAGE}");
            return 2;
        }
    };
    let me = Console {
        name: o.name.clone().unwrap_or_else(|| format!("Lume {}", o.model.to_uppercase())),
        model: o.model.clone(),
        build: o.build.clone().unwrap_or_else(build_id),
        arch: lume_core::paths::arch(),
    };
    if Message::new(NO_MEMBER, Body::Hello(me.clone())).encode().is_err() {
        eprintln!("lume-link: the name, model, build or arch of this console is out of the format");
        return 2;
    }
    let (state, cmd) = (link::state_path(), link::cmd_path());
    let (tx, rx) = mpsc::channel();
    // first, before any other thread
    io::signals(tx.clone());
    if let Some(dir) = state.parent() {
        let _ = std::fs::create_dir_all(dir);
    }
    let fail = |msg: String| {
        eprintln!("lume-link: {msg}");
        lume_core::events::append("link", false, &msg);
        1
    };
    for ip in &o.listen {
        let addr = SocketAddr::new(*ip, o.port);
        if let Err(e) = io::listen(addr, tx.clone()) {
            return fail(format!("cannot listen on {addr}: {e}"));
        }
    }
    if let Err(e) = io::fifo(&cmd, &o.group, tx.clone()) {
        return fail(format!("cannot make the request FIFO {}: {e}", cmd.display()));
    }
    let center = o.center.map(|ip| SocketAddr::new(ip, o.port));
    let started = match o.role {
        Role::Center => format!("center: listening on {} port {} ({} build {} {})", o.listen.iter().map(IpAddr::to_string).collect::<Vec<_>>().join(","), o.port, me.model, me.build, me.arch),
        Role::Member => format!("member: looking for the center at {} for {} s ({} build {} {})", center.map(|a| a.to_string()).unwrap_or_default(), o.timing.search.as_secs(), me.model, me.build, me.arch),
    };
    eprintln!("lume-link: {started}");
    lume_core::events::append("link", true, &started);
    let cfg = Config { role: o.role, center, me, timing: o.timing, state, catalog: lume_core::paths::catalog() };
    let mut node = Node::new(cfg, tx);
    loop {
        node.tick();
        if node.done {
            break;
        }
        node.publish();
        let event = match node.next_deadline() {
            Some(d) => match rx.recv_timeout(d.saturating_duration_since(Instant::now())) {
                Ok(e) => Some(e),
                Err(RecvTimeoutError::Timeout) => None,
                Err(RecvTimeoutError::Disconnected) => break,
            },
            None => match rx.recv() {
                Ok(e) => Some(e),
                Err(_) => break,
            },
        };
        if let Some(e) = event {
            node.handle(e);
        }
        if node.done {
            break;
        }
    }
    node.finish();
    let _ = std::fs::remove_file(Path::new(&cmd));
    0
}

#[cfg(test)]
mod tests {
    use super::*;

    fn args(s: &str) -> Vec<String> {
        s.split_whitespace().map(String::from).collect()
    }

    #[test]
    fn a_member_listens_on_nothing() {
        assert!(parse(&args("member --center 10.55.8.214")).is_ok());
        assert!(parse(&args("member --center 10.55.8.214 --listen 10.55.8.213")).is_err());
        assert!(parse(&args("member")).is_err());
        assert!(parse(&args("center")).is_err(), "a center listens only where it is told");
        let o = parse(&args("center --listen 10.55.8.214 --listen 10.55.237.18 --port 56000")).unwrap();
        assert_eq!((o.listen.len(), o.port), (2, 56000));
        assert_eq!(o.timing.search, Duration::from_secs(60));
        assert_eq!(o.timing.answer, Duration::from_secs(300));
        assert_eq!(parse(&args("member --center 10.55.8.214")).unwrap().timing.search, Duration::from_secs(30));
    }

    #[test]
    fn bad_options_are_refused() {
        for a in ["", "both", "center --listen nowhere", "center --listen 10.0.0.1 --port 80", "center --listen 10.0.0.1 --ping-ms 5000", "member --center 10.0.0.1 --x 1", "member --center"] {
            assert!(parse(&args(a)).is_err(), "{a}");
        }
    }
}
