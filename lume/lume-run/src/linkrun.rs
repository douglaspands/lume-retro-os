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

use std::io::Write;
use std::net::Ipv4Addr;
use std::os::unix::fs::OpenOptionsExt;
use std::path::{Path, PathBuf};

use lume_core::catalog::{Catalog, LinkMode, LinkRole};
use lume_core::input::Action;
use lume_core::link::{LinkState, Phase, Reason};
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
pub const STANDBY_PORT: u16 = 55435;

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
/// `/run/lume/link/cmd`). The requests are frozen with task 3.2; this one must follow them.
pub fn end_request(reason: Reason) -> String {
    // the names of link.rs (`Reason`, snake_case); lume-run ends a match only for these
    let reason = match reason {
        Reason::Quit => "quit",
        Reason::Sleep => "sleep",
        Reason::StartFailed => "start_failed",
        _ => "other",
    };
    format!("{{\"cmd\":\"end\",\"reason\":\"{reason}\"}}\n")
}

/// `$LUME_RUN/link/cmd`, next to the state file.
pub fn cmd_path() -> PathBuf {
    lume_core::link::state_path().with_file_name("cmd")
}

/// Sends a request without waiting: no `lume-link` reading the FIFO (or no FIFO) is not an
/// error of the game. False when it did not go.
pub fn send(path: &Path, line: &str) -> bool {
    match std::fs::OpenOptions::new().write(true).custom_flags(libc::O_NONBLOCK).open(path) {
        Ok(mut f) => f.write_all(line.as_bytes()).is_ok(),
        Err(_) => false,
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

    fn tmp(name: &str) -> PathBuf {
        let d = std::env::temp_dir().join(format!("lume-linkrun-{name}-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&d);
        std::fs::create_dir_all(&d).unwrap();
        d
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
        assert_eq!(end_request(Reason::Quit), "{\"cmd\":\"end\",\"reason\":\"quit\"}\n");
        assert_eq!(end_request(Reason::Sleep), "{\"cmd\":\"end\",\"reason\":\"sleep\"}\n");
        // no lume-link: nothing waits, nothing fails
        let d = tmp("cmd");
        assert!(!send(&d.join("cmd"), &end_request(Reason::Quit)));
        let _ = std::fs::remove_dir_all(&d);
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
