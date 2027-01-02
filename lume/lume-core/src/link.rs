//! Formats of the link between consoles (openspec lume-link, D3 and D4; frozen in
//! docs/LUME-LINK.md, "Mensagens da sessão" and "Arquivo de estado"): the messages the consoles
//! of a session exchange, and the state file `lume-link` publishes for the launcher.
//!
//! Only the formats: no socket, no time limit and no decision lives here.
//!
//! A session is a star. The center (the USB host) is member [`CENTER`], gives every other
//! console its number and passes on what one member says to the others, so `from` is who spoke,
//! not who sent the bytes. Nothing here supposes two consoles: how many may play comes from the
//! link mode ([`Mode::max`]).
//!
//! What comes from another console is checked before it is used, and an error never carries the
//! text received (a game title must not reach a log).

use std::fmt;
use std::io;
use std::net::SocketAddr;
use std::path::{Path, PathBuf};

use serde::{Deserialize, Deserializer, Serialize};
use serde_json::Value;

/// Version of the messages. Consoles with different versions form no session.
pub const VERSION: u32 = 1;
/// Version of the state file. It never leaves the console, so it changes on its own.
pub const STATE_VERSION: u32 = 1;
/// Member number of the center.
pub const CENTER: u8 = 1;
/// `from` of a console that has no number yet (its `hello`).
pub const NO_MEMBER: u8 = 0;
/// Longest message, with its end of line.
pub const MAX_LINE: usize = 64 * 1024;
/// TCP port of the session, on the link address of the center (task 3.2).
pub const PORT: u16 = 55430;

/// How a console presents itself.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct Console {
    /// shown on the other screens
    pub name: String,
    /// `ga36`, `r36s`
    pub model: String,
    /// the build id of the system
    pub build: String,
    /// the CPU architecture as the catalog names it (`armv7`, `aarch64`), for the link modes
    /// with `arch` in `same`; empty = not told (added with task 3.2)
    #[serde(default, skip_serializing_if = "String::is_empty")]
    pub arch: String,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct Member {
    pub n: u8,
    #[serde(flatten)]
    pub console: Console,
}

/// A way a core links games (D5).
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct Mode {
    pub id: String,
    /// the most consoles in one match
    pub max: u8,
}

/// What a console brings to a match. Each one has its own game: different games of a family
/// may link, the core and its version may not differ.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct Offer {
    pub system: String,
    pub core: String,
    pub core_version: String,
    /// the modes of this game, the preferred one first; the center takes the first of the
    /// invitation that every player has
    pub modes: Vec<Mode>,
    /// the code in the header of the ROM, never a file name
    pub game: String,
    /// for the screen of the other consoles; never logged
    pub title: String,
    /// P-150: this console has no copy of the game and joins only a mode where the host alone
    /// has it (`content = "host"` in the catalog: the GBA single-pak start). Its `game` and
    /// `title` repeat the invitation's, and its `modes` are only such modes. Absent when false,
    /// so every frozen line stays.
    #[serde(default, skip_serializing_if = "is_false")]
    pub no_game: bool,
    /// a mode that runs the whole machine in step (neogeo-pocket-core 4.4): the prints of the
    /// BIOS files and of the core options that change it (linkfit.rs). Absent when no mode of the
    /// offer asks, so every frozen line stays; with a mode that asks, absent is different.
    #[serde(default, skip_serializing_if = "String::is_empty")]
    pub bios: String,
    #[serde(default, skip_serializing_if = "String::is_empty")]
    pub options: String,
}

/// Why an invitation or a match ended, or was refused.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum Reason {
    /// the user said no
    Refused,
    /// nobody answered in time
    Timeout,
    /// that console is in a game
    Busy,
    /// who invited gave up
    Cancelled,
    /// the mode has all its players
    Full,
    /// the core, or its version, is not the same
    CoreVersion,
    /// the games have no link mode in common
    NoMode,
    /// the BIOS files the match needs equal differ (4.4; an older version reads `other`)
    Bios,
    /// the core options the match needs equal differ (4.4)
    Options,
    /// the save could not be copied (D7)
    SaveCopy,
    /// the game did not open
    StartFailed,
    /// a player ended the game
    Quit,
    /// a console is going to sleep
    Sleep,
    /// the cable, or a console, went away
    LinkLost,
    /// a reason this version does not know
    #[serde(other)]
    Other,
}

/// One message, without its version and sender.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(tag = "type", rename_all = "snake_case")]
pub enum Body {
    /// The first line of each side, in every version of the protocol.
    Hello(Console),
    /// The center takes the console in: its number and the session.
    Welcome { you: u8, session: String },
    /// Everyone in the session, the center included; sent at each change.
    Members { members: Vec<Member> },
    /// `invite` numbers the invitation within the session; the answers repeat it. With `port`,
    /// who invites already plays and serves the match there (task 5.3), so it hosts it. With
    /// `auto` (task 5.5), the inviter has a game open that links by itself on the direct cable:
    /// a console with such a game open accepts with no question, any other refuses with `busy`,
    /// and no screen ever shows it.
    Invite {
        invite: u32,
        #[serde(flatten)]
        offer: Offer,
        #[serde(default, skip_serializing_if = "Option::is_none")]
        port: Option<u16>,
        #[serde(default, skip_serializing_if = "is_false")]
        auto: bool,
    },
    Accept {
        invite: u32,
        #[serde(flatten)]
        offer: Offer,
    },
    Refuse { invite: u32, reason: Reason },
    /// The save is copied and the game can open.
    Ready { invite: u32 },
    /// The server of the match is up: open the game. The first of `players` hosts it: the
    /// center, or a member that invited with a `port`. The server is at the address this
    /// connection already uses, so a relay in between (`lume link-proxy`) works.
    /// `pad` (controller-profiles 3.3) is the id in the catalog of the pad the host opened the
    /// game with: every player opens with it. Absent = the factory pad.
    Start {
        invite: u32,
        mode: String,
        players: Vec<u8>,
        port: u16,
        #[serde(default, deserialize_with = "pad_id", skip_serializing_if = "Option::is_none")]
        pad: Option<String>,
    },
    /// The invitation or the match is over, for everyone; the session goes on.
    End { invite: u32, reason: Reason },
    /// Still here; nothing to answer.
    Ping,
    /// P-150: the center tells a member that invited without a `port` that it hosts the match
    /// (a mode where only the host has the game, and the game is on that member): open the
    /// server of the match in `mode`, then `serving`. A version without it skips the type.
    Host { invite: u32, mode: String, players: Vec<u8> },
    /// P-150: the member of a [`Body::Host`] serves the match on `port` of its link address.
    Serving { invite: u32, port: u16 },
    /// controller-profiles 3.3: this member opens a match with the pad of the `start`. Said once,
    /// after `welcome`. A version without it skips the type, and plays with the factory pad: the
    /// center that did not hear it does too.
    TakesPad,
}

/// The id of a pad from another program. Anything else reads as none, the factory pad: a value
/// out of the format never costs the match, and its text goes nowhere.
fn pad_id<'de, D: Deserializer<'de>>(d: D) -> Result<Option<String>, D::Error> {
    Ok(Value::deserialize(d)?.as_str().filter(|s| is_id(s)).map(String::from))
}

fn is_false(b: &bool) -> bool {
    !*b
}

const TYPES: [&str; 13] = ["hello", "welcome", "members", "invite", "accept", "refuse", "ready", "start", "end", "ping", "host", "serving", "takes_pad"];

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct Message {
    /// the member who speaks ([`NO_MEMBER`] before `welcome`)
    pub from: u8,
    #[serde(flatten)]
    pub body: Body,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Error {
    /// no end of line: the connection was cut in the middle of a message
    Cut,
    /// over [`MAX_LINE`]
    TooLong,
    /// not a message; what is wrong, never the text received
    Malformed(&'static str),
    /// another version of the protocol. The console is known when the message was its `hello`.
    Version { theirs: u32, console: Option<Console> },
    /// a type added to this version later: to be skipped, the connection goes on
    UnknownType,
}

impl fmt::Display for Error {
    fn fmt(&self, f: &mut fmt::Formatter) -> fmt::Result {
        match self {
            Error::Cut => write!(f, "message cut"),
            Error::TooLong => write!(f, "message over {MAX_LINE} bytes"),
            Error::Malformed(what) => write!(f, "malformed message: {what}"),
            Error::Version { theirs, .. } => write!(f, "protocol version {theirs}, this console has {VERSION}"),
            Error::UnknownType => write!(f, "unknown message type"),
        }
    }
}

impl std::error::Error for Error {}

/// An id of the catalog, a model, a mode or a build: 1 to 64 of `[A-Za-z0-9._+-]`.
fn is_id(s: &str) -> bool {
    !s.is_empty() && s.len() <= 64 && s.bytes().all(|b| b.is_ascii_alphanumeric() || b"._+-".contains(&b))
}

/// A text for the screen: 1 to 128 characters, none of control.
fn is_text(s: &str) -> bool {
    !s.trim().is_empty() && s.chars().count() <= 128 && !s.chars().any(char::is_control)
}

/// Member numbers: none is [`NO_MEMBER`], none twice.
fn distinct(ns: &[u8]) -> bool {
    ns.iter().enumerate().all(|(i, n)| *n != NO_MEMBER && !ns[..i].contains(n))
}

impl Console {
    fn check(&self) -> Result<(), &'static str> {
        if !is_text(&self.name) {
            return Err("name");
        }
        if !is_id(&self.model) {
            return Err("model");
        }
        if !is_id(&self.build) {
            return Err("build");
        }
        if !self.arch.is_empty() && !is_id(&self.arch) {
            return Err("arch");
        }
        Ok(())
    }
}

fn check_members(members: &[Member]) -> Result<(), &'static str> {
    let ns: Vec<u8> = members.iter().map(|m| m.n).collect();
    if !distinct(&ns) || !ns.contains(&CENTER) {
        return Err("members");
    }
    members.iter().try_for_each(|m| m.console.check())
}

impl Offer {
    fn check(&self) -> Result<(), &'static str> {
        if !is_id(&self.system) {
            return Err("system");
        }
        if !is_id(&self.core) || !is_id(&self.core_version) {
            return Err("core");
        }
        if self.modes.is_empty() || self.modes.iter().any(|m| !is_id(&m.id) || m.max < 2) {
            return Err("modes");
        }
        if !is_text(&self.game) {
            return Err("game");
        }
        if !is_text(&self.title) {
            return Err("title");
        }
        if [&self.bios, &self.options].iter().any(|p| !p.is_empty() && !is_id(p)) {
            return Err("print");
        }
        Ok(())
    }
}

impl Message {
    pub fn new(from: u8, body: Body) -> Message {
        Message { from, body }
    }

    fn check(&self) -> Result<(), &'static str> {
        if self.from == NO_MEMBER && !matches!(self.body, Body::Hello(_)) {
            return Err("from");
        }
        match &self.body {
            Body::Hello(c) => c.check(),
            // the center never numbers another console as itself
            Body::Welcome { you, session } => {
                if *you <= CENTER {
                    Err("you")
                } else if !is_id(session) {
                    Err("session")
                } else {
                    Ok(())
                }
            }
            Body::Members { members } => check_members(members),
            Body::Invite { port: Some(p), .. } if *p < 1024 => Err("port"),
            Body::Invite { offer, .. } | Body::Accept { offer, .. } => offer.check(),
            Body::Start { mode, players, port, .. } => {
                if !is_id(mode) {
                    Err("mode")
                } else if players.len() < 2 || !distinct(players) {
                    Err("players")
                } else if *port < 1024 {
                    Err("port")
                } else {
                    Ok(())
                }
            }
            Body::Host { mode, players, .. } => {
                if !is_id(mode) {
                    Err("mode")
                } else if players.len() < 2 || !distinct(players) {
                    Err("players")
                } else {
                    Ok(())
                }
            }
            Body::Serving { port, .. } if *port < 1024 => Err("port"),
            Body::Serving { .. } => Ok(()),
            Body::Refuse { .. } | Body::Ready { .. } | Body::End { .. } | Body::Ping | Body::TakesPad => Ok(()),
        }
    }

    /// The line to send, with its end. An error is a mistake of this console: what the format
    /// does not allow is never sent.
    pub fn encode(&self) -> Result<String, Error> {
        self.check().map_err(Error::Malformed)?;
        #[derive(Serialize)]
        struct Line<'a> {
            v: u32,
            #[serde(flatten)]
            message: &'a Message,
        }
        let mut s = serde_json::to_string(&Line { v: VERSION, message: self }).map_err(|_| Error::Malformed("json"))?;
        s.push('\n');
        if s.len() > MAX_LINE { Err(Error::TooLong) } else { Ok(s) }
    }

    /// One line with its end. Fields this version does not know are skipped.
    pub fn decode(line: &[u8]) -> Result<Message, Error> {
        if line.len() > MAX_LINE {
            return Err(Error::TooLong);
        }
        let line = line.strip_suffix(b"\n").ok_or(Error::Cut)?;
        let value: Value = serde_json::from_slice(line).map_err(|_| Error::Malformed("json"))?;
        let v = value.get("v").and_then(Value::as_u64).and_then(|v| u32::try_from(v).ok()).ok_or(Error::Malformed("version"))?;
        let kind = value.get("type").and_then(Value::as_str).ok_or(Error::Malformed("type"))?;
        if v != VERSION {
            let console = (kind == "hello").then(|| Console::deserialize(&value).ok()).flatten().filter(|c| c.check().is_ok());
            return Err(Error::Version { theirs: v, console });
        }
        if !TYPES.contains(&kind) {
            return Err(Error::UnknownType);
        }
        let m: Message = serde_json::from_value(value).map_err(|_| Error::Malformed("fields"))?;
        m.check().map_err(Error::Malformed)?;
        Ok(m)
    }
}

/// Turns what a connection gives, in pieces of any size, into messages.
#[derive(Debug, Default)]
pub struct Inbox {
    buf: Vec<u8>,
}

impl Inbox {
    pub fn feed(&mut self, bytes: &[u8]) {
        self.buf.extend_from_slice(bytes);
    }

    /// The next whole message; None when more bytes are needed. After [`Error::TooLong`] the
    /// connection is of no use: where the next message starts is not known.
    pub fn next(&mut self) -> Option<Result<Message, Error>> {
        match self.buf.iter().position(|b| *b == b'\n') {
            Some(i) => {
                let line: Vec<u8> = self.buf.drain(..=i).collect();
                Some(Message::decode(&line))
            }
            None => (self.buf.len() >= MAX_LINE).then_some(Err(Error::TooLong)),
        }
    }

    /// The connection ended: an error when a message was cut in the middle.
    pub fn end(&self) -> Result<(), Error> {
        if self.buf.is_empty() { Ok(()) } else { Err(Error::Cut) }
    }
}

// ---- the state file ----

/// What the link is doing.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum Phase {
    /// looking for another console
    Search,
    /// the port is host and has no 5 V (D9)
    NoPower,
    /// the other console speaks another version of the protocol ([`LinkState::other`])
    Version,
    /// in a session, nothing going on
    Session,
    /// an invitation waits for an answer, here or on another console
    Invite,
    /// accepted: the saves are copied and the games open
    Starting,
    Match,
    /// the link went away during a match: the game goes on alone
    Lost,
}

/// The invitation or the match of the moment.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct Play {
    pub invite: u32,
    /// the member who invited
    pub from: u8,
    /// the offer of who invited
    #[serde(flatten)]
    pub offer: Offer,
    /// from `start` on: the mode, the players and the server of the match. The first player
    /// hosts it and listens on `server`, the others connect to it. In `starting`, only the
    /// console that hosts and has no server yet has it, with port 0: open the server in this
    /// mode, then [`Request::Serving`].
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub start: Option<Start>,
    /// an automatic match of the direct cable (task 5.5): no screen shows it, `lume-run` copies
    /// the save, says `ready` and opens the match by itself
    #[serde(default, skip_serializing_if = "is_false")]
    pub auto: bool,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct Start {
    pub mode: String,
    pub players: Vec<u8>,
    pub server: SocketAddr,
}

/// A console with another version of the protocol.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct Other {
    pub v: u32,
    /// None when it did not say who it is
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub console: Option<Console>,
}

impl Other {
    /// True when the other console is the one to update, false when it is this one.
    pub fn is_older(&self) -> bool {
        self.v < VERSION
    }
}

/// `/run/lume/link/state`: one JSON object and an end of line, replaced whole. The file exists
/// only while `lume-link` runs.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct LinkState {
    pub phase: Phase,
    /// the process of `lume-link` (a reader can tell one that died)
    pub pid: u32,
    /// the number of this console, [`NO_MEMBER`] out of a session
    #[serde(default)]
    pub me: u8,
    #[serde(default, skip_serializing_if = "String::is_empty")]
    pub session: String,
    /// everyone in the session, this console included
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub members: Vec<Member>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub play: Option<Play>,
    /// why the last invitation or match ended
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub reason: Option<Reason>,
    /// with [`Phase::Version`]
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub other: Option<Other>,
    /// in `starting`, on the console that hosts: every other player opens with the pad this one
    /// says in [`Request::Serving`] (controller-profiles 3.3). False = one of them is of an older
    /// version, and the game opens with the factory pad
    #[serde(default, skip_serializing_if = "is_false")]
    pub takes_pad: bool,
    /// in `match`, on a console that does not host: the pad of the host, an id of this console's
    /// catalog. None = the factory pad
    #[serde(default, deserialize_with = "pad_id", skip_serializing_if = "Option::is_none")]
    pub pad: Option<String>,
}

impl LinkState {
    /// Out of any session.
    pub fn new(phase: Phase) -> LinkState {
        LinkState { phase, pid: std::process::id(), me: NO_MEMBER, session: String::new(), members: Vec::new(), play: None, reason: None, other: None, takes_pad: false, pad: None }
    }

    /// The other consoles of the session.
    pub fn others(&self) -> impl Iterator<Item = &Member> {
        self.members.iter().filter(|m| m.n != self.me)
    }

    pub fn member(&self, n: u8) -> Option<&Member> {
        self.members.iter().find(|m| m.n == n)
    }

    /// The other console as the screens and notices name it: its model in capitals ("GA36").
    /// `n` picks a member; None takes the first other one of the session. None when there is
    /// none.
    pub fn other_model(&self, n: Option<u8>) -> Option<String> {
        let m = match n {
            Some(n) => self.member(n),
            None => self.others().next(),
        };
        m.map(|m| m.console.model.to_uppercase())
    }

    /// What each phase promises to a reader.
    fn valid(&self) -> bool {
        let known = |n: &u8| self.member(*n).is_some();
        let session = self.me != NO_MEMBER && is_id(&self.session) && check_members(&self.members).is_ok() && known(&self.me);
        let play = |started: bool| {
            self.play.as_ref().is_some_and(|p| {
                known(&p.from)
                    && p.offer.check().is_ok()
                    && (p.start.is_some() || !started)
                    && p.start.as_ref().is_none_or(|s| is_id(&s.mode) && s.players.len() >= 2 && distinct(&s.players) && s.players.iter().all(known))
            })
        };
        match self.phase {
            Phase::Search | Phase::NoPower | Phase::Lost => true,
            Phase::Version => self.other.as_ref().is_some_and(|o| o.v != VERSION && o.console.as_ref().is_none_or(|c| c.check().is_ok())),
            Phase::Session => session,
            Phase::Invite | Phase::Starting => session && play(false),
            Phase::Match => session && play(true),
        }
    }

    pub fn format(&self) -> String {
        #[derive(Serialize)]
        struct File<'a> {
            v: u32,
            #[serde(flatten)]
            state: &'a LinkState,
        }
        serde_json::to_string(&File { v: STATE_VERSION, state: self }).expect("link state serializes") + "\n"
    }

    /// None for another version, a cut file, or a phase without what it promises. Fields this
    /// version does not know are skipped.
    pub fn parse(text: &str) -> Option<LinkState> {
        let value: Value = serde_json::from_str(text.strip_suffix('\n')?).ok()?;
        if value.get("v")?.as_u64()? != STATE_VERSION as u64 {
            return None;
        }
        serde_json::from_value::<LinkState>(value).ok().filter(LinkState::valid)
    }

    /// None when no `lume-link` runs, or the file is not readable by this version. A file left
    /// by a `lume-link` that died (a crash, a kill: it had no time to remove it) is not read:
    /// its match is over, and whoever follows it must say so.
    pub fn read(path: &Path) -> Option<LinkState> {
        std::fs::read_to_string(path).ok().and_then(|t| LinkState::parse(&t)).filter(|s| running(s.pid))
    }

    /// Replaces the file, so a reader never sees half of it. A state that breaks the format is
    /// refused.
    pub fn write(&self, path: &Path) -> io::Result<()> {
        if !self.valid() {
            return Err(io::Error::new(io::ErrorKind::InvalidInput, "link state without what its phase promises"));
        }
        crate::atomic::write(path, self.format().as_bytes())
    }
}

/// The process `pid` runs. One of another user counts (`lume-link` runs as root, its readers as
/// the games user: EPERM); a zombie (dead, not yet reaped by who started it) does not.
/// The `pid` key of the service contract ([`crate::contract`]) uses it too.
pub(crate) fn running(pid: u32) -> bool {
    let Ok(p) = libc::pid_t::try_from(pid) else { return false };
    if p <= 0 {
        return false;
    }
    let exists = unsafe { libc::kill(p, 0) } == 0 || io::Error::last_os_error().raw_os_error() == Some(libc::EPERM);
    // /proc may hide the processes of other users (hidepid): then kill alone tells
    let zombie = std::fs::read_to_string(format!("/proc/{p}/stat")).is_ok_and(|s| s.rsplit(')').next().is_some_and(|r| r.trim_start().starts_with('Z')));
    exists && !zombie
}

/// `$LUME_RUN/link/state` (default `/run/lume/link/state`).
pub fn state_path() -> PathBuf {
    crate::paths::LINK_STATE.path()
}

// ---- the requests of the launcher (D15) ----

/// Version of the requests. They never leave the console, so it changes on its own.
pub const REQUEST_VERSION: u32 = 1;
/// Longest request: one write of up to `PIPE_BUF` bytes to a FIFO is never mixed with another.
pub const MAX_REQUEST: usize = 4096;

/// What the launcher, `lume-menu` or `lume-run` asks of `lume-link`, one JSON line in the FIFO
/// `/run/lume/link/cmd`. There is no answer: the result is the next state file.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(tag = "req", rename_all = "snake_case")]
pub enum Request {
    /// Invite the other consoles to this game. With `port`, this console already plays and
    /// serves the match there (task 5.3).
    Invite {
        #[serde(flatten)]
        offer: Offer,
        #[serde(default, skip_serializing_if = "Option::is_none")]
        port: Option<u16>,
    },
    /// Yes to the invitation, with the game chosen here.
    Accept {
        invite: u32,
        #[serde(flatten)]
        offer: Offer,
    },
    /// No to the invitation.
    Refuse { invite: u32 },
    /// Who invited gives up before the match starts.
    Cancel { invite: u32 },
    /// The save of this console is copied (D7): its game may open.
    Ready { invite: u32 },
    /// The server of the match listens on `port` of this console (the one that hosts). `pad`: the
    /// id of the pad its game opened with, for the others (controller-profiles 3.3).
    Serving {
        invite: u32,
        port: u16,
        #[serde(default, deserialize_with = "pad_id", skip_serializing_if = "Option::is_none")]
        pad: Option<String>,
    },
    /// The match is over here: `quit`, `sleep`, `save_copy`, `start_failed`. After a `lost`
    /// phase, the game closed.
    End { invite: u32, reason: Reason },
    /// A game is open on this console outside a match: invitations get `busy`. With `auto`
    /// (task 5.5), the game links by itself on the direct cable: the offer of the open game.
    Busy {
        on: bool,
        #[serde(default, skip_serializing_if = "Option::is_none")]
        auto: Option<Offer>,
    },
}

const REQUESTS: [&str; 8] = ["invite", "accept", "refuse", "cancel", "ready", "serving", "end", "busy"];

impl Request {
    fn check(&self) -> Result<(), &'static str> {
        match self {
            Request::Invite { port: Some(p), .. } | Request::Serving { port: p, .. } if *p < 1024 => Err("port"),
            Request::Invite { offer, .. } | Request::Accept { offer, .. } | Request::Busy { auto: Some(offer), .. } => offer.check(),
            _ => Ok(()),
        }
    }

    /// The line to write, with its end.
    pub fn encode(&self) -> Result<String, Error> {
        self.check().map_err(Error::Malformed)?;
        #[derive(Serialize)]
        struct Line<'a> {
            v: u32,
            #[serde(flatten)]
            request: &'a Request,
        }
        let mut s = serde_json::to_string(&Line { v: REQUEST_VERSION, request: self }).map_err(|_| Error::Malformed("json"))?;
        s.push('\n');
        if s.len() > MAX_REQUEST { Err(Error::TooLong) } else { Ok(s) }
    }

    /// One line, with or without its end.
    pub fn decode(line: &[u8]) -> Result<Request, Error> {
        if line.len() > MAX_REQUEST {
            return Err(Error::TooLong);
        }
        let line = line.strip_suffix(b"\n").unwrap_or(line);
        let value: Value = serde_json::from_slice(line).map_err(|_| Error::Malformed("json"))?;
        let v = value.get("v").and_then(Value::as_u64).ok_or(Error::Malformed("version"))?;
        if v != u64::from(REQUEST_VERSION) {
            return Err(Error::Version { theirs: u32::try_from(v).unwrap_or(u32::MAX), console: None });
        }
        let kind = value.get("req").and_then(Value::as_str).ok_or(Error::Malformed("req"))?;
        if !REQUESTS.contains(&kind) {
            return Err(Error::UnknownType);
        }
        let r: Request = serde_json::from_value(value).map_err(|_| Error::Malformed("fields"))?;
        r.check().map_err(Error::Malformed)?;
        Ok(r)
    }
}

/// `$LUME_RUN/link/cmd` (default `/run/lume/link/cmd`).
pub fn cmd_path() -> PathBuf {
    crate::paths::LINK_CMD.path()
}

/// Writes the request to the FIFO at `path` without blocking and without creating it. An error
/// means "not delivered" (no `lume-link`, a full pipe, or a request out of the format).
pub fn send_to(path: &Path, request: &Request) -> io::Result<()> {
    let line = request.encode().map_err(|e| io::Error::new(io::ErrorKind::InvalidInput, e.to_string()))?;
    crate::fifo::send_line(path, &line)
}

/// Sends a request to this console's `lume-link` ([`cmd_path`]) without waiting: no `lume-link`
/// reading the FIFO (or no FIFO) is not an error of the caller. False when it did not go.
pub fn send(request: &Request) -> bool {
    send_to(&cmd_path(), request).is_ok()
}

#[cfg(test)]
mod tests {
    use super::*;

    fn console(model: &str) -> Console {
        Console { name: format!("Lume {}", model.to_uppercase()), model: model.into(), build: "20261220-120000".into(), arch: String::new() }
    }

    fn three() -> Vec<Member> {
        [(1, "r36s"), (2, "ga36"), (3, "ga36")].map(|(n, m)| Member { n, console: console(m) }).into()
    }

    fn offer() -> Offer {
        Offer {
            system: "gba".into(),
            core: "gpsp_lume".into(),
            core_version: "0.91-r3".into(),
            modes: vec![Mode { id: "wireless".into(), max: 4 }, Mode { id: "mul_poke".into(), max: 2 }],
            game: "ABCD".into(),
            title: "Example \"A\"\\é".into(),
            no_game: false,
            bios: String::new(),
            options: String::new(),
        }
    }

    #[test]
    fn the_prints_added_by_4_4_keep_the_frozen_lines() {
        let o = Offer { bios: "00ff".into(), options: "11ee".into(), ..offer() };
        let m = Message::new(3, Body::Accept { invite: 7, offer: o.clone() });
        let line = m.encode().unwrap();
        assert!(line.trim_end().ends_with(r#","bios":"00ff","options":"11ee"}"#), "{line}");
        assert_eq!(Message::decode(line.as_bytes()), Ok(m));
        for bad in [Offer { bios: "a b".into(), ..offer() }, Offer { options: "x".repeat(65), ..offer() }] {
            assert!(Message::new(3, Body::Accept { invite: 7, offer: bad }).encode().is_err());
        }
    }

    /// Every message and its line: the format is frozen, a change here is a new VERSION.
    fn frozen() -> Vec<(Message, &'static str)> {
        let m = Message::new;
        vec![
            (m(0, Body::Hello(console("ga36"))), r#"{"v":1,"from":0,"type":"hello","name":"Lume GA36","model":"ga36","build":"20261220-120000"}"#),
            (m(1, Body::Welcome { you: 3, session: "5f3a".into() }), r#"{"v":1,"from":1,"type":"welcome","you":3,"session":"5f3a"}"#),
            (
                m(1, Body::Members { members: three() }),
                r#"{"v":1,"from":1,"type":"members","members":[{"n":1,"name":"Lume R36S","model":"r36s","build":"20261220-120000"},{"n":2,"name":"Lume GA36","model":"ga36","build":"20261220-120000"},{"n":3,"name":"Lume GA36","model":"ga36","build":"20261220-120000"}]}"#,
            ),
            (
                m(2, Body::Invite { invite: 7, offer: offer(), port: None, auto: false }),
                r#"{"v":1,"from":2,"type":"invite","invite":7,"system":"gba","core":"gpsp_lume","core_version":"0.91-r3","modes":[{"id":"wireless","max":4},{"id":"mul_poke","max":2}],"game":"ABCD","title":"Example \"A\"\\é"}"#,
            ),
            (
                m(3, Body::Accept { invite: 7, offer: offer() }),
                r#"{"v":1,"from":3,"type":"accept","invite":7,"system":"gba","core":"gpsp_lume","core_version":"0.91-r3","modes":[{"id":"wireless","max":4},{"id":"mul_poke","max":2}],"game":"ABCD","title":"Example \"A\"\\é"}"#,
            ),
            (m(1, Body::Refuse { invite: 7, reason: Reason::CoreVersion }), r#"{"v":1,"from":1,"type":"refuse","invite":7,"reason":"core_version"}"#),
            (m(3, Body::Ready { invite: 7 }), r#"{"v":1,"from":3,"type":"ready","invite":7}"#),
            (
                m(1, Body::Start { invite: 7, mode: "wireless".into(), players: vec![2, 3, 1], port: 55435, pad: None }),
                r#"{"v":1,"from":1,"type":"start","invite":7,"mode":"wireless","players":[2,3,1],"port":55435}"#,
            ),
            (m(2, Body::End { invite: 7, reason: Reason::Quit }), r#"{"v":1,"from":2,"type":"end","invite":7,"reason":"quit"}"#),
            (m(2, Body::Ping), r#"{"v":1,"from":2,"type":"ping"}"#),
            // P-150, new types: a version without them skips them
            (m(1, Body::Host { invite: 7, mode: "single-pak".into(), players: vec![2, 1] }), r#"{"v":1,"from":1,"type":"host","invite":7,"mode":"single-pak","players":[2,1]}"#),
            (m(2, Body::Serving { invite: 7, port: 55435 }), r#"{"v":1,"from":2,"type":"serving","invite":7,"port":55435}"#),
            // controller-profiles 3.3
            (m(2, Body::TakesPad), r#"{"v":1,"from":2,"type":"takes_pad"}"#),
        ]
    }

    fn decode(line: &str) -> Result<Message, Error> {
        Message::decode(format!("{line}\n").as_bytes())
    }

    #[test]
    fn messages_are_frozen() {
        let all = frozen();
        for (m, line) in &all {
            assert_eq!(m.encode().unwrap(), format!("{line}\n"));
            assert_eq!(decode(line).as_ref(), Ok(m));
        }
        // every type of the list, in both ways
        let seen: Vec<String> = all.iter().map(|(_, l)| serde_json::from_str::<Value>(l).unwrap()["type"].as_str().unwrap().to_string()).collect();
        assert_eq!(seen, TYPES);
    }

    #[test]
    fn reasons_are_frozen() {
        let all = [
            (Reason::Refused, "refused"),
            (Reason::Timeout, "timeout"),
            (Reason::Busy, "busy"),
            (Reason::Cancelled, "cancelled"),
            (Reason::Full, "full"),
            (Reason::CoreVersion, "core_version"),
            (Reason::NoMode, "no_mode"),
            (Reason::Bios, "bios"),
            (Reason::Options, "options"),
            (Reason::SaveCopy, "save_copy"),
            (Reason::StartFailed, "start_failed"),
            (Reason::Quit, "quit"),
            (Reason::Sleep, "sleep"),
            (Reason::LinkLost, "link_lost"),
            (Reason::Other, "other"),
        ];
        for (r, s) in all {
            assert_eq!(serde_json::to_string(&r).unwrap(), format!("\"{s}\""));
            assert_eq!(serde_json::from_str::<Reason>(&format!("\"{s}\"")).unwrap(), r);
        }
        // one added later is still an end
        let m = decode(r#"{"v":1,"from":2,"type":"end","invite":7,"reason":"battery"}"#).unwrap();
        assert_eq!(m.body, Body::End { invite: 7, reason: Reason::Other });
    }

    #[test]
    fn a_message_cut_at_any_byte_is_refused() {
        for (m, _) in frozen() {
            let line = m.encode().unwrap();
            for n in 0..line.len() {
                assert_eq!(Message::decode(&line.as_bytes()[..n]), Err(Error::Cut), "{n} of {line}");
                // with an end of line where it was cut
                if n < line.len() - 1 {
                    let cut = [&line.as_bytes()[..n], b"\n"].concat();
                    assert_eq!(Message::decode(&cut), Err(Error::Malformed("json")), "{n} of {line}");
                }
            }
        }
    }

    #[test]
    fn another_version_says_who_it_is() {
        // a later hello, with fields of its own: whom to update is still known
        let line = r#"{"v":2,"from":0,"type":"hello","name":"Lume R36S","model":"r36s","build":"20270101-000000","caps":["x"]}"#;
        let want = Console { build: "20270101-000000".into(), ..console("r36s") };
        let e = decode(line).unwrap_err();
        assert_eq!(e, Error::Version { theirs: 2, console: Some(want.clone()) });
        assert_eq!(e.to_string(), "protocol version 2, this console has 1");
        assert!(!Other { v: 2, console: Some(want) }.is_older() && Other { v: 0, console: None }.is_older());
        // any other message, or a hello without its fields: the version alone
        for line in [r#"{"v":2,"type":"future"}"#, r#"{"v":0,"from":2,"type":"ping"}"#, r#"{"v":2,"type":"hello","name":3}"#, r#"{"v":2,"type":"hello","name":"a\u0007","model":"r36s","build":"1"}"#] {
            assert!(matches!(decode(line), Err(Error::Version { console: None, .. })), "{line}");
        }
    }

    #[test]
    fn this_version_may_grow() {
        // a new field is skipped, a new type is told from a broken message
        assert_eq!(decode(r#"{"v":1,"from":2,"type":"ping","n":9}"#), Ok(Message::new(2, Body::Ping)));
        assert_eq!(decode(r#"{"v":1,"from":2,"type":"chat","text":"hi"}"#), Err(Error::UnknownType));
    }

    #[test]
    fn the_fields_added_by_3_2_keep_the_frozen_lines() {
        // the architecture in the hello, and the port of an inviter that already plays (5.3)
        let c = Console { arch: "armv7".into(), ..console("ga36") };
        let line = r#"{"v":1,"from":0,"type":"hello","name":"Lume GA36","model":"ga36","build":"20261220-120000","arch":"armv7"}"#;
        assert_eq!(Message::new(0, Body::Hello(c.clone())).encode().unwrap(), format!("{line}\n"));
        assert_eq!(decode(line), Ok(Message::new(0, Body::Hello(c))));
        let m = Message::new(2, Body::Invite { invite: 7, offer: offer(), port: Some(55435), auto: false });
        let line = m.encode().unwrap();
        assert!(line.ends_with(",\"port\":55435}\n"), "{line}");
        assert_eq!(Message::decode(line.as_bytes()), Ok(m));
        assert_eq!(decode(r#"{"v":1,"from":2,"type":"invite","invite":7,"system":"gba","core":"c","core_version":"1","modes":[{"id":"w","max":2}],"game":"A","title":"T","port":80}"#), Err(Error::Malformed("port")));
        assert_eq!(decode(r#"{"v":1,"from":0,"type":"hello","name":"a","model":"ga36","build":"1","arch":"arm v7"}"#), Err(Error::Malformed("arch")));
    }

    #[test]
    fn the_fields_added_by_5_5_keep_the_frozen_lines() {
        // the automatic invitation of the direct cable, its play in the state file, and the
        // offer of the open game in `busy`: optional, absent when off, so every frozen line stays
        let m = Message::new(2, Body::Invite { invite: 7, offer: offer(), port: None, auto: true });
        let line = m.encode().unwrap();
        assert!(line.ends_with(",\"auto\":true}\n"), "{line}");
        assert_eq!(Message::decode(line.as_bytes()), Ok(m));
        let r = Request::Busy { on: true, auto: Some(offer()) };
        let line = r.encode().unwrap();
        assert!(line.starts_with(r#"{"v":1,"req":"busy","on":true,"auto":{"system":"gba","core":"gpsp_lume""#), "{line}");
        assert_eq!(Request::decode(line.as_bytes()), Ok(r));
        assert_eq!(Request::decode(br#"{"v":1,"req":"busy","on":false}"#), Ok(Request::Busy { on: false, auto: None }));
        // an offer out of the format is refused here too
        let bad = Request::Busy { on: true, auto: Some(Offer { modes: Vec::new(), ..offer() }) };
        assert_eq!(bad.encode(), Err(Error::Malformed("modes")));
        let s = LinkState { play: Some(Play { invite: 7, from: 3, offer: offer(), start: None, auto: true }), ..in_session(Phase::Starting) };
        assert!(s.format().contains(",\"auto\":true}"), "{}", s.format());
        assert_eq!(LinkState::parse(&s.format()), Some(s));
    }

    #[test]
    fn the_fields_added_by_p150_keep_the_frozen_lines() {
        // an accept with no copy of the game: optional, absent when false
        let none = Offer { no_game: true, modes: vec![Mode { id: "single-pak".into(), max: 4 }], ..offer() };
        let m = Message::new(3, Body::Accept { invite: 7, offer: none.clone() });
        let line = m.encode().unwrap();
        assert!(line.ends_with(",\"no_game\":true}\n"), "{line}");
        assert_eq!(Message::decode(line.as_bytes()), Ok(m));
        let r = Request::Accept { invite: 7, offer: none.clone() };
        assert_eq!(Request::decode(r.encode().unwrap().as_bytes()), Ok(r));
        // a line of before reads as an offer with the game
        let old = decode(r#"{"v":1,"from":3,"type":"accept","invite":7,"system":"gba","core":"c","core_version":"1","modes":[{"id":"w","max":2}],"game":"A","title":"T"}"#).unwrap();
        assert!(matches!(old.body, Body::Accept { offer: Offer { no_game: false, .. }, .. }));
        // the state file carries it too (the play of who invited never has it, but it parses)
        let s = LinkState { play: Some(Play { invite: 7, from: 3, offer: none, start: None, auto: false }), ..in_session(Phase::Invite) };
        assert_eq!(LinkState::parse(&s.format()), Some(s));
        // host and serving out of the format
        for (line, what) in [
            (r#"{"v":1,"from":1,"type":"host","invite":7,"mode":"a b","players":[2,1]}"#, "mode"),
            (r#"{"v":1,"from":1,"type":"host","invite":7,"mode":"single-pak","players":[2]}"#, "players"),
            (r#"{"v":1,"from":1,"type":"host","invite":7,"mode":"single-pak","players":[2,2]}"#, "players"),
            (r#"{"v":1,"from":2,"type":"serving","invite":7,"port":80}"#, "port"),
        ] {
            assert_eq!(decode(line), Err(Error::Malformed(what)), "{line}");
        }
    }

    #[test]
    fn the_pad_of_the_host_keeps_the_frozen_lines() {
        let start = |pad: Option<&str>| Message::new(1, Body::Start { invite: 7, mode: "pads".into(), players: vec![1, 2], port: 55435, pad: pad.map(String::from) });
        let line = start(Some("6btn")).encode().unwrap();
        assert_eq!(line, "{\"v\":1,\"from\":1,\"type\":\"start\",\"invite\":7,\"mode\":\"pads\",\"players\":[1,2],\"port\":55435,\"pad\":\"6btn\"}\n");
        assert_eq!(Message::decode(line.as_bytes()), Ok(start(Some("6btn"))));
        let r = Request::Serving { invite: 7, port: 55435, pad: Some("6btn".into()) };
        let line = r.encode().unwrap();
        assert_eq!(line, "{\"v\":1,\"req\":\"serving\",\"invite\":7,\"port\":55435,\"pad\":\"6btn\"}\n");
        assert_eq!(Request::decode(line.as_bytes()), Ok(r));
        // a value out of the format is no pad, and the match still starts
        let long = format!("\"{}\"", "x".repeat(65));
        for bad in ["7", "null", "[\"6btn\"]", "{}", "\"\"", "\"6 btn\"", "\"../6btn\"", "\"6btn;x=y\"", "\"6btn\\n\"", long.as_str()] {
            let line = format!("{{\"v\":1,\"from\":1,\"type\":\"start\",\"invite\":7,\"mode\":\"pads\",\"players\":[1,2],\"port\":55435,\"pad\":{bad}}}");
            assert_eq!(decode(&line), Ok(start(None)), "{bad}");
            let line = format!("{{\"v\":1,\"req\":\"serving\",\"invite\":7,\"port\":55435,\"pad\":{bad}}}");
            assert_eq!(Request::decode(line.as_bytes()), Ok(Request::Serving { invite: 7, port: 55435, pad: None }), "{bad}");
        }
        // the state file: absent when there is nothing to say
        let s = LinkState { takes_pad: true, pad: Some("6btn".into()), ..in_session(Phase::Session) };
        assert!(s.format().contains(",\"takes_pad\":true,\"pad\":\"6btn\"}"), "{}", s.format());
        assert_eq!(LinkState::parse(&s.format()), Some(s));
        assert!(!in_session(Phase::Session).format().contains("pad"));
    }

    #[test]
    fn requests_are_frozen() {
        let all = [
            (Request::Invite { offer: offer(), port: None }, r#"{"v":1,"req":"invite","system":"gba","core":"gpsp_lume","core_version":"0.91-r3","modes":[{"id":"wireless","max":4},{"id":"mul_poke","max":2}],"game":"ABCD","title":"Example \"A\"\\é"}"#),
            (Request::Accept { invite: 7, offer: offer() }, r#"{"v":1,"req":"accept","invite":7,"system":"gba","core":"gpsp_lume","core_version":"0.91-r3","modes":[{"id":"wireless","max":4},{"id":"mul_poke","max":2}],"game":"ABCD","title":"Example \"A\"\\é"}"#),
            (Request::Refuse { invite: 7 }, r#"{"v":1,"req":"refuse","invite":7}"#),
            (Request::Cancel { invite: 7 }, r#"{"v":1,"req":"cancel","invite":7}"#),
            (Request::Ready { invite: 7 }, r#"{"v":1,"req":"ready","invite":7}"#),
            (Request::Serving { invite: 7, port: 55435, pad: None }, r#"{"v":1,"req":"serving","invite":7,"port":55435}"#),
            (Request::End { invite: 7, reason: Reason::Quit }, r#"{"v":1,"req":"end","invite":7,"reason":"quit"}"#),
            (Request::Busy { on: true, auto: None }, r#"{"v":1,"req":"busy","on":true}"#),
        ];
        for (r, line) in &all {
            assert_eq!(r.encode().unwrap(), format!("{line}\n"));
            assert_eq!(Request::decode(line.as_bytes()).as_ref(), Ok(r));
        }
        let seen: Vec<String> = all.iter().map(|(_, l)| serde_json::from_str::<Value>(l).unwrap()["req"].as_str().unwrap().to_string()).collect();
        assert_eq!(seen, REQUESTS);
        let invite = Request::Invite { offer: offer(), port: Some(55435) };
        assert_eq!(Request::decode(invite.encode().unwrap().as_bytes()), Ok(invite));
        for (line, e) in [
            ("nonsense", Error::Malformed("json")),
            (r#"{"req":"busy","on":true}"#, Error::Malformed("version")),
            (r#"{"v":2,"req":"busy","on":true}"#, Error::Version { theirs: 2, console: None }),
            (r#"{"v":1,"on":true}"#, Error::Malformed("req")),
            (r#"{"v":1,"req":"dance"}"#, Error::UnknownType),
            (r#"{"v":1,"req":"busy"}"#, Error::Malformed("fields")),
            (r#"{"v":1,"req":"serving","invite":7,"port":22}"#, Error::Malformed("port")),
            (r#"{"v":1,"req":"accept","invite":7,"system":"gba","core":"c","core_version":"1","modes":[],"game":"A","title":"T"}"#, Error::Malformed("modes")),
        ] {
            assert_eq!(Request::decode(line.as_bytes()), Err(e), "{line}");
        }
        let long = Request::Invite { offer: Offer { title: "x".repeat(128), modes: vec![Mode { id: "m".repeat(64), max: 2 }; 60], ..offer() }, port: None };
        assert_eq!(long.encode(), Err(Error::TooLong));
    }

    #[test]
    fn a_request_reaches_the_fifo_and_never_blocks() {
        let d = crate::testdir::TestDir::create("lume-link-req");
        let p = d.join("cmd");
        // no lume-link: not created, not delivered
        assert!(send_to(&p, &Request::Busy { on: true, auto: None }).is_err());
        assert!(!p.exists());
        let c = std::ffi::CString::new(p.to_str().unwrap()).unwrap();
        assert_eq!(unsafe { libc::mkfifo(c.as_ptr(), 0o620) }, 0);
        assert!(send_to(&p, &Request::Busy { on: true, auto: None }).is_err(), "no reader: dropped, not blocked");
        use std::io::Read;
        use std::os::unix::fs::OpenOptionsExt;
        let mut r = std::fs::OpenOptions::new().read(true).custom_flags(libc::O_NONBLOCK).open(&p).unwrap();
        send_to(&p, &Request::Ready { invite: 7 }).unwrap();
        let mut s = String::new();
        r.read_to_string(&mut s).ok();
        assert_eq!(Request::decode(s.as_bytes()), Ok(Request::Ready { invite: 7 }));
        let _ = std::fs::remove_dir_all(&d);
    }

    #[test]
    fn what_is_not_the_format_is_refused() {
        for (line, what) in [
            ("", "json"),
            ("GET / HTTP/1.1", "json"),
            ("[]", "version"),
            (r#"{"from":2,"type":"ping"}"#, "version"),
            (r#"{"v":"1","from":2,"type":"ping"}"#, "version"),
            (r#"{"v":4294967297,"from":2,"type":"ping"}"#, "version"),
            (r#"{"v":1,"from":2}"#, "type"),
            (r#"{"v":1,"type":"ping"}"#, "fields"),
            (r#"{"v":1,"from":256,"type":"ping"}"#, "fields"),
            (r#"{"v":1,"from":2,"type":"ready"}"#, "fields"),
            (r#"{"v":1,"from":0,"type":"ping"}"#, "from"),
            (r#"{"v":1,"from":1,"type":"welcome","you":1,"session":"5f3a"}"#, "you"),
            (r#"{"v":1,"from":1,"type":"welcome","you":2,"session":"../x"}"#, "session"),
            (r#"{"v":1,"from":1,"type":"start","invite":7,"mode":"wireless","players":[1],"port":55435}"#, "players"),
            (r#"{"v":1,"from":1,"type":"start","invite":7,"mode":"wireless","players":[1,2,1],"port":55435}"#, "players"),
            (r#"{"v":1,"from":1,"type":"start","invite":7,"mode":"a b","players":[1,2],"port":55435}"#, "mode"),
            (r#"{"v":1,"from":1,"type":"start","invite":7,"mode":"wireless","players":[1,2],"port":22}"#, "port"),
            (r#"{"v":1,"from":1,"type":"members","members":[]}"#, "members"),
            (r#"{"v":1,"from":0,"type":"hello","name":"a\nb","model":"ga36","build":"1"}"#, "name"),
            (r#"{"v":1,"from":0,"type":"hello","name":"a","model":"ga36/..","build":"1"}"#, "model"),
        ] {
            assert_eq!(decode(line), Err(Error::Malformed(what)), "{line}");
        }
        assert_eq!(Message::decode(b"\xff\xfe\n"), Err(Error::Malformed("json")));
        // a member twice, or no center
        for ns in [[1, 2, 2], [2, 3, 4], [1, 2, 0]] {
            let members = ns.map(|n| Member { n, console: console("ga36") }).into();
            assert_eq!(Message::new(1, Body::Members { members }).encode(), Err(Error::Malformed("members")));
        }
        // an offer: no mode, a mode for one, an empty or endless title
        let bad = |f: &dyn Fn(&mut Offer)| {
            let mut o = offer();
            f(&mut o);
            Message::new(2, Body::Invite { invite: 1, offer: o, port: None, auto: false }).encode().unwrap_err()
        };
        assert_eq!(bad(&|o| o.modes.clear()), Error::Malformed("modes"));
        assert_eq!(bad(&|o| o.modes[1].max = 1), Error::Malformed("modes"));
        assert_eq!(bad(&|o| o.title = " ".into()), Error::Malformed("title"));
        assert_eq!(bad(&|o| o.title = "é".repeat(129)), Error::Malformed("title"));
        assert_eq!(bad(&|o| o.core_version.clear()), Error::Malformed("core"));
    }

    #[test]
    fn errors_never_repeat_what_was_received() {
        for line in [r#"{"v":1,"from":2,"type":"invite","title":"Secret"}"#, r#"{"v":1,"from":2,"type":"ready","invite":"Secret"}"#, r#"{"v":1,"from":2,"type":"Secret"}"#, "Secret"] {
            let e = decode(line).unwrap_err();
            assert!(!format!("{e} {e:?}").contains("Secret"), "{e:?}");
        }
    }

    #[test]
    fn the_inbox_takes_pieces_of_any_size() {
        let all: Vec<Message> = frozen().into_iter().map(|(m, _)| m).collect();
        let bytes: Vec<u8> = all.iter().flat_map(|m| m.encode().unwrap().into_bytes()).collect();
        for size in [1, 7, 100, bytes.len()] {
            let (mut inbox, mut got) = (Inbox::default(), Vec::new());
            for piece in bytes.chunks(size) {
                inbox.feed(piece);
                while let Some(m) = inbox.next() {
                    got.push(m.unwrap());
                }
            }
            assert_eq!(got, all, "pieces of {size}");
            assert_eq!(inbox.end(), Ok(()));
        }
        // a broken line takes only itself; a cut one is told at the end
        let mut inbox = Inbox::default();
        inbox.feed(b"nonsense\n{\"v\":1,\"from\":2,\"type\":\"ping\"}\n{\"v\":1,");
        assert_eq!(inbox.next(), Some(Err(Error::Malformed("json"))));
        assert_eq!(inbox.next(), Some(Ok(Message::new(2, Body::Ping))));
        assert_eq!(inbox.next(), None);
        assert_eq!(inbox.end(), Err(Error::Cut));
        // a line that never ends
        let mut inbox = Inbox::default();
        inbox.feed(&vec![b' '; MAX_LINE - 1]);
        assert_eq!(inbox.next(), None);
        inbox.feed(b"  ");
        assert_eq!(inbox.next(), Some(Err(Error::TooLong)));
    }

    #[test]
    fn the_largest_session_fits_in_a_message() {
        // nothing but the u8 of the member number limits it
        let c = Console { name: "é".repeat(64), model: "m".repeat(16), build: "b".repeat(16), arch: "aarch64".into() };
        let members: Vec<Member> = (1..=255).map(|n| Member { n, console: c.clone() }).collect();
        let m = Message::new(1, Body::Members { members });
        assert_eq!(Message::decode(m.encode().unwrap().as_bytes()), Ok(m));
    }

    fn in_session(phase: Phase) -> LinkState {
        LinkState { me: 2, pid: 345, session: "5f3a".into(), members: three(), ..LinkState::new(phase) }
    }

    fn play(start: Option<Start>) -> Option<Play> {
        Some(Play { invite: 7, from: 3, offer: offer(), start, auto: false })
    }

    #[test]
    fn state_file_is_frozen() {
        let s = LinkState { pid: 345, ..LinkState::new(Phase::Search) };
        assert_eq!(s.format(), "{\"v\":1,\"phase\":\"search\",\"pid\":345,\"me\":0}\n");
        assert_eq!(LinkState::parse(&s.format()), Some(s));
        // three members, a match of two of them
        let start = Start { mode: "mul_poke".into(), players: vec![3, 2], server: "10.55.8.214:55435".parse().unwrap() };
        let s = LinkState { members: three(), play: play(Some(start)), ..in_session(Phase::Match) };
        assert_eq!(
            s.format(),
            concat!(
                r#"{"v":1,"phase":"match","pid":345,"me":2,"session":"5f3a","members":["#,
                r#"{"n":1,"name":"Lume R36S","model":"r36s","build":"20261220-120000"},"#,
                r#"{"n":2,"name":"Lume GA36","model":"ga36","build":"20261220-120000"},"#,
                r#"{"n":3,"name":"Lume GA36","model":"ga36","build":"20261220-120000"}],"#,
                r#""play":{"invite":7,"from":3,"system":"gba","core":"gpsp_lume","core_version":"0.91-r3","#,
                r#""modes":[{"id":"wireless","max":4},{"id":"mul_poke","max":2}],"game":"ABCD","title":"Example \"A\"\\é","#,
                r#""start":{"mode":"mul_poke","players":[3,2],"server":"10.55.8.214:55435"}}}"#,
                "\n"
            )
        );
        assert_eq!(LinkState::parse(&s.format()), Some(s.clone()));
        assert_eq!(s.others().map(|m| m.n).collect::<Vec<_>>(), [1, 3]);
        assert_eq!(s.member(3).unwrap().console.model, "ga36");
        assert!(s.member(4).is_none());
        // the end of an invitation, and a console of another version
        let s = LinkState { reason: Some(Reason::NoMode), ..in_session(Phase::Session) };
        assert!(s.format().ends_with("],\"reason\":\"no_mode\"}\n"));
        assert_eq!(LinkState::parse(&s.format()), Some(s));
        let s = LinkState { pid: 345, other: Some(Other { v: 2, console: Some(console("r36s")) }), ..LinkState::new(Phase::Version) };
        assert_eq!(s.format(), "{\"v\":1,\"phase\":\"version\",\"pid\":345,\"me\":0,\"other\":{\"v\":2,\"console\":{\"name\":\"Lume R36S\",\"model\":\"r36s\",\"build\":\"20261220-120000\"}}}\n");
        assert_eq!(LinkState::parse(&s.format()), Some(s));
    }

    #[test]
    fn phases_are_frozen() {
        let names = [Phase::Search, Phase::NoPower, Phase::Version, Phase::Session, Phase::Invite, Phase::Starting, Phase::Match, Phase::Lost].map(|p| serde_json::to_string(&p).unwrap());
        assert_eq!(names.join(" "), r#""search" "no_power" "version" "session" "invite" "starting" "match" "lost""#);
    }

    #[test]
    fn state_file_of_another_version_or_cut_is_not_read() {
        let text = in_session(Phase::Session).format();
        assert!(LinkState::parse(&text.replace("{\"v\":1,", "{\"v\":1,\"new\":[1],")).is_some(), "a new field is skipped");
        assert!(LinkState::parse(&text.replacen("\"v\":1", "\"v\":2", 1)).is_none());
        assert!(LinkState::parse(&text.replace("\"session\",\"pid\"", "\"dancing\",\"pid\"")).is_none());
        for n in (0..text.len()).filter(|n| text.is_char_boundary(*n)) {
            assert!(LinkState::parse(&text[..n]).is_none(), "cut at {n}");
        }
    }

    #[test]
    fn each_phase_has_what_it_promises() {
        let bad = |s: LinkState| LinkState::parse(&s.format()).is_none() && s.write(Path::new("/nonexistent/state")).unwrap_err().kind() == io::ErrorKind::InvalidInput;
        assert!(bad(LinkState::new(Phase::Session)), "a session without members");
        assert!(bad(LinkState { me: 4, ..in_session(Phase::Session) }), "this console is not in the list");
        assert!(bad(in_session(Phase::Invite)), "an invitation without a game");
        assert!(bad(LinkState { play: play(None), ..in_session(Phase::Match) }), "a match without a server");
        assert!(bad(LinkState::new(Phase::Version)), "which console to update is not known");
        let start = Start { mode: "wireless".into(), players: vec![2, 9], server: "10.55.8.214:55435".parse().unwrap() };
        assert!(bad(LinkState { play: play(Some(start)), ..in_session(Phase::Match) }), "a player out of the session");
        assert!(!bad(LinkState { play: play(None), ..in_session(Phase::Invite) }));
    }

    #[test]
    fn state_file_is_written_whole_and_read_back() {
        let d = crate::testdir::TestDir::new("lume-link");
        let p = d.join("link/state");
        assert!(LinkState::read(&p).is_none(), "no lume-link runs");
        let s = LinkState { pid: std::process::id(), ..in_session(Phase::Session) };
        s.write(&p).unwrap();
        assert_eq!(LinkState::read(&p), Some(s.clone()));
        // a refused state leaves the last one
        assert!(LinkState { members: Vec::new(), ..s.clone() }.write(&p).is_err());
        assert_eq!(LinkState::read(&p), Some(s.clone()));
        assert_eq!(std::fs::read_dir(d.join("link")).unwrap().count(), 1, "no temporary left");
        // the file of a lume-link that died is not read: ended but not reaped (a zombie), gone
        let mut dead = std::process::Command::new("/bin/true").spawn().unwrap();
        LinkState { pid: dead.id(), ..s.clone() }.write(&p).unwrap();
        let t = std::time::Instant::now();
        while LinkState::read(&p).is_some() {
            assert!(t.elapsed() < std::time::Duration::from_secs(10), "a zombie lume-link is read");
            std::thread::sleep(std::time::Duration::from_millis(10));
        }
        dead.wait().unwrap();
        assert!(LinkState::read(&p).is_none(), "a dead lume-link is read");
        // another user's lume-link (root's: EPERM) runs; pid 1 always does
        LinkState { pid: 1, ..s }.write(&p).unwrap();
        assert!(LinkState::read(&p).is_some());
        let _ = std::fs::remove_dir_all(&d);
    }
}
