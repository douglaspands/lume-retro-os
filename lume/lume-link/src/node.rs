//! The session of one console (lume-link D3, D4): the center (the USB host) takes the members
//! in, numbers them and decides each invitation; a member looks for the center for a while and
//! follows it. Both publish the state file and answer the requests of the launcher.

use std::io::Write;
use std::net::{IpAddr, Shutdown, SocketAddr, TcpStream};
use std::path::PathBuf;
use std::sync::mpsc::Sender;
use std::time::{Duration, Instant};

use lume_core::catalog::Catalog;
use lume_core::link::{Body, Console, LinkState, Member, Message, Mode, Offer, Other, Phase, Play, Reason, Request, Start, CENTER, NO_MEMBER, VERSION};

use crate::compat;
use crate::io::{self, Event};

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Role {
    Center,
    Member,
}

/// The times of the session; the tests make them short.
#[derive(Debug, Clone)]
pub struct Timing {
    /// how long a member looks for the center (D4: 30 s), and the center waits for its first
    /// member (60 s, the spec "Sem custo sem outro console"); zero: no limit, the search goes on
    /// until the process is stopped (the center of a USB cable, which `usb-gadget` stops when the
    /// cable interface goes: lume-link 5.7)
    pub search: Duration,
    /// between two tries of a member to reach the center
    pub retry: Duration,
    /// for the answers to an invitation (60 s, spec "Convite recusado")
    pub answer: Duration,
    /// from the accept to the start of the match
    pub start: Duration,
    /// a ping when nothing else was sent for this long
    pub ping: Duration,
    /// a console silent for this long is gone (the warning comes in 5 s)
    pub drop: Duration,
}

pub struct Config {
    pub role: Role,
    /// a member: where the center is
    pub center: Option<SocketAddr>,
    pub me: Console,
    pub timing: Timing,
    pub state: PathBuf,
    pub catalog: PathBuf,
}

const WRITE_TIMEOUT: Duration = Duration::from_secs(2);

/// The end of a search that starts now; None when the search has no limit.
fn search_end(t: &Timing, now: Instant) -> Option<Instant> {
    (!t.search.is_zero()).then(|| now + t.search)
}

struct Conn {
    id: u64,
    s: TcpStream,
    peer: SocketAddr,
    local: SocketAddr,
    /// the member at the other end; on a member, [`CENTER`]; [`NO_MEMBER`] before its hello
    n: u8,
    console: Option<Console>,
    /// center: it opens a match with the pad of the host (`takes_pad`)
    takes_pad: bool,
    rx: Instant,
    tx: Instant,
}

/// The invitation or the match of the moment.
struct Pending {
    invite: u32,
    from: u8,
    offer: Offer,
    /// who invited already serves the match on this port (task 5.3)
    port: Option<u16>,
    /// center: who has not answered yet
    invitees: Vec<u8>,
    /// center: who accepted, with the game each one chose
    accepts: Vec<(u8, Offer)>,
    /// center: the reason of the last refusal, for an invitation nobody accepted
    last: Reason,
    deadline: Option<Instant>,
    /// center: the mode, once the players are known
    mode: Option<String>,
    /// center: the players, the host first
    players: Vec<u8>,
    ready: Vec<u8>,
    serving: Option<u16>,
    /// center: the pad its own game opened with; a member: the one of the `start`
    pad: Option<String>,
    start: Option<Start>,
    /// an automatic invitation of the direct cable (task 5.5)
    auto: bool,
}

impl Pending {
    fn new(invite: u32, from: u8, offer: Offer, port: Option<u16>) -> Pending {
        Pending { invite, from, offer, port, invitees: Vec::new(), accepts: Vec::new(), last: Reason::Refused, deadline: None, mode: None, players: Vec::new(), ready: Vec::new(), serving: None, pad: None, start: None, auto: false }
    }
}

pub struct Node {
    cfg: Config,
    tx: Sender<Event>,
    conns: Vec<Conn>,
    next_id: u64,
    phase: Phase,
    me: u8,
    session: String,
    /// a member: the list of the center
    members: Vec<Member>,
    play: Option<Pending>,
    reason: Option<Reason>,
    other: Option<Other>,
    busy: bool,
    /// the game open here links by itself on the direct cable (task 5.5): its offer
    auto: Option<Offer>,
    counter: u32,
    search_until: Option<Instant>,
    retry_at: Option<Instant>,
    catalog: Option<Option<Catalog>>,
    written: String,
    /// the main loop ends
    pub done: bool,
}

/// One line on stderr (the log of whoever started `lume-link`).
fn note(msg: &str) {
    eprintln!("lume-link: {msg}");
}

/// A line on stderr and an event of the `link` category (docs/LOGS.md). Never a game title
/// nor a console name: those come from another console.
fn event(ok: bool, msg: &str) {
    note(msg);
    lume_core::events::append("link", ok, msg);
}

fn reason(r: Reason) -> String {
    serde_json::to_string(&r).unwrap_or_default().trim_matches('"').to_string()
}

fn modes(o: &Offer) -> String {
    o.modes.iter().map(|m| format!("{}/{}", m.id, m.max)).collect::<Vec<_>>().join(",")
}

/// The name of a request, for the log (never its offer: the title must not reach a log).
fn req_name(r: &Request) -> &'static str {
    match r {
        Request::Invite { .. } => "invite",
        Request::Accept { .. } => "accept",
        Request::Refuse { .. } => "refuse",
        Request::Cancel { .. } => "cancel",
        Request::Ready { .. } => "ready",
        Request::Serving { .. } => "serving",
        Request::End { .. } => "end",
        Request::Busy { .. } => "busy",
    }
}

fn list(ns: &[u8]) -> String {
    ns.iter().map(u8::to_string).collect::<Vec<_>>().join(",")
}

fn session_id() -> String {
    use std::io::Read;
    let mut b = [0u8; 8];
    if std::fs::File::open("/dev/urandom").and_then(|mut f| f.read_exact(&mut b)).is_err() {
        let t = std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).unwrap_or_default();
        b = (t.as_nanos() as u64 ^ u64::from(std::process::id())).to_le_bytes();
    }
    b.iter().map(|x| format!("{x:02x}")).collect()
}

impl Node {
    pub fn new(cfg: Config, tx: Sender<Event>) -> Node {
        let now = Instant::now();
        let search_until = search_end(&cfg.timing, now);
        let retry_at = (cfg.role == Role::Member).then_some(now);
        Node {
            cfg,
            tx,
            conns: Vec::new(),
            next_id: 0,
            phase: Phase::Search,
            me: NO_MEMBER,
            session: String::new(),
            members: Vec::new(),
            play: None,
            reason: None,
            other: None,
            busy: false,
            auto: None,
            counter: 0,
            search_until,
            retry_at,
            catalog: None,
            written: String::new(),
            done: false,
        }
    }

    fn center(&self) -> bool {
        self.cfg.role == Role::Center
    }

    fn welcomed(&self) -> Vec<u8> {
        let mut ns: Vec<u8> = self.conns.iter().map(|c| c.n).filter(|n| *n != NO_MEMBER).collect();
        ns.sort_unstable();
        ns
    }

    fn conn_of(&self, n: u8) -> Option<&Conn> {
        self.conns.iter().find(|c| c.n == n && n != NO_MEMBER)
    }

    // ---- sending ----

    fn write_id(&mut self, id: u64, m: &Message) -> bool {
        let Ok(line) = m.encode() else {
            note("a message out of the format was not sent");
            return false;
        };
        let Some(c) = self.conns.iter_mut().find(|c| c.id == id) else { return false };
        c.tx = Instant::now();
        if c.s.write_all(line.as_bytes()).is_err() {
            // the reader sees the end too; close it here so it ends at once
            let _ = c.s.shutdown(Shutdown::Both);
            return false;
        }
        true
    }

    fn write(&mut self, n: u8, m: &Message) {
        if let Some(id) = self.conn_of(n).map(|c| c.id) {
            self.write_id(id, m);
        }
    }

    fn from(&self) -> u8 {
        if self.center() { CENTER } else { self.me }
    }

    // ---- the state file ----

    pub fn publish(&mut self) {
        let mut st = LinkState::new(self.phase);
        let members = if self.center() { self.center_members() } else { self.members.clone() };
        if self.center() && self.conns.iter().any(|c| c.n != NO_MEMBER) || !self.center() && self.me != NO_MEMBER {
            st.me = if self.center() { CENTER } else { self.me };
            st.session = self.session.clone();
            st.members = members;
        }
        st.play = self.play.as_ref().map(|p| Play { invite: p.invite, from: p.from, offer: p.offer.clone(), start: p.start.clone(), auto: p.auto });
        st.reason = self.reason;
        st.other = self.other.clone();
        st.takes_pad = self.players_take_pad();
        st.pad = self.play.as_ref().filter(|_| !self.center() && self.phase == Phase::Match).and_then(|p| p.pad.clone());
        let text = st.format();
        if text == self.written {
            return;
        }
        match st.write(&self.cfg.state) {
            Ok(()) => self.written = text,
            Err(e) => note(&format!("state not written ({e}): phase {:?}", self.phase)),
        }
    }

    /// This center hosts, and every other player opens with the pad it says.
    fn players_take_pad(&self) -> bool {
        self.center()
            && self.play.as_ref().is_some_and(|p| {
                p.players.first() == Some(&CENTER) && p.players[1..].iter().all(|n| self.conn_of(*n).is_some_and(|c| c.takes_pad))
            })
    }

    fn center_members(&self) -> Vec<Member> {
        let mut out = vec![Member { n: CENTER, console: self.cfg.me.clone() }];
        let mut others: Vec<Member> = self.conns.iter().filter(|c| c.n != NO_MEMBER).filter_map(|c| c.console.clone().map(|console| Member { n: c.n, console })).collect();
        others.sort_by_key(|m| m.n);
        out.extend(others);
        out
    }

    // ---- the loop ----

    /// When the loop must wake up even without an event.
    pub fn next_deadline(&self) -> Option<Instant> {
        let t = &self.cfg.timing;
        let mut all: Vec<Instant> = Vec::new();
        all.extend(self.search_until.filter(|_| self.phase == Phase::Search));
        if !self.center() && self.conns.is_empty() && self.phase == Phase::Search {
            all.extend(self.retry_at);
        }
        all.extend(self.play.as_ref().and_then(|p| p.deadline));
        let pinging = |c: &Conn| if self.center() { c.n != NO_MEMBER } else { self.me != NO_MEMBER };
        for c in &self.conns {
            all.push(c.rx + t.drop);
            if pinging(c) {
                all.push(c.tx + t.ping);
            }
        }
        all.into_iter().min()
    }

    pub fn tick(&mut self) {
        let now = Instant::now();
        let t = self.cfg.timing.clone();
        // silent consoles, and pings
        let ids: Vec<u64> = self.conns.iter().map(|c| c.id).collect();
        for id in ids {
            let Some(c) = self.conns.iter().find(|c| c.id == id) else { continue };
            let (rx, tx, n) = (c.rx, c.tx, c.n);
            let welcomed = if self.center() { n != NO_MEMBER } else { self.me != NO_MEMBER };
            if now >= rx + t.drop {
                self.closed(id, &format!("no answer in {} ms", t.drop.as_millis()));
            } else if welcomed && now >= tx + t.ping {
                let m = Message::new(self.from(), Body::Ping);
                self.write_id(id, &m);
            }
        }
        if self.play.as_ref().and_then(|p| p.deadline).is_some_and(|d| now >= d) {
            self.deadline();
        }
        if self.phase == Phase::Search && self.search_until.is_some_and(|d| now >= d) {
            let secs = t.search.as_secs_f32();
            match self.cfg.center {
                Some(a) if !self.center() => event(false, &format!("search: no center at {a} in {secs:.0} s; stopping")),
                _ => event(false, &format!("search: no console joined in {secs:.0} s; stopping")),
            }
            self.done = true;
            return;
        }
        if !self.center() && self.conns.is_empty() && self.phase == Phase::Search && self.retry_at.is_some_and(|d| now >= d) {
            self.connect();
        }
    }

    pub fn handle(&mut self, e: Event) {
        match e {
            Event::Accepted(s) => self.accepted(s),
            Event::Line(id, m) => {
                let Some(c) = self.conns.iter_mut().find(|c| c.id == id) else { return };
                c.rx = Instant::now();
                if self.center() { self.center_line(id, m) } else { self.member_line(id, m) }
            }
            Event::Closed(id) => self.closed(id, "connection closed"),
            Event::Request(Ok(r)) => {
                if self.center() { self.center_request(r) } else { self.member_request(r) }
            }
            Event::Request(Err(e)) => note(&format!("request refused: {e}")),
            Event::Stop(sig) => {
                note(&format!("signal {sig}"));
                self.done = true;
            }
        }
    }

    pub fn finish(&mut self) {
        for c in &self.conns {
            let _ = c.s.shutdown(Shutdown::Both);
        }
        self.conns.clear();
        let _ = std::fs::remove_file(&self.cfg.state);
        event(true, "stopped");
    }

    fn add_conn(&mut self, s: TcpStream, n: u8) -> Option<u64> {
        let (peer, local) = (s.peer_addr().ok()?, s.local_addr().ok()?);
        let _ = s.set_nodelay(true);
        let _ = s.set_write_timeout(Some(WRITE_TIMEOUT));
        let r = s.try_clone().ok()?;
        self.next_id += 1;
        let id = self.next_id;
        io::reader(id, r, self.tx.clone());
        let now = Instant::now();
        self.conns.push(Conn { id, s, peer, local, n, console: None, takes_pad: false, rx: now, tx: now });
        Some(id)
    }

    fn remove(&mut self, id: u64) -> Option<Conn> {
        let i = self.conns.iter().position(|c| c.id == id)?;
        let c = self.conns.remove(i);
        let _ = c.s.shutdown(Shutdown::Both);
        Some(c)
    }

    fn closed(&mut self, id: u64, why: &str) {
        if self.center() { self.center_closed(id, why) } else { self.member_closed(id, why) }
    }

    fn deadline(&mut self) {
        let center = self.center();
        let Some(p) = self.play.as_mut() else { return };
        p.deadline = None;
        if !center {
            return;
        }
        if p.mode.is_some() {
            self.end_play(Reason::StartFailed, None);
        } else if p.accepts.is_empty() {
            self.end_play(Reason::Timeout, None);
        } else {
            // who did not answer is out; the match forms with who accepted
            p.invitees.clear();
            self.evaluate();
        }
    }

    // ---- the center ----

    fn accepted(&mut self, s: TcpStream) {
        if self.conns.len() >= 254 {
            return;
        }
        if let Some(peer) = s.peer_addr().ok().filter(|_| self.add_conn(s, NO_MEMBER).is_some()) {
            note(&format!("connection from {peer}"));
        }
    }

    fn center_line(&mut self, id: u64, m: Result<Message, lume_core::link::Error>) {
        use lume_core::link::Error;
        let Some(n) = self.conns.iter().find(|c| c.id == id).map(|c| c.n) else { return };
        match m {
            Err(Error::UnknownType) => {}
            Err(Error::Version { theirs, console }) if n == NO_MEMBER => {
                // ours, so it knows which one to update, and the connection ends
                let hello = Message::new(CENTER, Body::Hello(self.cfg.me.clone()));
                self.write_id(id, &hello);
                self.remove(id);
                let who = console.as_ref().map_or_else(String::new, |c| format!(" ({} build {})", c.model, c.build));
                event(false, &format!("version: a console{who} speaks protocol {theirs}, this one {VERSION}; no session"));
                if self.welcomed().is_empty() {
                    self.phase = Phase::Version;
                    self.other = Some(Other { v: theirs, console });
                    self.search_until = None;
                }
            }
            Err(e) => {
                note(&format!("member {n}: {e}"));
                self.closed(id, "a message out of the format");
            }
            Ok(m) if n == NO_MEMBER => match m.body {
                Body::Hello(c) => self.join(id, c),
                _ => self.closed(id, "no hello"),
            },
            Ok(m) if m.from != n => note(&format!("member {n} spoke as {}: skipped", m.from)),
            Ok(m) => self.center_message(n, m.body),
        }
    }

    fn join(&mut self, id: u64, c: Console) {
        let taken = self.welcomed();
        let Some(n) = (CENTER + 1..=u8::MAX).find(|k| !taken.contains(k)) else {
            self.remove(id);
            return;
        };
        if self.session.is_empty() {
            self.session = session_id();
        }
        let hello = Message::new(CENTER, Body::Hello(self.cfg.me.clone()));
        let welcome = Message::new(CENTER, Body::Welcome { you: n, session: self.session.clone() });
        if !self.write_id(id, &hello) || !self.write_id(id, &welcome) {
            self.remove(id);
            return;
        }
        if let Some(conn) = self.conns.iter_mut().find(|x| x.id == id) {
            conn.n = n;
            conn.console = Some(c.clone());
        }
        if matches!(self.phase, Phase::Search | Phase::Version) {
            self.phase = Phase::Session;
            self.other = None;
        }
        self.search_until = None;
        event(true, &format!("member {n} joined: {} build {}{}", c.model, c.build, if c.arch.is_empty() { String::new() } else { format!(" {}", c.arch) }));
        self.send_members();
    }

    fn send_members(&mut self) {
        let m = Message::new(CENTER, Body::Members { members: self.center_members() });
        for n in self.welcomed() {
            self.write(n, &m);
        }
    }

    fn center_closed(&mut self, id: u64, why: &str) {
        let Some(c) = self.remove(id) else { return };
        let n = c.n;
        if n == NO_MEMBER {
            note(&format!("connection from {} closed before its hello: {why}", c.peer));
            return;
        }
        event(why == "connection closed", &format!("member {n} left: {why}"));
        self.send_members();
        let (ends, invitee, accepted) = match &self.play {
            Some(p) => ((p.mode.is_some() && p.players.contains(&n)) || p.from == n, p.invitees.contains(&n), p.mode.is_none() && p.accepts.iter().any(|(k, _)| *k == n)),
            None => (false, false, false),
        };
        if ends {
            self.end_play(Reason::LinkLost, Some(n));
        } else if invitee {
            self.answer_refuse(n, Reason::LinkLost);
        } else if accepted {
            if let Some(p) = self.play.as_mut() {
                p.accepts.retain(|(k, _)| *k != n);
            }
            self.evaluate();
        }
        if self.welcomed().is_empty() && self.phase == Phase::Session {
            self.phase = Phase::Search;
            self.search_until = search_end(&self.cfg.timing, Instant::now());
        }
    }

    fn center_message(&mut self, n: u8, body: Body) {
        let pending = |s: &Node, invite: u32| s.play.as_ref().is_some_and(|p| p.invite == invite);
        match body {
            Body::Invite { invite, offer, port, auto: true } => self.member_invites_auto(n, invite, offer, port),
            Body::Invite { invite, offer, port, .. } => self.member_invites(n, invite, offer, port),
            Body::Accept { invite, offer } if self.is_invitee(invite, n) => self.answer_accept(n, offer),
            Body::Refuse { invite, reason } if self.is_invitee(invite, n) => self.answer_refuse(n, reason),
            Body::Ready { invite } => self.ready(invite, n),
            Body::Serving { invite, port } => {
                // the member host of a match the center told it to host (P-150)
                if let Some(p) = self.play.as_mut().filter(|p| p.invite == invite && p.mode.is_some() && p.port.is_none() && p.players.first() == Some(&n)) {
                    p.serving = Some(port);
                    note(&format!("invite {invite}: member {n} serves on port {port}"));
                    self.try_start();
                }
            }
            Body::End { invite, reason } if pending(self, invite) && self.involves(n) => self.end_play(reason, Some(n)),
            Body::TakesPad => {
                if let Some(c) = self.conns.iter_mut().find(|c| c.n == n) {
                    c.takes_pad = true;
                }
            }
            _ => {}
        }
    }

    fn is_invitee(&self, invite: u32, n: u8) -> bool {
        self.play.as_ref().is_some_and(|p| p.invite == invite && p.mode.is_none() && p.invitees.contains(&n))
    }

    fn involves(&self, n: u8) -> bool {
        self.play.as_ref().is_some_and(|p| p.from == n || p.players.contains(&n) || p.accepts.iter().any(|(k, _)| *k == n))
    }

    /// A member invites: only the center can play with it (there is no forwarding between the
    /// members, spec usb-otg), so the invitation goes to the center alone.
    /// A game open here outside a match does not refuse it: lume-run asks the player over the
    /// game (the user's rule of 2026-12-24). Only an invitation or a match going on is busy.
    fn member_invites(&mut self, n: u8, invite: u32, offer: Offer, port: Option<u16>) {
        if self.play.is_some() {
            event(true, &format!("invite {invite} from member {n} refused: busy"));
            self.write(n, &Message::new(CENTER, Body::Refuse { invite, reason: Reason::Busy }));
            return;
        }
        event(true, &format!("invite {invite} from member {n}: {} {} {} modes {}{}{}", offer.system, offer.core, offer.core_version, modes(&offer), port.map_or_else(String::new, |p| format!(", already serving on {p}")), self.over_game()));
        let mut p = Pending::new(invite, n, offer, port);
        p.invitees = vec![CENTER];
        p.deadline = Some(Instant::now() + self.cfg.timing.answer);
        self.play = Some(p);
        self.phase = Phase::Invite;
        self.reason = None;
    }

    /// The words of an invitation that arrives with a game open here, for the log.
    fn over_game(&self) -> &'static str {
        if self.busy { ", asked over the open game" } else { "" }
    }

    /// A member with a game open that links by itself (task 5.5): the center accepts at once
    /// when its own open game does too, and refuses with `busy` otherwise; nothing is shown. When
    /// both called at the same moment, the member's call wins and the center drops its own (the
    /// member ignored it).
    fn member_invites_auto(&mut self, n: u8, invite: u32, offer: Offer, port: Option<u16>) {
        if self.play.as_ref().is_some_and(|p| p.from == CENTER && p.auto && p.mode.is_none() && p.accepts.is_empty()) {
            note(&format!("automatic invite {invite} from member {n} crossed this console's own: taking the member's"));
            self.end_play(Reason::Cancelled, None);
        }
        let Some(mine) = self.auto.clone().filter(|_| self.play.is_none() && self.phase == Phase::Session) else {
            event(true, &format!("automatic invite {invite} from member {n} refused: no game here that links by itself"));
            self.write(n, &Message::new(CENTER, Body::Refuse { invite, reason: Reason::Busy }));
            return;
        };
        event(true, &format!("automatic invite {invite} from member {n}: {} {} {} modes {}", offer.system, offer.core, offer.core_version, modes(&offer)));
        let mut p = Pending::new(invite, n, offer, port);
        p.auto = true;
        p.invitees = vec![CENTER];
        p.deadline = Some(Instant::now() + self.cfg.timing.answer);
        self.play = Some(p);
        self.phase = Phase::Invite;
        self.reason = None;
        self.answer_accept(CENTER, mine);
    }

    /// The center invites every member; `auto`: the call of a game that links by itself.
    fn center_invite(&mut self, offer: Offer, port: Option<u16>, auto: bool) {
        let invitees = self.welcomed();
        if self.play.is_some() || invitees.is_empty() || self.phase != Phase::Session {
            note("invite request skipped: no other console, or an invitation is open");
            return;
        }
        self.counter += 1;
        let invite = (u32::from(CENTER) << 24) | (self.counter & 0x00ff_ffff);
        let m = Message::new(CENTER, Body::Invite { invite, offer: offer.clone(), port, auto });
        for n in &invitees {
            self.write(*n, &m);
        }
        let what = if auto { "automatic invite" } else { "invite" };
        event(true, &format!("{what} {invite} from this console to members {}: {} {} {} modes {}", list(&invitees), offer.system, offer.core, offer.core_version, modes(&offer)));
        let mut p = Pending::new(invite, CENTER, offer, port);
        p.auto = auto;
        p.invitees = invitees;
        p.deadline = Some(Instant::now() + self.cfg.timing.answer);
        self.play = Some(p);
        self.phase = Phase::Invite;
        self.reason = None;
    }

    /// `busy` from `lume-run` (task 5.5 adds the offer of a game that links by itself). A game
    /// that closes ends its automatic invitation or start; one that opens with `auto` calls the
    /// other consoles of the session at once.
    fn set_busy(&mut self, on: bool, auto: Option<Offer>) {
        self.busy = on;
        self.auto = auto.filter(|_| on);
        let open_auto = self.play.as_ref().filter(|p| p.auto && matches!(self.phase, Phase::Invite | Phase::Starting)).map(|p| p.invite);
        if let (false, Some(invite)) = (on, open_auto) {
            let r = Request::End { invite, reason: Reason::Quit };
            if self.center() { self.center_request(r) } else { self.member_request(r) }
        }
        self.auto_invite();
    }

    /// The call of a game that links by itself, when there is someone to call and nothing going
    /// on. A member calls when it joins too; the center only when its game opens (or `lume-run`
    /// tells a new `lume-link`), so the two do not call each other at every cable.
    fn auto_invite(&mut self) {
        let Some(offer) = self.auto.clone() else { return };
        if self.phase != Phase::Session || self.play.is_some() {
            return;
        }
        if self.center() {
            if !self.welcomed().is_empty() {
                self.center_invite(offer, None, true);
            }
        } else if self.me != NO_MEMBER {
            self.member_invite(offer, None, true);
        }
    }

    fn center_request(&mut self, r: Request) {
        match r {
            Request::Invite { offer, port } => self.center_invite(offer, port, false),
            Request::Accept { invite, offer } if self.is_invitee(invite, CENTER) => self.answer_accept(CENTER, offer),
            Request::Refuse { invite } if self.is_invitee(invite, CENTER) => self.answer_refuse(CENTER, Reason::Refused),
            Request::Cancel { invite } => {
                if self.play.as_ref().is_some_and(|p| p.invite == invite && p.from == CENTER && p.mode.is_none()) {
                    self.end_play(Reason::Cancelled, None);
                }
            }
            Request::Ready { invite } => self.ready(invite, CENTER),
            Request::Serving { invite, port, pad } => {
                if let Some(p) = self.play.as_mut().filter(|p| p.invite == invite && p.mode.is_some() && p.players.first() == Some(&CENTER)) {
                    p.serving = Some(port);
                    p.pad = pad;
                    self.try_start();
                }
            }
            Request::End { invite, reason } => {
                if self.play.as_ref().is_some_and(|p| p.invite == invite) {
                    self.end_play(reason, None);
                }
            }
            Request::Busy { on, auto } => self.set_busy(on, auto),
            r => note(&format!("request {} skipped in phase {:?}", req_name(&r), self.phase)),
        }
    }

    fn arch_of(&self, n: u8) -> String {
        if n == CENTER {
            return self.cfg.me.arch.clone();
        }
        self.conn_of(n).and_then(|c| c.console.as_ref()).map(|c| c.arch.clone()).unwrap_or_default()
    }

    fn read_catalog(&mut self) {
        if self.catalog.is_none() {
            self.catalog = Some(Catalog::load(&self.cfg.catalog).ok());
        }
    }

    /// The pad of the host as this console's catalog has it for the game of the match: its own id,
    /// never the text received. None = not there.
    fn catalog_pad(&mut self, id: &str) -> Option<String> {
        self.read_catalog();
        let offer = &self.play.as_ref()?.offer;
        let pad = self.catalog.as_ref()?.as_ref()?.system(&offer.system)?.pad(id)?;
        pad.select.contains_key(&offer.core).then(|| pad.id.clone())
    }

    /// The mode for who invited, who accepted and, if given, one more.
    fn choose(&mut self, extra: Option<(u8, &Offer)>) -> Result<Mode, Reason> {
        self.read_catalog();
        let p = self.play.as_ref().ok_or(Reason::Other)?;
        let mut who: Vec<(u8, &Offer)> = vec![(p.from, &p.offer)];
        who.extend(p.accepts.iter().map(|(n, o)| (*n, o)));
        who.extend(extra);
        let arches: Vec<String> = who.iter().map(|(n, _)| self.arch_of(*n)).collect();
        let players: Vec<compat::Player> = who.iter().zip(&arches).map(|((_, o), a)| compat::Player { offer: o, arch: a }).collect();
        let catalog = self.catalog.as_ref().and_then(Option::as_ref);
        compat::choose(&players, |offer, id| {
            catalog
                .and_then(|c| c.link_modes(&offer.system, &offer.core).into_iter().find(|m| m.id == id).map(|m| compat::Rule::of(m, &offer.system)))
                .unwrap_or_else(compat::Rule::unknown)
        })
    }

    /// Only the host has the game in this mode of the invitation (P-150): who invited hosts it.
    fn host_only(&self, mode: &str) -> bool {
        let Some(p) = self.play.as_ref() else { return false };
        self.catalog
            .as_ref()
            .and_then(Option::as_ref)
            .and_then(|c| c.link_modes(&p.offer.system, &p.offer.core).into_iter().find(|m| m.id == mode).map(|m| m.host_only()))
            .unwrap_or(false)
    }

    fn answer_accept(&mut self, n: u8, offer: Offer) {
        let result = self.choose(Some((n, &offer)));
        let Some(p) = self.play.as_mut() else { return };
        p.invitees.retain(|k| *k != n);
        let invite = p.invite;
        match result {
            Ok(_) => {
                event(true, &format!("invite {invite}: accepted by member {n} ({} {})", offer.core, offer.core_version));
                p.accepts.push((n, offer));
            }
            Err(r) => {
                p.last = r;
                event(true, &format!("invite {invite}: the accept of member {n} does not fit: {}", reason(r)));
                if n != CENTER {
                    self.write(n, &Message::new(CENTER, Body::Refuse { invite, reason: r }));
                }
            }
        }
        self.evaluate();
    }

    fn answer_refuse(&mut self, n: u8, r: Reason) {
        let Some(p) = self.play.as_mut() else { return };
        p.invitees.retain(|k| *k != n);
        p.last = r;
        event(true, &format!("invite {}: refused by member {n}: {}", p.invite, reason(r)));
        self.evaluate();
    }

    /// Forms the match when it is full or everyone answered; ends an invitation nobody took.
    fn evaluate(&mut self) {
        let Some(p) = self.play.as_ref().filter(|p| p.mode.is_none()) else { return };
        if p.accepts.is_empty() {
            if p.invitees.is_empty() {
                let last = p.last;
                self.end_play(last, None);
            }
            return;
        }
        let all_answered = p.invitees.is_empty();
        let players = 1 + p.accepts.len();
        match self.choose(None) {
            Ok(mode) if all_answered || players >= usize::from(mode.max) => self.form(mode),
            Ok(_) => {}
            Err(r) => self.end_play(r, None),
        }
    }

    /// The link address of this center towards the first member player.
    fn link_ip(&self, players: &[u8]) -> IpAddr {
        players.iter().find_map(|n| self.conn_of(*n)).map_or(IpAddr::from([0, 0, 0, 0]), |c| c.local.ip())
    }

    fn form(&mut self, mode: Mode) {
        // a mode where only the host has the game: who invited has it and hosts (P-150)
        let host_only = self.host_only(&mode.id);
        let Some(p) = self.play.as_mut() else { return };
        let host = if p.port.is_some() || host_only { p.from } else { CENTER };
        let mut players = vec![host];
        for k in std::iter::once(p.from).chain(p.accepts.iter().map(|(k, _)| *k)) {
            if !players.contains(&k) {
                players.push(k);
            }
        }
        let invite = p.invite;
        let left: Vec<u8> = std::mem::take(&mut p.invitees);
        let accepts = p.accepts.clone();
        p.mode = Some(mode.id.clone());
        p.players = players.clone();
        p.ready = if p.port.is_some() { vec![host] } else { Vec::new() };
        p.serving = p.port;
        p.deadline = Some(Instant::now() + self.cfg.timing.start);
        for k in left.into_iter().filter(|k| *k != CENTER) {
            self.write(k, &Message::new(CENTER, Body::Refuse { invite, reason: Reason::Full }));
        }
        // who invited learns who plays with it
        for (a, offer) in &accepts {
            let m = Message::new(*a, Body::Accept { invite, offer: offer.clone() });
            for q in players.iter().filter(|q| **q != *a && **q != CENTER) {
                self.write(*q, &m);
            }
        }
        if host == CENTER && self.play.as_ref().is_some_and(|p| p.serving.is_none()) {
            let server = SocketAddr::new(self.link_ip(&players), 0);
            if let Some(p) = self.play.as_mut() {
                p.start = Some(Start { mode: mode.id.clone(), players: players.clone(), server });
            }
        } else if host != CENTER && self.play.as_ref().is_some_and(|p| p.serving.is_none()) {
            // a member that invited from the launcher hosts (P-150): it opens the server of
            // the match, then says `serving`
            self.write(host, &Message::new(CENTER, Body::Host { invite, mode: mode.id.clone(), players: players.clone() }));
        }
        self.phase = Phase::Starting;
        event(true, &format!("invite {invite}: match {} for members {}, member {host} hosts", mode.id, list(&players)));
        self.try_start();
    }

    fn ready(&mut self, invite: u32, n: u8) {
        let Some(p) = self.play.as_mut().filter(|p| p.invite == invite && p.mode.is_some() && p.players.contains(&n)) else { return };
        if p.ready.contains(&n) {
            return;
        }
        p.ready.push(n);
        let others: Vec<u8> = p.players.iter().copied().filter(|q| *q != n && *q != CENTER).collect();
        let m = Message::new(n, Body::Ready { invite });
        for q in others {
            self.write(q, &m);
        }
        note(&format!("invite {invite}: member {n} ready"));
        self.try_start();
    }

    fn try_start(&mut self) {
        let Some(p) = self.play.as_ref().filter(|p| self.phase == Phase::Starting && p.players.iter().all(|k| p.ready.contains(k))) else { return };
        let (Some(port), Some(mode)) = (p.serving, p.mode.clone()) else { return };
        let (invite, players, pad) = (p.invite, p.players.clone(), p.pad.clone());
        let host = players[0];
        let m = Message::new(CENTER, Body::Start { invite, mode: mode.clone(), players: players.clone(), port, pad });
        for q in players.iter().filter(|q| **q != CENTER) {
            self.write(*q, &m);
        }
        let ip = if host == CENTER { self.link_ip(&players) } else { self.conn_of(host).map_or(IpAddr::from([0, 0, 0, 0]), |c| c.peer.ip()) };
        if let Some(p) = self.play.as_mut() {
            p.start = Some(Start { mode: mode.clone(), players: players.clone(), server: SocketAddr::new(ip, port) });
            p.deadline = None;
        }
        self.phase = Phase::Match;
        event(true, &format!("match {invite} started: {mode}, members {}, port {port}", list(&players)));
    }

    /// The invitation or the match ends for everyone in it; the session goes on.
    fn end_play(&mut self, r: Reason, by: Option<u8>) {
        let Some(p) = self.play.take() else { return };
        let mut who: Vec<u8> = std::iter::once(p.from).chain(p.invitees.iter().copied()).chain(p.accepts.iter().map(|(k, _)| *k)).chain(p.players.iter().copied()).collect();
        who.sort_unstable();
        who.dedup();
        let m = Message::new(by.unwrap_or(CENTER), Body::End { invite: p.invite, reason: r });
        for q in who.into_iter().filter(|q| *q != CENTER && Some(*q) != by) {
            self.write(q, &m);
        }
        self.reason = Some(r);
        if self.welcomed().is_empty() {
            self.phase = Phase::Search;
            self.search_until = search_end(&self.cfg.timing, Instant::now());
        } else {
            self.phase = Phase::Session;
        }
        let what = if p.mode.is_some() { "match" } else { "invite" };
        let ok = !matches!(r, Reason::LinkLost | Reason::StartFailed | Reason::SaveCopy | Reason::Other);
        event(ok, &format!("{what} {} ended: {}{}", p.invite, reason(r), by.map_or_else(String::new, |n| format!(" (member {n})"))));
    }

    // ---- a member ----

    fn connect(&mut self) {
        let Some(addr) = self.cfg.center else { return };
        let now = Instant::now();
        let left = self.search_until.map_or(Duration::from_secs(1), |d| d.saturating_duration_since(now));
        match TcpStream::connect_timeout(&addr, left.clamp(Duration::from_millis(10), Duration::from_secs(1))) {
            Ok(s) => {
                if let Some(id) = self.add_conn(s, CENTER) {
                    let hello = Message::new(NO_MEMBER, Body::Hello(self.cfg.me.clone()));
                    self.write_id(id, &hello);
                    note(&format!("connected to {addr}"));
                }
            }
            Err(_) => self.retry_at = Some(Instant::now() + self.cfg.timing.retry),
        }
    }

    fn leave_session(&mut self) {
        self.me = NO_MEMBER;
        self.session.clear();
        self.members.clear();
    }

    fn search_again(&mut self) {
        self.leave_session();
        self.play = None;
        self.phase = Phase::Search;
        let now = Instant::now();
        self.search_until = search_end(&self.cfg.timing, now);
        self.retry_at = Some(now);
    }

    fn member_closed(&mut self, id: u64, why: &str) {
        if self.remove(id).is_none() {
            return;
        }
        match self.phase {
            Phase::Version => note(&format!("center closed the connection: {why}")),
            Phase::Starting | Phase::Match => {
                event(false, &format!("center lost during the match: {why}; the game goes on alone"));
                self.leave_session();
                self.phase = Phase::Lost;
                self.reason = Some(Reason::LinkLost);
            }
            Phase::Session | Phase::Invite => {
                event(false, &format!("center lost: {why}; looking for it again"));
                self.search_again();
                self.reason = Some(Reason::LinkLost);
            }
            _ => {
                note(&format!("center not reached: {why}"));
                self.retry_at = Some(Instant::now() + self.cfg.timing.retry);
            }
        }
    }

    fn member_line(&mut self, id: u64, m: Result<Message, lume_core::link::Error>) {
        use lume_core::link::Error;
        match m {
            Err(Error::UnknownType) => {}
            Err(Error::Version { theirs, console }) => {
                let who = console.as_ref().map_or_else(String::new, |c| format!(" ({} build {})", c.model, c.build));
                event(false, &format!("version: the center{who} speaks protocol {theirs}, this one {VERSION}; no session"));
                self.remove(id);
                self.leave_session();
                self.phase = Phase::Version;
                self.other = Some(Other { v: theirs, console });
                self.search_until = None;
                self.retry_at = None;
            }
            Err(e) => {
                note(&format!("center: {e}"));
                self.closed(id, "a message out of the format");
            }
            Ok(m) => self.member_message(id, m),
        }
    }

    fn member_message(&mut self, id: u64, m: Message) {
        let ours = |s: &Node, invite: u32| s.play.as_ref().is_some_and(|p| p.invite == invite);
        match m.body {
            Body::Hello(c) => note(&format!("center: {} build {}", c.model, c.build)),
            Body::Welcome { you, session } => {
                self.me = you;
                self.session = session;
                self.phase = Phase::Session;
                self.search_until = None;
                self.reason = None;
                event(true, &format!("joined the session as member {you}"));
                // before any invitation: the center knows it when a match forms
                self.write_id(id, &Message::new(you, Body::TakesPad));
                // a game that links by itself is already open here (task 5.5)
                self.auto_invite();
            }
            Body::Members { members } => self.members = members,
            Body::Invite { invite, offer, port, auto: true } if self.me != NO_MEMBER => self.auto_invited(id, m.from, invite, offer, port),
            Body::Invite { invite, offer, port, .. } if self.me != NO_MEMBER => {
                if self.phase != Phase::Session || self.play.is_some() {
                    event(true, &format!("invite {invite} from member {} refused: busy", m.from));
                    self.write_id(id, &Message::new(self.me, Body::Refuse { invite, reason: Reason::Busy }));
                    return;
                }
                event(true, &format!("invite {invite} from member {}: {} {} {} modes {}{}", m.from, offer.system, offer.core, offer.core_version, modes(&offer), self.over_game()));
                self.play = Some(Pending::new(invite, m.from, offer, port));
                self.phase = Phase::Invite;
                self.reason = None;
            }
            Body::Accept { invite, .. } if ours(self, invite) => {
                if self.play.as_ref().is_some_and(|p| p.from == self.me) && self.phase == Phase::Invite {
                    event(true, &format!("invite {invite}: accepted by member {}", m.from));
                    self.phase = Phase::Starting;
                }
            }
            Body::Refuse { invite, reason: r } | Body::End { invite, reason: r } if ours(self, invite) => {
                let what = if self.phase == Phase::Match { "match" } else { "invite" };
                event(!matches!(r, Reason::LinkLost | Reason::StartFailed), &format!("{what} {invite} ended: {} (member {})", reason(r), m.from));
                self.play = None;
                self.phase = Phase::Session;
                self.reason = Some(r);
            }
            Body::Start { invite, mode, players, port, pad } if ours(self, invite) && players.contains(&self.me) => {
                let Some(c) = self.conns.iter().find(|c| c.id == id) else { return };
                let ip = if players.first() == Some(&self.me) { c.local.ip() } else { c.peer.ip() };
                event(true, &format!("match {invite} started: {mode}, members {}, port {port}", list(&players)));
                let known = pad.as_deref().and_then(|id| self.catalog_pad(id));
                if pad.is_some() && known.is_none() {
                    event(false, &format!("match {invite}: the pad of the host is not one of this catalog: the factory pad"));
                }
                if let Some(p) = self.play.as_mut() {
                    p.pad = known;
                    p.start = Some(Start { mode, players, server: SocketAddr::new(ip, port) });
                }
                self.phase = Phase::Match;
            }
            Body::Host { invite, mode, players } if ours(self, invite) && players.first() == Some(&self.me) && self.phase == Phase::Starting => {
                // P-150: this console has the game of a mode where only the host has it; the
                // server opens on the link address the center reaches it at
                let Some(c) = self.conns.iter().find(|c| c.id == id) else { return };
                let server = SocketAddr::new(c.local.ip(), 0);
                event(true, &format!("invite {invite}: this console hosts the {mode} match for members {}", list(&players)));
                if let Some(p) = self.play.as_mut() {
                    p.start = Some(Start { mode, players, server });
                }
            }
            _ => {}
        }
    }

    /// An automatic call (task 5.5) on a member: accepted at once with the game open here when it
    /// links by itself, refused with `busy` otherwise; nothing is shown. Its own call crossing
    /// the center's is left to the center, which takes the member's.
    fn auto_invited(&mut self, id: u64, from: u8, invite: u32, offer: Offer, port: Option<u16>) {
        if self.play.as_ref().is_some_and(|p| p.from == self.me && p.auto) && self.phase == Phase::Invite {
            note(&format!("automatic invite {invite} from member {from} crossed this console's own: left to the center"));
            return;
        }
        let Some(mine) = self.auto.clone().filter(|_| self.phase == Phase::Session && self.play.is_none()) else {
            event(true, &format!("automatic invite {invite} from member {from} refused: no game here that links by itself"));
            self.write_id(id, &Message::new(self.me, Body::Refuse { invite, reason: Reason::Busy }));
            return;
        };
        event(true, &format!("automatic invite {invite} from member {from}: {} {} {} modes {}; accepted", offer.system, offer.core, offer.core_version, modes(&offer)));
        self.write_id(id, &Message::new(self.me, Body::Accept { invite, offer: mine }));
        let mut p = Pending::new(invite, from, offer, port);
        p.auto = true;
        self.play = Some(p);
        self.phase = Phase::Starting;
        self.reason = None;
    }

    fn member_request(&mut self, r: Request) {
        let me = self.me;
        let current = self.play.as_ref().map(|p| (p.invite, p.from));
        match r {
            Request::End { .. } if self.phase == Phase::Lost => {
                note("the game of the lost match closed; looking for the center again");
                self.search_again();
            }
            Request::Invite { offer, port } if self.phase == Phase::Session && current.is_none() => self.member_invite(offer, port, false),
            Request::Accept { invite, offer } if self.phase == Phase::Invite && current.is_some_and(|(i, f)| i == invite && f != me) => {
                self.write(CENTER, &Message::new(me, Body::Accept { invite, offer }));
                note(&format!("invite {invite}: accepted here"));
                self.phase = Phase::Starting;
            }
            Request::Refuse { invite } if self.phase == Phase::Invite && current.is_some_and(|(i, f)| i == invite && f != me) => {
                self.write(CENTER, &Message::new(me, Body::Refuse { invite, reason: Reason::Refused }));
                event(true, &format!("invite {invite}: refused here"));
                self.play = None;
                self.phase = Phase::Session;
                self.reason = Some(Reason::Refused);
            }
            Request::Cancel { invite } if self.phase == Phase::Invite && current == Some((invite, me)) => {
                self.write(CENTER, &Message::new(me, Body::End { invite, reason: Reason::Cancelled }));
                event(true, &format!("invite {invite}: cancelled here"));
                self.play = None;
                self.phase = Phase::Session;
                self.reason = Some(Reason::Cancelled);
            }
            Request::Ready { invite } if self.phase == Phase::Starting && current.is_some_and(|(i, _)| i == invite) => {
                self.write(CENTER, &Message::new(me, Body::Ready { invite }));
            }
            Request::Serving { invite, port, .. } if self.phase == Phase::Starting && self.play.as_ref().is_some_and(|p| p.invite == invite && p.start.as_ref().is_some_and(|s| s.players.first() == Some(&me))) => {
                // the server of a match this member hosts is up (P-150)
                self.write(CENTER, &Message::new(me, Body::Serving { invite, port }));
                note(&format!("invite {invite}: serving on port {port}"));
            }
            Request::End { invite, reason: r } if current.is_some_and(|(i, _)| i == invite) => {
                self.write(CENTER, &Message::new(me, Body::End { invite, reason: r }));
                event(true, &format!("invite {invite} ended here: {}", reason(r)));
                self.play = None;
                self.phase = Phase::Session;
                self.reason = Some(r);
            }
            Request::Busy { on, auto } => self.set_busy(on, auto),
            r => note(&format!("request {} skipped in phase {:?}", req_name(&r), self.phase)),
        }
    }

    fn member_invite(&mut self, offer: Offer, port: Option<u16>, auto: bool) {
        let me = self.me;
        self.counter += 1;
        let invite = (u32::from(me) << 24) | (self.counter & 0x00ff_ffff);
        self.write(CENTER, &Message::new(me, Body::Invite { invite, offer: offer.clone(), port, auto }));
        let what = if auto { "automatic invite" } else { "invite" };
        event(true, &format!("{what} {invite} from this console: {} {} {} modes {}", offer.system, offer.core, offer.core_version, modes(&offer)));
        let mut p = Pending::new(invite, me, offer, port);
        p.auto = auto;
        self.play = Some(p);
        self.phase = Phase::Invite;
        self.reason = None;
    }
}
