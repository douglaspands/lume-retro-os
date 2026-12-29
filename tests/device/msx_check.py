#!/usr/bin/env python3
"""Device check of the change msx-core, task 4.1: MSX, MSX2 and ColecoVision on one console.

Runs on whatever the card has: a check with no game or no BIOS file to use fails. For each system: every game (or the first --games) opens from the launcher
in the expected core and machine, runs near full speed and closes; the state shortcuts save and
load; the Fn combinations with Select leave the game running. Then, with the
BIOS files moved aside: an MSX game opens on C-BIOS and refuses the state of the original one,
and a ColecoVision game does not open (the launcher's sheet, kept as a picture). A zip with a text
stored before the game opens the game.

No game is named: games are positions in the launcher's list, and only counts are printed. The
pictures of --shots may show a game: they stay under cache/ and are for the eye only.

What the check changes on the card it puts back in the end, also after a failure or Ctrl+C: the
BIOS files, the game lists (times played), its own zip and the states and saves it created. A system that has states already
is left out of the state checks.

    .venv/bin/python tests/device/msx_check.py --console r36s [--games 3] [--shots cache/tmp/msx-shots]
"""
from __future__ import annotations

import argparse
import io
import re
import shlex
import subprocess
import sys
import time
import zipfile
from pathlib import Path

sys.path.insert(0, str(Path(__file__).resolve().parent))
import kept_saves  # noqa: E402

HOSTS = {"ga36": "10.55.8.213", "r36s": "10.55.237.17"}
BIOS = "/storage/bios"
ASIDE = f"{BIOS}/.lume-msx-check"
STATES = "/storage/states"
SAVES = "/storage/saves"
FRONTEND_LOG = "/var/log/frontend.log"
CHECK_ZIP = "000 lume zip check.zip"        # sorts before every game: position 1
ORIGINAL = {"msx": ("MSX2+", "MSX2", "MSX"), "msx2": ("MSX2+", "MSX2"), "colecovision": ("COL - ColecoVision",)}
BIOS_FILES = {
    "msx": ("MSX.rom", "MSX2.rom", "MSX2EXT.rom", "MSX2P.rom", "MSX2PEXT.rom", "MSX2PMUS.rom", "PANASONICDISK.rom",
            "PHILIPSDISK.rom"),
    "colecovision": ("coleco.rom",),
}
MACHINE = re.compile(r"\[blueMSX\]: machine '([^']+)'")
STATE_REFUSED = "this state is from another BIOS"
MIN_SPEED = 0.95                            # logd's own limit for a slow game
RUN_S = 20                                  # two samples of the metrics after the first one


def machine_of(lines: list[str]) -> str | None:
    """The machine of the last game opened, from the core's own log line."""
    found = [m.group(1) for m in map(MACHINE.search, lines) if m]
    return found[-1] if found else None


def zip_with_text(game_zip: bytes) -> bytes:
    """The one game of `game_zip` in a new zip, after a text file stored first."""
    out = io.BytesIO()
    with zipfile.ZipFile(io.BytesIO(game_zip)) as src, zipfile.ZipFile(out, "w", zipfile.ZIP_DEFLATED) as dst:
        games = [n for n in src.namelist() if not n.endswith("/")]
        if len(games) != 1:
            raise ValueError("the zip taken as a model has more than one file")
        dst.writestr("a readme.txt", "Not a game.\n")
        dst.writestr("game" + Path(games[0]).suffix, src.read(games[0]))
    return out.getvalue()


def speed_ok(fps: float | None, nominal: float | None) -> bool:
    return bool(fps and nominal) and fps >= MIN_SPEED * nominal


def aside_command(files: tuple[str, ...]) -> str:
    """Moves the BIOS files that exist to a folder beside them."""
    moves = " ; ".join(f"[ ! -f {BIOS}/{f} ] || mv {BIOS}/{f} {ASIDE}/" for f in files)
    return f"mkdir -p {ASIDE} && {{ {moves} ; }} ; sync"


def back_command() -> str:
    """Puts them back; the folder goes only when it is empty."""
    return f"[ ! -d {ASIDE} ] || {{ for f in {ASIDE}/*.rom ; do [ ! -f \"$f\" ] || mv \"$f\" {BIOS}/ ; done ; rmdir {ASIDE} ; }} ; sync"


class Check:
    systems = tuple(ORIGINAL)
    saves_in_ram = False           # True: the test never writes a save on the card

    def __init__(self, console: str, host: str, shots: Path | None):
        sys.path.insert(0, str(Path(__file__).resolve().parent))
        from link_match import Console
        from lume_tool import bench_import, dev
        from lume_tool.dev_game import GameDriver

        self.dev, self.bench = dev, bench_import
        self.console, self.host, self.shots = console, host, shots
        self.failed = self.passed = 0
        # the log and metrics readers of the match test, without its game named by a text
        self.log = Console.__new__(Console)
        self.log.host, self.log.name, self.log.log_mark = host, console, 0
        self.driver = GameDriver(self.sh, self.keys)
        self.before = {s: self.written(s) for s in self.systems}     # the user's own files
        self.lists = {s: self.read_list(s) for s in self.systems}

    def sh(self, cmd: str) -> str:
        return self.dev.run_capture(self.host, cmd)

    def keys(self, sequence: str) -> None:
        self.dev.cmd_keys(self.host, sequence, 80, 80)

    def shot(self, what: str) -> None:
        if self.shots:
            self.shots.mkdir(parents=True, exist_ok=True)
            self.dev.cmd_shot(self.host, self.shots / f"{self.console}-{what}.png")

    def result(self, what: str, ok: bool, detail: str = "") -> bool:
        self.passed += ok
        self.failed += not ok
        print(f"{'PASS' if ok else 'FAIL'} {what}{': ' + detail if detail else ''}", flush=True)
        return ok

    def running(self) -> bool:
        return bool(self.sh("pidof retroarch || true").strip())

    def until(self, what, seconds: float) -> bool:
        end = time.monotonic() + seconds
        while not what():
            if time.monotonic() >= end:
                return False
            time.sleep(0.5)
        return True

    def machine(self) -> str | None:
        return machine_of(self.log.log_since_mark("grep -F '[blueMSX]: machine'"))

    def open(self, system: str, position: int) -> bool:
        """Opens a game and waits for the machine line of the core."""
        self.log.mark_log()
        self.driver.open(system, position)
        return self.until(lambda: self.running() and self.machine() is not None, 30)

    def close(self) -> bool:
        self.driver.close()
        if not self.until(lambda: not self.running(), 15):
            return False
        self.driver.wait_ready()
        return True

    def games(self, system: str) -> list[str]:
        return self.bench.read_index(self.sh, system)

    def core(self) -> str:
        """The core of the last game started, from lume-run's event (cut before the content)."""
        return self.sh("cat /storage/logs/events.log /run/lume/logs/events.pending 2>/dev/null | "
                       "sed 's/ content=.*//' | grep ' game OK ' | grep ' start$' | tail -n 1 | awk '{print $7}'").strip()

    def written(self, system: str) -> set[str]:
        """The states and saves of the system."""
        return set(self.sh(f"find {STATES}/{system} {SAVES}/{system} -type f 2>/dev/null || true").splitlines())

    def read_list(self, system: str) -> bytes | None:
        """The gamelist.xml of the system: the launcher counts there every game the check opens."""
        r = subprocess.run(self.dev.ssh_argv(self.host, f"cat /storage/roms/{system}/gamelist.xml"), capture_output=True)
        return r.stdout if r.returncode == 0 else None

    def lists_back(self) -> None:
        for system, data in self.lists.items():
            path = f"/storage/roms/{system}/gamelist.xml"
            if data is not None:
                subprocess.run(self.dev.ssh_argv(self.host, f"cat > {path}.lume-check && mv {path}.lume-check {path}"),
                               input=data, check=True)

    # --- the checks -----------------------------------------------------------------------

    def every_game(self, system: str, count: int, core: str, only: set[str] | None = None) -> None:
        positions = chosen(self.games(system), count, only)
        n = len(positions)
        opened = right = fast = closed = 0
        for pos in positions:
            if not self.open(system, pos):
                self.shot(f"{system}-{pos}-not-open")
                if self.running():
                    self.close()
                continue
            opened += 1
            right += self.machine() == ORIGINAL[system][0] and self.core() == core
            began = self.log.uptime()
            time.sleep(RUN_S)
            fps, nominal, _ = self.log.alone_speed(began)
            fast += speed_ok(fps, nominal)
            self.shot(f"{system}-{pos}")
            closed += self.close()
        self.result(f"{system}: every game opens", opened == n and n > 0, f"{opened} of {n}")
        self.result(f"{system}: in {core}, on {ORIGINAL[system][0]}", right == n, f"{right} of {n}")
        self.result(f"{system}: full speed", fast == n, f"{fast} of {n}")
        self.result(f"{system}: every game closes", closed == n, f"{closed} of {n}")

    def shortcuts(self, system: str) -> None:
        if any(f.startswith(f"{STATES}/") for f in self.before[system]):
            self.result(f"{system}: states", False, "the system has states already: nothing was saved")
            return
        if not self.result(f"{system}: a game for the states", self.open(system, 1)):
            return
        time.sleep(8)
        old = self.written(system)
        self.keys("fn+r1")
        self.result(f"{system}: Fn+R1 saves", self.until(lambda: bool(self.written(system) - old), 10))
        time.sleep(2)
        self.keys("wait:1500,fn+l1")
        time.sleep(3)
        self.result(f"{system}: Fn+L1 loads and the game goes on",
                    self.running() and not self.log.log_since_mark(f"grep -F '{STATE_REFUSED}'"))
        # Select opens the on-screen keyboard when released: not inside a combination
        self.keys("fn+select,wait:1500")
        self.shot(f"{system}-after-fn-select")
        self.result(f"{system}: runs after Fn+Select", self.running())
        if self.running():
            self.result(f"{system}: closes after the states", self.close())
        else:
            self.driver.wait_ready()

    def fallback(self) -> None:
        self.sh(aside_command(BIOS_FILES["msx"]))
        ok = self.open("msx", 1)
        machine = self.machine() or "none"
        self.result("msx: opens without the original BIOS", ok and machine.endswith("C-BIOS"), machine)
        if ok:
            time.sleep(6)
            self.shot("msx-cbios")
            self.keys("fn+l1")
            time.sleep(3)
            self.result("msx: the state of the original BIOS is refused",
                        self.running() and bool(self.log.log_since_mark(f"grep -F '{STATE_REFUSED}'")))
            self.close()
        self.sh(back_command())

    def missing(self) -> None:
        self.sh(aside_command(BIOS_FILES["colecovision"]))
        self.driver.open("colecovision", 1)
        time.sleep(4)
        self.shot("colecovision-missing-bios")
        self.result("colecovision: without the BIOS the launcher does not open the game", not self.running())
        self.keys("a")
        self.sh(back_command())
        self.result("colecovision: opens again with the BIOS", self.open("colecovision", 1) and self.close())

    def zipped_text(self) -> None:
        games = self.games("msx")
        first = games[0] if games[0].startswith("/") else f"/storage/roms/msx/{games[0]}"
        model = subprocess.run(self.dev.ssh_argv(self.host, f"cat {shlex.quote(first)}"), capture_output=True, check=True)
        target = shlex.quote(f"/storage/roms/msx/{CHECK_ZIP}")
        subprocess.run(self.dev.ssh_argv(self.host, f"cat > {target} && sync"), input=zip_with_text(model.stdout), check=True)
        self.sh("lume-index")
        there = self.until(lambda: len(self.games("msx")) == len(games) + 1, 20)
        self.result("msx: a zip with a text before the game opens", there and self.open("msx", 1) and self.close())

    def keep_new(self) -> None:
        """The saves that appeared during the run are never deleted: see kept_saves."""
        new = {f for system, before in self.before.items() for f in self.written(system) - before}
        if not new:
            return
        when = kept_saves.stamp()
        if not self.saves_in_ram:
            self.sh(kept_saves.keep_files(sorted(new), when) + " ; sync")
        kept_saves.report_new(new, "" if self.saves_in_ram else f"{kept_saves.KEPT}/{when}")

    def clean(self) -> None:
        if self.running():
            self.close()
        self.sh(back_command())
        self.lists_back()
        self.keep_new()
        self.sh(f"rm -f {shlex.quote('/storage/roms/msx/' + CHECK_ZIP)} && lume-index ; sync")


def chosen(games: list[str], count: int, only: set[str] | None) -> list[int]:
    """The positions to open, from 1: the first `count` (0: all), or the games named in `only`."""
    if only is None:
        return list(range(1, min(count or len(games), len(games)) + 1))
    return [n for n, game in enumerate(games, 1) if Path(game).stem in only]


def names(path: Path | None) -> set[str] | None:
    return {x.strip() for x in path.read_text(encoding="utf-8").splitlines() if x.strip()} if path else None


def main(argv: list[str] | None = None) -> int:
    ap = argparse.ArgumentParser(description=__doc__.splitlines()[0])
    ap.add_argument("--console", choices=tuple(HOSTS), required=True)
    ap.add_argument("--host")
    ap.add_argument("--core", default="bluemsx_lto_lume")
    ap.add_argument("--games", type=int, default=0, help="games of each system (0: all of them)")
    ap.add_argument("--shots", type=Path)
    ap.add_argument("--only", type=Path, help="a private file with one game per line (its file name without the ending)")
    args = ap.parse_args(argv)
    c = Check(args.console, args.host or HOSTS[args.console], args.shots)
    if c.running():
        raise SystemExit(f"{args.console}: a game is open: nothing was done")
    try:
        for system in ORIGINAL:
            c.shortcuts(system)
            c.every_game(system, args.games, args.core, names(args.only))
        c.fallback()
        c.missing()
        c.zipped_text()
    finally:
        c.clean()
    print(f"{args.console}: {c.passed} passed, {c.failed} failed")
    return 1 if c.failed else 0


if __name__ == "__main__":
    raise SystemExit(main())
