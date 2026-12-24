#!/usr/bin/env python3
"""Puts Lume Tennis on the card of the consoles, to be played: the game in roms/love, its cover in
images/ and its entry in gamelist.xml (lume-tennis 3.3). Run again, it updates the three.

The entry keeps what the console wrote in it (play count, last played, favorite). The entries
that the device tests left behind (lume-test-*.love) go away when their file is gone; every other
entry stays as it is.

    uv run python tests/device/love_card.py --host 10.55.237.17 --host 10.55.8.213
"""
from __future__ import annotations

import argparse
import hashlib
import re
import subprocess
import sys
from pathlib import Path
from xml.sax.saxutils import escape

sys.path.insert(0, str(Path(__file__).resolve().parent))

import link_love  # noqa: E402
import link_match  # noqa: E402

LOVE = "/roms/love"
CARD_NAME = "lume-tennis"           # the same on both consoles: it is the code of the match
COVER = link_love.LOVE_DIR / "card" / "tennis.png"
FIELDS = {
    "name": "Lume Tennis",
    "desc": ("Tênis de 1 contra 1 para dois consoles ligados pelo cabo, cada um com a câmera atrás do seu "
             "jogador. A golpe forte, B efeito, X lob; o direcional anda e mira. Vence quem ganhar 3 games. "
             "Para jogar, abra o menu do jogo e escolha Jogar com outro console."),
    "image": f"./images/{CARD_NAME}.png",
    "releasedate": "20261224T000000",
    "developer": "Lume",
    "publisher": "Lume",
    "genre": "Esporte",
    "players": "2",
}
ENTRY = re.compile(r"[ \t]*<game>.*?</game>[ \t]*\r?\n?", re.S)
PATH = re.compile(r"<path>\./([^<]*)</path>")


def with_entry(text: str, files: set[str]) -> str:
    """The gamelist with the entry of the game set and the dead entries of the tests out; `files`
    are the games on the card. Text, not a parsed tree: the other entries keep every byte."""
    if text.count("</gameList>") != 1:
        raise ValueError("not a gamelist.xml: nothing was written")
    file, kept = f"{CARD_NAME}.love", ""

    def one(m: re.Match[str]) -> str:
        nonlocal kept
        path = PATH.search(m[0])
        name = path[1] if path else ""
        if name == file:
            for tag in ("favorite", "playcount", "lastplayed"):
                old = re.search(rf"<{tag}>[^<]*</{tag}>", m[0])
                kept += f"\t\t{old[0]}\n" if old else ""
            return ""
        return "" if name.startswith("lume-test-") and name not in files else m[0]

    text = ENTRY.sub(one, text)
    lines = "".join(f"\t\t<{k}>{escape(v)}</{k}>\n" for k, v in FIELDS.items())
    entry = f"\t<game>\n\t\t<path>./{file}</path>\n{lines}{kept}\t</game>\n"
    return text.replace("</gameList>", entry + "</gameList>")


class Card(link_match.Console):
    def __init__(self, host: str):  # only its shell is used: no game is looked for
        self.host = self.name = host

    def put(self, path: str, data: bytes) -> None:
        """Whole or not at all, and read back."""
        r = subprocess.run(self._ssh(f"cat > {path}.new && sync && mv {path}.new {path} && sync"),
                           input=data, capture_output=True)
        if r.returncode:
            raise SystemExit(f"{self.host}: {path}: {r.stderr.decode().strip()}")
        if self.sh(f"sha256sum {path}").split()[0] != hashlib.sha256(data).hexdigest():
            raise SystemExit(f"{self.host}: {path} reads back different from what was written")


def install(host: str, game: bytes, cover: bytes) -> None:
    c = Card(host)
    if c.sh("pgrep -x love || true").strip():
        raise SystemExit(f"{host}: a LÖVE game is open: nothing was done")
    files = set(c.sh(f"ls {LOVE}").splitlines())
    r = subprocess.run(c._ssh(f"cat {LOVE}/gamelist.xml"), capture_output=True)
    if r.returncode:
        raise SystemExit(f"{host}: no gamelist.xml: {r.stderr.decode().strip()}")
    new = with_entry(r.stdout.decode(), files)
    c.sh(f"mkdir -p {LOVE}/images")
    c.put(f"{LOVE}/{CARD_NAME}.love", game)
    c.put(f"{LOVE}/images/{CARD_NAME}.png", cover)
    c.put(f"{LOVE}/gamelist.xml", new.encode())
    c.sh("rc-service lume-index restart >/dev/null 2>&1 || true")
    print(f"{host}: {CARD_NAME}.love, its cover and its entry are on the card", flush=True)


def main(argv: list[str] | None = None) -> int:
    ap = argparse.ArgumentParser(description=__doc__.splitlines()[0])
    ap.add_argument("--host", action="append", required=True, help="address of a console, repeatable")
    args = ap.parse_args(argv)
    game, cover = link_love.build(link_love.GAMES["tennis"]), COVER.read_bytes()
    for host in args.host:
        install(host, game, cover)
    return 0


if __name__ == "__main__":
    sys.exit(main())
