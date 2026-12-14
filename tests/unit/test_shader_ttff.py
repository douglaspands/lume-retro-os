"""lume_tool.shader_ttff: the trace reading of the cold/warm shader cache measure (4.12)."""
import subprocess

import pytest

from lume_tool import shader_ttff as st


def _exec(ts, path, pid, comm="sh"):
    return (f"   {comm}-{pid}    (  {pid}) [001] .....  {ts:.6f}: sched_process_exec: "
            f"filename={path} pid={pid} old_pid={pid}")


def _flip(ts, pid, comm="retroarch", pipe="pp"):
    # the video thread (tid pid+3) submits for the process (tgid pid)
    return (f"   {comm}-{pid + 3}    ({pid:>7}) [000] .....  {ts:.6f}: lima_task_submit: "
            f"context=599 seqno=1105 pipe={pipe}")


def _queue(ts, pid, ctx, comm="PPSSPPSDL"):
    # panfrost on the R36S: the DRM scheduler's job queue, every ring "pan_js", the slot by the
    # fence context (format of drivers/gpu/drm/scheduler/gpu_scheduler_trace.h, 6.18)
    return (f"   {comm}-{pid + 3}    ({pid:>7}) [000] .....  {ts:.6f}: drm_sched_job_queue: "
            f"dev=ff400000.gpu, fence={ctx}:57, ring=pan_js, job count:0, hw job count:1, "
            f"client_id:4")


def test_panfrost_fragment_jobs_are_the_lowest_fence_context_of_the_process():
    """R36S: JS0 (fragment) is the first context a process's file allocates; another process
    (the launcher) has its own lower contexts and does not count."""
    lines = [_exec(1.0, "./PPSSPPSDL", 10),
             _queue(1.2, 5, 3, "lume-ui"),            # another process, lower contexts
             _queue(1.5, 10, 21), _queue(1.49, 10, 22),
             _queue(1.6, 10, 21), _queue(1.59, 10, 22),
             _queue(13.0, 10, 21)]
    run = st.parse_trace("\n".join(lines), "r36s")
    assert round(run.ttff_ms) == 500 and run.frames == 2 and round(run.max_gap_ms) == 100
    assert [j[2] for j in st.fragment_jobs("\n".join(lines), "r36s")] == [1.2, 1.5, 1.6, 13.0]
    # the GA36 reading does not see these lines
    with pytest.raises(st.TtffError, match="fragment job"):
        st.parse_trace("\n".join(lines))


@pytest.mark.parametrize("board", ["ga36", "r36s"])
def test_board_commands_are_valid_sh_and_name_their_event(board):
    for cmd in (st.arm_command(board), st.read_command(board)):
        assert subprocess.run(["sh", "-n", "-c", cmd]).returncode == 0
        assert st.GPUS[board].event in cmd


def test_only_fragment_jobs_count():
    lines = [_exec(1.0, "/usr/bin/retroarch", 10), _flip(1.4, 10, pipe="gp"),
             _flip(1.5, 10), _flip(1.6, 10, pipe="gp"), _flip(1.52, 10)]
    run = st.parse_trace("\n".join(lines))
    assert round(run.ttff_ms) == 500 and run.frames == 2


def test_ttff_frames_and_stalls_of_the_game_process():
    lines = [
        _exec(100.0, "/usr/libexec/lume/frontends/retroarch", 50),   # the frontend script
        _flip(100.2, 40, "lume-ui"),                                   # another process
        _exec(100.5, "/usr/bin/retroarch", 51),
        _flip(101.7, 51),                                              # first frame: 1200 ms
        *[_flip(101.7 + i / 60, 51) for i in range(1, 60)],
        _flip(102.8, 51),                                              # a 117 ms stall
        _flip(112.0, 51),                                              # past the 10 s window
    ]
    run = st.parse_trace("\n".join(lines))
    assert round(run.ttff_ms) == 1200
    assert run.frames == 61
    assert 110 < run.max_gap_ms < 120 and run.stalls == 1


def test_p99_gap_over_a_longer_window():
    """4.13: the first minute, and the 99th percentile of the time between two passes."""
    lines = [_exec(100.0, "/usr/bin/retroarch", 51), _flip(101.0, 51),
             *[_flip(101.0 + i * 0.02, 51) for i in range(1, 100)],   # 20 ms passes
             _flip(103.5, 51),                                        # a 520 ms stall
             _flip(130.0, 51)]                                         # past 10 s, inside 60 s
    short = st.parse_trace("\n".join(lines))
    assert short.window_s == 10 and short.frames == 101
    minute = st.parse_trace("\n".join(lines), window_s=60)
    assert minute.frames == 102 and minute.window_s == 60
    # 101 gaps: 99 of 20 ms, then 520 ms and 26.5 s; the nearest-rank p99 is the 100th
    assert round(minute.p99_gap_ms) == 520
    assert st._p99([]) == 0.0 and st._p99([5.0]) == 5.0
    assert round(st._p99([float(i) for i in range(1, 101)])) == 99
    s = st.summarize([minute])
    row = st.format_row("n64", 1, "precompiled", s)
    assert "frames in 60 s 102" in row and "p99 gap 520.0 ms" in row


def test_the_last_exec_is_the_game_and_ppsspp_counts():
    lines = [_exec(1.0, "/usr/bin/retroarch", 10), _flip(1.5, 10),
             _exec(5.0, "./PPSSPPSDL", 20),   # ppsspp-run: cd to the app, exec ./PPSSPPSDL
             _flip(5.25, 20, "PPSSPPSDL"),
             _flip(5.30, 20, "PPSSPPSDL")]
    run = st.parse_trace("\n".join(lines))
    assert round(run.ttff_ms) == 250 and run.frames == 2 and run.stalls == 0


def test_missing_exec_or_flip_is_an_error():
    with pytest.raises(st.TtffError, match="exec"):
        st.parse_trace(_flip(1.0, 10))
    with pytest.raises(st.TtffError, match="fragment job"):
        st.parse_trace("\n".join([_exec(1.0, "/usr/bin/retroarch", 10), _flip(2.0, 11)]))


def test_summary_and_row_have_no_names():
    runs = [st.Run(1000, 600, 40, 0), st.Run(1200, 590, 80, 2), st.Run(1100, 598, 60, 1)]
    s = st.summarize(runs)
    assert s.ttff_ms == 1100 and s.ttff_spread_ms == 200 and s.stalls == 1
    row = st.format_row("n64", 1, "cold", s)
    assert row.startswith("n64 #1 cold: ttff 1100 ms") and "/" not in row


@pytest.mark.parametrize("cmd", [st.arm_command(), st.read_command(), st.cold_command(),
                                 st.warm_command()])
def test_commands_are_valid_posix_sh(cmd):
    assert subprocess.run(["sh", "-n", "-c", cmd]).returncode == 0


def test_cold_only_empties_the_cache_folder():
    cmd = st.cold_command()
    assert f"rm -rf {st.CACHE_DIR}/*" in cmd and cmd.count("rm ") == 1
    assert "rm" not in st.warm_command()
