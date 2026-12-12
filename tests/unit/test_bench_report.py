"""Scoreboard report (lume-gpu task 1.4): class verdicts, noise, tie-break, factors, no names."""
from __future__ import annotations

import dataclasses
from pathlib import Path

import pytest

from lume_tool import bench_formats as bf
from lume_tool import bench_report as br


def gid(n: int) -> str:
    return f"{n:08x}"


def mk(cls: str, game: int, kind: str, fps: float, run: int = 0, *, power: float | None = 2000.0,
       cpu: float = 40.0, gpu: float | None = None, cpu_mhz: float | None = 1296,
       gpu_mhz: float | None = 384, panel: float | None = 60.0, vsync: bool = True,
       console: str = "r36s", version: str | None = None) -> bf.RunRecord:
    d = {
        "schema_version": 1, "bench_id": gid(game), "bench_class": cls, "console": console,
        "run_index": run,
        "system": {"kind": kind, "os": "lume" if kind == "lume" else "arkos",
                   "version": version or ("20261201-000000" if kind == "lume" else "build-9"),
                   "kernel": "6.12.1" if kind == "lume" else "4.4.189"},
        "methods": {"frame_time": "retroarch-status",
                    "gpu_load": "none" if gpu is None else "devfreq", "energy": "power-supply"},
        "clocks": {"cpu_max_mhz": cpu_mhz, "gpu_max_mhz": gpu_mhz, "dram_max_mhz": None},
        "panel_hz": panel, "vsync": vsync, "tearing": False, "warmup_s": 10, "measure_s": 60,
        "frame_ts_us": None, "fps_per_second": [fps, fps, fps], "cpu_load_pct": [cpu, cpu],
        "gpu_load_pct": gpu, "energy": {"mean_power_mw": power, "discharging": power is not None},
        "start": {"temp_c": 38.0, "battery_pct": 70, "brightness_pct": 50},
    }
    return bf.parse_run_record(d)


def pair(cls: str, game: int, f_fps: float, l_fps: float, *, l_noise: float = 0.001, **kw):
    """Two runs on each system; the Lume runs differ by l_noise (max/min - 1)."""
    out = []
    for i in range(2):
        out.append(mk(cls, game, "factory", f_fps * (1 + 0.001 * i), i, **kw))
        out.append(mk(cls, game, "lume", l_fps / (1 + l_noise * i), i, **kw))
    return out


def report(recs, console: str = "r36s") -> br.ConsoleReport:
    return br.build_report(recs, console)


def cls_of(rep: br.ConsoleReport, name: str) -> br.ClassResult:
    return next(c for c in rep.classes if c.cls == name)


# -- verdicts ----------------------------------------------------------------------------------


def test_class_that_wins():
    recs = [r for g in range(3) for r in pair("2d", g, 30, 36)]
    rep = report(recs)
    c = cls_of(rep, "2d")
    assert c.verdict == br.WIN
    # ratio is factory frame time over Lume frame time: Lume at 36 fps is faster than 30 fps
    assert c.ratio == pytest.approx(1.2, rel=0.01)
    assert rep.verdict == "passes"


def test_class_wins_with_a_losing_game():
    recs = pair("arcade", 0, 30, 39) + pair("arcade", 1, 30, 39) + pair("arcade", 2, 30, 27)
    c = cls_of(report(recs), "arcade")
    assert c.verdict == br.WIN and c.ratio > 1.0


def test_class_that_loses_fails_the_console():
    recs = [r for g in range(2) for r in pair("psp", g, 30, 24)]
    rep = report(recs)
    assert cls_of(rep, "psp").verdict == br.LOSE
    assert rep.verdict == "fails" and rep.failing == ["psp"]
    assert "psp" in br.render_markdown(rep)


def test_class_inside_the_noise_is_a_tie_and_does_not_pass():
    # Lume 1% faster, class noise 2%
    recs = [r for g in range(2) for r in pair("ps1", g, 30, 30.3, l_noise=0.02)]
    rep = report(recs)
    c = cls_of(rep, "ps1")
    assert c.noise == pytest.approx(0.02, abs=0.002)
    assert c.verdict == br.TIE
    assert rep.verdict == "fails"


def test_high_noise_asks_two_more_runs():
    recs = [r for g in range(2) for r in pair("ps1", g, 30, 36, l_noise=0.10)]
    rep = report(recs)
    c = cls_of(rep, "ps1")
    assert c.verdict == br.PENDING and c.extra_runs == 2
    assert rep.verdict == "pending"
    assert "mais 2 execuções" in br.render_markdown(rep)


def test_single_run_has_no_noise_and_is_pending():
    recs = [mk("2d", 0, "factory", 30), mk("2d", 0, "lume", 36)]
    c = cls_of(report(recs), "2d")
    assert c.noise is None and c.verdict == br.PENDING


def test_class_without_factory_runs_is_no_comparison_and_not_judged():
    recs = [r for g in range(2) for r in pair("2d", g, 30, 36)]
    recs += [mk("n64", 50, "lume", 30, 0, gpu=20.0), mk("n64", 50, "lume", 30, 1, gpu=20.0)]
    rep = report(recs)
    c = cls_of(rep, "n64")
    assert c.verdict == br.NO_COMPARISON and c.lume_summary["ms"] == pytest.approx(33.33, abs=0.01)
    assert rep.verdict == "passes"  # judged by the other classes
    md = br.render_markdown(rep)
    assert "sem comparação" in md and "GPU 20.0%" in md


def test_only_no_comparison_classes():
    rep = report([mk("n64", 50, "lume", 30), mk("n64", 50, "lume", 30, 1)])
    assert rep.verdict == "no-comparison"


# -- tie-break at the panel cap ----------------------------------------------------------------


def cap_pair(game: int, f_power: float, l_power: float, f_cpu=40.0, l_cpu=40.0,
             f_noise=0.001, l_noise=0.001):
    out = []
    for i in range(2):
        out.append(mk("2d", game, "factory", 60.0, i, power=f_power * (1 + f_noise * i), cpu=f_cpu))
        out.append(mk("2d", game, "lume", 60.0, i, power=l_power * (1 + l_noise * i), cpu=l_cpu))
    return out


def test_tie_break_by_energy_wins_for_lume():
    rep = report(cap_pair(0, 3000, 2000))
    c = cls_of(rep, "2d")
    assert c.tiebreaks == {"energy": 1}
    assert c.ratio == pytest.approx(1.5, rel=0.01) and c.verdict == br.WIN


def test_tie_break_by_load_when_energy_is_inside_the_noise():
    rep = report(cap_pair(0, 2000, 2010, f_cpu=60.0, l_cpu=40.0, f_noise=0.05, l_noise=0.05))
    c = cls_of(rep, "2d")
    assert c.tiebreaks == {"load": 1} and c.ratio == pytest.approx(1.5, rel=0.01)


def test_complete_tie_gives_ratio_one():
    rep = report(cap_pair(0, 2000, 2000, f_noise=0.05, l_noise=0.05) +
                 cap_pair(1, 2000, 2010, f_noise=0.05, l_noise=0.05))
    c = cls_of(rep, "2d")
    assert c.tiebreaks == {"none": 2} and c.ratio == pytest.approx(1.0)
    assert c.verdict == br.TIE


def test_lume_worse_energy_at_cap_loses():
    c = cls_of(report(cap_pair(0, 2000, 3000)), "2d")
    assert c.ratio < 1.0 and c.verdict == br.LOSE


def test_energy_not_used_away_from_the_cap():
    c = cls_of(report([r for g in range(2) for r in pair("2d", g, 30, 36, power=2000.0)]), "2d")
    assert c.tiebreaks == {}  # away from the cap the frame time ratio decides
    assert c.ratio == pytest.approx(1.2, rel=0.01)


# -- fair comparison ---------------------------------------------------------------------------


def test_factory_without_vsync_is_capped_at_the_panel_and_flagged():
    recs = []
    for i in range(2):
        recs.append(mk("2d", 0, "factory", 90.0, i, vsync=False))
        recs.append(mk("2d", 0, "lume", 60.0, i))
    rep = report(recs)
    c = cls_of(rep, "2d")
    assert c.ratio == pytest.approx(1.0)  # capped to 60: both on the cap, energy/load tie
    assert any("sem V-Sync" in f for f in c.factors)


def test_lume_without_vsync_is_excluded():
    recs = [mk("2d", 0, "factory", 30, 0), mk("2d", 0, "factory", 30, 1),
            mk("2d", 0, "lume", 60, 0, vsync=False), mk("2d", 0, "lume", 60, 1, vsync=False)]
    c = cls_of(report(recs), "2d")
    assert c.games == 0 and c.verdict == br.PENDING


def test_clock_above_the_factory_is_apart_from_the_criterion():
    recs = []
    for g in range(2):
        for i in range(2):
            recs.append(mk("ps1", g, "factory", 30.0, i, cpu_mhz=1296))
            recs.append(mk("ps1", g, "lume", 31.0, i, cpu_mhz=1296))  # within clock: ties
            recs.append(mk("ps1", g, "lume", 45.0, i + 2, cpu_mhz=1512))  # above the original
    rep = report(recs)
    c = cls_of(rep, "ps1")
    assert c.ratio == pytest.approx(31 / 30, abs=0.01)
    assert c.over_clock_games == 2 and c.over_clock_ratio == pytest.approx(1.5, rel=0.01)
    md = br.render_markdown(rep)
    assert "fora do critério" in md


def test_class_that_only_wins_over_the_original_clock_is_pending_not_won():
    recs = []
    for i in range(2):
        recs.append(mk("ps1", 0, "factory", 30.0, i, cpu_mhz=1296))
        recs.append(mk("ps1", 0, "lume", 45.0, i, cpu_mhz=1512))
    c = cls_of(report(recs), "ps1")
    assert c.verdict == br.PENDING and c.over_clock_games == 1


def test_factory_higher_gpu_clock_and_panel_rate_are_explained_factors():
    recs = []
    for i in range(2):
        recs.append(mk("2d", 0, "factory", 30.0, i, gpu_mhz=408, panel=60.0))
        recs.append(mk("2d", 0, "lume", 36.0, i, gpu_mhz=384, panel=59.0))
    c = cls_of(report(recs), "2d")
    text = " | ".join(c.factors)
    assert "GPU do original maior (408 MHz contra 384 MHz)" in text
    assert "taxa do painel diferente" in text


def test_records_of_another_console_are_refused():
    with pytest.raises(bf.FormatError):
        report([mk("2d", 0, "lume", 30, console="ga36")], "r36s")


# -- aggregated output without names -----------------------------------------------------------


def test_markdown_has_one_line_per_class_and_no_ids_or_names():
    recs = [r for g in range(2) for r in pair("2d", g, 30, 36)]
    recs += [r for g in range(10, 12) for r in pair("psp", g, 30, 24)]
    rep = report(recs)
    md = br.render_markdown(rep)
    br.check_report_text(md)
    assert md.count("| 2d |") == 1 and md.count("| psp |") == 1
    for g in (0, 1, 10, 11):
        assert gid(g) not in md
    assert "Lume: 20261201-000000" in md and "ArkOS build-9" in md


@pytest.mark.parametrize("planted", ["/roms/psp/some-game", "Some Game.zip", "C:\\roms\\x"])
def test_a_rom_name_or_path_in_the_output_makes_it_fail(planted: str):
    recs = [r for g in range(2) for r in pair("2d", g, 30, 36)]
    recs = [dataclasses.replace(r, system={**r.system, "version": f"v1 {planted}"})
            if r.system["kind"] == "lume" else r for r in recs]
    md = br.render_markdown(report(recs))
    with pytest.raises(bf.FormatError):
        br.check_report_text(md)


def test_write_report_refuses_a_planted_name(tmp_path: Path):
    runs = tmp_path / "runs"
    runs.mkdir()
    recs = pair("2d", 0, 30, 36)
    for i, r in enumerate(recs):
        bf.dump_run_record(runs / f"{i}.json", r)
    out = tmp_path / "out.md"
    # a valid set is written
    path, rep = br.write_report(runs, "r36s", out)
    assert path == out and out.exists() and rep.verdict == "passes"
    # a record the format refuses is refused before any report is written
    bad = bf.RunRecord(**{**recs[0].__dict__, "system": {**recs[0].system, "version": "x.iso"}})
    out2 = tmp_path / "out2.md"
    with pytest.raises(bf.FormatError):
        bf.dump_run_record(runs / "bad.json", bad)
    assert not out2.exists()


def test_write_report_check_blocks_a_leaking_text(tmp_path: Path, monkeypatch):
    runs = tmp_path / "runs"
    runs.mkdir()
    for i, r in enumerate(pair("2d", 0, 30, 36)):
        bf.dump_run_record(runs / f"{i}.json", r)
    real = br.render_markdown
    monkeypatch.setattr(br, "render_markdown", lambda rep: real(rep) + "\n- /roms/psp/game.cue\n")
    out = tmp_path / "leak.md"
    with pytest.raises(bf.FormatError):
        br.write_report(runs, "r36s", out)
    assert not out.exists()


def test_cli_entry(tmp_path: Path, capsys):
    from lume_tool import cli

    runs = tmp_path / "runs"
    runs.mkdir()
    for i, r in enumerate(pair("2d", 0, 30, 36)):
        bf.dump_run_record(runs / f"{i}.json", r)
    out = tmp_path / "r36s.md"
    assert cli.main(["bench", "report", "--console", "r36s", str(runs), "--out", str(out)]) == 0
    assert "console verdict passes" in capsys.readouterr().out
    assert out.read_text(encoding="utf-8").startswith("# Placar do R36S")
