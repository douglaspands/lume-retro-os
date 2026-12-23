"""TCP and UDP relay between addresses, in user space: no privilege, no route, no packet
forwarding."""
from __future__ import annotations

import asyncio
import random
import socket
import struct
import time
from collections.abc import Callable, Iterable
from dataclasses import dataclass, field

CONNECT_TIMEOUT = 5.0
CHUNK = 1 << 16
QUEUE = 256              # chunks in flight per direction, then the reader waits
LOSS_PAUSE = 0.2         # a packet lost on TCP is seen as a pause: Linux's smallest retransmit


class RelayError(RuntimeError):
    pass


UDP_IDLE = 30.0         # a UDP flow with no datagram either way for this long is closed


@dataclass(frozen=True)
class Route:
    """Connections (TCP) or datagrams (UDP) to `listen`:`port` go to `target`:`port`."""
    listen: str
    port: int
    target: str
    udp: bool = False


@dataclass(frozen=True)
class Faults:
    """Faults made on purpose: seconds of delay each way, the chance (0 to 1) that a chunk waits
    for a retransmit (TCP) or that a datagram is dropped (UDP), and the seconds after which a
    connection is cut (0: never)."""
    delay: float = 0.0
    loss: float = 0.0
    cut_after: float = 0.0


async def _pump(reader: asyncio.StreamReader, writer: asyncio.StreamWriter, faults: Faults,
                rng: random.Random, count: list[int]) -> int:
    """One direction. Each chunk leaves `delay` after it arrived (the delay does not limit the
    rate), never before the one ahead of it. The bytes relayed go to `count[0]` as they go, so a
    connection that is lost still tells them; also returned."""
    queue: asyncio.Queue[tuple[float, bytes]] = asyncio.Queue(QUEUE)

    async def read() -> None:
        while True:
            data = await reader.read(CHUNK)
            pause = LOSS_PAUSE if data and faults.loss and rng.random() < faults.loss else 0.0
            await queue.put((time.monotonic() + faults.delay + pause, data))
            if not data:
                return

    async def write() -> None:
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
            count[0] += len(data)

    async with asyncio.TaskGroup() as group:
        group.create_task(read())
        group.create_task(write())
    return count[0]


def _reset(writer: asyncio.StreamWriter) -> None:
    """End a connection with a TCP reset, so the console sees a failure and not the clean end of
    a player who leaves. (A cable pulled out is silence, then a timeout: only the cable shows it.)
    A socket the other side already ended is left as it is."""
    try:
        writer.get_extra_info("socket").setsockopt(socket.SOL_SOCKET, socket.SO_LINGER,
                                                   struct.pack("ii", 1, 0))
    except OSError:
        pass
    writer.transport.abort()


class _Front(asyncio.DatagramProtocol):
    """The UDP socket a member sends to, on the PC: each source address is a flow of its own."""

    def __init__(self, relay: Relay, route: Route):
        self.relay, self.route = relay, route
        self.transport: asyncio.DatagramTransport | None = None

    def connection_made(self, transport) -> None:
        self.transport = transport

    def datagram_received(self, data: bytes, addr) -> None:
        self.relay._udp_in(self, data, addr)


class _Back(asyncio.DatagramProtocol):
    """The socket of one flow towards the centre: what the centre answers goes back to the member."""

    def __init__(self, flow: _Flow):
        self.flow = flow

    def datagram_received(self, data: bytes, addr) -> None:
        self.flow.front.relay._udp_back(self.flow, data)


@dataclass(eq=False)
class _Flow:
    front: _Front
    source: tuple
    name: str
    began: float
    last: float
    back: asyncio.DatagramTransport | None = None
    pending: list[bytes] = field(default_factory=list)
    sent: int = 0
    received: int = 0


class Relay:
    """The listening sockets of some routes and the connections (TCP) and flows (UDP) through
    them, any number at once."""

    def __init__(self, routes: Iterable[Route], faults: Faults = Faults(),
                 log: Callable[[str], None] = print, seed: int | None = None):
        self.routes, self.faults, self.log = tuple(routes), faults, log
        self.rng = random.Random(seed)
        self.servers: list[asyncio.Server] = []
        self.fronts: list[_Front] = []
        self.flows: dict[tuple[int, tuple], _Flow] = {}
        self.idle: asyncio.Task | None = None
        self.count = 0
        # one event per open connection: set, it cuts that connection (cut_all)
        self.cuts: set[asyncio.Event] = set()

    def cut_all(self) -> int:
        """Cut every open connection now, like --cut-after does at its time (a reset, the bytes
        told): a test cuts when its hold ends, whenever the connections opened. A UDP flow is
        forgotten: what comes after starts a new one. The number cut."""
        for cut in self.cuts:
            cut.set()
        flows = list(self.flows.values())
        for f in flows:
            self._udp_end(f, "cut on purpose")
        return len(self.cuts) + len(flows)

    async def start(self) -> None:
        loop = asyncio.get_running_loop()
        for r in self.routes:
            def serve(reader, writer, target=r.target):
                return self._serve(reader, writer, target)

            try:
                if r.udp:
                    _, front = await loop.create_datagram_endpoint(
                        lambda r=r: _Front(self, r), local_addr=(r.listen, r.port))
                    self.fronts.append(front)
                else:
                    self.servers.append(await asyncio.start_server(serve, r.listen, r.port))
            except OSError as e:
                await self.close()
                kind = "UDP " if r.udp else ""
                raise RelayError(f"cannot listen on {kind}{r.listen}:{r.port}: {e.strerror or e}") from None
        if self.fronts:
            self.idle = asyncio.ensure_future(self._close_idle())

    async def close(self) -> None:
        for s in self.servers:
            s.close()
        self.servers.clear()
        for f in list(self.flows.values()):
            self._udp_end(f, "closed")
        for front in self.fronts:
            if front.transport:
                front.transport.close()
        self.fronts.clear()
        if self.idle:
            self.idle.cancel()
            self.idle = None

    # UDP ---------------------------------------------------------------------------------------

    def _later(self, send: Callable[[], None]) -> None:
        if self.faults.delay:
            asyncio.get_running_loop().call_later(self.faults.delay, send)
        else:
            send()

    def _dropped(self) -> bool:
        return bool(self.faults.loss) and self.rng.random() < self.faults.loss

    def _udp_in(self, front: _Front, data: bytes, source) -> None:
        key = (id(front), source)
        flow = self.flows.get(key)
        now = time.monotonic()
        if flow is None:
            self.count += 1
            r = front.route
            flow = _Flow(front, source, f"#{self.count} udp {source[0]} -> {r.target}:{r.port}", now, now)
            self.flows[key] = flow
            asyncio.ensure_future(self._udp_open(flow))
        flow.last = now
        if self._dropped():
            return

        def send() -> None:
            if flow.back is not None:
                flow.back.sendto(data)
                flow.sent += len(data)
            elif self.flows.get(key) is flow:
                flow.pending.append(data)
        self._later(send)

    async def _udp_open(self, flow: _Flow) -> None:
        r = flow.front.route
        try:
            back, _ = await asyncio.get_running_loop().create_datagram_endpoint(
                lambda: _Back(flow), remote_addr=(r.target, r.port))
        except OSError as e:
            self.log(f"{flow.name}: the centre cannot be reached ({e.strerror or e})")
            self.flows.pop((id(flow.front), flow.source), None)
            return
        if self.flows.get((id(flow.front), flow.source)) is not flow:
            back.close()
            return
        flow.back = back
        self.log(f"{flow.name}: open")
        for data in flow.pending:
            back.sendto(data)
            flow.sent += len(data)
        flow.pending.clear()

    def _udp_back(self, flow: _Flow, data: bytes) -> None:
        flow.last = time.monotonic()
        if self._dropped():
            return

        def send() -> None:
            if flow.front.transport is not None and not flow.front.transport.is_closing():
                flow.front.transport.sendto(data, flow.source)
                flow.received += len(data)
        self._later(send)

    def _udp_end(self, flow: _Flow, end: str) -> None:
        if self.flows.pop((id(flow.front), flow.source), None) is None:
            return
        if flow.back is not None:
            flow.back.close()
        self.log(f"{flow.name}: {end} after {time.monotonic() - flow.began:.1f} s, "
                 f"{flow.sent} bytes to the centre, {flow.received} back")

    async def _close_idle(self) -> None:
        while True:
            await asyncio.sleep(1)
            now = time.monotonic()
            for f in list(self.flows.values()):
                if now - f.last > UDP_IDLE:
                    self._udp_end(f, "idle")
                elif self.faults.cut_after and now - f.began > self.faults.cut_after:
                    self._udp_end(f, "cut on purpose")

    # TCP ---------------------------------------------------------------------------------------

    async def _serve(self, reader: asyncio.StreamReader, writer: asyncio.StreamWriter,
                     target: str) -> None:
        self.count += 1
        n, port = self.count, writer.get_extra_info("sockname")[1]
        name = f"#{n} {writer.get_extra_info('peername')[0]} -> {target}:{port}"
        began = time.monotonic()
        try:
            up_reader, up_writer = await asyncio.wait_for(
                asyncio.open_connection(target, port), CONNECT_TIMEOUT)
        except (OSError, TimeoutError) as e:
            self.log(f"{name}: the centre does not answer ({type(e).__name__})")
            _reset(writer)
            return
        self.log(f"{name}: open")
        sent, received = [0], [0]
        end = "closed"

        async def pumps() -> None:
            async with asyncio.TaskGroup() as group:
                group.create_task(_pump(reader, up_writer, self.faults, self.rng, sent))
                group.create_task(_pump(up_reader, writer, self.faults, self.rng, received))
        cut = asyncio.Event()
        self.cuts.add(cut)
        relay = asyncio.ensure_future(pumps())
        cutting = asyncio.ensure_future(cut.wait())
        try:
            done, _ = await asyncio.wait({relay, cutting}, timeout=self.faults.cut_after or None,
                                         return_when=asyncio.FIRST_COMPLETED)
            if relay in done:
                try:
                    relay.result()
                except ExceptionGroup as group_error:
                    if group_error.split(OSError)[1] is not None:
                        raise
                    end = "lost"
            else:                     # the time of --cut-after, or cut_all
                end = "cut on purpose"
        finally:
            self.cuts.discard(cut)
            cutting.cancel()
            if not relay.done():
                relay.cancel()
                await asyncio.gather(relay, return_exceptions=True)
            for w in (writer, up_writer):
                if end == "closed":
                    w.close()
                else:
                    _reset(w)
        self.log(f"{name}: {end} after {time.monotonic() - began:.1f} s, "
                 f"{sent[0]} bytes to the centre, {received[0]} back")
