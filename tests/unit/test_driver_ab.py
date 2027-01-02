"""tests/device/driver_ab.py: how the answers of the console are read."""
import importlib.util
import subprocess
import sys

import pytest

from lume_tool.paths import REPO_ROOT


@pytest.fixture(scope="module")
def ab():
    sys.path.insert(0, str(REPO_ROOT / "tests/device"))
    spec = importlib.util.spec_from_file_location("driver_ab", REPO_ROOT / "tests/device/driver_ab.py")
    module = importlib.util.module_from_spec(spec)
    spec.loader.exec_module(module)
    return module


def test_time_stopped_is_a_share_of_the_samples(ab):
    text = "SAMPLES 200 WALL 1.0\nWAIT 7 44 50 retroarch\nWAIT 7 43 10 retroarch\nWAIT 9 a7 20 video thread\n"
    assert ab.waits(text) == {("retroarch:7", "wait"): 25.0, ("retroarch:7", "submit"): 5.0,
                              ("video thread:9", "0xa7"): 10.0}


def test_no_samples_is_an_error(ab):
    with pytest.raises(RuntimeError):
        ab.waits("ERROR no process")


def test_blocks_in_use_and_kept(ab):
    lines = ["lima_bo_create: 0x10 (size=4096)", "lima_bo_create: 0x20 (size=8192)",
             "lima_bo_cache_put: put BO: 0x10 (size=4096)", "Total size: 4096",
             "lima_bo_cache_get: found BO 0x10 but it's busy", "lima_bo_create: 0x30 (size=4096)",
             "lima_bo_cache_get: got BO: 0x10 (size=4096), requested size 4096", "Total size: 0",
             "lima_bo_cache_put: put BO: 0x30 (size=4096)", "Total size: 4096",
             "lima_bo_free: 0x20 (size=8192)"]
    b = ab.blocks(lines, 4)
    assert b["count"] == {"busy": 1, "new": 1, "reused": 1, "kept": 1, "freed": 1}
    assert b["in_use"] == {4096: 1} and b["kept"] == {4096: 1}
    assert b["most_kept"] == 4096


def test_private_memory_by_kind(ab):
    smaps = ("00400000-00500000 r-xp 00000000 b3:02 12 /usr/bin/retroarch\nPss: 10 kB\nPrivate_Dirty: 1024 kB\n"
             "00600000-00700000 rw-p 00000000 00:00 0 [heap]\nPrivate_Dirty: 2048 kB\n"
             "b0000000-b0100000 rw-p 00000000 00:00 0 \nPrivate_Dirty: 512 kB\n"
             "b1000000-b1100000 rw-s 00000000 00:06 9 /dev/dri/renderD128\nPrivate_Dirty: 0 kB\n")
    assert ab.dirty_by_kind(smaps) == {"files": 1.0, "heap": 2.0, "anonymous": 0.5, "gpu": 0.0}


def test_the_start_script_changes_only_a_copy(ab):
    text = ab.start_script("B", {"menu_driver": "rgui"}, False)
    assert f"exec {ab.WORK}/bin-B/retroarch " in text
    assert all(f"> {ab.WORK}/config.cfg" in line for line in text.splitlines() if ">" in line)


def test_the_options_of_a_core_change_only_in_a_copy(ab):
    text = ab.with_options('a_mix = "on"\na_mix_more = "1"\n', {"a_mix": "steady"})
    assert text == 'a_mix_more = "1"\na_mix = "steady"\n'
    keys = ab.options_keys(f"{ab.WORK}/options-B.opt")
    assert keys["core_options_path"].startswith("/run/")
    # the user's own files of a core, a folder or a game are not read over it, nor written
    assert (keys["global_core_options"], keys["game_specific_options"]) == ("true", "false")


def test_the_common_state_stays_in_ram(ab):
    text = ab.state_script()
    assert "/storage" not in text
    assert text.index("SAVE_STATE") < text.index("common.state")


def test_pictures_the_video_thread_refused(ab):
    line = "[INFO] [Video] Threaded video stats: Frames pushed: 2990, Frames dropped: 10."
    assert ab.refused([line]) == (2990, 10)
    assert ab.refused([]) is None


def test_gpu_time_counts_each_client_once(ab):
    a = ab.snap("1008000 5\ncpu0 1 0 1 8 0 0 0 0\nTEMP 50000\nBATTERY 100\nCHARGER 1\n"
                "drm-client-id:\t7\ndrm-engine-fragment:\t1000000 ns\ndrm-cycles-fragment:\t200000\n"
                "drm-client-id:\t7\ndrm-engine-fragment:\t1000000 ns\ndrm-cycles-fragment:\t200000\n")
    b = ab.snap("1008000 9\ncpu0 2 0 2 16 0 0 0 0\nTEMP 51000\nBATTERY 100\nCHARGER 0\n"
                "drm-client-id:\t7\ndrm-engine-fragment:\t21000000 ns\ndrm-cycles-fragment:\t4200000\n"
                "drm-client-id:\t8\ndrm-engine-fragment:\t0 ns\n")
    seen = ab.between(a, b)
    assert seen["gpu"] == {"engine-fragment": 20000000, "cycles-fragment": 4000000}
    assert ab.gpu_text(seen["gpu"], 10) == "fragment 2.00 ms/frame at 200 MHz"
    assert ab.gpu_text({}, 10) == "not counted"
    assert seen["charger"] == ["0"]


def test_the_settings_of_a_run_win_over_the_ones_of_the_launcher(ab, tmp_path, monkeypatch):
    monkeypatch.setattr(ab, "WORK", str(tmp_path))
    (tmp_path / "bin-B").mkdir()
    emulator = tmp_path / "bin-B/retroarch"
    emulator.write_text('#!/bin/sh\nprintf "%s\\n" "$@"\n')
    emulator.chmod(0o755)
    user = tmp_path / "user.cfg"
    user.write_text('video_driver = "gl"\nlume_lines = ""\nvideo_context_driver = "kms"\nlume_border = "x"\n')
    start = tmp_path / "start"
    start.write_text(ab.start_script("B", {"video_driver": "vulkan", "video_context_driver": "khr_display", "lume_lines": "grid"}, False))
    out = subprocess.run(["sh", str(start), "--config", str(user), "-L", "core"], capture_output=True, text=True, check=True).stdout
    assert out.split()[-2:] == ["--config", str(tmp_path / "config.cfg")]
    assert (tmp_path / "config.cfg").read_text().splitlines() == [
        'lume_border = "x"', 'video_driver = "vulkan"', 'video_context_driver = "khr_display"', 'lume_lines = "grid"']
    assert 'lume_lines = ""' in user.read_text()


def test_the_video_driver_that_ran(ab):
    assert ab.video_driver(["[Vulkan]"]) == "Vulkan"
    assert ab.video_driver(["[INFO] [GL] Found GL context: \"kms\"."]) == "GL"
    assert ab.video_driver([]) == "not in the log"


def test_the_lume_menu_opens_once_and_closes(ab):
    said = []

    class Fake(ab.DriverBench):
        def __init__(self):
            self.shots = None
        def menus_shown(self):
            return sum(x == "k:fn,wait:1500" for x in said)
        def keys(self, sequence):
            said.append(sequence)
        def shot(self, what):
            said.append(what)

    Fake().lume_menu("gba-1")
    assert said == ["k:fn,wait:2000", "gba-1-fn-open", "k:fn,wait:1500", "gba-1-fn-closed"]
