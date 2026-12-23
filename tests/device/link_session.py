#!/usr/bin/env python3
"""The session of lume-link between two consoles, nobody at them (lume-link 2.5, 3.3, part of 9.4).

Both consoles stay on the PC's cables and the PC relays the session (`lume link-proxy`). The
invitations are pressed in the launcher with scripted buttons, with the test game of
link_love.py. The scenarios, in this order:

    version   the PC speaks another protocol version to each console, older and newer: no session,
              and the launcher shows by itself which console needs an update
    refused   an invitation refused: both back in session, the reason on the inviting console
    accepted  an invitation accepted: the match starts on both
    menu      the Lume menu of one console open for --menu-seconds: the match goes on
    drop      the proxy stops answering without closing anything, as a cable pulled out: both
              consoles know within 5 s and each game goes on alone

Each scenario also checks the `link` events of the events.log of both consoles.

    uv run python tests/device/link_session.py --center r36s --shots cache/tmp/link-session
"""
from __future__ import annotations

import argparse
import json
import re
import signal
import socket
import subprocess
import sys
import time
from pathlib import Path

sys.path.insert(0, str(Path(__file__).resolve().parent))

import link_love  # noqa: E402
import link_match  # noqa: E402
from link_love_invite import SESSION_PORT, SETTLE_MS, InviteConsole, invite_sequence  # noqa: E402

DROP_LIMIT = 5.0      # seconds until the notice (spec: the match falls)
EVENTS_WAIT = 10
PENDING = "/run/lume/logs/events.pending"   # the events not yet on the card
OLDER, NEWER = 0, 2   # protocol versions of the fake console; the consoles speak 1


def hello_line(version: int) -> bytes:
    """The first line of a console that speaks another version of the protocol."""
    return (json.dumps({"v": version, "from": 0, "type": "hello", "name": "Lume TEST", "model": "test",
                        "build": "test-build", "arch": "aarch64"}) + "\n").encode()


def missing(events: list[str], wanted: list[str]) -> list[str]:
    """The patterns of `wanted` that no `link` line of events.log has."""
    lines = [s for s in events if re.search(r"\blink\b", s)]
    return [w for w in wanted if not any(re.search(w, s) for s in lines)]


def meet_center(address: str, version: int) -> bytes:
    """Join a centre as a console of another version; its first line."""
    with socket.create_connection((address, SESSION_PORT), timeout=10) as s:
        s.sendall(hello_line(version))
        return s.makefile("rb").readline()


def meet_member(address: str, version: int) -> bytes:
    """Be the centre of another version for one member that calls; its first line."""
    with socket.create_server((address, SESSION_PORT)) as server:
        server.settimeout(20)
        s, _ = server.accept()
        with s:
            s.settimeout(10)
            line = s.makefile("rb").readline()
            s.sendall(hello_line(version))
            time.sleep(1)
            return line


class SessionConsole(InviteConsole):
    """Events are read from the card and from the batch in RAM: logd moves the batch to the end
    of the card's file now and then, so the lines of both keep their order and their count."""

    def _event_lines(self) -> list[str]:
        return self.sh(f"cat {link_match.EVENTS} {PENDING} 2>/dev/null || true").splitlines()

    def mark_events(self) -> None:
        self.events_mark = len(self._event_lines())

    def events(self) -> list[str]:
        lines = self._event_lines()
        return lines[self.events_mark:] if len(lines) >= self.events_mark else lines

    def paddles(self) -> str:
        return self.result().get("paddles", "")


class Session:
    def __init__(self, args: argparse.Namespace):
        from lume_link_proxy import lume, make_plan

        self.args = args
        self.game = link_love.GAMES["linkpong"]
        plan = make_plan(args.center, lume.consoles(), [SESSION_PORT])
        if len(plan.members) != 1:
            raise SystemExit("this test takes two consoles")
        self.pc_address = plan.members[0].pc_address
        self.ends = [plan.centre, plan.members[0]]
        self.consoles: list[SessionConsole] = []
        self.proxy: subprocess.Popen | None = None
        self.failed = 0

    def check(self, what: str, ok: bool, detail: str = "") -> bool:
        self.failed += not ok
        print(f"{'PASS' if ok else 'FAIL'} {what}{': ' + detail if detail else ''}", flush=True)
        return ok

    def check_events(self, c: SessionConsole, what: str, wanted: list[str]) -> None:
        link_match.wait(lambda: not missing(c.events(), wanted), EVENTS_WAIT)
        gone = missing(c.events(), wanted)
        self.check(f"{c.name}: the events of {what}", not gone, f"missing {gone}" if gone else "")

    def open(self) -> None:
        data = link_love.build(self.game)
        for end in self.ends:
            c = SessionConsole(end.address, end.model.upper(), self.game, data)
            c.model = end.model
            self.consoles.append(c)
        self.center, self.member = self.consoles
        for c in self.consoles:
            c.sh(f"rm -f {self.game.conf} {self.game.result}")
            reason = c.go_home()
            if reason:
                raise SystemExit(f"{c.name}: {reason}")

    def close(self) -> None:
        self.stop_proxy()
        for c in self.consoles:
            if c.in_game():
                c.close()
                link_match.wait(lambda c=c: not c.in_game(), 15)
            c.stop_link()
            c.clean()

    def stop_proxy(self) -> None:
        if self.proxy:
            self.proxy.send_signal(signal.SIGCONT)   # stopped by the drop scenario
            self.proxy.terminate()
            self.proxy.communicate(timeout=10)
            self.proxy = None

    def version(self) -> None:
        for v in (OLDER, NEWER):
            for c, center in ((self.center, True), (self.member, False)):
                kind = "older" if v < 1 else "newer"
                c.mark_events()
                c.start_link(center, c.host if center else self.pc_address)
                try:
                    if center:
                        link_match.wait(lambda c=c: c.phase() == "search", 10)
                        answer = meet_center(c.host, v)
                    else:
                        answer = meet_member(self.pc_address, v)
                    self.check(f"{c.name}: tells an {kind} console its own version",
                               b'"type":"hello"' in answer and b'"v":1' in answer)
                    self.check(f"{c.name}: no session with an {kind} console", c.wait_phase("version", 5),
                               c.phase())
                    who = "the other console" if v < 1 else "this console"
                    self.check_events(c, f"an {kind} console", [
                        f"version: .*speaks protocol {v}, this one 1; no session",
                        f"guidance: .*speaks protocol {v}, this one 1: {who} needs an update"])
                    c.shot(self.args.shots, f"version-{kind}")
                except OSError as e:
                    self.check(f"{c.name}: the PC as an {kind} console", False, str(e))
                finally:
                    c.stop_link()
                    link_match.wait(lambda c=c: c.phase() == "none", 5)
                    c.keys("b")
                    time.sleep(1)

    def join(self) -> bool:
        self.proxy = subprocess.Popen(
            [sys.executable, "-m", "lume_link_proxy.cli", "--center", self.center.host, "--port", str(SESSION_PORT),
             "--port", str(link_match.PORT)], stdout=subprocess.DEVNULL, stderr=subprocess.DEVNULL)
        for c in self.consoles:
            c.mark_events()
        self.center.start_link(True, self.center.host)
        self.member.start_link(False, self.pc_address)
        ok = [self.check(f"{c.name}: finds the other console", c.wait_phase("session", 20), c.phase())
              for c in self.consoles]
        self.check_events(self.center, "the session", [r"member 2 joined: "])
        self.check_events(self.member, "the session", [r"joined the session as member 2"])
        return all(ok)

    def invite(self) -> bool:
        from lume_tool.dev_game import grid_moves

        for c in self.consoles:
            c.mark_events()
        self.center.focus_love()
        self.center.keys(invite_sequence(grid_moves(self.center.pos)) + ",a")
        ok = self.check(f"{self.member.name}: the invitation arrives", self.member.wait_phase("invite", 10),
                        self.member.phase())
        time.sleep(1)
        return ok

    def refused(self) -> bool:
        if not self.invite():
            return False
        self.member.shot(self.args.shots, "invitation")
        self.member.keys("a")        # the focus is on Refuse
        ok = True
        for c in self.consoles:
            ok &= self.check(f"{c.name}: back in session, refused",
                             c.wait_phase("session", 10) and c.state().get("reason") == "refused",
                             f"phase {c.phase()}, reason {c.state().get('reason')}")
            self.check(f"{c.name}: no game opened", not c.in_game())
        self.center.shot(self.args.shots, "refused")
        self.check_events(self.center, "the refusal", [r"from this console to members 2", r"refused by member 2: refused"])
        self.check_events(self.member, "the refusal", [r"invite \d+ from member 1", r"invite \d+: refused here"])
        self.center.keys("a")        # OK closes the sheet
        return ok

    def accepted(self) -> bool:
        if not self.invite():
            return False
        self.member.keys(f"up,wait:{SETTLE_MS},a")
        ok = all([self.check(f"{c.name}: the match starts", c.wait_phase("match", 40), c.phase())
                  for c in self.consoles])
        for c in self.consoles:
            self.check_events(c, "the match", [r"match \d+ started: "])
        return ok

    def paddle_moves(self, c: SessionConsole) -> bool:
        """Hold a direction on one console: does its own paddle (the left one) move?"""
        before = c.paddles()
        where = int(before.split(":")[0]) if before[:1].isdigit() else 0
        c.keys("k:down" if where < 200 else "k:up", hold_ms=700)  # the kernel pad: what the menu captures
        time.sleep(1.5)      # the game writes its result every second
        return c.paddles().split(":")[0] != before.split(":")[0]

    def menu(self) -> None:
        c = self.center
        self.check(f"{c.name}: the buttons move the paddle", self.paddle_moves(c), c.paddles())
        c.keys("k:fn")
        time.sleep(1)
        c.shot(self.args.shots, "menu")
        captured = not self.paddle_moves(c)
        # a LÖVE match has no menu drawn (the game may not stop): the buttons stay with the game
        self.check(f"{c.name}: the buttons stay with the game after a Fn tap", not captured,
                   c.paddles())
        time.sleep(self.args.menu_seconds)
        for o in self.consoles:
            self.check(f"{o.name}: in the match {self.args.menu_seconds} s after the Fn tap",
                       o.phase() == "match" and o.in_game(), o.phase())
        c.keys("k:fn")
        time.sleep(1)
        self.check(f"{c.name}: the buttons are back after the second Fn tap", self.paddle_moves(c), c.paddles())

    def drop(self) -> None:
        for c in self.consoles:
            c.mark_events()
        assert self.proxy
        self.proxy.send_signal(signal.SIGSTOP)
        began = time.monotonic()
        seen: dict[str, float] = {}
        while len(seen) < 2 and time.monotonic() - began < 15:
            for c in self.consoles:
                if c.name not in seen and c.phase() != "match":
                    seen[c.name] = time.monotonic() - began
            time.sleep(0.1)
        for c in self.consoles:
            t = seen.get(c.name)
            self.check(f"{c.name}: knows of the drop within {DROP_LIMIT:.0f} s", t is not None and t <= DROP_LIMIT,
                       f"{t:.1f} s, phase {c.phase()}" if t is not None else f"phase {c.phase()}")
            c.shot(self.args.shots, "drop")
        time.sleep(5)
        for c in self.consoles:
            self.check(f"{c.name}: its game goes on alone", c.in_game())
        self.check_events(self.center, "the drop", [r"member 2 left: no answer in \d+ ms", r"match \d+ ended: link_lost"])
        self.check_events(self.member, "the drop", [r"center lost during the match: no answer in \d+ ms"])


def run(args: argparse.Namespace) -> int:
    s = Session(args)
    try:
        s.open()
        if "version" in args.only:
            s.version()
        if {"refused", "accepted"} & set(args.only) and s.join():
            if "refused" in args.only:
                s.refused()
            if "accepted" in args.only and s.accepted():
                time.sleep(5)
                s.menu()
                s.drop()
    finally:
        s.close()
    print(f"{s.failed} failed")
    return 1 if s.failed else 0


def main(argv: list[str] | None = None) -> int:
    ap = argparse.ArgumentParser(description=__doc__.splitlines()[0])
    ap.add_argument("--center", default="r36s", help="the console that is the centre")
    ap.add_argument("--only", action="append", choices=("version", "refused", "accepted"),
                    help="only this part (repeatable); accepted includes the menu and the drop")
    ap.add_argument("--menu-seconds", type=int, default=30)
    ap.add_argument("--shots", type=Path, help="keep pictures of the screens in this folder")
    args = ap.parse_args(argv)
    args.only = args.only or ["version", "refused", "accepted"]
    return run(args)


if __name__ == "__main__":
    sys.exit(main())
