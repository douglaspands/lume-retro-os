//! Card 2 around a game (second-card D5, D11): taken before anything of the game is written, let go
//! when nothing of it uses the card (card2.rs has the lock and the checks).

use std::os::fd::RawFd;
use std::path::Path;
use std::time::{Duration, Instant};

use crate::card2::{self, Refusal, Use};
use crate::launch::Launch;
use crate::{env_path, log, proc, Run, KILL_GRACE};

/// How long the lock waits for the `lume-index --touch` of the game that ended.
const TOUCH_WAIT: Duration = Duration::from_secs(10);

/// How long what a game left pending may take to reach card 2 before the launcher comes back.
const WRITE_WAIT: Duration = Duration::from_secs(10);

/// The lock of a game that ended, held while lume-index writes on the card.
pub(crate) struct Releasing {
    _used: Use,
    touch: proc::Child,
    until: Instant,
}

impl Run {
    /// Before anything of a game is written or started: a game of card 2 takes the card, or stays
    /// closed. The game reopening in a match keeps the lock it has.
    pub(crate) fn card2_take(&mut self, l: &Launch) -> Result<(), Refusal> {
        self.card2_settle(true);
        let held = self.card2.take().and_then(|mut u| {
            let ready = u.look(&mut self.helpers) == card2::Look::Ready;
            u.give_up(&mut self.helpers);
            ready.then_some(u)
        });
        if !l.on_card_2() {
            return Ok(());
        }
        let root = l.root();
        card2::check(l, &root)?;
        let used = match held {
            Some(u) => u,
            None =>Use::take(card2::Places {
                dir: lume_core::cardreq::request_dir(),
                rom: root.rom(&l.system, &l.path),
                root: root.dir.clone(),
                mountinfo: env_path("LUME_MOUNTINFO", "/proc/self/mountinfo"),
                blocks: env_path("LUME_SYS_DEV_BLOCK", "/sys/dev/block"),
            })?,
        };
        card2::folders(&root)?;
        self.card2 = Some(used);
        Ok(())
    }

    /// The game does not open: the launcher is told why, and the others of its match too.
    pub(crate) fn card2_refused(&mut self, l: &Launch, r: &Refusal) {
        log(&format!("card 2: the game does not open: {}", r.why));
        self.notice_word(r.word);
        if l.link.is_some() {
            self.start_failed();
        }
        // the state set aside for a reopen goes back with the next opening of the game
        self.resume_slot = None;
        self.events.game(false, l, "refused", "-", 0);
    }

    pub(crate) fn notice_word(&self, word: &str) {
        if let Err(e) = lume_core::signals::write_notice(&self.runtime, word) {
            log(&format!("the notice for the launcher was not written: {e}"));
        }
    }

    /// Asks lume-card whether the card of the game still works. Nobody waits for the answer: a card
    /// that fails stops being `ready`.
    pub(crate) fn card2_check(&self) {
        if self.card2.is_none() {
            return;
        }
        if let Err(e) = lume_core::cardreq::request(lume_core::cardreq::Verb::CheckCard2) {
            log(&format!("card 2: not checked: {e}"));
        }
    }

    /// The end of a game of card 2: what is pending goes to the card, in a time, and lume-card
    /// checks it. The launcher is told when it was not written. False: the card does not answer.
    pub(crate) fn card2_written(&mut self, root: &Path) -> bool {
        let done = proc::sync_fs(root).map(|c| {
            let end = proc::reap_within(&c, WRITE_WAIT);
            if end.is_none() {
                self.helpers.push(c.pid);
            }
            end
        });
        let word = match &done {
            Ok(Some(proc::Exit::Code(0))) => lume_core::signals::NOTICE_CARD2_CLOSED,
            // slow, or dead: the check says which
            Ok(None) => {
                log("card 2: what the game left is still being written");
                lume_core::signals::NOTICE_CARD2_CLOSED
            }
            Ok(Some(_)) => {
                log("card 2: what the game left could not be written");
                lume_core::signals::NOTICE_CARD2_NOT_SAVED
            }
            Err(e) => {
                log(&format!("card 2 not synced: {e}"));
                lume_core::signals::NOTICE_CARD2_CLOSED
            }
        };
        self.notice_word(word);
        self.card2_check();
        !matches!(done, Ok(None))
    }

    /// The end of a game that was killed. One of card 2 may be stuck in the kernel, on a card that
    /// left or that hangs: it stays in the background, and the launcher comes back.
    pub(crate) fn reap_killed(&mut self, game: &proc::Child) -> proc::Exit {
        if self.card2.is_none() {
            return proc::reap(game.pid);
        }
        proc::reap_within(game, KILL_GRACE).unwrap_or_else(|| {
            log("the killed game is still there: left in the background");
            self.helpers.push(game.pid);
            proc::Exit::Signal(libc::SIGKILL)
        })
    }

    /// Nothing of the game runs any more: the lock goes, after the last write on the card.
    pub(crate) fn card2_release(&mut self) {
        if let Some(u) = self.card2.as_mut() {
            u.give_up(&mut self.helpers);
        }
        match (self.card2.take(), self.card2_touch.take()) {
            (Some(used), Some(touch)) => self.releasing = Some(Releasing { _used: used, touch, until: Instant::now() + TOUCH_WAIT }),
            (_, Some(touch)) => self.helpers.push(touch.pid),
            _ => {}
        }
    }

    /// Lets the lock go once lume-index ended, or now (`at_once`, or too long): it is reaped with
    /// the other helpers then.
    pub(crate) fn card2_settle(&mut self, at_once: bool) {
        let Some(r) = self.releasing.take() else { return };
        if proc::poll(&[r.touch.pidfd_raw()], Some(Duration::ZERO))[0] {
            proc::reap(r.touch.pid);
        } else if at_once || Instant::now() >= r.until {
            log("card 2: released with lume-index still writing");
            self.helpers.push(r.touch.pid);
        } else {
            self.releasing = Some(r);
        }
    }

    /// Readable when [`Run::card2_settle`] has something to do.
    pub(crate) fn releasing_fd(&self) -> Option<RawFd> {
        self.releasing.as_ref().map(|r| r.touch.pidfd_raw())
    }
}
