"""`lume bench run` (lume-gpu task 1.5, D5, D12) against a fake `lume dev` console: the order
of the steps, the refusals outside the battery or temperature range, the clock ceilings
requested from `lume-powerctl cap` and put back, and the documented command line end to end
(records written, then `lume bench report`). No device, no ssh."""
from __future__ import annotations

import json
import tomllib

import pytest

from lume_tool import bench_collect as bc
from lume_tool import bench_formats as bf
from lume_tool import bench_run as br
from lume_tool import cli, dev, dev_game, dev_run
from lume_tool import factory_inventory as fi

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
    `lume-powerctl cap`, the virtual gamepad and the collector. `actions` keeps the order."""

    def __init__(self, temps=(45.0,), battery=66, status="Discharging", has_cap=True,
                 drift_during_measure=False, measure_error=None):
        self.temps = list(temps)
        self.battery = battery
        self.status = status
        self.has_cap = has_cap
        self.caps = {"cpu": [1296000, 1296000, 408000], "gpu": [480000000, 480000000, 200000000],
                     "dram": None}
        self.drift = drift_during_measure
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
        if cmd.startswith(br.POWERCTL + " cap"):
            return self._cap(cmd.split()[2:])
        if cmd == dev_game.ready_command():
            return "ready\n"
        if cmd.startswith("u=$(id -u game"):
            self.system = cmd.split('if [ "$id" = ')[1].split(" ]")[0]
            return "dock_index=2 dock_count=9 games=5 focus=0\n"
        if cmd == dev_run.count_command():
            return f"{len(self.lines)}\n"
        if cmd == dev_run.pending_command():
            return ""
        if "-v s=" in cmd:
            skip = int(cmd.split("-v s=")[1].split()[0])
            return "\n".join(self.lines[skip:] + [f"{dev_run.COUNT_MARK}{len(self.lines)}"])
        raise AssertionError(cmd)

    def _cap(self, args):
        if not self.has_cap:
            raise dev.DevError("on the console, `lume-powerctl cap` failed (2): "
                               "usage: lume-powerctl [--mode load|auto]")
        state = "".join(f"{r} - -\n" if v is None else f"{r} {v[0]} {v[1]}\n"
                        for r, v in self.caps.items())
        if not args:
            self.actions.append(("cap?",))
            return state
        want = {}
        for a in args:
            r, _, v = a.partition("=")
            if v != "-":
                want[r] = int(v)
        for r, v in want.items():
            c = self.caps[r]
            if c is None or not c[2] <= v <= c[1]:
                raise dev.DevError(f"on the console, `lume-powerctl cap` failed (3): "
                                   f"refused: {r} {v} outside the table")
        for r, v in want.items():
            self.caps[r][0] = v
        self.actions.append(("cap", " ".join(args)))
        return state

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
        text = segment_text(self.caps["cpu"][0], self.caps["gpu"][0])
        if self.drift:                       # a profile wrote the kernel default back
            self.caps["cpu"][0] = 1296000
        return bc.analyse(bc.parse_segment(text))

    def device(self):
        return br.Device("fake", "r36s", run=self.run, keys=self.keys, collect=self.collect,
                         identify=self.identify, sleep=self.sleep, now=self.now)


def entries(ids=("00000000a1",)):
    es = {e.id: e for e in bf.parse_bench_set(tomllib.loads(SET_TOML))}
    nav = br.parse_nav(tomllib.loads(NAV_TOML))
    return [(es[i], nav[i]) for i in ids]


FACTORY = {"cpu_max_mhz": 1200.0, "gpu_max_mhz": 400.0, "dram_max_mhz": None}


def session(console, tmp_path, ids=("00000000a1",), runs=3, factory=FACTORY, **kw):
    plan = br.Plan(entries=entries(ids), console="r36s", out_dir=tmp_path / "runs", runs=runs,
                   factory_clocks=factory, cool_poll_s=15, **kw)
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
    assert "lume bench run --console r36s" in readme and "lume-powerctl cap" in readme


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


def test_ceilings_are_the_lower_of_lume_and_the_factory():
    state = {"cpu": (1296000, 1296000), "gpu": (480000000, 480000000), "dram": None}
    caps, notes = br.plan_caps(state, {"cpu_max_mhz": 1200, "gpu_max_mhz": 520,
                                       "dram_max_mhz": 786})
    assert caps == {"cpu": 1200000, "gpu": 480000000}            # no DRAM clock on Lume
    assert any("gpu: the factory runs faster" in n for n in notes)
    caps, notes = br.plan_caps(state, {"cpu_max_mhz": None, "gpu_max_mhz": 400,
                                       "dram_max_mhz": None})
    assert caps == {"cpu": 1296000, "gpu": 400000000}
    assert any("cpu: no factory maximum" in n for n in notes)
    assert br.cap_command(caps) == "lume-powerctl cap cpu=1296000 gpu=400000000 dram=-"
    assert br.cap_command() == "lume-powerctl cap"


def test_parse_cap_and_hold():
    st = br.parse_cap("cpu 1200000 1296000\ngpu 400000000 480000000\ndram - -\n")
    assert st == {"cpu": (1200000, 1296000), "gpu": (400000000, 480000000), "dram": None}
    assert br.caps_hold(st, {"cpu": 1200000, "gpu": 400000000}) == []
    assert br.caps_hold(st, {"cpu": 1008000}) == ["cpu"]
    with pytest.raises(br.BenchError):
        br.parse_cap("usage: lume-powerctl\n")


# --- the session on the fake console ---------------------------------------------------------

RUN_STEPS = ["start conditions", "open", "segment", "cap", "warmup", "measure",
             "restore clocks", "close", "record"]


def test_step_order_of_three_runs(tmp_path):
    con = FakeConsole()
    s, out = session(con, tmp_path)
    written = s.run_all()
    assert [st for _, _, st in s.steps[:3]] == ["console", "rest temperature", "clock ceilings"]
    per_run = [(i, st) for bid, i, st in s.steps[3:]]
    assert per_run == [(i, st) for i in range(3) for st in RUN_STEPS]
    assert [p.name for p in written] == [f"lume-00000000a1-{i}.json" for i in range(3)]
    # what reached the console, in order, for the first run
    first = con.actions[:con.actions.index(("keys", "fn+start")) + 1]
    kinds = [a[0] for a in first]
    assert kinds == ["conditions", "cap?", "conditions", "keys", "keys", "cap?", "cap", "cap?",
                     "collect", "cap?", "cap", "keys"]
    assert first[3][1] == dev_game.open_sequence(0, 2, 9, 3)    # the launcher, grid position 3
    assert first[4] == ("keys", "fn+l1")                         # the save state segment
    assert ("collect", 60) in con.actions
    rec = bf.load_run_record(written[0])
    assert rec.run_index == 0 and rec.bench_class == "ps1" and rec.console == "r36s"
    assert rec.warmup_s == 10 and rec.measure_s == 60
    assert rec.start == {"temp_c": 45.0, "battery_pct": 66.0, "brightness_pct": 60.0}
    assert rec.clocks == {"cpu_max_mhz": 1200.0, "gpu_max_mhz": 400.0, "dram_max_mhz": None}


def test_waits_boot_settle_and_warmup_in_this_order(tmp_path):
    con = FakeConsole()
    s, _ = session(con, tmp_path, ids=("00000000b1",), runs=1)
    s.run_all()
    # demo entry: boot 30 s, its own buttons, settle 5 s, warm-up 10 s (launcher waits aside)
    big = [x for x in con.slept if x >= 5]
    assert big == [30, 5, 10]
    assert ("keys", "start") in con.actions and ("keys", "fn+l1") not in con.actions


def test_clocks_requested_from_lume_powerctl_and_put_back(tmp_path):
    con = FakeConsole()
    s, out = session(con, tmp_path, runs=1)
    s.run_all()
    caps = [a[1] for a in con.actions if a[0] == "cap"]
    assert caps == ["cpu=1200000 gpu=400000000 dram=-",           # lower of Lume and factory
                    "cpu=1296000 gpu=480000000 dram=-"]           # the profile's, put back
    assert con.caps["cpu"][0] == 1296000 and con.caps["gpu"][0] == 480000000
    assert any("clock ceilings: cpu=1200000 gpu=400000000" in m for m in out)


def test_uncapped_requests_no_ceiling(tmp_path):
    con = FakeConsole()
    s, out = session(con, tmp_path, runs=1, factory=None)
    s.run_all()
    assert not [a for a in con.actions if a[0] in ("cap", "cap?")]
    assert any("none (uncapped)" in m for m in out)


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
    assert not [a for a in con.actions if a[0] in ("keys", "cap", "collect")]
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
    assert not [a for a in con.actions if a[0] in ("keys", "cap", "collect")]


def test_given_rest_temperature_is_used(tmp_path):
    con = FakeConsole(temps=(50.0,))
    s, _ = session(con, tmp_path, runs=1, rest_c=48.0)
    s.run_all()
    assert ("rest temperature" in [st for _, _, st in s.steps])
    assert len(s.written) == 1


def test_ceiling_lost_during_the_measure_discards_the_run(tmp_path):
    con = FakeConsole(drift_during_measure=True)
    s, _ = session(con, tmp_path, runs=1)
    with pytest.raises(br.BenchRefused, match="changed during the measurement"):
        s.run_all()
    names = [st for _, _, st in s.steps]
    assert names[-2:] == ["restore clocks", "close"]
    assert con.actions[-1] == ("keys", "fn+start")
    assert not s.written and not list(tmp_path.rglob("*.json"))


def test_measure_error_still_restores_the_clocks_and_closes_the_game(tmp_path):
    con = FakeConsole(measure_error="no tracefs")
    s, _ = session(con, tmp_path, runs=1)
    with pytest.raises(br.BenchError, match="measurement: no tracefs"):
        s.run_all()
    assert [a[1] for a in con.actions if a[0] == "cap"][-1] == "cpu=1296000 gpu=480000000 dram=-"
    assert con.actions[-1] == ("keys", "fn+start")


def test_old_lume_powerctl_without_cap_is_explained(tmp_path):
    con = FakeConsole(has_cap=False)
    s, _ = session(con, tmp_path)
    with pytest.raises(br.BenchError, match="older than lume-powerctl 1.2"):
        s.run_all()
    assert not [a for a in con.actions if a[0] == "keys"]


def test_runs_continue_the_numbering_of_earlier_records(tmp_path):
    con = FakeConsole()
    s, _ = session(con, tmp_path, runs=1)
    s.run_all()
    s2, _ = session(FakeConsole(), tmp_path, runs=2)
    s2.run_all()
    assert sorted(p.name for p in (tmp_path / "runs").iterdir()) == \
        [f"lume-00000000a1-{i}.json" for i in range(3)]


# --- the documented command, end to end, against the fake -----------------------------------

def write_inventory(path):
    inv = fi.FactoryInventory(
        console="r36s", system={"kind": "factory", "os": "arkos", "version": "2.0",
                                "kernel": "4.4.189"},
        kernel_build="-", gpu_driver={}, gpu_libs=[], gpu_variant="fbdev",
        gpu_variants_seen=["fbdev"], libc={"kind": "glibc", "version": "2.30"},
        clocks=dict(FACTORY), declared_clocks=dict(FACTORY),
        clock_sources={"cpu": "cpufreq", "gpu": "devfreq", "dram": "none"},
        panel_hz=60.0, panel_hz_source="mode", network={},
        frame_time_methods={m: "ready" for m in bf.FRAME_TIME_METHODS},
        gpu_load_methods={m: "ready" for m in bf.GPU_LOAD_METHODS},
        energy={}, debugfs="absent", tracefs="absent", trace_drm_events=[], tmpfs=[],
        retroarch={}, processes=[])
    fi.dump_inventory(path, inv)


def test_documented_command_runs_against_the_fake_console(tmp_path, monkeypatch, capsys):
    (tmp_path / "bench-set.toml").write_text(SET_TOML)
    (tmp_path / "bench-nav.toml").write_text(NAV_TOML)
    write_inventory(tmp_path / "r36s-arkos-inventory-20261205-100000.json")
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
                   "--factory-inventory",
                   str(tmp_path / "r36s-arkos-inventory-20261205-100000.json"),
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
    # then the report of task 1.4 over the same records (no factory run yet: no comparison)
    report = tmp_path / "r36s.md"
    rc = cli.main(["bench", "report", "--console", "r36s", str(out_dir), "--out", str(report)])
    assert rc == 0, capsys.readouterr().err
    assert SECRET not in report.read_text()


def test_documented_command_refuses_a_missing_nav_entry(tmp_path, monkeypatch, capsys):
    (tmp_path / "bench-set.toml").write_text(SET_TOML)
    (tmp_path / "bench-nav.toml").write_text(NAV_TOML.split("[[nav]]\nid = \"00000000b1\"")[0])
    monkeypatch.setattr(br, "make_device", lambda h, c: pytest.fail("no console before checks"))
    rc = cli.main(["bench", "run", "--console", "r36s", "--uncapped",
                   "--set", str(tmp_path / "bench-set.toml"),
                   "--nav", str(tmp_path / "bench-nav.toml"), "--out", str(tmp_path / "o")])
    assert rc == 1
    assert "00000000b1: no navigation entry" in capsys.readouterr().err


def test_documented_command_refusal_exit_code(tmp_path, monkeypatch, capsys):
    (tmp_path / "bench-set.toml").write_text(SET_TOML)
    (tmp_path / "bench-nav.toml").write_text(NAV_TOML)
    monkeypatch.setattr(br, "make_device", lambda h, c: FakeConsole(battery=20).device())
    rc = cli.main(["bench", "run", "--console", "r36s", "--uncapped",
                   "--set", str(tmp_path / "bench-set.toml"),
                   "--nav", str(tmp_path / "bench-nav.toml"), "--out", str(tmp_path / "o")])
    assert rc == 3
    assert "refused: battery at 20%" in capsys.readouterr().err
