"""lume_tool.video_cost: the CPU cost per frame of the video thread (lume-gpu 4.14)."""
import subprocess

import pytest

from lume_tool import video_cost as vc


def _job(ts, tid, tgid, pipe="pp"):
    return (f"   retroarch-{tid}    ({tgid:>7}) [000] .....  {ts:.6f}: lima_task_submit: "
            f"context=599 seqno=1 pipe={pipe}")


def test_the_gl_thread_is_the_one_that_submits_and_its_cost_per_frame():
    lines = ["S1 100 100 500 20", "S1 100 103 1000 100", "S1 100 104 10 0",
             "S1 90 90 5 5",                                  # the frontend script process
             *[_job(10 + i / 60, 103, 100) for i in range(1200)],
             *[_job(10 + i / 60, 103, 100, "gp") for i in range(1200)],
             "S2 100 100 2500 120", "S2 100 103 1400 140", "S2 100 104 30 0",
             "S2 90 90 5 5"]
    c = vc.parse("\n".join(lines), window=20.0)
    assert c.frames == 1200 and c.fps == 60.0
    # GL thread: 440 ticks = 4400 ms over 1200 frames; rest: 2100 + 20 ticks = 21200 ms
    assert round(c.video_ms, 3) == round(4400 / 1200, 3)
    assert round(c.rest_ms, 3) == round(21200 / 1200, 3)
    assert round(c.video_share, 3) == round(4400 / 25600, 3)
    row = vc.format_row("gba", 1, c)
    assert row.startswith("gba #1: 60.0 passes/s") and "/" not in row.split("passes/s")[1]


def test_panfrost_gl_thread_and_its_fragment_jobs():
    """R36S: the job queue events of the scheduler, fragment = the process's lowest context."""
    def q(ts, tid, tgid, ctx):
        return (f"   retroarch-{tid}    ({tgid:>7}) [000] .....  {ts:.6f}: drm_sched_job_queue: "
                f"dev=ff400000.gpu, fence={ctx}:1, ring=pan_js, job count:0, hw job count:1, "
                f"client_id:3")
    lines = ["S1 100 100 500 20", "S1 100 103 1000 100",
             *[q(10 + i / 60, 103, 100, 41) for i in range(1200)],
             *[q(10 + i / 60, 103, 100, 42) for i in range(1200)],
             "S2 100 100 2500 120", "S2 100 103 1400 140"]
    c = vc.parse("\n".join(lines), window=20.0, board="r36s")
    assert c.frames == 1200 and c.fps == 60.0
    assert subprocess.run(["sh", "-n", "-c", vc.measure_command(5, "r36s")]).returncode == 0
    assert "gpu_scheduler/drm_sched_job_queue" in vc.measure_command(5, "r36s")


def test_errors_without_jobs_or_samples():
    with pytest.raises(vc.VideoCostError, match="fragment job"):
        vc.parse("S1 1 1 0 0\nS2 1 1 1 1")
    with pytest.raises(vc.VideoCostError, match="CPU sample"):
        vc.parse(_job(1.0, 7, 5))


def test_measure_command_is_valid_sh():
    assert subprocess.run(["sh", "-n", "-c", vc.measure_command(5)]).returncode == 0
