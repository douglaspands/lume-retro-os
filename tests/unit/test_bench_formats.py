"""Bench formats (lume-gpu task 1.1): round trip, missing fields, no game names or ROM paths."""
from __future__ import annotations

import copy
import json
from pathlib import Path

import pytest

from lume_tool import bench_formats as bf
from lume_tool.paths import REPO_ROOT

EXAMPLE = REPO_ROOT / "docs" / "benchmark" / "bench-set.example.toml"


def run_dict() -> dict:
    return {
        "schema_version": 1,
        "bench_id": "00000000a1",
        "bench_class": "ps1",
        "console": "r36s",
        "run_index": 0,
        "system": {"kind": "lume", "os": "lume", "version": "20261201-000000", "kernel": "6.12.1"},
        "methods": {"frame_time": "interrupts-debugfs", "gpu_load": "none", "energy": "power-supply"},
        "clocks": {"cpu_max_mhz": 1296, "gpu_max_mhz": None, "dram_max_mhz": 786},
        "panel_hz": 60.0,
        "vsync": True,
        "tearing": False,
        "warmup_s": 10,
        "measure_s": 60,
        "frame_ts_us": None,
        "fps_per_second": [59.9, 60.0, 58.0],
        "cpu_load_pct": [40.5, 30.0, 10.0, 5.0],
        "gpu_load_pct": None,
        "energy": {"mean_power_mw": 2100.0, "discharging": True},
        "start": {"temp_c": 38.0, "battery_pct": 70, "brightness_pct": None},
    }


def patch_dict() -> dict:
    return {
        "schema_version": 1,
        "id": "lume-gpu-0001",
        "record_kind": "patch",
        "console": "r36s",
        "hypothesis": "Fuse multiply-add in the scheduler (src/panfrost/compiler/bi_schedule.c).",
        "variants": ["base", "fma"],
        "shaderdb": {"improved": 10, "worsened": 1, "unchanged": 50, "mean_delta_pct": -2.5},
        "conformance": {"suite": "dEQP-GLES2", "passed": 100, "failed": 0, "regressions": 0},
        "device": {"psp": {"ratio": 1.03, "noise_pct": 1.5, "energy_ratio": None}},
        "decision": "refused",
        "refused_stage": "bench",
        "reason": "gain inside the noise of the class",
    }


# -- bench set ---------------------------------------------------------------------------------


def test_bench_set_example_loads_and_round_trips(tmp_path: Path):
    entries = bf.load_bench_set(EXAMPLE)
    assert [e.cls for e in entries] == ["ps1", "ps1", "2d"]
    assert entries[0].warmup_s == 10 and entries[0].measure_s == 60
    out = tmp_path / "set.toml"
    bf.save_bench_set(out, entries)
    assert bf.load_bench_set(out) == entries


def entry_toml(**over) -> dict:
    e = {"id": "00000000a1", "class": "ps1", "weight": "heavy", "segment": "demo"}
    e.update(over)
    return {"schema_version": 1, "entry": [e]}


@pytest.mark.parametrize("missing", ["id", "class", "weight", "segment"])
def test_bench_entry_missing_field(missing):
    data = entry_toml()
    del data["entry"][0][missing]
    with pytest.raises(bf.FormatError, match=missing):
        bf.parse_bench_set(data)


@pytest.mark.parametrize(
    "over",
    [{"class": "gba"}, {"weight": "medium"}, {"segment": "intro"}, {"id": "Not-Hex"}],
)
def test_bench_entry_bad_value(over):
    with pytest.raises(bf.FormatError):
        bf.parse_bench_set(entry_toml(**over))


@pytest.mark.parametrize("key", ["name", "game", "title", "rom", "path", "file"])
def test_bench_entry_refuses_name_fields(key):
    with pytest.raises(bf.FormatError, match="forbidden"):
        bf.parse_bench_set(entry_toml(**{key: "game-a"}))


def test_bench_set_switch_round_trips(tmp_path: Path):
    # r36s-baseline D2: the run-scoped switch of a native port
    data = entry_toml()
    data["entry"][0]["switch"] = "gzdoom-timedemo"
    entries = bf.parse_bench_set(data)
    assert entries[0].switch == "gzdoom-timedemo"
    p = tmp_path / "set.toml"
    bf.save_bench_set(p, entries)
    assert bf.load_bench_set(p) == entries
    # no switch: the field is not written
    data = entry_toml()
    assert "switch" not in bf.bench_set_to_toml(bf.parse_bench_set(data))


@pytest.mark.parametrize("bad", ["../etc/x", "Gz", "a b", "", 3, "x" * 41])
def test_bench_set_switch_refuses_anything_but_a_plain_name(bad):
    data = entry_toml()
    data["entry"][0]["switch"] = bad
    if bad == "":
        assert bf.parse_bench_set(data)[0].switch == ""
        return
    with pytest.raises(bf.FormatError, match="switch"):
        bf.parse_bench_set(data)


def test_bench_set_duplicate_id():
    data = entry_toml()
    data["entry"].append(dict(data["entry"][0]))
    with pytest.raises(bf.FormatError, match="duplicate"):
        bf.parse_bench_set(data)


def test_bench_set_missing_schema_version():
    with pytest.raises(bf.FormatError, match="schema_version"):
        bf.parse_bench_set({"entry": entry_toml()["entry"]})


# -- run record --------------------------------------------------------------------------------


def test_run_record_round_trip(tmp_path: Path):
    rec = bf.parse_run_record(run_dict())
    out = tmp_path / "run.json"
    bf.dump_run_record(out, rec)
    assert bf.load_run_record(out) == rec
    assert json.loads(out.read_text())["gpu_load_pct"] is None


def test_run_record_absent_gpu_load_does_not_block_others():
    rec = bf.parse_run_record(run_dict())
    assert rec.gpu_load_pct is None and rec.energy["mean_power_mw"] == 2100.0


def test_run_record_gpu_load_present_needs_method():
    d = run_dict()
    d["gpu_load_pct"] = 55.0
    with pytest.raises(bf.FormatError, match="gpu_load"):
        bf.parse_run_record(d)


@pytest.mark.parametrize("key", list(run_dict()))
def test_run_record_missing_field(key):
    d = run_dict()
    del d[key]
    with pytest.raises(bf.FormatError, match=key):
        bf.parse_run_record(d)


@pytest.mark.parametrize(
    "path",
    [("system", "kind"), ("methods", "frame_time"), ("clocks", "cpu_max_mhz"),
     ("energy", "discharging"), ("start", "temp_c")],
)
def test_run_record_missing_nested_field(path):
    d = run_dict()
    del d[path[0]][path[1]]
    with pytest.raises(bf.FormatError, match=path[1]):
        bf.parse_run_record(d)


def test_run_record_needs_frames_in_some_form():
    d = run_dict()
    d["fps_per_second"] = None
    with pytest.raises(bf.FormatError):
        bf.parse_run_record(d)


def test_run_record_timestamps_and_stats():
    d = run_dict()
    d["frame_ts_us"] = [0, 16000, 32000, 48000, 100000]
    d["fps_per_second"] = None
    d["methods"]["frame_time"] = "drm-vblank-trace"
    rec = bf.parse_run_record(d)
    mean, p99 = bf.frame_time_stats(rec.frame_ts_us)
    assert mean == pytest.approx(25.0)
    assert p99 == pytest.approx(52.0)
    d["frame_ts_us"] = [0, 20000, 10000]
    with pytest.raises(bf.FormatError, match="ascending"):
        bf.parse_run_record(d)


@pytest.mark.parametrize("kind, os_", [("factory", "arkos"), ("factory", "emuelec"),
                                       ("lume", "arkos"), ("lume", "emuelec")])
def test_run_record_refuses_any_factory_system(kind, os_):
    d = run_dict()
    d["system"]["kind"], d["system"]["os"] = kind, os_
    with pytest.raises(bf.FormatError):
        bf.parse_run_record(d)


@pytest.mark.parametrize("key", ["name", "game", "title", "rom", "path", "file"])
def test_run_record_refuses_name_fields_at_any_depth(key):
    d = run_dict()
    d[key] = "game-a"
    with pytest.raises(bf.FormatError, match="forbidden"):
        bf.parse_run_record(d)
    d = run_dict()
    d["system"][key] = "game-a"
    with pytest.raises(bf.FormatError, match="forbidden"):
        bf.parse_run_record(d)


@pytest.mark.parametrize("value", ["/roms/psx/game-a.cue", "game-a.chd", "x.ZIP", "C:\\roms\\a",
                                   "~/roms/a"])
def test_run_record_refuses_rom_looking_values(value):
    d = run_dict()
    d["adjustments"] = [value]
    with pytest.raises(bf.FormatError, match="looks like"):
        bf.parse_run_record(d)


def test_run_record_unknown_field_refused():
    d = run_dict()
    d["extra"] = 1
    with pytest.raises(bf.FormatError, match="unknown"):
        bf.parse_run_record(d)


# -- patch record ------------------------------------------------------------------------------


def test_patch_record_round_trip(tmp_path: Path):
    rec = bf.parse_patch_record(patch_dict())
    out = tmp_path / "patch.json"
    bf.dump_patch_record(out, rec)
    assert bf.load_patch_record(out) == rec


@pytest.mark.parametrize("key", list(patch_dict()))
def test_patch_record_missing_field(key):
    d = patch_dict()
    del d[key]
    with pytest.raises(bf.FormatError, match=key):
        bf.parse_patch_record(d)


def test_patch_refused_needs_stage_and_reason():
    d = patch_dict()
    d["refused_stage"] = None
    with pytest.raises(bf.FormatError):
        bf.parse_patch_record(d)
    d = patch_dict()
    d["reason"] = None
    with pytest.raises(bf.FormatError):
        bf.parse_patch_record(d)


def test_patch_accepted_has_no_stage():
    d = patch_dict()
    d["decision"] = "accepted"
    with pytest.raises(bf.FormatError, match="null when accepted"):
        bf.parse_patch_record(d)
    d["refused_stage"] = None
    d["reason"] = None
    assert bf.parse_patch_record(d).decision == "accepted"


def test_patch_device_keys_must_be_classes_not_games():
    d = patch_dict()
    d["device"] = {"game-a": copy.deepcopy(d["device"]["psp"])}
    with pytest.raises(bf.FormatError):
        bf.parse_patch_record(d)


@pytest.mark.parametrize("key", ["name", "game", "title", "rom", "path", "file"])
def test_patch_record_refuses_name_fields(key):
    d = patch_dict()
    d["device"]["psp"][key] = 1
    with pytest.raises(bf.FormatError, match="forbidden"):
        bf.parse_patch_record(d)


def test_patch_hypothesis_refuses_rom_name():
    d = patch_dict()
    d["hypothesis"] = "slow in game-a.iso scene"
    with pytest.raises(bf.FormatError, match="looks like"):
        bf.parse_patch_record(d)
