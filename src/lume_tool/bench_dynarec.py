"""`lume bench dynarec`: is the dynamic recompiler really in use? (lume-gpu task 5.1)

Every heavy core and the standalone PPSSPP MUST run on the dynarec / JIT where one exists for
the console architecture (spec `system-performance`, "Recompilador dinâmico ativo"). The check
has three independent proofs per core and console, one column each:

- option: the core option (or ppsspp.ini key) that selects the recompiler is on. A key missing
  from the options file means the upstream default, which the table below states per core;
- symbol: the binary carries the recompiler (a known symbol name or string in its bytes, found
  by scanning the file: no `nm` needed, and it also works on stripped binaries when the name is
  a string such as an option value or a typeinfo name);
- log: a line of the core log proves the choice at run time, or an interpreter line proves the
  opposite. A core whose log has no line either way is `unknown`, never `missing`: the core may
  simply not have run, and a few cores (pcsx_rearmed) print nothing about it.

The inputs are a local folder (`--from-dir`, see `LAYOUT`) or the console on the cable, from
which `collect_from_console` pulls the same folder. The result is a record without game names
(the frozen no-names rule of `bench_formats`): ids of cores and verdicts only.

TABLE is the knowledge of the check. `verified` says how each entry was confirmed against the
upstream source at the commit pinned in aports/ (2026-12-04); what could not be read is
`unverified` and listed in `unverified`.
"""
from __future__ import annotations

import json
import re
import subprocess
import time
from dataclasses import dataclass, field
from pathlib import Path

from lume_tool import bench_formats as bf

ARCH_OF_CONSOLE = {"ga36": "armv7", "r36s": "aarch64"}
ELF_MACHINE = {"armv7": 40, "aarch64": 183}  # EM_ARM, EM_AARCH64

# On the console
CORES_DIR = "/usr/lib/libretro"
PPSSPP_DIR = "/usr/lib/ppsspp-standalone"
PPSSPP_INI = "/storage/saves/psp/ppsspp/PSP/SYSTEM/ppsspp.ini"
LOG_GLOBS = ("/storage/logs/frontend/*.log", "/storage/logs/trace/*.log")

# Layout of the local folder (`--from-dir`, and what the collector writes)
LAYOUT = """\
cores/<id>_libretro.so   the core binaries (the _lume build first, then the upstream one)
opt/<id>.opt             the user's RetroArch options of the core (optional)
ppsspp/PPSSPPSDL         the PPSSPP binary
ppsspp/ppsspp.ini        its settings (optional)
logs/*.log               the frontend / core logs (optional)"""


@dataclass(frozen=True)
class Entry:
    core: str                          # catalog id of the heavy core, or "ppsspp"
    ids: tuple[str, ...]               # library ids to look for, first found wins
    opt_key: str                       # option key (RetroArch) or `CPUCore` (ppsspp.ini)
    dyn_values: tuple[str, ...]        # values that select the recompiler
    interp_values: tuple[str, ...]     # values that select an interpreter
    default_dynarec: bool              # the value used when the key is not set
    symbols: dict[str, tuple[str, ...]]  # per arch: any of these byte strings proves the build
    log_on: str | None = None          # regex of a log line proving the recompiler
    log_off: str | None = None         # regex of a log line proving an interpreter
    verified: str = "unverified"       # what was checked upstream
    unverified: tuple[str, ...] = ()   # parts that could not be checked
    build_note: dict[str, str] = field(default_factory=dict)  # per arch: build flag finding


def _both(*names: str) -> dict[str, tuple[str, ...]]:
    return {"armv7": names, "aarch64": names}


TABLE: tuple[Entry, ...] = (
    Entry(
        core="pcsx_rearmed", ids=("pcsx_rearmed_lume", "pcsx_rearmed"),
        opt_key="pcsx_rearmed_drc", dyn_values=("enabled",), interp_values=("disabled",),
        default_dynarec=True,
        # the option key is a string of the binary only without DRC_DISABLE (libretro.c and
        # libretro_core_options.h guard it) and survives stripping; the function names do not
        symbols=_both("pcsx_rearmed_drc", "new_dynarec_init", "new_dyna_start", "ndrc_init"),
        verified="option key, values and default (frontend/libretro.c, 7b0e8f8); the "
                 "pcsx_rearmed_drc string exists only without DRC_DISABLE (checked 2026-12-06)",
        unverified=("no log line exists upstream: the log column is always unknown",),
    ),
    Entry(
        core="parallel_n64", ids=("parallel_n64_lume", "parallel_n64"),
        opt_key="parallel-n64-cpucore",
        dyn_values=("dynamic_recompiler", "dynamic_recompiler_ari64"),
        interp_values=("cached_interpreter", "pure_interpreter"),
        default_dynarec=True,
        # the option values are strings of the binary only when DYNAREC is compiled in
        symbols=_both("new_dynarec_init", "new_dyna_start", "dynamic_recompiler"),
        log_on=r"Starting R4300 emulator: Dynamic Recompiler",
        log_off=r"Starting R4300 emulator: (Pure|Cached) Interpreter",
        verified="option key, values, default (libretro_core_options.h, cb83dd0)",
        unverified=("log line (taken from mupen64plus-next: this fork's r4300.c was not "
                    "readable)", "symbol names (taken from the mupen64plus core)"),
    ),
    Entry(
        core="mupen64plus_next", ids=("mupen64plus_next_lume", "mupen64plus_next"),
        opt_key="mupen64plus-cpucore", dyn_values=("dynamic_recompiler",),
        interp_values=("cached_interpreter", "pure_interpreter"),
        default_dynarec=True,
        symbols=_both("new_dynarec_init", "new_dyna_start", "dynamic_recompiler"),
        log_on=r"Starting R4300 emulator: Dynamic Recompiler",
        log_off=r"Starting R4300 emulator: (Pure|Cached) Interpreter",
        verified="values, default, log lines and symbols (8623e49)",
        unverified=("the key prefix: upstream builds it as CORE_NAME + -cpucore, and the "
                    "macro was not in the file read",),
    ),
    Entry(
        core="picodrive", ids=("picodrive_lume", "picodrive"),
        opt_key="picodrive_drc", dyn_values=("enabled",), interp_values=("disabled",),
        default_dynarec=True,
        symbols=_both("sh2_drc_init", "sh2_translate", "sh2_drc_exit"),
        verified="option key and value (platform/libretro/libretro.c), per-ARCH enabling "
                 "in the Makefile (1890c29)",
        unverified=("symbol names (from memory of cpu/sh2/compiler.c)",
                    "default value of the option", "no log line upstream"),
        build_note={"armv7": "the build sets ARCH=armv7 (gcc -dumpmachine) and the Makefile "
                             "enables the SH-2 recompiler only for ARCH=arm or aarch*/x86: "
                             "the dynarec is compiled OUT on the GA36"},
    ),
    Entry(
        core="gpsp", ids=("gpsp_lume", "gpsp"),
        opt_key="gpsp_drc", dyn_values=("enabled",), interp_values=("disabled",),
        default_dynarec=True,
        # the option key is a string of the binary only with HAVE_DYNAREC (libretro.c and
        # libretro_core_options.h guard it), and it survives stripping; the function names do not
        symbols=_both("gpsp_drc", "translate_block_arm", "init_caches"),
        verified="option key, values, default (libretro_core_options.h) and the Makefile: "
                 "platform unix sets HAVE_DYNAREC only on x86 (b0d5d27); the gpsp_drc "
                 "string exists only under HAVE_DYNAREC (checked 2026-12-06)",
        unverified=("no log line upstream",),
        build_note={"armv7": "platform unix never enables HAVE_DYNAREC on ARM (needs "
                             "platform=armv*): the build is the interpreter, the gpsp_drc "
                             "option is not even compiled",
                    "aarch64": "platform unix never enables HAVE_DYNAREC on aarch64 (needs "
                               "platform=arm64): the build is the interpreter"},
    ),
    Entry(
        core="ppsspp", ids=("PPSSPPSDL",),
        opt_key="CPUCore", dyn_values=("1", "3"), interp_values=("0", "2"),
        default_dynarec=True,
        # typeinfo names of the native JIT classes survive stripping (RTTI)
        symbols={"armv7": ("MIPSComp6ArmJit", "ArmJit"),
                 "aarch64": ("MIPSComp8Arm64Jit", "Arm64Jit")},
        log_on=r"Switching to JIT",
        log_off=r"Switching to (IR )?interpreter|falling back to interpreter",
        verified="ini key [CPU] CPUCore, default JIT when the system allows it, log lines "
                 "and CreateNativeJit (Core/Config.cpp, Core/MIPS/MIPS.cpp, v1.20.4)",
        unverified=("numeric values (0 interpreter, 1 JIT, 2 IR interpreter, 3 JIT IR): "
                    "the enum was not in the files read", "JIT class names (RTTI strings)"),
    ),
)

STATES = ("ok", "missing", "unknown")


@dataclass
class Row:
    console: str
    core: str
    option: str
    symbol: str
    log: str
    reason: str
    verified: str


@dataclass
class Inputs:
    cores: dict[str, bytes] = field(default_factory=dict)   # library id -> bytes
    opts: dict[str, str] = field(default_factory=dict)      # library id -> options text
    ppsspp_bin: bytes | None = None
    ppsspp_ini: str | None = None
    logs: str = ""


# ---------------------------------------------------------------------------------------------
# Parsing


def parse_opt(text: str) -> dict[str, str]:
    """RetroArch core options file: `key = "value"` lines."""
    out: dict[str, str] = {}
    for line in text.splitlines():
        m = re.match(r'^\s*([^=#\s][^=]*?)\s*=\s*"?([^"]*?)"?\s*$', line)
        if m:
            out[m.group(1)] = m.group(2)
    return out


def parse_ini_key(text: str, section: str, key: str) -> str | None:
    cur = None
    for line in text.splitlines():
        s = line.strip()
        if s.startswith("[") and s.endswith("]"):
            cur = s[1:-1]
        elif cur == section and "=" in s:
            k, v = s.split("=", 1)
            if k.strip() == key:
                return v.strip()
    return None


def elf_machine(data: bytes) -> int | None:
    if len(data) < 20 or data[:4] != b"\x7fELF":
        return None
    return int.from_bytes(data[18:20], "little")


# ---------------------------------------------------------------------------------------------
# The three checks


def check_option(entry: Entry, value: str | None) -> tuple[str, str]:
    """(state, reason) of the option; `value` None means the key is not set."""
    if value is None:
        if entry.default_dynarec:
            return "ok", ""
        return "missing", f"{entry.opt_key} not set and the upstream default is an interpreter"
    if value in entry.dyn_values:
        return "ok", ""
    if value in entry.interp_values:
        return "missing", f"{entry.opt_key} is set to the interpreter value '{value}'"
    return "missing", f"{entry.opt_key} has the unrecognised value '{value}'"


def check_symbol(entry: Entry, arch: str, data: bytes | None) -> tuple[str, str]:
    if data is None:
        return "missing", "binary not found on the console"
    machine = elf_machine(data)
    if machine is not None and machine != ELF_MACHINE[arch]:
        return "missing", f"binary is built for another architecture (ELF machine {machine})"
    for name in entry.symbols[arch]:
        if name.encode() in data:
            return "ok", ""
    reason = "no recompiler symbol or string in the binary (compiled out, or renamed)"
    if note := entry.build_note.get(arch):
        reason += f"; {note}"
    return "missing", reason


def check_log(entry: Entry, logs: str) -> tuple[str, str]:
    if entry.log_on is None:
        return "unknown", "the core prints no line about the recompiler"
    if entry.log_off and re.search(entry.log_off, logs):
        return "missing", "the log shows an interpreter line"
    if re.search(entry.log_on, logs):
        return "ok", ""
    return "unknown", "no line either way in the logs (the core may not have run)"


def check_entry(entry: Entry, console: str, inp: Inputs) -> Row:
    arch = ARCH_OF_CONSOLE[console]
    if entry.core == "ppsspp":
        data = inp.ppsspp_bin
        value = (parse_ini_key(inp.ppsspp_ini, "CPU", entry.opt_key)
                 if inp.ppsspp_ini is not None else None)
    else:
        lib = next((i for i in entry.ids if i in inp.cores), None)
        data = inp.cores.get(lib) if lib else None
        opts = parse_opt(inp.opts.get(lib, "")) if lib else {}
        value = opts.get(entry.opt_key)
    o_state, o_reason = check_option(entry, value)
    s_state, s_reason = check_symbol(entry, arch, data)
    l_state, l_reason = check_log(entry, inp.logs)
    reasons = [r for r in (o_reason, s_reason) if r]
    if l_reason:  # missing or unknown: both say why
        reasons.append(f"log: {l_reason}")
    ver = entry.verified if not entry.unverified else \
        f"{entry.verified}; unverified: {', '.join(entry.unverified)}"
    return Row(console, entry.core, o_state, s_state, l_state, "; ".join(reasons), ver)


def check_all(console: str, inp: Inputs) -> list[Row]:
    return [check_entry(e, console, inp) for e in TABLE]


def failing(rows: list[Row]) -> list[Row]:
    """Rows where the recompiler is proven not active (a log `unknown` never fails)."""
    return [r for r in rows if "missing" in (r.option, r.symbol, r.log)]


# ---------------------------------------------------------------------------------------------
# Record and table


def build_record(console: str, rows: list[Row]) -> dict:
    rec = {
        "schema_version": bf.SCHEMA_VERSION,
        "kind": "dynarec-check",
        "console": console,
        "arch": ARCH_OF_CONSOLE[console],
        "rows": [
            {"core": r.core, "option": r.option, "symbol": r.symbol, "log": r.log,
             "reason": r.reason}
            for r in rows
        ],
    }
    bf.check_no_names(rec, "dynarec")
    return rec


def format_table(rows: list[Row]) -> str:
    head = f"{'console':8} {'core':18} {'option':8} {'symbol':8} {'log':8} reason"
    lines = [head]
    for r in rows:
        lines.append(f"{r.console:8} {r.core:18} {r.option:8} {r.symbol:8} {r.log:8} "
                     f"{r.reason}")
    return "\n".join(lines)


# ---------------------------------------------------------------------------------------------
# Inputs: local folder, or the console


def load_dir(root: Path) -> Inputs:
    root = Path(root)
    inp = Inputs()
    for p in sorted((root / "cores").glob("*_libretro.so")) if (root / "cores").is_dir() else []:
        inp.cores[p.name[: -len("_libretro.so")]] = p.read_bytes()
    for p in sorted((root / "opt").glob("*.opt")) if (root / "opt").is_dir() else []:
        inp.opts[p.stem] = p.read_text(encoding="utf-8", errors="replace")
    pb = root / "ppsspp" / "PPSSPPSDL"
    inp.ppsspp_bin = pb.read_bytes() if pb.is_file() else None
    pi = root / "ppsspp" / "ppsspp.ini"
    inp.ppsspp_ini = pi.read_text(encoding="utf-8", errors="replace") if pi.is_file() else None
    logs = sorted((root / "logs").glob("*.log")) if (root / "logs").is_dir() else []
    inp.logs = "\n".join(p.read_text(encoding="utf-8", errors="replace") for p in logs)
    return inp


def collect_from_console(host: str, dest: Path, run_text=None, run_bin=None) -> Path:
    """Pull the files of `LAYOUT` into `dest`. `run_text(host, cmd) -> str` and
    `run_bin(host, cmd) -> bytes` run a command on the console (`dev` helpers by default);
    a file that does not exist there is simply not written."""
    from lume_tool import dev, tuning

    if run_text is None:
        run_text = dev.run_capture
    if run_bin is None:
        def run_bin(h, cmd):  # noqa: E306
            r = subprocess.run(dev.ssh_argv(h, cmd), stdin=subprocess.DEVNULL,
                               capture_output=True)
            return r.stdout if r.returncode == 0 else b""
    dest = Path(dest)
    for sub in ("cores", "opt", "ppsspp", "logs"):
        (dest / sub).mkdir(parents=True, exist_ok=True)
    for entry in TABLE:
        if entry.core == "ppsspp":
            continue
        for lib in entry.ids:
            data = run_bin(host, f"cat {CORES_DIR}/{lib}_libretro.so 2>/dev/null")
            if not data:
                continue
            (dest / "cores" / f"{lib}_libretro.so").write_bytes(data)
            opt = run_text(host, tuning._opt_vars(lib) + 'cat "$opt" 2>/dev/null || true')
            if opt.strip():
                (dest / "opt" / f"{lib}.opt").write_text(opt, encoding="utf-8")
    data = run_bin(host, f"cat {PPSSPP_DIR}/PPSSPPSDL 2>/dev/null")
    if data:
        (dest / "ppsspp" / "PPSSPPSDL").write_bytes(data)
    ini = run_text(host, f"cat {PPSSPP_INI} 2>/dev/null || true")
    if ini.strip():
        (dest / "ppsspp" / "ppsspp.ini").write_text(ini, encoding="utf-8")
    logs = run_text(host, "cat " + " ".join(LOG_GLOBS) + " 2>/dev/null || true")
    # keep only the lines the check reads: the logs also name the games that were opened
    pats = [p for e in TABLE for p in (e.log_on, e.log_off) if p]
    kept = [ln for ln in logs.splitlines() if any(re.search(p, ln) for p in pats)]
    (dest / "logs" / "console.log").write_text("\n".join(kept) + "\n", encoding="utf-8")
    return dest


# ---------------------------------------------------------------------------------------------
# Command


def add_parser(sub) -> None:
    """Register `bench dynarec` under the `bench` subparsers `sub`."""
    d = sub.add_parser("dynarec", help="check that every heavy core and PPSSPP use the "
                                       "recompiler: option, symbol in the binary, log line")
    d.add_argument("--host", metavar="ADDR[:PORT]", help="console address (default: the cable)")
    d.add_argument("--console", choices=("ga36", "r36s"),
                   help="expected console (with --from-dir: the console the files came from)")
    d.add_argument("--from-dir", type=Path, metavar="DIR",
                   help=f"read a local copy instead of the cable. Layout:\n{LAYOUT}")
    d.add_argument("--out", type=Path, metavar="DIR",
                   help="where to write the record (default: cache/bench/)")


def main_dynarec(args) -> int:
    import sys

    from lume_tool import dev
    from lume_tool.paths import REPO_ROOT

    out_dir = args.out or (REPO_ROOT / "cache" / "bench")
    try:
        if args.from_dir:
            if not args.console:
                print("error: --from-dir needs --console", file=sys.stderr)
                return 2
            console = args.console
            inp = load_dir(args.from_dir)
        else:
            host = args.host or dev.cable_host(args.console)
            console = dev.which_console(host, args.console)
            if console not in ARCH_OF_CONSOLE:
                print(f"error: no recompiler table for console '{console}'", file=sys.stderr)
                return 2
            work = out_dir / f"dynarec-pull-{console}"
            inp = load_dir(collect_from_console(host, work))
    except dev.DevError as e:
        print(f"error: {e}", file=sys.stderr)
        return 1
    rows = check_all(console, inp)
    print(format_table(rows))
    record = build_record(console, rows)
    out_dir.mkdir(parents=True, exist_ok=True)
    path = out_dir / f"dynarec-{console}-{time.strftime('%Y%m%d-%H%M%S')}.json"
    path.write_text(json.dumps(record, indent=2) + "\n", encoding="utf-8")
    print(f"record: {path}")
    bad = failing(rows)
    return 1 if bad else 0
