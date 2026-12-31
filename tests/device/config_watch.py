"""Tells if a test changed RetroArch's configuration of the user, in RAM or on the card.

    .venv/bin/python tests/device/config_watch.py --console ga36 --against cache/kept-config/FILE.tar

The benches keep a copy at the start, on the PC, and compare at the end. The command above does the same comparison
later: after a console that went down, or when somebody was playing at the end. It only reads. Nothing is put back by
itself, as a difference may be of the user; the copy has what is needed to do it by hand. The values, and the names of
the files of a game, are never printed. The copies are private: cache/ is out of git.
"""

from __future__ import annotations

import argparse
import io
import re
import subprocess
import tarfile
import time
from collections.abc import Callable
from pathlib import Path

REPO = Path(__file__).resolve().parents[2]
FOLDER = REPO / "cache/kept-config"
RAM, CARD = "home/game/.config/retroarch", "storage/system/retroarch"
# the user's values of the keys of one run, which the frontend gives back at the end of it or at the next one
RESTORE = "storage/system/lume/retroarch-restore.cfg"
EXTRA = "run/lume/retroarch-extra.cfg"
DIRTY = "/run/lume/persist.dirty"
# lume-persist takes RAM to the card 2 s after the last change
FETCH = (f"n=0 ; sleep 4 ; while [ -e {DIRTY} ] && [ $n -lt 20 ] ; do sleep 1 ; n=$((n + 1)) ; done ; cd / ; "
         f"set -- {RAM} {CARD} ; for f in {RESTORE} {EXTRA} ; do [ ! -f $f ] || set -- \"$@\" $f ; done ; tar -c \"$@\"")
KEY = re.compile(r"^([A-Za-z0-9_.-]+)\s*=\s*(.*?)\s*$")


def files(packed: bytes) -> dict[str, bytes]:
    with tarfile.open(fileobj=io.BytesIO(packed)) as tar:
        return {m.name: tar.extractfile(m).read() for m in tar if m.isfile() and ".tmp." not in m.name
                and not m.name.startswith((f"{RAM}/logs/", f"{CARD}/logs/"))}      # lume-persist leaves these alone too


def keys(text: bytes) -> dict[str, str]:
    return {m[1]: m[2] for ln in text.decode("utf-8", "replace").splitlines() if (m := KEY.match(ln))}


def given_back(config: dict[str, str], restore: bytes) -> dict[str, str]:
    """The configuration as the frontend leaves it once it gives the values of the user back."""
    out = {**config, **keys(restore)}
    for ln in restore.decode("utf-8", "replace").splitlines():
        if ln.startswith("#unset "):
            out.pop(ln.split()[1], None)
    return out


def shown(name: str) -> str:
    """A file by its name only when that is of RetroArch or of a core: another one may be of a game."""
    path = Path(name)
    return name if name == "retroarch.cfg" or path.stem == path.parent.name else "a file of a game or of a folder"


def side(found: dict[str, bytes], root: str) -> dict[str, dict[str, str] | bytes]:
    """The files of one side by their name in it: the ones with keys as keys, in no order."""
    out: dict[str, dict[str, str] | bytes] = {}
    for path, data in found.items():
        if path.startswith(root + "/"):
            name = path[len(root) + 1:]
            out[name] = keys(data) if name.endswith((".cfg", ".opt", ".rmp")) else data
    if RESTORE in found and "retroarch.cfg" in out:
        out["retroarch.cfg"] = given_back(out["retroarch.cfg"], found[RESTORE])
    return out


def same(x: str | None, y: str | None) -> bool:
    """RetroArch rounds a number when it saves: the frontend writes 59.021554 and it leaves 59.021553."""
    if x == y or x is None or y is None:
        return x == y
    try:
        a, b = (float(v.strip('"')) for v in (x, y))
    except ValueError:
        return False
    return abs(a - b) <= 1e-7 * max(abs(a), abs(b))


def differences(a: dict, b: dict) -> set[str]:
    out = set()
    for name in a.keys() | b.keys():
        x, y = a.get(name), b.get(name)
        if x == y:
            continue
        if isinstance(x, dict) and isinstance(y, dict):
            changed = sorted(k for k in x.keys() | y.keys() if not same(x.get(k), y.get(k)))
            if changed:
                out.add(f"{shown(name)}: {', '.join(changed)}")
        else:
            out.add(f"{shown(name)}: " + ("new" if x is None else "gone" if y is None else "changed"))
    return out


def compare(before: dict[str, bytes], after: dict[str, bytes]) -> list[str]:
    """What changed from the start; empty when everything is as it was."""
    out = []
    for what, root in (("in RAM", RAM), ("on the card", CARD)):
        if not side(after, root):
            out.append(f"{what}: no configuration found")
            continue
        out += [f"{what}: {x}" for x in sorted(differences(side(before, root), side(after, root)))]
    apart = [differences(side(x, RAM), side(x, CARD)) for x in (before, after)]
    out += [f"RAM and the card are not the same any more: {x}" for x in sorted(apart[1] - apart[0])]
    if before.get(EXTRA) != after.get(EXTRA):
        out.append("the extra configuration of the tests is not the one of the start")
    return out


class ConfigWatch:
    def __init__(self, argv: Callable[[str], list[str]], console: str, folder: Path = FOLDER):
        self.argv = argv
        packed = self.fetch()
        self.before = files(packed)
        if f"{RAM}/retroarch.cfg" not in self.before or f"{CARD}/retroarch.cfg" not in self.before:
            raise RuntimeError("the configuration of the user was not read: nothing was done")
        folder.mkdir(parents=True, exist_ok=True)
        self.kept = folder / f"{console}-{time.strftime('%Y%m%d-%H%M%S')}.tar"
        self.kept.write_bytes(packed)
        self.later = f"tests/device/config_watch.py --console {console} --against {self.kept}"
        print(f"the user's configuration is kept; if this is cut short: {self.later}", flush=True)

    def fetch(self) -> bytes:
        return subprocess.run(self.argv(FETCH), check=True, stdout=subprocess.PIPE).stdout

    def end(self, playing: bool = False) -> bool:
        """Said on every way out. A game that is open has values of its own in the configuration."""
        if playing:
            print(f"somebody plays: compare the configuration later: {self.later}", flush=True)
            return True
        return said(compare(self.before, files(self.fetch())))


def said(changed: list[str]) -> bool:
    print("THE CONFIGURATION OF THE USER CHANGED\n  " + "\n  ".join(changed) if changed
          else "the user's configuration is the one of the start, in RAM and on the card", flush=True)
    return not changed


def main() -> int:
    from msx_check import HOSTS

    from lume_tool import dev

    ap = argparse.ArgumentParser(description=__doc__.splitlines()[0])
    ap.add_argument("--console", choices=tuple(HOSTS), required=True)
    ap.add_argument("--against", type=Path, required=True, help="the copy kept at the start of the test")
    args = ap.parse_args()
    host = HOSTS[args.console]
    if dev.run_capture(host, "pidof retroarch PPSSPPSDL || true").strip():
        raise SystemExit("a game is open: compare after it")
    now = subprocess.run(dev.ssh_argv(host, FETCH), check=True, stdout=subprocess.PIPE).stdout
    return 0 if said(compare(files(args.against.read_bytes()), files(now))) else 1


if __name__ == "__main__":
    raise SystemExit(main())
