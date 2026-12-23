"""Unit tests of open_game / close_game (virtual-gamepad D5): sequence building and the
console query parsed from a fake index answer. No device, no ssh."""
import os
import subprocess

import pytest

from lume_tool import dev, dev_game, dev_run, scripts

SECRET = "Secret Game Title"


def test_info_command_prints_only_numbers_and_rejects_bad_ids():
    cmd = dev_game.info_command("gba")
    assert dev_game.CATALOG in cmd and dev_game.INDEX_DIR in cmd
    assert "od -An -tu4 -j8 -N4" in cmd
    assert 'echo "dock_index=$di dock_count=$((n+3+p)) games=$g focus=$fi"' in cmd
    assert dev_game.SHOTS_DIR in cmd
    assert "id -u game" in cmd and dev_game.STATE_FILE in cmd
    assert "game_path" not in cmd
    for bad in ("", "a b", "x;rm", "../x", "A$(x)"):
        with pytest.raises(dev.DevError):
            dev_game.info_command(bad)


def fixture_query(tmp_path, system, state_text, shots=None):
    """Run the snippet under /bin/sh against a fake catalog, index files, state file (None = no
    state file) and screenshots folder (file names; None = no folder). Dock: Favorites 0, nes 1,
    gba 2, Recent 3, [Photos 4,] Settings 4 or 5."""
    import struct
    import subprocess
    catalog = tmp_path / "systems.json"
    catalog.write_text('{"systems": [\n  {\n    "id": "nes",\n    "name": "NES"\n  },\n'
                       '  {\n    "id": "snes",\n    "name": "S"\n  },\n'
                       '  {\n    "id": "gba",\n    "name": "G"\n  },\n'
                       '  {\n    "id": "psx",\n    "name": "P"\n  }]}')
    idx = tmp_path / "index"
    idx.mkdir(exist_ok=True)
    for sid, count in (("nes", 3), ("gba", 12), ("psx", 0)):   # snes has no file
        (idx / f"{sid}.bin").write_bytes(b"LUMEIDX1" + struct.pack("<I", count) + b"\0" * 20)
    state = tmp_path / "state"
    if state_text is not None:
        state.write_text(state_text)
    pics = tmp_path / "screenshots"
    for name in shots or ():
        pics.mkdir(exist_ok=True)
        if name.endswith("/"):
            (pics / name.rstrip("/")).mkdir()
        else:
            (pics / name).write_bytes(b"x")
    cmd = (dev_game.info_command(system)
           .replace(dev_game.CATALOG, str(catalog)).replace(dev_game.INDEX_DIR, str(idx))
           .replace(dev_game.STATE_FILE, str(state)).replace(dev_game.SHOTS_DIR, str(pics)))
    return subprocess.run(["/bin/sh", "-c", cmd], capture_output=True, text=True).stdout.strip()


def test_info_command_runs_against_a_fixture_index(tmp_path):
    assert fixture_query(tmp_path, "gba", None) == \
        "dock_index=2 dock_count=5 games=12 focus=0"
    assert fixture_query(tmp_path, "psx", None) == \
        "dock_index=0 dock_count=5 games=0 focus=0"


@pytest.mark.parametrize("state, focus", [
    ("screen=grid\ndock=favorites\nlist=favorites\n", 0),
    ("screen=grid\ndock=sys:nes\nlist=sys:nes\n", 1),
    ("screen=grid\ndock=sys:gba\nlist=sys:gba\n", 2),
    ("dock=recent\n", 3),
    ("dock=settings\n", 4),
    ("dock=sys:snes\n", 0),          # a system with no games is not a tile: unknown -> 0
    ("dock=bogus\n", 0),
    ("screen=grid\n", 0),            # no dock= line
    ("", 0),
])
def test_focus_from_the_state_file(tmp_path, state, focus):
    assert fixture_query(tmp_path, "gba", state) == \
        f"dock_index=2 dock_count=5 games=12 focus={focus}"


@pytest.mark.parametrize("shots, count", [
    (None, 5),                                   # no folder
    ([], 5),
    (["notes.txt", ".hidden.png", "dir.png/"], 5),   # the launcher lists none of these
    (["Game-261221-143502.snes.png"], 6),
    (["pc.JPG"], 6),
    (["a.webp", "b.jpeg"], 6),
])
def test_the_photos_tile_counts_only_with_a_picture(tmp_path, shots, count):
    assert fixture_query(tmp_path, "gba", None, shots) == \
        f"dock_index=2 dock_count={count} games=12 focus=0"


@pytest.mark.parametrize("state, focus", [
    ("dock=recent\n", 3),
    ("dock=shots\n", 4),
    ("dock=settings\n", 5),
])
def test_focus_with_the_photos_tile(tmp_path, state, focus):
    assert fixture_query(tmp_path, "gba", state, ["x.png"]) == \
        f"dock_index=2 dock_count=6 games=12 focus={focus}"


def test_shots_focus_without_pictures_is_unknown(tmp_path):
    assert fixture_query(tmp_path, "gba", "dock=shots\n") == \
        "dock_index=2 dock_count=5 games=12 focus=0"


def test_a_system_reached_by_going_left_lands_on_it_with_the_photos_tile():
    # 2026-12-21: Dock of 22 systems + Favorites, Recent, Photos, Settings = 26 tiles; tile 14
    # is reached by going left from Favorites: 26 - 14 = 12 presses; a count without the
    # Photos (25) pressed 11 and opened the next system's game
    assert dev_game.dock_moves(0, 14, 26) == "left*12"
    assert dev_game.dock_moves(0, 14, 25) == "left*11"


def test_state_file_game_path_never_reaches_the_output(tmp_path):
    state = "screen=grid\ngame_path=/fake/roms/Fake Game.rom\ndock=sys:gba\nlist=sys:gba\n"
    out = fixture_query(tmp_path, "gba", state)
    assert out == "dock_index=2 dock_count=5 games=12 focus=2"
    assert "fake" not in out.lower() and "rom" not in out


def test_parse_info():
    assert dev_game.parse_info("dock_index=3 dock_count=9 games=12 focus=5\n") == (3, 9, 12, 5)
    with pytest.raises(dev.DevError):
        dev_game.parse_info("sh: od: not found\n")


def test_dock_moves_wrap_and_shortest():
    assert dev_game.dock_moves(0, 0, 9) == ""
    assert dev_game.dock_moves(0, 2, 9) == "right*2"
    assert dev_game.dock_moves(0, 7, 9) == "left*2"        # wraps to the left
    assert dev_game.dock_moves(7, 1, 9) == "right*3"
    assert dev_game.dock_moves(4, 1, 8) == "left*3"


def test_grid_moves_use_four_columns():
    assert dev_game.grid_moves(1) == []
    assert dev_game.grid_moves(3) == ["right*2"]
    assert dev_game.grid_moves(5) == ["down*1"]
    assert dev_game.grid_moves(11) == ["down*2", "right*2"]


def seq_of(from_focus, dock_index, dock_count, position):
    seq = dev_game.open_sequence(from_focus, dock_index, dock_count, position)
    dev.parse_sequence(seq)          # always a valid `dev keys` sequence
    return seq


def test_sequence_first_dock_tile():
    # the first system is tile 1 (after Favorites): one Right from the start
    assert seq_of(0, 1, 9, 1) == "b*4,wait:300,right*1,wait:300,a,wait:500,a,wait:300,a"


def test_sequence_middle_dock_tile_and_grid_position():
    assert seq_of(0, 4, 11, 6) == \
        "b*4,wait:300,right*4,wait:300,a,wait:500,down*1,right*1,a,wait:300,a"


def test_sequence_last_dock_tile_wraps_left():
    # 6 systems with games: tiles 0..8, the last system is tile 6; from Favorites it is 3 left
    assert seq_of(0, 6, 9, 1) == "b*4,wait:300,left*3,wait:300,a,wait:500,a,wait:300,a"


def test_sequence_from_the_tile_already_focused_has_no_dock_move():
    assert seq_of(3, 3, 9, 1) == "b*4,wait:300,a,wait:500,a,wait:300,a"


def make_driver(answer):
    asked, keys = [], []

    def run(cmd):
        if cmd == dev_game.ready_command():
            return "ready\n"
        asked.append(cmd)
        return answer
    driver = dev_game.GameDriver(run, keys.append, sleep=lambda s: None, now=lambda: 0.0)
    return driver, asked, keys


# --- task 6.4: open_game waits for the launcher to be back on the screen ---------------

class SlowLauncher:
    """The console after close_game: the status file says `game:retroarch` for a while, then
    `ui` before lume-ui has its input open, then ready."""

    def __init__(self, states):
        self.states = list(states)
        self.keys = []
        self.t = 0.0

    def run(self, cmd):
        if cmd == dev_game.ready_command():
            return self.states.pop(0) if len(self.states) > 1 else self.states[0]
        return "dock_index=2 dock_count=9 games=5 focus=0\n"

    def press(self, seq):
        # no key may reach the console before the launcher is ready
        assert self.states == ["ready\n"], "key sent too early"
        self.keys.append(seq)

    def sleep(self, s):
        self.t += s

    def now(self):
        return self.t


def test_open_waits_until_the_launcher_takes_input():
    slow = SlowLauncher(["wait game:retroarch\n"] * 6 + ["wait no-input\n"] * 3 + ["ready\n"])
    driver = dev_game.GameDriver(slow.run, slow.press, sleep=slow.sleep, now=slow.now)
    driver.open("gba", 1)
    assert slow.keys == [seq_of(0, 2, 9, 1)]
    # 9 polls of 0.5 s, then the settle time
    assert slow.t == pytest.approx(9 * dev_game.READY_POLL_S + dev_game.READY_SETTLE_S)


def test_open_fails_when_the_launcher_never_comes_back():
    slow = SlowLauncher(["wait game:retroarch\n"])
    driver = dev_game.GameDriver(slow.run, slow.press, sleep=slow.sleep, now=slow.now,
                                 ready_timeout=5)
    with pytest.raises(dev.DevError, match=r"not back on the screen after 5s \(wait game:retroarch\)"):
        driver.open("gba", 1)
    assert slow.keys == []


def ready_fixture(tmp_path, status, fd_target):
    """Run ready_command against a fake status file and a fake lume-ui fd table."""
    st = tmp_path / "status"
    if status is not None:
        st.write_text(status + "\n")
    fds = tmp_path / "proc/4242/fd"
    fds.mkdir(parents=True)
    if fd_target:
        (fds / "5").symlink_to(fd_target)
    bindir = tmp_path / "bin"
    bindir.mkdir()
    (bindir / "pidof").write_text("#!/bin/sh\necho 4242\n")
    (bindir / "pidof").chmod(0o755)
    cmd = (dev_game.ready_command().replace(dev_game.STATUS_FILE, str(st))
           .replace("/proc/$p/fd", str(tmp_path) + "/proc/$p/fd"))
    r = subprocess.run(["/bin/sh", "-c", f"PATH={bindir}:$PATH; {cmd}"], capture_output=True,
                       text=True)
    return r.stdout.strip()


@pytest.mark.parametrize("status,fd,expected", [
    ("ui", "/dev/input/event3", "ready"),
    ("ui", "/dev/null", "wait no-input"),
    ("game:retroarch", "/dev/input/event3", "wait game:retroarch"),
    (None, "/dev/input/event3", "wait none"),
])
def test_ready_command_reads_the_status_and_the_input_fd(tmp_path, status, fd, expected):
    assert ready_fixture(tmp_path, status, fd) == expected


def test_open_builds_the_sequence_from_the_reported_focus():
    driver, asked, keys = make_driver("dock_index=4 dock_count=11 games=7 focus=0\n")
    driver.open("gba", 6)
    assert keys == [seq_of(0, 4, 11, 6)]
    # the index query, then the launcher's service (none here: the Dock is counted)
    assert len(asked) == 2 and "gba" in asked[0] and "ui focus gba" in asked[1]


def test_open_from_a_non_zero_focus():
    # the launcher came back on snes (tile 2); the target is tile 4 of 11: two Rights
    driver, _, keys = make_driver("dock_index=4 dock_count=11 games=7 focus=2\n")
    driver.open("gba", 1)
    assert keys == ["b*4,wait:300,right*2,wait:300,a,wait:500,a,wait:300,a"]
    # focus on the target tile itself: no Dock move
    driver, _, keys = make_driver("dock_index=4 dock_count=11 games=7 focus=4\n")
    driver.open("gba", 1)
    assert keys == [seq_of(4, 4, 11, 1)]
    # focus on Settings (last tile of 11), target tile 1: the Dock wraps, two Rights
    driver, _, keys = make_driver("dock_index=1 dock_count=11 games=7 focus=10\n")
    driver.open("nes", 1)
    assert keys == ["b*4,wait:300,right*2,wait:300,a,wait:500,a,wait:300,a"]


@pytest.mark.parametrize("answer", [
    "dock_index=0 dock_count=8 games=0 focus=0\n",     # not a Dock tile
    "dock_index=0 dock_count=8 games=3 focus=0\n",
])
def test_system_without_games_fails_before_any_key(answer):
    driver, _, keys = make_driver(answer)
    with pytest.raises(dev.DevError, match="no games"):
        driver.open("psx", 1)
    assert keys == []


def test_position_past_the_games_fails_before_any_key():
    driver, _, keys = make_driver("dock_index=2 dock_count=9 games=3 focus=0\n")
    with pytest.raises(dev.DevError, match="past the 3 games"):
        driver.open("nes", 4)
    assert keys == []


def test_close_is_fn_start():
    driver, _, keys = make_driver("")
    driver.close()
    assert keys == ["fn+start"]


@pytest.mark.parametrize("focus,expected", [
    (0, "b*4,wait:300"),                            # already on Favorites
    (2, "b*4,wait:300,left*2,wait:300"),            # a system near the start
    (9, "b*4,wait:300,right*2,wait:300"),           # Recent of 11: wraps right
    (10, "b*4,wait:300,right*1,wait:300"),          # Settings: one Right wraps to Favorites
])
def test_home_goes_to_favorites_from_any_focus(focus, expected):
    driver, asked, keys = make_driver(f"dock_index=0 dock_count=11 games=0 focus={focus}\n")
    driver.home()
    assert keys == [expected]
    assert len(asked) == 2 and "ui focus favorites" in asked[0]


# --- lume-integration 4.3: the launcher's service puts the Dock on the system --------------

class UiLauncher:
    """A launcher with the `ui` service: answers the index query and the focus requests."""

    def __init__(self, answers):
        self.answers = list(answers)
        self.keys, self.asked = [], []

    def run(self, cmd):
        if cmd == dev_game.ready_command():
            return "ready\n"
        self.asked.append(cmd)
        if "ui focus" in cmd:
            return self.answers.pop(0)
        return "dock_index=4 dock_count=11 games=7 focus=2\n"


def test_open_through_the_service_presses_only_the_grid_moves():
    ui = UiLauncher(["ok\n"])
    driver = dev_game.GameDriver(ui.run, ui.keys.append, sleep=lambda s: None, now=lambda: 0.0)
    driver.open("n64", 6)
    assert ui.keys == ["wait:300,a,wait:500,down*1,right*1,a,wait:300,a"]


def test_a_dialog_is_closed_and_the_focus_asked_again():
    ui = UiLauncher(["fail a dialog is open\n", "ok\n"])
    driver = dev_game.GameDriver(ui.run, ui.keys.append, sleep=lambda s: None, now=lambda: 0.0)
    driver.open("n64", 1)
    assert ui.keys == ["b*4,wait:300", "wait:300,a,wait:500,a,wait:300,a"]


@pytest.mark.parametrize("answer", ["fail no such console on the list\n", "timeout\n"])
def test_a_refused_or_unread_focus_presses_nothing(answer):
    ui = UiLauncher([answer])
    driver = dev_game.GameDriver(ui.run, ui.keys.append, sleep=lambda s: None, now=lambda: 0.0)
    with pytest.raises(dev.DevError, match="did not take the focus"):
        driver.open("n64", 1)
    assert ui.keys == []


def test_home_through_the_service_presses_nothing():
    ui = UiLauncher(["ok\n"])
    driver = dev_game.GameDriver(ui.run, ui.keys.append, sleep=lambda s: None, now=lambda: 0.0)
    driver.home()
    assert ui.keys == [] and len(ui.asked) == 1


def test_ui_focus_command_against_a_fake_service(tmp_path):
    """The shell side: no FIFO is `none`; a launcher that reads the request answers its `last`;
    one that never reads it is `timeout`."""
    ui = tmp_path / "ui"
    ui.mkdir()
    bindir = tmp_path / "bin"
    bindir.mkdir()
    # a lume-ctl that plays the launcher: one more request, the outcome in the state
    (bindir / "lume-ctl").write_text(
        "#!/bin/sh\n"
        f"[ -e {tmp_path}/deaf ] && exit 0\n"
        f"printf 'version 1\\nrequests 1\\nlast ok\\n' > {ui}/state.new; mv {ui}/state.new {ui}/state\n")
    (bindir / "lume-ctl").chmod(0o755)

    def run():
        cmd = dev_game.ui_focus_command("n64").replace(dev_game.UI_DIR, str(ui)).replace(
            f"-lt {dev_game.UI_WAIT_TENTHS}", "-lt 3")
        r = subprocess.run(["/bin/sh", "-c", f"PATH={bindir}:$PATH; {cmd}"], capture_output=True,
                           text=True)
        return r.stdout.strip()

    assert run() == "none"
    os.mkfifo(ui / "cmd")
    (ui / "state").write_text("version 1\nrequests 0\n")
    assert run() == "ok"
    (tmp_path / "deaf").touch()
    (ui / "state").write_text("version 1\nrequests 0\n")
    assert run() == "timeout"
    with pytest.raises(dev.DevError, match="bad system id"):
        dev_game.ui_focus_command("n64; reboot")


def test_home_is_a_valid_script_step():
    s = scripts.loads('consoles = ["r36s"]\n[[step]]\nname = "home"\ntype = "home"\n')
    assert s.steps[0].type == "home"


class FakeConsole:
    """The runner's console: the index query, the events.log and process checks."""

    def __init__(self, info, events_on_keys):
        self.info = info
        self.events_on_keys = events_on_keys
        self.lines = []
        self.pending = []
        self.keys = []

    def __call__(self, cmd):
        if cmd == dev_game.ready_command():
            return "ready\n"
        if cmd == dev_run.pending_command():
            return "\n".join(self.pending) + "\n"
        if cmd == dev_run.count_command():
            return f"{len(self.lines)}\n"
        if cmd.startswith("u=$(id -u game"):
            return self.info
        if "ui focus" in cmd:
            return "none\n"     # an image without the launcher's service: the Dock is counted
        if "-v s=" in cmd:
            skip = int(cmd.split("-v s=")[1].split()[0])
            return "\n".join(self.lines[skip:] + [f"{dev_run.COUNT_MARK}{len(self.lines)}"])
        raise AssertionError(cmd)

    def press(self, seq):
        self.keys.append(seq)
        if seq in self.events_on_keys:
            self.lines.append(self.events_on_keys[seq])


SCRIPT = '''consoles = ["ga36"]
[[step]]
name = "open one"
type = "open_game"
system = "gba"
position = 1
[[step]]
name = "close it"
type = "close_game"
'''


class Clock:
    t = 0.0

    def now(self):
        return self.t

    def sleep(self, s):
        self.t += s


def run_script(console, capsys):
    clock = Clock()
    ctx = dev_run.Context("h", run=console, keys=console.press, sleep=clock.sleep, now=clock.now)
    rc = dev_run.run_script(scripts.loads(SCRIPT), ctx, "ga36")
    return rc, capsys.readouterr().out


def test_open_then_close_script_passes_and_never_prints_the_game(capsys):
    opened_seq = dev_game.open_sequence(0, 2, 9, 1)
    console = FakeConsole("dock_index=2 dock_count=9 games=5 focus=0\n", {
        opened_seq: f"2026-11-09T21:10:00 4 game OK gba retroarch mgba start content={SECRET}",
        "fn+start": "2026-11-09T21:11:00 4 game OK gba retroarch mgba exit=0 "
                    f"end=quit-combo secs=60 content={SECRET}",
    })
    rc, out = run_script(console, capsys)
    assert rc == 0
    assert out.splitlines() == ["passo 1 open one: ok", "passo 2 close it: ok"]
    assert SECRET not in out


def test_open_ignores_another_system_and_close_accepts_fail(capsys):
    opened_seq = dev_game.open_sequence(0, 2, 9, 1)
    console = FakeConsole("dock_index=2 dock_count=9 games=5 focus=0\n", {
        opened_seq: "2026-11-09T21:10:00 4 game OK nes retroarch fceumm start",
    })
    rc, out = run_script(console, capsys)
    assert rc == 1 and out.startswith("passo 1 open one: FALHOU (timeout")
    console = FakeConsole("dock_index=2 dock_count=9 games=5 focus=0\n", {
        opened_seq: "2026-11-09T21:10:00 4 game OK gba retroarch mgba start",
        "fn+start": "2026-11-09T21:11:00 4 game FAIL gba retroarch mgba exit=1 end=normal secs=2",
    })
    rc, out = run_script(console, capsys)
    assert rc == 0


def test_open_fails_fast_on_start_failed(capsys):
    opened_seq = dev_game.open_sequence(0, 2, 9, 1)
    console = FakeConsole("dock_index=2 dock_count=9 games=5 focus=0\n", {
        opened_seq: "2026-11-09T21:10:00 4 game FAIL gba retroarch mgba start-failed no core",
    })
    rc, out = run_script(console, capsys)
    assert rc == 1
    assert out.startswith("passo 1 open one: FALHOU (the launcher reported start-failed)")


def test_open_fails_when_the_game_never_opens(capsys):
    console = FakeConsole("dock_index=2 dock_count=9 games=5 focus=0\n", {})
    rc, out = run_script(console, capsys)
    assert rc == 1
    assert out.startswith("passo 1 open one: FALHOU (timeout after 60s waiting for an event")


def test_open_of_a_system_without_games_presses_nothing(capsys):
    console = FakeConsole("dock_index=0 dock_count=8 games=0 focus=0\n", {})
    rc, out = run_script(console, capsys)
    assert rc == 1
    assert "FALHOU (system gba has no games in the launcher index)" in out
    assert console.keys == []
