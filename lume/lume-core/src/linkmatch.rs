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
use std::path::Path;

use crate::catalog::{Catalog, LinkMode, LinkRole};
use crate::link::{LinkState, Offer, Phase};
use crate::linkfit::{self, Dirs};

/// The code of a game that says none: two of them compare equal, but in a mode that compares the
/// game's bytes.
pub const UNKNOWN_GAME: &str = "unknown";

/// The key of the line in lume-run's launch file.
pub const LAUNCH_KEY: &str = "link";

/// The port the console that hosts a match serves it on (RetroArch's netplay, a core's cable
/// server): the one lume-run also gives a game that may host later (tasks 5.3, 5.5).
pub const MATCH_PORT: u16 = 55435;

/// The GBA cartridge header's game code (4 letters at 0xAC); None for anything else (a packed
/// ROM, a short file, other bytes).
pub fn game_code(rom: &Path) -> Option<String> {
    use std::io::{Read, Seek, SeekFrom};
    let mut f = std::fs::File::open(rom).ok()?;
    f.seek(SeekFrom::Start(0xAC)).ok()?;
    let mut b = [0u8; 4];
    f.read_exact(&mut b).ok()?;
    b.iter().all(u8::is_ascii_alphanumeric).then(|| String::from_utf8_lossy(&b).into_owned())
}

/// The code of a game with no header (13.2: a LÖVE game): the file name without its extension,
/// made an id of the protocol (`[A-Za-z0-9._+-]`, up to 64). None without a name.
pub fn file_code(rom: &Path) -> Option<String> {
    let stem = rom.file_stem()?.to_string_lossy();
    let v: String = stem.chars().map(|c| if c.is_ascii_alphanumeric() || "._+-".contains(c) { c } else { '-' }).take(64).collect();
    (!v.is_empty()).then_some(v)
}

/// The version of a core as its .info says (`display_version`), made an id of the protocol
/// (`[A-Za-z0-9._+-]`, up to 64); "unknown" without one. Both consoles carry the same image, so
/// the same text means the same build of the core.
pub fn core_version(info_dir: &Path, core: &str) -> String {
    let text = std::fs::read_to_string(info_dir.join(format!("{core}_libretro.info"))).unwrap_or_default();
    let v = text
        .lines()
        .filter_map(|l| l.split_once('='))
        .find(|(k, _)| k.trim() == "display_version")
        .map(|(_, v)| v.trim().trim_matches('"').to_string())
        .unwrap_or_default();
    let v: String = v.chars().map(|c| if c.is_ascii_alphanumeric() || "._+-".contains(c) { c } else { '-' }).take(64).collect();
    if v.is_empty() { "unknown".into() } else { v }
}

/// What this console brings to a match with the game `rom` of `system` on `core`: the link modes
/// of the catalog that `keep` keeps (the preferred first), the core's version, the ROM's code
/// and the title for the other screens. None when no mode is left, or the offer is out of the
/// format (an odd id): what the format refuses is never sent.
///
/// A mode that compares the machine too (neogeo-pocket-core 4.4: MSX and ColecoVision) has the
/// game's bytes for its code, and the prints of the BIOS files and of the core options.
pub fn offer_of(catalog: &Catalog, system: &str, core: &str, rom: &Path, dirs: &Dirs, title: &str, keep: impl Fn(&LinkMode) -> bool) -> Option<Offer> {
    let modes: Vec<&LinkMode> = catalog.link_modes(system, core).into_iter().filter(|m| m.max >= 2 && keep(m)).collect();
    if modes.is_empty() {
        return None;
    }
    let title: String = title.chars().filter(|c| !c.is_control()).take(128).collect();
    let game = if catalog.runner_links.contains_key(core) {
        // a native runner's game (13.2, a .love) has no header code: its file name stands for it
        file_code(rom)
    } else if modes.iter().any(|m| m.by_content()) {
        linkfit::content_id(rom, catalog.system(system).map_or(&[], |s| s.extensions.as_slice()))
    } else {
        game_code(rom)
    };
    let bios = modes.iter().find_map(|m| m.bios_same.get(system)).map(|files| {
        // the folder the game opens with
        let dir = catalog.system(system).map_or(dirs.bios.one.as_path(), |s| dirs.bios.of(s, rom));
        linkfit::bios_print(files, &crate::catalog::bios_dirs(dir))
    });
    let options = modes.iter().find(|m| !m.options_same.is_empty()).and_then(|m| linkfit::options_print(&m.options_same, dirs, core, rom));
    let offer = Offer {
        system: system.into(),
        core: core.into(),
        core_version: core_version(&dirs.info, core),
        modes: modes.into_iter().map(LinkMode::offer).collect(),
        game: game.unwrap_or_else(|| UNKNOWN_GAME.into()),
        title: if title.trim().is_empty() { system.into() } else { title },
        no_game: false,
        bios: bios.unwrap_or_default(),
        options: options.unwrap_or_default(),
    };
    crate::link::Request::Invite { offer: offer.clone(), port: None }.encode().ok().map(|_| offer)
}

/// P-150: the answer of this console, which has no copy of the game, to the invitation `invite`:
/// the modes of the invitation where only the host has the game that this console's catalog has
/// for the system and core (the GBA single-pak start), this console's version of the core, and
/// the invitation's own code and title (`no_game`). None when there is no such mode: this console
/// cannot join without the game.
pub fn no_game_offer(catalog: &Catalog, invite: &Offer, info_dir: &Path) -> Option<Offer> {
    let modes: Vec<crate::link::Mode> = no_game_modes(catalog, invite).into_iter().map(LinkMode::offer).collect();
    if modes.is_empty() {
        return None;
    }
    let offer = Offer { core_version: core_version(info_dir, &invite.core), modes, no_game: true, ..invite.clone() };
    crate::link::Request::Accept { invite: 0, offer: offer.clone() }.encode().ok().map(|_| offer)
}

/// The modes of the invitation a console without the game may join, from this console's catalog.
pub fn no_game_modes<'a>(catalog: &'a Catalog, invite: &Offer) -> Vec<&'a LinkMode> {
    catalog
        .link_modes(&invite.system, &invite.core)
        .into_iter()
        .filter(|m| m.host_only() && invite.modes.iter().any(|o| o.id == m.id))
        .collect()
}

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
        // the first player hosts: the center, or the member that invited from a running game
        // with a port (task 5.3); the center then connects to that member
        let role = if start.players.first() == Some(&state.me) { LinkRole::Center } else { LinkRole::Member };
        Some(MatchInput { role, server, system: system.into(), core: core.into(), mode: start.mode.clone(), game: game.into() })
    }

    /// The match this console hosts before its server is up (task 5.2): in the `starting`
    /// phase, `play.start` with port 0 and this console the first player (the center, for an
    /// invitation without a port; since P-150 also a member that has the game of a single-pak
    /// start, told by the center's `host`). The game opens as the server on `port`, on the link
    /// address `lume-link` gave; lume-run then says `serving`. None otherwise.
    pub fn to_serve(state: &LinkState, system: &str, core: &str, game: &str, port: u16) -> Option<MatchInput> {
        if state.phase != Phase::Starting || state.me == crate::link::NO_MEMBER || port < 1024 {
            return None;
        }
        let play = state.play.as_ref()?;
        let start = play.start.as_ref()?;
        if start.server.port() != 0 || start.players.first() != Some(&state.me) || play.offer.core != core {
            return None;
        }
        let SocketAddr::V4(server) = start.server else { return None };
        if server.ip().is_unspecified() {
            return None;
        }
        Some(MatchInput { role: LinkRole::Center, server: SocketAddrV4::new(*server.ip(), port), system: system.into(), core: core.into(), mode: start.mode.clone(), game: game.into() })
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
                    no_game: false,
                    bios: String::new(),
                    options: String::new(),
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
    fn the_first_player_hosts_even_when_it_is_a_member() {
        // task 5.3: the member called from its running game with a port; the center connects
        let center = state(1, vec![2, 1], "10.55.8.214:55435");
        let m = MatchInput::from_state(&center, "gba", "gambatte_lume", "a.gb").unwrap();
        assert_eq!(m.launch_value(), "member 10.55.8.214:55435 cable");
        let member = state(2, vec![2, 1], "10.55.8.213:55435");
        assert_eq!(MatchInput::from_state(&member, "gba", "gambatte_lume", "a.gb").unwrap().role, LinkRole::Center);
    }

    #[test]
    fn the_host_opens_its_server_before_the_match_starts() {
        // starting, the center first among the players, the server at port 0 (task 5.2)
        let mut s = state(1, vec![1, 2], "10.55.237.17:0");
        s.phase = Phase::Starting;
        let m = MatchInput::to_serve(&s, "gb", "gambatte_lume", "a.gb", MATCH_PORT).unwrap();
        assert_eq!(m.launch_value(), "center 10.55.237.17:55435 cable");
        // the member, a server already up, another core, another phase, a port of the system
        let mut member = s.clone();
        member.me = 2;
        assert!(MatchInput::to_serve(&member, "gb", "gambatte_lume", "b.gb", MATCH_PORT).is_none());
        assert!(MatchInput::to_serve(&{ let mut t = s.clone(); t.play.as_mut().unwrap().start.as_mut().unwrap().server = "10.55.237.17:55435".parse().unwrap(); t }, "gb", "gambatte_lume", "a.gb", MATCH_PORT).is_none());
        assert!(MatchInput::to_serve(&s, "gb", "gambatte", "a.gb", MATCH_PORT).is_none());
        assert!(MatchInput::to_serve(&state(1, vec![1, 2], "10.55.237.17:0"), "gb", "gambatte_lume", "a.gb", MATCH_PORT).is_none());
        assert!(MatchInput::to_serve(&s, "gb", "gambatte_lume", "a.gb", 80).is_none());
        // another console hosts: not this one's server
        let mut far = s.clone();
        far.play.as_mut().unwrap().start.as_mut().unwrap().players = vec![2, 1];
        assert!(MatchInput::to_serve(&far, "gb", "gambatte_lume", "a.gb", MATCH_PORT).is_none());
        // P-150: a member that has the game of a single-pak start hosts it
        let mut host = far.clone();
        host.me = 2;
        host.play.as_mut().unwrap().start.as_mut().unwrap().server = "10.55.8.214:0".parse().unwrap();
        let m = MatchInput::to_serve(&host, "gb", "gambatte_lume", "a.gb", MATCH_PORT).unwrap();
        assert_eq!(m.launch_value(), "center 10.55.8.214:55435 cable");
    }

    #[test]
    fn a_console_without_the_game_answers_with_the_single_pak_modes_only() {
        let d = crate::testdir::TestDir::create("lume-linkmatch-nogame");
        std::fs::write(d.join("gpsp_lume_libretro.info"), "display_version = \"0.91 (abc)\"\n").unwrap();
        let cat = Catalog::load(&crate::testdir::repo_catalog()).unwrap();
        let invite = Offer {
            system: "gba".into(),
            core: "gpsp_lume".into(),
            core_version: "0.91--abc-".into(),
            modes: vec![Mode { id: "cable".into(), max: 4 }, Mode { id: "single-pak".into(), max: 4 }],
            game: "ABCD".into(),
            title: "T".into(),
            no_game: false,
            bios: String::new(),
            options: String::new(),
        };
        let o = no_game_offer(&cat, &invite, &d).unwrap();
        assert!(o.no_game);
        assert_eq!(o.modes, [Mode { id: "single-pak".into(), max: 4 }]);
        assert_eq!((o.game.as_str(), o.title.as_str(), o.core_version.as_str()), ("ABCD", "T", "0.91--abc-"));
        // an invitation without the single-pak mode (an older image, another system): no way
        let cable_only = Offer { modes: vec![Mode { id: "cable".into(), max: 4 }], ..invite.clone() };
        assert!(no_game_offer(&cat, &cable_only, &d).is_none());
        let snes = Offer { system: "snes".into(), core: "snes9x2005_plus_lume".into(), modes: vec![Mode { id: "pads".into(), max: 2 }], ..invite };
        assert!(no_game_offer(&cat, &snes, &d).is_none());
        let _ = std::fs::remove_dir_all(&d);
    }

    fn at(d: &Path) -> Dirs {
        Dirs { info: d.into(), bios: d.join("bios").into(), config: d.join("retroarch"), start: None }
    }

    #[test]
    fn an_msx_offer_tells_the_game_the_bios_and_the_options() {
        let d = crate::testdir::TestDir::create("lume-linkmatch-msx");
        let core = "bluemsx_lto_lume";
        std::fs::write(d.join("bluemsx_lto_lume_libretro.info"), "corename = \"blueMSX (LTO, lume)\"\ndisplay_version = \"1\"\n").unwrap();
        for n in ["bios", "retroarch/config/blueMSX"] {
            std::fs::create_dir_all(d.join(n)).unwrap();
        }
        std::fs::write(d.join("a.rom"), b"123456789").unwrap();
        let cat = Catalog::load(&crate::testdir::repo_catalog()).unwrap();
        let of = |cat: &Catalog, system: &str| offer_of(cat, system, core, &d.join("a.rom"), &at(&d), "A", |_| true);
        let first = of(&cat, "msx").unwrap();
        assert_eq!(first.game, "cbf43926-9");
        assert!(!first.bios.is_empty() && !first.options.is_empty());
        // a BIOS file of the MSX changes its print and not the ColecoVision's
        let col = of(&cat, "colecovision").unwrap();
        std::fs::write(d.join("bios/MSX.rom"), b"x").unwrap();
        assert_ne!(of(&cat, "msx").unwrap().bios, first.bios);
        assert_eq!(of(&cat, "colecovision").unwrap().bios, col.bios);
        // the same files, on card 2 only: the same print (second-card D17)
        let one = of(&cat, "msx").unwrap().bios;
        std::fs::write(d.join("bios/MSX.rom"), b"other").unwrap();
        std::fs::remove_file(d.join("bios/MSX.rom")).unwrap();
        std::fs::create_dir_all(d.join("two")).unwrap();
        std::fs::write(d.join("two/MSX.rom"), b"x").unwrap();
        let two = Dirs { bios: crate::catalog::BiosDirs { one: d.join("bios"), two: d.join("two") }, ..at(&d) };
        assert_eq!(offer_of(&cat, "msx", core, &d.join("a.rom"), &two, "A", |_| true).unwrap().bios, one);
        std::fs::write(d.join("retroarch/config/blueMSX/blueMSX.opt"), "bluemsx_msxtype = \"MSX2\"\n").unwrap();
        assert_ne!(of(&cat, "msx").unwrap().options, first.options);
        // no other mode tells them
        let o = offer_of(&cat, "ngp", "mednafen_ngp_lto_lume", &d.join("a.rom"), &at(&d), "A", |_| true).unwrap();
        assert_eq!((o.game.as_str(), o.bios.as_str(), o.options.as_str()), (UNKNOWN_GAME, "", ""));
    }

    #[test]
    fn the_offer_of_a_game_comes_from_the_catalog_and_the_rom() {
        let d = crate::testdir::TestDir::create("lume-linkmatch-offer");
        std::fs::write(d.join("pk_libretro.info"), "display_name = \"x\"\ndisplay_version = \"0.91 (abc)\"\n").unwrap();
        let mut rom = vec![0u8; 0xC0];
        rom[0xAC..0xB0].copy_from_slice(b"BPEE");
        std::fs::write(d.join("a.gba"), &rom).unwrap();
        std::fs::write(d.join("b.gba"), b"short").unwrap();
        let cat = Catalog::parse(r#"{"schema":3,"systems":[],"cores":{"pk":{"package":"p","file":"pk_libretro.so","link":[
            {"id":"wireless","max":4,"how":"netpacket","same":["core_version"]},{"id":"pads","max":2,"how":"input","same":["core_version","game"]}]}}}"#)
        .unwrap();
        let o = offer_of(&cat, "gba", "pk", &d.join("a.gba"), &at(&d), "A \u{7}game", |_| true).unwrap();
        assert_eq!((o.core_version.as_str(), o.game.as_str(), o.title.as_str()), ("0.91--abc-", "BPEE", "A game"));
        assert_eq!(o.modes.iter().map(|m| m.id.as_str()).collect::<Vec<_>>(), ["wireless", "pads"]);
        // a filter keeps only some modes; no mode left, no offer
        assert_eq!(offer_of(&cat, "gba", "pk", &d.join("a.gba"), &at(&d), "A", |m| m.how == "input").unwrap().modes.len(), 1);
        assert!(offer_of(&cat, "gba", "pk", &d.join("a.gba"), &at(&d), "A", |m| m.how == "core_options").is_none());
        assert!(offer_of(&cat, "gba", "other", &d.join("a.gba"), &at(&d), "A", |_| true).is_none());
        // no header, no .info: unknown; no title: the system's id
        let o = offer_of(&cat, "gba", "pk", &d.join("b.gba"), &at(&d.join("none")), " ", |_| true).unwrap();
        assert_eq!((o.core_version.as_str(), o.game.as_str(), o.title.as_str()), ("unknown", "unknown", "gba"));
        let _ = std::fs::remove_dir_all(&d);
    }

    #[test]
    fn a_native_runner_offers_its_game_by_the_file_name() {
        // 13.2: a LÖVE game has no header; its file name is its code, so two games differ
        let d = crate::testdir::TestDir::create("lume-linkmatch-love");
        std::fs::write(d.join("Link Pong!.love"), b"PK").unwrap();
        let cat = Catalog::parse(r#"{"schema":3,"systems":[],"cores":{},"runner_links":{"love":[
            {"id":"lan","max":4,"how":"game","same":["core_version","game"]}]}}"#)
        .unwrap();
        let o = offer_of(&cat, "love", "love", &d.join("Link Pong!.love"), &at(&d), "Link Pong", |_| true).unwrap();
        assert_eq!((o.core.as_str(), o.game.as_str()), ("love", "Link-Pong-"));
        assert_eq!(o.modes, [crate::link::Mode { id: "lan".into(), max: 4 }]);
        assert_eq!(file_code(Path::new("/x/.love")), Some(".love".into()));
        assert_eq!(file_code(Path::new("/")), None);
        let _ = std::fs::remove_dir_all(&d);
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
        let cat = Catalog::load(&crate::testdir::repo_catalog()).unwrap();
        let m = MatchInput::from_launch("center 10.55.8.213:56400 cable", "gbc", "gambatte_lume", "a.gbc").unwrap();
        assert_eq!(m.link_mode(&cat).map(|l| l.how.as_str()), Some("core_options"));
        let m = MatchInput::from_launch("center 10.55.8.213:55435 pads", "gbc", "gambatte_lume", "a.gbc").unwrap();
        assert!(m.link_mode(&cat).is_none(), "a mode the core does not have");
    }
}
