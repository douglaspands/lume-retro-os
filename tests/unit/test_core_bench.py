"""tests/device/core_bench.py: the command that unpacks a game of the card (emulator-code-tuning)."""
import importlib.util
import subprocess
import zipfile
from pathlib import Path

import pytest

REPO = Path(__file__).resolve().parents[2]


@pytest.fixture
def bench(tmp_path, monkeypatch):
    spec = importlib.util.spec_from_file_location("core_bench", REPO / "tests/device/core_bench.py")
    mod = importlib.util.module_from_spec(spec)
    spec.loader.exec_module(mod)
    monkeypatch.setattr(mod, "RAM", str(tmp_path / "ram"))
    monkeypatch.setattr(mod, "GAMES", str(tmp_path / "roms"))
    (tmp_path / "ram").mkdir()
    return mod


def zipped(folder, name, member, data):
    folder.mkdir(parents=True, exist_ok=True)
    with zipfile.ZipFile(folder / name, "w") as z:
        z.writestr(member, data)


def run(command):
    return subprocess.run(["sh", "-c", command], capture_output=True, text=True)


@pytest.mark.parametrize("system, member", [("snes", "x.sfc"), ("atari2600", "x.a26"), ("atari2600", "x.bin"),
                                            ("sega32x", "x.32x"), ("megadrive", "x.md"), ("mastersystem", "x.sms")])
def test_the_wanted_game_of_the_system_is_unpacked(bench, tmp_path, system, member):
    zipped(tmp_path / "roms" / system, "a.zip", member, b"first")
    zipped(tmp_path / "roms" / system, "b.zip", member, b"second")
    out = run(bench.find_command(2, 0, system))
    assert (out.returncode, out.stdout.strip()) == (0, "found 2")
    assert Path(bench.game_file(system)).read_bytes() == b"second"
    assert run(bench.find_command(3, 0, system)).returncode == 1


def test_a_game_outside_a_zip_counts_in_name_order(bench, tmp_path):
    folder = tmp_path / "roms/atari2600"
    zipped(folder, "a.zip", "x.a26", b"first")
    (folder / "b two.a26").write_bytes(b"second")
    (folder / "c.txt").write_bytes(b"not a game")
    (folder / "d.bin").write_bytes(b"third")
    for n, data in ((1, b"first"), (2, b"second"), (3, b"third")):
        assert run(bench.find_command(n, 0, "atari2600")).stdout.strip() == f"found {n}"
        assert Path(bench.game_file("atari2600")).read_bytes() == data
    assert run(bench.find_command(4, 0, "atari2600")).returncode == 1


def test_an_arcade_game_is_read_where_it_is_and_a_bios_is_not_a_game(bench, tmp_path, monkeypatch):
    folder = tmp_path / "roms/arcade"
    for name in ("a one.zip", "b.7z", "neogeo.zip", "z.zip", "notes.txt"):
        zipped(folder, name, "rom", b"x")
    monkeypatch.setattr(bench, "BIOS", str(tmp_path / "bios"))
    zipped(tmp_path / "bios", "set.zip", "rom", b"x")
    for n, name in ((1, "a one.zip"), (2, "b.7z"), (3, "z.zip")):
        assert run(bench.find_command(n, 0, "arcade")).stdout.strip() == f"found {n}"
        assert run(f"ls {bench.game_file('arcade')}").stdout.strip() == str(folder / name)
    assert run(bench.find_command(4, 0, "arcade")).returncode == 1
    # the core writes in a folder in RAM, where the sets of the card are links
    assert run(f"readlink {bench.RAM}/bios/set.zip").stdout.strip() == str(tmp_path / "bios/set.zip")


def test_super_fx_games_are_counted_by_the_header(bench, tmp_path):
    rom = bytearray(0x8000)
    zipped(tmp_path / "roms/snes", "a.zip", "x.sfc", bytes(rom))
    rom[0x7FD5:0x7FD7] = b"\x20\x15"
    zipped(tmp_path / "roms/snes", "b.zip", "x.sfc", bytes(rom))
    assert run(bench.find_command(1, 1)).stdout.strip() == "found 1"
    assert Path(bench.game_file("snes")).read_bytes() == bytes(rom)
    with pytest.raises(ValueError):
        bench.find_command(1, 1, "atari2600")


def test_the_logs_of_two_builds_are_compared_frame_by_frame(bench, tmp_path):
    log = "0 aa 11 s0\n1 bb 11 s1\n2 bb 22 s2\n"
    for name, text in (("old", log), ("new", log), ("bad", log.replace("s2", "s3")), ("none", "")):
        (tmp_path / f"ram/{name}.log").write_text(text)
    assert run(bench.compare_command("old", "new")).stdout.split("\n")[:2] == [
        "same", "3 frames, 2 pictures, 2 sounds"]
    assert run(bench.compare_command("old", "bad")).stdout.startswith("DIFFERENT from line 3\n")
    assert run(bench.compare_command("none", "none")).stdout.startswith("DIFFERENT")
