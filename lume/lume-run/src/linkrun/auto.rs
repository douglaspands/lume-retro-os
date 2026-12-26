//! The automatic link of the direct cable (tasks 5.5, 5.7, 5.8, 8.3): the offer of a game that
//! links by itself, how it starts its match in the running game, the state of `lume-link`
//! followed every second ([`AutoLink`], [`Watch`]), the flag `usb-gadget` probes the cable by
//! ([`AutoFlag`]) and the performance mode of a match ([`MatchPower`]).

use std::path::Path;

use lume_core::catalog::{Catalog, LinkMode, LinkRole};
use lume_core::link::{LinkState, Phase, Reason, Request};
use lume_core::linkfit::Dirs;

#[cfg(doc)]
use super::{ask_host, Join};

// ---- task 5.5: the automatic link of the direct cable ----

// The flag of a game open that links by itself, in lume-run's runtime folder (in RAM), is
// lume_core::signals::AUTO_FLAG: the game's pid and an end of line. `usb-gadget` on the R36S
// probes the cable for another console only while it exists and that process lives
// (docs/LUME-LINK.md, "Ligação automática").

/// The ways of linking a running game can take without the launcher: RetroArch's netplay over
/// packets (`netpacket`, 5.5) and, since 8.3, the core's own cable set in the running game
/// (`core_options` of a core that reads the cable file, `link-cable`). A `netpacket` mode with
/// RetroArch settings of its own (MSX, neogeo-pocket-core 4.4) needs the game opened for the match.
pub fn links_by_itself(m: &LinkMode) -> bool {
    m.in_running_game() || m.how == "core_options"
}

/// The offer of a game that links by itself: a core with a `netpacket` mode (GBA on `gpsp`) or a
/// `core_options` mode (GB and GBC on `gambatte`, 8.3) for the system (the catalog decides). None
/// for every other game. (The ROM's code and the core's version live in `lume_core::linkmatch`
/// since task 5.2: the launcher makes offers too.)
pub fn auto_offer(catalog: &Catalog, system: &str, core: &str, rom: &Path, dirs: &Dirs, title: &str) -> Option<lume_core::link::Offer> {
    // what the format refuses is never sent (an odd system or core id)
    lume_core::linkmatch::offer_of(catalog, system, core, rom, dirs, title, links_by_itself)
}

/// How a game that links by itself starts its automatic match in the running game.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum AutoWay {
    /// RetroArch hosts ([`ask_host`]) or joins ([`Join`]) in the running game (`netpacket`, 5.5,
    /// 5.8), with the standby netplay settings from the start
    Netplay,
    /// the core's own cable, set in the running game through the cable file (`core_options`,
    /// gambatte patch 0002, 8.3): the center is its server on `port`, the member its client
    Cable { port: u16 },
}

/// The way of the first mode of the core for the system that links by itself (the same mode
/// [`auto_offer`] offers first). None for every other core.
pub fn auto_way(catalog: &Catalog, system: &str, core: &str) -> Option<AutoWay> {
    let m = catalog.link_modes(system, core).into_iter().find(|m| links_by_itself(m))?;
    Some(if m.how == "netpacket" { AutoWay::Netplay } else { AutoWay::Cable { port: cable_port(m) } })
}

// ---- task 8.3: the GB and GBC cable set in the running game ----

// The file lume-run writes in its runtime folder (`$XDG_RUNTIME_DIR/lume`) when an automatic
// match of a `core_options` core begins, CABLE_FILE of lume_core::signals: one line,
// `server <ip> <port>` on the center (its link address) or `client <ip> <port>` on the member
// (the center's server). The core (gambatte patch 0002) reads it while its game uses the serial
// port and brings that cable up without closing the game; removing it takes the cable away.

/// The port of the cable when the mode does not name one: the one `link_match.py` and the proxy
/// use for the gambatte cable.
pub const CABLE_PORT: u16 = 56400;

/// The port of a `core_options` mode: the value of its center's core option that ends in
/// `_port` (`gambatte_gb_link_network_port`), else [`CABLE_PORT`].
pub fn cable_port(mode: &LinkMode) -> u16 {
    mode.core_options
        .get(LinkRole::Center.as_str())
        .and_then(|o| o.iter().find(|(k, _)| k.ends_with("_port")).and_then(|(_, v)| v.parse().ok()))
        .filter(|p| *p >= 1024)
        .unwrap_or(CABLE_PORT)
}

// the cable file written whole (a rename: the core never reads half a line) and taken away
// (true when there was one)
pub use lume_core::signals::{remove_cable, write_cable};

/// The `serving` of the console that hosts a match the launcher opened (task 5.2): the launcher
/// opens the host's game in the `starting` phase, with the server of the match at port 0; once the
/// game runs, lume-run says where it serves, and `lume-link` starts the match. None for any other
/// state (a member, a server already up, the match begun).
pub fn serve_request(st: &LinkState, m: &lume_core::linkmatch::MatchInput) -> Option<Request> {
    if m.role != LinkRole::Center || st.phase != Phase::Starting {
        return None;
    }
    let p = st.play.as_ref()?;
    let start = p.start.as_ref()?;
    (start.server.port() == 0 && start.players.first() == Some(&st.me) && start.mode == m.mode).then_some(Request::Serving { invite: p.invite, port: m.port() })
}

/// How long `serving` waits for the server of the match to listen: a core loads in up to ~10 s
/// from a cold card, and `lume-link` gives the start up after 30 s.
pub const SERVE_WAIT: std::time::Duration = std::time::Duration::from_secs(20);

/// A server listens on `port` here: TCP (RetroArch, the cable of the GB core) or UDP (the LÖVE
/// games), IPv4 or IPv6.
pub fn port_listens(port: u16) -> bool {
    [("tcp", "0A"), ("tcp6", "0A"), ("udp", "07"), ("udp6", "07")]
        .iter()
        .any(|(f, state)| std::fs::read_to_string(format!("/proc/net/{f}")).is_ok_and(|t| has_listener(&t, port, state)))
}

/// A `/proc/net/{tcp,udp}` table has a socket of `port` in `state` (0A listening, 07 the only
/// state of an unconnected UDP one).
fn has_listener(table: &str, port: u16, state: &str) -> bool {
    let end = format!(":{port:04X}");
    table.lines().skip(1).any(|l| {
        let mut f = l.split_whitespace().skip(1);
        f.next().is_some_and(|local| local.ends_with(&end)) && f.nth(1) == Some(state)
    })
}

/// What the state of `lume-link` asks of a game that links by itself.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum AutoStep {
    /// tell this `lume-link` (a new one: the cable came) that the game is open and links
    Tell,
    /// an automatic match forms: copy the save, say `ready`; the host also hosts in place and
    /// says `serving`. `server`: the host's address on the link (lume-link's start with port
    /// 0), where a cable of the core listens (8.3)
    Prepare { invite: u32, host: bool, server: Option<std::net::IpAddr> },
    /// the match began here, the host: the notice
    Linked { other: String },
    /// the match began and this console connects to the other: join in the running game
    /// ([`Join`], task 5.8), else save a state, close and reopen the game as a member
    Join { invite: u32, server: std::net::SocketAddr, mode: String, other: String },
    /// the match of the host ended (the other left, the cable went)
    Ended(LinkEvent),
}

/// Follows `lume-link` for a game that links by itself, every second; each step comes once.
#[derive(Debug, Default)]
pub struct AutoLink {
    /// the `lume-link` already told
    told: Option<u32>,
    prepared: Option<u32>,
    begun: Option<u32>,
    /// RetroArch hosts already (the toggle would turn it off)
    pub hosting: Option<std::net::IpAddr>,
    /// the host's watch of its match
    watch: Option<Watch>,
}

impl AutoLink {
    /// A game opened as a member of the match `invite` (the reopen): that match is joined.
    pub fn joined(invite: Option<u32>) -> AutoLink {
        AutoLink { prepared: invite, begun: invite, ..AutoLink::default() }
    }

    pub fn observe(&mut self, st: Option<&LinkState>) -> Vec<AutoStep> {
        let mut out = Vec::new();
        if let Some(w) = self.watch.as_mut() {
            if let Some(ev) = w.observe(st) {
                self.watch = None;
                out.push(AutoStep::Ended(ev));
            }
        }
        let Some(s) = st else {
            self.told = None;
            return out;
        };
        if self.told != Some(s.pid) {
            self.told = Some(s.pid);
            out.push(AutoStep::Tell);
        }
        let Some(p) = s.play.as_ref().filter(|p| p.auto) else { return out };
        let host = |start: &lume_core::link::Start| start.players.first() == Some(&s.me);
        let other = s.other_model(None).unwrap_or_default();
        match s.phase {
            Phase::Starting if self.prepared != Some(p.invite) => {
                self.prepared = Some(p.invite);
                let host = p.start.as_ref().is_some_and(host);
                let server = p.start.as_ref().map(|s| s.server.ip()).filter(|ip| host && !ip.is_unspecified());
                out.push(AutoStep::Prepare { invite: p.invite, host, server });
            }
            Phase::Match if self.begun != Some(p.invite) => {
                let Some(start) = p.start.as_ref() else { return out };
                self.begun = Some(p.invite);
                if host(start) {
                    let mut w = Watch::default();
                    w.observe(st);
                    self.watch = Some(w);
                    out.push(AutoStep::Linked { other });
                } else {
                    out.push(AutoStep::Join { invite: p.invite, server: start.server, mode: start.mode.clone(), other });
                }
            }
            _ => {}
        }
        out
    }

    /// The member joined in the running game (task 5.8): it follows the match as the host does,
    /// with the notice of its end and the end sent to `lume-link` when the game closes.
    pub fn joined_here(&mut self, st: Option<&LinkState>) {
        let mut w = Watch::default();
        w.observe(st);
        self.watch = Some(w);
    }

    /// This console is in an automatic match that goes on, hosting it or joined in the running
    /// game (its end goes to `lume-link`).
    pub fn hosting_a_match(&self) -> bool {
        self.watch.is_some()
    }
}

/// The `link=` value of the reopened game: a member of the match at the center's server.
pub fn member_link(server: std::net::SocketAddr, mode: &str) -> String {
    format!("member {server} {mode}")
}

/// The argv of the reopened game: RetroArch's entry slot (`-e`) on `slot`, which loads the state
/// just saved there, before the content (the last argument).
pub fn with_entry_slot(argv: &[String], slot: u32) -> Vec<String> {
    let mut v = argv.to_vec();
    if let Some(i) = v.iter().position(|a| a == "-e").filter(|i| i + 1 < v.len()) {
        v[i + 1] = slot.to_string();
    } else {
        let at = v.len().saturating_sub(1).max(1);
        v.splice(at..at, ["-e".to_string(), slot.to_string()]);
    }
    v
}

/// What the state of `lume-link` says during the match.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum LinkEvent {
    /// the cable or the other console went away (the model of the other console)
    Lost(String),
    /// the other console ended the game
    Ended(String),
}

/// Follows the state file during one game; tells each end once.
#[derive(Debug, Default)]
pub struct Watch {
    other: String,
    told: bool,
}

impl Watch {
    /// The state of the moment (None: no `lume-link`, which ends with the link).
    pub fn observe(&mut self, st: Option<&LinkState>) -> Option<LinkEvent> {
        if self.told {
            return None;
        }
        if let Some(m) = st.and_then(|s| s.other_model(None)) {
            self.other = m;
        }
        let ev = match st {
            None => LinkEvent::Lost(self.other.clone()),
            Some(s) => match (s.phase, s.reason) {
                // the match goes on, or has not begun on the other side yet
                (Phase::Match | Phase::Starting | Phase::Invite, _) => return None,
                (Phase::Session, Some(Reason::Quit | Reason::Sleep)) => LinkEvent::Ended(self.other.clone()),
                _ => LinkEvent::Lost(self.other.clone()),
            },
        };
        self.told = true;
        Some(ev)
    }
}

// ---- task 5.7: the rules of the first cable test ----

// The file a core writes while the game waits for a link (the gpsp patch of lume-link 5.7) is
// lume_core::signals::WANT_FLAG: the core's pid and an end of line, in lume-run's runtime folder
// (`$XDG_RUNTIME_DIR/lume`), written when the game switches the serial port to multiplayer mode
// and removed when it leaves it or the core unloads. An older core never writes it: its game is
// never probed for.

/// How long `AUTO_FLAG` stays after the core took `WANT_FLAG` away: a game that leaves the
/// multiplayer mode for a moment (between two screens of its link menu) keeps the probes going.
pub const WANT_GRACE: std::time::Duration = std::time::Duration::from_secs(10);

/// The core says the game waits for a link: `WANT_FLAG` holds the pid of a living process (a
/// file a crashed core left does not count).
pub fn link_wanted(runtime: &Path) -> bool {
    lume_core::signals::link_wanted(runtime)
}

/// `AUTO_FLAG` of a game that links by itself (5.7): there only while the game waits for a
/// link (its core's `WANT_FLAG`, [`WANT_GRACE`] after it goes) or an automatic match this
/// console hosts goes on (taking the flag away then would end the link under the match).
#[derive(Debug)]
pub struct AutoFlag {
    on: bool,
    last_want: Option<std::time::Instant>,
    grace: std::time::Duration,
}

impl AutoFlag {
    /// `grace`: [`WANT_GRACE`] (the tests make it short)
    pub fn new(grace: std::time::Duration) -> AutoFlag {
        AutoFlag { on: false, last_want: None, grace }
    }

    /// Some(true): write the flag (again, when it is not `there`); Some(false): remove it; None:
    /// nothing to do.
    pub fn step(&mut self, wanted: bool, in_match: bool, there: bool, now: std::time::Instant) -> Option<bool> {
        if wanted || in_match {
            self.last_want = Some(now);
        }
        let want = self.last_want.is_some_and(|t| now.saturating_duration_since(t) < self.grace);
        if want && (!self.on || !there) {
            self.on = true;
            return Some(true);
        }
        if !want && self.on {
            self.on = false;
            self.last_want = None;
            return Some(false);
        }
        None
    }
}

/// This console is in a multiplayer match now: a game the launch file opened as a match whose
/// end has not been seen (any mode), or an automatic match it hosts.
pub fn in_match(launched: Option<&Watch>, auto: Option<&AutoLink>) -> bool {
    launched.is_some_and(|w| !w.told) || auto.is_some_and(AutoLink::hosting_a_match)
}

/// The performance mode of a match (5.7, the user's rule of 2026-12-21): `match on` to the power
/// service when a match begins in the running game, `match off` when it ends there. Each change
/// once. The `end` of the game clears it in the service too.
#[derive(Debug, Default)]
pub struct MatchPower {
    on: bool,
}

impl MatchPower {
    pub fn step(&mut self, in_match: bool) -> Option<bool> {
        (self.on != in_match).then(|| {
            self.on = in_match;
            in_match
        })
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::linkrun::testutil::{auto_state, catalog, state, tmp};
    use lume_core::linkmatch::MatchInput;
    use lume_core::signals::{cable_line, CABLE_FILE, WANT_FLAG};

    fn at(info: &Path) -> Dirs {
        Dirs { info: info.into(), bios: info.join("bios"), config: info.join("retroarch") }
    }

    #[test]
    fn the_two_new_cables_link_by_themselves_and_the_msx_match_does_not() {
        // neogeo-pocket-core 4.4: as the GBA, once the pause goes
        let d = tmp("new-cables");
        let mut cat = catalog();
        let offer = |cat: &Catalog, system: &str, core: &str| auto_offer(cat, system, core, &d.join("a.x"), &at(&d), "A");
        let cables = [("ngp", "mednafen_ngp_lto_lume"), ("ngpc", "mednafen_ngp_lto_lume"), ("wonderswan", "mednafen_wswan_lume")];
        for (system, core) in cables {
            assert!(offer(&cat, system, core).is_none() && auto_way(&cat, system, core).is_none(), "{system} is paused");
        }
        lume_core::testdir::unpause(&mut cat);
        for (system, core) in cables {
            let o = offer(&cat, system, core).unwrap();
            assert_eq!(o.modes, [lume_core::link::Mode { id: "cable".into(), max: 2 }], "{system}");
            assert!(o.bios.is_empty() && o.options.is_empty());
            assert_eq!(auto_way(&cat, system, core), Some(AutoWay::Netplay), "{system}");
        }
        for system in ["msx", "colecovision"] {
            assert!(offer(&cat, system, "bluemsx_lto_lume").is_none() && auto_way(&cat, system, "bluemsx_lto_lume").is_none(), "{system}");
        }
        // the N64, a netpacket mode with no setting of its own, stays as it was
        assert_eq!(auto_way(&cat, "n64", "parallel_n64_lume"), Some(AutoWay::Netplay));
    }

    // ---- 5.5 ----

    #[test]
    fn the_center_prepares_hosts_in_place_and_tells_the_end() {
        let mut a = AutoLink::default();
        // no lume-link: nothing; a new one: told once
        assert!(a.observe(None).is_empty());
        let session = LinkState { play: None, ..auto_state(Phase::Session, 1, None) };
        assert_eq!(a.observe(Some(&session)), [AutoStep::Tell]);
        assert!(a.observe(Some(&session)).is_empty());
        // the match forms: the center has the mode and port 0, it hosts
        let starting = auto_state(Phase::Starting, 1, Some((&[1, 2], "10.55.0.202:0")));
        let link_ip = Some("10.55.0.202".parse().unwrap());
        assert_eq!(a.observe(Some(&starting)), [AutoStep::Prepare { invite: 33554433, host: true, server: link_ip }]);
        assert!(a.observe(Some(&starting)).is_empty(), "once");
        let m = auto_state(Phase::Match, 1, Some((&[1, 2], "10.55.0.202:55435")));
        assert_eq!(a.observe(Some(&m)), [AutoStep::Linked { other: "GA36".into() }]);
        assert!(a.hosting_a_match());
        assert!(a.observe(Some(&m)).is_empty());
        // the cable goes: lume-link stops, the notice once, and a new lume-link is told again
        assert_eq!(a.observe(None), [AutoStep::Ended(LinkEvent::Lost("GA36".into()))]);
        assert!(!a.hosting_a_match());
        assert_eq!(a.observe(Some(&session)), [AutoStep::Tell]);
        // a play that is not automatic is the launcher's business
        let mut plain = auto_state(Phase::Starting, 1, Some((&[1, 2], "10.55.0.202:0")));
        plain.play.as_mut().unwrap().auto = false;
        plain.pid = 41;
        assert_eq!(AutoLink::default().observe(Some(&plain)), [AutoStep::Tell]);
    }

    #[test]
    fn the_member_prepares_then_reopens_as_a_member_of_the_match() {
        let mut a = AutoLink::default();
        let starting = auto_state(Phase::Starting, 2, None);
        assert_eq!(a.observe(Some(&starting)), [AutoStep::Tell, AutoStep::Prepare { invite: 33554433, host: false, server: None }]);
        let m = auto_state(Phase::Match, 2, Some((&[1, 2], "10.55.0.202:55435")));
        let server: std::net::SocketAddr = "10.55.0.202:55435".parse().unwrap();
        assert_eq!(a.observe(Some(&m)), [AutoStep::Join { invite: 33554433, server, mode: "wireless".into(), other: "R36S".into() }]);
        assert!(a.observe(Some(&m)).is_empty(), "one join per match");
        // joined in the running game: it follows the match as the host does
        assert!(!a.hosting_a_match());
        a.joined_here(Some(&m));
        assert!(a.hosting_a_match());
        assert_eq!(a.observe(None), [AutoStep::Ended(LinkEvent::Lost("R36S".into()))]);
        // the reopened game is in that match: it never reopens for it again
        assert_eq!(AutoLink::joined(Some(33554433)).observe(Some(&m)), [AutoStep::Tell]);
        assert_eq!(member_link(server, "wireless"), "member 10.55.0.202:55435 wireless");
        let launch = lume_core::linkmatch::MatchInput::from_launch(&member_link(server, "wireless"), "gba", "gpsp_lume", "a.gba").unwrap();
        assert_eq!((launch.role, launch.port()), (LinkRole::Member, 55435));
    }

    #[test]
    fn the_reopened_game_loads_the_saved_slot() {
        let a = |v: &[&str]| v.iter().map(|s| s.to_string()).collect::<Vec<_>>();
        assert_eq!(with_entry_slot(&a(&["ra", "--lume-set", "x=1", "-e", "3", "-L", "c.so", "/r/a.gba"]), 5), a(&["ra", "--lume-set", "x=1", "-e", "5", "-L", "c.so", "/r/a.gba"]));
        assert_eq!(with_entry_slot(&a(&["ra", "-L", "c.so", "/r/a.gba"]), 0), a(&["ra", "-L", "c.so", "-e", "0", "/r/a.gba"]));
        assert_eq!(slots_start(&with_entry_slot(&a(&["ra", "/r/a.gba"]), 2)), 2);
    }

    fn slots_start(argv: &[String]) -> u32 {
        crate::slots::start_slot(argv)
    }

    #[test]
    fn only_a_core_with_a_netpacket_mode_links_by_itself() {
        let d = tmp("offer");
        let cat = d.join("systems.json");
        std::fs::write(&cat, r#"{"schema":3,"systems":[],"cores":{
            "pk":{"package":"p","file":"pk_libretro.so","link":[{"id":"wireless","max":4,"how":"netpacket","same":["core_version"]}]},
            "pads":{"package":"q","file":"q_libretro.so","link":[{"id":"pads","max":2,"how":"input","same":["core_version","game"]}]}}}"#).unwrap();
        let cat = Catalog::load(&cat).unwrap();
        std::fs::write(d.join("pk_libretro.info"), "display_name = \"x\"\ndisplay_version = \"0.91 (abc)\"\n").unwrap();
        let mut rom = vec![0u8; 0xC0];
        rom[0xAC..0xB0].copy_from_slice(b"BPEE");
        std::fs::write(d.join("a.gba"), &rom).unwrap();
        let o = auto_offer(&cat, "gba", "pk", &d.join("a.gba"), &at(&d), "A Game").unwrap();
        assert_eq!((o.core_version.as_str(), o.game.as_str(), o.title.as_str()), ("0.91--abc-", "BPEE", "A Game"));
        assert_eq!(o.modes, [lume_core::link::Mode { id: "wireless".into(), max: 4 }]);
        // a packed ROM, no .info: still an offer
        let o = auto_offer(&cat, "gba", "pk", &d.join("a.zip"), &at(&d.join("none")), "").unwrap();
        assert_eq!((o.core_version.as_str(), o.game.as_str(), o.title.as_str()), ("unknown", "unknown", "gba"));
        assert!(auto_offer(&cat, "snes", "pads", &d.join("a.gba"), &at(&d), "x").is_none(), "input sync is not automatic");
        assert!(auto_offer(&cat, "gba", "none", &d.join("a.gba"), &at(&d), "x").is_none());
        assert_eq!(auto_way(&cat, "gba", "pk"), Some(AutoWay::Netplay));
        assert_eq!(auto_way(&cat, "snes", "pads"), None);
        let _ = std::fs::remove_dir_all(&d);
    }

    #[test]
    fn the_gb_cable_links_by_itself_through_the_cable_file() {
        // 8.3: the image's gambatte_lume, a `core_options` mode, links by itself on port 56400
        let cat = catalog();
        let d = tmp("gb-offer");
        let o = auto_offer(&cat, "gbc", "gambatte_lume", &d.join("a.gbc"), &at(&d), "A").expect("a GBC game links by itself");
        assert_eq!(o.modes, [lume_core::link::Mode { id: "cable".into(), max: 2 }]);
        assert!(auto_offer(&cat, "gb", "gambatte_lume", &d.join("a.gb"), &at(&d), "A").is_some());
        assert_eq!(auto_way(&cat, "gb", "gambatte_lume"), Some(AutoWay::Cable { port: 56400 }));
        assert_eq!(auto_way(&cat, "gba", "gpsp_lume"), Some(AutoWay::Netplay));
        // a mode without a port option: the default port
        let mode = LinkMode { id: "c".into(), max: 2, how: "core_options".into(), same: Vec::new(), systems: Vec::new(), retroarch: Default::default(), core_options: Default::default(), content: "all".into(), bios: Vec::new(), paused: Vec::new(), game_id: String::new(), bios_same: Default::default(), options_same: Default::default() };
        assert_eq!(cable_port(&mode), CABLE_PORT);
        // the line the core reads, written whole and taken away
        let server: std::net::SocketAddr = "10.55.237.17:56400".parse().unwrap();
        assert_eq!(cable_line(LinkRole::Center, server), "server 10.55.237.17 56400\n");
        assert_eq!(cable_line(LinkRole::Member, server), "client 10.55.237.17 56400\n");
        write_cable(&d, LinkRole::Member, server).unwrap();
        assert_eq!(std::fs::read_to_string(d.join(CABLE_FILE)).unwrap(), "client 10.55.237.17 56400\n");
        assert!(!d.join(format!("{CABLE_FILE}.tmp")).exists());
        assert!(remove_cable(&d));
        assert!(!remove_cable(&d), "nothing to take away");
        let _ = std::fs::remove_dir_all(&d);
    }

    #[test]
    fn the_host_of_a_match_the_launcher_opened_says_where_it_serves() {
        use lume_core::link::{Mode, Offer, Play, Start};
        let offer = Offer { system: "snes".into(), core: "c".into(), core_version: "1".into(), modes: vec![Mode { id: "pads".into(), max: 2 }], game: "unknown".into(), title: "T".into(), no_game: false, bios: String::new(), options: String::new() };
        let starting = |server: &str, players: Vec<u8>| LinkState {
            play: Some(Play { invite: 9, from: 2, offer: offer.clone(), start: Some(Start { mode: "pads".into(), players, server: server.parse().unwrap() }), auto: false }),
            ..state(Phase::Starting, None)
        };
        let center = MatchInput::from_launch("center 10.55.237.17:55435 pads", "snes", "c", "a.sfc").unwrap();
        assert_eq!(serve_request(&starting("10.55.237.17:0", vec![1, 2]), &center), Some(Request::Serving { invite: 9, port: 55435 }));
        // already serving, the match begun, another host, a member, another mode: nothing
        assert_eq!(serve_request(&starting("10.55.237.17:55435", vec![1, 2]), &center), None);
        assert_eq!(serve_request(&LinkState { phase: Phase::Match, ..starting("10.55.237.17:0", vec![1, 2]) }, &center), None);
        assert_eq!(serve_request(&starting("10.55.237.17:0", vec![2, 1]), &center), None);
        let member = MatchInput::from_launch("member 10.55.237.17:55435 pads", "snes", "c", "a.sfc").unwrap();
        assert_eq!(serve_request(&starting("10.55.237.17:0", vec![1, 2]), &member), None);
        let other = MatchInput::from_launch("center 10.55.237.17:55435 cable", "snes", "c", "a.sfc").unwrap();
        assert_eq!(serve_request(&starting("10.55.237.17:0", vec![1, 2]), &other), None);
    }

    #[test]
    fn the_watch_tells_each_end_once() {
        let mut w = Watch::default();
        assert_eq!(w.observe(Some(&state(Phase::Match, None))), None);
        assert_eq!(w.observe(Some(&state(Phase::Lost, Some(Reason::LinkLost)))), Some(LinkEvent::Lost("GA36".into())));
        assert_eq!(w.observe(None), None, "told once");
        let mut w = Watch::default();
        w.observe(Some(&state(Phase::Match, None)));
        assert_eq!(w.observe(Some(&state(Phase::Session, Some(Reason::Quit)))), Some(LinkEvent::Ended("GA36".into())));
        // lume-link gone with the cable
        let mut w = Watch::default();
        w.observe(Some(&state(Phase::Match, None)));
        assert_eq!(w.observe(None), Some(LinkEvent::Lost("GA36".into())));
        // back to the search: the cable went away
        let mut w = Watch::default();
        assert_eq!(w.observe(Some(&state(Phase::Search, None))), Some(LinkEvent::Lost("GA36".into())));
        // lume-link gone before it said who the other was
        let mut w = Watch::default();
        assert_eq!(w.observe(None), Some(LinkEvent::Lost(String::new())));
    }

    // ---- 5.7 ----

    #[test]
    fn the_core_says_when_the_game_waits_for_a_link() {
        let d = tmp("want");
        assert!(!link_wanted(&d), "no file: an older core, or the game is not in its link menu");
        std::fs::write(d.join(WANT_FLAG), format!("{}\n", std::process::id())).unwrap();
        assert!(link_wanted(&d));
        // a file a crashed core left, or garbage
        std::fs::write(d.join(WANT_FLAG), "999999999\n").unwrap();
        assert!(!link_wanted(&d));
        std::fs::write(d.join(WANT_FLAG), "x\n").unwrap();
        assert!(!link_wanted(&d));
        let _ = std::fs::remove_dir_all(&d);
    }

    #[test]
    fn the_auto_flag_follows_the_link_menu_and_the_match() {
        let t0 = std::time::Instant::now();
        let at = |s: u64| t0 + std::time::Duration::from_secs(s);
        let mut f = AutoFlag::new(WANT_GRACE);
        // a GBA game open, not in its link menu: no flag, no probe
        assert_eq!(f.step(false, false, false, at(0)), None);
        // the game enters its link menu: the flag, once
        assert_eq!(f.step(true, false, false, at(1)), Some(true));
        assert_eq!(f.step(true, false, true, at(2)), None);
        // removed by someone else: written again
        assert_eq!(f.step(true, false, false, at(3)), Some(true));
        // the menu left for a moment: kept for the grace
        assert_eq!(f.step(false, false, true, at(5)), None);
        assert_eq!(f.step(true, false, true, at(6)), None);
        // a match it found goes on with the game out of the menu: kept
        assert_eq!(f.step(false, true, true, at(30)), None);
        assert_eq!(f.step(false, true, true, at(60)), None);
        // the match over and the menu left: gone after the grace, once
        assert_eq!(f.step(false, false, true, at(65)), None);
        assert_eq!(f.step(false, false, true, at(71)), Some(false));
        assert_eq!(f.step(false, false, false, at(72)), None);
        // back in the menu
        assert_eq!(f.step(true, false, false, at(80)), Some(true));
    }

    #[test]
    fn every_match_runs_in_the_performance_mode_while_it_lasts() {
        let mut p = MatchPower::default();
        // a game alone
        assert!(!in_match(None, None));
        assert_eq!(p.step(false), None);
        // a game the launcher opened as a match (any mode): on at once, until its end is seen
        let mut w = Watch::default();
        assert!(in_match(Some(&w), None));
        assert_eq!(p.step(true), Some(true));
        assert_eq!(p.step(true), None, "once");
        w.observe(Some(&state(Phase::Match, None)));
        assert!(in_match(Some(&w), None));
        w.observe(Some(&state(Phase::Lost, Some(Reason::LinkLost))));
        assert!(!in_match(Some(&w), None), "the game goes on alone");
        assert_eq!(p.step(false), Some(false));
        // the automatic match this console hosts: from its start to its end
        let mut a = AutoLink::default();
        a.observe(Some(&auto_state(Phase::Starting, 1, Some((&[1, 2], "10.55.0.202:0")))));
        assert!(!in_match(None, Some(&a)));
        a.observe(Some(&auto_state(Phase::Match, 1, Some((&[1, 2], "10.55.0.202:55435")))));
        assert!(in_match(None, Some(&a)));
        assert_eq!(p.step(true), Some(true));
        a.observe(None);
        assert!(!in_match(None, Some(&a)));
        assert_eq!(p.step(false), Some(false));
        // the member that joined in the running game (5.8): from the join to the end
        let mut j = AutoLink::default();
        let m = auto_state(Phase::Match, 2, Some((&[1, 2], "10.55.0.202:55435")));
        j.observe(Some(&m));
        assert!(!in_match(None, Some(&j)), "not before the join");
        j.joined_here(Some(&m));
        assert!(in_match(None, Some(&j)));
        assert_eq!(p.step(true), Some(true));
        j.observe(None);
        assert!(!in_match(None, Some(&j)));
        assert_eq!(p.step(false), Some(false));
    }

    /// lume-integration 3.1: the `match on|off` line lume-run sends to the power service
    /// (run/link.rs, `power::Message::Match`) is the sample both sides test
    /// (`lume-core/samples/power-match`; the power service's side is tests/unit/test_power_service.py),
    /// and one request line of the contract (docs/SERVICOS.md 19.4), so it keeps its meaning
    /// when the power FIFO becomes a contract `cmd`.
    #[test]
    fn the_match_line_is_the_sample_of_both_sides() {
        use lume_core::power::Message;
        const SAMPLE: &str = include_str!("../../../lume-core/samples/power-match");
        let mut lines = SAMPLE.lines();
        for on in [true, false] {
            let line = Message::Match(on).line();
            assert_eq!(Some(line.trim_end()), lines.next(), "{on}");
            assert_eq!(lume_core::contract::parse_request(&line), Some(("match", if on { "on" } else { "off" })));
        }
        assert_eq!(lines.next(), None);
    }

    #[test]
    fn a_server_is_up_only_when_its_port_listens() {
        let tcp = "  sl  local_address rem_address   st tx_queue rx_queue\n   0: 0100007F:D88B 00000000:0000 0A 00000000:00000000\n   1: 0100007F:D88C 0100007F:D88B 01 00000000:00000000\n";
        assert!(has_listener(tcp, 55435, "0A"));
        assert!(!has_listener(tcp, 55436, "0A"), "a connection is not a server");
        assert!(!has_listener("", 55435, "0A"));
        let l = std::net::TcpListener::bind("127.0.0.1:0").unwrap();
        let port = l.local_addr().unwrap().port();
        assert!(port_listens(port));
        drop(l);
        assert!(!port_listens(port));
        let u = std::net::UdpSocket::bind("127.0.0.1:0").unwrap();
        assert!(port_listens(u.local_addr().unwrap().port()));
    }
}
