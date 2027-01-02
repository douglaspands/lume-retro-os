#!/usr/bin/env python3
"""The same frames of a game with two builds of the GL driver, on one console (gpu-driver-tuning 6.4).

A game is opened from the launcher and left alone, so from the boot it shows the same frames every
time. Between two frame numbers of RetroArch it reads the CPU time of each thread (framecost), the
time each thread is stopped inside a DRM call (drmwait) and the GPU memory of the process.

    .venv/bin/python tests/device/driver_ab.py --console ga36 --tools cache/tmp/gpu-driver/bin \\
        --lib A=image --lib B=cache/tmp/gpu-driver/b.so --runs A,B,B,A --systems snes n64

--blocks turns on the driver's own report of its blocks (LIMA_DEBUG=bocache) and counts the new,
reused and busy ones, and what is in use and kept at the end, by size. The report costs time: those
runs give no speed.

--set NAME:KEY=VALUE changes a RetroArch setting for the runs of NAME, in a copy of the
configuration in RAM: the user's file is not written. --bin NAME=FILE runs another RetroArch.
--opt NAME:FOLDER:KEY=VALUE does the same with an option of the core whose options are in FOLDER (one core per NAME).

--menu opens RetroArch's menu three times after the measured frames, and closes it twice: how long the
screen stands still (menuflip), the memory with the menu open and closed, and a picture of each in
--shots (they may show the game: they stay under cache/).

--fn-menu, with --shots: a tap on Fn after the picture, one picture with the Lume menu open and one after it
closes, once for each name and system. The log says if the menu showed.

--env NAME:KEY=VALUE sets a variable for the emulator, --core NAME=FILE mounts another core, and
--delay N asks for the menu 2 x N times after the measured frames: ms until the picture changes, to
see whether a driver keeps one more picture in line (screendelay).

--watch does not look at the DRM calls (that slows the emulator); it shows the mean clock, the use of each core, the temperature and the battery of the measured
frames, stops the bench above --hottest degrees or under --battery percent, and in the end compares each
name with the first one against --limits (tools/gpu-driver-ab/fakeload.c: what a second thread costs).

--state makes every run start from the same save state. The first run saves one at --from-frame, or takes
a copy of FILE (SYSTEM:POSITION=FILE, on the PC); every run loads it --settle frames before the measured
ones, which then count from the load. All in RAM: the states of the card are not read or written.

The sound periods that came short and the pictures the video thread of RetroArch refused (its own count, of the whole
run) are printed for every run.

The driver under test is mounted over the image's (in RAM: gone at the end and at any reboot). The
games under test read and write their saves and states in an empty folder in /run: the user's files
are not touched, moved or loaded. Every run starts at --cool degrees or less.
Games are positions in the launcher's list: no name is printed. --recover puts back what a run cut
short left.
"""
from __future__ import annotations

import argparse
import re
import shlex
import subprocess
import sys
import time
from collections import Counter
from pathlib import Path

REPO = Path(__file__).resolve().parents[2]
sys.path[:0] = [str(REPO / "src"), str(REPO / "tests/device")]
import kept_saves  # noqa: E402
from gpu_memory import READ, parse as parse_memory  # noqa: E402
from lume_tool import dev  # noqa: E402
from msx_check import HOSTS  # noqa: E402
from n64_bench import parse, summary  # noqa: E402
from picture_check import PictureCheck, untouched, without_names  # noqa: E402
from quiet import Around  # noqa: E402

WORK = "/run/lume-driver-ab"
RETROARCH = "/usr/bin/retroarch"
INTERVAL_US = 3000
PICTURE_AFTER = 240      # frames: reading the memory after the measure takes more than a second
# the lima calls that can stop a thread; the rest is shown by number
CALLS = {"41": "create", "42": "info", "43": "submit", "44": "wait"}
BLOCK = re.compile(r"^(lima_bo_\w+): (?:put BO: |got BO: |found BO )?(0x[0-9a-f]+)(?: \(size=(\d+)\))?")


def start_script(name: str, keys: dict[str, str], report: bool, preload: str = "",
                 env: dict[str, str] | None = None) -> str:
    """What runs in the place of the emulator: a copy of the configuration with `keys`."""
    names = "|".join(keys)
    lines = "".join(f'{k} = "{v}"\\n' for k, v in keys.items())
    return ("#!/bin/sh\nsrc=\nprev=\n"
            'for a in "$@" ; do [ "$prev" = --config ] && src=$a ; prev=$a ; done\n'
            f"grep -vE '^({names})[ \t]*=' \"$src\" > {WORK}/config.cfg\n"
            f"printf '{lines}' >> {WORK}/config.cfg\n"
            + ("export LIMA_DEBUG=bocache\n" if report else "")
            + (f"export LD_PRELOAD={preload}\n" if preload else "")
            + "".join(f"export {k}={shlex.quote(v)}\n" for k, v in (env or {}).items())
            + f'exec {WORK}/bin-{name}/retroarch "$@" --config {WORK}/config.cfg' + (f" 2> {WORK}/report\n" if report else "\n"))


USER_OPTIONS = "/home/game/.config/retroarch/config"


def with_options(text: str, options: dict[str, str]) -> str:
    """The options file of a core with these values, each key once."""
    lines = [x for x in text.splitlines() if x.split("=", 1)[0].strip() not in options]
    return "\n".join([*lines, *(f'{k} = "{v}"' for k, v in options.items())]) + "\n"


def options_keys(path: str) -> dict[str, str]:
    """RetroArch reads and writes this file, and no options of the core, the folder or the game."""
    return {"global_core_options": "true", "game_specific_options": "false", "core_options_path": path}


SCHED = "/sys/kernel/debug/sched"
MENU_SHOWN = "lume-menu: shown in"
MENU_LOG_S = 20          # the line reaches the card some seconds later


DRIVER_LINES = "grep -oE '\\[(GL|GLCore|Vulkan)\\]' | sort -u"
STATE_GAP = 400          # frames between saving and loading: the save has to be on its file


def state_script() -> str:
    """Runs on the console: puts the common state in the place of the one this run saves. The first makes it."""
    return (f"printf SAVE_STATE | nc -u -w1 127.0.0.1 55355 ; sleep 3 ; "
            f"f=$(find {WORK}/states -type f -name '*.state' | head -n 1) ; [ -s \"$f\" ] || {{ echo NO STATE ; exit 0 ; }} ; "
            f"if [ -s {WORK}/common.state ] ; then cat {WORK}/common.state > \"$f\" ; "
            f"else cp \"$f\" {WORK}/common.state ; fi ; cmp -s {WORK}/common.state \"$f\" && echo STATE READY")


def refused(lines: list[str]) -> tuple[int, int] | None:
    """(taken, refused) pictures, from what RetroArch says of its video thread at the end."""
    m = re.search(r"Frames pushed: (\d+), Frames dropped: (\d+)", "\n".join(lines))
    return (int(m[1]), int(m[2])) if m else None


def video_driver(lines: list[str]) -> str:
    """The video driver that ran, from the tags of its lines in the log: a core may ask for another one."""
    return ", ".join(sorted({m[1] for x in lines if (m := re.search(r"\[(GL|GLCore|Vulkan)\]", x))})) or "not in the log"


def waits(text: str) -> dict[tuple[str, str], float]:
    """(thread, call) -> percent of the time the thread was stopped in that call."""
    m = re.search(r"^SAMPLES (\d+)", text, re.M)
    if not m or not int(m[1]):
        raise RuntimeError("no samples in the answer")
    out: dict[tuple[str, str], float] = {}
    for tid, nr, n, name in re.findall(r"^WAIT (\d+) (\w+) (\d+) (.*)$", text, re.M):
        key = (f"{name}:{tid}", CALLS.get(nr, f"0x{nr}"))
        out[key] = out.get(key, 0.0) + 100.0 * int(n) / int(m[1])
    return out


def blocks(lines: list[str], start: int) -> dict:
    """The report of the driver: what happened from line `start` on, and the blocks at the end."""
    size: dict[str, int] = {}
    kept: set[str] = set()
    count: Counter[str] = Counter()
    most = 0
    for i, line in enumerate(lines):
        if line.startswith("Total size: ") and i >= start:
            most = max(most, int(line.split()[2]))
        m = BLOCK.match(line)
        if not m:
            continue
        what, block = m[1], m[2]
        if "put BO:" in line:
            kept.add(block)
            what = "kept"
        elif "got BO:" in line:
            kept.discard(block)
            what = "reused"
        elif "busy" in line:
            what = "busy"
        elif what == "lima_bo_free":
            size.pop(block, None)
            kept.discard(block)
            what = "freed"
        elif what == "lima_bo_create":
            size[block] = int(m[3])
            what = "new"
        if i >= start:
            count[what] += 1
    return {"count": count, "most_kept": most,
            "in_use": Counter(s for b, s in size.items() if b not in kept),
            "kept": Counter(s for b, s in size.items() if b in kept)}


def dirty_by_kind(smaps: str) -> dict[str, float]:
    """MB of private dirty memory: heap, anonymous, stacks, GPU buffers and files."""
    out: Counter[str] = Counter()
    kind = ""
    for line in smaps.splitlines():
        m = re.match(r"^[0-9a-f]+-[0-9a-f]+ \S+ \S+ \S+ \S+ *(.*)$", line)
        if m:
            path = m[1]
            kind = ("heap" if path == "[heap]" else "stack" if path.startswith("[stack") else "anonymous" if not path
                    or path.startswith("[anon") else "gpu" if path.startswith(("/dev/dri", "/dmabuf", "/drm")) else "files")
        elif line.startswith("Private_Dirty:"):
            out[kind] += int(line.split()[1])
    return {k: v / 1024 for k, v in out.items()}


CPUFREQ = "/sys/devices/system/cpu/cpufreq/policy0/stats/time_in_state"
SNAP = (f"cat {CPUFREQ} ; grep '^cpu[0-9]' /proc/stat ; echo TEMP $(cat /sys/class/thermal/thermal_zone0/temp) ; "
        "echo BATTERY $(cat /sys/class/power_supply/*/capacity 2>/dev/null | head -n 1) ; "
        "echo CHARGER $(cat /sys/class/power_supply/*/online 2>/dev/null)")
# what the kernel counts of the GPU for a process; panfrost only counts while this is 1
GPU_TIME = "grep -hE '^drm-(client-id|engine-[a-z-]*|cycles-[a-z-]*):' /proc/{pid}/fdinfo/* 2>/dev/null"
GPU_COUNT = "/sys/bus/platform/drivers/panfrost/*.gpu/profiling"


def snap(text: str) -> dict:
    """One answer of SNAP: ticks per clock (kHz), busy and total ticks per core, C, percent."""
    out: dict = {"clock": {}, "cores": [], "temp": 0.0, "battery": None, "charger": [], "gpu": {}}
    client = ""
    for line in text.splitlines():
        part = line.split()
        if line.startswith("drm-client-id"):
            client = part[1]      # two files of one client say the same
            continue
        if line.startswith("drm-"):
            out["gpu"][client, part[0][4:-1]] = int(part[1])
            continue
        if line.startswith("CHARGER"):
            out["charger"] = part[1:]
            continue
        if line.startswith("cpu"):
            n = [int(x) for x in part[1:9]]
            out["cores"].append((sum(n) - n[3] - n[4], sum(n)))
        elif line.startswith("TEMP"):
            out["temp"] = int(part[1]) / 1000
        elif line.startswith("BATTERY"):
            out["battery"] = int(part[1]) if len(part) > 1 else None
        elif part:
            out["clock"][int(part[0])] = int(part[1])
    return out


def between(a: dict, b: dict) -> dict:
    spent = {k: v - a["clock"].get(k, 0) for k, v in b["clock"].items()}
    gpu: Counter[str] = Counter()
    for (client, what), v in b["gpu"].items():
        gpu[what] += v - a["gpu"].get((client, what), 0)
    return {"gpu": dict(gpu), "charger": b["charger"],
            "mhz": sum(k * v for k, v in spent.items()) / (sum(spent.values()) or 1) / 1000,
            "cores": [100.0 * (y[0] - x[0]) / ((y[1] - x[1]) or 1) for x, y in zip(a["cores"], b["cores"])],
            "from": a["temp"], "temp": b["temp"], "battery": b["battery"]}


def gpu_text(gpu: dict[str, int], frames: float) -> str:
    """Time of each part of the GPU for a frame, and its clock while busy when the kernel counts the cycles."""
    out = []
    for what, ns in sorted(gpu.items()):
        if what.startswith("engine-") and ns:
            cycles = gpu.get("cycles-" + what[7:], 0)
            out.append(f"{what[7:]} {ns / 1e6 / frames:.2f} ms/frame" + (f" at {cycles * 1000 / ns:.0f} MHz" if cycles else ""))
    return ", ".join(out) or "not counted"


def judge(rows: list[dict], slower: float, clock: float) -> list[str]:
    """Each name against the first one: the emulation thread, the speed and the mean clock."""
    def mean(name: str, key: str) -> float:
        v = [r[key] for r in rows if r["name"] == name]
        return sum(v) / len(v)

    names = list(dict.fromkeys(r["name"] for r in rows))
    out = []
    for name in names[1:]:
        ms, speed, mhz = (100.0 * (mean(name, k) / mean(names[0], k) - 1) for k in ("main_ms", "speed", "mhz"))
        bad = [w for w, over in ((f"thread over +{slower:g}%", ms > slower), (f"speed under -{slower:g}%", speed < -slower),
                                 (f"clock under -{clock:g}%", mhz < -clock)) if over]
        out.append(f"{name} against {names[0]}: thread {ms:+.1f}%, speed {speed:+.1f}%, clock {mhz:+.1f}%: "
                   + (f"REFUSED ({', '.join(bad)})" if bad else "within the limits"))
    return out


def sizes(c: Counter[int], top: int = 12) -> str:
    """The sizes that take the most memory: count x KiB."""
    order = sorted(c.items(), key=lambda kv: -kv[0] * kv[1])
    return ", ".join(f"{n} x {s // 1024}" for s, n in order[:top]) or "none"


class DriverBench(PictureCheck):
    saves_in_ram = True
    lib = ""
    core = ""
    watch = False
    state, settle = False, 900
    hottest, lowest, powered = 80.0, 5, False
    fn_menu = False

    def send(self, data: bytes, dest: str, mode: str = "644") -> None:
        subprocess.run(self.dev.ssh_argv(self.host, f"cat > {dest} && chmod {mode} {dest}"), input=data, check=True)

    def umount(self) -> None:
        # -l: a program that still maps the library makes a plain umount fail
        for path in filter(None, (self.lib, RETROARCH, self.core)):
            self.sh(f"while grep -q ' {path} ' /proc/mounts ; do umount -l {path} || break ; done")
            if self.sh(f"grep -q ' {path} ' /proc/mounts && echo left || true").strip():
                raise RuntimeError(f"{path}: still mounted")

    def cool(self, target: float, limit: float = 720) -> None:
        def temp() -> float:
            return int(self.sh("cat /sys/class/thermal/thermal_zone0/temp")) / 1000

        self.until(lambda: temp() <= target, limit)
        print(f"   starts at {temp():.0f} C", flush=True)

    def safe(self, seen: dict) -> None:
        if seen["temp"] > self.hottest or (seen["battery"] is not None and seen["battery"] < self.lowest):
            raise RuntimeError(f"stopped: {seen['temp']:.0f} C, battery {seen['battery']}%")
        if self.powered and "1" not in seen["charger"]:
            raise RuntimeError("stopped: the charger is off")

    def irqs(self) -> dict[str, tuple[str, str]]:
        """number -> (line of /proc/interrupts, CPUs) of the interrupts that can move."""
        text = self.sh("while read n rest ; do case $n in [0-9]*:) n=${n%:} ; "
                       "echo \"$n|$(cat /proc/irq/$n/smp_affinity_list)|$rest\" ;; esac ; done < /proc/interrupts")
        return {n: (line, cpus) for n, cpus, line in (x.split("|", 2) for x in text.splitlines() if x.count("|") >= 2)}

    def route(self, before: dict[str, tuple[str, str]], rules: list[str]) -> None:
        """Each interrupt back to its first CPUs, but the ones a rule names."""
        moved = []
        for n, (line, cpus) in before.items():
            for rule in rules:
                text, _, wanted = rule.rpartition("@")
                if text in line:
                    cpus = wanted
                    moved.append(n)
            self.sh(f"echo {cpus} > /proc/irq/{n}/smp_affinity_list 2>/dev/null || true")
        if rules:
            print(f"   interrupts moved: {', '.join(moved) or 'none'}", flush=True)

    def sched(self, values: dict[str, str]) -> None:
        for key, value in values.items():
            self.sh(f"echo {int(value)} > {SCHED}/{key}")
            if self.sh(f"cat {SCHED}/{key}").strip() != str(int(value)):
                raise RuntimeError(f"{key} did not take {value}")

    def own_file(self, path: str) -> None:
        """A mount over a link covers the file the link points to, and the end looks for it by the name of the link: a
        bench that left the PSP emulator as a link (2026-12-31) got it covered after the end."""
        real = self.sh(f"readlink -f {path}").strip()
        if real != path:
            raise RuntimeError(f"{path} is a link to {real or 'nothing'}: another test changed it")

    def mount(self, source: str, path: str) -> None:
        self.own_file(path)
        self.sh(f"mount --bind {source} {path}")
        if self.sh(f"cmp {source} {path} && echo same || true").strip() != "same":
            raise RuntimeError(f"{path}: the mount did not take")

    def pid(self) -> int:
        """The emulator: the frontend script has the same name, but its program is the shell."""
        found: list[str] = []

        def started() -> bool:
            found[:] = self.sh("for p in $(pidof retroarch) ; do case $(readlink /proc/$p/exe) in "
                               "*/retroarch*) echo $p ;; esac ; done").split()
            return bool(found)

        if not self.until(started, 30):
            said = self.sh(f"grep -vE '^lima_bo_|^Bucket|^Total|^=|^BO cache' {WORK}/report 2>/dev/null | "
                           "tail -n 5 || true").splitlines()
            raise RuntimeError("no emulator process: " + (" | ".join(without_names(said)) or "it said nothing"))
        return int(found[0])

    def one(self, system: str, position: int, f1: int, f2: int, timeout: int, report: bool,
            menu: str = "", profile: Path | None = None, pin: str = "", delay: int = 0, shot: str = "",
            name: str = "") -> None:
        self.log.mark_log()
        self.driver.open(system, position)
        if not self.until(self.running, 60):
            raise RuntimeError("the game did not open")
        pid = self.pid()
        if pin:
            self.sh(f"{WORK}/pin {pid} {pin}")
        load = ""
        if self.state:
            self.sh(f"{WORK}/framecost {pid} {f1} {f1 + 1} {timeout} >/dev/null")
            if "STATE READY" not in self.sh(state_script()):
                raise RuntimeError("the state was not saved")
            at = f1 + STATE_GAP
            load = f" -l {at}"
            f1, f2 = at + self.settle, at + self.settle + f2 - f1
        if report:
            text = self.sh(f"{WORK}/framecost {pid} {f1} {f1 + 1} {timeout} >/dev/null ; wc -l < {WORK}/report ; "
                           f"{WORK}/framecost {pid} {f1} {f2} {timeout} | grep ^FRAMES ; wc -l < {WORK}/report")
            first, frames, last = text.strip().splitlines()
            lines = self.sh(f"grep -nE '^lima_bo_|^Total size' {WORK}/report | head -n 400000").splitlines()
            kept = [x.split(":", 1) for x in lines if int(x.split(":", 1)[0]) <= int(last)]
            start = sum(int(n) < int(first) for n, _ in kept)
            self.show_blocks(blocks([x for _, x in kept], start), float(frames.split()[4]))
        else:
            if profile:
                text = self.sh(f"{WORK}/framecost {pid} {f1} {f2} {timeout} -p 997{load} ; echo SAMPLES 1")
            elif self.watch:     # no drmwait: it slows the emulator by 1 to 2 ms a frame
                text = self.sh(f"{WORK}/framecost {pid} {f1 - 60} {f1 - 59} {timeout}{load} | grep ^LOADED ; "
                               f"{{ {SNAP} ; {GPU_TIME.format(pid=pid)} ; }} > {WORK}/snap-a ; "
                               f"{WORK}/framecost {pid} {f1} {f2} {timeout} ; "
                               f"{{ {SNAP} ; {GPU_TIME.format(pid=pid)} ; }} > {WORK}/snap-b ; echo SAMPLES 1")
            else:
                text = self.sh(f"{WORK}/framecost {pid} {f1} {f1 + 1} {timeout} >/dev/null ; "
                               f"{WORK}/drmwait {pid} {INTERVAL_US} > {WORK}/waits & w=$! ; "
                               f"{WORK}/framecost {pid} {f1} {f2} {timeout} ; kill $w ; wait $w ; cat {WORK}/waits")
            memory = parse_memory(self.sh(READ)).get("retroarch", (0, 0))[0] / 1024
            rollup = dict(re.findall(r"^(Pss|Private_Dirty): +(\d+) kB", self.sh(f"cat /proc/{pid}/smaps_rollup"), re.M))
            _, nominal, _ = self.log.alone_speed(self.log.uptime() - 20)
            r = parse(text)
            if load and "LOADED" not in text:
                raise RuntimeError("the state was not loaded")
            if profile:      # the maps name only libraries; the samples have no text of the game
                profile.write_text(f"PID {pid}\n{text}")
            s = summary(r, pid, nominal or 60.0)
            stopped = ", ".join(f"{t} {c} {v:.1f}%" for (t, c), v in sorted(waits(text).items(), key=lambda kv: -kv[1])[:5])
            print(f"   speed {s['speed']:.1f}%, main thread {s['main_ms']:.3f} ms/frame, process {s['all_ms']:.3f}, "
                  f"GPU memory {memory:.1f} MB; stopped: {stopped or ('not measured' if profile or self.watch else 'never')}\n"
                  f"   memory: Pss {int(rollup['Pss']) / 1024:.1f} MB, private dirty "
                  f"{int(rollup['Private_Dirty']) / 1024:.1f} MB; {len(r['threads'])} threads, % of a core: "
                  + ", ".join(f"{name} {ns / 1e7 / r['wall']:.1f}" for ns, name in
                              sorted(r["threads"].values(), reverse=True)[:9])
                  + f"\n   sound periods short: {r.get('short', 'not counted')} in {r['wall']:.1f} s", flush=True)
            if self.watch and not profile:
                seen = between(*(snap(self.sh(f"cat {WORK}/snap-{x}")) for x in "ab"))
                print(f"   clock {seen['mhz']:.0f} MHz, cores " + "/".join(f"{v:.0f}" for v in seen["cores"])
                      + f"%, {seen['from']:.0f} to {seen['temp']:.0f} C, battery {seen['battery']}%\n"
                      f"   GPU: {gpu_text(seen['gpu'], f2 - f1)}", flush=True)
                self.rows.append({"name": name, **s, **seen})
                self.safe(seen)
        if shot and self.shots:      # stopped at one frame: two runs can be compared point by point
            print(f"   picture at frame: {self.sh(f'{WORK}/pauseat {f2 + PICTURE_AFTER} 60 || true').strip()}", flush=True)
            time.sleep(4)            # the messages of RetroArch leave the screen
            self.shot(shot)
            for k in range(1, self.steps + 1):      # and each next frame, to find the same moment in two runs
                self.sh(f"{WORK}/pauseat {f2 + PICTURE_AFTER + k} 5 || true")
                self.shot(f"{shot}-{k:03d}")
            self.sh(f"{WORK}/pauseat go")
            time.sleep(1)
            if self.fn_menu and (system, name) not in self.menus:
                self.menus.add((system, name))
                self.lume_menu(shot)
        if delay:
            text = self.sh(f"{WORK}/screendelay {delay}")
            each = {k: sorted(float(v) for v in re.findall(rf"^{k} ([\d.]+)$", text, re.M)) for k in ("OPEN", "CLOSE")}
            print("   request to picture: " + ("; ".join(
                f"{k.lower()} mean {sum(v) / len(v):.1f} ms, median {v[len(v) // 2]:.1f}, {v[0]:.0f} to {v[-1]:.0f} ({len(v)})"
                for k, v in each.items() if v) or text.strip()), flush=True)
        if menu:
            self.menu(pid, menu, f"{system}-{int(time.time())}")
        if not self.close():
            raise RuntimeError("the game did not close")
        said = self.log.log_since_mark("grep -F 'Threaded video stats'")
        n = refused(said)
        print(f"   video driver: {video_driver(self.log.log_since_mark(DRIVER_LINES))}", flush=True)
        more = re.search(r" Lume: ([\w ,]+)", " ".join(said))      # a test build that counts more
        print("   pictures of the whole run: " + (f"{n[0]} taken by the video thread, {n[1]} refused" if n else "not in the log")
              + (f"; {more[1]}" if more else ""), flush=True)

    def menus_shown(self) -> int:
        return int(self.sh(f"grep -cF '{MENU_SHOWN}' $(ls -t /storage/logs/frontend/* | head -n 1) || true").strip() or 0)

    def lume_menu(self, shot: str) -> None:
        before = self.menus_shown()
        self.keys("k:fn,wait:2000")
        self.shot(f"{shot}-fn-open")
        self.keys("k:fn,wait:1500")
        self.shot(f"{shot}-fn-closed")
        shown = self.until(lambda: self.menus_shown() > before, MENU_LOG_S)
        print(f"   Lume menu: {'shown' if shown else 'NOT in the log'}", flush=True)

    def memory_line(self, pid: int) -> str:
        gpu = parse_memory(self.sh(READ)).get("retroarch", (0, 0))[0] / 1024
        smaps = self.sh(f"cat /proc/{pid}/smaps")
        pss = sum(map(int, re.findall(r"^Pss: +(\d+)", smaps, re.M))) / 1024
        dirty = dirty_by_kind(smaps)
        return (f"GPU {gpu:.1f} MB, Pss {pss:.1f}, private dirty {sum(dirty.values()):.1f} ("
                + ", ".join(f"{k} {v:.1f}" for k, v in sorted(dirty.items(), key=lambda kv: -kv[1])) + ")")

    def menu(self, pid: int, name: str, tag: str) -> None:
        print(f"   before the menu: {self.memory_line(pid)}", flush=True)
        for i, what in enumerate(("opens", "closes", "opens again", "closes again", "opens a third time"), 1):
            text = self.sh(f"{WORK}/menuflip {pid} 3").split("\n")
            print(f"   menu {what}: longest still {text[2].removeprefix('GAP ')} ms (from, after the request); "
                  f"first pictures at {text[1].removeprefix('FIRST ')}; {self.memory_line(pid)}", flush=True)
            self.shot(f"{tag}-{name}-{i}")
        self.sh(f"{WORK}/menuflip {pid} 1")

    def show_blocks(self, b: dict, seconds: float) -> None:
        rate = ", ".join(f"{k} {b['count'][k] / seconds:.1f}/s" for k in ("new", "reused", "busy", "kept", "freed"))
        used, kept = (sum(s * n for s, n in b[k].items()) / 2**20 for k in ("in_use", "kept"))
        print(f"   blocks: {rate}; most kept {b['most_kept'] / 2**20:.1f} MB\n"
              f"   in use at the end {used:.1f} MB (count x KiB): {sizes(b['in_use'])}\n"
              f"   kept at the end {kept:.1f} MB: {sizes(b['kept'])}", flush=True)


def main(argv: list[str] | None = None) -> int:
    ap = argparse.ArgumentParser(description=__doc__.splitlines()[0])
    ap.add_argument("--console", choices=tuple(HOSTS), required=True)
    ap.add_argument("--tools", type=Path, help="folder with framecost and drmwait for the console")
    ap.add_argument("--lib", action="append", default=[], metavar="NAME=FILE|image")
    ap.add_argument("--runs", default="A,B,B,A")
    ap.add_argument("--systems", nargs="+", required=True, metavar="SYSTEM[:POSITION]")
    ap.add_argument("--from-frame", type=int, default=1200)
    ap.add_argument("--to-frame", type=int, default=3000)
    ap.add_argument("--timeout", type=int, default=150)
    ap.add_argument("--bin", action="append", default=[], metavar="NAME=FILE")
    ap.add_argument("--menu", action="store_true")
    ap.add_argument("--profile", type=Path, metavar="DIR", help="sample where the CPU is (RetroArch only)")
    ap.add_argument("--shots", type=Path)
    ap.add_argument("--steps", type=int, default=0, metavar="N", help="with --shots: N more pictures, frame by frame")
    ap.add_argument("--set", action="append", default=[], metavar="NAME:KEY=VALUE")
    ap.add_argument("--opt", action="append", default=[], metavar="NAME:FOLDER:KEY=VALUE", help="an option of the core")
    ap.add_argument("--preload", action="append", default=[], metavar="NAME=FILE", help="a library loaded first")
    ap.add_argument("--env", action="append", default=[], metavar="NAME:KEY=VALUE", help="a variable of the emulator")
    ap.add_argument("--core", action="append", default=[], metavar="NAME=FILE", help="mounted over --core-path")
    ap.add_argument("--core-path", default="/usr/lib/libretro/parallel_n64_lume_libretro.so")
    ap.add_argument("--delay", type=int, default=0, metavar="N", help="time N openings and closings of the menu")
    ap.add_argument("--pin", action="append", default=[], metavar="NAME:HEXMASK", help="CPUs of the emulation thread")
    ap.add_argument("--irq", action="append", default=[], metavar="NAME:TEXT@CPUS",
                    help="CPUs of the interrupts with TEXT in their line during the run; back at the end")
    ap.add_argument("--sched", action="append", default=[], metavar="NAME:KEY=VALUE",
                    help="a number of /sys/kernel/debug/sched during the run; the old one comes back at the end")
    ap.add_argument("--cool", type=float, default=58.0)
    ap.add_argument("--watch", action="store_true", help="clock, cores, temperature and battery of each run")
    ap.add_argument("--hottest", type=float, default=80.0)
    ap.add_argument("--battery", type=int, default=5)
    ap.add_argument("--powered", action="store_true", help="with --watch: stop when the charger is off")
    ap.add_argument("--state", nargs="?", const="", metavar="SYSTEM:POSITION=FILE", action="append",
                    help="with --watch or --profile: every run from the same save state")
    ap.add_argument("--settle", type=int, default=900, metavar="N", help="with --state: frames between the load and the measure")
    ap.add_argument("--limits", default="10,5", metavar="SLOWER,CLOCK", help="with --watch: percent that refuse a name")
    ap.add_argument("--blocks", action="store_true")
    ap.add_argument("--recover", action="store_true")
    ap.add_argument("--fn-menu", action="store_true", help="with --shots: a picture with the Lume menu open")
    args = ap.parse_args(argv)
    if args.fn_menu and (not args.shots or args.menu):
        raise SystemExit("--fn-menu needs --shots, and not --menu")
    if args.state is not None and not (args.watch or args.profile):
        raise SystemExit("--state needs --watch or --profile")
    given = dict(x.split("=", 1) for x in args.state or [] if x)
    libs = dict(x.split("=", 1) for x in args.lib)
    runs = args.runs.split(",")
    asked = [(x.split(":") + ["0"])[:2] for x in args.systems]
    args.systems = list(dict.fromkeys(s for s, _ in asked))
    DriverBench.systems = tuple(args.systems)
    if args.profile:
        args.profile.mkdir(parents=True, exist_ok=True)
    bins = dict(x.split("=", 1) for x in args.bin)
    c = DriverBench(args.console, HOSTS[args.console], args.shots)
    c.steps = args.steps
    c.fn_menu, c.menus = args.fn_menu, set()
    c.watch, c.hottest, c.lowest, c.rows = args.watch, args.hottest, args.battery, []
    c.powered = args.powered
    c.state, c.settle = args.state is not None, args.settle
    c.lib = c.sh("ls /usr/lib/libgallium-*.so").strip()
    cores = dict(x.split("=", 1) for x in args.core)
    c.core = args.core_path if cores or args.recover else ""
    if len(c.lib.split()) != 1:
        raise SystemExit("there is not exactly one driver in the image")
    left = c.sh(f"[ -e {WORK} ] && echo yes || true").strip()
    if args.recover:
        if not left:
            raise SystemExit(f"{args.console}: no run was cut short")
        if c.running():
            c.close()
        c.umount()
        kept_saves.fetch_ram(lambda x: dev.ssh_argv(c.host, x), WORK, args.console, REPO / "cache/kept-saves")
        c.sh(f"rm -rf {WORK} ; lume-index ; sync")
        return 0
    if set(runs) - set(libs) or not args.tools:
        raise SystemExit("--tools is needed, and every run names a --lib")
    if "image" in libs:
        raise SystemExit("a --lib is not named image (the tool uses it): say now=image")
    if c.running():
        raise SystemExit(f"{args.console}: a game is open: nothing was done")
    if left:
        raise SystemExit(f"{args.console}: another run left files: use --recover first")
    preloads = dict(x.split("=", 1) for x in args.preload)
    pins = dict(x.split(":", 1) for x in args.pin)
    irqs = c.irqs() if args.irq else {}
    sched = {k: c.sh(f"cat {SCHED}/{k}").strip()
             for k in sorted({s.split(":", 1)[1].split("=", 1)[0] for s in args.sched})}
    counted = c.sh(f"cat {GPU_COUNT} 2>/dev/null || true").strip() if args.watch else ""
    around = Around(c.sh, lambda x: dev.ssh_argv(c.host, x), args.console)
    try:
        if counted:
            c.sh(f"for f in {GPU_COUNT} ; do echo 1 > $f ; done")
        # the emulator runs as another user and writes here
        c.sh(f"mkdir -p {WORK}/saves {WORK}/states ; chmod 777 {WORK} {WORK}/saves {WORK}/states")
        for tool in ("framecost", "drmwait", *(["menuflip"] if args.menu else []), *(["pin"] if args.pin else []),
                     *(["screendelay"] if args.delay else []), *(["pauseat"] if args.shots and not args.menu else [])):
            c.send((args.tools / tool).read_bytes(), f"{WORK}/{tool}", "755")
        c.sh(f"mkdir -p {WORK}/bin-image ; cp {RETROARCH} {WORK}/bin-image/retroarch")
        for name, path in libs.items():
            if path != "image":
                c.send(Path(path).read_bytes(), f"{WORK}/{name}.so", "755")
            c.sh(f"mkdir -p {WORK}/bin-{name}")
            if name in bins:
                c.send(Path(bins[name]).read_bytes(), f"{WORK}/bin-{name}/retroarch", "755")
            else:
                c.sh(f"ln -s {WORK}/bin-image/retroarch {WORK}/bin-{name}/retroarch")
            if name in cores:
                c.send(Path(cores[name]).read_bytes(), f"{WORK}/core-{name}.so", "755")
            if c.state:      # one file, not packed: the same bytes for every run
                keys_state = {"savestate_auto_index": "false", "savestate_file_compression": "false"}
            env = dict(s.split(":", 1)[1].split("=", 1) for s in args.env if s.startswith(f"{name}:"))
            keys = {"savefile_directory": f"{WORK}/saves", "savestate_directory": f"{WORK}/states"}
            keys.update(keys_state if c.state else {})
            keys.update(s.split(":", 1)[1].split("=", 1) for s in args.set if s.startswith(f"{name}:"))
            options = [s.split(":", 2)[1:] for s in args.opt if s.startswith(f"{name}:")]
            if options:
                user = shlex.quote(f"{USER_OPTIONS}/{options[0][0]}/{options[0][0]}.opt")
                text = with_options(c.sh(f"cat {user}"), dict(o.split("=", 1) for _, o in options))
                c.send(text.encode(), f"{WORK}/options-{name}.opt", "666")
                keys.update(options_keys(f"{WORK}/options-{name}.opt"))
            if name in preloads:
                c.send(Path(preloads[name]).read_bytes(), f"{WORK}/preload-{name}.so", "755")
            c.send(start_script(name, keys, args.blocks, f"{WORK}/preload-{name}.so" if name in preloads else "", env).encode(),
                   f"{WORK}/start-{name}", "755")
        for system, place in asked:
            games = c.games(system)
            free = untouched(games, c.before[system])
            if not games:
                print(f"SKIP {system}: no game", flush=True)
                continue
            position = int(place) or (free[0] if free else 1)
            c.sh(f"rm -f {WORK}/common.state")
            if f"{system}:{place}" in given:
                c.send(Path(given[f"{system}:{place}"]).read_bytes(), f"{WORK}/common.state")
            for i, name in enumerate(runs, 1):
                c.umount()
                if c.state:
                    c.sh(f"rm -rf {WORK}/states/* {WORK}/saves/*")
                if libs[name] != "image":
                    c.mount(f"{WORK}/{name}.so", c.lib)
                c.mount(f"{WORK}/start-{name}", RETROARCH)
                if name in cores:
                    c.mount(f"{WORK}/core-{name}.so", c.core)
                if irqs:
                    c.route(irqs, [s.split(":", 1)[1] for s in args.irq if s.startswith(f"{name}:")])
                c.sched({**sched, **dict(s.split(":", 1)[1].split("=", 1) for s in args.sched if s.startswith(f"{name}:"))})
                print(f"{system} #{position} run {i} {name}", flush=True)
                c.cool(args.cool)
                if args.watch:
                    c.safe(snap(c.sh(SNAP)))
                c.one(system, position, args.from_frame, args.to_frame, args.timeout, args.blocks,
                      name if args.menu else "",
                      args.profile / f"{args.console}-{system}-{position}-{i}-{name}.txt" if args.profile else None,
                      pins.get(name, ""), args.delay, f"{system}-{position}-{i}-{name}" if args.shots and not args.menu else "", name)
                time.sleep(2)
            if c.rows:
                print("\n".join(judge(c.rows, *map(float, args.limits.split(",")))), flush=True)
                c.rows = []
    finally:
        if c.running():
            c.close()
        c.umount()
        c.clean()
        if counted:
            c.sh(f"for f in {GPU_COUNT} ; do echo {counted} > $f ; done")
        c.sched(sched)
        kept_saves.fetch_ram(lambda x: dev.ssh_argv(c.host, x), WORK, args.console, REPO / "cache/kept-saves")
        if irqs:
            c.route(irqs, [])
        c.sh(f"rm -rf {WORK}")
        gone = [f for s in args.systems for f in c.before[s] - c.written(s)]
        print(f"THE CARD LOST {len(gone)} SAVE FILES" if gone else "every save of the start is on the card", flush=True)
        around.end(c.running())
    return 0


if __name__ == "__main__":
    raise SystemExit(main())
