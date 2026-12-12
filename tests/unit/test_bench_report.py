"""Scoreboard report (lume-gpu tasks 1.4 and 1.8): the baseline of a console and the before/after
of a change, Lume only. Class verdicts, noise, tie-break at the panel ceiling, no names, and no
command or script that talks to a factory system."""
from __future__ import annotations

import dataclasses
from pathlib import Path

import pytest

from lume_tool import bench_formats as bf
from lume_tool import bench_report as br
from lume_tool.paths import REPO_ROOT


def gid(n: int) -> str:
    return f"{n:08x}"


def mk(cls: str, game: int, fps: float, run: int = 0, *, power: float | None = 2000.0,
       cpu: float = 40.0, gpu: float | None = None, panel: float | None = 60.0,
       vsync: bool = True, console: str = "r36s", version: str = "20261201-000000",
       measure_s: int = 60) -> bf.RunRecord:
    d = {
        "schema_version": 1, "bench_id": gid(game), "bench_class": cls, "console": console,
        "run_index": run,
        "system": {"kind": "lume", "os": "lume", "version": version, "kernel": "6.12.1"},
        "methods": {"frame_time": "retroarch-status",
                    "gpu_load": "none" if gpu is None else "devfreq", "energy": "power-supply"},
        "clocks": {"cpu_max_mhz": 1296, "gpu_max_mhz": 384, "dram_max_mhz": None},
        "panel_hz": panel, "vsync": vsync, "tearing": False, "warmup_s": 10,
        "measure_s": measure_s,
        "frame_ts_us": None, "fps_per_second": [fps, fps, fps], "cpu_load_pct": [cpu, cpu],
        "gpu_load_pct": gpu, "energy": {"mean_power_mw": power, "discharging": power is not None},
        "start": {"temp_c": 38.0, "battery_pct": 70, "brightness_pct": 50},
    }
    return bf.parse_run_record(d)


def pair(cls: str, game: int, b_fps: float, a_fps: float, *, a_noise: float = 0.001, **kw):
    """(before runs, after runs) of one game: two runs each; the after runs differ by a_noise."""
    before = [mk(cls, game, b_fps * (1 + 0.001 * i), i, version="20261201-000000", **kw)
              for i in range(2)]
    after = [mk(cls, game, a_fps / (1 + a_noise * i), i, version="20261212-000000", **kw)
             for i in range(2)]
    return before, after


def many(cls: str, games, b_fps: float, a_fps: float, **kw):
    before, after = [], []
    for g in games:
        b, a = pair(cls, g, b_fps, a_fps, **kw)
        before += b
        after += a
    return before, after


def report(before, after, console: str = "r36s") -> br.ConsoleReport:
    return br.build_report(after, console, before)


def cls_of(rep: br.ConsoleReport, name: str) -> br.ClassResult:
    return next(c for c in rep.classes if c.cls == name)


# -- before/after verdicts ---------------------------------------------------------------------


def test_class_that_wins():
    rep = report(*many("2d", range(3), 30, 36))
    c = cls_of(rep, "2d")
    assert c.verdict == br.WIN
    # ratio is before frame time over after frame time: 36 fps after is faster than 30 before
    assert c.ratio == pytest.approx(1.2, rel=0.01)
    assert rep.verdict == "gains" and rep.failing == []


def test_class_wins_with_a_losing_game():
    b1, a1 = many("arcade", (0, 1), 30, 39)
    b2, a2 = pair("arcade", 2, 30, 27)
    c = cls_of(report(b1 + b2, a1 + a2), "arcade")
    assert c.verdict == br.WIN and c.ratio > 1.0


def test_class_that_loses_holds_the_change_back():
    rep = report(*many("psp", range(2), 30, 24))
    assert cls_of(rep, "psp").verdict == br.LOSE
    assert rep.verdict == "loses" and rep.failing == ["psp"]
    md = br.render_markdown(rep)
    assert "psp" in md and "a mudança não entra" in md


def test_a_losing_class_outweighs_a_winning_one():
    b1, a1 = many("2d", range(2), 30, 36)
    b2, a2 = many("psp", range(10, 12), 30, 24)
    rep = report(b1 + b2, a1 + a2)
    assert rep.verdict == "loses" and rep.failing == ["psp"]


def test_class_inside_the_noise_is_a_tie():
    # 1% faster after, class noise 2%
    rep = report(*many("ps1", range(2), 30, 30.3, a_noise=0.02))
    c = cls_of(rep, "ps1")
    assert c.noise == pytest.approx(0.02, abs=0.002)
    assert c.verdict == br.TIE
    assert rep.verdict == "neutral"


def test_high_noise_asks_two_more_runs():
    rep = report(*many("ps1", range(2), 30, 36, a_noise=0.10))
    c = cls_of(rep, "ps1")
    assert c.verdict == br.PENDING and c.extra_runs == 2
    assert rep.verdict == "pending" and rep.pending == ["ps1"]
    assert "mais 2 execuções" in br.render_markdown(rep)


def test_single_run_has_no_noise_and_is_pending():
    c = cls_of(report([mk("2d", 0, 30)], [mk("2d", 0, 36)]), "2d")
    assert c.noise is None and c.verdict == br.PENDING


def test_game_missing_on_one_side_does_not_count():
    b, a = many("2d", range(2), 30, 36)
    a = [r for r in a if r.bench_id != gid(1)]
    assert cls_of(report(b, a), "2d").games == 1


def test_class_without_a_common_game_is_pending():
    b = [r for g in range(2) for r in pair("2d", g, 30, 36)[0]]
    a = [r for g in range(5, 7) for r in pair("2d", g, 30, 36)[1]]
    c = cls_of(report(b, a), "2d")
    assert c.games == 0 and c.verdict == br.PENDING and c.ratio is None
    assert "nenhum jogo" in br.render_markdown(report(b, a))


# -- tie-break at the panel ceiling ------------------------------------------------------------


def cap_pair(game: int, b_power: float, a_power: float, b_cpu=40.0, a_cpu=40.0,
             b_noise=0.001, a_noise=0.001):
    before = [mk("2d", game, 60.0, i, power=b_power * (1 + b_noise * i), cpu=b_cpu)
              for i in range(2)]
    after = [mk("2d", game, 60.0, i, power=a_power * (1 + a_noise * i), cpu=a_cpu)
             for i in range(2)]
    return before, after


def test_tie_break_by_energy_wins_for_the_change():
    rep = report(*cap_pair(0, 3000, 2000))
    c = cls_of(rep, "2d")
    assert c.tiebreaks == {"energy": 1}
    assert c.ratio == pytest.approx(1.5, rel=0.01) and c.verdict == br.WIN


def test_tie_break_by_load_when_energy_is_inside_the_noise():
    rep = report(*cap_pair(0, 2000, 2010, b_cpu=60.0, a_cpu=40.0, b_noise=0.05, a_noise=0.05))
    c = cls_of(rep, "2d")
    assert c.tiebreaks == {"load": 1} and c.ratio == pytest.approx(1.5, rel=0.01)


def test_complete_tie_gives_ratio_one():
    b0, a0 = cap_pair(0, 2000, 2000, b_noise=0.05, a_noise=0.05)
    b1, a1 = cap_pair(1, 2000, 2010, b_noise=0.05, a_noise=0.05)
    c = cls_of(report(b0 + b1, a0 + a1), "2d")
    assert c.tiebreaks == {"none": 2} and c.ratio == pytest.approx(1.0)
    assert c.verdict == br.TIE


def test_worse_energy_at_the_ceiling_loses():
    c = cls_of(report(*cap_pair(0, 2000, 3000)), "2d")
    assert c.ratio < 1.0 and c.verdict == br.LOSE


def test_energy_not_used_away_from_the_ceiling():
    c = cls_of(report(*many("2d", range(2), 30, 36, power=2000.0)), "2d")
    assert c.tiebreaks == {}  # away from the ceiling the frame time ratio decides
    assert c.ratio == pytest.approx(1.2, rel=0.01)


# -- V-Sync, consoles and segments -------------------------------------------------------------


def test_runs_without_vsync_are_excluded():
    b = [mk("2d", 0, 30, i) for i in range(2)]
    a = [mk("2d", 0, 60, i, vsync=False) for i in range(2)]
    c = cls_of(report(b, a), "2d")
    assert c.games == 0 and c.verdict == br.PENDING


def test_records_of_another_console_are_refused():
    with pytest.raises(bf.FormatError):
        report([mk("2d", 0, 30)], [mk("2d", 0, 30, console="ga36")], "r36s")
    with pytest.raises(bf.FormatError):
        br.build_report([mk("2d", 0, 30, console="ga36")], "r36s")


def test_the_same_segment_with_another_length_is_refused():
    with pytest.raises(bf.FormatError, match="segment differs"):
        report([mk("2d", 0, 30)], [mk("2d", 0, 36, measure_s=30)])


# -- baseline ----------------------------------------------------------------------------------


def test_baseline_has_frame_time_noise_and_bottleneck_per_class():
    runs = []
    for g in range(2):  # GPU bound: the GPU is the busiest resource
        runs += [mk("psp", g, 25 / (1 + 0.01 * i), i, gpu=95.0, cpu=50.0) for i in range(2)]
    for g in range(10, 12):  # CPU bound: one core is above 85%
        runs += [mk("ps1", g, 50, i, gpu=30.0, cpu=90.0) for i in range(2)]
    for g in range(20, 22):  # waits for the panel
        runs += [mk("2d", g, 60, i, gpu=10.0, cpu=20.0) for i in range(2)]
    rep = br.build_report(runs, "r36s")
    assert rep.mode == br.BASELINE and rep.verdict == br.BASELINE
    psp, ps1, d2 = cls_of(rep, "psp"), cls_of(rep, "ps1"), cls_of(rep, "2d")
    assert (psp.bottleneck, ps1.bottleneck, d2.bottleneck) == ("gpu", "cpu", "sync")
    assert psp.ms == pytest.approx(40.0, rel=0.01) and psp.noise == pytest.approx(0.01, abs=0.002)
    assert psp.games == 2 and psp.verdict is None and psp.ratio is None
    md = br.render_markdown(rep)
    assert md.startswith("# Linha de base do R36S")
    assert "| psp | 2 |" in md and "gpu |" in md and "Lume: 20261201-000000" in md


def test_baseline_without_gpu_load_still_reports():
    runs = [mk("2d", 0, 60, i, gpu=None, cpu=95.0) for i in range(2)]
    c = cls_of(br.build_report(runs, "r36s"), "2d")
    assert c.gpu_pct is None and c.bottleneck == "cpu"
    assert "n/d" in br.render_markdown(br.build_report(runs, "r36s"))


# -- aggregated output without names -----------------------------------------------------------


def test_markdown_has_one_line_per_class_and_no_ids_or_names():
    b1, a1 = many("2d", range(2), 30, 36)
    b2, a2 = many("psp", range(10, 12), 30, 24)
    rep = report(b1 + b2, a1 + a2)
    md = br.render_markdown(rep)
    br.check_report_text(md)
    assert md.count("| 2d |") == 1 and md.count("| psp |") == 1
    for g in (0, 1, 10, 11):
        assert gid(g) not in md
    assert "Antes: 20261201-000000" in md and "Depois: 20261212-000000" in md
    base = br.render_markdown(br.build_report(b1 + b2, "r36s"))
    br.check_report_text(base)
    for g in (0, 1, 10, 11):
        assert gid(g) not in base


@pytest.mark.parametrize("planted", ["/roms/psp/some-game", "Some Game.zip", "C:\\roms\\x"])
@pytest.mark.parametrize("mode", ["baseline", "compare"])
def test_a_rom_name_or_path_in_the_output_makes_it_fail(planted: str, mode: str):
    before, after = many("2d", range(2), 30, 36)
    after = [dataclasses.replace(r, system={**r.system, "version": f"v1 {planted}"})
             for r in after]
    rep = report(before, after) if mode == "compare" else br.build_report(after, "r36s")
    with pytest.raises(bf.FormatError):
        br.check_report_text(br.render_markdown(rep))


def write_dir(d: Path, recs) -> Path:
    d.mkdir()
    for i, r in enumerate(recs):
        bf.dump_run_record(d / f"{i}.json", r)
    return d


def test_write_report_baseline_and_compare(tmp_path: Path):
    before, after = many("2d", range(2), 30, 36)
    b_dir, a_dir = write_dir(tmp_path / "before", before), write_dir(tmp_path / "after", after)
    path, rep = br.write_report(a_dir, "r36s", tmp_path / "base.md")
    assert path.exists() and rep.mode == br.BASELINE
    path, rep = br.write_report(a_dir, "r36s", tmp_path / "cmp.md", b_dir)
    assert path.exists() and rep.verdict == "gains"
    assert br.default_out("r36s", False).name == "r36s.md"
    assert br.default_out("r36s", True).name == "r36s-compare.md"


def test_a_record_with_a_name_is_refused_before_any_report(tmp_path: Path):
    recs = pair("2d", 0, 30, 36)[1]
    bad = bf.RunRecord(**{**recs[0].__dict__, "system": {**recs[0].system, "version": "x.iso"}})
    with pytest.raises(bf.FormatError):
        bf.dump_run_record(tmp_path / "bad.json", bad)
    assert not (tmp_path / "bad.json").exists()


def test_write_report_check_blocks_a_leaking_text(tmp_path: Path, monkeypatch):
    runs = write_dir(tmp_path / "runs", pair("2d", 0, 30, 36)[1])
    real = br.render_markdown
    monkeypatch.setattr(br, "render_markdown", lambda rep: real(rep) + "\n- /roms/psp/game.cue\n")
    out = tmp_path / "leak.md"
    with pytest.raises(bf.FormatError):
        br.write_report(runs, "r36s", out)
    assert not out.exists()


def test_cli_entry(tmp_path: Path, capsys):
    from lume_tool import cli

    before, after = many("2d", range(2), 30, 36)
    b_dir, a_dir = write_dir(tmp_path / "before", before), write_dir(tmp_path / "after", after)
    out = tmp_path / "base.md"
    assert cli.main(["bench", "report", "--console", "r36s", str(a_dir), "--out", str(out)]) == 0
    assert "baseline verdict baseline" in capsys.readouterr().out
    assert out.read_text(encoding="utf-8").startswith("# Linha de base do R36S")
    out = tmp_path / "cmp.md"
    assert cli.main(["bench", "report", "--console", "r36s", str(a_dir), "--before", str(b_dir),
                     "--out", str(out)]) == 0
    assert "before-after verdict gains" in capsys.readouterr().out
    assert out.read_text(encoding="utf-8").startswith("# Antes e depois no R36S")


# -- nothing talks to a factory system ---------------------------------------------------------


def test_no_cli_command_talks_to_a_factory_system():
    from lume_tool import cli

    sub = next(a for a in cli._parser()._actions if getattr(a, "choices", None))
    assert "factory" not in sub.choices and "bench" in sub.choices
    with pytest.raises(SystemExit):
        cli.main(["factory", "inventory", "ark@192.0.2.1"])


def test_no_module_or_script_references_the_factory_collector():
    src = REPO_ROOT / "src" / "lume_tool"
    assert not (src / "factory_collect.sh").exists()
    assert not (src / "factory_inventory.py").exists()
    for p in src.glob("*.py"):
        text = p.read_text(encoding="utf-8")
        assert "factory_inventory" not in text and "factory_collect" not in text, p.name
    assert bf.SYSTEM_KINDS == ("lume",)
