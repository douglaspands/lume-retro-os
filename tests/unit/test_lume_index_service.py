"""lume-launcher task 5.5: the lume-index service. The scan itself is tested by cargo
(lume/lume-index/tests/) and the restart on disconnect by tests/usb/test_usb_gadget.sh."""

import re

from lume_tool.paths import REPO_ROOT

INIT_PATH = REPO_ROOT / "aports/lume-games/files/etc/init.d/lume-index"
INIT = INIT_PATH.read_text()
CONFIGURE = (REPO_ROOT / "rootfs/configure.sh").read_text()
GADGET = (REPO_ROOT / "aports/lume-usb/files/usr/libexec/lume/usb-gadget").read_text()


def _func(name):
    return re.search(rf"^{name}\(\) \{{(.*?)^\}}", INIT, re.S | re.M).group(1)


def test_runs_in_the_background_as_the_game_user():
    assert INIT.startswith("#!/sbin/openrc-run\n")
    start = _func("start")
    assert "start-stop-daemon --start --background" in start
    assert "--user game:game" in start
    assert "--exec /usr/bin/lume-index" in start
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


def test_usb_gadget_restarts_it_when_the_pc_lets_go():
    assert "$RC_SERVICE lume-index restart" in GADGET
    assert "RC_SERVICE=${RC_SERVICE:-rc-service}" in GADGET
