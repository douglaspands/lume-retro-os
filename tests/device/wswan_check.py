#!/usr/bin/env python3
"""Device check of the change wonderswan-core, task 3.3: the WonderSwan on one console.

Runs on whatever the card has: with no game it fails. Every game (or the first --games) opens from
the launcher in the core of the image, runs near full speed and closes; the state shortcuts save
and load; Select let go alone turns the picture and Select again turns it back; Fn first and then
Select does not turn it. The orientation is read from the picture on the screen: the console's
panel is 640x480 and the core's picture is 224x144, so a game lying down fills the width and one
standing up leaves bands on both sides: black, or the border drawn there.

No game is named: games are positions in the launcher's list, and only counts are printed. The
pictures of --shots may show a game: they stay under cache/ and are for the eye only. What the
check changes on the card (states, saves, game lists) it puts back in the end.

    .venv/bin/python tests/device/wswan_check.py --console r36s [--games 3] [--shots cache/tmp/ws-shots]
"""
from __future__ import annotations

import argparse
import sys
import tempfile
import time
from pathlib import Path

sys.path.insert(0, str(Path(__file__).resolve().parent))
from msx_check import HOSTS, RUN_S, STATES, Check, chosen, names, speed_ok  # noqa: E402
from picture_check import NEAR, border_difference  # noqa: E402

SYSTEM = "wonderswan"
DARK = 12          # of 255: a band is black, whatever the panel does to it


def bands(columns: list[int], width: int) -> bool:
    """True when both sides of the picture are black: `columns` has the brightest value of each
    column. A portrait picture is at most 144:224 of the height, so 308 of 640 columns."""
    side = (width - 480 * 144 // 224) // 2 - 8
    return max(columns[:side]) <= DARK and max(columns[-side:]) <= DARK


def orientation(png: Path) -> str:
    """`tall`, `wide` or `dark` (nothing on the screen to tell by)."""
    from PIL import Image

    im = Image.open(png).convert("L")
    columns = [im.crop((x, 0, x + 1, im.height)).getextrema()[1] for x in range(im.width)]
    if max(columns) <= DARK:
        return "dark"
    if bands(columns, im.width):
        return "tall"
    # launcher-adjustments 25: the bands show the art of the console standing up
    return "tall" if border_difference(png, "wonderswan-up") <= NEAR else "wide"


class WswanCheck(Check):
    systems = (SYSTEM,)

    def open(self, system: str, position: int) -> bool:
        self.log.mark_log()
        self.driver.open(system, position)
        return self.until(self.running, 30)

    def look(self, what: str) -> str:
        """The orientation of what is on the screen, with the picture kept for --shots."""
        with tempfile.TemporaryDirectory(dir="cache/tmp") as tmp:
            png = Path(tmp) / "shot.png"
            self.dev.cmd_shot(self.host, png)
            if self.shots:
                self.shots.mkdir(parents=True, exist_ok=True)
                (self.shots / f"{self.console}-{what}.png").write_bytes(png.read_bytes())
            return orientation(png)

    def every_wswan_game(self, positions: list[int], core: str) -> list[str]:
        n = len(positions)
        opened = right = fast = closed = 0
        seen = []
        for pos in positions:
            if not self.open(SYSTEM, pos):
                seen.append("closed")
                continue
            opened += 1
            right += self.core() == core
            began = self.log.uptime()
            time.sleep(RUN_S)
            fps, nominal, _ = self.log.alone_speed(began)
            fast += speed_ok(fps, nominal)
            seen.append(self.look(str(pos)))
            closed += self.close()
        self.result("every game opens", opened == n and n > 0, f"{opened} of {n}")
        self.result(f"in {core}", right == n, f"{right} of {n}")
        self.result("full speed", fast == n, f"{fast} of {n}")
        self.result("every game closes", closed == n, f"{closed} of {n}")
        print(f"     orientation: {seen.count('wide')} wide, {seen.count('tall')} tall, {seen.count('dark')} dark")
        return seen

    def turns(self, position: int, first: str) -> None:
        """Select on a game known to be `first`, then the states in the other orientation."""
        other = {"wide": "tall", "tall": "wide"}[first]
        if not self.result(f"a {first} game for Select", self.open(SYSTEM, position)):
            return
        time.sleep(RUN_S)
        # a title in the middle of a black screen looks tall in the one picture of the first round
        if self.look(f"{first}-now") != first:
            print(f"     the {first} game is not {first} this time: Select was not tried on it")
            self.result(f"{first}: closes", self.close())
            return
        self.keys("fn+select,wait:1500")
        self.result(f"{first}: Fn and then Select does not turn it", self.look(f"{first}-fn-select") == first)
        self.keys("select,wait:1000")
        self.result(f"{first}: Select turns it", self.look(f"{first}-select") == other)
        if any(f.startswith(f"{STATES}/") for f in self.before[SYSTEM]):
            self.result("states", False, "the system has states already: nothing was saved")
        else:
            old = self.written(SYSTEM)
            self.keys("fn+r1")
            self.result(f"{first}: Fn+R1 saves", self.until(lambda: bool(self.written(SYSTEM) - old), 10))
            time.sleep(2)
            self.keys("select,wait:1000")
            self.result(f"{first}: Select turns it back", self.look(f"{first}-back") == first)
            self.keys("fn+l1")
            time.sleep(3)
            self.result(f"{first}: Fn+L1 brings the orientation of the state",
                        self.running() and self.look(f"{first}-loaded") == other)
        self.result(f"{first}: closes", self.close())

    def clean(self) -> None:
        if self.running():
            self.close()
        self.lists_back()
        for f in sorted(self.written(SYSTEM) - self.before[SYSTEM]):
            self.sh("rm -f '" + f.replace("'", "'\\''") + "'")
        self.sh("lume-index ; sync")


def main(argv: list[str] | None = None) -> int:
    ap = argparse.ArgumentParser(description=__doc__.splitlines()[0])
    ap.add_argument("--console", choices=tuple(HOSTS), required=True)
    ap.add_argument("--host")
    ap.add_argument("--core", default="mednafen_wswan_lume")
    ap.add_argument("--games", type=int, default=0, help="games to open (0: all of them)")
    ap.add_argument("--shots", type=Path)
    ap.add_argument("--only", type=Path, help="a private file with one game per line (its file name without the ending)")
    args = ap.parse_args(argv)
    c = WswanCheck(args.console, args.host or HOSTS[args.console], args.shots)
    if c.running():
        raise SystemExit(f"{args.console}: a game is open: nothing was done")
    try:
        positions = chosen(c.games(SYSTEM), args.games, names(args.only))
        seen = c.every_wswan_game(positions, args.core)
        for first in ("wide", "tall"):
            if first in seen:
                c.turns(positions[seen.index(first)], first)
            else:
                print(f"     no {first} game: Select was not tried on one")
    finally:
        c.clean()
    print(f"{args.console}: {c.passed} passed, {c.failed} failed")
    return 1 if c.failed else 0


if __name__ == "__main__":
    raise SystemExit(main())
