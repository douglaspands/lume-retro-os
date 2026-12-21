//! The harness the tests of the interface share (ui.rs, link.rs, bt.rs, shots.rs): the image's
//! catalog, runners and launcher data from the repository, a card indexed as lume-index does,
//! the launcher's paths on a card, a button press and a frame on the fake canvas. Each file
//! keeps the cards and the launchers of its own subject.

#![allow(dead_code)]

use std::collections::BTreeMap;
use std::path::{Path, PathBuf};

use lume_core::catalog::Catalog;
use lume_core::runner::Runner;
use lume_ui::app::{App, Ev, Paths};
use lume_ui::canvas::FakeCanvas;
use lume_ui::input::Action;
use lume_ui::system::FakeSystem;

/// The root of the repository.
pub fn repo() -> PathBuf {
    lume_core::testdir::repo()
}

/// The image's catalog.
pub fn catalog() -> Catalog {
    Catalog::load(&lume_core::testdir::repo_catalog()).unwrap()
}

/// The image's runners.
pub fn runners() -> BTreeMap<String, Runner> {
    lume_core::runner::load(&[lume_core::testdir::repo_runners()], false).0
}

/// The indexes of the card under `root` (its `storage/roms`), as lume-index writes them.
pub fn index(root: &Path, catalog: &Catalog) {
    let ctx = lume_index::Ctx { storage: root.join("storage"), catalog: catalog.clone(), tile: lume_index::DEFAULT_TILE };
    for (_, r) in lume_index::update_all(&ctx, &[], false, |_, _, _| {}) {
        r.unwrap();
    }
}

/// The launcher's paths on the card under `root`, with the image's data; the runtime folder
/// is made.
pub fn paths(root: &Path) -> Paths {
    let p = Paths {
        storage: root.join("storage"),
        share: lume_core::testdir::repo_share(),
        cores: "/usr/lib/libretro".into(),
        runtime: root.join("run"),
        ra_cfg: root.join("home/.config/retroarch/retroarch.cfg"),
    };
    std::fs::create_dir_all(&p.runtime).unwrap();
    p
}

/// The texts of the launcher in `lang`.
pub fn texts(lang: &str) -> lume_ui::i18n::Texts {
    lume_ui::i18n::Texts::load(&lume_core::testdir::repo_share().join("i18n"), lang)
}

pub fn press(a: &mut App<FakeSystem>, act: Action) {
    a.handle(Ev::Input(act, false));
}

/// One frame on a new 640x480 fake canvas.
pub fn draw(a: &mut App<FakeSystem>) -> FakeCanvas {
    let mut cv = FakeCanvas::new(640, 480);
    a.draw(&mut cv);
    cv
}

/// The card's folder under the system temp folder, for a test that builds its own card.
pub fn temp_root(label: &str) -> PathBuf {
    std::env::temp_dir().join(format!("{label}-{}", std::process::id()))
}
