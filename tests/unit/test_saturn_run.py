"""saturn-run, the runner script of the Saturn of the R36S (saturn-emulator D6, D7), with a fake
emulator."""
import re
import subprocess
import xml.etree.ElementTree as ET
from pathlib import Path

import pytest

REPO_ROOT = Path(__file__).resolve().parents[2]
GAMES = REPO_ROOT / "aports/lume-games/files"
RUN = GAMES / "usr/libexec/lume/saturn-run"
PAD = GAMES / "usr/share/lume/factory/saturn/es_input.cfg"
PERSONA_DB = GAMES / "usr/share/lume/ports/control/gamecontrollerdb.txt"
PAD_KEYS = REPO_ROOT / "tests/fixtures/pad-keys.txt"

# What the two emulators do, read in their sources and not from the catalog. The core of the GA36
# (libretro.c with its patch 0010): the Saturn button of each button of RetroArch's pad. Yaba Sanshiro
# (InputManager.cpp, getPlayerJsonFromInputConfig): the Saturn button of each name of the file.
GA36 = {"y": "A", "b": "B", "a": "C", "l": "X", "x": "Y", "r": "Z", "l2": "L", "r2": "R"}
NAMES = {"a": "A", "b": "B", "rightshoulder": "C", "x": "X", "y": "Y", "leftshoulder": "Z",
         "lefttrigger": "L", "righttrigger": "R"}
# the buttons of the console as SDL counts them on the persona, by RetroArch's names
IDS = {"b": 0, "a": 1, "x": 2, "y": 3, "l": 4, "r": 5, "l2": 6, "r2": 7}


def _run(tmp_path, *args, bios=(), persona=False, folder="bios", more=None):
    fake = tmp_path / "yabasanshiro"
    fake.write_text('#!/bin/sh\necho "args $*"\necho "home $HOME"\necho "cache $XDG_CACHE_HOME"\n'
                    'echo "egl $SDL_VIDEO_EGL_DRIVER $SDL_VIDEO_GL_DRIVER"\n'
                    'echo "atomic $SDL_KMSDRM_ATOMIC"\n'
                    'echo "file ${LUME_PAD_FILE-none}"\necho "type ${LUME_PAD_TYPE-none}"\n')
    fake.chmod(0o755)
    (tmp_path / folder).mkdir(exist_ok=True)
    for name in bios:
        (tmp_path / folder / name).write_text("x")
    if persona:
        p = tmp_path / "persona"
        p.write_text('#!/bin/sh\necho "persona $1"\nshift\nexec "$@"\n')
        p.chmod(0o755)
    env = {"PATH": "/usr/bin:/bin", "HOME": str(tmp_path / "home"), "LUME_SATURN_BIN": str(fake),
           "LUME_SATURN_PAD": str(PAD), "LUME_SAVES": str(tmp_path / "saves"),
           "LUME_BIOS": str(tmp_path / folder), "LUME_PERSONA": str(tmp_path / "persona"),
           "XDG_RUNTIME_DIR": str(tmp_path / "ram")} | (more or {})
    r = subprocess.run(["/bin/sh", str(RUN), *args], env=env, capture_output=True, text=True,
                       cwd=tmp_path)
    return r.returncode, dict(x.split(" ", 1) for x in r.stdout.splitlines()), r.stderr


def _disc(tmp_path):
    disc = tmp_path / "a disc.chd"
    disc.write_text("x")
    return disc


def test_opens_the_disc_with_the_saves_on_the_card(tmp_path):
    disc = _disc(tmp_path)
    code, out, _ = _run(tmp_path, str(disc))
    assert code == 0
    assert out["args"] == f"-r 3 -i {disc}"
    assert out["home"] == str(tmp_path / "saves/saturn")
    # the caches are not taken to the card with HOME
    assert out["cache"] == str(tmp_path / "home/.cache")
    assert out["egl"] == "libEGL.so.1 libGLESv2.so.2"
    # the GPU does not wait for the screen between two pictures (2026-12-28)
    assert out["atomic"] == "0"
    # a name without its folder
    assert _run(tmp_path, disc.name)[1]["args"] == f"-r 3 -i {disc}"


def test_without_a_disc_it_says_how_to_use_it(tmp_path):
    for args in ((), (str(tmp_path / "missing.chd"),)):
        code, out, err = _run(tmp_path, *args)
        assert code == 2 and out == {} and "usage: saturn-run" in err


def test_the_original_bios_when_the_card_has_it(tmp_path):
    disc = _disc(tmp_path)
    assert " -b " not in _run(tmp_path, str(disc))[1]["args"]
    assert _run(tmp_path, str(disc), bios=["mpr-17933.bin"])[1]["args"].endswith("/bios/mpr-17933.bin")
    out = _run(tmp_path, str(disc), bios=["sega_101.bin", "saturn_bios.bin"])[1]
    assert out["args"].endswith(f"-b {tmp_path}/bios/saturn_bios.bin")
    # the folder the launcher says (second-card D17)
    out = _run(tmp_path, str(disc), bios=["sega_101.bin"], folder="two")[1]
    assert out["args"].endswith(f"-b {tmp_path}/two/sega_101.bin")


def test_through_the_persona(tmp_path):
    out = _run(tmp_path, str(_disc(tmp_path)), persona=True)[1]
    assert out["persona"] == "arkos" and out["args"].startswith("-r 3 -i ")


def test_the_button_map_is_made_again_at_every_start(tmp_path):
    home = tmp_path / "saves/saturn"
    (home / ".yabasanshiro").mkdir(parents=True)
    (home / ".emulationstation").mkdir()
    old = home / ".yabasanshiro/keymapv2.json"
    old.write_text("{}")
    (home / ".emulationstation/es_temporaryinput.cfg").write_text("old")
    save = home / ".yabasanshiro/backup.bin"
    save.write_text("the saves of the player")
    _run(tmp_path, str(_disc(tmp_path)))
    assert not old.exists() and not (home / ".emulationstation/es_temporaryinput.cfg").exists()
    assert (home / ".emulationstation/es_input.cfg").read_bytes() == PAD.read_bytes()
    assert save.read_text() == "the saves of the player"


def test_the_buttons_by_position():
    line = next(x for x in PERSONA_DB.read_text().splitlines()
                if x.startswith("190000004b4800000011000000010000,"))
    # SDL's names by label: a is the right button of the console, b the bottom one, x top, y left
    pad = dict(re.findall(r"(\w+):b(\d+)", line))
    cfg = ET.parse(PAD).getroot().find("inputConfig")
    assert cfg.get("deviceName") == "GO-Super Gamepad" and line.startswith(cfg.get("deviceGUID"))
    got = {i.get("name"): i.get("id") for i in cfg}
    assert {i.get("type") for i in cfg} == {"button"}
    saturn = {"a": "y", "b": "b", "rightshoulder": "a",               # A B C: left bottom right
              "x": "leftshoulder", "y": "x", "leftshoulder": "rightshoulder",   # X Y Z: L1 top R1
              "lefttrigger": "lefttrigger", "righttrigger": "righttrigger",
              "up": "dpup", "down": "dpdown", "left": "dpleft", "right": "dpright", "start": "start"}
    # select opens the emulator's menu: a button no pad has (missing, the program takes start)
    assert int(got.pop("select")) > max(map(int, pad.values()))
    assert got == {name: pad[key] for name, key in saturn.items()}


def _frozen():
    """{(pad, profile, emulator): {key: value}} of the Saturn, from the frozen keys."""
    out, keys = {}, None
    for line in PAD_KEYS.read_text().splitlines():
        if line.startswith("["):
            system, pad, profile, emulator = line[1:line.index("]")].split()
            keys = out.setdefault((pad, profile, emulator), {}) if system == "saturn" else {}
        elif not line.startswith("#"):
            key, value = line.split("=", 1)
            keys[key] = value
    return out


def _inputs(path):
    return {i.get("name"): (i.get("type"), int(i.get("id")), i.get("value"))
            for i in ET.parse(path).getroot().find("inputConfig")}


def _saturn(path):
    """{id of the button of the console: Saturn button} of a file, as the emulator reads it."""
    out = {}
    for name, (_, number, _) in _inputs(path).items():
        if name in NAMES and number < 17:    # the persona has 17 buttons
            assert number not in out, "one button for two of the Saturn"
            out[number] = NAMES[name]
    return out


FROZEN = _frozen()
CHOICES = sorted({k[:2] for k in FROZEN})


def test_every_profile_is_tested():
    assert CHOICES == [(p, f) for p in ("3d", "digital") for f in ("fight", "fight_right", "place", "race")]


@pytest.mark.parametrize("pad,profile", CHOICES)
def test_a_profile_does_what_it_does_on_the_ga36(tmp_path, pad, profile):
    ga36, r36s = FROZEN[pad, profile, "yabause"], FROZEN[pad, profile, "saturn"]
    out = _run(tmp_path, str(_disc(tmp_path)), persona=True,
               more={"LUME_PAD_MAP": r36s["lume_pad_map"], "LUME_PAD_TYPE": r36s["lume_pad_type_p1"]})[1]
    want = dict(x.split(":") for x in ga36["lume_pad_map"].split(","))
    made = Path(out["file"])
    assert _saturn(made) == {IDS[b]: GA36[to] for b, to in want.items() if to != "-"}
    assert out["type"] == ga36["lume_pad_type_p1"] == {"digital": "1", "3d": "5"}[pad]
    # in memory; the card has the factory file, as always
    assert made == tmp_path / "ram/lume/saturn-pad.cfg"
    card = tmp_path / "saves/saturn"
    assert (card / ".emulationstation/es_input.cfg").read_bytes() == PAD.read_bytes()
    assert sorted(p.name for p in card.rglob("*") if p.is_file()) == ["es_input.cfg"]
    # the d-pad, start and select never move, and the pad is still the persona
    factory, got = _inputs(PAD), _inputs(made)
    assert list(got) == list(factory)
    assert {k: v for k, v in got.items() if k not in NAMES} == {k: v for k, v in factory.items() if k not in NAMES}
    assert ET.parse(made).getroot().find("inputConfig").attrib == ET.parse(PAD).getroot().find("inputConfig").attrib


def test_without_a_choice_nothing_changes(tmp_path):
    for more in ({}, {"LUME_PAD_MAP": ""}):
        out = _run(tmp_path, str(_disc(tmp_path)), more=more)[1]
        assert (out["file"], out["type"]) == ("none", "none")
        assert not (tmp_path / "ram").exists()
        assert (tmp_path / "saves/saturn/.emulationstation/es_input.cfg").read_bytes() == PAD.read_bytes()
    # a file left in the environment is not taken for the choice of this game
    assert _run(tmp_path, str(_disc(tmp_path)), more={"LUME_PAD_FILE": "/old"})[1]["file"] == "none"


def test_what_a_map_may_say(tmp_path):
    def of(text):
        return _saturn(_run(tmp_path, str(_disc(tmp_path)), more={"LUME_PAD_MAP": text})[1]["file"])

    place = {IDS[b]: GA36[b] for b in IDS}
    # what the map does not name stays as it is; the sticks and select have no place in the file
    assert of("select:-,l_x+:r_x+") == place
    assert of("y:b,b:y") == place | {IDS["y"]: "B", IDS["b"]: "A"}
    # a button that does nothing, and the Saturn button nobody makes
    assert of("l2:-") == {k: v for k, v in place.items() if v != "L"}


def test_the_awk_does_not_depend_on_the_order_of_a_line():
    """name() moves RSTART. In `id[name($0)] = substr($0, RSTART ...)` the awk of busybox, which is
    the one of the console, calls name() first and the awk of the PC last: every id was broken on
    the console and right here (found by tests/saturn/pad_proof.py, 2027-01-02)."""
    code = RUN.read_text().split("profile_file() {")[1].split("\n}\n")[0]
    lines = [x for x in code.splitlines() if "RSTART" in x and not x.strip().startswith("#")]
    assert lines and not [x for x in lines if "name(" in x]


def test_without_memory_for_the_file_the_game_opens_with_the_factory_buttons(tmp_path):
    (tmp_path / "ram").write_text("not a folder")
    code, out, err = _run(tmp_path, str(_disc(tmp_path)), more={"LUME_PAD_MAP": "y:l,l:y"})
    assert code == 0 and out["file"] == "none" and "the buttons are the factory ones" in err
