"""The consoles of Lume Retro OS on the PC's USB cables.

Each console is a USB network of its own, a /30 of 10.55.0.0/16 taken from its serial number: the
console is the .1 and gives the PC the .2. So the PC's addresses tell the consoles, any number of
them, and each one finds the centre of a match at its own .2, which is the PC.
"""
from __future__ import annotations

import re
import subprocess

from lume_link_proxy.plan import Console

PC_ADDR = re.compile(r"\binet (10\.55\.(\d{1,3})\.(\d{1,3}))/30\b")
IDENTIFY_TIMEOUT = 8
SSH = ("ssh", "-o", "BatchMode=yes", "-o", "UserKnownHostsFile=/dev/null", "-o", "StrictHostKeyChecking=no",
       "-o", "LogLevel=ERROR", "-o", "ConnectTimeout=5")


def addresses(ip_output: str) -> list[tuple[str, str]]:
    """(console, PC) of every cable in the output of `ip -4 -o addr show`."""
    found = []
    for m in PC_ADDR.finditer(ip_output):
        x, y = int(m[2]), int(m[3])
        pair = (f"10.55.{x}.{y - 1}", m[1])
        if x <= 255 and y % 4 == 2 and pair not in found:
            found.append(pair)
    return found


def model(address: str) -> str:
    """ga36, r36s... or "" (the access by the cable may be off in the console's settings)."""
    try:
        r = subprocess.run([*SSH, f"root@{address}", "cat /etc/lume/board"], stdin=subprocess.DEVNULL,
                           capture_output=True, text=True, timeout=IDENTIFY_TIMEOUT)
    except (OSError, subprocess.TimeoutExpired):
        return ""
    return r.stdout.strip().lower() if r.returncode == 0 else ""


def consoles() -> list[Console]:
    try:
        out = subprocess.run(["ip", "-4", "-o", "addr", "show"], capture_output=True, text=True, timeout=5).stdout
    except (OSError, subprocess.TimeoutExpired):
        out = ""
    return [Console(console, pc, model(console)) for console, pc in addresses(out)]
