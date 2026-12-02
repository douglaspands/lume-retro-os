//! Manual time set request and the mark "time set by a real source" (openspec
//! launcher-adjustments 3.2, docs/LAUNCHER.md "Pedido de acerto da hora").
//!
//! The launcher runs as the user `game` and cannot set the clock. It writes the request
//! `$LUME_RUN/clock/set` (default `/run/lume/clock/set`, folder root:game 0770): one line, the
//! epoch in decimal seconds (UTC). The root service `lume-clock` (`clock-request`) checks it,
//! calls `lume-clock set <epoch> manual` and answers in `$LUME_RUN/clock/status` with
//! `ok <epoch>` or `fail <reason>`.
//!
//! `lume-clock` keeps the mark `ROMS/system/clock-set` (`$LUME_STORAGE/system/clock-set`), one
//! line `<source> <epoch>`, written by every real source (`pc`, `ntp`, `manual`) and removed
//! when a restore falls back to the build date. While it is missing the launcher shows no clock.
//!
//! This module is the frozen contract on the launcher side; the service writes these files.

use std::fs;
use std::io;
use std::path::{Path, PathBuf};

use crate::{atomic, paths};

/// The service refuses a time after this (2100-01-01 00:00:00 UTC), as `lume-clock` does.
pub const MAX_EPOCH: u64 = 4_102_444_800;
/// The earliest time the launcher asks for (2020-01-01 00:00:00 UTC). The service is stricter:
/// it also refuses a time before the image's build date (`fail before the build date`).
pub const MIN_EPOCH: u64 = 1_577_836_800;

/// The mark: which real source set the time last, and the time it set.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Mark {
    pub source: String,
    pub epoch: u64,
}

impl Mark {
    /// Parses the mark file; anything that is not `<source> <epoch>` (source one lowercase
    /// word) is `None`.
    pub fn parse(text: &str) -> Option<Mark> {
        let line = text.lines().next()?.trim();
        let mut it = line.split(' ');
        let source = it.next()?;
        let epoch = it.next()?;
        if it.next().is_some() || source.is_empty() || !source.bytes().all(|b| b.is_ascii_lowercase()) {
            return None;
        }
        if epoch.is_empty() || !epoch.bytes().all(|b| b.is_ascii_digit()) {
            return None;
        }
        Some(Mark { source: source.to_string(), epoch: epoch.parse().ok()? })
    }
}

/// Content of `$LUME_RUN/clock/status`.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Status {
    /// `ok <epoch>`: the time was set.
    Ok(u64),
    /// `fail <reason>`: the request was refused or the time could not be set.
    Fail(String),
}

impl Status {
    pub fn parse(text: &str) -> Option<Status> {
        let line = text.lines().next()?.trim();
        if let Some(rest) = line.strip_prefix("ok ") {
            return rest.trim().parse::<u64>().ok().map(Status::Ok);
        }
        if let Some(rest) = line.strip_prefix("fail ") {
            let reason = rest.trim();
            return (!reason.is_empty()).then(|| Status::Fail(reason.to_string()));
        }
        None
    }
}

/// Request folder: `$LUME_RUN/clock` (default `/run/lume/clock`).
pub fn request_dir() -> PathBuf {
    std::env::var_os("LUME_RUN").map(PathBuf::from).unwrap_or_else(|| PathBuf::from("/run/lume")).join("clock")
}

/// The mark: `$LUME_STORAGE/system/clock-set` (ROMS/system/clock-set).
pub fn mark_path() -> PathBuf {
    paths::storage().join("system/clock-set")
}

fn read_mark_at(path: &Path) -> Option<Mark> {
    Mark::parse(&fs::read_to_string(path).ok()?)
}

/// The mark, `None` when missing or invalid.
pub fn read_mark() -> Option<Mark> {
    read_mark_at(&mark_path())
}

/// True when a real source (cable, network or the manual set) set the time since the image:
/// the launcher shows its clock only then.
pub fn clock_was_set() -> bool {
    read_mark().is_some()
}

/// True when the launcher may ask for `epoch` (the service still checks the build date).
pub fn epoch_in_range(epoch: u64) -> bool {
    (MIN_EPOCH..=MAX_EPOCH).contains(&epoch)
}

/// [`request_clock_set`] with the request folder given (the launcher's, movable in tests).
pub fn request_at(dir: &Path, epoch: u64) -> io::Result<()> {
    if !epoch_in_range(epoch) {
        return Err(io::Error::new(io::ErrorKind::InvalidInput, format!("epoch {epoch} out of range")));
    }
    // the service makes the folder; without it there is no service to answer
    if !dir.is_dir() {
        return Err(io::Error::new(io::ErrorKind::NotFound, format!("{} missing", dir.display())));
    }
    // the answer of an earlier request must not read as this one's
    let _ = fs::remove_file(dir.join("status"));
    // hidden temporary renamed to "set": the service sees one whole file (inotify moved_to)
    atomic::write(&dir.join("set"), format!("{epoch}\n").as_bytes())
}

/// Launcher side: asks the service to set the time to `epoch` (seconds, UTC). Errors: out of
/// range (`InvalidInput`), no service (`NotFound`), or the write failed. The answer comes later
/// in [`read_status`].
pub fn request_clock_set(epoch: u64) -> io::Result<()> {
    request_at(&request_dir(), epoch)
}

/// [`read_status`] with the request folder given.
pub fn read_status_at(dir: &Path) -> Option<Status> {
    Status::parse(&fs::read_to_string(dir.join("status")).ok()?)
}

/// The service's answer to the last request; `None` while there is none (or it is invalid).
pub fn read_status() -> Option<Status> {
    read_status_at(&request_dir())
}

#[cfg(test)]
mod tests {
    use super::*;

    fn tmpdir(name: &str) -> PathBuf {
        let d = std::env::temp_dir().join(format!("lume-clock-{name}-{}", std::process::id()));
        let _ = fs::remove_dir_all(&d);
        fs::create_dir_all(&d).unwrap();
        d
    }

    #[test]
    fn mark_parses_every_source() {
        for s in ["pc", "ntp", "manual"] {
            assert_eq!(
                Mark::parse(&format!("{s} 1795000000\n")),
                Some(Mark { source: s.into(), epoch: 1_795_000_000 })
            );
        }
        assert_eq!(Mark::parse("manual 1795000000"), Some(Mark { source: "manual".into(), epoch: 1_795_000_000 }));
    }

    #[test]
    fn mark_invalid_is_none() {
        for bad in ["", "\n", "manual", "manual ", "1795000000", "Manual 1", "man ual 1", "manual -1", "manual 1x",
            "manual 1 2", "manual  1", "manual 99999999999999999999999"] {
            assert_eq!(Mark::parse(bad), None, "{bad:?}");
        }
    }

    #[test]
    fn mark_file_missing_or_garbage_is_not_set() {
        let d = tmpdir("mark");
        let p = d.join("system/clock-set");
        assert_eq!(read_mark_at(&p), None);
        fs::create_dir_all(p.parent().unwrap()).unwrap();
        fs::write(&p, "garbage").unwrap();
        assert_eq!(read_mark_at(&p), None);
        fs::write(&p, "manual 1795000000\n").unwrap();
        assert_eq!(read_mark_at(&p), Some(Mark { source: "manual".into(), epoch: 1_795_000_000 }));
        let _ = fs::remove_dir_all(&d);
    }

    #[test]
    fn status_parses() {
        assert_eq!(Status::parse("ok 1795000000\n"), Some(Status::Ok(1_795_000_000)));
        assert_eq!(Status::parse("fail before the build date\n"), Some(Status::Fail("before the build date".into())));
        for bad in ["", "ok", "ok x", "fail", "fail \n", "running", "OK 1"] {
            assert_eq!(Status::parse(bad), None, "{bad:?}");
        }
    }

    #[test]
    fn range() {
        assert!(!epoch_in_range(0));
        assert!(!epoch_in_range(MIN_EPOCH - 1));
        assert!(epoch_in_range(MIN_EPOCH));
        assert!(epoch_in_range(1_795_000_000));
        assert!(epoch_in_range(MAX_EPOCH));
        assert!(!epoch_in_range(MAX_EPOCH + 1));
    }

    #[test]
    fn request_writes_one_line_and_clears_the_old_status() {
        let d = tmpdir("req");
        fs::write(d.join("status"), "ok 1\n").unwrap();
        assert_eq!(read_status_at(&d), Some(Status::Ok(1)));
        request_at(&d, 1_795_000_000).unwrap();
        assert_eq!(fs::read_to_string(d.join("set")).unwrap(), "1795000000\n");
        assert_eq!(read_status_at(&d), None);
        // only the request is left (no temporary)
        let names: Vec<_> = fs::read_dir(&d).unwrap().map(|e| e.unwrap().file_name()).collect();
        assert_eq!(names, vec![std::ffi::OsString::from("set")]);
        let _ = fs::remove_dir_all(&d);
    }

    #[test]
    fn request_refused_out_of_range_or_without_the_service() {
        let d = tmpdir("refuse");
        assert_eq!(request_at(&d, 12345).unwrap_err().kind(), io::ErrorKind::InvalidInput);
        assert_eq!(request_at(&d, MAX_EPOCH + 1).unwrap_err().kind(), io::ErrorKind::InvalidInput);
        assert!(!d.join("set").exists());
        assert_eq!(request_at(&d.join("missing"), 1_795_000_000).unwrap_err().kind(), io::ErrorKind::NotFound);
        assert!(!d.join("missing").exists());
        let _ = fs::remove_dir_all(&d);
    }
}
