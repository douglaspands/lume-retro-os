//! The launcher's service folder (lume-integration 4.3, [`lume_core::ui`]): the requests of `cmd`
//! (`focus`, `search`) and the state written on every change of the screen or the focus. The same
//! functions take a test straight to a console or a game ([`App::focus_system`],
//! [`App::focus_game`]), so neither a device test nor a unit test counts on a position in a list.

use lume_core::contract::State as Contract;
use lume_core::gameid::Card;
use lume_core::ui::Request;

use super::{App, DockItem, Screen};
use crate::system::SystemAdapter;

impl<S: SystemAdapter> App<S> {
    /// Something on the screen a request must not jump over: a dialog or a sheet, a long task,
    /// the lists being made, a game being opened.
    fn control_busy(&self) -> Option<&'static str> {
        if self.overlay.is_some() || self.system.is_some() || self.storage_asking() {
            return Some("a dialog is open");
        }
        if self.busy() {
            return Some("a task is running");
        }
        if self.leaving.is_some() || self.exit.is_some() {
            return Some("the launcher is leaving");
        }
        None
    }

    /// The Dock on the console `id` (its id in the catalog), or on one of its own items
    /// (`favorites`, `recent`, `storage`, `settings`): the Dock screen, no list open.
    pub fn focus_system(&mut self, id: &str) -> Result<(), &'static str> {
        if let Some(why) = self.control_busy() {
            return Err(why);
        }
        let item = match id {
            "favorites" => DockItem::Favorites,
            "recent" => DockItem::Recent,
            "settings" => DockItem::Settings,
            "storage" => DockItem::Storage,
            _ => DockItem::System(self.lib.system_index(id).ok_or("no such console on the list")?),
        };
        let i = self.dock.iter().position(|d| *d == item).ok_or("no such console on the list")?;
        self.grid = None;
        self.settings_row = None;
        self.screen = Screen::Dock;
        self.dock_focus = i;
        self.anim = None;
        Ok(())
    }

    /// The list of the console `system` open on the game `path` (the file name in its folder),
    /// without a filter, the game in sight.
    pub fn focus_game(&mut self, system: &str, path: &str) -> Result<(), &'static str> {
        self.focus_system(system)?;
        // the request names no card: the one of card 1 first
        let r = Card::ALL.into_iter().find_map(|c| self.lib.find(c, system, path)).ok_or("no such game on the card")?;
        let st = crate::state::State {
            screen: "grid".into(),
            dock: format!("sys:{system}"),
            list: format!("sys:{system}"),
            game_system: system.into(),
            game_path: path.into(),
            game_card: self.lib.card(r),
            ..self.current_state()
        };
        self.restore(&st);
        let g = self.grid.as_ref().ok_or("the list did not open")?;
        if g.items.get(g.focus) != Some(&r) {
            return Err("the game is not in the list");
        }
        Ok(())
    }

    /// One request read from `cmd`; true when the screen must be drawn again. Its outcome goes to
    /// the state (`requests`, `last`).
    pub fn control(&mut self, line: &str) -> bool {
        self.control_requests += 1;
        let outcome = Request::parse(line).and_then(|r| match r {
            Request::FocusSystem(s) => self.focus_system(&s),
            Request::FocusGame { system, path } => self.focus_game(&system, &path),
            Request::Search(text) => {
                if let Some(why) = self.control_busy() {
                    Err(why)
                } else if self.screen != Screen::Grid {
                    Err("no list on the screen")
                } else {
                    self.search(&text);
                    Ok(())
                }
            }
        });
        self.control_last = match outcome {
            Ok(()) => "ok".into(),
            Err(why) => format!("fail {why}"),
        };
        outcome.is_ok()
    }

    /// The state of the service now (version 1 of [`lume_core::ui`]).
    pub fn control_state(&self) -> Contract {
        let st = self.current_state();
        let mut c = Contract::new(1)
            .with("pid", std::process::id().to_string())
            .with("screen", st.screen)
            .with("dock", st.dock)
            .with("list", st.list)
            .with("filter", st.filter.trim().to_string())
            .with("game_system", st.game_system)
            .with("game_path", st.game_path.trim().to_string())
            .with("requests", self.control_requests.to_string());
        if self.control_requests > 0 {
            c.push("last", self.control_last.clone());
        }
        c
    }
}
