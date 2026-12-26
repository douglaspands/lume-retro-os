"""The parts of tests/device/ngp_check.py that need no console."""
from __future__ import annotations

import sys
from pathlib import Path

sys.path.insert(0, str(Path(__file__).resolve().parents[1] / "device"))
import ngp_check  # noqa: E402


def picture(path: Path, value: int) -> Path:
    from PIL import Image

    im = Image.new("L", (640, 480), 0)
    im.putpixel((320, 240), value)
    im.save(path)
    return path


def test_a_black_screen_is_not_a_picture(tmp_path):
    assert not ngp_check.has_picture(picture(tmp_path / "dark.png", ngp_check.DARK))
    assert ngp_check.has_picture(picture(tmp_path / "lit.png", 200))


def test_only_a_finished_cartridge_save_counts():
    before = {"/s/a.flash"}
    after = {"/s/a.flash", "/s/b.flash", "/s/c.flash.tmp", "/s/d.state"}
    assert ngp_check.new_flash(before, after) == {"/s/b.flash"}
