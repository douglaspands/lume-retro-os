"""A game opened as soon as the launcher shows up after a boot (fast-boot D6).

Reboots, waits only for the launcher's first frame and opens a game while the lists, the network
and the rest are still starting. The game must have what it uses: its first frame, sound playing,
a controller open and its save folder writable. Then it is closed and the boot must end well.

The saves, the states and gamelist.xml of the system are put back at the end (splash_time.Card).
No game is named.

    early_game.py --console r36s --host 10.55.237.17 --runs 2 nes:1
"""

import argparse
import sys
import time
from pathlib import Path
from types import SimpleNamespace

sys.path.insert(0, str(Path(__file__).resolve().parent))

import boot_timing  # noqa: E402
from boot_timing import push  # noqa: E402
from splash_time import FIRST, LOG, Card, tuning_ab  # noqa: E402

from lume_tool import dev, dev_run  # noqa: E402

FIRST_FRAME = "/run/user/1000/lume/boot-first-frame"
LAUNCHER_WAIT = 90.0
SOUND = "cat /proc/asound/card*/pcm*p/sub*/status 2>/dev/null | grep -c 'state: RUNNING' || true"
PADS = "for p in $(pidof retroarch); do ls -l /proc/$p/fd 2>/dev/null; done | grep -c /dev/input/event || true"
WRITABLE = "f=/storage/saves/.early-game; su game -s /bin/sh -c \"echo x > $f\" && rm -f $f && echo yes || echo no"


def wait_launcher(remote, old_id: str) -> float:
    """Uptime when the launcher of a NEW boot was seen on the screen."""
    end = time.monotonic() + LAUNCHER_WAIT
    cmd = f"cat /proc/sys/kernel/random/boot_id; [ -e {FIRST_FRAME} ] && cut -d' ' -f1 /proc/uptime || true"
    while time.monotonic() < end:
        try:
            lines = remote.run(cmd).split()
        except push.PushError:
            lines = []
        if len(lines) == 2 and lines[0] != old_id:
            return float(lines[1])
        time.sleep(0.2)
    raise SystemExit("the launcher did not come back")


def one(args, remote, ab, system: str, pos: int) -> int:
    failed = 0

    def check(what: str, ok: bool, detail: str = "") -> None:
        nonlocal failed
        failed += not ok
        print(f"  {'PASS' if ok else 'FAIL'} {what}{': ' + detail if detail else ''}", flush=True)

    _, old_id = boot_timing.identity(remote)
    remote.run(boot_timing.REBOOT)
    seen = wait_launcher(remote, old_id)
    ctx = dev_run.Context(args.host, console=args.console)
    ab.open_game(ctx, SimpleNamespace(system=system, position=pos, process="any", core=None))
    opened = float(remote.run("cut -d' ' -f1 /proc/uptime"))
    time.sleep(args.hold)
    first = FIRST.search(remote.run(f"cat {LOG}"))
    check("the game drew", first is not None,
          f"launcher seen at {seen:.1f} s, game started by {opened:.1f} s, first frame after {first[1] if first else '-'} ms")
    check("sound playing", int(remote.run(SOUND)) > 0)
    check("a controller open", int(remote.run(PADS)) > 0)
    check("the save folder takes a file", "yes" in remote.run(WRITABLE))
    ab.close_game(ctx)
    boot_timing.wait_boot_log(remote, time.sleep, time.monotonic)
    end = time.monotonic() + 60
    done = False
    while not done and time.monotonic() < end:
        done = "yes" in remote.run("[ ! -e /run/lume/playlists.done ] || echo yes")
        time.sleep(1)
    check("the lists were made after the game", done)
    crashed = remote.run("rc-status --crashed 2>/dev/null || true").strip()
    check("no crashed service", not crashed, crashed)
    return failed


def main() -> int:
    ap = argparse.ArgumentParser(description=__doc__.splitlines()[0])
    ap.add_argument("game", help="SYSTEM:POSITION")
    ap.add_argument("--console", choices=("ga36", "r36s"), required=True)
    ap.add_argument("--host", required=True)
    ap.add_argument("--runs", type=int, default=2)
    ap.add_argument("--hold", type=float, default=14.0, help="seconds the game stays open")
    args = ap.parse_args()
    dev.which_console(args.host, args.console)
    system, _, pos = args.game.partition(":")
    remote, ab, card = push.Remote(args.host), tuning_ab(), Card(args.host, [system])
    failed = 0
    try:
        for n in range(args.runs):
            print(f"boot {n + 1} of {args.runs}", flush=True)
            failed += one(args, remote, ab, system, int(pos))
    finally:
        print(card.put_back())
    print(f"failures: {failed}")
    return 1 if failed else 0


if __name__ == "__main__":
    raise SystemExit(main())
