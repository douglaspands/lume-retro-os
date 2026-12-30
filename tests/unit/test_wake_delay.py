"""lume_tool.wake_delay: the waits read from scheduler events, the groups, the weight of the trace, and the
script of the console on a fake tree (turned off at the end, on a signal and on a closed connection)."""
import os
import signal
import subprocess
import time

import pytest

from lume_tool import wake_delay as wd


def stat(tgid, tid, name, kernel=False, nice=0, policy=0):
    f = ["S", "1", "1", "1", "0", "-1", str(wd.KTHREAD if kernel else 0)] + ["0"] * 4 + ["3", "4", "0", "0", "20", str(nice)]
    f += ["0"] * (38 - len(f)) + [str(policy), "0", "0"]
    return f"/proc/{tgid}/task/{tid}/stat:{tid} ({name}) {' '.join(f)}"


THREADS = [stat(100, 100, "retroarch", nice=-5), stat(100, 101, "retroarch"), stat(100, 102, "retro:gl0"),
           stat(200, 200, "lume-ui"), stat(200, 201, "worker"), stat(300, 300, "lume (logd) x"),
           stat(40, 40, "kworker/u16:1-ev", True), stat(41, 41, "card0-crtc0", True), stat(42, 42, "ksoftirqd/0", True),
           stat(43, 43, "irq/69-axp22x_i", True), stat(44, 44, "kworker/R-gp", True)]


def switch(cpu, at, prev, state, nxt, pname="a b", nname="c"):
    return (f"          <...>-{prev}     [00{cpu}] {at:.6f}: sched_switch: prev_comm={pname} prev_pid={prev} prev_prio=120 "
            f"prev_state={state} ==> next_comm={nname} next_pid={nxt} next_prio=120")


def waking(cpu, at, tid, by=0):
    return f"          <idle>-{by}     [00{cpu}] {at:.6f}: sched_waking: comm=c pid={tid} prio=120 target_cpu=001"


def reading(*trace):
    r = wd.Reading(game={100}, sound={101}, trace=list(trace))
    r.threads = wd.parse_threads(THREADS)
    return r


def test_a_wake_lasts_until_the_thread_runs():
    f = wd.analyse(reading(waking(0, 10.0, 100), switch(1, 10.0003, 0, "R", 100)))
    w = f.groups["game"]
    assert [round(x) for x in w.wake] == [300] and not w.put_off
    assert w.behind[1] == "idle core"


def test_the_first_of_two_wakes_counts():
    f = wd.analyse(reading(waking(0, 10.0, 100), waking(2, 10.001, 100), switch(1, 10.002, 300, "S", 100)))
    assert [round(x) for x in f.groups["game"].wake] == [2000]


def test_a_thread_taken_off_the_core_waits_too_and_says_behind_whom():
    f = wd.analyse(reading(switch(0, 10.0, 100, "R+", 300), switch(0, 10.008, 300, "S", 100, pname="lume (logd) x")))
    w = f.groups["game"]
    assert [round(x) for x in w.put_off] == [8000] and not w.wake
    assert round(w.behind[0]) == 8000 and w.behind[1] == "lume (logd) x"


def test_a_wake_while_it_still_runs_is_no_wait_but_one_before_it_sleeps_is():
    runs = wd.analyse(reading(waking(0, 10.0, 100), switch(1, 10.005, 100, "R", 300), switch(1, 10.006, 300, "S", 100)))
    assert not runs.groups["game"].wake and [round(x) for x in runs.groups["game"].put_off] == [1000]
    before = switch(1, 9.9, 0, "R", 100)
    sleeps = wd.analyse(reading(before, waking(0, 10.0, 100), switch(1, 10.001, 100, "S", 300), switch(1, 10.002, 300, "S", 100)))
    assert [round(x) for x in sleeps.groups["game"].wake] == [2000]
    # it went on running, slept, and another wake came two seconds later: only that one counts
    later = wd.analyse(reading(before, waking(0, 10.0, 100), switch(1, 10.5, 100, "S", 0), waking(0, 12.0, 100), switch(1, 12.0001, 0, "R", 100)))
    assert [round(x) for x in later.groups["game"].wake] == [100]


def test_groups_of_the_threads():
    r = reading()
    names = {100: "game", 102: "game", 101: "sound", 200: "launcher", 201: "launcher", 300: "services",
             41: "video", 42: "kernel", 43: "kernel", 44: "video"}
    for tid, g in names.items():
        assert wd.group_of(tid, r.threads[tid].name, r) == g, tid
    assert wd.group_of(999, "kworker/2:3", r) == "kernel" and wd.group_of(998, "sleep", r) == "services"


@pytest.mark.parametrize("work,group", [("drm_sched_run_job_work", "video"), ("commit_work", "video"), ("vmstat_update", "kernel"),
                                        ("sun4i_usb_phy0_id_vbus_det_scan", "kernel")])
@pytest.mark.parametrize("sep", ["=", " "])
def test_a_kworker_is_of_what_it_woke_up_for(work, group, sep):
    run = f"  kworker/u16:1-40     [001] 10.000200: workqueue_execute_start: work struct 00000000: function{sep}{work}"
    f = wd.analyse(reading(waking(0, 10.0, 40), switch(1, 10.0001, 0, "R", 40, nname="kworker/u16:1"), run,
                           run.replace(work, "other_work"), switch(1, 10.0003, 40, "I", 0, pname="kworker/u16:1")))
    assert [round(x) for x in f.groups[group].wake] == [100]
    assert sum(len(w.wake) for w in f.groups.values()) == 1


def test_a_kworker_without_work_is_counted_once():
    f = wd.analyse(reading(waking(0, 10.0, 40), switch(1, 10.0001, 0, "R", 40, nname="kworker/u16:1"),
                           switch(1, 10.0003, 40, "I", 0, pname="kworker/u16:1")))
    assert len(f.groups["kernel"].wake) == 1


def test_who_still_waits_at_the_end_is_said():
    assert wd.analyse(reading(waking(0, 10.0, 100), switch(1, 10.1, 0, "R", 300))).unfinished == 1


def test_the_report_says_which_thread_is_the_first_of_the_game():
    r = reading(waking(0, 10.0, 100), switch(1, 10.0003, 0, "R", 100), waking(0, 10.001, 102), switch(2, 10.002, 0, "R", 102))
    r.marks = with_cycles(1, 1, 1).marks
    text = wd.report(r, wd.analyse(r))
    assert "| game: retroarch (first thread), nice -5 |" in text and "| game: retro:gl0, nice 0 |" in text


def test_an_unknown_switch_and_an_empty_trace_are_errors():
    with pytest.raises(wd.WakeError, match="does not read"):
        wd.analyse(reading("  x-1 [000] 1.000000: sched_switch: other text"))
    with pytest.raises(wd.WakeError, match="empty"):
        wd.analyse(reading("# tracer: nop"))


def test_percentiles():
    v = [float(x) for x in range(1, 101)]
    assert (wd.percentile(v, 50), wd.percentile(v, 99), wd.percentile(v, 100)) == (50, 99, 100)
    assert wd.percentile([7.0], 99) == 7 and wd.percentile([], 50) == 0


def test_the_nice_and_the_policy_are_read_with_a_name_with_spaces():
    t = wd.parse_threads([stat(1, 2, "a) b (c", nice=-10, policy=1)])[2]
    assert (t.tgid, t.name, t.nice, t.policy, t.kernel) == (1, "a) b (c", -10, 1, False)


def test_weight_is_counted_in_cycles():
    a = wd.Mark(0.0, [0, 0], 0, {600000: 0, 1200000: 0}, 0, (0.0, 0))
    b = wd.Mark(10.0, [500, 500], 1000, {600000: 500, 1200000: 500}, 300, (10.0, 600))
    w = wd.window(a, b)
    assert (w.busy, w.mhz, w.mcycles, w.switches, w.game_ms, w.fps) == (100, 900, 900, 100, 300, 60)


# --- the script on a fake tree --------------------------------------------------------------

@pytest.fixture
def tree(tmp_path):
    """The trace files as plain ones: a fake mkdir fills the instance and a fake rmdir removes it."""
    t = tmp_path / "root/sys/kernel/tracing"
    (t / "instances").mkdir(parents=True)
    p = tmp_path / "root/proc/300/task/300"
    p.mkdir(parents=True)
    (p / "stat").write_text(stat(300, 300, "logd").split(":", 1)[1] + "\n")
    (tmp_path / "root/proc/uptime").write_text("5.00 1.00\n")
    (tmp_path / "root/proc/stat").write_text("cpu0 1 2 3 4 5 6 7 8\nctxt 9\n")
    bin_ = tmp_path / "bin"
    bin_.mkdir()
    (bin_ / "mkdir").write_text(
        '#!/bin/sh\n[ -d "$1" ] && exit 1\n/bin/mkdir -p "$1/options" "$1/per_cpu/cpu0" '
        '"$1"/events/sched/sched_waking "$1"/events/sched/sched_wakeup_new "$1"/events/sched/sched_switch '
        '"$1"/events/workqueue/workqueue_execute_start\n'
        'printf "overrun: ${LOST:-0}\\ndropped events: 0\\n" > "$1/per_cpu/cpu0/stats"\n'
        'i=0 ; while [ $i -lt ${LINES_:-1} ]; do echo "  a-1 [000] 1.000000: sched_waking: comm=c pid=300 prio=1 target_cpu=0" ; i=$((i+1)) ; done > "$1/trace"\n')
    (bin_ / "rmdir").write_text(f'#!/bin/sh\ncp "$1/tracing_on" "{tmp_path}/last"\nrm -r "$1"\n')
    for f in bin_.iterdir():
        f.chmod(0o755)
    return tmp_path


def start(tree, seconds=1, **env):
    return subprocess.Popen(["sh", "-c", wd.script(seconds, root=f"{tree}/root")], stdout=subprocess.PIPE, text=True,
                            env={**os.environ, "PATH": f"{tree}/bin:{os.environ['PATH']}", **env})


def gone(tree, within=8.0):
    end = time.monotonic() + within
    while list((tree / "root/sys/kernel/tracing/instances").iterdir()):
        assert time.monotonic() < end, "the trace stayed on"
        time.sleep(0.05)
    assert (tree / "last").read_text().strip() == "0"


def test_the_script_answers_and_leaves_nothing(tree):
    out, _ = start(tree).communicate(timeout=30)
    r = wd.parse(out)
    assert set(r.marks) == set("abcdef") and len(r.trace) == 1 and r.threads[300].name == "logd"
    gone(tree, 0.1)


def test_the_sound_thread_is_the_one_that_waits_for_the_sound_file(tree):
    """A program with one thread in a poll of a file named like a sound device, and one in another poll."""
    p = tree / "root/proc/300"
    for tid, address, number in ((300, 64, 5), (301, 128, 6)):
        d = p / f"task/{tid}"
        d.mkdir(exist_ok=True)
        (d / "stat").write_text(stat(300, tid, "retroarch").split(":", 1)[1] + "\n")
        (d / "wchan").write_text("poll_schedule_timeout")
        (d / "syscall").write_text(f"168 {hex(address)} 0x1 0x64 0x0 0x0 0x0 0xbe 0xb6\n")
    memory = bytearray(256)
    memory[64:68], memory[128:132] = (5).to_bytes(4, "little"), (6).to_bytes(4, "little")
    (p / "mem").write_bytes(bytes(memory))
    (p / "fd").mkdir()
    (p / "fd/5").symlink_to("/dev/input/event0")
    (p / "fd/6").symlink_to("/dev/snd/pcmC0D0p")
    group = tree / "root/sys/fs/cgroup/lume/game-1"
    group.mkdir(parents=True)
    (group / "cgroup.procs").write_text("300\n")
    out, _ = start(tree).communicate(timeout=60)
    r = wd.parse(out)
    assert r.game == {300} and r.sound == {301}


def test_the_events_are_armed_only_for_the_window_in_the_middle():
    order = [wd.SCRIPT.index(x) for x in ("mark a;", "arm 1\n", "mark c\n", "mark d\n", "arm 0\n", "mark e;")]
    assert order == sorted(order)


def with_cycles(*busy):
    r = wd.Reading()
    for (a, b), n in zip(("ab", "cd", "ef"), busy):
        r.marks[a] = wd.Mark(0.0, [0], 0, {1000000: 0})
        r.marks[b] = wd.Mark(10.0, [n], 0, {1000000: 1000})
    return r


def test_the_weight_is_only_said_when_it_shows():
    assert "weighs +100.0 Mcycles/s (+100.0%)" in wd.weights(with_cycles(100, 200, 100))
    assert "does not show" in wd.weights(with_cycles(100, 160, 200))
    played = with_cycles(100, 200, 100)
    played.game = {100}
    assert "the trace weighs +" not in wd.weights(played) and "untraced" in wd.weights(played)
    alone = wd.weights(with_cycles(100, 200, 100), armed=False)
    assert "weigh" not in alone and "| on |" not in alone


def test_a_reading_without_the_trace_never_arms_it():
    assert "\narm 1\n" in wd.script(5) and "\narm 1\n" not in wd.script(5, armed=False)


def test_lost_events_are_an_error(tree):
    out, _ = start(tree, LOST="3").communicate(timeout=30)
    with pytest.raises(wd.WakeError, match="lost events"):
        wd.parse(out)


@pytest.mark.parametrize("sig", [signal.SIGTERM, signal.SIGHUP, signal.SIGINT])
def test_a_signal_turns_it_off(tree, sig):
    p = start(tree)
    p.stdout.readline()         # it is on its way: the instance exists
    p.send_signal(sig)
    p.wait(timeout=10)
    gone(tree)


def test_a_closed_connection_turns_it_off(tree):
    p = start(tree, LINES_="60000")
    p.stdout.readline()
    p.stdout.close()
    p.wait(timeout=30)
    gone(tree)


def test_the_guard_turns_it_off_when_the_script_is_killed(tree, monkeypatch):
    text = wd.script(1, root=f"{tree}/root")
    assert "-ge 123 ]" in text
    p = subprocess.Popen(["sh", "-c", text.replace("-ge 123 ]", "-ge 5 ]")], stdout=subprocess.PIPE, text=True,
                         env={**os.environ, "PATH": f"{tree}/bin:{os.environ['PATH']}"})
    p.stdout.readline()
    p.kill()
    p.wait()
    gone(tree, 12)


def test_a_second_reading_is_refused(tree):
    (tree / f"root/sys/kernel/tracing/instances/{wd.INSTANCE}").mkdir()
    out, _ = start(tree).communicate(timeout=10)
    with pytest.raises(wd.WakeError, match="another reading"):
        wd.parse(out)
    assert (tree / f"root/sys/kernel/tracing/instances/{wd.INSTANCE}").is_dir()


@pytest.mark.parametrize("bad", [0, 61])
def test_the_window_has_limits(bad):
    with pytest.raises(wd.WakeError):
        wd.script(bad)
