//! The match of a game (lume-link 6.1) and the automatic link of the direct cable (5.5, 5.7,
//! 5.8, 8.3): the methods of [`Run`] that open a game as a match, tell `lume-link` about it and
//! follow it every second (linkrun.rs has the pure part).

use std::path::PathBuf;
use std::time::Instant;

use crate::launch::Launch;
use crate::{game_title, linkrun, log, save_wait, slots, Joining, LinkSession, Overlay, Relink, Run};

impl Run {
    /// The match of a launch with a `link=` line (lume-link 6.1): the game's argv gets the
    /// netplay arguments and the settings of the run, and a `core_options` mode its options
    /// file of the session. Anything wrong opens the game alone, said in the log; a start
    /// without the game (P-150, no content) that cannot work is an error: no game opens.
    pub(crate) fn link_session(&self, l: &mut Launch) -> Result<Option<LinkSession>, String> {
        let Some(value) = l.link.as_deref() else { return Ok(None) };
        let no_content = l.path.is_empty();
        if !l.menu && l.runner != "retroarch" && !no_content {
            // 13.2: a native runner's game that plays over the network itself (LÖVE)
            let value = value.to_string();
            return Ok(self.game_link_session(l, &value));
        }
        if l.menu || l.runner != "retroarch" {
            log(&format!("link ignored: runner {} has no link", l.runner));
            return if no_content { Err(format!("runner {} has no link", l.runner)) } else { Ok(None) };
        }
        let alone = |why: &str| -> Result<Option<LinkSession>, String> {
            if no_content {
                return Err(why.to_string());
            }
            log(&format!("link: {why}: the game opens alone"));
            Ok(None)
        };
        let m = match lume_core::linkmatch::MatchInput::from_launch(value, &l.system, &l.core, &l.path) {
            Ok(m) => m,
            Err(e) => return alone(&e),
        };
        let catalog = match lume_core::catalog::Catalog::load(&lume_core::paths::catalog()) {
            Ok(c) => c,
            Err(e) => return alone(&e),
        };
        // P-150: a member of a single-pak start with no copy of the game
        let bios = lume_core::catalog::BiosDirs::console();
        let no_game = match m.link_mode(&catalog).map(|mode| linkrun::no_game_plan(&m, mode, &l.path, bios.with(&mode.bios), &self.runtime)) {
            Some(Err(e)) => return Err(e),
            Some(Ok(set)) => set,
            None => None,
        };
        let content = PathBuf::from(l.argv.last().cloned().unwrap_or_default());
        let fit = lume_core::linkfit::Dirs::console().of(&l.root());
        let dirs = linkrun::OptionsDirs { config: fit.config, start: fit.start, info: fit.info, runtime: self.runtime.clone() };
        let mut plan = match linkrun::prepare(&m, &catalog, &content, &dirs) {
            Ok(p) => p,
            Err(e) => return alone(&e),
        };
        let options = match &plan.options {
            Some((path, text)) => match linkrun::SessionFile::write(path, text) {
                Ok(f) => Some(f),
                Err(e) => return alone(&format!("core options of the session not written: {e}")),
            },
            None => None,
        };
        if let Some(set) = no_game {
            if let Err(e) = linkrun::fresh_no_game_dir(&self.runtime) {
                return Err(format!("the saves folder of the run was not made: {e}"));
            }
            plan.set.extend(set);
            log(&format!("link: no copy of the game here: the core opens with no content, its saves in {} (discarded)", lume_core::rundir::single_pak(&self.runtime).display()));
        }
        let pad = self.match_pad(l, m.role);
        linkrun::apply(&mut l.argv, &plan);
        // D11 (RetroArch patch 0025): the center's netplay host listens on its link address only
        if let Some(ip) = linkrun::bind_address(&m, plan.how) {
            l.env.push((linkrun::BIND_ENV.to_string(), ip.to_string()));
            log(&format!("link: the netplay host listens on {ip} only"));
        }
        log(&format!("link: {} of a {} match ({:?}), server port {}", m.role.as_str(), m.mode, plan.how, m.port()));
        Ok(Some(LinkSession { input: m, how: plan.how, pad, _options: options }))
    }

    /// The pad of a match (controller-profiles D6), the same on every console: the host's, or the
    /// factory one when a player is of a version that does not agree on it. The keys of the game
    /// alone leave the argv, also when it is the running game that reopens; the buttons stay this
    /// console's. Returns the pad, None where the system has no more than one.
    fn match_pad(&self, l: &mut Launch, role: lume_core::catalog::LinkRole) -> Option<String> {
        use lume_core::catalog::{Emulator, LinkRole};
        use lume_core::gameid::Card;
        use lume_core::paths::Root;
        // with what the card says of the system (the turbo), as the launcher reads it
        let catalog = lume_core::catalog::load_all("lume-run", false).ok()?.catalog;
        let system = catalog.system(&l.system)?;
        let emulator = Emulator::libretro(&l.core);
        let options = lume_core::options::Options::of_card(Root::of(Card::One).lume(), l.root().lume());
        let state = lume_core::link::LinkState::read(&lume_core::link::state_path());
        let wanted = match role {
            LinkRole::Center => state.filter(|s| s.takes_pad).and_then(|_| options.pad_choice(system, &emulator, &l.path)).map(|c| c.pad),
            LinkRole::Member => state.and_then(|s| s.pad),
        };
        let m = options.match_pad(system, &emulator, &l.path, wanted.as_deref())?;
        linkrun::set_pad(&mut l.argv, &m.sets);
        let whose = if wanted.as_ref() == Some(&m.pad) { "the host's" } else { "the factory one" };
        log(&format!("link: the pad of the match is {} ({whose}), the buttons here are {}", m.pad, m.profile));
        Some(m.pad)
    }

    /// 13.2: the match of a native runner with its own link mode (`how = "game"`, the catalog's
    /// `runner_links`, LÖVE). The runner's id stands for the core; the game plays over the
    /// network itself, and gets the role, the server and this console's name in its environment
    /// ([`linkrun::game_env`]). Anything wrong opens the game alone, said in the log.
    fn game_link_session(&self, l: &mut Launch, value: &str) -> Option<LinkSession> {
        let alone = |why: &str| {
            log(&format!("link: {why}: the game opens alone"));
            None
        };
        let m = match lume_core::linkmatch::MatchInput::from_launch(value, &l.system, &l.runner, &l.path) {
            Ok(m) => m,
            Err(e) => return alone(&e),
        };
        let catalog = match lume_core::catalog::Catalog::load(&lume_core::paths::catalog()) {
            Ok(c) => c,
            Err(e) => return alone(&e),
        };
        match m.link_mode(&catalog) {
            Some(mode) if mode.how == "game" => {}
            Some(mode) => return alone(&format!("runner {} mode {} is not a game mode ({})", l.runner, mode.id, mode.how)),
            None => return alone(&format!("runner {} has no link mode {}", l.runner, m.mode)),
        }
        let state = lume_core::link::LinkState::read(&lume_core::link::state_path());
        let name = state.as_ref().and_then(|s| s.member(s.me)).map(|me| me.console.model.to_uppercase()).unwrap_or_default();
        l.env.extend(linkrun::game_env(&m, &name));
        log(&format!("link: {} of a {} match (the game's own network), server port {}", m.role.as_str(), m.mode, m.port()));
        Some(LinkSession { input: m, how: linkrun::How::Game, pad: None, _options: None })
    }

    /// A start without the game that cannot open (P-150): the match ends for the others, the
    /// launcher is left the sheet of a missing BIOS, and no game opens.
    pub(crate) fn no_game_refused(&self, why: &str) {
        log(&format!("link: the game-less start does not open: {why}"));
        self.start_failed();
        if why.starts_with(linkrun::NO_BIOS) {
            if let Err(e) = linkrun::write_notice(&self.runtime, "no_bios") {
                log(&format!("link: the notice for the launcher was not written: {e}"));
            }
        }
    }

    /// The match of a game that does not open ends for the other consoles.
    pub(crate) fn start_failed(&self) {
        let invite = lume_core::link::LinkState::read(&lume_core::link::state_path()).and_then(|s| s.play.map(|p| p.invite)).unwrap_or(0);
        if !lume_core::link::send(&linkrun::end_request(invite, lume_core::link::Reason::StartFailed)) {
            log("link: the end of the start did not reach lume-link");
        }
    }

    /// A RetroArch game opened alone on a core that can host with the game open (`netpacket`,
    /// tasks 5.3 and 5.5): the netplay settings of a match for this run, so a later call, or the
    /// cable going in, never announces the game or opens the router. Since 5.5 also without a
    /// session: the cable may come while the game runs.
    pub(crate) fn link_standby(&self, l: &mut Launch) {
        // the core's own cable (8.3) needs no netplay settings
        if l.link.is_some() || self.auto_offer.is_none() || self.auto_way != Some(linkrun::AutoWay::Netplay) {
            return;
        }
        let plan = linkrun::Plan { how: linkrun::How::Netpacket, set: linkrun::standby_keys(), args: Vec::new(), options: None };
        linkrun::apply(&mut l.argv, &plan);
        // D11 (RetroArch patch 0030): the cable may come later, so the address goes in a file
        // right before RetroArch hosts; none is left of another game
        let _ = lume_core::rundir::write_link_bind(&self.runtime, None);
        l.env.push((linkrun::BIND_ENV.to_string(), lume_core::rundir::link_bind(&self.runtime).display().to_string()));
        log("link: standby netplay settings for this run (the game links by itself)");
    }

    /// RetroArch hosts in the running game (`netpacket`, NETPLAY_HOST_TOGGLE), listening on the
    /// link address only (D11): the one of the match when lume-link says it, else this console's
    /// on the cable. A toggle: sent once while the address is the same; with another one (the
    /// cable came back with another console) the old host ends first. False with no address.
    pub(crate) fn host_in_place(&self, ov: &mut Overlay, server: Option<std::net::IpAddr>) -> bool {
        let Some(ip) = server.or_else(|| lume_core::usb::read().ok().and_then(|s| s.link_address()).map(std::net::IpAddr::V4)) else {
            return false;
        };
        let hosting = ov.auto.as_ref().and_then(|a| a.hosting);
        if hosting == Some(ip) {
            return true;
        }
        if let Err(e) = lume_core::rundir::write_link_bind(&self.runtime, Some(ip)) {
            log(&format!("link: the address to host on was not written: {e}"));
            return false;
        }
        if hosting.is_some() {
            linkrun::ask_host(self.ra_port);
        }
        linkrun::ask_host(self.ra_port);
        if let Some(a) = ov.auto.as_mut() {
            a.hosting = Some(ip);
        }
        log(&format!("link: RetroArch hosts in the running game on {ip} only"));
        true
    }

    /// The offer of a game that links by itself on the direct cable (5.5): a RetroArch game whose
    /// core has a `netpacket` mode for its system in the catalog. None for any other.
    pub(crate) fn auto_offer_of(&self, l: &Launch) -> Option<lume_core::link::Offer> {
        // a core opened with no content (P-150) has no game to offer
        if l.menu || l.runner != "retroarch" || (l.path.is_empty() && l.link.is_some()) {
            return None;
        }
        let catalog = lume_core::catalog::Catalog::load(&lume_core::paths::catalog()).ok()?;
        let rom = PathBuf::from(l.argv.last().cloned().unwrap_or_default());
        linkrun::auto_offer(&catalog, &l.system, &l.core, &rom, &lume_core::linkfit::Dirs::console().of(&l.root()), &game_title(l))
    }

    /// How the game of [`Self::auto_offer_of`] starts its automatic match (8.3).
    pub(crate) fn auto_way_of(&self, l: &Launch) -> Option<linkrun::AutoWay> {
        let catalog = lume_core::catalog::Catalog::load(&lume_core::paths::catalog()).ok()?;
        linkrun::auto_way(&catalog, &l.system, &l.core)
    }

    /// Asks `lume-link` to end the match for everyone (D8, D15), once per game: a match the
    /// launch file opened, or an automatic one this console hosts in place (5.5).
    pub(crate) fn link_end(&self, reason: lume_core::link::Reason, sent: &mut bool, invite: Option<u32>, auto_match: bool) {
        if (self.link.is_none() && !auto_match) || std::mem::replace(sent, true) {
            return;
        }
        let now = lume_core::link::LinkState::read(&lume_core::link::state_path()).and_then(|s| s.play.map(|p| p.invite));
        if !lume_core::link::send(&linkrun::end_request(now.or(invite).unwrap_or(0), reason)) {
            log("link: the end of the match did not reach lume-link");
        }
    }

    /// `busy` to lume-link (D15): a game open outside a match (with the offer of a game that
    /// links by itself, 5.5), or closed. Nothing waits; no lume-link is no error.
    pub(crate) fn link_busy(&self, on: bool) {
        let r = lume_core::link::Request::Busy { on, auto: self.auto_offer.clone().filter(|_| on) };
        if lume_core::link::send(&r) {
            log(&format!("link: busy {} told to lume-link{}", if on { "on" } else { "off" }, if on && self.auto_offer.is_some() { " (the game links by itself)" } else { "" }));
        }
    }

    /// The automatic link of the direct cable (5.5), every second: lume-link told of the game,
    /// the save copied and `ready` said, the host serving in place, the member reopening.
    pub(crate) fn auto_tick(&self, ov: &mut Overlay, l: &Launch, pid: libc::pid_t) {
        use lume_core::link::{Reason, Request};
        let Some(a) = ov.auto.as_mut() else { return };
        let st = lume_core::link::LinkState::read(&lume_core::link::state_path());
        if let Some(p) = st.as_ref().and_then(|s| s.play.as_ref()) {
            ov.link_invite = Some(p.invite);
        }
        let steps = a.observe(st.as_ref());
        for step in steps {
            match step {
                linkrun::AutoStep::Tell => self.link_busy(true),
                linkrun::AutoStep::Prepare { invite, host, server } => {
                    // the save copied before the match (6.2, D7); a failure ends the start
                    let rom = PathBuf::from(l.argv.last().cloned().unwrap_or_default());
                    let saves = lume_core::savecopy::SaveSet::of_rom(&l.root().saves(), &rom);
                    match saves.backup(&lume_core::savecopy::stamp_now()) {
                        Ok(b) => log(&format!("link: automatic match {invite}: save copied ({})", if matches!(b, lume_core::savecopy::Backup::NoSave) { "no save yet" } else { "copy made" })),
                        Err(e) => {
                            log(&format!("link: automatic match {invite}: the save was not copied ({e}): no match"));
                            lume_core::link::send(&Request::End { invite, reason: Reason::SaveCopy });
                            continue;
                        }
                    }
                    if let (true, Some(linkrun::AutoWay::Cable { port })) = (host, self.auto_way) {
                        // 8.3: the core's own cable, its server on the link address, set in the
                        // running game through the cable file
                        let Some(ip) = server else {
                            log(&format!("link: automatic match {invite}: no link address for the cable: no match"));
                            lume_core::link::send(&Request::End { invite, reason: Reason::StartFailed });
                            continue;
                        };
                        let at = std::net::SocketAddr::new(ip, port);
                        if let Err(e) = linkrun::write_cable(&self.runtime, lume_core::catalog::LinkRole::Center, at) {
                            log(&format!("link: automatic match {invite}: the cable file was not written ({e}): no match"));
                            lume_core::link::send(&Request::End { invite, reason: Reason::StartFailed });
                            continue;
                        }
                        log(&format!("link: automatic match {invite}: the core's cable serves on {at} in the running game"));
                        lume_core::link::send(&Request::Ready { invite });
                        lume_core::link::send(&Request::Serving { invite, port, pad: None });
                        continue;
                    }
                    lume_core::link::send(&Request::Ready { invite });
                    if host {
                        // RetroArch hosts in the running game (netpacket, NETPLAY_HOST_TOGGLE);
                        // a toggle: never twice
                        if !self.host_in_place(ov, server) {
                            log(&format!("link: automatic match {invite}: no link address to host on: no match"));
                            lume_core::link::send(&Request::End { invite, reason: Reason::StartFailed });
                            continue;
                        }
                        log(&format!("link: automatic match {invite}: hosting in place on port {}", linkrun::STANDBY_PORT));
                        lume_core::link::send(&Request::Serving { invite, port: linkrun::STANDBY_PORT, pad: None });
                    }
                }
                linkrun::AutoStep::Linked { other } => {
                    log(&format!("link: automatic match with the {other} began, hosted here"));
                    let n = linkrun::linked_notice(&ov.lang, &other);
                    self.notice(ov, pid, &n);
                }
                linkrun::AutoStep::Ended(ev) => {
                    log(&format!("link: automatic match: {ev:?}"));
                    // 8.3: the core's cable goes with the match
                    if linkrun::remove_cable(&self.runtime) {
                        log("link: the core's cable taken away");
                    }
                    let n = linkrun::event_notice(&ov.lang, &ev);
                    self.notice(ov, pid, &n);
                }
                linkrun::AutoStep::Join { invite, server, other, .. } if matches!(self.auto_way, Some(linkrun::AutoWay::Cable { .. })) => {
                    self.cable_join(ov, pid, invite, server, &other);
                }
                linkrun::AutoStep::Join { invite, server, mode, other } => self.join_start(ov, l, pid, invite, server, mode, other),
            }
        }
    }

    /// The rules of the first cable test (5.7), every second of a game: the flag usb-gadget
    /// probes the cable by only while the core says the game waits for a link (or the match it
    /// found goes on), and the performance mode while a match lasts (any mode, both roles).
    pub(crate) fn link_rules_tick(&self, ov: &mut Overlay, pid: libc::pid_t) {
        if ov.auto.is_some() {
            // the flag going away ends the link of the cable: never under a match, nor under
            // an invitation that waits for its answer on either side (seen 2026-12-24)
            let hosting = ov.auto.as_ref().is_some_and(|a| a.hosting_a_match()) || ov.call.is_some() || ov.call_match || self.invited(ov);
            match ov.auto_flag.step(linkrun::link_wanted(&self.runtime), hosting, lume_core::signals::auto_set(&self.runtime), Instant::now()) {
                Some(true) => match lume_core::signals::set_auto(&self.runtime, pid) {
                    Ok(()) => log("link: the game waits for a link: the cable may be probed"),
                    Err(e) => log(&format!("link: the flag of a game that links by itself was not written: {e}")),
                },
                Some(false) => {
                    lume_core::signals::clear_auto(&self.runtime);
                    log("link: the game no longer waits for a link: no more probes");
                }
                None => {}
            }
        }
        if let Some(on) = ov.match_power.step(linkrun::in_match(ov.link_watch.as_ref(), ov.auto.as_ref())) {
            lume_core::power::notify(&lume_core::power::Message::Match(on));
            log(&format!("link: match {}: performance mode {}", if on { "on" } else { "off" }, if on { "asked" } else { "back to the user's setting" }));
        }
        // the menu of a match (D8) also for a match begun in the running game (5.5 host, 5.8
        // member): no Reset and no Load state while it lasts
        let linked = self.in_a_match(ov);
        ov.menu.set_linked(linked);
    }

    /// A match goes on in this game (D8): opened as one by the launch file, or an automatic
    /// match begun in the running game (hosted in place, or joined in place: 5.8). RetroArch's
    /// own hotkeys (MATCH_KEYS) are settings read at its start, which no network command
    /// changes: an in-place match keeps the user's; Lume binds none of them to the pad, and its
    /// own chords and menu follow this.
    pub(crate) fn in_a_match(&self, ov: &Overlay) -> bool {
        // a call from the Lume menu that hosts in place is a match too (5.3)
        self.link.is_some() || ov.auto.as_ref().is_some_and(|a| a.hosting_a_match()) || ov.call_match
    }

    /// The member of an automatic match (5.8): RetroArch joins the center in the running game
    /// (NETPLAY_CONNECT, patch 0024); the answer is awaited by [`Self::join_work`]. A command
    /// that cannot go reopens at once.
    #[allow(clippy::too_many_arguments)]
    fn join_start(&self, ov: &mut Overlay, l: &Launch, pid: libc::pid_t, invite: u32, server: std::net::SocketAddr, mode: String, other: String) {
        if ov.joining.is_some() || ov.relink.is_some() {
            return;
        }
        match linkrun::Join::start(self.ra_port, server, Instant::now(), linkrun::CONNECT_WAIT) {
            Ok(join) => {
                log(&format!("link: automatic match {invite}: joining {server} in the running game"));
                ov.joining = Some(Joining { join, invite, server, mode, other });
            }
            Err(e) => {
                log(&format!("link: automatic match {invite}: the join was not sent ({e}): reopening"));
                self.relink_start(ov, l, pid, invite, linkrun::member_link(server, &mode), &other);
            }
        }
    }

    /// The member of an automatic match of the core's own cable (8.3): the cable file makes the
    /// running game a client of the center's server, no reopen. The match is followed as the
    /// host's; a file that cannot be written ends it.
    fn cable_join(&self, ov: &mut Overlay, pid: libc::pid_t, invite: u32, server: std::net::SocketAddr, other: &str) {
        use lume_core::link::{Reason, Request};
        if let Err(e) = linkrun::write_cable(&self.runtime, lume_core::catalog::LinkRole::Member, server) {
            log(&format!("link: automatic match {invite}: the cable file was not written ({e}): the game goes on alone"));
            lume_core::link::send(&Request::End { invite, reason: Reason::StartFailed });
            return;
        }
        log(&format!("link: automatic match {invite}: the core's cable joins {server} in the running game"));
        let st = lume_core::link::LinkState::read(&lume_core::link::state_path());
        if let Some(a) = ov.auto.as_mut() {
            a.joined_here(st.as_ref());
        }
        let n = linkrun::linked_notice(&ov.lang, other);
        self.notice(ov, pid, &n);
    }

    /// The answer of RetroArch to the join: in the match (the notice of the host, the match
    /// followed as the host does), or the reopen (refused, or no answer in CONNECT_WAIT).
    pub(crate) fn join_work(&self, ov: &mut Overlay, l: &Launch, pid: libc::pid_t) {
        let Some(end) = ov.joining.as_ref().and_then(|j| j.join.check(Instant::now())) else { return };
        let j = ov.joining.take().expect("joining");
        match end {
            linkrun::JoinEnd::Joined => {
                log(&format!("link: automatic match {}: joined the {} in the running game", j.invite, j.other));
                let st = lume_core::link::LinkState::read(&lume_core::link::state_path());
                if let Some(a) = ov.auto.as_mut() {
                    a.joined_here(st.as_ref());
                }
                let n = linkrun::linked_notice(&ov.lang, &j.other);
                self.notice(ov, pid, &n);
            }
            linkrun::JoinEnd::Reopen(why) => {
                log(&format!("link: automatic match {}: {why}: reopening as a member", j.invite));
                self.relink_start(ov, l, pid, j.invite, linkrun::member_link(j.server, &j.mode), &j.other);
            }
        }
    }

    /// The member of an automatic match (5.5) when the join in the running game fails (5.8): a
    /// state is saved in RetroArch's current slot (the user's state of that slot set aside),
    /// then the game closes and opens again as a member of the match, from that state.
    pub(crate) fn relink_start(&self, ov: &mut Overlay, l: &Launch, pid: libc::pid_t, invite: u32, link: String, other: &str) {
        use lume_core::link::{Reason, Request};
        let fail = |why: &str| {
            log(&format!("link: automatic match {invite}: {why}: the game goes on alone"));
            lume_core::link::send(&Request::End { invite, reason: Reason::StartFailed });
        };
        let cmd = match l.action("save_state") {
            Some(lume_core::runner::ActionForm::RetroarchCmd(c)) => c.clone(),
            _ => return fail("no save state for this game"),
        };
        let Some(slots) = ov.slots.as_ref() else { return fail("no save state for this game") };
        let Some(slot) = slots.ra_slot() else { return fail("no save state for this game") };
        if ov.queue.due().is_some() || ov.save_wait.is_some() || ov.relink.is_some() {
            return fail("a state action is going on");
        }
        let (state, picture) = (slots.file(slot), slots.picture(slot));
        if let Err(e) = linkrun::keep_slot(&state, &picture) {
            return fail(&format!("the state of slot {} could not be set aside ({e})", slot + 1));
        }
        let wait = slots::SaveWait::new(slots, slot, Instant::now(), save_wait());
        let n = linkrun::reopen_notice(&ov.lang, other);
        self.notice(ov, pid, &n);
        self.ra(&cmd);
        log(&format!("link: automatic match {invite}: saving a state in slot {} to reopen as a member", slot + 1));
        ov.relink = Some(Relink { invite, link, slot, wait, state, picture });
    }

    /// The state of the reopen: saved (true: close the game now), or failed (the slot as the
    /// user left it, the match ended, the game goes on alone).
    pub(crate) fn relink_work(&self, ov: &mut Overlay, pid: libc::pid_t) -> bool {
        let (Some(r), Some(s)) = (ov.relink.as_mut(), ov.slots.as_ref()) else { return false };
        match r.wait.check(s, Instant::now()) {
            Some(true) => true,
            Some(false) => {
                let r = ov.relink.take().expect("relink");
                linkrun::restore_slot(&r.state, &r.picture);
                self.card2_check();
                log(&format!("link: automatic match {}: the state was not saved: the game goes on alone", r.invite));
                let end = lume_core::link::Request::End { invite: r.invite, reason: lume_core::link::Reason::StartFailed };
                lume_core::link::send(&end);
                if let Some(n) = ov.slots.as_ref().map(|s| s.notice_not_saved(&ov.lang, r.slot)) {
                    self.notice(ov, pid, &n);
                }
                false
            }
            None => false,
        }
    }
}
