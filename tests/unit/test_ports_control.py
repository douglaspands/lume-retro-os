"""Ports (game-experience-tuning D18, task 18.3a; D19, task 18.7b): the Lume control folder of the
PortMaster scripts, the SDL line of the ArkOS persona pad (from the persona codes of lume-input),
the port runner and the PortMaster app launcher. The shell behaviour is in tests/ports/test_ports.sh."""

import re

from lume_tool.paths import REPO_ROOT

GAMES = REPO_ROOT / "aports/lume-games/files"
CONTROL = GAMES / "usr/share/lume/ports/control"
INPUT = REPO_ROOT / "aports/lume-input"

# linux/input-event-codes.h
CODES = {"BTN_A": 0x130, "BTN_B": 0x131, "BTN_X": 0x133, "BTN_Y": 0x134, "BTN_TL": 0x136,
         "BTN_TR": 0x137, "BTN_TL2": 0x138, "BTN_TR2": 0x139, "BTN_SELECT": 0x13A,
         "BTN_START": 0x13B, "BTN_MODE": 0x13C, "BTN_THUMBL": 0x13D, "BTN_THUMBR": 0x13E,
         "BTN_SOUTH": 0x130, "BTN_EAST": 0x131, "BTN_NORTH": 0x133, "BTN_WEST": 0x134,
         "BTN_DPAD_UP": 0x220, "BTN_DPAD_DOWN": 0x221, "BTN_DPAD_LEFT": 0x222,
         "BTN_DPAD_RIGHT": 0x223, "BTN_TRIGGER_HAPPY1": 0x2C0, "BTN_TRIGGER_HAPPY2": 0x2C1,
         "BTN_TRIGGER_HAPPY3": 0x2C2, "BTN_TRIGGER_HAPPY4": 0x2C3, "BTN_TRIGGER_HAPPY5": 0x2C4}
SDL_BUTTON = {"BTN_A": "a", "BTN_B": "b", "BTN_X": "x", "BTN_Y": "y", "BTN_TL": "leftshoulder",
              "BTN_TR": "rightshoulder", "BTN_TL2": "lefttrigger", "BTN_TR2": "righttrigger",
              "BTN_SELECT": "back", "BTN_START": "start", "BTN_MODE": "guide",
              "BTN_THUMBL": "leftstick", "BTN_THUMBR": "rightstick", "BTN_DPAD_UP": "dpup",
              "BTN_DPAD_DOWN": "dpdown", "BTN_DPAD_LEFT": "dpleft", "BTN_DPAD_RIGHT": "dpright"}
# the persona's sticks: ABS_X, ABS_Y, ABS_RX, ABS_RY, in code order
SDL_AXES = ["leftx", "lefty", "rightx", "righty"]


def _define(source: str, name: str) -> int:
    return int(re.search(rf"^#define {name} (\S+)$", source, re.M).group(1), 0)


def _persona_line() -> str:
    """The SDL2 mapping of the persona pad as SDL's Linux driver numbers it, built from what
    input.c declares: the GUID of the device (bus BUS_HOST 0x19, vendor, product, version,
    little-endian, CRC 0 since the name is left out), the buttons in code order from
    BTN_JOYSTICK (the persona has no keyboard keys), the axes in code order."""
    src = (INPUT / "input.c").read_text()
    name = re.search(r'^#define PERSONA_NAME "(.+)"$', src, re.M).group(1)
    block = re.search(r"PERSONA_KEYS\[\] = \{(.*?)\n\};", src, re.S).group(1)
    pairs = re.findall(r"\{ (BTN_\w+), (BTN_\w+) \}", block)
    le = lambda v: f"{v & 0xff:02x}{v >> 8:02x}"  # noqa: E731
    guid = (f"{le(0x19)}0000{le(_define(src, 'PERSONA_VENDOR'))}0000"
            f"{le(_define(src, 'PERSONA_PRODUCT'))}0000{le(_define(src, 'PERSONA_VERSION'))}0000")
    keys = sorted(CODES[to] for _, to in pairs)
    assert all(k >= 0x120 for k in keys)  # all after BTN_JOYSTICK: SDL numbers them from 0
    index = {code: i for i, code in enumerate(keys)}
    fields = {SDL_BUTTON[frm]: f"b{index[CODES[to]]}" for frm, to in pairs}
    fields |= {axis: f"a{i}" for i, axis in enumerate(SDL_AXES)}
    return ",".join([guid, name, *(f"{k}:{fields[k]}" for k in sorted(fields)), "platform:Linux", ""])


PORTMASTER_LINE = ("190000004b4800000011000000010000,GO-Super Gamepad,a:b1,b:b0,back:b12,dpdown:b9,"
                   "dpleft:b10,dpright:b11,dpup:b8,guide:b16,leftshoulder:b4,leftstick:b14,"
                   "lefttrigger:b6,leftx:a0,lefty:a1,rightshoulder:b5,rightstick:b15,righttrigger:b7,"
                   "rightx:a2,righty:a3,start:b13,x:b2,y:b3,platform:Linux,")


def test_gamecontrollerdb_is_portmasters_line_of_the_persona_and_matches_input_c():
    lines = [line for line in (CONTROL / "gamecontrollerdb.txt").read_text().splitlines()
             if line and not line.startswith("#")]
    assert lines == [PORTMASTER_LINE]
    # the persona codes in input.c give the same line (GUID without name CRC, SDL indices)
    assert _persona_line() == PORTMASTER_LINE


def test_get_controls_is_keyed_on_the_by_path_link_like_portmasters():
    control = (CONTROL / "control.txt").read_text()
    assert "platform-odroidgo3-joypad-event-joystick" in control
    assert 'DEVICE="190000004b4800000011000000010000"' in control
    assert 'param_device="ogs"' in control
    # the user's own controller database, as upstream looks for it
    # (the home of the console, also for a port of card 2, which has another one)
    assert '${LUME_GAME_HOME:-${HOME:-/home/game}}/.config/SDL-GameControllerDB/gamecontrollerdb.txt' in control
    # RetroArch of Lume (C4)
    assert 'raloc="/usr/bin"' in control
    assert "--config ${LUME_GAME_HOME:-${HOME:-/home/game}}/.config/retroarch/retroarch.cfg" in control
    assert "LUME_PAD_GUID" not in (CONTROL / "device_info.txt").read_text()


def test_control_folder_files_credit_portmaster_and_stay_honest():
    names = {"control.txt", "device_info.txt", "funcs.txt", "mod_Lume.txt", "libgl_Lume.txt",
             "gamecontrollerdb.txt", "runtimes/love_11.5/love.txt", "utils/pm_launch.txt"}
    for n in names:
        assert (CONTROL / n).is_file(), n
    for n in names - {"gamecontrollerdb.txt"}:
        text = (CONTROL / n).read_text()
        assert "SPDX-License-Identifier: MIT" in text and "PortMaster" in text, n
        assert all(ord(c) < 128 for c in text), n
        # nothing pretends to be another system
        assert not re.search(r"CFW_NAME=\"?(ArkOS|ROCKNIX|muOS|JELOS|knulli)", text), n
    info = (CONTROL / "device_info.txt").read_text()
    assert 'export CFW_NAME="Lume"' in info and 'CFW_GLIBC="0.0.0"' in info
    # the base's version inside the namespace of a glibc port (D7), 0.0.0 elsewhere
    assert '"${LUME_GLIBC_BASE:-/opt/lume-glibc}/VERSION"' in info
    control = (CONTROL / "control.txt").read_text()
    assert 'export directory="${LUME_PORT_ROMS:-storage/roms}"' in control and 'export ESUDO=""' in control
    # no chmod of /dev/tty* or /dev/uinput as PortMaster's does with sudo
    code = [line for line in control.splitlines() if not line.lstrip().startswith("#")]
    assert not any("chmod" in line or "uinput" in line for line in code)
    # gptokeyb is the lume-input client; no binary of PortMaster in the image
    for link in ("gptokeyb", "gptokeyb2"):
        assert (CONTROL / link).is_symlink()
        assert str((CONTROL / link).readlink()) == "/usr/libexec/lume/gptokeyb"
    assert not any(p.suffix in (".so", ".aarch64", ".armhf") for p in CONTROL.rglob("*"))


def test_the_image_links_the_control_folder_for_the_game_user():
    text = (REPO_ROOT / "rootfs/configure.sh").read_text()
    assert "ln -sfn /usr/share/lume/ports/control /home/game/.local/share/PortMaster" in text
    assert text.index("adduser -D -u 1000") < text.index("/home/game/.local/share/PortMaster")
    assert "chown game:game /home/game/.local /home/game/.local/share" in text


def test_the_image_links_roms_to_the_card_for_the_ports_of_arkos():
    # D19 (18.7b): ArkOS's ports write /roms/ports/...; the card's ROMS folder is /storage/roms
    text = (REPO_ROOT / "rootfs/configure.sh").read_text()
    assert "ln -sfn /storage/roms /roms" in text


def test_retroarch_has_an_autoconfig_for_the_persona_pad():
    auto = (REPO_ROOT / "aports/lume-retroarch-cfg/files/usr/share/libretro/autoconfig/udev"
            / "GO-Super Gamepad.cfg").read_text()
    cfg = dict(re.findall(r'^(\w+) = "(.*)"$', auto, re.M))
    assert cfg["input_device"] == "GO-Super Gamepad" and cfg["input_driver"] == "udev"
    # the buttons are the SDL indices of the persona line
    sdl = dict(f.split(":") for f in PORTMASTER_LINE.split(",")[2:-2])
    for btn, field in (("a", "a"), ("b", "b"), ("x", "x"), ("y", "y"), ("l", "leftshoulder"),
                       ("r", "rightshoulder"), ("l2", "lefttrigger"), ("r2", "righttrigger"),
                       ("select", "back"), ("start", "start"), ("l3", "leftstick"),
                       ("r3", "rightstick"), ("up", "dpup"), ("down", "dpdown"),
                       ("left", "dpleft"), ("right", "dpright")):
        assert cfg[f"input_{btn}_btn"] == sdl[field][1:], btn
    # the Fn (the guide) never reaches a game: no menu button
    assert "input_menu_toggle_btn" not in auto
    for axis, field in (("l_x", "leftx"), ("l_y", "lefty"), ("r_x", "rightx"), ("r_y", "righty")):
        n = sdl[field][1:]
        assert cfg[f"input_{axis}_plus_axis"] == f"+{n}" and cfg[f"input_{axis}_minus_axis"] == f"-{n}"


def test_port_runner_and_its_script():
    runner = (GAMES / "usr/share/lume/runners.d/port.toml").read_text()
    assert 'exec = ["/usr/libexec/lume/port-run", "{rom}"]' in runner
    port_run = (GAMES / "usr/libexec/lume/port-run").read_text()
    assert port_run.startswith("#!/bin/sh\n")
    assert 'set -- "${LUME_BASH:-/bin/bash}" "$rom"' in port_run
    assert all(ord(c) < 128 for c in port_run)
    # a port with a musl and a glibc binary of this arch runs straight: its script picks by libc
    assert "musl_elf" in port_run and "*musl*) [ -n \"$need\" ] || return 0 ;;" in port_run
    # the notice speaks the system's languages, with a text for each reason port-run gives
    notice = (GAMES / "usr/share/lume/ports/notice/main.lua").read_text()
    reasons = set(re.findall(r'echo "refuse (\w+)"', port_run))
    assert reasons == {"arch", "base", "runtime", "card"}
    for lang in ("en", "pt", "es"):
        block = re.search(rf"^\t{lang} = {{\n(.*?)^\t}},", notice, re.M | re.S)
        assert block, lang
        for key in reasons | {"title", "hint"}:
            assert re.search(rf"^\t\t{key} = \"[^\"]+\",$", block.group(1), re.M), (lang, key)


def test_port_run_knows_the_runtimes_lume_glibc_mounts():
    # psp-n64-portmaster D6/D7: port-run refuses a runtime the helper would refuse (exit 75)
    port_run = (GAMES / "usr/libexec/lume/port-run").read_text()
    listed = re.search(r'^GLIBC_RUNTIMES="([^"]*)"$', port_run, re.M).group(1).split()
    helper = (REPO_ROOT / "aports/lume-glibc/lume-glibc.c").read_text()
    block = re.search(r"RUNTIMES\[\] = \{(.*?)\n\};", helper, re.S).group(1)
    assert sorted(listed) == sorted(re.findall(r'\{ "([^"]+)", "[^"]+" \}', block))
    # the helper's path and the base's glvnd folder (the base keeps Mesa's vendor file there)
    assert 'GLIBC="${LUME_GLIBC:-/usr/libexec/lume/lume-glibc}"' in port_run
    assert "GLIBC_EGL_VENDORS=/opt/lume-glibc/usr/share/glvnd/egl_vendor.d" in port_run
    assert 'export __EGL_VENDOR_LIBRARY_DIRS="$GLIBC_EGL_VENDORS"' in port_run
    # lume-glibc keeps that variable: it only drops LD_* and glibc's unsecure list
    assert "__EGL" not in helper and '"LD_", 3' in helper
    # the control folder's libs is the card's, where the PortMaster scripts look for runtimes
    assert str((CONTROL / "libs").readlink()) == "/storage/roms/ports/PortMaster/libs"
    funcs = (CONTROL / "funcs.txt").read_text()
    assert '"${LUME_GLIBC:-/usr/libexec/lume/lume-glibc}" runtime' in funcs


def test_portmaster_app_runs_with_the_system_python_and_sdl():
    text = (CONTROL / "utils/pm_launch.txt").read_text()
    for part in ('export PYSDL2_DLL_PATH="/usr/lib"', 'export HM_TOOLS_DIR="${PM_DIR%/*}"',
                 'export HM_PORTS_DIR="/$directory/ports"', 'export HM_SCRIPTS_DIR="/$directory/ports"',
                 "python3 ./pugwash", ".pugwash-reboot", 'PM_DIR="${PM_DIR:-/${LUME_PORT_ROMS:-storage/roms}/ports/PortMaster}"'):
        assert part in text, part
    # no sudo, no systemctl, no tty of other systems
    assert "systemctl" not in text and "ESUDO" not in text and "/dev/tty" not in text


# sdl3-runtime D5 (task 2.3): every SDL variable the Lume sets, checked in the sources of
# sdl2-compat 2.32.68 and SDL3 3.4.10, again on 2.32.74 and 3.4.20. SDL_VIDEODRIVER is renamed to SDL_VIDEO_DRIVER by the
# compat at startup and SDL3 still falls back to the old name; the others keep their name in
# SDL3 (SDL_RENDER_SCALE_QUALITY is read by the compat itself when it creates a texture). None
# needs a second, SDL3-only name. A new variable must be checked the same way and added to D5.
SDL_VARS_CHECKED_FOR_SDL3 = {
    "SDL_VIDEODRIVER", "SDL_RENDER_DRIVER", "SDL_RENDER_SCALE_QUALITY", "SDL_NO_SIGNAL_HANDLERS",
    "SDL_GAMECONTROLLERCONFIG", "SDL_GAMECONTROLLERCONFIG_FILE",
    "SDL_JOYSTICK_ALLOW_BACKGROUND_EVENTS",
}


def test_port_run_hides_the_cursor_of_an_idle_mouse():
    """psp-n64-portmaster 3.6 (user, 2026-12-18): port-run asks the patched SDL3 of the glibc
    base to hide the cursor until a mouse moves and again after 3 s, keeping a value set by
    the caller; the name is the one the patch reads."""
    text = (GAMES / "usr/libexec/lume/port-run").read_text()
    assert 'export LUME_CURSOR_IDLE_MS="${LUME_CURSOR_IDLE_MS:-3000}"' in text
    patch = (REPO_ROOT / "rootfs/glibc/patches/sdl3/0001-hide-the-cursor-of-an-idle-mouse.patch").read_text()
    assert 'SDL_getenv("LUME_CURSOR_IDLE_MS")' in patch


def test_every_sdl_variable_the_lume_sets_was_checked_against_sdl3():
    shell = [GAMES / "usr/libexec/lume/port-run", GAMES / "usr/libexec/lume/ppsspp-run",
             *sorted(p for p in CONTROL.rglob("*.txt") if p.is_file() and not p.is_symlink())]
    found = {}
    for path in shell:
        for name in re.findall(r"\b(SDL_[A-Z0-9_]+)=", path.read_text(errors="replace")):
            found.setdefault(name, path.name)
    ui = (REPO_ROOT / "lume/lume-ui/src/main.rs").read_text()
    for name in re.findall(r'hint::set\("(SDL_[A-Z0-9_]+)"', ui):
        found.setdefault(name, "lume-ui main.rs")
    assert found, "no SDL variable found: the scan paths are stale"
    unchecked = {n: where for n, where in found.items() if n not in SDL_VARS_CHECKED_FOR_SDL3}
    assert not unchecked, f"SDL variables not checked against SDL3 (design D5): {unchecked}"
