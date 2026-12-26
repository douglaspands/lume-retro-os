"""Unit tests of `lume dev run` with a fake console and a fake clock: no device, no ssh."""
import re

import pytest

from lume_tool import dev, dev_run, scripts

SECRET = "Secret Game Title"


class Clock:
    def __init__(self):
        self.t = 0.0

    def now(self):
        return self.t

    def sleep(self, s):
        self.t += s


class FakeConsole:
    """Answers the remote commands of the runner. `lines` is the events.log content; the
    fake does NOT cut `content=` (as a broken console filter would), so the local guard is
    what the tests exercise."""

    def __init__(self, lines=(), processes=()):
        self.lines = list(lines)
        self.rotated = []            # the events.1.log content
        self.pending = []             # the RAM events.pending content
        self.processes = set(processes)
        self.cmds = []
        self.keys = []
        self.probe_answers = [True]
        self.probe_calls = 0
        self.drops = 0

    def __call__(self, cmd):
        self.cmds.append(cmd)
        if cmd == dev_run.pending_command():
            return "\n".join(self.pending) + "\n"
        if cmd == dev_run.count_command():
            return f"{len(self.lines)}\n"
        m = re.search(r"-v s=(\d+)", cmd)
        if m:
            skip = int(m.group(1))
            if dev_run.EVENTS_ROTATED in cmd:
                return "\n".join(self.rotated[skip:] + [f"{dev_run.COUNT_MARK}{len(self.rotated)}"])
            return "\n".join(self.lines[skip:] + [f"{dev_run.COUNT_MARK}{len(self.lines)}"])
        m = re.match(r"pidof (\S+) ", cmd)
        if m:
            return "present\n" if m.group(1) in self.processes else "absent\n"
        if dev_run.TEST_WAKE_FILE in cmd and dev_run.SLEEP_REQUEST in cmd:
            return ""
        raise AssertionError(cmd)

    def probe(self):
        idx = min(self.probe_calls, len(self.probe_answers) - 1)
        self.probe_calls += 1
        return self.probe_answers[idx]

    def drop_channel(self):
        self.drops += 1


def make(text, console=None, clock=None, **kw):
    script = scripts.loads(text)
    clock = clock or Clock()
    console = console or FakeConsole()
    ctx = dev_run.Context("h", run=console, sleep=clock.sleep, now=clock.now,
                          keys=lambda seq: console.keys.append(seq),
                          probe=console.probe, drop_channel=console.drop_channel, **kw)
    return script, ctx, console, clock


def hdr(extra="", consoles='["ga36"]'):
    return f'consoles = {consoles}\n{extra}'


def test_all_steps_pass_exit_0(capsys):
    script, ctx, console, _ = make(hdr('''
[[step]]
name = "open the menu"
type = "keys"
sequence = "fn+start"
[[step]]
name = "ui is up"
type = "wait_process"
process = "lume-launcher"
state = "present"
'''), console=FakeConsole(processes={"lume-launcher"}))
    assert dev_run.run_script(script, ctx, "ga36") == 0
    assert capsys.readouterr().out.splitlines() == [
        "passo 1 open the menu: ok", "passo 2 ui is up: ok"]
    assert console.keys == ["fn+start"]


def test_step_that_times_out_fails_and_stops(capsys):
    script, ctx, console, clock = make(hdr('''
[[step]]
name = "never happens"
type = "wait_event"
pattern = "boot OK nothing"
timeout = 3
[[step]]
name = "after"
type = "keys"
sequence = "a"
'''))
    assert dev_run.run_script(script, ctx, "ga36") == 1
    out = capsys.readouterr().out
    assert out.startswith("passo 1 never happens: FALHOU (timeout after 3s")
    assert "passo 2" not in out
    assert console.keys == []
    assert clock.t >= 3


def test_wrong_console_is_refused_before_any_button(capsys):
    script, ctx, console, _ = make(hdr('''
[[step]]
name = "press"
type = "keys"
sequence = "a"
'''))
    assert dev_run.run_script(script, ctx, "r36s") == 1
    cap = capsys.readouterr()
    assert "script is for ga36, not r36s" in cap.err
    assert cap.out == ""
    assert console.keys == [] and console.cmds == []


def test_events_before_the_start_are_ignored_and_content_is_cut(capsys):
    old = "2026-11-09T21:00:00 3 game OK opened: core=X content=" + SECRET
    console = FakeConsole(lines=[old])
    script, ctx, _, _ = make(hdr('''
[[step]]
name = "old one must not match"
type = "wait_event"
pattern = "opened"
timeout = 2
'''), console=console)
    assert dev_run.run_script(script, ctx, "ga36") == 1       # the old line is not seen
    capsys.readouterr()

    class Appending(FakeConsole):
        def __call__(self, cmd):
            if "awk" in cmd:
                self.lines.append("2026-11-09T21:10:00 4 game OK opened: core=X content="
                                  + SECRET)
            return super().__call__(cmd)

    c2 = Appending(lines=[old])
    script, ctx, _, _ = make(hdr('''
[[step]]
name = "new one matches"
type = "wait_event"
pattern = "opened: core=X$"
category = "game"
'''), console=c2)
    assert dev_run.run_script(script, ctx, "ga36") == 0       # matched only after the cut
    cap = capsys.readouterr()
    assert SECRET not in cap.out + cap.err


def test_cut_content_and_remote_command_filter():
    assert dev_run.cut_content("t 1 game OK opened: core=X content=A B") == \
        "t 1 game OK opened: core=X"
    assert "content=" in dev_run.events_command(5) and "NR > s" in dev_run.events_command(5)


def _wait(pattern, timeout=2, category=None):
    cat = f'category = "{category}"\n' if category else ""
    return hdr(f'''
[[step]]
name = "w"
type = "wait_event"
pattern = "{pattern}"
timeout = {timeout}
{cat}''')


def test_the_last_lines_before_a_rotation_are_seen():
    """The end of the game went to the old file, and the log rotated before the next poll."""
    old = [f"2026-11-09T21:00:0{n} 3 usb OK line {n}" for n in range(4)]

    class Rotating(FakeConsole):
        def __call__(self, cmd):
            if "awk" in cmd and not self.rotated and "events.log" in cmd:
                self.rotated = [*self.lines, "2026-11-09T21:10:00 4 game OK ngpc end=quit-combo"]
                self.lines = ["2026-11-09T21:10:01 4 power OK new file"]
            return super().__call__(cmd)

    script, ctx, _, _ = make(_wait(r"ngpc .*end="), console=Rotating(lines=old))
    assert dev_run.run_script(script, ctx, "ga36") == 0


def test_event_only_in_pending_is_seen_and_cut(capsys):
    class Appending(FakeConsole):
        def __call__(self, cmd):
            if "awk -v" in cmd and not self.pending:
                self.pending.append("2026-11-17T10:00:00 4 game OK nes retroarch fceumm "
                                    "start content=" + SECRET)
            return super().__call__(cmd)

    script, ctx, _, _ = make(_wait("nes retroarch fceumm start$", category="game"),
                             console=Appending())
    assert dev_run.run_script(script, ctx, "ga36") == 0
    cap = capsys.readouterr()
    assert SECRET not in cap.out + cap.err


def test_event_in_pending_then_drained_is_counted_once():
    line = "2026-11-17T10:00:00 4 game OK nes retroarch fceumm start"
    console = FakeConsole()
    script, ctx, _, _ = make(_wait("x", timeout=1), console=console)
    assert dev_run.run_script(script, ctx, "ga36") == 1
    console.pending.append(line)
    assert dev_run.read_new_events(ctx) == [line]
    console.pending.clear()                 # drained to the card log
    console.lines.append(line)
    assert dev_run.read_new_events(ctx) == []
    assert dev_run.read_new_events(ctx) == []


def test_lines_before_the_start_in_either_file_never_match():
    old_log = "2026-11-17T09:00:00 4 game OK nes retroarch fceumm start"
    old_pend = "2026-11-17T09:59:00 4 game OK nes retroarch fceumm exit=0 end=normal secs=3"
    console = FakeConsole(lines=[old_log])
    console.pending.append(old_pend)
    script, ctx, _, _ = make(_wait("game OK", timeout=2), console=console)
    assert dev_run.run_script(script, ctx, "ga36") == 1
    # the pending line is drained into the log after the start: still the baseline
    console.pending.clear()
    console.lines.append(old_pend)
    assert dev_run.read_new_events(ctx) == []


def test_pending_command_cuts_content_on_the_console():
    cmd = dev_run.pending_command()
    assert "content=" in cmd and dev_run.EVENTS_PENDING in cmd


def test_patterns_of_the_lume_run_lines():
    import re as _re
    start = "2026-11-17T10:00:00 4 game OK nes retroarch fceumm start"
    end_ok = "2026-11-17T10:05:00 4 game OK nes retroarch fceumm exit=0 end=quit-combo secs=9"
    end_fail = "2026-11-17T10:05:00 4 game FAIL nes retroarch - exit=1 end=normal secs=2"
    bad = "2026-11-17T10:00:00 4 game FAIL nes retroarch fceumm start-failed no core"
    o = _re.compile(dev_run.opened_pattern("nes"))
    assert o.search(start) and not o.search(end_ok) and not o.search(bad)
    assert not _re.search(dev_run.opened_pattern("snes"), start)
    assert not _re.search(dev_run.opened_pattern("gb"), start.replace("nes", "gba"))
    assert _re.search(dev_run.start_failed_pattern("nes"), bad)
    c = _re.compile(dev_run.closed_pattern("nes"))
    assert c.search(end_ok) and c.search(end_fail) and not c.search(start)
    assert not _re.search(dev_run.closed_pattern("snes"), end_ok)
    assert _re.search(dev_run.closed_pattern(None), end_ok)


def test_failure_reason_never_carries_a_log_line(capsys):
    console = FakeConsole()
    script, ctx, _, _ = make(hdr('''
[[step]]
name = "wait"
type = "wait_event"
pattern = "zzz"
timeout = 1
'''), console=console)

    class Noisy(FakeConsole):
        def __call__(self, cmd):
            if "awk" in cmd:
                return f"t 1 game OK x content={SECRET}\n{dev_run.COUNT_MARK}0\n"
            return super().__call__(cmd)

    script, ctx, _, _ = make(hdr('''
[[step]]
name = "wait"
type = "wait_event"
pattern = "zzz"
timeout = 1
'''), console=Noisy())
    assert dev_run.run_script(script, ctx, "ga36") == 1
    cap = capsys.readouterr()
    assert SECRET not in cap.out + cap.err


def test_sh_exit_code_and_process_absent(capsys):
    script, ctx, _, _ = make(hdr('''
[[step]]
name = "fails"
type = "sh"
command = "false"
'''), sh=lambda cmd, t: 3)
    assert dev_run.run_script(script, ctx, "ga36") == 1
    assert "passo 1 fails: FALHOU (exit 3)" in capsys.readouterr().out
    script, ctx, _, _ = make(hdr('''
[[step]]
name = "gone"
type = "wait_process"
process = "retroarch"
state = "absent"
'''))
    assert dev_run.run_script(script, ctx, "ga36") == 0


def test_keys_error_and_overrun_fail(capsys):
    def boom(seq):
        raise dev.DevError("ssh to the console failed")

    script, ctx, _, _ = make(hdr('''
[[step]]
name = "press"
type = "keys"
sequence = "a"
'''))
    ctx.keys = boom
    assert dev_run.run_script(script, ctx, "ga36") == 1
    assert "FALHOU (ssh to the console failed)" in capsys.readouterr().out
    script, ctx, _, clock = make(hdr('''
[[step]]
name = "slow"
type = "keys"
sequence = "a"
timeout = 5
'''))
    ctx.keys = lambda seq: clock.sleep(9)
    assert dev_run.run_script(script, ctx, "ga36") == 1
    assert "FALHOU (timeout after 5s)" in capsys.readouterr().out


def test_shot_result_and_hooks(capsys):
    script, ctx, _, _ = make(hdr('''
[[step]]
name = "look"
type = "shot"
screen = "home"
'''), shot=lambda s: (False, "12 of 100 pixels differ"))
    assert dev_run.run_script(script, ctx, "ga36") == 1
    assert "FALHOU (12 of 100 pixels differ)" in capsys.readouterr().out
    opened = []
    console = FakeConsole()

    def open_game(s, p):
        opened.append((s, p))
        console.lines.append("2026-11-09T21:10:00 4 game OK nes retroarch fceumm start "
                             "content=" + SECRET)

    script, ctx, _, _ = make(hdr('''
[[step]]
name = "open"
type = "open_game"
system = "nes"
position = 2
'''), console=console, open_game=open_game)
    assert dev_run.run_script(script, ctx, "ga36") == 0
    assert opened == [("nes", 2)]
    assert SECRET not in capsys.readouterr().out


def test_resolve_script(tmp_path):
    assert dev_run.resolve_script("smoke", tmp_path) == \
        tmp_path / "tests" / "device" / "scripts" / "smoke.toml"
    assert str(dev_run.resolve_script("a/b.toml", tmp_path)) == "a/b.toml"


def test_cmd_run_bad_script_is_a_dev_error(tmp_path):
    with pytest.raises(dev.DevError):
        dev_run.cmd_run("h", str(tmp_path / "missing.toml"), None)


def _suspend_script(wake_after=5, extra=""):
    return hdr(f'''
[[step]]
name = "suspend and wake"
type = "suspend"
wake_after = {wake_after}
{extra}''')


def test_suspend_step_arms_test_wake_and_waits_for_return(capsys):
    class SuspendConsole(FakeConsole):
        def __call__(self, cmd):
            if dev_run.TEST_WAKE_FILE in cmd and dev_run.SLEEP_REQUEST in cmd:
                self.cmds.append(cmd)
                return ""
            return super().__call__(cmd)

        def probe(self):
            idx = self.probe_calls
            self.probe_calls += 1
            # Still shutting down on call 0, asleep on calls 1..2, back on call 3
            if idx == 0:
                return True
            if idx in (1, 2):
                return False
            if idx == 3 and not any("test wake armed" in l for l in self.pending):
                self.pending.append("2026-11-21T10:00:01 10 sleep OK test wake armed 5")
                self.pending.append("2026-11-21T10:00:01 10 sleep OK suspend freeze")
                self.pending.append("2026-11-21T10:00:06 10 sleep OK resume after 5")
            return True

    console = SuspendConsole()
    script, ctx, _, clock = make(_suspend_script(5), console=console)
    assert dev_run.run_script(script, ctx, "ga36") == 0
    assert capsys.readouterr().out.splitlines() == ["passo 1 suspend and wake: ok"]
    suspend_cmds = [c for c in console.cmds if dev_run.SLEEP_REQUEST in c]
    assert len(suspend_cmds) == 1
    cmd = suspend_cmds[0]
    assert "chown 0:0" in cmd and "chmod 0600" in cmd and "printf '%s\\n' 5" in cmd
    assert f": > {dev_run.SLEEP_REQUEST}" in cmd
    assert console.drops == 2
    assert clock.t >= 2


def test_suspend_command_reads_the_sleep_state_or_the_old_status(tmp_path):
    """The remote check of lume-sleep (lume-integration 3.2): its state of the channel contract,
    or the private status of an image from before it; busy or unknown is refused (exit 3)
    before anything is written."""
    import subprocess

    run_dir = tmp_path / "run"
    sleep_dir = run_dir / "sleep"
    sleep_dir.mkdir(parents=True)
    cmd = dev_run.suspend_command(5).replace("/run/lume", str(run_dir))

    def run():
        return subprocess.run(["sh", "-c", cmd], capture_output=True, text=True)

    (sleep_dir / "state").write_text("version 1\nphase suspended\nseq 3\nmode freeze\npid 1\n")
    r = run()
    assert (r.returncode, r.stderr) == (3, "lume-sleep busy (suspended)\n")
    (sleep_dir / "state").write_text("version 2\nphase awake\n")
    r = run()
    assert (r.returncode, r.stderr) == (3, "lume-sleep state version 2 unknown\n")
    # an image from before the contract: the private one-line status
    (sleep_dir / "state").unlink()
    (run_dir / "sleep.status").write_text("suspending 4\n")
    r = run()
    assert (r.returncode, r.stderr) == (3, "lume-sleep busy (suspending 4)\n")
    assert not (sleep_dir / "suspend").exists()
    # awake: past the check (the root-only test-wake file is not possible here, or is written)
    (sleep_dir / "state").write_text("version 1\nphase awake\npid 1\n")
    assert run().returncode != 3


def test_suspend_fails_if_lume_sleep_command_fails(capsys):
    class BrokenConsole(FakeConsole):
        def __call__(self, cmd):
            if dev_run.SLEEP_REQUEST in cmd:
                raise dev.DevError("on the console, `...` failed (2): lume-sleep is not running")
            return super().__call__(cmd)

    script, ctx, _, _ = make(_suspend_script(5), console=BrokenConsole())
    assert dev_run.run_script(script, ctx, "ga36") == 1
    assert "lume-sleep is not running" in capsys.readouterr().out


def test_suspend_fails_when_console_stays_up(capsys):
    console = FakeConsole()
    console.probe_answers = [True]
    script, ctx, _, clock = make(_suspend_script(5), console=console)
    assert dev_run.run_script(script, ctx, "ga36") == 1
    out = capsys.readouterr().out
    assert "FALHOU (the console still answers" in out
    assert clock.t >= dev_run.SUSPEND_GONE_TIMEOUT


def test_suspend_fails_on_wake_timeout(capsys):
    console = FakeConsole()
    console.probe_answers = [False]
    script, ctx, _, clock = make(_suspend_script(5, "timeout = 4\n"), console=console)
    assert dev_run.run_script(script, ctx, "ga36") == 1
    assert "FALHOU (timeout after 4s waiting for the console to wake)" in capsys.readouterr().out
    assert clock.t >= 4


@pytest.mark.parametrize("events,expected", [
    (["2026-11-21T10:00:01 10 sleep FAIL test wake: mode 644 is not 0600, ignored"],
     "RTC test wake failed"),
    (["2026-11-21T10:00:01 10 sleep OK test wake armed 5",
      "2026-11-21T10:00:02 10 sleep FAIL suspend freeze: write /sys/power/state failed (Busy)"],
     "failed to suspend"),
    (["2026-11-21T10:00:01 10 sleep OK test wake armed 5",
      "2026-11-21T10:00:20 11 boot OK started: ga36 20261121"],
     "rebooted instead of resuming"),
    (["2026-11-21T10:00:06 10 sleep OK resume after 5"],
     "without confirming test wake armed"),
])
def test_suspend_fails_on_bad_sleep_events(capsys, events, expected):
    class EventConsole(FakeConsole):
        def __call__(self, cmd):
            if dev_run.SLEEP_REQUEST in cmd:
                self.cmds.append(cmd)
                return ""
            return super().__call__(cmd)

        def probe(self):
            idx = self.probe_calls
            self.probe_calls += 1
            if idx == 0:
                return False
            self.pending.extend(e for e in events if e not in self.pending)
            return True

    script, ctx, _, _ = make(_suspend_script(5), console=EventConsole())
    assert dev_run.run_script(script, ctx, "ga36") == 1
    out = capsys.readouterr().out
    assert expected in out
    assert "2026-11-21" not in out   # raw log lines are never leaked


def test_suspend_default_hooks_wire_remote(monkeypatch):
    from lume_tool import push
    seen = []

    class FakeRemote:
        def __init__(self, host):
            seen.append(("init", host))

        def answers(self):
            seen.append(("answers", None))
            return True

        def drop_channel(self):
            seen.append(("drop", None))

    monkeypatch.setattr(push, "Remote", FakeRemote)
    ctx = dev_run.Context("10.55.0.1")
    ctx.drop_channel()
    assert ctx.probe() is True
    assert ("drop", None) in seen and ("answers", None) in seen
