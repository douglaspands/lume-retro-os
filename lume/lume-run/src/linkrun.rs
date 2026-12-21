//! A game linked to another console (openspec lume-link 6.1, D6 and D8; docs/LUME-LINK.md,
//! "Partida no `lume-run`").
//!
//! The launch file's `link=<role> <ip:port> <mode>` line ([`MatchInput`]) says the game opens
//! as part of a match. lume-run looks the mode up in the catalog and opens the game with:
//!
//! ```text
//!  how          RetroArch arguments              options of this run only (D6)
//!  input        --host | --connect IP, --port P  MATCH_KEYS + NETPLAY_KEYS + the mode's `retroarch`
//!  netpacket    --host | --connect IP, --port P  MATCH_KEYS + NETPLAY_KEYS + the mode's `retroarch`
//!  core_options (none: the core's own cable)     MATCH_KEYS + a core options file of the session
//! ```
//!
//! The options of the run go as `--lume-set KEY=VALUE` to the RetroArch frontend script, which
//! saves the user's values on the card before RetroArch starts and writes them back when it ends
//! (or at the next start, after a kill): the user's retroarch.cfg keeps its values. The core
//! options of a `core_options` mode go into a file of the session in RAM, made from the user's
//! own options file for the core with the mode's options of the role over it; RetroArch reads
//! and writes that file only (`global_core_options`, `core_options_path`, and no game or folder
//! file), so the user's files stay byte for byte as they were, and the file goes away with the
//! game.
//!
//! During the match (D8): the Lume menu opens without pausing or stopping the game, and Load
//! state, Reset and RetroArch's own menu (whose Quick Menu has both) are out, with a notice when
//! their chord is used; RetroArch's hotkeys for them and for fast forward are off for the run
//! (MATCH_KEYS). Nothing suspends a console for idleness while a game is open (only the launcher
//! does, docs/LAUNCHER.md); a suspension by the power button ends the match first, with the
//! request to `lume-link` that tells the others. The state of `lume-link` is read every second:
//! the other console gone, or the match ended there, shows the notice of the prototype.
//!
//! The automatic link of the direct cable (task 5.5): a RetroArch game whose core has a
//! `netpacket` mode (GBA) is opened with the standby netplay settings, leaves the flag
//! [`AUTO_FLAG`] for `usb-gadget` while the game waits for a link (since 5.7: while its core says
//! the game is in its link menu, [`WANT_FLAG`], or its match goes on; [`AutoFlag`]), and tells
//! every `lume-link` it sees that it links
//! by itself (`busy` with its offer). When an automatic match forms, both copy the save and say
//! `ready`; the host (the center, the R36S) hosts in the running game ([`ask_host`]) and says
//! `serving`; the other one joins in the running game with [`CONNECT_COMMAND`] (RetroArch patch
//! 0024, task 5.8, [`Join`]). When RetroArch refuses or does not answer in [`CONNECT_WAIT`], it
//! saves a state in RetroArch's current slot (the user's state of that slot set aside and put
//! back after the load), closes the game and opens it again at once as a member of the match
//! from that state ([`AutoLink`], [`with_entry_slot`]).
//!
//! Since task 8.3 a game whose core has a `core_options` mode (GB and GBC on `gambatte`) links by
//! itself too ([`AutoWay::Cable`]): no netplay at all; the match starts in the running game
//! through [`CABLE_FILE`], which the core (patch 0002) reads while its game uses the serial
//! port: the center writes `server <its link address> <port>` and says `serving` on that port,
//! the member writes `client <center> <port>`; the file goes when the match or the game ends.
//!
//! Every match, of any mode, runs in the performance mode (task 5.7, [`MatchPower`]): `match on`
//! to the power service when it begins in the running game, `match off` when it ends there. A
//! game the launch file opens as a match (the `link=` line) asks for it at its launch, before the
//! match has begun: the single-pak start (P-150) spends ~2 min sending the program over the link.
//!
//! P-150, a console without the game ([`no_game_plan`]): the launch has no content (`path=`
//! empty, nothing after `-L <core>`), in a mode where only the host has the game; this console
//! connects as any member, its saves and states go to [`NO_GAME_DIR`] in RAM (removed with the
//! game), and a missing BIOS of the mode opens nothing ([`NOTICE_FILE`] for the launcher).

use std::net::Ipv4Addr;
use std::path::{Path, PathBuf};

use lume_core::catalog::{Catalog, LinkMode, LinkRole};
use lume_core::input::Action;
use lume_core::link::{LinkState, Phase, Reason, Request};
use lume_core::linkmatch::MatchInput;

/// RetroArch's settings of every match, whatever the mode (D8): no hotkey loads a state,
/// resets the game or runs it fast. Lume binds none of them to the pad; a keyboard on the
/// console still would.
pub const MATCH_KEYS: &[(&str, &str)] = &[
    ("input_load_state", "nul"),
    ("input_load_state_btn", "nul"),
    ("input_load_state_axis", "nul"),
    ("input_reset", "nul"),
    ("input_reset_btn", "nul"),
    ("input_reset_axis", "nul"),
    ("input_toggle_fast_forward", "nul"),
    ("input_toggle_fast_forward_btn", "nul"),
    ("input_toggle_fast_forward_axis", "nul"),
    ("input_hold_fast_forward", "nul"),
    ("input_hold_fast_forward_btn", "nul"),
    ("input_hold_fast_forward_axis", "nul"),
];

/// RetroArch's netplay settings of every netplay match (docs/LUME-LINK.md, "Configurações só da
/// partida"): announced to nobody (its defaults tell the public lobby and open the router), no
/// relay server, and no side may pause the other (D8).
pub const NETPLAY_KEYS: &[(&str, &str)] = &[
    ("netplay_public_announce", "false"),
    ("netplay_nat_traversal", "false"),
    ("netplay_use_mitm_server", "false"),
    ("netplay_allow_pausing", "false"),
];

/// The match port RetroArch hosts on when asked to while a game runs (task 5.3): the one the
/// proxy and `link_match.py` use. `lume-link` must give this port to a match it starts that way.
pub const STANDBY_PORT: u16 = lume_core::linkmatch::MATCH_PORT;

/// RetroArch's network command that starts hosting with the game open (task 5.3). A toggle:
/// sent while hosting or connected, it ends the netplay. Its effect depends on the core
/// ([`host_way`]). The call from the in-game menu (5.3) uses it; until then only the tests do.
#[allow(dead_code)]
pub const HOST_COMMAND: &str = "NETPLAY_HOST_TOGGLE";

/// How the core links (`how` of the catalog's link mode).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum How {
    /// RetroArch's netplay sends the buttons (two-pad systems)
    Input,
    /// RetroArch's netplay carries the core's own packets (GBA, gpsp)
    Netpacket,
    /// the core's own link, set by its options (GB and GBC, gambatte)
    CoreOptions,
}

impl How {
    pub fn parse(s: &str) -> Option<How> {
        match s {
            "input" => Some(How::Input),
            "netpacket" => Some(How::Netpacket),
            "core_options" => Some(How::CoreOptions),
            _ => None,
        }
    }

    fn netplay(self) -> bool {
        self != How::CoreOptions
    }
}

/// How a running game becomes the center (task 5.3), read in RetroArch 1.22.2
/// (`CMD_EVENT_NETPLAY_ENABLE_HOST`, retroarch.c; docs/LUME-LINK.md).
#[allow(dead_code)]
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum HostWay {
    /// [`HOST_COMMAND`] starts the host in the running game: a core with the packet interface
    /// (`netpacket`) is told the match began and goes on from where it is
    InPlace,
    /// the game must reopen at the same point (a save state) as a match: RetroArch reloads the
    /// content from its start for an `input` core (the place is lost), and a `core_options`
    /// core takes its cable options only when it opens
    Reopen,
}

#[allow(dead_code)]
pub fn host_way(how: How) -> HostWay {
    match how {
        How::Netpacket => HostWay::InPlace,
        How::Input | How::CoreOptions => HostWay::Reopen,
    }
}

/// Asks the running RetroArch to host (task 5.3, [`HostWay::InPlace`] only). It hosts on the
/// port and with the netplay settings it read when it started: the game must have been opened
/// with [`standby_keys`].
#[allow(dead_code)]
pub fn ask_host(port: u16) {
    crate::actions::ra_send(port, HOST_COMMAND);
}

/// RetroArch's network command (patch 0024, task 5.8) that joins a host as a client in the
/// running game, for a core with the packet interface: `NETPLAY_CONNECT <ip> <port>`. Answered
/// with `NETPLAY_CONNECT OK <ip> <port>` or `NETPLAY_CONNECT ERROR <reason>` (an `input` core is
/// refused: RetroArch reloads its content for a client).
pub const CONNECT_COMMAND: &str = "NETPLAY_CONNECT";

/// How long the member waits for the answer to [`CONNECT_COMMAND`] before it reopens the game
/// (a RetroArch without patch 0024 never answers: it logs an unknown command).
pub const CONNECT_WAIT: std::time::Duration = std::time::Duration::from_secs(3);

/// The text of [`CONNECT_COMMAND`] for the center's server.
pub fn connect_command(server: std::net::SocketAddr) -> String {
    format!("{CONNECT_COMMAND} {} {}", server.ip(), server.port())
}

/// What RetroArch said to [`CONNECT_COMMAND`].
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum ConnectReply {
    Joined,
    /// the reason RetroArch gave (usage, not-netpacket, busy, failed)
    Refused(String),
}

/// One reply of RetroArch's network port; None for a reply to another command.
pub fn parse_connect_reply(reply: &str) -> Option<ConnectReply> {
    let rest = reply.trim_end().strip_prefix(CONNECT_COMMAND)?.strip_prefix(' ')?;
    let mut w = rest.split_whitespace();
    match w.next()? {
        "OK" => Some(ConnectReply::Joined),
        "ERROR" => Some(ConnectReply::Refused(w.next().unwrap_or("unknown").to_string())),
        _ => None,
    }
}

/// How a member's join in the running game ended.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum JoinEnd {
    /// RetroArch is a client of the match, in the running game
    Joined,
    /// refused or no answer in time: the game reopens as a member (the reason for the log)
    Reopen(String),
}

/// A [`CONNECT_COMMAND`] sent, waiting for RetroArch's answer (task 5.8). Never blocks: the
/// loop of lume-run looks at it as often as at a save of the slots.
pub struct Join {
    sock: std::net::UdpSocket,
    until: std::time::Instant,
}

impl Join {
    /// Sends the command to RetroArch on 127.0.0.1:`port`. An error when it could not go (the
    /// caller reopens at once).
    pub fn start(port: u16, server: std::net::SocketAddr, now: std::time::Instant, wait: std::time::Duration) -> std::io::Result<Join> {
        let sock = std::net::UdpSocket::bind("127.0.0.1:0")?;
        sock.set_nonblocking(true)?;
        sock.send_to(connect_command(server).as_bytes(), ("127.0.0.1", port))?;
        Ok(Join { sock, until: now + wait })
    }

    /// The end of the join once known: the answer, or the time out; None while it waits.
    pub fn check(&self, now: std::time::Instant) -> Option<JoinEnd> {
        let mut buf = [0u8; 512];
        while let Ok((n, _)) = self.sock.recv_from(&mut buf) {
            match parse_connect_reply(&String::from_utf8_lossy(&buf[..n])) {
                Some(ConnectReply::Joined) => return Some(JoinEnd::Joined),
                Some(ConnectReply::Refused(why)) => return Some(JoinEnd::Reopen(format!("RetroArch refused the join ({why})"))),
                None => {}
            }
        }
        (now >= self.until).then(|| JoinEnd::Reopen("RetroArch did not answer the join".into()))
    }

    /// When the loop must look again at the latest.
    pub fn until(&self) -> std::time::Instant {
        self.until
    }
}

/// The variable of patch 0025: a netplay host listens on this address only and answers no LAN
/// discovery (D11).
pub const BIND_ENV: &str = "LUME_NETPLAY_BIND";

/// The address the center of a netplay match hosts on, when the launch says it (a match the
/// launcher opened: `link=center <ip>:<port>`). None for a member, a `core_options` mode, or
/// an unspecified address (0.0.0.0: every interface, as upstream).
pub fn bind_address(m: &MatchInput, how: How) -> Option<Ipv4Addr> {
    let ip = m.server_ip();
    (m.role == LinkRole::Center && how.netplay() && !ip.is_unspecified()).then_some(ip)
}

/// The settings a game opened alone needs so it can become the center later without closing
/// (task 5.3): the netplay settings of a match and its port. Given to a RetroArch game whose core
/// has a `netpacket` mode, when `lume-link` is in a session.
pub fn standby_keys() -> Vec<(String, String)> {
    let mut v: Vec<(String, String)> = NETPLAY_KEYS.iter().map(|(k, v)| (k.to_string(), v.to_string())).collect();
    v.push(("netplay_ip_port".into(), STANDBY_PORT.to_string()));
    v
}

/// The game's arguments and settings of a match.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Plan {
    pub how: How,
    /// `--lume-set` pairs of this run, in order (a later one wins in the frontend script)
    pub set: Vec<(String, String)>,
    /// RetroArch's own arguments (netplay)
    pub args: Vec<String>,
    /// the core options file of the session and its text (`core_options` only)
    pub options: Option<(PathBuf, String)>,
}

/// Where the core options of RetroArch live and are read from.
pub struct OptionsDirs {
    /// RetroArch's config folder in RAM (`/home/game/.config/retroarch`); its `config/<core
    /// name>/` holds the options files
    pub config: PathBuf,
    /// the .info files of the installed cores (the core name of a core's options folder)
    pub info: PathBuf,
    /// where the session's file goes (lume-run's runtime folder, in RAM)
    pub runtime: PathBuf,
}

/// The match's arguments and settings. `content` is the content's path (its folder and name
/// pick the user's game or folder options file, as RetroArch does).
pub fn plan(m: &MatchInput, mode: &LinkMode, content: &Path, dirs: &OptionsDirs) -> Result<Plan, String> {
    let how = How::parse(&mode.how).ok_or_else(|| format!("link mode {}: unknown way {:?}", mode.id, mode.how))?;
    let pair = |(k, v): &(&str, &str)| (k.to_string(), v.to_string());
    let mut set: Vec<(String, String)> = MATCH_KEYS.iter().map(pair).collect();
    let mut args = Vec::new();
    let mut options = None;
    if how.netplay() {
        set.extend(NETPLAY_KEYS.iter().map(pair));
        set.extend(mode.retroarch.iter().map(|(k, v)| (k.clone(), v.clone())));
        args = netplay_args(m.role, m.server_ip(), m.port());
    } else {
        let lines = mode.core_options_cfg(m.role, m.server_ip());
        if lines.is_empty() {
            return Err(format!("link mode {}: no core options for the {}", mode.id, m.role.as_str()));
        }
        let folder = options_folder(&dirs.info, &m.core).ok_or_else(|| format!("core {}: no core name in its .info", m.core))?;
        let user = user_options(&dirs.config, &folder, content);
        let path = dirs.runtime.join("link-core-options.opt");
        set.push(("global_core_options".into(), "true".into()));
        set.push(("game_specific_options".into(), "false".into()));
        set.push(("core_options_path".into(), path.to_string_lossy().into_owned()));
        options = Some((path, options_text(&user, &lines)));
    }
    Ok(Plan { how, set, args, options })
}

/// RetroArch's netplay arguments: the center hosts, a member connects to the server.
pub fn netplay_args(role: LinkRole, server: Ipv4Addr, port: u16) -> Vec<String> {
    let mut v = match role {
        LinkRole::Center => vec!["--host".to_string()],
        LinkRole::Member => vec!["--connect".to_string(), server.to_string()],
    };
    v.extend(["--port".to_string(), port.to_string()]);
    v
}

/// The plan into the argv of the RetroArch frontend script: the `--lume-set` pairs right after
/// the script (it reads them before any other argument), RetroArch's own arguments after every
/// `--lume-*` pair of the launcher.
pub fn apply(argv: &mut Vec<String>, plan: &Plan) {
    let sets: Vec<String> = plan.set.iter().flat_map(|(k, v)| ["--lume-set".to_string(), format!("{k}={v}")]).collect();
    argv.splice(1..1, sets);
    let mut i = 1;
    while i + 1 < argv.len() && matches!(argv[i].as_str(), "--lume-set" | "--lume-keep") {
        i += 2;
    }
    argv.splice(i..i, plan.args.iter().cloned());
}

/// The folder of a core's options: the `corename` of its .info, without the " (<label>)" of a
/// `_lume` build (the frontend script's `core_name`). None without a .info.
pub fn options_folder(info_dir: &Path, core: &str) -> Option<String> {
    let text = std::fs::read_to_string(info_dir.join(format!("{core}_libretro.info"))).ok()?;
    let line = text.lines().find(|l| {
        let l = l.trim_start();
        l.starts_with("corename") && l["corename".len()..].trim_start().starts_with('=')
    })?;
    let v = line.split_once('=')?.1.trim().trim_matches('"').to_string();
    let v = match (core.ends_with("_lume"), v.rfind(" (")) {
        (true, Some(i)) if v.ends_with(')') => v[..i].to_string(),
        _ => v,
    };
    (!v.is_empty()).then_some(v)
}

/// The user's options of the core for this content, as RetroArch would pick them: the game's
/// file, else the content folder's, else the core's; empty when there is none.
pub fn user_options(config: &Path, folder: &str, content: &Path) -> String {
    let base = config.join("config").join(folder);
    let stem = content.file_stem().map(|s| s.to_string_lossy().into_owned()).unwrap_or_default();
    let dir = content.parent().and_then(|p| p.file_name()).map(|s| s.to_string_lossy().into_owned()).unwrap_or_default();
    [format!("{stem}.opt"), format!("{dir}.opt"), format!("{folder}.opt")]
        .iter()
        .filter(|n| n.len() > 4)
        .find_map(|n| std::fs::read_to_string(base.join(n)).ok())
        .unwrap_or_default()
}

/// A core options file: `old` without the keys of `lines`, then `lines`.
pub fn options_text(old: &str, lines: &str) -> String {
    let key = |l: &str| l.split_once('=').map(|(k, _)| k.trim().to_string());
    let keys: Vec<String> = lines.lines().filter_map(key).collect();
    let mut out: String = old.lines().filter(|l| key(l).is_none_or(|k| !keys.contains(&k))).map(|l| format!("{l}\n")).collect();
    out.push_str(lines);
    out
}

/// The session's core options file: written before the game, removed when the game ends (Drop
/// covers every way out of the game).
pub struct SessionFile(PathBuf);

impl SessionFile {
    pub fn write(path: &Path, text: &str) -> std::io::Result<SessionFile> {
        if let Some(d) = path.parent() {
            std::fs::create_dir_all(d)?;
        }
        std::fs::write(path, text)?;
        Ok(SessionFile(path.to_path_buf()))
    }
}

impl Drop for SessionFile {
    fn drop(&mut self) {
        let _ = std::fs::remove_file(&self.0);
    }
}

/// The chords and menu items that do not count in a match (D8): Load state, and RetroArch's own
/// menu, whose Quick Menu loads states and restarts the game. Reset has no chord; the menu
/// leaves it out.
pub fn blocked(a: Action) -> bool {
    matches!(a, Action::LoadState | Action::AppMenu)
}

/// The request that ends the match for everyone, to `lume-link` (D15: one JSON line in the FIFO
/// `/run/lume/link/cmd`, in the format frozen with task 3.2, `Request::End`). `invite` is the
/// one of the match (0 when it is no longer known: after a `lost` phase `lume-link` takes any).
pub fn end_request(invite: u32, reason: Reason) -> Request {
    // lume-run ends a match only for these
    let reason = match reason {
        Reason::Quit | Reason::Sleep | Reason::StartFailed | Reason::SaveCopy => reason,
        _ => Reason::Other,
    };
    Request::End { invite, reason }
}

/// `$LUME_RUN/link/cmd`, next to the state file.
pub fn cmd_path() -> PathBuf {
    lume_core::link::cmd_path()
}

/// Sends a request without waiting: no `lume-link` reading the FIFO (or no FIFO) is not an
/// error of the game. False when it did not go.
pub fn send(path: &Path, r: &Request) -> bool {
    lume_core::link::send_to(path, r).is_ok()
}

// ---- task 5.5: the automatic link of the direct cable ----

/// The flag of a game open that links by itself, in lume-run's runtime folder (in RAM): the
/// game's pid and an end of line. `usb-gadget` on the R36S probes the cable for another console
/// only while it exists and that process lives (docs/LUME-LINK.md, "Ligação automática").
pub const AUTO_FLAG: &str = "link-auto";

/// The ways of linking a running game can take without the launcher: RetroArch's netplay over
/// packets (`netpacket`, 5.5) and, since 8.3, the core's own cable set in the running game
/// (`core_options` of a core that reads [`CABLE_FILE`]).
fn links_by_itself(how: &str) -> bool {
    how == "netpacket" || how == "core_options"
}

/// The offer of a game that links by itself: a core with a `netpacket` mode (GBA on `gpsp`) or a
/// `core_options` mode (GB and GBC on `gambatte`, 8.3) for the system (the catalog decides). None
/// for every other game. (The ROM's code and the core's version live in `lume_core::linkmatch`
/// since task 5.2: the launcher makes offers too.)
pub fn auto_offer(catalog: &Catalog, system: &str, core: &str, rom: &Path, info_dir: &Path, title: &str) -> Option<lume_core::link::Offer> {
    // what the format refuses is never sent (an odd system or core id)
    lume_core::linkmatch::offer_of(catalog, system, core, rom, info_dir, title, |m| links_by_itself(&m.how))
}

/// How a game that links by itself starts its automatic match in the running game.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum AutoWay {
    /// RetroArch hosts ([`ask_host`]) or joins ([`Join`]) in the running game (`netpacket`, 5.5,
    /// 5.8), with the standby netplay settings from the start
    Netplay,
    /// the core's own cable, set in the running game through [`CABLE_FILE`] (`core_options`,
    /// gambatte patch 0002, 8.3): the center is its server on `port`, the member its client
    Cable { port: u16 },
}

/// The way of the first mode of the core for the system that links by itself (the same mode
/// [`auto_offer`] offers first). None for every other core.
pub fn auto_way(catalog: &Catalog, system: &str, core: &str) -> Option<AutoWay> {
    let m = catalog.link_modes(system, core).into_iter().find(|m| links_by_itself(&m.how))?;
    Some(if m.how == "netpacket" { AutoWay::Netplay } else { AutoWay::Cable { port: cable_port(m) } })
}

// ---- task 8.3: the GB and GBC cable set in the running game ----

/// The file lume-run writes in its runtime folder (`$XDG_RUNTIME_DIR/lume`) when an automatic
/// match of a `core_options` core begins: one line, `server <ip> <port>` on the center (its link
/// address) or `client <ip> <port>` on the member (the center's server). The core (gambatte patch
/// 0002) reads it while its game uses the serial port and brings that cable up without closing
/// the game; removing it takes the cable away.
pub const CABLE_FILE: &str = "link-cable";

/// The port of the cable when the mode does not name one: the one `link_match.py` and the proxy
/// use for the gambatte cable.
pub const CABLE_PORT: u16 = 56400;

/// The port of a `core_options` mode: the value of its center's core option that ends in
/// `_port` (`gambatte_gb_link_network_port`), else [`CABLE_PORT`].
pub fn cable_port(mode: &LinkMode) -> u16 {
    mode.core_options
        .get(LinkRole::Center.as_str())
        .and_then(|o| o.iter().find(|(k, _)| k.ends_with("_port")).and_then(|(_, v)| v.parse().ok()))
        .filter(|p| *p >= 1024)
        .unwrap_or(CABLE_PORT)
}

/// The line of [`CABLE_FILE`].
pub fn cable_line(role: LinkRole, server: std::net::SocketAddr) -> String {
    let side = if role == LinkRole::Center { "server" } else { "client" };
    format!("{side} {} {}\n", server.ip(), server.port())
}

/// Writes [`CABLE_FILE`] whole (a rename: the core never reads half a line).
pub fn write_cable(runtime: &Path, role: LinkRole, server: std::net::SocketAddr) -> std::io::Result<()> {
    let tmp = runtime.join(format!("{CABLE_FILE}.tmp"));
    std::fs::write(&tmp, cable_line(role, server))?;
    std::fs::rename(&tmp, runtime.join(CABLE_FILE))
}

/// Takes the cable away; true when there was one.
pub fn remove_cable(runtime: &Path) -> bool {
    std::fs::remove_file(runtime.join(CABLE_FILE)).is_ok()
}

/// The `serving` of the console that hosts a match the launcher opened (task 5.2): the launcher
/// opens the host's game in the `starting` phase, with the server of the match at port 0; once the
/// game runs, lume-run says where it serves, and `lume-link` starts the match. None for any other
/// state (a member, a server already up, the match begun).
pub fn serve_request(st: &LinkState, m: &lume_core::linkmatch::MatchInput) -> Option<Request> {
    if m.role != LinkRole::Center || st.phase != Phase::Starting {
        return None;
    }
    let p = st.play.as_ref()?;
    let start = p.start.as_ref()?;
    (start.server.port() == 0 && start.players.first() == Some(&st.me) && start.mode == m.mode).then_some(Request::Serving { invite: p.invite, port: m.port() })
}

/// What the state of `lume-link` asks of a game that links by itself.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum AutoStep {
    /// tell this `lume-link` (a new one: the cable came) that the game is open and links
    Tell,
    /// an automatic match forms: copy the save, say `ready`; the host also hosts in place and
    /// says `serving`. `server`: the host's address on the link (lume-link's start with port
    /// 0), where a cable of the core listens (8.3)
    Prepare { invite: u32, host: bool, server: Option<std::net::IpAddr> },
    /// the match began here, the host: the notice
    Linked { other: String },
    /// the match began and this console connects to the other: join in the running game
    /// ([`Join`], task 5.8), else save a state, close and reopen the game as a member
    Join { invite: u32, server: std::net::SocketAddr, mode: String, other: String },
    /// the match of the host ended (the other left, the cable went)
    Ended(LinkEvent),
}

/// Follows `lume-link` for a game that links by itself, every second; each step comes once.
#[derive(Debug, Default)]
pub struct AutoLink {
    /// the `lume-link` already told
    told: Option<u32>,
    prepared: Option<u32>,
    begun: Option<u32>,
    /// RetroArch hosts already (the toggle would turn it off)
    pub hosting: bool,
    /// the host's watch of its match
    watch: Option<Watch>,
}

impl AutoLink {
    /// A game opened as a member of the match `invite` (the reopen): that match is joined.
    pub fn joined(invite: Option<u32>) -> AutoLink {
        AutoLink { prepared: invite, begun: invite, ..AutoLink::default() }
    }

    pub fn observe(&mut self, st: Option<&LinkState>) -> Vec<AutoStep> {
        let mut out = Vec::new();
        if let Some(w) = self.watch.as_mut() {
            if let Some(ev) = w.observe(st) {
                self.watch = None;
                out.push(AutoStep::Ended(ev));
            }
        }
        let Some(s) = st else {
            self.told = None;
            return out;
        };
        if self.told != Some(s.pid) {
            self.told = Some(s.pid);
            out.push(AutoStep::Tell);
        }
        let Some(p) = s.play.as_ref().filter(|p| p.auto) else { return out };
        let host = |start: &lume_core::link::Start| start.players.first() == Some(&s.me);
        let other = s.others().next().map(|m| m.console.model.to_uppercase()).unwrap_or_default();
        match s.phase {
            Phase::Starting if self.prepared != Some(p.invite) => {
                self.prepared = Some(p.invite);
                let host = p.start.as_ref().is_some_and(host);
                let server = p.start.as_ref().map(|s| s.server.ip()).filter(|ip| host && !ip.is_unspecified());
                out.push(AutoStep::Prepare { invite: p.invite, host, server });
            }
            Phase::Match if self.begun != Some(p.invite) => {
                let Some(start) = p.start.as_ref() else { return out };
                self.begun = Some(p.invite);
                if host(start) {
                    let mut w = Watch::default();
                    w.observe(st);
                    self.watch = Some(w);
                    out.push(AutoStep::Linked { other });
                } else {
                    out.push(AutoStep::Join { invite: p.invite, server: start.server, mode: start.mode.clone(), other });
                }
            }
            _ => {}
        }
        out
    }

    /// The member joined in the running game (task 5.8): it follows the match as the host does,
    /// with the notice of its end and the end sent to `lume-link` when the game closes.
    pub fn joined_here(&mut self, st: Option<&LinkState>) {
        let mut w = Watch::default();
        w.observe(st);
        self.watch = Some(w);
    }

    /// This console is in an automatic match that goes on, hosting it or joined in the running
    /// game (its end goes to `lume-link`).
    pub fn hosting_a_match(&self) -> bool {
        self.watch.is_some()
    }
}

/// The `link=` value of the reopened game: a member of the match at the center's server.
pub fn member_link(server: std::net::SocketAddr, mode: &str) -> String {
    format!("member {server} {mode}")
}

/// The argv of the reopened game: RetroArch's entry slot (`-e`) on `slot`, which loads the state
/// just saved there, before the content (the last argument).
pub fn with_entry_slot(argv: &[String], slot: u32) -> Vec<String> {
    let mut v = argv.to_vec();
    if let Some(i) = v.iter().position(|a| a == "-e").filter(|i| i + 1 < v.len()) {
        v[i + 1] = slot.to_string();
    } else {
        let at = v.len().saturating_sub(1).max(1);
        v.splice(at..at, ["-e".to_string(), slot.to_string()]);
    }
    v
}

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

/// The notice of the host when the automatic match begins.
pub fn linked_notice(lang: &str, other: &str) -> crate::slots::Notice {
    use lume_core::gametext::{text, Text};
    crate::slots::Notice { kind: crate::slots::Kind::Ok, ms: LINK_NOTICE_MS, title: text(lang, Text::LinkLinked, &other_or_console(lang, other)), sub: text(lang, Text::LinkCableOn, ""), pic: None }
}

/// The notice of the console that reopens, before it closes the game.
pub fn reopen_notice(lang: &str, other: &str) -> crate::slots::Notice {
    use lume_core::gametext::{text, Text};
    crate::slots::Notice { kind: crate::slots::Kind::Ok, ms: LINK_NOTICE_MS, title: text(lang, Text::LinkLinking, &other_or_console(lang, other)), sub: text(lang, Text::LinkReopens, ""), pic: None }
}

fn other_or_console(lang: &str, other: &str) -> String {
    match (other.is_empty(), lang) {
        (false, _) => other.to_string(),
        (true, "es") => "consola".into(),
        (true, _) => "console".into(),
    }
}

/// What the state of `lume-link` says during the match.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum LinkEvent {
    /// the cable or the other console went away (the model of the other console)
    Lost(String),
    /// the other console ended the game
    Ended(String),
}

/// Follows the state file during one game; tells each end once.
#[derive(Debug, Default)]
pub struct Watch {
    other: String,
    told: bool,
}

impl Watch {
    /// The state of the moment (None: no `lume-link`, which ends with the link).
    pub fn observe(&mut self, st: Option<&LinkState>) -> Option<LinkEvent> {
        if self.told {
            return None;
        }
        if let Some(m) = st.and_then(|s| s.others().next()) {
            self.other = m.console.model.to_uppercase();
        }
        let ev = match st {
            None => LinkEvent::Lost(self.other.clone()),
            Some(s) => match (s.phase, s.reason) {
                // the match goes on, or has not begun on the other side yet
                (Phase::Match | Phase::Starting | Phase::Invite, _) => return None,
                (Phase::Session, Some(Reason::Quit | Reason::Sleep)) => LinkEvent::Ended(self.other.clone()),
                _ => LinkEvent::Lost(self.other.clone()),
            },
        };
        self.told = true;
        Some(ev)
    }
}

/// How long the notice of a lost link stays (the spec asks for it within 5 s of the cut; it is
/// shown at the next second of lume-run's loop).
pub const LINK_NOTICE_MS: u32 = 5000;

/// The notice of an end of the match seen in the state of `lume-link`.
pub fn event_notice(lang: &str, ev: &LinkEvent) -> crate::slots::Notice {
    use lume_core::gametext::{text, Text};
    let (title, other) = match ev {
        LinkEvent::Lost(o) => (Text::LinkLost, o),
        LinkEvent::Ended(o) => (Text::LinkEnded, o),
    };
    // lume-link gone before it said who the other was: "the console"
    let other = match (other.is_empty(), lang) {
        (false, _) => other.as_str(),
        (true, "es") => "consola",
        (true, _) => "console",
    };
    crate::slots::Notice {
        kind: crate::slots::Kind::Fail,
        ms: LINK_NOTICE_MS,
        title: text(lang, title, other),
        sub: text(lang, Text::LinkGoesOn, ""),
        pic: None,
    }
}

/// The notice of a chord that does not count in a match: "Not in a match", and the action.
pub fn blocked_notice(lang: &str, a: Action, app: &str) -> crate::slots::Notice {
    use lume_core::gametext::{text, Text};
    let what = if a == Action::AppMenu { Text::AppMenu } else { Text::LoadState };
    crate::slots::Notice {
        kind: crate::slots::Kind::Fail,
        ms: crate::slots::FAIL_MS,
        title: text(lang, Text::NotInMatch, ""),
        sub: text(lang, what, app),
        pic: None,
    }
}

// ---- task 5.7: the rules of the first cable test ----

/// The file a core writes while the game waits for a link (the gpsp patch of lume-link 5.7): the
/// core's pid and an end of line, in lume-run's runtime folder (`$XDG_RUNTIME_DIR/lume`), written
/// when the game switches the serial port to multiplayer mode and removed when it leaves it or
/// the core unloads. An older core never writes it: its game is never probed for.
pub const WANT_FLAG: &str = "link-want";

/// How long [`AUTO_FLAG`] stays after the core took [`WANT_FLAG`] away: a game that leaves the
/// multiplayer mode for a moment (between two screens of its link menu) keeps the probes going.
pub const WANT_GRACE: std::time::Duration = std::time::Duration::from_secs(10);

/// The core says the game waits for a link: [`WANT_FLAG`] holds the pid of a living process (a
/// file a crashed core left does not count).
pub fn link_wanted(runtime: &Path) -> bool {
    let Ok(s) = std::fs::read_to_string(runtime.join(WANT_FLAG)) else { return false };
    let Ok(pid) = s.trim().parse::<libc::pid_t>() else { return false };
    pid > 0 && (unsafe { libc::kill(pid, 0) } == 0 || std::io::Error::last_os_error().raw_os_error() == Some(libc::EPERM))
}

/// [`AUTO_FLAG`] of a game that links by itself (5.7): there only while the game waits for a
/// link (its core's [`WANT_FLAG`], [`WANT_GRACE`] after it goes) or an automatic match this
/// console hosts goes on (taking the flag away then would end the link under the match).
#[derive(Debug)]
pub struct AutoFlag {
    on: bool,
    last_want: Option<std::time::Instant>,
    grace: std::time::Duration,
}

impl AutoFlag {
    /// `grace`: [`WANT_GRACE`] (the tests make it short)
    pub fn new(grace: std::time::Duration) -> AutoFlag {
        AutoFlag { on: false, last_want: None, grace }
    }

    /// Some(true): write the flag (again, when it is not `there`); Some(false): remove it; None:
    /// nothing to do.
    pub fn step(&mut self, wanted: bool, in_match: bool, there: bool, now: std::time::Instant) -> Option<bool> {
        if wanted || in_match {
            self.last_want = Some(now);
        }
        let want = self.last_want.is_some_and(|t| now.saturating_duration_since(t) < self.grace);
        if want && (!self.on || !there) {
            self.on = true;
            return Some(true);
        }
        if !want && self.on {
            self.on = false;
            self.last_want = None;
            return Some(false);
        }
        None
    }
}

/// This console is in a multiplayer match now: a game the launch file opened as a match whose
/// end has not been seen (any mode), or an automatic match it hosts.
pub fn in_match(launched: Option<&Watch>, auto: Option<&AutoLink>) -> bool {
    launched.is_some_and(|w| !w.told) || auto.is_some_and(AutoLink::hosting_a_match)
}

/// The performance mode of a match (5.7, the user's rule of 2026-12-21): `match on` to the power
/// service when a match begins in the running game, `match off` when it ends there. Each change
/// once. The `end` of the game clears it in the service too.
#[derive(Debug, Default)]
pub struct MatchPower {
    on: bool,
}

impl MatchPower {
    pub fn step(&mut self, in_match: bool) -> Option<bool> {
        (self.on != in_match).then(|| {
            self.on = in_match;
            in_match
        })
    }
}

// ---- P-150: a console without the game in a single-pak start ----

/// The folder of this run's saves of a console without the game, in lume-run's runtime folder (in
/// RAM): RetroArch names the save of a game-less core after the core, and the program the BIOS
/// received has no cartridge to save to; whatever lands there goes with the game.
pub const NO_GAME_DIR: &str = "single-pak";

/// The file lume-run leaves for the launcher when it did not open a game it was asked to (one
/// word and an end of line: `no_bios`); the launcher shows its sheet and removes the file.
pub const NOTICE_FILE: &str = "link-notice";

/// The start of the error of [`no_game_plan`] for a missing BIOS (the launcher's sheet).
pub const NO_BIOS: &str = "no BIOS";

/// The settings of a game-less start (P-150): a launch with no content (`path=` empty) in a mode
/// where only the host has the game, this console a member. The saves and states of the run go to
/// [`NO_GAME_DIR`], and RetroArch neither loads nor writes an automatic state. None for every
/// other launch; an error when the start cannot work: the host without the game, or a BIOS file
/// of the mode missing in `bios_dir` (the core would refuse: its free BIOS has no multiboot).
pub fn no_game_plan(m: &MatchInput, mode: &LinkMode, path: &str, bios_dir: &Path, runtime: &Path) -> Result<Option<Vec<(String, String)>>, String> {
    if !path.is_empty() {
        return Ok(None);
    }
    if !mode.host_only() {
        return Err(format!("link mode {} needs the game on every console", mode.id));
    }
    if m.role == LinkRole::Center {
        return Err(format!("the host of a {} match needs the game", mode.id));
    }
    let missing = mode.missing_bios(bios_dir);
    if !missing.is_empty() {
        return Err(format!("{NO_BIOS}: {} missing in {}", missing.join(", "), bios_dir.display()));
    }
    let dir = runtime.join(NO_GAME_DIR).to_string_lossy().into_owned();
    Ok(Some(vec![
        ("savefile_directory".into(), dir.clone()),
        ("savestate_directory".into(), dir),
        ("savestate_auto_save".into(), "false".into()),
        ("savestate_auto_load".into(), "false".into()),
    ]))
}

/// The folder of [`NO_GAME_DIR`] made empty for a run (a crash may have left an old one).
pub fn fresh_no_game_dir(runtime: &Path) -> std::io::Result<PathBuf> {
    let d = runtime.join(NO_GAME_DIR);
    let _ = std::fs::remove_dir_all(&d);
    std::fs::create_dir_all(&d)?;
    Ok(d)
}

/// The launcher's sheet of a game-less start refused for the BIOS ([`NOTICE_FILE`]).
pub fn write_notice(runtime: &Path, word: &str) -> std::io::Result<()> {
    lume_core::atomic::write(&runtime.join(NOTICE_FILE), format!("{word}\n").as_bytes())
}

/// The match of a launch: its mode in the catalog and its plan. Errors leave the game alone.
pub fn prepare(m: &MatchInput, catalog: &Catalog, content: &Path, dirs: &OptionsDirs) -> Result<Plan, String> {
    let mode = m.link_mode(catalog).ok_or_else(|| format!("core {} has no link mode {} for {}", m.core, m.mode, m.system))?;
    plan(m, mode, content, dirs)
}

#[cfg(test)]
mod tests {
    use super::*;

    fn repo() -> PathBuf {
        Path::new(env!("CARGO_MANIFEST_DIR")).join("../..")
    }

    fn catalog() -> Catalog {
        Catalog::load(&repo().join("aports/lume-games/files/usr/share/lume/systems.json")).unwrap()
    }

    fn tmp(name: &str) -> lume_core::testdir::TestDir {
        lume_core::testdir::TestDir::create(&format!("lume-linkrun-{name}"))
    }

    fn dirs(d: &Path) -> OptionsDirs {
        OptionsDirs { config: d.join("retroarch"), info: d.join("info"), runtime: d.join("run") }
    }

    fn input(v: &str, system: &str, core: &str) -> MatchInput {
        MatchInput::from_launch(v, system, core, "a.x").unwrap()
    }

    fn launcher_argv() -> Vec<String> {
        ["/usr/libexec/lume/frontends/retroarch", "--lume-set", "aspect_ratio_index=22", "--lume-keep", "state_slot",
         "-e", "3", "-L", "/usr/lib/libretro/c_libretro.so", "/storage/roms/snes/a.sfc"]
            .map(String::from)
            .into()
    }

    #[test]
    fn a_two_pad_match_hosts_and_connects_with_its_settings() {
        let d = tmp("pads");
        let cat = catalog();
        let rom = Path::new("/storage/roms/snes/a.sfc");
        let center = prepare(&input("center 10.55.237.17:55435 pads", "snes", "snes9x2005_plus_lume"), &cat, rom, &dirs(&d)).unwrap();
        assert_eq!(center.how, How::Input);
        assert_eq!(center.args, ["--host", "--port", "55435"]);
        let member = prepare(&input("member 10.55.8.214:55435 pads", "snes", "snes9x2005_plus_lume"), &cat, rom, &dirs(&d)).unwrap();
        assert_eq!(member.args, ["--connect", "10.55.8.214", "--port", "55435"]);
        for p in [&center, &member] {
            let has = |k: &str, v: &str| p.set.iter().any(|(a, b)| a == k && b == v);
            // announced to nobody, no pause (2.4, D8), and the mode's latency (11.1)
            assert!(has("netplay_public_announce", "false") && has("netplay_nat_traversal", "false"));
            assert!(has("netplay_allow_pausing", "false") && has("netplay_use_mitm_server", "false"));
            assert!(has("netplay_input_latency_frames_min", "1") && has("run_ahead_enabled", "false"));
            // no hotkey loads a state, resets or runs fast
            for k in ["input_load_state", "input_reset", "input_toggle_fast_forward", "input_hold_fast_forward"] {
                assert!(has(k, "nul") && has(&format!("{k}_btn"), "nul"), "{k}");
            }
            assert!(p.options.is_none());
        }
        let _ = std::fs::remove_dir_all(&d);
    }

    #[test]
    fn a_console_without_the_game_connects_with_its_saves_in_ram_and_needs_the_bios() {
        // P-150: the GBA single-pak start, this console a member with no content
        let d = tmp("nogame");
        let cat = catalog();
        let m = MatchInput::from_launch("member 10.55.8.214:55435 single-pak", "gba", "gpsp_lume", "").unwrap();
        let mode = m.link_mode(&cat).unwrap();
        let bios = d.join("bios");
        std::fs::create_dir_all(&bios).unwrap();
        // no BIOS: refused, with the file named
        let e = no_game_plan(&m, mode, "", &bios, &d.join("run")).unwrap_err();
        assert!(e.contains("gba_bios.bin"), "{e}");
        std::fs::write(bios.join("gba_bios.bin"), [0u8; 16]).unwrap();
        let set = no_game_plan(&m, mode, "", &bios, &d.join("run")).unwrap().unwrap();
        let ram = d.join("run").join(NO_GAME_DIR).display().to_string();
        assert_eq!(set, [("savefile_directory".to_string(), ram.clone()), ("savestate_directory".into(), ram), ("savestate_auto_save".into(), "false".into()), ("savestate_auto_load".into(), "false".into())]);
        // the netplay of the match: the client of the host, as any member
        let p = prepare(&m, &cat, Path::new(""), &dirs(&d)).unwrap();
        assert_eq!(p.args, ["--connect", "10.55.8.214", "--port", "55435"]);
        let mut argv: Vec<String> = ["/usr/libexec/lume/frontends/retroarch", "--lume-set", "state_slot=0", "-L", "/usr/lib/libretro/gpsp_lume_libretro.so"].map(String::from).into();
        apply(&mut argv, &p);
        assert_eq!(argv[argv.len() - 6..], ["--connect", "10.55.8.214", "--port", "55435", "-L", "/usr/lib/libretro/gpsp_lume_libretro.so"], "no content after the core");
        // a launch with content is not this case; the host, or a mode needing the game, without it
        assert_eq!(no_game_plan(&m, mode, "a.gba", &bios, &d), Ok(None));
        let host = MatchInput::from_launch("center 10.55.237.17:55435 single-pak", "gba", "gpsp_lume", "").unwrap();
        assert!(no_game_plan(&host, mode, "", &bios, &d).unwrap_err().contains("needs the game"));
        let cable = MatchInput::from_launch("member 10.55.8.214:55435 cable", "gba", "gpsp_lume", "").unwrap();
        assert!(no_game_plan(&cable, cable.link_mode(&cat).unwrap(), "", &bios, &d).unwrap_err().contains("every console"));
        // the saves folder starts empty and the notice is one word
        let dir = fresh_no_game_dir(&d.join("run")).unwrap();
        std::fs::write(dir.join("old.srm"), b"x").unwrap();
        assert_eq!(std::fs::read_dir(fresh_no_game_dir(&d.join("run")).unwrap()).unwrap().count(), 0);
        write_notice(&d.join("run"), "no_bios").unwrap();
        assert_eq!(std::fs::read_to_string(d.join("run").join(NOTICE_FILE)).unwrap(), "no_bios\n");
        let _ = std::fs::remove_dir_all(&d);
    }

    #[test]
    fn the_settings_go_first_and_the_netplay_after_the_launchers() {
        let d = tmp("argv");
        let p = prepare(&input("member 10.55.8.214:55435 pads", "snes", "snes9x2005_plus_lume"), &catalog(), Path::new("/r/snes/a.sfc"), &dirs(&d)).unwrap();
        let mut argv = launcher_argv();
        apply(&mut argv, &p);
        assert_eq!(argv[0], "/usr/libexec/lume/frontends/retroarch");
        // every --lume-* pair before anything else, then RetroArch's netplay, then the rest
        let first_other = argv.iter().skip(1).step_by(2).position(|a| !a.starts_with("--lume-")).unwrap() * 2 + 1;
        assert_eq!(&argv[first_other..first_other + 4], ["--connect", "10.55.8.214", "--port", "55435"]);
        assert_eq!(&argv[first_other + 4..], ["-e", "3", "-L", "/usr/lib/libretro/c_libretro.so", "/storage/roms/snes/a.sfc"]);
        assert!(argv.contains(&"input_load_state=nul".to_string()) && argv.contains(&"aspect_ratio_index=22".to_string()));
        assert_eq!(argv.iter().filter(|a| *a == "--lume-set").count(), p.set.len() + 1);
        let _ = std::fs::remove_dir_all(&d);
    }

    #[test]
    fn the_gb_cable_gets_its_options_in_a_file_of_the_session() {
        let d = tmp("cable");
        let dirs = dirs(&d);
        std::fs::create_dir_all(&dirs.info).unwrap();
        std::fs::write(dirs.info.join("gambatte_lume_libretro.info"), "display_name = \"x\"\ncorename = \"Gambatte (lume)\"\n").unwrap();
        let opts = dirs.config.join("config/Gambatte");
        std::fs::create_dir_all(&opts).unwrap();
        let user = "gambatte_gb_colorization = \"auto\"\ngambatte_gb_link_mode = \"Not Connected\"\ngambatte_up_down_allowed = \"disabled\"\n";
        std::fs::write(opts.join("Gambatte.opt"), user).unwrap();
        let rom = Path::new("/storage/roms/gb/Game (USA).gb");
        let m = input("member 10.55.8.214:56400 cable", "gb", "gambatte_lume");
        let p = prepare(&m, &catalog(), rom, &dirs).unwrap();
        assert_eq!(p.how, How::CoreOptions);
        assert!(p.args.is_empty(), "no netplay: the core's own cable");
        let (path, text) = p.options.clone().unwrap();
        assert_eq!(path, dirs.runtime.join("link-core-options.opt"));
        // the user's options stay, the link ones of the role replace theirs
        assert!(text.starts_with("gambatte_gb_colorization = \"auto\"\ngambatte_up_down_allowed = \"disabled\"\n"), "{text}");
        assert!(text.contains("gambatte_gb_link_mode = \"Network Client\"\n") && !text.contains("Not Connected"));
        assert!(text.contains("gambatte_gb_link_network_server_ip_12 = \"4\"\n"));
        let has = |k: &str, v: &str| p.set.iter().any(|(a, b)| a == k && b == v);
        assert!(has("global_core_options", "true") && has("game_specific_options", "false"));
        assert!(has("core_options_path", &path.to_string_lossy()));
        assert!(!has("netplay_public_announce", "false"), "no netplay setting for the core's cable");
        assert!(has("input_load_state", "nul"));
        // the session file lives as long as the game; the user's file is byte for byte the same
        let before = std::fs::read(opts.join("Gambatte.opt")).unwrap();
        {
            let _f = SessionFile::write(&path, &text).unwrap();
            assert_eq!(std::fs::read_to_string(&path).unwrap(), text);
        }
        assert!(!path.exists(), "gone with the game");
        assert_eq!(std::fs::read(opts.join("Gambatte.opt")).unwrap(), before);
        // a game file of the user wins over the core's, as in RetroArch
        std::fs::write(opts.join("Game (USA).opt"), "gambatte_gb_colorization = \"off\"\n").unwrap();
        let (_, text) = prepare(&m, &catalog(), rom, &dirs).unwrap().options.unwrap();
        assert!(text.starts_with("gambatte_gb_colorization = \"off\"\n"));
        // the center serves on its own address
        let (_, text) = prepare(&input("center 10.55.237.17:56400 cable", "gb", "gambatte_lume"), &catalog(), rom, &dirs).unwrap().options.unwrap();
        assert!(text.contains("gambatte_gb_link_mode = \"Network Server\"\n"));
        let _ = std::fs::remove_dir_all(&d);
    }

    #[test]
    fn a_mode_the_image_lacks_leaves_the_game_alone() {
        let d = tmp("nomode");
        let e = prepare(&input("center 10.55.237.17:55435 pads", "gb", "gambatte_lume"), &catalog(), Path::new("/r/gb/a.gb"), &dirs(&d)).unwrap_err();
        assert!(e.contains("no link mode pads"), "{e}");
        // the cable without its .info: the options folder is unknown
        let e = prepare(&input("center 10.55.237.17:56400 cable", "gb", "gambatte_lume"), &catalog(), Path::new("/r/gb/a.gb"), &dirs(&d)).unwrap_err();
        assert!(e.contains("no core name"), "{e}");
        let _ = std::fs::remove_dir_all(&d);
    }

    #[test]
    fn the_options_folder_follows_the_frontend_script() {
        let d = tmp("info");
        std::fs::write(d.join("gambatte_lume_libretro.info"), "corename = \"Gambatte (lume)\"\n").unwrap();
        std::fs::write(d.join("genesis_plus_gx_libretro.info"), "corename=\"Genesis Plus GX\"\n").unwrap();
        std::fs::write(d.join("odd_libretro.info"), "corename_extra = \"x\"\n").unwrap();
        assert_eq!(options_folder(&d, "gambatte_lume").as_deref(), Some("Gambatte"));
        assert_eq!(options_folder(&d, "genesis_plus_gx").as_deref(), Some("Genesis Plus GX"));
        assert_eq!(options_folder(&d, "odd"), None);
        assert_eq!(options_folder(&d, "none"), None);
        let _ = std::fs::remove_dir_all(&d);
    }

    #[test]
    fn options_text_replaces_only_the_link_keys() {
        assert_eq!(options_text("", "a = \"1\"\n"), "a = \"1\"\n");
        assert_eq!(options_text("a = \"0\"\n# note\nb = \"2\"", "a = \"1\"\n"), "# note\nb = \"2\"\na = \"1\"\n");
    }

    #[test]
    fn load_state_and_the_app_menu_do_not_count_in_a_match() {
        assert!(blocked(Action::LoadState) && blocked(Action::AppMenu));
        for a in [Action::SaveState, Action::Screenshot, Action::Hud, Action::Quit, Action::SlotNext, Action::SlotPrev] {
            assert!(!blocked(a), "{a:?}");
        }
    }

    #[test]
    fn the_end_request_names_the_reason() {
        // the frozen request of lume-link (3.2), with the match's invitation
        assert_eq!(end_request(3, Reason::Quit).encode().unwrap(), "{\"v\":1,\"req\":\"end\",\"invite\":3,\"reason\":\"quit\"}\n");
        assert_eq!(end_request(3, Reason::Sleep).encode().unwrap(), "{\"v\":1,\"req\":\"end\",\"invite\":3,\"reason\":\"sleep\"}\n");
        assert_eq!(end_request(3, Reason::LinkLost), Request::End { invite: 3, reason: Reason::Other });
        // no lume-link: nothing waits, nothing fails
        let d = tmp("cmd");
        assert!(!send(&d.join("cmd"), &end_request(3, Reason::Quit)));
        let _ = std::fs::remove_dir_all(&d);
    }

    // ---- 5.5 ----

    fn auto_state(phase: Phase, me: u8, players: Option<(&[u8], &str)>) -> LinkState {
        use lume_core::link::{Console, Member, Mode, Offer, Play, Start};
        let c = |m: &str| Console { name: format!("Lume {m}"), model: m.into(), build: "1".into(), arch: String::new() };
        let offer = Offer { system: "gba".into(), core: "gpsp_lume".into(), core_version: "1".into(), modes: vec![Mode { id: "wireless".into(), max: 2 }], game: "ABCD".into(), title: "T".into(), no_game: false };
        let start = players.map(|(p, server)| Start { mode: "wireless".into(), players: p.to_vec(), server: server.parse().unwrap() });
        LinkState {
            me,
            pid: 40,
            session: "s".into(),
            members: vec![Member { n: 1, console: c("r36s") }, Member { n: 2, console: c("ga36") }],
            play: Some(Play { invite: 33554433, from: 2, offer, start, auto: true }),
            ..LinkState::new(phase)
        }
    }

    #[test]
    fn the_center_prepares_hosts_in_place_and_tells_the_end() {
        let mut a = AutoLink::default();
        // no lume-link: nothing; a new one: told once
        assert!(a.observe(None).is_empty());
        let session = LinkState { play: None, ..auto_state(Phase::Session, 1, None) };
        assert_eq!(a.observe(Some(&session)), [AutoStep::Tell]);
        assert!(a.observe(Some(&session)).is_empty());
        // the match forms: the center has the mode and port 0, it hosts
        let starting = auto_state(Phase::Starting, 1, Some((&[1, 2], "10.55.0.202:0")));
        let link_ip = Some("10.55.0.202".parse().unwrap());
        assert_eq!(a.observe(Some(&starting)), [AutoStep::Prepare { invite: 33554433, host: true, server: link_ip }]);
        assert!(a.observe(Some(&starting)).is_empty(), "once");
        let m = auto_state(Phase::Match, 1, Some((&[1, 2], "10.55.0.202:55435")));
        assert_eq!(a.observe(Some(&m)), [AutoStep::Linked { other: "GA36".into() }]);
        assert!(a.hosting_a_match());
        assert!(a.observe(Some(&m)).is_empty());
        // the cable goes: lume-link stops, the notice once, and a new lume-link is told again
        assert_eq!(a.observe(None), [AutoStep::Ended(LinkEvent::Lost("GA36".into()))]);
        assert!(!a.hosting_a_match());
        assert_eq!(a.observe(Some(&session)), [AutoStep::Tell]);
        // a play that is not automatic is the launcher's business
        let mut plain = auto_state(Phase::Starting, 1, Some((&[1, 2], "10.55.0.202:0")));
        plain.play.as_mut().unwrap().auto = false;
        plain.pid = 41;
        assert_eq!(AutoLink::default().observe(Some(&plain)), [AutoStep::Tell]);
    }

    #[test]
    fn the_member_prepares_then_reopens_as_a_member_of_the_match() {
        let mut a = AutoLink::default();
        let starting = auto_state(Phase::Starting, 2, None);
        assert_eq!(a.observe(Some(&starting)), [AutoStep::Tell, AutoStep::Prepare { invite: 33554433, host: false, server: None }]);
        let m = auto_state(Phase::Match, 2, Some((&[1, 2], "10.55.0.202:55435")));
        let server: std::net::SocketAddr = "10.55.0.202:55435".parse().unwrap();
        assert_eq!(a.observe(Some(&m)), [AutoStep::Join { invite: 33554433, server, mode: "wireless".into(), other: "R36S".into() }]);
        assert!(a.observe(Some(&m)).is_empty(), "one join per match");
        // joined in the running game: it follows the match as the host does
        assert!(!a.hosting_a_match());
        a.joined_here(Some(&m));
        assert!(a.hosting_a_match());
        assert_eq!(a.observe(None), [AutoStep::Ended(LinkEvent::Lost("R36S".into()))]);
        // the reopened game is in that match: it never reopens for it again
        assert_eq!(AutoLink::joined(Some(33554433)).observe(Some(&m)), [AutoStep::Tell]);
        assert_eq!(member_link(server, "wireless"), "member 10.55.0.202:55435 wireless");
        let launch = lume_core::linkmatch::MatchInput::from_launch(&member_link(server, "wireless"), "gba", "gpsp_lume", "a.gba").unwrap();
        assert_eq!((launch.role, launch.port()), (LinkRole::Member, 55435));
    }

    #[test]
    fn the_reopened_game_loads_the_saved_slot() {
        let a = |v: &[&str]| v.iter().map(|s| s.to_string()).collect::<Vec<_>>();
        assert_eq!(with_entry_slot(&a(&["ra", "--lume-set", "x=1", "-e", "3", "-L", "c.so", "/r/a.gba"]), 5), a(&["ra", "--lume-set", "x=1", "-e", "5", "-L", "c.so", "/r/a.gba"]));
        assert_eq!(with_entry_slot(&a(&["ra", "-L", "c.so", "/r/a.gba"]), 0), a(&["ra", "-L", "c.so", "-e", "0", "/r/a.gba"]));
        assert_eq!(slots_start(&with_entry_slot(&a(&["ra", "/r/a.gba"]), 2)), 2);
    }

    fn slots_start(argv: &[String]) -> u32 {
        crate::slots::start_slot(argv)
    }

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

    #[test]
    fn only_a_core_with_a_netpacket_mode_links_by_itself() {
        let d = tmp("offer");
        let cat = d.join("systems.json");
        std::fs::write(&cat, r#"{"schema":3,"systems":[],"cores":{
            "pk":{"package":"p","file":"pk_libretro.so","link":[{"id":"wireless","max":4,"how":"netpacket","same":["core_version"]}]},
            "pads":{"package":"q","file":"q_libretro.so","link":[{"id":"pads","max":2,"how":"input","same":["core_version","game"]}]}}}"#).unwrap();
        let cat = Catalog::load(&cat).unwrap();
        std::fs::write(d.join("pk_libretro.info"), "display_name = \"x\"\ndisplay_version = \"0.91 (abc)\"\n").unwrap();
        let mut rom = vec![0u8; 0xC0];
        rom[0xAC..0xB0].copy_from_slice(b"BPEE");
        std::fs::write(d.join("a.gba"), &rom).unwrap();
        let o = auto_offer(&cat, "gba", "pk", &d.join("a.gba"), &d, "A Game").unwrap();
        assert_eq!((o.core_version.as_str(), o.game.as_str(), o.title.as_str()), ("0.91--abc-", "BPEE", "A Game"));
        assert_eq!(o.modes, [lume_core::link::Mode { id: "wireless".into(), max: 4 }]);
        // a packed ROM, no .info: still an offer
        let o = auto_offer(&cat, "gba", "pk", &d.join("a.zip"), &d.join("none"), "").unwrap();
        assert_eq!((o.core_version.as_str(), o.game.as_str(), o.title.as_str()), ("unknown", "unknown", "gba"));
        assert!(auto_offer(&cat, "snes", "pads", &d.join("a.gba"), &d, "x").is_none(), "input sync is not automatic");
        assert!(auto_offer(&cat, "gba", "none", &d.join("a.gba"), &d, "x").is_none());
        assert_eq!(auto_way(&cat, "gba", "pk"), Some(AutoWay::Netplay));
        assert_eq!(auto_way(&cat, "snes", "pads"), None);
        let _ = std::fs::remove_dir_all(&d);
    }

    #[test]
    fn the_gb_cable_links_by_itself_through_the_cable_file() {
        // 8.3: the image's gambatte_lume, a `core_options` mode, links by itself on port 56400
        let cat = catalog();
        let d = tmp("gb-offer");
        let o = auto_offer(&cat, "gbc", "gambatte_lume", &d.join("a.gbc"), &d, "A").expect("a GBC game links by itself");
        assert_eq!(o.modes, [lume_core::link::Mode { id: "cable".into(), max: 2 }]);
        assert!(auto_offer(&cat, "gb", "gambatte_lume", &d.join("a.gb"), &d, "A").is_some());
        assert_eq!(auto_way(&cat, "gb", "gambatte_lume"), Some(AutoWay::Cable { port: 56400 }));
        assert_eq!(auto_way(&cat, "gba", "gpsp_lume"), Some(AutoWay::Netplay));
        // a mode without a port option: the default port
        let mode = LinkMode { id: "c".into(), max: 2, how: "core_options".into(), same: Vec::new(), systems: Vec::new(), retroarch: Default::default(), core_options: Default::default(), content: "all".into(), bios: Vec::new() };
        assert_eq!(cable_port(&mode), CABLE_PORT);
        // the line the core reads, written whole and taken away
        let server: std::net::SocketAddr = "10.55.237.17:56400".parse().unwrap();
        assert_eq!(cable_line(LinkRole::Center, server), "server 10.55.237.17 56400\n");
        assert_eq!(cable_line(LinkRole::Member, server), "client 10.55.237.17 56400\n");
        write_cable(&d, LinkRole::Member, server).unwrap();
        assert_eq!(std::fs::read_to_string(d.join(CABLE_FILE)).unwrap(), "client 10.55.237.17 56400\n");
        assert!(!d.join(format!("{CABLE_FILE}.tmp")).exists());
        assert!(remove_cable(&d));
        assert!(!remove_cable(&d), "nothing to take away");
        let _ = std::fs::remove_dir_all(&d);
    }

    #[test]
    fn the_notices_of_the_automatic_link() {
        assert_eq!(linked_notice("pt", "GA36").line(), "note ok 5000 Ligado ao GA36|Cabo link conectado|");
        assert_eq!(reopen_notice("en", "R36S").line(), "note ok 5000 Linking with the R36S|Reopening where you were|");
        assert_eq!(reopen_notice("es", "").title, "Conectando a la consola");
    }

    fn state(phase: Phase, reason: Option<Reason>) -> LinkState {
        use lume_core::link::{Console, Member};
        let c = |m: &str| Console { name: format!("Lume {m}"), model: m.into(), build: "1".into(), arch: String::new() };
        LinkState {
            me: 1,
            session: "s".into(),
            members: vec![Member { n: 1, console: c("r36s") }, Member { n: 2, console: c("ga36") }],
            reason,
            ..LinkState::new(phase)
        }
    }

    #[test]
    fn the_host_of_a_match_the_launcher_opened_says_where_it_serves() {
        use lume_core::link::{Mode, Offer, Play, Start};
        let offer = Offer { system: "snes".into(), core: "c".into(), core_version: "1".into(), modes: vec![Mode { id: "pads".into(), max: 2 }], game: "unknown".into(), title: "T".into(), no_game: false };
        let starting = |server: &str, players: Vec<u8>| LinkState {
            play: Some(Play { invite: 9, from: 2, offer: offer.clone(), start: Some(Start { mode: "pads".into(), players, server: server.parse().unwrap() }), auto: false }),
            ..state(Phase::Starting, None)
        };
        let center = MatchInput::from_launch("center 10.55.237.17:55435 pads", "snes", "c", "a.sfc").unwrap();
        assert_eq!(serve_request(&starting("10.55.237.17:0", vec![1, 2]), &center), Some(Request::Serving { invite: 9, port: 55435 }));
        // already serving, the match begun, another host, a member, another mode: nothing
        assert_eq!(serve_request(&starting("10.55.237.17:55435", vec![1, 2]), &center), None);
        assert_eq!(serve_request(&LinkState { phase: Phase::Match, ..starting("10.55.237.17:0", vec![1, 2]) }, &center), None);
        assert_eq!(serve_request(&starting("10.55.237.17:0", vec![2, 1]), &center), None);
        let member = MatchInput::from_launch("member 10.55.237.17:55435 pads", "snes", "c", "a.sfc").unwrap();
        assert_eq!(serve_request(&starting("10.55.237.17:0", vec![1, 2]), &member), None);
        let other = MatchInput::from_launch("center 10.55.237.17:55435 cable", "snes", "c", "a.sfc").unwrap();
        assert_eq!(serve_request(&starting("10.55.237.17:0", vec![1, 2]), &other), None);
    }

    #[test]
    fn the_watch_tells_each_end_once() {
        let mut w = Watch::default();
        assert_eq!(w.observe(Some(&state(Phase::Match, None))), None);
        assert_eq!(w.observe(Some(&state(Phase::Lost, Some(Reason::LinkLost)))), Some(LinkEvent::Lost("GA36".into())));
        assert_eq!(w.observe(None), None, "told once");
        let mut w = Watch::default();
        w.observe(Some(&state(Phase::Match, None)));
        assert_eq!(w.observe(Some(&state(Phase::Session, Some(Reason::Quit)))), Some(LinkEvent::Ended("GA36".into())));
        // lume-link gone with the cable
        let mut w = Watch::default();
        w.observe(Some(&state(Phase::Match, None)));
        assert_eq!(w.observe(None), Some(LinkEvent::Lost("GA36".into())));
        // back to the search: the cable went away
        let mut w = Watch::default();
        assert_eq!(w.observe(Some(&state(Phase::Search, None))), Some(LinkEvent::Lost("GA36".into())));
        // lume-link gone before it said who the other was
        let mut w = Watch::default();
        assert_eq!(w.observe(None), Some(LinkEvent::Lost(String::new())));
    }

    #[test]
    fn the_notices_of_the_prototype() {
        let n = event_notice("pt", &LinkEvent::Lost("GA36".into()));
        assert_eq!(n.line(), "note fail 5000 O GA36 desconectou|O jogo continua só aqui|");
        let n = event_notice("es", &LinkEvent::Ended("R36S".into()));
        assert_eq!((n.title.as_str(), n.sub.as_str()), ("La R36S salió del juego", "El juego sigue aquí"));
        // lume-link died before saying who the other was
        assert_eq!(event_notice("en", &LinkEvent::Lost(String::new())).title, "The console disconnected");
        assert_eq!(event_notice("es", &LinkEvent::Lost(String::new())).title, "La consola se desconectó");
        let n = blocked_notice("pt", Action::LoadState, "RetroArch");
        assert_eq!(n.line(), "note fail 3000 Não vale na partida|Carregar estado|");
        assert_eq!(blocked_notice("en", Action::AppMenu, "RetroArch").sub, "RetroArch menu");
    }

    // ---- 5.7 ----

    #[test]
    fn the_core_says_when_the_game_waits_for_a_link() {
        let d = tmp("want");
        assert!(!link_wanted(&d), "no file: an older core, or the game is not in its link menu");
        std::fs::write(d.join(WANT_FLAG), format!("{}\n", std::process::id())).unwrap();
        assert!(link_wanted(&d));
        // a file a crashed core left, or garbage
        std::fs::write(d.join(WANT_FLAG), "999999999\n").unwrap();
        assert!(!link_wanted(&d));
        std::fs::write(d.join(WANT_FLAG), "x\n").unwrap();
        assert!(!link_wanted(&d));
        let _ = std::fs::remove_dir_all(&d);
    }

    #[test]
    fn the_auto_flag_follows_the_link_menu_and_the_match() {
        let t0 = std::time::Instant::now();
        let at = |s: u64| t0 + std::time::Duration::from_secs(s);
        let mut f = AutoFlag::new(WANT_GRACE);
        // a GBA game open, not in its link menu: no flag, no probe
        assert_eq!(f.step(false, false, false, at(0)), None);
        // the game enters its link menu: the flag, once
        assert_eq!(f.step(true, false, false, at(1)), Some(true));
        assert_eq!(f.step(true, false, true, at(2)), None);
        // removed by someone else: written again
        assert_eq!(f.step(true, false, false, at(3)), Some(true));
        // the menu left for a moment: kept for the grace
        assert_eq!(f.step(false, false, true, at(5)), None);
        assert_eq!(f.step(true, false, true, at(6)), None);
        // a match it found goes on with the game out of the menu: kept
        assert_eq!(f.step(false, true, true, at(30)), None);
        assert_eq!(f.step(false, true, true, at(60)), None);
        // the match over and the menu left: gone after the grace, once
        assert_eq!(f.step(false, false, true, at(65)), None);
        assert_eq!(f.step(false, false, true, at(71)), Some(false));
        assert_eq!(f.step(false, false, false, at(72)), None);
        // back in the menu
        assert_eq!(f.step(true, false, false, at(80)), Some(true));
    }

    #[test]
    fn every_match_runs_in_the_performance_mode_while_it_lasts() {
        let mut p = MatchPower::default();
        // a game alone
        assert!(!in_match(None, None));
        assert_eq!(p.step(false), None);
        // a game the launcher opened as a match (any mode): on at once, until its end is seen
        let mut w = Watch::default();
        assert!(in_match(Some(&w), None));
        assert_eq!(p.step(true), Some(true));
        assert_eq!(p.step(true), None, "once");
        w.observe(Some(&state(Phase::Match, None)));
        assert!(in_match(Some(&w), None));
        w.observe(Some(&state(Phase::Lost, Some(Reason::LinkLost))));
        assert!(!in_match(Some(&w), None), "the game goes on alone");
        assert_eq!(p.step(false), Some(false));
        // the automatic match this console hosts: from its start to its end
        let mut a = AutoLink::default();
        a.observe(Some(&auto_state(Phase::Starting, 1, Some((&[1, 2], "10.55.0.202:0")))));
        assert!(!in_match(None, Some(&a)));
        a.observe(Some(&auto_state(Phase::Match, 1, Some((&[1, 2], "10.55.0.202:55435")))));
        assert!(in_match(None, Some(&a)));
        assert_eq!(p.step(true), Some(true));
        a.observe(None);
        assert!(!in_match(None, Some(&a)));
        assert_eq!(p.step(false), Some(false));
        // the member that joined in the running game (5.8): from the join to the end
        let mut j = AutoLink::default();
        let m = auto_state(Phase::Match, 2, Some((&[1, 2], "10.55.0.202:55435")));
        j.observe(Some(&m));
        assert!(!in_match(None, Some(&j)), "not before the join");
        j.joined_here(Some(&m));
        assert!(in_match(None, Some(&j)));
        assert_eq!(p.step(true), Some(true));
        j.observe(None);
        assert!(!in_match(None, Some(&j)));
        assert_eq!(p.step(false), Some(false));
    }

    #[test]
    fn the_member_joins_in_the_running_game_with_the_exact_command() {
        let server: std::net::SocketAddr = "10.55.237.17:55435".parse().unwrap();
        assert_eq!(connect_command(server), "NETPLAY_CONNECT 10.55.237.17 55435");
        assert_eq!(parse_connect_reply("NETPLAY_CONNECT OK 10.55.237.17 55435\n"), Some(ConnectReply::Joined));
        assert_eq!(parse_connect_reply("NETPLAY_CONNECT ERROR not-netpacket\n"), Some(ConnectReply::Refused("not-netpacket".into())));
        assert_eq!(parse_connect_reply("GET_STATUS PLAYING gba,x,crc32=0"), None);
        assert_eq!(parse_connect_reply("NETPLAY_CONNECTX OK"), None);
        // RetroArch answers OK: joined, no reopen
        let ra = std::net::UdpSocket::bind("127.0.0.1:0").unwrap();
        ra.set_read_timeout(Some(std::time::Duration::from_secs(2))).unwrap();
        let now = std::time::Instant::now();
        let j = Join::start(ra.local_addr().unwrap().port(), server, now, CONNECT_WAIT).unwrap();
        let mut buf = [0u8; 128];
        let (n, from) = ra.recv_from(&mut buf).unwrap();
        assert_eq!(&buf[..n], b"NETPLAY_CONNECT 10.55.237.17 55435");
        assert_eq!(j.check(now), None, "nothing yet");
        // a reply to another command is not the answer
        ra.send_to(b"GET_STATUS PLAYING gba,x,crc32=0,frames=1", from).unwrap();
        ra.send_to(b"NETPLAY_CONNECT OK 10.55.237.17 55435\n", from).unwrap();
        let end = (0..200).find_map(|_| {
            std::thread::sleep(std::time::Duration::from_millis(5));
            j.check(now)
        });
        assert_eq!(end, Some(JoinEnd::Joined));
    }

    #[test]
    fn the_member_reopens_when_retroarch_refuses_or_is_silent() {
        let server: std::net::SocketAddr = "10.55.237.17:55435".parse().unwrap();
        let ra = std::net::UdpSocket::bind("127.0.0.1:0").unwrap();
        ra.set_read_timeout(Some(std::time::Duration::from_secs(2))).unwrap();
        let now = std::time::Instant::now();
        // refused (an input core, or the netplay already on)
        let j = Join::start(ra.local_addr().unwrap().port(), server, now, CONNECT_WAIT).unwrap();
        let mut buf = [0u8; 128];
        let (_, from) = ra.recv_from(&mut buf).unwrap();
        ra.send_to(b"NETPLAY_CONNECT ERROR busy\n", from).unwrap();
        let end = (0..200).find_map(|_| {
            std::thread::sleep(std::time::Duration::from_millis(5));
            j.check(now)
        });
        assert_eq!(end, Some(JoinEnd::Reopen("RetroArch refused the join (busy)".into())));
        // no answer (a RetroArch without patch 0024): the reopen after CONNECT_WAIT, not before
        let j = Join::start(ra.local_addr().unwrap().port(), server, now, CONNECT_WAIT).unwrap();
        assert_eq!(CONNECT_WAIT, std::time::Duration::from_secs(3));
        assert_eq!(j.until(), now + CONNECT_WAIT);
        assert_eq!(j.check(now + std::time::Duration::from_millis(2900)), None);
        assert_eq!(j.check(now + CONNECT_WAIT), Some(JoinEnd::Reopen("RetroArch did not answer the join".into())));
    }

    #[test]
    fn only_the_center_of_a_netplay_match_binds_its_address() {
        let snes = |v: &str| MatchInput::from_launch(v, "snes", "c", "a.sfc").unwrap();
        assert_eq!(BIND_ENV, "LUME_NETPLAY_BIND");
        assert_eq!(bind_address(&snes("center 10.55.237.17:55435 pads"), How::Input), Some(Ipv4Addr::new(10, 55, 237, 17)));
        assert_eq!(bind_address(&snes("center 10.55.237.17:55435 pads"), How::Netpacket), Some(Ipv4Addr::new(10, 55, 237, 17)));
        assert_eq!(bind_address(&snes("member 10.55.237.17:55435 pads"), How::Input), None);
        assert_eq!(bind_address(&snes("center 10.55.237.17:56400 cable"), How::CoreOptions), None);
        // the launch line never carries 0.0.0.0 (refused by MatchInput), so no bind to "any"
        assert!(MatchInput::from_launch("center 0.0.0.0:55435 pads", "snes", "c", "a.sfc").is_err());
    }

    #[test]
    fn a_running_game_hosts_in_place_only_with_the_packet_interface() {
        assert_eq!(host_way(How::Netpacket), HostWay::InPlace);
        assert_eq!(host_way(How::Input), HostWay::Reopen);
        assert_eq!(host_way(How::CoreOptions), HostWay::Reopen);
        assert_eq!(HOST_COMMAND, "NETPLAY_HOST_TOGGLE");
        let k = standby_keys();
        assert!(k.contains(&("netplay_public_announce".into(), "false".into())));
        assert!(k.contains(&("netplay_ip_port".into(), "55435".into())));
        // the command as it reaches RetroArch's network port
        let rx = std::net::UdpSocket::bind("127.0.0.1:0").unwrap();
        rx.set_read_timeout(Some(std::time::Duration::from_secs(2))).unwrap();
        ask_host(rx.local_addr().unwrap().port());
        let mut buf = [0u8; 64];
        let n = rx.recv(&mut buf).unwrap();
        assert_eq!(&buf[..n], b"NETPLAY_HOST_TOGGLE");
    }
}
