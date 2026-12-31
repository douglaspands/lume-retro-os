//! Which game, on which card (openspec second-card, D4; docs/LAUNCHER.md, "Referência de jogo com o
//! cartão"). The card in slot 1 is the system's; the card in slot 2 only adds games.
//!
//! The text form, one line:
//!
//! ```text
//! snes/Game X (USA).sfc        card 1
//! 2:snes/sub/Game X (USA).sfc  card 2
//! ```
//!
//! In a `key=value` file the card is a field of its own (`card=2`), left out for card 1. No field
//! is card 1; a value that is not `1` or `2` is an error and never card 1, or a game of the other
//! card would write over the save of the one with the same name here.

use std::cmp::Ordering;
use std::fmt;

/// A card slot. The order is the order on the screen: SD1, then SD2.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub enum Card {
    /// slot 1, the system card (`/storage`)
    #[default]
    One,
    /// slot 2 (`/storage2`)
    Two,
}

impl Card {
    pub const ALL: [Card; 2] = [Card::One, Card::Two];

    /// The value of the field: `1` or `2`.
    pub fn name(self) -> &'static str {
        match self {
            Card::One => "1",
            Card::Two => "2",
        }
    }

    /// How a screen names the card, after the name of a game that both have. The same in every
    /// language.
    pub fn sd(self) -> &'static str {
        match self {
            Card::One => "SD1",
            Card::Two => "SD2",
        }
    }

    /// Reads the value of a field that is there. None is an unknown card: refuse what named it.
    pub fn parse(value: &str) -> Option<Card> {
        Card::ALL.into_iter().find(|c| c.name() == value)
    }

    /// The line `<key>=2` with its end; nothing for card 1, so the files of a console with one
    /// card stay byte for byte what they were.
    pub fn line(self, key: &str) -> String {
        match self {
            Card::One => String::new(),
            c => format!("{key}={}\n", c.name()),
        }
    }
}

/// What the Storage app does not copy nor delete (second-card D7): a port is a script and folders with
/// any name, and its saves may be in the home of the ports.
pub fn is_port(system: &str) -> bool {
    system == "ports"
}

/// A program that opens from card 1 only (second-card D19): a port has the paths of card 1 written
/// in it, so the copy on card 2 would play and save with the one on card 1. `sh` and `port` run a
/// script as it is, in whatever system.
pub fn card_1_only(system: &str, runner: &str) -> bool {
    is_port(system) || matches!(runner, "port" | "sh")
}

/// One game: its card, its system's id and its path in the system's folder (the gamelist key).
#[derive(Debug, Clone, PartialEq, Eq, Hash)]
pub struct GameId {
    card: Card,
    system: String,
    path: String,
}

impl GameId {
    /// Refuses what would not come back from the text form, or could leave the system's folder: a
    /// system that is no id, a path that is empty, absolute, with a control character, or with an
    /// empty, `.` or `..` part. The error names what is wrong, never the path.
    pub fn new(card: Card, system: &str, path: &str) -> Result<GameId, &'static str> {
        if !crate::contract::is_key(system) {
            return Err("bad system id");
        }
        if path.chars().any(char::is_control) || path.split('/').any(|p| matches!(p, "" | "." | "..")) {
            return Err("bad game path");
        }
        Ok(GameId { card, system: system.into(), path: path.into() })
    }

    /// Reads the text form (without an end of line).
    pub fn parse(text: &str) -> Result<GameId, &'static str> {
        let (head, path) = text.split_once('/').ok_or("no game path")?;
        let (card, system) = match head.split_once(':') {
            Some((c, system)) => (Card::parse(c).ok_or("unknown card")?, system),
            None => (Card::One, head),
        };
        GameId::new(card, system, path)
    }

    pub fn card(&self) -> Card {
        self.card
    }

    pub fn system(&self) -> &str {
        &self.system
    }

    pub fn path(&self) -> &str {
        &self.path
    }
}

/// The text form.
impl fmt::Display for GameId {
    fn fmt(&self, f: &mut fmt::Formatter) -> fmt::Result {
        if self.card != Card::One {
            write!(f, "{}:", self.card.name())?;
        }
        write!(f, "{}/{}", self.system, self.path)
    }
}

/// By system, then path with the case ignored (exFAT and FAT32 ignore it), then card: the same
/// game on both cards is side by side, SD1 first.
impl Ord for GameId {
    fn cmp(&self, o: &GameId) -> Ordering {
        self.system
            .cmp(&o.system)
            .then_with(|| self.path.to_lowercase().cmp(&o.path.to_lowercase()))
            .then_with(|| self.card.cmp(&o.card))
            .then_with(|| self.path.cmp(&o.path))
    }
}

impl PartialOrd for GameId {
    fn partial_cmp(&self, o: &GameId) -> Option<Ordering> {
        Some(self.cmp(o))
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn id(card: Card, system: &str, path: &str) -> GameId {
        GameId::new(card, system, path).unwrap()
    }

    #[test]
    fn the_text_form_is_frozen_and_round_trips() {
        for (g, text) in [
            (id(Card::One, "snes", "Game X (USA).sfc"), "snes/Game X (USA).sfc"),
            (id(Card::Two, "snes", "Game X (USA).sfc"), "2:snes/Game X (USA).sfc"),
            (id(Card::Two, "psx", "Jogo Ação 日本/disc 1: á.cue"), "2:psx/Jogo Ação 日本/disc 1: á.cue"),
            (id(Card::One, "nes", " 2:x = y .nes"), "nes/ 2:x = y .nes"),
        ] {
            assert_eq!(g.to_string(), text);
            assert_eq!(GameId::parse(text), Ok(g));
        }
        // card 1 may be written out; it is the same game
        assert_eq!(GameId::parse("1:nes/a.nes"), GameId::parse("nes/a.nes"));
    }

    #[test]
    fn an_unknown_card_is_never_card_1() {
        for text in ["3:nes/a.nes", "0:nes/a.nes", ":nes/a.nes", "02:nes/a.nes", " 2:nes/a.nes", "SD2:nes/a.nes", "2:2:nes/a.nes"] {
            assert!(GameId::parse(text).is_err(), "{text:?}");
        }
        for v in ["", "0", "3", "02", "+2", " 2", "2 ", "two", "sd2"] {
            assert_eq!(Card::parse(v), None, "{v:?}");
        }
        for c in Card::ALL {
            assert_eq!(Card::parse(c.name()), Some(c));
        }
        assert_eq!((Card::One.line("card"), Card::Two.line("card")), (String::new(), "card=2\n".into()));
        assert_eq!(Card::default(), Card::One);
    }

    #[test]
    fn a_path_out_of_the_system_folder_is_refused() {
        for path in ["", "/storage/roms/nes/a.nes", "../nes/a.nes", "a/../../b", "./a.nes", "a//b", "a/", "a\nb", "a\tb"] {
            assert!(GameId::new(Card::Two, "nes", path).is_err(), "{path:?}");
        }
        for system in ["", "NES", "a b", "a:b", "a/b"] {
            assert!(GameId::new(Card::One, system, "a.nes").is_err(), "{system:?}");
        }
        assert!(GameId::parse("nes").is_err() && GameId::parse("").is_err());
    }

    #[test]
    fn ports_and_scripts_are_of_card_1_only() {
        for (system, runner) in [("ports", "port"), ("ports", "sh"), ("ports", "love"), ("snes", "sh"), ("love", "port")] {
            assert!(card_1_only(system, runner), "{system} {runner}");
        }
        for (system, runner) in [("snes", "retroarch"), ("psp", "ppsspp"), ("saturn", "saturn"), ("love", "love")] {
            assert!(!card_1_only(system, runner), "{system} {runner}");
        }
    }

    #[test]
    fn the_same_game_is_side_by_side_sd1_first() {
        let mut v = vec![
            id(Card::Two, "nes", "game x.nes"),
            id(Card::One, "snes", "A.sfc"),
            id(Card::Two, "nes", "Game A.nes"),
            id(Card::One, "nes", "Game Y.nes"),
            id(Card::One, "nes", "Game X.nes"),
        ];
        v.sort();
        let text: Vec<String> = v.iter().map(GameId::to_string).collect();
        assert_eq!(text, ["2:nes/Game A.nes", "nes/Game X.nes", "2:nes/game x.nes", "nes/Game Y.nes", "snes/A.sfc"]);
        // the same name on the two cards is two games
        assert_ne!(id(Card::One, "nes", "a.nes"), id(Card::Two, "nes", "a.nes"));
    }
}
