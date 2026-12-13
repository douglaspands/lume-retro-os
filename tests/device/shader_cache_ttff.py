#!/usr/bin/env python3
"""Time to the first frame with a cold and a warm Mesa shader cache, on the console over the
cable (lume-gpu 4.12). The pure part is lume_tool.shader_ttff.

    .venv/bin/python tests/device/shader_cache_ttff.py --console ga36 n64:1 psx:1 [--runs 3]

For each SYSTEM:POSITION, RUNS pairs of (cold, warm) in turn: cold empties the cache folder
(/storage/.cache/mesa) first, both drop the page cache; then arm the trace, open game N of the
system through the launcher (the `lume dev run` engine: buttons and the game event, no game
name crosses the cable), wait --hold seconds, read the trace, close the game. Prints one
aggregated line per system and kind; nothing is written to the repository.
"""
from __future__ import annotations

import argparse
import importlib.util
import sys
from pathlib import Path
from types import SimpleNamespace

from lume_tool import dev, dev_run, shader_ttff as st

HERE = Path(__file__).resolve().parent


def _tuning_ab():
    spec = importlib.util.spec_from_file_location("tuning_ab", HERE / "tuning_ab.py")
    mod = importlib.util.module_from_spec(spec)
    spec.loader.exec_module(mod)
    return mod


def one_run(ab, ctx, system: str, position: int, cold: bool, hold: float,
            board: str = "ga36") -> st.Run:
    ctx.run(st.cold_command() if cold else st.warm_command())
    ctx.run(st.arm_command(board))
    # process "any": the card's own core for the game, whichever it is
    ab.open_game(ctx, SimpleNamespace(system=system, position=position, process="any",
                                      core=None))
    try:
        ctx.sleep(hold)
    finally:
        text = ctx.run(st.read_command(board))
        ab.close_game(ctx)
    return st.parse_trace(text, board)


def main(argv: list[str] | None = None) -> int:
    ap = argparse.ArgumentParser(description=__doc__.split("\n\n")[0])
    ap.add_argument("games", nargs="+", help="SYSTEM:POSITION, e.g. n64:1")
    ap.add_argument("--console", choices=("ga36", "r36s"))
    ap.add_argument("--host", default=None)
    ap.add_argument("--runs", type=int, default=3, help="cold/warm pairs per game")
    ap.add_argument("--hold", type=float, default=25.0, help="seconds the game stays open")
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
    print(f"console {console}: {len(games)} game(s), {args.runs} cold/warm pair(s), "
          f"{args.hold:g} s each", flush=True)
    rows = []
    for system, pos in games:
        res = {"cold": [], "warm": []}
        for i in range(args.runs):
            for kind in ("cold", "warm"):
                try:
                    r = one_run(ab, ctx, system, pos, kind == "cold", args.hold, console)
                except (st.TtffError, Exception) as e:  # one failed run does not stop the rest
                    print(f"  {system} #{pos} {kind} {i + 1}: error: {e}", flush=True)
                    continue
                res[kind].append(r)
                print(f"  {system} #{pos} {kind} {i + 1}: ttff {r.ttff_ms:.0f} ms, "
                      f"frames {r.frames}, max gap {r.max_gap_ms:.0f} ms, stalls {r.stalls}",
                      flush=True)
        for kind in ("cold", "warm"):
            if res[kind]:
                rows.append(st.format_row(system, pos, kind, st.summarize(res[kind])))
    print("\n".join(rows))
    return 0


if __name__ == "__main__":
    sys.exit(main())
