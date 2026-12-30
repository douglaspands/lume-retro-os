"""lume-launcher task 5.5: the lume-index service. The scan itself is tested by cargo
(lume/lume-index/tests/) and the restart on disconnect by tests/usb/test_usb_gadget.sh."""

import os
import re
import subprocess

from lume_tool.paths import REPO_ROOT

INIT_PATH = REPO_ROOT / "aports/lume-games/files/etc/init.d/lume-index"
INIT = INIT_PATH.read_text()
# lume_core::paths::GAME_LOCK in the runtime folder of the session
GAME_LOCK = "/run/user/1000/lume/game-lock"
CONFIGURE = (REPO_ROOT / "rootfs/configure.sh").read_text()
GADGET = (REPO_ROOT / "aports/lume-usb/files/usr/libexec/lume/usb-gadget").read_text()


def _func(name):
    return re.search(rf"^{name}\(\) \{{(.*?)^\}}", INIT, re.S | re.M).group(1)


def test_runs_in_the_background_as_the_game_user():
    assert INIT.startswith("#!/sbin/openrc-run\n")
    start = _func("start")
    assert "start-stop-daemon --start --background" in start
    assert "--user game:game" in start
    assert f"--exec /usr/bin/lume-index -- --wait-game {GAME_LOCK}\n" in start
    assert "--nicelevel 19 --ionice 3" in start
    assert '--stdout-logger "logger -t lume-index"' in start
    assert INIT_PATH.stat().st_mode & 0o111


def test_the_scan_is_a_one_shot_job_not_a_tracked_daemon():
    # launcher-adjustments (GA36, 2026-12-01): as an OpenRC daemon (command_background) the
    # service turned "crashed" every time the scan ended. Without RC_SVCNAME the scan is not
    # recorded as the service's daemon, and the service stays "started".
    assert "command_background" not in INIT
    assert not re.search(r"^command=", INIT, re.M)
    start, stop = _func("start"), _func("stop")
    assert "env -u RC_SVCNAME start-stop-daemon --start" in start
    # stop ends a running scan, and a finished one is not an error (no log noise)
    assert 'kill -0 "$(cat "$pidfile")"' in stop
    assert "env -u RC_SVCNAME start-stop-daemon --stop" in stop
    assert stop.rstrip().endswith("return 0")


def test_order_after_the_card_and_the_frontend():
    # build-speed D20: the scan does not hold the frontend (tests/unit/test_boot_order.py)
    deps = re.search(r"depend\(\) \{(.*?)\n\}", INIT, re.S).group(1)
    assert "need localmount" in deps
    assert "after lume-persist frontend" in deps
    assert "before frontend" not in deps


def test_without_roms_it_starts_nothing():
    start = re.search(r"^start\(\) \{(.*?)^\}", INIT, re.S | re.M).group(1)
    assert "mountpoint -q /storage" in start and "return 0" in start
    assert start.index("mountpoint") < start.index("start-stop-daemon --start")


def test_enabled_in_the_default_runlevel():
    line = re.search(r"^for s in lume-playlists .*?; do", CONFIGURE, re.S | re.M).group(0)
    assert re.search(r"\blume-index\b", line)
    assert re.search(r'^for s in lume-playlists .*?; do\n\tadd "\$s" default$', CONFIGURE,
                     re.S | re.M)


# ---- card 2 (second-card 2.3): lume-card runs `index-card2 scan` and `index-card2 stop` ----

CARD2 = REPO_ROOT / "aports/lume-games/files/usr/libexec/lume/index-card2"


def _card2(tmp_path, arg, stubborn=False):
    """Runs the script with a start-stop-daemon that writes down its arguments and, on --stop,
    ends the process of the pidfile (or not)."""
    log, pidfile = tmp_path / "log", tmp_path / "scan.pid"
    log.write_text("")
    tool = tmp_path / "bin" / "start-stop-daemon"
    tool.parent.mkdir(exist_ok=True)
    end = "" if stubborn else f'[ "$1" = --stop ] && kill -9 "$(cat "{pidfile}")" && sleep 0.3\n'
    tool.write_text(f'#!/bin/sh\necho "${{RC_SVCNAME-none}} $*" >> "{log}"\n{end}exit 0\n')
    tool.chmod(0o755)
    env = {"PATH": f"{tool.parent}:{os.environ['PATH']}", "PIDFILE": str(pidfile), "RC_SVCNAME": "lume-card"}
    r = subprocess.run(["sh", str(CARD2), *arg], env=env, capture_output=True, text=True)
    return r.returncode, log.read_text().splitlines()


def test_card2_scan_runs_behind_as_the_game_user(tmp_path):
    assert CARD2.stat().st_mode & 0o111
    rc, calls = _card2(tmp_path, ["scan"])
    assert rc == 0 and len(calls) == 1
    call = calls[0]
    # not lume-card's daemon for OpenRC
    assert call.startswith("none --start --background")
    assert "--user game:game" in call and "--nicelevel 19 --ionice 3" in call
    assert call.endswith(f"--exec /usr/bin/lume-index -- --card 2 --wait-game {GAME_LOCK}")


def test_card2_stop_ends_a_scan_and_says_when_it_did_not(tmp_path):
    # none running, and a pidfile of one that ended
    assert _card2(tmp_path, ["stop"]) == (0, [])
    pidfile = tmp_path / "scan.pid"
    done = subprocess.Popen(["true"])
    done.wait()
    pidfile.write_text(f"{done.pid}\n")
    assert _card2(tmp_path, ["stop"]) == (0, []) and not pidfile.exists()
    # one running (not a child of the test, which would stay as a zombie): ended, with a limit of time
    scan = subprocess.run(["sh", "-c", "sleep 60 >/dev/null 2>&1 & echo $!"], capture_output=True, text=True)
    pidfile.write_text(scan.stdout)
    rc, calls = _card2(tmp_path, ["stop"])
    assert rc == 0 and len(calls) == 1 and not pidfile.exists()
    assert "--stop" in calls[0] and "--retry TERM/3/KILL/2" in calls[0]
    # one that does not go: said, and no second scan over it
    pidfile.write_text(f"{os.getpid()}\n")
    assert _card2(tmp_path, ["stop"], stubborn=True)[0] == 1 and pidfile.exists()
    rc, calls = _card2(tmp_path, ["scan"], stubborn=True)
    assert rc == 1 and not any("--start" in c for c in calls)


def test_card2_refuses_another_argument(tmp_path):
    assert _card2(tmp_path, []) == (2, []) and _card2(tmp_path, ["start"]) == (2, [])


def test_usb_gadget_restarts_it_when_the_pc_lets_go():
    assert "$RC_SERVICE lume-index restart" in GADGET
    assert "RC_SERVICE=${RC_SERVICE:-rc-service}" in GADGET
