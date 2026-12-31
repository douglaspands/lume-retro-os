"""saturn-run, the runner script of the Saturn of the R36S (saturn-emulator D6, D7), with a fake
emulator."""
import re
import subprocess
import xml.etree.ElementTree as ET
from pathlib import Path

REPO_ROOT = Path(__file__).resolve().parents[2]
GAMES = REPO_ROOT / "aports/lume-games/files"
RUN = GAMES / "usr/libexec/lume/saturn-run"
PAD = GAMES / "usr/share/lume/factory/saturn/es_input.cfg"
PERSONA_DB = GAMES / "usr/share/lume/ports/control/gamecontrollerdb.txt"


def _run(tmp_path, *args, bios=(), persona=False, folder="bios"):
    fake = tmp_path / "yabasanshiro"
    fake.write_text('#!/bin/sh\necho "args $*"\necho "home $HOME"\necho "cache $XDG_CACHE_HOME"\n'
                    'echo "egl $SDL_VIDEO_EGL_DRIVER $SDL_VIDEO_GL_DRIVER"\n'
                    'echo "atomic $SDL_KMSDRM_ATOMIC"\n')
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
           "LUME_BIOS": str(tmp_path / folder), "LUME_PERSONA": str(tmp_path / "persona")}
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
