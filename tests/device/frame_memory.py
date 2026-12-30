"""The contiguous memory of the linear frames of RetroArch (patch 0023, LUME_FRAME_DMABUF=1), on a console.

    .venv/bin/python tests/device/frame_memory.py --console ga36 --bin FILE --games psx:1 saturn:5 [--cycles 10] [--leave 3]

For each game: how much can still be had with the game open and with the Lume menu over it. Then the first
game is opened and closed --cycles times, and what can be had must not shrink. Then almost all the memory is
held by cma_hold.c (--leave MB stay) and the same game has to open, go on and show a picture. Saves and
states go to RAM. It is only for a console whose display takes contiguous memory: the R36S has an IOMMU
there, the frames take common memory, and the first version of this test took it down (2026-12-30).
Without --hold the part without memory is left out. The log line of the frontend says which way the frames took. No picture is kept.
"""

from __future__ import annotations

import argparse
import re
import signal
import subprocess
import tempfile
import time
from pathlib import Path

from driver_ab import RETROARCH, WORK, kept_saves, start_script
from driver_soak import ALIVE, REPO, Soak, guard_script, speed, stop
from msx_check import HOSTS

SOURCE = Path(__file__).with_name("cma_hold.c")
PLATFORM = {"ga36": ("arm/v7", "armv7")}
LINEAR, COPY = "frames written into linear dma-buf", "frames go through glTexSubImage"


def way(lines: list[str]) -> str:
    """Which way the frames of the last game took, by the last line of the log about it."""
    said = [("linear" if LINEAR in x else "copy") for x in lines if LINEAR in x or COPY in x]
    return said[-1] if said else "not said"


def room(text: str) -> tuple[int, int]:
    """MB that can be had in pieces of 1 MB and of 4 MB."""
    n = {int(size): int(count) * int(size) for count, size in re.findall(r"^CAN HAVE (\d+) x (\d+) MB$", text, re.M)}
    return n[1], n[4]


def light(pixels: bytes) -> tuple[float, int]:
    """(part of the points that are not black, number of colours) of an RGB picture."""
    points = [pixels[i:i + 3] for i in range(0, len(pixels) - 2, 3)]
    return sum(max(p) > 24 for p in points) / max(1, len(points)), len(set(points))


def build(platform: str, arch: str) -> bytes:
    from lume_tool.container import ALPINE_VERSION

    out = REPO / "cache/tmp/frame-memory"
    out.mkdir(parents=True, exist_ok=True)
    subprocess.run(["podman", "run", "--rm", "--network=none", "--platform", f"linux/{platform}", "--security-opt", "label=disable",
                    "-v", f"{SOURCE.parent}:/src:ro", "-v", f"{out}:/out", f"localhost/lume-builder:{ALPINE_VERSION}-{arch}",
                    "gcc", "-O2", "-Wall", "-Wextra", "-Werror", "-o", f"/out/cma_hold.{arch}", f"/src/{SOURCE.name}"], check=True)
    return (out / f"cma_hold.{arch}").read_bytes()


class Memory(Soak):
    def room(self) -> tuple[int, int]:
        return room(self.sh(f"touch {ALIVE} ; {WORK}/cma_hold try 1 ; {WORK}/cma_hold try 4"))

    def picture(self) -> tuple[float, int]:
        from lume_tool.shots import decode_png

        with tempfile.TemporaryDirectory(dir="cache/tmp") as tmp:
            png = Path(tmp) / "shot.png"
            self.dev.cmd_shot(self.host, png)
            whole = decode_png(png.read_bytes()).rgb
            return light(b"".join(whole[i:i + 3] for i in range(0, len(whole), 3 * 17)))

    def start(self, system: str, position: int, settle: float) -> bool:
        self.sh(f"touch {ALIVE}")
        self.log.mark_log()
        self.driver.open(system, position)
        if not self.until(self.running, 60):
            return False
        time.sleep(settle)
        return self.running()

    def way(self) -> str:
        return way(self.log.log_since_mark(f"grep -F -e '{LINEAR}' -e '{COPY}'"))

    def moving(self) -> float:
        a = self.frame()
        time.sleep(3)
        return speed(a, self.frame())

    def without_memory(self, system: str, position: int, leave: int, settle: float, had: int) -> None:
        self.sh(f"setsid {WORK}/cma_hold {leave} 90 < /dev/null > {WORK}/held 2>&1 &")
        time.sleep(3)
        print(f"now {self.sh(f'cat {WORK}/held').strip()}", flush=True)
        opened = self.start(system, position, settle)
        self.result(f"without memory {system} {position} opens", opened)
        if opened:
            took, going, (lit, colours) = self.way(), self.moving(), self.picture()
            self.result("without memory the frames take the old way", took == "copy", took)
            self.result("without memory the game goes on", going > 20, f"{going:.0f} frames/s")
            self.result("without memory the screen has a picture", lit > 0.02 and colours > 8, f"{lit:.0%} not black, {colours} colours")
            self.result("without memory it closes", self.close())
        self.sh("pkill cma_hold || true")
        self.driver.wait_ready()
        time.sleep(2)
        last = self.room()
        self.result("the memory held is back", last[1] >= had - 4, f"{last[0]}/{last[1]} MB")
        self.result("the game opens in the linear way again", self.start(system, position, 8) and self.way() == "linear")
        self.close()


def main(argv: list[str] | None = None) -> int:
    ap = argparse.ArgumentParser(description=__doc__.splitlines()[0])
    ap.add_argument("--console", choices=tuple(PLATFORM), required=True)
    ap.add_argument("--bin", type=Path, help="RetroArch to try; the installed one without it")
    ap.add_argument("--games", nargs="+", required=True, metavar="SYSTEM:POSITION")
    ap.add_argument("--cycles", type=int, default=10)
    ap.add_argument("--leave", type=int, default=3, metavar="MB")
    ap.add_argument("--settle", type=float, default=20)
    ap.add_argument("--hold", action="store_true", help="also take almost all the memory and open the first game")
    args = ap.parse_args(argv)
    games = [(s, int(p)) for s, p in (x.split(":") for x in args.games)]
    tool = build(*PLATFORM[args.console])
    Memory.systems = tuple(dict.fromkeys(s for s, _ in games))
    c = Memory(args.console, HOSTS[args.console], None)
    if c.running():
        raise SystemExit(f"{args.console}: a game is open: nothing was done")
    if c.sh(f"[ -e {WORK} ] && echo yes || true").strip():
        raise SystemExit(f"{args.console}: another run left files: use --recover of driver_ab.py first")
    for s in (signal.SIGTERM, signal.SIGHUP):
        signal.signal(s, stop)
    try:
        c.sh(f"mkdir -p {WORK}/saves {WORK}/states {WORK}/bin-image ; chmod 777 {WORK} {WORK}/saves {WORK}/states")
        c.sh(f"cp {RETROARCH} {WORK}/bin-image/retroarch")
        if args.bin:
            c.send(args.bin.read_bytes(), f"{WORK}/bin-image/retroarch", "755")
        keys = {"savefile_directory": f"{WORK}/saves", "savestate_directory": f"{WORK}/states"}
        c.send(start_script("image", keys, False, env={"LUME_FRAME_DMABUF": "1"}).encode(), f"{WORK}/start-image", "755")
        c.send(guard_script().encode(), f"{WORK}/guard", "755")
        c.send(tool, f"{WORK}/cma_hold", "755")
        c.umount()
        c.sh(f"touch {ALIVE} ; setsid {WORK}/guard < /dev/null > /dev/null 2>&1 &")
        c.mount(f"{WORK}/start-image", RETROARCH)
        system, position = games[0]
        first = c.room()
        print(f"at the launcher: {first[0]} MB in pieces of 1, {first[1]} MB in pieces of 4", flush=True)
        for s, p in games:
            if not c.result(f"{s} {p} opens", c.start(s, p, args.settle)):
                continue
            took, free = c.way(), c.room()
            c.keys("k:fn,wait:2000")
            under = c.room()
            c.keys("k:fn,wait:1500")
            c.result(f"{s} {p} takes the linear way and leaves room", took == "linear" and under[1] >= 4,
                     f"{took}; {free[0]}/{free[1]} MB, under the Lume menu {under[0]}/{under[1]} MB (pieces of 1 / of 4)")
            c.result(f"{s} {p} goes on after the menu", c.moving() > 20)
            c.result(f"{s} {p} closes", c.close())
        c.driver.wait_ready()
        after, bad = [c.room()], 0
        for _ in range(args.cycles):
            bad += not (c.start(system, position, 6) and c.way() == "linear" and c.close())
            c.driver.wait_ready()
            after.append(c.room())
        c.result(f"{args.cycles} openings and closings, always the linear way", not bad, f"{bad} bad")
        c.result("nothing leaks", min(x[1] for x in after[-3:]) >= after[0][1] - 4,
                 "MB in pieces of 4 after each: " + " ".join(str(x[1]) for x in after))
        if args.hold:
            c.without_memory(system, position, args.leave, args.settle, first[1])
    finally:
        c.sh("pkill cma_hold || true")
        if c.running():
            c.close()
        c.umount()
        c.clean()
        kept_saves.fetch_ram(lambda x: c.dev.ssh_argv(c.host, x), WORK, args.console, REPO / "cache/kept-saves")
        c.sh(f"rm -rf {WORK}")
    gone = [f for s in Memory.systems for f in c.before[s] - c.written(s)]
    c.result("every save of the start is on the card", not gone, str(len(gone)))
    print(f"{args.console}: {c.passed} passed, {c.failed} failed")
    return 1 if c.failed else 0


if __name__ == "__main__":
    raise SystemExit(main())
