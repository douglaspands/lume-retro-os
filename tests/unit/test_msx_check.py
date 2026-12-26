"""The pure parts of tests/device/msx_check.py (msx-core 4.1)."""
from __future__ import annotations

import io
import subprocess
import sys
import zipfile
from pathlib import Path

import pytest

sys.path.insert(0, str(Path(__file__).resolve().parents[1] / "device"))

import msx_check  # noqa: E402


def test_the_machine_is_the_one_of_the_last_game():
    lines = ["[libretro INFO] [blueMSX]: machine 'MSX2+'", "other", "[libretro INFO] [blueMSX]: machine 'MSX2+ - C-BIOS'"]
    assert msx_check.machine_of(lines) == "MSX2+ - C-BIOS"
    assert msx_check.machine_of(["other"]) is None


def make_zip(names: list[str]) -> bytes:
    out = io.BytesIO()
    with zipfile.ZipFile(out, "w") as z:
        for n in names:
            z.writestr(n, n)
    return out.getvalue()


def test_the_check_zip_has_the_text_first_and_no_game_name():
    with zipfile.ZipFile(io.BytesIO(msx_check.zip_with_text(make_zip(["Some Game.ROM"])))) as z:
        assert z.namelist() == ["a readme.txt", "game.ROM"]
        assert z.read("game.ROM") == b"Some Game.ROM"
    with pytest.raises(ValueError):
        msx_check.zip_with_text(make_zip(["a.rom", "b.rom"]))


@pytest.mark.parametrize(("fps", "nominal", "ok"), [(59.9, 60, True), (56, 60, False), (None, 60, False), (60, None, False)])
def test_full_speed(fps, nominal, ok):
    assert msx_check.speed_ok(fps, nominal) is ok


def test_the_games_to_open():
    games = ["/storage/roms/x/One.zip", "Two - Part 2.zip", "Mr. Three!.zip"]
    assert msx_check.chosen(games, 0, None) == [1, 2, 3]
    assert msx_check.chosen(games, 2, None) == [1, 2]
    assert msx_check.chosen(games, 9, None) == [1, 2, 3]
    assert msx_check.chosen(games, 1, {"Mr. Three!", "Two - Part 2", "Absent"}) == [2, 3]
    assert msx_check.chosen([], 0, None) == []


def test_the_bios_files_go_aside_and_come_back(tmp_path, monkeypatch):
    monkeypatch.setattr(msx_check, "BIOS", str(tmp_path))
    monkeypatch.setattr(msx_check, "ASIDE", f"{tmp_path}/.aside")
    for f in ("MSX2.rom", "MSX2EXT.rom", "scph1001.bin"):
        (tmp_path / f).write_text(f)
    run = lambda cmd: subprocess.run(["sh", "-c", cmd], check=True)  # noqa: E731
    run(msx_check.aside_command(msx_check.BIOS_FILES["msx"]))
    assert sorted(p.name for p in tmp_path.iterdir()) == [".aside", "scph1001.bin"]
    run(msx_check.back_command())
    run(msx_check.back_command())       # nothing aside: nothing to do
    assert sorted(p.name for p in tmp_path.iterdir()) == ["MSX2.rom", "MSX2EXT.rom", "scph1001.bin"]
    assert (tmp_path / "MSX2.rom").read_text() == "MSX2.rom"
