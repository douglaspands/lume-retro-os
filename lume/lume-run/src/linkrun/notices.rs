//! The notices of a match over the game (drawn by lume-menu): linked, reopening, the other
//! console gone or out of the game, and a chord that does not count in a match.

use lume_core::input::Action;

use super::LinkEvent;

/// How long the notice of a lost link stays (the spec asks for it within 5 s of the cut; it is
/// shown at the next second of lume-run's loop).
pub const LINK_NOTICE_MS: u32 = 5000;

/// The notice of the host when the automatic match begins.
pub fn linked_notice(lang: &str, other: &str) -> crate::slots::Notice {
    use lume_core::gametext::{text, Text};
    crate::slots::Notice { kind: crate::slots::Kind::Ok, ms: LINK_NOTICE_MS, title: text(lang, Text::LinkLinked, &other_or_console(lang, other)), sub: text(lang, Text::LinkCableOn, ""), pic: None }
}

/// The notice of the console that reopens, before it closes the game.
pub fn reopen_notice(lang: &str, other: &str) -> crate::slots::Notice {
    use lume_core::gametext::{text, Text};
    crate::slots::Notice { kind: crate::slots::Kind::Ok, ms: LINK_NOTICE_MS, title: text(lang, Text::LinkLinking, &other_or_console(lang, other)), sub: text(lang, Text::LinkReopens, ""), pic: None }
}

/// The other console's model, or "the console" when it is not known (lume-link gone before it
/// said who the other was).
fn other_or_console(lang: &str, other: &str) -> String {
    if other.is_empty() {
        lume_core::gametext::text(lang, lume_core::gametext::Text::TheConsole, "")
    } else {
        other.to_string()
    }
}

/// The notice of an end of the match seen in the state of `lume-link`.
pub fn event_notice(lang: &str, ev: &LinkEvent) -> crate::slots::Notice {
    use lume_core::gametext::{text, Text};
    let (title, other) = match ev {
        LinkEvent::Lost(o) => (Text::LinkLost, o),
        LinkEvent::Ended(o) => (Text::LinkEnded, o),
    };
    crate::slots::Notice {
        kind: crate::slots::Kind::Fail,
        ms: LINK_NOTICE_MS,
        title: text(lang, title, &other_or_console(lang, other)),
        sub: text(lang, Text::LinkGoesOn, ""),
        pic: None,
    }
}

/// The notice of a chord that does not count in a match: "Not in a match", and the action.
pub fn blocked_notice(lang: &str, a: Action, app: &str) -> crate::slots::Notice {
    use lume_core::gametext::{text, Text};
    let what = if a == Action::AppMenu { Text::AppMenu } else { Text::LoadState };
    crate::slots::Notice {
        kind: crate::slots::Kind::Fail,
        ms: crate::slots::FAIL_MS,
        title: text(lang, Text::NotInMatch, ""),
        sub: text(lang, what, app),
        pic: None,
    }
}

/// Fn in a match of a game with no menu of its own (LÖVE): the game may not stop, and lume-menu
/// draws only over a stopped one, so no menu opens; the notice says how to end the game.
pub fn no_menu_notice(lang: &str) -> crate::slots::Notice {
    use lume_core::gametext::{text, Text};
    crate::slots::Notice {
        kind: crate::slots::Kind::Fail,
        ms: crate::slots::FAIL_MS,
        title: text(lang, Text::NoMenuInMatch, ""),
        sub: text(lang, Text::EndsWithStart, ""),
        pic: None,
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_notices_of_the_automatic_link() {
        assert_eq!(linked_notice("pt", "GA36").line(), "note ok 5000 Ligado ao GA36|Cabo link conectado|");
        assert_eq!(reopen_notice("en", "R36S").line(), "note ok 5000 Linking with the R36S|Reopening where you were|");
        assert_eq!(reopen_notice("es", "").title, "Conectando a la consola");
    }

    #[test]
    fn the_notices_of_the_prototype() {
        let n = event_notice("pt", &LinkEvent::Lost("GA36".into()));
        assert_eq!(n.line(), "note fail 5000 O GA36 desconectou|O jogo continua só aqui|");
        let n = event_notice("es", &LinkEvent::Ended("R36S".into()));
        assert_eq!((n.title.as_str(), n.sub.as_str()), ("La R36S salió del juego", "El juego sigue aquí"));
        // lume-link died before saying who the other was
        assert_eq!(event_notice("en", &LinkEvent::Lost(String::new())).title, "The console disconnected");
        assert_eq!(event_notice("es", &LinkEvent::Lost(String::new())).title, "La consola se desconectó");
        let n = blocked_notice("pt", Action::LoadState, "RetroArch");
        assert_eq!(n.line(), "note fail 3000 Não vale na partida|Carregar estado|");
        assert_eq!(blocked_notice("en", Action::AppMenu, "RetroArch").sub, "RetroArch menu");
    }
}
