#!/usr/bin/env python3
"""Device check of the RetroArch menu hidden during a game (launcher-adjustments 28.3).

A game opens from the launcher, the card takes the simple menu once, Fn+B leaves the picture of the
game on the screen, a tap on Fn still opens the Lume menu, and the game closes in time.

No game is named: games are positions in the launcher's list. The pictures of --shots show a game:
they stay under cache/ and are for the eye only. The saves and states of the system are put aside
first and come back in the end, also after a failure.

    .venv/bin/python tests/device/hidden_menu_check.py --console ga36 [--system gb] [--shots cache/tmp/menu-shots]
"""
from __future__ import annotations

import argparse
import shlex
import tempfile
import time
from pathlib import Path

from msx_check import HOSTS
from picture_check import aside_command, back_command
from saturn_check import SaturnCheck, difference

CFG = "/home/game/.config/retroarch/retroarch.cfg"        # the copy the games use; the card gets it later

REFUSED = "action app_menu not supported by runner retroarch"
SHOWN = "lume-menu: shown in"
LOG_S = 40


class HiddenMenuCheck(SaturnCheck):
    def running(self) -> bool:
        return bool(self.sh("pidof retroarch || true").strip())

    def setting(self, key: str) -> str:
        return self.sh(f"grep '^{key} ' {CFG} || true").strip()

    def logged(self, text: str) -> int:
        """How many times this boot's log of the frontend has the text."""
        return int(self.sh(f"grep -cF '{text}' $(ls -t /storage/logs/frontend/* | head -n 1) || true").strip() or 0)

    def pause_shot(self, name: str) -> Path:
        time.sleep(1)
        return self.picture(name)

    def hidden(self, system: str, position: int, intro: int) -> None:
        print(f"     before: {self.setting('menu_driver')}", flush=True)
        refused, shown = self.logged(REFUSED), self.logged(SHOWN)
        self.driver.open(system, position)
        if not self.result("opens", self.until(self.running, 40)):
            return
        time.sleep(intro)
        # moving games differ by themselves: how much, without a key
        first, second = self.pause_shot("1-game"), self.pause_shot("2-game")
        own = difference(first, second)
        self.keys("fn+b,wait:2500")
        after = self.pause_shot("3-after-fn-b")
        print(f"     the game alone changes {own:.1f}, after Fn+B {difference(second, after):.1f}", flush=True)
        self.result("runs after Fn+B", self.running())
        self.keys("k:fn,wait:2500")
        self.keys("k:fn,wait:2500")
        if self.running():
            self.close_timed()
        # a picture of the screen leaves the Lume menu out, so the lines of the log count; they
        # reach the card some seconds later
        self.result("Fn+B opens no menu", self.until(lambda: self.logged(REFUSED) == refused + 1, LOG_S))
        self.result("a tap on Fn opens the Lume menu", self.until(lambda: self.logged(SHOWN) == shown + 1, LOG_S))
        self.result("the card took the simple menu", '"rgui"' in self.setting("menu_driver"), self.setting("menu_driver"))
        self.result("in Lume's colors", "rgui-lume.cfg" in self.setting("rgui_menu_theme_preset"))


def main(argv: list[str] | None = None) -> int:
    ap = argparse.ArgumentParser(description=__doc__.splitlines()[0])
    ap.add_argument("--console", choices=tuple(HOSTS), required=True)
    ap.add_argument("--system", default="gb")
    ap.add_argument("--game", type=int, default=1, help="the position in the list")
    ap.add_argument("--intro", type=int, default=15)
    ap.add_argument("--shots", type=Path)
    args = ap.parse_args(argv)
    HiddenMenuCheck.systems = (args.system,)
    c = HiddenMenuCheck(args.console, HOSTS[args.console], args.shots)
    if c.running():
        raise SystemExit(f"{args.console}: a game is open: nothing was done")
    c.sh(aside_command(args.system))
    try:
        with tempfile.TemporaryDirectory(dir="cache/tmp") as tmp:
            c.folder = Path(tmp)
            c.hidden(args.system, args.game, args.intro)
    finally:
        if c.running():
            c.close()
        c.sh(back_command(args.system))
        for f in sorted(c.written(args.system) - c.before[args.system]):
            c.sh(f"rm -f {shlex.quote(f)}")
        c.lists_back()
        c.sh("lume-index ; sync")
    c.result("the saves are back", c.written(args.system) == c.before[args.system])
    print(f"{args.console}: {c.passed} passed, {c.failed} failed")
    return 1 if c.failed else 0


if __name__ == "__main__":
    raise SystemExit(main())
