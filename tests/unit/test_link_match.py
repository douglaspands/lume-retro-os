"""tests/device/link_match.py (lume-link 2.4): what it builds before it touches a console."""
import subprocess
import sys
from pathlib import Path

import pytest

REPO_ROOT = Path(__file__).resolve().parents[2]
sys.path.insert(0, str(REPO_ROOT / "tests/device"))

import link_match  # noqa: E402

FRONTEND = REPO_ROOT / "aports/lume-core/files/usr/libexec/lume/frontends/retroarch"


def test_the_real_frontend_script_takes_the_netplay_arguments():
    args = link_match.netplay_args(False, "10.55.8.214", "GA36")
    text = link_match.patched_script(FRONTEND.read_text(), args)
    assert text.count('--verbose --connect 10.55.8.214 --port 55435 --nick GA36 "$@"') == 2
    assert subprocess.run(["/bin/sh", "-n"], input=text, text=True).returncode == 0


def test_a_frontend_script_with_another_shape_is_refused():
    with pytest.raises(SystemExit, match="expected 2"):
        link_match.patched_script('exec retroarch --verbose "$@"\n', "--host")


def test_the_centre_hosts():
    assert link_match.netplay_args(True, "", "R36S") == "--host --port 55435 --nick R36S"


def test_one_game_only():
    grid = ["gba/Sample A.zip", "gba/Sample B.zip"]
    assert link_match.position(grid, "sample b") == 2
    for text in ("sample", "other"):
        with pytest.raises(SystemExit, match="expected 1"):
            link_match.position(grid, text)


def test_the_lobby_is_never_told():
    assert 'netplay_public_announce = "false"' in link_match.EXTRA_KEYS


def test_gba_keeps_its_settings():
    for arch in ("armv7", "aarch64"):
        assert link_match.mode_keys("gba", arch) == link_match.EXTRA_KEYS


def test_two_pad_systems_add_the_input_sync_settings():
    for system in ("nes", "snes", "mastersystem", "megadrive"):
        keys = link_match.mode_keys(system, "armv7")
        assert keys[:len(link_match.EXTRA_KEYS)] == link_match.EXTRA_KEYS
        assert 'run_ahead_enabled = "false"' in keys and 'netplay_client_swap_input = "true"' in keys
        # a quote or a percent sign would break the printf that writes them on the console
        assert not any("'" in k or "%" in k or "\\" in k for k in keys)
    with pytest.raises(SystemExit, match="not in the catalog"):
        link_match.mode_keys("nosuch", "armv7")


def test_the_other_two_pad_systems_add_their_settings():
    for system in ("sg1000", "segacd", "sega32x", "pcengine", "pcenginecd", "atari2600", "psx"):
        for arch in ("armv7", "aarch64"):
            keys = link_match.mode_keys(system, arch)
            assert 'run_ahead_enabled = "false"' in keys, (system, arch)
            assert not any("'" in k or "%" in k or "\\" in k for k in keys)
    assert 'netplay_input_latency_frames_min = "2"' in link_match.mode_keys("psx", "armv7")


def test_the_arcade_boards_play_on_finalburn_neo():
    for board in ("arcade", "cps1", "cps2", "neogeo"):
        # the default FB Alpha 2012 has no mode: RetroArch refuses its netplay
        assert link_match.mode_keys(board, "armv7") == link_match.EXTRA_KEYS
        keys = link_match.mode_keys(board, "aarch64", "fbneo")
        assert 'netplay_input_latency_frames_min = "2"' in keys
    assert link_match.match_core("cps3", "armv7") == "fbneo"
    with pytest.raises(SystemExit, match="not a core of"):
        link_match.match_core("nes", "armv7", "fbneo")


def test_another_core_goes_over_the_default_one_in_ram():
    cmds = link_match.swap_core_cmds("fbalpha2012", "fbneo")
    assert cmds[0] == ("mount --bind /usr/lib/libretro/fbneo_libretro.so "
                       "/usr/lib/libretro/fbalpha2012_libretro.so")
    # RetroArch reads the netplay support from the .info of the file it opened
    assert cmds[1].endswith("mount --bind /usr/share/lume/libretro-info/fbneo_libretro.info "
                            "/usr/share/lume/libretro-info/fbalpha2012_libretro.info")
    assert link_match.swap_core_cmds("fbneo", "fbneo") == []


def test_trouble_in_the_netplay_log():
    assert link_match.trouble(["[Netplay] Netplay savestate loading failed: Prepare for desync!",
                               "[Netplay] Netplay CRCs mismatch!", "[Netplay] Connected"]) == [
        "[Netplay] Netplay savestate loading failed: Prepare for desync!",
        "[Netplay] Netplay CRCs mismatch!"]
