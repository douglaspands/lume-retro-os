"""tests/device/driver_ab.py: how the answers of the console are read."""
import importlib.util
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
