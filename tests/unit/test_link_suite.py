"""tests/device/link_suite.py (lume-link 9.7): the suite's logic, without any console."""
import argparse
import subprocess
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
open_timeout = 150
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
    for sid in ("gba", "gb", "gbc", "nes", "snes", "megadrive", "n64", "sega32x", "ngp", "ngpc",
                "wonderswan", "msx", "msx2", "colecovision"):
        assert sid in linking
    # paused in the catalog (lume-link 11.11): the consoles do not play them
    for sid in ("psx", "segacd"):
        assert sid not in linking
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


HEADER = "time,uptime_s,cpu0_pct,frontend,core,content,fps,fps_nominal,input_rss_kb"


def _row(up: int, frontend: str = "game", fps: str = "59.9", nominal: str = "59.92") -> str:
    return f"2026-12-21T18:00:00,{up},10,{frontend},snes,,{fps},{nominal},900"


def _metrics_text(now: int, *rows: str) -> str:
    return f"{now}\n{HEADER}\n" + "".join(r + "\n" for r in rows)


def test_metric_samples_are_read_from_rows_under_the_header():
    text = _metrics_text(500, _row(480), _row(485, fps=""), _row(490, "menu", "", ""),
                         _row(480), "cut,row,", _row(9999))
    now, samples = link_match.metric_samples(text)
    assert now == 500
    # the repeated row, the row cut in the middle and the row from an older boot are left out
    assert [s.uptime for s in samples] == [480, 485, 490]
    assert samples[0] == link_match.Sample(480, 59.9, 59.92, "game")
    assert (samples[1].fps, samples[1].nominal) == (None, 59.92)
    assert samples[2].frontend == "menu"
    assert link_match.metric_samples("") == (None, [])
    assert link_match.metric_samples("500\n" + _row(480) + "\n") == (500, [])   # no header, no sample


def test_a_game_alone_is_read_from_the_first_window_after_the_cut():
    samples = [link_match.Sample(480, 75.0, 60.0, "game"), link_match.Sample(490, 59.9, 60.0, "game"),
               link_match.Sample(495, None, None, "no_answer")]
    # a row before `after` is the netplay's, not the game alone's
    assert link_match.alone_sample(samples, 490)[:2] == (59.9, 60.0)
    # the newest row has no fps: the last one that has it stays
    assert link_match.alone_sample(samples, 485) == (59.9, 60.0, "")
    # the row of the game alone has no nominal: the last one seen
    assert link_match.alone_sample([link_match.Sample(480, 60.0, 59.92, "game"),
                                    link_match.Sample(500, 60.1, None, "game")], 495) == (60.1, 59.92, "")
    # nothing after the cut yet, or rows without an fps: the reason says which
    fps, nominal, why = link_match.alone_sample(samples[:2], 500)
    assert (fps, nominal) == (None, None) and "no metrics row at or after 500" in why and "490" in why
    fps, nominal, why = link_match.alone_sample(samples, 495)
    assert fps is None and "1 rows after the cut" in why and "no_answer" in why
    assert "no row at all" in link_match.alone_sample([], 10)[2]
    assert not link_match.alone_ok(*link_match.alone_sample(samples[:2], 500)[:2])


def test_the_metrics_are_read_from_the_card_and_the_batch(tmp_path, monkeypatch):
    """The batch file is away right after logd moved it to the card (2026-12-21: the R36S centre's
    reading after the cut was empty): the rows of the card's file are read too."""
    import subprocess

    ram, card = tmp_path / "ram", tmp_path / "card"
    ram.mkdir()
    card.mkdir()
    monkeypatch.setattr(link_match, "METRICS_RAM", str(ram))
    monkeypatch.setattr(link_match, "METRICS_CARD", str(card))
    c = object.__new__(link_match.Console)
    c.sh = lambda cmd: subprocess.run(["/bin/sh", "-c", cmd], capture_output=True, text=True).stdout
    # nothing yet
    assert c.metrics()[1] == [] and c.speed_values() == (None, None)
    # an older boot's file, then this boot's; the header in RAM
    (ram / "metrics.header").write_text(HEADER + "\n")
    (card / "boot-3.csv").write_text(HEADER + "\n" + _row(100) + "\n")
    import os

    os.utime(card / "boot-3.csv", (1, 1))
    (card / "boot-4.csv").write_text(HEADER + "\n" + _row(20) + "\n" + _row(25, fps="60.2") + "\n")
    # the batch has just gone to the card: no pending file
    assert [s.uptime for s in c.metrics()[1]] == [20, 25]
    assert c.speed_values() == (60.2, 59.92)
    # the next sample is in the batch: newest last
    (ram / "metrics.pending").write_text(_row(30, fps="59.5") + "\n")
    assert [s.uptime for s in c.metrics()[1]] == [20, 25, 30]
    assert c.speed_values() == (59.5, 59.92)
    assert c.alone_speed(26, wait_for=0) == (59.5, 59.92, "")
    assert c.alone_speed(40, wait_for=0)[0] is None
    assert c.uptime() > 0


def test_a_game_alone_waits_for_its_first_window_and_says_why_it_has_none(monkeypatch):
    texts = iter([_metrics_text(500, _row(480)), _metrics_text(502, _row(480)),
                  _metrics_text(512, _row(480), _row(505, "no_answer", "", ""), _row(510, fps="60.1"))])
    c = object.__new__(link_match.Console)
    c.sh = lambda cmd: next(texts) if cmd == link_match.metrics_cmd() else ""
    monkeypatch.setattr(link_match.time, "sleep", lambda s: None)
    assert c.alone_speed(500, wait_for=60) == (60.1, 59.92, "")
    assert next(texts, None) is None


def test_the_match_speed_is_the_lower_of_both_consoles():
    # 2026-12-21: the netplay member read 75 fps for a 60 fps game (the frames netplay shows
    # again are counted); the game frames of both advance together
    center = [(59.0, 60.1), (59.2, 60.1)]
    member = [(75.0, 60.1), (76.0, 60.1)]
    assert link_match.match_speed(center, member) == (59.1, 60.1)
    # a member that cannot keep up reads its real speed: the centre waits for it
    assert link_match.match_speed([(60.0, 60.0)], [(44.0, 60.0)]) == (44.0, 60.0)
    assert link_match.match_speed([(60.0, 60.0)], []) == (None, 60.0)
    assert link_match.repeats_counted(75.0, 60.1) and not link_match.repeats_counted(60.5, 60.1)
    assert not link_match.repeats_counted(None, 60.1)


def test_a_game_alone_after_the_cut_must_not_run_unthrottled():
    assert link_match.alone_ok(59.5, 60.1) and link_match.alone_ok(64.0, 60.1)
    assert not link_match.alone_ok(1040.4, 60.1)        # the GA36 after the cut, 2026-12-21
    assert not link_match.alone_ok(None, 60.1) and not link_match.alone_ok(59.0, None)


def test_the_match_line_goes_to_the_power_fifo_without_blocking(tmp_path):
    import subprocess

    for on, line in ((True, "match on"), (False, "match off")):
        assert link_match.power_line(on) == line
        cmd = link_match.power_send_cmd(on)
        assert "exec 4<>$f" in cmd and f"printf '{line}\\n' >&4" in cmd
        assert f"f={link_match.POWER_FIFO} " in cmd and f"f={link_match.POWER_FIFO_OLD} " in cmd

    def at(cmd: str, new: str, old: str) -> str:
        return cmd.replace(link_match.POWER_FIFO, new).replace(link_match.POWER_FIFO_OLD, old)

    # without the service there is no FIFO: exit 3, nothing waits
    missing = at(link_match.power_send_cmd(True), str(tmp_path / "none/cmd"), str(tmp_path / "none"))
    assert subprocess.run(["/bin/sh", "-c", missing], timeout=5).returncode == 3
    # with a FIFO and no reader the read-write open does not block: the contract's power/cmd
    # (lume-integration 3.2), or the FIFO of an image from before it at the folder's path
    import os

    (tmp_path / "power").mkdir()
    fifo = tmp_path / "power/cmd"
    os.mkfifo(fifo)
    reader = os.open(fifo, os.O_RDONLY | os.O_NONBLOCK)
    cmd = at(link_match.power_send_cmd(True), str(fifo), str(tmp_path / "old"))
    assert subprocess.run(["/bin/sh", "-c", cmd], timeout=5).returncode == 0
    assert os.read(reader, 100) == b"match on\n"
    old = tmp_path / "old"
    os.mkfifo(old)
    old_reader = os.open(old, os.O_RDONLY | os.O_NONBLOCK)
    cmd = at(link_match.power_send_cmd(False), str(tmp_path / "none/cmd"), str(old))
    assert subprocess.run(["/bin/sh", "-c", cmd], timeout=5).returncode == 0
    assert os.read(old_reader, 100) == b"match off\n"
    os.close(reader)
    os.close(old_reader)


STATE_ON = "console ga36\nperformance image off\nscenario game\ncurrent game\nmatch on\n"
# the contract's file since lume-integration 3.2 (`version 1` and the service's `pid` first)
STATE_V1 = "version 1\npid 812\n" + STATE_ON + "enabled default 1\n"


def test_the_performance_mode_of_a_match_is_seen_in_the_power_state_first():
    began = "12:00 4 power OK profile: game -> game (overclock global off) (performance global off)"
    on = "12:01 4 power OK profile: game -> game (overclock global off) (performance match on)"
    assert link_match.performance_source([began, "12:01 4 power OK match: on", on]) == "match on"
    # the state decides, and the events.log line is told next to it
    assert link_match.match_power_ok(STATE_V1, [began, on], True) == (
        True, "power state: match on in a game; events.log: performance match on")
    # the person's own mode for the game stays: the match changes nothing and it is still on
    own = "12:00 4 power OK profile: game -> game (overclock game on) (performance game on)"
    assert link_match.match_power_ok(STATE_ON, [own]) == (
        True, "power state: match on in a game; events.log: performance game on")
    # the event is not flushed to the card yet (the R36S, 2026-12-21): no failure for that
    ok, why = link_match.match_power_ok(STATE_V1, [], True)
    assert ok and "no profile event yet" in why
    ok, why = link_match.match_power_ok(STATE_V1, [began], True)
    assert ok and "global off" in why and "not flushed yet" in why
    # what the state says is a failure
    ok, why = link_match.match_power_ok(STATE_ON.replace("match on\n", ""), [began, on])
    assert not ok and "no `match on`" in why
    ok, why = link_match.match_power_ok(STATE_ON.replace("scenario game", "scenario menu"), [on])
    assert not ok and "not in a game" in why
    ok, why = link_match.match_power_ok(STATE_V1 + "manual heavy\n", [on], True)
    assert not ok and "manual" in why
    ok, why = link_match.match_power_ok(STATE_V1.replace("enabled default 1", "enabled card 0"), [on], True)
    assert not ok and "profiles are off" in why
    ok, why = link_match.match_power_ok(STATE_V1, [on], False)
    assert not ok and "not running" in why
    ok, why = link_match.match_power_ok(STATE_V1.replace("version 1", "version 2"), [on], True)
    assert not ok and "version" in why
    ok, why = link_match.match_power_ok("", [on])
    assert not ok and "no power state" in why
    # a `performance_game` header line of power.state is not the `match on` line
    assert not link_match.match_power_ok("performance_game card x on\nscenario game\n", [on])[0]


def test_the_state_of_an_older_image_has_no_version_or_pid():
    # before lume-integration 3.2 power.state is the plain file: still read
    assert link_match.power_pid(STATE_ON) is None
    assert link_match.power_pid(STATE_V1) == "812"
    assert link_match.power_pid("pid x\n") is None
    assert link_match.power_state_ok(STATE_ON)[0]
    assert link_match.POWER_STATE == "/run/lume/power/state"
    assert link_match.POWER_STATE_OLD == "/run/lume/power.state"
    # the read tries the contract's file, then the old path
    assert link_match.POWER_STATE_CAT.index(link_match.POWER_STATE) < link_match.POWER_STATE_CAT.index(
        link_match.POWER_STATE_OLD)


def test_the_power_check_does_not_wait_for_the_log_flush():
    """With the state saying `match on` and no profile event in events.log, one read passes."""
    c = object.__new__(link_match.Console)
    c.events_mark = 0

    def sh(cmd: str) -> str:
        if cmd == link_match.POWER_STATE_CAT:
            return STATE_V1
        if cmd.startswith("[ -d /proc/812 ]"):
            return "yes\n"
        return ""       # events.log: empty, the card has not been flushed
    c.sh = sh
    ok, why = c.match_power_ok()
    assert ok and "no profile event yet" in why
    # a dead service pid in the state is no witness
    c.sh = lambda cmd: STATE_V1 if cmd == link_match.POWER_STATE_CAT else ""
    ok, why = c.match_power_ok()
    assert not ok and "not running" in why


def test_the_open_step_waits_the_time_given_and_its_failure_is_kept():
    text = link_match.open_script("r36s", "psx", 7, 150)
    assert 'type = "open_game"' in text and 'system = "psx"' in text and "position = 7" in text
    assert "timeout = 150\n" in text
    assert "timeout = 60\n" in link_match.open_script("r36s", "nes", 1)
    from lume_tool import scripts

    assert scripts.loads(text).steps[-1].timeout == 150     # the dev tool reads the script
    out = ("passo 1 home: ok\n"
           "passo 2 open: FALHOU (timeout after 60s waiting for an event (category game, pattern x))\n")
    assert link_match.step_failure(out).startswith("passo 2 open: FALHOU (timeout after 60s")
    assert link_match.step_failure("error: the console r36s is not in the script\n").startswith("error")
    assert link_match.step_failure("") == "no output"


def test_the_proxy_runs_in_this_python_so_the_cut_signal_reaches_it():
    argv = link_match.proxy_argv("10.55.237.17", 55435)
    assert argv[:3] == [sys.executable, "-m", "lume_link_proxy.cli"]
    assert argv[3:] == ["--center", "10.55.237.17", "--port", "55435"]
    assert "--cut-after" not in argv


def _outcome(**kinds):
    check = link_match.Check()
    for kind, ok in kinds.items():
        check(kind, ok, kind=kind)
    return link_match.Outcome(check, roles={"R36S": "center", "GA36": "member"},
                              speeds={"R36S": [(59.7, 59.73)], "GA36": [(59.0, 59.73), (59.2, 59.73)]},
                              link_lines={"R36S": ["link: answer avg 2.0 ms, max 3.0 ms"]},
                              speed=(59.1, 59.73))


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
    assert row.speed == "59.1/59.73"
    assert row.rtt == {"center": "2.0 ms (max 3.0)", "member": "-"}


def test_a_figure_above_the_nominal_is_marked_in_the_row():
    out = _outcome(run=True)
    out.speeds["GA36"] = [(75.0, 59.73)]
    assert link_suite.row_of("nes", out, ()).fps["member"] == "75.0/59.73+"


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
    assert "fps match" in lines[0] and "fps r36s" in lines[0] and "rtt ga36" in lines[0]
    assert "gba" in lines[2] and "pass" in lines[2] and "59.1/59.73" in lines[2]
    assert "FAIL" in lines[3] and "a console is not at home" in lines[3]
    assert "not run" in lines[4]
    assert lines[-3] == "1 of 2 systems passed, 1 not in the config"
    assert lines[-2].startswith("fps match: the lower of both consoles")
    assert lines[-1].startswith("netplay: the game frames")
    assert link_suite.exit_code(rows) == 1
    assert link_suite.exit_code([rows[0], rows[2]]) == 0


def test_the_match_options_of_a_system():
    suite = link_suite.parse_config(GOOD, BASE)
    args = link_suite.match_args(suite, suite.plans["gba"], None)
    assert (args.game, args.member_game, args.center, args.system) == ("first", "second", "r36s", "gba")
    assert args.home and args.match_on and args.cut_by_proxy and args.cut
    assert args.replay == suite.plans["gba"].replay and args.min_speed == 0.95
    assert args.open_timeout == 60
    assert link_suite.match_args(suite, suite.plans["snes"], "fbneo").use_core == "fbneo"
    assert link_suite.match_args(suite, suite.plans["snes"], None).open_timeout == 150
    ga = link_suite.parse_config(GOOD.replace('center = "r36s"', 'center = "ga36"'), BASE)
    assert link_suite.match_args(ga, ga.plans["gba"], None).game == "second"


CABLE_AND_LOCKSTEP = """
center = "r36s"

[systems.gb]
replay_delay = 5
[systems.gb.r36s]
game = "first"
replay = "gb-r36s.evrec"
[systems.gb.ga36]
game = "second"
replay = "gb-ga36.evrec"

[systems.gbc]
[systems.gbc.r36s]
game = "third"
replay = "gbc-r36s.evrec"
[systems.gbc.ga36]
game = "fourth"
replay = "gbc-ga36.evrec"

[systems.n64]
replay_delay = 30
open_timeout = 150
min_speed = 0.9
[systems.n64.r36s]
game = "same"
replay = "n64-r36s.evrec"
[systems.n64.ga36]
game = "same"
replay = "n64-ga36.evrec"
"""


def test_gb_gbc_and_n64_take_their_recorded_buttons_and_their_own_path():
    from lume_tool import catalog

    suite = link_suite.parse_config(CABLE_AND_LOCKSTEP, BASE)
    linking = link_suite.link_systems(catalog.load())
    for sid, kind in (("gb", "cable"), ("gbc", "cable"), ("n64", "lockstep")):
        plan = suite.plans[sid]
        assert sid in linking and linking[sid] is None      # the default core links on both arches
        assert set(plan.replay) == {"r36s", "ga36"}
        assert plan.replay["ga36"] == BASE / link_suite.recording_name(sid, "ga36")
        args = link_suite.match_args(suite, plan, linking[sid])
        assert args.replay == plan.replay and args.use_core is None and args.cut_by_proxy
        for arch in ("armv7", "aarch64"):
            core, mode = link_match.link_mode(sid, arch, args.use_core)
            assert link_match.match_kind(core, mode) == kind
    # one game for both consoles in the N64 (the same one is required), two games in a GB trade
    n64 = suite.plans["n64"]
    assert n64.games == {"r36s": "same", "ga36": "same"}
    assert (n64.replay_delay, n64.open_timeout, n64.min_speed) == (30, 150, 0.9)
    assert suite.plans["gb"].games == {"r36s": "first", "ga36": "second"}
    assert link_suite.match_args(suite, suite.plans["gb"], None).replay_delay == 5


def test_the_open_timeout_of_a_config():
    suite = link_suite.parse_config(GOOD, BASE)
    assert suite.plans["gba"].open_timeout == 60
    with pytest.raises(link_suite.ConfigError, match="open_timeout must be at least"):
        link_suite.parse_config("open_timeout = 0\n[systems.nes.r36s]\ngame='a'\n"
                                "[systems.nes.ga36]\ngame='b'\n", BASE)


def test_the_recording_name():
    assert link_suite.recording_name("gba", "ga36") == "gba-ga36.evrec"


def test_the_command_line_refuses_a_wrong_config(tmp_path, capsys, monkeypatch):
    # before any console is asked anything: this test ran a command on one that was measuring (2027-01-02)
    monkeypatch.setattr(link_suite, "nobody_watches", lambda: pytest.fail("a console was asked"))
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


KEYS = """
[systems.gb.r36s]
game = "a"
keys = "down,start"
[systems.gb.ga36]
game = "a"
"""


def test_keys_reach_the_match_for_the_console_that_has_them():
    suite = link_suite.parse_config(KEYS, BASE)
    assert link_suite.match_args(suite, suite.plans["gb"], None).keys == {"r36s": "down,start"}


@pytest.mark.parametrize("line", ['keys = ""', "keys = 3", 'keys = "a"\nreplay = "x.evrec"'])
def test_bad_keys_are_refused(line):
    with pytest.raises(link_suite.ConfigError):
        link_suite.parse_config(KEYS.replace('keys = "down,start"', line), BASE)


def test_a_paused_system_is_in_the_suite_only_on_request():
    assert "psx" not in link_suite.link_systems(link_suite.link_catalog(argparse.Namespace(include_paused=False)))
    assert "psx" in link_suite.link_systems(link_suite.link_catalog(argparse.Namespace(include_paused=True)))
    suite = link_suite.parse_config(GOOD, BASE)
    args = link_suite.match_args(suite, suite.plans["snes"], None)
    assert (args.include_paused, args.min_free, args.hold) == (False, None, 45)
    args = link_suite.match_args(suite, suite.plans["snes"], None, True, 60, 300)
    assert (args.include_paused, args.min_free, args.hold) == (True, 60, 300)


@pytest.mark.parametrize("on, mounted", [(None, ["10.0.0.1", "10.0.0.2"]), ("ga36", ["10.0.0.2"])])
def test_the_retroarch_under_test_goes_to_both_consoles_or_to_one(monkeypatch, on, mounted):
    from lume_link_proxy import lume

    consoles = [argparse.Namespace(address="10.0.0.1", model="r36s"), argparse.Namespace(address="10.0.0.2", model="ga36")]
    seen = []
    monkeypatch.setattr(lume, "consoles", lambda: consoles)
    monkeypatch.setattr(link_suite, "mount_program", lambda host, folder: seen.append(host))
    monkeypatch.setattr(link_suite, "unmount_program", lambda host: seen.append("-" + host))
    monkeypatch.setattr(link_suite, "nobody_watches", lambda: None)
    watch = argparse.Namespace(end=lambda: seen.append("compared"))
    monkeypatch.setattr(link_suite, "config_watches", lambda: [watch])
    monkeypatch.setattr(link_suite, "run_suite", lambda args: 0)
    assert link_suite.cmd_run(argparse.Namespace(retroarch_bin=Path("x"), retroarch_on=on, core=None)) == 0
    assert seen == mounted + ["-" + h for h in mounted] + ["compared"]


@pytest.mark.parametrize("seconds, ends", [(2, True), (99, False)])
def test_the_program_under_test_goes_away_only_after_it_ended(tmp_path, seconds, ends):
    (tmp_path / "pidof").write_text(f'#!/bin/sh\nn=$(cat {tmp_path}/n 2>/dev/null || echo 0)\necho $((n + 1)) > {tmp_path}/n\n[ "$n" -lt {seconds} ]\n')
    (tmp_path / "umount").write_text(f"#!/bin/sh\necho gone >> {tmp_path}/log\n")
    (tmp_path / "sleep").write_text("#!/bin/sh\n")
    (tmp_path / "grep").write_text("#!/bin/sh\nexit 0\n")
    for name in ("pidof", "umount", "sleep", "grep"):
        (tmp_path / name).chmod(0o755)
    script = link_suite.UNMOUNT.replace(link_suite.PROGRAM_RAM, str(tmp_path / "program"))
    (tmp_path / "program").write_text("x")
    out = subprocess.run(["sh", "-c", script], capture_output=True, text=True, env={"PATH": f"{tmp_path}:/usr/bin:/bin"}).stdout
    assert (tmp_path / "log").exists() == ends == (not (tmp_path / "program").exists())
    assert ("runs" in out) != ends


def test_one_console_needs_a_retroarch_under_test():
    with pytest.raises(SystemExit):
        link_suite.main(["run", "--config", "x", "--retroarch-on", "ga36"])


def test_the_frames_waited_with_the_states_full():
    line = "Lume stats: 281 frames, 2 rollbacks replaying 16 frames in 24 ms, stalled 19 (latency 1, server 2, fast {}), input"
    assert link_match.full_waits([line.format(16), "other", line.format(3)]) == 19
