"""The launcher fails 3 times: the PC still reaches the console over the cable (fast-boot 4.4).

The frontend's executable is replaced by one that ends with an error, only in the root's RAM
layer: a reboot brings the launcher back, and this script reboots at the end whatever happened.
The running launcher is killed once, the session starts the bad one twice more and gives up.
Then the USB service restarts, as in a boot whose launcher never came up, and the PC connects
again.

  .venv/bin/python tests/device/frontend_fails.py --host 10.55.237.17
"""
from __future__ import annotations

import argparse
import subprocess
import sys
import time

SSH = ["ssh", "-o", "BatchMode=yes", "-o", "StrictHostKeyChecking=no", "-o", "UserKnownHostsFile=/dev/null",
       "-o", "LogLevel=ERROR", "-o", "ConnectTimeout=3"]
EXE = "/usr/libexec/lume/frontends/lume"
GAVE_UP = "stopped after 3 failures"


def sh(host: str, script: str, timeout: int = 30) -> tuple[int, str]:
    try:
        r = subprocess.run([*SSH, f"root@{host}", script], capture_output=True, text=True, timeout=timeout)
    except subprocess.TimeoutExpired:
        return 255, "timeout"
    return r.returncode, (r.stdout + r.stderr).strip()


def reached(host: str, seconds: float) -> float | None:
    """Seconds until a new ssh connection works, or None after `seconds`."""
    start = time.monotonic()
    while time.monotonic() - start < seconds:
        if sh(host, "true", timeout=6)[0] == 0:
            return time.monotonic() - start
        time.sleep(0.5)
    return None


def main() -> int:
    ap = argparse.ArgumentParser(description=__doc__.splitlines()[0])
    ap.add_argument("--host", required=True)
    host = ap.parse_args().host
    failures = 0

    def check(ok: bool, text: str) -> None:
        nonlocal failures
        failures += not ok
        print(("PASS " if ok else "FAIL ") + text, flush=True)

    if sh(host, "pgrep -x retroarch || pgrep -f '[P]PSSPP'")[0] == 0:
        print("a game is open: close it first")
        return 2
    code, out = sh(host, f"test -x {EXE} && pgrep -x lume-run")
    if code:
        print(f"the launcher is not running: {out}")
        return 2
    before = sh(host, "cat /proc/sys/kernel/random/boot_id")[1]
    try:
        # an rm and a new file: the overlay's upper layer (RAM) hides the packed one
        code, out = sh(host, f"rm {EXE} && printf '#!/bin/sh\\nexit 1\\n' > {EXE} && chmod 755 {EXE}"
                             " && pkill -KILL -x lume-run")
        check(code == 0, f"bad launcher in RAM, the running one killed {out}")
        time.sleep(8)
        code, out = sh(host, f"dmesg | grep '{GAVE_UP}'")
        check(code == 0, f"session gave up: {out[-120:]}")
        code, out = sh(host, "pgrep -x lume-ui; pgrep -x lume-run; true")
        check(not out, f"no launcher running {out}")
        ok = sum(sh(host, "true", timeout=6)[0] == 0 for _ in range(20))
        check(ok == 20, f"ssh with the error screen up: {ok} of 20")
        # the cable from zero with no launcher: detached, the connection falls with the gadget
        sh(host, "setsid sh -c 'sleep 1; rc-service lume-usb restart' > /dev/null 2>&1 < /dev/null &")
        time.sleep(3)
        t = reached(host, 60)
        check(t is not None, "ssh after the USB service restarted without a launcher: "
              + ("never in 60 s" if t is None else f"{t + 3:.1f} s"))
        code, out = sh(host, "rc-service lume-usb status")
        check(code == 0, f"USB service: {' '.join(out.split())}")
    finally:
        sh(host, "sync; reboot")
        time.sleep(10)
        t = reached(host, 90)
        after = sh(host, "cat /proc/sys/kernel/random/boot_id")[1]
        check(t is not None and after != before, "rebooted, the console answers")
        time.sleep(5)
        code, out = sh(host, "pgrep -x lume-ui && test -e /run/user/1000/lume/boot-first-frame")
        check(code == 0, "the launcher is back and drew its first frame")
    print(f"failures: {failures}")
    return 1 if failures else 0


if __name__ == "__main__":
    sys.exit(main())
