"""The game lists of a console, end to end over the cable (fast-boot 4.2).

Both kinds of list are refreshed after the launcher's first frame: the launcher's own (lume-index)
and RetroArch's (lume-playlists). This check puts an empty test file in a system with games and in
one without, reboots, and asks the launcher itself (`lume-ctl ui focus`) and RetroArch's lists for
it; then it takes the files away, reboots, and wants everything as it was. The games on the card
are never named: only counts and hashes are printed.

    lists_check.py --host 10.55.8.213 --console ga36
"""

import argparse
import hashlib
import json
import shlex
import sys
import time
from pathlib import Path

sys.path.insert(0, str(Path(__file__).resolve().parent))

import boot_timing  # noqa: E402
from boot_timing import push  # noqa: E402

NAME = "Lume List Check"
ROMS = "/storage/roms"
LISTS = "/home/game/.config/retroarch/playlists"
CATALOG = "/usr/share/lume/systems.json"
STATE = "/run/lume/ui/state"
CANDIDATES = ("nes", "snes", "gb", "gbc", "gba", "megadrive", "mastersystem", "gamegear", "sg1000",
              "atari7800", "lynx", "ngp", "ngpc", "wonderswan")
WAIT = 120.0


class Lists:
    def __init__(self, remote, out=print):
        self.remote = remote
        self.out = out
        self.failed = 0

    def check(self, what: str, ok: bool, detail: str = "") -> bool:
        self.failed += not ok
        self.out(f"{'PASS' if ok else 'FAIL'} {what}{': ' + detail if detail else ''}")
        return ok

    def try_run(self, cmd: str) -> str:
        """The command's output, "" when it failed on the console."""
        try:
            return self.remote.run(cmd)
        except push.PushError:
            return ""

    def systems(self) -> dict[str, dict]:
        cat = json.loads(self.remote.run(f"cat {CATALOG}"))
        return {s["id"]: s for s in cat["systems"] if s.get("core")}

    def games(self, system: dict) -> int:
        """Items of RetroArch's list of a system."""
        path = shlex.quote(f"{LISTS}/{system['name']}.lpl")
        text = self.try_run(f"[ ! -e {path} ] || cat {path}")
        return len(json.loads(text)["items"]) if text.strip() else 0

    def in_list(self, system: dict) -> bool:
        path = shlex.quote(f"{LISTS}/{system['name']}.lpl")
        return NAME in self.try_run(f"cat {path} 2>/dev/null || true")

    def launcher_has(self, system: str, file: str) -> bool:
        """The launcher itself goes to the game: its state answers with the game's path."""
        self.try_run(f"lume-ctl ui focus {system} {shlex.quote(file)}")
        time.sleep(0.5)
        state = self.try_run(f"cat {STATE}")
        lines = dict(line.partition(" ")[::2] for line in state.splitlines())
        return lines.get("last") == "ok" and file in lines.get("game_path", "")

    def dock_has(self, system: str) -> bool:
        self.try_run(f"lume-ctl ui focus {system}")
        time.sleep(0.5)
        return "\nlast ok" in self.try_run(f"cat {STATE}")

    def until(self, what, seconds: float = WAIT) -> bool:
        end = time.monotonic() + seconds
        while time.monotonic() < end:
            if what():
                return True
            time.sleep(1)
        return False

    def uptime(self) -> float:
        return float(self.remote.run("cat /proc/uptime").split()[0])

    def lists_ready(self) -> bool:
        return self.until(lambda: "yes" in self.try_run("[ ! -e /run/lume/playlists.done ] || echo yes"))

    def fingerprint(self) -> str:
        """Every list of RetroArch, names and content, as one hash."""
        text = self.remote.run(f"cd {LISTS} && sha256sum *.lpl 2>/dev/null || true")
        return hashlib.sha256(text.encode()).hexdigest()[:16]


def run(args: argparse.Namespace) -> int:
    remote = push.Remote(args.host)
    if push.identify_console(remote.run) != args.console:
        print(f"the console at {args.host} is not the {args.console}")
        return 2
    c = Lists(remote)
    reboot = lambda: boot_timing.reboot_once(remote, args.console, 0, time.sleep, time.monotonic)  # noqa: E731
    c.check("lists of this boot ready", c.lists_ready())
    cat = c.systems()
    known = [i for i in CANDIDATES if i in cat]
    counts = {i: c.games(cat[i]) for i in known}
    full = next((i for i in known if counts[i]), None)
    empty = next((i for i in known if not counts[i]
                  and not c.try_run(f"ls -A {ROMS}/{i} 2>/dev/null | grep -v gamelist.xml || true").strip()), None)
    picked = [i for i in (full, empty) if i]
    c.check("a system with games to test on", full is not None)
    files = {}
    for i in picked:
        ext = next(e for e in cat[i]["extensions"] if e not in ("zip", "7z", "m3u", "cue"))
        files[i] = f"{NAME}.{ext}"
    print(f"systems: {full} (with games), {empty} (without)")
    before = c.fingerprint()
    # the scan adds new games to gamelist.xml: kept here to be put back as it was
    kept: dict[str, bytes | None] = {}
    args.scratch.mkdir(parents=True, exist_ok=True)
    for i in picked:
        path = f"{ROMS}/{i}/gamelist.xml"
        there = "yes" in remote.run(f"[ ! -e {path} ] || echo yes")
        kept[i] = remote.run(f"cat {path}").encode() if there else None
        if there:
            (args.scratch / f"{args.console}-{i}-gamelist.xml").write_bytes(kept[i])
    restored = False

    def take_away() -> None:
        for i in picked:
            remote.run(f"rm -f {ROMS}/{i}/{shlex.quote(files[i])}")
            path = f"{ROMS}/{i}/gamelist.xml"
            if kept[i] is None:
                remote.run(f"rm -f {path}")
            else:
                src = args.scratch / f"{args.console}-{i}-gamelist.xml"
                remote.run(f"cat > {path}.new && mv {path}.new {path}", stdin=src)
        remote.run("sync")

    try:
        for i in picked:
            path = f"{ROMS}/{i}/{shlex.quote(files[i])}"
            remote.run(f"mkdir -p {ROMS}/{i} && [ ! -e {path} ] && head -c 1024 /dev/zero > {path}")
        remote.run("sync")
        sample = reboot()
        print("  " + boot_timing.sample_line(sample))
        c.check("the launcher answers with the lists it had", c.dock_has(full), f"{c.uptime():.0f} s after power on")
        for i in picked:
            ok = c.until(lambda i=i: c.launcher_has(i, files[i]))
            c.check(f"launcher: the new file of {i} is in the list", ok, f"seen {c.uptime():.0f} s after power on")
        c.check("RetroArch: lists made", c.lists_ready(), f"seen {c.uptime():.0f} s after power on")
        for i in picked:
            n = c.games(cat[i])
            c.check(f"RetroArch: the new file of {i} is in the list", c.in_list(cat[i]) and n == counts[i] + 1,
                    f"{counts[i]} -> {n} items")
        take_away()
        restored = True
        sample = reboot()
        print("  " + boot_timing.sample_line(sample))
        c.check("RetroArch: lists made again", c.lists_ready())
        c.check("RetroArch: every list as before the test", c.fingerprint() == before)
        for i in picked:
            ok = c.until(lambda i=i: not c.launcher_has(i, files[i]), 60)
            c.check(f"launcher: the file of {i} left the list", ok)
        if empty:
            c.check(f"launcher: {empty}, without games again, is off the screen", not c.dock_has(empty))
        c.check("launcher: the system with games is still there", c.dock_has(full))
        events = remote.run("tail -n 400 /storage/logs/events.log").splitlines()
        scans = [e for e in events if " index " in e]
        c.check("the scan of this boot had no failure", bool(scans) and "failed=0" in scans[-1])
    finally:
        if not restored:
            take_away()
    print(f"failures: {c.failed}")
    return 1 if c.failed else 0


def main(argv: list[str] | None = None) -> int:
    ap = argparse.ArgumentParser(description=__doc__.splitlines()[0])
    ap.add_argument("--host", required=True, help="address of the console")
    ap.add_argument("--console", required=True, choices=push.CONSOLES)
    ap.add_argument("--scratch", type=Path, required=True, help="folder for the copy of gamelist.xml")
    return run(ap.parse_args(argv))


if __name__ == "__main__":
    raise SystemExit(main())
