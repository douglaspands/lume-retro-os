"""Device test: one timeline of the USB link, from the PC and from the console (usb-link-stability D2).

A round lasts up to a few minutes and changes one thing (cable, port, traffic). The PC side is its
kernel log (journalctl, no root). The console side is usb_watch_collector.sh, sent and started here:
it samples the controller to RAM, because the cable network goes down together with the USB, and is
read when the link is back. With --card it writes to /storage/logs, for a hang that only a reboot
clears.

    uv run python tests/device/usb_watch.py run --console r36s --seconds 60 --label "hub, idle" [--card]
    uv run python tests/device/usb_watch.py collect <round folder>     (the link came back later)
    uv run python tests/device/usb_watch.py summary <round folder>     (no console needed)

During a round nothing here talks to the console, so an idle round is idle. The files of a round
stay in cache/usb-watch/ (out of git), with serial numbers and MAC addresses taken out.

Verdicts: `controller-hung`, `signal-error`, `cable-removed`, `clean` and `inconclusive`, which says
what is missing. Exit 0: clean; 1: anything else; 2: the round could not run.
"""
from __future__ import annotations

import argparse
import calendar
import json
import re
import subprocess
import sys
import time
from dataclasses import dataclass, field
from pathlib import Path

sys.path.insert(0, str(Path(__file__).resolve().parents[2] / "src"))

from lume_tool import dev, push  # noqa: E402
from lume_tool.paths import REPO_ROOT  # noqa: E402

COLLECTOR = Path(__file__).resolve().with_name("usb_watch_collector.sh")
ROUNDS = REPO_ROOT / "cache" / "usb-watch"
RAM_DIR = "/run/lume-usb-watch"
CARD_DIR = "/storage/logs"
USB_DEVICES = Path("/sys/bus/usb/devices")
PC_LOG_END = "# end of the PC log"
MAX_SECONDS = 900
COLLECTOR_MARGIN = 5        # s the collector goes on after the round
BACK_TIMEOUT = 40           # s for the link to be back at the end of a round

EPISODE_GAP = 30.0          # s between two failed enumerations of the same attempt
READ_TIMEOUT = 5.0          # s the PC waits before it logs a -110 or a -62
PLUG_WINDOW = 3.0           # s around plugging in or out where a signal error may be the hand
VBUS_WINDOW = 10.0          # s after a disconnection to look at the VBUS of the console
EDGE = 10.0                 # s without samples that leave a hole in the round


# --- the PC side -----------------------------------------------------------------------------------

@dataclass
class Event:
    t: float                # PC clock, epoch
    kind: str               # up, disconnect, signal, no-answer, watchdog, hub, other
    text: str
    port: str = ""
    stall: float = 0.0      # watchdog: seconds the queue had been stopped


@dataclass
class PcLog:
    events: list[Event] = field(default_factory=list)          # of the console's port
    unidentified: list[Event] = field(default_factory=list)    # failures of a port with no name yet
    cut: bool = False                                          # the end of the log is missing


STAMP = re.compile(r"^(\d{9,}\.\d+) (?:kernel: )?(.+)$")
HUB_PORT = re.compile(r"\b(?:usb|hub) (\d+-\d+(?:\.\d+)*)-port(\d+)\b")
ROOT_PORT = re.compile(r"\busb usb(\d+)-port(\d+)\b")
DEVICE_PORT = re.compile(r"^\S+ (\d+-\d+(?:\.\d+)*)(?::\d+\.\d+)?\b")
PRODUCT = re.compile(r"\bProduct: (.*)$")
STALL = re.compile(r"timed out (\d+) ms")
MAC = re.compile(r"\b(?:[0-9a-fA-F]{2}:){5}[0-9a-fA-F]{2}\b")
FAILURES = ("signal", "no-answer", "watchdog")


def port_of(text: str) -> str:
    """The port path of a kernel line ("5-1.4"), "" when it names none."""
    if m := HUB_PORT.search(text):
        return f"{m[1]}.{m[2]}"
    if m := ROOT_PORT.search(text):
        return f"{m[1]}-{m[2]}"
    m = DEVICE_PORT.match(text)
    return m[1] if m else ""


def kind_of(text: str) -> str:
    if "USB disconnect" in text:
        return "disconnect"
    if "NETDEV WATCHDOG" in text:
        return "watchdog"
    if re.search(r"error -71\b", text) or re.search(r": -71$", text) or "Cannot enable" in text:
        return "signal"
    if re.search(r"error -(110|62)\b", text):
        return "no-answer"
    return "other"


def parse_pc(text: str, product: str, port: str = "") -> PcLog:
    """The events of the console's port. `port` is where it was at the start ("" if nowhere).

    A port belongs to the last device that named itself there, so the errors of a mouse receiver
    or of the other console are left out. Errors before any name wait for the next name on that
    port; without one they are kept apart as unidentified."""
    log = PcLog()
    owner = {port: "console"} if port else {}
    waiting: dict[str, list[Event]] = {}
    lines = text.splitlines()
    log.cut = not lines or lines[-1] != PC_LOG_END
    for line in lines:
        m = STAMP.match(line)
        if not m:
            continue
        text = m[2]
        where = port_of(text)
        if not where:
            continue
        ev = Event(float(m[1]), kind_of(text), text, where)
        if s := STALL.search(text):
            ev.stall = int(s[1]) / 1000
        if name := PRODUCT.search(text):
            before = waiting.pop(where, [])
            if name[1].strip() != product:
                owner[where] = "other"
                continue
            owner[where] = "console"
            ev.kind = "up"
            log.events += before
        if ev.kind == "disconnect" and any(
                p.startswith(where + ".") and o == "console" for p, o in owner.items()):
            ev.kind = "hub"
            log.events.append(ev)
            continue
        whose = owner.get(where)
        if whose == "console":
            log.events.append(ev)
        elif whose is None:
            waiting.setdefault(where, []).append(ev)
        elif ev.kind == "disconnect":
            owner.pop(where)
    log.unidentified = sorted((e for evs in waiting.values() for e in evs if e.kind in FAILURES),
                              key=lambda e: e.t)
    log.events.sort(key=lambda e: e.t)
    return log


def scrub(text: str) -> str:
    """Serial numbers, MAC addresses and the cable address (made from the serial) taken out."""
    text = MAC.sub("(mac)", text)
    text = re.sub(r"\benx[0-9a-f]{12}\b", "enx(mac)", text)
    text = re.sub(r"\b10\.55\.\d{1,3}\.\d{1,3}\b", "10.55.x.y", text)
    return re.sub(r"(?i)(serial(?: ?number)?:? )(?!=)\S+", r"\1(removed)", text)


def scrub_pc(text: str, products: tuple[str, ...]) -> str:
    """The USB lines of the PC log only; a device that is not a console loses its name."""
    keep = []
    for line in text.splitlines():
        m = STAMP.match(line)
        if not m or not (port_of(m[2]) or "xhci_hcd" in m[2]):
            continue
        if "Manufacturer:" in line or " input: " in line or " as /devices/" in line or "hidraw" in line:
            continue
        name = PRODUCT.search(line)
        if name and name[1].strip() not in products:
            line = line[:name.start(1)] + "(another device)"
        keep.append(scrub(line))
    return "\n".join([*keep, PC_LOG_END]) + "\n"


def read_pc_log(start: float, end: float, run=subprocess.run) -> str:
    """The kernel log of the PC between two moments. RoundError when this user cannot read it: an
    empty log would look like a clean round."""
    base = ["journalctl", "-k", "-q", "-o", "short-unix", "--no-hostname", "--no-pager"]
    if not run([*base, "-n", "1"], capture_output=True, text=True).stdout.strip():
        raise RoundError("the kernel log of the PC cannot be read (journalctl -k shows nothing)")
    r = run([*base, "--since", f"@{start:.0f}", "--until", f"@{end + 1:.0f}"],
            capture_output=True, text=True)
    if r.returncode != 0 and r.stderr.strip():
        raise RoundError(f"journalctl failed: {r.stderr.strip()}")
    return r.stdout


def find_port(product: str, devices: Path = USB_DEVICES) -> str:
    """The port of the PC where the console is now, "" when it is on none."""
    for f in sorted(devices.glob("*/product")):
        try:
            if f.read_text().strip() == product:
                return f.parent.name
        except OSError:
            continue
    return ""


# --- the console side ------------------------------------------------------------------------------

@dataclass
class Sample:
    t: float                # PC clock, epoch
    wall: int | None        # the console's own clock
    state: str
    gadget: str
    carrier: int | None
    changes: int | None
    rxb: int | None
    txb: int | None
    vbus: int | None
    role: str
    irq: int | None


@dataclass
class ConsoleLog:
    samples: list[Sample] = field(default_factory=list)
    dumps: list[tuple[float, str]] = field(default_factory=list)
    kmsg: list[tuple[float, str]] = field(default_factory=list)
    end: str = ""           # limit, stopped, or "" when the log is cut
    broken: int = 0         # sample lines cut in the middle


KMSG = re.compile(r"^kmsg (?:<\d+>)?\[\s*(\d+\.\d+)\] (.*)$")


def _int(text: str | None) -> int | None:
    return int(text) if text and text.isdigit() else None


def parse_console(text: str, offset: float) -> ConsoleLog:
    """The collector's log on the PC clock: `offset` is PC epoch minus console uptime. The uptime is
    used because the console's own clock may be wrong or be set during the round."""
    log = ConsoleLog()
    for line in text.splitlines():
        if line.startswith("sample"):
            v = dict(w.split("=", 1) for w in line.split() if "=" in w)
            if not line.endswith(" .") or "up" not in v:
                log.broken += 1
                continue
            log.samples.append(Sample(
                float(v["up"]) + offset, _int(v.get("wall")), v.get("state", "-"),
                v.get("gadget", "-"), _int(v.get("carrier")), _int(v.get("changes")),
                _int(v.get("rxb")), _int(v.get("txb")), _int(v.get("vbus")), v.get("role", "-"),
                _int(v.get("irq"))))
        elif m := re.match(r"^dump reason=(\S+) up=(\d+\.\d+)$", line):
            log.dumps.append((float(m[2]) + offset, m[1]))
        elif m := KMSG.match(line):
            log.kmsg.append((float(m[1]) + offset, m[2]))
        elif m := re.match(r"^end reason=(\w+) up=", line):
            log.end = m[1]
    return log


EVENT_LINE = re.compile(r"^(\d{4}-\d\d-\d\dT\d\d:\d\d:\d\d) (\d+) (usb|link) (OK|FAIL) (.*)$")


def zone_seconds(zone: str) -> int:
    m = re.match(r"^([+-])(\d\d)(\d\d)$", zone)
    return (1 if m[1] == "+" else -1) * (int(m[2]) * 3600 + int(m[3]) * 60) if m else 0


def parse_events(text: str, wall_offset: float, zone: str) -> list[tuple[float, str]]:
    """usb and link lines of events.log on the PC clock. They carry the console's local time, so
    `wall_offset` (PC minus console clock) and the zone read at the start bring them over."""
    out = []
    for line in text.splitlines():
        m = EVENT_LINE.match(line)
        if m and not m[5].startswith("ssh:"):
            local = calendar.timegm(time.strptime(m[1], "%Y-%m-%dT%H:%M:%S"))
            out.append((local - zone_seconds(zone) + wall_offset, f"{m[3]} {m[4]} {m[5]}"))
    return out


# --- the verdict -----------------------------------------------------------------------------------

@dataclass
class Round:
    meta: dict
    pc: PcLog
    console: ConsoleLog | None
    events: list[tuple[float, str]]
    verdict: str = "inconclusive"
    sure: bool = False
    reasons: list[str] = field(default_factory=list)
    notes: list[str] = field(default_factory=list)
    removed: int = 0
    no_link: float = 0.0

    def count(self, *kinds: str) -> int:
        return sum(e.kind in kinds for e in self.pc.events)

    def between(self, a: float, b: float) -> list[Sample]:
        return [s for s in self.console.samples if a <= s.t <= b] if self.console else []


def hms(t: float) -> str:
    return time.strftime("%H:%M:%S", time.localtime(t))


def moved(samples: list[Sample], name: str) -> bool | None:
    """Whether a counter changed over the samples; None with fewer than two values."""
    values = [v for s in samples if (v := getattr(s, name)) is not None]
    return len(set(values)) > 1 if len(values) > 1 else None


def mostly(samples: list[Sample], test) -> bool:
    return bool(samples) and sum(map(test, samples)) >= 0.8 * len(samples)


def down_spans(pc: PcLog, start: float, end: float, linked: bool) -> list[tuple[float, float]]:
    """The times without an enumerated console on the PC."""
    spans, since = [], None if linked else start
    for e in pc.events:
        if e.kind == "disconnect" and since is None:
            since = e.t
        elif e.kind == "up" and since is not None:
            spans.append((since, e.t))
            since = None
    if since is not None:
        spans.append((since, end))
    return spans


def _enumeration_hang(r: Round, failures: list[Event]) -> list[tuple[str, bool, str]]:
    """(hung|alive|unknown, sure, why) for each group of enumerations the console did not answer."""
    groups: list[list[Event]] = []
    for e in failures:
        if groups and e.t - groups[-1][-1].t <= EPISODE_GAP:
            groups[-1].append(e)
        else:
            groups.append([e])
    out = []
    for g in groups:
        a, b = g[0].t - READ_TIMEOUT, g[-1].t
        what = f"{hms(a)}-{hms(b)}: the PC saw a device that did not answer ({len(g)} errors)"
        ss = r.between(a, b)
        if len(ss) < 2:
            out.append(("unknown", False, f"{what}, and there is no console data for that time"))
            continue
        states = "/".join(sorted({s.state for s in ss}))
        if mostly(ss, lambda s: s.gadget == "-"):
            out.append(("unknown", False, f"{what}, but the gadget was not bound on the console: "
                                          "the service, not the controller"))
        elif mostly(ss, lambda s: s.role == "host"):
            out.append(("unknown", False, f"{what}, but the console's port was in the host role"))
        elif not mostly(ss, lambda s: s.vbus == 1):
            out.append(("unknown", False, f"{what}, but the console did not see VBUS all that time"))
        elif not mostly(ss, lambda s: s.state != "configured"):
            out.append(("unknown", False, f"{what}, but the console's UDC was {states}"))
        else:
            irq = moved(ss, "irq")
            seen = f"{what}; on the console the gadget was bound, VBUS on and the UDC {states}"
            if irq:
                out.append(("alive", False, f"{seen}, but its controller still took interrupts: it is "
                                            "not dead, the exchange fails"))
            elif irq is None:
                out.append(("hung", False, f"{seen}; the interrupt count is missing"))
            else:
                out.append(("hung", True, f"{seen}, with no interrupt from the controller"))
    return out


def _transmit_hang(r: Round) -> list[tuple[str, bool, str]]:
    """The same for the transmit timeouts of the PC with the console still enumerated."""
    found: dict[str, list[Event]] = {}
    for e in r.pc.events:
        if e.kind != "watchdog":
            continue
        ss = r.between(e.t - max(e.stall, READ_TIMEOUT), e.t)
        irq = moved(ss, "irq")
        if not mostly(ss, lambda s: s.state == "configured") or irq is None:
            key = "unknown"
        elif not irq:
            key = "hung"
        else:
            key = "alive" if moved(ss, "rxb") else "stuck"
        found.setdefault(key, []).append(e)
    text = {
        "hung": "with the UDC configured and no interrupt from the controller; the network function "
                "having stopped would look the same, so see the registers in the dump",
        "stuck": "with the controller taking interrupts but no data reaching the console's network: "
                 "the controller is alive, the network function is not receiving",
        "alive": "while the console was still receiving",
        "unknown": "without enough console data for that time",
    }
    return [(k if k in ("hung", "alive") else "unknown", False,
             f"{hms(v[0].t)}-{hms(v[-1].t)}: {len(v)} transmit timeout(s) on the PC {text[k]}")
            for k, v in found.items()]


def _removals(r: Round, spans: list[tuple[float, float]]) -> tuple[list[float], list[str]]:
    """Disconnections with the cable out (VBUS gone on the console), and why the others are not."""
    removed, open_ = [], []
    for e in r.pc.events:
        if e.kind != "disconnect":
            continue
        back = next((b for a, b in spans if a == e.t), e.t)
        ss = [s for s in r.between(e.t, min(back, e.t + VBUS_WINDOW)) if s.vbus is not None]
        off = sum(s.vbus == 0 for s in ss)
        if off >= 2 and off * 2 >= len(ss):
            removed.append(e.t)
        elif len(ss) < 2:
            later = any(u.kind == "up" and u.t == back for u in r.pc.events)
            open_.append(f"{hms(e.t)}: disconnection, "
                         f"{f'back after {back - e.t:.1f} s' if later else 'not back in this round'}, "
                         "with too few console samples to tell a pulled cable from a drop")
        else:
            open_.append(f"{hms(e.t)}: disconnection with VBUS still on at the console: a drop, or the "
                         "cable out with the charger on the DC port or a late VBUS reading")
    return removed, open_


def _holes(r: Round, start: float, end: float) -> list[str]:
    """What is missing to call a round without failures clean."""
    out = []
    if r.pc.cut:
        out.append("the PC log is cut: its end is missing")
    if not r.console or not r.console.samples:
        return [*out, "there is no console data"]
    times = [start, *(s.t for s in r.between(start, end)), end]
    for a, b in zip(times, times[1:]):
        if b - a > EDGE:
            out.append(f"no console samples from {hms(a)} to {hms(b)}")
    return out


def judge(r: Round) -> Round:
    start, end = r.meta["start"], r.meta["end"]
    linked = bool(r.meta.get("port"))
    r.pc.events = [e for e in r.pc.events if start <= e.t <= end]
    spans = down_spans(r.pc, start, end, linked)
    # failures of a port that never said who it is count only while the console was missing
    stray = [e for e in r.pc.unidentified if any(a <= e.t <= b for a, b in spans)]
    if stray:
        r.pc.events = sorted([*r.pc.events, *stray], key=lambda e: e.t)
        r.notes.append(f"{len(stray)} error(s) on port {', '.join(sorted({e.port for e in stray}))}, "
                       "where no device said its name while the console was missing: taken as its own")
    r.no_link = sum(b - a for a, b in spans)
    removed, open_ = _removals(r, spans)
    r.removed = len(removed)

    signal = [e for e in r.pc.events if e.kind == "signal"]
    ups = [e.t for e in r.pc.events if e.kind == "up"]
    by_hand = [e for e in signal
               if any(abs(e.t - t) <= PLUG_WINDOW for t in removed)
               or (any(0 <= u - e.t <= PLUG_WINDOW for u in ups)
                   and any(a <= e.t <= b and (a in removed or (a == start and not linked))
                           for a, b in spans))]
    steady = len(signal) - len(by_hand)
    hangs = _enumeration_hang(r, [e for e in r.pc.events if e.kind == "no-answer"]) + _transmit_hang(r)
    hung = [h for h in hangs if h[0] == "hung"]
    unsettled = [h[2] for h in hangs if h[0] != "hung"]
    signal_text = f"{steady} signal error(s) on the PC with the cable in place"

    if r.count("hub"):
        r.notes.append("the hub itself left the PC during the round: its cable, power or port")
    if r.console and r.console.broken:
        r.notes.append(f"{r.console.broken} console sample(s) cut in the middle were ignored")
    if r.console and r.console.samples and not r.console.end:
        r.notes.append("the console log has no end: it was cut, or read before the collector ended")
    if r.console:
        steps = [s.wall - s.t for s in r.console.samples if s.wall is not None]
        if steps and max(steps) - min(steps) > 3:
            r.notes.append("the console's clock was set during the round: its events.log lines may "
                           "be out of place (the samples are not)")

    if hung:
        r.verdict = "controller-hung"
        r.sure = any(h[1] for h in hung) and not steady
        r.reasons = [h[2] for h in hung]
        if steady:
            r.reasons.append(f"also {signal_text}: repeat with another cable to be sure")
        r.notes += unsettled + open_
    elif steady:
        r.verdict = "signal-error"
        r.sure = not unsettled
        r.reasons = [f"{signal_text}: the cable, the port, the hub or the console's connector; change "
                     "one at a time to know which"]
        r.notes += unsettled + open_
    elif unsettled or open_ or by_hand:
        r.reasons = unsettled + open_
        if by_hand:
            r.reasons.append(f"{len(by_hand)} signal error(s), only while the cable was being plugged in "
                             "or out: it may be the hand; repeat without touching it")
    elif removed:
        r.verdict, r.sure = "cable-removed", True
        r.reasons = [f"{len(removed)} disconnection(s), each with VBUS gone at the console (the cable "
                     "out, or the port without power)"]
    elif spans:
        r.reasons = ["the PC had no console on its USB for "
                     f"{r.no_link:.0f} s and logged no error for it"]
        if mostly(r.between(*spans[0]), lambda s: s.vbus == 1 and s.state != "configured"):
            r.reasons.append("the console had VBUS and no PC: a hung controller, only the charger, or a "
                             "cable without data")
    else:
        holes = _holes(r, start, end)
        ss = r.between(start, end)
        if any(s.state != "configured" for s in ss):
            holes.append("the PC logged nothing, but the console's UDC left the configured state")
        elif moved(ss, "changes"):
            holes.append("the PC logged nothing, but the console's network carrier changed")
        r.reasons = holes or ["no disconnection and no error, on the PC and on the console"]
        if not holes:
            r.verdict, r.sure = "clean", True
    return r


TITLE = {
    "controller-hung": "the console's controller hung", "signal-error": "signal error",
    "cable-removed": "cable removed", "clean": "clean", "inconclusive": "inconclusive",
}


def summary(r: Round) -> str:
    m = r.meta
    ss = r.between(m["start"], m["end"])
    watchdogs = [e for e in r.pc.events if e.kind == "watchdog"]
    stalled = (f", from {hms(watchdogs[0].t - watchdogs[0].stall)} to {hms(watchdogs[-1].t)}"
               if watchdogs else "")
    sure = "" if r.verdict == "inconclusive" or r.sure else " (probable, not proved)"
    dumps = ", ".join(f"{hms(t)} {why}" for t, why in r.console.dumps) if r.console else ""
    lines = [
        f"round: {m['console']}, {m['label'] or 'no label'}, {hms(m['start'])}, "
        f"{m['end'] - m['start']:.0f} s",
        f"clock: console {-m['wall_offset']:+.1f} s from the PC (read within {m['clock_error']:.1f} s)",
        f"disconnections: {r.count('disconnect')} ({r.removed} with the cable out)",
        f"signal errors (-71, Cannot enable): {r.count('signal')}",
        f"no-answer errors (-110, -62): {r.count('no-answer')}",
        f"transmit timeouts (NETDEV WATCHDOG): {len(watchdogs)}{stalled}",
        f"time without a link: {r.no_link:.1f} s",
        f"console samples: {len(ss)}; register dumps: {dumps or 'none'}",
        f"VERDICT: {TITLE[r.verdict]}{sure}",
        *(f"  because {x}" for x in r.reasons),
        *(f"  note: {x}" for x in r.notes),
    ]
    return "\n".join(lines)


def timeline(r: Round) -> str:
    start, end = r.meta["start"], r.meta["end"]
    rows = [(e.t, "pc", f"[{e.kind}] {e.text}") for e in r.pc.events]
    rows += [(t, "console", f"events.log: {x}") for t, x in r.events]
    if r.console:
        last = None
        for s in r.console.samples:
            now = (s.state, s.gadget != "-", s.carrier, s.vbus, s.role)
            if now != last:
                rows.append((s.t, "console", f"state={s.state} bound={'yes' if now[1] else 'no'} "
                                             f"carrier={s.carrier} vbus={s.vbus} role={s.role} irq={s.irq}"))
            last = now
        rows += [(t, "console", f"registers dumped: {why}") for t, why in r.console.dumps]
        rows += [(t, "console", f"kernel: {x}") for t, x in r.console.kmsg]
    return "\n".join(f"{hms(t)} {who:<7} {x}"
                     for t, who, x in sorted(rows, key=lambda x: x[0]) if start - 1 <= t <= end + 1)


def load_round(folder: Path) -> Round:
    meta = json.loads((folder / "meta.json").read_text())

    def text(name: str) -> str | None:
        f = folder / name
        return f.read_text(errors="replace") if f.exists() else None

    pc = parse_pc(text("pc.log") or "", meta["product"], meta["port"])
    console = text("console.log")
    return judge(Round(meta, pc, None if console is None else parse_console(console, meta["offset"]),
                       parse_events(text("events.log") or "", meta["wall_offset"], meta["zone"])))


def report(folder: Path) -> int:
    r = load_round(folder)
    text = summary(r)
    (folder / "summary.txt").write_text(f"{text}\n\n{timeline(r)}\n")
    print(timeline(r))
    print(f"\n{text}\nfiles: {folder}")
    return 0 if r.verdict == "clean" else 1


# --- the round -------------------------------------------------------------------------------------

class RoundError(RuntimeError):
    pass


# events.log uses the zone of /etc/timezone (log_tz in logs.sh), which an ssh session does not have
CLOCK = ("read -r z 2>/dev/null </etc/timezone; f=/usr/share/zoneinfo/$z; [ -f \"$f\" ] && export TZ=\":$f\"; "
         "read -r u _ </proc/uptime; echo \"$u $(date '+%s %z')\"; cat /proc/sys/kernel/random/boot_id")
EVENTS = (f"cat {push.EVENTS_LOG} /run/lume/logs/events.pending 2>/dev/null | "
          "grep -E '^[^ ]+ [0-9]+ (usb|link) ' | tail -n 500")


def quiet_remote(host: str) -> push.Remote:
    """ssh without the shared channel: its keep-alive every 3 s would be traffic on an idle round."""
    remote = push.Remote(host)
    remote.drop_channel()
    remote.base = remote.plain_base
    return remote


def script_of(out: str) -> str:
    """The collector's own copy on the console, one per round: never written over while it runs."""
    return f"{RAM_DIR}/{Path(out).stem}.sh"


def start_command(out: str, seconds: int) -> str:
    """Detached (setsid, no terminal files): the ssh session dies with the cable. One at a time."""
    return (f"for p in {RAM_DIR}/*.pid; do [ -e \"$p\" ] && kill -0 \"$(cat \"$p\")\" 2>/dev/null && "
            "{ echo busy; exit 0; }; done; "
            f"OUT={out} PIDFILE={RAM_DIR}/collector.pid LIMIT={seconds + COLLECTOR_MARGIN} "
            f"setsid sh {script_of(out)} >/dev/null 2>&1 </dev/null & sleep 1; "
            f"[ -s {out} ] && echo started")


def fetch(remote, folder: Path, meta: dict, sleep=time.sleep) -> bool:
    """The console's files into the round folder; False when the log is not there (a reboot with
    the log in RAM). The collector's own files go away from the console once it has ended."""
    out = meta["out"]
    for _ in range(COLLECTOR_MARGIN + 5):
        text = remote.run(f"cat {out} 2>/dev/null || true")
        same_boot = remote.run(CLOCK).split()[-1] == meta["boot_id"]
        if not text or not same_boot or re.search(r"^end reason=", text, re.M):
            break
        sleep(1)
    (folder / "events.log").write_text(scrub(remote.run(f"{EVENTS} || true")))
    if not text:
        return False
    (folder / "console.log").write_text(scrub(text))
    if not same_boot or re.search(r"^end reason=", text, re.M):
        remote.run(f"rm -f {out} {script_of(out)}; rmdir {RAM_DIR} 2>/dev/null; true")
    return True


def cmd_run(args) -> int:
    host = args.host or push.cable_host(args.console)
    if refusal := push.console_refusal(push.identify_at(host), args.console):
        raise RoundError(refusal)
    remote = quiet_remote(host)
    product = f"Lume {args.console.upper()}"
    port = find_port(product)
    if not port:
        raise RoundError(f"no {product} on the USB of this PC")
    stamp = time.strftime("%Y%m%d-%H%M%S")
    out = f"{CARD_DIR if args.card else RAM_DIR}/usb-watch-{stamp}.log"

    remote.run(f"mkdir -p {RAM_DIR} && cat > {script_of(out)}", stdin=COLLECTOR)
    before = time.time()
    first, boot_id = remote.run(CLOCK).splitlines()[:2]
    after = time.time()         # the answer comes right after the reading; the handshake is before it
    up, wall, zone = first.split()
    answer = remote.run(start_command(out, args.seconds)).strip()
    if answer != "started":
        raise RoundError("a collector of another round is still running on the console"
                         if answer == "busy" else "the collector did not start on the console")

    start = time.time()
    folder = ROUNDS / f"{args.console}-{stamp}"
    folder.mkdir(parents=True)
    meta = {"console": args.console, "product": product, "label": args.label, "port": port,
            "start": start, "end": start + args.seconds, "offset": after - float(up),
            "wall_offset": after - int(wall), "clock_error": after - before, "zone": zone,
            "boot_id": boot_id, "out": out, "card": args.card}
    save_meta(folder, meta)
    print(f"round on the {args.console} (PC port {port}) for {args.seconds} s; files: {folder}", flush=True)
    try:
        time.sleep(args.seconds)
    except KeyboardInterrupt:
        meta["end"] = time.time()
        save_meta(folder, meta)
        print("round cut short; the collector ends by itself", flush=True)
    raw = read_pc_log(meta["start"], meta["end"])
    products = tuple(f"Lume {c.upper()}" for c in push.CONSOLES)
    (folder / "pc.log").write_text(scrub_pc(raw, products))
    time.sleep(1)               # the last kernel lines of the round are in; the collector ends soon

    if not dev.wait_for_console(host, BACK_TIMEOUT):
        report(folder)
        print("the console does not answer: its side is missing above. When the link is back:\n"
              f"  uv run python tests/device/usb_watch.py collect {folder}")
        if not args.card:
            print("its log is in RAM: a reboot loses it (use --card when a reboot may be needed)")
        return 1
    return finish(remote, folder, meta)


def finish(remote, folder: Path, meta: dict) -> int:
    if not fetch(remote, folder, meta):
        print(f"the console has no {meta['out']}: it was in RAM and the console restarted, or it was "
              "read before")
    return report(folder)


def save_meta(folder: Path, meta: dict) -> None:
    (folder / "meta.json").write_text(json.dumps(meta, indent=1) + "\n")


def cmd_collect(args) -> int:
    meta = json.loads((args.folder / "meta.json").read_text())
    host = args.host or push.cable_host(meta["console"])
    if refusal := push.console_refusal(push.identify_at(host), meta["console"]):
        raise RoundError(refusal)
    return finish(quiet_remote(host), args.folder, meta)


def round_seconds(text: str) -> int:
    if not text.isdigit() or not 10 <= int(text) <= MAX_SECONDS:
        raise argparse.ArgumentTypeError(f"from 10 to {MAX_SECONDS} seconds")
    return int(text)


def main(argv: list[str] | None = None) -> int:
    ap = argparse.ArgumentParser(description=__doc__.splitlines()[0])
    sub = ap.add_subparsers(dest="cmd", required=True)
    p = sub.add_parser("run", help="one round")
    p.add_argument("--console", required=True, choices=push.CONSOLES)
    p.add_argument("--host", help="the console's address (default: found on the cables)")
    p.add_argument("--seconds", type=round_seconds, default=300)
    p.add_argument("--label", default="", help="what this round has: cable, port, traffic")
    p.add_argument("--card", action="store_true", help="console log on the card, to survive a reboot")
    p.set_defaults(func=cmd_run)
    p = sub.add_parser("collect", help="read the console's side later and judge again")
    p.add_argument("folder", type=Path)
    p.add_argument("--host")
    p.set_defaults(func=cmd_collect)
    p = sub.add_parser("summary", help="judge a round again from its files")
    p.add_argument("folder", type=Path)
    p.set_defaults(func=lambda args: report(args.folder))
    args = ap.parse_args(argv)
    try:
        return args.func(args)
    except (RoundError, push.PushError, OSError) as e:
        print(f"usb_watch: {e}", file=sys.stderr)
        return 2


if __name__ == "__main__":
    sys.exit(main())
