"""Lume Tennis (tests/device/love/tennis) on the PC: its rules, bot, network and texts in luajit.

The cases are in tests/unit/lua/tennis/*_test.lua; each one is a test here. The values the Lua side
tells (the mark of frame 1200, the version of the rules, the result line) are compared with what the
device tests expect."""
from __future__ import annotations

import functools
import re
import shutil
import subprocess
import sys
from pathlib import Path

import pytest

ROOT = Path(__file__).resolve().parents[2]
sys.path.insert(0, str(ROOT / "tests" / "device"))

import link_love  # noqa: E402
import link_love_invite  # noqa: E402

LUA = Path(__file__).resolve().parent / "lua" / "tennis"
GAME = link_love.LOVE_DIR / "tennis"
LUAJIT = shutil.which("luajit")
CASES = [(f.name, name) for f in sorted(LUA.glob("*_test.lua"))
         for name in re.findall(r'^case\("([^"]+)"', f.read_text(), re.M)]

needs_luajit = pytest.mark.skipif(not LUAJIT, reason="luajit is not on this PC: the game's Lua was not tested")


@functools.cache
def run_lua(file: str) -> tuple[dict[str, str], dict[str, str]]:
    """One run of a Lua file: the outcome of each case ("" = passed) and the values it told."""
    r = subprocess.run([LUAJIT, str(LUA / file), str(GAME)], capture_output=True, text=True, timeout=120)
    outcome, values = {}, {}
    for line in r.stdout.splitlines():
        if line.startswith("ok "):
            outcome[line[3:]] = ""
        elif line.startswith("FAIL "):
            name, _, why = line[5:].partition(": ")
            name = next((n for f, n in CASES if f == file and line[5:].startswith(n + ": ")), name)
            outcome[name] = line[5 + len(name) + 2:] or why
        elif line.startswith("value "):
            _, key, value = line.split(" ", 2)
            values[key] = value
    assert r.returncode == 0, f"{file} stopped: {r.stderr.strip()}"
    return outcome, values


@needs_luajit
@pytest.mark.parametrize("file,name", CASES, ids=[f"{f.removesuffix('_test.lua')}: {n}" for f, n in CASES])
def test_game(file: str, name: str):
    outcome, _ = run_lua(file)
    assert name in outcome, "the case did not run"
    assert outcome[name] == "", outcome[name]


@needs_luajit
def test_the_mark_and_the_rules_are_the_ones_the_device_test_expects():
    told, rules = run_lua("net_test.lua")[1], run_lua("sim_test.lua")[1]
    assert (rules["rules"], told["mark"]) == (str(link_love.TENNIS_RULES), link_love.TENNIS_MARK), \
        "sim.lua or bot.lua changed: raise sim.RULES, and TENNIS_RULES and TENNIS_MARK of link_love.py with it"
    assert told["mark_frame"] == str(link_love.TENNIS_MARK_FRAME)


@needs_luajit
def test_the_shortest_device_test_has_points_of_both_and_300_seconds_have_a_whole_match():
    told = run_lua("net_test.lua")[1]
    assert int(told["both_scored"]) < link_love.TENNIS_MIN_SECONDS * 60
    assert int(told["match_frames"]) < 300 * 60


def failed(checks) -> list[str]:
    return [what for what, ok, _ in checks if not ok]


@needs_luajit
def test_the_line_the_game_writes_is_read_by_the_judge_of_the_good_link():
    r = link_love.parse_result(run_lua("main_test.lua")[1]["result"])
    checks = link_love.judge_tennis({"GA36": r, "R36S": dict(r, role="center")}, "good", 60)
    assert failed(checks) == []


@needs_luajit
def test_the_line_of_a_cut_link_is_read_by_its_judge():
    r = link_love.parse_result(run_lua("main_test.lua")[1]["cut"])
    pair = {"GA36": r, "R36S": dict(r, role="center")}
    assert failed(link_love.judge_tennis(pair, "cut", 60, None, dict.fromkeys(pair, True))) == []


@needs_luajit
def test_the_invitation_test_sees_the_button_of_each_console():
    told = run_lua("main_test.lua")[1]
    start = ":".join(map(str, link_love_invite.ACROSS_START))
    assert run_lua("sim_test.lua")[1]["across_start"] == start

    def buttons(line: str) -> list[str]:
        r = link_love.parse_result(line)
        return [w for w in failed(link_love_invite.judge_tennis_play({"GA36": r}, 5)) if "button" in w]

    assert buttons(told["moved_both"]) == []
    assert buttons(told["moved_one"]) == ["GA36: the button of the member moved its player"]


def test_the_game_is_packed_with_all_its_files():
    import io
    import zipfile

    names = set(zipfile.ZipFile(io.BytesIO(link_love.build(link_love.GAMES["tennis"]))).namelist())
    assert {"main.lua", "conf.lua", "sim.lua", "bot.lua", "net.lua", "view.lua"} == names
