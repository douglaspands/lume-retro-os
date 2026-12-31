"""`lume bench import`: the private game list into the two files `lume bench run` reads.

The user's private list (`var/lume-gpu/bench-games.toml`, out of git) names the games by their
ROM path under the card's `roms/`, per class:

    [class.n64]
    games = [{ rom = "n64/<file>", weight = "heavy" }, ...]

This writes, next to it, the bench set of task 1.1 (`bench-set.toml`: opaque ids, class,
weight, segment kind) and the navigation file of task 1.5 (`bench-nav.toml`: the launcher's
system and the game's position in the system's grid). The position comes from the launcher's
own index on the card (`ROMS/system/lume/cache/index/<system>.bin`, already in grid order), so
it is the grid the console shows, not a sort redone here.

A new game starts as a `demo` segment (the game left on its title, where many run their
demonstration): no buttons, nothing for the user to do. A later import keeps what was set by
hand for an id that is still there (segment, warmup and measure; boot, buttons and settle), so
the user can turn a game into a `savestate` segment once its state is on the card. The ids are
a hash of the class and the ROM path: the same game keeps its id, and a game in two classes
has two. Nothing here prints a game name or a path.
"""
from __future__ import annotations

import base64
import binascii
import hashlib
import shlex
import struct
import sys
import tomllib
import unicodedata
from dataclasses import dataclass
from pathlib import Path

from lume_tool import bench_formats as bf
from lume_tool import bench_run as br
from lume_tool import dev, dev_game

INDEX_DIR = "/storage/system/lume/cache/index"
CARD2 = "/storage2"         # card 2 of a console with two slots, while it is in use
INDEX_DIR2 = f"{CARD2}/system/lume/cache/index"
INDEX_MAGIC = b"LUMEIDX1"
DEMO_BOOT_S = 45.0          # title screen, then its demonstration starts
ID_SALT = "lume-bench-1:"

# the private list's class names -> the bench format's (bench_formats.CLASSES)
CLASS_ALIASES = {"psx": "ps1", "sega32x-segacd": "32x-segacd"}


class ImportError_(RuntimeError):
    """The private list or the console's index cannot give the files."""


@dataclass(frozen=True)
class Game:
    rom: str        # "<system>/<path in the system folder>"
    cls: str        # bench format class
    weight: str
    switch: str = ""                # r36s-baseline D2: a native port's measure mode
    boot_s: float | None = None     # a new entry's boot (default: DEMO_BOOT_S)

    @property
    def system(self) -> str:
        return self.rom.split("/", 1)[0]

    @property
    def path(self) -> str:
        return self.rom.split("/", 1)[1]

    @property
    def id(self) -> str:
        # the class too: one game may be measured in two classes (`shaders` repeats a game of
        # another class, measured with its shader)
        return hashlib.sha256(f"{ID_SALT}{self.cls}:{self.rom}".encode()).hexdigest()[:16]


def parse_games(data: dict) -> list[Game]:
    """The private list; refuses an unknown class or weight and a path outside a system."""
    classes = data.get("class")
    if not isinstance(classes, dict) or not classes:
        raise ImportError_("bench-games: expected [class.<name>] tables")
    out, seen = [], set()
    for raw_cls, body in classes.items():
        cls = CLASS_ALIASES.get(raw_cls, raw_cls)
        if cls not in bf.CLASSES:
            raise ImportError_(f"bench-games: class {raw_cls!r} is not one of {list(bf.CLASSES)}")
        for i, g in enumerate(body.get("games", [])):
            where = f"bench-games: class {raw_cls} game {i + 1}"
            rom, weight = g.get("rom"), g.get("weight")
            if not isinstance(rom, str) or "/" not in rom or rom.startswith("/") or \
                    ".." in rom.split("/"):
                raise ImportError_(f"{where}: rom must be '<system>/<file>' under roms/")
            if weight not in bf.WEIGHTS:
                raise ImportError_(f"{where}: weight must be one of {list(bf.WEIGHTS)}")
            switch = g.get("switch", "")
            if switch and not (isinstance(switch, str) and bf.SWITCH_RE.match(switch)):
                raise ImportError_(f"{where}: switch must match {bf.SWITCH_RE.pattern}")
            boot = g.get("boot_s")
            if boot is not None and (isinstance(boot, bool) or not isinstance(boot, (int, float))
                                     or boot < 0):
                raise ImportError_(f"{where}: boot_s must be a number >= 0")
            game = Game(rom, cls, weight, switch or "", None if boot is None else float(boot))
            if not dev_game.SYSTEM_ID.fullmatch(game.system):
                raise ImportError_(f"{where}: not a launcher system folder")
            if game.id in seen:
                raise ImportError_(f"{where}: listed twice")
            seen.add(game.id)
            out.append(game)
    if not out:
        raise ImportError_("bench-games: no game")
    return out


def index_paths(blob: bytes) -> list[str]:
    """The game paths of a lume-index file, in grid order (lume-index/src/index.rs)."""
    return [path for _, path in index_games(blob)]


def index_games(blob: bytes) -> list[tuple[str, str]]:
    """(name on the screen, path) of each game of a lume-index file, in grid order."""
    if len(blob) < 32 or blob[:8] != INDEX_MAGIC:
        raise ImportError_("not a launcher index file")
    count, strings = struct.unpack_from("<II", blob, 8)
    at = 32 + count * 32
    if len(blob) != at + strings:
        raise ImportError_("launcher index: sizes do not match its header")
    table = blob[at:]
    out = []
    for i in range(count):
        name, name_ln, off, ln = struct.unpack_from("<IIII", blob, 32 + i * 32)
        out.append((table[name:name + name_ln].decode(), table[off:off + ln].decode()))
    return out


def _fold(name: str) -> str:
    """Lowercase without accents (lume_core::text::fold)."""
    return "".join(c for c in unicodedata.normalize("NFKD", name.lower()) if not unicodedata.combining(c))


def merge_cards(one: list[tuple[str, str]], two: list[tuple[str, str]], root2: str) -> list[str]:
    """The grid of a console with two cards (lume-index/src/merge.rs): one list by name, then path;
    a game on both cards has its card 2 copy right after the one of card 1. A game of card 2 comes
    as its whole path, under `root2`."""
    def base(path: str) -> str:
        return path.rsplit("/", 1)[-1].lower()

    twins: dict[int, list[str]] = {}
    alone = []
    for name, path in two:
        same = [i for i, (_, p) in enumerate(one) if p.lower() == path.lower()] or \
               [i for i, (n, p) in enumerate(one) if base(p) == base(path) and _fold(n) == _fold(name)]
        if same:
            twins.setdefault(same[-1], []).append(path)
        else:
            alone.append((_fold(name), path))
    out = []
    for i, (name, path) in enumerate(one):
        while alone and alone[0] < (_fold(name), path):
            out.append(f"{root2}/{alone.pop(0)[1]}")
        out.append(path)
        out += [f"{root2}/{p}" for p in twins.get(i, [])]
    return out + [f"{root2}/{p}" for _, p in alone]


def _read_games(run, folder: str, system: str) -> list[tuple[str, str]]:
    f = shlex.quote(f"{folder}/{system}.bin")
    text = run(f"[ -f {f} ] && base64 < {f} || true")
    if not text.strip():
        return []
    try:
        blob = base64.b64decode("".join(text.split()), validate=True)
    except binascii.Error:
        raise ImportError_(f"launcher index of {system}: bad transfer") from None
    return index_games(blob)


def read_index(run, system: str) -> list[str]:
    """The grid of `system` on the console, card 2 included (`run(cmd) -> stdout text`; base64 over
    ssh). Without the games of card 2 every game after one of them is a place off in the grid, and
    its neighbour opens."""
    one = _read_games(run, INDEX_DIR, system)
    two = _read_games(run, INDEX_DIR2, system)
    if not one and not two:
        raise ImportError_(f"no launcher index for {system} on the console (open the launcher once)")
    return merge_cards(one, two, f"{CARD2}/roms/{system}")


def build(games: list[Game], grids: dict[str, list[str]], old_set: list | None = None,
          old_nav: dict | None = None) -> tuple[list[bf.BenchEntry], dict[str, br.NavEntry]]:
    """The bench set and the navigation; what was set by hand for a kept id stays."""
    olds = {e.id: e for e in old_set or []}
    old_nav = old_nav or {}
    entries, nav = [], {}
    for g in games:
        grid = grids[g.system]
        if g.path not in grid:
            raise ImportError_(f"{g.id}: not in the {g.system} grid of the console")
        pos = grid.index(g.path) + 1
        o = olds.get(g.id)
        entries.append(bf.BenchEntry(id=g.id, cls=g.cls, weight=g.weight,
                                     segment=o.segment if o else "demo",
                                     warmup_s=o.warmup_s if o else bf.DEFAULT_WARMUP_S,
                                     measure_s=o.measure_s if o else bf.DEFAULT_MEASURE_S,
                                     switch=g.switch or (o.switch if o else "")))
        n = old_nav.get(g.id)
        nav[g.id] = br.NavEntry(id=g.id, system=g.system, position=pos,
                                boot_s=n.boot_s if n else (g.boot_s if g.boot_s is not None
                                                           else DEMO_BOOT_S),
                                keys=n.keys if n else "",
                                settle_s=n.settle_s if n else br.DEFAULT_SETTLE_S)
    return entries, nav


def nav_to_toml(nav: dict[str, br.NavEntry]) -> str:
    lines = [f"schema_version = {br.NAV_SCHEMA}", ""]
    for n in nav.values():
        lines += ["[[nav]]", f"id = \"{n.id}\"", f"system = \"{n.system}\"",
                  f"position = {n.position}", f"boot_s = {n.boot_s:g}",
                  f"keys = \"{n.keys}\"", f"settle_s = {n.settle_s:g}", ""]
    text = "\n".join(lines)
    br.parse_nav(tomllib.loads(text))      # never write what the runner would refuse
    return text


def add_parser(sub) -> None:
    p = sub.add_parser("import", help="the private game list (var/lume-gpu/bench-games.toml) "
                                      "into the bench set and the navigation file, with the "
                                      "positions read from the console's launcher index")
    p.add_argument("--console", choices=bf.CONSOLES, required=True)
    p.add_argument("--host", metavar="ADDR[:PORT]", help="console address (default: the cable)")
    p.add_argument("--games", type=Path, metavar="TOML",
                   help="private list (default var/lume-gpu/bench-games.toml)")


def main_import(args, run=None) -> int:
    from lume_tool.paths import REPO_ROOT

    base = REPO_ROOT / "var" / "lume-gpu"
    games_path = args.games or base / "bench-games.toml"
    set_path, nav_path = base / "bench-set.toml", base / "bench-nav.toml"
    host = args.host or dev.cable_host(getattr(args, "console", None))
    try:
        if run is None:
            if dev.which_console(host, args.console) != args.console:
                raise ImportError_(f"the console on the cable is not the {args.console}")
            run = lambda c: dev.run_capture(host, c)  # noqa: E731
        games = parse_games(tomllib.loads(games_path.read_text(encoding="utf-8")))
        grids = {s: read_index(run, s) for s in sorted({g.system for g in games})}
        old_set = bf.load_bench_set(set_path) if set_path.exists() else None
        old_nav = br.load_nav(nav_path) if nav_path.exists() else None
        entries, nav = build(games, grids, old_set, old_nav)
        bf.save_bench_set(set_path, entries)
        nav_path.write_text(nav_to_toml(nav), encoding="utf-8")
    except (ImportError_, bf.FormatError, dev.DevError, OSError, tomllib.TOMLDecodeError) as e:
        print(f"error: {e}", file=sys.stderr)
        return 1
    kinds = {}
    for e in entries:
        kinds[e.segment] = kinds.get(e.segment, 0) + 1
    print(f"{len(entries)} games in {len({e.cls for e in entries})} classes "
          f"({', '.join(f'{n} {k}' for k, n in sorted(kinds.items()))})")
    print(f"written: {set_path.name}, {nav_path.name} (var/lume-gpu)")
    print(f"next: lume bench run --console {args.console}")
    return 0
