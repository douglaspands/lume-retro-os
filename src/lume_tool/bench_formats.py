"""Frozen data formats of the benchmark and the GPU/system tuning (lume-gpu task 1.1).

Three formats, shared by the collector (1.2), the report (1.4, 1.8), the runner (1.5), the
shader corpus (4.2) and the hypothesis log (4.4):

1. The bench set (TOML): one entry per measured segment, by class. The real file lives in
   `var/lume-gpu/bench-set.toml` (out of git). The repository keeps only this schema and a
   fictitious example (`docs/benchmark/bench-set.example.toml`). An entry has NO game name and
   NO ROM path: it is an opaque id plus class, weight and segment kind and length. The mapping
   from id to the actual game stays in the private file the user keeps next to the card.
2. The run record (JSON): one execution of one segment on the Lume. It points at the bench
   set entry by the opaque id. A metric the system does not give is `null` (explicitly absent,
   the key is still required), which never blocks the other metrics.
3. The patch / tuning record (JSON): hypothesis, variants, shader-db, conformance, result per
   class with noise and energy, decision and, when refused, the gate stage and the reason.

Every format refuses a game-name or ROM-path field (keys such as `name`, `game`, `title`,
`rom`, `path`, `file`, at any depth) and string values that look like a ROM file name or a
path. A missing required field and an unknown field are explicit errors (FormatError).
"""
from __future__ import annotations

import json
import re
import tomllib
from dataclasses import dataclass, field
from pathlib import Path
from typing import Any

SCHEMA_VERSION = 1

CLASSES = ("2d", "32x-segacd", "ps1", "arcade", "n64", "psp", "ports-3d", "shaders")
WEIGHTS = ("heavy", "control")
SEGMENT_KINDS = ("demo", "scene", "savestate")
CONSOLES = ("ga36", "r36s")
SYSTEM_KINDS = ("lume",)  # only the Lume is measured (lume-gpu 1.8): no factory system
FRAME_TIME_METHODS = (
    "drm-vblank-trace",  # D9 (1): vblank / flip events in tracefs
    "interrupts-debugfs",  # D9 (2): per-second counts, no percentile
    "retroarch-status",  # D9 (3): frame counter or emulator log FPS
    "overlay-capture",  # D9 (4): emulator FPS overlay read from a capture
)
GPU_LOAD_METHODS = ("fdinfo", "devfreq", "debugfs", "none")
ENERGY_METHODS = ("power-supply",)
DECISIONS = ("accepted", "refused")
GATE_STAGES = ("shader-db", "conformance", "bench")
RECORD_KINDS = ("patch", "tuning")

DEFAULT_WARMUP_S = 10
DEFAULT_MEASURE_S = 60

# Keys that would carry a game name or a ROM path. Checked at any depth, case-insensitive.
FORBIDDEN_KEYS = frozenset(
    {
        "name", "game", "games", "title", "rom", "roms", "path", "paths", "file", "files",
        "filename", "filepath", "rom_path", "rom_name", "game_name", "basename", "dir",
        "directory", "folder",
    }
)
_ROM_EXT = (
    "zip 7z rar iso bin cue chd cso pbp img nes smc sfc gb gbc gba nds n64 z64 v64 md gen smd "
    "32x gg sms pce a26 a78 lnx ngp ngc ws wsc fds pak elf pkg mdf nrg ccd m3u gdi cdi"
)
_ROM_EXT_RE = re.compile(r"\.(?:%s)(?![A-Za-z0-9])" % "|".join(_ROM_EXT.split()), re.IGNORECASE)
_PATH_RE = re.compile(r"(^|\s)(/|~/|\./|\.\./)[^\s]|[A-Za-z]:\\|\\\\")
_ID_RE = re.compile(r"^[0-9a-f]{8,64}$")
_SLUG_RE = re.compile(r"^[a-z0-9][a-z0-9._-]{0,63}$")


class FormatError(ValueError):
    """A record or file that does not follow its frozen format."""


# ---------------------------------------------------------------------------------------------
# Validation helpers


def check_no_names(obj: Any, where: str = "record") -> None:
    """Refuse any game-name or ROM-path key, and any string value that looks like one."""
    if isinstance(obj, dict):
        for k, v in obj.items():
            if str(k).lower() in FORBIDDEN_KEYS:
                raise FormatError(f"{where}: forbidden field '{k}' (game name or ROM path)")
            check_no_names(v, f"{where}.{k}")
    elif isinstance(obj, (list, tuple)):
        for i, v in enumerate(obj):
            check_no_names(v, f"{where}[{i}]")
    elif isinstance(obj, str):
        if _ROM_EXT_RE.search(obj) or _PATH_RE.search(obj):
            raise FormatError(f"{where}: value looks like a ROM file name or a path")


def _keys(d: Any, required: tuple[str, ...], optional: tuple[str, ...], where: str) -> dict:
    if not isinstance(d, dict):
        raise FormatError(f"{where}: expected a table/object")
    check_no_names(d, where)
    for k in required:
        if k not in d:
            raise FormatError(f"{where}: missing required field '{k}'")
    for k in d:
        if k not in required and k not in optional:
            raise FormatError(f"{where}: unknown field '{k}'")
    return d


def _enum(v: Any, allowed: tuple[str, ...], where: str) -> str:
    if v not in allowed:
        raise FormatError(f"{where}: '{v}' not in {list(allowed)}")
    return v


def _str(v: Any, where: str, *, allow_empty: bool = False) -> str:
    if not isinstance(v, str) or (not v and not allow_empty):
        raise FormatError(f"{where}: expected a non-empty string")
    return v


def _num(v: Any, where: str, *, nullable: bool = False, minimum: float | None = None) -> Any:
    if v is None and nullable:
        return None
    if isinstance(v, bool) or not isinstance(v, (int, float)):
        raise FormatError(f"{where}: expected a number" + (" or null" if nullable else ""))
    if minimum is not None and v < minimum:
        raise FormatError(f"{where}: {v} below {minimum}")
    return v


def _bool(v: Any, where: str) -> bool:
    if not isinstance(v, bool):
        raise FormatError(f"{where}: expected true/false")
    return v


def _schema(d: dict, where: str) -> None:
    if d.get("schema_version") != SCHEMA_VERSION:
        raise FormatError(f"{where}: schema_version must be {SCHEMA_VERSION}")


# ---------------------------------------------------------------------------------------------
# 1. Bench set (TOML)


@dataclass(frozen=True)
class BenchEntry:
    id: str  # opaque lowercase hex (hash); never derived from a name in the repository
    cls: str  # one of CLASSES
    weight: str  # "heavy" or "control"
    segment: str  # "demo", "scene" or "savestate"
    warmup_s: int = DEFAULT_WARMUP_S
    measure_s: int = DEFAULT_MEASURE_S
    # r36s-baseline D2: a run-scoped switch the game reads (a native port's measure mode),
    # `/run/lume/bench/<switch>` while the run lasts; "" = none
    switch: str = ""


_ENTRY_REQ = ("id", "class", "weight", "segment")
_ENTRY_OPT = ("warmup_s", "measure_s", "switch")
SWITCH_RE = re.compile(r"^[a-z0-9-]{1,40}$")


def parse_bench_set(data: dict) -> list[BenchEntry]:
    top = _keys(data, ("schema_version", "entry"), (), "bench-set")
    _schema(top, "bench-set")
    if not isinstance(top["entry"], list) or not top["entry"]:
        raise FormatError("bench-set: 'entry' must be a non-empty array of tables")
    out: list[BenchEntry] = []
    seen: set[str] = set()
    for i, raw in enumerate(top["entry"]):
        w = f"bench-set.entry[{i}]"
        e = _keys(raw, _ENTRY_REQ, _ENTRY_OPT, w)
        eid = _str(e["id"], w + ".id")
        if not _ID_RE.match(eid):
            raise FormatError(f"{w}.id: must be 8-64 lowercase hex characters (opaque id)")
        if eid in seen:
            raise FormatError(f"{w}.id: duplicate id")
        seen.add(eid)
        switch = e.get("switch", "")
        if switch != "" and not (isinstance(switch, str) and SWITCH_RE.match(switch)):
            raise FormatError(f"{w}.switch: must match {SWITCH_RE.pattern} (a file name under "
                              "/run/lume/bench)")
        out.append(
            BenchEntry(
                id=eid,
                cls=_enum(e["class"], CLASSES, w + ".class"),
                weight=_enum(e["weight"], WEIGHTS, w + ".weight"),
                segment=_enum(e["segment"], SEGMENT_KINDS, w + ".segment"),
                warmup_s=int(_num(e.get("warmup_s", DEFAULT_WARMUP_S), w + ".warmup_s", minimum=0)),
                measure_s=int(_num(e.get("measure_s", DEFAULT_MEASURE_S), w + ".measure_s", minimum=1)),
                switch=switch,
            )
        )
    return out


def bench_set_to_toml(entries: list[BenchEntry]) -> str:
    lines = [f"schema_version = {SCHEMA_VERSION}", ""]
    for e in entries:
        lines += [
            "[[entry]]",
            f"id = {json.dumps(e.id)}",
            f"class = {json.dumps(e.cls)}",
            f"weight = {json.dumps(e.weight)}",
            f"segment = {json.dumps(e.segment)}",
            f"warmup_s = {e.warmup_s}",
            f"measure_s = {e.measure_s}",
        ]
        if e.switch:
            lines.append(f"switch = {json.dumps(e.switch)}")
        lines.append("")
    return "\n".join(lines)


def load_bench_set(path: Path) -> list[BenchEntry]:
    try:
        data = tomllib.loads(Path(path).read_text(encoding="utf-8"))
    except tomllib.TOMLDecodeError as e:
        raise FormatError(f"{path}: invalid TOML: {e}") from e
    return parse_bench_set(data)


def save_bench_set(path: Path, entries: list[BenchEntry]) -> None:
    text = bench_set_to_toml(entries)
    parse_bench_set(tomllib.loads(text))  # never write what the loader would refuse
    Path(path).write_text(text, encoding="utf-8")


# ---------------------------------------------------------------------------------------------
# 2. Run record (JSON)


@dataclass
class RunRecord:
    bench_id: str
    bench_class: str
    console: str
    run_index: int
    system: dict  # {"kind": "lume", "os": "lume", "version", "kernel"}
    methods: dict  # {"frame_time", "gpu_load", "energy"}
    clocks: dict  # {"cpu_max_mhz", "gpu_max_mhz", "dram_max_mhz"}, each number or null
    panel_hz: float | None
    vsync: bool
    tearing: bool
    warmup_s: int
    measure_s: int
    frame_ts_us: list[int] | None  # timestamps of each presented frame, microseconds, ascending
    fps_per_second: list[float] | None  # fallback when only per-second counts exist
    cpu_load_pct: list[float]  # mean load of each core over the window
    gpu_load_pct: float | None  # null: the system does not give it
    energy: dict  # {"mean_power_mw": number|null, "discharging": bool}
    start: dict  # {"temp_c", "battery_pct", "brightness_pct"}
    adjustments: list[str] = field(default_factory=list)  # options switched on via the menu, restored

    def to_dict(self) -> dict:
        d = {"schema_version": SCHEMA_VERSION}
        d.update(self.__dict__)
        return d


_RUN_REQ = (
    "schema_version", "bench_id", "bench_class", "console", "run_index", "system", "methods",
    "clocks", "panel_hz", "vsync", "tearing", "warmup_s", "measure_s", "frame_ts_us",
    "fps_per_second", "cpu_load_pct", "gpu_load_pct", "energy", "start",
)
_RUN_OPT = ("adjustments",)


def parse_run_record(data: dict) -> RunRecord:
    w = "run"
    d = _keys(data, _RUN_REQ, _RUN_OPT, w)
    _schema(d, w)
    bid = _str(d["bench_id"], w + ".bench_id")
    if not _ID_RE.match(bid):
        raise FormatError(f"{w}.bench_id: must be the opaque hex id of a bench-set entry")
    sysd = _keys(d["system"], ("kind", "os", "version", "kernel"), (), w + ".system")
    _enum(sysd["kind"], SYSTEM_KINDS, w + ".system.kind")
    _enum(sysd["os"], ("lume",), w + ".system.os")
    _str(sysd["version"], w + ".system.version")
    _str(sysd["kernel"], w + ".system.kernel")
    meth = _keys(d["methods"], ("frame_time", "gpu_load", "energy"), (), w + ".methods")
    _enum(meth["frame_time"], FRAME_TIME_METHODS, w + ".methods.frame_time")
    _enum(meth["gpu_load"], GPU_LOAD_METHODS, w + ".methods.gpu_load")
    _enum(meth["energy"], ENERGY_METHODS, w + ".methods.energy")
    clk = _keys(d["clocks"], ("cpu_max_mhz", "gpu_max_mhz", "dram_max_mhz"), (), w + ".clocks")
    for k, v in clk.items():
        _num(v, f"{w}.clocks.{k}", nullable=True, minimum=0)
    ts, fps = d["frame_ts_us"], d["fps_per_second"]
    if ts is None and fps is None:
        raise FormatError(f"{w}: one of frame_time 'frame_ts_us' or 'fps_per_second' is required")
    if ts is not None:
        if not isinstance(ts, list) or len(ts) < 2:
            raise FormatError(f"{w}.frame_ts_us: expected a list of at least 2 timestamps")
        for i, t in enumerate(ts):
            _num(t, f"{w}.frame_ts_us[{i}]", minimum=0)
            if i and t < ts[i - 1]:
                raise FormatError(f"{w}.frame_ts_us: not ascending at index {i}")
    if fps is not None:
        if not isinstance(fps, list) or not fps:
            raise FormatError(f"{w}.fps_per_second: expected a non-empty list")
        for i, v in enumerate(fps):
            _num(v, f"{w}.fps_per_second[{i}]", minimum=0)
    cpu = d["cpu_load_pct"]
    if not isinstance(cpu, list) or not cpu:
        raise FormatError(f"{w}.cpu_load_pct: expected one value per core")
    for i, v in enumerate(cpu):
        _num(v, f"{w}.cpu_load_pct[{i}]", minimum=0)
    _num(d["gpu_load_pct"], w + ".gpu_load_pct", nullable=True, minimum=0)
    if d["gpu_load_pct"] is None and meth["gpu_load"] != "none":
        raise FormatError(f"{w}.gpu_load_pct: null requires methods.gpu_load = 'none'")
    if d["gpu_load_pct"] is not None and meth["gpu_load"] == "none":
        raise FormatError(f"{w}.gpu_load_pct: present but methods.gpu_load = 'none'")
    en = _keys(d["energy"], ("mean_power_mw", "discharging"), (), w + ".energy")
    _num(en["mean_power_mw"], w + ".energy.mean_power_mw", nullable=True, minimum=0)
    _bool(en["discharging"], w + ".energy.discharging")
    st = _keys(d["start"], ("temp_c", "battery_pct", "brightness_pct"), (), w + ".start")
    for k, v in st.items():
        _num(v, f"{w}.start.{k}", nullable=(k == "brightness_pct"))
    _num(d["panel_hz"], w + ".panel_hz", nullable=True, minimum=1)
    _bool(d["vsync"], w + ".vsync")
    _bool(d["tearing"], w + ".tearing")
    adj = d.get("adjustments", [])
    if not isinstance(adj, list):
        raise FormatError(f"{w}.adjustments: expected a list")
    for i, a in enumerate(adj):
        _str(a, f"{w}.adjustments[{i}]")
    return RunRecord(
        bench_id=bid,
        bench_class=_enum(d["bench_class"], CLASSES, w + ".bench_class"),
        console=_enum(d["console"], CONSOLES, w + ".console"),
        run_index=int(_num(d["run_index"], w + ".run_index", minimum=0)),
        system=sysd,
        methods=meth,
        clocks=clk,
        panel_hz=d["panel_hz"],
        vsync=d["vsync"],
        tearing=d["tearing"],
        warmup_s=int(_num(d["warmup_s"], w + ".warmup_s", minimum=0)),
        measure_s=int(_num(d["measure_s"], w + ".measure_s", minimum=1)),
        frame_ts_us=ts,
        fps_per_second=fps,
        cpu_load_pct=cpu,
        gpu_load_pct=d["gpu_load_pct"],
        energy=en,
        start=st,
        adjustments=list(adj),
    )


def frame_time_stats(ts_us: list[int]) -> tuple[float, float]:
    """Mean and 99th percentile of the frame time in milliseconds, from frame timestamps."""
    if len(ts_us) < 2:
        raise FormatError("frame_time_stats: need at least 2 timestamps")
    dts = sorted((b - a) / 1000.0 for a, b in zip(ts_us, ts_us[1:]))
    mean = sum(dts) / len(dts)
    # nearest-rank percentile
    idx = max(0, -(-99 * len(dts) // 100) - 1)
    return mean, dts[idx]


def dump_run_record(path: Path, rec: RunRecord) -> None:
    data = rec.to_dict()
    parse_run_record(json.loads(json.dumps(data)))
    Path(path).write_text(json.dumps(data, indent=2) + "\n", encoding="utf-8")


def load_run_record(path: Path) -> RunRecord:
    return parse_run_record(_read_json(path))


# ---------------------------------------------------------------------------------------------
# 3. Patch / tuning record (JSON)


@dataclass
class PatchRecord:
    id: str  # slug, e.g. "lume-gpu-0003" or "mimalloc-ld-preload"
    record_kind: str  # "patch" (driver) or "tuning" (CPU / system)
    console: str
    hypothesis: str
    variants: list[str]
    shaderdb: dict | None  # driver patches: {"improved", "worsened", "unchanged", "mean_delta_pct"}
    conformance: dict | None  # {"suite", "passed", "failed", "regressions"}
    device: dict  # class -> {"ratio", "noise_pct", "energy_ratio"}; may be empty before the device
    decision: str  # "accepted" or "refused"
    refused_stage: str | None
    reason: str | None

    def to_dict(self) -> dict:
        d = {"schema_version": SCHEMA_VERSION}
        d.update(self.__dict__)
        return d


_PATCH_REQ = (
    "schema_version", "id", "record_kind", "console", "hypothesis", "variants", "shaderdb",
    "conformance", "device", "decision", "refused_stage", "reason",
)
_SHADERDB_KEYS = ("improved", "worsened", "unchanged", "mean_delta_pct")
_CONF_KEYS = ("suite", "passed", "failed", "regressions")
_DEVICE_KEYS = ("ratio", "noise_pct", "energy_ratio")


def parse_patch_record(data: dict) -> PatchRecord:
    w = "patch"
    d = _keys(data, _PATCH_REQ, (), w)
    _schema(d, w)
    pid = _str(d["id"], w + ".id")
    if not _SLUG_RE.match(pid):
        raise FormatError(f"{w}.id: must be a lowercase slug")
    _str(d["hypothesis"], w + ".hypothesis")
    var = d["variants"]
    if not isinstance(var, list) or not var:
        raise FormatError(f"{w}.variants: expected a non-empty list")
    for i, v in enumerate(var):
        _str(v, f"{w}.variants[{i}]")
    if d["shaderdb"] is not None:
        sdb = _keys(d["shaderdb"], _SHADERDB_KEYS, (), w + ".shaderdb")
        for k, v in sdb.items():
            _num(v, f"{w}.shaderdb.{k}")
    if d["conformance"] is not None:
        cf = _keys(d["conformance"], _CONF_KEYS, (), w + ".conformance")
        _str(cf["suite"], w + ".conformance.suite")
        for k in _CONF_KEYS[1:]:
            _num(cf[k], f"{w}.conformance.{k}", minimum=0)
    dev = d["device"]
    if not isinstance(dev, dict):
        raise FormatError(f"{w}.device: expected a table keyed by class")
    check_no_names(dev, w + ".device")
    for cls, row in dev.items():
        _enum(cls, CLASSES, f"{w}.device key")
        r = _keys(row, _DEVICE_KEYS, (), f"{w}.device.{cls}")
        _num(r["ratio"], f"{w}.device.{cls}.ratio", minimum=0)
        _num(r["noise_pct"], f"{w}.device.{cls}.noise_pct", minimum=0)
        _num(r["energy_ratio"], f"{w}.device.{cls}.energy_ratio", nullable=True, minimum=0)
    decision = _enum(d["decision"], DECISIONS, w + ".decision")
    stage, reason = d["refused_stage"], d["reason"]
    if decision == "refused":
        _enum(stage, GATE_STAGES, w + ".refused_stage")
        _str(reason, w + ".reason")
    else:
        if stage is not None or reason is not None:
            raise FormatError(f"{w}: refused_stage and reason must be null when accepted")
    return PatchRecord(
        id=pid,
        record_kind=_enum(d["record_kind"], RECORD_KINDS, w + ".record_kind"),
        console=_enum(d["console"], CONSOLES, w + ".console"),
        hypothesis=d["hypothesis"],
        variants=list(var),
        shaderdb=d["shaderdb"],
        conformance=d["conformance"],
        device=dev,
        decision=decision,
        refused_stage=stage,
        reason=reason,
    )


def dump_patch_record(path: Path, rec: PatchRecord) -> None:
    data = rec.to_dict()
    parse_patch_record(json.loads(json.dumps(data)))
    Path(path).write_text(json.dumps(data, indent=2) + "\n", encoding="utf-8")


def load_patch_record(path: Path) -> PatchRecord:
    return parse_patch_record(_read_json(path))


def _read_json(path: Path) -> dict:
    try:
        return json.loads(Path(path).read_text(encoding="utf-8"))
    except json.JSONDecodeError as e:
        raise FormatError(f"{path}: invalid JSON: {e}") from e
