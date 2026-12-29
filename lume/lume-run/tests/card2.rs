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
        s.push_str(&format!("card=2\narg=--lume-set\narg=savefile_directory={root}/saves\narg=--lume-set\narg=savestate_directory={root}/states\n"));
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
    assert_eq!(notice(&e), None);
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
        assert_eq!(notice(&e), None);
    }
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

/// lume-card stopped (the console going off): the game is asked to end, and saves on its card.
#[test]
fn a_game_without_lume_card_is_asked_to_end_and_saves() {
    let e = setup("card2-silent", false);
    let vars = both_cards(&e);
    let d = e.dir.display();
    let polite = script(&e, "polite", &format!("#!/bin/sh\ntrap 'echo new > \"{d}/storage2/saves/Game X.srm\"; exit 0' TERM\necho $$ > '{d}/game'\nwhile :; do sleep 0.05; done\n"));
    e.step(1, 64, &game_x(&e, 2, &polite));
    e.step(2, 0, "");
    let mut run = e.spawn(&vars);
    read_pid(&e.dir.join("game"), LIMIT);
    fs::remove_file(e.dir.join("run/card/state")).unwrap();
    assert_eq!(wait(&mut run, LIMIT), 0);
    assert_eq!(fs::read_to_string(e.dir.join("storage2/saves/Game X.srm")).unwrap(), "new\n");
    assert!(e.events().contains("exit=0 end=card-out"), "{}", e.events());
}
