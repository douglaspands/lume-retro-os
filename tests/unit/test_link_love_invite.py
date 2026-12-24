"""The pure parts of tests/device/link_love_invite.py (lume-link 13.2)."""
from __future__ import annotations

import sys
from pathlib import Path

sys.path.insert(0, str(Path(__file__).resolve().parents[1] / "device"))

import link_love_invite as inv  # noqa: E402


def test_state_of_no_session_or_cut_file_is_empty():
    assert inv.parse_state("") == {}
    assert inv.parse_state('{"v":1,"pha') == {}
    assert inv.parse_state("3") == {}
    assert inv.parse_state('{"v":1,"phase":"session","me":1}')["phase"] == "session"


def test_environment_is_compared_whole():
    text = "LUME_LINK_NAME=R36S\nLUME_LINK_ROLE=center\nLUME_LINK_SERVER=10.55.237.17:55435\nHOME=/x\n"
    assert inv.parse_env(text) == inv.expected_env("center", "10.55.237.17:55435", "r36s")
    assert inv.parse_env("") == {}


def test_link_commands_of_both_roles():
    c = inv.link_command(True, "10.55.237.17", "r36s")
    m = inv.link_command(False, "10.55.8.214", "ga36")
    assert "lume-link center --listen 10.55.237.17 --search-ms 0 --model r36s" in c
    assert "lume-link member --center 10.55.8.214 --search-ms 0 --model ga36" in m


def test_invitation_goes_to_the_line_after_start():
    seq = inv.invite_sequence(["down*1", "right*2"])
    assert seq.index("down*1,right*2,a") < seq.rindex("down,")


def test_play_fails_on_a_desync_or_a_lost_peer():
    ok = {"peer": "playing", "hashes": "30", "desync": "0", "paddles": "388:388"}
    assert not all(p for _, p, _ in inv.judge_play({"R36S": dict(ok, paddles="208:388")}, 30))
    assert all(p for _, p, _ in inv.judge_play({"R36S": dict(ok), "GA36": dict(ok)}, 30))
    assert not all(p for _, p, _ in inv.judge_play({"R36S": dict(ok, desync="1")}, 30))
    assert not all(p for _, p, _ in inv.judge_play({"R36S": dict(ok, peer="lost")}, 30))
    assert not all(p for _, p, _ in inv.judge_play({"R36S": {}}, 30))


def test_tennis_needs_the_button_of_each_console_on_both():
    ok = {"peer": "playing", "hashes": "30", "desync": "0", "across": "445:600"}

    def failed(**bad):
        checks = inv.judge_tennis_play({"R36S": dict(ok), "GA36": dict(ok, **bad)}, 30)
        return [what for what, good, _ in checks if not good]

    assert failed() == []
    assert failed(across="120:600") == ["GA36: the button of the centre moved its player"]
    assert failed(across="445:275") == ["GA36: the button of the member moved its player"]
    assert len(failed(across="100:200")) == 2          # moved, but not to the side of the button
    for across in ("", "445", "x:y", "445:600:1"):
        assert len(failed(across=across)) == 2, across
    assert failed(desync="1") == failed(hashes="20") == ["GA36: no desync, a check every second"]
    for peer in ("lost", "waiting", "ended", "alone"):
        assert failed(peer=peer) == ["GA36: playing with the other console"]
    assert len([1 for _, good, _ in inv.judge_tennis_play({"R36S": {}}, 30) if not good]) == 4


def test_the_key_of_each_game_is_one_the_consoles_know():
    from lume_tool import dev

    assert inv.PLAY_KEYS == {"tennis": "right"}
    assert set(inv.PLAY_KEYS) <= set(inv.link_love.GAMES)
    assert all("right" in codes for codes in dev.BOARD_CODES.values())
