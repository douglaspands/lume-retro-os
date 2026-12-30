"""tests/device/driver_soak.py: the arithmetic of its readings and the refusals before it touches a console."""
import importlib.util
import os
import subprocess
import sys
import time

import pytest

from lume_tool.paths import REPO_ROOT


@pytest.fixture(scope="module")
def soak():
    sys.path.insert(0, str(REPO_ROOT / "tests/device"))
    spec = importlib.util.spec_from_file_location("driver_soak", REPO_ROOT / "tests/device/driver_soak.py")
    module = importlib.util.module_from_spec(spec)
    spec.loader.exec_module(module)
    return module


def test_frames_per_second_between_two_readings(soak):
    assert soak.speed((10.0, 600), (20.0, 1200)) == 60.0
    assert soak.speed((10.0, 600), (10.0, 600)) == 0.0


def test_memory_is_compared_with_the_first_reading_of_the_game(soak):
    assert soak.growth([150.0, 158.0, 151.5]) == 1.5
    assert soak.growth([]) == 0.0


def test_an_open_game_or_a_run_cut_short_stops_it_before_it_writes(soak, monkeypatch):
    class Fake:
        systems = ()

        def __init__(self, *_):
            self.asked = []

        def running(self):
            return Fake.open

        def sh(self, cmd):
            assert "mkdir" not in cmd and "rm " not in cmd and "mount" not in cmd
            return "yes" if soak.WORK in cmd else ""

    monkeypatch.setattr(soak, "Soak", Fake)
    for Fake.open, why in ((True, "a game is open"), (False, "another run left files")):
        with pytest.raises(SystemExit, match=why):
            soak.main(["--console", "ga36"])


@pytest.mark.parametrize("silent", [True, False])
def test_the_guard_unmounts_only_after_a_silent_run(soak, tmp_path, silent):
    alive, mounts, done = tmp_path / "alive", tmp_path / "mounts", tmp_path / "done"
    alive.touch()
    mounts.write_text(f"x {soak.RETROARCH} y\n")
    fake = tmp_path / "umount"
    fake.write_text(f"#!/bin/sh\necho \"$@\" >> {done}\n: > {mounts}\n")
    fake.chmod(0o755)
    script = soak.guard_script(silent=60, step=1).replace(soak.ALIVE, str(alive)).replace("/proc/mounts", str(mounts)).replace(
        "/dev/kmsg", "/dev/null")
    if silent:
        os.utime(alive, (time.time() - 100,) * 2)
    p = subprocess.Popen(["sh", "-c", script], env={**os.environ, "PATH": f"{tmp_path}:{os.environ['PATH']}"})
    time.sleep(1.5)
    if not silent:
        assert p.poll() is None      # the run speaks: the guard waits
        alive.unlink()               # and ends when the run does, without touching a mount
    assert p.wait(5) == 0
    assert done.exists() == silent


def test_the_cpu_of_each_thread_per_frame(soak):
    first = "10 100 20 retroarch\n11 5 5 retroarch:gl0\n12 0 0 idle"
    last = "10 180 40 retroarch\n11 25 15 retroarch:gl0\n12 0 0 idle\n13 10 0 new one"
    got = soak.thread_ms(first, last, 100)
    assert got == {"retroarch/10": 10.0, "retroarch:gl0/11": 3.0, "new one/13": 1.0}


def gem(pid, place, size, resident, state, label):
    return f"{'retroarch/' + str(pid):<32}{0:<16}{1:<16}{size:<16}{resident:<16}0x{place:<16x}0x{state:<10x}{label}"


def test_the_gpu_blocks_by_owner_and_what_grew(soak):
    texture = "Texture format=r8g8b8a8_unorm extent=64x64x1 array_size=1"
    head = "created-by   global-name  refcount  size  resident-size  file-offset  state  label"
    first = "\n".join([head, gem(7, 1, 16384, 16384, 0, texture), gem(9, 2, 4096, 4096, 0, "another program"),
                       gem(7, 1, 16384, 16384, 0, texture), gem(7, 3, 4096, 4096, 8, "Unused (BO cache)"), gem(7, 4, 4096, 0, 0, ""),
                       "Total size: 1, Total resident: 2, Total reclaimable: 3"])
    a = soak.owners(first, 7)
    assert a == {("Texture format=r8g8b8a8_unorm", 16384): (1, 16384), ("kept for reuse", 4096): (1, 4096), ("no name", 4096): (1, 0)}
    b = soak.owners(first + "\n" + gem(7, 5, 16384, 16384, 0, texture.replace("64x64", "64x32")), 7)
    assert soak.by_owner(b)["Texture format=r8g8b8a8_unorm"] == (2, 32768)
    assert soak.grew(a, b) == [("Texture format=r8g8b8a8_unorm", 16384, 1, 16384)]
