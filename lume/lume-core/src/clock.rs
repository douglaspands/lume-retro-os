//! Manual time set request and the mark "time set by a real source" (openspec
//! launcher-adjustments 3.2, lume-integration 3.4; docs/LAUNCHER.md "Pedido de acerto da hora",
//! docs/SERVICOS.md section 10).
//!
//! The launcher runs as the user `game` and cannot set the clock. It writes one line to the FIFO
//! `$LUME_RUN/clock/cmd` (default `/run/lume/clock/cmd`, root:game 0620; the contract of
//! docs/SERVICOS.md section 19, `contract::Service::send`): `set <epoch>`, the epoch in decimal
//! seconds (UTC). The root service `lume-clock` (`clock-request`) checks it, calls `lume-clock set
//! <epoch> manual` and answers in the key `result` of `$LUME_RUN/clock/state`, which names the
//! request it answers, so an answer of an earlier request is never taken for this one's:
//!
//! ```text
//! version 1
//! result 1766340000 ok
//! pid 812
//! ```
//!
//! or `result 1766340000 fail before the build date`; a request that is no epoch is answered
//! `result - fail not an epoch`.
//!
//! `lume-clock` keeps the mark `ROMS/system/clock-set` (`$LUME_STORAGE/system/clock-set`), one
//! line `<source> <epoch>`, written by every real source (`pc`, `ntp`, `manual`) and removed
//! when a restore falls back to the build date. While it is missing the launcher shows no clock.
//!
//! This module is the frozen contract on the launcher side; the service writes these files. The
//! shell writer's sample is in `tests/clock/test_clock_request.sh`.

use std::fs;
use std::io;
use std::path::{Path, PathBuf};

use crate::contract::{SendError, Service};
use crate::paths;

/// The state versions this build reads; the service writes the last one.
pub const VERSIONS: &[u32] = &[1];
/// The key of the state with the answer to the last request.
pub const KEY_RESULT: &str = "result";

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

/// The answer to a request: the value of the key `result` is `<epoch> ok` or `<epoch> fail
/// <reason>` (`-` instead of the epoch for a request that was none).
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Status {
    /// the time was set to the epoch of the request
    Ok(u64),
    /// the request was refused or the time could not be set
    Fail(String),
}

impl Status {
    /// The value of the key `result`: the epoch it answers (None for `-`) and the status; None
    /// for anything else.
    pub fn parse(value: &str) -> Option<(Option<u64>, Status)> {
        let (epoch, rest) = value.split_once(' ')?;
        let asked = match epoch {
            "-" => None,
            e if !e.is_empty() && e.bytes().all(|b| b.is_ascii_digit()) => Some(e.parse::<u64>().ok()?),
            _ => return None,
        };
        if rest == "ok" {
            return Some((asked, Status::Ok(asked?)));
        }
        let reason = rest.strip_prefix("fail ")?.trim();
        (!reason.is_empty()).then(|| (asked, Status::Fail(reason.to_string())))
    }
}

/// The service folder: `$LUME_RUN/clock` (default `/run/lume/clock`), with `state` and `cmd`.
pub fn request_dir() -> PathBuf {
    crate::paths::CLOCK.path()
}

/// The service in the folder `dir` (the launcher's, movable in tests).
pub fn service_in(dir: &Path) -> Service {
    Service::at("clock", dir.to_path_buf(), VERSIONS)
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

/// True when the clock of the card at `storage` can be believed: a real source set it, and the
/// console did not lose it since (`system/clock-lost`, written by `lume-clock restore`).
pub fn clock_is_right_at(storage: &Path) -> bool {
    read_mark_at(&storage.join("system/clock-set")).is_some() && !storage.join("system/clock-lost").exists()
}

/// True when the launcher may ask for `epoch` (the service still checks the build date).
pub fn epoch_in_range(epoch: u64) -> bool {
    (MIN_EPOCH..=MAX_EPOCH).contains(&epoch)
}

/// The line of the request for `epoch`.
pub fn request_line(epoch: u64) -> String {
    format!("set {epoch}")
}

/// [`request_clock_set`] with the service folder given (the launcher's, movable in tests).
pub fn request_at(dir: &Path, epoch: u64) -> io::Result<()> {
    if !epoch_in_range(epoch) {
        return Err(io::Error::new(io::ErrorKind::InvalidInput, format!("epoch {epoch} out of range")));
    }
    service_in(dir).send(&request_line(epoch)).map_err(|e| match e {
        SendError::NotRunning => io::Error::new(io::ErrorKind::NotFound, e),
        SendError::Busy => io::Error::new(io::ErrorKind::WouldBlock, e),
        SendError::Invalid(_) => io::Error::new(io::ErrorKind::InvalidInput, e),
        SendError::Io(k) => io::Error::new(k, e),
    })
}

/// Launcher side: asks the service to set the time to `epoch` (seconds, UTC), without waiting.
/// Errors: out of range (`InvalidInput`), no service (`NotFound`), the FIFO full (`WouldBlock`).
/// The answer comes later in [`read_status`].
pub fn request_clock_set(epoch: u64) -> io::Result<()> {
    request_at(&request_dir(), epoch)
}

/// [`read_status`] with the service folder given.
pub fn read_status_at(dir: &Path, epoch: u64) -> Option<Status> {
    let state = service_in(dir).reader("lume").read().ok()?;
    let answer = state.values(KEY_RESULT).filter_map(Status::parse).find_map(|(asked, status)| (asked == Some(epoch)).then_some(status));
    answer
}

/// The service's answer to the request for `epoch`; `None` while there is none: the state of
/// the service holds the answer to the last request only, and says which request it answers, so
/// the answer of an earlier one never reads as this one's. (A request that was no epoch is
/// answered `-`, which no launcher request matches.)
pub fn read_status(epoch: u64) -> Option<Status> {
    read_status_at(&request_dir(), epoch)
}

#[cfg(test)]
mod tests {
    use super::*;

    fn tmpdir(name: &str) -> crate::testdir::TestDir {
        crate::testdir::TestDir::create(&format!("lume-clock-{name}"))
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
    fn result_parses() {
        assert_eq!(Status::parse("1795000000 ok"), Some((Some(1_795_000_000), Status::Ok(1_795_000_000))));
        assert_eq!(Status::parse("1795000000 fail before the build date"), Some((Some(1_795_000_000), Status::Fail("before the build date".into()))));
        assert_eq!(Status::parse("- fail not an epoch"), Some((None, Status::Fail("not an epoch".into()))));
        for bad in ["", "ok", "1795000000", "1795000000 ", "1795000000 ok 1", "1795000000 fail", "1795000000 fail ", "- ok", "x ok", "-5 ok", "1795000000 running", "1795000000 OK", "99999999999999999999 ok"] {
            assert_eq!(Status::parse(bad), None, "{bad:?}");
        }
    }

    /// What `clock-request` writes after a request that set the time, a refused one and a request
    /// that was no epoch (tests/clock/test_clock_request.sh checks the shell's text against this
    /// same sample): the reader's side of the contract.
    const SAMPLE: &str = "version 1\nresult 1795000000 ok\npid 1\n";

    #[test]
    fn the_state_the_shell_writes_is_read() {
        let d = tmpdir("state");
        assert_eq!(read_status_at(&d, 1_795_000_000), None, "no service");
        fs::write(d.join("state"), SAMPLE).unwrap();
        assert_eq!(read_status_at(&d, 1_795_000_000), Some(Status::Ok(1_795_000_000)));
        // the answer of an earlier request is no answer to this one
        assert_eq!(read_status_at(&d, 1_795_000_001), None);
        fs::write(d.join("state"), "version 1\nresult 1795000001 fail before the build date\npid 1\n").unwrap();
        assert_eq!(read_status_at(&d, 1_795_000_001), Some(Status::Fail("before the build date".into())));
        assert_eq!(read_status_at(&d, 1_795_000_000), None);
        fs::write(d.join("state"), "version 1\nresult - fail not an epoch\npid 1\n").unwrap();
        assert_eq!(read_status_at(&d, 1_795_000_000), None, "an answer to no epoch is for nobody");
        // just started: no answer yet
        fs::write(d.join("state"), "version 1\npid 1\n").unwrap();
        assert_eq!(read_status_at(&d, 1_795_000_000), None);
        // another version, a cut state, a service that died: unavailable
        for text in ["version 2\nresult 1795000000 ok\npid 1\n", "version 1\nresult 1795000000 ok", "version 1\nresult 1795000000 ok\npid 4194304\n"] {
            fs::write(d.join("state"), text).unwrap();
            assert_eq!(read_status_at(&d, 1_795_000_000), None, "{text:?}");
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
    fn request_is_one_line_of_the_fifo() {
        use std::io::Read;
        use std::os::unix::fs::OpenOptionsExt;
        let d = tmpdir("req");
        let c = std::ffi::CString::new(d.join("cmd").to_str().unwrap()).unwrap();
        assert_eq!(unsafe { libc::mkfifo(c.as_ptr(), 0o620) }, 0);
        let mut rd = fs::OpenOptions::new().read(true).custom_flags(libc::O_NONBLOCK).open(d.join("cmd")).unwrap();
        request_at(&d, 1_795_000_000).unwrap();
        let mut got = String::new();
        rd.read_to_string(&mut got).ok();
        assert_eq!(got, "set 1795000000\n");
        assert_eq!(request_line(1_795_000_000), "set 1795000000");
        // the service side reads the same line
        assert_eq!(crate::contract::parse_request(&got), Some(("set", "1795000000")));
        // only the FIFO is there: no request file, no temporary
        let names: Vec<_> = fs::read_dir(&d).unwrap().map(|e| e.unwrap().file_name()).collect();
        assert_eq!(names, vec![std::ffi::OsString::from("cmd")]);
        let _ = fs::remove_dir_all(&d);
    }

    #[test]
    fn request_refused_out_of_range_or_without_the_service() {
        let d = tmpdir("refuse");
        assert_eq!(request_at(&d, 12345).unwrap_err().kind(), io::ErrorKind::InvalidInput);
        assert_eq!(request_at(&d, MAX_EPOCH + 1).unwrap_err().kind(), io::ErrorKind::InvalidInput);
        assert_eq!(fs::read_dir(&d).unwrap().count(), 0);
        // no FIFO: at once, and nothing is made
        assert_eq!(request_at(&d, 1_795_000_000).unwrap_err().kind(), io::ErrorKind::NotFound);
        assert_eq!(request_at(&d.join("missing"), 1_795_000_000).unwrap_err().kind(), io::ErrorKind::NotFound);
        assert!(!d.join("missing").exists() && fs::read_dir(&d).unwrap().count() == 0);
        let _ = fs::remove_dir_all(&d);
    }
}
