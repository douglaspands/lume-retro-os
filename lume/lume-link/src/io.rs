//! The threads of `lume-link`: each one blocks on its own source (a listening socket, a
//! connection, the FIFO of the requests, the signals) and sends what happened to the main loop.
//! Nothing polls: an idle `lume-link` sleeps in `recv`.

use std::io::{self, BufRead, BufReader, Read};
use std::net::{SocketAddr, TcpListener, TcpStream};
use std::path::Path;
use std::sync::mpsc::Sender;

use lume_core::link::{Error, Inbox, Message, Request, MAX_REQUEST};

pub enum Event {
    /// a console connected to the center
    Accepted(TcpStream),
    Line(u64, Result<Message, Error>),
    /// the connection ended or broke
    Closed(u64),
    Request(Result<Request, Error>),
    /// SIGTERM, SIGINT or SIGHUP
    Stop(i32),
}

/// Blocks SIGTERM, SIGINT and SIGHUP in this thread and in every thread started after it, and
/// waits for them in a thread of their own. Call it before any other thread starts.
pub fn signals(tx: Sender<Event>) {
    unsafe {
        let mut set: libc::sigset_t = std::mem::zeroed();
        libc::sigemptyset(&mut set);
        for s in [libc::SIGTERM, libc::SIGINT, libc::SIGHUP] {
            libc::sigaddset(&mut set, s);
        }
        libc::pthread_sigmask(libc::SIG_BLOCK, &set, std::ptr::null_mut());
        let set = set;
        std::thread::spawn(move || loop {
            let mut sig = 0;
            if libc::sigwait(&set, &mut sig) == 0 && tx.send(Event::Stop(sig)).is_err() {
                return;
            }
        });
    }
}

/// Listens on `addr` only (D11) and hands every connection to the main loop.
pub fn listen(addr: SocketAddr, tx: Sender<Event>) -> io::Result<()> {
    let l = TcpListener::bind(addr)?;
    std::thread::spawn(move || {
        for s in l.incoming() {
            match s {
                Ok(s) => {
                    if tx.send(Event::Accepted(s)).is_err() {
                        return;
                    }
                }
                // a connection that failed before accept: the listener goes on
                Err(_) => continue,
            }
        }
    });
    Ok(())
}

/// Reads the messages of one connection until it ends.
pub fn reader(id: u64, mut s: TcpStream, tx: Sender<Event>) {
    std::thread::spawn(move || {
        let (mut inbox, mut buf) = (Inbox::default(), [0u8; 4096]);
        loop {
            let n = match s.read(&mut buf) {
                Ok(0) | Err(_) => break,
                Ok(n) => n,
            };
            inbox.feed(&buf[..n]);
            while let Some(m) = inbox.next() {
                let too_long = matches!(m, Err(Error::TooLong));
                if tx.send(Event::Line(id, m)).is_err() || too_long {
                    let _ = tx.send(Event::Closed(id));
                    return;
                }
            }
        }
        let _ = tx.send(Event::Closed(id));
    });
}

/// Creates the FIFO of the requests (writable by the owner and by `group`) and reads it. It is
/// opened read-write, so it never reaches an end when a writer closes it.
pub fn fifo(path: &Path, group: &str, tx: Sender<Event>) -> io::Result<()> {
    use std::os::unix::ffi::OsStrExt;
    let _ = std::fs::remove_file(path);
    let c = std::ffi::CString::new(path.as_os_str().as_bytes()).map_err(|_| io::Error::from(io::ErrorKind::InvalidInput))?;
    if unsafe { libc::mkfifo(c.as_ptr(), 0o620) } != 0 {
        return Err(io::Error::last_os_error());
    }
    // the mode again, past the umask; the group of the launcher may write (only root may
    // change it, so a test run by a user keeps its own group)
    unsafe {
        libc::chmod(c.as_ptr(), 0o620);
        if let Ok(g) = std::ffi::CString::new(group) {
            let gr = libc::getgrnam(g.as_ptr());
            if !gr.is_null() {
                libc::chown(c.as_ptr(), u32::MAX, (*gr).gr_gid);
            }
        }
    }
    let f = std::fs::OpenOptions::new().read(true).write(true).open(path)?;
    std::thread::spawn(move || {
        let mut r = BufReader::new(f);
        let mut line = Vec::new();
        loop {
            line.clear();
            // a line longer than a request is cut and refused, and the rest of it skipped
            match r.by_ref().take(MAX_REQUEST as u64 + 1).read_until(b'\n', &mut line) {
                Ok(0) | Err(_) => return,
                Ok(_) => {}
            }
            let req = if line.len() > MAX_REQUEST {
                while !line.ends_with(b"\n") {
                    line.clear();
                    if r.by_ref().take(MAX_REQUEST as u64).read_until(b'\n', &mut line).unwrap_or(0) == 0 {
                        return;
                    }
                }
                Err(Error::TooLong)
            } else {
                Request::decode(&line)
            };
            if tx.send(Event::Request(req)).is_err() {
                return;
            }
        }
    });
    Ok(())
}
