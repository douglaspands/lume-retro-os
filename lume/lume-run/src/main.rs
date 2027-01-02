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
//! A game of card 2 (second-card, card2.rs) opens only with the lock of the card and `slot2
//! ready`, and ends when the card comes out (not when only lume-card stopped).
//!
//! Environment (defaults in parentheses): LUME_UI (/usr/bin/lume-ui), LUME_INDEX
//! (/usr/bin/lume-index), LUME_CGROUP (/sys/fs/cgroup/lume), LUME_INPUT_SOCK
//! (/run/lume/input.sock), LUME_RA_PORT (55355), LUME_RUN (/run/lume), LUME_GAME_END
//! (/usr/libexec/lume/game-end), LUME_MOUNTINFO (/proc/self/mountinfo)
//! and LUME_SYS_DEV_BLOCK (/sys/dev/block) for card 2, LUME_SAVE_WAIT_MS (5000: how long a save may take before its
//! failure notice, slots.rs), XDG_RUNTIME_DIR;
//! for the game's environment (gameenv.rs) LUME_STORAGE (/storage), TIMEZONE_FILE
//! (/etc/timezone) and ZONEINFO_DIR (/usr/share/zoneinfo).
//!
//! This file has the start, the interface, the game loop, the input messages and the menu's
//! effects; the other methods of [`Run`] live in run/ by subject (run.rs lists them).

mod actions;
mod card2;
mod events;
mod gameenv;
mod hud;
mod launch;
mod linkcall;
mod linkrun;
mod loading;
mod lowbat;
mod menu;
mod proc;
mod run;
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
/// The first look at the battery after a game starts: it has a screen and lume-menu by then.
const LOWBAT_FIRST: Duration = Duration::from_secs(10);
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
    /// card 2, in use by the game that runs (run/card2.rs); None for a game of card 1
    card2: Option<card2::Use>,
    /// `lume-index --touch` of that game, which writes on the card after it
    card2_touch: Option<proc::Child>,
    /// the lock of the game of card 2 that ended, until lume-index does
    releasing: Option<run::card2::Releasing>,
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
    /// the pad the game opened with, where the system has more than one (controller-profiles D6)
    pad: Option<String>,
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
    /// closed for another console's invitation, accepted over it (run/invited.rs)
    Invited,
    /// card 2, where the game is, came out (second-card D11)
    CardOut,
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
            End::Invited => "invited",
            End::CardOut => "card-out",
        }
    }
}

impl Overlay {
    /// A pause just made or found; one found after a resume that did not work is ours to undo.
    fn whose(&mut self, p: actions::Paused) -> actions::Paused {
        let ours = std::mem::take(&mut self.left_paused);
        if ours && p == actions::Paused::Already {
            return actions::Paused::Toggle;
        }
        p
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
    /// our last resume did not work: a pause found now is still ours, not the user's
    left_paused: bool,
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
    /// since when that `serving` waits for the server of the match to listen
    link_serve_since: Option<Instant>,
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
    /// the Controls screen (msx-core 5.3); None: no line for this game
    controls: Option<run::keys::Controls>,
    /// the button profiles of the open game (controller-profiles 3.2); None: no line
    buttons: Option<run::pads::Buttons>,
    /// a native game called and closes to open again in the match: the invitation, its `link=`
    restart: Option<(u32, String)>,
    /// another console's invitation on the screen over this game, the last one shown, and the
    /// state of lume-link changed since the last look (run/invited.rs)
    invited: Option<u32>,
    invite_seen: Option<u32>,
    invite_look: bool,
    /// the low battery notice over the game (lowbat.rs): the battery read every 30 s
    lowbat: lowbat::LowBattery,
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
        ExternalStates { info: lume_core::rundir::state_info(runtime), slot: lume_core::rundir::state_slot(runtime) }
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
    let tm = lume_core::time::local_tm(lume_core::time::now());
    format!("{:02}{:02}{:02}-{:02}{:02}{:02}", tm.tm_year % 100, tm.tm_mon + 1, tm.tm_mday, tm.tm_hour, tm.tm_min, tm.tm_sec)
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

/// The card of the game when both cards have it (second-card D6), as the launcher left it for the
/// loading screens. A start without a game leaves nothing there: what is of another game or card
/// does not count.
fn repeated_on(l: &Launch) -> Option<lume_core::gameid::Card> {
    if l.path.is_empty() {
        return None;
    }
    lume_core::loading::GameInfo::card_of_repeated(&lume_core::paths::runtime()).filter(|c| *c == l.card)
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
    let game = if l.on_card_2() {
        // its choices are on its card (second-card D19)
        lume_core::power::Message::card2_game(&l.root().power_conf(), &l.system, &core, &l.path)
    } else {
        let key = if l.path.is_empty() { String::new() } else { lume_core::power::game_key_of(&l.system, &l.path) };
        lume_core::power::Message::Game { system: l.system.clone(), core, key }
    };
    // the loading screen is up: the top clock until the game's first frame (fast-boot D12)
    lume_core::power::notify(&lume_core::power::Message::Loading(true));
    lume_core::power::notify(&game);
}

/// `end` to the power FIFO, once the game's cgroup is empty.
fn power_end(l: &Launch) {
    if !l.menu {
        lume_core::power::notify(&lume_core::power::Message::End);
    }
}

/// The net under the saves (game-experience-tuning 18.9): after any end of a game, what it
/// left in the page cache of the card goes to it (`sync -f /storage`, syncfs of LUME_STORAGE; for
/// a game of card 2, that card too). Nothing dirty, nothing written: the card is not woken for
/// nothing.
fn sync_storage(dir: &Path) {
    match std::fs::File::open(dir) {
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
        let runtime = lume_core::paths::runtime();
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
            let ui_cache = lume_core::rundir::mesa_ui(&runtime);
            let _ = std::fs::create_dir_all(&ui_cache);
            std::env::set_var("MESA_SHADER_CACHE_DIR", &ui_cache);
            shadercache::ShaderCache::new(card, lume_core::rundir::mesa_games(&runtime))
        });
        Ok(Run {
            ui: env_path("LUME_UI", "/usr/bin/lume-ui"),
            index: env_path("LUME_INDEX", "/usr/bin/lume-index"),
            cgroup_base: env_path("LUME_CGROUP", "/sys/fs/cgroup/lume"),
            input_sock: lume_core::paths::input_sock(),
            ra_port: std::env::var("LUME_RA_PORT").ok().and_then(|p| p.parse().ok()).unwrap_or(55355),
            events: events::Events::new(&lume_core::events::logs_dir()),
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
            card2: None,
            card2_touch: None,
            releasing: None,
        })
    }

    fn status(&self, s: &str) {
        // read by lume-logd for the frontend state (ui, game:<runner>)
        lume_core::rundir::write_status(&self.runtime, s);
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
            // the game of card 2 that ended: its lock goes as soon as lume-index is done
            self.card2_settle(false);
            let releasing = self.releasing_fd();
            let wait = if self.helpers.is_empty() && releasing.is_none() { None } else { Some(Duration::from_secs(1)) };
            let fds: Vec<RawFd> = [child.pidfd.as_raw_fd(), self.sig.as_raw_fd()].into_iter().chain(releasing).collect();
            let r = proc::poll(&fds, wait);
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
        // the background work that can wait stops while a game is open (emulator-code-tuning 7.10).
        // RetroArch's own menu is not a game, and it reads the lists the background makes
        let game_lock = if l.menu {
            None
        } else {
            lume_core::gamelock::GameLock::take(&self.runtime).map_err(|e| log(&format!("no game lock, the background goes on: {e}"))).ok()
        };
        let cg = proc::GameCgroup::create(&self.cgroup_base, self.games);
        let before = states::snapshot(&l.states);
        let started = Instant::now();
        // power service: the scenario changes before the game's exec (non-blocking, never fails)
        power_game(l);
        // the core's "waits for a link" file of a game before this one (a crashed core) does not
        // count for this one (5.7)
        lume_core::signals::clear_want(&self.runtime);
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
        // what the menu offers for this game alone; a game opened as a match has neither
        let catalog = if l.menu || self.link.is_some() { None } else { lume_core::catalog::Catalog::load(&lume_core::paths::catalog()).ok() };
        // a game that lives by the clock says here how long the time away takes (tamagotchi-core D4)
        let away = catalog
            .as_ref()
            .and_then(|c| c.system(&l.system))
            .filter(|s| s.needs_clock && load_pub.is_some())
            .map(|_| lume_core::progress::dir().join(loading::AWAY_FILE));
        if let Some(p) = &away {
            let _ = std::fs::remove_file(p);
            gameenv::set_var(&mut env, "LUME_LOAD_AWAY", p.as_os_str().as_bytes());
        }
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
            loading::LoadWatch::start(p, port, Some(look), away, Instant::now())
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
            menu: menu::Menu::new(&lang, &app, &game_title(l), l.action("reset").is_some()).with_card(repeated_on(l)),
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
            left_paused: false,
            slots: game_slots(l, &external),
            queue: slots::Queue::default(),
            save_wait: None,
            link_watch: self.link.as_ref().map(|_| linkrun::Watch::default()),
            link_end_sent: false,
            link_invite: None,
            link_served: false,
            link_serve_since: None,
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
            call_game: catalog.as_ref().and_then(|c| self.call_game_of(c, l)),
            controls: catalog.as_ref().and_then(|c| run::keys::Controls::of(c, l)),
            buttons: None,
            call: None,
            call_since: None,
            call_copied: false,
            call_match: false,
            search: None,
            restart: None,
            invited: None,
            invite_seen: None,
            invite_look: true,
            // its first look after the game has had time to open (lume-menu draws then)
            lowbat: lowbat::LowBattery::new(std::path::Path::new("/"), &lume_core::powerstate::state_path(), Instant::now() + LOWBAT_FIRST),
        };
        // the invitations of the other consoles (run/invited.rs), over any game
        let link_state = run::invited::StateWatch::new(&lume_core::link::state_path());
        // a game that links by itself (5.5): lume-link told of it; the flag usb-gadget probes the
        // cable by follows the game's link menu (5.7, link_rules_tick); any other game is busy
        // for the invitations (D15)
        // (a game that links by itself is told at its first frame, in the loop: RetroArch answers
        // no command before it, and a match begun then failed, 2026-12-24)
        if ov.auto.is_none() && !l.menu && self.link.is_none() {
            self.link_busy(true);
        }
        // a game opened as a match: the performance mode from its start (5.7)
        self.link_rules_tick(&mut ov, child.pid);
        // a match (D8): no Reset and no Load state in the menu
        ov.menu.set_linked(self.link.is_some());
        ov.menu.set_controls(ov.controls.is_some());
        let (buttons, pads) = run::pads::Buttons::of(catalog.as_ref(), l, self.link.as_ref().and_then(|s| s.pad.as_deref()), &ov.lang).unzip();
        ov.buttons = buttons;
        ov.menu.set_pads(pads);
        // lume-menu now, so its buffers are made as soon as the game has a screen, before the
        // game fills the CMA (device-fixes 9.14); idle on its stdin after that
        if self.menu_bin().is_some() {
            self.server(&mut ov, child.pid);
        }
        // the bar stays on from one game to the next (D6), in any runner: the system draws it
        if !l.menu && lume_core::rundir::hud_shown(&self.runtime) {
            self.hud_show(&mut ov, child.pid, true);
        }
        let mut end = End::Normal;
        // the exit screen (lume-menu --loading exit) of this game, started once
        let mut exit_screen = false;
        // the power service was told the loading screen left (fast-boot D12)
        let mut loaded = false;
        let mut deadline: Option<Instant> = None;
        // an end asked while the game still loads (doom-core 4.6): RetroArch drops a QUIT that
        // comes before its first frame, so the end is asked at the first frame (or at this
        // time, whichever comes first), and the kill timeout counts from there
        let mut quit_pending: Option<Instant> = None;
        let mut session_stop = false;
        // card 2 is not there any more: nothing is written on it, nor in its place
        let mut card_out = false;
        let mut next_tick = Instant::now() + TICK;
        let exit = loop {
            // before the wait, which may be long: the first frame came, or nothing can tell it
            if !loaded && deadline.is_none() && quit_pending.is_none() && load.as_ref().is_none_or(|w| w.finished()) {
                loaded = true;
                if !l.menu {
                    lume_core::power::notify(&lume_core::power::Message::Loading(false));
                }
                self.auto_tick(&mut ov, l, child.pid);
            }
            if loaded && ov.invite_look && deadline.is_none() && quit_pending.is_none() {
                ov.invite_look = false;
                self.invited_look(&mut ov, l, child.pid, input.as_ref().map(|i| i.as_raw_fd()));
            }
            self.keys_look(&mut ov);
            let mut fds = vec![child.pidfd.as_raw_fd(), self.sig.as_raw_fd()];
            if let Some(i) = &input {
                fds.push(i.as_raw_fd());
            }
            let link_idx = link_state.as_ref().map(|w| {
                fds.push(w.fd());
                fds.len() - 1
            });
            // the state of lume-card, for a game of card 2: an event, never a poll
            let card_idx = self.card2.as_ref().map(|c| {
                let from = fds.len();
                fds.extend(c.fds());
                from..fds.len()
            });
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
            // card 2 itself, only while lume-card says nothing
            let card_wake = self.card2.as_ref().and_then(|c| c.wake());
            if let Some(c) = card_wake {
                wake = Some(wake.map_or(c, |w| w.min(c)));
            }
            if ov.controls.as_ref().is_some_and(|c| c.reading()) {
                let k = Instant::now() + run::keys::LOOK_EVERY;
                wake = Some(wake.map_or(k, |w| w.min(k)));
            }
            // the battery, every 30 s (the low battery notice)
            let lb = ov.lowbat.wake();
            wake = Some(wake.map_or(lb, |w| w.min(lb)));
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
            let card_look = card_idx.is_some_and(|i| r[i].contains(&true)) || card_wake.is_some_and(|w| Instant::now() >= w);
            if let (Some(c), true) = (self.card2.as_mut(), card_look) {
                c.drain();
                match c.look(&mut self.helpers) {
                    card2::Look::Ready => {
                        if let Some(u) = c.unsaved.take().filter(|u| u.take(&self.runtime)) {
                            log("card 2: a save or a state did not reach the card: the player is told");
                            let n = card2::unsaved_notice(&ov.lang, &u);
                            self.notice(&mut ov, child.pid, &n);
                        }
                    }
                    // its files are gone: killed at once, with everything it started
                    card2::Look::Out => {
                        log("card 2 came out: killing the game");
                        end = End::CardOut;
                        card_out = true;
                        if ov.menu.is_open() {
                            actions::to_daemon(input.as_ref().map(|i| i.as_raw_fd()), lume_core::input::CAPTURE_OFF);
                        }
                        self.force_kill(cg.as_ref(), child.pid);
                        break self.reap_killed(&child);
                    }
                    // lume-card stopped, the card is there: not the player's fault
                    card2::Look::Silent => {
                        if c.tell() {
                            log("lume-card says nothing any more, card 2 is there: the game goes on");
                            self.events.card_silent();
                        }
                    }
                }
            }
            if let Some(w) = load.as_mut() {
                if load_idx.is_some_and(|i| r[i]) {
                    w.on_readable();
                }
                w.tick(Instant::now());
            }
            if let (Some(w), true) = (&link_state, link_idx.is_some_and(|i| r[i])) {
                w.drain();
                ov.invite_look = true;
            }
            if input.is_some() && r.get(2) == Some(&true) {
                let fd = input.as_ref().map(|i| i.as_raw_fd());
                match fd.and_then(proc::read_message) {
                    Some(m) => match lume_core::input::parse(&m) {
                        Some(msg) if deadline.is_none() && quit_pending.is_none() => {
                            match self.on_message(msg, l, child.pid, fd, &mut ov) {
                                Some(e @ (End::QuitCombo | End::MenuQuit | End::Invited)) => {
                                    end = e;
                                    quit = true;
                                }
                                Some(End::ForceClose) => {
                                    log("force close: the application did not answer");
                                    end = End::ForceClose;
                                    self.force_kill(cg.as_ref(), child.pid);
                                    break self.reap_killed(&child);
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
                // the low battery notice, once per discharge, over the game that keeps running
                if let Some(pct) = ov.lowbat.check(Instant::now()) {
                    log(&format!("battery {pct}%: low battery notice"));
                    let n = lowbat::notice(&ov.lang, pct);
                    self.notice(&mut ov, child.pid, &n);
                }
                self.slot_work(l, child.pid, input.as_ref().map(|i| i.as_raw_fd()), &mut ov);
                // 5.8: RetroArch's answer to the join in the running game
                self.join_work(&mut ov, l, child.pid);
                // 5.5: the state of the reopen is on the card: the game closes to reopen
                if self.relink_work(&mut ov, child.pid) || ov.restart.is_some() {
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
                end = if matches!(end, End::Session | End::Relink | End::CardOut) { end } else { End::Killed };
                self.force_kill(cg.as_ref(), child.pid);
                break self.reap_killed(&child);
            }
            if Instant::now() >= next_tick {
                self.tick(&mut ov, child.pid, input.as_ref().map(|i| i.as_raw_fd()));
                if !quit && deadline.is_none() && quit_pending.is_none() {
                    if loaded {
                        self.auto_tick(&mut ov, l, child.pid);
                    }
                    self.link_rules_tick(&mut ov, child.pid);
                    self.call_tick(&mut ov, l, child.pid, input.as_ref().map(|i| i.as_raw_fd()));
                }
                next_tick = Instant::now() + TICK;
            }
        };
        // a game that ended because its files went away, before the state said so
        if !card_out && self.card2.as_mut().is_some_and(|c| c.look(&mut self.helpers) == card2::Look::Out) {
            card_out = true;
            end = if end == End::Session { end } else { End::CardOut };
        }
        if end == End::Invited {
            self.invited_hold();
        } else {
            lume_core::signals::clear_auto(&self.runtime);
        }
        // the core's cable of an automatic match (8.3) goes with the game
        linkrun::remove_cable(&self.runtime);
        // a call or a search of the menu (5.3, 5.4) still going on ends with the game
        self.call_end(&mut ov, end == End::Relink);
        if let Some((_, st, pic)) = ov.restore.take().filter(|_| !card_out) {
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
            } else if let Some((invite, link)) = ov.restart.take() {
                let mut next = l.clone();
                log(&format!("link: call: invitation {invite}: opening again as {link}"));
                next.link = Some(link);
                self.reopen = Some(next);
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
            None => {
                proc::kill_group(child.pid, libc::SIGKILL);
                // the lock of card 2 goes only when the group is gone; one that left the group
                // makes the umount say busy
                if self.card2.is_some() && !proc::wait_group(child.pid, KILL_GRACE) {
                    log("the group of the game is still there after the kill");
                }
            }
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
        sync_storage(&lume_core::paths::storage());
        // whether card 2 may be read from here on: one that hangs would hold the launcher too
        let answers = card_out || self.card2.is_none() || self.card2_written(&l.root().dir);
        if end == End::CardOut {
            self.notice_word(lume_core::signals::NOTICE_CARD2_OUT);
        }
        let secs = started.elapsed().as_secs();
        let ok = matches!(exit, Exit::Code(0)) || matches!(end, End::QuitCombo | End::MenuQuit | End::Relink | End::Invited);
        self.events.game(ok, l, end.as_str(), &exit.describe(), secs);
        // before --touch: the background gives it a moment to go first
        drop(game_lock);
        if !l.menu && !l.path.is_empty() && !card_out && answers {
            self.touch(l, &states::changed(&l.states, &before), ov.slots.as_ref().and_then(slots::Slots::code));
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
        // the top clock from here to the launcher's first frame (fast-boot D12)
        lume_core::power::notify(&lume_core::power::Message::Loading(true));
        let Some(bin) = self.menu_bin() else { return };
        let argv = [bin.to_string_lossy().into_owned(), "--loading".into(), "exit".into(), "--over".into(), pid.to_string()];
        match proc::spawn(&argv) {
            Ok(c) => self.helpers.push(c.pid),
            Err(e) => log(&format!("exit screen not started: {e}")),
        }
    }

    /// One message of the input daemon; Some(end) when the game must end.
    fn on_message(&self, msg: Message, l: &Launch, pid: libc::pid_t, input: Option<RawFd>, ov: &mut Overlay) -> Option<End> {
        match msg {
            Message::Action(Action::Quit) => return Some(End::QuitCombo),
            // the question of another console waits for its answer; only the volume, the
            // brightness and the end of the game go on over it
            Message::Action(_) if self.invited(ov) => {}
            Message::Action(Action::Hud) => {
                // any runner: the system draws the bar (lume-menu --hud)
                self.hide_hint(ov);
                let on = ov.hud.is_none();
                lume_core::rundir::set_hud_shown(&self.runtime, on);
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
                } else if !l.overlay && self.in_a_match(ov) {
                    // nobody would draw the menu, and it would take the buttons (lume-link 13.2)
                    log(&format!("fn_tap: no menu in a match of runner {}", l.runner));
                    let n = linkrun::no_menu_notice(&ov.lang);
                    self.notice(ov, pid, &n);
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
                    let r = actions::pause(l.action("pause"), self.ra_port, pid, &log);
                    ov.sleep_paused = Some(ov.whose(r.paused));
                }
                actions::to_daemon(input, &lume_core::sleep::suspend_ok(seq));
            }
            Message::Sleep(lume_core::sleep::Notice::Resume(_)) => {
                // only the pause made here is undone: a game the user had paused stays paused
                if let Some(p) = ov.sleep_paused.take() {
                    ov.left_paused = !actions::resume(p, self.ra_port, pid, &log);
                }
                ov.invite_look = true;
            }
            Message::Sleep(lume_core::sleep::Notice::Wait(_)) => {
                let n = lowbat::sleep_waits(&ov.lang);
                self.notice(ov, pid, &n);
            }
            Message::Sleep(lume_core::sleep::Notice::Stay(_)) => {
                let n = lowbat::sleep_cancelled(&ov.lang);
                self.notice(ov, pid, &n);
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
                // (an invitation over a game whose match is over: lume-link has no match here)
                if self.in_a_match(ov) && !self.invited(ov) {
                    // a match (D8): one side stopped drops the other, so no pause and no
                    // SIGSTOP; lume-menu draws on a plane of its own over the running game
                    // (RetroArch's widget is the reserve). The controls are taken: the
                    // buttons do not reach the game.
                    actions::to_daemon(input, lume_core::input::CAPTURE_ON);
                    if !self.open_live_menu(pid, ov) {
                        self.draw_menu(ov);
                    }
                    return;
                }
                let r = actions::pause(l.action("pause"), self.ra_port, pid, &log);
                ov.paused = Some(ov.whose(r.paused));
                if r.unresponsive {
                    ov.menu.set_unresponsive();
                }
                // D14: drawn by the system on any runner, frozen or not; the widget otherwise
                if !self.open_sysmenu(pid, ov) && !l.overlay {
                    let why = if self.menu_bin().is_some() { "lume-menu could not draw it" } else { "no lume-menu" };
                    log(&format!("menu not shown: {why} and runner {} draws no overlay", l.runner));
                    ov.menu.state = menu::State::Closed;
                    if let Some(p) = ov.paused.take() {
                        ov.left_paused = !actions::resume(p, self.ra_port, pid, &log);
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
                    ov.left_paused = !actions::resume(p, self.ra_port, pid, &log);
                }
                self.pads_commit(ov, pid);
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
                        actions::resume(actions::Paused::Stopped, self.ra_port, pid, &log);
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
            Effect::Call => self.call_start(ov, l, pid),
            Effect::CallCancel => self.call_cancel(ov),
            Effect::Keys => self.keys_open(ov),
            Effect::KeysSave => self.keys_save(ov),
            Effect::Find => self.find_start(ov, pid),
            Effect::InviteRefuse => self.invited_refuse(ov),
            Effect::InviteAccept => {
                self.invited_accept(ov);
                self.menu_effect(Effect::Close, l, pid, input, ov);
                self.pending_end.set(Some(End::Invited));
            }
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

    /// playcount, lastplayed, the core of the changed save state slots and the code an external
    /// emulator names the files of the game with, in the background.
    fn touch(&mut self, l: &Launch, slots: &[String], code: Option<lume_core::gamefiles::Code>) {
        let mut argv = vec![self.index.to_string_lossy().into_owned(), "--touch".into(), l.system.clone(), l.path.clone()];
        // the card of the game (second-card D4); a lume-index that does not know the option
        // refuses it, and the entry of the same name on card 1 is not touched
        if l.card != lume_core::gameid::Card::One {
            argv.push("--card".into());
            argv.push(l.card.name().into());
        }
        if let Some(c) = code {
            argv.extend(["--code".into(), c.states, "--code-slots".into(), c.slots.to_string()]);
        }
        if !l.core.is_empty() && !slots.is_empty() {
            argv.push("--core".into());
            argv.push(l.core.clone());
            argv.push("--slots".into());
            argv.push(slots.join(","));
        }
        match proc::spawn(&argv) {
            // the lock of card 2 waits for it (card2_release)
            Ok(c) if l.on_card_2() => {
                if let Some(old) = self.card2_touch.replace(c) {
                    self.helpers.push(old.pid);
                }
            }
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
        let parsed = lume_core::rundir::take_launch(&run.runtime).map_err(|e| e.to_string()).and_then(|t| launch::parse(&t));
        match parsed {
            Ok(mut l) => {
                l.menu |= code == EXIT_MENU;
                let mut next = Some(l);
                // the same game may open again at once as a member of an automatic match (5.5)
                while let Some(mut l) = next.take() {
                    // card 2 before anything is written or started (second-card D5)
                    if let Err(r) = run.card2_take(&l) {
                        run.card2_refused(&l, &r);
                        continue;
                    }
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
                        let _ = std::fs::remove_dir_all(lume_core::rundir::single_pak(&run.runtime));
                    }
                    // the core options file of the session goes with the game
                    run.link = None;
                    run.auto_offer = None;
                    run.auto_way = None;
                    if !go_on {
                        return ExitCode::SUCCESS;
                    }
                    next = run.reopen.take();
                    // the game that reopens keeps the card
                    if next.is_none() {
                        run.card2_release();
                    }
                }
            }
            Err(e) => log(&format!("launch request refused: {e}")),
        }
    }
}
