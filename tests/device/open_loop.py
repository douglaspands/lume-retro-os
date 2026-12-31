"""Opens and closes a game again and again until it crashes, and says what the CPU was running, on a console.

    .venv/bin/python tests/device/open_loop.py --console ga36 --game psx:1 --core FILE [--bin FILE] [--times 30]

A rare crash (gpu-driver-tuning 8.12). With --bin the openings take turns: the installed RetroArch, then FILE.
crash_note.c keeps a few KB in RAM at a crash; no core dump is made. --core is the core of the package on the
PC: the console's copy is compared with it at the start and at a crash, as it is in memory and read from the
card again, and so is the code that was running. With --test-core the openings run that core from RAM, in the
place of the installed one, which stays for the games of the user. The openings stop at the first crash. It only opens and
closes: no key of the game is pressed, and saves and states go to RAM. No picture is taken.
To have the console back at any moment: touch cache/tmp/crash-note/stop, looked at every 3 seconds.
It stops at a new error of the card in the kernel's messages, with the charger off, at any button pressed on the console, and when somebody opens a game: that one
runs as always, with its saves on the card, and is never closed from here. That is proved on the console before
the first opening, with a program that only says what it was given.
"""

from __future__ import annotations

import argparse
import hashlib
import re
import signal
import subprocess
import threading
import time
from pathlib import Path

from button_read import FIND
from config_watch import ConfigWatch
from driver_ab import RETROARCH, WORK, kept_saves, start_script
from driver_soak import ALIVE, HOT, LOWEST, REPO, Soak, guard_script, stop
from msx_check import HOSTS

from lume_tool import button_read

SOURCE = Path(__file__).with_name("crash_note.c")
NOTE = f"{WORK}/crash-note"
STOP = REPO / "cache/tmp/crash-note/stop"
MINE, USER = f"{WORK}/mine", f"{WORK}/user"
PLATFORM = {"ga36": ("arm/v7", "armv7"), "r36s": ("arm64", "aarch64")}


class GiveBack(RuntimeError):
    """The console was asked for."""


class SomebodyPlays(RuntimeError):
    """A game that was not opened from here, or a button pressed on the console."""


def launch_script(side: str, keys: dict[str, str], core: str = "") -> str:
    """Only the opening of the game named in MINE has the test's settings, and once; any other is of the user, as always."""
    ours = start_script(side, keys, False, f"{WORK}/crash_note.so", {"CRASH_NOTE": NOTE})
    if core:        # only the argument of this opening changes: nothing is mounted over the installed core
        ours = ours.replace("#!/bin/sh\n", "#!/bin/sh\n" + f'for a in "$@" ; do shift ; case "$a" in */{core}) a={WORK}/core/{core} ;; esac ; '
                            'set -- "$@" "$a" ; done\n', 1)
    return ("#!/bin/sh\n"
            f"want= ; ours=\n[ -e {MINE} ] && read -r want < {MINE}\nrm -f {MINE}\n"
            'for a in "$@" ; do case "$a" in */"$want") [ -n "$want" ] && ours=1 ;; esac ; done\n'
            f"if [ -z \"$ours\" ] ; then : > {USER} ; exec {WORK}/bin-image/retroarch \"$@\" ; fi\n" + ours.split("\n", 1)[1])


STUB = '#!/bin/sh\necho "note=$CRASH_NOTE preload=$LD_PRELOAD args=$*"\n'


class Touch(threading.Thread):
    """The buttons pressed on the console while this program sends none."""

    def __init__(self, argv: list[str], bits: int):
        super().__init__(daemon=True)
        self.seen, self.sending, self.pressed, self.ended = button_read.Presses(bits), False, 0, False
        self.reader = subprocess.Popen(argv, stdin=subprocess.DEVNULL, stdout=subprocess.PIPE)

    def run(self) -> None:
        while data := self.reader.stdout.read1(4096):
            names = list(self.seen.feed(data))
            if not self.sending:
                self.pressed += len(names)
        self.ended = True

    def stop(self) -> None:
        self.reader.terminate()
        self.reader.wait()


CARD_ERROR = re.compile(r"mmc(blk)?\d.*(error|timeout|timed out|crc|failed)|I/O error|(SQUASHFS|EXT4-fs|F2FS-fs|exFAT-fs).*error", re.I)


def card_errors(messages: str) -> list[str]:
    """The lines of dmesg that tell of a card that fails."""
    return [x for x in messages.splitlines() if CARD_ERROR.search(x)]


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
    touch: Touch | None = None
    test_core = ""
    proved = False

    def sums(self, path: str) -> tuple[str, str]:
        """The sha256 of a file as it is in memory now, and read from the card again."""
        held = self.sh(f"touch {ALIVE} ; sha256sum {path}").split()[0]
        return held, self.sh(f"echo 1 > /proc/sys/vm/drop_caches ; sha256sum {path}").split()[0]

    def note(self) -> str:
        return self.sh(f"cat {NOTE} 2>/dev/null || true")

    def alone(self) -> None:
        if STOP.exists():
            raise GiveBack("the console was asked for")
        if self.sh(f"touch {ALIVE} ; [ -e {USER} ] && echo yes || true").strip():
            raise SomebodyPlays("somebody opened a game")
        if self.touch and self.touch.pressed:
            raise SomebodyPlays("a button was pressed on the console")
        if self.touch and self.touch.ended:
            raise RuntimeError("the buttons are not being read any more: stopped")

    def ours(self) -> bool:
        """The game that is open was opened from here."""
        return self.sh(f"[ ! -e {USER} ] && [ ! -e {MINE} ] && pidof retroarch > /dev/null && ! pidof PPSSPPSDL > /dev/null "
                       "&& echo yes || true").strip() == "yes"

    def close(self) -> bool:
        if not self.ours():
            return False
        self.sending(True)
        try:
            return super().close()
        finally:
            self.sending(False)

    def sending(self, now: bool) -> None:
        if self.touch:
            if not now:
                time.sleep(1)
            self.touch.sending = now

    def proof(self, start: str) -> None:
        """A game of the user gets just what the frontend gave it; the saves of the test are another matter."""
        given = "--config /storage/x.cfg --verbose -L core /storage/roms/a/game.zip"
        self.send(STUB.encode(), f"{WORK}/bin-image/retroarch", "755")
        for what, mark in (("without the mark", ""), ("with the mark of another game", "another.chd")):
            self.sh(f"rm -f {MINE} {USER}" + (f" ; echo {mark} > {MINE}" if mark else ""))
            got = self.sh(f"{start} {given}").strip()
            if not self.result(f"a game of the user, {what}, runs as always", got == f"note= preload= args={given}"
                               and self.sh(f"[ -e {USER} ] && [ ! -e {MINE} ] && echo yes || true").strip() == "yes"):
                raise RuntimeError("a game of the user would be changed: nothing was opened")
        self.sh(f"rm -f {MINE} {USER} {WORK}/bin-image/retroarch")

    def card_folder(self) -> str:
        """Where the configuration the frontend gave this game keeps the saves."""
        return self.sh(f"f=$(tr '\\0' '\\n' < /proc/{self.pid()}/cmdline | sed -n '/^--config$/{{n;p;q}}') ; "
                       "sed -n 's/^savefile_directory *= *\"\\(.*\\)\"/\\1/p' \"$f\"").strip()

    def charger(self) -> bool:
        return "1" in self.sh("cat /sys/class/power_supply/*/online 2>/dev/null || true").split()

    def once(self, system: str, position: int, seconds: float) -> str:
        """What went wrong in one opening; empty for a good one."""
        self.alone()
        if self.running():
            raise SomebodyPlays("a game is open")
        self.send((Path(self.games(system)[position - 1]).name + "\n").encode(), MINE, "666")
        self.sending(True)
        self.driver.open(system, position)
        opened = self.until(self.running, 30)
        self.sending(False)
        if not opened:
            self.sh(f"rm -f {MINE}")
            return "did not open"
        end = time.monotonic() + seconds
        seen = not self.test_core
        while time.monotonic() < end:
            time.sleep(3)
            self.alone()
            if self.note() or not self.running():
                return "crashed" if self.note() else "ended by itself"
            seen = seen or self.sh(f"grep -q ' {self.test_core}$' /proc/{self.pid()}/maps && echo yes || true").strip() == "yes"
        self.alone()
        if not seen:
            raise RuntimeError("the game did not run the core of the test: stopped")
        if not self.proved:
            folder = self.card_folder()
            self.proved = self.result("the frontend gives every game the saves of the card", folder.startswith("/storage/"), folder)
            if not self.proved:
                raise RuntimeError("the saves of a game of the user are not on the card: stopped")
        if not self.close():
            return "did not close"
        return "crashed at the end" if self.note() else ""


def main(argv: list[str] | None = None) -> int:
    ap = argparse.ArgumentParser(description=__doc__.splitlines()[0])
    ap.add_argument("--console", choices=tuple(HOSTS), required=True)
    ap.add_argument("--game", required=True, metavar="SYSTEM:POSITION")
    ap.add_argument("--core", type=Path, required=True, help="the core of the package, on the PC")
    ap.add_argument("--bin", type=Path, help="a second RetroArch, that takes turns with the installed one")
    ap.add_argument("--test-core", type=Path, help="run this core, from RAM, in the place of the installed one")
    ap.add_argument("--times", type=int, default=30, help="openings of each RetroArch")
    ap.add_argument("--seconds", type=float, default=30, help="how long each one stays open")
    ap.add_argument("--hours", type=float, default=2.5, help="no opening starts after this long")
    args = ap.parse_args(argv)
    system, position = args.game.split(":")
    core, name = args.core.read_bytes(), args.core.name
    installed = f"/usr/lib/libretro/{name}"
    want = hashlib.sha256(core).hexdigest()
    new = args.test_core.read_bytes() if args.test_core else b""
    if new and args.test_core.name != name:
        raise SystemExit("--core and --test-core have different names: nothing was done")
    Loop.systems = (system,)
    c = Loop(args.console, HOSTS[args.console], None)
    if c.running():
        raise SystemExit(f"{args.console}: a game is open: nothing was done")
    if c.sh(f"[ -e {WORK} ] && echo yes || true").strip():
        raise SystemExit(f"{args.console}: another run left files: use --recover of driver_ab.py first")
    STOP.unlink(missing_ok=True)
    lib = build(args.console, REPO / "cache/tmp/crash-note")
    sides = ["image"] + (["other"] if args.bin else [])
    done, plays = dict.fromkeys(sides, 0), False

    def right(sha: str) -> str:
        return "right" if sha == want else "WRONG"

    for s in (signal.SIGTERM, signal.SIGHUP):
        signal.signal(s, stop)
    config = ConfigWatch(lambda x: c.dev.ssh_argv(c.host, x), args.console)
    try:
        c.sh(f"mkdir -p {WORK}/saves {WORK}/states ; chmod 777 {WORK} {WORK}/saves {WORK}/states")
        keys = {"savefile_directory": f"{WORK}/saves", "savestate_directory": f"{WORK}/states"}
        c.send(lib, f"{WORK}/crash_note.so", "755")
        for side in sides:
            c.sh(f"mkdir -p {WORK}/bin-{side}")
            c.send(launch_script(side, keys, name if new else "").encode(), f"{WORK}/start-{side}", "755")
        for side in sides:
            c.proof(f"{WORK}/start-{side}")
        if new:
            c.sh(f"mkdir -p {WORK}/core")
            c.send(new, f"{WORK}/core/{name}", "755")
            c.test_core = f"{WORK}/core/{name}"
            print(f"the core of the test: {hashlib.sha256(new).hexdigest()[:16]}, from RAM", flush=True)
        for side in sides:
            c.sh(f"cp {RETROARCH} {WORK}/bin-{side}/retroarch")
        if args.bin:
            c.send(args.bin.read_bytes(), f"{WORK}/bin-other/retroarch", "755")
        c.send(guard_script().encode(), f"{WORK}/guard", "755")
        c.umount()
        c.sh(f"touch {ALIVE} ; setsid {WORK}/guard < /dev/null > /dev/null 2>&1 &")
        held, card = c.sums(installed)
        c.result("the core of the console is the one of the package", held == card == want,
                 f"in memory {right(held)}, from the card {right(card)}")
        old = set(card_errors(c.sh("dmesg")))
        print(f"errors of the card in the kernel's messages before the start: {len(old)}", flush=True)
        c.driver.wait_ready()
        event = c.sh(FIND).strip()
        if not event.startswith("event"):
            raise RuntimeError("the gamepad of lume-input is not there")
        c.touch = Touch(c.dev.ssh_argv(c.host, f"timeout 21600 cat /dev/input/{event}"), 32 if args.console == "ga36" else 64)
        c.touch.start()
        limit = time.monotonic() + args.hours * 3600
        for n in range(args.times * len(sides)):
            if time.monotonic() > limit:
                print("the time is over", flush=True)
                break
            side = sides[n % len(sides)]
            c.umount()
            c.mount(f"{WORK}/start-{side}", RETROARCH)
            c.sh(f"rm -f {NOTE}")
            wrong = c.once(system, int(position), args.seconds)
            heat, battery = c.temperature(), c.battery()
            done[side] += not wrong
            print(f"{time.strftime('%H:%M:%S')} {n + 1}: {side} {wrong or 'ok'}, {heat:.0f} C", flush=True)
            messages = c.sh("dmesg")
            card_bad = [x for x in card_errors(messages) if x not in old]
            if wrong or card_bad:
                kept = REPO / f"cache/tmp/crash-note/{args.console}-{int(time.time())}.dmesg"
                kept.write_text(messages)
                print(f"  the kernel's messages: {kept}", flush=True)
            if card_bad:
                raise RuntimeError(f"the card gave {len(card_bad)} new errors: stopped\n  " + "\n  ".join(card_bad[:5]))
            if wrong:
                c.result(f"opening {n + 1} ({side})", False, wrong)
                text = c.note()
                if text:
                    kept = REPO / f"cache/tmp/crash-note/{args.console}-{int(time.time())}.txt"
                    kept.write_text(text)
                    print("  " + "\n  ".join(report(text, new or core, name)) + f"\n  {kept}", flush=True)
                held, card = c.sums(installed)
                print(f"  the installed core in memory is {right(held)}, from the card {right(card)}", flush=True)
                if new:
                    held = c.sh(f"sha256sum {c.test_core}").split()[0]
                    print(f"  the core of the test is {'right' if held == hashlib.sha256(new).hexdigest() else 'WRONG'}", flush=True)
                break
            if heat > HOT or battery < LOWEST:
                raise RuntimeError(f"{heat:.0f} C, battery {battery}%: stopped")
            if not c.charger():
                raise RuntimeError("the charger is off: stopped")
            c.driver.wait_ready()
    except GiveBack as e:
        print(f"{e}: stopped", flush=True)
    except SomebodyPlays as e:
        plays = not c.ours() and c.running()
        print(f"{e}: stopped" + (", that game is left alone" if plays else ""), flush=True)
    finally:
        print("good openings: " + ", ".join(f"{k} {v}" for k, v in done.items()), flush=True)
        # the user may have opened one while the test was stopping for another reason
        c.umount()
        plays = plays or (c.running() and not c.ours())
        if not plays and c.running():
            c.close()
        if c.touch:
            c.touch.stop()
        # clean() closes what is open and puts the lists of games back: not over somebody who plays
        if not plays:
            c.clean()
        kept_saves.fetch_ram(lambda x: c.dev.ssh_argv(c.host, x), WORK, args.console, REPO / "cache/kept-saves")
        c.sh(f"rm -rf {WORK}")
        c.result("the configuration of the user is untouched", config.end(plays or c.running()))
    gone = c.before[system] - c.written(system)
    c.result("every save of the start is on the card", not gone, str(len(gone)))
    print(f"{args.console}: {c.passed} passed, {c.failed} failed")
    return 1 if c.failed else 0


if __name__ == "__main__":
    raise SystemExit(main())
