#!/usr/bin/env python3
"""The Saturn proofs on the console over the cable (saturn-emulator tasks 1.3 and 2.2). The pure
part (plan, commands, reading, report) is lume_tool.saturn_bench.

    .venv/bin/python tests/device/saturn_ab.py PLAN --dry-run
    .venv/bin/python tests/device/saturn_ab.py PLAN --setup       then restart the console
    .venv/bin/python tests/device/saturn_ab.py PLAN [--games 1,2] [--only NAME]
    .venv/bin/python tests/device/saturn_ab.py PLAN --cleanup

PLAN is saturn-r36s or saturn-ga36 (tests/device/tuning/). --setup writes the card's experiment
files that offer the system `saturn` to the launcher; the emulator itself comes from the build.
Per game: A1 (the base condition), one B per variant, A2. Each run sets the condition, opens the
game through the launcher by its position, waits the warm-up, measures, closes, puts everything
back. Which position is which game is in a private map out of git (--map, default
var/roms_test/saturn.toml):

    [chd]
    1 = 3          # game #1 is the 3rd of the saturn grid
    [cue]
    1 = 4
    [args]
    1 = "..."      # extra arguments of the standalone program for that game

Results: out/tuning/saturn-<console>.jsonl and .md (private, out of git; no names in either).
The table of the .md is what goes into docs/tuning/<console>.md.
"""
from __future__ import annotations

import argparse
import dataclasses
import datetime
import sys
import time
from pathlib import Path

import tuning_ab

from lume_tool import dev, dev_run, push, saturn_bench as sb, tuning
from lume_tool.paths import _main_repo_root

REPO = Path(__file__).resolve().parents[2]
MAIN = _main_repo_root(REPO)
PLANS = REPO / "tests" / "device" / "tuning"
MAP = MAIN / "var" / "roms_test" / "saturn.toml"
RESULTS = MAIN / "out" / "tuning"


def resolve_plan(ref: str) -> Path:
    if "/" not in ref and not ref.endswith(".toml"):
        return PLANS / f"{ref}.toml"
    return Path(ref)


def one_run(ctx, plan: sb.Plan, games: sb.Games, game: int, label: str, cond: sb.Condition,
            args, session: str, build: str) -> sb.Record:
    print(f"  {label} {cond.name}: {sb.describe(cond)}", flush=True)
    record = sb.Record(session, build, plan.console, plan.core, game, label, cond)
    position = games.position(cond.disc, game)
    if position is None:
        record.status = "not-open"
        print(f"     no {cond.disc} position of game #{game} in the map", flush=True)
        return record
    core = tuning.CorePlan(plan.core, sb.SYSTEM, position, plan.process)
    ctx.run(tuning.restore_command(keep=True) + "true")
    if plan.process == "retroarch":
        ctx.run(tuning.apply_command(plan.core, sb.core_variant(plan, cond)))
    tuning.expect_applied(ctx.run(sb.apply_command(plan, cond, games.args.get(game, ""))),
                          "the condition of the run")
    try:
        tuning_ab.open_game(ctx, core)
    except tuning.TuningError as e:
        record.status = "not-open"
        print(f"     does not open: {e}", flush=True)
        return record
    try:
        for _ in range(int(args.press_for // args.press_every) if args.press else 0):
            dev.cmd_keys(ctx.host, args.press, dev.HOLD_MS, dev.GAP_MS)
            ctx.sleep(args.press_every)
        ctx.sleep(plan.warmup)
        text = ctx.run(sb.sampler_command(plan.process, plan.measure))
        window = tuning.parse_window(text)
        metrics = ctx.run(tuning.metrics_command(window.t0, window.t1))
        record.sample = sb.read_run(plan, cond, text, metrics,
                                    tuning.console_refresh(plan.console))
    except (tuning.TuningError, dev.DevError) as e:
        record.status = "ended-early"
        print(f"     not measured: {e}", flush=True)
    finally:
        try:
            tuning_ab.close_game(ctx)
        except tuning.TuningError as e:
            print(f"     {e}", flush=True)
    if record.sample:
        s = record.sample
        print(f"     speed {tuning._pct(s.speed)}, shown {tuning._f(s.shown_fps)} fps, sound "
              f"failures {'-' if s.sound_failures is None else s.sound_failures}"
              f"{'; ' + ', '.join(s.notes) if s.notes else ''}", flush=True)
    return record


def run(ctx, plan: sb.Plan, games: sb.Games, numbers: list[int], args, results: Path) -> None:
    manual = ctx.run(tuning.power_check_command()).strip()
    if manual:
        raise tuning.TuningError(f"lume-power is in manual mode ({manual}); run "
                                 "`lume-power auto` on the console first")
    build = ctx.run(tuning.build_id_command()).strip() or "-"
    variants = [v for v in sb.selected(plan, args.threads_switch)
                if not args.only or v.name == args.only]
    if args.only and not variants:
        raise tuning.TuningError(f"no variant {args.only} to run")
    ctx.run(tuning.save_command(plan.core))
    try:
        for game in numbers:
            session = datetime.datetime.now().strftime("%Y-%m-%dT%H%M%S")
            print(f"game #{game}", flush=True)
            order = [("A1", plan.base)] + [("B", v) for v in variants] + [("A2", plan.base)]
            for label, cond in order:
                sb.save_record(results, one_run(ctx, plan, games, game, label, cond, args,
                                                session, build))
                results.with_suffix(".md").write_text(sb.report(sb.load_records(results)),
                                                      encoding="utf-8")
    finally:
        ctx.run(tuning.restore_command(keep=False) + "true")
        ctx.run(sb.RESTORE_COMMAND)


def main(argv: list[str] | None = None) -> int:
    ap = argparse.ArgumentParser(description=__doc__.split("\n\n")[0])
    ap.add_argument("plan")
    ap.add_argument("--dry-run", action="store_true", help="print the runs, touch nothing")
    ap.add_argument("--setup", action="store_true", help="write the experiment files of the card")
    ap.add_argument("--cleanup", action="store_true", help="remove them")
    ap.add_argument("--games", help="game numbers (default: every one of the map)")
    ap.add_argument("--only", help="run only this variant (with A1 and A2)")
    ap.add_argument("--threads-switch", action="store_true",
                    help="the program of the build obeys SATURN_THREADS=0")
    ap.add_argument("--press", default="", help="a `lume dev keys` press after the start")
    ap.add_argument("--press-for", type=float, default=0, help="seconds of presses")
    ap.add_argument("--press-every", type=float, default=5, help="seconds between presses")
    ap.add_argument("--map", type=Path, default=MAP, help="private game number -> position")
    ap.add_argument("--results", type=Path, help="default out/tuning/saturn-<console>.jsonl")
    ap.add_argument("--warmup", type=int)
    ap.add_argument("--measure", type=int)
    ap.add_argument("--host")
    args = ap.parse_args(argv)
    try:
        plan = sb.load_plan(resolve_plan(args.plan))
        overrides = {k: v for k, v in (("warmup", args.warmup), ("measure", args.measure)) if v}
        plan = dataclasses.replace(plan, **overrides)
        games = sb.load_games(args.map)
        numbers = ([int(g) for g in args.games.split(",")] if args.games
                   else games.numbers())
        if args.dry_run:
            print(sb.format_dry_run(plan, numbers or [1], args.threads_switch))
            if not games.numbers():
                print("(no private map: game #1 only as an example)")
            return 0
        host = args.host or push.cable_host(plan.console)
        console = dev.which_console(host, plan.console)
        ctx = dev_run.Context(host, console=console)
        if args.setup:
            tuning.expect_applied(ctx.run(sb.setup_command(plan)), "setup")
            print("card files written; restart the console so the launcher reads them")
            return 0
        if args.cleanup:
            ctx.run(sb.RESTORE_COMMAND)
            tuning.expect_applied(ctx.run(sb.CLEANUP_COMMAND), "cleanup")
            print("card files removed")
            return 0
        if not numbers:
            raise tuning.TuningError(f"no game: write the private map ({args.map.name})")
        results = args.results or RESULTS / f"saturn-{plan.console}.jsonl"
        started = time.monotonic()
        run(ctx, plan, games, numbers, args, results)
        print(f"done in {(time.monotonic() - started) / 60:.0f} min; table: "
              f"{results.with_suffix('.md')}")
        return 0
    except (tuning.TuningError, dev.DevError, push.PushError, ValueError) as e:
        print(f"error: {e}", file=sys.stderr)
        return 1
    except KeyboardInterrupt:
        print("interrupted (the saved files were put back)", file=sys.stderr)
        return 130


if __name__ == "__main__":
    sys.exit(main())
