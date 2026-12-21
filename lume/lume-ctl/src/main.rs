//! lume-ctl: the state, the events and the requests of every Lume service on the console, in
//! one command (openspec lume-integration D4, docs/SERVICOS.md "lume-ctl").
//!
//! ```text
//! lume-ctl status [<service>...]     one block per service: its state, or "not running"
//! lume-ctl watch [<service>...]      the blocks, then every change and new event as it comes
//! lume-ctl list                      the services and the requests each one takes
//! lume-ctl <service>                 the block of one service and its requests
//! lume-ctl <service> <request...>    sends the request and says where its outcome shows
//! ```
//!
//! Nothing stays running: each call reads the files of `/run/lume` through the clients of
//! `lume-core` and ends (`watch` ends with Ctrl-C). Nothing starts it at boot. Exit codes: 0
//! done, 1 refused or busy, 2 not a command or a request of that service, 3 service not running.
//! The output is English, never a game name.

mod views;
mod watch;

use std::io::Write;

use views::{Block, Outcome, States, View};

const USAGE: &str = "usage: lume-ctl status [<service>...]
       lume-ctl watch [<service>...]
       lume-ctl list
       lume-ctl <service> [<request> [<argument>...]]
";

const EXIT_REFUSED: i32 = 1;
const EXIT_USAGE: i32 = 2;
const EXIT_NOT_RUNNING: i32 = 3;

fn main() {
    let args: Vec<String> = std::env::args().skip(1).collect();
    std::process::exit(run(&args));
}

fn run(args: &[String]) -> i32 {
    let table = views::table();
    match args.first().map(String::as_str) {
        None => {
            eprint!("{USAGE}");
            eprintln!("services: {}", names(&table));
            EXIT_USAGE
        }
        Some("help" | "-h" | "--help") => {
            print!("{USAGE}");
            list(&table);
            0
        }
        Some("list") => {
            list(&table);
            0
        }
        Some("status") => match pick(&table, &args[1..]) {
            Ok(chosen) => {
                status(&table, &chosen);
                0
            }
            Err(code) => code,
        },
        Some("watch") => match pick(&table, &args[1..]) {
            Ok(chosen) => watch(&table, &chosen),
            Err(code) => code,
        },
        Some(name) => match table.iter().position(|v| v.name == name) {
            Some(i) if args.len() == 1 => {
                status(&table, &[i]);
                println!("requests: {}", if table[i].requests.is_empty() { "none" } else { table[i].requests });
                0
            }
            Some(i) => request(&table[i], &args[1..]),
            None => unknown(&table, name),
        },
    }
}

fn names(table: &[View]) -> String {
    table.iter().map(|v| v.name).collect::<Vec<_>>().join(" ")
}

fn unknown(table: &[View], name: &str) -> i32 {
    eprintln!("lume-ctl: unknown service or command `{name}` (services: {})", names(table));
    eprint!("{USAGE}");
    EXIT_USAGE
}

/// The views named, every one when none is.
fn pick(table: &[View], wanted: &[String]) -> Result<Vec<usize>, i32> {
    if wanted.is_empty() {
        return Ok((0..table.len()).collect());
    }
    wanted.iter().map(|w| table.iter().position(|v| v.name == w).ok_or_else(|| unknown(table, w))).collect()
}

fn list(table: &[View]) {
    let mut out = String::new();
    for v in table {
        out.push_str(&format!("{:<9} {}\n", v.name, v.about));
        out.push_str(&format!("{:<9} requests: {}\n", "", if v.requests.is_empty() { "none" } else { v.requests }));
    }
    print!("{out}");
}

fn status(table: &[View], chosen: &[usize]) {
    let mut states = States::default();
    let mut out = String::new();
    for &i in chosen {
        out.push_str(&states.block(&table[i]).render(table[i].name));
    }
    print!("{out}");
}

fn request(v: &View, args: &[String]) -> i32 {
    match views::request(v, args) {
        Outcome::Sent => {
            println!("{}: request sent; its outcome shows in `lume-ctl status {0}`, `lume-ctl watch {0}` and the events log", v.name);
            0
        }
        Outcome::Answer(lines) => {
            println!("{}: ok", v.name);
            for l in lines {
                println!("  {l}");
            }
            0
        }
        Outcome::NotRunning => {
            eprintln!("{}: service not running", v.name);
            EXIT_NOT_RUNNING
        }
        Outcome::Refused(why) => {
            eprintln!("{}: refused: {why}", v.name);
            EXIT_REFUSED
        }
        Outcome::Usage(why) => {
            eprintln!("{}: {why}", v.name);
            eprintln!("requests: {}", if v.requests.is_empty() { "none" } else { v.requests });
            EXIT_USAGE
        }
    }
}

/// The time of a change, `HH:MM:SS`.
fn clock() -> String {
    lume_core::time::iso_now().get(11..).unwrap_or_default().to_string()
}

fn watch(table: &[View], chosen: &[usize]) -> i32 {
    let followed: Vec<_> = chosen
        .iter()
        .map(|&i| {
            let (dir, file) = views::watched(&table[i]);
            (i, dir, file)
        })
        .collect();
    let mut w = match watch::Watcher::new(&followed, Some(lume_core::events::pending_path())) {
        Ok(w) => w,
        Err(e) => {
            eprintln!("lume-ctl: cannot watch: {e}");
            return EXIT_REFUSED;
        }
    };
    let mut states = States::default();
    let mut stdout = std::io::stdout().lock();
    let mut out = String::new();
    for &i in chosen {
        out.push_str(&states.block(&table[i]).render(table[i].name));
    }
    let list: Vec<&str> = chosen.iter().map(|&i| table[i].name).collect();
    out.push_str(&format!("watching: {} and the events (Ctrl-C ends)\n", list.join(" ")));
    if stdout.write_all(out.as_bytes()).and_then(|_| stdout.flush()).is_err() {
        return 0;
    }
    loop {
        let changes = match w.next(-1) {
            Ok(c) => c,
            Err(e) => {
                eprintln!("lume-ctl: watch: {e}");
                return EXIT_REFUSED;
            }
        };
        let mut out = String::new();
        for c in changes {
            match c {
                watch::Change::Event(line) => out.push_str(&format!("event {line}\n")),
                watch::Change::View(i) => {
                    let block: Block = states.block(&table[i]);
                    out.push_str(&format!("[{}] {}", clock(), block.render(table[i].name)));
                }
            }
        }
        // the reader went away (Ctrl-C on the PC side of ssh): done
        if !out.is_empty() && stdout.write_all(out.as_bytes()).and_then(|_| stdout.flush()).is_err() {
            return 0;
        }
    }
}
