//! Requests to a service through its FIFO (`/run/lume/power/cmd`, `/run/lume/link/cmd`): one line,
//! written without blocking and without creating the FIFO. No reader, no FIFO or a full pipe
//! is "not delivered", never a wait: a game or the launcher never waits for a service.

use std::io::{self, Write};
use std::os::unix::fs::OpenOptionsExt;
use std::path::Path;

/// Writes `line` (with its end) to the FIFO at `path` with `O_NONBLOCK`. One write of at most
/// `PIPE_BUF` bytes is atomic: lines of concurrent writers never mix.
pub fn send_line(path: &Path, line: &str) -> io::Result<()> {
    let mut f = std::fs::OpenOptions::new().write(true).custom_flags(libc::O_NONBLOCK).open(path)?;
    f.write_all(line.as_bytes())
}
