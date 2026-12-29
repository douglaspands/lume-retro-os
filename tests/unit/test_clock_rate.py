"""The arithmetic of tests/device/clock_rate.py (the rest needs a console)."""
import sys
from pathlib import Path

sys.path.insert(0, str(Path(__file__).resolve().parents[1] / "device"))
from clock_rate import between, mean_mhz, reading  # noqa: E402

STAT = "{pid} (sugov:0) S 2 0 0 0 -1 2129984 0 0 0 0 {u} {s} 0 0 -51 0 1 0 40 0 0"


def test_reading_adds_every_sugov_thread():
    text = "\n".join(["100.50", "2000", STAT.format(pid=70, u=1, s=30), STAT.format(pid=71, u=0, s=4)])
    assert reading(text) == (100.5, 2000, 35)


def test_between_gives_rates():
    a = "\n".join(["100.00", "2000", STAT.format(pid=70, u=0, s=100)])
    b = "\n".join(["110.00", "7000", STAT.format(pid=70, u=0, s=320)])
    assert between(a, b) == (500.0, 22.0)


def test_mean_clock():
    assert mean_mhz("600000 100\n1200000 50", "600000 200\n1200000 150") == 900.0
