"""Lume-side collector of the benchmark (lume-gpu task 1.2, design D9).

Where it runs: on the PC, like `lume_tool.tuning` and `lume_tool.ppsspp_bench`. One shell
script (`segment_command`) goes to the console over the `lume dev` SSH connection and does the
whole measured segment there; its output is plain tagged lines, parsed here by pure functions
and turned into a run record of the frozen format of task 1.1 (`bench_formats.RunRecord`).
Nothing is installed on the console and nothing is written to the card.

What the segment gathers, between two snapshots taken right before and right after the window:

- frame timestamps: a private tracefs instance (`instances/lume-bench`) with the DRM events
  `drm:drm_vblank_event` (every vblank of the CRTC, with the hardware vblank time) and
  `drm:drm_vblank_event_delivered` (each event sent to a DRM client: the page flip done event
  of an atomic commit and the vblank wait events). The display client of the game is the
  client with the most delivered events; each distinct vblank sequence it received is one
  presented frame, stamped with the vblank time of that sequence (when some vblank was not
  traced, every frame takes the trace time of its delivery instead: one clock for all). A
  driver without vblank counting (sequence always 0, virtio-gpu in the vm) gives one frame
  per delivery. The instance exists only during the segment:
  created right before, removed (which also stops and frees its buffer) right after, by a
  shell trap that also runs on error and on INT, TERM, HUP and PIPE;
- the `fdinfo` of every DRM file of the game's processes (the newest `game-*` cgroup of
  lume-run): `drm-page-flips` (kernel patch 0036) and `drm-engine-*` (panfrost, and lima with
  kernel patch 0035), one client per `drm-client-id`, as lume-powerctl does. The panfrost
  `profiling` switch is turned on for the segment and put back to its value afterwards;
- `/proc/stat` per core (CPU load over exactly the window);
- the lume-logd metrics rows of the window (battery voltage, current and status for the
  energy, temperatures, the RetroArch frame counter), by an allow-list of columns: the
  `content` column (the game name) never leaves the console;
- before the segment: kernel release, image build, CPU/GPU/DRAM maximum clocks, thermal zones,
  battery and backlight (the start conditions of the record).

Missed frame rule: with the panel period P (1 / panel_hz, measured from the vblank events of the
segment), a gap g between two presented frames with g > 1.5 P counts round(g / P) - 1 missed
frames. A gap up to 1.5 P is one frame on time (vblank jitter stays far below half a period).
Content whose own rate is below the panel rate (a 30 fps game on a 60 Hz panel) shows missed
frames by this rule; `missed_frames` takes the target rate for that case.

Kernel requirement: tracefs needs CONFIG_FTRACE (with any option that selects TRACING, such as
CONFIG_ENABLE_DEFAULT_TRACERS). Without it the segment stops with an explicit error and changes
nothing.
"""
from __future__ import annotations

import argparse
import json
import re
import statistics
import subprocess
import sys
from dataclasses import dataclass, field
from pathlib import Path

from lume_tool import bench_formats as bf

TRACEFS = "/sys/kernel/tracing"
INSTANCE = "lume-bench"
EVENTS = ("drm_vblank_event", "drm_vblank_event_delivered")
BUFFER_KB = 512                     # per CPU; 60 s at 60 Hz is ~7200 events, well under it
MISSED_FACTOR = 1.5                 # a gap above 1.5 panel periods has missed frames
FLIPS_TOLERANCE = 0.05              # trace frames vs fdinfo page flips, relative
METRIC_COLUMNS = (r"^(uptime_s|frontend|fps|fps_nominal|temp_[A-Za-z0-9_]+_c|"
                  r"freq_[A-Za-z0-9_]+_mhz|cpu[0-9]+_pct|bat_pct|bat_mv|bat_ma|bat_status)$")
PROTOCOL = "lume-collect 1"


class CollectError(RuntimeError):
    """The segment could not be measured (no game, no tracefs, lost events, ...)."""


# ---------------------------------------------------------------------------------------------
# Remote script

SEGMENT = r"""
R='__ROOT__'
T=$R__TRACEFS__
I=$T/instances/__INSTANCE__
EV='__EVENTS__'
mounted=0 prof= profold= cleaned=0
cleanup() {
	[ "$cleaned" = 1 ] && return 0
	cleaned=1
	if [ -d "$I" ]; then
		echo 0 > "$I/tracing_on" 2>/dev/null
		for e in $EV; do echo 0 > "$I/events/drm/$e/enable" 2>/dev/null; done
		rmdir "$I" 2>/dev/null
	fi
	[ -n "$prof" ] && echo "$profold" > "$prof" 2>/dev/null
	[ "$mounted" = 1 ] && umount "$T" 2>/dev/null
	return 0
}
trap cleanup EXIT
trap 'cleanup; exit 130' INT TERM HUP
trap 'cleanup; exit 141' PIPE
echo "__PROTOCOL__"
echo "uname $(uname -r)"
b=$(sed -n 's/^build: //p' "$R/boot/VERSION" 2>/dev/null | head -n 1)
echo "build ${b:--}"
for p in $R/sys/devices/system/cpu/cpufreq/policy*; do
	[ -r "$p/scaling_max_freq" ] && echo "cpumax ${p##*/} $(cat "$p/scaling_max_freq")"
done
for d in $R/sys/class/devfreq/*; do
	[ -r "$d/max_freq" ] && echo "devfreq ${d##*/} $(cat "$d/max_freq")"
done
for z in $R/sys/class/thermal/thermal_zone*; do
	[ -r "$z/temp" ] && echo "temp ${z##*/} $(cat "$z/temp")"
done
for s in $R/sys/class/power_supply/*; do
	[ "$(cat "$s/type" 2>/dev/null)" = Battery ] || continue
	echo "battery $(cat "$s/capacity" 2>/dev/null || echo -) $(cat "$s/status" 2>/dev/null || echo -)"
	break
done
for l in $R/sys/class/backlight/*; do
	[ -r "$l/brightness" ] || continue
	echo "backlight $(cat "$l/brightness") $(cat "$l/max_brightness" 2>/dev/null || echo -)"
	break
done
G=$(ls -1td $R/sys/fs/cgroup/lume/game-* 2>/dev/null | head -n 1)
PIDS=
[ -n "$G" ] && PIDS=$(cat "$G/cgroup.procs" 2>/dev/null)
[ -n "$PIDS" ] || { echo "error no game running (no process in a lume game cgroup)"; exit 3; }
set -- $PIDS
P1=$1
snap() {
	read -r up rest < "$R/proc/uptime"
	echo "snap $1 $up"
	sed -n 's/^\(cpu[0-9][0-9]*\) /stat \1 /p' "$R/proc/stat"
	for p in $PIDS; do
		for f in $R/proc/$p/fd/*; do
			case "$(readlink "$f" 2>/dev/null)" in /dev/dri/*) ;; *) continue ;; esac
			echo "drmfd $p ${f##*/}"
			while read -r k v; do
				case "$k" in drm-client-id:|drm-page-flips:|drm-engine-*) echo "| $k $v" ;; esac
			done 2>/dev/null < "$R/proc/$p/fdinfo/${f##*/}"
		done
	done
}
if [ ! -d "$T/instances" ] && [ -d "$T" ]; then
	mount -t tracefs nodev "$T" 2>/dev/null && mounted=1
fi
[ -d "$T/instances" ] || { echo "error no tracefs (the kernel has no CONFIG_FTRACE)"; exit 4; }
[ -d "$I" ] && rmdir "$I" 2>/dev/null
mkdir "$I" 2>/dev/null || { echo "error the trace instance is busy or cannot be created"; exit 4; }
for e in $EV; do
	[ -f "$I/events/drm/$e/enable" ] || { echo "error no DRM trace event $e"; exit 4; }
done
echo 0 > "$I/tracing_on"
echo mono > "$I/trace_clock" 2>/dev/null || echo "warn no mono trace clock"
echo __BUFKB__ > "$I/buffer_size_kb" 2>/dev/null
for e in $EV; do echo 1 > "$I/events/drm/$e/enable"; done
for p in $R/sys/bus/platform/drivers/panfrost/*/profiling; do
	[ -f "$p" ] || continue
	profold=$(cat "$p"); prof=$p
	echo 1 > "$p"
	break
done
snap start
t0=$up
echo 1 > "$I/tracing_on"
sleep __SECONDS__
echo 0 > "$I/tracing_on"
snap end
t1=$up
echo "trace-begin"
cat "$I/trace"
echo "trace-end"
L=$R/run/lume/logs
n=$(cat "$L/boot-n" 2>/dev/null)
{ cat "$L/metrics.pending" 2>/dev/null; cat "$R/storage/logs/metrics/boot-$n.csv" 2>/dev/null; } |
awk -F, -v a="$t0" -v b="$t1" -v hf="$L/metrics.header" '
BEGIN { if ((getline l < hf) <= 0) exit 0; m = split(l, H, ",");
	for (i = 1; i <= m; i++) { if (H[i] ~ /__COLS__/) K[++k] = i; if (H[i] == "uptime_s") u = i }
	s = "mhead "; for (j = 1; j <= k; j++) s = s (j > 1 ? "," : "") H[K[j]]; print s }
NF != m || u == "" || $u !~ /^[0-9.]+$/ { next }
$u + 0 > a + 0 && $u + 0 <= b + 0 { s = "mrow "; for (j = 1; j <= k; j++) s = s (j > 1 ? "," : "") $K[j]; print s }'
[ -d "$R/proc/$P1" ] || { echo "error the game ended during the measurement"; exit 5; }
echo "end"
"""


def segment_command(measure_s: int, root: str = "", buffer_kb: int = BUFFER_KB) -> str:
    """The measured segment, run on the console (blocks `measure_s` seconds). `root` prefixes
    every system path (only the tests set it, to a fake tree)."""
    if int(measure_s) < 0:
        raise CollectError("measure_s must be >= 0")
    if "'" in root:
        raise CollectError("bad root")
    return (SEGMENT.replace("__ROOT__", root).replace("__TRACEFS__", TRACEFS)
            .replace("__INSTANCE__", INSTANCE).replace("__EVENTS__", " ".join(EVENTS))
            .replace("__PROTOCOL__", PROTOCOL).replace("__BUFKB__", str(int(buffer_kb)))
            .replace("__SECONDS__", str(int(measure_s))).replace("__COLS__", METRIC_COLUMNS))


def cleanup_command(root: str = "") -> str:
    """Idempotent: stops and removes a trace instance left by an interrupted segment (the
    segment's own trap normally does it). Prints `cleaned`."""
    i = f"{root}{TRACEFS}/instances/{INSTANCE}"
    ev = " ".join(EVENTS)
    return (f"I='{i}'; if [ -d \"$I\" ]; then echo 0 > \"$I/tracing_on\" 2>/dev/null; "
            f"for e in {ev}; do echo 0 > \"$I/events/drm/$e/enable\" 2>/dev/null; done; "
            "rmdir \"$I\" 2>/dev/null; fi; echo cleaned")


# ---------------------------------------------------------------------------------------------
# Parsing: fdinfo

@dataclass
class FdInfo:
    client_id: str | None
    page_flips: int | None
    engines: dict = field(default_factory=dict)      # engine name -> ns


def _first_int(v: str) -> int | None:
    m = re.match(r"\s*(\d+)", v)
    return int(m.group(1)) if m else None


def parse_fdinfo(text: str) -> FdInfo:
    """One DRM fdinfo file (or the `| key value` lines of the segment). `drm-engine-capacity-*`
    is a count of engines, not a time, and is skipped (as lume-powerctl does)."""
    cid, flips, eng = None, None, {}
    for raw in text.splitlines():
        line = raw[2:] if raw.startswith("| ") else raw
        k, sep, v = line.partition(":")
        if not sep:
            continue
        k = k.strip()
        if k == "drm-client-id":
            cid = v.strip() or None
        elif k == "drm-page-flips":
            flips = _first_int(v)
        elif k.startswith("drm-engine-") and not k.startswith("drm-engine-capacity"):
            n = _first_int(v)
            if n is not None:
                eng[k[len("drm-engine-"):]] = n
    return FdInfo(cid, flips, eng)


def merge_clients(files: list[FdInfo]) -> dict[str, FdInfo]:
    """One entry per drm-client-id (a file opened twice, or dup'ed, counts once); a file without
    an id is never merged."""
    out: dict[str, FdInfo] = {}
    for i, f in enumerate(files):
        key = f.client_id if f.client_id is not None else f"noid-{i}"
        out.setdefault(key, f)
    return out


def page_flips(start: dict[str, FdInfo], end: dict[str, FdInfo]) -> int | None:
    """Page flips of the window, summed over the clients present in both snapshots; None when no
    client reports drm-page-flips (kernel without patch 0036)."""
    total, seen = 0, False
    for cid, e in end.items():
        s = start.get(cid)
        if s is None or s.page_flips is None or e.page_flips is None:
            continue
        seen = True
        total += max(0, e.page_flips - s.page_flips)
    return total if seen else None


def gpu_busy_pct(start: dict[str, FdInfo], end: dict[str, FdInfo], seconds: float) -> float | None:
    """The busiest engine's time over the window, summed over the clients (lume-powerctl's
    rule), in percent of the window; None without drm-engine-* keys."""
    if seconds <= 0:
        raise CollectError("window of zero length")
    sums: dict[str, int] = {}
    for cid, e in end.items():
        s = start.get(cid)
        if s is None:
            continue
        for name, ns in e.engines.items():
            if name in s.engines:
                sums[name] = sums.get(name, 0) + max(0, ns - s.engines[name])
    if not sums:
        return None
    return round(min(100.0, max(sums.values()) / (seconds * 1e9) * 100.0), 2)


# ---------------------------------------------------------------------------------------------
# Parsing: tracefs

@dataclass(frozen=True)
class TraceEvent:
    ts_us: int                      # trace timestamp (trace clock), microseconds
    event: str                      # drm_vblank_event or drm_vblank_event_delivered
    crtc: int
    seq: int
    time_ns: int | None = None      # drm_vblank_event: the vblank time (CLOCK_MONOTONIC)
    client: str | None = None       # drm_vblank_event_delivered: the (hashed) drm_file pointer


@dataclass
class TraceDump:
    events: list[TraceEvent]
    entries: int | None = None      # header: entries in the buffer
    written: int | None = None      # header: entries written (more than in the buffer: lost)


_TRACE_LINE = re.compile(r"\s(\d+)\.(\d{1,9}):\s+(drm_vblank_event(?:_delivered)?):\s+(.*)$")
_TRACE_COUNT = re.compile(r"entries-in-buffer/entries-written:\s*(\d+)/(\d+)")


def _ts_us(sec: str, frac: str) -> int:
    return int(sec) * 1_000_000 + int((frac + "000000")[:6])


def parse_trace(text: str) -> TraceDump:
    """The `trace` file of the instance. Lines of other events and comments are skipped."""
    events: list[TraceEvent] = []
    entries = written = None
    for line in text.splitlines():
        if line.startswith("#"):
            m = _TRACE_COUNT.search(line)
            if m:
                entries, written = int(m.group(1)), int(m.group(2))
            continue
        m = _TRACE_LINE.search(line)
        if not m:
            continue
        fields = {}
        for part in m.group(4).split(","):
            k, sep, v = part.strip().partition("=")
            if sep:
                fields[k] = v
        try:
            crtc, seq = int(fields["crtc"]), int(fields["seq"])
        except (KeyError, ValueError):
            continue
        name = m.group(3)
        time_ns = client = None
        if name == "drm_vblank_event":
            try:
                time_ns = int(fields["time"])
            except (KeyError, ValueError):
                time_ns = None
        else:
            client = fields.get("file")
        events.append(TraceEvent(_ts_us(m.group(1), m.group(2)), name, crtc, seq, time_ns, client))
    return TraceDump(events, entries, written)


@dataclass
class FrameTrace:
    ts_us: list[int]                # presented frames, relative to the first one, ascending
    seqs: list[int]                 # vblank sequence of each frame
    crtc: int
    period_us: float | None         # panel period measured from the vblanks
    clients: int                    # clients that received events
    from_vblank: int                # frames stamped with the hardware vblank time


def _period(pairs: list[tuple[int, int]]) -> float | None:
    """Median of dt / dseq over consecutive (seq, time_us) pairs of one CRTC."""
    pairs = sorted(set(pairs))
    rates = [(t2 - t1) / (s2 - s1) for (s1, t1), (s2, t2) in zip(pairs, pairs[1:])
             if s2 > s1 and t2 > t1]
    return float(statistics.median(rates)) if rates else None


def frame_timestamps(dump: TraceDump) -> FrameTrace:
    """The presented frames of the game's display client (the client with the most delivered
    events), one per distinct vblank sequence, on its CRTC."""
    if dump.entries is not None and dump.written is not None and dump.written > dump.entries:
        raise CollectError(f"trace buffer overflow: {dump.written - dump.entries} events lost")
    delivered = [e for e in dump.events if e.event == "drm_vblank_event_delivered"]
    if not delivered:
        raise CollectError("no frame delivered during the segment (no flip done event)")
    per_client: dict[str, int] = {}
    for e in delivered:
        per_client[e.client or "-"] = per_client.get(e.client or "-", 0) + 1
    client = max(per_client, key=lambda c: per_client[c])     # first max wins on a tie
    mine = [e for e in delivered if (e.client or "-") == client]
    crtcs: dict[int, int] = {}
    for e in mine:
        crtcs[e.crtc] = crtcs.get(e.crtc, 0) + 1
    crtc = max(crtcs, key=lambda c: crtcs[c])
    mine = [e for e in mine if e.crtc == crtc]
    vbl = {e.seq: e.time_ns // 1000 for e in dump.events
           if e.event == "drm_vblank_event" and e.crtc == crtc and e.time_ns is not None}
    counted = any(e.seq != 0 for e in mine)
    if not counted:
        # a driver without vblank support (virtio-gpu in the vm): every flip done event
        # carries sequence 0; each delivery is one frame, at its trace time
        seqs = [0] * len(mine)
        stamps = sorted(e.ts_us for e in mine)
    else:
        first: dict[int, int] = {}
        for e in mine:
            first.setdefault(e.seq, e.ts_us)
        seqs = sorted(first)
        # one clock for every frame: the vblank time when each frame's vblank was traced,
        # else the delivery time (trace clock) for all of them
        if all(s in vbl for s in seqs):
            stamps = [vbl[s] for s in seqs]
        else:
            stamps = [first[s] for s in seqs]
    if len(stamps) < 2:
        raise CollectError("fewer than 2 frames presented during the segment")
    from_vblank = len(stamps) if counted and all(s in vbl for s in seqs) else 0
    for i in range(1, len(stamps)):
        if stamps[i] < stamps[i - 1]:
            raise CollectError("frame timestamps go back in time")
    base = stamps[0]
    period = _period(list(vbl.items()))
    if period is None and counted:
        period = _period(list(zip(seqs, stamps)))
    return FrameTrace([t - base for t in stamps], seqs, crtc, period, len(per_client), from_vblank)


def missed_frames(ts_us: list[int], hz: float) -> int:
    """Frames missed against a target rate `hz` (the panel rate, or the content's own rate):
    a gap g above 1.5 periods P counts round(g / P) - 1."""
    if hz <= 0:
        raise CollectError("target rate must be > 0")
    p = 1e6 / hz
    missed = 0
    for a, b in zip(ts_us, ts_us[1:]):
        g = b - a
        if g > MISSED_FACTOR * p:
            missed += max(1, round(g / p) - 1)
    return missed


# ---------------------------------------------------------------------------------------------
# Parsing: the segment output

@dataclass
class Snapshot:
    uptime: float
    cpu: dict = field(default_factory=dict)          # "cpuN" -> [jiffies...]
    files: list = field(default_factory=list)        # FdInfo per DRM fd


@dataclass
class Segment:
    kernel: str = "-"
    build: str = "-"
    cpumax_khz: dict = field(default_factory=dict)   # policy -> kHz
    devfreq_hz: dict = field(default_factory=dict)   # device -> max Hz
    temps_mc: dict = field(default_factory=dict)     # zone -> milli-Celsius
    battery_pct: float | None = None
    battery_status: str | None = None
    backlight: tuple | None = None                   # (brightness, max or None)
    start: Snapshot | None = None
    end: Snapshot | None = None
    trace: TraceDump | None = None
    metrics: list = field(default_factory=list)      # lume-logd rows (allowed columns only)
    warnings: list = field(default_factory=list)

    @property
    def seconds(self) -> float:
        return self.end.uptime - self.start.uptime


def _float(v) -> float | None:
    try:
        return float(v)
    except (TypeError, ValueError):
        return None


def parse_segment(text: str) -> Segment:
    """The output of segment_command. An `error` line, a missing snapshot or a missing `end`
    is a CollectError (a partial segment never becomes a record)."""
    seg = Segment()
    lines = text.splitlines()
    if PROTOCOL not in lines:
        raise CollectError("no answer from the collector on the console")
    cur: Snapshot | None = None
    fd_lines: list[str] | None = None
    trace_lines: list[str] | None = None
    header: list[str] | None = None
    ended = False

    def close_fd():
        nonlocal fd_lines
        if fd_lines is not None and cur is not None:
            cur.files.append(parse_fdinfo("\n".join(fd_lines)))
        fd_lines = None

    for raw in lines:
        if trace_lines is not None:
            if raw == "trace-end":
                seg.trace = parse_trace("\n".join(trace_lines))
                trace_lines = None
            else:
                trace_lines.append(raw)
            continue
        if raw.startswith("| "):
            if fd_lines is not None:
                fd_lines.append(raw)
            continue
        close_fd()
        tag, _, rest = raw.partition(" ")
        if tag == "error":
            raise CollectError("on the console: " + rest)
        if tag == "warn":
            seg.warnings.append(rest)
        elif tag == "uname":
            seg.kernel = rest.strip() or "-"
        elif tag == "build":
            seg.build = rest.strip() or "-"
        elif tag == "cpumax":
            k, _, v = rest.partition(" ")
            if _float(v) is not None:
                seg.cpumax_khz[k] = float(v)
        elif tag == "devfreq":
            k, _, v = rest.partition(" ")
            if _float(v) is not None:
                seg.devfreq_hz[k] = float(v)
        elif tag == "temp":
            k, _, v = rest.partition(" ")
            if _float(v) is not None:
                seg.temps_mc[k] = float(v)
        elif tag == "battery":
            cap, _, status = rest.partition(" ")
            seg.battery_pct = _float(cap)
            seg.battery_status = status.strip() if status.strip() not in ("", "-") else None
        elif tag == "backlight":
            b, _, mx = rest.partition(" ")
            if _float(b) is not None:
                seg.backlight = (float(b), _float(mx))
        elif tag == "snap":
            which, _, up = rest.partition(" ")
            cur = Snapshot(float(up.split()[0]))
            if which == "start":
                seg.start = cur
            else:
                seg.end = cur
        elif tag == "stat" and cur is not None:
            parts = rest.split()
            if parts:
                cur.cpu[parts[0]] = [int(x) for x in parts[1:] if x.isdigit()]
        elif tag == "drmfd":
            fd_lines = []
        elif tag == "trace-begin":
            trace_lines = []
        elif tag == "mhead":
            header = rest.split(",")
        elif tag == "mrow" and header is not None:
            vals = rest.split(",")
            if len(vals) == len(header):
                seg.metrics.append(dict(zip(header, vals)))
        elif tag == "end":
            ended = True
    close_fd()
    if seg.start is None or seg.end is None:
        raise CollectError("incomplete segment (no start or end snapshot)")
    if seg.seconds <= 0:
        raise CollectError("measurement window of zero length")
    if seg.trace is None:
        raise CollectError("incomplete segment (no trace)")
    if not ended:
        raise CollectError("incomplete segment (the collector did not finish)")
    # lume-logd may list a row twice (RAM pending + card file): one per uptime
    seen, rows = set(), []
    for r in seg.metrics:
        if r.get("uptime_s") in seen:
            continue
        seen.add(r.get("uptime_s"))
        rows.append(r)
    seg.metrics = rows
    return seg


# ---------------------------------------------------------------------------------------------
# Aggregation

def cpu_load(start: dict, end: dict) -> list[float]:
    """Load of each core over the window from two /proc/stat snapshots (busy = all but idle and
    iowait), in core order."""
    def key(name: str) -> int:
        return int(name[3:])
    out = []
    for name in sorted(set(start) & set(end), key=key):
        a, b = start[name], end[name]
        if len(a) < 4 or len(b) < 4:
            continue
        tot = sum(b) - sum(a)
        idle = (b[3] + (b[4] if len(b) > 4 else 0)) - (a[3] + (a[4] if len(a) > 4 else 0))
        out.append(round(max(0.0, min(100.0, (tot - idle) / tot * 100.0)) if tot > 0 else 0.0, 2))
    return out


def energy(rows: list[dict]) -> tuple[float | None, bool]:
    """Mean battery power (mW) of the rows discharging, and whether every row with a battery
    status was discharging. Without battery columns: (None, False)."""
    powers, statuses = [], []
    for r in rows:
        st = (r.get("bat_status") or "").strip()
        if st:
            statuses.append(st)
        mv, ma = _float(r.get("bat_mv")), _float(r.get("bat_ma"))
        if st == "Discharging" and mv is not None and ma is not None:
            powers.append(mv * abs(ma) / 1000.0)
    mean = round(sum(powers) / len(powers), 1) if powers else None
    return mean, bool(statuses) and all(s == "Discharging" for s in statuses)


def _mean_col(rows: list[dict], col: str) -> float | None:
    xs = [x for x in (_float(r.get(col)) for r in rows) if x is not None]
    return round(sum(xs) / len(xs), 2) if xs else None


def clocks(seg: Segment) -> dict:
    cpu = max(seg.cpumax_khz.values()) / 1000.0 if seg.cpumax_khz else None
    gpu = [v for k, v in seg.devfreq_hz.items() if "gpu" in k.lower()]
    dram = [v for k, v in seg.devfreq_hz.items() if "dmc" in k.lower() or "dram" in k.lower()]
    return {
        "cpu_max_mhz": round(cpu, 1) if cpu is not None else None,
        "gpu_max_mhz": round(max(gpu) / 1e6, 1) if gpu else None,
        "dram_max_mhz": round(max(dram) / 1e6, 1) if dram else None,
    }


def start_conditions(seg: Segment) -> dict:
    temp = max(seg.temps_mc.values()) / 1000.0 if seg.temps_mc else None
    bright = None
    if seg.backlight and seg.backlight[1]:
        bright = round(seg.backlight[0] / seg.backlight[1] * 100.0, 1)
    return {"temp_c": round(temp, 1) if temp is not None else None,
            "battery_pct": seg.battery_pct, "brightness_pct": bright}


@dataclass
class Collection:
    segment: Segment
    frames: FrameTrace
    summary: dict


def analyse(seg: Segment) -> Collection:
    """Frames, load and energy of one parsed segment, with a summary for the screen."""
    frames = frame_timestamps(seg.trace)
    start = merge_clients(seg.start.files)
    end = merge_clients(seg.end.files)
    flips = page_flips(start, end)
    gpu = gpu_busy_pct(start, end, seg.seconds)
    mean_ms, p99_ms = bf.frame_time_stats(frames.ts_us)
    panel_hz = round(1e6 / frames.period_us, 2) if frames.period_us else None
    power, discharging = energy(seg.metrics)
    temps = [c for r in seg.metrics for k, c in r.items() if k.startswith("temp_")]
    warnings = list(seg.warnings)
    n = len(frames.ts_us)
    if flips is not None and flips > 0 and abs(n - flips) / flips > FLIPS_TOLERANCE:
        warnings.append(f"trace frames {n} differ from fdinfo page flips {flips}")
    if frames.clients > 1:
        warnings.append(f"{frames.clients} DRM clients received events; the busiest was taken")
    summary = {
        "seconds": round(seg.seconds, 2),
        "frames": n,
        "fps": round((n - 1) / (frames.ts_us[-1] / 1e6), 2) if frames.ts_us[-1] > 0 else None,
        "frame_mean_ms": round(mean_ms, 3),
        "frame_p99_ms": round(p99_ms, 3),
        "panel_hz": panel_hz,
        "missed_frames": missed_frames(frames.ts_us, panel_hz) if panel_hz else None,
        "frames_with_vblank_time": frames.from_vblank,
        "fdinfo_page_flips": flips,
        "gpu_load_pct": gpu,
        "cpu_load_pct": cpu_load(seg.start.cpu, seg.end.cpu),
        "mean_power_mw": power,
        "discharging": discharging,
        "logd_rows": len(seg.metrics),
        "logd_core_fps": _mean_col(seg.metrics, "fps"),
        "logd_temp_max_c": max((x for x in (_float(t) for t in temps) if x is not None),
                               default=None),
        "warnings": warnings,
    }
    return Collection(seg, frames, summary)


def build_record(col: Collection, *, entry: bf.BenchEntry, console: str, run_index: int,
                 vsync: bool = True, tearing: bool = False, start: dict | None = None,
                 adjustments: list[str] | None = None) -> bf.RunRecord:
    """The run record (format of task 1.1), validated before it is returned. `start` overrides
    the start conditions read by the segment (task 1.5 reads them before opening the game)."""
    seg, s = col.segment, col.summary
    st = dict(start) if start is not None else start_conditions(seg)
    if st.get("temp_c") is None or st.get("battery_pct") is None:
        raise CollectError("no start temperature or battery reading for the record")
    gpu = s["gpu_load_pct"]
    rec = bf.RunRecord(
        bench_id=entry.id,
        bench_class=entry.cls,
        console=console,
        run_index=run_index,
        system={"kind": "lume", "os": "lume", "version": seg.build, "kernel": seg.kernel},
        methods={"frame_time": "drm-vblank-trace", "gpu_load": "fdinfo" if gpu is not None else "none",
                 "energy": "power-supply"},
        clocks=clocks(seg),
        panel_hz=s["panel_hz"],
        vsync=vsync,
        tearing=tearing,
        warmup_s=entry.warmup_s,
        measure_s=entry.measure_s,
        frame_ts_us=list(col.frames.ts_us),
        fps_per_second=None,
        cpu_load_pct=s["cpu_load_pct"],
        gpu_load_pct=gpu,
        energy={"mean_power_mw": s["mean_power_mw"], "discharging": s["discharging"]},
        start=st,
        adjustments=list(adjustments or []),
    )
    try:
        return bf.parse_run_record(json.loads(json.dumps(rec.to_dict())))
    except bf.FormatError as e:
        raise CollectError(f"the record does not follow the frozen format: {e}") from e


# ---------------------------------------------------------------------------------------------
# Running it

def ssh_run(host: str, cmd: str) -> tuple[int, str, str]:
    from lume_tool.dev import ssh_argv
    r = subprocess.run(ssh_argv(host, cmd), stdin=subprocess.DEVNULL, capture_output=True)
    return r.returncode, r.stdout.decode(errors="replace"), r.stderr.decode(errors="replace")


def collect(host: str, measure_s: int, run=ssh_run) -> Collection:
    """Measure one segment on the console at `host` (the game already running and warmed up).
    On an interrupt on the PC the instance is removed by a second connection."""
    try:
        rc, out, err = run(host, segment_command(measure_s))
    except KeyboardInterrupt:
        try:
            run(host, cleanup_command())
        except Exception:     # noqa: BLE001 - best effort, the console's trap also cleans up
            pass
        raise
    if rc == 255:
        raise CollectError(f"ssh to the console failed: {err.strip() or 'no answer'}")
    seg = parse_segment(out)          # an `error` line wins over the exit code
    if rc != 0:
        raise CollectError(f"the collector exited with {rc}: {err.strip()}")
    return analyse(seg)


def main(argv: list[str] | None = None) -> int:
    from lume_tool.push import PushError, cable_host
    ap = argparse.ArgumentParser(
        prog="python -m lume_tool.bench_collect",
        description="Measure one benchmark segment on the Lume console (lume-gpu 1.2).")
    ap.add_argument("--host", default=None, help="default: the console on the USB cables")
    ap.add_argument("--console", choices=("ga36", "r36s", "vm"), required=True)
    ap.add_argument("--measure", type=int, default=bf.DEFAULT_MEASURE_S, metavar="SECONDS")
    ap.add_argument("--bench-id", help="opaque id of the bench-set entry (needed for --out)")
    ap.add_argument("--class", dest="cls", choices=bf.CLASSES)
    ap.add_argument("--run-index", type=int, default=0)
    ap.add_argument("--out", type=Path, help="write the run record here (ga36 and r36s only)")
    a = ap.parse_args(argv)
    if a.host is None:
        try:
            a.host = cable_host(a.console if a.console != "vm" else None)
        except PushError as e:
            ap.error(str(e))
    try:
        col = collect(a.host, a.measure)
        print(json.dumps(col.summary, indent=2))
        if a.out:
            if a.console == "vm":
                raise CollectError("vm: logic only, the run record has no vm console")
            if not a.bench_id or not a.cls:
                raise CollectError("--out needs --bench-id and --class")
            entry = bf.BenchEntry(a.bench_id, a.cls, "heavy", "scene", measure_s=a.measure)
            bf.dump_run_record(a.out, build_record(col, entry=entry, console=a.console,
                                                   run_index=a.run_index))
            print(f"record: {a.out}")
    except (CollectError, bf.FormatError) as e:
        print(f"error: {e}", file=sys.stderr)
        return 1
    return 0


if __name__ == "__main__":
    sys.exit(main())
