"""lume bench dynarec (lume-gpu 5.1): fake binaries, options and logs."""
import json

import pytest

from lume_tool import bench_dynarec as bd
from lume_tool import bench_formats as bf


def elf(machine: int, payload: bytes = b"") -> bytes:
    head = bytearray(b"\x7fELF" + bytes(60))
    head[18:20] = machine.to_bytes(2, "little")
    return bytes(head) + payload


ARM, A64 = 40, 183


def row(rows, core):
    return next(r for r in rows if r.core == core)


def full_inputs(console="r36s"):
    m = A64 if console == "r36s" else ARM
    jit = b"MIPSComp8Arm64Jit" if console == "r36s" else b"MIPSComp6ArmJit"
    inp = bd.Inputs()
    inp.cores["pcsx_rearmed_lume"] = elf(m, b"new_dynarec_init")
    inp.cores["parallel_n64_lume"] = elf(m, b"dynamic_recompiler new_dyna_start")
    inp.cores["mupen64plus_next_lume"] = elf(m, b"new_dynarec_init")
    inp.cores["picodrive"] = elf(m, b"sh2_drc_init")
    inp.cores["gpsp"] = elf(m, b"translate_block_arm64 translate_block_arm init_caches")
    inp.ppsspp_bin = elf(m, jit)
    return inp


def test_everything_active_has_no_failure():
    rows = bd.check_all("r36s", full_inputs())
    assert not bd.failing(rows)
    assert all(r.option == "ok" and r.symbol == "ok" for r in rows)


def test_unset_option_uses_the_upstream_default():
    r = row(bd.check_all("r36s", full_inputs()), "mupen64plus_next")
    assert r.option == "ok" and r.symbol == "ok" and r.reason.startswith("log:")


def test_interpreter_option_is_missing_with_reason():
    inp = full_inputs()
    inp.opts["pcsx_rearmed_lume"] = 'pcsx_rearmed_drc = "disabled"\n'
    r = row(bd.check_all("r36s", inp), "pcsx_rearmed")
    assert r.option == "missing" and "interpreter value 'disabled'" in r.reason
    assert r.symbol == "ok"


def test_unknown_option_value_is_missing():
    inp = full_inputs()
    inp.opts["mupen64plus_next_lume"] = 'mupen64plus-cpucore = "cached_interpreter"\n'
    r = row(bd.check_all("r36s", inp), "mupen64plus_next")
    assert r.option == "missing"
    inp.opts["mupen64plus_next_lume"] = 'mupen64plus-cpucore = "weird"\n'
    assert "unrecognised" in row(bd.check_all("r36s", inp), "mupen64plus_next").reason


def test_core_without_recompiler_symbol_is_flagged_with_build_note():
    inp = full_inputs("ga36")
    inp.cores["picodrive"] = elf(ARM, b"only interpreter code")
    r = row(bd.check_all("ga36", inp), "picodrive")
    assert r.symbol == "missing" and "compiled OUT" in r.reason
    inp.cores["gpsp"] = elf(ARM, b"nothing")
    g = row(bd.check_all("ga36", inp), "gpsp")
    assert g.symbol == "missing" and "interpreter" in g.reason


def test_wrong_architecture_binary():
    inp = full_inputs("r36s")
    inp.cores["pcsx_rearmed_lume"] = elf(ARM, b"new_dynarec_init")
    r = row(bd.check_all("r36s", inp), "pcsx_rearmed")
    assert r.symbol == "missing" and "another architecture" in r.reason


def test_missing_binary():
    inp = full_inputs()
    del inp.cores["gpsp"]
    r = row(bd.check_all("r36s", inp), "gpsp")
    assert r.symbol == "missing" and "not found" in r.reason


def test_upstream_id_is_used_when_there_is_no_lume_build():
    inp = full_inputs()
    inp.cores["pcsx_rearmed"] = inp.cores.pop("pcsx_rearmed_lume")
    assert row(bd.check_all("r36s", inp), "pcsx_rearmed").symbol == "ok"


def test_log_ok_off_and_unknown():
    inp = full_inputs()
    r = row(bd.check_all("r36s", inp), "mupen64plus_next")
    assert r.log == "unknown"  # no line either way is never a failure
    assert not bd.failing(bd.check_all("r36s", inp))
    inp.logs = "[libretro INFO] Starting R4300 emulator: Dynamic Recompiler\n"
    assert row(bd.check_all("r36s", inp), "mupen64plus_next").log == "ok"
    inp.logs = "Starting R4300 emulator: Cached Interpreter\n"
    r = row(bd.check_all("r36s", inp), "mupen64plus_next")
    assert r.log == "missing" and bd.failing([r])
    # pcsx_rearmed prints nothing about it
    assert row(bd.check_all("r36s", inp), "pcsx_rearmed").log == "unknown"


def test_ppsspp_ini_and_jit_symbol():
    inp = full_inputs()
    inp.ppsspp_ini = "[General]\nCPUCore = 0\n[CPU]\nCPUCore = 0\n"
    r = row(bd.check_all("r36s", inp), "ppsspp")
    assert r.option == "missing" and "'0'" in r.reason
    inp.ppsspp_ini = "[CPU]\nCPUCore = 1\n"
    assert row(bd.check_all("r36s", inp), "ppsspp").option == "ok"
    # the ARM64 JIT string is not the answer on the armv7 console
    inp = full_inputs("ga36")
    inp.ppsspp_bin = elf(ARM, b"MIPSComp8Arm64Jit")
    assert row(bd.check_all("ga36", inp), "ppsspp").symbol == "missing"
    inp.logs = "Switching to interpreter"
    assert row(bd.check_all("ga36", inp), "ppsspp").log == "missing"


def test_parse_opt_and_ini():
    assert bd.parse_opt('a = "b"\n# x\nc-d = "e f"\n') == {"a": "b", "c-d": "e f"}
    assert bd.parse_ini_key("[CPU]\nCPUCore=3\n", "CPU", "CPUCore") == "3"
    assert bd.parse_ini_key("[CPU]\nX=3\n", "CPU", "CPUCore") is None


def test_record_has_no_names_and_validates():
    rows = bd.check_all("ga36", full_inputs("ga36"))
    rec = bd.build_record("ga36", rows)
    bf.check_no_names(rec)
    assert [r["core"] for r in rec["rows"]] == [e.core for e in bd.TABLE]
    assert set(rec["rows"][0]) == {"core", "option", "symbol", "log", "reason"}
    with pytest.raises(bf.FormatError):  # the guard is the real one
        bf.check_no_names({"rows": [{"reason": "x.iso"}]})


def test_every_table_entry_covers_both_architectures():
    for e in bd.TABLE:
        assert set(e.symbols) == {"armv7", "aarch64"}
        assert set(e.dyn_values).isdisjoint(e.interp_values)


def test_load_dir_roundtrip(tmp_path):
    (tmp_path / "cores").mkdir()
    (tmp_path / "opt").mkdir()
    (tmp_path / "ppsspp").mkdir()
    (tmp_path / "logs").mkdir()
    (tmp_path / "cores" / "parallel_n64_lume_libretro.so").write_bytes(elf(A64, b"dynamic_recompiler"))
    (tmp_path / "opt" / "parallel_n64_lume.opt").write_text('parallel-n64-cpucore = "pure_interpreter"\n')
    (tmp_path / "ppsspp" / "ppsspp.ini").write_text("[CPU]\nCPUCore = 1\n")
    (tmp_path / "logs" / "a.log").write_text("Switching to JIT\n")
    inp = bd.load_dir(tmp_path)
    rows = bd.check_all("r36s", inp)
    assert row(rows, "parallel_n64").option == "missing"
    assert row(rows, "parallel_n64").symbol == "ok"
    assert row(rows, "ppsspp").log == "ok" and row(rows, "ppsspp").symbol == "missing"


def test_collect_from_console_with_fake_runners(tmp_path):
    cmds = []

    def run_bin(host, cmd):
        cmds.append(cmd)
        return elf(A64, b"new_dynarec_init") if "pcsx_rearmed_lume" in cmd else b""

    def run_text(host, cmd):
        if "cat /storage/logs" in cmd:
            return "Switching to JIT\nLoading /roms/psp/Some Game.iso\n"
        return 'pcsx_rearmed_drc = "enabled"\n' if "opt" in cmd and "pcsx" in cmd else ""

    d = bd.collect_from_console("h", tmp_path / "pull", run_text=run_text, run_bin=run_bin)
    assert (d / "cores" / "pcsx_rearmed_lume_libretro.so").is_file()
    assert not (d / "cores" / "pcsx_rearmed_libretro.so").exists()
    log = (d / "logs" / "console.log").read_text()
    assert "Switching to JIT" in log and "Game" not in log  # only the lines the check reads
    inp = bd.load_dir(d)
    assert row(bd.check_all("r36s", inp), "pcsx_rearmed").option == "ok"


def test_cli_from_dir_writes_record_and_fails_on_missing(tmp_path, capsys):
    from lume_tool import cli

    (tmp_path / "in" / "cores").mkdir(parents=True)
    (tmp_path / "in" / "cores" / "gpsp_libretro.so").write_bytes(elf(ARM, b"x"))
    out = tmp_path / "out"
    code = cli.main(["bench", "dynarec", "--from-dir", str(tmp_path / "in"),
                     "--console", "ga36", "--out", str(out)])
    assert code == 1
    text = capsys.readouterr().out
    assert "gpsp" in text and "missing" in text
    rec = json.loads(next(out.glob("dynarec-ga36-*.json")).read_text())
    assert rec["console"] == "ga36" and rec["arch"] == "armv7"


def test_cli_from_dir_needs_console(tmp_path, capsys):
    from lume_tool import cli

    assert cli.main(["bench", "dynarec", "--from-dir", str(tmp_path)]) == 2
