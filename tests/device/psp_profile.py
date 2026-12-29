"""Where PPSSPP spends its time on a console, and A/B of test builds at fixed clocks
(emulator-code-tuning 2.1).

  info                         what the console has: GPU trace events, clocks, save states (counted)
  run --builds A,B,A           each build opens the same game and state and is measured

One measured run gives: frames shown per second, the CPU of every thread, the CPU and GPU clocks
seen during the window, and the time each hardware slot of the GPU was busy, from the kernel's
gpu_scheduler trace events (each scheduler run has a start event and an end event with the same
fence). On the Mali-G31 the two slots of PanVK are the fragment jobs and the vertex/tiler jobs; on
the Mali-400, PP and GP. That tells a vertex limit from a pixel limit.

The clocks are fixed by a temporary profile in the card's power.conf (the original goes back at the
end, whatever happens). No game name, path or disc id is printed or kept: games are positions.

usage: .venv/bin/python tests/device/psp_profile.py run --console r36s --game 1 --builds base,p4,base
"""
from __future__ import annotations

import argparse
import json
import hashlib
import re
import subprocess
import sys
import time
from pathlib import Path

REPO_ROOT = Path(__file__).resolve().parents[2]
sys.path.insert(0, str(REPO_ROOT / "src"))

from lume_tool import ppsspp_bench as pb  # noqa: E402
from lume_tool.dev import DevError, run_capture, ssh_argv  # noqa: E402
from lume_tool.dev_game import ready_command  # noqa: E402
from lume_tool.push import cable_host  # noqa: E402

CARD = "/storage/system/lume"
POWER_CONF = f"{CARD}/power.conf"
POWER_SAVE = f"{CARD}/power.conf.psp-profile-save"
CLOCKS = {   # the points every earlier PSP measurement used (docs/tuning)
    "r36s": "min=1200000 max=1200000 gpu_min=400000000 gpu_max=400000000",
    "ga36": "min=1200000 max=1200000 gpu_min=408000000 gpu_max=408000000",
}
STATES = "/storage/saves/psp/ppsspp/PSP/PPSSPP_STATE"
STATE_COPY = "/storage/.psp-profile"    # copies of save states: the player's files are only read

INFO = r"""echo "board $(cat /etc/lume/board)"
uname -r
ls /sys/class/devfreq/
for d in /sys/class/devfreq/*gpu*; do echo "gpu $(cat $d/cur_freq) of: $(cat $d/available_frequencies)"; done
echo "cpu $(cat /sys/devices/system/cpu/cpu0/cpufreq/scaling_available_frequencies)"
T=/sys/kernel/tracing; [ -d $T/events ] || mount -t tracefs tracefs $T 2>&1
ls $T/events | grep -i -E 'gpu|drm|dma_fence|sched$|devfreq'
ls $T/events/gpu_scheduler 2>/dev/null
cat $T/events/gpu_scheduler/*/format 2>/dev/null | grep -E '^name|print fmt'
free -m; df -h /run / /storage | cut -c1-90
echo "states $(ls @STATES@/*.ppst 2>/dev/null | wc -l)"
ls -l @STATES@ 2>/dev/null | awk '{print $5}'
which perf simpleperf gdb strace
cat /proc/sys/kernel/perf_event_paranoid
zcat /proc/config.gz 2>/dev/null | grep -E 'PERF_EVENTS|KPROBES=|UPROBE|FTRACE='
grep -v '^#' /usr/share/lume/power/$(cat /etc/lume/board).conf
ls -l /usr/lib/ppsspp-standalone/ /run/ppsspp-builds 2>/dev/null
for p in $(pidof retroarch PPSSPPSDL lume-ui framecost); do
  echo "$(cat /proc/$p/comm) pid $p age $(( $(cut -d. -f1 /proc/uptime) - $(cut -d' ' -f22 /proc/$p/stat) / 100 )) s"
done
true
""".replace("@STATES@", STATES)

def power_on_command(console: str) -> str:
    return (f"[ -f {POWER_SAVE} ] || [ -f {POWER_SAVE}.absent ] || "
            f"{{ if [ -f {POWER_CONF} ]; then cp -p {POWER_CONF} {POWER_SAVE}; "
            f"else : > {POWER_SAVE}.absent; fi; }}; "
            f"{{ grep -v -E '^(class|performance_system|overclock_system) psp ' {POWER_CONF} 2>/dev/null; "
            f"echo 'profile pspbench governor=performance {CLOCKS[console]}'; "
            "echo 'class psp pspbench'; echo 'overclock_system psp off'; "
            "echo 'performance_system psp off'; } "
            f"> {POWER_CONF}.tmp; mv -f {POWER_CONF}.tmp {POWER_CONF}; "
            "lume-power reload >/dev/null; echo applied")


POWER_OFF = (f"if [ -f {POWER_SAVE} ]; then mv -f {POWER_SAVE} {POWER_CONF}; "
             f"elif [ -f {POWER_SAVE}.absent ]; then rm -f {POWER_CONF} {POWER_SAVE}.absent; fi; "
             "lume-power reload >/dev/null; sync; echo restored")

# One window: a sample, the GPU trace for a few seconds in the middle, a sample. The trace goes to
# the kernel's RAM buffer and is read once, after the second sample, so reading it costs nothing
# inside the window.
TRACE = "/sys/kernel/tracing"


def trace_start(events: list[str]) -> str:
    on = "".join(f"echo 1 > {TRACE}/events/gpu_scheduler/{e}/enable; " for e in events)
    return (f"[ -d {TRACE}/events ] || mount -t tracefs tracefs {TRACE}; "
            f"echo 0 > {TRACE}/tracing_on; echo mono > {TRACE}/trace_clock; "
            f"echo 4096 > {TRACE}/buffer_size_kb; : > {TRACE}/trace; {on}"
            f"echo 1 > {TRACE}/tracing_on; echo on")


TRACE_STOP = (f"echo 0 > {TRACE}/tracing_on; cat {TRACE}/trace; "
              f"echo 0 > {TRACE}/events/gpu_scheduler/enable; : > {TRACE}/trace; "
              f"echo 1408 > {TRACE}/buffer_size_kb; echo local > {TRACE}/trace_clock; "
              f"echo 1 > {TRACE}/tracing_on")

RUN_EVENT = re.compile(r"\s(\d+\.\d+): drm_(?:sched_job_run|run_job): .*?fence[=:]\s*(\d+):(\d+)")
END_EVENT = re.compile(r"\s(\d+\.\d+): drm_sched_(?:job_done|process_job): .*?fence[=:]\s*(\d+):(\d+)")


def slot_times(trace: str) -> dict[str, dict]:
    """fence context -> busy seconds, jobs and the span, from the start and end of each job.
    A slot runs one job at a time, so a job starts when it is run or when the one before it in the
    same slot ends, whichever is later."""
    starts: dict[tuple[str, str], float] = {}
    out: dict[str, dict] = {}
    last_end: dict[str, float] = {}
    for line in trace.splitlines():
        m = RUN_EVENT.search(line)
        if m:
            starts[(m[2], m[3])] = float(m[1])
            continue
        m = END_EVENT.search(line)
        if m and (m[2], m[3]) in starts:
            t0, t1, ctx = starts.pop((m[2], m[3])), float(m[1]), m[2]
            s = out.setdefault(ctx, {"busy": 0.0, "jobs": 0, "first": t0, "last": t1})
            s["busy"] += t1 - max(t0, last_end.get(ctx, 0.0))
            s["jobs"] += 1
            s["last"] = last_end[ctx] = t1
    return out


def threads_between(a: dict, b: dict) -> dict[str, float]:
    dt = b["uptime"] - a["uptime"]
    t = {n: (b["threads"][n] - a["threads"].get(n, 0)) * 100 / (pb.CLK_TCK * dt) for n in b["threads"]}
    return {n: round(v, 1) for n, v in sorted(t.items(), key=lambda kv: -kv[1]) if v >= 0.5}


VARIANT = "/run/lume-psp-variant"       # a number a test build reads at its start: --builds TAG:0x3


def put(host: str, file: Path, tag: str) -> None:
    """Copies a test binary to the console's RAM, next to a copy of the image's own binary, which
    every run links back at its end."""
    if not pb.BUILD_RE.fullmatch(tag or "") or tag == "image":
        raise SystemExit("put needs --file and --to TAG")
    d = pb.BUILDS_DIR
    run_capture(host, f"mkdir -p {d} && {{ [ -f {d}/PPSSPPSDL.image ] || "
                      f"cp {pb.APP_DIR}/PPSSPPSDL {d}/PPSSPPSDL.image; }}")
    data = file.read_bytes()
    r = subprocess.run(ssh_argv(host, f"cat > {d}/PPSSPPSDL.{tag} && chmod 755 {d}/PPSSPPSDL.{tag} && "
                                      f"sha256sum {d}/PPSSPPSDL.{tag}"), input=data, capture_output=True)
    if r.returncode or r.stdout.decode().split()[0] != hashlib.sha256(data).hexdigest():
        raise SystemExit(f"the copy failed: {r.stderr.decode()}")
    print(f"{tag}: {len(data)} bytes, sha256 checked")


def sample_cpu(host: str, sampler: Path, dest: Path, seconds: int = 8, hz: int = 997) -> str:
    """Samples the program counter of every thread of the app; the text stays in `dest`."""
    r = subprocess.run(ssh_argv(host, "cat > /run/psp-sampler && chmod 755 /run/psp-sampler"),
                       input=sampler.read_bytes(), capture_output=True)
    if r.returncode:
        raise DevError("the sampler was not copied")
    text = run_capture(host, f"/run/psp-sampler $(pidof PPSSPPSDL | cut -d' ' -f1) {seconds} {hz}; rm -f /run/psp-sampler")
    dest.write_text(text)
    return str(dest)


RECORD_FLAG = "/run/lume-psp-record"     # a test build records one GE frame when it exists
DUMPS = "/storage/saves/psp/ppsspp/PSP/SYSTEM/DUMP"
DUMPS_INFO = (f"date; find /storage/saves/psp -name '*.ppdmp' -exec stat -c '%y %s %U' {{}} \\; ; "
              f"ls -ld {DUMPS} {STATE_COPY}/* /run/lume-psp-* 2>&1 | cut -c1-120; "
              "mount | grep -E ' /storage' | cut -c1-150; true")
LIST_DUMPS = "find /storage/saves/psp -name '*.ppdmp' 2>/dev/null; true"


def record(host: str, tag: str) -> str:
    """One recorded GE frame, moved out of the player's folder. Replayed, the picture stands still,
    so two builds can be compared dot by dot. Found by name: the card's times may be off."""
    before = set(run_capture(host, LIST_DUMPS).splitlines())
    run_capture(host, f"mkdir -p {STATE_COPY}; : > {RECORD_FLAG}; chmod 644 {RECORD_FLAG}")
    new: list[str] = []
    for _ in range(60):     # PPSSPP compresses it at the highest level: a minute on the GA36
        time.sleep(3)
        new = [p for p in run_capture(host, LIST_DUMPS).splitlines() if p not in before]
        if new:
            break
    run_capture(host, f"rm -f {RECORD_FLAG}")
    if not new:
        raise DevError(f"no frame was recorded ({len(before)} older ones there)")
    time.sleep(4)
    return run_capture(host, f"mv '{new[0]}' {STATE_COPY}/{tag}.ppdmp && {{ rmdir {DUMPS} 2>/dev/null; "
                             f"ls -l {STATE_COPY}/{tag}.ppdmp | awk '{{print $5}}'; }}")


def adopt(host: str, tag: str) -> None:
    """Without `tag`.ppdmp: the newest recording since the state copies were made takes its place, the other
    ones since then go away (runs that did not wait for them). Older ones are the player's."""
    print("recordings:", run_capture(host, f"""if [ ! -f {STATE_COPY}/{tag}.ppdmp ]; then
  n=$(find {DUMPS} -name '*.ppdmp' -newer {STATE_COPY}/s1.ppst -exec ls -t {{}} + 2>/dev/null | head -n 1)
  [ -n "$n" ] && mv "$n" {STATE_COPY}/{tag}.ppdmp
fi
find {DUMPS} -name '*.ppdmp' -newer {STATE_COPY}/s1.ppst -exec rm -f {{}} + 2>/dev/null
rmdir {DUMPS} 2>/dev/null
ls -l {STATE_COPY}/{tag}.ppdmp | awk '{{print $5}}'""").strip(), flush=True)


def replay_command(tag: str) -> str:
    """The bench's copy of ppsspp-run opens a recorded frame in place of the game. The file is
    written in place: it is bind-mounted, and a new inode would not be seen."""
    return (f"sed 's|^set -- ./PPSSPPSDL --fullscreen .*|set -- ./PPSSPPSDL --fullscreen {STATE_COPY}/{tag}.ppdmp|' "
            f"{pb.RUN_OVERLAY} > {pb.RUN_OVERLAY}.r && cat {pb.RUN_OVERLAY}.r > {pb.RUN_OVERLAY} && "
            f"rm -f {pb.RUN_OVERLAY}.r && grep -q '{tag}.ppdmp' {pb.RUN_SCRIPT} && chmod 644 {STATE_COPY}/{tag}.ppdmp")


PERF_LOG = "/run/lume-psp-perf.log"     # written by a test build with the counters patch
UNDERRUNS = "grep -c 'underrun occurred' /var/log/frontend.log; true"   # the sound card ran dry (alsa-lib)


def main(argv: list[str] | None = None) -> int:
    ap = argparse.ArgumentParser(description=__doc__.split("\n")[0])
    ap.add_argument("action", choices=("info", "dumps", "states", "copy-state", "put", "run", "clean"))
    ap.add_argument("--name", help="copy-state: the file in PPSSPP's state folder")
    ap.add_argument("--to", help="copy-state: the neutral tag of the copy")
    ap.add_argument("--console", choices=("ga36", "r36s"), required=True)
    ap.add_argument("--file", help="put: the binary on the PC")
    ap.add_argument("--game", type=int, default=1, help="position in the launcher")
    ap.add_argument("--builds", default="", help="tags in /run/ppsspp-builds, in the order to run")
    ap.add_argument("--put", action="append", default=[], metavar="TAG=FILE",
                    help="run: copy a test binary first, in the same turn")
    ap.add_argument("--warmup", type=float, default=30)
    ap.add_argument("--window", type=float, default=30)
    ap.add_argument("--state-file", default=None, help="a save state copy on the console")
    ap.add_argument("--free-clocks", action="store_true", help="keep the image's power profile")
    ap.add_argument("--set", action="append", default=[])
    ap.add_argument("--sampler", help="run: the program counter sampler of this board, a file on the PC")
    ap.add_argument("--shots", type=int, default=0)
    ap.add_argument("--record", help="run: record one GE frame of the first build under this tag")
    ap.add_argument("--dump", help="run: replay the recorded frame of this tag in place of the game")
    args = ap.parse_args(argv)
    host = cable_host(args.console)
    if args.action == "info":
        print(run_capture(host, INFO))
        print("launcher:", run_capture(host, ready_command()).strip())
        return 0
    if args.action == "dumps":      # the frame recordings: time, size and owner, no name
        print(run_capture(host, DUMPS_INFO))
        return 0
    if args.action == "states":     # on the screen only: the names carry disc ids
        print(run_capture(host, f"ls -l {STATES}; ls -l {STATE_COPY} 2>/dev/null; true"))
        return 0
    if args.action == "copy-state":
        if not re.fullmatch(r"[A-Za-z0-9_.]+\.ppst", args.name or "") or not re.fullmatch(r"[a-z0-9-]+", args.to or ""):
            ap.error("copy-state needs --name FILE.ppst --to TAG")
        print(run_capture(host, f"mkdir -p {STATE_COPY} && cp {STATES}/{args.name} {STATE_COPY}/{args.to}.ppst && "
                                f"sync && cmp {STATES}/{args.name} {STATE_COPY}/{args.to}.ppst && echo copied"))
        return 0
    if args.action == "put":
        put(host, Path(args.file), args.to)
        return 0
    if args.action == "clean":      # the image's own binary comes back with the next boot
        print(run_capture(host, f"rm -rf {STATE_COPY}; rm -f {PERF_LOG} {VARIANT}; "
                                f"cd {pb.BUILDS_DIR} 2>/dev/null && for f in PPSSPPSDL.*; do "
                                f"[ $f = PPSSPPSDL.image ] || rm -f $f; done; sync; echo removed"))
        return 0

    for item in args.put:
        tag, _, file = item.partition("=")
        put(host, Path(file), tag)
    backend = {"r36s": "vulkan", "ga36": "gl"}[args.console]
    builds: list[str | None] = [b for b in args.builds.split(",") if b] or [None]
    out = REPO_ROOT / "cache" / "bench"
    out.mkdir(parents=True, exist_ok=True)
    stamp = time.strftime("%Y%m%d-%H%M%S")
    path = out / f"psp-profile-{args.console}-{stamp}.json"
    results = []
    run_capture(host, f"[ -f '{pb.BACKUP}' ] || cp '{pb.INI}' '{pb.BACKUP}'")
    try:
        if not args.free_clocks:
            run_capture(host, power_on_command(args.console))
        run_capture(host, pb.keep_backend_command(args.state_file))
        if args.dump and not args.record:
            adopt(host, args.dump)
        for i, build in enumerate(builds):
            if args.dump and i == (1 if args.record else 0):    # recorded by the first build
                run_capture(host, replay_command(args.dump))
            tag, _, variant = (build or "").partition(":")
            run_capture(host, f"echo '{int(variant or '0', 0)}' > {VARIANT}; chmod 644 {VARIANT}")
            m = pb.run_one(host, args.game, backend, args.warmup, 1, out / "open-psp.toml", tag or None,
                           extra=pb.parse_sets(args.set))
            if not m.get("alive"):
                results.append({"build": build, "result": m})
                print(f"{build}: {m.get('error', 'the app ended')}", flush=True)
                continue
            events = [e for e in run_capture(host, f"ls {TRACE}/events/gpu_scheduler 2>/dev/null; true").split()
                      if e in ("drm_sched_job_run", "drm_sched_job_done", "drm_run_job", "drm_sched_process_job")]
            run_capture(host, f": > {PERF_LOG}; chmod 666 {PERF_LOG}; true")
            late = int(run_capture(host, UNDERRUNS))
            a = pb.parse_sample(run_capture(host, pb.SAMPLE_COMMAND))
            time.sleep(args.window)
            b = pb.parse_sample(run_capture(host, pb.SAMPLE_COMMAND))
            r = pb.measure(a, b)
            r["underruns"] = int(run_capture(host, UNDERRUNS)) - late
            r["threads"] = threads_between(a, b) if b.get("alive") else {}
            r["perf"] = run_capture(host, f"tail -n 40 {PERF_LOG} 2>/dev/null; true").splitlines()
            if events:
                run_capture(host, trace_start(events))
                time.sleep(4)
                r["slots"] = {c: {"busy_pct": round(100 * s["busy"] / max(s["last"] - s["first"], 1e-9), 1),
                                  "jobs_s": round(s["jobs"] / max(s["last"] - s["first"], 1e-9), 1)}
                              for c, s in slot_times(run_capture(host, TRACE_STOP)).items() if s["jobs"] > 8}
            if args.sampler:
                r["samples"] = sample_cpu(host, Path(args.sampler), path.with_name(f"{path.stem}-{i + 1}.prof"))
            if args.shots:
                r["shots"] = pb.take_shots(host, out / "shots" / f"{path.stem}-{i + 1}", args.shots, 2)
            if args.record and i == 0:
                print("recorded bytes:", record(host, args.record).strip(), flush=True)
            results.append({"build": build, "result": r})
            print(f"{build}: {r['fps']} fps, {r['underruns']} underruns, cpu {r['cpu_khz']}, gpu {r['gpu_hz']}, threads {r['threads']}, "
                  f"slots {r.get('slots')}", flush=True)
            if not args.free_clocks and (f"max={r['cpu_khz']} " not in CLOCKS[args.console]
                                         or not CLOCKS[args.console].endswith(f"={r['gpu_hz']}")):
                print("    NOT VALID: the clocks were not the fixed ones", flush=True)
            for line in r["perf"][-3:]:
                print("   ", line)
            path.write_text(json.dumps({"console": args.console, "game": args.game, "clocks":
                                        "free" if args.free_clocks else CLOCKS[args.console],
                                        "set": args.set, "results": results}, indent=2) + "\n")
    except DevError as e:
        print(f"error: {e}", file=sys.stderr)
        return 1
    finally:
        pb._close_app(host)
        run_capture(host, pb.RESTORE_BACKEND_COMMAND)
        run_capture(host, f"mv -f '{pb.BACKUP}' '{pb.INI}' && sync")
        if builds[0] is not None:
            run_capture(host, f"rm -f {VARIANT}; if [ -x {pb.BUILDS_DIR}/PPSSPPSDL.image ]; then "
                              + pb.select_build_command("image") + "; fi")
        if not args.free_clocks:
            print(run_capture(host, POWER_OFF).strip())
    print(f"saved: {path}")
    return 0


if __name__ == "__main__":
    sys.exit(main())
