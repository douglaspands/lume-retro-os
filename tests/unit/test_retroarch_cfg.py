"""Fixed RetroArch configuration (retroarch-lume.cfg = system name, not a theme name)."""

import hashlib
import re
import shutil
import subprocess
from pathlib import Path

import pytest

from lume_tool.paths import REPO_ROOT

CFG = (REPO_ROOT / "aports/lume-retroarch-cfg/files/usr/share/lume/retroarch-lume.cfg").read_text()


FACTORY = (REPO_ROOT / "aports/lume-retroarch-cfg/files/usr/share/lume/factory/retroarch/retroarch.cfg").read_text()


def _keys(text):
    # a core option key may have "-" and "." (prboom-resolution); retroarch.cfg keys never do
    return set(re.findall(r"^([A-Za-z0-9_.-]+) = ", text, re.M))


def test_default_menu_and_official_assets():
    # the simple menu (the user, 2026-12-28: RetroArch at its minimum); a card that has "ozone"
    # recorded gets the new value once, as every changed factory line
    assert 'menu_driver = "rgui"' in FACTORY
    assert 'menu_linear_filter = "false"' in FACTORY
    assert 'assets_directory = "/usr/share/libretro/assets"' in CFG
    assert "xmb_" not in CFG + FACTORY
    packages = (REPO_ROOT / "rootfs/packages.txt").read_text().split()
    assert "retroarch-assets" in packages
    assert not [p for p in packages if "theme" in p]


def test_the_image_drops_only_the_pictures_lume_never_shows(tmp_path):
    from lume_tool.rootfs import _ROOTFS_SCRIPT

    step = _ROOTFS_SCRIPT[_ROOTFS_SCRIPT.index("assets=$R"):_ROOTFS_SCRIPT.index("# Manifest:")]
    step = step.replace("{{", "{").replace("}}", "}")
    assets = tmp_path / "usr/share/libretro/assets"
    kept = ["xmb/monochrome/png/menu_info.png", "ozone/regular.ttf", "ozone/bold.ttf", "pkg/osd-font.ttf",
            "rgui/font/a.bin", "glui/font.ttf", "fonts/a.ttf", "sounds/ok.ogg", "COPYING"]
    for f in [*kept, "wallpapers/a.png", "branding/a.png", "xmb/systematic/png/bg.png", "xmb/flatui/a.png"]:
        (assets / f).parent.mkdir(parents=True, exist_ok=True)
        (assets / f).write_text("x")
    run = ["sh", "-ec", f"R={tmp_path}\n{step}"]
    subprocess.run(run, check=True)
    assert sorted(str(p.relative_to(assets)) for p in assets.rglob("*") if p.is_file()) == sorted(kept)
    (assets / "ozone/regular.ttf").unlink()      # a new version that moved a file stops the build
    assert subprocess.run(run, capture_output=True).returncode != 0


def test_the_menu_has_the_colors_of_lume():
    share = REPO_ROOT / "aports/lume-retroarch-cfg/files/usr/share/lume"
    assert 'rgui_menu_color_theme = "0"' in FACTORY   # 0: the colors of the file below
    assert 'rgui_menu_theme_preset = "/usr/share/lume/rgui-lume.cfg"' in FACTORY
    preset = dict(re.findall(r'^rgui_(\w+)_color = "0xFF([0-9A-F]{6})"$', (share / "rgui-lume.cfg").read_text(), re.M))
    theme = REPO_ROOT / "aports/lume-launcher-data/files/usr/share/lume/themes/lume/theme.toml"
    lume = {}
    for key, value in re.findall(r'^(\w+) = "#([0-9A-Fa-f]{6})"', theme.read_text(), re.M):
        lume.setdefault(key, value.upper())           # the first is the general one
    want = {"entry_normal": "fg", "entry_hover": "accent", "title": "accent", "bg_dark": "bg", "bg_light": "bg",
            "border_dark": "panel_bg", "border_light": "tile_bg_sel"}
    # rgui has 16 levels per color and cuts the rest off: the file has the nearest ones
    def near(c):
        return "".join(f"{round(int(c[i:i + 2], 16) / 17) * 17:02X}" for i in (0, 2, 4))
    assert {k: preset[k] for k in want} == {k: near(lume[v]) for k, v in want.items()}


def test_a_card_with_the_old_menu_recorded_gets_the_new_one_once(tmp_path):
    _frontend(tmp_path, "ga36", 'menu_driver = "ozone"\n', applied=False)
    record = tmp_path / "card/factory-applied"
    record = record if record.exists() else next(tmp_path.rglob("factory-applied"))
    record.write_text(record.read_text().replace('menu_driver="rgui"', 'menu_driver="ozone"'))
    user = cfg_dir(tmp_path) / "retroarch.cfg"
    assert 'menu_driver = "ozone"' in user.read_text()
    _, cfg, _ = _frontend(tmp_path, "ga36")
    assert 'menu_driver = "rgui"' in cfg.splitlines() and 'menu_driver = "ozone"' not in cfg.splitlines()
    # and a menu chosen after that stays
    user.write_text(user.read_text().replace('menu_driver = "rgui"', 'menu_driver = "ozone"'))
    _, cfg, _ = _frontend(tmp_path, "ga36")
    assert 'menu_driver = "ozone"' in cfg.splitlines()


def test_fixed_config_holds_only_what_keeps_the_system_working():
    # Every key in the --appendconfig file overrides the user's choice on every start, so
    # whatever the user may tune lives in the factory config (saved on the card) instead.
    fixed = {
        "video_driver", "video_context_driver", "video_fullscreen", "audio_driver",
        "input_driver", "input_joypad_driver", "input_autodetect_enable",
        "joypad_autoconfig_dir", "rgui_browser_directory", "system_directory",
        "savefile_directory", "savestate_directory", "sort_savefiles_by_content_enable",
        # a save reaches the card while the game runs (tamagotchi-core D3)
        "autosave_interval",
        "sort_savestates_by_content_enable", "sort_savefiles_enable", "sort_savestates_enable",
        "screenshot_directory", "playlist_directory", "libretro_directory",
        "libretro_info_path", "assets_directory", "video_shader_dir",
        "network_cmd_enable", "network_cmd_port",
        "menu_show_core_updater", "input_menu_toggle_gamepad_combo", "input_quit_gamepad_combo",
        "quit_press_twice", "input_exit_emulator", "input_exit_emulator_btn",
        "input_exit_emulator_axis", "input_enable_hotkey", "ozone_font_scale",
        "core_info_cache_enable", "midi_driver",
        # Wi-Fi and Bluetooth by USB dongle (usb-device-access D11)
        "wifi_driver", "bluetooth_driver",
        # the launcher has its own recents (lume-launcher 15.1)
        "history_list_enable", "content_runtime_log", "content_runtime_log_aggregate",
        # the pictures of the save states and of Fn+Y (lume-hud-actions D5, D9)
        "savestate_thumbnail_enable", "video_gpu_screenshot", "auto_screenshot_filename",
        # V-Sync on at every start (user, 2026-11-17; P-25, P-91)
        "video_vsync",
        # RetroArch's own pop-ups stay off: the console speaks through Lume (device-fixes 9.8)
        "notification_show_autoconfig", "notification_show_autoconfig_fails",
        "notification_show_cheats_applied", "notification_show_patch_applied",
        "notification_show_remap_load", "notification_show_config_override_load",
        "notification_show_set_initial_disk", "notification_show_disk_control",
        "notification_show_save_state", "notification_show_fast_forward",
        "notification_show_screenshot", "notification_show_refresh_rate",
        "notification_show_netplay_extra",
        # a game of the launcher keeps the menu in the Quick Menu (patch 0013), and "Close
        # Content" there ends RetroArch, back to the game list (device-fixes 9.9; P-101 unlocks)
        "lume_menu_lock", "quit_on_close_content",
    }
    assert _keys(CFG) == fixed
    # a key is either fixed or a user default, never both
    assert not _keys(CFG) & _keys(FACTORY)


def test_every_pop_up_of_retroarch_is_off():
    # device-fixes 9.8 turns RetroArch's pop-ups off; the save state one stayed on until the
    # Lume screen showed its own (the user, 2026-11-22; P-99): the notices of
    # launcher-adjustments 12.3 (lume-run checks the slot's file, lume-menu draws them)
    on = {k for k in _keys(CFG) if k.startswith("notification_show_")
          and f'{k} = "true"' in CFG}
    assert on == set()
    assert 'notification_show_save_state = "false"' in CFG


def test_only_the_installed_cores_info_files_are_read():
    # 15.1: RetroArch reads every info file on each start; the image keeps only the ones of
    # the installed cores and points RetroArch there
    assert 'libretro_info_path = "/usr/share/lume/libretro-info"' in CFG
    configure = (REPO_ROOT / "rootfs/configure.sh").read_text()
    assert "for so in /usr/lib/libretro/*_libretro.so; do" in configure
    assert "cp \"$info\" /usr/share/lume/libretro-info/" in configure


def test_user_tunable_defaults_are_in_the_factory_config():
    for key in ("menu_driver", "menu_pause_libretro", "video_threaded",
                "input_player1_b", "input_player1_a", "input_menu_toggle"):
        assert key in _keys(FACTORY), key
        assert key not in _keys(CFG), key


def test_menu_scale_default_reaches_the_ozone_cap_at_640x480():
    # KMS reports no DPI: base scale = diagonal / 1080p diagonal; Ozone caps the scale at
    # (width / 3) / 408. The factory factor must reach the cap (a smaller menu was reported
    # as too small on the device), and the cap is why higher factors change nothing.
    import math

    base = math.hypot(640, 480) / math.hypot(1920, 1080)
    cap = (640 / 3) / 408
    factor = float(re.search(r'^menu_scale_factor = "([\d.]+)"', FACTORY, re.M).group(1))
    assert base * factor >= cap
    assert round(cap / base, 2) == 1.44


def test_readable_on_small_screen_and_user_adjustable():
    # Ozone caps its layout at a third of the width (sidebar 408 px * scale <= 640 / 3), so
    # at 640x480 menu_scale_factor stops mattering at ~0.55; the text grows with the global
    # font factor, which only applies with ozone_font_scale = 1 (numeric; "true" reads as 0).
    # The mode is fixed to Global (it kept turning itself off); the factor stays the user's.
    assert re.search(r'^ozone_font_scale = "1"$', CFG, re.M)
    assert 'ozone_font_scale_factor_global = "1.200000"' in FACTORY
    assert not [k for k in _keys(CFG) if k.startswith("ozone_font_scale_factor")]
    assert "menu_scale_factor" not in _keys(CFG)
    assert not re.search(r'^ozone_font_scale = ', FACTORY, re.M)


def test_no_recurring_errors_from_core_info_cache_and_midi():
    # task 9.11: the info dir is read-only and there is no ALSA sequencer on the consoles
    assert 'core_info_cache_enable = "false"' in CFG
    assert 'midi_driver = "null"' in CFG


def test_sysctl_override_keeps_only_keys_every_kernel_has():
    # task 9.11: Alpine's 00-alpine.conf sets network and bpf keys the console kernel lacks;
    # a file of the same name in /etc/sysctl.d replaces it (OpenRC sysctl service)
    conf = (REPO_ROOT / "aports/lume-power/files/etc/sysctl.d/00-alpine.conf").read_text()
    keys = re.findall(r"^([a-z_.]+)\s*=", conf, re.M)
    assert keys == ["kernel.panic", "fs.protected_hardlinks", "fs.protected_symlinks"]


def test_menu_has_no_clock_by_default():
    # P-31 (change hide-clock): no RTC battery and no network, the clock shows 1970. A user
    # default the menu can turn back on, never a fixed key that would override that choice.
    assert 'menu_timedate_enable = "false"' in FACTORY
    assert "menu_timedate_enable" not in _keys(CFG)


def test_menu_buttons_not_swapped():
    # RetroArch 1.22 swaps OK/Cancel in the menu by default; ours: A confirms, B goes back.
    # A user default (changeable in the menu, restored by "Reset to Default Config").
    assert 'menu_swap_ok_cancel_buttons = "false"' in FACTORY
    assert "menu_swap_ok_cancel_buttons" not in _keys(CFG)


def test_every_controller_drives_the_menu():
    # usb-device-access 7.4: a USB controller is player 2 and looked dead in the menu.
    # A user default (Settings > Input), never a fixed key.
    assert 'all_users_control_menu = "true"' in FACTORY
    assert "all_users_control_menu" not in _keys(CFG)


def test_no_quit_combo_and_menu_pauses():
    assert 'input_quit_gamepad_combo = "0"' in CFG
    assert 'input_exit_emulator = "nul"' in CFG
    assert 'menu_pause_libretro = "true"' in FACTORY
    # shutting down asks for confirmation by default (patch 0002: the menu item has to be
    # selected twice); the self-test turns it off for itself because it quits with QUIT
    assert 'quit_press_twice = "true"' in CFG
    selftest_init = (REPO_ROOT / "aports/lume-diag/files/etc/init.d/lume-selftest").read_text()
    assert 'quit_press_twice = \\"false\\"' in selftest_init or 'quit_press_twice = "false"' in selftest_init


SHARE = REPO_ROOT / "aports/lume-retroarch-cfg/files/usr/share/lume"
FRONTEND = REPO_ROOT / "aports/lume-core/files/usr/libexec/lume/frontends/retroarch"


def test_volume_buttons_belong_to_the_input_daemon():
    # lume-launcher D8: lume-input grabs KEY_VOLUMEUP/DOWN and changes the system mixer in
    # any program, so RetroArch has no volume binding of the distro (fixed or factory)
    assert "input_volume" not in _keys(FACTORY)
    assert "input_volume" not in CFG
    # lume-hud-actions D9: the Fn never reaches RetroArch (lume-input keeps it as the system
    # button), so no autoconfig binds the menu to it; Start + Select is the game's
    for pad in ("R36S Gamepad.cfg", "GA36-MB Gamepad.cfg"):
        auto = (REPO_ROOT / "aports/lume-retroarch-cfg/files/usr/share/libretro/autoconfig/udev" / pad).read_text()
        assert "input_menu_toggle_btn" not in auto, pad
    assert 'input_menu_toggle_gamepad_combo = "0"' in CFG


def test_pictures_of_states_and_screenshots_are_fixed():
    # lume-hud-actions D5, D9: a picture with every save state (not only on new cards), and
    # Fn+Y saves the core's picture (no widgets) under a dated name
    for line in ('savestate_thumbnail_enable = "true"', 'video_gpu_screenshot = "false"',
                 'auto_screenshot_filename = "true"', 'screenshot_directory = "/storage/screenshots"'):
        assert line in CFG, line


def test_ga36_has_no_keyboard_enable_hotkey():
    # a keyboard enable-hotkey key blocks every keyboard hotkey (the volume buttons are
    # keyboard keys) until it is held; the GA36 has no keyboard. The VM keeps right Shift.
    assert 'input_enable_hotkey = "rshift"' in CFG
    ga36 = (SHARE / "retroarch-ga36.cfg").read_text()
    assert re.findall(r"^(\w+) = ", ga36, re.M) == ["input_enable_hotkey", "video_refresh_rate",
                                                    "audio_max_timing_skew", "video_threaded"]
    assert 'input_enable_hotkey = "nul"' in ga36
    # P-93: on the 55.13 Hz panel the video thread brings the page flips from 42-48 to 54-55
    assert 'video_threaded = "true"' in ga36
    assert 'video_threaded = "true"' in (SHARE / "retroarch-r36s.cfg").read_text()
    assert not (SHARE / "retroarch-vm.cfg").exists()


def test_ga36_refresh_rate_matches_panel_mode():
    # RetroArch assumes 60 Hz; the GA36 panel runs slower, and a wrong rate starves the
    # audio buffer (crackle). The value must follow the kernel panel mode, with the pixel clock
    # the A33 makes: the video PLL stops at 356.4 MHz, 29.7 MHz where the mode asks for 30.
    patch = (REPO_ROOT / "kernel/patches/0005-drm-panel-add-GA36-MB-JD9366-panels.patch").read_text()
    mode = patch.split("jd9366_mode = {", 1)[1].split("};", 1)[0]
    field = {k: int(v) for k, v in re.findall(r"\.(clock|htotal|vtotal) = (\d+)", mode)}
    assert field["clock"] == 30000
    hz = 29_700_000 / (field["htotal"] * field["vtotal"])
    ga36 = (SHARE / "retroarch-ga36.cfg").read_text()
    value = float(re.search(r'^video_refresh_rate = "([\d.]+)"', ga36, re.M).group(1))
    assert abs(value - hz) < 1e-5


def test_a_game_follows_the_ga36_screen_only_when_its_sound_can():
    # emulator-code-tuning 8.4: within what the rate control absorbs; the R36S takes every 60 Hz console
    ga36, r36s = ((SHARE / f"retroarch-{b}.cfg").read_text() for b in ("ga36", "r36s"))
    assert 'audio_max_timing_skew = "0.005000"' in ga36
    assert 'audio_max_timing_skew = "0.025000"' in r36s


# the picture rate of each console, from its own clocks (what the cores declare)
CONSOLE_HZ = {
    "nes snes": 60.0988, "nes snes, European": 50.0070, "snes, as snes9x2005 declares": 59.9227,
    "megadrive mastersystem sega32x": 59.9228, "megadrive, European": 49.7015, "gb gbc gba": 59.7275,
    "atari2600 psx n64 saturn msx coleco": 59.94, "psx, as its GPU counts": 59.826, "n64 saturn tamagotchi": 60.0,
    "ngp": 60.25, "wonderswan": 75.4717, "pcengine": 59.826, "gamegear": 59.9227, "European of 50 Hz": 50.0,
}


def test_the_limit_of_the_r36s_moves_no_console():
    # against the 5% of RetroArch only arcade boards change: 56.1 to 57.5 Hz and 60.5 to 62.0 Hz
    r36s = (SHARE / "retroarch-r36s.cfg").read_text()
    screen, limit = (float(re.search(rf'^{k} = "([\d.]+)"', r36s, re.M).group(1))
                     for k in ("video_refresh_rate", "audio_max_timing_skew"))

    def follows(hz, within):
        return abs(1 - hz / screen) <= within

    for name, hz in CONSOLE_HZ.items():
        assert follows(hz, limit) == follows(hz, 0.05), name
        assert follows(hz, limit) == (59 < hz < 61), name
    assert not follows(57.44, limit) and follows(57.44, 0.05)


def test_r36s_refresh_rate_matches_panel_mode():
    # the R36S panel mode is in the ST7703 variant (kernel patch 0010)
    patch = (REPO_ROOT / "kernel/patches/0010-drm-panel-sitronix-st7703-add-R36S-V5-panel.patch").read_text()
    mode = patch.split("r36s_v5_mode = {", 1)[1].split("};", 1)[0]
    field = {k: eval(v, {"__builtins__": {}})  # noqa: S307 (numbers and + only)
             for k, v in re.findall(r"\+\s*\.(clock|htotal|vtotal)\s*= ([0-9 +]+),", mode)}
    hz = field["clock"] * 1000 / (field["htotal"] * field["vtotal"])
    r36s = (SHARE / "retroarch-r36s.cfg").read_text()
    value = float(re.search(r'^video_refresh_rate = "([\d.]+)"', r36s, re.M).group(1))
    assert abs(value - hz) < 1e-5 and round(value, 2) == 59.02


def test_fixed_keys_are_the_same_on_both_consoles():
    # frontend-session (single card): a key fixed for one console must have a fixed value on
    # the other, or the value written on one card start would leak to the other console
    keys = {board: set(re.findall(r"^(\w+) = ", (SHARE / f"retroarch-{board}.cfg").read_text(), re.M))
            for board in ("ga36", "r36s")}
    assert keys["ga36"] == keys["r36s"], keys
    consoles = {p.stem.removeprefix("retroarch-") for p in SHARE.glob("retroarch-*.cfg")} - {
        "lume", "lume-advanced"}
    assert consoles == {"ga36", "r36s"}


def test_single_card_each_console_gets_its_own_refresh_rate(tmp_path):
    # the same user config on the ROMS, started on the GA36, the R36S and the GA36 again
    _, cfg, _ = _frontend(tmp_path, "ga36", 'user_language = "4"\n')
    assert 'video_refresh_rate = "55.130680"' in cfg
    _, cfg, _ = _frontend(tmp_path, "r36s")
    assert 'video_refresh_rate = "59.021554"' in cfg and "55.130680" not in cfg
    assert 'user_language = "4"' in cfg                     # the user's choice goes along
    _, cfg, _ = _frontend(tmp_path, "ga36")
    assert 'video_refresh_rate = "55.130680"' in cfg and "59.021554" not in cfg


FAKE_RETROARCH = """#!/bin/sh
echo "$@"
echo "defaults=$LUME_RETROARCH_DEFAULTS"
echo "quit=$LUME_RETROARCH_QUIT"
echo "alsa=${ALSA_CONFIG_PATH:-unset}"
echo "preload=${LD_PRELOAD:-}"
echo "libpath=${LD_LIBRARY_PATH:-} gbm=${GBM_BACKENDS_PATH:-}"
echo "panvk=${PAN_I_WANT_A_BROKEN_VULKAN_DRIVER:-} vkver=${MESA_VK_VERSION_OVERRIDE:-}"
echo "dmabuf=${LUME_FRAME_DMABUF:-} pandebug=${PAN_MESA_DEBUG:-}"
echo "glthread=${mesa_glthread:-}"
cfg=$(echo "$@" | sed 's/.*--config \\([^ ]*\\).*/\\1/')
grep -E '^(system_directory|aspect_ratio_index|state_slot|video_threaded|content_show_settings|menu_show_load_core|lume_menu_lock|lume_language_from_launcher|notification_show_[a-z_]+|lume_pad_[a-z0-9_]+|lume_core_options) ' "$cfg" | sed 's/^/during: /'
# what RetroArch does with -e: the slot becomes the current one, saved with the config
case " $* " in *" -e "*) echo 'state_slot = "3"' >> "$cfg" ;; esac
[ -n "$FAKE_DIE" ] && kill -KILL $PPID
exit 0
"""


def _applied_lines(file_id: str, factory_text: str, keep=("user_language",)) -> list[str]:
    """The factory-applied lines of every default of a factory file (frontend format)."""
    lines = []
    for line in factory_text.splitlines():
        m = re.match(r"^([A-Za-z0-9_.-]+)[ \t]*=(.*)$", line)
        if m and m.group(1) not in keep:
            value = m.group(2).strip(" \t\r")
            lines.append(f"{file_id} {m.group(1)}={value}")
    return lines


def _frontend(tmp_path, board: str | None, user_cfg: str | None = None, extra: str | None = None,
              args: tuple[str, ...] = (), env_extra: dict | None = None, check: bool = True,
              applied: bool = True):
    """Run the frontend script with a fake retroarch. Returns (args, user cfg, defaults cfg).

    applied: the card already went through the first application of the factory
    retroarch.cfg (its factory-applied lists every default), so the user's values stay; the
    record is only written when the card has none yet. False: a card from before task 1.4.
    """
    ledger = tmp_path / "card/factory-applied"
    if applied and not ledger.exists():
        ledger.parent.mkdir(parents=True, exist_ok=True)
        ledger.write_text("\n".join(_applied_lines("retroarch.cfg", FACTORY)) + "\n")
    bin_dir = tmp_path / "bin"
    bin_dir.mkdir(exist_ok=True)
    fake = bin_dir / "retroarch"
    fake.write_text(FAKE_RETROARCH)
    fake.chmod(0o755)
    board_file = tmp_path / "board"
    if board is not None:
        board_file.write_text(board + "\n")
    home = tmp_path / "home"
    cfg = home / ".config/retroarch/retroarch.cfg"
    if user_cfg is not None:
        cfg.parent.mkdir(parents=True, exist_ok=True)
        cfg.write_text(user_cfg)
    run_dir = tmp_path / "run"
    run_dir.mkdir(exist_ok=True)
    extra_file = tmp_path / "extra.cfg"
    if extra is not None:
        extra_file.write_text(extra)
    env = {"PATH": f"{bin_dir}:/usr/bin:/bin", "HOME": str(home), "XDG_RUNTIME_DIR": str(run_dir),
           "BOARD_FILE": str(board_file), "LUME_SHARE": str(SHARE),
           "LUME_EXTRA_CFG": str(extra_file), "LUME_RESTORE": str(tmp_path / "card/restore.cfg"),
           "LUME_FACTORY_APPLIED": str(ledger), "LUME_INFO": str(tmp_path / "info"),
           "LUME_SETTINGS": str(tmp_path / "card/settings.toml"), **(env_extra or {})}
    r = subprocess.run(["sh", str(FRONTEND), *args], env=env, capture_output=True, text=True,
                       check=check)
    defaults = run_dir / "retroarch-defaults.cfg"
    return r.stdout, cfg.read_text(), defaults.read_text() if defaults.exists() else None


def test_frontend_preloads_mimalloc_only_for_the_bench(tmp_path):
    # lume-gpu 5.3/5.12: the allocator A/B of the RetroArch cores (arcade), as in ppsspp-run
    lib = tmp_path / "libmimalloc.so"
    switch = tmp_path / "bench-preload"
    env = {"LUME_MIMALLOC_LIB": str(lib), "LUME_BENCH_PRELOAD_FILE": str(switch)}
    out, _, _ = _frontend(tmp_path, "ga36", env_extra=env)
    assert "preload=\n" in out                       # a normal launch: nothing
    out, _, _ = _frontend(tmp_path, "ga36", env_extra={**env, "LUME_BENCH_PRELOAD": "mimalloc"})
    assert "preload=\n" in out                       # the switch without the library
    lib.write_text("x")
    out, _, _ = _frontend(tmp_path, "ga36", env_extra={**env, "LUME_BENCH_PRELOAD": "mimalloc"})
    assert f"preload={lib}\n" in out
    switch.write_text("mimalloc\n")                  # the run-scoped file
    out, _, _ = _frontend(tmp_path, "r36s", env_extra=env)
    assert f"preload={lib}\n" in out
    switch.write_text("jemalloc\n")                  # any other value is not a switch
    out, _, _ = _frontend(tmp_path, "r36s", env_extra=env)
    assert "preload=\n" in out


def test_frontend_lets_panvk_run_on_the_r36s_only(tmp_path):
    """lume-gpu 4.16: RetroArch in Vulkan on the R36S needs PanVK to accept the Mali-G31; the
    GA36 (no Vulkan) gets nothing."""
    clean = {"PAN_I_WANT_A_BROKEN_VULKAN_DRIVER": "", "MESA_VK_VERSION_OVERRIDE": "",
             "LUME_BENCH_PRELOAD_FILE": str(tmp_path / "bench-preload")}
    out, _, _ = _frontend(tmp_path, "r36s", env_extra=clean)
    assert "panvk=1 vkver=\n" in out
    out, _, _ = _frontend(tmp_path, "ga36", env_extra=clean)
    assert "panvk= vkver=\n" in out
    # lume-gpu 4.18: the bench's vk11 makes PanVK say Vulkan 1.1 (ParaLLEl-RDP), R36S only
    (tmp_path / "bench-preload").write_text("vk11\n")
    out, _, _ = _frontend(tmp_path, "r36s", env_extra=clean)
    assert "panvk=1 vkver=1.1\n" in out
    out, _, _ = _frontend(tmp_path, "ga36", env_extra=clean)
    assert "panvk= vkver=\n" in out


def test_frontend_frame_upload_switches_only_for_the_bench(tmp_path):
    """lume-gpu 4.14 (D15): the frame upload A/B. "frame-dmabuf" turns on RetroArch patch 0023
    on both consoles; "noafbc" turns panfrost's AFBC off, on the R36S only (lima has none)."""
    switch = tmp_path / "bench-preload"
    clean = {"LUME_FRAME_DMABUF": "", "PAN_MESA_DEBUG": "", "LUME_BENCH_PRELOAD_FILE": str(switch)}
    # a normal launch: by default on the R36S (2026-12-14) and on the GA36 (2026-12-30), not on the vm
    for board, value in (("ga36", "1"), ("r36s", "1"), ("vm", "")):
        out, _, _ = _frontend(tmp_path, board, env_extra=clean)
        assert f"dmabuf={value} pandebug=\n" in out, board
    # the bench's "frame-copy" measures the old upload
    switch.write_text("frame-copy\n")
    for board in ("ga36", "r36s"):
        out, _, _ = _frontend(tmp_path, board, env_extra=clean)
        assert "dmabuf= pandebug=\n" in out
    switch.write_text("frame-dmabuf\n")
    for board in ("ga36", "r36s"):
        out, _, _ = _frontend(tmp_path, board, env_extra=clean)
        assert "dmabuf=1 pandebug=\n" in out
        assert "preload=\n" in out and "vkver=\n" in out  # no other bench switch with it
    switch.write_text("noafbc\n")
    out, _, _ = _frontend(tmp_path, "r36s", env_extra=clean)
    assert "dmabuf=1 pandebug=noafbc\n" in out
    out, _, _ = _frontend(tmp_path, "ga36", env_extra=clean)
    assert "dmabuf=1 pandebug=\n" in out


def test_frontend_draws_n64_from_a_second_thread(tmp_path):
    """gpu-driver-tuning: Mesa's GL thread, only for the N64 of the two consoles, and a file turns it off."""
    off = tmp_path / "no-glthread"
    clean = {"mesa_glthread": "", "LUME_NO_GLTHREAD": str(off)}
    for board, core, value in (("ga36", "parallel_n64_lume", "true"), ("r36s", "parallel_n64_lume", "true"),
                               ("r36s", "mupen64plus_next", ""), ("r36s", "snes9x2005_plus_lume", ""),
                               ("ga36", "snes9x2005_plus_lume", ""), ("vm", "parallel_n64_lume", "")):
        args = ("-L", f"/usr/lib/libretro/{core}_libretro.so", "game")
        out, _, _ = _frontend(tmp_path, board, args=args, env_extra=clean)
        assert f"glthread={value}\n" in out, (board, core)
    out, _, _ = _frontend(tmp_path, "ga36", env_extra=clean)  # the menu without a game
    assert "glthread=\n" in out
    off.touch()
    for board in ("ga36", "r36s"):
        out, _, _ = _frontend(tmp_path, board, args=("-L", "/usr/lib/libretro/parallel_n64_lume_libretro.so", "game"),
                              env_extra=clean)
        assert "glthread=\n" in out, board


def test_frontend_points_at_another_mesa_only_for_the_bench(tmp_path):
    # lume-gpu: the A/B of the image's Mesa against another build (Alpine's), per game run
    alt = tmp_path / "mesa-alt"
    switch = tmp_path / "bench-preload"
    env = {"LUME_BENCH_MESA_DIR": str(alt), "LUME_BENCH_PRELOAD_FILE": str(switch)}
    out, _, _ = _frontend(tmp_path, "ga36", env_extra=env)
    assert "libpath= gbm=\n" in out                  # a normal launch: the image's Mesa
    switch.write_text("mesa-alt\n")
    out, _, _ = _frontend(tmp_path, "ga36", env_extra=env)
    assert "libpath= gbm=\n" in out                  # the switch without the folder
    (alt / "lib/gbm").mkdir(parents=True)
    out, _, _ = _frontend(tmp_path, "ga36", env_extra=env)
    assert f"libpath={alt}/lib gbm={alt}/lib/gbm\n" in out
    assert "preload=\n" in out                       # and no allocator preload with it


def test_frontend_writes_fixed_keys_into_the_user_config_without_appendconfig(tmp_path):
    # --appendconfig made RetroArch reload the config from disk on every core init (opening
    # and closing a game), throwing away menu changes not yet saved
    user = ('menu_scale_factor = "0.800000"\nvideo_driver = "vulkan"\n'
            'ozone_font_scale = "0"\nozone_font_scale_factor_global = "1.500000"\n')
    args, cfg, _ = _frontend(tmp_path, "ga36", user)
    assert "--appendconfig" not in args and "--config" in args
    lines = cfg.splitlines()
    assert 'menu_scale_factor = "0.800000"' in lines             # user choice kept
    assert 'ozone_font_scale_factor_global = "1.500000"' in lines
    assert 'video_driver = "gl"' in lines and 'video_driver = "vulkan"' not in lines
    assert 'ozone_font_scale = "1"' in lines and 'ozone_font_scale = "0"' not in lines
    assert lines.index('video_driver = "gl"') == 1               # replaced in place
    assert 'input_enable_hotkey = "nul"' in lines                # the board file wins
    assert 'video_refresh_rate = "55.130680"' in lines
    assert sum(1 for line in lines if line.startswith("input_enable_hotkey ")) == 1


def test_alsa_follows_the_bluetooth_route_only_once_btaudio_wrote_it(tmp_path):
    # launcher-adjustments 7.2: the route file of btaudio goes after alsa.conf in
    # ALSA_CONFIG_PATH (ALSA rereads it when it changes, patch 0018); without the file (no
    # Bluetooth since the boot) the variable is not set and ALSA is as upstream
    route = tmp_path / "audio/asound-route.conf"
    env = {"LUME_ALSA_ROUTE": str(route)}
    out, _, _ = _frontend(tmp_path, "ga36", "", env_extra=env)
    assert "alsa=unset" in out.splitlines()
    route.parent.mkdir()
    route.write_text("# lume btaudio: no Bluetooth headset, the default device is the board's own\n")
    out, _, _ = _frontend(tmp_path, "ga36", None, env_extra=env)
    assert f"alsa=/usr/share/alsa/alsa.conf:{route}" in out.splitlines()


def test_frontend_merge_is_stable_across_starts(tmp_path):
    _, first, _ = _frontend(tmp_path, "ga36", 'menu_driver = "xmb"\n')
    _, second, _ = _frontend(tmp_path, "ga36")
    assert first == second


def test_frontend_without_board_config_uses_only_the_common_keys(tmp_path):
    _, cfg, _ = _frontend(tmp_path, "vm", "")
    assert 'input_enable_hotkey = "rshift"' in cfg and "video_refresh_rate" not in cfg


def test_frontend_without_board_file_or_user_config(tmp_path):
    _, cfg, _ = _frontend(tmp_path, None)
    assert 'video_driver = "gl"' in cfg and 'input_enable_hotkey = "rshift"' in cfg


def test_frontend_extra_config_wins_last(tmp_path):
    _, cfg, _ = _frontend(tmp_path, "ga36", "", extra='quit_press_twice = "false"\n')
    assert 'quit_press_twice = "false"' in cfg and 'quit_press_twice = "true"' not in cfg


def test_reset_defaults_are_the_factory_config_with_the_fixed_keys(tmp_path):
    # RetroArch patch 0006: "Reset to Default Config" loads $LUME_RETROARCH_DEFAULTS
    args, _, defaults = _frontend(tmp_path, "ga36", 'ozone_font_scale_factor_global = "2.000000"\n')
    assert f"defaults={tmp_path}/run/retroarch-defaults.cfg" in args
    assert 'ozone_font_scale_factor_global = "1.200000"' in defaults   # factory, not the user's
    assert "input_volume" not in defaults
    assert 'ozone_font_scale = "1"' in defaults and 'video_refresh_rate = "55.130680"' in defaults


RUN_ARGS = ("--lume-set", "aspect_ratio_index=1", "--lume-keep", "state_slot",
            "-L", "/usr/lib/libretro/x_libretro.so", "-e", "3", "/storage/roms/snes/a b.sfc")


def test_run_only_keys_go_back_when_retroarch_ends(tmp_path):
    # lume-launcher D7: the aspect of one game and the slot of -e never become the user's
    out, cfg, _ = _frontend(tmp_path, "ga36", 'aspect_ratio_index = "22"\nmenu_driver = "ozone"\n',
                            args=RUN_ARGS)
    assert 'during: aspect_ratio_index = "1"' in out
    args = out.splitlines()[0]
    assert "--lume-set" not in args and "--lume-keep" not in args
    assert args.endswith("-L /usr/lib/libretro/x_libretro.so -e 3 /storage/roms/snes/a b.sfc")
    lines = cfg.splitlines()
    assert 'aspect_ratio_index = "22"' in lines and 'aspect_ratio_index = "1"' not in lines
    assert not [line for line in lines if line.startswith("state_slot")]   # the user had none
    assert 'menu_driver = "ozone"' in lines
    assert not (tmp_path / "card/restore.cfg").exists()


PAD_KEYS = {"lume_pad_map": "y:l,x:x,b:y,a:b,l:r,r:a,l2:-,r2:-,l_x+:r_x+", "lume_pad_type_p1": "517",
            "lume_core_options": "a_p1=6 Buttons;a_p2=6 Buttons"}


@pytest.mark.parametrize("env", [{}, {"FAKE_DIE": "1"}])
def test_the_button_profile_reaches_retroarch_and_leaves_nothing(tmp_path, env):
    # controller-profiles 2.2: commas, colons, semicolons, "=" and spaces pass as they are
    args = tuple(a for k, v in PAD_KEYS.items() for a in ("--lume-set", f"{k}={v}")) + RUN_ARGS[4:]
    out, cfg, _ = _frontend(tmp_path, "ga36", "", args=args, env_extra=env, check=not env)
    for k, v in PAD_KEYS.items():
        assert f'during: {k} = "{v}"' in out.splitlines()
    if env:   # the whole console went down: the next start of RetroArch clears them
        out, cfg, _ = _frontend(tmp_path, "ga36")
        assert "lume_pad" not in out
    assert "lume_pad" not in cfg and "lume_core_options" not in cfg


def test_run_only_keys_go_back_after_a_kill(tmp_path):
    # Fn+Start that ends in cgroup.kill: the script dies with RetroArch; the next start
    # (any start, with or without the launcher) puts the user's values back
    user = 'aspect_ratio_index = "22"\nstate_slot = "1"\n'
    _frontend(tmp_path, "ga36", user, args=RUN_ARGS, env_extra={"FAKE_DIE": "1"}, check=False)
    restore = (tmp_path / "card/restore.cfg").read_text().splitlines()
    # then the keys every game hides (retroarch-core.keys "*"), which this user never set
    assert restore[:2] == ['aspect_ratio_index = "22"', 'state_slot = "1"']
    assert restore[2:] == [f"#unset {k}" for k in MENU_LOCK_HIDDEN]
    out, cfg, _ = _frontend(tmp_path, "ga36")
    assert 'during: aspect_ratio_index = "22"' in out and 'during: state_slot = "1"' in out
    assert cfg.count("aspect_ratio_index") == 1 and cfg.count("state_slot") == 1
    assert not (tmp_path / "card/restore.cfg").exists()


# lume-link 6.1 (D6): what lume-run gives a two-pad match before the launcher's own pairs
# (lume/lume-run/src/linkrun.rs: MATCH_KEYS, NETPLAY_KEYS and the mode's `retroarch` keys of the
# catalog), then RetroArch's netplay arguments
MATCH_SET = ("input_load_state=nul", "input_reset=nul", "input_toggle_fast_forward=nul",
             "input_hold_fast_forward=nul", "netplay_public_announce=false",
             "netplay_nat_traversal=false", "netplay_allow_pausing=false",
             "netplay_input_latency_frames_min=1", "run_ahead_enabled=false")
MATCH_ARGS = (tuple(a for kv in MATCH_SET for a in ("--lume-set", kv)) + RUN_ARGS[:4]
              + ("--connect", "10.55.8.214", "--port", "55435") + RUN_ARGS[4:])


def test_match_keys_leave_the_users_config_byte_identical(tmp_path):
    user = ('aspect_ratio_index = "22"\nnetplay_public_announce = "true"\ninput_load_state = "f4"\n'
            'menu_driver = "ozone"\n')
    for d in ("alone", "match", "kill"):
        (tmp_path / d).mkdir()
    _, alone, _ = _frontend(tmp_path / "alone", "ga36", user, args=RUN_ARGS)
    out, cfg, _ = _frontend(tmp_path / "match", "ga36", user, args=MATCH_ARGS)
    assert cfg == alone   # byte for byte what the same game alone leaves
    args = out.splitlines()[0]
    assert "--lume-set" not in args and "nul" not in args
    assert args.endswith("--connect 10.55.8.214 --port 55435 -L /usr/lib/libretro/x_libretro.so "
                         "-e 3 /storage/roms/snes/a b.sfc")
    assert not (tmp_path / "match/card/restore.cfg").exists()
    # a match killed by Fn+Start: the user's values wait on the card for the next start
    _frontend(tmp_path / "kill", "ga36", user, args=MATCH_ARGS, env_extra={"FAKE_DIE": "1"}, check=False)
    restore = (tmp_path / "kill/card/restore.cfg").read_text().splitlines()
    assert 'netplay_public_announce = "true"' in restore and 'input_load_state = "f4"' in restore
    assert "#unset netplay_allow_pausing" in restore and "#unset input_reset" in restore
    _, cfg, _ = _frontend(tmp_path / "kill", "ga36")
    lines = cfg.splitlines()
    assert 'netplay_public_announce = "true"' in lines and 'input_load_state = "f4"' in lines
    assert not any(line.startswith(("netplay_allow_pausing", "input_reset ", "run_ahead_enabled"))
                   for line in lines)


def test_core_keys_count_for_that_core_only_and_go_back(tmp_path):
    env = _share_with_keys(tmp_path, "pcsx_rearmed video_threaded=false\n")
    out, cfg, _ = _frontend(tmp_path, "ga36", "", args=PSX, env_extra=env)
    assert 'during: video_threaded = "false"' in out
    assert 'video_threaded = "true"' in cfg.splitlines()         # the board's value comes back
    assert not (tmp_path / "card/restore.cfg").exists()
    snes = ("-L", "/usr/lib/libretro/snes9x2005_plus_libretro.so", "/storage/roms/snes/x.sfc")
    out, cfg, _ = _frontend(tmp_path, "ga36", "", args=snes, env_extra=env)
    assert 'during: video_threaded = "true"' in out
    assert not any(ord(c) > 127 for c in (SHARE / "retroarch-core.keys").read_text())


def _share_with_keys(tmp_path, keys: str):
    share = tmp_path / "share"
    shutil.copytree(SHARE, share)
    (share / "retroarch-core.keys").write_text(keys)
    return {"LUME_SHARE": str(share)}


CONSOLE_KEYS = """# test keys
* video_threaded=all
pcsx_rearmed video_threaded=core
ga36:* video_threaded=ga36_all
ga36:pcsx_rearmed video_threaded=ga36_core
ga36:* content_show_settings=ga36_only
foo:* content_show_settings=unknown_console
ga36:snes video_threaded=ga36_other_core
"""
PSX = ("-L", "/usr/lib/libretro/pcsx_rearmed_libretro.so", "/storage/roms/psx/x.chd")
SNES = ("-L", "/usr/lib/libretro/snes_libretro.so", "/storage/roms/snes/x.sfc")


def test_console_keys_priority_is_star_core_board_star_board_core(tmp_path):
    env = _share_with_keys(tmp_path, CONSOLE_KEYS)
    out, _, _ = _frontend(tmp_path, "ga36", "", args=PSX, env_extra=env)
    assert 'during: video_threaded = "ga36_core"' in out
    assert 'during: content_show_settings = "ga36_only"' in out
    # without the board:core line the board:* one beats the core and "*"
    out, _, _ = _frontend(tmp_path, "ga36", "", args=("-L", "/x/other_libretro.so", "g"), env_extra=env)
    assert 'during: video_threaded = "ga36_all"' in out
    # a line of another core of the same console is not applied
    out, _, _ = _frontend(tmp_path, "ga36", "", args=PSX, env_extra=env)
    assert "ga36_other_core" not in out


def test_console_only_keys_do_not_apply_on_other_consoles(tmp_path):
    env = _share_with_keys(tmp_path, CONSOLE_KEYS)
    out, cfg, _ = _frontend(tmp_path, "r36s", "", args=PSX, env_extra=env)
    assert 'during: video_threaded = "core"' in out
    assert "content_show_settings" not in out and "ga36_" not in out
    out, _, _ = _frontend(tmp_path, "r36s", "", args=SNES, env_extra=env)
    assert 'during: video_threaded = "all"' in out
    # unknown console in the board file: only "*" and the core lines count
    out, _, _ = _frontend(tmp_path, "vm", "", args=PSX, env_extra=env)
    assert 'during: video_threaded = "core"' in out and "ga36_" not in out


def test_console_keys_user_value_comes_back_once(tmp_path):
    env = _share_with_keys(tmp_path, CONSOLE_KEYS)
    _, cfg, _ = _frontend(tmp_path, "ga36", 'content_show_settings = "true"\n',
                          args=PSX, env_extra=env)
    lines = cfg.splitlines()
    # the user's own key is back; the board's fixed key (not the run's) is back for the other
    assert 'content_show_settings = "true"' in lines and 'video_threaded = "true"' in lines
    assert sum(1 for line in lines if line.startswith("video_threaded")) == 1
    assert not (tmp_path / "card/restore.cfg").exists()


def test_the_playstation_runs_with_the_video_thread_of_the_boards(tmp_path):
    # psp-n64-portmaster 10.6 (2026-12-19): 50 to 53 -> 55 frames on the GA36, no crash in 75
    # opens; it was off since 2026-11-18 for a crash that came back without the thread
    lume = ("-L", "/usr/lib/libretro/pcsx_rearmed_lume_libretro.so", *PSX[2:])
    for board in ("ga36", "r36s"):
        for args in (PSX, lume):
            out, _, _ = _frontend(tmp_path, board, "", args=args)
            assert 'during: video_threaded = "true"' in out, args[1]


MENU_LOCK_HIDDEN = {
    "menu_show_load_core": "false", "menu_show_load_content": "false",
    "menu_show_online_updater": "false", "menu_show_information": "false",
    "menu_show_configurations": "false", "menu_show_help": "false",
    "menu_show_restart_retroarch": "false", "menu_show_quit_retroarch": "false",
    "content_show_settings": "false", "content_show_history": "false",
    "content_show_favorites": "false", "content_show_images": "false",
    "content_show_music": "false", "content_show_video": "false",
    "content_show_netplay": "false", "content_show_add_entry": "0",
    "content_show_explore": "false", "content_show_contentless_cores": "0",
    "content_show_playlists": "false", "content_show_playlist_tabs": "false",
}


def test_game_menu_is_locked_to_the_quick_menu():
    # device-fixes 9.9 (the user, 2026-11-18): during a game only the Quick Menu (patch 0013),
    # and its "Close Content" ends RetroArch when the game came on the command line (2 = CLI)
    assert 'lume_menu_lock = "true"' in CFG
    assert 'quit_on_close_content = "2"' in CFG
    # the second barrier: every game run hides the main-menu items and the sidebar tabs
    keys = (SHARE / "retroarch-core.keys").read_text()
    # "lock" lines (launcher-adjustments 8.2: left out in the Advanced mode); no "*" line hides
    locked = dict(kv.split("=", 1) for kv in re.findall(r"^lock (\S+)$", keys, re.M))
    assert locked == MENU_LOCK_HIDDEN
    assert not re.findall(r"^\* ", keys, re.M)
    # user settings stay out of the fixed and factory configs (the menu without a game)
    assert not set(MENU_LOCK_HIDDEN) & (_keys(CFG) | _keys(FACTORY))


# --- the launcher's Advanced mode (launcher-adjustments 8.2, P-101) ---

ADVANCED = (SHARE / "retroarch-lume-advanced.cfg").read_text()
GAME = ("-L", "/usr/lib/libretro/snes9x2005_plus_libretro.so", "/storage/roms/snes/x.sfc")
LAUNCHER = {"LUME_LAUNCHER": "1"}
# RetroArch's own notifications the mode turns back on (the user, 2026-12-11, candidate notif)
ADVANCED_NOTIFICATIONS = {
    "notification_show_autoconfig", "notification_show_autoconfig_fails",
    "notification_show_cheats_applied", "notification_show_patch_applied",
    "notification_show_remap_load", "notification_show_config_override_load",
    "notification_show_set_initial_disk", "notification_show_disk_control",
    "notification_show_screenshot",
}


def _settings(tmp_path, text: str):
    path = tmp_path / "card/settings.toml"
    path.parent.mkdir(parents=True, exist_ok=True)
    path.write_text(text)


def _during(out: str) -> dict[str, str]:
    return dict(re.findall(r'^during: (\w+) = "(.*)"$', out, re.M))


def test_advanced_keys_only_unlock_the_menu_and_the_notifications():
    keys = dict(re.findall(r'^(\w+) = "(.*)"$', ADVANCED, re.M))
    assert keys == {"lume_menu_lock": "false", **{k: "true" for k in ADVANCED_NOTIFICATIONS}}
    # every one is a fixed key, so the fixed value comes back with the mode off
    assert set(keys) <= _keys(CFG)
    # the save state notice stays Lume's (12.3), and the core updater stays hidden (musl)
    assert "notification_show_save_state" not in keys and "menu_show_core_updater" not in keys
    assert not any(ord(c) > 127 for c in ADVANCED)


def test_mode_off_keeps_the_lock_and_the_hidden_items(tmp_path):
    # no settings file (a new card), the key missing, or false: the lock as before
    for text in (None, 'language = "pt"\n', "advanced_mode = false\n", "advanced_mode = \"true\"\n"):
        if text is not None:
            _settings(tmp_path, text)
        out, _, _ = _frontend(tmp_path, "ga36", "", args=GAME, env_extra=LAUNCHER)
        during = _during(out)
        assert during["lume_menu_lock"] == "true", text
        assert during["content_show_settings"] == "false" and during["menu_show_load_core"] == "false"
        assert all(during[k] == "false" for k in ADVANCED_NOTIFICATIONS), text


def test_mode_on_unlocks_the_menu_from_the_next_game(tmp_path):
    _settings(tmp_path, 'language = "pt"\ntheme = ""\n  advanced_mode =  true \nssh_wifi = false\n')
    out, cfg, _ = _frontend(tmp_path, "ga36", 'content_show_settings = "true"\n', args=GAME,
                            env_extra=LAUNCHER)
    during = _during(out)
    assert during["lume_menu_lock"] == "false"
    assert all(during[k] == "true" for k in ADVANCED_NOTIFICATIONS)
    assert during["notification_show_save_state"] == "false"
    # the "lock" lines are left out: the user's own values, none hidden by the run
    assert during["content_show_settings"] == "true" and "menu_show_load_core" not in during
    assert not (tmp_path / "card/restore.cfg").exists()
    # the core's own keys still count
    env = _share_with_keys(tmp_path, "lock menu_show_load_core=false\npcsx_rearmed video_threaded=false\n")
    out, _, _ = _frontend(tmp_path, "ga36", args=PSX, env_extra={**LAUNCHER, **env})
    assert _during(out)["video_threaded"] == "false" and "menu_show_load_core" not in _during(out)


def test_mode_survives_a_reboot_and_off_brings_the_lock_back(tmp_path):
    # the value lives on the card (settings.toml), read at every start: a new boot (a fresh
    # runtime dir, the same card) keeps it; turned off, the next game is locked again
    _settings(tmp_path, "advanced_mode = true\n")
    out, _, _ = _frontend(tmp_path, "ga36", "", args=GAME, env_extra=LAUNCHER)
    assert _during(out)["lume_menu_lock"] == "false"
    shutil.rmtree(tmp_path / "run")
    out, cfg, _ = _frontend(tmp_path, "r36s", None, args=GAME, env_extra=LAUNCHER)
    assert _during(out)["lume_menu_lock"] == "false"
    assert 'lume_menu_lock = "false"' in cfg.splitlines()          # written in the user config
    _settings(tmp_path, "advanced_mode = false\n")
    out, cfg, _ = _frontend(tmp_path, "ga36", None, args=GAME, env_extra=LAUNCHER)
    during = _during(out)
    assert during["lume_menu_lock"] == "true" and during["menu_show_load_core"] == "false"
    assert all(during[k] == "false" for k in ADVANCED_NOTIFICATIONS)
    lines = cfg.splitlines()
    assert 'lume_menu_lock = "true"' in lines and 'lume_menu_lock = "false"' not in lines
    assert not [ln for ln in lines if ln.startswith("menu_show_load_core")]


def test_mode_on_reaches_the_reset_defaults_and_the_menu_without_a_game(tmp_path):
    _settings(tmp_path, "advanced_mode = true\n")
    out, _, defaults = _frontend(tmp_path, "ga36", "", env_extra=LAUNCHER)
    assert _during(out)["lume_menu_lock"] == "false"
    assert 'lume_menu_lock = "false"' in defaults.splitlines()
    _settings(tmp_path, "")
    _, _, defaults = _frontend(tmp_path, "ga36", None, env_extra=LAUNCHER)
    assert 'lume_menu_lock = "true"' in defaults.splitlines()


def test_language_item_is_hidden_under_the_launcher_in_both_modes(tmp_path):
    # 9.1 (b): the language comes from the launcher; RetroArch's item (patch 0021) is hidden in
    # games and in the menu without a game, with the mode off and on, and after a reset
    for mode in ("advanced_mode = false\n", "advanced_mode = true\n"):
        _settings(tmp_path, mode)
        for args in (GAME, ()):
            out, cfg, defaults = _frontend(tmp_path, "ga36", "", args=args, env_extra=LAUNCHER)
            assert _during(out)["lume_language_from_launcher"] == "true", (mode, args)
            assert 'lume_language_from_launcher = "true"' in defaults.splitlines()
    # the reserve frontend (no launcher, no reconciliation): the item comes back
    out, cfg, _ = _frontend(tmp_path, "ga36")
    assert _during(out)["lume_language_from_launcher"] == "false"
    assert cfg.count("lume_language_from_launcher") == 1


def test_game_runs_hide_the_main_menu_and_the_menu_alone_keeps_it(tmp_path):
    # the "*" keys count for a game run (-L) and the user's values come back after it
    game = ("-L", "/usr/lib/libretro/snes9x2005_plus_libretro.so", "/storage/roms/snes/x.sfc")
    out, cfg, _ = _frontend(tmp_path, "ga36", 'content_show_settings = "true"\n', args=game,
                            env_extra={"LUME_LAUNCHER": "1"})
    assert 'during: content_show_settings = "false"' in out
    assert 'during: menu_show_load_core = "false"' in out
    lines = cfg.splitlines()
    assert 'content_show_settings = "true"' in lines
    assert not [line for line in lines if line.startswith("menu_show_load_core")]
    assert not (tmp_path / "card/restore.cfg").exists()
    # launcher Settings > RetroArch menu: no -L, nothing hidden
    out, cfg, _ = _frontend(tmp_path, "ga36", env_extra={"LUME_LAUNCHER": "1"})
    assert 'during: content_show_settings = "true"' in out
    assert "menu_show_load_core" not in out
    # a core of its own keeps its keys along with the "*" ones
    env = _share_with_keys(tmp_path, (SHARE / "retroarch-core.keys").read_text()
                           + "pcsx_rearmed video_threaded=false\n")
    out, _, _ = _frontend(tmp_path, "ga36", args=PSX, env_extra=env)
    assert 'during: video_threaded = "false"' in out
    assert 'during: content_show_settings = "false"' in out


def test_without_launcher_keys_nothing_changes(tmp_path):
    out, cfg, _ = _frontend(tmp_path, "ga36", 'aspect_ratio_index = "22"\n')
    assert 'during: aspect_ratio_index = "22"' in out and "quit=" in out.splitlines()
    assert not (tmp_path / "card/restore.cfg").exists()
    # opened by the launcher: RetroArch is told that quitting goes back to it (patch 0010)
    out, _, _ = _frontend(tmp_path, "ga36", env_extra={"LUME_LAUNCHER": "1"})
    assert "quit=launcher" in out.splitlines()


def test_start_select_opens_the_menu_only_as_the_reserve_frontend(tmp_path):
    # lume-hud-actions D9: under the launcher Start + Select is the game's (lume-run opens the
    # menu with Fn+B); as the reserve frontend nothing else could open it in a game
    _, cfg, _ = _frontend(tmp_path, "ga36", "", env_extra={"LUME_LAUNCHER": "1"})
    assert 'input_menu_toggle_gamepad_combo = "0"' in cfg.splitlines()
    _, cfg, _ = _frontend(tmp_path, "ga36")
    lines = cfg.splitlines()
    assert 'input_menu_toggle_gamepad_combo = "4"' in lines
    assert sum(1 for line in lines if line.startswith("input_menu_toggle_gamepad_combo")) == 1


def test_no_retroarch_screens_around_a_game_of_the_launcher(tmp_path):
    # the user (2026-11-17): no load animation with the system and the game name, no "press
    # again to quit"; lume-run sends one QUIT. The reserve frontend keeps the confirmation
    _, cfg, _ = _frontend(tmp_path, "ga36", "", env_extra={"LUME_LAUNCHER": "1"})
    lines = cfg.splitlines()
    assert 'menu_show_load_content_animation = "false"' in lines
    assert 'quit_press_twice = "false"' in lines and 'quit_press_twice = "true"' not in lines
    _, cfg, _ = _frontend(tmp_path, "ga36")
    assert 'quit_press_twice = "true"' in cfg.splitlines()


def test_menu_has_no_transparency():
    # simple hardware: no blending of the menu over the game, as a factory default (cards
    # with a saved config already have these values: RetroArch saved them)
    for key in ("menu_framebuffer_opacity", "menu_wallpaper_opacity", "menu_header_opacity",
                "menu_footer_opacity", "video_msg_bgcolor_opacity"):
        assert f'{key} = "1.000000"' in FACTORY, key
    assert 'menu_rgui_transparency = "false"' in FACTORY
    assert "opacity" not in CFG


# --- factory defaults on existing cards (game-experience-tuning D3, tasks 1.2 and 1.4) ---

FACTORY_KEYS = _keys(FACTORY)
CORENAMES_FIXTURE = REPO_ROOT / "tests/fixtures/libretro-corenames.txt"
FACTORY_OPT_DIR = SHARE / "factory/retroarch/config"


def _corenames() -> dict[str, str]:
    """core -> corename of its .info (tests/fixtures/libretro-corenames.txt)."""
    text = CORENAMES_FIXTURE.read_text()
    return dict(re.findall(r'^(\w+) = "([^"]+)"$', text, re.M))


def _factory_line(key: str) -> str:
    return re.search(rf"^{key} = .*$", FACTORY, re.M).group(0)


def test_missing_factory_key_is_added_and_the_users_never_change(tmp_path):
    # a card past the first application (every default recorded): a key it lacks arrives
    # with the factory value, a factory key the user has keeps the user's value
    user ='menu_driver = "xmb"\nmenu_timedate_enable = "true"\nmy_own_key = "1"\n'
    _, cfg, _ = _frontend(tmp_path, "ga36", user)
    lines = cfg.splitlines()
    assert lines[:3] == ['menu_driver = "xmb"', 'menu_timedate_enable = "true"', 'my_own_key = "1"']
    assert _keys(cfg) >= FACTORY_KEYS
    assert sum(1 for line in lines if line.startswith("menu_driver ")) == 1
    assert 'menu_timedate_enable = "false"' not in lines
    assert _factory_line("menu_swap_ok_cancel_buttons") in lines


def test_seeding_is_stable_and_keeps_the_users_choice_across_starts(tmp_path):
    _, first, _ = _frontend(tmp_path, "r36s", 'all_users_control_menu = "false"\n')
    _, second, _ = _frontend(tmp_path, "r36s")
    assert first == second
    assert 'all_users_control_menu = "false"' in second.splitlines()
    assert 'all_users_control_menu = "true"' not in second


def test_factory_key_of_a_run_the_user_never_had_gets_the_factory_value(tmp_path):
    # video_threaded is a factory key and a run key of pcsx_rearmed; a run killed on an image
    # from before the seeding left "#unset video_threaded" (the user had none): the restore
    # removes it, then the seeding gives the factory value (vm: no board value), even though
    # the default is already recorded as applied
    (tmp_path / "card").mkdir()
    (tmp_path / "card/restore.cfg").write_text("#unset video_threaded\n")
    out, cfg, _ = _frontend(tmp_path, "vm", 'video_threaded = "true"\n')
    assert not (tmp_path / "card/restore.cfg").exists()
    assert f"during: {_factory_line('video_threaded')}" in out
    assert cfg.count("video_threaded") == 1


ANALOG_KEYS = [f"input_player{n}_analog_dpad_mode" for n in range(1, 5)]


def test_analog_stick_replaces_the_dpad_by_default_for_four_players():
    # game-experience-tuning D4: RetroArch ANALOG_DPAD_LSTICK = 1; a user default, never fixed
    for key in ANALOG_KEYS:
        assert f'{key} = "1"' in FACTORY.splitlines(), key
        assert key not in CFG
    fixed_layers = [SHARE / "retroarch-core.keys", *SHARE.glob("retroarch-*.cfg")]
    for path in fixed_layers:
        assert "analog_dpad_mode" not in path.read_text(), path.name


def _ledger(tmp_path) -> list[str]:
    path = tmp_path / "card/factory-applied"
    return path.read_text().splitlines() if path.exists() else []


# what RetroArch writes on exit on a card from before the analog default: every key, with
# its own value (analog_dpad_mode "0" = none), the menu, the keyboard and the language the
# user picked
USER_CHOICES = ['menu_driver = "xmb"', 'user_language = "4"', 'menu_scale_factor = "1.000000"',
                'input_player1_a = "k"', 'input_player1_b = "j"']
RA_SAVED = ("\n".join(USER_CHOICES) + "\n" + "".join(f'{k} = "0"\n' for k in ANALOG_KEYS)
            + 'video_threaded = "false"\n')
NEW_DEFAULTS = SHARE / "factory/new-defaults"


def _new_defaults() -> list[tuple[str, str]]:
    lines = [ln.strip() for ln in NEW_DEFAULTS.read_text().splitlines()]
    # a line with a value names what the core saved by itself, for a key already listed
    return [tuple(ln.rsplit(" ", 1)) for ln in lines if ln and not ln.startswith("#") and "=" not in ln]


def test_new_defaults_list_names_keys_of_the_factory_files():
    # "<file-id> <key>": retroarch.cfg or opt:<corename>, each key in that factory file
    entries = _new_defaults()
    # the analog stick (D4) and the official BIOS with its opening (the user, 2026-11-20)
    assert entries == [("retroarch.cfg", k) for k in ANALOG_KEYS] + [
        ("opt:Gambatte", "gambatte_gb_bootloader"), ("opt:gpSP", "gpsp_bios"),
        ("opt:gpSP", "gpsp_boot_mode"),
        # the GBA LCD ghosting by default (the user, 2026-12-01)
        ("opt:gpSP", "gpsp_frame_mixing"), ("opt:Gambatte", "gambatte_mix_frames"),
        # the green screen of the Game Boy (the user, 2026-12-31)
        ("opt:Gambatte", "gambatte_gb_colorization"), ("opt:Gambatte", "gambatte_gb_internal_palette"),
        ("opt:Gambatte", "gambatte_gb_palette_twb64_1"),
        # the vivid colors of the Game Boy Color (the user, 2026-12-31)
        ("opt:Gambatte", "gambatte_gbc_color_correction"),
        # the soft colors of the Game Boy Color and of the GBA (the user, 2026-12-31)
        ("opt:Gambatte", "gambatte_gbc_soft_colors"), ("opt:gpSP", "gpsp_soft_colors"),
        ("opt:Genesis Plus GX", "genesis_plus_gx_bios"),
        ("opt:PCSX-ReARMed", "pcsx_rearmed_bios"),
        ("opt:PCSX-ReARMed", "pcsx_rearmed_show_bios_bootlogo"),
        # the slow screen of the Game Gear (game-integrity-effects 2.1)
        ("opt:Genesis Plus GX", "genesis_plus_gx_lcd_filter"),
        # the same effect on the two other handhelds (the user, 2027-01-02)
        ("opt:Beetle NeoPop", "ngp_lcd_ghosting"), ("opt:Beetle WonderSwan", "wswan_lcd_ghosting"),
        ("opt:FCEUmm", "fceumm_overscan_h_right"), ("opt:FCEUmm", "fceumm_overscan_h_left"),
        ("opt:FCEUmm", "fceumm_overscan_v_top"),
        ("opt:Genesis Plus GX", "genesis_plus_gx_left_border"),
        ("opt:Beetle PCE Fast", "pce_fast_initial_scanline"),
        ("opt:Beetle PCE Fast", "pce_fast_last_scanline"),
        # the dots of the 32X as drawn, on the GA36 only (game-integrity-effects 2.15)
        ("opt:PicoDrive", "picodrive_dither_blend"),
        # Doom at 640x400 over the four cores (the user, 2026-12-13, doom-core)
        ("opt:PrBoom", "prboom-resolution"), ("opt:PrBoom", "prboom-render_threads"),
        ("opt:PrBoom", "prboom-mmap_wads")]
    assert len(entries) == len(set(entries))
    for file_id, key in entries:
        if file_id == "retroarch.cfg":
            text = FACTORY
        else:
            assert file_id.startswith("opt:"), file_id
            name = file_id.removeprefix("opt:")
            files = [FACTORY_OPT_DIR / name / f"{name}.opt", *(SHARE / "factory").glob(f"*/{name}.opt")]
            text = "".join(f.read_text() for f in files if f.exists())
        # a core option key may have "-" and "." (prboom-resolution), as the frontend's awk reads
        assert re.match(r"^[A-Za-z0-9_.-]+$", key) and key in _keys(text), (file_id, key)
        assert key != "user_language"
    # outside factory/retroarch: lume-persist copies that folder to a new card
    assert not (SHARE / "factory/retroarch/new-defaults").exists()


def test_old_card_keeps_the_users_choices_and_gets_only_the_new_defaults(tmp_path):
    # J1 on the GA36: the card had "0" from RetroArch, so adding only missing keys never
    # brought the "1" in. The first start with the record keeps every value the user chose
    # and applies only the lines of factory/new-defaults; everything is recorded
    _, cfg, _ = _frontend(tmp_path, "ga36", RA_SAVED, applied=False)
    lines = cfg.splitlines()
    for key in ANALOG_KEYS:
        assert f'{key} = "1"' in lines and f'{key} = "0"' not in lines, key
        assert sum(1 for line in lines if line.startswith(key + " ")) == 1, key
    assert lines[:len(USER_CHOICES)] == USER_CHOICES
    assert _factory_line("menu_driver") not in lines
    assert _keys(cfg) >= FACTORY_KEYS                       # the keys it lacked arrive
    assert sorted(_ledger(tmp_path)) == sorted(_applied_lines("retroarch.cfg", FACTORY))
    assert 'retroarch.cfg input_player1_analog_dpad_mode="1"' in _ledger(tmp_path)
    assert not list((tmp_path / "card").glob("*.tmp.*"))
    assert not list(cfg_dir(tmp_path).glob("*.tmp.*"))
    # then the record exists: nothing of the user's changes on the next starts
    _, again, _ = _frontend(tmp_path, "r36s")
    assert again.splitlines()[:len(USER_CHOICES)] == USER_CHOICES


def test_old_card_without_new_defaults_changes_nothing_the_user_has(tmp_path):
    env = _opt_env(tmp_path, {})
    (tmp_path / "share/factory/new-defaults").unlink()
    _, cfg, _ = _frontend(tmp_path, "ga36", RA_SAVED, applied=False, env_extra=env)
    assert 'input_player1_analog_dpad_mode = "0"' in cfg.splitlines()
    assert cfg.splitlines()[:len(USER_CHOICES)] == USER_CHOICES
    assert sorted(_ledger(tmp_path)) == sorted(_applied_lines("retroarch.cfg", FACTORY))


def cfg_dir(tmp_path):
    return tmp_path / "home/.config/retroarch"


def test_build_language_never_overrides_the_users_language(tmp_path):
    # FRONTEND.md: the build language only reaches new cards; user_language is never recorded
    _, cfg, _ = _frontend(tmp_path, "ga36", RA_SAVED, applied=False)
    assert 'user_language = "4"' in cfg.splitlines() and _factory_line("user_language") not in cfg
    assert not [line for line in _ledger(tmp_path) if " user_language=" in line]
    # a card that lacks it gets the factory language
    (tmp_path / "b").mkdir()
    _, cfg, _ = _frontend(tmp_path / "b", "ga36", 'menu_driver = "xmb"\n', applied=False)
    assert _factory_line("user_language") in cfg.splitlines()


def test_board_key_that_is_a_factory_default_keeps_the_board_value(tmp_path):
    # video_threaded: factory "false", GA36 board "true"; the fixed keys go in after the
    # factory defaults, so the first application never runs a game with the factory value
    out, cfg, _ = _frontend(tmp_path, "ga36", RA_SAVED, applied=False,
                            args=("-L", "/usr/lib/libretro/x_libretro.so", "/storage/roms/x/g"))
    assert 'during: video_threaded = "true"' in out
    assert cfg.count("video_threaded") == 1


def test_user_turns_the_analog_off_again_and_it_stays(tmp_path):
    _frontend(tmp_path, "ga36", RA_SAVED, applied=False)
    cfg = cfg_dir(tmp_path) / "retroarch.cfg"
    cfg.write_text(cfg.read_text().replace('input_player1_analog_dpad_mode = "1"',
                                           'input_player1_analog_dpad_mode = "0"'))
    for board in ("ga36", "r36s", "ga36"):
        _, text, _ = _frontend(tmp_path, board)
        lines = text.splitlines()
        assert 'input_player1_analog_dpad_mode = "0"' in lines
        assert 'input_player1_analog_dpad_mode = "1"' not in lines
        assert 'input_player2_analog_dpad_mode = "1"' in lines


def test_retroarch_rewriting_every_key_changes_nothing(tmp_path):
    _frontend(tmp_path, "ga36", RA_SAVED, applied=False)
    ledger = tmp_path / "card/factory-applied"
    cfg = cfg_dir(tmp_path) / "retroarch.cfg"
    # RetroArch saves on exit: every key again, in its own order, with the user's values
    lines = cfg.read_text().splitlines()
    lines = [line.replace('menu_scale_factor = "1.000000"', 'menu_scale_factor = "1.100000"')
             for line in reversed(lines)]
    cfg.write_text("\n".join(lines) + "\n")
    saved = cfg.read_text()
    before = ledger.stat()
    _, text, _ = _frontend(tmp_path, "ga36")
    after = ledger.stat()
    assert (after.st_ino, after.st_mtime_ns) == (before.st_ino, before.st_mtime_ns)
    assert text == saved                     # the fixed keys were already in place
    assert 'menu_scale_factor = "1.100000"' in text.splitlines()


def test_new_factory_value_in_a_new_image_is_applied_once(tmp_path):
    # once the card has a record, a factory line missing from it (a changed value or a new
    # key of a later image) is applied once, with no line in factory/new-defaults
    env = _opt_env(tmp_path, {})
    _frontend(tmp_path, "ga36", RA_SAVED, applied=False, env_extra=env)
    cfg = cfg_dir(tmp_path) / "retroarch.cfg"
    assert 'menu_scale_factor = "1.000000"' in cfg.read_text().splitlines()   # bootstrap kept it
    cfg.write_text(cfg.read_text().replace('menu_scale_factor = "1.000000"',
                                           'menu_scale_factor = "1.100000"'))
    # the next image ships another menu scale and a new key: they win once
    factory = tmp_path / "share/factory/retroarch/retroarch.cfg"
    factory.write_text(factory.read_text().replace('menu_scale_factor = "1.500000"',
                                                   'menu_scale_factor = "1.300000"')
                       + 'lume_test_new_key = "7"\n')
    _, text, _ = _frontend(tmp_path, "ga36", env_extra=env)
    assert 'menu_scale_factor = "1.300000"' in text.splitlines()
    assert 'lume_test_new_key = "7"' in text.splitlines()
    assert 'menu_driver = "xmb"' in text.splitlines()                     # still the user's
    assert 'retroarch.cfg menu_scale_factor="1.300000"' in _ledger(tmp_path)
    assert 'retroarch.cfg menu_scale_factor="1.500000"' in _ledger(tmp_path)   # history kept
    assert 'input_player1_analog_dpad_mode = "1"' in text.splitlines()
    # then the user's choice stays
    cfg.write_text(text.replace('menu_scale_factor = "1.300000"', 'menu_scale_factor = "1.000000"'))
    _, text, _ = _frontend(tmp_path, "ga36", env_extra=env)
    assert 'menu_scale_factor = "1.000000"' in text.splitlines()
    assert len(_ledger(tmp_path)) == len(set(_ledger(tmp_path)))


def test_new_card_is_born_from_the_factory_with_every_default_recorded(tmp_path):
    _, cfg, _ = _frontend(tmp_path, "ga36", applied=False)
    assert _keys(cfg) >= FACTORY_KEYS
    assert "# " in cfg                                   # a copy, with the factory comments
    assert sorted(_ledger(tmp_path)) == sorted(_applied_lines("retroarch.cfg", FACTORY))
    ledger = tmp_path / "card/factory-applied"
    before = ledger.stat()
    _, again, _ = _frontend(tmp_path, "ga36")
    after = ledger.stat()
    assert again == cfg
    assert (after.st_ino, after.st_mtime_ns) == (before.st_ino, before.st_mtime_ns)


def test_no_writable_record_applies_nothing(tmp_path):
    # without the card (no ROMS) the record cannot be written: the user's values stay
    blocker = tmp_path / "card"
    blocker.write_text("not a folder\n")
    _, cfg, _ = _frontend(tmp_path, "ga36", RA_SAVED, applied=False)
    assert 'input_player1_analog_dpad_mode = "0"' in cfg.splitlines()
    assert not list(cfg_dir(tmp_path).glob("*.tmp.*"))


def _opt_env(tmp_path, opts: dict[str, str], cores: dict[str, str] | None = None,
             info_text=None) -> dict:
    """A share with factory .opt files ({corename: text}) and .info files for the cores."""
    share = tmp_path / "share"
    if not share.exists():
        shutil.copytree(SHARE, share)
    for name, text in opts.items():
        d = share / "factory/retroarch/config" / name
        d.mkdir(parents=True, exist_ok=True)
        (d / f"{name}.opt").write_text(text)
    info = tmp_path / "info"
    info.mkdir(exist_ok=True)
    for core, name in (cores if cores is not None else _corenames()).items():
        body = info_text(name) if info_text else f'display_name = "x"\ncorename = "{name}"\n'
        (info / f"{core}_libretro.info").write_text(body)
    return {"LUME_SHARE": str(share), "LUME_INFO": str(info)}


GPGX = ("-L", "/usr/lib/libretro/genesis_plus_gx_libretro.so", "/storage/roms/megadrive/x.md")
GPGX_OPT = 'genesis_plus_gx_ym2612 = "nuked (ym2612)"\ngenesis_plus_gx_audio_filter = "low-pass"\n'


def _user_opt(tmp_path, name="Genesis Plus GX"):
    return tmp_path / "home/.config/retroarch/config" / name / f"{name}.opt"


def test_core_options_file_that_does_not_exist_is_born_equal_to_the_factory(tmp_path):
    env = _opt_env(tmp_path, {"Genesis Plus GX": GPGX_OPT})
    _frontend(tmp_path, "ga36", "", args=GPGX, env_extra=env)
    assert _user_opt(tmp_path).read_text() == GPGX_OPT
    assert not list(_user_opt(tmp_path).parent.glob("*.tmp.*"))
    # a new core folder of the card: its defaults are recorded as applied
    assert sorted(line for line in _ledger(tmp_path) if line.startswith("opt:")) == sorted(
        _applied_lines("opt:Genesis Plus GX", GPGX_OPT, keep=()))


def test_core_options_the_user_had_are_kept_and_later_values_apply_once(tmp_path):
    # RetroArch writes every option of the core. A card whose record has no line of this
    # .opt yet (the record was born at the retroarch.cfg) keeps the user's options and only
    # gets the ones it lacks; everything is recorded
    env = _opt_env(tmp_path, {"Genesis Plus GX": GPGX_OPT})
    opt = _user_opt(tmp_path)
    opt.parent.mkdir(parents=True)
    opt.write_text('genesis_plus_gx_ym2612 = "mame (ym2612)"\ngenesis_plus_gx_bram = "per game"\n')
    _frontend(tmp_path, "ga36", "", args=GPGX, env_extra=env)
    assert opt.read_text().splitlines() == [
        'genesis_plus_gx_ym2612 = "mame (ym2612)"', 'genesis_plus_gx_bram = "per game"',
        'genesis_plus_gx_audio_filter = "low-pass"']
    assert 'opt:Genesis Plus GX genesis_plus_gx_ym2612="nuked (ym2612)"' in _ledger(tmp_path)
    assert 'opt:Genesis Plus GX genesis_plus_gx_audio_filter="low-pass"' in _ledger(tmp_path)
    # RetroArch rewrites the file in its order: it stays, nothing is written
    opt.write_text('genesis_plus_gx_bram = "per game"\ngenesis_plus_gx_audio_filter = "low-pass"\n'
                   'genesis_plus_gx_ym2612 = "mame (ym2612)"\n')
    ledger = tmp_path / "card/factory-applied"
    before, ledger_before = opt.stat(), ledger.stat()
    _frontend(tmp_path, "ga36", args=GPGX, env_extra=env)
    after, ledger_after = opt.stat(), ledger.stat()
    assert (after.st_ino, after.st_mtime_ns) == (before.st_ino, before.st_mtime_ns)
    assert (ledger_after.st_ino, ledger_after.st_mtime_ns) == (ledger_before.st_ino,
                                                               ledger_before.st_mtime_ns)
    assert 'genesis_plus_gx_ym2612 = "mame (ym2612)"' in opt.read_text().splitlines()
    # a new factory value of the option in a later image wins once
    factory = tmp_path / "share/factory/retroarch/config/Genesis Plus GX/Genesis Plus GX.opt"
    factory.write_text(GPGX_OPT.replace("nuked", "ymfm"))
    _frontend(tmp_path, "ga36", args=GPGX, env_extra=env)
    assert 'genesis_plus_gx_ym2612 = "ymfm (ym2612)"' in opt.read_text().splitlines()
    assert opt.read_text().count("genesis_plus_gx_ym2612") == 1
    assert 'genesis_plus_gx_bram = "per game"' in opt.read_text().splitlines()


def test_core_option_in_the_new_defaults_list_wins_once_over_the_users(tmp_path):
    env = _opt_env(tmp_path, {"Genesis Plus GX": GPGX_OPT})
    (tmp_path / "share/factory/new-defaults").write_text(
        "# test\nopt:Genesis Plus GX genesis_plus_gx_ym2612\n")
    opt = _user_opt(tmp_path)
    opt.parent.mkdir(parents=True)
    opt.write_text('genesis_plus_gx_ym2612 = "mame (ym2612)"\n'
                   'genesis_plus_gx_audio_filter = "none"\n')
    _frontend(tmp_path, "ga36", "", args=GPGX, env_extra=env)
    assert opt.read_text().splitlines() == [
        'genesis_plus_gx_ym2612 = "nuked (ym2612)"', 'genesis_plus_gx_audio_filter = "none"']
    opt.write_text('genesis_plus_gx_ym2612 = "mame (ym2612)"\n'
                   'genesis_plus_gx_audio_filter = "none"\n')
    _frontend(tmp_path, "ga36", args=GPGX, env_extra=env)
    assert 'genesis_plus_gx_ym2612 = "mame (ym2612)"' in opt.read_text().splitlines()


GB = ("-L", "/usr/lib/libretro/gambatte_lume_libretro.so", "/storage/roms/gb/x.gb")
MIX = "gambatte_mix_frames"


GB_OPT = {"Gambatte": "gambatte_gb_bootloader = \"enabled\"\n" + MIX + " = \"lcd_ghosting\"\n"}


@pytest.mark.parametrize("card, after", [
    ("mix", "lcd_ghosting"),                            # the default of 2026-12-28, not touched since
    ("disabled", "disabled"),                           # the player turned it off after that
    ("lcd_ghosting_fast", "lcd_ghosting_fast"),
    ("lcd_ghosting", "lcd_ghosting"),                   # the player was there before us
    (None, "lcd_ghosting"),
])
def test_a_card_with_the_old_game_boy_default_gets_the_new_one_unless_the_player_chose(tmp_path, card, after):
    env = _opt_env(tmp_path, GB_OPT)
    _frontend(tmp_path, "ga36", "", args=GB, env_extra=env)
    ledger = tmp_path / "card/factory-applied"
    ledger.write_text(ledger.read_text().replace(f'{MIX}="lcd_ghosting"', f'{MIX}="mix"'))
    opt = _user_opt(tmp_path, "Gambatte")
    opt.write_text('gambatte_gb_bootloader = "enabled"\n' + (f'{MIX} = "{card}"\n' if card else "")
                   + 'gambatte_gb_colorization = "GBC"\n')
    _frontend(tmp_path, "ga36", args=GB, env_extra=env)
    assert f'{MIX} = "{after}"' in opt.read_text().splitlines()
    assert opt.read_text().count(MIX) == 1
    assert 'gambatte_gb_colorization = "GBC"' in opt.read_text().splitlines()
    assert f'opt:Gambatte {MIX}="lcd_ghosting"' in _ledger(tmp_path)
    # once: what the player picks later stays, the old default too
    opt.write_text(opt.read_text().replace(f'{MIX} = "{after}"', f'{MIX} = "mix"'))
    _frontend(tmp_path, "ga36", args=GB, env_extra=env)
    assert f'{MIX} = "mix"' in opt.read_text().splitlines()
    assert len(_ledger(tmp_path)) == len(set(_ledger(tmp_path)))


def test_the_game_boy_ships_the_slow_screen_of_the_core():
    # the user, 2026-12-30: LCD Ghosting (Accurate), knowing that a third of the flicker stays
    lines = (FACTORY_OPT_DIR / "Gambatte/Gambatte.opt").read_text().splitlines()
    assert lines[:2] == ['gambatte_gb_bootloader = "enabled"', f'{MIX} = "lcd_ghosting"']


@pytest.mark.parametrize("card, after", [
    (None, "internal"), ("disabled", "internal"),   # "disabled" is what RetroArch saved by itself
    ("GBC", "internal"),                             # once; what is picked later stays
])
def test_the_game_boy_ships_the_green_screen_and_a_later_choice_stays(tmp_path, card, after):
    # the user, 2026-12-31
    text = (FACTORY_OPT_DIR / "Gambatte/Gambatte.opt").read_text()
    green = ['gambatte_gb_colorization = "internal"', 'gambatte_gb_internal_palette = "TWB64 - Pack 1"',
             'gambatte_gb_palette_twb64_1 = "TWB64 022 - Greenscale Ver."',
             'gambatte_gbc_color_correction = "disabled"',   # the hues of the Color as the games have them
             'gambatte_gbc_soft_colors = "light"']           # and a little less strong
    assert text.splitlines()[2:] == green
    env = _opt_env(tmp_path, {"Gambatte": text})
    opt = _user_opt(tmp_path, "Gambatte")
    opt.parent.mkdir(parents=True)
    opt.write_text('gambatte_gbc_color_correction = "GBC only"\n'
                   + (f'gambatte_gb_colorization = "{card}"\n' if card else ""))
    _frontend(tmp_path, "ga36", "", args=GB, env_extra=env)
    assert set(green) <= set(opt.read_text().splitlines())
    opt.write_text(opt.read_text().replace(green[0], 'gambatte_gb_colorization = "disabled"'))
    _frontend(tmp_path, "ga36", args=GB, env_extra=env)
    assert 'gambatte_gb_colorization = "disabled"' in opt.read_text().splitlines()


def test_the_soft_colors_reach_a_card_once_and_a_later_choice_stays(tmp_path):
    # the user, 2026-12-31: the GBA, whose card has a record from before the option existed
    text = (FACTORY_OPT_DIR / "gpSP/gpSP.opt").read_text()
    soft = 'gpsp_soft_colors = "light"'
    assert soft in text.splitlines()
    env = _opt_env(tmp_path, {"gpSP": text.replace(soft + "\n", "")})
    gba = ["-L", "/usr/lib/libretro/gpsp_lume_libretro.so", "/roms/gba/a.gba"]
    _frontend(tmp_path, "ga36", "", args=gba, env_extra=env)
    opt = _user_opt(tmp_path, "gpSP")
    opt.write_text(opt.read_text() + 'gpsp_soft_colors = "disabled"\n')   # RetroArch saves the core's default
    env = _opt_env(tmp_path, {"gpSP": text})
    _frontend(tmp_path, "ga36", args=gba, env_extra=env)
    assert soft in opt.read_text().splitlines()
    opt.write_text(opt.read_text().replace(soft, 'gpsp_soft_colors = "calm"'))
    _frontend(tmp_path, "ga36", args=gba, env_extra=env)
    assert 'gpsp_soft_colors = "calm"' in opt.read_text().splitlines()


def test_a_card_from_before_the_game_boy_default_gets_it_over_the_saved_disabled(tmp_path):
    # RetroArch saved "disabled", the core's own default: with no older line in the record it is no choice
    env = _opt_env(tmp_path, GB_OPT)
    opt = _user_opt(tmp_path, "Gambatte")
    opt.parent.mkdir(parents=True)
    opt.write_text(f'{MIX} = "disabled"\n')
    _frontend(tmp_path, "ga36", "", args=GB, env_extra=env)
    assert f'{MIX} = "lcd_ghosting"' in opt.read_text().splitlines()


@pytest.mark.parametrize("name, core, key", [
    ("Beetle NeoPop", "mednafen_ngp_lto_lume", "ngp_lcd_ghosting"),
    ("Beetle WonderSwan", "mednafen_wswan_lume", "wswan_lcd_ghosting"),
])
@pytest.mark.parametrize("card, after", [
    ("enabled", "steady"),          # what the core saved by itself: nobody chose it
    (None, "steady"),
    ("disabled", "disabled"),       # only a player turns it off
    ("ghost", "ghost"),
])
def test_the_steady_screen_of_the_handhelds_keeps_a_choice_of_before_the_record(tmp_path, name, core, key, card, after):
    # the user, 2027-01-02. The core had its effect on with no factory file: the card has no record of it
    text = (FACTORY_OPT_DIR / name / f"{name}.opt").read_text()
    assert text == f'{key} = "steady"\n'
    env = _opt_env(tmp_path, {name: text}, cores={core: name})
    args = ("-L", f"/usr/lib/libretro/{core}_libretro.so", "/storage/roms/x/game")
    opt = _user_opt(tmp_path, name)
    opt.parent.mkdir(parents=True)
    opt.write_text('other = "1"\n' + (f'{key} = "{card}"\n' if card else ""))
    _frontend(tmp_path, "ga36", "", args=args, env_extra=env)
    assert opt.read_text().splitlines() == ['other = "1"', f'{key} = "{after}"']
    # only what was really given is recorded, and a later choice stays, the old default too
    assert [line for line in _ledger(tmp_path) if line.startswith("opt:")] == [f'opt:{name} {key}="steady"']
    opt.write_text(f'{key} = "enabled"\n')
    _frontend(tmp_path, "ga36", args=args, env_extra=env)
    assert opt.read_text() == f'{key} = "enabled"\n'


@pytest.mark.parametrize("recorded, card, after", [
    (True, "blend", "steady"),          # the default of before, not touched since
    (True, "disabled", "disabled"),     # the player turned it off after that
    (True, "ghost", "ghost"),
    (False, "disabled", "steady"),      # from before any record: RetroArch saved it by itself
])
def test_the_steady_screen_of_the_game_gear_replaces_the_old_default_and_not_a_choice(tmp_path, recorded, card, after):
    key = "genesis_plus_gx_lcd_filter"
    text = (FACTORY_OPT_DIR / "Genesis Plus GX/Genesis Plus GX.opt").read_text()
    assert f'{key} = "steady"' in text.splitlines()
    env = _opt_env(tmp_path, {"Genesis Plus GX": text.replace('"steady"', '"blend"')})
    opt = _user_opt(tmp_path)
    if recorded:
        _frontend(tmp_path, "ga36", "", args=GPGX, env_extra=env)
        opt.write_text(opt.read_text().replace(f'{key} = "blend"', f'{key} = "{card}"'))
    else:
        opt.parent.mkdir(parents=True)
        opt.write_text(f'{key} = "{card}"\n')
    _opt_env(tmp_path, {"Genesis Plus GX": text})
    _frontend(tmp_path, "ga36", *([] if recorded else [""]), args=GPGX, env_extra=env)
    assert [x for x in opt.read_text().splitlines() if x.startswith(key)] == [f'{key} = "{after}"']
    assert f'opt:Genesis Plus GX {key}="steady"' in _ledger(tmp_path)


PICO = ("-L", "/usr/lib/libretro/picodrive_lume_libretro.so", "/storage/roms/sega32x/x.32x")
DOTS = "picodrive_dither_blend"


def _dots(path):
    return [line for line in path.read_text().splitlines() if line.startswith(DOTS)]


@pytest.mark.parametrize("board, saved, after", [
    ("ga36", "enabled", "disabled"),    # RetroArch saved it by itself
    ("ga36", "half", "half"),           # a choice of the player
    ("ga36", "disabled", "disabled"),
    ("r36s", "enabled", "enabled"),     # nothing of the other console reaches it
    ("r36s", "disabled", "disabled"),
])
def test_the_dots_of_the_32x_are_joined_on_the_r36s_only(tmp_path, board, saved, after):
    env = _opt_env(tmp_path, {}, cores={"picodrive_lume": "PicoDrive (Lume)"})
    opt = _user_opt(tmp_path, "PicoDrive")
    opt.parent.mkdir(parents=True)
    before = f'picodrive_region = "Auto"\n{DOTS} = "{saved}"\n'
    opt.write_text(before)
    game = opt.parent / "x.opt"                       # the options of one game
    game.write_text(f'{DOTS} = "enabled"\n')
    _frontend(tmp_path, board, "", args=PICO, env_extra=env)
    assert opt.read_text() == before.replace(saved, after)
    assert [x for x in _ledger(tmp_path) if "PicoDrive" in x] == ([f'opt:PicoDrive {DOTS}="disabled"'] if board == "ga36" else [])
    # what the player picks afterwards stays
    opt.write_text(f'{DOTS} = "enabled"\n')
    _frontend(tmp_path, board, args=PICO, env_extra=env)
    assert _dots(opt) == [f'{DOTS} = "enabled"']
    assert game.read_text() == f'{DOTS} = "enabled"\n'


def test_a_new_card_has_the_dots_of_its_console(tmp_path):
    for board in ("ga36", "r36s"):
        home = tmp_path / board
        home.mkdir()
        env = _opt_env(home, {}, cores={"picodrive_lume": "PicoDrive (Lume)"})
        _frontend(home, board, "", args=PICO, env_extra=env)
        opt = _user_opt(home, "PicoDrive")
        assert opt.exists() == (board == "ga36") and (board == "r36s" or _dots(opt) == [f'{DOTS} = "disabled"'])


def test_the_dots_of_card_2_follow_card_1_and_its_own_choice_stays(tmp_path):
    env = _env2(tmp_path, {})
    env = {**env, **_opt_env(tmp_path, {}, {"picodrive_lume": "PicoDrive (Lume)"})}
    _, conf, args = _card2(tmp_path, PICO)
    _write(_user_opt(tmp_path, "PicoDrive"), f'{DOTS} = "enabled"\n')
    _frontend(tmp_path, "ga36", "", args=args, env_extra=env)
    opt = conf / "PicoDrive/PicoDrive.opt"
    assert _dots(opt) == [f'{DOTS} = "disabled"']
    opt.write_text(f'{DOTS} = "enabled"\n')
    _frontend(tmp_path, "ga36", args=args, env_extra=env)
    assert _dots(opt) == [f'{DOTS} = "enabled"']


def test_the_options_of_one_console_are_outside_the_folder_of_a_new_card():
    files = sorted(p.relative_to(SHARE / "factory") for p in (SHARE / "factory").glob("*/*.opt"))
    assert [str(p) for p in files] == ["ga36/PicoDrive.opt"]


EDGES = {  # what the tube hid (game-integrity-effects 2.16): corename, core, what RetroArch had saved
    "FCEUmm": ("fceumm_lume", {"fceumm_overscan_h_right": ("0", "8"), "fceumm_overscan_h_left": ("0", "8"),
                               "fceumm_overscan_v_top": ("8", "16")}),
    "Genesis Plus GX": ("genesis_plus_gx_lume", {"genesis_plus_gx_left_border": ("disabled", "left border")}),
    "Beetle PCE Fast": ("mednafen_pce_fast", {"pce_fast_initial_scanline": ("3", "4"),
                                              "pce_fast_last_scanline": ("242", "235")}),
}


@pytest.mark.parametrize("name", EDGES)
def test_the_hidden_edges_reach_an_old_card_once_and_a_later_choice_stays(tmp_path, name):
    core, keys = EDGES[name]
    # the value the core had saved is named, so that another one stays the player's
    named = NEW_DEFAULTS.read_text().splitlines()
    assert {f'opt:{name} {k}="{old}"' for k, (old, _) in keys.items()} <= set(named)
    text =(FACTORY_OPT_DIR / name / f"{name}.opt").read_text()
    env = _opt_env(tmp_path, {name: text}, cores={core: name})
    args = ("-L", f"/usr/lib/libretro/{core}_libretro.so", "/storage/roms/x/game")
    opt = _user_opt(tmp_path, name)
    opt.parent.mkdir(parents=True)
    opt.write_text("".join(f'{k} = "{old}"\n' for k, (old, _) in keys.items()))
    _frontend(tmp_path, "ga36", "", args=args, env_extra=env)
    assert {f'{k} = "{new}"' for k, (_, new) in keys.items()} <= set(opt.read_text().splitlines())
    off = "".join(f'{k} = "{old}"\n' for k, (old, _) in keys.items())
    opt.write_text(off)
    _frontend(tmp_path, "ga36", args=args, env_extra=env)
    # (the file may get other factory keys it lacks; the ones turned off stay off, once each)
    lines = opt.read_text().splitlines()
    assert set(off.splitlines()) <= set(lines)
    assert all(sum(line.startswith(f"{k} = ") for line in lines) == 1 for k in keys)


def test_core_option_keys_with_a_dash_are_seeded_and_recorded(tmp_path):
    # the options of parallel_n64 are named "parallel-n64-..." (psp-n64-portmaster 2.3): a
    # user file that lacks one gets it, every key is recorded, a later value applies once
    opt_text = 'parallel-n64-gfxplugin = "gln64"\nparallel-n64-screensize = "320x240"\n'
    env = _opt_env(tmp_path, {"ParaLLEl N64": opt_text}, cores={"parallel_n64": "ParaLLEl N64"})
    args = ("-L", "/usr/lib/libretro/parallel_n64_libretro.so", "/storage/roms/n64/x.z64")
    opt = _user_opt(tmp_path, "ParaLLEl N64")
    opt.parent.mkdir(parents=True)
    opt.write_text('parallel-n64-gfxplugin = "glide64"\n')
    _frontend(tmp_path, "ga36", "", args=args, env_extra=env)
    assert opt.read_text().splitlines() == [
        'parallel-n64-gfxplugin = "glide64"', 'parallel-n64-screensize = "320x240"']
    assert sorted(line for line in _ledger(tmp_path) if line.startswith("opt:")) == sorted(
        _applied_lines("opt:ParaLLEl N64", opt_text, keep=()))
    factory = tmp_path / "share/factory/retroarch/config/ParaLLEl N64/ParaLLEl N64.opt"
    factory.write_text(opt_text.replace("320x240", "640x480"))
    _frontend(tmp_path, "ga36", args=args, env_extra=env)
    assert opt.read_text().splitlines() == [
        'parallel-n64-gfxplugin = "glide64"', 'parallel-n64-screensize = "640x480"']


def test_core_options_only_for_the_core_of_the_run(tmp_path):
    env = _opt_env(tmp_path, {"Genesis Plus GX": GPGX_OPT, "PCSX-ReARMed": 'pcsx_rearmed_x = "1"\n'})
    _frontend(tmp_path, "ga36", "", args=GPGX, env_extra=env)
    assert _user_opt(tmp_path).exists()
    assert not _user_opt(tmp_path, "PCSX-ReARMed").exists()
    # the menu without a game (no -L) touches no core options
    _frontend(tmp_path, "ga36", env_extra=env)
    assert not _user_opt(tmp_path, "PCSX-ReARMed").exists()
    # a core without factory options or without a .info gets nothing
    snes = ("-L", "/usr/lib/libretro/snes9x2005_plus_libretro.so", "/storage/roms/snes/x.sfc")
    _frontend(tmp_path, "ga36", args=snes, env_extra=env)
    assert not (tmp_path / "home/.config/retroarch/config/Snes9x 2005 Plus").exists()
    (tmp_path / "b").mkdir()
    env_no_info = _opt_env(tmp_path / "b", {"Genesis Plus GX": GPGX_OPT}, cores={})
    _frontend(tmp_path / "b", "ga36", "", args=GPGX, env_extra=env_no_info)
    assert not _user_opt(tmp_path / "b").exists()


GPGX_LUME = ("-L", "/usr/lib/libretro/genesis_plus_gx_lume_libretro.so",
             "/storage/roms/megadrive/x.md")


def test_lume_core_uses_the_options_folder_of_its_upstream_core(tmp_path):
    # RetroArch names the options folder after the library_name the core reports, which the
    # _lume build keeps (GA36, 2026-11-20); only its .info corename has the " (Lume)" suffix.
    # The factory options of a _lume core land in the upstream folder, next to the user's
    env = _opt_env(tmp_path, {}, cores={"genesis_plus_gx_lume": "Genesis Plus GX (Lume)"})
    cfg = tmp_path / "home/.config/retroarch/config"
    (cfg / "Genesis Plus GX").mkdir(parents=True)
    (cfg / "Genesis Plus GX/Genesis Plus GX.opt").write_text(
        'genesis_plus_gx_bram = "per game"\ngenesis_plus_gx_bios = "disabled"\n')
    _frontend(tmp_path, "ga36", "", args=GPGX_LUME, env_extra=env)
    # an old card (no record of this file): only the new-defaults keys win, once
    assert (cfg / "Genesis Plus GX/Genesis Plus GX.opt").read_text().splitlines() == [
        'genesis_plus_gx_bram = "per game"', 'genesis_plus_gx_bios = "enabled"',
        'genesis_plus_gx_lcd_filter = "steady"', 'genesis_plus_gx_left_border = "left border"']
    assert sorted(p.name for p in cfg.iterdir()) == ["Genesis Plus GX"]
    # the user turns it off again and it stays
    (cfg / "Genesis Plus GX/Genesis Plus GX.opt").write_text('genesis_plus_gx_bios = "disabled"\n')
    _frontend(tmp_path, "ga36", args=GPGX_LUME, env_extra=env)
    assert 'genesis_plus_gx_bios = "disabled"' in (cfg / "Genesis Plus GX/Genesis Plus GX.opt").read_text()


def test_corename_is_read_with_any_spacing(tmp_path):
    for i, fmt in enumerate(('corename="{}"\n', 'corename\t=\t"{}"  \n', 'corename = {}\n')):
        base = tmp_path / str(i)
        base.mkdir()
        env = _opt_env(base, {"Genesis Plus GX": GPGX_OPT}, cores={"genesis_plus_gx": "Genesis Plus GX"},
                       info_text=lambda name, fmt=fmt: f'display_name = "corename"\n{fmt.format(name)}')
        _frontend(base, "ga36", "", args=GPGX, env_extra=env)
        assert _user_opt(base).read_text() == GPGX_OPT, fmt


def test_corename_fixture_covers_every_installed_core():
    # the core files of the libretro-* packages (package name with "_" for "-")
    # (the common list and the hardware lists: the armv7-only Cyclone builds are in the GA36's)
    packages = [line.split("#", 1)[0].strip()
                for path in [REPO_ROOT / "rootfs/packages.txt",
                             *sorted((REPO_ROOT / "board").glob("*/hw-packages.txt"))]
                for line in path.read_text().splitlines()]
    cores = {p.removeprefix("libretro-").replace("-", "_") for p in packages
             if p.startswith("libretro-") and p != "libretro-core-info"}
    # the fixture also names the cores whose aport is kept out of the image (the _lume builds
    # not adopted, the suspended ones, the upstream builds they replaced): every line is a core
    # with an aport (test_cores_lume reads them)
    from lume_tool import cores_lume
    aports = {p.removeprefix("libretro-").replace("-", "_")
              for v in cores_lume.VARIANTS for p in (v.upstream, v.package)}
    assert cores <= set(_corenames())
    # (tamagotchi-core 1.2, saturn-emulator 2.1: one package, no _lume variant)
    assert set(_corenames()) <= aports | {"tamagotchi", "yabause"}


def test_factory_option_folders_are_corenames_of_installed_cores():
    # RetroArch looks for config/<corename>/<corename>.opt; a folder with another name would
    # never be seeded. No factory options yet (task 8.1 adds them): the check still runs
    names = set(_corenames().values())
    # (config/remaps holds the factory core remaps, tested below)
    folders = sorted(p for p in FACTORY_OPT_DIR.iterdir() if p.name != "remaps") if FACTORY_OPT_DIR.exists() else []
    for folder in folders:
        assert folder.is_dir() and folder.name in names, folder.name
        assert [p.name for p in folder.iterdir()] == [f"{folder.name}.opt"], folder.name
        text = folder.joinpath(f"{folder.name}.opt").read_text()
        # (a core option key may have "-" and ".": parallel-n64-screensize)
        assert all(re.match(r'^[\w.-]+ = ".*"$', line) for line in text.splitlines()), folder.name


def test_shipped_factory_options_reach_the_user_through_the_frontend(tmp_path):
    # every shipped factory .opt is found through the corename of its core's .info
    env = _opt_env(tmp_path, {})
    by_name = {name: core for core, name in _corenames().items()}
    folders = sorted(p for p in FACTORY_OPT_DIR.iterdir() if p.name != "remaps") if FACTORY_OPT_DIR.exists() else []
    for folder in folders:
        core = by_name[folder.name]
        args = ("-L", f"/usr/lib/libretro/{core}_libretro.so", "/storage/roms/x/game")
        _frontend(tmp_path, "ga36", "", args=args, env_extra=env)
        user = _user_opt(tmp_path, folder.name)
        assert user.read_text() == (folder / f"{folder.name}.opt").read_text()


def test_catalog_lume_cores_reach_the_factory_options_of_their_upstream_core(tmp_path):
    # psp-n64-portmaster 2.4: the image ships only the _lume N64 cores, whose
    # .info corename is "<name> (Lume)"; RetroArch keeps their options in the folder of the
    # library_name the core reports (the upstream one), where the factory .opt is
    from lume_tool import catalog
    corenames = _corenames()
    env = _opt_env(tmp_path, {})
    seen = set()
    for core in catalog.load()["cores"]:
        name = corenames[core].removesuffix(" (Lume)")
        if not core.endswith("_lume") or not (FACTORY_OPT_DIR / name).is_dir():
            continue
        seen.add(core)
        args = ("-L", f"/usr/lib/libretro/{core}_libretro.so", "/storage/roms/x/game")
        _frontend(tmp_path, "ga36", "", args=args, env_extra=env)
        user = _user_opt(tmp_path, name)
        assert user.read_text() == (FACTORY_OPT_DIR / name / f"{name}.opt").read_text(), core
        assert not _user_opt(tmp_path, corenames[core]).exists(), core
    assert "parallel_n64_lume" in seen and "mupen64plus_next_lume" not in seen


# --- factory core remaps (doom-core: the Doom two-stick device) ---

REMAPS_DIR = FACTORY_OPT_DIR / "remaps"
PRBOOM_LUME = ("-L", "/usr/lib/libretro/prboom_lume_libretro.so", "/storage/roms/doom/x.wad")


def _user_remap(tmp_path, name="PrBoom"):
    return tmp_path / "home/.config/retroarch/config/remaps" / name / f"{name}.rmp"


def test_factory_remaps_are_corenames_with_the_doom_two_stick_device():
    names = set(_corenames().values())
    folders = sorted(REMAPS_DIR.iterdir())
    assert [f.name for f in folders] == ["PrBoom"]
    for folder in folders:
        assert folder.name in names and [p.name for p in folder.iterdir()] == [f"{folder.name}.rmp"]
    # RETRO_DEVICE_SUBCLASS(RETRO_DEVICE_ANALOG, 2): the core's "Gamepad Modern"
    assert (REMAPS_DIR / "PrBoom/PrBoom.rmp").read_text() == 'input_libretro_device_p1 = "773"\n'


def test_factory_remap_reaches_a_card_without_one_and_never_replaces_the_users(tmp_path):
    env = _opt_env(tmp_path, {})
    _frontend(tmp_path, "ga36", "", args=PRBOOM_LUME, env_extra=env)
    assert _user_remap(tmp_path).read_text() == (REMAPS_DIR / "PrBoom/PrBoom.rmp").read_text()
    # the user's own remap of the core (another device, saved from the menu) stays
    _user_remap(tmp_path).write_text('input_libretro_device_p1 = "1"\n')
    _frontend(tmp_path, "ga36", args=PRBOOM_LUME, env_extra=env)
    assert _user_remap(tmp_path).read_text() == 'input_libretro_device_p1 = "1"\n'
    # another core gets no remap
    _frontend(tmp_path, "ga36", args=GPGX, env_extra=env)
    assert sorted(p.name for p in _user_remap(tmp_path).parent.parent.iterdir()) == ["PrBoom"]


# --- a game of card 2 (second-card D19) ---

FACTORY_REMAP = (REMAPS_DIR / "PrBoom/PrBoom.rmp").read_text()
MD = "Genesis Plus GX"


def _card2(tmp_path, args=GPGX):
    """(card 2, its config folder, the arguments lume-ui gives a game of it)."""
    card = tmp_path / "storage2"
    conf = card / "system/retroarch/config"
    pairs = (f"savefile_directory={card}/saves", f"savestate_directory={card}/states",
             f"rgui_config_directory={conf}", f"input_remapping_directory={conf}/remaps")
    rom = args[2].replace("/storage/", f"{card}/")
    return card, conf, tuple(a for p in pairs for a in ("--lume-set", p)) + (*args[:2], rom)


def _tree(*roots: Path) -> dict[str, str]:
    return {str(p): hashlib.sha256(p.read_bytes()).hexdigest()
            for root in roots for p in sorted(root.rglob("*")) if p.is_file()}


def _card1(tmp_path) -> dict[str, str]:
    """What card 1 keeps: its own folder and the RetroArch folder lume-persist copies to it."""
    return _tree(tmp_path / "card", cfg_dir(tmp_path))


def _env2(tmp_path, opts=None) -> dict:
    return {**_opt_env(tmp_path, {MD: GPGX_OPT} if opts is None else opts),
            "LUME_STORAGE2": str(tmp_path / "storage2")}


def _write(path: Path, text: str):
    path.parent.mkdir(parents=True, exist_ok=True)
    path.write_text(text)


def test_card_2_starts_a_core_from_card_1_and_then_goes_its_own_way(tmp_path):
    env = _env2(tmp_path)
    conf1 = cfg_dir(tmp_path) / "config"
    _write(conf1 / MD / f"{MD}.opt", 'genesis_plus_gx_ym2612 = "mame (ym2612)"\n')
    _write(conf1 / MD / "megadrive.opt", 'genesis_plus_gx_bram = "per game"\n')
    _write(conf1 / MD / "x.opt", 'genesis_plus_gx_bram = "of the game of card 1"\n')
    _write(conf1 / "remaps" / MD / f"{MD}.rmp", 'input_player1_btn_a = "1"\n')
    _write(conf1 / "remaps" / MD / "x.rmp", 'input_player1_btn_a = "9"\n')
    _frontend(tmp_path, "ga36", 'savefile_directory = "/storage/saves"\n', args=GPGX, env_extra=env)
    one = _card1(tmp_path)
    card, conf, args = _card2(tmp_path)
    out, _, _ = _frontend(tmp_path, "ga36", args=args, env_extra=env)
    assert _card1(tmp_path) == one
    assert args[-1] in out and "--lume-set" not in out
    # the core's files and its folder's, never the ones of a game of card 1
    files = {str(p.relative_to(conf)) for p in conf.rglob("*") if p.is_file()}
    assert files == {f"{MD}/{MD}.opt", f"{MD}/megadrive.opt", f"remaps/{MD}/{MD}.rmp", ".lume-applied"}
    for f in files - {".lume-applied"}:
        assert (conf / f).read_text() == (conf1 / f).read_text(), f
    # each card its own way, in both directions
    opt = conf / MD / f"{MD}.opt"
    opt.write_text(opt.read_text().replace("mame (ym2612)", "of card 2"))
    (conf / "remaps" / MD / f"{MD}.rmp").write_text('input_player1_btn_a = "2"\n')
    two = _tree(card)
    _frontend(tmp_path, "ga36", args=args, env_extra=env)
    assert (_card1(tmp_path), _tree(card)) == (one, two)
    _write(conf1 / MD / f"{MD}.opt", GPGX_OPT.replace("nuked", "of card 1"))
    _frontend(tmp_path, "ga36", args=GPGX, env_extra=env)
    assert _tree(card) == two
    # a new factory value counts once on each card
    _write(tmp_path / f"share/factory/retroarch/config/{MD}/{MD}.opt", GPGX_OPT.replace("nuked", "ymfm"))
    one = _card1(tmp_path)
    _frontend(tmp_path, "ga36", args=args, env_extra=env)
    assert 'genesis_plus_gx_ym2612 = "ymfm (ym2612)"' in opt.read_text() and _card1(tmp_path) == one
    opt.write_text(opt.read_text().replace("ymfm", "mine"))
    _frontend(tmp_path, "ga36", args=args, env_extra=env)
    assert "mine" in opt.read_text()


def test_card_2_with_nothing_on_card_1_gets_the_factory_files(tmp_path):
    env = _env2(tmp_path, {})
    _, conf, args = _card2(tmp_path, PRBOOM_LUME)
    _frontend(tmp_path, "ga36", "", args=args, env_extra=env)
    assert (conf / "PrBoom/PrBoom.opt").read_text() == (FACTORY_OPT_DIR / "PrBoom/PrBoom.opt").read_text()
    assert (conf / "remaps/PrBoom/PrBoom.rmp").read_text() == FACTORY_REMAP
    assert not (cfg_dir(tmp_path) / "config").exists()
    assert not [line for line in _ledger(tmp_path) if line.startswith("opt:")]
    # a core with no factory options and none on card 1 is marked as started too
    _, conf, args = _card2(tmp_path, SNES)
    env = {**env, **_opt_env(tmp_path, {}, {"snes": "Some Core"})}
    _frontend(tmp_path, "ga36", args=args, env_extra=env)
    assert (conf / "Some Core").is_dir()


def test_a_lume_card_in_slot_2_keeps_its_files(tmp_path):
    env = _env2(tmp_path)
    card, conf, args = _card2(tmp_path)
    own = {"system/lume/factory-applied": "opt:X y=1\n", "system/lume/settings.toml": "advanced_mode = true\n",
           "system/lume/power.conf": "overclock on\n", "system/lume/runners.d/x.toml": "x\n",
           "system/retroarch/retroarch.cfg": 'aspect_ratio_index = "7"\n',
           f"system/retroarch/config/{MD}/{MD}.opt": GPGX_OPT.replace("nuked", "of the card"),
           f"system/retroarch/config/{MD}/{MD}.cfg": 'aspect_ratio_index = "7"\n',
           f"system/retroarch/config/remaps/{MD}/{MD}.rmp": 'input_player1_btn_a = "2"\n'}
    for rel, text in own.items():
        _write(card / rel, text)
    _write(cfg_dir(tmp_path) / f"config/remaps/{MD}/{MD}.rmp", 'input_player1_btn_a = "1"\n')
    _frontend(tmp_path, "ga36", "", args=args, env_extra=env)
    for rel, text in own.items():
        assert (card / rel).read_text() == text, rel
    new = {str(p.relative_to(card)) for p in card.rglob("*") if p.is_file()} - set(own)
    assert new == {"system/retroarch/config/.lume-applied"}


BLUEMSX = ("-L", "/usr/lib/libretro/bluemsx_lto_lume_libretro.so", "/storage/roms/msx/x.rom")
MACHINES = ("Machines/MSX2+/config.ini", "Machines/MSX2+ - C-BIOS/cbios_sub.rom")


def _bios2(tmp_path, args):
    """The arguments of a game of card 1 whose BIOS is on card 2 (D17), and that folder."""
    bios = tmp_path / "storage2/bios"
    _write(bios / "MSX2P.rom", "of the user")
    return bios, ("--lume-set", f"system_directory={bios}", *args)


def _seed(tmp_path):
    for rel in (*MACHINES, "prboom.wad", "PPSSPP/font"):
        _write(tmp_path / "share/bios-seed" / rel, rel)


def test_the_bios_folder_of_card_2_is_of_the_run_and_gets_the_machines_of_bluemsx(tmp_path):
    env = _env2(tmp_path, {})
    _seed(tmp_path)
    bios, args = _bios2(tmp_path, BLUEMSX)
    out, cfg, _ = _frontend(tmp_path, "ga36", "", args=args, env_extra=env)
    assert f'during: system_directory = "{bios}"' in out
    assert 'system_directory = "/storage/bios"' in cfg.splitlines() and str(bios) not in cfg
    assert {str(p.relative_to(bios)) for p in bios.rglob("*") if p.is_file()} == {*MACHINES, "MSX2P.rom"}
    # nothing that is there is written over
    (bios / MACHINES[0]).write_text("of the user")
    two = _tree(bios)
    _frontend(tmp_path, "ga36", args=args, env_extra=env)
    assert _tree(bios) == two
    # another core takes the folder as it is
    shutil.rmtree(bios)
    bios, args = _bios2(tmp_path, GPGX)
    out, _, _ = _frontend(tmp_path, "ga36", args=args, env_extra=env)
    assert f'during: system_directory = "{bios}"' in out
    assert [p.name for p in bios.iterdir()] == ["MSX2P.rom"]


def test_with_no_room_for_the_machines_the_run_has_the_bios_folder_of_card_1(tmp_path):
    env = _env2(tmp_path, {})
    _seed(tmp_path)
    bios, args = _bios2(tmp_path, BLUEMSX)
    (bios / "Machines").write_text("")      # no folder can be made
    out, cfg, _ = _frontend(tmp_path, "ga36", "", args=args, env_extra=env)
    assert 'during: system_directory = "/storage/bios"' in out and str(bios) not in out + cfg
    assert (bios / "MSX2P.rom").read_text() == "of the user"


def test_the_config_of_card_1_never_keeps_a_path_of_card_2(tmp_path):
    env = _env2(tmp_path)
    user = 'menu_driver = "ozone"\nrgui_config_directory = "~/mine"\n'
    for d in ("clean", "kill", "lost"):
        (tmp_path / d).mkdir()
    _, clean, _ = _frontend(tmp_path / "clean", "ga36", user, args=GPGX, env_extra=env)
    for d in ("kill", "lost"):
        t = tmp_path / d
        card, _, args = _card2(tmp_path)
        _frontend(t, "ga36", user, args=args, env_extra={**env, "FAKE_DIE": "1"}, check=False)
        assert str(card) in (cfg_dir(t) / "retroarch.cfg").read_text(), "the run was cut"
        if d == "lost":
            (t / "card/restore.cfg").unlink()
        _, cfg, _ = _frontend(t, "ga36", args=GPGX, env_extra=env)
        assert str(card) not in cfg
        assert 'savefile_directory = "/storage/saves"' in cfg.splitlines()
        if d == "kill":
            assert 'rgui_config_directory = "~/mine"' in cfg.splitlines()
            assert sorted(cfg.splitlines()) == sorted(clean.splitlines())
    # RetroArch saves its whole config on the way out, with a path the script did not give
    card, _, args = _card2(tmp_path)
    fake_line = f'video_filter_dir = "{card}/x"\n'
    t = tmp_path / "clean"
    with (cfg_dir(t) / "retroarch.cfg").open("a") as f:
        f.write(fake_line)
    _, cfg, _ = _frontend(t, "ga36", args=args, env_extra=env)
    assert str(card) not in cfg


@pytest.mark.parametrize("state", ["read-only", "no room", "gone"])
def test_a_card_2_that_takes_no_files_opens_the_game_and_writes_nowhere_else(tmp_path, state):
    env = _env2(tmp_path)
    card, conf, args = _card2(tmp_path)
    _frontend(tmp_path, "ga36", "", args=GPGX, env_extra=env)
    one = _card1(tmp_path)
    if state == "read-only":
        card.mkdir()
        card.chmod(0o555)
    elif state == "gone":
        card.write_text("")     # no folder can be made under it
    else:
        card.mkdir()
        fake = tmp_path / "bin/cp"
        fake.write_text('#!/bin/sh\nfor a; do :; done\ncase $a in *storage2*) echo part > "$a"; exit 1 ;; esac\n'
                        'exec /bin/cp "$@"\n')
        fake.chmod(0o755)
    out, _, _ = _frontend(tmp_path, "ga36", args=args, env_extra=env)
    assert args[-1] in out, "the game opened"
    assert _card1(tmp_path) == one
    if card.is_dir():
        card.chmod(0o755)
        assert _tree(card) == {}
        (tmp_path / "bin/cp").unlink(missing_ok=True)
        # with room again it starts as if it was the first time
        _frontend(tmp_path, "ga36", args=args, env_extra=env)
        assert (conf / MD / f"{MD}.opt").read_text() == GPGX_OPT


# --- ParaLLEl N64 (psp-n64-portmaster 2.3) ---

PARALLEL_N64 = ("-L", "/usr/lib/libretro/parallel_n64_libretro.so", "/storage/roms/n64/x.z64")
PARALLEL_N64_OPT = FACTORY_OPT_DIR / "ParaLLEl N64/ParaLLEl N64.opt"


def test_core_option_keys_with_dashes_are_seeded_and_recorded(tmp_path):
    # parallel-n64 keys have "-": a card that already has the .opt (RetroArch wrote every
    # option) keeps the user's values, gets the missing ones and records all of them
    env = _opt_env(tmp_path, {})
    opt = _user_opt(tmp_path, "ParaLLEl N64")
    opt.parent.mkdir(parents=True)
    opt.write_text('parallel-n64-screensize = "640x480"\nparallel-n64-gfxplugin-accuracy = "low"\n')
    _frontend(tmp_path, "ga36", "", args=PARALLEL_N64, env_extra=env)
    lines = opt.read_text().splitlines()
    assert lines[:2] == ['parallel-n64-screensize = "640x480"',
                         'parallel-n64-gfxplugin-accuracy = "low"']
    assert sorted(lines[2:]) == sorted(
        line for line in PARALLEL_N64_OPT.read_text().splitlines()
        if "screensize" not in line and "gfxplugin-accuracy" not in line)
    assert sorted(line for line in _ledger(tmp_path) if line.startswith("opt:")) == sorted(
        _applied_lines("opt:ParaLLEl N64", PARALLEL_N64_OPT.read_text(), keep=()))
