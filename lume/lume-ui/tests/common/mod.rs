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

/// The launcher's paths on the card under `root`, with the image's data (or the test's own, in its
/// `share`); the runtime folder is made.
pub fn paths(root: &Path) -> Paths {
    let own = root.join("share");
    let p = Paths {
        storage: root.join("storage"),
        storage2: root.join("storage2"),
        share: if own.is_dir() { own } else { lume_core::testdir::repo_share() },
        cores: "/usr/lib/libretro".into(),
        runtime: root.join("run"),
        ra_cfg: root.join("home/.config/retroarch/retroarch.cfg"),
    };
    std::fs::create_dir_all(&p.runtime).unwrap();
    p
}

/// A game of a board that MAME 2003-Plus runs better, from the image's own table: its romset and
/// the CRCs its archive needs (emulator-code-tuning 8.8). The launcher of `root` gets that table.
pub fn board_game(root: &Path) -> (String, Vec<u32>) {
    let share = root.join("share");
    std::fs::create_dir_all(&share).unwrap();
    for e in std::fs::read_dir(lume_core::testdir::repo_share()).unwrap().flatten() {
        std::os::unix::fs::symlink(e.path(), share.join(e.file_name())).unwrap();
    }
    let image = repo().join("aports/lume-games/files/usr/share/lume").join(lume_core::romsets::FILE);
    let table = std::fs::read_to_string(&image).unwrap();
    std::fs::write(share.join(lume_core::romsets::FILE), &table).unwrap();
    let line = table.lines().find(|l| !l.starts_with('#') && l.contains("\tm - ")).expect("a game with no parent");
    let (name, board) = (line.split('\t').next().unwrap(), line.split("\tm - ").nth(1).unwrap());
    (name.to_string(), board.split(' ').map(|w| u32::from_str_radix(w, 16).unwrap()).collect())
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

/// The folder for the pictures of a test that draws them to look at (LUME_SHOTS); None: it draws
/// nothing. They need the fonts too (LUME_FONT, LUME_FONT_MEDIUM, LUME_FONT_BOLD).
pub fn shots_dir() -> Option<PathBuf> {
    std::env::var_os("LUME_SHOTS").map(PathBuf::from)
}

/// The launcher's real drawing in software, saved as PNG. One for the whole life of an [`App`]:
/// the covers it keeps are textures of this canvas.
#[cfg(feature = "sdl")]
pub struct Eye {
    canvas: lume_ui::sdl::SdlCanvas<sdl3::surface::Surface<'static>>,
    dir: PathBuf,
}

#[cfg(feature = "sdl")]
impl Eye {
    pub fn new(dir: &Path) -> Eye {
        use lume_ui::font::Font;
        std::fs::create_dir_all(dir).unwrap();
        let canvas = sdl3::surface::Surface::new(640, 480, sdl3::pixels::PixelFormat::XRGB8888).unwrap().into_canvas().unwrap();
        let creator = canvas.texture_creator();
        let font = Font::bundled().expect("LUME_FONT");
        Eye { canvas: lume_ui::sdl::SdlCanvas::new(canvas, creator, font).with_faces(Font::bundled_medium(), Font::bundled_bold()), dir: dir.into() }
    }

    /// One frame, saved as `<name>.png`.
    pub fn shot(&mut self, a: &mut App<FakeSystem>, name: &str) {
        // let a running animation end
        while let Some(d) = a.wait().filter(|d| *d <= std::time::Duration::from_millis(40)) {
            std::thread::sleep(d);
            a.handle(Ev::Tick);
        }
        a.draw(&mut self.canvas);
        let surface = self.canvas.canvas.surface();
        let pitch = surface.pitch() as usize;
        let mut rgb = Vec::new();
        surface.with_lock(|px| {
            for row in px.chunks(pitch).take(480) {
                rgb.extend(row[..640 * 4].chunks(4).flat_map(|p| [p[2], p[1], p[0]]));
            }
        });
        image::save_buffer(self.dir.join(format!("{name}.png")), &rgb, 640, 480, image::ColorType::Rgb8).unwrap();
    }
}

/// The card in slot 2 under `root` (`storage2/roms`, the service in `run-card`): in use, scanned
/// and read, as the launcher gets it.
pub fn card2(root: &Path, catalog: &Catalog) -> Option<std::sync::Arc<lume_ui::library::Card2Lists>> {
    let (service, storage) = (root.join("run-card"), root.join("storage2"));
    std::fs::create_dir_all(&service).unwrap();
    std::fs::write(service.join("state"), "version 1\nslot2 ready\nslot2-id 3f9c0a17be52d846 1\npid 1\n").unwrap();
    let ctx = lume_index::Ctx { storage: storage.clone(), catalog: catalog.clone(), tile: lume_index::DEFAULT_TILE };
    for (_, r) in lume_index::card2::Card2::open(&service, ctx).unwrap().update(&[], false, |_, _, _| {}).unwrap() {
        r.unwrap();
    }
    lume_ui::library::Card2Lists::load(&service, &storage, catalog).map(std::sync::Arc::new)
}

/// The card's folder under the system temp folder, for a test that builds its own card.
pub fn temp_root(label: &str) -> PathBuf {
    std::env::temp_dir().join(format!("{label}-{}", std::process::id()))
}
