"""Lume-side collector of the benchmark (lume-gpu task 1.2): pure parsing of a fake tracefs
dump and fake fdinfo files (mean, 99th percentile, missed frames), and the segment shell script
run with bash against a fake system tree (tracefs instance created only for the segment and
removed after it, also on error and on interrupt)."""
from __future__ import annotations

import json
import os
import shutil
import subprocess
from pathlib import Path

import pytest

from lume_tool import bench_collect as bc
from lume_tool import bench_formats as bf

PERIOD_NS = 16_666_667                 # 60 Hz panel
BASE_NS = 1_000_000_000_000            # 1000 s of CLOCK_MONOTONIC
CLIENT_A = "000000001a2b3c4d"          # the game's display client (page flips)
CLIENT_B = "00000000deadbeef"          # another client waiting on vblanks


def _ts(ns: int) -> str:
    return f"{ns // 1_000_000_000}.{(ns % 1_000_000_000) // 1000:06d}"


def make_trace(seqs=range(100, 161), skip=(130,), wait_every=10, drop_vblank=(), written=None,
               zero_seq=False) -> str:
    """A tracefs dump of the instance: a vblank on every sequence, a flip done event for client
    A on every sequence but `skip`, a vblank wait event for client B every `wait_every`."""
    body = []
    for s in seqs:
        t = BASE_NS + (s - 100) * PERIOD_NS
        if s not in drop_vblank:
            body.append(f"          <idle>-0       [000] d.h2.  {_ts(t)}: drm_vblank_event: "
                        f"crtc=0, seq={s}, time={t}, high-prec=true")
        seq = 0 if zero_seq else s
        if s not in skip:
            body.append(f"       retroarch-4242    [001] d.h2.  {_ts(t + 40_000)}: "
                        f"drm_vblank_event_delivered: file={CLIENT_A}, crtc=0, seq={seq}")
        if wait_every and s % wait_every == 0:
            body.append(f"       lume-hud-77       [002] d.h2.  {_ts(t + 50_000)}: "
                        f"drm_vblank_event_delivered: file={CLIENT_B}, crtc=0, seq={seq}")
    n = len(body)
    head = ["# tracer: nop", "#",
            f"# entries-in-buffer/entries-written: {n}/{written if written is not None else n}   #P:4",
            "#", "#           TASK-PID     CPU#  |||||  TIMESTAMP  FUNCTION",
            "#              | |         |   |||||     |         |"]
    return "\n".join(head + body) + "\n"


# --- tracefs parsing and frame times ---------------------------------------------------------

def test_trace_parsing_reads_both_events_and_the_header():
    d = bc.parse_trace(make_trace())
    vbl = [e for e in d.events if e.event == "drm_vblank_event"]
    dlv = [e for e in d.events if e.event == "drm_vblank_event_delivered"]
    assert len(vbl) == 61 and len(dlv) == 60 + 7
    assert vbl[0].seq == 100 and vbl[0].time_ns == BASE_NS and vbl[0].crtc == 0
    assert dlv[0].client == CLIENT_A and dlv[0].ts_us == BASE_NS // 1000 + 40
    assert d.entries == d.written == len(d.events)


def test_mean_p99_and_missed_frame_from_the_fake_trace():
    ft = bc.frame_timestamps(bc.parse_trace(make_trace()))
    # client A (60 flips) wins over client B (7 vblank waits); seq 130 was missed
    assert len(ft.ts_us) == 60 and 130 not in ft.seqs and ft.clients == 2
    assert ft.ts_us[0] == 0 and ft.ts_us == sorted(ft.ts_us)
    assert ft.from_vblank == 60                       # stamped with the hardware vblank time
    assert ft.period_us == pytest.approx(PERIOD_NS / 1000, abs=1)
    mean, p99 = bf.frame_time_stats(ft.ts_us)
    assert mean == pytest.approx(60 * PERIOD_NS / 1e6 / 59, abs=0.01)    # 16.949 ms
    assert p99 == pytest.approx(2 * PERIOD_NS / 1e6, abs=0.01)           # the missed one
    assert bc.missed_frames(ft.ts_us, 1e6 / ft.period_us) == 1


def test_no_missed_frame_when_every_vblank_has_a_flip():
    ft = bc.frame_timestamps(bc.parse_trace(make_trace(skip=())))
    mean, p99 = bf.frame_time_stats(ft.ts_us)
    assert len(ft.ts_us) == 61
    assert mean == pytest.approx(PERIOD_NS / 1e6, abs=0.01)
    assert p99 == pytest.approx(PERIOD_NS / 1e6, abs=0.01)
    assert bc.missed_frames(ft.ts_us, 60.0) == 0


def test_missed_frame_rule_is_above_one_and_a_half_periods():
    p = 1e6 / 60
    def ts(*gaps):
        out = [0]
        for g in gaps:
            out.append(out[-1] + round(g * p))
        return out
    assert bc.missed_frames(ts(1, 1, 1.4), 60) == 0       # jitter, on time
    assert bc.missed_frames(ts(1, 1.6), 60) == 1
    assert bc.missed_frames(ts(2, 3, 1), 60) == 1 + 2
    assert bc.missed_frames(ts(2, 2, 2), 30) == 0         # 30 fps content against its own rate
    with pytest.raises(bc.CollectError):
        bc.missed_frames([0, 1], 0)


def test_untraced_vblank_puts_every_frame_on_the_delivery_clock():
    ft = bc.frame_timestamps(bc.parse_trace(make_trace(skip=(), drop_vblank=(120,))))
    assert ft.from_vblank == 0
    assert len(ft.ts_us) == 61 and ft.ts_us == sorted(ft.ts_us)
    assert ft.period_us == pytest.approx(PERIOD_NS / 1000, abs=1)       # from the vblanks left


def test_driver_without_vblank_counter_gives_one_frame_per_delivery():
    # virtio-gpu in the vm: no drm_vblank_event, every flip done event with seq 0
    text = "\n".join(l for l in make_trace(skip=(), wait_every=0, zero_seq=True).splitlines()
                     if "drm_vblank_event:" not in l)
    ft = bc.frame_timestamps(bc.parse_trace(text))
    assert len(ft.ts_us) == 61 and ft.period_us is None and ft.from_vblank == 0


def test_lost_trace_events_and_empty_trace_are_refused():
    with pytest.raises(bc.CollectError, match="overflow"):
        bc.frame_timestamps(bc.parse_trace(make_trace(written=999999)))
    with pytest.raises(bc.CollectError, match="no frame delivered"):
        bc.frame_timestamps(bc.parse_trace("# tracer: nop\n"))


# --- fdinfo ----------------------------------------------------------------------------------

PANFROST_FDINFO = """\
pos:\t0
flags:\t02100002
mnt_id:\t26
ino:\t123
drm-driver:\tpanfrost
drm-client-id:\t{cid}
drm-engine-fragment:\t{frag} ns
drm-cycles-fragment:\t123456
drm-maxfreq-fragment:\t520000000 Hz
drm-curfreq-fragment:\t400000000 Hz
drm-engine-vertex-tiler:\t{vt} ns
drm-engine-capacity-fragment:\t1
drm-total-memory:\t1024 KiB
"""

CARD_FDINFO = """\
pos:\t0
flags:\t02100002
drm-driver:\tpanfrost
drm-client-id:\t{cid}
drm-page-flips:\t{flips}
"""


def test_fake_fdinfo_files_parse(tmp_path):
    f = tmp_path / "6"
    f.write_text(PANFROST_FDINFO.format(cid=12, frag=30_000_000_000, vt=6_000_000_000))
    info = bc.parse_fdinfo(f.read_text())
    assert info.client_id == "12" and info.page_flips is None
    assert info.engines == {"fragment": 30_000_000_000, "vertex-tiler": 6_000_000_000}
    g = tmp_path / "5"
    g.write_text(CARD_FDINFO.format(cid=11, flips=1060))
    assert bc.parse_fdinfo(g.read_text()).page_flips == 1060
    lima = bc.parse_fdinfo("drm-driver:\tlima\ndrm-client-id:\t3\n"
                           "drm-engine-gp:\t5 ns\ndrm-engine-pp:\t9 ns\n")
    assert lima.engines == {"gp": 5, "pp": 9}


def test_page_flips_and_gpu_load_one_client_per_id():
    s = [bc.parse_fdinfo(CARD_FDINFO.format(cid=11, flips=1000)),
         bc.parse_fdinfo(CARD_FDINFO.format(cid=11, flips=1000)),          # dup of the same file
         bc.parse_fdinfo(PANFROST_FDINFO.format(cid=12, frag=0, vt=0))]
    e = [bc.parse_fdinfo(CARD_FDINFO.format(cid=11, flips=1060)),
         bc.parse_fdinfo(CARD_FDINFO.format(cid=11, flips=1060)),
         bc.parse_fdinfo(PANFROST_FDINFO.format(cid=12, frag=30_000_000_000, vt=6_000_000_000))]
    a, b = bc.merge_clients(s), bc.merge_clients(e)
    assert bc.page_flips(a, b) == 60                                       # not 120
    assert bc.gpu_busy_pct(a, b, 60.0) == 50.0                             # busiest engine
    # no drm-engine-* and no drm-page-flips: absent, not zero
    none = bc.merge_clients([bc.FdInfo("1", None, {})])
    assert bc.gpu_busy_pct(none, none, 60.0) is None
    assert bc.page_flips(none, none) is None
    # a client that appears only at the end is not counted
    assert bc.page_flips({}, b) is None


def test_cpu_load_and_energy():
    s = {"cpu0": [100, 0, 100, 800, 0, 0, 0, 0], "cpu1": [0, 0, 0, 1000, 0, 0, 0, 0]}
    e = {"cpu0": [400, 0, 200, 1400, 0, 0, 0, 0], "cpu1": [0, 0, 100, 1900, 0, 0, 0, 0]}
    assert bc.cpu_load(s, e) == [40.0, 10.0]
    rows = [{"bat_mv": "3800", "bat_ma": "-500", "bat_status": "Discharging"},
            {"bat_mv": "3700", "bat_ma": "-600", "bat_status": "Discharging"}]
    assert bc.energy(rows) == (pytest.approx((1900 + 2220) / 2), True)
    rows.append({"bat_mv": "4100", "bat_ma": "800", "bat_status": "Charging"})
    assert bc.energy(rows)[1] is False
    assert bc.energy([{"uptime_s": "1"}]) == (None, False)                # the vm: no battery


# --- the segment script on a fake tree, with bash ---------------------------------------------

STAT_START = "cpu  1 2 3 4 5 6 7 8 9 10\ncpu0 100 0 100 800 0 0 0 0 0 0\ncpu1 0 0 0 1000 0 0 0 0 0 0\nintr 1\n"
STAT_END = "cpu  9 9 9 9 9 9 9 9 9 9\ncpu0 400 0 200 1400 0 0 0 0 0 0\ncpu1 0 0 100 1900 0 0 0 0 0 0\nintr 2\n"
GAME = "Some Game"


def _w(p: Path, text: str) -> None:
    p.parent.mkdir(parents=True, exist_ok=True)
    p.write_text(text)


def _exe(p: Path, text: str) -> None:
    _w(p, text)
    p.chmod(0o755)


@pytest.fixture
def tree(tmp_path):
    root = tmp_path / "root"
    tpl = tmp_path / "instance-template"
    fake = tmp_path / "bin"
    seen = tmp_path / "seen.txt"
    _w(root / "boot/VERSION", "build: 20261204-120000\n")
    _w(root / "sys/devices/system/cpu/cpufreq/policy0/scaling_max_freq", "1296000\n")
    _w(root / "sys/class/devfreq/ff400000.gpu/max_freq", "520000000\n")
    _w(root / "sys/class/devfreq/dmc/max_freq", "786000000\n")
    _w(root / "sys/class/thermal/thermal_zone0/temp", "41000\n")
    _w(root / "sys/class/thermal/thermal_zone1/temp", "43500\n")
    _w(root / "sys/class/power_supply/ac/type", "Mains\n")
    _w(root / "sys/class/power_supply/battery/type", "Battery\n")
    _w(root / "sys/class/power_supply/battery/capacity", "77\n")
    _w(root / "sys/class/power_supply/battery/status", "Discharging\n")
    _w(root / "sys/class/backlight/backlight/brightness", "128\n")
    _w(root / "sys/class/backlight/backlight/max_brightness", "256\n")
    _w(root / "sys/fs/cgroup/lume/game-3/cgroup.procs", "4242\n")
    _w(root / "sys/bus/platform/drivers/panfrost/ff400000.gpu/profiling", "0\n")
    (root / "sys/kernel/tracing/instances").mkdir(parents=True)
    _w(root / "proc/uptime", "1000.00 900.00\n")
    _w(root / "proc/stat", STAT_START)
    fd = root / "proc/4242/fd"
    fd.mkdir(parents=True)
    for n, target in ((5, "/dev/dri/card0"), (8, "/dev/dri/card0"), (6, "/dev/dri/renderD128"),
                      (7, "/dev/null")):
        os.symlink(target, fd / str(n))
    fi = root / "proc/4242/fdinfo"
    _w(fi / "5", CARD_FDINFO.format(cid=11, flips=1000))
    _w(fi / "8", CARD_FDINFO.format(cid=11, flips=1000))
    _w(fi / "6", PANFROST_FDINFO.format(cid=12, frag=0, vt=0))
    _w(fi / "7", "pos:\t0\nflags:\t0\n")
    logs = root / "run/lume/logs"
    header = "time,uptime_s,temp_cpu_c,cpu0_pct,bat_pct,bat_mv,bat_ma,bat_status,frontend,core,content,fps"
    _w(logs / "metrics.header", header + "\n")
    _w(logs / "boot-n", "7\n")
    rows = [f"2026-12-04T10:00:00,{u:.2f},45.0,40,77,3800,-500,Discharging,game,psx,{GAME},59.9"
            for u in range(995, 1070, 5)]
    _w(root / "storage/logs/metrics/boot-7.csv", header + "\n" + "\n".join(rows[:6]) + "\n")
    _w(logs / "metrics.pending", "\n".join(rows[5:]) + "\n")              # one row in both
    # what the kernel puts in a new instance
    for e in bc.EVENTS:
        _w(tpl / "events/drm" / e / "enable", "0\n")
    _w(tpl / "tracing_on", "0\n")
    _w(tpl / "trace_clock", "[local] global mono\n")
    _w(tpl / "buffer_size_kb", "7\n")
    _w(tpl / "trace", make_trace())
    mkdir, rm, rmdir = shutil.which("mkdir"), shutil.which("rm"), shutil.which("rmdir")
    cp = shutil.which("cp")
    # tracefs: mkdir of an instance populates it, rmdir removes it with its files
    _exe(fake / "mkdir", f'#!/bin/bash\n{mkdir} "$@" || exit 1\n'
         f'for d in "$@"; do case "$d" in */instances/*) {cp} -r {tpl}/. "$d"/ ;; esac; done\n')
    _exe(fake / "rmdir", f'#!/bin/bash\nfor d in "$@"; do case "$d" in */instances/*) '
         f'{rm} -rf "$d" ;; *) {rmdir} "$d" ;; esac; done\n')
    _exe(fake / "mount", "#!/bin/bash\nexit 1\n")
    _exe(fake / "umount", "#!/bin/bash\nexit 1\n")
    inst = root / "sys/kernel/tracing/instances" / bc.INSTANCE
    # the segment: record the state during it, then move the system to its end state
    _exe(fake / "sleep", "#!/bin/bash\n"
         f"I={inst}\n"
         f'echo "on=$(cat $I/tracing_on) clock=$(cat $I/trace_clock) buf=$(cat $I/buffer_size_kb) '
         f'ev=$(cat $I/events/drm/*/enable | tr -d "\\n") '
         f'prof=$(cat {root}/sys/bus/platform/drivers/panfrost/ff400000.gpu/profiling)" > {seen}\n'
         f'echo "1060.00 950.00" > {root}/proc/uptime\n'
         f"printf '%s' '{STAT_END}' > {root}/proc/stat\n"
         f"printf '%s' '{CARD_FDINFO.format(cid=11, flips=1060)}' > {fi}/5\n"
         f"printf '%s' '{CARD_FDINFO.format(cid=11, flips=1060)}' > {fi}/8\n"
         f"printf '%s' '{PANFROST_FDINFO.format(cid=12, frag=30_000_000_000, vt=6_000_000_000)}' > {fi}/6\n"
         '[ -n "$FAKE_SIGNAL" ] && kill -$FAKE_SIGNAL $PPID\n'
         "exit 0\n")
    return {"root": root, "fake": fake, "seen": seen, "inst": inst, "tpl": tpl,
            "prof": root / "sys/bus/platform/drivers/panfrost/ff400000.gpu/profiling"}


def run_segment(t, measure_s=60, signal=""):
    env = {"PATH": f"{t['fake']}:/usr/bin:/bin", "FAKE_SIGNAL": signal}
    return subprocess.run(["bash", "-c", bc.segment_command(measure_s, root=str(t["root"]))],
                          capture_output=True, text=True, env=env, timeout=30)


def test_segment_script_syntax():
    subprocess.run(["bash", "-n", "-c", bc.segment_command(60)], check=True)
    subprocess.run(["bash", "-n", "-c", bc.cleanup_command()], check=True)


def test_segment_on_a_fake_tree_gives_a_valid_record(tree):
    r = run_segment(tree)
    assert r.returncode == 0, r.stdout + r.stderr
    assert GAME not in r.stdout and "psx" not in r.stdout       # allow-list of logd columns
    # tracefs on only during the segment: on, mono clock and both events while sleeping...
    seen = tree["seen"].read_text()
    assert "on=1" in seen and "clock=mono" in seen and "buf=512" in seen and "ev=11" in seen
    assert "prof=1" in seen
    # ...and the instance gone after it, the profiling switch back to its value
    assert not tree["inst"].exists()
    assert tree["prof"].read_text().strip() == "0"

    seg = bc.parse_segment(r.stdout)
    assert seg.build == "20261204-120000" and seg.seconds == 60.0
    assert len(seg.metrics) == 12                                    # (1000, 1060], deduplicated
    col = bc.analyse(seg)
    s = col.summary
    assert s["frames"] == 60 and s["missed_frames"] == 1 and s["panel_hz"] == pytest.approx(60, abs=0.01)
    assert s["frame_p99_ms"] == pytest.approx(33.333, abs=0.01)
    assert s["fdinfo_page_flips"] == 60 and s["gpu_load_pct"] == 50.0
    assert s["cpu_load_pct"] == [40.0, 10.0]
    assert s["mean_power_mw"] == 1900.0 and s["discharging"] is True
    assert s["logd_core_fps"] == 59.9
    assert not [w for w in s["warnings"] if "page flips" in w]

    entry = bf.BenchEntry("0123abcd", "ps1", "heavy", "scene")
    rec = bc.build_record(col, entry=entry, console="r36s", run_index=2)
    d = rec.to_dict()
    assert d["methods"] == {"frame_time": "drm-vblank-trace", "gpu_load": "fdinfo",
                            "energy": "power-supply"}
    assert d["clocks"] == {"cpu_max_mhz": 1296.0, "gpu_max_mhz": 520.0, "dram_max_mhz": 786.0}
    assert d["start"] == {"temp_c": 43.5, "battery_pct": 77.0, "brightness_pct": 50.0}
    assert d["system"]["kind"] == "lume" and d["vsync"] is True
    bf.check_no_names(d)
    assert GAME not in json.dumps(d)
    # written and read back through the frozen format
    out = tree["root"].parent / "run.json"
    bf.dump_run_record(out, rec)
    back = bf.load_run_record(out)
    assert back.frame_ts_us == rec.frame_ts_us and back.gpu_load_pct == 50.0


def test_segment_without_drm_events_stops_and_removes_the_instance(tree):
    shutil.rmtree(tree["tpl"] / "events/drm/drm_vblank_event_delivered")
    r = run_segment(tree)
    assert r.returncode == 4
    assert "error no DRM trace event drm_vblank_event_delivered" in r.stdout
    assert not tree["inst"].exists()
    assert tree["prof"].read_text().strip() == "0"
    with pytest.raises(bc.CollectError, match="no DRM trace event"):
        bc.parse_segment(r.stdout)


def test_segment_without_tracefs_stops_before_touching_anything(tree):
    shutil.rmtree(tree["root"] / "sys/kernel/tracing/instances")
    r = run_segment(tree)
    assert r.returncode == 4 and "error no tracefs" in r.stdout
    assert tree["prof"].read_text().strip() == "0"
    assert not tree["seen"].exists()


def test_segment_without_game_is_refused(tree):
    (tree["root"] / "sys/fs/cgroup/lume/game-3/cgroup.procs").write_text("")
    r = run_segment(tree)
    assert r.returncode == 3 and "error no game running" in r.stdout
    assert not tree["inst"].exists()


@pytest.mark.parametrize("sig,code", [("TERM", 130), ("INT", 130), ("HUP", 130)])
def test_interrupted_segment_cleans_up(tree, sig, code):
    r = run_segment(tree, signal=sig)
    assert r.returncode == code, r.stdout + r.stderr
    assert "on=1" in tree["seen"].read_text()            # it was running...
    assert not tree["inst"].exists()                     # ...and nothing is left
    assert tree["prof"].read_text().strip() == "0"
    with pytest.raises(bc.CollectError):
        bc.parse_segment(r.stdout)


def test_leftover_instance_of_a_crashed_run_is_replaced(tree):
    tree["inst"].mkdir()
    (tree["inst"] / "trace").write_text("stale\n")
    r = run_segment(tree)
    assert r.returncode == 0, r.stdout
    assert "stale" not in r.stdout and not tree["inst"].exists()


def test_cleanup_command_removes_the_instance(tree):
    shutil.copytree(tree["tpl"], tree["inst"])
    cmd = bc.cleanup_command(root=str(tree["root"]))
    r = subprocess.run(["bash", "-c", cmd], capture_output=True, text=True,
                       env={"PATH": f"{tree['fake']}:/usr/bin:/bin"})
    assert r.stdout.strip() == "cleaned" and not tree["inst"].exists()
    r = subprocess.run(["bash", "-c", cmd], capture_output=True, text=True,
                       env={"PATH": f"{tree['fake']}:/usr/bin:/bin"})
    assert r.stdout.strip() == "cleaned"                 # idempotent


# --- collect() over a fake ssh ---------------------------------------------------------------

def test_collect_runs_the_segment_and_cleans_up_on_interrupt(tree):
    calls = []

    def fake_run(host, cmd):
        calls.append(cmd)
        r = subprocess.run(["bash", "-c", cmd.replace("R=''", f"R='{tree['root']}'")],
                           capture_output=True, text=True,
                           env={"PATH": f"{tree['fake']}:/usr/bin:/bin", "FAKE_SIGNAL": ""})
        return r.returncode, r.stdout, r.stderr

    col = bc.collect("10.55.0.1", 60, run=fake_run)
    assert col.summary["frames"] == 60 and len(calls) == 1

    def interrupted(host, cmd):
        calls.append(cmd)
        if cmd != bc.cleanup_command():
            raise KeyboardInterrupt
        return 0, "cleaned\n", ""

    with pytest.raises(KeyboardInterrupt):
        bc.collect("10.55.0.1", 60, run=interrupted)
    assert "echo cleaned" in calls[-1]

    with pytest.raises(bc.CollectError, match="ssh"):
        bc.collect("10.55.0.1", 60, run=lambda h, c: (255, "", "no route"))
    with pytest.raises(bc.CollectError, match="no answer"):
        bc.collect("10.55.0.1", 60, run=lambda h, c: (0, "", ""))


def test_record_needs_the_start_conditions(tree):
    r = run_segment(tree)
    col = bc.analyse(bc.parse_segment(r.stdout))
    col.segment.battery_pct = None
    entry = bf.BenchEntry("0123abcd", "ps1", "heavy", "scene")
    with pytest.raises(bc.CollectError, match="battery"):
        bc.build_record(col, entry=entry, console="r36s", run_index=0)
    rec = bc.build_record(col, entry=entry, console="r36s", run_index=0,
                          start={"temp_c": 38.0, "battery_pct": 80, "brightness_pct": None})
    assert rec.start["battery_pct"] == 80
    with pytest.raises(bc.CollectError, match="frozen format"):
        bc.build_record(col, entry=entry, console="vm", run_index=0,
                        start={"temp_c": 38.0, "battery_pct": 80, "brightness_pct": None})
