#!/usr/bin/env python3
"""Device check of the pads and of the button profiles (controller-profiles 4.2), with no person at the console.

For each system, pad and profile the game is opened from the launcher, each physical button is pressed through
the console's own gamepad (on the GA36, the one lume-input publishes), and what the emulated machine holds meanwhile is read from the memory of the emulator
(pad_read.c). Against the catalog: which original button came. Two kinds of evidence:
  - game: a program of ours reads the port and leaves the bytes in the RAM of the emulated machine (megadrive,
    sega32x, pcengine);
  - port: the answer of the emulated pad, as the emulator hands it to the game on the card (n64, saturn, psx).
The CD systems (segacd, pcenginecd) run in the cores of megadrive and pcengine: only RetroArch's word, which is less.
With RetroArch its log has to name the map and the pad type too. Then the "Buttons" line of the Fn menu: the next
profile, at once, and again after the game is closed and opened.

The saves, the states and the choices of these systems are covered by folders in RAM, so nothing of the player is
read or written there. RetroArch's files are compared before and after. No game is named: positions and counts.

    .venv/bin/python tests/device/pads_check.py --console r36s [--systems megadrive n64] [--game n64=3]
"""
from __future__ import annotations

import argparse
import hashlib
import json
import shlex
import struct
import subprocess
import sys
import time
from pathlib import Path

REPO = Path(__file__).resolve().parents[2]
sys.path.insert(0, str(Path(__file__).resolve().parent))
import kept_saves  # noqa: E402
import screen_color  # noqa: E402
from link_guard import CARD_FILES, Health, Touch, card_files, health_loop, nobody_watches, touch_loop  # noqa: E402
from msx_check import HOSTS, Check, speed_ok  # noqa: E402

from lume_tool import dev, pads  # noqa: E402

CATALOG = REPO / "aports/lume-games/files/usr/share/lume/systems.json"
WORK = "/run/pads-check"
TOOL = f"{WORK}/pad_read"
LUME = "/storage/system/lume"
CONFIGS = ("/home/game/.config/retroarch", "/storage/system/retroarch")
CORE = {"megadrive": "genesis_plus_gx_lume", "sega32x": "picodrive_lume", "pcengine": "mednafen_pce_fast",
        "psx": "pcsx_rearmed_lume", "n64": "parallel_n64_lume", "segacd": "genesis_plus_gx_lume",
        "pcenginecd": "mednafen_pce_fast"}
SATURN = {"ga36": "yabause", "r36s": "saturn"}
ORDER = ("megadrive", "n64", "saturn", "pcengine", "sega32x", "psx", "segacd", "pcenginecd")
LOWEST = {"r36s": 17, "ga36": 7}
MAGIC = b"LUMEPADS"
AT = 0x20                    # the magic text, after the bytes of the port
BUTTONS = ("y", "x", "b", "a", "l1", "r1", "l2", "r2")
OTHERS = ("select", "start", "up")
# axis code of the kernel, and which end: left stick and right stick
STICKS = {"ls right": (0, 1), "ls down": (1, 1), "rs right": (3, 1), "rs down": (4, 1)}
CALIBRATE = "up"


# --- programs of ours that only read the pad ------------------------------------------------

def megadrive(io: bytes) -> bytes:
    """Eight reads of the port with the select line high and low, as a game that knows the six buttons does."""
    w = [0x46FC, 0x2700, 0x41F9, 0x00A1, 0x0003, 0x43F9, 0x00FF, 0x0000, 0x117C, 0x0040, 0x0006]
    for i in range(0, 8, 4):
        w += [0x237C, *struct.unpack(">HH", MAGIC[i:i + 4]), AT + i]
    loop = len(w)
    for i in range(8):
        w += [0x10BC, 0x0000 if i & 1 else 0x0040, 0x4E71, 0x4E71, 0x1350, i]
    w += [0x5269, 0x0010, 0x303C, 0x3000, 0x51C8, 0xFFFE]
    w += [0x6000, ((loop - len(w) - 1) * 2) & 0xFFFF]
    code = b"".join(struct.pack(">H", x) for x in w)
    rom = bytearray(0x20000)
    rom[0:256] = struct.pack(">II", 0x00FFF000, 0x200) + struct.pack(">I", 0x200) * 62
    rom[0x100:0x110] = b"SEGA MEGA DRIVE "
    rom[0x110:0x190] = b"PAD CHECK".ljust(0x80)
    rom[0x190:0x1A0] = io.ljust(16)
    rom[0x1A0:0x1B0] = struct.pack(">IIII", 0, 0x1FFFF, 0xFF0000, 0xFFFFFF)
    rom[0x1B0:0x1F0] = b" " * 64
    rom[0x1F0:0x200] = b"JUE".ljust(16)
    rom[0x200:0x200 + len(code)] = code
    return bytes(rom)


def pcengine() -> bytes:
    """Two scans of the pad: one of six buttons answers with the other four in every second one."""
    c = bytes([0x78, 0xD4, 0xD8, 0xA2, 0xFF, 0x9A, 0xA9, 0xFF, 0x53, 0x01, 0xA9, 0xF8, 0x53, 0x02])
    for i, v in enumerate(MAGIC):
        c += bytes([0xA9, v, 0x8D, AT + i, 0x20])
    loop = 0xE000 + len(c)

    def io(v: int) -> bytes:
        return bytes([0xA9, v, 0x8D, 0x00, 0x10, 0xEA, 0xEA, 0xEA, 0xEA])

    for s in range(2):
        c += io(1) + io(3) + io(1) + bytes([0xAD, 0, 0x10, 0x8D, s * 2, 0x20])
        c += io(0) + bytes([0xAD, 0, 0x10, 0x8D, s * 2 + 1, 0x20])
    c += bytes([0xEE, 0x10, 0x20, 0x4C, loop & 255, loop >> 8])
    rom = bytearray(b"\xff" * 0x40000)
    rom[0:len(c)] = c
    rom[0x1FF6:0x2000] = struct.pack("<H", 0xE000) * 5
    return bytes(rom)


# --- what the bytes of a port say -----------------------------------------------------------

def low(byte: int, names: dict[int, str]) -> set[str]:
    """The names of the bits that are 0."""
    return {n for bit, n in names.items() if not byte & bit}


def md_port(b: bytes) -> set[str]:
    """Bytes as the Mega Drive has them in its RAM."""
    cross = {1: "Up", 2: "Down", 4: "Left", 8: "Right"}
    out = low(b[0], {0x20: "C", 0x10: "B", **cross}) | low(b[1], {0x20: "Start", 0x10: "A"})
    for third in (3, 5):       # the third time the line is low: all four are 0 on a pad of six buttons
        if b[third] & 15 == 0 and b[third + 2 if third < 5 else 7] & 15 == 15:
            return out | low(b[third + 1], {1: "Z", 2: "Y", 4: "X", 8: "Mode"}) | {"six"}
    return out


def pce_port(b: bytes) -> set[str]:
    out = set()
    for s in (0, 2):
        if b[s] & 15 == 0:
            out |= low(b[s + 1], {1: "III", 2: "IV", 4: "V", 8: "VI"}) | {"six"}
        else:
            out |= low(b[s], {1: "Up", 2: "Right", 4: "Down", 8: "Left"})
            out |= low(b[s + 1], {1: "I", 2: "II", 4: "Select", 8: "Start"})
    return out


def n64_port(b: bytes) -> set[str]:
    """01 04 01 (the question "which buttons?"), then the four bytes of the answer."""
    hi, lo, x, y = b[3], b[4], *struct.unpack("bb", b[5:7])
    out = {n for bit, n in {0x80: "A", 0x40: "B", 0x20: "Z", 0x10: "Start", 8: "Up", 4: "Down", 2: "Left", 1: "Right"}.items() if hi & bit}
    out |= {n for bit, n in {0x20: "L", 0x10: "R", 8: "C▲", 4: "C▼", 2: "C◀", 1: "C▶"}.items() if lo & bit}
    return out | ({"stick right"} if x > 40 else set()) | ({"stick down"} if y < -40 else set())


def saturn_port(b: bytes) -> set[str]:
    """F1, the kind of pad, then its bytes; the trigger of the 3D pad has to go all the way with its button."""
    out = low(b[2], {1: "B", 2: "C", 4: "A", 8: "Start", 0x10: "Up", 0x20: "Down", 0x40: "Left", 0x80: "Right"})
    out |= low(b[3], {8: "L", 0x10: "Z", 0x20: "Y", 0x40: "X", 0x80: "R"})
    if b[1] == 0x16:
        out |= {"3D"} | ({"stick right"} if b[4] > 200 else set()) | ({"stick down"} if b[5] > 200 else set())
        out |= {f"{n} without its trigger" for n, v in (("R", b[6]), ("L", b[7])) if (n in out) != (v > 200)}
    return out


def psx_port(b: bytes) -> set[str]:
    out = low(b[2], {1: "Select", 2: "L3", 4: "R3", 8: "Start", 0x10: "Up", 0x20: "Right", 0x40: "Down", 0x80: "Left"})
    return out | low(b[3], {1: "L2", 2: "R2", 4: "L1", 8: "R1", 0x10: "△", 0x20: "○", 0x40: "✕", 0x80: "□"})


def n64_answer(b: bytes) -> bool:
    """The same bytes also hold, for a moment, the question "which pad are you?" (01 03 00) and the question of
    the buttons not answered yet (FF FF FF FF): no buttons there."""
    return b[:3] == b"\1\4\1" and b[3:7] != b"\xff" * 4


def swap(b: bytes) -> bytes:
    """The two bytes of each word the other way round."""
    return bytes(b[i ^ 1] for i in range(len(b)))


class Port:
    """Where the bytes of a system are: patterns to look for, from where and how many to read, and the names."""

    def __init__(self, patterns: list[bytes | str], length: int, names, before: int = 0, answer=lambda b: True):
        self.patterns = [p if isinstance(p, str) else p.hex() for p in patterns]
        self.length, self.names, self.before, self.answer = length, names, before, answer

    def read(self, kind: int, readings: list[bytes]) -> list[set[str]]:
        """The buttons of each different reading, without the ones that are no answer of the pad."""
        out: list[set[str]] = []
        for data in readings:
            data = data if kind == 0 else swap(data)
            if self.answer(data) and (names := self.names(data)) not in out:
                out.append(names)
        return out


PORTS = {
    "megadrive": Port([MAGIC, swap(MAGIC)], 8, md_port, AT),
    "sega32x": Port([MAGIC, swap(MAGIC)], 8, md_port, AT),
    "pcengine": Port([MAGIC], 4, pce_port, AT),
    "n64": Port(["0104010000????"], 7, n64_port, answer=n64_answer),
    "saturn": Port(["f102ffff"], 8, saturn_port),
    "saturn 3d": Port(["f116ffff"], 8, saturn_port),
    "psx": Port(["415affff"], 4, psx_port),
    "psx analog": Port(["735affff"], 4, psx_port),
}
MARKS = {"six", "3D"}          # of the pad, not of a button


# --- what the catalog says ------------------------------------------------------------------

def emulator_of(system: str, console: str) -> str:
    return SATURN[console] if system == "saturn" else CORE[system]


def cases(entry: dict) -> list[tuple[str, str] | None]:
    """Nothing chosen, then every pad and profile."""
    return [None, *((p["id"], f["id"]) for p in entry["pads"] for f in p["profiles"])]


def expected(entry: dict, choice: tuple[str, str] | None, six: bool = False) -> dict[str, tuple[set[str], bool]]:
    """What the machine gets for each button and stick: the original buttons, and whether it repeats (turbo).
    `six`: the game's header says it takes six buttons, which is what the automatic Mega Drive pad goes by."""
    sid = entry["id"]
    pad = next(p for p in entry["pads"] if choice is None or p["id"] == choice[0])
    profile = next(f for f in pad["profiles"] if choice is None or f["id"] == choice[1])
    m = profile["map"]
    md = sid in ("megadrive", "segacd", "sega32x")
    only_three = md and (pad["id"] == "3btn" or (pad["id"] == "auto" and not six))
    out = {}
    for b in BUTTONS:
        name, turbo = m.get(b), False
        if pad.get("turbo") and b in ("x", "y"):
            name, turbo = m[{"y": "b", "x": "a"}[b]], True
        if only_three and name in ("X", "Y", "Z"):
            name = None
        out[b] = ({name} if name else set(), turbo)
    out["start"], out["up"] = ({"Start"}, False), ({"Up"}, False)
    select = {"n64": None, "saturn": None, "pcengine": "Select", "psx": "Select"}.get(sid, None if only_three else "Mode")
    out["select"] = ({select} if select else set(), False)
    if sid == "n64":
        for stick in ("ls", "rs"):
            for way, c in (("right", "C▶"), ("down", "C▼")):
                out[f"{stick} {way}"] = ({c} if m[stick] == "C" else {f"stick {way}"}, False)
    elif sid == "saturn":
        for way in ("right", "down"):
            out[f"ls {way}"] = ({f"stick {way}"} if "ls" in m else {way.capitalize()}, False)
    return out


def wrong(want: dict[str, tuple[set[str], bool]], got: dict[str, list[set[str]]]) -> list[str]:
    """What did not come as it should; `got` has the different readings while each button was held."""
    out = []
    for name, (buttons, turbo) in want.items():
        seen = [s - MARKS for s in got.get(name, [])]
        # the repeat: with the button and without it, and nothing else
        ok = sorted(map(sorted, seen)) == sorted(map(sorted, [set(), buttons])) if turbo else seen == [buttons]
        if not ok:
            out.append(f"{name}: {' / '.join('+'.join(sorted(s)) or 'nothing' for s in seen) or 'not read'}, "
                       f"want {'+'.join(sorted(buttons)) or 'nothing'}{' repeated' if turbo else ''}")
    return out


def table(got: dict[str, list[set[str]]]) -> str:
    """What came, for the record: `Y=A X=- ...`."""
    def text(seen: list[set[str]]) -> str:
        every = set().union(*seen) - MARKS if seen else set()
        return ("+".join(sorted(every)) or "-") + (" (repeats)" if len(seen) == 2 and not all(s - MARKS for s in seen) else "")

    return ", ".join(f"{k.upper() if k in BUTTONS else k}={text(v)}" for k, v in got.items())


def parse_play(text: str) -> dict[str, dict[str, list[bytes]]]:
    """address -> button -> the different readings."""
    out: dict[str, dict[str, list[bytes]]] = {}
    for line in text.splitlines():
        name, address, *readings = line.split()
        out.setdefault(address, {})[name.replace("_", " ")] = [bytes.fromhex(r) for r in readings]
    return out


def differences(before: dict[str, str], after: dict[str, str]) -> str:
    """The files that are not the same; the names of a RetroArch file may hold a game: only its ending."""
    names = [k for k in before.keys() | after.keys() if before.get(k) != after.get(k)]
    return ", ".join(sorted(Path(n).name if n.endswith("retroarch.cfg") else f"*{Path(n).suffix}" for n in names))


# --- on the console -------------------------------------------------------------------------

class Stop(RuntimeError):
    """Nothing more is to be done on this console."""


class PadsCheck(Check):
    def __init__(self, console: str, host: str, systems: list[str], shots: Path | None):
        self.systems = tuple(systems)
        super().__init__(console, host, shots)
        self.catalog = {s["id"]: s for s in json.loads(CATALOG.read_text())["systems"]}
        self.rows: list[dict] = []
        self.health = self.touch = None
        self.covered: list[str] = []
        self.probes: list[str] = []
        self.made: list[str] = []
        self.bits = self.sh("uname -m").strip()

    # what protects the console and its owner

    def alone(self) -> None:
        nobody_watches(self.console, self.sh)
        if self.running():
            raise SystemExit(f"{self.console}: a game is open: nothing was done")
        if self.sh(f"ls -d {WORK} 2>/dev/null || true").strip():
            raise SystemExit(f"{self.console}: {WORK} is there: another run did not end")

    def start(self) -> None:
        self.sh(f"mkdir -p {WORK}/cover")
        tool = screen_color.build(self.bits, REPO / "cache/tmp/pad_read", Path(__file__).with_name("pad_read.c"))
        self.put(TOOL, tool.read_bytes())
        self.sh(f"chmod 755 {TOOL}")
        owner = self.sh("stat -c %u:%g /storage/saves").strip()
        for system in self.systems:
            for kind in ("saves", "states"):
                self.cover(f"/storage/{kind}/{system}", owner)
        for name in ("games", "systems", "states"):
            self.cover(f"{LUME}/{name}", owner)
        self.health = Health(dev.ssh_argv(self.host, health_loop(WORK, 20)))
        self.health.start()
        self.watch_buttons()

    def cover(self, path: str, owner: str) -> None:
        """An empty folder in RAM over one of the card."""
        ram = f"{WORK}/cover{path}"
        if self.sh(f"[ -d {path} ] || echo no").strip():
            self.sh(f"mkdir -p {path}")
            self.made.append(path)
        self.sh(f"mkdir -p {ram} && chown {owner} {ram} && mount --bind {ram} {path}")
        self.covered.append(path)
        if not self.sh(f"grep -F ' {path} ' /proc/mounts || true").strip():
            raise Stop(f"{path}: the mount did not take")

    def watch_buttons(self) -> None:
        before = self.touch.pressed if self.touch else 0
        if self.touch:
            self.touch.stop()
        found =dev.find_pads(dev.parse_input_devices(self.sh("cat /proc/bus/input/devices")))
        self.touch = Touch(dev.ssh_argv(self.host, touch_loop(f"event{found.virtual}", WORK)), 64 if self.bits == "aarch64" else 32)
        self.touch.pressed = before
        self.touch.start()

    def safe(self) -> None:
        if why := self.health.trouble() or self.health.why:
            raise Stop(why)
        if self.touch.pressed:
            raise Stop("somebody pressed a button")
        battery = self.sh("cat /sys/class/power_supply/*/capacity 2>/dev/null | head -n 1 || true").strip()
        if battery.isdigit() and int(battery) <= LOWEST[self.console]:
            raise Stop(f"battery at {battery}%")

    def keys(self, sequence: str) -> None:
        if self.touch:
            self.touch.sending += 1
        try:
            super().keys(sequence)
            time.sleep(0.3)
        finally:
            if self.touch:
                self.touch.sending -= 1

    def put(self, path: str, data: bytes) -> None:
        subprocess.run(dev.ssh_argv(self.host, f"cat > {shlex.quote(path)}"), input=data, check=True)

    # the game

    def program(self, system: str) -> str:
        return "yabasanshiro" if (system, self.console) == ("saturn", "r36s") else "retroarch"

    def pids(self) -> list[str]:
        """The emulator itself: the script that starts it may have the same name."""
        return self.sh("for p in $(pidof retroarch yabasanshiro) ; do case $(readlink /proc/$p/exe) in "
                       "*/retroarch*|*/yabasanshiro*) echo $p ;; esac ; done").split()

    def running(self) -> bool:
        return bool(self.sh("pidof retroarch yabasanshiro || true").strip())

    def add_probe(self, system: str, name: str, data: bytes) -> str:
        """A program of ours in the list: on the card only an empty file, with the one in RAM mounted over it."""
        path, ram = f"/storage/roms/{system}/{name}", f"{WORK}/{system}-{name}"
        if self.sh(f"ls {path} 2>/dev/null || true").strip():
            raise Stop("a program of an older run is on the card")
        self.put(ram, data)
        self.probes.append(path)
        self.sh(f": > {path} && mount --bind {ram} {path} && cmp {ram} {path}")
        return path

    def position(self, system: str, name: str) -> int:
        return next((n for n, g in enumerate(self.games(system), 1) if Path(g).name == name), 0)

    def choose(self, system: str, choice: tuple[str, str] | None) -> None:
        """The choice of the whole system, as the launcher writes it, in the folder in RAM; none of the game."""
        # only ever in the folders in RAM
        self.sh(f"grep -qF ' {LUME}/games ' /proc/mounts && grep -qF ' {LUME}/systems ' /proc/mounts && "
                f"rm -f {LUME}/games/* {LUME}/systems/*")
        if choice:
            self.put(f"{LUME}/systems/{system}.toml", pads.layer_toml(*choice).encode())

    def open_case(self, system: str, position: int) -> str:
        self.safe()
        self.log.mark_log()
        self.touch.sending += 1
        try:
            self.driver.open(system, position)
        finally:
            self.touch.sending -= 1
        found: list[str] = []
        if not self.until(lambda: bool(found.extend(self.pids()) or found), 40):
            raise RuntimeError("the game did not open")
        if system == "saturn" and self.console == "r36s":
            time.sleep(3)              # the pad of the emulator is another device
            self.watch_buttons()
        return found[0]

    def close(self) -> bool:
        done = super().close()
        if self.touch and self.touch.ended:
            self.watch_buttons()
        return done

    def steps(self, names: list[str]) -> str:
        found = dev.find_pads(dev.parse_input_devices(self.sh("cat /proc/bus/input/devices")))
        # the driver of the GA36 writes the state of every button all the time: one pressed in the kernel's pad is let
        # go at once, so there it is the pad lume-input publishes
        pad, codes = (found.virtual, dev.BOARD_CODES["ga36"]) if self.console == "ga36" else (found.kernel, dev.BOARD_KERNEL_CODES["r36s"])
        lines = []
        for n in names:
            if n == "rest":
                lines.append("rest - 0 0 0")
            elif n in STICKS:
                axis, end = STICKS[n]
                lines.append(f"{n.replace(' ', '_')} /dev/input/event{found.virtual} 3 {axis} {end}")
            else:
                lines.append(f"{n} /dev/input/event{pad} 1 {codes[n]} 1")
        return "\n".join(lines) + "\n"

    def play(self, pid: str, length: int, addresses: list[str], names: list[str]) -> dict[str, dict[str, list[bytes]]]:
        self.touch.sending += 1
        try:
            r = subprocess.run(dev.ssh_argv(self.host, f"{TOOL} play {pid} {length} {' '.join(addresses)}"),
                               input=self.steps(names).encode(), capture_output=True, timeout=90)
            time.sleep(0.3)
        finally:
            self.touch.sending -= 1
        if r.returncode:
            raise RuntimeError(f"the buttons were not read: {r.stderr.decode(errors='replace').strip()}")
        return parse_play(r.stdout.decode())

    def locate(self, pid: str, port: Port, seconds: int = 75) -> tuple[int, str]:
        """(which pattern, address) of the live bytes: the ones that have Up and only Up while it is held."""
        end = time.monotonic() + seconds
        while time.monotonic() < end:
            self.safe()
            text = self.sh(f"{TOOL} find {pid} {shlex.join(port.patterns)} || true")
            found = {f"{int(a, 16) - port.before:x}": int(k) for k, a in (x.split() for x in text.splitlines())}
            if found:
                seen = self.play(pid, port.length, list(found)[:300], ["rest", CALIBRATE, "rest"])
                for address, read in seen.items():
                    kind = found[address]
                    now = {n: [s - MARKS for s in port.read(kind, v)] for n, v in read.items()}
                    if now.get("rest") == [set()] and now.get(CALIBRATE) == [{"Up"}]:
                        return kind, address
            time.sleep(3)
        raise RuntimeError("the bytes of the port were not found in the memory of the emulator")

    def readings(self, system: str, pid: str, where: tuple[str, int, str], names: list[str]) -> dict[str, list[set[str]]]:
        port, kind, address = PORTS[where[0]], where[1], where[2]
        read = self.play(pid, port.length, [address], names)[address]
        return {n: port.read(kind, v) for n, v in read.items()}

    def find_port(self, system: str, pid: str, choice: tuple[str, str] | None) -> tuple[str, int, str]:
        name = "saturn 3d" if system == "saturn" and choice and choice[0] == "3d" else system
        try:
            return name, *self.locate(pid, PORTS[name])
        except RuntimeError:
            if system == "psx":        # a game that turned the sticks on
                return "psx analog", *self.locate(pid, PORTS["psx analog"], 20)
            raise

    def told(self, system: str, choice: tuple[str, str] | None) -> tuple[bool, str]:
        """RetroArch's own word: the map and the type in force."""
        if self.program(system) != "retroarch":
            return True, "no RetroArch: only the memory"
        entry = self.catalog[system]
        keys = pads.keys(entry, emulator_of(system, self.console), *choice) if choice else \
            pads.chosen_keys(entry, emulator_of(system, self.console), {}, {})
        said = self.log.log_since_mark("grep -F '[Input] Lume '")
        maps = [x.split("button map: ")[1].strip() for x in said if "button map: " in x]
        types = [x.split("of port ")[1].strip() for x in said if "pad type of port " in x]
        if keys is None:
            return not said, "no map and no type sent" if not said else "; ".join(maps + types)
        ok = maps[-1:] == [keys.map] and types[-2:] == [f"1: {keys.types[0]}", f"2: {keys.types[1]}"]
        return ok, f"map {maps[-1] if maps else 'none'}, type {types[0][3:] if types else 'none'}"

    def verify(self, label: str, system: str, pid: str, choice: tuple[str, str] | None, six: bool,
               where: tuple[str, int, str] | None = None, log: bool = True) -> tuple[str, int, str] | None:
        if system not in PORTS:        # the word of RetroArch, once the game is running
            time.sleep(6)
            ok, said = self.told(system, choice)
            self.rows.append({"console": self.console, "system": system, "case": label, "ok": ok, "got": "", "log": said, "wrong": []})
            self.result(f"{system} {label} (log only)", ok, said)
            return None
        where = where or self.find_port(system, pid, choice)
        want = expected(self.catalog[system], choice, six)
        got = self.readings(system, pid, where, list(want))
        for _ in range(3):             # the game was asking the pad for something else all the time
            if again := [n for n, v in got.items() if not v]:
                got |= self.readings(system, pid, where, again)
        bad = wrong(want, got)
        marks = set().union(*(s for v in got.values() for s in v)) & MARKS
        if system in ("megadrive", "sega32x", "pcengine"):
            is_six = (choice[0] == "6btn" or (choice[0] == "auto" and six)) if choice else six
            if ("six" in marks) != is_six:
                bad.append(f"the pad has {'six' if 'six' in marks else 'two or three'} buttons")
        ok, said = self.told(system, choice) if log else (True, "")
        if not ok:
            bad.append(f"RetroArch says {said}")
        self.rows.append({"console": self.console, "system": system, "case": label, "ok": not bad, "got": table(got),
                          "log": said, "wrong": bad})
        self.result(f"{system} {label}", not bad, "; ".join(bad) or table(got))
        return where

    def speed(self, system: str, label: str) -> None:
        if self.program(system) != "retroarch":
            return
        began = self.log.uptime()
        fps, nominal, why = self.log.alone_speed(began)
        self.rows.append({"console": self.console, "system": system, "case": f"speed, {label}", "ok": speed_ok(fps, nominal),
                          "got": f"{fps} of {nominal}"})
        self.result(f"{system} {label}: full speed", speed_ok(fps, nominal), f"{fps} of {nominal} {why}")

    # the Fn menu with the game open

    def fn_menu(self, system: str, position: int, pad: dict, six: bool) -> None:
        """The next profile in the Fn menu: at once where RetroArch runs, and kept for the next opening."""
        now, then = ((pad["id"], f["id"]) for f in pad["profiles"][:2])
        live = self.program(system) == "retroarch"
        self.choose(system, now)
        pid = self.open_case(system, position)
        where = self.verify(f"{'/'.join(now)}, before the Fn menu", system, pid, now, six)
        said: list[str] = []
        # the lines of the reset and of the call come before it; the call is not there for a system with no
        # matches (or paused ones), and the standalone emulator has neither. One line too far is the save state.
        for down in (1,) if not live else (2,) if system in ("segacd", "saturn") else (3, 2):
            self.keys(f"k:fn,wait:1500,k:up*8,wait:400,{','.join(['k:down', 'wait:300'] * down)},k:a,wait:900,k:right,wait:500")
            self.shot(f"{system}-fn")
            self.keys("k:a,wait:700,k:fn,wait:1800")
            said = self.log.log_since_mark("grep -F 'buttons: profile '")
            if said:
                break
        text = said[-1].split("buttons: ")[1] if said else "lume-run said nothing"
        want = f"profile {then[1]} saved for the game, {'in use now' if live else 'for the next opening'}"
        self.result(f"{system} Fn menu: {now[1]} to {then[1]}", text == want, text)
        self.verify(f"{'/'.join(then if live else now)}, {'changed' if live else 'not yet changed'} with the game open", system,
                    pid, then if live else now, six, where, log=False)
        self.result(f"{system}: closes", self.close())
        kept = self.sh(f"grep -hE '^(pad|profile) = ' {LUME}/games/{system}.toml 2>/dev/null || true").strip()
        self.result(f"{system}: the choice is in the options of the game", kept == pads.layer_toml(*then).strip(), kept.replace("\n", ", "))
        pid = self.open_case(system, position)
        self.verify(f"{'/'.join(then)}, chosen in the Fn menu, opened again", system, pid, then, six)
        self.result(f"{system}: closes", self.close())

    # a system

    def check(self, system: str, game: int, only: list[str] | None, menu: bool) -> None:
        entry = self.catalog[system]
        rooms = {"megadrive": {"000_lume_pad_check_3.md": megadrive(b"J"), "000_lume_pad_check_6.md": megadrive(b"J6")},
                 "sega32x": {"000_lume_pad_check.32x": megadrive(b"J")}, "pcengine": {"000_lume_pad_check.pce": pcengine()}}.get(system, {})
        if not rooms and not self.games(system):
            print(f"SKIP {system}: no game on the card", flush=True)
            return
        for name, data in rooms.items():
            self.add_probe(system, name, data)
        if rooms:
            self.sh(f"lume-index {system}")
            self.until(lambda: all(self.position(system, n) for n in rooms), 20)
            time.sleep(1.5)            # the launcher reads the new list
        at = {n: self.position(system, n) for n in rooms}
        first = next(iter(at.values())) if rooms else game
        todo: list[tuple[tuple[str, str] | None, int, bool]] = [(c, first, False) for c in cases(entry)]
        if system == "megadrive":      # the automatic pad goes by the header: also with one that takes six
            todo[1:1] = [(None, at["000_lume_pad_check_6.md"], True)]
            todo[3:3] = [(("auto", "place"), at["000_lume_pad_check_6.md"], True)]
        timed = 0
        for choice, position, six in todo:
            label = ("nothing chosen" if choice is None else "/".join(choice)) + (", header with six" if six else "")
            if only and not any(o in label for o in only):
                continue
            try:
                self.choose(system, choice)
                pid = self.open_case(system, position)
                self.verify(label, system, pid, choice, six)
                if not rooms and timed < 2:
                    timed += 1
                    self.speed(system, label)
            except Stop:
                raise
            except Exception as e:     # one case does not stop the others
                self.result(f"{system} {label}", False, str(e))
                self.rows.append({"console": self.console, "system": system, "case": label, "ok": False, "got": "", "wrong": [str(e)]})
            if self.running() and not self.close():
                raise Stop("the game did not close")
        pad = next((p for p in reversed(entry["pads"]) if len(p["profiles"]) > 1), None)
        if menu and pad:
            try:
                self.fn_menu(system, first, pad, False)
            except Stop:
                raise
            except Exception as e:
                self.result(f"{system} Fn menu", False, str(e))

    def real_speed(self, system: str, position: int, choice: tuple[str, str]) -> None:
        """A game of the card without a choice and with one: the same speed."""
        for c in (None, choice):
            self.choose(system, c)
            self.open_case(system, position)
            time.sleep(12)
            self.speed(system, f"a game of the card, {'nothing chosen' if c is None else '/'.join(c)}")
            if not self.close():
                raise Stop("the game did not close")

    # before and after

    def config_sums(self) -> dict[str, str]:
        """The settings, the core options and the mappings of RetroArch, in RAM and on the card. Without
        video_refresh_rate: RetroArch writes what it read of the screen, and the last digit moves. The order of
        the lines does not count: it writes them in another one at times."""
        text = self.sh(f"find {' '.join(CONFIGS)} -type f '(' -name '*.cfg' -o -name '*.opt' -o -name '*.rmp' ')' | "
                       "while IFS= read -r f ; do echo \"$(grep -v '^video_refresh_rate = ' \"$f\" | sort | sha256sum | cut -c1-64)  $f\" ; done")
        return {x[66:]: x[:64] for x in text.splitlines()}

    def copy_settings(self, target: Path) -> None:
        """RetroArch's files and the choices of the launcher, to the PC."""
        r = subprocess.run(dev.ssh_argv(self.host, "cd / && tar -cf - $(ls -d home/game/.config/retroarch storage/system/retroarch "
                                                   "storage/system/lume/games storage/system/lume/systems 2>/dev/null)"),
                           stdin=subprocess.DEVNULL, capture_output=True)
        if r.returncode or len(r.stdout) < 10240:
            raise SystemExit("the settings were not copied: nothing was done")
        target.parent.mkdir(parents=True, exist_ok=True)
        target.write_bytes(r.stdout)
        print(f"   settings copied to {target.relative_to(REPO)} ({hashlib.sha256(r.stdout).hexdigest()[:12]})", flush=True)

    def finish(self) -> None:
        """Every cover goes only after the emulator ended, and the card is as it was."""
        if self.running():
            self.close()
        if not self.until(lambda: not self.running(), 20):
            print("FAIL an emulator is still open: the covers in RAM stay", flush=True)
            self.failed += 1
            return
        for w in (self.touch, self.health):
            if w:
                w.stop()
        self.touch = None
        kept_saves.fetch_ram(lambda cmd: dev.ssh_argv(self.host, cmd), f"{WORK}/cover/storage", self.console, REPO / "cache/kept-saves")
        for path in reversed(self.covered):
            self.sh(f"umount {path} || umount -l {path}")
        left = self.sh(f"grep -F pads-check /proc/mounts || true ; "
                       + " ; ".join(f"grep -F ' {p} ' /proc/mounts || true" for p in self.covered)).strip() if self.covered else ""
        for path in self.probes:       # never the file in RAM through a mount that stayed
            self.sh(f"umount {path} 2>/dev/null || umount -l {path} 2>/dev/null ; grep -qF ' {path} ' /proc/mounts || rm -f {path}")
        left += self.sh("grep -F 'lume_pad_check' /proc/mounts || true ; ls /storage/roms/*/*lume_pad_check* 2>/dev/null || true").strip()
        for path in self.made:
            self.sh(f"rmdir {path}")
        # the launcher counted there the games opened; only a list that changed is written
        for system, data in self.lists.items():
            if data is None:
                self.sh(f"rm -f /storage/roms/{system}/gamelist.xml")
        self.lists = {s: d for s, d in self.lists.items() if d is not None and self.read_list(s) != d}
        self.lists_back()
        self.sh(f"lume-index {' '.join(self.systems)} ; sync")
        self.result("the lists of games are equal", not any(self.read_list(s) != d for s, d in self.lists.items()))
        if not left:
            self.sh(f"rm -rf {WORK}")
        self.result("nothing stays mounted nor on the card", not left, left)


def main(argv: list[str] | None = None) -> int:
    ap = argparse.ArgumentParser(description=__doc__.splitlines()[0])
    ap.add_argument("--console", choices=tuple(HOSTS), required=True)
    ap.add_argument("--systems", nargs="+", choices=ORDER, default=list(ORDER))
    ap.add_argument("--game", action="append", default=[], metavar="SYSTEM=N", help="the position of the game of the card (default 1)")
    ap.add_argument("--only", action="append", help="only the cases with this text, e.g. 6btn")
    ap.add_argument("--no-menu", action="store_true")
    ap.add_argument("--speed-of", type=int, metavar="N", help="also the speed of this Mega Drive game, with and without a profile")
    ap.add_argument("--shots", type=Path)
    args = ap.parse_args(argv)
    game = {k: int(v) for k, _, v in (g.partition("=") for g in args.game)}
    c = PadsCheck(args.console, HOSTS[args.console], args.systems, args.shots)
    c.alone()
    timed = c.games("megadrive")[args.speed_of - 1] if args.speed_of else ""
    when = kept_saves.stamp()
    out = REPO / "cache/tmp/pads-check"
    c.copy_settings(out / f"{args.console}-settings-{when}.tar")
    settings, files = c.config_sums(), card_files(c.sh(CARD_FILES))
    try:
        c.start()
        for system in args.systems:
            c.check(system, game.get(system, 1), args.only, not args.no_menu)
            if system == "megadrive" and timed:
                c.real_speed(system, c.games(system).index(timed) + 1, ("6btn", "fight"))
    except Stop as e:
        c.result("the run went to its end", False, str(e))
    finally:
        c.finish()
        (out / f"{args.console}-{when}.json").write_text(json.dumps(c.rows, ensure_ascii=False, indent=1))
    after = c.config_sums()
    c.result(f"RetroArch's settings, options and mappings are equal ({len(settings)} files)", settings == after, differences(settings, after))
    now = card_files(c.sh(CARD_FILES))
    c.result(f"every save and state is equal ({len(files)} files)", files == now, str(kept_saves.changes(files, now)))
    print(f"hottest {c.health.hottest if c.health else '?'} C; {args.console}: {c.passed} passed, {c.failed} failed")
    return 1 if c.failed else 0


if __name__ == "__main__":
    raise SystemExit(main())
