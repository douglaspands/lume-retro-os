"""No console test deletes a save (tests/device/kept_saves.py)."""
import importlib.util
import re
import subprocess
import sys
from pathlib import Path

import pytest

DEVICE = Path(__file__).resolve().parents[1] / "device"


@pytest.fixture
def kept(monkeypatch):
    monkeypatch.syspath_prepend(str(DEVICE))
    spec = importlib.util.spec_from_file_location("kept_saves", DEVICE / "kept_saves.py")
    module = importlib.util.module_from_spec(spec)
    sys.modules["kept_saves"] = module
    spec.loader.exec_module(module)
    return module


def run(command: str, root: Path) -> None:
    subprocess.run(["sh", "-c", command.replace("/storage", str(root))], check=True)


def test_new_files_move_and_are_never_deleted(kept, tmp_path):
    state = tmp_path / "states/n64/A game's (1).state1"
    state.parent.mkdir(parents=True)
    state.write_text("the player")
    run(kept.keep_files(["/storage/states/n64/A game's (1).state1"], "now"), tmp_path)
    assert (tmp_path / "system/tests-kept/now/states/n64/A game's (1).state1").read_text() == "the player"


def test_a_folder_moves_whole_and_an_empty_one_goes_away(kept, tmp_path):
    full, empty = tmp_path / "saves/snes", tmp_path / "states/snes"
    full.mkdir(parents=True)
    empty.mkdir(parents=True)
    (full / "A.srm").write_text("the player")
    run(kept.keep_folder("/storage/saves/snes", "now") + " ; " + kept.keep_folder("/storage/states/snes", "now"), tmp_path)
    assert (tmp_path / "system/tests-kept/now/saves/snes/A.srm").read_text() == "the player"
    assert not full.exists() and not empty.exists()


def test_no_console_test_removes_from_the_save_folders():
    bad = re.compile(r"rm -r?f? ?[^;\n]*(/storage/(saves|states|\$d|\{d\})|\{(SAVES|STATES)\})|"
                     r"written\(\w+\) - .*\n.*rm -f")
    allowed = {"keyboard_check.py", "tama_check.py"}  # its own named file; aside() copied the folder just before
    for f in DEVICE.glob("*.py"):
        if f.name not in allowed:
            assert not bad.search(f.read_text()), f.name


@pytest.mark.parametrize("name,cls,system", [("n64_bench", "Bench", "n64"), ("tama_speed", "Speed", "tamagotchi")])
def test_what_the_user_saved_during_a_bench_is_kept(kept, tmp_path, name, cls, system):
    """The case that deleted three states on 2026-12-28: a save made while the bench ran."""
    module = importlib.import_module(name)
    bench = object.__new__(getattr(module, cls))
    bench.sh = lambda command: run(command, tmp_path)
    old = tmp_path / f"saves/{system}/A.srm"
    old.parent.mkdir(parents=True)
    old.write_text("before")
    (tmp_path / f"states/{system}").mkdir(parents=True)
    (tmp_path / "system").mkdir()
    bench.aside()
    old.write_text("during")
    (tmp_path / f"states/{system}/B.state1").write_text("during")
    bench.back()
    assert old.read_text() == "before"
    made = {f.name: f.read_text() for f in (tmp_path / "system/tests-kept").rglob("*") if f.is_file()}
    assert made == {"A.srm": "during", "B.state1": "during"}
    assert not (tmp_path / "system" / Path(module.ASIDE).name).exists()
