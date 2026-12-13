#!/usr/bin/env python3
"""CPU cost per frame of the video path of a game, on the console over the cable (lume-gpu
4.14). The pure part is lume_tool.video_cost.

    .venv/bin/python tests/device/video_cost.py --console ga36 gba:1 snes:1 md:1 psx:1

For each SYSTEM:POSITION, RUNS times: open game N of the system through the launcher (the
`lume dev run` engine: buttons and the game event, no game name crosses the cable), wait the
warm-up, measure the window (the GL thread's CPU per fragment job), close the game. Prints
one line per run and the median per game; nothing is written to the repository.
"""
from __future__ import annotations

import argparse
import importlib.util
import statistics
import sys
from pathlib import Path
from types import SimpleNamespace

from lume_tool import dev, dev_run, video_cost as vc

HERE = Path(__file__).resolve().parent


def _tuning_ab():
    spec = importlib.util.spec_from_file_location("tuning_ab", HERE / "tuning_ab.py")
    mod = importlib.util.module_from_spec(spec)
    spec.loader.exec_module(mod)
    return mod


def one_run(ab, ctx, system: str, position: int, warmup: float, window: float,
            board: str = "ga36") -> vc.Cost:
    ab.open_game(ctx, SimpleNamespace(system=system, position=position, process="any",
                                      core=None))
    try:
        ctx.sleep(warmup)
        text = ctx.run(vc.measure_command(window, board))
    finally:
        ab.close_game(ctx)
    return vc.parse(text, window, board)


def main(argv: list[str] | None = None) -> int:
    ap = argparse.ArgumentParser(description=__doc__.split("\n\n")[0])
    ap.add_argument("games", nargs="+", help="SYSTEM:POSITION, e.g. gba:1")
    ap.add_argument("--console", choices=("ga36", "r36s"))
    ap.add_argument("--host", default=None)
    ap.add_argument("--runs", type=int, default=2)
    ap.add_argument("--warmup", type=float, default=15.0)
    ap.add_argument("--window", type=float, default=vc.WINDOW_S)
    args = ap.parse_args(argv)
    games = []
    for g in args.games:
        system, _, pos = g.partition(":")
        if not system or not pos.isdigit():
            ap.error(f"bad game {g!r}: SYSTEM:POSITION")
        games.append((system, int(pos)))
    host = args.host or dev.CONSOLE_ADDR
    console = dev.which_console(host, args.console)
    ab = _tuning_ab()
    ctx = dev_run.Context(host, console=console)
    print(f"console {console}: {len(games)} game(s), {args.runs} run(s), warm-up "
          f"{args.warmup:g} s, window {args.window:g} s", flush=True)
    rows = []
    for system, pos in games:
        costs = []
        for i in range(args.runs):
            try:
                c = one_run(ab, ctx, system, pos, args.warmup, args.window, console)
            except Exception as e:  # one failed run does not stop the rest
                print(f"  {system} #{pos} run {i + 1}: error: {e}", flush=True)
                continue
            costs.append(c)
            print(f"  {system} #{pos} run {i + 1}: {vc.format_row(system, pos, c)}", flush=True)
        if costs:
            med = vc.Cost(frames=int(statistics.median(c.frames for c in costs)),
                          fps=statistics.median(c.fps for c in costs),
                          video_ms=statistics.median(c.video_ms for c in costs),
                          rest_ms=statistics.median(c.rest_ms for c in costs),
                          video_share=statistics.median(c.video_share for c in costs))
            rows.append(vc.format_row(system, pos, med) + f" (median of {len(costs)})")
    print("\n".join(rows))
    return 0


if __name__ == "__main__":
    sys.exit(main())
