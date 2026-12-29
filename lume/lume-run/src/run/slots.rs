//! The save state slots of a running game (launcher-adjustments 12.3, D10): the slot moves, the
//! queue of commands to RetroArch or the emulator, and the check of a save by its file
//! (slots.rs has the pure part).

use std::os::fd::RawFd;
use std::time::Instant;

use crate::launch::Launch;
use crate::{actions, log, save_wait, slots, Overlay, Run};

impl Run {
    /// The menu's slot row from the current slot (none without slots).
    pub(crate) fn refresh_slot_row(&self, ov: &mut Overlay) {
        let row = ov.slots.as_ref().map(|s| (slots::label(&ov.lang, s.cur), s.row_value(&ov.lang)));
        ov.menu.set_slot_row(row);
    }

    /// Fn+R1 / Fn+L1 or the menu's Save state / Load state: RetroArch's slot brought to the
    /// current one, then the command (the queue keeps the gap between them).
    pub(crate) fn queue_state(&self, ov: &mut Overlay, save: bool) {
        let Some(s) = ov.slots.as_mut() else { return };
        for c in s.sync() {
            ov.queue.push(slots::Job::Step(c));
        }
        let slot = s.cur;
        ov.queue.push(if save { slots::Job::Save(slot) } else { slots::Job::Load(slot) });
    }

    /// ◀ or ▶ of the slot: the current slot moves, RetroArch follows, the notice (Fn+◀▶ only:
    /// the menu shows the slot on its own row).
    pub(crate) fn slot_step(&self, ov: &mut Overlay, pid: libc::pid_t, d: i32, notice: bool) {
        let Some(s) = ov.slots.as_mut() else { return };
        s.step(d);
        for c in s.sync() {
            ov.queue.push(slots::Job::Step(c));
        }
        let n = s.notice_slot(&ov.lang);
        self.refresh_slot_row(ov);
        if notice {
            self.notice(ov, pid, &n);
        }
    }

    /// The slot commands that are due, and the check of a pending save (D10: after each action
    /// lume-run checks the slot's file and passes the result to lume-menu).
    pub(crate) fn slot_work(&self, l: &Launch, pid: libc::pid_t, input: Option<RawFd>, ov: &mut Overlay) {
        let now = Instant::now();
        // the command of an action: RetroArch's network command, else the runner's own form
        // (a standalone emulator's key, 2.16)
        let send = |a: &str| match l.action(a) {
            Some(lume_core::runner::ActionForm::RetroarchCmd(cmd)) => self.ra(cmd),
            form => {
                actions::run(form, self.ra_port, pid, input, &log);
            }
        };
        if !ov.menu.is_open() {
            if let Some(job) = ov.queue.pop_due(now) {
                match job {
                    slots::Job::Step(c) => self.ra(c),
                    slots::Job::Save(slot) => {
                        if let (Some(_), Some(s)) = (l.action("save_state"), ov.slots.as_ref()) {
                            ov.save_wait = Some(slots::SaveWait::new(s, slot, now, save_wait()));
                            send("save_state");
                        }
                    }
                    slots::Job::Load(slot) => {
                        if let (Some(_), Some(s)) = (l.action("load_state"), ov.slots.as_ref()) {
                            // load: the file exists, else nothing goes to the game
                            let n = if s.stamp(slot).is_some() {
                                send("load_state");
                                s.notice_loaded(&ov.lang, slot)
                            } else {
                                log(&format!("load: slot {} is empty", slot + 1));
                                s.notice_nothing_to_load(&ov.lang, slot)
                            };
                            self.notice(ov, pid, &n);
                        }
                    }
                }
            }
        }
        let done = match (ov.save_wait.as_mut(), ov.slots.as_ref()) {
            (Some(w), Some(s)) => w.check(s, now).map(|ok| (ok, w.slot)),
            _ => None,
        };
        if let (Some((ok, slot)), Some(s)) = (done, ov.slots.as_ref()) {
            ov.save_wait = None;
            let n = if ok {
                s.notice_saved(&ov.lang, slot)
            } else {
                log(&format!("save: the file of slot {} did not change", slot + 1));
                self.card2_check();
                s.notice_not_saved(&ov.lang, slot)
            };
            self.notice(ov, pid, &n);
        }
    }
}
