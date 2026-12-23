"""The pure parts of tests/device/link_love.py (lume-link 13.1)."""
import io
import sys
import zipfile
from pathlib import Path

sys.path.insert(0, str(Path(__file__).resolve().parents[1] / "device"))

import link_love  # noqa: E402


def done(**kw):
    r = {"role": "center", "peer": "playing", "frames": "3600", "played_s": "60.0", "fps": "59.9",
         "wait_ms": "40", "hashes": "60", "desync": "0", "score": "2:3", "done": "1"}
    r.update(kw)
    return r


def test_the_game_is_packed_with_main_lua_at_the_root():
    names = zipfile.ZipFile(io.BytesIO(link_love.pack())).namelist()
    assert "main.lua" in names and "conf.lua" in names
    assert all("/" not in n for n in names)


def test_the_match_file_has_role_server_and_the_automatic_play():
    text = link_love.conf_text("member", "10.55.8.214:55435", 60)
    assert text.splitlines() == ["role=member", "server=10.55.8.214:55435", "auto=1", "seconds=60"]


def test_the_result_line_is_read_as_keys_and_values():
    r = link_love.parse_result("role=center peer=playing frames=60 done=0\n")
    assert r == {"role": "center", "peer": "playing", "frames": "60", "done": "0"}
    assert link_love.parse_result("") == {}


def test_the_refresh_of_the_panel_comes_from_the_drm_mode():
    ga36 = '\tmode: "640x480": 56 30000 640 920 960 1040 480 506 512 518 0x8 0xa'
    r36s = '\tmode: "640x480": 59 27000 640 760 770 890 480 497 501 514 0x48 0xa'
    assert round(link_love.refresh_hz(ga36), 2) == 55.69
    assert round(link_love.refresh_hz(r36s), 2) == 59.02
    assert link_love.refresh_hz("") is None


def test_a_good_match_passes_every_check():
    checks = link_love.judge({"R36S": done(fps="59.0"), "GA36": done(role="member", hashes="59", fps="55.1")},
                             60, {"R36S": 59.02, "GA36": 55.69})
    assert all(ok for _, ok, _ in checks), checks


def test_a_desync_a_short_match_a_slow_screen_or_another_score_fail():
    for bad, what in ((done(desync="1"), "desync"), (done(frames="3000", done="1"), "ended at frame"),
                      (done(fps="50.0"), "refresh"), (done(frames="3000", played_s="60.0"), "full speed")):
        checks = link_love.judge({"R36S": done(), "GA36": bad}, 60)
        assert [w for w, ok, _ in checks if not ok and what in w], (what, checks)
    checks = link_love.judge({"R36S": done(), "GA36": done(score="2:2")}, 60)
    assert not checks[-1][1]


def test_the_natoms_patches_apply_to_the_fixed_commit():
    src = link_love.tomllib.loads((link_love.LOVE_DIR / "natoms" / "source.toml").read_text())
    commit = src["url"].rsplit("/", 1)[-1].removesuffix(".tar.gz")
    if not (link_love.DISTFILES / f"love-natoms-{commit}.tar.gz").exists():
        import pytest
        pytest.skip("the NAtoms archive is not in the build cache (the device test downloads it)")
    names = zipfile.ZipFile(io.BytesIO(link_love.build(link_love.GAMES["natoms"]))).namelist()
    assert {"main.lua", "conf.lua", "lume_pad.lua", "lume_test.lua", "LICENSE"} <= set(names)


def test_natoms_passes_when_both_end_the_same_game():
    end = {"players": "2", "moves": "9", "turns": "9", "winner": "1", "board": "77", "done": "1"}
    checks = link_love.judge_natoms({"R36S": dict(end), "GA36": dict(end, moves="8", turns="8")})
    assert all(ok for _, ok, _ in checks), checks
    checks = link_love.judge_natoms({"R36S": dict(end), "GA36": dict(end, board="78")})
    assert not checks[-1][1]
    checks = link_love.judge_natoms({"R36S": dict(end), "GA36": dict(end, winner="0", done="1")})
    assert not all(ok for _, ok, _ in checks)


def test_a_match_without_a_point_fails():
    checks = link_love.judge({"R36S": done(score="0:0"), "GA36": done(score="0:0")}, 60)
    assert not checks[-1][1]
