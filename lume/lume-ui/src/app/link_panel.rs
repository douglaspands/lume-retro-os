//! Playing with another console (openspec lume-link 5.2, D3, D7, D8): the "Play with another
//! console" line of the game menu, the invitation sent and received, the errors, and the copies
//! of the save inside "Save states", as approved on the prototype of 5.1
//! (`docs/lume-launcher/prototipo/src/link.js`, `?tela=link-*`).
//!
//! The launcher only reads the state file of `lume-link` (`/run/lume/link/state`, frozen in
//! `lume_core::link`) and writes requests to its FIFO; it never talks to the other console. The
//! state comes as [`super::Ev::Link`] from a thread that sleeps on inotify (main.rs): with no
//! cable the launcher does nothing more than before, and nothing here ticks (the waiting dots
//! stand still, as the prototype's "lite" look).
//!
//! An invitation followed here ([`LinkFlow`]) ends with the game opened in the match: the save
//! copied (D7, `lume_core::savecopy`), `ready` said, then the launch file with the `link=` line of
//! `lume_core::linkmatch` and the exit 64. The console that hosts opens its game in the
//! `starting` phase (its server is not up yet: `MatchInput::to_serve`), and lume-run says
//! `serving` once the game runs; the others open theirs when the match starts
//! (`MatchInput::from_state`). An automatic match of the direct cable (5.5, `play.auto`) never
//! shows anything here.
//!
//! P-150: an invitation with a mode where only the host has the game (the GBA single-pak start)
//! offers "Join without the game" (alone when this console has no game on that core, else after
//! its games in the Pick step), with a note: the other console opens the game in its single-pak
//! mode. Confirmed, the BIOS of the mode is checked (`NoBios` without it, the invitation
//! declined), the answer goes with `no_game`, `ready` comes with no save to copy, and the core
//! opens with no content (`launch::no_game`) as a member when the match starts. lume-run leaves
//! `link-notice` when it refused such a start; the launcher shows it once when it comes back.
//! Screens of the prototype: `?tela=link-sem-jogo*` (for the user's review).
//!
//! The user's rules of 2026-12-24 and 25: an invitation accepted over a running game (lume-run
//! closes it and leaves `link-accept`) goes on here with no more questions; and the line of the
//! game menu is there with no session too: it searches the direct cable (`link-search`, as the
//! menu over a game) and invites as soon as the other console answers.

use super::{App, Cover, Overlay, SheetRow, SheetValue, TOAST};
use crate::canvas::{Align, Canvas, Color, Rect};
use crate::input::Action;
use crate::library::{GameKey, GameRef};
use crate::marked::{self, Look, Weight};
use crate::system::SystemAdapter;
use std::time::{Duration, Instant};
use lume_core::gameid::Card;
use lume_core::link::{LinkState, Offer, Phase, Reason, Request};
use lume_core::linkmatch::{MatchInput, MATCH_PORT};
use lume_core::savecopy::{Backup, CopyError, SaveSet};

/// How long the search on the cable lasts (lume-run's NO_CONSOLE_AFTER).
pub(super) const SEARCH_FOR: Duration = Duration::from_secs(25);
/// How long an accepted invitation is waited for in lume-link's state.
const ACCEPTED_FOR: Duration = Duration::from_secs(5);

/// What the link sheet shows (the steps of the prototype's `STEP`).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum LinkStep {
    /// the invitation went out: Cancel
    Waiting,
    /// an invitation came: Accept over Decline, the focus on Decline
    Invite,
    /// which game of this console plays: the games that link, then Decline
    Pick,
    /// accepted: the save is copied, the games open
    Copying,
    Refused,
    Busy,
    NoMode,
    /// the BIOS files, or the core options, that this match needs equal differ (4.4)
    OtherBios,
    OtherOptions,
    /// the card has no room for the copy of the save
    NoSpace,
    /// the copy of the save failed for another reason
    CopyFail,
    /// the consoles speak different versions of the protocol
    Old,
    /// the port is host and gives no 5 V
    Power,
    /// P-150: join without a copy of the game (the GBA single-pak start): the note of the
    /// other console's single-pak menu, "Join without the game" over Decline, the focus on Decline
    NoGame,
    /// P-150: the BIOS a console without the game needs is not on the card
    NoBios,
    /// the search on the cable, from the console that powers it: Cancel
    Search,
    /// the same from the console that does not: the other one has to search too
    SearchOther,
    /// nobody on the cable
    NotFound,
    /// an invitation accepted, and no game of this console links with it
    NoneHere,
}

impl LinkStep {
    /// The errors: the title in the warning color.
    fn warn(self) -> bool {
        matches!(self, LinkStep::Refused | LinkStep::Busy | LinkStep::NoMode | LinkStep::OtherBios | LinkStep::OtherOptions | LinkStep::NoSpace | LinkStep::CopyFail | LinkStep::Old | LinkStep::Power | LinkStep::NoBios | LinkStep::NotFound | LinkStep::NoneHere)
    }

    fn searching(self) -> bool {
        matches!(self, LinkStep::Search | LinkStep::SearchOther)
    }

    /// The steps of an invitation going on (the others are notices).
    fn live(self) -> bool {
        matches!(self, LinkStep::Waiting | LinkStep::Invite | LinkStep::Pick | LinkStep::Copying | LinkStep::NoGame | LinkStep::Search | LinkStep::SearchOther)
    }

    fn texts(self) -> (&'static str, &'static str) {
        match self {
            LinkStep::Waiting => ("link_wait_t", "link_wait_x"),
            LinkStep::Invite => ("link_inv_t", "link_inv_x"),
            LinkStep::Pick => ("link_pick_t", "link_pick_x"),
            LinkStep::Copying => ("link_copy_t", "link_copy_x"),
            LinkStep::Refused => ("link_ref_t", "link_ref_x"),
            LinkStep::Busy => ("link_busy_t", "link_busy_x"),
            LinkStep::NoMode => ("link_no_t", "link_no_x"),
            LinkStep::OtherBios => ("link_bios_t", "link_bios_x"),
            LinkStep::OtherOptions => ("link_opts_t", "link_opts_x"),
            LinkStep::NoSpace => ("link_full_t", "link_full_x"),
            LinkStep::CopyFail => ("link_copy_fail_t", "link_copy_fail_x"),
            LinkStep::Old => ("link_old_t", "link_old_x"),
            LinkStep::Power => ("link_pow_t", "link_pow_x"),
            LinkStep::NoGame => ("link_nogame_t", "link_nogame_x"),
            LinkStep::NoBios => ("link_nobios_t", "link_nobios_x"),
            LinkStep::Search => ("link_find_t", "link_find_x"),
            LinkStep::SearchOther => ("link_find_t", "link_find_other_x"),
            LinkStep::NotFound => ("link_find_no_t", "link_find_no_x"),
            LinkStep::NoneHere => ("link_none_t", "link_none_x"),
        }
    }
}

/// What A does on a line of the sheet.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Act {
    Cancel,
    Accept,
    Refuse,
    Pick(usize),
    Again,
    Close,
    /// "Join without the game" of the Pick step: its note first (P-150)
    NoGame,
    /// the answer without the game (P-150)
    JoinNoGame,
}

/// The sheet on the screen: its step, the focused line, and what its texts name.
#[derive(Debug, Clone)]
pub struct LinkSheet {
    pub step: LinkStep,
    pub focus: usize,
    /// `{c}`: the other console, as the screens name it (its model)
    pub other: String,
    /// `{g}`: the game of the invitation
    pub title: String,
    /// the game of this console (system id, gamelist path): "Invite again"
    game: Option<GameKey>,
    /// the games of the Pick step
    picks: Vec<GameRef>,
    /// the Pick step offers "Join without the game" (P-150)
    no_game: bool,
}

/// The invitation this console follows, from the request to the launch.
#[derive(Debug, Clone)]
pub struct LinkFlow {
    /// None until the state file shows the invitation this console sent
    invite: Option<u32>,
    /// this console invited
    mine: bool,
    /// the game of this console (system id, gamelist path)
    game: Option<GameKey>,
    /// the offer of an invitation received
    offer: Option<Offer>,
    other: String,
    title: String,
    /// the save copied and `ready` said
    prepared: bool,
    launched: bool,
    /// P-150: accepted without a copy of the game: the core opens with no content
    no_game: bool,
}

/// The red of the warnings, mixed with the text color as the prototype's
/// `color-mix(in srgb, #f0503f 70%, var(--fg))`: readable on the dark and the light themes.
pub fn warn_color(fg: Color) -> Color {
    let mix = |a: u8, b: u8| ((a as f32 * 0.7 + b as f32 * 0.3).round()) as u8;
    Color::rgb(mix(0xf0, fg.r), mix(0x50, fg.g), mix(0x3f, fg.b))
}

/// A piece of a sheet's text: bold (a name) or not, and kept on one line (a date).
pub(super) struct Seg {
    pub text: String,
    pub bold: bool,
    pub nowrap: bool,
}

/// What a sheet of this look shows between its text and its rows.
#[derive(Clone, Copy)]
pub(super) enum Middle<'a> {
    Nothing,
    /// the three dots of a wait
    Dots,
    /// a list of file names (the missing BIOS files, msx-core 2.4)
    Files(&'a [String]),
}

/// How well a game of this console (its name in the list, its file) is the game `title` of an
/// invitation: 0 the same name or file name, 1 the same without region, punctuation and accents
/// (`lume_core::text::same_game`); None another game. The title is the list's name when the
/// other console invites from its launcher and the file's name when it calls from the running
/// game (lume-run), so both count.
fn title_rank(name: &str, path: &str, title: &str) -> Option<u8> {
    let stem = std::path::Path::new(path).file_stem().map(|s| s.to_string_lossy()).unwrap_or_default();
    let exact = |s: &str| s.trim().to_lowercase() == title.trim().to_lowercase();
    if exact(name) || exact(&stem) {
        return Some(0);
    }
    (lume_core::text::same_game(name, title) || lume_core::text::same_game(&stem, title)).then_some(1)
}

/// `template` with `{c}`, `{g}` and `{d}` filled: the names bold, the date unbroken.
fn segments(template: &str, other: &str, game: &str, date: &str, names_bold: bool) -> Vec<Seg> {
    let mut out = Vec::new();
    let mut rest = template;
    while let Some(i) = rest.find('{') {
        let (key, val) = match rest.get(i..i + 3) {
            Some("{c}") => ("{c}", other),
            Some("{g}") => ("{g}", game),
            Some("{d}") => ("{d}", date),
            _ => {
                out.push(Seg { text: rest[..=i].to_string(), bold: false, nowrap: false });
                rest = &rest[i + 1..];
                continue;
            }
        };
        if i > 0 {
            out.push(Seg { text: rest[..i].to_string(), bold: false, nowrap: false });
        }
        out.push(Seg { text: val.to_string(), bold: names_bold && key != "{d}", nowrap: key == "{d}" });
        rest = &rest[i + 3..];
    }
    if !rest.is_empty() {
        out.push(Seg { text: rest.to_string(), bold: false, nowrap: false });
    }
    out
}

/// One run of a laid out line: its text, bold or not, and its left edge from the line's start.
type Run = (String, bool, i32);

/// The segments broken into lines no wider than `max_w` at their spaces (a word wider keeps its
/// own line), each line as runs of one style.
fn layout(c: &mut dyn Canvas, segs: &[Seg], px: f32, max_w: i32) -> Vec<Vec<Run>> {
    // words: pieces glued together (a name followed by its "?" or ".")
    let mut words: Vec<Vec<(String, bool)>> = Vec::new();
    let mut space = true;
    for s in segs {
        let parts: Vec<&str> = if s.nowrap { vec![s.text.as_str()] } else { s.text.split(' ').collect() };
        for (i, p) in parts.iter().enumerate() {
            if i > 0 {
                space = true;
            }
            if p.is_empty() {
                continue;
            }
            match words.last_mut() {
                Some(w) if !space => w.push((p.to_string(), s.bold)),
                _ => words.push(vec![(p.to_string(), s.bold)]),
            }
            space = false;
        }
    }
    let width = |c: &mut dyn Canvas, t: &str, bold: bool| if bold { c.text_width_bold(t, px) } else { c.text_width(t, px) };
    let gap = c.text_width(" ", px);
    // (text, bold, left edge, place in its word)
    let mut lines: Vec<Vec<(String, bool, i32, usize)>> = vec![Vec::new()];
    let mut x = 0;
    for w in words {
        let ww: i32 = w.iter().map(|(t, b)| width(c, t, *b)).sum();
        let line = lines.last_mut().unwrap();
        if !line.is_empty() && x + gap + ww > max_w {
            lines.push(Vec::new());
            x = 0;
        }
        let line = lines.last_mut().unwrap();
        if !line.is_empty() {
            x += gap;
        }
        for (k, (t, b)) in w.into_iter().enumerate() {
            let tw = width(c, &t, b);
            line.push((t, b, x, k));
            x += tw;
        }
    }
    // the runs: words of one style next to each other become one text
    lines
        .into_iter()
        .filter(|l| !l.is_empty())
        .map(|l| {
            let mut runs: Vec<Run> = Vec::new();
            for (t, b, x, k) in l {
                match runs.last_mut() {
                    Some(r) if r.1 == b => {
                        if k == 0 {
                            r.0.push(' ');
                        }
                        r.0.push_str(&t);
                    }
                    Some(r) => {
                        // right after the run before it as it is drawn: the widths of its words,
                        // each rounded up, would leave a wider space
                        let end = r.2 + width(c, &r.0, r.1);
                        runs.push((t, b, end + if k == 0 { gap } else { 0 }));
                    }
                    None => runs.push((t, b, x)),
                }
            }
            runs
        })
        .collect()
}

impl<S: SystemAdapter> App<S> {
    /// The step of the link sheet on the screen (None: none).
    pub fn link_step(&self) -> Option<LinkStep> {
        self.link_sheet.as_ref().map(|s| s.step)
    }

    /// The other console of the session, as the screens name it: its model, as lume-run's
    /// notices ("Linked to the GA36").
    fn link_other_of(st: &LinkState, n: Option<u8>) -> String {
        st.other_model(n)
            .or_else(|| st.other.as_ref().and_then(|o| o.console.as_ref()).map(|c| c.model.to_uppercase()))
            .unwrap_or_default()
    }

    /// The link key of `eff` when it links the system `id`: its libretro core (RetroArch plays
    /// the match), or the id of a native runner with its own link modes (13.2: the game plays
    /// over the network itself, LÖVE).
    fn linking_core(&self, id: &str, eff: &lume_core::options::Effective) -> Option<String> {
        let kind = self.runner_of(&eff.emulator).map(|r| r.kind);
        let key = self.catalog.link_key(&eff.emulator)?;
        let fits = match eff.emulator.core {
            Some(_) => kind == Some(lume_core::runner::Kind::Libretro),
            None => kind == Some(lume_core::runner::Kind::Native),
        };
        (fits && !self.catalog.link_modes(id, &key).is_empty()).then_some(key)
    }

    /// What a game opens with in a match: its own choice when that core links, else the
    /// system's (the player's core for one game is often a faster one without a match, like
    /// mame2003_plus for some boards on the GA36; it stays for the game alone, lume-link 11.10).
    /// None: neither links.
    pub(super) fn link_effective(&self, g: GameRef) -> Option<lume_core::options::Effective> {
        let id = &self.lib.systems[g.sys].id;
        let own = self.effective(g.sys, Some(g));
        if self.linking_core(id, &own).is_some() {
            return Some(own);
        }
        // the system's core, or the one that lists this romset when that core does not
        let s = &*self.system_with(g.sys, Some(g), false);
        let sys = lume_core::options::Options::resolve_layers(s, &self.arch, &self.options.system(&s.id), &Default::default());
        self.linking_core(id, &sys).map(|_| sys)
    }

    /// The core (the link key: a native runner's id for LÖVE) a game plays a match on
    /// (`link_effective`).
    fn link_core(&self, g: GameRef) -> Option<String> {
        self.link_effective(g).and_then(|e| self.catalog.link_key(&e.emulator))
    }

    /// The game has a link mode in the catalog for its core.
    fn game_links(&self, g: GameRef) -> bool {
        self.link_core(g).is_some()
    }

    /// "Play with another console" in the game menu: a game that links. With another console in
    /// the session it invites; with nobody on the cable it searches first (the user, 2026-12-25:
    /// no way to invite before a session), which takes the USB service; another version or a port
    /// without power say so.
    pub(super) fn link_row(&self, g: GameRef) -> bool {
        let shown = match &self.link {
            Some(s) => match s.phase {
                Phase::Version | Phase::NoPower => true,
                Phase::Session if s.others().next().is_some() => true,
                Phase::Search | Phase::Session => self.link_can_search(),
                _ => false,
            },
            None => self.link_can_search(),
        };
        shown && self.game_links(g)
    }

    /// usb-gadget runs: it is who answers a search.
    fn link_can_search(&self) -> bool {
        lume_core::usb::read_at(&self.usb_state_file).is_ok()
    }

    /// The value of the line: the other console.
    pub(super) fn link_row_value(&self) -> String {
        self.link.as_ref().map(|s| Self::link_other_of(s, None)).unwrap_or_default()
    }

    fn link_send(&self, r: &Request) -> bool {
        match lume_core::link::send_to(&self.link_cmd, r) {
            Ok(()) => true,
            Err(e) => {
                lume_core::log::line("lume-ui", &format!("link: request not delivered to lume-link: {e}"));
                false
            }
        }
    }

    /// The offer of a game of this console.
    fn link_offer(&self, g: GameRef) -> Option<Offer> {
        let core = self.link_core(g)?;
        let id = &self.lib.systems[g.sys].id;
        let rom = self.rom_of(g);
        let dirs = lume_core::linkfit::Dirs {
            info: self.info_dir.clone(),
            bios: self.dirs.storage.join("bios"),
            config: self.ra_cfg.parent().map(std::path::Path::to_path_buf).unwrap_or_default(),
            start: None,
        }
        .of(&self.root_of(g));
        lume_core::linkmatch::offer_of(&self.catalog, id, &core, &rom, &dirs, self.lib.name(g), |_| true)
    }

    /// The games of the Pick step on the screen, when the lists are about to change, and the same
    /// ones afterwards.
    pub(super) fn link_picked(&self) -> Vec<GameRef> {
        self.link_sheet.as_ref().map(|s| s.picks.clone()).unwrap_or_default()
    }

    pub(super) fn link_repick(&mut self, picks: Vec<GameRef>) {
        if let Some(s) = self.link_sheet.as_mut() {
            // (the last line may be "Join without the game")
            let last = (picks.len() + s.no_game as usize).saturating_sub(1);
            if picks.len() != s.picks.len() {
                s.focus = s.focus.min(last);
            }
            s.picks = picks;
        }
        // the copy of a game came or went: its card in the texts of this console's own game
        let shown = |k: &Option<GameKey>| k.as_ref().and_then(|k| self.lib.find_key(k)).map(|g| self.lib.shown_name(g));
        let sheet = self.link_sheet.as_ref().and_then(|s| shown(&s.game));
        let flow = self.link_flow.as_ref().filter(|f| f.mine).and_then(|f| shown(&f.game));
        if let (Some(s), Some(t)) = (self.link_sheet.as_mut(), sheet) {
            s.title = t;
        }
        if let (Some(f), Some(t)) = (self.link_flow.as_mut(), flow) {
            f.title = t;
        }
        // an invitation still to be answered: the game it would open may be another now
        let offer = self.link_flow.as_ref().filter(|f| !f.mine && self.link_sheet.as_ref().is_some_and(|s| s.step == LinkStep::Invite)).and_then(|f| f.offer.clone());
        if let Some(t) = offer.map(|o| self.invite_title(&o)) {
            if let Some(s) = self.link_sheet.as_mut() {
                s.title = t;
            }
        }
    }

    /// The game an invitation names: the other console's name of it, or this console's with its
    /// card when the game that "Accept" opens is on both (second-card 3.2).
    fn invite_title(&self, offer: &Offer) -> String {
        let picks = self.link_picks(offer);
        match self.link_same(offer, &picks) {
            Some(g) if self.lib.mark(g).is_some() => self.lib.shown_name(g),
            _ => offer.title.clone(),
        }
    }

    fn sheet(&mut self, step: LinkStep, other: String, title: String, game: Option<GameKey>) {
        let focus = match step {
            LinkStep::Invite | LinkStep::Refused | LinkStep::NoGame => 1,
            _ => 0,
        };
        self.link_sheet = Some(LinkSheet { step, focus, other, title, game, picks: Vec::new(), no_game: false });
    }

    /// P-150: the answer of this console, without a copy of the game, to the invitation of
    /// `offer` (None: no mode of it takes a console without the game).
    fn link_no_game_offer(&self, offer: &Offer) -> Option<Offer> {
        lume_core::linkmatch::no_game_offer(&self.catalog, offer, &self.info_dir)
    }

    /// The BIOS files a console without the game needs for `offer` that the card lacks.
    fn link_missing_bios(&self, offer: &Offer) -> Vec<String> {
        let dir = self.dirs.storage.join("bios");
        let mut v: Vec<String> = lume_core::linkmatch::no_game_modes(&self.catalog, offer).iter().flat_map(|m| m.missing_bios(&dir)).collect();
        v.sort();
        v.dedup();
        v
    }

    /// lume-run did not open a game it was asked to (its notice file, P-150): the sheet of why,
    /// once, when the launcher comes back.
    pub(super) fn link_notice(&mut self) {
        if let Some(invite) = lume_core::signals::take_accept(&self.runtime) {
            lume_core::log::line("lume-ui", &format!("link: invitation {invite} was accepted over a game: it goes on here"));
            self.link_accepted = Some((invite, Instant::now() + ACCEPTED_FOR));
            self.link_held = true;
        }
        use lume_core::signals;
        let Some(word) = signals::take_notice(&self.runtime) else { return };
        match word.trim() {
            "no_bios" => {
                lume_core::log::line("lume-ui", "link: the game-less start did not open: the GBA BIOS is missing");
                self.sheet(LinkStep::NoBios, String::new(), String::new(), None);
            }
            // second-card: a game of card 2 closed; the card may still turn out to fail (on_slot2)
            w @ (signals::NOTICE_CARD2_CLOSED | signals::NOTICE_CARD2_NOT_SAVED) => {
                self.card2_after_game = Some(Instant::now() + super::slot2::AFTER_GAME);
                if w == signals::NOTICE_CARD2_NOT_SAVED {
                    self.notice(self.tr("s2_lostSave"), super::WARN_TOAST);
                }
            }
            // second-card: a game of card 2 closed or not opened. Longer than a plain toast: it
            // counts from before the first frame
            w @ (signals::NOTICE_CARD2_OUT | signals::NOTICE_CARD2_PORT | signals::NOTICE_CARD2_NOT_READY) => {
                let key = match w {
                    signals::NOTICE_CARD2_OUT => {
                        // the first state says if the card left or stopped reading (on_slot2)
                        self.card2_closed_game = true;
                        "s2_outGame"
                    }
                    signals::NOTICE_CARD2_PORT => "s2_port",
                    _ => "s2_notReady",
                };
                self.notice(self.tr(key), super::WARN_TOAST);
            }
            other => lume_core::log::line("lume-ui", &format!("the game was not opened: {}", other.escape_default())),
        }
    }

    /// A on "Play with another console": the invitation, or the sheet that says why not.
    pub(super) fn link_invite(&mut self, g: GameRef) {
        // on this console's screens only: the offer has the name alone
        let title = self.lib.shown_name(g);
        let game = Some(self.lib.key(g));
        let nobody = |s: &LinkState| s.phase == Phase::Search || (s.phase == Phase::Session && s.others().next().is_none());
        let Some(st) = self.link.clone().filter(|s| !nobody(s)) else { return self.link_search_start(g) };
        match st.phase {
            Phase::Version => {
                let who = self.link_outdated(&st);
                self.sheet(LinkStep::Old, who, title, game);
            }
            Phase::NoPower => self.sheet(LinkStep::Power, String::new(), title, game),
            Phase::Session => {
                let other = Self::link_other_of(&st, None);
                let Some(offer) = self.link_offer(g) else {
                    lume_core::log::line("lume-ui", "link: no offer for this game (no link mode, or out of the format)");
                    return self.sheet(LinkStep::NoMode, other, title, game);
                };
                if !self.link_send(&Request::Invite { offer, port: None }) {
                    // lume-link did not take it: as an invitation nobody answered
                    return self.sheet(LinkStep::Refused, other, title, game);
                }
                lume_core::log::line("lume-ui", "link: invitation sent");
                self.link_flow = Some(LinkFlow { invite: None, mine: true, game: game.clone(), offer: None, other: other.clone(), title: title.clone(), prepared: false, launched: false, no_game: false });
                self.sheet(LinkStep::Waiting, other, title, game);
            }
            _ => {}
        }
    }

    /// The search on the cable: the flag for usb-gadget, which turns the host role on (R36S) or
    /// starts the member's search again (GA36); the sheet waits for the other console.
    fn link_search_start(&mut self, g: GameRef) {
        let (key, title) = (self.lib.key(g), self.lib.shown_name(g));
        if let Err(e) = lume_core::signals::ask_search(&self.runtime, std::process::id() as i32) {
            lume_core::log::line("lume-ui", &format!("link: search: the flag for usb-gadget was not written: {e}"));
            return self.sheet(LinkStep::NotFound, String::new(), title, Some(key));
        }
        let power = lume_core::usb::powers_cable(&self.usb_role_class);
        lume_core::log::line("lume-ui", &format!("link: search on the direct cable asked from the game menu ({})", if power { "this console powers the cable" } else { "the other console powers the cable" }));
        self.link_search = Some((key.clone(), Instant::now() + self.link_search_for));
        self.sheet(if power { LinkStep::Search } else { LinkStep::SearchOther }, String::new(), title, Some(key));
    }

    /// The search ends (found, cancelled, given up): its game, None when none went on.
    fn link_search_end(&mut self) -> Option<GameKey> {
        let (game, _) = self.link_search.take()?;
        lume_core::signals::end_search(&self.runtime);
        if self.link_step().is_some_and(|s| s.searching()) {
            self.link_sheet = None;
        }
        Some(game)
    }

    /// When the main loop has to look again: the end of the search, or of the wait for the
    /// invitation accepted over a game.
    pub(super) fn link_deadline(&self) -> Option<Instant> {
        [self.link_search.as_ref().map(|s| s.1), self.link_accepted.map(|a| a.1)].into_iter().flatten().min()
    }

    /// One of those ends came. True when the screen changes.
    pub(super) fn link_expire(&mut self, now: Instant) -> bool {
        if self.link_accepted.is_some_and(|(_, t)| now >= t) {
            lume_core::log::line("lume-ui", "link: the invitation accepted over the game is gone");
            self.link_accepted = None;
            self.link_release();
        }
        if !self.link_search.as_ref().is_some_and(|(_, t)| now >= *t) {
            return false;
        }
        let title = self.link_sheet.as_ref().map(|s| s.title.clone()).unwrap_or_default();
        let game = self.link_search_end();
        lume_core::log::line("lume-ui", "link: search: no console on the cable");
        self.sheet(LinkStep::NotFound, String::new(), title, game);
        true
    }

    /// The accepted invitation does not go on: the probe flag lume-run holds for it goes, and
    /// with it the link of a cable nobody plays on.
    fn link_release(&mut self) {
        if self.link_held && self.link_flow.is_none() && self.link_accepted.is_none() && self.exit.is_none() {
            self.link_held = false;
            lume_core::signals::clear_auto(&self.runtime);
        }
    }

    /// A new state of `lume-link` (None: it does not run). True when the screen changes.
    pub(super) fn link_update(&mut self, st: Option<LinkState>) -> bool {
        let before = (self.link.clone(), self.link_step());
        self.link = st;
        if self.exit.is_none() {
            self.link_follow();
            self.link_accepted = None;
            self.link_release();
        }
        // the game menu line comes or goes with the session
        before != (self.link.clone(), self.link_step()) || self.link_sheet.is_some()
    }

    /// The console to update when the two speak different versions: the other one when it is
    /// older, else this one (its model from the power state).
    fn link_outdated(&self, st: &LinkState) -> String {
        let older = st.other.as_ref().is_some_and(|o| o.is_older());
        let this = lume_core::powerstate::PowerState::read(&self.power_state).map(|p| p.console.to_uppercase());
        if older { Self::link_other_of(st, None) } else { this.unwrap_or_else(|| Self::link_other_of(st, None)) }
    }

    /// The guidance of a cable that cannot link (lume-link 3.3): the other console of another
    /// version of the protocol (`version`), or this console the host of the cable with no 5 V
    /// (`no_power`, a GA36 with the OTG adapter and no powered hub). Shown on its own, once per
    /// lume-link and phase, over any screen but an invitation going on; logged in events.log.
    fn link_guide(&mut self, st: &LinkState) {
        let key = (st.pid, st.phase);
        if self.link_guided == Some(key) || self.link_sheet.as_ref().is_some_and(|s| s.step.live()) {
            return;
        }
        self.link_guided = Some(key);
        let (step, who) = match st.phase {
            Phase::Version => (LinkStep::Old, self.link_outdated(st)),
            _ => (LinkStep::Power, String::new()),
        };
        let detail = match step {
            LinkStep::Old => {
                let v = st.other.as_ref().map_or_else(|| "unknown".to_string(), |o| o.v.to_string());
                let older = st.other.as_ref().is_some_and(|o| o.is_older());
                format!("guidance: the other console speaks protocol {v}, this one {}: {} needs an update", lume_core::link::VERSION, if older { "the other console" } else { "this console" })
            }
            _ => "guidance: this console is the host of the cable and gives it no power (no_power)".to_string(),
        };
        lume_core::log::line("lume-ui", &format!("link: {detail}"));
        lume_core::events::append("link", false, &detail);
        self.sheet(step, who, String::new(), None);
        self.system = None;
        self.hold_hint = None;
        self.wake();
    }

    fn link_follow(&mut self) {
        let Some(st) = self.link.clone() else { return self.link_gone() };
        if self.link_search.is_some() {
            match st.phase {
                // found (or a cable that cannot link): what the line does with it, at once
                Phase::Session | Phase::Version | Phase::NoPower if st.phase != Phase::Session || st.others().next().is_some() => {
                    let game = self.link_search_end();
                    if let Some(g) = game.and_then(|k| self.lib.find_key(&k)) {
                        lume_core::log::line("lume-ui", "link: search: another console answered");
                        self.link_guided = Some((st.pid, st.phase));
                        self.link_invite(g);
                        self.wake();
                    }
                    return;
                }
                Phase::Search | Phase::Session => return,
                // the other console was faster
                _ => {
                    self.link_search_end();
                }
            }
        }
        if matches!(st.phase, Phase::Version | Phase::NoPower) {
            self.link_gone();
            return self.link_guide(&st);
        }
        if !matches!(st.phase, Phase::Session | Phase::Invite | Phase::Starting | Phase::Match | Phase::Lost) {
            return self.link_gone();
        }
        // an automatic match of the direct cable (5.5): lume-run's, never a screen
        if st.play.as_ref().is_some_and(|p| p.auto) {
            return;
        }
        match (st.phase, st.play.clone()) {
            (Phase::Invite, Some(p)) if p.from == st.me => {
                if let Some(f) = self.link_flow.as_mut().filter(|f| f.mine && f.invite.is_none()) {
                    f.invite = Some(p.invite);
                }
            }
            (Phase::Invite, Some(p)) => {
                // both invited at once and the other came first: its invitation is the one
                if self.link_flow.as_ref().is_some_and(|f| f.mine && f.invite.is_none()) {
                    lume_core::log::line("lume-ui", "link: the other console invited first");
                    self.link_flow = None;
                }
                // an invitation of another console, shown once, over whatever is open
                if self.link_answered == Some(p.invite) || self.link_flow.is_some() {
                    return;
                }
                self.link_answered = Some(p.invite);
                let other = Self::link_other_of(&st, Some(p.from));
                lume_core::log::line("lume-ui", &format!("link: invitation {} from member {}", p.invite, p.from));
                self.link_flow = Some(LinkFlow { invite: Some(p.invite), mine: false, game: None, offer: Some(p.offer.clone()), other: other.clone(), title: p.offer.title.clone(), prepared: false, launched: false, no_game: false });
                let title = self.invite_title(&p.offer);
                self.sheet(LinkStep::Invite, other, title, None);
                self.system = None;
                self.hold_hint = None;
                // a dimmed screen lights up for it
                self.wake();
                // accepted over the game that just closed: no second question
                if self.link_accepted.is_some_and(|(i, _)| i == p.invite) {
                    if let Some(s) = self.link_sheet.take() {
                        self.link_accept(s);
                    }
                }
            }
            (Phase::Starting | Phase::Match, Some(p)) => {
                let ours = |f: &LinkFlow| f.invite == Some(p.invite) || (f.mine && f.invite.is_none() && p.from == st.me);
                if !self.link_flow.as_ref().is_some_and(ours) {
                    return;
                }
                if let Some(f) = self.link_flow.as_mut() {
                    f.invite = Some(p.invite);
                }
                if !self.link_flow.as_ref().is_some_and(|f| f.prepared) && !self.link_prepare(p.invite) {
                    return;
                }
                self.link_open(&st);
            }
            (Phase::Session, None) => {
                // an invitation (or a match) ended; one this console sent and never saw shown
                // ends at the first state after it that says why
                let waiting_unseen = self.link_flow.as_ref().is_some_and(|f| f.mine && f.invite.is_none());
                if waiting_unseen && st.reason.is_none() {
                    return;
                }
                if let Some(f) = self.link_flow.take() {
                    self.link_ended(f, st.reason);
                }
            }
            _ => {}
        }
    }

    /// The session is gone (the cable, or `lume-link`): an invitation on the screen goes, with
    /// the notice of the other console gone.
    fn link_gone(&mut self) {
        let Some(f) = self.link_flow.take() else { return };
        if f.launched {
            return;
        }
        if self.link_sheet.as_ref().is_some_and(|s| s.step.live()) {
            self.link_sheet = None;
        }
        self.toast = Some((self.tr("link_lost").replace("{c}", &f.other), std::time::Instant::now() + TOAST));
        lume_core::log::line("lume-ui", "link: the other console went away during the invitation");
    }

    /// How an invitation this console followed ended, on its sheet.
    fn link_ended(&mut self, f: LinkFlow, reason: Option<Reason>) {
        if !self.link_sheet.as_ref().is_some_and(|s| s.step.live()) {
            return;
        }
        lume_core::log::line("lume-ui", &format!("link: invitation {} ended: {reason:?}", f.invite.unwrap_or(0)));
        if reason == Some(Reason::LinkLost) {
            self.link_sheet = None;
            self.toast = Some((self.tr("link_lost").replace("{c}", &f.other), std::time::Instant::now() + TOAST));
            return;
        }
        let step = match (f.mine, reason) {
            (_, Some(Reason::NoMode | Reason::CoreVersion)) => Some(LinkStep::NoMode),
            (_, Some(Reason::Bios)) => Some(LinkStep::OtherBios),
            (_, Some(Reason::Options)) => Some(LinkStep::OtherOptions),
            (true, Some(Reason::Busy | Reason::Full)) => Some(LinkStep::Busy),
            (true, Some(Reason::Cancelled)) => None,
            (true, _) => Some(LinkStep::Refused),
            // who invited gave up, or nobody started: the sheet goes
            (false, _) => None,
        };
        // the invited console names its own game: the other has none that links with it
        let title = if f.mine { f.title } else { f.game.as_ref().and_then(|k| self.lib.find_key(k)).map(|g| self.lib.shown_name(g)).unwrap_or(f.title) };
        match step {
            Some(step) => self.sheet(step, f.other, title, f.game.filter(|_| f.mine)),
            None => self.link_sheet = None,
        }
    }

    /// The save of this console's game copied (D7), then `ready`. A copy that fails ends the
    /// start for everyone and says why.
    fn link_prepare(&mut self, invite: u32) -> bool {
        let Some(f) = self.link_flow.clone() else { return false };
        if f.no_game {
            // no game here, no save to copy (P-150): ready at once
            lume_core::log::line("lume-ui", &format!("link: invitation {invite}: no copy of the game here, nothing to copy"));
            self.link_send(&Request::Ready { invite });
            if let Some(f) = self.link_flow.as_mut() {
                f.prepared = true;
            }
            return true;
        }
        let g = f.game.as_ref().and_then(|k| self.lib.find_key(k));
        let Some(g) = g else {
            lume_core::log::line("lume-ui", &format!("link: invitation {invite}: the game is not in the lists any more"));
            self.link_send(&Request::End { invite, reason: Reason::StartFailed });
            self.link_flow = None;
            self.link_sheet = None;
            return false;
        };
        match self.save_set(g).backup(&lume_core::savecopy::stamp_now()) {
            Ok(b) => {
                lume_core::log::line("lume-ui", &format!("link: invitation {invite}: save copied ({})", if matches!(b, Backup::NoSave) { "no save yet" } else { "copy made" }));
                self.link_send(&Request::Ready { invite });
                if let Some(f) = self.link_flow.as_mut() {
                    f.prepared = true;
                }
                if let Some(s) = self.link_sheet.as_mut().filter(|s| s.step.live()) {
                    s.step = LinkStep::Copying;
                    s.focus = 0;
                }
                true
            }
            Err(e) => {
                lume_core::log::line("lume-ui", &format!("link: invitation {invite}: the save was not copied ({e}): no match"));
                self.link_send(&Request::End { invite, reason: Reason::SaveCopy });
                self.link_flow = None;
                let step = if e == CopyError::NoSpace { LinkStep::NoSpace } else { LinkStep::CopyFail };
                self.sheet(step, f.other, f.title, None);
                false
            }
        }
    }

    /// The game of this console opens in the match: as its server before the start, or when
    /// the match starts.
    fn link_open(&mut self, st: &LinkState) {
        let Some(f) = self.link_flow.clone().filter(|f| f.prepared && !f.launched) else { return };
        if f.no_game {
            // P-150: the core of the invitation with no content, a member of the match
            let Some(o) = f.offer.clone() else { return };
            let Some(m) = MatchInput::from_state(st, &o.system, &o.core, "") else { return };
            lume_core::log::line("lume-ui", &format!("link: invitation {}: the core opens with no content as the {} of a {} match", f.invite.unwrap_or(0), m.role.as_str(), m.mode));
            if let Some(f) = self.link_flow.as_mut() {
                f.launched = true;
            }
            if !self.launch_no_game(&o.system, &o.core, m.launch_value()) {
                if let Some(invite) = f.invite {
                    self.link_send(&Request::End { invite, reason: Reason::StartFailed });
                }
                self.link_flow = None;
                self.sheet(LinkStep::Refused, f.other, f.title, None);
            }
            return;
        }
        let Some(g) = f.game.as_ref().and_then(|k| self.lib.find_key(k)) else { return };
        let Some(core) = self.link_core(g) else { return };
        let (_, id, path) = self.lib.key(g);
        let m = MatchInput::to_serve(st, &id, &core, &path, MATCH_PORT).or_else(|| MatchInput::from_state(st, &id, &core, &path));
        let Some(m) = m else { return };
        lume_core::log::line("lume-ui", &format!("link: invitation {}: the game opens as the {} of a {} match", f.invite.unwrap_or(0), m.role.as_str(), m.mode));
        if let Some(f) = self.link_flow.as_mut() {
            f.launched = true;
        }
        if !self.launch_linked(g, m.launch_value()) {
            if let Some(invite) = f.invite {
                self.link_send(&Request::End { invite, reason: Reason::StartFailed });
            }
            self.link_flow = None;
            self.sheet(LinkStep::Refused, f.other, f.title, f.game.filter(|_| f.mine));
        }
    }

    /// The candidates of an invitation received: the games of this console on the core of the
    /// offer whose systems share one of its modes; the names closest to the invitation's first.
    fn link_picks(&self, offer: &Offer) -> Vec<GameRef> {
        let mut out = Vec::new();
        for sys in 0..self.lib.systems.len() {
            let s = self.system_of(sys);
            let modes = self.catalog.link_modes(&s.id, &offer.core);
            if !modes.iter().any(|m| offer.modes.iter().any(|o| o.id == m.id)) {
                continue;
            }
            let console = self.options.system(&s.id);
            // the choices of each game, from its card (read once per card)
            let all = self.lib.games_of(sys);
            let (one, two) = (self.own_options(Card::One, &s.id), self.own_options(Card::Two, &s.id));
            let system_core = {
                let eff = lume_core::options::Options::resolve_layers(s, &self.arch, &console, &Default::default());
                self.linking_core(&s.id, &eff)
            };
            for g in all {
                let games = if self.lib.card(g) == Card::One { &one } else { &two };
                let layer = games.get(self.lib.path(g)).cloned().unwrap_or_default();
                // (the core of a chip has no match, and asking would read every game of the list)
                let own = self.system_with(sys, Some(g), s.chip_cores.is_empty());
                let eff = lume_core::options::Options::resolve_layers(&own, &self.arch, &console, &layer);
                // the game's own core when it links, else the system's (link_effective)
                let core = self.linking_core(&s.id, &eff).or_else(|| match own {
                    std::borrow::Cow::Borrowed(_) => system_core.clone(),
                    std::borrow::Cow::Owned(_) => {
                        let o = self.system_with(sys, Some(g), false);
                        let eff = lume_core::options::Options::resolve_layers(&o, &self.arch, &console, &Default::default());
                        self.linking_core(&s.id, &eff)
                    }
                });
                if core.as_deref() == Some(offer.core.as_str()) {
                    out.push(g);
                }
            }
        }
        // (a copy on card 2 goes by its card 1 copy, whatever its name: right after it)
        out.sort_by_cached_key(|g| std::cmp::Reverse(lume_core::text::shared_words(self.lib.name(self.lib.first_copy(*g)), &offer.title)));
        out
    }

    /// The game of the invitation among `picks`, taken without a list (the user's rule of
    /// 2026-12-23): the best `title_rank`, on the same system before another of the same core.
    /// Several as good (two regions of one game): the one with the header code of the
    /// invitation, else the first.
    fn link_same(&self, offer: &Offer, picks: &[GameRef]) -> Option<GameRef> {
        let ranked: Vec<((u8, bool), GameRef)> = picks
            .iter()
            .filter_map(|g| title_rank(self.lib.name(*g), self.lib.path(*g), &offer.title).map(|r| ((r, self.lib.systems[g.sys].id != offer.system), *g)))
            .collect();
        let best = ranked.iter().map(|(r, _)| *r).min()?;
        let same: Vec<GameRef> = ranked.into_iter().filter(|(r, _)| *r == best).map(|(_, g)| g).collect();
        let code = |g: &GameRef| offer.game != "unknown" && self.link_offer(*g).is_some_and(|o| o.game == offer.game);
        let best = (same.len() > 1).then(|| same.iter().copied().find(code)).flatten().or_else(|| same.first().copied())?;
        // of a game on both cards, the copy of card 1 (second-card 3.2), unless only the other
        // one has the invitation's code
        let one = self.lib.first_copy(best);
        Some(if one != best && picks.contains(&one) && (code(&one) || !code(&best)) { one } else { best })
    }

    /// The invitation accepted with the game `g` of this console: picked in the list, or the one
    /// of the same name taken without it. The sheet goes on to the save copy.
    fn link_take(&mut self, mut s: LinkSheet, g: GameRef) {
        let invite = self.link_flow.as_ref().and_then(|f| f.invite);
        match (invite, self.link_offer(g)) {
            (Some(invite), Some(offer)) => {
                self.link_send(&Request::Accept { invite, offer });
                lume_core::log::line("lume-ui", &format!("link: invitation {invite} accepted"));
                let key = self.lib.key(g);
                if let Some(f) = self.link_flow.as_mut() {
                    f.game = Some(key);
                }
                s.step = LinkStep::Copying;
                s.focus = 0;
                s.picks.clear();
                self.link_sheet = Some(s);
                // a start already in the state (the answer came fast)
                self.link_follow();
            }
            (Some(invite), None) => {
                self.link_send(&Request::Refuse { invite });
                self.link_flow = None;
            }
            (None, _) => {}
        }
    }

    /// The lines of the sheet and what A does on each.
    fn link_lines(&self, s: &LinkSheet) -> Vec<(String, Act)> {
        match s.step {
            LinkStep::Waiting | LinkStep::Copying | LinkStep::Search | LinkStep::SearchOther => vec![(self.tr("cancel"), Act::Cancel)],
            LinkStep::Invite => vec![(self.tr("link_accept"), Act::Accept), (self.tr("link_refuse"), Act::Refuse)],
            LinkStep::Pick => {
                let mut v: Vec<(String, Act)> = s.picks.iter().enumerate().map(|(i, g)| (self.lib.name(*g).to_string(), Act::Pick(i))).collect();
                if s.no_game {
                    v.push((self.tr("link_nogame"), Act::NoGame));
                }
                v.push((self.tr("link_refuse"), Act::Refuse));
                v
            }
            LinkStep::NoGame => vec![(self.tr("link_nogame"), Act::JoinNoGame), (self.tr("link_refuse"), Act::Refuse)],
            LinkStep::Refused => vec![(self.tr("link_again"), Act::Again), (self.tr("hint_back"), Act::Close)],
            _ => vec![(self.tr("hint_back"), Act::Close)],
        }
    }

    /// A button with the link sheet open: ▲▼ move (wrapping), A does the line's action, B is the
    /// negative (Cancel, Decline) or closes a notice. In the list of games ▲ on the first goes
    /// to the last game (Decline is one below it), and a held button stops at the ends.
    pub(super) fn link_input(&mut self, a: Action, repeat: bool) {
        let Some(mut s) = self.link_sheet.take() else { return };
        let lines = self.link_lines(&s);
        let n = lines.len().max(1);
        let act = match a {
            Action::Up if s.step == LinkStep::Pick && s.focus == 0 => {
                if !repeat {
                    s.focus = s.picks.len().saturating_sub(1);
                }
                None
            }
            Action::Down if s.step == LinkStep::Pick && repeat && s.focus + 1 == n => None,
            Action::Up => {
                s.focus = (s.focus + n - 1) % n;
                None
            }
            Action::Down => {
                s.focus = (s.focus + 1) % n;
                None
            }
            Action::B => Some(match s.step {
                LinkStep::Waiting | LinkStep::Copying | LinkStep::Search | LinkStep::SearchOther => Act::Cancel,
                LinkStep::Invite | LinkStep::Pick | LinkStep::NoGame => Act::Refuse,
                _ => Act::Close,
            }),
            Action::A => lines.get(s.focus).map(|l| l.1),
            _ => None,
        };
        let Some(act) = act else {
            self.link_sheet = Some(s);
            return;
        };
        self.link_act(s, act);
        self.link_release();
    }

    /// Accept: the game of the same name at once, else the list of the games that link, the
    /// single-pak note, or the word that nothing here links.
    fn link_accept(&mut self, mut s: LinkSheet) {
        let offer = self.link_flow.as_ref().and_then(|f| f.offer.clone());
        let picks = offer.as_ref().map(|o| self.link_picks(o)).unwrap_or_default();
        // P-150: a mode of the invitation takes a console without the game
        let no_game = offer.as_ref().is_some_and(|o| self.link_no_game_offer(o).is_some());
        if picks.is_empty() && no_game {
            s.step = LinkStep::NoGame;
            s.focus = 1;
            self.link_sheet = Some(s);
        } else if picks.is_empty() {
            // no game here links with it: as a refusal, and this console says why
            lume_core::log::line("lume-ui", "link: no game of this console links with the invitation: refused");
            if let Some(invite) = self.link_flow.take().and_then(|f| f.invite) {
                self.link_send(&Request::Refuse { invite });
            }
            self.sheet(LinkStep::NoneHere, s.other, s.title, None);
        } else if let Some(g) = offer.as_ref().and_then(|o| self.link_same(o, &picks)) {
            // a game of the same name: it is the one, no list to pick from (the user's rule of
            // 2026-12-23)
            lume_core::log::line("lume-ui", "link: a game of the same name: taken without a list");
            self.link_take(s, g);
        } else {
            s.step = LinkStep::Pick;
            s.focus = 0;
            s.picks = picks;
            s.no_game = no_game;
            self.link_sheet = Some(s);
        }
    }

    fn link_act(&mut self, mut s: LinkSheet, act: Act) {
        match act {
            Act::Close => {}
            Act::Cancel => self.link_cancel(),
            Act::Refuse => {
                if let Some(invite) = self.link_flow.take().and_then(|f| f.invite) {
                    self.link_send(&Request::Refuse { invite });
                    lume_core::log::line("lume-ui", &format!("link: invitation {invite} refused here"));
                }
            }
            Act::Accept => self.link_accept(s),
            Act::NoGame => {
                s.step = LinkStep::NoGame;
                s.focus = 1;
                s.picks.clear();
                self.link_sheet = Some(s);
            }
            Act::JoinNoGame => self.link_join_no_game(s),
            Act::Pick(i) => {
                let g = s.picks[i];
                self.link_take(s, g);
            }
            Act::Again => {
                let g = s.game.as_ref().and_then(|k| self.lib.find_key(k));
                if let Some(g) = g {
                    self.link_invite(g);
                }
            }
        }
    }

    /// "Join without the game" confirmed (P-150): the BIOS checked, then the answer without the
    /// game; the core opens with no content when the match starts. Without the BIOS the
    /// invitation is declined and the sheet says what is missing.
    fn link_join_no_game(&mut self, mut s: LinkSheet) {
        let Some(f) = self.link_flow.clone() else { return };
        let (Some(invite), Some(offer)) = (f.invite, f.offer.clone()) else { return };
        let missing = self.link_missing_bios(&offer);
        if !missing.is_empty() {
            lume_core::log::line("lume-ui", &format!("link: invitation {invite}: no {} in the BIOS folder: declined", missing.join(", ")));
            self.link_send(&Request::Refuse { invite });
            self.link_flow = None;
            self.sheet(LinkStep::NoBios, f.other, f.title, None);
            return;
        }
        let Some(answer) = self.link_no_game_offer(&offer) else {
            self.link_send(&Request::Refuse { invite });
            self.link_flow = None;
            return;
        };
        self.link_send(&Request::Accept { invite, offer: answer });
        lume_core::log::line("lume-ui", &format!("link: invitation {invite} accepted without the game"));
        if let Some(f) = self.link_flow.as_mut() {
            f.no_game = true;
            f.game = None;
        }
        s.step = LinkStep::Copying;
        s.focus = 0;
        self.link_sheet = Some(s);
        self.link_follow();
    }

    /// Cancel on the sheet: the invitation this console sent, or the start it accepted.
    fn link_cancel(&mut self) {
        if self.link_search_end().is_some() {
            lume_core::log::line("lume-ui", "link: search cancelled here");
            return;
        }
        let Some(f) = self.link_flow.take() else { return };
        let invite = f.invite.or_else(|| self.link.as_ref().and_then(|s| s.play.as_ref()).filter(|p| f.mine && p.from == self.link.as_ref().map_or(0, |s| s.me)).map(|p| p.invite));
        let Some(invite) = invite else { return };
        let started = self.link.as_ref().is_some_and(|s| matches!(s.phase, Phase::Starting | Phase::Match));
        let r = if f.mine && !started { Request::Cancel { invite } } else { Request::End { invite, reason: Reason::Cancelled } };
        self.link_send(&r);
        lume_core::log::line("lume-ui", &format!("link: invitation {invite} cancelled here"));
    }

    /// An invitation on its way or the start of a match: the idle launcher does not suspend
    /// (D8; lume-run takes over once the game opens).
    pub(super) fn link_holds_sleep(&self) -> bool {
        self.link_sheet.as_ref().is_some_and(|s| s.step.live()) || self.link.as_ref().is_some_and(|s| matches!(s.phase, Phase::Invite | Phase::Starting))
    }

    // ---- the copies of the save, inside "Save states" ----

    /// The save of a game, on its card (the copies are next to it).
    pub(super) fn save_set(&self, g: GameRef) -> SaveSet {
        SaveSet::of_rom(&self.root_of(g).saves(), &self.rom_of(g))
    }

    /// A button in the list of copies (Some: the overlay to keep). ▲▼ move; A asks to go back to
    /// the copy (the affirmative on top, No focused); B goes back to the save states.
    pub(super) fn copies_input(&mut self, game: GameRef, mut focus: usize, ask: Option<usize>, a: Action) -> Option<Overlay> {
        let copies = self.save_set(game).list();
        if let Some(choice) = ask {
            return match a {
                Action::Up => Some(Overlay::Copies { game, focus, ask: Some(0) }),
                Action::Down => Some(Overlay::Copies { game, focus, ask: Some(1) }),
                Action::B => Some(Overlay::Copies { game, focus, ask: None }),
                Action::A if choice == 0 => {
                    let copy = copies.get(focus)?;
                    match self.save_set(game).restore(copy, &lume_core::savecopy::stamp_now()) {
                        Ok(()) => {
                            lume_core::log::line("lume-ui", &format!("link: save copy {} put back", copy.n));
                            self.toast_key("link_rst_done");
                        }
                        Err(e) => {
                            lume_core::log::line("lume-ui", &format!("link: save copy {} not put back: {e}", copy.n));
                            self.toast_key("link_copy_fail_t");
                        }
                    }
                    None
                }
                Action::A => Some(Overlay::Copies { game, focus, ask: None }),
                _ => Some(Overlay::Copies { game, focus, ask }),
            };
        }
        let n = copies.len();
        match a {
            Action::B => {
                let rows = self.slot_rows(game);
                let mut list = crate::slots::SlotList::new(game, rows);
                list.focus = list.rows.len().saturating_sub(1);
                return Some(Overlay::Slots(list));
            }
            _ if n == 0 => return None,
            Action::Up => focus = (focus + n - 1) % n,
            Action::Down => focus = (focus + 1) % n,
            Action::A => return Some(Overlay::Copies { game, focus, ask: Some(1) }),
            _ => {}
        }
        Some(Overlay::Copies { game, focus: focus.min(n - 1), ask: None })
    }

    /// The list of copies (the prototype's `copies`: the game's cover, "Copies of the save",
    /// one line per copy, its date and its time), or over it the question of going back to one
    /// (`restore`, the link sheet's look).
    pub(super) fn draw_copies(&mut self, c: &mut dyn Canvas, game: GameRef, focus: usize, ask: Option<usize>, w: i32, h: i32) {
        let copies = self.save_set(game).list();
        let rows: Vec<SheetRow> = copies.iter().map(|k| SheetRow { label: k.date(), value: SheetValue::Text(k.time()), enabled: true, cycle: false }).collect();
        let (title, sub) = (self.tr("link_copies"), self.tr("link_copies_x"));
        self.draw_sheet(c, w, h, Cover::Game(game), &title, &sub, &rows, focus);
        if let (Some(choice), Some(k)) = (ask, copies.get(focus)) {
            let name = self.lib.shown_name(game);
            let date = format!("{} {}", k.date(), k.time());
            let lines = [self.tr("link_rst_yes"), self.tr("no")];
            let title = self.tr("link_rst_t");
            let text = self.tr("link_rst_x");
            self.draw_link_body(c, w, h, &title, &segments(&text, "", &name, &date, true), false, Middle::Nothing, &lines, &[], choice);
        }
    }

    /// The link sheet over everything but the system menu.
    pub(super) fn draw_link(&mut self, c: &mut dyn Canvas, w: i32, h: i32) {
        let Some(s) = self.link_sheet.clone() else { return };
        let (tk, mut xk) = s.step.texts();
        // without the game there is no save to copy: the note of the single-pak menu (P-150)
        if s.step == LinkStep::Copying && self.link_flow.as_ref().is_some_and(|f| f.no_game) {
            xk = "link_nogame_x";
        }
        let (title_t, text_t) = (self.tr(tk), self.tr(xk));
        let title: String = segments(&title_t, &s.other, &s.title, "", false).into_iter().map(|g| g.text).collect();
        let text = segments(&text_t, &s.other, &s.title, "", true);
        let lines: Vec<String> = self.link_lines(&s).into_iter().map(|l| l.0).collect();
        let wait = matches!(s.step, LinkStep::Waiting | LinkStep::Copying) || s.step.searching();
        let middle = if wait { Middle::Dots } else { Middle::Nothing };
        // the list of games: the card of each one that both cards have
        let marks: Vec<Option<&'static str>> = if s.step == LinkStep::Pick { s.picks.iter().map(|g| self.lib.mark(*g)).collect() } else { Vec::new() };
        self.draw_link_body(c, w, h, &title, &text, s.step.warn(), middle, &lines, &marks, s.focus);
    }

    /// The link sheet as the approved prototype draws it at 640x480 (1 em = 16 px; the CSS of
    /// `link.css` and `base.css`): over the `overlay`, centered, 28 em wide at most (448 px),
    /// `panel_bg`, 0.9 em of padding, no cover; the title 1.75 em bold (line 1.15), in the
    /// warning red for the errors; 0.42 em lower (the collapsed margins: 0.3 of the text's size)
    /// the text 1.4 em muted (line 1.35), the names bold in the text color, broken at spaces (a
    /// date never); 1.12 em lower (0.8 of the text's size) three still accent dots of 0.5 em,
    /// 0.4 em apart, and 0.9 em under them, when it waits; then the rows of the sheets (2.45 em,
    /// the label 1.25 em at (1 em, 0.475 em), the focused one a `sel_bg` pill). More rows than
    /// fit (the Pick step): the list scrolls to keep the focus in sight.
    ///
    /// With a list of files (`.sbody.bios`, msx-core 2.3): 0.3 of the text's size under the text,
    /// the names in that size, bold in the text color, 1 of it from the left, after an accent
    /// bullet at 0.2; 0.6 of it lower the rows, 2.6375 em tall as measured on the prototype.
    ///
    /// `marks`: the card of the game of a row ("SD1", "SD2"), after its name and never cut
    /// (second-card D6); empty where no row is a game.
    #[allow(clippy::too_many_arguments)]
    pub(super) fn draw_link_body(&mut self, c: &mut dyn Canvas, w: i32, h: i32, title: &str, text: &[Seg], warn: bool, middle: Middle, lines: &[String], marks: &[Option<&'static str>], focus: usize) {
        let th = self.theme.clone();
        let em = w as f32 / 40.0;
        let ef = |v: f32| v * em;
        let r_ = |x: f32, y: f32, rw: f32, rh: f32| Rect::new(x.round() as i32, y.round() as i32, (x + rw).round() as i32 - x.round() as i32, (y + rh).round() as i32 - y.round() as i32);
        let files: &[String] = if let Middle::Files(f) = middle { f } else { &[] };
        // the row's height and its label's place in it
        let (row_h, label_y) = if files.is_empty() { (ef(2.45), ef(0.475)) } else { (ef(2.6375), ef(0.56875)) };
        let pad = ef(0.9);
        let sw = (w as f32 * 0.94).min(ef(28.0));
        let sx = (w as f32 - sw) / 2.0;
        let (bx, bw) = (sx + pad, sw - 2.0 * pad);
        let (title_px, text_px) = (ef(1.75), ef(1.4));
        let (title_line, text_line) = (title_px * 1.15, text_px * 1.35);
        let (gap1, gap2) = ((title_px * 0.1).max(text_px * 0.3), text_px * if files.is_empty() { 0.8 } else { 0.3 });
        let (dot, dot_gap, dots_after) = (ef(0.5), ef(0.4), ef(0.9));
        let middle_h = match middle {
            Middle::Nothing => 0.0,
            Middle::Dots => dot + dots_after,
            Middle::Files(f) => f.len() as f32 * text_line + text_px * 0.6,
        };
        let title_runs = layout(c, &[Seg { text: title.to_string(), bold: true, nowrap: false }], title_px, bw as i32);
        let text_runs = layout(c, text, text_px, bw as i32);
        let head = title_runs.len() as f32 * title_line + gap1 + text_runs.len() as f32 * text_line + gap2 + middle_h;
        // the sheet keeps clear of the status bar and of the hints, as the other sheets
        let room = ((h as f32 - ef(6.0) - 2.0 * pad - head) / row_h).floor().max(1.0) as usize;
        let visible = lines.len().min(room);
        let first = focus.saturating_sub(visible.saturating_sub(1));
        let body = head + visible as f32 * row_h;
        let sh = body + 2.0 * pad;
        let sy = (h as f32 - sh) / 2.0;
        c.fill(Rect::new(0, 0, w, h), 0, th.color("overlay"));
        c.fill(r_(sx, sy, sw, sh), th.em("radius_panel", w), th.color("panel_bg"));
        let (fg, muted, accent) = (th.color("fg"), th.color("muted"), th.color("accent"));
        let top = |line_top: f32, line: f32, px: f32| (line_top + (line - px * 1.172) / 2.0).round() as i32;
        let mut y = sy + pad;
        let title_col = if warn { warn_color(fg) } else { fg };
        for line in &title_runs {
            for (t, _, x) in line {
                c.text_bold(t, bx.round() as i32 + x, top(y, title_line, title_px), title_px, title_col, Align::Left, bw as i32 - x);
            }
            y += title_line;
        }
        y += gap1;
        for line in &text_runs {
            for (t, bold, x) in line {
                let (tx, ty, mw) = (bx.round() as i32 + x, top(y, text_line, text_px), bw as i32 - x);
                if *bold {
                    c.text_bold(t, tx, ty, text_px, fg, Align::Left, mw);
                } else {
                    c.text(t, tx, ty, text_px, muted, Align::Left, mw);
                }
            }
            y += text_line;
        }
        y += gap2;
        if matches!(middle, Middle::Dots) {
            for i in 0..3 {
                c.fill(r_(bx + i as f32 * (dot + dot_gap), y, dot, dot), (dot / 2.0).round() as i32, accent);
            }
        }
        for (i, name) in files.iter().enumerate() {
            let ty = top(y + i as f32 * text_line, text_line, text_px);
            c.text_bold("•", (bx + text_px * 0.2).round() as i32, ty, text_px, accent, Align::Left, text_px as i32);
            c.text_bold(name, (bx + text_px).round() as i32, ty, text_px, fg, Align::Left, (bw - text_px) as i32);
        }
        y += middle_h;
        for (j, label) in lines.iter().enumerate().skip(first).take(visible) {
            let rr = r_(bx, y + (j - first) as f32 * row_h, bw, row_h);
            let sel = j == focus;
            if sel {
                c.fill(rr, rr.h / 2, th.color("sel_bg"));
            }
            let col = if sel { th.color("sel_fg") } else { fg };
            let (lx, ly, room) = (rr.x + ef(1.0).round() as i32, rr.y + label_y.round() as i32, rr.w - 2 * ef(1.0).round() as i32);
            match marks.get(j).copied().flatten() {
                None => c.text(label, lx, ly, ef(1.25), col, Align::Left, room),
                Some(m) => {
                    let gap = c.text_width(" ", ef(1.25)) as f32;
                    let look = Look { weight: Weight::Regular, px: ef(1.25), name: col, mark: if sel { col } else { accent }, gap };
                    marked::draw(c, &look, label, m, lx, ly, Align::Left, room)
                }
            };
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_names_are_filled_bold_and_the_date_unbroken() {
        let s = segments("O {c} quer jogar {g} com você.", "GA36", "Game 1", "", true);
        let got: Vec<(&str, bool)> = s.iter().map(|g| (g.text.as_str(), g.bold)).collect();
        assert_eq!(got, [("O ", false), ("GA36", true), (" quer jogar ", false), ("Game 1", true), (" com você.", false)]);
        let s = segments("pelo de {d}.", "", "", "2026-12-20 16:40", true);
        assert!(s[1].nowrap && !s[1].bold);
        // a brace that is not a key stays
        let s = segments("a {x} b", "", "", "", true);
        assert_eq!(s.iter().map(|g| g.text.as_str()).collect::<String>(), "a {x} b");
    }

    #[test]
    fn a_text_is_laid_out_in_runs_of_one_style() {
        let mut c = crate::canvas::FakeCanvas::new(640, 480);
        let segs = segments("Jogar com {c}?", "GA36", "", "", true);
        let lines = layout(&mut c, &segs, 20.0, 1000);
        assert_eq!(lines.len(), 1);
        let texts: Vec<(&str, bool)> = lines[0].iter().map(|r| (r.0.as_str(), r.1)).collect();
        assert_eq!(texts, [("Jogar com", false), ("GA36", true), ("?", false)]);
        // the "?" right after the name, no space
        let name_end = lines[0][1].2 + c.text_width_bold("GA36", 20.0);
        assert_eq!(lines[0][2].2, name_end);
        // narrow: broken at the spaces, the date kept whole
        let segs = segments("trocado pelo de {d}.", "", "", "2026-12-20 16:40", true);
        let lines = layout(&mut c, &segs, 20.0, 120);
        assert!(lines.len() >= 2);
        assert!(lines.iter().any(|l| l.iter().any(|r| r.0.contains("2026-12-20 16:40"))), "{:?}", lines);
    }

    #[test]
    fn the_warning_red_reads_on_both_themes() {
        assert_eq!(warn_color(Color::rgb(255, 255, 255)), Color::rgb(245, 133, 121));
        assert_eq!(warn_color(Color::rgb(0, 0, 0)), Color::rgb(168, 56, 44));
    }
}
