//! The games of the two cards in the launcher (second-card 2.3): the folders of the card a game is
//! on, and the lists changing under what is open when card 2 arrives, leaves or is scanned.

use std::path::PathBuf;
use std::sync::Arc;

use lume_core::catalog::Catalog;
use lume_core::gameid::Card;
use lume_core::options::{Effective, Options};
use lume_core::runner::Runner;

use super::{App, Overlay, Screen};
use crate::launch::{self, Dirs, Request, Slot};
use crate::library::{Card2Lists, GameRef, Library};
use crate::state::State;
use crate::system::SystemAdapter;

impl<S: SystemAdapter> App<S> {
    /// The folders of the card the game is on.
    pub(super) fn dirs_of(&self, g: GameRef) -> Dirs {
        match (self.lib.card(g), self.lib.card2_root()) {
            (Card::Two, Some(root)) => Dirs { storage: root.to_path_buf(), cores: self.dirs.cores.clone() },
            _ => self.dirs.clone(),
        }
    }

    /// `system/lume` of the card the game is on.
    pub(super) fn lume_of(&self, g: GameRef) -> PathBuf {
        self.dirs_of(g).storage.join("system/lume")
    }

    /// The options a game is resolved with: its own from its card, the console's from card 1.
    pub(super) fn options_of(&self, g: GameRef) -> Options {
        Options::of_card(&self.card, self.lume_of(g))
    }

    pub(super) fn rom_of(&self, g: GameRef) -> PathBuf {
        self.dirs_of(g).rom(&self.lib.systems[g.sys].id, self.lib.path(g))
    }

    /// The request that opens the game: always with its card and that card's folders, so a game of
    /// card 2 is never opened as the one of the same name on card 1.
    pub(super) fn request(&self, g: GameRef, runner: &Runner, eff: &Effective, slot: Option<Slot>) -> Request {
        let id = &self.lib.systems[g.sys].id;
        let mut req = launch::game(&self.dirs_of(g), &self.catalog, runner, id, self.lib.path(g), eff, slot);
        req.card = self.lib.card(g);
        req
    }

    /// What the thread that follows card 2 needs: the folder of lume-card and the catalog.
    pub fn card2_source(&self) -> (PathBuf, Catalog) {
        (self.card_run.clone(), self.catalog.clone())
    }

    /// The lists of card 2 now (None: it is not in use). True when they changed.
    pub(super) fn set_card2(&mut self, lists: Option<Arc<Card2Lists>>) -> bool {
        if self.lib.card2() == lists.as_ref() {
            return false;
        }
        let arrived = lists.is_some();
        self.change_library(|lib, catalog| lib.set_card2(lists, catalog));
        if arrived {
            if let Some(st) = self.pending_state.take() {
                self.restore(&st);
            }
        }
        true
    }

    /// The saved state is on something card 1 does not have: kept until card 2 is read, or until
    /// the user moves.
    pub(super) fn needs_card2(&self, st: &State) -> bool {
        let lost_list = st.screen == "grid" && (self.grid.is_none() || st.game_card == Card::Two);
        lost_list || (st.dock.starts_with("sys:") && !self.dock.iter().any(|d| self.dock_id(*d) == st.dock))
    }

    /// Changes the lists and puts everything open back on the same games: the screen, the menu or
    /// list of a game, the games of an invitation. What was open on a game that is gone closes.
    pub(super) fn change_library(&mut self, change: impl FnOnce(&mut Library, &Catalog)) {
        let st = self.current_state();
        let key = |g: &GameRef| self.lib.key(*g);
        let game = match &self.overlay {
            Some(Overlay::Menu { game: Some(g), .. } | Overlay::Copies { game: g, .. }) => Some(key(g)),
            Some(Overlay::Slots(l)) => Some(key(&l.game)),
            _ => None,
        };
        let console = match &self.overlay {
            Some(Overlay::Menu { sys, .. }) => Some(self.lib.systems[*sys].id.clone()),
            _ => None,
        };
        let picks: Vec<_> = self.link_picked().iter().map(key).collect();
        let leaving = self.leaving.as_ref().and_then(|(_, g)| g.as_ref()).map(key);

        change(&mut self.lib, &self.catalog);
        for (t, _) in self.thumbs.drain() {
            self.free_list.push(t);
        }
        self.build_dock();
        self.grid = None;
        self.restore(&st);
        if self.grid.is_none() && self.screen == Screen::Grid {
            // the console of the list has no game any more
            self.screen = Screen::Dock;
        }

        let at = game.as_ref().and_then(|k| self.lib.find_key(k));
        let sys = console.and_then(|id| self.lib.system_index(&id));
        let keep = match (&mut self.overlay, at, sys) {
            (Some(Overlay::Menu { sys: s, game: None, .. }), _, Some(sys)) => {
                *s = sys;
                true
            }
            (Some(Overlay::Menu { sys, game: Some(g), .. }), Some(at), _) => {
                (*sys, *g) = (at.sys, at);
                true
            }
            (Some(Overlay::Copies { game, .. }), Some(at), _) => {
                *game = at;
                true
            }
            (Some(Overlay::Slots(l)), Some(at), _) => {
                l.game = at;
                true
            }
            (Some(Overlay::Menu { .. } | Overlay::Copies { .. } | Overlay::Slots(_)), _, _) => false,
            (Some(Overlay::Keyboard { .. }), _, _) => self.grid.is_some(),
            _ => true,
        };
        if !keep {
            self.overlay = None;
        }
        let picks = picks.iter().filter_map(|k| self.lib.find_key(k)).collect();
        self.link_repick(picks);
        if let Some((_, g)) = self.leaving.as_mut() {
            *g = leaving.and_then(|k| self.lib.find_key(&k));
        }
    }
}
