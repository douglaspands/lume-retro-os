"""The pure parts of the device check of the picture defaults (launcher-adjustments 25.4)."""

import importlib.util
import json
import subprocess
import sys

import pytest
from PIL import Image

from lume_tool.paths import REPO_ROOT


@pytest.fixture(scope="module")
def check():
    sys.path.insert(0, str(REPO_ROOT / "tests/device"))
    spec = importlib.util.spec_from_file_location("picture_check", REPO_ROOT / "tests/device/picture_check.py")
    module = importlib.util.module_from_spec(spec)
    spec.loader.exec_module(module)
    return module


def test_every_border_of_the_catalogue_has_a_shape(check):
    names = {s["border"] for s in json.loads(check.CATALOG.read_text())["systems"] if "border" in s} | {"psp"}
    assert names <= set(check.SHAPES)
    assert {p.stem for p in check.ART.glob("*.png")} == set(check.SHAPES)


def test_the_bars_never_touch_the_picture(check):
    assert check.bars(480 / 272) == [(0, 0, 640, 56), (0, 424, 640, 480)]
    assert check.bars(1.0) == [(0, 0, 78, 480), (562, 0, 640, 480)]


def test_the_border_is_told_from_black_bars(check, tmp_path):
    png = tmp_path / "shot.png"
    shot = Image.open(check.ART / "gb.png").convert("RGB")
    shot.paste((10, 200, 30), (54, 0, 586, 480))          # the game
    shot.save(png)
    assert check.border_difference(png, "gb") == 0
    Image.new("RGB", (640, 480)).save(png)
    assert check.border_difference(png, "gb") > check.NEAR


def test_a_log_line_is_shown_without_what_may_name_a_game(check):
    lines = ["[ERROR] [Content]: Failed to load \"A.zip\".", "[ERROR] cannot open /storage/roms/x/A game.zip"]
    assert check.without_names(lines) == ["[ERROR] [Content]: Failed to load *.", "[ERROR] cannot open *"]


def test_games_with_a_save_are_left_alone(check):
    games = ["/storage/roms/gb/A.gb", "/storage/roms/gb/B.zip", "/storage/roms/gb/C.gb"]
    assert check.untouched(games, {"/storage/saves/gb/B.srm", "/storage/states/gb/C.state1"}) == [1]


def test_saves_set_aside_come_back_as_they_were(check, tmp_path):
    def run(command):
        subprocess.run(["sh", "-c", command.replace("/storage", str(tmp_path))], check=False)

    save, state = tmp_path / "saves/psx/A.srm", tmp_path / "states/psx/A.state1"
    for f in (save, state):
        f.parent.mkdir(parents=True)
        f.write_text("the player")
    (tmp_path / "system").mkdir()
    run(check.aside_command("psx"))
    assert not save.exists() and not state.exists()
    save.parent.mkdir()
    save.write_text("the check")
    (save.parent / "B.srm").write_text("the check")
    run(check.aside_command("psx"))          # a second time never covers what waits
    run(check.back_command("psx"))
    assert [f.name for f in save.parent.iterdir()] == ["A.srm"]
    assert save.read_text() == state.read_text() == "the player"
    assert not (tmp_path / "system/picture-check").exists()
    run(check.back_command("psx"))           # nothing waits: nothing is lost
    assert save.read_text() == "the player"
