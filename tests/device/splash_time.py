"""How long the loading screens of a game last, over the cable (fast-boot D12).

Opens game N of each system from the launcher and closes it, RUNS times, with the page cache
dropped before each opening, and reads two times from the frontend log: the game's first frame
(`loading: first frame after`, from its process) and the launcher's way back (`lume-ui: start at`).
The clock's governor is read in the middle of each game, when the loading is over.

The saves, the states and gamelist.xml (play count, recent games) of those systems are copied to
the PC first and put back at the end. No game is named: systems, positions and times only.

    splash_time.py --console r36s --host 10.55.237.17 --out FILE nes:1 psx:1
    splash_time.py --compare A B
"""

import argparse
import importlib.util
import io
import json
import re
import shlex
import statistics
import subprocess
import sys
import tarfile
import time
from pathlib import Path
from types import SimpleNamespace

HERE = Path(__file__).resolve().parent
sys.path.insert(0, str(HERE.parents[1] / "src"))

from lume_tool import dev, dev_run  # noqa: E402

LOG = "/var/log/frontend.log"
FIRST = re.compile(r"loading: first frame after (\d+) ms")
BACK = re.compile(r"lume-ui: start at .* = (\d+) ms")


def tuning_ab():
    spec = importlib.util.spec_from_file_location("tuning_ab", HERE / "tuning_ab.py")
    mod = importlib.util.module_from_spec(spec)
    spec.loader.exec_module(mod)
    return mod


class Card:
    """The user's files that opening a game may change, kept on the PC and put back."""

    def __init__(self, host: str, systems: list[str]):
        self.host = host
        self.paths = " ".join(f"saves/{s} states/{s} roms/{s}/gamelist.xml" for s in systems)
        self.before = self.hashes()
        r = subprocess.run(dev.ssh_argv(host, f"cd /storage && tar -cf - {self.paths} 2>/dev/null"),
                           stdin=subprocess.DEVNULL, capture_output=True)
        self.tar = tarfile.open(fileobj=io.BytesIO(r.stdout))
        names = {m.name for m in self.tar.getmembers() if m.isfile()}
        if set(self.before) - names:
            raise SystemExit("the copy of the saves is not whole: nothing was opened")

    def hashes(self) -> dict[str, str]:
        out = dev.run_capture(self.host, f"cd /storage && find {self.paths} -type f -exec sha256sum {{}} + 2>/dev/null || true")
        return {line[66:]: line[:64] for line in out.splitlines() if len(line) > 66}

    def put_back(self) -> str:
        now = self.hashes()
        new = [p for p in now if p not in self.before]
        changed = [p for p in self.before if now.get(p) != self.before[p]]
        for p in new:
            dev.run_capture(self.host, f"rm -f {shlex.quote('/storage/' + p)}")
        for p in changed:
            q = shlex.quote("/storage/" + p)
            subprocess.run(dev.ssh_argv(self.host, f"cat > {q}.new && mv {q}.new {q}"),
                           input=self.tar.extractfile(p).read(), check=True)
        dev.run_capture(self.host, "sync; rc-service lume-index restart >/dev/null 2>&1; sleep 3; sync")
        same = self.hashes() == self.before
        return f"{len(changed)} files put back, {len(new)} new ones removed, the card {'as before' if same else 'DIFFERENT'}"


def lines_after(ctx, mark: int) -> str:
    return ctx.run(f"tail -n +{mark + 1} {LOG}")


def one(ab, ctx, system: str, pos: int, hold: float) -> dict:
    ctx.run("sync; echo 3 > /proc/sys/vm/drop_caches")
    mark = int(ctx.run(f"wc -l < {LOG}"))
    ab.open_game(ctx, SimpleNamespace(system=system, position=pos, process="any", core=None))
    time.sleep(hold)
    gov = ctx.run("cat /sys/devices/system/cpu/cpufreq/policy0/scaling_governor").strip()
    ab.close_game(ctx)
    time.sleep(6)
    text = lines_after(ctx, mark)
    first, back = FIRST.search(text), BACK.search(text)
    menu = ctx.run("cat /sys/devices/system/cpu/cpufreq/policy0/scaling_governor").strip()
    return {"first": int(first[1]) if first else None, "back": int(back[1]) if back else None,
            "governor": gov, "menu": menu}


def median(rows: list[dict], key: str) -> float | None:
    v = [r[key] for r in rows if r[key] is not None]
    return statistics.median(v) if v else None


def compare(a: Path, b: Path) -> int:
    x, y = json.loads(a.read_text()), json.loads(b.read_text())
    for game in x["games"]:
        if game not in y["games"]:
            continue
        for key, what in (("first", "first frame"), ("back", "back to the launcher")):
            va, vb = ([r[key] for r in d["games"][game] if r[key] is not None] for d in (x, y))
            if va and vb:
                spread = max(max(va) - min(va), max(vb) - min(vb))
                d = statistics.median(vb) - statistics.median(va)
                word = "within variation" if abs(d) <= spread else "faster" if d < 0 else "SLOWER"
                print(f"{game:12} {what:22} {statistics.median(va):6.0f} -> {statistics.median(vb):6.0f} ms "
                      f"({d:+.0f}, variation {spread}) {word}")
    return 0


def main(argv: list[str] | None = None) -> int:
    ap = argparse.ArgumentParser(description=__doc__.splitlines()[0])
    ap.add_argument("games", nargs="*", help="SYSTEM:POSITION")
    ap.add_argument("--console", choices=("ga36", "r36s"))
    ap.add_argument("--host")
    ap.add_argument("--runs", type=int, default=3)
    ap.add_argument("--hold", type=float, default=12.0, help="seconds each game stays open")
    ap.add_argument("--out", type=Path)
    ap.add_argument("--compare", type=Path, nargs=2)
    args = ap.parse_args(argv)
    if args.compare:
        return compare(*args.compare)
    if not (args.games and args.console and args.host and args.out):
        ap.error("games, --console, --host and --out are needed")
    games = [(g.partition(":")[0], int(g.partition(":")[2])) for g in args.games]
    console = dev.which_console(args.host, args.console)
    ab = tuning_ab()
    ctx = dev_run.Context(args.host, console=console)
    card = Card(args.host, sorted({s for s, _ in games}))
    data: dict = {"console": console, "games": {}}
    failed = 0
    try:
        for system, pos in games:
            rows = data["games"].setdefault(f"{system}:{pos}", [])
            for _ in range(args.runs):
                try:
                    r = one(ab, ctx, system, pos, args.hold)
                except Exception as e:  # noqa: BLE001 - one failed run does not stop the rest
                    failed += 1
                    print(f"  {system} #{pos}: error: {type(e).__name__}", flush=True)
                    continue
                rows.append(r)
                print(f"  {system} #{pos}: {r}", flush=True)
                args.out.write_text(json.dumps(data))
            print(f"{system} #{pos}: first frame {median(rows, 'first')} ms, back {median(rows, 'back')} ms", flush=True)
    finally:
        print(card.put_back())
    print(f"failures: {failed}")
    return 1 if failed else 0


if __name__ == "__main__":
    raise SystemExit(main())
