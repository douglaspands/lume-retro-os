"""Device test: a link cable match between two consoles on the PC's cables (change lume-link 2.4).

Both consoles stay in the device role; `lume link-proxy` relays the match. The game opens from the
launcher of each one, with a copy in RAM of the RetroArch frontend script that adds the netplay
arguments (a bind mount, gone at the end and at any reboot): the centre hosts, the member connects
to the PC's address on its own cable. Nothing of the build changes.

    uv run python tests/device/link_match.py --game <text in the file name> [--member-game <text>]
        [--center r36s] [--system gba] [--hold 60] [--cut] [--keep-open] [--shots DIR] [--core DIR]
        [--use-core ID]

--system also takes the two-pad systems (nes, snes, mastersystem, megadrive, sg1000, segacd,
sega32x, pcengine, pcenginecd, atari2600, psx and the arcade boards): RetroArch's netplay sends
each console's buttons, the centre is player 1 and the member player 2, on the same game; the
RetroArch settings of the core's link mode in the catalog (`link` in systems.json) go into the
session with the others.

--system gb and gbc use the core's own cable (a `core_options` link mode, lume-link 8.1): no
netplay; the core options of each role (the centre the server on its own cable address, the member
the client of the PC's address on its cable) go into the RAM copy of the core's options file, and
the proxy relays the port of the mode. The game only uses the cable in its link room, so data both
ways is checked with --keep-open, while a person plays.

--use-core ID plays on another core of the system that the console has (the arcade boards link on
FinalBurn Neo, not on their default FB Alpha 2012): its library and its .info go in RAM over the
default core's (bind mounts, gone at the end and at any reboot), and its link mode gives the
settings.

--core DIR tries a core under test: DIR/<arch>/<name>_libretro.so (arch armv7 or aarch64) goes in
RAM over the console's <name>_libretro.so and <name>_lume_libretro.so (bind mounts, gone at the end
and at any reboot), and the core's `link:` log lines are printed.

--system n64 uses the input lockstep inside parallel_n64_lume over the netpacket (lume-link 12):
the centre hosts and the member connects like any netplay match, both open the same game, and the
core's log decides: the `[parallel-n64] link:` lines of the match are read from the frontend log, the
per-second lines (frames, shown twice, waited) are printed, and the test fails on a `desync` or a
`refused` sync (or a console that expects a desync).

Checks: the two games run; the connection is up on both and through the proxy; data goes both ways
for --hold seconds; with --cut, the proxy goes away and each game goes on alone. The match plays on
copies in RAM of the save, RetroArch's settings and the core options: the card is only read. A game
that somebody opens runs as always and stops the test, and so does a button pressed on a console
(link_guard.py; not with --keep-open, where a person plays). --core and --use-core still cover the
core for every game until the match ends. No game name is printed; the captures of --shots show the game: read them, then delete
them.

`run_match` is the match itself; `tests/device/link_suite.py` (lume-link 9.7) runs one per system
with more checks: both consoles at the launcher home first, recorded buttons to the game's link
menu, the performance mode of a match sent to both consoles once both games run (`match on` to
the power service, as lume-run does for a match of the launcher, task 5.7) and seen in effect,
the speed of the match during the hold under it, and a cut made by the proxy when the hold ends,
after which each game must run alone at its own speed.

The speed of a console is the metrics' fps: RetroArch's video frame counter over 5 s. It also
counts the picture RetroArch shows again while netplay waits for the other console, and while
netplay catches up the frame limiter is off: the member of a netplay match reads 70 to 90 fps
for a 60 fps game. The game frames of both consoles advance together, so the speed of the match
is the lower of the two figures (see `match_speed`).
"""
from __future__ import annotations

import argparse
import contextlib
import re
import shlex
import signal
import subprocess
import sys
import time
from dataclasses import dataclass, field
from pathlib import Path

from link_guard import (CARD_FILES, Health, SomebodyPlays, Touch, Unwell, WrongGame, card_files, dispatcher, folder_keys,
                        health_loop, in_ram, nobody_watches, touch_loop)

PORT = 55435
# `lume` in this Python: `uv run` in a worktree makes another .venv there first
LUME = (sys.executable, "-m", "lume_tool.cli")
SCRIPT = "/usr/libexec/lume/frontends/retroarch"
WORK = "/run/lume-link-test"
RAM_CFG = "/home/game/.config/retroarch/retroarch.cfg"
CORES = "/usr/lib/libretro"
INFO = "/usr/share/lume/libretro-info"
EXTRA = "/run/lume/retroarch-extra.cfg"
# what the frontend script already gave from the factory settings
APPLIED = "/storage/system/lume/factory-applied"
# a match is announced to nobody: RetroArch's defaults tell its public lobby and open the router
EXTRA_KEYS = ('netplay_public_announce = "false"', 'netplay_nat_traversal = "false"')
# RetroArch's core options, copied for the match: <folder>/<folder>.opt per core, <folder>/<game>.opt per game
OPTIONS = "/home/game/.config/retroarch/config"
OPTIONS_COPY = f"{WORK}/home/config"
# the options folder of a core is the library_name it reports, which its _lume build keeps
OPTIONS_FOLDER = {"gambatte_lume": "Gambatte", "parallel_n64_lume": "ParaLLEl N64"}
# cores whose own input lockstep runs over the netpacket (lume-link 12): the log of the session
LOCKSTEP_CORES = {"parallel_n64_lume", "bluemsx_lto_lume"}
LOCKSTEP_TAGS = ("[parallel-n64] link: ", "[bluemsx] link: ")
EVENTS = "/storage/logs/events.log"
FRONTEND_LOG = "/var/log/frontend.log"
# the power service (aports/lume-power): its FIFO takes `match on|off` (lume_core::power, 5.7)
# and its state has a `match on` line while a match is on. Since lume-integration 3.2 both are in
# its folder of the channel contract (power/cmd, power/state); an image from before has the FIFO
# at the folder's path and power.state (a link to power/state on a newer one)
POWER_FIFO = "/run/lume/power/cmd"
POWER_FIFO_OLD = "/run/lume/power"
POWER_STATE = "/run/lume/power/state"
POWER_STATE_OLD = "/run/lume/power.state"
POWER_STATE_CAT = f"cat {POWER_STATE} 2>/dev/null || cat {POWER_STATE_OLD} 2>/dev/null || true"
# the time both consoles get to see a cut made by the proxy
CUT_SEEN = 30
# a game alone after the cut runs at its nominal speed: above this share it runs unthrottled
# (RetroArch left its netplay catch-up on, 2026-12-21: hundreds of fps on the GA36)
ALONE_MAX = 1.10
# the panels' refresh (video_refresh_rate of retroarch-<console>.cfg)
PANEL_HZ = {"r36s": 59.021554, "ga36": 55.130680}
# how far from it a game still follows the panel (audio_max_timing_skew of the same file)
PANEL_SKEW = {"r36s": 0.025, "ga36": 0.005}
# the default time of the open_game step of `lume dev run` (lume_tool.scripts)
OPEN_TIMEOUT = 60.0
# seconds between two speed samples: the metrics take one every 5 s
SAMPLE_EVERY = 5
# the metrics of lume-logd: the batch in RAM (header and the rows not yet on the card) and the
# card's file of the boot. logd moves the batch to the card on every state change of the
# frontend, every 60 s and at every sample while RetroArch does not answer, so the last row is
# in either place
METRICS_RAM = "/run/lume/logs"
METRICS_CARD = "/storage/logs/metrics"
# a game alone is read from the first metrics row whose 5 s window began this long after the
# cut (the catch-up of the netplay ends with the connection), and waited for this long
ALONE_AFTER = 2 * SAMPLE_EVERY
ALONE_WAIT = 45
# the time events.log gets to show the profile event, once the power state says the match is on
EVENTS_GRACE = 5


def _system(system: str) -> dict:
    from lume_tool import catalog

    s = next((s for s in catalog.load()["systems"] if s["id"] == system), None)
    if s is None:
        raise SystemExit(f"system {system} is not in the catalog")
    return s


def match_core(system: str, arch: str, use: str | None = None) -> str | None:
    """The core of the match: `use` (one of the system's cores) or the default core on `arch`."""
    from lume_tool import catalog

    s = _system(system)
    if use is None:
        return catalog.default_core(s, arch)
    if use not in catalog.core_refs(s):
        raise SystemExit(f"core {use} is not a core of {system}")
    return use


# A match outside the catalog's rules, for a measurement only (set by run_match from
# --include-paused and --retroarch): a paused system played, and RetroArch settings of the mode
# replaced (lume-link 11.11: the Sega CD with a longer input latency).
INCLUDE_PAUSED = False
RETROARCH_OVERRIDES: dict[str, str] = {}


def unpaused(cat: dict) -> dict:
    """The catalog with no system paused in any link mode."""
    import copy

    cat = copy.deepcopy(cat)
    for core in cat["cores"].values():
        for m in core.get("link", []):
            m.pop("paused", None)
    return cat


def overridden(mode: dict | None) -> dict | None:
    """The mode with RETROARCH_OVERRIDES over its RetroArch settings."""
    if mode is None or not RETROARCH_OVERRIDES:
        return mode
    return {**mode, "retroarch": {**mode.get("retroarch", {}), **RETROARCH_OVERRIDES}}


def link_mode(system: str, arch: str, use: str | None = None) -> tuple[str | None, dict | None]:
    """The core of the match on `arch` and its preferred link mode (None: none)."""
    from lume_tool import catalog

    core = match_core(system, arch, use)
    cat = catalog.load()
    if INCLUDE_PAUSED:
        cat = unpaused(cat)
    modes = catalog.link_modes(cat, system, core) if core else []
    return core, overridden(modes[0] if modes else None)


def retroarch_overrides(pairs: list[str]) -> dict[str, str]:
    """`--retroarch KEY=VALUE` as a dict; a key of RetroArch's config only."""
    out = {}
    for pair in pairs:
        key, sep, value = pair.partition("=")
        if not sep or not re.fullmatch(r"[a-z0-9_]+", key.strip()):
            raise SystemExit(f"--retroarch {pair!r}: expected KEY=VALUE")
        out[key.strip()] = value.strip()
    return out


def mode_keys(system: str, arch: str, use: str | None = None) -> tuple[str, ...]:
    """EXTRA_KEYS and the RetroArch settings of the link mode of the match's core on `arch`
    (the input sync of the two-pad systems; none for the GBA's netpacket and the GB cable)."""
    from lume_tool import catalog

    _, mode = link_mode(system, arch, use)
    return EXTRA_KEYS + tuple(catalog.retroarch_lines(mode) if mode else ())


def by_core_options(mode: dict | None) -> bool:
    """The core links by its own options (the GB cable), not by RetroArch's netplay."""
    return mode is not None and mode["how"] == "core_options"


def match_port(mode: dict | None) -> int:
    """The TCP port of the match: RetroArch's netplay, or the port option of the core's cable."""
    if not by_core_options(mode):
        return PORT
    ports = {v for k, v in mode["core_options"]["center"].items() if k.endswith("_port")}
    if len(ports) != 1 or not next(iter(ports)).isdigit():
        raise SystemExit(f"link mode {mode['id']}: expected one port option, found {sorted(ports)}")
    return int(ports.pop())


def options_text(old: str, lines: list[str]) -> str:
    """A core options file with `lines` (key = "value") in place of the same keys of `old`."""
    keys = {line.split(" = ", 1)[0] for line in lines}
    kept = [line for line in old.splitlines() if line.split("=", 1)[0].strip() not in keys]
    return "\n".join(kept + lines) + "\n"


def extra_option_lines(pairs: list[str]) -> list[str]:
    """`--core-option KEY=VALUE` as lines of a core options file (key = "value"), the same on both
    consoles (an A/B of an option inside a match, as the N64's cpucore in lume-link 12.4)."""
    lines = []
    for pair in pairs:
        key, sep, value = pair.partition("=")
        if not sep or not key.strip():
            raise SystemExit(f"--core-option {pair!r}: expected KEY=VALUE")
        lines.append(f'{key.strip()} = "{value.strip()}"')
    return lines


def swap_core_cmds(default: str, use: str) -> list[str]:
    """Shell commands that put the console's `use` core, library and .info, over the `default`
    core's for this boot (bind mounts; `restore` takes them away)."""
    if use == default:
        return []
    return [f"mount --bind {CORES}/{use}_libretro.so {CORES}/{default}_libretro.so",
            f"[ ! -f {INFO}/{use}_libretro.info ] || [ ! -f {INFO}/{default}_libretro.info ] || "
            f"mount --bind {INFO}/{use}_libretro.info {INFO}/{default}_libretro.info"]


def trouble(lines: list[str]) -> list[str]:
    """The netplay log lines that tell a core without netplay or a match out of step."""
    # the state checks are judged by their size (state_verdict), not by the word
    return [s for s in lines if "Lume check: " not in s and re.search(
        r"desync|mismatch|does not support|unsupported|failed to init|falha em inicializar", s, re.I)]


def state_checks(lines: list[str]) -> tuple[int, int]:
    """The comparisons of the state in a member's netplay log: (the same, different). They are
    logged since the RetroArch patch 0029; before it a match out of step left no line at all."""
    found = [s for s in lines if "Lume check: same" in s or "Lume check: desync" in s]
    same = sum("same state" in s for s in found)
    return same, len(found) - same


# A core that does not store everything in its state (the sound's timing) differs in some bytes
# after a load, on one machine too, and the member starts from a loaded state: 12 to 332 bytes on
# the consoles, at most 0.1% of the state (2026-12-23). A game out of step is far over it.
STATE_TOLERANCE = 0.001


def state_verdict(lines: list[str]) -> tuple[bool, str]:
    """The match stayed in step, and why: the state was compared, and each time the centre's
    state came the member's own of that frame was the same but for a few bytes."""
    same, different = state_checks(lines)
    taken = [(int(m[1]), int(m[2])) for s in lines
             if (m := re.search(r"Lume check: state of frame \d+ taken, (\d+) of (\d+) bytes", s))]
    worst = max((n / size for n, size in taken if size), default=0.0)
    most = max((n for n, _ in taken), default=0)
    ok = same + different > 0 and (not different or bool(taken)) and worst <= STATE_TOLERANCE
    return ok, (f"{same} the same, {different} different; at most {most} bytes ({worst:.3%}) in "
                f"{len(taken)} states taken")


def match_kind(core: str | None, mode: dict | None) -> str:
    """How a match of this core links: `cable` (the core's own cable by its options: GB, GBC),
    `lockstep` (the core's input lockstep over the netpacket: N64) or `netplay` (RetroArch's)."""
    if by_core_options(mode):
        return "cable"
    return "lockstep" if by_lockstep(core) else "netplay"


def audio_short(text: str) -> int | None:
    m = re.search(r"audio_short=(\d+)", text)
    return int(m[1]) if m else None


_STATS = re.compile(r"Lume stats: (\d+) frames, (\d+) rollbacks replaying (\d+) frames in (\d+) ms, stalled (\d+) .*"
                    r"input latency (-?\d+), frame (\d+) us")
STATS_S = 5.0         # RetroArch patch 0028 writes one line in this time


@dataclass
class NetplayStats:
    """What the netplay of one console did, from its `Lume stats` lines: the game frames a second (the
    metrics also count a picture shown again), and in each second the rollbacks, the time of the
    frames run again and the frames stalled; the input latency in frames, the last one."""
    fps: float
    rollbacks: float
    replay_ms: float
    stalled: float
    latency: int


def netplay_stats(lines: list[str]) -> NetplayStats | None:
    """None: no line. The first one is left out when there are more: the match was starting in it."""
    rows = [tuple(int(x) for x in m.groups()) for m in map(_STATS.search, lines) if m]
    rows = rows[1:] or rows
    if not rows:
        return None
    each = [sum(r[i] for r in rows) / len(rows) / STATS_S for i in range(5)]
    return NetplayStats(each[0], each[1], each[3], each[4], rows[-1][5])


def full_waits(lines: list[str]) -> int:
    """The frames a console waited because it was as far ahead of the other as its states allow (`fast`)."""
    return sum(int(m[1]) for s in lines if (m := re.search(r"Lume stats: .*, fast (\d+)\)", s)))


def by_lockstep(core: str | None) -> bool:
    """The core is one with its own input lockstep over the netpacket (the N64's parallel_n64, the
    MSX's bluemsx):
    its session is judged by its `link:` log lines, not by RetroArch's netplay lines."""
    return core in LOCKSTEP_CORES


def lockstep_lines(lines: list[str]) -> list[str]:
    """The core's lockstep log lines (`[parallel-n64] link: ...`) of the frontend log."""
    return [s for s in lines if any(tag in s for tag in LOCKSTEP_TAGS)]


def lockstep_trouble(lines: list[str]) -> list[str]:
    """The lockstep log lines of a match that went wrong: a desync, a refused sync (another core
    version), a console that expects a desync (other core options), or a per-second line that
    counts desyncs. The per-second lines always say `N desyncs`, so the bare word is not the test."""
    out = []
    for s in lockstep_lines(lines):
        msg = s.split("] link: ", 1)[1]
        counted = re.search(r"(\d+) desyncs", msg)
        if (msg.startswith("desync") or "refused" in msg or "expect a desync" in msg
                or (counted and int(counted.group(1)) > 0)):
            out.append(s)
    return out


def lockstep_seconds(lines: list[str]) -> list[str]:
    """The per-second lines of the lockstep (`player 1: 60 frames, 0 shown twice, waited ...`)."""
    return [s for s in lockstep_lines(lines) if re.search(r"player \d+: \d+ frames, ", s)]


def netplay_args(center: bool, server: str, name: str) -> str:
    who = "--host" if center else f"--connect {server}"
    return f"{who} --port {PORT} --nick {name}"


def patched_script(text: str, args: str) -> str:
    """The frontend script with the arguments after every `--verbose` that starts RetroArch."""
    out, n = re.subn(r'--verbose "\$@"', lambda _: f'--verbose {args} "$@"', text)
    if n != 2:
        raise SystemExit(f"the frontend script changed: {n} places to add the arguments, expected 2")
    if "--host" in args:
        # lume-run names a file for the address (RetroArch patch 0030) and writes it when the game
        # is called to a match: nobody calls this one, so the host listens without it
        shebang, rest = out.split("\n", 1)
        out = f"{shebang}\nunset LUME_NETPLAY_BIND\n{rest}"
    return out


def open_script(console: str, system: str, pos: int, timeout: float = OPEN_TIMEOUT) -> str:
    """The `lume dev run` script that opens game `pos` of `system` from the launcher's home; the
    open step waits `timeout` s for lume-run's start line of that system."""
    return (f'description = "Open one game (by position)."\nconsoles = ["{console}"]\n\n'
            '[[step]]\nname = "home"\ntype = "home"\n\n[[step]]\nname = "open"\n'
            f'type = "open_game"\nsystem = "{system}"\nposition = {pos}\ntimeout = {timeout:g}\n')


def step_failure(output: str) -> str:
    """The failed step's line of a `lume dev run` output (`passo 2 open: FALHOU (...)`), else
    its last line; the runner prints no game name."""
    lines = [s.strip() for s in output.splitlines() if s.strip()]
    failed = [s for s in lines if "FALHOU" in s or s.startswith("error")]
    return (failed or lines or ["no output"])[-1]


def position(paths: list[str], text: str) -> int:
    """The 1-based place in the grid of the only game whose file name has `text`."""
    hits = [i for i, p in enumerate(paths, 1) if text.lower() in p.lower()]
    if len(hits) != 1:
        raise SystemExit(f"{len(hits)} games match the text given, expected 1")
    return hits[0]


def speed_row(header: str, row: str) -> tuple[float | None, float | None]:
    """`fps` and `fps_nominal` of one metrics row under its header (None: absent or not a number)."""
    values = dict(zip(header.split(","), row.split(",")))

    def num(key: str) -> float | None:
        try:
            return float(values.get(key) or "")
        except ValueError:
            return None
    return num("fps"), num("fps_nominal")


def mean_speed(samples: list[tuple[float | None, float | None]]) -> tuple[float | None, float | None]:
    """The mean fps of the samples that have one, and the last nominal fps seen."""
    fps = [f for f, _ in samples if f is not None]
    nominal = [n for _, n in samples if n]
    return (sum(fps) / len(fps) if fps else None), (nominal[-1] if nominal else None)


def match_speed(center: list[tuple[float | None, float | None]],
                member: list[tuple[float | None, float | None]]) -> tuple[float | None, float | None]:
    """The speed of the match: the lower of the two consoles' mean fps, and the nominal fps.

    The metrics' fps is RetroArch's video frame counter (patch 0004), which also counts the
    picture shown again while netplay waits for the other console (`video_driver_cached_frame`
    when the netplay pre-frame stalls); while netplay catches up (`catch_up`, the input
    non-blocking) those frames are not paced by the screen. So the console that waits reads
    above the game's speed (the member read 70 to 90 fps for 60 fps games on 2026-12-21),
    while the game frames of both advance together, within a few frames. The console that
    cannot keep up reads its real speed, the other one more: the lower figure is the match's.
    For the cores that link by themselves (GB cable, GBA netpacket, N64 lockstep) both must keep
    the speed anyway, so the lower one is the one to judge there too."""
    a, an = mean_speed(center)
    b, bn = mean_speed(member)
    fps = [f for f in (a, b) if f is not None]
    if len(fps) < 2:
        return None, an or bn
    return min(fps), an or bn


def reachable(nominal: float | None, consoles: tuple[str, ...] | list[str]) -> float | None:
    """The speed a match can reach: a panel within its PANEL_SKEW of the game paces
    it, so a 60.25 fps game runs at the 59.02 Hz of the R36S. The GA36 follows its panel only
    within 0.5%: RetroArch paces by the audio there, at the game's own speed."""
    if not nominal:
        return nominal
    known = [c.lower() for c in consoles if c.lower() in PANEL_HZ]
    return min([nominal, *(PANEL_HZ[c] for c in known if (1 - PANEL_SKEW[c]) * nominal <= PANEL_HZ[c])])


def repeats_counted(fps: float | None, nominal: float | None) -> bool:
    """A figure above the nominal speed: the frames RetroArch shows again were counted."""
    return fps is not None and bool(nominal) and fps > nominal * 1.02


def alone_ok(fps: float | None, nominal: float | None) -> bool:
    """A game alone after the cut runs at its speed, not unthrottled."""
    return fps is not None and bool(nominal) and fps <= nominal * ALONE_MAX


@dataclass(frozen=True)
class Sample:
    """One row of the metrics: the console's uptime, fps and nominal fps, and the frontend state."""
    uptime: float
    fps: float | None
    nominal: float | None
    frontend: str


def metrics_cmd() -> str:
    """Shell command: the console's uptime, the metrics header, and the last rows of both places
    the metrics are in (the card's file of the boot, the batch not yet on the card)."""
    return (f"cut -d. -f1 /proc/uptime ; head -n 1 {METRICS_RAM}/metrics.header 2>/dev/null ; "
            f"f=$(ls -t {METRICS_CARD}/boot-*.csv 2>/dev/null | head -n 1) ; "
            f"[ -z \"$f\" ] || tail -n 8 \"$f\" ; tail -n 8 {METRICS_RAM}/metrics.pending 2>/dev/null ; true")


def metric_samples(text: str) -> tuple[float | None, list[Sample]]:
    """The console's uptime and the samples of `metrics_cmd`'s output, oldest first. The header is
    the line that starts with `time,`; a row cut in the middle, a repeated row and a row from the
    future (the file of an older boot) are left out. logd moves the batch to the card in one
    step, so a row is in the card's file or in the batch, never in neither and never both."""
    lines = text.splitlines()
    try:
        now = float(lines[0])
    except (IndexError, ValueError):
        return None, []
    header = next((s for s in lines[1:] if s.startswith("time,")), None)
    if header is None:
        return now, []
    names, seen, out = header.split(","), set(), []
    for line in lines[1:]:
        cells = line.split(",")
        if line == header or len(cells) != len(names) or line in seen:
            continue
        seen.add(line)
        row = dict(zip(names, cells))
        try:
            up = float(row["uptime_s"])
        except (KeyError, ValueError):
            continue
        if up > now + 2:
            continue
        fps, nominal = speed_row(header, line)
        out.append(Sample(up, fps, nominal, row.get("frontend", "")))
    return now, sorted(out, key=lambda s: s.uptime)


def alone_sample(samples: list[Sample], after: float) -> tuple[float | None, float | None, str]:
    """The reading of a game alone: the newest sample with an fps among those at or after
    `after` (uptime), its nominal (the last one seen when the row has none), and, without one,
    why: no row yet, or rows without an fps (RetroArch not in the game state at that sample)."""
    late = [s for s in samples if s.uptime >= after]
    with_fps = [s for s in late if s.fps is not None]
    if with_fps:
        last = with_fps[-1]
        nominal = last.nominal or next((s.nominal for s in reversed(samples) if s.nominal), None)
        return last.fps, nominal, ""
    if not late:
        newest = f"the newest is at {samples[-1].uptime:.0f} s" if samples else "no row at all"
        return None, None, f"no metrics row at or after {after:.0f} s of uptime ({newest})"
    states = ", ".join(sorted({s.frontend or "?" for s in late}))
    return None, None, f"{len(late)} rows after the cut, none with an fps (frontend: {states})"


def power_line(on: bool) -> str:
    """The line lume-run sends the power service when a match begins or ends (lume_core::power)."""
    return "match on" if on else "match off"


def power_send_cmd(on: bool) -> str:
    """Shell command: the match line to the power FIFO without blocking, like `lume-power`'s own
    pw_send (opened read-write, so it never waits for a reader); exit 3 without the service.
    The FIFO of this build, or the one of an image from before lume-integration 3.2."""
    return (f"f={POWER_FIFO} ; [ -p $f ] || f={POWER_FIFO_OLD} ; [ -p $f ] || exit 3 ; "
            f"exec 4<>$f ; printf '{power_line(on)}\\n' >&4 ; exec 4>&-")


def performance_source(lines: list[str]) -> str | None:
    """The source of the performance mode of the last power profile event (`... (performance
    match on)`, `(performance game on)`, `(performance global off)`), None without one."""
    found = None
    for s in lines:
        m = re.search(r"\(performance ([^)]*)\)", s)
        if m and "profile:" in s:
            found = m.group(1)
    return found


def power_pid(state: str) -> str | None:
    """The `pid` line of the power state (the service's process; only in the contract's file)."""
    for s in state.splitlines():
        if s.startswith("pid ") and s[4:].strip().isdigit():
            return s[4:].strip()
    return None


def power_state_ok(state: str, alive: bool | None = None) -> tuple[bool, str]:
    """The service's own state says the performance mode of a match is in effect. The state is
    written before the profile event, at once, and is the first witness: `match on` in a game,
    with the profiles on and no manual mode (`pw_match` applies nothing in those cases).
    `alive` is whether the `pid` of the state is a living process (None: not asked). The state
    is the contract's file (`version 1`, `pid`) or the plain file of an image from before."""
    lines = state.splitlines()
    if not lines:
        return False, "no power state (no power service?)"
    if "version 1" not in lines and any(s.startswith("version ") for s in lines):
        return False, "power state of a version this test does not read"
    if alive is False:
        return False, "the power service of the state is not running (its pid is gone)"
    if "match on" not in lines:
        return False, "the power state has no `match on` (the service did not take it)"
    if "scenario game" not in lines:
        return False, "the power state is not in a game"
    if any(s.startswith("manual ") for s in lines):
        return False, "the power service is in a manual mode: a match changes nothing"
    off = [s for s in lines if s.startswith("enabled ") and s.split()[-1] == "0"]
    if off:
        return False, "the power profiles are off: a match changes nothing"
    return True, "power state: match on in a game"


def events_witness(events: list[str]) -> str:
    """The second witness, events.log: the last power profile event of the game. It reaches the
    card with the logs' flush, so having none yet is not a failure."""
    src = performance_source(events)
    if src is None:
        return "events.log: no profile event yet (it comes with the logs' flush)"
    if not src.endswith(" on"):
        return f"events.log: performance {src} (older than the match, or not flushed yet)"
    return f"events.log: performance {src}"


def match_power_ok(state: str, events: list[str], alive: bool | None = None) -> tuple[bool, str]:
    """The performance mode of a match is in effect, and the reason either way. The power state
    decides (`power_state_ok`); events.log, the last profile event of the game with the mode on
    (the match's, or the person's own `on` for the game, its system or all, which the match
    keeps), is only told next to it: it does not depend on the flush to the card."""
    ok, why = power_state_ok(state, alive)
    return ok, f"{why}; {events_witness(events)}" if ok else why


@dataclass
class Check:
    results: list[tuple[str, bool]] = field(default_factory=list)
    # the checks by kind (run, connect, data, desync, speed, match_on, cut, other): all passed
    kinds: dict[str, bool] = field(default_factory=dict)

    def __call__(self, what: str, ok: bool, detail: str = "", kind: str = "other") -> bool:
        self.results.append((what, ok))
        self.kinds[kind] = self.kinds.get(kind, True) and ok
        print(f"{'PASS' if ok else 'FAIL'} {what}{': ' + detail if detail else ''}", flush=True)
        return ok

    @property
    def failed(self) -> int:
        return sum(not ok for _, ok in self.results)


class Console:
    touch: Touch | None = None
    health: Health | None = None
    prepared = False
    not_ours = False

    def __init__(self, host: str, name: str, system: str, text: str, use_core: str | None = None):
        from lume_tool import bench_import

        self.host, self.name, self.system, self.use_core = host, name, system, use_core
        paths = bench_import.read_index(self.sh, system)
        self.pos = position(paths, text)
        self.path = paths[self.pos - 1]
        self.stem = self.path.rsplit("/", 1)[-1].rsplit(".", 1)[0]
        self.log_mark = 0
        self.events_mark = 0
        self.last_error = ""      # the failure of the last `lume dev run` (no game name in it)

    def sh(self, cmd: str) -> str:
        from lume_tool.dev import run_capture

        return run_capture(self.host, cmd)

    def send(self, data: bytes, path: str, mode: str = "644") -> None:
        q = shlex.quote(path)
        r = subprocess.run(self._ssh(f"cat > {q} && chmod {mode} {q}"), input=data, capture_output=True)
        if r.returncode:
            raise SystemExit(f"{self.name}: {r.stderr.decode().strip()}")

    def save_copy_cmd(self) -> str:
        """The files of the game in the saves of the card, whatever their kind, copied for the match."""
        folder = self.path.rsplit("/", 2)[-2] if "/" in self.path else self.system
        q, target = shlex.quote(self.stem), shlex.quote(f"{WORK}/saves/{folder}")
        return (f"mkdir -p {target} ; for d in /storage /storage2 ; do "
                f"for f in $d/saves/{shlex.quote(folder)}/{q}.* ; do [ ! -e \"$f\" ] || cp -rp \"$f\" {target}/ ; done ; "
                f"[ -z \"$(ls {target})\" ] || break ; done")

    def prepare(self, args: str) -> None:
        if self.in_game():
            raise SomebodyPlays(f"{self.name}: a game is open")
        image = self.sh(f"cat {SCRIPT}")
        script = in_ram(patched_script(image, args), WORK)
        self.prepared = True
        self.sh(f"mkdir -p {WORK} && rm -rf {WORK}/* && mkdir -p {WORK}/home {WORK}/saves {WORK}/states && "
                f"cp {RAM_CFG} {WORK}/home/retroarch.cfg && "
                f"{{ [ ! -d {OPTIONS} ] || cp -rL {OPTIONS} {WORK}/home/config ; }} && mkdir -p {OPTIONS_COPY} && "
                f"{{ [ ! -f {EXTRA} ] || cp {EXTRA} {WORK}/extra ; }} && "
                f"{{ [ ! -f {APPLIED} ] || cp {APPLIED} {WORK}/applied ; }}")
        self.sh(self.save_copy_cmd())
        arch = self.arch()
        lines = "\\n".join(mode_keys(self.system, arch, self.use_core))
        self.sh(f"printf '\\n{lines}\\n' >> {WORK}/extra")
        self.send(folder_keys(WORK).encode(), f"{WORK}/keys.cfg")
        self.sh(f"chown -R game:game {WORK} && chmod 777 {WORK}")
        if self.use_core:
            default = match_core(self.system, arch)
            if not self.sh(f"[ -f {CORES}/{self.use_core}_libretro.so ] && echo yes || true").strip():
                raise SystemExit(f"{self.name}: the console has no {self.use_core} core")
            for cmd in swap_core_cmds(default, self.use_core):
                self.sh(cmd)
        self.send(image.encode(), f"{WORK}/frontend-image", "755")
        self.send(script.encode(), f"{WORK}/frontend-match", "755")
        self.send(dispatcher(WORK).encode(), f"{WORK}/frontend", "755")
        self.sh(f"mount --bind {WORK}/frontend {SCRIPT}")

    def watch_buttons(self) -> None:
        """From here on a button that this program did not send stops the test (`alone`)."""
        from button_read import FIND

        event = self.sh(FIND).strip()
        if not re.fullmatch(r"event\d+", event):
            raise SystemExit(f"{self.name}: the gamepad of lume-input is not there")
        self.touch = Touch(self._ssh(touch_loop(event, WORK)), 32 if self.arch() == "armv7" else 64)
        self.touch.start()

    def watch_health(self, least: int) -> None:
        """From here on heat, a card error or less than `least` MB free ends the game of the match."""
        self.health = Health(self._ssh(health_loop(WORK, least)))
        self.health.start()

    @contextlib.contextmanager
    def sending(self):
        """The buttons of this time are of this program."""
        touch = self.touch
        if touch:
            touch.sending += 1
        try:
            yield
        finally:
            if touch:
                time.sleep(1)
                touch.sending -= 1

    def alone(self) -> None:
        """SomebodyPlays when the console is not only of this test any more."""
        if self.sh(f"[ -e {WORK}/wrong ] && echo yes || true").strip():
            raise WrongGame(f"{self.name}: the launcher chose another game than the one asked for: not started")
        if self.sh(f"[ -e {WORK}/user ] && echo yes || true").strip():
            raise SomebodyPlays(f"{self.name}: somebody opened a game")
        if self.touch and self.touch.pressed:
            raise SomebodyPlays(f"{self.name}: a button was pressed on the console")
        if self.touch and self.touch.ended:
            raise SomebodyPlays(f"{self.name}: the buttons cannot be watched any more")
        if self.health and (why := self.health.trouble()):
            raise Unwell(f"{self.name}: {why}")

    def ours(self) -> bool:
        """The game that is open was opened by this match."""
        return self.prepared and self.sh(f"[ -d {WORK} ] && [ ! -e {WORK}/user ] && [ ! -e {WORK}/mine ] && "
                                         "pidof retroarch > /dev/null && echo yes || true").strip() == "yes"

    def card_files(self) -> dict[str, str]:
        """Size and time of every save and state of the cards."""
        return card_files(self.sh(CARD_FILES))

    def set_core_options(self, folder: str, lines: list[str]) -> None:
        """The link options in the match's copy of the core's options file, and in the game's own
        file if it has one (that one wins in RetroArch)."""
        base = f"{OPTIONS_COPY}/{folder}"
        files = [f"{base}/{folder}.opt"]
        game = f"{base}/{self.stem}.opt"
        if self.sh(f"[ -f {shlex.quote(game)} ] && echo yes || true").strip():
            files.append(game)
        self.sh(f"mkdir -p {shlex.quote(base)}")
        for path in files:
            text = options_text(self.sh(f"cat {shlex.quote(path)} 2>/dev/null || true"), lines)
            self.send(text.encode(), path)
        self.sh(f"chown -R game:game {shlex.quote(base)}")

    def arch(self) -> str:
        return "armv7" if self.sh("uname -m").strip().startswith("armv7") else "aarch64"

    def mount_core(self, folder: Path) -> list[str]:
        """The cores of folder/<arch>/ in RAM over the console's; the paths covered."""
        arch = self.arch()
        covered = []
        for so in sorted((folder / arch).glob("*_libretro.so")):
            stem = so.name.removesuffix("_libretro.so")
            r = subprocess.run(self._ssh(f"cat > {WORK}/{so.name} && chmod 644 {WORK}/{so.name}"),
                               input=so.read_bytes(), capture_output=True)
            if r.returncode:
                raise SystemExit(f"{self.name}: {r.stderr.decode().strip()}")
            for target in (f"{CORES}/{stem}_libretro.so", f"{CORES}/{stem}_lume_libretro.so"):
                if self.sh(f"[ -f {target} ] && echo yes || true").strip():
                    self.sh(f"mount --bind {WORK}/{so.name} {target}")
                    covered.append(target)
        if not covered:
            raise SystemExit(f"{self.name}: no core of {folder / arch} is on the console")
        return covered

    def core_log(self) -> list[str]:
        """The last core `link:` lines of this match (not of a game before it)."""
        return self.log_since_mark("grep 'link:' | tail -n 8")

    def _ssh(self, cmd: str) -> list[str]:
        from lume_tool.dev import ssh_argv

        return ssh_argv(self.host, cmd)

    def open(self, timeout: float = OPEN_TIMEOUT) -> bool:
        """Open the game from the launcher (`lume dev run`, open_game): passes when lume-run tells
        the game of this system started within `timeout` s; `last_error` says why not."""
        toml = Path("cache/tmp") / f"link-open-{self.name.lower()}.toml"
        toml.write_text(open_script(self.name.lower(), self.system, self.pos, timeout))
        if self.prepared:     # the settings of the match are for this opening only
            self.send((self.path.rsplit("/", 1)[-1] + "\n").encode(), f"{WORK}/mine", "666")
        return self._run(toml)

    def close(self) -> bool:
        if self.not_ours:     # found open by go_home: the other link tests close what they find at their end
            return False
        toml = Path("cache/tmp") / f"link-close-{self.name.lower()}.toml"
        toml.write_text(f'description = "Close the game."\nconsoles = ["{self.name.lower()}"]\n\n'
                        '[[step]]\nname = "close"\ntype = "close_game"\n')
        return self._run(toml)

    def _run(self, toml: Path) -> bool:
        with self.sending():
            r = subprocess.run([*LUME, "dev", "--host", self.host, "run", "--console",
                                self.name.lower(), str(toml)], capture_output=True, text=True)
        self.last_error = "" if r.returncode == 0 else step_failure(r.stdout + r.stderr)
        return r.returncode == 0

    def running(self) -> bool:
        return bool(self.sh("pidof retroarch || true").strip())

    def linked(self, port: int = PORT) -> bool:
        return bool(self.sh(f"netstat -tn 2>/dev/null | grep ':{port} ' | grep ESTABLISHED || true").strip())

    def cable_log(self) -> list[str]:
        """The connection lines of the core's cable (`[Gambatte] link: connected ...`) of this
        match: the log keeps the lines of the games before it."""
        return self.log_since_mark("grep 'link: connected\\|link: disconnected' | tail -n 4")

    def mark_log(self) -> None:
        """Where the frontend log is now, so the lines of an older game are not read."""
        out = self.sh(f"wc -l < {FRONTEND_LOG} 2>/dev/null || true").strip()
        self.log_mark = int(out) if out.isdigit() else 0

    def log_since_mark(self, grep: str) -> list[str]:
        """The frontend log lines since mark_log that `grep` keeps (all of it when it turned over)."""
        out = self.sh(f"wc -l < {FRONTEND_LOG} 2>/dev/null || true").strip()
        start = self.log_mark + 1 if out.isdigit() and int(out) >= self.log_mark else 1
        return self.sh(f"tail -n +{start} {FRONTEND_LOG} | {grep} || true").splitlines()

    def lockstep_log(self) -> list[str]:
        """Every lockstep line of this match (`[parallel-n64] link: ...`)."""
        return self.log_since_mark("grep -F " + " ".join(f"-e '{tag.strip()}'" for tag in LOCKSTEP_TAGS))

    def netplay_log(self) -> list[str]:
        """Every netplay line of this match: a desync of the system before is not this one's."""
        return self.log_since_mark("grep '\\[Netplay\\]'")

    def uptime(self) -> float:
        """The console's uptime in seconds, the clock of the metrics' `uptime_s`."""
        return float(self.sh("cut -d. -f1 /proc/uptime").strip())

    def metrics(self) -> tuple[float | None, list[Sample]]:
        """The console's uptime and the newest metrics samples, from the card's file and from the
        batch in RAM: logd moves the batch to the card on a state change of the frontend, every
        60 s and at every sample while RetroArch does not answer, and the batch file is away
        then, so a reading of the batch alone finds nothing right after a move."""
        return metric_samples(self.sh(metrics_cmd()))

    def speed_values(self) -> tuple[float | None, float | None]:
        """The `fps` and `fps_nominal` of the newest metrics sample (None: no sample, or one
        without an fps: no game state at that sample, the first sample of a game)."""
        _, samples = self.metrics()
        return (samples[-1].fps, samples[-1].nominal) if samples else (None, None)

    def alone_speed(self, after: float, wait_for: float = ALONE_WAIT) -> tuple[float | None, float | None, str]:
        """The speed of the game alone: the newest sample with an fps whose window began at or
        after `after` (uptime), waited for up to `wait_for` s; the reason when there is none."""
        end = time.monotonic() + wait_for
        while True:
            _, samples = self.metrics()
            fps, nominal, why = alone_sample(samples, after)
            if fps is not None or time.monotonic() >= end:
                return fps, nominal, why
            time.sleep(SAMPLE_EVERY / 2)

    def speed(self) -> str:
        fps, nominal = self.speed_values()
        return f"{fps if fps is not None else '?'} of {nominal if nominal is not None else '?'} fps"

    def mark_events(self) -> None:
        """Where events.log is now, so only the events of this match are read."""
        out = self.sh(f"wc -l < {EVENTS} 2>/dev/null || true").strip()
        self.events_mark = int(out) if out.isdigit() else 0

    def events(self) -> list[str]:
        """The events.log lines since mark_events (all of it when the log turned over)."""
        out = self.sh(f"wc -l < {EVENTS} 2>/dev/null || true").strip()
        start = self.events_mark + 1 if out.isdigit() and int(out) >= self.events_mark else 1
        return self.sh(f"tail -n +{start} {EVENTS} 2>/dev/null || true").splitlines()

    def power_state(self) -> str:
        return self.sh(POWER_STATE_CAT)

    def power_match_on(self) -> bool:
        """The power service is in a match now (the `match on` line of power.state, task 5.7)."""
        return "match on" in self.power_state().splitlines()

    def match_power(self, on: bool) -> bool:
        """`match on|off` to the power service, as lume-run sends it for a match of the launcher
        (5.7); False when it could not be sent (no service)."""
        from lume_tool.dev import DevError

        try:
            self.sh(power_send_cmd(on))
            return True
        except DevError:
            return False

    def power_alive(self, state: str) -> bool | None:
        """Whether the `pid` of the power state is a living process (None: the state has none)."""
        pid = power_pid(state)
        if pid is None:
            return None
        return bool(self.sh(f"[ -d /proc/{pid} ] && echo yes || true").strip())

    def match_power_ok(self, grace: float = 0.0) -> tuple[bool, str]:
        """The performance mode of a match is in effect: the power state decides, at once; with
        `grace` seconds, events.log gets that long to show its profile event (not waited for
        when the state says no)."""
        state = self.power_state()
        alive = self.power_alive(state)
        events = self.events()
        ok, why = match_power_ok(state, events, alive)
        end = time.monotonic() + grace
        while ok and performance_source(events) is None and time.monotonic() < end:
            time.sleep(1)
            events = self.events()
            ok, why = match_power_ok(state, events, alive)
        return ok, why

    def link_lines(self) -> list[str]:
        """Every core `link:` line of the frontend log since mark_log (round trips, waits)."""
        return self.log_since_mark("grep 'link: '")

    def short_periods(self) -> int | None:
        """The sound periods RetroArch filled with silence since the game opened (patch 0017)."""
        return audio_short(self.sh("printf GET_STATUS | nc -u -w1 127.0.0.1 55355 2>/dev/null | "
                                   "sed -n 's/.*,\\(audio_short=[0-9]*\\).*/\\1/p' || true"))

    def in_game(self) -> bool:
        return self.running() or "scenario game" in self.sh(POWER_STATE_CAT)

    def go_home(self) -> str:
        """Go to the launcher's home; the reason it could not ("": done). An open game is of the
        user and stays open."""
        if self.sh(f"[ -d {WORK} ] && echo yes || true").strip():
            return f"{WORK} of an older match is still there: `link_suite.py clean` takes it away"
        if self.in_game():
            self.not_ours = True
            return "a game is open: it was left alone"
        toml = Path("cache/tmp") / f"link-home-{self.name.lower()}.toml"
        toml.parent.mkdir(parents=True, exist_ok=True)
        toml.write_text(f'description = "Go to the launcher home."\nconsoles = ["{self.name.lower()}"]\n\n'
                        '[[step]]\nname = "home"\ntype = "home"\n')
        if not self._run(toml):
            return "the launcher did not come to its home"
        return "" if not self.in_game() else "a game is still open"

    def play(self, file: Path) -> bool:
        """Play a recording of this console's buttons (`lume dev play`)."""
        with self.sending():
            return subprocess.run([*LUME, "dev", "--host", self.host, "play", "--console",
                                   self.name.lower(), str(file)], capture_output=True).returncode == 0

    def press(self, sequence: str) -> bool:
        """Press a key sequence on this console (`lume dev keys`)."""
        with self.sending():
            return subprocess.run([*LUME, "dev", "--host", self.host, "keys", sequence],
                                  capture_output=True).returncode == 0

    def record(self) -> bool:
        return subprocess.run([*LUME, "dev", "--host", self.host, "record"],
                              capture_output=True).returncode == 0

    def keep(self, folder: Path) -> None:
        """The recording and the saves as the match left them, on the PC."""
        from kept_saves import fetch_ram

        r = subprocess.run([*LUME, "dev", "--host", self.host, "record", "--stop"],
                           capture_output=True, text=True)
        print(f"  {self.name}: {(r.stdout + r.stderr).strip().splitlines()[-1:]}")
        fetch_ram(self._ssh, WORK, self.name.lower(), folder)

    def restore(self) -> None:
        """The console as it was. The card has nothing to put back; a game of the user goes on
        (-l: what it holds open stays until it ends)."""
        if self.touch:
            self.touch.stop()
            self.touch = None
        if self.health:
            self.health.stop()
            self.health = None
        self.sh(f"for m in $(grep -o ' {CORES}/[^ ]*_libretro.so ' /proc/mounts) ; do umount -l $m ; done ; "
                f"for m in $(grep -o ' {INFO}/[^ ]*_libretro.info ' /proc/mounts) ; do umount -l $m ; done ; "
                f"while grep -q ' {SCRIPT} ' /proc/mounts ; do umount -l {SCRIPT} || break ; done ; rm -rf {WORK}")
        self.prepared = False


def wait(what, seconds: float) -> bool:
    end = time.monotonic() + seconds
    while time.monotonic() < end:
        if what():
            return True
        time.sleep(1)
    return what()


@dataclass
class Outcome:
    """What one match left: the checks, and per console (by name) its role, its speed samples
    during the hold, whether the performance mode of a match was seen, and the core's `link:`
    lines of the match; the proxy's traffic per connection (bytes to the centre, back)."""
    check: Check
    roles: dict[str, str] = field(default_factory=dict)
    speeds: dict[str, list[tuple[float | None, float | None]]] = field(default_factory=dict)
    match_on: dict[str, bool] = field(default_factory=dict)
    link_lines: dict[str, list[str]] = field(default_factory=dict)
    netplay_lines: dict[str, list[str]] = field(default_factory=dict)
    # RetroArch's count of periods played with silence at the start and at the end of the hold
    shorts: dict[str, tuple[int | None, int | None]] = field(default_factory=dict)
    traffic: list[tuple[int, int]] = field(default_factory=list)
    # the lower of both consoles' mean fps during the hold, and the nominal fps (match_speed)
    speed: tuple[float | None, float | None] = (None, None)


def proxy_argv(center: str, port: int) -> list[str]:
    """The PC proxy of the match, run by this Python (not under `uv run`), so the SIGUSR1 that
    cuts the match at the end of the hold goes to the proxy itself."""
    return [sys.executable, "-m", "lume_link_proxy.cli", "--center", center, "--port", str(port)]


def cut_now(proxy: subprocess.Popen) -> None:
    """The proxy cuts every connection of the match now (a reset, the bytes of each told)."""
    proxy.send_signal(signal.SIGUSR1)


def run_match(args: argparse.Namespace) -> Outcome:
    """One match with the options of `main`; the suite (link_suite.py) adds, all optional:
    `home` (go to the launcher home first; an open game is of the user and stops the match), `replay` (console name in lower
    case -> .evrec played `replay_delay` s after its game opens, to reach the link menu),
    `keys` (the same, console name -> a key sequence of `lume dev keys`),
    `min_speed` (share of the nominal fps the match keeps during the hold: `match_speed`),
    `match_on` (`match on` sent to the power service of both once both games run, `match off`
    at the end whatever happens, and the mode seen in effect), `open_timeout` (seconds the open
    step waits for the game, default the dev tool's 60) and `cut_by_proxy` (the proxy cuts the
    connections when the hold ends, so their traffic is known, and each game alone must keep its
    speed) and `min_free` (the match ends when a console has less free memory than this, in MB)."""
    import threading

    from lume_tool.dev import cmd_shot
    from lume_link_proxy import lume, make_plan

    if args.use_core:
        match_core(args.system, "armv7", args.use_core)  # a core of the system, before any console
    replay: dict[str, Path] = getattr(args, "replay", None) or {}
    keys: dict[str, str] = getattr(args, "keys", None) or {}
    replay_delay = float(getattr(args, "replay_delay", 3))
    min_speed = getattr(args, "min_speed", None)
    want_match_on = bool(getattr(args, "match_on", False))
    by_proxy = bool(args.cut and getattr(args, "cut_by_proxy", False))
    open_timeout = float(getattr(args, "open_timeout", None) or OPEN_TIMEOUT)
    min_free = getattr(args, "min_free", None)
    global INCLUDE_PAUSED, RETROARCH_OVERRIDES
    INCLUDE_PAUSED = bool(getattr(args, "include_paused", False))
    RETROARCH_OVERRIDES = retroarch_overrides(getattr(args, "retroarch", None) or [])

    plan = make_plan(args.center, lume.consoles(), [PORT])
    if len(plan.members) != 1:
        raise SystemExit("this test takes two consoles")
    center = Console(plan.centre.address, plan.centre.model.upper(), args.system, args.game,
                     args.use_core)
    member = Console(plan.members[0].address, plan.members[0].model.upper(), args.system,
                     args.member_game or args.game, args.use_core)
    check, both = Check(), (center, member)
    result = Outcome(check, roles={center.name: "center", member.name: "member"},
                     speeds={c.name: [] for c in both}, match_on={c.name: False for c in both})
    for c in both:
        nobody_watches(c.name, c.sh)
    if getattr(args, "home", False):
        for c in both:
            if c.in_game():
                raise SomebodyPlays(f"{c.name}: a game is open")
        for c in both:
            reason = c.go_home()
            if not check(f"{c.name}: on the launcher home", not reason, reason, kind="run"):
                return result
    core, mode = link_mode(args.system, center.arch(), args.use_core)
    kind = match_kind(core, mode)
    cable, lockstep = kind == "cable", kind == "lockstep"
    port = match_port(mode)
    proxy = subprocess.Popen(proxy_argv(center.host, port), stdout=subprocess.PIPE,
                             stderr=subprocess.STDOUT, text=True)
    prepared = []
    players: list[threading.Thread] = []
    played: dict[str, bool] = {}
    powered: list[Console] = []       # the consoles told `match on`: `match off` at the end

    def start_replay(c: Console) -> None:
        file, sequence = replay.get(c.name.lower()), keys.get(c.name.lower())
        if file is None and sequence is None:
            return

        def go() -> None:
            time.sleep(replay_delay)
            played[c.name] = c.play(file) if file is not None else c.press(sequence)
        t = threading.Thread(target=go, daemon=True)
        t.start()
        players.append(t)

    def sample() -> None:
        for c in both:
            result.speeds[c.name].append(c.speed_values())

    def opened(c: Console, what: str) -> None:
        ok = c.open(open_timeout)
        check(what, ok, c.last_error, kind="run")
        c.alone()
        if not ok and c.in_game():
            # the step failed, the game opened anyway: which one is the step's message
            print(f"  {c.name}: a game is open although the open step failed", flush=True)
    try:
        from lume_tool import catalog

        for c, role, server in ((center, "center", center.host),
                                (member, "member", plan.members[0].pc_address)):
            prepared.append(c)
            # the core's cable needs no netplay: the frontend script stays as it is
            c.prepare("" if cable else netplay_args(role == "center", server, c.name))
            c.mark_log()
            c.mark_events()
            # one write of the options file (the cable's and --core-option's), so restore() puts
            # back the file as it was
            lines = (catalog.core_option_lines(mode, role, server) if cable else []) \
                + extra_option_lines(getattr(args, "core_option", []))
            if lines:
                if core not in OPTIONS_FOLDER:
                    raise SystemExit(f"the options folder of {core} is not known (OPTIONS_FOLDER)")
                c.set_core_options(OPTIONS_FOLDER[core], lines)
            if args.core:
                print(f"  {c.name}: core under test over {', '.join(c.mount_core(args.core))}")
            if not args.keep_open:
                c.watch_buttons()
            c.watch_health(min_free or 0)
        opened(center, "the centre opens the game")
        start_replay(center)
        check("the centre listens", wait(lambda: f":{port} " in center.sh(f"netstat -tln | grep ':{port} ' || true"), 20),
              kind="connect")
        opened(member, "the member opens the game")
        start_replay(member)
        for t in players:
            t.join()
        for c in both:
            if c.name.lower() in replay or c.name.lower() in keys:
                check(f"{c.name}: the buttons to the link menu played", played.get(c.name, False), kind="run")
        check("connected on both", wait(lambda: all(c.linked(port) for c in both), 20), kind="connect")
        if want_match_on:
            # both games run: the performance mode of a match, as lume-run sends it (5.7), before
            # the hold, so the speed is measured under it
            for c in both:
                if c.match_power(True):
                    powered.append(c)
            for c in both:
                # the service switches at once and writes its state before the profile event; the
                # event reaches the card's events.log later (on the R36S over 5 s after the state
                # already had `match on`, 2026-12-21): the state decides, the log is the second
                # witness and gets a short time only
                end = time.monotonic() + 20
                ok, why = c.match_power_ok()
                while not ok and c in powered and time.monotonic() < end:
                    time.sleep(1)
                    ok, why = c.match_power_ok()
                if ok:
                    ok, why = c.match_power_ok(EVENTS_GRACE)
                result.match_on[c.name] = ok
                check(f"{c.name}: the performance mode of a match (match on)", ok,
                      why if c in powered else "the power service took no message", kind="match_on")
        began = time.monotonic()
        short = {c.name: c.short_periods() for c in both}
        while time.monotonic() - began < args.hold:
            time.sleep(min(SAMPLE_EVERY, args.hold))
            for c in both:
                c.alone()
            sample()
            if not all(c.linked(port) and c.running() for c in both):
                break
        held = time.monotonic() - began
        result.shorts = {c.name: (short[c.name], c.short_periods()) for c in both}
        check(f"still connected after {held:.0f} s", all(c.linked(port) and c.running() for c in both),
              kind="connect")
        for c in both:
            low = c.health.lowest
            print(f"  {c.name}: at most {c.health.hottest} C, at least {low} MB of free memory", flush=True)
            if not min_free:
                continue
            check(f"{c.name}: at least {min_free} MB of free memory", low is not None and low >= min_free,
                  f"the least was {low} MB", kind="run")
        result.speed = match_speed(result.speeds[center.name], result.speeds[member.name])
        for c in both:
            fps, nominal = mean_speed(result.speeds[c.name])
            note = " (counts the frames netplay shows again)" if repeats_counted(fps, nominal) else ""
            print(f"  {c.name}: mean {fps if fps is not None else '?'} of "
                  f"{nominal if nominal is not None else '?'} fps{note}", flush=True)
        if min_speed is not None:
            fps, nominal = result.speed
            target = reachable(nominal, [c.name for c in both])
            ok = fps is not None and bool(target) and fps >= min_speed * target
            detail = (f"{fps:.1f} of {nominal:.2f} fps ({target:.2f} on these panels), the lower of both consoles"
                      if fps is not None and nominal else "no metrics")
            check(f"the match keeps at least {min_speed:.0%} of the nominal speed", ok, detail, kind="speed")
        for c in both:
            if cable:
                log = c.cable_log()
                print("\n".join("    " + s for s in log))
                check(f"{c.name}: the core's cable is connected", any("link: connected" in s for s in log),
                      kind="connect")
            else:
                log = c.netplay_log()
                print("\n".join("    " + s for s in log if "Lume check: same" not in s))
                print(f"  {c.name}: waited {full_waits(log)} frames with its states full", flush=True)
                check(f"{c.name}: netplay reports no unsupported core and no desync", not trouble(log),
                      kind="desync")
                if c is member and (mode or {}).get("how") == "input":
                    # silence proves nothing: the member must have compared the state and said so
                    ok, detail = state_verdict(log)
                    check(f"{c.name}: the state was compared and stayed in step", ok, detail, kind="desync")
            if lockstep:
                lock = c.lockstep_log()
                print("\n".join("    " + s for s in lockstep_seconds(lock)[-6:]))
                check(f"{c.name}: the core's lockstep runs", bool(lockstep_seconds(lock)), kind="connect")
                bad = lockstep_trouble(lock)
                print("\n".join("    " + s for s in bad[-6:]))
                check(f"{c.name}: the lockstep reports no desync and no refused sync", not bad, kind="desync")
            result.link_lines[c.name] = c.link_lines()
            result.netplay_lines[c.name] = [] if cable else log
            if args.core and not lockstep:
                print("\n".join("    " + s for s in c.core_log()))
            if args.shots:
                cmd_shot(c.host, args.shots / f"{c.name.lower()}.png")
        if args.keep_open:
            if args.record:
                for c in both:
                    check(f"{c.name}: recording the buttons", c.record())
            print("the match is open: play; closing the game on one console ends the test", flush=True)
            while all(c.running() for c in both):
                time.sleep(5)
                if not all(c.linked(port) for c in both):
                    print("  the link went away", flush=True)
                    break
            print("\n".join(f"    {c.name} {s}" for c in both
                            for s in (c.core_log() if cable else c.netplay_log())[-4:]))
            if lockstep:
                for c in both:
                    lock = c.lockstep_log()
                    print("\n".join(f"    {c.name} {s}" for s in lockstep_seconds(lock)[-4:]))
                    check(f"{c.name}: the lockstep reported no desync and no refused sync until the end",
                          not lockstep_trouble(lock))
            elif args.core:
                print("\n".join(f"    {c.name} {s}" for c in both for s in c.core_log()))
        if args.cut:
            if by_proxy:  # the proxy cuts each connection now and tells its traffic
                cut_now(proxy)
                # the console's clock at the cut, to read only the samples after it
                cut_at = {c.name: c.uptime() for c in both}
            else:
                proxy.terminate()
            check("both see the cut", wait(lambda: not any(c.linked(port) for c in both), CUT_SEEN),
                  kind="cut")
            time.sleep(5)
            for c in both:
                c.alone()
            check("each game goes on alone", all(c.running() for c in both), kind="cut")
            if by_proxy:
                # each game alone at its own speed, not unthrottled (RetroArch's netplay catch-up
                # left on, 2026-12-21): the first metrics sample whose window began after the
                # cut. It is waited for, and read from the card's file as well as the batch in
                # RAM: the centre's reading came out empty on 2026-12-21, with the batch gone
                # to the card at the moment of the read
                for c in both:
                    fps, nominal, why = c.alone_speed(cut_at[c.name] + ALONE_AFTER)
                    check(f"{c.name}: alone at its speed (at most {ALONE_MAX:.0%} of the nominal)",
                          alone_ok(fps, nominal), f"{fps} of {nominal} fps" + (f" ({why})" if why else ""),
                          kind="cut")
            for c in both:
                c.alone()
    except KeyboardInterrupt:
        print()
    finally:
        for c in powered:     # the match is over: as lume-run does when it ends (5.7)
            if not c.match_power(False):
                print(f"  {c.name}: match off not sent (no power service)", flush=True)
        for c in prepared:
            try:      # a console that does not answer keeps nothing of the other
                if c.ours():
                    check(f"{c.name}: the game closes", c.close())
                    wait(lambda c=c: not c.running(), 10)
                elif c.running():
                    print(f"  {c.name}: the open game is not of this test: left alone", flush=True)
                if args.record:
                    c.keep(args.record)
                c.restore()
                print(f"  {c.name}: the settings of the match are gone")
            except (Exception, SystemExit) as e:
                check(f"{c.name}: cleaned", False, f"{e}: `link_suite.py clean` when it answers")
        proxy.terminate()
        out = proxy.communicate(timeout=10)[0]
        print("\n".join("  proxy: " + s for s in out.splitlines()))
    result.traffic = [(int(a), int(b)) for a, b in re.findall(r"(\d+) bytes to the centre, (\d+) back", out)]
    # the core's cable carries data only in the game's link room, where a person takes it, or
    # the recorded buttons do; a cut by SIGTERM leaves no traffic line, one by the proxy does
    if (not args.cut or by_proxy) and (not cable or args.keep_open or replay or keys):
        check("data went both ways", any(a > 0 and b > 0 for a, b in result.traffic), str(result.traffic),
              kind="data")
    return result


def main(argv: list[str] | None = None) -> int:
    ap = argparse.ArgumentParser(description=__doc__.splitlines()[0])
    ap.add_argument("--game", required=True, help="text in the file name of the centre's game")
    ap.add_argument("--member-game", help="the same for the member (default: --game)")
    ap.add_argument("--center", default="r36s")
    ap.add_argument("--system", default="gba")
    ap.add_argument("--hold", type=float, default=60)
    ap.add_argument("--cut", action="store_true", help="end the proxy and see each game go on")
    ap.add_argument("--keep-open", action="store_true", help="leave the match to a person: Ctrl+C ends it")
    ap.add_argument("--shots", type=Path)
    ap.add_argument("--record", type=Path, metavar="DIR",
                    help="with --keep-open: the buttons of both consoles, for `lume dev play`, and "
                         "each save as the match left it, before the old one comes back")
    ap.add_argument("--core", type=Path, metavar="DIR",
                    help="a core under test: DIR/<arch>/<name>_libretro.so in RAM over the console's")
    ap.add_argument("--use-core", metavar="ID",
                    help="play on this core of the system (in RAM over the default core)")
    ap.add_argument("--core-option", action="append", default=[], metavar="KEY=VALUE",
                    help="a core option on both consoles for this match only (repeatable)")
    ap.add_argument("--include-paused", action="store_true",
                    help="play a system whose match the catalog pauses (a measurement only)")
    ap.add_argument("--min-free", type=int, metavar="MB",
                    help="end the match when a console has less free memory than this")
    ap.add_argument("--retroarch", action="append", default=[], metavar="KEY=VALUE",
                    help="a RetroArch setting of the link mode replaced for this match (repeatable)")
    try:
        check = run_match(ap.parse_args(argv)).check
    except SomebodyPlays as e:
        print(f"{e}: stopped")
        return 1
    print(f"{len(check.results) - check.failed} passed, {check.failed} failed")
    return 1 if check.failed else 0


if __name__ == "__main__":
    sys.exit(main())
