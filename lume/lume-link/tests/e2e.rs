//! End to end on the PC (task 9.6): two simulated consoles on loopback, each with the real
//! `lume-link` (started with the command line `usb-gadget` uses), the real `lume-run`, a fake
//! interface (the launcher: it writes the request lines of task 5.2 and the launch files), a
//! fake RetroArch (its frontend script and its network command port), a fake `lume-menu` (the
//! notices) and a fake power service (the FIFO, `match on/off`). Every console lives in its own
//! temporary root (`LUME_RUN`, `XDG_RUNTIME_DIR`, `LUME_STORAGE`), removed at the end.
//!
//! The parts have their own tests (tests/session.rs, lume-run/tests/run.rs, the shell tests of
//! usb-gadget, the power service's); these look at what goes BETWEEN them: the command line
//! `usb-gadget` gives `lume-link`, the request lines `lume-run` and the launcher write, the
//! state file `lume-run` and the launcher read, the commands RetroArch gets.
//!
//! `lume-link` is this package's binary; `lume-run` is built from the same workspace (a no-op
//! when `cargo test` of the workspace built it already).
//!
//! `cargo test --manifest-path lume/Cargo.toml -p lume-link --test e2e`

use std::cell::RefCell;
use std::fs;
use std::io::{BufRead, BufReader, Read, Write};
use std::net::{Ipv4Addr, SocketAddr, TcpListener, TcpStream, UdpSocket};
use std::os::fd::{FromRawFd, OwnedFd};
use std::os::unix::ffi::OsStrExt;
use std::os::unix::fs::{OpenOptionsExt, PermissionsExt};
use std::path::{Path, PathBuf};
use std::process::{Child, Command, Stdio};
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::{Arc, Mutex, OnceLock};
use std::time::{Duration, Instant};

use lume_core::catalog::{Catalog, LinkRole};
use lume_core::link::{self, Body, Console as Hello, LinkState, Message, Phase, Reason, Request, NO_MEMBER, VERSION};
use lume_core::linkmatch::{self, MatchInput, MATCH_PORT};

/// A title no log may carry (it comes from the other console).
const TITLE: &str = "Secret Title";
const BUILD: &str = "20261221-000000";
/// Generous: every test of the workspace may run at once on a loaded PC.
const LIMIT: Duration = Duration::from_secs(25);
const SNES: &str = "snes9x2005_plus_lume";
const GPSP: &str = "gpsp_lume";
const GAMBATTE: &str = "gambatte_lume";
/// RetroArch's actions the launcher gives a RetroArch game.
const RA_ACTIONS: &str = "overlay=retroarch\naction=pause retroarch-pause\naction=app_menu retroarch-cmd:MENU_TOGGLE\n\
action=reset retroarch-cmd:RESET\naction=save_state retroarch-cmd:SAVE_STATE\naction=load_state retroarch-cmd:LOAD_STATE\n";

fn repo() -> PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR")).join("../..")
}

fn catalog_path() -> PathBuf {
    repo().join("aports/lume-games/files/usr/share/lume/systems.json")
}

fn catalog() -> Catalog {
    Catalog::load(&catalog_path()).unwrap()
}

/// `lume-run` of this workspace, built once per test run in the same target folder.
fn lume_run_bin() -> &'static Path {
    static BIN: OnceLock<PathBuf> = OnceLock::new();
    BIN.get_or_init(|| {
        // <target>/<profile>/lume-link: lume-run goes next to it
        let profile = Path::new(env!("CARGO_BIN_EXE_lume-link")).parent().expect("the profile folder").to_path_buf();
        let mut c = Command::new(std::env::var_os("CARGO").unwrap_or_else(|| "cargo".into()));
        c.args(["build", "--quiet", "--offline", "-p", "lume-run", "--bin", "lume-run", "--manifest-path"])
            .arg(repo().join("lume/Cargo.toml"))
            .env("CARGO_TARGET_DIR", profile.parent().unwrap());
        if profile.file_name().is_some_and(|n| n == "release") {
            c.arg("--release");
        }
        let st = c.status().expect("cargo builds lume-run");
        assert!(st.success(), "lume-run did not build");
        let bin = profile.join("lume-run");
        assert!(bin.is_file(), "no {}", bin.display());
        bin
    })
}

fn wait_until(what: &str, mut f: impl FnMut() -> bool, why: impl Fn() -> String) {
    let t = Instant::now();
    while !f() {
        assert!(t.elapsed() < LIMIT, "waited {LIMIT:?} for {what}\n{}", why());
        std::thread::sleep(Duration::from_millis(25));
    }
}

fn alive(pid: i32) -> bool {
    match fs::read_to_string(format!("/proc/{pid}/stat")) {
        Ok(stat) => !stat.rsplit(')').next().unwrap_or("").trim_start().starts_with('Z'),
        Err(_) => false,
    }
}

fn write_exec(p: &Path, text: &str) {
    fs::write(p, text).unwrap();
    fs::set_permissions(p, fs::Permissions::from_mode(0o755)).unwrap();
}

/// Replaces `p` whole (the fakes poll for it).
fn put(p: &Path, text: &str) {
    let tmp = p.with_extension("tmp");
    fs::write(&tmp, text).unwrap();
    fs::rename(&tmp, p).unwrap();
}

fn mkfifo(p: &Path) {
    let c = std::ffi::CString::new(p.as_os_str().as_bytes()).unwrap();
    assert_eq!(unsafe { libc::mkfifo(c.as_ptr(), 0o660) }, 0, "{}", p.display());
}

/// A SOCK_SEQPACKET listener standing in for lume-input (lume-run connects to it).
fn input_listener(path: &Path) -> OwnedFd {
    unsafe {
        let fd = libc::socket(libc::AF_UNIX, libc::SOCK_SEQPACKET, 0);
        assert!(fd >= 0);
        let mut addr: libc::sockaddr_un = std::mem::zeroed();
        addr.sun_family = libc::AF_UNIX as libc::sa_family_t;
        let b = path.as_os_str().as_bytes();
        assert!(b.len() < addr.sun_path.len(), "{}", path.display());
        for (i, c) in b.iter().enumerate() {
            addr.sun_path[i] = *c as libc::c_char;
        }
        let len = std::mem::size_of::<libc::sa_family_t>() + b.len() + 1;
        assert_eq!(libc::bind(fd, &addr as *const _ as *const libc::sockaddr, len as libc::socklen_t), 0);
        assert_eq!(libc::listen(fd, 4), 0);
        OwnedFd::from_raw_fd(fd)
    }
}

// ---- the fakes ----

/// The interface: run `n` waits for `step-<n>` (its exit code, then the launch file), as the
/// launcher waits for the player; `stop` ends it with 0.
fn fake_ui(root: &Path) -> String {
    let d = root.display();
    format!(
        "#!/bin/sh\nn=$(cat \"{d}/ui.n\" 2>/dev/null || echo 0)\nn=$((n + 1))\necho \"$n\" > \"{d}/ui.n\"\nf=\"{d}/step-$n\"\n\
         while [ ! -f \"$f\" ]; do [ -f \"{d}/stop\" ] && exit 0; sleep 0.05; done\ncode=$(head -n 1 \"$f\")\n\
         case \"$code\" in 64|65) tail -n +2 \"$f\" > \"$XDG_RUNTIME_DIR/lume/launch\" ;; esac\nexit \"$code\"\n"
    )
}

/// RetroArch's frontend script: run `n` writes its arguments (`args-<n>`), the bind address of
/// patch 0025 (`bind-<n>`) and its pid (`game`), then plays until `quit` (the player, or the
/// fake RetroArch's QUIT).
fn fake_frontend(root: &Path) -> String {
    let d = root.display();
    format!(
        "#!/bin/sh\nn=$(cat \"{d}/fe.n\" 2>/dev/null || echo 0)\nn=$((n + 1))\necho \"$n\" > \"{d}/fe.n\"\n\
         printf '%s\\n' \"${{LUME_NETPLAY_BIND:-}}\" > \"{d}/bind-$n\"\nprintf '%s\\n' \"$@\" > \"{d}/args.tmp\"\n\
         echo $$ > \"{d}/game.tmp\"\nmv \"{d}/game.tmp\" \"{d}/game\"\nmv \"{d}/args.tmp\" \"{d}/args-$n\"\n\
         while [ ! -f \"{d}/quit\" ]; do sleep 0.05; done\nrm -f \"{d}/quit\"\n"
    )
}

/// `lume-menu --serve`: every line into `menu.lines` (the notices are `note ...` lines).
fn fake_menu(root: &Path) -> String {
    let d = root.display();
    format!(
        "#!/bin/sh\nopen=\nwhile IFS= read -r l; do echo \"$l\" >> \"{d}/menu.lines\"\n\
         case \"$l\" in\n'menu -') open=; echo 'menu closed';;\n'menu '*) if [ -z \"$open\" ]; then echo 'menu ok'; open=1; fi;;\nesac\n\
         done\n"
    )
}

/// RetroArch's network command port: records every command; GET_STATUS answers that a game
/// plays, NETPLAY_CONNECT (patch 0024) answers as told (None: a RetroArch without the patch),
/// SAVE_STATE writes slot 0 of the game's states, QUIT ends the game.
struct FakeRa {
    port: u16,
    got: Arc<Mutex<Vec<String>>>,
    connect: Arc<Mutex<Option<String>>>,
    states: Arc<Mutex<Option<PathBuf>>>,
    stop: Arc<AtomicBool>,
}

impl FakeRa {
    fn new(root: &Path) -> FakeRa {
        let s = UdpSocket::bind("127.0.0.1:0").unwrap();
        s.set_read_timeout(Some(Duration::from_millis(100))).unwrap();
        let port = s.local_addr().unwrap().port();
        let (got, connect, states, stop) = (Arc::new(Mutex::new(Vec::new())), Arc::new(Mutex::new(None::<String>)), Arc::new(Mutex::new(None::<PathBuf>)), Arc::new(AtomicBool::new(false)));
        let (g, c, st, sp, quit) = (got.clone(), connect.clone(), states.clone(), stop.clone(), root.join("quit"));
        std::thread::spawn(move || {
            let mut buf = [0u8; 1024];
            while !sp.load(Ordering::Relaxed) {
                let Ok((n, from)) = s.recv_from(&mut buf) else { continue };
                let cmd = String::from_utf8_lossy(&buf[..n]).trim_end().to_string();
                if cmd == "GET_STATUS" {
                    let _ = s.send_to(b"GET_STATUS PLAYING gba,a,crc32=0", from);
                } else if let Some(args) = cmd.strip_prefix("NETPLAY_CONNECT ") {
                    if let Some(answer) = c.lock().unwrap().clone() {
                        let reply = if answer == "OK" { format!("NETPLAY_CONNECT OK {args}\n") } else { format!("NETPLAY_CONNECT {answer}\n") };
                        let _ = s.send_to(reply.as_bytes(), from);
                    }
                } else if cmd == "SAVE_STATE" {
                    if let Some(p) = st.lock().unwrap().clone() {
                        let _ = fs::write(format!("{}.state", p.display()), b"the state of the reopen");
                        let _ = fs::write(format!("{}.state.png", p.display()), b"png");
                    }
                } else if cmd == "QUIT" {
                    let _ = fs::write(&quit, "");
                }
                g.lock().unwrap().push(cmd);
            }
        });
        FakeRa { port, got, connect, states, stop }
    }

    fn answer_connect(&self, answer: &str) {
        *self.connect.lock().unwrap() = Some(answer.to_string());
    }

    /// The commands without the renewals of the widgets and the status questions.
    fn plain(&self) -> Vec<String> {
        self.got.lock().unwrap().iter().filter(|c| !c.starts_with("LUME_") && *c != "GET_STATUS").cloned().collect()
    }

    fn has(&self, cmd: &str) -> bool {
        self.plain().iter().any(|c| c == cmd)
    }
}

impl Drop for FakeRa {
    fn drop(&mut self) {
        self.stop.store(true, Ordering::Relaxed);
    }
}

/// The power service: the FIFO `$LUME_RUN/power/cmd`, read without blocking.
struct Power {
    r: fs::File,
    got: RefCell<String>,
}

impl Power {
    fn new(run: &Path) -> Power {
        fs::create_dir_all(run.join("power")).unwrap();
        let p = run.join("power/cmd");
        mkfifo(&p);
        Power { r: fs::OpenOptions::new().read(true).custom_flags(libc::O_NONBLOCK).open(&p).unwrap(), got: RefCell::new(String::new()) }
    }

    fn text(&self) -> String {
        let mut buf = [0u8; 512];
        let mut got = self.got.borrow_mut();
        while let Ok(n) = (&self.r).read(&mut buf) {
            if n == 0 {
                break;
            }
            got.push_str(&String::from_utf8_lossy(&buf[..n]));
        }
        got.clone()
    }
}

// ---- one console ----

struct Console {
    model: &'static str,
    root: PathBuf,
    ra: FakeRa,
    power: Power,
    run: RefCell<Option<Child>>,
    link: RefCell<Option<Child>>,
    steps: RefCell<u32>,
    _input: OwnedFd,
}

impl Console {
    fn new(root: PathBuf, model: &'static str) -> Console {
        for d in ["run/logs", "xdg/lume", "storage/saves", "storage/bios", "info", "home"] {
            fs::create_dir_all(root.join(d)).unwrap();
        }
        write_exec(&root.join("ui"), &fake_ui(&root));
        write_exec(&root.join("frontend"), &fake_frontend(&root));
        write_exec(&root.join("lume-menu"), &fake_menu(&root));
        let input = input_listener(&root.join("input.sock"));
        Console { model, ra: FakeRa::new(&root), power: Power::new(&root.join("run")), root, run: RefCell::new(None), link: RefCell::new(None), steps: RefCell::new(0), _input: input }
    }

    fn log_file(&self, name: &str) -> fs::File {
        fs::OpenOptions::new().create(true).append(true).open(self.root.join(name)).unwrap()
    }

    /// lume-run, with the interface waiting in the launcher.
    fn start_run(&self) {
        let r = &self.root;
        let child = Command::new(lume_run_bin())
            .env("XDG_RUNTIME_DIR", r.join("xdg"))
            .env("LUME_UI", r.join("ui"))
            .env("LUME_INDEX", "/bin/true")
            .env("LUME_RUN", r.join("run"))
            .env("LUME_INPUT_SOCK", r.join("input.sock"))
            .env("LUME_CGROUP", r.join("no-cgroup"))
            .env("LUME_STORAGE", r.join("storage"))
            .env("LUME_RA_PORT", self.ra.port.to_string())
            .env("LUME_MENU_BIN", r.join("lume-menu"))
            .env("LUME_CATALOG", catalog_path())
            .env("LUME_RA_CFG", r.join("ra.cfg"))
            .env("LUME_INFO", r.join("info"))
            .env("LUME_ARCH", "aarch64")
            .env("HOME", r.join("home"))
            .stdin(Stdio::null())
            .stdout(Stdio::null())
            .stderr(self.log_file("run.log"))
            .spawn()
            .unwrap();
        *self.run.borrow_mut() = Some(child);
    }

    /// lume-link as `usb-gadget` starts it, with the port of this test and a short retry.
    fn start_link(&self, args: Vec<String>, port: u16) {
        self.start_link_of(Path::new(env!("CARGO_BIN_EXE_lume-link")), args, port);
    }

    fn start_link_of(&self, bin: &Path, args: Vec<String>, port: u16) {
        let child = Command::new(bin)
            .args(args)
            .args(["--port", &port.to_string(), "--build", BUILD, "--retry-ms", "200"])
            .env("LUME_RUN", self.root.join("run"))
            .env("LUME_CATALOG", catalog_path())
            .env("LUME_ARCH", "aarch64")
            .stdin(Stdio::null())
            .stdout(Stdio::null())
            .stderr(self.log_file("link.log"))
            .spawn()
            .unwrap();
        *self.link.borrow_mut() = Some(child);
    }

    fn link_pid(&self) -> i32 {
        self.link.borrow().as_ref().map(|c| c.id() as i32).expect("lume-link runs")
    }

    fn signal_link(&self, sig: i32) {
        unsafe { libc::kill(self.link_pid(), sig) };
    }

    fn log(&self) -> String {
        let r = |n: &str| fs::read_to_string(self.root.join(n)).unwrap_or_default();
        format!(
            "== {} ({}) lume-run:\n{}== lume-link:\n{}== events:\n{}== state: {}== menu:\n{}== retroarch: {:?}\n== power: {:?}\n",
            self.model,
            self.root.display(),
            r("run.log"),
            r("link.log"),
            r("run/logs/events.pending"),
            r("run/link/state"),
            r("menu.lines"),
            self.ra.plain(),
            self.power.text()
        )
    }

    // -- the launcher --

    /// The next launch the interface hands lume-run.
    fn launch(&self, text: &str) {
        let mut n = self.steps.borrow_mut();
        *n += 1;
        put(&self.root.join(format!("step-{n}")), &format!("64\n{text}"));
    }

    /// A request line to lume-link (the launcher's, task 5.2).
    fn request(&self, r: &Request) {
        let cmd = self.root.join("run/link/cmd");
        wait_until("the FIFO of lume-link", || link::send_to(&cmd, r).is_ok(), || self.log());
    }

    fn state(&self) -> Option<LinkState> {
        LinkState::read(&self.root.join("run/link/state"))
    }

    fn wait_state(&self, what: &str, f: impl Fn(&LinkState) -> bool) -> LinkState {
        let mut got = None;
        wait_until(what, || { got = self.state().filter(|s| f(s)); got.is_some() }, || self.log());
        got.unwrap()
    }

    /// The save of a game, so the copy of D7 has something to copy.
    fn save(&self, system: &str, stem: &str) {
        fs::create_dir_all(self.root.join("storage/saves").join(system)).unwrap();
        fs::write(self.root.join(format!("storage/saves/{system}/{stem}.srm")), b"sram").unwrap();
    }

    fn states_prefix(&self, system: &str, stem: &str) -> PathBuf {
        let d = self.root.join("storage/states").join(system);
        fs::create_dir_all(&d).unwrap();
        d.join(stem)
    }

    /// The launch file of a RetroArch game, as the launcher writes it; `link`: the `link=` value
    /// of a match (`MatchInput::launch_value`).
    fn game_launch(&self, system: &str, core: &str, rom: &str, link: Option<&str>) -> String {
        let stem = Path::new(rom).file_stem().unwrap().to_string_lossy().into_owned();
        let prefix = self.states_prefix(system, &stem);
        *self.ra.states.lock().unwrap() = Some(prefix.clone());
        let link = link.map_or(String::new(), |l| format!("link={l}\n"));
        format!(
            "kind=game\nsystem={system}\nrunner=retroarch\ncore={core}\nquit=retroarch-cmd\ntimeout=1\npath={rom}\n{RA_ACTIONS}states={}\n{link}\
             arg={}\narg=--lume-set\narg=aspect_ratio_index=22\narg=--lume-set\narg=state_slot=0\narg=-L\narg=/usr/lib/libretro/{core}_libretro.so\n\
             arg=/storage/roms/{system}/{rom}\n",
            prefix.display(),
            self.root.join("frontend").display()
        )
    }

    /// The launch of a console without the game (P-150): no content, nothing after the core.
    fn no_game_launch(&self, system: &str, core: &str, link: &str) -> String {
        format!(
            "kind=game\nsystem={system}\nrunner=retroarch\ncore={core}\nquit=retroarch-cmd\ntimeout=1\npath=\nstates=\n{RA_ACTIONS}link={link}\n\
             arg={}\narg=--lume-set\narg=state_slot=0\narg=-L\narg=/usr/lib/libretro/{core}_libretro.so\n",
            self.root.join("frontend").display()
        )
    }

    /// The offer the launcher makes for its game (task 5.2).
    fn offer(&self, system: &str, core: &str, rom: &str) -> link::Offer {
        let dirs = lume_core::linkfit::Dirs { info: self.root.join("info"), bios: self.root.join("bios").into(), config: self.root.join("retroarch"), start: None };
        linkmatch::offer_of(&catalog(), system, core, Path::new(&format!("/storage/roms/{system}/{rom}")), &dirs, TITLE, |_| true).unwrap()
    }

    // -- the game --

    /// The arguments of the `n`th game RetroArch ran.
    fn args(&self, n: u32) -> Vec<String> {
        let p = self.root.join(format!("args-{n}"));
        wait_until(&format!("game {n} of the {}", self.model), || p.exists(), || self.log());
        fs::read_to_string(&p).unwrap().lines().map(String::from).collect()
    }

    fn bind(&self, n: u32) -> String {
        fs::read_to_string(self.root.join(format!("bind-{n}"))).unwrap().trim().to_string()
    }

    fn games(&self) -> u32 {
        fs::read_to_string(self.root.join("fe.n")).ok().and_then(|t| t.trim().parse().ok()).unwrap_or(0)
    }

    fn ui_runs(&self) -> u32 {
        fs::read_to_string(self.root.join("ui.n")).ok().and_then(|t| t.trim().parse().ok()).unwrap_or(0)
    }

    fn game_pid(&self) -> i32 {
        fs::read_to_string(self.root.join("game")).unwrap().trim().parse().unwrap()
    }

    fn game_alive(&self) -> bool {
        alive(self.game_pid())
    }

    /// The player ends the game.
    fn end_game(&self) {
        fs::write(self.root.join("quit"), "").unwrap();
    }

    /// The core enters its link menu (the gpsp and gambatte patches): `link-want` with the pid of
    /// the game.
    fn core_wants_link(&self) {
        put(&self.root.join("xdg/lume/link-want"), &format!("{}\n", self.game_pid()));
    }

    fn runtime(&self, name: &str) -> PathBuf {
        self.root.join("xdg/lume").join(name)
    }

    fn file(&self, name: &str) -> Option<String> {
        fs::read_to_string(self.runtime(name)).ok()
    }

    fn wait_file(&self, name: &str, want: Option<&str>) {
        wait_until(&format!("{name} of the {} = {want:?}", self.model), || self.file(name).as_deref() == want, || self.log());
    }

    // -- what the player sees and the power service gets --

    fn notes(&self) -> Vec<String> {
        fs::read_to_string(self.root.join("menu.lines")).unwrap_or_default().lines().filter(|l| l.starts_with("note ")).map(String::from).collect()
    }

    fn wait_note(&self, note: &str) {
        wait_until(&format!("the notice {note:?} on the {}", self.model), || self.notes().iter().any(|n| n == note), || self.log());
    }

    fn wait_power(&self, line: &str, count: usize) {
        wait_until(&format!("{count} x {line:?} to the power service of the {}", self.model), || self.power.text().matches(line).count() >= count, || self.log());
    }

    fn wait_ra(&self, cmd: &str) {
        wait_until(&format!("{cmd:?} to RetroArch of the {}", self.model), || self.ra.has(cmd), || self.log());
    }

    /// Nothing that came from the other console reaches a log.
    fn no_title_in_logs(&self) {
        for f in ["run.log", "link.log", "run/logs/events.pending"] {
            let t = fs::read_to_string(self.root.join(f)).unwrap_or_default();
            assert!(!t.contains(TITLE), "a game title in {f} of the {}", self.model);
        }
    }
}

impl Drop for Console {
    fn drop(&mut self) {
        // the launcher and the game end by themselves; then lume-run and lume-link
        let _ = fs::write(self.root.join("stop"), "");
        let _ = fs::write(self.root.join("quit"), "");
        for c in [self.run.get_mut(), self.link.get_mut()] {
            if let Some(mut child) = c.take() {
                unsafe { libc::kill(child.id() as i32, libc::SIGCONT) };
                unsafe { libc::kill(child.id() as i32, libc::SIGTERM) };
                let t = Instant::now();
                while child.try_wait().ok().flatten().is_none() && t.elapsed() < Duration::from_secs(5) {
                    std::thread::sleep(Duration::from_millis(20));
                }
                let _ = child.kill();
                let _ = child.wait();
            }
        }
        if let Some(pid) = fs::read_to_string(self.root.join("game")).ok().and_then(|t| t.trim().parse::<i32>().ok()) {
            if alive(pid) {
                unsafe { libc::kill(pid, libc::SIGKILL) };
            }
        }
    }
}

// ---- two consoles on a cable ----

/// The command line `usb-gadget` starts lume-link with (aports/lume-usb), for `role`: so a
/// change of either side that the other does not follow fails here.
fn gadget_args(role: &str, listen: &str, center: &str, model: &str) -> Vec<String> {
    let script = repo().join("aports/lume-usb/files/usr/libexec/lume/usb-gadget");
    let text = fs::read_to_string(&script).unwrap();
    let head = format!("\"$LUME_LINK\" {role} ");
    let line = text.lines().map(str::trim_start).find(|l| l.starts_with(&head)).unwrap_or_else(|| panic!("no `{head}` line in {}", script.display()));
    let cmd = line.strip_prefix("\"$LUME_LINK\" ").unwrap().split(" >").next().unwrap();
    let args: Vec<String> = cmd
        .split_whitespace()
        .map(|w| match w.trim_matches('"') {
            "$2" => listen.to_string(),
            "$3" => center.to_string(),
            "${model:-unknown}" => model.to_string(),
            a => a.to_string(),
        })
        .collect();
    assert!(!args.iter().any(|a| a.contains('$')), "usb-gadget starts lume-link with {cmd}: teach the e2e test its new words");
    args
}

/// The R36S (the USB host: the center, `a`) and the GA36 (the device: a member, `b`), on a
/// loopback address of their own.
struct Pair {
    a: Console,
    b: Console,
    ip: Ipv4Addr,
    port: u16,
    _dir: lume_core::testdir::TestDir,
}

impl Pair {
    fn new(label: &str, net: u8) -> Pair {
        let dir = lume_core::testdir::TestDir::create(&format!("lume-e2e-{label}"));
        let ip = Ipv4Addr::new(127, 55, net, 1);
        let port = TcpListener::bind((ip, 0)).unwrap().local_addr().unwrap().port();
        Pair { a: Console::new(dir.join("a"), "r36s"), b: Console::new(dir.join("b"), "ga36"), ip, port, _dir: dir }
    }

    /// The cable network is up: usb-gadget starts lume-link on both.
    fn start_links(&self) {
        let ip = self.ip.to_string();
        self.a.start_link(gadget_args("center", &ip, "", "r36s"), self.port);
        self.b.start_link(gadget_args("member", "", &ip, "ga36"), self.port);
    }

    fn log(&self) -> String {
        format!("{}{}", self.a.log(), self.b.log())
    }

    fn wait_session(&self) {
        for c in [&self.a, &self.b] {
            c.wait_state("a session of two", |s| s.phase == Phase::Session && s.members.len() == 2);
        }
    }

    /// The server of the match as lume-run gets it: the center's link address.
    fn server(&self) -> String {
        format!("{}:{MATCH_PORT}", self.ip)
    }

    /// Both consoles open a GBA game alone, its core enters its link menu (the flag for
    /// usb-gadget appears), then the cable network comes up.
    fn gba_games_wait_for_a_link(&self) {
        for c in [&self.a, &self.b] {
            c.start_run();
            c.save("gba", "a");
            c.launch(&c.game_launch("gba", GPSP, "a.gba", None));
            let args = c.args(1);
            assert!(args.contains(&"netplay_ip_port=55435".to_string()), "the standby netplay settings (5.3): {args:?}");
            c.core_wants_link();
            c.wait_file("link-auto", Some(&format!("{}\n", c.game_pid())));
        }
        self.start_links();
    }
}

fn has_pairs(args: &[String], pairs: &[&str]) {
    for kv in pairs {
        assert!(args.windows(2).any(|w| w[0] == "--lume-set" && w[1] == *kv), "--lume-set {kv}: {args:?}");
    }
}

/// The netplay arguments after the `--lume-*` pairs and before `-L`.
fn netplay(args: &[String]) -> Vec<String> {
    let start = args.iter().position(|a| a == "--host" || a == "--connect").unwrap_or_else(|| panic!("no netplay in {args:?}"));
    let end = args.iter().position(|a| a == "-L").unwrap();
    args[start..end].to_vec()
}

/// RetroArch's rules of a match (D8) and the netplay settings of the link.
const D8: &[&str] = &["input_load_state=nul", "input_reset=nul", "input_toggle_fast_forward=nul", "input_hold_fast_forward=nul",
    "netplay_public_announce=false", "netplay_nat_traversal=false", "netplay_use_mitm_server=false", "netplay_allow_pausing=false"];

// ---- the scenarios ----

#[test]
fn an_invited_two_pad_match_opens_both_games_from_the_launchers_requests() {
    let p = Pair::new("pads", 1);
    let (a, b) = (&p.a, &p.b);
    a.start_run();
    b.start_run();
    p.start_links();
    p.wait_session();
    // the launcher of the R36S invites (5.2)
    a.request(&Request::Invite { offer: a.offer("snes", SNES, "a.sfc"), port: None });
    let st = b.wait_state("the invitation", |s| s.phase == Phase::Invite);
    let invite = st.play.as_ref().unwrap().invite;
    assert_eq!(st.play.as_ref().unwrap().offer.title, TITLE, "the other screen names the game");
    b.request(&Request::Accept { invite, offer: b.offer("snes", SNES, "b.sfc") });
    // both copy the save and say ready; the center hosts: it opens its game as the server
    let sa = a.wait_state("the start, hosted here", |s| s.phase == Phase::Starting && s.play.as_ref().is_some_and(|p| p.start.is_some()));
    a.request(&Request::Ready { invite });
    b.wait_state("starting", |s| s.phase == Phase::Starting);
    b.request(&Request::Ready { invite });
    let m = MatchInput::to_serve(&sa, "snes", SNES, "a.sfc", MATCH_PORT).expect("the host opens the server");
    assert_eq!(m.launch_value(), format!("center {} pads", p.server()));
    a.launch(&a.game_launch("snes", SNES, "a.sfc", Some(&m.launch_value())));
    // lume-run says serving: the match begins on both
    let sb = b.wait_state("the match", |s| s.phase == Phase::Match);
    let m = MatchInput::from_state(&sb, "snes", SNES, "b.sfc").expect("the member joins");
    assert_eq!((m.role, m.launch_value()), (LinkRole::Member, format!("member {} pads", p.server())));
    b.launch(&b.game_launch("snes", SNES, "b.sfc", Some(&m.launch_value())));
    a.wait_state("the match", |s| s.phase == Phase::Match);
    // the netplay of the match and its rules (D6, D8) on both, the host on the link address only
    let (aa, ba) = (a.args(1), b.args(1));
    assert_eq!(netplay(&aa), ["--host", "--port", "55435"]);
    assert_eq!(netplay(&ba), ["--connect", &p.ip.to_string(), "--port", "55435"]);
    for args in [&aa, &ba] {
        has_pairs(args, D8);
        has_pairs(args, &["netplay_input_latency_frames_min=1", "run_ahead_enabled=false"]);
        assert_eq!(args.last().map(String::as_str), Some(if *args == aa { "/storage/roms/snes/a.sfc" } else { "/storage/roms/snes/b.sfc" }));
    }
    assert_eq!((a.bind(1), b.bind(1)), (p.ip.to_string(), String::new()));
    // the performance mode while the match lasts, on both, from the launch
    a.wait_power("match on\n", 1);
    b.wait_power("match on\n", 1);
    // the R36S's player ends the game: the end reaches the other console, whose game goes on
    a.end_game();
    b.wait_note("note fail 5000 The R36S left the game|The game goes on here|");
    let sb = b.wait_state("the session again", |s| s.phase == Phase::Session);
    assert_eq!(sb.reason, Some(Reason::Quit));
    assert_eq!(a.wait_state("the session again", |s| s.phase == Phase::Session).reason, Some(Reason::Quit));
    assert!(b.game_alive());
    b.wait_power("match off\n", 1);
    a.wait_power("end\n", 1);
    assert!(!b.power.text().contains("end\n"), "the GA36's game still runs: {}", b.power.text());
    a.no_title_in_logs();
    b.no_title_in_logs();
}

// ---- the pad of a match (controller-profiles D6) ----

const PCE: &str = "mednafen_pce_fast";
const TWO: &str = "lume_core_options=pce_fast_default_joypad_type_p1=2 Buttons;pce_fast_default_joypad_type_p2=2 Buttons";
const SIX: &str = "lume_core_options=pce_fast_default_joypad_type_p1=6 Buttons;pce_fast_default_joypad_type_p2=6 Buttons";

/// Who runs a version from before the pad went in the agreement.
#[derive(Clone, Copy, PartialEq)]
enum Old {
    Nobody,
    Host,
    Guest,
}

/// What crosses the cable, line by line, on its way to the center or to the member.
type Filter = fn(to_center: bool, line: &str) -> Option<String>;

/// The cable through `filter`: listens on `ip` and takes each connection to the center.
fn relay(ip: Ipv4Addr, center: SocketAddr, filter: Filter) {
    let l = TcpListener::bind((ip, center.port())).unwrap();
    std::thread::spawn(move || {
        for m in l.incoming() {
            let (Ok(m), Ok(c)) = (m, TcpStream::connect(center)) else { continue };
            for (from, mut to, to_center) in [(m.try_clone().unwrap(), c.try_clone().unwrap(), true), (c, m, false)] {
                std::thread::spawn(move || {
                    for line in BufReader::new(from).lines().map_while(Result::ok) {
                        if let Some(line) = filter(to_center, &line) {
                            if to.write_all(format!("{line}\n").as_bytes()).is_err() {
                                break;
                            }
                        }
                    }
                    let _ = to.shutdown(std::net::Shutdown::Both);
                });
            }
        }
    });
}

/// A member of before does not say `takes_pad`.
fn from_old_member(to_center: bool, line: &str) -> Option<String> {
    (!to_center || !line.contains(r#""type":"takes_pad""#)).then(|| line.to_string())
}

/// A center of before sends no pad.
fn from_old_center(to_center: bool, line: &str) -> Option<String> {
    Some(if to_center { line.to_string() } else { line.replace(r#","pad":"6btn""#, "") })
}

fn untouched(_: bool, line: &str) -> Option<String> {
    Some(line.to_string())
}

/// A center that lies about the pad, with a value that fits the format and one that does not.
fn strange_pad(to_center: bool, line: &str) -> Option<String> {
    Some(if to_center { line.to_string() } else { line.replace(r#""pad":"6btn""#, r#""pad":"evil-pad""#) })
}

fn broken_pad(to_center: bool, line: &str) -> Option<String> {
    Some(if to_center { line.to_string() } else { line.replace(r#""pad":"6btn""#, r#""pad":"6btn;evil-pad=1""#) })
}

impl Console {
    /// The choices of the card for the TurboGrafx: of the console, and of its game.
    fn choose_pad(&self, console: &str, game: &str) {
        for (dir, text) in [("systems", console), ("games", game)] {
            let d = self.root.join("storage/system/lume").join(dir);
            fs::create_dir_all(&d).unwrap();
            fs::write(d.join("pcengine.toml"), text).unwrap();
        }
    }

    fn pad_files(&self) -> [String; 2] {
        ["systems", "games"].map(|d| fs::read_to_string(self.root.join("storage/system/lume").join(d).join("pcengine.toml")).unwrap())
    }

    /// The launch of the TurboGrafx game as the launcher writes it, with the keys of the choices.
    fn pce_launch(&self, rom: &str, link: &str) -> String {
        let cat = catalog();
        let s = cat.system("pcengine").unwrap();
        let eff = lume_core::options::Options::new(self.root.join("storage/system/lume")).resolve(s, "aarch64", rom);
        let mut sets = eff.pad_keys(s).map(|k| k.sets()).unwrap_or_default();
        if eff.turbo_xy(s) {
            sets.push("lume_turbo_xy=true".into());
        }
        let sets: String = sets.iter().map(|kv| format!("arg=--lume-set\narg={kv}\n")).collect();
        self.game_launch("pcengine", PCE, rom, Some(link)).replacen("arg=-L\n", &format!("{sets}arg=-L\n"), 1)
    }
}

/// The keys of the pad among the arguments of a game.
fn pad_sets(args: &[String]) -> Vec<String> {
    args.windows(2).filter(|w| w[0] == "--lume-set" && (w[1].starts_with("lume_"))).map(|w| w[1].clone()).collect()
}

fn pad_keys(pad: &str, profile: &str) -> Vec<String> {
    let e = lume_core::catalog::Emulator::libretro(PCE);
    catalog().system("pcengine").unwrap().pad_keys(&e, pad, profile).unwrap().sets()
}

/// A match of the TurboGrafx, the R36S the host, each console with its choices already on its card;
/// returns the pad keys both games opened with. `LUME_OLD_LINK`, a `lume-link` built from before the
/// pad, runs as the old side when it is given.
fn pce_match(p: &Pair, old: Old, filter: Filter) -> [Vec<String>; 2] {
    let (a, b) = (&p.a, &p.b);
    let before = [a.pad_files(), b.pad_files()];
    let old_bin = std::env::var_os("LUME_OLD_LINK").map(PathBuf::from);
    let bin = |who: Old| match &old_bin {
        Some(b) if who == old => b.clone(),
        _ => PathBuf::from(env!("CARGO_BIN_EXE_lume-link")),
    };
    a.start_run();
    b.start_run();
    a.start_link_of(&bin(Old::Host), gadget_args("center", &p.ip.to_string(), "", "r36s"), p.port);
    a.wait_state("the search", |s| s.phase == Phase::Search);
    let cable = Ipv4Addr::new(p.ip.octets()[0], p.ip.octets()[1], p.ip.octets()[2], 2);
    relay(cable, (p.ip, p.port).into(), filter);
    b.start_link_of(&bin(Old::Guest), gadget_args("member", "", &cable.to_string(), "ga36"), p.port);
    p.wait_session();
    b.request(&Request::Invite { offer: b.offer("pcengine", PCE, "b.pce"), port: None });
    let st = a.wait_state("the invitation", |s| s.phase == Phase::Invite);
    let invite = st.play.as_ref().unwrap().invite;
    a.request(&Request::Accept { invite, offer: a.offer("pcengine", PCE, "a.pce") });
    let sa = a.wait_state("the start, hosted here", |s| s.phase == Phase::Starting && s.play.as_ref().is_some_and(|p| p.start.is_some()));
    assert_eq!(sa.takes_pad, old == Old::Nobody, "the host knows it before its game opens");
    a.request(&Request::Ready { invite });
    b.wait_state("starting", |s| s.phase == Phase::Starting);
    b.request(&Request::Ready { invite });
    let m = MatchInput::to_serve(&sa, "pcengine", PCE, "a.pce", MATCH_PORT).unwrap();
    a.launch(&a.pce_launch("a.pce", &m.launch_value()));
    let sb = b.wait_state("the match", |s| s.phase == Phase::Match);
    let m = MatchInput::from_state(&sb, "pcengine", PCE, "b.pce").unwrap();
    b.launch(&b.pce_launch("b.pce", &m.launch_value()));
    let sets = [a, b].map(|c| pad_sets(&c.args(1)));
    for (c, before) in [(a, &before[0]), (b, &before[1])] {
        assert_eq!(&c.pad_files(), before, "the choices of the {} stay", c.model);
        c.no_title_in_logs();
    }
    assert!(!p.log().contains("evil-pad"), "text of the other console");
    sets
}

const HOST_SIX: &str = "pad = \"6btn\"\nprofile = \"fight\"\n";
const TWO_BUTTONS: &str = "pad = \"2btn\"\nprofile = \"place\"\n";

#[test]
fn a_match_opens_with_the_pad_of_the_host_and_the_buttons_of_each_console() {
    // another pad and no profile for the one of the host: its first
    let p = Pair::new("pad", 20);
    p.a.choose_pad(HOST_SIX, "");
    p.b.choose_pad(TWO_BUTTONS, "");
    let [a, b] = pce_match(&p, Old::Nobody, untouched);
    assert_eq!((a, b), (pad_keys("6btn", "fight"), pad_keys("6btn", "place")));
    // the same pad in another profile, and a game with a pad of its own: the profile of the console
    let p = Pair::new("pad-profile", 21);
    p.a.choose_pad("", &format!("[\"a.pce\"]\n{HOST_SIX}"));
    p.b.choose_pad("pad = \"6btn\"\nprofile = \"fight_right\"\n", &format!("[\"b.pce\"]\n{TWO_BUTTONS}"));
    let [a, b] = pce_match(&p, Old::Nobody, untouched);
    assert_eq!((a, b), (pad_keys("6btn", "fight"), pad_keys("6btn", "fight_right")));
    // nothing chosen on the host: the six buttons of the guest do not count
    let p = Pair::new("pad-factory", 22);
    p.a.choose_pad("", "");
    p.b.choose_pad(HOST_SIX, "");
    for sets in pce_match(&p, Old::Nobody, untouched) {
        assert_eq!(sets, [TWO, "lume_turbo_xy=true"]);
    }
}

#[test]
fn a_host_opens_with_the_factory_pad_for_a_guest_of_an_older_version() {
    let p = Pair::new("pad-old-guest", 23);
    p.a.choose_pad(HOST_SIX, "");
    p.b.choose_pad("", "");
    let [a, _] = pce_match(&p, Old::Guest, from_old_member);
    assert_eq!(a, [TWO, "lume_turbo_xy=true"]);
}

#[test]
fn a_guest_opens_with_the_factory_pad_for_a_host_of_an_older_version() {
    let p = Pair::new("pad-old-host", 24);
    p.a.choose_pad("", "");
    p.b.choose_pad(HOST_SIX, "");
    let (a, b) = (&p.a, &p.b);
    let old = std::env::var_os("LUME_OLD_LINK").is_some();
    // without an old binary, a new center that says its pad, and the cable that loses it
    if !old {
        a.choose_pad(HOST_SIX, "");
    }
    let [_, sets] = pce_match(&p, if old { Old::Host } else { Old::Nobody }, from_old_center);
    assert_eq!(sets, [TWO, "lume_turbo_xy=true"]);
    assert_eq!(b.state().unwrap().pad, None);
    assert!(!b.log().contains("not one of this catalog"));
}

#[test]
fn a_pad_the_catalog_does_not_have_is_the_factory_one() {
    for (net, label, filter) in [(25, "pad-strange", strange_pad as Filter), (26, "pad-broken", broken_pad)] {
        let p = Pair::new(label, net);
        p.a.choose_pad(HOST_SIX, "");
        p.b.choose_pad(HOST_SIX, "");
        let [a, b] = pce_match(&p, Old::Nobody, filter);
        assert!(a.contains(&SIX.to_string()), "what the host opened with: {a:?}");
        assert_eq!(b, [TWO, "lume_turbo_xy=true"]);
        assert_eq!(p.b.state().unwrap().pad, None, "the text received is in no file");
    }
}

#[test]
fn an_automatic_gba_match_hosts_and_joins_in_the_running_games() {
    let p = Pair::new("gba-auto", 2);
    let (a, b) = (&p.a, &p.b);
    b.ra.answer_connect("OK");
    p.gba_games_wait_for_a_link();
    // 5.5: the center hosts in place, the member joins in place (5.8)
    a.wait_ra("NETPLAY_HOST_TOGGLE");
    b.wait_ra(&format!("NETPLAY_CONNECT {} 55435", p.ip));
    a.wait_note("note ok 5000 Linked with the GA36|Link cable connected|");
    b.wait_note("note ok 5000 Linked with the R36S|Link cable connected|");
    for c in [a, b] {
        let s = c.wait_state("the match", |s| s.phase == Phase::Match);
        let play = s.play.unwrap();
        assert!(play.auto);
        let start = play.start.unwrap();
        assert_eq!((start.mode.as_str(), start.players.as_slice()), ("cable", &[1u8, 2][..]));
        assert_eq!(start.server, p.server().parse::<SocketAddr>().unwrap());
        // the save copied before the match (6.2)
        assert_eq!(fs::read_dir(c.root.join("storage/saves/.link-copies/gba/a")).unwrap().count(), 1, "{}", c.log());
        c.wait_power("match on\n", 1);
    }
    // no reopen: the same games, nothing saved nor quit, the launcher never came
    assert_eq!((a.games(), b.games(), a.ui_runs(), b.ui_runs()), (1, 1, 1, 1));
    for c in [a, b] {
        assert!(!c.ra.plain().iter().any(|x| x == "SAVE_STATE" || x == "QUIT"), "{:?}", c.ra.plain());
    }
    assert_eq!(a.ra.plain().iter().filter(|c| *c == "NETPLAY_HOST_TOGGLE").count(), 1);
    // the GA36's player ends the game: the end reaches the center, its game goes on alone
    b.end_game();
    a.wait_note("note fail 5000 The GA36 left the game|The game goes on here|");
    assert!(a.game_alive());
    a.wait_power("match off\n", 1);
    b.wait_power("end\n", 1);
}

#[test]
fn the_gba_member_reopens_as_a_member_when_retroarch_refuses_the_join() {
    let p = Pair::new("gba-reopen", 3);
    let (a, b) = (&p.a, &p.b);
    b.ra.answer_connect("ERROR not-netpacket");
    p.gba_games_wait_for_a_link();
    a.wait_ra("NETPLAY_HOST_TOGGLE");
    // the join refused: a state saved, the notice, QUIT, the same game again as a member
    b.wait_ra(&format!("NETPLAY_CONNECT {} 55435", p.ip));
    b.wait_ra("SAVE_STATE");
    b.wait_note("note ok 5000 Linking with the R36S|Reopening where you were|");
    b.wait_ra("QUIT");
    let args = b.args(2);
    assert_eq!(netplay(&args), ["--connect", &p.ip.to_string(), "--port", "55435"]);
    assert_eq!(args[args.len() - 3..], ["-e", "0", "/storage/roms/gba/a.gba"], "from the state just saved");
    has_pairs(&args, D8);
    assert_eq!(b.ui_runs(), 1, "the launcher never came between the two");
    // the match goes on: the center kept hosting in place, both in the performance mode
    a.wait_note("note ok 5000 Linked with the GA36|Link cable connected|");
    assert_eq!((a.games(), a.ra.plain().iter().filter(|c| *c == "NETPLAY_HOST_TOGGLE").count()), (1, 1));
    a.wait_power("match on\n", 1);
    b.wait_power("match on\n", 1);
    for c in [a, b] {
        assert_eq!(c.state().map(|s| s.phase), Some(Phase::Match), "{}", p.log());
    }
}

#[test]
fn a_gb_cable_match_sets_the_cores_cable_on_both_and_the_unplug_ends_it() {
    let p = Pair::new("gb-cable", 4);
    let (a, b) = (&p.a, &p.b);
    for c in [a, b] {
        c.start_run();
        c.save("gb", "a");
        c.launch(&c.game_launch("gb", GAMBATTE, "a.gb", None));
        assert!(!c.args(1).iter().any(|x| x.contains("netplay")), "the core's own cable: no netplay");
        c.core_wants_link();
        c.wait_file("link-auto", Some(&format!("{}\n", c.game_pid())));
    }
    p.start_links();
    // 8.3: the center's core serves the cable on the link address, the member's is its client
    a.wait_file("link-cable", Some(&format!("server {} 56400\n", p.ip)));
    b.wait_file("link-cable", Some(&format!("client {} 56400\n", p.ip)));
    a.wait_note("note ok 5000 Linked with the GA36|Link cable connected|");
    b.wait_note("note ok 5000 Linked with the R36S|Link cable connected|");
    for c in [a, b] {
        let s = c.wait_state("the match", |s| s.phase == Phase::Match);
        assert_eq!(s.play.unwrap().start.unwrap().server, format!("{}:56400", p.ip).parse::<SocketAddr>().unwrap());
        c.wait_power("match on\n", 1);
        assert!(!c.ra.plain().iter().any(|x| x.starts_with("NETPLAY") || x == "SAVE_STATE" || x == "QUIT"), "{:?}", c.ra.plain());
    }
    // the cable is pulled: usb-gadget stops lume-link on both; the cable goes, the games go on
    a.signal_link(libc::SIGTERM);
    b.signal_link(libc::SIGTERM);
    a.wait_note("note fail 5000 The GA36 disconnected|The game goes on here|");
    b.wait_note("note fail 5000 The R36S disconnected|The game goes on here|");
    for c in [a, b] {
        c.wait_file("link-cable", None);
        c.wait_power("match off\n", 1);
        assert!(c.game_alive());
        assert!(c.state().is_none(), "lume-link removes its state when it stops");
    }
}

#[test]
fn a_single_pak_member_hosts_and_the_center_without_the_game_opens_the_core_alone() {
    // P-150 (10.6): the GA36 has the game and invites; the R36S has none, but the BIOS
    let p = Pair::new("single-pak", 5);
    let (a, b) = (&p.a, &p.b);
    fs::write(a.root.join("storage/bios/gba_bios.bin"), [0u8; 16]).unwrap();
    a.start_run();
    b.start_run();
    p.start_links();
    p.wait_session();
    let offer = b.offer("gba", GPSP, "a.gba");
    assert_eq!(offer.modes.iter().map(|m| m.id.as_str()).collect::<Vec<_>>(), ["cable", "single-pak"]);
    b.request(&Request::Invite { offer: offer.clone(), port: None });
    let st = a.wait_state("the invitation", |s| s.phase == Phase::Invite);
    let invite = st.play.as_ref().unwrap().invite;
    // the R36S has no copy: it answers with the single-pak start only
    let mine = linkmatch::no_game_offer(&catalog(), &st.play.unwrap().offer, &a.root.join("info")).expect("the single-pak start");
    a.request(&Request::Accept { invite, offer: mine });
    // the center tells the GA36 to host (`host`): its launcher opens the game as the server
    let sb = b.wait_state("the start, hosted here", |s| s.phase == Phase::Starting && s.play.as_ref().is_some_and(|p| p.start.is_some()));
    b.request(&Request::Ready { invite });
    a.request(&Request::Ready { invite });
    let m = MatchInput::to_serve(&sb, "gba", GPSP, "a.gba", MATCH_PORT).expect("the member hosts");
    assert_eq!(m.mode, "single-pak");
    b.launch(&b.game_launch("gba", GPSP, "a.gba", Some(&m.launch_value())));
    let ba = b.args(1);
    assert_eq!(netplay(&ba), ["--host", "--port", "55435"]);
    // its `serving` goes through its lume-link to the center: the match begins
    let sa = a.wait_state("the match", |s| s.phase == Phase::Match);
    let m = MatchInput::from_state(&sa, "gba", GPSP, "").expect("a member of the match");
    assert_eq!(m.role, LinkRole::Member);
    assert_eq!(b.bind(1), m.server_ip().to_string(), "the host serves where the center reaches it");
    a.launch(&a.no_game_launch("gba", GPSP, &m.launch_value()));
    let aa = a.args(1);
    let host = m.server_ip().to_string();
    assert_eq!(aa[aa.len() - 6..], ["--connect", host.as_str(), "--port", "55435", "-L", "/usr/lib/libretro/gpsp_lume_libretro.so"], "no content after the core");
    let ram = a.runtime("single-pak").display().to_string();
    let (saves, states) = (format!("savefile_directory={ram}"), format!("savestate_directory={ram}"));
    has_pairs(&aa, &[saves.as_str(), states.as_str(), "savestate_auto_load=false"]);
    has_pairs(&aa, D8);
    // the performance mode from the launch on both (the BIOS waits for the program)
    a.wait_power("match on\n", 1);
    b.wait_power("match on\n", 1);
    // after `loading on`, the top clock of the loading screen (fast-boot D12)
    assert!(a.power.text().lines().any(|l| l.starts_with("game gba gpsp_lume")), "{}", a.power.text());
    a.no_title_in_logs();
    b.no_title_in_logs();
}

#[test]
fn a_single_pak_member_without_the_bios_opens_nothing_and_the_host_goes_on_alone() {
    // P-150 (10.6): the R36S has the game and invites; the GA36 has neither the game nor the BIOS
    let p = Pair::new("single-pak-nobios", 6);
    let (a, b) = (&p.a, &p.b);
    a.start_run();
    b.start_run();
    p.start_links();
    p.wait_session();
    a.request(&Request::Invite { offer: a.offer("gba", GPSP, "a.gba"), port: None });
    let st = b.wait_state("the invitation", |s| s.phase == Phase::Invite);
    let invite = st.play.as_ref().unwrap().invite;
    let mine = linkmatch::no_game_offer(&catalog(), &st.play.unwrap().offer, &b.root.join("info")).unwrap();
    b.request(&Request::Accept { invite, offer: mine });
    let sa = a.wait_state("the start, hosted here", |s| s.phase == Phase::Starting && s.play.as_ref().is_some_and(|p| p.start.is_some()));
    a.request(&Request::Ready { invite });
    b.request(&Request::Ready { invite });
    let m = MatchInput::to_serve(&sa, "gba", GPSP, "a.gba", MATCH_PORT).unwrap();
    a.launch(&a.game_launch("gba", GPSP, "a.gba", Some(&m.launch_value())));
    let sb = b.wait_state("the match", |s| s.phase == Phase::Match);
    let m = MatchInput::from_state(&sb, "gba", GPSP, "").unwrap();
    b.launch(&b.no_game_launch("gba", GPSP, &m.launch_value()));
    // no BIOS: nothing opens, the launcher comes back with its notice, the match ends
    b.wait_file("link-notice", Some("no_bios\n"));
    wait_until("the launcher back on the GA36", || b.ui_runs() == 2, || p.log());
    assert_eq!(b.games(), 0, "no game opened");
    let sa = a.wait_state("the session again", |s| s.phase == Phase::Session);
    assert_eq!(sa.reason, Some(Reason::StartFailed));
    // the host's game goes on alone, out of the performance mode
    a.wait_note("note fail 5000 The GA36 disconnected|The game goes on here|");
    assert!(a.game_alive());
    a.wait_power("match on\n", 1);
    a.wait_power("match off\n", 1);
    assert!(!b.power.text().contains("match on"), "{}", b.power.text());
}

#[test]
fn a_lume_link_that_stops_ends_the_match_with_the_lost_notice_and_the_games_go_on() {
    let p = Pair::new("drop-stop", 7);
    let (a, b) = (&p.a, &p.b);
    b.ra.answer_connect("OK");
    p.gba_games_wait_for_a_link();
    a.wait_note("note ok 5000 Linked with the GA36|Link cable connected|");
    b.wait_note("note ok 5000 Linked with the R36S|Link cable connected|");
    a.wait_power("match on\n", 1);
    b.wait_power("match on\n", 1);
    // the GA36's lume-link dies: the center sees the connection close
    b.signal_link(libc::SIGKILL);
    a.wait_note("note fail 5000 The GA36 disconnected|The game goes on here|");
    let sa = a.wait_state("the search again", |s| s.phase == Phase::Search);
    assert_eq!(sa.reason, Some(Reason::LinkLost));
    a.wait_power("match off\n", 1);
    // and on the GA36 too: its lume-link is gone
    b.wait_note("note fail 5000 The R36S disconnected|The game goes on here|");
    b.wait_power("match off\n", 1);
    assert!(a.game_alive() && b.game_alive());
}

#[test]
fn a_silent_member_is_dropped_with_the_lost_notice_and_the_games_go_on() {
    let p = Pair::new("drop-silent", 8);
    let (a, b) = (&p.a, &p.b);
    b.ra.answer_connect("OK");
    p.gba_games_wait_for_a_link();
    a.wait_power("match on\n", 1);
    b.wait_power("match on\n", 1);
    // the GA36's lume-link stops pinging (frozen): the center drops it after --drop-ms
    b.signal_link(libc::SIGSTOP);
    a.wait_note("note fail 5000 The GA36 disconnected|The game goes on here|");
    a.wait_power("match off\n", 1);
    assert!(a.game_alive());
    // back: the center closed the connection; the GA36 sees the match lost, its game goes on
    b.signal_link(libc::SIGCONT);
    let sb = b.wait_state("the lost match", |s| s.phase == Phase::Lost);
    assert_eq!(sb.reason, Some(Reason::LinkLost));
    b.wait_note("note fail 5000 The R36S disconnected|The game goes on here|");
    b.wait_power("match off\n", 1);
    assert!(b.game_alive());
}

/// A console of another version of the protocol: its `hello` with the version changed.
fn future_hello(model: &str) -> String {
    let c = Hello { name: format!("Lume {}", model.to_uppercase()), model: model.into(), build: "20991231-000000".into(), arch: "aarch64".into() };
    let line = Message::new(NO_MEMBER, Body::Hello(c)).encode().unwrap();
    let v = format!("{{\"v\":{VERSION},");
    assert!(line.starts_with(&v), "{line}");
    line.replacen(&v, &format!("{{\"v\":{},", VERSION + 1), 1)
}

#[test]
fn consoles_of_another_protocol_version_are_refused_with_the_version_phase() {
    let p = Pair::new("version", 9);
    let (a, b) = (&p.a, &p.b);
    // the R36S is the center; a GA36 of a newer build connects
    a.start_link(gadget_args("center", &p.ip.to_string(), "", "r36s"), p.port);
    let mut s = None;
    wait_until("the center's port", || { s = TcpStream::connect((p.ip, p.port)).ok(); s.is_some() }, || a.log());
    let mut s = s.unwrap();
    s.write_all(future_hello("ga36").as_bytes()).unwrap();
    let mut line = String::new();
    BufReader::new(&s).read_line(&mut line).unwrap();
    match Message::decode(line.as_bytes()) {
        Ok(Message { body: Body::Hello(c), .. }) => assert_eq!((c.model.as_str(), c.build.as_str()), ("r36s", BUILD), "its own hello, so the other knows which to update"),
        other => panic!("{other:?}"),
    }
    let st = a.wait_state("the version phase", |s| s.phase == Phase::Version);
    let other = st.other.unwrap();
    assert_eq!((other.v, other.console.map(|c| (c.model, c.build))), (VERSION + 1, Some(("ga36".to_string(), "20991231-000000".to_string()))));
    assert!(other.v > VERSION, "this console is the one to update");
    assert!(st.members.is_empty(), "no session");
    // the GA36 is the member; the center it finds is an R36S of a newer build
    let ip = Ipv4Addr::new(127, 55, 9, 2);
    let l = TcpListener::bind((ip, 0)).unwrap();
    let port = l.local_addr().unwrap().port();
    b.start_link(gadget_args("member", "", &ip.to_string(), "ga36"), port);
    let (c, _) = l.accept().unwrap();
    let mut line = String::new();
    BufReader::new(&c).read_line(&mut line).unwrap();
    assert!(matches!(Message::decode(line.as_bytes()), Ok(Message { body: Body::Hello(_), .. })), "{line}");
    (&c).write_all(future_hello("r36s").as_bytes()).unwrap();
    let st = b.wait_state("the version phase", |s| s.phase == Phase::Version);
    assert_eq!(st.other.as_ref().map(|o| o.v), Some(VERSION + 1));
    assert_eq!(st.me, NO_MEMBER);
    drop(c);
    drop(s);
}
