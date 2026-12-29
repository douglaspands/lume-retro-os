"""tests/device/driver_soak.py: the arithmetic of its readings and the refusals before it touches a console."""
import importlib.util
import sys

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
