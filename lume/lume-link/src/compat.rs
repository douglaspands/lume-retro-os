//! Which link mode a match uses (lume-link D5): the core and its version are the same on every
//! console, and the mode is the first of the invitation that every player has, for as many
//! players, with what the mode asks to be equal (`same` in the catalog).
//!
//! P-150: a mode where only the host has the game (`content = "host"`, the GBA single-pak start)
//! takes players without a copy of the game (`no_game` in their offer); who invited hosts it, so
//! it must have the game. Any other mode needs the game on every console.

use lume_core::catalog::LinkMode;
use lume_core::link::{Mode, Offer, Reason};
use lume_core::linkmatch::UNKNOWN_GAME;

/// One console of the match: its offer and its CPU architecture.
pub struct Player<'a> {
    pub offer: &'a Offer,
    pub arch: &'a str,
}

/// What a mode of the catalog asks of the players.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Rule {
    /// what must be equal on every console (`same`)
    pub same: Vec<String>,
    /// only the host has the game (`content = "host"`)
    pub host_only: bool,
    /// the game is compared by its bytes: a game with no code is never the same
    pub content: bool,
    /// the prints of the BIOS files, and of the core options, must be told and equal
    pub bios: bool,
    pub options: bool,
}

/// What a mode of the catalog asks to be equal on every console, when the catalog does not
/// know it: everything.
pub const SAME_UNKNOWN: [&str; 3] = ["core_version", "game", "arch"];

impl Rule {
    /// What `mode` asks in an invitation to a game of `system`.
    pub fn of(mode: &LinkMode, system: &str) -> Rule {
        Rule {
            same: mode.same.clone(),
            host_only: mode.host_only(),
            content: mode.by_content(),
            bios: mode.bios_same.contains_key(system),
            options: !mode.options_same.is_empty(),
        }
    }

    /// A mode the catalog does not know: everything equal, every console with its game.
    pub fn unknown() -> Rule {
        Rule { same: SAME_UNKNOWN.map(String::from).to_vec(), host_only: false, content: false, bios: false, options: false }
    }
}

/// The mode of a match. `players[0]` is who invited; `rule(offer, mode)` is what the mode of
/// the catalog asks. `Full` when a mode would do with fewer players; `Bios` or `Options` when
/// only that keeps the games from a mode.
pub fn choose(players: &[Player], rule: impl Fn(&Offer, &str) -> Rule) -> Result<Mode, Reason> {
    let first = players.first().ok_or(Reason::NoMode)?.offer;
    if players.iter().any(|p| p.offer.core != first.core || p.offer.core_version != first.core_version) {
        return Err(Reason::CoreVersion);
    }
    let mut full = false;
    let mut other = None;
    for mode in &first.modes {
        // the smallest max of the mode among the players
        let Some(max) = players.iter().try_fold(mode.max, |max, p| p.offer.modes.iter().find(|m| m.id == mode.id).map(|m| max.min(m.max))) else {
            continue;
        };
        let rule = rule(first, &mode.id);
        // who invited hosts a mode where only the host has the game; in any other mode every
        // console opens its own copy
        if (rule.host_only && first.no_game) || (!rule.host_only && players.iter().any(|p| p.offer.no_game)) {
            continue;
        }
        let equal = |v: Vec<&str>| v.iter().all(|x| !x.is_empty() && *x == v[0]);
        if !rule.host_only && rule.same.iter().any(|s| s == "game") && !equal(players.iter().map(|p| p.offer.game.as_str()).collect()) {
            continue;
        }
        if rule.content && first.game == UNKNOWN_GAME {
            continue;
        }
        if rule.same.iter().any(|s| s == "arch") && !equal(players.iter().map(|p| p.arch).collect()) {
            continue;
        }
        if rule.bios && !equal(players.iter().map(|p| p.offer.bios.as_str()).collect()) {
            other = other.or(Some(Reason::Bios));
            continue;
        }
        if rule.options && !equal(players.iter().map(|p| p.offer.options.as_str()).collect()) {
            other = other.or(Some(Reason::Options));
            continue;
        }
        if players.len() > usize::from(max) {
            full = true;
            continue;
        }
        return Ok(Mode { id: mode.id.clone(), max });
    }
    Err(if full { Reason::Full } else { other.unwrap_or(Reason::NoMode) })
}

#[cfg(test)]
mod tests {
    use super::*;

    fn offer(core_version: &str, game: &str, modes: &[(&str, u8)]) -> Offer {
        Offer {
            system: "gba".into(),
            core: "gpsp_lume".into(),
            core_version: core_version.into(),
            modes: modes.iter().map(|(id, max)| Mode { id: (*id).into(), max: *max }).collect(),
            game: game.into(),
            title: "T".into(),
            no_game: false,
            bios: String::new(),
            options: String::new(),
        }
    }

    fn same_of(table: &'static [(&'static str, &'static [&'static str])]) -> impl Fn(&Offer, &str) -> Rule {
        move |_, id| {
            table.iter().find(|(m, _)| *m == id).map_or_else(Rule::unknown, |(m, s)| Rule { same: s.iter().map(|s| s.to_string()).collect(), host_only: *m == "single-pak", ..Rule::unknown() })
        }
    }

    const GBA: &[(&str, &[&str])] = &[("wireless", &["core_version"]), ("mul_poke", &["core_version"]), ("pads", &["core_version", "game", "arch"]), ("single-pak", &["core_version"])];

    fn p<'a>(offer: &'a Offer, arch: &'a str) -> Player<'a> {
        Player { offer, arch }
    }

    #[test]
    fn different_games_of_a_family_take_the_first_common_mode() {
        let a = offer("1", "AAAA", &[("wireless", 4), ("mul_poke", 2)]);
        let b = offer("1", "BBBB", &[("mul_poke", 2)]);
        // one of the two has only the cable: the cable on both
        assert_eq!(choose(&[p(&a, "armv7"), p(&b, "aarch64")], same_of(GBA)), Ok(Mode { id: "mul_poke".into(), max: 2 }));
        let c = offer("1", "CCCC", &[("wireless", 4), ("mul_poke", 2)]);
        assert_eq!(choose(&[p(&a, "armv7"), p(&c, "aarch64")], same_of(GBA)), Ok(Mode { id: "wireless".into(), max: 4 }));
    }

    #[test]
    fn the_core_and_its_version_must_match() {
        let a = offer("1", "AAAA", &[("wireless", 4)]);
        let b = offer("2", "AAAA", &[("wireless", 4)]);
        assert_eq!(choose(&[p(&a, "x"), p(&b, "x")], same_of(GBA)), Err(Reason::CoreVersion));
        let c = Offer { core: "mgba".into(), ..a.clone() };
        assert_eq!(choose(&[p(&a, "x"), p(&c, "x")], same_of(GBA)), Err(Reason::CoreVersion));
    }

    #[test]
    fn no_mode_in_common() {
        let a = offer("1", "AAAA", &[("wireless", 4)]);
        let b = offer("1", "BBBB", &[("mul_aw1", 2)]);
        assert_eq!(choose(&[p(&a, "x"), p(&b, "x")], same_of(GBA)), Err(Reason::NoMode));
    }

    #[test]
    fn same_game_and_same_arch_when_the_mode_asks() {
        let a = offer("1", "AAAA", &[("pads", 2)]);
        let b = offer("1", "BBBB", &[("pads", 2)]);
        assert_eq!(choose(&[p(&a, "armv7"), p(&b, "armv7")], same_of(GBA)), Err(Reason::NoMode));
        assert_eq!(choose(&[p(&a, "armv7"), p(&a, "aarch64")], same_of(GBA)), Err(Reason::NoMode));
        assert_eq!(choose(&[p(&a, ""), p(&a, "")], same_of(GBA)), Err(Reason::NoMode), "an architecture not told is not the same");
        assert_eq!(choose(&[p(&a, "armv7"), p(&a, "armv7")], same_of(GBA)), Ok(Mode { id: "pads".into(), max: 2 }));
        // a mode the catalog does not know asks for everything
        let u = offer("1", "AAAA", &[("new", 2)]);
        let v = offer("1", "BBBB", &[("new", 2)]);
        assert_eq!(choose(&[p(&u, "armv7"), p(&v, "armv7")], same_of(GBA)), Err(Reason::NoMode));
        assert!(choose(&[p(&u, "armv7"), p(&u, "armv7")], same_of(GBA)).is_ok());
    }

    /// The rule of the image's catalog, with no mode paused.
    fn image(offer: &Offer, id: &str) -> Rule {
        let mut cat = lume_core::catalog::Catalog::load(&lume_core::testdir::repo_catalog()).unwrap();
        lume_core::testdir::unpause(&mut cat);
        cat.link_modes(&offer.system, &offer.core).into_iter().find(|m| m.id == id).map_or_else(Rule::unknown, |m| Rule::of(m, &offer.system))
    }

    #[test]
    fn an_msx_match_needs_the_same_game_bios_and_options() {
        let msx = Offer { system: "msx".into(), core: "bluemsx_lto_lume".into(), bios: "b1".into(), options: "o1".into(), ..offer("1", "cbf43926-9", &[("pads", 2)]) };
        let pair = |a: &Offer, b: &Offer| choose(&[p(a, "armv7"), p(b, "aarch64")], image);
        assert_eq!(pair(&msx, &msx), Ok(Mode { id: "pads".into(), max: 2 }));
        let game = Offer { game: "00000000-9".into(), ..msx.clone() };
        let bios = Offer { bios: "b2".into(), ..msx.clone() };
        let options = Offer { options: "o2".into(), ..msx.clone() };
        assert_eq!(pair(&msx, &game), Err(Reason::NoMode));
        assert_eq!(pair(&msx, &bios), Err(Reason::Bios));
        assert_eq!(pair(&msx, &options), Err(Reason::Options));
        // the game first: another BIOS says nothing about another game
        assert_eq!(pair(&msx, &Offer { game: "x".into(), ..bios.clone() }), Err(Reason::NoMode));
        assert_eq!(pair(&msx, &Offer { core_version: "2".into(), ..bios }), Err(Reason::CoreVersion));
        // what is not told is not the same, even on both
        let silent = Offer { bios: String::new(), ..msx.clone() };
        assert_eq!(pair(&silent, &silent), Err(Reason::Bios));
        let unread = Offer { game: UNKNOWN_GAME.into(), ..msx.clone() };
        assert_eq!(pair(&unread, &unread), Err(Reason::NoMode));
        // ColecoVision, on the same core and with its own BIOS file
        let col = Offer { system: "colecovision".into(), ..msx.clone() };
        assert!(pair(&col, &col).is_ok());
        assert_eq!(pair(&col, &Offer { bios: "b2".into(), ..col.clone() }), Err(Reason::Bios));
    }

    #[test]
    fn a_neo_geo_pocket_links_with_a_color_one_and_any_game() {
        let ngp = Offer { system: "ngp".into(), core: "mednafen_ngp_lto_lume".into(), ..offer("1", UNKNOWN_GAME, &[("cable", 2)]) };
        let ngpc = Offer { system: "ngpc".into(), title: "Another".into(), ..ngp.clone() };
        for (a, b) in [(&ngp, &ngpc), (&ngpc, &ngp), (&ngp, &ngp)] {
            assert_eq!(choose(&[p(a, "armv7"), p(b, "aarch64")], image), Ok(Mode { id: "cable".into(), max: 2 }));
        }
        let old = Offer { core_version: "0".into(), ..ngpc };
        assert_eq!(choose(&[p(&ngp, "x"), p(&old, "x")], image), Err(Reason::CoreVersion));
    }

    #[test]
    fn three_players_in_a_mode_for_two_is_full() {
        let a = offer("1", "AAAA", &[("mul_poke", 2)]);
        let b = offer("1", "BBBB", &[("mul_poke", 2)]);
        assert_eq!(choose(&[p(&a, "x"), p(&b, "x"), p(&b, "x")], same_of(GBA)), Err(Reason::Full));
        // the smallest max of the players counts
        let w4 = offer("1", "AAAA", &[("wireless", 4)]);
        let w2 = offer("1", "BBBB", &[("wireless", 2)]);
        assert_eq!(choose(&[p(&w4, "x"), p(&w2, "x"), p(&w4, "x")], same_of(GBA)), Err(Reason::Full));
        assert_eq!(choose(&[p(&w4, "x"), p(&w4, "x"), p(&w4, "x")], same_of(GBA)), Ok(Mode { id: "wireless".into(), max: 4 }));
    }

    #[test]
    fn a_console_without_the_game_joins_only_the_single_pak_mode() {
        // P-150: who invited has the game and offers the cable first, then the single-pak start
        let host = offer("1", "AAAA", &[("wireless", 4), ("single-pak", 4)]);
        let none = Offer { no_game: true, ..offer("1", "AAAA", &[("single-pak", 4)]) };
        assert_eq!(choose(&[p(&host, "armv7"), p(&none, "aarch64")], same_of(GBA)), Ok(Mode { id: "single-pak".into(), max: 4 }));
        // with a copy of the game on both, the cable comes first
        let with = offer("1", "BBBB", &[("wireless", 4), ("single-pak", 4)]);
        assert_eq!(choose(&[p(&host, "x"), p(&with, "x")], same_of(GBA)), Ok(Mode { id: "wireless".into(), max: 4 }));
        // three: two without the game and one with it, in the single-pak start
        assert_eq!(choose(&[p(&host, "x"), p(&none, "x"), p(&with, "x")], same_of(GBA)), Ok(Mode { id: "single-pak".into(), max: 4 }));
        // a console without the game that says it has a mode needing it: never that mode
        let liar = Offer { no_game: true, ..offer("1", "AAAA", &[("wireless", 4)]) };
        assert_eq!(choose(&[p(&host, "x"), p(&liar, "x")], same_of(GBA)), Err(Reason::NoMode));
        // who invited hosts the single-pak start: it must have the game
        let inviter_none = Offer { no_game: true, ..host.clone() };
        assert_eq!(choose(&[p(&inviter_none, "x"), p(&with, "x")], same_of(GBA)), Err(Reason::NoMode));
        // the version still has to match
        let old = Offer { core_version: "0".into(), ..none.clone() };
        assert_eq!(choose(&[p(&host, "x"), p(&old, "x")], same_of(GBA)), Err(Reason::CoreVersion));
    }
}
