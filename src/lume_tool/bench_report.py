"""Scoreboard report of the factory benchmark (lume-gpu task 1.4, spec `factory-benchmark`).

Input: run records (bench_formats.RunRecord) of one console, on both systems. Output: an
aggregated Markdown report, one line per class, with no game name, no id, no ROM path and no
per-game result. Per-game numbers exist only inside this module while the report is computed.

Algorithm (D5, D12):
- Frame time of a run = mean frame time in ms (frame timestamps, or 1000 / mean fps). A factory
  run without V-Sync is capped at the panel period and flagged "tearing". A Lume run without
  V-Sync is excluded.
- Per game and system, the run means are averaged; the noise is max/min - 1 of the run means,
  and the game noise is the larger of the two systems. Class noise = geometric mean of
  (1 + game noise), minus 1. Energy and load noise are computed the same way.
- A Lume run with any clock above the factory maximum of the console goes to a separate line
  and not to the criterion.
- Game ratio = factory ms / Lume ms. When both systems are at the panel cap (within their own
  noise), the ratio comes from energy (factory / Lume mean power), then from CPU+GPU load, then
  it is 1, each step only when the previous one is within its noise.
- Class ratio = geometric mean of the game ratios. wins when > 1 + noise, loses when
  < 1 / (1 + noise), otherwise ties. Noise above 3% (or not measurable) makes it pending: two
  more runs per game are needed. A class with no factory run is "no comparison".
- The console passes only when every comparable class wins.
"""
from __future__ import annotations

import math
import sys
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
CLOCK_KEYS = (("cpu_max_mhz", "CPU"), ("gpu_max_mhz", "GPU"), ("dram_max_mhz", "DRAM"))
FACTORY_LABEL = {"emuelec": "EmuELEC", "arkos": "ArkOS"}

WIN, LOSE, TIE, PENDING, NO_COMPARISON = "wins", "loses", "ties", "pending", "no-comparison"
VERDICT_PT = {WIN: "ganha", LOSE: "perde", TIE: "empata", PENDING: "pendente",
              NO_COMPARISON: "sem comparação"}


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


# ---------------------------------------------------------------------------------------------
# One run


@dataclass
class _Run:
    ms: float
    p99_ms: float | None
    tearing: bool
    power_mw: float | None
    cpu_pct: float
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
    factory = rec.system["kind"] == "factory"
    if not factory and not rec.vsync:
        return None  # Lume is always measured with V-Sync (spec: comparison fairness)
    ms, p99 = _frame_ms(rec)
    tearing = rec.tearing
    if factory and not rec.vsync and rec.panel_hz:
        period = 1000.0 / rec.panel_hz
        if ms < period:  # above the panel rate: the extra frames were never shown
            ms, tearing = period, True
            if p99 is not None:
                p99 = max(p99, period)
    power = rec.energy["mean_power_mw"] if rec.energy["discharging"] else None
    return _Run(ms, p99, tearing, power, _mean(rec.cpu_load_pct), rec.gpu_load_pct,
                rec.panel_hz, rec)


@dataclass
class _Group:
    """The runs of one game on one system (and one clock group)."""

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
    tearing: bool


def _game_result(f: _Group, lu: _Group) -> _GameResult:
    with_gpu = f.has_gpu() and lu.has_gpu()
    noise = _pair_noise(f.ms_noise, lu.ms_noise)
    pf, pl = f.power(), lu.power()
    e_noise = _pair_noise(f.power_noise(), lu.power_noise()) if pf and pl else None
    l_noise = _pair_noise(f.load_noise(with_gpu), lu.load_noise(with_gpu))
    tearing = any(r.tearing for r in f.runs)
    ratio, how = f.ms / lu.ms, "frame"
    if _at_cap(f) and _at_cap(lu):
        ratio, how = 1.0, "none"
        if pf and pl and not _within(pf / pl, e_noise):
            ratio, how = pf / pl, "energy"
        else:
            lf, ll = f.load(with_gpu), lu.load(with_gpu)
            if lf > 0 and ll > 0 and not _within(lf / ll, l_noise):
                ratio, how = lf / ll, "load"
    return _GameResult(ratio, how, noise, e_noise, l_noise, tearing)


# ---------------------------------------------------------------------------------------------
# Classes


@dataclass
class ClassResult:
    cls: str
    verdict: str
    ratio: float | None = None
    noise: float | None = None
    energy_noise: float | None = None
    load_noise: float | None = None
    tiebreaks: dict[str, int] = field(default_factory=dict)  # "energy"/"load"/"none" -> games
    games: int = 0
    extra_runs: int = 0  # runs per game still needed (pending by noise)
    factors: list[str] = field(default_factory=list)
    over_clock_ratio: float | None = None  # Lume above the factory clock: apart from criterion
    over_clock_games: int = 0
    lume_summary: dict | None = None  # for "no comparison"


@dataclass
class ConsoleReport:
    console: str
    lume_versions: list[str]
    factory_ids: list[str]
    classes: list[ClassResult]
    verdict: str  # "passes", "fails", "pending", "no-comparison"
    failing: list[str]
    pending: list[str]


def _clock_max(runs: list[RunRecord], key: str) -> float | None:
    vals = [r.clocks[key] for r in runs if r.clocks[key] is not None]
    return max(vals) if vals else None


def _over_clock(rec: RunRecord, factory_max: dict[str, float | None]) -> bool:
    for key, _ in CLOCK_KEYS:
        fm, lm = factory_max[key], rec.clocks[key]
        if fm is not None and lm is not None and lm > fm:
            return True
    return False


def _mhz(v: float) -> str:
    return f"{v:g} MHz"


def _factors(f_recs: list[RunRecord], l_recs: list[RunRecord], tearing_games: int) -> list[str]:
    out: list[str] = []
    for key, label in CLOCK_KEYS:
        fm, lm = _clock_max(f_recs, key), _clock_max(l_recs, key)
        if fm is not None and lm is not None and fm > lm:
            out.append(f"clock de {label} do original maior ({_mhz(fm)} contra {_mhz(lm)})")
    fh = {r.panel_hz for r in f_recs if r.panel_hz}
    lh = {r.panel_hz for r in l_recs if r.panel_hz}
    if fh and lh and fh != lh:
        fs = "/".join(f"{h:g}" for h in sorted(fh))
        ls = "/".join(f"{h:g}" for h in sorted(lh))
        out.append(f"taxa do painel diferente ({fs} Hz no original, {ls} Hz no Lume)")
    if tearing_games:
        out.append(f"original sem V-Sync limitado à taxa do painel em {tearing_games} jogo(s)")
    return out


def _geo_noise(values: list[float | None]) -> float | None:
    vals = [v for v in values if v is not None]
    return geomean([1.0 + v for v in vals]) - 1.0 if vals else None


def _lume_summary(runs: list[_Run]) -> dict:
    p99 = [r.p99_ms for r in runs if r.p99_ms is not None]
    gpu = [r.gpu_pct for r in runs if r.gpu_pct is not None]
    pwr = [r.power_mw for r in runs if r.power_mw is not None]
    return {
        "ms": geomean([r.ms for r in runs]),
        "p99_ms": _mean(p99) if p99 else None,
        "cpu_pct": _mean([r.cpu_pct for r in runs]),
        "gpu_pct": _mean(gpu) if gpu else None,
        "power_mw": _mean(pwr) if pwr else None,
    }


def _class_result(cls: str, recs: list[RunRecord],
                  factory_max: dict[str, float | None]) -> ClassResult:
    f_recs = [r for r in recs if r.system["kind"] == "factory"]
    l_recs = [r for r in recs if r.system["kind"] == "lume"]
    lume_runs = [(r, _run_of(r)) for r in l_recs]
    l_valid = [(r, x) for r, x in lume_runs if x is not None]
    if not f_recs:
        res = ClassResult(cls, NO_COMPARISON)
        if l_valid:
            res.lume_summary = _lume_summary([x for _, x in l_valid])
        return res

    f_groups: dict[str, _Group] = {}
    for r in f_recs:
        f_groups.setdefault(r.bench_id, _Group()).runs.append(_run_of(r))  # type: ignore[arg-type]
    l_in: dict[str, _Group] = {}
    l_out: dict[str, _Group] = {}
    for r, x in l_valid:
        target = l_out if _over_clock(r, factory_max) else l_in
        target.setdefault(r.bench_id, _Group()).runs.append(x)

    results = [_game_result(f_groups[g], l_in[g]) for g in sorted(l_in) if g in f_groups]
    over = [_game_result(f_groups[g], l_out[g]) for g in sorted(l_out) if g in f_groups]
    res = ClassResult(cls, PENDING, games=len(results), over_clock_games=len(over))
    tearing = sum(1 for g in f_groups.values() if any(r.tearing for r in g.runs))
    res.factors = _factors(f_recs, [r for r, _ in l_valid], tearing)
    if over:
        res.over_clock_ratio = geomean([o.ratio for o in over])
    if not results:
        return res  # no valid Lume run inside the factory clock: pending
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


def build_report(records: list[RunRecord], console: str) -> ConsoleReport:
    if console not in CONSOLES:
        raise FormatError(f"unknown console '{console}'")
    other = sorted({r.console for r in records if r.console != console})
    if other:
        raise FormatError(f"records of another console in the {console} report: {other}")
    f_recs = [r for r in records if r.system["kind"] == "factory"]
    factory_max = {k: _clock_max(f_recs, k) for k, _ in CLOCK_KEYS}
    classes = [
        _class_result(c, [r for r in records if r.bench_class == c], factory_max)
        for c in CLASSES
        if any(r.bench_class == c for r in records)
    ]
    comparable = [c for c in classes if c.verdict != NO_COMPARISON]
    failing = [c.cls for c in comparable if c.verdict in (LOSE, TIE)]
    pending = [c.cls for c in comparable if c.verdict == PENDING]
    if failing:
        verdict = "fails"
    elif pending:
        verdict = "pending"
    elif comparable:
        verdict = "passes"
    else:
        verdict = "no-comparison"
    lume_versions = sorted({r.system["version"] for r in records if r.system["kind"] == "lume"})
    factory_ids = sorted(
        {f"{FACTORY_LABEL.get(r.system['os'], r.system['os'])} {r.system['version']}"
         for r in f_recs}
    )
    return ConsoleReport(console, lume_versions, factory_ids, classes, verdict, failing, pending)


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
            return text + " (sem execução válida do Lume dentro do clock do original)"
        why = "ruído indisponível" if c.noise is None else "ruído acima de 3%"
        return text + f" ({why}: mais {c.extra_runs} execuções por jogo)"
    return text


def render_markdown(rep: ConsoleReport) -> str:
    verdict_pt = {
        "passes": "passa (toda classe comparável ganha)",
        "fails": "não passa (classes: " + ", ".join(rep.failing) + ")",
        "pending": "pendente (classes: " + ", ".join(rep.pending) + ")",
        "no-comparison": "sem comparação (nenhuma classe comparável)",
    }[rep.verdict]
    L = [
        f"# Placar do {rep.console.upper()}: Lume contra o sistema de fábrica",
        "",
        "Gerado por `lume bench report`. Agregado por classe: sem nome de jogo, sem caminho de "
        "ROM e sem resultado por jogo.",
        "",
        f"- Lume: {', '.join(rep.lume_versions) or 'sem medição'}",
        f"- Original: {', '.join(rep.factory_ids) or 'sem medição'}",
        f"- Veredito do console: {verdict_pt}",
        "",
        "Razão = tempo de quadro do original sobre o do Lume (média geométrica entre os jogos "
        "da classe); acima de 1 o Lume é mais rápido.",
        "",
        "| Classe | Jogos | Razão média | Ruído (quadro / energia / carga) | Desempate | "
        "Veredito | Fatores explicados |",
        "|---|---|---|---|---|---|---|",
    ]
    for c in rep.classes:
        if c.verdict == NO_COMPARISON:
            continue
        ratio = "n/d" if c.ratio is None else f"{c.ratio:.3f}"
        noise = f"{_pct(c.noise)} / {_pct(c.energy_noise)} / {_pct(c.load_noise)}"
        factors = "; ".join(c.factors) or "nenhum"
        L.append(f"| {c.cls} | {c.games} | {ratio} | {noise} | {_tiebreak_text(c)} | "
                 f"{_verdict_text(c)} | {factors} |")
    over = [c for c in rep.classes if c.over_clock_games]
    if over:
        L += ["", "## Lume com clock acima do máximo do original (fora do critério)", ""]
        for c in over:
            L.append(f"- {c.cls}: razão {c.over_clock_ratio:.3f} em {c.over_clock_games} "
                     "jogo(s); não conta para o veredito")
    nocmp = [c for c in rep.classes if c.verdict == NO_COMPARISON]
    if nocmp:
        L += ["", "## Classes sem comparação (o original não roda; só o Lume medido)", ""]
        for c in nocmp:
            s = c.lume_summary
            if s is None:
                L.append(f"- {c.cls}: sem comparação, sem medição válida do Lume")
                continue
            bits = [f"tempo de quadro {s['ms']:.2f} ms (média geométrica)"]
            if s["p99_ms"] is not None:
                bits.append(f"p99 {s['p99_ms']:.2f} ms")
            bits.append(f"CPU {s['cpu_pct']:.1f}%")
            if s["gpu_pct"] is not None:
                bits.append(f"GPU {s['gpu_pct']:.1f}%")
            if s["power_mw"] is not None:
                bits.append(f"potência {s['power_mw']:.0f} mW")
            L.append(f"- {c.cls}: sem comparação; Lume: " + ", ".join(bits))
    return "\n".join(L) + "\n"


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


def write_report(runs_dir: Path, console: str, out: Path | None = None) -> tuple[Path, ConsoleReport]:
    from lume_tool.paths import REPO_ROOT

    rep = build_report(load_runs(runs_dir, console), console)
    text = render_markdown(rep)
    check_report_text(text)  # never write what shows a name or a path
    path = Path(out) if out else REPO_ROOT / "docs" / "benchmark" / f"{console}.md"
    path.parent.mkdir(parents=True, exist_ok=True)
    path.write_text(text, encoding="utf-8")
    return path, rep


def main_bench_report(console: str, runs_dir: Path, out: Path | None) -> int:
    try:
        path, rep = write_report(runs_dir, console, out)
    except FormatError as e:
        print(f"error: {e}", file=sys.stderr)
        return 1
    print(f"{path}: console verdict {rep.verdict}")
    return 0
