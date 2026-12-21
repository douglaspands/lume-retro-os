//! The texts of the Lume menu over a game and of the chord hint (lume-hud-actions D10, D13),
//! in the launcher's languages (en, pt, es). The language is the launcher's
//! (`settings.toml`, read as lume-ui reads it).

use std::path::Path;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Text {
    BackToGame,
    Reset,
    /// "<App> menu": the application's own menu (RetroArch's)
    AppMenu,
    EndGame,
    ForceClose,
    ConfirmReset,
    ConfirmEnd,
    No,
    Yes,
    NotResponding,
    SaveState,
    LoadState,
    Screenshot,
    StatusBar,
    /// the footer hints of the menu: A, B
    HintSelect,
    HintBack,
    /// the save state slots (launcher-adjustments 12.3, D10): "Slot" before the number shown
    /// (from 1), the hint of ◀▶ on the slot row and of Fn+◀▶, an empty slot
    Slot,
    ChangeSlot,
    Empty,
    /// the notices after a state action (line 1, and "card error" for line 2)
    StateSaved,
    StateLoaded,
    NothingToLoad,
    CouldNotSave,
    CardError,
    /// a match with another console (lume-link D8, prototype `lkLost`, `lkEnded`, `lkNoLoad`):
    /// the other console (its model, in `app`) went away, the line under it, it ended the
    /// game, and an action that does not count in a match (its name on the second line)
    LinkLost,
    LinkGoesOn,
    LinkEnded,
    NotInMatch,
    /// the automatic link of the direct cable (lume-link 5.5): linked with the other console
    /// (its model in `app`) and the line under it on the console that hosts in place; on the one
    /// that reopens, linking with the other and the line saying the game comes back where it was
    LinkLinked,
    LinkCableOn,
    LinkLinking,
    LinkReopens,
}

/// The display name of a runner for "<App> menu" and "<App> is not responding".
pub fn app_name(runner_id: &str) -> String {
    match runner_id {
        "retroarch" => "RetroArch".into(),
        "love" => "LÖVE".into(),
        id => {
            let mut c = id.chars();
            c.next().map(|f| f.to_uppercase().collect::<String>() + c.as_str()).unwrap_or_default()
        }
    }
}

/// One text in `lang` (en for an unknown language); `app` fills the runner's name.
pub fn text(lang: &str, t: Text, app: &str) -> String {
    use Text::*;
    let s = match lang {
        "pt" => match t {
            BackToGame => "Voltar ao jogo",
            Reset => "Reiniciar",
            AppMenu => return format!("Menu do {app}"),
            EndGame => "Encerrar jogo",
            ForceClose => "Forçar fechamento",
            ConfirmReset => "Reiniciar o jogo?",
            ConfirmEnd => "Encerrar o jogo?",
            No => "Não",
            Yes => "Sim",
            NotResponding => return format!("{app} não responde"),
            // "Gravar estado" everywhere: the menu item, the hint and the notice (12.1)
            SaveState => "Gravar estado",
            LoadState => "Carregar estado",
            Screenshot => "Capturar a tela",
            StatusBar => "Barra de status",
            HintSelect => "Escolher",
            HintBack => "Voltar",
            Slot => "Slot",
            ChangeSlot => "Trocar de slot",
            Empty => "Vazio",
            StateSaved => "Estado gravado",
            StateLoaded => "Estado carregado",
            NothingToLoad => "Nada para carregar",
            CouldNotSave => "Não foi possível gravar",
            CardError => "erro no cartão",
            LinkLost => return format!("O {app} desconectou"),
            LinkGoesOn => "O jogo continua só aqui",
            LinkEnded => return format!("O {app} saiu do jogo"),
            NotInMatch => "Não vale na partida",
            LinkLinked => return format!("Ligado ao {app}"),
            LinkCableOn => "Cabo link conectado",
            LinkLinking => return format!("Ligando ao {app}"),
            LinkReopens => "O jogo reabre no mesmo ponto",
        },
        "es" => match t {
            BackToGame => "Volver al juego",
            Reset => "Reiniciar",
            AppMenu => return format!("Menú de {app}"),
            EndGame => "Salir del juego",
            ForceClose => "Forzar cierre",
            ConfirmReset => "¿Reiniciar el juego?",
            ConfirmEnd => "¿Salir del juego?",
            No => "No",
            Yes => "Sí",
            NotResponding => return format!("{app} no responde"),
            SaveState => "Guardar estado",
            LoadState => "Cargar estado",
            Screenshot => "Capturar la pantalla",
            StatusBar => "Barra de estado",
            HintSelect => "Elegir",
            HintBack => "Volver",
            Slot => "Slot",
            ChangeSlot => "Cambiar de slot",
            Empty => "Vacío",
            StateSaved => "Estado guardado",
            StateLoaded => "Estado cargado",
            NothingToLoad => "Nada que cargar",
            CouldNotSave => "No se pudo guardar",
            CardError => "error en la tarjeta",
            LinkLost => return format!("La {app} se desconectó"),
            LinkGoesOn => "El juego sigue aquí",
            LinkEnded => return format!("La {app} salió del juego"),
            NotInMatch => "No vale en la partida",
            LinkLinked => return format!("Conectada a la {app}"),
            LinkCableOn => "Cable link conectado",
            LinkLinking => return format!("Conectando a la {app}"),
            LinkReopens => "El juego se reabre en el mismo punto",
        },
        _ => match t {
            BackToGame => "Back to game",
            Reset => "Reset",
            AppMenu => return format!("{app} menu"),
            EndGame => "End game",
            ForceClose => "Force close",
            ConfirmReset => "Reset the game?",
            ConfirmEnd => "End the game?",
            No => "No",
            Yes => "Yes",
            NotResponding => return format!("{app} is not responding"),
            SaveState => "Save state",
            LoadState => "Load state",
            Screenshot => "Screenshot",
            StatusBar => "Status bar",
            HintSelect => "Select",
            HintBack => "Back",
            Slot => "Slot",
            ChangeSlot => "Change slot",
            Empty => "Empty",
            StateSaved => "State saved",
            StateLoaded => "State loaded",
            NothingToLoad => "Nothing to load",
            CouldNotSave => "Could not save",
            CardError => "card error",
            LinkLost => return format!("The {app} disconnected"),
            LinkGoesOn => "The game goes on here",
            LinkEnded => return format!("The {app} left the game"),
            NotInMatch => "Not in a match",
            LinkLinked => return format!("Linked with the {app}"),
            LinkCableOn => "Link cable connected",
            LinkLinking => return format!("Linking with the {app}"),
            LinkReopens => "The game reopens at the same point",
        },
    };
    s.into()
}

/// The launcher's language from `ROMS/system/lume/settings.toml` (en when unset).
pub fn language(card: &Path) -> String {
    crate::settings::Settings::load(&card.join("settings.toml")).language
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn every_text_in_the_three_languages() {
        use Text::*;
        let all = [BackToGame, Reset, AppMenu, EndGame, ForceClose, ConfirmReset, ConfirmEnd, No, Yes,
                   NotResponding, SaveState, LoadState, Screenshot, StatusBar, HintSelect, HintBack, Slot,
                   ChangeSlot, Empty, StateSaved, StateLoaded, NothingToLoad, CouldNotSave, CardError,
                   LinkLost, LinkGoesOn, LinkEnded, NotInMatch, LinkLinked, LinkCableOn, LinkLinking, LinkReopens];
        for lang in crate::settings::LANGUAGES {
            for t in all {
                let s = text(lang, t, "RetroArch");
                assert!(!s.is_empty() && !s.contains(['|', '\n', '\t']), "{lang} {t:?}");
            }
        }
        assert_eq!(text("pt", AppMenu, "RetroArch"), "Menu do RetroArch");
        assert_eq!(text("es", ConfirmEnd, ""), "¿Salir del juego?");
        assert_eq!(text("xx", BackToGame, ""), "Back to game");
        // the match notices of the approved prototype (5.1)
        assert_eq!(text("pt", LinkLost, "GA36"), "O GA36 desconectou");
        assert_eq!(text("es", LinkEnded, "GA36"), "La GA36 salió del juego");
        assert_eq!(text("en", NotInMatch, ""), "Not in a match");
        // the automatic link of the direct cable (5.5)
        assert_eq!(text("pt", LinkLinked, "GA36"), "Ligado ao GA36");
        assert_eq!(text("es", LinkLinking, "R36S"), "Conectando a la R36S");
        assert_eq!(text("en", LinkReopens, ""), "The game reopens at the same point");
        assert_eq!(text("pt", LinkCableOn, ""), "Cabo link conectado");
        assert_eq!(app_name("retroarch"), "RetroArch");
        assert_eq!(app_name("sh"), "Sh");
    }

    #[test]
    fn save_state_wording_matches_the_prototype() {
        use Text::*;
        // "Gravar estado" everywhere in pt (12.1: the Fn+R1 hint no longer says "Salvar")
        assert_eq!(text("pt", SaveState, ""), "Gravar estado");
        assert_eq!(text("en", SaveState, ""), "Save state");
        assert_eq!(text("es", SaveState, ""), "Guardar estado");
        // the notices and the slot row of the prototype's ss_* texts
        for (lang, saved, fail, hint) in [("pt", "Estado gravado", "Nada para carregar", "Trocar de slot"),
                                          ("en", "State saved", "Nothing to load", "Change slot"),
                                          ("es", "Estado guardado", "Nada que cargar", "Cambiar de slot")] {
            assert_eq!(text(lang, StateSaved, ""), saved);
            assert_eq!(text(lang, NothingToLoad, ""), fail);
            assert_eq!(text(lang, ChangeSlot, ""), hint);
        }
    }
}
