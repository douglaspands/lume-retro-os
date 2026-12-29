#!/usr/bin/env python3
"""Times builds of a libretro core on a console, without RetroArch: the same game, state and input
in every build, at a fixed CPU clock (emulator-code-tuning D6).

    .venv/bin/python tests/device/core_bench.py --console ga36 --clock 1200000 \\
        --build A=old.so --build B=new.so --order A,B,A \\
        --tool framelog-armv7 --superfx 1 [--state X.state --first N] [--script play.txt] \\
        [--frames 1800] [--profile DIR] [--system snes]

With --compare it proves instead that the builds are the same emulator: every build starts from one
state (--state, or one the first build makes) with the same buttons (--script or --seed), and the
picture, the sound and the save state of every frame must be the ones of the first build. Only the
result leaves the console.

The tool is tools/core-ab-harness/framelog.c built for the console. Everything goes to a folder in
RAM and is removed at the end. The game is one of the card (--position N of the folder of --system
in name order, or --superfx N, the N-th SNES one whose header names the Super FX chip); it is
unpacked in RAM, and no name of it is printed. The clock limits are put back at the end, also after an error.
A game left open in RetroArch stops the run: the measurement needs the console idle.

A run stopped with a signal cleans up too. After one killed outright, put the limits it printed
back with `--restore MIN,MAX,GOVERNOR`.
"""
from __future__ import annotations

import argparse
import re
import shlex
import signal
import sys
from pathlib import Path

from lume_tool import dev, push

RAM = "/run/lume/core-bench"
POLICY = "/sys/devices/system/cpu/cpufreq/policy0"
GAMES = "/storage/roms"
# system: the files of a zip that are the game, and the extension the core gets it with
SYSTEMS = {"snes": ("*.[sS]*", "sfc"), "atari2600": ("*.[aAbB]*", "a26"),
           "sega32x": ("*.[3bB]*", "32x"), "megadrive": ("*.[mMgGbB]*", "md"),
           "mastersystem": ("*.[sS]*", "sms")}
# A core of these knows the game by the name of its zip, and looks for the parent set next to it: the
# file is read where it is, and its path stays in a file on the console. A BIOS set is not a game.
ARCADE = ("arcade", "cps1", "cps2", "cps3", "neogeo")
ARCADE_BIOS = "neogeo.*|pgm.*|qsound*|decocass.*|isgsm.*|midssio.*|nmk004.*|skns.*|cchip.*"
BIOS = "/storage/bios"
# such a core also writes in its system folder: it gets one in RAM, with links to the sets of the card
ARCADE_DIRS = f" -S {RAM}/bios -D {RAM}/saves"
RESULT = re.compile(r"^FRAMELOG .*$", re.M)


def game_file(system: str) -> str:
    """The game as a word of the shell of the console."""
    if system in ARCADE:
        return f'"$(cat {RAM}/path)"'
    return f"{RAM}/game.{SYSTEMS[system][1]}"


def find_command(position: int, superfx: int, system: str = "snes") -> str:
    """Unpacks the wanted game to game_file(); prints only how many were seen. The Super FX chip
    is ROM type 13, 14, 15 or 1a (hex) with map mode 20, at 7fd5 of the header (LoROM)."""
    if superfx and system != "snes":
        raise ValueError("--superfx is for the snes")
    if system in ARCADE:
        return (f"mkdir -p {RAM}/bios {RAM}/saves; for f in {BIOS}/*.zip; do [ ! -f \"$f\" ] || "
                f"ln -sf \"$f\" {RAM}/bios/; done; "
                f"n=0; for f in {GAMES}/{system}/*; do case \"${{f##*/}}\" in {ARCADE_BIOS}) continue ;; "
                f"*.zip|*.7z) ;; *) continue ;; esac; n=$((n + 1)); [ $n = {position} ] && break; done; "
                f"[ $n = {position} ] && printf %s \"$f\" > {RAM}/path && echo found $n || {{ echo only $n; exit 1; }}")
    game, member = game_file(system), SYSTEMS[system][0]
    want = superfx or position
    test = "case $t in 2013|2014|2015|201a) ;; *) continue ;; esac; " if superfx else ""
    return (f"n=0; for f in {GAMES}/{system}/*; do case \"${{f##*/}}\" in "
            f"*.zip) unzip -p \"$f\" '{member}' > {game} 2>/dev/null || continue ;; "
            f"{member}) cat \"$f\" > {game} 2>/dev/null || continue ;; *) continue ;; esac; "
            f"s=$(stat -c %s {game}); o=$((s % 1024 + 32725)); "
            f"t=$(dd if={game} bs=1 skip=$o count=2 2>/dev/null | od -An -tx1 | tr -d ' \\n'); "
            f"{test}n=$((n + 1)); [ $n = {want} ] && break; done; "
            f"[ $n = {want} ] && echo found $n || {{ echo only $n; exit 1; }}")


def compare_command(first: str, other: str) -> str:
    """Says whether two logs of framelog are the same, or the first frame that is not; and in how
    many pictures and sounds there were, so a still or silent game does not pass for a proof."""
    a, b = f"{RAM}/{first}.log", f"{RAM}/{other}.log"
    return (f"n=$(wc -l < {a}); if [ $n -gt 0 ] && cmp -s {a} {b}; then echo same; else echo DIFFERENT "
            f"from line $(LC_ALL=C cmp {a} {b} 2>&1 | sed 's/.*line //'); fi; "
            f"echo $n frames, $(cut -d' ' -f2 {a} | sort -u | wc -l) pictures, "
            f"$(cut -d' ' -f3 {a} | sort -u | wc -l) sounds")


class Bench:
    def __init__(self, console: str):
        self.host = push.cable_host(console)
        dev.which_console(self.host, console)
        self.send = dev._ssh_send(self.host)

    def sh(self, cmd: str) -> str:
        return dev.run_capture(self.host, cmd)

    def put(self, path: Path, name: str) -> None:
        rc, out = self.send(f"cat > {RAM}/{name} && chmod 755 {RAM}/{name}", path.read_bytes())
        if rc:
            raise dev.DevError(f"could not send {name}: {out.strip()}")

    def limits(self) -> list[str]:
        return self.sh(f"cat {POLICY}/scaling_min_freq {POLICY}/scaling_max_freq "
                       f"{POLICY}/scaling_governor").split()

    def put_back(self, old: list[str]) -> int:
        self.sh(f"echo {int(old[1])} > {POLICY}/scaling_max_freq; echo {int(old[0])} > {POLICY}/scaling_min_freq; "
                f"echo {shlex.quote(old[2])} > {POLICY}/scaling_governor; pkill -f '^{RAM}/framelog '; rm -rf {RAM}")
        left = self.limits()
        print("clock limits put back" if left == old else f"CLOCK LIMITS NOT BACK: {left} was {old}")
        return int(left != old)


def compare(b: Bench, args: argparse.Namespace, names: list[str], opts: str) -> int:
    game, wrong = game_file(args.system), 0
    if not args.state:
        # some cores start with random memory: one start for all
        bios = ARCADE_DIRS if args.system in ARCADE else ""
        b.sh(f"{RAM}/framelog {RAM}/{names[0]}.so {game} 1 -T{bios} -w {RAM}/in.state >/dev/null 2>&1")
        opts += f" -l {RAM}/in.state"
    opts = opts.replace(" -T", "")
    for name in names:
        out = b.sh(f"{RAM}/framelog {RAM}/{name}.so {game} {args.frames}{opts} -k 1 -h {RAM}/{name}.log 2>&1")
        if not RESULT.search(out):
            print(f"{name}: {out.strip()}")
            return 1
    for name in names[1:]:
        out = b.sh(compare_command(names[0], name)).split("\n")
        print(f"{name} against {names[0]}:", ", ".join(line for line in out if line), flush=True)
        wrong |= out[0] != "same"
    return wrong


def main() -> int:
    ap = argparse.ArgumentParser(description=__doc__.split("\n\n")[0])
    ap.add_argument("--console", required=True, choices=("ga36", "r36s"))
    ap.add_argument("--build", action="append", default=[], help="NAME=core.so")
    ap.add_argument("--order", default="", help="names in the order of the runs (default A,B,A)")
    ap.add_argument("--tool", type=Path)
    ap.add_argument("--clock", type=int, help="fixed CPU clock in kHz (default: as it is)")
    ap.add_argument("--system", choices=sorted([*SYSTEMS, *ARCADE]), default="snes")
    ap.add_argument("--position", type=int, default=1)
    ap.add_argument("--superfx", type=int, default=0)
    ap.add_argument("--state", type=Path)
    ap.add_argument("--first", type=int, default=0, help="frame number of the state")
    ap.add_argument("--script", type=Path)
    ap.add_argument("--frames", type=int, default=1800)
    ap.add_argument("--profile", type=Path, help="folder for the profile of each run")
    ap.add_argument("--hash", action="store_true", help="hash the frames too (the time is higher)")
    ap.add_argument("--compare", action="store_true",
                    help="no times: picture, sound and state of every frame against the first build")
    ap.add_argument("--seed", type=int, default=0, help="random buttons, the same in every run")
    ap.add_argument("--restore", help="only put these clock limits back: MIN,MAX,GOVERNOR (kHz)")
    args = ap.parse_args()
    if args.restore:
        b = Bench(args.console)
        print("clock limits found:", *b.limits())
        return b.put_back(args.restore.split(","))
    if not args.build or not args.tool:
        ap.error("--build and --tool are needed")
    if args.superfx and args.system != "snes":
        ap.error("--superfx is for the snes")
    signal.signal(signal.SIGTERM, lambda *_: sys.exit("stopped"))
    builds = dict(b.split("=", 1) for b in args.build)
    names = list(builds)
    order = args.order.split(",") if args.order else [*names, names[0]]
    b = Bench(args.console)
    if b.sh("pidof retroarch PPSSPPSDL >/dev/null && echo busy || true").strip():
        raise SystemExit("error: a game is open on the console")
    old = b.limits()
    print("clock limits found:", *old)
    # a run whose connection dropped goes on alone and would share the CPU with this one
    b.sh(f"pkill -f '^{RAM}/framelog '; rm -rf {RAM}; mkdir -p {RAM}")
    try:
        b.put(args.tool, "framelog")
        for name, path in builds.items():
            b.put(Path(path), f"{name}.so")
        opts = "" if args.hash else " -T"
        if args.system in ARCADE:
            opts += ARCADE_DIRS
        if args.state:
            b.put(args.state, "in.state")
            opts += f" -l {RAM}/in.state -l0 {args.first}"
        if args.script:
            b.put(args.script, "play.txt")
            opts += f" -I {RAM}/play.txt"
        if args.seed:
            opts += f" -R {args.seed}"
        print(b.sh(find_command(args.position, args.superfx, args.system)).strip())
        if args.clock:
            b.sh(f"echo {args.clock} > {POLICY}/scaling_max_freq; echo {args.clock} > {POLICY}/scaling_min_freq; "
                 f"echo {args.clock} > {POLICY}/scaling_max_freq")
        if args.compare:
            return compare(b, args, names, opts)
        for i, name in enumerate(order):
            prof = f" -p {RAM}/prof.txt" if args.profile else ""
            out = b.sh(f"{RAM}/framelog {RAM}/{name}.so {game_file(args.system)} {args.frames}{opts}{prof} 2>&1; "
                       f"echo clock $(cat {POLICY}/scaling_cur_freq) temp "
                       f"$(cat /sys/class/thermal/thermal_zone0/temp)")
            m = RESULT.search(out)
            print(f"{name}: {m.group(0) if m else out.strip()} [{out.strip().splitlines()[-1]}]", flush=True)
            if args.profile:
                args.profile.mkdir(parents=True, exist_ok=True)
                (args.profile / f"{args.console}-{i}-{name}.txt").write_text(b.sh(f"cat {RAM}/prof.txt"))
    finally:
        rc = b.put_back(old)
    return rc


if __name__ == "__main__":
    try:
        sys.exit(main())
    except (dev.DevError, push.PushError) as e:
        print(f"error: {e}", file=sys.stderr)
        sys.exit(1)
