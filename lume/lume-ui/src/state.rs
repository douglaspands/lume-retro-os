//! Where the interface was when it left for a game (lume-launcher D1, task 7.7):
//! `$XDG_RUNTIME_DIR/lume/state`, one `key=value` per line. The game is kept by its system and
//! gamelist path, not by its position, so a new index (a scan meanwhile) still finds it. A game
//! that is not on card 1 has its card in `game_card` (second-card D4); a card this build does not
//! know leaves no game to come back to, never the one of the same name on card 1.

use std::path::Path;

use lume_core::gameid::Card;

#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct State {
    /// dock | grid | settings
    pub screen: String,
    /// favorites | recent | settings | sys:<id>
    pub dock: String,
    /// favorites | recent | sys:<id> (the grid)
    pub list: String,
    pub game_system: String,
    pub game_path: String,
    pub game_card: Card,
    pub filter: String,
    pub settings: usize,
}

impl State {
    pub fn to_text(&self) -> String {
        format!(
            "screen={}\ndock={}\nlist={}\ngame_system={}\ngame_path={}\n{}filter={}\nsettings={}\n",
            self.screen, self.dock, self.list, self.game_system, self.game_path, self.game_card.line("game_card"), self.filter, self.settings
        )
    }

    pub fn parse(text: &str) -> State {
        let mut s = State::default();
        let mut card_known = true;
        for line in text.lines() {
            let Some((k, v)) = line.split_once('=') else { continue };
            match k {
                "screen" => s.screen = v.into(),
                "dock" => s.dock = v.into(),
                "list" => s.list = v.into(),
                "game_system" => s.game_system = v.into(),
                "game_path" => s.game_path = v.into(),
                "game_card" => match Card::parse(v) {
                    Some(c) => s.game_card = c,
                    None => card_known = false,
                },
                "filter" => s.filter = v.into(),
                "settings" => s.settings = v.parse().unwrap_or(0),
                _ => {}
            }
        }
        if !card_known {
            s.game_system.clear();
            s.game_path.clear();
            s.game_card = Card::One;
        }
        s
    }

    pub fn load(runtime: &Path) -> Option<State> {
        lume_core::rundir::read_ui_state(runtime).map(|t| State::parse(&t))
    }

    pub fn save(&self, runtime: &Path) -> std::io::Result<()> {
        if [&self.game_path, &self.filter].iter().any(|v| v.contains('\n')) {
            return Ok(());
        }
        lume_core::rundir::write_ui_state(runtime, &self.to_text())
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn round_trip() {
        let s = State {
            screen: "grid".into(),
            dock: "sys:nes".into(),
            list: "sys:nes".into(),
            game_system: "nes".into(),
            game_path: "sub/A = B.nes".into(),
            game_card: Card::One,
            filter: "super bros".into(),
            settings: 3,
        };
        assert_eq!(State::parse(&s.to_text()), s);
    }

    #[test]
    fn the_card_of_the_game() {
        // card 1 writes the file of before the field, and that file is read as card 1
        let old = "screen=grid\ndock=recent\nlist=recent\ngame_system=nes\ngame_path=sub/Jogo Ação.nes\nfilter=\nsettings=0\n";
        let one = State::parse(old);
        assert_eq!((one.game_card, one.to_text().as_str()), (Card::One, old));
        let two = State { game_card: Card::Two, ..one.clone() };
        assert_eq!(two.to_text(), old.replace("filter=", "game_card=2\nfilter="));
        assert_eq!(State::parse(&two.to_text()), two);
        // an unknown card: the list is kept, the game is not taken from card 1
        for bad in ["", "3", "02", "SD2"] {
            let s = State::parse(&format!("game_card={bad}\n{old}"));
            assert_eq!(s, State { game_system: String::new(), game_path: String::new(), ..one.clone() }, "{bad:?}");
        }
    }
}
