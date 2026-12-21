"""The relay between loopback addresses that stand for the networks of the cables."""
import asyncio
import socket
import time

import pytest

from lume_link_proxy.relay import LOSS_PAUSE, Faults, Relay, RelayError, Route

CENTRE, PC, PC2 = "127.0.0.9", "127.0.0.10", "127.0.0.14"


def _free_port() -> int:
    with socket.socket() as s:
        s.bind((CENTRE, 0))
        return s.getsockname()[1]


def _session(client, faults=Faults(), centre=True, listen=(PC,)):
    """Runs `client(port, log)` with the relay up and, at the centre, a server that answers each
    block in capitals."""
    async def echo(reader, writer):
        try:
            while data := await reader.read(65536):
                writer.write(data.upper())
                await writer.drain()
        except OSError:
            pass
        writer.close()

    async def run():
        port, log = _free_port(), []
        server = await asyncio.start_server(echo, CENTRE, port) if centre else None
        relay = Relay([Route(a, port, CENTRE) for a in listen], faults, log.append, seed=1)
        await relay.start()
        try:
            return await asyncio.wait_for(client(port, log), 20), log
        finally:
            await relay.close()
            if server:
                server.close()

    return asyncio.run(run())


async def _ended(log, text):
    for _ in range(200):
        if any(text in line for line in log):
            return
        await asyncio.sleep(0.01)
    raise AssertionError(f"{text!r} not in {log}")


def test_the_data_goes_both_ways_in_order():
    payload = bytes(i % 26 + 97 for i in range(1 << 20))

    async def client(port, log):
        reader, writer = await asyncio.open_connection(PC, port)

        async def send():
            writer.write(payload)
            await writer.drain()
            writer.write_eof()

        _, got = await asyncio.gather(send(), reader.read())
        writer.close()
        await _ended(log, "closed")
        return got

    got, log = _session(client)
    assert got == payload.upper()
    assert f"{1 << 20} bytes to the centre, {1 << 20} back" in log[-1]


def test_several_members_at_once_do_not_mix():
    async def client(port, log):
        links = [await asyncio.open_connection(a, port) for a in (PC, PC2, PC)]
        for i in range(50):
            for n, (_, w) in enumerate(links):
                w.write(f"{'abc'[n]}{i:02d}".encode())
        got = [await r.readexactly(150) for r, _ in links]
        for _, w in links:
            w.close()
        return got

    got, _ = _session(client, listen=(PC, PC2))
    for n, data in enumerate(got):
        assert data == "".join(f"{'ABC'[n]}{i:02d}" for i in range(50)).encode()


def test_the_delay_counts_once_each_way_and_does_not_limit_the_rate():
    async def client(port, log):
        reader, writer = await asyncio.open_connection(PC, port)
        began = time.monotonic()
        for _ in range(10):         # ten blocks in flight together
            writer.write(b"x")
            await asyncio.sleep(0.005)
        await reader.readexactly(10)
        took = time.monotonic() - began
        writer.close()
        return took

    took, _ = _session(client, Faults(delay=0.1))
    assert 0.2 <= took < 0.8        # ten round trips in a row would take 2 s


def test_lost_data_arrives_late_and_whole():
    async def client(port, log):
        reader, writer = await asyncio.open_connection(PC, port)
        began = time.monotonic()
        writer.write(b"abc")
        got = await reader.readexactly(3)
        writer.close()
        return got, time.monotonic() - began

    (got, took), _ = _session(client, Faults(loss=1.0))
    assert got == b"ABC" and took >= 2 * LOSS_PAUSE


def test_a_cut_ends_the_connection_and_a_new_one_works():
    async def client(port, log):
        reader, writer = await asyncio.open_connection(PC, port)
        writer.write(b"a")
        assert await reader.readexactly(1) == b"A"
        with pytest.raises(ConnectionResetError):
            await reader.readexactly(1)
        writer.close()
        reader, writer = await asyncio.open_connection(PC, port)
        writer.write(b"b")
        assert await reader.readexactly(1) == b"B"
        writer.close()

    _, log = _session(client, Faults(cut_after=0.3))
    assert any("cut on purpose" in line for line in log)


def test_cut_all_cuts_every_open_connection_now_and_tells_the_bytes():
    async def echo(reader, writer):
        try:
            while data := await reader.read(65536):
                writer.write(data.upper())
                await writer.drain()
        except OSError:
            pass
        writer.close()

    async def run():
        port, log = _free_port(), []
        server = await asyncio.start_server(echo, CENTRE, port)
        relay = Relay([Route(PC, port, CENTRE)], Faults(), log.append, seed=1)
        await relay.start()
        try:
            links = [await asyncio.open_connection(PC, port) for _ in range(2)]
            for r, w in links:
                w.write(b"ab")
                assert await r.readexactly(2) == b"AB"
            assert relay.cut_all() == 2
            for r, w in links:
                with pytest.raises(ConnectionResetError):
                    await asyncio.wait_for(r.readexactly(1), 5)
                w.close()
            for _ in range(200):
                if sum("cut on purpose" in line for line in log) == 2:
                    break
                await asyncio.sleep(0.01)
            assert relay.cut_all() == 0       # nothing open any more
            # a new connection is relayed as before
            r, w = await asyncio.open_connection(PC, port)
            w.write(b"c")
            assert await r.readexactly(1) == b"C"
            w.close()
            return log
        finally:
            await relay.close()
            server.close()

    log = asyncio.run(run())
    cuts = [line for line in log if "cut on purpose" in line]
    assert len(cuts) == 2 and all("2 bytes to the centre, 2 back" in line for line in cuts)


def test_a_member_that_resets_is_lost_with_the_bytes_counted():
    # a console whose game closes ends its socket at once: the relay reports the connection as
    # lost, with the bytes of both ways so far, and does not fail on the socket already gone
    async def client(port, log):
        reader, writer = await asyncio.open_connection(PC, port)
        writer.write(b"abcd")
        assert await reader.readexactly(4) == b"ABCD"
        sock = writer.get_extra_info("socket")
        sock.setsockopt(socket.SOL_SOCKET, socket.SO_LINGER, b"\x01\x00\x00\x00\x00\x00\x00\x00")
        writer.transport.abort()
        await _ended(log, "after")

    _, log = _session(client)
    end = log[-1]
    assert "lost" in end or "closed" in end
    assert "4 bytes to the centre, 4 back" in end


def test_a_centre_that_does_not_answer_ends_the_member_connection():
    async def client(port, log):
        with pytest.raises(OSError):
            reader, _ = await asyncio.open_connection(PC, port)
            await reader.readexactly(1)
        await _ended(log, "does not answer")

    _session(client, centre=False)


def test_a_busy_port_is_a_clear_error_and_frees_the_others():
    async def run():
        busy, free = _free_port(), _free_port()
        other = await asyncio.start_server(lambda r, w: None, PC, busy)
        relay = Relay([Route(PC, free, CENTRE), Route(PC, busy, CENTRE)])
        with pytest.raises(RelayError, match=f"{PC}:{busy}"):
            await relay.start()
        (await asyncio.start_server(lambda r, w: None, PC, free)).close()
        other.close()

    asyncio.run(run())


def test_it_listens_only_on_the_address_of_the_route():
    async def client(port, log):
        with pytest.raises(OSError):
            await asyncio.open_connection("127.0.0.1", port)

    _session(client)
