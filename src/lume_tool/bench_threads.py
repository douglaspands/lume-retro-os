"""`lume bench threads`: where the CPU time of a game goes, per core and per thread (lume-gpu 5.14).

D16 ("usar todos os núcleos") starts with two facts per console: how busy each of the four cores
is while a game runs, and which threads of the game take that time. The command samples, on the
console on the cable, `/proc/stat` (per core) and `/proc/<pid>/task/*/stat` (per thread of the
game) twice, `--seconds` apart, while the game runs, and turns the two samples into a record
without game names (`bench_formats.check_no_names`): core loads in percent, and per thread its
name (the kernel `comm`, cleaned), its share of one core and the core it last ran on.

The game process is found by name (`GAME_PROCESSES`: RetroArch, PPSSPP; `--pid` overrides). The
command line of the process is never read (it carries the ROM path). Thread names are the ones
the programs give their threads; anything outside `[A-Za-z0-9 ._:/-]` is replaced by `_`.

THREAD_OPTIONS is the inventory of the thread options the heavy cores and PPSSPP already have
(read in the sources pinned in aports/, 2026-12-06) and what the Lume ships for each; it is
rendered into docs/benchmark/threads.md by `lume bench threads --inventory`.
"""
from __future__ import annotations

import json
import re
import sys
import time
from dataclasses import dataclass, field
from pathlib import Path

from lume_tool import bench_formats as bf
from lume_tool.tuning import GAME_PID

GAME_PROCESSES = ("retroarch", "PPSSPPSDL")
MARK = "@@lume-threads"


# ---------------------------------------------------------------------------------------------
# Inventory of the thread options (5.14)


@dataclass(frozen=True)
class ThreadOption:
    core: str            # catalog id, "ppsspp" or "retroarch"
    key: str             # core option key, ini key ([Section] Key) or retroarch.cfg key
    what: str            # what the extra thread does
    values: str          # accepted values
    upstream_default: str
    lume: str            # what the Lume ships ("upstream default" when it sets nothing)
    built: str           # whether the build compiles it in, and on which console
    source: str          # where it was read


THREAD_OPTIONS: tuple[ThreadOption, ...] = (
    ThreadOption(
        "retroarch", "video_threaded", "video driver on its own thread (frame upload and swap "
        "off the core's thread)", "true/false", "false",
        "true on both consoles (retroarch-ga36.cfg, retroarch-r36s.cfg)", "always", "RetroArch 1.22.2 configuration"),
    ThreadOption(
        "retroarch", "audio_driver", "alsathread: audio delivery on its own thread",
        "alsa/alsathread/...", "alsa", "alsathread (retroarch-lume.cfg)", "always",
        "RetroArch 1.22.2 configuration; game-experience-tuning 7.6"),
    ThreadOption(
        "pcsx_rearmed", "pcsx_rearmed_gpu_thread_rendering", "PS1 GPU commands on a second "
        "thread", "auto/disabled/enabled", "auto (on with 2 or more cores)", "upstream default",
        "both consoles", "frontend/libretro_core_options.h (7b0e8f8)"),
    ThreadOption(
        "pcsx_rearmed", "pcsx_rearmed_spu_thread", "PS1 sound (SPU) on another thread",
        "disabled/enabled", "disabled", "upstream default (off)",
        "both consoles (USE_ASYNC_SPU ?= 1 in Makefile.libretro)",
        "frontend/libretro_core_options.h (7b0e8f8)"),
    ThreadOption(
        "pcsx_rearmed", "pcsx_rearmed_drc_thread", "the dynarec's block compiler on another "
        "thread", "auto/disabled/enabled", "auto", "upstream default",
        "both consoles (NDRC_THREAD ?= 1; not with lightrec)",
        "frontend/libretro_core_options.h (7b0e8f8)"),
    ThreadOption(
        "mupen64plus_next", "mupen64plus-ThreadedRenderer", "GLideN64 renderer on its own "
        "thread (more input lag)", "True/False", "False",
        "True (factory Mupen64Plus-Next.opt)", "both consoles (GLideN64)",
        "libretro/libretro_core_options.h (8623e49)"),
    ThreadOption(
        "mupen64plus_next", "mupen64plus-angrylion-multithread", "software RDP (angrylion) "
        "split over worker threads", "all threads/1..N", "all threads", "upstream default",
        "both consoles, only with the angrylion plugin",
        "libretro/libretro_core_options.h (8623e49)"),
    ThreadOption(
        "mupen64plus_next", "mupen64plus-parallel-rdp-synchronous", "ParaLLEl-RDP: the CPU "
        "waits for the GPU at full sync (off = CPU and GPU overlap)", "True/False", "True",
        "upstream default", "only with HAVE_PARALLEL_RDP (Vulkan): not in the console builds",
        "libretro/libretro_core_options.h (8623e49)"),
    ThreadOption(
        "parallel_n64", "parallel-n64-angrylion-multithread", "software RDP (angrylion) "
        "split over worker threads", "off/all threads/1..N", "see the source (fork option)",
        "upstream default", "both consoles, only with the angrylion plugin",
        "libretro/libretro_core_options.h (cb83dd0)"),
    ThreadOption(
        "parallel_n64", "parallel-n64-parallel-rdp-synchronous", "ParaLLEl-RDP: the CPU waits "
        "for the GPU at full sync", "disabled/enabled", "enabled", "upstream default",
        "only with ParaLLEl-RDP (Vulkan): candidate on the R36S (4.15)",
        "libretro/libretro_core_options.h (cb83dd0)"),
    ThreadOption(
        "ppsspp", "[CPU] SeparateSASThread", "PSP sound mixing (SAS) on its own thread",
        "True/False", "True with more than one core", "upstream default", "both consoles",
        "Core/Config.cpp (v1.20.4)"),
    ThreadOption(
        "ppsspp", "[Graphics] MultiThreading", "render commands recorded and submitted on a "
        "render thread", "True/False", "True", "upstream default", "both consoles",
        "Core/Config.cpp (v1.20.4)"),
    ThreadOption(
        "fbneo", "(none)", "no thread option: the emulation runs on the core's thread",
        "-", "-", "-", "-", "libretro core options (77016b4): nothing about threads"),
    ThreadOption(
        "mame2003_plus", "(none)", "no thread option: the emulation runs on the core's thread",
        "-", "-", "-", "-", "libretro core options (2a60eda): nothing about threads"),
)


def inventory_markdown() -> str:
    """docs/benchmark/threads.md: the inventory table (no game names)."""
    lines = [
        "# Threads dos cores pesados e do PPSSPP (lume-gpu 5.14, D16)",
        "",
        "Gerado por `lume bench threads --inventory` a partir de `THREAD_OPTIONS`",
        "(`src/lume_tool/bench_threads.py`), lido nos fontes fixados em `aports/` em 2026-12-06.",
        "A carga por núcleo e por thread durante um trecho vem de `lume bench threads` no aparelho;",
        "o que entra ou não por sistema é decidido na 5.15, pelo portão da 5.10.",
        "",
        "| Core | Opção | O que vai para outra thread | Valores | Padrão upstream | No Lume "
        "| No build | Fonte |",
        "|---|---|---|---|---|---|---|---|",
    ]
    for o in THREAD_OPTIONS:
        cells = (o.core, f"`{o.key}`" if not o.key.startswith("(") else o.key, o.what,
                 o.values, o.upstream_default, o.lume, o.built, o.source)
        lines.append("| " + " | ".join(c.replace("|", "/") for c in cells) + " |")
    lines += [
        "",
        "Notas:",
        "",
        "- O arcade (`fbneo`, `mame2003_plus`, `fbalpha2012`) não tem opção de thread: o que",
        "  sobra para outros núcleos é o vídeo e o som do RetroArch (já ligados); dividir a",
        "  emulação é a P-131 (5.9).",
        "- O `pcsx_rearmed` usa as duas: o `video_threaded` do RetroArch (psp-n64-portmaster 10.6) e",
        "  a thread de desenho própria (`gpu_thread_rendering`).",
        "- A ParaLLEl-RDP precisa de Vulkan: só conta no R36S, com o PanVK (4.15).",
        "",
    ]
    return "\n".join(lines)


# ---------------------------------------------------------------------------------------------
# Sampling on the console


def sample_script(seconds: float, pid: int | None = None) -> str:
    """POSIX shell for the console: two samples of /proc/stat and of every thread of the game
    process, `seconds` apart. Reads only /proc; prints MARK-delimited blocks."""
    find = (f"pid={int(pid)}" if pid is not None else
            GAME_PID + "pid=$(game_pid " + " ".join(GAME_PROCESSES) + ")")
    s = float(seconds)
    return (
        f"{find}\n"
        f'[ -n "$pid" ] && [ -d /proc/$pid ] || {{ echo "{MARK} nogame"; exit 0; }}\n'
        "snap() {\n"
        f'  echo "{MARK} sample $1 $(cut -d" " -f1 /proc/uptime)"\n'
        "  grep '^cpu' /proc/stat\n"
        f'  echo "{MARK} tasks"\n'
        "  for t in /proc/$pid/task/*/stat; do cat \"$t\" 2>/dev/null; done\n"
        "}\n"
        "snap 0\n"
        f"sleep {s:g}\n"
        "snap 1\n"
        f'echo "{MARK} end"\n'
    )


@dataclass
class Sample:
    uptime: float
    cpus: dict[str, tuple[int, int]] = field(default_factory=dict)  # name -> (busy, total)
    tasks: dict[int, tuple[str, int, int]] = field(default_factory=dict)  # tid -> (comm, ticks, cpu)


_NAME_OK = re.compile(r"[^A-Za-z0-9 ._:/-]")


def clean_name(comm: str) -> str:
    return _NAME_OK.sub("_", comm)[:15] or "_"


def parse_cpu_line(line: str) -> tuple[str, tuple[int, int]] | None:
    parts = line.split()
    if not parts or not parts[0].startswith("cpu"):
        return None
    nums = [int(x) for x in parts[1:] if x.isdigit()]
    if len(nums) < 4:
        return None
    idle = nums[3] + (nums[4] if len(nums) > 4 else 0)  # idle + iowait
    total = sum(nums[:8])  # user nice system idle iowait irq softirq steal (no guest: in user)
    return parts[0], (total - idle, total)


def parse_task_stat(line: str) -> tuple[int, str, int, int] | None:
    """(tid, comm, utime+stime, last cpu) of one /proc/<pid>/task/<tid>/stat line. The comm is
    between the first '(' and the LAST ')': it may hold spaces and parentheses."""
    a, b = line.find("("), line.rfind(")")
    if a < 0 or b < a:
        return None
    try:
        tid = int(line[:a].strip())
    except ValueError:
        return None
    rest = line[b + 1:].split()
    # rest[0] is field 3 (state): utime is field 14, stime 15, processor 39
    if len(rest) < 37:
        return None
    try:
        ticks = int(rest[11]) + int(rest[12])
        cpu = int(rest[36])
    except ValueError:
        return None
    return tid, line[a + 1:b], ticks, cpu


def parse_samples(text: str) -> list[Sample]:
    out: list[Sample] = []
    cur: Sample | None = None
    in_tasks = False
    for line in text.splitlines():
        if line.startswith(MARK):
            words = line.split()
            if len(words) > 1 and words[1] == "nogame":
                raise ThreadsError("no game running on the console (retroarch or PPSSPPSDL)")
            if len(words) > 3 and words[1] == "sample":
                cur = Sample(float(words[3]))
                out.append(cur)
                in_tasks = False
            elif len(words) > 1 and words[1] == "tasks":
                in_tasks = True
            continue
        if cur is None:
            continue
        if in_tasks:
            t = parse_task_stat(line)
            if t:
                cur.tasks[t[0]] = (t[1], t[2], t[3])
        else:
            c = parse_cpu_line(line)
            if c:
                cur.cpus[c[0]] = c[1]
    return out


class ThreadsError(RuntimeError):
    pass


# ---------------------------------------------------------------------------------------------
# Analysis


@dataclass
class ThreadLoad:
    name: str
    pct: float      # share of ONE core, 0..100
    cpu: int        # core it last ran on
    state: str      # "running" (in both samples) or "ended" (gone before the second one)


@dataclass
class Result:
    seconds: float
    cores: list[float]          # load of each core, 0..100, in cpu0..cpuN order
    threads: list[ThreadLoad]


def analyse(a: Sample, b: Sample) -> Result:
    names = sorted((n for n in a.cpus if n != "cpu" and n in b.cpus), key=lambda n: int(n[3:]))
    if not names:
        raise ThreadsError("no per-core lines in /proc/stat")
    cores = []
    for n in names:
        busy = b.cpus[n][0] - a.cpus[n][0]
        total = b.cpus[n][1] - a.cpus[n][1]
        cores.append(round(100.0 * busy / total, 1) if total > 0 else 0.0)
    if "cpu" in a.cpus and "cpu" in b.cpus:
        per_core = (b.cpus["cpu"][1] - a.cpus["cpu"][1]) / len(names)
    else:
        per_core = sum(b.cpus[n][1] - a.cpus[n][1] for n in names) / len(names)
    threads: list[ThreadLoad] = []
    for tid, (comm, ticks0, cpu0) in a.tasks.items():
        if tid in b.tasks:
            _, ticks1, cpu1 = b.tasks[tid]
            pct = 100.0 * (ticks1 - ticks0) / per_core if per_core > 0 else 0.0
            threads.append(ThreadLoad(clean_name(comm), round(max(pct, 0.0), 1), cpu1, "running"))
        else:
            threads.append(ThreadLoad(clean_name(comm), 0.0, cpu0, "ended"))
    threads.sort(key=lambda t: (-t.pct, t.name))
    return Result(round(b.uptime - a.uptime, 2), cores, threads)


def build_record(console: str, res: Result) -> dict:
    rec = {
        "schema_version": bf.SCHEMA_VERSION,
        "kind": "thread-load",
        "console": console,
        "seconds": res.seconds,
        "cores_pct": res.cores,
        "threads": [{"thread": t.name, "pct_of_one_core": t.pct, "cpu": t.cpu, "state": t.state}
                    for t in res.threads],
    }
    bf.check_no_names(rec, "threads")
    return rec


def format_table(res: Result) -> str:
    lines = ["cores: " + "  ".join(f"cpu{i} {p:5.1f}%" for i, p in enumerate(res.cores)),
             f"{'thread':16} {'% of a core':>11} {'cpu':>4} state"]
    for t in res.threads:
        lines.append(f"{t.name:16} {t.pct:11.1f} {t.cpu:4d} {t.state}")
    return "\n".join(lines)


# ---------------------------------------------------------------------------------------------
# Command


def add_parser(sub) -> None:
    d = sub.add_parser("threads", help="per-core and per-thread CPU load of the running game "
                                       "(D16), or the inventory of the cores' thread options")
    d.add_argument("--host", metavar="ADDR[:PORT]", help="console address (default: the cable)")
    d.add_argument("--console", choices=("ga36", "r36s"), help="expected console")
    d.add_argument("--seconds", type=float, default=10.0, help="sampling window (default 10)")
    d.add_argument("--pid", type=int, help="game process id (default: retroarch or PPSSPPSDL)")
    d.add_argument("--out", type=Path, metavar="DIR",
                   help="where to write the record (default: cache/bench/)")
    d.add_argument("--inventory", action="store_true",
                   help="write docs/benchmark/threads.md (the thread options of the heavy "
                        "cores) instead of sampling the console")


def main_threads(args) -> int:
    from lume_tool import dev
    from lume_tool.paths import REPO_ROOT

    if args.inventory:
        path = REPO_ROOT / "docs" / "benchmark" / "threads.md"
        path.parent.mkdir(parents=True, exist_ok=True)
        path.write_text(inventory_markdown(), encoding="utf-8")
        print(f"inventory: {path}")
        return 0
    if args.seconds <= 0:
        print("error: --seconds must be positive", file=sys.stderr)
        return 2
    try:
        host = args.host or dev.cable_host(args.console)
        console = dev.which_console(host, args.console)
        text = dev.run_capture(host, sample_script(args.seconds, args.pid))
        samples = parse_samples(text)
        if len(samples) < 2:
            raise ThreadsError("the console did not return two samples")
        res = analyse(samples[0], samples[1])
    except (dev.DevError, ThreadsError) as e:
        print(f"error: {e}", file=sys.stderr)
        return 1
    print(format_table(res))
    out_dir = args.out or (REPO_ROOT / "cache" / "bench")
    out_dir.mkdir(parents=True, exist_ok=True)
    path = out_dir / f"threads-{console}-{time.strftime('%Y%m%d-%H%M%S')}.json"
    path.write_text(json.dumps(build_record(console, res), indent=2) + "\n", encoding="utf-8")
    print(f"record: {path}")
    return 0
