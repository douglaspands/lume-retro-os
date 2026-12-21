//! The client side of a request folder of a root helper (`/run/lume/bt` of `lume-btd`,
//! `/run/lume/net` of `lume-netd`): the request goes as `req.<id>` (a hidden temporary of mode
//! 0600 renamed in, so the helper, which watches for moved-in files, never reads half of it),
//! the answer comes back as `reply.<id>`. The helper serves one request at a time; a request
//! not taken when the caller gives up is withdrawn, so it does not run after the screen gave
//! up. The verbs and the text of the answers belong to each client.

use std::fs::{self, OpenOptions};
use std::io::{self, Write};
use std::os::unix::fs::OpenOptionsExt;
use std::path::Path;
use std::sync::atomic::{AtomicU64, Ordering};
use std::thread;
use std::time::{Duration, Instant};

/// Why no answer came.
#[derive(Debug)]
pub enum WaitError {
    /// nothing in time (the request was withdrawn)
    Timeout,
    Io(io::Error),
}

/// A request id unique per process and call (the helpers take 1 to 20 digits); `counter` is
/// the client's own.
pub fn next_id(counter: &AtomicU64) -> u64 {
    (u64::from(std::process::id()) % 1_000_000) * 1_000_000 + counter.fetch_add(1, Ordering::Relaxed) % 1_000_000
}

/// One request folder and how often its answer is looked for.
#[derive(Debug, Clone, Copy)]
pub struct ReqDir<'a> {
    pub dir: &'a Path,
    pub poll: Duration,
}

impl ReqDir<'_> {
    /// The helper runs (its folder exists).
    pub fn present(&self) -> bool {
        self.dir.is_dir()
    }

    /// Writes the request `id`: a hidden temporary of mode 0600, renamed to `req.<id>`.
    pub fn write_request(&self, id: u64, body: &[u8]) -> io::Result<()> {
        let tmp = self.dir.join(format!(".req.{id}.tmp"));
        let _ = fs::remove_file(&tmp);
        let r = (|| {
            let mut f = OpenOptions::new().write(true).create_new(true).mode(0o600).open(&tmp)?;
            f.write_all(body)?;
            drop(f);
            fs::rename(&tmp, self.dir.join(format!("req.{id}")))
        })();
        if r.is_err() {
            let _ = fs::remove_file(&tmp);
        }
        r
    }

    /// Waits for `reply.<id>` until `timeout`: its text (the file is removed), or the request
    /// withdrawn at the time out.
    pub fn wait_reply(&self, id: u64, timeout: Duration) -> Result<String, WaitError> {
        let reply = self.dir.join(format!("reply.{id}"));
        let deadline = Instant::now() + timeout;
        loop {
            match fs::read_to_string(&reply) {
                Ok(text) => {
                    let _ = fs::remove_file(&reply);
                    return Ok(text);
                }
                Err(e) if e.kind() == io::ErrorKind::NotFound => {}
                Err(e) => return Err(WaitError::Io(e)),
            }
            if Instant::now() >= deadline {
                // not taken yet: withdrawn, so it does not run after the screen gave up
                let _ = fs::remove_file(self.dir.join(format!("req.{id}")));
                return Err(WaitError::Timeout);
            }
            thread::sleep(self.poll);
        }
    }

    /// A state file the helper keeps in its folder; None when it is not there.
    pub fn read(&self, name: &str) -> io::Result<Option<String>> {
        match fs::read_to_string(self.dir.join(name)) {
            Ok(t) => Ok(Some(t)),
            Err(e) if e.kind() == io::ErrorKind::NotFound => Ok(None),
            Err(e) => Err(e),
        }
    }
}
