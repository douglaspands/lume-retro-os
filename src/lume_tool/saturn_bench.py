"""Measuring plan of the Saturn proofs (saturn-emulator task 1.2): the pure part.

The driver is tests/device/saturn_ab.py; the plans are tests/device/tuning/saturn-*.toml. A plan
is not a tuning_ab plan: its variants change the machine (clock ceiling, disc format) and the
emulator, and the R36S emulator is a program of its own. What already exists is reused: the
sampler, the panel flips, the CPU clock, the ALSA and alsathread sound failures and the lume-logd
rows of lume_tool.tuning, and the per-core and per-thread load of lume_tool.bench_threads.

A value that was not measured is None and is written `-`: never zero, never full speed.

Where each number comes from (one run = the window after the warm-up):

| number             | standalone program (R36S)         | RetroArch core (GA36)              |
|--------------------|-----------------------------------|------------------------------------|
| game speed         | `fps` of the stats lines over     | core fps of lume-logd over nominal |
|                    | target_fps(std, panel)            | (tuning.aggregate)                 |
| frames of the game | mean `vdp1` of the stats lines    | the same, if the core prints them  |
| frames rendered    | mean `fps - skip`                 | the same, if the core prints them  |
| frames shown       | drm-page-flips of the process     | the same                           |
| sound failures     | growth of `under` (stats lines)   | ALSA status and alsathread counter |
| CPU clock          | cpufreq time_in_state             | the same                           |
| GPU clock          | devfreq cur_freq, once a second   | the same                           |
| clock ceilings     | scaling_max_freq, devfreq max_freq, once a second (checks the condition)  |
| temperature        | hottest zone of lume-logd         | the same                           |
| CPU per core       | /proc/stat at both ends           | the same                           |
| CPU per thread     | /proc/<pid>/task/*/stat           | the same                           |

THE STATS LINE. Neither emulator prints its counters (the standalone one only draws them on the
screen), so the build of the proof has to print, once a second, to stderr:

    LUME-SATURN-STATS fps=<n> std=<50|60> vdp1=<n> skip=<n> under=<n>

`fps` emulated frames of that second, `vdp1` frames the game drew, `skip` frames the emulator
did not render, `under` sound callbacks that ran short since the start (the standalone program
hides them from ALSA: its callback always fills the period). A missing field is "not measured";
a line without `fps` is not counted. The line is read from the frontend log, and only the line
itself leaves the console (the log has game names).
"""
from __future__ import annotations

import json
import re
import shlex
import tomllib
from dataclasses import asdict, dataclass, replace
from pathlib import Path

from lume_tool import bench_threads, scripts, tuning
from lume_tool.tuning import TuningError

CONSOLES = ("r36s", "ga36")
PROCESSES = ("yabasanshiro", "retroarch")
SYSTEM = "saturn"
DISCS = ("chd", "cue")
STATS_TAG = "LUME-SATURN-STATS"
STATS_FIELDS = ("fps", "std", "vdp1", "skip", "under")
STATS_COVERAGE = 0.75                 # least stats lines per second of window
GATE_SPEED = 0.80                     # D1: the R36S goes on with most games above it
FRONTEND_LOG = "/var/log/frontend.log"

# the ceiling each console must show: (resource, without overclock, with it); D9
CEILINGS = {"r36s": ("gpu", 480_000_000, 520_000_000), "ga36": ("cpu", 1_200_000, 1_344_000)}

# on the console
CARD = tuning.CARD
POWER_CONF = f"{CARD}/power.conf"
POWER_SAVE = f"{CARD}/power.conf.saturn-save"
ENV_FILE = "/run/lume/bench/saturn.env"
PROBE_DIR = f"{CARD}/saturn-probe"
RUNNER_ID = "saturnprobe"
RUNNER_FILE = f"{tuning.CARD_RUNNERS}/{RUNNER_ID}.toml"
SYSTEM_FILE = f"{CARD}/systems.d/zz-saturn-probe.toml"


# --- plan -------------------------------------------------------------------------------

@dataclass(frozen=True)
class Condition:
    name: str
    disc: str = "chd"
    overclock: bool = False
    frameskip: bool = False
    threads: bool = True
    requires: str = ""                # "threads-switch": the emulator needs one (see plan)


@dataclass(frozen=True)
class Plan:
    console: str
    core: str
    process: str
    base: Condition
    variants: tuple[Condition, ...]
    warmup: int
    measure: int
    program: str = ""                                  # standalone binary
    core_options: tuple = ()                           # (field, key, on, off) of a libretro core
    description: str = ""


def _condition(table: dict, base: Condition, where: str) -> Condition:
    allowed = {"name", "disc", "overclock", "frameskip", "threads", "requires"}
    if not isinstance(table, dict) or set(table) - allowed:
        raise TuningError(f"{where}: fields are {', '.join(sorted(allowed))}")
    changes = dict(table)
    for key in ("overclock", "frameskip", "threads"):
        if key in changes and not isinstance(changes[key], bool):
            raise TuningError(f"{where}: `{key}` is true or false")
    if changes.get("disc", base.disc) not in DISCS:
        raise TuningError(f"{where}: `disc` is one of {', '.join(DISCS)}")
    if changes.get("requires", "") not in ("", "threads-switch"):
        raise TuningError(f"{where}: unknown `requires`")
    if "name" in changes:
        tuning._ident(changes["name"], f"{where} name", tuning.NAME_RE)
    return replace(base, **changes)


def validate_plan(data: dict) -> Plan:
    scripts._walk_forbidden(data, "plan")     # no game, rom, path, content or title keys
    allowed = {"description", "console", "core", "process", "program", "warmup", "measure",
               "base", "variant", "core_options"}
    if set(data) - allowed:
        raise TuningError(f"unknown top-level field(s): {', '.join(sorted(set(data) - allowed))}")
    console, process = data.get("console"), data.get("process")
    if console not in CONSOLES:
        raise TuningError(f"`console` is one of {', '.join(CONSOLES)}")
    if process not in PROCESSES:
        raise TuningError(f"`process` is one of {', '.join(PROCESSES)}")
    core = tuning._ident(data.get("core"), "core", tuning.CORE_RE)
    warmup, measure = data.get("warmup", tuning.WARMUP_S), data.get("measure", tuning.MEASURE_S)
    if not all(isinstance(v, int) and v > 0 for v in (warmup, measure)):
        raise TuningError("`warmup` and `measure` are seconds above zero")
    base = _condition(data.get("base", {}), Condition("base"), "base")
    variants = []
    for i, v in enumerate(data.get("variant", []), 1):
        where = f"variant {i}"
        cond = _condition(v, base, where)
        if "name" not in v or cond.name in {c.name for c in variants} | {"base"}:
            raise TuningError(f"{where}: needs a name of its own")
        if replace(cond, name="base", requires="") == replace(base, requires=""):
            raise TuningError(f"{where}: changes nothing")
        variants.append(cond)
    program = data.get("program", "")
    options = []
    if process == "yabasanshiro":
        if not re.fullmatch(r"/usr/[A-Za-z0-9_./-]+", program):
            raise TuningError("`program` is the installed binary under /usr")
    else:
        for name, t in data.get("core_options", {}).items():
            if name not in ("frameskip", "threads") or set(t) != {"key", "on", "off"}:
                raise TuningError("core_options: frameskip or threads = { key, on, off }")
            tuning._ident(t["key"], "option key", tuning.KEY_RE)
            for side in ("on", "off"):
                tuning._ident(t[side], "option value", tuning.VALUE_RE)
            options.append((name, t["key"], t["on"], t["off"]))
        if {o[0] for o in options} != {"frameskip", "threads"}:
            raise TuningError("a libretro plan maps both frameskip and threads in core_options")
    return Plan(console, core, process, base, tuple(variants), warmup, measure, program,
                tuple(options), data.get("description", ""))


def load_plan(path: str | Path) -> Plan:
    try:
        return validate_plan(tomllib.loads(Path(path).read_text(encoding="utf-8")))
    except (tomllib.TOMLDecodeError, TuningError, scripts.ScriptError, TypeError) as e:
        raise TuningError(f"{path}: {e}") from None


@dataclass(frozen=True)
class Games:
    """The private map (out of git): per disc format, game number -> launcher position, and
    extra program arguments of a game."""
    positions: dict
    args: dict

    def position(self, disc: str, game: int) -> int | None:
        return self.positions.get(disc, {}).get(game)

    def numbers(self) -> list[int]:
        return sorted({g for table in self.positions.values() for g in table})


def load_games(path: Path | None) -> Games:
    if path is None or not path.exists():
        return Games({}, {})
    try:
        data = tomllib.loads(path.read_text(encoding="utf-8"))
    except tomllib.TOMLDecodeError:
        raise TuningError(f"{path.name}: bad TOML") from None    # the text stays private
    positions, args = {}, {}
    for section, table in data.items():
        if section not in (*DISCS, "args") or not isinstance(table, dict):
            raise TuningError(f"{path.name}: sections are {', '.join(DISCS)} and args")
        for number, value in table.items():
            if not number.isdigit() or int(number) < 1:
                raise TuningError(f"{path.name}: [{section}] keys are game numbers")
            if section == "args":
                if not isinstance(value, str):
                    raise TuningError(f"{path.name}: [args] values are strings")
                args[int(number)] = value
            elif isinstance(value, bool) or not isinstance(value, int) or value < 1:
                raise TuningError(f"{path.name}: [{section}] values are positions >= 1")
            else:
                positions.setdefault(section, {})[int(number)] = value
    return Games(positions, args)


def selected(plan: Plan, threads_switch: bool) -> list[Condition]:
    return [v for v in plan.variants if not v.requires or threads_switch]


def format_dry_run(plan: Plan, games: list[int], threads_switch: bool) -> str:
    variants = selected(plan, threads_switch)
    runs = len(games) * (len(variants) + 2)
    lines = [f"console {plan.console}, {plan.core} ({plan.process}): {len(games)} game(s), "
             f"{runs} run(s) of {plan.warmup}+{plan.measure} s, about "
             f"{round(runs * (plan.warmup + plan.measure + tuning.RUN_OVERHEAD_S) / 60)} min"]
    for game in games:
        order = [("A1", plan.base)] + [("B", v) for v in variants] + [("A2", plan.base)]
        lines.append(f"game #{game}")
        lines += [f"   {label} {c.name}: {describe(c)}" for label, c in order]
    for v in plan.variants:
        if v not in variants:
            lines.append(f"skipped: {v.name} (needs {v.requires}; see --threads-switch)")
    return "\n".join(lines)


def describe(c: Condition) -> str:
    return (f"disc {c.disc}, overclock {'on' if c.overclock else 'off'}, frameskip "
            f"{'on' if c.frameskip else 'off'}, threads {'on' if c.threads else 'off'}")


# --- console commands -------------------------------------------------------------------

def core_variant(plan: Plan, c: Condition) -> tuning.Variant:
    """The core options of a condition (libretro); every run sets all of them, A included."""
    opts = tuple((key, on if getattr(c, name) else off)
                 for name, key, on, off in plan.core_options)
    return tuning.Variant(c.name, options=opts)


def env_file_text(c: Condition, game_args: str = "") -> str:
    """What the probe's run.sh sources before it starts the standalone program."""
    return (f"SATURN_FRAMESKIP={int(c.frameskip)}\n"
            f"SATURN_THREADS={int(c.threads)}\n"
            f"SATURN_GAME_ARGS={shlex.quote(game_args)}\n")


def apply_command(plan: Plan, c: Condition, game_args: str = "") -> str:
    """Set the machine and the standalone program for one run. The overclock goes through the
    card's power.conf, as a user would set it: lume-power applies it when the game starts. No
    clock is written by hand (a GPU floor hung the R36S)."""
    line = f"overclock_system {SYSTEM} {'on' if c.overclock else 'off'}"
    cmd = (f"[ -f {POWER_SAVE} ] || [ -f {POWER_SAVE}.absent ] || "
           f"{{ if [ -f {POWER_CONF} ]; then cp -p {POWER_CONF} {POWER_SAVE}; "
           f"else : > {POWER_SAVE}.absent; fi; }}; "
           f"{{ grep -v '^overclock_system {SYSTEM} ' {POWER_CONF} 2>/dev/null; "
           f"echo '{line}'; }} > {POWER_CONF}.tmp; mv -f {POWER_CONF}.tmp {POWER_CONF}; "
           "lume-power reload >/dev/null; ")
    if plan.process == "yabasanshiro":
        cmd += (f"mkdir -p {ENV_FILE.rsplit('/', 1)[0]}; "
                f"printf '%s' {shlex.quote(env_file_text(c, game_args))} > {ENV_FILE}; "
                f"chmod 644 {ENV_FILE}; ")
    return cmd + "echo applied"


RESTORE_COMMAND = (f"if [ -f {POWER_SAVE} ]; then mv -f {POWER_SAVE} {POWER_CONF}; "
                   f"elif [ -f {POWER_SAVE}.absent ]; then rm -f {POWER_CONF} {POWER_SAVE}.absent; "
                   f"fi; lume-power reload >/dev/null; rm -f {ENV_FILE}; echo applied")


def probe_files(plan: Plan) -> dict[str, str]:
    """The experiment files of the card that let the launcher open a Saturn game before there is
    any integration (console path -> text)."""
    system = ('# written by tests/device/saturn_ab.py for the proof; `cleanup` removes it\n'
              "[[system]]\n"
              f'id = "{SYSTEM}"\n'
              'name = "Saturn"\n'
              'abbr = "SAT"\n'
              'extensions = ["chd", "cue"]\n')
    if plan.process == "retroarch":
        return {SYSTEM_FILE: system + f'emulators = [{{ runner = "retroarch", '
                                      f'core = "{plan.core}" }}]\n'}
    run = ("#!/bin/sh\n"
           "# written by tests/device/saturn_ab.py for the proof\n"
           f"[ -f {ENV_FILE} ] && . {ENV_FILE}\n"
           'export SATURN_THREADS="${SATURN_THREADS:-1}"\n'
           "export LUME_SATURN_STATS=1\n"
           "export HOME=/storage/saves/saturn-probe\n"
           'mkdir -p "$HOME"\n'
           "# the program asks SDL for libEGL.so and libGLESv2.so, which Alpine does not have\n"
           "export SDL_VIDEO_EGL_DRIVER=libEGL.so.1 SDL_VIDEO_GL_DRIVER=libGLESv2.so.2\n"
           "skip=\n"
           '[ "${SATURN_FRAMESKIP:-0}" = 1 ] || skip=-nf\n'
           "# shellcheck disable=SC2086\n"
           f'exec {plan.program} -r 3 $skip $SATURN_GAME_ARGS -i "$1"\n')
    runner = ('# written by tests/device/saturn_ab.py for the proof; `cleanup` removes it\n'
              "[runner]\n"
              f'id = "{RUNNER_ID}"\n'
              'kind = "native"\n'
              f'exec = ["/bin/sh", "{PROBE_DIR}/run.sh", "{{rom}}"]\n'
              'quit = "sigterm"\n'
              "timeout = 10\n")
    return {f"{PROBE_DIR}/run.sh": run, RUNNER_FILE: runner,
            SYSTEM_FILE: system + f'emulators = [{{ runner = "{RUNNER_ID}" }}]\n'}


def setup_command(plan: Plan) -> str:
    parts = []
    for path, text in probe_files(plan).items():
        parts.append(f"mkdir -p {path.rsplit('/', 1)[0]}; printf '%s' {shlex.quote(text)} > "
                     f"{path}.tmp; mv -f {path}.tmp {path}; ")
    return "".join(parts) + "sync; echo applied"


CLEANUP_COMMAND = (f"rm -f {SYSTEM_FILE} {RUNNER_FILE}; rm -rf {PROBE_DIR}; sync; echo applied")


# what the sampler of tuning.py does not read; only numbers and thread names are printed
_THREADS = ('echo "{mark} sample {n} $(cut -d" " -f1 /proc/uptime)"; grep "^cpu" /proc/stat; '
            'echo "{mark} tasks"; cat /proc/$P/task/*/stat 2>/dev/null; echo "{mark} end"')
_LOG_SIZE = f"$(wc -c < {FRONTEND_LOG} 2>/dev/null || echo -1)"


def sampler_command(process: str, seconds: int) -> str:
    start = f"LS={_LOG_SIZE}; " + _THREADS.format(mark=bench_threads.MARK, n=0)
    tick = ('for d in /sys/class/devfreq/*gpu*; do [ -r $d/cur_freq ] && '
            'echo "sat-gpu $(cat $d/cur_freq) $(cat $d/max_freq)"; done; '
            'f=/sys/devices/system/cpu/cpufreq/policy0/scaling_max_freq; '
            '[ -r $f ] && echo "sat-cpumax $(cat $f)"; ')
    end = (_THREADS.format(mark=bench_threads.MARK, n=1) +
           f"\nLE={_LOG_SIZE}\n"
           'if [ "$LS" -lt 0 ] || [ "$LE" -lt "$LS" ]; then echo "sat-nolog"; else\n'
           f"tail -c +$((LS + 1)) {FRONTEND_LOG} | grep -o '{STATS_TAG}[ a-z0-9=]*'\n"
           "fi")
    return tuning.sampler_command(process, seconds, (start, tick, end))


# --- reading ----------------------------------------------------------------------------

def parse_stats(text: str) -> list[dict]:
    """The stats lines: a field is an integer or absent; a line without `fps`, cut or with
    anything else in a known field is left out or loses that field."""
    out = []
    for line in text.splitlines():
        if not line.startswith(STATS_TAG + " "):
            continue
        row = {}
        for token in line.split()[1:]:
            key, eq, value = token.partition("=")
            if eq and key in STATS_FIELDS and re.fullmatch(r"\d{1,9}", value):
                row[key] = int(value)
        if "fps" in row:
            out.append(row)
    return out


def _mean(xs) -> float | None:
    return tuning._mean(xs)


def _column(rows: list[dict], key: str) -> float | None:
    """The mean of a field, None unless every counted line has it."""
    if not rows or any(key not in r for r in rows):
        return None
    return _mean(r[key] for r in rows)


def underruns(rows: list[dict]) -> int | None:
    """Growth of the cumulative `under` counter over the window (a lower value: restarted)."""
    values = [r["under"] for r in rows if "under" in r]
    if len(values) < 2 or len(values) != len(rows):
        return None
    return sum(cur - prev if cur >= prev else cur for prev, cur in zip(values, values[1:]))


@dataclass
class Sample:
    """One run; None = not measured."""
    speed: float | None = None
    game_fps: float | None = None          # drawn by the game (VDP1)
    rendered_fps: float | None = None      # emulated and not skipped
    shown_fps: float | None = None         # panel page flips
    sound_failures: int | None = None
    sound_source: str = "-"
    cpu_mhz: float | None = None
    gpu_mhz: float | None = None
    temp_c: float | None = None
    cores: tuple | None = None
    threads: tuple | None = None           # (name, % of one core, last core), busiest first
    notes: tuple = ()


def parse_threads(text: str):
    """The two /proc samples of the window -> bench_threads.Result, None when incomplete."""
    keep, inside = [], False
    for line in text.splitlines():
        if line.startswith(bench_threads.MARK):
            inside = not line.endswith(" end")
            keep.append(line)
        elif inside:
            keep.append(line)
    try:
        samples = bench_threads.parse_samples("\n".join(keep))
        if len(samples) != 2 or not all(s.tasks and s.cpus for s in samples):
            return None
        return bench_threads.analyse(*samples)
    except (bench_threads.ThreadsError, ValueError, IndexError):
        return None


def _ticks(text: str, tag: str, fields: int) -> list[list[int]]:
    out = []
    for line in text.splitlines():
        parts = line.split()
        if len(parts) == fields + 1 and parts[0] == tag and all(p.isdigit() for p in parts[1:]):
            out.append([int(p) for p in parts[1:]])
    return out


def check_ceiling(console: str, c: Condition, gpu: list, cpumax: list) -> str | None:
    """A note when the console did not hold the clock ceiling of the condition."""
    resource, off, on = CEILINGS[console]
    want = on if c.overclock else off
    seen = {g[1] for g in gpu} if resource == "gpu" else {x[0] for x in cpumax}
    unit = 1_000_000 if resource == "gpu" else 1000
    if not seen:
        return f"teto de {resource.upper()} não lido"
    if seen != {want}:
        got = " e ".join(str(v // unit) for v in sorted(seen))
        return f"teto de {resource.upper()} em {got} MHz, pedido {want // unit}"
    return None


def read_run(plan: Plan, c: Condition, text: str, metrics: str,
             refresh: float | None) -> Sample:
    """The sampler output and the lume-logd rows of one run. An unusable window raises
    TuningError; a missing source only leaves its numbers as None, with a note."""
    w = tuning.parse_window(text)
    m = tuning.aggregate(w, tuning.parse_metrics(metrics), refresh)
    seconds = w.t1 - w.t0
    notes = []
    rows = parse_stats(text)
    if any(ln.startswith("sat-nolog") for ln in text.splitlines()):
        notes.append("log sem o trecho da janela")
        rows = []
    elif not rows:
        notes.append("sem linhas de estatística")
    elif len(rows) < STATS_COVERAGE * seconds:
        notes.append(f"estatísticas incompletas ({len(rows)} linhas)")
        rows = []
    standalone = plan.process == "yabasanshiro"
    speed, sound, source = m.speed, m.audio_failures, m.audio_source
    if standalone:
        speed, sound, source = None, underruns(rows), "contador do emulador"
        std = {r.get("std") for r in rows}
        if len(std) == 1 and std <= {50, 60}:
            speed = _column(rows, "fps") / tuning.target_fps(std.pop(), refresh)
    if sound is None:
        notes.append("falhas de som não medidas")
    rendered = None
    if rows and all("skip" in r for r in rows):
        rendered = _mean(max(0, r["fps"] - r["skip"]) for r in rows)
    gpu = _ticks(text, "sat-gpu", 2)
    cpumax = _ticks(text, "sat-cpumax", 1)
    ceiling = check_ceiling(plan.console, c, gpu, cpumax)
    if ceiling:
        notes.append(ceiling)
    load = parse_threads(text)
    if load is None:
        notes.append("carga por thread não lida")
    return Sample(
        speed=speed, game_fps=_column(rows, "vdp1"), rendered_fps=rendered,
        shown_fps=m.drawn_fps, sound_failures=sound, sound_source=source, cpu_mhz=m.clock_mhz,
        gpu_mhz=_mean(g[0] / 1e6 for g in gpu), temp_c=m.temp_c,
        cores=tuple(load.cores) if load else None,
        threads=tuple((t.name, t.pct, t.cpu) for t in load.threads) if load else None,
        notes=tuple(notes))


# --- results and report -----------------------------------------------------------------

@dataclass
class Record:
    """One run of one game, as saved (out of git). No name nor path."""
    session: str                     # date-time of the group of runs of the game
    build: str
    console: str
    core: str
    game: int
    label: str                       # A1, B, A2
    condition: Condition
    sample: Sample | None = None     # None: it did not run
    status: str = "ok"               # ok, not-open, ended-early

    def to_json(self) -> str:
        return json.dumps(asdict(self), sort_keys=True)

    @staticmethod
    def from_json(text: str) -> "Record":
        d = json.loads(text)
        s = d.get("sample")
        if s is not None:
            for key in ("cores", "notes"):
                s[key] = None if s[key] is None else tuple(s[key])
            if s["threads"] is not None:
                s["threads"] = tuple(tuple(t) for t in s["threads"])
            s = Sample(**s)
        return Record(**{**d, "condition": Condition(**d["condition"]), "sample": s})


def save_record(path: Path, record: Record) -> None:
    path.parent.mkdir(parents=True, exist_ok=True)
    with path.open("a", encoding="utf-8") as f:
        f.write(record.to_json() + "\n")


def load_records(path: Path) -> list[Record]:
    """The results file; a broken line (an interrupted write) is skipped."""
    out = []
    if path.exists():
        for line in path.read_text(encoding="utf-8").splitlines():
            try:
                out.append(Record.from_json(line))
            except (ValueError, KeyError, TypeError):
                continue
    return out


def both(a1: Sample | None, a2: Sample | None) -> Sample | None:
    """The reference of a game: the mean of the two A runs; a number only when both have it."""
    if a1 is None or a2 is None:
        return None

    def avg(x, y):
        return None if x is None or y is None else (x + y) / 2

    cores = None
    if a1.cores is not None and a2.cores is not None and len(a1.cores) == len(a2.cores):
        cores = tuple(avg(x, y) for x, y in zip(a1.cores, a2.cores))
    numbers = {k: avg(getattr(a1, k), getattr(a2, k)) for k in
               ("speed", "game_fps", "rendered_fps", "shown_fps", "cpu_mhz", "gpu_mhz", "temp_c")}
    # failures are counts: the worse of the two
    sound = (None if a1.sound_failures is None or a2.sound_failures is None
             else max(a1.sound_failures, a2.sound_failures))
    return Sample(**numbers, sound_failures=sound, sound_source=a1.sound_source, cores=cores,
                  threads=a1.threads, notes=tuple(dict.fromkeys(a1.notes + a2.notes)))


COLUMNS = ("data", "imagem", "jogo", "variante", "condição", "execuções", "velocidade",
           "quadros do jogo/s", "quadros desenhados/s", "quadros mostrados/s", "falhas de som",
           "CPU MHz", "GPU MHz", "temp °C", "CPU por núcleo %", "threads (% de um núcleo)",
           "acima de 80%", "observação")


def _f(x: float | None, nd: int = 1) -> str:
    return "-" if x is None else f"{x:.{nd}f}"


def _cells(s: Sample) -> list[str]:
    threads = "-"
    if s.threads:
        threads = "; ".join(f"{re.sub(r'[^A-Za-z0-9 ._:-]', '-', n)} {p:.0f} cpu{c}"
                            for n, p, c in s.threads[:6] if p >= 1) or "-"
    return [
        "-" if s.speed is None else f"{s.speed * 100:.1f}%",
        _f(s.game_fps), _f(s.rendered_fps), _f(s.shown_fps),
        "-" if s.sound_failures is None else str(s.sound_failures),
        _f(s.cpu_mhz, 0), _f(s.gpu_mhz, 0), _f(s.temp_c),
        "-" if s.cores is None else " ".join(_f(c, 0) for c in s.cores),
        threads,
        "-" if s.speed is None else ("sim" if s.speed > GATE_SPEED else "não"),
        ", ".join(s.notes) or "-",
    ]


def report_rows(records: list[Record]) -> list[list[str]]:
    """One row per game and condition, of the latest session of each game."""
    sessions: dict[tuple, str] = {}
    for r in records:
        key = (r.console, r.game)
        sessions[key] = max(r.session, sessions.get(key, ""))
    rows = []
    for (console, game), session in sorted(sessions.items()):
        runs = [r for r in records
                if (r.console, r.game, r.session) == (console, game, session)]
        a = {r.label: r for r in runs if r.label in ("A1", "A2")}
        groups = []
        if a:
            ref = both(*(a[k].sample if k in a else None for k in ("A1", "A2")))
            first = a.get("A1") or a.get("A2")
            status = next((r.status for r in a.values() if r.status != "ok"), "ok")
            if status == "ok" and ref is None:
                status = "incomplete"
            groups.append((first, "A,A", ref, status))
        groups += [(r, "B", r.sample, r.status) for r in runs if r.label == "B"]
        for r, label, sample, status in groups:
            cells = ["-"] * 11 + [STATUS_PT[status]] if sample is None else _cells(sample)
            rows.append([session[:10], r.build, f"#{game}", r.condition.name,
                         describe(r.condition), label, *cells])
    return rows


STATUS_PT = {"not-open": "não abriu", "ended-early": "terminou antes do fim",
             "incomplete": "medição incompleta", "ok": "sem medição"}


def check_privacy(row: list[str]) -> None:
    """Refuse a cell that could carry a game name or a path."""
    for text in row:
        if tuning.FORBIDDEN_TEXT.search(text) or "\n" in text:
            raise TuningError(f"cell {text!r} has a forbidden character")
        if any(w.lower().endswith(scripts.ROM_EXTENSIONS) for w in re.split(r"[\s,;()]+", text)):
            raise TuningError(f"cell {text!r} looks like it names a ROM file")


def report(records: list[Record]) -> str:
    lines = ["| " + " | ".join(COLUMNS) + " |", "|" + "|".join("---" for _ in COLUMNS) + "|"]
    for row in report_rows(records):
        check_privacy(row)
        lines.append("| " + " | ".join(row) + " |")
    return "\n".join(lines) + "\n"
