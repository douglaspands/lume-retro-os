#!/usr/bin/env python3
"""How often the CPU changes its clock in the launcher and in light games, and what a longer wait
between changes (schedutil's rate_limit_us) saves (gpu-driver-tuning 8.5, P-159).

    .venv/bin/python tests/device/clock_rate.py --console r36s --tools cache/tmp/gpu-driver/bin-r36s \\
        --systems snes gba --rates image,2000,2000,image

For each window: clock changes per second, CPU of the kernel's clock thread (sugov) and of the
emulator, frames per second, pictures by number of refreshes and sound failures. `image` is the
value the system left. Only the running system is changed, and the value goes back in the end.
Saves and states of the games under test go to a folder in RAM: the user's are not touched.
Games are positions in the launcher's list: no name is printed.
"""
from __future__ import annotations

import argparse
import re
import time
from pathlib import Path

from driver_ab import REPO, RETROARCH, WORK, DriverBench, start_script
import kept_saves
from lume_tool import dev
from msx_check import HOSTS
from n64_bench import parse
from picture_check import untouched
from quiet import Around

RATE = "/sys/devices/system/cpu/cpufreq/schedutil/rate_limit_us"
TIMES = "/sys/devices/system/cpu/cpufreq/policy0/stats/time_in_state"
SAMPLE = ("cut -d' ' -f1 /proc/uptime ; cat /sys/devices/system/cpu/cpufreq/policy0/stats/total_trans ; "
          "for p in /proc/[0-9]*/comm ; do read n < $p ; case $n in sugov*) cat ${p%comm}stat ;; esac ; done")


def reading(text: str) -> tuple[float, int, int]:
    """(uptime, clock changes so far, CPU ticks of the sugov threads)."""
    up, changes, *stats = text.splitlines()
    ticks = sum(sum(map(int, s.rsplit(")", 1)[1].split()[11:13])) for s in stats)
    return float(up), int(changes), ticks


def between(a: str, b: str) -> tuple[float, float]:
    """(clock changes per second, % of a core of the sugov threads)."""
    (t0, c0, k0), (t1, c1, k1) = reading(a), reading(b)
    return (c1 - c0) / (t1 - t0), (k1 - k0) / (t1 - t0)      # 100 ticks per second: ticks/s is %


def mean_mhz(a: str, b: str) -> float:
    """The mean clock between two readings of time_in_state (kHz and time in each)."""
    before = dict(map(int, x.split()) for x in a.splitlines())
    spent = {k: v - before.get(k, 0) for k, v in (map(int, x.split()) for x in b.splitlines())}
    return sum(k * v for k, v in spent.items()) / (sum(spent.values()) or 1) / 1000


def main(argv: list[str] | None = None) -> int:
    ap = argparse.ArgumentParser(description=__doc__.splitlines()[0])
    ap.add_argument("--console", choices=tuple(HOSTS), required=True)
    ap.add_argument("--tools", type=Path, required=True)
    ap.add_argument("--systems", nargs="+", required=True, metavar="SYSTEM[:POSITION]")
    ap.add_argument("--rates", default="image,2000,2000,image")
    ap.add_argument("--frames", type=int, default=1200)
    ap.add_argument("--delay", type=int, default=0, metavar="N", help="time N openings of RetroArch's menu")
    ap.add_argument("--cool", type=float, default=60.0)
    args = ap.parse_args(argv)
    games_asked = [(x.split(":") + ["0"])[:2] for x in args.systems]
    positions = {s for s, _ in games_asked}
    DriverBench.systems = tuple(positions)
    c = DriverBench(args.console, HOSTS[args.console], None)
    if c.running():
        raise SystemExit(f"{args.console}: a game is open: nothing was done")
    if c.sh(f"[ -e {WORK} ] && echo yes || true").strip():
        raise SystemExit(f"{args.console}: another run left files: use driver_ab.py --recover first")
    around = Around(c.sh, lambda x: dev.ssh_argv(c.host, x), args.console)
    a = c.sh(SAMPLE)
    time.sleep(10)
    changes, cpu = between(a, c.sh(SAMPLE))
    print(f"launcher: {changes:.1f} clock changes/s, sugov {cpu:.1f}% of a core", flush=True)
    try:
        c.sh(f"mkdir -p {WORK}/saves {WORK}/states {WORK}/bin-image ; chmod 777 {WORK} {WORK}/saves {WORK}/states")
        c.send((args.tools / "framecost").read_bytes(), f"{WORK}/framecost", "755")
        if args.delay:
            c.send((args.tools / "screendelay").read_bytes(), f"{WORK}/screendelay", "755")
        c.sh(f"cp {RETROARCH} {WORK}/bin-image/retroarch")
        keys = {"savefile_directory": f"{WORK}/saves", "savestate_directory": f"{WORK}/states"}
        c.send(start_script("image", keys, False).encode(), f"{WORK}/start", "755")
        c.mount(f"{WORK}/start", RETROARCH)
        for system, wanted in games_asked:
            games = c.games(system)
            if not games:
                print(f"SKIP {system}: no game", flush=True)
                continue
            position = int(wanted) or (untouched(games, c.before[system]) or [1])[0]
            c.cool(args.cool)
            c.driver.open(system, position)
            if not c.until(c.running, 60):
                raise RuntimeError("the game did not open")
            pid = c.pid()
            time.sleep(15)
            first = c.sh(f"cat {RATE} 2>/dev/null || true").strip()
            if not first:
                print(f"SKIP {system}: this profile does not use schedutil", flush=True)
                c.close()
                continue
            try:
                for rate in args.rates.split(","):
                    c.sh(f"echo {first if rate == 'image' else int(rate)} > {RATE}")
                    time.sleep(2)
                    now = int(re.search(r"^FRAMES (\d+)", c.sh(f"{WORK}/framecost {pid} 0 1 10"), re.M)[1])
                    a, spent = c.sh(SAMPLE), c.sh(f"cat {TIMES}")
                    r = parse(c.sh(f"{WORK}/framecost {pid} {now} {now + args.frames} 60 -w"))
                    changes, cpu = between(a, c.sh(SAMPLE))
                    mhz = mean_mhz(spent, c.sh(f"cat {TIMES}"))
                    total = sum(r.get("pace", [])) or 1
                    print(f"{system} #{position} rate_limit_us {c.sh(f'cat {RATE}').strip()}: {changes:.0f} clock changes/s, "
                          f"sugov {cpu:.1f}%, mean {mhz:.0f} MHz, emulator {sum(t[0] for t in r['threads'].values()) / 1e7 / r['wall']:.1f}% of a core, "
                          f"{r['frames'] / r['wall']:.2f} fps, pictures by refreshes "
                          f"{'/'.join(f'{100 * n / total:.1f}' for n in r.get('pace', []))}%, longest {r.get('screen', (0, 0))[1]:.0f} ms, sound failures {r.get('short', '?')}, "
                          f"{int(c.sh('cat /sys/class/thermal/thermal_zone0/temp')) / 1000:.0f} C", flush=True)
                    if args.delay:
                        text = c.sh(f"{WORK}/screendelay {args.delay}")
                        print("   request to picture: " + (", ".join(
                            f"{k.lower()} {m} ms" for k, m in re.findall(r"^MEAN (\w+) ([\d.-]+)", text, re.M))
                            or text.strip()), flush=True)
            finally:
                c.sh(f"echo {first} > {RATE} 2>/dev/null || true")
            if not c.close():
                raise RuntimeError("the game did not close")
    finally:
        if c.running():
            c.close()
        c.umount()
        c.clean()
        kept_saves.fetch_ram(lambda x: dev.ssh_argv(c.host, x), WORK, args.console, REPO / "cache/kept-saves")
        c.sh(f"rm -rf {WORK}")
        gone = [f for s in positions for f in c.before[s] - c.written(s)]
        print(f"THE CARD LOST {len(gone)} SAVE FILES" if gone else "every save of the start is on the card", flush=True)
        around.end(c.running())
    return 0


if __name__ == "__main__":
    raise SystemExit(main())
