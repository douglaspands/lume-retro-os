"""`lume bench run`: the benchmark on the Lume console (lume-gpu task 1.5, design D5 and D12).

For each entry of the private bench set (`var/lume-gpu/bench-set.toml`, frozen format of task
1.1), three runs (A, A, A) in the same session, each one:

1. start conditions, read before the game opens: battery between 40% and 90% and discharging
   (else the run is refused), and the SoC at rest temperature: the hottest thermal zone at most
   `margin` degrees above the rest temperature (read on the idle launcher when the session
   starts, or given), waiting for the console to cool down up to a timeout (else refused);
2. the game opens through the launcher with the virtual gamepad of `lume dev`
   (`dev_game.GameDriver.open`: the Dock, the system, the grid position, Start), and the run
   waits for lume-run's `game OK <system> ... start` line;
3. the segment is reached: `boot_s` seconds for the game to start (or its demonstration to
   begin), then the entry's buttons (a save state entry presses Fn+L1, the load state hotkey
   of the system, unless it gives its own), then `settle_s` seconds;
4. `warmup_s` seconds of warm-up (10 by default), discarded;
5. `measure_s` seconds measured (60 by default) by the collector of task 1.2
   (`bench_collect.collect`); the clocks are the Lume's own (no ceiling: only the Lume is
   measured, task 1.8);
6. the game closes (Fn+Start) and the run waits for lume-run's end line;
7. the run record (format 1.1) is written, with the start conditions of step 1.

`lume bench report` (tasks 1.4 and 1.8) then aggregates the records: the baseline of a
console, or the before/after of a change.

Where the game is: the bench set has no system and no position, on purpose; a second private
file, `var/lume-gpu/bench-nav.toml` (schema below, fictitious example in
`docs/benchmark/bench-nav.example.toml`), says for each opaque id the system id of the launcher,
the 1-based position of the game in the system's grid (sorted by name) and how to reach the
segment. No game name, no ROM path, anywhere: this tool never prints or writes one.

    schema_version = 1
    [[nav]]
    id = "00000000a1"      # the bench set id
    system = "psx"         # launcher system id
    position = 3           # game position in the system's grid, 1-based
    boot_s = 15            # optional: seconds after the start before the buttons (default 15)
    keys = "start,wait:2000,a"   # optional: `lume dev keys` sequence (savestate: fn+l1)
    settle_s = 3           # optional: seconds after the buttons (default 3)

Every console action goes through an injectable `Device` (the tests use a fake console).
"""
from __future__ import annotations

import argparse
import re
import sys
import time
import tomllib
from dataclasses import dataclass, field
from pathlib import Path
from types import SimpleNamespace

from lume_tool import bench_collect as bc
from lume_tool import bench_formats as bf
from lume_tool import dev, dev_game, dev_run

NAV_SCHEMA = 1
BATTERY_MIN_PCT = 40.0
BATTERY_MAX_PCT = 90.0
REST_MARGIN_C = 3.0
COOL_TIMEOUT_S = 900.0
COOL_POLL_S = 15.0
RUNS = 3
DEFAULT_BOOT_S = 15.0
DEFAULT_SETTLE_S = 3.0
STATE_KEYS = "fn+l1"                 # load state hotkey of the system (RetroArch and PPSSPP)
OPEN_TIMEOUT_S = 60.0
CLOSE_TIMEOUT_S = 30.0
CONDITIONS_TAG = "lume-bench-conditions 1"
SWITCH_DIR = "/run/lume/bench"       # tmpfs: a switch never outlives a reboot (r36s-baseline D2)
EXIT_STOPPED = 3                     # a clean stop (battery floor, cable): run it again later


class BenchError(RuntimeError):
    """The run could not go on (console error, bad input)."""


class BenchRefused(BenchError):
    """The start conditions are not met (battery range, temperature, clocks lost)."""


class BenchStopped(BenchRefused):
    """A refusal before a run, with the runs still missing (D4 of r36s-baseline)."""

    def __init__(self, why: str, missing: int):
        super().__init__(why)
        self.missing = missing


# ---------------------------------------------------------------------------------------------
# The navigation file (private, var/lume-gpu/bench-nav.toml)

@dataclass(frozen=True)
class NavEntry:
    id: str
    system: str
    position: int
    boot_s: float = DEFAULT_BOOT_S
    keys: str = ""
    settle_s: float = DEFAULT_SETTLE_S


_NAV_REQ = ("id", "system", "position")
_NAV_OPT = ("boot_s", "keys", "settle_s")


def parse_nav(data: dict) -> dict[str, NavEntry]:
    """id -> NavEntry. Refuses any name or path field (as every bench format), an unknown
    field, a bad system id, a position below 1 and a button sequence `lume dev keys` refuses."""
    top = bf._keys(data, ("schema_version", "nav"), (), "bench-nav")
    if top.get("schema_version") != NAV_SCHEMA:
        raise bf.FormatError(f"bench-nav: schema_version must be {NAV_SCHEMA}")
    if not isinstance(top["nav"], list) or not top["nav"]:
        raise bf.FormatError("bench-nav: 'nav' must be a non-empty array of tables")
    out: dict[str, NavEntry] = {}
    for i, raw in enumerate(top["nav"]):
        w = f"bench-nav.nav[{i}]"
        e = bf._keys(raw, _NAV_REQ, _NAV_OPT, w)
        eid = bf._str(e["id"], w + ".id")
        if not bf._ID_RE.match(eid):
            raise bf.FormatError(f"{w}.id: must be 8-64 lowercase hex characters (opaque id)")
        if eid in out:
            raise bf.FormatError(f"{w}.id: duplicate id")
        system = bf._str(e["system"], w + ".system")
        if not dev_game.SYSTEM_ID.fullmatch(system):
            raise bf.FormatError(f"{w}.system: not a launcher system id")
        pos = e["position"]
        if isinstance(pos, bool) or not isinstance(pos, int) or pos < 1:
            raise bf.FormatError(f"{w}.position: expected an integer >= 1")
        keys = e.get("keys", "")
        if not isinstance(keys, str):
            raise bf.FormatError(f"{w}.keys: expected a string")
        if keys:
            try:
                dev.parse_sequence(keys)
            except dev.DevError as err:
                raise bf.FormatError(f"{w}.keys: {err}") from None
        out[eid] = NavEntry(
            id=eid, system=system, position=pos,
            boot_s=float(bf._num(e.get("boot_s", DEFAULT_BOOT_S), w + ".boot_s", minimum=0)),
            keys=keys,
            settle_s=float(bf._num(e.get("settle_s", DEFAULT_SETTLE_S), w + ".settle_s",
                                   minimum=0)),
        )
    return out


def load_nav(path: Path) -> dict[str, NavEntry]:
    try:
        data = tomllib.loads(Path(path).read_text(encoding="utf-8"))
    except tomllib.TOMLDecodeError as e:
        raise bf.FormatError(f"{path}: invalid TOML: {e}") from e
    return parse_nav(data)


def segment_keys(entry: bf.BenchEntry, nav: NavEntry) -> str:
    """The buttons that reach the segment: the entry's own, else Fn+L1 for a save state."""
    if nav.keys:
        return nav.keys
    return STATE_KEYS if entry.segment == "savestate" else ""


# ---------------------------------------------------------------------------------------------
# Start conditions

CONDITIONS = r"""
echo '__TAG__'
for z in /sys/class/thermal/thermal_zone*; do
	[ -r "$z/temp" ] && echo "temp ${z##*/} $(cat "$z/temp")"
done
for s in /sys/class/power_supply/*; do
	[ "$(cat "$s/type" 2>/dev/null)" = Battery ] || continue
	echo "battery $(cat "$s/capacity" 2>/dev/null || echo -) $(cat "$s/status" 2>/dev/null || echo -)"
	break
done
for l in /sys/class/backlight/*; do
	[ -r "$l/brightness" ] || continue
	echo "backlight $(cat "$l/brightness") $(cat "$l/max_brightness" 2>/dev/null || echo -)"
	break
done
true
"""


def conditions_command() -> str:
    """Remote command: thermal zones, battery and backlight, the same lines as the collector."""
    return CONDITIONS.replace("__TAG__", CONDITIONS_TAG)


@dataclass
class Conditions:
    temp_c: float | None
    battery_pct: float | None
    battery_status: str | None
    brightness_pct: float | None

    def start(self) -> dict:
        """The `start` block of the run record."""
        return {"temp_c": self.temp_c, "battery_pct": self.battery_pct,
                "brightness_pct": self.brightness_pct}


def parse_conditions(text: str) -> Conditions:
    if CONDITIONS_TAG not in text.splitlines():
        raise BenchError("no answer to the start conditions query")
    seg = bc.Segment()
    for raw in text.splitlines():
        tag, _, rest = raw.partition(" ")
        if tag == "temp":
            k, _, v = rest.partition(" ")
            if bc._float(v) is not None:
                seg.temps_mc[k] = float(v)
        elif tag == "battery":
            cap, _, status = rest.partition(" ")
            seg.battery_pct = bc._float(cap)
            seg.battery_status = status.strip() if status.strip() not in ("", "-") else None
        elif tag == "backlight":
            b, _, mx = rest.partition(" ")
            if bc._float(b) is not None:
                seg.backlight = (float(b), bc._float(mx))
    st = bc.start_conditions(seg)
    return Conditions(st["temp_c"], st["battery_pct"], seg.battery_status, st["brightness_pct"])


def battery_refusal(c: Conditions, lo: float = BATTERY_MIN_PCT,
                    hi: float = BATTERY_MAX_PCT) -> str | None:
    """Why the battery does not allow a run (D5: between 40% and 90%, discharging), or None."""
    if c.battery_pct is None:
        return "no battery reading (the benchmark needs the battery: not on the vm)"
    if c.battery_status != "Discharging":
        return (f"the battery is not discharging ({c.battery_status or 'unknown'}): "
                "unplug the charger")
    if not lo <= c.battery_pct <= hi:
        return f"battery at {c.battery_pct:g}%, outside {lo:g}%..{hi:g}%"
    return None


# ---------------------------------------------------------------------------------------------
# The console

@dataclass
class Device:
    """Every console action; the defaults go over the `lume dev` SSH connection."""
    host: str
    console: str
    run: object = None          # run(cmd) -> stdout; DevError on failure
    keys: object = None         # keys(sequence): `lume dev keys`
    collect: object = None      # collect(measure_s) -> bench_collect.Collection
    identify: object = None     # identify() -> console name; refuses the other console
    sleep: object = time.sleep
    now: object = time.monotonic

    def __post_init__(self):
        host, console = self.host, self.console
        self.run = self.run or (lambda c: dev.run_capture(host, c))
        self.keys = self.keys or (lambda seq: dev.cmd_keys(host, seq, dev.HOLD_MS, dev.GAP_MS))
        self.collect = self.collect or (lambda s: bc.collect(host, s))
        self.identify = self.identify or (lambda: dev.which_console(host, console))


def make_device(host: str, console: str) -> Device:
    return Device(host, console)


@dataclass
class Plan:
    entries: list                   # [(BenchEntry, NavEntry)]
    console: str
    out_dir: Path
    runs: int = RUNS
    rest_c: float | None = None
    margin_c: float = REST_MARGIN_C
    cool_timeout_s: float = COOL_TIMEOUT_S
    cool_poll_s: float = COOL_POLL_S
    battery: tuple = (BATTERY_MIN_PCT, BATTERY_MAX_PCT)
    more: int = 0                   # runs beyond the recorded ones (D1 of r36s-baseline)
    smoke: bool = False             # a flow test: the cable is accepted, records apart


@dataclass
class Session:
    device: Device
    plan: Plan
    say: object = None
    steps: list = field(default_factory=list)     # (bench id, run index, step) in order
    written: list = field(default_factory=list)

    def __post_init__(self):
        self.say = self.say or (lambda m: print(m, flush=True))
        d = self.device
        self.ctx = dev_run.Context(d.host, run=d.run, keys=d.keys, sleep=d.sleep, now=d.now,
                                   console=self.plan.console)

    # -- helpers --------------------------------------------------------------------------

    def _step(self, entry, idx, name: str, detail: str = "") -> None:
        self.steps.append((entry.id if entry else "-", idx, name))
        who = f"{entry.id} run {idx}" if entry else "session"
        self.say(f"[{who}] {name}{': ' + detail if detail else ''}")

    def _console(self, cmd: str) -> str:
        try:
            return self.device.run(cmd)
        except dev.DevError as e:
            raise BenchError(str(e)) from None

    def conditions(self) -> Conditions:
        return parse_conditions(self._console(conditions_command()))

    def _baseline_events(self) -> None:
        """Only the events.log lines written from now on count (as `lume dev run`)."""
        ctx = self.ctx
        try:
            ctx.start_lines = ctx.seen = int(self.device.run(dev_run.count_command()).strip()
                                             or 0)
        except (dev.DevError, ValueError):
            ctx.start_lines = ctx.seen = 0
        try:
            ctx.seen_lines = set(dev_run.read_pending(ctx))
        except dev.DevError:
            ctx.seen_lines = set()

    # -- the session ----------------------------------------------------------------------

    def start(self) -> None:
        """Console identity and the rest temperature."""
        self._step(None, 0, "console", self.plan.console)
        name = self.device.identify()
        if name != self.plan.console:
            raise BenchError(f"the console on the cable is {name or 'unknown'}, "
                             f"not {self.plan.console}")
        if self.plan.rest_c is None:
            c = self.conditions()
            if c.temp_c is None:
                raise BenchError("no temperature reading on the console")
            self.plan.rest_c = c.temp_c
        self._step(None, 0, "rest temperature", f"{self.plan.rest_c:g} C "
                   f"(+{self.plan.margin_c:g} C allowed)")

    def wait_start_conditions(self, entry, idx) -> Conditions:
        """Battery in range (refused at once) and the SoC back at rest temperature (waits)."""
        p = self.plan
        end = self.device.now() + p.cool_timeout_s
        while True:
            c = self.conditions()
            why = None if p.smoke else battery_refusal(c, *p.battery)
            if why:
                raise BenchRefused(why)
            if c.temp_c is None:
                raise BenchRefused("no temperature reading on the console")
            if c.temp_c <= p.rest_c + p.margin_c:
                self._step(entry, idx, "start conditions",
                           f"{c.temp_c:g} C, battery {c.battery_pct:g}%")
                return c
            if self.device.now() >= end:
                raise BenchRefused(f"the SoC is at {c.temp_c:g} C, not back to rest "
                                   f"({p.rest_c:g} + {p.margin_c:g} C) after "
                                   f"{p.cool_timeout_s:g} s")
            self._step(entry, idx, "cooling down", f"{c.temp_c:g} C")
            self.device.sleep(p.cool_poll_s)

    def open_game(self, entry, idx, nav: NavEntry) -> None:
        self._step(entry, idx, "open")
        self._baseline_events()
        step = SimpleNamespace(fields={"system": nav.system, "position": nav.position},
                               timeout=OPEN_TIMEOUT_S)
        try:
            dev_run.do_open_game(self.ctx, step)
        except dev_run.StepFailed as e:
            raise BenchError(f"the game did not open: {e}") from None

    def close_game(self, entry, idx) -> None:
        self._step(entry, idx, "close")
        step = SimpleNamespace(fields={}, timeout=CLOSE_TIMEOUT_S)
        try:
            dev_run.do_close_game(self.ctx, step)
        except dev_run.StepFailed as e:
            raise BenchError(f"the game did not close: {e}") from None

    def reach_segment(self, entry, idx, nav: NavEntry) -> None:
        self._step(entry, idx, "segment", entry.segment)
        self.device.sleep(nav.boot_s)
        keys = segment_keys(entry, nav)
        if keys:
            try:
                self.device.keys(keys)
            except dev.DevError as e:
                raise BenchError(str(e)) from None
        self.device.sleep(nav.settle_s)

    def switch(self, entry, idx, on: bool) -> None:
        """The entry's run-scoped switch (D2): made before the game opens, removed after it
        closes, also after a failure."""
        if not entry.switch:
            return
        f = f"{SWITCH_DIR}/{entry.switch}"
        self._step(entry, idx, "switch on" if on else "switch off", entry.switch)
        self._console(f"mkdir -p {SWITCH_DIR} && touch {f}" if on else f"rm -f {f}")

    def one_run(self, entry: bf.BenchEntry, nav: NavEntry, idx: int) -> Path:
        cond = self.wait_start_conditions(entry, idx)
        self.switch(entry, idx, True)
        try:
            return self._one_run(entry, nav, idx, cond)
        finally:
            try:
                self.switch(entry, idx, False)
            except BenchError as e:
                self.say(f"  warning: switch not removed: {e}")

    def _one_run(self, entry: bf.BenchEntry, nav: NavEntry, idx: int, cond) -> Path:
        self.open_game(entry, idx, nav)
        col = None
        failure = None
        try:
            self.reach_segment(entry, idx, nav)
            self._step(entry, idx, "warmup", f"{entry.warmup_s} s")
            self.device.sleep(entry.warmup_s)
            self._step(entry, idx, "measure", f"{entry.measure_s} s")
            try:
                col = self.device.collect(entry.measure_s)
            except bc.CollectError as e:
                raise BenchError(f"measurement: {e}") from None
        except BaseException as e:      # noqa: BLE001 - the game still closes, then re-raised
            failure = e
        try:
            self.close_game(entry, idx)
        except BenchError as e:
            if failure is None:
                raise
            self.say(f"  warning: {e}")
        if failure is not None:
            raise failure
        rec = bc.build_record(col, entry=entry, console=self.plan.console, run_index=idx,
                              start=cond.start())
        path = record_path(self.plan.out_dir, entry.id, idx)
        path.parent.mkdir(parents=True, exist_ok=True)
        bf.dump_run_record(path, rec)
        self._step(entry, idx, "record", path.name)
        self.written.append(path)
        return path

    def todo(self) -> list[tuple]:
        """(entry, nav, run index) still to measure: each entry up to `runs` records (D1 of
        r36s-baseline: running again completes what is missing), or `more` runs beyond the
        recorded ones."""
        out = []
        for entry, nav in self.plan.entries:
            first = next_run_index(self.plan.out_dir, entry.id)
            n = self.plan.more if self.plan.more else max(0, self.plan.runs - count_records(
                self.plan.out_dir, entry.id))
            out += [(entry, nav, idx) for idx in range(first, first + n)]
        return out

    def run_all(self) -> list[Path]:
        todo = self.todo()
        if not todo:
            self.say("nothing to measure: every entry has its runs")
            return self.written
        self.start()
        for k, (entry, nav, idx) in enumerate(todo):
            try:
                self.one_run(entry, nav, idx)
            except BenchRefused as e:
                raise BenchStopped(str(e), len(todo) - k) from None
        return self.written


RECORD_RE = re.compile(r"^lume-([0-9a-f]{8,64})-(\d+)\.json$")


def record_path(out_dir: Path, bench_id: str, idx: int) -> Path:
    return Path(out_dir) / f"lume-{bench_id}-{idx}.json"


def count_records(out_dir: Path, bench_id: str) -> int:
    d = Path(out_dir)
    if not d.is_dir():
        return 0
    return sum(1 for p in d.iterdir()
               if (m := RECORD_RE.match(p.name)) and m.group(1) == bench_id)


def next_run_index(out_dir: Path, bench_id: str) -> int:
    """Runs of an id go on from the last record (D5: two more runs when the noise is high)."""
    last = -1
    d = Path(out_dir)
    if d.is_dir():
        for p in d.iterdir():
            m = RECORD_RE.match(p.name)
            if m and m.group(1) == bench_id:
                last = max(last, int(m.group(2)))
    return last + 1


# ---------------------------------------------------------------------------------------------
# Command

def default_paths(console: str) -> dict:
    from lume_tool.paths import REPO_ROOT
    base = REPO_ROOT / "var" / "lume-gpu"
    # smoke records live outside runs/, so no report over runs/ ever reads them
    return {"set": base / "bench-set.toml", "nav": base / "bench-nav.toml",
            "out": base / "runs" / console, "smoke": base / "runs-smoke" / console}


def build_plan(args) -> Plan:
    paths = default_paths(args.console)
    entries = bf.load_bench_set(args.set or paths["set"])
    nav = load_nav(args.nav or paths["nav"])
    if args.id:
        known = {e.id for e in entries}
        missing = [i for i in args.id if i not in known]
        if missing:
            raise BenchError(f"not in the bench set: {', '.join(missing)}")
        entries = [e for e in entries if e.id in args.id]
    pairs = []
    for e in entries:
        if e.id not in nav:
            raise BenchError(f"{e.id}: no navigation entry (bench-nav.toml)")
        pairs.append((e, nav[e.id]))
    if args.runs < 1:
        raise BenchError("--runs must be >= 1")
    more = getattr(args, "more", 0) or 0
    if more < 0:
        raise BenchError("--more must be >= 0")
    hi = getattr(args, "battery_max", BATTERY_MAX_PCT)
    if not BATTERY_MIN_PCT < hi <= 100:
        raise BenchError(f"--battery-max must be above {BATTERY_MIN_PCT:g} and at most 100")
    smoke = bool(getattr(args, "smoke", False))
    out = args.out or (paths["smoke"] if smoke else paths["out"])
    return Plan(entries=pairs, console=args.console, out_dir=out,
                runs=args.runs, rest_c=args.rest_temp_c,
                margin_c=args.rest_margin_c, cool_timeout_s=args.cool_timeout,
                battery=(BATTERY_MIN_PCT, hi), more=more, smoke=smoke)


def add_parser(sub) -> None:
    """Register `bench run` under the `bench` subparsers `sub`."""
    r = sub.add_parser("run", help="run the benchmark segments on the Lume console (3 runs "
                                   "each) and write the records")
    r.add_argument("--console", choices=bf.CONSOLES, required=True)
    r.add_argument("--host", metavar="ADDR[:PORT]", help="console address (default: the cable)")
    r.add_argument("--set", type=Path, metavar="TOML",
                   help="bench set (default var/lume-gpu/bench-set.toml)")
    r.add_argument("--nav", type=Path, metavar="TOML",
                   help="where each game is (default var/lume-gpu/bench-nav.toml)")
    r.add_argument("--id", action="append", metavar="ID", help="only this entry (repeatable)")
    r.add_argument("--runs", type=int, default=RUNS,
                   help=f"records each entry must have (default {RUNS}); running again only "
                        "completes what is missing")
    r.add_argument("--more", type=int, default=0, metavar="N",
                   help="N new runs of each entry beyond the recorded ones (high noise)")
    r.add_argument("--smoke", action="store_true",
                   help="flow test: the cable is accepted and the records go to "
                        "var/lume-gpu/runs-smoke/<console>/, never into a report")
    r.add_argument("--out", type=Path, metavar="DIR",
                   help="run records (default var/lume-gpu/runs/<console>/)")
    r.add_argument("--rest-temp-c", type=float, metavar="C",
                   help="rest temperature (default: read on the idle launcher at the start)")
    r.add_argument("--rest-margin-c", type=float, default=REST_MARGIN_C, metavar="C",
                   help=f"degrees above rest allowed at a start (default {REST_MARGIN_C:g})")
    r.add_argument("--cool-timeout", type=float, default=COOL_TIMEOUT_S, metavar="S",
                   help=f"longest wait for the rest temperature (default {COOL_TIMEOUT_S:g})")
    r.add_argument("--battery-max", type=float, default=BATTERY_MAX_PCT, metavar="PCT",
                   help=f"highest battery level a run starts at (default {BATTERY_MAX_PCT:g}); "
                        "for a gauge that reads high (the R36S's RK817 read 96%% at a voltage "
                        "of about 85%%, 2026-12-12); the level is in every record")


def main_run(args, device_factory=None) -> int:
    device_factory = device_factory or make_device
    try:
        plan = build_plan(args)
        device = device_factory(args.host or dev.cable_host(args.console), args.console)
        session = Session(device, plan)
        written = session.run_all()
    except BenchStopped as e:
        print(f"stopped: {e}", file=sys.stderr)
        print(f"{len(session.written)} run records written, {e.missing} still missing; "
              "run the same command again to go on", file=sys.stderr)
        return EXIT_STOPPED
    except BenchRefused as e:
        print(f"refused: {e}", file=sys.stderr)
        return EXIT_STOPPED
    except (BenchError, bc.CollectError, bf.FormatError, dev.DevError, OSError) as e:
        print(f"error: {e}", file=sys.stderr)
        return 1
    print(f"{len(written)} run records in {plan.out_dir}")
    print(f"next: lume bench report --console {plan.console} {plan.out_dir}")
    return 0
