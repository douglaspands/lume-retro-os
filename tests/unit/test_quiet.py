"""tests/device/quiet.py: a test starts on a console at rest and leaves nothing running there."""

import ast
import os
import subprocess
import sys
import time
from pathlib import Path

import pytest

ROOT = Path(__file__).resolve().parents[2]
sys.path.insert(0, str(ROOT / "tests/device"))

import open_loop  # noqa: E402
import quiet  # noqa: E402

BENCHES = ("driver_ab", "driver_soak", "drm_calls", "open_loop", "clock_rate", "frame_memory", "gpu_memory")


def stat(busy: int, idle: int, born: int) -> str:
    return f"cpu  {busy} 0 0 {idle} 0 0 0 0 0 0\ncpu0 1 1 1 1 1 1 1 1 1 1\nintr 5 1\nprocesses {born}\n"


def reading(busy: int, born: int) -> str:
    return stat(100, 1000, 50) + "AGAIN\n" + stat(100 + busy, 1000 + 100 - busy, 50 + born + quiet.OWN)


def test_use_and_births():
    assert quiet.use(reading(25, 70)) == (25.0, 7.0)


def console(readings, left=""):
    seen = iter(readings)

    def sh(cmd):
        if cmd == quiet.FIND:
            return left
        return next(seen) if cmd == quiet.READ else "     29 sh\n"
    return sh


def test_a_console_at_rest_starts_and_a_busy_one_does_not():
    quiet.quiet(console([reading(3, 20)]))
    quiet.quiet(console([reading(40, 20), reading(3, 20)]))         # a list was still being made
    for bad in (reading(7, 0), reading(1, 60)):
        with pytest.raises(SystemExit, match="not at rest(.|\n)*29 sh"):
            quiet.quiet(console([bad] * 3))


def test_another_watcher_stops_it_before_any_reading():
    with pytest.raises(SystemExit, match="sh 12"):
        quiet.quiet(console([], "12 sh\n"))


def test_what_is_left_is_told(capsys):
    assert quiet.nothing_left(console([]), seconds=0)
    assert not quiet.nothing_left(console([], "12 cat\n"), seconds=0)
    assert "cat 12" in capsys.readouterr().out
    # the game of a user, opened in the middle of the loop, is not of the test
    assert quiet.nothing_left(console([], "12 retroarch\n"), playing=True, seconds=0)
    assert not quiet.nothing_left(console([], "12 retroarch\n"), seconds=0)


def gone(pid: int, seconds: float = 8) -> bool:
    end = time.monotonic() + seconds
    while time.monotonic() < end:
        try:
            if Path(f"/proc/{pid}/stat").read_text().rsplit(")", 1)[1].split()[0] == "Z":
                return True
        except OSError:
            return True
        time.sleep(0.1)
    return False


def alive(marker: str) -> list[str]:
    out = []
    for p in Path("/proc").glob("[0-9]*/cmdline"):
        try:
            text = p.read_bytes().decode(errors="replace")
        except OSError:
            continue
        if marker in text and int(p.parent.name) != os.getpid():
            out.append(p.parent.name)
    return out


@pytest.fixture
def pad(tmp_path, monkeypatch):
    """The reader as it runs on a console, on a gamepad nobody touches."""
    monkeypatch.setattr(quiet, "BEAT_LOST", 2)
    os.mkfifo(tmp_path / "event0")
    keep = os.open(tmp_path / "event0", os.O_RDWR)
    yield tmp_path, quiet.pad_loop("event0").replace("/dev/input", str(tmp_path)), keep
    os.close(keep)


def test_the_reader_reads_and_ends_when_told(pad):
    tmp_path, text, keep = pad
    touch = open_loop.Touch(["sh", "-c", text], 64)
    fed = []
    touch.seen = type("Seen", (), {"feed": lambda self, data: fed.append(data) or ["A"]})()
    touch.start()
    time.sleep(2.5)                      # longer than BEAT_LOST: the lines keep it alive
    assert touch.reader.poll() is None and alive(str(tmp_path))
    os.write(keep, b"x")
    time.sleep(0.5)
    assert fed == [b"x"] and touch.pressed == 1
    touch.stop()
    assert touch.reader.returncode == 0  # by itself, not by a signal to the ssh client
    touch.join(5)
    assert touch.ended and not alive(str(tmp_path))


@pytest.mark.parametrize("closed", [False, True])
def test_the_reader_ends_without_the_pc(pad, closed):
    tmp_path, text, _ = pad
    p = subprocess.Popen(["sh", "-c", text], stdin=subprocess.PIPE, stdout=subprocess.PIPE)
    p.stdin.write(b"beat\n")
    p.stdin.flush()
    if closed:
        p.stdin.close()
        p.stdout.close()
    assert gone(p.pid)
    p.wait()
    assert not alive(str(tmp_path))


def test_the_search_finds_a_reader_and_not_itself(pad):
    _, text, _ = pad

    def sh(cmd):
        return subprocess.run(["sh", "-c", cmd], capture_output=True, text=True, check=True).stdout
    before = quiet.found(sh)
    watcher = quiet.Watcher(["sh", "-c", text])
    try:
        time.sleep(0.5)
        assert watcher.reader.pid in quiet.found(sh).keys() - before.keys()
    finally:
        watcher.stop()
    assert watcher.reader.pid not in quiet.found(sh)


@pytest.mark.parametrize("name", BENCHES)
def test_every_bench_has_the_start_and_the_end(name):
    """Around comes before the try, and its end is in a finally: every way out."""
    tree = ast.parse((ROOT / f"tests/device/{name}.py").read_text())
    main = next(n for n in tree.body if isinstance(n, ast.FunctionDef) and n.name == "main")
    assert sum(isinstance(n, ast.Call) and getattr(n.func, "id", "") == "Around" for n in ast.walk(main)) == 1
    last = [n for t in ast.walk(main) if isinstance(t, ast.Try) for f in t.finalbody for n in ast.walk(f)]
    assert any(isinstance(n, ast.Attribute) and ast.unparse(n) == "around.end" for n in last)


def test_no_bench_leaves_a_reader_on_a_timeout():
    for name in (*BENCHES, "button_read", "wake_delay"):
        assert "timeout 21600" not in (ROOT / f"tests/device/{name}.py").read_text()
