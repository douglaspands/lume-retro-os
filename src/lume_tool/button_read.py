"""How often a console reads its controls, what a reading costs, and which buttons arrive (gpu-driver-tuning 8.9).
The pure part; tests/device/button_read.py drives a console.

| console | read by                                                    | event of the kernel            |
|---------|------------------------------------------------------------|--------------------------------|
| GA36    | gamepad_poll, a timer since patch 0006 of 2026-12-30       | hrtimer_expire_entry and _exit |
| GA36    | gamepad_poll, a delayed work before that                   | workqueue_execute_start, _end  |
| R36S    | the sticks only: input_dev_poller_work (the buttons are interrupts) | workqueue_execute_start, _end |

The trace is an instance of our own in RAM; the trap of the script removes it, also when the connection closes.
"""
from __future__ import annotations

import re
import struct
from dataclasses import dataclass

INSTANCE = "lume-buttons"
READERS = ("gamepad_poll", "input_dev_poller_work")
BUTTONS = {0x130: "A", 0x131: "B", 0x133: "X", 0x134: "Y", 0x136: "L1", 0x137: "R1", 0x138: "L2", 0x139: "R2",
           0x13a: "Select", 0x13b: "Start", 0x13d: "L3", 0x13e: "R3", 0x220: "Up", 0x221: "Down", 0x222: "Left", 0x223: "Right"}
AGAIN_S = 0.06              # a press this soon after the same button was let go is a bounce, not a person

SCRIPT = r"""
I=/sys/kernel/tracing/instances/__INSTANCE__
off() { [ -d "$I" ] && { echo 0 > "$I/tracing_on"; rmdir "$I"; }; } 2>/dev/null
mkdir "$I" 2>/dev/null || { echo "error no trace in this kernel, or another reading is on"; exit 4; }
trap off EXIT
trap 'exit 130' INT TERM HUP PIPE
echo 0 > "$I/tracing_on"
echo mono > "$I/trace_clock"
echo 2048 > "$I/buffer_size_kb"
echo 0 > "$I/options/overwrite"
for e in timer/hrtimer_expire_entry timer/hrtimer_expire_exit workqueue/workqueue_execute_start workqueue/workqueue_execute_end; do
	echo 1 > "$I/events/$e/enable" || { echo "error no event $e"; exit 4; }
done
echo 1 > "$I/tracing_on"; sleep __SECONDS__; echo 0 > "$I/tracing_on"
echo "mhz $(($(cat /sys/devices/system/cpu/cpu0/cpufreq/scaling_cur_freq) / 1000))"
for c in "$I"/per_cpu/cpu*; do sed -n -e 's/^overrun: /lost /p' -e 's/^dropped events: /lost /p' "$c/stats"; done
grep -E 'hrtimer_expire|workqueue_execute' "$I/trace"
"""

LINE = re.compile(r"\[(\d+)\]\s+(?:\S+\s+)?([\d.]+): (hrtimer_expire_entry|hrtimer_expire_exit|workqueue_execute_start|workqueue_execute_end): "
                  r"(?:hrtimer=|work struct )(?:0x)?([0-9a-f]+)(.*)")


@dataclass
class Reads:
    how: str                # "timer", "work" or "" when nothing read the controls
    gaps_ms: list[float]    # between the starts of two readings, sorted
    cost_us: list[float]    # of each reading, sorted; empty when the trace has no ends
    lost: int
    mhz: int


def script(seconds: int) -> str:
    return SCRIPT.replace("__INSTANCE__", INSTANCE).replace("__SECONDS__", str(int(seconds)))


def parse(text: str) -> Reads:
    if m := re.search(r"^error (.*)", text, re.M):
        raise ValueError(m[1])
    starts, open_, cost, how = [], {}, [], ""
    for m in LINE.finditer(text):
        cpu, at, kind, what, rest = m[1], float(m[2]), m[3], m[4], m[5]
        if kind.endswith(("entry", "start")):
            if any(re.search(rf"\b{r}\b", rest) for r in READERS):
                starts.append(at)
                open_[cpu, what] = at
                how = "timer" if kind.startswith("hrtimer") else "work"
        elif (cpu, what) in open_:
            cost.append((at - open_.pop((cpu, what))) * 1e6)
    starts.sort()
    mhz = re.search(r"^mhz (\d+)", text, re.M)
    return Reads(how, sorted((b - a) * 1e3 for a, b in zip(starts, starts[1:])), sorted(cost),
                 sum(int(x) for x in re.findall(r"^lost (\d+)", text, re.M)), int(mhz[1]) if mhz else 0)


def report(r: Reads) -> str:
    if not r.gaps_ms:
        return "nobody read the controls in this window"

    def at(v: list[float], part: float) -> float:
        return v[min(len(v) - 1, int(len(v) * part))]
    g = r.gaps_ms
    out = f"read by a {r.how}, {len(g) + 1} readings: every {at(g, .5):.1f} ms (99% {at(g, .99):.1f}, worst {g[-1]:.1f}); {r.mhz} MHz at the end"
    if r.cost_us:
        c = r.cost_us
        out += (f"\na reading costs {at(c, .5):.0f} us (99% {at(c, .99):.0f}, worst {c[-1]:.0f}), "
                f"{sum(c) / len(c) / (sum(g) / len(g)) / 10:.2f}% of a core, the trace itself included")
    return out + (f"\n{r.lost} events LOST: read again" if r.lost else "")


class Presses:
    """The key events of a device as the kernel writes them (struct input_event), as they arrive."""

    def __init__(self, bits: int):
        self.form = struct.Struct("<IIHHi" if bits == 32 else "<QQHHi")
        self.rest = b""
        self.down: dict[int, float] = {}
        self.up: dict[int, float] = {}
        self.count: dict[str, int] = {}
        self.taps: list[tuple[str, float, float]] = []     # button, when (seconds), how long (ms)
        self.doubled: dict[str, int] = {}

    def feed(self, data: bytes) -> list[str]:
        """The names of the buttons pressed in `data`."""
        data = self.rest + data
        whole = len(data) - len(data) % self.form.size
        self.rest, new = data[whole:], []
        for sec, usec, kind, code, value in self.form.iter_unpack(data[:whole]):
            if kind != 1 or value == 2:
                continue
            at, name = sec + usec / 1e6, BUTTONS.get(code, f"key {code:#x}")
            if value:
                self.down[code] = at
                self.count[name] = self.count.get(name, 0) + 1
                if at - self.up.get(code, -9) < AGAIN_S:
                    self.doubled[name] = self.doubled.get(name, 0) + 1
                new.append(name)
            elif code in self.down:
                self.up[code] = at
                start = self.down.pop(code)
                self.taps.append((name, start, (at - start) * 1e3))
        return new

    def missing(self) -> list[str]:
        return [n for n in BUTTONS.values() if n not in self.count]

    def report(self) -> str:
        rows = []
        for n, c in self.count.items():
            ms = sorted(t[2] for t in self.taps if t[0] == n) or [0]
            rows.append(f"{n}: {c} presses, shortest {ms[0]:.0f} ms, half {ms[len(ms) // 2]:.0f} ms" + (f", DOUBLED {self.doubled[n]}" if n in self.doubled else ""))
        return "\n".join([*rows, "never seen: " + (", ".join(self.missing()) or "none, all the buttons arrived")])
