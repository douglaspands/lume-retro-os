#!/usr/bin/env python3
"""Device check of the Saturn from the launcher on one console (saturn-emulator D6, D7, 6.1).

A game opens in the emulator of the console, the buttons change what is on the screen, Fn+R1 saves,
Fn+L1 loads, Fn+B opens and closes the emulator's menu, Fn+Select leaves the game running and
Fn+Start closes it in time. With RetroArch (GA36) the speed during play is read too.

No game is named: games are positions in the launcher's list. The pictures of --shots show a game:
they stay under cache/ and are for the eye only. The saves and states of the system are put aside
first and come back in the end, also after a failure.

    .venv/bin/python tests/device/saturn_check.py --console r36s [--intro 60] [--shots cache/tmp/saturn-shots]
"""
from __future__ import annotations

import argparse
import shlex
import sys
import tempfile
import time
from pathlib import Path

sys.path.insert(0, str(Path(__file__).resolve().parent))
from msx_check import HOSTS, RUN_S, speed_ok  # noqa: E402
from picture_check import PictureCheck, aside_command, back_command  # noqa: E402

SYSTEM = "saturn"
PROCESS = {"ga36": "retroarch", "r36s": "yabasanshiro"}
CLOSE_S = 12                  # the runner's timeout is 10 s
CHANGED = 4.0                 # of 255, the mean difference of two pictures that are not the same


def difference(a: Path, b: Path) -> float:
    """The mean difference of two pictures of the screen, 0 to 255."""
    from PIL import Image, ImageChops, ImageStat

    one, two = Image.open(a).convert("RGB"), Image.open(b).convert("RGB")
    mean = ImageStat.Stat(ImageChops.difference(one, two)).mean
    return sum(mean) / len(mean)


def pad(sequence: str) -> str:
    """The buttons go in by the console's own pad: with the ArkOS pad of the R36S's runner there is
    no other way in, and lume-input translates them as it does for the player."""
    return ",".join(s if s.startswith("wait:") or "fn+" in s else f"k:{s}" for s in sequence.split(","))


class SaturnCheck(PictureCheck):
    systems = (SYSTEM,)

    def running(self) -> bool:
        return bool(self.sh(f"pidof {PROCESS[self.console]} || true").strip())

    def picture(self, name: str) -> Path:
        path = self.folder / f"{name}.png"
        self.dev.cmd_shot(self.host, path)
        if self.shots:
            self.shots.mkdir(parents=True, exist_ok=True)
            (self.shots / f"{self.console}-{SYSTEM}-{name}.png").write_bytes(path.read_bytes())
        return path

    def close_timed(self) -> bool:
        start = time.monotonic()
        self.driver.close()
        gone = self.until(lambda: not self.running(), CLOSE_S)
        self.result("closes in time", gone, f"{time.monotonic() - start:.1f} s")
        self.driver.wait_ready()
        return gone

    def check(self, position: int, intro: int, play: str) -> None:
        self.log.mark_log()
        self.driver.open(SYSTEM, position)
        if not self.result("opens", self.until(self.running, 40)):
            return
        time.sleep(intro)
        if not self.result("still open after the intro", self.running()):
            return
        before = self.picture("1-intro")
        self.keys(pad("start,wait:1500,start,wait:4000"))
        after = self.picture("2-start")
        self.result("Start changes the picture", difference(before, after) > CHANGED, f"{difference(before, after):.1f}")
        self.keys(pad(play))
        self.picture("3-play")
        began = self.log.uptime()
        time.sleep(RUN_S)
        if self.console == "ga36":
            fps, nominal, why = self.log.alone_speed(began)
            self.result("full speed during play", speed_ok(fps, nominal), f"{fps} of {nominal} fps {why}")
        old = self.written(SYSTEM)
        saved = self.picture("4-save")
        self.keys("fn+r1")
        self.result("Fn+R1 saves", self.until(lambda: any(self.is_state(f) for f in self.written(SYSTEM) - old), 15))
        time.sleep(3)
        self.keys(pad("start,wait:1000,right,wait:3000"))
        self.picture("5-later")
        self.keys("fn+l1")
        time.sleep(3)
        self.result("runs after Fn+L1", self.running())
        loaded = self.picture("6-loaded")
        print(f"     the loaded picture against the saved one: {difference(saved, loaded):.1f}", flush=True)
        self.keys("fn+b,wait:2500")
        menu = self.picture("7-menu")
        self.result("Fn+B opens the menu", self.running() and difference(loaded, menu) > CHANGED,
                    f"{difference(loaded, menu):.1f}")
        self.keys("fn+b,wait:2500")
        self.picture("8-menu-closed")
        self.keys("fn+select,wait:1500")
        self.result("runs after Fn+Select", self.running())
        if self.running():
            self.close_timed()

    @staticmethod
    def is_state(path: str) -> bool:
        return path.endswith(".yss") or "/states/" in path


def main(argv: list[str] | None = None) -> int:
    ap = argparse.ArgumentParser(description=__doc__.splitlines()[0])
    ap.add_argument("--console", choices=tuple(HOSTS), required=True)
    ap.add_argument("--game", type=int, default=1, help="the position in the list")
    ap.add_argument("--intro", type=int, default=60, help="seconds before the first button")
    ap.add_argument("--play", default="a,wait:3000,a,wait:3000,start,wait:3000,a,wait:5000",
                    help="a `lume dev keys` sequence that goes from the title to the game")
    ap.add_argument("--shots", type=Path)
    args = ap.parse_args(argv)
    c = SaturnCheck(args.console, HOSTS[args.console], args.shots)
    if c.running():
        raise SystemExit(f"{args.console}: a game is open: nothing was done")
    if not c.games(SYSTEM):
        raise SystemExit(f"{args.console}: no Saturn game on the card")
    c.sh(aside_command(SYSTEM))
    try:
        with tempfile.TemporaryDirectory(dir="cache/tmp") as tmp:
            c.folder = Path(tmp)
            c.check(args.game, args.intro, args.play)
    finally:
        if c.running():
            c.close()
        c.sh(back_command(SYSTEM))
        for f in sorted(c.written(SYSTEM) - c.before[SYSTEM]):      # there was no folder to put back
            c.sh(f"rm -f {shlex.quote(f)}")
        c.lists_back()
        c.sh("lume-index ; sync")
    c.result("the saves are back", c.written(SYSTEM) == c.before[SYSTEM])
    print(f"{args.console}: {c.passed} passed, {c.failed} failed")
    return 1 if c.failed else 0


if __name__ == "__main__":
    raise SystemExit(main())
