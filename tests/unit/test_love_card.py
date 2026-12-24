"""The gamelist entry and the cover of Lume Tennis on the card (tests/device/love_card.py)."""
import struct
import sys
import xml.etree.ElementTree as ET
from pathlib import Path

import pytest

sys.path.insert(0, str(Path(__file__).resolve().parents[1] / "device"))

import love_card  # noqa: E402

OTHER = "\t<game>\n\t\t<path>./other.love</path>\n\t\t<name>A &amp; B</name>\n\t\t<rating>0.8</rating>\n\t</game>\n"


def gamelist(*entries: str) -> str:
    return "<?xml version='1.0' encoding='utf-8'?>\n<gameList>\n" + "".join(entries) + "</gameList>\n"


def entry(file: str, more: str = "") -> str:
    return f"\t<game>\n\t\t<path>./{file}</path>\n\t\t<name>old</name>\n{more}\t</game>\n"


def games(text: str) -> dict[str, ET.Element]:
    return {g.findtext("path"): g for g in ET.fromstring(text.encode()).findall("game")}


def test_the_game_is_added_and_the_others_keep_every_byte():
    text = love_card.with_entry(gamelist(OTHER), {"other.love"})
    assert OTHER in text
    g = games(text)["./lume-tennis.love"]
    assert g.findtext("name") == "Lume Tennis" and g.findtext("image") == "./images/lume-tennis.png"
    assert all(g.findtext(k) == v for k, v in love_card.FIELDS.items())


def test_again_it_replaces_the_entry_and_keeps_what_the_console_wrote():
    mine = entry("lume-tennis.love", "\t\t<favorite>true</favorite>\n\t\t<playcount>7</playcount>\n")
    text = love_card.with_entry(gamelist(mine, OTHER), set())
    assert text.count("./lume-tennis.love") == 1
    g = games(text)["./lume-tennis.love"]
    assert (g.findtext("name"), g.findtext("playcount"), g.findtext("favorite")) == ("Lume Tennis", "7", "true")
    assert love_card.with_entry(text, set()) == text


def test_only_the_dead_entries_of_the_tests_go_away():
    text = gamelist(entry("lume-test-a.love"), entry("lume-test-b.love"), entry("gone.love"), OTHER)
    left = games(love_card.with_entry(text, {"lume-test-b.love"}))
    assert set(left) == {"./lume-test-b.love", "./gone.love", "./other.love", "./lume-tennis.love"}


def test_a_broken_gamelist_is_refused():
    for text in ("", "<gameList><game>"):
        with pytest.raises(ValueError, match="nothing was written"):
            love_card.with_entry(text, set())


def test_the_cover_is_a_png_of_the_size_of_the_screen():
    data = love_card.COVER.read_bytes()
    assert data[:8] == b"\x89PNG\r\n\x1a\n" and struct.unpack(">II", data[16:24]) == (640, 480)
