"""TCP relay between addresses, in user space: no privilege, no route, no packet forwarding."""
from __future__ import annotations

import asyncio
import random
import socket
import struct
import time
from collections.abc import Callable, Iterable
from dataclasses import dataclass

CONNECT_TIMEOUT = 5.0
CHUNK = 1 << 16
QUEUE = 256              # chunks in flight per direction, then the reader waits
LOSS_PAUSE = 0.2         # a packet lost on TCP is seen as a pause: Linux's smallest retransmit


class RelayError(RuntimeError):
    pass


@dataclass(frozen=True)
class Route:
    """Connections to `listen`:`port` go to `target`:`port`."""
    listen: str
    port: int
    target: str


@dataclass(frozen=True)
class Faults:
    """Faults made on purpose: seconds of delay each way, the chance (0 to 1) that a chunk waits
    for a retransmit, and the seconds after which a connection is cut (0: never)."""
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


class Relay:
    """The listening sockets of some routes and the connections through them, any number at once."""

    def __init__(self, routes: Iterable[Route], faults: Faults = Faults(),
                 log: Callable[[str], None] = print, seed: int | None = None):
        self.routes, self.faults, self.log = tuple(routes), faults, log
        self.rng = random.Random(seed)
        self.servers: list[asyncio.Server] = []
        self.count = 0
        # one event per open connection: set, it cuts that connection (cut_all)
        self.cuts: set[asyncio.Event] = set()

    def cut_all(self) -> int:
        """Cut every open connection now, like --cut-after does at its time (a reset, the bytes
        told): a test cuts when its hold ends, whenever the connections opened. The number cut."""
        for cut in self.cuts:
            cut.set()
        return len(self.cuts)

    async def start(self) -> None:
        for r in self.routes:
            def serve(reader, writer, target=r.target):
                return self._serve(reader, writer, target)

            try:
                self.servers.append(await asyncio.start_server(serve, r.listen, r.port))
            except OSError as e:
                await self.close()
                raise RelayError(f"cannot listen on {r.listen}:{r.port}: {e.strerror or e}") from None

    async def close(self) -> None:
        for s in self.servers:
            s.close()
        self.servers.clear()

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
