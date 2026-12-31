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
compare. With --load-state the runs start from the game's save state in the system's first slot
(Fn+L1 after `load_after` seconds), so a scene deep in the game compares too. With --builds the
PPSSPP builds placed on the console as /run/ppsspp-builds/<tag>/PPSSPPSDL with their own
assets, or as /run/ppsspp-builds/PPSSPPSDL.<tag> with the image's assets (see BUILDS_DIR; the
chosen one is mounted over the app's binary) take turns, A, B, A... for --rounds rounds; the
image's own binary is back at the end, which is checked. The results go to cache/bench/ as JSON, and a table is printed; neither has a
game name or a ROM path (the project's privacy rule).

usage: .venv/bin/python -m lume_tool.ppsspp_bench [--games 1,2] [--backends gl,vulkan]
       [--warmup 60] [--window 30] [--builds 1204,1202] [--rounds 2] [--load-state]
       [--load-after 20] [--host ADDR]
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
from lume_tool.push import PushError, cable_host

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
            "vulkan_driver": bool(b.get("vulkan")), "renderer": renderer(b["threads"]),
            "cpu_khz": b.get("cpu_khz"), "gpu_hz": b.get("gpu_hz")}


def renderer(threads: dict) -> str:
    """The backend that really draws. A mapped Vulkan driver proves nothing (PPSSPP opens
    libvulkan at every start to test it, 2026-12-13); its Vulkan backend runs a render thread
    of its own, VulkanRenderMan (comm, cut to 15 characters)."""
    return "vulkan" if any(n.startswith("VulkanRenderMan") for n in threads) else "gl"


# ppsspp-run sets GraphicsBackend from the board at every start (R36S Vulkan, GA36 OpenGL ES), so
# the backend this bench writes would never be the one that runs (the 2.15 A/B of 2026-12-12 ran
# Vulkan on both sides). For the bench, a copy without that line is bind-mounted over it in the
# console's RAM (the mount goes at the end, or at the next boot).
RUN_SCRIPT = "/usr/libexec/lume/ppsspp-run"
RUN_OVERLAY = "/run/ppsspp-run-bench"
# the line `sed -i "s/^GraphicsBackend = .*/GraphicsBackend = $backend/" ...` becomes `:` (it is
# the only command of an if; deleting it would leave `then fi`, a syntax error)
STATE_FILE_RE = re.compile(r"/[A-Za-z0-9._/-]+")
APP_LINE_RE = r'set -- \./PPSSPPSDL --fullscreen "\$rom"'   # sed BRE of ppsspp-run's app line


def keep_backend_command(state_file: str | None = None) -> str:
    """The console command that bind-mounts the bench's copy of ppsspp-run. With `state_file` (a
    save state on the console), the app also gets `--state=<file>`: PPSSPP loads it right after
    the boot. Every version from 1.5.4 to 1.20.4 takes that option, while the system's load key
    (Fn+L1) did not reach 1.18.1 and 1.19.3 (psp-n64-portmaster 8.4, 2026-12-17)."""
    state = ""
    if state_file is not None:
        if not STATE_FILE_RE.fullmatch(state_file):
            raise ValueError(f"bad state file: {state_file!r}")
        state = (f"sed -i 's|^{APP_LINE_RE}$|"
                 f"set -- ./PPSSPPSDL --fullscreen --state={state_file} \"$rom\"|' "
                 f"{RUN_OVERLAY} && grep -q -- '--state={state_file} ' {RUN_OVERLAY} && ")
    return (f"grep -q ' {RUN_SCRIPT} ' /proc/mounts && umount {RUN_SCRIPT} ; "
            f"cp {RUN_SCRIPT} {RUN_OVERLAY} && "
            "sed -i 's|^.*sed -i \"s/^GraphicsBackend = .*$|\t: # lume bench: the backend of ppsspp.ini|' "
            f"{RUN_OVERLAY} && {state}"
            f"! grep -q 'GraphicsBackend = .backend' {RUN_OVERLAY} && sh -n {RUN_OVERLAY} && "
            f"mount --bind {RUN_OVERLAY} {RUN_SCRIPT}")


KEEP_BACKEND_COMMAND = keep_backend_command()
RESTORE_BACKEND_COMMAND = (f"grep -q ' {RUN_SCRIPT} ' /proc/mounts && umount {RUN_SCRIPT} ; "
                           f"rm -f {RUN_OVERLAY} ; true")


def parse_sets(sets: list[str]) -> dict[str, str]:
    """`--set Key=Value` items: [Graphics] keys of ppsspp.ini (letters and digits only)."""
    out = {}
    for s in sets:
        k, sep, v = s.partition("=")
        if not sep or not re.fullmatch(r"[A-Za-z][A-Za-z0-9]*", k.strip()) or "\n" in v:
            raise ValueError(f"bad --set {s!r}: Key=Value")
        out[k.strip()] = v.strip()
    return out


def open_script(position: int, load_after: float | None = None) -> str:
    """A `lume dev run` script that opens the PSP game at `position` and waits for the app; with
    `load_after`, it then waits that long and loads the save state of the system's current slot
    (Fn+L1, the first slot right after the start)."""
    text = (
        'description = "ppsspp_bench: opens one PSP game (by position)."\n'
        'consoles = ["ga36", "r36s"]\n\n'
        '[[step]]\nname = "go to the home"\ntype = "home"\n\n'
        f'[[step]]\nname = "open the PSP game"\ntype = "open_game"\nsystem = "psp"\n'
        f'position = {position}\n\n'
        '[[step]]\nname = "the app runs"\ntype = "sh"\n'
        "command = '''for i in $(seq 1 30); do pidof PPSSPPSDL >/dev/null && exit 0; "
        "sleep 1; done; exit 1'''\ntimeout = 40\n")
    if load_after is not None:
        text += (
            '\n[[step]]\nname = "the game starts"\ntype = "sh"\n'
            f"command = '''sleep {load_after:.0f}; pidof PPSSPPSDL >/dev/null'''\n"
            f"timeout = {load_after + 15:.0f}\n\n"
            '[[step]]\nname = "load the save state (Fn+L1)"\ntype = "keys"\n'
            'sequence = "fn+l1"\n')
    return text


APP_DIR = "/usr/lib/ppsspp-standalone"
# The builds under test: the chosen one is bind-mounted over the app's binary, so the image's own
# file is never changed and comes back with an unmount. (Until 2026-12-31 the binary became a link:
# the image's file stayed hidden in the RAM layer of / until the next boot.) PPSSPP finds assets/
# next to the file its /proc/self/exe names, which stays APP_DIR. Two layouts:
# - BUILDS_DIR/<tag>/PPSSPPSDL with that version's own assets/ beside it, mounted too
#   (psp-n64-portmaster 8.2: an old version may not open with the 1.20.4 assets). BUILDS_DIR may be
#   a link to a folder on the card, since 14 versions do not fit in the 100 MB of /run;
# - BUILDS_DIR/PPSSPPSDL.<tag>, which uses the image's assets.
BUILDS_DIR = "/run/ppsspp-builds"
BUILD_RE = re.compile(r"[0-9A-Za-z._-]+")
NOTES_DIR = "/run/ppsspp-bench"     # the hash of the image's app and the guard: gone with a boot
GUARD_MINUTES = 30      # without a new run for this long, the console puts the image's app back alone


def _unmount_command() -> str:
    return (f"for p in {APP_DIR}/PPSSPPSDL {APP_DIR}/assets ; do "
            f"while grep -q \" $p \" /proc/mounts ; do umount -l \"$p\" || exit 1 ; done ; done")


def restore_build_command() -> str:
    """The console command that puts the image's own PPSSPP back and proves it: no mount over it, a
    file and not a link, and the hash it had before the first build. It prints `image` then, and
    what is wrong otherwise."""
    app = f"{APP_DIR}/PPSSPPSDL"
    return (f"{_unmount_command()} ; "
            f"if [ -L {app} ] ; then echo 'a link of an old bench is in its place: restart the console' ; "
            f"elif [ ! -f {app} ] ; then echo 'the file is missing' ; "
            f"elif [ -f {NOTES_DIR}/image.sha256 ] && ! sha256sum -c {NOTES_DIR}/image.sha256 >/dev/null 2>&1 ; "
            f"then echo 'the file is not the one of before the bench' ; else echo image ; fi")


def guard_command() -> str:
    """A loop on the console for a bench that dies with a build mounted (the PC or the cable went
    away). It ends by itself once nothing is mounted, and never acts while PPSSPP is open."""
    loop = (f"while sleep 30 ; do grep -q \" {APP_DIR}/PPSSPPSDL \" /proc/mounts || exit 0 ; "
            f"pidof PPSSPPSDL >/dev/null && continue ; "
            f"[ -n \"$(find {NOTES_DIR}/lease -mmin -{GUARD_MINUTES} 2>/dev/null)\" ] && continue ; "
            f"{_unmount_command()} ; exit 0 ; done")
    pid = f"{NOTES_DIR}/guard.pid"
    return (f"touch {NOTES_DIR}/lease && {{ {{ [ -s {pid} ] && kill -0 \"$(cat {pid})\" 2>/dev/null ; }} || "
            f"{{ setsid sh -c '{loop}' </dev/null >/dev/null 2>&1 & echo $! > {pid} ; }} ; }}")


def select_build_command(tag: str) -> str:
    """The console command that puts the build <tag> over the app's binary; it fails, with the
    image's own binary in place, when that build is not there. `image` is the image's own."""
    if not BUILD_RE.fullmatch(tag):
        raise ValueError(f"bad build tag: {tag!r}")
    if tag == "image":
        return f"[ \"$({restore_build_command()})\" = image ]"
    app = f"{APP_DIR}/PPSSPPSDL"
    return (f"[ \"$({restore_build_command()})\" = image ] || exit 1 ; "
            f"mkdir -p {NOTES_DIR} ; [ -f {NOTES_DIR}/image.sha256 ] || sha256sum {app} > {NOTES_DIR}/image.sha256 || exit 1 ; "
            f"if [ -x {BUILDS_DIR}/{tag}/PPSSPPSDL ] ; then "
            f"mount --bind {BUILDS_DIR}/{tag}/assets {APP_DIR}/assets && "
            f"mount --bind {BUILDS_DIR}/{tag}/PPSSPPSDL {app} ; "
            f"elif [ -x {BUILDS_DIR}/PPSSPPSDL.{tag} ] ; then "
            f"mount --bind {BUILDS_DIR}/PPSSPPSDL.{tag} {app} ; "
            f"else exit 1 ; fi && {guard_command()}")


def restore_build(host: str) -> None:
    """Puts the image's own PPSSPP back; raises when the console does not prove it."""
    got = run_capture(host, restore_build_command()).strip()
    if got != "image":
        raise DevError(f"PPSSPP on the console is not the image's own: {got or 'no answer'}")


def plan(games: list[int], builds: list[str | None], backends: list[str],
         rounds: int) -> list[tuple[int, str | None, str]]:
    """The runs in order: per game, `rounds` rounds of every build (A, B, A, B...) and backend."""
    return [(g, b, be) for g in games for _ in range(rounds) for b in builds for be in backends]


def _write_remote(host: str, path: str, text: str) -> None:
    r = subprocess.run(ssh_argv(host, f"cat > '{path}.tmp' && sync && mv -f '{path}.tmp' '{path}'"),
                       input=text.encode(), capture_output=True)
    if r.returncode != 0:
        raise DevError(f"could not write {path}: {r.stderr.decode(errors='replace').strip()}")


def _close_app(host: str) -> None:
    """Fn+Start, as the player does, and the wait until PPSSPP saved its settings and ended. Never a
    kill: the exit screen and the launcher then fight for the display (GA36, 2026-12-28)."""
    from lume_tool.dev import GAP_MS, HOLD_MS, cmd_keys

    for _ in range(3):
        if not run_capture(host, "pidof PPSSPPSDL; true").strip():
            return
        cmd_keys(host, "fn+start", HOLD_MS, GAP_MS)
        run_capture(host, "for i in $(seq 1 20) ; do pidof PPSSPPSDL >/dev/null || exit 0 ; sleep 0.5 ; done ; exit 0")
    if run_capture(host, "pidof PPSSPPSDL; true").strip():
        raise DevError(f"PPSSPP did not close with Fn+Start; close it by hand, then put {BACKUP} back over {INI}")
    time.sleep(3)      # the exit screen and the launcher


def press_times(press_for: float, every: float) -> int:
    """How many presses fit in `press_for` seconds, one every `every` seconds."""
    return int(press_for // every) if every > 0 else 0


def take_shots(host: str, folder: Path, count: int, every: float) -> list[str]:
    """`count` captures of the screen (lume-shot), `every` seconds apart, after the measure so they
    do not weigh on it. They show the game: the caller reads them to check the picture (and the
    PPSSPP speed counter when iShowStatusFlags=4) and then deletes them (privacy rule)."""
    from lume_tool.dev import cmd_shot

    paths = []
    for i in range(count):
        if i:
            time.sleep(every)
        out = folder / f"shot{i + 1}.png"
        try:
            cmd_shot(host, out)
            paths.append(str(out))
        except DevError as e:
            paths.append(f"error: {e}")
    return paths


def run_one(host: str, position: int, backend: str, warmup: float, window: float,
            script: Path, build: str | None = None, load_after: float | None = None,
            press: str = "", press_for: float = 0, press_every: float = 5,
            extra: dict[str, str] | None = None, shots: int = 0, shot_every: float = 5,
            shot_dir: Path | None = None) -> dict:
    from lume_tool.dev import GAP_MS, HOLD_MS, cmd_keys
    from lume_tool.dev_run import cmd_run

    _close_app(host)
    if build is not None:
        run_capture(host, select_build_command(build))
    _write_remote(host, INI, set_ini_keys(run_capture(host, f"cat '{INI}'"),
                                          {**bench_settings(backend), **(extra or {})}))
    script.write_text(open_script(position, load_after))
    if cmd_run(host, str(script), None) != 0:
        return {"alive": False, "error": "the game did not open"}
    # past the game's intro and menus into the play: the button pressed every few seconds (the
    # kernel pad: under PPSSPP's persona the daemon builds the persona from it)
    for _ in range(press_times(press_for, press_every) if press else 0):
        cmd_keys(host, press, HOLD_MS, GAP_MS)
        time.sleep(press_every)
    time.sleep(warmup)
    a = parse_sample(run_capture(host, SAMPLE_COMMAND))
    time.sleep(window)
    b = parse_sample(run_capture(host, SAMPLE_COMMAND))
    m = measure(a, b)
    if m.get("alive") and m["renderer"] != backend:
        m["note"] = f"{backend} asked, {m['renderer']} ran: the run does not count"
    if shots and m.get("alive") and shot_dir is not None:
        m["shots"] = take_shots(host, shot_dir, shots, shot_every)
    return m


def table(results: list[dict]) -> str:
    rows = ["| Game | Build | Backend | FPS | EmuThread % | Render % | CPU MHz | GPU MHz | Note |",
            "|---|---|---|---|---|---|---|---|---|"]
    for r in results:
        m = r["result"]
        build = r.get("build") or "-"
        if not m.get("alive"):
            rows.append(f"| psp#{r['game']} | {build} | {r['backend']} | — | — | — | — | — | "
                        f"{m.get('error', 'the app ended (crash or exit)')} |")
            continue
        rows.append(f"| psp#{r['game']} | {build} | {r['backend']} | {m['fps']} | "
                    f"{m['emu_cpu']} | {m['render_cpu']} | {(m['cpu_khz'] or 0) // 1000} | "
                    f"{(m['gpu_hz'] or 0) // 1000000} | {m.get('note', '')} |")
    return "\n".join(rows)


def main(argv: list[str] | None = None) -> int:
    ap = argparse.ArgumentParser(prog="python -m lume_tool.ppsspp_bench",
                                 description="PPSSPP's video backends, measured on the console")
    ap.add_argument("--games", default="1,2", help="PSP game positions in the launcher")
    ap.add_argument("--backends", default="gl,vulkan", help="gl, vulkan or both")
    ap.add_argument("--warmup", type=float, default=60, help="seconds before the first sample")
    ap.add_argument("--window", type=float, default=30, help="seconds between the samples")
    ap.add_argument("--builds", default="",
                    help="PPSSPPSDL.<tag> builds on the console to compare, e.g. 1204,1202")
    ap.add_argument("--rounds", type=int, default=1, help="rounds of every build (A, B, A...)")
    ap.add_argument("--load-state", action="store_true",
                    help="start each run from the game's save state in the first slot")
    ap.add_argument("--load-after", type=float, default=20,
                    help="seconds after the start before the save state is loaded")
    ap.add_argument("--state-file", default=None, metavar="CONSOLE_PATH",
                    help="a save state on the console that PPSSPP loads at the boot (--state=), "
                         "for every version; replaces --load-state")
    ap.add_argument("--press", default="",
                    help="a `lume dev keys` press after the start, e.g. k:b (PSP Cross)")
    ap.add_argument("--press-for", type=float, default=0, help="seconds of presses")
    ap.add_argument("--press-every", type=float, default=5, help="seconds between presses")
    ap.add_argument("--set", action="append", default=[], metavar="KEY=VALUE",
                    help="a [Graphics] key of ppsspp.ini for every run (repeatable), e.g. "
                         "SoftwareSkinning=False")
    ap.add_argument("--shots", type=int, default=0,
                    help="screen captures after each run, to check the picture (read, then delete)")
    ap.add_argument("--shot-every", type=float, default=5, help="seconds between the captures")
    ap.add_argument("--host", default=None,
                    help="console address (default: the console on the USB cables)")
    ap.add_argument("--console", choices=("ga36", "r36s"),
                    help="with several consoles on the cables, the one to use")
    args = ap.parse_args(argv)
    if args.host is None:
        try:
            args.host = cable_host(args.console)
        except PushError as e:
            ap.error(str(e))
    try:
        extra = parse_sets(args.set)
    except ValueError as e:
        ap.error(str(e))
    games = [int(g) for g in args.games.split(",")]
    backends = args.backends.split(",")
    if not set(backends) <= set(BACKENDS):
        ap.error(f"backends: {', '.join(BACKENDS)}")
    builds: list[str | None] = [b for b in args.builds.split(",") if b] or [None]
    for b in builds:
        if b is not None and not BUILD_RE.fullmatch(b):
            ap.error(f"bad build tag: {b}")
    load_after = args.load_after if args.load_state and not args.state_file else None
    try:
        keep_command = keep_backend_command(args.state_file)
    except ValueError as e:
        ap.error(str(e))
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
            run_capture(args.host, keep_command)
            for g, b, be in plan(games, builds, backends, args.rounds):
                print(f"psp#{g} {b or ''} {be}: warm-up {args.warmup:.0f} s, "
                      f"window {args.window:.0f} s", flush=True)
                shot_dir = out / "shots" / f"{path.stem}-{len(results) + 1}"
                results.append({"game": g, "build": b, "backend": be, "settings": extra,
                                "result": run_one(args.host, g, be, args.warmup, args.window,
                                                  script, b, load_after, args.press,
                                                  args.press_for, args.press_every, extra,
                                                  args.shots, args.shot_every, shot_dir)})
                # after every run, so a bench cut short keeps what it measured
                path.write_text(json.dumps({"console": console, "warmup": args.warmup,
                                            "window": args.window,
                                            "load_state": args.load_state or bool(args.state_file),
                                            "results": results}, indent=2) + "\n")
                print(table(results[-1:]).splitlines()[-1], flush=True)
        finally:
            try:
                _close_app(args.host)
                run_capture(args.host, RESTORE_BACKEND_COMMAND)
                run_capture(args.host, f"mv -f '{BACKUP}' '{INI}' && sync")
                print("PPSSPP settings on the card and ppsspp-run: put back as they were")
            finally:        # also when the app did not close
                restore_build(args.host)
                print("PPSSPP on the console: the image's own file, checked")
    except DevError as e:
        print(f"error: {e}", file=sys.stderr)
        return 1
    print(table(results))
    print(f"saved: {path.relative_to(REPO_ROOT)}")
    return 0


if __name__ == "__main__":
    sys.exit(main())
