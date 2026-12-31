//! The lock of a running game (emulator-code-tuning 7.10): held for the whole game, never by the
//! game's own processes, gone before `--touch` and with a lume-run that dies.

mod common;

use std::fs;
use std::os::unix::fs::PermissionsExt;
use std::time::{Duration, Instant};

use common::*;
use lume_core::gamelock::GameWait;

const LIMIT: Duration = Duration::from_secs(20);

fn waiter(e: &Env) -> GameWait {
    GameWait::new(e.dir.join("xdg/lume/game-lock"))
}

/// A game that writes its pid and stays until `end` is there, or until the folder of the test is
/// gone: a game that nobody waits for does not outlive its test, also after a failed assert.
fn game(e: &Env) -> String {
    let d = e.dir.display();
    let text = format!("echo $$ > '{d}/pid'; while [ -d '{d}' ] && [ ! -e '{d}/end' ]; do sleep 0.05; done");
    launch("snes", "sigterm", 2, &["/bin/sh", "-c", &text])
}

#[test]
fn held_during_the_game_and_free_for_touch() {
    let e = setup("lock-held", false);
    // the index says whether the lock was free when it ran
    let index = e.dir.join("index");
    fs::write(&index, "#!/bin/sh\nflock -n -x \"$XDG_RUNTIME_DIR/lume/game-lock\" true && echo free > \"$FAKE/touch\" || echo held > \"$FAKE/touch\"\n").unwrap();
    fs::set_permissions(&index, fs::Permissions::from_mode(0o755)).unwrap();
    e.step(1, 64, &game(&e));
    e.step(2, 0, "");
    let mut run = e.spawn(&[("LUME_INDEX", index.display().to_string())]);
    read_pid(&e.dir.join("pid"), LIMIT);
    assert!(waiter(&e).game_open());
    fs::write(e.dir.join("end"), "").unwrap();
    assert_eq!(wait(&mut run, LIMIT), 0);
    assert!(!waiter(&e).game_open());
    let end = Instant::now() + LIMIT;
    while !e.dir.join("touch").exists() && Instant::now() < end {
        std::thread::sleep(Duration::from_millis(20));
    }
    assert_eq!(fs::read_to_string(e.dir.join("touch")).unwrap(), "free\n");
}

#[test]
fn a_lume_run_that_dies_lets_everything_go_on() {
    let e = setup("lock-dies", false);
    e.step(1, 64, &game(&e));
    let mut run = e.spawn(&[]);
    let pid = read_pid(&e.dir.join("pid"), LIMIT);
    assert!(waiter(&e).game_open());
    run.kill().unwrap();
    run.wait().unwrap();
    // the game itself is still there: the lock was never its own
    assert!(alive(pid));
    assert!(!waiter(&e).game_open());
    assert!(waiter(&e).wait() < Duration::from_secs(1));
    fs::write(e.dir.join("end"), "").unwrap();
    // no lume-run waits for this game: see it end before the folder goes away
    let end = Instant::now() + LIMIT;
    while alive(pid) && Instant::now() < end {
        std::thread::sleep(Duration::from_millis(20));
    }
    assert!(!alive(pid));
}

#[test]
fn the_menu_of_retroarch_and_a_game_that_did_not_start_hold_nothing() {
    let e = setup("lock-menu", false);
    e.step(1, 65, &game(&e));
    e.step(2, 64, &launch("snes", "sigterm", 2, &["/nonexistent/emulator"]));
    e.step(3, 0, "");
    let mut run = e.spawn(&[]);
    read_pid(&e.dir.join("pid"), LIMIT);
    assert!(!waiter(&e).game_open());
    fs::write(e.dir.join("end"), "").unwrap();
    assert_eq!(wait(&mut run, LIMIT), 0);
    assert!(!waiter(&e).game_open());
}
