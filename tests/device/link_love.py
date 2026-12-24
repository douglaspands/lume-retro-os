#!/usr/bin/env python3
"""A LÖVE match between the two consoles (lume-link 13): Link Pong or NAtoms.

--game linkpong (13.1): Link Pong (tests/device/love/linkpong), our test game, sends only the
buttons of each console over one TCP connection, in lockstep, and compares a hash of the game
every second. Checks: both reach the last frame, no hash differs and one was compared every
second, the game at 60 frames a second and the screen at the refresh of each panel, the same
score on both.

--game zombies (13.5): a co-op zombie shooter (MIT, tests/device/love/zombies/source.toml) over
ENet, the server inside the centre's game: a match of quick hands. Checks: the server's updates
reach both at about their 30 a second, each one sees the other player move, the screen keeps
up; the round trip time and the longest gap between updates are told.

--game natoms (13.4): NAtoms (MIT, tests/device/love/natoms/source.toml), a turn-based game over
ENet (UDP), at a fixed commit with the Lume patches (the gamepad, the match the console opened,
the automatic play of this test). Checks: both reach the board with two players, each one
plays on its turns, the game ends with the same winner and the same board on both.

The test packs the game, copies it to roms/love on both cards for the run, opens it on both
from the launcher, with the match in a file of /tmp (until lume-run gives a LÖVE game the match,
13.2), lets it play by itself through `lume link-proxy`, and reads each console's result. The
game file, the match file and the result go away at the end, and the index is refreshed again.

    uv run python tests/device/link_love.py --game linkpong --center r36s --seconds 60
    uv run python tests/device/link_love.py --game natoms --center r36s --seconds 240
"""
from __future__ import annotations

import argparse
import hashlib
import io
import os
import shlex
import shutil
import subprocess
import sys
import tarfile
import time
import tomllib
import urllib.request
import zipfile
from dataclasses import dataclass
from pathlib import Path

sys.path.insert(0, str(Path(__file__).resolve().parent))

import link_match  # noqa: E402

LOVE_DIR = Path(__file__).resolve().parent / "love"
REPO = Path(__file__).resolve().parents[2]
DISTFILES = REPO / ".cache" / "distfiles"
BUILD_DIR = REPO / "cache" / "tmp" / "love-build"
INDEX_WAIT_S = 30
# the screen draws once per refresh of the panel (vsync): GA36 55.7 Hz, R36S 59.0 Hz
MIN_OF_REFRESH = 0.98
# the game's logic runs 60 frames a second on its own clock, whatever the panel
MIN_LOGIC_FPS = 59.4
MODE_CMD = "grep -m1 'mode:' /sys/kernel/debug/dri/*/state 2>/dev/null || true"


@dataclass(frozen=True)
class Game:
    key: str
    card_name: str          # the file in roms/love during the test
    conf: str               # the match file the game reads
    result: str             # the line the game writes every second
    port: int
    udp: bool               # the proxy relays UDP (ENet) instead of TCP


GAMES = {
    "linkpong": Game("linkpong", "lume-test-linkpong.love", "/tmp/lume-test-linkpong.conf",
                     "/tmp/lume-test-linkpong.result", link_match.PORT, udp=False),
    "natoms": Game("natoms", "lume-test-natoms.love", "/tmp/lume-test-link.conf",
                   "/tmp/lume-test-natoms.result", 5047, udp=True),
    "zombies": Game("zombies", "lume-test-zombies.love", "/tmp/lume-test-link.conf",
                    "/tmp/lume-test-zombies.result", 22122, udp=True),
    "tennis": Game("tennis", "lume-test-tennis.love", "/tmp/lume-test-link.conf",
                   "/tmp/lume-test-tennis.result", link_match.PORT, udp=False),
}
# packed and opened like the others, but nothing here can judge them yet (lume-tennis 2.2)
NOT_JUDGED = {"tennis"}


def zip_dir(src: Path) -> bytes:
    """The .love of a folder: a zip of its files, main.lua at the root."""
    buf = io.BytesIO()
    with zipfile.ZipFile(buf, "w", zipfile.ZIP_DEFLATED) as z:
        for f in sorted(p for p in src.rglob("*") if p.is_file()):
            z.write(f, f.relative_to(src).as_posix())
    return buf.getvalue()


def pack(src: Path = LOVE_DIR / "linkpong") -> bytes:
    """Link Pong's .love (kept for the unit tests)."""
    return zip_dir(src)


def fetch(url: str, sha256: str, name: str) -> Path:
    """The upstream archive in the build cache, downloaded once and checked every time."""
    path = DISTFILES / name
    if not path.exists():
        DISTFILES.mkdir(parents=True, exist_ok=True)
        with urllib.request.urlopen(url, timeout=60) as r:
            path.write_bytes(r.read())
    got = hashlib.sha256(path.read_bytes()).hexdigest()
    if got != sha256:
        raise SystemExit(f"{name}: sha256 {got}, expected {sha256}")
    return path


def build_upstream(game_dir: Path) -> bytes:
    """An upstream LÖVE game at its fixed commit with the patches of game_dir/patches, as a .love."""
    src = tomllib.loads((game_dir / "source.toml").read_text())
    commit = src["url"].rsplit("/", 1)[-1].removesuffix(".tar.gz")
    archive = fetch(src["url"], src["sha256"], f"love-{game_dir.name}-{commit}.tar.gz")
    out = BUILD_DIR / game_dir.name
    if out.exists():
        shutil.rmtree(out)
    out.mkdir(parents=True)
    with tarfile.open(archive) as t:
        t.extractall(out, filter="data")
    tree = out / src["root"]
    # the build folder is inside this repository: without the ceiling, git apply would take the
    # patch paths from the repository's root and skip them all without a word
    env = dict(os.environ, GIT_CEILING_DIRECTORIES=str(out))
    for patch in sorted((game_dir / "patches").glob("*.patch")):
        r = subprocess.run(["git", "apply", "--whitespace=nowarn", str(patch)], cwd=tree,
                           capture_output=True, text=True, env=env)
        if r.returncode:
            raise SystemExit(f"{patch.name} does not apply: {r.stderr.strip()}")
    return zip_dir(tree / src.get("game", ""))


def build(game: Game) -> bytes:
    d = LOVE_DIR / game.key
    return build_upstream(d) if (d / "source.toml").exists() else zip_dir(d)


def conf_text(role: str, server: str, seconds: int, name: str = "") -> str:
    lines = [f"role={role}", f"server={server}", "auto=1", f"seconds={seconds}"]
    return "\n".join(lines + ([f"name={name}"] if name else [])) + "\n"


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
    """Link Pong: the checks of the match from the results of both consoles (name -> key/values)
    and the refresh of each panel (None: unknown, 60 is assumed)."""
    out = []
    frames = seconds * 60
    out.append(("both connected", all(r.get("peer") in ("playing", "ended") for r in results.values()),
                ", ".join(f"{n} {r.get('peer', 'no result')}" for n, r in results.items())))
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


def judge_natoms(results: dict[str, dict[str, str]]) -> list[tuple[str, bool, str]]:
    """NAtoms: both played to the end of one game and agree on how it ended."""
    out = []
    for name, r in results.items():
        out.append((f"{name}: two players in the match", r.get("players") == "2",
                    f"{r.get('players', '?')} players, phase {r.get('phase', '?')}"))
        moves, turns = int(r.get("moves", "0")), int(r.get("turns", "0"))
        out.append((f"{name}: played on its turns", moves > 0 and turns > 0,
                    f"{moves} moves in {turns} turns"))
        out.append((f"{name}: the game came to an end", r.get("done") == "1" and r.get("winner", "0") != "0",
                    f"winner {r.get('winner', '?')}, done {r.get('done', '?')}"))
    ends = {(r.get("winner"), r.get("board")) for r in results.values()}
    out.append(("both consoles saw the same winner and the same board", len(ends) == 1,
                "; ".join(f"winner {w} board {b}" for w, b in sorted(ends, key=str))))
    return out


ZOMBIES_UPDATES_S = 25.0   # the server sends 30 a second (updateTime 1/30)


def judge_zombies(results: dict[str, dict[str, str]],
                  refresh: dict[str, float | None] | None = None) -> list[tuple[str, bool, str]]:
    """The shooter: the server's updates reach both at about their rate, each one sees the other
    player move, the screen keeps up; the round trip and the longest gap are told, not judged."""
    out = []
    for name, r in results.items():
        ups = float(r.get("updates_s", "0") or 0)
        out.append((f"{name}: the server's updates arrive", ups >= ZOMBIES_UPDATES_S,
                    f"{ups:.1f} a second ({r.get('updates', '?')} in {r.get('played_s', '?')} s), "
                    f"longest gap {r.get('gap_max_ms', '?')} ms, RTT {r.get('rtt_ms', '?')} ms "
                    f"(most {r.get('rtt_max_ms', '?')} ms)"))
        moves = int(r.get("other_moves", "0") or 0)
        out.append((f"{name}: sees the other player move", moves > 0, f"{moves} updates with a move"))
        hz = (refresh or {}).get(name) or 60.0
        fps = float(r.get("fps", "0") or 0)
        out.append((f"{name}: the screen keeps up", fps >= 0.9 * hz,
                    f"{fps:.1f} fps of {hz:.1f} Hz, {r.get('games', '?')} games, score {r.get('score', '?')}"))
        out.append((f"{name}: played to the end of the test", r.get("done") == "1",
                    f"state {r.get('state', '?')}"))
    return out


class LoveConsole(link_match.Console):
    """A console of the match: the game copied to the card for the run, opened from the launcher."""

    def __init__(self, host: str, name: str, game: Game, data: bytes):
        self.host, self.name, self.game = host, name, game
        self.card_game = f"/roms/love/{game.card_name}"
        self.copied = False
        self.put_game(data)
        super().__init__(host, name, "love", game.card_name.removesuffix(".love"))

    def put_game(self, data: bytes) -> None:
        if self.sh(f"[ -e {self.card_game} ] && echo yes || true").strip():
            raise SystemExit(f"{self.name}: {self.card_game} is already there: nothing was done")
        r = subprocess.run(self._ssh(f"cat > {self.card_game} && chmod 644 {self.card_game} && sync"),
                           input=data, capture_output=True)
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
            listed = any(self.game.card_name in p for p in bench_import.read_index(self.sh, "love"))
            if listed == want:
                return
            time.sleep(1)
        raise SystemExit(f"{self.name}: the index did not {'list' if want else 'drop'} the test game")

    def write_conf(self, role: str, server: str, seconds: int) -> None:
        text = conf_text(role, server, seconds, self.name)
        self.sh(f"rm -f {self.game.result} && printf %s {shlex.quote(text)} > {self.game.conf} "
                f"&& chmod 644 {self.game.conf}")

    def result(self) -> dict[str, str]:
        return parse_result(self.sh(f"cat {self.game.result} 2>/dev/null || true"))

    def clean(self) -> None:
        self.sh(f"rm -f {self.game.conf} {self.game.result}")
        if self.copied:
            self.sh(f"rm -f {self.card_game} && sync")
            self.copied = False
            self.refresh_index()


def proxy_argv(center: str, game: Game) -> list[str]:
    flag = "--udp" if game.udp else "--port"
    return [sys.executable, "-m", "lume_link_proxy.cli", "--center", center, flag, str(game.port)]


def run(args: argparse.Namespace) -> int:
    game = GAMES[args.game]
    if game.key in NOT_JUDGED:
        raise SystemExit(f"--game {game.key}: its scenarios and checks are not written yet "
                         "(lume-tennis 2.2): nothing was done")

    from lume_link_proxy import lume, make_plan

    plan = make_plan(args.center, lume.consoles(), [game.port])
    if len(plan.members) != 1:
        raise SystemExit("this test takes two consoles")
    data = build(game)
    consoles: list[LoveConsole] = []
    failed = 0
    proxy = None

    def check(what: str, ok: bool, detail: str = "") -> bool:
        nonlocal failed
        failed += not ok
        print(f"{'PASS' if ok else 'FAIL'} {what}{': ' + detail if detail else ''}", flush=True)
        return ok
    try:
        center = LoveConsole(plan.centre.address, plan.centre.model.upper(), game, data)
        consoles.append(center)
        member = LoveConsole(plan.members[0].address, plan.members[0].model.upper(), game, data)
        consoles.append(member)
        for c in consoles:
            reason = c.go_home()
            if not check(f"{c.name}: on the launcher home", not reason, reason):
                return 1
        center.write_conf("center", f"{center.host}:{game.port}", args.seconds)
        member.write_conf("member", f"{plan.members[0].pc_address}:{game.port}", args.seconds)
        proxy = subprocess.Popen(proxy_argv(center.host, game), stdout=subprocess.PIPE,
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
        refresh = {c.name: refresh_hz(c.sh(MODE_CMD)) for c in consoles}
        if game.key == "natoms":
            checks = judge_natoms(results)
        elif game.key == "zombies":
            checks = judge_zombies(results, refresh)
        else:
            checks = judge(results, args.seconds, refresh)
        for what, ok, detail in checks:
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
    ap.add_argument("--game", choices=sorted(GAMES), default="linkpong")
    ap.add_argument("--center", default="r36s", help="the console that hosts the match")
    ap.add_argument("--seconds", type=int, default=60,
                    help="seconds of play (Link Pong), or the most a game may take (NAtoms)")
    ap.add_argument("--slack", type=int, default=60, help="seconds more for opening and connecting")
    return run(ap.parse_args(argv))


if __name__ == "__main__":
    sys.exit(main())
