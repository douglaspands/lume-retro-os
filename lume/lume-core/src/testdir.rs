//! Scratch folder of the tests, removed when it goes out of scope.
//!
//! The tests of every crate build their fake trees under the system temp folder. A folder
//! left behind (a test that panics, or one that never cleaned up) costs inodes on a tmpfs
//! `/tmp`, so every test takes a [`TestDir`]: the folder (or file) is removed on `Drop`,
//! which also runs while a failing test unwinds.
//!
//! Only the tests use it; it is public because the other crates share it.

use std::ops::Deref;
use std::path::{Path, PathBuf};

/// A path under the temp folder, `<temp>/<label>-<pid>`, removed when dropped.
#[derive(Debug)]
pub struct TestDir(PathBuf);

impl TestDir {
    /// The path only: a stale one of an earlier run is removed, nothing is created.
    pub fn new(label: &str) -> TestDir {
        let p = std::env::temp_dir().join(format!("{label}-{}", std::process::id()));
        remove(&p);
        TestDir(p)
    }

    /// The path, created empty (with its parents).
    pub fn create(label: &str) -> TestDir {
        let d = TestDir::new(label);
        std::fs::create_dir_all(&d.0).unwrap();
        d
    }

    pub fn path(&self) -> &Path {
        &self.0
    }
}

impl Deref for TestDir {
    type Target = PathBuf;
    fn deref(&self) -> &PathBuf {
        &self.0
    }
}

impl AsRef<Path> for TestDir {
    fn as_ref(&self) -> &Path {
        &self.0
    }
}

impl Drop for TestDir {
    fn drop(&mut self) {
        remove(&self.0);
    }
}

/// The root of the repository: the tests read the image's own files from it.
pub fn repo() -> PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR")).join("../..")
}

/// The image's catalog in the repository (`/usr/share/lume/systems.json` of lume-games).
pub fn repo_catalog() -> PathBuf {
    repo().join("aports/lume-games/files/usr/share/lume/systems.json")
}

/// Every link mode of `cat` offered on all its systems: the tests of a match that waits for its
/// console proof (`paused`).
pub fn unpause(cat: &mut crate::catalog::Catalog) {
    cat.cores.values_mut().flat_map(|c| c.link.iter_mut()).for_each(|m| m.paused.clear());
}

/// The image's runners in the repository (`/usr/share/lume/runners.d` of lume-games).
pub fn repo_runners() -> PathBuf {
    repo().join("aports/lume-games/files/usr/share/lume/runners.d")
}

/// The launcher's data in the repository (`/usr/share/lume` of lume-launcher-data: themes,
/// texts, icons).
pub fn repo_share() -> PathBuf {
    repo().join("aports/lume-launcher-data/files/usr/share/lume")
}

/// Folder or file, whatever is there; folders a test made read-only get their mode back first.
fn remove(p: &Path) {
    if std::fs::remove_dir_all(p).is_ok() {
        return;
    }
    if p.is_dir() {
        reopen(p);
        let _ = std::fs::remove_dir_all(p);
    } else {
        let _ = std::fs::remove_file(p);
    }
}

fn reopen(dir: &Path) {
    use std::os::unix::fs::PermissionsExt;
    let _ = std::fs::set_permissions(dir, std::fs::Permissions::from_mode(0o755));
    if let Ok(rd) = std::fs::read_dir(dir) {
        for e in rd.flatten() {
            let p = e.path();
            if p.is_dir() && !p.is_symlink() {
                reopen(&p);
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_folder_goes_away_with_the_guard() {
        let kept;
        {
            let d = TestDir::create("lume-testdir-folder");
            std::fs::write(d.join("a"), "x").unwrap();
            kept = d.to_path_buf();
            assert!(kept.join("a").exists());
        }
        assert!(!kept.exists());
    }

    #[test]
    fn a_file_path_goes_away_too() {
        let kept;
        {
            let f = TestDir::new("lume-testdir-file.toml");
            std::fs::write(&*f, "x").unwrap();
            kept = f.to_path_buf();
            assert!(kept.is_file());
        }
        assert!(!kept.exists());
    }

    #[test]
    fn a_panicking_test_cleans_up() {
        let name = "lume-testdir-panic";
        let r = std::panic::catch_unwind(|| {
            let d = TestDir::create(name);
            std::fs::write(d.join("a"), "x").unwrap();
            panic!("boom");
        });
        assert!(r.is_err());
        assert!(!std::env::temp_dir().join(format!("{name}-{}", std::process::id())).exists());
    }
}
