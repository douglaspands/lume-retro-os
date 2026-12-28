#!/usr/bin/env python3
"""Device check of the picture defaults on one console: the smoothing (picture-smoothing 3.2) and
the borders of the handhelds (launcher-adjustments 25.4).

For each system, the first --games of the launcher's list that have no save and no state: the
game opens, runs, closes, and its speed is read. Where every game has one, the saves and states of
the system wait in a folder of their own and come back in the end. A game
below full speed is measured again with the smoothing off (the console's option, put back after),
so the cost is told apart from a game that is slow by itself. On a system with a border, the
screen outside of the picture is compared with the art; a card with frames of its own for a system
(system/lume/frames) shows those instead, and is left out of this.

No game is named: games are positions in the list, and only counts are printed. The pictures of
--shots may show a game: they stay under cache/. What the check writes on the card goes back.

    .venv/bin/python tests/device/picture_check.py --console r36s [--systems gb gbc] [--games 2]
"""
from __future__ import annotations

import argparse
import json
import re
import shlex
import sys
import tempfile
import time
from pathlib import Path

sys.path.insert(0, str(Path(__file__).resolve().parent))
from msx_check import HOSTS, RUN_S, Check, speed_ok  # noqa: E402

REPO = Path(__file__).resolve().parents[2]
CATALOG = REPO / "aports/lume-games/files/usr/share/lume/systems.json"
ART = REPO / "aports/lume-games/files/usr/share/lume/borders"
OPTIONS = "/storage/system/lume/systems"
FRAMES = "/storage/system/lume/frames"      # the player's own frames, for each game
ASIDE = "/storage/system/picture-check"
FOLDERS = ("saves", "states")
# width / height of the picture of each system with a border (prototipo/borders/draw.py)
SHAPES = {"gb": 160 / 144, "gbc": 160 / 144, "gba": 240 / 160, "ngp": 160 / 152, "ngpc": 160 / 152,
          "wonderswan": 224 / 144, "wonderswan-up": 144 / 224, "tamagotchi": 1.0, "psp": 480 / 272}
NEAR = 8           # of 255, the mean difference of a bar that shows the art


def bars(shape: float, width: int = 640, height: int = 480) -> list[tuple[int, int, int, int]]:
    """The two bars a picture of this shape leaves, 2 px away from the picture."""
    w, h = min(width, height * shape), min(height, width / shape)
    if w < width - 4:
        side = int((width - w) / 2) - 2
        return [(0, 0, side, height), (width - side, 0, width, height)]
    side = int((height - h) / 2) - 2
    return [(0, 0, width, side), (0, height - side, width, height)]


def border_difference(png: Path, name: str) -> float:
    """The mean difference between the bars of the screen and the art `name`."""
    from PIL import Image, ImageChops, ImageStat

    shot, art = Image.open(png).convert("RGB"), Image.open(ART / f"{name}.png").convert("RGB")
    diffs = [ImageStat.Stat(ImageChops.difference(shot.crop(b), art.crop(b))).mean for b in bars(SHAPES[name])]
    return max(sum(d) / 3 for d in diffs)


def untouched(games: list[str], written: set[str]) -> list[int]:
    """The positions (from 1) of the games with no file of their own among `written`."""
    stems = {Path(f).name for f in written}
    return [i for i, g in enumerate(games, 1) if not any(s.startswith(Path(g).stem) for s in stems)]


def without_names(lines: list[str]) -> list[str]:
    """Log lines with no quoted text and no path: those may name a game."""
    return [re.sub(r"\"[^\"]*\"|'[^']*'|/.*", "*", line).strip() for line in lines]


def aside_command(system: str) -> str:
    """Moves the saves and the states of the system away, on the same card."""
    return f"mkdir -p {ASIDE} ; " + " ; ".join(
        f"[ ! -d /storage/{d}/{system} ] || [ -e {ASIDE}/{d}-{system} ] || mv /storage/{d}/{system} {ASIDE}/{d}-{system}"
        for d in FOLDERS) + " ; sync"


def back_command(system: str) -> str:
    """Puts them back in the place of what the check wrote."""
    return " ; ".join(
        f"[ ! -d {ASIDE}/{d}-{system} ] || {{ rm -rf /storage/{d}/{system} ; mv {ASIDE}/{d}-{system} /storage/{d}/{system} ; }}"
        for d in FOLDERS) + f" ; rmdir {ASIDE} 2>/dev/null ; sync"


class PictureCheck(Check):
    why = ""                       # why the last game gave no speed

    def running(self) -> bool:
        return bool(self.sh("pidof retroarch PPSSPPSDL || true").strip())

    def measure(self, system: str, position: int, look: str | None) -> tuple[bool, bool, float | None, float | None]:
        """(opened and closed, full speed, fps, border difference) of one run."""
        self.log.mark_log()
        self.driver.open(system, position)
        if not self.until(self.running, 40):
            return False, False, None, None
        began = self.log.uptime()
        time.sleep(RUN_S)
        fps, nominal, self.why = self.log.alone_speed(began) if system != "psp" else (None, None, "")
        if not self.running():         # back at the launcher by itself: it did not open
            errors = without_names(self.log.log_since_mark("grep -F '[ERROR]'"))
            print(f"     {system}: a game closed by itself: {' | '.join(errors[-3:]) or 'no error in the log'}", flush=True)
            if self.shots:            # the whole log names the game: private, like the pictures
                self.shots.mkdir(parents=True, exist_ok=True)
                (self.shots / f"{self.console}-{system}-{position}.log").write_text(
                    "\n".join(self.log.log_since_mark("tail -n 200")))
            self.driver.wait_ready()
            return False, False, None, None
        diff = self.border(system, position, look) if look else None
        return self.close(), speed_ok(fps, nominal), fps, diff

    def border(self, system: str, position: int, name: str) -> float:
        with tempfile.TemporaryDirectory(dir="cache/tmp") as tmp:
            png = Path(tmp) / "shot.png"
            self.dev.cmd_shot(self.host, png)
            if self.shots:
                self.shots.mkdir(parents=True, exist_ok=True)
                (self.shots / f"{self.console}-{system}-{position}.png").write_bytes(png.read_bytes())
            names = [n for n in (name, f"{name}-up") if n in SHAPES]
            return min(border_difference(png, n) for n in names)

    def without_smoothing(self, system: str, position: int) -> float | None:
        file = f"{OPTIONS}/{system}.toml"
        keep = f"{file}.lume-check"
        self.sh(f"mkdir -p {OPTIONS} ; [ ! -f {file} ] || cp {file} {keep} ; echo 'smooth = \"off\"' > {file}")
        try:
            return self.measure(system, position, None)[2]
        finally:
            self.sh(f"if [ -f {keep} ] ; then mv {keep} {file} ; else rm -f {file} ; fi ; sync")

    def system(self, entry: dict, count: int) -> None:
        system = entry["id"]
        games = self.games(system)
        positions = untouched(games, self.before[system])[:count]
        if positions or not games:
            if not games:
                print(f"SKIP {system}: no game on the card", flush=True)
                return
            return self.play(entry, positions)
        self.sh(aside_command(system))
        try:
            self.play(entry, list(range(1, len(games) + 1))[:count])
        finally:
            if self.running():
                self.close()
            self.sh(back_command(system))
        self.result(f"{system}: the saves are back", self.written(system) == self.before[system])

    def play(self, entry: dict, positions: list[int]) -> None:
        system = entry["id"]
        look = "psp" if system == "psp" else entry.get("border")
        if look and self.sh(f"ls {FRAMES}/{system}/*.png 2>/dev/null || true").strip():
            print(f"SKIP {system}: the border: the card has its own frames", flush=True)
            look = None
        ok = fast = drawn = 0
        slow = []
        unread = []
        worst = None
        for pos in positions:
            good, full, fps, diff = self.measure(system, pos, look)
            if good and not fps:
                unread.append(self.why)
            ok += good
            fast += full
            if diff is not None:
                drawn += diff <= NEAR
                worst = max(worst or 0.0, diff)
            if good and not full and fps and entry.get("smooth") == "soft":
                slow.append((fps, self.without_smoothing(system, pos)))
        n = len(positions)
        self.result(f"{system}: opens and closes", ok == n, f"{ok} of {n}")
        if system != "psp":            # no fps from PPSSPP in these rows
            self.result(f"{system}: full speed", fast == n,
                        f"{fast} of {n}" + "".join(f"; {a:.1f} fps smoothed, {f'{b:.1f}' if b else '?'} not" for a, b in slow)
                        + "".join(f"; not measured: {w}" for w in unread))
        if worst is not None:
            self.result(f"{system}: the border is the art", drawn == n, f"{drawn} of {n}, difference up to {worst:.1f}")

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
    ap.add_argument("--systems", nargs="+", help="default: every system of RetroArch and the PSP")
    ap.add_argument("--games", type=int, default=2)
    ap.add_argument("--shots", type=Path)
    args = ap.parse_args(argv)
    entries = [s for s in json.loads(CATALOG.read_text())["systems"] if s["id"] not in ("love", "ports", "saturn")]
    if args.systems:
        entries = [s for s in entries if s["id"] in args.systems]
    PictureCheck.systems = tuple(s["id"] for s in entries)
    c = PictureCheck(args.console, HOSTS[args.console], args.shots)
    if c.running():
        raise SystemExit(f"{args.console}: a game is open: nothing was done")
    try:
        for entry in entries:
            try:
                c.system(entry, args.games)
            except Exception as e:      # one system does not stop the night
                c.result(f"{entry['id']}: checked", False, type(e).__name__)
                if c.running():
                    c.close()
    finally:
        c.clean()
    print(f"{args.console}: {c.passed} passed, {c.failed} failed")
    return 1 if c.failed else 0


if __name__ == "__main__":
    raise SystemExit(main())
