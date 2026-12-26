//! Calling another console from the Lume menu of a running game (openspec lume-link 5.3 and
//! 5.4; docs/LUME-LINK.md, "Chamar outro console com o jogo aberto"). Kept apart from linkrun.rs
//! (the match of a launch file and the automatic link of 5.5) so each side changes alone.
//!
//! ```text
//!  menu line "Call another console"  (a session with another console, a core with a link mode)
//!     A: the save copied once per game (6.2), then `invite` to lume-link:
//!        netpacket core (GBA)  -> with `port` 55435: this console hosts in the running game
//!        input / core_options  -> without a port: the center hosts; the game reopens
//!     waiting sheet (Cancel) ... lume-link's state, read every second:
//!        refused / timeout / busy / no mode / gone  -> its sheet (or a notice with the menu closed)
//!        starting, netpacket   -> the menu closes, NETPLAY_HOST_TOGGLE; `match`: "Linked with ..."
//!        starting, other ways  -> `ready`; the center saves a state and reopens as the server
//!                                 (MatchInput::to_serve), a member reopens at `match`
//!                                 (MatchInput::from_state), both from the state just saved
//!  menu line "Look for another console"  (no session; every link mode, the same procedure for
//!     the player whatever links underneath, user 2026-12-21) -> the flag `link-search` for usb-gadget (root): console-host on (R36S) or
//!     a new search of the member (GA36); the sheet waits for a session, NO_CONSOLE_AFTER at most
//! ```

use std::path::{Path, PathBuf};
use std::time::Duration;

use lume_core::catalog::Catalog;
use lume_core::link::{LinkState, Offer, Phase, Reason};
use lume_core::linkfit::Dirs;
use lume_core::linkmatch::{MatchInput, MATCH_PORT};

// The flag of a search asked from the menu, in lume-run's runtime folder (in RAM), is
// lume_core::signals::SEARCH_FLAG: the game's pid and an end of line. `usb-gadget` (root) reads
// it once per round and removes it.

/// How long the search sheet waits for another console (console-host waits 20 s for one).
pub const NO_CONSOLE_AFTER: Duration = Duration::from_secs(25);

/// How long a call may go without lume-link showing it (a request it skipped) before it counts
/// as the other console gone.
pub const UNSEEN_AFTER: Duration = Duration::from_secs(5);

/// The sheets of the call, drawn by lume-menu in the Lume menu (menu.rs).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Sheet {
    /// the invitation went out: Cancel
    Waiting,
    /// declined, nobody answered: Call again over OK, the focus on OK
    Refused,
    Busy,
    NoMode,
    /// the consoles have different BIOS files, or core options, for a match that needs them equal
    OtherBios,
    OtherOptions,
    /// the copy of the save before the call (6.2) found the card full
    CardFull,
    CopyFail,
    /// the other console went away (or lume-link did not take the call)
    Lost,
    /// looking for a console on the direct cable; `power`: this console gives the cable VBUS
    Search { power: bool },
    NotFound,
    /// another console invites over this game: Accept over Decline, the focus on Decline
    /// (run/invited.rs)
    Invited,
}

/// An invitation of another console waiting for this one's answer.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Invitation {
    pub invite: u32,
    /// who invites, as the screens name it
    pub other: String,
    /// the game it invites to
    pub title: String,
}

/// The invitation in lume-link's state that the player must answer: another console's, never
/// an automatic one (5.5: lume-link answers those).
pub fn invitation(st: Option<&LinkState>) -> Option<Invitation> {
    let s = st.filter(|s| s.phase == Phase::Invite)?;
    let p = s.play.as_ref().filter(|p| !p.auto && p.from != s.me)?;
    Some(Invitation { invite: p.invite, other: s.other_model(Some(p.from)).unwrap_or_default(), title: p.offer.title.clone() })
}

/// The menu line of the call, when the game can link.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum CallRow {
    /// "Call another console", with the other console's model as its value
    Call(String),
    /// "Look for another console" (no session; a game that links by cable)
    Find,
}

/// What the running game offers for a call: the catalog's link modes of its core for its system.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct CallGame {
    pub system: String,
    pub core: String,
    /// the content's path (the ROM)
    pub rom: PathBuf,
    /// the path of the launch file (`path=`), the game of the match lines
    pub path: String,
    pub title: String,
    /// a mode with `how = "netpacket"` and no RetroArch setting of its own: RetroArch hosts in
    /// the running game. With settings (MSX, neogeo-pocket-core 4.4) the game reopens with them
    pub in_place: bool,
    /// a mode that links by cable (`netpacket` or `core_options`): the search line
    pub cable: bool,
}

impl CallGame {
    /// None for a game without a link mode in the catalog.
    pub fn of(catalog: &Catalog, system: &str, core: &str, rom: &Path, path: &str, title: &str) -> Option<CallGame> {
        let modes = catalog.link_modes(system, core);
        if modes.is_empty() {
            return None;
        }
        let in_place = modes.iter().any(|m| m.in_running_game());
        let cable = modes.iter().any(|m| crate::linkrun::links_by_itself(m));
        Some(CallGame { system: system.into(), core: core.into(), rom: rom.into(), path: path.into(), title: title.into(), in_place, cable })
    }

    /// The offer of the call and its port: only the modes that begin in the running game, with the
    /// port its RetroArch hosts on, for a game that hosts in place; every mode and no port otherwise.
    pub fn offer(&self, catalog: &Catalog, dirs: &Dirs) -> Option<(Offer, Option<u16>)> {
        let keep = |m: &lume_core::catalog::LinkMode| !self.in_place || m.in_running_game();
        let o = lume_core::linkmatch::offer_of(catalog, &self.system, &self.core, &self.rom, dirs, &self.title, keep)?;
        Some((o, self.in_place.then_some(crate::linkrun::STANDBY_PORT)))
    }
}

/// The other console of the session as the screens name it (its model).
pub fn other_of(st: &LinkState) -> String {
    st.other_model(None).unwrap_or_default()
}

/// The menu line for the moment: "Call another console" in a session with another console (or
/// while this console's call goes on), "Look for another console" with no session for a game
/// that links by cable; none for a game without a link mode, or with lume-link in another phase.
pub fn row(game: Option<&CallGame>, st: Option<&LinkState>, calling: bool) -> Option<CallRow> {
    game?;
    match st {
        Some(s) if s.phase == Phase::Session && s.others().next().is_some() => Some(CallRow::Call(other_of(s))),
        Some(s) if calling && matches!(s.phase, Phase::Invite | Phase::Starting) => Some(CallRow::Call(other_of(s))),
        // one way to play for every link mode (user, 2026-12-21): the search too
        None => Some(CallRow::Find),
        Some(s) if s.phase == Phase::Search => Some(CallRow::Find),
        _ => None,
    }
}

/// What lume-run does for the call.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Step {
    /// the call ended without a match: its sheet (None: cancelled here, nothing to show)
    Ended(Option<Sheet>),
    /// accepted, a netpacket game: the menu closes and RetroArch hosts in the running game
    HostInPlace { invite: u32 },
    /// accepted, the save copied before the call: `ready` to lume-link
    Ready { invite: u32 },
    /// the game saves a state and opens again in the match (`link=` value), from that state
    Reopen { invite: u32, link: String },
    /// the match began with the game hosting in place: the notice, the rules of a match (D8)
    Linked { other: String },
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Stage {
    Asked,
    Accepted,
    Reopening,
    Matched,
}

/// One call of this console, followed through lume-link's state; each step comes once.
#[derive(Debug, Clone)]
pub struct Call {
    pub invite: Option<u32>,
    pub in_place: bool,
    pub other: String,
    stage: Stage,
    ready_sent: bool,
}

impl Call {
    pub fn new(in_place: bool, other: &str) -> Call {
        Call { invite: None, in_place, other: other.into(), stage: Stage::Asked, ready_sent: false }
    }

    /// The match began and the game hosts in place: the end of the match is this console's.
    pub fn in_match(&self) -> bool {
        self.stage == Stage::Matched
    }

    /// The invitation to cancel: the one seen, else the one of this console in the state.
    pub fn cancel_invite(&self, st: Option<&LinkState>) -> Option<u32> {
        self.invite.or_else(|| st.and_then(|s| s.play.as_ref().filter(|p| p.from == s.me && !p.auto).map(|p| p.invite)))
    }

    /// One look at lume-link's state. `fresh`: the state file changed since the call (an older
    /// `session` with the reason of an earlier invitation is not this call's end); `waited`:
    /// how long the call has gone without lume-link showing it.
    pub fn observe(&mut self, st: Option<&LinkState>, fresh: bool, waited: Duration, game: &CallGame) -> Vec<Step> {
        // the match is the watch's from here (linkrun::Watch), or the reopened game's
        if matches!(self.stage, Stage::Matched | Stage::Reopening) {
            return Vec::new();
        }
        let Some(s) = st else { return self.end(Some(Sheet::Lost)) };
        if !matches!(s.phase, Phase::Session | Phase::Invite | Phase::Starting | Phase::Match) {
            return self.end(Some(Sheet::Lost));
        }
        if let Some(m) = s.other_model(None) {
            if self.other.is_empty() {
                self.other = m;
            }
        }
        let ours = s.play.as_ref().filter(|p| !p.auto && (Some(p.invite) == self.invite || (self.invite.is_none() && p.from == s.me)));
        let mut out = Vec::new();
        match (s.phase, ours) {
            (Phase::Invite, Some(p)) => self.invite = Some(p.invite),
            (Phase::Starting, Some(p)) => {
                self.invite = Some(p.invite);
                if self.stage == Stage::Asked {
                    self.stage = Stage::Accepted;
                    if self.in_place {
                        // lume-link counts the host ready and serving already (the port of the
                        // invitation): only RetroArch has to host
                        out.push(Step::HostInPlace { invite: p.invite });
                    }
                }
                if !self.in_place && !self.ready_sent {
                    self.ready_sent = true;
                    out.push(Step::Ready { invite: p.invite });
                }
                // the center hosts an invitation without a port: it reopens as the server
                if !self.in_place && self.stage == Stage::Accepted {
                    if let Some(m) = MatchInput::to_serve(s, &game.system, &game.core, &game.path, MATCH_PORT) {
                        self.stage = Stage::Reopening;
                        out.push(Step::Reopen { invite: p.invite, link: m.launch_value() });
                    }
                }
            }
            (Phase::Match, Some(p)) => {
                self.invite = Some(p.invite);
                if self.in_place {
                    // the start may pass between two looks (lume-link counts the caller ready
                    // and serving already): RetroArch still has to host
                    if self.stage == Stage::Asked {
                        out.push(Step::HostInPlace { invite: p.invite });
                    }
                    self.stage = Stage::Matched;
                    out.push(Step::Linked { other: self.other.clone() });
                } else if self.stage != Stage::Reopening {
                    if !self.ready_sent {
                        self.ready_sent = true;
                        out.push(Step::Ready { invite: p.invite });
                    }
                    match MatchInput::from_state(s, &game.system, &game.core, &game.path) {
                        Some(m) => {
                            self.stage = Stage::Reopening;
                            out.push(Step::Reopen { invite: p.invite, link: m.launch_value() });
                        }
                        None => return self.end(Some(Sheet::NoMode)),
                    }
                }
            }
            (Phase::Session, _) if s.play.is_none() => {
                // this call's end: lume-link showed it, or rewrote its state since the call
                if self.invite.is_some() || fresh {
                    return self.end((s.reason != Some(Reason::Cancelled)).then_some(sheet_of(s.reason)));
                }
                if waited >= UNSEEN_AFTER {
                    return self.end(Some(Sheet::Lost));
                }
            }
            // another console's invitation crossed this one: lume-link answered it busy
            _ => {
                if self.invite.is_none() && waited >= UNSEEN_AFTER {
                    return self.end(Some(Sheet::Busy));
                }
            }
        }
        out
    }

    fn end(&mut self, sheet: Option<Sheet>) -> Vec<Step> {
        self.stage = Stage::Matched;
        vec![Step::Ended(sheet)]
    }
}

/// The sheet of how an invitation of this console ended (the launcher's, 5.2).
pub fn sheet_of(reason: Option<Reason>) -> Sheet {
    match reason {
        Some(Reason::NoMode | Reason::CoreVersion) => Sheet::NoMode,
        Some(Reason::Bios) => Sheet::OtherBios,
        Some(Reason::Options) => Sheet::OtherOptions,
        Some(Reason::Busy | Reason::Full) => Sheet::Busy,
        Some(Reason::LinkLost) => Sheet::Lost,
        _ => Sheet::Refused,
    }
}

/// The search asked from the menu: the flag for usb-gadget (overwritten by a new search).
pub fn ask_search(runtime: &Path, pid: i32) -> std::io::Result<()> {
    lume_core::signals::ask_search(runtime, pid)
}

/// The flag goes when the search ends here (usb-gadget removes it once read).
pub fn end_search(runtime: &Path) {
    lume_core::signals::end_search(runtime)
}

/// This console gives the cable VBUS (the R36S: a USB role switch); the GA36 does not (P-54).
pub fn has_role_switch() -> bool {
    lume_core::usb::powers_cable(&lume_core::usb::role_class())
}

#[cfg(test)]
mod tests {
    use super::*;
    use lume_core::link::{Console, Member, Mode, Play, Start};
    use lume_core::signals::SEARCH_FLAG;

    fn game(in_place: bool) -> CallGame {
        CallGame { system: "gba".into(), core: "pk".into(), rom: "/r/a.gba".into(), path: "a.gba".into(), title: "A".into(), in_place, cable: true }
    }

    type TestPlay<'a> = Option<(u32, u8, Option<(&'a [u8], &'a str)>)>;

    fn st(phase: Phase, me: u8, play: TestPlay, reason: Option<Reason>) -> LinkState {
        let c = |m: &str| Console { name: format!("Lume {m}"), model: m.into(), build: "1".into(), arch: String::new() };
        let offer = Offer { system: "gba".into(), core: "pk".into(), core_version: "1".into(), modes: vec![Mode { id: "wireless".into(), max: 2 }], game: "ABCD".into(), title: "A".into(), no_game: false, bios: String::new(), options: String::new() };
        LinkState {
            me,
            pid: 9,
            session: "s".into(),
            members: vec![Member { n: 1, console: c("r36s") }, Member { n: 2, console: c("ga36") }],
            play: play.map(|(invite, from, start)| Play {
                invite,
                from,
                offer: offer.clone(),
                start: start.map(|(p, server)| Start { mode: "wireless".into(), players: p.to_vec(), server: server.parse().unwrap() }),
                auto: false,
            }),
            reason,
            ..LinkState::new(phase)
        }
    }

    const W: Duration = Duration::ZERO;

    #[test]
    fn the_line_follows_the_session_the_cable_and_the_mode() {
        let s = st(Phase::Session, 2, None, None);
        assert_eq!(row(Some(&game(true)), Some(&s), false), Some(CallRow::Call("R36S".into())));
        // no mode in the catalog: never a line
        assert_eq!(row(None, Some(&s), false), None);
        // no cable (no lume-link): the search of a game that links by cable, none for another
        assert_eq!(row(Some(&game(true)), None, false), Some(CallRow::Find));
        // one way to play (user, 2026-12-21): a two-pad game (netplay) looks on the cable too
        let pads = CallGame { cable: false, in_place: false, ..game(false) };
        assert_eq!(row(Some(&pads), None, false), Some(CallRow::Find));
        assert_eq!(row(Some(&game(true)), Some(&st(Phase::Search, 0, None, None)), false), Some(CallRow::Find));
        // a match, another invitation: none; this console's call keeps its line
        let inv = st(Phase::Invite, 2, Some((7, 1, None)), None);
        assert_eq!(row(Some(&game(true)), Some(&inv), false), None);
        assert_eq!(row(Some(&game(true)), Some(&inv), true), Some(CallRow::Call("R36S".into())));
        assert_eq!(row(Some(&game(true)), Some(&st(Phase::Match, 2, Some((7, 1, None)), None)), false), None);
        assert_eq!(row(Some(&game(true)), Some(&st(Phase::Version, 0, None, None)), false), None);
    }

    #[test]
    fn a_netpacket_game_hosts_in_place_and_tells_the_match() {
        let g = game(true);
        let mut c = Call::new(true, "R36S");
        // lume-link has not written the invitation yet: the old session is not its end
        assert!(c.observe(Some(&st(Phase::Session, 2, None, Some(Reason::Busy))), false, W, &g).is_empty());
        assert!(c.observe(Some(&st(Phase::Invite, 2, Some((33554433, 2, None)), None)), true, W, &g).is_empty());
        assert_eq!(c.invite, Some(33554433));
        // accepted: the host hosts in the running game (ready and serving are lume-link's)
        let starting = st(Phase::Starting, 2, Some((33554433, 2, None)), None);
        assert_eq!(c.observe(Some(&starting), true, W, &g), [Step::HostInPlace { invite: 33554433 }]);
        assert!(c.observe(Some(&starting), true, W, &g).is_empty(), "once");
        let m = st(Phase::Match, 2, Some((33554433, 2, Some((&[2, 1], "10.55.8.213:55435")))), None);
        assert_eq!(c.observe(Some(&m), true, W, &g), [Step::Linked { other: "R36S".into() }]);
        assert!(c.in_match());
        // from there the watch of the match (linkrun::Watch) follows it
        assert!(c.observe(None, true, W, &g).is_empty());
    }

    #[test]
    fn a_match_seen_without_its_start_still_hosts() {
        // the user's test of 2026-12-24: accept and match within one second, the start never
        // seen, and RetroArch did not host
        let g = game(true);
        let mut c = Call::new(true, "GA36");
        assert!(c.observe(Some(&st(Phase::Invite, 1, Some((16777217, 1, None)), None)), true, W, &g).is_empty());
        let m = st(Phase::Match, 1, Some((16777217, 1, Some((&[1, 2], "10.55.8.214:55435")))), None);
        assert_eq!(c.observe(Some(&m), true, W, &g), [Step::HostInPlace { invite: 16777217 }, Step::Linked { other: "GA36".into() }]);
        assert!(c.observe(Some(&m), true, W, &g).is_empty());
    }

    #[test]
    fn only_another_consoles_open_invitation_is_asked() {
        let s = st(Phase::Invite, 2, Some((16777217, 1, None)), None);
        assert_eq!(invitation(Some(&s)), Some(Invitation { invite: 16777217, other: "R36S".into(), title: "A".into() }));
        assert_eq!(invitation(Some(&st(Phase::Invite, 1, Some((16777217, 1, None)), None))), None, "its own");
        assert_eq!(invitation(Some(&st(Phase::Starting, 2, Some((16777217, 1, None)), None))), None);
        assert_eq!(invitation(None), None);
        let mut auto = s;
        auto.play.as_mut().unwrap().auto = true;
        assert_eq!(invitation(Some(&auto)), None);
    }

    #[test]
    fn the_center_of_another_way_reopens_as_the_server_and_a_member_at_the_match() {
        let g = CallGame { in_place: false, ..game(false) };
        // the center: starting with the server at port 0 and itself first
        let mut c = Call::new(false, "GA36");
        let starting = st(Phase::Starting, 1, Some((16777217, 1, Some((&[1, 2], "10.55.0.202:0")))), None);
        assert_eq!(
            c.observe(Some(&starting), true, W, &g),
            [Step::Ready { invite: 16777217 }, Step::Reopen { invite: 16777217, link: "center 10.55.0.202:55435 wireless".into() }]
        );
        assert!(c.observe(Some(&starting), true, W, &g).is_empty(), "once");
        // a member: ready at the start, the reopen when the match starts, as a member
        let mut c = Call::new(false, "R36S");
        let starting = st(Phase::Starting, 2, Some((33554434, 2, None)), None);
        assert_eq!(c.observe(Some(&starting), true, W, &g), [Step::Ready { invite: 33554434 }]);
        let m = st(Phase::Match, 2, Some((33554434, 2, Some((&[1, 2], "10.55.8.213:55435")))), None);
        assert_eq!(c.observe(Some(&m), true, W, &g), [Step::Reopen { invite: 33554434, link: "member 10.55.8.213:55435 wireless".into() }]);
        assert!(c.observe(Some(&m), true, W, &g).is_empty());
    }

    #[test]
    fn refused_timeout_busy_no_mode_and_cancel_end_the_call_with_their_sheets() {
        let g = game(true);
        for (reason, sheet) in [
            (Some(Reason::Refused), Some(Sheet::Refused)),
            (Some(Reason::Timeout), Some(Sheet::Refused)),
            (Some(Reason::Busy), Some(Sheet::Busy)),
            (Some(Reason::Full), Some(Sheet::Busy)),
            (Some(Reason::NoMode), Some(Sheet::NoMode)),
            (Some(Reason::CoreVersion), Some(Sheet::NoMode)),
            (Some(Reason::Bios), Some(Sheet::OtherBios)),
            (Some(Reason::Options), Some(Sheet::OtherOptions)),
            (Some(Reason::LinkLost), Some(Sheet::Lost)),
            (Some(Reason::Cancelled), None),
        ] {
            let mut c = Call::new(true, "R36S");
            c.observe(Some(&st(Phase::Invite, 2, Some((5, 2, None)), None)), true, W, &g);
            assert_eq!(c.observe(Some(&st(Phase::Session, 2, None, reason)), true, W, &g), [Step::Ended(sheet)], "{reason:?}");
        }
        // an answer faster than a look: the state changed since the call, with its reason
        let mut c = Call::new(true, "R36S");
        assert_eq!(c.observe(Some(&st(Phase::Session, 2, None, Some(Reason::Busy))), true, W, &g), [Step::Ended(Some(Sheet::Busy))]);
        // lume-link never showed it (a request it skipped): gone after UNSEEN_AFTER
        let mut c = Call::new(true, "R36S");
        assert!(c.observe(Some(&st(Phase::Session, 2, None, None)), false, Duration::from_secs(1), &g).is_empty());
        assert_eq!(c.observe(Some(&st(Phase::Session, 2, None, None)), false, UNSEEN_AFTER, &g), [Step::Ended(Some(Sheet::Lost))]);
        // the cable went
        let mut c = Call::new(true, "R36S");
        assert_eq!(c.observe(None, true, W, &g), [Step::Ended(Some(Sheet::Lost))]);
        assert!(c.observe(None, true, W, &g).is_empty(), "once");
        let mut c = Call::new(true, "R36S");
        assert_eq!(c.observe(Some(&st(Phase::Search, 0, None, None)), true, W, &g), [Step::Ended(Some(Sheet::Lost))]);
        // the cancel names the invitation, seen or in the state
        let c = Call::new(true, "R36S");
        assert_eq!(c.cancel_invite(Some(&st(Phase::Invite, 2, Some((9, 2, None)), None))), Some(9));
        assert_eq!(c.cancel_invite(Some(&st(Phase::Invite, 2, Some((9, 1, None)), None))), None, "another console's");
    }

    #[test]
    fn the_game_of_the_call_comes_from_the_catalog() {
        let cat = Catalog::parse(r#"{"schema":3,"systems":[],"cores":{
            "pk":{"package":"p","file":"pk_libretro.so","link":[{"id":"wireless","max":4,"how":"netpacket","same":["core_version"]},{"id":"pads","max":2,"how":"input","same":["core_version"]}]},
            "gb":{"package":"g","file":"gb_libretro.so","link":[{"id":"cable","max":2,"how":"core_options","same":["core_version"]}]},
            "sn":{"package":"s","file":"sn_libretro.so","link":[{"id":"pads","max":2,"how":"input","same":["core_version","game"]}]},
            "no":{"package":"n","file":"no_libretro.so"}}}"#)
        .unwrap();
        let of = |core: &str| CallGame::of(&cat, "x", core, Path::new("/r/a.x"), "a.x", "A").map(|g| (g.in_place, g.cable));
        assert_eq!(of("pk"), Some((true, true)));
        assert_eq!(of("gb"), Some((false, true)));
        assert_eq!(of("sn"), Some((false, false)));
        assert_eq!(of("no"), None, "a game without a link mode has no line");
        // the offer of a game that hosts in place keeps its netpacket modes, with the port
        let g = CallGame::of(&cat, "gba", "pk", Path::new("/r/a.gba"), "a.gba", "A").unwrap();
        let (o, port) = g.offer(&cat, &none()).unwrap();
        assert_eq!((o.modes.len(), o.modes[0].id.as_str(), port), (1, "wireless", Some(55435)));
        let g = CallGame::of(&cat, "gb", "gb", Path::new("/r/a.gb"), "a.gb", "A").unwrap();
        assert_eq!(g.offer(&cat, &none()).unwrap().1, None);
    }

    fn none() -> Dirs {
        let p = PathBuf::from("/none");
        Dirs { info: p.clone(), bios: p.clone(), config: p }
    }

    #[test]
    fn an_msx_call_reopens_the_game_and_a_cable_hosts_in_place() {
        // neogeo-pocket-core 4.4: the MSX match has settings RetroArch reads at its start
        let mut cat = Catalog::load(&lume_core::testdir::repo_catalog()).unwrap();
        let of = |cat: &Catalog, system: &str, core: &str| CallGame::of(cat, system, core, Path::new("/r/a.x"), "a.x", "A");
        assert_eq!(of(&cat, "msx", "bluemsx_lto_lume"), None, "paused: no line in the menu");
        assert_eq!(of(&cat, "ngp", "mednafen_ngp_lto_lume"), None);
        lume_core::testdir::unpause(&mut cat);
        for (system, core, port) in [("msx", "bluemsx_lto_lume", None), ("ngp", "mednafen_ngp_lto_lume", Some(55435)), ("wonderswan", "mednafen_wswan_lume", Some(55435))] {
            let g = of(&cat, system, core).unwrap();
            let (o, p) = g.offer(&cat, &none()).unwrap();
            assert_eq!((g.in_place, p, o.modes.len()), (port.is_some(), port, 1), "{system}");
        }
    }

    #[test]
    fn a_gba_call_from_the_menu_also_offers_the_single_pak_start() {
        // P-150: the console that calls from its running game hosts in place, so a console
        // without the game may join its single-pak start
        let cat = Catalog::load(&lume_core::testdir::repo_catalog()).unwrap();
        let g = CallGame::of(&cat, "gba", "gpsp_lume", Path::new("/r/a.gba"), "a.gba", "A").unwrap();
        let (o, port) = g.offer(&cat, &none()).unwrap();
        assert_eq!(o.modes.iter().map(|m| m.id.as_str()).collect::<Vec<_>>(), ["cable", "single-pak"]);
        assert_eq!(port, Some(55435));
    }

    #[test]
    fn the_search_flag_holds_the_games_pid() {
        let d = lume_core::testdir::TestDir::create("lume-linkcall");
        ask_search(&d, 4242).unwrap();
        assert_eq!(std::fs::read_to_string(d.join(SEARCH_FLAG)).unwrap(), "4242\n");
        end_search(&d);
        assert!(!d.join(SEARCH_FLAG).exists());
        let _ = std::fs::remove_dir_all(&d);
    }
}
