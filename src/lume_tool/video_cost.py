"""CPU cost per frame of the video path of a running game (lume-gpu 4.14).

The pure part of tests/device/video_cost.py. With RetroArch's threaded video (the image's
setting), one thread of the game's process does all the GL work: the upload of the frame the
core drew on the CPU (glTexSubImage, and the tiling the lima/panfrost driver does on the CPU)
and the draw. That thread is found by the trace: it is the one that submits the GPU's fragment
jobs (`lima_task_submit pipe=pp`). Its CPU time over a window divided by the jobs it submitted
is the video cost per frame; the rest of the process (the emulation and the audio) is reported
apart. A core run without threaded video (`video_threaded=false` in retroarch-core.keys, e.g.
pcsx_rearmed) draws from the emulation thread: there the "video thread" is the whole emulator
and the number is no video cost. Only thread ids, tick counts and job counts cross the cable.
"""
from __future__ import annotations

import re
from dataclasses import dataclass

from lume_tool import shader_ttff as st

CLK_TCK = 100  # USER_HZ of the consoles' kernels (ARM)
WINDOW_S = 20.0
# the game binaries' process names (comm): RetroArch and the PPSSPP standalone
GAME_COMMS = ("retroarch", "PPSSPPSDL")

_STAT = re.compile(r"^S([12]) (\d+) (\d+) (\d+) (\d+)$")
_JOB = re.compile(r"-(\d+)\s+\(\s*(\d+)\)\s+\[\d+\].*?\s(\d+\.\d+): lima_task_submit: .*pipe=pp")


class VideoCostError(Exception):
    pass


def _stats(tag: int) -> str:
    # utime and stime are the 12th and 13th fields after the ")" that ends comm
    return ("for p in $(pidof " + " ".join(GAME_COMMS) + "); do for t in /proc/$p/task/*; do "
            f"echo \"S{tag} $p ${{t##*/}} $(sed 's/.*) //' $t/stat | cut -d' ' -f12,13)\"; "
            "done; done")


def measure_command(window: float = WINDOW_S) -> str:
    """One remote script: arm the job trace, sample every thread's CPU ticks, wait, sample
    again, print the fragment job lines, disarm."""
    t = st.TRACING
    return "; ".join([
        f"echo 0 > {t}/tracing_on", f"echo > {t}/trace", f"echo 4096 > {t}/buffer_size_kb",
        f"echo 1 > {t}/options/record-tgid", f"echo 1 > {t}/events/{st.FRAME_EVENT}/enable",
        f"echo 1 > {t}/tracing_on",
        _stats(1),
        f"sleep {window:g}",
        _stats(2),
        f"echo 0 > {t}/tracing_on",
        f"grep -E 'lima_task_submit: .*pipe=pp' {t}/trace",
        f"echo 0 > {t}/events/{st.FRAME_EVENT}/enable", f"echo 0 > {t}/options/record-tgid",
        f"echo > {t}/trace",
        "true",
    ])


@dataclass
class Cost:
    frames: int               # fragment jobs of the GL thread in the window
    fps: float
    video_ms: float           # CPU of the GL thread per frame
    rest_ms: float            # CPU of the other threads of the process per frame
    video_share: float        # video CPU over the whole process CPU


def parse(text: str, window: float = WINDOW_S) -> Cost:
    s1: dict[tuple[int, int], int] = {}
    s2: dict[tuple[int, int], int] = {}
    for line in text.splitlines():
        m = _STAT.match(line.strip())
        if m:
            ticks = int(m.group(4)) + int(m.group(5))
            (s1 if m.group(1) == "1" else s2)[(int(m.group(2)), int(m.group(3)))] = ticks
    jobs: dict[tuple[int, int], int] = {}
    for m in _JOB.finditer(text):
        key = (int(m.group(2)), int(m.group(1)))  # (tgid, tid)
        jobs[key] = jobs.get(key, 0) + 1
    if not jobs:
        raise VideoCostError("no fragment job in the window")
    (tgid, tid), frames = max(jobs.items(), key=lambda kv: kv[1])
    if (tgid, tid) not in s1 or (tgid, tid) not in s2:
        raise VideoCostError(f"no CPU sample of the GL thread {tid}")
    ms = 1000.0 / CLK_TCK
    video = (s2[(tgid, tid)] - s1[(tgid, tid)]) * ms
    rest = sum(s2[k] - s1[k] for k in s2 if k in s1 and k[0] == tgid and k[1] != tid) * ms
    total = video + rest
    return Cost(frames=frames, fps=frames / window, video_ms=video / frames,
                rest_ms=rest / frames, video_share=video / total if total else 0.0)


def format_row(system: str, position: int, c: Cost) -> str:
    """Positions only, never a game name."""
    return (f"{system} #{position}: {c.fps:.1f} passes/s, video thread {c.video_ms:.2f} ms CPU "
            f"per pass ({c.video_share:.0%} of the process), rest {c.rest_ms:.2f} ms")
