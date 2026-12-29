//! Writer of the request FIFO of `lume-power`, `/run/lume/power/cmd` (openspec game-governor,
//! D1/D2; the `cmd` of the channel contract since lume-integration 3.2, docs/SERVICOS.md
//! sections 1 and 19; until then the FIFO was `/run/lume/power` itself).
//!
//! Protocol: one message per line, `menu`, `idle`, `game <system> <core> [<key>]` (a game of card
//! 2: `game <system> <core> [overclock=off] [performance=on|off]`), `end`,
//! `reload`, `suspend` or `resume` (the last two from `lume-sleep`), `match on|off` (lume-run,
//! a multiplayer match in the running game: lume-link 5.7), `loading on|off` (lume-ui and
//! lume-run, while a loading screen is up: fast-boot D12). `<key>` is [`game_key`] of the ROM (D18): a per-game profile without the name.
//! The writer opens the FIFO with `O_NONBLOCK` and never creates it: without the service (no
//! reader, no FIFO, full pipe) the message is dropped and the caller goes on. A game or the
//! launcher never waits for the power service. English only, and never a game name or path.
//! Every line is a request of the contract (`verb [args]`, [`crate::contract::check_request`]).

use std::path::PathBuf;

/// One scenario change.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Message {
    Menu,
    Idle,
    /// `key` is [`game_key`] of the ROM; empty = no per-game profile (3-word line).
    Game { system: String, core: String, key: String },
    /// A game of card 2 (openspec second-card D19), with the choices kept on that card
    /// ([`Message::card2_game`]) after the core: `overclock=off`, `performance=on|off`. No key: the
    /// lines of card 1 are of the game of the same name there. There is no `overclock=on`, on
    /// purpose: a card brought from another console never raises a clock, it only gives one up.
    Card2Game { system: String, core: String, overclock_off: bool, performance: Option<bool> },
    End,
    /// Read the profile files again and reapply the profile of the current scenario.
    Reload,
    /// The console is about to suspend (device-fixes D11, sent by `lume-sleep`): the lowest
    /// profile until [`Message::Resume`].
    Suspend,
    /// The console woke up: back to the exact scenario of before the suspend.
    Resume,
    /// A multiplayer match began (true) or ended (false) in the running game (lume-link 5.7):
    /// the performance mode for the match, switched at once, the user's setting after it.
    Match(bool),
    /// A loading screen came up (true) or left (false): the top clock meanwhile (fast-boot D12).
    /// The launcher's [`Message::Menu`] ends it too, and the service's own time limit.
    Loading(bool),
}

impl Message {
    /// The wire line, with the final newline. Whitespace inside `system` and `core` becomes `_`
    /// (an empty value becomes `-`), so a message is always exactly one line of 1 to 5 words
    /// (the key is only sent when it is a valid one).
    pub fn line(&self) -> String {
        fn word(s: &str) -> String {
            let w: String = s.chars().map(|c| if c.is_whitespace() || c.is_control() { '_' } else { c }).collect();
            if w.is_empty() { "-".to_string() } else { w }
        }
        match self {
            Message::Menu => "menu\n".to_string(),
            Message::Idle => "idle\n".to_string(),
            Message::Game { system, core, key } if is_game_key(key) => {
                format!("game {} {} {}\n", word(system), word(core), key)
            }
            Message::Game { system, core, .. } => format!("game {} {}\n", word(system), word(core)),
            Message::Card2Game { system, core, overclock_off, performance } => format!(
                "game {} {}{}{}\n",
                word(system),
                word(core),
                if *overclock_off { " overclock=off" } else { "" },
                match performance {
                    Some(true) => " performance=on",
                    Some(false) => " performance=off",
                    None => "",
                }
            ),
            Message::End => "end\n".to_string(),
            Message::Reload => "reload\n".to_string(),
            Message::Suspend => "suspend\n".to_string(),
            Message::Resume => "resume\n".to_string(),
            Message::Match(true) => "match on\n".to_string(),
            Message::Match(false) => "match off\n".to_string(),
            Message::Loading(true) => "loading on\n".to_string(),
            Message::Loading(false) => "loading off\n".to_string(),
        }
    }

    /// The message of one request line (with or without its end), as the service takes it:
    /// [`Message::line`] read back. None for anything the service would not act on as asked (an
    /// unknown verb, a `game` without its core, a fourth word that is not a game key), so a
    /// client that checks with it never sends a line that means something else.
    pub fn parse(line: &str) -> Option<Message> {
        let (verb, args) = crate::contract::parse_request(line)?;
        let words: Vec<&str> = if args.is_empty() { Vec::new() } else { args.split(' ').collect() };
        Some(match (verb, words.as_slice()) {
            ("menu", []) => Message::Menu,
            ("idle", []) => Message::Idle,
            ("end", []) => Message::End,
            ("reload", []) => Message::Reload,
            ("suspend", []) => Message::Suspend,
            ("resume", []) => Message::Resume,
            ("match", ["on"]) => Message::Match(true),
            ("match", ["off"]) => Message::Match(false),
            ("loading", ["on"]) => Message::Loading(true),
            ("loading", ["off"]) => Message::Loading(false),
            ("game", [system, core]) if !system.is_empty() && !core.is_empty() => {
                Message::Game { system: system.to_string(), core: core.to_string(), key: String::new() }
            }
            ("game", [system, core, key]) if !system.is_empty() && !core.is_empty() && is_game_key(key) => {
                Message::Game { system: system.to_string(), core: core.to_string(), key: key.to_string() }
            }
            ("game", [system, core, choices @ ..]) if !system.is_empty() && !core.is_empty() => {
                let (overclock_off, rest) = match choices {
                    ["overclock=off", rest @ ..] => (true, rest),
                    rest => (false, rest),
                };
                let performance = match rest {
                    [] => None,
                    ["performance=on"] => Some(true),
                    ["performance=off"] => Some(false),
                    _ => return None,
                };
                Message::Card2Game { system: system.to_string(), core: core.to_string(), overclock_off, performance }
            }
            _ => return None,
        })
    }

    /// The message of a game of card 2, with its choices read from `conf`, the `power.conf` of
    /// that card (`system/lume/power.conf`, the lines of [`crate::powerconf`]). Anyone may have
    /// written that file: only the two lines of this game count, and only their exact words. Every
    /// other line of it (another console's profiles, limits, battery) is never used here.
    pub fn card2_game(conf: &std::path::Path, system: &str, core: &str, path: &str) -> Message {
        let key = game_key_of(system, path);
        let small = std::fs::metadata(conf).is_ok_and(|m| m.is_file() && m.len() <= CARD2_CONF_MAX);
        let conf = if small { crate::powerconf::PowerConf::load(conf).unwrap_or_default() } else { Default::default() };
        Message::Card2Game {
            system: system.into(),
            core: core.into(),
            overclock_off: conf.game_overclock(&key) == Some(false),
            performance: conf.game_performance(&key),
        }
    }
}

/// The largest `power.conf` of card 2 that is read (two short lines a game; the rest is no file of
/// the launcher's).
const CARD2_CONF_MAX: u64 = 1 << 20;

/// The roms root that per-game keys are relative to (`ROMS/roms/`).
pub const ROMS_ROOT: &str = "/storage/roms/";

/// Key of one game for a per-game power profile (openspec game-governor D18): FNV-1a 64 of the
/// ROM path relative to `ROMS/roms/` (the whole path when it is elsewhere), as 16 lowercase hex
/// digits. Stable across boots and builds, and it never carries the game's name.
pub fn game_key(rom_path: &str) -> String {
    let rel = rom_path.strip_prefix(ROMS_ROOT).unwrap_or(rom_path);
    let mut h: u64 = 0xcbf2_9ce4_8422_2325;
    for b in rel.as_bytes() {
        h ^= u64::from(*b);
        h = h.wrapping_mul(0x0000_0100_0000_01b3);
    }
    format!("{h:016x}")
}

/// [`game_key`] of a game as the launcher knows it: its system and its gamelist path, which is
/// either relative to the system folder (`./x.zip`, `x.zip`) or absolute. Both forms give the
/// key of `<system>/<file>` under `ROMS/roms/`, so the launcher, `lume-run` and the settings
/// screen agree on it.
pub fn game_key_of(system: &str, path: &str) -> String {
    if path.starts_with('/') {
        game_key(path)
    } else {
        game_key(&format!("{system}/{}", path.trim_start_matches("./")))
    }
}

/// `true` for exactly 16 lowercase hex digits (the shell side checks the same).
pub fn is_game_key(s: &str) -> bool {
    s.len() == 16 && s.bytes().all(|b| b.is_ascii_digit() || (b'a'..=b'f').contains(&b))
}

/// Path of the FIFO: `$LUME_RUN/power/cmd` (default `/run/lume/power/cmd`).
pub fn fifo_path() -> PathBuf {
    crate::paths::POWER_CMD.path()
}

/// Writes the message to `path` without blocking. Errors mean "not delivered" (no FIFO, no
/// reader, full pipe); they are returned only so tests can tell.
pub fn send_to(path: &std::path::Path, msg: &Message) -> std::io::Result<()> {
    crate::fifo::send_line(path, &msg.line())
}

/// Tells the power service the scenario changed; every failure is ignored.
pub fn notify(msg: &Message) {
    let _ = send_to(&fifo_path(), msg);
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::ffi::CString;
    use std::io::Read;
    use std::os::unix::ffi::OsStrExt;
    use std::os::unix::fs::OpenOptionsExt;
    use std::path::Path;
    use std::time::{Duration, Instant};

    fn mkfifo(p: &Path) {
        let c = CString::new(p.as_os_str().as_bytes()).unwrap();
        assert_eq!(unsafe { libc::mkfifo(c.as_ptr(), 0o660) }, 0);
    }

    fn tmpdir(name: &str) -> crate::testdir::TestDir {
        crate::testdir::TestDir::create(&format!("lume-power-test-{name}"))
    }

    #[test]
    fn lines_follow_the_protocol() {
        assert_eq!(Message::Menu.line(), "menu\n");
        assert_eq!(Message::Idle.line(), "idle\n");
        assert_eq!(Message::End.line(), "end\n");
        assert_eq!(Message::Reload.line(), "reload\n");
        assert_eq!(Message::Suspend.line(), "suspend\n");
        assert_eq!(Message::Resume.line(), "resume\n");
        assert_eq!(Message::Match(true).line(), "match on\n");
        assert_eq!(Message::Match(false).line(), "match off\n");
        assert_eq!(
            Message::Game { system: "snes".into(), core: "snes9x2005_plus".into(), key: String::new() }.line(),
            "game snes snes9x2005_plus\n"
        );
        let key = game_key("/storage/roms/snes/x.sfc");
        assert_eq!(
            Message::Game { system: "snes".into(), core: "snes9x2005_plus".into(), key: key.clone() }.line(),
            format!("game snes snes9x2005_plus {key}\n")
        );
    }

    /// The contract side of the `cmd` (docs/SERVICOS.md 19.4): every line is one request of the
    /// format, and the service's reading of it gives the same message back.
    #[test]
    fn every_line_is_a_contract_request_and_reads_back() {
        let key = game_key("/storage/roms/snes/x.sfc");
        let all = [
            Message::Menu,
            Message::Idle,
            Message::End,
            Message::Reload,
            Message::Suspend,
            Message::Resume,
            Message::Match(true),
            Message::Match(false),
            Message::Loading(true),
            Message::Loading(false),
            Message::Game { system: "snes".into(), core: "snes9x".into(), key: String::new() },
            Message::Game { system: "snes".into(), core: "snes9x".into(), key },
            Message::Card2Game { system: "snes".into(), core: "snes9x".into(), overclock_off: true, performance: None },
            Message::Card2Game { system: "snes".into(), core: "snes9x".into(), overclock_off: false, performance: Some(true) },
            Message::Card2Game { system: "snes".into(), core: "snes9x".into(), overclock_off: true, performance: Some(false) },
        ];
        for m in all {
            let line = m.line();
            assert!(crate::contract::check_request(line.trim_end_matches('\n')).is_ok(), "{line:?}");
            assert_eq!(Message::parse(&line), Some(m.clone()), "{line:?}");
        }
        // what the service would not take as asked is refused before the FIFO
        for bad in ["", "bogus", "menu now", "match", "match maybe", "loading", "loading maybe", "game snes", "game snes snes9x not-a-key", "game a b c d", "Menu", "menu ", "end\r",
                    "game a b overclock=on", "game a b performance=on overclock=off", "game a b overclock=off overclock=off", "game a b performance=max", "game a b 0123456789abcdef overclock=off"] {
            assert_eq!(Message::parse(bad), None, "{bad:?}");
        }
        assert!(fifo_path().ends_with("power/cmd"));
    }

    /// second-card D19: what a card of anyone may say about its games.
    #[test]
    fn a_game_of_card_2_sends_only_its_own_two_choices() {
        let d = tmpdir("card2");
        let conf = d.join("power.conf");
        let key = game_key_of("snes", "Game X.sfc");
        let line = |text: &str| {
            std::fs::write(&conf, text).unwrap();
            Message::card2_game(&conf, "snes", "snes9x", "./Game X.sfc").line()
        };
        assert_eq!(Message::card2_game(&d.join("none"), "snes", "snes9x", "Game X.sfc").line(), "game snes snes9x\n");
        assert_eq!(line(&format!("overclock_game {key} off\nperformance_game {key} on\n")), "game snes snes9x overclock=off performance=on\n");
        // it asks for no overclock, and nothing else of the file goes out
        assert_eq!(line(&format!("overclock_game {key} on\n")), "game snes snes9x\n");
        let rest = format!("overclock on\nperformance on\noverclock_system snes on\nperformance_system snes on\nprofile game max=9999999\ngame {key} heavy\nclass snes heavy\n");
        assert_eq!(line(&rest), "game snes snes9x\n");
        for bad in ["overclock_game KEY off;reboot\n", "performance_game KEY $(id)\n", "performance_game KEY on off\n", "\u{0}\u{1}\n"] {
            assert_eq!(line(&bad.replace("KEY", &key)), "game snes snes9x\n", "{bad:?}");
        }
        assert_eq!(line(&format!("performance_game {key} on\n{}", "#".repeat(CARD2_CONF_MAX as usize))), "game snes snes9x\n", "too large");
    }

    #[test]
    fn game_line_is_always_three_or_four_words() {
        let m = Message::Game { system: "a b\n".into(), core: String::new(), key: "not a key".into() };
        assert_eq!(m.line(), "game a_b_ -\n");
    }

    #[test]
    fn game_key_is_stable_relative_and_nameless() {
        // FNV-1a 64 reference values
        assert_eq!(game_key(""), "cbf29ce484222325");
        assert_eq!(game_key("a"), "af63dc4c8601ec8c");
        // relative to ROMS/roms/: the same game gives the same key from either form
        assert_eq!(game_key("/storage/roms/gba/Some Game.gba"), game_key("gba/Some Game.gba"));
        assert_ne!(game_key("gba/a.gba"), game_key("gba/b.gba"));
        let k = game_key("/storage/roms/gba/Some Game.gba");
        assert!(is_game_key(&k) && !k.contains("Some"));
        assert!(!is_game_key("0123456789ABCDEF") && !is_game_key("0123") && is_game_key("0123456789abcdef"));
        // the launcher's gamelist forms give the same key as the full path
        let full = game_key("/storage/roms/cps1/x.zip");
        assert_eq!(game_key_of("cps1", "./x.zip"), full);
        assert_eq!(game_key_of("cps1", "x.zip"), full);
        assert_eq!(game_key_of("cps1", "/storage/roms/cps1/x.zip"), full);
    }

    #[test]
    fn fifo_without_reader_neither_blocks_nor_fails_the_caller() {
        let d = tmpdir("noreader");
        let p = d.join("power");
        mkfifo(&p);
        let t = Instant::now();
        assert!(send_to(&p, &Message::Menu).is_err()); // ENXIO: reported, not blocked
        assert!(t.elapsed() < Duration::from_secs(1));
        // notify() through the environment-less default path must not panic either
        notify(&Message::End);
        let _ = std::fs::remove_dir_all(&d);
    }

    #[test]
    fn missing_fifo_is_ignored_and_not_created() {
        let d = tmpdir("missing");
        let p = d.join("power");
        assert!(send_to(&p, &Message::Idle).is_err());
        assert!(!p.exists());
        let _ = std::fs::remove_dir_all(&d);
    }

    #[test]
    fn message_reaches_a_reader() {
        let d = tmpdir("reader");
        let p = d.join("power");
        mkfifo(&p);
        let mut r = std::fs::OpenOptions::new().read(true).custom_flags(libc::O_NONBLOCK).open(&p).unwrap();
        send_to(&p, &Message::Game { system: "nes".into(), core: "fceumm".into(), key: String::new() }).unwrap();
        send_to(&p, &Message::End).unwrap();
        let mut s = String::new();
        r.read_to_string(&mut s).ok();
        assert_eq!(s, "game nes fceumm\nend\n");
        let _ = std::fs::remove_dir_all(&d);
    }

    #[test]
    fn full_pipe_does_not_block() {
        let d = tmpdir("full");
        let p = d.join("power");
        mkfifo(&p);
        let _r = std::fs::OpenOptions::new().read(true).custom_flags(libc::O_NONBLOCK).open(&p).unwrap();
        let t = Instant::now();
        for _ in 0..100_000 {
            if send_to(&p, &Message::Idle).is_err() {
                break;
            }
        }
        assert!(t.elapsed() < Duration::from_secs(5));
        let _ = std::fs::remove_dir_all(&d);
    }
}
