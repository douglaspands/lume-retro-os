"""A match between consoles that are all plugged into one PC, relayed by the PC.

The parts, each usable without the ones after it:

- `relay`: TCP between addresses, with faults on purpose. Knows no console.
- `plan`: who hosts, who joins, where to listen. Knows no network.
- `lume`: finds the consoles of Lume Retro OS on the USB cables. The only part about Lume: another
  system, or another kind of link, is another module that gives `plan.Console` objects.
- `cli`: the command.

It depends on nothing but the standard library, on purpose: it is to leave for a repository of its
own (the user, 2026-12-20).
"""
from lume_link_proxy.plan import Console, Plan, PlanError, make_plan
from lume_link_proxy.relay import Faults, Relay, RelayError, Route

__all__ = ["Console", "Faults", "Plan", "PlanError", "Relay", "RelayError", "Route", "make_plan"]
