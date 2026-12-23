"""Who hosts, who joins, and how the consoles of Lume are found on the cables."""
import ast
import sys
from pathlib import Path

import pytest

from lume_link_proxy import cli, lume
from lume_link_proxy.plan import Console, PlanError, make_plan
from lume_link_proxy.relay import Route

R36S = Console("10.55.237.17", "10.55.237.18", "r36s")
GA36 = Console("10.55.8.213", "10.55.8.214", "ga36")
GA36_B = Console("10.55.9.1", "10.55.9.2", "ga36")


def test_every_console_but_the_centre_is_a_member_on_its_own_address():
    plan = make_plan("r36s", [GA36, R36S, GA36_B], [5000, 6000, 5000])
    assert plan.centre == R36S and plan.members == (GA36, GA36_B)
    assert plan.routes == (Route("10.55.8.214", 5000, "10.55.237.17"), Route("10.55.8.214", 6000, "10.55.237.17"),
                           Route("10.55.9.2", 5000, "10.55.237.17"), Route("10.55.9.2", 6000, "10.55.237.17"))
    assert make_plan("r36s", [GA36, R36S]).ports == (55435, 56400)


def test_udp_ports_are_routes_of_their_own():
    plan = make_plan("r36s", [GA36, R36S], [], [5047, 5047])
    assert plan.ports == () and plan.udp_ports == (5047,)
    assert plan.routes == (Route("10.55.8.214", 5047, "10.55.237.17", udp=True),)
    with pytest.raises(PlanError, match="bad port 80"):
        make_plan("r36s", [GA36, R36S], [], [80])


def test_two_of_a_kind_are_told_by_the_address():
    assert make_plan("10.55.9.1", [GA36, GA36_B]).members == (GA36,)
    # a console that did not say its model can still host
    mute = Console("10.55.1.1", "10.55.1.2")
    assert make_plan("10.55.1.1", [mute, GA36]).centre == mute


@pytest.mark.parametrize("centre,consoles,ports,text", [
    ("r36s", [R36S], (5000,), "at least two"),
    ("r36s", [], (5000,), "at least two"),
    ("r36s", [GA36, GA36_B], (5000,), "no console 'r36s'"),
    ("ga36", [GA36, GA36_B], (5000,), "by its address"),
    ("", [Console("a", "b"), Console("c", "d")], (5000,), "no console"),
    ("r36s", [GA36, R36S], (80,), "bad port"),
])
def test_a_plan_that_cannot_work_is_refused(centre, consoles, ports, text):
    with pytest.raises(PlanError, match=text):
        make_plan(centre, consoles, ports)


def test_the_addresses_of_the_pc_tell_the_consoles():
    out = ("1: lo    inet 127.0.0.1/8 scope host lo\n2: enp7s0    inet 192.168.0.15/24 brd 192.168.0.255\n"
           "8: enp2s0f0u5i1    inet 10.55.237.18/30 brd 10.55.237.19\n9: usb1    inet 10.55.8.214/30\n"
           "10: usb2    inet 10.55.8.213/30\n11: vpn0    inet 10.55.8.214/24\n")
    assert lume.addresses(out) == [("10.55.237.17", "10.55.237.18"), ("10.55.8.213", "10.55.8.214")]


def test_the_command_says_what_is_missing(monkeypatch, capsys):
    monkeypatch.setattr(lume, "consoles", lambda: [R36S])
    assert cli.main(["--center", "r36s"]) == 1
    assert "at least two" in capsys.readouterr().err
    assert cli.main(["--center", "r36s", "--loss", "101"]) == 2


def test_the_package_stands_alone():
    """It is to leave for a repository of its own: only the standard library and itself."""
    for f in (Path(__file__).resolve().parents[1] / "src").rglob("*.py"):
        for node in ast.walk(ast.parse(f.read_text())):
            names = [a.name for a in node.names] if isinstance(node, ast.Import) else [node.module] if isinstance(node, ast.ImportFrom) else []
            for n in names:
                top = n.split(".")[0]
                assert top == "lume_link_proxy" or top in sys.stdlib_module_names, f"{f.name} imports {n}"
    # the relay and the plan know nothing of Lume's addresses
    for f in ("relay.py", "plan.py"):
        assert "10.55" not in (Path(__file__).resolve().parents[1] / "src/lume_link_proxy" / f).read_text()
