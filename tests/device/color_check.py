#!/usr/bin/env python3
"""Device check of the screen colours (launcher-adjustments 23.5, D14): the chosen look stays.

Writes the look "film" (all three adjustments) in the settings of the card, reboots and reads what the
display output holds: in the launcher, in a game of each program (RetroArch, PSP, N64, LÖVE), with the
Lume menu open over it and back in the launcher it must be the same. In the first game it also compares
the speed with the look and with the output cleared. In the end the settings come back and another
reboot leaves the console as it was, with nothing on the output when the look was the factory one.

No game is named: they are positions in the launcher's list. Nothing else changes on the card but the
game lists, which are put back.

    .venv/bin/python tests/device/color_check.py --console r36s [--systems snes psp n64 love]
"""
from __future__ import annotations

import argparse
import subprocess
import sys
import time
from pathlib import Path

sys.path.insert(0, str(Path(__file__).resolve().parent))
import screen_color  # noqa: E402
from msx_check import HOSTS, RUN_S, Check  # noqa: E402

SETTINGS = "/storage/system/lume/settings.toml"
LOOK = "film"
PROGRAM = {"psp": "PPSSPPSDL", "love": "love"}      # what runs a game that is not RetroArch's
CLEAR = "none none"


def with_look(settings: str, look: str) -> str:
    """The settings with this look; an earlier choice of colours is taken out."""
    lines = [line for line in settings.splitlines() if not line.replace(" ", "").startswith("color=")]
    return "\n".join([f'color = "{look}"', *lines]) + "\n"


def output(shown: str) -> tuple[str, str]:
    """(matrix, table) of what screen_color shows."""
    got = screen_color.parse(shown)
    return got.get("ctm", "?"), got.get("lut", "?")


def is_clear(state: tuple[str, str]) -> bool:
    return state[0] == "none" and state[1] in ("none", "unsupported")


class ColorCheck(Check):
    def __init__(self, console: str, host: str, systems: list[str]):
        self.systems = tuple(systems)
        super().__init__(console, host, None)
        machine = self.sh("uname -m").strip()
        from lume_tool.paths import REPO_ROOT

        self.tool = screen_color.build(machine, REPO_ROOT / "cache/tmp/screen_color")
        self.settings = self.read(SETTINGS)
        self.want: tuple[str, str] | None = None

    def read(self, path: str) -> bytes:
        return subprocess.run(self.dev.ssh_argv(self.host, f"cat {path}"), capture_output=True, check=True).stdout

    def write(self, path: str, data: bytes) -> None:
        subprocess.run(self.dev.ssh_argv(self.host, f"cat > {path}.new && mv {path}.new {path} && sync"),
                       input=data, check=True)

    def tool_run(self, command: str) -> str:
        return self.sh(f"{screen_color.REMOTE} {command}")

    def reboot(self) -> bool:
        before = self.sh("cat /proc/sys/kernel/random/boot_id").strip()
        self.sh("(sleep 1; reboot) >/dev/null 2>&1 &")
        end = time.monotonic() + 150
        while time.monotonic() < end:
            time.sleep(4)
            try:
                if self.sh("cat /proc/sys/kernel/random/boot_id").strip() not in ("", before):
                    self.driver.wait_ready()
                    self.write(screen_color.REMOTE, self.tool.read_bytes())
                    self.sh(f"chmod 755 {screen_color.REMOTE}")
                    return True
            except Exception:  # still down, or the launcher not ready yet
                continue
        return False

    def holds(self, where: str) -> None:
        now = output(self.tool_run("show"))
        self.result(f"the look in {where}", now == self.want, "" if now == self.want else f"{now}")

    def alive(self, system: str) -> bool:
        return bool(self.sh(f"pidof {PROGRAM.get(system, 'retroarch')} || true").strip())

    def speed(self) -> float | None:
        began = self.log.uptime()
        time.sleep(RUN_S)
        return self.log.alone_speed(began)[0]

    def game(self, system: str, first: bool) -> None:
        self.log.mark_log()
        self.driver.open(system, 1)
        if not self.result(f"{system}: a game opens", self.until(lambda: self.alive(system), 40)):
            return
        time.sleep(8)
        self.holds(f"{system}: the game")
        if first:
            look = self.speed()
            self.tool_run(f"set {CLEAR}")
            clear = self.speed()
            self.tool_run(f"set {self.want[0]} {self.lut_arg}")
            self.result("same speed with and without the look", bool(look and clear) and abs(look - clear) <= 0.4,
                        f"{look} and {clear} fps")
        self.keys("k:fn,wait:1500")
        self.holds(f"{system}: the Lume menu over it")
        self.keys("k:b,wait:800")
        self.driver.close()
        self.result(f"{system}: closes", self.until(lambda: not self.alive(system), 20))
        self.driver.wait_ready()
        self.holds(f"{system}: back in the launcher")

    def run(self) -> None:
        self.write(SETTINGS, with_look(self.settings.decode(), LOOK).encode())
        if not self.result("the console comes back", self.reboot()):
            return
        self.want = output(self.tool_run("show"))
        self.result("the look after the boot", self.want[0] not in ("none", "?", "unsupported") or not is_clear(self.want),
                    f"matrix {self.want[0] != 'none'}, table {self.want[1] not in ('none', 'unsupported')}")
        gain = [(1.0, 0.0)] * 3 if self.want[1] in ("none", "unsupported") else None
        self.lut_arg = "none" if gain else self.film_table()
        for n, system in enumerate(self.systems):
            self.game(system, n == 0)

    def film_table(self) -> str:
        """The table of the look, from the numbers of lume-core (colors.rs), to put it back after the
        measure without it; only the next check of the output would tell a difference."""
        contrast, warm = 1.0 + 2 * 0.03, 5
        gains = (1.0, 1.0 - warm * 0.012, 1.0 - warm * 0.04)
        return ",".join(f"{contrast * g:.8f}" for g in gains) + "," + ",".join(
            f"{0.5 * (1 - contrast) * g:.8f}" for g in gains)

    def back(self) -> None:
        self.write(SETTINGS, self.settings)
        self.lists_back()
        self.result("the console comes back as it was", self.reboot())
        if not any(line.replace(" ", "").startswith("color=") for line in self.settings.decode().splitlines()):
            self.result("the factory look writes nothing", is_clear(output(self.tool_run("show"))))


def main(argv: list[str] | None = None) -> int:
    ap = argparse.ArgumentParser(description=__doc__.splitlines()[0])
    ap.add_argument("--console", choices=tuple(HOSTS), required=True)
    ap.add_argument("--host")
    ap.add_argument("--systems", nargs="+", default=["snes", "psp", "n64", "love"])
    args = ap.parse_args(argv)
    c = ColorCheck(args.console, args.host or HOSTS[args.console], args.systems)
    if any(c.alive(s) for s in ("snes", "psp", "love")):
        raise SystemExit(f"{args.console}: a game is open: nothing was done")
    try:
        c.run()
    finally:
        c.back()
    print(f"{args.console}: {c.passed} passed, {c.failed} failed")
    return 1 if c.failed else 0


if __name__ == "__main__":
    raise SystemExit(main())
