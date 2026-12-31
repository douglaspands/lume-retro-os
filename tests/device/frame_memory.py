"""The contiguous memory of the linear frames of RetroArch (patch 0023, LUME_FRAME_DMABUF=1), on a console.

    .venv/bin/python tests/device/frame_memory.py --console ga36 --bin FILE --games psx:1 saturn:5 [--cycles 10] [--refused]

Only reads what the kernel counts: free contiguous memory, buffers shared with the GPU and requests refused
(cma_alloc_fail), with each game open and with the Lume menu over it, and after --cycles openings. CmaFree is
less than what can be had: the kernel lends this memory to files and takes it back. With --refused the first
game opens once more with the first buffer refused inside RetroArch (LUME_FRAME_DMABUF_REFUSE=1, no memory is
taken): it has to go on with a picture. Saves and states go to RAM. No picture is kept.
"""

from __future__ import annotations

import argparse
import re
import signal
import tempfile
import time
from pathlib import Path

from driver_ab import RETROARCH, WORK, kept_saves, start_script
from driver_soak import ALIVE, REPO, Soak, guard_script, speed, stop
from msx_check import HOSTS
from quiet import Around

LINEAR, COPY = "frames written into linear dma-buf", "frames go through glTexSubImage"


def way(lines: list[str]) -> str:
    """Which way the frames of the last game took, by the last line of the log about it."""
    said = [("linear" if LINEAR in x else "copy") for x in lines if LINEAR in x or COPY in x]
    return said[-1] if said else "not said"


def counters(text: str) -> dict[str, float]:
    """MB of contiguous memory (all, free), MB shared as dma-buf, and requests made and refused since the boot."""
    def one(pattern: str) -> int:
        return int(m[1]) if (m := re.search(pattern, text, re.M)) else 0

    return {"all": one(r"^CmaTotal: +(\d+) kB") / 1024, "free": one(r"^CmaFree: +(\d+) kB") / 1024,
            "shared": one(r"^Total \d+ objects, (\d+) bytes") / 2**20,
            "asked": one(r"^cma_alloc_success (\d+)"), "refused": one(r"^cma_alloc_fail (\d+)")}


def told(c: dict[str, float]) -> str:
    return f"{c['free']:.1f} of {c['all']:.0f} MB free, {c['shared']:.1f} MB shared, {c['refused']:.0f} refused since the boot"


def light(pixels: bytes) -> tuple[float, int]:
    """(part of the points that are not black, number of colours) of an RGB picture."""
    points = [pixels[i:i + 3] for i in range(0, len(pixels) - 2, 3)]
    return sum(max(p) > 24 for p in points) / max(1, len(points)), len(set(points))


class Memory(Soak):
    def counters(self) -> dict[str, float]:
        return counters(self.sh(f"touch {ALIVE} ; cat /proc/meminfo /proc/vmstat /sys/kernel/debug/dma_buf/bufinfo"))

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

    def refused(self, system: str, position: int, settle: float, usual: tuple[float, int]) -> None:
        self.umount()
        self.mount(f"{WORK}/start-refused", RETROARCH)
        opened = self.start(system, position, settle)
        self.result(f"refused: {system} {position} opens", opened)
        if opened:
            took, going, (lit, colours) = self.way(), self.moving(), self.picture()
            self.result("refused: the frames take the old way", took == "copy", took)
            self.result("refused: the game goes on", going > 20, f"{going:.0f} frames/s")
            self.result("refused: the screen has a picture", lit > 0.02 and colours > 8,
                        f"{lit:.0%} not black, {colours} colours; the linear way at the same time {usual[0]:.0%}, {usual[1]} colours")
            self.result("refused: it closes", self.close())
        self.umount()
        self.mount(f"{WORK}/start-image", RETROARCH)
        self.driver.wait_ready()
        self.result("the next opening takes the linear way again", self.start(system, position, 8) and self.way() == "linear")
        self.close()


def main(argv: list[str] | None = None) -> int:
    ap = argparse.ArgumentParser(description=__doc__.splitlines()[0])
    ap.add_argument("--console", choices=tuple(HOSTS), required=True)
    ap.add_argument("--bin", type=Path, help="RetroArch to try; the installed one without it")
    ap.add_argument("--games", nargs="+", required=True, metavar="SYSTEM:POSITION")
    ap.add_argument("--cycles", type=int, default=10)
    ap.add_argument("--settle", type=float, default=20)
    ap.add_argument("--refused", action="store_true", help="also open the first game with a buffer refused")
    args = ap.parse_args(argv)
    games = [(s, int(p)) for s, p in (x.split(":") for x in args.games)]
    Memory.systems = tuple(dict.fromkeys(s for s, _ in games))
    c = Memory(args.console, HOSTS[args.console], None)
    if c.running():
        raise SystemExit(f"{args.console}: a game is open: nothing was done")
    if c.sh(f"[ -e {WORK} ] && echo yes || true").strip():
        raise SystemExit(f"{args.console}: another run left files: use --recover of driver_ab.py first")
    for s in (signal.SIGTERM, signal.SIGHUP):
        signal.signal(s, stop)
    around = Around(c.sh, lambda x: c.dev.ssh_argv(c.host, x), args.console)
    try:
        c.sh(f"mkdir -p {WORK}/saves {WORK}/states {WORK}/bin-image ; chmod 777 {WORK} {WORK}/saves {WORK}/states")
        c.sh(f"cp {RETROARCH} {WORK}/bin-image/retroarch")
        if args.bin:
            c.send(args.bin.read_bytes(), f"{WORK}/bin-image/retroarch", "755")
        keys = {"savefile_directory": f"{WORK}/saves", "savestate_directory": f"{WORK}/states"}
        c.send(start_script("image", keys, False, env={"LUME_FRAME_DMABUF": "1"}).encode(), f"{WORK}/start-image", "755")
        c.send(guard_script().encode(), f"{WORK}/guard", "755")
        c.send(start_script("image", keys, False, env={"LUME_FRAME_DMABUF": "1", "LUME_FRAME_DMABUF_REFUSE": "1"}).encode(),
               f"{WORK}/start-refused", "755")
        c.umount()
        c.sh(f"touch {ALIVE} ; setsid {WORK}/guard < /dev/null > /dev/null 2>&1 &")
        c.mount(f"{WORK}/start-image", RETROARCH)
        system, position = games[0]
        first, seen = c.counters(), {}
        print(f"at the launcher: {told(first)}", flush=True)
        for s, p in games:
            if not c.result(f"{s} {p} opens", c.start(s, p, args.settle)):
                continue
            took, free, (lit, colours) = c.way(), c.counters(), c.picture()
            seen.setdefault((s, p), (lit, colours))
            shown = c.shown()
            c.keys("k:fn,wait:2000")
            under = c.counters()
            c.keys("k:fn,wait:1500")
            c.result(f"{s} {p} takes the linear way and nothing is refused", took == "linear" and under["refused"] == first["refused"],
                     f"{took}; {told(free)}; under the Lume menu {told(under)}")
            c.result(f"{s} {p} goes on after the menu", c.moving() > 20)
            c.result(f"{s} {p}: the Lume menu did show", c.until(lambda: c.shown() > shown, 40))
            c.result(f"{s} {p} closes", c.close())
        c.driver.wait_ready()
        after, bad = [c.counters()], 0
        for _ in range(args.cycles):
            bad += not (c.start(system, position, 6) and c.way() == "linear" and c.close())
            c.driver.wait_ready()
            after.append(c.counters())
        c.result(f"{args.cycles} openings and closings, always the linear way", not bad, f"{bad} bad")
        c.result("no buffer stays shared", after[-1]["shared"] <= after[0]["shared"] + 0.1,
                 "MB shared at the launcher after each: " + " ".join(f"{x['shared']:.1f}" for x in after))
        c.result("no request is refused", after[-1]["refused"] == first["refused"], told(after[-1]))
        if args.refused:
            c.refused(system, position, args.settle, seen.get((system, position), (0.0, 0)))
    finally:
        if c.running():
            c.close()
        c.umount()
        c.clean()
        kept_saves.fetch_ram(lambda x: c.dev.ssh_argv(c.host, x), WORK, args.console, REPO / "cache/kept-saves")
        c.sh(f"rm -rf {WORK}")
        c.result("nothing is left running and the configuration of the user is untouched", around.end(c.running()))
    gone = [f for s in Memory.systems for f in c.before[s] - c.written(s)]
    c.result("every save of the start is on the card", not gone, str(len(gone)))
    print(f"{args.console}: {c.passed} passed, {c.failed} failed")
    return 1 if c.failed else 0


if __name__ == "__main__":
    raise SystemExit(main())
