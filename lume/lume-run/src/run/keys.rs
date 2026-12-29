//! The Controls screen of the Lume menu (msx-core 5.3): the key of each button, for the open game.
//! The screens are lume_core::keyscreen, the files lume_core::keymap; here, which games have them
//! and the reading of the game, which may take longer than a press should.

use std::path::PathBuf;
use std::sync::mpsc::{channel, Receiver, TryRecvError};
use std::time::Duration;

use lume_core::catalog::Catalog;
use lume_core::keymap::{readable, Files, Game, KeyMap, Map, Profile};
use lume_core::keyscreen::Screen;
use lume_core::linkfit;
use lume_core::paths::Root;

use crate::launch::Launch;
use crate::{log, Overlay, Run};

/// The press waits this long for the game to be read; after it the screen opens when it is.
const AT_ONCE: Duration = Duration::from_millis(40);
/// How often the loop looks at a game still being read.
pub(crate) const LOOK_EVERY: Duration = Duration::from_millis(20);

/// The open game, when its system has a map of keys.
pub(crate) struct Controls {
    kind: KeyMap,
    core: String,
    rom: PathBuf,
    /// the card of the game: its keys and its core's options are there
    root: Root,
    /// the game as the files name it, read once, at the first opening of the screen
    game: Option<Game>,
    reading: Option<Receiver<Option<Game>>>,
}

impl Controls {
    /// Only the bluemsx cores read the files; a `.7z` has no line, since the code that the core
    /// gives it (the unpacked game's) is not known here and a choice would be lost.
    pub(crate) fn of(catalog: &Catalog, l: &Launch) -> Option<Controls> {
        let kind = catalog.system(&l.system)?.key_map?;
        let rom = PathBuf::from(l.argv.last()?);
        (l.runner == "retroarch" && l.core.starts_with("bluemsx") && readable(&rom)).then(|| Controls { kind, core: l.core.clone(), rom, root: l.root(), game: None, reading: None })
    }

    /// The game being read (the loop looks again soon).
    pub(crate) fn reading(&self) -> bool {
        self.reading.is_some()
    }

    fn start(&mut self) {
        let (tx, rx) = channel();
        let rom = self.rom.clone();
        std::thread::spawn(move || tx.send(Game::of(&rom)));
        self.reading = Some(rx);
    }

    /// The map of the game, from the files as they are now.
    fn map(&self, game: &Game) -> Map {
        let dirs = linkfit::Dirs::console().of(&self.root);
        let options = linkfit::options_folder(&dirs.info, &self.core).map(|f| linkfit::user_options(&dirs.config, dirs.start.as_deref(), &f, &self.rom));
        Map::load(self.kind, game, Profile::of_options(&options.unwrap_or_default()), &Files::of(&self.root))
    }
}

impl Run {
    /// A on "Controls": the screen now, or as soon as the game is read ([`Run::keys_look`]).
    pub(crate) fn keys_open(&self, ov: &mut Overlay) {
        let Some(c) = ov.controls.as_mut() else { return };
        if c.game.is_none() && c.reading.is_none() {
            c.start();
            if let Ok(game) = c.reading.as_ref().expect("just started").recv_timeout(AT_ONCE) {
                self.keys_read(ov, game);
                return;
            }
        }
        if let Some(game) = &c.game {
            let map = c.map(game);
            ov.menu.show_keys(Screen::new(map));
        }
    }

    /// The game was read while the menu stayed open: the screen, if the focus is still there.
    pub(crate) fn keys_look(&self, ov: &mut Overlay) {
        let game = match ov.controls.as_ref().and_then(|c| c.reading.as_ref()).map(|r| r.try_recv()) {
            Some(Ok(game)) => game,
            Some(Err(TryRecvError::Disconnected)) => None,
            _ => return,
        };
        let wanted = ov.menu.on_controls();
        self.keys_read(ov, game);
        if wanted {
            self.draw_menu(ov);
        }
    }

    fn keys_read(&self, ov: &mut Overlay, game: Option<Game>) {
        let Some(c) = ov.controls.as_mut() else { return };
        c.reading = None;
        c.game = game;
        let read = c.game.is_some();
        if !read {
            log("controls: the game's file could not be read: no code for its keys");
        }
        if !ov.menu.on_controls() {
            // the player went on while it was read: the next press opens it at once
        } else if read {
            self.keys_open(ov);
        } else {
            ov.menu.show_keys_unread();
        }
    }

    /// The change that the player made, on the card.
    pub(crate) fn keys_save(&self, ov: &mut Overlay) {
        match ov.menu.save_keys() {
            Ok(()) => log("controls: the keys of the game were saved"),
            Err(e) => log(&format!("controls: the keys of the game were not saved: {e}")),
        }
    }
}
