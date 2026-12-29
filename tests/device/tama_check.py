#!/usr/bin/env python3
"""The Tamagotchi on a console (tamagotchi-core 4.3): the pet is kept and lives the time away.

On the first program of the list, from a new pet: close and open, the power cut (the emulator
killed), one hour, ten hours and 29 hours away, a pause in the Lume menu, a time that was wrong and
is set right, and the notice in place of the game when the console lost the time. The absences are
made by moving the console's clock, which is set from this PC in the end; the player's saves and
lists are put back. No program is named.

    .venv/bin/python tests/device/tama_check.py --console r36s [--shots cache/tmp/tama-shots]
"""
from __future__ import annotations

import argparse
import re
import sys
import time
from pathlib import Path

sys.path.insert(0, str(Path(__file__).resolve().parent))

from kept_saves import KEPT, stamp  # noqa: E402
from msx_check import HOSTS, SAVES, STATES, Check, speed_ok  # noqa: E402

SYSTEM = "tamagotchi"
ASIDE = "/storage/system/tama-check"
LOST = "/storage/system/clock-lost"
HOUR = 3600
LOOK = "grep -E '\\[tamagotchi\\]|lume-run: loading:'"


def numbers(lines: list[str], pattern: str) -> list[int]:
    return [int(m.group(1)) for m in (re.search(pattern, x) for x in lines) if m]


def caught_up(lines: list[str]) -> int | None:
    """The absence the core found, in seconds."""
    found = numbers(lines, r"clock: (\d+) s to catch up")
    return found[0] if found else None


def opening_ms(lines: list[str]) -> int | None:
    """How long it took before the first frame."""
    found = numbers(lines, r"clock: (\d+) ms before the first frame")
    return found[0] if found else None


class Tama(Check):
    systems = (SYSTEM,)

    def lines(self) -> list[str]:
        return self.log.log_since_mark(LOOK)

    def said(self, text: str) -> bool:
        return any(text in x for x in self.lines())

    def open(self, system: str = SYSTEM, position: int = 1, during=None) -> bool:
        self.log.mark_log()
        self.driver.open(system, position)
        if during:
            during()
        return self.until(lambda: self.running() and self.said("first frame after"), 75)

    def move_clock(self, seconds: int) -> None:
        self.sh(f"date -u -s @$(( $(date +%s) + {seconds} )) >/dev/null")

    def right_time(self) -> None:
        self.sh(f"lume-clock set {int(time.time())} pc")

    def away(self, seconds: int, what: str, shot: str = "") -> None:
        self.close()
        self.move_clock(seconds)
        during = (lambda: (time.sleep(2.5), self.shot(shot))) if shot else None
        ok = self.open(during=during)
        # a very long absence ends with the game open (the opening waits 40 s for it at most)
        done = self.until(lambda: self.said("the pet is on time"), 180)
        lines = self.lines()
        want = seconds if seconds < 2 * 24 * HOUR else 24 * HOUR + seconds % (24 * HOUR)
        got, ms = caught_up(lines), opening_ms(lines)
        self.result(f"{what} away", ok and got is not None and abs(got - want) < 90 and done, f"{got} s lived in {ms} ms, before the first frame")

    def run(self) -> None:
        self.right_time()
        if not self.result("a new pet opens", self.open()):
            return
        began = self.log.uptime()
        time.sleep(25)
        self.shot("new")
        fps, nominal, _ = self.log.alone_speed(began)
        self.result("full speed", speed_ok(fps, nominal), f"{fps} of {nominal}")
        self.result("closes", self.close())
        self.result("the save is on the card", bool(self.sh(f"ls {SAVES}/{SYSTEM}/*sav {SAVES}/{SYSTEM}/*.tama 2>/dev/null || true").strip()))
        self.result("opens where it was", self.open() and self.said("the pet is back from the save"))

        self.sh(f"rm -f {SAVES}/{SYSTEM}/* ; sync")
        ok = self.until(lambda: bool(self.sh(f"ls {SAVES}/{SYSTEM}/*sav {SAVES}/{SYSTEM}/*.tama 2>/dev/null || true").strip()), 50)
        self.sh("killall -9 retroarch")
        self.until(lambda: not self.running(), 10)
        self.driver.wait_ready()
        self.result("the power goes: the pet of the last minute is there", ok and self.open() and self.said("the pet is back from the save"))

        self.away(HOUR, "one hour")
        self.away(10 * HOUR, "ten hours", "opening")
        self.shot("after-ten-hours")
        self.away(29 * HOUR, "29 hours")

        self.log.mark_log()
        self.keys("k:fn,wait:12000")
        self.keys("k:b,wait:500")
        paused = self.until(lambda: caught_up(self.lines()) is not None, 12)
        self.result("the time in the Lume menu is lived too", paused, f"{caught_up(self.lines())} s")

        self.close()
        self.right_time()
        self.result("a time that was wrong is taken back", self.open() and self.said("it was wrong: the pet is back to before it"))
        self.close()
        self.result("and the next opening is a plain one", self.open() and (caught_up(self.lines()) or 0) < 90)
        self.close()

        self.sh(f": > {LOST}")
        self.driver.open(SYSTEM, 1)
        time.sleep(4)
        self.shot("wrong-clock")
        self.result("the time was lost: the game does not open", not self.running())
        self.keys("k:up,wait:400,k:a,wait:2500")
        self.shot("set-the-time")
        self.keys("k:b,wait:700,k:b,wait:1500")
        self.result("and still does not", not self.running())
        self.right_time()
        self.result("somebody set it: the game opens", self.open() and self.close())

    def aside(self) -> None:
        self.sh(f"rm -rf {ASIDE} ; mkdir -p {ASIDE} ; for d in {SAVES} {STATES} ; do "
                f"[ ! -d $d/{SYSTEM} ] || cp -a $d/{SYSTEM} {ASIDE}/$(basename $d) ; done ; rm -f {SAVES}/{SYSTEM}/* ; sync")

    def back(self) -> None:
        if self.running():
            self.close()
        kept = f"{KEPT}/{stamp()}"
        self.sh(f"rm -f {LOST} ; mkdir -p {kept}/saves {kept}/states ; for d in saves states ; do "
                f"[ ! -d {ASIDE}/$d ] || {{ {{ [ ! -d /storage/$d/{SYSTEM} ] || mv /storage/$d/{SYSTEM} {kept}/$d/ ; }} && "
                f"mv {ASIDE}/$d /storage/$d/{SYSTEM} ; }} ; done ; rmdir {ASIDE} ; sync")
        self.right_time()
        self.lists_back()


def main(argv: list[str] | None = None) -> int:
    ap = argparse.ArgumentParser(description=__doc__.splitlines()[0])
    ap.add_argument("--console", choices=tuple(HOSTS), required=True)
    ap.add_argument("--host")
    ap.add_argument("--shots", type=Path)
    args = ap.parse_args(argv)
    c = Tama(args.console, args.host or HOSTS[args.console], args.shots)
    if c.running():
        raise SystemExit(f"{args.console}: a game is open: nothing was done")
    if not c.games(SYSTEM):
        raise SystemExit(f"{args.console}: no program in the list of {SYSTEM}")
    c.aside()
    try:
        c.run()
    finally:
        c.back()
    print(f"{args.console}: {c.passed} passed, {c.failed} failed")
    return 1 if c.failed else 0


if __name__ == "__main__":
    raise SystemExit(main())
