//! What lume-run needs to open a game linked to another console (openspec lume-link 6.1): the
//! input of a match, small and explicit, so the launcher, `lume-link` and lume-run agree on it.
//! Formats in docs/LUME-LINK.md ("Partida no `lume-run`").
//!
//! ```text
//! lume-link   /run/lume/link/state   phase "match", play.start {mode, players, server}
//!     |                                       (link.rs, frozen)
//! lume-ui     MatchInput::from_state(...)   ->  launch file line  link=<role> <ip:port> <mode>
//!     |
//! lume-run    MatchInput::from_launch(...)  ->  the catalog's link mode of (system, core, mode)
//!             -> RetroArch's netplay arguments, the options of the match only (D6), the rules
//!                of D8; or, for a `core_options` mode, the core options of the role
//! ```
//!
//! The system, the core and the game of the match are the launch file's own (`system=`,
//! `core=`, `path=`): each console opens its own game, which may differ from the other's.

use std::net::{Ipv4Addr, SocketAddr, SocketAddrV4};

use crate::catalog::{Catalog, LinkMode, LinkRole};
use crate::link::{LinkState, Phase, CENTER};

/// The key of the line in lume-run's launch file.
pub const LAUNCH_KEY: &str = "link";

/// A game opened as part of a match.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct MatchInput {
    /// the center hosts (RetroArch's netplay host, the core's cable server), a member connects
    pub role: LinkRole,
    /// the server of the match: for the center the address it listens on (its own on the
    /// link), for a member the address it reaches the center at (the center's `.1` on a
    /// direct cable, the PC's `.2` through `lume link-proxy`); the port is the match's
    pub server: SocketAddrV4,
    pub system: String,
    pub core: String,
    /// the link mode's id in the catalog (`pads`, `cable`, `wireless`...)
    pub mode: String,
    /// this console's game, as the gamelist names it; never logged
    pub game: String,
}

impl LinkRole {
    pub fn parse(s: &str) -> Option<LinkRole> {
        match s {
            "center" => Some(LinkRole::Center),
            "member" => Some(LinkRole::Member),
            _ => None,
        }
    }
}

fn is_mode_id(s: &str) -> bool {
    !s.is_empty() && s.len() <= 64 && s.bytes().all(|b| b.is_ascii_alphanumeric() || b"._+-".contains(&b))
}

impl MatchInput {
    /// The match of this console from the state of `lume-link`: only in the `match` phase,
    /// with the server known and this console among the players. None otherwise (a stale or
    /// foreign state never opens a linked game).
    pub fn from_state(state: &LinkState, system: &str, core: &str, game: &str) -> Option<MatchInput> {
        if state.phase != Phase::Match {
            return None;
        }
        let play = state.play.as_ref()?;
        let start = play.start.as_ref()?;
        // the core is the same on every console (the session checked it); the system may
        // differ (a GB game and a GBC game on the same cable)
        if !start.players.contains(&state.me) || play.offer.core != core {
            return None;
        }
        let SocketAddr::V4(server) = start.server else { return None };
        let role = if state.me == CENTER { LinkRole::Center } else { LinkRole::Member };
        Some(MatchInput { role, server, system: system.into(), core: core.into(), mode: start.mode.clone(), game: game.into() })
    }

    /// The value of the launch file's `link=` line: `<role> <ip:port> <mode>`.
    pub fn launch_value(&self) -> String {
        format!("{} {} {}", self.role.as_str(), self.server, self.mode)
    }

    /// Reads the `link=` value of a launch file whose system, core and game are given.
    pub fn from_launch(value: &str, system: &str, core: &str, game: &str) -> Result<MatchInput, String> {
        let mut w = value.split(' ');
        let (Some(role), Some(server), Some(mode), None) = (w.next(), w.next(), w.next(), w.next()) else {
            return Err("link: expected <role> <ip:port> <mode>".into());
        };
        let role = LinkRole::parse(role).ok_or("link: bad role")?;
        let server: SocketAddrV4 = server.parse().map_err(|_| "link: bad server address")?;
        if server.port() < 1024 || server.ip().is_unspecified() || server.ip().is_broadcast() || server.ip().is_multicast() {
            return Err("link: bad server address".into());
        }
        if !is_mode_id(mode) {
            return Err("link: bad mode".into());
        }
        if system.is_empty() || core.is_empty() {
            return Err("link: a match needs a system and a core".into());
        }
        Ok(MatchInput { role, server, system: system.into(), core: core.into(), mode: mode.into(), game: game.into() })
    }

    /// The catalog's link mode of this match (None: the image has no such mode for the core).
    pub fn link_mode<'a>(&self, catalog: &'a Catalog) -> Option<&'a LinkMode> {
        catalog.link_modes(&self.system, &self.core).into_iter().find(|m| m.id == self.mode)
    }

    pub fn server_ip(&self) -> Ipv4Addr {
        *self.server.ip()
    }

    pub fn port(&self) -> u16 {
        self.server.port()
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::link::{Console, Member, Mode, Offer, Play, Start};

    fn state(me: u8, players: Vec<u8>, server: &str) -> LinkState {
        let console = |m: &str| Console { name: format!("Lume {m}"), model: m.into(), build: "1".into(), arch: String::new() };
        LinkState {
            phase: Phase::Match,
            pid: 1,
            me,
            session: "5f3a".into(),
            members: vec![Member { n: 1, console: console("r36s") }, Member { n: 2, console: console("ga36") }],
            play: Some(Play {
                invite: 7,
                from: 2,
                offer: Offer {
                    system: "gb".into(),
                    core: "gambatte_lume".into(),
                    core_version: "1".into(),
                    modes: vec![Mode { id: "cable".into(), max: 2 }],
                    game: "ABCD".into(),
                    title: "T".into(),
                },
                start: Some(Start { mode: "cable".into(), players, server: server.parse().unwrap() }),
                auto: false,
            }),
            reason: None,
            other: None,
        }
    }

    #[test]
    fn from_the_state_of_lume_link() {
        let m = MatchInput::from_state(&state(1, vec![1, 2], "10.55.237.17:56400"), "gb", "gambatte_lume", "a.gb").unwrap();
        assert_eq!((m.role, m.port(), m.mode.as_str()), (LinkRole::Center, 56400, "cable"));
        assert_eq!(m.launch_value(), "center 10.55.237.17:56400 cable");
        let m = MatchInput::from_state(&state(2, vec![1, 2], "10.55.8.214:56400"), "gb", "gambatte_lume", "b.gb").unwrap();
        assert_eq!((m.role, m.server_ip()), (LinkRole::Member, "10.55.8.214".parse().unwrap()));
        // a GBC game against the GB game of the invitation, on the same core
        let m = MatchInput::from_state(&state(2, vec![1, 2], "10.55.8.214:56400"), "gbc", "gambatte_lume", "c.gbc").unwrap();
        assert_eq!(m.system, "gbc");
        // not a player of this match, another phase, another core, an IPv6 server
        assert!(MatchInput::from_state(&state(2, vec![1, 3], "10.55.8.214:56400"), "gb", "gambatte_lume", "b.gb").is_none());
        let mut s = state(2, vec![1, 2], "10.55.8.214:56400");
        s.phase = Phase::Starting;
        assert!(MatchInput::from_state(&s, "gb", "gambatte_lume", "b.gb").is_none());
        assert!(MatchInput::from_state(&state(2, vec![1, 2], "10.55.8.214:56400"), "gb", "gambatte", "b.gb").is_none());
        assert!(MatchInput::from_state(&state(2, vec![1, 2], "[fe80::1]:56400"), "gb", "gambatte_lume", "b.gb").is_none());
    }

    #[test]
    fn the_launch_line_round_trips() {
        let m = MatchInput::from_launch("member 10.55.8.214:55435 pads", "snes", "snes9x2005_plus_lume", "a.sfc").unwrap();
        assert_eq!((m.role, m.port(), m.system.as_str(), m.game.as_str()), (LinkRole::Member, 55435, "snes", "a.sfc"));
        assert_eq!(MatchInput::from_launch(&m.launch_value(), "snes", "snes9x2005_plus_lume", "a.sfc"), Ok(m));
        for bad in ["", "host 10.55.8.214:55435 pads", "member 10.55.8.214 pads", "member 10.55.8.214:22 pads",
                    "member 0.0.0.0:55435 pads", "member 10.55.8.214:55435 a/b", "member 10.55.8.214:55435 pads x",
                    "member  10.55.8.214:55435 pads"] {
            assert!(MatchInput::from_launch(bad, "snes", "snes9x2005_plus_lume", "a.sfc").is_err(), "{bad}");
        }
        assert!(MatchInput::from_launch("center 10.55.8.213:55435 pads", "snes", "", "a.sfc").is_err());
    }

    #[test]
    fn the_mode_comes_from_the_catalog() {
        let cat = Catalog::load(&std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("../../aports/lume-games/files/usr/share/lume/systems.json")).unwrap();
        let m = MatchInput::from_launch("center 10.55.8.213:56400 cable", "gbc", "gambatte_lume", "a.gbc").unwrap();
        assert_eq!(m.link_mode(&cat).map(|l| l.how.as_str()), Some("core_options"));
        let m = MatchInput::from_launch("center 10.55.8.213:55435 pads", "gbc", "gambatte_lume", "a.gbc").unwrap();
        assert!(m.link_mode(&cat).is_none(), "a mode the core does not have");
    }
}
