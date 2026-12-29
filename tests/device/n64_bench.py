#!/usr/bin/env python3
"""The CPU cost of the same frames of an N64 game in several builds of the core, on one console
(emulator-code-tuning 2.3).

A game is opened from the launcher and left alone, so from the boot it shows the same frames every
time. Between two frame numbers of RetroArch the script reads the CPU time of each thread of the
process: milliseconds of the emulation thread per frame, for the same work, whatever the speed of
the run was. The wall time of the same frames gives the speed (100% is the game's own refresh).

    .venv/bin/python tests/device/n64_bench.py --console r36s --tool cache/tmp/framecost-aarch64 \\
        --core A=cache/tmp/out/a.so --core B=cache/tmp/out/b.so --runs A,B,A --games 1,3,4 \\
        [--from-frame 1500] [--to-frame 4500] [--profile DIR] [--counters] \\
        [--state FILE --load-frame 300]

--core NAME=image uses the core of the image. A core under test is mounted over the image's (in RAM:
gone at the end and at any reboot), so the core id, the options and the profile of the power service
stay the same. The saves, states and game lists of the system are put back in the end. Games are
positions in the launcher's list; no name is printed. --state starts one game from a save state: it is
loaded at --load-frame, and the measured frames count from the boot as before. The tool is tools/core-ab-harness/framecost.c.
"""
from __future__ import annotations

import argparse
import re
import shlex
import subprocess
import sys
import time
from pathlib import Path

sys.path.insert(0, str(Path(__file__).resolve().parent))
from msx_check import HOSTS, Check  # noqa: E402

SYSTEM = "n64"
CORE = "/usr/lib/libretro/parallel_n64_lume_libretro.so"
WORK = "/run/lume-n64-bench"
ASIDE = "/storage/system/n64-bench"
NOMINAL = 60.0


def parse(text: str) -> dict:
    """The answer of framecost: frames, wall seconds, CPU per thread, counters."""
    out = {"threads": {}, "counters": {}}
    for line in text.splitlines():
        part = line.split()
        if line.startswith("ERROR"):
            raise RuntimeError(line)
        if line.startswith("FRAMES"):
            out["frames"], out["wall"] = int(part[2]) - int(part[1]), float(part[4])
        elif line.startswith("THREAD"):
            out["threads"][int(part[1])] = (int(part[2]), " ".join(part[3:]))
        elif line.startswith("SCREEN"):
            out["screen"] = int(part[1]), float(part[2]), int(part[3])
        elif line.startswith("PACE"):
            out["pace"] = [int(n) for n in part[1:5]]
        elif line.startswith("SHORT"):
            out["short"] = int(part[1])
        elif line.startswith("COUNT"):
            out["counters"][part[1]] = float(part[2])
    if not out.get("frames"):
        raise RuntimeError("no frames in the answer")
    return out


def summary(r: dict, pid: int, nominal: float = NOMINAL) -> dict:
    """ms of the emulation thread and of the whole process per frame, frames/s, % of full speed."""
    n = r["frames"]
    fps = n / r["wall"]
    return {"main_ms": r["threads"][pid][0] / 1e6 / n,
            "all_ms": sum(t[0] for t in r["threads"].values()) / 1e6 / n,
            "fps": fps, "speed": 100.0 * fps / nominal}


class Bench(Check):
    systems = (SYSTEM,)

    def send(self, data: bytes, dest: str, mode: str = "644") -> None:
        subprocess.run(self.dev.ssh_argv(self.host, f"cat > {dest} && chmod {mode} {dest}"), input=data, check=True)

    def aside(self) -> None:
        self.sh(f"mkdir -p {ASIDE} && for d in saves states ; do [ ! -d /storage/$d/{SYSTEM} ] || "
                f"cp -a /storage/$d/{SYSTEM} {ASIDE}/$d ; done ; sync")

    def back(self) -> None:
        """The saves of the games as they were. A save state is never touched here: the bench makes none, so one
        that was not there before was made by the user while a game of the bench was open."""
        self.sh(f"[ ! -d {ASIDE}/saves ] || {{ rm -rf /storage/saves/{SYSTEM} && "
                f"cp -a {ASIDE}/saves /storage/saves/{SYSTEM} ; }} ; rm -rf {ASIDE} ; sync")

    def unplace(self, placed: str) -> None:
        """Takes away the state the bench placed, and puts back the user's of the same name."""
        mine = shlex.quote(f"{ASIDE}/states/{Path(placed).name}")
        self.sh(f"rm -f {shlex.quote(placed)} ; [ ! -f {mine} ] || cp -a {mine} {shlex.quote(placed)}")

    def state_path(self, position: int) -> str:
        """The state of slot 0 of a game (taken away by unplace())."""
        return f"/storage/states/{SYSTEM}/{Path(self.games(SYSTEM)[position - 1]).stem}.state"

    def umount(self) -> None:
        self.sh(f"while grep -q ' {CORE} ' /proc/mounts ; do umount {CORE} || break ; done")

    def nominal(self) -> float:
        """The refresh of the game (50 or 60), from the metrics of the last seconds."""
        _, nominal, _ = self.log.alone_speed(self.log.uptime() - 30)
        return nominal or NOMINAL

    def one(self, position: int, f1: int, f2: int, extra: str, timeout: int) -> tuple[dict, int, str, float]:
        self.driver.open(SYSTEM, position)
        if not self.until(self.running, 60):
            raise RuntimeError(f"game {position} did not open")
        # the frontend script has the same name: the emulator is the one that is not the shell
        pids: list[str] = []

        def started() -> bool:
            pids[:] = self.sh("for p in $(pidof retroarch) ; do case $(readlink /proc/$p/exe) in "
                              "*/retroarch) echo $p ;; esac ; done").split()
            return bool(pids)

        if not self.until(started, 30):
            raise RuntimeError(f"game {position}: no emulator process")
        pid = int(pids[0])
        text = self.sh(f"{WORK}/framecost {pid} {f1} {f2} {timeout} {extra} || true")
        nominal = self.nominal()
        if not self.close():
            raise RuntimeError(f"game {position} did not close")
        return parse(text), pid, text, nominal


def main(argv: list[str] | None = None) -> int:
    ap = argparse.ArgumentParser(description=__doc__.splitlines()[0])
    ap.add_argument("--console", choices=tuple(HOSTS), required=True)
    ap.add_argument("--tool", type=Path, required=True)
    ap.add_argument("--core", action="append", default=[], metavar="NAME=FILE|image")
    ap.add_argument("--runs", default="A,B,A")
    ap.add_argument("--games", default="1,3,4")
    ap.add_argument("--from-frame", type=int, default=1500)
    ap.add_argument("--to-frame", type=int, default=4500)
    ap.add_argument("--timeout", type=int, default=240)
    ap.add_argument("--state", type=Path, help="start from this save state (one game only)")
    ap.add_argument("--load-frame", type=int, default=300, help="load --state at this frame")
    ap.add_argument("--profile", type=Path, help="sample the program counter and keep the answers here")
    ap.add_argument("--event", help="sample on this raw event (0x17: L2 refill; -1: page faults) and not on the time")
    ap.add_argument("--counters", action="store_true")
    ap.add_argument("--waits", action="store_true", help="say in which calls the emulation thread sleeps, the pictures shown and the sound failures")
    ap.add_argument("--recover", action="store_true",
                    help="only put back what a run cut short left: the game open, the core, the saves")
    ap.add_argument("--log", help="print the lines of the frontend log with this expression")
    args = ap.parse_args(argv)
    cores = dict(c.split("=", 1) for c in args.core)
    runs = args.runs.split(",")
    if set(runs) - set(cores) and not args.recover:
        raise SystemExit("a run names a core that was not given")
    if args.state and ("," in args.games or args.load_frame + 30 > args.from_frame):
        raise SystemExit("--state takes one game, and --from-frame at least 30 frames after --load-frame")
    c = Bench(args.console, HOSTS[args.console], None)
    if args.recover:
        # only after a run of this script: its folder of saves is the witness
        if not c.sh(f"[ -e {ASIDE} ] && echo yes || true").strip():
            raise SystemExit(f"{args.console}: no run was cut short")
        if c.running():
            c.close()
        c.umount()
        placed = c.sh(f"cat {ASIDE}/placed 2>/dev/null || true").strip()
        if placed:
            c.unplace(placed)
        c.back()
        c.sh(f"rm -rf {WORK} ; lume-index ; sync")
        print(f"{args.console}: put back")
        return 0
    if c.running():
        raise SystemExit(f"{args.console}: a game is open: nothing was done")
    if c.sh(f"[ -e {ASIDE} ] && echo yes || true").strip():
        raise SystemExit(f"{args.console}: {ASIDE} was left by another run: put the saves back first")
    extra = (f"-l {args.load_frame} " if args.state else "") + ("-p 997 " if args.profile else "") + (f"-e {int(args.event, 0)} " if args.event else "") + ("-c " if args.counters else "") + ("-w" if args.waits else "")
    placed = None
    c.aside()
    try:
        c.umount()
        c.sh(f"rm -rf {WORK} ; mkdir -p {WORK} ; chmod 755 {WORK}")
        c.send(args.tool.read_bytes(), f"{WORK}/framecost", "755")
        for name, path in cores.items():
            if path != "image":
                c.send(Path(path).read_bytes(), f"{WORK}/{name}.so")
        if args.state:
            placed = c.state_path(int(args.games))
            c.send(placed.encode(), f"{ASIDE}/placed")
            c.send(args.state.read_bytes(), shlex.quote(placed))
        for position in map(int, args.games.split(",")):
            for i, name in enumerate(runs, 1):
                c.umount()
                if cores[name] != "image":
                    c.sh(f"mount --bind {WORK}/{name}.so {CORE}")
                c.log.mark_log()
                r, pid, text, nominal = c.one(position, args.from_frame, args.to_frame, extra, args.timeout)
                s = summary(r, pid, nominal)
                print(f"game {position} run {i} {name}: emulation thread {s['main_ms']:.3f} ms/frame, process "
                      f"{s['all_ms']:.3f}, {s['fps']:.1f} fps, speed {s['speed']:.1f}%", flush=True)
                if args.counters:
                    print("   " + ", ".join(f"{k} {v / r['frames'] / 1000:.1f}k" for k, v in r["counters"].items()))
                if args.waits:
                    if "screen" in r:
                        n, longest, over = r["screen"]
                        print(f"   screen: {n / r['wall']:.1f} changes/s, longest {longest:.0f} ms, {over} over 60 ms; "
                              f"sound failures {r.get('short', '?')}")
                    if "pace" in r:
                        total = sum(r["pace"]) or 1
                        print("   refreshes between pictures: " + ", ".join(
                            f"{name}: {100 * n / total:.1f}%" for name, n in zip(("1", "2", "3", "4+"), r["pace"])))
                    rows = [line.split(None, 3) for line in text.splitlines() if line.startswith("WAIT ")]
                    for _, ms, times, where in sorted(rows, key=lambda x: -float(x[1])):
                        print(f"   asleep {float(ms) / r['frames']:.2f} ms/frame, {int(times) / r['frames']:.2f} times: {where}")
                if args.log:
                    for line in c.log.log_since_mark(f"grep -E '{re.sub('[^A-Za-z0-9_ .|:-]', '', args.log)}'")[:40]:
                        print("   " + line)
                if args.profile:
                    args.profile.mkdir(parents=True, exist_ok=True)
                    (args.profile / f"{args.console}-{position}-{i}-{name}.txt").write_text(f"PID {pid}\n{text}")
                time.sleep(2)
    finally:
        if c.running():
            c.close()
        c.umount()
        if placed:
            c.unplace(placed)
        c.back()
        c.lists_back()
        c.sh(f"rm -rf {WORK} ; lume-index ; sync")
    return 0


if __name__ == "__main__":
    raise SystemExit(main())
