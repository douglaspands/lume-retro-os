"""The aggregation of the screen effects (tests/effects/report.py, game-integrity-effects 1.1)."""

import json

import numpy as np

from tests.effects import report

BARS = 65


def phase(frames, **values):
    counts = dict.fromkeys(("alt_frames_small", "alt_frames_sprite", "alt_frames_flash", "pair_frames", "wide",
                            "wide_detail", "alt_px", "moved_px", "motion_px", "run_frames"), 0)
    counts["frames"] = frames
    for kind in report.KINDS:
        for contrast in report.CONTRASTS:
            counts[f"{kind}_{contrast}"] = [0] * BARS
    counts["mesh"] = [0] * BARS
    counts["run_frames_with"] = [0] * BARS
    counts["checker_frames_with"] = [0] * BARS
    counts.update(values)
    return counts


def write(folder, name, play, other=None, **probes):
    folder.mkdir(exist_ok=True)
    run = {"seed": 1, "probe_pseudo": 0, "probe_mode56": 0, "probe_interlace": 0, **probes,
           "play": play, "other": other or phase(0)}
    (folder / name).write_text(json.dumps(run))


def bars(**at):
    out = [0] * BARS
    for length, count in at.items():
        out[int(length[1:])] = count
    return out


def test_the_seeds_of_a_game_add_up(tmp_path):
    write(tmp_path / "nes", "001-s1.json", phase(100, alt_frames_sprite=1))
    write(tmp_path / "nes", "001-s2.json", phase(100, alt_frames_sprite=3))
    write(tmp_path / "nes", "002-s1.json", phase(100))
    write(tmp_path / "nes", "001-n1.json", phase(100, alt_frames_sprite=100))
    games = report.load(tmp_path / "nes")
    assert [g["play"]["alt_frames_sprite"] for g in games] == [4, 0]
    assert report.using(games, "alt_frames_sprite", 0.01) == 0.5
    assert report.using(games, "alt_frames_sprite", 0.05) == 0


def test_a_game_that_never_plays_is_not_in_the_share(tmp_path):
    write(tmp_path / "nes", "001-s1.json", phase(100, wide=100))
    write(tmp_path / "nes", "002-s1.json", phase(0), phase(100))
    games = report.load(tmp_path / "nes")
    assert report.using(games, "wide", 0.01) == 1
    assert "answered to the pad: 50%" in "\n".join(report.summary(tmp_path / "nes"))


def test_runs_by_length(tmp_path):
    write(tmp_path / "megadrive", "001-s1.json",
          phase(10, checker_low=bars(n3=5, n20=2), alone_high=bars(n4=1)))
    games = report.load(tmp_path / "megadrive")
    assert report.runs_from(games, 3) == 8
    assert report.runs_from(games, 5) == 2
    assert report.runs_from(games, 3, kinds=("alone",)) == 1
    assert report.run_pixels(games, 4) == 44


def test_the_table_has_no_name_and_no_number_of_games(tmp_path):
    write(tmp_path / "snes", "001-s1.json", phase(100, wide=50), probe_mode56=50)
    text = "\n".join(report.summary(tmp_path / "snes"))
    assert "001" not in text
    assert "512 columns: 50.00% of the frames; games: 100%" in text


def test_line_runs():
    assert report.line_runs(np.array([1, 1, 2, 1, 2, 2, 3])) == [(1, 4)]
    assert report.line_runs(np.array([1, 2, 1, 3, 1])) == [(0, 3), (2, 3)]
    assert report.line_runs(np.array([1, 1, 1, 2, 3])) == []


def test_half_and_pairs():
    a, b = np.full((2, 4, 3), 255, np.uint8), np.zeros((2, 4, 3), np.uint8)
    assert (report.half(a, b) == 127).all()
    wide = np.zeros((1, 4, 3), np.uint8)
    wide[:, 0::2] = 200
    assert (report.pair_average(wide) == 100).all()
    assert report.pair_average(wide).shape == wide.shape


def test_text_runs():
    glyphs = np.zeros((128, 2, 8), np.uint8)
    glyphs[ord("M"), 0] = [1, 0, 1, 0, 1, 0, 1, 0]
    assert report.text_runs(glyphs, "MM") == [(17, False)]    # and the plain pixel before it
    glyphs[ord("M"), 1] = [0, 1, 0, 1, 0, 1, 0, 1]
    assert [checker for _, checker in report.text_runs(glyphs, "MM")] == [True, True]


def compared(flickers, left):
    numbers = dict.fromkeys(
        ("after_frames", "calm_px", "trail_px", "trail_jump", "late_px", "calm_frames", "trail_frames",
         *(f"{what}_{c}" for what in ("flicker", "left") for c in report.CYCLES)), 0)
    return {"on": {**numbers, "frames": 100, "flicker_frames": flickers, "flicker_px": 10 * flickers,
                   "flicker_2": 100, "left_2": left}}


def test_the_effect_by_system_and_the_private_ranking(tmp_path):
    out = tmp_path / "out"
    out.mkdir()
    write(out / "ngp", "001-s1.json", phase(100), compare=compared(10, 0))
    write(out / "ngp", "002-s1.json", phase(100), compare=compared(30, 50))
    (out / "names.tsv").write_text("ngp\t001\tFirst\nngp\t002\tSecond\n")
    table = "\n".join(report.effects_table(out))
    assert "| ngp | on | 100% | 20.0% | 0.0% | 25.0% |" in table
    assert "First" not in table and "001" not in table
    report.ranking(out, tmp_path / "ranking.tsv")
    rows = (tmp_path / "ranking.tsv").read_text().splitlines()[1:]
    assert [row.split("\t")[1] for row in rows] == ["Second", "First"]


def test_a_checker_needs_the_whole_run():
    line = np.array([1, 2, 1, 2, 1, 2, 1])
    assert report.is_checker(np.array([line, 3 - line]), 0, 0, 7)
    broken = 3 - line
    broken[1] = 2
    assert not report.is_checker(np.array([line, broken]), 0, 0, 7)
    assert not report.is_checker(np.array([line, line]), 0, 0, 7)
