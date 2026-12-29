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


def test_a_paused_system_is_played_only_on_request_and_its_settings_replaced(monkeypatch):
    core, mode = link_match.link_mode("segacd", "aarch64")
    assert mode is None, "paused in the catalog"
    monkeypatch.setattr(link_match, "INCLUDE_PAUSED", True)
    monkeypatch.setattr(link_match, "RETROARCH_OVERRIDES", {"netplay_input_latency_frames_min": "3"})
    core, mode = link_match.link_mode("segacd", "aarch64")
    assert mode is not None and mode["retroarch"]["netplay_input_latency_frames_min"] == "3"
    assert mode["retroarch"]["netplay_check_frames"] == "600", "the other settings stay"
    keys = link_match.mode_keys("segacd", "aarch64")
    assert 'netplay_input_latency_frames_min = "3"' in keys
    assert link_match.retroarch_overrides(["a_b=1"]) == {"a_b": "1"}
    with pytest.raises(SystemExit, match="KEY=VALUE"):
        link_match.retroarch_overrides(["bad key=1"])


def test_a_core_option_of_the_command_line_is_a_line_of_the_options_file():
    lines = link_match.extra_option_lines(["parallel-n64-cpucore=cached_interpreter"])
    assert lines == ['parallel-n64-cpucore = "cached_interpreter"']
    assert "parallel_n64_lume" in link_match.OPTIONS_FOLDER
    with pytest.raises(SystemExit, match="KEY=VALUE"):
        link_match.extra_option_lines(["no-value"])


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


def test_the_other_two_pad_systems_add_their_settings():
    for system in ("sg1000", "pcengine", "pcenginecd", "atari2600", "sega32x"):
        for arch in ("armv7", "aarch64"):
            keys = link_match.mode_keys(system, arch)
            assert 'run_ahead_enabled = "false"' in keys, (system, arch)
            assert not any("'" in k or "%" in k or "\\" in k for k in keys)
    # paused (lume-link 11.11): no match mode, only the settings every match has
    for system in ("segacd", "psx"):
        assert not any("run_ahead" in k for k in link_match.mode_keys(system, "armv7")), system


def test_the_arcade_boards_play_on_their_default_fb_alpha_2012():
    for board in ("arcade", "cps1", "cps2", "neogeo"):
        # the Lume build of FB Alpha 2012 (QSound state patch, lume-link) plays in a match, a
        # light core with the latency of 1 frame; FinalBurn Neo still on --use-core, at 2
        assert link_match.match_core(board, "armv7") == "fbalpha2012_lume"
        assert 'netplay_input_latency_frames_min = "1"' in link_match.mode_keys(board, "armv7")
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


def test_n64_links_by_the_cores_lockstep_over_the_netpacket():
    for arch in ("armv7", "aarch64"):
        core, mode = link_match.link_mode("n64", arch)
        assert core == "parallel_n64_lume" and link_match.by_lockstep(core)
        assert (mode["id"], mode["max"], mode["how"]) == ("pads", 4, "netpacket")
        assert not link_match.by_core_options(mode)
        assert link_match.match_port(mode) == link_match.PORT
        # no netplay settings come from the mode, like the GBA's netpacket
        assert link_match.mode_keys("n64", arch) == link_match.EXTRA_KEYS
    assert not link_match.by_lockstep("gpsp_lume") and not link_match.by_lockstep(None)
    # the MSX and the ColecoVision: the same log of the session, under the name of their core
    assert link_match.by_lockstep("bluemsx_lto_lume")
    bad = "[bluemsx] link: player 2: 60 frames, 0 shown twice, waited 9 ms (longest 2 ms), 1 desyncs, sync 1"
    assert link_match.lockstep_trouble([bad]) == [bad] == link_match.lockstep_seconds([bad])


LOCK = "[parallel-n64] link: "
LOCK_OK = [
    f"{LOCK}session started as player 2",
    f"{LOCK}sync 1: state 16777216 bytes (2400000 packed), save memory 296960 bytes, players 0x3, delay 2 frames, 41 ms",
    f"{LOCK}player 2: 60 frames, 0 shown twice, waited 3 ms (longest 2 ms), 0 desyncs, players 0x0, sync 1",
    f"{LOCK}player 2: 60 frames, 1 shown twice, waited 9 ms (longest 5 ms), 0 desyncs, players 0x0, sync 1",
    "[Netplay] Connected",
]


def test_a_clean_lockstep_log_has_no_trouble():
    # the per-second lines say "0 desyncs": the bare word is not trouble
    assert link_match.lockstep_trouble(LOCK_OK) == []
    assert len(link_match.lockstep_seconds(LOCK_OK)) == 2


def test_a_desync_a_refused_sync_or_a_count_is_trouble():
    desync = f"{LOCK}desync: player 2 differs in frames 1984-2047 of sync 3"
    refused = f"{LOCK}sync 4 refused: state of 16777000 bytes, this core makes 16777216 (another core version?)"
    expect = f"{LOCK}the host has other core options or another core version: expect a desync"
    counted = f"{LOCK}player 1: 60 frames, 0 shown twice, waited 3 ms (longest 2 ms), 2 desyncs, players 0x3, sync 1"
    for line in (desync, refused, expect, counted):
        assert link_match.lockstep_trouble(LOCK_OK + [line]) == [line]
    # a line of another core, or of the netplay, is not read as the lockstep's
    assert link_match.lockstep_trouble(["[Netplay] desync", "[gpsp] link: refused"]) == []


def _local_console(monkeypatch, log):
    """A Console whose shell is this PC's, on a frontend log in `log`."""
    monkeypatch.setattr(link_match, "FRONTEND_LOG", str(log))
    c = object.__new__(link_match.Console)
    c.log_mark = 0
    c.sh = lambda cmd: subprocess.run(["/bin/sh", "-c", cmd], capture_output=True, text=True).stdout
    return c


def test_the_netplay_lines_of_the_system_before_are_not_this_matchs(tmp_path, monkeypatch):
    # 2026-12-21: the SNES desync lines were charged to the Master System and Mega Drive
    log = tmp_path / "frontend.log"
    log.write_text("[INFO] [Netplay] Connected\n"
                   "[ERROR] [Netplay] Netplay savestate loading failed: Prepare for desync!\n")
    c = _local_console(monkeypatch, log)
    c.mark_log()
    assert c.log_mark == 2
    with log.open("a") as f:
        f.write("[INFO] [Core] Geometry: 256x192\n[INFO] [Netplay] Connected to R36S\n")
    assert c.netplay_log() == ["[INFO] [Netplay] Connected to R36S"]
    assert not link_match.trouble(c.netplay_log())
    # a log that turned over (shorter than the mark) is read whole
    log.write_text("[INFO] [Netplay] x\n")
    assert c.netplay_log() == ["[INFO] [Netplay] x"]


def test_the_lockstep_and_link_lines_also_start_at_the_mark(tmp_path, monkeypatch):
    log = tmp_path / "frontend.log"
    log.write_text(f"{LOCK}desync: old\n[gpSP] link: old\n")
    c = _local_console(monkeypatch, log)
    c.mark_log()
    with log.open("a") as f:
        f.write(f"{LOCK}session started as player 2\n[gpSP] link: new\n")
    assert c.lockstep_log() == [f"{LOCK}session started as player 2"]
    assert c.link_lines() == [f"{LOCK}session started as player 2", "[gpSP] link: new"]


def test_the_path_of_a_match_follows_the_cores_link_mode():
    # GB and GBC: the core's own cable, no netplay; N64: the core's lockstep over the netpacket;
    # the rest: RetroArch's netplay (the GBA's netpacket included)
    for arch in ("armv7", "aarch64"):
        for system, kind in (("gb", "cable"), ("gbc", "cable"), ("n64", "lockstep"), ("gba", "netplay"),
                             ("nes", "netplay"), ("snes", "netplay"), ("psx", "netplay")):
            core, mode = link_match.link_mode(system, arch)
            assert link_match.match_kind(core, mode) == kind, (system, arch)
    assert link_match.match_kind(None, None) == "netplay"


def test_the_cable_and_core_lines_of_a_match_start_at_the_mark(tmp_path, monkeypatch):
    # the frontend log keeps the lines of the games before: a `connected` of an older match
    # must not pass the check of this one
    log = tmp_path / "frontend.log"
    log.write_text("[Gambatte] link: connected to the server\n[Gambatte] link: 1.0 s: sent 4\n")
    c = _local_console(monkeypatch, log)
    c.mark_log()
    assert c.cable_log() == [] and c.core_log() == []
    with log.open("a") as f:
        f.write("[Gambatte] link: listening on 10.55.237.17:56400\n"
                "[Gambatte] link: connected to the client 10.55.237.18\n")
    assert c.cable_log() == ["[Gambatte] link: connected to the client 10.55.237.18"]
    assert len(c.core_log()) == 2


def test_a_netplay_that_failed_to_start_is_trouble():
    lines = ["[Netplay] Failed to initialize netplay", "[Netplay] Falha em inicializar a Netplay",
             "[Netplay] Connected"]
    assert link_match.trouble(lines) == lines[:2]


def test_trouble_in_the_netplay_log():
    assert link_match.trouble(["[Netplay] Netplay savestate loading failed: Prepare for desync!",
                               "[Netplay] Netplay CRCs mismatch!", "[Netplay] Connected"]) == [
        "[Netplay] Netplay savestate loading failed: Prepare for desync!",
        "[Netplay] Netplay CRCs mismatch!"]


def test_the_state_checks_of_a_member_are_counted():
    same = "[INFO] [Netplay] Lume check: same state at frame 600."
    bad = "[WARN] [Netplay] Lume check: desync at frame 1200, asking for the state."
    first = "[WARN] [Netplay] Lume check: desync at frame 600, the first one checked: no more checks."
    assert link_match.state_checks([same, same, "[Netplay] Lume stats: 251 frames"]) == (2, 0)
    assert link_match.state_checks([same, bad]) == (1, 1)
    taken = "[INFO] [Netplay] Lume check: state of frame 1300 taken, 3 of 1036288 bytes were different (1 to 9)."
    assert link_match.state_checks([same, bad, taken]) == (1, 1)
    assert link_match.state_checks([first]) == (0, 1)
    assert link_match.state_checks([]) == (0, 0)     # no patch 0029: nothing proved
    assert link_match.trouble([same, bad, first]) == []     # judged by state_verdict


def test_a_few_bytes_are_in_step_and_thousands_are_not():
    bad = "[WARN] [Netplay] Lume check: desync at frame 1200, asking for the state."
    same = "[INFO] [Netplay] Lume check: same state at frame 600."

    def taken(n):
        return f"[INFO] [Netplay] Lume check: state of frame 1204 taken, {n} of 354032 bytes were different (1 to 9)."
    assert link_match.state_verdict([same])[0]
    assert link_match.state_verdict([bad, taken(332)])[0]
    assert not link_match.state_verdict([same, bad, taken(332), taken(5000)])[0]
    assert not link_match.state_verdict([bad])[0]       # different, and nobody knows by how much
    assert not link_match.state_verdict([])[0]          # no patch 0029: nothing proved


def test_the_speed_asked_of_a_match_is_one_the_panel_can_show():
    both = ["R36S", "GA36"]
    assert link_match.reachable(60.25, both) == link_match.PANEL_HZ["r36s"]
    assert link_match.reachable(60.25, ["GA36"]) == 60.25     # paced by the audio, not by its 55.13 Hz
    assert link_match.reachable(57.44, ["GA36"]) == 57.44     # beyond its 0.5%
    assert link_match.reachable(50.0, both) == 50.0
    assert link_match.reachable(75.47, both) == 75.47
    assert link_match.reachable(None, both) is None


def test_the_panel_rates_are_the_ones_of_the_image():
    for console, rate in link_match.PANEL_HZ.items():
        cfg = REPO_ROOT / f"aports/lume-retroarch-cfg/files/usr/share/lume/retroarch-{console}.cfg"
        assert f'video_refresh_rate = "{rate:.6f}"' in cfg.read_text()
        assert f'audio_max_timing_skew = "{link_match.PANEL_SKEW[console]:.6f}"' in cfg.read_text()


def test_the_host_of_a_match_by_hand_listens_without_an_address_file():
    host = link_match.patched_script(FRONTEND.read_text(), link_match.netplay_args(True, "", "R36S"))
    member = link_match.patched_script(FRONTEND.read_text(), link_match.netplay_args(False, "10.0.0.1", "GA36"))
    assert host.splitlines()[1] == "unset LUME_NETPLAY_BIND" and "unset LUME_NETPLAY_BIND" not in member
