//! Atomic file writes on the ROMS card (lume-launcher D4, D6): a temporary file in the same
//! folder, fsync, rename over the old one and fsync of the folder. A power cut leaves the old
//! file or the new one whole, never a partial file.

use std::fs::{self, File, OpenOptions};
use std::io::{self, Write};
use std::path::{Path, PathBuf};

fn tmp_path(path: &Path) -> PathBuf {
    let name = path.file_name().map(|n| n.to_string_lossy().into_owned()).unwrap_or_default();
    path.with_file_name(format!(".{name}.tmp{}", std::process::id()))
}

/// After a rename on FAT, the new entry has the size and the place of the data only when the file (or
/// folder) itself is synced: the sync of the folder alone leaves, after a power cut, an empty file or the
/// one that was replaced with its data gone. exFAT moves the whole entry.
pub fn settle(path: &Path) -> io::Result<()> {
    let f = File::open(path)?;
    // SAFETY: a zeroed statfs to be filled, of an open file
    let fat = unsafe {
        let mut s: libc::statfs = std::mem::zeroed();
        libc::fstatfs(std::os::fd::AsRawFd::as_raw_fd(&f), &mut s) == 0 && s.f_type as i64 == 0x4d44
    };
    if fat { f.sync_all() } else { Ok(()) }
}

/// The folder, made if it is not there. On FAT a new one is on the card, with its name in the folder above,
/// before it gets a file: a power cut took it away with the files that had moved into it.
pub fn make_folder(dir: &Path) -> io::Result<()> {
    if dir.is_dir() {
        return Ok(());
    }
    let old = dir.ancestors().find(|d| d.is_dir());
    fs::create_dir_all(dir)?;
    for d in dir.ancestors().take_while(|d| !d.as_os_str().is_empty()) {
        settle(d)?;
        if Some(d) == old {
            break;
        }
    }
    Ok(())
}

/// Writes `data` to `path` atomically, creating the parent folder if needed.
pub fn write(path: &Path, data: &[u8]) -> io::Result<()> {
    let dir = path.parent().filter(|d| !d.as_os_str().is_empty()).unwrap_or(Path::new("."));
    make_folder(dir)?;
    let tmp = tmp_path(path);
    let result = (|| {
        let mut f = OpenOptions::new().write(true).create(true).truncate(true).open(&tmp)?;
        f.write_all(data)?;
        f.sync_all()?;
        drop(f);
        fs::rename(&tmp, path)?;
        settle(path)?;
        // exFAT and vfat accept fsync on a folder; a filesystem that refuses it still has
        // the rename, so the error is not fatal
        if let Ok(d) = File::open(dir) {
            let _ = d.sync_all();
        }
        Ok(())
    })();
    if result.is_err() {
        let _ = fs::remove_file(&tmp);
    }
    result
}

/// Replaces a file of the RAM folders (`/run`, `$XDG_RUNTIME_DIR`) whole: the same temporary
/// and rename as [`write`] (the parent folder made if needed), without the fsyncs (tmpfs has
/// nothing to flush). A reader never sees half of it; the temporary goes on an error.
pub fn replace(path: &Path, data: &[u8]) -> io::Result<()> {
    let dir = path.parent().filter(|d| !d.as_os_str().is_empty()).unwrap_or(Path::new("."));
    fs::create_dir_all(dir)?;
    let tmp = tmp_path(path);
    let result = (|| {
        let mut f = OpenOptions::new().write(true).create(true).truncate(true).open(&tmp)?;
        f.write_all(data)?;
        drop(f);
        fs::rename(&tmp, path)
    })();
    if result.is_err() {
        let _ = fs::remove_file(&tmp);
    }
    result
}

/// Removes `path` if it exists, with fsync of the folder.
pub fn remove(path: &Path) -> io::Result<()> {
    match fs::remove_file(path) {
        Ok(()) => {
            if let Some(d) = path.parent().and_then(|d| File::open(d).ok()) {
                let _ = d.sync_all();
            }
            Ok(())
        }
        Err(e) if e.kind() == io::ErrorKind::NotFound => Ok(()),
        Err(e) => Err(e),
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::os::unix::fs::PermissionsExt;

    fn tmpdir(name: &str) -> crate::testdir::TestDir {
        crate::testdir::TestDir::create(&format!("lume-atomic-{name}"))
    }

    #[test]
    fn write_replaces_whole_file() {
        let d = tmpdir("replace");
        let p = d.join("sub/a.toml");
        write(&p, b"old").unwrap();
        write(&p, b"new contents").unwrap();
        assert_eq!(fs::read(&p).unwrap(), b"new contents");
        // no temporary left behind
        assert_eq!(fs::read_dir(d.join("sub")).unwrap().count(), 1);
    }

    #[test]
    fn interrupted_write_keeps_old_file() {
        // the rename cannot happen (folder made read-only after the first write): the old
        // file stays whole and the temporary is cleaned up
        let d = tmpdir("interrupted");
        let p = d.join("a.toml");
        write(&p, b"old").unwrap();
        fs::set_permissions(&d, fs::Permissions::from_mode(0o555)).unwrap();
        let r = write(&p, b"new");
        fs::set_permissions(&d, fs::Permissions::from_mode(0o755)).unwrap();
        if unsafe { libc::geteuid() } != 0 {
            assert!(r.is_err());
        }
        if r.is_err() {
            assert_eq!(fs::read(&p).unwrap(), b"old");
        }
        assert_eq!(fs::read_dir(&d).unwrap().count(), 1);
    }

    #[test]
    fn replace_leaves_the_whole_file_and_no_temporary() {
        let d = tmpdir("ram");
        let p = d.join("run/flag");
        replace(&p, b"1\n").unwrap();
        replace(&p, b"22\n").unwrap();
        assert_eq!(fs::read(&p).unwrap(), b"22\n");
        assert_eq!(fs::read_dir(d.join("run")).unwrap().count(), 1);
    }

    #[test]
    fn remove_missing_is_ok() {
        let d = tmpdir("remove");
        remove(&d.join("nope")).unwrap();
    }
}
