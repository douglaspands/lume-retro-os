"""The UDP relay (a LÖVE game's ENet, lume-link 13) between loopback addresses."""
import asyncio
import socket
import time

from lume_link_proxy.relay import Faults, Relay, Route

CENTRE, PC = "127.0.0.9", "127.0.0.10"


def _free_udp_port() -> int:
    with socket.socket(socket.AF_INET, socket.SOCK_DGRAM) as s:
        s.bind((CENTRE, 0))
        return s.getsockname()[1]


class _Upper(asyncio.DatagramProtocol):
    """The centre: answers each datagram in capitals, to whoever sent it."""

    def connection_made(self, transport):
        self.transport = transport

    def datagram_received(self, data, addr):
        self.transport.sendto(data.upper(), addr)


class _Member(asyncio.DatagramProtocol):
    def __init__(self):
        self.got: asyncio.Queue[bytes] = asyncio.Queue()

    def datagram_received(self, data, addr):
        self.got.put_nowait(data)


def _session(client, faults=Faults()):
    async def run():
        loop = asyncio.get_running_loop()
        port, log = _free_udp_port(), []
        centre, _ = await loop.create_datagram_endpoint(_Upper, local_addr=(CENTRE, port))
        relay = Relay([Route(PC, port, CENTRE, udp=True)], faults, log.append, seed=1)
        await relay.start()
        try:
            async def member():
                t, p = await loop.create_datagram_endpoint(_Member, remote_addr=(PC, port))
                return t, p
            return await asyncio.wait_for(client(member, relay, log), 20), log
        finally:
            await relay.close()
            centre.close()

    return asyncio.run(run())


def test_datagrams_go_to_the_centre_and_back():
    async def client(member, relay, log):
        t, p = await member()
        got = []
        for word in (b"ab", b"cd", b"ef"):
            t.sendto(word)
            got.append(await p.got.get())
        t.close()
        return got

    got, log = _session(client)
    assert got == [b"AB", b"CD", b"EF"]
    assert any("udp" in line and "open" in line for line in log)
    assert "6 bytes to the centre, 6 back" in log[-1]


def test_two_members_are_two_flows_that_do_not_mix():
    async def client(member, relay, log):
        (t1, p1), (t2, p2) = await member(), await member()
        t1.sendto(b"one")
        t2.sendto(b"two")
        got = (await p1.got.get(), await p2.got.get())
        t1.close()
        t2.close()
        return got

    got, log = _session(client)
    assert got == (b"ONE", b"TWO")
    assert sum("open" in line for line in log) == 2


def test_the_delay_counts_once_each_way():
    async def client(member, relay, log):
        t, p = await member()
        began = time.monotonic()
        t.sendto(b"x")
        await p.got.get()
        t.close()
        return time.monotonic() - began

    took, _ = _session(client, Faults(delay=0.1))
    assert 0.2 <= took < 0.8


def test_a_lost_datagram_never_arrives():
    async def client(member, relay, log):
        t, p = await member()
        t.sendto(b"x")
        try:
            await asyncio.wait_for(p.got.get(), 0.3)
            arrived = True
        except TimeoutError:
            arrived = False
        t.close()
        return arrived

    arrived, _ = _session(client, Faults(loss=1.0))
    assert not arrived


def test_cut_all_ends_the_flow_and_a_new_datagram_opens_another():
    async def client(member, relay, log):
        t, p = await member()
        t.sendto(b"a")
        assert await p.got.get() == b"A"
        assert relay.cut_all() == 1
        assert relay.cut_all() == 0
        t.sendto(b"b")
        assert await p.got.get() == b"B"
        t.close()

    _, log = _session(client)
    assert any("cut on purpose" in line and "1 bytes to the centre, 1 back" in line for line in log)
    assert sum("open" in line for line in log) == 2
