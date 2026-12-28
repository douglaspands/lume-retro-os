"""The orientation the device check of the WonderSwan reads from a picture (wonderswan-core 3.3)."""

import importlib.util
import sys

import pytest
from PIL import Image

from lume_tool.paths import REPO_ROOT


@pytest.fixture(scope="module")
def check():
    sys.path.insert(0, str(REPO_ROOT / "tests/device"))
    spec = importlib.util.spec_from_file_location("wswan_check", REPO_ROOT / "tests/device/wswan_check.py")
    module = importlib.util.module_from_spec(spec)
    spec.loader.exec_module(module)
    return module


@pytest.mark.parametrize("box, expected", [
    ((0, 34, 640, 446), "wide"), ((166, 0, 474, 480), "tall"), (None, "dark"),
])
def test_orientation_from_the_bands(check, tmp_path, box, expected):
    im = Image.new("RGB", (640, 480))
    if box:
        im.paste((90, 120, 200), box)
    im.save(tmp_path / "shot.png")
    assert check.orientation(tmp_path / "shot.png") == expected


@pytest.mark.parametrize("art, box, expected", [
    ("wonderswan", (0, 34, 640, 446), "wide"), ("wonderswan-up", (166, 0, 474, 480), "tall"),
])
def test_orientation_with_the_border(check, tmp_path, art, box, expected):
    im = Image.open(REPO_ROOT / f"aports/lume-games/files/usr/share/lume/borders/{art}.png").convert("RGB")
    im.paste((90, 120, 200), box)
    im.save(tmp_path / "shot.png")
    assert check.orientation(tmp_path / "shot.png") == expected


def test_only_the_wonderswan_is_touched(check):
    assert check.WswanCheck.systems == ("wonderswan",)
