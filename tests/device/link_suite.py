"""Device suite: one link match per system with a link mode, nobody at the consoles (lume-link 9.7).

Both consoles stay on the PC's cables. For every system whose core has a link mode in the catalog
(`link` in systems.json), one match of `link_match.run_match` from a suite config: both consoles
go to the launcher home first, each opens its game, plays the recorded
buttons that reach the game's link menu (when the config gives them), and the match holds for the
time of the system. Checks: both games run, connected on both, data both ways through the proxy,
no desync or refused sync in the netplay or core link logs of this match, the performance mode
of a match (the suite sends `match on` to both power services once both games run, as lume-run
does for a match of the launcher, task 5.7, and `match off` at the end) seen in effect on both,
a match speed of at least `min_speed` of the nominal fps during the hold under it (the lower of
both consoles' figures: link_match.match_speed says why), and with `cut` the proxy cuts the
connections when the hold ends, both games go on alone, at their own speed. Every match plays on
copies in RAM of the settings and saves (link_match). A game open on a console, one that somebody
opens or a button pressed ends the whole suite, and that game is left alone. The last lines tell
whether any save or state of the cards changed meanwhile.

    uv run python tests/device/link_suite.py run --config <suite.toml> [--only gba] [--only n64]
        [--report FILE] [--retroarch-bin DIR [--retroarch-on ga36]] [--include-paused] [--min-free MB]
        [--hold S] [--core DIR]
    uv run python tests/device/link_suite.py record --config <suite.toml> --system gba --console r36s
    uv run python tests/device/link_suite.py list --config <suite.toml>
    uv run python tests/device/link_suite.py clean      # what a run cut off in the middle left in RAM

The config names games, so it lives on the PC outside git (cache/ or var/), never in the
repository; the recordings go next to it. Its format:

    center = "r36s"          # the console that hosts (default r36s)
    hold = 60                # seconds of the match, after the recorded buttons
    min_speed = 0.98         # share of the nominal fps both consoles keep
    cut = true               # the proxy cuts the match at the end; both games go on alone
    replay_delay = 3         # seconds between the game opening and its recorded buttons
    open_timeout = 60        # seconds the launcher gets to start each game (slow boards, CDs)
    skip = []                # check kinds not counted: run connect data desync speed match_on cut

    [systems.gba]            # any of the keys above, for this system only; and use_core
    [systems.gba.r36s]
    game = "<text in the file name>"
    replay = "gba-r36s.evrec"   # optional, relative to the config's folder
    keys = "start,wait:2000,a"  # optional, instead of replay: a sequence of `lume dev keys`
    [systems.gba.ga36]
    game = "<text in the file name>"

`record` opens the system's game on one console with nobody else in the match, waits
`replay_delay` s like a match does, records the buttons a person presses at the console up to the
game's link menu (`lume dev record`), and stores them as <system>-<console>.evrec next to the
config. The summary table (no game names) goes to the terminal and to --report (default
cache/tmp/link-suite/report-<time>.txt, out of git); the exit code is 1 on any failure.
"""
from __future__ import annotations

import argparse
import re
import subprocess
import sys
import time
import tomllib
from dataclasses import dataclass, field
from pathlib import Path

import kept_saves
import link_guard

CONSOLES = ("r36s", "ga36")
ARCHES = ("armv7", "aarch64")
KINDS = ("run", "connect", "data", "desync", "speed", "match_on", "cut")
TOP_KEYS = {"center", "hold", "min_speed", "cut", "replay_delay", "open_timeout", "skip", "systems"}
SYSTEM_KEYS = (TOP_KEYS - {"center", "systems"}) | {"use_core"} | set(CONSOLES)
CONSOLE_KEYS = {"game", "replay", "keys"}
DEFAULTS = {"hold": 60.0, "min_speed": 0.98, "cut": True, "replay_delay": 3.0, "open_timeout": 60.0,
            "skip": []}
REPORT_DIR = Path("cache/tmp/link-suite")


class ConfigError(ValueError):
    pass


@dataclass
class SystemPlan:
    system: str
    games: dict[str, str]                 # console -> text in the game's file name
    replay: dict[str, Path] = field(default_factory=dict)  # console -> .evrec
    hold: float = 60.0
    min_speed: float = 0.98
    cut: bool = True
    replay_delay: float = 3.0
    skip: tuple[str, ...] = ()
    use_core: str | None = None
    open_timeout: float = 60.0
    keys: dict[str, str] = field(default_factory=dict)  # console -> key sequence


@dataclass
class Suite:
    center: str
    plans: dict[str, SystemPlan]
    base: Path


def _number(where: str, key: str, value, low: float, high: float | None = None) -> float:
    if isinstance(value, bool) or not isinstance(value, (int, float)):
        raise ConfigError(f"{where}: {key} must be a number")
    if value < low or (high is not None and value > high):
        raise ConfigError(f"{where}: {key} must be between {low} and {high}" if high is not None
                          else f"{where}: {key} must be at least {low}")
    return float(value)


def _settings(where: str, table: dict, base: dict) -> dict:
    """The defaults of `base` with the keys of `table` checked and put over them."""
    out = dict(base)
    if "hold" in table:
        out["hold"] = _number(where, "hold", table["hold"], 1)
    if "min_speed" in table:
        out["min_speed"] = _number(where, "min_speed", table["min_speed"], 0, 1)
    if "replay_delay" in table:
        out["replay_delay"] = _number(where, "replay_delay", table["replay_delay"], 0)
    if "open_timeout" in table:
        out["open_timeout"] = _number(where, "open_timeout", table["open_timeout"], 1)
    if "cut" in table:
        if not isinstance(table["cut"], bool):
            raise ConfigError(f"{where}: cut must be true or false")
        out["cut"] = table["cut"]
    if "skip" in table:
        skip = table["skip"]
        if not isinstance(skip, list) or any(k not in KINDS for k in skip):
            raise ConfigError(f"{where}: skip takes a list of {', '.join(KINDS)}")
        out["skip"] = list(skip)
    return out


def parse_config(text: str, base: Path) -> Suite:
    """The suite of a config's text; `base` is the config's folder (recordings are relative to it)."""
    try:
        data = tomllib.loads(text)
    except tomllib.TOMLDecodeError as e:
        raise ConfigError(f"the config is not valid TOML: {e}") from None
    if unknown := set(data) - TOP_KEYS:
        raise ConfigError(f"unknown keys: {', '.join(sorted(unknown))}")
    center = data.get("center", "r36s")
    if center not in CONSOLES:
        raise ConfigError(f"center must be one of {', '.join(CONSOLES)}")
    top = _settings("config", data, DEFAULTS)
    systems = data.get("systems", {})
    if not isinstance(systems, dict) or not systems:
        raise ConfigError("the config has no [systems.<id>] table")
    plans = {}
    for sid, table in systems.items():
        where = f"systems.{sid}"
        if not isinstance(table, dict):
            raise ConfigError(f"{where} must be a table")
        if unknown := set(table) - SYSTEM_KEYS:
            raise ConfigError(f"{where}: unknown keys: {', '.join(sorted(unknown))}")
        s = _settings(where, table, top)
        games, replay, keys = {}, {}, {}
        for console in CONSOLES:
            ct = table.get(console)
            if not isinstance(ct, dict):
                raise ConfigError(f"{where}.{console}: missing (game = \"<text>\" for each console)")
            if unknown := set(ct) - CONSOLE_KEYS:
                raise ConfigError(f"{where}.{console}: unknown keys: {', '.join(sorted(unknown))}")
            game = ct.get("game")
            if not isinstance(game, str) or not game.strip():
                raise ConfigError(f"{where}.{console}: game must be a text of the file name")
            games[console] = game
            if "replay" in ct:
                if not isinstance(ct["replay"], str) or not ct["replay"]:
                    raise ConfigError(f"{where}.{console}: replay must be a file name")
                path = Path(ct["replay"])
                replay[console] = path if path.is_absolute() else base / path
            if "keys" in ct:
                if "replay" in ct:
                    raise ConfigError(f"{where}.{console}: replay or keys, not both")
                if not isinstance(ct["keys"], str) or not ct["keys"].strip():
                    raise ConfigError(f"{where}.{console}: keys must be a key sequence")
                keys[console] = ct["keys"]
        use_core = table.get("use_core")
        if use_core is not None and not isinstance(use_core, str):
            raise ConfigError(f"{where}: use_core must be a core id")
        plans[sid] = SystemPlan(sid, games, replay, s["hold"], s["min_speed"], s["cut"],
                                s["replay_delay"], tuple(s["skip"]), use_core, s["open_timeout"], keys)
    return Suite(center, plans, base)


def load_config(path: Path) -> Suite:
    return parse_config(path.read_text(), path.resolve().parent)


def link_catalog(args) -> dict:
    """The catalog; with --include-paused, as if no system were paused (a measurement only)."""
    import link_match
    from lume_tool import catalog

    cat = catalog.load()
    return link_match.unpaused(cat) if args.include_paused else cat


def link_core(cat: dict, system: dict) -> tuple[bool, str | None]:
    """Whether a system links, and the core a match needs over the default one (None: the
    default links on every arch). The arcade boards link on FinalBurn Neo, not on their default."""
    from lume_tool import catalog

    if system.get("core") is None:
        return False, None
    if all((c := catalog.default_core(system, a)) and catalog.link_modes(cat, system["id"], c)
           for a in ARCHES):
        return True, None
    for core in [system["core"], *system["core_by_arch"].values(), *system["alt_cores"]]:
        if catalog.link_modes(cat, system["id"], core):
            return True, core
    return False, None


def link_systems(cat: dict) -> dict[str, str | None]:
    """Every system with a link mode in the catalog -> the core to use (None: the default)."""
    out = {}
    for s in cat["systems"]:
        links, core = link_core(cat, s)
        if links:
            out[s["id"]] = core
    return out


def select(systems: list[str], only: list[str] | None) -> list[str]:
    """The systems to run: all of them, or the ones --only names (in the catalog's order)."""
    if not only:
        return list(systems)
    if unknown := [s for s in only if s not in systems]:
        raise ConfigError(f"no link mode in the catalog for: {', '.join(unknown)}")
    return [s for s in systems if s in only]


_GPSP = re.compile(r"round trip avg (\d+) us max (\d+) us")
_GAMBATTE = re.compile(r"answer avg ([\d.]+) ms, max ([\d.]+) ms")


def round_trip(lines: list[str]) -> str:
    """The round trip of the core's link lines (gpsp `round trip avg N us max M us`, gambatte
    `answer avg X ms, max Y ms`): the mean of the averages and the largest maximum, in ms."""
    pairs = []
    for s in lines:
        if m := _GPSP.search(s):
            pairs.append((int(m[1]) / 1000, int(m[2]) / 1000))
        elif m := _GAMBATTE.search(s):
            pairs.append((float(m[1]), float(m[2])))
    pairs = [(a, b) for a, b in pairs if a > 0]
    if not pairs:
        return "-"
    return f"{sum(a for a, _ in pairs) / len(pairs):.1f} ms (max {max(b for _, b in pairs):.1f})"


@dataclass
class Row:
    system: str
    kinds: dict[str, str]          # kind -> pass, FAIL, skip or -
    fps: dict[str, str]            # role (center, member) -> "59.7/59.73"
    rtt: dict[str, str]            # role -> round trip
    ok: bool
    note: str = ""
    speed: str = "-"               # the match: the lower of both ("59.1/59.73"), judged by `speed`
    netplay: dict[str, str] = field(default_factory=dict)    # role -> game frames, rollbacks, stalls
    sound: dict[str, str] = field(default_factory=dict)      # role -> periods without sound in the hold


def _speed(fps: float | None, nominal: float | None) -> str:
    if fps is None:
        return "-"
    return f"{fps:.1f}/{nominal:.2f}" if nominal else f"{fps:.1f}/?"


def _fps(samples) -> str:
    """One console's mean fps; `+` when above the nominal (the frames netplay shows again)."""
    import link_match

    fps, nominal = link_match.mean_speed(samples)
    return _speed(fps, nominal) + ("+" if link_match.repeats_counted(fps, nominal) else "")


def _netplay(lines: list[str]) -> str:
    """`59.9 fps, 12 ms/s again, 0.4 stalled/s, lat 1`: the game frames, not the pictures shown."""
    import link_match

    n = link_match.netplay_stats(lines)
    return "-" if n is None else (f"{n.fps:.1f} fps, {n.replay_ms:.0f} ms/s again, {n.stalled:.1f} stalled/s, "
                                  f"lat {n.latency}")


def _sound(counts: tuple[int | None, int | None]) -> str:
    first, last = counts
    return "-" if first is None or last is None or last < first else str(last - first)


def row_of(system: str, outcome, skip: tuple[str, ...]) -> Row:
    """The table row of one match: each check kind passed, failed, skipped or not checked."""
    kinds = {}
    for k in KINDS:
        if k not in outcome.check.kinds:
            kinds[k] = "-"
        elif k in skip:
            kinds[k] = "skip"
        else:
            kinds[k] = "pass" if outcome.check.kinds[k] else "FAIL"
    other = outcome.check.kinds.get("other", True)
    ok = other and all(v != "FAIL" for v in kinds.values()) and bool(outcome.check.results)
    by_role = {role: name for name, role in outcome.roles.items()}
    fps = {r: _fps(outcome.speeds.get(by_role.get(r, ""), [])) for r in ("center", "member")}
    rtt = {r: round_trip(outcome.link_lines.get(by_role.get(r, ""), [])) for r in ("center", "member")}
    return Row(system, kinds, fps, rtt, ok, "" if other else "a game did not close",
               _speed(*outcome.speed),
               {r: _netplay(outcome.netplay_lines.get(by_role.get(r, ""), [])) for r in ("center", "member")},
               {r: _sound(outcome.shorts.get(by_role.get(r, ""), (None, None))) for r in ("center", "member")})


def failed_row(system: str, why: str) -> Row:
    return Row(system, {k: "-" for k in KINDS}, {"center": "-", "member": "-"},
               {"center": "-", "member": "-"}, False, why)


def missing_row(system: str) -> Row:
    return Row(system, {k: "-" for k in KINDS}, {"center": "-", "member": "-"},
               {"center": "-", "member": "-"}, True, "not in the config: not run")


def render(rows: list[Row], center: str) -> str:
    """The summary table (no game names)."""
    member = next(c for c in CONSOLES if c != center)
    head = (["system", *KINDS, "result", "fps match", f"fps {center}", f"fps {member}",
             f"rtt {center}", f"rtt {member}", f"netplay {center}", f"netplay {member}",
             f"no sound {center}", f"no sound {member}", "note"])
    body = [[r.system, *(r.kinds[k] for k in KINDS),
             ("pass" if r.ok else "FAIL") if not r.note.startswith("not in") else "not run",
             r.speed, r.fps["center"], r.fps["member"], r.rtt["center"], r.rtt["member"],
             *(d.get(role, "-") for d in (r.netplay, r.sound) for role in ("center", "member")), r.note]
            for r in rows]
    widths = [max(len(str(x)) for x in col) for col in zip(head, *body)]
    lines = ["  ".join(str(x).ljust(w) for x, w in zip(line, widths)).rstrip() for line in [head, *body]]
    lines.insert(1, "  ".join("-" * w for w in widths))
    ran = [r for r in rows if not r.note.startswith("not in")]
    lines.append(f"{sum(r.ok for r in ran)} of {len(ran)} systems passed"
                 + (f", {len(rows) - len(ran)} not in the config" if len(rows) > len(ran) else ""))
    lines.append("fps match: the lower of both consoles, the one judged; + a console's figure above "
                 "the nominal (it counts the frames netplay shows again)")
    lines.append("netplay: the game frames, the time of frames run again and the stalled frames in a "
                 "second; no sound: periods filled with silence in the hold")
    return "\n".join(lines) + "\n"


def exit_code(rows: list[Row]) -> int:
    return 0 if all(r.ok for r in rows) else 1


def match_args(suite: Suite, plan: SystemPlan, use_core: str | None, include_paused: bool = False,
               min_free: int | None = None, hold: float | None = None,
               core: Path | None = None) -> argparse.Namespace:
    """The options of link_match.run_match for one system of the suite."""
    member = next(c for c in CONSOLES if c != suite.center)
    return argparse.Namespace(
        game=plan.games[suite.center], member_game=plan.games[member], center=suite.center,
        system=plan.system, hold=hold or plan.hold, cut=plan.cut, keep_open=False, shots=None,
        record=None, core=core, use_core=plan.use_core or use_core, home=True,
        replay=dict(plan.replay), keys=dict(plan.keys), replay_delay=plan.replay_delay, min_speed=plan.min_speed,
        match_on=True, cut_by_proxy=True, open_timeout=plan.open_timeout,
        include_paused=include_paused, min_free=min_free)


PROGRAM = "/usr/bin/retroarch"
PROGRAM_RAM = "/run/lume-test-retroarch"


def mount_program(host: str, folder: Path) -> None:
    """The RetroArch of folder/<arch>/ in RAM over the console's, for the whole suite."""
    from lume_tool.dev import run_capture, ssh_argv

    arch = run_capture(host, "uname -m").strip()
    program = folder / ("aarch64" if arch == "aarch64" else "armv7") / "retroarch"
    r = subprocess.run(ssh_argv(host, f"cat > {PROGRAM_RAM} && chmod 755 {PROGRAM_RAM} && "
                                      f"mount --bind {PROGRAM_RAM} {PROGRAM}"),
                       input=program.read_bytes(), capture_output=True)
    if r.returncode:
        raise SystemExit(f"{host}: {r.stderr.decode().strip()}")


# RetroArch finds its own folder by its program: taken away while it runs, it wrote wrong paths in the user's
# configuration (seen on the R36S, 2027-01-01). So the program ends first, or the mount stays.
UNMOUNT = (f"n=0 ; while pidof retroarch > /dev/null && [ $n -lt 30 ] ; do sleep 1 ; n=$((n + 1)) ; done ; "
           f"if pidof retroarch > /dev/null ; then echo runs ; else "
           f"! grep -q ' {PROGRAM} ' /proc/mounts || umount {PROGRAM} ; rm -f {PROGRAM_RAM} ; fi")


def unmount_program(host: str) -> None:
    from lume_tool.dev import run_capture

    if "runs" in run_capture(host, UNMOUNT).split():
        print(f"{host}: a RetroArch is open: the one under test stays over {PROGRAM} until a reboot", flush=True)


def config_watches() -> list:
    """The RetroArch configuration of the user on every console on a cable, kept on the PC (config_watch.py)."""
    from config_watch import ConfigWatch
    from lume_link_proxy import lume
    from lume_tool.dev import ssh_argv

    return [ConfigWatch(lambda cmd, host=e.address: ssh_argv(host, cmd), e.model) for e in lume.consoles()]


def cmd_run(args) -> int:
    """The suite, with the RetroArch under test in RAM when there is one."""
    nobody_watches()
    if args.core and not args.only:
        raise SystemExit("--core needs --only: it is mounted over the core of every match")
    watches = config_watches()
    try:
        return run_with_program(args)
    finally:
        for w in watches:
            w.end()


def run_with_program(args) -> int:
    if not args.retroarch_bin:
        return run_suite(args)
    from lume_link_proxy import lume

    hosts = [e.address for e in lume.consoles() if not args.retroarch_on or e.model == args.retroarch_on]
    if not hosts:
        raise SystemExit("no console on a cable takes the RetroArch under test")
    try:
        for host in hosts:
            mount_program(host, args.retroarch_bin)
        return run_suite(args)
    finally:
        for host in hosts:
            unmount_program(host)


def card_state(host: str) -> dict[str, str]:
    from lume_tool.dev import run_capture

    return link_guard.card_files(run_capture(host, link_guard.CARD_FILES))


def nobody_watches() -> None:
    """No console on a cable has the watcher of another test."""
    from lume_link_proxy import lume
    from lume_tool.dev import run_capture

    for e in lume.consoles():
        try:
            link_guard.nobody_watches(e.model.upper(), lambda cmd, host=e.address: run_capture(host, cmd))
        except link_guard.Watched as w:
            raise SystemExit(f"{w}: not started")


def suite_cards() -> dict[str, dict[str, str]]:
    """The saves and states of the cards of every console on a cable, by address."""
    from lume_link_proxy import lume

    return {e.address: card_state(e.address) for e in lume.consoles()}


def cmd_clean(args) -> int:
    """Take away what a run that was cut off left; a game that is open stays."""
    import link_match
    from lume_link_proxy import lume

    for e in lume.consoles():
        c = object.__new__(link_match.Console)
        c.host, c.name = e.address, e.model.upper()
        c.restore()
        print(f"{c.name}: clean")
    return 0


def run_suite(args) -> int:
    import link_match

    suite = load_config(args.config)
    linking = link_systems(link_catalog(args))
    names = select(list(linking), args.only)
    for plan in suite.plans.values():
        if plan.system not in linking:
            print(f"warning: {plan.system} of the config has no link mode in the catalog", flush=True)
        for f in plan.replay.values():
            if not f.is_file():
                raise ConfigError(f"systems.{plan.system}: the recording {f.name} is not there")
    rows, cards = [], suite_cards()
    for sid in names:
        plan = suite.plans.get(sid)
        if plan is None:
            print(f"\n== {sid}: not in the config, not run", flush=True)
            rows.append(missing_row(sid))
            continue
        print(f"\n== {sid}", flush=True)
        try:
            outcome = link_match.run_match(match_args(suite, plan, linking[sid], args.include_paused,
                                                      args.min_free, args.hold, args.core))
            rows.append(row_of(sid, outcome, plan.skip))
        except SystemExit as e:  # link_match stops a match with a reason; the suite goes on
            print(f"FAIL {sid}: {e}", flush=True)
            rows.append(failed_row(sid, str(e)))
        except KeyboardInterrupt:
            rows.append(failed_row(sid, "stopped by Ctrl+C"))
            break
        except link_match.SomebodyPlays as e:  # the console is of who plays: nothing more is opened
            print(f"{e}: the suite stops", flush=True)
            rows.append(failed_row(sid, str(e)))
            break
    table = render(rows, suite.center)
    print("\n" + table, end="")
    report = args.report or REPORT_DIR / f"report-{time.strftime('%Y%m%d-%H%M%S')}.txt"
    report.parent.mkdir(parents=True, exist_ok=True)
    report.write_text(table)
    print(f"report: {report}")
    for host, before in cards.items():
        n = kept_saves.changes(before, card_state(host))
        print(f"{host}: saves and states of the cards: "
              + ("all as they were" if not any(n.values()) else
                 f"{n['changed']} changed, {n['new']} new, {n['gone']} gone: not by a match, look who did it"))
    return exit_code(rows)


def recording_name(system: str, console: str) -> str:
    return f"{system}-{console}.evrec"


def cmd_record(args) -> int:
    import link_match
    from lume_link_proxy import lume
    from lume_tool import catalog
    from lume_tool.dev import cmd_record as dev_record

    suite = load_config(args.config)
    plan = suite.plans.get(args.system)
    if plan is None:
        raise ConfigError(f"{args.system} is not in the config")
    found = [c for c in lume.consoles() if c.model == args.console]
    if not found:
        raise SystemExit(f"the {args.console.upper()} is not on a cable")
    use_core = plan.use_core or link_systems(catalog.load()).get(args.system)
    c = link_match.Console(found[0].address, args.console.upper(), args.system,
                           plan.games[args.console], use_core)
    if reason := c.go_home():
        raise SystemExit(f"{c.name}: {reason}")
    target = suite.base / recording_name(args.system, args.console)
    scratch = REPORT_DIR / "recordings"
    try:
        c.prepare("")
        if not c.open(plan.open_timeout):
            raise SystemExit(f"{c.name}: the game did not open ({c.last_error})")
        time.sleep(plan.replay_delay)
        if not c.record():
            raise SystemExit(f"{c.name}: the recorder did not start")
        input(f"recording on the {c.name}: go to the game's link menu, then press Enter here ")
        before = set(scratch.glob("*.evrec")) if scratch.is_dir() else set()
        dev_record(c.host, args.console, True, recordings_dir=scratch)
        new = sorted(set(scratch.glob("*.evrec")) - before)
        if not new:
            raise SystemExit("no recording came back")
        new[-1].replace(target)
        print(f"saved {target}")
        print(f'in the config: [systems.{args.system}.{args.console}] replay = "{target.name}"')
    finally:
        if c.ours():
            c.close()
            link_match.wait(lambda: not c.running(), 10)
        if c.prepared:
            c.restore()
    return 0


def cmd_list(args) -> int:
    from lume_tool import catalog

    suite = load_config(args.config) if args.config else None
    for sid, core in link_systems(catalog.load()).items():
        where = "" if suite is None else ("in the config" if sid in suite.plans else "not in the config")
        print(f"{sid:14} {('core ' + core) if core else 'default core':24} {where}".rstrip())
    return 0


def main(argv: list[str] | None = None) -> int:
    ap = argparse.ArgumentParser(description=__doc__.splitlines()[0])
    sub = ap.add_subparsers(dest="command", required=True)
    r = sub.add_parser("run", help="one match per system with a link mode")
    r.add_argument("--config", type=Path, required=True)
    r.add_argument("--only", action="append", metavar="SYSTEM", help="only this system (repeatable)")
    r.add_argument("--retroarch-bin", type=Path, metavar="DIR",
                   help="test DIR/<arch>/retroarch (armv7, aarch64) from RAM instead of the installed one")
    r.add_argument("--retroarch-on", choices=CONSOLES,
                   help="with --retroarch-bin: only on this console, the other keeps the installed one")
    r.add_argument("--core", type=Path, metavar="DIR",
                   help="test DIR/<arch>/<core>_libretro.so (armv7, aarch64) from RAM; name one system with --only")
    r.add_argument("--include-paused", action="store_true",
                   help="also the systems whose match the catalog pauses (a measurement only: name them with --only)")
    r.add_argument("--hold", type=float, metavar="S", help="seconds of each match, instead of the config's")
    r.add_argument("--min-free", type=int, metavar="MB",
                   help="end a match when a console has less free memory than this")
    r.add_argument("--report", type=Path, help="the summary table (default under cache/tmp/link-suite)")
    rec = sub.add_parser("record", help="record the buttons to a game's link menu, a person at the console")
    rec.add_argument("--config", type=Path, required=True)
    rec.add_argument("--system", required=True)
    rec.add_argument("--console", choices=CONSOLES, required=True)
    ls = sub.add_parser("list", help="the systems with a link mode, and whether the config has them")
    ls.add_argument("--config", type=Path)
    sub.add_parser("clean", help="take away what a run cut off in the middle left on the consoles")
    args = ap.parse_args(argv)
    if args.command == "run" and args.retroarch_on and not args.retroarch_bin:
        ap.error("--retroarch-on goes with --retroarch-bin")
    try:
        if args.command == "run":
            load_config(args.config)      # a wrong one is told before a console is asked anything
        return {"run": cmd_run, "clean": cmd_clean, "record": cmd_record, "list": cmd_list}[args.command](args)
    except ConfigError as e:
        print(f"link-suite: {e}", file=sys.stderr)
        return 2


if __name__ == "__main__":
    sys.exit(main())
