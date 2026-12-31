#!/usr/bin/env python3
"""Do the real-time threads of the kernel hold the CPU at the top clock in a game (emulator-code-tuning 7.17)?

    .venv/bin/python tests/device/rt_clock.py --console r36s --tools <folder of framecost> \\
        --systems gba snes psx:4 --values image,0,0,image

schedutil asks for the top clock while a real-time thread is ready to run, however little it does, and the
threads of the interrupts are real-time (Panfrost has one for each frame). The kernel has a value for how much
such a thread asks: kernel.sched_util_clamp_min_rt_default, 1024 (all) from the factory. `image` is the value
the system left.

Every round opens the game again and measures the same frames: mean clock, clock changes, CPU of the
emulator, speed, pictures by number of refreshes, longest time without a new picture and sound failures. Then
a trace of --trace seconds, apart so that it costs nothing to the measure: how often each real-time thread
wakes and how long it waits to run (the answer to an interrupt of the GPU).

With --battery the power that leaves the battery in the same frames is read too. The driver of the R36S has a
new reading each 8 s (rk817_charging_monitor), so ask for 90 s of frames: --frames 5400. The console must
be off the charger (the R36S does not charge from the cable of the PC) and above --least %.

The service (lume-power) sets the value of the system's profile as the game opens (rt_min), so a round writes its
own after that; `image` is what the menu has, not the profile's.

The value is of the running system: it goes back in the end, and a reboot undoes it too. Saves and states go
to a folder in RAM, and the retroarch.cfg files are kept, compared and put back. Games are positions in the
launcher's list: no name is printed.
"""
from __future__ import annotations

import argparse
import re
import sys
import time
from collections import defaultdict
from pathlib import Path

sys.path.insert(0, str(Path(__file__).resolve().parent))
import kept_saves  # noqa: E402
from clock_rate import SAMPLE, TIMES, between, mean_mhz  # noqa: E402
from driver_ab import REPO, RETROARCH, SNAP, WORK, DriverBench, snap, start_script  # noqa: E402
from lume_tool import dev  # noqa: E402
from msx_check import HOSTS  # noqa: E402
from n64_bench import parse  # noqa: E402
from picture_check import untouched  # noqa: E402

VALUE = "/proc/sys/kernel/sched_util_clamp_min_rt_default"
GOVERNOR = "/sys/devices/system/cpu/cpufreq/policy0/scaling_governor"
CONFIGS = "find /home/*/.config/retroarch /storage/system -maxdepth 3 -name 'retroarch*.cfg' -type f 2>/dev/null | sort"
IDLE_S = 5
TRIES = 4           # games of a system to open until one runs on schedutil
UPDATES = 4         # different readings of the battery a round needs, for its mean to say something
BUSY = 25.0         # % of one core in the launcher: more is something left of another test
SUPPLIES = "/sys/class/power_supply"
BATTERY = r"""
b= ; for d in @SUPPLIES@/* ; do [ "$(cat $d/type 2>/dev/null)" != Battery ] || { b=$d ; break ; } ; done
[ -n "$b" ] || { echo "error no battery" ; exit 0 ; }
v=$b/voltage_now ; [ -r $v ] || v=$b/voltage_avg ; i=$b/current_now ; [ -r $i ] || i=$b/current_avg
echo "state $(cat $b/status) $(cat $b/capacity)"
power() { echo "power $(cat $v) $(cat $i)" ; }
"""
# the reader ends with the command it goes along with, also when the cable goes
ALONG = "while sleep 1 ; do power ; done & p=$! ; trap 'kill $p 2>/dev/null' EXIT ; trap 'exit 130' INT TERM HUP PIPE\n@COMMAND@\n"
TRACE = r"""
T=/sys/kernel/tracing ; I=$T/instances/lume-rt ; mounted=
off() { [ ! -d "$I" ] || { echo 0 > "$I/tracing_on" ; echo 0 > "$I/events/enable" ; rmdir "$I" ; } ; [ -z "$mounted" ] || umount "$T" ; }
[ -d "$T/instances" ] || { mount -t tracefs nodev "$T" && mounted=1 ; }
mkdir "$I" || { echo "error no trace in this kernel, or another reading is on" ; exit 0 ; }
trap off EXIT
trap 'exit 130' INT TERM HUP PIPE
echo 0 > "$I/tracing_on"
echo mono > "$I/trace_clock"
echo 1024 > "$I/buffer_size_kb"
echo 'prio >= 0 && prio < 100' > "$I/events/sched/sched_waking/filter"
echo 'next_prio >= 0 && next_prio < 100' > "$I/events/sched/sched_switch/filter"
echo 1 > "$I/events/sched/sched_waking/enable"
echo 1 > "$I/events/sched/sched_switch/enable"
echo 1 > "$I/tracing_on" ; sleep @SECONDS@ ; echo 0 > "$I/tracing_on"
for c in "$I"/per_cpu/cpu* ; do sed -n -e 's/^overrun: /lost /p' -e 's/^dropped events: /lost /p' "$c/stats" ; done
grep -E 'sched_waking|sched_switch' "$I/trace"
"""
WAKING = re.compile(r" ([\d.]+): sched_waking: comm=(.*) pid=(\d+) prio=\d+ ")
SWITCH = re.compile(r" ([\d.]+): sched_switch: .*==> next_comm=(.*) next_pid=(\d+) next_prio=\d+")


def waits(text: str) -> tuple[dict[str, list[float]], int]:
    """({thread: sorted us from each wake to its start}, events lost)."""
    if m := re.search(r"^error (.*)", text, re.M):
        raise RuntimeError(m[1])
    woken: dict[str, float] = {}
    out: dict[str, list[float]] = defaultdict(list)
    for line in text.splitlines():
        if m := WAKING.search(line):
            woken.setdefault(m[3], float(m[1]))      # a second wake before it runs waits since the first
        elif (m := SWITCH.search(line)) and m[3] in woken:
            # irq/45-panfrost -> without the number, which changes with the kernel
            out[re.sub(r"^irq/\d+-", "irq/", m[2])].append((float(m[1]) - woken.pop(m[3])) * 1e6)
    return {k: sorted(v) for k, v in out.items()}, sum(int(n) for n in re.findall(r"^lost (\d+)", text, re.M))


def waits_text(found: dict[str, list[float]], seconds: float, top: int = 6) -> str:
    rows = sorted(found.items(), key=lambda kv: -len(kv[1]))[:top]
    return "; ".join(f"{name} {len(v) / seconds:.0f}/s, wait median {v[len(v) // 2]:.0f} us, 99% {v[int(len(v) * 0.99)]:.0f}, "
                     f"longest {v[-1]:.0f}" for name, v in rows) or "no real-time thread woke"


def battery(text: str) -> tuple[str, int, list[float]]:
    """(status, charge in %, mW of each reading; the sign of the current changes with the driver)."""
    m = re.search(r"^state (.+) (\d+)$", text, re.M)
    if not m:
        raise RuntimeError("the battery was not read")
    return m[1], int(m[2]), [abs(int(v) * int(i)) / 1e9 for v, i in re.findall(r"^power (\d+) (-?\d+)$", text, re.M)]


def fresh(mw: list[float]) -> list[float]:
    """The readings of the measured frames: the first value is from before them, up to its change."""
    n = next((i for i, x in enumerate(mw) if x != mw[0]), len(mw))
    return mw[n:]


def changed_keys(old: str, new: str) -> set[str]:
    """The keys of a retroarch.cfg that changed; not a number RetroArch rounded when it saved (59.021554 to 59.021553)."""
    def keys(text: str) -> dict[str, str]:
        return {k.strip(): v.strip().strip('"') for k, eq, v in (x.partition("=") for x in text.splitlines()) if eq}

    def same(x: str | None, y: str | None) -> bool:
        try:
            return x == y or abs(float(x) - float(y)) <= 1e-7 * max(abs(float(x)), abs(float(y)))
        except (TypeError, ValueError):
            return False

    a, b = keys(old), keys(new)
    return {k for k in a.keys() | b.keys() if not same(a.get(k), b.get(k))}


def off_the_charger(status: str, charge: int, least: int) -> None:
    if status != "Discharging" or charge < least:
        raise RuntimeError(f"the battery is {status} at {charge}%: it must be discharging, at {least}% or more")


def verdict(rows: list[dict]) -> list[str]:
    """Each value against the image's: the means of its rounds."""
    def mean(value: str, key: str) -> float:
        got = [r[key] for r in rows if r["value"] == value]
        return sum(got) / len(got)

    names = list(dict.fromkeys(r["value"] for r in rows))
    if "image" not in names:
        return []
    return [f"   {n} against image: clock {mean('image', 'mhz'):.0f} -> {mean(n, 'mhz'):.0f} MHz, speed {mean('image', 'fps'):.2f} -> {mean(n, 'fps'):.2f} fps, "
            f"longest picture {mean('image', 'longest'):.0f} -> {mean(n, 'longest'):.0f} ms, sound failures {mean('image', 'short'):.1f} -> {mean(n, 'short'):.1f}"
            + (f", battery {mean('image', 'mw'):.0f} -> {mean(n, 'mw'):.0f} mW" if all("mw" in r for r in rows) else "")
            for n in names if n != "image"]


def choices(asked: int, free: list[int]) -> list[int]:
    """The positions to try: the one asked for, or the first games with no save of the user."""
    return [asked] if asked else free[:TRIES] or [1]


class OtherGovernor(RuntimeError):
    """The game runs in performance mode, or on the controller of the GA36."""


class RtBench(DriverBench):
    first = ""
    least = 0            # % of charge the battery must have; 0: the battery is not read

    def write(self, value: str) -> None:
        wanted = self.first if value == "image" else str(int(value))
        self.sh(f"echo {wanted} > {VALUE}")
        if self.sh(f"cat {VALUE}").strip() != wanted:
            raise RuntimeError(f"the kernel did not take {wanted}")

    def idle(self) -> None:
        """Nothing of another test may be running: the whole console, in the launcher."""
        a = snap(self.sh(SNAP))["cores"]
        time.sleep(IDLE_S)
        b = snap(self.sh(SNAP))["cores"]
        busy = sum(100 * (y[0] - x[0]) / ((y[1] - x[1]) or 1) for x, y in zip(a, b))
        print(f"launcher: {busy:.1f}% of a core busy", flush=True)
        if busy > BUSY:
            raise SystemExit("something else is running: nothing was done")

    def keep_configs(self) -> None:
        self.sh(f"mkdir -p {WORK}/cfg ; n=0 ; for f in $({CONFIGS}) ; do n=$((n+1)) ; cp -p $f {WORK}/cfg/$n ; echo $f > {WORK}/cfg/$n.path ; done")

    def configs_back(self) -> None:
        """Puts back what the test changed; a number RetroArch only rounded stays as it is."""
        put, rounded = set(), False
        for path in self.sh(f"ls {WORK}/cfg/*.path 2>/dev/null || true").split():
            kept, live = path.removesuffix(".path"), self.sh(f"cat {path}").strip()
            old, new = self.sh(f"cat {kept}"), self.sh(f"cat {live} 2>/dev/null || true")
            if old == new or not old:        # an empty copy never goes over the user's file
                continue
            if keys := changed_keys(old, new):
                self.sh(f"cp -p {kept} {live}")
                put |= keys
            else:
                rounded = True
        # the names of the keys only: a value may tell a game
        print(f"retroarch.cfg: changed during the test and put back, keys: {' '.join(sorted(put))}" if put
              else f"retroarch.cfg: the same as before{', but for a rounded number' if rounded else ''}", flush=True)

    def power(self, command: str = "") -> str:
        """The battery, and its power each second while `command` runs."""
        return self.sh(BATTERY.replace("@SUPPLIES@", SUPPLIES) + (ALONG.replace("@COMMAND@", command) if command else ""))

    def round(self, system: str, position: int, value: str, f1: int, f2: int, seconds: int) -> dict:
        if self.least:
            off_the_charger(*battery(self.power())[:2], self.least)
        self.driver.open(system, position)
        if not self.until(self.running, 60):
            raise RuntimeError("the game did not open")
        pid = self.pid()
        self.sh(f"{WORK}/framecost {pid} {f1 - 60} {f1 - 59} 180 > /dev/null")
        governor = self.sh(f"cat {GOVERNOR}").strip()
        if governor != "schedutil":
            raise OtherGovernor(f"this game runs on {governor}: the value changes nothing in it")
        self.write(value)
        # a position moves when the card or the list changes: the core tells another game was opened, with no name
        core = self.sh(f"grep -o '[^/]*_libretro.so' /proc/{pid}/maps | head -n 1").strip()
        a, spent = self.sh(SAMPLE), self.sh(f"cat {TIMES}")
        measure = f"{WORK}/framecost {pid} {f1} {f2} 180 -w"
        text = self.power(measure) if self.least else self.sh(measure)
        wanted = self.first if value == "image" else value
        if (now := self.sh(f"cat {VALUE}").strip()) != wanted:
            raise RuntimeError(f"the value became {now} during the measure, not {wanted}")
        r = parse(text)
        changes, sugov = between(a, self.sh(SAMPLE))
        mhz = mean_mhz(spent, self.sh(f"cat {TIMES}"))
        seen = snap(self.sh(SNAP))
        found, lost = waits(self.sh(TRACE.replace("@SECONDS@", str(seconds))))
        total = sum(r.get("pace", [])) or 1
        row = {"value": value, "mhz": mhz, "fps": r["frames"] / r["wall"], "longest": r.get("screen", (0, 0.0))[1], "short": r.get("short", 0)}
        drawn = ""
        if self.least:
            status, charge, mw = battery(text)
            off_the_charger(*battery(self.power())[:2], self.least)      # the charger may have come in the middle
            mw = fresh(mw)
            updates = 1 + sum(x != y for x, y in zip(mw, mw[1:])) if mw else 0
            if updates < UPDATES:
                raise RuntimeError(f"only {updates} new readings of the battery in the measured frames: ask for more frames")
            row["mw"] = sum(mw) / len(mw)
            drawn = f", battery {row['mw']:.0f} mW ({min(mw):.0f} to {max(mw):.0f}, {updates} readings, {charge}%)"
        print(f"   {core or 'core not seen'}, rt asks {self.sh(f'cat {VALUE}').strip()}: mean {mhz:.0f} MHz, {changes:.0f} clock changes/s, sugov {sugov:.1f}%, "
              f"emulator {sum(t[0] for t in r['threads'].values()) / 1e7 / r['wall']:.1f}% of a core, {row['fps']:.2f} fps, pictures by refreshes "
              f"{'/'.join(f'{100 * n / total:.1f}' for n in r.get('pace', []))}%, longest {row['longest']:.0f} ms, "
              f"sound failures {r.get('short', 'not counted')}, {seen['temp']:.0f} C{drawn}\n"
              f"      {waits_text(found, seconds)}" + (f"; {lost} EVENTS LOST" if lost else ""), flush=True)
        if not self.close():
            raise RuntimeError("the game did not close")
        self.safe(seen)
        time.sleep(2)
        return row


def main(argv: list[str] | None = None) -> int:
    ap = argparse.ArgumentParser(description=__doc__, formatter_class=argparse.RawDescriptionHelpFormatter)
    ap.add_argument("--console", choices=tuple(HOSTS), required=True)
    ap.add_argument("--tools", type=Path, required=True)
    ap.add_argument("--systems", nargs="+", required=True, metavar="SYSTEM[:POSITION]")
    ap.add_argument("--values", default="image,0,0,image")
    ap.add_argument("--from-frame", type=int, default=900)
    ap.add_argument("--frames", type=int, default=1800)
    ap.add_argument("--trace", type=int, default=8)
    ap.add_argument("--cool", type=float, default=58.0)
    ap.add_argument("--battery", action="store_true", help="read the power of the battery too (off the charger)")
    ap.add_argument("--least", type=int, default=35, help="%% of charge below which --battery stops")
    args = ap.parse_args(argv)
    asked = [(x.split(":") + ["0"])[:2] for x in args.systems]
    DriverBench.systems = tuple(dict.fromkeys(s for s, _ in asked))
    c = RtBench(args.console, HOSTS[args.console], None)
    if c.running():
        raise SystemExit(f"{args.console}: a game is open: nothing was done")
    if c.sh(f"[ -e {WORK} ] && echo yes || true").strip():
        raise SystemExit(f"{args.console}: another run left files: use driver_ab.py --recover first")
    c.first = c.sh(f"cat {VALUE} 2>/dev/null || true").strip()
    if not c.first:
        raise SystemExit("this kernel has no such value (CONFIG_UCLAMP_TASK)")
    if args.battery:
        c.least = args.least
        off_the_charger(*battery(c.power())[:2], c.least)
    if c.first in tuple("123456789"):
        raise SystemExit(f"the value is {c.first}, left by the first version of rt_min: restart the console")
    c.idle()
    try:
        c.sh(f"mkdir -p {WORK}/saves {WORK}/states {WORK}/bin-image ; chmod 777 {WORK} {WORK}/saves {WORK}/states")
        c.keep_configs()
        c.send((args.tools / "framecost").read_bytes(), f"{WORK}/framecost", "755")
        c.sh(f"cp {RETROARCH} {WORK}/bin-image/retroarch")
        keys = {"savefile_directory": f"{WORK}/saves", "savestate_directory": f"{WORK}/states"}
        c.send(start_script("image", keys, False).encode(), f"{WORK}/start", "755")
        c.mount(f"{WORK}/start", RETROARCH)
        for system, place in asked:
            games = c.games(system)
            if not games:
                print(f"SKIP {system}: no game", flush=True)
                continue
            rows = []
            for position in choices(int(place), untouched(games, c.before[system])):
                try:
                    for i, value in enumerate(args.values.split(","), 1):
                        print(f"{system} #{position} round {i}", flush=True)
                        c.cool(args.cool, 180)
                        first = args.from_frame
                        rows.append(c.round(system, position, value, first, first + args.frames, args.trace))
                    break
                except OtherGovernor as e:
                    print(f"   SKIP: {e}", flush=True)
                    if not c.close():
                        raise RuntimeError("the game did not close") from e
            print("\n".join(verdict(rows)), flush=True)
    finally:
        c.write("image")
        if c.running():
            c.close()
        c.umount()
        c.configs_back()
        c.clean()
        kept_saves.fetch_ram(lambda x: dev.ssh_argv(c.host, x), WORK, args.console, REPO / "cache/kept-saves")
        c.sh(f"rm -rf {WORK}")
        gone = [f for s in c.systems for f in c.before[s] - c.written(s)]
        print(f"THE CARD LOST {len(gone)} SAVE FILES" if gone else "every save of the start is on the card", flush=True)
        print(f"the value is {c.sh(f'cat {VALUE}').strip()}, as the system left it", flush=True)
    return 0


if __name__ == "__main__":
    raise SystemExit(main())
