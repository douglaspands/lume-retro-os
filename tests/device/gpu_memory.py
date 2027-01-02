#!/usr/bin/env python3
"""The GPU memory each program holds on a console, in the launcher and with a game open
(gpu-driver-tuning 6.4). It reads the drm keys of fdinfo: the resident memory of a client is what it
uses plus what its driver keeps for reuse, so it is an upper limit of the second.

    .venv/bin/python tests/device/gpu_memory.py --console ga36 --systems snes megadrive n64 psp

Only a game with no save and no state is opened; a system where every game has one is skipped. The
game lists go back in the end. No game is named: games are positions in the launcher's list.
"""
from __future__ import annotations

import argparse
import re
import sys
import time
from pathlib import Path

sys.path.insert(0, str(Path(__file__).resolve().parent))
from msx_check import HOSTS  # noqa: E402
from picture_check import PictureCheck, untouched  # noqa: E402
from quiet import Around  # noqa: E402

# one line per descriptor: program, pid, client, resident KiB, shared KiB
READ = ("for f in $(grep -lE 'drm-driver:.*(lima|panfrost)' /proc/[0-9]*/fdinfo/* 2>/dev/null) ; do "
        "p=${f#/proc/} ; p=${p%%/*} ; "
        "awk -v c=\"$(cat /proc/$p/comm 2>/dev/null)\" -v p=$p '"
        "/^drm-client-id:/ {i=$2} /^drm-resident-memory:/ {r=$2} /^drm-shared-memory:/ {s=$2} "
        "END {print \"GPU\", p, i, r+0, s+0, c}' $f 2>/dev/null ; done ; "
        "awk '/^MemAvailable:/ {print \"AVAILABLE\", $2}' /proc/meminfo")
LINE = re.compile(r"^GPU (\d+) (\d+) (\d+) (\d+) (.+)$", re.M)


def parse(text: str) -> dict[str, tuple[int, int]]:
    """Program -> (resident, shared) in KiB; a client with several descriptors counts once."""
    clients = {(m[1], m[2]): (m[5], int(m[3]), int(m[4])) for m in LINE.finditer(text)}
    out: dict[str, tuple[int, int]] = {}
    for name, resident, shared in clients.values():
        a, b = out.get(name, (0, 0))
        out[name] = (a + resident, b + shared)
    return out


def available(text: str) -> int:
    m = re.search(r"^AVAILABLE (\d+)$", text, re.M)
    return int(m[1]) if m else 0


def sample(check, seconds: float, every: float = 1.0,
           series: list[int] | None = None) -> tuple[dict[str, tuple[int, int]], int, int]:
    """The peak of each program, the peak of the sum and the least memory available, in KiB.
    `series` gets the largest program of each reading: what the driver only keeps goes down."""
    peak: dict[str, tuple[int, int]] = {}
    total, least = 0, 1 << 40
    end = time.monotonic() + seconds
    while time.monotonic() < end:
        text = check.sh(READ)
        now = parse(text)
        for name, (resident, shared) in now.items():
            if resident >= peak.get(name, (0, 0))[0]:
                peak[name] = (resident, shared)
        if series is not None:
            series.append(max((r for r, _ in now.values()), default=0))
        total = max(total, sum(r for r, _ in now.values()))
        least = min(least, available(text) or least)
        time.sleep(every)
    return peak, total, least


def show(what: str, result: tuple[dict[str, tuple[int, int]], int, int]) -> None:
    peak, total, least = result
    rows = ", ".join(f"{n} {r / 1024:.1f} MB ({s / 1024:.1f} shared)" for n, (r, s) in sorted(peak.items()) if r)
    print(f"{what}: {rows or 'no program'}; sum {total / 1024:.1f} MB; available {least / 1024:.0f} MB", flush=True)


def main(argv: list[str] | None = None) -> int:
    ap = argparse.ArgumentParser(description=__doc__.splitlines()[0])
    ap.add_argument("--console", choices=tuple(HOSTS), required=True)
    ap.add_argument("--systems", nargs="*", default=[])
    ap.add_argument("--seconds", type=float, default=40)
    args = ap.parse_args(argv)
    PictureCheck.systems = tuple(args.systems)
    c = PictureCheck(args.console, HOSTS[args.console], None)
    if c.running():
        raise SystemExit(f"{args.console}: a game is open: nothing was done")
    around = Around(c.sh, lambda x: c.dev.ssh_argv(c.host, x), args.console)
    show("launcher", sample(c, 6))
    try:
        for system in args.systems:
            positions = untouched(c.games(system), c.before[system])
            if not positions:
                print(f"SKIP {system}: no game, or every game has a save", flush=True)
                continue
            c.driver.open(system, positions[0])
            if not c.until(c.running, 40):
                print(f"FAIL {system}: the game did not open", flush=True)
                continue
            series: list[int] = []
            show(f"{system} #{positions[0]}", sample(c, args.seconds, series=series))
            print("   over time, MB: " + " ".join(f"{v / 1024:.0f}" for v in series), flush=True)
            if not c.close():
                raise SystemExit(f"{system}: the game did not close")
    finally:
        c.clean()
        around.end(c.running())
    show("launcher after", sample(c, 6))
    same = all(c.written(s) == c.before[s] for s in args.systems)
    print("same list of save files" if same else "THE LIST OF SAVE FILES CHANGED")
    return 0


if __name__ == "__main__":
    raise SystemExit(main())
