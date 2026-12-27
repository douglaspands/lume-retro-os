#!/usr/bin/env python3
"""The Controls screen of the Lume menu on a console (msx-core 5.5): MSX, MSX2 and ColecoVision.

For each system, on the first game of its list: change the key of A on the grid, see the core take
it with the game open, close and open again, open the same game under another name and packed the
other way (zipped or not), open another game, undo with X, and "Back to default" after two changes.
The player's maps are put back at the end; no game name is printed.

    uv run python tests/device/controls_check.py --console ga36 [--shots DIR]
"""
from __future__ import annotations

import argparse
import io
import shlex
import subprocess
import sys
import time
import zipfile
from pathlib import Path

sys.path.insert(0, str(Path(__file__).resolve().parent))

from msx_check import HOSTS, Check, speed_ok  # noqa: E402

KEYS = "/storage/system/lume/keys"
KEPT = "/storage/system/lume/keys.lume-check"
COPY = "00 lume check copy"
PAUSE = "wait:600"
# End, Reset and the call to another console come before it in the Lume menu
CONTROLS = ",".join(["k:fn", "wait:1200", "k:up*8", PAUSE, *["k:down", PAUSE] * 3, "k:a", "wait:3000"])
LEAVE = f"k:b,{PAUSE},k:fn,wait:1500"


def changed_lines(lines: list[str]) -> list[int]:
    """The number of buttons of the player's file, each time the core read it."""
    return [int(x.split("user file: ")[1].split()[0]) for x in lines if "user file: " in x]


def repack(name: str, data: bytes) -> tuple[str, bytes]:
    """The same game under another name: out of its zip, or in one."""
    if name.lower().endswith(".zip"):
        with zipfile.ZipFile(io.BytesIO(data)) as z:
            games = [n for n in z.namelist() if not n.endswith("/")]
            if len(games) != 1:
                raise ValueError("the zip has more than one file")
            return COPY + Path(games[0]).suffix, z.read(games[0])
    out = io.BytesIO()
    with zipfile.ZipFile(out, "w", zipfile.ZIP_DEFLATED) as z:
        z.writestr("renamed" + Path(name).suffix, data)
    return COPY + ".zip", out.getvalue()


class Controls(Check):
    def files(self) -> dict[str, str]:
        out = self.sh(f"cd {KEYS} 2>/dev/null && for f in *.keys ; do [ ! -f \"$f\" ] || echo \"$f $(tr '\\n' ';' < $f)\" ; done || true")
        return dict(x.split(" ", 1) for x in out.splitlines() if " " in x)

    def read_by_core(self) -> list[int]:
        return changed_lines(self.log.log_since_mark("grep -F 'user file: '"))

    def taken(self, count: int) -> bool:
        return self.until(lambda: self.read_by_core()[-1:] == [count], 6)

    def edit(self, sequence: str, shot: str = "") -> None:
        self.log.mark_log()
        self.keys(CONTROLS)
        if shot:
            self.shot(shot)
        self.keys(sequence)
        time.sleep(0.5)
        self.keys(LEAVE)

    def system(self, system: str) -> None:
        games = self.games(system)
        if not self.result(f"{system}: a game opens", self.open(system, 1)):
            return
        time.sleep(4)
        change = f"k:a,{PAUSE},k:right,{PAUSE},k:a,{PAUSE}"
        self.edit(change, f"{system}-controls")
        files = self.files()
        ok = len(files) == 1 and next(iter(files.values())).startswith("a = ")
        self.result(f"{system}: the change is saved on the card", ok, "; ".join(files.values()))
        self.result(f"{system}: the open game takes it", self.taken(1), str(self.read_by_core()))
        began = self.log.uptime()
        time.sleep(12)
        fps, nominal, _ = self.log.alone_speed(began)
        self.result(f"{system}: full speed with it", speed_ok(fps, nominal), f"{fps} of {nominal}")
        self.close()
        self.result(f"{system}: closed and opened again, it is still there",
                    self.open(system, 1) and self.taken(1), str(self.read_by_core()))
        self.close()

        first = games[0] if games[0].startswith("/") else f"/storage/roms/{system}/{games[0]}"
        data = subprocess.run(self.dev.ssh_argv(self.host, f"cat {shlex.quote(first)}"), capture_output=True, check=True).stdout
        name, data = repack(first, data)
        target = shlex.quote(f"/storage/roms/{system}/{name}")
        subprocess.run(self.dev.ssh_argv(self.host, f"cat > {target} && sync"), input=data, check=True)
        self.sh("lume-index")
        try:
            there = self.until(lambda: len(self.games(system)) == len(games) + 1, 20)
            at = next((n for n, g in enumerate(self.games(system), 1) if COPY in g), 0)
            self.result(f"{system}: the same game with another name and packing has the map",
                        there and at > 0 and self.open(system, at) and self.taken(1), str(self.read_by_core()))
            self.close()
        finally:
            self.sh(f"rm -f {target} ; lume-index ; sync")
        self.until(lambda: len(self.games(system)) == len(games), 20)

        opened = self.open(system, 2)
        time.sleep(3)
        self.result(f"{system}: another game is as it was", opened and not any(self.read_by_core()) and self.files() == files,
                    str(self.read_by_core()))
        self.close()

        self.open(system, 1)
        time.sleep(4)
        self.edit(f"k:x,{PAUSE}")
        self.result(f"{system}: X gives the button its key back", not self.files() and self.taken(0), str(self.read_by_core()))
        two = f"{change},k:down,{PAUSE},{change}"
        self.edit(f"{two},k:up,{PAUSE},k:up,{PAUSE},k:a,{PAUSE},k:up,{PAUSE}", "")
        # the question closes with B in LEAVE: nothing undone yet
        self.result(f"{system}: two changes, the question refused", self.taken(2), str(self.read_by_core()))
        self.edit(f"k:up,{PAUSE},k:a,{PAUSE},k:up,{PAUSE},k:a,{PAUSE}")
        self.result(f"{system}: Back to default undoes both", not self.files() and self.taken(0), str(self.read_by_core()))
        self.result(f"{system}: the game still runs and closes", self.running() and self.close())


def main(argv: list[str] | None = None) -> int:
    ap = argparse.ArgumentParser(description=__doc__.splitlines()[0])
    ap.add_argument("--console", choices=tuple(HOSTS), required=True)
    ap.add_argument("--host")
    ap.add_argument("--shots", type=Path)
    ap.add_argument("--only", action="append", choices=Check.systems)
    args = ap.parse_args(argv)
    c = Controls(args.console, args.host or HOSTS[args.console], args.shots)
    if c.running():
        raise SystemExit(f"{args.console}: a game is open: nothing was done")
    # the player's own maps out of the way, the table of the card stays
    c.sh(f"mkdir -p {KEYS} {KEPT} && {{ mv {KEYS}/*.keys {KEPT}/ 2>/dev/null || true ; }} ; sync")
    try:
        for system in args.only or Check.systems:
            c.system(system)
    finally:
        c.clean()
        c.sh(f"rm -f {KEYS}/*.keys ; {{ mv {KEPT}/*.keys {KEYS}/ 2>/dev/null || true ; }} ; rmdir {KEPT} ; sync")
    print(f"{args.console}: {c.passed} passed, {c.failed} failed")
    return 1 if c.failed else 0


if __name__ == "__main__":
    raise SystemExit(main())
