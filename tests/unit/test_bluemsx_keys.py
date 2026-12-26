"""The ready-made button maps for MSX, MSX2 and ColecoVision games."""

from __future__ import annotations

import re
import string
from pathlib import Path

import pytest

ROOT = Path(__file__).resolve().parents[2]
TABLE = ROOT / "aports/lume-games/files/usr/share/lume/bluemsx-keys.txt"
# hash and system of every dump the table uses, taken from the blueMSX game databases
HASHES = ROOT / "tests/fixtures/bluemsx-keys-hashes.tsv"

SYSTEMS = ("msx", "msx2", "colecovision")
BUTTONS = frozenset("a b x y start l1 r1 l2 r2 l3 r3".split())
COLECO_BUTTONS = BUTTONS | frozenset("select rs_up rs_down rs_left rs_right".split())
MSX_KEYS = frozenset(
    [f"f{n}" for n in range(1, 6)]
    + list(string.ascii_lowercase)
    + list(string.digits)
    + "space enter esc stop tab ctrl shift graph code caps bs select ins del".split()
    + "home up down left right joy1 joy2 joy1+space none".split()
)
COLECO_KEYS = frozenset(list(string.digits) + "star hash fire1 fire2 fire3 fire4 none".split())
PROFILES = frozenset(("both", "joystick", "keyboard"))

TITLE = re.compile(r"# \S.* \((msx|msx2|colecovision)\)")
SECTION = re.compile(r"\[sha1:([0-9a-f]{40})\]")
NO_SOURCE = "# no source found: default map"


def parse(text: str, known: dict[str, str]) -> list[tuple[str, list[str], dict[str, str]]]:
    """Return (system, hashes, map) for each entry; raise ValueError on any bad line."""
    entries = []
    seen: set[str] = set()
    for block in re.split(r"\n\s*\n", text.strip()):
        lines = block.splitlines()
        if not any(line.startswith("[") for line in lines):
            if all(line.startswith("#") for line in lines) and not entries:
                continue  # the file header
            raise ValueError(f"block without a section: {lines[0]}")
        title = TITLE.fullmatch(lines[0])
        if not title:
            raise ValueError(f"entry without a title comment: {lines[0]}")
        system = title.group(1)
        if len(lines) < 2 or not lines[1].startswith("# source: "):
            raise ValueError(f"entry without a source comment: {lines[0]}")
        source = lines[1].removeprefix("# source: ").strip()
        if source != "none" and not re.search(r"https?://\S+", source):
            raise ValueError(f"source without a URL: {lines[1]}")

        rest = lines[2:]
        hashes = []
        while rest and rest[0].startswith("["):
            section = SECTION.fullmatch(rest.pop(0))
            if not section:
                raise ValueError(f"bad section line in: {lines[0]}")
            value = section.group(1)
            if value in seen:
                raise ValueError(f"repeated section: {value}")
            if known.get(value) != system:
                raise ValueError(f"unknown hash for {system}: {value}")
            seen.add(value)
            hashes.append(value)
        if not hashes:
            raise ValueError(f"sections must follow the source line: {lines[0]}")

        coleco = system == "colecovision"
        buttons = COLECO_BUTTONS if coleco else BUTTONS
        keys = COLECO_KEYS if coleco else MSX_KEYS
        mapping: dict[str, str] = {}
        comments = []
        for line in rest:
            if line.startswith("#"):
                comments.append(line)
                continue
            name, separator, value = line.partition(" = ")
            if not separator:
                raise ValueError(f"not a 'button = key' line: {line}")
            if name in mapping:
                raise ValueError(f"repeated button: {line}")
            if name == "profile":
                if value not in PROFILES:
                    raise ValueError(f"unknown profile: {line}")
            elif name not in buttons:
                raise ValueError(f"unknown button for {system}: {line}")
            elif value not in keys:
                raise ValueError(f"unknown key for {system}: {line}")
            mapping[name] = value
        if source == "none" and (mapping or NO_SOURCE not in comments):
            raise ValueError(f"an entry without source must keep the default map: {lines[0]}")
        if not mapping and source != "none" and "# default map" not in comments:
            raise ValueError(f"an entry without lines must say 'default map': {lines[0]}")
        entries.append((system, hashes, mapping))
    return entries


def known_hashes() -> dict[str, str]:
    lines = HASHES.read_text(encoding="utf-8").splitlines()
    return dict(line.split("\t") for line in lines)


def test_table_is_valid_and_covers_the_three_systems():
    entries = parse(TABLE.read_text(encoding="utf-8"), known_hashes())
    assert {system for system, _, _ in entries} == set(SYSTEMS)
    assert 60 <= len(entries) <= 100


def test_fixture_holds_only_the_hashes_in_use():
    entries = parse(TABLE.read_text(encoding="utf-8"), known_hashes())
    used = {value for _, hashes, _ in entries for value in hashes}
    assert used == set(known_hashes())


A = "a" * 40
B = "b" * 40
KNOWN = {A: "msx", B: "colecovision"}
HEAD = "# Some Game (msx)\n# source: manual, https://example.org/m\n"
GOOD = f"{HEAD}[sha1:{A}]\nstart = stop\n"


def test_parser_accepts_a_good_entry():
    assert parse(GOOD, KNOWN) == [("msx", [A], {"start": "stop"})]


@pytest.mark.parametrize(
    ("text", "message"),
    [
        (f"{GOOD}\n{GOOD}", "repeated section"),
        (f"{HEAD}[sha1:{A}]\n[sha1:{A}]\nstart = stop\n", "repeated section"),
        (f"{HEAD}[sha1:{A}]\nz = stop\n", "unknown button"),
        (f"{HEAD}[sha1:{A}]\nselect = stop\n", "unknown button"),
        (f"{HEAD}[sha1:{A}]\nstart = f9\n", "unknown key"),
        (f"{HEAD}[sha1:{A}]\nstart = star\n", "unknown key"),
        (f"# Some Game (colecovision)\n# source: x https://e.org\n[sha1:{B}]\na = space\n",
         "unknown key"),
        (f"# source: m https://e.org\n[sha1:{A}]\nstart = stop\n", "title comment"),
        (f"# Some Game (msx)\n[sha1:{A}]\nstart = stop\n", "source comment"),
        (f"# Some Game (msx)\n# source: memory\n[sha1:{A}]\nstart = stop\n", "without a URL"),
        (f"# Some Game (msx)\n# source: none\n[sha1:{A}]\nstart = stop\n", "keep the default"),
        (f"{HEAD}[sha1:{A}]\n", "default map"),
        (f"{HEAD}[sha1:{'c' * 40}]\nstart = stop\n", "unknown hash"),
        (f"{HEAD}[sha1:{B}]\nstart = stop\n", "unknown hash"),
        (f"{HEAD}[sha1:123]\nstart = stop\n", "bad section"),
        (f"{HEAD}[sha1:{A}]\nstart=stop\n", "button = key"),
    ],
)
def test_parser_refuses_bad_input(text, message):
    with pytest.raises(ValueError, match=message):
        parse(text, KNOWN)
