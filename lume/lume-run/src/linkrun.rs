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
//! `link-auto` for `usb-gadget` while the game waits for a link (since 5.7: while its core says
//! the game is in its link menu, `link-want`, or its match goes on; [`AutoFlag`]), and tells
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
//! through the cable file (`link-cable`), which the core (patch 0002) reads while its game uses the serial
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
//! connects as any member, its saves and states go to `single-pak` in RAM (removed with the
//! game), and a missing BIOS of the mode opens nothing (`link-notice` for the launcher).
//!
//! The modules: this file is the plan of a match the launch file opens (its arguments, settings
//! and core options, P-150); `netplay` is RetroArch's netplay in the running game (hosting in
//! place, the join), `auto` the automatic link of the direct cable and the watch of a match,
//! `slotkeep` the user's slot set aside for a reopen, `notices` the notices over the game.

mod auto;
mod netplay;
mod notices;
mod slotkeep;
#[cfg(test)]
mod testutil;

pub use auto::*;
pub use netplay::*;
pub use notices::*;
pub use slotkeep::*;

use std::net::Ipv4Addr;
use std::path::{Path, PathBuf};

use lume_core::catalog::{Catalog, LinkMode, LinkRole};
use lume_core::input::Action;
use lume_core::link::{Reason, Request};
use lume_core::linkfit::{options_folder, user_options};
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

/// How the core links (`how` of the catalog's link mode).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum How {
    /// RetroArch's netplay sends the buttons (two-pad systems)
    Input,
    /// RetroArch's netplay carries the core's own packets (GBA, gpsp)
    Netpacket,
    /// the core's own link, set by its options (GB and GBC, gambatte)
    CoreOptions,
    /// a native runner's game plays over the network itself (13.2, LÖVE): Lume only tells it
    /// the role and the server in its environment ([`game_env`])
    Game,
}

impl How {
    pub fn parse(s: &str) -> Option<How> {
        match s {
            "input" => Some(How::Input),
            "netpacket" => Some(How::Netpacket),
            "core_options" => Some(How::CoreOptions),
            "game" => Some(How::Game),
            _ => None,
        }
    }

    fn netplay(self) -> bool {
        matches!(self, How::Input | How::Netpacket)
    }
}

/// The variables a native runner's game of a match gets (13.2, the contract of
/// docs/LUME-LINK.md "Partida de jogos LÖVE"): the role, the server (the center listens on its
/// port, a member connects to it: the port of the match, the same as RetroArch's) and the name
/// of this console.
pub fn game_env(m: &MatchInput, name: &str) -> Vec<(String, String)> {
    let mut env = vec![("LUME_LINK_ROLE".to_string(), m.role.as_str().to_string()), ("LUME_LINK_SERVER".to_string(), m.server.to_string())];
    if !name.is_empty() {
        env.push(("LUME_LINK_NAME".to_string(), name.to_string()));
    }
    env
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
    /// name>/` holds the options files. For a game of card 2, that card's folder
    pub config: PathBuf,
    /// where a core with no folder on card 2 yet starts (`lume_core::linkfit::Dirs::start`)
    pub start: Option<PathBuf>,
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
        let user = user_options(&dirs.config, dirs.start.as_deref(), &folder, content);
        let path = lume_core::rundir::link_core_options(&dirs.runtime);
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

/// The `--lume-set` of the pad and its buttons (docs/CATALOG.md): out of the argv, and `sets` in
/// their place.
pub fn set_pad(argv: &mut Vec<String>, sets: &[String]) {
    const KEYS: [&str; 5] = ["lume_pad_map", "lume_pad_type_p1", "lume_pad_type_p2", "lume_core_options", "lume_turbo_xy"];
    let mut i = 1;
    while i + 1 < argv.len() && matches!(argv[i].as_str(), "--lume-set" | "--lume-keep") {
        let of_pad = argv[i] == "--lume-set" && argv[i + 1].split_once('=').is_some_and(|(k, _)| KEYS.contains(&k));
        if of_pad {
            argv.drain(i..i + 2);
        } else {
            i += 2;
        }
    }
    argv.splice(1..1, sets.iter().flat_map(|kv| ["--lume-set".to_string(), kv.clone()]));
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

// ---- P-150: a console without the game in a single-pak start ----

// The folder of this run's saves of a console without the game is `single-pak` in lume-run's
// runtime folder (in RAM, lume_core::rundir::single_pak): RetroArch names the save of a game-less
// core after the core, and the program the BIOS received has no cartridge to save to; whatever
// lands there goes with the game.

/// The start of the error of [`no_game_plan`] for a missing BIOS (the launcher's sheet).
pub const NO_BIOS: &str = "no BIOS";

/// The settings of a game-less start (P-150): a launch with no content (`path=` empty) in a mode
/// where only the host has the game, this console a member. The saves and states of the run go to
/// `single-pak`, and RetroArch neither loads nor writes an automatic state. None for every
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
    let dir = lume_core::rundir::single_pak(runtime).to_string_lossy().into_owned();
    Ok(Some(vec![
        ("savefile_directory".into(), dir.clone()),
        ("savestate_directory".into(), dir),
        ("savestate_auto_save".into(), "false".into()),
        ("savestate_auto_load".into(), "false".into()),
    ]))
}

/// The folder `single-pak` made empty for a run (a crash may have left an old one).
pub fn fresh_no_game_dir(runtime: &Path) -> std::io::Result<PathBuf> {
    let d = lume_core::rundir::single_pak(runtime);
    let _ = std::fs::remove_dir_all(&d);
    std::fs::create_dir_all(&d)?;
    Ok(d)
}

/// The launcher's sheet of a game-less start refused for the BIOS (`link-notice`, the
/// NOTICE_FILE of lume_core::signals: one word and an end of line, `no_bios`; the launcher
/// shows its sheet and removes the file).
pub fn write_notice(runtime: &Path, word: &str) -> std::io::Result<()> {
    lume_core::signals::write_notice(runtime, word)
}

/// The match of a launch: its mode in the catalog and its plan. Errors leave the game alone.
pub fn prepare(m: &MatchInput, catalog: &Catalog, content: &Path, dirs: &OptionsDirs) -> Result<Plan, String> {
    let mode = m.link_mode(catalog).ok_or_else(|| format!("core {} has no link mode {} for {}", m.core, m.mode, m.system))?;
    plan(m, mode, content, dirs)
}

#[cfg(test)]
mod tests {
    use super::testutil::{catalog, tmp};
    use super::*;
    use lume_core::signals::NOTICE_FILE;

    fn send(path: &Path, r: &Request) -> bool {
        lume_core::link::send_to(path, r).is_ok()
    }

    fn dirs(d: &Path) -> OptionsDirs {
        OptionsDirs { config: d.join("retroarch"), start: None, info: d.join("info"), runtime: d.join("run") }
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
    fn the_pad_of_a_match_takes_the_place_of_the_one_of_the_game() {
        let of = |kv: &[&str]| -> Vec<String> {
            let mut v = vec!["ra".to_string(), "--lume-set".into(), "state_slot=0".into()];
            v.extend(kv.iter().flat_map(|k| ["--lume-set".to_string(), k.to_string()]));
            v.extend(["--lume-keep", "lume_pad_map", "-L", "c.so", "--lume-set", "lume_pad_map=rom"].map(String::from));
            v
        };
        let mut argv = of(&["lume_turbo_xy=true", "lume_pad_map=y:l", "lume_pad_type_p1=1", "lume_pad_type_p2=1", "lume_core_options=a=6", "video_smooth=true"]);
        set_pad(&mut argv, &["lume_core_options=a=2".into()]);
        let mut want = of(&["video_smooth=true"]);
        want.splice(1..1, ["--lume-set".to_string(), "lume_core_options=a=2".into()]);
        assert_eq!(argv, want, "nothing past the settings is touched");
        set_pad(&mut argv, &[]);
        assert_eq!(argv, of(&["video_smooth=true"]));
    }

    #[test]
    fn a_match_keeps_the_smoothing_of_each_console() {
        // picture-smoothing: the choice of the run stays in the argv of a match, and no link
        // mode sets it (it is never something that has to be equal)
        let cat = catalog();
        let picture = ["video_smooth", "video_shader_enable"];
        for m in cat.cores.values().flat_map(|c| &c.link).chain(cat.runner_links.values().flatten()) {
            assert!(!picture.iter().any(|k| m.retroarch.contains_key(*k)), "{}", m.id);
        }
        assert!(!MATCH_KEYS.iter().chain(NETPLAY_KEYS).any(|(k, _)| picture.contains(k)));
        let run = ["ra", "--lume-set", "video_smooth=false", "--lume-set", "video_shader_enable=true", "--set-shader", "/s/crt.glslp", "-L", "c.so", "/r/a.gba"];
        let mut argv: Vec<String> = run.iter().map(|a| a.to_string()).collect();
        let plan = Plan { how: How::Netpacket, set: vec![("a".into(), "1".into())], args: netplay_args(LinkRole::Center, Ipv4Addr::UNSPECIFIED, 55435), options: None };
        apply(&mut argv, &plan);
        assert_eq!(
            argv,
            ["ra", "--lume-set", "a=1", "--lume-set", "video_smooth=false", "--lume-set", "video_shader_enable=true", "--host", "--port", "55435", "--set-shader", "/s/crt.glslp", "-L", "c.so", "/r/a.gba"]
        );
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
    fn an_msx_match_runs_with_no_state_loaded_or_written_by_retroarch() {
        // neogeo-pocket-core 4.4: the guest has the machine of the host, and the core refuses
        // the states run ahead and preemptive frames load
        let d = tmp("msx");
        let cat = catalog();
        let rom = Path::new("/storage/roms/msx/a.rom");
        let run = |cat: &Catalog, v: &str| prepare(&input(v, "msx", "bluemsx_lto_lume"), cat, rom, &dirs(&d));
        for v in ["center 10.55.237.17:55435 pads", "member 10.55.8.214:55435 pads"] {
            let p = run(&cat, v).unwrap();
            assert_eq!(p.how, How::Netpacket);
            for k in ["savestate_auto_save", "run_ahead_enabled", "preemptive_frames_enable", "netplay_public_announce"] {
                assert!(p.set.iter().any(|(a, b)| a == k && b == "false"), "{v}: {k}");
            }
        }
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
        let ram = d.join("run").join("single-pak").display().to_string();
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
        // the same game on card 2 (second-card D19): the options of its card, card 1's core
        // options while that card has none
        let two = OptionsDirs { config: d.join("storage2/system/retroarch"), start: Some(dirs.config.clone()), info: dirs.info.clone(), runtime: dirs.runtime.clone() };
        let of_two = || prepare(&m, &catalog(), rom, &two).unwrap().options.unwrap().1;
        assert!(of_two().starts_with("gambatte_gb_colorization = \"auto\"\n"), "{}", of_two());
        let own = two.config.join("config/Gambatte");
        std::fs::create_dir_all(&own).unwrap();
        std::fs::write(own.join("Gambatte.opt"), "gambatte_gb_colorization = \"GBC\"\n").unwrap();
        assert!(of_two().starts_with("gambatte_gb_colorization = \"GBC\"\n"), "{}", of_two());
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
        // a game that plays over the network itself binds nothing of RetroArch's
        assert_eq!(bind_address(&snes("center 10.55.237.17:55435 lan"), How::Game), None);
    }

    #[test]
    fn a_game_mode_tells_the_game_its_role_server_and_name() {
        // 13.2: the runner's id is the key; the port is the match's, the same as RetroArch's
        assert_eq!(How::parse("game"), Some(How::Game));
        let love = |v: &str| MatchInput::from_launch(v, "love", "love", "linkpong.love").unwrap();
        let env = game_env(&love("center 10.55.237.17:55435 lan"), "R36S");
        assert_eq!(env, [
            ("LUME_LINK_ROLE".to_string(), "center".to_string()),
            ("LUME_LINK_SERVER".to_string(), "10.55.237.17:55435".to_string()),
            ("LUME_LINK_NAME".to_string(), "R36S".to_string()),
        ]);
        let env = game_env(&love("member 10.55.8.214:55435 lan"), "");
        assert_eq!(env, [("LUME_LINK_ROLE".to_string(), "member".to_string()), ("LUME_LINK_SERVER".to_string(), "10.55.8.214:55435".to_string())]);
    }
}
