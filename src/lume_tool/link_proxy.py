"""`lume link-proxy`: two or more consoles on the PC's USB cables play together through the PC
(lume-link D14, a development tool; nothing of it goes into the image).

    centre (.1) --cable-- (.2) PC (.2) --cable-- (.1) member

Both consoles stay in the device role. A member looks for the centre of the session at the .2 of
its own /30, which here is the PC: the proxy listens there, on the ports of the session and of the
match, and relays each connection to the same port of the console chosen as the centre. User
space only: no sudo, no route, no packet forwarding; it listens only on the cable networks.

The relay adds a second USB stretch, so it never proves the port role, the power, the host
driver or the real delay: a speed measured through it is not a result.
"""
from __future__ import annotations

import argparse
import asyncio
import random
import socket
import struct
import sys
import time
from collections.abc import Callable
from dataclasses import dataclass, field

from lume_tool.push import CONSOLES, cable_addresses, identify_at

NETPLAY_PORT = 55435     # RetroArch's netplay (netplay_ip_port)
GB_LINK_PORT = 56400     # gambatte's link cable (gambatte_gb_link_network_port)
DEFAULT_PORTS = (NETPLAY_PORT, GB_LINK_PORT)
CONNECT_TIMEOUT = 5.0
CHUNK = 1 << 16
QUEUE = 256              # chunks in flight per direction, then the reader waits
LOSS_PAUSE = 0.2         # a packet lost on TCP is seen as a pause: Linux's smallest retransmit


class LinkProxyError(RuntimeError):
    pass


@dataclass(frozen=True)
class Faults:
    """Faults made on purpose: seconds of delay each way, the chance (0 to 1) that a chunk waits
    for a retransmit, and the seconds after which a connection is cut (0: never)."""
    delay: float = 0.0
    loss: float = 0.0
    cut_after: float = 0.0


@dataclass(frozen=True)
class Plan:
    """Where the proxy listens (the PC's address on each member's cable) and where it relays to."""
    centre: str
    members: tuple[str, ...]
    ports: tuple[int, ...]
    listen: tuple[str, ...] = field(default=())

    def __post_init__(self):
        if not self.listen:
            object.__setattr__(self, "listen", tuple(pc_address(m) for m in self.members))


def pc_address(console: str) -> str:
    """The PC's address on the cable of the console at `console`: the .2 of the same /30."""
    head, last = console.rsplit(".", 1)
    return f"{head}.{int(last) + 1}"


def make_plan(centre: str, ports: list[int] | None, addresses: list[str],
              identify: Callable[[str], str] = identify_at) -> Plan:
    """`centre` is ga36, r36s or the address of one of `addresses`; the others are members."""
    if len(addresses) < 2:
        raise LinkProxyError(f"{len(addresses)} console(s) on the cables: plug at least two into "
                             "the PC (OTG port, no adapter), switched on")
    if centre in addresses:
        chosen = centre
    elif centre in CONSOLES:
        names = {a: identify(a) for a in addresses}
        match = [a for a in addresses if names[a] == centre]
        listing = ", ".join(f"{a} ({names[a].upper() or '?'})" for a in addresses)
        if not match:
            raise LinkProxyError(f"no {centre.upper()} on the cables: {listing}")
        if len(match) > 1:
            raise LinkProxyError(f"{len(match)} {centre.upper()} consoles on the cables: {listing}; "
                                 "choose the centre by its address")
        chosen = match[0]
    else:
        raise LinkProxyError(f"{centre!r} is not a console on the cables: {', '.join(addresses)}")
    wanted = tuple(dict.fromkeys(ports or DEFAULT_PORTS))
    for p in wanted:
        if not 1024 < p < 65536:
            raise LinkProxyError(f"bad port {p}: use 1025 to 65535")
    return Plan(chosen, tuple(a for a in addresses if a != chosen), wanted)


async def _pump(reader: asyncio.StreamReader, writer: asyncio.StreamWriter, faults: Faults,
                rng: random.Random) -> int:
    """One direction. Each chunk leaves `delay` after it arrived (the delay does not limit the
    rate), never before the one ahead of it. Returns the bytes relayed."""
    queue: asyncio.Queue[tuple[float, bytes]] = asyncio.Queue(QUEUE)
    total = 0

    async def read() -> None:
        while True:
            data = await reader.read(CHUNK)
            pause = LOSS_PAUSE if data and faults.loss and rng.random() < faults.loss else 0.0
            await queue.put((time.monotonic() + faults.delay + pause, data))
            if not data:
                return

    async def write() -> None:
        nonlocal total
        while True:
            due, data = await queue.get()
            wait = due - time.monotonic()
            if wait > 0:
                await asyncio.sleep(wait)
            if not data:
                if writer.can_write_eof():
                    writer.write_eof()
                return
            writer.write(data)
            await writer.drain()
            total += len(data)

    async with asyncio.TaskGroup() as group:
        group.create_task(read())
        group.create_task(write())
    return total


def _reset(writer: asyncio.StreamWriter) -> None:
    """End a connection with a TCP reset, so the console sees a failure and not the clean end of
    a player who leaves. (A cable pulled out is silence, then a timeout: only the cable shows it.)"""
    writer.get_extra_info("socket").setsockopt(socket.SOL_SOCKET, socket.SO_LINGER,
                                               struct.pack("ii", 1, 0))
    writer.transport.abort()


class Proxy:
    """The listening sockets of a plan and the connections through them."""

    def __init__(self, plan: Plan, faults: Faults = Faults(), log: Callable[[str], None] = print,
                 seed: int | None = None):
        self.plan, self.faults, self.log = plan, faults, log
        self.rng = random.Random(seed)
        self.servers: list[asyncio.Server] = []
        self.count = 0

    async def start(self) -> None:
        try:
            for address in self.plan.listen:
                for port in self.plan.ports:
                    self.servers.append(await asyncio.start_server(self._serve, address, port))
        except OSError as e:
            await self.close()
            raise LinkProxyError(f"cannot listen on {address}:{port}: {e.strerror or e}") from None

    async def close(self) -> None:
        for s in self.servers:
            s.close()
        self.servers.clear()

    async def _serve(self, reader: asyncio.StreamReader, writer: asyncio.StreamWriter) -> None:
        self.count += 1
        n, port = self.count, writer.get_extra_info("sockname")[1]
        name = f"#{n} {writer.get_extra_info('peername')[0]} -> {self.plan.centre}:{port}"
        began = time.monotonic()
        try:
            up_reader, up_writer = await asyncio.wait_for(
                asyncio.open_connection(self.plan.centre, port), CONNECT_TIMEOUT)
        except (OSError, TimeoutError) as e:
            self.log(f"{name}: the centre does not answer ({type(e).__name__})")
            _reset(writer)
            return
        self.log(f"{name}: open")
        sent = received = None
        end = "closed"
        try:
            async with asyncio.timeout(self.faults.cut_after or None):
                async with asyncio.TaskGroup() as group:
                    out = group.create_task(_pump(reader, up_writer, self.faults, self.rng))
                    back = group.create_task(_pump(up_reader, writer, self.faults, self.rng))
            sent, received = out.result(), back.result()
        except TimeoutError:
            end = "cut on purpose"
        except ExceptionGroup as group_error:
            if group_error.split(OSError)[1] is not None:
                raise
            end = "lost"
        finally:
            for w in (writer, up_writer):
                if end == "closed":
                    w.close()
                else:
                    _reset(w)
        size = "" if sent is None else f", {sent} bytes to the centre, {received} back"
        self.log(f"{name}: {end} after {time.monotonic() - began:.1f} s{size}")


async def _run(plan: Plan, faults: Faults) -> None:
    proxy = Proxy(plan, faults, log=lambda s: print(f"{time.strftime('%H:%M:%S')} {s}", flush=True))
    await proxy.start()
    for address, member in zip(plan.listen, plan.members):
        print(f"member {member} finds the centre {plan.centre} at {address}, "
              f"ports {', '.join(map(str, plan.ports))}")
    print("through the PC: a speed measured here is not the one of the cable. Ctrl+C ends it.",
          flush=True)
    try:
        await asyncio.Event().wait()
    finally:
        await proxy.close()


def add_parser(sub: argparse._SubParsersAction) -> None:
    p = sub.add_parser("link-proxy", help="development: relay a match between consoles that are "
                                          "all on the PC's USB cables (lume-link)")
    p.add_argument("--center", required=True, metavar="CONSOLE",
                   help="the console that hosts: ga36, r36s or its cable address")
    p.add_argument("--port", type=int, action="append", metavar="N",
                   help=f"a TCP port to relay, repeatable (default {NETPLAY_PORT} for RetroArch's "
                        f"netplay and {GB_LINK_PORT} for the Game Boy link cable)")
    p.add_argument("--delay", type=float, default=0, metavar="MS", help="extra delay each way")
    p.add_argument("--loss", type=float, default=0, metavar="PERCENT",
                   help=f"share of the data that waits {LOSS_PAUSE * 1000:.0f} ms more, as after a "
                        "lost packet")
    p.add_argument("--cut-after", type=float, default=0, metavar="S",
                   help="cut each connection after S seconds")


def main_link_proxy(args: argparse.Namespace) -> int:
    if args.delay < 0 or args.cut_after < 0 or not 0 <= args.loss <= 100:
        print("link-proxy: --delay and --cut-after take 0 or more, --loss 0 to 100", file=sys.stderr)
        return 2
    try:
        plan = make_plan(args.center, args.port, cable_addresses())
        asyncio.run(_run(plan, Faults(args.delay / 1000, args.loss / 100, args.cut_after)))
    except LinkProxyError as e:
        print(f"link-proxy: {e}", file=sys.stderr)
        return 1
    except KeyboardInterrupt:
        pass
    return 0
