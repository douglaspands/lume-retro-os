#!/usr/bin/env python3
"""Device check of a match with a different button profile on each console (controller-profiles 4.2, D6).

The real path of the launcher, with nobody at the consoles: a `lume-link` session through the PC, the invitation
pressed in the launcher of the centre, Accept on the member, and lume-run opening both games with the pad of the
host. The game is a Mega Drive program of ours in RAM, the same on both: it reads both ports, and keeps a sum of
every reading since the start. So, from the memory of the two emulated machines:
  - each button of each console gives the original button of that console's own profile, in its port, on both;
  - both ports have the kind of pad of the host (RetroArch's log has to name the type too);
  - the sums of the same turn of the program are equal: no button ever came at another moment on one side.
After each match the game is opened alone on each console: its own pad and profile are in force again.

Saves, states, choices and RetroArch's files are protected as in pads_check.py.

    .venv/bin/python tests/device/pads_match.py --center r36s [--shots DIR]
"""
from __future__ import annotations

import argparse
import struct
import subprocess
import sys
import threading
import time
from pathlib import Path

sys.path.insert(0, str(Path(__file__).resolve().parent))
import kept_saves  # noqa: E402
import link_match  # noqa: E402
from link_guard import CARD_FILES, card_files  # noqa: E402
from link_love_invite import LINK_LOG, PIDFILE, SESSION_PORT, SETTLE_MS, invite_sequence, link_command, parse_state  # noqa: E402
from msx_check import HOSTS  # noqa: E402
from pads_check import AT, BUTTONS, MAGIC, MARKS, OTHERS, REPO, TOOL, PadsCheck, Stop, differences, expected, md_port, megadrive, swap  # noqa: E402

from lume_tool import dev, pads  # noqa: E402
from lume_tool.dev_game import grid_moves  # noqa: E402

SYSTEM = "megadrive"
NAME = "000_lume_pad_match.md"
LENGTH = 24                   # both ports, the turn and the sum
PRESSED = (*BUTTONS, *OTHERS)
CORE = "genesis_plus_gx_lume"
# the centre's choice, the member's, and what the member plays with: the host's pad and its own profile of it
CASES = (
    (("6btn", "fight"), ("6btn", "fight_block"), ("6btn", "fight_block")),
    (("3btn", "action"), ("6btn", "fight"), ("3btn", "place")),      # nothing chosen for this pad: its first profile
)


def program() -> bytes:
    """Eight reads of each port, then the turn at 0x10 and the sum of every reading so far at 0x14."""
    w = [0x46FC, 0x2700, 0x41F9, 0x00A1, 0x0003, 0x45F9, 0x00A1, 0x0005, 0x43F9, 0x00FF, 0x0000,
         0x117C, 0x0040, 0x0006, 0x157C, 0x0040, 0x0006, 0x7200]
    for i in range(0, 8, 4):
        w += [0x237C, *struct.unpack(">HH", MAGIC[i:i + 4]), AT + i]
    loop = len(w)
    for write, read, at in ((0x10BC, 0x1350, 0), (0x14BC, 0x1352, 8)):
        for i in range(8):
            w += [write, 0x0000 if i & 1 else 0x0040, 0x4E71, 0x4E71, read, at + i]
    for at in (0, 4, 8, 12):
        w += [0xD2A9, at, 0xE399]
    w += [0x2341, 0x0014, 0x5269, 0x0010, 0x303C, 0x3000, 0x51C8, 0xFFFE]
    w += [0x6000, ((loop - len(w) - 1) * 2) & 0xFFFF]
    code = b"".join(struct.pack(">H", x) for x in w)
    rom = bytearray(megadrive(b"J6"))
    rom[0x200:0x200 + 0x200] = code.ljust(0x200, b"\0")
    return bytes(rom)


def ports(b: bytes) -> tuple[frozenset[str], frozenset[str]]:
    return frozenset(md_port(b[:8])), frozenset(md_port(b[8:16]))


def turn(b: bytes) -> tuple[int, int]:
    return struct.unpack(">H", b[16:18])[0], struct.unpack(">I", b[20:24])[0]


def order(readings: list[bytes]) -> list[tuple[frozenset[str], frozenset[str]]]:
    """What the two ports held, one after the other, without the rests. A state seen in one reading only does not
    count: netplay guesses the other console's buttons for a frame, and a reading may fall in the middle of a turn."""
    out, last, count = [], None, 0
    for r in readings:
        now = tuple(frozenset(s - MARKS) for s in ports(r))
        count = count + 1 if now == last else 1
        last = now
        if count == 2 and now != (frozenset(), frozenset()):
            out.append(now)
    return out


class Player(PadsCheck):
    def __init__(self, console: str, shots: Path | None):
        super().__init__(console, HOSTS[console], [SYSTEM], shots)
        self.where = (0, "")

    def result(self, what: str, ok: bool, detail: str = "") -> bool:
        return super().result(f"{self.console.upper()} {what}", ok, detail)

    def phase(self) -> str:
        return parse_state(self.sh("cat /run/lume/link/state 2>/dev/null || true")).get("phase", "none")

    def wait_phase(self, phase: str, seconds: float) -> bool:
        return self.until(lambda: self.phase() == phase, seconds)

    def start_link(self, center: bool, address: str) -> None:
        if self.phase() != "none":
            raise Stop(f"{self.console}: a session is already running")
        self.sh(link_command(center, address, self.console))

    def stop_link(self) -> None:
        self.sh(f"[ ! -f {PIDFILE} ] || {{ kill $(cat {PIDFILE}) 2>/dev/null ; rm -f {PIDFILE} {LINK_LOG} ; }}")

    def raw(self, addresses: list[str], names: list[str]) -> dict[str, list[bytes]]:
        """address -> every different reading of every step, in order."""
        self.touch.sending += 1
        try:
            r = subprocess.run(dev.ssh_argv(self.host, f"{TOOL} play {self.pids()[0]} {LENGTH} {' '.join(addresses)}"),
                               input=self.steps(names).encode(), capture_output=True, timeout=90)
            time.sleep(0.3)
        finally:
            self.touch.sending -= 1
        if r.returncode:
            raise RuntimeError(f"the buttons were not read: {r.stderr.decode(errors='replace').strip()}")
        out: dict[str, list[bytes]] = {}
        for line in r.stdout.decode().splitlines():
            _, address, *readings = line.split()
            out.setdefault(address, []).extend(bytes.fromhex(x) for x in readings)
        return out

    def live(self) -> None:
        """The RAM of the machine: netplay keeps copies of it, but only the machine's own changes at every turn."""
        text = self.sh(f"{TOOL} find {self.pids()[0]} {MAGIC.hex()} {swap(MAGIC).hex()} || true")
        found = {f"{int(a, 16) - AT:x}": int(k) for k, a in (x.split() for x in text.splitlines())}
        if not found:
            raise RuntimeError("the program was not found in the memory of the emulator")
        seen = self.raw(list(found)[:300], ["rest", "rest"])
        best = max(seen, key=lambda a: len(set(seen[a])))
        self.where = (found[best], best)
        print(f"   {self.console}: {len(found)} copies in memory, the machine's own changed {len(set(seen[best]))} times", flush=True)

    def read(self, names: list[str]) -> list[bytes]:
        kind, address = self.where
        return [b if kind == 0 else swap(b) for b in self.raw([address], names)[address]]


def together(jobs: dict[str, tuple]) -> dict[str, list[bytes]]:
    """player.read(names) on both consoles at the same time."""
    out, errors = {}, []

    def go(key: str, player: Player, names: list[str]) -> None:
        try:
            out[key] = player.read(names)
        except Exception as e:       # told by the caller, not by a thread
            errors.append(f"{key}: {e}")

    threads = [threading.Thread(target=go, args=(k, *v)) for k, v in jobs.items()]
    for t in threads:
        t.start()
    for t in threads:
        t.join()
    if errors:
        raise RuntimeError("; ".join(errors))
    return out


class Match:
    def __init__(self, center: Player, member: Player, pc_address: str):
        self.center, self.member, self.pc_address = center, member, pc_address
        self.both = (center, member)
        self.proxy: subprocess.Popen | None = None

    def session(self) -> bool:
        self.proxy = subprocess.Popen([sys.executable, "-m", "lume_link_proxy.cli", "--center", self.center.host, "--port", str(SESSION_PORT),
                                       "--port", str(link_match.PORT)], stdout=subprocess.DEVNULL, stderr=subprocess.DEVNULL)
        self.center.start_link(True, self.center.host)
        self.member.start_link(False, self.pc_address)
        return all([c.result("in session", c.wait_phase("session", 20), c.phase()) for c in self.both])

    def begin(self) -> bool:
        c, m = self.center, self.member
        for p in self.both:
            p.safe()
            p.log.mark_log()
        c.driver.wait_ready()
        m.driver.wait_ready()
        c.driver.ui_focus(SYSTEM)
        c.keys(invite_sequence(grid_moves(c.position(SYSTEM, NAME))))
        c.shot("match-menu")
        c.keys("a")
        if not m.result("the invitation arrives", m.wait_phase("invite", 12), m.phase()):
            c.shot("match-not-sent")
            return False
        time.sleep(1)
        m.keys(f"up,wait:{SETTLE_MS},a")
        return all([p.result("the match starts", p.wait_phase("match", 60), p.phase()) for p in self.both])

    def play(self, label: str, plays: dict[str, tuple[str, str]]) -> None:
        """`plays`: the pad and profile each console is to have in the match."""
        c, m = self.both
        time.sleep(6)
        for p in self.both:
            p.live()
        wants = {p.console: expected(p.catalog[SYSTEM], plays[p.console], True) for p in self.both}
        kinds: set[tuple[bool, bool]] = set()
        for who, port in ((c, 0), (m, 1)):
            other = m if who is c else c
            want = [next(iter(wants[who.console][b][0])) for b in PRESSED if wants[who.console][b][0]]
            right = [tuple(frozenset({n}) if i == port else frozenset() for i in (0, 1)) for n in want]
            for p in self.both:
                p.safe()
            got = together({who.console: (who, ["rest", *PRESSED, "rest"]), other.console: (other, ["rest"] * (len(PRESSED) + 3))})
            for p in (who, other):
                seen = order(got[p.console])
                kinds |= {tuple("six" in s for s in ports(b)) for b in got[p.console]}
                text = " ".join("+".join(sorted(s[port])) or "?" for s in seen)
                p.result(f"{label}: the buttons of the {who.console.upper()} ({'/'.join(plays[who.console])}) come in port {port + 1}",
                         seen == right, text if seen == right else f"{text}; want {' '.join(want)}")
                who.rows.append({"case": label, "pressed": who.console, "read": p.console, "ok": seen == right, "got": text})
        six = plays[c.console][0] == "6btn"
        c.result(f"{label}: both ports have {'six' if six else 'three'} buttons on both consoles", kinds == {(six, six)}, str(sorted(kinds)))
        for p in self.both:
            ok, said = p.told(SYSTEM, plays[p.console])
            p.result(f"{label}: RetroArch's map and type", ok, said)
        # both press at the same time, each another button first: the harder case for netplay
        together({c.console: (c, [*PRESSED, *PRESSED]), m.console: (m, [*reversed(PRESSED), *reversed(PRESSED)])})
        time.sleep(1)
        rest = together({p.console: (p, ["rest"] * 6) for p in self.both})
        sums = [dict(turn(b) for b in rest[p.console]) for p in self.both]
        shared = sums[0].keys() & sums[1].keys()
        equal = sum(sums[0][t] == sums[1][t] for t in shared)
        # one reading in the middle of a turn may have the turn of one and the sum of another
        c.result(f"{label}: in step, the sum of every reading since the start is the same", len(shared) >= 5 and equal >= 0.9 * len(shared),
                 f"{equal} of {len(shared)} shared turns equal, at turn {max(shared, default=0)}")
        for p in self.both:
            p.result(f"{label}: still in the match", p.phase() == "match" and p.running(), p.phase())
        lines = m.log.netplay_log()
        ok, why = link_match.state_verdict(lines)
        same, different = link_match.state_checks(lines)
        if same + different:
            m.result(f"{label}: RetroArch's comparison of the states", ok, why)
        else:
            print(f"   {m.console}: RetroArch compared no state yet", flush=True)

    def end(self) -> None:
        for p in self.both:
            if p.running():
                p.result("the game closes", p.close())
        for p in self.both:
            p.result("back in session", p.wait_phase("session", 12), p.phase())

    def stop(self) -> None:
        for p in self.both:
            p.stop_link()
        if self.proxy:
            self.proxy.terminate()
            self.proxy.wait(timeout=10)


def case(match: Match, own: tuple[tuple[str, str], tuple[str, str]], guest: tuple[str, str]) -> None:
    c, m = match.both
    label = f"{own[0][0]}/{own[0][1]} hosts, {own[1][0]}/{own[1][1]} joins"
    for p, choice in zip(match.both, own):
        p.choose(SYSTEM, choice)
    try:
        if not match.begin():
            return
        match.play(label, {c.console: own[0], m.console: guest})
    finally:
        match.end()
    for p, choice in zip(match.both, own):
        kept = p.sh(f"cat /storage/system/lume/systems/{SYSTEM}.toml ; ls /storage/system/lume/games").strip()
        p.result(f"{label}: the choice of the console was not written over", kept == pads.layer_toml(*choice).strip(), "")


def alone_again(match: Match, own: tuple[tuple[str, str], tuple[str, str]]) -> None:
    """The same game alone, after the matches, with the choice each console still has."""
    for p, choice in zip(match.both, own):
        pid = p.open_case(SYSTEM, p.position(SYSTEM, NAME))
        p.verify(f"{'/'.join(choice)}, alone after the match", SYSTEM, pid, choice, True)
        p.result("the game closes", p.close())


def main(argv: list[str] | None = None) -> int:
    from lume_link_proxy import lume, make_plan

    ap = argparse.ArgumentParser(description=__doc__.splitlines()[0])
    ap.add_argument("--center", choices=tuple(HOSTS), default="r36s")
    ap.add_argument("--case", type=int, action="append", choices=range(1, len(CASES) + 1), help="only this case (repeatable)")
    ap.add_argument("--shots", type=Path)
    args = ap.parse_args(argv)
    plan = make_plan(args.center, lume.consoles(), [SESSION_PORT])
    if len(plan.members) != 1:
        raise SystemExit("this test takes two consoles")
    center = Player(args.center, args.shots)
    member = Player(next(k for k in HOSTS if k != args.center), args.shots)
    both = (center, member)
    for p in both:
        p.alone()
    when, out = kept_saves.stamp(), REPO / "cache/tmp/pads-check"
    for p in both:
        p.copy_settings(out / f"{p.console}-settings-{when}.tar")
    before = {p.console: (p.config_sums(), card_files(p.sh(CARD_FILES))) for p in both}
    match = Match(center, member, plan.members[0].pc_address)
    try:
        for p in both:
            p.start()
            p.add_probe(SYSTEM, NAME, program())
            p.sh(f"lume-index {SYSTEM}")
            p.until(lambda p=p: p.position(SYSTEM, NAME), 20)
        time.sleep(1.5)
        if match.session():
            for n in args.case or range(1, len(CASES) + 1):
                own = CASES[n - 1][:2]
                case(match, own, CASES[n - 1][2])
                match.stop()           # alone means with no session either
                alone_again(match, own)
                if n != (args.case or [len(CASES)])[-1] and not match.session():
                    break
    except Stop as e:
        center.result("the run went to its end", False, str(e))
    except Exception as e:
        center.result("the run went to its end", False, f"{type(e).__name__}: {e}")
    finally:
        match.stop()
        for p in both:
            p.finish()
    for p in both:
        settings, files = before[p.console]
        after, now = p.config_sums(), card_files(p.sh(CARD_FILES))
        p.result(f"RetroArch's settings, options and mappings are equal ({len(settings)} files)", settings == after, differences(settings, after))
        p.result(f"every save and state is equal ({len(files)} files)", files == now, str(kept_saves.changes(files, now)))
        print(f"{p.console}: hottest {p.health.hottest if p.health else '?'} C, {p.passed} passed, {p.failed} failed", flush=True)
    return 1 if center.failed + member.failed else 0


if __name__ == "__main__":
    raise SystemExit(main())
