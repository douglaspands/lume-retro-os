#!/usr/bin/env python3
"""How long the threads of a console wait for a core (gpu-driver-tuning 8.8). What is measured and how
the threads are grouped is in lume_tool.wake_delay.

    .venv/bin/python tests/device/wake_delay.py --console ga36                          the screen as it is
    .venv/bin/python tests/device/wake_delay.py --console r36s --game snes:1 [--runs 2]

Without --game nothing is opened or changed: it reads the launcher, or the game that is open if
--with-open-game says so. With --game SYSTEM:POSITION it opens that game from the launcher, waits
--warmup, reads and closes it; the saves and states go to an empty folder in RAM, and the play count is
not written (the program that writes it is covered while the game is open). The file of the game is read
twice from the card, without the cache, and must be the same (and the same as --sha256 if given).

It writes nothing on the card, installs nothing and restarts nothing; the system goes on with its own logs. It
refuses to start above --hottest or under 35% of battery. No game is named. --save keeps the raw answer (names of
programs only) under cache/.
"""
from __future__ import annotations

import argparse
import re
import shlex
import signal
import subprocess
import time
from pathlib import Path

from driver_ab import RETROARCH, WORK, DriverBench, start_script
from driver_soak import ALIVE, LOWEST, guard_script, stop
from msx_check import HOSTS
from quiet import nothing_left, quiet

from lume_tool import wake_delay

INDEX = "/usr/bin/lume-index"
NO_COUNT = f'#!/bin/sh\n[ "$1" = --touch ] && exit 0\nexec {WORK}/lume-index "$@"\n'
WROTE = "awk '$3 == \"mmcblk0\" {print $10}' /proc/diskstats"


class Bench(DriverBench):
    def read(self, seconds: int, save: Path | None, armed: bool = True) -> str:
        try:
            r = subprocess.run(self.dev.ssh_argv(self.host, wake_delay.script(seconds, armed=armed)), stdin=subprocess.DEVNULL,
                               capture_output=True, timeout=3 * seconds + 90)
        except subprocess.TimeoutExpired:
            raise SystemExit("the console stopped answering: its guard turns the trace off by itself") from None
        text = r.stdout.decode(errors="replace")
        if save:
            save.parent.mkdir(parents=True, exist_ok=True)
            save.write_text(text)
        reading = wake_delay.parse(text)
        if not armed:
            return wake_delay.weights(reading, armed=False)
        return wake_delay.report(reading, wake_delay.analyse(reading))

    def trace_left(self) -> bool:
        return bool(self.sh(f"ls -d /sys/kernel/tracing/instances/{wake_delay.INSTANCE} 2>/dev/null || true").strip())

    def fit(self, hottest: float) -> None:
        heat = int(self.sh("cat /sys/class/thermal/thermal_zone0/temp")) / 1000
        battery = int(self.sh("cat /sys/class/power_supply/*/capacity 2>/dev/null | head -n 1").strip() or 100)
        if heat >= hottest or battery < LOWEST:
            raise RuntimeError(f"{heat:.0f} C, battery {battery}%: stopped")

    def same_twice(self, system: str, position: int, want: str) -> None:
        path = self.games(system)[position - 1]
        f = shlex.quote(path if path.startswith("/") else f"/storage/roms/{system}/{path}")
        seen = {self.sh(f"sync ; echo 3 > /proc/sys/vm/drop_caches ; sha256sum < {f}").split()[0] for _ in range(2)}
        if len(seen) != 1 or (want and seen != {want}):
            raise SystemExit("the card does not read this game right: choose another position")
        print("the game reads the same twice" + (" and is the file asked for" if want else ""), flush=True)

    def cover(self) -> None:
        self.sh(f"mkdir -p {WORK}/saves {WORK}/states {WORK}/bin-image ; chmod 777 {WORK} {WORK}/saves {WORK}/states ; "
                f"cp {RETROARCH} {WORK}/bin-image/retroarch ; cp {INDEX} {WORK}/lume-index")
        keys = {"savefile_directory": f"{WORK}/saves", "savestate_directory": f"{WORK}/states"}
        self.send(start_script("image", keys, False).encode(), f"{WORK}/start-image", "755")
        self.send(NO_COUNT.encode(), f"{WORK}/no-count", "755")
        self.send(guard_script(lib=INDEX).encode(), f"{WORK}/guard", "755")
        self.sh(f"touch {ALIVE} ; setsid {WORK}/guard < /dev/null > /dev/null 2>&1 &")
        self.mount(f"{WORK}/start-image", RETROARCH)
        self.mount(f"{WORK}/no-count", INDEX)


def main(argv: list[str] | None = None) -> int:
    ap = argparse.ArgumentParser(description=__doc__.splitlines()[0])
    ap.add_argument("--console", choices=tuple(HOSTS), required=True)
    ap.add_argument("--seconds", type=int, default=10, help="each of the three windows")
    ap.add_argument("--runs", type=int, default=1)
    ap.add_argument("--game", metavar="SYSTEM:POSITION")
    ap.add_argument("--sha256", default="", help="what the file of the game must be")
    ap.add_argument("--with-open-game", action="store_true")
    ap.add_argument("--untraced", action="store_true", help="the same reading without the trace, to see what it weighs")
    ap.add_argument("--warmup", type=int, default=30)
    ap.add_argument("--hottest", type=float, default=80.0)
    ap.add_argument("--save", type=Path)
    args = ap.parse_args(argv)
    m = re.fullmatch(r"([a-z0-9-]+):([1-9]\d*)", args.game or "")
    if args.game and not m:
        ap.error("--game is SYSTEM:POSITION")
    if args.game and args.seconds > 40:
        ap.error("with --game a window has at most 40 seconds: the guard of the console would uncover the game")
    Bench.systems = ()                      # none of the user's files is listed
    c = Bench(args.console, HOSTS[args.console], None)
    c.lib = INDEX                           # umount() takes it off together with the emulator
    if c.running() and (args.game or not args.with_open_game):
        raise SystemExit(f"{args.console}: a game is open: nothing was done")
    if c.trace_left() or c.sh(f"[ -e {WORK} ] && echo yes || true").strip():
        raise SystemExit(f"{args.console}: another run is on or left files: nothing was done")
    c.fit(args.hottest)
    if not c.running():
        quiet(c.sh)
    for s in (signal.SIGTERM, signal.SIGHUP):
        signal.signal(s, stop)
    wrote = int(c.sh(WROTE))
    try:
        if m:
            c.same_twice(m[1], int(m[2]), args.sha256)
            c.cover()
            c.log.mark_log()
            c.driver.open(m[1], int(m[2]))
            if not c.until(c.running, 60):
                raise RuntimeError("the game did not open")
            c.pid()
            time.sleep(args.warmup)
        for i in range(1, args.runs + 1):
            c.fit(args.hottest)
            if m:
                c.sh(f"touch {ALIVE}")
                if not c.running():
                    raise RuntimeError("the game closed by itself")
            save = args.save and args.save.with_name(f"{args.save.stem}-{i}{args.save.suffix}")
            print(f"--- {args.console}, {'game ' + args.game if m else 'the screen as it is'}, reading {i}\n{c.read(args.seconds, save, not args.untraced)}\n", flush=True)
    finally:
        if m:
            if c.running() and not c.close():
                print("the game did not close", flush=True)
            time.sleep(2)                   # the count of the game goes to the program that covers it
            c.umount()
            c.sh(f"rm -rf {WORK}")
        nothing_left(c.sh, c.running())
        left = c.trace_left()
        print(f"trace {'LEFT ON THE CONSOLE' if left else 'off and gone'}; the card took {(int(c.sh(WROTE)) - wrote) / 2:.0f} KB "
              "meanwhile, from the system's own logs or anything else", flush=True)
    return 1 if left else 0


if __name__ == "__main__":
    raise SystemExit(main())
