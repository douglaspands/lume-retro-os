"""The factory inventory and samples on the PC side (lume-gpu task 1.3).

The script runs for real (bash) on the fake trees of tests/fixtures/factory_trees.py through
a fake ssh runner; nothing opens a connection.
"""
from __future__ import annotations

import json
import os
import subprocess
from pathlib import Path

import pytest

from lume_tool import cli, factory_inventory as fi
from lume_tool.bench_formats import FRAME_TIME_METHODS, GPU_LOAD_METHODS, FormatError
from tests.fixtures import factory_trees


class LocalRunner:
    """Stands in for ssh: checks the command and runs the script it gets on stdin with bash,
    reading the fake tree."""

    def __init__(self, root: Path):
        self.root = root
        self.calls: list[list[str]] = []

    def __call__(self, argv, data, timeout):
        self.calls.append(argv)
        remote = argv[-1]
        assert remote.startswith("sh -s -- ")
        assert data == fi.SCRIPT.read_bytes()
        env = {"LUME_ROOT": str(self.root), "PATH": os.environ.get("PATH", "/usr/bin:/bin")}
        r = subprocess.run(["bash", "-s", "--", *remote.split()[3:]], input=data, env=env,
                           capture_output=True, timeout=timeout)
        return r.returncode, r.stdout, r.stderr


def _console(root: Path, target="ark@192.0.2.10"):
    runner = LocalRunner(root)
    return fi.FactoryConsole(target, runner=runner), runner


@pytest.fixture
def ga36(tmp_path):
    return factory_trees.build(tmp_path / "emuelec", "emuelec-3.4")


@pytest.fixture
def r36s(tmp_path):
    return factory_trees.build(tmp_path / "arkos", "arkos-4.4")


# --- inventory from each fake kernel ------------------------------------------------------

def test_emuelec_inventory(ga36):
    inv = _console(ga36, "root@192.0.2.20")[0].inventory(irq_window=0)
    assert inv.console == "ga36"
    assert inv.system == {"kind": "factory", "os": "emuelec", "version": "EmuELEC 4.8",
                          "kernel": "3.4.39"}
    assert inv.gpu_driver["module"] == "mali" and inv.gpu_driver["loaded_as"] == "module"
    assert inv.gpu_driver["version"] == "r4p0-00rel1"
    assert inv.gpu_driver["gpu"] == "Mali-400"
    assert [lib["soname"] for lib in inv.gpu_libs] == ["libMali.so"]
    assert inv.gpu_libs[0]["versions"] == ["r4p0-00rel1"]
    assert inv.gpu_variant == "fbdev" and inv.gpu_variants_seen == ["fbdev"]
    assert inv.libc == {"kind": "glibc", "version": "2.35"}
    # in use: CPU capped at 1200 by scaling_max; declared 1344 (D12)
    assert inv.clocks == {"cpu_max_mhz": 1200.0, "gpu_max_mhz": 408.0, "dram_max_mhz": 552.0}
    assert inv.declared_clocks["cpu_max_mhz"] == 1344.0
    assert inv.clock_sources == {"cpu": "cpufreq", "gpu": "clk", "dram": "devfreq"}
    assert inv.panel_hz == 55.7 and inv.panel_hz_source == "disp-sysfs"
    assert inv.network == {"interfaces": [{"if": "wlan0", "wireless": True, "up": True}],
                           "usb_gadget": False}
    assert inv.frame_time_methods == {
        "drm-vblank-trace": "absent", "interrupts-debugfs": "ready",
        "retroarch-status": "needs-menu-option", "overlay-capture": "ready"}
    assert inv.gpu_load_methods == {"fdinfo": "absent", "devfreq": "absent",
                                    "debugfs": "ready", "none": "ready"}
    assert inv.energy == {"battery": True, "current": True, "voltage": True, "power": False}
    assert inv.tmpfs == ["dev/shm", "run"]
    assert inv.retroarch["network_cmd_port"] == 55355


def test_arkos_inventory(r36s):
    inv = _console(r36s)[0].inventory(irq_window=0)
    assert inv.console == "r36s"
    assert inv.system["os"] == "arkos" and inv.system["version"] == "ArkOS 2.0 (05202026)"
    assert inv.system["kernel"] == "4.4.189"
    assert inv.gpu_driver["module"] is None and inv.gpu_driver["loaded_as"] == "builtin"
    assert inv.gpu_driver["version"] == "r13p0-01rel0"
    assert inv.gpu_driver["gpu"] == "Mali-G31 1 cores r0p0 0x7093"
    assert sorted({lib["libdir"] for lib in inv.gpu_libs}) == [
        "usr/lib/aarch64-linux-gnu", "usr/lib/arm-linux-gnueabihf"]
    assert inv.gpu_variant == "gbm"
    assert inv.libc == {"kind": "glibc", "version": "2.30"}
    assert inv.clocks == {"cpu_max_mhz": 1296.0, "gpu_max_mhz": 520.0, "dram_max_mhz": 666.0}
    assert inv.declared_clocks["dram_max_mhz"] == 786.0
    assert inv.clock_sources == {"cpu": "cpufreq", "gpu": "devfreq", "dram": "devfreq"}
    assert inv.panel_hz == 59.02 and inv.panel_hz_source == "drm-debugfs"
    assert inv.network["usb_gadget"] is True
    assert inv.network["interfaces"] == [{"if": "wlan0", "wireless": True, "up": False}]
    assert inv.frame_time_methods == {
        "drm-vblank-trace": "needs-kernel-write", "interrupts-debugfs": "ready",
        "retroarch-status": "ready", "overlay-capture": "ready"}
    assert inv.gpu_load_methods["devfreq"] == "ready"
    assert inv.trace_drm_events[0] == "drm_vblank_event"
    assert any("kernel switch" in n for n in inv.notes)
    assert "retroarch" in inv.processes


def test_both_inventories_cover_every_method_of_the_frozen_enums(ga36, r36s):
    for root in (ga36, r36s):
        inv = _console(root)[0].inventory(irq_window=0)
        assert set(inv.frame_time_methods) == set(FRAME_TIME_METHODS)
        assert set(inv.gpu_load_methods) == set(GPU_LOAD_METHODS)


def test_arkos_as_a_normal_user_needs_root_for_debugfs(r36s):
    if os.geteuid() == 0:
        pytest.skip("root reads a folder without permissions")
    dbg = r36s / "sys/kernel/debug"
    dbg.chmod(0o000)
    try:
        inv = _console(r36s)[0].inventory(irq_window=0)
    finally:
        dbg.chmod(0o755)
    assert inv.debugfs == "unreadable"
    assert inv.frame_time_methods["drm-vblank-trace"] == "needs-root"
    assert inv.frame_time_methods["interrupts-debugfs"] == "ready"  # /proc/interrupts
    assert inv.panel_hz_source == "mode" and inv.panel_hz == 59.0  # no DRM summary
    assert any("not root" in n for n in inv.notes)


def test_inventory_round_trip_and_names_check(r36s, tmp_path):
    inv = _console(r36s)[0].inventory(irq_window=0)
    path = tmp_path / "inv.json"
    fi.dump_inventory(path, inv)
    assert fi.load_inventory(path).to_dict() == inv.to_dict()
    data = json.loads(path.read_text())
    assert data["schema_version"] == 1
    for k, v in data["raw"].items():
        assert not str(v).startswith("/"), k


def test_raw_drops_values_that_look_like_paths(r36s):
    (r36s / "dmesg").write_text("[ 1.0] mali ff400000.gpu: created /dev/mali0\n")
    inv = _console(r36s)[0].inventory(irq_window=0)
    assert "gpu_dmesg.1" not in inv.raw
    assert any("looked like a path" in n for n in inv.notes)


def test_the_answer_of_the_other_console_is_refused(r36s):
    with pytest.raises(fi.FactoryError, match="R36S"):
        _console(r36s)[0].inventory(irq_window=0, console="ga36")


# --- parse_inventory -----------------------------------------------------------------------

@pytest.fixture
def good(r36s):
    return _console(r36s)[0].inventory(irq_window=0).to_dict()


@pytest.mark.parametrize("mutate, message", [
    (lambda d: d.update(extra=1), "unknown field"),
    (lambda d: d.pop("clocks"), "missing required field 'clocks'"),
    (lambda d: d["gpu_libs"][0].update(path="x"), "forbidden field 'path'"),
    (lambda d: d.update(processes=["/roms/psp/x"]), "looks like a ROM file name or a path"),
    (lambda d: d["frame_time_methods"].update({"drm-vblank-trace": "maybe"}), "not in"),
    (lambda d: d["frame_time_methods"].pop("overlay-capture"), "expected exactly"),
    (lambda d: d["clocks"].update(cpu_max_mhz="fast"), "number or null"),
    (lambda d: d["system"].update(os="lume"), "not in"),
    (lambda d: d.update(gpu_variant="directfb"), "not in"),
    (lambda d: d.update(panel_hz=None), "'none' exactly"),
    (lambda d: d.update(schema_version=2), "schema_version"),
])
def test_parse_inventory_refuses(good, mutate, message):
    mutate(good)
    with pytest.raises(FormatError, match=message):
        fi.parse_inventory(json.loads(json.dumps(good)))


# --- answer parsing details ------------------------------------------------------------------

def test_parse_kv_needs_schema_and_end():
    with pytest.raises(fi.FactoryError, match="truncated"):
        fi.parse_kv("schema=1\nkernel_release=4.4.189\n")
    with pytest.raises(fi.FactoryError, match="schema"):
        fi.parse_kv("schema=9\nend=1\n")
    assert fi.parse_kv("schema=1\nnoise\na = b=c\nend=1\n")["a"] == "b=c"


@pytest.mark.parametrize("value, mhz", [
    (520000000, 520.0), (1344000, 1344.0), (552000, 552.0), (408, 408.0), (666000000, 666.0)])
def test_clock_units(value, mhz):
    assert fi._to_mhz(value) == mhz


def test_panel_rate_from_the_interrupt_window():
    kv = {"irq0.uptime": "10.00", "irq1.uptime": "12.00",
          "irq0.33": "1000 GICv2 45 Level ff460000.vop", "irq1.33": "1118 GICv2 45 Level ff460000.vop",
          "irq0.35": "10 GICv2 126 Level GPU", "irq1.35": "5000 GICv2 126 Level GPU"}
    assert fi._panel_hz(kv) == (59.0, "vblank-irq")


def test_variant_prefers_the_library_name_then_a_running_x_server():
    libs = [{"symbols": ["gbm_create_device", "XOpenDisplay"]}]
    assert fi._variant(libs, ["x11"], {})[0] == "x11"
    assert fi._variant(libs, [], {"processes": "Xorg retroarch"})[0] == "x11"
    assert fi._variant(libs, [], {"processes": "retroarch"}) == ("gbm", ["gbm", "x11"])
    assert fi._variant([], [], {}) == ("unknown", [])


def test_musl_and_unknown_libc():
    assert fi._libc({"libc.1.soname": "ld-musl-armhf.so.1"}) == {"kind": "musl", "version": None}
    assert fi._libc({}) == {"kind": "unknown", "version": None}


def test_fdinfo_only_on_a_mainline_kernel_with_lima_or_panfrost():
    assert fi._gpu_load_methods({"kernel_release": "6.18.62"}, "readable", {},
                                "panfrost")["fdinfo"] == "ready"
    assert fi._gpu_load_methods({"kernel_release": "4.4.189"}, "readable", {},
                                "rockchip-drm")["fdinfo"] == "absent"


# --- samples ------------------------------------------------------------------------------

SAMPLES = """begin 1 2
s 100.00
stat cpu  10 0 0 90 0 0 0 0 0 0
stat cpu0 50 0 0 50 0 0 0 0 0 0
stat cpu1 10 0 0 90 0 0 0 0 0 0
irq 33 1000 GICv2 45 Level ff460000.vop
irq 36 500 GICv2 125 Level JOB
devload ff400000.gpu 40@400000000Hz
bat -400000 4000000 - Discharging 80
s 101.00
stat cpu  10 0 0 90 0 0 0 0 0 0
stat cpu0 100 0 0 100 0 0 0 0 0 0
stat cpu1 20 0 0 180 0 0 0 0 0 0
irq 33 1059 GICv2 45 Level ff460000.vop
irq 36 620 GICv2 125 Level JOB
devload ff400000.gpu 60@400000000Hz
bat -400000 3900000 - Discharging 80
s 102.00
stat cpu0 150 0 0 150 0 0 0 0 0 0
stat cpu1 30 0 0 270 0 0 0 0 0 0
irq 33 1119 GICv2 45 Level ff460000.vop
irq 36 700 GICv2 125 Level JOB
devload ff400000.gpu 50@400000000Hz
bat 0 3900000 - Charging 80
end 1
"""


def test_parse_samples_and_series():
    s = fi.parse_samples(SAMPLES)
    assert len(s) == 3
    assert fi.irq_rates(s, "33") == [59.0, 60.0]
    assert fi.irq_rates(s, "36") == [120.0, 80.0]
    assert fi.cpu_load_pct(s) == [50.0, 10.0]
    assert fi.gpu_load_pct(s) == 50.0
    assert fi.mean_power_mw(s) == 1580.0  # only the discharging samples
    assert fi.irq_rates(s, "99") == []


def test_utgard_utilization_counts_out_of_256():
    text = "s 1\ngpuutil utilization_gp_pp 128\ns 2\ngpuutil utilization_gp_pp 64\nend 1\n"
    assert fi.gpu_load_pct(fi.parse_samples(text)) == 37.5


def test_parse_samples_refuses_running_or_truncated():
    with pytest.raises(fi.FactoryError, match="not ended"):
        fi.parse_samples("pid 4\nbegin 1 60\ns 1\nstate running\n")
    with pytest.raises(fi.FactoryError, match="truncated"):
        fi.parse_samples("s 1\ns 2\n")
    with pytest.raises(fi.FactoryError, match="two samples"):
        fi.parse_samples("s 1\nend 1\n")


def test_sample_over_the_fake_ssh(r36s):
    fc, runner = _console(r36s)
    samples = fc.sample(1)
    assert runner.calls[-1][-1] == "sh -s -- sample 1"
    assert len(samples) == 2
    assert samples[0].devload == {"ff400000.gpu": "37@400000000Hz"}
    assert samples[0].cpu["cpu0"] == (1255, 6265)  # busy = total - idle - iowait
    assert fi.cpu_load_pct(samples) == [0.0, 0.0, 0.0, 0.0]  # a frozen fake tree


def test_detached_run_over_the_fake_ssh(r36s):
    (r36s / "dev/shm").mkdir(parents=True)
    fc, runner = _console(r36s)
    fc.start(1, "t1")
    out = r36s / "dev/shm/lume-bench-t1.txt"
    import time
    end = time.monotonic() + 10
    while time.monotonic() < end and "end 1" not in (out.read_text() if out.exists() else ""):
        time.sleep(0.05)
    samples = fc.fetch("t1")
    assert len(samples) == 2 and not out.exists()
    assert [c[-1] for c in runner.calls] == ["sh -s -- start 1 t1", "sh -s -- fetch t1"]
    with pytest.raises(fi.FactoryError, match="tag"):
        fc.start(1, "../x")


# --- ssh and CLI ------------------------------------------------------------------------------

def test_ssh_argv_allows_a_password_and_skips_the_shared_channel():
    argv = fi.ssh_argv("ark@192.0.2.10", "sh -s -- inventory 2")
    assert argv[0] == "ssh" and argv[-2:] == ["ark@192.0.2.10", "sh -s -- inventory 2"]
    assert "BatchMode=yes" not in argv
    assert not any(a.startswith("ControlPath=") for a in argv)
    assert "StrictHostKeyChecking=no" in argv and "UserKnownHostsFile=/dev/null" in argv
    argv = fi.ssh_argv("192.0.2.10:2222", "true")
    assert argv[-2] == "root@192.0.2.10" and argv[argv.index("-p") + 1] == "2222"


def test_ssh_failure_is_reported():
    def runner(argv, data, timeout):
        return 255, b"", b"Connection refused"
    fc = fi.FactoryConsole("ark@192.0.2.10", runner=runner)
    with pytest.raises(fi.FactoryError, match="Connection refused"):
        fc.inventory(0)


def test_cli_inventory_saves_the_json(r36s, tmp_path, capsys):
    out = tmp_path / "inv.json"
    args = cli._parser().parse_args(
        ["factory", "inventory", "ark@192.0.2.10", "--irq-window", "0", "--out", str(out)])
    rc = fi.main_factory(args, console_factory=lambda t: _console(r36s, t)[0])
    text = capsys.readouterr().out
    assert rc == 0, text
    assert "R36S ArkOS 2.0" in text and "GPU 520 MHz" in text and str(out) in text
    assert fi.load_inventory(out).console == "r36s"


def test_cli_parses_every_action():
    p = cli._parser()
    a = p.parse_args(["factory", "start", "root@192.0.2.20", "70", "run1"])
    assert (a.factory_command, a.target, a.seconds, a.tag) == ("start", "root@192.0.2.20", 70,
                                                               "run1")
    a = p.parse_args(["factory", "fetch", "root@192.0.2.20", "run1"])
    assert a.tag == "run1"


def test_cli_reports_errors(tmp_path, capsys):
    def runner(argv, data, timeout):
        return 255, b"", b"no route"
    args = cli._parser().parse_args(["factory", "sample", "ark@192.0.2.10", "5"])
    rc = fi.main_factory(args, console_factory=lambda t: fi.FactoryConsole(t, runner=runner))
    assert rc == 1 and "no route" in capsys.readouterr().err
