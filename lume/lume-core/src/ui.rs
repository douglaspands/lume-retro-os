//! The launcher's service folder (lume-integration 4.3; docs/SERVICOS.md, "Contrato dos canais"):
//! `$LUME_RUN/ui` (default `/run/lume/ui`, game:game, made by lume-session) with the contract's
//! `state` and `cmd`. A test or a person reaches a console or a game without pressing buttons:
//!
//! ```text
//! focus <system>              the Dock on that console (or on `favorites`, `recent`,
//!                             `settings`, the Dock's own items)
//! focus <system> <file>       its list open on that game (the file name as on the card, spaces
//!                             and all: the rest of the line)
//! search <text>               the filter of the list on the screen (empty: no filter)
//! ```
//!
//! The launcher answers in its state, written whole on every change of the screen or the focus:
//!
//! ```text
//! version 1
//! pid 812
//! screen grid
//! dock sys:snes
//! list sys:snes
//! filter
//! game_system snes
//! game_path Game 0003.sfc
//! requests 2
//! last ok
//! ```
//!
//! `requests` counts the requests read since the launcher started, so a client knows its request
//! was taken; `last` is `ok` or `fail <why>` for the last one (an unknown console, a game not on
//! the card, a dialog on the screen). Nothing is answered on `cmd`.

use std::path::{Path, PathBuf};

use crate::contract::Service;

/// The state versions this build reads; the launcher writes the last one.
pub const VERSIONS: &[u32] = &[1];

/// The service folder: `$LUME_RUN/ui` (default `/run/lume/ui`).
pub fn dir() -> PathBuf {
    crate::paths::UI.path()
}

/// The service in the folder `dir` (tests).
pub fn service_in(dir: &Path) -> Service {
    Service::at("ui", dir.to_path_buf(), VERSIONS)
}

/// One request to the launcher.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Request {
    /// the Dock on the console `system` (its id in the catalog)
    FocusSystem(String),
    /// the list of `system` open on the game `path` (the file name in the system's folder)
    FocusGame { system: String, path: String },
    /// the filter of the list on the screen
    Search(String),
}

impl Request {
    /// The line of the request (without its end).
    pub fn line(&self) -> String {
        match self {
            Request::FocusSystem(s) => format!("focus {s}"),
            Request::FocusGame { system, path } => format!("focus {system} {path}"),
            Request::Search(t) if t.is_empty() => "search".into(),
            Request::Search(t) => format!("search {t}"),
        }
    }

    /// Reads a request line (its end of line, if there, taken off); the error names what is
    /// wrong, never the text read.
    pub fn parse(line: &str) -> Result<Request, &'static str> {
        let (verb, rest) = crate::contract::parse_request(line).ok_or("not a request line")?;
        match verb {
            "focus" => {
                let (system, path) = rest.split_once(' ').unwrap_or((rest, ""));
                if system.is_empty() || !crate::contract::is_key(system) {
                    return Err("focus needs a console id");
                }
                if path.is_empty() {
                    Ok(Request::FocusSystem(system.into()))
                } else {
                    Ok(Request::FocusGame { system: system.into(), path: path.into() })
                }
            }
            "search" => Ok(Request::Search(rest.into())),
            _ => Err("unknown request"),
        }
    }
}

/// The launcher's side of `cmd`: makes the FIFO when it is not there (0620, the folder is the
/// launcher's), then gives each line read to `on_line`, for ever. The FIFO is opened for reading
/// and writing, so a read waits in the kernel and never sees an end of file when a writer
/// leaves: no loop, no CPU while nobody asks. Returns only when the FIFO cannot be made or read.
pub fn serve(dir: &Path, mut on_line: impl FnMut(String)) -> std::io::Result<()> {
    use std::io::BufRead;
    use std::os::unix::ffi::OsStrExt;
    use std::os::unix::fs::FileTypeExt;

    let path = service_in(dir).cmd_path();
    match std::fs::metadata(&path) {
        Ok(m) if m.file_type().is_fifo() => {}
        Ok(_) => return Err(std::io::Error::new(std::io::ErrorKind::AlreadyExists, "cmd is not a fifo")),
        Err(_) => {
            let c = std::ffi::CString::new(path.as_os_str().as_bytes()).map_err(|_| std::io::ErrorKind::InvalidInput)?;
            // SAFETY: a valid NUL-terminated path
            if unsafe { libc::mkfifo(c.as_ptr(), 0o620) } != 0 {
                return Err(std::io::Error::last_os_error());
            }
            // the launcher's umask (022 under the session) takes the group's write bit away:
            // the mode is set again, so lume-ctl of the group can ask (lume-integration 4.3)
            use std::os::unix::fs::PermissionsExt;
            std::fs::set_permissions(&path, std::fs::Permissions::from_mode(0o620))?;
        }
    }
    let fifo = std::fs::OpenOptions::new().read(true).write(true).open(&path)?;
    for line in std::io::BufReader::new(fifo).lines() {
        on_line(line?);
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn serve_makes_the_fifo_and_reads_each_line() {
        let d = crate::testdir::TestDir::create("lume-ui-serve");
        let dir = d.to_path_buf();
        let (tx, rx) = std::sync::mpsc::channel();
        let served = dir.clone();
        std::thread::spawn(move || serve(&served, move |l| tx.send(l).unwrap()));
        // the client of the contract sends once the FIFO is there
        let svc = service_in(&dir);
        let t0 = std::time::Instant::now();
        while svc.send(&Request::FocusSystem("snes".into()).line()).is_err() {
            assert!(t0.elapsed() < std::time::Duration::from_secs(5), "no fifo");
            std::thread::sleep(std::time::Duration::from_millis(5));
        }
        svc.send(&Request::FocusGame { system: "nes".into(), path: "A b.nes".into() }.line()).unwrap();
        let got: Vec<String> = (0..2).map(|_| rx.recv_timeout(std::time::Duration::from_secs(5)).unwrap()).collect();
        assert_eq!(got, ["focus snes", "focus nes A b.nes"]);
        // 0620 whatever the umask: the group (lume-ctl) can write
        use std::os::unix::fs::PermissionsExt;
        let mode = std::fs::metadata(svc.cmd_path()).unwrap().permissions().mode() & 0o777;
        assert_eq!(mode, 0o620);
    }

    #[test]
    fn requests_read_back_as_they_are_written() {
        for r in [
            Request::FocusSystem("snes".into()),
            Request::FocusGame { system: "n64".into(), path: "Doom 64 (USA).zip".into() },
            Request::FocusGame { system: "nes".into(), path: "Súper Bros Ação.nes".into() },
            Request::Search("super bros".into()),
            Request::Search(String::new()),
        ] {
            assert_eq!(Request::parse(&r.line()), Ok(r.clone()), "{}", r.line());
            assert_eq!(Request::parse(&format!("{}\n", r.line())), Ok(r));
        }
    }

    #[test]
    fn bad_requests_are_refused() {
        assert!(Request::parse("focus").is_err());
        assert!(Request::parse("focus SNES").is_err(), "an id is lowercase");
        assert!(Request::parse("open snes").is_err());
        assert!(Request::parse("").is_err());
        assert!(Request::parse("focus snes\tx").is_err());
    }

    #[test]
    fn the_folder_is_the_run_channel() {
        assert!(dir().ends_with("ui"));
        assert_eq!(service_in(Path::new("/tmp/x")).cmd_path(), Path::new("/tmp/x/cmd"));
    }
}
