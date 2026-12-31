"""lume-logd, the sampling loop of the diagnostic logs in C (openspec game-governor 1.2, D8).

Built with the host compiler and run against a fake /proc (uptime, stat, meminfo) and /sys
(thermal zone, cpufreq policy, battery, OTG port), a fake RetroArch network command (UDP),
a fake shell logd (LOGD_CMD, records the flush/snapshot/kick calls) and real processes named
retroarch, lume-run... (copies of `sleep`). LOGD_SAMPLES and LOGD_NOWAIT run N samples back
to back. The expected lines are the ones tests/logs/test_logs.sh freezes for the shell loop,
so the card format does not change (docs/LOGS.md).
"""

import hashlib
import os
import re
import shutil
import signal
import socket
import subprocess
import tempfile
import threading
import time
from pathlib import Path

import pytest

from lume_tool.paths import REPO_ROOT

APORT = REPO_ROOT / "aports/lume-logd"
SOURCE = APORT / "logd.c"
CC = shutil.which("cc") or shutil.which("gcc")
SLEEP = shutil.which("sleep")


@pytest.fixture(scope="module")
def exe(tmp_path_factory):
    if CC is None:
        pytest.skip("no C compiler")
    out = tmp_path_factory.mktemp("lume-logd") / "lume-logd"
    r = subprocess.run([CC, "-Wall", "-Wextra", "-Werror", "-O2", "-o", str(out), str(SOURCE)],
                       capture_output=True, text=True)
    assert r.returncode == 0, r.stderr
    return out


class RA(threading.Thread):
    """Fake RetroArch network command: answers GET_STATUS from a list of (reply, uptime of
    the next sample); the last entry repeats. reply None = no answer."""

    def __init__(self, world, script):
        super().__init__(daemon=True)
        self.world, self.script, self.i = world, script, 0
        self.sock = socket.socket(socket.AF_INET, socket.SOCK_DGRAM)
        self.sock.bind(("127.0.0.1", 0))
        self.port = self.sock.getsockname()[1]
        self.sock.settimeout(0.2)
        self.running = True

    def run(self):
        while self.running:
            try:
                msg, addr = self.sock.recvfrom(1024)
            except socket.timeout:
                continue
            if msg != b"GET_STATUS":
                continue
            entry = self.script[min(self.i, len(self.script) - 1)]
            reply, next_up = entry[0], entry[1]
            self.i += 1
            if next_up is not None:
                self.world.uptime(next_up)
            # an optional action for the next sample (battery-tracking: the gauge drops)
            if len(entry) > 2 and entry[2] is not None:
                entry[2]()
            if reply is not None:
                self.sock.sendto(reply.encode(), addr)

    def stop(self):
        self.running = False
        self.join(1)
        self.sock.close()


class World:
    def __init__(self, tmp: Path):
        self.tmp = tmp
        self.proc = tmp / "proc"
        self.sys = tmp / "sys"
        self.ram = tmp / "ram"
        for d in (self.proc, self.ram):
            d.mkdir(parents=True)
        self.uptime(100.50)
        (self.proc / "stat").write_text(
            "cpu  150 0 150 1600 100 0 0 0 0 0\ncpu0 100 0 100 700 100 0 0 0 0 0\n"
            "cpu1 50 0 50 900 0 0 0 0 0 0\nintr 1 2 3\n")
        (self.proc / "meminfo").write_text(
            "MemTotal:         500000 kB\nMemFree:          100000 kB\nMemAvailable:     204800 kB\n"
            "SwapTotal:        102400 kB\nSwapFree:          51200 kB\n")
        z = self.sys / "class/thermal/thermal_zone0"
        z.mkdir(parents=True)
        (z / "temp").write_text("45678\n")
        (z / "type").write_text("cpu-thermal\n")
        (z / "trip_point_0_type").write_text("passive\n")
        (z / "trip_point_0_temp").write_text("70000\n")
        self.zone = z
        p = self.sys / "devices/system/cpu/cpufreq/policy0"
        p.mkdir(parents=True)
        (p / "scaling_cur_freq").write_text("1008000\n")
        b = self.sys / "class/power_supply/axp20x-battery"
        b.mkdir(parents=True)
        for k, v in {"type": "Battery", "capacity": "9", "voltage_now": "3700000",
                     "current_now": "-250000", "status": "Discharging"}.items():
            (b / k).write_text(v + "\n")
        self.bat = b
        self.conf = tmp / "logs.conf"
        self.conf.write_text("interval=5\nflush=60\n")
        self.frontend_log = tmp / "frontend.log"
        self.frontend_log.write_text("")
        self.interrupts = tmp / "interrupts"
        self.interrupts.write_text("")
        self.kmsg = tmp / "kmsg"
        self.kmsg.write_text("")
        self.calls = tmp / "calls"
        self.fake_logd = tmp / "fake-logd"
        self.fake_logd.write_text(
            f'#!/bin/sh\necho "$*" >> "{self.calls}"\n'
            'case "$1" in kick) exit "${FAKE_KICK:-2}" ;; esac\nexit 0\n')
        self.fake_logd.chmod(0o755)
        self.dri = tmp / "dri"
        self.dri.mkdir()
        (self.ram / "boot-n").write_text("7\n")
        self.procs = []
        self.scan = tmp / "scan"
        self.scan.mkdir()
        self.ra = None
        self.env = {
            "PATH": os.environ["PATH"], "PID_SCAN_DIR": str(self.scan),
            "PROC_ROOT": str(self.proc), "SYS_ROOT": str(self.sys), "LOGS_RAM": str(self.ram),
            "LOGS_CONF": str(self.conf), "LUME_STATUS": str(tmp / "lume-status"),
            "FRONTEND_LOG": str(self.frontend_log), "INTERRUPTS_FILE": str(self.interrupts),
            "IRQ_SYS": str(tmp / "no-irq"), "DRI_DIR": str(self.dri),
            "ASOUND_DIR": str(tmp / "asound"), "GPU_DEVFREQ_DIR": str(tmp / "devfreq"),
            "KMSG_DEV": str(self.kmsg), "LOGD_CMD": str(self.fake_logd),
            "LUME_FRONTENDS": f"/no-such-frontends-{os.getpid()}/", "LOGD_NOWAIT": "1",
            "RA_PORT": "9", "TZ": "UTC0", "POWERCTL_STATE": str(tmp / "powerctl.state"),
        }
        self.powerctl_state = tmp / "powerctl.state"

    def uptime(self, v):
        (self.proc / "uptime").write_text(f"{v:.2f} 10.00\n")

    def spawn(self, name, *args):
        """a real process whose comm is <name> (a copy of sleep)"""
        b = self.tmp / "bin" / name
        b.parent.mkdir(exist_ok=True)
        if not b.exists():
            shutil.copy(SLEEP, b)
        p = subprocess.Popen([str(b), *(args or ("1000",))])
        self.procs.append(p)
        # the only pids logd may look at (PID_SCAN_DIR): a retroarch or lume-run of the machine
        # running the tests is none of its business
        (self.scan / str(p.pid)).symlink_to(f"/proc/{p.pid}")
        time.sleep(0.1)
        return p

    def fake_ra(self, script):
        self.ra = RA(self, script)
        self.ra.start()
        self.env["RA_PORT"] = str(self.ra.port)

    def run(self, exe, samples, **env):
        e = dict(self.env, LOGD_SAMPLES=str(samples), **{k: str(v) for k, v in env.items()})
        return subprocess.run([str(exe), "run"], env=e, capture_output=True, text=True, timeout=60)

    def lines(self, name):
        p = self.ram / name
        return p.read_text().splitlines() if p.exists() else []

    def metrics(self):
        return self.lines("metrics.pending")

    def events(self):
        return [l.split(" ", 2)[2] for l in self.lines("events.pending")]

    def trace(self):
        return [l.split(" ", 1)[1] for l in self.lines("trace.pending")]

    def shell_calls(self):
        return self.calls.read_text().splitlines() if self.calls.exists() else []

    def close(self):
        for p in self.procs:
            if p.poll() is None:
                p.kill()
            p.wait()
        if self.ra:
            self.ra.stop()


@pytest.fixture
def world(tmp_path):
    w = World(tmp_path)
    yield w
    w.close()


HEADER = ("time,uptime_s,temp_cpu_thermal_c,freq_policy0_mhz,cpu0_pct,cpu1_pct,mem_avail_mb,"
          "swap_used_mb,bat_pct,bat_mv,bat_ma,bat_status,frontend,core,content,fps,fps_nominal,"
          "lume_ui_rss_kb,lume_ui_cpu_pct,lume_run_rss_kb,lume_run_cpu_pct,input_rss_kb,input_cpu_pct,"
          "bat_mah,bat_full_mah")


def test_header_and_first_sample_are_the_frozen_shell_ones(exe, world):
    r = world.run(exe, 1)
    assert r.returncode == 0, r.stderr
    assert (world.ram / "metrics.header").read_text().strip() == HEADER
    m = world.metrics()
    assert len(m) == 1
    # the line tests/logs/test_logs.sh freezes for the shell ("cheap: first sample")
    assert re.fullmatch(r"\d{4}-\d\d-\d\dT\d\d:\d\d:\d\d,100\.50,45\.7,1008,20,10,200,50,9,3700,-250,"
                        r"Discharging,stopped,,,,,,,,,,,,", m[0]), m[0]
    assert "battery FAIL below 10% (9%, 3700 mV, Discharging)" in world.events()
    assert any(re.fullmatch(r"fe=stopped pid=- gpu_mhz= vblank=", t) for t in world.trace())


def test_battery_avg_fields_when_now_is_missing(exe, world):
    # the RK817 of the R36S has only voltage_avg and current_avg (R36S J1)
    (world.bat / "voltage_now").unlink()
    (world.bat / "current_now").unlink()
    (world.bat / "voltage_avg").write_text("3825180\n")
    (world.bat / "current_avg").write_text("405920\n")
    r = world.run(exe, 1)
    assert r.returncode == 0, r.stderr
    assert ",9,3825,405,Discharging," in world.metrics()[0], world.metrics()[0]


def test_gauge_charge_and_capacity_in_mah_at_the_end_of_the_line(exe, world):
    # battery-tracking D1: the coulomb counter of the RK817 (charge_now, charge_full, in uAh)
    (world.bat / "charge_now").write_text("2209168\n")
    (world.bat / "charge_full").write_text("3156000\n")
    r = world.run(exe, 1)
    assert r.returncode == 0, r.stderr
    assert world.metrics()[0].endswith(",2209,3156"), world.metrics()[0]


def _game_samples(world, exe, charges, status="Discharging"):
    """one logd run: a RetroArch game open for len(charges) samples, the gauge at each value,
    then the game closed (CONTENTLESS); returns the energy events"""
    (world.bat / "status").write_text(status + "\n")
    (world.bat / "charge_full").write_text("3156000\n")
    (world.bat / "charge_now").write_text(f"{charges[0]}\n")
    world.spawn("retroarch")
    world.uptime(10.00)

    def gauge(c):
        return lambda: (world.bat / "charge_now").write_text(f"{c}\n")

    st = "GET_STATUS PLAYING doom,game.wad,crc32=00000000\n"
    script = [(st, 15.0 + 5 * i, gauge(c)) for i, c in enumerate(charges[1:] + charges[-1:])]
    script.append(("GET_STATUS CONTENTLESS", 15.0 + 5 * len(charges), None))
    world.fake_ra(script)
    r = world.run(exe, len(charges) + 1, HANG_LIMIT=1000)
    assert r.returncode == 0, r.stderr
    return [e for e in world.events() if e.startswith("energy ")]


def test_energy_of_a_game_from_the_gauge_and_the_samples(exe, world):
    # battery-tracking D2: 3.7 V x 250 mA = 925 mW; the gauge drops 4 mAh while the game runs
    ev = _game_samples(world, exe, [2209000, 2208000, 2206000, 2205000])
    assert len(ev) == 1, world.events()
    m = re.fullmatch(r"energy OK game: core=(\S*) duration=(\d+)s mah=(\d+) mwh=([\d.]+) avg_ma=250 "
                     r"avg_mw=(\d+)", ev[0])
    assert m, ev[0]
    assert m.group(3) == "4"
    # no game name in the event
    assert "game.wad" not in ev[0]


def test_energy_of_a_game_on_the_charger_is_marked(exe, world):
    ev = _game_samples(world, exe, [2209000, 2210000], status="Charging")
    assert len(ev) == 1 and ev[0].endswith(" charger"), world.events()


def test_cpu_load_temperature_events_and_negative_temperature(exe, world):
    # one run: the cpu difference needs the previous sample, so the files change between
    # samples through the fake network command... here two runs show the first-sample rule
    # and the temperature events, which need no state between runs
    world.zone.joinpath("temp").write_text("71000\n")
    world.run(exe, 1)
    assert "temperature FAIL cpu-thermal 71 °C, above passive trip of 70 °C" in world.events()
    world.zone.joinpath("temp").write_text("-1250\n")
    world.run(exe, 1)
    assert world.metrics()[-1].split(",")[2] == "-1.3"


def test_temperature_back_under_the_trip_and_per_core_difference(exe, world):
    """two samples in one run: the fake network command changes the files between them"""
    world.zone.joinpath("temp").write_text("71000\n")
    rest = world.tmp / "next"
    rest.mkdir()

    def between():
        (world.proc / "stat").write_text(
            "cpu  250 0 200 1900 100 0 0 0 0 0\ncpu0 200 0 100 900 100 0 0 0 0 0\n"
            "cpu1 50 0 150 1000 0 0 0 0 0 0\nintr 1 2 3\n")
        world.zone.joinpath("temp").write_text("64000\n")
        world.uptime(101.00)
    # a retroarch makes logd ask the network command once per sample: the hook point
    world.spawn("retroarch")
    calls = {"n": 0}

    class Hook(RA):
        def run(self):
            while self.running:
                try:
                    msg, addr = self.sock.recvfrom(1024)
                except socket.timeout:
                    continue
                calls["n"] += 1
                if calls["n"] == 1:
                    between()
                self.sock.sendto(b"GET_STATUS CONTENTLESS", addr)
    world.ra = Hook(world, [])
    world.ra.start()
    world.env["RA_PORT"] = str(world.ra.port)
    world.run(exe, 2)
    m = world.metrics()
    assert m[1].split(",")[1:6] == ["101.00", "64.0", "1008", "33", "50"], m[1]
    ev = world.events()
    assert "temperature FAIL cpu-thermal 71 °C, above passive trip of 70 °C" in ev
    assert "temperature OK cpu-thermal back to 64 °C" in ev
    assert m[1].split(",")[12] == "menu"


def test_game_fps_slow_and_full_speed_events(exe, world):
    world.frontend_log.write_text(
        "[INFO] [Core] Geometry: 240x160, Aspect: 1.500, FPS: 59.73, Sample rate: 65536.00 Hz.\n")
    world.spawn("retroarch")
    # (reply, uptime of the next sample): 60.0, 46.7, 46.7 (slow), 59.7 (back)
    world.uptime(10.00)
    st = "GET_STATUS PLAYING gba,kart,crc32=1a2b3c,frames={}\n"
    world.fake_ra([(st.format(100), 17.50), (st.format(550), 25.00), (st.format(900), 32.50),
                   (st.format(1250), 40.00), (st.format(1600), 47.50), (st.format(2048), 55.0)])
    world.run(exe, 6, HANG_LIMIT=1000)
    fps = [l.split(",")[15] for l in world.metrics()]
    assert fps == ["", "60.0", "46.7", "46.7", "46.7", "59.7"], fps
    assert [l.split(",")[16] for l in world.metrics()] == ["59.73"] * 6
    ev = world.events()
    assert "game OK opened: core=gba content=kart" in ev
    assert ev.count("game FAIL slow: core=gba 46.7 fps (nominal 59.73) content=kart") == 1
    assert "game OK full speed again: core=gba 59.7 fps (nominal 59.73)" in ev
    line = world.metrics()[1]
    assert ",game,gba,kart,60.0,59.73," in line


def test_the_nominal_speed_is_read_after_the_clock_goes_back():
    # a wrong time set right (2026-12-27): the mark of the last look was hours ahead, and the
    # Geometry line of the next games was never read
    text = (REPO_ROOT / "aports/lume-logd/logd.c").read_text()
    source = text[text.index("static int changed(time_t *mark)"):]
    source = source[:source.index("\n}\n") + 3]
    program = """
#include <stdio.h>
#include <sys/stat.h>
#include <time.h>
static const char *frontend_log;
%s
int main(int argc, char **argv)
{
	time_t now = time(NULL), ahead = now + 36000;

	(void)argc;
	frontend_log = argv[1];
	printf("%%d", changed(&ahead));
	printf("%%d", ahead <= now + 1);
	return 0;
}
""" % source
    with tempfile.TemporaryDirectory(dir=REPO_ROOT / "cache") as tmp:
        log = Path(tmp) / "frontend.log"
        log.write_text("x")
        os.utime(log, (time.time() - 60,) * 2)
        (Path(tmp) / "t.c").write_text(program)
        subprocess.run(["cc", "-o", f"{tmp}/t", f"{tmp}/t.c"], check=True)
        out = subprocess.run([f"{tmp}/t", str(log)], capture_output=True, text=True, check=True).stdout
    assert out == "11"


def test_content_with_commas_and_crc_and_no_frames(exe, world):
    world.spawn("retroarch")
    world.fake_ra([("GET_STATUS PLAYING super_nes,A, B (U) [!],crc32=1,frames=10\n", None)])
    world.run(exe, 1, HANG_LIMIT=1000)
    f = world.metrics()[0].split(",")
    assert f[12:15] == ["game", "super_nes", "A; B (U) [!]"], f


def test_launcher_states_and_no_names_under_the_launcher(exe, world):
    status = world.tmp / "lume-status"
    world.spawn("lume-run")
    world.spawn("lume-ui")
    world.spawn("lume-input")
    status.write_text("ui\n")
    world.run(exe, 2)
    m = world.metrics()
    # (the two gauge columns of battery-tracking close the line, empty without charge_now)
    assert re.search(r",launcher,,,,,[0-9]+,[0-9.]*,[0-9]+,[0-9.]*,[0-9]+,[0-9.]*,[0-9]*,[0-9]*$", m[-1]), m[-1]
    assert any(re.fullmatch(r"fe=launcher pid=- gpu_mhz= vblank=", t) for t in world.trace())
    status.write_text("game:love\n")
    world.run(exe, 1)
    f = world.metrics()[-1].split(",")
    assert f[12:15] == ["game", "love", ""]
    # a RetroArch game under the launcher: no content name, and no opened/closed lines
    world.spawn("retroarch")
    status.write_text("game:retroarch\n")
    world.fake_ra([("GET_STATUS PLAYING super_nes,Secret Title (U),crc32=1,frames=10\n", None)])
    world.run(exe, 1, HANG_LIMIT=1000)
    assert world.metrics()[-1].split(",")[12:15] == ["game", "super_nes", ""]
    assert not any(e.startswith("game ") for e in world.events())


def test_native_game_fps_from_the_power_controller_and_no_stale_nominal(exe, world):
    """psp-n64-portmaster 4.4: a native runner (PPSSPP) has no GET_STATUS; its FPS is the fps
    line of the bottleneck controller's state, and the nominal FPS stays empty instead of the
    Geometry line the RetroArch game before it left in the frontend log."""
    world.frontend_log.write_text(
        "[INFO] [Core] Geometry: 640x480, Aspect: 1.333, FPS: 60.02, Sample rate: 44100.00 Hz.\n")
    status = world.tmp / "lume-status"
    world.spawn("lume-run")
    status.write_text("game:ppsspp\n")
    # the controller's state of the channel contract (lume-integration 3.2): version and pid first
    world.powerctl_state.write_text(
        "version 1\npid 812\nmode auto\ncpu_khz 1200000\ncpu_load 80\ngpu_hz -1\ngpu_busy -1\n"
        "fps 26.1\nfps_target 30.0\nbottleneck cpu\nmem_avail_kb 300000\n")
    world.run(exe, 2)
    f = world.metrics()[-1].split(",")
    assert f[12:17] == ["game", "ppsspp", "", "26.1", ""], f
    # no client reports page flips: no FPS
    world.powerctl_state.write_text("mode auto\nfps -1.0\nfps_target 0.0\n")
    world.run(exe, 1)
    assert world.metrics()[-1].split(",")[15:17] == ["", ""]
    # a state left by a controller that died: ignored
    world.powerctl_state.write_text("mode auto\nfps 30.0\n")
    old = time.time() - 60
    os.utime(world.powerctl_state, (old, old))
    world.run(exe, 1)
    assert world.metrics()[-1].split(",")[15:17] == ["", ""]
    # the launcher again: no FPS even with a fresh state
    world.powerctl_state.write_text("mode auto\nfps 30.0\n")
    status.write_text("ui\n")
    world.run(exe, 1)
    assert world.metrics()[-1].split(",")[12] == "launcher"
    assert world.metrics()[-1].split(",")[15] == ""


def test_no_answer_hang_snapshot_and_recovery(exe, world):
    world.interrupts.write_text("171:       2842          7 GIC-0 118 Level     1c0c000.lcd-controller\n")
    ra = world.spawn("retroarch")
    world.fake_ra([(None, None)])            # alive but no answer
    world.run(exe, 3, RECOVER_MAX=2, KICK_MAX=0)
    ev = world.events()
    assert any(re.fullmatch(rf"frontend FAIL retroarch pid {ra.pid} hung: blocked with no CPU and no display "
                            rf"vblank for 10s \(state no_answer\); see trace/boot-7.log", e) for e in ev), ev
    assert any(f"frontend OK recovery 1 of 2: killed the hung retroarch pid {ra.pid}" in e for e in ev)
    assert any(e == f"frontend FAIL retroarch pid {ra.pid} alive but no answer for 15s; see trace/boot-7.log"
               for e in ev)
    ra.wait(5)
    assert ra.returncode == -signal.SIGKILL
    calls = world.shell_calls()
    assert f"snapshot {ra.pid} no_answer" in calls and "flush" in calls
    t = [x for x in world.trace() if x.startswith("fe=no_answer")]
    assert re.fullmatch(rf"fe=no_answer pid={ra.pid} st=[A-Z] utime=\d+ stime=\d+ threads=\d+ dri_fds=0 "
                        rf"gpu_mhz= vblank=2849 pcm=- tasks= {ra.pid}:[A-Z]:\S*", t[0]), t[0]


def test_the_open_devices_of_the_gpu_are_counted(exe, world):
    # links to character devices of this machine stand for the nodes of /dev/dri
    (world.dri / "card0").symlink_to("/dev/zero")
    (world.dri / "renderD128").symlink_to("/dev/full")
    (world.dri / "by-path").mkdir()
    (world.dri / "notes").write_text("not a device\n")
    b = world.tmp / "bin/retroarch"
    b.parent.mkdir(exist_ok=True)
    shutil.copy(SLEEP, b)
    with open("/dev/zero") as one, open("/dev/zero") as two, open("/dev/full") as three, open(world.dri / "notes") as four:
        p = subprocess.Popen([str(b), "1000"], pass_fds=[x.fileno() for x in (one, two, three, four)],
                             stdin=subprocess.DEVNULL)
    world.procs.append(p)
    (world.scan / str(p.pid)).symlink_to(f"/proc/{p.pid}")
    world.fake_ra([("GET_STATUS PLAYING core,game,crc32=0,frames=10", None)])
    world.run(exe, 1)
    assert any(" dri_fds=3 " in x for x in world.trace()), world.trace()


def test_the_newest_retroarch_is_watched_not_its_wrapper(exe, world):
    """the frontend script and the emulator both have the name retroarch: the emulator is
    the newer process (busybox pidof lists it first, as the shell logd used it)"""
    old = world.spawn("retroarch")
    new = world.spawn("retroarch")
    world.fake_ra([("GET_STATUS CONTENTLESS", None)])
    world.run(exe, 1, HANG_LIMIT=1000)
    t = [x for x in world.trace() if x.startswith("fe=menu")]
    assert t and f"pid={new.pid} " in t[0] and f"pid={old.pid} " not in t[0], t


def test_the_emulator_with_a_lower_pid_than_its_wrapper_is_the_one_watched(exe, world):
    """the pid numbers start again after 32768: an emulator started right after that has a lower
    number than its wrapper, which only waits and would be killed as hung"""
    emulator = world.spawn("retroarch")
    wrapper = world.spawn("retroarch")
    assert emulator.pid < wrapper.pid
    for p, start in ((emulator, 113400), (wrapper, 113300)):
        link = world.scan / str(p.pid)
        link.unlink()
        link.mkdir()
        fields = Path(f"/proc/{p.pid}/stat").read_text().rsplit(")", 1)
        rest = fields[1].split()
        rest[19] = str(start)
        (link / "stat").write_text(f"{fields[0]}) {' '.join(rest)}\n")
    world.fake_ra([("GET_STATUS CONTENTLESS", None)])
    world.run(exe, 1, HANG_LIMIT=1000)
    t = [x for x in world.trace() if x.startswith("fe=menu")]
    assert t and f"pid={emulator.pid} " in t[0] and f"pid={wrapper.pid} " not in t[0], t


def test_the_emulator_started_after_its_wrapper_is_found_in_the_next_sample(exe, world):
    """at the first sample only the frontend script (named retroarch) exists; the emulator it
    starts later is watched from the next sample on, not the script kept from before"""
    wrapper = world.spawn("retroarch")
    started = {}

    class Late(RA):
        def run(self):
            n = 0
            while self.running:
                try:
                    msg, addr = self.sock.recvfrom(1024)
                except socket.timeout:
                    continue
                n += 1
                if n == 1:
                    started["p"] = world.spawn("retroarch")
                self.sock.sendto(b"GET_STATUS CONTENTLESS", addr)
    world.ra = Late(world, [])
    world.ra.start()
    world.env["RA_PORT"] = str(world.ra.port)
    world.run(exe, 2, HANG_LIMIT=1000)
    t = [x for x in world.trace() if x.startswith("fe=menu")]
    assert f"pid={wrapper.pid} " in t[0] and f"pid={started['p'].pid} " in t[1], t


def test_a_game_stopped_by_the_menu_is_never_hung(exe, world):
    """the Lume menu holds the game with SIGSTOP; no vblank counter, as on the R36S"""
    ra = world.spawn("retroarch")
    ra.send_signal(signal.SIGSTOP)
    world.fake_ra([(None, None)])
    world.run(exe, 6, RECOVER_MAX=2, KICK_MAX=0)
    assert ra.poll() is None
    assert not any(e.startswith("frontend FAIL") for e in world.events()), world.events()
    ra.send_signal(signal.SIGCONT)


def test_hang_with_recovery_off_only_logs(exe, world):
    world.interrupts.write_text("171:       100          0 GIC-0 118 Level     1c0c000.lcd-controller\n")
    ra = world.spawn("retroarch")
    world.fake_ra([("GET_STATUS CONTENTLESS", None)])
    world.run(exe, 3, RECOVER_MAX=0, KICK_MAX=0)
    assert ra.poll() is None
    assert any(" hung: blocked" in e for e in world.events())
    assert not any("recovery" in e for e in world.events())


def test_kick_brings_the_display_back_and_the_process_lives(exe, world):
    world.interrupts.write_text("171:       100          0 GIC-0 118 Level     1c0c000.lcd-controller\n")
    ra = world.spawn("retroarch")
    world.fake_ra([("GET_STATUS CONTENTLESS", None)])
    world.run(exe, 2, RECOVER_MAX=2, KICK_MAX=5, FAKE_KICK=0)
    assert ra.poll() is None
    assert any(f"frontend OK recovery: re-enabled the masked display vblank interrupt; the display runs again, "
               f"watching retroarch pid {ra.pid} (kick 1 of 5)" == e for e in world.events())
    assert "kick" in world.shell_calls()


def test_no_vblank_counter_never_hangs_by_the_first_rule(exe, world):
    """without a display controller the snapshot and kick are not tried on the first
    blocked sample (the shell's [ -n "$vb" ]); the hang is still declared"""
    ra = world.spawn("retroarch")
    world.fake_ra([("GET_STATUS CONTENTLESS", None)])
    world.run(exe, 3, RECOVER_MAX=0)
    assert "kick" not in world.shell_calls()
    assert any(" hung: blocked" in e for e in world.events())
    assert ra.poll() is None


def test_usb_trace_and_events(exe, world):
    s = world.sys
    for d in ("class/extcon/extcon0", "bus/platform/devices/musb-hdrc.1.auto", "class/udc/musb-hdrc.1.auto",
              "class/power_supply/axp20x-usb", "bus/usb/devices/usb1", "bus/usb/devices/1-0:1.0"):
        (s / d).mkdir(parents=True)
    (s / "class/extcon/extcon0/name").write_text("1c19400.phy\n")
    (s / "class/extcon/extcon0/state").write_text("USB=1\nUSB-HOST=0\n")
    (s / "bus/platform/devices/musb-hdrc.1.auto/mode").write_text("b_peripheral\n")
    (s / "class/udc/musb-hdrc.1.auto/state").write_text("configured\n")
    (s / "class/power_supply/axp20x-usb/type").write_text("USB\n")
    (s / "class/power_supply/axp20x-usb/online").write_text("1\n")
    world.run(exe, 2)
    want = ("extcon=1c19400.phy:USB=1,USB-HOST=0 musb=b_peripheral udc=musb-hdrc.1.auto:configured "
            "vbus=axp20x-usb:1 host_devs=0")
    assert [t for t in world.trace() if t.startswith("usb: ")] == [f"usb: {want}"] * 2
    ev = world.events()
    assert ev.count(f"usb OK otg: {want}") == 1
    assert ev.count("usb OK device: connected") == 1


def test_usb_none_on_the_vm(exe, world):
    world.run(exe, 1)
    assert "usb: none" in world.trace()
    assert not any(e.startswith("usb ") for e in world.events())


def test_kernel_messages_are_traced_once_from_the_start(exe, world):
    world.uptime(2.00)
    world.kmsg.write_text("6,1,1000000,-;old message\n6,2,12345678,-;lume: hello kernel\n SUBSYSTEM=usb\n"
                          "4,3,123000001,-;second line\n6,1,1000000,-;old message\n")
    world.run(exe, 2)
    k = [t for t in world.trace() if t.startswith("k ")]
    assert k == ["k [   12.345678] lume: hello kernel", "k [  123.000001] second line"], k


def test_audio_stall_and_resume_events(exe, world):
    world.frontend_log.write_text("[ERROR] [ALSA] Playback stalled: no room in the buffer after 500 ms.\n")
    world.run(exe, 1)
    ev = world.events()
    assert ev.count("audio FAIL playback stalled: the sound device stopped consuming, the game keeps running "
                    "without sound; see frontend/boot-7.log") == 1
    with world.frontend_log.open("a") as f:
        f.write("[INFO] [ALSA] Playback consuming again, audio resumed.\n")
    world.run(exe, 1)
    assert "audio OK playback consuming again, sound resumed" in world.events()


def test_vblank_from_the_irq_directory(exe, world):
    irq = world.tmp / "irq"
    for n, act, cnt in (("25", "arch_timer", "9061,8051"), ("171", "1c0c000.lcd-controller", "2842,7")):
        (irq / n).mkdir(parents=True)
        (irq / n / "actions").write_text(act + "\n")
        (irq / n / "per_cpu_count").write_text(cnt + "\n")
    # only with the real /proc/interrupts does logd use the irq directory
    world.run(exe, 1, IRQ_SYS=irq, INTERRUPTS_FILE="/proc/interrupts")
    assert any(t.endswith("vblank=2849") for t in world.trace()), world.trace()


def test_flush_every_interval_and_on_term(exe, world):
    world.conf.write_text("interval=1\nflush=5\n")
    e = dict(world.env)
    e.pop("LOGD_NOWAIT")
    p = subprocess.Popen([str(exe), "run"], env=e)
    time.sleep(1.5)
    p.send_signal(signal.SIGTERM)
    assert p.wait(5) == 0
    assert len(world.metrics()) >= 2
    assert world.shell_calls()[-1] == "flush"
    assert "flush live" not in world.shell_calls()


def test_only_the_batch_of_every_interval_runs_behind_a_game(exe, world):
    # emulator-code-tuning 7.10: the batch at nice 19 and with the card idle; the last flush,
    # before the power off, as always
    ionice = shutil.which("ionice")
    how = world.tmp / "how"
    world.fake_logd.write_text(
        "#!/bin/sh\nread -r _ _ _ _ _ _ _ _ _ _ _ _ _ _ _ _ _ _ n _ < /proc/self/stat\n"
        f'echo "$1 $n {"$(ionice -p $$)" if ionice else "idle"}" >> "{how}"\n')
    world.conf.write_text("interval=1\nflush=5\n")
    e = dict(world.env)
    e.pop("LOGD_NOWAIT")
    # a fake uptime: the first wait is over at the second sample
    p = subprocess.Popen([str(exe), "run"], env=e)
    time.sleep(0.5)
    world.uptime(200.0)
    deadline = time.time() + 10
    # (a flush at once comes first: the state of the frontend changed)
    while "flush 19 idle" not in (how.read_text() if how.exists() else "") and time.time() < deadline:
        time.sleep(0.05)
    p.send_signal(signal.SIGTERM)
    assert p.wait(5) == 0
    lines = how.read_text().splitlines()
    assert lines.count("flush 19 idle") == 1
    here = os.nice(0)
    for line in (lines[0], lines[-1]):
        assert line.startswith(f"flush {here} ")
        assert "idle" not in line or not ionice


def stuck_flush(world):
    """A flush that never ends, as with a card that does not answer: its pids go to a file."""
    pids = world.tmp / "flushes"
    world.fake_logd.write_text(
        f'#!/bin/sh\necho "$*" >> "{world.calls}"\n'
        f'case "$1" in flush) echo $$ >> "{pids}"; exec sleep 600 ;; kick) exit 2 ;; esac\n')
    return pids


def kill_flushes(pids):
    for pid in pids.read_text().split() if pids.exists() else []:
        try:
            os.kill(int(pid), signal.SIGKILL)
        except ProcessLookupError:
            pass


def test_a_flush_that_never_ends_holds_neither_the_samples_nor_the_recovery(exe, world):
    pids = stuck_flush(world)
    world.interrupts.write_text("171:       2842          7 GIC-0 118 Level     1c0c000.lcd-controller\n")
    ra = world.spawn("retroarch")
    world.fake_ra([(None, None)])            # alive but no answer: 1 s of each sample
    t0 = time.monotonic()
    try:
        # no pipe: the flush that stays would hold it open
        subprocess.run([str(exe), "run"], env=dict(world.env, LOGD_SAMPLES="4", RECOVER_MAX="1", KICK_MAX="0"), check=True, timeout=30)
        took = time.monotonic() - t0
        assert any(f"frontend OK recovery 1 of 1: killed the hung retroarch pid {ra.pid}" in e for e in world.events())
        ra.wait(5)
        assert len(world.metrics()) == 4
        # one flush, waited for once (4 s) and at the end once more, not at every sample
        assert world.shell_calls().count("flush") == 1 and "flush live" not in world.shell_calls()
        assert took < 4 + 4 + 4
    finally:
        kill_flushes(pids)


def test_a_batch_that_never_ends_is_the_only_one_and_the_samples_go_on(exe, world):
    pids = stuck_flush(world)
    (world.tmp / "lume-status").write_text("ui\n")
    world.conf.write_text("interval=1\nflush=5\n")
    e = dict(world.env)
    e.pop("LOGD_NOWAIT")
    p = subprocess.Popen([str(exe), "run"], env=e)
    try:
        # the flush of the first state is the one that hangs: 4 s, then a sample every second
        deadline = time.time() + 15
        while len(world.metrics()) < 5 and time.time() < deadline:
            world.uptime(200.0 + time.time() % 1000)
            time.sleep(0.05)
        assert len(world.metrics()) >= 5
        assert len(pids.read_text().split()) == 1
        # it ends: collected, and what waited goes at once
        kill_flushes(pids)
        while "flush live" not in world.shell_calls() and time.time() < deadline + 10:
            time.sleep(0.05)
        assert "flush live" in world.shell_calls()
        states = [Path(f"/proc/{c}/stat").read_text().rsplit(") ", 1)[1][0]
                  for c in Path(f"/proc/{p.pid}/task/{p.pid}/children").read_text().split()]
        assert "Z" not in states
        # stopping: at most the wait for that one, inside the 5 s of OpenRC
        t0 = time.monotonic()
        p.send_signal(signal.SIGTERM)
        assert p.wait(5) == 0 and time.monotonic() - t0 < 4.8
    finally:
        p.kill()
        p.wait()
        kill_flushes(pids)


def test_the_last_flush_comes_after_the_one_that_is_running(exe, world):
    order = world.tmp / "order"
    world.fake_logd.write_text(f'#!/bin/sh\necho "in $1 $2" >> "{order}"; sleep 1; echo "out $1 $2" >> "{order}"\n')
    world.conf.write_text("interval=1\nflush=5\n")
    e = dict(world.env)
    e.pop("LOGD_NOWAIT")
    p = subprocess.Popen([str(exe), "run"], env=e)
    try:
        time.sleep(0.5)
        world.uptime(200.0)
        deadline = time.time() + 15
        while "in flush live" not in (order.read_text() if order.exists() else "") and time.time() < deadline:
            time.sleep(0.02)
        assert subprocess.run(["flock", "-xn", str(world.ram / "flush.lock"), "true"]).returncode == 1  # what `logd stop` waits for
        p.send_signal(signal.SIGTERM)
        assert p.wait(5) == 0
        assert order.read_text().split("\n")[-5:] == ["in flush live", "out flush live", "in flush ", "out flush ", ""]
        assert subprocess.run(["flock", "-xn", str(world.ram / "flush.lock"), "true"]).returncode == 0
    finally:
        p.kill()
        p.wait()


HOST_ZONE = Path("/usr/share/zoneinfo/Etc/GMT-3")  # UTC+3, no daylight saving


@pytest.mark.skipif(not HOST_ZONE.exists(), reason="no tzdata on the host")
def test_time_zone_written_while_running_moves_the_next_lines(exe, world):
    # game-governor 7.3 (D20): lume-persist writes /etc/timezone after lume-logd started
    zi = world.tmp / "zoneinfo"
    (zi / "Test").mkdir(parents=True)
    shutil.copy(HOST_ZONE, zi / "Test/Plus3")
    tzf = world.tmp / "timezone"
    world.conf.write_text("interval=1\nflush=60\n")
    e = dict(world.env, TIMEZONE_FILE=str(tzf), ZONEINFO_DIR=str(zi), LOGD_SAMPLES="3")
    e.pop("LOGD_NOWAIT")
    p = subprocess.Popen([str(exe), "run"], env=e)
    time.sleep(0.5)
    tzf.write_text("Test/Plus3\n")
    assert p.wait(10) == 0
    stamps = [time.strptime(l.split(",")[0], "%Y-%m-%dT%H:%M:%S") for l in world.metrics()]
    assert len(stamps) == 3
    first, last = (time.mktime(s) for s in (stamps[0], stamps[-1]))
    # UTC first, UTC+3 from the next round on (plus the ~2 s between the samples)
    assert 3 * 3600 <= last - first <= 3 * 3600 + 5, (stamps[0], stamps[-1])


def test_time_zone_that_is_not_a_zone_is_ignored(exe, world):
    tzf = world.tmp / "timezone"
    tzf.write_text("../../etc/passwd\n")
    r = world.run(exe, 1, TIMEZONE_FILE=tzf, ZONEINFO_DIR=world.tmp)
    assert r.returncode == 0, r.stderr
    stamp = world.metrics()[0].split(",")[0]
    utc = time.strftime("%Y-%m-%dT%H", time.gmtime())
    assert stamp.startswith(utc), (stamp, utc)


def test_aport_and_image():
    apkbuild = (APORT / "APKBUILD").read_text()
    assert re.search(r'^arch="x86_64 armv7 aarch64"$', apkbuild, re.M)
    assert f"{hashlib.sha512(SOURCE.read_bytes()).hexdigest()}  logd.c" in apkbuild
    assert "lume-logd" in (REPO_ROOT / "rootfs/packages.txt").read_text().split()
    logd = (REPO_ROOT / "aports/lume-core/files/usr/libexec/lume/logd").read_text()
    assert 'exec "$LUME_LOGD" run' in logd and "snapshot) cmd_snapshot" in logd and "kick) cmd_kick" in logd
    assert not any(ord(c) > 127 for c in (APORT / "APKBUILD").read_text())


def test_events_buffer_is_never_truncated_when_made_again():
    # lume-run may create events.pending and append a game line between the existence test
    # and the creation in logs.sh (2026-12-16: game end lines lost right after a flush); the
    # file is made by appending nothing, never by `: >`
    body = (REPO_ROOT / "aports/lume-core/files/usr/libexec/lume/logs.sh").read_text()
    fn = body[body.index("events_file() {"):]
    fn = fn[:fn.index("\n}\n")]
    assert ': >> "$LOGS_RAM/events.pending"' in fn
    assert ': > "$LOGS_RAM/events.pending"' not in fn


def test_an_event_right_after_a_flush_leaves_the_buffer_open_to_the_game_user(tmp_path):
    # a flush that moves the buffer between the test for it and the append made the file again
    # with mode 644, and the next line of lume-run (user game) was refused (2026-12-29)
    logs = REPO_ROOT / "aports/lume-core/files/usr/libexec/lume/logs.sh"
    script = (f'umask 022; LUME_RUN={tmp_path}; . {logs}; mkdir -p "$LOGS_RAM"; '
              'events_file() { rm -f "$LOGS_RAM/events.pending"; }; '
              'event game OK one; event game OK two words; umask')
    done = subprocess.run(["sh", "-c", script], capture_output=True, text=True, check=True)
    buffer = tmp_path / "logs/events.pending"
    assert buffer.stat().st_mode & 0o777 == 0o666
    assert buffer.read_text().endswith(" game OK two words\n")
    assert int(done.stdout, 8) == 0o022
