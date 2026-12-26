//! `lume-link` with two and three processes on this machine (task 3.2): the center and the
//! members talk over loopback, each one with its own state file and FIFO, as on two consoles.

use std::io::{BufRead, BufReader, Write};
use std::net::{SocketAddr, TcpListener, TcpStream};
use std::path::{Path, PathBuf};
use std::process::{Child, Command, Stdio};
use std::time::{Duration, Instant};

use lume_core::link::{self, LinkState, Mode, Offer, Phase, Reason, Request};

const TITLE: &str = "Secret Title";

fn free_port() -> u16 {
    TcpListener::bind("127.0.0.1:0").unwrap().local_addr().unwrap().port()
}

fn offer(core_version: &str, game: &str, modes: &[(&str, u8)]) -> Offer {
    Offer {
        system: "gba".into(),
        core: "gpsp_lume".into(),
        core_version: core_version.into(),
        modes: modes.iter().map(|(id, max)| Mode { id: (*id).into(), max: *max }).collect(),
        game: game.into(),
        title: TITLE.into(),
        no_game: false,
        bios: String::new(),
        options: String::new(),
    }
}

fn gba() -> Offer {
    offer("1", "ABCD", &[("wireless", 4)])
}

/// The GBA modes of the image (P-150): the cable of every console's own game, then the
/// single-pak start where only the host has the game.
const GBA_CATALOG: &str = r#"{"schema":3,"systems":[],"cores":{"gpsp_lume":{"package":"p","file":"gpsp_lume_libretro.so","link":[
    {"id":"cable","max":4,"how":"netpacket","same":["core_version"]},
    {"id":"single-pak","max":4,"how":"netpacket","same":["core_version"],"content":"host","bios":["gba_bios.bin"]}]}}}"#;

/// A game that links both ways.
fn with_game() -> Offer {
    offer("1", "ABCD", &[("cable", 4), ("single-pak", 4)])
}

/// The answer of a console with no copy of the game: the invitation's code and title, only the
/// single-pak mode.
fn no_game() -> Offer {
    Offer { no_game: true, ..offer("1", "ABCD", &[("single-pak", 4)]) }
}

struct Lume {
    dir: PathBuf,
    child: Child,
}

/// Short times, so a test takes seconds.
// drop at 1.5 s: with every test of the workspace running at once a member that is only slow
// went silent for over 500 ms and was dropped (the console uses 4 s)
const FAST: [&str; 10] = ["--ping-ms", "100", "--drop-ms", "1500", "--answer-ms", "3000", "--start-ms", "4000", "--retry-ms", "100"];

impl Lume {
    fn start(test: &str, who: &str, args: &[&str]) -> Lume {
        let dir = Path::new(env!("CARGO_TARGET_TMPDIR")).join(format!("link-{test}-{who}"));
        let _ = std::fs::remove_dir_all(&dir);
        std::fs::create_dir_all(dir.join("logs")).unwrap();
        let child = Command::new(env!("CARGO_BIN_EXE_lume-link"))
            .args(args)
            .args(FAST)
            .args(["--model", who, "--build", "20261221-000000"])
            .env("LUME_RUN", &dir)
            // none unless the test writes one (Lume::catalog): every mode asks for everything
            .env("LUME_CATALOG", dir.join("catalog.json"))
            .env("LUME_ARCH", "aarch64")
            .stdin(Stdio::null())
            .stdout(Stdio::null())
            .stderr(std::fs::File::create(dir.join("stderr.log")).unwrap())
            .spawn()
            .unwrap();
        Lume { dir, child }
    }

    fn center(test: &str, port: u16, extra: &[&str]) -> Lume {
        let p = port.to_string();
        let mut a = vec!["center", "--listen", "127.0.0.1", "--port", &p, "--search-ms", "3000"];
        a.extend(extra);
        Lume::start(test, "r36s", &a)
    }

    fn member(test: &str, who: &str, port: u16, extra: &[&str]) -> Lume {
        let p = port.to_string();
        let mut a = vec!["member", "--center", "127.0.0.1", "--port", &p, "--search-ms", "3000"];
        a.extend(extra);
        Lume::start(test, who, &a)
    }

    /// The catalog of the GBA modes (read at the first answer to an invitation).
    fn catalog(&self) {
        std::fs::write(self.dir.join("catalog.json"), GBA_CATALOG).unwrap();
    }

    fn state_path(&self) -> PathBuf {
        self.dir.join("link/state")
    }

    fn state(&self) -> Option<LinkState> {
        LinkState::read(&self.state_path())
    }

    fn wait(&self, what: &str, f: impl Fn(&LinkState) -> bool) -> LinkState {
        let t = Instant::now();
        loop {
            if let Some(s) = self.state().filter(|s| f(s)) {
                return s;
            }
            assert!(t.elapsed() < Duration::from_secs(8), "{}: waited for {what}; state {:?}\n{}", self.dir.display(), self.state(), self.log());
            std::thread::sleep(Duration::from_millis(20));
        }
    }

    fn phase(&self, p: Phase) -> LinkState {
        self.wait(&format!("{p:?}"), |s| s.phase == p)
    }

    fn send(&self, r: Request) {
        let t = Instant::now();
        while link::send_to(&self.dir.join("link/cmd"), &r).is_err() {
            assert!(t.elapsed() < Duration::from_secs(5), "no FIFO in {}", self.dir.display());
            std::thread::sleep(Duration::from_millis(20));
        }
    }

    fn log(&self) -> String {
        let err = std::fs::read_to_string(self.dir.join("stderr.log")).unwrap_or_default();
        let ev = std::fs::read_to_string(self.dir.join("logs/events.pending")).unwrap_or_default();
        format!("{err}{ev}")
    }

    fn pid(&self) -> i32 {
        self.child.id() as i32
    }

    fn signal(&self, sig: i32) {
        unsafe { libc::kill(self.pid(), sig) };
    }

    /// The exit code, waiting up to `secs`.
    fn exited(&mut self, secs: u64) -> Option<i32> {
        let t = Instant::now();
        while t.elapsed() < Duration::from_secs(secs) {
            if let Some(s) = self.child.try_wait().unwrap() {
                return s.code();
            }
            std::thread::sleep(Duration::from_millis(20));
        }
        None
    }

    /// TCP sockets this process listens on (from its file descriptors and /proc/net).
    fn listening(&self) -> usize {
        let inodes: Vec<String> = std::fs::read_dir(format!("/proc/{}/fd", self.pid()))
            .unwrap()
            .filter_map(|e| std::fs::read_link(e.ok()?.path()).ok())
            .filter_map(|l| l.to_str()?.strip_prefix("socket:[")?.strip_suffix(']').map(String::from))
            .collect();
        ["/proc/net/tcp", "/proc/net/tcp6"]
            .iter()
            .flat_map(|f| std::fs::read_to_string(f).unwrap_or_default().lines().skip(1).map(String::from).collect::<Vec<_>>())
            .filter(|l| {
                let f: Vec<&str> = l.split_whitespace().collect();
                f.len() > 9 && f[3] == "0A" && inodes.contains(&f[9].to_string())
            })
            .count()
    }
}

impl Drop for Lume {
    fn drop(&mut self) {
        let _ = self.child.kill();
        let _ = self.child.wait();
        // nothing that came from another console reaches a log
        if !std::thread::panicking() {
            assert!(!self.log().contains(TITLE), "a game title in the log of {}", self.dir.display());
        }
    }
}

/// A center and one member in a session.
fn pair(test: &str, member_extra: &[&str]) -> (Lume, Lume) {
    let port = free_port();
    let c = Lume::center(test, port, &[]);
    let m = Lume::member(test, "ga36", port, member_extra);
    m.phase(Phase::Session);
    c.wait("two members", |s| s.phase == Phase::Session && s.members.len() == 2);
    (c, m)
}

#[test]
fn two_consoles_find_each_other_and_the_member_opens_no_port() {
    let (c, m) = pair("discover", &[]);
    let s = m.wait("the list", |s| s.members.len() == 2);
    assert_eq!((s.me, s.members[0].n, s.members[1].n), (2, 1, 2));
    assert_eq!(s.member(1).unwrap().console.model, "r36s");
    assert_eq!(s.member(1).unwrap().console.arch, "aarch64");
    let cs = c.state().unwrap();
    assert_eq!((cs.me, cs.session.clone()), (1, s.session.clone()));
    assert_eq!(m.listening(), 0, "the device opens no port (D4)");
    assert_eq!(c.listening(), 1, "the center listens on its link address only");
    assert!(c.log().contains("link OK member 2 joined: ga36 build 20261221-000000 aarch64"), "{}", c.log());
    assert!(m.log().contains("link OK joined the session as member 2"), "{}", m.log());
}

#[test]
fn an_invitation_accepted_becomes_a_match_and_ends() {
    let (c, m) = pair("accept", &[]);
    m.send(Request::Invite { offer: gba(), port: None });
    let s = c.wait("the invitation", |s| s.phase == Phase::Invite);
    let play = s.play.unwrap();
    assert_eq!((play.from, play.offer.title.as_str()), (2, TITLE));
    let invite = play.invite;
    assert_eq!(invite >> 24, 2, "the member number is in the invitation number");
    c.send(Request::Accept { invite, offer: gba() });
    // the center hosts: it learns the mode before its server is up
    let s = c.phase(Phase::Starting);
    let start = s.play.unwrap().start.expect("the host has the mode in starting");
    assert_eq!((start.mode.as_str(), start.players.as_slice(), start.server.port()), ("wireless", &[1u8, 2][..], 0));
    m.phase(Phase::Starting);
    c.send(Request::Ready { invite });
    m.send(Request::Ready { invite });
    c.send(Request::Serving { invite, port: 55435 });
    let s = m.phase(Phase::Match);
    let start = s.play.unwrap().start.unwrap();
    assert_eq!(start.server, "127.0.0.1:55435".parse::<SocketAddr>().unwrap(), "the member connects where it reaches the center");
    assert_eq!(start.players, [1, 2]);
    let s = c.phase(Phase::Match);
    assert_eq!(s.play.unwrap().start.unwrap().server.port(), 55435);
    // a player ends: the other is told, the session goes on
    m.send(Request::End { invite, reason: Reason::Quit });
    let s = c.wait("the end", |s| s.phase == Phase::Session && s.reason == Some(Reason::Quit));
    assert!(s.play.is_none());
    m.wait("the end here", |s| s.phase == Phase::Session && s.reason == Some(Reason::Quit));
    assert!(c.log().contains(&format!("link OK match {invite} started: wireless, members 1,2, port 55435")), "{}", c.log());
}

#[test]
fn an_invitation_refused() {
    let (c, m) = pair("refuse", &[]);
    c.send(Request::Invite { offer: gba(), port: None });
    let s = m.phase(Phase::Invite);
    let invite = s.play.unwrap().invite;
    assert_eq!(invite >> 24, 1);
    m.send(Request::Refuse { invite });
    c.wait("refused", |s| s.phase == Phase::Session && s.reason == Some(Reason::Refused));
    m.wait("refused here", |s| s.phase == Phase::Session && s.reason == Some(Reason::Refused));
}

#[test]
fn an_invitation_nobody_answers_times_out() {
    let (c, m) = pair("timeout", &[]);
    c.send(Request::Invite { offer: gba(), port: None });
    m.phase(Phase::Invite);
    let t = Instant::now();
    c.wait("timeout", |s| s.phase == Phase::Session && s.reason == Some(Reason::Timeout));
    m.wait("timeout there", |s| s.phase == Phase::Session && s.reason == Some(Reason::Timeout));
    assert!(t.elapsed() >= Duration::from_millis(1200), "the answer time is kept");
}

#[test]
fn a_console_in_a_game_gets_the_invitation_and_its_answer_counts() {
    // the user's rule of 2026-12-24: the player is asked over the open game (lume-run)
    let (c, m) = pair("busy", &[]);
    m.send(Request::Busy { on: true, auto: None });
    std::thread::sleep(Duration::from_millis(200));
    c.send(Request::Invite { offer: gba(), port: None });
    let invite = m.phase(Phase::Invite).play.unwrap().invite;
    // declined: only the message there, both sessions go on
    m.send(Request::Refuse { invite });
    c.wait("refused", |s| s.phase == Phase::Session && s.reason == Some(Reason::Refused));
    // accepted: the game closes first (busy off), which does not end the invitation
    c.send(Request::Invite { offer: gba(), port: None });
    let invite = m.wait("again", |s| s.phase == Phase::Invite && s.play.as_ref().is_some_and(|p| p.invite != invite)).play.unwrap().invite;
    m.send(Request::Busy { on: false, auto: None });
    std::thread::sleep(Duration::from_millis(200));
    m.send(Request::Accept { invite, offer: gba() });
    c.phase(Phase::Starting);
    // the same towards the center, with a game that links by itself open there
    c.send(Request::End { invite, reason: Reason::Cancelled });
    m.wait("over", |s| s.phase == Phase::Session);
    c.send(Request::Busy { on: true, auto: None });
    std::thread::sleep(Duration::from_millis(200));
    m.send(Request::Invite { offer: gba(), port: None });
    c.phase(Phase::Invite);
}

// ---- task 5.5: a game that links by itself on the direct cable ----

fn auto(on: bool) -> Request {
    Request::Busy { on, auto: on.then(gba) }
}

fn auto_starting(l: &Lume) -> LinkState {
    l.wait("an automatic start", |s| s.phase == Phase::Starting && s.play.as_ref().is_some_and(|p| p.auto))
}

#[test]
fn the_cable_goes_in_with_a_gba_game_open_on_both_and_the_match_starts_by_itself() {
    // the R36S has its game open when the cable goes in: its lume-link starts, lume-run tells it
    // at once; the GA36 joins with its own game open, and calls
    let port = free_port();
    let c = Lume::center("auto", port, &[]);
    c.send(auto(true));
    let m = Lume::member("auto", "ga36", port, &[]);
    m.send(auto(true));
    let s = auto_starting(&c);
    let play = s.play.unwrap();
    let start = play.start.expect("the center hosts in place: the mode, port 0 until it serves");
    assert_eq!((start.players.as_slice(), start.server.port()), (&[1u8, 2][..], 0));
    let invite = play.invite;
    let s = auto_starting(&m);
    assert_eq!(s.play.unwrap().invite, invite);
    // lume-run on each side: the save copied, the host serving in place
    m.send(Request::Ready { invite });
    c.send(Request::Ready { invite });
    c.send(Request::Serving { invite, port: 55435 });
    let s = m.phase(Phase::Match);
    let play = s.play.unwrap();
    assert!(play.auto);
    assert_eq!(play.start.unwrap().server, "127.0.0.1:55435".parse::<SocketAddr>().unwrap());
    assert!(c.phase(Phase::Match).play.unwrap().auto);
    assert!(m.log().contains("link OK automatic invite"), "{}", m.log());
}

#[test]
fn an_automatic_call_without_such_a_game_on_the_other_side_is_refused_quietly() {
    let (c, m) = pair("auto-refused", &[]);
    m.send(auto(true));
    m.wait("refused", |s| s.phase == Phase::Session && s.reason == Some(Reason::Busy));
    let s = c.state().unwrap();
    assert!(s.phase == Phase::Session && s.play.is_none(), "nothing for a screen on the center: {s:?}");
    assert!(c.log().contains("refused: no game here that links by itself"), "{}", c.log());
    // later the center opens its game: it calls, and the member's open game answers
    c.send(auto(true));
    let invite = auto_starting(&m).play.unwrap().invite;
    assert_eq!(invite >> 24, 1, "the center called");
    assert_eq!(auto_starting(&c).play.unwrap().invite, invite);
    // a game closing before the start ends it for both, and nothing is left open
    m.send(auto(false));
    c.wait("ended", |s| s.phase == Phase::Session && s.reason == Some(Reason::Quit));
    m.wait("ended here", |s| s.phase == Phase::Session && s.reason == Some(Reason::Quit));
}

#[test]
fn a_console_without_such_a_game_answers_an_automatic_call_with_busy_even_when_idle() {
    // the member has no game open (the launcher): an automatic call never reaches its screen
    let (c, m) = pair("auto-idle", &[]);
    c.send(auto(true));
    c.wait("refused", |s| s.phase == Phase::Session && s.reason == Some(Reason::Busy));
    let s = m.state().unwrap();
    assert!(s.phase == Phase::Session && s.play.is_none(), "{s:?}");
}

#[test]
fn both_games_opening_at_once_form_one_match() {
    // the two calls may cross: the center takes the member's, the member ignores the center's
    let (c, m) = pair("auto-cross", &[]);
    c.send(auto(true));
    m.send(auto(true));
    let invite = auto_starting(&c).play.unwrap().invite;
    let s = m.wait("the same start", |s| s.phase == Phase::Starting && s.play.as_ref().is_some_and(|p| p.invite == invite));
    assert!(s.play.unwrap().auto);
}

#[test]
fn another_core_version_or_no_common_mode_is_refused() {
    let (c, m) = pair("compat", &[]);
    c.send(Request::Invite { offer: gba(), port: None });
    let invite = m.phase(Phase::Invite).play.unwrap().invite;
    m.send(Request::Accept { invite, offer: offer("2", "ABCD", &[("wireless", 4)]) });
    c.wait("core version", |s| s.phase == Phase::Session && s.reason == Some(Reason::CoreVersion));
    m.wait("core version there", |s| s.phase == Phase::Session && s.reason == Some(Reason::CoreVersion));
    c.send(Request::Invite { offer: gba(), port: None });
    let invite = m.wait("a new invitation", |s| s.phase == Phase::Invite && s.play.as_ref().is_some_and(|p| p.invite != invite)).play.unwrap().invite;
    m.send(Request::Accept { invite, offer: offer("1", "ABCD", &[("mul_poke", 2)]) });
    c.wait("no mode", |s| s.phase == Phase::Session && s.reason == Some(Reason::NoMode));
    m.wait("no mode there", |s| s.phase == Phase::Session && s.reason == Some(Reason::NoMode));
}

#[test]
fn another_bios_or_other_options_are_told_to_both_and_the_same_machine_plays() {
    // neogeo-pocket-core 4.4: the MSX match of the image, once its pause goes
    let mut cat: serde_json::Value = serde_json::from_slice(&std::fs::read(lume_core::testdir::repo_catalog()).unwrap()).unwrap();
    cat["cores"]["bluemsx_lto_lume"]["link"][0].as_object_mut().unwrap().remove("paused");
    let (c, m) = pair("machine", &[]);
    std::fs::write(c.dir.join("catalog.json"), cat.to_string()).unwrap();
    let msx = Offer { system: "msx".into(), core: "bluemsx_lto_lume".into(), bios: "b1".into(), options: "o1".into(), ..offer("1", "cbf43926-9", &[("pads", 2)]) };
    let mut last = 0;
    let mut answer = |o: Offer| {
        c.send(Request::Invite { offer: msx.clone(), port: None });
        last = m.wait("a new invitation", |s| s.phase == Phase::Invite && s.play.as_ref().is_some_and(|p| p.invite != last)).play.unwrap().invite;
        m.send(Request::Accept { invite: last, offer: o });
    };
    for (o, reason) in [
        (Offer { bios: "b2".into(), ..msx.clone() }, Reason::Bios),
        (Offer { options: "o2".into(), ..msx.clone() }, Reason::Options),
        (Offer { game: "cbf43926-8".into(), ..msx.clone() }, Reason::NoMode),
    ] {
        answer(o);
        for l in [&c, &m] {
            l.wait("the reason", |s| s.phase == Phase::Session && s.reason == Some(reason));
        }
    }
    answer(msx.clone());
    c.phase(Phase::Starting);
    m.phase(Phase::Starting);
}

#[test]
fn three_consoles_and_a_mode_for_two() {
    let port = free_port();
    let c = Lume::center("three", port, &[]);
    let m2 = Lume::member("three", "ga36", port, &[]);
    m2.phase(Phase::Session);
    let m3 = Lume::member("three", "ga36b", port, &[]);
    m3.phase(Phase::Session);
    for l in [&c, &m2, &m3] {
        let s = l.wait("three members", |s| s.members.len() == 3);
        assert_eq!(s.members.iter().map(|m| m.n).collect::<Vec<_>>(), [1, 2, 3]);
    }
    assert_eq!(m3.state().unwrap().me, 3);
    c.send(Request::Invite { offer: offer("1", "ABCD", &[("mul_poke", 2)]), port: None });
    let invite = m2.phase(Phase::Invite).play.unwrap().invite;
    m3.phase(Phase::Invite);
    // the same game: without a catalog, a mode asks for everything to be equal
    m2.send(Request::Accept { invite, offer: offer("1", "ABCD", &[("mul_poke", 2)]) });
    let _ = c.phase(Phase::Starting);
    // the third one is out: the mode is for two
    m3.wait("full", |s| s.phase == Phase::Session && s.reason == Some(Reason::Full));
    // a second invitation while one is going on: busy
    m3.send(Request::Invite { offer: gba(), port: None });
    m3.wait("busy", |s| s.phase == Phase::Session && s.reason == Some(Reason::Busy));
    c.send(Request::Ready { invite });
    m2.send(Request::Ready { invite });
    c.send(Request::Serving { invite, port: 55435 });
    let s = m2.phase(Phase::Match);
    assert_eq!(s.play.unwrap().start.unwrap().players, [1, 2]);
    assert_eq!(m3.state().unwrap().phase, Phase::Session, "the third one is not in the match");
    // the player that is not the center goes away: the match ends for the center, the session
    // goes on with the third console
    drop(m2);
    let s = c.wait("link lost", |s| s.phase == Phase::Session && s.reason == Some(Reason::LinkLost));
    assert_eq!(s.members.iter().map(|m| m.n).collect::<Vec<_>>(), [1, 3]);
    m3.wait("two members", |s| s.members.len() == 2);
}

#[test]
fn a_console_already_playing_calls_the_other() {
    // task 5.3: the member plays and serves the match; the center joins it
    let (c, m) = pair("calling", &[]);
    m.send(Request::Invite { offer: gba(), port: Some(55435) });
    let invite = c.phase(Phase::Invite).play.unwrap().invite;
    c.send(Request::Accept { invite, offer: gba() });
    let s = c.phase(Phase::Starting);
    assert!(s.play.unwrap().start.is_none(), "the center does not host this one");
    m.phase(Phase::Starting);
    c.send(Request::Ready { invite });
    let s = c.phase(Phase::Match);
    let start = s.play.unwrap().start.unwrap();
    assert_eq!((start.players.as_slice(), start.server), (&[2u8, 1][..], "127.0.0.1:55435".parse().unwrap()));
    let s = m.phase(Phase::Match);
    assert_eq!(s.play.unwrap().start.unwrap().players[0], 2, "the caller hosts");
}

#[test]
fn a_silent_member_is_dropped_and_the_match_ends() {
    let (c, m) = pair("silent", &[]);
    c.send(Request::Invite { offer: gba(), port: None });
    let invite = m.phase(Phase::Invite).play.unwrap().invite;
    m.send(Request::Accept { invite, offer: gba() });
    c.phase(Phase::Starting);
    m.send(Request::Ready { invite });
    c.send(Request::Ready { invite });
    c.send(Request::Serving { invite, port: 55435 });
    m.phase(Phase::Match);
    c.phase(Phase::Match);
    // frozen, as a console that hangs: no end of connection, only silence
    m.signal(libc::SIGSTOP);
    let t = Instant::now();
    c.wait("link lost", |s| s.reason == Some(Reason::LinkLost) && s.phase == Phase::Search);
    assert!(t.elapsed() < Duration::from_secs(5), "the warning comes in 5 s");
    m.signal(libc::SIGCONT);
    assert!(c.log().contains("member 2 left: no answer in 1500 ms"), "{}", c.log());
}

#[test]
fn the_center_lost_during_a_match_leaves_the_game_alone() {
    let (mut c, m) = pair("lost", &[]);
    c.send(Request::Invite { offer: gba(), port: None });
    let invite = m.phase(Phase::Invite).play.unwrap().invite;
    m.send(Request::Accept { invite, offer: gba() });
    c.phase(Phase::Starting);
    m.send(Request::Ready { invite });
    c.send(Request::Ready { invite });
    c.send(Request::Serving { invite, port: 55435 });
    m.phase(Phase::Match);
    c.signal(libc::SIGKILL);
    let _ = c.exited(5);
    let s = m.phase(Phase::Lost);
    assert_eq!(s.reason, Some(Reason::LinkLost));
    // the game closed: it looks for the center again, and stops when there is none
    m.send(Request::End { invite, reason: Reason::Quit });
    m.phase(Phase::Search);
}

#[test]
fn a_member_without_a_center_stops_and_leaves_nothing() {
    let port = free_port();
    let mut m = Lume::member("nocenter", "ga36", port, &["--search-ms", "1500"]);
    m.phase(Phase::Search);
    assert_eq!(m.listening(), 0);
    assert_eq!(m.exited(5), Some(0), "{}", m.log());
    assert!(!m.state_path().exists() && !m.dir.join("link/cmd").exists());
    assert!(m.log().contains(&format!("link FAIL search: no center at 127.0.0.1:{port} in 2 s; stopping")), "{}", m.log());
}

#[test]
fn the_member_finds_a_center_that_comes_later() {
    let port = free_port();
    let m = Lume::member("later", "ga36", port, &[]);
    std::thread::sleep(Duration::from_millis(500));
    let _c = Lume::center("later", port, &[]);
    m.phase(Phase::Session);
}

#[test]
fn a_stopped_center_removes_its_files() {
    let port = free_port();
    let mut c = Lume::center("stop", port, &[]);
    c.phase(Phase::Search);
    assert!(c.dir.join("link/cmd").exists());
    c.signal(libc::SIGTERM);
    assert_eq!(c.exited(5), Some(0));
    assert!(!c.state_path().exists() && !c.dir.join("link/cmd").exists());
    assert!(c.log().contains("link OK stopped"));
}

// ---- P-150: a console without the game joins the single-pak start ----

#[test]
fn the_center_without_the_game_joins_the_members_single_pak_start_and_the_member_hosts() {
    let (c, m) = pair("singlepak-member", &[]);
    c.catalog();
    m.catalog();
    // the member invites from the launcher (no port): it has the game, the center has none
    m.send(Request::Invite { offer: with_game(), port: None });
    let invite = c.phase(Phase::Invite).play.unwrap().invite;
    c.send(Request::Accept { invite, offer: no_game() });
    // the center does not host: who has the game does
    let s = c.phase(Phase::Starting);
    assert!(s.play.unwrap().start.is_none(), "the center does not host a single-pak start it has no game for");
    // the member learns it hosts: the mode, the players, port 0 until its server is up
    let s = m.wait("the host's start", |s| s.phase == Phase::Starting && s.play.as_ref().is_some_and(|p| p.start.is_some()));
    let start = s.play.unwrap().start.unwrap();
    assert_eq!((start.mode.as_str(), start.players.as_slice(), start.server.port()), ("single-pak", &[2u8, 1][..], 0));
    assert_eq!(start.server.ip().to_string(), "127.0.0.1", "the address the center reaches it at");
    c.send(Request::Ready { invite });
    m.send(Request::Ready { invite });
    m.send(Request::Serving { invite, port: 55435 });
    let s = c.phase(Phase::Match);
    let start = s.play.unwrap().start.unwrap();
    assert_eq!((start.players.as_slice(), start.server), (&[2u8, 1][..], "127.0.0.1:55435".parse().unwrap()));
    let s = m.phase(Phase::Match);
    assert_eq!(s.play.unwrap().start.unwrap().players[0], 2, "the console with the game hosts");
    assert!(c.log().contains(&format!("link OK match {invite} started: single-pak, members 2,1, port 55435")), "{}", c.log());
    assert!(m.log().contains(&format!("link OK invite {invite}: this console hosts the single-pak match for members 2,1")), "{}", m.log());
}

#[test]
fn a_member_without_the_game_joins_the_centers_single_pak_start() {
    let (c, m) = pair("singlepak-center", &[]);
    c.catalog();
    c.send(Request::Invite { offer: with_game(), port: None });
    let invite = m.phase(Phase::Invite).play.unwrap().invite;
    m.send(Request::Accept { invite, offer: no_game() });
    let s = c.phase(Phase::Starting);
    let start = s.play.unwrap().start.expect("the center has the game and hosts");
    assert_eq!((start.mode.as_str(), start.players.as_slice()), ("single-pak", &[1u8, 2][..]));
    c.send(Request::Ready { invite });
    m.send(Request::Ready { invite });
    c.send(Request::Serving { invite, port: 55435 });
    let s = m.phase(Phase::Match);
    assert_eq!(s.play.unwrap().start.unwrap().mode, "single-pak");
    // a console with the game takes the cable, as before
    m.send(Request::End { invite, reason: Reason::Quit });
    c.wait("the end", |s| s.phase == Phase::Session && s.reason == Some(Reason::Quit));
    c.send(Request::Invite { offer: with_game(), port: None });
    let invite = m.wait("a new invitation", |s| s.phase == Phase::Invite && s.play.as_ref().is_some_and(|p| p.invite != invite)).play.unwrap().invite;
    m.send(Request::Accept { invite, offer: with_game() });
    let s = c.phase(Phase::Starting);
    assert_eq!(s.play.unwrap().start.unwrap().mode, "cable");
}

#[test]
fn without_the_catalog_a_console_without_the_game_has_no_mode() {
    // a mode the center cannot read asks for every console to have the game
    let (c, m) = pair("singlepak-nocat", &[]);
    c.send(Request::Invite { offer: with_game(), port: None });
    let invite = m.phase(Phase::Invite).play.unwrap().invite;
    m.send(Request::Accept { invite, offer: no_game() });
    c.wait("no mode", |s| s.phase == Phase::Session && s.reason == Some(Reason::NoMode));
    m.wait("no mode there", |s| s.phase == Phase::Session && s.reason == Some(Reason::NoMode));
}

#[test]
fn three_consoles_one_game_in_the_single_pak_start() {
    // the center has the game; one member has none, the other has its own copy: all three in
    // the single-pak start, the center hosts
    let port = free_port();
    let c = Lume::center("singlepak-three", port, &[]);
    c.catalog();
    let m2 = Lume::member("singlepak-three", "ga36", port, &[]);
    m2.phase(Phase::Session);
    let m3 = Lume::member("singlepak-three", "ga36b", port, &[]);
    m3.phase(Phase::Session);
    c.wait("three members", |s| s.members.len() == 3);
    c.send(Request::Invite { offer: with_game(), port: None });
    let invite = m2.phase(Phase::Invite).play.unwrap().invite;
    m3.phase(Phase::Invite);
    m2.send(Request::Accept { invite, offer: no_game() });
    m3.send(Request::Accept { invite, offer: with_game() });
    let s = c.phase(Phase::Starting);
    let start = s.play.unwrap().start.unwrap();
    // the host first; the others in the order their answers arrived
    let mut rest = start.players[1..].to_vec();
    rest.sort_unstable();
    assert_eq!((start.mode.as_str(), start.players[0], rest.as_slice()), ("single-pak", 1u8, &[2u8, 3][..]));
    for l in [&c, &m2, &m3] {
        l.send(Request::Ready { invite });
    }
    c.send(Request::Serving { invite, port: 55435 });
    for l in [&m2, &m3] {
        // every console gets the order the center decided, whatever it is
        let s = l.phase(Phase::Match);
        assert_eq!(s.play.unwrap().start.unwrap().players, start.players);
    }
}

/// CPU time of a process, in clock ticks (utime + stime of /proc/<pid>/stat).
fn cpu_ticks(pid: i32) -> u64 {
    let stat = std::fs::read_to_string(format!("/proc/{pid}/stat")).unwrap();
    let f: Vec<&str> = stat.rsplit_once(')').unwrap().1.split_whitespace().collect();
    f[11].parse::<u64>().unwrap() + f[12].parse::<u64>().unwrap()
}

#[test]
fn an_idle_center_sleeps() {
    // waiting for a console, nothing runs: no loop, only blocking waits
    let port = free_port();
    let c = Lume::center("idle", port, &["--search-ms", "60000"]);
    c.phase(Phase::Search);
    let before = cpu_ticks(c.pid());
    std::thread::sleep(Duration::from_secs(2));
    assert_eq!(cpu_ticks(c.pid()) - before, 0, "an idle center used CPU");
}

#[test]
fn a_center_alone_stops_after_its_search() {
    let port = free_port();
    let mut c = Lume::center("alone", port, &["--search-ms", "500"]);
    assert_eq!(c.exited(5), Some(0));
    assert!(c.log().contains("link FAIL search: no console joined"), "{}", c.log());
}

#[test]
fn a_center_without_a_search_limit_waits_until_it_is_stopped() {
    // the center of a USB cable (5.7): usb-gadget stops it when the cable interface goes
    let port = free_port();
    let mut c = Lume::center("nolimit", port, &["--search-ms", "0"]);
    c.phase(Phase::Search);
    // longer than the helper's own 3 s search, which the 0 replaces
    assert_eq!(c.exited(4), None, "{}", c.log());
    // a member that comes late still joins
    let _m = Lume::member("nolimit", "ga36", port, &[]);
    c.phase(Phase::Session);
    c.signal(libc::SIGTERM);
    assert_eq!(c.exited(5), Some(0));
    assert!(!c.log().contains("search: no console joined"), "{}", c.log());
}

/// A console of a later version: its hello, then whatever the other one says.
fn hello_v2(s: &mut TcpStream) {
    s.write_all(b"{\"v\":2,\"from\":0,\"type\":\"hello\",\"name\":\"Lume R36S\",\"model\":\"r36s\",\"build\":\"20270101-000000\",\"caps\":[1]}\n").unwrap();
}

#[test]
fn another_protocol_version_forms_no_session_on_the_center() {
    let port = free_port();
    let c = Lume::center("version-c", port, &[]);
    c.phase(Phase::Search);
    let mut s = TcpStream::connect(("127.0.0.1", port)).unwrap();
    hello_v2(&mut s);
    // the center says who it is, and closes
    let mut line = String::new();
    BufReader::new(s.try_clone().unwrap()).read_line(&mut line).unwrap();
    assert!(line.starts_with("{\"v\":1,\"from\":1,\"type\":\"hello\""), "{line}");
    let st = c.phase(Phase::Version);
    let other = st.other.unwrap();
    assert_eq!((other.v, other.console.unwrap().build.as_str()), (2, "20270101-000000"));
    assert!(!other_is_older(other.v), "the other console is newer: this one is to update");
    assert!(c.log().contains("link FAIL version: a console (r36s build 20270101-000000) speaks protocol 2, this one 1"), "{}", c.log());
}

fn other_is_older(v: u32) -> bool {
    link::Other { v, console: None }.is_older()
}

#[test]
fn another_protocol_version_forms_no_session_on_the_member() {
    let l = TcpListener::bind("127.0.0.1:0").unwrap();
    let port = l.local_addr().unwrap().port();
    let m = Lume::member("version-m", "ga36", port, &[]);
    let (mut s, _) = l.accept().unwrap();
    let mut line = String::new();
    BufReader::new(s.try_clone().unwrap()).read_line(&mut line).unwrap();
    assert!(line.contains("\"type\":\"hello\"") && line.contains("\"arch\":\"aarch64\""), "{line}");
    hello_v2(&mut s);
    let st = m.phase(Phase::Version);
    assert_eq!(st.other.unwrap().console.unwrap().model, "r36s");
    // it stays to show which console to update, and does not try again
    drop(s);
    std::thread::sleep(Duration::from_millis(400));
    assert_eq!(m.state().unwrap().phase, Phase::Version);
}

#[test]
fn a_pc_on_the_cable_is_not_a_console() {
    // something that answers TCP but not the protocol: no session, the member keeps looking
    let l = TcpListener::bind("127.0.0.1:0").unwrap();
    let port = l.local_addr().unwrap().port();
    let m = Lume::member("pc", "ga36", port, &[]);
    let (mut s, _) = l.accept().unwrap();
    s.write_all(b"SSH-2.0-OpenSSH_9.9\r\n").unwrap();
    std::thread::sleep(Duration::from_millis(300));
    // the state file may come late on a loaded machine
    let until = std::time::Instant::now() + Duration::from_secs(3);
    while m.state().is_none() && std::time::Instant::now() < until {
        std::thread::sleep(Duration::from_millis(20));
    }
    assert_eq!(m.state().unwrap().phase, Phase::Search);
}

#[test]
fn a_host_without_power_only_says_so_until_it_is_stopped() {
    let dir = Path::new(env!("CARGO_TARGET_TMPDIR")).join("link-nopower");
    let _ = std::fs::remove_dir_all(&dir);
    std::fs::create_dir_all(dir.join("logs")).unwrap();
    let start = |args: &[&str]| {
        Command::new(env!("CARGO_BIN_EXE_lume-link"))
            .args(args)
            .env("LUME_RUN", &dir)
            .stdin(Stdio::null())
            .stdout(Stdio::null())
            .stderr(Stdio::null())
            .spawn()
            .unwrap()
    };
    assert_eq!(start(&["no-power", "--listen", "127.0.0.1"]).wait().unwrap().code(), Some(2));
    let mut child = start(&["no-power", "--model", "ga36"]);
    let state = dir.join("link/state");
    let t = Instant::now();
    while LinkState::read(&state).map(|s| s.phase) != Some(Phase::NoPower) {
        assert!(t.elapsed() < Duration::from_secs(5), "no state");
        std::thread::sleep(Duration::from_millis(20));
    }
    assert!(!dir.join("link/cmd").exists(), "it takes no request");
    unsafe { libc::kill(child.id() as i32, libc::SIGTERM) };
    assert_eq!(child.wait().unwrap().code(), Some(0));
    assert!(!state.exists());
}
