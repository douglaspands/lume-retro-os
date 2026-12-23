"""`lume bench run` (lume-gpu task 1.5, D5; Lume only since 1.8) against a fake `lume dev`
console: the order of the steps, the refusals outside the battery or temperature range, and the
documented command line end to end (records written, then `lume bench report`). No device, no
ssh, no factory system."""
from __future__ import annotations

import json
import tomllib

import pytest

from lume_tool import bench_collect as bc
from lume_tool import bench_formats as bf
from lume_tool import bench_run as br
from lume_tool import cli, dev_game, dev_run
from lume_tool.paths import REPO_ROOT

SECRET = "Secret Game Title"
PERIOD_NS = 16_666_667
BASE_NS = 1_000_000_000_000

SET_TOML = """schema_version = 1

[[entry]]
id = "00000000a1"
class = "ps1"
weight = "heavy"
segment = "savestate"

[[entry]]
id = "00000000b1"
class = "2d"
weight = "control"
segment = "demo"
"""

NAV_TOML = """schema_version = 1

[[nav]]
id = "00000000a1"
system = "psx"
position = 3

[[nav]]
id = "00000000b1"
system = "snes"
position = 1
boot_s = 30
keys = "start"
settle_s = 5
"""


# --- the fake console ------------------------------------------------------------------------

def segment_text(cpu_khz, gpu_hz, frames=61) -> str:
    """The collector's answer for a clean 60 Hz segment (the format of bench_collect)."""
    trace = []
    for i in range(frames):
        t = BASE_NS + i * PERIOD_NS
        s = 100 + i
        trace.append(f"  <idle>-0 [000] d.h2. {t // 10**9}.{(t % 10**9) // 1000:06d}: "
                     f"drm_vblank_event: crtc=0, seq={s}, time={t}, high-prec=true")
        u = t + 40_000
        trace.append(f"  retroarch-4242 [001] d.h2. {u // 10**9}.{(u % 10**9) // 1000:06d}: "
                     f"drm_vblank_event_delivered: file=000000001a2b3c4d, crtc=0, seq={s}")
    n = len(trace)
    lines = [bc.PROTOCOL, "uname 6.12.0-lume", "build 20261205-1",
             f"cpumax policy0 {cpu_khz}", f"devfreq ff400000.gpu {gpu_hz}",
             "temp thermal_zone0 47000", "battery 66 Discharging", "backlight 50 100",
             "snap start 1000.00", "stat cpu0 100 0 100 800 0 0 0 0 0 0",
             "drmfd 4242 5", "| drm-client-id:\t7", "| drm-page-flips:\t1000",
             "| drm-engine-fragment:\t1000000000 ns",
             "snap end 1001.00", "stat cpu0 300 0 200 1300 0 0 0 0 0 0",
             "drmfd 4242 5", "| drm-client-id:\t7", f"| drm-page-flips:\t{1000 + frames}",
             "| drm-engine-fragment:\t1500000000 ns",
             "trace-begin", "# tracer: nop", f"# entries-in-buffer/entries-written: {n}/{n}   #P:4",
             *trace, "trace-end",
             "mhead uptime_s,bat_mv,bat_ma,bat_status",
             "mrow 1000.5,3800,-500,Discharging", "end"]
    return "\n".join(lines) + "\n"


class FakeConsole:
    """The R36S on the cable: thermal zones, battery, backlight, the launcher (index, events),
    the virtual gamepad and the collector. `actions` keeps the order."""

    def __init__(self, temps=(45.0,), battery=66, status="Discharging", measure_error=None):
        self.temps = list(temps)
        self.battery = battery
        self.status = status
        self.measure_error = measure_error
        self.lines = []
        self.actions = []
        self.t = 0.0
        self.slept = []
        self.n = 0
        self.system = "-"

    # the clock
    def now(self):
        return self.t

    def sleep(self, s):
        self.t += s
        self.slept.append(s)

    def identify(self):
        return "r36s"

    # one command over ssh
    def run(self, cmd):
        if cmd == br.conditions_command():
            temp = self.temps.pop(0) if len(self.temps) > 1 else self.temps[0]
            self.actions.append(("conditions", temp))
            return (f"{br.CONDITIONS_TAG}\ntemp thermal_zone0 {int(temp * 1000)}\n"
                    f"temp thermal_zone1 {int(temp * 1000) - 2000}\n"
                    f"battery {self.battery} {self.status}\nbacklight 60 100\n")
        if cmd == dev_game.ready_command():
            return "ready\n"
        if cmd.startswith("[ -p /run/lume/ui/cmd ]"):
            return "none\n"         # an image without the launcher's service: the counted Dock
        if cmd.startswith("u=$(id -u game"):
            self.system = cmd.split('if [ "$id" = ')[1].split(" ]")[0]
            return "dock_index=2 dock_count=9 games=5 focus=0\n"
        if cmd == dev_run.count_command():
            return f"{len(self.lines)}\n"
        if cmd == dev_run.pending_command():
            return ""
        if cmd.startswith(f"mkdir -p {br.SWITCH_DIR} && touch ") or \
                cmd.startswith(f"rm -f {br.SWITCH_DIR}/"):
            self.actions.append(("switch", cmd.split()[-1], "rm" not in cmd))
            return ""
        if "-v s=" in cmd:
            skip = int(cmd.split("-v s=")[1].split()[0])
            return "\n".join(self.lines[skip:] + [f"{dev_run.COUNT_MARK}{len(self.lines)}"])
        raise AssertionError(cmd)

    def keys(self, seq):
        self.actions.append(("keys", seq))
        self.n += 1
        if seq.startswith("b*4"):
            self.lines.append(f"2026-12-05T10:00:{self.n:02d} 7 game OK {self.system} retroarch "
                              f"core_x start content={SECRET}")
        elif seq == "fn+start":
            self.lines.append(f"2026-12-05T10:01:{self.n:02d} 7 game OK {self.system} retroarch "
                              f"core_x exit=0 end=quit-combo secs=80 content={SECRET}")

    def collect(self, measure_s):
        self.actions.append(("collect", measure_s))
        if self.measure_error:
            raise bc.CollectError(self.measure_error)
        text = segment_text(1296000, 480000000)
        return bc.analyse(bc.parse_segment(text))

    def device(self):
        return br.Device("fake", "r36s", run=self.run, keys=self.keys, collect=self.collect,
                         identify=self.identify, sleep=self.sleep, now=self.now)


def entries(ids=("00000000a1",)):
    es = {e.id: e for e in bf.parse_bench_set(tomllib.loads(SET_TOML))}
    nav = br.parse_nav(tomllib.loads(NAV_TOML))
    return [(es[i], nav[i]) for i in ids]


def session(console, tmp_path, ids=("00000000a1",), runs=3, **kw):
    plan = br.Plan(entries=entries(ids), console="r36s", out_dir=tmp_path / "runs", runs=runs,
                   cool_poll_s=15, **kw)
    out = []
    return br.Session(console.device(), plan, say=out.append), out


# --- navigation file -------------------------------------------------------------------------

def test_nav_file_parses_and_defaults():
    nav = br.parse_nav(tomllib.loads(NAV_TOML))
    a = nav["00000000a1"]
    assert (a.system, a.position, a.boot_s, a.keys, a.settle_s) == ("psx", 3, 15.0, "", 3.0)
    assert nav["00000000b1"].keys == "start"


@pytest.mark.parametrize("extra, msg", [
    ('name = "x"', "forbidden field"),
    ('path = "x"', "forbidden field"),
    ('core = "x"', "unknown field"),
    ('keys = "jump"', "unknown button"),
])
def test_nav_file_refuses_names_unknown_fields_and_bad_buttons(extra, msg):
    text = f'schema_version = 1\n[[nav]]\nid = "00000000a1"\nsystem = "psx"\nposition = 1\n{extra}\n'
    with pytest.raises(bf.FormatError, match=msg):
        br.parse_nav(tomllib.loads(text))


@pytest.mark.parametrize("field", ['system = "a b"', 'system = "../x"', "position = 0",
                                   "position = true"])
def test_nav_file_refuses_bad_system_or_position(field):
    base = {"system": 'system = "psx"', "position": "position = 1"}
    base[field.split()[0]] = field
    text = ('schema_version = 1\n[[nav]]\nid = "00000000a1"\n' + "\n".join(base.values()))
    with pytest.raises(bf.FormatError):
        br.parse_nav(tomllib.loads(text))


def test_example_nav_file_matches_the_example_bench_set():
    from lume_tool.paths import REPO_ROOT
    docs = REPO_ROOT / "docs" / "benchmark"
    nav = br.load_nav(docs / "bench-nav.example.toml")
    ids = {e.id for e in bf.load_bench_set(docs / "bench-set.example.toml")}
    assert set(nav) == ids
    readme = (docs / "README.md").read_text()
    assert "lume bench run --console r36s" in readme


def test_segment_keys_savestate_defaults_to_the_load_state_hotkey():
    (a, na), = entries(("00000000a1",))
    (b, nb), = entries(("00000000b1",))
    assert br.segment_keys(a, na) == "fn+l1"
    assert br.segment_keys(b, nb) == "start"


# --- pure pieces -----------------------------------------------------------------------------

def test_conditions_parse_the_hottest_zone_battery_and_brightness():
    c = br.parse_conditions(f"{br.CONDITIONS_TAG}\ntemp thermal_zone0 47500\n"
                            "temp thermal_zone1 51000\nbattery 66 Discharging\nbacklight 30 60\n")
    assert (c.temp_c, c.battery_pct, c.battery_status, c.brightness_pct) == \
        (51.0, 66.0, "Discharging", 50.0)
    with pytest.raises(br.BenchError):
        br.parse_conditions("sh: not found\n")


@pytest.mark.parametrize("pct, status, why", [
    (39, "Discharging", "outside 40%..90%"),
    (91, "Discharging", "outside 40%..90%"),
    (60, "Charging", "not discharging"),
    (60, "Full", "not discharging"),
    (None, None, "no battery reading"),
])
def test_battery_refusal(pct, status, why):
    assert why in br.battery_refusal(br.Conditions(40.0, pct, status, None))


@pytest.mark.parametrize("pct", [40, 65, 90])
def test_battery_inside_the_range(pct):
    assert br.battery_refusal(br.Conditions(40.0, pct, "Discharging", None)) is None


def test_no_command_of_the_run_touches_clock_ceilings_or_a_factory_system():
    assert not hasattr(br, "plan_caps") and not hasattr(br, "cap_command")
    src = (REPO_ROOT / "src" / "lume_tool" / "bench_run.py").read_text()
    assert "factory_inventory" not in src and "--factory" not in src


# --- the session on the fake console ---------------------------------------------------------

RUN_STEPS = ["start conditions", "open", "segment", "warmup", "measure", "close", "record"]


def test_step_order_of_three_runs(tmp_path):
    con = FakeConsole()
    s, out = session(con, tmp_path)
    written = s.run_all()
    assert [st for _, _, st in s.steps[:2]] == ["console", "rest temperature"]
    per_run = [(i, st) for bid, i, st in s.steps[2:]]
    assert per_run == [(i, st) for i in range(3) for st in RUN_STEPS]
    assert [p.name for p in written] == [f"lume-00000000a1-{i}.json" for i in range(3)]
    # what reached the console, in order, for the first run
    first = con.actions[:con.actions.index(("keys", "fn+start")) + 1]
    kinds = [a[0] for a in first]
    assert kinds == ["conditions", "conditions", "keys", "keys", "collect", "keys"]
    assert first[2][1] == dev_game.open_sequence(0, 2, 9, 3)    # the launcher, grid position 3
    assert first[3] == ("keys", "fn+l1")                         # the save state segment
    assert ("collect", 60) in con.actions
    rec = bf.load_run_record(written[0])
    assert rec.run_index == 0 and rec.bench_class == "ps1" and rec.console == "r36s"
    assert rec.warmup_s == 10 and rec.measure_s == 60
    assert rec.start == {"temp_c": 45.0, "battery_pct": 66.0, "brightness_pct": 60.0}
    assert rec.system["kind"] == "lume"       # the Lume's own clocks, no ceiling


def test_waits_boot_settle_and_warmup_in_this_order(tmp_path):
    con = FakeConsole()
    s, _ = session(con, tmp_path, ids=("00000000b1",), runs=1)
    s.run_all()
    # demo entry: boot 30 s, its own buttons, settle 5 s, warm-up 10 s (launcher waits aside)
    big = [x for x in con.slept if x >= 5]
    assert big == [30, 5, 10]
    assert ("keys", "start") in con.actions and ("keys", "fn+l1") not in con.actions


@pytest.mark.parametrize("battery, status, why", [
    (35, "Discharging", "outside 40%..90%"),
    (95, "Discharging", "outside 40%..90%"),
    (70, "Charging", "not discharging"),
])
def test_refused_outside_the_battery_range_before_any_button(tmp_path, battery, status, why):
    con = FakeConsole(battery=battery, status=status)
    s, _ = session(con, tmp_path)
    with pytest.raises(br.BenchRefused, match=why):
        s.run_all()
    assert not [a for a in con.actions if a[0] in ("keys", "collect")]
    assert not (tmp_path / "runs").exists()


def test_waits_for_the_rest_temperature_then_runs(tmp_path):
    # rest 45 C read on the launcher; the first start is at 52 C, then 49, then 47 (<= 48)
    con = FakeConsole(temps=(45.0, 52.0, 49.0, 47.0))
    s, out = session(con, tmp_path, runs=1)
    s.run_all()
    cooling = [st for _, _, st in s.steps if st == "cooling down"]
    assert len(cooling) == 2
    assert con.slept[:2] == [15, 15]
    assert bf.load_run_record(s.written[0]).start["temp_c"] == 47.0


def test_refused_when_the_soc_does_not_cool_down(tmp_path):
    con = FakeConsole(temps=(45.0, 60.0))
    s, _ = session(con, tmp_path, runs=1, cool_timeout_s=60)
    with pytest.raises(br.BenchRefused, match="not back to rest"):
        s.run_all()
    assert not [a for a in con.actions if a[0] in ("keys", "collect")]


def test_given_rest_temperature_is_used(tmp_path):
    con = FakeConsole(temps=(50.0,))
    s, _ = session(con, tmp_path, runs=1, rest_c=48.0)
    s.run_all()
    assert ("rest temperature" in [st for _, _, st in s.steps])
    assert len(s.written) == 1


def test_measure_error_still_closes_the_game_and_writes_nothing(tmp_path):
    con = FakeConsole(measure_error="no tracefs")
    s, _ = session(con, tmp_path, runs=1)
    with pytest.raises(br.BenchError, match="measurement: no tracefs"):
        s.run_all()
    assert con.actions[-1] == ("keys", "fn+start")
    assert not s.written and not list(tmp_path.rglob("*.json"))


def _names(tmp_path):
    return sorted(p.name for p in (tmp_path / "runs").iterdir())


def test_running_again_completes_what_is_missing(tmp_path):
    # r36s-baseline D1: 1 record, then --runs 3 adds 2; a third call measures nothing
    s, _ = session(FakeConsole(), tmp_path, runs=1)
    s.run_all()
    s2, _ = session(FakeConsole(), tmp_path, runs=3)
    s2.run_all()
    assert _names(tmp_path) == [f"lume-00000000a1-{i}.json" for i in range(3)]
    con = FakeConsole()
    s3, out = session(con, tmp_path, runs=3)
    assert s3.run_all() == []
    assert not con.actions and "nothing to measure" in out[-1]


@pytest.mark.parametrize("have, want", [(0, 3), (1, 2), (3, 0), (4, 0)])
def test_each_entry_runs_up_to_runs(tmp_path, have, want):
    (tmp_path / "runs").mkdir()
    for i in range(have):
        (tmp_path / "runs" / f"lume-00000000a1-{i}.json").write_text("{}")
    s, _ = session(FakeConsole(), tmp_path, runs=3)
    assert [idx for _, _, idx in s.todo()] == list(range(have, have + want))


def test_more_runs_beyond_the_recorded_ones(tmp_path):
    (tmp_path / "runs").mkdir()
    for i in range(3):
        (tmp_path / "runs" / f"lume-00000000a1-{i}.json").write_text("{}")
    s, _ = session(FakeConsole(), tmp_path, runs=3, more=2)
    assert [idx for _, _, idx in s.todo()] == [3, 4]


def test_battery_floor_stops_clean_with_the_runs_missing(tmp_path):
    # r36s-baseline D4: the battery reaches the floor after the 2nd record
    con = FakeConsole()
    s, _ = session(con, tmp_path, runs=3)
    real = con.run
    starts = []

    def run(cmd):
        if cmd == br.conditions_command():
            starts.append(1)
            con.battery = 39 if len(starts) > 3 else 66   # start + 2 runs, then the floor
        return real(cmd)
    s.device.run = run
    with pytest.raises(br.BenchStopped, match="outside 40%") as e:
        s.run_all()
    assert e.value.missing == 1 and len(s.written) == 2
    # no game opened after the refusal: the last action is the 2nd close
    assert con.actions[-1][0] == "conditions" and ("keys", "fn+start") in con.actions


def test_switch_on_before_open_and_off_after_close(tmp_path):
    e, nav = entries()[0]
    e = bf.BenchEntry(e.id, e.cls, e.weight, e.segment, switch="gzdoom-timedemo")
    con = FakeConsole()
    plan = br.Plan(entries=[(e, nav)], console="r36s", out_dir=tmp_path / "runs", runs=1)
    s = br.Session(con.device(), plan, say=lambda m: None)
    s.run_all()
    kinds = [a[0] if a[0] != "switch" else ("on" if a[2] else "off") for a in con.actions]
    on, off = kinds.index("on"), kinds.index("off")
    first_key = kinds.index("keys")
    assert on < first_key and off > len(kinds) - 2
    assert con.actions[on][1] == f"{br.SWITCH_DIR}/gzdoom-timedemo"


def test_switch_removed_after_a_failed_measure(tmp_path):
    e, nav = entries()[0]
    e = bf.BenchEntry(e.id, e.cls, e.weight, e.segment, switch="gzdoom-timedemo")
    con = FakeConsole(measure_error="no tracefs")
    plan = br.Plan(entries=[(e, nav)], console="r36s", out_dir=tmp_path / "runs", runs=1)
    s = br.Session(con.device(), plan, say=lambda m: None)
    with pytest.raises(br.BenchError):
        s.run_all()
    assert con.actions[-1] == ("switch", f"{br.SWITCH_DIR}/gzdoom-timedemo", False)


def test_smoke_accepts_the_cable(tmp_path):
    con = FakeConsole(battery=100, status="Charging")
    s, _ = session(con, tmp_path, runs=1, smoke=True)
    s.run_all()
    assert len(s.written) == 1


def test_smoke_records_live_outside_runs():
    p = br.default_paths("r36s")
    assert p["smoke"].parent.name == "runs-smoke"
    assert p["out"].parent not in p["smoke"].parents


# --- the documented command, end to end, against the fake -----------------------------------

def test_documented_command_runs_against_the_fake_console(tmp_path, monkeypatch, capsys):
    (tmp_path / "bench-set.toml").write_text(SET_TOML)
    (tmp_path / "bench-nav.toml").write_text(NAV_TOML)
    fakes = []

    def factory(host, console):
        fakes.append(FakeConsole())
        return fakes[-1].device()
    monkeypatch.setattr(br, "make_device", factory)
    out_dir = tmp_path / "runs" / "r36s"
    # the command of docs/benchmark/README.md, with the files of this test
    rc = cli.main(["bench", "run", "--console", "r36s",
                   "--set", str(tmp_path / "bench-set.toml"),
                   "--nav", str(tmp_path / "bench-nav.toml"),
                   "--out", str(out_dir)])
    out = capsys.readouterr()
    assert rc == 0, out.err
    files = sorted(p.name for p in out_dir.iterdir())
    assert files == [f"lume-00000000a1-{i}.json" for i in range(3)] + \
        [f"lume-00000000b1-{i}.json" for i in range(3)]
    assert f"next: lume bench report --console r36s {out_dir}" in out.out
    # privacy: the game name of the launcher's events never reaches an output or a record
    assert SECRET not in out.out + out.err
    for p in out_dir.iterdir():
        assert SECRET not in p.read_text()
        bf.check_no_names(json.loads(p.read_text()))
    # then the baseline report of tasks 1.4 and 1.8 over the same records
    report = tmp_path / "r36s.md"
    rc = cli.main(["bench", "report", "--console", "r36s", str(out_dir), "--out", str(report)])
    assert rc == 0, capsys.readouterr().err
    assert SECRET not in report.read_text()


def test_documented_command_refuses_a_missing_nav_entry(tmp_path, monkeypatch, capsys):
    (tmp_path / "bench-set.toml").write_text(SET_TOML)
    (tmp_path / "bench-nav.toml").write_text(NAV_TOML.split("[[nav]]\nid = \"00000000b1\"")[0])
    monkeypatch.setattr(br, "make_device", lambda h, c: pytest.fail("no console before checks"))
    rc = cli.main(["bench", "run", "--console", "r36s",
                   "--set", str(tmp_path / "bench-set.toml"),
                   "--nav", str(tmp_path / "bench-nav.toml"), "--out", str(tmp_path / "o")])
    assert rc == 1
    assert "00000000b1: no navigation entry" in capsys.readouterr().err


def test_documented_command_refusal_exit_code(tmp_path, monkeypatch, capsys):
    (tmp_path / "bench-set.toml").write_text(SET_TOML)
    (tmp_path / "bench-nav.toml").write_text(NAV_TOML)
    monkeypatch.setattr(br, "make_device", lambda h, c: FakeConsole(battery=20).device())
    rc = cli.main(["bench", "run", "--console", "r36s",
                   "--set", str(tmp_path / "bench-set.toml"),
                   "--nav", str(tmp_path / "bench-nav.toml"), "--out", str(tmp_path / "o")])
    assert rc == 3
    err = capsys.readouterr().err
    assert "stopped: battery at 20%" in err
    assert "0 run records written, 6 still missing; run the same command again" in err
