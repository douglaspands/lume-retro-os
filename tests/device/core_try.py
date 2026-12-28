#!/usr/bin/env python3
"""Puts a test build of a core on a console, next to the core of the image, for tuning_ab.py
(emulator-code-tuning D6). It goes to the RAM layer over the system: a reboot takes it away.

    .venv/bin/python tests/device/core_try.py --console ga36 install snes9x2005_plus_try_lume new.so \\
        --like snes9x2005_plus_lume
    .venv/bin/python tests/device/core_try.py --console ga36 remove snes9x2005_plus_try_lume
    .venv/bin/python tests/device/core_try.py --console ga36 ab snes9x2005_plus_try_lume new.so \\
        --like snes9x2005_plus_lume --plan snes-superfx-ga36 [--measure 45]
    .venv/bin/python tests/device/core_try.py --console ga36 superfx

`ab` installs, runs the plan with tuning_ab.py and removes the core at the end, whatever happens; its
report goes to --out, not to docs/tuning (a test build is not a core of the image).
`superfx` prints the positions of the Super FX games in the list of the launcher, the ones the plans
of tuning_ab.py take. No name of a game is printed.
"""
from __future__ import annotations

import argparse
import signal
import subprocess
import sys
from pathlib import Path

from lume_tool import dev, push, tuning

INFO_DIR = tuning.INFO_DIR
CORES_DIR = tuning.CORES_DIR
RAM = "/run/lume/core-try"


def superfx_command() -> str:
    """The records of the index (lume-index: count at 8, records of 32 bytes from 32, offset and
    length of the path at 8 of each) and the two bytes of the header at 7fd5 (LoROM)."""
    return (f"f={tuning.INDEX_DIR}/snes.bin; [ -f $f ] || {{ echo no index; exit 1; }}; mkdir -p {RAM}; "
            "n=$(od -An -tu4 -j8 -N4 $f | tr -d ' '); echo games $n; i=0; "
            "while [ $i -lt $n ]; do set -- $(od -An -tu4 -j$((32 + i * 32 + 8)) -N8 $f); i=$((i + 1)); "
            "p=$(dd if=$f bs=1 skip=$((32 + n * 32 + $1)) count=$2 2>/dev/null); "
            "case \"$p\" in /*) ;; *) p=\"/storage/roms/snes/$p\" ;; esac; "
            "[ -f \"$p\" ] || { echo no file $i; continue; }; "
            f"unzip -p \"$p\" '*.[sS]*' > {RAM}/g 2>/dev/null || continue; "
            f"o=$(($(stat -c %s {RAM}/g) % 1024 + 32725)); "
            f"case $(dd if={RAM}/g bs=1 skip=$o count=2 2>/dev/null | od -An -tx1 | tr -d ' \\n') in "
            f"2013|2014|2015|201a) echo superfx $i ;; esac; done; rm -rf {RAM}")


def main() -> int:
    ap = argparse.ArgumentParser(description=__doc__.split("\n\n")[0])
    ap.add_argument("--console", required=True, choices=("ga36", "r36s"))
    ap.add_argument("what", choices=("install", "remove", "ab", "superfx"))
    ap.add_argument("core", nargs="?", help="id of the test core, ending in _try_lume")
    ap.add_argument("library", nargs="?", type=Path)
    ap.add_argument("--like", help="core of the image whose .info it takes")
    ap.add_argument("--plan", help="ab: the plan of tuning_ab.py")
    ap.add_argument("--measure", type=int, default=45, help="ab: seconds measured in each run")
    ap.add_argument("--out", type=Path, default=Path("cache/tmp/core-try"), help="ab: folder of the report")
    args = ap.parse_args()
    if args.what != "superfx" and not tuning.CORE_RE.fullmatch(args.core or ""):
        ap.error("the id of the test core is needed")
    if args.what != "superfx" and not args.core.endswith("_try_lume"):
        ap.error("the id of a test core ends in _try_lume: a core of the image is never replaced")
    if args.what in ("install", "ab") and not (args.library and tuning.CORE_RE.fullmatch(args.like or "")):
        ap.error("install and ab need the library and --like")
    if args.what == "ab" and not args.plan:
        ap.error("ab needs --plan")
    host = push.cable_host(args.console)
    dev.which_console(host, args.console)
    if args.what == "superfx":
        print(dev.run_capture(host, superfx_command()).strip())
        return 0
    so, info = f"{CORES_DIR}/{args.core}_libretro.so", f"{INFO_DIR}/{args.core}_libretro.info"
    if args.what == "remove":
        dev.run_capture(host, f"rm -f {so} {info}")
        print(f"{args.core} removed")
        return 0
    rc, out = dev._ssh_send(host)(f"cat > {so} && chmod 755 {so} && cp {INFO_DIR}/{args.like}_libretro.info {info}",
                                  args.library.read_bytes())
    print(f"{args.core} installed in RAM" if rc == 0 else f"error: {out.strip()}")
    if rc or args.what == "install":
        return rc
    signal.signal(signal.SIGTERM, lambda *_: sys.exit("stopped"))
    args.out.mkdir(parents=True, exist_ok=True)
    try:
        return subprocess.run([sys.executable, "-u", str(Path(__file__).with_name("tuning_ab.py")), args.plan,
                               "--console", args.console, "--measure", str(args.measure), "--report-dir", str(args.out),
                               "--results", str(args.out / f"{args.console}.jsonl")]).returncode
    finally:
        dev.run_capture(host, f"rm -f {so} {info}")
        print(f"{args.core} removed")


if __name__ == "__main__":
    try:
        sys.exit(main())
    except (dev.DevError, push.PushError) as e:
        print(f"error: {e}", file=sys.stderr)
        sys.exit(1)
