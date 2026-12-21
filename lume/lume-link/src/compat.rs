//! Which link mode a match uses (lume-link D5): the core and its version are the same on every
//! console, and the mode is the first of the invitation that every player has, for as many
//! players, with what the mode asks to be equal (`same` in the catalog).

use lume_core::link::{Mode, Offer, Reason};

/// One console of the match: its offer and its CPU architecture.
pub struct Player<'a> {
    pub offer: &'a Offer,
    pub arch: &'a str,
}

/// What a mode of the catalog asks to be equal on every console, when the catalog does not
/// know it: everything.
pub const SAME_UNKNOWN: [&str; 3] = ["core_version", "game", "arch"];

/// The mode of a match. `players[0]` is who invited; `same(offer, mode)` is the `same` of the
/// mode in the catalog. `Full` when a mode would do with fewer players.
pub fn choose(players: &[Player], same: impl Fn(&Offer, &str) -> Vec<String>) -> Result<Mode, Reason> {
    let first = players.first().ok_or(Reason::NoMode)?.offer;
    if players.iter().any(|p| p.offer.core != first.core || p.offer.core_version != first.core_version) {
        return Err(Reason::CoreVersion);
    }
    let mut full = false;
    for mode in &first.modes {
        // the smallest max of the mode among the players
        let Some(max) = players.iter().try_fold(mode.max, |max, p| p.offer.modes.iter().find(|m| m.id == mode.id).map(|m| max.min(m.max))) else {
            continue;
        };
        let same = same(first, &mode.id);
        let equal = |v: Vec<&str>| v.iter().all(|x| !x.is_empty() && *x == v[0]);
        if same.iter().any(|s| s == "game") && !equal(players.iter().map(|p| p.offer.game.as_str()).collect()) {
            continue;
        }
        if same.iter().any(|s| s == "arch") && !equal(players.iter().map(|p| p.arch).collect()) {
            continue;
        }
        if players.len() > usize::from(max) {
            full = true;
            continue;
        }
        return Ok(Mode { id: mode.id.clone(), max });
    }
    Err(if full { Reason::Full } else { Reason::NoMode })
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
        }
    }

    fn same_of(table: &'static [(&'static str, &'static [&'static str])]) -> impl Fn(&Offer, &str) -> Vec<String> {
        move |_, id| table.iter().find(|(m, _)| *m == id).map_or_else(|| SAME_UNKNOWN.map(String::from).to_vec(), |(_, s)| s.iter().map(|s| s.to_string()).collect())
    }

    const GBA: &[(&str, &[&str])] = &[("wireless", &["core_version"]), ("mul_poke", &["core_version"]), ("pads", &["core_version", "game", "arch"])];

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
}
