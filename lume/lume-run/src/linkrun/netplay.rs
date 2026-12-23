//! RetroArch's netplay in the running game: hosting in place (task 5.3) and joining the center
//! as a client (task 5.8, patch 0024).

use super::NETPLAY_KEYS;
#[cfg(test)]
use super::How;

/// The match port RetroArch hosts on when asked to while a game runs (task 5.3): the one the
/// proxy and `link_match.py` use. `lume-link` must give this port to a match it starts that way.
pub const STANDBY_PORT: u16 = lume_core::linkmatch::MATCH_PORT;

/// RetroArch's network command that starts hosting with the game open (task 5.3). A toggle:
/// sent while hosting or connected, it ends the netplay. Its effect depends on the core
/// ([`HostWay`]). The call from the in-game menu (5.3) and the automatic link (5.5) use it.
pub const HOST_COMMAND: &str = "NETPLAY_HOST_TOGGLE";

/// How a running game becomes the center (task 5.3), read in RetroArch 1.22.2
/// (`CMD_EVENT_NETPLAY_ENABLE_HOST`, retroarch.c; docs/LUME-LINK.md). Only the tests ask: the
/// catalog's `netpacket` mode is what lume-run hosts in place.
#[cfg(test)]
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

#[cfg(test)]
pub fn host_way(how: How) -> HostWay {
    match how {
        How::Netpacket => HostWay::InPlace,
        How::Input | How::CoreOptions | How::Game => HostWay::Reopen,
    }
}

/// Asks the running RetroArch to host (task 5.3, a `netpacket` core only). It hosts on the
/// port and with the netplay settings it read when it started: the game must have been opened
/// with [`standby_keys`].
pub fn ask_host(port: u16) {
    crate::actions::ra_send(port, HOST_COMMAND);
}

/// The settings a game opened alone needs so it can become the center later without closing
/// (task 5.3): the netplay settings of a match and its port. Given to a RetroArch game whose core
/// has a `netpacket` mode, when `lume-link` is in a session.
pub fn standby_keys() -> Vec<(String, String)> {
    let mut v: Vec<(String, String)> = NETPLAY_KEYS.iter().map(|(k, v)| (k.to_string(), v.to_string())).collect();
    v.push(("netplay_ip_port".into(), STANDBY_PORT.to_string()));
    v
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

#[cfg(test)]
mod tests {
    use super::*;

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
