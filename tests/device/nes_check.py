#!/usr/bin/env python3
"""Device check of the change game-integrity-effects, task 2.9: the NES on one console.

The first --games games open from the launcher in the core of the image, run at full speed and close,
once with the filter of the objects drawn by turns off and once on. The cost is what the processes of
the game used in the same stretch: seconds of CPU times the clock, in millions of cycles a second.

No game is named: games are positions in the launcher's list, and only counts and the middle values
are printed. The core's options and the game lists are put back in the end.

    .venv/bin/python tests/device/nes_check.py --console r36s [--games 8]
"""
from __future__ import annotations

import argparse
import statistics
import subprocess
import sys
import time
from pathlib import Path

sys.path.insert(0, str(Path(__file__).resolve().parent))
from msx_check import HOSTS, RUN_S, Check, chosen, speed_ok  # noqa: E402

SYSTEM = "nes"
OPTIONS = "/storage/system/retroarch/config/FCEUmm/FCEUmm.opt"
KEY = "fceumm_steady_sprites"
MOST_COST = 1.10            # the filter may add this much to the work of the whole game, not more
WINDOW_S = 10
# every process with the name is added up: the first of pidof gave no work at all once
MEASURE = (f"u() {{ for p in $(pidof retroarch); do cat /proc/$p/stat; done | awk '{{t += $14 + $15}} END {{print t + 0}}'; }}; a=$(u); f=0; "
           f"for i in $(seq {WINDOW_S}); do sleep 1; "
           "f=$((f + $(cat /sys/devices/system/cpu/cpu0/cpufreq/scaling_cur_freq))); done; "
           "b=$(u); echo $a $b $f")


def cost(text: str) -> float:
    """Millions of cycles a second, from ticks of 1/100 s and the clocks (kHz) read each second."""
    before, after, clocks = (int(v) for v in text.split())
    return (after - before) / 100 / WINDOW_S * clocks / WINDOW_S / 1000


def with_option(options: str, value: str) -> str:
    lines = [line for line in options.splitlines() if not line.startswith(f"{KEY} ")]
    return "\n".join([*lines, f'{KEY} = "{value}"']) + "\n"


class NesCheck(Check):
    systems = (SYSTEM,)

    def __init__(self, *args):
        super().__init__(*args)
        r = subprocess.run(self.dev.ssh_argv(self.host, f"cat {OPTIONS}"), capture_output=True, text=True)
        self.options = r.stdout if r.returncode == 0 else None

    def write_options(self, text: str) -> None:
        subprocess.run(self.dev.ssh_argv(self.host, f"cat > {OPTIONS}"), input=text, text=True, check=True)

    def round(self, positions: list[int], value: str, core: str) -> list[float | None]:
        n = len(positions)
        opened = right = fast = closed = 0
        costs: list[float | None] = []
        for pos in positions:
            self.write_options(with_option(self.options or "", value))
            self.log.mark_log()
            self.driver.open(SYSTEM, pos)
            if not self.until(self.running, 30):
                costs.append(None)
                continue
            opened += 1
            right += self.core() == core
            began = self.log.uptime()
            time.sleep(RUN_S)
            costs.append(cost(self.sh(MEASURE)))
            fps, nominal, _ = self.log.alone_speed(began)
            fast += speed_ok(fps, nominal)
            closed += self.close()
        self.result(f"filter {value}: every game opens", opened == n and n > 0, f"{opened} of {n}")
        self.result(f"filter {value}: in {core}", right == n, f"{right} of {n}")
        self.result(f"filter {value}: full speed", fast == n, f"{fast} of {n}")
        self.result(f"filter {value}: every game closes", closed == n, f"{closed} of {n}")
        return costs

    def clean(self) -> None:
        if self.running():
            self.close()
        if self.options is None:
            self.sh(f"rm -f {OPTIONS}")
        else:
            self.write_options(self.options)
        self.lists_back()
        for f in sorted(self.written(SYSTEM) - self.before[SYSTEM]):
            self.sh("rm -f '" + f.replace("'", "'\\''") + "'")
        self.sh("lume-index ; sync")


def main(argv: list[str] | None = None) -> int:
    ap = argparse.ArgumentParser(description=__doc__.splitlines()[0])
    ap.add_argument("--console", choices=tuple(HOSTS), required=True)
    ap.add_argument("--host")
    ap.add_argument("--core", default="fceumm_lume")
    ap.add_argument("--games", type=int, default=8, help="games to open (0: all of them)")
    args = ap.parse_args(argv)
    c = NesCheck(args.console, args.host or HOSTS[args.console], None)
    if c.running():
        raise SystemExit(f"{args.console}: a game is open: nothing was done")
    try:
        positions = chosen(c.games(SYSTEM), args.games, None)
        off = c.round(positions, "disabled", args.core)
        on = c.round(positions, "enabled", args.core)
        pairs = [(a, b) for a, b in zip(off, on) if a and b]
        if c.result("the cost was measured", len(pairs) == len(positions) > 0, f"{len(pairs)} of {len(positions)}"):
            ratio = statistics.median(b / a for a, b in pairs)
            c.result("the filter weighs nothing on the game", ratio <= MOST_COST,
                     f"{statistics.median(a for a, _ in pairs):.0f} -> {statistics.median(b for _, b in pairs):.0f} "
                     f"Mcycles/s, x{ratio:.2f} in the middle game")
    finally:
        c.clean()
    print(f"{args.console}: {c.passed} passed, {c.failed} failed")
    return 1 if c.failed else 0


if __name__ == "__main__":
    raise SystemExit(main())
