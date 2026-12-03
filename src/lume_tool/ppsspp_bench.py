"""Benchmark of PPSSPP's video backends on the console (psp-n64-portmaster 2.15).

For each PSP game (by its position in the launcher, never by name) and each backend (OpenGL ES,
Vulkan), with the console on the cable:

1. PPSSPP is closed and its settings on the card (ROMS/saves/psp/ppsspp/PSP/SYSTEM/ppsspp.ini)
   get the backend, no frameskip (so the frames on the screen are the emulation's speed) and no
   on-screen counter; the user's file is saved once before the first change and put back at
   the end, whatever happens;
2. the game is opened from the launcher (a `lume dev run` script with an open_game step);
3. after the warm-up, two samples `window` seconds apart give: the frames shown (the
   drm-page-flips of PPSSPP's display client, kernel patch 0036), the CPU of each thread
   (EmuThread is the emulation, PPSSPPSDL the render thread that talks to the driver), the CPU
   and GPU clocks, whether the game still runs and which Vulkan driver it mapped (a Vulkan run
   that fell back to OpenGL ES is marked).

The same game opens to the same scene at the same time after the start, so the runs of one game
compare. The results go to cache/bench/ as JSON, and a table is printed; neither has a game name
or a ROM path (the project's privacy rule).

usage: .venv/bin/python -m lume_tool.ppsspp_bench [--games 1,2] [--backends gl,vulkan]
       [--warmup 60] [--window 30] [--host ADDR]
"""
from __future__ import annotations

import argparse
import json
import re
import subprocess
import sys
import time
from pathlib import Path

from lume_tool.dev import DevError, run_capture, ssh_argv
from lume_tool.push import CONSOLE_ADDR

REPO_ROOT = Path(__file__).resolve().parents[2]
INI = "/storage/saves/psp/ppsspp/PSP/SYSTEM/ppsspp.ini"
BACKUP = INI + ".bench-backup"
BACKENDS = {"gl": "0 (OPENGL)", "vulkan": "3 (VULKAN)"}
CLK_TCK = 100   # the console kernels' USER_HZ


def bench_settings(backend: str) -> dict[str, str]:
    """The [Graphics] keys of one run: the backend, every frame drawn, no counter on screen."""
    return {"GraphicsBackend": BACKENDS[backend], "FrameSkip": "0",
            "AutoFrameSkip": "False", "iShowStatusFlags": "0"}


def set_ini_keys(text: str, keys: dict[str, str], section: str = "Graphics") -> str:
    """`text` with each `key = value` of `keys` set: replaced where the key is, else added at the
    end of `section` (made when missing). Other lines stay as they are."""
    lines = text.splitlines()
    left = dict(keys)
    for i, line in enumerate(lines):
        name = line.split("=", 1)[0].strip()
        if "=" in line and name in left:
            lines[i] = f"{name} = {left.pop(name)}"
    if left:
        head = f"[{section}]"
        if head not in lines:
            lines.append(head)
        at = lines.index(head) + 1
        while at < len(lines) and not lines[at].startswith("["):
            at += 1
        lines[at:at] = [f"{k} = {v}" for k, v in left.items()]
    return "\n".join(lines) + "\n"


# One sample of the running app, printed by the console as `key value` lines
SAMPLE_COMMAND = r"""p=$(pidof PPSSPPSDL) || { echo alive 0 ; exit 0 ; }
echo alive 1
cut -d' ' -f1 /proc/uptime | sed 's/^/uptime /'
f=0
for d in /proc/$p/fdinfo/* ; do
  n=$(sed -n 's/^drm-page-flips:[[:space:]]*//p' $d 2>/dev/null)
  [ -n "$n" ] && [ "$n" -gt "$f" ] && f=$n
done
echo flips $f
for t in /proc/$p/task/* ; do
  echo "thread $(tr ' ' '_' < $t/comm) $(cut -d' ' -f14,15 $t/stat | tr ' ' '+' | sed 's/+/ + /')"
done
echo "vulkan $(grep -c libvulkan_ /proc/$p/maps)"
echo "cpu_khz $(cat /sys/devices/system/cpu/cpu0/cpufreq/scaling_cur_freq)"
echo "gpu_hz $(cat /sys/class/devfreq/*.gpu/cur_freq 2>/dev/null | head -n 1)"
"""


def parse_sample(text: str) -> dict:
    """The `key value` lines of SAMPLE_COMMAND: alive, uptime (s), flips, threads (name -> CPU
    ticks), vulkan (mapped driver files), cpu_khz, gpu_hz."""
    s: dict = {"alive": False, "threads": {}}
    for line in text.splitlines():
        parts = line.split()
        if not parts:
            continue
        key = parts[0]
        if key == "alive":
            s["alive"] = parts[1:] == ["1"]
        elif key == "thread" and len(parts) >= 5:
            s["threads"][parts[1]] = s["threads"].get(parts[1], 0) + int(parts[2]) + int(parts[4])
        elif key == "uptime" and len(parts) == 2:
            s["uptime"] = float(parts[1])
        elif key in ("flips", "vulkan", "cpu_khz", "gpu_hz") and len(parts) == 2:
            s[key] = int(parts[1]) if re.fullmatch(r"\d+", parts[1]) else None
    return s


def measure(a: dict, b: dict) -> dict:
    """Frames per second and the CPU of the busy threads (% of one core) between two samples."""
    if not (a["alive"] and b["alive"]):
        return {"alive": False}
    dt = b["uptime"] - a["uptime"]
    threads = {name: round((b["threads"][name] - a["threads"].get(name, 0)) * 100 / (CLK_TCK * dt), 1)
               for name in b["threads"]}
    return {"alive": True, "seconds": round(dt, 1),
            "fps": round((b["flips"] - a["flips"]) / dt, 1),
            "emu_cpu": threads.get("EmuThread", 0.0), "render_cpu": threads.get("PPSSPPSDL", 0.0),
            "vulkan_driver": bool(b.get("vulkan")), "cpu_khz": b.get("cpu_khz"),
            "gpu_hz": b.get("gpu_hz")}


def open_script(position: int) -> str:
    """A `lume dev run` script that opens the PSP game at `position` and waits for the app."""
    return (
        'description = "ppsspp_bench: opens one PSP game (by position)."\n'
        'consoles = ["ga36", "r36s"]\n\n'
        '[[step]]\nname = "go to the home"\ntype = "home"\n\n'
        f'[[step]]\nname = "open the PSP game"\ntype = "open_game"\nsystem = "psp"\n'
        f'position = {position}\n\n'
        '[[step]]\nname = "the app runs"\ntype = "sh"\n'
        "command = '''for i in $(seq 1 30); do pidof PPSSPPSDL >/dev/null && exit 0; "
        "sleep 1; done; exit 1'''\ntimeout = 40\n")


def _write_remote(host: str, path: str, text: str) -> None:
    r = subprocess.run(ssh_argv(host, f"cat > '{path}.tmp' && sync && mv -f '{path}.tmp' '{path}'"),
                       input=text.encode(), capture_output=True)
    if r.returncode != 0:
        raise DevError(f"could not write {path}: {r.stderr.decode(errors='replace').strip()}")


def _close_app(host: str) -> None:
    # SIGTERM: PPSSPP saves its settings and ends; wait for it before touching the file
    run_capture(host, "killall PPSSPPSDL 2>/dev/null ; for i in $(seq 1 20) ; do "
                      "pidof PPSSPPSDL >/dev/null || exit 0 ; sleep 0.5 ; done ; exit 0")


def run_one(host: str, position: int, backend: str, warmup: float, window: float,
            script: Path) -> dict:
    from lume_tool.dev_run import cmd_run

    _close_app(host)
    _write_remote(host, INI, set_ini_keys(run_capture(host, f"cat '{INI}'"),
                                          bench_settings(backend)))
    script.write_text(open_script(position))
    if cmd_run(host, str(script), None) != 0:
        return {"alive": False, "error": "the game did not open"}
    time.sleep(warmup)
    a = parse_sample(run_capture(host, SAMPLE_COMMAND))
    time.sleep(window)
    b = parse_sample(run_capture(host, SAMPLE_COMMAND))
    m = measure(a, b)
    if backend == "vulkan" and m.get("alive") and not m["vulkan_driver"]:
        m["note"] = "Vulkan asked, no Vulkan driver mapped: PPSSPP fell back to OpenGL ES"
    return m


def table(results: list[dict]) -> str:
    rows = ["| Game | Backend | FPS | EmuThread % | Render % | CPU MHz | GPU MHz | Note |",
            "|---|---|---|---|---|---|---|---|"]
    for r in results:
        m = r["result"]
        if not m.get("alive"):
            rows.append(f"| psp#{r['game']} | {r['backend']} | — | — | — | — | — | "
                        f"{m.get('error', 'the app ended (crash or exit)')} |")
            continue
        rows.append(f"| psp#{r['game']} | {r['backend']} | {m['fps']} | {m['emu_cpu']} | "
                    f"{m['render_cpu']} | {(m['cpu_khz'] or 0) // 1000} | "
                    f"{(m['gpu_hz'] or 0) // 1000000} | {m.get('note', '')} |")
    return "\n".join(rows)


def main(argv: list[str] | None = None) -> int:
    ap = argparse.ArgumentParser(prog="python -m lume_tool.ppsspp_bench",
                                 description="PPSSPP's video backends, measured on the console")
    ap.add_argument("--games", default="1,2", help="PSP game positions in the launcher")
    ap.add_argument("--backends", default="gl,vulkan", help="gl, vulkan or both")
    ap.add_argument("--warmup", type=float, default=60, help="seconds before the first sample")
    ap.add_argument("--window", type=float, default=30, help="seconds between the samples")
    ap.add_argument("--host", default=CONSOLE_ADDR)
    args = ap.parse_args(argv)
    games = [int(g) for g in args.games.split(",")]
    backends = args.backends.split(",")
    if not set(backends) <= set(BACKENDS):
        ap.error(f"backends: {', '.join(BACKENDS)}")
    out = REPO_ROOT / "cache" / "bench"
    out.mkdir(parents=True, exist_ok=True)
    script = out / "open-psp.toml"
    try:
        console = run_capture(args.host, "cat /etc/lume/board").strip()
        # the user's settings, saved once: a bench cut short leaves the backup for the next run
        run_capture(args.host, f"[ -f '{BACKUP}' ] || cp '{INI}' '{BACKUP}'")
        results = []
        path = out / f"ppsspp-{console}-{time.strftime('%Y%m%d-%H%M%S')}.json"
        try:
            for g in games:
                for be in backends:
                    print(f"psp#{g} {be}: warm-up {args.warmup:.0f} s, window {args.window:.0f} s",
                          flush=True)
                    results.append({"game": g, "backend": be,
                                    "result": run_one(args.host, g, be, args.warmup, args.window,
                                                      script)})
                    # after every run, so a bench cut short keeps what it measured
                    path.write_text(json.dumps({"console": console, "warmup": args.warmup,
                                                "window": args.window, "results": results},
                                               indent=2) + "\n")
                    print(table(results[-1:]).splitlines()[-1], flush=True)
        finally:
            _close_app(args.host)
            run_capture(args.host, f"mv -f '{BACKUP}' '{INI}' && sync")
            print("PPSSPP settings on the card: put back as they were")
    except DevError as e:
        print(f"error: {e}", file=sys.stderr)
        return 1
    print(table(results))
    print(f"saved: {path.relative_to(REPO_ROOT)}")
    return 0


if __name__ == "__main__":
    sys.exit(main())
