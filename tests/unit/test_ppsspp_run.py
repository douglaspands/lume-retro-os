"""ppsspp-run, the runner script of the PSP (psp-n64-portmaster D9, 2.10, 2.15), with a fake app."""
import subprocess
from pathlib import Path

import pytest

REPO_ROOT = Path(__file__).resolve().parents[2]
GAMES = REPO_ROOT / "aports/lume-games/files"
RUN = GAMES / "usr/libexec/lume/ppsspp-run"
FACTORY = GAMES / "usr/share/lume/factory/ppsspp/ppsspp.ini"


def _run(tmp_path, board: str, env_extra=None):
    app = tmp_path / "app"
    app.mkdir(exist_ok=True)
    fake = app / "PPSSPPSDL"
    fake.write_text('#!/bin/sh\necho "args $*"\necho "cwd $PWD"\n'
                    'echo "pan ${PAN_I_WANT_A_BROKEN_VULKAN_DRIVER:-}"\n'
                    'echo "xdg $XDG_CONFIG_HOME"\necho "sdlmap ${SDL_GAMECONTROLLERCONFIG:-}"\n'
                    'echo "preload ${LD_PRELOAD:-}"\necho "border ${LUME_BORDER:-}"\n')
    fake.chmod(0o755)
    (tmp_path / "board").write_text(board + "\n")
    rom = tmp_path / "game.iso"
    rom.write_text("x")
    env = {"PATH": "/usr/bin:/bin", "HOME": str(tmp_path), "LUME_PPSSPP_DIR": str(app),
           "LUME_PPSSPP_FACTORY": str(FACTORY), "LUME_SAVES": str(tmp_path / "saves"),
           "LUME_PERSONA": str(tmp_path / "no-persona"),
           "LUME_BOARD_FILE": str(tmp_path / "board"),
           "LUME_BENCH_PRELOAD_FILE": str(tmp_path / "bench-preload"),
           "LUME_MIMALLOC_LIB": str(tmp_path / "libmimalloc.so"),
           "SDL_GAMECONTROLLERCONFIG": "left by the session", **(env_extra or {})}
    r = subprocess.run(["/bin/sh", str(RUN), str(rom)], env=env, capture_output=True,
                       text=True, check=True)
    return dict(line.split(" ", 1) for line in r.stdout.splitlines()), r.stderr


def test_the_border_goes_to_ppsspp_when_the_image_has_it(tmp_path):
    # launcher-adjustments 25.3
    env = {"LUME_BORDERS": str(tmp_path / "borders"), "LUME_CARD_BORDERS": str(tmp_path / "card")}
    assert _run(tmp_path, "r36s", env_extra=env)[0]["border"] == ""
    (tmp_path / "borders").mkdir()
    (tmp_path / "borders/psp.png").write_bytes(b"x")
    assert _run(tmp_path, "r36s", env_extra=env)[0]["border"] == str(tmp_path / "borders/psp.png")
    # the art of the user on the card wins
    (tmp_path / "card").mkdir()
    (tmp_path / "card/psp.png").write_bytes(b"x")
    assert _run(tmp_path, "r36s", env_extra=env)[0]["border"] == str(tmp_path / "card/psp.png")


def test_the_settings_are_of_the_card_of_the_game(tmp_path):
    # second-card D19: PPSSPP's own folder is inside saves/, which follows the game
    one, two = tmp_path / "saves", tmp_path / "storage2/saves"
    _run(tmp_path, "r36s")
    ini = next(one.rglob("ppsspp.ini"))
    ini.write_text(ini.read_text() + "# of card 1\n")
    before = {p: p.read_bytes() for p in one.rglob("*") if p.is_file()}
    # the first run of card 2 starts from the factory settings, not from card 1's (which keep
    # the paths of its games)
    out, _ = _run(tmp_path, "r36s", {"LUME_SAVES": str(two)})
    assert out["xdg"].startswith(str(two))
    own = two / ini.relative_to(one)
    assert "# of card 1" not in own.read_text() and own.stat().st_size > 0
    own.write_text(own.read_text() + "# of card 2\n")
    _run(tmp_path, "r36s", {"LUME_SAVES": str(two)})
    assert "# of card 2" in own.read_text()
    assert {p: p.read_bytes() for p in one.rglob("*") if p.is_file()} == before


def test_mimalloc_is_preloaded_only_for_the_bench(tmp_path):
    # lume-gpu 5.3: a normal launch never preloads, with or without the library
    out, err = _run(tmp_path, "ga36")
    assert out["preload"] == "" and "bench preload" not in err
    lib = tmp_path / "libmimalloc.so"
    lib.write_text("x")
    out, _ = _run(tmp_path, "ga36")
    assert out["preload"] == ""
    # the bench switch without the library (it is not in the image): nothing is preloaded
    lib.unlink()
    out, _ = _run(tmp_path, "ga36", {"LUME_BENCH_PRELOAD": "mimalloc"})
    assert out["preload"] == ""
    # the bench switch with the library: by the environment, or by the run-scoped file
    lib.write_text("x")
    out, err = _run(tmp_path, "ga36", {"LUME_BENCH_PRELOAD": "mimalloc"})
    assert out["preload"] == str(lib) and "bench preload" in err
    (tmp_path / "bench-preload").write_text("mimalloc\n")
    out, _ = _run(tmp_path, "r36s")
    assert out["preload"] == str(lib)
    # any other value is not a switch
    (tmp_path / "bench-preload").write_text("jemalloc\n")
    out, _ = _run(tmp_path, "r36s", {"LUME_BENCH_PRELOAD": "other"})
    assert out["preload"] == ""


def test_the_apps_persona_line_goes_to_sdl_under_both_guids(tmp_path):
    # 2026-12-16: SDL's built-in line for the persona (GUID with the name's CRC, no back/start)
    # won over the app's CRC-less line; the hint carries the app's line under both GUIDs
    line = ("190000004b4800000011000000010000,GO-Super Controller,a:b0,b:b1,back:b12,"
            "start:b13,x:b3,y:b2,platform:Linux,")
    (tmp_path / "app/assets").mkdir(parents=True)
    (tmp_path / "app/assets/gamecontrollerdb.txt").write_text(
        "# db\n03000000aaaa0000bbbb000000000000,Other,a:b1,platform:Linux,\n" + line + "\n")
    import subprocess as sp
    app = tmp_path / "app"
    fake = app / "PPSSPPSDL"
    fake.write_text('#!/bin/sh\nprintf "%s" "$SDL_GAMECONTROLLERCONFIG"\n')
    fake.chmod(0o755)
    (tmp_path / "board").write_text("ga36\n")
    rom = tmp_path / "game.iso"
    rom.write_text("x")
    env = {"PATH": "/usr/bin:/bin", "HOME": str(tmp_path), "LUME_PPSSPP_DIR": str(app),
           "LUME_PPSSPP_FACTORY": str(FACTORY), "LUME_SAVES": str(tmp_path / "saves"),
           "LUME_PERSONA": str(tmp_path / "no-persona"), "LUME_BOARD_FILE": str(tmp_path / "board"),
           "LUME_BENCH_PRELOAD_FILE": str(tmp_path / "bp"), "SDL_GAMECONTROLLERCONFIG": "session"}
    r = sp.run(["/bin/sh", str(RUN), str(rom)], env=env, capture_output=True, text=True, check=True)
    assert r.stdout.splitlines() == [
        "1900bb3e4b4800000011000000010000," + line.split(",", 1)[1], line]


@pytest.mark.parametrize("board,backend,pan", [("r36s", "3 (VULKAN)", "1"),
                                               ("ga36", "0 (OPENGL)", "")])
def test_seeds_once_and_sets_the_backend_of_the_console(tmp_path, board, backend, pan):
    out, err = _run(tmp_path, board)
    system = tmp_path / "saves/psp/ppsspp/PSP/SYSTEM"
    assert "factory ppsspp.ini seeded" in err and "factory controls.ini seeded" in err
    ini = (system / "ppsspp.ini").read_text()
    assert f"GraphicsBackend = {backend}\n" in ini
    assert "SkipBufferEffects = False\n" in ini
    assert out["pan"] == pan
    assert out["xdg"] == str(tmp_path / "saves/psp")
    assert out["sdlmap"] == ""      # the session's mapping is dropped; no app database here
    assert out["args"] == f"--fullscreen {tmp_path / 'game.iso'}"
    assert out["cwd"] == str(tmp_path / "app")
    # the user's changes stay; only the backend is the console's again at the next start
    (system / "ppsspp.ini").write_text(ini.replace("SkipBufferEffects = False",
                                                   "SkipBufferEffects = True")
                                          .replace(f"GraphicsBackend = {backend}",
                                                   "GraphicsBackend = 9 (OTHER)"))
    _, err = _run(tmp_path, board)
    ini = (system / "ppsspp.ini").read_text()
    assert "seeded" not in err
    assert "SkipBufferEffects = True\n" in ini and f"GraphicsBackend = {backend}\n" in ini
    controls = (system / "controls.ini").read_text()
    assert "Pause = 1-111,10-109,10-104,10-4034,10-4\n" in controls
    # the save state keys (2.16): in the factory file, and added once to an older file
    assert controls.count("Save State = 1-132\n") == 1 and controls.count("Load State = 1-134\n") == 1
    (system / "controls.ini").write_text("[ControlMapping]\nCross = 10-189\n")
    _run(tmp_path, board)
    _run(tmp_path, board)
    assert (system / "controls.ini").read_text() == (
        "[ControlMapping]\nCross = 10-189\nSave State = 1-132\nLoad State = 1-134\n")


def test_an_older_file_gets_the_larger_sound_buffer_once(tmp_path):
    system = tmp_path / "saves/psp/ppsspp/PSP/SYSTEM"
    _run(tmp_path, "r36s")
    ini = system / "ppsspp.ini"
    assert "AudioBufferSize = 512\n" in ini.read_text()
    (system / "lume-sound-buffer").unlink()
    ini.write_text("[Sound]\nAudioBufferSize = 256\n")      # what PPSSPP saved before
    _run(tmp_path, "r36s")
    assert ini.read_text() == "[Sound]\nAudioBufferSize = 512\n"
    ini.write_text("[Sound]\nAudioBufferSize = 256\n")      # now the player's own choice
    _run(tmp_path, "r36s")
    assert ini.read_text() == "[Sound]\nAudioBufferSize = 256\n"


START7 ="2026-12-20T10:00:00 7 game OK psp ppsspp - start"
START8 = "2026-12-20T11:00:00 8 game OK psp ppsspp - start"
ENDED = "2026-12-20T10:00:03 7 game OK psp ppsspp - exit=0 end=quit-combo secs=3"
CRASH = "2026-12-20T10:00:03 7 game FAIL psp ppsspp - exit=sig5 end=normal secs=2"
OTHER = "2026-12-20T10:30:00 8 game OK snes retroarch snes9x exit=0 end=menu-quit secs=99"


@pytest.mark.parametrize("card,pending,kept", [
    ([START7, ENDED], [], False),                    # closed while opening, start line not written yet
    ([START7, ENDED], [OTHER, START8], False),       # the same, with this session's start line
    ([], [START8, ENDED.replace(" 7 ", " 8 "), START8], False),   # both sessions in this boot
    ([START7, CRASH], [START8], True),               # Vulkan crashed: PPSSPP's fallback stays
    ([START7, CRASH], [OTHER, START8], True),        # another system's good end does not count
    ([START7, ENDED, START7], [], True),             # power cut: a start of another boot, no end
    ([START7, ENDED, START7], [START8], True),
    ([], [], True),                                  # nothing known
])
def test_the_failed_backend_mark_goes_only_after_a_good_end(tmp_path, card, pending, kept):
    system = tmp_path / "saves/psp/ppsspp/PSP/SYSTEM"
    system.mkdir(parents=True)
    mark = system / "FailedGraphicsBackends.txt"
    mark.write_text("VULKAN")
    logs, run = tmp_path / "logs", tmp_path / "run/logs"
    logs.mkdir()
    run.mkdir(parents=True)
    (run / "boot-n").write_text("8\n")
    if card:
        (logs / "events.log").write_text("\n".join(card) + "\n")
    if pending:
        (run / "events.pending").write_text("\n".join(pending) + "\n")
    _, err = _run(tmp_path, "r36s", {"LUME_RUN": str(tmp_path / "run"), "LUME_LOGS_DIR": str(logs)})
    assert mark.exists() == kept
    assert ("backend mark" in err) == (not kept)


def test_the_shoulders_follow_the_codes_ppsspps_sdl_sends(tmp_path):
    # 2026-12-16: PPSSPP's SDL sends L as 10-193 and R as 10-192; the factory file has them, an
    # old factory file (10-194/195) is rewritten, and a mapping the user made stays
    _run(tmp_path, "ga36")
    controls = tmp_path / "saves/psp/ppsspp/PSP/SYSTEM/controls.ini"
    text = controls.read_text()
    assert "\nL = 1-45,10-193\n" in text and "\nR = 1-51,10-192\n" in text
    controls.write_text("﻿[ControlMapping]\nL = 1-45,10-194\nR = 1-51,10-195\n"
                        "Save State = 1-132\nLoad State = 1-134\n")
    _run(tmp_path, "ga36")
    assert controls.read_text() == ("﻿[ControlMapping]\nL = 1-45,10-193\nR = 1-51,10-192\n"
                                    "Save State = 1-132\nLoad State = 1-134\n")
    mine = "[ControlMapping]\nL = 10-194\nR = 1-51,10-195,10-100\nSave State = 1-132\nLoad State = 1-134\n"
    controls.write_text(mine)
    _run(tmp_path, "ga36")
    assert controls.read_text() == mine
