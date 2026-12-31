#!/usr/bin/env python3
"""Device check: the Lume menu opened and closed quickly never leaves the game paused.

A game opens from the launcher and Fn is tapped twice with a different gap each time, from a very
short one to a slow one. After each pair RetroArch must say that it plays. When it is paused the menu
may just be open (a tap was lost): B closes it, and then the game must play.

No game is named: games are positions in the launcher's list. The saves and states of the system are
put aside first and come back in the end, also after a failure.

    .venv/bin/python tests/device/menu_pause_check.py --console ga36 [--system gba] [--rounds 3]
"""
from __future__ import annotations

import argparse
import tempfile
import time
from pathlib import Path

from hidden_menu_check import HiddenMenuCheck
from msx_check import HOSTS
from picture_check import aside_command, back_command

GAPS_MS = (30, 60, 100, 150, 200, 300, 450, 700, 1000)
HOLD_MS = 60
SETTLE_S = 2.0


class MenuPauseCheck(HiddenMenuCheck):
    def status(self) -> str:
        """PLAYING, PAUSED or what else RetroArch answers."""
        reply = self.sh("printf GET_STATUS | nc -u -w 1 127.0.0.1 55355 || true").split()
        return reply[1] if len(reply) > 1 else "no answer"

    def taps(self, system: str, position: int, intro: int, rounds: int) -> None:
        self.driver.open(system, position)
        if not self.result("opens", self.until(self.running, 40)):
            return
        time.sleep(intro)
        if not self.result("plays before the taps", self.status() == "PLAYING"):
            return
        still_open = 0
        for turn in range(rounds):
            for gap in GAPS_MS:
                self.dev.cmd_keys(self.host, "k:fn,k:fn", HOLD_MS, gap)
                time.sleep(SETTLE_S)
                now = self.status()
                if now == "PAUSED":
                    still_open += 1
                    self.keys("k:b")
                    time.sleep(SETTLE_S)
                    now = self.status()
                if not self.result(f"round {turn + 1}, gap {gap} ms", now == "PLAYING", now):
                    return
        print(f"     menu left open by a lost tap: {still_open} of {rounds * len(GAPS_MS)}", flush=True)


def main(argv: list[str] | None = None) -> int:
    ap = argparse.ArgumentParser(description=__doc__.splitlines()[0])
    ap.add_argument("--console", choices=tuple(HOSTS), required=True)
    ap.add_argument("--system", default="gba")
    ap.add_argument("--game", type=int, default=1, help="the position in the list")
    ap.add_argument("--intro", type=int, default=15)
    ap.add_argument("--rounds", type=int, default=3)
    args = ap.parse_args(argv)
    MenuPauseCheck.systems = (args.system,)
    c = MenuPauseCheck(args.console, HOSTS[args.console], None)
    if c.running():
        raise SystemExit(f"{args.console}: a game is open: nothing was done")
    c.sh(aside_command(args.system))
    try:
        with tempfile.TemporaryDirectory(dir="cache/tmp") as tmp:
            c.folder = Path(tmp)
            c.taps(args.system, args.game, args.intro, args.rounds)
    finally:
        if c.running():
            c.close()
        c.sh(back_command(args.system))
        c.keep_new()
        c.lists_back()
        c.sh("lume-index ; sync")
    c.result("the saves are back", c.written(args.system) == c.before[args.system])
    print(f"{args.console}: {c.passed} passed, {c.failed} failed")
    return 1 if c.failed else 0


if __name__ == "__main__":
    raise SystemExit(main())
