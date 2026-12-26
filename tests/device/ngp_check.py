#!/usr/bin/env python3
"""Device check of the change neogeo-pocket-core, task 3.3: the Neo Geo Pocket and the Color on one
console.

Runs on whatever the card has: a system with no game fails. In each of the two, the first --games games (0: all of them) open
from the launcher in the core of the image, draw a picture, run near full speed and close; the state
shortcuts save and load. A cartridge save written while a game is open is counted, not required: a
game decides when it saves. The buttons are not proved here: a game moves by itself, so a picture
that changes after a key tells nothing.

No game is named: games are positions in the launcher's list, and only counts are printed. The
pictures of --shots may show a game: they stay under cache/ and are for the eye only. What the
check changes on the card (states, saves, game lists) it puts back in the end.

    .venv/bin/python tests/device/ngp_check.py --console r36s [--games 4] [--shots cache/tmp/ngp-shots]
"""
from __future__ import annotations

import argparse
import shlex
import sys
import tempfile
import time
from pathlib import Path

sys.path.insert(0, str(Path(__file__).resolve().parent))
from msx_check import HOSTS, RUN_S, Check, chosen, names, speed_ok  # noqa: E402

SYSTEMS = ("ngp", "ngpc")
DARK = 12          # of 255: nothing on the screen, whatever the panel does to black


def has_picture(png: Path) -> bool:
    from PIL import Image

    return Image.open(png).convert("L").getextrema()[1] > DARK


def new_flash(before: set[str], after: set[str]) -> set[str]:
    """Cartridge saves that appeared; the core's half-written copy (.flash.tmp) does not count."""
    return {f for f in after - before if f.endswith(".flash")}


class NgpCheck(Check):
    systems = SYSTEMS

    def open(self, system: str, position: int) -> bool:
        self.log.mark_log()
        self.driver.open(system, position)
        return self.until(self.running, 30)

    def picture(self, what: str) -> bool:
        with tempfile.TemporaryDirectory(dir="cache/tmp") as tmp:
            png = Path(tmp) / "shot.png"
            self.dev.cmd_shot(self.host, png)
            if self.shots:
                self.shots.mkdir(parents=True, exist_ok=True)
                (self.shots / f"{self.console}-{what}.png").write_bytes(png.read_bytes())
            return has_picture(png)

    def every_ngp_game(self, system: str, count: int, core: str, only: set[str] | None = None) -> None:
        positions = chosen(self.games(system), count, only)
        n = len(positions)
        opened = right = fast = drawn = closed = saved = 0
        for pos in positions:
            before = self.written(system)
            if not self.open(system, pos):
                continue
            opened += 1
            right += self.core() == core
            began = self.log.uptime()
            time.sleep(RUN_S)
            fps, nominal, _ = self.log.alone_speed(began)
            fast += speed_ok(fps, nominal)
            # a game fades to black between two scenes: only a screen that stays black is a fault
            drawn += self.until(lambda shot=f"{system}-{pos}": self.picture(shot), 12)
            saved += bool(new_flash(before, self.written(system)))
            closed += self.close()
        self.result(f"{system}: every game opens", opened == n and n > 0, f"{opened} of {n}")
        self.result(f"{system}: in {core}", right == n, f"{right} of {n}")
        self.result(f"{system}: full speed", fast == n, f"{fast} of {n}")
        self.result(f"{system}: a picture on the screen", drawn == n, f"{drawn} of {n}")
        self.result(f"{system}: every game closes", closed == n, f"{closed} of {n}")
        print(f"     {system}: cartridge saves written with the game open: {saved}")

    def clean(self) -> None:
        if self.running():
            self.close()
        self.lists_back()
        for system, before in self.before.items():
            for f in sorted(self.written(system) - before):
                self.sh(f"rm -f {shlex.quote(f)}")
        self.sh("lume-index ; sync")


def main(argv: list[str] | None = None) -> int:
    ap = argparse.ArgumentParser(description=__doc__.splitlines()[0])
    ap.add_argument("--console", choices=tuple(HOSTS), required=True)
    ap.add_argument("--host")
    ap.add_argument("--core", default="mednafen_ngp_lto_lume")
    ap.add_argument("--games", type=int, default=4, help="games to open (0: all of them)")
    ap.add_argument("--systems", nargs="+", default=list(SYSTEMS),
                    help="other systems of one core, with its --core (game-integrity-effects: gamegear)")
    ap.add_argument("--shots", type=Path)
    ap.add_argument("--only", type=Path, help="a private file with one game per line (its file name without the ending)")
    args = ap.parse_args(argv)
    NgpCheck.systems = tuple(args.systems)
    c = NgpCheck(args.console, args.host or HOSTS[args.console], args.shots)
    if c.running():
        raise SystemExit(f"{args.console}: a game is open: nothing was done")
    try:
        for system in args.systems:
            c.shortcuts(system)
            c.every_ngp_game(system, args.games, args.core, names(args.only))
    finally:
        c.clean()
    print(f"{args.console}: {c.passed} passed, {c.failed} failed")
    return 1 if c.failed else 0


if __name__ == "__main__":
    raise SystemExit(main())
