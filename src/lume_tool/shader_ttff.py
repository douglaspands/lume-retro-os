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
  than STALL_MS (a shader compiled in the middle of the game shows up there).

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
# with the record-tgid option every line carries "(tgid)" after comm-tid: a threaded video
# driver submits from another thread of the game's process, so the job is matched by tgid
_FLIP = re.compile(r"-\d+\s+\(\s*(\d+)\)\s+\[\d+\].*?\s(\d+\.\d+): lima_task_submit: .*pipe=pp")
FRAME_EVENT = "lima/lima_task_submit"  # GA36 (lima); the R36S (panfrost) needs its own


class TtffError(Exception):
    pass


def arm_command() -> str:
    """Clear the trace and enable the two events (buffer big enough for a 30 s window)."""
    t = TRACING
    return "; ".join([
        f"echo 0 > {t}/tracing_on", f"echo > {t}/trace", f"echo 4096 > {t}/buffer_size_kb",
        f"echo 1 > {t}/options/record-tgid",
        f"echo 1 > {t}/events/sched/sched_process_exec/enable",
        f"echo 1 > {t}/events/{FRAME_EVENT}/enable",
        f"echo 1 > {t}/tracing_on",
    ])


def read_command() -> str:
    """Stop tracing, print only the two events' lines, then switch the events off again."""
    t = TRACING
    return "; ".join([
        f"echo 0 > {t}/tracing_on",
        f"grep -E 'sched_process_exec|lima_task_submit: .*pipe=pp' {t}/trace",
        f"echo 0 > {t}/events/sched/sched_process_exec/enable",
        f"echo 0 > {t}/events/{FRAME_EVENT}/enable",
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


def parse_trace(text: str) -> Run:
    """The measures of the LAST game binary exec in the trace (the frontend may exec more
    than once; the game is the last one)."""
    execs = [(float(m.group(1)), int(m.group(3))) for m in _EXEC.finditer(text)
             if GAME_BINARY.match(m.group(2))]
    if not execs:
        raise TtffError("no exec of a game binary in the trace")
    start, pid = execs[-1]
    flips = sorted(float(m.group(2)) for m in _FLIP.finditer(text)
                   if int(m.group(1)) == pid and float(m.group(2)) >= start)
    if not flips:
        raise TtffError(f"no fragment job of pid {pid} after its exec")
    first = flips[0]
    window = [f for f in flips if f - first <= WINDOW_S]
    gaps = [(b - a) * 1000.0 for a, b in zip(window, window[1:])]
    return Run(ttff_ms=(first - start) * 1000.0, frames=len(window),
               max_gap_ms=max(gaps) if gaps else 0.0,
               stalls=sum(1 for g in gaps if g > STALL_MS))


@dataclass
class Summary:
    runs: int
    ttff_ms: float
    ttff_spread_ms: float
    frames: float
    max_gap_ms: float
    stalls: float


def summarize(runs: list[Run]) -> Summary:
    if not runs:
        raise TtffError("no run")
    ttff = [r.ttff_ms for r in runs]
    return Summary(runs=len(runs), ttff_ms=statistics.median(ttff),
                   ttff_spread_ms=max(ttff) - min(ttff),
                   frames=statistics.median(r.frames for r in runs),
                   max_gap_ms=statistics.median(r.max_gap_ms for r in runs),
                   stalls=statistics.median(r.stalls for r in runs))


def format_row(system: str, position: int, kind: str, s: Summary) -> str:
    """One aggregated line: positions only, never a game name."""
    return (f"{system} #{position} {kind}: ttff {s.ttff_ms:.0f} ms (spread {s.ttff_spread_ms:.0f}), "
            f"frames in {WINDOW_S:g} s {s.frames:.0f}, max gap {s.max_gap_ms:.0f} ms, "
            f"stalls > {STALL_MS:g} ms {s.stalls:.0f} ({s.runs} runs)")
