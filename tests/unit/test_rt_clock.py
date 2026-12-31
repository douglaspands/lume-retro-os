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


def supply(folder: Path, **files: str) -> None:
    folder.mkdir(parents=True)
    for name, text in files.items():
        (folder / name).write_text(text + "\n")


def run_battery(root: Path, command: str = "") -> str:
    script = rt_clock.BATTERY.replace("@SUPPLIES@", str(root)) + (rt_clock.ALONG.replace("@COMMAND@", command) if command else "")
    # the pipe closes only when the reader is gone too: one left behind makes this time out
    return subprocess.run(["sh", "-c", script], capture_output=True, text=True, timeout=10, check=True).stdout


def test_the_battery_is_read_while_the_command_runs_and_not_after(tmp_path):
    supply(tmp_path / "charger", type="Mains", online="0")
    supply(tmp_path / "gauge", type="Battery", status="Discharging", capacity="71", voltage_avg="3800000", current_avg="-500000")
    status, charge, mw = rt_clock.battery(run_battery(tmp_path, "sleep 2.5 ; echo done"))
    assert (status, charge) == ("Discharging", 71)
    assert mw == pytest.approx([1900.0] * 2)
    assert rt_clock.battery(run_battery(tmp_path))[2] == []


def test_a_battery_on_the_charger_or_too_low_stops_the_run(tmp_path):
    rt_clock.off_the_charger("Discharging", 35, 35)
    for status, charge in (("Charging", 80), ("Not charging", 80), ("Full", 100), ("Discharging", 34)):
        with pytest.raises(RuntimeError, match="must be discharging"):
            rt_clock.off_the_charger(status, charge, 35)
    supply(tmp_path / "charger", type="Mains", online="1")
    with pytest.raises(RuntimeError, match="not read"):
        rt_clock.battery(run_battery(tmp_path))


def test_the_reading_from_before_the_measured_frames_does_not_count():
    assert rt_clock.fresh([9.0, 9.0, 5.0, 5.0, 6.0]) == [5.0, 5.0, 6.0]
    assert rt_clock.fresh([9.0, 9.0]) == [] and rt_clock.fresh([]) == []


def test_a_rounded_number_is_not_a_change_of_the_configuration():
    old = 'video_refresh_rate = "59.021554"\naudio_volume = "0.000000"\nmenu_driver = "rgui"\n'
    assert rt_clock.changed_keys(old, old.replace("59.021554", "59.021553")) == set()
    assert rt_clock.changed_keys(old, old.replace("59.021554", "59.03")) == {"video_refresh_rate"}
    assert rt_clock.changed_keys(old, old.replace("rgui", "ozone").replace("0.000000", "-3.000000")) == {"menu_driver", "audio_volume"}
    assert rt_clock.changed_keys(old, "") == {"video_refresh_rate", "audio_volume", "menu_driver"}


def test_the_power_is_compared_only_when_every_round_has_it():
    rows = [{"value": v, "mhz": 1.0, "fps": 60.0, "longest": 34.0, "short": 0, "mw": p} for v, p in (("image", 1900.0), ("512", 1800.0))]
    assert "battery 1900 -> 1800 mW" in rt_clock.verdict(rows)[0]
    del rows[1]["mw"]
    assert "battery" not in rt_clock.verdict(rows)[0]


def test_a_game_asked_for_has_no_other_in_its_place():
    assert rt_clock.choices(7, [1, 2, 3]) == [7]
    assert rt_clock.choices(0, [2, 5, 6, 8, 9]) == [2, 5, 6, 8]
    assert rt_clock.choices(0, []) == [1]
