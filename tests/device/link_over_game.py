#!/usr/bin/env python3
"""An invitation that reaches a console with another game open (lume-link 5.10), on two consoles.

A real `lume-link` session through the PC, as in link_love_invite.py. The guest has a game open
that has nothing to do with the invitation; the host invites from its launcher or from the Lume
menu of its own running game. Two rounds:

- refused: the guest answers Decline: its game goes on, the same process and running, and the
  host is told and stays where it was (its game too, when it called from one);
- accepted: the guest answers Accept and presses nothing else: its game closes, the invited one
  opens and the match starts on both, with the performance mode of a match on both.

The games are named by a text of their file names, as in link_match.py; no name is printed.

    uv run python tests/device/link_over_game.py --system gba --game TEXT \\
        --guest-system snes --guest-game TEXT --call-from menu
"""
from __future__ import annotations

import argparse
import subprocess
import sys
import time
from pathlib import Path

sys.path.insert(0, str(Path(__file__).resolve().parent))

import link_match  # noqa: E402
from link_love_invite import SESSION_PORT, SETTLE_MS, InviteConsole, invite_sequence  # noqa: E402

ROUNDS = ("refused", "accepted")
# rows above "Call another console" in the Lume menu: End and Reset of RetroArch, End of the others
ROWS_ABOVE = {"love": 1}
NATIVE = {"love": "love"}       # the program of a game that is not RetroArch's
GAME_SETTLE_S = 6               # a game opened just now: its first frames


def menu_call_sequence(system: str) -> str:
    """The Lume menu of the open game and its line of the call. The buttons go to the kernel's
    pad (`k:`): the open menu captures that one."""
    # the menu opens on its last row used and stops at its ends: from the top, always
    return ",".join(["k:fn", f"wait:{SETTLE_MS * 2}", "k:up*8", f"wait:{SETTLE_MS}", *["k:down", f"wait:{SETTLE_MS}"] * ROWS_ABOVE.get(system, 2)])


def answer_sequence(accept: bool) -> str:
    """The question opens on Decline, Accept above it."""
    return f"k:up,wait:{SETTLE_MS},k:a" if accept else "k:a"


def process_state(stat: str) -> str:
    """The state letter of /proc/<pid>/stat ("" without one); the name may hold spaces."""
    return stat.rpartition(")")[2].split()[0] if ")" in stat else ""


class GameConsole(InviteConsole):
    """A console with a game of its card, whatever runs it."""

    def __init__(self, host: str, model: str, system: str, text: str):
        link_match.Console.__init__(self, host, model.upper(), system, text)
        self.model = model

    def pid(self, system: str | None = None) -> str:
        out = self.sh(f"pidof {NATIVE.get(system or self.system, 'retroarch')} || true").split()
        return out[0] if out else ""

    def runs(self, pid: str) -> bool:
        """The process lives and is not stopped (the open menu stops a game)."""
        state = process_state(self.sh(f"cat /proc/{pid}/stat 2>/dev/null || true")) if pid else ""
        return state not in ("", "T", "Z")


def run(args: argparse.Namespace) -> int:
    from lume_link_proxy import lume, make_plan
    from lume_tool.dev_game import GameDriver, grid_moves

    plan = make_plan(args.center, lume.consoles(), [SESSION_PORT])
    if len(plan.members) != 1:
        raise SystemExit("this test takes two consoles")
    ends = [plan.centre, plan.members[0]]
    host_end, guest_end = reversed(ends) if args.member_invites else ends
    host = GameConsole(host_end.address, host_end.model, args.system, args.game)
    guest = GameConsole(guest_end.address, guest_end.model, args.guest_system, args.guest_game)
    center, member = (guest, host) if args.member_invites else (host, guest)
    both = (host, guest)
    failed = 0
    proxy = None

    def check(what: str, ok: bool, detail: str = "") -> bool:
        nonlocal failed
        failed += not ok
        print(f"{'PASS' if ok else 'FAIL'} {what}{': ' + detail if detail else ''}", flush=True)
        return ok

    def call() -> None:
        if args.call_from == "menu":
            host.keys(menu_call_sequence(args.system))
            host.shot(args.shots, "menu")
            host.keys("k:a")
        else:
            if not GameDriver(host.sh, host.keys).ui_focus(args.system):
                raise SystemExit(f"{host.name}: this image has no launcher service to focus a system")
            host.keys(invite_sequence(grid_moves(host.pos)))
            host.shot(args.shots, "menu")
            host.keys("a")

    def refused(old: str, mine: str) -> None:
        guest.keys(answer_sequence(False))
        for c in both:
            ended = c.wait_phase("session", 10)
            check(f"{c.name}: back in session, refused", ended and c.state().get("reason") == "refused",
                  f"phase {c.phase()}, reason {c.state().get('reason')}")
        time.sleep(2)
        check(f"{guest.name}: its game goes on", guest.pid() == old and guest.runs(old))
        host.shot(args.shots, "refused")
        host.keys("k:a" if args.call_from == "menu" else "a")      # OK, where the sheet opens
        time.sleep(2)
        if args.call_from == "menu":
            check(f"{host.name}: its game goes on", host.pid() == mine and host.runs(mine))
        else:
            check(f"{host.name}: still in the launcher", not host.in_game())

    def accepted(old: str) -> None:
        began = time.monotonic()
        guest.keys(answer_sequence(True))
        for c in both:
            check(f"{c.name}: the match starts", c.wait_phase("match", 60), c.phase())
        print(f"  {time.monotonic() - began:.0f} s from Accept to the match on both")
        time.sleep(5)
        new = guest.pid(args.system)
        check(f"{guest.name}: its game closed and the invited one is open", bool(new) and new != old and guest.runs(new))
        check(f"{host.name}: out of the waiting sheet, its game running", host.runs(host.pid()))
        for c in both:
            check(f"{c.name}: the performance mode of a match", link_match.wait(c.power_match_on, 10))
        time.sleep(args.seconds)
        for c in both:
            c.shot(args.shots, "match")
            check(f"{c.name}: still in the match {args.seconds} s later", c.phase() == "match" and c.in_game(), c.phase())

    try:
        for c in both:
            reason = c.go_home()
            if not check(f"{c.name}: on the launcher home", not reason, reason):
                return 1
        ports = ["--port", str(SESSION_PORT), "--port", str(args.match_port)]
        proxy = subprocess.Popen([sys.executable, "-m", "lume_link_proxy.cli", "--center", center.host, *ports],
                                 stdout=subprocess.DEVNULL, stderr=subprocess.DEVNULL)
        center.start_link(True, center.host)
        member.start_link(False, plan.members[0].pc_address)
        for c in both:
            if not check(f"{c.name}: in session", c.wait_phase("session", 20), c.phase()):
                return 1
        opening = (guest, host) if args.call_from == "menu" else (guest,)
        for c in opening:
            if not check(f"{c.name}: a game open", c.open(), c.last_error):
                return 1
        time.sleep(GAME_SETTLE_S)
        for what in args.only:
            old, mine = guest.pid(), host.pid()
            call()
            if not check(f"{guest.name}: the invitation arrives over its game", guest.wait_phase("invite", 10),
                         guest.phase()):
                return 1
            time.sleep(2)
            check(f"{guest.name}: its game waits", guest.pid() == old)
            guest.shot(args.shots, f"question-{what}")
            if what == "refused":
                refused(old, mine)
            else:
                accepted(old)
        return 1 if failed else 0
    finally:
        for c in both:
            try:
                if c.in_game():
                    c.close()
                    link_match.wait(lambda c=c: not c.in_game(), 15)
                c.stop_link()
            except (Exception, SystemExit) as e:
                print(f"FAIL {c.name}: not left as it was: {e}", flush=True)
        if proxy:
            proxy.terminate()
            proxy.wait(timeout=10)
        print(f"{failed} failed")


def main(argv: list[str] | None = None) -> int:
    ap = argparse.ArgumentParser(description=__doc__.splitlines()[0])
    ap.add_argument("--system", required=True, help="the system of the invited game")
    ap.add_argument("--game", required=True, help="text in the file name of the invited game")
    ap.add_argument("--guest-system", required=True, help="the system of the game open on the guest")
    ap.add_argument("--guest-game", required=True, help="text in the file name of that game")
    ap.add_argument("--call-from", choices=("launcher", "menu"), default="launcher")
    ap.add_argument("--center", default="r36s")
    ap.add_argument("--member-invites", action="store_true", help="the member sends the invitation")
    ap.add_argument("--match-port", type=int, default=link_match.PORT, help="56400 for the cable of the GB and GBC")
    ap.add_argument("--only", action="append", choices=ROUNDS, help="only this round (repeatable)")
    ap.add_argument("--seconds", type=int, default=20, help="seconds in the match before the end")
    ap.add_argument("--shots", type=Path, help="keep pictures of the screens in this folder")
    args = ap.parse_args(argv)
    args.only = args.only or list(ROUNDS)
    return run(args)


if __name__ == "__main__":
    sys.exit(main())
