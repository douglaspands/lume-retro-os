"""Device check of the change lume-integration, task 4.1: the services and lume-ctl after the build.

Read-only over ssh, on the consoles on the PC's cables. It never sends a request to a service
(no suspend, no sleep, no power request: nobody may wake a console that is out of reach), never
changes Wi-Fi or Bluetooth and never writes to the card; the only files it writes are its reports
on the PC, under cache/tmp/integration-check/.

    uv run python tests/device/integration_check.py check [--console ga36|r36s|both]
        [--window 30] [--previous-boot-s 33.4 | --previous-boot-s ga36=33.4 ...]
        [--boot-noise-s 3] [--max-idle-cpu 3.0] [--max-forks-per-min 60] [--since boot|mark]
    uv run python tests/device/integration_check.py baseline [--console ...]   (before the push)
    uv run python tests/device/integration_check.py mark [--console ...]       (start of J1, 4.2)
    uv run python tests/device/integration_check.py scan [--console ...] [--since mark|boot]

`check` runs, on each console:

1. `lume-ctl status` (exit code, time on the console's uptime, every block parsed, no service
   `unavailable`, every `version` line known) and `lume-ctl watch` for a few seconds, ended by
   `timeout` (its first blocks parse the same way, and nothing on stderr says it cannot watch).
2. The launcher idle: the power state says `scenario menu` or `idle`; over `--window` seconds the
   whole system's CPU from /proc/stat (percent of one core), the processes started (the
   `processes` counter of /proc/stat, the method of tests/device/loops_cost.sh) and the resident
   processes (alive at both ends of the window, without kernel threads nor this check's own
   shell). `lume-run` and `lume-ui` must run, `lume-ctl` and `retroarch` must not, and with a
   baseline (`baseline`, recorded on the build before) no resident process name may be new.
3. The boot time as the project measures it: the `boot OK completed: frontend in <s>s from kernel`
   event of the current boot (aports/lume-core bootlog, read by `lume push` too), against
   `--previous-boot-s`, else the baseline, else the median of this console's earlier boots in
   events.log, with `--boot-noise-s` of tolerance.
4. Every state of the contract in the inventory (docs/SERVICOS.md sections 1 to 21): when its
   OpenRC service is started the state must exist; when it exists it must start with a known
   `version`, follow the `key value` format, end with a newline, and its `pid`, if any, must be
   alive (not a zombie).
5. The logs, for the criterion of task 4.2: events.log (with its RAM buffer and rotated files)
   of the current boot and the frontend log, for the exact strings the readers write on an
   unknown version or a missing channel (lume-core contract.rs, audio.rs, usb-gadget), since the
   mark (`mark`) when there is one for this boot, else since the boot.
6. A report: cache/tmp/integration-check/report-<time>.json and .txt; exit code 1 on any failure.

Only matching log lines come back from the console, never a game name nor a ROM path.
"""
from __future__ import annotations

import argparse
import json
import re
import statistics
import subprocess
import sys
import time
from dataclasses import asdict, dataclass, field
from pathlib import Path

REPO = Path(__file__).resolve().parents[2]
OUT_DIR = REPO / "cache/tmp/integration-check"

HOSTS = {"ga36": "10.55.8.213", "r36s": "10.55.237.17"}
CONSOLES = tuple(HOSTS)
SSH_OPTS = ("-o", "UserKnownHostsFile=/dev/null", "-o", "StrictHostKeyChecking=no",
            "-o", "LogLevel=ERROR", "-o", "BatchMode=yes", "-o", "ConnectTimeout=5",
            "-o", "ServerAliveInterval=3", "-o", "ServerAliveCountMax=2")

# lume-ctl (lume/lume-ctl/src/views.rs `table()`, docs/SERVICOS.md section 21)
CTL_SERVICES = ("power", "sleep", "link", "bt", "net", "card", "clock", "audio", "progress")
STATUS_LIMIT_S = 1.0         # "well under 1 s" (spec service-interfaces, status scenario)
WATCH_SECONDS = 3

# The contract states of the inventory: (name, path, OpenRC service that keeps it, versions known
# by this build, consoles on which the started service must have it, format).
@dataclass(frozen=True)
class Svc:
    name: str
    path: str
    rc: str | None
    versions: frozenset = frozenset({1})
    consoles: tuple = CONSOLES
    fmt: str = "lines"


SERVICES = (
    Svc("power", "/run/lume/power/state", "lume-power"),
    Svc("sleep", "/run/lume/sleep/state", "lume-sleep"),
    Svc("usb", "/run/lume/usb/state", "lume-usb"),
    Svc("bt", "/run/lume/bt/state", "lume-btd"),
    Svc("net", "/run/lume/net/state", "lume-netd"),
    Svc("ssh-wifi", "/run/lume/ssh-wifi/state", "lume-ssh-wifi"),
    Svc("card", "/run/lume/card/state", "lume-card"),
    Svc("clock", "/run/lume/clock/state", "lume-clock"),
    # GA36: jack quits at once (mechanical switch); the state exists only with a BT headset
    Svc("audio", "/run/lume/audio/state", "lume-jack", consoles=("r36s",)),
    # only while a game runs with a controller: absent at the launcher
    Svc("powerctl", "/run/lume/powerctl/state", None),
    # JSON exception (section 19.5), only while lume-link runs
    Svc("link", "/run/lume/link/state", None, fmt="json"),
)
KEY_RE = re.compile(r"^[a-z0-9_.-]{1,64}$")

# idle launcher (frontends/lume execs lume-run, which starts lume-ui)
IDLE_REQUIRED = ("lume-run", "lume-ui")
IDLE_FORBIDDEN = ("lume-ctl", "retroarch")
IDLE_SCENARIOS = ("menu", "idle")
USER_HZ = 100

# Log strings, copied from the code (task 4.2 criterion):
VERSION_PATTERNS = (
    # lume-core contract.rs Reader (`... (this side knows 1): service treated as unavailable`),
    # usb-gadget sleep_phase (event usb FAIL), lume-core audio.rs (`...: the speaker is assumed`)
    r"state version [0-9]+ unknown",
    # lume-core contract.rs Unavailable::Version, shown by lume-ctl `unavailable (...)`
    r"unknown state version [0-9]+",
)
CHANNEL_PATTERNS = (
    # lume-core contract.rs Unavailable and SendError (Display)
    r"service not running",
    r"state cut",
    r"malformed state",
    r"state not readable",
    r"service busy, request dropped",
    r"request not sent",
)
LOG_PATTERNS = VERSION_PATTERNS + CHANNEL_PATTERNS
MAX_LOG_LINE = 240           # a matched line is cut to this length in the report

EVENTS_DIR = "/storage/logs"
EVENTS_PENDING = "/run/lume/logs/events.pending"
BOOT_N = "/run/lume/logs/boot-n"
FRONTEND_LOG = "/var/log/frontend.log"
# the end of the line came with fast-boot 1.1 (docs/LOGS.md, "Tempos do boot"): older logs and
# another frontend stop at "from kernel"
BOOT_DONE_RE = re.compile(r"^(\S+) (\d+) boot OK completed: frontend in ([0-9.]+)s from kernel"
                          r"(?:, first frame in ([0-9.]+)s|(, no first frame))?")
BOOT_START_RE = re.compile(r"^(\S+) (\d+) boot OK started: (\S+) ")


# ---- results -------------------------------------------------------------------------------

@dataclass
class Finding:
    check: str
    ok: bool
    detail: str


@dataclass
class ConsoleReport:
    console: str
    host: str
    findings: list = field(default_factory=list)
    data: dict = field(default_factory=dict)

    def add(self, check: str, ok: bool, detail: str) -> None:
        self.findings.append(Finding(check, ok, detail))

    @property
    def ok(self) -> bool:
        return all(f.ok for f in self.findings)


# ---- 1. lume-ctl ---------------------------------------------------------------------------

def parse_blocks(text: str) -> tuple[dict, list[str]]:
    """The blocks of `lume-ctl status` (or the head of `watch`): name -> {status, why, lines}.
    Returns also the lines that are not part of a block (a `[HH:MM:SS]` change or an `event`
    line of watch is skipped, anything else is returned as unparsed)."""
    blocks: dict = {}
    bad: list[str] = []
    cur = None
    head = re.compile(r"^([a-z0-9-]+): (running|not running|unavailable \((.*)\))$")
    for raw in text.splitlines():
        if not raw.strip():
            continue
        if raw.startswith("  "):
            if cur is not None:
                blocks[cur]["lines"].append(raw[2:])
            continue     # else a line of a `[HH:MM:SS]` change of watch
        m = head.match(raw)
        if m and m.group(1) not in blocks:
            cur = m.group(1)
            status = "unavailable" if m.group(2).startswith("unavailable") else m.group(2)
            blocks[cur] = {"status": status, "why": m.group(3) or "", "lines": []}
            continue
        if raw.startswith("[") or raw.startswith("event ") or raw.startswith("watching: "):
            cur = None   # a change, an event, or the banner watch prints after the blocks
            continue
        bad.append(raw)
        cur = None
    return blocks, bad


def check_blocks(rep: ConsoleReport, check: str, blocks: dict, bad: list[str]) -> None:
    missing = [s for s in CTL_SERVICES if s not in blocks]
    rep.add(f"{check} blocks", not missing and not bad,
            "all services shown" if not missing and not bad else
            f"missing {missing or '-'}; unparsed lines {len(bad)}")
    for name, b in blocks.items():
        if b["status"] == "unavailable":
            rep.add(f"{check} {name}", False, f"unavailable ({b['why']})")
            continue
        versions = [l.split(" ", 1)[1] for l in b["lines"] if l.startswith("version ")]
        known = next((s.versions for s in SERVICES if s.name == name), frozenset({1}))
        unknown = [v for v in versions if not v.isdigit() or int(v) not in known]
        if unknown:
            rep.add(f"{check} {name}", False, f"version {unknown[0]} not known ({sorted(known)})")


def check_status(rep: ConsoleReport, out: str, err: str, rc: int) -> None:
    """`lume-ctl status`, with the `@@time <u0> <u1>` line the remote script adds."""
    m = re.search(r"^@@time ([0-9.]+) ([0-9.]+)$", out, re.M)
    body = re.sub(r"^@@time .*$", "", out, flags=re.M)
    rep.add("lume-ctl status exit", rc == 0, f"exit {rc}")
    if m:
        secs = float(m.group(2)) - float(m.group(1))
        rep.data["status_seconds"] = round(secs, 2)
        rep.add("lume-ctl status time", secs < STATUS_LIMIT_S, f"{secs:.2f} s on the console")
    blocks, bad = parse_blocks(body)
    rep.data["status"] = {k: v["status"] for k, v in blocks.items()}
    check_blocks(rep, "status", blocks, bad)
    hits = log_hits(err.splitlines())
    rep.add("lume-ctl status stderr", not hits, "clean" if not hits else hits[0])


def check_watch(rep: ConsoleReport, out: str, err: str) -> None:
    blocks, bad = parse_blocks(out)
    check_blocks(rep, "watch", blocks, bad)
    fatal = [l for l in err.splitlines() if "cannot watch" in l or "watch:" in l]
    rep.add("lume-ctl watch", not fatal and bool(blocks),
            "started and printed the blocks" if not fatal and blocks else (fatal or ["no output"])[0])


# ---- 2. idle -------------------------------------------------------------------------------

@dataclass
class Snap:
    cpu: list            # the jiffies of the `cpu` line
    cores: int
    forks: int
    procs: dict          # pid -> (ppid, comm, state, utime + stime)


def parse_snap(text: str) -> Snap:
    cpu, cores, forks, procs = [], 0, 0, {}
    for line in text.splitlines():
        if line.startswith("cpu "):
            cpu = [int(x) for x in line.split()[1:]]
        elif re.match(r"^cpu[0-9]+ ", line):
            cores += 1
        elif line.startswith("processes "):
            forks = int(line.split()[1])
        elif re.match(r"^[0-9]+ \(", line):
            close = line.rfind(")")
            pid = int(line[:line.index(" ")])
            comm = line[line.index("(") + 1:close]
            rest = line[close + 2:].split()
            # rest[0] = state (field 3), rest[1] = ppid (4), rest[11..12] = utime, stime (14, 15)
            procs[pid] = (int(rest[1]), comm, rest[0], int(rest[11]) + int(rest[12]))
    return Snap(cpu, max(cores, 1), forks, procs)


def own_tree(procs: dict, self_pid: int) -> set[int]:
    """The check's own shell and its children (the `sleep` of the window)."""
    mine = {self_pid}
    grew = True
    while grew:
        grew = False
        for pid, (ppid, *_rest) in procs.items():
            if ppid in mine and pid not in mine:
                mine.add(pid)
                grew = True
    return mine


def resident(a: Snap, b: Snap, self_pid: int) -> dict[int, str]:
    """Processes alive at both ends of the window with the same name: no kernel thread, not the
    check itself."""
    mine = own_tree(a.procs, self_pid) | own_tree(b.procs, self_pid)
    out = {}
    for pid, (ppid, comm, state, _t) in a.procs.items():
        if pid in mine or pid == 2 or ppid == 2:
            continue
        other = b.procs.get(pid)
        if other and other[1] == comm and state != "Z":
            out[pid] = comm
    return out


def idle_numbers(a: Snap, b: Snap, window: float, self_pid: int) -> dict:
    d = [y - x for x, y in zip(a.cpu, b.cpu)]
    # user nice system idle iowait irq softirq steal ...
    busy = sum(d[i] for i in (0, 1, 2, 5, 6, 7) if i < len(d))
    mine = own_tree(a.procs, self_pid) | own_tree(b.procs, self_pid)
    top = []
    for pid, (_pp, comm, _s, t1) in b.procs.items():
        before = a.procs.get(pid)
        if before and before[1] == comm and pid not in mine and t1 - before[3] > 0:
            top.append((t1 - before[3], comm, pid))
    top.sort(reverse=True)
    return {
        "window_s": window,
        "cpu_pct_of_one_core": round(busy * 100.0 / (USER_HZ * window), 2),
        "cores": a.cores,
        # minus the `sleep` of the window itself
        "forks_per_min": round(max(b.forks - a.forks - 1, 0) * 60.0 / window, 1),
        "top": [f"{c} pid {p}: {j * 1000 // USER_HZ} ms" for j, c, p in top[:8]],
    }


def check_idle(rep: ConsoleReport, a: Snap, b: Snap, window: float, self_pid: int,
               scenario: str | None, baseline: list[str] | None,
               max_cpu: float, max_forks: float, baseline_total: int | None = None) -> None:
    rep.add("idle scenario", scenario in IDLE_SCENARIOS,
            f"power scenario {scenario or 'unknown'} (wanted the launcher: {'/'.join(IDLE_SCENARIOS)})")
    nums = idle_numbers(a, b, window, self_pid)
    rep.data["idle"] = nums
    rep.add("idle cpu", nums["cpu_pct_of_one_core"] <= max_cpu,
            f"{nums['cpu_pct_of_one_core']}% of one core over {window:g} s (max {max_cpu}%); "
            f"top: {', '.join(nums['top'][:3]) or '-'}")
    rep.add("idle forks", nums["forks_per_min"] <= max_forks,
            f"{nums['forks_per_min']} processes started per minute (max {max_forks:g})")
    every = sorted(resident(a, b, self_pid).values())
    names = sorted(set(every))
    rep.data["resident"] = names
    rep.data["resident_total"] = len(every)
    missing = [n for n in IDLE_REQUIRED if n not in names]
    rep.add("idle launcher running", not missing, "lume-run and lume-ui run" if not missing
            else f"not running: {', '.join(missing)}")
    extra = [n for n in IDLE_FORBIDDEN if n in names]
    rep.add("idle no forbidden process", not extra, "none" if not extra
            else f"running: {', '.join(extra)}")
    if baseline is None:
        rep.add("idle no new process", True, "no baseline recorded: only the fixed list checked")
    else:
        new = sorted(set(names) - set(baseline))
        gone = sorted(set(baseline) - set(names))
        rep.data["resident_new"], rep.data["resident_gone"] = new, gone
        detail = f"new: {', '.join(new) or 'none'}; gone (info): {', '.join(gone) or 'none'}"
        if baseline_total is not None:
            # a renamed process (a shell that now reads its FIFO instead of an inotifyd) is no
            # new process: the count of resident processes is what must not grow
            grew = len(every) - baseline_total
            rep.add("idle no new process", grew <= 0,
                    f"{len(every)} resident processes vs {baseline_total} before; {detail}")
        else:
            rep.add("idle no new process", not new, detail)


# ---- 3. boot time --------------------------------------------------------------------------

def parse_boots(text: str) -> dict[int, dict]:
    """boot n -> {console, secs, first_frame} from the `boot OK started/completed` lines (the last
    of each). first_frame: seconds, None when the launcher never drew, absent when not said."""
    boots: dict[int, dict] = {}
    for line in text.splitlines():
        m = BOOT_START_RE.match(line)
        if m:
            boots.setdefault(int(m.group(2)), {})["console"] = m.group(3)
            continue
        m = BOOT_DONE_RE.match(line)
        if m:
            boot = boots.setdefault(int(m.group(2)), {})
            boot["secs"] = float(m.group(3))
            boot.pop("first_frame", None)
            if m.group(4) or m.group(5):
                boot["first_frame"] = float(m.group(4)) if m.group(4) else None
    return boots


def check_boot(rep: ConsoleReport, boots: dict, boot_n: int, previous: float | None,
               previous_from: str, noise: float) -> None:
    cur = boots.get(boot_n, {})
    secs = cur.get("secs")
    rep.data["boot_n"] = boot_n
    rep.data["boot_s"] = secs
    if secs is None:
        rep.add("boot time", False, f"no `boot OK completed` event for boot {boot_n}")
        return
    if "first_frame" in cur:
        first = rep.data["boot_first_frame_s"] = cur["first_frame"]
        rep.add("boot first frame", first is not None,
                f"{first} s (boot {boot_n})" if first is not None else
                f"the launcher drew no frame in boot {boot_n}")
    if previous is None:
        earlier = [b["secs"] for n, b in sorted(boots.items())
                   if n < boot_n and b.get("console") == rep.console and "secs" in b][-5:]
        if earlier:
            previous, previous_from = statistics.median(earlier), f"median of {len(earlier)} earlier boots"
    rep.data["boot_previous_s"], rep.data["boot_previous_from"] = previous, previous_from
    if previous is None:
        rep.add("boot time", True, f"{secs} s (boot {boot_n}); nothing to compare with")
        return
    rep.add("boot time", secs <= previous + noise,
            f"{secs} s (boot {boot_n}) vs {previous:g} s ({previous_from}), noise {noise:g} s")


# ---- 4. states -----------------------------------------------------------------------------

def parse_dump(text: str) -> tuple[dict, dict]:
    """The `@@rc <svc> <code>` lines and the `@@file <path>` sections: path -> None (missing) or
    {"text": ..., "cut": bool}."""
    rc: dict[str, int] = {}
    files: dict = {}
    cur, buf = None, []
    for line in text.split("\n"):
        if line.startswith("@@rc "):
            _, name, code = line.split()
            rc[name] = int(code)
        elif line.startswith("@@file "):
            cur, buf = line[7:], []
        elif cur is not None and line == "@@missing":
            files[cur], cur = None, None
        elif cur is not None and line.endswith("@@eof"):
            cut = line != "@@eof"
            if cut:
                buf.append(line[:-5])
            files[cur] = {"text": "\n".join(buf) + ("" if cut else "\n"), "cut": cut}
            cur = None
        elif cur is not None:
            buf.append(line)
    return rc, files


def state_problems(svc: Svc, entry: dict, alive) -> list[str]:
    """What is wrong with one state (empty: fine). `alive(pid)` says if a pid lives."""
    text = entry["text"]
    if entry["cut"]:
        return ["state cut (no newline at the end)"]
    if svc.fmt == "json":
        try:
            obj = json.loads(text)
        except ValueError:
            return ["not JSON"]
        probs = [] if obj.get("v") in svc.versions else [f"version {obj.get('v')} not known"]
        pid = obj.get("pid")
        if isinstance(pid, int) and not alive(pid):
            probs.append(f"pid {pid} dead (stale state)")
        return probs
    lines = text.split("\n")[:-1]
    if not lines or not re.fullmatch(r"version [0-9]+", lines[0]):
        return ["first line is not `version <n>`"]
    probs = []
    v = int(lines[0].split()[1])
    if v not in svc.versions:
        probs.append(f"version {v} not known ({sorted(svc.versions)})")
    for l in lines[1:]:
        key, _, val = l.partition(" ")
        if not KEY_RE.match(key) or key == "version" or val != val.strip() or "\t" in l or "\r" in l:
            probs.append("a line out of the `key value` format")
            break
    for l in lines[1:]:
        if l.startswith("pid "):
            pid = l[4:]
            if not pid.isdigit() or not alive(int(pid)):
                probs.append(f"pid {pid} dead (stale state)")
    return probs


def check_states(rep: ConsoleReport, rc: dict, files: dict, procs: dict) -> None:
    def alive(pid: int) -> bool:
        p = procs.get(pid)
        return p is not None and p[2] != "Z"

    summary = {}
    for svc in SERVICES:
        entry = files.get(svc.path)
        started = svc.rc is not None and rc.get(svc.rc) == 0
        must = started and rep.console in svc.consoles
        if entry is None:
            summary[svc.name] = "absent"
            rep.add(f"state {svc.name}", not must,
                    f"{svc.path} absent" + (f" while {svc.rc} is started" if must else " (fine)"))
            continue
        probs = state_problems(svc, entry, alive)
        summary[svc.name] = "ok" if not probs else "; ".join(probs)
        rep.add(f"state {svc.name}", not probs, f"{svc.path}: " + ("ok" if not probs else "; ".join(probs)))
    rep.data["states"] = summary
    rep.data["rc"] = rc


LEGACY_POWER_STATE = "/run/lume/power.state"  # images before lume-integration 3.1


def scenario_of(files: dict) -> str | None:
    entry = files.get("/run/lume/power/state") or files.get(LEGACY_POWER_STATE)
    if not entry:
        return None
    for l in entry["text"].splitlines():
        if l.startswith("scenario "):
            return l.split(" ", 1)[1]
    return None


# ---- 5. logs -------------------------------------------------------------------------------

def log_hits(lines) -> list[str]:
    rx = re.compile("|".join(LOG_PATTERNS))
    return [l[:MAX_LOG_LINE] for l in lines if rx.search(l)]


def events_since(lines, boot_n: int, mark_time: str | None) -> list[str]:
    """Event lines (`<time> <boot> <category> <OK|FAIL> <detail>`) of the boot, at or after the
    mark's time (ISO times of the console compare as text)."""
    out = []
    for l in lines:
        parts = l.split(" ", 2)
        if len(parts) < 3 or parts[1] != str(boot_n):
            continue
        if mark_time and parts[0] < mark_time:
            continue
        out.append(l)
    return out


def check_logs(rep: ConsoleReport, events: list[str], frontend: list[str], since: str) -> None:
    ev = log_hits(events)
    fe = log_hits(frontend)
    rep.data["log_hits"] = {"events": ev, "frontend": fe, "since": since}
    vrx = re.compile("|".join(VERSION_PATTERNS))
    for where, hits in (("events.log", ev), ("frontend log", fe)):
        ver = [h for h in hits if vrx.search(h)]
        chan = [h for h in hits if not vrx.search(h)]
        rep.add(f"{where} unknown version", not ver,
                f"none since {since}" if not ver else f"{len(ver)}: {ver[0]}")
        rep.add(f"{where} missing channel", not chan,
                f"none since {since}" if not chan else f"{len(chan)}: {chan[0]}")


# ---- remote scripts ------------------------------------------------------------------------

def grep_args() -> str:
    return " ".join(f"-e '{p}'" for p in LOG_PATTERNS)


STATUS_SCRIPT = ("read -r u0 _ < /proc/uptime; lume-ctl status; rc=$?; read -r u1 _ < /proc/uptime; "
                 "echo \"@@time $u0 $u1\"; exit $rc")
WATCH_SCRIPT = f"timeout -s INT {WATCH_SECONDS} lume-ctl watch; exit 0"


def idle_script(window: float) -> str:
    rcs = " ".join(sorted({s.rc for s in SERVICES if s.rc}))
    paths = " ".join([s.path for s in SERVICES] + [LEGACY_POWER_STATE])
    return (
        "snap() { echo \"@@snap $1\"; "
        "while read -r l; do case $l in cpu*|processes*) echo \"$l\" ;; esac; done < /proc/stat; "
        "for p in /proc/[0-9]*; do { read -r l < \"$p/stat\"; } 2>/dev/null && echo \"$l\"; done; }; "
        f"for s in {rcs}; do rc-service \"$s\" status >/dev/null 2>&1; echo \"@@rc $s $?\"; done; "
        f"for f in {paths}; do echo \"@@file $f\"; "
        "if [ -f \"$f\" ]; then cat \"$f\"; echo '@@eof'; else echo '@@missing'; fi; done; "
        "echo \"@@self $$\"; snap a; "
        f"sleep {window:g}; snap b"
    )


def split_snaps(text: str) -> tuple[str, str, str, int]:
    """(dump, snap a, snap b, self pid) of the idle script's output."""
    m = re.search(r"^@@self ([0-9]+)$", text, re.M)
    self_pid = int(m.group(1)) if m else -1
    dump, _, rest = text.partition("@@snap a\n")
    a, _, b = rest.partition("@@snap b\n")
    return dump, a, b, self_pid


def logs_script(boot_from_mark: bool, fe_offset: int) -> str:
    files = " ".join(f"{EVENTS_DIR}/events.{i}.log" for i in (3, 2, 1)) + f" {EVENTS_DIR}/events.log {EVENTS_PENDING}"
    tail = f"tail -c +{fe_offset + 1}" if boot_from_mark and fe_offset > 0 else "cat"
    return (
        f"n=; read -r n < {BOOT_N}; echo \"@@boot ${{n:--}}\"; "
        "echo \"@@now $(date +%Y-%m-%dT%H:%M:%S)\"; "
        f"s=0; [ -f {FRONTEND_LOG} ] && s=$(stat -c %s {FRONTEND_LOG}); echo \"@@fesize $s\"; "
        "echo '@@boots'; "
        f"cat {files} 2>/dev/null | grep -E -e ' boot OK started: ' -e ' boot OK completed: '; "
        "echo '@@events'; "
        f"cat {files} 2>/dev/null | grep -E {grep_args()}; "
        "echo '@@frontend'; "
        f"{tail} {FRONTEND_LOG} 2>/dev/null | grep -E {grep_args()}; "
        "exit 0"
    )


def sections(text: str) -> dict[str, list[str]]:
    out: dict[str, list[str]] = {}
    cur = None
    for line in text.splitlines():
        m = re.match(r"^@@(boot|now|fesize) (.*)$", line)
        if m:
            out[m.group(1)] = [m.group(2)]
            continue
        if line in ("@@boots", "@@events", "@@frontend"):
            cur = line[2:]
            out[cur] = []
            continue
        if cur:
            out[cur].append(line)
    return out


# ---- ssh -----------------------------------------------------------------------------------

def ssh(host: str, script: str, timeout: float) -> tuple[int, str, str]:
    argv = ["ssh", *SSH_OPTS, f"root@{host}", script]
    try:
        r = subprocess.run(argv, stdin=subprocess.DEVNULL, capture_output=True, timeout=timeout)
    except subprocess.TimeoutExpired:
        return 255, "", f"ssh timed out after {timeout:g} s"
    return r.returncode, r.stdout.decode(errors="replace"), r.stderr.decode(errors="replace")


# ---- files on the PC -----------------------------------------------------------------------

def load_json(path: Path) -> dict | None:
    try:
        return json.loads(path.read_text())
    except (OSError, ValueError):
        return None


def parse_previous(values: list[str] | None, consoles: list[str]) -> dict[str, float]:
    """`--previous-boot-s 33.4` (one console) or `ga36=33.4` (repeatable)."""
    out: dict[str, float] = {}
    for v in values or []:
        if "=" in v:
            c, _, s = v.partition("=")
            if c not in CONSOLES:
                raise ValueError(f"unknown console {c!r} in --previous-boot-s")
            out[c] = float(s)
        elif len(consoles) == 1:
            out[consoles[0]] = float(v)
        else:
            raise ValueError("with both consoles give --previous-boot-s <console>=<seconds>")
    return out


# ---- runs ----------------------------------------------------------------------------------

def run_idle(rep: ConsoleReport, run, window: float) -> tuple[dict, dict, Snap, Snap, int] | None:
    code, out, err = run(rep.host, idle_script(window), window + 60)
    if code != 0:
        rep.add("idle and states", False, f"ssh failed ({code}): {err.strip()[:200]}")
        return None
    dump, a, b, self_pid = split_snaps(out)
    rc, files = parse_dump(dump)
    return rc, files, parse_snap(a), parse_snap(b), self_pid


def read_logs(rep: ConsoleReport, run, mark: dict | None, since_mode: str):
    use_mark = since_mode == "mark" and mark is not None
    code, out, err = run(rep.host, logs_script(use_mark, int(mark.get("fesize", 0)) if use_mark else 0), 60)
    if code != 0:
        rep.add("logs", False, f"ssh failed ({code}): {err.strip()[:200]}")
        return None
    s = sections(out)
    boot = s.get("boot", ["-"])[0]
    boot_n = int(boot) if boot.isdigit() else -1
    if use_mark and mark.get("boot_n") != boot_n:
        use_mark = False      # the console rebooted since the mark: the whole boot
    return s, boot_n, use_mark


def check_console(console: str, host: str, args, run=ssh) -> ConsoleReport:
    rep = ConsoleReport(console, host)
    baseline = load_json(OUT_DIR / f"{console}-baseline.json")
    mark = load_json(OUT_DIR / f"{console}-mark.json")

    code, out, err = run(host, STATUS_SCRIPT, 30)
    if code == 255:
        rep.add("ssh", False, f"console not reachable at {host}: {err.strip()[:200]}")
        return rep
    check_status(rep, out, err, code)
    _code, out, err = run(host, WATCH_SCRIPT, WATCH_SECONDS + 30)
    check_watch(rep, out, err)

    got = run_idle(rep, run, args.window)
    if got:
        rc, files, a, b, self_pid = got
        check_states(rep, rc, files, a.procs)
        check_idle(rep, a, b, args.window, self_pid, scenario_of(files),
                   baseline.get("resident") if baseline else None, args.max_idle_cpu, args.max_forks_per_min,
                   baseline.get("resident_total") if baseline else None)

    logs = read_logs(rep, run, mark, args.since)
    if logs:
        s, boot_n, use_mark = logs
        prev = args.previous.get(console)
        prev_from = "--previous-boot-s"
        if prev is None and baseline and baseline.get("boot_s") is not None:
            prev, prev_from = baseline["boot_s"], f"baseline of boot {baseline.get('boot_n')}"
        check_boot(rep, parse_boots("\n".join(s.get("boots", []))), boot_n, prev, prev_from, args.boot_noise_s)
        mark_time = mark.get("time") if use_mark else None
        since = f"the mark {mark_time}" if use_mark else f"boot {boot_n}"
        check_logs(rep, events_since(s.get("events", []), boot_n, mark_time), s.get("frontend", []), since)
    return rep


def record_baseline(console: str, host: str, args, run=ssh) -> ConsoleReport:
    rep = ConsoleReport(console, host)
    got = run_idle(rep, run, args.window)
    logs = read_logs(rep, run, None, "boot")
    if got and logs:
        _rc, files, a, b, self_pid = got
        s, boot_n, _ = logs
        boots = parse_boots("\n".join(s.get("boots", [])))
        data = {"console": console, "boot_n": boot_n, "boot_s": boots.get(boot_n, {}).get("secs"),
                "scenario": scenario_of(files), "resident": sorted(set(resident(a, b, self_pid).values())),
                "resident_total": len(resident(a, b, self_pid)),
                "idle": idle_numbers(a, b, args.window, self_pid), "recorded": time.strftime("%Y-%m-%dT%H:%M:%S")}
        rep.data = data
        ok = data["scenario"] in IDLE_SCENARIOS
        rep.add("baseline", ok, f"boot {boot_n}, {data['boot_s']} s, {len(data['resident'])} resident names"
                + ("" if ok else f"; NOT saved: scenario {data['scenario']}, not the launcher"))
        if ok:
            write_json(OUT_DIR / f"{console}-baseline.json", data)
    return rep


def record_mark(console: str, host: str, args, run=ssh) -> ConsoleReport:
    rep = ConsoleReport(console, host)
    logs = read_logs(rep, run, None, "boot")
    if logs:
        s, boot_n, _ = logs
        data = {"console": console, "boot_n": boot_n, "time": s.get("now", [""])[0],
                "fesize": int(s.get("fesize", ["0"])[0] or 0)}
        rep.data = data
        rep.add("mark", boot_n >= 0, f"boot {boot_n} at {data['time']} (console clock)")
        if boot_n >= 0:
            write_json(OUT_DIR / f"{console}-mark.json", data)
    return rep


def scan_console(console: str, host: str, args, run=ssh) -> ConsoleReport:
    rep = ConsoleReport(console, host)
    mark = load_json(OUT_DIR / f"{console}-mark.json")
    logs = read_logs(rep, run, mark, args.since)
    if logs:
        s, boot_n, use_mark = logs
        mark_time = mark.get("time") if use_mark else None
        since = f"the mark {mark_time}" if use_mark else f"boot {boot_n}"
        check_logs(rep, events_since(s.get("events", []), boot_n, mark_time), s.get("frontend", []), since)
    return rep


def write_json(path: Path, data) -> None:
    path.parent.mkdir(parents=True, exist_ok=True)
    path.write_text(json.dumps(data, indent=2) + "\n")


def render_text(reports: list[ConsoleReport], what: str) -> str:
    out = [f"integration check ({what}), {time.strftime('%Y-%m-%d %H:%M:%S')}"]
    for r in reports:
        out.append(f"\n== {r.console} ({r.host}): {'PASS' if r.ok else 'FAIL'}")
        for f in r.findings:
            out.append(f"  {'ok  ' if f.ok else 'FAIL'} {f.check}: {f.detail}")
    return "\n".join(out) + "\n"


def write_report(reports: list[ConsoleReport], what: str) -> Path:
    stamp = time.strftime("%Y%m%d-%H%M%S")
    base = OUT_DIR / f"report-{what}-{stamp}"
    write_json(base.with_suffix(".json"), {
        "what": what, "time": stamp, "ok": all(r.ok for r in reports),
        "consoles": [{"console": r.console, "host": r.host, "ok": r.ok,
                      "findings": [asdict(f) for f in r.findings], "data": r.data} for r in reports]})
    base.with_suffix(".txt").write_text(render_text(reports, what))
    return base


def main(argv: list[str] | None = None) -> int:
    ap = argparse.ArgumentParser(description=__doc__.splitlines()[0])
    ap.add_argument("what", choices=("check", "baseline", "mark", "scan"))
    ap.add_argument("--console", choices=(*CONSOLES, "both"), default="both")
    ap.add_argument("--host-ga36", default=HOSTS["ga36"])
    ap.add_argument("--host-r36s", default=HOSTS["r36s"])
    ap.add_argument("--window", type=float, default=30.0, help="idle window in seconds (default 30)")
    ap.add_argument("--previous-boot-s", action="append", metavar="[CONSOLE=]SECONDS")
    ap.add_argument("--boot-noise-s", type=float, default=3.0)
    ap.add_argument("--max-idle-cpu", type=float, default=3.0, help="percent of one core (default 3)")
    ap.add_argument("--max-forks-per-min", type=float, default=60.0)
    ap.add_argument("--since", choices=("mark", "boot"), default="mark",
                    help="log scan from the mark of this boot (default; the boot when none) or the boot")
    args = ap.parse_args(argv)
    consoles = list(CONSOLES) if args.console == "both" else [args.console]
    hosts = {"ga36": args.host_ga36, "r36s": args.host_r36s}
    try:
        args.previous = parse_previous(args.previous_boot_s, consoles)
    except ValueError as e:
        ap.error(str(e))
    fn = {"check": check_console, "baseline": record_baseline, "mark": record_mark, "scan": scan_console}[args.what]
    reports = [fn(c, hosts[c], args) for c in consoles]
    base = write_report(reports, args.what)
    sys.stdout.write(render_text(reports, args.what))
    print(f"report: {base.with_suffix('.txt')} and .json")
    return 0 if all(r.ok for r in reports) else 1


if __name__ == "__main__":
    sys.exit(main())
