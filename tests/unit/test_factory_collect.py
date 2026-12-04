"""The read-only collector of the factory systems (lume-gpu task 1.3): the shell script.

Runs `src/lume_tool/factory_collect.sh` with bash (and bash --posix; dash or busybox when the
PC has them) against a fake tree of each factory kernel (EmuELEC 3.4 on the GA36, ArkOS 4.4 on
the R36S), and scans its text for anything that could write outside a tmpfs.
"""
from __future__ import annotations

import hashlib
import os
import re
import shutil
import subprocess
import time
from pathlib import Path

import pytest

from lume_tool.factory_inventory import SCRIPT
from tests.fixtures import factory_trees

SHELLS = [["bash"], ["bash", "--posix"]]
for _sh in ("dash", "busybox"):
    if shutil.which(_sh):
        SHELLS.append([_sh] if _sh == "dash" else [_sh, "sh"])
SHELL_IDS = [" ".join(s) for s in SHELLS]


def run(shell, root: Path, *args: str, timeout: float = 30) -> subprocess.CompletedProcess:
    env = {"LUME_ROOT": str(root), "PATH": os.environ.get("PATH", "/usr/bin:/bin")}
    return subprocess.run([*shell, str(SCRIPT), *args], env=env, capture_output=True,
                          text=True, timeout=timeout)


def kv(text: str) -> dict[str, str]:
    return dict(line.split("=", 1) for line in text.splitlines() if "=" in line)


def snapshot(root: Path) -> dict[str, str]:
    """Every file, link and folder of the tree with its content hash and mtime."""
    out = {}
    for p in sorted(root.rglob("*")):
        rel = str(p.relative_to(root))
        if p.is_symlink():
            out[rel] = "link:" + os.readlink(p)
        elif p.is_dir():
            out[rel] = "dir"
        else:
            st = p.stat()
            out[rel] = hashlib.sha256(p.read_bytes()).hexdigest() + f":{st.st_mtime_ns}"
    return out


@pytest.fixture(params=factory_trees.KINDS)
def tree(request, tmp_path):
    return request.param, factory_trees.build(tmp_path / request.param, request.param)


@pytest.fixture
def ga36(tmp_path):
    return factory_trees.build(tmp_path / "emuelec", "emuelec-3.4")


@pytest.fixture
def r36s(tmp_path):
    return factory_trees.build(tmp_path / "arkos", "arkos-4.4")


# --- the text of the script ---------------------------------------------------------------

def _code_lines(text: str | None = None) -> list[tuple[int, str]]:
    """The script without comments (whole-line and trailing ` # ...`), with line numbers."""
    out = []
    for n, line in enumerate((SCRIPT.read_text() if text is None else text).splitlines(), 1):
        stripped = line.strip()
        if not stripped or stripped.startswith("#"):
            continue
        out.append((n, re.sub(r"\s+#\s.*$", "", line)))
    return out


ALLOWED_REDIRECTS = {"2>/dev/null", ">&2"}
TMPFS_LINE = ') >>"$out" 2>/dev/null </dev/null &'
RM_LINE = 'rm -f -- "$out"'

FORBIDDEN_COMMANDS = (
    "mount", "umount", "cp", "mv", "dd", "tee", "ln", "mkdir", "touch", "chmod", "chown",
    "truncate", "install", "rsync", "scp", "wget", "curl", "insmod", "rmmod", "modprobe",
    "sysctl", "sudo", "su", "doas", "opkg", "apt", "apt-get", "dpkg", "pacman", "apk", "pip",
    "pip3", "yum", "dnf", "zypper", "flatpak", "snap", "systemctl", "reboot", "poweroff",
    "shutdown", "nohup", "rm",
)


def violations(text: str | None = None) -> list[str]:
    """Every line that could write outside the tmpfs sample file, install or mount."""
    found = []
    for n, line in _code_lines(text):
        s = line.strip()
        if s == TMPFS_LINE or s == RM_LINE:
            continue
        rest = line
        for tok in ALLOWED_REDIRECTS:
            rest = rest.replace(tok, "")
        if ">" in rest:
            found.append(f"{n}: redirection: {s}")
        for cmd in FORBIDDEN_COMMANDS:
            # a command word: at the start, after a separator, a pipe or a keyword
            if re.search(rf"(^|[;&|(`]|\$\(|\bthen|\bdo|\belse)\s*{re.escape(cmd)}(\s|$|\))",
                         line):
                found.append(f"{n}: command {cmd}: {s}")
        if re.search(r"\bsed\s+-i", line):
            found.append(f"{n}: sed -i: {s}")
        if re.search(r"\bdmesg\s+-[cCD]", line):
            found.append(f"{n}: clears the kernel log: {s}")
    return found


def test_the_script_has_no_write_install_or_mount():
    assert violations() == []


def test_the_tmpfs_line_and_the_rm_line_appear_where_expected():
    lines = [line.strip() for _, line in _code_lines()]
    assert lines.count(TMPFS_LINE) == 1
    assert lines.count(RM_LINE) == 2  # fetch (after the end marker) and clean


@pytest.mark.parametrize("bad", [
    'echo 1 > "$R/sys/kernel/debug/tracing/events/drm/enable"',
    'printf x >>/storage/log',
    'cat "$f" | tee /tmp/x',
    'cp "$f" /storage/',
    '    mount -o remount,rw /',
    'x=$(apk add mesa)',
    'opkg install foo',
    'apt-get install foo',
    'pacman -S foo',
    'pip install foo',
    'rm -rf /storage/x',
    'sudo cat /sys/kernel/debug/x',
    'sed -i s/a/b/ "$f"',
    'dmesg -c',
    '[ -d x ] && mkdir /storage/x',
    'exec 1>"$f"',
])
def test_the_scan_catches_a_planted_line(bad):
    assert violations(f"#!/bin/sh\n{bad}\n") != []


def test_the_sample_file_is_only_ever_on_a_tmpfs():
    text = SCRIPT.read_text()
    # `out` is only ever assigned from run_file, which only answers tmpfs folders
    assigns = re.findall(r"^\s*out=(.*)$", text, re.M)
    assert assigns and all(a.startswith("$(run_file ") for a in assigns), assigns
    body = text.split("run_file() {", 1)[1].split("\n}\n", 1)[0]
    assert '[ "$(mount_type "$_m")" = tmpfs ] || continue' in body
    assert "/dev/shm /run /tmp" in body


def test_kill_only_targets_the_pid_its_own_run_recorded():
    kills = [line.strip() for _, line in _code_lines() if re.search(r"\bkill\b", line)]
    assert len(kills) == 1 and '"$_pid"' in kills[0]


# --- inventory on each kernel ---------------------------------------------------------------

@pytest.mark.parametrize("shell", SHELLS, ids=SHELL_IDS)
def test_inventory_answers_on_both_kernels_without_errors(shell, tree):
    kind, root = tree
    r = run(shell, root, "inventory", "0")
    assert r.returncode == 0, r.stderr
    assert r.stderr == ""
    d = kv(r.stdout)
    assert d["schema"] == "1" and d["end"] == "1"
    assert d["kernel_release"] == ("3.4.39" if kind == "emuelec-3.4" else "4.4.189")


def test_inventory_of_the_emuelec_3_4_tree(ga36):
    d = kv(run(["bash"], ga36, "inventory", "0").stdout)
    assert d["os.NAME"] == "EmuELEC" and d["cpu_hardware"] == "sun8i"
    assert d["cpu_cpuinfo_max_khz"] == "1344000" and d["cpu_scaling_max_khz"] == "1200000"
    assert d["devfreq.sunxi-ddrfreq.max_freq"] == "552000"
    assert d["gpu_module"] == "mali" and d["gpu_module_loaded"] == "mali"
    assert d["gpu_param.mali_max_pp_cores_group_1"] == "2"
    assert d["gpu_debugfs.mali.version"] == "This is version r4p0-00rel1"
    assert d["clk.mali"] == "408000000" and "clk.uart0" not in d
    assert d["gpu_lib.1.soname"] == "libMali.so" and d["gpu_lib.1.dir"] == "usr/lib"
    assert d["gpu_lib.1.versions"].split() == ["r4p0-00rel1"]
    assert d["gpu_lib.1.symbols"].split() == ["Mali-400", "fbdev_window"]
    assert d["egl_lib.1.link"] == "libMali.so"
    assert d["libc.1.symvers"].split() == ["GLIBC_2.34", "GLIBC_2.35", "GLIBC_2.4"]
    assert d["tracefs"] == "readable" and "trace_drm_events" not in d
    assert "fps:55.7" in d["disp_sys.3"]
    assert d["fb.fb0.id"] == "sunxi_fb" and d["dev_fb0"] == "1"
    assert d["ra.1.network_cmd_enable"] == "false"
    assert d["ra.1.video_context_driver"] == "mali-fbdev"
    assert "audio_driver" not in " ".join(d)  # only the listed RetroArch keys
    assert d["net.wlan0.wireless"] == "1" and "net.lo.operstate" not in d
    assert d["tmpfs"] == "dev/shm run"
    assert set(d["processes"].split()) == {"retroarch", "emulationstatio", "connmand", "sshd"}
    assert d["irq0.92"] == "48700 GIC sunxi_lcd"
    assert d["irq0.131"] == "8800 GIC Mali_PP0"
    assert "irq0.29" not in d  # the timer is not a display or GPU interrupt


def test_inventory_of_the_arkos_4_4_tree(r36s):
    d = kv(run(["bash"], r36s, "inventory", "0").stdout)
    assert d["os.plymouth_title"] == "ArkOS 2.0 (05202026)" and d["os.arkos_home"] == "1"
    assert d["cpu_available_khz"].split()[-1] == "1296000"
    assert d["devfreq.ff400000.gpu.max_freq"] == "520000000"
    assert d["devfreq.ff400000.gpu.load"] == "37@400000000Hz"
    assert d["devfreq.dmc.available_frequencies"].split()[-1] == "786000000"
    assert "gpu_module" not in d  # kbase built in, no /sys/module entry in this tree
    assert d["gpu_dev.ff400000.gpu.gpuinfo"] == "Mali-G31 1 cores r0p0 0x7093"
    assert d["gpu_dmesg.2"] == "mali ff400000.gpu: Kernel DDK version r13p0-01rel0"
    assert "gpu_dmesg.4" not in d  # the VOP line is not a GPU line
    assert d["clk.clk_gpu"] == "520000000" and d["clk.armclk"] == "1296000000"
    assert "clk.uart2" not in d and "clk.xin24m" not in d
    assert d["dri.0.summary.4"].split() == ["H:", "640", "760", "770", "890"]
    assert d["trace_drm_events"].split() == [
        "drm_vblank_event", "drm_vblank_event_delivered", "drm_vblank_event_queued"]
    assert d["trace_enabled.drm_vblank_event"] == "0"
    assert d["drm.card0-DSI-1.status"] == "connected" and d["drm.card0.driver"] == "rockchip-drm"
    assert d["gpu_lib.1.soname"] == "libmali-bifrost-g31-rxp0-gbm.so"
    assert d["gpu_lib.1.versions"].strip() == "r13p0-01rel0"
    links = {d[k.replace(".link", ".soname")]: v for k, v in d.items()
             if k.startswith("gpu_lib.") and k.endswith(".link")}
    assert links["libmali.so.1"] == "libmali-bifrost-g31-rxp0-gbm.so"
    assert {d[k] for k in d if k.startswith("libc.") and k.endswith(".soname")} == {
        "libc-2.30.so", "libc.so.6"}
    assert d["ra.2.flavor"] == "retroarch32" and d["ra.2.network_cmd_enable"] == "true"
    assert d["programs"] == "retroarch retroarch32 PPSSPPSDL"
    assert d["usb_udc"] == "ff300000.usb"
    assert d["tmpfs"] == "dev/shm run" and d["root_fs"] == "ext4"
    assert d["irq0.33"] == "5600 GICv2 45 Level ff460000.vop"
    assert d["irq0.35"] == "2500 GICv2 126 Level GPU"  # summed over the CPUs
    assert "irq0.40" not in d and "irq0.3" not in d


def test_inventory_window_reads_the_interrupts_twice(r36s):
    d = kv(run(["bash"], r36s, "inventory", "1").stdout)
    assert d["irq_window"] == "1"
    assert d["irq0.uptime"] == d["irq1.uptime"] == "95.10"
    assert d["irq1.33"] == d["irq0.33"]


def test_inventory_refuses_a_bad_window(r36s):
    r = run(["bash"], r36s, "inventory", "2s")
    assert r.returncode == 2 and r.stdout == "" and "whole seconds" in r.stderr


def test_a_normal_user_sees_debugfs_as_unreadable(r36s):
    if os.geteuid() == 0:
        pytest.skip("root reads a folder without permissions")
    dbg = r36s / "sys/kernel/debug"
    dbg.chmod(0o000)
    try:
        d = kv(run(["bash"], r36s, "inventory", "0").stdout)
    finally:
        dbg.chmod(0o755)
    assert d["debugfs"] == "unreadable" and d["tracefs"] == "unreadable"
    assert not any(k.startswith(("clk.", "dri.", "gpu_debugfs.", "trace_")) for k in d)
    assert d["devfreq.ff400000.gpu.load"] == "37@400000000Hz"  # sysfs still answers


def test_an_unreadable_devfreq_load_is_reported_as_such(r36s):
    if os.geteuid() == 0:
        pytest.skip("root reads a file without permissions")
    (r36s / "sys/class/devfreq/ff400000.gpu/load").chmod(0o000)
    d = kv(run(["bash"], r36s, "inventory", "0").stdout)
    assert d["devfreq.ff400000.gpu.load"] == "unreadable"


def test_a_tree_without_debugfs_or_tracefs(ga36):
    shutil.rmtree(ga36 / "sys/kernel/debug")
    mounts = ga36 / "proc/mounts"
    mounts.write_text("".join(l for l in mounts.read_text().splitlines(True)
                              if "debugfs" not in l))
    d = kv(run(["bash"], ga36, "inventory", "0").stdout)
    assert d["debugfs"] == "absent" and d["tracefs"] == "absent"


@pytest.mark.parametrize("shell", SHELLS, ids=SHELL_IDS)
def test_inventory_and_sample_write_nothing_in_the_tree(shell, tree):
    _, root = tree
    before = snapshot(root)
    assert run(shell, root, "inventory", "0").returncode == 0
    assert run(shell, root, "sample", "1", "0").returncode == 0
    assert snapshot(root) == before


# --- samples ---------------------------------------------------------------------------------

def test_sample_blocks(r36s):
    r = run(["bash"], r36s, "sample", "2", "0")
    lines = r.stdout.splitlines()
    assert lines[0] == "begin 1 2" and lines[-1] == "end 1"
    assert sum(1 for line in lines if line.startswith("s ")) == 3
    assert "devload ff400000.gpu 37@400000000Hz" in lines
    assert "irq 36 2300 GICv2 125 Level JOB" in lines
    assert "bat -350000 3900000 - Discharging 80" in lines
    assert "stat cpu0 1000 0 250 5000 10 0 5 0 0 0" in lines
    assert not any(line.startswith("stat intr") for line in lines)  # stops after the CPUs


def test_sample_on_the_ga36_reads_the_display_driver_and_utgard_counters(ga36):
    lines = run(["bash"], ga36, "sample", "0", "0").stdout.splitlines()
    assert "gpuutil utilization_gp_pp 33" in lines
    assert any(line.startswith("disp ") and "fps:55.7" in line for line in lines)
    assert "devfreq sunxi-ddrfreq 552000" in lines


def test_sample_refuses_bad_numbers(r36s):
    assert run(["bash"], r36s, "sample", "x").returncode == 2
    assert run(["bash"], r36s, "sample", "1", "-1").returncode == 2


def test_unknown_mode(r36s):
    r = run(["bash"], r36s, "format")
    assert r.returncode == 2 and "unknown mode" in r.stderr


# --- detached run on a tmpfs -----------------------------------------------------------------

def _wait_for(path: Path, text: str, timeout: float = 10) -> None:
    end = time.monotonic() + timeout
    while time.monotonic() < end:
        if path.exists() and text in path.read_text():
            return
        time.sleep(0.05)
    raise AssertionError(f"{path} never got {text!r}")


def _with_shm(root: Path) -> Path:
    (root / "dev/shm").mkdir(parents=True, exist_ok=True)
    return root


def test_start_writes_only_its_tmpfs_file_and_fetch_removes_it(r36s):
    _with_shm(r36s)
    before = snapshot(r36s)
    r = run(["bash"], r36s, "start", "0", "run1")
    assert r.returncode == 0 and r.stdout == "started run1\n", r.stderr
    out = r36s / "dev/shm/lume-bench-run1.txt"  # /dev/shm is the first tmpfs
    _wait_for(out, "end 1\n")
    after = snapshot(r36s)
    assert set(after) - set(before) == {"dev/shm/lume-bench-run1.txt"}
    assert {k: v for k, v in after.items() if k in before and k != "dev/shm"} == {
        k: v for k, v in before.items() if k != "dev/shm"}
    assert run(["bash"], r36s, "start", "0", "run1").returncode == 2  # never overwrites
    f = run(["bash"], r36s, "fetch", "run1")
    assert f.returncode == 0
    assert f.stdout.splitlines()[0].startswith("pid ")
    assert "begin 1 0" in f.stdout and f.stdout.endswith("end 1\n")
    assert not out.exists()
    assert set(snapshot(r36s)) == set(before)


def test_the_run_goes_to_run_when_dev_shm_is_missing(ga36):
    (ga36 / "run").mkdir()
    assert run(["bash"], ga36, "start", "0", "r").returncode == 0
    _wait_for(ga36 / "run/lume-bench-r.txt", "end 1\n")
    assert run(["bash"], ga36, "clean", "r").stdout == "cleaned r\n"
    assert list((ga36 / "run").iterdir()) == []


def test_fetch_keeps_a_running_file_and_clean_stops_it(r36s):
    _with_shm(r36s)
    assert run(["bash"], r36s, "start", "30", "long").returncode == 0
    out = r36s / "dev/shm/lume-bench-long.txt"
    _wait_for(out, "\ns ")
    pid = int(out.read_text().splitlines()[0].split()[1])
    f = run(["bash"], r36s, "fetch", "long")
    assert f.stdout.endswith("state running\n") and out.exists()
    c = run(["bash"], r36s, "clean", "long")
    assert c.returncode == 0 and c.stdout == "cleaned long\n"
    assert not out.exists()
    end = time.monotonic() + 5
    while Path(f"/proc/{pid}").exists() and time.monotonic() < end:
        time.sleep(0.05)
    assert not Path(f"/proc/{pid}").exists() or "zombie" in Path(
        f"/proc/{pid}/status").read_text().lower()


def test_start_refuses_without_a_tmpfs(r36s):
    mounts = r36s / "proc/mounts"
    mounts.write_text("".join(l for l in mounts.read_text().splitlines(True)
                              if " tmpfs " not in l))
    before = snapshot(r36s)
    r = run(["bash"], r36s, "start", "5", "x")
    assert r.returncode == 2 and "no writable tmpfs" in r.stderr
    assert snapshot(r36s) == before


def test_a_folder_on_the_card_is_never_used_even_if_named_tmp(r36s):
    # ArkOS: /tmp is on the card (ext4), only /dev/shm and /run are tmpfs; with those two
    # gone from the mounts, /tmp must not be chosen even though the folder exists
    (r36s / "tmp").mkdir()
    mounts = r36s / "proc/mounts"
    mounts.write_text("".join(l for l in mounts.read_text().splitlines(True)
                              if " tmpfs " not in l) + "/dev/root /tmp ext4 rw 0 0\n")
    assert run(["bash"], r36s, "start", "5", "x").returncode == 2
    assert list((r36s / "tmp").iterdir()) == []


@pytest.mark.parametrize("tag", ["", "../x", "a b", "a/b", "x;y"])
def test_tags_cannot_escape_the_file_name(r36s, tag):
    for mode in ("start", "fetch", "clean"):
        args = [mode, "1", tag] if mode == "start" else [mode, tag]
        assert run(["bash"], r36s, *args).returncode == 2
