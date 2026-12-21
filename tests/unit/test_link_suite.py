"""tests/device/link_suite.py (lume-link 9.7): the suite's logic, without any console."""
import argparse
import sys
from pathlib import Path

import pytest

REPO_ROOT = Path(__file__).resolve().parents[2]
sys.path.insert(0, str(REPO_ROOT / "tests/device"))

import link_match  # noqa: E402
import link_suite  # noqa: E402

BASE = Path("/suite")

GOOD = """
center = "r36s"
hold = 45
skip = ["match_on"]

[systems.gba]
hold = 90
min_speed = 0.95
[systems.gba.r36s]
game = "first"
replay = "gba-r36s.evrec"
[systems.gba.ga36]
game = "second"
replay = "/elsewhere/gba-ga36.evrec"

[systems.snes]
cut = false
[systems.snes.r36s]
game = "third"
[systems.snes.ga36]
game = "third"
"""


def test_a_config_gives_each_system_its_games_recordings_and_settings():
    suite = link_suite.parse_config(GOOD, BASE)
    assert suite.center == "r36s"
    gba, snes = suite.plans["gba"], suite.plans["snes"]
    assert gba.games == {"r36s": "first", "ga36": "second"}
    assert gba.replay == {"r36s": BASE / "gba-r36s.evrec", "ga36": Path("/elsewhere/gba-ga36.evrec")}
    assert (gba.hold, gba.min_speed, gba.cut, gba.skip) == (90, 0.95, True, ("match_on",))
    assert (snes.hold, snes.min_speed, snes.cut, snes.replay) == (45, 0.98, False, {})


def test_the_defaults_of_a_bare_config():
    suite = link_suite.parse_config('[systems.nes.r36s]\ngame = "a"\n[systems.nes.ga36]\ngame = "b"\n', BASE)
    p = suite.plans["nes"]
    assert suite.center == "r36s"
    assert (p.hold, p.min_speed, p.cut, p.replay_delay, p.skip, p.use_core) == (60, 0.98, True, 3, (), None)


@pytest.mark.parametrize("text, message", [
    ("hold = 5\n", "no \\[systems"),
    ("colour = 1\n[systems.nes.r36s]\ngame='a'\n[systems.nes.ga36]\ngame='b'\n", "unknown keys: colour"),
    ("center = 'gb'\n[systems.nes.r36s]\ngame='a'\n[systems.nes.ga36]\ngame='b'\n", "center must be"),
    ("[systems.nes.r36s]\ngame='a'\n", "systems.nes.ga36: missing"),
    ("[systems.nes.r36s]\ngame=''\n[systems.nes.ga36]\ngame='b'\n", "game must be"),
    ("[systems.nes]\nmin_speed = 1.5\n[systems.nes.r36s]\ngame='a'\n[systems.nes.ga36]\ngame='b'\n",
     "min_speed must be between"),
    ("[systems.nes]\nskip = ['fps']\n[systems.nes.r36s]\ngame='a'\n[systems.nes.ga36]\ngame='b'\n",
     "skip takes"),
    ("[systems.nes]\ncut = 'yes'\n[systems.nes.r36s]\ngame='a'\n[systems.nes.ga36]\ngame='b'\n",
     "cut must be"),
    ("[systems.nes.r36s]\ngame='a'\nsave='x'\n[systems.nes.ga36]\ngame='b'\n", "unknown keys: save"),
    ("[systems.nes\n", "not valid TOML"),
])
def test_a_wrong_config_is_refused_with_a_message(text, message):
    with pytest.raises(link_suite.ConfigError, match=message):
        link_suite.parse_config(text, BASE)


def test_every_system_with_a_link_mode_in_the_catalog_is_in_the_suite():
    from lume_tool import catalog

    linking = link_suite.link_systems(catalog.load())
    for sid in ("gba", "gb", "gbc", "nes", "snes", "megadrive", "psx", "n64"):
        assert sid in linking
    assert linking["gba"] is None
    # a system that links only on another of its cores gets that core
    for sid, core in linking.items():
        if core is not None:
            s = next(s for s in catalog.load()["systems"] if s["id"] == sid)
            assert core in catalog.core_refs(s) and catalog.link_modes(catalog.load(), sid, core)


def test_a_system_without_a_linking_core_is_not_in_the_suite():
    cat = {"systems": [{"id": "x", "core": "a", "core_by_arch": {}, "alt_cores": ["b"]}],
           "cores": {"a": {}, "b": {}}}
    assert link_suite.link_systems(cat) == {}
    cat["cores"]["b"] = {"link": [{"id": "pads", "how": "input"}]}
    assert link_suite.link_systems(cat) == {"x": "b"}
    cat["cores"]["a"] = {"link": [{"id": "pads", "how": "input", "systems": ["x"]}]}
    assert link_suite.link_systems(cat) == {"x": None}


def test_only_keeps_the_catalog_order_and_refuses_an_unknown_system():
    systems = ["nes", "snes", "gba", "n64"]
    assert link_suite.select(systems, None) == systems
    assert link_suite.select(systems, ["n64", "nes"]) == ["nes", "n64"]
    with pytest.raises(link_suite.ConfigError, match="psp"):
        link_suite.select(systems, ["psp"])


def test_round_trip_from_the_core_link_lines():
    gpsp = ["[gpSP] link: player 1: 600 transfers in 60 frames, 600 child words in time, waited 3 ms, "
            "round trip avg 1200 us max 4000 us, 0 timeouts, children 0x2",
            "[gpSP] link: player 1: 0 transfers in 60 frames, 0 child words in time, waited 0 ms, "
            "round trip avg 0 us max 0 us, 0 timeouts, children 0x2",
            "[gpSP] link: player 1: 600 transfers in 60 frames, 600 child words in time, waited 3 ms, "
            "round trip avg 1800 us max 2500 us, 0 timeouts, children 0x2"]
    assert link_suite.round_trip(gpsp) == "1.5 ms (max 4.0)"
    gb = ["[Gambatte] link: 10.0 s: sent 40, answered 40 (answer avg 2.5 ms, max 6.0 ms), timeouts 0"]
    assert link_suite.round_trip(gb) == "2.5 ms (max 6.0)"
    assert link_suite.round_trip(["[parallel-n64] link: player 1: 60 frames, 0 shown twice"]) == "-"


def test_speed_rows_and_their_mean():
    header = "time,core,fps,fps_nominal,cpu"
    assert link_match.speed_row(header, "1,gba,59.5,59.73,40") == (59.5, 59.73)
    assert link_match.speed_row(header, "1,,,,") == (None, None)
    assert link_match.mean_speed([(59.0, 59.73), (None, None), (60.0, 59.73)]) == (59.5, 59.73)
    assert link_match.mean_speed([]) == (None, None)


def test_match_on_is_read_from_the_events():
    lines = ["12:00 4 power OK profile: game -> game (gba) (performance match on)", "12:01 4 usb OK x"]
    assert link_match.match_on_lines(lines) == lines[:1]


def _outcome(**kinds):
    check = link_match.Check()
    for kind, ok in kinds.items():
        check(kind, ok, kind=kind)
    return link_match.Outcome(check, roles={"R36S": "center", "GA36": "member"},
                              speeds={"R36S": [(59.7, 59.73)], "GA36": [(59.0, 59.73), (59.2, 59.73)]},
                              link_lines={"R36S": ["link: answer avg 2.0 ms, max 3.0 ms"]})


def test_check_kinds_aggregate_every_check_of_a_kind():
    check = link_match.Check()
    check("a", True, kind="connect")
    check("b", False, kind="connect")
    check("c", True, kind="speed")
    assert check.kinds == {"connect": False, "speed": True}
    assert check.failed == 1


def test_a_row_passes_with_every_kind_passed_and_shows_fps_and_round_trip():
    row = link_suite.row_of("gb", _outcome(run=True, connect=True, data=True, speed=True,
                                           match_on=True, cut=True), ())
    assert row.ok
    assert row.kinds["desync"] == "-"
    assert row.fps == {"center": "59.7/59.73", "member": "59.1/59.73"}
    assert row.rtt == {"center": "2.0 ms (max 3.0)", "member": "-"}


def test_a_failed_kind_fails_the_row_unless_it_is_skipped():
    out = _outcome(run=True, connect=True, match_on=False)
    assert not link_suite.row_of("nes", out, ()).ok
    row = link_suite.row_of("nes", out, ("match_on",))
    assert row.ok and row.kinds["match_on"] == "skip"


def test_a_game_that_did_not_close_fails_the_row():
    out = _outcome(run=True)
    out.check("R36S: the game closes", False)
    row = link_suite.row_of("nes", out, ())
    assert not row.ok and row.note == "a game did not close"


def test_a_match_without_any_check_fails():
    assert not link_suite.row_of("nes", link_match.Outcome(link_match.Check()), ()).ok


def test_the_report_table_and_the_exit_code():
    rows = [link_suite.row_of("gba", _outcome(run=True, connect=True, data=True), ()),
            link_suite.failed_row("n64", "a console is not at home"),
            link_suite.missing_row("psx")]
    text = link_suite.render(rows, "r36s")
    lines = text.splitlines()
    assert lines[0].split()[:9] == ["system", *link_suite.KINDS, "result"]
    assert "fps r36s" in lines[0] and "rtt ga36" in lines[0]
    assert "gba" in lines[2] and "pass" in lines[2]
    assert "FAIL" in lines[3] and "a console is not at home" in lines[3]
    assert "not run" in lines[4]
    assert lines[-1] == "1 of 2 systems passed, 1 not in the config"
    assert link_suite.exit_code(rows) == 1
    assert link_suite.exit_code([rows[0], rows[2]]) == 0


def test_the_match_options_of_a_system():
    suite = link_suite.parse_config(GOOD, BASE)
    args = link_suite.match_args(suite, suite.plans["gba"], None)
    assert (args.game, args.member_game, args.center, args.system) == ("first", "second", "r36s", "gba")
    assert args.home and args.match_on and args.cut_by_proxy and args.cut
    assert args.replay == suite.plans["gba"].replay and args.min_speed == 0.95
    assert link_suite.match_args(suite, suite.plans["snes"], "fbneo").use_core == "fbneo"
    ga = link_suite.parse_config(GOOD.replace('center = "r36s"', 'center = "ga36"'), BASE)
    assert link_suite.match_args(ga, ga.plans["gba"], None).game == "second"


def test_the_cut_of_the_proxy_comes_after_the_buttons_and_the_hold(tmp_path):
    rec = tmp_path / "r.evrec"
    rec.write_text("# lume-evrec 1 r36s\n0 1 304 1\n100 1 304 0\n# end 12000\n")
    secs = link_match.replay_seconds({"r36s": rec})
    assert secs == 12.0
    assert link_match.cut_after(60, 3, secs) == 60 + 3 + 12 + link_match.CUT_MARGIN
    assert link_match.replay_seconds({}) == 0


def test_the_recording_name():
    assert link_suite.recording_name("gba", "ga36") == "gba-ga36.evrec"


def test_the_command_line_refuses_a_wrong_config(tmp_path, capsys):
    cfg = tmp_path / "suite.toml"
    cfg.write_text("[systems.gba.r36s]\ngame = 'a'\n")
    assert link_suite.main(["run", "--config", str(cfg)]) == 2
    assert "systems.gba.ga36: missing" in capsys.readouterr().err


def test_list_shows_the_systems_of_the_catalog(capsys):
    assert link_suite.main(["list"]) == 0
    out = capsys.readouterr().out
    assert "gba" in out and "n64" in out


def test_main_of_link_match_still_parses_its_options(monkeypatch):
    seen = {}

    def fake(args: argparse.Namespace):
        seen.update(vars(args))
        return link_match.Outcome(link_match.Check())
    monkeypatch.setattr(link_match, "run_match", fake)
    assert link_match.main(["--game", "x", "--system", "gb", "--cut"]) == 0
    assert seen["system"] == "gb" and seen["cut"] and "home" not in seen
