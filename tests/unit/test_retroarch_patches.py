"""Local RetroArch patches (aports/retroarch): checksums, order and that they apply."""

import hashlib
import re
import shutil
import subprocess
import tarfile
from pathlib import Path

import pytest

from lume_tool.kernel import KERNEL_VERSION
from lume_tool.paths import REPO_ROOT, cache_dir

APORT = REPO_ROOT / "aports/retroarch"
APKBUILD = (APORT / "APKBUILD").read_text()
SRC = cache_dir() / "distfiles/retroarch-1.22.2.tar.gz"
PATCHES = ["0001-quit-shuts-down.patch", "0002-shut-down-asks-confirmation.patch",
           "0003-alsa-bounded-write-wait.patch", "0004-status-frame-count.patch",
           "0005-volume-percent-steps.patch", "0006-reset-to-distro-defaults.patch",
           "0007-config-autosave.patch", "0009-network-commands-on-localhost.patch",
           "0010-quit-label-follows-the-frontend.patch", "0011-lume-level-line.patch",
           "0012-lume-menu-widget.patch", "0013-lume-menu-lock.patch",
           "0014-alsa-close-the-stream-while-paused.patch",
           "0015-udev-joypad-read-only-fallback.patch",
           "0016-alsathread-close-the-stream-while-stopped.patch",
           "0017-alsathread-count-short-periods.patch",
           "0018-alsathread-follow-the-output.patch",
           "0019-lume-level-risk-zone.patch",
           "0020-quiet-state-slot-network-command.patch",
           "0021-lume-language-from-launcher.patch",
           "0022-status-without-system-id.patch",
           "0023-kms-frame-dmabuf.patch",
           "0024-netplay-connect-network-command.patch",
           "0025-netplay-host-bind-address.patch",
           "0026-netplay-catch-up-ends-with-the-connection.patch",
           "0027-netplay-netpacket-buffers-ignore-the-initialization-quirk.patch",
           "0028-netplay-a-line-of-what-a-match-does.patch",
           "0029-netplay-log-the-state-checks.patch",
           "0030-netplay-bind-address-from-a-file.patch",
           "0031-sram-files-are-replaced-whole.patch",
           "0032-kms-wait-for-the-screen.patch",
           "0033-lume-turbo-on-x-and-y.patch",
           "0034-lume-border-on-the-black-bars.patch",
           "0035-lume-fps-counts-new-pictures.patch",
           "0036-lume-a-late-game-does-not-wait-for-the-screen.patch",
           "0037-lume-rgui-title-as-written.patch",
           "0038-lume-a-repeated-picture-is-not-sent-again.patch",
           "0041-netplay-fewer-states-when-they-are-big.patch",
           "0042-netplay-a-state-taken-during-a-stall.patch",
           "0043-netplay-the-console-ahead-slows-down-by-its-sound.patch",
           "0044-netplay-a-state-for-the-other-console-is-packed-fast.patch",
           "0045-lume-the-button-profile-of-a-game.patch",
           "0046-lume-a-path-is-not-saved-from-the-root.patch",
           "0047-lume-dark-lines-over-the-picture.patch"]


def test_netplay_connect_joins_without_reload_only_for_netpacket_cores():
    # 0024 (lume-link 5.8): the member of an automatic match joins the host in place, as the
    # menu's "connect to a room" does for netpacket cores; input-sync cores are refused
    text = (APORT / "0024-netplay-connect-network-command.patch").read_text()
    assert re.findall(r"^\+\+\+ b/(\S+)", text, re.M) == ["command.c", "command.h"]
    assert '+   { "NETPLAY_CONNECT", command_netplay_connect, "<host address> [<port>]"},' in text
    assert "RARCH_NETPLAY_CTL_USE_CORE_PACKET_INTERFACE" in text
    assert "+            || !command_event(CMD_EVENT_NETPLAY_INIT_DIRECT, (void*)hostname))" in text
    assert "command_event(CMD_EVENT_NETPLAY_INIT_DIRECT_DEFERRED" not in text  # no reload path
    assert '"NETPLAY_CONNECT OK %s %lu\\n"' in text
    assert '"NETPLAY_CONNECT ERROR %s\\n"' in text
    removed = [l for l in text.splitlines() if l.startswith("-") and not l.startswith("---")]
    assert removed == []


def test_netplay_bind_hosts_on_one_address_without_discovery():
    # 0025 (lume-link D11): LUME_NETPLAY_BIND binds the host to the cable address, never any
    text = (APORT / "0025-netplay-host-bind-address.patch").read_text()
    assert re.findall(r"^\+\+\+ b/(\S+)", text, re.M) == ["network/netplay/netplay_frontend.c"]
    assert '+      const char *env = getenv("LUME_NETPLAY_BIND");' in text
    assert "+      if (!server && !is_mitm && !bind_addr)" in text   # no fallback to any
    assert "+   if (!server && !is_mitm && !bind_addr && addr->ai_family == AF_INET6)" in text
    assert "+      if (!netplay->mitm_handler && !lume_netplay_bind())" in text


def test_netplay_bind_from_a_file_never_falls_back_to_any_address():
    # 0030 (lume-link D11): the address of a host that starts in the running game
    text = (APORT / "0030-netplay-bind-address-from-a-file.patch").read_text()
    assert re.findall(r"^\+\+\+ b/(\S+)", text, re.M) == ["network/netplay/netplay_frontend.c"]
    assert "+   if (bind_addr && *bind_addr == '/')" in text
    empty = text.split("+   if (bind_addr && !*bind_addr)", 1)[1].split("+   }", 1)[0]
    assert "+      return false;" in empty


CATCH_UP = "0026-netplay-catch-up-ends-with-the-connection.patch"


def test_netplay_catch_up_ends_with_the_connection():
    # 0026 (lume-link 9.8): a client that lost its host kept the catch-up's non-blocking state
    # (no frame limiter) and ran the game alone at hundreds of fps; deinit_netplay ends it
    text = (APORT / CATCH_UP).read_text()
    assert re.findall(r"^\+\+\+ b/(\S+)", text, re.M) == ["network/netplay/netplay_frontend.c"]
    assert "@@ -9068,6 +9068,21 @@ void deinit_netplay(void)" in text
    assert "+      if (netplay->catch_up)" in text
    assert "+         if (!(runloop_state_get_ptr()->flags & RUNLOOP_FLAG_FASTMOTION))" in text
    assert "+            input_state_get_ptr()->flags &= ~INP_FLAG_NONBLOCKING;" in text
    assert "+            driver_set_nonblock_state();" in text
    removed = [l for l in text.splitlines() if l.startswith("-") and not l.startswith("---")]
    assert removed == []


@pytest.mark.skipif(not SRC.exists() or shutil.which("patch") is None,
                    reason="needs the cached RetroArch tarball and patch(1)")
def test_catch_up_is_cleared_in_deinit_before_the_state_is_freed(tmp_path: Path):
    name = "network/netplay/netplay_frontend.c"
    with tarfile.open(SRC) as tar:
        member = tar.getmember(f"RetroArch-1.22.2/{name}")
        member.name = name
        tar.extract(member, tmp_path, filter="data")
    for patch in ["0025-netplay-host-bind-address.patch", CATCH_UP]:
        r = subprocess.run(["patch", "-p1", "--no-backup-if-mismatch", "-i", str(APORT / patch)],
                           cwd=tmp_path, capture_output=True, text=True)
        assert r.returncode == 0, f"{patch}: {r.stdout}{r.stderr}"
    source = (tmp_path / name).read_text()
    deinit = source.split("\nvoid deinit_netplay(void)\n{", 1)[1].split("\n}\n", 1)[0]
    assert deinit.index("if (netplay->catch_up)") < deinit.index("netplay_free(netplay);")
    # upstream sets the flag in one place only, the catch-up of the input-sync post-frame
    assert source.count("input_state_get_ptr()->flags |= INP_FLAG_NONBLOCKING;") == 1


def test_status_never_copies_a_null_system_id():
    # 0022 (lume-gpu 5.11, 2026-12-07; 0019 on feature/lume-gpu): a core without its .info file
    # has no system_id, and GET_STATUS (asked by lume-logd every sample) crashed RetroArch with
    # strlcpy(NULL)
    text = (APORT / "0022-status-without-system-id.patch").read_text()
    assert "+      if (core_info && core_info->system_id)" in text
    assert "+      else if (runloop_st->system.info.library_name)" in text


def test_a_read_only_pad_is_still_opened():
    # 0015 (device-fixes D16, 2026-11-18): the pads are 0640 for the games; upstream opened
    # them only with O_RDWR and saw no pad at all, so no game read the buttons
    text = (APORT / "0015-udev-joypad-read-only-fallback.patch").read_text()
    assert "+      fd = open(path, O_RDONLY | O_NONBLOCK);" in text
TOUCHED = ["menu/cbs/menu_cbs_ok.c", "intl/msg_hash_us.h", "intl/msg_hash_pt_br.h",
           "intl/msg_hash_es.h", "audio/drivers/alsa.c", "command.c",
           "gfx/widgets/gfx_widget_volume.c", "menu/menu_setting.c", "configuration.c",
           "configuration.h", "retroarch.c", "runloop.c", "audio/audio_driver.c", "msg_hash.c",
           "command.h", "gfx/gfx_widgets.c", "gfx/gfx_widgets.h", "menu/menu_driver.c",
           "menu/menu_driver.h", "input/drivers_joypad/udev_joypad.c",
           "audio/drivers/alsathread.c", "audio/audio_driver.h", "menu/menu_displaylist.c",
           "gfx/drivers/gl2.c", "gfx/drivers_context/drm_ctx.c",
           "network/netplay/netplay_frontend.c", "network/netplay/netplay_private.h",
           "save.c", "input/input_driver.c", "input/input_remapping.h", "libretro-common/file/file_path.c",
           "libretro-common/file/config_file.c", "gfx/video_driver.c",
           "menu/drivers/rgui.c", "gfx/video_thread_wrapper.c", "gfx/video_thread_wrapper.h"]


def test_frame_dmabuf_patch_is_off_unless_asked_and_touches_only_the_frame_path():
    # 0023 (lume-gpu 4.14, D15 (b)): the kms context gets the GL driver's EGLImage frame path,
    # only with LUME_FRAME_DMABUF=1; the GL driver only skips its clear for those images
    text = (APORT / "0023-kms-frame-dmabuf.patch").read_text()
    assert re.findall(r"^\+\+\+ b/(\S+)", text, re.M) == ["gfx/drivers/gl2.c",
                                                          "gfx/drivers_context/drm_ctx.c"]
    assert '+   const char *want        = getenv("LUME_FRAME_DMABUF");' in text
    assert '+   if (!drm || !want || !string_is_equal(want, "1"))' in text
    # only additions: the upstream NULL slots of the context table stay as the #else branch
    removed = [l for l in text.splitlines() if l.startswith("-") and not l.startswith("---")]
    assert removed == []


def test_patches_are_listed_in_order_with_matching_checksums():
    sources = re.search(r'^source="(.*?)"', APKBUILD, re.M | re.S).group(1).split()
    listed = [s for s in sources if s.endswith(".patch")]
    assert listed == ["config.patch"] + PATCHES
    sums = dict(reversed(line.split()) for line in
                re.search(r'^sha512sums="(.*?)"', APKBUILD, re.M | re.S).group(1).split("\n") if line.strip())
    for name in ["config.patch"] + PATCHES:
        assert sums[name] == hashlib.sha512((APORT / name).read_bytes()).hexdigest(), name


def test_pkgrel_is_high_so_the_local_package_wins():
    assert int(re.search(r"^pkgrel=(\d+)", APKBUILD, re.M).group(1)) >= 100


def test_wifi_and_bluetooth_menus_are_built():
    # usb-device-access D11: the Wi-Fi (nmcli) and Bluetooth (bluetoothctl) drivers
    build = re.search(r"^build\(\) \{(.*?)^\}", APKBUILD, re.S | re.M).group(1)
    assert "--enable-wifi" in build and "--enable-bluetooth" in build
    assert "--disable-wifi" not in build and "--disable-bluetooth" not in build
    assert "--disable-ssl" in build


def test_network_commands_listen_on_localhost_only():
    # usb-device-access D11: with Wi-Fi, UDP 55355 must not be reachable from the network
    text = (APORT / "0009-network-commands-on-localhost.patch").read_text()
    assert '-   int fd = socket_init((void**)&res, port, NULL,' in text
    assert '+   int fd = socket_init((void**)&res, port, "127.0.0.1",' in text
    assert text.count("\n+") - text.count("\n+++") == 3 and text.count("\n-") - text.count("\n---") == 1


def test_confirmation_patch_only_touches_the_menu_item_and_the_message():
    text = (APORT / PATCHES[1]).read_text()
    assert "quit_press_twice" in text                       # follows the existing setting
    assert "generic_action_ok_command(CMD_EVENT_QUIT)" in text
    assert "MSG_PRESS_AGAIN_TO_QUIT" in text
    files = re.findall(r"^\+\+\+ b/(\S+)", text, re.M)
    assert files == TOUCHED[:4]
    # the message is reworded in the three shipped languages
    assert "Press again to shut down..." in text
    assert "Pressione novamente para desligar..." in text
    assert "Vuelve a pulsar para apagar..." in text


@pytest.mark.skipif(not SRC.exists() or shutil.which("patch") is None,
                    reason="needs the cached RetroArch tarball and patch(1)")
def test_patches_apply_in_order_to_the_pristine_source(tmp_path: Path):
    with tarfile.open(SRC) as tar:
        for name in TOUCHED:
            member = tar.getmember(f"RetroArch-1.22.2/{name}")
            member.name = name
            tar.extract(member, tmp_path, filter="data")
    for name in PATCHES:
        r = subprocess.run(["patch", "-p1", "--no-backup-if-mismatch", "-i", str(APORT / name)],
                           cwd=tmp_path, capture_output=True, text=True)
        assert r.returncode == 0, f"{name}: {r.stdout}{r.stderr}"
    quit_fn = (tmp_path / "menu/cbs/menu_cbs_ok.c").read_text()
    assert "static int action_ok_quit(" in quit_fn
    assert "STATIC_DEFAULT_ACTION_OK_CMD_FUNC(action_ok_quit," not in quit_fn
    assert '"Press again to shut down..."' in (tmp_path / "intl/msg_hash_us.h").read_text()
    # 0001 is still in effect after 0002
    assert '"Desligar"' in (tmp_path / "intl/msg_hash_pt_br.h").read_text()
    # 0003: the playback wait is bounded, the untimed wait is gone
    alsa = (tmp_path / "audio/drivers/alsa.c").read_text()
    assert "snd_pcm_wait(alsa->pcm, -1)" not in alsa
    assert "alsa->stalled ? 0 : ALSA_WRITE_TIMEOUT_MS" in alsa
    # 0004: GET_STATUS ends with the frame counter, after crc32 (logd cuts at ",crc32=");
    # 0017 puts the alsathread counter in between, so the frame counter stays last
    command = (tmp_path / "command.c").read_text()
    assert '",crc32=%lx,frames=%llu\\n"' in (APORT / "0004-status-frame-count.patch").read_text()
    status = command.split("bool command_get_status(command_t *cmd, const char* arg)\n{", 1)[1]
    status = status.split("\n}\n", 1)[0]
    assert (status.index('",crc32=%lx"') < status.index('",audio_short=%u"')
            < status.index('",frames=%llu\\n"'))
    assert status.index("if (audio_state_get_ptr()->lume_short_periods_counted)") < status.index(
        '",audio_short=%u"')
    # 0005: volume keys in 5% steps capped at 0 dB; the widget shows no dB; menu stops at 0 dB
    assert "level            = MIN(level, 100.0f);" in command
    # only the mixer volume (not touched) keeps the +12 dB cap
    assert command.count("MIN(new_volume, 12.0f)") == 1
    widget = (tmp_path / "gfx/widgets/gfx_widget_volume.c").read_text()
    assert '" dB"' not in widget and "+%.1f dB" not in widget
    assert "pow(10, new_volume / 40)" in widget
    assert "list, list_info, -80, 0, 1.0, true, true);" in (tmp_path / "menu/menu_setting.c").read_text()
    # 0006: the reset loads the distro defaults right after RetroArch's built-in ones
    ra = (tmp_path / "retroarch.c").read_text()
    reset = ra.split("case CMD_EVENT_MENU_RESET_TO_DEFAULT_CONFIG:", 1)[1].split("break;", 1)[0]
    assert reset.index("config_set_defaults(") < reset.index("config_load_distro_defaults();")
    assert 'getenv("LUME_RETROARCH_DEFAULTS")' in (tmp_path / "configuration.c").read_text()
    assert "bool config_load_distro_defaults(void);" in (tmp_path / "configuration.h").read_text()
    # 0007: menu changes and the volume keys mark the config dirty; the main loop saves it
    handler = (tmp_path / "menu/menu_setting.c").read_text().split(
        "static void general_write_handler(rarch_setting_t *setting)", 1)[1][:400]
    assert "config_mark_dirty();" in handler
    assert "config_mark_dirty();" in command.split("void command_event_set_volume(", 1)[1][:2000]
    assert "config_autosave_tick(current_time);" in (tmp_path / "runloop.c").read_text()
    cfg = (tmp_path / "configuration.c").read_text()
    tick = cfg.split("void config_autosave_tick(int64_t now)", 1)[1].split("\n}\n", 1)[0]
    assert "RUNLOOP_FLAG_OVERRIDES_ACTIVE" in tick and "config_save_on_exit" in tick
    # 0008 (3 dB headroom) was removed on 2026-11-13: 100% volume is 0 dB again
    drv = (tmp_path / "audio/audio_driver.c").read_text()
    assert "LUME_AUDIO_HEADROOM_DB" not in drv
    # 0010: under the launcher the quit item keeps the upstream wording and no confirmation
    msg = (tmp_path / "msg_hash.c").read_text()
    assert 'getenv("LUME_RETROARCH_QUIT")' in msg
    assert msg.index("lume_quit_returns_to_launcher())") < msg.index("#ifdef HAVE_LANGEXTRA\n   switch")
    assert "settings->bools.quit_press_twice && !lume_quit_returns_to_launcher()" in quit_fn
    # 0011: LUME_LEVEL draws the launcher's level line, a registered graphics widget
    assert '{ "LUME_LEVEL",       command_lume_level,' in (tmp_path / "command.h").read_text()
    assert "&gfx_widget_lume_level," in (tmp_path / "gfx/gfx_widgets.c").read_text()
    assert "extern const gfx_widget_t gfx_widget_lume_level;" in (tmp_path / "gfx/gfx_widgets.h").read_text()
    assert "#define LUME_LEVEL_DURATION 1500" in widget
    # 0019 (launcher-adjustments 2.4): three words draw the line as before, five add the risk
    # zone (from the zone percent up: the track in the risk color at 40%, the fill in it)
    level = command.split("bool command_lume_level(command_t *cmd, const char* arg)\n{", 1)[1]
    level = level.split("\n}\n", 1)[0]
    assert 'sscanf(arg, "%7s %u %x %u %x", side, &percent, &rgb, &zone, &risk)' in level
    assert "if (n != 3 && n != 5)" in level and "zone = LUME_LEVEL_NO_ZONE;" in level
    assert "gfx_widget_lume_level_show(string_is_equal(side, \"left\"), percent, rgb,\n            zone, risk);" in level
    assert "#define LUME_LEVEL_NO_ZONE 0xffffffffu" in (tmp_path / "gfx/gfx_widgets.h").read_text()
    frame = widget.split("static void gfx_widget_lume_level_frame(void* data, void *user_data)\n{", 1)[1]
    frame = frame.split("\n}\n", 1)[0]
    assert frame.index("state->track, NULL);") < frame.index("state->risk_track, NULL);")
    assert frame.index("state->fill, NULL);") < frame.index("state->risk_fill, NULL);")
    assert "x, video_height - filled, line_w, filled - zone_h," in frame
    assert "gfx_widget_lume_level_color(state->risk_track, risk, 0.4f);" in widget
    # 0012 (lume-hud-actions D14): only the reserve menu, a registered command and a graphics
    # widget that hides 3 s after the last command; the bar and the hint are the system's
    # (lume-menu) since 2026-11-17, so LUME_HUD and LUME_HINT are gone (launcher-adjustments
    # 10.1)
    h = (tmp_path / "command.h").read_text()
    lume = re.findall(r'\{ "(LUME_\w+)", +(\w+),', h)
    assert lume == [("LUME_LEVEL", "command_lume_level"), ("LUME_MENU", "command_lume_menu"),
                    ("LUME_PAD_MAP", "command_lume_pad_map")]
    assert "gfx_widget_lume_menu_show(arg);" in command
    gfx = (tmp_path / "gfx/gfx_widgets.c").read_text() + (tmp_path / "gfx/gfx_widgets.h").read_text()
    for gone in ("LUME_HUD", "LUME_HINT", "command_lume_hud", "command_lume_hint",
                 "gfx_widget_lume_hud", "gfx_widget_lume_hint", "GFX_WIDGET_LUME_"):
        assert gone not in command + h + gfx + widget, gone
    assert "&gfx_widget_lume_menu," in gfx
    assert "extern const gfx_widget_t gfx_widget_lume_menu;" in gfx
    assert "#define LUME_WIDGET_TIMEOUT 3000" in widget
    # "-" hides, so lume-run never sends a bare command (RetroArch reads past its end)
    assert 'string_is_equal(text, "-")' in widget
    # 0013 (device-fixes 9.9): lume_menu_lock is a registered key, off upstream-wise; locked
    # (a game of the command line), Back at the Quick Menu root resumes the game and the main
    # menu never stays on screen
    cfg = (tmp_path / "configuration.c").read_text()
    assert ('SETTING_BOOL("lume_menu_lock",                &settings->bools.lume_menu_lock, '
            'true, false, false);') in cfg
    assert "bool lume_menu_lock;" in (tmp_path / "configuration.h").read_text()
    assert "bool menu_lume_locked(void);" in (tmp_path / "menu/menu_driver.h").read_text()
    drv = (tmp_path / "menu/menu_driver.c").read_text()
    locked = drv.split("bool menu_lume_locked(void)\n{", 1)[1].split("\n}\n", 1)[0]
    for cond in ("settings->bools.lume_menu_lock", "GLOB_FLG_LAUNCHED_FROM_CLI",
                 "RUNLOOP_FLAG_CORE_RUNNING", "RARCH_CTL_IS_DUMMY_CORE"):
        assert cond in locked, cond
    cancel = drv.split("int generic_menu_entry_action(", 1)[1].split("case MENU_ACTION_CANCEL:", 1)[1]
    cancel = cancel.split("case MENU_ACTION_OK:", 1)[0]
    assert cancel.index("menu_lume_locked()") < cancel.index("command_event(CMD_EVENT_RESUME, NULL);")
    assert cancel.index("command_event(CMD_EVENT_RESUME, NULL);") < cancel.index("cbs->action_cancel(")
    assert "MENU_ENUM_LABEL_CONTENT_SETTINGS" in cancel
    loop = (tmp_path / "runloop.c").read_text()
    barrier = loop.split("/* Iterate the menu driver for one frame. */", 1)[1]
    assert barrier.index("menu_lume_locked()") < barrier.index(
        "if (menu_st->flags & MENU_ST_FLAG_PENDING_QUICK_MENU)")
    assert "menu_driver_ctl(RARCH_MENU_CTL_SET_PENDING_QUICK_MENU, NULL);" in barrier[:800]
    # 0014 (device-fixes 7.3, D9): stopped, the ALSA driver closes the stream (never pauses
    # it); a start opens nothing; the first write opens it again; pausing the game stops it
    stop = alsa.split("static bool alsa_stop(void *data)\n{", 1)[1].split("\n}\n", 1)[0]
    assert "alsa_free_pcm(alsa->pcm);" in stop and "alsa->pcm = NULL;" in stop
    assert "snd_pcm_pause(" not in alsa.split("typedef struct alsa\n", 1)[1]  # mic code is above
    start = alsa.split("static bool alsa_start(void *data, bool is_shutdown)\n{", 1)[1]
    start = start.split("\n}\n", 1)[0]
    assert "alsa_init_pcm" not in start and "alsa_reopen" not in start
    write = alsa.split("static ssize_t alsa_write(void *data, const void *buf_, size_t len)\n{", 1)[1]
    write = write.split("\n}\n", 1)[0]
    assert write.index("if (!alsa->pcm && !alsa_reopen(alsa))") < write.index("snd_pcm_writei")
    # the frame size is read after the reopen, from the stream it opened
    assert write.index("alsa_reopen(alsa)") < write.index("BYTES_TO_FRAMES(len")
    reopen = alsa.split("static bool alsa_reopen(alsa_t *alsa)\n{", 1)[1].split("\n}\n", 1)[0]
    assert "alsa->device, SND_PCM_STREAM_PLAYBACK" in reopen and "alsa->latency" in reopen
    avail = alsa.split("static size_t alsa_write_avail(void *data)\n{", 1)[1].split("\n}\n", 1)[0]
    assert avail.index("if (!alsa->pcm)") < avail.index("snd_pcm_avail(")
    assert "free(alsa->device);" in alsa
    pause = loop.split("void runloop_pause_checks(void)\n{", 1)[1].split("\n}\n", 1)[0]
    paused, resumed = pause.split("\n   if (is_paused)\n   {", 1)[1].split("\n   else\n", 1)
    assert "audio_driver_stop();" in paused
    assert "audio_driver_start" not in resumed                 # the first write opens it
    # 0016 (game-experience-tuning 7.6 a): the same for alsathread. The pause above calls the
    # generic audio_driver_stop, so it covers this driver too. Stopped, the worker closes the
    # stream and sleeps (no silence written, no busy loop); a start opens nothing; the first
    # write opens it again on the main thread and wakes the worker
    thr = (tmp_path / "audio/drivers/alsathread.c").read_text()
    playback = thr.split("typedef struct alsa_thread\n{", 1)[1]   # the microphone is above
    worker = playback.split("static void alsa_worker_thread(void *data)\n{", 1)[1]
    worker = worker.split("\n}\n", 1)[0]
    park = worker.split("if (alsa->park_request && !alsa->info.thread_dead)", 1)[1]
    park = park.split("continue;", 1)[0]
    assert park.index("alsa_free_pcm(alsa->info.pcm);") < park.index("alsa->parked = true;")
    assert "while (alsa->parked && !alsa->info.thread_dead)" in park
    assert "scond_wait(alsa->park_cond, alsa->info.cond_lock);" in park
    assert "alsa->parked = false" not in park                 # only the reopen clears it
    assert worker.index("continue;") < worker.index("snd_pcm_writei(")
    stop = playback.split("static bool alsa_thread_stop(void *data)\n{", 1)[1].split("\n}\n", 1)[0]
    assert "alsa->park_request = true;" in stop and "scond_wait_timeout(alsa->park_cond" in stop
    assert "fifo_clear(alsa->info.buffer);" in stop
    start = playback.split("static bool alsa_thread_start(void *data, bool is_shutdown)\n{", 1)[1]
    start = start.split("\n}\n", 1)[0]
    assert "alsa_init_pcm" not in start and "reopen" not in start and "park" not in start
    write = playback.split("static ssize_t alsa_thread_write(void *data, const void *s, size_t len)\n{",
                           1)[1].split("\n}\n", 1)[0]
    assert write.index("if (alsa->park_request && !alsa_thread_reopen(alsa))") < write.index(
        "fifo_write(")
    reopen = playback.split("static bool alsa_thread_reopen(alsa_thread_t *alsa)\n{", 1)[1]
    reopen = reopen.split("\n}\n", 1)[0]
    assert "alsa->device," in reopen and "alsa->latency" in reopen
    assert reopen.index("alsa_init_pcm(") < reopen.index("alsa->parked       = false;")
    assert "scond_broadcast(alsa->park_cond);" in reopen
    avail = playback.split("static size_t alsa_thread_write_avail(void *data)\n{", 1)[1]
    avail = avail.split("\n}\n", 1)[0]
    assert avail.index("if (alsa->park_request)") < avail.index("FIFO_WRITE_AVAIL(")
    free_fn = playback.split("static void alsa_thread_free(void *data)\n{", 1)[1].split("\n}\n", 1)[0]
    # a parked worker is woken before the join, or the free would hang
    assert free_fn.index("scond_broadcast(alsa->park_cond);") < free_fn.index(
        "alsa_thread_free_info_members(")
    assert "free(alsa->device);" in free_fn and "scond_free(alsa->park_cond);" in free_fn
    # 0017 (7.6 b): padded periods are counted once primed, reported by GET_STATUS
    assert "volatile unsigned lume_short_periods;" in (tmp_path / "audio/audio_driver.h").read_text()
    count = worker.split("if (fifo_size < alsa->info.stream_info.period_size)", 1)[1]
    assert count.index("audio_st->lume_short_periods++;") < count.index("primed = true;")
    assert count.index("primed = true;") < count.index("memset(buf + fifo_size, 0,")
    assert "lume_short_periods_counted = true;" in playback
    assert "lume_short_periods_counted = false;" in free_fn
    # 0018 (launcher-adjustments 7.2): the output behind "default" can change (a Bluetooth
    # headset). A write error no longer ends the worker: the stream is lost, the fifo still
    # drained (a blocking write never waits on a dead device); a changed ALSA configuration or
    # a lost stream asks the main loop to reinitialize the driver; a reopen at another rate or
    # format is closed instead of played
    assert "volatile bool lume_reroute;" in (tmp_path / "audio/audio_driver.h").read_text()
    assert "break;" not in worker.split("snd_pcm_writei(", 1)[1]
    lost = worker.split("if (alsa->lost)\n", 1)[1].split("continue;", 1)[0]
    assert lost.index("fifo_read(") < lost.index("scond_signal(alsa->info.cond);")
    assert "alsa_thread_reroute(" in lost and "retro_sleep(" in lost
    assert worker.index("if (alsa->lost)\n") < worker.index("snd_pcm_writei(")
    failed = worker.split("if (frames < 0)\n", 1)[1].split("continue;", 1)[0]
    assert "alsa_free_pcm(alsa->info.pcm);" in failed and "alsa->lost      = true;" in failed
    route = playback.split("static bool alsa_thread_route_changed(", 1)[1].split("\n}\n", 1)[0]
    assert "ALSA_THREAD_ROUTE_CHECK_US" in route and "snd_config_update() > 0" in route
    assert "rate != alsa->rate" in reopen and "has_float != alsa->has_float" in reopen
    assert reopen.index("lume_reroute") < reopen.index("alsa_init_pcm(")
    assert "alsa->lost         = false;" in reopen
    assert free_fn.index("alsa_thread_free_info_members(") < free_fn.index("lume_reroute = false;")
    iterate = loop.split("int runloop_iterate(void)\n{", 1)[1].split("\n}\n", 1)[0]
    hook = iterate.split("if (audio_st->lume_reroute)", 1)[1].split("}", 1)[0]
    assert hook.index("audio_st->lume_reroute = false;") < hook.index(
        "command_event(CMD_EVENT_AUDIO_REINIT, NULL);")
    # 0020 (launcher-adjustments 12.5): a slot change by network command still sets the slot
    # but shows no notice (neither the text nor the slot widget); a bound hotkey keeps both
    slot = loop.split("/* Check save state slot hotkeys */", 1)[1].split("old_slot_increase = slot_increase;", 1)[0]
    by_cmd = slot.split("#ifdef HAVE_COMMAND", 1)[1].split("#endif", 1)[0]
    assert "input_st->command[j]->state[RARCH_STATE_SLOT_PLUS]" in by_cmd
    assert "input_st->command[j]->state[RARCH_STATE_SLOT_MINUS]" in by_cmd
    quiet = slot.split("if (check && lume_slot_by_command)", 1)[1].split("else if (check)", 1)[0]
    # configuration_set_int expands to a braced block: the branch needs its own braces, or the
    # else that follows has no if (the first build of 0020 failed on this)
    assert quiet.split() == ["{", "configuration_set_int(settings,", "settings->ints.state_slot,",
                             "state_slot);", "}"]
    shown = slot.split("else if (check)", 1)[1]
    assert shown.index("configuration_set_int(") < shown.index("msg_hash_to_str(MSG_STATE_SLOT)")
    assert "gfx_widget_state_slot_show(" in shown and "runloop_msg_queue_push(msg" in shown
    # no notification setting gates the upstream notice, so the advanced mode (8.2) turning
    # RetroArch's notices back on cannot bring it back
    assert "notification_show" not in slot
    # 0021 (launcher-adjustments 9.1 (b), 8.2): lume_language_from_launcher is a registered
    # key, off upstream-wise; on, the User Interface list leaves the Language item out
    cfg = (tmp_path / "configuration.c").read_text()
    assert ('SETTING_BOOL("lume_language_from_launcher",   '
            '&settings->bools.lume_language_from_launcher, true, false, false);') in cfg
    assert "bool lume_language_from_launcher;" in (tmp_path / "configuration.h").read_text()
    ui = (tmp_path / "menu/menu_displaylist.c").read_text().split(
        "case DISPLAYLIST_USER_INTERFACE_SETTINGS_LIST:", 1)[1].split("menu_displaylist_build_info", 2)[1]
    hidden = ui.split("case MENU_ENUM_LABEL_USER_LANGUAGE:", 1)[1].split("break;", 1)[0]
    assert "settings->bools.lume_language_from_launcher" in hidden
    assert "build_list[i].checked = false;" in hidden
    # the only menu item of user_language in this RetroArch
    assert (tmp_path / "menu/menu_displaylist.c").read_text().count("MENU_ENUM_LABEL_USER_LANGUAGE,") == 1
    # 0023 (lume-gpu 4.14, D15 (b)): the kms context fills the two image buffer slots of its
    # driver table (GLES with EGL only), right after get_proc_address and before show_mouse
    ctx = (tmp_path / "gfx/drivers_context/drm_ctx.c").read_text()
    table = ctx.split("const gfx_ctx_driver_t gfx_ctx_drm = {", 1)[1].split("};", 1)[0]
    slots = table.split("egl_get_proc_address,", 1)[1].split('"kms",', 1)[0]
    assert slots.split() == ["#else", "NULL,", "#endif",
                             "#if", "defined(HAVE_EGL)", "&&", "defined(HAVE_OPENGLES)",
                             "gfx_ctx_drm_image_buffer_init,", "gfx_ctx_drm_image_buffer_write,",
                             "#else", "NULL,", "NULL,", "#endif", "NULL,"]
    write = ctx.split("static bool gfx_ctx_drm_image_buffer_write(", 1)[1].split("\n}\n", 1)[0]
    # the last buffer is fenced before a buffer's own fence is waited, and the wait comes
    # before the CPU writes the frame; the wait is bounded
    assert write.index("last->fence = drm->lume_create_sync(") < write.index("drm->lume_wait_sync(")
    assert write.index("drm->lume_wait_sync(") < write.index("memcpy(b->map")
    assert "#define LUME_FRAME_WAIT_NS 100000000ull" in ctx
    # one copy per row at the buffer's own pitch, never past the res x res buffer
    assert "if (width > drm->lume_res)" in write and "if (height > drm->lume_res)" in write
    assert "memcpy(b->map + (size_t)y * b->pitch," in write
    # the buffers match the GL driver's texture size, so its texture coordinates hold
    assert "drm->lume_res       = video->input_scale * RARCH_SCALE_BASE;" in ctx
    # all the buffers of the driver's textures are had before it gives up its own upload: one refused
    # gives the others back and says no, so the screen never stays without a picture
    init = ctx.split("static bool gfx_ctx_drm_image_buffer_init(", 1)[1].split("\n}\n", 1)[0]
    loop = init.split("for (i = 0; i < LUME_FRAME_FIRST; i++)", 1)[1]
    assert loop.index("!lume_frame_alloc(drm, &drm->lume_frames[i], video->rgb32)") < loop.index("lume_frames_free(drm);")
    assert loop.index("lume_frames_free(drm);") < loop.index("return false;") < loop.index("return true;")
    assert "#define LUME_FRAME_FIRST   4" in ctx
    assert re.search(r"gl->textures += 4;", (tmp_path / "gfx/drivers/gl2.c").read_text())
    # the driver binds an image once, at its first frame
    assert "fresh    = !b->bound;" in write and "return fresh;" in write
    # freed while the EGL display and the DRM file are still there
    destroy = ctx.split("static void gfx_ctx_drm_destroy_resources(", 1)[1].split("\n}\n", 1)[0]
    assert destroy.index("lume_frames_free(drm);") < destroy.index("egl_destroy(&drm->egl);")
    assert destroy.index("lume_frames_free(drm);") < destroy.index("free_drm_resources(drm);")
    gl2 = (tmp_path / "gfx/drivers/gl2.c").read_text()
    size = gl2.split("static void gl2_update_input_size(", 1)[1].split("\n}\n", 1)[0]
    assert size.index("GL2_CHAIN_FLAG_EGL_IMAGES))\n         clear = false;") < size.index(
        "if (clear)")


@pytest.mark.skipif(not SRC.exists(), reason="needs the cached RetroArch tarball")
def test_menu_lock_keys_exist_in_the_pinned_source():
    # device-fixes 9.9: every key of the lock and of its second barrier (the "*" lines of
    # retroarch-core.keys, "lock" since launcher-adjustments 8.2) and of the Advanced mode's
    # notifications is a config key of RetroArch 1.22.2, so none is silently ignored
    share = REPO_ROOT / "aports/lume-retroarch-cfg/files/usr/share/lume"
    keys = (share / "retroarch-core.keys").read_text()
    advanced = (share / "retroarch-lume-advanced.cfg").read_text()
    names = re.findall(r"^lock (\w+)=", keys, re.M) + ["quit_on_close_content"]
    assert len(names) == 21
    names += [k for k in re.findall(r"^(\w+) = ", advanced, re.M) if k != "lume_menu_lock"]
    assert len(names) == 30
    with tarfile.open(SRC) as tar:
        cfg = tar.extractfile("RetroArch-1.22.2/configuration.c").read().decode()
    for name in names:
        assert re.search(rf'SETTING_(BOOL|UINT)\("{name}",', cfg), name


def test_quit_label_patch_keeps_the_three_languages():
    text = (APORT / "0010-quit-label-follows-the-frontend.patch").read_text()
    assert re.findall(r"^\+\+\+ b/(\S+)", text, re.M) == ["msg_hash.c", "menu/cbs/menu_cbs_ok.c"]
    for words in ('"Quit"', '"Sair"', '"Cerrar RetroArch"', "volta à lista de jogos",
                  "go back to the game list", "vuelve a la lista de juegos"):
        assert words in text, words
    # the frontend script sets the variable only when the launcher opens RetroArch
    script = (REPO_ROOT / "aports/lume-core/files/usr/libexec/lume/frontends/retroarch").read_text()
    assert "LUME_RETROARCH_QUIT=launcher" in script


def test_volume_curve_steps_and_cap():
    # the curve in patch 0005: dB = 40 * log10(level / 100), level 0 = -80 dB, 5% steps
    import math

    def level_to_db(level):
        return -80.0 if level < 2.5 else 40 * math.log10(level / 100)

    def db_to_level(db):
        return 0.0 if db <= -80 else 100 * 10 ** (db / 40)

    def press(db, up):
        level = math.floor(min(db_to_level(db), 100) / 5 + 0.5) * 5 + (5 if up else -5)
        return level_to_db(min(max(level, 0), 100))

    assert level_to_db(100) == 0 and round(level_to_db(50), 1) == -12.0
    db = -80.0
    for _ in range(25):                     # 20 presses reach the top, then it stays there
        db = press(db, up=True)
    assert db == 0
    assert round(db_to_level(press(12.0, up=False))) == 95   # an old +12 dB joins the grid
    assert round(db_to_level(press(-29.5, up=True))) == 25    # -29.5 dB is ~18% -> 20% -> 25%


def test_alsa_close_patch_touches_only_the_driver_and_the_pause():
    text = (APORT / "0014-alsa-close-the-stream-while-paused.patch").read_text()
    assert re.findall(r"^\+\+\+ b/(\S+)", text, re.M) == ["audio/drivers/alsa.c", "runloop.c"]
    assert "-      int ret = snd_pcm_pause(alsa->pcm, 1);" in text
    assert "snd_pcm_pause(" not in "".join(ln for ln in text.splitlines(True) if ln.startswith("+"))
    assert "[ALSA] Stream closed while stopped." in text and "[ALSA] Stream opened again." in text


def test_alsathread_patches_touch_only_the_driver_and_the_status():
    # game-experience-tuning 7.6: 0016 is alsathread only (the pause already stops any driver,
    # 0014); 0017 adds the counter to the driver state and the GET_STATUS reply
    close = (APORT / "0016-alsathread-close-the-stream-while-stopped.patch").read_text()
    assert re.findall(r"^\+\+\+ b/(\S+)", close, re.M) == ["audio/drivers/alsathread.c"]
    assert "[ALSA] Stream closed while stopped." in close and "[ALSA] Stream opened again." in close
    added = "".join(ln for ln in close.splitlines(True) if ln.startswith("+"))
    assert "snd_pcm_pause(" not in added and "usleep" not in added and "sleep(" not in added
    count = (APORT / "0017-alsathread-count-short-periods.patch").read_text()
    assert re.findall(r"^\+\+\+ b/(\S+)", count, re.M) == [
        "audio/audio_driver.h", "audio/drivers/alsathread.c", "command.c"]
    # the microphone worker (mic->info) is not touched
    assert "mic->" not in close and "mic->" not in count
    # 0018 (launcher-adjustments 7.2): the driver, its state flag and the main-loop hook only
    follow = (APORT / "0018-alsathread-follow-the-output.patch").read_text()
    assert re.findall(r"^\+\+\+ b/(\S+)", follow, re.M) == [
        "audio/audio_driver.h", "audio/drivers/alsathread.c", "runloop.c"]
    assert "mic->" not in follow
    added = "".join(ln for ln in follow.splitlines(True) if ln.startswith("+"))
    # the reinit is the main loop's (never from the driver's thread), the check is bounded
    assert "command_event(" not in added.split("+++ b/runloop.c", 1)[0]
    assert "command_event(CMD_EVENT_AUDIO_REINIT, NULL);" in added.split("+++ b/runloop.c", 1)[1]
    assert "#define ALSA_THREAD_ROUTE_CHECK_US 1000000" in added
    assert "#define ALSA_THREAD_LOST_WAIT_US 3000000" in added


KERNEL = cache_dir() / f"src/linux-{KERNEL_VERSION}/sound/soc"


@pytest.mark.skipif(not (KERNEL / "soc-pcm.c").exists(), reason="needs the cached kernel source")
def test_dapm_powers_down_only_when_the_stream_is_freed():
    # The premise of 0014 (D9): ASoC powers the playback path down (with the speaker
    # amplifier) only when the hardware parameters are freed (hw_free or close), never on a
    # trigger (pause, drop, underrun). The GA36 codec components skip the power-down delay
    # (off at once); the R36S codec (rk817) keeps it (pmdown_time, 5 s by default).
    pcm = (KERNEL / "soc-pcm.c").read_text()
    clean = pcm.split("static int soc_pcm_hw_clean(", 1)[1].split("\n}\n", 1)[0]
    assert "snd_soc_dapm_stream_stop(rtd, substream->stream);" in clean
    assert pcm.count("snd_soc_dapm_stream_stop(") == 1
    trigger = pcm.split("static int soc_pcm_trigger(", 1)[1].split("\n}\n", 1)[0]
    assert "dapm" not in trigger
    assert "static int pmdown_time = 5000;" in (KERNEL / "soc-core.c").read_text()
    for name in ("sunxi/sun8i-codec.c", "sunxi/sun8i-codec-analog.c", "sunxi/sun4i-i2s.c",
                 "codecs/simple-amplifier.c"):
        assert "use_pmdown_time" not in (KERNEL / name).read_text(), name
    assert ".use_pmdown_time = 1," in (KERNEL / "codecs/rk817_codec.c").read_text()


def test_quiet_slot_patch_touches_only_the_slot_notice():
    # launcher-adjustments 12.5: one file, one place (the state slot hotkey check), only
    # added lines; the upstream notice block is reached by the new "else if (check)"
    text = (APORT / "0020-quiet-state-slot-network-command.patch").read_text()
    assert re.findall(r"^\+\+\+ b/(\S+)", text, re.M) == ["runloop.c"]
    removed = [ln for ln in text.splitlines() if ln.startswith("-") and not ln.startswith("---")]
    assert removed == []
    added = "".join(ln for ln in text.splitlines(True) if ln.startswith("+") and not ln.startswith("+++"))
    assert "+      else if (check)\n" in added
    assert "runloop_msg_queue_push" not in added and "gfx_widget" not in added


def test_alsa_patch_only_bounds_the_playback_wait():
    text = (APORT / PATCHES[2]).read_text()
    assert re.findall(r"^\+\+\+ b/(\S+)", text, re.M) == ["audio/drivers/alsa.c"]
    assert "#define ALSA_WRITE_TIMEOUT_MS 500" in text
    assert "[ALSA] Playback stalled" in text                 # logd turns it into an event
    assert "[ALSA] Playback consuming again" in text
    # the microphone wait (mic->pcm) is not touched
    assert "mic->pcm" not in text


def test_the_fps_on_the_screen_counts_new_pictures():
    # 0035: a frame without a picture from the core repeats the last one and is not counted
    text = (APORT / "0035-lume-fps-counts-new-pictures.patch").read_text()
    assert re.findall(r"^\+\+\+ b/(\S+)", text, re.M) == ["gfx/video_driver.c"]
    assert "+   if (data)\n+      new_pictures++;" in text
    assert "+         last_fps     = TIME_TO_FPS(curr_time, new_time, new_pictures);" in text


def test_fewer_netplay_states_only_when_they_are_big(tmp_path):
    # 0041: the function of the patch, run with the sizes of the states; a match: tests/retroarch/netplay.py
    text = (APORT / "0041-netplay-fewer-states-when-they-are-big.patch").read_text()
    assert re.findall(r"^\+\+\+ b/(\S+)", text, re.M) == ["network/netplay/netplay_frontend.c",
                                                          "network/netplay/netplay_private.h"]
    added = [ln[1:] for ln in text.splitlines() if ln.startswith("+") and not ln.startswith("+++")]
    start = next(i for i, ln in enumerate(added) if ln.startswith("static size_t netplay_lume_state_slots"))
    code = "\n".join(added[start:added.index("}", start) + 1])
    defines = "\n".join(ln for ln in added if ln.startswith("#define NETPLAY_LUME"))
    (tmp_path / "t.c").write_text(
        "#include <stdint.h>\n#include <stdio.h>\n#include <stdlib.h>\n#define NETPLAY_MAX_STALL_FRAMES 60\n"
        "#define MAX(a, b) ((a) > (b) ? (a) : (b))\n"
        f"{defines}\n{code}\nint main(int n, char **v)\n{{\n   int i;\n   for (i = 1; i < n; i++)\n"
        '      printf("%u ", (unsigned)netplay_lume_state_slots(strtoul(v[i], NULL, 10) * 1024, 124));\n   return 0;\n}\n')
    subprocess.run(["cc", "-Wall", "-Werror", "-o", str(tmp_path / "t"), str(tmp_path / "t.c")], check=True)
    sizes = ["0", "1", "1024", "2048", "4352", "16384"]      # KB; 0 is a size not known yet
    out = subprocess.run([str(tmp_path / "t"), *sizes], capture_output=True, text=True, check=True).stdout.split()
    assert out == ["124", "124", "124", "32", "16", "16"]
    # every place that counted on the 60 frames of upstream takes the new number (the packet buffer keeps it)
    assert text.count("-") and len(re.findall(r"^-.*NETPLAY_MAX_STALL_FRAMES", text, re.M)) == 3
    assert "!(netplay->quirks & NETPLAY_QUIRK_INITIALIZATION))" in text
    # a shared state is freed once
    assert "+      for (i = netplay->state_slots; i < netplay->buffer_size; i++)\n+         netplay->buffer[i].state = NULL;" in text


def test_a_state_taken_during_a_stall_advances_the_frame():
    # 0042: the match that shows it is tests/retroarch/netplay.py
    text = (APORT / "0042-netplay-a-state-taken-during-a-stall.patch").read_text()
    assert re.findall(r"^\+\+\+ b/(\S+)", text, re.M) == ["network/netplay/netplay_frontend.c"]
    assert "+   if (!stalled || lume_jumped)" in text
    assert "+       || netplay->self_frame_count < netplay->run_frame_count)" in text


def test_the_console_ahead_slows_down_only_in_a_match():
    # 0043: the matches that show it are in tests/retroarch/netplay_pace.py
    text = (APORT / "0043-netplay-the-console-ahead-slows-down-by-its-sound.patch").read_text()
    assert "src_data.ratio           = audio_st->src_ratio_curr * lume_audio_stretch;" in text
    # 1.0 changes nothing: at the start, when nobody else plays, and when the match ends
    assert "+double lume_audio_stretch = 1.0;" in text
    assert re.search(r"^\+      lume_audio_stretch  = 1\.0;\n\+      return;", text, re.M)
    assert "+   lume_audio_stretch = 1.0;\n \n    if (netplay)\n    {\n" in text
    # never slower than the R36S is by itself, to follow its screen
    most = float(re.search(r"LUME_PACE_MAX +([\d.]+)", text)[1])
    skew = re.search(r'^audio_max_timing_skew = "([\d.]+)"', (APORT.parent / "lume-retroarch-cfg/files/usr/share/lume/retroarch-r36s.cfg").read_text(), re.M)[1]
    assert most == float(skew)


def test_the_state_for_the_other_console_is_packed_at_level_1():
    text = (APORT / "0044-netplay-a-state-for-the-other-console-is-packed-fast.patch").read_text()
    # only zlib has a level: the stream that does not pack has no define()
    assert "+      if (ctrans->compression_stream && ret == NETPLAY_COMPRESSION_ZLIB)\n" in text
    assert '->define(ctrans->compression_stream, "level", 1);' in text


LATE = r"""
#include <math.h>
#include <stdbool.h>
#include <stdint.h>
#include <stdio.h>
typedef int64_t retro_time_t;
typedef struct { struct { float video_refresh_rate, audio_max_timing_skew; } floats; } settings_t;
static settings_t conf = {{59.021554f, 0.05f}};
static settings_t *config_get_ptr(void) { return &conf; }
%s
static int late(int frames, double step, double fps)
{
   static double now = 1000000.0;
   int i, n = 0;
   for (i = 0; i < frames; i++) { now += step; n += lume_video_is_late((retro_time_t)now, true, fps); }
   return n;
}
int main(void)
{
   printf("%%d ", late(600, 1e6 / 59.021554, 60.0));    /* paced by the screen */
   printf("%%d ", late(100, 1e6 / 45.0, 60.0));         /* 75%% of the speed */
   printf("%%d ", late(600, 1e6 / 60.0, 60.0));         /* a little faster than the screen */
   conf.floats.video_refresh_rate = 55.130680f;
   printf("%%d ", late(600, 1e6 / 60.0, 60.0));         /* a slower screen does not make it late */
   printf("%%d ", late(100, 1e6 / 55.130680, 60.0));    /* held by that screen */
   printf("%%d\n", lume_video_is_late(0, false, 60.0)); /* menu, pause, fast forward */
   return 0;
}
"""


def test_a_late_game_does_not_wait_for_the_screen(tmp_path):
    # 0036: the clock of the patch, run with the rates of both screens
    text = (APORT / "0036-lume-a-late-game-does-not-wait-for-the-screen.patch").read_text()
    assert re.findall(r"^\+\+\+ b/(\S+)", text, re.M) == ["gfx/video_driver.c", "gfx/drivers_context/drm_ctx.c"]
    added = [ln[1:] for ln in text.splitlines() if ln.startswith("+") and not ln.startswith("+++")]
    start = next(i for i, ln in enumerate(added) if ln.startswith("static bool lume_video_is_late"))
    code = "\n".join(added[start:added.index("}", start) + 1])
    (tmp_path / "t.c").write_text(LATE % code)
    subprocess.run(["cc", "-Wall", "-Werror", "-o", str(tmp_path / "t"), str(tmp_path / "t.c"), "-lm"], check=True)
    out = subprocess.run([str(tmp_path / "t")], capture_output=True, text=True, check=True).stdout.split()
    on_time, slow, recovering, own_rate, held, off = map(int, out)
    assert on_time == 0
    assert slow >= 97            # late from the second or third frame on
    assert recovering < 150      # pays the two frames of debt and waits again
    assert own_rate == 0
    assert held > 80
    assert off == 0
    # a frame that repeats the picture is left out only when the screen has the last one
    assert "if (lume_video_late && !data && !lume_video_dropped && skipped < 3)" in text
