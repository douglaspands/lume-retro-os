//! The files of the launcher's runtime folder (`$XDG_RUNTIME_DIR/lume`, `/run/user/<uid>/lume`,
//! [`crate::paths::runtime`]) that lume-ui and lume-run leave for each other, for `lume-logd`
//! and for the game (docs/SERVICOS.md, section 13). Every function takes the folder, as the
//! programs are given it (a test tree moves it); the names are in [`crate::paths`].
//!
//! ```text
//! launch                lume-ui -> lume-run   key=value lines (lume-ui launch.rs, lume-run launch.rs)
//! state                 lume-ui -> lume-ui    key=value lines (lume-ui state.rs)
//! status                lume-run -> lume-logd "ui", "game:<runner>" or "off"
//! game-lock             lume-run -> lume-index, lume-playlists: locked while a game is open (gamelock.rs)
//! hud                   lume-run -> lume-run  "1" (the bar shows) or "0"
//! link-core-options.opt lume-run -> RetroArch the core options of a match
//! link-bind             lume-run -> RetroArch the address a host in the running game listens on
//! single-pak/           lume-run -> RetroArch the saves of a match without the game
//! state-info            the emulator -> lume-run, state-slot lume-run -> the emulator
//! mesa/, mesa-ui/       Mesa's shader caches of the games and of the interface
//! ```

use std::io;
use std::path::{Path, PathBuf};

use crate::paths;

// ---- launch: the game the launcher asks for ----

/// Writes the launch request `text` whole in `dir` (lume-ui, before it exits with 64 or 65).
pub fn write_launch(dir: &Path, text: &str) -> io::Result<()> {
    crate::atomic::write(&paths::LAUNCH.under(dir), text.as_bytes())
}

/// The launch request in `dir`, once: the file is removed whether it could be read or not
/// (lume-run, after the interface exited with 64 or 65).
pub fn take_launch(dir: &Path) -> io::Result<String> {
    let file = paths::LAUNCH.under(dir);
    let text = std::fs::read_to_string(&file);
    let _ = std::fs::remove_file(&file);
    text
}

// ---- state: where the launcher was ----

/// The text of the launcher's state in `dir`; None without one.
pub fn read_ui_state(dir: &Path) -> Option<String> {
    std::fs::read_to_string(paths::UI_STATE.under(dir)).ok()
}

/// Writes the launcher's state `text` whole in `dir`.
pub fn write_ui_state(dir: &Path, text: &str) -> io::Result<()> {
    crate::atomic::write(&paths::UI_STATE.under(dir), text.as_bytes())
}

// ---- status: what lume-run runs, for lume-logd ----

/// Writes the status word (`ui`, `game:<runner>`, `off`) and an end of line in `dir`. Errors
/// are ignored: the status only labels the logs.
pub fn write_status(dir: &Path, status: &str) {
    let _ = std::fs::write(paths::STATUS.under(dir), format!("{status}\n"));
}

// ---- hud: the status bar across games ----

/// The status bar shows in the next game: the file in `dir` says `1`. No file (the boot) is
/// hidden.
pub fn hud_shown(dir: &Path) -> bool {
    std::fs::read_to_string(paths::HUD.under(dir)).is_ok_and(|t| t.trim() == "1")
}

/// Keeps the bar's state in `dir` for the next game; errors are ignored.
pub fn set_hud_shown(dir: &Path, shown: bool) {
    let _ = std::fs::write(paths::HUD.under(dir), if shown { "1\n" } else { "0\n" });
}

// ---- the game's own files ----

/// The core options file of a match in `dir` (the `core_options_path` of the session).
pub fn link_core_options(dir: &Path) -> PathBuf {
    paths::LINK_CORE_OPTIONS.under(dir)
}

/// The file RetroArch reads its listening address from when it starts hosting in the running
/// game (`LUME_NETPLAY_BIND`, RetroArch patch 0030), in `dir`.
pub fn link_bind(dir: &Path) -> PathBuf {
    paths::LINK_BIND.under(dir)
}

/// Writes that address whole in `dir`; None takes the file away (no host may start).
pub fn write_link_bind(dir: &Path, address: Option<std::net::IpAddr>) -> io::Result<()> {
    let file = link_bind(dir);
    match address {
        Some(ip) => crate::atomic::write(&file, format!("{ip}\n").as_bytes()),
        None => match std::fs::remove_file(&file) {
            Err(e) if e.kind() != io::ErrorKind::NotFound => Err(e),
            _ => Ok(()),
        },
    }
}

/// The saves folder of a match without the game in `dir` (discarded with the game).
pub fn single_pak(dir: &Path) -> PathBuf {
    paths::SINGLE_PAK.under(dir)
}

/// Where a standalone emulator says its save states are (`LUME_STATE_INFO`), in `dir`.
pub fn state_info(dir: &Path) -> PathBuf {
    paths::STATE_INFO.under(dir)
}

/// The slot lume-run wants for the emulator's next save or load (`LUME_STATE_SLOT`), in `dir`.
pub fn state_slot(dir: &Path) -> PathBuf {
    paths::STATE_SLOT.under(dir)
}

/// Mesa's shader cache of the games in `dir` (the RAM copy of the card folder).
pub fn mesa_games(dir: &Path) -> PathBuf {
    paths::MESA.under(dir)
}

/// Mesa's shader cache of the interface and the helpers in `dir`, never stored.
pub fn mesa_ui(dir: &Path) -> PathBuf {
    paths::MESA_UI.under(dir)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_files_keep_their_names_and_formats() {
        let d = crate::testdir::TestDir::create("lume-rundir");
        // launch: written whole, taken once
        assert!(take_launch(&d).is_err());
        write_launch(&d, "kind=game\nsystem=snes\n").unwrap();
        assert_eq!(std::fs::read_to_string(d.join("launch")).unwrap(), "kind=game\nsystem=snes\n");
        assert_eq!(take_launch(&d).unwrap(), "kind=game\nsystem=snes\n");
        assert!(!d.join("launch").exists());
        // state
        assert_eq!(read_ui_state(&d), None);
        write_ui_state(&d, "screen=grid\n").unwrap();
        assert_eq!(read_ui_state(&d).as_deref(), Some("screen=grid\n"));
        assert!(d.join("state").exists());
        // status, for lume-logd (logd.c reads the first word)
        write_status(&d, "game:retroarch");
        assert_eq!(std::fs::read_to_string(d.join("status")).unwrap(), "game:retroarch\n");
        // hud: no file is hidden
        assert!(!hud_shown(&d));
        set_hud_shown(&d, true);
        assert_eq!(std::fs::read_to_string(d.join("hud")).unwrap(), "1\n");
        assert!(hud_shown(&d));
        set_hud_shown(&d, false);
        assert!(!hud_shown(&d));
        // link-bind: one address and an end of line, or no file
        write_link_bind(&d, Some("10.55.8.214".parse().unwrap())).unwrap();
        assert_eq!(std::fs::read_to_string(d.join("link-bind")).unwrap(), "10.55.8.214\n");
        write_link_bind(&d, None).unwrap();
        write_link_bind(&d, None).unwrap();
        assert!(!link_bind(&d).exists());
        // the names the shell, RetroArch and the emulators see
        let names: Vec<PathBuf> = [link_core_options(&d), single_pak(&d), state_info(&d), state_slot(&d), mesa_games(&d), mesa_ui(&d)].to_vec();
        let names: Vec<String> = names.iter().map(|p| p.strip_prefix(&*d).unwrap().display().to_string()).collect();
        assert_eq!(names, ["link-core-options.opt", "single-pak", "state-info", "state-slot", "mesa", "mesa-ui"]);
    }
}
