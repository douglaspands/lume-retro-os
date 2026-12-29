"""The idle cost bench reads its samples right (tests/device/idle_cost.py)."""
import sys
from pathlib import Path

sys.path.insert(0, str(Path(__file__).resolve().parents[1] / "device"))
import idle_cost  # noqa: E402


def block(second, up, scenario, rate, changes, low, high, busy, procs):
    stat = "\n".join(f"{p} ({n}) S {parent} 0 0 0 -1 0 0 0 0 0 {t} 0 0 0 20 0 1 0 5 0 0" for p, n, parent, t in procs)
    return (f"{second:02d}\n{up} 0\nscenario {scenario}\n{rate}\n{changes}\nTIMES\n120000 {low}\n1200000 {high}\n"
            f"STAT\ncpu  {busy} 0 0 999 0 0 0 0\n{stat}\n")


def test_a_window_counts_cpu_changes_and_leaves_the_sampler_out():
    a = idle_cost.sample(block(55, 100.0, "menu", 100000, 10, 0, 0, 0, [(7, "sugov:0", 2, 5), (9, "sh", 1, 0), (11, "a) b", 1, 3)]))
    b = idle_cost.sample(block(5, 110.0, "menu", 100000, 60, 900, 100, 30, [(7, "sugov:0", 2, 15), (9, "sh", 1, 2), (12, "cat", 9, 1), (11, "a) b", 1, 4)]))
    w = idle_cost.window(a, b, 9)
    assert (w["profile"], w["changes"], w["minute"], w["own"], w["busy"]) == ("menu 100 ms", 50, True, 30, 300)
    assert w["cpu"] == {"sugov:0": 100, "a) b": 10}
    assert round(w["mhz"]) == 228


def test_a_window_across_two_profiles_is_told_apart():
    a = idle_cost.sample(block(10, 0.0, "menu", 100000, 0, 0, 0, 0, [(3, "lume-ui", 1, 0)]))
    b = idle_cost.sample(block(20, 10.0, "idle", 200000, 10, 1, 0, 0, [(3, "lume-ui", 1, 1)]))
    c = idle_cost.sample(block(30, 20.0, "idle", 200000, 30, 2, 0, 0, [(3, "lume-ui", 1, 2)]))
    lines = idle_cost.table([idle_cost.window(a, b, 0), idle_cost.window(b, c, 0)])
    assert lines[0].startswith("change: 10 s, 1.0 clock changes/s")
    assert any(x.startswith("idle 200 ms: 10 s, 2.0 clock changes/s") for x in lines)
    assert "   windows without the turn of the minute: 1, lume-ui 10 ms" in lines


def test_a_kworker_that_changed_its_name_is_the_same_thread():
    a = idle_cost.sample(block(10, 0.0, "menu", 100000, 0, 0, 0, 0, [(5, "kworker/0:1-events", 2, 5000)]))
    b = idle_cost.sample(block(20, 10.0, "menu", 100000, 0, 0, 0, 0, [(5, "kworker/0:1", 2, 5003)]))
    assert idle_cost.window(a, b, 0)["cpu"] == {"kworker": 30}
