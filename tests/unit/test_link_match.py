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


def test_netplay_systems_keep_the_netplay_port():
    for system in ("gba", "nes", "snes", "mastersystem", "megadrive"):
        _, mode = link_match.link_mode(system, "armv7")
        assert not link_match.by_core_options(mode)
        assert link_match.match_port(mode) == link_match.PORT == 55435


def test_gb_and_gbc_use_the_cores_cable():
    from lume_tool import catalog

    for system in ("gb", "gbc"):
        for arch in ("armv7", "aarch64"):
            core, mode = link_match.link_mode(system, arch)
            assert core == "gambatte_lume" and link_match.by_core_options(mode)
            # the port the proxy relays is the one of the core's options (lume link-proxy's default)
            assert link_match.match_port(mode) == 56400
            # no netplay settings come from the mode; the match is never announced anyway
            assert link_match.mode_keys(system, arch) == link_match.EXTRA_KEYS
        assert core in link_match.OPTIONS_FOLDER
    _, mode = link_match.link_mode("gb", "armv7")
    center = catalog.core_option_lines(mode, "center", "10.55.237.17")
    assert 'gambatte_gb_link_mode = "Network Server"' in center
    assert 'gambatte_gb_link_network_server_ip_4 = "0"' in center   # 010.055.237.017


def test_a_mode_with_no_single_port_is_refused():
    mode = {"id": "cable", "how": "core_options", "core_options": {"center": {"a": "1"}, "member": {}}}
    with pytest.raises(SystemExit, match="one port option"):
        link_match.match_port(mode)


def test_the_link_options_replace_the_same_keys():
    old = ('gambatte_gb_bootloader = "enabled"\n'
           'gambatte_gb_link_mode = "Not Connected"\n'
           'gambatte_gb_colorization = "auto"\n')
    text = link_match.options_text(old, ['gambatte_gb_link_mode = "Network Client"',
                                         'gambatte_gb_link_network_port = "56400"'])
    assert text == ('gambatte_gb_bootloader = "enabled"\n'
                    'gambatte_gb_colorization = "auto"\n'
                    'gambatte_gb_link_mode = "Network Client"\n'
                    'gambatte_gb_link_network_port = "56400"\n')
    assert link_match.options_text("", ['a = "1"']) == 'a = "1"\n'


def test_trouble_in_the_netplay_log():
    assert link_match.trouble(["[Netplay] Netplay savestate loading failed: Prepare for desync!",
                               "[Netplay] Netplay CRCs mismatch!", "[Netplay] Connected"]) == [
        "[Netplay] Netplay savestate loading failed: Prepare for desync!",
        "[Netplay] Netplay CRCs mismatch!"]
