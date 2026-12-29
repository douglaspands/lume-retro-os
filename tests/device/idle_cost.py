#!/usr/bin/env python3
"""What the launcher costs while nobody plays, by power profile (gpu-driver-tuning, battery-tracking 8.2).

    .venv/bin/python tests/device/idle_cost.py --console ga36

One key wakes the launcher (menu profile), the console is left alone until the launcher dims (idle
profile), and one more key brings the menu back. One ssh session reads the counters every 10 s: clock
changes, time in each clock, CPU of every process, the profile in force. Nothing is written on the
console and no service is stopped. The sampler's own processes are left out of the table, and shown apart.

The total of /proc/stat is printed next to the sum of the processes: they do not agree (2026-12-29).
"""
from __future__ import annotations

import argparse
import collections
import subprocess
import sys
import threading
import time
from pathlib import Path

REPO = Path(__file__).resolve().parents[2]
sys.path[:0] = [str(REPO / "src"), str(REPO / "tests/device")]
from lume_tool import dev  # noqa: E402
from msx_check import HOSTS  # noqa: E402

FREQ = "/sys/devices/system/cpu/cpufreq"
STEP, KEY_AT, SAMPLES = 10, 245, 31
SAMPLER = (f"echo SELF $$ ; i=0 ; while [ $i -lt {{n}} ] ; do echo @ ; date +%S ; cat /proc/uptime ; "
           "grep '^scenario ' /run/lume/power/state ; "
           f"cat {FREQ}/schedutil/rate_limit_us {FREQ}/policy0/schedutil/rate_limit_us 2>/dev/null | head -n 1 ; "
           f"cat {FREQ}/policy0/stats/total_trans ; echo TIMES ; cat {FREQ}/policy0/stats/time_in_state ; echo STAT ; "
           "head -n 1 /proc/stat ; cat /proc/[0-9]*/stat 2>/dev/null ; i=$((i+1)) ; [ $i -eq {n} ] || sleep {step} ; done")


def sample(block: str) -> dict:
    head, rest = block.split("TIMES\n")
    times, stat = rest.split("STAT\n")
    second, up, scenario, rate, changes = head.strip().splitlines()
    total, *procs = stat.strip().splitlines()
    cpu = [int(x) for x in total.split()[1:]]
    out = {}
    for line in procs:
        pid, rest = line.split(" (", 1)
        name, rest = rest.rsplit(") ", 1)
        f = rest.split()
        out[int(pid)] = (name, int(f[1]), int(f[11]) + int(f[12]))
    return {"second": int(second), "up": float(up.split()[0]), "profile": f"{scenario.split()[1]} {int(rate) // 1000} ms",
            "changes": int(changes), "times": dict(map(int, x.split()) for x in times.split("\n") if x.strip()),
            "busy": sum(cpu[i] for i in (0, 1, 2, 5, 6, 7)), "procs": out}


def window(a: dict, b: dict, me: int) -> dict:
    """The difference of two samples; CPU in ms (100 ticks per second)."""
    mine = {me} | {p for p, (_, parent, _) in b["procs"].items() if parent == me}
    cpu, own = collections.Counter(), 0
    for pid, (name, _, ticks) in b["procs"].items():
        before = a["procs"].get(pid)
        # a kworker changes its name with the work it does: it is still the same thread
        same = before and before[0].split("/")[0] == name.split("/")[0]
        spent = (ticks - (before[2] if same else 0)) * 10
        if pid in mine:
            own += spent
        elif spent > 0:
            cpu["kworker" if name.startswith("kworker") else name] += spent
    wall = b["up"] - a["up"]
    spent = {k: v - a["times"].get(k, 0) for k, v in b["times"].items()}
    return {"profile": a["profile"] if a["profile"] == b["profile"] else "change", "wall": wall,
            "minute": a["second"] + wall >= 60, "changes": b["changes"] - a["changes"], "cpu": cpu, "own": own,
            "busy": (b["busy"] - a["busy"]) * 10, "mhz": sum(k * v for k, v in spent.items()) / (sum(spent.values()) or 1) / 1000}


def table(rows: list[dict]) -> list[str]:
    """One block per profile, each number for 60 s."""
    out = []
    for profile in dict.fromkeys(r["profile"] for r in rows):
        mine = [r for r in rows if r["profile"] == profile]
        wall = sum(r["wall"] for r in mine)
        cpu = sum((r["cpu"] for r in mine), collections.Counter())
        k = 60 / wall
        out.append(f"{profile}: {wall:.0f} s, {sum(r['changes'] for r in mine) / wall:.1f} clock changes/s, mean {sum(r['mhz'] * r['wall'] for r in mine) / wall:.0f} MHz, "
                   f"processes {sum(cpu.values()) * k:.0f} ms per 60 s, /proc/stat {sum(r['busy'] for r in mine) * k:.0f} ms, sampler {sum(r['own'] for r in mine) * k:.0f} ms")
        out.append("   " + ", ".join(f"{n} {v * k:.0f}" for n, v in cpu.most_common(10)))
        for turn in (True, False):
            part = [r for r in mine if r["minute"] == turn]
            if part:
                out.append(f"   windows {'with' if turn else 'without'} the turn of the minute: {len(part)}, lume-ui "
                           + "/".join(str(r["cpu"]["lume-ui"]) for r in part) + " ms")
    return out


def main(argv: list[str] | None = None) -> int:
    ap = argparse.ArgumentParser(description=__doc__.splitlines()[0])
    ap.add_argument("--console", choices=tuple(HOSTS), required=True)
    ap.add_argument("--samples", type=int, default=SAMPLES)
    ap.add_argument("--raw", type=Path, help="keep the raw samples in this file")
    args = ap.parse_args(argv)
    host = HOSTS[args.console]
    look = dev.run_capture(host, "cut -d' ' -f1 /proc/uptime ; pidof retroarch PPSSPPSDL || echo none").split()
    if look[1] != "none":
        raise SystemExit("a game is open: nothing was done")
    print(f"on for {float(look[0]) / 60:.0f} min", flush=True)
    dev.cmd_keys(host, "right,wait:300,left", 80, 80)
    time.sleep(3)
    again = threading.Timer(KEY_AT, lambda: dev.cmd_keys(host, "right,wait:300,left", 80, 80))
    again.daemon = True
    if args.samples * STEP > KEY_AT:
        again.start()
    script = SAMPLER.replace("{n}", str(args.samples)).replace("{step}", str(STEP))
    text = subprocess.run(dev.ssh_argv(host, script), capture_output=True, text=True, timeout=args.samples * STEP + 60).stdout
    if args.raw:
        args.raw.write_text(text)
    first, *blocks = text.split("@\n")
    s = [sample(b) for b in blocks]
    print("\n".join(table([window(a, b, int(first.split()[1])) for a, b in zip(s, s[1:])])))
    return 0


if __name__ == "__main__":
    raise SystemExit(main())
