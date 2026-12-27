"""msx-core 5.7: with the core of a computer, a real keyboard types on it and does nothing else."""

import json
import re

from lume_tool.paths import REPO_ROOT

KEYS = (REPO_ROOT / "aports/lume-retroarch-cfg/files/usr/share/lume/retroarch-core.keys").read_text()
CATALOG = json.loads((REPO_ROOT / "aports/lume-games/files/usr/share/lume/systems.json").read_text())
COMPUTERS = {"msx", "msx2", "doom"}
BUTTONS = "b y select start up down left right a x l r l2 r2 l3 r3".split()


def _lines():
    return re.findall(r"^(\S+) (input_\w+)=(\S+)$", KEYS, re.M)


def test_every_computer_of_the_catalog_is_in_the_list():
    cores = {s["core"] for s in CATALOG["systems"] if s["id"] in COMPUTERS}
    assert cores and None not in cores
    whos = {who for who, _, _ in _lines()}
    assert len(whos) == 1
    assert cores <= set(whos.pop().split(","))


def test_no_button_and_no_shortcut_is_left_on_the_keyboard():
    unbound = {key for _, key, value in _lines() if value == "nul"}
    assert len(unbound) == len(_lines()), "each key once, and only to unbind it"
    assert {f"input_player1_{b}" for b in BUTTONS} <= unbound
    # the ones that would hurt most: the menu, the pause, the states, the way out of the mode
    assert {"input_menu_toggle", "input_pause_toggle", "input_save_state", "input_load_state", "input_reset",
            "input_enable_hotkey", "input_game_focus_toggle", "input_rewind", "input_screenshot"} <= unbound
    # the pad keeps its buttons
    assert not [k for k in unbound if k.endswith(("_btn", "_axis"))]
