#!/usr/bin/env python3
"""Time to the first frame with a cold and a warm Mesa shader cache, on the console over the
cable (lume-gpu 4.12). The pure part is lume_tool.shader_ttff.

    .venv/bin/python tests/device/shader_cache_ttff.py --console ga36 n64:1 psx:1 [--runs 3]
    .venv/bin/python tests/device/shader_cache_ttff.py --console r36s psp:1 --precompile \
        --precompile-class psp --window 60 --hold 75          # lume-gpu 4.13

For each SYSTEM:POSITION, RUNS pairs of (cold, warm) in turn: cold empties the cache folder
(/storage/.cache/mesa) first, both drop the page cache; then arm the trace, open game N of the
system through the launcher (the `lume dev run` engine: buttons and the game event, no game
name crosses the cable), wait --hold seconds, read the trace, close the game. With
--precompile the second of each pair is (cold, precompiled): the cache emptied, then the
corpus replayed by `lume gpu precompile` (lume-gpu 4.13) before the game opens. Prints one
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


def precompile(host: str, board: str, cls: str | None, core: str | None) -> None:
    """lume-gpu 4.13: the corpus (of the class or core) replayed into the emptied cache, and
    waited for; a run that does not end `done` stops the measure."""
    from lume_tool import gpu_corpus as gc, gpu_precompile as gp
    from lume_tool.push import Remote

    remote = Remote(host)
    plan = gp.make_plan(gc.load_manifest_full(gc.default_manifest()), board, cls=cls, core=core)
    why = gp.start(remote, plan, gc.default_store())
    if why:
        raise RuntimeError(f"precompile not started: {why}")
    status = gp.wait(remote, out=lambda line: print(f"    {line}", flush=True), poll=5.0)
    if status.state != "done":
        raise RuntimeError(f"precompile ended {status.state}")


def one_run(ab, ctx, system: str, position: int, kind: str, hold: float,
            board: str = "ga36", window: float = st.WINDOW_S, pre=None) -> st.Run:
    """kind: cold (cache emptied), warm (cache kept) or precompiled (cache emptied, then the
    pre-compilation of 4.13 through `pre`)."""
    if kind == "warm":
        ctx.run(st.warm_command())
    else:
        ctx.run(st.cold_command())
    if kind == "precompiled":
        pre()
        ctx.run(st.warm_command())  # the page cache dropped again: only the shader cache differs
    ctx.run(st.arm_command(board))
    # process "any": the card's own core for the game, whichever it is
    ab.open_game(ctx, SimpleNamespace(system=system, position=position, process="any",
                                      core=None))
    try:
        ctx.sleep(hold)
    finally:
        text = ctx.run(st.read_command(board))
        ab.close_game(ctx)
    return st.parse_trace(text, board, window)


def main(argv: list[str] | None = None) -> int:
    ap = argparse.ArgumentParser(description=__doc__.split("\n\n")[0])
    ap.add_argument("games", nargs="+", help="SYSTEM:POSITION, e.g. n64:1")
    ap.add_argument("--console", choices=("ga36", "r36s"))
    ap.add_argument("--host", default=None)
    ap.add_argument("--runs", type=int, default=3, help="cold/warm pairs per game")
    ap.add_argument("--hold", type=float, default=25.0, help="seconds the game stays open")
    ap.add_argument("--window", type=float, default=st.WINDOW_S,
                    help="seconds measured from the first frame (4.13: 60, with --hold 75)")
    ap.add_argument("--precompile", action="store_true",
                    help="4.13: pairs of cold and precompiled (cache emptied, then `lume gpu "
                         "precompile` of the corpus) instead of cold and warm")
    ap.add_argument("--precompile-class", help="the corpus class to pre-compile (default all)")
    ap.add_argument("--precompile-core", help="the corpus core id to pre-compile")
    args = ap.parse_args(argv)
    if args.hold < args.window + 5:
        ap.error("--hold must cover --window plus the start of the game")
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
    kinds = ("cold", "precompiled" if args.precompile else "warm")
    pre = (lambda: precompile(host, console, args.precompile_class, args.precompile_core)) \
        if args.precompile else None
    print(f"console {console}: {len(games)} game(s), {args.runs} {'/'.join(kinds)} pair(s), "
          f"{args.hold:g} s each, {args.window:g} s measured", flush=True)
    rows = []
    for system, pos in games:
        res = {k: [] for k in kinds}
        for i in range(args.runs):
            for kind in kinds:
                try:
                    r = one_run(ab, ctx, system, pos, kind, args.hold, console, args.window, pre)
                except (st.TtffError, Exception) as e:  # one failed run does not stop the rest
                    print(f"  {system} #{pos} {kind} {i + 1}: error: {e}", flush=True)
                    continue
                res[kind].append(r)
                print(f"  {system} #{pos} {kind} {i + 1}: ttff {r.ttff_ms:.0f} ms, "
                      f"frames {r.frames}, max gap {r.max_gap_ms:.0f} ms, "
                      f"p99 gap {r.p99_gap_ms:.1f} ms, stalls {r.stalls}", flush=True)
        for kind in kinds:
            if res[kind]:
                rows.append(st.format_row(system, pos, kind, st.summarize(res[kind])))
    print("\n".join(rows))
    return 0


if __name__ == "__main__":
    sys.exit(main())
