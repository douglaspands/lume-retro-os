#!/usr/bin/env python3
"""A LÖVE match between the two consoles with the test game Link Pong (lume-link 13.1).

Link Pong (tests/device/love/linkpong) sends only the buttons of each console over one TCP
connection, in lockstep, and compares a hash of the game every second. This test packs it,
copies it to roms/love on both cards for the run, opens it on both from the launcher, with
the match in /tmp/lume-test-linkpong.conf (until lume-run gives a LÖVE game the match, 13.2),
plays by itself for --seconds through `lume link-proxy`, and reads each console's result.

Checks: the game opens on both; the two connect; both reach the last frame; no hash differs
and at least one per second of play was compared; the speed of each console (fps of the screen
and the time spent waiting for the other console). The game file, the match file and the
result go away at the end, and the index is refreshed again.

    uv run python tests/device/link_love.py --center r36s --seconds 60
"""
from __future__ import annotations

import argparse
import io
import shlex
import subprocess
import sys
import time
import zipfile
from pathlib import Path

sys.path.insert(0, str(Path(__file__).resolve().parent))

import link_match  # noqa: E402

GAME_DIR = Path(__file__).resolve().parent / "love" / "linkpong"
GAME_NAME = "lume-test-linkpong.love"
CARD_GAME = f"/roms/love/{GAME_NAME}"
CONF = "/tmp/lume-test-linkpong.conf"
RESULT = "/tmp/lume-test-linkpong.result"
PORT = link_match.PORT
INDEX_WAIT_S = 30
# the screen draws once per refresh of the panel (vsync): GA36 55.7 Hz, R36S 59.0 Hz
MIN_OF_REFRESH = 0.98
# the game's logic runs 60 frames a second on its own clock, whatever the panel
MIN_LOGIC_FPS = 59.4
MODE_CMD = "grep -m1 'mode:' /sys/kernel/debug/dri/*/state 2>/dev/null || true"


def pack(src: Path = GAME_DIR) -> bytes:
    """The .love of the game: a zip of the folder's files, main.lua at the root."""
    buf = io.BytesIO()
    with zipfile.ZipFile(buf, "w", zipfile.ZIP_DEFLATED) as z:
        for f in sorted(src.iterdir()):
            if f.is_file():
                z.write(f, f.name)
    return buf.getvalue()


def conf_text(role: str, server: str, seconds: int) -> str:
    return f"role={role}\nserver={server}\nauto=1\nseconds={seconds}\n"


def parse_result(text: str) -> dict[str, str]:
    """The key=value line the game writes every second (empty when there is none)."""
    line = next((s for s in text.splitlines() if "=" in s), "")
    return dict(p.split("=", 1) for p in line.split() if "=" in p)


def refresh_hz(mode_line: str) -> float | None:
    """The refresh of the panel from a DRM state `mode:` line: clock (kHz) / (htotal * vtotal).
    `mode: "640x480": 56 30000 640 920 960 1040 480 506 512 518 0x8 0xa` -> 55.69."""
    parts = mode_line.split('"')[-1].lstrip(" :").split() if '"' in mode_line else []
    try:
        clock, htotal, vtotal = int(parts[1]), int(parts[5]), int(parts[9])
    except (IndexError, ValueError):
        return None
    return clock * 1000 / (htotal * vtotal)


def judge(results: dict[str, dict[str, str]], seconds: int,
          refresh: dict[str, float | None] | None = None) -> list[tuple[str, bool, str]]:
    """The checks of the match from the results of both consoles (name -> key/values) and the
    refresh of each panel (None: unknown, 60 is assumed)."""
    out = []
    frames = seconds * 60
    for name, r in results.items():
        out.append((f"{name}: the match ended at frame {frames}",
                    r.get("done") == "1" and r.get("frames") == str(frames),
                    f"frames {r.get('frames', '?')}, done {r.get('done', '?')}, peer {r.get('peer', '?')}"))
        hashes, desync = int(r.get("hashes", "0")), int(r.get("desync", "0"))
        out.append((f"{name}: no desync, a check every second", desync == 0 and hashes >= seconds - 1,
                    f"{hashes} checks, {desync} differed"))
        played = float(r.get("played_s", "0") or 0)
        logic = int(r.get("frames", "0")) / played if played else 0.0
        out.append((f"{name}: the game at full speed", logic >= MIN_LOGIC_FPS,
                    f"{logic:.1f} frames a second, waited {r.get('wait_ms', '?')} ms for the other "
                    f"console in {played:.1f} s"))
        hz = (refresh or {}).get(name) or 60.0
        fps = float(r.get("fps", "0"))
        out.append((f"{name}: the screen at the panel's refresh", fps >= MIN_OF_REFRESH * hz,
                    f"{fps:.1f} fps of {hz:.1f} Hz"))
    scores = {r.get("score") for r in results.values()}
    one = next(iter(scores)) if len(scores) == 1 else None
    scored = bool(one) and any(int(n) for n in one.split(":") if n.isdigit())
    out.append(("both consoles have the same score, and points were scored", scored,
                ", ".join(sorted(s or "?" for s in scores))))
    return out


class LoveConsole(link_match.Console):
    """A console of the match: the game copied to the card for the run, opened from the launcher."""

    def __init__(self, host: str, name: str):
        self.host, self.name = host, name
        self.copied = False
        self.put_game()
        super().__init__(host, name, "love", GAME_NAME.removesuffix(".love"))

    def put_game(self) -> None:
        if self.sh(f"[ -e {CARD_GAME} ] && echo yes || true").strip():
            raise SystemExit(f"{self.name}: {CARD_GAME} is already there: nothing was done")
        r = subprocess.run(self._ssh(f"cat > {CARD_GAME} && chmod 644 {CARD_GAME} && sync"),
                           input=pack(), capture_output=True)
        if r.returncode:
            raise SystemExit(f"{self.name}: {r.stderr.decode().strip()}")
        self.copied = True
        self.refresh_index()

    def refresh_index(self) -> None:
        self.sh("rc-service lume-index restart >/dev/null 2>&1 || true")
        from lume_tool import bench_import

        end = time.monotonic() + INDEX_WAIT_S
        want = self.copied
        while time.monotonic() < end:
            listed = any(GAME_NAME in p for p in bench_import.read_index(self.sh, "love"))
            if listed == want:
                return
            time.sleep(1)
        raise SystemExit(f"{self.name}: the index did not {'list' if want else 'drop'} the test game")

    def write_conf(self, role: str, server: str, seconds: int) -> None:
        text = conf_text(role, server, seconds)
        self.sh(f"rm -f {RESULT} && printf %s {shlex.quote(text)} > {CONF} && chmod 644 {CONF}")

    def result(self) -> dict[str, str]:
        return parse_result(self.sh(f"cat {RESULT} 2>/dev/null || true"))

    def clean(self) -> None:
        self.sh(f"rm -f {CONF} {RESULT}")
        if self.copied:
            self.sh(f"rm -f {CARD_GAME} && sync")
            self.copied = False
            self.refresh_index()


def run(args: argparse.Namespace) -> int:
    from lume_link_proxy import lume, make_plan

    plan = make_plan(args.center, lume.consoles(), [PORT])
    if len(plan.members) != 1:
        raise SystemExit("this test takes two consoles")
    consoles: list[LoveConsole] = []
    failed = 0
    proxy = None

    def check(what: str, ok: bool, detail: str = "") -> bool:
        nonlocal failed
        failed += not ok
        print(f"{'PASS' if ok else 'FAIL'} {what}{': ' + detail if detail else ''}", flush=True)
        return ok
    try:
        center = LoveConsole(plan.centre.address, plan.centre.model.upper())
        consoles.append(center)
        member = LoveConsole(plan.members[0].address, plan.members[0].model.upper())
        consoles.append(member)
        for c in consoles:
            reason = c.go_home()
            if not check(f"{c.name}: on the launcher home", not reason, reason):
                return 1
        center.write_conf("center", f"{center.host}:{PORT}", args.seconds)
        member.write_conf("member", f"{plan.members[0].pc_address}:{PORT}", args.seconds)
        proxy = subprocess.Popen(link_match.proxy_argv(center.host, PORT), stdout=subprocess.PIPE,
                                 stderr=subprocess.STDOUT, text=True)
        for c in consoles:
            if not check(f"{c.name}: the game opens", c.open(), c.last_error):
                return 1
        end = time.monotonic() + args.seconds + args.slack
        results: dict[str, dict[str, str]] = {}
        while time.monotonic() < end:
            results = {c.name: c.result() for c in consoles}
            if all(r.get("done") == "1" for r in results.values()):
                break
            time.sleep(2)
        for c in consoles:
            print(f"  {c.name}: {' '.join(f'{k}={v}' for k, v in results.get(c.name, {}).items())}")
        check("both connected", all(r.get("peer") in ("playing", "ended") for r in results.values()),
              ", ".join(f"{n} {r.get('peer', 'no result')}" for n, r in results.items()))
        refresh = {c.name: refresh_hz(c.sh(MODE_CMD)) for c in consoles}
        for what, ok, detail in judge(results, args.seconds, refresh):
            check(what, ok, detail)
        return 1 if failed else 0
    finally:
        for c in consoles:
            if c.in_game():
                c.close()
                link_match.wait(lambda c=c: not c.running(), 15)
            c.clean()
        if proxy:
            proxy.terminate()
            out = proxy.communicate(timeout=10)[0]
            print("\n".join("  proxy: " + s for s in out.splitlines() if s.strip()))


def main(argv: list[str] | None = None) -> int:
    ap = argparse.ArgumentParser(description=__doc__.splitlines()[0])
    ap.add_argument("--center", default="r36s", help="the console that hosts the match")
    ap.add_argument("--seconds", type=int, default=60, help="seconds of play (default 60)")
    ap.add_argument("--slack", type=int, default=60, help="seconds more for opening and connecting")
    return run(ap.parse_args(argv))


if __name__ == "__main__":
    sys.exit(main())
