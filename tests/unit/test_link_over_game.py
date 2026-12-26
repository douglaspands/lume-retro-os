"""The pure parts of tests/device/link_over_game.py (lume-link 5.10)."""
from __future__ import annotations

import sys
from pathlib import Path

import pytest

sys.path.insert(0, str(Path(__file__).resolve().parents[1] / "device"))

import link_over_game  # noqa: E402
from lume_tool.dev import parse_sequence  # noqa: E402


@pytest.mark.parametrize(("system", "downs"), [("gba", 2), ("snes", 2), ("love", 1)])
def test_the_call_is_the_row_after_reset_or_after_end(system, downs):
    keys = link_over_game.menu_call_sequence(system)
    assert keys.startswith("k:fn,") and keys.count("k:down") == downs
    parse_sequence(keys)


def test_every_answer_goes_to_the_pad_the_menu_captures():
    assert link_over_game.answer_sequence(False) == "k:a"
    accept = link_over_game.answer_sequence(True)
    assert accept.startswith("k:up,") and accept.endswith(",k:a")
    parse_sequence(accept)


def test_the_state_of_a_process_with_spaces_in_its_name():
    assert link_over_game.process_state("12 (a b) c) T 1 12") == "T"
    assert link_over_game.process_state("12 (retroarch) S 1") == "S"
    assert link_over_game.process_state("") == ""


def test_the_rounds_are_both_by_default(monkeypatch):
    seen = []
    monkeypatch.setattr(link_over_game, "run", lambda args: seen.append(args) or 0)
    base = ["--system", "gba", "--game", "x", "--guest-system", "snes", "--guest-game", "y"]
    assert link_over_game.main(base) == 0
    assert link_over_game.main([*base, "--only", "refused"]) == 0
    assert [a.only for a in seen] == [["refused", "accepted"], ["refused"]]
