//! Games of card 2 (openspec second-card, task 2.4): the save stays on the card of the game, the
//! card is locked while anything of the game runs, and a card that comes out ends the game. Every
//! wait is for an event (a file, a process, the lock), with a limit only for a failure.

mod common;

use std::collections::BTreeMap;
use std::fs;
use std::os::fd::AsRawFd;
use std::os::unix::fs::PermissionsExt;
use std::path::{Path, PathBuf};
use std::time::{Duration, Instant};

use common::*;

const LIMIT: Duration = Duration::from_secs(20);

/// Every file and folder under `dir`, with the bytes of the files.
fn tree(dir: &Path) -> BTreeMap<PathBuf, Option<Vec<u8>>> {
    let mut all = BTreeMap::new();
    let mut todo = vec![dir.to_path_buf()];
    while let Some(d) = todo.pop() {
        for f in fs::read_dir(&d).into_iter().flatten().flatten().map(|f| f.path()) {
            if f.is_dir() {
                todo.push(f.clone());
                all.insert(f, None);
            } else {
                let bytes = fs::read(&f).unwrap();
                all.insert(f, Some(bytes));
            }
        }
    }
    all
}

fn until(what: &str, mut done: impl FnMut() -> bool) {
    let end = Instant::now() + LIMIT;
    while !done() {
        assert!(Instant::now() < end, "never: {what}");
        std::thread::sleep(Duration::from_millis(10));
    }
}

fn script(e: &Env, name: &str, text: &str) -> String {
    let f = e.dir.join(name);
    fs::write(&f, text).unwrap();
    fs::set_permissions(&f, fs::Permissions::from_mode(0o755)).unwrap();
    f.display().to_string()
}

/// lume-card asking for the card: the exclusive lock, let go when the file is dropped.
fn exclusive(e: &Env) -> Option<fs::File> {
    let f = fs::File::open(e.dir.join("run/card/use/game")).unwrap();
    (unsafe { libc::flock(f.as_raw_fd(), libc::LOCK_EX | libc::LOCK_NB) } == 0).then_some(f)
}

fn notice(e: &Env) -> Option<String> {
    fs::read_to_string(e.dir.join("xdg/lume/link-notice")).ok().map(|t| t.trim().to_string())
}

/// The request of the launcher for "Game X" of a card, run by `program`. Card 1 has no folder in
/// it: the frontend's own are of card 1.
fn game_x(e: &Env, card: u8, program: &str) -> String {
    let root = e.dir.join(if card == 2 { "storage2" } else { "storage" });
    let root = root.display();
    let mut s = format!("kind=game\nsystem=snes\nrunner=retroarch\ncore=c\nquit=sigterm\ntimeout=30\npath=Game X.sfc\nstates={root}/states/Game X\narg={program}\n");
    if card == 2 {
        s.push_str(&format!("card=2\narg=--lume-set\narg=savefile_directory={root}/saves\narg=--lume-set\narg=savestate_directory={root}/states\n\
                             arg=--lume-set\narg=rgui_config_directory={root}/system/retroarch/config\n\
                             arg=--lume-set\narg=input_remapping_directory={root}/system/retroarch/config/remaps\n"));
    }
    s + &format!("arg={root}/roms/snes/Game X.sfc\n")
}

/// Both cards with the same game and card 1 with its save.
fn both_cards(e: &Env) -> Vec<(&'static str, String)> {
    let vars = card2(e);
    for card in ["storage", "storage2"] {
        fs::create_dir_all(e.dir.join(card).join("roms/snes")).unwrap();
        fs::write(e.dir.join(card).join("roms/snes/Game X.sfc"), "rom").unwrap();
    }
    for dir in ["saves", "states"] {
        fs::create_dir_all(e.dir.join("storage").join(dir)).unwrap();
        fs::write(e.dir.join("storage").join(dir).join("Game X.srm"), "card 1").unwrap();
    }
    vars
}

/// A frontend that saves where RetroArch would: in the folder it is given if it is there, else in
/// its own, which is of card 1.
fn frontend(e: &Env) -> String {
    let text = format!(
        "#!/bin/sh\nsave='{d}/storage/saves'; state='{d}/storage/states'\n\
         while [ $# -gt 1 ]; do\n case \"$2\" in\n savefile_directory=*) [ -d \"${{2#*=}}\" ] && save=\"${{2#*=}}\" ;;\n\
         savestate_directory=*) [ -d \"${{2#*=}}\" ] && state=\"${{2#*=}}\" ;;\n esac\n shift\ndone\n\
         echo \"$1\" >> '{d}/ran'\necho new > \"$save/Game X.srm\"\necho new > \"$state/Game X.state\"\n",
        d = e.dir.display()
    );
    script(e, "frontend", &text)
}

#[test]
fn the_save_stays_on_the_card_of_the_game() {
    let e = setup("card2-saves", false);
    let vars = both_cards(&e);
    let fe = frontend(&e);
    let (one, two) = (e.dir.join("storage"), e.dir.join("storage2"));
    let before = tree(&one);
    e.step(1, 64, &game_x(&e, 2, &fe));
    e.step(2, 0, "");
    assert_eq!(wait(&mut e.spawn(&vars), LIMIT), 0);
    assert_eq!(fs::read_to_string(two.join("saves/Game X.srm")).unwrap(), "new\n", "a card with no saves folder yet");
    assert_eq!(fs::read_to_string(two.join("states/Game X.state")).unwrap(), "new\n");
    assert!(tree(&one) == before, "card 1 changed");
    assert_eq!(notice(&e).as_deref(), Some("card2_closed"));
    assert!(exclusive(&e).is_some(), "the lock ended with the game");
    // and the same game of card 1, from a request without the field, leaves card 2 as it is
    let before = tree(&two);
    fs::remove_file(e.dir.join("n")).unwrap();
    e.step(1, 64, &game_x(&e, 1, &fe));
    assert_eq!(wait(&mut e.spawn(&vars), LIMIT), 0);
    assert_eq!(fs::read_to_string(one.join("saves/Game X.srm")).unwrap(), "new\n");
    assert!(tree(&two) == before, "card 2 changed");
    assert_eq!(fs::read_to_string(e.dir.join("ran")).unwrap().lines().count(), 2);
}

#[test]
fn a_game_of_card_2_that_may_not_open_writes_and_starts_nothing() {
    let e = setup("card2-refused", false);
    let vars = both_cards(&e);
    let fe = frontend(&e);
    for card in ["storage", "storage2"] {
        fs::create_dir_all(e.dir.join(card).join("roms/ports/port-x")).unwrap();
        fs::write(e.dir.join(card).join("roms/ports/Port X.sh"), "exit 0\n").unwrap();
    }
    let game = game_x(&e, 2, &fe);
    let (one, two) = (e.dir.join("storage"), e.dir.join("storage2"));
    let port = game.replace("system=snes", "system=ports").replace("runner=retroarch", "runner=port").replace("roms/snes/Game X.sfc", "roms/ports/Port X.sh").replace("path=Game X.sfc", "path=Port X.sh");
    let to_card_1 = game.replace(&format!("savefile_directory={}", two.display()), &format!("savefile_directory={}", one.display()));
    let before = (tree(&one), tree(&two));
    let check =|what: &str, request: &str, word: &str| {
        let _ = fs::remove_file(e.dir.join("n"));
        let _ = fs::remove_file(e.dir.join("xdg/lume/link-notice"));
        let _ = fs::remove_file(e.dir.join("run/logs/events.pending"));
        e.step(1, 64, request);
        e.step(2, 0, "");
        assert_eq!(wait(&mut e.spawn(&vars), LIMIT), 0, "{what}");
        assert_eq!(e.ui_runs(), 2, "{what}: back in the launcher");
        assert_eq!(notice(&e).as_deref(), Some(word), "{what}");
        assert!(!e.dir.join("ran").exists(), "{what}: started");
        assert!((tree(&one), tree(&two)) == before, "{what}: a card changed");
        let ev = e.events();
        assert!(ev.contains("end=refused") && !ev.contains(" start") && !ev.contains("Game X"), "{what}: {ev}");
    };
    check("a port", &port, "card2_port");
    check("a save folder of card 1", &to_card_1, "card2_not_ready");
    {
        let eject = exclusive(&e);
        assert!(eject.is_some());
        check("the card being released", &game, "card2_not_ready");
    }
    for line in ["slot2 ejecting", "slot2 safe", "slot2 absent", "slot2 gone", "trim running"] {
        slot2(&e, line);
        check(line, &game, "card2_not_ready");
    }
    fs::remove_file(e.dir.join("run/card/state")).unwrap();
    check("no lume-card", &game, "card2_not_ready");
}

/// A game that starts another process, both deaf to SIGTERM; `leave` starts it in another session.
/// The other holds a file of card 2 open; the game ends once `exit` is there.
fn parent_game(e: &Env, leave: bool) -> String {
    let d = e.dir.display();
    let other = script(e, "other", &format!("#!/bin/sh\ntrap '' TERM\nexec 5>> '{d}/storage2/open'\necho $$ > '{d}/grand'\nwhile :; do sleep 0.1; done\n"));
    let start = if leave { "setsid " } else { "" };
    script(e, "parent", &format!("#!/bin/sh\ntrap '' TERM\n{start}'{other}' &\necho $$ > '{d}/game'\nwhile [ ! -f '{d}/exit' ]; do sleep 0.05; done\n"))
}

fn holds_the_lock(e: &Env, pid: i32) -> bool {
    let lock = fs::canonicalize(e.dir.join("run/card/use/game")).unwrap();
    fs::read_dir(format!("/proc/{pid}/fd")).unwrap().flatten().any(|f| fs::read_link(f.path()).is_ok_and(|t| t == lock))
}

/// The ways a process of the game is found at its end: its cgroup (the consoles), its group.
fn ways(name: &str) -> Vec<(Env, bool)> {
    let with = setup(&format!("{name}-cg"), true);
    let mut v = vec![(setup(&format!("{name}-pg"), false), false)];
    if with.cgroup.is_some() {
        v.push((with, true));
    } else {
        eprintln!("no writable cgroup v2 here: only the process group");
    }
    v
}

#[test]
fn the_lock_is_not_inherited_and_lasts_until_nothing_of_the_game_runs() {
    for (e, leave) in ways("card2-child") {
        let mut vars = both_cards(&e);
        let d = e.dir.display();
        // lume-index writes on the card after the game, until the test lets it end
        vars.push(("LUME_INDEX", script(&e, "index", &format!("#!/bin/sh\n[ \"$1\" = --touch ] || exit 0\necho $$ > '{d}/index-pid'\nwhile [ ! -f '{d}/index-go' ]; do sleep 0.05; done\n"))));
        // the launcher that opens after the game stays until the test ends it
        vars.push(("LUME_UI", script(&e, "ui-wait", "#!/bin/sh\nif [ -f \"$FAKE/n\" ]; then while [ ! -f \"$FAKE/ui-go\" ]; do sleep 0.05; done; fi\nexec \"$FAKE/ui\"\n")));
        e.step(1, 64, &game_x(&e, 2, &parent_game(&e, leave)));
        e.step(2, 0, "");
        let mut run = e.spawn(&vars);
        let game = read_pid(&e.dir.join("game"), LIMIT);
        let grand = read_pid(&e.dir.join("grand"), LIMIT);
        assert!(!holds_the_lock(&e, game) && !holds_the_lock(&e, grand), "inherited");
        assert!(exclusive(&e).is_none(), "the card can be released under the game");
        // the game ends by itself and leaves the other one
        fs::write(e.dir.join("exit"), "").unwrap();
        let index = read_pid(&e.dir.join("index-pid"), LIMIT);
        assert!(!alive(grand), "leave={leave}: the other process of the game still uses the card");
        assert!(!holds_the_lock(&e, index));
        assert!(exclusive(&e).is_none(), "released with lume-index writing on the card");
        fs::write(e.dir.join("index-go"), "").unwrap();
        until("the lock let go with the launcher open", || exclusive(&e).is_some());
        assert!(run.try_wait().unwrap().is_none());
        fs::write(e.dir.join("ui-go"), "").unwrap();
        assert_eq!(wait(&mut run, LIMIT), 0);
        assert_eq!(notice(&e).as_deref(), Some("card2_closed"));
    }
}

/// The FIFO of lume-card, open for reading (the test is the service).
fn requests_of(e: &Env) -> fs::File {
    use std::os::unix::fs::OpenOptionsExt;
    let cmd = e.dir.join("run/card/cmd");
    let c = std::ffi::CString::new(cmd.to_str().unwrap()).unwrap();
    assert_eq!(unsafe { libc::mkfifo(c.as_ptr(), 0o620) }, 0);
    fs::OpenOptions::new().read(true).custom_flags(libc::O_NONBLOCK).open(cmd).unwrap()
}

fn asked(f: &mut fs::File) -> String {
    use std::io::Read;
    let mut s = String::new();
    let _ = f.read_to_string(&mut s);
    s
}

/// Step 12 of 6.8: a card that fails tells nobody, so it is checked after each game of it. A game that
/// ends badly on a good card is no reason for a notice: the check decides.
#[test]
fn a_game_of_card_2_that_ends_has_the_card_checked() {
    let e = setup("card2-check", false);
    let vars = both_cards(&e);
    let mut asks = requests_of(&e);
    let run = |request: &str| {
        let _ = fs::remove_file(e.dir.join("n"));
        let _ = fs::remove_file(e.dir.join("xdg/lume/link-notice"));
        e.step(1, 64, request);
        e.step(2, 0, "");
        assert_eq!(wait(&mut e.spawn(&vars), LIMIT), 0);
    };
    for (name, end) in [("well", "exit 0"), ("badly", "kill -9 $$")] {
        let game = script(&e, name, &format!("#!/bin/sh\n{end}\n"));
        run(&game_x(&e, 2, &game));
        assert_eq!(asked(&mut asks), "check-card2\n", "{name}: once, after the game");
        assert_eq!(notice(&e).as_deref(), Some("card2_closed"), "{name}");
        run(&game_x(&e, 1, &game));
        assert_eq!((asked(&mut asks).as_str(), notice(&e)), ("", None), "{name}: card 1 has no check");
    }
}

#[test]
fn what_a_game_left_that_cannot_be_written_is_told() {
    let e = setup("card2-unwritten", false);
    let vars = both_cards(&e);
    let mut asks = requests_of(&e);
    let two = e.dir.join("storage2");
    let game = script(&e, "closing", &format!("#!/bin/sh\nchmod 0 '{}'\n", two.display()));
    e.step(1, 64, &game_x(&e, 2, &game));
    e.step(2, 0, "");
    let code = wait(&mut e.spawn(&vars), LIMIT);
    let as_root = fs::read_dir(&two).is_ok();
    fs::set_permissions(&two, fs::Permissions::from_mode(0o755)).unwrap();
    assert_eq!(code, 0);
    if as_root {
        return;   // nothing is closed to root
    }
    assert_eq!(notice(&e).as_deref(), Some("card2_not_saved"));
    assert_eq!(asked(&mut asks), "check-card2\n");
}

/// The known limit without a cgroup (never on a console): a process in a session of its own is not
/// found. The lock still goes in bounded time, and the umount of lume-card is the one to say busy.
#[test]
fn a_process_nobody_finds_does_not_keep_the_lock() {
    let e = setup("card2-survivor", false);
    let vars = both_cards(&e);
    e.step(1, 64, &game_x(&e, 2, &parent_game(&e, true)));
    e.step(2, 0, "");
    let mut run = e.spawn(&vars);
    read_pid(&e.dir.join("game"), LIMIT);
    let grand = read_pid(&e.dir.join("grand"), LIMIT);
    fs::write(e.dir.join("exit"), "").unwrap();
    let code = wait(&mut run, LIMIT);
    let (lives, free) = (alive(grand), exclusive(&e).is_some());
    unsafe { libc::kill(grand, libc::SIGKILL) };
    assert_eq!(code, 0);
    assert!(lives && free);
}

#[test]
fn a_card_that_comes_out_ends_the_game_and_everything_it_started() {
    for (e, leave) in ways("card2-out") {
        let mut vars = both_cards(&e);
        vars.push(("LUME_INDEX", script(&e, "index", &format!("#!/bin/sh\necho \"$*\" >> '{}/indexed'\n", e.dir.display()))));
        let before = tree(&e.dir.join("storage"));
        e.step(1, 64, &game_x(&e, 2, &parent_game(&e, leave)));
        e.step(2, 0, "");
        let mut run = e.spawn(&vars);
        let game = read_pid(&e.dir.join("game"), LIMIT);
        let grand = read_pid(&e.dir.join("grand"), LIMIT);
        // another key of the state changes: the game goes on, and the change below still ends it
        slot2(&e, "trim running\nslot2 ready");
        slot2(&e, "slot2 gone");
        // both are deaf to SIGTERM and the game has 30 s to end (over LIMIT): only a kill at once passes
        assert_eq!(wait(&mut run, LIMIT), 0);
        assert!(!alive(game));
        until("the other process of the game dead", || !alive(grand));
        assert_eq!(notice(&e).as_deref(), Some("card2_out"));
        assert!(e.events().contains("game FAIL snes retroarch c exit=sig9 end=card-out"), "{}", e.events());
        assert!(tree(&e.dir.join("storage")) == before, "card 1 changed");
        let touched = fs::read_to_string(e.dir.join("indexed")).unwrap_or_default();
        assert!(!touched.contains("--touch"), "another card may be in: {touched}");
        assert!(exclusive(&e).is_some());
    }
}

/// A game that writes its save when `save` is there and takes the file away, and ends with `exit`.
fn saving_game(e: &Env) -> String {
    let d = e.dir.display();
    script(e, "saving", &format!("#!/bin/sh\necho $$ > '{d}/game'\nwhile [ ! -f '{d}/exit' ]; do\n if [ -f '{d}/save' ]; then echo new > '{d}/storage2/saves/Game X.srm'; rm '{d}/save'; fi\n sleep 0.05\ndone\n"))
}

const STOPPED: &str = "card FAIL service stopped with a game of card 2 open";
const MARK: &str = "slot2 ready\nslot2-id 3f9c0a17be52d846 42";

/// The game of card 2 open under a lume-card that then stops, by `stop`; the event of it is there.
fn silent(e: &Env, stop: impl FnOnce()) -> (std::process::Child, i32, BTreeMap<PathBuf, Option<Vec<u8>>>) {
    let vars = both_cards(e);
    slot2(e, MARK);
    let before = tree(&e.dir.join("storage"));
    e.step(1, 64, &game_x(e, 2, &saving_game(e)));
    e.step(2, 0, "");
    let run = e.spawn(&vars);
    let game = read_pid(&e.dir.join("game"), LIMIT);
    stop();
    (run, game, before)
}

/// Every end but the player's: killed, told, card 1 as it was.
fn assert_out(e: &Env, run: &mut std::process::Child, game: i32, before: &BTreeMap<PathBuf, Option<Vec<u8>>>) {
    assert_eq!(wait(run, LIMIT), 0);
    assert!(!alive(game));
    assert_eq!(notice(e).as_deref(), Some("card2_out"));
    assert!(e.events().contains("exit=sig9 end=card-out"), "{}", e.events());
    assert!(tree(&e.dir.join("storage")) == *before, "card 1 changed");
    assert!(exclusive(e).is_some());
}

#[test]
fn a_service_that_stops_does_not_end_the_game() {
    let e = setup("card2-silent", false);
    let state = e.dir.join("run/card/state");
    let (mut run, game, before) = silent(&e, || fs::remove_file(&state).unwrap());
    until("the event of the stop", || e.events().contains(STOPPED));
    // it stays silent for more than one round of looks, and the game saves
    let t0 = Instant::now();
    until("two rounds", || t0.elapsed() > Duration::from_secs(7));
    assert!(alive(game));
    fs::write(e.dir.join("save"), "").unwrap();
    until("the save", || !e.dir.join("save").exists());
    // back with the same mark, stopped again, back again: the game goes on, with one event in all
    for _ in 0..2 {
        slot2(&e, MARK);
        fs::remove_file(&state).unwrap();
    }
    slot2(&e, MARK);
    assert!(exclusive(&e).is_none(), "the lock is held all along");
    fs::write(e.dir.join("exit"), "").unwrap();
    assert_eq!(wait(&mut run, LIMIT), 0);
    let ev = e.events();
    assert!(ev.contains("exit=0 end=normal"), "{ev}");
    assert_eq!(ev.matches(STOPPED).count(), 1, "{ev}");
    assert_eq!(notice(&e).as_deref(), Some("card2_closed"));
    assert_eq!(fs::read_to_string(e.dir.join("storage2/saves/Game X.srm")).unwrap(), "new\n");
    assert!(tree(&e.dir.join("storage")) == before, "card 1 changed");
}

/// A lume-card that is killed leaves its state as it was: no event of the folder tells it.
#[test]
fn a_killed_service_is_noticed_and_the_card_followed_without_it() {
    for gone in ["mount", "device", "other"] {
        let e = setup(&format!("card2-killed-{gone}"), false);
        let mut service = std::process::Command::new("sleep").arg("600").spawn().unwrap();
        // the state of the service that dies, in place before the game opens
        let vars = both_cards(&e);
        slot2_of(&e, MARK, service.id());
        let before = tree(&e.dir.join("storage"));
        e.step(1, 64, &game_x(&e, 2, &saving_game(&e)));
        e.step(2, 0, "");
        let mut run = e.spawn(&vars);
        let game = read_pid(&e.dir.join("game"), LIMIT);
        service.kill().unwrap();
        service.wait().unwrap();
        until("the event of the stop", || e.events().contains(STOPPED));
        assert!(alive(game));
        match gone {
            "mount" => fs::write(e.dir.join("mountinfo"), "").unwrap(),
            "device" => fs::remove_dir(e.dir.join("blocks/179:98")).unwrap(),
            // another card mounted there
            _ => {
                let t = fs::read_to_string(e.dir.join("mountinfo")).unwrap();
                fs::write(e.dir.join("mountinfo"), t.replace("41 1 ", "57 1 ")).unwrap();
            }
        }
        assert_out(&e, &mut run, game, &before);
    }
}

#[test]
fn a_service_back_with_another_card_ends_the_game() {
    for line in ["slot2 ready\nslot2-id 3f9c0a17be52d846 43", "slot2 absent"] {
        let e = setup("card2-back", false);
        let (mut run, game, before) = silent(&e, || fs::remove_file(e.dir.join("run/card/state")).unwrap());
        until("the event of the stop", || e.events().contains(STOPPED));
        assert!(alive(game));
        slot2(&e, line);
        assert_out(&e, &mut run, game, &before);
    }
}

/// The card is mounted and in the kernel, and its read never comes: the file of the game becomes a
/// FIFO with nobody at the other end, so the open hangs.
fn stop_and_hang(e: &Env) {
    let rom = e.dir.join("storage2/roms/snes/Game X.sfc");
    fs::remove_file(&rom).unwrap();
    let c = std::ffi::CString::new(rom.to_str().unwrap()).unwrap();
    assert_eq!(unsafe { libc::mkfifo(c.as_ptr(), 0o600) }, 0);
    fs::remove_file(e.dir.join("run/card/state")).unwrap();
}

#[test]
fn a_card_that_does_not_answer_ends_the_game() {
    let e = setup("card2-hang", false);
    let (mut run, game, before) = silent(&e, || stop_and_hang(&e));
    until("the event of the stop", || e.events().contains(STOPPED));
    assert!(alive(game));
    assert_out(&e, &mut run, game, &before);
}

#[test]
fn a_read_that_hangs_does_not_hold_the_end_of_the_game() {
    let e = setup("card2-hang-out", false);
    let (mut run, game, before) = silent(&e, || stop_and_hang(&e));
    until("the event of the stop", || e.events().contains(STOPPED));
    let t0 = Instant::now();
    slot2(&e, "slot2 gone");
    assert_out(&e, &mut run, game, &before);
    assert!(t0.elapsed() < Duration::from_secs(9), "it waited for the read: {:?}", t0.elapsed());
}
