//! Another console invites while a game is open here (the user's rule of 2026-12-24, lume-link):
//! the question comes over the game, whatever runs it. Declined, the game goes on where it was;
//! accepted, the game closes as from its menu and the launcher, told by the `link-accept` file,
//! answers the invitation and opens the invited game with no more questions.
//!
//! The state of lume-link is watched with inotify: a game with nothing to link never wakes for it.

use std::os::fd::{AsRawFd, FromRawFd, OwnedFd, RawFd};
use std::os::unix::ffi::OsStrExt;
use std::path::{Path, PathBuf};

use crate::launch::Launch;
use crate::{linkcall, log, menu, Overlay, Run};

/// The changes of lume-link's state file, as a descriptor for the loop of a game. The folder of
/// lume-link comes and goes with it, so its parent is watched too.
pub(crate) struct StateWatch {
    fd: OwnedFd,
    dir: PathBuf,
}

impl StateWatch {
    /// None without inotify or without the parent folder (nothing to tell then).
    pub(crate) fn new(state: &Path) -> Option<StateWatch> {
        let dir = state.parent()?.to_path_buf();
        let fd = unsafe { libc::inotify_init1(libc::IN_CLOEXEC | libc::IN_NONBLOCK) };
        if fd < 0 {
            return None;
        }
        let w = StateWatch { fd: unsafe { OwnedFd::from_raw_fd(fd) }, dir };
        let parent = w.add(w.dir.parent()?, libc::IN_CREATE | libc::IN_MOVED_TO);
        (w.arm() || parent).then_some(w)
    }

    fn add(&self, dir: &Path, mask: u32) -> bool {
        let Ok(c) = std::ffi::CString::new(dir.as_os_str().as_bytes()) else { return false };
        unsafe { libc::inotify_add_watch(self.fd.as_raw_fd(), c.as_ptr(), mask | libc::IN_ONLYDIR) >= 0 }
    }

    /// The folder of lume-link; the same folder again changes nothing.
    fn arm(&self) -> bool {
        self.add(&self.dir, libc::IN_CLOSE_WRITE | libc::IN_MOVED_TO | libc::IN_DELETE)
    }

    pub(crate) fn fd(&self) -> RawFd {
        self.fd.as_raw_fd()
    }

    /// Something changed: every pending event read, the folder watched when it is a new one.
    pub(crate) fn drain(&self) {
        let mut buf = [0u8; 4096];
        while unsafe { libc::read(self.fd.as_raw_fd(), buf.as_mut_ptr().cast(), buf.len()) } > 0 {}
        self.arm();
    }
}

impl Run {
    /// A look at the invitations of the other consoles: a new one comes over the game, one that
    /// ended there (withdrawn, the cable out) leaves the screen.
    pub(crate) fn invited_look(&self, ov: &mut Overlay, l: &Launch, pid: libc::pid_t, input: Option<RawFd>) {
        // the console is going to sleep: looked at again at the wake-up
        if ov.sleep_paused.is_some() {
            return;
        }
        let st = lume_core::link::LinkState::read(&lume_core::link::state_path());
        let now = linkcall::invitation(st.as_ref());
        if let Some(shown) = ov.invited {
            if now.as_ref().is_some_and(|i| i.invite == shown) {
                return;
            }
            log(&format!("link: invitation {shown} ended on the other side before an answer"));
            ov.invited = None;
            if ov.menu.leave_invited() {
                self.draw_menu(ov);
            } else {
                self.menu_effect(menu::Effect::Close, l, pid, input, ov);
            }
        }
        let Some(i) = now.filter(|i| ov.invite_seen != Some(i.invite)) else { return };
        ov.invite_seen = Some(i.invite);
        log(&format!("link: invitation {} over the open game", i.invite));
        // a call or a search of this console cannot go on under it
        if ov.call.take().is_some() {
            log("link: call: over, the other console invites");
        }
        if ov.search.take().is_some() {
            linkcall::end_search(&self.runtime);
        }
        self.hide_hint(ov);
        let open = ov.menu.is_open();
        ov.menu.show_invited(&i.other, &self.invited_title(&i.title));
        ov.invited = Some(i.invite);
        if open {
            self.draw_menu(ov);
            return;
        }
        self.menu_effect(menu::Effect::Open, l, pid, input, ov);
        if !ov.menu.is_open() {
            // nothing here can draw the question: as a refusal, never a silent wait
            log("link: the invitation cannot be shown over this game");
            self.invited_refuse(ov);
        }
    }

    /// The game of an invitation, with its card when both cards have it: "Accept" opens the copy of
    /// card 1, as the launcher says in the same question (second-card D6). Only files in RAM are read.
    fn invited_title(&self, title: &str) -> String {
        use lume_core::{cardreq, gameid::Card, loading::GameInfo};
        let two = cardreq::read_card2(&cardreq::request_dir()).is_some_and(|c| c.slot == cardreq::Slot2::Ready);
        match two && GameInfo::on_both(&self.runtime, title) {
            true => format!("{title} ({})", Card::One.sd()),
            false => title.to_string(),
        }
    }

    /// The question is on the screen (or about to be).
    pub(crate) fn invited(&self, ov: &Overlay) -> bool {
        ov.invited.is_some()
    }

    /// Decline: the other console is told; the game goes on.
    pub(crate) fn invited_refuse(&self, ov: &mut Overlay) {
        let Some(invite) = ov.invited.take() else { return };
        let sent = lume_core::link::send(&lume_core::link::Request::Refuse { invite });
        log(&format!("link: invitation {invite} declined over the game{}", if sent { "" } else { " (not delivered)" }));
    }

    /// Accept: the word for the launcher, which answers it as soon as this game is closed. A
    /// word that cannot be written still closes the game: the launcher then asks again.
    pub(crate) fn invited_accept(&self, ov: &mut Overlay) {
        let Some(invite) = ov.invited.take() else { return };
        match lume_core::signals::write_accept(&self.runtime, invite) {
            Ok(()) => log(&format!("link: invitation {invite} accepted over the game: closing it for the launcher to open the match")),
            Err(e) => log(&format!("link: invitation {invite} accepted, but the word for the launcher was not written: {e}")),
        }
    }

    /// The game that closed for an accepted invitation held the cable's probe flag
    /// (`usb-gadget` drops the link it found with the flag): lume-run holds it from here until
    /// the end of the next game, so the invitation lives while the launcher opens the match.
    pub(crate) fn invited_hold(&self) {
        let st = lume_core::link::LinkState::read(&lume_core::link::state_path());
        if !lume_core::signals::auto_set(&self.runtime) || linkcall::invitation(st.as_ref()).is_none() {
            return lume_core::signals::clear_auto(&self.runtime);
        }
        match lume_core::signals::set_auto(&self.runtime, std::process::id() as i32) {
            Ok(()) => log("link: the link of the cable is held for the invited game"),
            Err(e) => log(&format!("link: the link of the cable is not held: {e}")),
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn ready(w: &StateWatch) -> bool {
        crate::proc::poll(&[w.fd()], Some(std::time::Duration::from_millis(50)))[0]
    }

    #[test]
    fn the_watch_follows_the_state_file_and_a_folder_that_comes_later() {
        let d = lume_core::testdir::TestDir::create("lume-run-statewatch");
        let state = d.join("link/state");
        let w = StateWatch::new(&state).unwrap();
        assert!(!ready(&w), "nothing changed");
        // lume-link starts: its folder, then its state (after the watch follows the folder)
        std::fs::create_dir(d.join("link")).unwrap();
        assert!(ready(&w));
        w.drain();
        assert!(!ready(&w));
        std::fs::write(d.join("link/tmp"), "x").unwrap();
        w.drain();
        std::fs::rename(d.join("link/tmp"), &state).unwrap();
        assert!(ready(&w));
        w.drain();
        // and stops: the file goes
        std::fs::remove_file(&state).unwrap();
        assert!(ready(&w));
        assert!(StateWatch::new(Path::new("/nowhere/at/all/state")).is_none());
    }
}
