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
//! link-notice  lume-run   "<word>\n" a start lume-run refused, for the launcher (P-150)
//! ```

use std::io;
use std::net::SocketAddr;
use std::path::Path;

use crate::catalog::LinkRole;

/// The flag of a game open that links by itself: the game's pid and an end of line.
/// `usb-gadget` on the R36S probes the cable for another console only while it exists and that
/// process lives.
pub const AUTO_FLAG: &str = "link-auto";

/// The file a core writes while the game waits for a link (the gpsp patch of lume-link 5.7): the
/// core's pid and an end of line, written when the game switches the serial port to
/// multiplayer mode and removed when it leaves it or the core unloads.
pub const WANT_FLAG: &str = "link-want";

/// The file lume-run writes when an automatic match of a `core_options` core begins: one line,
/// `server <ip> <port>` on the center or `client <ip> <port>` on the member. The core (gambatte
/// patch 0002) reads it while its game uses the serial port; removing it takes the cable away.
pub const CABLE_FILE: &str = "link-cable";

/// The flag of the search from the Lume menu (5.4): lume-run's pid and an end of line, read by
/// `usb-gadget` (root).
pub const SEARCH_FLAG: &str = "link-search";

/// The file lume-run leaves for the launcher when it did not open a game it was asked to (one
/// word and an end of line: `no_bios`); the launcher shows its sheet and removes the file.
pub const NOTICE_FILE: &str = "link-notice";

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
    }
}
