"""How long a thread that is ready waits for a core, from the kernel's own scheduler events
(gpu-driver-tuning 8.8). The pure part: the script of the console, the reading and the report;
tests/device/wake_delay.py drives a console.

Two waits are told apart:

| wait    | from                                                | to                      |
|---------|-----------------------------------------------------|-------------------------|
| wake    | somebody wakes the thread (sched_waking)            | it runs (sched_switch)  |
| put off | it is taken off the core and still had work (state R) | it runs again         |

A slower tick (CONFIG_HZ) shows in both: a slice only ends at a tick when the kernel has no HRTICK.

The console measures three windows of the same length: trace off, on, off (the events are only armed in the
one in the middle). The CPU spent in the first
and the last against the one in the middle is what the trace itself weighs, when the screen does the same
in the three. A game does not: there, the same reading is done again with `armed=False`, from the same start of
the game, and the two windows in the middle are compared. The events stay in a trace
instance of our own, in RAM: the global trace is not touched. It is turned off at the end of the window,
by the trap of the script on an error or a closed connection, and by a guard in a session of its own if
the script was killed.

Groups: `game` (every process of the game cgroup), `sound` (its threads found asleep waiting for
a sound device: inside the ALSA driver, or in a poll of its file), `video` (the display and GPU threads of the kernel, and a kworker when the work it woke up for
is of the display or the GPU), `kernel` (the other threads of the kernel), `launcher`, `services` (the
other programs).
"""
from __future__ import annotations

import re
from collections import defaultdict
from dataclasses import dataclass, field

INSTANCE = "lume-wake"
BUFFER_KB = 6144            # for each core
GROUPS = ("game", "sound", "video", "kernel", "launcher", "services")
KTHREAD = 0x00200000        # PF_KTHREAD
TICK_S = 0.01               # USER_HZ of /proc, not the CONFIG_HZ of the kernel
LONG_US = 4000              # a wait worth a count: a quarter of a frame
VIDEO_WORK = re.compile(r"drm|lima|panfrost|commit_work|sun4i_(?:tcon|backend|crtc|layer)|sun6i_dsi|_vop|vop_|rockchip_dp|dma_fence|flip")
VIDEO_THREAD = re.compile(r"^card\d+-crtc|lima|panfrost|^(gp|pp)$")

SCRIPT = r"""
T='__ROOT__/sys/kernel/tracing'
P='__ROOT__/proc'
I=$T/instances/__INSTANCE__
S=__SECONDS__
off() {
	[ -d "$I" ] || return 0
	echo 0 > "$I/tracing_on"
	rmdir "$I"
} 2>/dev/null
[ -d "$T/instances" ] || { echo "error no trace in this kernel"; exit 4; }
mkdir "$I" 2>/dev/null || { echo "error another reading is on, or its guard has not ended"; exit 4; }
trap off EXIT
trap 'exit 130' INT TERM HUP
trap 'exit 141' PIPE
export I
setsid sh -c 'n=0
while [ -d "$I" ]; do
	[ $n -ge __GUARD__ ] && { echo 0 > "$I/tracing_on"; rmdir "$I"; }
	sleep 5; n=$((n + 5))
done' < /dev/null > /dev/null 2>&1 &
echo 0 > "$I/tracing_on"
echo mono > "$I/trace_clock"
echo __BUFKB__ > "$I/buffer_size_kb" || { echo "error no memory for the trace"; exit 4; }
echo 0 > "$I/options/overwrite"
echo 0 > "$I/options/irq-info" 2>/dev/null
echo 0 > "$I/options/record-cmd" 2>/dev/null
EV='sched/sched_waking sched/sched_wakeup_new sched/sched_switch workqueue/workqueue_execute_start'
for e in $EV; do
	[ -d "$I/events/$e" ] || { echo "error no event $e"; exit 4; }
done
arm() { for e in $EV; do echo $1 > "$I/events/$e/enable" || echo "error the event $e did not take $1"; done; }
G=$(ls -1td __ROOT__/sys/fs/cgroup/lume/game-* 2>/dev/null | head -n 1)
PIDS=
[ -n "$G" ] && PIDS=$(cat "$G/cgroup.procs" 2>/dev/null)
echo "uname $(uname -rv)"
echo "autogroup $(cat $P/sys/kernel/sched_autogroup_enabled 2>/dev/null || echo none)"
for p in $PIDS; do echo "game $p"; done
threads() { grep -s '' $P/[0-9]*/task/[0-9]*/stat | sed 's/^/thread /'; }
# a poll has the address of its list first, and the list starts with the number of the file
asleep() {
	for p in $PIDS; do for t in $P/$p/task/*; do
		w=$(cat $t/wchan 2>/dev/null)
		case $w in
		*snd_*|*wait_for_avail*) echo "sound ${t##*/}" ;;
		*poll*)
			a=
			read -r nr a rest < $t/syscall
			case $a in 0x*) ;; *) continue ;; esac
			n=$(dd if=$P/$p/mem bs=4 count=1 skip=$((a / 4)) | od -An -tu4 | tr -d ' ')
			case $(readlink "$P/$p/fd/$n") in /dev/snd/pcm*) echo "sound ${t##*/}" ;; esac ;;
		esac
	done; done
} 2>/dev/null
# the answer of the emulator takes up to a second: asked outside of the window, with a time of its own
frame() {
	[ -n "$PIDS" ] || return 0
	read -r up rest < $P/uptime
	echo "frame $up $(printf GET_STATUS | nc -u -w1 127.0.0.1 55355 2>/dev/null | sed -n 's/.*frames=\([0-9]*\).*/\1/p' | head -n 1)"
}
mark() {
	echo "mark $1"
	case $1 in a|c|e) frame ;; esac
	read -r up rest < $P/uptime
	echo "up $up"
	grep '^cpu[0-9]' $P/stat
	grep '^ctxt' $P/stat
	for f in __ROOT__/sys/devices/system/cpu/cpufreq/policy*/stats/time_in_state; do
		[ -r "$f" ] && sed 's/^/freq /' "$f"
	done
	for p in $PIDS; do echo "proc $(cat $P/$p/stat 2>/dev/null)"; done
	case $1 in b|d|f) echo 0 > "$I/tracing_on"; frame ;; esac
	echo "temp $(cat __ROOT__/sys/class/thermal/thermal_zone0/temp 2>/dev/null)"
}
threads
for i in 1 2 3 4 5 6 7 8; do asleep; sleep 0.13; done
mark a; sleep $S; mark b
arm 1
mark c
echo 1 > "$I/tracing_on"; sleep $S
mark d
arm 0
mark e; sleep $S; mark f
threads
for c in "$I"/per_cpu/cpu*; do
	echo "lost ${c##*/} $(sed -n -e 's/^overrun: //p' -e 's/^dropped events: //p' "$c/stats" | tr '\n' ' ')"
done
echo trace-begin
cat "$I/trace"
echo trace-end
off
[ -d "$I" ] && echo "error the trace is still there"
echo end
"""


class WakeError(RuntimeError):
    """The reading cannot be trusted or did not happen."""


def script(seconds: int, root: str = "", buffer_kb: int = BUFFER_KB, armed: bool = True) -> str:
    """The script of the console. `root` goes before the system paths (only the tests set it)."""
    if not 1 <= int(seconds) <= 60:
        raise WakeError("the window has 1 to 60 seconds")
    if "'" in root:
        raise WakeError("bad root")
    guard = 3 * int(seconds) + 120
    keys = {"ROOT": root, "INSTANCE": INSTANCE, "SECONDS": int(seconds), "GUARD": guard, "BUFKB": int(buffer_kb)}
    return re.sub(r"__([A-Z]+)__", lambda m: str(keys[m[1]]), SCRIPT if armed else SCRIPT.replace("\narm 1\n", "\n"))


@dataclass
class Thread:
    tid: int
    tgid: int
    name: str
    kernel: bool
    nice: int
    policy: int


@dataclass
class Waits:
    """The waits of one thread or group, in microseconds."""
    wake: list[float] = field(default_factory=list)
    put_off: list[float] = field(default_factory=list)
    behind: tuple[float, str] = (0.0, "-")      # the longest one, and who left the core for it

    def add(self, kind: str, us: float, who: str) -> None:
        getattr(self, kind).append(us)
        if us > self.behind[0]:
            self.behind = (us, who)


def percentile(values: list[float], p: float) -> float:
    """The nearest-rank percentile; 0 without values."""
    if not values:
        return 0.0
    v = sorted(values)
    return v[max(0, min(len(v) - 1, -int(-p * len(v) // 100) - 1))]


STAT = re.compile(r"^(?:.*/(\d+)/task/\d+/stat:)?(\d+) \((.*)\) (.+)$")


def parse_stat(line: str) -> tuple[int, int, str, list[str]] | None:
    """(tgid, tid, name, the fields from the state on) of a /proc stat line."""
    m = STAT.match(line)
    return (int(m[1] or m[2]), int(m[2]), m[3], m[4].split()) if m else None


def parse_threads(lines: list[str]) -> dict[int, Thread]:
    out = {}
    for line in lines:
        r = parse_stat(line)
        if r and len(r[3]) > 38:
            tgid, tid, name, f = r
            out[tid] = Thread(tid, tgid, name, bool(int(f[6]) & KTHREAD), int(f[16]), int(f[38]))
    return out


@dataclass
class Mark:
    up: float = 0.0
    busy: list[int] = field(default_factory=list)       # ticks of each core
    ctxt: int = 0
    freq: dict[int, int] = field(default_factory=dict)  # kHz -> ticks
    game: int = 0                                       # ticks of the game's processes
    frame: tuple[float, int] | None = None              # (uptime, frame)
    temp: float = 0.0


@dataclass
class Reading:
    uname: str = ""
    autogroup: str = ""
    game: set[int] = field(default_factory=set)
    sound: set[int] = field(default_factory=set)
    threads: dict[int, Thread] = field(default_factory=dict)
    marks: dict[str, Mark] = field(default_factory=dict)
    trace: list[str] = field(default_factory=list)


def parse(text: str) -> Reading:
    """The answer of the script; WakeError when it is cut, failed or lost events."""
    r = Reading()
    lines = text.splitlines()
    errors = [x[6:] for x in lines if x.startswith("error ")]
    if errors:
        raise WakeError("; ".join(errors))
    if not lines or lines[-1] != "end":
        raise WakeError("the answer is cut")
    begin, stop = lines.index("trace-begin"), lines.index("trace-end")
    r.trace = lines[begin + 1:stop]
    mark = Mark()
    stats = []
    for line in lines[:begin]:
        key, _, rest = line.partition(" ")
        if key == "uname":
            r.uname = rest
        elif key == "autogroup":
            r.autogroup = rest
        elif key == "game":
            r.game.add(int(rest))
        elif key == "sound":
            r.sound.add(int(rest))
        elif key == "thread":
            stats.append(rest)
        elif key == "mark":
            mark = r.marks[rest] = Mark()
        elif key == "up":
            mark.up = float(rest)
        elif re.fullmatch(r"cpu\d+", key):
            v = [int(x) for x in rest.split()]
            mark.busy.append(sum(v[:8]) - v[3] - v[4])      # all but idle and iowait
        elif key == "ctxt":
            mark.ctxt = int(rest)
        elif key == "freq":
            khz, ticks = rest.split()
            mark.freq[int(khz)] = mark.freq.get(int(khz), 0) + int(ticks)
        elif key == "proc":
            p = parse_stat(rest)
            if p:
                mark.game += int(p[3][11]) + int(p[3][12])
        elif key == "frame" and len(rest.split()) == 2:
            at, n = rest.split()
            mark.frame = (float(at), int(n))
        elif key == "temp" and rest:
            mark.temp = int(rest) / 1000
        elif key == "lost" and any(int(x) for x in rest.split()[1:]):
            raise WakeError(f"the trace lost events ({rest}): use a shorter window or a larger buffer")
    r.threads = parse_threads(stats)
    if any("LOST" in x and "EVENTS" in x for x in r.trace):
        raise WakeError("the trace lost events: use a shorter window or a larger buffer")
    return r


EVENT = re.compile(r"^.*-(\d+) +\[(\d+)\] +(?:\S+ +)?(\d+\.\d+): (\w+): (.*)$")
SWITCH = re.compile(r"^prev_comm=(.*) prev_pid=(\d+) prev_prio=-?\d+ prev_state=(\S+) ==> next_comm=(.*) next_pid=(\d+) next_prio=-?\d+$")
WAKING = re.compile(r"^comm=(.*) pid=(\d+) prio=")


@dataclass
class Found:
    seconds: float
    events: int
    groups: dict[str, Waits]
    threads: dict[int, tuple[str, str, Waits]]      # tid -> (group, name, waits)
    unfinished: int                                 # still waiting when the trace ended


def group_of(tid: int, name: str, r: Reading, work: str | None = None) -> str:
    t = r.threads.get(tid)
    base = name.split("/")[0]
    if tid in r.sound:
        return "sound"
    if (t and t.tgid in r.game) or tid in r.game:
        return "game"
    if (t and t.kernel) or (not t and base in ("kworker", "ksoftirqd", "migration", "irq")):
        if VIDEO_THREAD.search(name.removeprefix("kworker/R-").split("/")[-1] if base == "irq" else name.removeprefix("kworker/R-")):
            return "video"
        return "video" if work and VIDEO_WORK.search(work) else "kernel"
    owner = r.threads.get(t.tgid) if t else None
    return "launcher" if (owner.name if owner else name) == "lume-ui" else "services"


def analyse(r: Reading) -> Found:
    """The waits of every thread in the trace. A wake of a thread that has not left the core yet
    is no wait, unless it then leaves it and runs again with no other wake: the order came between its
    decision to sleep and the switch."""
    since: dict[int, tuple[float, str]] = {}        # tid -> (ready since, kind)
    running: dict[int, int] = {}                    # core -> tid
    early: set[int] = set()                         # woken while on a core: only a wait if no other wake comes
    waits: dict[int, tuple[str, str, Waits]] = {}
    groups: dict[str, Waits] = {g: Waits() for g in GROUPS}
    held: dict[int, tuple[str, float, str]] = {}    # kworker -> its wait, until its work says the group
    first = last = None
    events = 0

    def book(tid: int, name: str, kind: str, us: float, who: str, work: str | None = None) -> None:
        g = group_of(tid, name, r, work)
        key = -tid if work and g == "video" else tid        # one kworker does the work of many
        t = r.threads.get(tid)
        if key not in waits:
            shown = f"kworker: {work}" if key < 0 else (t.name if t else name)
            waits[key] = (g, shown, Waits())
        waits[key][2].add(kind, us, who)
        groups[g].add(kind, us, who)

    names: dict[int, str] = {}
    for line in r.trace:
        m = EVENT.match(line)
        if not m:
            continue
        cpu, at, what, args = int(m[2]), float(m[3]) * 1e6, m[4], m[5]
        first = at if first is None else first
        last = at
        events += 1
        if what in ("sched_waking", "sched_wakeup_new"):
            w = WAKING.match(args)
            if w and int(w[2]) in running.values():
                since[int(w[2])] = (at, "wake")
                early.add(int(w[2]))
            elif w and (int(w[2]) not in since or int(w[2]) in early):
                since[int(w[2])] = (at, "wake")
                early.discard(int(w[2]))
        elif what == "sched_switch":
            s = SWITCH.match(args)
            if not s:
                raise WakeError(f"a switch this does not read: {args[:120]}")
            prev, state, tid = int(s[2]), s[3], int(s[5])
            names[prev], names[tid] = s[1], s[4]
            if prev in held:                                # it left without any work
                book(prev, s[1], *held.pop(prev))
            if prev and state.startswith("R"):
                since[prev] = (at, "put_off")               # a wake while it ran was no wait
                early.discard(prev)
            running[cpu] = tid
            if tid and tid in since:
                began, kind = since.pop(tid)
                early.discard(tid)
                who = "idle core" if prev == 0 else s[1]
                if s[4].startswith("kworker/") and not s[4].startswith("kworker/R-"):
                    held[tid] = (kind, at - began, who)
                else:
                    book(tid, s[4], kind, at - began, who)
        elif what == "workqueue_execute_start":
            tid = running.get(cpu, int(m[1]))
            if tid in held:
                f = re.search(r"function[= ](\S+)", args)
                book(tid, names.get(tid, "kworker/"), *held.pop(tid), work=f[1] if f else None)
    for tid, h in held.items():
        book(tid, names.get(tid, "kworker/"), *h)
    if not events:
        raise WakeError("the trace is empty")
    on_core = set(running.values())
    return Found((last - first) / 1e6, events, groups, waits, sum(t not in on_core for t in since))


@dataclass
class Window:
    seconds: float
    busy: float             # percent of one core, all cores added
    mhz: float
    mcycles: float          # millions of busy cycles in a second: does not depend on the clock
    switches: float         # in a second
    game_ms: float          # CPU ms of the game in a second
    fps: float | None


def window(a: Mark, b: Mark) -> Window:
    s = b.up - a.up
    if s <= 0:
        raise WakeError("a window without time")
    ticks = {k: v - a.freq.get(k, 0) for k, v in b.freq.items()}
    total = sum(ticks.values())
    mhz = sum(k * v for k, v in ticks.items()) / total / 1000 if total else 0.0
    busy = (sum(b.busy) - sum(a.busy)) * TICK_S / s * 100
    fps = (b.frame[1] - a.frame[1]) / (b.frame[0] - a.frame[0]) if a.frame and b.frame else None
    return Window(s, busy, mhz, busy / 100 * mhz, (b.ctxt - a.ctxt) / s, (b.game - a.game) * TICK_S * 1000 / s, fps)


def weight(r: Reading) -> tuple[Window, Window, Window]:
    """(off, on, off) windows."""
    return tuple(window(r.marks[x], r.marks[y]) for x, y in ("ab", "cd", "ef"))     # type: ignore[return-value]


def row(name: str, w: Waits, seconds: float) -> str:
    def three(v: list[float]) -> str:
        return f"{len(v) / seconds:.0f} | {percentile(v, 50):.0f} | {percentile(v, 99):.0f} | {max(v, default=0) / 1000:.2f}"
    n = sum(x > LONG_US for x in w.wake + w.put_off)
    behind = f"{w.behind[0] / 1000:.2f} ms, {w.behind[1]}" if w.behind[0] else "-"
    return f"| {name} | {three(w.wake)} | {three(w.put_off)} | {n} | {behind} |"


HEAD = ("| {} | wakes/s | median us | 99% us | worst ms | put off/s | median us | 99% us | worst ms "
        f"| over {LONG_US // 1000} ms | the longest, behind |\n|" + "---|" * 11)


def report(r: Reading, f: Found, top: int = 12) -> str:
    out = [f"kernel {r.uname}; autogroup {r.autogroup}; {f.seconds:.1f} s of trace, {f.events} events "
           f"({f.events / f.seconds:.0f}/s), {f.unfinished} still waiting at the end", "", HEAD.format("group")]
    out += [row(g, f.groups[g], f.seconds) for g in GROUPS if f.groups[g].wake or f.groups[g].put_off]
    out += ["", HEAD.format("thread")]
    seen = sorted(f.threads.items(), key=lambda i: (GROUPS.index(i[1][0]), -len(i[1][2].wake) - len(i[1][2].put_off)))
    count: dict[str, int] = defaultdict(int)
    for tid, (g, name, w) in seen:
        count[g] += 1
        if count[g] <= (top if g in ("game", "sound") else 5):
            t = r.threads.get(abs(tid))
            how = f", nice {t.nice}" + (f", policy {t.policy}" if t.policy else "") if t and tid > 0 else ""
            first = " (first thread)" if g == "game" and tid in r.game else ""
            out.append(row(f"{g}: {name}{first}{how}", w, f.seconds))
    return "\n".join(out) + "\n\n" + weights(r)


def weights(r: Reading, armed: bool = True) -> str:
    """The three windows and, when they allow it, what the trace weighs."""
    off1, on, off2 = weight(r)
    out = ["| trace | CPU, % of a core | MHz | Mcycles/s | switches/s | game CPU ms/s | frames/s |", "|" + "---|" * 7]
    for name, w in (("off", off1), ("on" if armed else "off", on), ("off", off2)):
        out.append(f"| {name} | {w.busy:.1f} | {w.mhz:.0f} | {w.mcycles:.1f} | {w.switches:.0f} | {w.game_ms:.0f} | "
                   f"{'-' if w.fps is None else f'{w.fps:.2f}'} |")
    base = (off1.mcycles + off2.mcycles) / 2
    more, apart = on.mcycles - base, abs(off1.mcycles - off2.mcycles)
    if armed and r.game:
        out.append("\na game changes from one window to the next: what the trace weighs is this against the same reading untraced")
    elif armed:
        out.append(f"\nthe trace weighs {more:+.1f} Mcycles/s ({more / base * 100 if base else 0:+.1f}%)" if abs(more) > apart else
                   f"\nwhat the trace weighs does not show: the two windows without it already differ by {apart:.1f} Mcycles/s")
    out.append(f"{r.marks['f'].temp:.0f} C at the end")
    return "\n".join(out)
