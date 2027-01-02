//! lume-run with a fake interface (tasks 6.2 and 6.3 of lume-launcher).
//!
//! The fake interface is a shell script that plays `step-<n>` files: the first line is its
//! exit code, the rest becomes the launch file. The cgroup tests use a child of the test's
//! own cgroup v2 when the user may write there (a systemd user session delegates it), and
//! are skipped otherwise.

mod common;

use std::fs;
use std::net::UdpSocket;
use std::os::fd::{AsRawFd, FromRawFd, OwnedFd};
use std::os::unix::ffi::OsStrExt;
use std::path::{Path, PathBuf};
use std::process::{Child, Command, Stdio};
use std::time::{Duration, Instant};

use common::*;

#[test]
fn ui_exit_0_ends_with_0() {
    let e = setup("zero", false);
    e.step(1, 0, "");
    assert_eq!(wait(&mut e.spawn(&[]), Duration::from_secs(5)), 0);
    assert_eq!(e.ui_runs(), 1);
}

#[test]
fn ui_exit_66_ends_with_66() {
    let e = setup("restart", false);
    e.step(1, 66, "");
    assert_eq!(wait(&mut e.spawn(&[]), Duration::from_secs(5)), 66);
    assert_eq!(e.ui_runs(), 1);
}

#[test]
fn codes_64_and_65_still_run_the_game_before_a_66() {
    let e = setup("restart-after", false);
    e.step(1, 64, &launch("ports", "sigterm", 2, &["/bin/true"]));
    e.step(2, 65, &launch("ports", "sigterm", 2, &["/bin/true"]));
    e.step(3, 66, "");
    assert_eq!(wait(&mut e.spawn(&[]), Duration::from_secs(10)), 66);
    assert_eq!(e.ui_runs(), 3);
    let ev = e.events();
    assert!(ev.contains(" game OK ports fake fakecore start\n"), "{ev}");
    assert!(ev.contains(" game OK ports fake fakecore menu\n"), "{ev}");
}

#[test]
fn ui_failure_ends_with_1() {
    let e = setup("fail", false);
    e.step(1, 3, "");
    assert_eq!(wait(&mut e.spawn(&[]), Duration::from_secs(5)), 1);
}

#[test]
fn code_64_runs_the_game_and_reopens_the_interface() {
    let e = setup("launch", false);
    let marker = e.dir.join("ran");
    e.step(1, 64, &launch("ports", "sigterm", 2, &["/bin/sh", "-c", &format!("echo \"$0\" > '{}'", marker.display()), "arg with spaces"]));
    e.step(2, 0, "");
    assert_eq!(wait(&mut e.spawn(&[]), Duration::from_secs(5)), 0);
    assert_eq!(fs::read_to_string(&marker).unwrap().trim(), "arg with spaces");
    assert_eq!(e.ui_runs(), 2);
    let ev = e.events();
    assert!(ev.contains(" game OK ports fake fakecore start"), "{ev}");
    assert!(ev.contains(" game OK ports fake fakecore exit=0 end=normal secs="), "{ev}");
    assert!(!ev.contains("Secret"), "game name in the events: {ev}");
    // the launch file is consumed
    assert!(!e.dir.join("xdg/lume/launch").exists());
}

#[test]
fn game_failure_does_not_end_the_supervisor() {
    let e = setup("gamefail", false);
    e.step(1, 64, &launch("snes", "sigterm", 2, &["/bin/sh", "-c", "kill -SEGV $$"]));
    e.step(2, 64, &launch("snes", "sigterm", 2, &["/nonexistent/emulator"]));
    e.step(3, 0, "");
    assert_eq!(wait(&mut e.spawn(&[]), Duration::from_secs(5)), 0);
    assert_eq!(e.ui_runs(), 3);
    let ev = e.events();
    assert!(ev.contains("game FAIL snes fake fakecore exit=sig11 end=normal"), "{ev}");
    assert!(ev.contains("game FAIL snes fake fakecore exit=127 end=normal"), "{ev}");
}

#[test]
fn bad_launch_file_reopens_the_interface() {
    let e = setup("badlaunch", false);
    e.step(1, 64, "garbage\n");
    e.step(2, 0, "");
    assert_eq!(wait(&mut e.spawn(&[]), Duration::from_secs(5)), 0);
    assert_eq!(e.ui_runs(), 2);
}

#[test]
fn the_card_of_the_game_goes_to_the_index_and_an_unknown_one_opens_nothing() {
    let e = setup("card", false);
    let index = e.dir.join("index");
    fs::write(&index, "#!/bin/sh\n[ \"$1\" = --touch ] && echo \"$*\" >> \"$FAKE/touched-$5\"\nexit 0\n").unwrap();
    make_program(&index);
    let ran = e.dir.join("ran");
    let mut extra = card2(&e);
    extra.push(("LUME_INDEX", index.to_string_lossy().into_owned()));
    let two = e.dir.join("storage2");
    let two = two.display();
    let game = |card: &str| {
        let argv = format!("echo '{card}' >> '{}'", ran.display());
        let rom = format!("{two}/roms/snes/Secret Name.bin");
        format!("{}{card}", launch("snes", "sigterm", 2, &["/bin/sh", "-c", &argv.replace('\n', ""), &rom]))
    };
    let saves = format!("env=LUME_SAVES={two}/saves\nenv=XDG_DATA_HOME={two}/saves/fake\n");
    e.step(1, 64, &game(""));
    e.step(2, 64, &format!("{}{saves}", game("card=2\n")));
    e.step(3, 64, &format!("{}{saves}", game("card=3\n")));
    e.step(4, 0, "");
    assert_eq!(wait(&mut e.spawn(&extra), Duration::from_secs(5)), 0);
    assert_eq!(e.ui_runs(), 4);
    assert_eq!(fs::read_to_string(&ran).unwrap(), "\ncard=2\n", "card 3 never ran, as card 1 or as any");
    // the index runs in the background
    let end = std::time::Instant::now() + Duration::from_secs(5);
    while !(e.dir.join("touched-").exists() && e.dir.join("touched-2").exists()) && std::time::Instant::now() < end {
        std::thread::sleep(Duration::from_millis(20));
    }
    assert_eq!(fs::read_to_string(e.dir.join("touched-")).unwrap(), "--touch snes Secret Name.bin\n", "card 1 as before");
    assert_eq!(fs::read_to_string(e.dir.join("touched-2")).unwrap(), "--touch snes Secret Name.bin --card 2\n");
}

#[test]
fn the_name_an_external_emulator_gives_its_files_goes_to_the_index() {
    let e = setup("code", false);
    let index = e.dir.join("index");
    fs::write(&index, "#!/bin/sh\necho \"$*\" > \"$FAKE/touch.tmp\"\nmv \"$FAKE/touch.tmp\" \"$FAKE/touch-$3\"\n").unwrap();
    make_program(&index);
    let game = |path: &str, says: &str| {
        let run = launch("psp", "sigterm", 1, &["/bin/sh", "-c", &format!("printf '%s\\n' {says} > \"$LUME_STATE_INFO\"")]);
        format!("action=save_state key:KEY_F2\naction=load_state key:KEY_F4\n{}", run.replace("Secret Name.bin", path))
    };
    e.step(1, 64, &game("One.iso", "'state=/s/ABCD00001_1.00_{slot}.ppst' slots=5"));
    // one that says nothing has not the code of the game before it
    e.step(2, 64, &game("Two.iso", "nothing"));
    e.step(3, 0, "");
    assert_eq!(wait(&mut e.spawn(&[("LUME_INDEX", index.to_string_lossy().into_owned())]), Duration::from_secs(5)), 0);
    let read = |p: &str| {
        let end = std::time::Instant::now() + Duration::from_secs(5);
        while !e.dir.join(p).exists() && std::time::Instant::now() < end {
            std::thread::sleep(Duration::from_millis(20));
        }
        fs::read_to_string(e.dir.join(p)).unwrap()
    };
    assert_eq!(read("touch-One.iso"), "--touch psp One.iso --code ABCD00001_1.00 --code-slots 5\n");
    assert_eq!(read("touch-Two.iso"), "--touch psp Two.iso\n");
}

/// A game that ignores SIGTERM and leaves a grandchild in another session.
fn stubborn_game(e: &Env) -> String {
    let script = e.dir.join("game.sh");
    fs::write(
        &script,
        format!(
            "trap '' TERM\n\
             setsid sh -c 'trap \"\" TERM; echo $$ > \"{d}/grand\"; while :; do sleep 1; done' &\n\
             echo $$ > \"{d}/game\"\n\
             while :; do sleep 1; done\n",
            d = e.dir.display()
        ),
    )
    .unwrap();
    script.to_string_lossy().into_owned()
}

#[test]
fn quit_combo_ends_a_stubborn_game_and_its_grandchild() {
    let e = setup("stubborn", true);
    let Some(_) = &e.cgroup else {
        eprintln!("skipped: no writable cgroup v2 here");
        return;
    };
    let listener = listen(&e.dir.join("input.sock"));
    let game = stubborn_game(&e);
    e.step(1, 64, &launch("ports", "sigterm", 1, &["/bin/sh", &game]));
    e.step(2, 0, "");
    let mut run = e.spawn(&[]);
    let game_pid = read_pid(&e.dir.join("game"), Duration::from_secs(5));
    let grand = read_pid(&e.dir.join("grand"), Duration::from_secs(5));
    let t0 = Instant::now();
    accept_and_quit(&listener);
    assert_eq!(wait(&mut run, Duration::from_secs(10)), 0);
    // timeout (1 s) + 2 s
    assert!(t0.elapsed() < Duration::from_secs(3), "took {:?}", t0.elapsed());
    std::thread::sleep(Duration::from_millis(100));
    assert!(!alive(game_pid), "game still alive");
    assert!(!alive(grand), "grandchild outside the session still alive");
    let ev = e.events();
    assert!(ev.contains("game FAIL ports fake fakecore exit=sig9 end=killed"), "{ev}");
    // the game cgroup is gone
    let left: Vec<_> = fs::read_dir(e.cgroup.as_ref().unwrap()).unwrap().flatten().filter(|d| d.path().is_dir()).collect();
    assert!(left.is_empty(), "{left:?}");
}

/// game-experience-tuning 18.8: the game-end hook runs with the runner id after the game,
/// a killed one too, once it is gone (the write-back of the port home).
#[test]
fn game_end_hook_runs_after_a_killed_game() {
    let e = setup("gameend", false);
    let hook = e.dir.join("game-end");
    let d = e.dir.display();
    fs::write(&hook, format!("#!/bin/sh\nkill -0 \"$(cat '{d}/game')\" 2>/dev/null && echo alive >> '{d}/hook'\necho \"$1\" >> '{d}/hook'\n")).unwrap();
    make_program(&hook);
    let listener = listen(&e.dir.join("input.sock"));
    let game = stubborn_game(&e);
    e.step(1, 64, &launch("ports", "sigterm", 1, &["/bin/sh", &game]));
    e.step(2, 64, &launch("ports", "sigterm", 1, &["/bin/true"]));
    e.step(3, 65, &launch("ports", "sigterm", 1, &["/bin/true"]));
    e.step(4, 0, "");
    let mut run = e.spawn(&[("LUME_GAME_END", hook.to_string_lossy().into_owned())]);
    let grand = read_pid(&e.dir.join("grand"), Duration::from_secs(5));
    read_pid(&e.dir.join("game"), Duration::from_secs(5));
    accept_and_quit(&listener);
    assert_eq!(wait(&mut run, Duration::from_secs(10)), 0);
    unsafe { libc::kill(grand, libc::SIGKILL) };
    // the killed game and the normal one; never for the RetroArch menu without a game
    assert_eq!(fs::read_to_string(e.dir.join("hook")).unwrap(), "fake\nfake\n");
}

#[test]
fn quit_combo_without_cgroup_kills_the_process_group() {
    let e = setup("nocgroup", false);
    let listener = listen(&e.dir.join("input.sock"));
    let game = stubborn_game(&e);
    e.step(1, 64, &launch("ports", "sigterm", 1, &["/bin/sh", &game]));
    e.step(2, 0, "");
    let mut run = e.spawn(&[]);
    let game_pid = read_pid(&e.dir.join("game"), Duration::from_secs(5));
    let grand = read_pid(&e.dir.join("grand"), Duration::from_secs(5));
    accept_and_quit(&listener);
    assert_eq!(wait(&mut run, Duration::from_secs(10)), 0);
    std::thread::sleep(Duration::from_millis(100));
    assert!(!alive(game_pid));
    // the documented limit of the fallback: a process that left the session escapes
    unsafe { libc::kill(grand, libc::SIGKILL) };
}

#[test]
fn retroarch_quit_arrives_before_any_signal() {
    let e = setup("udp", false);
    let udp = UdpSocket::bind("127.0.0.1:0").unwrap();
    udp.set_read_timeout(Some(Duration::from_secs(5))).unwrap();
    let port = udp.local_addr().unwrap().port();
    let listener = listen(&e.dir.join("input.sock"));
    // records any SIGTERM; exits when the test says so (as RetroArch after QUIT)
    let d = e.dir.display().to_string();
    let game = format!("trap 'echo term > \"{d}/term\"' TERM; echo $$ > \"{d}/game\"; while [ ! -f \"{d}/exit\" ]; do sleep 0.05; done");
    e.step(1, 64, &launch("snes", "retroarch-cmd", 3, &["/bin/sh", "-c", &game]));
    e.step(2, 0, "");
    let mut run = e.spawn(&[("LUME_RA_PORT", port.to_string())]);
    read_pid(&e.dir.join("game"), Duration::from_secs(5));
    accept_and_quit(&listener);
    let mut buf = [0u8; 16];
    let (n, _) = udp.recv_from(&mut buf).unwrap();
    assert_eq!(&buf[..n], b"QUIT");
    assert!(!e.dir.join("term").exists(), "a signal came before QUIT");
    // one QUIT only: RetroArch runs with quit_press_twice off under the launcher
    udp.set_read_timeout(Some(Duration::from_millis(400))).unwrap();
    assert!(udp.recv_from(&mut buf).is_err(), "a second QUIT");
    fs::write(e.dir.join("exit"), "").unwrap();
    assert_eq!(wait(&mut run, Duration::from_secs(5)), 0);
    assert!(!e.dir.join("term").exists());
    assert!(e.events().contains("game OK snes fake fakecore exit=0 end=quit-combo"), "{}", e.events());
}

/// The power FIFO `$LUME_RUN/power/cmd`, read without blocking (the test is the power service).
fn power_fifo(e: &Env) -> (PathBuf, fs::File) {
    use std::os::unix::fs::OpenOptionsExt;
    fs::create_dir_all(e.dir.join("run/power")).unwrap();
    let p = e.dir.join("run/power/cmd");
    let c = std::ffi::CString::new(p.as_os_str().as_bytes()).unwrap();
    assert_eq!(unsafe { libc::mkfifo(c.as_ptr(), 0o660) }, 0);
    let r = fs::OpenOptions::new().read(true).custom_flags(libc::O_NONBLOCK).open(&p).unwrap();
    (p, r)
}

fn drain(r: &mut fs::File, acc: &mut String) {
    use std::io::Read;
    let mut buf = [0u8; 256];
    while let Ok(n) = r.read(&mut buf) {
        if n == 0 {
            break;
        }
        acc.push_str(&String::from_utf8_lossy(&buf[..n]));
    }
}

/// What the power service got but for the loading screens' lines (fast-boot D12), which
/// `power_fifo_gets_game_before_the_game_runs_and_end_after_it_exits` checks.
fn scenarios(got: &str) -> String {
    got.split_inclusive('\n').filter(|l| !l.starts_with("loading ")).collect()
}

#[test]
fn power_fifo_gets_game_before_the_game_runs_and_end_after_it_exits() {
    let e = setup("power", false);
    let (_p, mut r) = power_fifo(&e);
    let d = e.dir.display().to_string();
    let game = format!("echo $$ > \"{d}/game\"; while [ ! -f \"{d}/exit\" ]; do sleep 0.05; done");
    e.step(1, 64, &launch("snes", "sigterm", 2, &["/bin/sh", "-c", &game]));
    e.step(2, 0, "");
    let mut run = e.spawn(&[]);
    read_pid(&e.dir.join("game"), Duration::from_secs(5));
    let mut got = String::new();
    drain(&mut r, &mut got);
    // the game is running: `game` is there, `end` is not; the per-game key (D18), never the name
    let line = format!("game snes fakecore {}\n", lume_core::power::game_key("/storage/roms/snes/Secret Name.bin"));
    // the loading screen came up first: the top clock before anything of the game (fast-boot D12)
    assert!(got.starts_with(&format!("loading on\n{line}")), "{got}");
    assert_eq!(scenarios(&got), line);
    assert!(!got.contains("Secret"));
    fs::write(e.dir.join("exit"), "").unwrap();
    assert_eq!(wait(&mut run, Duration::from_secs(5)), 0);
    drain(&mut r, &mut got);
    // no progress folder here, so no first frame to wait for: the clock went back at once
    assert_eq!(got, format!("loading on\n{line}loading off\nend\n"));
}

/// second-card D19: the overclock and performance choices of a card 2 game are the ones of its
/// card, which may only lower; the line of the same game on card 1 is not its own.
#[test]
fn power_gets_the_choices_of_a_card_2_game_and_never_its_overclock_on() {
    let e = setup("power2", false);
    let (_p, mut r) = power_fifo(&e);
    let extra = card2(&e);
    let conf =e.dir.join("storage2/system/lume/power.conf");
    fs::create_dir_all(conf.parent().unwrap()).unwrap();
    let key = lume_core::power::game_key_of("snes", "Secret Name.bin");
    let two = e.dir.join("storage2").display().to_string();
    let game = format!("{}card=2\nenv=LUME_SAVES={two}/saves\nenv=XDG_DATA_HOME={two}/saves/fake\n", launch("snes", "sigterm", 2, &["/bin/true", &format!("{two}/roms/snes/Secret Name.bin")]));
    let mut run = |text: &str| {
        fs::write(&conf, text).unwrap();
        let _ = fs::remove_file(e.dir.join("n"));
        e.step(1, 64, &game);
        e.step(2, 0, "");
        assert_eq!(wait(&mut e.spawn(&extra), Duration::from_secs(5)), 0);
        let mut got = String::new();
        drain(&mut r, &mut got);
        assert_eq!(fs::read_to_string(&conf).unwrap(), text);
        scenarios(&got)
    };
    let both = run(&format!("overclock on\noverclock_game {key} off\nperformance_game {key} on\n"));
    assert_eq!(both, "game snes fakecore overclock=off performance=on\nend\n");
    // a card brought from a console that allowed it all
    let foreign = run(&format!("overclock on\noverclock_system snes on\nperformance on\noverclock_game {key} on\n"));
    assert_eq!(foreign, "game snes fakecore\nend\n");
}

#[test]
fn power_end_comes_after_a_forced_kill() {
    let e = setup("powerkill", false);
    let (_p, mut r) = power_fifo(&e);
    let listener = listen(&e.dir.join("input.sock"));
    let game = stubborn_game(&e);
    e.step(1, 64, &launch("ports", "sigterm", 1, &["/bin/sh", &game]));
    e.step(2, 0, "");
    let mut run = e.spawn(&[]);
    let game_pid = read_pid(&e.dir.join("game"), Duration::from_secs(5));
    let grand = read_pid(&e.dir.join("grand"), Duration::from_secs(5));
    accept_and_quit(&listener);
    assert_eq!(wait(&mut run, Duration::from_secs(10)), 0);
    let mut got = String::new();
    drain(&mut r, &mut got);
    assert_eq!(scenarios(&got), format!("game ports fakecore {}\nend\n", lume_core::power::game_key("ports/Secret Name.bin")));
    assert!(!alive(game_pid));
    unsafe { libc::kill(grand, libc::SIGKILL) };
}

#[test]
fn power_native_runner_uses_the_runner_as_core() {
    let e = setup("powernative", false);
    let (_p, mut r) = power_fifo(&e);
    let l = "kind=game\nsystem=ports\nrunner=sh\nquit=sigterm\ntimeout=2\narg=/bin/true\n";
    e.step(1, 64, l);
    e.step(2, 0, "");
    assert_eq!(wait(&mut e.spawn(&[]), Duration::from_secs(5)), 0);
    let mut got = String::new();
    drain(&mut r, &mut got);
    assert_eq!(scenarios(&got), "game ports sh\nend\n");
}

/// A fake runner that writes its own environment to `$1`, then writes each following
/// `<file> <text>` pair (the user changing the language or the zone between two games).
const ENV_RUNNER: &str = "#!/bin/sh\nenv > \"$1\"\nshift\nwhile [ $# -ge 2 ]; do printf '%s\\n' \"$2\" > \"$1\"; shift 2; done\n";

fn env_lines(path: &Path) -> Vec<String> {
    fs::read_to_string(path).unwrap_or_else(|e| panic!("{}: {e}", path.display())).lines().map(String::from).collect()
}

fn has(env: &[String], line: &str) -> bool {
    env.iter().any(|l| l == line)
}

fn named(env: &[String], name: &str) -> bool {
    env.iter().any(|l| l.starts_with(&format!("{name}=")))
}

#[test]
fn game_environment_has_language_zone_and_runner_variables() {
    // game-experience-tuning 2.2 (D5)
    let e = setup("gameenv", false);
    let settings = e.dir.join("storage/system/lume/settings.toml");
    fs::create_dir_all(settings.parent().unwrap()).unwrap();
    fs::write(&settings, "language = \"pt\"\n").unwrap();
    fs::create_dir_all(e.dir.join("zoneinfo/America")).unwrap();
    fs::write(e.dir.join("zoneinfo/America/Sao_Paulo"), "").unwrap();
    let tzf = e.dir.join("timezone");
    fs::write(&tzf, "America/Sao_Paulo\n").unwrap();
    let runner = e.dir.join("env-runner");
    fs::write(&runner, ENV_RUNNER).unwrap();
    make_program(&runner);
    let (r, s, t) = (runner.display().to_string(), settings.display().to_string(), tzf.display().to_string());
    let out = |n: u32| e.dir.join(format!("env-{n}"));
    let game = |runner_id: &str, env: &str, args: &[&str]| {
        let mut l = format!("kind=game\nsystem=love\nrunner={runner_id}\nquit=sigterm\ntimeout=2\n{env}");
        for a in args {
            l.push_str(&format!("arg={a}\n"));
        }
        l
    };
    // 1: Portuguese, the runner declares two variables; the game switches to Spanish
    e.step(1, 64, &game("love", "env=LUME_TEST_RUNNER=yes\nenv=SDL_TEST=a=b c\n",
                        &[&r, &out(1).display().to_string(), &s, "language = \"es\""]));
    // 2: another runner with no variables; the game clears the language and names a zone
    // with no file
    e.step(2, 64, &game("sh", "", &[&r, &out(2).display().to_string(), &s, "", &t, "Nowhere/None"]));
    // 3: no language saved, no usable zone
    e.step(3, 64, &game("sh", "", &[&r, &out(3).display().to_string()]));
    e.step(4, 0, "");
    let inherited = [("LANG", "C"), ("LANGUAGE", "fr"), ("LC_ALL", "C"), ("LC_NUMERIC", "de_DE.UTF-8"), ("TZ", "UTC0")];
    let mut extra: Vec<(&str, String)> = inherited.iter().map(|(k, v)| (*k, v.to_string())).collect();
    extra.push(("LUME_STORAGE", e.dir.join("storage").display().to_string()));
    extra.push(("TIMEZONE_FILE", t.clone()));
    extra.push(("ZONEINFO_DIR", e.dir.join("zoneinfo").display().to_string()));
    assert_eq!(wait(&mut e.spawn(&extra), Duration::from_secs(10)), 0);
    assert_eq!(e.ui_runs(), 4);

    let tz = format!("TZ=:{}/zoneinfo/America/Sao_Paulo", e.dir.display());
    let g1 = env_lines(&out(1));
    assert!(has(&g1, "LANG=pt_BR.UTF-8") && has(&g1, "LANGUAGE=pt_BR:pt"), "{g1:?}");
    assert!(has(&g1, &tz), "{g1:?}");
    assert!(has(&g1, "LUME_TEST_RUNNER=yes") && has(&g1, "SDL_TEST=a=b c"), "{g1:?}");
    // the rest of lume-run's environment is still there
    assert!(has(&g1, "LUME_LAUNCHER=1") && named(&g1, "PATH"), "{g1:?}");

    // the language changed in between counts for the next game; the runner's variables
    // stay with their runner
    let g2 = env_lines(&out(2));
    assert!(has(&g2, "LANG=es_ES.UTF-8") && has(&g2, "LANGUAGE=es_ES:es"), "{g2:?}");
    assert!(has(&g2, &tz), "{g2:?}");
    assert!(!named(&g2, "LUME_TEST_RUNNER") && !named(&g2, "SDL_TEST"), "{g2:?}");

    let g3 = env_lines(&out(3));
    assert!(has(&g3, "LANG=en_US.UTF-8") && has(&g3, "LANGUAGE=en_US:en"), "{g3:?}");
    // a zone with no file: no TZ at all, not the inherited one
    assert!(!named(&g3, "TZ"), "{g3:?}");

    for g in [&g1, &g2, &g3] {
        // never LC_ALL, and no inherited LC_* or locale of lume-run's own environment
        assert!(!g.iter().any(|l| l.starts_with("LC_")), "{g:?}");
        assert!(!has(g, "LANG=C") && !has(g, "LANGUAGE=fr") && !has(g, "TZ=UTC0"), "{g:?}");
        assert_eq!(g.iter().filter(|l| l.starts_with("LANG=")).count(), 1, "{g:?}");
    }
}

/// A fake RetroArch: copies the config it was given ($1) to $2 (what the game saw), then
/// writes $3 into it (a language picked in RetroArch's own menu, saved on exit).
const RA_CFG_RUNNER: &str = "#!/bin/sh\ncp \"$1\" \"$2\"\n[ -n \"$3\" ] && printf '%s\\n' \"$3\" > \"$1\"\nexit 0\n";

#[test]
fn retroarch_language_is_reconciled_before_each_retroarch_run() {
    // launcher-adjustments 9.1: the launcher language rules, RetroArch follows
    let e = setup("ralang", false);
    let settings = e.dir.join("storage/system/lume/settings.toml");
    fs::create_dir_all(settings.parent().unwrap()).unwrap();
    fs::write(&settings, "language = \"pt\"\n").unwrap();
    let cfg = e.dir.join("home/.config/retroarch/retroarch.cfg");
    fs::create_dir_all(cfg.parent().unwrap()).unwrap();
    // a factory-restored config
    fs::write(&cfg, "video_driver = \"gl\"\nuser_language = \"0\"\n").unwrap();
    let runner = e.dir.join("ra-runner");
    fs::write(&runner, RA_CFG_RUNNER).unwrap();
    make_program(&runner);
    let (r, c) = (runner.display().to_string(), cfg.display().to_string());
    let seen = |n: u32| e.dir.join(format!("seen-{n}"));
    let game = |runner_id: &str, args: &[&str]| {
        let mut l = format!("kind=game\nsystem=nes\nrunner={runner_id}\ncore=fceumm\nquit=sigterm\ntimeout=2\n");
        for a in args {
            l.push_str(&format!("arg={a}\n"));
        }
        l
    };
    // 1: the game sees "7"; in RetroArch's menu the user picks German ("4")
    e.step(1, 64, &game("retroarch", &[&r, &c, &seen(1).display().to_string(), "user_language = \"4\""]));
    // 2: undone before the next RetroArch game
    e.step(2, 64, &game("retroarch", &[&r, &c, &seen(2).display().to_string(), ""]));
    // 3: a runner that is not RetroArch never touches the config
    e.step(3, 64, &game("sh", &[&r, &c, &seen(3).display().to_string(), "user_language = \"3\""]));
    e.step(4, 0, "");
    let extra = [("LUME_STORAGE", e.dir.join("storage").display().to_string()), ("LUME_RA_CFG", c.clone())];
    let mut child = e.spawn(&extra);
    assert_eq!(wait(&mut child, Duration::from_secs(10)), 0);
    assert_eq!(e.ui_runs(), 4);
    assert_eq!(fs::read_to_string(seen(1)).unwrap(), "video_driver = \"gl\"\nuser_language = \"7\"\n");
    assert_eq!(fs::read_to_string(seen(2)).unwrap(), "user_language = \"7\"\n");
    // game 2 left the config as it was ("7"): equal, so nothing was rewritten before game 3,
    // and game 3 (not RetroArch) saw it and changed it without lume-run undoing it
    assert_eq!(fs::read_to_string(seen(3)).unwrap(), "user_language = \"7\"\n");
    assert_eq!(fs::read_to_string(&cfg).unwrap(), "user_language = \"3\"\n");
}

#[test]
fn fifo_without_reader_does_not_stop_the_game() {
    let e = setup("noreader", false);
    // a FIFO nobody reads, and a missing one in the second run
    let p = e.dir.join("run/power");
    let c = std::ffi::CString::new(p.as_os_str().as_bytes()).unwrap();
    assert_eq!(unsafe { libc::mkfifo(c.as_ptr(), 0o660) }, 0);
    let marker = e.dir.join("ran");
    e.step(1, 64, &launch("ports", "sigterm", 2, &["/bin/sh", "-c", &format!("echo ok > '{}'", marker.display())]));
    e.step(2, 0, "");
    assert_eq!(wait(&mut e.spawn(&[]), Duration::from_secs(5)), 0);
    assert_eq!(fs::read_to_string(&marker).unwrap().trim(), "ok");
}

// ---- lume-hud-actions: the runner's actions, the pause and the Lume menu ----

use std::sync::{Arc, Mutex};

/// A fake RetroArch on UDP: records every command and answers GET_STATUS with its state
/// (PAUSE_TOGGLE flips it); `mute` answers nothing.
struct FakeRa {
    port: u16,
    got: Arc<Mutex<Vec<String>>>,
    state: Arc<Mutex<&'static str>>,
    /// with `watching`: each command and what the watched file held when it arrived
    seen: Arc<Mutex<Vec<(String, String)>>>,
    /// the answer to NETPLAY_CONNECT (patch 0024, "OK" or "ERROR <reason>"); None: silent, as
    /// a RetroArch without the patch
    connect: Arc<Mutex<Option<&'static str>>>,
    /// how many of the next PAUSE_TOGGLE are lost, as two of them in one frame are one
    lose: Arc<Mutex<u32>>,
    /// the answer to LUME_PAD_MAP (patch 0045, "OK" or "ERROR <reason>"); None: silent
    pad_map: Arc<Mutex<Option<&'static str>>>,
}

impl FakeRa {
    fn new(state: &'static str) -> FakeRa {
        FakeRa::watching(state, None)
    }

    /// A fake RetroArch that notes, for each command, the text of `watch` at that moment (the
    /// lines of the fake lume-menu: what was on the screen when the command came).
    fn watching(state: &'static str, watch: Option<PathBuf>) -> FakeRa {
        let s = UdpSocket::bind("127.0.0.1:0").unwrap();
        let port = s.local_addr().unwrap().port();
        let got = Arc::new(Mutex::new(Vec::new()));
        let seen = Arc::new(Mutex::new(Vec::new()));
        let st = Arc::new(Mutex::new(state));
        let connect = Arc::new(Mutex::new(None));
        let lose = Arc::new(Mutex::new(0));
        let pad_map = Arc::new(Mutex::new(None));
        let pad_map2 = pad_map.clone();
        let (g, st2, seen2, connect2, lose2) = (got.clone(), st.clone(), seen.clone(), connect.clone(), lose.clone());
        std::thread::spawn(move || {
            let mut buf = [0u8; 512];
            while let Ok((n, from)) = s.recv_from(&mut buf) {
                let cmd = String::from_utf8_lossy(&buf[..n]).into_owned();
                if let (Some(args), Some(answer)) = (cmd.strip_prefix("NETPLAY_CONNECT "), *connect2.lock().unwrap()) {
                    let reply = if answer == "OK" { format!("NETPLAY_CONNECT OK {args}\n") } else { format!("NETPLAY_CONNECT {answer}\n") };
                    let _ = s.send_to(reply.as_bytes(), from);
                }
                if let (true, Some(answer)) = (cmd.starts_with("LUME_PAD_MAP "), *pad_map2.lock().unwrap()) {
                    let _ = s.send_to(format!("LUME_PAD_MAP {answer}\n").as_bytes(), from);
                }
                let mut state = st2.lock().unwrap();
                let mut lost = lose2.lock().unwrap();
                if cmd == "PAUSE_TOGGLE" && *lost > 0 {
                    *lost -= 1;
                } else if cmd == "PAUSE_TOGGLE" {
                    *state = match *state {
                        "PLAYING" => "PAUSED",
                        "PAUSED" => "PLAYING",
                        s => s,
                    };
                }
                if cmd == "GET_STATUS" && *state != "mute" {
                    let _ = s.send_to(format!("GET_STATUS {} snes,Alpha,crc32=0", *state).as_bytes(), from);
                }
                if let Some(w) = &watch {
                    seen2.lock().unwrap().push((cmd.clone(), fs::read_to_string(w).unwrap_or_default()));
                }
                g.lock().unwrap().push(cmd);
            }
        });
        FakeRa { port, got, state: st, seen, connect, lose, pad_map }
    }

    /// Answers NETPLAY_CONNECT from now on ("OK" or "ERROR <reason>").
    fn answer_connect(&self, answer: &'static str) {
        *self.connect.lock().unwrap() = Some(answer);
    }

    /// Answers LUME_PAD_MAP from now on; None: silent.
    fn answer_pad_map(&self, answer: Option<&'static str>) {
        *self.pad_map.lock().unwrap() = answer;
    }

    /// The maps that came, in order.
    fn pad_maps(&self) -> Vec<String> {
        self.cmds().iter().filter_map(|c| c.strip_prefix("LUME_PAD_MAP ").map(String::from)).collect()
    }

    /// What the watched file held when `cmd` first arrived.
    fn seen_at(&self, cmd: &str) -> Option<String> {
        self.seen.lock().unwrap().iter().find(|(c, _)| c == cmd).map(|(_, w)| w.clone())
    }

    fn cmds(&self) -> Vec<String> {
        self.got.lock().unwrap().clone()
    }

    /// The commands without the renewals of the widgets.
    fn plain(&self) -> Vec<String> {
        self.cmds().into_iter().filter(|c| !c.starts_with("LUME_")).collect()
    }

    fn wait_for(&self, cmd: &str) {
        let end = Instant::now() + Duration::from_secs(5);
        while !self.cmds().iter().any(|c| c == cmd || c.starts_with(&format!("{cmd} "))) {
            assert!(Instant::now() < end, "RetroArch never got {cmd}: {:?}", self.cmds());
            std::thread::sleep(Duration::from_millis(20));
        }
    }
}

/// The fake input daemon's side of lume-run's connection.
struct Daemon(OwnedFd);

impl Daemon {
    fn accept(listener: &OwnedFd) -> Daemon {
        let c = unsafe { libc::accept(listener.as_raw_fd(), std::ptr::null_mut(), std::ptr::null_mut()) };
        assert!(c >= 0);
        Daemon(unsafe { OwnedFd::from_raw_fd(c) })
    }

    fn send(&self, msg: &str) {
        assert_eq!(unsafe { libc::send(self.0.as_raw_fd(), msg.as_ptr().cast(), msg.len(), 0) }, msg.len() as isize);
        std::thread::sleep(Duration::from_millis(150));
    }

    /// Every message lume-run sent so far.
    fn received(&self) -> Vec<String> {
        let mut v = Vec::new();
        let mut buf = [0u8; 256];
        loop {
            let n = unsafe { libc::recv(self.0.as_raw_fd(), buf.as_mut_ptr().cast(), buf.len(), libc::MSG_DONTWAIT) };
            if n <= 0 {
                return v;
            }
            v.push(String::from_utf8_lossy(&buf[..n as usize]).into_owned());
        }
    }
}

const RA_ACTIONS: &str = "overlay=retroarch\naction=pause retroarch-pause\naction=app_menu retroarch-cmd:MENU_TOGGLE\n\
action=reset retroarch-cmd:RESET\naction=save_state retroarch-cmd:SAVE_STATE\naction=load_state retroarch-cmd:LOAD_STATE\n\
action=screenshot retroarch-cmd:SCREENSHOT\n";

/// A game that runs until `exit` exists and writes its pid; `extra` goes in the launch file.
fn waiting_game(e: &Env, quit: &str, extra: &str) {
    let d = e.dir.display().to_string();
    let game = format!("echo $$ > \"{d}/game\"; while [ ! -f \"{d}/exit\" ]; do sleep 0.05; done");
    e.step(1, 64, &format!("{extra}{}", launch("snes", quit, 1, &["/bin/sh", "-c", &game])));
    e.step(2, 0, "");
}

/// The state letter of a process (R, S, T...).
fn proc_state(pid: i32) -> char {
    let stat = fs::read_to_string(format!("/proc/{pid}/stat")).unwrap();
    stat.rsplit(')').next().unwrap().trim_start().chars().next().unwrap()
}

/// Waits up to 5 s for `fact`: on a loaded PC a fixed time is not enough.
fn until(fact: impl Fn() -> bool) -> bool {
    let end = Instant::now() + Duration::from_secs(5);
    while !fact() {
        if Instant::now() >= end {
            return false;
        }
        std::thread::sleep(Duration::from_millis(10));
    }
    true
}

/// The process gets stopped. SIGSTOP is sent before the menu is drawn, but the kernel shows `T`
/// only once the process ran to take it.
fn stops(pid: i32) -> bool {
    until(|| proc_state(pid) == 'T')
}

fn spawn_logged(e: &Env, port: u16) -> Child {
    spawn_logged_with(e, port, &[])
}

fn spawn_logged_with(e: &Env, port: u16, extra: &[(&str, &str)]) -> Child {
    let mut c = Command::new(env!("CARGO_BIN_EXE_lume-run"));
    for (k, v) in extra {
        c.env(k, v);
    }
    c.env("FAKE", &e.dir)
        .env("XDG_RUNTIME_DIR", e.dir.join("xdg"))
        .env("LUME_UI", e.dir.join("ui"))
        .env("LUME_INDEX", "/bin/true")
        .env("LUME_RUN", e.dir.join("run"))
        .env("LUME_INPUT_SOCK", e.dir.join("input.sock"))
        .env("LUME_CGROUP", e.dir.join("no-cgroup"))
        .env("LUME_STORAGE", e.dir.join("storage"))
        .env("LUME_RA_PORT", port.to_string())
        // a test that writes a fake lume-menu there gets it (fake_lume_menu); else none
        .env("LUME_MENU_BIN", e.dir.join("lume-menu"))
        .stdin(Stdio::null())
        .stderr(Stdio::from(fs::File::create(e.dir.join("stderr")).unwrap()));
    c.spawn().unwrap()
}

fn stderr(e: &Env) -> String {
    fs::read_to_string(e.dir.join("stderr")).unwrap_or_default()
}

#[test]
fn chords_become_retroarch_commands() {
    let e = setup("chords", false);
    let ra = FakeRa::new("PLAYING");
    let listener = listen(&e.dir.join("input.sock"));
    waiting_game(&e, "retroarch-cmd", RA_ACTIONS);
    // a fake lume-menu that records the arguments of --shot: the picture of Fn+Y is the
    // system's (the --serve of the game waits on its stdin)
    let pm = e.dir.join("lume-menu");
    let d_ = e.dir.display().to_string();
    fs::write(&pm, format!("#!/bin/sh\nif [ \"$1\" = --shot ]; then echo \"$*\" >> \"{d_}/shot.args\"; else cat >/dev/null; fi\n")).unwrap();
    make_program(&pm);
    let mut run = spawn_logged(&e, ra.port);
    let pid = read_pid(&e.dir.join("game"), Duration::from_secs(5));
    let d = Daemon::accept(&listener);
    for m in ["save_state", "load_state", "screenshot", "app_menu", "volume", "unknown thing"] {
        d.send(m);
    }
    // Fn+Y is taken by the system (any emulator, the user 2026-11-17): no SCREENSHOT to RetroArch
    assert_eq!(ra.plain(), ["SAVE_STATE", "LOAD_STATE", "MENU_TOGGLE"]);
    std::thread::sleep(Duration::from_millis(200));
    let args = fs::read_to_string(e.dir.join("shot.args")).unwrap();
    assert!(args.starts_with(&format!("--shot {pid} ")) && args.contains("/screenshots/") && args.trim_end().ends_with(".png"), "{args}");
    // the game, the time and the system in the name (launcher-adjustments 21.2): the launcher's
    // Photos read them back
    let name = args.trim_end().rsplit('/').next().unwrap();
    let p = lume_core::shots::parse(name);
    assert_eq!((p.game.as_deref(), p.system.as_deref()), (Some("Secret Name"), Some("snes")), "{name}");
    assert!(p.when.is_some(), "{name}");
    fs::write(e.dir.join("exit"), "").unwrap();
    assert_eq!(wait(&mut run, Duration::from_secs(5)), 0);
}

#[test]
fn menu_pauses_retroarch_and_unpauses_only_its_own_pause() {
    let e = setup("pause", false);
    let ra = FakeRa::new("PLAYING");
    let listener = listen(&e.dir.join("input.sock"));
    waiting_game(&e, "retroarch-cmd", RA_ACTIONS);
    let mut run = spawn_logged(&e, ra.port);
    read_pid(&e.dir.join("game"), Duration::from_secs(5));
    let d = Daemon::accept(&listener);
    d.send("fn_tap");
    ra.wait_for("LUME_MENU");
    assert_eq!(ra.plain(), ["GET_STATUS", "PAUSE_TOGGLE", "GET_STATUS"]);
    assert_eq!(*ra.state.lock().unwrap(), "PAUSED");
    let menu = ra.cmds().into_iter().find(|c| c.starts_with("LUME_MENU ")).unwrap();
    // no "Back to game" (the Fn tap) and no app menu row (its chord stays): 12.4
    assert_eq!(menu, "LUME_MENU Secret Name|End game|Reset|0");
    assert_eq!(d.received(), ["capture on"]);
    // B goes back: unpaused, the menu hidden, the controls returned
    d.send("nav b");
    assert_eq!(*ra.state.lock().unwrap(), "PLAYING");
    let plain = ra.plain();
    assert_eq!(&plain[plain.len() - 2..], ["PAUSE_TOGGLE", "GET_STATUS"], "PLAYING seen after it");
    assert!(ra.cmds().iter().any(|c| c == "LUME_MENU -"));
    assert_eq!(d.received(), ["capture off"]);
    // already paused by the user: the menu does not toggle, and leaves it paused
    *ra.state.lock().unwrap() = "PAUSED";
    let before = ra.plain().len();
    d.send("fn_tap");
    d.send("fn_tap");
    assert_eq!(&ra.plain()[before..], ["GET_STATUS"]);
    assert_eq!(*ra.state.lock().unwrap(), "PAUSED");
    fs::write(e.dir.join("exit"), "").unwrap();
    assert_eq!(wait(&mut run, Duration::from_secs(5)), 0);
}

/// The user, 2026-12-30: the menu closed and the game stayed paused; only leaving it helped.
#[test]
fn a_lost_unpause_is_sent_again_and_never_becomes_the_users_pause() {
    let e = setup("pauselost", false);
    let ra = FakeRa::new("PLAYING");
    let listener = listen(&e.dir.join("input.sock"));
    waiting_game(&e, "retroarch-cmd", RA_ACTIONS);
    let mut run = spawn_logged(&e, ra.port);
    read_pid(&e.dir.join("game"), Duration::from_secs(5));
    let d = Daemon::accept(&listener);
    let state = |want: &str| {
        let end = Instant::now() + Duration::from_secs(5);
        while *ra.state.lock().unwrap() != want {
            assert!(Instant::now() < end, "never {want}: {:?}", ra.plain());
            std::thread::sleep(Duration::from_millis(20));
        }
    };
    // one toggle lost: the game goes on all the same, and stays so
    d.send("fn_tap");
    state("PAUSED");
    *ra.lose.lock().unwrap() = 1;
    d.send("fn_tap");
    state("PLAYING");
    std::thread::sleep(Duration::from_millis(300));
    assert_eq!(*ra.state.lock().unwrap(), "PLAYING");
    // all the tries lost: the next opening finds our pause, and closing it plays the game
    d.send("fn_tap");
    state("PAUSED");
    *ra.lose.lock().unwrap() = 3;
    d.send("fn_tap");
    std::thread::sleep(Duration::from_millis(500));
    assert_eq!((*ra.lose.lock().unwrap(), *ra.state.lock().unwrap()), (0, "PAUSED"));
    d.send("fn_tap");
    d.send("fn_tap");
    state("PLAYING");
    fs::write(e.dir.join("exit"), "").unwrap();
    assert_eq!(wait(&mut run, Duration::from_secs(5)), 0);
}

#[test]
fn menu_reset_and_end_go_through_the_runner() {
    let e = setup("menuend", false);
    let ra = FakeRa::new("PLAYING");
    let listener = listen(&e.dir.join("input.sock"));
    waiting_game(&e, "retroarch-cmd", RA_ACTIONS);
    let mut run = spawn_logged(&e, ra.port);
    read_pid(&e.dir.join("game"), Duration::from_secs(5));
    let d = Daemon::accept(&listener);
    // Reset: Yes on top, No below with the focus; A without moving is No; Up then A is Yes
    d.send("fn_tap");
    d.send("nav down");
    d.send("nav a");
    assert!(ra.cmds().iter().any(|c| c == "LUME_MENU Reset the game?|Yes|No|1"), "{:?}", ra.cmds());
    d.send("nav a");
    assert!(!ra.plain().contains(&"RESET".to_string()));
    d.send("nav a");
    d.send("nav up");
    d.send("nav a");
    // the RESET while still paused (RetroArch runs 8 frames and pauses again), PAUSED seen,
    // then the unpause and PLAYING confirmed (an unpause and a RESET sent together left the
    // game paused on the GA36); lume-run waits ~300 ms after the RESET
    std::thread::sleep(Duration::from_millis(1000));
    let plain = ra.plain();
    assert_eq!(&plain[plain.len() - 4..], ["RESET", "GET_STATUS", "PAUSE_TOGGLE", "GET_STATUS"]);
    assert_eq!(*ra.state.lock().unwrap(), "PLAYING");
    // End game, first in the list: the polite quit (one QUIT); the menu reopens on Reset,
    // its last item, so Up goes back to End
    *ra.state.lock().unwrap() = "PLAYING";
    d.send("fn_tap");
    assert!(ra.cmds().iter().any(|c| c == "LUME_MENU Secret Name|End game|Reset|1"), "{:?}", ra.cmds());
    for n in ["nav up", "nav a", "nav up", "nav a"] {
        d.send(n);
    }
    ra.wait_for("QUIT");
    fs::write(e.dir.join("exit"), "").unwrap();
    assert_eq!(wait(&mut run, Duration::from_secs(5)), 0);
    assert!(e.events().contains("end=menu-quit"), "{}", e.events());
}

#[test]
fn silent_retroarch_is_stopped_and_force_closed() {
    let e = setup("silent", false);
    let ra = FakeRa::new("mute");
    let listener = listen(&e.dir.join("input.sock"));
    waiting_game(&e, "retroarch-cmd", RA_ACTIONS);
    let mut run = spawn_logged(&e, ra.port);
    let pid = read_pid(&e.dir.join("game"), Duration::from_secs(5));
    let d = Daemon::accept(&listener);
    let t0 = Instant::now();
    d.send("fn_tap");
    ra.wait_for("LUME_MENU");
    // the answer is awaited once, for 1 s (the rest of the 3 s is for a loaded PC)
    assert_eq!(ra.plain(), ["GET_STATUS"]);
    assert!(t0.elapsed() < Duration::from_secs(3), "{:?}", t0.elapsed());
    assert!(stops(pid), "the game is stopped");
    assert!(ra.cmds().iter().any(|c| c == "LUME_MENU Fake is not responding|End game|Force close|1"), "{:?}", ra.cmds());
    d.send("nav a");
    assert_eq!(wait(&mut run, Duration::from_secs(5)), 0);
    assert!(!alive(pid));
    assert!(e.events().contains("end=force-close"), "{}", e.events());
}

#[test]
fn menu_without_a_pause_action_freezes_the_group() {
    let e = setup("sigstop", false);
    let ra = FakeRa::new("PLAYING");
    let listener = listen(&e.dir.join("input.sock"));
    waiting_game(&e, "sigterm", "overlay=retroarch\n");
    let mut run = spawn_logged(&e, ra.port);
    let pid = read_pid(&e.dir.join("game"), Duration::from_secs(5));
    let d = Daemon::accept(&listener);
    d.send("fn_tap");
    assert!(stops(pid));
    // only End: no reset declared
    assert!(ra.cmds().iter().any(|c| c == "LUME_MENU Secret Name|End game|0"), "{:?}", ra.cmds());
    d.send("fn_tap");
    std::thread::sleep(Duration::from_millis(100));
    assert_ne!(proc_state(pid), 'T');
    fs::write(e.dir.join("exit"), "").unwrap();
    assert_eq!(wait(&mut run, Duration::from_secs(5)), 0);
}

#[test]
fn key_and_signal_actions_and_undeclared_ones() {
    let e = setup("keysig", false);
    let ra = FakeRa::new("PLAYING");
    let listener = listen(&e.dir.join("input.sock"));
    let d_ = e.dir.display().to_string();
    let game = format!("trap 'echo usr1 > \"{d_}/usr1\"' USR1; echo $$ > \"{d_}/game\"; while [ ! -f \"{d_}/exit\" ]; do sleep 0.05; done");
    e.step(1, 64, &format!("action=save_state key:KEY_F2\naction=load_state signal:SIGUSR1\n{}", launch("snes", "sigterm", 1, &["/bin/sh", "-c", &game])));
    e.step(2, 0, "");
    let mut run = spawn_logged(&e, ra.port);
    read_pid(&e.dir.join("game"), Duration::from_secs(5));
    let d = Daemon::accept(&listener);
    d.send("save_state");
    assert_eq!(d.received(), ["tap KEY_F2"]);
    d.send("load_state");
    assert!(until(|| e.dir.join("usr1").exists()), "SIGUSR1 to the game's group");
    // not declared: one log line, nothing else; no lume-menu: the menu, the hint, the bar and
    // the picture of Fn+Y (all drawn or taken by the system, any runner) say so
    d.send("app_menu");
    d.send("fn_tap");
    d.send("fn_hold B=app_menu Start=quit");
    d.send("hud");
    d.send("screenshot");
    // the last message was read: the game may end now
    assert!(until(|| stderr(&e).contains("screenshot: no lume-menu")), "{}", stderr(&e));
    assert!(ra.cmds().is_empty(), "{:?}", ra.cmds());
    fs::write(e.dir.join("exit"), "").unwrap();
    assert_eq!(wait(&mut run, Duration::from_secs(5)), 0);
    let log = stderr(&e);
    for line in ["action app_menu not supported by runner fake", "fn_tap ignored: runner fake draws no overlay",
                 "fn_hold ignored: no lume-menu to draw the hint (runner fake)",
                 "status bar: no lume-menu, the bar is not drawn", "screenshot: no lume-menu"] {
        assert!(log.contains(line), "{line}: {log}");
    }
}

#[test]
fn hint_and_bar_are_drawn_by_the_system() {
    let e = setup("hint", false);
    let ra = FakeRa::new("PLAYING");
    let listener = listen(&e.dir.join("input.sock"));
    waiting_game(&e, "retroarch-cmd", RA_ACTIONS);
    fake_lume_menu(&e, "ok");
    let mut run = spawn_logged(&e, ra.port);
    let pid = read_pid(&e.dir.join("game"), Duration::from_secs(5));
    let d = Daemon::accept(&listener);
    // one lume-menu for the game, started with it (its buffers are made once, 9.14)
    std::thread::sleep(Duration::from_millis(200));
    assert_eq!(fs::read_to_string(e.dir.join("menu.args")).unwrap().trim(), format!("--serve {pid} --hints Select|Back --warn Force close"));
    // the hint while Fn is held (the picture and the bar are the system's, always listed),
    // nothing to RetroArch
    d.send("fn_hold B=app_menu R1=save_state Y=screenshot X=hud Start=quit Vol=brightness");
    assert_eq!(menu_lines(&e), ["hint Fn+B\tFake menu|Fn+R1\tSave state|Fn+Y\tScreenshot|Fn+X\tStatus bar|Fn+Start\tEnd game"]);
    d.send("fn_release");
    assert_eq!(menu_lines(&e).last().unwrap(), "hint -");
    assert!(ra.cmds().is_empty(), "{:?}", ra.cmds());
    fs::remove_file(e.dir.join("menu.lines")).unwrap();
    // the bar: drawn by the system, renewed every second, then off; remembered for the next
    // game; nothing of it goes to RetroArch (the user, 2026-11-17)
    d.send("hud");
    std::thread::sleep(Duration::from_millis(1300));
    let bars = menu_lines(&e);
    assert!(bars.len() >= 2 && bars.iter().all(|b| b.starts_with("bar FPS --|CPU ")), "{bars:?}");
    assert_eq!(fs::read_to_string(e.dir.join("xdg/lume/hud")).unwrap(), "1\n");
    d.send("hud");
    assert_eq!(menu_lines(&e).last().unwrap(), "bar -");
    assert_eq!(fs::read_to_string(e.dir.join("xdg/lume/hud")).unwrap(), "0\n");
    // RetroArch has no bar or hint widget since launcher-adjustments 10.1 (patch 0012 keeps
    // only LUME_MENU): neither command may ever go to it
    assert!(!ra.cmds().iter().any(|c| c.starts_with("LUME_HUD") || c.starts_with("LUME_HINT")), "{:?}", ra.cmds());
    // the same process all along, ended with the game
    fs::write(e.dir.join("exit"), "").unwrap();
    assert_eq!(wait(&mut run, Duration::from_secs(5)), 0);
    assert_eq!(fs::read_to_string(e.dir.join("menu.starts")).unwrap().lines().count(), 1);
    assert_eq!(menu_lines(&e).last().unwrap(), "closed");
}

#[test]
fn the_level_line_is_drawn_by_lume_menu_over_a_game_that_is_not_retroarch() {
    // task 18.5: a port or a LÖVE game has no RetroArch to draw LUME_LEVEL; lume-menu draws
    // the line, in the theme's colors of level-colors
    let e = setup("level", false);
    let ra = FakeRa::new("PLAYING");
    let listener = listen(&e.dir.join("input.sock"));
    waiting_game(&e, "sigterm", "action=save_state key:KEY_F2\n");
    fake_lume_menu(&e, "ok");
    fs::create_dir_all(e.dir.join("storage/system/lume")).unwrap();
    fs::write(e.dir.join("storage/system/lume/level-colors"), "volume=aabbcc\nbrightness=DDEEFF\n").unwrap();
    let mut run = spawn_logged(&e, ra.port);
    read_pid(&e.dir.join("game"), Duration::from_secs(5));
    let d = Daemon::accept(&listener);
    d.send("volume 40");
    d.send("brightness 65");
    // an older lume-input (no percent): nothing to draw
    d.send("volume");
    fs::remove_file(e.dir.join("storage/system/lume/level-colors")).unwrap();
    d.send("volume 100");
    d.send("brightness 5");
    assert_eq!(menu_lines(&e), ["level right 40 aabbcc", "level left 65 ddeeff", "level right 100 4db3ff", "level left 5 ffffff"]);
    assert!(ra.cmds().is_empty(), "{:?}", ra.cmds());
    fs::write(e.dir.join("exit"), "").unwrap();
    assert_eq!(wait(&mut run, Duration::from_secs(5)), 0);
}

#[test]
fn the_brightness_line_carries_the_boards_risk_zone_to_lume_menu() {
    // launcher-adjustments 2.4: lume-ui writes the zone of a board with backlight_warn (GA36)
    // and the theme's caution color; only the brightness line gets them
    let e = setup("level-zone", false);
    let ra = FakeRa::new("PLAYING");
    let listener = listen(&e.dir.join("input.sock"));
    waiting_game(&e, "sigterm", "action=save_state key:KEY_F2\n");
    fake_lume_menu(&e, "ok");
    fs::create_dir_all(e.dir.join("storage/system/lume")).unwrap();
    fs::write(e.dir.join("storage/system/lume/level-colors"), "volume=aabbcc\nbrightness=ffffff\ncaution=FFB95C\nbrightness_zone=70\n").unwrap();
    let mut run = spawn_logged(&e, ra.port);
    read_pid(&e.dir.join("game"), Duration::from_secs(5));
    let d = Daemon::accept(&listener);
    d.send("brightness 80");
    d.send("volume 40");
    d.send("brightness 50");
    assert_eq!(menu_lines(&e), ["level left 80 ffffff 70 ffb95c", "level right 40 aabbcc", "level left 50 ffffff 70 ffb95c"]);
    fs::write(e.dir.join("exit"), "").unwrap();
    assert_eq!(wait(&mut run, Duration::from_secs(5)), 0);
}

#[test]
fn the_level_line_is_left_to_retroarch() {
    // RetroArch draws it from lume-input's LUME_LEVEL (patch 0011): nothing to lume-menu, so
    // there is never a second line; any of RetroArch's declarations is enough
    for (name, quit, extra) in [("level-ra", "retroarch-cmd", RA_ACTIONS), ("level-ra-overlay", "sigterm", "overlay=retroarch\n"),
                                ("level-ra-pause", "sigterm", "action=pause retroarch-pause\n")] {
        let e = setup(name, false);
        let ra = FakeRa::new("PLAYING");
        let listener = listen(&e.dir.join("input.sock"));
        waiting_game(&e, quit, extra);
        fake_lume_menu(&e, "ok");
        let mut run = spawn_logged(&e, ra.port);
        read_pid(&e.dir.join("game"), Duration::from_secs(5));
        let d = Daemon::accept(&listener);
        d.send("volume 40");
        d.send("brightness 65");
        assert!(!menu_lines(&e).iter().any(|l| l.starts_with("level")), "{name}: {:?}", menu_lines(&e));
        fs::write(e.dir.join("exit"), "").unwrap();
        assert_eq!(wait(&mut run, Duration::from_secs(5)), 0);
    }
}

/// The lines lume-run sent to the fake lume-menu so far.
fn menu_lines(e: &Env) -> Vec<String> {
    fs::read_to_string(e.dir.join("menu.lines")).unwrap_or_default().lines().map(String::from).collect()
}

/// A fake `lume-menu --serve`: every stdin line into `menu.lines`; "menu <answer>" to each
/// opening of the menu, "menu closed" to "menu -"; "closed" at the end of stdin.
fn fake_lume_menu(e: &Env, answer: &str) -> PathBuf {
    let p = e.dir.join("lume-menu");
    let d = e.dir.display().to_string();
    fs::write(
        &p,
        format!("#!/bin/sh\necho \"$*\" > \"{d}/menu.args\"\necho start >> \"{d}/menu.starts\"\nopen=\n\
                 while IFS= read -r l; do echo \"$l\" >> \"{d}/menu.lines\"\n\
                 case \"$l\" in\n'menu -') open=; echo 'menu closed';;\n\
                 'menu '*|'menu-live '*) if [ -z \"$open\" ]; then echo 'menu {answer}'; [ '{answer}' = ok ] && open=1; fi;;\nesac\n\
                 done\necho closed >> \"{d}/menu.lines\"\n"),
    )
    .unwrap();
    make_program(&p);
    p
}

#[test]
fn system_drawn_menu_on_a_runner_without_overlay() {
    // D14: lume-menu draws the menu over any runner; the group stays stopped while it is open
    let e = setup("sysmenu", false);
    let ra = FakeRa::new("PLAYING");
    let listener = listen(&e.dir.join("input.sock"));
    waiting_game(&e, "sigterm", "");
    let bin = fake_lume_menu(&e, "ok");
    let mut c = Command::new(env!("CARGO_BIN_EXE_lume-run"));
    c.env("FAKE", &e.dir)
        .env("XDG_RUNTIME_DIR", e.dir.join("xdg"))
        .env("LUME_UI", e.dir.join("ui"))
        .env("LUME_INDEX", "/bin/true")
        .env("LUME_RUN", e.dir.join("run"))
        .env("LUME_INPUT_SOCK", e.dir.join("input.sock"))
        .env("LUME_CGROUP", e.dir.join("no-cgroup"))
        .env("LUME_STORAGE", e.dir.join("storage"))
        .env("LUME_RA_PORT", ra.port.to_string())
        .env("LUME_MENU_BIN", &bin)
        .stdin(Stdio::null());
    let mut run = c.spawn().unwrap();
    let pid = read_pid(&e.dir.join("game"), Duration::from_secs(5));
    let d = Daemon::accept(&listener);
    for round in 0..2 {
        d.send("fn_tap");
        assert!(stops(pid), "the group is stopped while lume-menu draws");
        d.send("nav down");
        // B: back to the game, lume-menu gives the screen back, the group continues
        d.send("nav b");
        std::thread::sleep(Duration::from_millis(100));
        assert_ne!(proc_state(pid), 'T', "round {round}");
    }
    let args = fs::read_to_string(e.dir.join("menu.args")).unwrap();
    assert_eq!(args.trim(), format!("--serve {pid} --hints Select|Back --warn Force close"));
    // one row (End): Down redraws it in place
    let open = ["menu Secret Name|End game|0", "menu Secret Name|End game|0", "menu -"];
    assert_eq!(menu_lines(&e), [open, open].concat());
    assert!(!ra.cmds().iter().any(|c| c.starts_with("LUME_MENU")), "no widget: {:?}", ra.cmds());
    assert_eq!(d.received(), ["capture on", "capture off", "capture on", "capture off"]);
    fs::write(e.dir.join("exit"), "").unwrap();
    assert_eq!(wait(&mut run, Duration::from_secs(5)), 0);
    // one process for the whole game: the second opening started nothing new
    assert_eq!(fs::read_to_string(e.dir.join("menu.starts")).unwrap().lines().count(), 1);
    assert_eq!(menu_lines(&e).last().unwrap(), "closed");
}

#[test]
fn a_tap_stops_a_runner_without_pause_before_the_menu_is_asked_for() {
    // device-fixes 9.14: the game stops at once; lume-menu takes its time (here 300 ms) and
    // the game is already frozen while it draws
    let e = setup("stopfirst", false);
    let ra = FakeRa::new("PLAYING");
    let listener = listen(&e.dir.join("input.sock"));
    waiting_game(&e, "sigterm", "");
    let d_ = e.dir.display().to_string();
    let p = e.dir.join("lume-menu");
    fs::write(&p, format!("#!/bin/sh\nwhile IFS= read -r l; do case \"$l\" in\n'menu -') echo 'menu closed';;\n\
                           'menu '*) cat /proc/$(cat \"{d_}/game\")/stat > \"{d_}/stat.at.open\"; sleep 0.3; echo 'menu ok';;\nesac; done\n")).unwrap();
    make_program(&p);
    let mut run = spawn_logged(&e, ra.port);
    let pid = read_pid(&e.dir.join("game"), Duration::from_secs(5));
    let d = Daemon::accept(&listener);
    d.send("fn_tap");
    std::thread::sleep(Duration::from_millis(400));
    let stat = fs::read_to_string(e.dir.join("stat.at.open")).unwrap();
    assert_eq!(stat.rsplit(')').next().unwrap().trim_start().chars().next(), Some('T'), "{stat}");
    assert!(stops(pid));
    d.send("nav b");
    std::thread::sleep(Duration::from_millis(100));
    assert_ne!(proc_state(pid), 'T');
    assert!(!ra.cmds().iter().any(|c| c.starts_with("LUME_MENU")), "{:?}", ra.cmds());
    fs::write(e.dir.join("exit"), "").unwrap();
    assert_eq!(wait(&mut run, Duration::from_secs(5)), 0);
}

#[test]
fn failing_lume_menu_falls_back_to_the_widget() {
    let e = setup("sysmenufail", false);
    let ra = FakeRa::new("PLAYING");
    let listener = listen(&e.dir.join("input.sock"));
    waiting_game(&e, "retroarch-cmd", RA_ACTIONS);
    let bin = fake_lume_menu(&e, "fail no screen");
    let mut c = Command::new(env!("CARGO_BIN_EXE_lume-run"));
    c.env("FAKE", &e.dir)
        .env("XDG_RUNTIME_DIR", e.dir.join("xdg"))
        .env("LUME_UI", e.dir.join("ui"))
        .env("LUME_INDEX", "/bin/true")
        .env("LUME_RUN", e.dir.join("run"))
        .env("LUME_INPUT_SOCK", e.dir.join("input.sock"))
        .env("LUME_CGROUP", e.dir.join("no-cgroup"))
        .env("LUME_STORAGE", e.dir.join("storage"))
        .env("LUME_RA_PORT", ra.port.to_string())
        .env("LUME_MENU_BIN", &bin)
        .stdin(Stdio::null());
    let mut run = c.spawn().unwrap();
    let pid = read_pid(&e.dir.join("game"), Duration::from_secs(5));
    let d = Daemon::accept(&listener);
    d.send("fn_tap");
    ra.wait_for("LUME_MENU");
    // the group continues (only RetroArch's pause holds the game), the widget draws
    assert_ne!(proc_state(pid), 'T');
    d.send("fn_tap");
    assert_eq!(*ra.state.lock().unwrap(), "PLAYING");
    fs::write(e.dir.join("exit"), "").unwrap();
    assert_eq!(wait(&mut run, Duration::from_secs(5)), 0);
}

#[test]
fn session_sigterm_ends_the_game_and_the_supervisor() {
    let e = setup("session", false);
    let d = e.dir.display().to_string();
    e.step(1, 64, &launch("ports", "sigterm", 1, &["/bin/sh", "-c", &format!("echo $$ > \"{d}/game\"; while :; do sleep 1; done")]));
    let mut run = e.spawn(&[]);
    let game_pid = read_pid(&e.dir.join("game"), Duration::from_secs(5));
    unsafe { libc::kill(run.id() as i32, libc::SIGTERM) };
    assert_eq!(wait(&mut run, Duration::from_secs(5)), 0);
    std::thread::sleep(Duration::from_millis(100));
    assert!(!alive(game_pid));
    assert_eq!(e.ui_runs(), 1);
}

// ---- device-fixes 8.4: the sleep protocol (D11) ----

#[test]
fn suspend_pauses_retroarch_answers_and_resume_continues() {
    let e = setup("sleep-ra", false);
    let ra = FakeRa::new("PLAYING");
    let listener = listen(&e.dir.join("input.sock"));
    waiting_game(&e, "retroarch-cmd", RA_ACTIONS);
    let mut run = spawn_logged(&e, ra.port);
    read_pid(&e.dir.join("game"), Duration::from_secs(5));
    let d = Daemon::accept(&listener);
    d.send("suspend 7");
    assert_eq!(*ra.state.lock().unwrap(), "PAUSED");
    assert_eq!(d.received(), ["suspend_ok 7"]);
    d.send("resume 7");
    assert_eq!(*ra.state.lock().unwrap(), "PLAYING");
    assert!(d.received().is_empty(), "resume has no answer");
    // a second cycle, another sequence number
    d.send("suspend 8");
    assert_eq!(d.received(), ["suspend_ok 8"]);
    d.send("resume 8");
    assert_eq!(*ra.state.lock().unwrap(), "PLAYING");
    fs::write(e.dir.join("exit"), "").unwrap();
    assert_eq!(wait(&mut run, Duration::from_secs(5)), 0);
}

#[test]
fn suspend_leaves_a_game_the_user_paused_paused() {
    let e = setup("sleep-already", false);
    let ra = FakeRa::new("PAUSED");
    let listener = listen(&e.dir.join("input.sock"));
    waiting_game(&e, "retroarch-cmd", RA_ACTIONS);
    let mut run = spawn_logged(&e, ra.port);
    read_pid(&e.dir.join("game"), Duration::from_secs(5));
    let d = Daemon::accept(&listener);
    d.send("suspend 3");
    assert_eq!(d.received(), ["suspend_ok 3"]);
    d.send("resume 3");
    assert!(!ra.plain().contains(&"PAUSE_TOGGLE".to_string()), "{:?}", ra.plain());
    assert_eq!(*ra.state.lock().unwrap(), "PAUSED");
    fs::write(e.dir.join("exit"), "").unwrap();
    assert_eq!(wait(&mut run, Duration::from_secs(5)), 0);
}

#[test]
fn suspend_of_a_runner_without_pause_uses_sigstop_and_sigcont() {
    let e = setup("sleep-sigstop", false);
    let ra = FakeRa::new("PLAYING");
    let listener = listen(&e.dir.join("input.sock"));
    waiting_game(&e, "sigterm", "overlay=retroarch\n");
    let mut run = spawn_logged(&e, ra.port);
    let pid = read_pid(&e.dir.join("game"), Duration::from_secs(5));
    let d = Daemon::accept(&listener);
    d.send("suspend 12");
    assert!(stops(pid));
    assert_eq!(d.received(), ["suspend_ok 12"]);
    d.send("resume 12");
    std::thread::sleep(Duration::from_millis(100));
    assert_ne!(proc_state(pid), 'T');
    fs::write(e.dir.join("exit"), "").unwrap();
    assert_eq!(wait(&mut run, Duration::from_secs(5)), 0);
}

#[test]
fn suspend_with_the_lume_menu_open_keeps_the_menu() {
    let e = setup("sleep-menu", false);
    let ra = FakeRa::new("PLAYING");
    let listener = listen(&e.dir.join("input.sock"));
    waiting_game(&e, "retroarch-cmd", RA_ACTIONS);
    let mut run = spawn_logged(&e, ra.port);
    read_pid(&e.dir.join("game"), Duration::from_secs(5));
    let d = Daemon::accept(&listener);
    d.send("fn_tap");
    ra.wait_for("LUME_MENU");
    d.received();
    let before = ra.plain().len();
    d.send("suspend 5");
    assert_eq!(d.received(), ["suspend_ok 5"]);
    d.send("resume 5");
    // no second toggle and no unpause: the menu still owns the pause
    assert!(!ra.plain()[before..].contains(&"PAUSE_TOGGLE".to_string()), "{:?}", ra.plain());
    assert_eq!(*ra.state.lock().unwrap(), "PAUSED");
    d.send("nav b");
    assert_eq!(*ra.state.lock().unwrap(), "PLAYING");
    fs::write(e.dir.join("exit"), "").unwrap();
    assert_eq!(wait(&mut run, Duration::from_secs(5)), 0);
}

// ---- launcher-adjustments 5.2: the progress of the loading screens ----

/// The progress file of `task`, once `want` is in it (up to 5 s).
fn progress_with(e: &Env, task: &str, want: &str) -> String {
    let path = e.dir.join("run/progress").join(task);
    let end = Instant::now() + Duration::from_secs(5);
    loop {
        let text = fs::read_to_string(&path).unwrap_or_default();
        if text.contains(want) {
            return text;
        }
        assert!(Instant::now() < end, "{task}: no {want:?} in {text:?}");
        std::thread::sleep(Duration::from_millis(20));
    }
}

#[test]
fn retroarch_start_and_end_are_published_as_progress() {
    let e = setup("progress-ra", false);
    fs::create_dir_all(e.dir.join("run/progress")).unwrap();
    let ra = FakeRa::new("PLAYING");
    waiting_game(&e, "retroarch-cmd", RA_ACTIONS);
    let mut run = spawn_logged(&e, ra.port);
    read_pid(&e.dir.join("game"), Duration::from_secs(5));
    // the fake answers with its content and no frame counter: the start is done
    let load = progress_with(&e, "load", "state=done\n");
    assert!(ra.cmds().iter().any(|c| c == "GET_STATUS"), "{:?}", ra.cmds());
    assert!(!load.contains("Alpha") && !load.contains("Secret"), "never a name: {load}");
    // no more questions once the start is over
    let asked = ra.cmds().len();
    std::thread::sleep(Duration::from_millis(200));
    assert_eq!(ra.cmds().len(), asked);
    fs::write(e.dir.join("exit"), "").unwrap();
    assert_eq!(wait(&mut run, Duration::from_secs(5)), 0);
    let exit = progress_with(&e, "exit", "step=3\n");
    assert!(exit.contains("state=run\nbar=steps\nstep=3\ntotal=3\ntext=ld_e3\n"), "{exit}");
    assert!(exit.contains("\nexpect="), "the expected time of the step (16.7): {exit}");
    let mut names: Vec<_> = fs::read_dir(e.dir.join("run/progress")).unwrap().map(|d| d.unwrap().file_name().to_string_lossy().into_owned()).collect();
    names.sort();
    // the end's measures wait for the launcher, which ends it (16.7)
    assert_eq!(names, [".exit.learn", "exit", "load"], "load and exit, no temporary");
    let handover = fs::read_to_string(e.dir.join("run/progress/.exit.learn")).unwrap();
    assert!(handover.starts_with("variant=fake/fakecore\n") && !handover.contains("Secret"), "ids only: {handover}");
}

/// doom-core 4.6: Fn+Start while the game still loads (RetroArch drops a QUIT that comes
/// before its first frame, and the GA36 killed the Doom core with sig9): the QUIT waits for the
/// first frame, and the kill timeout counts from there.
#[test]
fn an_end_asked_while_loading_waits_for_the_first_frame() {
    let e = setup("quit-loading", false);
    fs::create_dir_all(e.dir.join("run/progress")).unwrap();
    let ra = FakeRa::new("CONTENTLESS");
    let listener = listen(&e.dir.join("input.sock"));
    waiting_game(&e, "retroarch-cmd", RA_ACTIONS);
    let mut run = spawn_logged(&e, ra.port);
    read_pid(&e.dir.join("game"), Duration::from_secs(5));
    progress_with(&e, "load", "step=2\n");
    accept_and_quit(&listener);
    // still loading: no QUIT, and no kill after the runner's 1 s timeout either
    std::thread::sleep(Duration::from_millis(1500));
    assert!(!ra.plain().contains(&"QUIT".to_string()), "{:?}", ra.plain());
    assert!(run.try_wait().unwrap().is_none(), "the game was not killed while loading");
    // the first frame: the QUIT goes now
    *ra.state.lock().unwrap() = "PLAYING";
    ra.wait_for("QUIT");
    fs::write(e.dir.join("exit"), "").unwrap();
    assert_eq!(wait(&mut run, Duration::from_secs(5)), 0);
    assert!(e.events().contains("end=quit-combo") && !e.events().contains("killed"), "{}", e.events());
}

/// Task 16.4: a runner without a port (no core either) moves by the real /proc: step 2 once
/// its process has the game's file open; it never opens the display here, so the start is
/// still running when the game ends, and fails. Nothing is asked on the network.
#[test]
fn a_runner_without_a_port_moves_by_proc_and_nothing_is_asked() {
    let e = setup("progress-native", false);
    fs::create_dir_all(e.dir.join("run/progress")).unwrap();
    let rom = e.dir.join("roms/snes/Secret Name.bin");
    fs::create_dir_all(rom.parent().unwrap()).unwrap();
    fs::write(&rom, "rom").unwrap();
    let ra = FakeRa::new("PLAYING");
    let d = e.dir.display().to_string();
    // the game opens its file a moment after the spawn, as a real one does
    let game = format!("echo $$ > \"{d}/game\"; sleep 0.3; exec 3< \"$1\"; while [ ! -f \"{d}/exit\" ]; do sleep 0.05; done");
    e.step(1, 64, &launch("snes", "sigterm", 1, &["/bin/sh", "-c", &game, "sh", rom.to_str().unwrap()]));
    e.step(2, 0, "");
    let mut run = spawn_logged(&e, ra.port);
    read_pid(&e.dir.join("game"), Duration::from_secs(5));
    let load = progress_with(&e, "load", "step=2\n");
    assert!(load.contains("state=run\n") && load.contains("text=ld_l2\n"), "{load}");
    assert!(!load.contains("Secret") && !load.contains("roms"), "keys only: {load}");
    fs::write(e.dir.join("exit"), "").unwrap();
    assert_eq!(wait(&mut run, Duration::from_secs(5)), 0);
    let load = progress_with(&e, "load", "state=fail\n");
    assert!(load.contains("step=2\n"), "{load}");
    progress_with(&e, "exit", "step=3\n");
    assert!(ra.cmds().is_empty(), "{:?}", ra.cmds());
}

/// A fake lume-menu that records the arguments of `--loading` (5.3); the `--serve` of the game
/// waits on its stdin.
fn loading_menu(e: &Env) -> PathBuf {
    let pm = e.dir.join("lume-menu");
    let args = e.dir.join("loading.args");
    fs::write(&pm, format!("#!/bin/sh\nif [ \"$1\" = --loading ]; then echo \"$*\" >> \"{}\"; else cat >/dev/null; fi\n", args.display())).unwrap();
    make_program(&pm);
    args
}

#[test]
fn the_end_of_a_game_starts_its_exit_screen_once() {
    let e = setup("loading-exit", false);
    fs::create_dir_all(e.dir.join("run/progress")).unwrap();
    let args = loading_menu(&e);
    let ra = FakeRa::new("PLAYING");
    waiting_game(&e, "sigterm", "");
    let mut run = spawn_logged(&e, ra.port);
    let pid = read_pid(&e.dir.join("game"), Duration::from_secs(5));
    // the game ends by itself: the exit screen over it, once
    fs::write(e.dir.join("exit"), "").unwrap();
    assert_eq!(wait(&mut run, Duration::from_secs(5)), 0);
    progress_with(&e, "exit", "step=3\n");
    let end = Instant::now() + Duration::from_secs(5);
    while !args.exists() && Instant::now() < end {
        std::thread::sleep(Duration::from_millis(20));
    }
    assert_eq!(fs::read_to_string(&args).unwrap(), format!("--loading exit --over {pid}\n"));
}

#[test]
fn without_the_progress_folder_there_is_no_exit_screen() {
    let e = setup("loading-none", false);
    let args = loading_menu(&e);
    let ra = FakeRa::new("PLAYING");
    waiting_game(&e, "sigterm", "");
    let mut run = spawn_logged(&e, ra.port);
    read_pid(&e.dir.join("game"), Duration::from_secs(5));
    fs::write(e.dir.join("exit"), "").unwrap();
    assert_eq!(wait(&mut run, Duration::from_secs(5)), 0);
    std::thread::sleep(Duration::from_millis(100));
    assert!(!args.exists());
}

#[test]
fn without_the_progress_folder_nothing_is_written_nor_asked() {
    let e = setup("progress-none", false);
    let ra = FakeRa::new("PLAYING");
    waiting_game(&e, "retroarch-cmd", RA_ACTIONS);
    let mut run = spawn_logged(&e, ra.port);
    read_pid(&e.dir.join("game"), Duration::from_secs(5));
    std::thread::sleep(Duration::from_millis(200));
    fs::write(e.dir.join("exit"), "").unwrap();
    assert_eq!(wait(&mut run, Duration::from_secs(5)), 0);
    assert!(ra.cmds().is_empty(), "{:?}", ra.cmds());
    assert!(!e.dir.join("run/progress").exists());
}

// ---- launcher-adjustments 12.3: the save state slots and the notices (D10) ----

/// A RetroArch game with its state files under `storage/states/snes/Secret Name`; the prefix.
fn slots_game(e: &Env) -> PathBuf {
    let dir = e.dir.join("storage/states/snes");
    fs::create_dir_all(&dir).unwrap();
    let prefix = dir.join("Secret Name");
    waiting_game(e, "retroarch-cmd", &format!("{RA_ACTIONS}states={}\n", prefix.display()));
    prefix
}

/// The notices lume-run sent to the fake lume-menu so far.
fn notes(e: &Env) -> Vec<String> {
    menu_lines(e).into_iter().filter(|l| l.starts_with("note ")).collect()
}

fn wait_notes(e: &Env, n: usize) -> Vec<String> {
    let end = Instant::now() + Duration::from_secs(5);
    loop {
        let got = notes(e);
        if got.len() >= n {
            return got;
        }
        assert!(Instant::now() < end, "only {got:?} after 5 s");
        std::thread::sleep(Duration::from_millis(20));
    }
}

/// "Slot N · hh:mm" with any time (the clock of the test)
fn is_slot_time(sub: &str, slot: &str) -> bool {
    sub.strip_prefix(&format!("{slot} · ")).is_some_and(|t| t.len() == 5 && t.as_bytes()[2] == b':')
}

/// A game of card 2: a state that is not written is told to the player with this line, and the card is
/// checked (second-card, step 12 of 6.8).
#[test]
fn a_state_that_fails_on_card_2_is_told_and_has_the_card_checked() {
    use std::io::Read;
    use std::os::unix::fs::OpenOptionsExt;
    let e = setup("slots-card2", false);
    let ra = FakeRa::new("PLAYING");
    let listener = listen(&e.dir.join("input.sock"));
    let vars = card2(&e);
    let two = e.dir.join("storage2");
    fs::create_dir_all(two.join("roms/snes")).unwrap();
    fs::write(two.join("roms/snes/G.sfc"), "rom").unwrap();
    let program = e.dir.join("fe");
    fs::write(&program, "#!/bin/sh\necho $$ > \"$FAKE/game\"\nwhile [ ! -f \"$FAKE/exit\" ]; do sleep 0.02; done\n").unwrap();
    make_program(&program);
    let fe = program.display();
    let root = two.display();
    let set = |k: &str, v: &str| format!("arg=--lume-set\narg={k}={root}/{v}\n");
    let text = format!(
        "kind=game\nsystem=snes\nrunner=retroarch\ncore=c\nquit=retroarch-cmd\ntimeout=1\npath=G.sfc\nstates={root}/states/G\ncard=2\n{RA_ACTIONS}arg={fe}\n\
         arg=--lume-set\narg=state_slot=0\n{}{}{}{}arg={root}/roms/snes/G.sfc\n",
        set("savefile_directory", "saves"),
        set("savestate_directory", "states"),
        set("rgui_config_directory", "system/retroarch/config"),
        set("input_remapping_directory", "system/retroarch/config/remaps"),
    );
    e.step(1, 64, &text);
    e.step(2, 0, "");
    let cmd = e.dir.join("run/card/cmd");
    let c = std::ffi::CString::new(cmd.to_str().unwrap()).unwrap();
    assert_eq!(unsafe { libc::mkfifo(c.as_ptr(), 0o620) }, 0);
    let mut asks = fs::OpenOptions::new().read(true).custom_flags(libc::O_NONBLOCK).open(cmd).unwrap();
    let mut asked = || {
        let mut s = String::new();
        let _ = asks.read_to_string(&mut s);
        s
    };
    fake_lume_menu(&e, "ok");
    let extra: Vec<(&str, &str)> = vars.iter().map(|(k, v)| (*k, v.as_str())).chain([("LUME_SAVE_WAIT_MS", "600")]).collect();
    let mut run = spawn_logged_with(&e, ra.port, &extra);
    read_pid(&e.dir.join("game"), Duration::from_secs(5));
    let d = Daemon::accept(&listener);
    d.send("save_state");
    ra.wait_for("SAVE_STATE");
    assert_eq!(asked(), "", "nothing while the state may still come");
    assert_eq!(wait_notes(&e, 1), ["note fail 3000 Could not save|Slot 1 · card error|"]);
    let end = Instant::now() + Duration::from_secs(5);
    let mut got = asked();
    while got.is_empty() && Instant::now() < end {
        std::thread::sleep(Duration::from_millis(20));
        got = asked();
    }
    assert_eq!(got, "check-card2\n");
    // savesync saw a write fail, and the card answers: the game stays, and each failure is told once
    slot2(&e, "slot2 ready\nslot2-unsaved 100 io");
    assert_eq!(wait_notes(&e, 2)[1], "note fail 5000 The save may not be on the card|Save again|");
    slot2(&e, "slot2 ready\nslot2-unsaved 100 io\ntrim running");
    slot2(&e, "slot2 ready\nslot2-unsaved 250 full");
    assert_eq!(wait_notes(&e, 3)[2..], ["note fail 5000 Card full|The save may not be on the card|"]);
    fs::write(e.dir.join("exit"), "").unwrap();
    assert_eq!(wait(&mut run, Duration::from_secs(5)), 0);
}

#[test]
fn a_save_shows_its_notice_and_a_write_error_its_failure() {
    let e = setup("slots-save", false);
    let ra = FakeRa::new("PLAYING");
    let listener = listen(&e.dir.join("input.sock"));
    let prefix = slots_game(&e);
    fake_lume_menu(&e, "ok");
    let mut run = spawn_logged_with(&e, ra.port, &[("LUME_SAVE_WAIT_MS", "600")]);
    read_pid(&e.dir.join("game"), Duration::from_secs(5));
    let d = Daemon::accept(&listener);
    // Fn+R1: SAVE_STATE, and the fake RetroArch writes the slot's file and its picture
    d.send("save_state");
    ra.wait_for("SAVE_STATE");
    let state = PathBuf::from(format!("{}.state", prefix.display()));
    fs::write(&state, b"state").unwrap();
    fs::write(format!("{}.state.png", prefix.display()), b"png").unwrap();
    let n = wait_notes(&e, 1);
    let parts: Vec<&str> = n[0].strip_prefix("note ok 2000 ").expect(&n[0]).split('|').collect();
    assert_eq!(parts[0], "State saved");
    assert!(is_slot_time(parts[1], "Slot 1"), "{n:?}");
    assert_eq!(parts[2], format!("{}.state.png", prefix.display()), "the slot's picture");
    // the card is full or protected: the file never changes, the failure after the wait
    d.send("save_state");
    let n = wait_notes(&e, 2);
    assert_eq!(n[1], "note fail 3000 Could not save|Slot 1 · card error|");
    assert_eq!(ra.plain(), ["SAVE_STATE", "SAVE_STATE"], "no slot step: the game started on Slot 1");
    fs::write(e.dir.join("exit"), "").unwrap();
    assert_eq!(wait(&mut run, Duration::from_secs(5)), 0);
    assert!(stderr(&e).contains("save: the file of slot 1 did not change"), "{}", stderr(&e));
}

#[test]
fn loading_an_empty_slot_shows_the_failure_and_sends_nothing() {
    let e = setup("slots-load", false);
    let ra = FakeRa::new("PLAYING");
    let listener = listen(&e.dir.join("input.sock"));
    let prefix = slots_game(&e);
    fake_lume_menu(&e, "ok");
    let mut run = spawn_logged(&e, ra.port);
    read_pid(&e.dir.join("game"), Duration::from_secs(5));
    let d = Daemon::accept(&listener);
    d.send("load_state");
    assert_eq!(wait_notes(&e, 1), ["note fail 3000 Nothing to load|Slot 1 · empty|"]);
    assert!(ra.plain().is_empty(), "{:?}", ra.plain());
    // a saved slot: LOAD_STATE and "State loaded" with the file's date
    fs::write(format!("{}.state", prefix.display()), b"state").unwrap();
    d.send("load_state");
    let n = wait_notes(&e, 2);
    assert!(n[1].starts_with("note ok 2000 State loaded|Slot 1 · ") && n[1].ends_with('|'), "{n:?}");
    assert_eq!(ra.plain(), ["LOAD_STATE"]);
    fs::write(e.dir.join("exit"), "").unwrap();
    assert_eq!(wait(&mut run, Duration::from_secs(5)), 0);
}

#[test]
fn fn_left_and_right_move_retroarchs_slot_and_show_it() {
    let e = setup("slots-step", false);
    let ra = FakeRa::new("PLAYING");
    let listener = listen(&e.dir.join("input.sock"));
    let prefix = slots_game(&e);
    // Slot 1 and Slot 2 saved: the cycle is Slot 1, 2, 3 (empty), back to 1
    fs::write(format!("{}.state", prefix.display()), b"a").unwrap();
    fs::write(format!("{}.state1", prefix.display()), b"b").unwrap();
    fs::write(format!("{}.state1.png", prefix.display()), b"png").unwrap();
    fake_lume_menu(&e, "ok");
    let mut run = spawn_logged(&e, ra.port);
    read_pid(&e.dir.join("game"), Duration::from_secs(5));
    let d = Daemon::accept(&listener);
    d.send("slot_next");
    let n = wait_notes(&e, 1);
    let parts: Vec<&str> = n[0].strip_prefix("note slot 1500 ").expect(&n[0]).split('|').collect();
    assert_eq!(parts[0], "◀ Slot 2 ▶");
    assert!(parts[1].len() == "28/11 21:40".len() && parts[1].contains('/'), "the file's date: {n:?}");
    assert_eq!(parts[2], format!("{}.state1.png", prefix.display()));
    d.send("slot_next");
    assert_eq!(wait_notes(&e, 2)[1], "note slot 1500 ◀ Slot 3 ▶|Empty|");
    // past the empty slot: back to Slot 1, RetroArch two steps down
    d.send("slot_next");
    assert!(wait_notes(&e, 3)[2].starts_with("note slot 1500 ◀ Slot 1 ▶|"));
    d.send("slot_prev");
    assert_eq!(wait_notes(&e, 4)[3], "note slot 1500 ◀ Slot 3 ▶|Empty|");
    std::thread::sleep(Duration::from_millis(500));
    assert_eq!(ra.plain(), ["STATE_SLOT_PLUS", "STATE_SLOT_PLUS", "STATE_SLOT_MINUS", "STATE_SLOT_MINUS", "STATE_SLOT_PLUS", "STATE_SLOT_PLUS"]);
    // the hint shows the current slot between Fn+L1 and Fn+Y
    d.send("fn_hold B=app_menu R1=save_state L1=load_state Left=slot_prev Right=slot_next Y=screenshot X=hud Start=quit");
    let hint = menu_lines(&e).into_iter().rev().find(|l| l.starts_with("hint ")).unwrap();
    assert_eq!(hint, "hint Fn+B\tFake menu|Fn+R1\tSave state|Fn+L1\tLoad state|Fn+◀▶\tChange slot: Slot 3|Fn+Y\tScreenshot|Fn+X\tStatus bar|Fn+Start\tEnd game");
    d.send("fn_release");
    // a save now goes to Slot 3 (RetroArch's slot 2), already there: no step before it
    d.send("save_state");
    ra.wait_for("SAVE_STATE");
    assert_eq!(ra.plain().len(), 7);
    fs::write(e.dir.join("exit"), "").unwrap();
    assert_eq!(wait(&mut run, Duration::from_secs(5)), 0);
}

#[test]
fn save_from_the_menu_closes_it_before_save_state() {
    let e = setup("slots-menu", false);
    let listener = listen(&e.dir.join("input.sock"));
    let ra = FakeRa::watching("PLAYING", Some(e.dir.join("menu.lines")));
    let prefix = slots_game(&e);
    // Slot 1 saved: the cycle is Slot 1 and Slot 2 (empty)
    fs::write(format!("{}.state", prefix.display()), b"a").unwrap();
    fake_lume_menu(&e, "ok");
    let mut run = spawn_logged(&e, ra.port);
    let pid = read_pid(&e.dir.join("game"), Duration::from_secs(5));
    let d = Daemon::accept(&listener);
    d.send("fn_tap");
    // the 5 items (12.4): End, Reset, then the state items last; the slot row with its date
    // at the right and its own footer hint
    let open = menu_lines(&e).last().unwrap().clone();
    let (head, tail) = open.split_once("◀ Slot 1 ▶\t").expect(&open);
    assert_eq!(head, "menu Secret Name|End game|Reset|Save state|Load state|");
    let (date, rest) = tail.split_once('\t').unwrap();
    assert!(date.len() == "28/11 21:40".len() && date.contains('/'), "{open}");
    assert_eq!(rest, "Change slot|0");
    // ▶ on the slot row: the row shows Slot 2; nothing to RetroArch while the game is stopped
    for n in ["nav down", "nav down", "nav down", "nav down", "nav right"] {
        d.send(n);
    }
    assert_eq!(menu_lines(&e).last().unwrap(),
               "menu Secret Name|End game|Reset|Save state|Load state|◀ Slot 2 ▶\tEmpty\tChange slot|4");
    assert!(stops(pid));
    assert!(!ra.plain().iter().any(|c| c.starts_with("STATE_SLOT")), "{:?}", ra.plain());
    assert!(notes(&e).is_empty(), "no notice over the menu");
    // Save state: the menu closes first, then RetroArch's slot moves and SAVE_STATE goes
    d.send("nav up");
    d.send("nav up");
    d.send("nav a");
    ra.wait_for("SAVE_STATE");
    let screen = ra.seen_at("SAVE_STATE").unwrap();
    assert_eq!(screen.lines().filter(|l| l.starts_with("menu")).next_back(), Some("menu -"), "the menu was gone: {screen}");
    let plain = ra.plain();
    assert_eq!(&plain[plain.len() - 4..], ["PAUSE_TOGGLE", "GET_STATUS", "STATE_SLOT_PLUS", "SAVE_STATE"]);
    // the save lands in Slot 2: its notice
    fs::write(format!("{}.state1", prefix.display()), b"state").unwrap();
    let n = wait_notes(&e, 1);
    assert!(n[0].starts_with("note ok 2000 State saved|Slot 2 · "), "{n:?}");
    // Load state on an empty slot from the menu: the failure, nothing to RetroArch
    // (Slot 2 is saved now: the cycle has Slot 3, empty); the menu reopens on Save state,
    // where it closed
    *ra.state.lock().unwrap() = "PLAYING";
    d.send("fn_tap");
    assert!(menu_lines(&e).last().unwrap().ends_with("|2"), "{:?}", menu_lines(&e).last());
    for n in ["nav down", "nav down", "nav right", "nav up", "nav a"] {
        d.send(n);
    }
    let n = wait_notes(&e, 2);
    assert_eq!(n[1], "note fail 3000 Nothing to load|Slot 3 · empty|");
    assert!(!ra.plain().contains(&"LOAD_STATE".to_string()));
    fs::write(e.dir.join("exit"), "").unwrap();
    assert_eq!(wait(&mut run, Duration::from_secs(5)), 0);
}

#[test]
fn a_runner_without_state_files_gets_no_state_items_nor_notices() {
    // RetroArch's actions but no `states=` (the menu without a game, or an older interface)
    let e = setup("slots-none", false);
    let ra = FakeRa::new("PLAYING");
    let listener = listen(&e.dir.join("input.sock"));
    waiting_game(&e, "retroarch-cmd", RA_ACTIONS);
    fake_lume_menu(&e, "ok");
    let mut run = spawn_logged(&e, ra.port);
    read_pid(&e.dir.join("game"), Duration::from_secs(5));
    let d = Daemon::accept(&listener);
    d.send("save_state");
    d.send("slot_next");
    d.send("fn_tap");
    assert_eq!(menu_lines(&e).last().unwrap(), "menu Secret Name|End game|Reset|0");
    d.send("nav b");
    std::thread::sleep(Duration::from_millis(200));
    assert!(notes(&e).is_empty(), "{:?}", notes(&e));
    assert_eq!(ra.plain().iter().filter(|c| c.starts_with("STATE_SLOT")).count(), 0);
    assert!(ra.plain().contains(&"SAVE_STATE".to_string()), "the plain command, as before");
    fs::write(e.dir.join("exit"), "").unwrap();
    assert_eq!(wait(&mut run, Duration::from_secs(5)), 0);
    assert!(stderr(&e).contains("action slot_next not supported by runner fake"), "{}", stderr(&e));
}

#[test]
fn the_reserve_menu_of_retroarch_has_no_state_items() {
    // lume-menu fails: RetroArch's LUME_MENU (patch 0012) keeps its short list (D10)
    let e = setup("slots-reserve", false);
    let ra = FakeRa::new("PLAYING");
    let listener = listen(&e.dir.join("input.sock"));
    slots_game(&e);
    fake_lume_menu(&e, "fail no plane");
    let mut run = spawn_logged(&e, ra.port);
    read_pid(&e.dir.join("game"), Duration::from_secs(5));
    let d = Daemon::accept(&listener);
    d.send("fn_tap");
    ra.wait_for("LUME_MENU");
    let menu = ra.cmds().into_iter().find(|c| c.starts_with("LUME_MENU ")).unwrap();
    assert_eq!(menu, "LUME_MENU Secret Name|End game|Reset|0");
    d.send("nav b");
    fs::write(e.dir.join("exit"), "").unwrap();
    assert_eq!(wait(&mut run, Duration::from_secs(5)), 0);
}

// ---- lume-link 6.1: a game linked to another console (D6, D8) ----

/// A fake RetroArch frontend: its arguments one per line in `args` (written whole, by a rename,
/// so a reader never sees a partial file), then its pid in `game` (so a test that waits for the
/// pid finds the arguments already there), then it waits for `exit`.
fn link_frontend(e: &Env) -> String {
    let d = e.dir.display().to_string();
    let p = e.dir.join("frontend");
    fs::write(&p, format!("#!/bin/sh\nprintf '%s\\n' \"$@\" > \"{d}/args.tmp\"\nmv \"{d}/args.tmp\" \"{d}/args\"\n\
                           echo $$ > \"{d}/game\"\n\
                           while [ ! -f \"{d}/exit\" ]; do sleep 0.05; done\n")).unwrap();
    make_program(&p);
    p.display().to_string()
}

/// A RetroArch game of `system` on `core`, opened with the launch file's `link=` value.
fn link_launch(system: &str, core: &str, link: &str, frontend: &str) -> String {
    format!(
        "kind=game\nsystem={system}\nrunner=retroarch\ncore={core}\nquit=retroarch-cmd\ntimeout=1\npath=Secret Name.x\n\
         {RA_ACTIONS}link={link}\narg={frontend}\narg=-L\narg=/usr/lib/libretro/{core}_libretro.so\n\
         arg=/storage/roms/{system}/Secret Name.x\n"
    )
}

/// lume-link's state file in a match (this console is member 2, the other a GA36), and its
/// FIFO with a reader, as `lume-link` keeps it open.
fn link_state(e: &Env, phase: &str) -> fs::File {
    let dir = e.dir.join("run/link");
    fs::create_dir_all(&dir).unwrap();
    let text = format!(
        "{{\"v\":1,\"phase\":\"{phase}\",\"pid\":1,\"me\":2,\"session\":\"s1\",\"members\":[\
         {{\"n\":1,\"name\":\"Lume GA36\",\"model\":\"ga36\",\"build\":\"1\"}},{{\"n\":2,\"name\":\"Lume R36S\",\"model\":\"r36s\",\"build\":\"1\"}}],\
         \"play\":{{\"invite\":3,\"from\":1,\"system\":\"snes\",\"core\":\"snes9x2005_plus_lume\",\"core_version\":\"1\",\
         \"modes\":[{{\"id\":\"pads\",\"max\":2}}],\"game\":\"G\",\"title\":\"T\",\
         \"start\":{{\"mode\":\"pads\",\"players\":[1,2],\"server\":\"10.55.8.214:55435\"}}}}}}\n"
    );
    let text = if phase == "match" { text } else { format!("{{\"v\":1,\"phase\":\"{phase}\",\"pid\":1,\"me\":0,\"reason\":\"link_lost\"}}\n") };
    assert!(lume_core::link::LinkState::parse(&text).is_some(), "{text}");
    fs::write(dir.join("state.tmp"), text).unwrap();
    fs::rename(dir.join("state.tmp"), dir.join("state")).unwrap();
    let fifo = dir.join("cmd");
    if !fifo.exists() {
        let c = std::ffi::CString::new(fifo.as_os_str().as_bytes()).unwrap();
        assert_eq!(unsafe { libc::mkfifo(c.as_ptr(), 0o660) }, 0);
    }
    use std::os::unix::fs::OpenOptionsExt;
    fs::OpenOptions::new().read(true).custom_flags(libc::O_NONBLOCK).open(&fifo).unwrap()
}

fn fifo_text(f: &mut fs::File, acc: &mut String) -> String {
    use std::io::Read;
    let mut buf = [0u8; 512];
    while let Ok(n) = f.read(&mut buf) {
        if n == 0 {
            break;
        }
        acc.push_str(&String::from_utf8_lossy(&buf[..n]));
    }
    acc.clone()
}

#[test]
fn a_match_runs_without_pause_load_state_or_reset_and_ends_for_the_other() {
    let e = setup("link-pads", false);
    let ra = FakeRa::new("PLAYING");
    let listener = listen(&e.dir.join("input.sock"));
    let fe = link_frontend(&e);
    e.step(1, 64, &link_launch("snes", "snes9x2005_plus_lume", "member 10.55.8.214:55435 pads", &fe));
    e.step(2, 0, "");
    let mut fifo = link_state(&e, "match");
    fake_lume_menu(&e, "ok");
    let cfg = e.dir.join("home/.config/retroarch/retroarch.cfg");
    let (cat, cfg_s) = (repo_catalog(), cfg.display().to_string());
    let mut run = spawn_logged_with(&e, ra.port, &[("LUME_CATALOG", &cat), ("LUME_RA_CFG", &cfg_s)]);
    let pid = read_pid(&e.dir.join("game"), Duration::from_secs(5));
    // D6: the settings of the run first (the frontend script reads them), the netplay after
    // the launcher's own pairs, then the game
    let args = game_args(&e);
    let at = args.iter().position(|a| a == "--connect").expect("netplay arguments");
    assert_eq!(&args[at..], ["--connect", "10.55.8.214", "--port", "55435", "-L", "/usr/lib/libretro/snes9x2005_plus_lume_libretro.so", "/storage/roms/snes/Secret Name.x"]);
    assert!(args[..at].chunks(2).all(|p| p[0] == "--lume-set"), "{args:?}");
    for kv in ["netplay_public_announce=false", "netplay_nat_traversal=false", "netplay_allow_pausing=false",
               "input_load_state=nul", "input_reset=nul", "input_toggle_fast_forward=nul", "netplay_input_latency_frames_min=1"] {
        assert!(args[..at].contains(&kv.to_string()), "{kv}: {args:?}");
    }
    let d = Daemon::accept(&listener);
    // D8: the menu opens without pausing or stopping the game, drawn by lume-menu on a plane of its
    // own over the running game, with no Reset; the controls are taken
    d.send("fn_tap");
    let end = Instant::now() + Duration::from_secs(5);
    while !menu_lines(&e).iter().any(|l| l.starts_with("menu-live ")) && Instant::now() < end {
        std::thread::sleep(Duration::from_millis(20));
    }
    let asked: Vec<String> = menu_lines(&e).into_iter().filter(|l| l.starts_with("menu")).collect();
    assert_eq!(asked, ["menu-live Secret Name|End game|0"]);
    assert_ne!(proc_state(pid), 'T');
    assert!(ra.plain().is_empty(), "no GET_STATUS, no PAUSE_TOGGLE: {:?}", ra.plain());
    assert_eq!(d.received(), ["capture on"]);
    std::thread::sleep(Duration::from_millis(1200));
    assert_ne!(proc_state(pid), 'T', "still running a second later");
    // the capture is renewed every second while the menu is open
    assert!(d.received().iter().all(|m| m == "capture on"));
    d.send("nav b");
    assert_eq!(d.received(), ["capture off"]);
    assert!(menu_lines(&e).iter().any(|l| l == "menu -"));
    assert!(!ra.cmds().iter().any(|c| c.starts_with("LUME_MENU")), "no widget: {:?}", ra.cmds());
    // Load state and RetroArch's menu do not count, with the notice; a save still goes
    d.send("load_state");
    d.send("app_menu");
    d.send("save_state");
    let n = wait_notes(&e, 2);
    assert_eq!(n[..2], ["note fail 3000 Not in a match|Load state|", "note fail 3000 Not in a match|RetroArch menu|"]);
    ra.wait_for("SAVE_STATE");
    assert_eq!(ra.plain(), ["SAVE_STATE"]);
    // the power button: the match ends for the other before the console sleeps
    let mut got = String::new();
    d.send("suspend 4");
    // the frozen request of lume-link (3.2), with the match's invitation
    assert_eq!(fifo_text(&mut fifo, &mut got), "{\"v\":1,\"req\":\"end\",\"invite\":3,\"reason\":\"sleep\"}\n");
    assert_eq!(d.received(), ["suspend_ok 4"]);
    d.send("resume 4");
    // the cable goes away: the notice within the next second or two, the game goes on
    link_state(&e, "lost");
    let n = wait_notes(&e, 3);
    assert_eq!(n[2], "note fail 5000 The GA36 disconnected|The game goes on here|");
    assert!(alive(pid));
    fs::write(e.dir.join("exit"), "").unwrap();
    assert_eq!(wait(&mut run, Duration::from_secs(5)), 0);
    // one end per game: the sleep already told the others
    assert_eq!(fifo_text(&mut fifo, &mut got), "{\"v\":1,\"req\":\"end\",\"invite\":3,\"reason\":\"sleep\"}\n");
    assert!(stderr(&e).contains("link: member of a pads match"), "{}", stderr(&e));
}

#[test]
fn a_fn_tap_in_a_match_of_a_love_game_keeps_the_buttons_and_says_so() {
    // nothing draws a menu over a running LÖVE game: the tap took the buttons with no menu on
    // the screen (seen on the R36S, 2026-12-23)
    let e = setup("link-love-fn", false);
    let ra = FakeRa::new("PLAYING");
    let listener = listen(&e.dir.join("input.sock"));
    let fe = link_frontend(&e);
    e.step(1, 64, &format!("kind=game\nsystem=love\nrunner=love\nquit=sigterm\ntimeout=1\npath=Secret Name.love\n\
                            link=member 10.55.8.214:55435 lan\narg={fe}\n"));
    e.step(2, 0, "");
    let _fifo = link_state(&e, "match");
    fake_lume_menu(&e, "ok");
    let cat = repo_catalog();
    let mut run = spawn_logged_with(&e, ra.port, &[("LUME_CATALOG", &cat)]);
    let pid = read_pid(&e.dir.join("game"), Duration::from_secs(5));
    let d = Daemon::accept(&listener);
    d.send("fn_tap");
    assert_eq!(wait_notes(&e, 1)[0], "note fail 3000 No menu in a match|Fn+Start ends the game|");
    assert!(d.received().is_empty(), "the buttons stay with the game");
    assert_ne!(proc_state(pid), 'T', "the game runs");
    assert!(ra.cmds().is_empty(), "no RetroArch to draw a menu: {:?}", ra.cmds());
    fs::write(e.dir.join("exit"), "").unwrap();
    assert_eq!(wait(&mut run, Duration::from_secs(5)), 0);
}

#[test]
fn a_player_ending_the_match_tells_the_other_and_the_next_game_is_alone() {
    let e = setup("link-quit", false);
    let ra = FakeRa::new("PLAYING");
    let listener = listen(&e.dir.join("input.sock"));
    let fe = link_frontend(&e);
    e.step(1, 64, &link_launch("snes", "snes9x2005_plus_lume", "center 10.55.237.17:55435 pads", &fe));
    // the same game alone afterwards
    e.step(2, 64, &format!("kind=game\nsystem=snes\nrunner=retroarch\ncore=snes9x2005_plus_lume\nquit=sigterm\ntimeout=1\n\
                             {RA_ACTIONS}arg={fe}\narg=-L\narg=x.so\narg=/storage/roms/snes/Secret Name.x\n"));
    e.step(3, 0, "");
    let mut fifo = link_state(&e, "match");
    let (cat, cfg) = (repo_catalog(), e.dir.join("ra.cfg").display().to_string());
    let mut run = spawn_logged_with(&e, ra.port, &[("LUME_CATALOG", &cat), ("LUME_RA_CFG", &cfg)]);
    read_pid(&e.dir.join("game"), Duration::from_secs(5));
    let _ = fs::remove_file(e.dir.join("game"));
    let args = fs::read_to_string(e.dir.join("args")).unwrap();
    assert!(args.contains("\n--host\n--port\n55435\n-L\n"), "{args}");
    let d = Daemon::accept(&listener);
    // Fn+Start: the fake RetroArch ignores QUIT, so the game is killed after its timeout
    d.send("quit");
    ra.wait_for("QUIT");
    // the second game: no netplay and no setting of the match; load state counts again
    read_pid(&e.dir.join("game"), Duration::from_secs(5));
    let end = Instant::now() + Duration::from_secs(2);
    let args = loop {
        let a = fs::read_to_string(e.dir.join("args")).unwrap_or_default();
        if a.contains("x.so") || Instant::now() > end {
            break a;
        }
        std::thread::sleep(Duration::from_millis(20));
    };
    assert_eq!(args, "-L\nx.so\n/storage/roms/snes/Secret Name.x\n", "a game alone gets nothing of the match");
    let d2 = Daemon::accept(&listener);
    d2.send("load_state");
    ra.wait_for("LOAD_STATE");
    fs::write(e.dir.join("exit"), "").unwrap();
    assert_eq!(wait(&mut run, Duration::from_secs(10)), 0);
    let mut got = String::new();
    // only the match ends the match; the game alone is busy while it runs (D15)
    assert_eq!(
        fifo_text(&mut fifo, &mut got),
        "{\"v\":1,\"req\":\"end\",\"invite\":3,\"reason\":\"quit\"}\n{\"v\":1,\"req\":\"busy\",\"on\":true}\n{\"v\":1,\"req\":\"busy\",\"on\":false}\n"
    );
    drop(d);
}

#[test]
fn a_gb_cable_match_reads_its_options_from_a_session_file_and_leaves_the_users_alone() {
    let e = setup("link-cable", false);
    let ra = FakeRa::new("PLAYING");
    let _listener = listen(&e.dir.join("input.sock"));
    let d = e.dir.display().to_string();
    // a fake RetroArch frontend that reads the options file it is given and writes into it on
    // exit, as RetroArch saves its core options
    let fe = e.dir.join("frontend");
    fs::write(&fe, format!("#!/bin/sh\nprintf '%s\\n' \"$@\" > \"{d}/args\"\nfor a in \"$@\"; do case \"$a\" in core_options_path=*) p=${{a#core_options_path=}};; esac; done\n\
                            cp \"$p\" \"{d}/seen.opt\"\necho 'gambatte_gb_colorization = \"off\"' >> \"$p\"\nexit 0\n")).unwrap();
    make_program(&fe);
    e.step(1, 64, &link_launch("gb", "gambatte_lume", "member 10.55.8.214:56400 cable", &fe.display().to_string()));
    e.step(2, 0, "");
    fs::create_dir_all(e.dir.join("info")).unwrap();
    fs::write(e.dir.join("info/gambatte_lume_libretro.info"), "corename = \"Gambatte (lume)\"\n").unwrap();
    let cfg = e.dir.join("home/.config/retroarch/retroarch.cfg");
    let opts = cfg.parent().unwrap().join("config/Gambatte");
    fs::create_dir_all(&opts).unwrap();
    let user = b"gambatte_gb_colorization = \"auto\"\r\ngambatte_gb_link_mode = \"Not Connected\"\n# mine\n";
    fs::write(opts.join("Gambatte.opt"), user).unwrap();
    let (cat, cfg_s, info) = (repo_catalog(), cfg.display().to_string(), e.dir.join("info").display().to_string());
    let mut run = spawn_logged_with(&e, ra.port, &[("LUME_CATALOG", &cat), ("LUME_RA_CFG", &cfg_s), ("LUME_INFO", &info)]);
    assert_eq!(wait(&mut run, Duration::from_secs(10)), 0);
    let args = fs::read_to_string(e.dir.join("args")).unwrap();
    assert!(!args.contains("--connect") && !args.contains("--host"), "the core's own cable: no netplay\n{args}");
    assert!(args.contains("\nglobal_core_options=true\n") && args.contains("\ngame_specific_options=false\n"), "{args}");
    let seen = fs::read_to_string(e.dir.join("seen.opt")).unwrap();
    assert!(seen.contains("gambatte_gb_link_mode = \"Network Client\"\n") && seen.contains("gambatte_gb_colorization = \"auto\""), "{seen}");
    assert!(seen.contains("gambatte_gb_link_network_port = \"56400\"\n"));
    // the user's file byte for byte, and the session's gone with the game
    assert_eq!(fs::read(opts.join("Gambatte.opt")).unwrap(), user);
    assert_eq!(fs::read_dir(&opts).unwrap().count(), 1);
    assert!(!e.dir.join("xdg/lume/link-core-options.opt").exists());
}

#[test]
fn a_game_alone_during_a_session_gets_the_standby_netplay_settings_of_a_netpacket_core() {
    // 5.3: a core that can host with the game open, a session open, no match yet
    let e = setup("link-standby", false);
    let ra = FakeRa::new("PLAYING");
    let _listener = listen(&e.dir.join("input.sock"));
    let fe = link_frontend(&e);
    let alone = |core: &str| format!("kind=game\nsystem=gba\nrunner=retroarch\ncore={core}\nquit=sigterm\ntimeout=1\n{RA_ACTIONS}arg={fe}\narg=-L\narg=x.so\narg=/r/gba/a.gba\n");
    e.step(1, 64, &alone("pk"));
    e.step(2, 0, "");
    let cat = e.dir.join("systems.json");
    fs::write(&cat, r#"{"schema":3,"systems":[],"cores":{"pk":{"package":"p","file":"pk_libretro.so",
        "link":[{"id":"cable","max":4,"how":"netpacket","same":["core_version"]}]}}}"#).unwrap();
    fs::create_dir_all(e.dir.join("run/link")).unwrap();
    fs::write(e.dir.join("run/link/state"), "{\"v\":1,\"phase\":\"session\",\"pid\":1,\"me\":2,\"session\":\"s1\",\"members\":[\
        {\"n\":1,\"name\":\"Lume GA36\",\"model\":\"ga36\",\"build\":\"1\"},{\"n\":2,\"name\":\"Lume R36S\",\"model\":\"r36s\",\"build\":\"1\"}]}\n").unwrap();
    let (cat_s, cfg) = (cat.display().to_string(), e.dir.join("ra.cfg").display().to_string());
    // a file a crashed core left before this game: it does not count
    fs::create_dir_all(e.dir.join("xdg/lume")).unwrap();
    let want = e.dir.join("xdg/lume/link-want");
    fs::write(&want, format!("{}\n", std::process::id())).unwrap();
    let mut run = spawn_logged_with(&e, ra.port, &[("LUME_CATALOG", &cat_s), ("LUME_RA_CFG", &cfg), ("LUME_LINK_WANT_GRACE_MS", "300")]);
    let pid = read_pid(&e.dir.join("game"), Duration::from_secs(5));
    let args = fs::read_to_string(e.dir.join("args")).unwrap();
    for kv in ["netplay_public_announce=false", "netplay_nat_traversal=false", "netplay_ip_port=55435"] {
        assert!(args.contains(&format!("--lume-set\n{kv}\n")), "{kv}: {args}");
    }
    assert!(!args.contains("--host") && !args.contains("input_load_state"), "not a match: nothing else\n{args}");
    // 5.7: the flag of a game that links by itself, for usb-gadget, only while the core says the
    // game is in its link menu (link-want with a living pid)
    let flag = e.dir.join("xdg/lume/link-auto");
    std::thread::sleep(Duration::from_millis(1500));
    assert!(!want.exists() && !flag.exists(), "the game is not in its link menu: no probe");
    fs::write(&want, format!("{}\n", std::process::id())).unwrap();
    let until = |cond: &dyn Fn() -> bool, what: &str| {
        let end = Instant::now() + Duration::from_secs(5);
        while !cond() {
            assert!(Instant::now() < end, "{what}");
            std::thread::sleep(Duration::from_millis(50));
        }
    };
    until(&|| fs::read_to_string(&flag).ok() == Some(format!("{pid}\n")), "the flag with the game's pid");
    // the game leaves its link menu: the flag goes after the grace, the game goes on
    fs::remove_file(&want).unwrap();
    until(&|| !flag.exists(), "the flag gone");
    assert!(alive(pid));
    fs::write(&want, format!("{}\n", std::process::id())).unwrap();
    until(&|| flag.exists(), "the flag back with the link menu");
    fs::write(e.dir.join("exit"), "").unwrap();
    assert_eq!(wait(&mut run, Duration::from_secs(5)), 0);
    assert!(!flag.exists(), "gone with the game");
}

#[test]
fn a_netpacket_game_gets_the_standby_settings_even_without_a_session() {
    // 5.5: the cable may go in while the game runs; no flag for a core without such a mode
    let e = setup("link-standby-alone", false);
    let ra = FakeRa::new("PLAYING");
    let _listener = listen(&e.dir.join("input.sock"));
    let fe = link_frontend(&e);
    let game = |core: &str| format!("kind=game\nsystem=gba\nrunner=retroarch\ncore={core}\nquit=sigterm\ntimeout=1\n{RA_ACTIONS}arg={fe}\narg=-L\narg=x.so\narg=/r/gba/a.gba\n");
    e.step(1, 64, &game("pk"));
    e.step(2, 64, &game("other"));
    e.step(3, 0, "");
    let cat = auto_catalog(&e);
    let mut run = spawn_logged_with(&e, ra.port, &[("LUME_CATALOG", &cat), ("LUME_RA_CFG", &e.dir.join("ra.cfg").display().to_string())]);
    read_pid(&e.dir.join("game"), Duration::from_secs(5));
    let args = fs::read_to_string(e.dir.join("args")).unwrap();
    assert!(args.contains("--lume-set\nnetplay_ip_port=55435\n"), "{args}");
    // the core says the game is in its link menu (5.7)
    fs::write(e.dir.join("xdg/lume/link-want"), format!("{}\n", std::process::id())).unwrap();
    let end = Instant::now() + Duration::from_secs(5);
    while !e.dir.join("xdg/lume/link-auto").exists() {
        assert!(Instant::now() < end, "no flag");
        std::thread::sleep(Duration::from_millis(50));
    }
    let _ = fs::remove_file(e.dir.join("game"));
    fs::write(e.dir.join("exit"), "").unwrap();
    read_pid(&e.dir.join("game"), Duration::from_secs(5));
    assert!(!e.dir.join("xdg/lume/link-auto").exists(), "another core: no flag");
    assert_eq!(wait(&mut run, Duration::from_secs(5)), 0);
}

// ---- lume-link 5.5: the automatic link of the direct cable ----

/// A catalog with one core, `pk`, that links GBA games by packets.
fn auto_catalog(e: &Env) -> String {
    let cat = e.dir.join("systems.json");
    fs::write(&cat, r#"{"schema":3,"systems":[],"cores":{"pk":{"package":"p","file":"pk_libretro.so",
        "link":[{"id":"wireless","max":2,"how":"netpacket","same":["core_version"]}]}}}"#).unwrap();
    cat.display().to_string()
}

/// The pid of a lume-link that runs: a state file of a dead one is not read. The test's own; a
/// new lume-link (the cable back in) is pid 1.
fn own() -> u32 {
    std::process::id()
}

/// lume-link's state with an automatic play: this console is `me`, the other one the other
/// model; `start` the players and the server; `pid` a living process ([`own`] or 1).
fn auto_state(e: &Env, pid: u32, phase: &str, me: u8, invite: u32, start: Option<(&str, &str)>) {
    auto_state_of(e, ("gba", "pk", "wireless"), pid, phase, me, invite, start);
}

/// [`auto_state`] for a game of `(system, core, mode)`.
fn auto_state_of(e: &Env, game: (&str, &str, &str), pid: u32, phase: &str, me: u8, invite: u32, start: Option<(&str, &str)>) {
    let (system, core, mode) = game;
    let dir = e.dir.join("run/link");
    fs::create_dir_all(&dir).unwrap();
    let start = start.map_or(String::new(), |(players, server)| format!(",\"start\":{{\"mode\":\"{mode}\",\"players\":[{players}],\"server\":\"{server}\"}}"));
    let play = if phase == "session" {
        String::new()
    } else {
        format!(",\"play\":{{\"invite\":{invite},\"from\":2,\"system\":\"{system}\",\"core\":\"{core}\",\"core_version\":\"unknown\",\
                 \"modes\":[{{\"id\":\"{mode}\",\"max\":2}}],\"game\":\"ABCD\",\"title\":\"T\"{start},\"auto\":true}}")
    };
    let text = format!(
        "{{\"v\":1,\"phase\":\"{phase}\",\"pid\":{pid},\"me\":{me},\"session\":\"s1\",\"members\":[\
         {{\"n\":1,\"name\":\"Lume R36S\",\"model\":\"r36s\",\"build\":\"1\"}},{{\"n\":2,\"name\":\"Lume GA36\",\"model\":\"ga36\",\"build\":\"1\"}}]{play}}}\n"
    );
    assert!(lume_core::link::LinkState::parse(&text).is_some(), "{text}");
    fs::write(dir.join("state.tmp"), text).unwrap();
    fs::rename(dir.join("state.tmp"), dir.join("state")).unwrap();
}

/// The FIFO of lume-link with a reader.
fn auto_fifo(e: &Env) -> fs::File {
    let dir = e.dir.join("run/link");
    fs::create_dir_all(&dir).unwrap();
    let fifo = dir.join("cmd");
    let c = std::ffi::CString::new(fifo.as_os_str().as_bytes()).unwrap();
    assert_eq!(unsafe { libc::mkfifo(c.as_ptr(), 0o660) }, 0);
    use std::os::unix::fs::OpenOptionsExt;
    fs::OpenOptions::new().read(true).custom_flags(libc::O_NONBLOCK).open(&fifo).unwrap()
}

/// The requests lume-run wrote so far, decoded.
fn requests(f: &mut fs::File, acc: &mut String) -> Vec<lume_core::link::Request> {
    fifo_text(f, acc).lines().map(|l| lume_core::link::Request::decode(l.as_bytes()).unwrap()).collect()
}

fn wait_requests(f: &mut fs::File, acc: &mut String, n: usize) -> Vec<lume_core::link::Request> {
    let end = Instant::now() + Duration::from_secs(5);
    loop {
        let r = requests(f, acc);
        if r.len() >= n {
            return r;
        }
        assert!(Instant::now() < end, "only {r:?} after 5 s");
        std::thread::sleep(Duration::from_millis(20));
    }
}

/// A GBA game on `pk` with its states under `storage/states/gba/a` and its save in
/// `storage/saves/gba/a.srm`; the states prefix.
fn auto_game(e: &Env, fe: &str) -> PathBuf {
    let states = e.dir.join("storage/states/gba");
    fs::create_dir_all(&states).unwrap();
    fs::create_dir_all(e.dir.join("storage/saves/gba")).unwrap();
    fs::write(e.dir.join("storage/saves/gba/a.srm"), b"sram").unwrap();
    let prefix = states.join("a");
    e.step(1, 64, &format!("kind=game\nsystem=gba\nrunner=retroarch\ncore=pk\nquit=retroarch-cmd\ntimeout=1\npath=a.gba\n\
                             {RA_ACTIONS}states={}\narg={fe}\narg=-L\narg=pk.so\narg=/storage/roms/gba/a.gba\n", prefix.display()));
    e.step(2, 0, "");
    prefix
}

#[test]
fn the_center_copies_the_save_hosts_in_place_once_and_tells_the_match() {
    use lume_core::link::{Reason, Request};
    let e = setup("auto-center", false);
    let ra = FakeRa::new("PLAYING");
    let _listener = listen(&e.dir.join("input.sock"));
    let fe = link_frontend(&e);
    auto_game(&e, &fe);
    fake_lume_menu(&e, "ok");
    let cat = auto_catalog(&e);
    let (_pp, mut pw) = power_fifo(&e);
    let mut power = String::new();
    let mut run = spawn_logged_with(&e, ra.port, &[("LUME_CATALOG", &cat), ("LUME_RA_CFG", &e.dir.join("ra.cfg").display().to_string())]);
    let pid = read_pid(&e.dir.join("game"), Duration::from_secs(5));
    // the game enters its link menu (5.7): the flag for usb-gadget
    fs::write(e.dir.join("xdg/lume/link-want"), format!("{}\n", std::process::id())).unwrap();
    let end = Instant::now() + Duration::from_secs(5);
    while fs::read_to_string(e.dir.join("xdg/lume/link-auto")).ok() != Some(format!("{pid}\n")) {
        assert!(Instant::now() < end, "no flag");
        std::thread::sleep(Duration::from_millis(50));
    }
    // the cable goes in: lume-link starts and is told of the game, with its offer
    let mut fifo = auto_fifo(&e);
    let mut acc = String::new();
    auto_state(&e, own(),"session", 1, 0, None);
    let r = wait_requests(&mut fifo, &mut acc, 1);
    match &r[0] {
        Request::Busy { on: true, auto: Some(o) } => assert_eq!((o.system.as_str(), o.core.as_str(), o.modes[0].id.as_str()), ("gba", "pk", "wireless")),
        other => panic!("{other:?}"),
    }
    // the match forms: the center hosts in place
    auto_state(&e, own(),"starting", 1, 16777217, Some(("1,2", "10.55.0.202:0")));
    let r = wait_requests(&mut fifo, &mut acc, 3);
    assert_eq!(r[1..], [Request::Ready { invite: 16777217 }, Request::Serving { invite: 16777217, port: 55435, pad: None }]);
    ra.wait_for("NETPLAY_HOST_TOGGLE");
    // D11: RetroArch listens on the link address only, read from the file it was given
    assert_eq!(fs::read_to_string(e.dir.join("xdg/lume/link-bind")).unwrap(), "10.55.0.202\n");
    let copies = e.dir.join("storage/saves/.link-copies/gba/a");
    assert_eq!(fs::read_dir(&copies).unwrap().count(), 1, "the save copied before the match (6.2)");
    auto_state(&e, own(),"match", 1, 16777217, Some(("1,2", "10.55.0.202:55435")));
    let n = wait_notes(&e, 1);
    assert_eq!(n[0], "note ok 5000 Linked with the GA36|Link cable connected|");
    // 5.7: the match runs in the performance mode, switched in the running game
    wait_power(&mut pw, &mut power, "match on\n");
    assert!(scenarios(&power).starts_with("game gba pk ") && !power.contains("end\n"), "{power}");
    // the cable goes: lume-link stops; the notice, the game goes on
    fs::remove_file(e.dir.join("run/link/state")).unwrap();
    let n = wait_notes(&e, 2);
    assert_eq!(n[1], "note fail 5000 The GA36 disconnected|The game goes on here|");
    assert!(alive(pid));
    wait_power(&mut pw, &mut power, "match off\n");
    // back in: a new lume-link is told again; RetroArch hosts already: no second toggle
    auto_state(&e, 1,"session", 1, 0, None);
    wait_requests(&mut fifo, &mut acc, 4);
    auto_state(&e, 1,"starting", 1, 16777218, Some(("1,2", "10.55.0.202:0")));
    let r = wait_requests(&mut fifo, &mut acc, 6);
    assert_eq!(r[4..], [Request::Ready { invite: 16777218 }, Request::Serving { invite: 16777218, port: 55435, pad: None }]);
    auto_state(&e, 1,"match", 1, 16777218, Some(("1,2", "10.55.0.202:55435")));
    wait_notes(&e, 3);
    assert_eq!(ra.plain().iter().filter(|c| *c == "NETPLAY_HOST_TOGGLE").count(), 1, "a toggle: never twice");
    // the cable back with another console, another address: the old host ends, a new one starts
    auto_state(&e, 1, "starting", 1, 16777219, Some(("1,2", "10.55.8.214:0")));
    let r = wait_requests(&mut fifo, &mut acc, 8);
    assert_eq!(r[6..], [Request::Ready { invite: 16777219 }, Request::Serving { invite: 16777219, port: 55435, pad: None }]);
    assert_eq!(fs::read_to_string(e.dir.join("xdg/lume/link-bind")).unwrap(), "10.55.8.214\n");
    let end = Instant::now() + Duration::from_secs(3);
    while ra.plain().iter().filter(|c| *c == "NETPLAY_HOST_TOGGLE").count() < 3 {
        assert!(Instant::now() < end, "{:?}", ra.plain());
        std::thread::sleep(Duration::from_millis(20));
    }
    auto_state(&e, 1, "match", 1, 16777219, Some(("1,2", "10.55.8.214:55435")));
    wait_notes(&e, 4);
    // the player ends the game: the match ends for the other, the game is no longer busy
    fs::write(e.dir.join("exit"), "").unwrap();
    assert_eq!(wait(&mut run, Duration::from_secs(5)), 0);
    let r = requests(&mut fifo, &mut acc);
    assert_eq!(r[8..], [Request::End { invite: 16777219, reason: Reason::Quit }, Request::Busy { on: false, auto: None }]);
    assert!(!e.dir.join("xdg/lume/link-auto").exists());
    // the second match on, then the game's end clears it in the power service
    drain(&mut pw, &mut power);
    assert!(scenarios(&power).ends_with("match off\nmatch on\nend\n"), "{power}");
}

/// second-card 2.4: the copy of the save before a match is of the card of the game, although card
/// 1 has the same game with its own save.
#[test]
fn the_save_of_a_card_2_game_is_copied_on_card_2_before_a_match() {
    use lume_core::link::Request;
    let e = setup("auto-card2", false);
    let ra = FakeRa::new("PLAYING");
    let _listener = listen(&e.dir.join("input.sock"));
    let fe = link_frontend(&e);
    let mut extra = card2(&e);
    extra.push(("LUME_CATALOG", auto_catalog(&e)));
    for (card, save) in [("storage", "one"), ("storage2", "two")] {
        fs::create_dir_all(e.dir.join(card).join("saves/gba")).unwrap();
        fs::write(e.dir.join(card).join("saves/gba/a.srm"), save).unwrap();
    }
    let two = e.dir.join("storage2").display().to_string();
    e.step(1, 64, &format!("kind=game\nsystem=gba\nrunner=retroarch\ncore=pk\nquit=retroarch-cmd\ntimeout=1\npath=a.gba\ncard=2\n\
                             {RA_ACTIONS}states={two}/states/gba/a\narg={fe}\narg=--lume-set\narg=savefile_directory={two}/saves\n\
                             arg=--lume-set\narg=savestate_directory={two}/states\n\
                             arg=--lume-set\narg=rgui_config_directory={two}/system/retroarch/config\n\
                             arg=--lume-set\narg=input_remapping_directory={two}/system/retroarch/config/remaps\narg=-L\narg=pk.so\narg={two}/roms/gba/a.gba\n"));
    e.step(2, 0, "");
    fake_lume_menu(&e, "ok");
    let extra: Vec<(&str, &str)> = extra.iter().map(|(k, v)| (*k, v.as_str())).collect();
    let mut run = spawn_logged_with(&e, ra.port, &extra);
    read_pid(&e.dir.join("game"), Duration::from_secs(5));
    let mut fifo = auto_fifo(&e);
    let mut acc = String::new();
    auto_state(&e, own(), "session", 1, 0, None);
    wait_requests(&mut fifo, &mut acc, 1);
    auto_state(&e, own(), "starting", 1, 16777217, Some(("1,2", "10.55.0.202:0")));
    let r = wait_requests(&mut fifo, &mut acc, 2);
    assert_eq!(r[1], Request::Ready { invite: 16777217 });
    let copies = fs::read_dir(e.dir.join("storage2/saves/.link-copies/gba/a")).unwrap();
    assert_eq!(copies.count(), 1);
    assert!(!e.dir.join("storage/saves/.link-copies").exists(), "nothing on card 1");
    fs::write(e.dir.join("exit"), "").unwrap();
    assert_eq!(wait(&mut run, Duration::from_secs(5)), 0);
}

/// Waits until the power FIFO got `line` (everything read so far in `acc`).
fn wait_power(r: &mut fs::File, acc: &mut String, line: &str) {
    let end = Instant::now() + Duration::from_secs(5);
    let before = acc.matches(line).count();
    loop {
        drain(r, acc);
        if acc.matches(line).count() > before {
            return;
        }
        assert!(Instant::now() < end, "no {line:?} in {acc:?}");
        std::thread::sleep(Duration::from_millis(20));
    }
}

#[test]
fn the_member_saves_a_state_closes_and_reopens_as_a_member_from_it() {
    use lume_core::link::{Reason, Request};
    let e = setup("auto-member", false);
    let ra = FakeRa::new("PLAYING");
    // RetroArch refuses the join in the running game (5.8): the reopen at once
    ra.answer_connect("ERROR not-netpacket");
    let _listener = listen(&e.dir.join("input.sock"));
    let fe = link_frontend(&e);
    let prefix = auto_game(&e, &fe);
    // the user's own state of slot 1, which the reopen borrows for a moment
    let (st, pic) = (PathBuf::from(format!("{}.state", prefix.display())), PathBuf::from(format!("{}.state.png", prefix.display())));
    fs::write(&st, b"mine").unwrap();
    fs::write(&pic, b"my picture").unwrap();
    fake_lume_menu(&e, "ok");
    let cat = auto_catalog(&e);
    let mut fifo = auto_fifo(&e);
    let mut acc = String::new();
    auto_state(&e, own(),"session", 2, 0, None);
    let mut run = spawn_logged_with(&e, ra.port, &[("LUME_CATALOG", &cat), ("LUME_RA_CFG", &e.dir.join("ra.cfg").display().to_string()), ("LUME_RESTORE_WAIT_MS", "1500")]);
    let first = read_pid(&e.dir.join("game"), Duration::from_secs(5));
    let _ = fs::remove_file(e.dir.join("game"));
    wait_requests(&mut fifo, &mut acc, 1);
    // the center called and this console accepted: the save copied, ready
    auto_state(&e, own(),"starting", 2, 16777217, None);
    let r = wait_requests(&mut fifo, &mut acc, 2);
    assert_eq!(r[1], Request::Ready { invite: 16777217 });
    // the match began: the join in the running game is refused; a state is saved, the notice,
    // the game closes
    auto_state(&e, own(),"match", 2, 16777217, Some(("1,2", "10.55.0.202:55435")));
    ra.wait_for("SAVE_STATE");
    let plain = ra.plain();
    let join = plain.iter().position(|c| c == "NETPLAY_CONNECT 10.55.0.202 55435").expect("the join asked first");
    assert!(join < plain.iter().position(|c| c == "SAVE_STATE").unwrap());
    assert!(stderr(&e).contains("RetroArch refused the join (not-netpacket)"), "{}", stderr(&e));
    assert!(!st.exists(), "the user's state is set aside while the slot holds the reopen's");
    assert_eq!(fs::read(format!("{}.lume-keep", st.display())).unwrap(), b"mine");
    fs::write(&st, b"reopen").unwrap();
    let n = wait_notes(&e, 1);
    assert_eq!(n[0], "note ok 5000 Linking with the R36S|Reopening where you were|");
    ra.wait_for("QUIT");
    // the same game again, at once, a member of the match, from slot 1
    let second = read_pid(&e.dir.join("game"), Duration::from_secs(5));
    assert_ne!(first, second);
    assert!(!alive(first));
    let args: Vec<String> = fs::read_to_string(e.dir.join("args")).unwrap().lines().map(String::from).collect();
    let at = args.iter().position(|a| a == "--connect").expect("a member of the match");
    assert_eq!(&args[at..], ["--connect", "10.55.0.202", "--port", "55435", "-L", "pk.so", "-e", "0", "/storage/roms/gba/a.gba"]);
    assert!(args.contains(&"input_load_state=nul".to_string()), "the rules of a match (D8)");
    assert_eq!(e.ui_runs(), 1, "the launcher never came between the two");
    // the reopened game loaded its state: the slot is the user's again
    let end = Instant::now() + Duration::from_secs(5);
    while fs::read(&st).unwrap_or_default() != b"mine" {
        assert!(Instant::now() < end, "the user's state never came back");
        std::thread::sleep(Duration::from_millis(50));
    }
    assert_eq!(fs::read(&pic).unwrap(), b"my picture");
    assert!(!Path::new(&format!("{}.lume-keep", st.display())).exists());
    // nothing ended the match nor freed the console between the two; the reopened game told
    // the new run and does not reopen again
    std::thread::sleep(Duration::from_millis(1300));
    let r = requests(&mut fifo, &mut acc);
    assert!(r[2..].iter().all(|q| matches!(q, Request::Busy { on: true, .. })), "{r:?}");
    assert_eq!(ra.plain().iter().filter(|c| *c == "SAVE_STATE").count(), 1);
    fs::write(e.dir.join("exit"), "").unwrap();
    assert_eq!(wait(&mut run, Duration::from_secs(5)), 0);
    let r = requests(&mut fifo, &mut acc);
    let tail = &r[r.len() - 2..];
    assert_eq!(tail, [Request::End { invite: 16777217, reason: Reason::Quit }, Request::Busy { on: false, auto: None }]);
    assert!(stderr(&e).contains("link: automatic match 16777217: reopening as member 10.55.0.202:55435 wireless from slot 1"), "{}", stderr(&e));
}

#[test]
fn the_member_joins_in_the_running_game_without_a_reopen() {
    use lume_core::link::{Reason, Request};
    let e = setup("auto-member-join", false);
    let ra = FakeRa::new("PLAYING");
    ra.answer_connect("OK");
    let _listener = listen(&e.dir.join("input.sock"));
    let fe = link_frontend(&e);
    let prefix = auto_game(&e, &fe);
    let st = PathBuf::from(format!("{}.state", prefix.display()));
    fs::write(&st, b"mine").unwrap();
    fake_lume_menu(&e, "ok");
    let cat = auto_catalog(&e);
    let mut fifo = auto_fifo(&e);
    let mut acc = String::new();
    auto_state(&e, own(),"starting", 2, 16777217, None);
    let mut run = spawn_logged_with(&e, ra.port, &[("LUME_CATALOG", &cat), ("LUME_RA_CFG", &e.dir.join("ra.cfg").display().to_string())]);
    let pid = read_pid(&e.dir.join("game"), Duration::from_secs(5));
    wait_requests(&mut fifo, &mut acc, 2);
    // the match began: RetroArch joins the center in the running game
    auto_state(&e, own(),"match", 2, 16777217, Some(("1,2", "10.55.0.202:55435")));
    ra.wait_for("NETPLAY_CONNECT");
    let n = wait_notes(&e, 1);
    assert_eq!(n[0], "note ok 5000 Linked with the R36S|Link cable connected|");
    assert!(ra.plain().contains(&"NETPLAY_CONNECT 10.55.0.202 55435".to_string()));
    // no state saved, no QUIT, the same game, the user's slot untouched, the launcher never came
    std::thread::sleep(Duration::from_millis(1300));
    assert!(alive(pid));
    assert!(!ra.plain().iter().any(|c| c == "SAVE_STATE" || c == "QUIT"), "{:?}", ra.plain());
    assert_eq!(fs::read(&st).unwrap(), b"mine");
    assert_eq!(ra.plain().iter().filter(|c| c.starts_with("NETPLAY_CONNECT")).count(), 1, "one join per match");
    // the player ends the game: the match ends for the other (as for the host), not busy
    fs::write(e.dir.join("exit"), "").unwrap();
    assert_eq!(wait(&mut run, Duration::from_secs(5)), 0);
    let r = requests(&mut fifo, &mut acc);
    assert_eq!(r[r.len() - 2..], [Request::End { invite: 16777217, reason: Reason::Quit }, Request::Busy { on: false, auto: None }]);
    assert!(stderr(&e).contains("link: automatic match 16777217: joined the R36S in the running game"), "{}", stderr(&e));
}

#[test]
fn a_state_that_is_not_saved_leaves_the_member_alone_with_its_slot() {
    use lume_core::link::{Reason, Request};
    let e = setup("auto-member-fail", false);
    let ra = FakeRa::new("PLAYING");
    let _listener = listen(&e.dir.join("input.sock"));
    let fe = link_frontend(&e);
    let prefix = auto_game(&e, &fe);
    let st = PathBuf::from(format!("{}.state", prefix.display()));
    fs::write(&st, b"mine").unwrap();
    fake_lume_menu(&e, "ok");
    let cat = auto_catalog(&e);
    let mut fifo = auto_fifo(&e);
    let mut acc = String::new();
    auto_state(&e, own(),"starting", 2, 16777217, None);
    let mut run = spawn_logged_with(&e, ra.port, &[("LUME_CATALOG", &cat), ("LUME_RA_CFG", &e.dir.join("ra.cfg").display().to_string()), ("LUME_SAVE_WAIT_MS", "600")]);
    let pid = read_pid(&e.dir.join("game"), Duration::from_secs(5));
    wait_requests(&mut fifo, &mut acc, 2);
    // RetroArch never answers the join (no patch 0024): the reopen after 3 s
    auto_state(&e, own(),"match", 2, 16777217, Some(("1,2", "10.55.0.202:55435")));
    ra.wait_for("NETPLAY_CONNECT");
    let asked = Instant::now();
    ra.wait_for("SAVE_STATE");
    assert!(asked.elapsed() >= Duration::from_millis(2500), "the reopen waits for the answer");
    assert!(stderr(&e).contains("RetroArch did not answer the join"), "{}", stderr(&e));
    // the card never gets the state: the slot as it was, the match ended, the game goes on
    let r = wait_requests(&mut fifo, &mut acc, 3);
    assert_eq!(r[2], Request::End { invite: 16777217, reason: Reason::StartFailed });
    assert_eq!(fs::read(&st).unwrap(), b"mine");
    assert!(alive(pid));
    assert!(!ra.plain().contains(&"QUIT".to_string()));
    let n = wait_notes(&e, 2);
    assert_eq!(n[1], "note fail 3000 Could not save|Slot 1 · card error|");
    fs::write(e.dir.join("exit"), "").unwrap();
    assert_eq!(wait(&mut run, Duration::from_secs(5)), 0);
}

// ---- lume-link 8.3: the GB and GBC cable set in the running game ----

/// A catalog with one core, `cb`, whose cable is its own (`core_options`), on port 56401.
fn cable_catalog(e: &Env) -> String {
    let cat = e.dir.join("systems.json");
    fs::write(&cat, r#"{"schema":3,"systems":[],"cores":{"cb":{"package":"c","file":"cb_libretro.so",
        "link":[{"id":"cable","max":2,"how":"core_options","same":["core_version"],"core_options":{
          "center":{"cb_link_mode":"Network Server","cb_link_network_port":"56401"},
          "member":{"cb_link_mode":"Network Client","cb_link_network_port":"56401"}}}]}}}"#).unwrap();
    cat.display().to_string()
}

/// A GB game on `cb` with its states and save, as [`auto_game`].
fn cable_game(e: &Env, fe: &str) -> PathBuf {
    let states = e.dir.join("storage/states/gb");
    fs::create_dir_all(&states).unwrap();
    fs::create_dir_all(e.dir.join("storage/saves/gb")).unwrap();
    fs::write(e.dir.join("storage/saves/gb/a.srm"), b"sram").unwrap();
    let prefix = states.join("a");
    e.step(1, 64, &format!("kind=game\nsystem=gb\nrunner=retroarch\ncore=cb\nquit=retroarch-cmd\ntimeout=1\npath=a.gb\n\
                             {RA_ACTIONS}states={}\narg={fe}\narg=-L\narg=cb.so\narg=/storage/roms/gb/a.gb\n", prefix.display()));
    e.step(2, 0, "");
    prefix
}

const GB: (&str, &str, &str) = ("gb", "cb", "cable");

fn wait_file(p: &Path, want: Option<&str>) {
    let end = Instant::now() + Duration::from_secs(5);
    while fs::read_to_string(p).ok().as_deref() != want {
        assert!(Instant::now() < end, "{}: {:?}, not {want:?}", p.display(), fs::read_to_string(p).ok());
        std::thread::sleep(Duration::from_millis(50));
    }
}

#[test]
fn the_gb_center_serves_the_cores_cable_in_the_running_game() {
    use lume_core::link::{Reason, Request};
    let e = setup("cable-center", false);
    let ra = FakeRa::new("PLAYING");
    let _listener = listen(&e.dir.join("input.sock"));
    let fe = link_frontend(&e);
    cable_game(&e, &fe);
    fake_lume_menu(&e, "ok");
    let cat = cable_catalog(&e);
    let (_pp, mut pw) = power_fifo(&e);
    let mut power = String::new();
    let mut run = spawn_logged_with(&e, ra.port, &[("LUME_CATALOG", &cat), ("LUME_RA_CFG", &e.dir.join("ra.cfg").display().to_string())]);
    let pid = read_pid(&e.dir.join("game"), Duration::from_secs(5));
    let args = fs::read_to_string(e.dir.join("args")).unwrap();
    assert!(!args.contains("netplay"), "the core's own cable: no netplay settings\n{args}");
    // the game enters its link room (the core's link-want): the flag for usb-gadget
    fs::write(e.dir.join("xdg/lume/link-want"), format!("{}\n", std::process::id())).unwrap();
    wait_file(&e.dir.join("xdg/lume/link-auto"), Some(&format!("{pid}\n")));
    // the cable goes in: lume-link is told of the game, with its offer
    let mut fifo = auto_fifo(&e);
    let mut acc = String::new();
    auto_state_of(&e, GB, own(),"session", 1, 0, None);
    let r = wait_requests(&mut fifo, &mut acc, 1);
    match &r[0] {
        Request::Busy { on: true, auto: Some(o) } => assert_eq!((o.system.as_str(), o.core.as_str(), o.modes[0].id.as_str()), GB),
        other => panic!("{other:?}"),
    }
    // the match forms: the core's server on the link address, set in the running game
    auto_state_of(&e, GB, own(),"starting", 1, 16777217, Some(("1,2", "10.55.0.202:0")));
    let r = wait_requests(&mut fifo, &mut acc, 3);
    assert_eq!(r[1..], [Request::Ready { invite: 16777217 }, Request::Serving { invite: 16777217, port: 56401, pad: None }]);
    let cable = e.dir.join("xdg/lume/link-cable");
    assert_eq!(fs::read_to_string(&cable).unwrap(), "server 10.55.0.202 56401\n");
    assert_eq!(fs::read_dir(e.dir.join("storage/saves/.link-copies/gb/a")).unwrap().count(), 1, "the save copied before the match (6.2)");
    auto_state_of(&e, GB, own(),"match", 1, 16777217, Some(("1,2", "10.55.0.202:56401")));
    let n = wait_notes(&e, 1);
    assert_eq!(n[0], "note ok 5000 Linked with the GA36|Link cable connected|");
    wait_power(&mut pw, &mut power, "match on\n");
    // nothing of RetroArch's netplay, and the same game
    assert!(!ra.plain().iter().any(|c| c.starts_with("NETPLAY") || c == "SAVE_STATE" || c == "QUIT"), "{:?}", ra.plain());
    // the cable goes: the notice, the core's cable taken away, the game goes on
    fs::remove_file(e.dir.join("run/link/state")).unwrap();
    let n = wait_notes(&e, 2);
    assert_eq!(n[1], "note fail 5000 The GA36 disconnected|The game goes on here|");
    assert!(!cable.exists());
    assert!(alive(pid));
    wait_power(&mut pw, &mut power, "match off\n");
    // back in, a second match; the player ends the game: the match ends, the cable goes
    auto_state_of(&e, GB, 1,"session", 1, 0, None);
    wait_requests(&mut fifo, &mut acc, 4);
    auto_state_of(&e, GB, 1,"starting", 1, 16777218, Some(("1,2", "10.55.0.202:0")));
    wait_requests(&mut fifo, &mut acc, 6);
    auto_state_of(&e, GB, 1,"match", 1, 16777218, Some(("1,2", "10.55.0.202:56401")));
    wait_notes(&e, 3);
    assert!(cable.exists());
    fs::write(e.dir.join("exit"), "").unwrap();
    assert_eq!(wait(&mut run, Duration::from_secs(5)), 0);
    let r = requests(&mut fifo, &mut acc);
    assert_eq!(r[6..], [Request::End { invite: 16777218, reason: Reason::Quit }, Request::Busy { on: false, auto: None }]);
    assert!(!cable.exists() && !e.dir.join("xdg/lume/link-auto").exists());
    assert!(stderr(&e).contains("link: automatic match 16777217: the core's cable serves on 10.55.0.202:56401 in the running game"), "{}", stderr(&e));
}

#[test]
fn the_gb_member_joins_the_cores_cable_without_a_reopen() {
    use lume_core::link::{Reason, Request};
    let e = setup("cable-member", false);
    let ra = FakeRa::new("PLAYING");
    let _listener = listen(&e.dir.join("input.sock"));
    let fe = link_frontend(&e);
    let prefix = cable_game(&e, &fe);
    let st = PathBuf::from(format!("{}.state", prefix.display()));
    fs::write(&st, b"mine").unwrap();
    fake_lume_menu(&e, "ok");
    let cat = cable_catalog(&e);
    // a cable file a match before this game left: it does not count
    fs::create_dir_all(e.dir.join("xdg/lume")).unwrap();
    let cable = e.dir.join("xdg/lume/link-cable");
    fs::write(&cable, "client 10.55.0.9 56401\n").unwrap();
    let mut fifo = auto_fifo(&e);
    let mut acc = String::new();
    auto_state_of(&e, GB, own(),"starting", 2, 16777217, None);
    let mut run = spawn_logged_with(&e, ra.port, &[("LUME_CATALOG", &cat), ("LUME_RA_CFG", &e.dir.join("ra.cfg").display().to_string())]);
    let pid = read_pid(&e.dir.join("game"), Duration::from_secs(5));
    let r = wait_requests(&mut fifo, &mut acc, 2);
    assert_eq!(r[1], Request::Ready { invite: 16777217 }, "the member only says ready");
    assert!(!cable.exists(), "no cable before the match begins");
    // the match began: the core's client of the center's server, in the running game
    auto_state_of(&e, GB, own(),"match", 2, 16777217, Some(("1,2", "10.55.0.202:56401")));
    let n = wait_notes(&e, 1);
    assert_eq!(n[0], "note ok 5000 Linked with the R36S|Link cable connected|");
    assert_eq!(fs::read_to_string(&cable).unwrap(), "client 10.55.0.202 56401\n");
    // no join of RetroArch, no state, no QUIT, the same game, the user's slot untouched
    std::thread::sleep(Duration::from_millis(1300));
    assert!(alive(pid));
    assert!(!ra.plain().iter().any(|c| c.starts_with("NETPLAY") || c == "SAVE_STATE" || c == "QUIT"), "{:?}", ra.plain());
    assert_eq!(fs::read(&st).unwrap(), b"mine");
    assert_eq!(e.ui_runs(), 1);
    // the center ends the game: the notice, the cable goes, the game goes on
    auto_state_of(&e, GB, own(),"session", 2, 0, None);
    let dir = e.dir.join("run/link");
    let text = fs::read_to_string(dir.join("state")).unwrap().replacen("\"phase\":\"session\"", "\"phase\":\"session\",\"reason\":\"quit\"", 1);
    fs::write(dir.join("state"), text).unwrap();
    let n = wait_notes(&e, 2);
    assert_eq!(n[1], "note fail 5000 The R36S left the game|The game goes on here|");
    wait_file(&cable, None);
    assert!(alive(pid));
    fs::write(e.dir.join("exit"), "").unwrap();
    assert_eq!(wait(&mut run, Duration::from_secs(5)), 0);
    let r = requests(&mut fifo, &mut acc);
    assert_eq!(r.last(), Some(&Request::Busy { on: false, auto: None }));
    assert!(!r.iter().any(|q| matches!(q, Request::End { reason: Reason::Quit, .. })), "the match had ended already: {r:?}");
    assert!(stderr(&e).contains("link: automatic match 16777217: the core's cable joins 10.55.0.202:56401 in the running game"), "{}", stderr(&e));
}

#[test]
fn a_link_the_image_cannot_play_opens_the_game_alone() {
    let e = setup("link-bad", false);
    let ra = FakeRa::new("PLAYING");
    let _listener = listen(&e.dir.join("input.sock"));
    let fe = link_frontend(&e);
    // the GB core has no `pads` mode
    e.step(1, 64, &link_launch("gb", "gambatte_lume", "member 10.55.8.214:55435 pads", &fe));
    e.step(2, 0, "");
    let (cat, cfg) = (repo_catalog(), e.dir.join("ra.cfg").display().to_string());
    let mut run = spawn_logged_with(&e, ra.port, &[("LUME_CATALOG", &cat), ("LUME_RA_CFG", &cfg)]);
    read_pid(&e.dir.join("game"), Duration::from_secs(5));
    let args = fs::read_to_string(e.dir.join("args")).unwrap();
    assert!(args.starts_with("-L\n"), "{args}");
    fs::write(e.dir.join("exit"), "").unwrap();
    assert_eq!(wait(&mut run, Duration::from_secs(5)), 0);
    assert!(stderr(&e).contains("has no link mode pads for gb: the game opens alone"), "{}", stderr(&e));
}

// ---- lume-link 5.3, 5.4: calling another console from the Lume menu of a running game ----

/// The play of a call state: invite, from, and the start's players and server.
type CallPlay<'a> = Option<(u32, u8, Option<(&'a str, &'a str)>)>;

/// lume-link's state for a call of this console (member `me`, the other a R36S or a GA36):
/// `play` as (invite, from, start players and server), `reason` of the last end.
fn call_state(e: &Env, phase: &str, me: u8, play: CallPlay, reason: Option<&str>) {
    let dir = e.dir.join("run/link");
    fs::create_dir_all(&dir).unwrap();
    let play = play.map_or(String::new(), |(invite, from, start)| {
        let start = start.map_or(String::new(), |(players, server)| format!(",\"start\":{{\"mode\":\"wireless\",\"players\":[{players}],\"server\":\"{server}\"}}"));
        format!(",\"play\":{{\"invite\":{invite},\"from\":{from},\"system\":\"gba\",\"core\":\"pk\",\"core_version\":\"unknown\",\
                 \"modes\":[{{\"id\":\"wireless\",\"max\":2}}],\"game\":\"ABCD\",\"title\":\"T\"{start}}}")
    });
    let reason = reason.map_or(String::new(), |r| format!(",\"reason\":\"{r}\""));
    let text = format!(
        "{{\"v\":1,\"phase\":\"{phase}\",\"pid\":1,\"me\":{me},\"session\":\"s1\",\"members\":[\
         {{\"n\":1,\"name\":\"Lume R36S\",\"model\":\"r36s\",\"build\":\"1\"}},{{\"n\":2,\"name\":\"Lume GA36\",\"model\":\"ga36\",\"build\":\"1\"}}]{play}{reason}}}\n"
    );
    assert!(lume_core::link::LinkState::parse(&text).is_some(), "{text}");
    fs::write(dir.join("state.tmp"), text).unwrap();
    fs::rename(dir.join("state.tmp"), dir.join("state")).unwrap();
}

/// The last menu line lume-menu got, once it satisfies `want` (5 s at most).
fn wait_menu(e: &Env, want: impl Fn(&str) -> bool) -> String {
    let end = Instant::now() + Duration::from_secs(5);
    loop {
        let last = menu_lines(e).last().cloned().unwrap_or_default();
        if want(&last) {
            return last;
        }
        assert!(Instant::now() < end, "menu line: {last}");
        std::thread::sleep(Duration::from_millis(20));
    }
}

/// A MSX game `rom` of the bluemsx core that runs until `exit` exists, its catalog and the table of
/// the image, which gives the key Z to the button X of the bytes "abc".
fn keys_game(e: &Env, rom: &str) -> Vec<(&'static str, String)> {
    let d = e.dir.display().to_string();
    let game = format!("echo $$ > \"{d}/game\"; while [ ! -f \"{d}/exit\" ]; do sleep 0.05; done");
    e.step(1, 64, &format!("kind=game\nsystem=msx\nrunner=retroarch\ncore=bluemsx_lto_lume\nquit=sigterm\ntimeout=1\npath={rom}\n\
                             {RA_ACTIONS}arg=/bin/sh\narg=-c\narg={game}\narg={d}/{rom}\n"));
    e.step(2, 0, "");
    fs::write(e.dir.join("systems.json"), r#"{"schema":3,"cores":{},"systems":[{"id":"msx","name":"MSX","abbr":"MSX","extensions":["rom","zip","7z"],
        "core":"bluemsx_lto_lume","key_map":"msx"}]}"#).unwrap();
    fs::create_dir_all(e.dir.join("share")).unwrap();
    fs::write(e.dir.join("share/bluemsx-keys.txt"), "[sha1:a9993e364706816aba3e25717850c26c9cd0d89d]\nx = z\n").unwrap();
    vec![("LUME_CATALOG", format!("{d}/systems.json")), ("LUME_SHARE", format!("{d}/share")), ("LUME_RA_CFG", format!("{d}/ra.cfg"))]
}

#[test]
fn a_key_is_changed_from_the_menu_and_saved_for_the_game_in_its_zip() {
    let e = setup("keys", false);
    let ra = FakeRa::new("PLAYING");
    let listener = listen(&e.dir.join("input.sock"));
    let env = keys_game(&e, "Any Name.zip");
    fs::write(e.dir.join("Any Name.zip"), lume_core::zipnames::one("game.rom", b"abc", true)).unwrap();
    fake_lume_menu(&e, "ok");
    let env: Vec<(&str, &str)> = env.iter().map(|(k, v)| (*k, v.as_str())).collect();
    let mut run = spawn_logged_with(&e, ra.port, &env);
    let pid = read_pid(&e.dir.join("game"), Duration::from_secs(5));
    let d = Daemon::accept(&listener);
    d.send("fn_tap");
    assert_eq!(wait_menu(&e, |l| l.starts_with("menu ")), "menu Any Name|End game|Reset|Controls|0");
    for n in ["down", "down", "a"] {
        d.send(&format!("nav {n}"));
    }
    let list = wait_menu(&e, |l| l.starts_with("keys list "));
    assert!(list.contains("|X\tZ\t|") && list.contains("|Y\tN\t|"), "the table of the image, by the bytes in the zip: {list}");
    let user = e.dir.join("storage/system/lume/keys/352441c2-3.keys");
    assert!(!user.exists());
    // Y gets the key at the right of N, with the game stopped under the menu
    for n in ["down", "down", "down", "a", "right", "a"] {
        d.send(&format!("nav {n}"));
    }
    wait_menu(&e, |l| l.contains("|Y\tM\tc|"));
    assert_eq!(fs::read_to_string(&user).unwrap(), "y = m\n");
    assert!(stops(pid));
    // X takes the change away; the card refuses the next one: told, and nothing changes
    d.send("nav x");
    wait_menu(&e, |l| l.contains("|Y\tN\t|"));
    assert!(!user.exists());
    fs::create_dir_all(user.join("in the way")).unwrap();
    for n in ["a", "right", "a"] {
        d.send(&format!("nav {n}"));
    }
    wait_menu(&e, |l| l.starts_with("menu Could not save\t\t"));
    d.send("nav a");
    wait_menu(&e, |l| l.contains("|Y\tN\t|"));
    // back one level at a time, to the game
    d.send("nav b");
    assert_eq!(wait_menu(&e, |l| l.starts_with("menu Any")), "menu Any Name|End game|Reset|Controls|2");
    d.send("nav b");
    wait_menu(&e, |l| l == "menu -");
    std::thread::sleep(Duration::from_millis(100));
    assert_ne!(proc_state(pid), 'T', "the game goes on");
    fs::write(e.dir.join("exit"), "").unwrap();
    assert_eq!(wait(&mut run, Duration::from_secs(5)), 0);
}

#[test]
fn a_game_whose_choice_would_be_lost_has_no_controls_line() {
    // the core gives a .7z the code of the game inside it, which is not known here
    let e = setup("keys-7z", false);
    let ra = FakeRa::new("PLAYING");
    let listener = listen(&e.dir.join("input.sock"));
    let env = keys_game(&e, "a.7z");
    fs::write(e.dir.join("a.7z"), b"abc").unwrap();
    fake_lume_menu(&e, "ok");
    let env: Vec<(&str, &str)> = env.iter().map(|(k, v)| (*k, v.as_str())).collect();
    let mut run = spawn_logged_with(&e, ra.port, &env);
    read_pid(&e.dir.join("game"), Duration::from_secs(5));
    let d = Daemon::accept(&listener);
    d.send("fn_tap");
    assert_eq!(wait_menu(&e, |l| l.starts_with("menu ")), "menu a|End game|Reset|0");
    d.send("nav b");
    fs::write(e.dir.join("exit"), "").unwrap();
    assert_eq!(wait(&mut run, Duration::from_secs(5)), 0);
}

/// The button profile (controller-profiles 3.2): the keys of `pad` and `profile` as the launcher writes
/// them, and the map alone.
fn pad_keys(system: &str, core: &str, pad: &str, profile: &str) -> (String, String) {
    let cat = lume_core::catalog::Catalog::load(std::path::Path::new(&repo_catalog())).unwrap();
    let k = cat.system(system).unwrap().pad_keys(&lume_core::catalog::Emulator::libretro(core), pad, profile).unwrap();
    (k.sets().iter().map(|s| format!("arg=--lume-set\narg={s}\n")).collect(), k.map)
}

const MD_CORE: &str = "genesis_plus_gx_lume";

#[test]
fn a_button_profile_chosen_in_the_menu_acts_and_is_saved_only_when_retroarch_takes_it() {
    let e = setup("pads", false);
    let ra = FakeRa::new("PLAYING");
    let listener = listen(&e.dir.join("input.sock"));
    let map = |profile: &str| pad_keys("megadrive", MD_CORE, "6btn", profile).1;
    let d_ = e.dir.display().to_string();
    let game = format!("echo $$ > \"{d_}/game\"; while [ ! -f \"{d_}/exit\" ]; do sleep 0.05; done");
    e.step(1, 64, &format!("kind=game\nsystem=megadrive\nrunner=retroarch\ncore={MD_CORE}\nquit=retroarch-cmd\ntimeout=1\npath=Secret Name.md\n\
                            {RA_ACTIONS}arg=/bin/sh\narg=-c\narg={game}\n{}arg={d_}/Secret Name.md\n", pad_keys("megadrive", MD_CORE, "6btn", "fight").0));
    e.step(2, 0, "");
    // the system has the same choice: the game has no exception
    let card = e.dir.join("storage/system/lume");
    fs::create_dir_all(card.join("systems")).unwrap();
    fs::write(card.join("systems/megadrive.toml"), "pad = \"6btn\"\nprofile = \"fight\"\n").unwrap();
    let saved = card.join("games/megadrive.toml");
    fake_lume_menu(&e, "ok");
    let mut run = spawn_logged_with(&e, ra.port, &[("LUME_CATALOG", &repo_catalog())]);
    let pid = read_pid(&e.dir.join("game"), Duration::from_secs(5));
    let d = Daemon::accept(&listener);
    ra.answer_pad_map(Some("OK"));
    d.send("fn_tap");
    assert_eq!(wait_menu(&e, |l| l.starts_with("menu ")), "menu Secret Name|End game|Reset|Look for another console|Buttons\tFighting|0");
    for n in ["down", "down", "down", "a"] {
        d.send(&format!("nav {n}"));
    }
    assert!(wait_menu(&e, |l| l.starts_with("pads ")).contains("|Profile\tFighting|X\tY\tA\tB\tZ\tC\t"));
    d.send("nav right");
    wait_menu(&e, |l| l.starts_with("pads ") && !l.contains("\tFighting|"));
    d.send("nav a");
    let taken = wait_menu(&e, |l| l.starts_with("menu Secret") && !l.contains("Buttons\tFighting|"));
    // RetroArch is stopped under the menu: nothing yet
    assert!(stops(pid) && ra.pad_maps().is_empty() && !saved.exists());
    d.send("nav b");
    assert!(until(|| saved.exists()), "{}", stderr(&e));
    assert_ne!(proc_state(pid), 'T');
    assert_eq!(ra.pad_maps(), [map("fight_block")]);
    let plain = ra.cmds();
    let at = |c: &str| plain.iter().rposition(|x| x.starts_with(c)).unwrap();
    assert!(at("PAUSE_TOGGLE") < at("LUME_PAD_MAP"), "the game runs first: {plain:?}");
    let text = fs::read_to_string(&saved).unwrap();
    assert_eq!(text, "[\"Secret Name.md\"]\npad = \"6btn\"\nprofile = \"fight_block\"\n");
    assert!(notes(&e).is_empty(), "the buttons say it: {:?}", notes(&e));
    // refused, then silent: the line and the card as they were, and the player is told
    for (i, answer) in [Some("ERROR map"), None].into_iter().enumerate() {
        ra.answer_pad_map(answer);
        d.send("fn_tap");
        for n in ["a", "right", "a", "b"] {
            d.send(&format!("nav {n}"));
        }
        assert_eq!(wait_notes(&e, i + 1)[i], "note fail 3000 The buttons did not change|The emulator refused them|");
        assert_eq!(fs::read_to_string(&saved).unwrap(), text);
    }
    // the silent one may still come late: the old map goes after it
    let maps = ra.pad_maps();
    assert_eq!(maps[1..], [map("fight_right"), map("fight_right"), map("fight_block")]);
    // back to the system's choice: the game's goes away
    ra.answer_pad_map(Some("OK"));
    d.send("fn_tap");
    assert_eq!(wait_menu(&e, |l| l.starts_with("menu Secret")), taken, "what RetroArch has");
    for n in ["a", "left", "a", "b"] {
        d.send(&format!("nav {n}"));
    }
    assert!(until(|| !saved.exists()), "{}", stderr(&e));
    assert_eq!(ra.pad_maps().last().unwrap(), &map("fight"));
    fs::write(e.dir.join("exit"), "").unwrap();
    assert_eq!(wait(&mut run, Duration::from_secs(5)), 0);
}

/// A match on the host's 6 buttons, and this console's own choice of the game in `own`: what the menu
/// shows, the map it sends, and the card after the menu closes.
fn profile_in_a_match(name: &str, own: Option<&str>) -> (Option<String>, Vec<String>) {
    let e = setup(name, false);
    let ra = FakeRa::new("PLAYING");
    let listener = listen(&e.dir.join("input.sock"));
    let fe = link_frontend(&e);
    e.step(1, 64, &link_launch("megadrive", MD_CORE, "member 10.55.8.214:55435 pads", &fe));
    e.step(2, 0, "");
    let _fifo = link_state(&e, "match");
    let state = e.dir.join("run/link/state");
    let text = fs::read_to_string(&state).unwrap();
    fs::write(&state, format!("{},\"pad\":\"6btn\"}}\n", text.trim_end().strip_suffix('}').unwrap())).unwrap();
    let card = e.dir.join("storage/system/lume");
    fs::create_dir_all(card.join("systems")).unwrap();
    fs::create_dir_all(card.join("games")).unwrap();
    fs::write(card.join("systems/megadrive.toml"), "pad = \"6btn\"\nprofile = \"fight\"\n").unwrap();
    let saved = card.join("games/megadrive.toml");
    if let Some(own) = own {
        fs::write(&saved, format!("[\"Secret Name.x\"]\n{own}")).unwrap();
    }
    fake_lume_menu(&e, "ok");
    let cfg = e.dir.join("ra.cfg").display().to_string();
    let mut run = spawn_logged_with(&e, ra.port, &[("LUME_CATALOG", &repo_catalog()), ("LUME_RA_CFG", &cfg)]);
    let pid = read_pid(&e.dir.join("game"), Duration::from_secs(5));
    let d = Daemon::accept(&listener);
    ra.answer_pad_map(Some("OK"));
    d.send("fn_tap");
    assert_eq!(wait_menu(&e, |l| l.starts_with("menu-live ")), "menu-live Secret Name|End game|Buttons\tFighting|0", "the pad of the match");
    d.send("nav down");
    d.send("nav a");
    assert!(wait_menu(&e, |l| l.starts_with("pads ")).contains("Fighting"));
    d.send("nav right");
    d.send("nav a");
    assert_ne!(proc_state(pid), 'T', "a match never stops");
    d.send("nav b");
    assert!(until(|| stderr(&e).contains("buttons: profile fight_block")), "{}", stderr(&e));
    assert_eq!(ra.pad_maps(), [pad_keys("megadrive", MD_CORE, "6btn", "fight_block").1]);
    if own.is_some() {
        wait_notes(&e, 1);
    }
    let after = (fs::read_to_string(&saved).ok(), notes(&e));
    fs::write(e.dir.join("exit"), "").unwrap();
    assert_eq!(wait(&mut run, Duration::from_secs(5)), 0);
    after
}

#[test]
fn in_a_match_the_profile_changes_on_the_line_and_the_pad_stays() {
    let (saved, notes) = profile_in_a_match("pads-match", None);
    let saved = saved.unwrap();
    assert!(saved.ends_with("pad = \"6btn\"\nprofile = \"fight_block\"\n"), "{saved}");
    assert!(notes.is_empty(), "{notes:?}");
}

#[test]
fn a_match_on_another_pad_than_the_games_saves_nothing() {
    let own = "pad = \"3btn\"\nprofile = \"action\"\n";
    let (saved, notes) = profile_in_a_match("pads-match-other", Some(own));
    assert!(saved.unwrap().ends_with(own));
    assert!(notes[0].ends_with("|In this match only|"), "{notes:?}");
}

#[test]
fn the_saturn_of_the_r36s_keeps_the_profile_for_the_next_opening() {
    let e = setup("pads-saturn", false);
    let ra = FakeRa::new("PLAYING");
    let listener = listen(&e.dir.join("input.sock"));
    let d_ = e.dir.display().to_string();
    let game = format!("echo $$ > \"{d_}/game\"; while [ ! -f \"{d_}/exit\" ]; do sleep 0.05; done");
    e.step(1, 64, &format!("kind=game\nsystem=saturn\nrunner=saturn\nquit=sigterm\ntimeout=1\npath=Secret Name.chd\narg=/bin/sh\narg=-c\narg={game}\n"));
    e.step(2, 0, "");
    fake_lume_menu(&e, "ok");
    let mut run = spawn_logged_with(&e, ra.port, &[("LUME_CATALOG", &repo_catalog()), ("LUME_ARCH", "aarch64")]);
    read_pid(&e.dir.join("game"), Duration::from_secs(5));
    let d = Daemon::accept(&listener);
    let saved = e.dir.join("storage/system/lume/games/saturn.toml");
    d.send("fn_tap");
    assert!(wait_menu(&e, |l| l.starts_with("menu ")).starts_with("menu Secret Name|End game|Buttons\t"));
    d.send("nav down");
    d.send("nav a");
    assert!(wait_menu(&e, |l| l.starts_with("pads ")).ends_with("|The new profile is used the next time the game opens."));
    d.send("nav right");
    d.send("nav a");
    d.send("nav b");
    assert!(wait_notes(&e, 1)[0].ends_with("|Used when the game opens again|"), "{:?}", notes(&e));
    let text = fs::read_to_string(&saved).unwrap();
    assert!(text.contains("pad = \"digital\"\nprofile = "), "{text}");
    assert!(ra.cmds().is_empty(), "no RetroArch here: {:?}", ra.cmds());
    // the card refuses the next one: told, and the line goes back
    let line = menu_lines(&e).into_iter().rfind(|l| l.starts_with("menu Secret")).unwrap();
    fs::remove_file(&saved).unwrap();
    fs::create_dir_all(saved.join("in the way")).unwrap();
    d.send("fn_tap");
    for n in ["a", "right", "a", "b"] {
        d.send(&format!("nav {n}"));
    }
    assert_eq!(wait_notes(&e, 2)[1], "note fail 3000 Could not save|card error|");
    d.send("fn_tap");
    assert_eq!(wait_menu(&e, |l| l.starts_with("menu Secret")), line);
    d.send("nav b");
    fs::write(e.dir.join("exit"), "").unwrap();
    assert_eq!(wait(&mut run, Duration::from_secs(5)), 0);
}

#[test]
fn a_gba_game_calls_the_other_console_and_hosts_in_place() {
    use lume_core::link::{Reason, Request};
    let e = setup("call-in-place", false);
    let ra = FakeRa::new("PLAYING");
    let listener = listen(&e.dir.join("input.sock"));
    let fe = link_frontend(&e);
    auto_game(&e, &fe);
    fake_lume_menu(&e, "ok");
    let cat = auto_catalog(&e);
    // the GA36 (member 2) in a session with the R36S, which is in its launcher
    let mut fifo = auto_fifo(&e);
    let mut acc = String::new();
    call_state(&e, "session", 2, None, Some("busy"));
    let mut run = spawn_logged_with(&e, ra.port, &[("LUME_CATALOG", &cat), ("LUME_RA_CFG", &e.dir.join("ra.cfg").display().to_string())]);
    let pid = read_pid(&e.dir.join("game"), Duration::from_secs(5));
    let d = Daemon::accept(&listener);
    wait_requests(&mut fifo, &mut acc, 1);
    d.send("fn_tap");
    let open = wait_menu(&e, |l| l.starts_with("menu "));
    assert!(open.starts_with("menu a|End game|Reset|Call another console\tR36S|Save state|Load state|◀ Slot 1 ▶"), "{open}");
    d.send("nav down");
    d.send("nav down");
    d.send("nav a");
    // the save copied, then the invitation with the netpacket modes and the port of the game
    let r = wait_requests(&mut fifo, &mut acc, 2);
    match &r[1] {
        Request::Invite { offer, port: Some(55435) } => assert_eq!((offer.system.as_str(), offer.core.as_str(), offer.modes[0].id.as_str()), ("gba", "pk", "wireless")),
        other => panic!("{other:?}"),
    }
    assert_eq!(fs::read_dir(e.dir.join("storage/saves/.link-copies/gba/a")).unwrap().count(), 1, "the save copied before the call (6.2)");
    let waiting = wait_menu(&e, |l| l.contains("Invitation sent"));
    assert_eq!(waiting, "menu Invitation sent\t\tWaiting for the R36S to accept. The game goes on from where it stopped.|Cancel|0");
    // the old session's reason is not this call's end
    std::thread::sleep(Duration::from_millis(1200));
    assert!(menu_lines(&e).last().unwrap().contains("Invitation sent"));
    // lume-link shows it, then the R36S accepts: the menu closes, RetroArch hosts in the game,
    // on this console's address of the cable (D11; the session says it only at the match)
    fs::create_dir_all(e.dir.join("run/usb")).unwrap();
    fs::write(e.dir.join("run/usb/state"), format!("version 1\naddress 10.55.8.213\npid {}\n", std::process::id())).unwrap();
    call_state(&e, "invite", 2, Some((33554433, 2, None)), None);
    call_state(&e, "starting", 2, Some((33554433, 2, None)), None);
    ra.wait_for("NETPLAY_HOST_TOGGLE");
    assert_eq!(fs::read_to_string(e.dir.join("xdg/lume/link-bind")).unwrap(), "10.55.8.213\n");
    assert_eq!(menu_lines(&e).iter().filter(|l| *l == "menu -").count(), 1, "the menu closed: {:?}", menu_lines(&e));
    assert!(alive(pid) && proc_state(pid) != 'T', "the game runs");
    call_state(&e, "match", 2, Some((33554433, 2, Some(("2,1", "10.55.8.213:55435")))), None);
    let n = wait_notes(&e, 1);
    // the same words for every way of linking (user, 2026-12-21)
    assert_eq!(n[0], "note ok 5000 Linked with the R36S|Playing with another console|");
    // a match now (D8): the menu opens without the pause, without Reset and Load state
    d.send("load_state");
    let n = wait_notes(&e, 2);
    assert_eq!(n[1], "note fail 3000 Not in a match|Load state|");
    // the player ends the game: the match ends for the other
    fs::write(e.dir.join("exit"), "").unwrap();
    assert_eq!(wait(&mut run, Duration::from_secs(5)), 0);
    let r = requests(&mut fifo, &mut acc);
    assert!(r.contains(&Request::End { invite: 33554433, reason: Reason::Quit }), "{r:?}");
    assert_eq!(ra.plain().iter().filter(|c| *c == "NETPLAY_HOST_TOGGLE").count(), 1);
}

#[test]
fn a_refused_call_shows_call_again_over_ok_and_cancel_goes_back_to_the_list() {
    use lume_core::link::Request;
    let e = setup("call-refused", false);
    let ra = FakeRa::new("PLAYING");
    let listener = listen(&e.dir.join("input.sock"));
    let fe = link_frontend(&e);
    auto_game(&e, &fe);
    fake_lume_menu(&e, "ok");
    let cat = auto_catalog(&e);
    let mut fifo = auto_fifo(&e);
    let mut acc = String::new();
    // pt: the texts of the prototype's ?tela=link-call-refused
    fs::create_dir_all(e.dir.join("storage/system/lume")).unwrap();
    fs::write(e.dir.join("storage/system/lume/settings.toml"), "language = \"pt\"\n").unwrap();
    call_state(&e, "session", 1, None, None);
    let mut run = spawn_logged_with(&e, ra.port, &[("LUME_CATALOG", &cat), ("LUME_RA_CFG", &e.dir.join("ra.cfg").display().to_string())]);
    read_pid(&e.dir.join("game"), Duration::from_secs(5));
    let d = Daemon::accept(&listener);
    wait_requests(&mut fifo, &mut acc, 1);
    d.send("fn_tap");
    wait_menu(&e, |l| l.starts_with("menu "));
    for n in ["nav down", "nav down", "nav a"] {
        d.send(n);
    }
    wait_requests(&mut fifo, &mut acc, 2);
    call_state(&e, "invite", 1, Some((16777217, 1, None)), None);
    wait_menu(&e, |l| l.contains("Convite enviado"));
    call_state(&e, "session", 1, None, Some("refused"));
    let refused = wait_menu(&e, |l| l.contains("não aceitou"));
    assert_eq!(refused, "menu O GA36 não aceitou\t\tO convite foi recusado ou ninguém respondeu.|Chamar de novo|OK|1");
    // OK: read, the game goes on where it was (user, 2026-12-24); the menu opens again on the
    // call line
    d.send("nav a");
    assert_eq!(menu_lines(&e).last().unwrap(), "menu -");
    d.send("fn_tap");
    let list = wait_menu(&e, |l| l.contains("Chamar outro console"));
    assert!(list.ends_with("|2"), "{list}");
    // a new call, then Cancel: the invitation is cancelled
    d.send("nav a");
    wait_requests(&mut fifo, &mut acc, 3);
    call_state(&e, "invite", 1, Some((16777218, 1, None)), None);
    std::thread::sleep(Duration::from_millis(1200));
    d.send("nav b");
    let r = wait_requests(&mut fifo, &mut acc, 4);
    assert_eq!(r[3], Request::Cancel { invite: 16777218 });
    wait_menu(&e, |l| l.contains("Chamar outro console") && l.ends_with("|2"));
    d.send("nav b");
    fs::write(e.dir.join("exit"), "").unwrap();
    assert_eq!(wait(&mut run, Duration::from_secs(5)), 0);
}

#[test]
fn a_match_that_begins_between_two_looks_still_hosts_and_keeps_the_cable() {
    // the user's test of 2026-12-24: accept and match in the same second; the waiting sheet
    // stayed, RetroArch did not host and the probe flag went, taking the link with it
    use lume_core::link::{Reason, Request};
    let e = setup("call-fast", false);
    let ra = FakeRa::new("PLAYING");
    let listener = listen(&e.dir.join("input.sock"));
    let fe = link_frontend(&e);
    auto_game(&e, &fe);
    fake_lume_menu(&e, "ok");
    let cat = auto_catalog(&e);
    let mut fifo = auto_fifo(&e);
    let mut acc = String::new();
    let flag = e.dir.join("xdg/lume/link-auto");
    let want = e.dir.join("xdg/lume/link-want");
    call_state(&e, "session", 1, None, None);
    let mut run = spawn_logged_with(&e, ra.port, &[("LUME_CATALOG", &cat), ("LUME_RA_CFG", &e.dir.join("ra.cfg").display().to_string()), ("LUME_LINK_WANT_GRACE_MS", "300")]);
    let pid = read_pid(&e.dir.join("game"), Duration::from_secs(5));
    let d = Daemon::accept(&listener);
    wait_requests(&mut fifo, &mut acc, 1);
    fs::write(&want, format!("{pid}\n")).unwrap();
    wait_file(&flag, Some(&format!("{pid}\n")));
    d.send("fn_tap");
    wait_menu(&e, |l| l.starts_with("menu "));
    for n in ["nav down", "nav down", "nav a"] {
        d.send(n);
    }
    wait_requests(&mut fifo, &mut acc, 2);
    // the game leaves its link menu while the call waits: the flag stays
    fs::remove_file(&want).unwrap();
    call_state(&e, "invite", 1, Some((16777217, 1, None)), None);
    std::thread::sleep(Duration::from_millis(2200));
    assert!(flag.exists(), "the link lives while the call waits");
    call_state(&e, "match", 1, Some((16777217, 1, Some(("1,2", "10.55.8.214:55435")))), None);
    ra.wait_for("NETPLAY_HOST_TOGGLE");
    assert_eq!(wait_notes(&e, 1)[0], "note ok 5000 Linked with the GA36|Playing with another console|");
    assert_eq!(menu_lines(&e).iter().rfind(|l| l.starts_with("menu ")).unwrap(), "menu -", "the waiting sheet went");
    std::thread::sleep(Duration::from_millis(2200));
    assert!(flag.exists(), "and during the match");
    assert_ne!(proc_state(pid), 'T');
    // the other leaves: a game alone again, which may call again
    call_state(&e, "session", 1, None, Some("quit"));
    wait_notes(&e, 2);
    std::thread::sleep(Duration::from_millis(1200));
    d.send("fn_tap");
    let list = wait_menu(&e, |l| l.starts_with("menu a|"));
    assert!(list.contains("Call another console\tGA36") && list.contains("Load state"), "{list}");
    d.send("nav b");
    fs::write(e.dir.join("exit"), "").unwrap();
    assert_eq!(wait(&mut run, Duration::from_secs(5)), 0);
    let r = requests(&mut fifo, &mut acc);
    assert!(!r.iter().any(|q| matches!(q, Request::End { reason: Reason::Quit, .. })), "the match was over already: {r:?}");
    assert_eq!(ra.plain().iter().filter(|c| *c == "NETPLAY_HOST_TOGGLE").count(), 1);
}

#[test]
fn an_invitation_comes_over_a_game_of_any_runner_and_a_refusal_changes_nothing() {
    use lume_core::link::Request;
    let e = setup("invited-refuse", false);
    let ra = FakeRa::new("PLAYING");
    let listener = listen(&e.dir.join("input.sock"));
    // a port: no RetroArch, no link mode, no action of its own
    waiting_game(&e, "sigterm", "");
    fake_lume_menu(&e, "ok");
    let mut fifo = auto_fifo(&e);
    let mut acc = String::new();
    call_state(&e, "session", 2, None, None);
    let mut run = spawn_logged(&e, ra.port);
    let pid = read_pid(&e.dir.join("game"), Duration::from_secs(5));
    let d = Daemon::accept(&listener);
    wait_requests(&mut fifo, &mut acc, 1);
    call_state(&e, "invite", 2, Some((16777217, 1, None)), None);
    let ask = "menu The R36S wants to play with you\t\tIf you accept, this game closes and opens T.|Accept|Decline|1";
    assert_eq!(wait_menu(&e, |l| l.contains("wants to play")), ask);
    std::thread::sleep(Duration::from_millis(150));
    assert!(stops(pid), "the game waits under the question");
    // a chord does nothing under it
    d.send("save_state");
    assert_eq!(menu_lines(&e).last().unwrap(), ask);
    d.send("nav a");
    assert_eq!(wait_requests(&mut fifo, &mut acc, 2)[1], Request::Refuse { invite: 16777217 });
    assert_eq!(menu_lines(&e).last().unwrap(), "menu -");
    assert!(alive(pid) && proc_state(pid) != 'T', "the game goes on");
    // the same invitation never asks twice; a new one does, and goes when it is withdrawn
    call_state(&e, "session", 2, None, Some("refused"));
    // (a game that both cards have, with card 2 in use: the question names the card it opens from)
    fs::write(e.dir.join("xdg/lume/loading-game"), "name=a\nsystem=x\nboth=Other\nboth=T\n").unwrap();
    fs::create_dir_all(e.dir.join("run/card")).unwrap();
    fs::write(e.dir.join("run/card/state"), format!("version 1\nslot2 ready\npid {}\n", std::process::id())).unwrap();
    call_state(&e, "invite", 2, Some((16777218, 1, None)), None);
    wait_menu(&e, |l| l == ask.replace("opens T.", "opens T (SD1)."));
    call_state(&e, "session", 2, None, Some("cancelled"));
    wait_menu(&e, |l| l == "menu -");
    // card 2 came out during the game: only one copy is left
    fs::write(e.dir.join("run/card/state"), format!("version 1\nslot2 gone\npid {}\n", std::process::id())).unwrap();
    call_state(&e, "invite", 2, Some((16777219, 1, None)), None);
    wait_menu(&e, |l| l == ask);
    call_state(&e, "session", 2, None, Some("cancelled"));
    wait_menu(&e, |l| l == "menu -");
    std::thread::sleep(Duration::from_millis(150));
    assert!(alive(pid) && proc_state(pid) != 'T');
    assert_eq!(requests(&mut fifo, &mut acc).len(), 2, "nothing to answer");
    assert!(!e.dir.join("xdg/lume/link-accept").exists());
    fs::write(e.dir.join("exit"), "").unwrap();
    assert_eq!(wait(&mut run, Duration::from_secs(5)), 0);
}

#[test]
fn an_accepted_invitation_closes_the_game_and_leaves_word_for_the_launcher() {
    use lume_core::link::Request;
    let e = setup("invited-accept", false);
    let ra = FakeRa::new("PLAYING");
    let listener = listen(&e.dir.join("input.sock"));
    let d_ = e.dir.display().to_string();
    // a game that ends at its SIGTERM, as a port does
    let game = format!("trap 'exit 0' TERM; echo $$ > \"{d_}/game\"; while :; do sleep 0.05; done");
    e.step(1, 64, &launch("ports", "sigterm", 3, &["/bin/sh", "-c", &game]));
    e.step(2, 0, "");
    fake_lume_menu(&e, "ok");
    let mut fifo = auto_fifo(&e);
    let mut acc = String::new();
    // the R36S on the cable its probe found: usb-gadget keeps the link while the flag lives
    fs::create_dir_all(e.dir.join("xdg/lume")).unwrap();
    fs::write(e.dir.join("xdg/lume/link-auto"), "1\n").unwrap();
    let mut run = spawn_logged(&e, ra.port);
    read_pid(&e.dir.join("game"), Duration::from_secs(5));
    let d = Daemon::accept(&listener);
    call_state(&e, "invite", 2, Some((16777219, 1, None)), None);
    wait_menu(&e, |l| l.contains("wants to play"));
    d.send("nav up");
    d.send("nav a");
    let me = run.id();
    assert_eq!(wait(&mut run, Duration::from_secs(6)), 0, "the launcher came back (step 2)");
    assert_eq!(fs::read_to_string(e.dir.join("xdg/lume/link-accept")).unwrap(), "16777219\n");
    assert_eq!(fs::read_to_string(e.dir.join("xdg/lume/link-auto")).unwrap(), format!("{me}\n"), "the link is held");
    assert!(e.events().contains("end=invited"), "{}", e.events());
    let r = requests(&mut fifo, &mut acc);
    assert!(!r.iter().any(|q| matches!(q, Request::Refuse { .. })), "{r:?}");
}

#[test]
fn a_love_game_calls_from_its_menu_and_opens_again_as_the_server() {
    // the user, 2026-12-25: no way to invite from Lume Tennis
    use lume_core::link::Request;
    let e = setup("call-love", false);
    let ra = FakeRa::new("PLAYING");
    let listener = listen(&e.dir.join("input.sock"));
    let d_ = e.dir.display().to_string();
    let game = format!("trap 'exit 0' TERM; echo $$ > \"{d_}/game\"; echo \"role=$LUME_LINK_ROLE\" >> \"{d_}/runs\"; while [ ! -f \"{d_}/exit\" ]; do sleep 0.05; done");
    e.step(1, 64, &format!("kind=game\nsystem=love\nrunner=love\ncore=\nquit=sigterm\ntimeout=2\npath=Court.love\narg=/bin/sh\narg=-c\narg={game}\narg=/storage/roms/love/Court.love\n"));
    e.step(2, 0, "");
    fake_lume_menu(&e, "ok");
    let mut fifo = auto_fifo(&e);
    let mut acc = String::new();
    let play = |phase: &str, start: &str| {
        let text = format!(
            "{{\"v\":1,\"phase\":\"{phase}\",\"pid\":1,\"me\":1,\"session\":\"s1\",\"members\":[\
             {{\"n\":1,\"name\":\"Lume R36S\",\"model\":\"r36s\",\"build\":\"1\"}},{{\"n\":2,\"name\":\"Lume GA36\",\"model\":\"ga36\",\"build\":\"1\"}}],\
             \"play\":{{\"invite\":16777217,\"from\":1,\"system\":\"love\",\"core\":\"love\",\"core_version\":\"unknown\",\
             \"modes\":[{{\"id\":\"lan\",\"max\":4}}],\"game\":\"Court\",\"title\":\"Court\"{start}}}}}\n"
        );
        assert!(lume_core::link::LinkState::parse(&text).is_some(), "{text}");
        fs::write(e.dir.join("run/link/state.tmp"), text).unwrap();
        fs::rename(e.dir.join("run/link/state.tmp"), e.dir.join("run/link/state")).unwrap();
    };
    call_state(&e, "session", 1, None, None);
    let mut run = spawn_logged_with(&e, ra.port, &[("LUME_CATALOG", &repo_catalog())]);
    let first = read_pid(&e.dir.join("game"), Duration::from_secs(5));
    let d = Daemon::accept(&listener);
    d.send("fn_tap");
    let open = wait_menu(&e, |l| l.starts_with("menu "));
    assert!(open.starts_with("menu Court|End game|Call another console\tGA36"), "{open}");
    d.send("nav down");
    d.send("nav a");
    let r = wait_requests(&mut fifo, &mut acc, 2);
    assert!(matches!(&r[1], Request::Invite { offer, port: None } if offer.core == "love" && offer.modes[0].id == "lan"), "{r:?}");
    play("invite", "");
    play("starting", ",\"start\":{\"mode\":\"lan\",\"players\":[1,2],\"server\":\"10.55.8.214:0\"}");
    let end = Instant::now() + Duration::from_secs(8);
    while fs::read_to_string(e.dir.join("runs")).unwrap_or_default().lines().count() < 2 {
        assert!(Instant::now() < end, "it did not open again: {}", stderr(&e));
        std::thread::sleep(Duration::from_millis(50));
    }
    assert_ne!(read_pid(&e.dir.join("game"), Duration::from_secs(5)), first);
    assert!(wait_requests(&mut fifo, &mut acc, 3).contains(&Request::Ready { invite: 16777217 }));
    assert!(stderr(&e).contains("link: center of a lan match"), "{}", stderr(&e));
    fs::write(e.dir.join("exit"), "").unwrap();
    assert_eq!(wait(&mut run, Duration::from_secs(5)), 0);
}

#[test]
fn the_search_line_raises_the_flag_for_usb_gadget_and_invites_the_console_it_finds() {
    let e = setup("call-search", false);
    let ra = FakeRa::new("PLAYING");
    let listener = listen(&e.dir.join("input.sock"));
    let fe = link_frontend(&e);
    auto_game(&e, &fe);
    fake_lume_menu(&e, "ok");
    let cat = auto_catalog(&e);
    // the R36S: a USB role switch, it powers the cable
    fs::create_dir_all(e.dir.join("usb_role/ff300000.usb-role-switch")).unwrap();
    let role = e.dir.join("usb_role").display().to_string();
    let mut run = spawn_logged_with(&e, ra.port, &[("LUME_CATALOG", &cat), ("LUME_RA_CFG", &e.dir.join("ra.cfg").display().to_string()), ("LUME_USB_ROLE_CLASS", &role)]);
    let pid = read_pid(&e.dir.join("game"), Duration::from_secs(5));
    let d = Daemon::accept(&listener);
    // no cable: the line looks for another console
    d.send("fn_tap");
    let open = wait_menu(&e, |l| l.starts_with("menu "));
    assert!(open.starts_with("menu a|End game|Reset|Look for another console|Save state|"), "{open}");
    for n in ["nav down", "nav down", "nav a"] {
        d.send(n);
    }
    let sheet = wait_menu(&e, |l| l.contains("Looking on the cable"));
    assert_eq!(sheet, "menu Looking on the cable\t\tPlug the USB-C cable into both consoles. It takes up to 20 seconds.|Cancel|0");
    assert_eq!(fs::read_to_string(e.dir.join("xdg/lume/link-search")).unwrap(), format!("{pid}\n"), "the flag usb-gadget reads");
    // usb-gadget found the other console: lume-link in a session; the invitation goes at once,
    // with no second press (the user, 2026-12-26)
    let mut fifo = auto_fifo(&e);
    let mut acc = String::new();
    call_state(&e, "session", 1, None, None);
    let end = Instant::now() + Duration::from_secs(5);
    while !requests(&mut fifo, &mut acc).iter().any(|r| matches!(r, lume_core::link::Request::Invite { .. })) {
        assert!(Instant::now() < end, "no invitation: {acc}");
        std::thread::sleep(Duration::from_millis(20));
    }
    let waiting = wait_menu(&e, |l| l.contains("Invitation sent"));
    assert!(waiting.contains("Waiting for the GA36 to accept"), "{waiting}");
    assert!(!e.dir.join("xdg/lume/link-search").exists());
    // B takes the invitation back, then closes the menu: the game goes on
    d.send("nav b");
    wait_menu(&e, |l| l.contains("Call another console"));
    d.send("nav b");
    fs::write(e.dir.join("exit"), "").unwrap();
    assert_eq!(wait(&mut run, Duration::from_secs(5)), 0);
}

#[test]
fn a_game_without_a_link_mode_has_no_call_line() {
    let e = setup("call-none", false);
    let ra = FakeRa::new("PLAYING");
    let listener = listen(&e.dir.join("input.sock"));
    let fe = link_frontend(&e);
    auto_game(&e, &fe);
    fake_lume_menu(&e, "ok");
    // a catalog without the core's mode
    let cat = e.dir.join("systems.json");
    fs::write(&cat, r#"{"schema":3,"systems":[],"cores":{"pk":{"package":"p","file":"pk_libretro.so"}}}"#).unwrap();
    call_state(&e, "session", 2, None, None);
    let mut run = spawn_logged_with(&e, ra.port, &[("LUME_CATALOG", &cat.display().to_string())]);
    read_pid(&e.dir.join("game"), Duration::from_secs(5));
    let d = Daemon::accept(&listener);
    d.send("fn_tap");
    let open = wait_menu(&e, |l| l.starts_with("menu "));
    assert!(open.starts_with("menu a|End game|Reset|Save state|"), "{open}");
    d.send("nav b");
    fs::write(e.dir.join("exit"), "").unwrap();
    assert_eq!(wait(&mut run, Duration::from_secs(5)), 0);
}

// ---- P-150: the GBA single-pak start, a console without the game ----

/// lume-link's state of a GBA single-pak start: this console is `me`, the R36S (1) and the GA36
/// (2) are in the session; the invitation 3 came from member 1.
fn single_pak_state(e: &Env, phase: &str, me: u8, players: &str, server: &str) -> fs::File {
    let dir = e.dir.join("run/link");
    fs::create_dir_all(&dir).unwrap();
    let text = format!(
        "{{\"v\":1,\"phase\":\"{phase}\",\"pid\":1,\"me\":{me},\"session\":\"s1\",\"members\":[\
         {{\"n\":1,\"name\":\"Lume R36S\",\"model\":\"r36s\",\"build\":\"1\"}},{{\"n\":2,\"name\":\"Lume GA36\",\"model\":\"ga36\",\"build\":\"1\"}}],\
         \"play\":{{\"invite\":3,\"from\":1,\"system\":\"gba\",\"core\":\"gpsp_lume\",\"core_version\":\"1\",\
         \"modes\":[{{\"id\":\"cable\",\"max\":4}},{{\"id\":\"single-pak\",\"max\":4}}],\"game\":\"G\",\"title\":\"T\",\
         \"start\":{{\"mode\":\"single-pak\",\"players\":[{players}],\"server\":\"{server}\"}}}}}}\n"
    );
    assert!(lume_core::link::LinkState::parse(&text).is_some(), "{text}");
    fs::write(dir.join("state.tmp"), text).unwrap();
    fs::rename(dir.join("state.tmp"), dir.join("state")).unwrap();
    let fifo = dir.join("cmd");
    if !fifo.exists() {
        let c = std::ffi::CString::new(fifo.as_os_str().as_bytes()).unwrap();
        assert_eq!(unsafe { libc::mkfifo(c.as_ptr(), 0o660) }, 0);
    }
    use std::os::unix::fs::OpenOptionsExt;
    fs::OpenOptions::new().read(true).custom_flags(libc::O_NONBLOCK).open(&fifo).unwrap()
}

/// The launch of the console without the game: no path, no content after the core.
fn no_game_launch(fe: &str) -> String {
    format!(
        "kind=game\nsystem=gba\nrunner=retroarch\ncore=gpsp_lume\nquit=retroarch-cmd\ntimeout=1\npath=\nstates=\n\
         {RA_ACTIONS}link=member 10.55.237.17:55435 single-pak\narg={fe}\narg=--lume-set\narg=state_slot=0\n\
         arg=-L\narg=/usr/lib/libretro/gpsp_lume_libretro.so\n"
    )
}

/// The arguments of the fake frontend (`link_frontend` writes them whole, by a rename).
fn game_args(e: &Env) -> Vec<String> {
    let args_file = e.dir.join("args");
    let until = Instant::now() + Duration::from_secs(10);
    loop {
        if let Ok(t) = fs::read_to_string(&args_file) {
            if !t.is_empty() {
                return t.lines().map(String::from).collect();
            }
        }
        assert!(Instant::now() < until, "no arguments in {}", args_file.display());
        std::thread::sleep(Duration::from_millis(20));
    }
}

#[test]
fn a_console_without_the_game_opens_the_core_alone_connects_and_runs_in_the_performance_mode() {
    let e = setup("singlepak-member", false);
    let ra = FakeRa::new("PLAYING");
    let _listener = listen(&e.dir.join("input.sock"));
    let fe = link_frontend(&e);
    fs::create_dir_all(e.dir.join("storage/bios")).unwrap();
    fs::write(e.dir.join("storage/bios/gba_bios.bin"), [0u8; 16]).unwrap();
    e.step(1, 64, &no_game_launch(&fe));
    e.step(2, 0, "");
    let _fifo = single_pak_state(&e, "match", 2, "1,2", "10.55.237.17:55435");
    fake_lume_menu(&e, "ok");
    let (_pp, mut pw) = power_fifo(&e);
    let mut power = String::new();
    let mut run = spawn_logged_with(&e, ra.port, &[("LUME_CATALOG", &repo_catalog()), ("LUME_RA_CFG", &e.dir.join("ra.cfg").display().to_string())]);
    read_pid(&e.dir.join("game"), Duration::from_secs(5));
    let args = game_args(&e);
    // the client of the host's match, the core and nothing after it
    let at = args.iter().position(|a| a == "--connect").expect("netplay arguments");
    assert_eq!(&args[at..], ["--connect", "10.55.237.17", "--port", "55435", "-L", "/usr/lib/libretro/gpsp_lume_libretro.so"]);
    // its saves in RAM, no automatic state
    let ram = e.dir.join("xdg/lume/single-pak");
    for kv in [format!("savefile_directory={}", ram.display()), format!("savestate_directory={}", ram.display()), "savestate_auto_load=false".into(), "netplay_allow_pausing=false".into(), "input_load_state=nul".into()] {
        assert!(args[..at].contains(&kv), "{kv}: {args:?}");
    }
    assert!(ram.is_dir());
    // the user's rule (2026-12-21): the BIOS waiting for the program runs in the performance
    // mode from the launch, not only once the game is up
    wait_power(&mut pw, &mut power, "match on\n");
    assert!(scenarios(&power).starts_with("game gba gpsp_lume"), "{power}");
    fs::write(ram.join("gpSP.srm"), b"x").unwrap();
    fs::write(e.dir.join("exit"), "").unwrap();
    assert_eq!(wait(&mut run, Duration::from_secs(5)), 0);
    assert!(!ram.exists(), "the saves of the run are discarded");
    assert!(stderr(&e).contains("link: no copy of the game here: the core opens with no content"), "{}", stderr(&e));
}

#[test]
fn a_console_without_the_game_and_without_the_bios_opens_nothing_and_tells_the_launcher() {
    use lume_core::link::{Reason, Request};
    let e = setup("singlepak-nobios", false);
    let ra = FakeRa::new("PLAYING");
    let fe = link_frontend(&e);
    fs::create_dir_all(e.dir.join("storage/bios")).unwrap();
    e.step(1, 64, &no_game_launch(&fe));
    // the launcher comes back; then it powers off
    e.step(2, 0, "");
    let mut fifo = single_pak_state(&e, "match", 2, "1,2", "10.55.237.17:55435");
    let mut run = spawn_logged_with(&e, ra.port, &[("LUME_CATALOG", &repo_catalog())]);
    assert_eq!(wait(&mut run, Duration::from_secs(5)), 0);
    assert!(!e.dir.join("game").exists(), "no game opened");
    assert_eq!(e.ui_runs(), 2, "straight back to the launcher");
    assert_eq!(fs::read_to_string(e.dir.join("xdg/lume/link-notice")).unwrap(), "no_bios\n");
    let mut acc = String::new();
    assert_eq!(requests(&mut fifo, &mut acc), [Request::End { invite: 3, reason: Reason::StartFailed }]);
    assert!(stderr(&e).contains("link: the game-less start does not open: no BIOS: gba_bios.bin missing in"), "{}", stderr(&e));
}

#[test]
fn the_host_of_a_single_pak_start_serves_and_runs_in_the_performance_mode_from_its_launch() {
    use lume_core::link::Request;
    // the console with the game opens it as the server in the starting phase (port 0)
    let e = setup("singlepak-host", false);
    let ra = FakeRa::new("PLAYING");
    let _listener = listen(&e.dir.join("input.sock"));
    let fe = link_frontend(&e);
    // a free one: another match on this PC may have the port of the matches
    let port = std::net::TcpListener::bind("127.0.0.1:0").unwrap().local_addr().unwrap().port();
    e.step(1, 64, &link_launch("gba", "gpsp_lume", &format!("center 10.55.237.17:{port} single-pak"), &fe));
    e.step(2, 0, "");
    let mut fifo = single_pak_state(&e, "starting", 1, "1,2", "10.55.237.17:0");
    fake_lume_menu(&e, "ok");
    let (_pp, mut pw) = power_fifo(&e);
    let mut power = String::new();
    let mut run = spawn_logged_with(&e, ra.port, &[("LUME_CATALOG", &repo_catalog()), ("LUME_RA_CFG", &e.dir.join("ra.cfg").display().to_string())]);
    read_pid(&e.dir.join("game"), Duration::from_secs(5));
    let args = game_args(&e);
    let at = args.iter().position(|a| a == "--host").expect("netplay host");
    assert_eq!(&args[at..at + 3], ["--host", "--port", &port.to_string()]);
    assert_eq!(args.last().unwrap(), "/storage/roms/gba/Secret Name.x", "the host opens its game");
    // performance from the launch, before the match has begun
    wait_power(&mut pw, &mut power, "match on\n");
    let mut acc = String::new();
    // (after the busy of a GBA game, as for every linked GBA game)
    assert_eq!(wait_requests(&mut fifo, &mut acc, 1).len(), 1);
    // the core still loads: nobody listens yet, and the other console is not called
    std::thread::sleep(Duration::from_millis(2500));
    assert!(!stderr(&e).contains("link: serving"), "{}", stderr(&e));
    let _server = std::net::TcpListener::bind(("127.0.0.1", port)).unwrap();
    let r = wait_requests(&mut fifo, &mut acc, 2);
    assert!(r.contains(&Request::Serving { invite: 3, port, pad: None }), "{r:?}");
    fs::write(e.dir.join("exit"), "").unwrap();
    assert_eq!(wait(&mut run, Duration::from_secs(5)), 0);
}
