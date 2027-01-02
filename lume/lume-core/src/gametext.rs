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
    /// a save of card 2 that the game took for written, and was not (second-card D11)
    SaveDoubt,
    SaveAgain,
    /// a match with another console (lume-link D8, prototype `lkLost`, `lkEnded`, `lkNoLoad`):
    /// the other console (its model, in `app`) went away, the line under it, it ended the
    /// game, and an action that does not count in a match (its name on the second line)
    LinkLost,
    LinkGoesOn,
    LinkEnded,
    NotInMatch,
    /// Fn in a match of a game that draws no menu of its own (LÖVE): there is none, and how to end
    NoMenuInMatch,
    EndsWithStart,
    /// the automatic link of the direct cable (lume-link 5.5): linked with the other console
    /// (its model in `app`) and the line under it on the console that hosts in place; on the one
    /// that reopens, linking with the other and the line saying the game comes back where it was
    LinkLinked,
    LinkCableOn,
    LinkLinking,
    LinkReopens,
    /// calling the other console from the Lume menu of a running game (lume-link 5.3, 5.4):
    /// the menu line, the line that looks for a console on the direct cable, and the sheets
    /// (`...T` the title, `...X` the line under it; the other console's model in `app`)
    CallOther,
    FindOther,
    Cancel,
    Ok,
    CallAgain,
    CallWaitT,
    CallWaitX,
    CallRefusedT,
    CallRefusedX,
    CallBusyT,
    CallBusyX,
    CallNoModeT,
    CallNoModeX,
    CallBiosT,
    CallBiosX,
    CallOptionsT,
    CallOptionsX,
    CardFullT,
    CardFullX,
    CopyFailT,
    CopyFailX,
    CallLostX,
    SearchT,
    SearchX,
    SearchNoPowerX,
    NotFoundT,
    NotFoundX,
    /// another console invites over the open game: the title (its model in `app`), the line
    /// under it (the invited game in `app`: last, so a long name is what gets cut) and the
    /// two answers, the launcher's words
    InvitedT,
    InvitedX,
    Accept,
    Decline,
    /// the line under "Linked with the ..." when a call from the menu begins: the same words for
    /// every way of linking (user, 2026-12-21: screens never say how the consoles link)
    PlayingTogether,
    /// the other console when its model is not known (lume-link gone before it said who it
    /// was): the word that fills `app` of the match notices ("The console disconnected")
    TheConsole,
    /// the low battery notice over a game (the percent in `app`) and the line under it, the
    /// words of the launcher's warning and of lume-power's message
    LowBattery,
    ConnectCharger,
    /// the sleep that waits for a job on card 2 (second-card D12) and how to cancel it, then the
    /// cancelled one; each with the line under it
    SleepWaitT,
    SleepWaitX,
    SleepOffT,
    SleepOffX,
    /// the Controls screens (msx-core 5.3, the prototype's `ks_*`): the line of the menu and the
    /// title, the scope at its right, the title of the choice (the button in `app`), a way of the
    /// right stick, a joystick button and an arrow key (`app`), and the names of the keys
    KeysTitle,
    KeysScope,
    KeysFor,
    KeysStick,
    KeysButton,
    KeysBoth,
    KeysNone,
    KeysSpace,
    KeysArrow,
    /// the hint of X, the last row, its confirmation and the hints of the arrows and of A
    KeysDefault,
    KeysReset,
    KeysAskT,
    KeysAskX,
    KeysMove,
    KeysChange,
    /// a change that the card did not take, and a game whose file could not be read
    KeysFullX,
    KeysFailX,
    KeysGameT,
    KeysGameX,
    /// the button profile (controller-profiles 3.2, the prototype's `pd_*`): the line of the menu
    /// and the title, the row of the screen, a stick, the turbo of a button, and the line of an
    /// emulator that reads the profile only when it opens
    PadsTitle,
    PadsProfile,
    PadsStick,
    PadsTurbo,
    PadsNextX,
    /// the notices of a change (the profile is the title): kept for the next opening, kept for
    /// this match only, and not taken by the emulator
    PadsNext,
    PadsMatch,
    PadsFailedT,
    PadsFailedX,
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
            SaveDoubt => "O save pode não ter sido gravado",
            SaveAgain => "Grave de novo",
            LinkLost => return format!("O {app} desconectou"),
            LinkGoesOn => "O jogo continua só aqui",
            LinkEnded => return format!("O {app} saiu do jogo"),
            NotInMatch => "Não vale na partida",
            NoMenuInMatch => "Sem menu na partida",
            EndsWithStart => "Fn+Start encerra o jogo",
            LinkLinked => return format!("Ligado ao {app}"),
            LinkCableOn => "Cabo link conectado",
            LinkLinking => return format!("Ligando ao {app}"),
            LinkReopens => "Reabrindo no mesmo ponto",
            CallOther => "Chamar outro console",
            FindOther => "Procurar outro console",
            Cancel => "Cancelar",
            Ok => "OK",
            CallAgain => "Chamar de novo",
            CallWaitT => "Convite enviado",
            CallWaitX => return format!("Esperando o {app} aceitar. O jogo continua de onde parou."),
            CallRefusedT => return format!("O {app} não aceitou"),
            CallRefusedX => "O convite foi recusado ou ninguém respondeu.",
            CallBusyT => return format!("O {app} está em outro jogo"),
            CallBusyX => "Chame de novo quando o outro jogador voltar ao menu.",
            CallNoModeT => "Estes jogos não se ligam",
            CallNoModeX => return format!("O {app} não tem um jogo que se ligue a este."),
            CallBiosT => "BIOS diferentes",
            CallBiosX => return format!("A partida precisa dos mesmos arquivos de BIOS aqui e no {app}."),
            CallOptionsT => "Opções diferentes",
            CallOptionsX => return format!("A partida precisa das mesmas opções do core aqui e no {app}."),
            CardFullT => "Cartão cheio",
            CardFullX => "Não há espaço para a cópia do save, e a partida não abre sem ela.",
            CopyFailT => "Não foi possível copiar o save",
            CopyFailX => "A partida não abre sem a cópia do save.",
            CallLostX => "Confira o cabo e chame de novo.",
            SearchT => "Procurando pelo cabo",
            SearchX => "Ligue o cabo USB-C nos dois consoles. Leva até 20 segundos.",
            SearchNoPowerX => "Este console não alimenta o cabo: no outro, abra o menu do jogo e procure também.",
            NotFoundT => "Nenhum console no cabo",
            NotFoundX => "Confira o cabo e se o outro console está ligado.",
            InvitedT => return format!("O {app} quer jogar com você"),
            InvitedX => return format!("Se aceitar, este jogo fecha e abre {app}."),
            Accept => "Aceitar",
            Decline => "Recusar",
            PlayingTogether => "Jogando com outro console",
            TheConsole => "console",
            LowBattery => return format!("Bateria fraca {app}%"),
            ConnectCharger => "Ligue o carregador",
            SleepWaitT => "Cartão 2 em uso: vai dormir",
            SleepWaitX => "Toque de novo para cancelar",
            SleepOffT => "Suspensão cancelada",
            SleepOffX => "O console continua ligado",
            KeysTitle => "Controles",
            KeysScope => "Só neste jogo",
            KeysFor => return format!("Tecla do {app}"),
            KeysStick => return format!("Analógico direito {app}"),
            KeysButton => return format!("Botão {app}"),
            KeysBoth => "Botão 1 + espaço",
            KeysNone => "Nenhuma",
            KeysSpace => "Espaço",
            KeysArrow => return format!("Seta {app}"),
            KeysDefault => "Padrão",
            KeysReset => "Voltar ao padrão",
            KeysAskT => "Voltar ao padrão?",
            KeysAskX => "As trocas feitas neste jogo serão desfeitas.",
            KeysMove => "Navegar",
            KeysChange => "Alterar",
            KeysFullX => "Não há espaço para a troca. A tecla fica como estava.",
            KeysFailX => "O cartão não aceitou a troca. A tecla fica como estava.",
            KeysGameT => "Não foi possível ler o jogo",
            KeysGameX => "Os controles são guardados por jogo, e o arquivo dele não pôde ser lido.",
            PadsTitle => "Botões",
            PadsProfile => "Perfil",
            PadsStick => "Analóg.",
            PadsTurbo => "turbo",
            PadsNextX => "O perfil novo vale na próxima vez que o jogo abrir.",
            PadsNext => "Vale quando o jogo abrir de novo",
            PadsMatch => "Só nesta partida",
            PadsFailedT => "Os botões não mudaram",
            PadsFailedX => "O emulador não aceitou",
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
            SaveDoubt => "Quizás no se guardó la partida",
            SaveAgain => "Guárdela de nuevo",
            LinkLost => return format!("La {app} se desconectó"),
            LinkGoesOn => "El juego sigue aquí",
            LinkEnded => return format!("La {app} salió del juego"),
            NotInMatch => "No vale en la partida",
            NoMenuInMatch => "Sin menú en la partida",
            EndsWithStart => "Fn+Start cierra el juego",
            LinkLinked => return format!("Conectada a la {app}"),
            LinkCableOn => "Cable link conectado",
            LinkLinking => return format!("Conectando a la {app}"),
            LinkReopens => "Se reabre donde estaba",
            CallOther => "Llamar a otra consola",
            FindOther => "Buscar otra consola",
            Cancel => "Cancelar",
            Ok => "OK",
            CallAgain => "Llamar de nuevo",
            CallWaitT => "Invitación enviada",
            CallWaitX => return format!("Esperando que la {app} acepte. El juego sigue desde donde se detuvo."),
            CallRefusedT => return format!("La {app} no aceptó"),
            CallRefusedX => "La invitación fue rechazada o nadie respondió.",
            CallBusyT => return format!("La {app} está en otro juego"),
            CallBusyX => "Llama de nuevo cuando el otro jugador vuelva al menú.",
            CallNoModeT => "Estos juegos no se conectan",
            CallNoModeX => return format!("La {app} no tiene un juego que se conecte con este."),
            CallBiosT => "BIOS diferentes",
            CallBiosX => return format!("La partida necesita los mismos archivos de BIOS aquí y en la {app}."),
            CallOptionsT => "Opciones diferentes",
            CallOptionsX => return format!("La partida necesita las mismas opciones del core aquí y en la {app}."),
            CardFullT => "Tarjeta llena",
            CardFullX => "No hay espacio para la copia de la partida guardada, y sin ella no se abre el juego.",
            CopyFailT => "No se pudo copiar la partida guardada",
            CopyFailX => "Sin la copia de la partida guardada no se abre el juego.",
            CallLostX => "Revisa el cable y llama de nuevo.",
            SearchT => "Buscando por el cable",
            SearchX => "Conecta el cable USB-C en las dos consolas. Tarda hasta 20 segundos.",
            SearchNoPowerX => "Esta consola no alimenta el cable: en la otra, abre el menú del juego y busca también.",
            NotFoundT => "Ninguna consola en el cable",
            NotFoundX => "Revisa el cable y que la otra consola esté encendida.",
            InvitedT => return format!("La {app} quiere jugar contigo"),
            InvitedX => return format!("Si aceptas, este juego se cierra y se abre {app}."),
            Accept => "Aceptar",
            Decline => "Rechazar",
            PlayingTogether => "Jugando con otra consola",
            TheConsole => "consola",
            LowBattery => return format!("Batería baja {app}%"),
            ConnectCharger => "Conecte el cargador",
            SleepWaitT => "Tarjeta 2 en uso: se dormirá",
            SleepWaitX => "Pulsa otra vez para cancelar",
            SleepOffT => "Suspensión cancelada",
            SleepOffX => "La consola sigue encendida",
            KeysTitle => "Controles",
            KeysScope => "Solo en este juego",
            KeysFor => return format!("Tecla de {app}"),
            KeysStick => return format!("Stick derecho {app}"),
            KeysButton => return format!("Botón {app}"),
            KeysBoth => "Botón 1 + espacio",
            KeysNone => "Ninguna",
            KeysSpace => "Espacio",
            KeysArrow => return format!("Flecha {app}"),
            KeysDefault => "Predet.",
            KeysReset => "Restablecer controles",
            KeysAskT => "¿Restablecer controles?",
            KeysAskX => "Se desharán los cambios hechos en este juego.",
            KeysMove => "Navegar",
            KeysChange => "Cambiar",
            KeysFullX => "No hay espacio para el cambio. La tecla queda como estaba.",
            KeysFailX => "La tarjeta no aceptó el cambio. La tecla queda como estaba.",
            KeysGameT => "No se pudo leer el juego",
            KeysGameX => "Los controles se guardan por juego, y no se pudo leer su archivo.",
            PadsTitle => "Botones",
            PadsProfile => "Perfil",
            PadsStick => "Stick",
            PadsTurbo => "turbo",
            PadsNextX => "El perfil nuevo se usa la próxima vez que se abra el juego.",
            PadsNext => "Vale al abrir el juego de nuevo",
            PadsMatch => "Solo en esta partida",
            PadsFailedT => "Los botones no cambiaron",
            PadsFailedX => "El emulador no los aceptó",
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
            SaveDoubt => "The save may not be on the card",
            SaveAgain => "Save again",
            LinkLost => return format!("The {app} disconnected"),
            LinkGoesOn => "The game goes on here",
            LinkEnded => return format!("The {app} left the game"),
            NotInMatch => "Not in a match",
            NoMenuInMatch => "No menu in a match",
            EndsWithStart => "Fn+Start ends the game",
            LinkLinked => return format!("Linked with the {app}"),
            LinkCableOn => "Link cable connected",
            LinkLinking => return format!("Linking with the {app}"),
            LinkReopens => "Reopening where you were",
            CallOther => "Call another console",
            FindOther => "Look for another console",
            Cancel => "Cancel",
            Ok => "OK",
            CallAgain => "Call again",
            CallWaitT => "Invitation sent",
            CallWaitX => return format!("Waiting for the {app} to accept. The game goes on from where it stopped."),
            CallRefusedT => return format!("The {app} did not accept"),
            CallRefusedX => "The invitation was declined or nobody answered.",
            CallBusyT => return format!("The {app} is in another game"),
            CallBusyX => "Call again when the other player is back in the menu.",
            CallNoModeT => "These games do not link",
            CallNoModeX => return format!("The {app} has no game that links with this one."),
            CallBiosT => "The BIOS files differ",
            CallBiosX => return format!("The match needs the same BIOS files here and on the {app}."),
            CallOptionsT => "The options differ",
            CallOptionsX => return format!("The match needs the same core options here and on the {app}."),
            CardFullT => "Card full",
            CardFullX => "There is no room for the copy of the save, and the match does not open without it.",
            CopyFailT => "The save could not be copied",
            CopyFailX => "The match does not open without the copy of the save.",
            CallLostX => "Check the cable and call again.",
            SearchT => "Looking on the cable",
            SearchX => "Plug the USB-C cable into both consoles. It takes up to 20 seconds.",
            SearchNoPowerX => "This console does not power the cable: on the other one, open the game menu and look too.",
            NotFoundT => "No console on the cable",
            NotFoundX => "Check the cable and that the other console is on.",
            InvitedT => return format!("The {app} wants to play with you"),
            InvitedX => return format!("If you accept, this game closes and opens {app}."),
            Accept => "Accept",
            Decline => "Decline",
            PlayingTogether => "Playing with another console",
            TheConsole => "console",
            LowBattery => return format!("Low battery {app}%"),
            ConnectCharger => "Connect the charger",
            SleepWaitT => "Card 2 in use: will sleep",
            SleepWaitX => "Tap again to cancel",
            SleepOffT => "Sleep cancelled",
            SleepOffX => "The console stays on",
            KeysTitle => "Controls",
            KeysScope => "This game only",
            KeysFor => return format!("Key for {app}"),
            KeysStick => return format!("Right stick {app}"),
            KeysButton => return format!("Button {app}"),
            KeysBoth => "Button 1 + space",
            KeysNone => "None",
            KeysSpace => "Space",
            KeysArrow => return format!("Arrow {app}"),
            KeysDefault => "Default",
            KeysReset => "Back to default",
            KeysAskT => "Back to default?",
            KeysAskX => "The changes made for this game will be undone.",
            KeysMove => "Move",
            KeysChange => "Change",
            KeysFullX => "There is no room for the change. The key stays as it was.",
            KeysFailX => "The card did not take the change. The key stays as it was.",
            KeysGameT => "Could not read the game",
            KeysGameX => "The controls are kept by game, and its file could not be read.",
            PadsTitle => "Buttons",
            PadsProfile => "Profile",
            PadsStick => "Stick",
            PadsTurbo => "turbo",
            PadsNextX => "The new profile is used the next time the game opens.",
            PadsNext => "Used when the game opens again",
            PadsMatch => "In this match only",
            PadsFailedT => "The buttons did not change",
            PadsFailedX => "The emulator refused them",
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
                   ChangeSlot, Empty, StateSaved, StateLoaded, NothingToLoad, CouldNotSave, CardError, SaveDoubt, SaveAgain,
                   LinkLost, LinkGoesOn, LinkEnded, NotInMatch, NoMenuInMatch, EndsWithStart, LinkLinked, LinkCableOn, LinkLinking, LinkReopens,
                   CallOther, FindOther, Cancel, Ok, CallAgain, CallWaitT, CallWaitX, CallRefusedT, CallRefusedX,
                   CallBusyT, CallBusyX, CallNoModeT, CallNoModeX, CallBiosT, CallBiosX, CallOptionsT, CallOptionsX, CardFullT, CardFullX, CopyFailT, CopyFailX,
                   CallLostX, SearchT, SearchX, SearchNoPowerX, NotFoundT, NotFoundX, InvitedT, InvitedX, Accept, Decline, PlayingTogether,
                   LowBattery, ConnectCharger, SleepWaitT, SleepWaitX, SleepOffT, SleepOffX, KeysTitle, KeysScope, KeysFor, KeysStick, KeysButton, KeysBoth, KeysNone, KeysSpace,
                   KeysArrow, KeysDefault, KeysReset, KeysAskT, KeysAskX, KeysMove, KeysChange, KeysFullX, KeysFailX, KeysGameT, KeysGameX,
                   PadsTitle, PadsProfile, PadsStick, PadsTurbo, PadsNextX, PadsNext, PadsMatch, PadsFailedT, PadsFailedX];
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
        assert_eq!(text("en", LinkReopens, ""), "Reopening where you were");
        assert_eq!(text("pt", LinkCableOn, ""), "Cabo link conectado");
        // the call from the Lume menu (5.3, 5.4), the texts of the prototype's ?tela=link-call-*
        assert_eq!(text("pt", CallOther, ""), "Chamar outro console");
        assert_eq!(text("pt", CallRefusedT, "GA36"), "O GA36 não aceitou");
        assert_eq!(text("es", CallBusyT, "GA36"), "La GA36 está en otro juego");
        assert_eq!(text("en", CallWaitX, "R36S"), "Waiting for the R36S to accept. The game goes on from where it stopped.");
        assert_eq!(text("en", FindOther, ""), "Look for another console");
        assert_eq!(app_name("retroarch"), "RetroArch");
        assert_eq!(app_name("sh"), "Sh");
        // the low battery notice: the words of the launcher's warning
        assert_eq!(text("pt", LowBattery, "10"), "Bateria fraca 10%");
        assert_eq!(text("es", LowBattery, "9"), "Batería baja 9%");
        assert_eq!(text("en", ConnectCharger, ""), "Connect the charger");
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
