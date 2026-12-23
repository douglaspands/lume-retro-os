"""The command: `lume-link-proxy --center r36s` (in the Lume repository also `lume link-proxy`)."""
from __future__ import annotations

import argparse
import asyncio
import signal
import sys
import time

from lume_link_proxy import lume
from lume_link_proxy.plan import GB_LINK_PORT, NETPLAY_PORT, DEFAULT_PORTS, Plan, PlanError, make_plan
from lume_link_proxy.relay import LOSS_PAUSE, Faults, Relay, RelayError


def add_arguments(p: argparse.ArgumentParser) -> None:
    p.add_argument("--center", required=True, metavar="CONSOLE",
                   help="the console that hosts: its model (ga36, r36s) or its cable address")
    p.add_argument("--port", type=int, action="append", metavar="N",
                   help=f"a TCP port to relay, repeatable (default {NETPLAY_PORT} for RetroArch's "
                        f"netplay and {GB_LINK_PORT} for the Game Boy link cable)")
    p.add_argument("--udp", type=int, action="append", metavar="N",
                   help="a UDP port to relay, repeatable (a LÖVE game's ENet); none by default")
    p.add_argument("--delay", type=float, default=0, metavar="MS", help="extra delay each way")
    p.add_argument("--loss", type=float, default=0, metavar="PERCENT",
                   help=f"share of the data that waits {LOSS_PAUSE * 1000:.0f} ms more, as after a "
                        "lost packet (TCP), or of the datagrams dropped (UDP)")
    p.add_argument("--cut-after", type=float, default=0, metavar="S",
                   help="cut each connection after S seconds (SIGUSR1 cuts them all at once)")


async def serve(plan: Plan, faults: Faults) -> None:
    def log(s: str) -> None:
        print(f"{time.strftime('%H:%M:%S')} {s}", flush=True)
    relay = Relay(plan.routes, faults, log=log)
    await relay.start()
    # SIGUSR1 cuts every open connection now (a test that ends its hold: link_match.py)
    asyncio.get_running_loop().add_signal_handler(
        signal.SIGUSR1, lambda: log(f"cut on request: {relay.cut_all()} connections"))
    for m in plan.members:
        udp = f", UDP {', '.join(map(str, plan.udp_ports))}" if plan.udp_ports else ""
        print(f"member {m} finds the centre {plan.centre} at {m.pc_address}, "
              f"ports {', '.join(map(str, plan.ports))}{udp}")
    print("through the PC: a speed measured here is not the one of a direct cable. Ctrl+C ends it.",
          flush=True)
    try:
        await asyncio.Event().wait()
    finally:
        await relay.close()


def run(args: argparse.Namespace) -> int:
    if args.delay < 0 or args.cut_after < 0 or not 0 <= args.loss <= 100:
        print("link-proxy: --delay and --cut-after take 0 or more, --loss 0 to 100", file=sys.stderr)
        return 2
    try:
        # with only --udp given, no TCP port is relayed
        tcp = args.port or ([] if args.udp else DEFAULT_PORTS)
        plan = make_plan(args.center, lume.consoles(), tcp, args.udp or ())
        asyncio.run(serve(plan, Faults(args.delay / 1000, args.loss / 100, args.cut_after)))
    except (PlanError, RelayError) as e:
        print(f"link-proxy: {e}", file=sys.stderr)
        return 1
    except KeyboardInterrupt:
        pass
    return 0


def main(argv: list[str] | None = None) -> int:
    p = argparse.ArgumentParser(prog="lume-link-proxy",
                                description="Relay a match between consoles plugged into this PC")
    add_arguments(p)
    return run(p.parse_args(argv))


if __name__ == "__main__":     # python -m lume_link_proxy.cli: signals go to the proxy itself
    sys.exit(main())
