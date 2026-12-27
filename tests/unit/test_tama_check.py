"""tests/device/tama_check.py (tamagotchi-core 4.3): what it reads from the frontend log."""
import sys
from pathlib import Path

REPO_ROOT = Path(__file__).resolve().parents[2]
sys.path.insert(0, str(REPO_ROOT / "tests/device"))

import tama_check  # noqa: E402

LINES = ["[tamalibretro] keep: the pet is back from the save", "[tamalibretro] clock: 3612 s to catch up",
         "lume-run: loading: the time away after 2500 ms, 1800 ms to go", "[tamalibretro] clock: 1920 ms before the first frame"]


def test_the_absence_and_its_cost_are_read_from_the_log():
    assert (tama_check.caught_up(LINES), tama_check.opening_ms(LINES)) == (3612, 1920)
    assert (tama_check.caught_up(LINES[:1]), tama_check.opening_ms(LINES[:1])) == (None, None)


def test_the_lines_are_the_ones_the_core_and_lume_run_write():
    core = "".join(p.read_text() for p in (REPO_ROOT / "aports/libretro-tamalibretro").glob("*.patch"))
    for text in ("the pet is back from the save", "s to catch up", "ms before the first frame", "the pet is on time",
                 "it was wrong: the pet is back to before it"):
        assert text in core, text
    assert '"loading: first frame after {} ms"' in (REPO_ROOT / "lume/lume-run/src/loading.rs").read_text()
