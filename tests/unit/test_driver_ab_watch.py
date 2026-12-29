"""The clock, cores and verdict of tests/device/driver_ab.py --watch."""
import sys
from pathlib import Path

sys.path.insert(0, str(Path(__file__).resolve().parents[1] / "device"))
import driver_ab  # noqa: E402


def text(low, high, busy, idle, temp, battery):
    return (f"600000 {low}\n1200000 {high}\ncpu0 {busy} 0 0 {idle} 0 0 0 0 0 0\ncpu1 0 0 0 100 0 0 0 0 0 0\n"
            f"TEMP {temp}\nBATTERY {battery}\n")


def test_what_happened_between_two_looks():
    a, b = driver_ab.snap(text(0, 0, 0, 0, 58000, 80)), driver_ab.snap(text(50, 150, 75, 25, 71500, ""))
    seen = driver_ab.between(a, b)
    assert (seen["mhz"], seen["cores"], seen["from"], seen["temp"]) == (1050.0, [75.0, 0.0], 58.0, 71.5)
    assert (a["battery"], seen["battery"]) == (80, None)


def test_the_limits_refuse_a_slower_thread_or_a_lower_clock():
    rows = [{"name": n, "main_ms": ms, "speed": s, "mhz": m} for n, ms, s, m in
            (("A", 18, 86, 1500), ("C", 18.9, 84, 1500), ("M", 20.2, 79, 1500), ("H", 18, 86, 1400), ("A", 18, 86, 1500))]
    calc, memory, hot = driver_ab.judge(rows, 10, 5)
    assert calc.endswith("within the limits") and calc.startswith("C against A: thread +5.0%")
    assert memory.endswith("REFUSED (thread over +10%)")
    assert hot.endswith("REFUSED (clock under -5%)")
