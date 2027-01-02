"""A test on a console starts with nothing else running there, and leaves nothing of its own.

Ending the ssh client on the PC does not end its command on the console: the connection is shared and stays. In the
night of 2026-12-31 the readers and loops left that way took a third of an idle R36S, and the measures of both consoles
were thrown away. So:
- Around refuses to start with a watcher of any test alive, or with an idle console that works or starts processes, and
  at the end tells what is still there. It also keeps and compares the user's configuration (config_watch.py).
- Watcher is a command that lives on a line each second from the PC, as in link_guard.py of the link session.
"""

from __future__ import annotations

import subprocess
import threading
import time
from collections.abc import Callable

from config_watch import ConfigWatch

BUSIEST = 6.0            # % of all the processors, with the launcher on the screen
MOST_BORN = 5.0          # processes started per second
WINDOW = 10              # s of each reading
BEAT_LOST = 15           # s without a word of the PC: the watcher ends
MARK = "lume-bench-watch"
# the last letter in brackets: a search does not find itself. The folder of the benches, the watchers of these tests and
# of the matches (the loop of before 2026-12-31 too), and any reader of a gamepad
TRACES = ("lume-driver-a[b]", "lume-bench-watc[h]", "lume-link-watc[h]", "n -lt 720[0]", "cat /dev/inpu[t]")
FIND = " ; ".join(f"pgrep -l -f '{x}' || true" for x in TRACES)
READ = f"cat /proc/stat ; sleep {WINDOW} ; echo AGAIN ; cat /proc/stat"
OWN = 2                  # the sleep and the second cat of READ
NAMES = "ps -o comm | sort | uniq -c | sort -rn | head -n 5"


def found(sh: Callable[[str], str]) -> dict[int, str]:
    """pid -> name of what a test left, or of another one that runs."""
    rows = (x.split(None, 1) for x in sh(FIND).splitlines())
    return {int(r[0]): r[1] if len(r) > 1 else "?" for r in rows if r and r[0].isdigit()}


def told(left: dict[int, str]) -> str:
    return f"{len(left)}: " + ", ".join(f"{name} {pid}" for pid, name in sorted(left.items())[:8])


def use(text: str) -> tuple[float, float]:
    """(% of the processors in use, processes started per second) between the two readings of READ."""
    def one(part: str) -> tuple[int, int, int]:
        rows = {r[0]: [int(v) for v in r[1:]] for ln in part.splitlines() if (r := ln.split()) and r[0] in ("cpu", "processes")}
        n = rows["cpu"][:8]                              # guest time is in user already
        return sum(n) - n[3] - n[4], sum(n), rows["processes"][0]
    a, b = map(one, text.split("AGAIN"))
    return 100.0 * (b[0] - a[0]) / ((b[1] - a[1]) or 1), max(0, b[2] - a[2] - OWN) / WINDOW


def quiet(sh: Callable[[str], str], tries: int = 3) -> None:
    """SystemExit when the console is not at rest. More than one reading: a list may still be being made."""
    if left := found(sh):
        raise SystemExit(f"another test runs, or left programs on the console ({told(left)}): nothing was done")
    for _ in range(tries):
        busy, born = use(sh(READ))
        print(f"at rest: {busy:.1f}% of the processors, {born:.1f} new processes/s", flush=True)
        if busy <= BUSIEST and born <= MOST_BORN:
            return
    raise SystemExit(f"the console is not at rest (at most {BUSIEST:g}% and {MOST_BORN:g}/s): nothing was done; most of:\n"
                     + sh(NAMES).rstrip())


def nothing_left(sh: Callable[[str], str], playing: bool = False, seconds: float = 20) -> bool:
    """What the test started has ended; the guard of a bench looks every 10 s, so it is waited for."""
    end = time.monotonic() + seconds
    while True:
        # a game of the user opened during the loop runs from the folder of the bench, and is the user's
        left = {pid: name for pid, name in found(sh).items() if not (playing and name == "retroarch")}
        if not left or time.monotonic() >= end:
            break
        time.sleep(1)
    print(f"THE TEST LEFT PROGRAMS ON THE CONSOLE ({told(left)})" if left else "nothing of the test runs on the console", flush=True)
    return not left


class Around:
    """The start and the end of a test that opens games."""

    def __init__(self, sh: Callable[[str], str], argv: Callable[[str], list[str]], console: str):
        quiet(sh)
        self.sh, self.config = sh, ConfigWatch(argv, console)

    def end(self, playing: bool = False) -> bool:
        clean = nothing_left(self.sh, playing)
        return self.config.end(playing) and clean


class Watcher(threading.Thread):
    """A command on the console that lives only while this program says so: a line each second, `end` at the end."""

    def __init__(self, argv: list[str]):
        super().__init__(daemon=True)
        self.over = threading.Event()
        self.reader = subprocess.Popen(argv, stdin=subprocess.PIPE, stdout=subprocess.PIPE)
        self.beater = threading.Thread(target=self._beat, daemon=True)
        self.beater.start()

    def _beat(self) -> None:
        try:
            while True:
                self.reader.stdin.write(b"beat\n")
                self.reader.stdin.flush()
                if self.over.wait(1):
                    break
            self.reader.stdin.write(b"end\n")
            self.reader.stdin.close()
        except OSError:          # it ended by itself
            pass

    def stop(self) -> None:
        """Ends it on the console and waits for that; one that does not answer ends BEAT_LOST s from here."""
        self.over.set()
        self.beater.join(5)
        try:
            self.reader.wait(5)
        except subprocess.TimeoutExpired:
            self.reader.terminate()
            self.reader.wait()


def pad_loop(event: str) -> str:
    """The raw events of a gamepad, while the PC speaks."""
    return (f": {MARK} ; cat /dev/input/{event} & r=$! ; exec >&- 2>&- ; trap 'kill $r' EXIT ; trap 'exit 0' HUP INT TERM ; "
            f"while read -r -t {BEAT_LOST} beat && [ \"$beat\" != end ] ; do : ; done")
