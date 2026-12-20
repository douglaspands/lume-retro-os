"""`lume link-proxy` (lume-link 2.3): the plan from the consoles on the cables, and the relay
between loopback addresses that stand for the two cable networks."""
import asyncio
import socket
import time

import pytest

from lume_tool import link_proxy as lp

R36S, GA36, GA36_B = "10.55.237.17", "10.55.8.213", "10.55.9.1"
NAMES = {R36S: "r36s", GA36: "ga36", GA36_B: "ga36"}
CENTRE, PC = "127.0.0.9", "127.0.0.10"      # the console at .9 of a /30 and the PC at .10


def test_the_members_find_the_centre_at_the_pc_address_of_their_cable():
    plan = lp.make_plan("r36s", None, [GA36, R36S], NAMES.get)
    assert plan.centre == R36S and plan.members == (GA36,)
    assert plan.listen == ("10.55.8.214",)
    assert plan.ports == (55435, 56400)
    # three consoles: every one but the centre is a member, on its own address
    plan = lp.make_plan("r36s", [5000, 5000], [GA36, R36S, GA36_B], NAMES.get)
    assert plan.listen == ("10.55.8.214", "10.55.9.2") and plan.ports == (5000,)
    # two of a kind: by the address, with no question to the consoles
    assert lp.make_plan(GA36_B, None, [GA36, GA36_B], None).members == (GA36,)


@pytest.mark.parametrize("centre,ports,addresses,text", [
    ("r36s", None, [R36S], "plug at least two"),
    ("r36s", None, [], "plug at least two"),
    ("r36s", None, [GA36, GA36_B], "no R36S"),
    ("ga36", None, [GA36, GA36_B], "by its address"),
    ("10.55.1.1", None, [GA36, R36S], "is not a console"),
    ("r36s", [80], [GA36, R36S], "bad port"),
])
def test_a_plan_that_cannot_work_is_refused(centre, ports, addresses, text):
    with pytest.raises(lp.LinkProxyError, match=text):
        lp.make_plan(centre, ports, addresses, NAMES.get)


def _free_port() -> int:
    with socket.socket() as s:
        s.bind((CENTRE, 0))
        return s.getsockname()[1]


def _session(client, faults=lp.Faults(), centre=True, seed=1):
    """Runs `client(port, log)` with the proxy up and, at the centre, a server that answers each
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
        proxy = lp.Proxy(lp.Plan(CENTRE, (CENTRE,), (port,)), faults, log.append, seed)
        await proxy.start()
        try:
            return await asyncio.wait_for(client(port, log), 20), log
        finally:
            await proxy.close()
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

    took, _ = _session(client, lp.Faults(delay=0.1))
    assert 0.2 <= took < 0.8        # ten round trips in a row would take 2 s


def test_lost_data_arrives_late_and_whole():
    async def client(port, log):
        reader, writer = await asyncio.open_connection(PC, port)
        began = time.monotonic()
        writer.write(b"abc")
        got = await reader.readexactly(3)
        writer.close()
        return got, time.monotonic() - began

    (got, took), _ = _session(client, lp.Faults(loss=1.0))
    assert got == b"ABC" and took >= 2 * lp.LOSS_PAUSE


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

    _, log = _session(client, lp.Faults(cut_after=0.3))
    assert any("cut on purpose" in line for line in log)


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
        proxy = lp.Proxy(lp.Plan(CENTRE, (CENTRE,), (free, busy)))
        with pytest.raises(lp.LinkProxyError, match=f"{PC}:{busy}"):
            await proxy.start()
        (await asyncio.start_server(lambda r, w: None, PC, free)).close()
        other.close()

    asyncio.run(run())


def test_it_listens_only_on_the_cable_address():
    async def client(port, log):
        with pytest.raises(OSError):
            await asyncio.open_connection("127.0.0.1", port)

    _session(client)


def test_the_command_is_wired(monkeypatch, capsys):
    from lume_tool import cli

    monkeypatch.setattr(lp, "cable_addresses", lambda: [R36S])
    assert cli.main(["link-proxy", "--center", "r36s"]) == 1
    assert "plug at least two" in capsys.readouterr().err
    assert cli.main(["link-proxy", "--center", "r36s", "--loss", "101"]) == 2
