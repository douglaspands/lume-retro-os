"""The calls an emulator makes to the GPU and display drivers, per frame, and their CPU time
(gpu-driver-tuning 7.1).

    .venv/bin/python tests/device/drm_calls.py --console ga36 --tools DIR --systems psp n64 snes

DIR holds flipcost and drmcalls.so (tools/gpu-driver-ab/drmcalls.c) for the console. A start script is
mounted over the emulator; it loads the counter and runs a copy of the program with the configuration,
the saves and the states in RAM: the player's files are not read by the game nor written. Every system
runs once without the counter and once with it (--runs), so the price of counting is seen.

For each call: how many per frame, CPU and wall time per frame, without the price of the measurement.
The time is the caller's; the kernel's own threads and the driver library's work are not in it.
Games are shown by position only.

--psp-state opens the PSP game at a save state (a copy in RAM). Every window (--windows,
--window seconds) is shown by itself: a short drop disappears in the mean of all of them.
"""
from __future__ import annotations

import argparse
import base64
import struct
import sys
import time
from pathlib import Path

REPO = Path(__file__).resolve().parents[2]
sys.path[:0] = [str(REPO / "src"), str(REPO / "tests/device")]
from driver_ab import RETROARCH, WORK, DriverBench, start_script  # noqa: E402
import kept_saves  # noqa: E402
from lume_tool import dev  # noqa: E402
from msx_check import HOSTS  # noqa: E402
from n64_bench import parse  # noqa: E402
from picture_check import untouched  # noqa: E402
from quiet import Around  # noqa: E402

PPSSPP_DIR = "/usr/lib/ppsspp-standalone"
PPSSPP = f"{PPSSPP_DIR}/PPSSPPSDL"
ROWS, EMPTY, WAITED = 259, 258, 255
NAMES = {0x09: "gem close", 0x2d: "handle to dma-buf", 0x2e: "dma-buf to handle", 0x3a: "wait for refresh",
         0xb0: "page flip", 0xbc: "atomic commit", 0xbf: "syncobj create", 0xc0: "syncobj destroy",
         0xc1: "syncobj to fd", 0xc2: "fd to syncobj", 0xc3: "syncobj wait", 0xc4: "syncobj reset",
         256: "mmap", 257: "munmap"}
LIMA = {0x40: "param", 0x41: "create", 0x42: "info", 0x43: "submit", 0x44: "wait", 0x45: "context", 0x46: "context free",
        WAITED: "wait, not a question"}
PANFROST = {0x40: "submit", 0x41: "wait", 0x42: "create", 0x43: "mmap offset", 0x44: "param", 0x45: "bo offset",
            0x48: "madvise"}


def rows(data: bytes) -> list[tuple[int, int, int]]:
    """(count, wall ns, CPU ns) of each row of the counter's table."""
    v = struct.unpack(f"<{ROWS * 3}Q", data)
    return [v[i:i + 3] for i in range(0, len(v), 3)]


def per_frame(first: bytes, last: bytes, frames: int) -> dict[int, tuple[float, float, float]]:
    """call -> (times, CPU us, wall us) per frame, without the price of the measurement."""
    a, b = rows(first), rows(last)
    n, wall, cpu = b[EMPTY]
    price = (wall / n, cpu / n) if n else (0.0, 0.0)
    out = {}
    for i in range(EMPTY):
        count, w, c = (y - x for x, y in zip(a[i], b[i]))
        if count:
            out[i] = (count / frames, max(0.0, c - count * price[1]) / 1e3 / frames,
                      max(0.0, w - count * price[0]) / 1e3 / frames)
    return out


def psp_script(run: str, state: bool = False, mask: str = "e") -> str:
    return ("#!/bin/sh\n"
            f"export XDG_CONFIG_HOME={WORK}/psp-config\n" + preload(run, mask)
            + f'exec {WORK}/psp/PPSSPPSDL "$@"' + (f" --state={WORK}/state.ppst" if state else "") + "\n")


def preload(run: str, mask: str = "e") -> str:
    """The environment of a run: plain or counted, with +fast for the library of --preload.

    With +pin the whole program, every thread it makes later included, stays on the CPUs of --pin."""
    base, *more = run.split("+")
    libs = [f"{WORK}/{n}.so" for n, on in (("drmcalls", base == "counted"), ("fast", "fast" in more)) if on]
    return (f"{WORK}/pin $$ {mask}\n" if "pin" in more else "") + (
        f"export LUME_DRM_CALLS={WORK}/calls\n" if base == "counted" else "") + (
        f"export LD_PRELOAD={':'.join(libs)}\n" if libs else "")


class Calls(DriverBench):
    def program(self, system: str) -> str:
        return PPSSPP if system == "psp" else RETROARCH

    def off(self) -> None:
        for path in (PPSSPP, RETROARCH, self.lib):
            self.sh(f"while grep -q ' {path} ' /proc/mounts ; do umount -l {path} || break ; done")
            if self.sh(f"grep -q ' {path} ' /proc/mounts && echo left || true").strip():
                raise RuntimeError(f"{path}: still mounted")

    def emulator(self, system: str) -> int:
        name = "PPSSPPSDL" if system == "psp" else "retroarch"
        found: list[str] = []

        def started() -> bool:
            found[:] = self.sh(f"for p in $(pidof {name}) ; do case $(readlink /proc/$p/exe) in "
                               f"{WORK}/*) echo $p ;; esac ; done").split()
            return bool(found)

        if not self.until(started, 40):
            raise RuntimeError("the emulator under test did not start")
        return int(found[0])

    def table(self, name: str) -> bytes:
        return base64.b64decode(self.sh(f"base64 {WORK}/{name}"))

    def one(self, system: str, position: int, delay: float, window: float, counted: bool, names: dict[int, str],
            windows: int) -> None:
        self.sh(f"rm -f {WORK}/calls ; truncate -s {ROWS * 24} {WORK}/calls ; chmod 666 {WORK}/calls")
        self.driver.open(system, position)
        pid = self.emulator(system)
        text = self.sh(f"{WORK}/flipcost {pid} {delay} {windows} {window} {WORK}/calls {WORK}/t")
        parts = [parse(x) for x in text.split("WINDOW")[:windows]]
        for i, r in enumerate(parts):
            self.show(r, f"{i + 1}: " if windows > 1 else "",
                      per_frame(self.table(f"t{i}"), self.table(f"t{i + 1}"), r["frames"]) if counted else None, names)
        if not self.close():
            raise RuntimeError("the game did not close")


    def show(self, r: dict, head: str, calls: dict | None, names: dict[int, str]) -> None:
        n, wall = r["frames"], r["wall"]
        cpu = sum(t[0] for t in r["threads"].values())
        threads = sorted((ns for ns, _ in r["threads"].values()), reverse=True)[:3]
        print(f"   {head}{n / wall:.1f} pictures/s; CPU per picture {cpu / 1e6 / n:.2f} ms, of one core {cpu / 1e7 / wall:.0f}%; "
              f"busiest threads {', '.join(f'{ns / 1e7 / wall:.0f}%' for ns in threads)}", flush=True)
        if calls is None:
            return
        real = [v for i, v in calls.items() if i != WAITED]  # counted in "wait" already
        total = sum(c for _, c, _ in real)
        print(f"   calls {sum(k for k, _, _ in real):.1f} per picture, CPU {total / 1e3:.3f} ms per picture, "
              f"{total * n / wall / 1e4:.1f}% of one core, {100 * total * 1e3 * n / cpu:.1f}% of the emulator's CPU")
        for i, (k, c, w) in sorted(calls.items(), key=lambda kv: (kv[0] != WAITED, -kv[1][1]))[:9]:
            print(f"      {names.get(i, hex(i)):<18} {k:8.2f} per picture  CPU {c:8.1f} us  wall {w:8.1f} us", flush=True)


def main() -> int:
    ap = argparse.ArgumentParser(description=__doc__, formatter_class=argparse.RawDescriptionHelpFormatter)
    ap.add_argument("--console", choices=("ga36", "r36s"), required=True)
    ap.add_argument("--tools", type=Path, required=True)
    ap.add_argument("--systems", nargs="+", required=True, metavar="SYSTEM[:POSITION]")
    ap.add_argument("--runs", default="plain,counted",
                    help="plain or counted, then +lib (the driver of --lib) and +fast (the library of --preload)")
    ap.add_argument("--lib", type=Path)
    ap.add_argument("--preload", type=Path)
    ap.add_argument("--pin", default="e", metavar="HEXMASK", help="the CPUs of a run with +pin (default: all but CPU 0)")
    ap.add_argument("--delay", type=float, default=20.0, help="seconds from the program to the first window")
    ap.add_argument("--window", type=float, default=10.0)
    ap.add_argument("--windows", type=int, default=2)
    ap.add_argument("--psp-state", type=Path)
    ap.add_argument("--cool", type=float, default=58.0)
    args = ap.parse_args()
    runs = args.runs.split(",")
    for run in runs:
        base, *more = run.split("+")
        if base not in ("plain", "counted") or set(more) - {"lib", "fast", "pin"}:
            raise SystemExit(f"{run}: not a run")
        if ("lib" in more and not args.lib) or ("fast" in more and not args.preload):
            raise SystemExit(f"{run}: its file was not given")
    wanted = [(s.split(":")[0], int(s.split(":")[1]) if ":" in s else 0) for s in args.systems]
    Calls.systems = tuple(dict.fromkeys(s for s, _ in wanted))
    names = {**NAMES, **(LIMA if args.console == "ga36" else PANFROST)}
    c = Calls(args.console, HOSTS[args.console], None)
    c.lib = c.sh("ls /usr/lib/libgallium-*.so").strip()
    if c.running() or c.sh(f"[ -e {WORK} ] && echo yes || true").strip():
        raise SystemExit("the console is in use, or a run was cut short: nothing was done")
    for system in Calls.systems:
        c.own_file(c.program(system))
    around = Around(c.sh, lambda x: dev.ssh_argv(c.host, x), args.console)
    try:
        c.sh(f"mkdir -p {WORK}/saves {WORK}/states {WORK}/bin {WORK}/psp "
             f"{WORK}/psp-config/ppsspp/PSP/SYSTEM ; cp {RETROARCH} {WORK}/bin/")
        for file, name in ((args.lib, "driver"), (args.preload, "fast")):
            if file:
                c.send(file.read_bytes(), f"{WORK}/{name}.so", "755")
        c.send((args.tools / "flipcost").read_bytes(), f"{WORK}/flipcost", "755")
        if "+pin" in args.runs:
            c.send((args.tools / "pin").read_bytes(), f"{WORK}/pin", "755")
        c.send((args.tools / "drmcalls.so").read_bytes(), f"{WORK}/drmcalls.so", "755")
        if "psp" in Calls.systems:
            c.sh(f"cp {PPSSPP} {WORK}/psp/ ; ln -s {PPSSPP_DIR}/assets {WORK}/psp/assets ; "
                 f"cp /storage/saves/psp/ppsspp/PSP/SYSTEM/*.ini {WORK}/psp-config/ppsspp/PSP/SYSTEM/")
        if args.psp_state:
            c.send(args.psp_state.read_bytes(), f"{WORK}/state.ppst")
        c.sh(f"chmod -R a+rwX {WORK}")
        keys = {"savefile_directory": f"{WORK}/saves", "savestate_directory": f"{WORK}/states"}
        for run in dict.fromkeys(runs):
            c.sh(f"ln -s {WORK}/bin {WORK}/bin-{run}")
            text = start_script(run, keys, False)
            c.send(text.replace("\nexec ", "\n" + preload(run, args.pin) + "exec ").encode(), f"{WORK}/start-{run}", "755")
            c.send(psp_script(run, bool(args.psp_state), args.pin).encode(), f"{WORK}/start-psp-{run}", "755")
        for system, position in wanted:
            games = c.games(system)
            if not games:
                print(f"SKIP {system}: no game", flush=True)
                continue
            position = position or (untouched(games, c.before[system]) or [1])[0]
            for run in runs:
                c.off()
                if "+lib" in run:
                    c.mount(f"{WORK}/driver.so", c.lib)
                c.mount(f"{WORK}/start-{'psp-' if system == 'psp' else ''}{run}", c.program(system))
                print(f"{system} #{position} {run}", flush=True)
                c.cool(args.cool)
                try:
                    c.one(system, position, args.delay, args.window, run.startswith("counted"), names,
                          args.windows)
                except RuntimeError as e:
                    print(f"   FAILED: {e}", flush=True)
                    if c.running():
                        c.close()
                time.sleep(2)
    finally:
        if c.running():
            c.close()
        c.off()
        c.clean()
        kept_saves.fetch_ram(lambda x: dev.ssh_argv(c.host, x), WORK, args.console, REPO / "cache/kept-saves")
        c.sh(f"rm -rf {WORK}")
        gone = [f for s in Calls.systems for f in c.before[s] - c.written(s)]
        print(f"THE CARD LOST {len(gone)} SAVE FILES" if gone else "every save of the start is on the card", flush=True)
        around.end(c.running())
    return 0


if __name__ == "__main__":
    raise SystemExit(main())
