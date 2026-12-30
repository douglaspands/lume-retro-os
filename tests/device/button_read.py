#!/usr/bin/env python3
"""How often a console reads its controls and what that costs, or which buttons arrive (gpu-driver-tuning 8.9).

    .venv/bin/python tests/device/button_read.py --console ga36                 interval and cost, with the screen as it is
    .venv/bin/python tests/device/button_read.py --console ga36 --press 90      lists the buttons while somebody presses them

It only reads: nothing is written on the card, installed, opened or restarted. The trace is in RAM and is removed at the
end. --press reads the gamepad that lume-input publishes, the one the games see; the Fn is not on it (lume-input keeps
it), so the Fn is proved by the Lume menu and by Fn+Start. It ends after the seconds given, or with
Ctrl+C (or a SIGTERM). --save keeps when each button was pressed and for how long.
"""
from __future__ import annotations

import argparse
import json
import os
import selectors
import signal
import subprocess
import time
from pathlib import Path

from lume_tool import button_read
from lume_tool.dev import run_capture, ssh_argv
from lume_tool.push import cable_host

# the pad of lume-input is on the virtual bus (0006); the source of the same name is not
FIND = r"""awk '/^I:/ { v = /Bus=0006/ } /^N:/ { n = /Gamepad/ } /^H:/ && v && n { for (i = 1; i <= NF; i++) if ($i ~ /event/) { sub(/.*=/, "", $i); print $i; exit } }' /proc/bus/input/devices"""


def presses(host: str, seconds: int, save: Path | None = None) -> int:
    signal.signal(signal.SIGTERM, signal.default_int_handler)
    event = run_capture(host, FIND).strip()
    if not event.startswith("event"):
        raise SystemExit("the gamepad of lume-input is not there")
    seen = button_read.Presses(32 if run_capture(host, "uname -m").startswith("armv7") else 64)
    print(f"press each button once, and then tap one as fast as you can ({seconds} s; Ctrl+C ends)", flush=True)
    # `timeout` ends the reader on the console even if this program or the cable goes away
    p = subprocess.Popen(ssh_argv(host, f"timeout {seconds} cat /dev/input/{event}"), stdin=subprocess.DEVNULL, stdout=subprocess.PIPE)
    end, wait = time.monotonic() + seconds, selectors.DefaultSelector()
    wait.register(p.stdout, selectors.EVENT_READ)
    try:
        while time.monotonic() < end:
            if not wait.select(timeout=1):
                continue
            data = os.read(p.stdout.fileno(), 4096)
            if not data:
                break
            for name in seen.feed(data):
                print(name, end=" ", flush=True)
    except KeyboardInterrupt:
        pass
    finally:
        p.terminate()
        p.wait()
    print("\n" + seen.report())
    if save:
        save.write_text(json.dumps(seen.taps))
    return 1 if seen.missing() or seen.doubled else 0


def main(argv: list[str] | None = None) -> int:
    ap = argparse.ArgumentParser(description=__doc__.splitlines()[0])
    ap.add_argument("--console", choices=("ga36", "r36s"), required=True)
    ap.add_argument("--seconds", type=int, default=10)
    ap.add_argument("--press", type=int, metavar="SECONDS")
    ap.add_argument("--save", type=Path)
    args = ap.parse_args(argv)
    host = cable_host(args.console)
    if args.press:
        return presses(host, args.press, args.save)
    r = subprocess.run(ssh_argv(host, button_read.script(args.seconds)), stdin=subprocess.DEVNULL, capture_output=True,
                       timeout=args.seconds + 60)
    try:
        reads = button_read.parse(r.stdout.decode(errors="replace"))
    except ValueError as e:
        raise SystemExit(str(e)) from None
    print(button_read.report(reads))
    left = run_capture(host, f"ls -d /sys/kernel/tracing/instances/{button_read.INSTANCE} 2>/dev/null || true").strip()
    print("trace", "LEFT ON THE CONSOLE" if left else "off and gone")
    return 1 if left or not reads.gaps_ms or reads.lost else 0


if __name__ == "__main__":
    raise SystemExit(main())
