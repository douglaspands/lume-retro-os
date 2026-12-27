//! Lines of the events log in the format of `event` in logs.sh (docs/LOGS.md):
//! `<time> <boot> <category> <OK|FAIL> <detail>`, appended to
//! `$LUME_RUN/logs/events.pending` (the session creates it writable by the game user).
//! English only, and never a game name or path.

use std::io::Write;
use std::path::{Path, PathBuf};

/// The logs folder (`$LUME_RUN/logs`).
pub fn logs_dir() -> PathBuf {
    crate::paths::LOGS.path()
}

/// The file of the events not yet on the card, in the logs folder.
const PENDING: &str = "events.pending";

/// The live events of this boot, `$LUME_RUN/logs/events.pending`: every writer appends to it,
/// and lume-logd moves it to the card's `events.log` now and then (the next event makes it
/// again). Who follows the events (`lume-ctl watch`) reads it from where it left off.
pub fn pending_path() -> PathBuf {
    logs_dir().join(PENDING)
}

/// Local time as `YYYY-MM-DDTHH:MM:SS`.
pub fn now() -> String {
    crate::time::iso_now()
}

/// Appends one event; errors are ignored (logs never stop the launcher).
pub fn append(category: &str, ok: bool, detail: &str) {
    append_in(&logs_dir(), category, ok, detail);
}

/// [`append`] to the logs folder `dir` (`<run>/logs`): its `boot-n` names the boot, the line
/// goes to its `events.pending`.
pub fn append_in(dir: &Path, category: &str, ok: bool, detail: &str) {
    let boot = std::fs::read_to_string(dir.join("boot-n")).map(|s| s.trim().to_string()).unwrap_or_default();
    let boot = if boot.is_empty() { "0".to_string() } else { boot };
    let line = format!("{} {boot} {category} {} {detail}\n", now(), if ok { "OK" } else { "FAIL" });
    let _ = std::fs::create_dir_all(dir);
    // the services make the file again after each flush: refused for the moment before it is
    // open to every user, so a few more tries (50 ms at most), then the line is dropped
    for _ in 0..REFUSED_TRIES {
        match std::fs::OpenOptions::new().create(true).append(true).open(dir.join(PENDING)) {
            Ok(mut f) => {
                let _ = f.write_all(line.as_bytes());
                return;
            }
            Err(e) if e.kind() == std::io::ErrorKind::PermissionDenied => std::thread::sleep(REFUSED_WAIT),
            Err(_) => return,
        }
    }
}

const REFUSED_TRIES: u32 = 10;
const REFUSED_WAIT: std::time::Duration = std::time::Duration::from_millis(5);

#[cfg(test)]
mod tests {
    use super::*;
    use std::os::unix::fs::PermissionsExt;

    #[test]
    fn a_buffer_closed_for_a_moment_does_not_lose_the_line() {
        let d = crate::testdir::TestDir::create("events-refused");
        let p = d.join(PENDING);
        std::fs::write(&p, "").unwrap();
        std::fs::set_permissions(&p, std::fs::Permissions::from_mode(0o444)).unwrap();
        let q = p.clone();
        let opener = std::thread::spawn(move || {
            std::thread::sleep(std::time::Duration::from_millis(12));
            std::fs::set_permissions(&q, std::fs::Permissions::from_mode(0o666)).unwrap();
        });
        append_in(&d, "game", true, "snes retroarch x start");
        opener.join().unwrap();
        let text = std::fs::read_to_string(&p).unwrap();
        assert!(text.ends_with(" 0 game OK snes retroarch x start\n") && text.lines().count() == 1, "{text}");
    }
}
