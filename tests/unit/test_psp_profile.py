"""The parts of tests/device/psp_profile.py that need no console."""
from __future__ import annotations

import sys
from pathlib import Path

import pytest

sys.path.insert(0, str(Path(__file__).resolve().parents[1] / "device"))
import psp_profile as pp  # noqa: E402


def _run(t: float, ctx: int, seq: int) -> str:
    return f"  a-1 [000] ..... {t:.6f}: drm_sched_job_run: dev=x, fence={ctx}:{seq}, ring=js1\n"


def _done(t: float, ctx: int, seq: int) -> str:
    return f"  a-1 [000] ..... {t:.6f}: drm_sched_job_done: fence={ctx}:{seq} signaled\n"


def test_a_slot_is_busy_from_the_start_of_a_job_to_its_end():
    trace = _run(1.0, 7, 1) + _done(1.5, 7, 1) + _run(2.0, 7, 2) + _done(2.25, 7, 2)
    slot = pp.slot_times(trace)["7"]
    assert slot["jobs"] == 2
    assert slot["busy"] == pytest.approx(0.75)
    assert (slot["first"], slot["last"]) == (1.0, 2.25)


def test_a_queued_job_starts_when_the_one_before_it_ends():
    # both handed over at once: the second one waits for the slot, its wait is not work
    trace = _run(1.0, 7, 1) + _run(1.1, 7, 2) + _done(2.0, 7, 1) + _done(3.0, 7, 2)
    assert pp.slot_times(trace)["7"]["busy"] == pytest.approx(2.0)


def test_slots_are_apart_and_a_job_without_a_start_is_left_out():
    trace = _done(0.5, 7, 0) + _run(1.0, 7, 1) + _run(1.0, 8, 1) + _done(1.2, 8, 1) + _done(1.4, 7, 1)
    slots = pp.slot_times(trace)
    assert {c: s["jobs"] for c, s in slots.items()} == {"7": 1, "8": 1}


def test_the_share_of_a_core_of_each_thread():
    tck = pp.pb.CLK_TCK
    a = {"uptime": 10.0, "threads": {"EmuThread": 100, "idle": 5}}
    b = {"uptime": 20.0, "threads": {"EmuThread": 100 + 5 * tck, "idle": 5, "new": tck}}
    assert pp.threads_between(a, b) == {"EmuThread": 50.0, "new": 10.0}


def test_a_recording_older_than_the_test_is_never_removed():
    """The player's own recordings live in the same folder."""
    text = Path(pp.__file__).read_text()
    for line in text.splitlines():
        if "find {DUMPS}" in line:
            assert "-newer {STATE_COPY}/s1.ppst" in line, line
