//! lume-link 5.3, 5.4: calling another console from the Lume menu, and the search on the direct
//! cable: the methods of [`Run`] around linkcall.rs.

use std::os::fd::RawFd;
use std::path::PathBuf;
use std::time::Instant;

use crate::launch::Launch;
use crate::{game_title, link_state_mark, linkcall, linkrun, log, slots, Overlay, Run};

impl Run {
    /// What a game alone offers for a call: a RetroArch game whose core has a link mode in the
    /// catalog, or a native runner's with its own (LÖVE, 13.2: the runner's id stands for the
    /// core). None for a game opened in a match, the RetroArch menu and every other runner.
    pub(crate) fn call_game_of(&self, l: &Launch) -> Option<linkcall::CallGame> {
        if l.menu || self.link.is_some() {
            return None;
        }
        let catalog = lume_core::catalog::Catalog::load(&lume_core::paths::catalog()).ok()?;
        let rom = PathBuf::from(l.argv.last().cloned().unwrap_or_default());
        let key = if l.runner == "retroarch" { &l.core } else { &l.runner };
        linkcall::CallGame::of(&catalog, &l.system, key, &rom, &l.path, &game_title(l))
    }

    /// The menu's line of the call from lume-link's state (read here when not given). True when
    /// the list changed.
    pub(crate) fn refresh_call_row(&self, ov: &mut Overlay, st: Option<Option<&lume_core::link::LinkState>>) -> bool {
        if ov.call_game.is_none() || ov.call_match {
            return ov.menu.set_call_row(None);
        }
        let read;
        let st = match st {
            Some(s) => s,
            None => {
                read = lume_core::link::LinkState::read(&lume_core::link::state_path());
                read.as_ref()
            }
        };
        let row = linkcall::row(ov.call_game.as_ref(), st, ov.call.is_some());
        ov.menu.set_call_row(row)
    }

    /// A sheet of the call over the open menu, or its notice with the menu closed.
    fn call_sheet(&self, ov: &mut Overlay, pid: libc::pid_t, sheet: linkcall::Sheet) {
        if ov.menu.show_sheet(sheet) {
            return;
        }
        let (title, sub) = ov.menu.sheet_notice(sheet);
        let n = slots::Notice { kind: slots::Kind::Fail, ms: linkrun::LINK_NOTICE_MS, title, sub, pic: None };
        self.notice(ov, pid, &n);
    }

    /// A on "Call another console": the save copied once per game (6.2, D7), then the invitation
    /// with the game's offer; a game that hosts in place (netpacket) offers its port.
    pub(crate) fn call_start(&self, ov: &mut Overlay, pid: libc::pid_t) {
        use linkcall::Sheet;
        let Some(g) = ov.call_game.clone() else { return };
        let st = lume_core::link::LinkState::read(&lume_core::link::state_path());
        let Some(s) = st.as_ref().filter(|s| s.phase == lume_core::link::Phase::Session && s.others().next().is_some()) else {
            log("link: call: no other console in the session any more");
            return self.call_sheet(ov, pid, Sheet::Lost);
        };
        let other = linkcall::other_of(s);
        ov.menu.set_other(&other);
        if !ov.call_copied {
            let saves = lume_core::savecopy::SaveSet::of_rom(&lume_core::paths::storage().join("saves"), &g.rom);
            match saves.backup(&lume_core::savecopy::stamp_now()) {
                Ok(b) => {
                    log(&format!("link: call: save copied ({})", if matches!(b, lume_core::savecopy::Backup::NoSave) { "no save yet" } else { "copy made" }));
                    ov.call_copied = true;
                }
                Err(e) => {
                    log(&format!("link: call: the save was not copied ({e}): no call"));
                    let sheet = if e == lume_core::savecopy::CopyError::NoSpace { Sheet::CardFull } else { Sheet::CopyFail };
                    return self.call_sheet(ov, pid, sheet);
                }
            }
        }
        let offer = lume_core::catalog::Catalog::load(&lume_core::paths::catalog()).ok().and_then(|c| g.offer(&c, &lume_core::linkfit::Dirs::console()));
        let Some((offer, port)) = offer else {
            log("link: call: no offer for this game (no link mode, or out of the format)");
            return self.call_sheet(ov, pid, Sheet::NoMode);
        };
        let modes: Vec<&str> = offer.modes.iter().map(|m| m.id.as_str()).collect();
        if !lume_core::link::send(&lume_core::link::Request::Invite { offer: offer.clone(), port }) {
            log("link: call: the invitation did not reach lume-link");
            return self.call_sheet(ov, pid, Sheet::Lost);
        }
        log(&format!("link: call: invitation sent from the running game ({} {}, modes {}{})", g.system, g.core, modes.join(","), port.map_or_else(|| ", the game reopens".to_string(), |p| format!(", hosting in place on port {p}"))));
        ov.call = Some(linkcall::Call::new(g.in_place, &other));
        ov.call_since = Some((Instant::now(), link_state_mark()));
        ov.menu.show_sheet(Sheet::Waiting);
    }

    /// Cancel on the waiting sheet: the invitation, or the start it reached.
    pub(crate) fn call_cancel(&self, ov: &mut Overlay) {
        use lume_core::link::{Phase, Reason, Request};
        let Some(c) = ov.call.take() else { return };
        let st = lume_core::link::LinkState::read(&lume_core::link::state_path());
        let Some(invite) = c.cancel_invite(st.as_ref()) else {
            log("link: call: cancelled before lume-link showed it");
            return;
        };
        let started = st.as_ref().is_some_and(|s| matches!(s.phase, Phase::Starting | Phase::Match));
        let r = if started { Request::End { invite, reason: Reason::Cancelled } } else { Request::Cancel { invite } };
        lume_core::link::send(&r);
        log(&format!("link: call: invitation {invite} cancelled in the menu"));
    }

    /// A on "Look for another console": the flag for usb-gadget (root), which turns the host
    /// role on (R36S) or starts the member's search again (GA36); the sheet waits for a session.
    pub(crate) fn find_start(&self, ov: &mut Overlay, pid: libc::pid_t) {
        let power = linkcall::has_role_switch();
        if let Err(e) = linkcall::ask_search(&self.runtime, pid) {
            log(&format!("link: search: the flag for usb-gadget was not written: {e}"));
            return self.call_sheet(ov, pid, linkcall::Sheet::NotFound);
        }
        log(&format!("link: search on the direct cable asked from the menu ({})", if power { "this console powers the cable" } else { "the other console powers the cable" }));
        ov.search = Some(Instant::now() + linkcall::NO_CONSOLE_AFTER);
        ov.menu.show_sheet(linkcall::Sheet::Search { power });
    }

    /// Every second while a call or a search goes on, or the menu is open: lume-link's state.
    pub(crate) fn call_tick(&self, ov: &mut Overlay, l: &Launch, pid: libc::pid_t, input: Option<RawFd>) {
        use linkcall::{Sheet, Step};
        use lume_core::link::{Phase, Request};
        if ov.call_game.is_none() || !(ov.call.is_some() || ov.search.is_some() || ov.menu.is_open()) {
            return;
        }
        let st = lume_core::link::LinkState::read(&lume_core::link::state_path());
        let mut redraw = false;
        let steps = match (ov.call.as_mut(), ov.call_game.as_ref()) {
            (Some(c), Some(g)) => {
                let (since, mark) = ov.call_since.unwrap_or((Instant::now(), None));
                c.observe(st.as_ref(), link_state_mark() != mark, since.elapsed(), g)
            }
            _ => Vec::new(),
        };
        for step in steps {
            match step {
                Step::Ended(sheet) => {
                    log(&format!("link: call: ended ({})", sheet.map_or("cancelled".to_string(), |s| format!("{s:?}"))));
                    ov.call = None;
                    match sheet {
                        Some(s) => self.call_sheet(ov, pid, s),
                        None if ov.menu.sheet() == Some(Sheet::Waiting) => ov.menu.back_to_list(),
                        None => {}
                    }
                    redraw = true;
                }
                Step::HostInPlace { invite } => {
                    // the game runs again, then RetroArch hosts in it (a toggle: never twice)
                    self.close_overlays(l, pid, input, ov);
                    let server = st.as_ref().and_then(|s| s.play.as_ref()).and_then(|p| p.start.as_ref()).map(|s| s.server.ip()).filter(|ip| !ip.is_unspecified());
                    if self.host_in_place(ov, server) {
                        log(&format!("link: call: invitation {invite} accepted, hosting in place on port {}", linkrun::STANDBY_PORT));
                    } else {
                        log(&format!("link: call: invitation {invite}: no link address to host on: no match"));
                        lume_core::link::send(&Request::End { invite, reason: lume_core::link::Reason::StartFailed });
                        ov.call = None;
                        self.call_sheet(ov, pid, Sheet::Lost);
                        break;
                    }
                }
                Step::Ready { invite } => {
                    lume_core::link::send(&Request::Ready { invite });
                    log(&format!("link: call: invitation {invite} accepted, ready (the save was copied)"));
                }
                Step::Reopen { invite, link } => {
                    let other = ov.call.as_ref().map(|c| c.other.clone()).unwrap_or_default();
                    self.close_overlays(l, pid, input, ov);
                    log(&format!("link: call: invitation {invite}: the game reopens as {link}"));
                    if l.runner == "retroarch" {
                        self.relink_start(ov, l, pid, invite, link, &other);
                    } else {
                        // a native game has no state to come back to: it opens again in the match
                        ov.restart = Some((invite, link));
                    }
                }
                Step::Linked { other } => {
                    log(&format!("link: call: the match with the {other} began, hosted here"));
                    // the waiting sheet, or a menu opened again since, would keep the game paused
                    self.close_overlays(l, pid, input, ov);
                    ov.call = None;
                    ov.call_match = true;
                    ov.link_end_sent = false;
                    ov.menu.set_linked(true);
                    let mut w = linkrun::Watch::default();
                    w.observe(st.as_ref());
                    ov.link_watch = Some(w);
                    // the same words whatever links underneath (user, 2026-12-21)
                    let mut n = linkrun::linked_notice(&ov.lang, &other);
                    n.sub = lume_core::gametext::text(&ov.lang, lume_core::gametext::Text::PlayingTogether, "");
                    self.notice(ov, pid, &n);
                }
            }
        }
        if let Some(until) = ov.search {
            let found = st.as_ref().is_some_and(|s| s.phase == Phase::Session && s.others().next().is_some());
            if found || Instant::now() >= until {
                ov.search = None;
                linkcall::end_search(&self.runtime);
                if found {
                    log("link: search: another console is on the cable");
                    self.refresh_call_row(ov, Some(st.as_ref()));
                    if matches!(ov.menu.sheet(), Some(Sheet::Search { .. })) {
                        // the search was to play together: the invitation goes at once, as from
                        // the launcher (the user, 2026-12-26)
                        ov.menu.back_to_list();
                        self.call_start(ov, pid);
                    }
                } else {
                    log("link: search: no console on the cable");
                    if matches!(ov.menu.sheet(), Some(Sheet::Search { .. })) || !ov.menu.is_open() {
                        self.call_sheet(ov, pid, Sheet::NotFound);
                    }
                }
                redraw = true;
            }
        }
        if ov.menu.is_open() {
            redraw |= self.refresh_call_row(ov, Some(st.as_ref()));
            if redraw {
                self.draw_menu(ov);
            }
        }
    }

    /// The game ends with a call or a search going on: the invitation is cancelled (a reopen
    /// keeps its match), the flag of the search goes.
    pub(crate) fn call_end(&self, ov: &mut Overlay, reopen: bool) {
        if ov.search.take().is_some() {
            linkcall::end_search(&self.runtime);
        }
        if !reopen && ov.call.as_ref().is_some_and(|c| !c.in_match()) {
            self.call_cancel(ov);
        }
    }
}
