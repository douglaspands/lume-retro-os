"""lume_tool.button_read: the interval and cost of the readings, and the buttons that arrive."""
import struct
import subprocess

import pytest

from lume_tool import button_read as br


def test_the_script_is_valid_shell_and_always_removes_the_trace():
    s = br.script(10)
    assert subprocess.run(["sh", "-n"], input=s, text=True).returncode == 0
    assert s.index("trap off EXIT") < s.index("echo 1 >") and "sleep 10" in s


def test_a_timer_is_read_with_its_cost():
    text = "mhz 1200\nlost 0\n"
    for i in range(5):
        t = 100 + i * 0.010
        text += (f"  <idle>-0  [002]  {t:.6f}: hrtimer_expire_entry: hrtimer=b98419bb function=gamepad_poll now=1\n"
                 f"  <idle>-0  [002]  {t + 0.000001:.6f}: hrtimer_expire_entry: hrtimer=aaaa1111 function=tick_nohz_handler now=1\n"
                 f"  <idle>-0  [002]  {t + 0.000015:.6f}: hrtimer_expire_exit: hrtimer=b98419bb\n")
    r = br.parse(text)
    assert r.how == "timer" and len(r.gaps_ms) == 4 and len(r.cost_us) == 5
    assert r.gaps_ms[-1] == pytest.approx(10, abs=.01) and r.cost_us[0] == pytest.approx(15, abs=.1)
    assert "every 10.0 ms" in br.report(r) and "0.15% of a core" in br.report(r)


@pytest.mark.parametrize("name", br.READERS)
def test_a_work_is_read_too(name):
    text = "".join(f" kworker/3:2-28917   [003]  {48826.86 + i * .03:.6f}: workqueue_execute_start: work struct 89be0210: function {name}\n"
                   f" kworker/3:2-28917   [003]  {48826.86 + i * .03 + 5e-5:.6f}: workqueue_execute_end: work struct 89be0210: function {name}\n"
                   for i in range(3))
    r = br.parse(text)
    assert r.how == "work" and len(r.cost_us) == 3 and r.gaps_ms[0] == pytest.approx(30, abs=.01)


def test_errors_and_an_empty_window():
    with pytest.raises(ValueError, match="no event"):
        br.parse("error no event timer/x\n")
    assert "nobody read" in br.report(br.parse("mhz 600\n"))
    assert "LOST" in br.report(br.Reads("timer", [10.0], [], 3, 600))


@pytest.mark.parametrize("bits,form", [(32, "<IIHHi"), (64, "<QQHHi")])
def test_presses(bits, form):
    def ev(at, code, value, kind=1):
        return struct.pack(form, int(at), round(at % 1 * 1e6), kind, code, value)
    p = br.Presses(bits)
    data = ev(1, 0x130, 1) + ev(1, 0, 0, 0) + ev(1.030, 0x130, 0) + ev(1.050, 0x130, 1) + ev(1.2, 0x130, 0) + ev(2, 0x220, 1) + ev(2.1, 0x220, 0)
    assert p.feed(data[:20]) + p.feed(data[20:]) == ["A", "A", "Up"]      # an event cut in two is put together
    assert p.count == {"A": 2, "Up": 1} and p.doubled == {"A": 1}
    assert [t[0] for t in p.taps] == ["A", "A", "Up"] and p.taps[0][2] == pytest.approx(30, abs=.1)
    assert "A: 2 presses, shortest 30 ms, half 150 ms" in p.report()
    assert "B" in p.missing() and "A" not in p.missing() and "DOUBLED 1" in p.report()
