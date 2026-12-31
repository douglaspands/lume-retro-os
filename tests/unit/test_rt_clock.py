"""The readings of tests/device/rt_clock.py: wakes of the real-time threads and the comparison of the rounds."""
import subprocess
import sys
from pathlib import Path

import pytest

sys.path.insert(0, str(Path(__file__).resolve().parents[1] / "device"))
import rt_clock  # noqa: E402

TEXT = """lost 0
lost 2
          <idle>-0       [001] d.h2.  100.000100: sched_waking: comm=irq/45-panfrost pid=91 prio=49 target_cpu=001
          <idle>-0       [001] d..2.  100.000130: sched_switch: prev_comm=swapper/1 prev_pid=0 prev_prio=120 prev_state=R ==> next_comm=irq/45-panfrost next_pid=91 next_prio=49
       retroarch-700     [002] d.h2.  100.010000: sched_waking: comm=irq/45-panfrost pid=91 prio=49 target_cpu=001
       retroarch-700     [002] d.h2.  100.010050: sched_waking: comm=irq/45-panfrost pid=91 prio=49 target_cpu=001
          <idle>-0       [001] d..2.  100.010090: sched_switch: prev_comm=swapper/1 prev_pid=0 prev_prio=120 prev_state=R ==> next_comm=irq/45-panfrost next_pid=91 next_prio=49
          <idle>-0       [003] d..2.  100.020000: sched_switch: prev_comm=swapper/3 prev_pid=0 prev_prio=120 prev_state=R ==> next_comm=migration/3 next_pid=30 next_prio=0
"""


def test_a_wait_goes_from_the_first_wake_to_the_start():
    found, lost = rt_clock.waits(TEXT)
    assert list(found) == ["irq/panfrost"]            # migration/3 ran with no wake in the trace
    assert found["irq/panfrost"] == pytest.approx([30.0, 90.0], abs=0.1)
    assert lost == 2


def test_no_trace_is_an_error_and_no_thread_is_said():
    with pytest.raises(RuntimeError, match="no trace"):
        rt_clock.waits("error no trace in this kernel, or another reading is on")
    assert rt_clock.waits_text({}, 8) == "no real-time thread woke"


def test_rounds_are_compared_by_their_means():
    rows = [{"value": v, "mhz": m, "fps": 60.0, "longest": 34.0, "short": s}
            for v, m, s in (("image", 1200, 0), ("0", 800, 1), ("0", 900, 0), ("image", 1220, 0))]
    (line,) = rt_clock.verdict(rows)
    assert "clock 1210 -> 850 MHz" in line and "sound failures 0.0 -> 0.5" in line
    assert rt_clock.verdict(rows[1:3]) == []           # nothing to compare with


def test_the_trace_script_is_good_shell():
    script = rt_clock.TRACE.replace("@SECONDS@", "8")
    assert "@" not in script
    assert subprocess.run(["sh", "-n"], input=script, text=True, check=False).returncode == 0


def test_a_game_asked_for_has_no_other_in_its_place():
    assert rt_clock.choices(7, [1, 2, 3]) == [7]
    assert rt_clock.choices(0, [2, 5, 6, 8, 9]) == [2, 5, 6, 8]
    assert rt_clock.choices(0, []) == [1]
