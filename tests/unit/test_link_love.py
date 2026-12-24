"""The pure parts of tests/device/link_love.py (lume-link 13.1)."""
import io
import sys
import zipfile
from pathlib import Path

import pytest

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


# Lume Tennis (lume-tennis 2.2) -------------------------------------------------------------------

HZ = {"R36S": 59.02, "GA36": 55.69}


def tennis(**kw):
    r = {"role": "center", "peer": "ended", "frames": "3600", "played_s": "60.00", "fps": "58.9", "wait_ms": "40",
         "hashes": "60", "desync": "0", "score": "4:2", "games": "1:0", "rtt_ms": "2", "rtt_max_ms": "9",
         "stall_max_ms": "20", "lost_ms": "0", "mark": link_love.TENNIS_MARK, "across": "18:-6", "done": "1"}
    r.update(kw)
    return r


def pair(member=None, **both):
    """Both results, `both` changed on the two and `member` only on the GA36."""
    return {"R36S": tennis(**both), "GA36": tennis(**{"role": "member", "fps": "55.6", **both, **(member or {})})}


SLOW = {"played_s": "100.00", "fps": "50.0", "wait_ms": "40000"}
FAULTY = {"good": {}, "delay": {**SLOW, "rtt_max_ms": "175"}, "loss": {**SLOW, "stall_max_ms": "190"}}
CUT = {"peer": "lost", "frames": "1190", "played_s": "20.0", "hashes": "19", "mark": "-", "done": "0", "lost_ms": "17"}
OPEN = {"R36S": True, "GA36": True}


def failures(results, scenario="good", seconds=60, still_open=None):
    return [what for what, ok, _ in link_love.judge_tennis(results, scenario, seconds, HZ, still_open) if not ok]


@pytest.mark.parametrize("scenario", ["good", "delay", "loss"])
def test_tennis_passes_in_every_scenario_with_an_end(scenario):
    assert failures(pair(**FAULTY[scenario]), scenario) == []
    assert failures(pair({"peer": "playing", "hashes": "59"}, **FAULTY[scenario]), scenario) == []


@pytest.mark.parametrize("scenario", ["good", "delay", "loss"])
@pytest.mark.parametrize("bad,what", [
    ({"desync": "1"}, "GA36: no desync"), ({"hashes": "58"}, "GA36: no desync"), ({"hashes": "0"}, "GA36: no desync"),
    ({"mark": "1"}, "GA36: the state of frame 1200"), ({"mark": "-"}, "GA36: the state of frame 1200"),
    ({"score": "4:3"}, "same score"), ({"done": "0"}, "GA36: the match ended"), ({"frames": "3599"}, "GA36: the match ended"),
    ({"peer": "lost"}, "both connected"), ({"peer": "waiting"}, "both connected"), ({"role": "center"}, "one is the centre"),
])
def test_tennis_fails_on_each_bad_result_of_one_console(scenario, bad, what):
    got = failures(pair(bad, **FAULTY[scenario]), scenario)
    assert len(got) == 1 and what in got[0], got


@pytest.mark.parametrize("scenario", ["good", "delay", "loss"])
@pytest.mark.parametrize("score", ["0:0", "3:0", "0:3", "?"])
def test_tennis_needs_points_of_both_players(scenario, score):
    got = failures(pair(**{**FAULTY[scenario], "score": score}), scenario)
    assert len(got) == 1 and "points of both" in got[0], got


def test_tennis_with_the_same_wrong_mark_on_both_fails():
    assert len(failures(pair(mark="123"))) == 2


@pytest.mark.parametrize("scenario", ["good", "delay", "loss", "cut"])
def test_tennis_without_a_result_fails(scenario):
    alone = {"R36S": tennis(**(CUT if scenario == "cut" else FAULTY[scenario]))}
    assert failures({**alone, "GA36": {}}, scenario, still_open=OPEN)
    assert failures(alone, scenario, still_open=OPEN)
    assert failures({"R36S": {}, "GA36": {}}, scenario, still_open=OPEN)


def test_tennis_judges_the_speed_only_with_the_good_link():
    slow = {"played_s": "61.0"}                       # 59.0 frames a second
    assert failures(pair(slow)) == ["GA36: the game at full speed"]
    assert failures(pair({"fps": "54.0"})) == ["GA36: the screen at the panel's refresh"]
    assert failures(pair({"played_s": "0.00"})) == ["GA36: the game at full speed"]
    for scenario in ("delay", "loss"):
        checks = link_love.judge_tennis(pair(**FAULTY[scenario]), scenario, 60, HZ)
        assert not [w for w, _, _ in checks if "speed" in w or "refresh" in w]
        assert "36.0 frames a second" in next(d for w, _, d in checks if "the match ended" in w)


def test_tennis_fails_when_the_fault_never_reached_the_link():
    assert failures(pair({"rtt_max_ms": "12"}, **FAULTY["delay"]), "delay") == ["GA36: the delay was in the link"]
    assert failures(pair({"stall_max_ms": "20"}, **FAULTY["loss"]), "loss") == ["GA36: blocks were held in the link"]


def test_tennis_cut_needs_both_lost_with_the_game_open():
    assert failures(pair(**CUT), "cut", still_open=OPEN) == []
    for bad, what in (({"peer": "playing"}, "both lost"), ({"peer": "ended"}, "both lost"), ({"desync": "1"}, "no desync"),
                      ({"hashes": "17"}, "no desync"), ({"done": "1"}, "was running"),
                      ({"frames": "10", "hashes": "1"}, "was running")):
        got = failures(pair(bad, **CUT), "cut", still_open=OPEN)
        assert len(got) == 1 and what in got[0], (bad, got)
    assert failures(pair(**CUT), "cut", still_open={"R36S": True, "GA36": False}) == ["GA36: the game is still open"]
    assert len(failures(pair(**CUT), "cut")) == 2


def test_the_scenarios_become_options_the_proxy_takes():
    import argparse

    from lume_link_proxy import cli

    want = {"good": (0, 0, 0), "delay": (80, 0, 0), "loss": (0, 2, 0), "cut": (0, 0, 20)}
    assert set(link_love.SCENARIOS) == set(want)
    for name, faults in want.items():
        argv = link_love.proxy_argv("10.55.8.213", link_love.GAMES["tennis"], link_love.SCENARIOS[name].faults)
        assert argv[1:3] == ["-m", "lume_link_proxy.cli"]
        ap = argparse.ArgumentParser()
        cli.add_arguments(ap)
        got = ap.parse_args(argv[3:])
        assert (got.delay, got.loss, got.cut_after) == faults
        assert (got.center, got.port, got.udp) == ("10.55.8.213", [55435], None)


def test_the_proxy_of_the_other_games_has_no_fault():
    assert link_love.proxy_argv("r36s", link_love.GAMES["natoms"])[3:] == ["--center", "r36s", "--udp", "5047"]
    assert link_love.proxy_argv("r36s", link_love.GAMES["linkpong"])[3:] == ["--center", "r36s", "--port", "55435"]


def test_what_ends_the_reading_of_the_results():
    good, cut = link_love.SCENARIOS["good"], link_love.SCENARIOS["cut"]
    assert link_love.finished(pair(), good) and not link_love.finished(pair({"done": "0"}), good)
    assert link_love.finished(pair(**CUT), cut)
    assert not link_love.finished(pair({"peer": "playing"}, **CUT), cut)
    assert not link_love.finished({"R36S": tennis(**CUT), "GA36": {}}, cut)


@pytest.mark.parametrize("argv", [["--game", "linkpong", "--scenario", "delay"], ["--scenario", "good"],
                                  ["--game", "tennis", "--scenario", "slow"], ["--game", "tennis", "--seconds", "30"]])
def test_bad_options_end_before_any_console_is_touched(argv, monkeypatch):
    monkeypatch.setattr(link_love, "run", lambda args: pytest.fail("it ran"))
    with pytest.raises(SystemExit) as e:
        link_love.main(argv)
    assert e.value.code == 2


class FakeConsole:
    """A console that gives the results of a list, one for each reading (the last one stays)."""
    script: dict[str, list[dict[str, str]]] = {}
    open_after = True
    frozen = False
    card_game = "/roms/love/x.love"
    last_error = ""

    def __init__(self, host, name, game, data):
        self.host, self.name, self.reads, self.conf = host, name, 0, None
        self.steps = []
        FakeConsole.all.append(self)

    def go_home(self): return ""
    def open(self): return True
    def sh(self, cmd): return ""
    def close(self): self.steps.append("close")
    def running(self): return False
    def clean(self): self.steps.append("clean")
    def write_conf(self, role, server, seconds): self.conf = (role, server, seconds)
    def in_game(self): return FakeConsole.open_after

    def result(self):
        lines = self.script[self.name]
        self.reads += 1
        line = lines[min(self.reads, len(lines)) - 1]
        return {**line, "up": "9" if self.frozen else str(self.reads)}


@pytest.fixture
def fake_run(monkeypatch):
    from types import SimpleNamespace

    import lume_link_proxy

    calls = {}

    def popen(argv, **kw):
        calls["argv"] = argv
        return SimpleNamespace(terminate=lambda: None, communicate=lambda timeout: ("", None))

    def end(address, model):
        return SimpleNamespace(address=address, model=model, pc_address="10.0.1.2")

    plan = SimpleNamespace(centre=end("10.0.0.1", "r36s"), members=[end("10.0.1.1", "ga36")])
    now = [0.0]
    monkeypatch.setattr(lume_link_proxy, "make_plan", lambda *a: plan)
    monkeypatch.setattr(lume_link_proxy.lume, "consoles", lambda: [])
    monkeypatch.setattr(link_love, "LoveConsole", FakeConsole)
    monkeypatch.setattr(link_love, "build", lambda game: b"")
    monkeypatch.setattr(link_love.subprocess, "Popen", popen)
    monkeypatch.setattr(link_love, "time", SimpleNamespace(
        monotonic=lambda: now[0], sleep=lambda s: now.__setitem__(0, now[0] + s)))
    monkeypatch.setattr(FakeConsole, "open_after", True)
    FakeConsole.all = []

    def run(argv, results):
        FakeConsole.script = results
        code = link_love.main(argv)
        return code, FakeConsole.all, calls["argv"], now[0]
    return run


def test_a_cut_run_ends_when_both_say_the_link_is_lost(fake_run, monkeypatch):
    playing, lost = pair(**{**CUT, "peer": "playing"}), pair(**CUT)
    script = {"R36S": [playing["R36S"]] * 3 + [lost["R36S"]], "GA36": [playing["GA36"]] * 5 + [lost["GA36"]]}
    code, consoles, argv, took = fake_run(["--game", "tennis", "--scenario", "cut"], script)
    assert code == 0 and argv[-2:] == ["--cut-after", "20"]
    assert took < 20, "it did not end with the loss"
    assert [c.reads for c in consoles] == [7, 7]
    assert consoles[0].conf[2] > 600, "the game would end by itself before the cut"
    assert all(c.steps[-1] == "clean" for c in consoles)


def test_a_cut_run_fails_when_the_game_closed_or_the_link_never_fell(fake_run, monkeypatch):
    lost, playing = pair(**CUT), pair(**{**CUT, "peer": "playing"})
    monkeypatch.setattr(FakeConsole, "open_after", False)
    assert fake_run(["--game", "tennis", "--scenario", "cut"], {n: [r] for n, r in lost.items()})[0] == 1
    monkeypatch.setattr(FakeConsole, "open_after", True)
    assert fake_run(["--game", "tennis", "--scenario", "cut"], {n: [r] for n, r in playing.items()})[0] == 1


def test_a_cut_run_fails_when_the_game_froze(fake_run, monkeypatch):
    monkeypatch.setattr(FakeConsole, "frozen", True)
    assert fake_run(["--game", "tennis", "--scenario", "cut"], {n: [r] for n, r in pair(**CUT).items()})[0] == 1


def test_one_console_that_cannot_be_cleaned_does_not_stop_the_rest(capsys):
    from types import SimpleNamespace

    cleaned, ended = [], []

    def close(c):
        if c.name == "R36S":
            raise SystemExit("the cable is out")
        cleaned.append(c.name)

    consoles = [SimpleNamespace(name=n, card_game="/roms/love/x.love") for n in ("R36S", "GA36")]
    proxy = SimpleNamespace(terminate=lambda: ended.append(1), communicate=lambda timeout: ("", None))
    link_love.close_all(consoles, proxy, close)
    assert cleaned == ["GA36"] and ended == [1]
    assert "FAIL R36S: not cleaned, look for /roms/love/x.love: the cable is out" in capsys.readouterr().out


def test_a_game_the_index_never_lists_is_taken_from_the_card(monkeypatch):
    sent = []
    monkeypatch.setattr(link_love.LoveConsole, "sh", lambda self, cmd: sent.append(cmd) or "")
    monkeypatch.setattr(link_love.LoveConsole, "_ssh", lambda self, cmd: ["true"])

    def never(self):
        raise SystemExit("the index did not list the test game")

    monkeypatch.setattr(link_love.LoveConsole, "refresh_index", never)
    with pytest.raises(SystemExit, match="did not list"):
        link_love.LoveConsole("10.0.0.1", "R36S", link_love.GAMES["tennis"], b"PK")
    assert sent[-1].startswith("rm -f /roms/love/lume-test-tennis.love")


def test_a_run_without_a_scenario_is_the_good_one(fake_run):
    code, consoles, argv, _ = fake_run(["--game", "tennis"], {n: [r] for n, r in pair(fps="60.0").items()})
    assert code == 0 and argv[-2:] == ["--port", "55435"]
    assert [c.conf for c in consoles] == [("center", "10.0.0.1:55435", 60), ("member", "10.0.1.2:55435", 60)]


def test_link_pong_runs_as_before(fake_run):
    results = {"R36S": [done()], "GA36": [done(role="member")]}
    code, consoles, argv, _ = fake_run(["--seconds", "60"], results)
    assert code == 0 and argv[-2:] == ["--port", "55435"] and consoles[0].conf[2] == 60
