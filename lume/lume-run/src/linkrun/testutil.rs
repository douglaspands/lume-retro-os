//! What the tests of the linkrun modules share: the repository's catalog, a temporary folder
//! and the states of `lume-link` they feed the watchers.

use std::path::{Path, PathBuf};

use lume_core::catalog::Catalog;
use lume_core::link::{LinkState, Phase, Reason};

pub fn repo() -> PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR")).join("../..")
}

pub fn catalog() -> Catalog {
    Catalog::load(&repo().join("aports/lume-games/files/usr/share/lume/systems.json")).unwrap()
}

pub fn tmp(name: &str) -> lume_core::testdir::TestDir {
    lume_core::testdir::TestDir::create(&format!("lume-linkrun-{name}"))
}

/// An automatic GBA match between the R36S (1) and the GA36 (2), this console `me`.
pub fn auto_state(phase: Phase, me: u8, players: Option<(&[u8], &str)>) -> LinkState {
    use lume_core::link::{Console, Member, Mode, Offer, Play, Start};
    let c = |m: &str| Console { name: format!("Lume {m}"), model: m.into(), build: "1".into(), arch: String::new() };
    let offer = Offer { system: "gba".into(), core: "gpsp_lume".into(), core_version: "1".into(), modes: vec![Mode { id: "wireless".into(), max: 2 }], game: "ABCD".into(), title: "T".into(), no_game: false };
    let start = players.map(|(p, server)| Start { mode: "wireless".into(), players: p.to_vec(), server: server.parse().unwrap() });
    LinkState {
        me,
        pid: 40,
        session: "s".into(),
        members: vec![Member { n: 1, console: c("r36s") }, Member { n: 2, console: c("ga36") }],
        play: Some(Play { invite: 33554433, from: 2, offer, start, auto: true }),
        ..LinkState::new(phase)
    }
}

/// A session of the R36S (this console) and the GA36.
pub fn state(phase: Phase, reason: Option<Reason>) -> LinkState {
    use lume_core::link::{Console, Member};
    let c = |m: &str| Console { name: format!("Lume {m}"), model: m.into(), build: "1".into(), arch: String::new() };
    LinkState {
        me: 1,
        session: "s".into(),
        members: vec![Member { n: 1, console: c("r36s") }, Member { n: 2, console: c("ga36") }],
        reason,
        ..LinkState::new(phase)
    }
}
