"""Device test: the R36S GPU sleeps, its clock changes, it wakes (change r36s-gpu-wake).

On a kernel without patch 0038 a change of rate while the GPU is runtime suspended makes the next
wake fail (`failed to get ack on domain 'gpu'`) and, within seconds, panics the console. This test
makes thousands of those changes on purpose, so on an unfixed kernel it CRASHES the console: run it
only with the user near, with no game open. It writes nothing to the card.

    uv run python tests/device/gpu_wake.py --host <addr> --yes [--wakes 5000] [--arm asleep480 ...]

Arms: asleep480 and asleep520 change the clock with the GPU asleep (the fault); awake480 makes the
same changes with it held awake (the control, good on any kernel). Exit 0: every arm reached its
wakes with no missing ack. The clock settings of the console go back at the end.
"""
from __future__ import annotations

import argparse
import re
import subprocess
import sys

GPU = "/sys/devices/platform/ff400000.gpu"
DEVFREQ = "/sys/class/devfreq/ff400000.gpu"
ARMS = {"asleep480": (False, 480), "asleep520": (False, 520), "awake480": (True, 480)}
LOW = 200
MENU_MAX = 480
SAMPLE = re.compile(r"^wakes=(\d+) acks=(\d+)$")


def script(arm: str, wakes: int) -> str:
    """The console side. A wake is the close of the render node, as in the panic of boot 38; the
    count is the one of the power domain, not of the loop."""
    awake, top = ARMS[arm]
    hold = f"echo on > {GPU}/power/control" if awake else ":"
    free = f"echo auto > {GPU}/power/control ; usleep 80000" if awake else ":"
    # lume-power's state (power/state since lume-integration 3.2; power.state on an older image)
    return f"""grep -qs '^scenario game' /run/lume/power/state /run/lume/power.state && {{ echo game ; exit 4 ; }}
used() {{ awk '$1 == "S0" {{ print $3 }}' /sys/kernel/debug/pm_genpd/gpu/idle_states ; }}
acks() {{ dmesg | grep -c "failed to get ack on domain 'gpu'" ; }}
{hold}
echo {top}000000 > {DEVFREQ}/max_freq && echo userspace > {DEVFREQ}/governor || exit 3
{free}
start=$(used) ; before=$(acks) ; w=0
while [ $w -lt {wakes} ] ; do
  i=0
  while [ $i -lt 10 ] ; do
    for f in {LOW} {top} ; do
      {hold} ; echo ${{f}}000000 > {DEVFREQ}/userspace/set_freq ; {free}
      : < /dev/dri/renderD128 ; usleep 70000
    done
    i=$((i+1))
  done
  w=$(($(used) - start)) ; a=$(($(acks) - before))
  echo "wakes=$w acks=$a"
  [ $a -eq 0 ] || break
done
echo finished"""


RESTORE = (f"echo on > {GPU}/power/control ; echo simple_ondemand > {DEVFREQ}/governor ; "
           f"echo {MENU_MAX}000000 > {DEVFREQ}/max_freq ; echo auto > {GPU}/power/control")


def verdict(lines: list[str], wanted: int) -> tuple[bool, str]:
    """(passed, why) from what the console printed."""
    samples = [m for m in map(SAMPLE.match, (s.strip() for s in lines)) if m]
    wakes, acks = (int(samples[-1][1]), int(samples[-1][2])) if samples else (0, 0)
    if "game" in (s.strip() for s in lines):
        return False, "a game is open: nothing was done"
    if acks:
        return False, f"{acks} missing ack(s) in {wakes} wakes"
    if not any(s.strip() == "finished" for s in lines):
        return False, f"the console stopped answering after {wakes} wakes (panic?)"
    if wakes < wanted:
        return False, f"only {wakes} of {wanted} wakes"
    return True, f"{wakes} wakes, no missing ack"


def main(argv: list[str] | None = None) -> int:
    from lume_tool.dev import ssh_argv

    ap = argparse.ArgumentParser(description=__doc__.splitlines()[0])
    ap.add_argument("--host", required=True)
    ap.add_argument("--wakes", type=int, default=5000)
    ap.add_argument("--arm", action="append", choices=ARMS, help="repeatable (default: all)")
    ap.add_argument("--yes", action="store_true", help="accept that an unfixed kernel crashes")
    args = ap.parse_args(argv)
    if not args.yes:
        ap.error("this crashes a console whose kernel has no fix: run it with --yes, the user near")
    failed = 0
    for arm in args.arm or ARMS:
        lines = []
        p = subprocess.Popen(ssh_argv(args.host, script(arm, args.wakes)), stdout=subprocess.PIPE,
                             stderr=subprocess.STDOUT, text=True)
        for line in p.stdout:
            lines.append(line)
            if len(lines) % 25 == 0:
                print(f"{arm}: {line.strip()}", flush=True)
        p.wait()
        ok, why = verdict(lines, args.wakes)
        print(f"{arm}: {'PASS' if ok else 'FAIL'}: {why}", flush=True)
        failed += not ok
        if not ok and "answering" in why:
            return 1
        subprocess.run(ssh_argv(args.host, RESTORE), capture_output=True, timeout=30)
    return 1 if failed else 0


if __name__ == "__main__":
    sys.exit(main())
