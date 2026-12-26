"""`lume dev run <script>`: run a device test script over the cable (virtual-gamepad D4).

The script format is frozen in lume_tool.scripts. Steps run in order, each with its own timeout;
one line per step on stdout, in this exact (user-facing, Portuguese) form:

    passo <n> <name>: ok
    passo <n> <name>: FALHOU (<reason>)

The run stops at the first failed step (the later ones depend on the earlier) and the exit
code is 0 only if every step passed. The console on the cable is identified and checked
against the script's `consoles` BEFORE the first step, so no button reaches the wrong one.

Step types:
- keys: `dev keys` (cmd_keys); fails on a console error or when it overran its timeout.
- play: replays a `.evrec` (node 2.2 `dev play`); handler hook `ctx.play`.
- wait_event: polls events.log (past the start offset) plus the RAM events.pending (every
  ~1 s, deduplicated by cut line) for a line written after the run
  started, matching `pattern` (regex, search) and `category` (3rd field) if given.
- wait_process: polls `pidof` until the process is present/absent.
- shot: `dev shot --compare <screen>` (reference capture within tolerance).
- sh: command as root; passes on exit 0 (its output is not printed).
- push_love: packs a game directory of tests/device/ into a reproducible .love
  (lume_tool.lovepack) and writes it to `dest` on the console; hook `ctx.push_love`.
- open_game / close_game: hooks `ctx.open_game` / `ctx.close_game` (lume_tool.dev_game: the
  button sequence), then wait for the lume-run lines within the step timeout: open = `game OK <system> ...
  start` (fails fast on `game FAIL <system> ... start-failed`), close = `game OK|FAIL
  <system> ... end=` (either means the game ended).
- suspend: creates `/run/lume/sleep.test-wake` (root:0, 0600) with `wake_after`, requests
  suspend in `/run/lume/sleep/suspend`, drops the SSH master channel, waits for the console
  to go down and return over SSH, and confirms `sleep OK test wake armed <wake_after>` and
  `sleep OK resume after`.

Privacy: a game name only exists in events.log after `content=`. The filter that cuts every
line at ` content=` runs ON THE CONSOLE (awk), and again locally as a second guard, so the
name never crosses the cable nor reaches any output of this tool. Matching sees only the cut
line, and no line is ever printed (a failure reason names the pattern, never a log line).
"""
from __future__ import annotations

import contextlib
import io
import re
import shlex
import subprocess
import sys
import time
from dataclasses import dataclass, field
from pathlib import Path

from lume_tool import dev, dev_game, lovepack, scripts

EVENTS_LOG = "/storage/logs/events.log"
EVENTS_ROTATED = "/storage/logs/events.1.log"
POLL_S = 1.0
COUNT_MARK = "@@count "
GAME_CATEGORY = "game"
SLEEP_CATEGORY = "sleep"
EVENTS_PENDING = "/run/lume/logs/events.pending"
TEST_WAKE_FILE = "/run/lume/sleep.test-wake"
SLEEP_DIR = "/run/lume/sleep"
# lume-sleep's state of the channel contract (lume-integration 3.2), and the private status an
# image from before it is read by
SLEEP_STATE = f"{SLEEP_DIR}/state"
SLEEP_STATUS_OLD = "/run/lume/sleep.status"
SLEEP_REQUEST = f"{SLEEP_DIR}/suspend"
SUSPEND_GONE_TIMEOUT = 20.0


# lume-run lines (lume/lume-run/src/events.rs), after the PC-side cut at ` content=`:
#   <time> <boot> game OK <system> <runner> <core> start
#   <time> <boot> game OK|FAIL <system> <runner> <core> exit=<..> end=<..> secs=<n>
#   <time> <boot> game FAIL <system> <runner> <core> start-failed ...
def opened_pattern(system: str) -> str:
    return rf"\bOK {re.escape(system)} .*\bstart$"


def start_failed_pattern(system: str) -> str:
    return rf"\bFAIL {re.escape(system)} .*\bstart-failed\b"


def closed_pattern(system: str | None) -> str:
    sysre = re.escape(system) if system else r"\S+"
    return rf"\b(OK|FAIL) {sysre} .*\bend="


class StepFailed(Exception):
    """A step did not pass; the message is the reason printed in `FALHOU (...)`."""


def cut_content(line: str) -> str:
    """Drop `content=...` (and the space before it) from an events.log line."""
    return re.sub(r"\s*content=.*", "", line)


def events_command(skip: int, log: str = EVENTS_LOG) -> str:
    """Remote command: the events.log lines after the first `skip`, cut at ` content=` on the
    console, then a closing `@@count <total lines>` marker. A log that is gone for a moment
    (rotated to events.1.log between two polls, GA36 2026-11-20) reads as nothing new: no
    marker, so the offset stays and the next poll sees the new file."""
    return (f"awk -v s={int(skip)} 'NR > s {{ sub(/ ?content=.*/, \"\"); print }} "
            f"END {{ print \"{COUNT_MARK}\" NR }}' {log} 2>/dev/null || true")


def pending_command() -> str:
    """Remote command: the RAM events.pending lines (not yet drained to the card log), cut at
    ` content=` on the console. The file may be absent or shrink between polls."""
    # `|| true`: the logd drains the file to the card between two polls, and awk on a file that
    # is gone for a moment must read as "nothing pending", not stop the run (GA36, 2026-11-20)
    return f"awk '{{ sub(/ ?content=.*/, \"\"); print }}' {EVENTS_PENDING} 2>/dev/null || true"


def count_command() -> str:
    return f"wc -l < {EVENTS_LOG} 2>/dev/null || echo 0"


def process_command(name: str) -> str:
    return f"pidof {shlex.quote(name)} >/dev/null 2>&1 && echo present || echo absent"


def test_wake_armed_pattern(wake_after: int) -> str:
    return rf"\bOK test wake armed {int(wake_after)}$"


def resume_after_pattern() -> str:
    return r"\bOK resume after \d+$"


def suspend_command(wake_after: int) -> str:
    """Remote command: check lume-sleep is active and awake, write /run/lume/sleep.test-wake
    atomically as root (0600), and trigger suspend."""
    secs = int(wake_after)
    if secs < 1:
        raise ValueError(f"wake_after must be >= 1, got {wake_after!r}")
    tmp = "/run/lume/.sleep.test-wake.tmp.$$"
    # the phase from lume-sleep's state (the channel contract, `version 1`); an image from before
    # lume-integration 3.2 has only its private one-line status
    return (
        f"test -d {SLEEP_DIR} || {{ echo 'lume-sleep is not running' >&2; exit 2; }}; "
        f"if [ -f {SLEEP_STATE} ]; then "
        "ver= st=; "
        "while read -r k v; do case $k in version) ver=$v ;; phase) st=$v ;; esac; "
        f"done < {SLEEP_STATE}; "
        "[ \"$ver\" = 1 ] || { echo \"lume-sleep state version $ver unknown\" >&2; exit 3; }; "
        "[ \"$st\" = awake ] || { echo \"lume-sleep busy ($st)\" >&2; exit 3; }; "
        f"elif [ -f {SLEEP_STATUS_OLD} ]; then "
        f"st=$(cat {SLEEP_STATUS_OLD} 2>/dev/null); "
        "[ \"$st\" = awake ] || { echo \"lume-sleep busy ($st)\" >&2; exit 3; }; "
        "fi; "
        f"umask 077 && printf '%s\\n' {secs} > {tmp} && "
        f"chown 0:0 {tmp} && chmod 0600 {tmp} && mv -f {tmp} {TEST_WAKE_FILE} || "
        f"{{ rm -f {tmp}; exit 1; }}; "
        f": > {SLEEP_REQUEST}"
    )


@dataclass
class Context:
    """Everything a step handler needs; every console action is injectable for the tests."""
    host: str
    run: object = None            # run(cmd) -> stdout, raises DevError on failure
    sleep: object = time.sleep
    now: object = time.monotonic
    keys: object = None           # keys(sequence)
    sh: object = None             # sh(command, timeout) -> exit code
    shot: object = None           # shot(screen) -> (ok, detail)
    play: object = None           # play(recording)
    open_game: object = None      # open_game(system, position)   (node 3.2)
    close_game: object = None     # close_game()                  (node 3.2)
    home: object = None           # home(): Dock focused on Favorites
    push_love: object = None      # push_love(source, dest): pack a game dir and send it
    probe: object = None          # probe() -> bool: whether the console answers SSH (no mux)
    drop_channel: object = None   # drop_channel(): close shared SSH master around suspend
    console: str | None = None    # ga36 | r36s, the console that answered (for play)
    start_lines: int = 0          # events.log line count when the run started
    seen: int = field(default=0)  # lines already read by wait_event
    seen_lines: set = field(default_factory=set)   # cut lines already processed or baseline
    last_system: str | None = None   # system of the last open_game (close_game matches it)
    game_end: str | None = None      # OK | FAIL of the last close_game

    def __post_init__(self):
        from lume_tool.push import Remote

        host = self.host
        self.run = self.run or (lambda c: dev.run_capture(host, c))
        self.keys = self.keys or (
            lambda seq: dev.cmd_keys(host, seq, dev.HOLD_MS, dev.GAP_MS))
        self.sh = self.sh or self._default_sh
        self.shot = self.shot or self._default_shot
        self.play = self.play or self._default_play
        self.push_love = self.push_love or self._default_push_love
        self.probe = self.probe or (lambda: Remote(host).answers())
        self.drop_channel = self.drop_channel or (lambda: Remote(host).drop_channel())
        games = dev_game.GameDriver(self.run, lambda seq: self.keys(seq),
                                    sleep=lambda s: self.sleep(s), now=lambda: self.now())
        self.open_game = self.open_game or games.open
        self.close_game = self.close_game or games.close
        self.home = self.home or games.home
        self.seen = self.start_lines

    def _default_sh(self, command: str, timeout: float) -> int:
        try:
            r = subprocess.run(dev.ssh_argv(self.host, command), stdin=subprocess.DEVNULL,
                               capture_output=True, timeout=timeout)
        except subprocess.TimeoutExpired:
            raise StepFailed(f"timeout after {timeout:g}s") from None
        return r.returncode

    def _default_shot(self, screen: str):
        out, err = io.StringIO(), io.StringIO()
        with contextlib.redirect_stdout(out), contextlib.redirect_stderr(err):
            rc = dev.cmd_shot_screen(self.host, screen, update=False)
        return rc == 0, (err.getvalue() or out.getvalue()).strip()

    def _default_push_love(self, source: str, dest: str):
        try:
            data = lovepack.build_love(dev.REPO_ROOT / source)
        except (lovepack.LovePackError, OSError) as e:
            raise StepFailed(str(e)) from None
        rc, out = dev._ssh_send(self.host)(f"cat > {shlex.quote(dest)}", data)
        if rc != 0:
            raise StepFailed(f"could not send the game: {out.strip()}")

    def _default_play(self, recording: str):
        # `dev play` (node 2.2): it refuses a recording of the other console before sending
        console = self.console or dev.which_console(self.host, None)
        out, err = io.StringIO(), io.StringIO()
        with contextlib.redirect_stdout(out), contextlib.redirect_stderr(err):
            try:
                rc = dev.cmd_play(self.host, console, dev.REPO_ROOT / recording)
            except dev.DevError as e:
                raise StepFailed(str(e)) from None
        if rc != 0:
            raise StepFailed((err.getvalue() or out.getvalue()).strip() or f"exit {rc}")


# --- step handlers -----------------------------------------------------------------------

def _deadline(ctx: Context, step) -> float:
    return ctx.now() + step.timeout


def do_keys(ctx: Context, step) -> None:
    start = ctx.now()
    try:
        ctx.keys(step.fields["sequence"])
    except dev.DevError as e:
        raise StepFailed(str(e)) from None
    if ctx.now() - start > step.timeout:
        raise StepFailed(f"timeout after {step.timeout:g}s")


def do_play(ctx: Context, step) -> None:
    start = ctx.now()
    try:
        ctx.play(step.fields["recording"])
    except dev.DevError as e:
        raise StepFailed(str(e)) from None
    if ctx.now() - start > step.timeout:
        raise StepFailed(f"timeout after {step.timeout:g}s")


def read_pending(ctx: Context) -> list[str]:
    """The current RAM events.pending lines, each cut at `content=` on the console."""
    out = ctx.run(pending_command())
    return [ln for ln in (cut_content(x) for x in out.splitlines()) if ln.strip()]


def read_new_events(ctx: Context) -> list[str]:
    """The events not seen yet: events.log lines past the start offset plus the current
    events.pending, each cut at `content=`. A line already processed (or present in
    events.pending when the run started) is never returned again: it is deduplicated by its
    full cut line, which carries a timestamp and the boot number."""
    out = ctx.run(events_command(ctx.seen))
    lines = [cut_content(ln) for ln in out.splitlines()]
    rotated = []
    if lines and lines[-1].startswith(COUNT_MARK):
        try:
            total = int(lines.pop().removeprefix(COUNT_MARK))
        except ValueError:
            total = ctx.seen
        if total < ctx.seen:
            # the log rotated: the last lines of the old file may not have been read yet (R36S,
            # 2026-12-26: the end of a game was missed), then the new file from its start
            old = ctx.run(events_command(ctx.seen, EVENTS_ROTATED))
            rotated = [cut_content(ln) for ln in old.splitlines() if not ln.startswith(COUNT_MARK)]
            total = 0
        ctx.seen = total
    fresh = []
    for ln in rotated + lines + read_pending(ctx):
        if not ln.strip() or ln in ctx.seen_lines:
            continue
        ctx.seen_lines.add(ln)
        fresh.append(ln)
    return fresh


def do_wait_event(ctx: Context, step) -> None:
    wait_event(ctx, step, step.fields["pattern"], step.fields.get("category"))


def wait_event(ctx: Context, step, pattern_text: str, category: str | None,
               fail_pattern: str | None = None) -> str:
    """Poll the new events until one matches, within the step timeout; returns the matching
    (cut) line. A line matching `fail_pattern` fails the step at once."""
    pattern = re.compile(pattern_text)
    failing = re.compile(fail_pattern) if fail_pattern else None
    end = _deadline(ctx, step)
    while True:
        try:
            for line in read_new_events(ctx):
                parts = line.split()
                if category and (len(parts) < 3 or parts[2] != category):
                    continue
                if failing and failing.search(line):
                    raise StepFailed("the launcher reported start-failed")
                if pattern.search(line):
                    return line
        except dev.DevError as e:
            raise StepFailed(str(e)) from None
        if ctx.now() >= end:
            what = f"category {category}, " if category else ""
            raise StepFailed(f"timeout after {step.timeout:g}s waiting for an event "
                             f"({what}pattern {pattern_text})")
        ctx.sleep(POLL_S)


def do_wait_process(ctx: Context, step) -> None:
    want = step.fields["state"]
    name = step.fields["process"]
    end = _deadline(ctx, step)
    while True:
        try:
            state = ctx.run(process_command(name)).strip()
        except dev.DevError as e:
            raise StepFailed(str(e)) from None
        if state == want:
            return
        if ctx.now() >= end:
            raise StepFailed(f"timeout after {step.timeout:g}s: {name} still {state}")
        ctx.sleep(POLL_S)


def do_shot(ctx: Context, step) -> None:
    start = ctx.now()
    try:
        ok, detail = ctx.shot(step.fields["screen"])
    except dev.DevError as e:
        raise StepFailed(str(e)) from None
    if ctx.now() - start > step.timeout:
        raise StepFailed(f"timeout after {step.timeout:g}s")
    if not ok:
        raise StepFailed(detail or "screen differs from the reference")


def do_sh(ctx: Context, step) -> None:
    try:
        rc = ctx.sh(step.fields["command"], step.timeout)
    except dev.DevError as e:
        raise StepFailed(str(e)) from None
    if rc != 0:
        raise StepFailed(f"exit {rc}")


def do_push_love(ctx: Context, step) -> None:
    try:
        ctx.push_love(step.fields["source"], step.fields["dest"])
    except dev.DevError as e:
        raise StepFailed(str(e)) from None


def do_open_game(ctx: Context, step) -> None:
    try:
        ctx.open_game(step.fields["system"], step.fields["position"])
    except dev.DevError as e:
        raise StepFailed(str(e)) from None
    system = step.fields["system"]
    ctx.last_system = system
    wait_event(ctx, step, opened_pattern(system), GAME_CATEGORY, start_failed_pattern(system))


def do_close_game(ctx: Context, step) -> None:
    try:
        ctx.close_game()
    except dev.DevError as e:
        raise StepFailed(str(e)) from None
    line = wait_event(ctx, step, closed_pattern(ctx.last_system), GAME_CATEGORY)
    ctx.game_end = "FAIL" if re.search(r"\bFAIL\b", line) else "OK"   # either way it ended


def do_home(ctx: Context, step) -> None:
    try:
        ctx.home()
    except dev.DevError as e:
        raise StepFailed(str(e)) from None


def _check_suspend_events(ctx: Context, wake_after: int, armed: bool, resumed: bool
                          ) -> tuple[bool, bool]:
    armed_re = re.compile(test_wake_armed_pattern(wake_after))
    resumed_re = re.compile(resume_after_pattern())
    for line in read_new_events(ctx):
        parts = line.split()
        if len(parts) < 3:
            continue
        cat = parts[2]
        if cat == "boot" and len(parts) >= 5 and parts[3] == "OK" and parts[4] == "started:":
            raise StepFailed("the console rebooted instead of resuming")
        if cat != SLEEP_CATEGORY:
            continue
        if len(parts) >= 4 and parts[3] == "FAIL":
            if "test wake:" in line:
                raise StepFailed("RTC test wake failed on the console (sleep FAIL test wake)")
            if "suspend " in line:
                raise StepFailed("the console failed to suspend (sleep FAIL suspend)")
        if armed_re.search(line):
            armed = True
        if resumed_re.search(line):
            resumed = True
    return armed, resumed


def do_suspend(ctx: Context, step) -> None:
    wake_after = int(step.fields["wake_after"])
    end = _deadline(ctx, step)
    try:
        ctx.run(suspend_command(wake_after))
    except dev.DevError as e:
        raise StepFailed(str(e)) from None
    ctx.drop_channel()

    gone_end = min(end, ctx.now() + SUSPEND_GONE_TIMEOUT)
    while ctx.probe():
        if ctx.now() >= end:
            raise StepFailed(
                f"timeout after {step.timeout:g}s waiting for the console to suspend")
        if ctx.now() >= gone_end:
            try:
                _check_suspend_events(ctx, wake_after, False, False)
            except dev.DevError:
                pass
            raise StepFailed(
                f"the console still answers {SUSPEND_GONE_TIMEOUT:g}s after requesting suspend")
        ctx.sleep(POLL_S)

    while True:
        if ctx.now() >= end:
            raise StepFailed(
                f"timeout after {step.timeout:g}s waiting for the console to wake")
        ctx.sleep(POLL_S)
        if ctx.probe():
            break
    ctx.drop_channel()

    armed, resumed = False, False
    while True:
        try:
            armed, resumed = _check_suspend_events(ctx, wake_after, armed, resumed)
        except dev.DevError as e:
            raise StepFailed(str(e)) from None
        if armed and resumed:
            return
        if resumed and not armed:
            raise StepFailed("the console resumed without confirming test wake armed")
        if ctx.now() >= end:
            raise StepFailed(
                f"timeout after {step.timeout:g}s waiting for sleep resume confirmation")
        ctx.sleep(POLL_S)


HANDLERS = {
    "keys": do_keys, "play": do_play, "wait_event": do_wait_event,
    "wait_process": do_wait_process, "shot": do_shot, "sh": do_sh,
    "open_game": do_open_game, "close_game": do_close_game, "home": do_home,
    "push_love": do_push_love, "suspend": do_suspend,
}


# --- runner ------------------------------------------------------------------------------

def run_script(script: scripts.Script, ctx: Context, console: str, out=None) -> int:
    """Run the steps of `script` on `console`; 0 if all passed, 1 at the first failure or
    when the console is not one the script lists (nothing runs then)."""
    out = out or sys.stdout
    try:
        scripts.check_console(script, console)
    except scripts.ScriptError as e:
        print(f"error: {e}", file=sys.stderr)
        return 1
    try:                                  # only the events after this point count
        ctx.start_lines = ctx.seen = int(ctx.run(count_command()).strip() or 0)
    except (dev.DevError, ValueError):
        ctx.start_lines = ctx.seen = 0
    try:                                  # events.pending lines of before the run never match,
        ctx.seen_lines = set(read_pending(ctx))   # not even once drained into events.log
    except dev.DevError:
        ctx.seen_lines = set()
    for n, step in enumerate(script.steps, 1):
        try:
            HANDLERS[step.type](ctx, step)
        except StepFailed as e:
            print(f"passo {n} {step.name}: FALHOU ({e})", file=out)
            return 1
        print(f"passo {n} {step.name}: ok", file=out)
    return 0


def resolve_script(ref: str, root: Path | None = None) -> Path:
    """A bare name is tests/device/scripts/<name>.toml; anything else is a path."""
    root = root or dev.REPO_ROOT
    if "/" not in ref and not ref.endswith(".toml"):
        return root / "tests" / "device" / "scripts" / f"{ref}.toml"
    return Path(ref)


def cmd_run(host: str, ref: str, console: str | None) -> int:
    try:
        script = scripts.load(resolve_script(ref))
    except (scripts.ScriptError, OSError) as e:
        raise dev.DevError(str(e)) from None
    name = dev.which_console(host, console)     # refuses a wrong --console before anything
    return run_script(script, Context(host, console=name), name)
