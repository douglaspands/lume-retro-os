"""Opens and closes a game again and again until it crashes, and says what the CPU was running, on a console.

    .venv/bin/python tests/device/open_loop.py --console ga36 --game psx:1 --core FILE [--bin FILE] [--times 30]

A rare crash (gpu-driver-tuning 8.12). With --bin the openings take turns: the installed RetroArch, then FILE.
crash_note.c keeps a few KB in RAM at a crash; no core dump is made. --core is the core of the package on the
PC: the console's copy is compared with it at the start and at a crash, as it is in memory and read from the
card again, and so is the code that was running. The openings stop at the first crash. It only opens and
closes: no key of the game is pressed, and saves and states go to RAM. No picture is taken.
It stops with the charger off, and when somebody opens a game: that one runs as always, with its saves on the
card, and is never closed from here.
"""

from __future__ import annotations

import argparse
import hashlib
import re
import signal
import subprocess
import time
from pathlib import Path

from driver_ab import RETROARCH, WORK, kept_saves, start_script
from driver_soak import ALIVE, HOT, LOWEST, REPO, Soak, guard_script, stop
from msx_check import HOSTS

SOURCE = Path(__file__).with_name("crash_note.c")
NOTE = f"{WORK}/crash-note"
MINE, USER = f"{WORK}/mine", f"{WORK}/user"
PLATFORM = {"ga36": ("arm/v7", "armv7"), "r36s": ("arm64", "aarch64")}


class SomebodyPlays(RuntimeError):
    """A game that was not opened from here."""


def launch_script(side: str, keys: dict[str, str]) -> str:
    """Only the opening that left MINE has the test's settings; any other one is of the user, and runs as always."""
    ours = start_script(side, keys, False, f"{WORK}/crash_note.so", {"CRASH_NOTE": NOTE})
    return ("#!/bin/sh\n"
            f"if ! rm {MINE} 2>/dev/null ; then : > {USER} ; exec {WORK}/bin-image/retroarch \"$@\" ; fi\n" + ours.split("\n", 1)[1])


def read_note(text: str) -> dict:
    """The registers, the bytes and the map of a crash note."""
    out: dict = {"values": {}, "bytes": {}, "maps": []}
    for ln in text.splitlines():
        if m := re.fullmatch(r"([a-z]+\d*) ([0-9a-f]+)", ln):
            out["values"][m[1]] = int(m[2], 16)
        elif m := re.fullmatch(r"bytes (\w+) ([0-9a-f]+) ([0-9a-f]*)", ln):
            out["bytes"][m[1]] = (int(m[2], 16), bytes.fromhex(m[3]))
        elif m := re.match(r"([0-9a-f]+)-([0-9a-f]+) (\S+) ([0-9a-f]+) \S+ \d+ *(.*)$", ln):
            out["maps"].append((int(m[1], 16), int(m[2], 16), m[3], int(m[4], 16), m[5]))
    return out


def place(note: dict, address: int) -> tuple[str, int]:
    """(file or kind of memory, offset in it) of an address."""
    for start, end, how, offset, name in note["maps"]:
        if start <= address < end:
            return name or f"memory without a file ({how})", address - start + offset
    return "not mapped", address


def differs(note: dict, which: str, core: bytes, name: str) -> str:
    """The code of the note at `which` against the same part of the file of the PC."""
    start, got = note["bytes"].get(which, (0, b""))
    where, offset = place(note, start)
    if Path(where).name != name or not got:
        return f"{which}: not in the file of the core: nothing to compare"
    want = core[offset:offset + len(got)]
    bad = [i for i, (a, b) in enumerate(zip(got, want, strict=False)) if a != b]
    return (f"{which}: {len(bad)} of {len(want)} bytes of the page differ from the file"
            + (f", from 0x{offset + bad[0]:x} to 0x{offset + bad[-1]:x}" if bad else ""))


def report(text: str, core: bytes, name: str) -> list[str]:
    """What a note says."""
    note = read_note(text)
    v = note["values"]
    if "sp" not in v:
        return ["the note is not complete"]
    out = [f"signal {v['signal']}, address 0x{v['address']:x}, " + ("main thread" if v["thread"] == v["process"] else "another thread")]
    for reg in ("pc", "lr"):
        where, offset = place(note, v[reg])
        out.append(f"{reg} 0x{v[reg]:x}: {Path(where).name if where.startswith('/') else where} + 0x{offset:x}")
    start, got = note["bytes"].get("pc", (0, b""))
    at = (v["pc"] & ~3) - start
    out.append("the word in memory at the pc: " + (got[at:at + 4][::-1].hex() or "not readable"))
    return out + [differs(note, "pc", core, name), differs(note, "lr", core, name)]


def build(console: str, out: Path) -> bytes:
    from lume_tool.container import ALPINE_VERSION

    platform, arch = PLATFORM[console]
    out.mkdir(parents=True, exist_ok=True)
    subprocess.run(["podman", "run", "--rm", "--network=none", "--platform", f"linux/{platform}", "--security-opt", "label=disable",
                    "-v", f"{SOURCE.parent}:/src:ro", "-v", f"{out}:/out", f"localhost/lume-builder:{ALPINE_VERSION}-{arch}",
                    "gcc", "-O2", "-Wall", "-Wextra", "-Werror", "-shared", "-fPIC", "-o", f"/out/crash_note.{arch}.so", f"/src/{SOURCE.name}"],
                   check=True)
    return (out / f"crash_note.{arch}.so").read_bytes()


class Loop(Soak):
    def sums(self, path: str) -> tuple[str, str]:
        """The sha256 of a file as it is in memory now, and read from the card again."""
        held = self.sh(f"touch {ALIVE} ; sha256sum {path}").split()[0]
        return held, self.sh(f"echo 1 > /proc/sys/vm/drop_caches ; sha256sum {path}").split()[0]

    def note(self) -> str:
        return self.sh(f"cat {NOTE} 2>/dev/null || true")

    def alone(self) -> None:
        if self.sh(f"touch {ALIVE} ; [ -e {USER} ] && echo yes || true").strip():
            raise SomebodyPlays("somebody opened a game")

    def charger(self) -> bool:
        return "1" in self.sh("cat /sys/class/power_supply/*/online 2>/dev/null || true").split()

    def once(self, system: str, position: int, seconds: float) -> str:
        """What went wrong in one opening; empty for a good one."""
        self.alone()
        if self.running():
            raise SomebodyPlays("a game is open")
        self.sh(f"touch {ALIVE} {MINE} ; chmod 666 {MINE}")
        self.driver.open(system, position)
        if not self.until(self.running, 60):
            return "did not open"
        end = time.monotonic() + seconds
        while time.monotonic() < end:
            time.sleep(3)
            self.alone()
            if self.note() or not self.running():
                return "crashed" if self.note() else "ended by itself"
        self.alone()
        if not self.close():
            return "did not close"
        return "crashed at the end" if self.note() else ""


def main(argv: list[str] | None = None) -> int:
    ap = argparse.ArgumentParser(description=__doc__.splitlines()[0])
    ap.add_argument("--console", choices=tuple(HOSTS), required=True)
    ap.add_argument("--game", required=True, metavar="SYSTEM:POSITION")
    ap.add_argument("--core", type=Path, required=True, help="the core of the package, on the PC")
    ap.add_argument("--bin", type=Path, help="a second RetroArch, that takes turns with the installed one")
    ap.add_argument("--times", type=int, default=30, help="openings of each RetroArch")
    ap.add_argument("--seconds", type=float, default=30, help="how long each one stays open")
    args = ap.parse_args(argv)
    system, position = args.game.split(":")
    core, name = args.core.read_bytes(), args.core.name
    installed = f"/usr/lib/libretro/{name}"
    want = hashlib.sha256(core).hexdigest()
    Loop.systems = (system,)
    c = Loop(args.console, HOSTS[args.console], None)
    if c.running():
        raise SystemExit(f"{args.console}: a game is open: nothing was done")
    if c.sh(f"[ -e {WORK} ] && echo yes || true").strip():
        raise SystemExit(f"{args.console}: another run left files: use --recover of driver_ab.py first")
    lib = build(args.console, REPO / "cache/tmp/crash-note")
    sides = ["image"] + (["other"] if args.bin else [])
    done, plays = dict.fromkeys(sides, 0), False

    def right(sha: str) -> str:
        return "right" if sha == want else "WRONG"

    for s in (signal.SIGTERM, signal.SIGHUP):
        signal.signal(s, stop)
    try:
        c.sh(f"mkdir -p {WORK}/saves {WORK}/states ; chmod 777 {WORK} {WORK}/saves {WORK}/states")
        keys = {"savefile_directory": f"{WORK}/saves", "savestate_directory": f"{WORK}/states"}
        c.send(lib, f"{WORK}/crash_note.so", "755")
        for side in sides:
            c.sh(f"mkdir -p {WORK}/bin-{side}")
            c.sh(f"cp {RETROARCH} {WORK}/bin-{side}/retroarch")
            c.send(launch_script(side, keys).encode(), f"{WORK}/start-{side}", "755")
        if args.bin:
            c.send(args.bin.read_bytes(), f"{WORK}/bin-other/retroarch", "755")
        c.send(guard_script().encode(), f"{WORK}/guard", "755")
        c.umount()
        c.sh(f"touch {ALIVE} ; setsid {WORK}/guard < /dev/null > /dev/null 2>&1 &")
        held, card = c.sums(installed)
        c.result("the core of the console is the one of the package", held == card == want,
                 f"in memory {right(held)}, from the card {right(card)}")
        c.driver.wait_ready()
        for n in range(args.times * len(sides)):
            side = sides[n % len(sides)]
            c.umount()
            c.mount(f"{WORK}/start-{side}", RETROARCH)
            c.sh(f"rm -f {NOTE}")
            wrong = c.once(system, int(position), args.seconds)
            heat, battery = c.temperature(), c.battery()
            done[side] += not wrong
            print(f"{time.strftime('%H:%M:%S')} {n + 1}: {side} {wrong or 'ok'}, {heat:.0f} C", flush=True)
            if wrong:
                c.result(f"opening {n + 1} ({side})", False, wrong)
                text = c.note()
                if text:
                    kept = REPO / f"cache/tmp/crash-note/{args.console}-{int(time.time())}.txt"
                    kept.write_text(text)
                    print("  " + "\n  ".join(report(text, core, name)) + f"\n  {kept}", flush=True)
                held, card = c.sums(installed)
                print(f"  the core in memory is {right(held)}, from the card {right(card)}", flush=True)
                break
            if heat > HOT or battery < LOWEST:
                raise RuntimeError(f"{heat:.0f} C, battery {battery}%: stopped")
            if not c.charger():
                raise RuntimeError("the charger is off: stopped")
            c.driver.wait_ready()
    except SomebodyPlays as e:
        plays = True
        print(f"{e}: stopped, that game is left alone", flush=True)
    finally:
        print("good openings: " + ", ".join(f"{k} {v}" for k, v in done.items()), flush=True)
        # the user may have opened one while the test was stopping for another reason
        plays = plays or bool(c.sh(f"[ -e {USER} ] && echo yes || true").strip())
        if not plays and c.running():
            c.close()
        c.umount()
        # clean() closes what is open and puts the lists of games back: not over somebody who plays
        if not plays:
            c.clean()
        kept_saves.fetch_ram(lambda x: c.dev.ssh_argv(c.host, x), WORK, args.console, REPO / "cache/kept-saves")
        c.sh(f"rm -rf {WORK}")
    gone = c.before[system] - c.written(system)
    c.result("every save of the start is on the card", not gone, str(len(gone)))
    print(f"{args.console}: {c.passed} passed, {c.failed} failed")
    return 1 if c.failed else 0


if __name__ == "__main__":
    raise SystemExit(main())
