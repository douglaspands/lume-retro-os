"""tests/device/integration_check.py (lume-integration 4.1): the checks on recorded outputs, no ssh."""
import argparse
import sys
from pathlib import Path

import pytest

REPO_ROOT = Path(__file__).resolve().parents[2]
sys.path.insert(0, str(REPO_ROOT / "tests/device"))

import integration_check as ic  # noqa: E402

STATUS = """power: running
  version 1
  pid 812
  console ga36
  scenario menu
sleep: running
  version 1
  phase awake
  pid 1104
link: not running
bt: running
  version 1
  power off
  pid 900
net: running
  version 1
  radio off
card: running
  version 1
  pid 950
clock: running
  version 1
  pid 960
audio: not running
progress: not running
@@time 120.40 120.47
"""


def rep(console="ga36"):
    return ic.ConsoleReport(console, ic.HOSTS[console])


def failed(r):
    return [f.check for f in r.findings if not f.ok]


# ---- lume-ctl ------------------------------------------------------------------------------

def test_a_clean_status_passes():
    r = rep()
    ic.check_status(r, STATUS, "", 0)
    assert failed(r) == []
    assert r.data["status_seconds"] == pytest.approx(0.07)
    assert r.data["status"]["link"] == "not running"


def test_status_fails_on_unavailable_unknown_version_slow_and_exit():
    text = STATUS.replace("clock: running\n  version 1\n  pid 960\n",
                          "clock: unavailable (unknown state version 2)\n")
    text = text.replace("net: running\n  version 1\n", "net: running\n  version 3\n")
    text = text.replace("@@time 120.40 120.47", "@@time 120.40 121.90")
    r = rep()
    ic.check_status(r, text, "lume-ctl: clock state version 2 unknown (this side knows 1): service "
                             "treated as unavailable\n", 1)
    bad = failed(r)
    assert "lume-ctl status exit" in bad
    assert "lume-ctl status time" in bad
    assert "status clock" in bad
    assert "status net" in bad
    assert "lume-ctl status stderr" in bad


def test_status_fails_when_a_service_block_is_missing_or_garbage():
    text = STATUS.replace("progress: not running\n", "garbage line\n")
    r = rep()
    ic.check_status(r, text, "", 0)
    assert failed(r) == ["status blocks"]


def test_watch_head_parses_and_skips_changes_and_events():
    out = STATUS.replace("@@time 120.40 120.47\n", "") + (
        "[12:00:01] power: running\n  version 1\n  scenario idle\n"
        "event 2026-12-21T12:00:02 7 usb OK otg: device\n"
        "watching: power sleep link bt net card clock audio progress and the events (Ctrl-C ends)\n")
    r = rep()
    ic.check_watch(r, out, "")
    assert failed(r) == []


def test_watch_fails_when_it_cannot_watch():
    r = rep()
    ic.check_watch(r, "", "lume-ctl: cannot watch: no inotify\n")
    assert "lume-ctl watch" in failed(r)


# ---- idle ----------------------------------------------------------------------------------

def stat_line(pid, comm, ppid, ticks, state="S"):
    # fields after the comm: state ppid pgrp session tty tpgid flags minflt cminflt majflt cmajflt utime stime
    return f"{pid} ({comm}) {state} {ppid} 1 1 0 -1 0 0 0 0 0 {ticks} 0 0 0"


def snap(cpu_busy, cpu_idle, forks, procs):
    lines = [f"cpu  {cpu_busy} 0 0 {cpu_idle} 0 0 0 0 0 0", "cpu0 0 0 0 0 0 0 0", "cpu1 0 0 0 0 0 0 0",
             f"processes {forks}"]
    lines += [stat_line(*p) for p in procs]
    return "\n".join(lines) + "\n"


BASE_PROCS = [(1, "init", 0, 5), (2, "kthreadd", 0, 0), (40, "kworker/0:1", 2, 3),
              (300, "lume-power", 1, 10), (310, "lume-run", 1, 4), (320, "lume-ui", 310, 50),
              (330, "dropbear", 1, 1), (700, "dropbear", 330, 1), (701, "sh", 700, 1)]


def idle_snaps(extra_b=(), busy_b=30, forks_b=1010, ui_b=52):
    a = ic.parse_snap(snap(1000, 50000, 1000, BASE_PROCS + [(702, "sleep", 701, 0)]))
    procs_b = [p if p[0] != 320 else (320, "lume-ui", 310, ui_b) for p in BASE_PROCS]
    b = ic.parse_snap(snap(1000 + busy_b, 56000, forks_b, procs_b + [(702, "sleep", 701, 0), *extra_b]))
    return a, b


def test_parse_snap_reads_cpu_forks_and_procs_with_spaces_in_the_name():
    s = ic.parse_snap(snap(1, 2, 3, [(5, "a b) c", 1, 7)]))
    assert s.cores == 2 and s.forks == 3 and s.cpu[0] == 1
    assert s.procs[5] == (1, "a b) c", "S", 7)


def test_an_idle_launcher_passes_and_the_check_itself_is_left_out():
    a, b = idle_snaps()
    r = rep()
    ic.check_idle(r, a, b, 30, 701, "menu", None, 3.0, 60)
    assert failed(r) == []
    assert r.data["idle"]["cpu_pct_of_one_core"] == 1.0
    assert r.data["idle"]["forks_per_min"] == 18.0
    names = r.data["resident"]
    assert "sh" not in names and "sleep" not in names and "kworker/0:1" not in names
    assert {"lume-run", "lume-ui", "lume-power"} <= set(names)


def test_idle_fails_on_cpu_forks_forbidden_new_process_and_a_game():
    a, b = idle_snaps(busy_b=300, forks_b=1100)
    a.procs[800] = (1, "lume-ctl", "S", 0)
    b.procs[800] = (1, "lume-ctl", "S", 0)
    a.procs[810] = (1, "inotifyd", "S", 0)
    b.procs[810] = (1, "inotifyd", "S", 0)
    r = rep()
    ic.check_idle(r, a, b, 30, 701, "game", ["init", "lume-power", "lume-run", "lume-ui", "dropbear"], 3.0, 60)
    assert set(failed(r)) == {"idle scenario", "idle cpu", "idle forks", "idle no forbidden process",
                              "idle no new process"}
    assert r.data["resident_new"] == ["inotifyd", "lume-ctl"]


def test_a_renamed_resident_passes_when_the_count_does_not_grow():
    # an inotifyd replaced by the shell that now reads its FIFO: a new name, the same count
    a, b = idle_snaps()
    for s in (a, b):
        s.procs[810] = (1, "btd", "S", 0)
    r = rep()
    base = ["dropbear", "init", "inotifyd", "lume-power", "lume-run", "lume-ui"]
    ic.check_idle(r, a, b, 30, 701, "menu", base, 3.0, 60, baseline_total=7)
    assert failed(r) == []
    assert r.data["resident_new"] == ["btd"] and r.data["resident_total"] == 7
    r = rep()
    ic.check_idle(r, a, b, 30, 701, "menu", base, 3.0, 60, baseline_total=6)
    assert failed(r) == ["idle no new process"]


def test_a_process_that_comes_and_goes_in_the_window_is_not_resident():
    a, b = idle_snaps(extra_b=[(900, "cat", 300, 0)])
    assert "cat" not in ic.resident(a, b, 701).values()


def test_the_launcher_missing_fails():
    a, b = idle_snaps()
    for s in (a, b):
        del s.procs[320]
    r = rep()
    ic.check_idle(r, a, b, 30, 701, "idle", None, 3.0, 60)
    assert failed(r) == ["idle launcher running"]


# ---- boot ----------------------------------------------------------------------------------

BOOTS = """2026-12-20T10:00:00 40 boot OK started: ga36 kernel 6.12.1 boot_id=x
2026-12-20T10:00:34 40 boot OK completed: frontend in 33.0s from kernel
2026-12-20T11:00:00 41 boot OK started: r36s kernel 6.12.1 boot_id=y
2026-12-20T11:00:30 41 boot OK completed: frontend in 29.0s from kernel
2026-12-20T12:00:00 42 boot OK started: ga36 kernel 6.12.1 boot_id=z
2026-12-20T12:00:34 42 boot OK completed: frontend in 34.0s from kernel
2026-12-21T12:00:00 43 boot OK started: ga36 kernel 6.12.1 boot_id=w
2026-12-21T12:00:35 43 boot OK completed: frontend in 34.4s from kernel
"""


def test_boot_time_against_the_median_of_the_same_console():
    r = rep()
    ic.check_boot(r, ic.parse_boots(BOOTS), 43, None, "", 3.0)
    assert failed(r) == []
    assert r.data["boot_previous_s"] == 33.5
    assert "median of 2" in r.data["boot_previous_from"]


def test_boot_time_over_the_noise_fails_and_a_missing_event_fails():
    r = rep()
    ic.check_boot(r, ic.parse_boots(BOOTS), 43, 30.0, "--previous-boot-s", 3.0)
    assert failed(r) == ["boot time"]
    r = rep()
    ic.check_boot(r, ic.parse_boots(BOOTS), 44, None, "", 3.0)
    assert failed(r) == ["boot time"]


def test_boot_line_with_the_first_frame():
    # fast-boot 1.1: the same line, longer; the boots before it still count
    done = "2026-12-24T10:00:20 {} boot OK completed: frontend in 14.130005s from kernel{}\n"
    boots = ic.parse_boots(BOOTS + done.format(44, ", first frame in 16.874312s")
                           + done.format(45, ", no first frame") + done.format(46, ""))
    assert boots[43] == {"console": "ga36", "secs": 34.4}
    assert boots[44] == {"secs": 14.130005, "first_frame": 16.874312}
    assert boots[45] == {"secs": 14.130005, "first_frame": None}
    assert boots[46] == {"secs": 14.130005}
    for n, bad in ((43, []), (44, []), (45, ["boot first frame"]), (46, [])):
        r = rep()
        ic.check_boot(r, boots, n, 34.4, "x", 3.0)
        assert failed(r) == bad, n
        assert r.data["boot_s"] == boots[n]["secs"]


def test_previous_boot_arguments():
    assert ic.parse_previous(["33.1"], ["r36s"]) == {"r36s": 33.1}
    assert ic.parse_previous(["ga36=33", "r36s=29.5"], ["ga36", "r36s"]) == {"ga36": 33.0, "r36s": 29.5}
    with pytest.raises(ValueError):
        ic.parse_previous(["33"], ["ga36", "r36s"])


# ---- states --------------------------------------------------------------------------------

def dump(**files):
    out = [f"@@rc {s} {c}" for s, c in (("lume-power", 0), ("lume-sleep", 0), ("lume-usb", 0),
                                        ("lume-btd", 0), ("lume-netd", 3), ("lume-ssh-wifi", 3),
                                        ("lume-card", 0), ("lume-clock", 0), ("lume-jack", 0))]
    for svc in ic.SERVICES:
        out.append(f"@@file {svc.path}")
        text = files.get(svc.name)
        if text is None:
            out.append("@@missing")
        else:
            out.append(text + "@@eof")
    return "\n".join(out) + "\n"


GOOD = {
    "power": "version 1\npid 300\nconsole ga36\nscenario menu\n",
    "sleep": "version 1\nphase awake\npid 300\n",
    "usb": "version 1\naddress 10.55.8.213\npid 300\n",
    "bt": "version 1\npower off\n",
    "card": "version 1\npid 310\n",
    "clock": "version 1\npid 320\n",
}


def states(files, console="ga36"):
    rc, parsed = ic.parse_dump(dump(**files))
    procs = ic.parse_snap(snap(0, 0, 0, BASE_PROCS)).procs
    r = rep(console)
    ic.check_states(r, rc, parsed, procs)
    return r, parsed


def test_good_states_pass_and_the_scenario_is_read():
    r, parsed = states(GOOD)
    assert failed(r) == []
    assert ic.scenario_of(parsed) == "menu"
    assert r.data["states"]["net"] == "absent"


def test_a_started_service_without_state_fails_and_audio_only_on_the_r36s():
    files = dict(GOOD)
    del files["card"]
    r, _ = states(files)
    assert failed(r) == ["state card"]
    r, _ = states(GOOD, console="r36s")
    assert failed(r) == ["state audio"]


@pytest.mark.parametrize("text,why", [
    ("version 2\npid 300\n", "version 2 not known"),
    ("pid 300\nversion 1\n", "first line"),
    ("version 1\npid 4242\n", "pid 4242 dead"),
    ("version 1\nBad Key x\n", "key value"),
    ("version 1\npid 300", "cut"),
])
def test_bad_states_fail(text, why):
    files = dict(GOOD, card=text)
    r, _ = states(files)
    bad = [f for f in r.findings if not f.ok]
    assert [f.check for f in bad] == ["state card"]
    assert why in bad[0].detail


def test_a_zombie_pid_is_dead_and_link_json_is_checked():
    files = dict(GOOD, link='{"v":1,"phase":"search","pid":300,"me":0}\n')
    r, _ = states(files)
    assert failed(r) == []
    files = dict(GOOD, link='{"v":2,"phase":"search","pid":300,"me":0}\n')
    r, _ = states(files)
    assert failed(r) == ["state link"]
    rc, parsed = ic.parse_dump(dump(**GOOD))
    procs = ic.parse_snap(snap(0, 0, 0, BASE_PROCS)).procs
    procs[300] = (1, "lume-power", "Z", 0)
    r = rep()
    ic.check_states(r, rc, parsed, procs)
    assert set(failed(r)) == {"state power", "state sleep", "state usb"}


def test_split_snaps_of_the_idle_script_output():
    text = dump(**GOOD) + "@@self 701\n@@snap a\n" + snap(1, 2, 3, BASE_PROCS) + "@@snap b\n" + snap(2, 3, 4, BASE_PROCS)
    d, a, b, me = ic.split_snaps(text)
    assert me == 701
    rc, files = ic.parse_dump(d)
    assert rc["lume-netd"] == 3 and files["/run/lume/power/state"]["text"].startswith("version 1")
    assert ic.parse_snap(a).forks == 3 and ic.parse_snap(b).forks == 4


# ---- logs ----------------------------------------------------------------------------------

EVENTS = [
    "2026-12-21T12:00:10 43 usb FAIL sleep state version 2 unknown (this side knows 1): service treated as unavailable",
    "2026-12-21T12:05:00 43 power FAIL request not sent: Broken pipe",
    "2026-12-20T12:00:10 42 usb FAIL sleep state version 2 unknown (this side knows 1): service treated as unavailable",
]


def test_events_since_the_boot_and_since_the_mark():
    assert len(ic.events_since(EVENTS, 43, None)) == 2
    assert ic.events_since(EVENTS, 43, "2026-12-21T12:01:00") == [EVENTS[1]]


def test_log_check_splits_version_and_channel_errors():
    r = rep()
    ic.check_logs(r, ic.events_since(EVENTS, 43, None),
                  ["lume-ui: power state version 3 unknown (this side knows 1): service treated as unavailable"],
                  "boot 43")
    assert set(failed(r)) == {"events.log unknown version", "events.log missing channel",
                              "frontend log unknown version"}
    r = rep()
    ic.check_logs(r, [], ["[INFO] something else"], "boot 43")
    assert failed(r) == []


def test_every_pattern_is_in_the_code():
    """The strings are copied from the code: a renamed message must fail here, not on the console."""
    sources = [REPO_ROOT / "lume/lume-core/src/contract.rs", REPO_ROOT / "lume/lume-core/src/audio.rs",
               REPO_ROOT / "aports/lume-usb/files/usr/libexec/lume/usb-gadget"]
    text = "\n".join(p.read_text() for p in sources)
    import re
    # the code writes `{v}`/`$ver` where the logs have the number
    code = re.sub(r"\{[a-z_0-9:.?]*\}|\$\{?[a-z_]+\}?", "7", text)
    for pat in ic.LOG_PATTERNS:
        assert re.search(pat, code), pat


def test_logs_sections_of_the_remote_output():
    out = ("@@boot 43\n@@now 2026-12-21T12:10:00\n@@fesize 1234\n@@boots\n" + BOOTS
           + "@@events\n" + EVENTS[0] + "\n@@frontend\n")
    s = ic.sections(out)
    assert s["boot"] == ["43"] and s["fesize"] == ["1234"]
    assert len(s["boots"]) == 8 and s["events"] == [EVENTS[0]] and s["frontend"] == []


# ---- whole run with a fake ssh -------------------------------------------------------------

def fake_run(outputs):
    def run(host, script, timeout):
        if script == ic.STATUS_SCRIPT:
            return outputs["status"]
        if script == ic.WATCH_SCRIPT:
            return outputs["watch"]
        if script.startswith("snap()"):
            return outputs["idle"]
        return outputs["logs"]
    return run


def test_check_console_end_to_end(tmp_path, monkeypatch):
    monkeypatch.setattr(ic, "OUT_DIR", tmp_path)
    idle = dump(**GOOD) + "@@self 701\n@@snap a\n" + snap(1000, 1, 1000, BASE_PROCS) + "@@snap b\n" + snap(1010, 2, 1005, BASE_PROCS)
    logs = "@@boot 43\n@@now 2026-12-21T12:10:00\n@@fesize 10\n@@boots\n" + BOOTS + "@@events\n@@frontend\n"
    run = fake_run({"status": (0, STATUS, ""), "watch": (0, STATUS.replace("@@time 120.40 120.47\n", ""), ""),
                    "idle": (0, idle, ""), "logs": (0, logs, "")})
    args = argparse.Namespace(window=30.0, max_idle_cpu=3.0, max_forks_per_min=60.0, since="mark",
                              boot_noise_s=3.0, previous={})
    r = ic.check_console("ga36", "10.55.8.213", args, run=run)
    assert failed(r) == []
    base = ic.write_report([r], "check")
    assert base.with_suffix(".json").exists() and "PASS" in base.with_suffix(".txt").read_text()


def test_unreachable_console_fails_at_once(tmp_path, monkeypatch):
    monkeypatch.setattr(ic, "OUT_DIR", tmp_path)
    args = argparse.Namespace(window=30.0, max_idle_cpu=3.0, max_forks_per_min=60.0, since="mark",
                              boot_noise_s=3.0, previous={})
    r = ic.check_console("r36s", "10.55.237.17", args, run=lambda h, s, t: (255, "", "No route to host"))
    assert failed(r) == ["ssh"]


def test_the_remote_scripts_never_write_or_request():
    """Read-only: no redirect into a file, no FIFO write, no lume-ctl request, no rc-service action."""
    scripts = [ic.STATUS_SCRIPT, ic.WATCH_SCRIPT, ic.idle_script(30), ic.logs_script(True, 10), ic.logs_script(False, 0)]
    for s in scripts:
        assert " > " not in s and ">>" not in s
        assert "/cmd" not in s
        for verb in ("suspend", "poweroff", "reboot", "rm ", "mv ", " stop", "restart", "\" start"):
            assert verb not in s, (verb, s)
        assert "lume-ctl status" in s or "lume-ctl watch" in s or "lume-ctl" not in s
