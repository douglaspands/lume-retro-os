#!/usr/bin/env python3
"""A LÖVE match opened by the launcher's invitation on two consoles (lume-link 13.2).

The whole product path, with nobody at the consoles: a real `lume-link` session through the PC
(the centre's development mode, D14, and `lume link-proxy` relaying the session and the match),
"Play with another console" pressed in the launcher of the inviting console, Accept pressed on
the other one, and lume-run telling the game its role, server and name in the environment. No
file in /tmp tells the game anything.

Checks: both in session, the invitation shown on the other console, the match started, the
environment of the game on each console, and with Link Pong both playing with no hash that
differs and buttons that move the paddle (Lume Tennis: that move the player of each console, on
both); the game of the centre closed ends the match on both.

The test game is copied to roms/love for the run and removed at the end, as in link_love.py.

    uv run python tests/device/link_love_invite.py --center r36s --seconds 30 --shots cache/tmp/love-invite
"""
from __future__ import annotations

import argparse
import json
import subprocess
import sys
import time
from pathlib import Path

sys.path.insert(0, str(Path(__file__).resolve().parent))

import link_love  # noqa: E402
import link_match  # noqa: E402

SESSION_PORT = 55430
LINK_DIR = "/run/lume/link"
PIDFILE = "/run/lume-test-link.pid"
LINK_LOG = "/run/lume-test-link.log"
ENV_CMD = ("for p in /proc/[0-9]*; do tr '\\0' '\\n' < $p/environ 2>/dev/null | grep '^LUME_LINK_'; "
           "done | sort -u || true")
SETTLE_MS = 600
PADDLE_START = 208      # Link Pong's paddles in the middle: (480 - 64) / 2
# Lume Tennis: cm to each player's own right, waiting for the first serve (centre, member)
ACROSS_START = (120, 275)
PLAY_KEYS = {"tennis": "right"}     # held on both consoles in the middle of the play; the others: down


def parse_state(text: str) -> dict:
    """The state of lume-link ({} when there is none or it is cut)."""
    try:
        st = json.loads(text)
    except ValueError:
        return {}
    return st if isinstance(st, dict) else {}


def parse_env(text: str) -> dict[str, str]:
    return dict(s.split("=", 1) for s in text.splitlines() if s.startswith("LUME_LINK_") and "=" in s)


def expected_env(role: str, server: str, model: str) -> dict[str, str]:
    """What lume-run must tell the game (docs/LUME-LINK.md, "Partida de jogos LÖVE")."""
    return {"LUME_LINK_ROLE": role, "LUME_LINK_SERVER": server, "LUME_LINK_NAME": model.upper()}


def link_command(center: bool, address: str, model: str) -> str:
    """The console command that starts lume-link in the background, its pid in PIDFILE."""
    role = (f"center --listen {address} --search-ms 0" if center else f"member --center {address} --search-ms 0")
    return (f"start-stop-daemon -S -b -m -p {PIDFILE} -x /bin/sh -- "
            f"-c 'exec /usr/bin/lume-link {role} --model {model} > {LINK_LOG} 2>&1'")


def invite_sequence(moves: list[str]) -> str:
    """From the Dock on the system: the grid, the game, its menu, the line after Start."""
    return ",".join([f"wait:{SETTLE_MS}", "a", f"wait:{SETTLE_MS}", *moves, "a", f"wait:{SETTLE_MS}",
                     "down", f"wait:{SETTLE_MS}"])


def judge_play(results: dict[str, dict[str, str]], seconds: int) -> list[tuple[str, bool, str]]:
    """Link Pong while both still play."""
    out = []
    for name, r in results.items():
        out.append((f"{name}: playing with the other console", r.get("peer") == "playing",
                    f"role {r.get('role', '?')}, peer {r.get('peer', 'no result')}, {r.get('frames', '?')} frames"))
        hashes, desync = int(r.get("hashes", "0")), int(r.get("desync", "0"))
        out.append((f"{name}: no desync, a check every second", desync == 0 and hashes >= seconds - 3,
                    f"{hashes} checks, {desync} differed"))
        # Down was held on both: each console sees its own paddle and the other's lower
        paddles = [int(p) for p in r.get("paddles", "").split(":") if p.isdigit()]
        out.append((f"{name}: both paddles moved with the buttons",
                    len(paddles) == 2 and all(p > PADDLE_START for p in paddles),
                    f"paddles at {r.get('paddles', '?')}, from {PADDLE_START}"))
    return out


def judge_tennis_play(results: dict[str, dict[str, str]], seconds: int) -> list[tuple[str, bool, str]]:
    """Lume Tennis while both still play. Nobody tosses the ball, so both players stay where Right,
    held on each console, left them: each result shows the button of both consoles."""
    out = []
    for name, r in results.items():
        out.append((f"{name}: playing with the other console", r.get("peer") == "playing",
                    f"role {r.get('role', '?')}, peer {r.get('peer', 'no result')}, {r.get('frames', '?')} frames"))
        hashes = int(r.get("hashes", "0"))
        out.append((f"{name}: no desync, a check every second", r.get("desync") == "0" and hashes >= seconds - 3,
                    f"{hashes} checks, {r.get('desync', '?')} differed"))
        try:
            across = [int(p) for p in r.get("across", "").split(":")]
        except ValueError:
            across = []
        for i, who in enumerate(("centre", "member")):
            out.append((f"{name}: the button of the {who} moved its player",
                        len(across) == 2 and across[i] > ACROSS_START[i],
                        f"{r.get('across', '?')} cm to the right, from {ACROSS_START[0]}:{ACROSS_START[1]}"))
    return out


class InviteConsole(link_love.LoveConsole):
    model = ""

    def state(self) -> dict:
        return parse_state(self.sh(f"cat {LINK_DIR}/state 2>/dev/null || true"))

    def phase(self) -> str:
        return self.state().get("phase", "none")

    def wait_phase(self, phase: str, seconds: float) -> bool:
        return link_match.wait(lambda: self.phase() == phase, seconds)

    def keys(self, sequence: str, hold_ms: int | None = None) -> None:
        hold = ["--hold", str(hold_ms)] if hold_ms else []
        subprocess.run(["uv", "run", "lume", "dev", "--host", self.host, "keys", *hold, sequence],
                       check=True, capture_output=True)

    def shot(self, folder: Path | None, what: str) -> None:
        if folder:
            folder.mkdir(parents=True, exist_ok=True)
            subprocess.run(["uv", "run", "lume", "dev", "--host", self.host, "shot",
                            str(folder / f"{self.name.lower()}-{what}.png")], capture_output=True)

    def start_link(self, center: bool, address: str) -> None:
        if self.phase() != "none":
            raise SystemExit(f"{self.name}: a lume-link session is already running: nothing was done")
        self.sh(link_command(center, address, self.model))

    def stop_link(self) -> None:
        self.sh(f"[ ! -f {PIDFILE} ] || {{ kill $(cat {PIDFILE}) 2>/dev/null ; rm -f {PIDFILE} {LINK_LOG} ; }}")

    def focus_love(self) -> None:
        from lume_tool.dev_game import GameDriver

        if not GameDriver(self.sh, self.keys).ui_focus("love"):
            raise SystemExit(f"{self.name}: this image has no launcher service to focus a system")


def run(args: argparse.Namespace) -> int:
    from lume_link_proxy import lume, make_plan
    from lume_tool.dev_game import grid_moves

    game = link_love.GAMES[args.game]
    plan = make_plan(args.center, lume.consoles(), [SESSION_PORT])
    if len(plan.members) != 1:
        raise SystemExit("this test takes two consoles")
    data = link_love.build(game)
    consoles: list[InviteConsole] = []
    failed = 0
    proxy = None

    def check(what: str, ok: bool, detail: str = "") -> bool:
        nonlocal failed
        failed += not ok
        print(f"{'PASS' if ok else 'FAIL'} {what}{': ' + detail if detail else ''}", flush=True)
        return ok

    try:
        pair = []
        for end in (plan.centre, plan.members[0]):
            c = InviteConsole(end.address, end.model.upper(), game, data)
            c.model = end.model
            consoles.append(c)
            pair.append(c)
        center, member = pair
        for c in consoles:
            c.sh(f"rm -f {game.conf} {game.result}")
            reason = c.go_home()
            if not check(f"{c.name}: on the launcher home", not reason, reason):
                return 1
        ports = ["--port", str(SESSION_PORT), "--udp" if game.udp else "--port", str(link_match.PORT)]
        proxy = subprocess.Popen([sys.executable, "-m", "lume_link_proxy.cli", "--center", center.host, *ports],
                                 stdout=subprocess.PIPE, stderr=subprocess.STDOUT, text=True)
        center.start_link(True, center.host)
        member.start_link(False, plan.members[0].pc_address)
        for c in consoles:
            if not check(f"{c.name}: in session", c.wait_phase("session", 20), c.phase()):
                return 1

        host, guest = (member, center) if args.member_invites else (center, member)
        host.focus_love()
        host.keys(invite_sequence(grid_moves(host.pos)))
        host.shot(args.shots, "menu")
        host.keys("a")
        if not check(f"{guest.name}: the invitation of the {host.name} arrives", guest.wait_phase("invite", 10),
                     guest.phase()):
            return 1
        time.sleep(1)
        guest.shot(args.shots, "invitation")
        guest.keys(f"up,wait:{SETTLE_MS},a")       # the focus is on Refuse, Accept above it
        for c in consoles:
            if not check(f"{c.name}: the match starts", c.wait_phase("match", 40), c.phase()):
                return 1
        time.sleep(3)
        servers = {center.name: ("center", center.host), member.name: ("member", plan.members[0].pc_address)}
        for c in consoles:
            role, ip = servers[c.name]
            env = parse_env(c.sh(ENV_CMD))
            check(f"{c.name}: the game has the match in its environment",
                  env == expected_env(role, f"{ip}:{link_match.PORT}", c.model), str(env))
            conf = c.sh(f"[ -e {game.conf} ] && echo yes || true").strip()
            check(f"{c.name}: no match file in /tmp", not conf)

        time.sleep(args.seconds / 2)
        for c in consoles:
            c.shot(args.shots, "start")
        for c in consoles:
            c.keys(PLAY_KEYS.get(game.key, "down"), hold_ms=500)
        time.sleep(args.seconds / 2)
        results = {c.name: c.result() for c in consoles}
        for c in consoles:
            c.shot(args.shots, "match")
            print(f"  {c.name}: {' '.join(f'{k}={v}' for k, v in results[c.name].items())}")
        judges = {"linkpong": judge_play, "tennis": judge_tennis_play}
        if game.key in judges:
            for what, ok, detail in judges[game.key](results, args.seconds):
                check(what, ok, detail)

        center.close()
        check(f"{center.name}: the game closed", link_match.wait(lambda: not center.in_game(), 15))
        for c in consoles:
            ended = c.wait_phase("session", 10)
            check(f"{c.name}: the match ended, still in session", ended and c.state().get("reason") == "quit",
                  f"phase {c.phase()}, reason {c.state().get('reason')}")
        check(f"{member.name}: its game goes on", member.in_game())
        return 1 if failed else 0
    finally:
        for c in consoles:
            if c.in_game():
                c.close()
                link_match.wait(lambda c=c: not c.in_game(), 15)
            c.stop_link()
            c.clean()
        if proxy:
            proxy.terminate()
            out = proxy.communicate(timeout=10)[0]
            print("\n".join("  proxy: " + s for s in out.splitlines() if s.strip()))


def main(argv: list[str] | None = None) -> int:
    ap = argparse.ArgumentParser(description=__doc__.splitlines()[0])
    ap.add_argument("--game", choices=sorted(link_love.GAMES), default="linkpong")
    ap.add_argument("--center", default="r36s", help="the console that hosts the match")
    ap.add_argument("--member-invites", action="store_true", help="the member sends the invitation")
    ap.add_argument("--seconds", type=int, default=30, help="seconds of play before the reading")
    ap.add_argument("--shots", type=Path, help="keep pictures of the screens in this folder")
    return run(ap.parse_args(argv))


if __name__ == "__main__":
    sys.exit(main())
