#!/usr/bin/env python3
"""The driver of the image under play for a long time, without anybody at the console (gpu-driver-tuning).

The games of a system open one after the other from the launcher until --minutes pass. In each one: the
Lume menu over the game (a tap on Fn) and back, a state saved (Fn+R1) and loaded, and every 30 s
the frames that went by, the memory and the temperature. Each game closes with Fn+Start; one of them is
closed while it still loads. At the end: what the kernel said meanwhile.

    .venv/bin/python tests/device/driver_soak.py --console ga36 --system n64 --games 3,2,5,1,4 \\
        --minutes 30 --env mesa_glthread=true

--env says which variable the emulator must have. The image sets it and this only looks, unless --lib gives a
driver to try, mounted over the image's: then this sets the variable too.
A state is known to have loaded when the memory of the game is again nearer to the saved one: the state is
saved, saved again some seconds later, loaded and saved once more, and the bytes that differ are counted.
--blocks (panfrost) lists the GPU memory of the game by owner and size at every reading, and in the end what grew.
The kernel has the list; the driver only tells it the owners with a debug option on, so this sets one that does
nothing else on a GPU without CSF, but the driver then also unmaps each block it keeps for reuse: not for speed.
Saves and states go to an empty folder in RAM (the emulator is told to use it; nothing is copied there and
nothing is mounted over the user's folders): the user's files are not read, written or moved. What sends the
emulator there is a mount over its program. It goes away in every end of the script, and a guard on the console
takes it away by itself when the script stays silent for GUARD_S (the PC died): no later game saves to RAM. Games are
positions in the launcher's list: no name is printed. Pictures of --shots may show a game: they stay
under cache/. --recover of driver_ab.py puts back what a run cut short left.
"""
from __future__ import annotations

import argparse
import re
import signal
import subprocess
import time
from pathlib import Path

from driver_ab import READ, RETROARCH, WORK, DriverBench, kept_saves, parse_memory, start_script
from msx_check import HOSTS
from quiet import Around

REPO = Path(__file__).resolve().parents[2]
SHOWN = "lume-menu: shown in"
FRAMES = "printf GET_STATUS | nc -u -w1 127.0.0.1 55355 | sed -n 's/.*frames=\\([0-9]*\\).*/\\1/p' | head -n 1"
HOT = 80.0
GUARD_S = 180
LOWEST = 5          # percent of battery: the development limit (the user, 2027-01-01)
ALIVE = f"{WORK}/alive"
GEMS = "cat /sys/kernel/debug/dri/*/gems"
NAMED = {"PAN_MESA_DEBUG": "cs"}
PURGEABLE = 8       # the driver keeps the block for reuse and the kernel may take it


def owners(text: str, pid: int) -> dict[tuple[str, int], tuple[int, int]]:
    """(owner, size of the block) -> (blocks, resident bytes) of one program, from the kernel's list."""
    out: dict[tuple[str, int], tuple[int, int]] = {}
    seen: set[str] = set()      # one block per place: the list shows once for each node of the GPU
    for line in text.splitlines():
        row = line.split(None, 7)
        if len(row) < 7 or not row[0].endswith(f"/{pid}") or row[5] in seen:
            continue
        seen.add(row[5])
        name = "kept for reuse" if int(row[6], 16) & PURGEABLE else (row[7].split(" extent=")[0] if len(row) > 7 else "no name")
        n, size = out.get((name, int(row[3])), (0, 0))
        out[name, int(row[3])] = (n + 1, size + int(row[4]))
    return out


def by_owner(blocks: dict[tuple[str, int], tuple[int, int]]) -> dict[str, tuple[int, int]]:
    out: dict[str, tuple[int, int]] = {}
    for (name, _), (n, size) in blocks.items():
        a, b = out.get(name, (0, 0))
        out[name] = (a + n, b + size)
    return dict(sorted(out.items(), key=lambda i: -i[1][1]))


def grew(first: dict, last: dict) -> list[tuple[str, int, int, int]]:
    """(owner, size of the block, blocks more, bytes more), the largest growth first."""
    rows = [(k[0], k[1], last.get(k, (0, 0))[0] - first.get(k, (0, 0))[0], last.get(k, (0, 0))[1] - first.get(k, (0, 0))[1])
            for k in first.keys() | last.keys()]
    return sorted((r for r in rows if r[2] or r[3]), key=lambda r: (-r[3], r[0], r[1]))


STATE_TRY = """f=$(find {w}/states -type f -name '*.state' -exec ls -t {{}} + | head -n 1)
say() {{ printf "$1" | nc -u -w1 127.0.0.1 55355 ; }}
[ -s "$f" ] || exit 1
cp "$f" {w}/base ; sleep 6 ; say SAVE_STATE ; sleep 3 ; cp "$f" {w}/later
cat {w}/base > "$f" ; say LOAD_STATE ; sleep 1 ; say SAVE_STATE ; sleep 3
echo "$(cmp -l {w}/base {w}/later | wc -l) $(cmp -l {w}/base "$f" | wc -l)"
rm -f {w}/base {w}/later
"""


def guard_script(silent: int = GUARD_S, step: int = 10, lib: str = "") -> str:
    """Runs on the console. Without the file the run ended well and there is nothing to do."""
    return ("#!/bin/sh\n"
            f"while [ -e {ALIVE} ] ; do\n"
            f"\tif [ $(( $(date +%s) - $(stat -c %Y {ALIVE}) )) -ge {silent} ] ; then\n"
            + "".join(f"\t\twhile grep -q ' {x} ' /proc/mounts ; do umount -l {x} || exit 1 ; done\n"
                      for x in (RETROARCH, lib) if x) +
            f"\t\techo 'driver_soak: silent, unmounted' > /dev/kmsg\n\t\texit 0\n\tfi\n"
            f"\tsleep {step}\ndone\n")


def stop(signum, _frame) -> None:
    raise SystemExit(f"stopped by signal {signum}")


def speed(first: tuple[float, int], last: tuple[float, int]) -> float:
    """Frames per second between two readings (seconds, frame)."""
    return (last[1] - first[1]) / (last[0] - first[0]) if last[0] > first[0] else 0.0


def growth(values: list[float]) -> float:
    """MB from the first reading of a game to the last."""
    return values[-1] - values[0] if values else 0.0


def thread_ms(first: str, last: str, frames: int, tick_ms: float = 10.0) -> dict[str, float]:
    """ms of CPU per frame of each thread between two readings of `tid user system name`, the busy ones."""
    def read(text: str) -> dict[str, tuple[int, str]]:
        rows = (x.split(None, 3) for x in text.splitlines())
        return {r[0]: (int(r[1]) + int(r[2]), r[3]) for r in rows if len(r) == 4}
    a, b = read(first), read(last)
    used = {f"{name}/{tid}": (v - a.get(tid, (0, ""))[0]) * tick_ms / max(1, frames) for tid, (v, name) in b.items()}
    return {k: v for k, v in sorted(used.items(), key=lambda i: -i[1]) if v >= 0.2}


class Soak(DriverBench):
    blocks = False

    def frame(self) -> tuple[float, int]:
        for _ in range(5):
            text = self.sh(f"touch {ALIVE} ; cut -d' ' -f1 /proc/uptime ; {FRAMES} || true").split()
            if len(text) == 2:
                return float(text[0]), int(text[1])
        raise RuntimeError("the emulator does not answer")

    def threads(self, pid: int) -> str:
        return self.sh(f"for t in /proc/{pid}/task/* ; do echo ${{t##*/}} $(sed 's/.*) //' $t/stat | cut -d' ' -f12,13) $(cat $t/comm) ; done")

    def temperature(self) -> float:
        return int(self.sh("cat /sys/class/thermal/thermal_zone0/temp")) / 1000

    def shown(self) -> int:
        return int(self.sh(f"grep -cF '{SHOWN}' $(ls -t /storage/logs/frontend/* | head -n 1) || true").strip() or 0)

    def states(self) -> int:
        return int(self.sh(f"find {WORK}/states -type f | wc -l"))

    def battery(self) -> int:
        return int(self.sh("cat /sys/class/power_supply/*/capacity 2>/dev/null | head -n 1").strip() or 100)

    def play(self, system: str, position: int, seconds: float, want: str) -> None:
        self.log.mark_log()
        self.driver.open(system, position)
        if not self.result(f"game {position} opens", self.until(self.running, 60)):
            return
        pid = self.pid()
        time.sleep(20)
        if want:
            env = self.sh(f"tr '\\0' '\\n' < /proc/{pid}/environ | grep -cx '{want}' || true").strip()
            names = self.sh(f"cat /proc/{pid}/task/*/comm").split()
            self.result(f"game {position} has {want}", env == "1", f"{len(names)} threads, GL thread {'yes' if any(n.endswith(':gl0') for n in names) else 'NO'}")
        end = time.monotonic() + seconds
        memory: list[float] = []
        slow = []
        owned: list[dict] = []
        did = False
        while time.monotonic() < end or not did:
            before = self.threads(pid)
            a = self.frame()
            time.sleep(10)
            b = self.frame()
            busy = thread_ms(before, self.threads(pid), b[1] - a[1])
            fps = speed(a, b)
            gpu = parse_memory(self.sh(READ)).get("retroarch", (0, 0))[0] / 1024
            pss = int(re.search(r"^Pss: +(\d+)", self.sh(f"cat /proc/{pid}/smaps_rollup"), re.M)[1]) / 1024
            heat = self.temperature()
            memory.append(pss)
            slow.append(fps)
            print(f"     game {position}: {fps:.1f} frames/s, Pss {pss:.1f} MB, GPU {gpu:.1f} MB, {heat:.0f} C; "
                  f"frames {a[1]} to {b[1]}, ms per frame: " + ", ".join(f"{k.split('/')[0]} {v:.1f}" for k, v in busy.items()), flush=True)
            if self.blocks:
                owned.append(owners(self.sh(GEMS), pid))
                print("       blocks: " + ", ".join(f"{k} {n} = {size / 2**20:.1f} MB" for k, (n, size) in by_owner(owned[-1]).items()), flush=True)
            if heat > HOT or self.battery() < LOWEST:
                raise RuntimeError(f"{heat:.0f} C, battery {self.battery()}%: stopped")
            if not did:
                did = True
                self.menu_and_state(position)
            time.sleep(max(0.0, min(15.0, end - time.monotonic())))
        print(f"     game {position}: slowest {min(slow):.1f} frames/s, memory {growth(memory):+.1f} MB", flush=True)
        if owned:
            # the first reading is before the menu and the state: the second is the start
            for name, size, n, more in grew(owned[min(1, len(owned) - 1)], owned[-1])[:25]:
                print(f"       grew: {name}, blocks of {size} bytes: {n:+d}, {more / 2**20:+.2f} MB", flush=True)
        self.shot(f"soak-{system}-{position}-{int(time.time())}")
        began = time.monotonic()
        closed = self.close()
        self.result(f"game {position} closes and the launcher is back", closed, f"{time.monotonic() - began:.1f} s")

    def menu_and_state(self, position: int) -> None:
        shown = self.shown()
        self.keys("k:fn,wait:2000")
        # under the menu the emulator is frozen and does not answer; an answer must be the same frame
        answers = self.sh(f"touch {ALIVE} ; {FRAMES} ; sleep 2 ; {FRAMES} ; true").split()
        self.keys("k:fn,wait:1500")
        c = self.frame()
        time.sleep(2)
        d = self.frame()
        self.result(f"game {position} stands still under the Lume menu and goes on after it",
                    len(set(answers)) <= 1 and speed(c, d) > 20, f"{len(answers)} answers with it open, {speed(c, d):.0f} frames/s after")
        states = self.states()
        self.keys("fn+r1,wait:4000")
        self.result(f"game {position} saves a state", self.states() > states, "in RAM")
        # Fn+L1 looks for the file in the user's folder and finds none: the command it would send
        counts = [int(x) for x in self.sh(f"touch {ALIVE} ; sh {WORK}/state-try || true").split()]
        self.result(f"game {position} loads it", len(counts) == 2 and counts[1] < counts[0] and self.running(),
                    "bytes that differ from the saved state: " + " later, ".join(map(str, counts)) + " after loading")
        e = self.frame()
        time.sleep(3)
        self.result(f"game {position} goes on after the state", speed(e, self.frame()) > 20)
        # the line reaches the card some seconds later
        self.result(f"the Lume menu showed over game {position}", self.until(lambda: self.shown() > shown, 40))


def main(argv: list[str] | None = None) -> int:
    ap = argparse.ArgumentParser(description=__doc__.splitlines()[0])
    ap.add_argument("--console", choices=tuple(HOSTS), required=True)
    ap.add_argument("--system", default="n64")
    ap.add_argument("--games", default="1")
    ap.add_argument("--minutes", type=float, default=30)
    ap.add_argument("--env", default="", metavar="KEY=VALUE")
    ap.add_argument("--lib", type=Path, help="a driver to try, mounted over the image's")
    ap.add_argument("--blocks", action="store_true", help="the GPU memory by owner and size (panfrost)")
    ap.add_argument("--shots", type=Path)
    args = ap.parse_args(argv)
    Soak.systems = (args.system,)
    c = Soak(args.console, HOSTS[args.console], args.shots)
    c.blocks = args.blocks
    if args.blocks and "created-by" not in c.sh(f"{GEMS} 2>/dev/null || true"):
        raise SystemExit(f"{args.console}: the kernel does not list the GPU blocks")
    if c.running():
        raise SystemExit(f"{args.console}: a game is open: nothing was done")
    if c.sh(f"[ -e {WORK} ] && echo yes || true").strip():
        raise SystemExit(f"{args.console}: another run left files: use --recover of driver_ab.py first")
    c.lib = c.sh("ls /usr/lib/libgallium-*.so").strip() if args.lib else ""      # none: the driver of the image
    if len(c.lib.split()) > 1:
        raise SystemExit("there is not exactly one driver in the image")
    games = [int(g) for g in args.games.split(",")]
    said = len(c.sh("dmesg").splitlines())
    for s in (signal.SIGTERM, signal.SIGHUP):       # these end in the finally below too
        signal.signal(s, stop)
    around = Around(c.sh, lambda x: c.dev.ssh_argv(c.host, x), args.console)
    try:
        c.sh(f"mkdir -p {WORK}/saves {WORK}/states {WORK}/bin-image ; chmod 777 {WORK} {WORK}/saves {WORK}/states ; "
             f"cp {RETROARCH} {WORK}/bin-image/retroarch")
        keys = {"savefile_directory": f"{WORK}/saves", "savestate_directory": f"{WORK}/states",
                "savestate_auto_index": "false", "savestate_file_compression": "false"}
        env = dict([args.env.split("=", 1)]) if args.lib and args.env else {}
        if args.blocks:
            env |= NAMED
        c.send(start_script("image", keys, False, env=env).encode(), f"{WORK}/start-image", "755")
        c.send(guard_script(lib=c.lib).encode(), f"{WORK}/guard", "755")
        c.send(STATE_TRY.format(w=WORK).encode(), f"{WORK}/state-try")
        c.umount()
        c.sh(f"touch {ALIVE} ; setsid {WORK}/guard < /dev/null > /dev/null 2>&1 &")
        if args.lib:
            c.send(args.lib.read_bytes(), f"{WORK}/new.so", "755")
            c.mount(f"{WORK}/new.so", c.lib)
        c.mount(f"{WORK}/start-image", RETROARCH)
        began = time.monotonic()
        each = args.minutes * 60 / len(games)
        for i, position in enumerate(games):
            print(f"--- {(time.monotonic() - began) / 60:.1f} min", flush=True)
            left = began + each * (i + 1) - time.monotonic()
            c.play(args.system, position, max(60.0, left - 20), args.env)
        # out while it still loads
        c.driver.open(args.system, games[0])
        c.result("the emulator starts", c.until(c.running, 60))
        c.keys("fn+start")
        c.result("closed while it loads", c.until(lambda: not c.running(), 20))
        c.driver.wait_ready()
        print(f"--- {(time.monotonic() - began) / 60:.1f} min", flush=True)
    finally:
        if c.running():
            c.close()
        c.umount()
        c.clean()
        kept_saves.fetch_ram(lambda x: c.dev.ssh_argv(c.host, x), WORK, args.console, REPO / "cache/kept-saves")
        c.sh(f"rm -rf {WORK}")
        c.result("nothing is left running and the configuration of the user is untouched", around.end(c.running()))
    new = [x for x in c.sh("dmesg").splitlines()[said:]
           if re.search(r"lima|panfrost|gpu|mmu|oops|segfault|fault|hung|panic|oom|out of memory|warning", x, re.I)]
    c.result("the kernel said nothing about the GPU or a fault", not new, " | ".join(new[:5]))
    left = c.sh(f"grep -E ' ({RETROARCH}|/usr/lib/libgallium[^ ]*|/storage/saves[^ ]*|/storage/states[^ ]*) ' /proc/mounts || true ; ls -d {WORK} 2>/dev/null || true").strip()
    c.result("nothing stays mounted and the folder in RAM is gone", not left, left)
    gone = c.before[args.system] - c.written(args.system)
    c.result("every save of the start is on the card", not gone, str(len(gone)))
    print(f"{args.console}: {c.passed} passed, {c.failed} failed")
    return 1 if c.failed else 0


if __name__ == "__main__":
    try:
        raise SystemExit(main())
    except subprocess.CalledProcessError as e:
        raise SystemExit(f"the console did not answer: {e.returncode}") from None
