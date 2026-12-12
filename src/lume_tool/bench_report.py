"""Scoreboard report of the Lume-only benchmark (lume-gpu tasks 1.4 and 1.8, spec `lume-benchmark`).

Only the Lume is measured (user decision of 2026-12-12): no factory system is read or compared.
Two reports, both aggregated Markdown with one line per class, with no game name, no id, no ROM
path and no per-game result (per-game numbers exist only inside this module while the report is
computed):

- baseline of a console (one set of runs): per class the frame time, the noise and the
  bottleneck (`gpu`, `cpu` or `sync`);
- before/after of a change (two sets of runs of the same console and segments: `before` is the
  baseline or the previous state, `after` is the state with the change).

Algorithm (D5, D12):
- Frame time of a run = mean frame time in ms (frame timestamps, or 1000 / mean fps). A run
  without V-Sync is excluded (spec: the Lume is always measured with V-Sync).
- Per game and set, the run means are averaged; the noise is max/min - 1 of the run means,
  and the game noise is the larger of the two sets. Class noise = geometric mean of
  (1 + game noise), minus 1. Energy and load noise are computed the same way.
- Game ratio = before ms / after ms (above 1: the change made the game faster). When both sets
  are at the panel cap (within their own noise), the ratio comes from energy (before / after mean
  power), then from CPU+GPU load, then it is 1, each step only when the previous one is within
  its noise.
- Class ratio = geometric mean of the game ratios. wins when > 1 + noise, loses when
  < 1 / (1 + noise), otherwise ties. Noise above 3% (or not measurable) makes it pending: two
  more runs per game are needed. One game may get worse when the class wins.
- The change is held back when any class loses.
"""
from __future__ import annotations

import math
import sys
from collections import Counter
from dataclasses import dataclass, field
from pathlib import Path

from lume_tool.bench_formats import (
    CLASSES,
    CONSOLES,
    FormatError,
    RunRecord,
    check_no_names,
    frame_time_stats,
    load_run_record,
)

NOISE_LIMIT = 0.03  # above this the class needs two more runs per game
EXTRA_RUNS = 2
BUSY_PCT = 85.0  # a core or the GPU at or above this is the bottleneck of a run

WIN, LOSE, TIE, PENDING = "wins", "loses", "ties", "pending"
VERDICT_PT = {WIN: "ganha", LOSE: "perde", TIE: "empata", PENDING: "pendente"}
BASELINE = "baseline"
COMPARE = "before-after"


# ---------------------------------------------------------------------------------------------
# Small statistics


def geomean(values: list[float]) -> float:
    return math.exp(sum(math.log(v) for v in values) / len(values))


def spread(values: list[float]) -> float | None:
    """max/min - 1 of the run means; None with fewer than two runs."""
    if len(values) < 2 or min(values) <= 0:
        return None
    return max(values) / min(values) - 1.0


def _mean(values: list[float]) -> float:
    return sum(values) / len(values)


def _geo_noise(values: list[float | None]) -> float | None:
    vals = [v for v in values if v is not None]
    return geomean([1.0 + v for v in vals]) - 1.0 if vals else None


# ---------------------------------------------------------------------------------------------
# One run


@dataclass
class _Run:
    ms: float
    p99_ms: float | None
    power_mw: float | None
    cpu_pct: float  # mean load over the cores
    busiest_pct: float  # load of the busiest core
    gpu_pct: float | None
    panel_hz: float | None
    rec: RunRecord


def _frame_ms(rec: RunRecord) -> tuple[float, float | None]:
    if rec.frame_ts_us is not None:
        return frame_time_stats(rec.frame_ts_us)
    fps = _mean(rec.fps_per_second)
    if fps <= 0:
        raise FormatError("run with a mean of 0 frames per second")
    return 1000.0 / fps, None


def _run_of(rec: RunRecord) -> _Run | None:
    """The run as the scoreboard counts it, or None when it must not count."""
    if not rec.vsync:
        return None  # always measured with V-Sync (spec)
    ms, p99 = _frame_ms(rec)
    power = rec.energy["mean_power_mw"] if rec.energy["discharging"] else None
    return _Run(ms, p99, power, _mean(rec.cpu_load_pct), max(rec.cpu_load_pct), rec.gpu_load_pct,
                rec.panel_hz, rec)


def _bottleneck(run: _Run) -> str:
    """`gpu`, `cpu` or `sync` (neither is busy: the game waits for the panel)."""
    gpu = run.gpu_pct if run.gpu_pct is not None else -1.0
    if gpu >= BUSY_PCT and gpu >= run.busiest_pct:
        return "gpu"
    if run.busiest_pct >= BUSY_PCT:
        return "cpu"
    return "sync"


@dataclass
class _Group:
    """The runs of one game in one set."""

    runs: list[_Run] = field(default_factory=list)

    @property
    def ms(self) -> float:
        return _mean([r.ms for r in self.runs])

    @property
    def ms_noise(self) -> float | None:
        return spread([r.ms for r in self.runs])

    @property
    def panel_hz(self) -> float | None:
        hz = {r.panel_hz for r in self.runs}
        return hz.pop() if len(hz) == 1 else None

    def power(self) -> float | None:
        vals = [r.power_mw for r in self.runs]
        return _mean(vals) if all(v is not None for v in vals) else None

    def power_noise(self) -> float | None:
        vals = [r.power_mw for r in self.runs]
        return spread(vals) if all(v is not None for v in vals) else None

    def load(self, with_gpu: bool) -> float:
        return _mean([r.cpu_pct + (r.gpu_pct if with_gpu else 0.0) for r in self.runs])

    def load_noise(self, with_gpu: bool) -> float | None:
        return spread([r.cpu_pct + (r.gpu_pct if with_gpu else 0.0) for r in self.runs])

    def has_gpu(self) -> bool:
        return all(r.gpu_pct is not None for r in self.runs)


def _groups(recs: list[RunRecord], cls: str) -> dict[str, _Group]:
    out: dict[str, _Group] = {}
    for r in recs:
        if r.bench_class != cls:
            continue
        run = _run_of(r)
        if run is not None:
            out.setdefault(r.bench_id, _Group()).runs.append(run)
    return out


def _within(ratio: float, noise: float | None) -> bool:
    n = noise or 0.0
    return 1.0 / (1.0 + n) <= ratio <= 1.0 + n


def _at_cap(g: _Group) -> bool:
    hz = g.panel_hz
    if not hz:
        return False
    return g.ms <= (1000.0 / hz) * (1.0 + (g.ms_noise or 0.0)) + 1e-9


def _pair_noise(a: float | None, b: float | None) -> float | None:
    vals = [v for v in (a, b) if v is not None]
    return max(vals) if vals else None


@dataclass
class _GameResult:
    ratio: float
    tiebreak: str  # "frame", "energy", "load" or "none"
    noise: float | None
    energy_noise: float | None
    load_noise: float | None


def _game_result(before: _Group, after: _Group) -> _GameResult:
    with_gpu = before.has_gpu() and after.has_gpu()
    noise = _pair_noise(before.ms_noise, after.ms_noise)
    pb, pa = before.power(), after.power()
    e_noise = _pair_noise(before.power_noise(), after.power_noise()) if pb and pa else None
    l_noise = _pair_noise(before.load_noise(with_gpu), after.load_noise(with_gpu))
    ratio, how = before.ms / after.ms, "frame"
    if _at_cap(before) and _at_cap(after):  # both at the panel ceiling: tie unless energy/load
        ratio, how = 1.0, "none"
        if pb and pa and not _within(pb / pa, e_noise):
            ratio, how = pb / pa, "energy"
        else:
            lb, la = before.load(with_gpu), after.load(with_gpu)
            if lb > 0 and la > 0 and not _within(lb / la, l_noise):
                ratio, how = lb / la, "load"
    return _GameResult(ratio, how, noise, e_noise, l_noise)


# ---------------------------------------------------------------------------------------------
# Classes


@dataclass
class ClassResult:
    cls: str
    games: int = 0
    # baseline
    ms: float | None = None  # geometric mean of the game frame times
    p99_ms: float | None = None
    cpu_pct: float | None = None  # busiest core, mean
    gpu_pct: float | None = None
    power_mw: float | None = None
    bottleneck: str | None = None
    # before/after
    verdict: str | None = None
    ratio: float | None = None
    tiebreaks: dict[str, int] = field(default_factory=dict)  # "energy"/"load"/"none" -> games
    extra_runs: int = 0  # runs per game still needed (pending by noise)
    # both
    noise: float | None = None
    energy_noise: float | None = None
    load_noise: float | None = None


@dataclass
class ConsoleReport:
    console: str
    mode: str  # BASELINE or COMPARE
    versions: list[str]  # Lume images of the runs (the baseline, or the `after` set)
    before_versions: list[str]
    classes: list[ClassResult]
    verdict: str  # baseline: "baseline"; compare: "gains", "neutral", "loses", "pending", "empty"
    failing: list[str]  # classes that lose
    pending: list[str]


def _baseline_class(cls: str, groups: dict[str, _Group]) -> ClassResult:
    runs = [r for g in groups.values() for r in g.runs]
    res = ClassResult(cls, games=len(groups))
    res.ms = geomean([g.ms for g in groups.values()])
    p99 = [r.p99_ms for r in runs if r.p99_ms is not None]
    gpu = [r.gpu_pct for r in runs if r.gpu_pct is not None]
    pwr = [r.power_mw for r in runs if r.power_mw is not None]
    res.p99_ms = _mean(p99) if p99 else None
    res.cpu_pct = _mean([r.busiest_pct for r in runs])
    res.gpu_pct = _mean(gpu) if gpu else None
    res.power_mw = _mean(pwr) if pwr else None
    res.noise = _geo_noise([g.ms_noise for g in groups.values()])
    res.energy_noise = _geo_noise([g.power_noise() for g in groups.values()])
    res.load_noise = _geo_noise([g.load_noise(g.has_gpu()) for g in groups.values()])
    counts = Counter(_bottleneck(r) for r in runs)
    res.bottleneck = max(("gpu", "cpu", "sync"), key=lambda b: counts[b])
    return res


def _compare_class(cls: str, before: dict[str, _Group], after: dict[str, _Group]) -> ClassResult:
    common = sorted(set(before) & set(after))
    res = ClassResult(cls, verdict=PENDING, games=len(common))
    if not common:
        return res  # no valid run of the same game on both sides: pending
    results = [_game_result(before[g], after[g]) for g in common]
    res.ratio = geomean([g.ratio for g in results])
    res.noise = _geo_noise([g.noise for g in results])
    res.energy_noise = _geo_noise([g.energy_noise for g in results])
    res.load_noise = _geo_noise([g.load_noise for g in results])
    for g in results:
        if g.tiebreak in ("energy", "load", "none"):
            res.tiebreaks[g.tiebreak] = res.tiebreaks.get(g.tiebreak, 0) + 1
    if res.noise is None or res.noise > NOISE_LIMIT:
        res.extra_runs = EXTRA_RUNS
    elif res.ratio > 1.0 + res.noise:
        res.verdict = WIN
    elif res.ratio < 1.0 / (1.0 + res.noise):
        res.verdict = LOSE
    else:
        res.verdict = TIE
    return res


def _check_set(records: list[RunRecord], console: str, label: str) -> None:
    other = sorted({r.console for r in records if r.console != console})
    if other:
        raise FormatError(f"records of another console in the {console} {label} set: {other}")


def _check_same_segments(before: list[RunRecord], after: list[RunRecord]) -> None:
    """The same segment, with the same length, before and after (spec)."""
    seen = {r.bench_id: (r.bench_class, r.measure_s) for r in before}
    for r in after:
        old = seen.get(r.bench_id)
        if old is not None and old != (r.bench_class, r.measure_s):
            raise FormatError("a segment differs between the before and after sets "
                              "(class or measured length)")


def _versions(records: list[RunRecord]) -> list[str]:
    return sorted({r.system["version"] for r in records})


def build_report(records: list[RunRecord], console: str,
                 before: list[RunRecord] | None = None) -> ConsoleReport:
    """Baseline of `console` from `records`, or before/after when `before` is given."""
    if console not in CONSOLES:
        raise FormatError(f"unknown console '{console}'")
    _check_set(records, console, "after" if before is not None else "baseline")
    if before is None:
        classes = [_baseline_class(c, g) for c in CLASSES if (g := _groups(records, c))]
        return ConsoleReport(console, BASELINE, _versions(records), [], classes, BASELINE, [], [])
    _check_set(before, console, "before")
    _check_same_segments(before, records)
    present = [c for c in CLASSES
               if any(r.bench_class == c for r in records)
               or any(r.bench_class == c for r in before)]
    classes = [_compare_class(c, _groups(before, c), _groups(records, c)) for c in present]
    failing = [c.cls for c in classes if c.verdict == LOSE]
    pending = [c.cls for c in classes if c.verdict == PENDING]
    if failing:
        verdict = "loses"
    elif pending:
        verdict = "pending"
    elif not classes:
        verdict = "empty"
    elif any(c.verdict == WIN for c in classes):
        verdict = "gains"
    else:
        verdict = "neutral"
    return ConsoleReport(console, COMPARE, _versions(records), _versions(before), classes,
                         verdict, failing, pending)


# ---------------------------------------------------------------------------------------------
# Markdown


def _pct(v: float | None) -> str:
    return "n/d" if v is None else f"{v * 100:.1f}%"


def _tiebreak_text(c: ClassResult) -> str:
    parts = []
    if c.tiebreaks.get("energy"):
        parts.append(f"energia em {c.tiebreaks['energy']}")
    if c.tiebreaks.get("load"):
        parts.append(f"carga em {c.tiebreaks['load']}")
    if c.tiebreaks.get("none"):
        parts.append(f"empate completo em {c.tiebreaks['none']}")
    return ", ".join(parts) if parts else "não usado"


def _verdict_text(c: ClassResult) -> str:
    text = VERDICT_PT[c.verdict]
    if c.verdict == PENDING:
        if c.ratio is None:
            return text + " (nenhum jogo com execução válida antes e depois)"
        why = "ruído indisponível" if c.noise is None else "ruído acima de 3%"
        return text + f" ({why}: mais {c.extra_runs} execuções por jogo)"
    return text


def _render_baseline(rep: ConsoleReport) -> list[str]:
    L = [
        f"# Linha de base do {rep.console.upper()}: Lume",
        "",
        "Gerado por `lume bench report`. Agregado por classe: sem nome de jogo, sem caminho de "
        "ROM e sem resultado por jogo.",
        "",
        f"- Lume: {', '.join(rep.versions) or 'sem medição'}",
        "",
        "Tempo de quadro = média geométrica entre os jogos da classe. CPU = núcleo mais ocupado "
        "(média). Gargalo: `gpu` ou `cpu` com 85% ou mais de uso, `sync` quando nenhum dos dois "
        "está ocupado (o jogo espera o painel).",
        "",
        "| Classe | Jogos | Quadro (ms) | p99 (ms) | Ruído (quadro / energia / carga) | "
        "CPU | GPU | Potência | Gargalo |",
        "|---|---|---|---|---|---|---|---|---|",
    ]
    for c in rep.classes:
        p99 = "n/d" if c.p99_ms is None else f"{c.p99_ms:.2f}"
        gpu = "n/d" if c.gpu_pct is None else f"{c.gpu_pct:.1f}%"
        pwr = "n/d" if c.power_mw is None else f"{c.power_mw:.0f} mW"
        noise = f"{_pct(c.noise)} / {_pct(c.energy_noise)} / {_pct(c.load_noise)}"
        L.append(f"| {c.cls} | {c.games} | {c.ms:.2f} | {p99} | {noise} | {c.cpu_pct:.1f}% | "
                 f"{gpu} | {pwr} | {c.bottleneck} |")
    return L


def _render_compare(rep: ConsoleReport) -> list[str]:
    verdict_pt = {
        "gains": "ganha (nenhuma classe perde, ao menos uma ganha)",
        "neutral": "neutra (nenhuma classe ganha nem perde)",
        "loses": "perde (classes: " + ", ".join(rep.failing) + "); a mudança não entra",
        "pending": "pendente (classes: " + ", ".join(rep.pending) + ")",
        "empty": "sem classe medida",
    }[rep.verdict]
    return [
        f"# Antes e depois no {rep.console.upper()}: Lume",
        "",
        "Gerado por `lume bench report --before`. Agregado por classe: sem nome de jogo, sem "
        "caminho de ROM e sem resultado por jogo.",
        "",
        f"- Antes: {', '.join(rep.before_versions) or 'sem medição'}",
        f"- Depois: {', '.join(rep.versions) or 'sem medição'}",
        f"- Veredito da mudança: {verdict_pt}",
        "",
        "Razão = tempo de quadro de antes sobre o de depois (média geométrica entre os jogos da "
        "classe); acima de 1 a mudança deixa a classe mais rápida.",
        "",
        "| Classe | Jogos | Razão média | Ruído (quadro / energia / carga) | Desempate | "
        "Veredito |",
        "|---|---|---|---|---|---|",
        *[
            f"| {c.cls} | {c.games} | {'n/d' if c.ratio is None else f'{c.ratio:.3f}'} | "
            f"{_pct(c.noise)} / {_pct(c.energy_noise)} / {_pct(c.load_noise)} | "
            f"{_tiebreak_text(c)} | {_verdict_text(c)} |"
            for c in rep.classes
        ],
    ]


def render_markdown(rep: ConsoleReport) -> str:
    lines = _render_baseline(rep) if rep.mode == BASELINE else _render_compare(rep)
    return "\n".join(lines) + "\n"


def check_report_text(text: str) -> None:
    """Raises FormatError when the report shows a ROM file name or a path."""
    check_no_names(text, "report")


# ---------------------------------------------------------------------------------------------
# Files and CLI


def load_runs(runs_dir: Path, console: str) -> list[RunRecord]:
    files = sorted(Path(runs_dir).rglob("*.json"))
    if not files:
        raise FormatError(f"{runs_dir}: no run records (*.json)")
    recs = [load_run_record(f) for f in files]
    other = sorted({r.console for r in recs if r.console != console})
    if other:
        raise FormatError(f"{runs_dir}: records of another console: {other}")
    return recs


def default_out(console: str, compare: bool) -> Path:
    from lume_tool.paths import REPO_ROOT

    name = f"{console}-compare.md" if compare else f"{console}.md"
    return REPO_ROOT / "docs" / "benchmark" / name


def write_report(runs_dir: Path, console: str, out: Path | None = None,
                 before_dir: Path | None = None) -> tuple[Path, ConsoleReport]:
    before = load_runs(before_dir, console) if before_dir else None
    rep = build_report(load_runs(runs_dir, console), console, before)
    text = render_markdown(rep)
    check_report_text(text)  # never write what shows a name or a path
    path = Path(out) if out else default_out(console, before is not None)
    path.parent.mkdir(parents=True, exist_ok=True)
    path.write_text(text, encoding="utf-8")
    return path, rep


def main_bench_report(console: str, runs_dir: Path, out: Path | None,
                      before_dir: Path | None = None) -> int:
    try:
        path, rep = write_report(runs_dir, console, out, before_dir)
    except FormatError as e:
        print(f"error: {e}", file=sys.stderr)
        return 1
    print(f"{path}: {rep.mode} verdict {rep.verdict}")
    return 0
