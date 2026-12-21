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
    if let Ok(mut f) = std::fs::OpenOptions::new().create(true).append(true).open(dir.join(PENDING)) {
        let _ = f.write_all(line.as_bytes());
    }
}
