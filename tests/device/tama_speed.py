#!/usr/bin/env python3
"""Every Tamagotchi of the card opens, runs at full speed and closes (tamagotchi-core 3.2, D8).

No program is named: each line has the position in the list, the generation the core said, and the
speed: with buttons pressed, then left alone until it sleeps. The player's saves, states and lists are put back in the end.

    .venv/bin/python tests/device/tama_speed.py --console r36s
"""
from __future__ import annotations

import argparse
import sys
import time
from pathlib import Path

sys.path.insert(0, str(Path(__file__).resolve().parent))
from kept_saves import KEPT, stamp  # noqa: E402
from msx_check import HOSTS, Check, speed_ok  # noqa: E402

SYSTEM = "tamagotchi"
ASIDE = "/storage/system/tama-speed"
RUN_S = 45
# the Paradise family switches itself off about 30 s after the last button
ASLEEP_S = 50


class Speed(Check):
    systems = (SYSTEM,)

    def aside(self) -> None:
        self.sh(f"mkdir -p {ASIDE} && for d in saves states ; do [ ! -d /storage/$d/{SYSTEM} ] || "
                f"cp -a /storage/$d/{SYSTEM} {ASIDE}/$d ; done ; sync")

    def back(self) -> None:
        when = stamp()
        self.sh(f"for d in saves states ; do [ ! -d {ASIDE}/$d ] || {{ mkdir -p {KEPT}/{when}/$d && "
                f"{{ [ ! -d /storage/$d/{SYSTEM} ] || mv /storage/$d/{SYSTEM} {KEPT}/{when}/$d/ ; }} && "
                f"mv {ASIDE}/$d /storage/$d/{SYSTEM} ; }} ; done ; rmdir {ASIDE} ; sync")

    def one(self, position: int) -> None:
        self.log.mark_log()
        self.driver.open(SYSTEM, position)
        if not self.until(self.running, 60):
            self.result(f"position {position}: opens", False)
            return
        kinds = {x.split("[tamagotchi]")[1].strip()[:60] for x in self.log.log_since_mark("grep -F '[tamagotchi]'")
                 if "model" in x or "generation" in x}
        for what, quiet in (("played", 0), ("left alone", ASLEEP_S)):
            time.sleep(quiet or 15)
            began, end = self.log.uptime(), time.monotonic() + RUN_S
            while time.monotonic() < end:
                time.sleep(3)
                if not quiet:
                    self.keys("a")
            fps, nominal, _ = self.log.alone_speed(began)
            self.result(f"position {position} {sorted(kinds) or ''}: full speed {what}", speed_ok(fps, nominal),
                        f"{fps} of {nominal}")
        self.result(f"position {position}: closes", self.close())

    def clean(self) -> None:
        if self.running():
            self.close()
        self.back()
        self.lists_back()
        self.sh("lume-index ; sync")


def main(argv: list[str] | None = None) -> int:
    ap = argparse.ArgumentParser(description=__doc__.splitlines()[0])
    ap.add_argument("--console", choices=tuple(HOSTS), required=True)
    ap.add_argument("--host")
    args = ap.parse_args(argv)
    c = Speed(args.console, args.host or HOSTS[args.console], None)
    if c.running():
        raise SystemExit(f"{args.console}: a game is open: nothing was done")
    if c.sh(f"[ -e {ASIDE} ] && echo yes || true").strip():
        raise SystemExit(f"{args.console}: {ASIDE} was left by another run: put the saves back first")
    c.aside()
    try:
        for position in range(1, len(c.games(SYSTEM)) + 1):
            c.one(position)
    finally:
        c.clean()
    print(f"{args.console}: {c.passed} passed, {c.failed} failed")
    return 1 if c.failed or not c.passed else 0


if __name__ == "__main__":
    raise SystemExit(main())
