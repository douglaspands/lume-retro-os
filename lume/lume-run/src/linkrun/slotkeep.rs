//! The user's save state slot set aside while it holds the state of a reopen (task 5.5): the
//! member of an automatic match saves in RetroArch's current slot, closes the game and opens it
//! again from that state; then the slot is the user's again.

use std::path::{Path, PathBuf};

/// The suffix of a user's state file kept aside while the slot holds the state of the reopen.
pub const KEEP_SUFFIX: &str = ".lume-keep";

fn with_suffix(p: &Path, s: &str) -> PathBuf {
    let mut o = p.as_os_str().to_owned();
    o.push(s);
    PathBuf::from(o)
}

/// Before the save of the reopen: the user's state of that slot (and its picture) is set aside
/// by a rename on the card, so the state of the reopen never takes its place for good.
pub fn keep_slot(state: &Path, picture: &Path) -> std::io::Result<()> {
    for f in [state, picture] {
        let kept = with_suffix(f, KEEP_SUFFIX);
        let _ = std::fs::remove_file(&kept);
        match std::fs::rename(f, &kept) {
            Ok(()) => {}
            Err(e) if e.kind() == std::io::ErrorKind::NotFound => {}
            Err(e) => return Err(e),
        }
    }
    Ok(())
}

/// After the reopened game loaded the state (or when it failed): the slot as the user left it.
/// The state of the reopen goes; a slot that was empty is empty again. True when anything was
/// put back or removed.
pub fn restore_slot(state: &Path, picture: &Path) -> bool {
    let mut any = false;
    for f in [state, picture] {
        let kept = with_suffix(f, KEEP_SUFFIX);
        if kept.exists() {
            any |= std::fs::rename(&kept, f).is_ok();
        } else {
            any |= std::fs::remove_file(f).is_ok();
        }
    }
    any
}

/// At the start of a game alone: a slot set aside by a reopen that never finished (the console
/// went off in between) goes back. Only the kept files are looked at.
pub fn restore_left_behind(prefix: &str) -> usize {
    let p = Path::new(prefix);
    let (Some(dir), Some(name)) = (p.parent(), p.file_name().and_then(|n| n.to_str())) else { return 0 };
    let Ok(rd) = std::fs::read_dir(dir) else { return 0 };
    let mut n = 0;
    for e in rd.flatten() {
        let f = e.file_name();
        let Some(f) = f.to_str() else { continue };
        if f.starts_with(name) && f.ends_with(KEEP_SUFFIX) && std::fs::rename(e.path(), dir.join(&f[..f.len() - KEEP_SUFFIX.len()])).is_ok() {
            n += 1;
        }
    }
    n
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::linkrun::testutil::tmp;

    #[test]
    fn the_users_slot_is_set_aside_and_put_back() {
        let d = tmp("keep");
        let (st, pic) = (d.join("G.state2"), d.join("G.state2.png"));
        std::fs::write(&st, "mine").unwrap();
        std::fs::write(&pic, "my picture").unwrap();
        keep_slot(&st, &pic).unwrap();
        assert!(!st.exists() && !pic.exists());
        // the save of the reopen takes the slot for a moment
        std::fs::write(&st, "reopen").unwrap();
        assert!(restore_slot(&st, &pic));
        assert_eq!(std::fs::read_to_string(&st).unwrap(), "mine");
        assert_eq!(std::fs::read_to_string(&pic).unwrap(), "my picture");
        // a slot that was empty is empty again
        let st0 = d.join("G.state");
        keep_slot(&st0, &d.join("G.state.png")).unwrap();
        std::fs::write(&st0, "reopen").unwrap();
        std::fs::write(d.join("G.state.png"), "p").unwrap();
        assert!(restore_slot(&st0, &d.join("G.state.png")));
        assert!(!st0.exists() && !d.join("G.state.png").exists());
        // the console went off in between: the next game alone puts it back
        keep_slot(&st, &pic).unwrap();
        std::fs::write(&st, "reopen").unwrap();
        assert_eq!(restore_left_behind(&d.join("G").display().to_string()), 2);
        assert_eq!(std::fs::read_to_string(&st).unwrap(), "mine");
        assert_eq!(restore_left_behind(&d.join("G").display().to_string()), 0);
        let _ = std::fs::remove_dir_all(&d);
    }
}
