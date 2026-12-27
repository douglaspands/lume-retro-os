#!/usr/bin/env python3
"""Device check of a real keyboard and mouse in the computer systems (msx-core 5.7).

Nothing has to be plugged in: hid_play.c makes a virtual keyboard and a virtual mouse on the console.
On the MSX, a cartridge of ours (built here, removed in the end) paints the whole screen with one
colour for what the emulated machine sees: the key alone, the key together with anything else (a
button of the pad that the same key would press), the mouse in the port, moving and clicked. Then
every key RetroArch uses as a shortcut is pressed and nothing may happen. In Doom, Enter starts a game
from the keyboard and the mouse turns the player. Pictures are looked at here and deleted.

    .venv/bin/python tests/device/keyboard_check.py --console r36s
"""
from __future__ import annotations

import argparse
import shlex
import subprocess
import sys
import tempfile
import time
from pathlib import Path

sys.path.insert(0, str(Path(__file__).resolve().parent))
import screen_color  # noqa: E402
from msx_check import HOSTS, Check  # noqa: E402

GAME = "/storage/roms/msx/000 lume keyboard check.rom"
TOOL, FIFO = "/run/hid_play", "/run/hid_play.fifo"
SHOTS = "/storage/screenshots"

# what the cartridge paints: the colour of the MSX palette and about how it looks
IDLE, FKEY, BOTH, PKEY, XKEY, CLICK, REST, MOVED = 1, 5, 8, 11, 12, 13, 14, 15
LOOKS = {IDLE: (0, 0, 0), FKEY: (80, 95, 245), BOTH: (235, 60, 55), PKEY: (220, 213, 140), XKEY: (35, 160, 48),
         CLICK: (192, 82, 184), REST: (193, 193, 193), MOVED: (255, 255, 255)}
NAMES = {IDLE: "nothing", FKEY: "F1 alone", BOTH: "more than the key", PKEY: "P alone", XKEY: "X alone",
         CLICK: "the click", REST: "a mouse at rest", MOVED: "the mouse moved"}
KEY = {"x": 45, "p": 25, "f1": 59, "enter": 28}
# the keys of RetroArch's shortcuts and of its keyboard pad: esc, f1 to f11, space, letters, signs
SHORTCUTS = [1, *range(59, 69), 87, 57, *range(16, 26), *range(30, 39), *range(44, 51), 51, 52, 41, 54, 70, 74, 78]


def assemble(items: list) -> bytes:
    """Bytes, labels (str) and jumps ((opcode, label): `jp`, or `djnz` for 0x10), from 0x4010 on."""
    def size(i) -> int:
        return 0 if isinstance(i, str) else 1 if isinstance(i, int) else 2 if i[0] == 0x10 else 3

    at, where = 0x4010, {}
    for i in items:
        if isinstance(i, str):
            where[i] = at
        at += size(i)
    out, at = bytearray(), 0x4010
    for i in items:
        if isinstance(i, tuple):
            to = where[i[1]]
            out += bytes([0x10, (to - at - 2) & 0xFF]) if i[0] == 0x10 else bytes([i[0], to & 0xFF, to >> 8])
        elif isinstance(i, int):
            out.append(i)
        at += size(i)
    return bytes(out)


def half(strobe: int) -> list[int]:
    """One of the four reads of the mouse, into (hl+)."""
    return [0x3E, 0x0F, 0xD3, 0xA0, 0x3E, strobe, 0xD3, 0xA1, 0x3E, 0x0E, 0xD3, 0xA0, 0xDB, 0xA2, 0x77, 0x23]


def cartridge() -> bytes:
    jp, jz, jnz, djnz, ld_de = 0xC3, 0xCA, 0xC2, 0x10, 0x11
    code = assemble([
        0xF3, 0x3E, 0x80, 0xD3, 0x99, 0x3E, 0x81, 0xD3, 0x99,           # no picture: only the backdrop
        0xAF, 0x32, 0x20, 0xE0,                                         # the mouse did not move yet
        "loop", 0x21, 0x00, 0xE0, 0x06, 0x09, 0x0E, 0x00,
        "row", 0xDB, 0xAA, 0xE6, 0xF0, 0xB1, 0xD3, 0xAA, 0xDB, 0xA9, 0x77, 0x23, 0x0C, (djnz, "row"),
        (ld_de, "patterns"),
        "next", 0x1A, 0xB7, (jz, "other"), 0x4F, 0x13, 0x21, 0x04, 0xE0, 0x06, 0x05,
        "compare", 0x1A, 0xBE, (jz, "same"), 0x0E, 0x00,
        "same", 0x13, 0x23, (djnz, "compare"), 0x79, 0xB7, (jz, "next"), 0xFE, 0x01, (jnz, "paint"),
        0x21, 0x10, 0xE0, *half(0x1F), *half(0x0F), *half(0x1F), *half(0x0F),
        0xE6, 0x10, 0x3E, CLICK, (jz, "paint"),
        0x3A, 0x20, 0xE0, 0xB7, 0x3E, MOVED, (jnz, "paint"),
        0x3A, 0x10, 0xE0, 0x21, 0x11, 0xE0, 0xB6, 0x23, 0xB6, 0x23, 0xB6, 0xE6, 0x0F, 0x3E, REST, (jz, "paint"),
        0x3A, 0x10, 0xE0, 0x21, 0x11, 0xE0, 0xA6, 0x23, 0xA6, 0x23, 0xA6, 0xE6, 0x0F, 0xFE, 0x0F, 0x3E, IDLE,
        (jz, "paint"),
        0x3E, 0x01, 0x32, 0x20, 0xE0, 0x3E, MOVED, (jp, "paint"),
        "other", 0x3E, BOTH,
        "paint", 0xD3, 0x99, 0x3E, 0x87, 0xD3, 0x99, 0x06, 0x00, "pause", (djnz, "pause"), (jp, "loop"),
        # rows 4 to 8 of the keyboard: X, P, F1, nothing
        "patterns", XKEY, 0xFF, 0xDF, 0xFF, 0xFF, 0xFF, PKEY, 0xDF, 0xFF, 0xFF, 0xFF, 0xFF,
        FKEY, 0xFF, 0xFF, 0xDF, 0xFF, 0xFF, IDLE, 0xFF, 0xFF, 0xFF, 0xFF, 0xFF, 0,
    ])
    rom = bytearray(0x4000)
    rom[:4] = b"AB\x10\x40"
    rom[0x10:0x10 + len(code)] = code
    return bytes(rom)


def seen(rgb: tuple[int, int, int]) -> int:
    """The colour of the cartridge nearest to what is on the screen."""
    return min(LOOKS, key=lambda c: sum((a - b) ** 2 for a, b in zip(LOOKS[c], rgb)))


def changed(a, b) -> float:
    """How much of the picture is different, 0 to 1."""
    from PIL import ImageChops

    d = ImageChops.difference(a, b).convert("L").point(lambda v: 255 if v > 24 else 0)
    return d.histogram()[255] / (d.width * d.height)


class KeyboardCheck(Check):
    systems = ("msx", "doom")

    def __init__(self, console: str, host: str):
        super().__init__(console, host, None)
        from lume_tool.paths import REPO_ROOT

        tool = screen_color.build(self.sh("uname -m").strip(), REPO_ROOT / "cache/tmp/hid_play",
                                  Path(__file__).with_name("hid_play.c"))
        self.put(TOOL, tool.read_bytes())
        self.sh(f"chmod 755 {TOOL}; setsid {TOOL} {FIFO} </dev/null >/run/hid_play.log 2>&1 &")
        if not self.until(lambda: bool(self.sh(f"[ -p {FIFO} ] && echo yes || true").strip()), 5):
            raise SystemExit("no virtual keyboard: " + self.sh("cat /run/hid_play.log"))

    def put(self, path: str, data: bytes) -> None:
        subprocess.run(self.dev.ssh_argv(self.host, f"cat > {shlex.quote(path)} && sync"), input=data, check=True)

    def hid(self, *lines: str) -> None:
        self.sh("printf '%s\\n' " + " ".join(shlex.quote(line) for line in lines) + f" > {FIFO}")

    def picture(self):
        from PIL import Image

        with tempfile.TemporaryDirectory(dir="cache/tmp") as tmp:
            png = Path(tmp) / "now.png"
            self.dev.cmd_shot(self.host, png)
            return Image.open(png).convert("RGB")

    def colour(self) -> int:
        im = self.picture()
        return seen(im.getpixel((im.width // 2, im.height // 2)))

    def paints(self, what: str, want: int) -> None:
        got = self.colour()
        self.result(f"msx: {what}", got == want, "" if got == want else f"it sees {NAMES[got]}, want {NAMES[want]}")

    def open(self, system: str, position: int) -> bool:
        self.log.mark_log()
        self.driver.open(system, position)
        return self.until(self.running, 30)

    def msx(self) -> None:
        self.put(GAME, cartridge())
        count = len(self.games("msx"))
        self.sh("lume-index")
        self.until(lambda: len(self.games("msx")) == count + 1, 20)
        if not self.result("msx: the cartridge opens", self.open("msx", 1)):
            return
        # the machine shows its own screens first
        self.until(lambda: self.colour() == REST, 40)
        self.paints("a mouse that was there is in the port", REST)
        for name, want in (("x", XKEY), ("p", PKEY), ("f1", FKEY)):
            self.hid(f"key {KEY[name]} 5000")
            time.sleep(1)
            self.paints(f"{name} is that key and nothing else", want)
            time.sleep(5)
        self.paints("the keys let go", REST)
        self.hid("move 10 0 40")
        time.sleep(1.5)
        self.paints("the mouse moves", MOVED)
        self.hid("click 272 5000")
        time.sleep(1)
        self.paints("the mouse clicks", CLICK)
        time.sleep(5)
        files = self.sh(f"ls {SHOTS} /storage/states/msx 2>/dev/null | wc -l").strip()
        self.hid(*(f"key {code} 60" for code in SHORTCUTS))
        time.sleep(len(SHORTCUTS) * 0.07 + 3)
        self.paints("after every shortcut key, the game goes on", MOVED)
        self.result("msx: no picture nor state was saved by a key",
                    self.sh(f"ls {SHOTS} /storage/states/msx 2>/dev/null | wc -l").strip() == files)
        self.hid(f"key {KEY['x']} 5000")
        time.sleep(1)
        self.paints("and it still answers", XKEY)
        time.sleep(5)
        self.result("msx: closes", self.close())

    def doom(self) -> None:
        if not self.result("doom: a game opens", self.open("doom", 1)):
            return
        time.sleep(8)
        for _ in range(5):
            self.hid(f"key {KEY['enter']} 100")
            time.sleep(1.2)
        time.sleep(3)
        a, b = self.picture(), self.picture()
        self.hid("move 12 0 40")
        time.sleep(1.5)
        c = self.picture()
        still, turned = changed(a, b), changed(b, c)
        self.result("doom: the keyboard starts a game and the mouse turns", turned > 0.1 and turned > 2 * still,
                    f"{still:.0%} of the picture changes alone, {turned:.0%} with the mouse")
        self.hid("key 17 1500")
        time.sleep(2)
        walked = changed(c, self.picture())
        self.result("doom: W walks", walked > still + 0.15, f"{walked:.0%}, {still:.0%} alone")
        self.result("doom: closes", self.close())

    def clean(self) -> None:
        if self.running():
            self.close()
        self.sh(f"echo quit > {FIFO}; sleep 1; rm -f {TOOL} {FIFO} /run/hid_play.log {shlex.quote(GAME)}; "
                f"rm -f '/storage/saves/msx/000 lume keyboard check'*; sync; lume-index")
        self.lists_back()


def main(argv: list[str] | None = None) -> int:
    ap = argparse.ArgumentParser(description=__doc__.splitlines()[0])
    ap.add_argument("--console", choices=tuple(HOSTS), required=True)
    ap.add_argument("--host")
    args = ap.parse_args(argv)
    c = KeyboardCheck(args.console, args.host or HOSTS[args.console])
    try:
        if c.running():
            raise SystemExit(f"{args.console}: a game is open: nothing was done")
        c.msx()
        c.doom()
    finally:
        c.clean()
    print(f"{args.console}: {c.passed} passed, {c.failed} failed")
    return 1 if c.failed else 0


if __name__ == "__main__":
    raise SystemExit(main())
