"""Time to the first frame with a cold and a warm Mesa shader cache (lume-gpu 4.12).

The pure part of tests/device/shader_cache_ttff.py: the tracefs commands the console runs and
the reading of the trace. A run arms two trace events, `sched:sched_process_exec` (the game's
process starting) and the GPU driver's job submit (`lima:lima_task_submit` with `pipe=pp`, a
fragment job, one per drawn pass, in the context of the thread that submits), opens a game,
waits, and reads the trace back. The DRM vblank-queued event is no marker: the atomic flips
of sun4i-drm never fire it (seen on the GA36, 2026-12-12). From the trace:

- ttff: from the exec of the game's binary to its first fragment job (its first frame drawn);
- frames: fragment jobs of that process in the first WINDOW_S seconds after the first one
  (passes, so a frame drawn in two passes counts twice; the same on both sides);
- max gap and stalls: the longest time between two of those jobs and how many are longer
  than STALL_MS (a shader compiled in the middle of the game shows up there);
- p99 gap: the 99th percentile of the time between two of those jobs (lume-gpu 4.13 reads it
  over the first minute, cold cache against pre-compiled).

Only the binary's path and numbers cross the cable: no game name is in these trace events.
"""
from __future__ import annotations

import re
import statistics
from dataclasses import dataclass

TRACING = "/sys/kernel/tracing"
CACHE_DIR = "/storage/.cache/mesa"  # MESA_SHADER_CACHE_DIR of lume-session (4.12)
WINDOW_S = 10.0
STALL_MS = 50.0
# the game binaries: RetroArch and the PPSSPP standalone (ppsspp-run changes to
# /usr/lib/ppsspp-standalone and execs ./PPSSPPSDL, a relative name in the exec event); not
# the frontend shell scripts of /usr/libexec/lume/frontends/
GAME_BINARY = re.compile(r"^(/usr/bin/retroarch|(\./|/usr/lib/ppsspp-standalone/)PPSSPP\w*)$")

_EXEC = re.compile(r"\s(\d+\.\d+): sched_process_exec: filename=(\S+) pid=(\d+)")


@dataclass(frozen=True)
class Gpu:
    """The trace event of a GPU job of each console. With the record-tgid option every line
    carries "(tgid)" after comm-tid: a threaded video driver submits from another thread of the
    game's process, so the job is matched by tgid. `job` gives (tid, tgid, time, slot key)."""
    event: str      # under events/
    grep: str       # the lines kept when the trace is read
    job: re.Pattern


GPUS = {
    # GA36, lima: one event per job with its pipe; pp is the fragment processor
    "ga36": Gpu("lima/lima_task_submit", "lima_task_submit: .*pipe=pp",
                re.compile(r"-(\d+)\s+\(\s*(\d+)\)\s+\[\d+\].*?\s(\d+\.\d+): "
                           r"lima_task_submit: .*pipe=(pp)")),
    # R36S, panfrost: no driver event, the DRM scheduler's job queue (in the submitter's
    # context); every ring is "pan_js", the slot is told by the fence context, one per open
    # file and slot, allocated in slot order: the lowest of a process is slot 0, JS0, the
    # fragment jobs (drivers/gpu/drm/panfrost/panfrost_job.c)
    "r36s": Gpu("gpu_scheduler/drm_sched_job_queue", "drm_sched_job_queue: .*ring=pan_js",
                re.compile(r"-(\d+)\s+\(\s*(\d+)\)\s+\[\d+\].*?\s(\d+\.\d+): "
                           r"drm_sched_job_queue: dev=\S+ fence=(\d+):\d+, ring=pan_js")),
}
FRAME_EVENT = GPUS["ga36"].event


def fragment_jobs(text: str, board: str = "ga36") -> list[tuple[int, int, float]]:
    """(tid, tgid, time) of every fragment job in the trace, in order."""
    gpu = GPUS[board]
    jobs = [(int(m.group(1)), int(m.group(2)), float(m.group(3)), m.group(4))
            for m in gpu.job.finditer(text)]
    if board == "r36s":
        # per process, its lowest fence context (slot 0 of its first open file)
        lowest: dict[int, int] = {}
        for _, tgid, _, ctx in jobs:
            lowest[tgid] = min(lowest.get(tgid, int(ctx)), int(ctx))
        jobs = [j for j in jobs if int(j[3]) == lowest[j[1]]]
    return [(tid, tgid, t) for tid, tgid, t, _ in jobs]


class TtffError(Exception):
    pass


def arm_command(board: str = "ga36") -> str:
    """Clear the trace and enable the two events (buffer big enough for a 30 s window)."""
    t = TRACING
    return "; ".join([
        f"echo 0 > {t}/tracing_on", f"echo > {t}/trace", f"echo 4096 > {t}/buffer_size_kb",
        f"echo 1 > {t}/options/record-tgid",
        f"echo 1 > {t}/events/sched/sched_process_exec/enable",
        f"echo 1 > {t}/events/{GPUS[board].event}/enable",
        f"echo 1 > {t}/tracing_on",
    ])


def read_command(board: str = "ga36") -> str:
    """Stop tracing, print only the two events' lines, then switch the events off again."""
    t = TRACING
    return "; ".join([
        f"echo 0 > {t}/tracing_on",
        f"grep -E 'sched_process_exec|{GPUS[board].grep}' {t}/trace",
        f"echo 0 > {t}/events/sched/sched_process_exec/enable",
        f"echo 0 > {t}/events/{GPUS[board].event}/enable",
        f"echo 0 > {t}/options/record-tgid",
        f"echo > {t}/trace",
        "true",
    ])


def cold_command() -> str:
    """Empty the Mesa shader cache (the files only; the folder stays for lume-run) and drop
    the page cache, so the cold run reads nothing compiled before."""
    return (f"rm -rf {CACHE_DIR}/* ; sync ; echo 3 > /proc/sys/vm/drop_caches ; true")


def warm_command() -> str:
    """The warm run keeps the shader cache but drops the page cache too: both runs read the
    card, only the cache content differs."""
    return "sync ; echo 3 > /proc/sys/vm/drop_caches ; true"


@dataclass
class Run:
    ttff_ms: float
    frames: int
    max_gap_ms: float
    stalls: int
    p99_gap_ms: float = 0.0   # 99th percentile of the time between two passes (4.13)
    window_s: float = WINDOW_S


def _p99(gaps: list[float]) -> float:
    """Nearest-rank 99th percentile (0 without gaps)."""
    if not gaps:
        return 0.0
    s = sorted(gaps)
    return s[max(0, -(-99 * len(s) // 100) - 1)]


def parse_trace(text: str, board: str = "ga36", window_s: float = WINDOW_S) -> Run:
    """The measures of the LAST game binary exec in the trace (the frontend may exec more
    than once; the game is the last one), over `window_s` seconds from its first frame (the
    pre-compilation of 4.13 reads the first minute: 60)."""
    execs = [(float(m.group(1)), int(m.group(3))) for m in _EXEC.finditer(text)
             if GAME_BINARY.match(m.group(2))]
    if not execs:
        raise TtffError("no exec of a game binary in the trace")
    start, pid = execs[-1]
    flips = sorted(t for _, tgid, t in fragment_jobs(text, board)
                   if tgid == pid and t >= start)
    if not flips:
        raise TtffError(f"no fragment job of pid {pid} after its exec")
    first = flips[0]
    window = [f for f in flips if f - first <= window_s]
    gaps = [(b - a) * 1000.0 for a, b in zip(window, window[1:])]
    return Run(ttff_ms=(first - start) * 1000.0, frames=len(window),
               max_gap_ms=max(gaps) if gaps else 0.0,
               stalls=sum(1 for g in gaps if g > STALL_MS), p99_gap_ms=_p99(gaps),
               window_s=window_s)


@dataclass
class Summary:
    runs: int
    ttff_ms: float
    ttff_spread_ms: float
    frames: float
    max_gap_ms: float
    stalls: float
    p99_gap_ms: float = 0.0
    window_s: float = WINDOW_S


def summarize(runs: list[Run]) -> Summary:
    if not runs:
        raise TtffError("no run")
    ttff = [r.ttff_ms for r in runs]
    return Summary(runs=len(runs), ttff_ms=statistics.median(ttff),
                   ttff_spread_ms=max(ttff) - min(ttff),
                   frames=statistics.median(r.frames for r in runs),
                   max_gap_ms=statistics.median(r.max_gap_ms for r in runs),
                   stalls=statistics.median(r.stalls for r in runs),
                   p99_gap_ms=statistics.median(r.p99_gap_ms for r in runs),
                   window_s=runs[0].window_s)


def format_row(system: str, position: int, kind: str, s: Summary) -> str:
    """One aggregated line: positions only, never a game name."""
    return (f"{system} #{position} {kind}: ttff {s.ttff_ms:.0f} ms (spread {s.ttff_spread_ms:.0f}), "
            f"frames in {s.window_s:g} s {s.frames:.0f}, max gap {s.max_gap_ms:.0f} ms, "
            f"p99 gap {s.p99_gap_ms:.1f} ms, "
            f"stalls > {STALL_MS:g} ms {s.stalls:.0f} ({s.runs} runs)")
