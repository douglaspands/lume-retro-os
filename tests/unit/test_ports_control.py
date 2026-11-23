"""Ports (game-experience-tuning D18, task 18.3a): the Lume control folder of the PortMaster
scripts, the SDL line of each console's virtual gamepad (from the lume-input profiles), the
port runner and the PortMaster app launcher. The shell behaviour is in tests/ports/test_ports.sh."""

import re

from lume_tool.paths import REPO_ROOT

GAMES = REPO_ROOT / "aports/lume-games/files"
CONTROL = GAMES / "usr/share/lume/ports/control"
INPUT = REPO_ROOT / "aports/lume-input"

# linux/input-event-codes.h
CODES = {"BTN_A": 0x130, "BTN_B": 0x131, "BTN_X": 0x133, "BTN_Y": 0x134, "BTN_TL": 0x136,
         "BTN_TR": 0x137, "BTN_TL2": 0x138, "BTN_TR2": 0x139, "BTN_SELECT": 0x13A,
         "BTN_START": 0x13B, "BTN_MODE": 0x13C, "BTN_THUMBL": 0x13D, "BTN_THUMBR": 0x13E,
         "BTN_DPAD_UP": 0x220, "BTN_DPAD_DOWN": 0x221, "BTN_DPAD_LEFT": 0x222,
         "BTN_DPAD_RIGHT": 0x223}
AXES = {"ABS_X": 0, "ABS_Y": 1, "ABS_RX": 3, "ABS_RY": 4}
SDL_BUTTON = {"BTN_A": "a", "BTN_B": "b", "BTN_X": "x", "BTN_Y": "y", "BTN_TL": "leftshoulder",
              "BTN_TR": "rightshoulder", "BTN_TL2": "lefttrigger", "BTN_TR2": "righttrigger",
              "BTN_SELECT": "back", "BTN_START": "start", "BTN_MODE": "guide",
              "BTN_THUMBL": "leftstick", "BTN_THUMBR": "rightstick", "BTN_DPAD_UP": "dpup",
              "BTN_DPAD_DOWN": "dpdown", "BTN_DPAD_LEFT": "dpleft", "BTN_DPAD_RIGHT": "dpright"}
SDL_AXIS = {"ABS_X": "leftx", "ABS_Y": "lefty", "ABS_RX": "rightx", "ABS_RY": "righty"}


def _sdl_line(board: str) -> str:
    """The SDL2 mapping of a profile's virtual gamepad, as SDL's Linux driver numbers it: the
    GUID of a uinput device (bus, vendor, product, version, little-endian, CRC 0), the buttons
    in code order from BTN_JOYSTICK (the keyboard keys the device also declares are below it
    and come after), the axes in code order."""
    text = (INPUT / f"{board}.conf").read_text()
    name = re.search(r"^name (.+)$", text, re.M).group(1)
    vendor, product = (int(v, 0) for v in re.search(r"^id (\S+) (\S+)$", text, re.M).groups())
    keys = sorted({CODES[k] for k in re.findall(r"^key \w+ (\w+)$", text, re.M)})
    axes = sorted(AXES[a] for a in re.findall(r"^axis (\w+)$", text, re.M))
    le = lambda v: f"{v & 0xff:02x}{v >> 8:02x}"  # noqa: E731
    guid = f"{le(6)}0000{le(vendor)}0000{le(product)}0000{le(1)}0000"
    by_code = {v: k for k, v in CODES.items()}
    by_axis = {v: k for k, v in AXES.items()}
    fields = {SDL_BUTTON[by_code[c]]: f"b{i}" for i, c in enumerate(keys)}
    fields |= {SDL_AXIS[by_axis[a]]: f"a{i}" for i, a in enumerate(axes)}
    return ",".join([guid, name, *(f"{k}:{fields[k]}" for k in sorted(fields)), "platform:Linux", ""])


def test_gamecontrollerdb_has_the_line_of_each_console_from_its_profile():
    lines = [line for line in (CONTROL / "gamecontrollerdb.txt").read_text().splitlines()
             if line and not line.startswith("#")]
    assert lines == [_sdl_line("r36s"), _sdl_line("ga36")]
    # the GUID device_info.txt hands to get_controls is the line's
    info = (CONTROL / "device_info.txt").read_text()
    for line in lines:
        assert f'LUME_PAD_GUID="{line.split(",")[0]}"' in info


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
    control = (CONTROL / "control.txt").read_text()
    assert 'export directory="storage/roms"' in control and 'export ESUDO=""' in control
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


def test_port_runner_and_its_script():
    runner = (GAMES / "usr/share/lume/runners.d/port.toml").read_text()
    assert 'exec = ["/usr/libexec/lume/port-run", "{rom}"]' in runner
    port_run = (GAMES / "usr/libexec/lume/port-run").read_text()
    assert port_run.startswith("#!/bin/sh\n")
    assert 'exec "${LUME_BASH:-/bin/bash}" "$rom"' in port_run
    assert all(ord(c) < 128 for c in port_run)
    # the notice speaks the system's languages
    notice = (GAMES / "usr/share/lume/ports/notice/main.lua").read_text()
    for lang in ("en", "pt", "es"):
        assert re.search(rf"^\t{lang} = {{", notice, re.M), lang


def test_portmaster_app_runs_with_the_system_python_and_sdl():
    text = (CONTROL / "utils/pm_launch.txt").read_text()
    for part in ('export PYSDL2_DLL_PATH="/usr/lib"', 'export HM_TOOLS_DIR="${PM_DIR%/*}"',
                 'export HM_PORTS_DIR="/$directory/ports"', 'export HM_SCRIPTS_DIR="/$directory/ports"',
                 "python3 ./pugwash", ".pugwash-reboot", 'PM_DIR="${PM_DIR:-/storage/roms/ports/PortMaster}"'):
        assert part in text, part
    # no sudo, no systemctl, no tty of other systems
    assert "systemctl" not in text and "ESUDO" not in text and "/dev/tty" not in text
