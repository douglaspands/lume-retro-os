//! The signals of a running game in the launcher's runtime folder (`$XDG_RUNTIME_DIR/lume`,
//! `/run/user/<uid>/lume`, [`crate::paths::runtime`]): small files that lume-run, the cores,
//! the launcher and `usb-gadget` (root, which reads `link-auto` and `link-search` by these
//! names) leave for each other. The names and formats are fixed here (docs/LUME-LINK.md).
//!
//! ```text
//! link-auto    lume-run   "<pid>\n"  a game that links by itself waits for a link (5.5, 5.7)
//! link-want    the core   "<pid>\n"  the game is in its link menu (gpsp patch, 5.7)
//! link-cable   lume-run   "server|client <ip> <port>\n"  the core's own cable (gambatte, 8.3)
//! link-search  lume-run   "<pid>\n"  look for another console on the direct cable (5.4)
//! link-notice  lume-run   "<word>\n" a start lume-run refused, for the launcher (P-150), or a
//!                                    game of card 2 it closed (second-card D11)
//! link-accept  lume-run   "<invite>\n"  an invitation accepted over a game, for the launcher
//! ```
//!
//! They stay in the user's folder and out of the line contract of `/run/lume/<service>/`
//! (lume-integration D3, docs/SERVICOS.md section 6): the core runs as `game`, without
//! permission in `/run/lume`, and reads them with a `sscanf` or a `read` of one line. Their
//! format is version [`VERSION`], with no version line in the file (an older core reading a
//! `version` line would take it for its own line): a new format takes a new file name, and the
//! old name keeps its old format for the cores of the build before. Every file is written whole
//! (a rename) by the Rust side, and one a dead process left is ignored (its pid).
//!
//! The sample lines both sides test are in `lume-core/samples/`: `link-flag` (the pid files,
//! written here and read by `usb-gadget`, tests/usb/test_usb_gadget.sh, and the `link-want` the
//! core writes) and `link-cable` (written here, read by the gambatte patch:
//! tests/unit/test_link_signals.py).

use std::io;
use std::net::SocketAddr;
use std::path::Path;

use crate::catalog::LinkRole;

/// The format of every signal file, declared (never written in the files): changing one is a new
/// file name, never a new meaning for an old one.
pub const VERSION: u32 = 1;

/// The flag of a game open that links by itself: the game's pid and an end of line.
/// `usb-gadget` on the R36S probes the cable for another console only while it exists and that
/// process lives.
pub const AUTO_FLAG: &str = crate::paths::LINK_AUTO.name;

/// The file a core writes while the game waits for a link (the gpsp patch of lume-link 5.7): the
/// core's pid and an end of line, written when the game switches the serial port to
/// multiplayer mode and removed when it leaves it or the core unloads.
pub const WANT_FLAG: &str = crate::paths::LINK_WANT.name;

/// The file lume-run writes when an automatic match of a `core_options` core begins: one line,
/// `server <ip> <port>` on the center or `client <ip> <port>` on the member. The core (gambatte
/// patch 0002) reads it while its game uses the serial port; removing it takes the cable away.
pub const CABLE_FILE: &str = crate::paths::LINK_CABLE.name;

/// The flag of the search from the Lume menu (5.4): lume-run's pid and an end of line, read by
/// `usb-gadget` (root).
pub const SEARCH_FLAG: &str = crate::paths::LINK_SEARCH.name;

/// The file lume-run leaves for the launcher when it did not open a game it was asked to (one
/// word and an end of line: `no_bios`, or one of the three of card 2 below), or closed one because
/// its card came out; the launcher shows why and removes the file.
pub const NOTICE_FILE: &str = crate::paths::LINK_NOTICE.name;

/// The words of [`NOTICE_FILE`] for a game of card 2 (second-card D11, D19).
/// The card came out, or stopped being `ready`, with the game open: the game was closed.
pub const NOTICE_CARD2_OUT: &str = "card2_out";
/// The game was not opened: card 2 is leaving, or is not in use.
pub const NOTICE_CARD2_NOT_READY: &str = "card2_not_ready";
/// The game was not opened: a port opens from card 1 only.
pub const NOTICE_CARD2_PORT: &str = "card2_port";
/// A game of card 2 closed, and what was pending could not be written: its last save may be lost.
pub const NOTICE_CARD2_NOT_SAVED: &str = "card2_not_saved";
/// A game of card 2 closed. Nothing to show: only if the check that follows it finds a card that
/// fails does the launcher say that the last save may be lost.
pub const NOTICE_CARD2_CLOSED: &str = "card2_closed";

/// The file lume-run leaves for the launcher when the player accepted an invitation over an
/// open game (its number and an end of line): the launcher, which comes back as that game
/// closes, answers it and opens the game with no more questions, and removes the file.
pub const ACCEPT_FILE: &str = crate::paths::LINK_ACCEPT.name;

/// The flag at `path` holds the pid of a living process (a file a crashed process left, or
/// garbage, does not count; a process of another user does: EPERM).
pub fn read_pid_flag(path: &Path) -> bool {
    let Ok(s) = std::fs::read_to_string(path) else { return false };
    let Ok(pid) = s.trim().parse::<libc::pid_t>() else { return false };
    pid > 0 && (unsafe { libc::kill(pid, 0) } == 0 || io::Error::last_os_error().raw_os_error() == Some(libc::EPERM))
}

/// Writes the flag at `path` whole: `pid` and an end of line.
pub fn write_pid_flag(path: &Path, pid: i32) -> io::Result<()> {
    crate::atomic::replace(path, format!("{pid}\n").as_bytes())
}

/// [`AUTO_FLAG`] in `dir` is there (whoever wrote it).
pub fn auto_set(dir: &Path) -> bool {
    dir.join(AUTO_FLAG).exists()
}

/// Writes [`AUTO_FLAG`] in `dir`: the game of `pid` waits for a link.
pub fn set_auto(dir: &Path, pid: i32) -> io::Result<()> {
    write_pid_flag(&dir.join(AUTO_FLAG), pid)
}

/// Removes [`AUTO_FLAG`] from `dir`.
pub fn clear_auto(dir: &Path) {
    let _ = std::fs::remove_file(dir.join(AUTO_FLAG));
}

/// The core says the game waits for a link: [`WANT_FLAG`] in `dir` holds a living pid.
pub fn link_wanted(dir: &Path) -> bool {
    read_pid_flag(&dir.join(WANT_FLAG))
}

/// Removes [`WANT_FLAG`] from `dir` (one a crashed core left does not count for the next game).
pub fn clear_want(dir: &Path) {
    let _ = std::fs::remove_file(dir.join(WANT_FLAG));
}

/// Writes [`SEARCH_FLAG`] in `dir`: `usb-gadget` looks for another console for the game of `pid`.
pub fn ask_search(dir: &Path, pid: i32) -> io::Result<()> {
    write_pid_flag(&dir.join(SEARCH_FLAG), pid)
}

/// Removes [`SEARCH_FLAG`] from `dir`.
pub fn end_search(dir: &Path) {
    let _ = std::fs::remove_file(dir.join(SEARCH_FLAG));
}

/// The line of [`CABLE_FILE`].
pub fn cable_line(role: LinkRole, server: SocketAddr) -> String {
    let side = if role == LinkRole::Center { "server" } else { "client" };
    format!("{side} {} {}\n", server.ip(), server.port())
}

/// Writes [`CABLE_FILE`] in `dir` whole (a rename: the core never reads half a line).
pub fn write_cable(dir: &Path, role: LinkRole, server: SocketAddr) -> io::Result<()> {
    crate::atomic::replace(&dir.join(CABLE_FILE), cable_line(role, server).as_bytes())
}

/// Takes the cable away; true when there was one.
pub fn remove_cable(dir: &Path) -> bool {
    std::fs::remove_file(dir.join(CABLE_FILE)).is_ok()
}

/// Leaves the launcher the word of [`NOTICE_FILE`] in `dir`.
pub fn write_notice(dir: &Path, word: &str) -> io::Result<()> {
    crate::atomic::replace(&dir.join(NOTICE_FILE), format!("{word}\n").as_bytes())
}

/// The text of [`NOTICE_FILE`] in `dir`, once: the file is removed. None without one.
pub fn take_notice(dir: &Path) -> Option<String> {
    let path = dir.join(NOTICE_FILE);
    let text = std::fs::read_to_string(&path).ok()?;
    let _ = std::fs::remove_file(&path);
    Some(text)
}

/// Leaves the launcher the invitation accepted over a game, in `dir`.
pub fn write_accept(dir: &Path, invite: u32) -> io::Result<()> {
    crate::atomic::replace(&dir.join(ACCEPT_FILE), format!("{invite}\n").as_bytes())
}

/// The invitation of [`ACCEPT_FILE`] in `dir`, once: the file is removed. None without one
/// (or with something else in it).
pub fn take_accept(dir: &Path) -> Option<u32> {
    let path = dir.join(ACCEPT_FILE);
    let text = std::fs::read_to_string(&path).ok()?;
    let _ = std::fs::remove_file(&path);
    text.trim().parse().ok()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_flags_and_files_keep_their_formats() {
        let d = crate::testdir::TestDir::create("lume-signals");
        assert!(!read_pid_flag(&d.join(WANT_FLAG)));
        write_pid_flag(&d.join(SEARCH_FLAG), std::process::id() as i32).unwrap();
        assert_eq!(std::fs::read_to_string(d.join(SEARCH_FLAG)).unwrap(), format!("{}\n", std::process::id()));
        assert!(read_pid_flag(&d.join(SEARCH_FLAG)));
        let server: SocketAddr = "10.55.237.17:56400".parse().unwrap();
        write_cable(&d, LinkRole::Center, server).unwrap();
        assert_eq!(std::fs::read_to_string(d.join(CABLE_FILE)).unwrap(), "server 10.55.237.17 56400\n");
        assert!(remove_cable(&d) && !remove_cable(&d));
        assert_eq!(take_notice(&d), None);
        write_notice(&d, "no_bios").unwrap();
        assert_eq!(take_notice(&d).as_deref(), Some("no_bios\n"));
        assert!(!d.join(NOTICE_FILE).exists());
        assert_eq!(take_accept(&d), None);
        write_accept(&d, 16777219).unwrap();
        assert_eq!(std::fs::read_to_string(d.join("link-accept")).unwrap(), "16777219\n");
        assert_eq!((take_accept(&d), take_accept(&d)), (Some(16777219), None), "once");
        std::fs::write(d.join(ACCEPT_FILE), "x\n").unwrap();
        assert_eq!(take_accept(&d), None);
    }

    #[test]
    fn the_flags_are_set_and_cleared_by_name() {
        let d = crate::testdir::TestDir::create("lume-signals-flags");
        let me = std::process::id() as i32;
        assert!(!auto_set(&d));
        set_auto(&d, me).unwrap();
        assert!(auto_set(&d));
        assert_eq!(std::fs::read_to_string(d.join("link-auto")).unwrap(), format!("{me}\n"));
        clear_auto(&d);
        assert!(!auto_set(&d));
        assert!(!link_wanted(&d));
        std::fs::write(d.join("link-want"), format!("{me}\n")).unwrap();
        assert!(link_wanted(&d));
        clear_want(&d);
        assert!(!link_wanted(&d) && !d.join("link-want").exists());
        ask_search(&d, me).unwrap();
        assert_eq!(std::fs::read_to_string(d.join("link-search")).unwrap(), format!("{me}\n"));
        end_search(&d);
        assert!(!d.join("link-search").exists());
        // the names the shell and the core patches use
        assert_eq!([AUTO_FLAG, WANT_FLAG, CABLE_FILE, SEARCH_FLAG, NOTICE_FILE], ["link-auto", "link-want", "link-cable", "link-search", "link-notice"]);
    }

    /// The pid files, as the sample both sides test: the shell suite writes `link-auto` and
    /// `link-search` from it for usb-gadget, and the cores write `link-want` with `"%d\n"`.
    const FLAG_SAMPLE: &str = include_str!("../samples/link-flag");
    /// The line the gambatte patch reads with `sscanf("%15s %63s %d")`.
    const CABLE_SAMPLE: &str = include_str!("../samples/link-cable");

    #[test]
    fn the_signals_are_the_samples_of_both_sides() {
        assert_eq!(VERSION, 1);
        let d = crate::testdir::TestDir::create("lume-signals-samples");
        // what this side writes is the sample, byte for byte
        set_auto(&d, 4242).unwrap();
        ask_search(&d, 4242).unwrap();
        write_pid_flag(&d.join(WANT_FLAG), 4242).unwrap();
        for name in [AUTO_FLAG, SEARCH_FLAG, WANT_FLAG] {
            assert_eq!(std::fs::read_to_string(d.join(name)).unwrap(), FLAG_SAMPLE, "{name}");
        }
        write_cable(&d, LinkRole::Center, "10.55.237.17:56400".parse().unwrap()).unwrap();
        assert_eq!(std::fs::read_to_string(d.join(CABLE_FILE)).unwrap(), CABLE_SAMPLE);
        // and what the other side writes in the sample's format is read here: the core's
        // `link-want` of a living process
        std::fs::write(d.join(WANT_FLAG), FLAG_SAMPLE.replace("4242", &std::process::id().to_string())).unwrap();
        assert!(link_wanted(&d));
        // nothing a shell `read -r pid` would split otherwise: one line, digits only
        assert!(FLAG_SAMPLE.ends_with('\n') && FLAG_SAMPLE.trim_end().bytes().all(|b| b.is_ascii_digit()));
        assert_eq!(CABLE_SAMPLE.split_whitespace().count(), 3);
    }
}
