"""Tests for the lume-power service (openspec game-governor, node 2.2).

The service is POSIX shell: each test runs it with `sh` against a fake sysfs tree, talks to it
through its FIFO (power/cmd) and reads the sysfs writes (PW_TRACE), the events and its state
(power/state, the channel contract since lume-integration 3.2).
"""

import fcntl
import os
import re
import shutil
import signal
import socket
import subprocess
import time
from pathlib import Path

import pytest

from lume_tool.paths import REPO_ROOT

POWER = REPO_ROOT / "aports/lume-power/files"
SERVICE = POWER / "usr/bin/lume-power"
INIT = POWER / "etc/init.d/lume-power"
CORE_LIB = REPO_ROOT / "aports/lume-core/files/usr/libexec/lume"
GA36_CONF = POWER / "usr/share/lume/power/ga36.conf"
R36S_CONF = POWER / "usr/share/lume/power/r36s.conf"
# The battery tests run on the R36S profiles with a fixed battery line of their own: the
# R36S's numbers follow the measurements (battery-tracking 2.3), the logic tested does not
BATTERY_LINE = "battery warn=10 critical=5 critical_mv=3450 ir_mohm=110"
BATTERY_CONF = re.sub(r"(?m)^battery .*$", BATTERY_LINE, R36S_CONF.read_text())
CONFIGURE_SH = REPO_ROOT / "rootfs/configure.sh"
SYSTEMS_JSON = REPO_ROOT / "aports/lume-games/files/usr/share/lume/systems.json"

# the OPP table of the mainline sun8i-a33.dtsi, in kHz
A33_FREQS = "120000 240000 312000 408000 480000 504000 600000 648000 720000 816000 912000 1008000"


def make_sysfs(root: Path, cores=4, gov="schedutil") -> Path:
    cpu = root / "devices/system/cpu"
    cf = cpu / "cpu0/cpufreq"
    cf.mkdir(parents=True)
    files = {
        "scaling_available_frequencies": A33_FREQS,
        "scaling_available_governors": "conservative ondemand userspace powersave performance schedutil",
        "scaling_governor": gov,
        "cpuinfo_min_freq": "120000",
        "cpuinfo_max_freq": "1008000",
        "scaling_min_freq": "120000",
        "scaling_max_freq": "1008000",
    }
    for k, v in files.items():
        (cf / k).write_text(v + "\n")
    (cpu / "cpu0/online").write_text("1\n")  # some kernels have it: it must never be written
    for n in range(1, cores):
        (cpu / f"cpu{n}").mkdir()
        (cpu / f"cpu{n}/online").write_text("1\n")
    (cpu / "cpufreq/ondemand").mkdir(parents=True)
    gpu = root / "class/devfreq/1c40000.gpu"
    gpu.mkdir(parents=True)
    (gpu / "available_frequencies").write_text("144000000 240000000 384000000\n")
    (gpu / "max_freq").write_text("384000000\n")
    (gpu / "min_freq").write_text("144000000\n")
    bat = root / "class/power_supply/axp20x-battery"
    bat.mkdir(parents=True)
    (bat / "type").write_text("Battery\n")
    (bat / "capacity").write_text("80\n")
    (bat / "status").write_text("Discharging\n")
    usb = root / "class/power_supply/axp20x-usb"
    usb.mkdir(parents=True)
    (usb / "type").write_text("USB\n")
    return root


# the factory overclock points in the device trees (overclock-and-factory-settings 2.2, 2.3):
# the GA36 CPU table up to 1344 MHz (1104 and 1200 are the project's), the R36S GPU table up to
# 520 MHz; the kernel default ceiling is then the overclock point itself
GA36_OC_FREQS = A33_FREQS + " 1104000 1200000 1344000"
R36S_GPU_OC = "200000000 300000000 400000000 480000000 520000000"
R36S_GPU = "class/devfreq/ff400000.gpu"


def oc_tables(s: "Service", board="ga36"):
    if board == "ga36":
        cf = s.sys / "devices/system/cpu/cpu0/cpufreq"
        (cf / "scaling_available_frequencies").write_text(GA36_OC_FREQS + "\n")
        (cf / "cpuinfo_max_freq").write_text("1344000\n")
        (cf / "scaling_max_freq").write_text("1344000\n")
        # the GA36 profiles set schedutil's rate limit
        (s.sys / "devices/system/cpu/cpufreq/schedutil").mkdir(parents=True, exist_ok=True)
    else:
        shutil.rmtree(s.sys / "class/devfreq/1c40000.gpu")
        gpu = s.sys / R36S_GPU
        gpu.mkdir(parents=True)
        (gpu / "available_frequencies").write_text(R36S_GPU_OC + "\n")
        (gpu / "max_freq").write_text("520000000\n")
        (gpu / "min_freq").write_text("200000000\n")


class Service:
    def __init__(self, tmp: Path, conf: str | None = None, card: str | None = None, board="ga36",
                 tick=60, boot_n=True, cores=4, gov="schedutil", ra_port=1, lang=None):
        self.tmp = tmp
        self.sys = make_sysfs(tmp / "sys", cores=cores, gov=gov)
        self.run = tmp / "run"
        self.run.mkdir()
        self.logs = tmp / "logs"
        self.logs.mkdir()
        if boot_n:
            (self.logs / "boot-n").write_text("7\n")
        lib = tmp / "lib"
        lib.mkdir()
        for f in ("lib.sh", "logs.sh"):
            shutil.copy(CORE_LIB / f, lib / f)
        shutil.copy(POWER / "usr/libexec/lume/power-profiles.sh", lib)
        share = tmp / "share"
        share.mkdir()
        if conf is not None:
            (share / f"{board}.conf").write_text(conf)
        self.card = tmp / "power.conf"
        if card is not None:
            self.card.write_text(card)
        (tmp / "board").write_text(board + "\n")
        self.trace = tmp / "trace"
        self.poweroff = tmp / "poweroff"
        fake_poweroff = tmp / "fake-poweroff"
        fake_poweroff.write_text(f"#!/bin/sh\necho off >> '{self.poweroff}'\n")
        fake_poweroff.chmod(0o755)
        # no real sync: it waits for the whole disk of the PC, over 10 s while an image is built
        fake_bin = tmp / "bin"
        fake_bin.mkdir()
        (fake_bin / "sync").write_text("#!/bin/sh\nexit 0\n")
        (fake_bin / "sync").chmod(0o755)
        # the language of the messages: the launcher's (ui_lang, launcher-adjustments 9.1)
        settings = tmp / "settings.toml"
        if lang is not None:
            settings.write_text(f'language = "{lang}"\n')
        # ROMS: the card's logs folder, read-write in a fake mount table (the low battery mark)
        self.card_dir = tmp / "storage"
        self.card_logs = self.card_dir / "logs"
        self.card_logs.mkdir(parents=True)
        self.mounts = tmp / "mounts"
        self.set_card_mode("rw")
        self.env = {
            **os.environ,
            "PATH": f"{fake_bin}:{os.environ['PATH']}",
            "PP_SYS": str(self.sys),
            "PW_RUN": str(self.run),
            "PW_SHARE": str(share),
            "PW_CARD": str(self.card),
            "PW_TICK": str(tick),
            "PW_LIBDIR": str(lib),
            "PW_RA_PORT": str(ra_port),
            # lume-run's status: no file, no game of lume-run (the RetroArch message goes)
            "PW_RUN_STATUS": str(tmp / "lume-run-status"),
            "PW_FIRST_FRAME": str(tmp / "first-frame"),
            "PW_POWEROFF": str(fake_poweroff),
            # the image ships the power off switched off (P-127); the tests cover it on
            "PW_BAT_SHUTDOWN": "1",
            "PW_GROUP": str(os.getgid()),
            "PW_TRACE": str(self.trace),
            "BOARD_FILE": str(tmp / "board"),
            "LOGS_RAM": str(self.logs),
            "LOGS_DIR": str(self.card_logs),
            "LOGS_MOUNT": str(self.card_dir),
            "PW_CHG_STATE": str(self.card_dir / "system/lume/charge.state"),
            "MOUNTS_FILE": str(self.mounts),
            "SOC0_DIR": str(tmp / "no-soc0"),
            "DT_ROOT": str(tmp / "no-device-tree"),
            "LUME_SETTINGS": str(settings),
            "RA_FACTORY_CFG": str(tmp / "none.cfg"),
        }
        self.proc = None
        self.groups = []

    # --- process ---
    def start(self):
        # its own session: the service forks subshells (the controller's supervisor, the
        # message readers) that outlive the shell a test terminates or kills; the whole group
        # is taken down at the end of the test, never just the shell
        self.proc = subprocess.Popen(["sh", str(SERVICE), "run"], env=self.env,
                                     stdout=subprocess.PIPE, stderr=subprocess.PIPE, text=True,
                                     start_new_session=True)
        self.groups.append(self.proc.pid)
        self.wait(lambda: (self.run / "power/state").exists(), "power/state")
        return self

    def stop(self):
        if self.proc and self.proc.poll() is None:
            self.proc.terminate()
            self.proc.wait(5)
        self.reap_groups()

    def reap_groups(self):
        """Nothing of any service this object started stays alive: TERM to each process group,
        KILL to what is left after two seconds."""
        for sig, wait in ((signal.SIGTERM, 2.0), (signal.SIGKILL, 5.0)):
            end = time.monotonic() + wait
            for pgid in self.groups:
                try:
                    os.killpg(pgid, sig)
                except ProcessLookupError:
                    continue
            while time.monotonic() < end and any(self._group_alive(g) for g in self.groups):
                time.sleep(0.05)
        self.groups = [g for g in self.groups if self._group_alive(g)]

    @staticmethod
    def _group_alive(pgid):
        try:
            os.killpg(pgid, 0)
        except ProcessLookupError:
            return False
        return True

    def cli(self, *args):
        return subprocess.run(["sh", str(SERVICE), *args], env=self.env, capture_output=True,
                              text=True, timeout=10)

    def send(self, line: str):
        fd = os.open(self.run / "power/cmd", os.O_WRONLY | os.O_NONBLOCK)
        try:
            os.write(fd, (line + "\n").encode())
        finally:
            os.close(fd)

    def wait(self, cond, what, timeout=10.0):
        end = time.monotonic() + timeout
        while time.monotonic() < end:
            if cond():
                return
            if self.proc and self.proc.poll() is not None:
                raise AssertionError(f"service exited: {self.proc.stderr.read()}")
            time.sleep(0.05)
        raise AssertionError(f"timeout waiting for {what}")

    # --- observations ---
    def events(self):
        p = self.logs / "events.pending"
        return [line.split(" ", 2)[2] for line in p.read_text().splitlines()] if p.exists() else []

    def wait_event(self, text, count=1):
        self.wait(lambda: sum(text in e for e in self.events()) >= count, text)

    def writes(self):
        return self.trace.read_text().splitlines() if self.trace.exists() else []

    def clear_writes(self):
        self.trace.write_text("")

    def state(self):
        return (self.run / "power/state").read_text().splitlines()

    def sysfs(self, rel):
        return (self.sys / rel).read_text().strip()

    def set_battery(self, capacity, status="Discharging", mv=None, vfile="voltage_now",
                    ua=None, ifile="current_now"):
        bat = self.sys / "class/power_supply/axp20x-battery"
        (bat / "capacity").write_text(f"{capacity}\n")
        (bat / "status").write_text(f"{status}\n")
        if mv is not None:
            (bat / vfile).write_text(f"{mv * 1000}\n")
        if ua is not None:
            (bat / ifile).write_text(f"{ua}\n")

    def set_card_mode(self, mode):
        self.mounts.write_text(f"/dev/mmcblk0p3 {self.card_dir} exfat {mode},relatime 0 0\n")


@pytest.fixture
def services():
    started = []

    def make(tmp, **kw):
        s = Service(tmp, **kw)
        started.append(s)
        return s

    yield make
    for s in started:
        s.stop()


CF = "devices/system/cpu/cpu0/cpufreq"

PROFILES = """\
limit game_min=600000
profile boot  governor=performance
profile menu  governor=ondemand min=120000 max=816000 cores=2 up_threshold=30 gpu_max=144000000
profile idle  governor=schedutil min=120000 max=480000 cores=1
profile game
profile gba   min=1008000
class gba gba
battery warn=5 critical=3
"""


def test_boot_profile_ends_by_itself_when_no_launcher_speaks(tmp_path, services):
    """fast-boot: a launcher that never draws does not leave the clock pinned; a later menu
    still gets its profile."""
    s = services(tmp_path, conf=PROFILES)
    s.env["PW_BOOT_MAX"] = "1"
    s.start()
    s.wait_event("profile: boot -> boot")
    s.wait_event("profile: boot -> default")
    assert "scenario boot" in s.state()
    s.wait(lambda: "current -" in s.state(), "current -")
    assert s.sysfs(f"{CF}/scaling_governor") == "schedutil"
    s.send("menu")
    s.wait_event("profile: menu -> menu")


def test_boot_profile_at_start_and_d4_write_order(tmp_path, services):
    s = services(tmp_path, conf=PROFILES).start()
    assert s.writes() == [f"{CF}/scaling_governor performance"]
    s.wait_event("profile: boot -> boot")
    assert "scenario boot" in s.state() and "current boot" in s.state()

    s.clear_writes()
    s.send("menu")
    s.wait_event("profile: menu -> menu")
    # lowering: min first, then max; governor; parameter; extra cores; GPU last
    assert s.writes() == [
        f"{CF}/scaling_max_freq 816000",
        f"{CF}/scaling_governor ondemand",
        "devices/system/cpu/cpufreq/ondemand/up_threshold 30",
        "devices/system/cpu/cpu2/online 0",
        "devices/system/cpu/cpu3/online 0",
        "class/devfreq/1c40000.gpu/max_freq 144000000",
    ]

    s.clear_writes()
    s.send("idle")
    s.wait_event("profile: idle -> idle")
    assert s.writes() == [
        f"{CF}/scaling_max_freq 480000",
        f"{CF}/scaling_governor schedutil",
        "devices/system/cpu/cpu1/online 0",
        "class/devfreq/1c40000.gpu/max_freq 384000000",  # back to the kernel default
    ]

    # raising above the current max: max first, then min; missing cores come first
    s.clear_writes()
    s.send("game gba gpsp")
    s.wait_event("profile: game -> gba")
    assert s.writes() == [
        "devices/system/cpu/cpu1/online 1",
        "devices/system/cpu/cpu2/online 1",
        "devices/system/cpu/cpu3/online 1",
        f"{CF}/scaling_max_freq 1008000",
        f"{CF}/scaling_min_freq 1008000",
    ]
    assert "scenario game" in s.state() and "current gba" in s.state()

    s.clear_writes()
    s.send("end")
    s.wait_event("profile: menu -> menu", count=2)
    assert s.writes()[0] == f"{CF}/scaling_min_freq 120000"  # lowering: min first


def test_cpu0_is_never_taken_offline(tmp_path, services):
    conf = "profile menu cores=1\nprofile idle cores=1 governor=powersave\n"
    s = services(tmp_path, conf=conf).start()
    s.send("menu")
    s.wait_event("profile: menu -> menu")
    s.send("idle")
    s.wait_event("profile: idle -> idle")
    assert s.sysfs("devices/system/cpu/cpu1/online") == "0"
    assert s.sysfs("devices/system/cpu/cpu3/online") == "0"
    assert not any("cpu0/online" in w for w in s.writes())
    assert s.sysfs("devices/system/cpu/cpu0/online") == "1"


def test_ga36_conf_boot_at_the_top_game_floor_and_slow_launcher_rate(tmp_path, services):
    s = services(tmp_path, conf=GA36_CONF.read_text())
    oc_tables(s)                             # the GA36 DTS with the factory 1344 MHz
    (s.sys / "devices/system/cpu/cpufreq/schedutil").mkdir(parents=True, exist_ok=True)
    fake_controller(s)                       # the GA36 game profiles run controller=auto
    s.start()
    s.wait_event("profile: boot -> boot")
    # the boot at the top clock, under the mainline ceiling (overclock-and-factory-settings 2.4)
    assert s.writes() == [f"{CF}/scaling_max_freq 1200000", f"{CF}/scaling_governor performance"]
    assert "current boot" in s.state()
    s.clear_writes()
    s.send("game nes fceumm")
    s.wait_event("profile: game -> game")
    assert s.writes() == [f"{CF}/scaling_min_freq 600000",
                          f"{CF}/scaling_governor schedutil",
                          "devices/system/cpu/cpufreq/schedutil/rate_limit_us 2000"]
    assert s.sysfs(f"{CF}/scaling_governor") == "schedutil"
    assert not any("FAIL" in e for e in s.events())
    s.send("end")
    s.wait_event("profile: menu -> menu")
    assert s.sysfs(f"{CF}/scaling_min_freq") == "120000"
    assert s.sysfs("devices/system/cpu/cpufreq/schedutil/rate_limit_us") == "100000"
    s.send("idle")
    s.wait_event("profile: idle -> idle")
    assert s.sysfs("devices/system/cpu/cpufreq/schedutil/rate_limit_us") == "200000"


def test_a_profile_without_rate_limit_puts_the_kernel_one_back(tmp_path, services):
    s = services(tmp_path, conf=GA36_CONF.read_text(), card="enabled 0\n")
    su = s.sys / "devices/system/cpu/cpufreq/schedutil"
    su.mkdir(parents=True, exist_ok=True)
    (su / "rate_limit_us").write_text("366\n")
    s.start()
    s.wait_event("disabled: enabled 0")
    # profiles off from the start: the menu stays on the kernel rate
    s.send("menu")
    s.wait_event("profile: menu -> default")
    assert s.sysfs("devices/system/cpu/cpufreq/schedutil/rate_limit_us") == "366"
    # profiles on: the menu slows it down; switched off again, the kernel rate comes back
    s.card.write_text("")
    s.send("reload")
    s.wait_event("profile: menu -> menu")
    assert s.sysfs("devices/system/cpu/cpufreq/schedutil/rate_limit_us") == "100000"
    s.card.write_text("enabled 0\n")
    s.send("reload")
    s.wait_event("profile: menu -> default", count=2)
    assert s.sysfs("devices/system/cpu/cpufreq/schedutil/rate_limit_us") == "366"


def test_refused_game_profile_keeps_the_floor(tmp_path, services):
    conf = "limit game_min=600000\nprofile psxp governor=ondemand min=240000\nclass psx psxp\n"
    s = services(tmp_path, conf=conf).start()
    s.wait_event("rejected profile psxp: min 240000 below game floor 600000")
    s.send("game psx pcsx_rearmed")
    s.wait_event("profile: game -> default")
    assert s.sysfs(f"{CF}/scaling_min_freq") == "600000"
    assert s.sysfs(f"{CF}/scaling_governor") == "schedutil"  # kernel governor
    assert any(x.startswith("refused image profile psxp") for x in s.state())


def test_enabled_0_keeps_only_the_game_floor(tmp_path, services):
    s = services(tmp_path, conf=PROFILES, card="enabled 0\n").start()
    s.wait_event("disabled: enabled 0")
    s.wait_event("profile: boot -> default")
    assert s.writes() == []
    s.send("menu")
    s.wait_event("profile: menu -> default")
    s.send("game gba gpsp")
    s.wait_event("profile: game -> default")
    assert s.sysfs(f"{CF}/scaling_min_freq") == "600000"  # floor, not the gba 1008000
    assert s.sysfs(f"{CF}/scaling_governor") == "schedutil"
    assert "enabled card 0" in s.state()


def test_reload_changes_the_profile_of_the_next_game_only(tmp_path, services):
    s = services(tmp_path, conf=PROFILES).start()
    s.send("game nes fceumm")
    s.wait_event("profile: game -> game")
    s.card.write_text("profile light min=816000\nclass nes light\n")
    s.send("reload")
    s.wait(lambda: "class card nes light" in s.state(), "reloaded state")
    # mid-game nothing changes
    assert "current game" in s.state()
    assert s.sysfs(f"{CF}/scaling_min_freq") == "600000"
    assert "profile card light min=816000" in s.state()
    s.send("end")
    s.send("game nes fceumm")
    s.wait_event("profile: game -> light")
    assert s.sysfs(f"{CF}/scaling_min_freq") == "816000"


def test_reload_outside_a_game_applies_now(tmp_path, services):
    s = services(tmp_path, conf=PROFILES).start()
    s.send("menu")
    s.wait_event("profile: menu -> menu")
    s.card.write_text("profile menu max=648000\n")
    s.send("reload")
    s.wait(lambda: s.sysfs(f"{CF}/scaling_max_freq") == "648000", "menu reapplied")
    assert "profile card menu max=648000" in s.state()


# The state of the channel contract (docs/SERVICOS.md 19.2, lume-core contract.rs): the first
# line `version <n>`, then `key value` lines, a key of [a-z0-9_.-], one space, no space at either
# end of the value, no control character, every line ended (lume-integration 3.2)
CONTRACT_LINE = re.compile(r"[a-z0-9_.-]{1,64}(?: [^\x00-\x1f\x7f ](?:[^\x00-\x1f\x7f]*[^\x00-\x1f\x7f ])?)?")


def assert_contract_state(text: str, version: int = 1):
    assert text.endswith("\n"), "a state ends with its end of line"
    lines = text[:-1].split("\n")
    assert lines[0] == f"version {version}"
    for line in lines[1:]:
        assert CONTRACT_LINE.fullmatch(line), f"out of the contract: {line!r}"
        assert not line.startswith("version"), line


def test_power_state_content(tmp_path, services):
    s = services(tmp_path, conf=PROFILES, card="idle after=300\n").start()
    st = s.state()
    # the contract's lines first: the version and the service's pid
    assert st[0] == "version 1"
    assert st[1] == f"pid {s.proc.pid}"
    assert st[2] == "console ga36"
    assert "enabled default 1" in st
    assert f"cpu_freqs {A33_FREQS}" in st
    assert "cpu_cores 4" in st
    assert "gpu_freqs 144000000 240000000 384000000" in st
    assert "game_min 600000" in st
    assert "profile image gba min=1008000" in st
    assert "profile image game min=600000" in st
    assert "class image gba gba" in st
    assert "battery image warn=5 critical=3" in st
    assert "idle card after=300" in st
    assert st[-2:] == ["scenario boot", "current boot"]
    assert_contract_state((s.run / "power/state").read_text())
    folder = s.run / "power"
    assert folder.is_dir() and folder.stat().st_mode & 0o777 == 0o750
    mode = (folder / "state").stat().st_mode & 0o777
    assert mode == 0o640
    # the temporary of the rename is hidden in the folder and gone
    assert sorted(p.name for p in folder.iterdir()) == ["cmd", "state"]
    fifo = folder / "cmd"
    assert fifo.is_fifo() and fifo.stat().st_mode & 0o777 == 0o620
    # the path of before the contract is a link to the state, for an older reader
    old = s.run / "power.state"
    assert old.is_symlink() and os.readlink(old) == "power/state"
    assert old.read_text() == (folder / "state").read_text()
    # the command line prints the state
    assert s.cli("status").stdout.splitlines() == s.state()


def test_power_state_follows_the_contract_in_every_scenario(tmp_path, services):
    # a card file saved on a PC with CR LF ends, a key with spaces around and an empty table: the
    # service reads its records as before, the published state stays in the contract's format
    card = "idle  after=300  \r\nprofile heavy governor=performance\r\ncore snes9x heavy\r\n"
    s = services(tmp_path, conf=PROFILES, card=card).start()
    for line in ("game snes snes9x", "match on", "end", "idle", "menu"):
        s.send(line)
        time.sleep(0.2)
        assert_contract_state((s.run / "power/state").read_text())
    s.wait(lambda: "scenario menu" in s.state(), "menu")
    st = s.state()
    assert not any("\r" in line for line in st)
    assert any(line.startswith(("idle card", "refused card idle")) for line in st), st
    r = s.cli("set", "idle")
    assert r.returncode == 0, r.stderr
    s.wait(lambda: "manual idle" in s.state(), "manual line")
    assert_contract_state((s.run / "power/state").read_text())


def test_the_layout_of_an_older_service_is_replaced(tmp_path, services):
    # before lume-integration 3.2 the FIFO was run/power itself and the state run/power.state;
    # a service of this build takes their place (a respawn after an upgrade without a reboot)
    s = services(tmp_path, conf=PROFILES)
    os.mkfifo(s.run / "power")
    (s.run / "power.state").write_text("console ga36\nscenario menu\n")
    s.start()
    assert (s.run / "power").is_dir() and (s.run / "power/cmd").is_fifo()
    assert os.readlink(s.run / "power.state") == "power/state"
    assert s.state()[0] == "version 1"
    s.send("menu")
    s.wait_event("profile: menu -> menu")
    # a respawn finds the folder and the link in place (the state of the first one stays until
    # the new one writes its own, with its pid)
    s.stop()
    s.start()
    s.wait(lambda: f"pid {s.proc.pid}" in s.state(), "the new service's state")
    s.send("idle")
    s.wait_event("profile: idle -> idle")
    assert os.readlink(s.run / "power.state") == "power/state"


def test_battery_default_line_without_battery_entry(tmp_path, services):
    conf = BATTERY_CONF.replace(BATTERY_LINE, "")
    assert not any(line.split("#")[0].split()[:1] == ["battery"] for line in conf.splitlines())
    s = services(tmp_path, conf=conf, board="r36s").start()
    assert "battery default warn=10 critical=5 critical_mv=3450 ir_mohm=110" in s.state()
    assert not any(x.startswith("game_min") for x in s.state())


def test_manual_mode_applies_now_and_auto_goes_back(tmp_path, services):
    s = services(tmp_path, conf=PROFILES).start()
    s.send("game nes fceumm")
    s.wait_event("profile: game -> game")
    r = s.cli("set", "idle")
    assert r.returncode == 0, r.stderr
    s.wait_event("manual: idle")
    s.wait_event("profile: game -> idle (manual)")
    assert s.sysfs(f"{CF}/scaling_max_freq") == "480000"
    assert "manual idle" in s.state()
    # scenario changes keep the manual profile
    s.send("end")
    s.wait_event("profile: menu -> idle (manual)")
    r = s.cli("set", "nosuch")
    assert r.returncode == 1 and "unknown profile" in r.stderr
    r = s.cli("auto")
    assert r.returncode == 0, r.stderr
    s.wait(lambda: "power OK auto" in s.events(), "auto event")
    s.wait_event("profile: menu -> menu")
    assert s.sysfs(f"{CF}/scaling_max_freq") == "816000"
    assert not any(x.startswith("manual") for x in s.state())


def test_cli_without_service_fails_cleanly(tmp_path):
    s = Service(tmp_path, conf=PROFILES)
    r = s.cli("reload")
    assert r.returncode == 1 and "not running" in r.stderr
    assert not (s.run / "power").exists()


def test_events_before_logd_wait_for_the_boot_number(tmp_path, services):
    s = services(tmp_path, conf=PROFILES + "turbo on\n", boot_n=False).start()
    assert s.events() == []
    early = (s.run / "power.early").read_text()
    assert "FAIL image: rejected turbo" in early and "OK profile: boot -> boot" in early
    # kept as epoch seconds: the zone is not known yet this early (it gave UTC, 2026-12-14)
    assert all(line.split()[0].isdigit() for line in early.splitlines())
    (s.logs / "boot-n").write_text("12\n")
    s.send("menu")
    s.wait_event("profile: menu -> menu")
    lines = (s.logs / "events.pending").read_text().splitlines()
    assert all(line.split()[1] == "12" for line in lines)
    # written in the local time of the moment, as the other events
    assert all(re.fullmatch(r"\d{4}-\d\d-\d\dT\d\d:\d\d:\d\d", line.split()[0]) for line in lines)
    assert [line.split(" ", 2)[2] for line in lines][:2] == [
        "power FAIL image: rejected turbo -: unknown line turbo",
        "power OK profile: boot -> boot",
    ]
    assert not (s.run / "power.early").exists()


def test_battery_warning_once_and_not_while_charging(tmp_path, services):
    ra = socket.socket(socket.AF_INET, socket.SOCK_DGRAM)
    ra.bind(("127.0.0.1", 0))
    ra.settimeout(5)
    port = ra.getsockname()[1]
    try:
        s = services(tmp_path, conf=PROFILES, ra_port=port, lang="pt").start()
        s.send("game nes fceumm")
        s.wait_event("profile: game -> game")
        # charging at the warning level: nothing
        s.set_battery(5, "Charging")
        s.send("game nes fceumm")
        s.wait_event("profile: game -> game", count=2)
        time.sleep(0.3)
        assert not any("warning" in e for e in s.events())
        # discharging: one warning, with SHOW_MSG to RetroArch in the system language
        s.set_battery(5)
        s.send("game nes fceumm")
        s.wait_event("warning: battery 5%")
        msg, _ = ra.recvfrom(512)
        assert msg.decode() == "SHOW_MSG Bateria fraca (5%): ligue o carregador"
        s.set_battery(4)
        s.send("game nes fceumm")
        s.wait_event("profile: game -> game", count=4)
        time.sleep(0.3)
        assert sum("warning" in e for e in s.events()) == 1
        # charger plugged and pulled again: a new discharge warns again
        s.set_battery(4, "Charging")
        s.send("menu")
        s.wait_event("profile: menu -> menu")
        s.set_battery(4)
        s.send("game nes fceumm")
        s.wait_event("warning: battery 4%")
    finally:
        ra.close()


def test_battery_warning_in_the_launcher_sends_no_show_msg(tmp_path, services):
    ra = socket.socket(socket.AF_INET, socket.SOCK_DGRAM)
    ra.bind(("127.0.0.1", 0))
    ra.settimeout(1.5)
    try:
        s = services(tmp_path, conf=PROFILES, ra_port=ra.getsockname()[1]).start()
        s.set_battery(5)
        s.send("menu")
        s.wait_event("warning: battery 5%")
        with pytest.raises(socket.timeout):
            ra.recvfrom(512)
    finally:
        ra.close()


def test_a_game_of_lume_run_gets_no_show_msg(tmp_path, services):
    # lume-run shows lume-menu's notice over any runner (lowbat.rs): RetroArch's message would
    # be the same warning twice
    ra = socket.socket(socket.AF_INET, socket.SOCK_DGRAM)
    ra.bind(("127.0.0.1", 0))
    ra.settimeout(1.5)
    try:
        (tmp_path / "lume-run-status").write_text("game:retroarch\n")
        s = services(tmp_path, conf=PROFILES, ra_port=ra.getsockname()[1]).start()
        s.set_battery(5)
        s.send("game nes fceumm")
        s.wait_event("warning: battery 5%")
        with pytest.raises(socket.timeout):
            ra.recvfrom(512)
    finally:
        ra.close()


def test_critical_needs_two_readings_in_a_row_while_discharging(tmp_path, services):
    s = services(tmp_path, conf=PROFILES).start()
    s.set_battery(3)
    s.send("menu")
    s.wait_event("profile: menu -> menu")
    s.set_battery(4)  # a voltage dip under load: back above, the count restarts
    s.send("idle")
    s.wait_event("profile: idle -> idle")
    s.set_battery(3)
    s.send("menu")
    s.wait_event("profile: menu -> menu", count=2)
    s.set_battery(2, "Charging")  # charging: never shuts down
    s.send("idle")
    s.wait_event("profile: idle -> idle", count=2)
    time.sleep(0.3)
    assert not s.poweroff.exists()
    assert not any("shutdown" in e for e in s.events())
    s.set_battery(3)
    s.send("menu")
    s.wait_event("profile: menu -> menu", count=3)
    assert not s.poweroff.exists()
    s.set_battery(2)
    s.send("idle")
    s.wait_event("shutdown: battery critical")
    s.wait(lambda: s.poweroff.exists(), "poweroff")
    s.send("menu")
    s.wait_event("profile: menu -> menu", count=4)
    assert s.poweroff.read_text() == "off\n"  # only once
    assert "power OK shutdown: battery critical (2%, ? mV, est ? mV)" in s.events()


def test_suspend_applies_the_lowest_and_resume_restores_the_exact_scenario(tmp_path, services):
    s = services(tmp_path, conf=PROFILES).start()
    s.send("game gba gpsp")
    s.wait_event("profile: game -> gba")
    before = {k: s.sysfs(k) for k in (f"{CF}/scaling_min_freq", f"{CF}/scaling_max_freq",
                                      f"{CF}/scaling_governor", "devices/system/cpu/cpu3/online",
                                      "class/devfreq/1c40000.gpu/max_freq")}
    s.clear_writes()
    s.send("suspend")
    s.wait_event("profile: game -> suspend")
    assert s.sysfs(f"{CF}/scaling_min_freq") == "120000"
    assert s.sysfs(f"{CF}/scaling_max_freq") == "120000"
    for n in (1, 2, 3):
        assert s.sysfs(f"devices/system/cpu/cpu{n}/online") == "0"
    assert s.sysfs("class/devfreq/1c40000.gpu/max_freq") == "144000000"
    assert not any("cpu0/online" in w for w in s.writes())
    assert "scenario suspend" in s.state() and "current suspend" in s.state()
    # scenario messages wait for the resume; a second suspend is a no-op
    s.send("menu")
    s.send("suspend")
    s.send("bogus message")
    s.send("resume")
    s.wait_event("profile: suspend -> gba")
    assert {k: s.sysfs(k) for k in before} == before
    assert "scenario game" in s.state() and "current gba" in s.state()
    assert not any("-> menu" in e for e in s.events())  # the queued menu was not applied
    assert sum("-> suspend" in e for e in s.events()) == 1
    # a resume without a suspend is ignored
    n = len(s.events())
    s.send("resume")
    s.send("idle")
    s.wait_event("profile: idle -> idle")
    assert len(s.events()) == n + 1


def sleep_phase(s, phase):
    """The contract state of lume-sleep, replaced in one step as it does."""
    d = s.run / "sleep"
    d.mkdir(exist_ok=True)
    (d / "new").write_text(f"version 1\nphase {phase}\nseq 1\npid 4711\n")
    (d / "new").rename(d / "state")


LOST = "power FAIL resume message lost: lume-sleep is awake"


def test_a_lost_resume_does_not_keep_the_console_at_the_lowest_clock(tmp_path, services):
    """The GA36 stayed at 120 MHz for 26 min after a wake (boot 594): one lost line was enough."""
    s = services(tmp_path, conf=PROFILES)
    s.env["PW_WAKE_TICK"] = "1"
    s.start()
    s.send("game gba gpsp")
    s.wait_event("profile: game -> gba")
    sleep_phase(s, "suspending")
    s.send("suspend")
    s.wait_event("profile: game -> suspend")
    # going down, asleep and coming back: the profile holds through the ticks
    for phase in ("suspending", "suspended", "resuming"):
        sleep_phase(s, phase)
        time.sleep(1.3)
        assert "scenario suspend" in s.state(), phase
    sleep_phase(s, "awake")  # and no `resume` comes
    s.wait_event("profile: suspend -> gba")
    assert "scenario game" in s.state()
    assert s.sysfs(f"{CF}/scaling_max_freq") == "1008000"
    assert s.events().count(LOST) == 1


def test_a_game_opened_after_a_lost_resume_gets_its_profile_at_once(tmp_path, services):
    s = services(tmp_path, conf=PROFILES)
    s.env["PW_WAKE_TICK"] = "60"  # the message itself makes the check, not the tick
    s.start()
    s.send("menu")
    s.wait_event("profile: menu -> menu")
    sleep_phase(s, "suspending")
    s.send("suspend")
    s.wait_event("profile: menu -> suspend")
    sleep_phase(s, "awake")
    s.send("game gba gpsp")
    s.wait_event("profile: game -> gba")
    assert "scenario game" in s.state()
    assert s.sysfs(f"{CF}/scaling_min_freq") == "1008000"


def test_a_resume_that_arrives_is_not_reported_as_lost(tmp_path, services):
    s = services(tmp_path, conf=PROFILES).start()
    s.send("menu")
    s.wait_event("profile: menu -> menu")
    sleep_phase(s, "suspending")
    s.send("suspend")
    s.wait_event("profile: menu -> suspend")
    sleep_phase(s, "awake")
    s.send("resume")
    s.wait_event("profile: suspend -> menu")
    assert LOST not in s.events()


# ---- a service that starts again in the same boot (emulator-code-tuning 7.15) ----

AGAIN = "power OK service started again: scenario "


def crash(s):
    """The service killed with no time for anything, as supervise-daemon finds it."""
    s.proc.kill()
    s.proc.wait(5)
    s.proc = None
    s.reap_groups()
    (s.run / "power/state").unlink()      # start() waits for the new one


def test_a_real_boot_recovers_nothing(tmp_path, services):
    s = services(tmp_path, conf=PROFILES).start()
    assert "scenario boot" in s.state() and "current boot" in s.state()
    assert s.events() == ["power OK profile: boot -> boot"]
    assert not (s.run / "power.scenario").exists()   # nothing written in the boot either
    # a crash before the launcher's first frame: still the boot
    crash(s)
    (tmp_path / "lume-run-status").write_text("ui\n")
    s.start()
    assert "scenario boot" in s.state()
    assert not any(e.startswith(AGAIN) for e in s.events())


@pytest.mark.parametrize("scenario", ["menu", "idle"])
def test_a_crash_in_the_launcher_does_not_leave_the_top_clock(tmp_path, services, scenario):
    s = services(tmp_path, conf=PROFILES).start()
    (tmp_path / "lume-run-status").write_text("ui\n")
    s.send(scenario)
    s.wait_event(f"-> {scenario}")
    clock = s.sysfs(f"{CF}/scaling_max_freq")
    crash(s)
    s.start()
    assert f"scenario {scenario}" in s.state() and f"current {scenario}" in s.state()
    assert s.sysfs(f"{CF}/scaling_max_freq") == clock != "1512000"
    assert AGAIN + scenario in s.events()


def test_a_crash_in_a_game_brings_its_own_profile_and_its_match_back(tmp_path, services):
    s = services(tmp_path, conf=PROFILES)
    cg, proc, log = prio_setup(s)
    make_game_cgroup(cg, proc, "game-1", {20: [20]})
    s.start()
    s.send("game gba gpsp 0123456789abcdef")
    s.wait_event("profile: game -> gba")
    (tmp_path / "lume-run-status").write_text("game:retroarch\n")
    s.send("match on")
    s.wait_event("match: on")
    s.wait(lambda: "match on" in s.state(), "match in the state")
    before = {k: s.sysfs(f"{CF}/{k}") for k in ("scaling_governor", "scaling_min_freq", "scaling_max_freq")}
    crash(s)
    log.write_text("")
    s.start()
    assert "scenario game" in s.state() and "match on" in s.state()
    assert {k: s.sysfs(f"{CF}/{k}") for k in before} == before
    assert AGAIN + "game" in s.events()
    s.wait(lambda: prio_log(log), "the priority of the game")
    # the end of the game is seen as before the crash
    s.send("end")
    s.wait_event("profile: menu -> menu")


def test_a_game_that_ended_without_a_service_is_the_menu(tmp_path, services):
    s = services(tmp_path, conf=PROFILES).start()
    s.send("game gba gpsp")
    s.wait_event("profile: game -> gba")
    crash(s)
    (tmp_path / "lume-run-status").write_text("ui\n")
    s.start()
    assert "scenario menu" in s.state() and "current menu" in s.state()


def test_a_game_that_began_without_a_service_gets_the_game_profile(tmp_path, services):
    s = services(tmp_path, conf=PROFILES).start()
    s.send("menu")
    s.wait_event("profile: menu -> menu")
    crash(s)
    (tmp_path / "lume-run-status").write_text("game:retroarch\n")
    s.start()
    assert "scenario game" in s.state() and "current game" in s.state()
    assert int(s.sysfs(f"{CF}/scaling_min_freq")) >= 600000   # the floor of a game


@pytest.mark.parametrize("text", ["", "bogus\n", "suspend 0 - - - - -\n"])
def test_a_broken_record_after_the_first_frame_is_the_menu(tmp_path, services, text):
    s = services(tmp_path, conf=PROFILES)
    (s.run / "power.scenario").write_text(text)
    (tmp_path / "first-frame").write_text("16.8\n")
    s.start()
    assert "scenario menu" in s.state()


@pytest.mark.parametrize("back", ["resume", "lost"])
def test_a_crash_while_suspended_waits_for_the_resume(tmp_path, services, back):
    s = services(tmp_path, conf=PROFILES)
    s.env["PW_WAKE_TICK"] = "1"
    s.start()
    s.send("game gba gpsp")
    s.wait_event("profile: game -> gba")
    (tmp_path / "lume-run-status").write_text("game:retroarch\n")
    sleep_phase(s, "suspending")
    s.send("suspend")
    s.wait_event("profile: game -> suspend")
    crash(s)
    s.start()
    assert "scenario suspend" in s.state()
    if back == "resume":
        s.send("resume")
    sleep_phase(s, "awake")
    s.wait_event("profile: suspend -> gba")
    assert "scenario game" in s.state()


def test_critical_battery_during_the_suspend_powers_off(tmp_path, services):
    s = services(tmp_path, conf=PROFILES, tick=1).start()
    s.send("menu")
    s.wait_event("profile: menu -> menu")
    s.send("suspend")
    s.wait_event("profile: menu -> suspend")
    assert not s.poweroff.exists()
    s.set_battery(2)  # the ticks keep reading the battery: two readings in a row
    s.wait(lambda: s.poweroff.exists(), "poweroff during the suspend", timeout=6)
    assert "power OK shutdown: battery critical (2%, ? mV, est ? mV)" in s.events()


def test_critical_battery_during_a_copy_of_the_storage_app_powers_off(tmp_path, services):
    """The lock that keeps the console awake during a copy (docs/SERVICOS.md 9.3) holds back no protection."""
    s = services(tmp_path, conf=PROFILES, tick=1).start()
    use = s.run / "card/use"
    use.mkdir(parents=True)
    with open(use / "copy", "w") as lock:
        fcntl.flock(lock, fcntl.LOCK_SH)
        s.set_battery(4)
        s.wait_event("warning: battery 4%")
        assert not s.poweroff.exists()
        s.set_battery(2)
        s.wait(lambda: s.poweroff.exists(), "poweroff during the copy", timeout=6)


def test_battery_read_on_the_tick_without_messages(tmp_path, services):
    s = services(tmp_path, conf=PROFILES, tick=1).start()
    s.set_battery(1)
    s.wait(lambda: s.poweroff.exists(), "poweroff from two ticks", timeout=6)


# --- low battery shutdown (game-experience-tuning 14.2, P-122) ---------------------------------

def test_critical_by_capacity_writes_the_mark_before_the_poweroff(tmp_path, services):
    s = services(tmp_path, conf=BATTERY_CONF, board="r36s")
    # the fake poweroff records whether the mark was already on the card when it ran
    mark = s.card_logs / ".lowbattery-r36s"
    fake = tmp_path / "fake-poweroff"
    fake.write_text(f"#!/bin/sh\ncat '{mark}' > '{tmp_path}/mark-at-poweroff'\necho off >> '{s.poweroff}'\n")
    s.start()
    s.set_battery(5, mv=3700)
    s.send("menu")
    s.wait_event("profile: menu -> menu")
    assert not s.poweroff.exists() and not mark.exists()
    s.send("idle")
    s.wait_event("shutdown: battery critical")
    s.wait(lambda: s.poweroff.exists(), "poweroff")
    assert "power OK shutdown: battery critical (5%, 3700 mV, est 3700 mV)" in s.events()
    assert mark.read_text() == "7\n"  # the boot number of this boot
    assert (tmp_path / "mark-at-poweroff").read_text() == "7\n"
    assert not list(s.card_logs.glob("*.tmp"))


def test_the_image_default_warns_but_never_powers_off(tmp_path, services):
    # P-127/P-129 (the user, 2026-11-22): without a calibrated gauge the power off stays
    # switched off in the image; the warning still comes once
    s = services(tmp_path, conf=BATTERY_CONF, board="r36s")
    del s.env["PW_BAT_SHUTDOWN"]
    s.start()
    s.set_battery(3, mv=3300)  # under both limits
    s.send("menu")
    s.wait_event("profile: menu -> menu")
    s.send("idle")
    s.wait_event("profile: idle -> idle")
    s.send("menu")
    s.wait_event("profile: menu -> menu", count=2)
    s.wait_event("warning: battery 3%")
    time.sleep(0.3)
    assert not s.poweroff.exists()
    assert not any("shutdown:" in e for e in s.events())
    assert not (s.card_logs / ".lowbattery-r36s").exists()
    # the critical level is logged once, with the switch off (battery-tracking 6.10)
    assert sum("battery: critical, automatic shutdown off (3%, 3300 mV" in e for e in s.events()) == 1
    assert "shutdown off" in s.state()


def test_the_users_switch_turns_the_shutdown_on_and_off(tmp_path, services):
    conf = BATTERY_CONF
    s = services(tmp_path, conf=conf, board="r36s",
                 card="battery warn=10 critical=5 critical_mv=3450 ir_mohm=110 shutdown=off\n")
    s.start()  # the tests' image default is on (PW_BAT_SHUTDOWN=1): the card turns it off
    assert "shutdown off" in s.state()
    s.set_battery(3, mv=3300)
    for scen in ("menu", "idle", "menu"):
        s.send(scen)
    s.wait_event("battery: critical, automatic shutdown off")
    time.sleep(0.3)
    assert not s.poweroff.exists()
    # switched on from the Energy screen: the next readings power off
    s.card.write_text("battery warn=10 critical=5 critical_mv=3450 ir_mohm=110 shutdown=on\n")
    s.send("reload")
    s.wait(lambda: "shutdown on" in s.state(), "shutdown on in power.state")
    s.send("idle")
    s.send("menu")
    s.wait(lambda: s.poweroff.exists(), "poweroff with the switch on")


def test_without_the_switch_the_image_default_holds(tmp_path, services):
    s = services(tmp_path, conf=BATTERY_CONF, board="r36s")
    del s.env["PW_BAT_SHUTDOWN"]
    s.start()
    assert "shutdown off" in s.state()
    (tmp_path / "on").mkdir()
    s2 = services(tmp_path / "on", conf=BATTERY_CONF, board="r36s")
    s2.start()  # PW_BAT_SHUTDOWN=1 stands for an image with the power off on
    assert "shutdown on" in s2.state()


def test_an_invalid_switch_is_refused(tmp_path, services):
    s = services(tmp_path, conf=BATTERY_CONF, board="r36s",
                 card="battery warn=10 critical=5 shutdown=maybe\n").start()
    s.wait_event("card: rejected battery -: battery needs")
    assert "shutdown on" in s.state()  # the image line and default stay


def test_critical_by_voltage_with_the_gauge_still_high(tmp_path, services):
    s = services(tmp_path, conf=BATTERY_CONF, board="r36s").start()
    s.set_battery(40, mv=3450)  # at the limit: critical
    s.send("menu")
    s.wait_event("profile: menu -> menu")
    s.send("idle")
    s.wait_event("shutdown: battery critical")
    s.wait(lambda: s.poweroff.exists(), "poweroff")
    assert "power OK shutdown: battery critical (40%, 3450 mV, est 3450 mV)" in s.events()
    assert not any("warning" in e for e in s.events())  # 40% is above the warning
    assert (s.card_logs / ".lowbattery-r36s").read_text() == "7\n"


def test_the_rk817_voltage_avg_counts_too(tmp_path, services):
    s = services(tmp_path, conf=BATTERY_CONF, board="r36s").start()
    s.set_battery(30, mv=3400, vfile="voltage_avg")
    s.send("menu")
    s.wait_event("profile: menu -> menu")
    s.send("idle")
    s.wait_event("shutdown: battery critical (30%, 3400 mV, est 3400 mV)")


def test_a_single_voltage_spike_does_not_shut_down(tmp_path, services):
    s = services(tmp_path, conf=BATTERY_CONF, board="r36s").start()
    s.set_battery(40, mv=3400)  # a load spike
    s.send("menu")
    s.wait_event("profile: menu -> menu")
    s.set_battery(40, mv=3700)  # recovered at the next reading
    s.send("idle")
    s.wait_event("profile: idle -> idle")
    s.set_battery(40, mv=3400)
    s.send("menu")
    s.wait_event("profile: menu -> menu", count=2)
    time.sleep(0.3)
    assert not s.poweroff.exists()
    assert not any("shutdown" in e for e in s.events())
    assert not (s.card_logs / ".lowbattery-r36s").exists()


def test_the_second_reading_comes_sooner_after_a_first_critical_one(tmp_path, services):
    # PW_TICK 60 s: without the shorter second reading nothing would happen in the test time
    s = services(tmp_path, conf=BATTERY_CONF, board="r36s")
    s.env["PW_CRIT_TICK"] = "1"
    s.start()
    s.set_battery(4, mv=3600)
    s.send("menu")  # first critical reading
    s.wait_event("profile: menu -> menu")
    s.wait(lambda: s.poweroff.exists(), "poweroff from the short second reading", timeout=6)


def test_not_charging_without_a_charger_online_is_discharging(tmp_path, services):
    # the RK817 says "Not charging" when its average current reads 0 (stale near empty)
    s = services(tmp_path, conf=BATTERY_CONF, board="r36s", tick=1)
    (s.sys / "class/power_supply/axp20x-usb/online").write_text("0\n")
    s.start()
    s.set_battery(40, "Not charging", mv=3400)
    s.wait(lambda: s.poweroff.exists(), "poweroff with Not charging and no charger", timeout=6)
    assert "power OK shutdown: battery critical (40%, 3400 mV, est 3400 mV)" in s.events()
    assert (s.card_logs / ".lowbattery-r36s").read_text() == "7\n"


def test_not_charging_with_a_charger_online_ignores_the_percent(tmp_path, services):
    # right after a deep discharge the gauge reads about 0% while it charges
    s = services(tmp_path, conf=BATTERY_CONF, board="r36s", tick=1)
    (s.sys / "class/power_supply/axp20x-usb/online").write_text("1\n")
    s.start()
    s.set_battery(1, "Not charging", mv=3800)
    time.sleep(2.5)  # two ticks or more
    assert not s.poweroff.exists()
    assert not any("shutdown" in e or "warning" in e for e in s.events())


def test_not_charging_with_a_weak_charger_shuts_down_on_the_voltage(tmp_path, services):
    # task 14.1: a weak PC charger that cannot hold the battery still gets the shutdown
    s = services(tmp_path, conf=BATTERY_CONF, board="r36s", tick=1)
    (s.sys / "class/power_supply/axp20x-usb/online").write_text("1\n")
    s.start()
    s.set_battery(40, "Not charging", mv=3400)
    s.wait(lambda: s.poweroff.exists(), "poweroff on the voltage with a charger", timeout=6)
    assert "power OK shutdown: battery critical (?%, 3400 mV, est 3400 mV)" in s.events()


def test_the_voltage_is_compensated_for_the_load_current(tmp_path, services):
    # boot 253 of task 14.1: 3.42 V at 1.5 A out is a battery near 3.585 V at rest
    s = services(tmp_path, conf=BATTERY_CONF, board="r36s", tick=1).start()
    s.set_battery(53, mv=3420, vfile="voltage_avg", ua=-1500000, ifile="current_avg")
    time.sleep(2.5)
    assert not s.poweroff.exists()
    # 3.35 V at 0.9 A out: est 3.449 V, at the limit
    s.set_battery(53, mv=3350, vfile="voltage_avg", ua=-900000, ifile="current_avg")
    s.wait(lambda: s.poweroff.exists(), "poweroff on the estimate", timeout=6)
    assert "power OK shutdown: battery critical (53%, 3350 mV, est 3449 mV)" in s.events()


def test_a_charge_current_lowers_the_estimate(tmp_path, services):
    # AXP current_now: positive while charging; a weak charger flips the status
    s = services(tmp_path, conf=BATTERY_CONF, board="r36s", tick=1).start()
    s.set_battery(30, mv=3500, ua=500000, ifile="current_now")
    s.wait(lambda: s.poweroff.exists(), "poweroff", timeout=6)
    assert "power OK shutdown: battery critical (30%, 3500 mV, est 3445 mV)" in s.events()


def test_ir_mohm_0_and_a_garbage_current_mean_no_compensation(tmp_path, services):
    s = services(tmp_path, conf=BATTERY_CONF, board="r36s", tick=1,
                 card="battery warn=10 critical=5 critical_mv=3450 ir_mohm=0\n")
    s.start()
    assert "battery card warn=10 critical=5 critical_mv=3450 ir_mohm=0" in s.state()
    s.set_battery(53, mv=3420, ua=-1500000, ifile="current_now")
    s.wait(lambda: s.poweroff.exists(), "poweroff without compensation", timeout=6)
    assert "power OK shutdown: battery critical (53%, 3420 mV, est 3420 mV)" in s.events()
    (tmp_path / "b").mkdir()
    t = services(tmp_path / "b", conf=BATTERY_CONF, board="r36s", tick=1)
    t.start()
    t.set_battery(53, mv=3420, ua="-1.5", ifile="current_now")
    t.wait(lambda: t.poweroff.exists(), "poweroff with a garbage current", timeout=6)
    assert "power OK shutdown: battery critical (53%, 3420 mV, est 3420 mV)" in t.events()


def test_charging_never_shuts_down_even_under_both_limits(tmp_path, services):
    s = services(tmp_path, conf=BATTERY_CONF, board="r36s", tick=1)
    (s.sys / "class/power_supply/axp20x-usb/online").write_text("1\n")  # the charger
    s.start()
    for st in ("Charging", "Full"):
        s.set_battery(1, st, mv=3300)
        time.sleep(2.5)  # two ticks or more
    assert not s.poweroff.exists()
    assert not any("shutdown" in e for e in s.events())
    assert not (s.card_logs / ".lowbattery-r36s").exists()


def test_no_mark_with_the_card_read_only_but_still_the_poweroff(tmp_path, services):
    s = services(tmp_path, conf=BATTERY_CONF, board="r36s", tick=1)
    s.set_card_mode("ro")  # lume-sleep keeps ROMS read-only while suspended
    s.start()
    s.set_battery(3, mv=3300)
    s.wait(lambda: s.poweroff.exists(), "poweroff", timeout=6)
    assert not list(s.card_logs.iterdir())
    assert not any("mark not written" in e for e in s.events())


def test_mark_not_written_is_logged(tmp_path, services):
    s = services(tmp_path, conf=BATTERY_CONF, board="r36s", tick=1)
    s.card_logs.rmdir()  # ROMS read-write but no logs folder: the write fails
    s.start()
    s.set_battery(3, mv=3300)
    s.wait(lambda: s.poweroff.exists(), "poweroff", timeout=6)
    s.wait_event("power FAIL low battery mark not written: .lowbattery-r36s")


def test_critical_mv_from_the_card_and_switched_off(tmp_path, services):
    s = services(tmp_path, conf=BATTERY_CONF, board="r36s", tick=1,
                 card="battery warn=10 critical=5 critical_mv=0\n")
    s.start()
    assert "battery card warn=10 critical=5 critical_mv=0" in s.state()
    s.set_battery(40, mv=3100)  # the voltage limit is off: only the percent counts
    time.sleep(2.5)
    assert not s.poweroff.exists()
    s.card.write_text("battery warn=10 critical=5 critical_mv=3600\n")
    s.send("reload")
    s.set_battery(40, mv=3550)
    s.wait(lambda: s.poweroff.exists(), "poweroff at the card's 3600 mV", timeout=6)
    assert "power OK shutdown: battery critical (40%, 3550 mV, est 3550 mV)" in s.events()


def test_idle_service_does_not_spin(tmp_path, services):
    s = services(tmp_path, conf=PROFILES).start()
    s.send("menu")
    s.wait_event("profile: menu -> menu")
    time.sleep(0.3)

    def cpu_ticks():
        fields = Path(f"/proc/{s.proc.pid}/stat").read_text().rsplit(")", 1)[1].split()
        return int(fields[11]) + int(fields[12])  # utime + stime

    before = cpu_ticks()
    time.sleep(2)
    assert cpu_ticks() - before <= 2  # sleeping in read -t, not polling


def prio_setup(s: Service, step=100):
    """Fake cgroup root, /proc and renice/ionice that log "<tool> <args>" to a file."""
    cg = s.tmp / "cg"
    proc = s.tmp / "proc"
    cg.mkdir()
    proc.mkdir()
    log = s.tmp / "prio.log"
    for tool in ("renice", "ionice"):
        f = s.tmp / f"fake-{tool}"
        f.write_text(f"#!/bin/sh\necho {tool} \"$@\" >> '{log}'\n")
        f.chmod(0o755)
        s.env[f"PW_{tool.upper()}"] = str(f)
    s.env.update(PW_CGROOT=str(cg), PW_PROC=str(proc), PW_PRIO_STEP=str(step))
    return cg, proc, log


def prio_log(log: Path):
    return log.read_text().splitlines() if log.exists() else []


def make_game_cgroup(cg: Path, proc: Path, name: str, pids: dict[int, list[int]], age=0):
    d = cg / name
    d.mkdir()
    (d / "cgroup.procs").write_text("".join(f"{p}\n" for p in pids))
    for pid, tids in pids.items():
        for t in tids:
            (proc / str(pid) / "task" / str(t)).mkdir(parents=True)
    os.utime(d, (time.time() - age, time.time() - age))


def test_game_priority_reaches_every_pid_and_thread_twice_and_never_realtime(tmp_path, services):
    s = services(tmp_path, conf=PROFILES)
    cg, proc, log = prio_setup(s)
    make_game_cgroup(cg, proc, "game-1", {10: [10]}, age=50)  # old: must be left alone
    make_game_cgroup(cg, proc, "game-2", {20: [20, 21, 22], 30: [30]})
    s.start()
    s.send("game nes fceumm")
    s.wait(lambda: len(prio_log(log)) >= 10, "two applications", timeout=8)
    time.sleep(1.5)
    lines = prio_log(log)
    assert len(lines) == 16  # (4 tids) x (renice + ionice) x 2 rounds
    for tid in (20, 21, 22, 30):
        assert lines.count(f"renice -5 -p {tid}") == 2
        assert lines.count(f"ionice -c 2 -n 2 -p {tid}") == 2
    assert not any(" -p 10" in line for line in lines)
    assert not any("-c 1" in line or "-c 3" in line for line in lines)


def test_game_priority_service_still_reads_messages_while_waiting(tmp_path, services):
    s = services(tmp_path, conf=PROFILES)
    prio_setup(s, step=300)
    s.start()
    s.send("game nes fceumm")
    s.wait_event("profile: game -> game")
    s.send("menu")
    s.wait_event("profile: menu -> menu")  # answered long before the +3 s application


def test_game_priority_empty_or_missing_cgroup_does_not_fail(tmp_path, services):
    s = services(tmp_path, conf=PROFILES)
    cg, proc, log = prio_setup(s)
    (cg / "game-1").mkdir()
    (cg / "game-1/cgroup.procs").write_text("")
    s.start()
    s.send("game nes fceumm")
    time.sleep(2.6)
    assert prio_log(log) == []
    assert s.proc.poll() is None
    assert not any("FAIL" in e for e in s.events())
    shutil.rmtree(cg)
    s.send("game nes fceumm")
    time.sleep(2.6)
    assert s.proc.poll() is None


def test_game_priority_does_nothing_if_the_game_ended_first(tmp_path, services):
    s = services(tmp_path, conf=PROFILES)
    cg, proc, log = prio_setup(s)
    make_game_cgroup(cg, proc, "game-1", {20: [20]})
    s.start()
    s.send("game nes fceumm")
    s.wait_event("profile: game -> game")
    s.send("end")
    time.sleep(2.6)
    assert prio_log(log) == []


# ---- the load controller (D12, node 2.3) ----

CTL_PROFILES = PROFILES + "profile heavy governor=ondemand controller=load max=912000\nclass psx heavy\n"
CC = shutil.which("cc") or shutil.which("gcc")


def fake_controller(s: Service, mode="run"):
    """A controller that records its arguments; `run` waits for SIGTERM and prints a summary,
    `crash` dies at once with exit 1."""
    args = s.tmp / "ctl.args"
    f = s.tmp / "fake-powerctl"
    if mode == "crash":
        gov = s.sys / CF / "scaling_governor"
        body = f"echo userspace > '{gov}'\necho 'segfault here'\nexit 1\n"
    else:
        body = ("trap 'echo \"1008000=1.0s 912000=0.5s up=1 down=1 end=stop\"; exit 0' TERM\n"
                "while :; do sleep 0.05; done\n")
    f.write_text(f"#!/bin/sh\necho \"$@\" >> '{args}'\n{body}")
    f.chmod(0o755)
    s.env["PW_CTL_BIN"] = str(f)
    return args


def lines_of(p: Path):
    return p.read_text().splitlines() if p.exists() else []


def test_controller_starts_in_a_load_profile_and_is_stopped_at_the_end(tmp_path, services):
    s = services(tmp_path, conf=CTL_PROFILES)
    cg, _, _ = prio_setup(s)
    args = fake_controller(s)
    s.start()
    s.send("game nes fceumm")                       # no controller=load: never started
    s.wait_event("profile: game -> game")
    s.send("end")
    s.wait_event("profile: menu -> menu")
    assert lines_of(args) == []

    s.send("game psx pcsx_rearmed")
    s.wait_event("profile: game -> heavy")
    s.wait(lambda: lines_of(args), "controller started")
    a = lines_of(args)[0].split()
    assert a[a.index("--sys") + 1] == str(s.sys) and a[a.index("--cgroup") + 1] == str(cg)
    assert a[a.index("--max") + 1] == "912000" and a[a.index("--owner") + 1] == str(s.proc.pid)
    assert "--min" not in a                          # the floor is already in scaling_min_freq
    assert s.sysfs(f"{CF}/scaling_min_freq") == "600000"
    time.sleep(0.3)
    s.clear_writes()
    s.send("end")
    s.wait_event("profile: menu -> menu", count=2)
    ev = s.events()
    i = ev.index("power OK controller: 1008000=1.0s 912000=0.5s up=1 down=1 end=stop")
    assert i < max(j for j, e in enumerate(ev) if "profile: menu -> menu" in e)
    assert not any("without controller" in e for e in ev)
    assert f"{CF}/scaling_max_freq 816000" in s.writes()  # the menu profile, after the stop


def test_controller_crash_goes_back_to_the_profile_without_it(tmp_path, services):
    s = services(tmp_path, conf=CTL_PROFILES)
    prio_setup(s)
    fake_controller(s, mode="crash")
    s.start()
    s.send("game psx pcsx_rearmed")
    s.wait_event("profile: game -> heavy (without controller)")
    assert "power FAIL controller: exit 1: segfault here" in s.events()
    assert s.sysfs(f"{CF}/scaling_governor") == "ondemand"
    # no restart, and the next boundary works as usual
    s.send("end")
    s.wait_event("profile: menu -> menu")
    assert sum("controller: exit" in e for e in s.events()) == 1


def test_forged_controller_message_is_ignored(tmp_path, services):
    s = services(tmp_path, conf=CTL_PROFILES)
    prio_setup(s)
    fake_controller(s)
    s.start()
    s.send("game psx pcsx_rearmed")
    s.wait_event("profile: game -> heavy")
    s.send("controller 1")
    s.send("menu")                                   # the service still answers at once
    s.wait_event("profile: menu -> menu")
    assert not any("without controller" in e for e in s.events())


@pytest.fixture(scope="module")
def powerctl(tmp_path_factory):
    if CC is None:
        pytest.skip("no C compiler")
    exe = tmp_path_factory.mktemp("powerctl") / "lume-powerctl"
    r = subprocess.run([CC, "-Wall", "-Wextra", "-Werror", "-o", str(exe),
                        str(REPO_ROOT / "aports/lume-powerctl/powerctl.c")],
                       capture_output=True, text=True)
    assert r.returncode == 0, r.stderr
    return exe


def test_real_controller_drives_setspeed_and_logs_the_time_per_step(tmp_path, services, powerctl):
    s = services(tmp_path, conf=CTL_PROFILES)
    cg, proc, _ = prio_setup(s)
    make_game_cgroup(cg, proc, "game-1", {20: [20]})
    (proc / "20/task/20/stat").write_text("20 (retroarch) S" + " 0" * 40 + "\n")
    (s.sys / CF / "scaling_setspeed").write_text("<unsupported>\n")
    s.env["PW_CTL_BIN"] = str(powerctl)
    s.start()
    s.send("game psx pcsx_rearmed")
    s.wait(lambda: s.sysfs(f"{CF}/scaling_setspeed") == "912000", "setspeed at the profile max")
    assert s.sysfs(f"{CF}/scaling_governor") == "userspace"
    time.sleep(0.6)
    s.send("end")
    s.wait_event("profile: menu -> menu")
    ctl = [e for e in s.events() if "controller:" in e]
    assert len(ctl) == 1 and ctl[0].startswith("power OK controller: 912000=")
    assert ctl[0].endswith("up=0 down=0 end=stop")
    assert s.sysfs(f"{CF}/scaling_governor") == "ondemand"


def test_real_controller_refuses_without_userspace_and_the_profile_stays(tmp_path, services,
                                                                        powerctl):
    s = services(tmp_path, conf=CTL_PROFILES)
    prio_setup(s)
    (s.sys / CF / "scaling_available_governors").write_text("ondemand performance schedutil\n")
    s.env["PW_CTL_BIN"] = str(powerctl)
    s.start()
    s.send("game psx pcsx_rearmed")
    s.wait_event("profile: game -> heavy (without controller)")
    assert ("power FAIL controller: exit 3: lume-powerctl: refused: userspace governor not available"
            in s.events())
    assert s.sysfs(f"{CF}/scaling_governor") == "ondemand"


def test_real_controller_ends_with_the_game_and_the_service_takes_the_profile_back(
        tmp_path, services, powerctl):
    s = services(tmp_path, conf=CTL_PROFILES)
    cg, proc, _ = prio_setup(s)
    make_game_cgroup(cg, proc, "game-1", {20: [20]})
    (proc / "20/task/20/stat").write_text("20 (retroarch) S" + " 0" * 40 + "\n")
    s.env["PW_CTL_BIN"] = str(powerctl)
    s.start()
    s.send("game psx pcsx_rearmed")
    s.wait(lambda: s.sysfs(f"{CF}/scaling_governor") == "userspace", "userspace")
    (cg / "game-1/cgroup.procs").write_text("")      # the game is over before the `end`
    s.wait_event("profile: game -> heavy (without controller)")
    assert any(e.startswith("power OK controller: ") and e.endswith("end=game")
               for e in s.events())
    assert s.sysfs(f"{CF}/scaling_governor") == "ondemand"


def test_service_stopped_takes_the_controller_down(tmp_path, services, powerctl):
    s = services(tmp_path, conf=CTL_PROFILES)
    cg, proc, _ = prio_setup(s)
    make_game_cgroup(cg, proc, "game-1", {20: [20]})
    (proc / "20/task/20/stat").write_text("20 (retroarch) S" + " 0" * 40 + "\n")
    s.env["PW_CTL_BIN"] = str(powerctl)
    s.start()
    s.send("game psx pcsx_rearmed")
    s.wait(lambda: s.sysfs(f"{CF}/scaling_governor") == "userspace", "userspace")
    s.proc.kill()
    s.proc.wait(5)
    s.proc = None                                    # wait() must not stop on the dead service
    s.wait_event("end=owner")
    assert s.sysfs(f"{CF}/scaling_governor") == "userspace"  # the respawn applies its profile


# ---- bottleneck controller and per-game profiles (D17, D18, nodes 2.5 and 2.6) ----

AUTO_PROFILES = PROFILES + (
    "profile auto controller=auto gpu_min=144000000 gpu_max=384000000\n"
    "profile gpulock min=816000 gpu_min=240000000 gpu_max=240000000\n"
    "class snes auto\n"
)
KEY = "0123456789abcdef"


def test_auto_profile_starts_the_controller_with_the_gpu_range(tmp_path, services):
    s = services(tmp_path, conf=AUTO_PROFILES)
    prio_setup(s)
    args = fake_controller(s)
    s.start()
    s.send("game snes snes9x2005_plus")
    s.wait_event("profile: game -> auto")
    s.wait(lambda: lines_of(args), "controller started")
    a = lines_of(args)[0].split()
    assert a[a.index("--mode") + 1] == "auto"
    assert a[a.index("--gpu-min") + 1] == "144000000" and a[a.index("--gpu-max") + 1] == "384000000"
    assert a[a.index("--gpu") + 1] == str(s.sys / "class/devfreq/1c40000.gpu")
    # the controller's contract state in its folder, made with its first start, and the path of
    # before as a link for an older lume-logd (lume-integration 3.2)
    assert a[a.index("--state") + 1] == str(s.run / "powerctl/state")
    assert (s.run / "powerctl").is_dir()
    assert os.readlink(s.run / "powerctl.state") == "powerctl/state"
    s.send("end")
    s.wait_event("power OK controller:")


def test_load_profile_does_not_get_the_auto_mode(tmp_path, services):
    s = services(tmp_path, conf=CTL_PROFILES)
    prio_setup(s)
    args = fake_controller(s)
    s.start()
    s.send("game psx pcsx_rearmed")
    s.wait(lambda: lines_of(args), "controller started")
    assert "--mode" not in lines_of(args)[0].split()


def test_gpu_min_and_max_are_applied_raising_the_ceiling_first(tmp_path, services):
    s = services(tmp_path, conf=AUTO_PROFILES, card=f"game {KEY} gpulock\n")
    prio_setup(s)
    s.start()
    (s.sys / "class/devfreq/1c40000.gpu/max_freq").write_text("144000000\n")
    s.clear_writes()
    s.send(f"game nes fceumm {KEY}")
    s.wait_event("profile: game -> gpulock")
    w = [x for x in s.writes() if "devfreq" in x]
    assert w == ["class/devfreq/1c40000.gpu/max_freq 240000000",
                 "class/devfreq/1c40000.gpu/min_freq 240000000"]
    s.clear_writes()
    s.send("end")
    s.wait_event("profile: menu -> menu")
    w = [x for x in s.writes() if "devfreq" in x]
    # the menu profile (gpu_max=144000000, default floor): the floor goes down first
    assert w == ["class/devfreq/1c40000.gpu/min_freq 144000000",
                 "class/devfreq/1c40000.gpu/max_freq 144000000"]


def test_game_key_wins_over_core_and_class_and_keeps_the_floor(tmp_path, services):
    s = services(tmp_path, conf=AUTO_PROFILES + "core snes9x2005_plus gba\n",
                 card=f"profile mine gpu_min=384000000\ngame {KEY} mine\n")
    prio_setup(s)
    s.start()
    s.send(f"game snes snes9x2005_plus {KEY}")
    s.wait_event("profile: game -> mine")
    assert s.sysfs(f"{CF}/scaling_min_freq") == "600000"        # the GA36 game floor
    assert f"game card {KEY} mine" in s.state()
    s.send("end")
    s.send("game snes snes9x2005_plus ffffffffffffffff")       # another game: the core
    s.wait_event("profile: game -> gba")
    s.send("end")
    s.send("game snes snes9x2005_plus")                         # an old 3-word writer
    s.wait_event("profile: game -> gba", count=2)
    s.send("end")
    s.send("game snes snes9x2005_plus not-a-key")               # a bad key is ignored
    s.wait_event("profile: game -> gba", count=3)
    assert not any("ffff" in e or "not-a-key" in e for e in s.events())


def test_vm_without_cpufreq_or_profiles(tmp_path, services):
    s = services(tmp_path, conf=None, board="vm")
    shutil.rmtree(s.sys / "devices/system/cpu/cpu0/cpufreq")
    s.start()
    s.wait_event("no profiles file for vm: kernel default")
    s.wait_event("no cpufreq: kernel default")
    assert not any("FAIL" in e for e in s.events())
    s.send("game nes fceumm")
    s.wait_event("profile: game -> default")
    assert s.writes() == []


def test_ga36_conf_initial_values():
    sys_ids = {line.split('"')[3] for line in SYSTEMS_JSON.read_text().splitlines()
               if '"id":' in line}
    assert "gba" in sys_ids
    text = GA36_CONF.read_text()
    entries = [line.split("#")[0].split() for line in text.splitlines()]
    entries = [e for e in entries if e]
    assert ["limit", "game_min=600000"] in entries
    # battery first (user, 2026-11-18): the GBA runs on the controller from the game floor
    assert not any(e[:2] in (["profile", "gba"], ["class", "gba"]) for e in entries)
    # the overclock mode (overclock-and-factory-settings 2.4): the factory 1344 MHz in games only
    assert ["profile", "heavy", "min=1008000", "controller=auto", "rate_limit_us=2000",
            "max_oc=1344000"] in entries
    assert ["profile", "game", "controller=auto", "rate_limit_us=2000",
            "max_oc=1344000"] in entries
    # P-60: the launcher with a slow schedutil rate limit (sugov:0 at 30% of a core with 0.37 ms)
    assert ["profile", "menu", "governor=schedutil", "rate_limit_us=100000"] in entries
    assert ["profile", "idle", "governor=schedutil", "rate_limit_us=200000"] in entries
    for sysid in ("n64", "psp", "nds"):
        assert ["class", sysid, "heavy"] in entries
    # the boot at the top clock (fast-boot, the user, 2026-12-24), without the overclock points
    assert ["profile", "boot", "governor=performance"] in entries
    for khz in ("600000", "1008000"):
        assert khz in A33_FREQS.split()
    # R36S (game-governor 7.4, D20): the launcher profiles with the GA36 rate limits; the
    # other games on the kernel default until P-108; PSP and N64 in performance mode (the
    # user, 2026-12-03)
    r36s = [line.split("#")[0].split() for line in R36S_CONF.read_text().splitlines()]
    assert [e for e in r36s if e] == [
        # battery-tracking 2.3 (the user, 2026-12-14): the measured gauge offset
        ["battery", "warn=20", "critical=13", "critical_mv=3250", "ir_mohm=110"],
        ["profile", "boot", "governor=performance"],   # fast-boot, the user, 2026-12-24
        ["profile", "menu", "governor=schedutil", "rate_limit_us=100000"],
        ["profile", "idle", "governor=schedutil", "rate_limit_us=200000"],
        # 10 ms between clock changes (P-159, 2026-12-29); the overclock mode: the factory 520 MHz
        # GPU ceiling in games only
        # less clock for the real-time threads, as measured (emulator-code-tuning 7.17, 2026-12-31)
        ["profile", "game", "governor=schedutil", "rate_limit_us=10000", "rt_min=512", "gpu_max_oc=520000000"],
        ["profile", "light", "governor=schedutil", "rate_limit_us=10000", "rt_min=0", "gpu_max_oc=520000000"],
        ["profile", "full", "governor=schedutil", "rate_limit_us=10000", "gpu_max_oc=520000000"],
        ["profile", "heavy", "governor=performance", "gpu_max_oc=520000000"],
        ["class", "psp", "heavy"],
        ["class", "n64", "heavy"],
        ["class", "gba", "light"],
        ["class", "snes", "light"],
        ["class", "saturn", "full"],
        # the overclock by system (overclock-and-factory-settings D10): the PSP and the N64 only
        ["overclock", "off"],
        ["overclock_system", "n64", "on"],
        ["overclock_system", "psp", "on"],
        ["overclock_system", "saturn", "on"],   # and the Saturn (the user, 2026-12-28)
        # the performance mode (overclock-and-factory-settings D9): off from the factory, but
        # always on for the N64 and the PSP (the user, 2026-12-21) and the Saturn (2026-12-28)
        ["performance", "off"],
        ["performance_system", "n64", "on"],
        ["performance_system", "psp", "on"],
        ["performance_system", "saturn", "on"],
    ]
    assert ["performance", "off"] in entries
    for system in ("n64", "psp", "saturn"):
        assert ["performance_system", system, "on"] in entries
    assert [e for e in entries if e[0].startswith("overclock")] == [
        ["overclock", "off"], ["overclock_system", "n64", "on"],
        ["overclock_system", "psp", "off"]]     # off on the GA36 (the user, 2026-12-29)


def test_r36s_conf_slows_the_clock_changes_of_the_launcher_and_of_the_games(tmp_path, services):
    s = services(tmp_path, conf=BATTERY_CONF, board="r36s")
    rt = rt_setup(s)
    oc_tables(s, "r36s")                     # the R36S DTS with the factory 520 MHz GPU point
    su = s.sys / "devices/system/cpu/cpufreq/schedutil"
    su.mkdir(parents=True, exist_ok=True)
    (su / "rate_limit_us").write_text("500\n")
    s.start()
    s.send("menu")
    s.wait_event("profile: menu -> menu")
    assert s.sysfs("devices/system/cpu/cpufreq/schedutil/rate_limit_us") == "100000"
    s.send("idle")
    s.wait_event("profile: idle -> idle")
    assert s.sysfs("devices/system/cpu/cpufreq/schedutil/rate_limit_us") == "200000"
    s.send("game nes fceumm")
    s.wait_event("profile: game -> game")
    assert s.sysfs("devices/system/cpu/cpufreq/schedutil/rate_limit_us") == "10000"
    assert s.sysfs(f"{CF}/scaling_governor") == "schedutil"
    assert s.sysfs(f"{R36S_GPU}/max_freq") == "480000000"
    assert rt.read_text().strip() == "512"
    # no cut event (the profile event of a game names the overclock origin, D7: not a cut)
    assert not any("FAIL" in e or "overclock mode" in e or "overclock point" in e
                   for e in s.events())
    s.wait_event("profile: game -> game (overclock global off)")


# ---- scheduling keys of a game profile (lume-gpu D11 item 5, node 5.4) ----

SCHED_KEYS = "game_cpus=3 uclamp_min=256 irq=mmc0@0-2 background=logd background_cpus=0-2"
SCHED_PROFILES = PROFILES + f"profile sched min=816000 {SCHED_KEYS}\nprofile plain min=816000\n"

INTERRUPTS = """\
           CPU0       CPU1       CPU2       CPU3
 25:        100          0          0          0     GICv2  92 Level     mmc0
 26:         10          0          0          0     GICv2  97 Level     1c40000.gpu
IPI0:         5          5          5          5       Rescheduling interrupts
"""


def sched_setup(s: Service):
    """The priority fakes, plus a fake /proc with IRQs, a `logd` daemon (two threads) and a game
    (pid 20 with threads 20 and 21, its child 30), a fake taskset and a fake lume-powerctl
    `uclamp`; both keep their values in files under <tmp>/k."""
    cg, proc, _ = prio_setup(s, step=50)
    k = s.tmp / "k"
    k.mkdir()
    (proc / "interrupts").write_text(INTERRUPTS)
    for n in (25, 26):
        (proc / f"irq/{n}").mkdir(parents=True)
        (proc / f"irq/{n}/smp_affinity_list").write_text("0-3\n")
    (proc / "50/task/50").mkdir(parents=True)
    (proc / "50/task/51").mkdir(parents=True)
    (proc / "50/comm").write_text("logd\n")
    (proc / "60/task/60").mkdir(parents=True)
    (proc / "60/comm").write_text("udevd\n")
    make_game_cgroup(cg, proc, "game-1", {20: [20, 21], 30: [30]})
    (proc / "20/stat").write_text("20 (retro (arch)) S 1" + " 0" * 40 + "\n")
    (proc / "30/stat").write_text("30 (helper) S 20" + " 0" * 40 + "\n")
    for tid in (21, 51):  # /proc/<tid> of a thread exists, as in the kernel
        (proc / str(tid)).mkdir()
    log = s.tmp / "sched.log"
    taskset = s.tmp / "fake-taskset"
    taskset.write_text(
        "#!/bin/sh\n"
        f"echo taskset \"$@\" >> '{log}'\n"
        f"K='{k}'\n"
        "if [ $# = 2 ]; then\n"
        "  m=f\n"
        "  [ ! -r \"$K/a$2\" ] || read -r m < \"$K/a$2\"\n"
        "  echo \"pid $2's current affinity mask: $m\"\n"
        "  exit 0\n"
        "fi\n"
        "[ ! -e \"$K/refuse$3\" ] || exit 1\n"
        "echo \"$2\" > \"$K/a$3\"\n")
    taskset.chmod(0o755)
    ctl = s.tmp / "fake-powerctl"
    ctl.write_text(
        "#!/bin/sh\n"
        f"echo ctl \"$@\" >> '{log}'\n"
        f"K='{k}'\n"
        "[ \"$1\" = uclamp ] || exit 2\n"
        "[ ! -e \"$K/nouclamp\" ] || exit 5\n"
        "lo=0 hi=1024\n"
        "[ ! -r \"$K/u$2\" ] || read -r lo hi < \"$K/u$2\"\n"
        "echo \"$lo $hi\"\n"
        "[ $# = 4 ] || exit 0\n"
        "[ \"$3\" = - ] || lo=$3\n"
        "[ \"$4\" = - ] || hi=$4\n"
        "echo \"$lo $hi\" > \"$K/u$2\"\n")
    ctl.chmod(0o755)
    s.env.update(PW_TASKSET=str(taskset), PW_CTL_BIN=str(ctl))
    return proc, k, log


def kval(k: Path, name: str, default: str):
    p = k / name
    return p.read_text().strip() if p.exists() else default


def sched_events(s: Service):
    return [e for e in s.events() if " sched: " in e]


def test_scheduling_keys_are_applied_in_the_game_and_undone_at_the_end(tmp_path, services):
    s = services(tmp_path, conf=SCHED_PROFILES + "class snes sched\n")
    proc, k, log = sched_setup(s)
    s.start()
    s.send("game snes snes9x")
    s.wait_event("profile: game -> sched")
    s.wait(lambda: len(lines_of(s.tmp / "prio.log")) >= 12, "two priority rounds", timeout=8)
    time.sleep(0.3)
    ev = sched_events(s)
    assert ev == [
        "power OK sched: irq 25 (mmc0) cpus 0-3 -> 0-2",
        "power OK sched: background logd: 2 threads -> cpus 0-2",
        "power OK sched: game thread 20 affinity f -> 8 (cpus 3)",
        "power OK sched: uclamp min=256 max=- on 3 threads",
    ]  # once each: the priority rounds only reach threads not done yet
    assert (proc / "irq/25/smp_affinity_list").read_text().strip() == "0-2"
    assert (proc / "irq/26/smp_affinity_list").read_text().strip() == "0-3"
    assert kval(k, "a50", "f") == "7" and kval(k, "a51", "f") == "7"
    assert kval(k, "a60", "f") == "f"                     # another daemon is left alone
    assert kval(k, "a20", "f") == "8" and kval(k, "a21", "f") == "f"
    assert [kval(k, f"u{t}", "") for t in (20, 21, 30)] == ["256 1024"] * 3
    assert (s.run / "powersched.saved").exists()

    s.send("end")
    s.wait_event("profile: menu -> menu")
    ev = s.events()
    i = ev.index("power OK sched: restored 7 settings, 0 gone")
    assert i < ev.index("power OK profile: menu -> menu")    # undone before the menu profile
    assert (proc / "irq/25/smp_affinity_list").read_text().strip() == "0-3"
    assert [kval(k, f"a{t}", "") for t in (50, 51, 20)] == ["f", "f", "f"]
    assert [kval(k, f"u{t}", "") for t in (20, 21, 30)] == ["0 1024"] * 3
    assert not (s.run / "powersched.saved").exists()
    # the next game without the keys: nothing more
    n = len(lines_of(log))
    s.send("game nes fceumm")
    s.wait_event("profile: game -> game")
    time.sleep(1.3)
    assert len(lines_of(log)) == n and len(sched_events(s)) == 5


def run_game_writes(tmp: Path, services, profile: str):
    s = services(tmp, conf=SCHED_PROFILES + f"class snes {profile}\n")
    proc, k, log = sched_setup(s)
    s.start()
    s.clear_writes()
    s.send("game snes snes9x")
    s.wait_event(f"profile: game -> {profile}")
    time.sleep(1.3)                                       # both priority rounds
    s.send("end")
    s.wait_event("profile: menu -> menu")
    return s, log, [w for w in s.writes() if "/irq/" not in w]


def test_a_profile_without_the_keys_is_unchanged_and_the_keys_never_touch_a_clock(
        tmp_path, services):
    plain, plain_log, plain_writes = run_game_writes(tmp_path / "plain", services, "plain")
    assert sched_events(plain) == [] and lines_of(plain_log) == []
    assert not (plain.run / "powersched.saved").exists()
    sched, _, sched_writes = run_game_writes(tmp_path / "sched", services, "sched")
    assert sched_events(sched)
    # the same sysfs writes, in the same order: clocks, governor, cores and GPU are the profile's
    assert sched_writes == plain_writes
    assert [e for e in plain.events() if " sched: " not in e] == \
        [e.replace(" -> sched", " -> plain") for e in sched.events() if " sched: " not in e]


def test_scheduling_failures_log_one_line_and_never_block_the_game(tmp_path, services):
    conf = SCHED_PROFILES.replace("irq=mmc0@0-2", "irq=mmc0@0-2 irq=nosuch@0") + "class snes sched\n"
    s = services(tmp_path, conf=conf)
    proc, k, log = sched_setup(s)
    (k / "nouclamp").write_text("")
    (k / "refuse51").write_text("")
    s.start()
    s.send("game snes snes9x")
    s.wait_event("profile: game -> sched")
    s.wait(lambda: len(lines_of(s.tmp / "prio.log")) >= 12, "two priority rounds", timeout=8)
    time.sleep(0.3)
    ev = sched_events(s)
    assert "power FAIL sched: irq nosuch not found" in ev
    assert "power OK sched: background logd: 1 threads -> cpus 0-2" in ev
    assert "power FAIL sched: background logd: 1 threads refused the affinity" in ev
    assert ev.count("power FAIL sched: uclamp not supported by the kernel") == 1
    assert "power OK sched: game thread 20 affinity f -> 8 (cpus 3)" in ev
    # the game ended and some threads are gone before the `end`
    shutil.rmtree(proc / "21")
    shutil.rmtree(proc / "20")
    s.send("end")
    s.wait_event("profile: menu -> menu")
    assert "power OK sched: restored 2 settings, 1 gone" in s.events()  # irq 25, task 50; 20 gone
    assert s.proc.poll() is None


def test_a_restarted_service_puts_back_what_a_crashed_one_left(tmp_path, services):
    s = services(tmp_path, conf=SCHED_PROFILES)
    proc, k, _ = sched_setup(s)
    (proc / "irq/25/smp_affinity_list").write_text("0-2\n")
    (s.run / "powersched.saved").write_text("irq 25 0-3\n")
    s.start()
    s.wait_event("sched: restored 1 settings, 0 gone")
    assert (proc / "irq/25/smp_affinity_list").read_text().strip() == "0-3"
    assert not (s.run / "powersched.saved").exists()


RT_PROFILES = PROFILES + "profile light min=816000 rt_min=0\nprofile half min=816000 rt_min=512\nclass snes light\nclass psx half\n"


def rt_setup(s: Service, value="1024\n"):
    proc, _, _ = sched_setup(s)
    f = proc / "sys/kernel/sched_util_clamp_min_rt_default"
    f.parent.mkdir(parents=True)
    if value is not None:
        f.write_text(value)
    return f


def test_the_clock_of_real_time_threads_is_of_the_system_and_goes_back(tmp_path, services):
    """emulator-code-tuning 7.17: one value for the whole kernel, changed only during the game."""
    s = services(tmp_path, conf=RT_PROFILES)
    f = rt_setup(s)
    s.start()
    s.send("game snes snes9x")
    s.wait_event("profile: game -> light")
    assert f.read_text().strip() == "0"
    assert (s.run / "powersched.saved").read_text() == "rt min 1024\n"
    # a game right after a game: the kernel's value first, then the new one, and the saved one is still the kernel's
    s.send("game psx pcsx_rearmed")
    s.wait_event("profile: game -> half")
    assert f.read_text().strip() == "512"
    assert (s.run / "powersched.saved").read_text() == "rt min 1024\n"
    s.send("suspend")
    s.wait_event("profile: game -> suspend")
    assert f.read_text().strip() == "1024"
    s.send("resume")
    s.wait_event("profile: suspend -> half")
    assert f.read_text().strip() == "512"
    s.send("end")
    s.wait_event("profile: menu -> menu")
    assert f.read_text().strip() == "1024" and not (s.run / "powersched.saved").exists()
    assert sched_events(s) == ["power OK sched: rt_min 1024 -> 0", "power OK sched: restored 1 settings, 0 gone",
                               "power OK sched: rt_min 1024 -> 512", "power OK sched: restored 1 settings, 0 gone",
                               "power OK sched: rt_min 1024 -> 512", "power OK sched: restored 1 settings, 0 gone"]
    # a system without the key keeps the kernel's
    s.send("game nes fceumm")
    s.wait_event("profile: game -> game")
    assert f.read_text().strip() == "1024" and len(sched_events(s)) == 6


def test_a_killed_service_does_not_leave_the_value_of_the_game(tmp_path, services):
    s = services(tmp_path, conf=RT_PROFILES)
    f = rt_setup(s)
    s.start()
    s.send("game snes snes9x")
    s.wait_event("profile: game -> light")
    s.proc.kill()
    s.proc.wait()
    assert f.read_text().strip() == "0"
    (s.run / "power.scenario").unlink(missing_ok=True)      # nobody says what was open: the boot profile
    s.start()
    s.wait_event("sched: restored 1 settings, 0 gone")
    assert f.read_text().strip() == "1024" and not (s.run / "powersched.saved").exists()


def test_a_value_kept_wrong_goes_back_to_the_kernels(tmp_path, services):
    """The first version of the key kept 1024 as 1 and wrote 1 after the game (R36S, 2026-12-31)."""
    s = services(tmp_path, conf=RT_PROFILES)
    f = rt_setup(s, "1\n")                    # what it left in the kernel
    s.start()
    s.send("game snes snes9x")
    s.wait_event("profile: game -> light")
    assert f.read_text().strip() == "0" and (s.run / "powersched.saved").read_text() == "rt min 1024\n"
    s.send("end")
    s.wait_event("profile: menu -> menu")
    assert f.read_text().strip() == "1024"
    # and what it kept, when the service dies in the game and a new one starts
    for n, (kept, back) in enumerate((("rt min 1", "1024"), ("rt min", "1024"), ("rt min x", "1024"), ("rt min 4096", "1024"),
                                      ("rt min 99999999999999999999", "1024"), ("rt min 0", "0"), ("rt min 300", "300")), 2):
        s.proc.kill()
        s.proc.wait()
        f.write_text("512\n")
        (s.run / "powersched.saved").write_text(kept + "\n")
        s.start()
        s.wait_event("sched: restored 1 settings, 0 gone", count=n)
        assert f.read_text().strip() == back, kept
    assert not any("FAIL" in e for e in s.events()), s.events()


def test_r36s_conf_asks_less_clock_only_where_it_was_measured(tmp_path, services):
    s = services(tmp_path, conf=R36S_CONF.read_text(), board="r36s", card="performance_system saturn off\n")
    f = rt_setup(s)
    su = s.sys / "devices/system/cpu/cpufreq/schedutil"
    su.mkdir(parents=True)
    (su / "rate_limit_us").write_text("160\n")
    oc_tables(s, "r36s")
    s.start()
    for n, (system, profile, value) in enumerate((("psx", "game", "512"), ("gba", "light", "0"), ("snes", "light", "0"), ("saturn", "full", "1024"),
                                                  ("n64", "heavy", "1024"), ("psp", "heavy", "1024"), ("sega32x", "game", "512")), 1):
        s.send(f"game {system} core")
        s.wait(lambda n=n: sum("profile: game ->" in e for e in s.events()) == n, f"game {n}")
        assert [e for e in s.events() if "profile: game ->" in e][-1].split(" -> ")[1].split()[0] == profile
        assert f.read_text().strip() == value, system
    assert not any("FAIL" in e for e in s.events()), s.events()


def test_a_match_does_not_keep_the_value_of_the_game(tmp_path, services):
    s = services(tmp_path, conf=R36S_CONF.read_text(), board="r36s")
    f = rt_setup(s)
    oc_tables(s, "r36s")
    s.start()
    s.send("game gba gpsp")
    s.wait_event("(performance global off)")
    assert f.read_text().strip() == "0"
    s.send("match on")
    s.wait_event("(performance match on)")
    assert f.read_text().strip() == "1024" and s.sysfs(f"{CF}/scaling_governor") == "performance"
    assert not (s.run / "powersched.saved").exists()
    s.send("match off")
    s.wait_event("(performance global off)", count=2)
    assert f.read_text().strip() == "0" and s.sysfs(f"{CF}/scaling_governor") == "schedutil"


def test_a_kernel_without_the_value_only_logs(tmp_path, services):
    s = services(tmp_path, conf=RT_PROFILES)
    f = rt_setup(s, None)
    s.start()
    s.send("game snes snes9x")
    s.wait_event("profile: game -> light")
    assert sched_events(s) == ["power FAIL sched: rt_min not supported by the kernel"]
    assert not f.exists() and not (s.run / "powersched.saved").exists()


def test_service_is_in_the_boot_runlevel_and_supervised():
    assert "add lume-power boot" in CONFIGURE_SH.read_text()
    text = INIT.read_text()
    assert text.startswith("#!/sbin/openrc-run")
    assert 'command="/usr/bin/lume-power"' in text and 'command_args="run"' in text
    assert 'supervisor="supervise-daemon"' in text
    assert os.access(SERVICE, os.X_OK) and os.access(INIT, os.X_OK)


# --- charge protection (battery-tracking 6.3, D6-D10, P-125) -----------------------------------

FULL_UAH = 3000000


def rk817(s: Service, online=1, pct=66, status="Charging"):
    """the R36S battery in place of the AXP: the counter and the cap (no pause: its "charger
    enable" bit powered the R36S off, battery-tracking 6.1, so the kernel has no
    charge_behaviour)"""
    for d in ("axp20x-battery", "axp20x-usb"):
        shutil.rmtree(s.sys / "class/power_supply" / d)
    bat = s.sys / "class/power_supply/rk817-battery"
    bat.mkdir()
    for k, v in {"type": "Battery", "capacity": pct, "status": status, "charge_full": FULL_UAH,
                 "constant_charge_voltage_max": 4200000}.items():
        (bat / k).write_text(f"{v}\n")
    chg = s.sys / "class/power_supply/rk817-charger"
    chg.mkdir()
    (chg / "type").write_text("USB\n")
    (chg / "online").write_text(f"{online}\n")
    rk817_level(s, pct, status)
    return bat


def rk817_level(s: Service, pct, status="Charging"):
    bat = s.sys / "class/power_supply/rk817-battery"
    (bat / "charge_now").write_text(f"{FULL_UAH * pct // 100}\n")
    (bat / "status").write_text(f"{status}\n")


def charge_events(s):
    return [e for e in s.events() if "battery:" in e]


def axp(s: Service, pct=66, status="Charging", online=1):
    """the GA36 battery: the cap (voltage_max) and the pause (status) of the mainline driver"""
    (s.sys / "class/power_supply/axp20x-battery/voltage_max").write_text("4200000\n")
    (s.sys / "class/power_supply/axp20x-usb/online").write_text(f"{online}\n")
    s.set_battery(pct, status)


def test_charge_cap_at_start_and_pause_with_hysteresis(tmp_path, services):
    s = services(tmp_path, conf=PROFILES, tick=1)
    axp(s)
    s.start()
    s.wait_event("battery: charge cap 4100 mV")
    assert "class/power_supply/axp20x-battery/voltage_max 4100000" in s.writes()
    assert "charge default limit=80 cap=on" in s.state()
    s.set_battery(80, "Charging")
    s.wait_event("battery: charge paused at 80%")
    assert "class/power_supply/axp20x-battery/status Not charging" in s.writes()
    s.set_battery(76, "Not charging")
    time.sleep(2.5)
    assert not any("resumed" in e for e in s.events())
    s.set_battery(74, "Not charging")
    s.wait_event("battery: charge resumed at 74%")
    assert s.writes()[-1] == "class/power_supply/axp20x-battery/status Charging"
    assert sum("paused" in e for e in s.events()) == 1
    assert sum("cap" in e for e in s.events()) == 1  # the cap is written once


def test_the_rk817_gets_the_cap_and_never_a_pause(tmp_path, services):
    # battery-tracking 6.1 (R36S, 2026-12-14): clearing the RK817's "charger enable" bit on
    # the charger powered the console off; the R36S has the cap only, at any level
    s = services(tmp_path, conf=PROFILES, tick=1)
    bat = rk817(s, pct=95)
    (bat / "charge_behaviour").write_text("[auto] inhibit-charge\n")  # even if a kernel had it
    s.start()
    s.wait_event("battery: charge cap 4100 mV")
    time.sleep(2.5)
    assert not any("paused" in e for e in s.events())
    assert not any("charge_behaviour" in w for w in s.writes())
    # the Energy screen hides "Stop charging at" here (battery-tracking 6.5)
    assert "charge_pause off" in s.state()


def test_the_axp_publishes_that_it_can_pause(tmp_path, services):
    s = services(tmp_path, conf=PROFILES, tick=1)
    axp(s)
    s.start()
    s.wait_event("battery: charge cap 4100 mV")
    assert "charge_pause on" in s.state()


def test_no_pause_without_a_charger_and_the_cap_still_goes(tmp_path, services):
    s = services(tmp_path, conf=PROFILES, tick=1)
    axp(s, pct=90, status="Discharging", online=0)
    s.start()
    s.wait_event("battery: charge cap 4100 mV")
    time.sleep(2.5)
    assert not any("paused" in e for e in s.events())
    assert not any(w.startswith("class/power_supply/axp20x-battery/status") for w in s.writes())


def test_unplugged_while_paused_resumes(tmp_path, services):
    s = services(tmp_path, conf=PROFILES, tick=1)
    axp(s, pct=85)
    s.start()
    s.wait_event("battery: charge paused at 85%")
    (s.sys / "class/power_supply/axp20x-usb/online").write_text("0\n")
    s.set_battery(84, "Discharging")
    s.wait_event("battery: charge resumed at 84%")


def test_a_wrong_clock_never_makes_the_calibration_due(tmp_path, services):
    # 6.1 (R36S, 2026-12-14): the battery disconnect left the clock in 2017; a record made
    # then made the calibration "due" (3418 days) once the time came back
    s = services(tmp_path, conf=PROFILES, tick=1)
    rk817(s, pct=50)
    st = s.card_dir / "system/lume/charge.state"
    st.parent.mkdir(parents=True)
    st.write_text("full 1501923856\nin_uah 0\n")  # a record of a clock in 2017
    s.start()
    s.wait_event("battery: calibration count started again (the clock changed)")
    time.sleep(1.5)
    assert not any("calibration (" in e for e in s.events())
    assert abs(int(st.read_text().split()[1]) - time.time()) < 30
    # and a clock not set yet makes no record at all
    t = tmp_path / "noclock"
    t.mkdir()
    s2 = services(t, conf=PROFILES, tick=1)
    s2.env["PW_CLOCK_MIN"] = str(int(time.time()) + 10 * 86400)  # "now" is before it
    rk817(s2, pct=50)
    s2.start()
    s2.wait_event("battery: charge cap 4100 mV")
    time.sleep(1.5)
    assert not (s2.card_dir / "system/lume/charge.state").exists()
    assert not any("calibration" in e for e in s2.events())


def test_the_calibration_record_is_one_per_console(tmp_path, services):
    # the card moves between the consoles: the R36S keeps its own record
    s = services(tmp_path, conf=PROFILES, board="r36s", tick=1)
    del s.env["PW_CHG_STATE"]
    rk817(s, pct=50)
    s.start()
    s.wait_event("battery: charge cap 4100 mV")
    assert s.env.get("PW_CHG_STATE") is None
    text = SERVICE.read_text()
    assert "charge-${PW_CONSOLE:-unknown}.state" in text


def test_full_charge_for_calibration_when_due_and_back_to_the_cap(tmp_path, services):
    s = services(tmp_path, conf=PROFILES, tick=1)
    rk817(s, pct=85)
    st = s.card_dir / "system/lume/charge.state"
    st.parent.mkdir(parents=True)
    st.write_text(f"full {int(time.time()) - 15 * 86400}\nin_uah 0\n")
    s.start()
    s.wait_event("battery: full charge for calibration (15 days, 0 cycles)")
    s.wait_event("battery: charge cap 4200 mV")
    time.sleep(1.5)
    assert not any("paused" in e for e in s.events())  # no pause in the calibration charge
    rk817_level(s, 100, "Full")
    s.wait_event("battery: full charge for calibration done")
    s.wait_event("battery: charge cap 4100 mV")
    # the time of the full charge is on the card
    full = int(st.read_text().split()[1])
    assert abs(full - time.time()) < 30
    # back to the protection: the cap only on the RK817, never a pause
    time.sleep(1.5)
    assert not any("paused" in e for e in s.events())


def test_cycles_of_charge_put_in_make_the_calibration_due(tmp_path, services):
    s = services(tmp_path, conf=PROFILES, tick=1)
    rk817(s, pct=50)
    st = s.card_dir / "system/lume/charge.state"
    st.parent.mkdir(parents=True)
    st.write_text(f"full {int(time.time())}\nin_uah {14 * FULL_UAH + FULL_UAH // 2}\n")
    s.start()
    s.wait_event("battery: charge cap 4100 mV")
    # half a cycle more while charging: 15 cycles
    for pct in (60, 70, 80, 90, 100):
        rk817_level(s, pct)
        time.sleep(1.2)
        if any("calibration (" in e for e in s.events()):
            break
    s.wait_event("battery: full charge for calibration (0 days, 15 cycles)")
    assert int(st.read_text().split()[3]) >= 15 * FULL_UAH  # saved on the card


def test_the_count_starts_on_a_card_without_a_record(tmp_path, services):
    s = services(tmp_path, conf=PROFILES, tick=1)
    rk817(s, pct=50)
    s.start()
    s.wait_event("battery: charge cap 4100 mV")
    st = s.card_dir / "system/lume/charge.state"
    s.wait(st.exists, "charge.state")
    assert st.read_text().split()[2:] == ["in_uah", "0"]
    assert not any("calibration" in e for e in s.events())


def test_protection_switched_off_on_the_card(tmp_path, services):
    s = services(tmp_path, conf=PROFILES, card="charge limit=100 cap=off\n", tick=1)
    rk817(s, pct=95)
    s.start()
    s.wait_event("battery: charge cap 4200 mV")
    assert "charge card limit=100 cap=off" in s.state()
    time.sleep(2.5)
    assert not any("paused" in e or "calibration" in e for e in s.events())


def test_a_limit_from_the_card_and_an_invalid_one_refused(tmp_path, services):
    s = services(tmp_path, conf=PROFILES, card="charge limit=90\n", tick=1)
    axp(s, pct=85)
    s.start()
    s.wait_event("battery: charge cap 4100 mV")
    time.sleep(1.5)
    assert not any("paused" in e for e in s.events())
    s.set_battery(90, "Charging")
    s.wait_event("battery: charge paused at 90%")
    for bad in ("charge limit=40", "charge limit=080", "charge cap=yes", "charge turbo=1"):
        t = tmp_path / bad.replace(" ", "_").replace("=", "-")
        t.mkdir()
        s2 = services(t, conf=PROFILES, card=bad + "\n")
        rk817(s2, online=0)
        s2.start()
        s2.wait_event("card: rejected charge -: charge needs [limit=<50..100>] [cap=on|off]")
        assert "charge default limit=80 cap=on" in s2.state()


# --- overclock mode (overclock-and-factory-settings 2.1, D2) -------------------------------------


def test_overclock_defaults_to_off_and_publishes_the_points_of_the_console(tmp_path, services):
    s = services(tmp_path, conf=PROFILES).start()
    st = s.state()
    assert "overclock default off" in st
    assert "overclock_points cpu=1344000" in st
    r = services(tmp_path / "r", conf=PROFILES, board="r36s").start()
    assert "overclock default off" in r.state()
    assert "overclock_points gpu=520000000" in r.state()


def test_overclock_from_the_card_and_after_a_reload(tmp_path, services):
    s = services(tmp_path, conf=PROFILES, card="overclock on\n").start()
    assert "overclock card on" in s.state()
    assert "overclock default off" not in s.state()
    s.card.write_text("overclock off\n")
    s.send("reload")
    s.wait(lambda: "overclock card off" in s.state(), "overclock off after reload")


def test_an_invalid_overclock_is_refused_and_the_image_value_stays(tmp_path, services):
    for bad in ("overclock", "overclock yes", "overclock on off"):
        t = tmp_path / bad.replace(" ", "_")
        t.mkdir()
        s = services(t, conf=PROFILES + "overclock off\n", card=bad + "\n")
        s.start()
        s.wait_event("card: rejected overclock -: overclock needs on|off")
        assert "overclock image off" in s.state()


# --- overclock mode: the mainline ceiling (overclock-and-factory-settings 2.4, D1, D2) --------------

CUT = "needs overclock mode, capped at"


def test_the_mainline_ceiling_is_the_first_write_at_start(tmp_path, services):
    # GA36: the kernel default ceiling is the factory 1344 MHz; the boot profile comes after
    s = services(tmp_path / "g", conf=PROFILES, card="overclock on\n")
    oc_tables(s)
    s.start()
    s.wait_event("profile: boot -> boot")
    assert s.writes() == [f"{CF}/scaling_max_freq 1200000", f"{CF}/scaling_governor performance"]
    assert s.sysfs(f"{CF}/scaling_max_freq") == "1200000"   # the mode on: boot is no game
    # R36S: the GPU devfreq ceiling at 480 MHz (no CPU overclock point), then the boot profile
    r = services(tmp_path / "r", conf=BATTERY_CONF, board="r36s")
    oc_tables(r, "r36s")
    r.start()
    r.wait_event("profile: boot -> boot")
    assert r.writes() == [f"{R36S_GPU}/max_freq 480000000", f"{CF}/scaling_governor performance"]
    assert not any("min_freq" in w for w in r.writes())
    # a console whose table has no overclock point: nothing written
    n = services(tmp_path / "n", conf="profile game\n")
    n.start()
    n.wait_event("profile: boot -> default")
    assert n.writes() == []


def test_mode_off_cuts_a_profile_point_with_one_event_in_every_scenario(tmp_path, services):
    card = ("profile oc min=1008000 max=1344000\nclass snes oc\n"
            "profile menu governor=schedutil max=1344000\n")
    s = services(tmp_path, conf=PROFILES, card=card)
    oc_tables(s)
    s.start()
    s.send("menu")
    s.wait_event(f"profile menu: max=1344000 {CUT} 1200000")
    s.wait_event("profile: menu -> menu")
    assert s.sysfs(f"{CF}/scaling_max_freq") == "1200000"
    s.send("game snes snes9x")
    s.wait_event(f"profile oc: max=1344000 {CUT} 1200000")
    s.wait_event("profile: game -> oc")
    assert s.sysfs(f"{CF}/scaling_max_freq") == "1200000"
    assert s.sysfs(f"{CF}/scaling_min_freq") == "1008000"
    # a profile without a max (the kernel default, 1344 MHz) is cut without an event
    s.send("end")
    s.send("game nes fceumm")
    s.wait_event("profile: game -> game")
    assert s.sysfs(f"{CF}/scaling_max_freq") == "1200000"
    assert sum(CUT in e for e in s.events()) == 3       # menu, oc, menu again: one each
    assert not any("1344000" in w for w in s.writes())


def test_mode_on_reaches_the_factory_point_in_games_only(tmp_path, services):
    # the factory performance mode of the N64 (the user, 2026-12-21) is turned off on the card,
    # so this test sees the overclock alone
    s = services(tmp_path, conf=GA36_CONF.read_text(),
                 card="overclock on\nperformance_system n64 off\n")
    oc_tables(s)
    prio_setup(s)
    args = fake_controller(s)
    s.start()
    s.send("menu")
    s.wait_event("profile: menu -> menu")
    assert s.sysfs(f"{CF}/scaling_max_freq") == "1200000"
    s.send("game n64 parallel_n64_lume")
    s.wait_event("profile: game -> heavy")
    assert s.sysfs(f"{CF}/scaling_max_freq") == "1344000"
    assert s.sysfs(f"{CF}/scaling_min_freq") == "1008000"
    s.wait(lambda: lines_of(args), "controller started")
    a = lines_of(args)[0].split()
    assert a[a.index("--max") + 1] == "1344000"         # the controller may go there
    s.send("end")
    s.wait_event("profile: menu -> menu", count=2)
    assert s.sysfs(f"{CF}/scaling_max_freq") == "1200000"
    s.send("idle")
    s.wait_event("profile: idle -> idle")
    assert s.sysfs(f"{CF}/scaling_max_freq") == "1200000"
    assert not any(CUT in e or "FAIL" in e for e in s.events()), s.events()


def test_mode_off_the_controller_range_ends_at_the_mainline_top(tmp_path, services):
    s = services(tmp_path, conf=GA36_CONF.read_text())
    oc_tables(s)
    prio_setup(s)
    args = fake_controller(s)
    s.start()
    s.send("game nes fceumm")
    s.wait(lambda: lines_of(args), "controller started")
    a = lines_of(args)[0].split()
    assert a[a.index("--max") + 1] == "1200000"
    assert s.sysfs(f"{CF}/scaling_max_freq") == "1200000"


def test_reload_switches_the_mode_from_the_next_scenario(tmp_path, services):
    s = services(tmp_path, conf=GA36_CONF.read_text())
    oc_tables(s)
    prio_setup(s)
    fake_controller(s)
    s.start()
    mx = lambda: s.sysfs(f"{CF}/scaling_max_freq")  # noqa: E731
    s.send("game nes fceumm")
    s.wait_event("profile: game -> game")
    assert mx() == "1200000"
    # on during a game: the game keeps its ceiling, the next one gets the factory point
    s.card.write_text("overclock on\n")
    s.send("reload")
    s.wait(lambda: "overclock card on" in s.state(), "mode on")
    assert mx() == "1200000"
    s.send("end")
    s.wait_event("profile: menu -> menu")
    assert mx() == "1200000"                            # the launcher never gets it
    s.send("game nes fceumm")
    s.wait_event("profile: game -> game", count=2)
    assert mx() == "1344000"
    # off during a game: the mainline ceiling back at the game end, and in the next game
    s.card.write_text("overclock off\n")
    s.send("reload")
    s.wait(lambda: "overclock card off" in s.state(), "mode off")
    assert mx() == "1344000"
    s.send("end")
    s.wait_event("profile: menu -> menu", count=2)
    assert mx() == "1200000"
    s.send("game nes fceumm")
    s.wait_event("profile: game -> game", count=3)
    assert mx() == "1200000"


# --- overclock per game (overclock-and-factory-settings 6.3, D7) ---------------------------------

KEY_A = "0123456789abcdef"
KEY_B = "fedcba9876543210"


def oc_game_service(tmp_path, services, card):
    s = services(tmp_path, conf=GA36_CONF.read_text(), card=card)
    oc_tables(s)
    prio_setup(s)
    fake_controller(s)
    return s.start()


def test_game_line_on_wins_over_global_off(tmp_path, services):
    s = oc_game_service(tmp_path, services, f"overclock off\noverclock_game {KEY_A} on\n")
    mx = lambda: s.sysfs(f"{CF}/scaling_max_freq")  # noqa: E731
    s.send("menu")
    s.wait_event("profile: menu -> menu")
    assert not any("(overclock" in e for e in s.events())    # no word outside a game
    s.send(f"game nes fceumm {KEY_A}")
    s.wait_event("profile: game -> game (overclock game on)")
    assert mx() == "1344000"
    s.send("end")
    s.wait_event("profile: menu -> menu", count=2)
    assert mx() == "1200000"                            # the launcher keeps the mainline top
    assert not any(CUT in e or "FAIL" in e for e in s.events()), s.events()


def test_game_line_off_wins_over_global_on(tmp_path, services):
    s = oc_game_service(tmp_path, services, f"overclock on\noverclock_game {KEY_A} off\n")
    s.send(f"game nes fceumm {KEY_A}")
    s.wait_event("profile: game -> game (overclock game off)")
    assert s.sysfs(f"{CF}/scaling_max_freq") == "1200000"


def test_game_without_a_line_or_a_key_follows_the_global(tmp_path, services):
    s = oc_game_service(tmp_path, services, f"overclock on\noverclock_game {KEY_A} off\n")
    mx = lambda: s.sysfs(f"{CF}/scaling_max_freq")  # noqa: E731
    s.send(f"game nes fceumm {KEY_B}")
    s.wait_event("profile: game -> game (overclock global on)")
    assert mx() == "1344000"
    s.send("end")
    s.send("game nes fceumm")                           # an older writer: no key at all
    s.wait_event("profile: game -> game (overclock global on)", count=2)
    assert mx() == "1344000"


def test_a_later_game_without_a_line_does_not_inherit_the_previous_one(tmp_path, services):
    s = oc_game_service(tmp_path, services, f"overclock_game {KEY_A} on\n")
    mx = lambda: s.sysfs(f"{CF}/scaling_max_freq")  # noqa: E731
    s.send(f"game nes fceumm {KEY_A}")
    s.wait_event("profile: game -> game (overclock game on)")
    assert mx() == "1344000"
    s.send("end")
    s.wait_event("profile: menu -> menu")
    s.send(f"game nes fceumm {KEY_B}")
    s.wait_event("profile: game -> game (overclock global off)")
    assert mx() == "1200000"
    # a game straight after a game (no `end`), and one without a key
    s.send(f"game nes fceumm {KEY_A}")
    s.wait_event("profile: game -> game (overclock game on)", count=2)
    s.send("game nes fceumm")
    s.wait_event("profile: game -> game (overclock global off)", count=2)
    assert mx() == "1200000"


def test_a_game_line_by_reload_counts_from_the_next_game(tmp_path, services):
    s = oc_game_service(tmp_path, services, "overclock off\n")
    mx = lambda: s.sysfs(f"{CF}/scaling_max_freq")  # noqa: E731
    s.send(f"game nes fceumm {KEY_A}")
    s.wait_event("profile: game -> game (overclock global off)")
    s.card.write_text(f"overclock off\noverclock_game {KEY_A} on\n")
    s.send("reload")
    s.wait(lambda: any(KEY_A in line for line in s.state()), "game line read")
    assert mx() == "1200000"                            # the running game keeps its ceiling
    s.send("end")
    s.wait_event("profile: menu -> menu")
    assert mx() == "1200000"
    s.send(f"game nes fceumm {KEY_A}")
    s.wait_event("profile: game -> game (overclock game on)")
    assert mx() == "1344000"
    # and off again: the next game is capped
    s.card.write_text(f"overclock off\noverclock_game {KEY_A} off\n")
    s.send("reload")
    s.wait(lambda: any(f"{KEY_A} off" in line for line in s.state()), "game line off")
    s.send("end")
    s.wait_event("profile: menu -> menu", count=2)
    s.send(f"game nes fceumm {KEY_A}")
    s.wait_event("profile: game -> game (overclock game off)")
    assert mx() == "1200000"


# --- overclock by system (overclock-and-factory-settings 9.1, D10) --------------------------------

def test_the_image_of_the_ga36_turns_the_overclock_on_for_the_n64_only(tmp_path, services):
    s = oc_game_service(tmp_path, services, "")
    mx = lambda: s.sysfs(f"{CF}/scaling_max_freq")  # noqa: E731
    s.send(f"game n64 parallel_n64_lume {KEY_A}")
    s.wait_event("profile: game -> heavy (overclock system on)")
    assert mx() == "1344000"
    s.send(f"game psp ppsspp {KEY_A}")                  # off (the user, 2026-12-29)
    s.wait_event("profile: game -> heavy (overclock system off)")
    assert mx() == "1200000"
    # another heavy system and a light one follow the global line, off from the factory
    s.send(f"game nds core {KEY_A}")
    s.wait_event("profile: game -> heavy (overclock global off)")
    assert mx() == "1200000"
    s.send(f"game nes fceumm {KEY_A}")
    s.wait_event("profile: game -> game (overclock global off)")
    assert mx() == "1200000"
    s.send("end")
    s.wait_event("profile: menu -> menu")
    assert mx() == "1200000"                            # the launcher never gets it
    assert not any(CUT in e or "FAIL" in e for e in s.events()), s.events()


def test_overclock_game_wins_over_system_which_wins_over_global(tmp_path, services):
    s = oc_game_service(tmp_path, services,
                        f"overclock on\noverclock_system psp off\noverclock_game {KEY_A} on\n")
    mx = lambda: s.sysfs(f"{CF}/scaling_max_freq")  # noqa: E731
    s.send(f"game psp ppsspp {KEY_A}")
    s.wait_event("(overclock game on)")
    assert mx() == "1344000"
    s.send(f"game psp ppsspp {KEY_B}")                   # the card's system line over the image's
    s.wait_event("(overclock system off)")
    assert mx() == "1200000"
    s.send(f"game nes fceumm {KEY_B}")
    s.wait_event("(overclock global on)")
    assert mx() == "1344000"


# --- performance mode (overclock-and-factory-settings 8.3, D9) -------------------------------------

GA36_GPU = "class/devfreq/1c40000.gpu"


def perf_service(tmp_path, services, card, env=None):
    s = services(tmp_path, conf=GA36_CONF.read_text(), card=card)
    s.env.update(env or {})
    oc_tables(s)
    prio_setup(s)
    args = fake_controller(s)
    s.start()
    return s, args


def perf_clocks(s):
    """(governor, min, max) of the CPU and the GPU floor."""
    return (s.sysfs(f"{CF}/scaling_governor"), s.sysfs(f"{CF}/scaling_min_freq"),
            s.sysfs(f"{CF}/scaling_max_freq"))


def gpu_lowest(s):
    return min(int(f) for f in s.sysfs(f"{GA36_GPU}/available_frequencies").split())


def test_performance_global_pins_the_game_at_the_mainline_top_without_the_controller(tmp_path, services):
    s, args = perf_service(tmp_path, services, "performance on\n")
    assert "performance card on" in s.state()
    s.send("menu")
    s.wait_event("profile: menu -> menu")
    assert not any("(performance" in e for e in s.events())     # no word outside a game
    assert s.sysfs(f"{CF}/scaling_governor") == "schedutil"
    s.send(f"game nes fceumm {KEY_A}")
    s.wait_event("profile: game -> game (overclock global off) (performance global on)")
    # the top of the table cut to the mainline top (the overclock mode is off)
    assert perf_clocks(s) == ("performance", "1200000", "1200000")
    assert int(s.sysfs(f"{GA36_GPU}/min_freq")) == gpu_lowest(s)
    assert lines_of(args) == []                                  # no controller in the mode
    # back to the launcher: its own profile again
    s.send("end")
    s.wait_event("profile: menu -> menu", count=2)
    gov, mn, mx = perf_clocks(s)
    assert gov == "schedutil" and mx == "1200000" and mn != "1200000"
    assert not any(CUT in e or "FAIL" in e for e in s.events()), s.events()


def test_performance_off_keeps_the_profile_and_its_controller(tmp_path, services):
    s, args = perf_service(tmp_path, services, "")
    assert "performance image off" in s.state()
    s.send(f"game nes fceumm {KEY_A}")
    s.wait_event("profile: game -> game (overclock global off) (performance global off)")
    s.wait(lambda: lines_of(args) != [], "controller started")
    assert s.sysfs(f"{CF}/scaling_governor") != "performance"


def test_performance_game_wins_over_system_which_wins_over_global(tmp_path, services):
    s, _ = perf_service(tmp_path, services,
                        f"performance off\nperformance_system psp on\nperformance_game {KEY_A} off\n")
    # the game line off wins over the system line on
    s.send(f"game psp ppsspp {KEY_A}")
    s.wait_event("(performance game off)")
    assert s.sysfs(f"{CF}/scaling_governor") != "performance"
    # another psp game: the system line
    s.send(f"game psp ppsspp {KEY_B}")
    s.wait_event("(overclock system off) (performance system on)")
    assert perf_clocks(s) == ("performance", "1200000", "1200000")   # no overclock for the PSP
    # another system: the global line
    s.send(f"game nes fceumm {KEY_B}")
    s.wait_event("(performance global off)")
    assert s.sysfs(f"{CF}/scaling_governor") != "performance"
    # a game line on wins over the global off without a system line
    s.card.write_text(f"performance off\nperformance_game {KEY_B} on\n")
    s.send("reload")
    s.wait(lambda: any(f"performance_game card {KEY_B} on" in l for l in s.state()), "game line read")
    s.send(f"game nes fceumm {KEY_B}")
    s.wait_event("(performance game on)")
    assert perf_clocks(s) == ("performance", "1200000", "1200000")


def test_the_choices_of_a_card_2_game_come_in_the_message_and_never_raise(tmp_path, services):
    """second-card D19: no key and no file of that card, only the words of the contract."""
    # the console allows the overclock: the card may only turn it off
    s, _ = perf_service(tmp_path, services, "overclock on\n")
    s.send("game nes fceumm overclock=off performance=on")
    s.wait_event("(overclock game off) (performance game on)")
    assert perf_clocks(s) == ("performance", "1200000", "1200000")
    # it stays through a suspend, and is gone with the game
    s.send("suspend")
    s.wait_event("profile: game -> suspend")
    s.send("resume")
    s.wait_event("(overclock game off) (performance game on)", count=2)
    assert perf_clocks(s) == ("performance", "1200000", "1200000")
    s.send("game nes fceumm")
    s.wait_event("(overclock global on) (performance global off)")
    # the console does not allow it: no word of a card turns it on
    s.card.write_text("overclock off\n")
    s.send("reload")
    s.wait(lambda: "overclock card off" in s.state(), "overclock off read")
    bad = ("overclock=on", "overclock=on performance=1", "performance=on;id overclock=off;id",
           "overclock=$(id) *", "overclock_game on", f"overclock=on {KEY_A}")
    for n, words in enumerate(bad, 1):
        s.send(f"game nes fceumm {words}")
        s.wait_event("(overclock global off) (performance global off)", count=n)
        assert s.sysfs(f"{CF}/scaling_max_freq") == "1200000", words
    # with a key, a game of card 1, the words count for nothing
    s.send(f"game nes fceumm {KEY_A} performance=on")
    s.wait_event("(overclock global off) (performance global off)", count=len(bad) + 1)
    # the performance mode of a card stays under the ceiling of the console
    s.send("game nes fceumm performance=on")
    s.wait_event("(overclock global off) (performance game on)")
    assert perf_clocks(s) == ("performance", "1200000", "1200000")
    assert s.card.read_text() == "overclock off\n"


def test_performance_with_the_overclock_mode_goes_to_the_overclock_point(tmp_path, services):
    s, args = perf_service(tmp_path, services, "overclock on\nperformance on\n")
    s.send(f"game nes fceumm {KEY_A}")
    s.wait_event("profile: game -> game (overclock global on) (performance global on)")
    assert perf_clocks(s) == ("performance", "1344000", "1344000")
    assert lines_of(args) == []
    # a game with the overclock off by its line: the mainline top
    s.card.write_text(f"overclock on\nperformance on\noverclock_game {KEY_B} off\n")
    s.send("reload")
    s.wait(lambda: any(f"overclock_game card {KEY_B} off" in l for l in s.state()), "game line read")
    s.send(f"game nes fceumm {KEY_B}")
    s.wait_event("(overclock game off) (performance global on)")
    assert perf_clocks(s) == ("performance", "1200000", "1200000")
    s.send("end")
    s.wait_event("profile: menu -> menu")
    assert s.sysfs(f"{CF}/scaling_max_freq") == "1200000"      # the launcher never gets it
    assert not any(CUT in e or "FAIL" in e for e in s.events()), s.events()


def test_performance_by_reload_counts_from_the_next_game(tmp_path, services):
    s, _ = perf_service(tmp_path, services, "")
    s.send(f"game nes fceumm {KEY_A}")
    s.wait_event("(performance global off)")
    s.card.write_text("performance on\n")
    s.send("reload")
    s.wait(lambda: "performance card on" in s.state(), "mode on")
    assert s.sysfs(f"{CF}/scaling_governor") != "performance"   # the running game keeps its profile
    s.send("end")
    s.wait_event("profile: menu -> menu")
    s.send(f"game nes fceumm {KEY_A}")
    s.wait_event("(performance global on)")
    assert perf_clocks(s) == ("performance", "1200000", "1200000")


# --- a multiplayer match runs in the performance mode (lume-link 5.7) ------------------------------

def test_a_match_turns_the_mode_on_live_and_back_when_it_ends(tmp_path, services):
    s, args = perf_service(tmp_path, services, "")
    s.send(f"game gba gpsp_lume {KEY_A}")
    s.wait_event("(performance global off)")
    s.wait(lambda: lines_of(args) != [], "controller started")
    assert s.sysfs(f"{CF}/scaling_governor") != "performance"
    # the match begins in the running game: the mode at once, no new game message
    s.send("match on")
    s.wait_event("(performance match on)")
    assert any("match: on" in e for e in s.events())
    assert perf_clocks(s) == ("performance", "1200000", "1200000")
    assert "match on" in s.state()
    # a second `match on` changes nothing (the FIFO keeps the order: read before the off)
    s.send("match on")
    # the match ends, the game goes on: the user's setting again
    s.send("match off")
    s.wait_event("match: off")
    assert sum("(performance match on)" in e for e in s.events()) == 1
    assert sum("match: on" in e for e in s.events()) == 1
    s.wait_event("(performance global off)", count=2)
    assert s.sysfs(f"{CF}/scaling_governor") != "performance"
    assert "match on" not in s.state()
    assert not any("FAIL" in e for e in s.events()), s.events()


def test_a_loading_screen_runs_at_the_top_clock_and_gives_it_back(tmp_path, services):
    """fast-boot D12: from the launcher's choice to the game's first frame, and from the exit
    screen to the launcher's."""
    s, args = perf_service(tmp_path, services, "")
    s.send("menu")
    s.wait_event("profile: menu -> menu")
    s.send("loading on")
    s.wait_event("profile: menu -> boot")
    assert s.sysfs(f"{CF}/scaling_governor") == "performance"
    s.send(f"game gba gpsp_lume {KEY_A}")
    s.wait_event("(performance loading on)")
    assert perf_clocks(s) == ("performance", "1200000", "1200000")
    assert lines_of(args) == []                                   # the controller waits for the game
    s.send("loading off")
    s.wait_event("(performance global off)")
    s.wait(lambda: lines_of(args) != [], "controller started")
    assert s.sysfs(f"{CF}/scaling_governor") != "performance"
    # the exit screen, the end and the launcher's first frame
    s.send("loading on")
    s.wait_event("(performance loading on)", count=2)
    assert perf_clocks(s) == ("performance", "1200000", "1200000")
    s.send("end")
    s.wait_event("profile: menu -> boot", count=2)
    assert s.sysfs(f"{CF}/scaling_governor") == "performance"
    s.send("menu")
    s.wait_event("profile: menu -> menu", count=2)
    assert s.sysfs(f"{CF}/scaling_governor") != "performance"
    assert not any("FAIL" in e for e in s.events()), s.events()


def test_a_loading_screen_that_never_ends_gives_the_clock_back(tmp_path, services):
    s, _ = perf_service(tmp_path, services, "", env={"PW_LOAD_MAX": "1"})
    s.send("loading on")
    s.send(f"game gba gpsp_lume {KEY_A}")
    s.wait_event("(performance loading on)")
    s.wait_event("(performance global off)")
    assert s.sysfs(f"{CF}/scaling_governor") != "performance"


def test_a_match_with_the_mode_already_on_changes_nothing(tmp_path, services):
    s, _ = perf_service(tmp_path, services, "performance on\n")
    s.send(f"game gba gpsp_lume {KEY_A}")
    s.wait_event("(performance global on)")
    s.clear_writes()
    s.send("match on")
    s.wait_event("match: on")
    s.send("match off")
    s.wait_event("match: off")
    assert s.writes() == []                                       # no profile applied again
    assert sum("profile: game -> game" in e for e in s.events()) == 1
    assert perf_clocks(s) == ("performance", "1200000", "1200000")


def test_the_match_ends_with_the_game_and_survives_a_suspend(tmp_path, services):
    s, _ = perf_service(tmp_path, services, "")
    # told before any game: recorded only, and the next game starts without it
    s.send("match on")
    s.wait_event("match: on")
    s.send(f"game gba gpsp_lume {KEY_A}")
    s.wait_event("(performance global off)")
    s.send("match on")
    s.wait_event("(performance match on)")
    s.send("suspend")
    s.wait_event("profile: game -> suspend")
    s.send("resume")
    s.wait_event("profile: suspend -> game")
    assert any("profile: suspend -> game" in e and "(performance match on)" in e for e in s.events())
    assert perf_clocks(s) == ("performance", "1200000", "1200000")
    # the game ends without `match off` (lume-run died): the next game is alone
    s.send("end")
    s.wait_event("profile: menu -> menu")
    s.send(f"game gba gpsp_lume {KEY_A}")
    s.wait_event("(performance global off)", count=2)
    assert s.sysfs(f"{CF}/scaling_governor") != "performance"


def test_r36s_gpu_ceiling_at_520_in_a_game_with_the_mode_never_as_a_floor(tmp_path, services):
    card = ("overclock on\nprofile floor gpu_min=520000000 gpu_max_oc=520000000\nclass gba floor\n"
            "profile auto controller=auto gpu_max_oc=520000000\nclass snes auto\n")
    s = services(tmp_path, conf=BATTERY_CONF, board="r36s", card=card)
    oc_tables(s, "r36s")
    prio_setup(s)
    args = fake_controller(s)
    s.start()
    gmax = lambda: s.sysfs(f"{R36S_GPU}/max_freq")  # noqa: E731
    gmin = lambda: s.sysfs(f"{R36S_GPU}/min_freq")  # noqa: E731
    s.send("menu")
    s.wait_event("profile: menu -> menu")
    assert gmax() == "480000000"
    s.send("game psp ppsspp")                           # the image's heavy profile
    s.wait_event("profile: game -> heavy")
    assert gmax() == "520000000" and gmin() == "200000000"
    s.send("end")
    s.wait_event("profile: menu -> menu", count=2)
    assert gmax() == "480000000"
    # a GPU floor at the factory point is cut, mode or not
    s.send("game gba gpsp")
    s.wait_event("profile floor: gpu_min=520000000 is an overclock point, never a floor: "
                 "capped at 480000000")
    # the cut is logged before the profile is applied: wait for the switch, then read
    s.wait_event("profile: game -> floor")
    assert gmax() == "520000000" and gmin() == "480000000"
    s.send("end")
    s.wait_event("profile: menu -> menu", count=3)
    # the controller moves the GPU floor: its range stops at the mainline top
    s.send("game snes snes9x")
    s.wait(lambda: lines_of(args), "controller started")
    a = lines_of(args)[0].split()
    assert a[a.index("--gpu-max") + 1] == "480000000"
    assert gmax() == "520000000"
    assert not any("min_freq 520000000" in w for w in s.writes())
    # the mode off: the next game stays at 480 MHz
    s.send("end")
    s.wait_event("profile: menu -> menu", count=4)
    s.card.write_text(card.replace("overclock on", "overclock off\noverclock_system psp off"))
    s.send("reload")
    s.wait(lambda: "overclock_system card psp off" in s.state(), "mode off")
    s.send("game psp ppsspp")
    s.wait_event("profile: game -> heavy", count=2)
    assert gmax() == "480000000"
    assert not any(CUT in e for e in s.events())       # gpu_max_oc is no cut: it just waits


# --- time per step at the end of a game (overclock-and-factory-settings 2.10) ---------------


def cpu_stats(s: Service, times: dict[int, int]):
    """cpufreq stats/time_in_state: "<kHz> <time>" per step, the time in USER_HZ (10 ms)."""
    d = s.sys / CF / "stats"
    d.mkdir(exist_ok=True)
    (d / "time_in_state").write_text("".join(f"{f} {t}\n" for f, t in times.items()))


def gpu_stats(s: Service, gpu: str, times: dict[int, int], cur: int | None = None):
    """devfreq trans_stat as drivers/devfreq/devfreq.c prints it, the time in ms."""
    freqs = list(times)
    out = "     From  :   To\n           :" + "".join(f"{f:10d}" for f in freqs) + "   time(ms)\n"
    for f in freqs:
        out += ("*" if f == cur else " ") + f"{f:10d}:" + "".join(f"{1:10d}" for _ in freqs)
        out += f"{times[f]:10d}\n"
    out += f"Total transition : {len(freqs) ** 2}\n"
    (s.sys / gpu / "trans_stat").write_text(out)


def steps_events(s: Service):
    return [e for e in s.events() if "game steps:" in e]


def test_r36s_game_end_logs_the_time_at_520_mhz(tmp_path, services):
    s = services(tmp_path, conf=BATTERY_CONF, board="r36s", card="overclock on\n")
    oc_tables(s, "r36s")
    prio_setup(s)
    fake_controller(s)
    cpu_stats(s, {408000: 1000, 816000: 500, 1008000: 0})
    gpu_stats(s, R36S_GPU, {200000000: 90000, 300000000: 0, 400000000: 0, 480000000: 0,
                            520000000: 1000}, cur=200000000)
    s.start()
    s.send("menu")
    s.wait_event("profile: menu -> menu")
    s.send("game psp ppsspp")
    s.wait_event("profile: game -> heavy")
    # 12.3 s at 1008 MHz and 4.0 s at 816 MHz (10 ms units), 55.0 s at 520 MHz, 40.1 s at
    # 480 MHz and 0.04 s at 400 MHz (under a tenth: left out) on the GPU (ms)
    cpu_stats(s, {408000: 1000, 816000: 900, 1008000: 1230})
    gpu_stats(s, R36S_GPU, {200000000: 90000, 300000000: 0, 400000000: 40, 480000000: 40100,
                            520000000: 56000}, cur=520000000)
    s.send("end")
    s.wait_event("game steps:")
    s.wait_event("profile: menu -> menu", count=2)
    assert steps_events(s) == [
        "power OK game steps: cpu: 816000=4.0s 1008000=12.3s gpu: 480000000=40.1s "
        "520000000=55.0s oc=on"]
    # the line comes before the menu profile event
    ev = s.events()
    assert ev.index("power OK profile: menu -> menu", ev.index(steps_events(s)[0])) > 0
    # menu, launcher and idle scenarios log nothing
    s.send("idle")
    s.wait_event("profile: idle -> idle")
    s.send("menu")
    s.wait_event("profile: menu -> menu", count=3)
    assert len(steps_events(s)) == 1


def test_ga36_game_steps_at_1344_mhz_and_a_game_after_a_game(tmp_path, services):
    s = services(tmp_path, conf=GA36_CONF.read_text(), card="overclock on\n")
    oc_tables(s)
    prio_setup(s)
    fake_controller(s)
    cpu_stats(s, {f: 0 for f in map(int, GA36_OC_FREQS.split())})
    gpu_stats(s, "class/devfreq/1c40000.gpu", {144000000: 0, 240000000: 0, 384000000: 0})
    s.start()
    s.send("game n64 parallel_n64_lume")
    s.wait_event("profile: game -> heavy")
    cpu_stats(s, {**{f: 0 for f in map(int, GA36_OC_FREQS.split())}, 1344000: 3000,
                  1200000: 25})
    gpu_stats(s, "class/devfreq/1c40000.gpu", {144000000: 0, 240000000: 0, 384000000: 7949})
    # a second game without `end`: the first one ends there
    s.send("game nes fceumm")
    s.wait_event("game steps:")
    s.wait_event("profile: game -> game")
    assert steps_events(s) == [
        "power OK game steps: cpu: 1200000=0.3s 1344000=30.0s gpu: 384000000=7.9s oc=on"]
    # suspend ends the second game too; nothing changed since: no line
    s.send("suspend")
    s.wait_event("profile: game -> suspend")
    assert len(steps_events(s)) == 1
    # the resume starts another stretch, ended by `end`
    s.send("resume")
    s.wait_event("profile: suspend -> game")
    cpu_stats(s, {**{f: 0 for f in map(int, GA36_OC_FREQS.split())}, 1344000: 3000,
                  1200000: 25, 1008000: 150})
    s.send("end")
    s.wait_event("game steps:", count=2)
    assert steps_events(s)[1] == "power OK game steps: cpu: 1008000=1.5s oc=on"


def test_game_steps_without_the_stats_files(tmp_path, services):
    # only the GPU file: the CPU half is left out
    s = services(tmp_path, conf=GA36_CONF.read_text())
    oc_tables(s)
    prio_setup(s)
    fake_controller(s)
    gpu_stats(s, "class/devfreq/1c40000.gpu", {144000000: 100, 240000000: 0, 384000000: 0})
    s.start()
    s.send("game nes fceumm")
    s.wait_event("profile: game -> game")
    gpu_stats(s, "class/devfreq/1c40000.gpu", {144000000: 2100, 240000000: 0, 384000000: 0})
    s.send("end")
    s.wait_event("game steps:")
    assert steps_events(s) == ["power OK game steps: gpu: 144000000=2.0s oc=off"]
    # neither file: no line at all
    (s.sys / "class/devfreq/1c40000.gpu/trans_stat").unlink()
    s.send("game nes fceumm")
    s.wait_event("profile: game -> game", count=2)
    s.send("end")
    s.wait_event("profile: menu -> menu", count=2)
    assert len(steps_events(s)) == 1
    assert not any("FAIL" in e for e in s.events()), s.events()


def test_ga36_axp_controls(tmp_path, services):
    s = services(tmp_path, conf=PROFILES, tick=1)
    bat = s.sys / "class/power_supply/axp20x-battery"
    (bat / "voltage_max").write_text("4200000\n")
    (s.sys / "class/power_supply/axp20x-usb/online").write_text("1\n")
    s.set_battery(80, "Charging")
    s.start()
    s.wait_event("battery: charge cap 4100 mV")
    s.wait_event("battery: charge paused at 80%")
    assert "class/power_supply/axp20x-battery/voltage_max 4100000" in s.writes()
    assert "class/power_supply/axp20x-battery/status Not charging" in s.writes()
    s.set_battery(70, "Not charging")
    s.wait_event("battery: charge resumed at 70%")
    assert s.writes()[-1] == "class/power_supply/axp20x-battery/status Charging"


def test_a_control_the_driver_refuses_is_dropped_with_one_event(tmp_path, services):
    s = services(tmp_path, conf=PROFILES, tick=1)
    bat = rk817(s, pct=50)
    cap = bat / "constant_charge_voltage_max"
    cap.unlink()
    cap.mkdir()  # a write fails, as on a kernel without the patch
    s.start()
    s.wait_event("battery: charge cap not supported (class/power_supply/rk817-battery/constant_charge_voltage_max)")
    time.sleep(2.5)
    assert sum("not supported" in e for e in s.events()) == 1


def test_a_console_without_the_controls_gets_no_charge_writes(tmp_path, services):
    # the default fake console: an AXP battery without voltage_max and no charger online
    s = services(tmp_path, conf=PROFILES, tick=1).start()
    time.sleep(2.5)
    assert not charge_events(s)
    assert not any("power_supply" in w for w in s.writes())
