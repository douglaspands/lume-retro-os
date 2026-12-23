"""Who hosts and who joins. A star: every member reaches only the PC, which relays to the centre."""
from __future__ import annotations

from collections.abc import Iterable
from dataclasses import dataclass

from lume_link_proxy.relay import Route

NETPLAY_PORT = 55435     # RetroArch's netplay (netplay_ip_port)
GB_LINK_PORT = 56400     # gambatte's link cable (gambatte_gb_link_network_port)
DEFAULT_PORTS = (NETPLAY_PORT, GB_LINK_PORT)


class PlanError(ValueError):
    pass


@dataclass(frozen=True)
class Console:
    """A console the PC reaches: its address, the address the PC has on the same link (where the
    console looks for the centre) and its model ("" when it did not say)."""
    address: str
    pc_address: str
    model: str = ""

    def __str__(self) -> str:
        return f"{self.address} ({self.model.upper() or '?'})"


@dataclass(frozen=True)
class Plan:
    centre: Console
    members: tuple[Console, ...]
    ports: tuple[int, ...]
    udp_ports: tuple[int, ...] = ()

    @property
    def routes(self) -> tuple[Route, ...]:
        tcp = tuple(Route(m.pc_address, p, self.centre.address) for m in self.members for p in self.ports)
        udp = tuple(Route(m.pc_address, p, self.centre.address, udp=True)
                    for m in self.members for p in self.udp_ports)
        return tcp + udp


def make_plan(centre: str, consoles: Iterable[Console], ports: Iterable[int] = DEFAULT_PORTS,
              udp_ports: Iterable[int] = ()) -> Plan:
    """`centre` is the model or the address of one of `consoles`; all the others are members.
    `ports` are relayed as TCP, `udp_ports` as UDP (a LÖVE game's ENet)."""
    consoles = tuple(consoles)
    listing = ", ".join(map(str, consoles))
    if len(consoles) < 2:
        raise PlanError(f"{len(consoles)} console(s) found: at least two are needed")
    chosen = [c for c in consoles if c.address == centre]
    if not chosen:
        chosen = [c for c in consoles if c.model and c.model == centre.lower()]
    if not chosen:
        raise PlanError(f"no console {centre!r}: {listing}")
    if len(chosen) > 1:
        raise PlanError(f"{len(chosen)} consoles {centre!r}: {listing}; choose the centre by its address")
    ports = tuple(dict.fromkeys(ports))
    udp_ports = tuple(dict.fromkeys(udp_ports))
    for p in ports + udp_ports:
        if not 1024 < p < 65536:
            raise PlanError(f"bad port {p}: use 1025 to 65535")
    return Plan(chosen[0], tuple(c for c in consoles if c is not chosen[0]), ports, udp_ports)
