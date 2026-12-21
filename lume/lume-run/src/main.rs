//! lume-run: the supervisor of the lume-launcher (lume-launcher D1, D9, D10).
//!
//! ```text
//! loop:
//!   run lume-ui      exit 0  -> exit 0 (the session powers off)
//!                    exit 64 -> run the game of $XDG_RUNTIME_DIR/lume/launch, then loop
//!                    exit 65 -> same, the RetroArch menu without a game
//!                    exit 66 -> restart the session (contract frozen, docs/FRONTEND.md)
//!                    other   -> exit 1 (a frontend failure for the session)
//! ```
//!
//! A game runs in its own cgroup and session. Fn+Start reaches lume-run as `quit` on the
//! input daemon socket: first the polite request of the runner (RetroArch's network QUIT, or
//! SIGTERM to the game's process group), then, after the runner timeout, `cgroup.kill`. A
//! game that ends in any way never ends lume-run.
//!
//! The other Fn gestures and chords (lume-hud-actions) arrive on the same socket: the
//! runner's actions (actions.rs), the Lume menu and the chord hint (menu.rs), the status bar
//! (hud.rs). The game loop waits without a timeout unless the quit deadline, the bar, the
//! menu or the hint need a tick (1 s).
//!
//! Environment (defaults in parentheses): LUME_UI (/usr/bin/lume-ui), LUME_INDEX
//! (/usr/bin/lume-index), LUME_CGROUP (/sys/fs/cgroup/lume), LUME_INPUT_SOCK
//! (/run/lume/input.sock), LUME_RA_PORT (55355), LUME_RUN (/run/lume), LUME_GAME_END
//! (/usr/libexec/lume/game-end), LUME_SAVE_WAIT_MS (5000: how long a save may take before its
//! failure notice, slots.rs), XDG_RUNTIME_DIR;
//! for the game's environment (gameenv.rs) LUME_STORAGE (/storage), TIMEZONE_FILE
//! (/etc/timezone) and ZONEINFO_DIR (/usr/share/zoneinfo).

mod actions;
mod events;
mod gameenv;
mod hud;
mod launch;
mod linkcall;
mod linkrun;
mod loading;
mod menu;
mod proc;
mod shadercache;
mod slots;
mod states;
mod sysmenu;

use std::net::UdpSocket;
use std::os::fd::{AsRawFd, OwnedFd, RawFd};
use std::os::unix::ffi::OsStrExt;
use std::path::{Path, PathBuf};
use std::process::ExitCode;
use std::time::{Duration, Instant};

use launch::{Launch, Quit};
use lume_core::input::{Action, Message};
use proc::Exit;

/// The tick of the bar, the menu and the hint (their widgets vanish after 3 s without one)
const TICK: Duration = Duration::from_secs(1);
/// The longest an end asked during the load waits for the game's first frame (doom-core 4.6:
/// the Doom core takes 5.7 s to its first frame on the GA36); then it is asked anyway.
const QUIT_LOADING_WAIT: Duration = Duration::from_secs(20);

const PROG: &str = "lume-run";
const EXIT_LAUNCH: i32 = 64;
const EXIT_MENU: i32 = 65;
/// Restart the console (docs/FRONTEND.md): passed through to the session, which reboots
const EXIT_RESTART: i32 = 66;
/// After cgroup.kill, how long the cgroup may take to empty
const KILL_GRACE: Duration = Duration::from_secs(2);
/// How long the next interface waits for the game-end hook (a few small files to the card)
const GAME_END_WAIT: Duration = Duration::from_secs(10);

fn log(msg: &str) {
    eprintln!("{PROG}: {msg}");
}

fn env_path(var: &str, default: &str) -> PathBuf {
    std::env::var_os(var).map(PathBuf::from).unwrap_or_else(|| PathBuf::from(default))
}

struct Run {
    ui: PathBuf,
    index: PathBuf,
    cgroup_base: PathBuf,
    input_sock: PathBuf,
    ra_port: u16,
    runtime: PathBuf,
    events: events::Events,
    sig: OwnedFd,
    games: u64,
    helpers: Vec<libc::pid_t>,
    /// an end the menu asked for while carrying out its effects
    pending_end: std::cell::Cell<Option<End>>,
    /// the games' Mesa shader cache in RAM and its card copy (lume-gpu 4.20); None when the
    /// session gives no absolute MESA_SHADER_CACHE_DIR
    shader_cache: Option<shadercache::ShaderCache>,
    /// the match of the game that runs (lume-link 6.1): None for a game alone
    link: Option<LinkSession>,
    /// the game that runs links by itself on the direct cable (lume-link 5.5): its offer
    auto_offer: Option<lume_core::link::Offer>,
    /// how that game starts its automatic match in the running game (netplay, or the core's
    /// own cable through the cable file: 8.3)
    auto_way: Option<linkrun::AutoWay>,
    /// the same game again, as a member of an automatic match (5.5), right after this one ends
    reopen: Option<Launch>,
    /// the slot whose user state was set aside for the reopen: put back once the reopened game
    /// loaded the state (the state file and its picture)
    resume_slot: Option<(PathBuf, PathBuf)>,
}

/// The reopen of a member of an automatic match (5.5) on its way: the state being saved.
struct Relink {
    invite: u32,
    link: String,
    slot: u32,
    wait: slots::SaveWait,
    state: PathBuf,
    picture: PathBuf,
}

/// The join of a member of an automatic match in the running game (5.8): NETPLAY_CONNECT
/// sent, waiting for RetroArch's answer; the reopen ([`Relink`]) when it refuses or is silent.
struct Joining {
    join: linkrun::Join,
    invite: u32,
    server: std::net::SocketAddr,
    mode: String,
    other: String,
}

/// How long the reopened game may take to load before the user's slot is put back anyway
/// (without the loading screens there is no first frame to wait for); LUME_RESTORE_WAIT_MS
/// for the tests
fn restore_wait() -> Duration {
    std::env::var("LUME_RESTORE_WAIT_MS").ok().and_then(|v| v.parse().ok()).map(Duration::from_millis).unwrap_or(Duration::from_secs(20))
}

/// How long the probe flag outlives the core's "waits for a link" file (5.7); the tests shorten it.
fn want_grace() -> Duration {
    std::env::var("LUME_LINK_WANT_GRACE_MS").ok().and_then(|v| v.parse().ok()).map(Duration::from_millis).unwrap_or(linkrun::WANT_GRACE)
}

/// A game opened linked to another console (linkrun.rs).
struct LinkSession {
    input: lume_core::linkmatch::MatchInput,
    how: linkrun::How,
    /// the core options file of the session, removed with the game
    _options: Option<linkrun::SessionFile>,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum End {
    Normal,
    QuitCombo,
    /// "End game" of the Lume menu
    MenuQuit,
    /// "Force close" of the Lume menu (the application did not answer)
    ForceClose,
    Killed,
    Session,
    /// closed to reopen as a member of an automatic match (lume-link 5.5)
    Relink,
}

impl End {
    fn as_str(self) -> &'static str {
        match self {
            End::Normal => "normal",
            End::QuitCombo => "quit-combo",
            End::MenuQuit => "menu-quit",
            End::ForceClose => "force-close",
            End::Killed => "killed",
            End::Session => "session",
            End::Relink => "relink",
        }
    }
}

/// What is on the screen over the game: the Lume menu, the chord hint, the status bar.
struct Overlay {
    menu: menu::Menu,
    /// how the menu paused the game (None: not paused by the menu)
    paused: Option<actions::Paused>,
    /// the chord hint on the screen (drawn by lume-menu while Fn is held)
    hint: Option<String>,
    hud: Option<(hud::Hud, Instant)>,
    /// `lume-menu --serve` of this game (device-fixes 9.14): started with the game, it makes
    /// its buffers once and draws the menu, the bar and the hint over any runner
    server: Option<sysmenu::SysMenu>,
    /// no new start of lume-menu before this (it ended or could not start)
    server_retry: Option<Instant>,
    /// the status bar was sent to lume-menu (a "bar -" takes it away)
    bar_drawn: bool,
    /// `lume-menu --shot` of Fn+Y still writing its picture
    shots: Vec<std::process::Child>,
    lang: String,
    /// the menu is drawn by the system (lume-menu, D14) while it is open
    menu_drawn: bool,
    /// the group was stopped for the system-drawn menu (SIGCONT when it closes)
    stopped_for_menu: bool,
    /// how the suspension paused the game (None: not paused by a suspension)
    sleep_paused: Option<actions::Paused>,
    /// the save state slots (12.3): only for a runner whose save and load are RetroArch's
    /// network commands and whose state files lume-run knows (`states=`); None otherwise
    slots: Option<slots::Slots>,
    /// the slot steps, saves and loads for RetroArch, one every slots::GAP
    queue: slots::Queue,
    /// a SAVE_STATE sent, waiting for its file
    save_wait: Option<slots::SaveWait>,
    /// a match: the state of lume-link, read every second (None for a game alone)
    link_watch: Option<linkrun::Watch>,
    /// the end of the match went to lume-link
    link_end_sent: bool,
    /// the invitation of the match, as last seen in the state of lume-link
    link_invite: Option<u32>,
    /// the host of a match the launcher opened said `serving` (task 5.2)
    link_served: bool,
    /// a game that links by itself on the direct cable (5.5): lume-link followed every second
    auto: Option<linkrun::AutoLink>,
    /// the join of a member of an automatic match in the running game, waiting for RetroArch
    joining: Option<Joining>,
    /// the reopen as a member of an automatic match, saving its state
    relink: Option<Relink>,
    /// the reopened game: the user's slot to put back after the load, and the latest time
    restore: Option<(Instant, PathBuf, PathBuf)>,
    /// the flag usb-gadget probes the cable by, only while the game waits for a link (5.7)
    auto_flag: linkrun::AutoFlag,
    /// the performance mode of a match told to the power service (5.7)
    match_power: linkrun::MatchPower,
    /// calling another console from the Lume menu (lume-link 5.3, 5.4, linkcall.rs): what the
    /// game offers (None: no link mode, or the game is a match already), the call going on,
    /// when it went out with the mark of lume-link's state then, the save copied once per game,
    /// the match begun with this game hosting in place, and the search on the direct cable
    call_game: Option<linkcall::CallGame>,
    call: Option<linkcall::Call>,
    call_since: Option<(Instant, Option<std::time::SystemTime>)>,
    call_copied: bool,
    call_match: bool,
    search: Option<Instant>,
}

/// The mark of lume-link's state file (its time): any rewrite since a call is news for it.
fn link_state_mark() -> Option<std::time::SystemTime> {
    std::fs::metadata(lume_core::link::state_path()).and_then(|m| m.modified()).ok()
}

/// The slots of a game: RetroArch's save and load by network command, and a states prefix; or
/// a standalone emulator with save and load actions of its own (key taps), whose states
/// follow the external files (psp-n64-portmaster 2.16, PPSSPP).
fn game_slots(l: &Launch, external: &ExternalStates) -> Option<slots::Slots> {
    use lume_core::runner::ActionForm::RetroarchCmd;
    if l.menu {
        return None;
    }
    let ra = |a: &str| matches!(l.action(a), Some(RetroarchCmd(_)));
    if ra("save_state") && ra("load_state") {
        return (!l.states.is_empty()).then(|| slots::Slots::new(&l.states, slots::start_slot(&l.argv)));
    }
    (external.wanted(l)).then(|| slots::Slots::external(&external.info, &external.slot))
}

/// The two files of the save state slots of a standalone emulator (psp-n64-portmaster 2.16):
/// LUME_STATE_INFO, where the emulator says at boot where its states are, and LUME_STATE_SLOT,
/// the slot lume-run wants for the next save or load.
struct ExternalStates {
    info: PathBuf,
    slot: PathBuf,
}

impl ExternalStates {
    fn new(runtime: &Path) -> ExternalStates {
        ExternalStates { info: runtime.join("state-info"), slot: runtime.join("state-slot") }
    }

    /// A runner whose save_state and load_state are both keys or pad buttons of the emulator
    /// (its own hotkeys, as PPSSPP's F2 and F4); a signal or RetroArch's commands are not.
    fn wanted(&self, l: &Launch) -> bool {
        use lume_core::runner::ActionForm::{Key, Pad};
        let own = |a: &str| matches!(l.action(a), Some(Key(_) | Pad(_)));
        !l.menu && own("save_state") && own("load_state")
    }

    /// Before the game: no info of a previous game; the game's environment gets both paths.
    fn prepare(&self, l: &Launch, env: &mut Vec<(String, String)>) {
        let _ = std::fs::remove_file(&self.info);
        if self.wanted(l) {
            env.push(("LUME_STATE_INFO".into(), self.info.to_string_lossy().into_owned()));
            env.push(("LUME_STATE_SLOT".into(), self.slot.to_string_lossy().into_owned()));
        }
    }
}

/// How long a save may take before its failure notice (LUME_SAVE_WAIT_MS, for the tests)
fn save_wait() -> Duration {
    std::env::var("LUME_SAVE_WAIT_MS").ok().and_then(|v| v.parse().ok()).map(Duration::from_millis).unwrap_or(slots::SAVE_WAIT)
}

/// After lume-menu ended or did not start, how long before starting it again
const SERVER_RETRY: Duration = Duration::from_secs(10);

/// When the slots need the loop again: the next queued command (not while the menu stops the
/// game), the next look at a pending save's file.
fn slot_wake(ov: &Overlay) -> Option<Instant> {
    let q = if ov.menu.is_open() { None } else { ov.queue.due() };
    let w = ov.save_wait.as_ref().map(|_| Instant::now() + slots::CHECK_EVERY);
    match (q, w) {
        (Some(a), Some(b)) => Some(a.min(b)),
        (a, b) => a.or(b),
    }
}

/// Local time as `YYMMDD-HHMMSS`, the suffix of a screenshot's name (RetroArch's own style,
/// so the pictures of both ways sort together).
fn stamp() -> String {
    unsafe {
        let t = libc::time(std::ptr::null_mut());
        let mut tm: libc::tm = std::mem::zeroed();
        libc::localtime_r(&t, &mut tm);
        format!("{:02}{:02}{:02}-{:02}{:02}{:02}", tm.tm_year % 100, tm.tm_mon + 1, tm.tm_mday, tm.tm_hour, tm.tm_min, tm.tm_sec)
    }
}

/// The game is RetroArch, which draws the level line itself: lume-input sends it LUME_LEVEL
/// on 127.0.0.1:55355 after every volume or brightness key (patch 0011). The launch file
/// names no program, so this goes by what only RetroArch declares: its widgets
/// (`overlay=retroarch`), its network QUIT or its network pause. A runner with none of them
/// (a port, LÖVE, a native emulator) has nobody listening there: lume-menu draws the line.
fn draws_level_itself(l: &Launch) -> bool {
    l.overlay || l.quit == Quit::RetroarchCmd || matches!(l.action("pause"), Some(lume_core::runner::ActionForm::RetroarchPause))
}

/// The game's title for the menu: the ROM's name without folder and extension.
fn game_title(l: &Launch) -> String {
    Path::new(&l.path).file_stem().map(|s| s.to_string_lossy().into_owned()).unwrap_or_else(|| l.system.clone())
}

fn polite_quit(l: &Launch, pid: libc::pid_t, port: u16) {
    match l.quit {
        Quit::RetroarchCmd => {
            // one QUIT: opened by the launcher, RetroArch runs with quit_press_twice off (the
            // frontend script), so it ends at once with no "press again" on the screen
            if let Ok(s) = UdpSocket::bind("127.0.0.1:0") {
                let _ = s.send_to(b"QUIT", ("127.0.0.1", port));
            }
        }
        Quit::Sigterm => proc::kill_group(pid, libc::SIGTERM),
    }
}

/// `game <system> <core> <key>` to the power FIFO; a native runner has no core, so the runner id
/// stands in (as in the events log). The key picks a per-game profile (D18) without the name.
/// The menu is not a game: the launcher owns that scenario.
fn power_game(l: &Launch) {
    if l.menu {
        return;
    }
    let core = if l.core.is_empty() { l.runner.clone() } else { l.core.clone() };
    let key = if l.path.is_empty() { String::new() } else { lume_core::power::game_key_of(&l.system, &l.path) };
    lume_core::power::notify(&lume_core::power::Message::Game { system: l.system.clone(), core, key });
}

/// `end` to the power FIFO, once the game's cgroup is empty.
fn power_end(l: &Launch) {
    if !l.menu {
        lume_core::power::notify(&lume_core::power::Message::End);
    }
}

/// The net under the saves (game-experience-tuning 18.9): after any end of a game, what it
/// left in the page cache of the card goes to it (`sync -f /storage`, syncfs of LUME_STORAGE).
/// Nothing dirty, nothing written: the card is not woken for nothing.
fn sync_storage() {
    let dir = env_path("LUME_STORAGE", "/storage");
    match std::fs::File::open(&dir) {
        Ok(f) => {
            if unsafe { libc::syncfs(f.as_raw_fd()) } != 0 {
                log(&format!("syncfs of the storage failed: {}", std::io::Error::last_os_error()));
            }
        }
        Err(e) if e.kind() == std::io::ErrorKind::NotFound => {}
        Err(e) => log(&format!("storage not synced: {e}")),
    }
}

impl Run {
    fn from_env() -> std::io::Result<Run> {
        let runtime = match std::env::var_os("XDG_RUNTIME_DIR") {
            Some(d) => PathBuf::from(d).join("lume"),
            None => PathBuf::from("/tmp/lume"),
        };
        std::fs::create_dir_all(&runtime)?;
        // every child knows it was opened by the launcher: the RetroArch frontend script
        // then labels "Quit" as going back to the game list (aports/retroarch patch 0010).
        // Set before any thread or child exists.
        std::env::set_var("LUME_LAUNCHER", "1");
        // lume-gpu 4.20: the session's MESA_SHADER_CACHE_DIR is the card copy; no process opens
        // it (Mesa holds its files open for writing, which keeps the card from going read-only
        // at suspend). The interface and the helpers get a cache in RAM (set before any thread
        // or child exists); each game gets the RAM copy of the card cache (shadercache.rs).
        let shader_cache = std::env::var_os("MESA_SHADER_CACHE_DIR").map(PathBuf::from).filter(|p| p.is_absolute()).map(|card| {
            let ui_cache = runtime.join("mesa-ui");
            let _ = std::fs::create_dir_all(&ui_cache);
            std::env::set_var("MESA_SHADER_CACHE_DIR", &ui_cache);
            shadercache::ShaderCache::new(card, runtime.join("mesa"))
        });
        Ok(Run {
            ui: env_path("LUME_UI", "/usr/bin/lume-ui"),
            index: env_path("LUME_INDEX", "/usr/bin/lume-index"),
            cgroup_base: env_path("LUME_CGROUP", "/sys/fs/cgroup/lume"),
            input_sock: env_path("LUME_INPUT_SOCK", "/run/lume/input.sock"),
            ra_port: std::env::var("LUME_RA_PORT").ok().and_then(|p| p.parse().ok()).unwrap_or(55355),
            events: events::Events::new(&env_path("LUME_RUN", "/run/lume")),
            sig: proc::signal_fd()?,
            games: 0,
            helpers: Vec::new(),
            pending_end: std::cell::Cell::new(None),
            runtime,
            shader_cache,
            link: None,
            auto_offer: None,
            auto_way: None,
            reopen: None,
            resume_slot: None,
        })
    }

    /// The match of a launch with a `link=` line (lume-link 6.1): the game's argv gets the
    /// netplay arguments and the settings of the run, and a `core_options` mode its options
    /// file of the session. Anything wrong opens the game alone, said in the log; a start
    /// without the game (P-150, no content) that cannot work is an error: no game opens.
    fn link_session(&self, l: &mut Launch) -> Result<Option<LinkSession>, String> {
        let Some(value) = l.link.as_deref() else { return Ok(None) };
        let no_content = l.path.is_empty();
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
        let bios_dir = env_path("LUME_STORAGE", "/storage").join("bios");
        let no_game = match m.link_mode(&catalog).map(|mode| linkrun::no_game_plan(&m, mode, &l.path, &bios_dir, &self.runtime)) {
            Some(Err(e)) => return Err(e),
            Some(Ok(set)) => set,
            None => None,
        };
        let content = PathBuf::from(l.argv.last().cloned().unwrap_or_default());
        let ra_cfg = lume_core::paths::retroarch_cfg();
        let dirs = linkrun::OptionsDirs {
            config: ra_cfg.parent().map(Path::to_path_buf).unwrap_or_default(),
            info: env_path("LUME_INFO", "/usr/share/lume/libretro-info"),
            runtime: self.runtime.clone(),
        };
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
            log(&format!("link: no copy of the game here: the core opens with no content, its saves in {} (discarded)", self.runtime.join(linkrun::NO_GAME_DIR).display()));
        }
        linkrun::apply(&mut l.argv, &plan);
        // D11 (RetroArch patch 0025): the center's netplay host listens on its link address only
        if let Some(ip) = linkrun::bind_address(&m, plan.how) {
            l.env.push((linkrun::BIND_ENV.to_string(), ip.to_string()));
            log(&format!("link: the netplay host listens on {ip} only"));
        }
        log(&format!("link: {} of a {} match ({:?}), server port {}", m.role.as_str(), m.mode, plan.how, m.port()));
        Ok(Some(LinkSession { input: m, how: plan.how, _options: options }))
    }

    /// A start without the game that cannot open (P-150): the match ends for the others, the
    /// launcher is left the sheet of a missing BIOS, and no game opens.
    fn no_game_refused(&self, why: &str) {
        log(&format!("link: the game-less start does not open: {why}"));
        let invite = lume_core::link::LinkState::read(&lume_core::link::state_path()).and_then(|s| s.play.map(|p| p.invite)).unwrap_or(0);
        if !linkrun::send(&linkrun::cmd_path(), &linkrun::end_request(invite, lume_core::link::Reason::StartFailed)) {
            log("link: the end of the start did not reach lume-link");
        }
        if why.starts_with(linkrun::NO_BIOS) {
            if let Err(e) = linkrun::write_notice(&self.runtime, "no_bios") {
                log(&format!("link: the notice for the launcher was not written: {e}"));
            }
        }
    }

    /// A RetroArch game opened alone on a core that can host with the game open (`netpacket`,
    /// tasks 5.3 and 5.5): the netplay settings of a match for this run, so a later call, or the
    /// cable going in, never announces the game or opens the router. Since 5.5 also without a
    /// session: the cable may come while the game runs.
    fn link_standby(&self, l: &mut Launch) {
        // the core's own cable (8.3) needs no netplay settings
        if l.link.is_some() || self.auto_offer.is_none() || self.auto_way != Some(linkrun::AutoWay::Netplay) {
            return;
        }
        let plan = linkrun::Plan { how: linkrun::How::Netpacket, set: linkrun::standby_keys(), args: Vec::new(), options: None };
        linkrun::apply(&mut l.argv, &plan);
        log("link: standby netplay settings for this run (the game links by itself)");
    }

    /// The offer of a game that links by itself on the direct cable (5.5): a RetroArch game whose
    /// core has a `netpacket` mode for its system in the catalog. None for any other.
    fn auto_offer_of(&self, l: &Launch) -> Option<lume_core::link::Offer> {
        // a core opened with no content (P-150) has no game to offer
        if l.menu || l.runner != "retroarch" || (l.path.is_empty() && l.link.is_some()) {
            return None;
        }
        let catalog = lume_core::catalog::Catalog::load(&lume_core::paths::catalog()).ok()?;
        let rom = PathBuf::from(l.argv.last().cloned().unwrap_or_default());
        linkrun::auto_offer(&catalog, &l.system, &l.core, &rom, &env_path("LUME_INFO", "/usr/share/lume/libretro-info"), &game_title(l))
    }

    /// How the game of [`Self::auto_offer_of`] starts its automatic match (8.3).
    fn auto_way_of(&self, l: &Launch) -> Option<linkrun::AutoWay> {
        let catalog = lume_core::catalog::Catalog::load(&lume_core::paths::catalog()).ok()?;
        linkrun::auto_way(&catalog, &l.system, &l.core)
    }

    /// Asks `lume-link` to end the match for everyone (D8, D15), once per game: a match the
    /// launch file opened, or an automatic one this console hosts in place (5.5).
    fn link_end(&self, reason: lume_core::link::Reason, sent: &mut bool, invite: Option<u32>, auto_match: bool) {
        if (self.link.is_none() && !auto_match) || std::mem::replace(sent, true) {
            return;
        }
        let now = lume_core::link::LinkState::read(&lume_core::link::state_path()).and_then(|s| s.play.map(|p| p.invite));
        if !linkrun::send(&linkrun::cmd_path(), &linkrun::end_request(now.or(invite).unwrap_or(0), reason)) {
            log("link: the end of the match did not reach lume-link");
        }
    }

    /// `busy` to lume-link (D15): a game open outside a match (with the offer of a game that
    /// links by itself, 5.5), or closed. Nothing waits; no lume-link is no error.
    fn link_busy(&self, on: bool) {
        let r = lume_core::link::Request::Busy { on, auto: self.auto_offer.clone().filter(|_| on) };
        if linkrun::send(&linkrun::cmd_path(), &r) {
            log(&format!("link: busy {} told to lume-link{}", if on { "on" } else { "off" }, if on && self.auto_offer.is_some() { " (the game links by itself)" } else { "" }));
        }
    }

    /// The automatic link of the direct cable (5.5), every second: lume-link told of the game,
    /// the save copied and `ready` said, the host serving in place, the member reopening.
    fn auto_tick(&self, ov: &mut Overlay, l: &Launch, pid: libc::pid_t) {
        use lume_core::link::{Reason, Request};
        let Some(a) = ov.auto.as_mut() else { return };
        let st = lume_core::link::LinkState::read(&lume_core::link::state_path());
        if let Some(p) = st.as_ref().and_then(|s| s.play.as_ref()) {
            ov.link_invite = Some(p.invite);
        }
        let steps = a.observe(st.as_ref());
        let cmd = linkrun::cmd_path();
        for step in steps {
            match step {
                linkrun::AutoStep::Tell => self.link_busy(true),
                linkrun::AutoStep::Prepare { invite, host, server } => {
                    // the save copied before the match (6.2, D7); a failure ends the start
                    let rom = PathBuf::from(l.argv.last().cloned().unwrap_or_default());
                    let saves = lume_core::savecopy::SaveSet::of_rom(&lume_core::paths::storage().join("saves"), &rom);
                    match saves.backup(&lume_core::savecopy::stamp_now()) {
                        Ok(b) => log(&format!("link: automatic match {invite}: save copied ({})", if matches!(b, lume_core::savecopy::Backup::NoSave) { "no save yet" } else { "copy made" })),
                        Err(e) => {
                            log(&format!("link: automatic match {invite}: the save was not copied ({e}): no match"));
                            linkrun::send(&cmd, &Request::End { invite, reason: Reason::SaveCopy });
                            continue;
                        }
                    }
                    if let (true, Some(linkrun::AutoWay::Cable { port })) = (host, self.auto_way) {
                        // 8.3: the core's own cable, its server on the link address, set in the
                        // running game through the cable file
                        let Some(ip) = server else {
                            log(&format!("link: automatic match {invite}: no link address for the cable: no match"));
                            linkrun::send(&cmd, &Request::End { invite, reason: Reason::StartFailed });
                            continue;
                        };
                        let at = std::net::SocketAddr::new(ip, port);
                        if let Err(e) = linkrun::write_cable(&self.runtime, lume_core::catalog::LinkRole::Center, at) {
                            log(&format!("link: automatic match {invite}: the cable file was not written ({e}): no match"));
                            linkrun::send(&cmd, &Request::End { invite, reason: Reason::StartFailed });
                            continue;
                        }
                        log(&format!("link: automatic match {invite}: the core's cable serves on {at} in the running game"));
                        linkrun::send(&cmd, &Request::Ready { invite });
                        linkrun::send(&cmd, &Request::Serving { invite, port });
                        continue;
                    }
                    linkrun::send(&cmd, &Request::Ready { invite });
                    if host {
                        // RetroArch hosts in the running game (netpacket, NETPLAY_HOST_TOGGLE);
                        // a toggle: never twice
                        if let Some(a) = ov.auto.as_mut().filter(|a| !a.hosting) {
                            linkrun::ask_host(self.ra_port);
                            a.hosting = true;
                            log(&format!("link: automatic match {invite}: hosting in place on port {}", linkrun::STANDBY_PORT));
                        }
                        linkrun::send(&cmd, &Request::Serving { invite, port: linkrun::STANDBY_PORT });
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
    fn link_rules_tick(&self, ov: &mut Overlay, pid: libc::pid_t) {
        if ov.auto.is_some() {
            let flag = self.runtime.join(linkrun::AUTO_FLAG);
            let hosting = ov.auto.as_ref().is_some_and(|a| a.hosting_a_match());
            match ov.auto_flag.step(linkrun::link_wanted(&self.runtime), hosting, flag.exists(), Instant::now()) {
                Some(true) => match std::fs::write(&flag, format!("{pid}\n")) {
                    Ok(()) => log("link: the game waits for a link: the cable may be probed"),
                    Err(e) => log(&format!("link: the flag of a game that links by itself was not written: {e}")),
                },
                Some(false) => {
                    let _ = std::fs::remove_file(&flag);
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
    fn in_a_match(&self, ov: &Overlay) -> bool {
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
            linkrun::send(&linkrun::cmd_path(), &Request::End { invite, reason: Reason::StartFailed });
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
    fn join_work(&self, ov: &mut Overlay, l: &Launch, pid: libc::pid_t) {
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
    fn relink_start(&self, ov: &mut Overlay, l: &Launch, pid: libc::pid_t, invite: u32, link: String, other: &str) {
        use lume_core::link::{Reason, Request};
        let fail = |why: &str| {
            log(&format!("link: automatic match {invite}: {why}: the game goes on alone"));
            linkrun::send(&linkrun::cmd_path(), &Request::End { invite, reason: Reason::StartFailed });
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
    fn relink_work(&self, ov: &mut Overlay, pid: libc::pid_t) -> bool {
        let (Some(r), Some(s)) = (ov.relink.as_mut(), ov.slots.as_ref()) else { return false };
        match r.wait.check(s, Instant::now()) {
            Some(true) => true,
            Some(false) => {
                let r = ov.relink.take().expect("relink");
                linkrun::restore_slot(&r.state, &r.picture);
                log(&format!("link: automatic match {}: the state was not saved: the game goes on alone", r.invite));
                let end = lume_core::link::Request::End { invite: r.invite, reason: lume_core::link::Reason::StartFailed };
                linkrun::send(&linkrun::cmd_path(), &end);
                if let Some(n) = ov.slots.as_ref().map(|s| s.notice_not_saved(&ov.lang, r.slot)) {
                    self.notice(ov, pid, &n);
                }
                false
            }
            None => false,
        }
    }

    // ---- lume-link 5.3, 5.4: calling another console from the Lume menu (linkcall.rs) ----

    /// What a game alone offers for a call: a RetroArch game whose core has a link mode in the
    /// catalog. None for a game opened in a match, the RetroArch menu and every other runner.
    fn call_game_of(&self, l: &Launch) -> Option<linkcall::CallGame> {
        if l.menu || l.runner != "retroarch" || self.link.is_some() {
            return None;
        }
        let catalog = lume_core::catalog::Catalog::load(&lume_core::paths::catalog()).ok()?;
        let rom = PathBuf::from(l.argv.last().cloned().unwrap_or_default());
        linkcall::CallGame::of(&catalog, &l.system, &l.core, &rom, &l.path, &game_title(l))
    }

    /// The menu's line of the call from lume-link's state (read here when not given). True when
    /// the list changed.
    fn refresh_call_row(&self, ov: &mut Overlay, st: Option<Option<&lume_core::link::LinkState>>) -> bool {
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
    fn call_start(&self, ov: &mut Overlay, pid: libc::pid_t) {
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
        let offer = lume_core::catalog::Catalog::load(&lume_core::paths::catalog()).ok().and_then(|c| g.offer(&c, &env_path("LUME_INFO", "/usr/share/lume/libretro-info")));
        let Some((offer, port)) = offer else {
            log("link: call: no offer for this game (no link mode, or out of the format)");
            return self.call_sheet(ov, pid, Sheet::NoMode);
        };
        let modes: Vec<&str> = offer.modes.iter().map(|m| m.id.as_str()).collect();
        if !linkrun::send(&linkrun::cmd_path(), &lume_core::link::Request::Invite { offer: offer.clone(), port }) {
            log("link: call: the invitation did not reach lume-link");
            return self.call_sheet(ov, pid, Sheet::Lost);
        }
        log(&format!("link: call: invitation sent from the running game ({} {}, modes {}{})", g.system, g.core, modes.join(","), port.map_or_else(|| ", the game reopens".to_string(), |p| format!(", hosting in place on port {p}"))));
        ov.call = Some(linkcall::Call::new(g.in_place, &other));
        ov.call_since = Some((Instant::now(), link_state_mark()));
        ov.menu.show_sheet(Sheet::Waiting);
    }

    /// Cancel on the waiting sheet: the invitation, or the start it reached.
    fn call_cancel(&self, ov: &mut Overlay) {
        use lume_core::link::{Phase, Reason, Request};
        let Some(c) = ov.call.take() else { return };
        let st = lume_core::link::LinkState::read(&lume_core::link::state_path());
        let Some(invite) = c.cancel_invite(st.as_ref()) else {
            log("link: call: cancelled before lume-link showed it");
            return;
        };
        let started = st.as_ref().is_some_and(|s| matches!(s.phase, Phase::Starting | Phase::Match));
        let r = if started { Request::End { invite, reason: Reason::Cancelled } } else { Request::Cancel { invite } };
        linkrun::send(&linkrun::cmd_path(), &r);
        log(&format!("link: call: invitation {invite} cancelled in the menu"));
    }

    /// A on "Look for another console": the flag for usb-gadget (root), which turns the host
    /// role on (R36S) or starts the member's search again (GA36); the sheet waits for a session.
    fn find_start(&self, ov: &mut Overlay, pid: libc::pid_t) {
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
    fn call_tick(&self, ov: &mut Overlay, l: &Launch, pid: libc::pid_t, input: Option<RawFd>) {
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
        let cmd = linkrun::cmd_path();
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
                    if !ov.auto.as_ref().is_some_and(|a| a.hosting) {
                        linkrun::ask_host(self.ra_port);
                        if let Some(a) = ov.auto.as_mut() {
                            a.hosting = true;
                        }
                    }
                    log(&format!("link: call: invitation {invite} accepted, hosting in place on port {}", linkrun::STANDBY_PORT));
                }
                Step::Ready { invite } => {
                    linkrun::send(&cmd, &Request::Ready { invite });
                    log(&format!("link: call: invitation {invite} accepted, ready (the save was copied)"));
                }
                Step::Reopen { invite, link } => {
                    let other = ov.call.as_ref().map(|c| c.other.clone()).unwrap_or_default();
                    self.close_overlays(l, pid, input, ov);
                    log(&format!("link: call: invitation {invite}: the game reopens as {link}"));
                    self.relink_start(ov, l, pid, invite, link, &other);
                }
                Step::Linked { other } => {
                    log(&format!("link: call: the match with the {other} began, hosted here"));
                    ov.call_match = true;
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
                        ov.menu.back_to_list();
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
    fn call_end(&self, ov: &mut Overlay, reopen: bool) {
        if ov.search.take().is_some() {
            linkcall::end_search(&self.runtime);
        }
        if !reopen && ov.call.as_ref().is_some_and(|c| !c.in_match()) {
            self.call_cancel(ov);
        }
    }

    fn status(&self, s: &str) {
        // read by lume-logd for the frontend state (ui, game:<runner>)
        let _ = std::fs::write(self.runtime.join("status"), format!("{s}\n"));
    }

    fn signalled(&self) -> bool {
        let mut buf = [0u8; 128];
        unsafe { libc::read(self.sig.as_raw_fd(), buf.as_mut_ptr().cast(), buf.len()) > 0 }
    }

    /// Runs the interface; None when the session asked us to stop.
    fn run_ui(&mut self) -> Option<Exit> {
        self.status("ui");
        let child = match proc::spawn(&[self.ui.to_string_lossy().into_owned()]) {
            Ok(c) => c,
            Err(e) => {
                log(&format!("interface not started: {e}"));
                return Some(Exit::Code(127));
            }
        };
        loop {
            proc::reap_some(&mut self.helpers);
            // a pending helper (lume-index --touch) is reaped within a second of its end, not
            // left a zombie until the interface exits (9.6); no helper, no wake-up at all
            let wait = if self.helpers.is_empty() { None } else { Some(Duration::from_secs(1)) };
            let r = proc::poll(&[child.pidfd.as_raw_fd(), self.sig.as_raw_fd()], wait);
            if r[0] {
                return Some(proc::reap(child.pid));
            }
            if r[1] && self.signalled() {
                unsafe { libc::kill(child.pid, libc::SIGTERM) };
                let _ = proc::poll(&[child.pidfd.as_raw_fd()], Some(Duration::from_secs(3)));
                unsafe { libc::kill(child.pid, libc::SIGKILL) };
                proc::reap(child.pid);
                return None;
            }
        }
    }

    /// Runs one game to its end; false when the session asked us to stop.
    fn run_game(&mut self, l: &Launch) -> bool {
        self.games += 1;
        let cg = proc::GameCgroup::create(&self.cgroup_base, self.games);
        let before = states::snapshot(&l.states);
        let started = Instant::now();
        // power service: the scenario changes before the game's exec (non-blocking, never fails)
        power_game(l);
        // the core's "waits for a link" file of a game before this one (a crashed core) does not
        // count for this one (5.7)
        let _ = std::fs::remove_file(self.runtime.join(linkrun::WANT_FLAG));
        // nor the core's cable of a match before it (8.3)
        linkrun::remove_cable(&self.runtime);
        // launcher-adjustments 9.1: RetroArch's user_language follows the launcher language
        // before each RetroArch run (game or menu), undoing a change made in its own menu
        if l.runner == "retroarch" {
            let lang = lume_core::gametext::language(&lume_core::paths::card());
            lume_core::settings::reconcile_and_log("lume-run", &lume_core::paths::retroarch_cfg(), &lang);
        }
        // game-experience-tuning D5: language and zone read now, the runner's variables last;
        // a standalone emulator's save state files (2.16)
        let external = ExternalStates::new(&self.runtime);
        let mut runner_env = l.env.clone();
        external.prepare(l, &mut runner_env);
        let mut env = gameenv::for_game(&runner_env);
        // lume-gpu 4.12 and 4.20: Mesa's shader cache, the RAM copy of the card folder (made
        // at the first game, never at boot); a runner that names its own folder keeps it
        if let Some(sc) = self.shader_cache.as_mut() {
            let inherited = std::env::var_os("MESA_SHADER_CACHE_DIR");
            if gameenv::get(&env, "MESA_SHADER_CACHE_DIR") == inherited.as_ref().map(|v| v.as_bytes()) {
                match sc.prepare() {
                    Ok(Some(line)) => log(&line),
                    Ok(None) => {}
                    Err(e) => log(&format!("shader cache not copied to RAM: {e}")),
                }
                gameenv::set_var(&mut env, "MESA_SHADER_CACHE_DIR", sc.ram().as_os_str().as_bytes());
            }
        }
        // lume-gpu 4.2: the bench runner's shader capture switch is on for this game
        if gameenv::get(&env, "MESA_SHADER_CAPTURE_PATH").is_some() || gameenv::get(&env, "FOSSILIZE").is_some() {
            log("gpu shader capture on (bench switch)");
        }
        // the loading screens (launcher-adjustments 5.2): nothing without the progress folder,
        // nothing for the RetroArch menu without a game; the step times are learned per runner
        // and core (task 16.7), never per game
        let (load_pub, exit_pub) = if l.menu {
            (None, None)
        } else {
            loading::publishers(&lume_core::progress::dir(), &lume_core::steptimes::path(), &lume_core::steptimes::variant(&l.runner, &l.core))
        };
        let spawned = proc::spawn_game(&l.argv, &env, cg.as_ref().map(|c| c.dir.as_path()));
        let (child, in_cgroup) = match spawned {
            Ok(c) => c,
            Err(e) => {
                log(&format!("game not started ({}): {e}", l.runner));
                self.link_end(lume_core::link::Reason::StartFailed, &mut false, None, false);
                if let Some((st, pic)) = self.resume_slot.take() {
                    linkrun::restore_slot(&st, &pic);
                }
                power_end(l);
                self.events.game(false, l, "start-failed", "error", 0);
                return true;
            }
        };
        let cg = if in_cgroup { cg } else { None };
        if cg.is_none() {
            log("cgroup unavailable: the forced end falls back to the process group");
        }
        self.status(&format!("game:{}", l.runner));
        // only RetroArch answers GET_STATUS on the network port (the same test as the level line)
        let port = draws_level_itself(l).then_some(self.ra_port);
        let mut load = load_pub.map(|p| {
            // the steps from the runner's processes (task 16.4): its core and the game's file
            let (core, content) = loading::targets(&l.argv, &l.path);
            let procs = cg.as_ref().map(|c| c.dir.join("cgroup.procs"));
            let look = loading::ProcLook::new(Path::new("/proc"), procs, child.pid, core.as_deref(), content.as_deref());
            loading::LoadWatch::start(p, port, Some(look), Instant::now())
        });
        let mut exit_steps = exit_pub.map(loading::ExitSteps::new);
        self.events.game_start(l);
        let mut input = proc::connect_input(&self.input_sock);
        if input.is_none() {
            log("no input daemon: Fn+Start does not end this game");
        }
        let lang = lume_core::gametext::language(&lume_core::paths::card());
        let app = lume_core::gametext::app_name(&l.runner);
        let mut ov = Overlay {
            menu: menu::Menu::new(&lang, &app, &game_title(l), l.action("reset").is_some()),
            paused: None,
            hint: None,
            hud: None,
            server: None,
            server_retry: None,
            bar_drawn: false,
            shots: Vec::new(),
            lang,
            menu_drawn: false,
            stopped_for_menu: false,
            sleep_paused: None,
            slots: game_slots(l, &external),
            queue: slots::Queue::default(),
            save_wait: None,
            link_watch: self.link.as_ref().map(|_| linkrun::Watch::default()),
            link_end_sent: false,
            link_invite: None,
            link_served: false,
            // a game opened as a match is in that match already: no reopen for it
            auto: self.auto_offer.as_ref().map(|_| {
                let invite = self.link.as_ref().and_then(|_| lume_core::link::LinkState::read(&lume_core::link::state_path())).and_then(|s| s.play.map(|p| p.invite));
                linkrun::AutoLink::joined(invite)
            }),
            joining: None,
            relink: None,
            restore: self.resume_slot.take().map(|(st, pic)| (Instant::now() + restore_wait(), st, pic)),
            auto_flag: linkrun::AutoFlag::new(want_grace()),
            match_power: linkrun::MatchPower::default(),
            call_game: self.call_game_of(l),
            call: None,
            call_since: None,
            call_copied: false,
            call_match: false,
            search: None,
        };
        // a game that links by itself (5.5): lume-link told now; the flag usb-gadget probes the
        // cable by follows the game's link menu (5.7, link_rules_tick); any other game is busy
        // for the invitations (D15)
        let flag = self.runtime.join(linkrun::AUTO_FLAG);
        if ov.auto.is_some() {
            self.auto_tick(&mut ov, l, child.pid);
        } else if !l.menu && self.link.is_none() {
            self.link_busy(true);
        }
        // a game opened as a match: the performance mode from its start (5.7)
        self.link_rules_tick(&mut ov, child.pid);
        // a match (D8): no Reset and no Load state in the menu
        ov.menu.set_linked(self.link.is_some());
        // lume-menu now, so its buffers are made as soon as the game has a screen, before the
        // game fills the CMA (device-fixes 9.14); idle on its stdin after that
        if self.menu_bin().is_some() {
            self.server(&mut ov, child.pid);
        }
        // the bar stays on from one game to the next (D6), in any runner: the system draws it
        if !l.menu && hud::load_shown(&self.hud_file()) {
            self.hud_show(&mut ov, child.pid, true);
        }
        let mut end = End::Normal;
        // the exit screen (lume-menu --loading exit) of this game, started once
        let mut exit_screen = false;
        let mut deadline: Option<Instant> = None;
        // an end asked while the game still loads (doom-core 4.6): RetroArch drops a QUIT that
        // comes before its first frame, so the end is asked at the first frame (or at this
        // time, whichever comes first), and the kill timeout counts from there
        let mut quit_pending: Option<Instant> = None;
        let mut session_stop = false;
        let mut next_tick = Instant::now() + TICK;
        let exit = loop {
            let mut fds = vec![child.pidfd.as_raw_fd(), self.sig.as_raw_fd()];
            if let Some(i) = &input {
                fds.push(i.as_raw_fd());
            }
            // the replies of RetroArch while the game starts (loading.rs), always last
            let load_idx = load.as_ref().and_then(|w| w.fd()).map(|fd| {
                fds.push(fd);
                fds.len() - 1
            });
            // a picture of Fn+Y still running needs the tick that reaps it; a match reads the
            // state of lume-link every second
            let ticking = ov.hud.is_some() || ov.menu.is_open() || !ov.shots.is_empty() || ov.link_watch.is_some() || ov.auto.is_some() || ov.restore.is_some()
                || ov.call.is_some() || ov.search.is_some();
            let mut wake = match (deadline, ticking) {
                (Some(d), true) => Some(d.min(next_tick)),
                (Some(d), false) => Some(d),
                (None, true) => Some(next_tick),
                (None, false) => None,
            };
            if let Some(lw) = load.as_ref().and_then(|w| w.wake()) {
                wake = Some(wake.map_or(lw, |w| w.min(lw)));
            }
            // the slot commands and a save waiting for its file (12.3)
            if let Some(sw) = slot_wake(&ov) {
                wake = Some(wake.map_or(sw, |w| w.min(sw)));
            }
            if let Some(q) = quit_pending {
                wake = Some(wake.map_or(q, |w| w.min(q)));
            }
            // the state of a reopen (5.5), looked at as often as a save of the slots
            if ov.relink.is_some() {
                let r = Instant::now() + slots::CHECK_EVERY;
                wake = Some(wake.map_or(r, |w| w.min(r)));
            }
            // the answer to the join in the running game (5.8), as often, and at its time out
            if let Some(j) = ov.joining.as_ref() {
                let r = (Instant::now() + slots::CHECK_EVERY).min(j.join.until());
                wake = Some(wake.map_or(r, |w| w.min(r)));
            }
            let wait = wake.map(|d| d.saturating_duration_since(Instant::now()));
            let r = proc::poll(&fds, wait);
            if r[0] {
                break proc::reap(child.pid);
            }
            let mut quit = false;
            if r[1] && self.signalled() {
                session_stop = true;
                end = End::Session;
                quit = true;
            }
            if let Some(w) = load.as_mut() {
                if load_idx.is_some_and(|i| r[i]) {
                    w.on_readable();
                }
                w.tick(Instant::now());
            }
            if input.is_some() && r.get(2) == Some(&true) {
                let fd = input.as_ref().map(|i| i.as_raw_fd());
                match fd.and_then(proc::read_message) {
                    Some(m) => match lume_core::input::parse(&m) {
                        Some(msg) if deadline.is_none() && quit_pending.is_none() => {
                            match self.on_message(msg, l, child.pid, fd, &mut ov) {
                                Some(e @ (End::QuitCombo | End::MenuQuit)) => {
                                    end = e;
                                    quit = true;
                                }
                                Some(End::ForceClose) => {
                                    log("force close: the application did not answer");
                                    end = End::ForceClose;
                                    self.force_kill(cg.as_ref(), child.pid);
                                    break proc::reap(child.pid);
                                }
                                _ => {}
                            }
                        }
                        _ => {}
                    },
                    // daemon gone: keep the game running without the chords
                    None => {
                        log("input daemon gone: the Fn chords do nothing in this game");
                        input = None;
                    }
                }
            }
            if !quit && deadline.is_none() && quit_pending.is_none() {
                self.slot_work(l, child.pid, input.as_ref().map(|i| i.as_raw_fd()), &mut ov);
                // 5.8: RetroArch's answer to the join in the running game
                self.join_work(&mut ov, l, child.pid);
                // 5.5: the state of the reopen is on the card: the game closes to reopen
                if self.relink_work(&mut ov, child.pid) {
                    end = End::Relink;
                    quit = true;
                }
            }
            let loading = load.as_ref().is_some_and(|w| !w.finished());
            // the reopened game (5.5) loaded its state: the user's slot as it was
            if ov.restore.as_ref().is_some_and(|(until, _, _)| load.as_ref().is_some_and(|w| w.finished()) || Instant::now() >= *until) {
                if let Some((_, st, pic)) = ov.restore.take() {
                    linkrun::restore_slot(&st, &pic);
                    log("link: the state of the reopen loaded, the slot is the user's again");
                }
            }
            if quit && deadline.is_none() && quit_pending.is_none() {
                if let Some(x) = exit_steps.as_mut() {
                    x.to(1);
                }
                self.close_overlays(l, child.pid, input.as_ref().map(|i| i.as_raw_fd()), &mut ov);
                // the exit screen over the game's last frames, before the game is asked to end
                if exit_steps.is_some() {
                    self.exit_screen(child.pid, &mut exit_screen);
                }
                if loading {
                    log(&format!("{}: the game is still loading, the end is asked at its first frame", end.as_str()));
                    quit_pending = Some(Instant::now() + QUIT_LOADING_WAIT);
                } else {
                    log(&format!("{}: asking the game to end ({})", end.as_str(), l.runner));
                    polite_quit(l, child.pid, self.ra_port);
                    deadline = Some(Instant::now() + Duration::from_secs(l.timeout as u64));
                }
            } else if quit_pending.is_some_and(|q| !loading || Instant::now() >= q) {
                quit_pending = None;
                log(&format!("{}: asking the game to end ({})", end.as_str(), l.runner));
                polite_quit(l, child.pid, self.ra_port);
                deadline = Some(Instant::now() + Duration::from_secs(l.timeout as u64));
            }
            if deadline.is_some_and(|d| Instant::now() >= d) {
                log(&format!("the game did not end in {} s: killing it", l.timeout));
                // a reopen (5.5) goes on: its state is saved already
                end = if matches!(end, End::Session | End::Relink) { end } else { End::Killed };
                self.force_kill(cg.as_ref(), child.pid);
                break proc::reap(child.pid);
            }
            if Instant::now() >= next_tick {
                self.tick(&mut ov, child.pid, input.as_ref().map(|i| i.as_raw_fd()));
                if !quit && deadline.is_none() && quit_pending.is_none() {
                    self.auto_tick(&mut ov, l, child.pid);
                    self.link_rules_tick(&mut ov, child.pid);
                    self.call_tick(&mut ov, l, child.pid, input.as_ref().map(|i| i.as_raw_fd()));
                }
                next_tick = Instant::now() + TICK;
            }
        };
        let _ = std::fs::remove_file(&flag);
        // the core's cable of an automatic match (8.3) goes with the game
        linkrun::remove_cable(&self.runtime);
        // a call or a search of the menu (5.3, 5.4) still going on ends with the game
        self.call_end(&mut ov, end == End::Relink);
        if let Some((_, st, pic)) = ov.restore.take() {
            linkrun::restore_slot(&st, &pic);
        }
        if end == End::Relink {
            // 5.5: the same game again, at once, as a member of the match, from the state just
            // saved; nothing of the match ends and the game stays busy
            if let Some(r) = ov.relink.take() {
                let mut next = l.clone();
                next.link = Some(r.link.clone());
                next.argv = linkrun::with_entry_slot(&l.argv, r.slot);
                log(&format!("link: automatic match {}: reopening as {} from slot {}", r.invite, r.link, r.slot + 1));
                self.reopen = Some(next);
                self.resume_slot = Some((r.state, r.picture));
            }
        } else {
            // the match ends for the others too (a player ended it, D8); after a suspension it
            // was ended already
            let auto_match = ov.auto.as_ref().is_some_and(|a| a.hosting_a_match()) || ov.call_match;
            self.link_end(lume_core::link::Reason::Quit, &mut ov.link_end_sent, ov.link_invite, auto_match);
            if ov.auto.is_some() || (!l.menu && self.link.is_none()) {
                self.link_busy(false);
            }
        }
        if let Some(s) = &self.link {
            log(&format!("link: the {} match ended ({:?}, {})", s.input.mode, s.how, end.as_str()));
        }
        // a game that ended before its first frame failed its start; the end begins (saving)
        if let Some(w) = load.as_mut() {
            w.finish(lume_core::progress::State::Fail);
        }
        if let Some(x) = exit_steps.as_mut() {
            x.to(1);
        }
        // a game that ended by itself: its exit screen now (the screen may be dark already;
        // the screen takes it as the master)
        if exit_steps.is_some() {
            self.exit_screen(child.pid, &mut exit_screen);
        }
        // first of all: lume-menu takes its bar off the screen and frees its buffers, so the
        // launcher finds the screen as the game left it
        if let Some(s) = ov.server.take() {
            s.close();
        }
        // a picture of Fn+Y still being written holds the game's DRM file too
        for mut c in ov.shots.drain(..) {
            let _ = c.wait();
        }
        if ov.hud.is_some() {
            hud::panfrost_profiling(Path::new("/"), false);
        }
        drop(input);
        // whatever the game left behind (a daemon started by a script) ends with it
        match &cg {
            Some(c) if c.populated() => {
                if !c.kill() {
                    log("cgroup.kill unavailable: killing the process group");
                    proc::kill_group(child.pid, libc::SIGKILL);
                }
                if !c.wait_empty(KILL_GRACE) {
                    log("game cgroup still populated after the kill");
                }
            }
            Some(_) => {}
            None => proc::kill_group(child.pid, libc::SIGKILL),
        }
        drop(cg);
        // the cgroup is empty (or given up on): every end path of a started game comes here
        power_end(l);
        if let Some(x) = exit_steps.as_mut() {
            x.to(2);
        }
        self.game_end_hook(l);
        // lume-gpu 4.20: the game's cgroup is empty, nothing holds the RAM cache: what changed
        // goes to the card before the sync below
        if let Some(sc) = self.shader_cache.as_mut() {
            match sc.store() {
                Ok(Some(line)) => log(&line),
                Ok(None) => {}
                Err(e) => log(&format!("shader cache not stored on the card: {e}")),
            }
        }
        sync_storage();
        let secs = started.elapsed().as_secs();
        let ok = matches!(exit, Exit::Code(0)) || matches!(end, End::QuitCombo | End::MenuQuit | End::Relink);
        self.events.game(ok, l, end.as_str(), &exit.describe(), secs);
        if !l.menu && !l.path.is_empty() {
            self.touch(l, &states::changed(&l.states, &before));
        }
        // the interface comes next; it ends this task at its first frame (5.3)
        if let Some(x) = exit_steps.as_mut() {
            x.to(3);
        }
        !session_stop
    }

    /// The loading screen of the end of a game (launcher-adjustments 5.3): `lume-menu --loading
    /// exit --over <game>`, once per game, which shows the game (lume-ui left its name, console
    /// and cover in the runtime folder) and the steps of `exit` until the launcher draws. Not
    /// waited for: reaped with the other helpers.
    fn exit_screen(&mut self, pid: libc::pid_t, started: &mut bool) {
        if std::mem::replace(started, true) {
            return;
        }
        let Some(bin) = self.menu_bin() else { return };
        let argv = [bin.to_string_lossy().into_owned(), "--loading".into(), "exit".into(), "--over".into(), pid.to_string()];
        match proc::spawn(&argv) {
            Ok(c) => self.helpers.push(c.pid),
            Err(e) => log(&format!("exit screen not started: {e}")),
        }
    }

    /// The bar's state across games (D6); in the runtime folder, which the boot empties.
    fn hud_file(&self) -> PathBuf {
        self.runtime.join("hud")
    }

    fn ra(&self, cmd: &str) {
        actions::ra_send(self.ra_port, cmd);
    }

    /// The status bar on or off (D6). Everything on it comes from the system (the user,
    /// 2026-11-17: no number and no drawing from the emulator, other emulators come later):
    /// lume-run samples it and `lume-menu --hud` draws it on an overlay plane over the game.
    fn hud_show(&self, ov: &mut Overlay, pid: libc::pid_t, on: bool) {
        if on {
            hud::panfrost_profiling(Path::new("/"), true);
            let mut h = hud::Hud::new(Path::new("/"), pid);
            let text = h.sample(0.0);
            ov.hud = Some((h, Instant::now()));
            self.bar_text(ov, pid, &text);
        } else {
            ov.hud = None;
            if std::mem::take(&mut ov.bar_drawn) {
                if let Some(s) = ov.server.as_mut() {
                    s.send("bar -");
                }
            }
            hud::panfrost_profiling(Path::new("/"), false);
        }
    }

    /// One text of the bar, to lume-menu (a game with no screen yet: lume-menu says so in the
    /// log once, and the next second tries again).
    fn bar_text(&self, ov: &mut Overlay, pid: libc::pid_t, text: &str) {
        match self.server(ov, pid).map(|s| s.send(&format!("bar {text}"))) {
            Some(true) => ov.bar_drawn = true,
            Some(false) => self.server_ended(ov, "status bar: lume-menu ended"),
            None if self.menu_bin().is_none() => log("status bar: no lume-menu, the bar is not drawn"),
            None => {}
        }
    }

    /// The volume (right edge) or brightness (left edge) line after a key of lume-input, over
    /// a game RetroArch does not draw it on (task 18.5): to lume-menu, in the theme's colors of
    /// `level-colors`. RetroArch gets LUME_LEVEL from lume-input itself (patch 0011), so it is
    /// left alone there: one line, never two. A message without the percent (an older
    /// lume-input) draws nothing.
    fn level_line(&self, l: &Launch, pid: libc::pid_t, ov: &mut Overlay, left: bool, pct: Option<u8>) {
        let Some(pct) = pct else { return };
        if draws_level_itself(l) {
            return;
        }
        let colors = std::fs::read_to_string(lume_core::input::level_colors_path()).unwrap_or_default();
        let side = if left { "left" } else { "right" };
        let mut line = format!("level {side} {pct} {}", lume_core::input::level_color(&colors, left));
        // the brightness risk zone of the board (launcher-adjustments 2.4), as lume-ui wrote it
        if let Some((zone, risk)) = left.then(|| lume_core::input::level_zone(&colors)).flatten() {
            line.push_str(&format!(" {zone} {risk}"));
        }
        match self.server(ov, pid).map(|s| s.send(&line)) {
            Some(false) => self.server_ended(ov, "level line: lume-menu ended"),
            None if self.menu_bin().is_none() => log("level line: no lume-menu, the line is not drawn"),
            _ => {}
        }
    }

    /// lume-menu (D14): LUME_MENU_BIN, else /usr/bin/lume-menu; None when it is not there.
    fn menu_bin(&self) -> Option<PathBuf> {
        let p = env_path("LUME_MENU_BIN", "/usr/bin/lume-menu");
        p.exists().then_some(p)
    }

    /// `lume-menu --serve` of this game: the running one, or a new one when it ended (not
    /// more than once every SERVER_RETRY); None without lume-menu.
    fn server<'a>(&self, ov: &'a mut Overlay, pid: libc::pid_t) -> Option<&'a mut sysmenu::SysMenu> {
        if ov.server.as_mut().is_some_and(|s| !s.alive()) {
            self.server_ended(ov, "lume-menu ended");
        }
        if ov.server.is_none() {
            if ov.server_retry.is_some_and(|t| Instant::now() < t) {
                return None;
            }
            let bin = self.menu_bin()?;
            use lume_core::gametext::{text, Text};
            let hints = (text(&ov.lang, Text::HintSelect, ""), text(&ov.lang, Text::HintBack, ""));
            let warn = text(&ov.lang, Text::ForceClose, "");
            match sysmenu::SysMenu::serve(&bin, pid, (&hints.0, &hints.1), &warn) {
                Ok(s) => ov.server = Some(s),
                Err(why) => {
                    log(&format!("lume-menu not started: {why}"));
                    ov.server_retry = Some(Instant::now() + SERVER_RETRY);
                    return None;
                }
            }
        }
        ov.server.as_mut()
    }

    /// lume-menu is gone or stuck: whatever it drew is forgotten, a new one comes later.
    fn server_ended(&self, ov: &mut Overlay, why: &str) {
        log(why);
        if let Some(s) = ov.server.take() {
            s.close();
        }
        ov.server_retry = Some(Instant::now() + SERVER_RETRY);
        ov.bar_drawn = false;
        ov.menu_drawn = false;
        ov.hint = None;
    }

    /// The menu's state on the screen: to lume-menu when it draws, else RetroArch's widget.
    fn draw_menu(&self, ov: &mut Overlay) {
        if ov.menu_drawn {
            let t = ov.menu.draw_text();
            // the menu closes through close_sysmenu
            if t.is_empty() || ov.server.as_mut().is_some_and(|s| s.send(&format!("menu {t}"))) {
                return;
            }
            self.server_ended(ov, "lume-menu gone: the menu falls back to RetroArch's widget");
        }
        // the reserve menu has no save state items (D10)
        ov.menu.set_reserve(true);
        let t = ov.menu.draw_text();
        self.ra(&if t.is_empty() { "LUME_MENU -".to_string() } else { format!("LUME_MENU {t}") });
    }

    /// The menu's slot row from the current slot (none without slots).
    fn refresh_slot_row(&self, ov: &mut Overlay) {
        let row = ov.slots.as_ref().map(|s| (slots::label(&ov.lang, s.cur), s.row_value(&ov.lang)));
        ov.menu.set_slot_row(row);
    }

    /// A notice to lume-menu (nothing to draw it with: the log says so).
    fn notice(&self, ov: &mut Overlay, pid: libc::pid_t, n: &slots::Notice) {
        match self.server(ov, pid).map(|s| s.send(&n.line())) {
            Some(true) => {}
            Some(false) => self.server_ended(ov, "notice not shown: lume-menu ended"),
            None => log(&format!("notice not shown (no lume-menu): {}", n.title)),
        }
    }

    /// Fn+R1 / Fn+L1 or the menu's Save state / Load state: RetroArch's slot brought to the
    /// current one, then the command (the queue keeps the gap between them).
    fn queue_state(&self, ov: &mut Overlay, save: bool) {
        let Some(s) = ov.slots.as_mut() else { return };
        for c in s.sync() {
            ov.queue.push(slots::Job::Step(c));
        }
        let slot = s.cur;
        ov.queue.push(if save { slots::Job::Save(slot) } else { slots::Job::Load(slot) });
    }

    /// ◀ or ▶ of the slot: the current slot moves, RetroArch follows, the notice (Fn+◀▶ only:
    /// the menu shows the slot on its own row).
    fn slot_step(&self, ov: &mut Overlay, pid: libc::pid_t, d: i32, notice: bool) {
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
    fn slot_work(&self, l: &Launch, pid: libc::pid_t, input: Option<RawFd>, ov: &mut Overlay) {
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
                s.notice_not_saved(&ov.lang, slot)
            };
            self.notice(ov, pid, &n);
        }
    }

    /// Opens the system-drawn menu (D14): the group stopped, lume-menu on the game's screen.
    /// False when it could not (lume-menu missing or failing): the caller uses the widget.
    fn open_sysmenu(&self, pid: libc::pid_t, ov: &mut Overlay) -> bool {
        if self.menu_bin().is_none() {
            return false;
        }
        if ov.paused != Some(actions::Paused::Stopped) {
            // a paused RetroArch still presents frames and would cover the menu
            proc::kill_group(pid, libc::SIGSTOP);
            ov.stopped_for_menu = true;
        }
        let line = format!("menu {}", ov.menu.draw_text());
        let answer = match self.server(ov, pid) {
            Some(s) => s.ask(&line, "menu ", sysmenu::OPEN_WAIT),
            None => Err("not running".into()),
        };
        let why = match answer {
            Ok(a) if a == "ok" => {
                ov.menu_drawn = true;
                return true;
            }
            Ok(a) => a.strip_prefix("fail").unwrap_or(&a).trim().to_string(),
            Err(e) => {
                // stuck or gone: a late answer must never count for the next opening
                self.server_ended(ov, &format!("lume-menu: {e}"));
                e
            }
        };
        log(&format!("lume-menu: {why}: the menu falls back to RetroArch's widget"));
        if ov.stopped_for_menu {
            proc::kill_group(pid, libc::SIGCONT);
            ov.stopped_for_menu = false;
        }
        false
    }

    /// The game's picture back from the system-drawn menu.
    fn undraw_menu(&self, ov: &mut Overlay) {
        if std::mem::take(&mut ov.menu_drawn) {
            let r = ov.server.as_mut().map(|s| s.ask("menu -", "menu closed", sysmenu::CLOSE_WAIT));
            if !matches!(r, Some(Ok(_))) {
                // the end of its stdin makes it put the game's picture back; killed when stuck
                self.server_ended(ov, "lume-menu did not give the screen back: ended");
            }
        }
    }

    /// Closes the system-drawn menu: the game's screen back, then the group continues.
    fn close_sysmenu(&self, pid: libc::pid_t, ov: &mut Overlay) {
        self.undraw_menu(ov);
        if ov.stopped_for_menu {
            proc::kill_group(pid, libc::SIGCONT);
            ov.stopped_for_menu = false;
        }
    }

    /// The hint goes away (lume-menu gives its plane back).
    fn hide_hint(&self, ov: &mut Overlay) {
        if ov.hint.take().is_some() {
            if let Some(s) = ov.server.as_mut() {
                s.send("hint -");
            }
        }
    }

    /// Fn+Y in any game (the user, 2026-11-17: from the system, not the emulator): the picture
    /// on the game's screen, without the bar or the hint, in ROMS/screenshots/ named by the game,
    /// the time and the system: `<game>-YYMMDD-HHMMSS.<system>.png` (launcher-adjustments 21.2:
    /// the launcher's Photos read the game and the system from the name, no file beside it).
    /// lume-menu --shot runs once and exits; the loop does not wait for it.
    fn screenshot(&self, l: &Launch, pid: libc::pid_t, ov: &mut Overlay) {
        let Some(bin) = self.menu_bin() else {
            log("screenshot: no lume-menu");
            return;
        };
        let dir = lume_core::paths::storage().join("screenshots");
        let out = dir.join(lume_core::shots::file_name(&game_title(l), &stamp(), &l.system));
        match std::process::Command::new(&bin)
            .arg("--shot")
            .arg(pid.to_string())
            .arg(&out)
            .stdin(std::process::Stdio::null())
            .stdout(std::process::Stdio::null())
            .spawn()
        {
            Ok(c) => ov.shots.push(c),
            Err(e) => log(&format!("screenshot: {}: {e}", bin.display())),
        }
    }

    /// Before the game ends: the menu closes (unpausing), the hint goes, the controls return.
    fn close_overlays(&self, l: &Launch, pid: libc::pid_t, input: Option<RawFd>, ov: &mut Overlay) {
        self.hide_hint(ov);
        if ov.menu.is_open() {
            ov.menu.state = menu::State::Closed;
            self.menu_effect(menu::Effect::Close, l, pid, input, ov);
        }
    }

    /// The renewal of every second: the bar's numbers, the menu and the hint (their widgets
    /// vanish after 3 s without one, so a dead lume-run leaves nothing on the screen), the
    /// capture (the daemon ends it after 2 s of silence).
    fn tick(&self, ov: &mut Overlay, pid: libc::pid_t, input: Option<RawFd>) {
        let text = ov.hud.as_mut().map(|(h, since)| h.sample(since.elapsed().as_secs_f64()));
        if let Some(text) = text {
            self.bar_text(ov, pid, &text);
        }
        if ov.menu.is_open() {
            actions::to_daemon(input, lume_core::input::CAPTURE_ON);
            // the widget vanishes after 3 s without a renewal; lume-menu keeps its picture
            if !ov.menu_drawn {
                self.draw_menu(ov);
            }
        }
        // the pictures of Fn+Y that ended (lume-menu --shot exits on its own)
        ov.shots.retain_mut(|c| !matches!(c.try_wait(), Ok(Some(_))));
        // a match: the other console gone or the game ended there (the game goes on here)
        let st = ov.link_watch.as_ref().map(|_| lume_core::link::LinkState::read(&lume_core::link::state_path()));
        if let Some(p) = st.as_ref().and_then(|s| s.as_ref()).and_then(|s| s.play.as_ref()) {
            ov.link_invite = Some(p.invite);
        }
        // the host of a match the launcher opened (5.2): the game runs, its server is up
        if let (false, Some(s), Some(Some(now))) = (ov.link_served, self.link.as_ref(), st.as_ref()) {
            if let Some(r) = linkrun::serve_request(now, &s.input) {
                ov.link_served = true;
                let sent = linkrun::send(&linkrun::cmd_path(), &r);
                log(&format!("link: serving on port {} told to lume-link{}", s.input.port(), if sent { "" } else { " (not delivered)" }));
            }
        }
        if let (Some(st), Some(w)) = (st, ov.link_watch.as_mut()) {
            if let Some(ev) = w.observe(st.as_ref()) {
                log(&format!("link: {ev:?}"));
                let n = linkrun::event_notice(&ov.lang, &ev);
                self.notice(ov, pid, &n);
            }
        }
    }

    /// One message of the input daemon; Some(end) when the game must end.
    fn on_message(&self, msg: Message, l: &Launch, pid: libc::pid_t, input: Option<RawFd>, ov: &mut Overlay) -> Option<End> {
        match msg {
            Message::Action(Action::Quit) => return Some(End::QuitCombo),
            Message::Action(Action::Hud) => {
                // any runner: the system draws the bar (lume-menu --hud)
                self.hide_hint(ov);
                let on = ov.hud.is_none();
                hud::save_shown(&self.hud_file(), on);
                self.hud_show(ov, pid, on);
            }
            Message::Action(a) => {
                self.hide_hint(ov);
                if ov.menu.is_open() {
                    // a chord with the menu open: the menu closes first, the game resumes
                    ov.menu.state = menu::State::Closed;
                    self.menu_effect(menu::Effect::Close, l, pid, input, ov);
                }
                let name = a.as_str();
                let has_slots = ov.slots.is_some();
                if self.in_a_match(ov) && linkrun::blocked(a) {
                    // D8: the game goes on as it was, the notice says why
                    log(&format!("action {name} does not count in a match"));
                    let n = linkrun::blocked_notice(&ov.lang, a, &lume_core::gametext::app_name(&l.runner));
                    self.notice(ov, pid, &n);
                } else if a == Action::Screenshot {
                    self.screenshot(l, pid, ov);
                } else if has_slots && matches!(a, Action::SaveState | Action::LoadState) {
                    // the current slot's file is checked after the command (12.3)
                    self.queue_state(ov, a == Action::SaveState);
                } else if has_slots && matches!(a, Action::SlotPrev | Action::SlotNext) {
                    self.slot_step(ov, pid, if a == Action::SlotPrev { -1 } else { 1 }, true);
                } else if !actions::run(l.action(name), self.ra_port, pid, input, &log) {
                    log(&format!("action {name} not supported by runner {}", l.runner));
                }
            }
            Message::FnTap => {
                self.hide_hint(ov);
                if !l.overlay && self.menu_bin().is_none() {
                    // no lume-menu (D14) and no widget to draw the menu with
                    log(&format!("fn_tap ignored: runner {} draws no overlay", l.runner));
                } else {
                    for e in ov.menu.tap() {
                        self.menu_effect(e, l, pid, input, ov);
                    }
                }
            }
            Message::FnHold(table) => {
                if ov.menu.is_open() {
                    // the menu is on the screen already
                } else if self.menu_bin().is_some() {
                    // drawn by the system over any game (lume-menu), only while Fn is held;
                    // the bar and the picture are the system's, so they are always listed
                    let declared = |a: &str| matches!(a, "hud" | "screenshot") || l.action(a).is_some();
                    let app = lume_core::gametext::app_name(&l.runner);
                    let slot = ov.slots.as_ref().map(|s| s.cur);
                    let text = menu::hint_text(&ov.lang, &app, &table, &declared, slot);
                    match self.server(ov, pid).map(|s| s.send(&format!("hint {text}"))) {
                        Some(true) => ov.hint = Some(text),
                        Some(false) => self.server_ended(ov, "hint not shown: lume-menu ended"),
                        None => log("hint not shown: lume-menu not running"),
                    }
                } else {
                    log(&format!("fn_hold ignored: no lume-menu to draw the hint (runner {})", l.runner));
                }
            }
            Message::FnRelease => self.hide_hint(ov),
            Message::Nav(n) => {
                if ov.menu.is_open() {
                    for e in ov.menu.nav(n) {
                        self.menu_effect(e, l, pid, input, ov);
                    }
                    if ov.menu.is_open() {
                        self.draw_menu(ov);
                    }
                }
                if let Some(e) = self.pending_end.take() {
                    return Some(e);
                }
            }
            Message::Volume(pct) => self.level_line(l, pid, ov, false, pct),
            Message::Brightness(pct) => self.level_line(l, pid, ov, true, pct),
            // the sleep protocol (device-fixes D11): the game is paused for the suspension and
            // continues on its own at the wake-up; the power taps are the daemon's business
            Message::Sleep(lume_core::sleep::Notice::Suspend(seq)) => {
                // a match ends before the console sleeps, and the others are told (D8)
                let auto_match = ov.auto.as_ref().is_some_and(|a| a.hosting_a_match()) || ov.call_match;
                self.link_end(lume_core::link::Reason::Sleep, &mut ov.link_end_sent, ov.link_invite, auto_match);
                // the Lume menu open: the game is paused already, keep it as is; a repeated
                // suspend keeps the first pause
                if !ov.menu.is_open() && ov.sleep_paused.is_none() {
                    ov.sleep_paused = Some(actions::pause(l.action("pause"), self.ra_port, pid, &log).paused);
                }
                actions::to_daemon(input, &lume_core::sleep::suspend_ok(seq));
            }
            Message::Sleep(lume_core::sleep::Notice::Resume(_)) => {
                // only the pause made here is undone: a game the user had paused stays paused
                if let Some(p) = ov.sleep_paused.take() {
                    actions::resume(p, self.ra_port, pid);
                }
            }
            Message::Sleep(_) => {}
        }
        self.pending_end.take()
    }

    /// Carries out what the menu asked for (D10).
    fn menu_effect(&self, e: menu::Effect, l: &Launch, pid: libc::pid_t, input: Option<RawFd>, ov: &mut Overlay) {
        use menu::Effect;
        match e {
            Effect::Open => {
                // the state items with the current slot; the system draws them (not the reserve)
                self.refresh_slot_row(ov);
                ov.menu.set_reserve(false);
                // the time in the header (15.6): "Show clock" on and the time set by a real source
                let settings = lume_core::settings::Settings::load(&lume_core::paths::card().join("settings.toml"));
                ov.menu.set_clock((settings.show_clock && lume_core::clock::clock_was_set()).then(slots::clock_now));
                // the line of the call to another console (lume-link 5.3, 5.4)
                self.refresh_call_row(ov, None);
                if self.in_a_match(ov) {
                    // a match (D8): one side stopped drops the other, so no pause and no
                    // SIGSTOP; lume-menu draws only over a stopped game (it takes the game's
                    // plane), so RetroArch's widget draws the menu in the running game. The
                    // controls are taken: the buttons do not reach the game.
                    actions::to_daemon(input, lume_core::input::CAPTURE_ON);
                    self.draw_menu(ov);
                    return;
                }
                let r = actions::pause(l.action("pause"), self.ra_port, pid, &log);
                ov.paused = Some(r.paused);
                if r.unresponsive {
                    ov.menu.set_unresponsive();
                }
                // D14: drawn by the system on any runner, frozen or not; the widget otherwise
                if !self.open_sysmenu(pid, ov) && !l.overlay {
                    let why = if self.menu_bin().is_some() { "lume-menu could not draw it" } else { "no lume-menu" };
                    log(&format!("menu not shown: {why} and runner {} draws no overlay", l.runner));
                    ov.menu.state = menu::State::Closed;
                    if let Some(p) = ov.paused.take() {
                        actions::resume(p, self.ra_port, pid);
                    }
                    return;
                }
                actions::to_daemon(input, lume_core::input::CAPTURE_ON);
                if !ov.menu_drawn {
                    // lume-menu got the first state with the opening
                    self.draw_menu(ov);
                }
            }
            Effect::Close => {
                actions::to_daemon(input, lume_core::input::CAPTURE_OFF);
                if ov.menu_drawn || ov.stopped_for_menu {
                    self.close_sysmenu(pid, ov);
                } else {
                    self.draw_menu(ov);
                }
                if let Some(p) = ov.paused.take() {
                    actions::resume(p, self.ra_port, pid);
                }
                // the unpause reaches RetroArch before any slot command
                ov.queue.hold_until(Instant::now() + slots::GAP);
            }
            // after the Close: the picture of the slot is the game's, not the menu's (D10)
            Effect::SaveState => self.queue_state(ov, true),
            Effect::LoadState => self.queue_state(ov, false),
            // RetroArch follows when the menu closes (the game is stopped under it)
            Effect::Slot(d) => self.slot_step(ov, pid, d, false),
            Effect::Reset => {
                // RetroArch: the RESET while still paused, then the unpause (reset_retroarch)
                if let (Some(lume_core::runner::ActionForm::RetroarchPause), Some(lume_core::runner::ActionForm::RetroarchCmd(cmd))) =
                    (l.action("pause"), l.action("reset"))
                {
                    let paused = ov.paused.take();
                    self.menu_effect(Effect::Close, l, pid, input, ov);
                    if paused == Some(actions::Paused::Stopped) {
                        actions::resume(actions::Paused::Stopped, self.ra_port, pid);
                    }
                    actions::reset_retroarch(self.ra_port, cmd, paused == Some(actions::Paused::Toggle), &log);
                    return;
                }
                self.menu_effect(Effect::Close, l, pid, input, ov);
                if !actions::run(l.action("reset"), self.ra_port, pid, input, &log) {
                    log(&format!("action reset not supported by runner {}", l.runner));
                }
            }
            Effect::Quit => {
                self.menu_effect(Effect::Close, l, pid, input, ov);
                self.pending_end.set(Some(End::MenuQuit));
            }
            // the call to another console (lume-link 5.3, 5.4); the caller redraws the menu
            Effect::Call => self.call_start(ov, pid),
            Effect::CallCancel => self.call_cancel(ov),
            Effect::Find => self.find_start(ov, pid),
            Effect::FindCancel => {
                ov.search = None;
                linkcall::end_search(&self.runtime);
                log("link: the search on the cable was cancelled in the menu");
            }
            Effect::ForceClose => {
                actions::to_daemon(input, lume_core::input::CAPTURE_OFF);
                // the game's screen back before the kill (the plane keeps our buffer otherwise)
                if ov.menu_drawn {
                    self.undraw_menu(ov);
                } else {
                    self.draw_menu(ov);
                }
                self.pending_end.set(Some(End::ForceClose));
            }
        }
    }

    fn force_kill(&self, cg: Option<&proc::GameCgroup>, pid: libc::pid_t) {
        match cg {
            Some(c) if c.kill() => {}
            _ => {
                log("cgroup unavailable: killing the process group");
                proc::kill_group(pid, libc::SIGKILL);
            }
        }
    }

    /// The game-end hook (game-experience-tuning 18.8): LUME_GAME_END, else
    /// /usr/libexec/lume/game-end, with the runner id, after any end of a game (a kill
    /// included), outside the game's cgroup, which is empty by now. It writes back what the
    /// game left in RAM (the port home). Waited for up to GAME_END_WAIT, then reaped in the
    /// background; nothing when it is not installed.
    fn game_end_hook(&mut self, l: &Launch) {
        if l.menu {
            return;
        }
        let hook = env_path("LUME_GAME_END", "/usr/libexec/lume/game-end");
        if !hook.exists() {
            return;
        }
        match proc::spawn(&[hook.to_string_lossy().into_owned(), l.runner.clone()]) {
            Ok(c) => {
                if proc::poll(&[c.pidfd.as_raw_fd()], Some(GAME_END_WAIT))[0] {
                    proc::reap(c.pid);
                } else {
                    log("game-end hook still running: left in the background");
                    self.helpers.push(c.pid);
                }
            }
            Err(e) => log(&format!("game-end hook not started: {e}")),
        }
    }

    /// playcount, lastplayed and the core of the changed save state slots, in the background.
    fn touch(&mut self, l: &Launch, slots: &[String]) {
        let mut argv = vec![self.index.to_string_lossy().into_owned(), "--touch".into(), l.system.clone(), l.path.clone()];
        if !l.core.is_empty() && !slots.is_empty() {
            argv.push("--core".into());
            argv.push(l.core.clone());
            argv.push("--slots".into());
            argv.push(slots.join(","));
        }
        match proc::spawn(&argv) {
            Ok(c) => self.helpers.push(c.pid),
            Err(e) => log(&format!("lume-index --touch not started: {e}")),
        }
    }
}

fn main() -> ExitCode {
    let mut run = match Run::from_env() {
        Ok(r) => r,
        Err(e) => {
            log(&format!("cannot start: {e}"));
            return ExitCode::FAILURE;
        }
    };
    loop {
        let Some(exit) = run.run_ui() else {
            return ExitCode::SUCCESS;
        };
        let code = match exit {
            Exit::Code(0) => {
                run.status("off");
                return ExitCode::SUCCESS;
            }
            // the session reboots on 66 as it powers off on 0
            Exit::Code(EXIT_RESTART) => {
                run.status("off");
                return ExitCode::from(EXIT_RESTART as u8);
            }
            Exit::Code(c @ (EXIT_LAUNCH | EXIT_MENU)) => c,
            other => {
                log(&format!("interface ended with {}", other.describe()));
                return ExitCode::FAILURE;
            }
        };
        let file = run.runtime.join("launch");
        let parsed = std::fs::read_to_string(&file).map_err(|e| e.to_string()).and_then(|t| launch::parse(&t));
        let _ = std::fs::remove_file(&file);
        match parsed {
            Ok(mut l) => {
                l.menu |= code == EXIT_MENU;
                let mut next = Some(l);
                // the same game may open again at once as a member of an automatic match (5.5)
                while let Some(mut l) = next.take() {
                    // a reopen that never finished (the console went off) left the user's
                    // state of a slot aside: back before a game alone
                    if run.resume_slot.is_none() && !l.menu && !l.states.is_empty() {
                        let n = linkrun::restore_left_behind(&l.states);
                        if n > 0 {
                            log(&format!("link: {n} state file(s) set aside by an unfinished reopen put back"));
                        }
                    }
                    // a match with another console (lume-link 6.1), or a game alone that may
                    // host one later (5.3) or link by itself on the direct cable (5.5)
                    run.link = match run.link_session(&mut l) {
                        Ok(s) => s,
                        Err(why) => {
                            // a start without the game that cannot work (P-150): back to the
                            // launcher, which shows why
                            run.no_game_refused(&why);
                            continue;
                        }
                    };
                    run.auto_offer = run.auto_offer_of(&l);
                    run.auto_way = run.auto_offer.as_ref().and_then(|_| run.auto_way_of(&l));
                    run.link_standby(&mut l);
                    let go_on = run.run_game(&l);
                    // the saves of a game-less start go with it (P-150)
                    if l.path.is_empty() && run.link.is_some() {
                        let _ = std::fs::remove_dir_all(run.runtime.join(linkrun::NO_GAME_DIR));
                    }
                    // the core options file of the session goes with the game
                    run.link = None;
                    run.auto_offer = None;
                    run.auto_way = None;
                    if !go_on {
                        return ExitCode::SUCCESS;
                    }
                    next = run.reopen.take();
                }
            }
            Err(e) => log(&format!("launch request refused: {e}")),
        }
    }
}
