//! The games of the two cards in the launcher (second-card 2.3): the folders of the card a game is
//! on, and the lists changing under what is open when card 2 arrives, leaves or is scanned.

use std::borrow::Cow;
use std::collections::BTreeMap;
use std::path::PathBuf;
use std::sync::Arc;
use std::time::Instant;

use lume_core::catalog::Catalog;
use lume_core::gameid::Card;
use lume_core::options::{Effective, Layer, Options};
use lume_core::runner::Runner;

use super::{App, DockItem, Overlay, Screen};
use crate::launch::{self, Request, Slot};
use crate::covers::Covers;
use crate::library::{alphabetical, Card2Lists, GameRef, Library, Thumb};
use crate::state::State;
use crate::system::SystemAdapter;

impl<S: SystemAdapter> App<S> {
    /// The options a game is resolved with: its own from its card, the console's from card 1.
    pub(super) fn options_of(&self, g: GameRef) -> Options {
        Options::of_card(&self.card, self.root_of(g).lume())
    }

    /// The options of the games of a console on a card. Card 2's come from memory: they were read with
    /// its lists, and again before and after each write.
    pub(super) fn own_options(&self, card: Card, id: &str) -> Cow<'_, BTreeMap<String, Layer>> {
        match card {
            Card::One => Cow::Owned(self.options.games(id)),
            Card::Two => self.card2_own.get(id).map(|(own, _)| Cow::Borrowed(own)).unwrap_or_default(),
        }
    }

    pub(super) fn own_layer(&self, g: GameRef) -> Layer {
        self.own_options(self.card_of(g), &self.lib.systems[g.sys].id).get(self.lib.path(g)).cloned().unwrap_or_default()
    }

    /// Reads the options of card 2 again, around a write of them.
    pub(super) fn reread_own(&mut self, id: &str) {
        if self.card_2_there() {
            let own = Options::of_card(&self.card, self.dirs.root(Card::Two).lume()).games(id);
            self.card2_own.insert(id.to_string(), (own, Some(Instant::now())));
        }
    }

    /// The options that come with the lists of card 2, but not over what was written here while they
    /// were read.
    fn take_options(&mut self, lists: Option<&Card2Lists>) {
        let (own, power) = (std::mem::take(&mut self.card2_own), std::mem::take(&mut self.card2_power));
        let Some(l) = lists else { return };
        self.card2_own = l.options().into_iter().map(|(id, o)| (id, (o, None))).collect();
        self.card2_power = (l.power().clone(), None);
        if self.lib.card2().is_some_and(|before| before.same_mount(l)) {
            let newer = |at: Option<Instant>| at.is_some_and(|at| at >= l.since());
            self.card2_own.extend(own.into_iter().filter(|(_, (_, at))| newer(*at)));
            if newer(power.1) {
                self.card2_power = power;
            }
        }
    }

    /// The covers of card 2 are read in a thread from now on; `wake` is told when a late one comes
    /// ([`super::Ev::Cover`]). Without this call (the tests, a screenshot) they are read as drawn.
    pub fn covers_apart(&mut self, wake: impl Fn() + Send + 'static) {
        self.covers = Some(Covers::start(|job| job.read(), wake));
    }

    /// The cover of a game, for which card 2 is waited until `until` at most.
    pub(super) fn cover_of(&self, g: GameRef, until: Instant) -> Option<Thumb<'_>> {
        match (&self.covers, self.lib.card2_cover(g)) {
            (Some(c), Some(job)) => c.get(job, until),
            _ => self.lib.thumb(g),
        }
    }

    /// The `power.conf` with the lines of the sheet: the game's on its card (second-card D19), the
    /// console's on card 1.
    pub(super) fn power_conf_of(&self, game: Option<GameRef>) -> PathBuf {
        match game {
            Some(g) if self.card_of(g) == Card::Two => self.root_of(g).power_conf(),
            _ => self.card.join("power.conf"),
        }
    }

    /// Before a write for a game: its card is there to take it. Without card 2 its folder is
    /// one in RAM, and what is written there is lost.
    pub(super) fn card_there(&self, game: Option<GameRef>) -> bool {
        game.is_none_or(|g| self.card_of(g) == Card::One) || self.card_2_there()
    }

    fn card_2_there(&self) -> bool {
        self.lib.card2().is_some_and(|l| l.still_there(&self.card_run))
    }

    /// The cards whose games are in the list of a console: "Clear the options of all games" counts
    /// and clears what the list shows, so both with card 2 in use and never one that is not there.
    fn options_in_use(&self) -> Vec<Options> {
        let mut v = vec![Options::new(&self.card)];
        if self.card_2_there() {
            v.push(Options::of_card(&self.card, self.dirs.root(Card::Two).lume()));
        }
        v
    }

    /// How many games of a console have options of their own, on each card of its list.
    fn own_counts(&self, id: &str) -> Vec<usize> {
        let cards = if self.card_2_there() { &[Card::One, Card::Two][..] } else { &[Card::One] };
        cards.iter().map(|c| self.own_options(*c, id).len()).collect()
    }

    /// How many games of a console have options of their own.
    pub(super) fn games_with_options(&self, id: &str) -> usize {
        self.own_counts(id).iter().sum()
    }

    /// The question before the options of the games are cleared: how many on each card, and that
    /// it is both cards when card 2 is in use.
    pub(super) fn clear_question(&self) -> String {
        let id = self.clear_for.as_deref().unwrap_or_default();
        let n = self.own_counts(id);
        match n[..] {
            [one, two] => self.tr("clear_ask2").replace("{a}", &one.to_string()).replace("{b}", &two.to_string()),
            _ => {
                let one = n.first().copied().unwrap_or(0);
                self.tr("clear_ask").replace("{n}", &self.games_count(one))
            }
        }
    }

    /// False when a card kept its options.
    pub(super) fn clear_games(&mut self, id: &str) -> bool {
        let ok = self.options_in_use().iter().fold(true, |ok, o| match o.clear_games(id) {
            Ok(()) => ok,
            Err(e) => {
                lume_core::log::line("lume-ui", &format!("options of the games not cleared: {e}"));
                false
            }
        });
        self.reread_own(id);
        ok
    }

    /// The request that opens the game: always with its card and that card's folders, so a game of
    /// card 2 is never opened as the one of the same name on card 1.
    pub(super) fn request(&self, g: GameRef, runner: &Runner, eff: &Effective, slot: Option<Slot>) -> Request {
        let id = &self.lib.systems[g.sys].id;
        launch::game(&self.dirs, self.card_of(g), &self.catalog, runner, id, self.lib.path(g), eff, slot)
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
        let same = match (self.lib.card2(), &lists) {
            (Some(a), Some(b)) => a.key().same_card(b.key()),
            _ => false,
        };
        // a question about the cards as they were is not answered for others
        if self.clear_for.take().is_some() {
            self.system = None;
        }
        if let Some(l) = &lists {
            self.dirs.storage2 = l.root().to_path_buf();
        }
        self.take_options(lists.as_deref());
        if let Some(c) = &self.covers {
            c.forget();
        }
        self.change_library(|lib, catalog| lib.set_card2(lists, catalog));
        if arrived {
            if let Some(st) = self.pending_state.take() {
                self.restore(&st);
            }
        }
        self.arrival_tick(std::time::Instant::now());
        if !same {
            self.storage_card2_changed();
            if arrived {
                // a job that waited for this card
                self.storage_recover();
            }
        }
        if !self.storage_working() {
            self.storage_refresh();
        }
        true
    }

    /// The saved state is on something card 1 does not have: kept until card 2 is read, or until
    /// the user moves.
    pub(super) fn needs_card2(&self, st: &State) -> bool {
        let lost_list = st.screen == "grid" && (self.grid.is_none() || st.game_card == Card::Two);
        lost_list || (st.dock.starts_with("sys:") && !self.dock.iter().any(|d| self.dock_id(*d) == st.dock))
    }

    /// Where the cursor goes when card 2 leaves with the game in focus: the copy of card 1, else the
    /// next game of card 1 in the list, else the one before.
    pub(super) fn nearest_on_card_1(&self, items: &[GameRef], focus: usize) -> Option<GameRef> {
        let one = |g: &GameRef| self.lib.card(*g) == Card::One;
        let copy = self.lib.first_copy(items[focus]);
        if one(&copy) && items.contains(&copy) {
            return Some(copy);
        }
        items[focus..].iter().copied().find(one).or_else(|| items[..focus].iter().rev().copied().find(one))
    }

    /// The Dock item that took the place of `gone` (`sys:<id>`, a console with no game any more).
    pub(super) fn dock_after(&self, gone: &str) -> usize {
        let name = gone.strip_prefix("sys:").and_then(|id| self.catalog.system(id)).map(|s| s.name.as_str());
        let Some(name) = name else { return self.dock_focus };
        let after = |d: &DockItem| match d {
            DockItem::System(s) => alphabetical(&self.lib.systems[*s].name, name).is_gt(),
            DockItem::Favorites => false,
            _ => true,
        };
        self.dock.iter().position(after).unwrap_or(self.dock_focus)
    }

    /// Changes the lists and puts everything open back on the same games: the screen, the menu or
    /// list of a game, the games of an invitation. What was open on a game that is gone closes. With
    /// two cards the focused game stays on its row of the screen while the others come and go.
    pub(super) fn change_library(&mut self, change: impl FnOnce(&mut Library, &Catalog)) {
        let st = self.current_state();
        let had_two = self.lib.card2().is_some();
        let row = self.grid.as_ref().map(|g| (g.focus / self.cols.max(1)).saturating_sub(g.top));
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
        // the files may be others
        self.boards.borrow_mut().clear();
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
        if let (Some(row), Some(g)) = (row, self.grid.as_mut().filter(|_| had_two || self.lib.card2().is_some())) {
            let (cols, rows) = (self.cols.max(1), self.rows.max(1));
            let last_top = g.items.len().div_ceil(cols).saturating_sub(rows);
            g.top = (g.focus / cols).saturating_sub(row).min(last_top);
            self.scroll_to_focus();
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
