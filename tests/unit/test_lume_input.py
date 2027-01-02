"""lume-input (lume-launcher tasks 3.1 to 3.3; it grew out of lume-padmerge, task 6.2 of
r36s-single-card): the aport, the profiles against the board DTS and the RetroArch
autoconfig, and the daemon itself run in --test mode, with FIFOs as the source devices and a
file as the virtual gamepad, for the three profiles."""

import errno
import hashlib
import os
import re
import shutil
import socket
import struct
import subprocess
import time
from pathlib import Path

import pytest

from lume_tool.paths import REPO_ROOT

APORT = REPO_ROOT / "aports/lume-input"
SOURCE = (APORT / "input.c").read_text()
DTS = (REPO_ROOT / "board/r36s/dts/rk3326-r36s-v5.dts").read_text()
AUTOCONFIG = REPO_ROOT / "aports/lume-retroarch-cfg/files/usr/share/libretro/autoconfig/udev/R36S Gamepad.cfg"
GA36_AUTOCONFIG = AUTOCONFIG.with_name("GA36-MB Gamepad.cfg")
CC = shutil.which("cc") or shutil.which("gcc")

# linux/input-event-codes.h
CODES = {"BTN_A": 0x130, "BTN_SOUTH": 0x130, "BTN_B": 0x131, "BTN_EAST": 0x131,
         "BTN_X": 0x133, "BTN_NORTH": 0x133, "BTN_Y": 0x134, "BTN_WEST": 0x134,
         "BTN_TL": 0x136, "BTN_TR": 0x137, "BTN_TL2": 0x138, "BTN_TR2": 0x139,
         "BTN_SELECT": 0x13A, "BTN_START": 0x13B, "BTN_MODE": 0x13C, "BTN_THUMBL": 0x13D,
         "BTN_THUMBR": 0x13E, "BTN_DPAD_UP": 0x220, "BTN_DPAD_DOWN": 0x221,
         "BTN_DPAD_LEFT": 0x222, "BTN_DPAD_RIGHT": 0x223, "BTN_TRIGGER_HAPPY1": 0x2C0,
         "BTN_TRIGGER_HAPPY2": 0x2C1, "BTN_TRIGGER_HAPPY3": 0x2C2,
         "BTN_TRIGGER_HAPPY4": 0x2C3, "BTN_TRIGGER_HAPPY5": 0x2C4,
         "KEY_F1": 59, "KEY_F2": 60, "KEY_F4": 62, "KEY_ENTER": 28, "KEY_A": 30, "KEY_VOLUMEUP": 115, "KEY_VOLUMEDOWN": 114}
GAMEPAD_KEYS = {"BTN_A", "BTN_B", "BTN_X", "BTN_Y", "BTN_TL", "BTN_TR", "BTN_TL2", "BTN_TR2",
                "BTN_SELECT", "BTN_START", "BTN_MODE", "BTN_THUMBL", "BTN_THUMBR",
                "BTN_DPAD_UP", "BTN_DPAD_DOWN", "BTN_DPAD_LEFT", "BTN_DPAD_RIGHT"}


def _profile(board: str) -> str:
    return (APORT / f"{board}.conf").read_text()


def _keymap(board: str) -> dict[str, str]:
    return dict(re.findall(r"^key (\w+) (\w+)$", _profile(board), re.M))


def test_aport_for_every_target_in_the_common_list_and_checksummed():
    apkbuild = (APORT / "APKBUILD").read_text()
    assert re.search(r'^arch="x86_64 armv7 aarch64"$', apkbuild, re.M)
    # zlib-dev: the PNG of lume-shot, built by the same aport (lume-launcher D12)
    assert re.search(r'^makedepends="linux-headers zlib-dev"', apkbuild, re.M)
    for name in ("input.c", "gptk.c", "persona.c", "volume.h", "lume-input.initd", "61-lume-input.rules",
                 "ga36.conf", "r36s.conf", "vm.conf"):
        digest = hashlib.sha512((APORT / name).read_bytes()).hexdigest()
        assert f"{digest}  {name}" in apkbuild, name
    assert "lume-input" in (REPO_ROOT / "rootfs/packages.txt").read_text().split()
    assert not (REPO_ROOT / "aports/lume-padmerge").exists()
    assert "lume-padmerge" not in (REPO_ROOT / "board/r36s/hw-packages.txt").read_text()
    line = re.search(r"^for s in seatd .*?; do", (REPO_ROOT / "rootfs/configure.sh").read_text(),
                     re.S | re.M).group(0)
    assert line.index("lume-input") < line.index("frontend")


def test_init_runs_above_the_game_priority():
    # game-governor D13: the game gets nice -5, the input daemon nice -10 (Fn+Start on a hang)
    text = (APORT / "lume-input.initd").read_text()
    assert re.search(r"^nice=-10$", text, re.M)
    assert not re.search(r"^(nice|ionice|ionice_class)=.*(rt|realtime|-20)", text, re.M)


def test_every_r36s_dts_button_is_mapped():
    keys = DTS.split("\tgpio-keys {", 1)[1].split("\n\t};", 1)[0]
    dts_codes = set(re.findall(r"linux,code = <(BTN_\w+)>", keys))
    assert len(dts_codes) == 17
    assert dts_codes == set(_keymap("r36s"))
    # printed labels: A is the right button (BTN_EAST in the DTS), B the bottom one; F5 is Fn
    assert _keymap("r36s")["BTN_EAST"] == "BTN_A" and _keymap("r36s")["BTN_SOUTH"] == "BTN_B"
    assert _keymap("r36s")["BTN_TRIGGER_HAPPY5"] == "BTN_MODE"


CHORDS = {"BTN_B": "app_menu", "BTN_TR": "save_state", "BTN_TL": "load_state",
          "BTN_DPAD_LEFT": "slot_prev", "BTN_DPAD_RIGHT": "slot_next",
          "BTN_Y": "screenshot", "BTN_X": "hud", "BTN_START": "quit"}


def _chords(board: str) -> dict[str, str]:
    return dict(re.findall(r"^chord (\w+) (\w+)$", _profile(board), re.M))


def test_both_consoles_publish_the_same_buttons_under_the_old_names():
    for board in ("r36s", "ga36"):
        assert set(_keymap(board).values()) == GAMEPAD_KEYS, board
        assert re.search(r"^fn BTN_MODE$", _profile(board), re.M)
        # lume-hud-actions D1: the chord table of the proposal, and no older "quit" line
        assert _chords(board) == CHORDS, board
        # launcher-adjustments 12.1: the hint's order is the table's (Fn+B, Fn+R1, Fn+L1,
        # Fn+◀▶, Fn+Y, Fn+X, Fn+Start); Fn+Up and Fn+Down stay free
        assert list(_chords(board)) == list(CHORDS), board
        assert re.search(r"^fn_hold_ms 500$", _profile(board), re.M)
        assert not re.search(r"^quit ", _profile(board), re.M)
        assert re.findall(r"^axis (\w+)$", _profile(board), re.M) == ["ABS_X", "ABS_Y", "ABS_RX", "ABS_RY"]
    assert re.search(r"^name R36S Gamepad$", _profile("r36s"), re.M)
    assert re.search(r"^name GA36-MB Gamepad$", _profile("ga36"), re.M)
    assert all(a == b for a, b in _keymap("ga36").items())
    # the VM keyboard: F1 is Fn, and the keys that play the gamepad (lume-ui's input.rs)
    vm = _profile("vm")
    assert "passthrough" in vm and re.search(r"^fn KEY_F1$", vm, re.M)
    assert _chords("vm") == {"KEY_Z": "app_menu", "KEY_W": "save_state", "KEY_Q": "load_state",
                             "KEY_LEFT": "slot_prev", "KEY_RIGHT": "slot_next",
                             "KEY_A": "screenshot", "KEY_S": "hud", "KEY_ENTER": "quit"}


def test_autoconfig_matches_the_virtual_gamepad():
    cfg = dict(re.findall(r'^(\w+) = "([^"]*)"$', AUTOCONFIG.read_text(), re.M))
    assert cfg["input_device"] == "R36S Gamepad" and AUTOCONFIG.name == "R36S Gamepad.cfg"
    order = sorted({CODES[c] for c in _keymap("r36s").values()})  # RetroArch: keys in code order
    retropad = {"a": "BTN_A", "b": "BTN_B", "x": "BTN_X", "y": "BTN_Y", "l": "BTN_TL",
                "r": "BTN_TR", "l2": "BTN_TL2", "r2": "BTN_TR2", "select": "BTN_SELECT",
                "start": "BTN_START", "l3": "BTN_THUMBL", "r3": "BTN_THUMBR",
                "up": "BTN_DPAD_UP", "down": "BTN_DPAD_DOWN", "left": "BTN_DPAD_LEFT",
                "right": "BTN_DPAD_RIGHT"}
    for name, code in retropad.items():
        assert cfg[f"input_{name}_btn"] == str(order.index(CODES[code])), name
    # the Fn (BTN_MODE) never reaches RetroArch: no menu button (lume-hud-actions D9)
    assert "input_menu_toggle_btn" not in cfg
    assert cfg["input_l_x_plus_axis"] == "+0" and cfg["input_r_y_minus_axis"] == "-3"
    ga36 = dict(re.findall(r'^(input_\w+_btn) = "([^"]*)"$', GA36_AUTOCONFIG.read_text(), re.M))
    r36s = {k: v for k, v in cfg.items() if re.fullmatch(r"input_\w+_btn", k)}
    assert r36s == ga36


def test_udev_rule_hides_only_the_source_devices():
    rule = (APORT / "61-lume-input.rules").read_text()
    assert 'ATTRS{name}=="gpio-keys|adc-joystick", ENV{ID_INPUT_JOYSTICK}=""' in rule
    # GA36: only the kernel device (BUS_HOST 0x19), not the virtual one with the same name
    assert 'ATTRS{name}=="GA36-MB Gamepad", ATTRS{id/bustype}=="0019", ENV{ID_INPUT_JOYSTICK}=""' in rule
    assert "BUS_VIRTUAL" in SOURCE and "id.bustype != BUS_VIRTUAL" in SOURCE


def _mode_rules() -> list[list[tuple[str, str, str]]]:
    """The rules of 61-lume-input.rules that set MODE, as (key, op, value) lists."""
    out = []
    for line in (APORT / "61-lume-input.rules").read_text().splitlines():
        if line.startswith("#") or "MODE=" not in line:
            continue
        out.append(re.findall(r'([A-Za-z_]+(?:\{[^}]*\})?)\s*(==|!=|=)\s*"([^"]*)"', line))
    return out


def _mode(device: dict[str, str]) -> str:
    """Evaluate the MODE rules for a fake device (name, bus: kernel bustype hex, id_bus,
    kernel); the default is the 0660 of the system."""
    mode = "0660"
    for rule in _mode_rules():
        ok = True
        for key, op, value in rule:
            if key == "MODE":
                continue
            if key == "SUBSYSTEM":
                actual = "input"
            elif key == "KERNEL":
                actual = device["kernel"]
                ok &= re.fullmatch(value.replace("[0-9]*", r"\d+"), actual) is not None
                continue
            elif key == "ATTRS{name}":
                actual = device["name"]
            elif key == "ATTRS{id/bustype}":
                actual = device["bus"]
            elif key == "ENV{ID_BUS}":
                actual = device.get("id_bus", "")
            else:
                raise AssertionError(key)
            hit = actual in value.split("|")
            ok &= hit if op == "==" else not hit
        if ok:
            mode = [v for k, _, v in rule if k == "MODE"][0]
    return mode


def test_udev_rule_makes_builtin_and_virtual_nodes_read_only_for_the_games():
    # device-fixes D16 (P-87): matched by name and bus, never by event number
    def dev(name, bus, id_bus="", kernel="event3"):
        return {"name": name, "bus": bus, "id_bus": id_bus, "kernel": kernel}

    read_only = [
        dev("gpio-keys", "0019"), dev("adc-joystick", "0019"), dev("adc-keys", "0019"),
        dev("rk805 pwrkey", "0019"), dev("axp20x-pek", "0019"), dev("1c22800.lradc", "0019"),
        dev("GA36-MB Gamepad", "0019"),                    # GA36 kernel gamepad (BUS_HOST)
        dev("GA36-MB Gamepad", "0006", kernel="event17"),   # GA36 virtual pad (BUS_VIRTUAL)
        dev("R36S Gamepad", "0006", kernel="event12"),      # R36S virtual pad
        dev("GO-Super Gamepad", "0019", kernel="event13"),  # the ArkOS persona (D19)
    ]
    for d in read_only:
        assert _mode(d) == "0640", d
    # USB pads keep write (rumble, LEDs), even one that reuses a built-in name
    for d in (dev("Xbox 360 Wireless Receiver", "0003", "usb"),
              dev("8BitDo Pro 2", "0003", "usb"),
              dev("GA36-MB Gamepad", "0003", "usb")):
        assert _mode(d) == "0660", d
    # other devices are left alone, and joydev/mouse nodes are not event nodes
    assert _mode(dev("AT Translated Set 2 keyboard", "0011")) == "0660"
    assert _mode(dev("gpio-keys", "0019", kernel="js0")) == "0660"
    # the rule never keys on an event number
    text = (APORT / "61-lume-input.rules").read_text()
    assert not re.search(r'KERNEL=="event\d', text)


def test_source_and_comments_are_in_english():
    text = "".join(p.read_text() for p in APORT.iterdir() if p.is_file())
    assert not any(ord(c) > 127 for c in text)


# ---- the daemon in --test mode ----

# struct input_event on a 64-bit host: struct timeval (2 x long), u16 type, u16 code, s32 value
EVENT = struct.Struct("qqHHi")
EV_SYN, EV_KEY, EV_ABS, SYN = 0, 1, 3, (0, 0, 0)


@pytest.fixture(scope="module")
def daemon_exe(tmp_path_factory):
    if CC is None:
        pytest.skip("no C compiler")
    exe = tmp_path_factory.mktemp("input") / "lume-input"
    r = subprocess.run([CC, "-Wall", "-Wextra", "-Werror", "-o", str(exe), str(APORT / "input.c")],
                       capture_output=True, text=True)
    assert r.returncode == 0, r.stderr
    return exe


class Daemon:
    def __init__(self, exe, tmp, board: str, sources: list[str], profile=None, env_extra=None,
                 extra_args=None):
        self.dir = tmp
        self.out = tmp / "out"
        self.sock = tmp / "input.sock"
        self.amixer_log = tmp / "amixer.log"
        # a fake mixer with a state per control (ctl-<name>.raw, .lim, .sw): "sget" prints it
        # (and fails for a control without a raw file), "sset" stores the numbers and on/off it
        # gets; a percent "sset" is only logged
        self.ctl_dir = tmp / "mixer"
        self.ctl_dir.mkdir()
        amixer = tmp / "amixer"
        amixer.write_text(
            "#!/bin/sh\n"
            f'echo "$*" >> "{self.amixer_log}"\n'
            'case "$3" in\n'
            f'sget) f="{self.ctl_dir}/ctl-$4"\n'
            '  [ -f "$f.raw" ] || exit 1\n'
            '  lim=$(cat "$f.lim" 2>/dev/null || echo "0 - 192")\n'
            '  sw=$(cat "$f.sw" 2>/dev/null || echo on)\n'
            '  printf "Simple mixer control \'%s\',0\\n  Limits: Playback %s\\n'
            '  Front Left: Playback %s [50%%] [%s]\\n" "$4" "$lim" "$(cat "$f.raw")" "$sw" ;;\n'
            f'-q) f="{self.ctl_dir}/ctl-$5"; shift 5\n'
            '  for v in "$@"; do case "$v" in on|off) echo "$v" > "$f.sw" ;; *[!0-9]*) ;;'
            ' *) echo "$v" > "$f.raw" ;; esac; done ;;\n'
            "esac\n")
        amixer.chmod(0o755)
        # the headset's level program (launcher-adjustments 7.2): only logged
        self.btaudio_log = tmp / "btaudio.log"
        btaudio = tmp / "btaudio"
        btaudio.write_text(f'#!/bin/sh\necho "$*" >> "{self.btaudio_log}"\n')
        btaudio.chmod(0o755)
        # the levels of the outputs (task 7.2) and the active output the jack service writes
        self.levels = tmp / "audio"
        self.output = tmp / "audio-state"
        # a fake backlight (max 255 at 60%)
        self.backlight = tmp / "backlight"
        (self.backlight / "panel").mkdir(parents=True)
        (self.backlight / "panel/max_brightness").write_text("255\n")
        (self.backlight / "panel/brightness").write_text("153\n")
        # RetroArch's command port (LUME_LEVEL) and the theme colors lume-ui writes
        self.ra = socket.socket(socket.AF_INET, socket.SOCK_DGRAM)
        self.ra.bind(("127.0.0.1", 0))
        self.ra.settimeout(1)
        self.colors = tmp / "level-colors"
        # the folder of lume-sleep (device-fixes D11): absent unless a test makes it
        self.sleep = tmp / "sleep"
        self.fifos = {}
        args = [str(exe), "--profile", str(profile or APORT / f"{board}.conf"), "--test", str(self.out),
                "--socket", str(self.sock)]
        for i, name in enumerate(sources):
            fifo = tmp / f"src{i}"
            os.mkfifo(fifo)
            self.fifos[name] = fifo
            args += ["--source", f"{name}={fifo}"]
        args += extra_args or []
        env = {**os.environ, "LUME_INPUT_AMIXER": str(amixer), "LUME_INPUT_BACKLIGHT": str(self.backlight),
               "LUME_INPUT_RA_PORT": str(self.ra.getsockname()[1]), "LUME_INPUT_LEVEL_COLORS": str(self.colors),
               "LUME_SLEEP_DIR": str(self.sleep),
               "LUME_INPUT_LEVEL_DIR": str(self.levels), "LUME_INPUT_AUDIO_OUTPUT": str(self.output),
               "LUME_INPUT_BTAUDIO": str(btaudio),
               "LUME_INPUT_BRIGHTNESS_FILE": str(tmp / "display" / "brightness"),
               "LUME_INPUT_SYS": str(tmp / "sys"), "LUME_INPUT_LOGS": str(tmp / "logs"),
               # no calibration window unless a test asks for one (D17)
               "LUME_INPUT_CAL_MS": "0", **(env_extra or {})}
        self.proc = subprocess.Popen(args, env=env,
                                     stderr=subprocess.PIPE, text=True)
        self.writers = {name: open(f, "wb", buffering=0) for name, f in self.fifos.items()}
        for _ in range(100):
            if self.sock.exists():
                break
            time.sleep(0.02)

    def ctl(self, name: str, raw: int, lim: str = "0 - 192", sw: str = "on"):
        """Sets a control of the fake mixer."""
        (self.ctl_dir / f"ctl-{name}.raw").write_text(f"{raw}\n")
        (self.ctl_dir / f"ctl-{name}.lim").write_text(f"{lim}\n")
        (self.ctl_dir / f"ctl-{name}.sw").write_text(f"{sw}\n")

    def ctl_state(self, name: str) -> tuple[int, str]:
        """The raw value and the switch of a control of the fake mixer."""
        raw = int((self.ctl_dir / f"ctl-{name}.raw").read_text())
        sw = self.ctl_dir / f"ctl-{name}.sw"
        return raw, sw.read_text().strip() if sw.exists() else "on"

    def level(self, output: str = "speaker"):
        p = self.levels / f"level-{output}"
        return p.read_text() if p.exists() else None

    def set_output(self, word: str):
        """The audio state the jack and btaudio services publish (docs/SERVICOS.md, section 4)
        with `word` as the active output."""
        wired = "headphones" if word == "headphones" else "speaker"
        self.output.write_text(f"version 1\noutput {word}\nwired {wired}\n")

    def amixer_calls(self) -> list[str]:
        return self.amixer_log.read_text().splitlines() if self.amixer_log.exists() else []

    def send(self, source: str, *events):
        self.writers[source].write(b"".join(EVENT.pack(0, 0, *e) for e in events))
        time.sleep(0.15)

    def press(self, source: str, code: int):
        self.send(source, (EV_KEY, code, 1), SYN)

    def release(self, source: str, code: int):
        self.send(source, (EV_KEY, code, 0), SYN)

    def events(self) -> list[tuple[int, int, int]]:
        data = self.out.read_bytes()
        return [EVENT.unpack_from(data, i)[2:] for i in range(0, len(data), EVENT.size)]

    def keys(self) -> list[tuple[int, int]]:
        return [(c, v) for t, c, v in self.events() if t == EV_KEY]

    def phase(self, text: str):
        """lume-sleep's notice: written to a hidden name, then renamed (as the service does)."""
        tmp = self.sleep / ".phase.tmp"
        tmp.write_text(text + "\n")
        os.replace(tmp, self.sleep / "phase")
        time.sleep(0.15)

    def requests(self) -> list[str]:
        return sorted(p.name for p in self.sleep.iterdir() if p.name in ("suspend", "poweroff"))

    def client(self) -> socket.socket:
        s = socket.socket(socket.AF_UNIX, socket.SOCK_SEQPACKET)
        s.connect(str(self.sock))
        s.settimeout(3)   # a receive that times out is a failure: leave a loaded machine room
        time.sleep(0.1)
        return s

    def stop(self) -> str:
        self.ra.close()
        for w in self.writers.values():
            w.close()
        self.proc.terminate()
        _, err = self.proc.communicate(timeout=5)
        return err


@pytest.fixture
def r36s(daemon_exe, tmp_path):
    d = Daemon(daemon_exe, tmp_path, "r36s", ["gpio-keys", "adc-joystick", "volume-keys"])
    yield d
    d.stop()


def test_buttons_are_translated_and_sticks_forwarded(r36s):
    for src in sorted(_keymap("r36s")):
        if src == "BTN_TRIGGER_HAPPY5":
            continue  # Fn: see the chord tests
        r36s.press("gpio-keys", CODES[src])
        r36s.release("gpio-keys", CODES[src])
    r36s.send("adc-joystick", (EV_ABS, 0, 180), (EV_ABS, 2, 9), (EV_ABS, 3, 700), SYN)
    keys = r36s.keys()
    expected = []
    for src in sorted(_keymap("r36s")):
        if src != "BTN_TRIGGER_HAPPY5":
            dst = CODES[_keymap("r36s")[src]]
            expected += [(dst, 1), (dst, 0)]
    assert keys == expected
    # ABS_Z (2) is not an axis of the gamepad
    assert [(c, v) for t, c, v in r36s.events() if t == EV_ABS] == [(0, 180), (3, 700)]


# D17: the sticks. A test source is a FIFO, so the range is the fallback 0..1023: centre 511,
# plausible rest 511 +- 204, dead zone 5% = 51.
ADC = "adc-joystick"
CAL = {"LUME_INPUT_CAL_MS": "500"}


def _abs(d: Daemon) -> list[tuple[int, int]]:
    return [(c, v) for t, c, v in d.events() if t == EV_ABS]


def test_the_dead_zone_of_the_profile_snaps_the_sticks_to_the_centre(r36s):
    r36s.send(ADC, (EV_ABS, 0, 540), (EV_ABS, 1, 460), (EV_ABS, 3, 563), (EV_ABS, 2, 700), SYN)
    # |v - 511| <= 51 is the centre; ABS_RX (3) at 563 is just outside; ABS_Z (2) is no axis
    assert _abs(r36s) == [(0, 511), (1, 511), (3, 563)]


def test_an_offset_rest_becomes_the_centre(daemon_exe, tmp_path):
    d = Daemon(daemon_exe, tmp_path, "r36s", ["gpio-keys", ADC, "volume-keys"], env_extra=CAL)
    # the first samples of a stick at rest 600 (one spike): held back, rest is the median
    d.send(ADC, (EV_ABS, 0, 600), (EV_ABS, 0, 600), (EV_ABS, 0, 900), (EV_ABS, 0, 600), SYN)
    assert _abs(d) == []
    time.sleep(0.6)
    assert _abs(d) == [(0, 511)]   # the last sample, corrected, goes out when the window ends
    d.send(ADC, (EV_ABS, 0, 800), (EV_ABS, 0, 620), SYN)
    # 800 - 600 + 511; 620 is inside the dead zone
    assert _abs(d)[1:] == [(0, 711), (0, 511)]
    err = d.stop()
    assert "ABS_X rest 600, centre 511" in err
    assert "warning" not in err


def test_a_stick_held_at_start_uses_the_centre_and_warns(daemon_exe, tmp_path):
    d = Daemon(daemon_exe, tmp_path, "r36s", ["gpio-keys", ADC, "volume-keys"], env_extra=CAL)
    d.send(ADC, (EV_ABS, 0, 980), (EV_ABS, 0, 985), (EV_ABS, 1, 515), SYN)
    time.sleep(0.6)
    # ABS_X held: rest stays the DTS centre, so the value goes out as it is
    assert _abs(d) == [(0, 985), (1, 511)]
    d.send(ADC, (EV_ABS, 0, 700), SYN)
    assert _abs(d)[2:] == [(0, 700)]
    err = d.stop()
    assert "warning: ABS_X rest 985 is outside 307..715 (stick held at start?), using the centre 511" in err
    assert "ABS_Y rest 515, centre 511" in err


def test_the_calibration_survives_a_suspend_and_resume(daemon_exe, tmp_path):
    d = Daemon(daemon_exe, tmp_path, "ga36", GA36_SOURCES, env_extra=CAL)
    d.sleep.mkdir()
    pad = "GA36-MB Gamepad"
    d.send(pad, (EV_ABS, 0, 560), SYN)
    time.sleep(0.6)
    assert _abs(d) == [(0, 511)]
    d.phase("suspend 9")
    d.phase("resume 9")
    d.send(pad, (EV_ABS, 0, 700), SYN)
    assert _abs(d)[-1] == (0, 651)
    d.stop()


def test_a_bad_deadzone_line_is_refused(daemon_exe, tmp_path):
    prof = tmp_path / "p.conf"
    prof.write_text("name Pad\nsource Pad\npassthrough\ndeadzone 90\n")
    r = subprocess.run([str(daemon_exe), "--profile", str(prof), "--test", str(tmp_path / "o")],
                       capture_output=True, text=True)
    assert r.returncode == 1 and "bad line" in r.stderr


FN =CODES["BTN_TRIGGER_HAPPY5"]   # the R36S Fn (BTN_MODE out)
HOLD_MSG = (b"fn_hold B=app_menu R1=save_state L1=load_state Left=slot_prev Right=slot_next "
            b"Y=screenshot X=hud Start=quit Vol=brightness")


def _recv_all(c: socket.socket, wait: float = 0.3) -> list[bytes]:
    """Every message the client has, until `wait` seconds of silence."""
    got = []
    c.settimeout(wait)
    try:
        while True:
            got.append(c.recv(512))
    except (TimeoutError, socket.timeout):
        pass
    c.settimeout(1)
    return got


def test_fn_tap_is_a_gesture_and_never_goes_out(r36s):
    c = r36s.client()
    r36s.press("gpio-keys", FN)
    r36s.release("gpio-keys", FN)
    assert _recv_all(c) == [b"fn_tap"]
    assert r36s.keys() == []
    c.close()


def test_fn_held_sends_the_chord_table_then_the_release(r36s):
    c = r36s.client()
    r36s.press("gpio-keys", FN)
    time.sleep(0.6)
    r36s.release("gpio-keys", FN)
    assert _recv_all(c) == [HOLD_MSG, b"fn_release"]
    assert r36s.keys() == []
    c.close()


def test_fn_held_then_a_chord_takes_the_hint_away_first(r36s):
    c = r36s.client()
    r1 = CODES["BTN_TR"]
    r36s.press("gpio-keys", FN)
    time.sleep(0.6)
    r36s.press("gpio-keys", r1)
    r36s.release("gpio-keys", r1)
    r36s.release("gpio-keys", FN)
    assert _recv_all(c) == [HOLD_MSG, b"fn_release", b"save_state"]
    assert r36s.keys() == []
    c.close()


@pytest.mark.parametrize("button,action", [("BTN_TR", b"save_state"), ("BTN_TL", b"load_state"),
                                           ("BTN_SOUTH", b"app_menu"), ("BTN_WEST", b"screenshot"),
                                           ("BTN_NORTH", b"hud"), ("BTN_TRIGGER_HAPPY2", b"quit"),
                                           ("BTN_DPAD_LEFT", b"slot_prev"),
                                           ("BTN_DPAD_RIGHT", b"slot_next")])
def test_a_quick_chord_sends_only_its_action(r36s, button, action):
    # R36S sources: BTN_SOUTH is B, BTN_WEST is Y, BTN_NORTH is X, HAPPY2 is Start
    c = r36s.client()
    code = CODES[button]
    r36s.press("gpio-keys", FN)
    r36s.press("gpio-keys", code)
    r36s.send("gpio-keys", (EV_KEY, code, 2), SYN)   # autorepeat: swallowed too
    r36s.release("gpio-keys", code)
    r36s.release("gpio-keys", FN)
    assert _recv_all(c) == [action]   # no fn_tap after a chord
    assert r36s.keys() == []
    c.close()


def test_a_chord_out_of_the_table_is_reserved(r36s):
    c = r36s.client()
    # Fn+A, Fn+Select; Fn+Up and Fn+Down stay free (launcher-adjustments 12.1)
    for button in ("BTN_EAST", "BTN_TRIGGER_HAPPY1", "BTN_DPAD_UP", "BTN_DPAD_DOWN"):
        r36s.press("gpio-keys", FN)
        r36s.press("gpio-keys", CODES[button])
        r36s.release("gpio-keys", CODES[button])
        r36s.release("gpio-keys", FN)
    assert _recv_all(c) == []
    assert r36s.keys() == []
    # the keys work again after the Fn is let go
    r36s.press("gpio-keys", CODES["BTN_EAST"])
    r36s.release("gpio-keys", CODES["BTN_EAST"])
    assert r36s.keys() == [(CODES["BTN_A"], 1), (CODES["BTN_A"], 0)]
    c.close()


def test_fn_start_sends_quit_and_forwards_nothing(r36s):
    c = r36s.client()
    fn, start = CODES["BTN_TRIGGER_HAPPY5"], CODES["BTN_TRIGGER_HAPPY2"]
    r36s.press("gpio-keys", fn)
    r36s.press("gpio-keys", start)
    assert c.recv(16) == b"quit"
    r36s.release("gpio-keys", start)
    r36s.release("gpio-keys", fn)
    assert r36s.keys() == []
    c.close()


def test_tap_from_a_client_presses_and_releases_a_key(r36s):
    c = r36s.client()
    c.send(b"tap KEY_F2")
    time.sleep(0.2)
    assert r36s.keys() == [(60, 1), (60, 0)]   # KEY_F2
    # only keyboard keys of the table: a button, an unknown name or a number are refused
    # KEY_UP..KEY_DOWN would shift RetroArch's button indices: never declared, never tapped
    for bad in (b"tap BTN_A", b"tap KEY_NOPE", b"tap 60", b"tap KEY_VOLUMEUP", b"tap KEY_UP"):
        c.send(bad)
    time.sleep(0.2)
    assert r36s.keys() == [(60, 1), (60, 0)]
    c.close()
    assert "tap refused" in r36s.stop()


def test_capture_turns_the_buttons_into_nav_and_releases_held_keys(r36s):
    c = r36s.client()
    a, up, b, x = CODES["BTN_EAST"], CODES["BTN_DPAD_UP"], CODES["BTN_SOUTH"], CODES["BTN_NORTH"]
    r36s.press("gpio-keys", CODES["BTN_DPAD_RIGHT"])   # held in the game
    c.send(b"capture on")
    time.sleep(0.15)
    # the held key is released at once: nothing stays stuck in the game
    assert r36s.keys() == [(CODES["BTN_DPAD_RIGHT"], 1), (CODES["BTN_DPAD_RIGHT"], 0)]
    for code in (up, a, b, x):
        r36s.press("gpio-keys", code)
        r36s.release("gpio-keys", code)
    r36s.send("adc-joystick", (EV_ABS, 0, 180), SYN)   # the sticks do not reach the game
    assert _recv_all(c) == [b"nav up", b"nav a", b"nav b", b"nav x"]
    # the Fn chords keep working: Fn+Start quits, a tap is still a tap
    r36s.press("gpio-keys", FN)
    r36s.press("gpio-keys", CODES["BTN_TRIGGER_HAPPY2"])
    r36s.release("gpio-keys", CODES["BTN_TRIGGER_HAPPY2"])
    r36s.release("gpio-keys", FN)
    r36s.press("gpio-keys", FN)
    r36s.release("gpio-keys", FN)
    assert _recv_all(c) == [b"quit", b"fn_tap"]
    assert r36s.keys() == [(CODES["BTN_DPAD_RIGHT"], 1), (CODES["BTN_DPAD_RIGHT"], 0)]
    assert [(t, cc) for t, cc, v in r36s.events() if t == EV_ABS] == []
    # capture off: forwarding again
    c.send(b"capture off")
    time.sleep(0.1)
    r36s.press("gpio-keys", a)
    assert r36s.keys()[-1] == (CODES["BTN_A"], 1)
    c.close()


def test_capture_ends_when_its_client_goes_away(r36s):
    c = r36s.client()
    c.send(b"capture on")
    time.sleep(0.1)
    c.close()
    time.sleep(0.15)
    r36s.press("gpio-keys", CODES["BTN_EAST"])
    assert r36s.keys() == [(CODES["BTN_A"], 1)]


def test_capture_ends_after_two_seconds_without_a_message(r36s):
    c = r36s.client()
    c.send(b"capture on")
    time.sleep(1.2)
    c.send(b"capture on")   # the renewal of every second keeps it
    time.sleep(1.2)
    r36s.press("gpio-keys", CODES["BTN_EAST"])
    r36s.release("gpio-keys", CODES["BTN_EAST"])
    assert r36s.keys() == []
    assert _recv_all(c) == [b"nav a"]
    time.sleep(2.2)
    r36s.press("gpio-keys", CODES["BTN_EAST"])
    assert r36s.keys() == [(CODES["BTN_A"], 1)]
    c.close()
    assert "capture off (no message in 2 s)" in r36s.stop()


def test_older_quit_line_is_read_as_a_chord(daemon_exe, tmp_path):
    old = tmp_path / "old.conf"
    old.write_text((APORT / "r36s.conf").read_text().split("# the Fn chords")[0]
                   + "quit BTN_START\nmixer rk817int Master 5\n")
    exe_dir = tmp_path / "d"
    exe_dir.mkdir()
    d = Daemon(daemon_exe, exe_dir, "r36s", ["gpio-keys", "adc-joystick", "volume-keys"], profile=old)
    try:
        c = d.client()
        d.press("gpio-keys", FN)
        d.press("gpio-keys", CODES["BTN_TRIGGER_HAPPY2"])
        assert c.recv(16) == b"quit"
        d.release("gpio-keys", CODES["BTN_TRIGGER_HAPPY2"])
        d.release("gpio-keys", FN)
        d.press("gpio-keys", FN)
        time.sleep(0.6)
        d.release("gpio-keys", FN)
        assert _recv_all(c) == [b"fn_hold Start=quit Vol=brightness", b"fn_release"]
    finally:
        d.stop()


def test_fn_start_without_a_client_does_nothing(r36s):
    fn, start = CODES["BTN_TRIGGER_HAPPY5"], CODES["BTN_TRIGGER_HAPPY2"]
    r36s.press("gpio-keys", fn)
    r36s.press("gpio-keys", start)
    r36s.release("gpio-keys", start)
    r36s.release("gpio-keys", fn)
    assert r36s.keys() == []
    assert r36s.proc.poll() is None
    # a client that went away (lume-run between two games) is dropped, not fatal
    c = r36s.client()
    c.close()
    time.sleep(0.1)
    r36s.press("gpio-keys", fn)
    r36s.press("gpio-keys", start)
    assert r36s.proc.poll() is None


def test_volume_keys_change_the_mixer_and_are_not_forwarded(r36s):
    c = r36s.client()
    for code, pct in ((CODES["KEY_VOLUMEUP"], 75), (CODES["KEY_VOLUMEDOWN"], 70)):
        r36s.press("volume-keys", code)
        r36s.send("volume-keys", (EV_KEY, code, 2), SYN)   # autorepeat: no extra step
        r36s.release("volume-keys", code)
        # the launcher hears of each step, after the mixer changed, with the new level
        # (task 18.5: lume-run draws the line with it over a game that is not RetroArch)
        assert c.recv(16) == f"volume {pct}".encode()
    time.sleep(0.2)
    # device-fixes 7.2: 5% of the user scale on the Master (volume.h, 3.4); no level file and
    # a Master that cannot be read: 70%, so 75% (-9 dB, raw 191), then back to 70% (raw 186);
    # tasks 13.2 and 13.4, 2026-11-22: the speaker ref 215 and its R36S curve (the output file
    # is absent here: the speaker; was 234 and 228 on ref 255)
    # from the saved file; the speaker amplifier follows every step (on above 0%, 13.2 addition)
    assert r36s.amixer_calls() == [
        "-c rk817int sget Master", "-c rk817int -q sset Master 191",
        "-c rk817int -q sset Internal Speakers on", "-c rk817int -q sset Master 186",
        "-c rk817int -q sset Internal Speakers on"]
    assert r36s.level() == "70\n"
    assert r36s.keys() == []
    c.close()


def test_r36s_each_output_has_its_own_level(r36s):
    # the jack service writes the active output; the keys move that output's level only
    r36s.levels.mkdir()
    (r36s.levels / "level-speaker").write_text("70\n")
    (r36s.levels / "level-headphones").write_text("30\n")
    r36s.set_output("headphones")
    c = r36s.client()
    r36s.press("volume-keys", CODES["KEY_VOLUMEUP"])
    r36s.release("volume-keys", CODES["KEY_VOLUMEUP"])
    assert c.recv(16) == b"volume 35"
    assert r36s.ra.recv(64) == b"LUME_LEVEL right 35 4db3ff"
    assert r36s.ctl_state("Master")[0] == 157      # headphones 35% = -27.5 dB under the ref 231 (13.4 headphones curve)
    assert r36s.level("headphones") == "35\n" and r36s.level("speaker") == "70\n"
    r36s.set_output("speaker")
    r36s.press("volume-keys", CODES["KEY_VOLUMEDOWN"])
    r36s.release("volume-keys", CODES["KEY_VOLUMEDOWN"])
    assert c.recv(16) == b"volume 65"
    assert r36s.ra.recv(64) == b"LUME_LEVEL right 65 4db3ff"
    assert r36s.ctl_state("Master")[0] == 180      # speaker 65% = -13 dB under the ref 215 (13.4 speaker curve)
    assert r36s.level("headphones") == "35\n" and r36s.level("speaker") == "65\n"
    # an unknown word in the output file is the speaker
    r36s.set_output("hdmi")
    r36s.press("volume-keys", CODES["KEY_VOLUMEDOWN"])
    r36s.release("volume-keys", CODES["KEY_VOLUMEDOWN"])
    assert c.recv(16) == b"volume 60"
    assert r36s.level("speaker") == "60\n"
    # the R36S Master has no switch: never "on"/"off" on it
    assert not any("sset Master" in l and l.endswith((" on", " off")) for l in r36s.amixer_calls())
    c.close()


AUDIO_STATES = [
    # the texts of lume-core's audio.rs tests (the writers' side is tests/audio/test_jack.sh and
    # test_btaudio.sh): the active output the volume keys follow, the speaker for all the rest
    ("version 1\noutput headphones\nwired headphones\n", "headphones"),
    ("version 1\noutput speaker\nwired speaker\n", "speaker"),
    ("version 1\nbluetooth AA:BB:CC:DD:EE:FF /org/bluealsa/hci0/dev_AA_BB_CC_DD_EE_FF/a2dpsrc/sink\n"
     "output bluetooth\nwired headphones\n", "bluetooth"),
    ("version 1\n", "speaker"),
    # another version, a cut state, no version line, the old one-word file: the speaker
    ("version 2\noutput headphones\n", "speaker"),
    ("version 1\noutput headphones", "speaker"),
    ("output headphones\n", "speaker"),
    ("headphones\n", "speaker"),
    ("version 1\n" + "x" * 400 + "\noutput headphones\n", "headphones"),
    ("version 1\noutput " + "h" * 400 + "\n", "speaker"),
]


@pytest.mark.parametrize("text,want", AUDIO_STATES)
def test_the_volume_keys_read_the_audio_state_as_audio_rs_does(r36s, text, want):
    r36s.levels.mkdir()
    (r36s.levels / "level-speaker").write_text("70\n")
    (r36s.levels / "level-headphones").write_text("30\n")
    r36s.output.write_text(text)
    c = r36s.client()
    r36s.press("volume-keys", CODES["KEY_VOLUMEUP"])
    r36s.release("volume-keys", CODES["KEY_VOLUMEUP"])
    c.recv(16)
    assert r36s.level(want) == {"speaker": "75\n", "headphones": "35\n", "bluetooth": "75\n"}[want]
    c.close()


def test_without_the_audio_state_the_keys_move_the_speaker(r36s):
    # the GA36 without a headset has no state: absent means the speaker
    r36s.levels.mkdir()
    (r36s.levels / "level-speaker").write_text("70\n")
    assert not r36s.output.exists()
    c = r36s.client()
    r36s.press("volume-keys", CODES["KEY_VOLUMEUP"])
    r36s.release("volume-keys", CODES["KEY_VOLUMEUP"])
    assert c.recv(16) == b"volume 75"
    assert r36s.level("speaker") == "75\n"
    c.close()


def _btaudio_calls(d) -> list[str]:
    return d.btaudio_log.read_text().splitlines() if d.btaudio_log.exists() else []


def test_r36s_volume_keys_go_to_the_bluetooth_headset(r36s):
    # launcher-adjustments 7.2: while the btaudio service says "bluetooth", the keys move
    # level-bluetooth on the same 5% grid and "btaudio volume <pct>" applies it; no control of
    # the board changes (the speaker amplifier stays as it is)
    r36s.levels.mkdir()
    (r36s.levels / "level-speaker").write_text("70\n")
    (r36s.levels / "level-headphones").write_text("30\n")
    r36s.set_output("bluetooth")
    r36s.ctl("Master", 100, lim="0 - 255")
    c = r36s.client()
    r36s.press("volume-keys", CODES["KEY_VOLUMEUP"])
    r36s.release("volume-keys", CODES["KEY_VOLUMEUP"])
    # no level-bluetooth yet: 70%, so one key up is 75%
    assert c.recv(16) == b"volume 75"
    assert r36s.ra.recv(64) == b"LUME_LEVEL right 75 4db3ff"
    r36s.press("volume-keys", CODES["KEY_VOLUMEDOWN"])
    r36s.release("volume-keys", CODES["KEY_VOLUMEDOWN"])
    assert c.recv(16) == b"volume 70"
    time.sleep(0.2)
    assert _btaudio_calls(r36s) == ["volume 75", "volume 70"]
    assert r36s.level("bluetooth") == "70\n"
    assert r36s.level("speaker") == "70\n" and r36s.level("headphones") == "30\n"
    assert r36s.amixer_calls() == []
    assert r36s.ctl_state("Master")[0] == 100
    # the headset dropped: the wired output is back and the keys move it again
    r36s.set_output("speaker")
    r36s.press("volume-keys", CODES["KEY_VOLUMEDOWN"])
    r36s.release("volume-keys", CODES["KEY_VOLUMEDOWN"])
    assert c.recv(16) == b"volume 65"
    assert r36s.ctl_state("Master")[0] == 180
    assert _btaudio_calls(r36s) == ["volume 75", "volume 70"]
    c.close()


def test_bluetooth_headset_mute_and_top_stay_on_the_grid(r36s):
    r36s.levels.mkdir()
    (r36s.levels / "level-bluetooth").write_text("5\n")
    r36s.set_output("bluetooth")
    c = r36s.client()
    _r36s_vol(r36s, "KEY_VOLUMEDOWN", c)
    _r36s_vol(r36s, "KEY_VOLUMEDOWN", c)    # already at 0%: stays
    (r36s.levels / "level-bluetooth").write_text("100\n")
    _r36s_vol(r36s, "KEY_VOLUMEUP", c)
    time.sleep(0.2)
    assert _btaudio_calls(r36s) == ["volume 0", "volume 0", "volume 100"]
    assert r36s.level("bluetooth") == "100\n"
    c.close()


def _r36s_vol(d, key, client):
    d.press("volume-keys", CODES[key])
    d.release("volume-keys", CODES[key])
    assert client.recv(16).startswith(b"volume ")


def test_r36s_speaker_amplifier_is_off_at_zero_and_on_above(r36s):
    # 2026-11-22: at 0% the Master is at 0 but "Internal Speakers" hissed; now it goes off too
    c = r36s.client()
    r36s.levels.mkdir()
    (r36s.levels / "level-speaker").write_text("10\n")
    r36s.ctl("Master", 100, lim="0 - 255")
    r36s.ctl("Internal Speakers", 1, lim="0 - 1")
    _r36s_vol(r36s, "KEY_VOLUMEDOWN", c)   # 5%
    assert r36s.ctl_state("Master")[0] == 94 and r36s.ctl_state("Internal Speakers")[1] == "on"
    _r36s_vol(r36s, "KEY_VOLUMEDOWN", c)   # 0%
    assert r36s.ctl_state("Master")[0] == 0 and r36s.ctl_state("Internal Speakers")[1] == "off"
    _r36s_vol(r36s, "KEY_VOLUMEUP", c)     # 5% again: on
    assert r36s.ctl_state("Master")[0] == 94 and r36s.ctl_state("Internal Speakers")[1] == "on"
    c.close()


def test_r36s_speaker_amplifier_never_comes_on_with_the_headphones(r36s):
    # the jack service owns the amplifier while the output is the headphones: off at every level
    c = r36s.client()
    r36s.levels.mkdir()
    (r36s.levels / "level-headphones").write_text("0\n")
    r36s.set_output("headphones")
    r36s.ctl("Master", 100, lim="0 - 255")
    r36s.ctl("Internal Speakers", 0, lim="0 - 1", sw="off")
    for key in ("KEY_VOLUMEUP", "KEY_VOLUMEUP", "KEY_VOLUMEDOWN"):
        _r36s_vol(r36s, key, c)
        assert r36s.ctl_state("Internal Speakers")[1] == "off"
    assert r36s.ctl_state("Master")[0] == 105   # headphones: 0 -> 5 -> 10 -> 5% (raw 105)
    assert "sset Internal Speakers on" not in "\n".join(r36s.amixer_calls())
    c.close()


@pytest.mark.parametrize("output,pct,raw", [("speaker", 60, 175), ("headphones", 50, 177)])
def test_r36s_unsaved_level_reads_back_on_the_curve_of_the_active_output(r36s, output, pct, raw):
    # no level file: the Master (raw 172) is 58% on the speaker curve and 46% on the headphones
    # one, so a key up is 60% (raw 175 on ref 215) or 50% (raw 177 on ref 231), task 13.4
    c = r36s.client()
    r36s.set_output(output)
    r36s.ctl("Master", 172, lim="0 - 255")
    _r36s_vol(r36s, "KEY_VOLUMEUP", c)
    assert r36s.ctl_state("Master")[0] == raw
    assert r36s.level(output) == f"{pct}\n"
    c.close()


def test_r36s_profile_has_a_control_per_output():
    prof = _profile("r36s")
    assert re.search(r"^mixer_scale 0 255 215 373 r36s-speaker$", prof, re.M)
    assert re.search(r"^mixer_scale_headphones 0 255 231 373 r36s-headphones$", prof, re.M)
    # the GA36 profile is untouched: one control, the default curve
    assert re.search(r"^mixer_scale 0 63 54 1000$", _profile("ga36"), re.M)
    assert "mixer_scale_headphones" not in _profile("ga36")


def test_fn_volume_keys_change_the_backlight(r36s):
    c = r36s.client()
    fn, up, down = CODES["BTN_TRIGGER_HAPPY5"], CODES["KEY_VOLUMEUP"], CODES["KEY_VOLUMEDOWN"]
    level = lambda: int((r36s.backlight / "panel/brightness").read_text())
    r36s.press("gpio-keys", fn)
    r36s.press("volume-keys", up)
    r36s.send("volume-keys", (EV_KEY, up, 2), SYN)   # autorepeat: no extra step
    r36s.release("volume-keys", up)
    assert c.recv(16) == b"brightness 65"
    assert level() == 166   # 60% + 5% of 255
    seen = []
    for _ in range(14):   # down to the floor of 5%, and it stays there
        r36s.press("volume-keys", down)
        r36s.release("volume-keys", down)
        seen.append(c.recv(16))
    assert seen == [f"brightness {p}".encode() for p in (60, 55, 50, 45, 40, 35, 30, 25, 20, 15, 10, 5, 5, 5)]
    assert level() == 13
    r36s.release("gpio-keys", fn)
    # the mixer was not touched and Fn gave no tap (it was used)
    assert not r36s.amixer_log.exists()
    assert r36s.keys() == []
    # without Fn, the volume again
    r36s.press("volume-keys", up)
    assert c.recv(16).startswith(b"volume ")
    c.close()


def test_fn_volume_on_a_coarse_backlight_moves_one_level(r36s):
    # the GA36 backlight has 11 levels (0-10): 5% can round back to the same level, so the
    # step is then one level, down to the floor (1) and up to 10
    (r36s.backlight / "panel/max_brightness").write_text("10\n")
    (r36s.backlight / "panel/brightness").write_text("10\n")
    c = r36s.client()
    fn, up, down = CODES["BTN_TRIGGER_HAPPY5"], CODES["KEY_VOLUMEUP"], CODES["KEY_VOLUMEDOWN"]
    level = lambda: int((r36s.backlight / "panel/brightness").read_text())
    r36s.press("gpio-keys", fn)
    seen = []
    for _ in range(11):
        r36s.press("volume-keys", down)
        r36s.release("volume-keys", down)
        assert c.recv(16) == f"brightness {level() * 10}".encode()
        seen.append(level())
    assert seen == [9, 8, 7, 6, 5, 4, 3, 2, 1, 1, 1]
    r36s.press("volume-keys", up)
    r36s.release("volume-keys", up)
    assert c.recv(16) == b"brightness 20" and level() == 2
    r36s.release("gpio-keys", fn)
    c.close()


def test_the_brightness_keys_save_the_level_on_the_card(r36s):
    # device-fixes 9.15: the percent of the bar, a hidden file renamed over the file
    bfile = r36s.dir / "display" / "brightness"
    assert not bfile.exists(), "nothing is saved until the user changes it"
    c = r36s.client()
    fn, up = CODES["BTN_TRIGGER_HAPPY5"], CODES["KEY_VOLUMEUP"]
    r36s.press("gpio-keys", fn)
    r36s.press("volume-keys", up)
    r36s.release("volume-keys", up)
    assert c.recv(16) == b"brightness 65"
    assert bfile.read_text() == "65\n"   # 166 of 255
    assert [p.name for p in bfile.parent.iterdir()] == ["brightness"], "no temporary left"
    r36s.release("gpio-keys", fn)
    c.close()


def _fake_console(tmp_path, battery="Battery", suffix="now"):
    """The temperature, the battery and the logs folder that the brightness event reads and writes."""
    files = {"sys/class/thermal/thermal_zone0": {"type": "gpu-thermal", "temp": "40000"},
             "sys/class/thermal/thermal_zone1": {"type": "cpu-thermal", "temp": "66240"},
             "sys/class/power_supply/battery": {"type": battery, f"voltage_{suffix}": "3981000",
                                                f"current_{suffix}": "-410500"},
             "sys/class/power_supply/ac": {"type": "Mains", "online": "0"},
             "sys/class/power_supply/usb": {"type": "USB", "online": "0"},
             "logs": {"boot-n": "597"}}
    for folder, values in files.items():
        (tmp_path / folder).mkdir(parents=True)
        for name, value in values.items():
            (tmp_path / folder / name).write_text(value + "\n")


def _display_events(tmp_path, wait=0.0):
    p = tmp_path / "logs/events.pending"
    end = time.monotonic() + wait
    while not p.exists() and time.monotonic() < end:
        time.sleep(0.05)
    return p.read_text().splitlines() if p.exists() else []


def _brightness_steps(d, *keys):
    fn = CODES["BTN_TRIGGER_HAPPY5"]
    d.press("gpio-keys", fn)
    for key in keys:
        d.press("volume-keys", CODES[key])
        d.release("volume-keys", CODES[key])
    d.release("gpio-keys", fn)


@pytest.mark.parametrize("suffix", ["now", "avg"])      # the RK817 of the R36S has only the averages
def test_a_brightness_gesture_is_one_event(daemon_exe, tmp_path, suffix):
    _fake_console(tmp_path, suffix=suffix)
    d = Daemon(daemon_exe, tmp_path, "r36s", ["gpio-keys", "adc-joystick", "volume-keys"])
    _brightness_steps(d, "KEY_VOLUMEDOWN", "KEY_VOLUMEDOWN", "KEY_VOLUMEDOWN")
    # the console as it was at the first step, not at the end
    (tmp_path / "sys/class/thermal/thermal_zone1/temp").write_text("50000\n")
    assert _display_events(tmp_path) == [], "nothing while the steps go on"
    events = _display_events(tmp_path, wait=6)
    assert len(events) == 1
    assert re.fullmatch(r"\d{4}-\d\d-\d\dT\d\d:\d\d:\d\d 597 display OK brightness 153 -> 115 of 255 "
                        r"cpu=66\.2C battery=3\.98V current=-410mA charger=off up=\d+min", events[0]), events[0]
    # a key that changes nothing (the launcher saves the same level again) is no event
    (tmp_path / "display/.new").write_text("45\n")
    os.replace(tmp_path / "display/.new", tmp_path / "display/brightness")
    time.sleep(3.4)
    assert len(_display_events(tmp_path)) == 1
    assert (tmp_path / "logs/events.pending").stat().st_mode & 0o777 == 0o666, "the game user appends too"
    d.stop()


def test_the_settings_of_the_launcher_and_a_step_taken_back_are_told_too(daemon_exe, tmp_path):
    _fake_console(tmp_path, battery="Unknown")
    (tmp_path / "sys/class/power_supply/usb/online").write_text("1\n")
    d = _with_saved_brightness(daemon_exe, tmp_path, "r36s", ["gpio-keys", "adc-joystick", "volume-keys"], "60\n")
    _wait_watched(d, tmp_path / "display")      # the socket opens before the first brightness is read
    for pct in (55, 20, 60):        # lume-ui writes a hidden file and renames it
        (tmp_path / "display/.new").write_text(f"{pct}\n")
        os.replace(tmp_path / "display/.new", tmp_path / "display/brightness")
        time.sleep(0.5)             # a busy PC reads the file late; the gesture ends only after BRIGHT_QUIET_MS
    d.stop()                        # the end of the daemon does not lose an open gesture
    events = _display_events(tmp_path)
    assert len(events) == 1
    assert "brightness 153 -> 153 of 255 low=51 cpu=66.2C battery=? current=? charger=on" in events[0]


def _with_saved_brightness(daemon_exe, tmp_path, board, sources, text):
    (tmp_path / "display").mkdir()
    (tmp_path / "display" / "brightness").write_text(text)
    return Daemon(daemon_exe, tmp_path, board, sources)


def _wait_watched(d, folder):
    """Waits until the daemon has an inotify watch on the folder."""
    mark = f" ino:{folder.stat().st_ino:x} "
    for _ in range(250):
        for info in Path(f"/proc/{d.proc.pid}/fdinfo").iterdir():
            try:
                if mark in info.read_text():
                    return
            except FileNotFoundError:       # a descriptor closed meanwhile
                pass
        time.sleep(0.02)
    raise AssertionError(f"{folder} is not watched")


def _wait_level(d, want):
    for _ in range(100):
        if int((d.backlight / "panel/brightness").read_text()) == want:
            break
        time.sleep(0.02)
    return int((d.backlight / "panel/brightness").read_text())


def test_start_applies_the_saved_brightness(daemon_exe, tmp_path):
    # the fake backlight starts at 153 of 255; 30% is 77 (rounded)
    d = _with_saved_brightness(daemon_exe, tmp_path, "r36s", ["gpio-keys", "adc-joystick", "volume-keys"], "30\n")
    try:
        assert _wait_level(d, 77) == 77
        # the 5% floor: a saved 0 is level 13 of 255
    finally:
        d.stop()
    (tmp_path / "display" / "brightness").write_text("0\n")
    (tmp_path / "again").mkdir()
    d = Daemon(daemon_exe, tmp_path / "again", "r36s", ["gpio-keys", "adc-joystick", "volume-keys"],
               env_extra={"LUME_INPUT_BRIGHTNESS_FILE": str(tmp_path / "display" / "brightness")})
    try:
        assert _wait_level(d, 13) == 13
    finally:
        d.stop()


def test_a_saved_brightness_wins_over_the_boot_level(daemon_exe, tmp_path):
    # GA36 since 2026-11-18: no ceiling; a saved 100 is the top (255 of the fake), not the
    # boot level 7, and 60% is 153
    d = _with_saved_brightness(daemon_exe, tmp_path, "ga36", ["GA36-MB Gamepad", "1c22800.lradc"], "100\n")
    try:
        assert _wait_level(d, 255) == 255
    finally:
        d.stop()
    (tmp_path / "display" / "brightness").write_text("60\n")
    (tmp_path / "again").mkdir()
    d = Daemon(daemon_exe, tmp_path / "again", "ga36", ["GA36-MB Gamepad", "1c22800.lradc"],
               env_extra={"LUME_INPUT_BRIGHTNESS_FILE": str(tmp_path / "display" / "brightness")})
    try:
        assert _wait_level(d, 153) == 153
    finally:
        d.stop()


@pytest.mark.parametrize("junk", ["loud\n", "150\n", "-3\n", "\n", "40 50\n"])
def test_a_bad_brightness_file_is_ignored_with_a_log_line(daemon_exe, tmp_path, junk):
    # the behaviour of before: the ceiling clamp of the GA36 (153 comes down to 7)
    d = _with_saved_brightness(daemon_exe, tmp_path, "ga36", ["GA36-MB Gamepad", "1c22800.lradc"], junk)
    try:
        assert _wait_level(d, 7) == 7
    finally:
        err = d.stop()
    assert "brightness: ignoring the bad file" in err


def test_without_a_brightness_file_the_start_is_as_before(daemon_exe, tmp_path):
    d = Daemon(daemon_exe, tmp_path, "r36s", ["gpio-keys", "adc-joystick", "volume-keys"])
    try:
        time.sleep(0.3)
        assert (d.backlight / "panel/brightness").read_text() == "153\n"
    finally:
        err = d.stop()
    assert "brightness: ignoring" not in err


def test_levels_ask_retroarch_for_the_line_over_a_game(r36s):
    # without a colors file: the default theme's accent (volume) and white (brightness)
    up, fn = CODES["KEY_VOLUMEUP"], CODES["BTN_TRIGGER_HAPPY5"]
    r36s.press("volume-keys", up)
    r36s.release("volume-keys", up)
    # the user percent of the scale: no file and no mixer read, 70% + 5%
    assert r36s.ra.recv(64) == b"LUME_LEVEL right 75 4db3ff"
    r36s.press("gpio-keys", fn)
    r36s.press("volume-keys", up)
    r36s.release("volume-keys", up)
    r36s.release("gpio-keys", fn)
    assert r36s.ra.recv(64) == b"LUME_LEVEL left 65 ffffff"   # 153 of 255 + 5%
    # the colors lume-ui wrote for the chosen theme
    r36s.colors.write_text("volume=D0BCFF\nbrightness=eeeeee\n")
    r36s.press("volume-keys", up)
    r36s.release("volume-keys", up)
    assert r36s.ra.recv(64) == b"LUME_LEVEL right 80 D0BCFF"


def test_ga36_backlight_boot_level_and_full_range(daemon_exe, tmp_path):
    # GA36 (2026-11-18): no ceiling, all 10 levels; with no saved brightness the start brings
    # the kernel's higher level down to the profile's backlight_boot (7)
    d = Daemon(daemon_exe, tmp_path, "ga36", ["GA36-MB Gamepad", "1c22800.lradc"])
    try:
        level = lambda: int((d.backlight / "panel/brightness").read_text())
        for _ in range(100):
            if level() == 7:
                break
            time.sleep(0.02)
        assert level() == 7
        (d.backlight / "panel/max_brightness").write_text("10\n")
        (d.backlight / "panel/brightness").write_text("7\n")
        fn, up, down = CODES["BTN_MODE"], CODES["KEY_VOLUMEUP"], CODES["KEY_VOLUMEDOWN"]
        d.press("GA36-MB Gamepad", fn)
        for want in (8, 9, 10, 10):
            d.press("1c22800.lradc", up)
            d.release("1c22800.lradc", up)
            assert level() == want
        # backlight_warn 8 (launcher-adjustments 2.4): the risk zone starts at level 7's 70%,
        # in the Lume theme's caution amber without a colors file
        assert d.ra.recv(64) == b"LUME_LEVEL left 80 ffffff 70 ffb74d"
        d.press("1c22800.lradc", down)
        d.release("1c22800.lradc", down)
        assert level() == 9
        d.release("GA36-MB Gamepad", fn)
    finally:
        d.stop()


def test_ga36_brightness_line_carries_the_risk_zone(daemon_exe, tmp_path):
    # launcher-adjustments 2.4: the GA36 profile declares backlight_warn 8, the R36S nothing
    assert re.search(r"^backlight_warn 8$", _profile("ga36"), re.M)
    assert "backlight_warn" not in _profile("r36s") and "backlight_warn" not in _profile("vm")
    d = Daemon(daemon_exe, tmp_path, "ga36", ["GA36-MB Gamepad", "1c22800.lradc"])
    try:
        for _ in range(100):
            if (d.backlight / "panel/brightness").read_text().strip() == "7":
                break
            time.sleep(0.02)
        (d.backlight / "panel/max_brightness").write_text("10\n")
        (d.backlight / "panel/brightness").write_text("5\n")
        # the theme's caution color, written by lume-ui with the line colors
        d.colors.write_text("volume=4cc2ff\nbrightness=ffffff\ncaution=FFB95C\n")
        fn, up = CODES["BTN_MODE"], CODES["KEY_VOLUMEUP"]
        d.press("GA36-MB Gamepad", fn)
        got = []
        for _ in range(5):
            d.press("1c22800.lradc", up)
            d.release("1c22800.lradc", up)
            got.append(d.ra.recv(64))
        d.release("GA36-MB Gamepad", fn)
        # the zone goes with every brightness line, under it too (the line draws the band)
        assert got == [f"LUME_LEVEL left {p} ffffff 70 FFB95C".encode() for p in (60, 70, 80, 90, 100)]
    finally:
        d.stop()


def test_backlight_warn_above_the_top_draws_no_zone(daemon_exe, tmp_path):
    # a ceiling under the limit: the limit can never be reached, so the line is the old one
    text = _profile("ga36").replace("backlight_boot 7", "backlight_max 7")
    custom = tmp_path / "ceiling.conf"
    custom.write_text(text)
    d = Daemon(daemon_exe, tmp_path, "ga36", ["GA36-MB Gamepad", "1c22800.lradc"], profile=custom)
    try:
        # the start brings the fake 153 down to the ceiling first (may come just after the socket)
        for _ in range(100):
            if (d.backlight / "panel/brightness").read_text().strip() == "7":
                break
            time.sleep(0.02)
        (d.backlight / "panel/max_brightness").write_text("10\n")
        (d.backlight / "panel/brightness").write_text("5\n")
        fn, up = CODES["BTN_MODE"], CODES["KEY_VOLUMEUP"]
        d.press("GA36-MB Gamepad", fn)
        d.press("1c22800.lradc", up)
        d.release("1c22800.lradc", up)
        d.release("GA36-MB Gamepad", fn)
        assert d.ra.recv(64) == b"LUME_LEVEL left 86 ffffff"
    finally:
        d.stop()


def test_bad_backlight_warn_lines_are_refused(daemon_exe, tmp_path):
    for line in ("backlight_warn 0", "backlight_warn -1", "backlight_warn", "backlight_warn x"):
        prof = tmp_path / "p.conf"
        prof.write_text(f"name Pad\nsource Pad\npassthrough\n{line}\n")
        r = subprocess.run([str(daemon_exe), "--profile", str(prof), "--test", str(tmp_path / "o")],
                           capture_output=True, text=True)
        assert r.returncode == 1 and "bad line" in r.stderr, line


def test_backlight_max_ceiling_is_100_percent(daemon_exe, tmp_path):
    # the generic backlight_max line (no board uses it since 2026-11-18): the ceiling is the
    # 100%, a higher level comes down when the daemon starts and on the next step
    text = (APORT / "ga36.conf").read_text().replace("backlight_boot 7", "backlight_max 7")
    custom = tmp_path / "ceiling.conf"
    custom.write_text(text)
    d = Daemon(daemon_exe, tmp_path, "ga36", ["GA36-MB Gamepad", "1c22800.lradc"],
               profile=custom)
    try:
        level = lambda: int((d.backlight / "panel/brightness").read_text())
        # the fake backlight started at 153 (of 255): brought down to the ceiling at start; the
        # daemon may apply it just after its socket appears (failed once with a build loading
        # the CPU, 2026-11-15), so wait for it
        for _ in range(100):
            if level() == 7:
                break
            time.sleep(0.02)
        assert level() == 7
        (d.backlight / "panel/max_brightness").write_text("10\n")
        (d.backlight / "panel/brightness").write_text("10\n")
        fn, up, down = CODES["BTN_MODE"], CODES["KEY_VOLUMEUP"], CODES["KEY_VOLUMEDOWN"]
        d.press("GA36-MB Gamepad", fn)
        d.press("1c22800.lradc", up)
        d.release("1c22800.lradc", up)
        assert level() == 7, "above the ceiling: back to it"
        assert d.ra.recv(64) == b"LUME_LEVEL left 100 ffffff", "the ceiling is 100%"
        for _ in range(3):
            d.press("1c22800.lradc", up)
            d.release("1c22800.lradc", up)
            assert level() == 7
        d.press("1c22800.lradc", down)
        d.release("1c22800.lradc", down)
        assert level() == 6
        d.release("GA36-MB Gamepad", fn)
    finally:
        d.stop()


def test_ga36_profile_keeps_the_codes(daemon_exe, tmp_path):
    # the LRADC of the A33 is at 0x01c22800 (the name /proc/bus/input/devices shows on the
    # GA36); with 1c21800 the volume buttons were never grabbed (2026-11-14)
    d = Daemon(daemon_exe, tmp_path, "ga36", ["GA36-MB Gamepad", "1c22800.lradc"])
    try:
        c = d.client()
        d.press("GA36-MB Gamepad", CODES["BTN_A"])
        d.release("GA36-MB Gamepad", CODES["BTN_A"])
        d.press("GA36-MB Gamepad", CODES["BTN_MODE"])
        d.press("GA36-MB Gamepad", CODES["BTN_START"])
        assert c.recv(16) == b"quit"
        d.release("GA36-MB Gamepad", CODES["BTN_START"])
        d.release("GA36-MB Gamepad", CODES["BTN_MODE"])
        assert d.keys() == [(CODES["BTN_A"], 1), (CODES["BTN_A"], 0)]
        # device-fixes 7.2: the analog Headphone (0-63, 1 dB per step, 100% = 54) on the user
        # scale, the DAC set again to 0 dB and on at every step. No level file and the DAC at
        # 0 dB (the boot mixer's): the level is the Headphone's position, 43 = -11 dB = 65%
        # (the tie goes to the lower percent); then 70% (44), 75% (46) and back to 70%. The
        # volume keys never reach the virtual gamepad, and each press tells the client
        d.ctl("DAC", 160)
        d.ctl("Headphone", 43, lim="0 - 63")
        for key, raw, pct in (("KEY_VOLUMEUP", 44, 70), ("KEY_VOLUMEUP", 46, 75), ("KEY_VOLUMEDOWN", 44, 70)):
            d.press("1c22800.lradc", CODES[key])
            d.release("1c22800.lradc", CODES[key])
            assert c.recv(16) == f"volume {pct}".encode()
            assert d.ctl_state("Headphone") == (raw, "on")
            assert d.level() == f"{pct}\n"
            assert d.ra.recv(64) == f"LUME_LEVEL right {pct} 4db3ff".encode()
        assert d.amixer_calls() == [
            "-c GA36MB sget DAC", "-c GA36MB sget Headphone",
            "-c GA36MB -q sset Headphone 44 on", "-c GA36MB -q sset DAC 160 on", "-c GA36MB -q sset Speaker on",
            "-c GA36MB -q sset Headphone 46 on", "-c GA36MB -q sset DAC 160 on", "-c GA36MB -q sset Speaker on",
            "-c GA36MB -q sset Headphone 44 on", "-c GA36MB -q sset DAC 160 on", "-c GA36MB -q sset Speaker on"]
        assert d.keys() == [(CODES["BTN_A"], 1), (CODES["BTN_A"], 0)]
    finally:
        d.stop()


def _ga36(daemon_exe, tmp_path):
    return Daemon(daemon_exe, tmp_path, "ga36", ["GA36-MB Gamepad", "1c22800.lradc"])


def _vol(d, key, client):
    d.press("1c22800.lradc", CODES[key])
    d.release("1c22800.lradc", CODES[key])
    assert client.recv(16).startswith(b"volume ")


def test_ga36_old_dac_level_converts_once(daemon_exe, tmp_path):
    # the DAC still holds a level of the old volume (154 = -4.5 dB, e.g. after "lume push
    # --hot" restarted only lume-input): 85%, so Vol- is 80% (-6 dB, Headphone 48), the DAC
    # goes back to 0 dB and the file is the truth from then on (the DAC is not read again)
    d = _ga36(daemon_exe, tmp_path)
    try:
        c = d.client()
        d.ctl("DAC", 154)
        d.ctl("Headphone", 43, lim="0 - 63")
        _vol(d, "KEY_VOLUMEDOWN", c)
        assert d.ctl_state("Headphone") == (48, "on") and d.ctl_state("DAC") == (160, "on")
        assert d.level() == "80\n"
        d.ctl("DAC", 154)   # even if something put it back
        _vol(d, "KEY_VOLUMEUP", c)
        assert d.level() == "85\n" and d.ctl_state("Headphone") == (49, "on")
        assert d.amixer_calls().count("-c GA36MB sget DAC") == 1
        assert not any("sget Headphone" in l for l in d.amixer_calls())
    finally:
        d.stop()


def test_ga36_zero_is_mute_and_the_switches_come_back_on(daemon_exe, tmp_path):
    # J1 (2026-11-18): the Headphone and DAC switches were found off in a game. Any step
    # above 0% turns both on again; 0% switches only the Headphone off (mute)
    d = _ga36(daemon_exe, tmp_path)
    try:
        c = d.client()
        d.levels.mkdir()
        (d.levels / "level-speaker").write_text("10\n")
        d.ctl("DAC", 160, sw="off")
        d.ctl("Headphone", 40, lim="0 - 63", sw="off")
        _vol(d, "KEY_VOLUMEDOWN", c)
        assert d.ctl_state("Headphone") == (15, "on") and d.ctl_state("DAC") == (160, "on")
        _vol(d, "KEY_VOLUMEDOWN", c)
        assert d.ctl_state("Headphone") == (0, "off"), "0% is mute: minimum and switch off"
        assert d.ctl_state("DAC") == (160, "on")
        assert d.level() == "0\n"
        assert d.ra.recv(64) == b"LUME_LEVEL right 5 4db3ff"
        assert d.ra.recv(64) == b"LUME_LEVEL right 0 4db3ff"
        _vol(d, "KEY_VOLUMEDOWN", c)   # at the bottom it stays muted
        assert d.ctl_state("Headphone") == (0, "off") and d.level() == "0\n"
        _vol(d, "KEY_VOLUMEUP", c)
        assert d.ctl_state("Headphone") == (15, "on") and d.level() == "5\n"
    finally:
        d.stop()


def test_ga36_speaker_amplifier_is_off_at_zero_and_on_above(daemon_exe, tmp_path):
    # task 7.5: at 0% the Speaker (amplifier) switch goes off with the Headphone, at 5% both on
    d = _ga36(daemon_exe, tmp_path)
    try:
        c = d.client()
        d.levels.mkdir()
        (d.levels / "level-speaker").write_text("10\n")
        d.ctl("DAC", 160)
        d.ctl("Headphone", 40, lim="0 - 63")
        d.ctl("Speaker", 1, lim="0 - 1")
        _vol(d, "KEY_VOLUMEDOWN", c)   # 5%
        assert d.ctl_state("Headphone") == (15, "on") and d.ctl_state("Speaker")[1] == "on"
        _vol(d, "KEY_VOLUMEDOWN", c)   # 0%
        assert d.ctl_state("Headphone") == (0, "off") and d.ctl_state("Speaker")[1] == "off"
        _vol(d, "KEY_VOLUMEUP", c)     # 5% again: both on
        assert d.ctl_state("Headphone") == (15, "on") and d.ctl_state("Speaker")[1] == "on"
    finally:
        d.stop()


def test_ga36_full_scale_in_5_percent_steps(daemon_exe, tmp_path):
    # 20 presses from mute to the loudest clean position (54), on the raw of volume.h, and
    # a broken level file counts as no file
    d = _ga36(daemon_exe, tmp_path)
    try:
        c = d.client()
        d.levels.mkdir()
        (d.levels / "level-speaker").write_text("loud\n")
        d.ctl("DAC", 160)
        d.ctl("Headphone", 0, lim="0 - 63", sw="off")
        raws = []
        for _ in range(21):
            _vol(d, "KEY_VOLUMEUP", c)
            raws.append(d.ctl_state("Headphone")[0])
        assert raws[:3] == [15, 18, 21] and raws[9] == 36 and raws[-2:] == [54, 54]
        assert raws == sorted(raws) and d.level() == "100\n"
        assert not any(p.name.startswith(".level") for p in d.levels.iterdir()), "no temporary left"
    finally:
        d.stop()


def test_bad_mixer_scale_lines_are_refused(daemon_exe, tmp_path):
    for line in ("mixer_scale 63 0 63 1500", "mixer_scale 0 63 64 1500", "mixer_scale 0 63 63 0",
                 "mixer_scale 0 63 54 1000 nope",   # unknown curve word (task 13.2)
                 "mixer_scale 0 63 54 1000 r36s",   # the one-curve word of 13.2 is gone (13.4)
                 "mixer_scale_headphones 0 255 255 373 nope",
                 "mixer_switch on", "mixer_amp", "mixer_keep 160 on", "mixer_old DAC 0 192 160"):
        prof = tmp_path / "p.conf"
        prof.write_text(f"name Pad\nsource Pad\npassthrough\n{line}\n")
        r = subprocess.run([str(daemon_exe), "--profile", str(prof), "--test", str(tmp_path / "o")],
                           capture_output=True, text=True)
        assert r.returncode == 1 and "bad line" in r.stderr, line


def test_vm_profile_passes_the_keyboard_through(daemon_exe, tmp_path):
    kb = "AT Translated Set 2 keyboard"
    d = Daemon(daemon_exe, tmp_path, "vm", [kb])
    try:
        c = d.client()
        d.press(kb, CODES["KEY_A"])
        d.release(kb, CODES["KEY_A"])
        d.press(kb, CODES["KEY_F1"])
        d.release(kb, CODES["KEY_F1"])
        assert c.recv(16) == b"fn_tap"
        d.press(kb, CODES["KEY_F1"])
        d.press(kb, CODES["KEY_ENTER"])
        assert c.recv(16) == b"quit"
        d.release(kb, CODES["KEY_ENTER"])
        d.release(kb, CODES["KEY_F1"])
        # F1 never goes out; the hint names the gamepad buttons the keys play
        a = CODES["KEY_A"]
        assert d.keys() == [(a, 1), (a, 0)]
        d.press(kb, CODES["KEY_F1"])
        time.sleep(0.6)
        d.release(kb, CODES["KEY_F1"])
        assert _recv_all(c)[0] == HOLD_MSG
    finally:
        d.stop()


# ---- the power button and the sleep protocol (device-fixes D11, task 8.2) ----

KEY_POWER = 116
GA36_SOURCES = ["GA36-MB Gamepad", "1c22800.lradc", "axp20x-pek"]
PWR = "axp20x-pek"


def test_each_console_names_its_power_button():
    assert re.findall(r"^power (.+)$", _profile("ga36"), re.M) == ["axp20x-pek"]
    # the rk805-pwrkey driver names its input device "rk805 pwrkey"
    assert re.findall(r"^power (.+)$", _profile("r36s"), re.M) == ["rk805 pwrkey"]
    assert not re.search(r"^power ", _profile("vm"), re.M)
    # the frozen protocol: the times of lume_core::sleep
    sleep_rs = (REPO_ROOT / "lume/lume-core/src/sleep.rs").read_text()
    for name, ms in (("TAP_MAX", 1000), ("HOLD", 2000), ("CLIENT_REPLY", 2000), ("WAKE_GUARD", 1000)):
        assert re.search(rf"pub const {name}: Duration = Duration::from_secs\({ms // 1000}\);", sleep_rs), name
    for name, ms in (("POWER_TAP_MS", 1000), ("POWER_HOLD_MS", 2000), ("CLIENT_REPLY_MS", 2000),
                     ("WAKE_GUARD_MS", 1000)):
        assert re.search(rf"^#define {name} {ms}\b", SOURCE, re.M), name


@pytest.fixture
def ga36(daemon_exe, tmp_path):
    d = Daemon(daemon_exe, tmp_path, "ga36", GA36_SOURCES)
    d.sleep.mkdir()
    yield d
    d.stop()


def _tap_power(d: Daemon, source: str = PWR):
    d.press(source, KEY_POWER)
    d.release(source, KEY_POWER)


def test_a_short_power_tap_requests_the_suspension(ga36):
    # (its content tells it from a request of the idle launcher)
    c = ga36.client()
    _tap_power(ga36)
    assert ga36.requests() == ["suspend"]
    assert _recv_all(c) == [b"power_tap"]
    # nothing of the button reaches the game, not even its SYN
    assert ga36.events() == []
    c.close()


def test_power_held_two_seconds_requests_the_shutdown_once(ga36):
    c = ga36.client()
    ga36.press(PWR, KEY_POWER)
    time.sleep(2.1)
    assert ga36.requests() == ["poweroff"]
    # still held, with autorepeat: no second request nor notice
    for _ in range(3):
        ga36.send(PWR, (EV_KEY, KEY_POWER, 2), SYN)
    time.sleep(0.5)
    ga36.release(PWR, KEY_POWER)
    assert _recv_all(c) == [b"power_hold"]
    assert ga36.requests() == ["poweroff"]
    assert ga36.events() == []
    c.close()


def test_power_let_go_at_one_and_a_half_seconds_does_nothing(ga36):
    c = ga36.client()
    ga36.press(PWR, KEY_POWER)
    time.sleep(1.35)
    ga36.release(PWR, KEY_POWER)
    time.sleep(1)
    assert _recv_all(c) == []
    assert ga36.requests() == []
    c.close()


def test_a_repeated_tap_does_not_duplicate_the_request(ga36):
    c = ga36.client()
    _tap_power(ga36)
    _tap_power(ga36)   # lume-sleep has not taken the first one yet
    assert ga36.requests() == ["suspend"]
    assert _recv_all(c) == [b"power_tap"]
    # taken by lume-sleep: the next tap is a new request
    (ga36.sleep / "suspend").unlink()
    _tap_power(ga36)
    assert ga36.requests() == ["suspend"]
    assert _recv_all(c) == [b"power_tap"]
    c.close()
    assert "suspend request already pending" in ga36.stop()


def test_without_the_sleep_service_a_tap_is_one_log_line(daemon_exe, tmp_path):
    d = Daemon(daemon_exe, tmp_path, "ga36", GA36_SOURCES)
    try:
        c = d.client()
        _tap_power(d)
        assert _recv_all(c) == []
        assert not d.sleep.exists()
        c.close()
    finally:
        err = d.stop()
    assert f"no sleep service ({d.sleep} missing): power button request dropped" in err


def test_the_power_key_of_another_source_never_goes_out(r36s):
    # a profile source that also reports KEY_POWER (the VM keyboard passes everything)
    r36s.sleep.mkdir()
    c = r36s.client()
    _tap_power(r36s, "gpio-keys")
    assert _recv_all(c) == [b"power_tap"]
    assert r36s.keys() == []
    c.close()


def _clients_file(d: Daemon, seq: int, wait: float = 3.0) -> str:
    """The `clients` answer of `seq`, once it is there ("" if it never comes)."""
    for _ in range(int(wait / 0.05)):
        f = d.sleep / "clients"
        if f.exists() and f.read_text().startswith(f"suspend {seq} "):
            return f.read_text()
        time.sleep(0.05)
    return ""


def test_every_client_answering_ends_the_wait_at_once(ga36):
    a, b = ga36.client(), ga36.client()
    t0 = time.monotonic()
    ga36.phase("suspend 4")
    assert a.recv(32) == b"suspend 4" and b.recv(32) == b"suspend 4"
    a.send(b"suspend_ok 4")
    b.send(b"suspend_ok 4")
    assert _clients_file(ga36, 4) == "suspend 4 ok 2/2\n"
    assert time.monotonic() - t0 < 1.5
    assert not (ga36.sleep / ".clients.tmp").exists()
    a.close()
    b.close()


def test_a_mute_client_ends_the_wait_at_the_deadline(ga36):
    talker, mute = ga36.client(), ga36.client()
    t0 = time.monotonic()
    ga36.phase("suspend 7")
    assert talker.recv(32) == b"suspend 7" and mute.recv(32) == b"suspend 7"
    # an answer to an older sequence, then the right one twice: one counts
    talker.send(b"suspend_ok 6")
    talker.send(b"suspend_ok 7")
    talker.send(b"suspend_ok 7")
    time.sleep(0.5)
    assert not (ga36.sleep / "clients").exists(), "the mute client is still awaited"
    assert _clients_file(ga36, 7) == "suspend 7 timeout 1/2\n"
    assert 1.8 < time.monotonic() - t0 < 3
    # a late answer changes nothing
    mute.send(b"suspend_ok 7")
    time.sleep(0.2)
    assert (ga36.sleep / "clients").read_text() == "suspend 7 timeout 1/2\n"
    talker.close()
    mute.close()
    assert "suspend 7: 1 of 2 client(s) answered within 2 s" in ga36.stop()


def test_no_client_or_one_that_hangs_up_is_not_awaited(ga36):
    # the windows below stay under the daemon's 2 s wait (a client awaited by mistake would end
    # as "timeout" only after it) yet leave a loaded machine room; the "ok n/n" text is the proof
    # the folder first, as at boot: a phase already there when the daemon finds it is not acted on
    ga36.sleep.mkdir(exist_ok=True)
    time.sleep(0.3)
    ga36.phase("suspend 1")
    assert _clients_file(ga36, 1, 1.6) == "suspend 1 ok 0/0\n"
    ga36.phase("resume 1")
    stays, leaves = ga36.client(), ga36.client()
    ga36.phase("suspend 2")
    assert stays.recv(32) == b"suspend 2"
    leaves.close()
    stays.send(b"suspend_ok 2")
    assert _clients_file(ga36, 2, 1.6) == "suspend 2 ok 1/1\n"
    # a client that connects after the notice is not awaited either
    ga36.phase("resume 2")
    assert stays.recv(32) == b"resume 2"
    ga36.phase("suspend 3")
    late = ga36.client()
    assert stays.recv(32) == b"suspend 3"
    stays.send(b"suspend_ok 3")
    assert _clients_file(ga36, 3, 1.6) == "suspend 3 ok 1/1\n"
    stays.close()
    late.close()


def test_nothing_is_forwarded_asleep_and_the_resume_releases_held_keys(ga36):
    c = ga36.client()
    pad, vol = "GA36-MB Gamepad", "1c22800.lradc"
    a, b = CODES["BTN_A"], CODES["BTN_B"]
    ga36.press(pad, a)   # held in the game when the console goes to sleep
    ga36.phase("suspend 5")
    assert c.recv(32) == b"suspend 5"
    c.send(b"suspend_ok 5")
    # asleep: buttons, sticks, Fn, volume, the power button and a client's tap all dropped
    ga36.press(pad, b)
    ga36.release(pad, a)
    ga36.send(pad, (EV_ABS, 0, 900), SYN)
    ga36.press(pad, CODES["BTN_MODE"])
    ga36.release(pad, CODES["BTN_MODE"])
    ga36.press(vol, CODES["KEY_VOLUMEUP"])
    ga36.release(vol, CODES["KEY_VOLUMEUP"])
    _tap_power(ga36)
    c.send(b"tap KEY_F2")
    time.sleep(0.2)
    assert _recv_all(c) == []
    assert ga36.keys() == [(a, 1)]
    assert [e for e in ga36.events() if e[0] == EV_ABS] == []
    assert ga36.requests() == []
    assert not ga36.amixer_log.exists()
    # the resume: the held key is released, then the clients hear of it
    ga36.phase("resume 5")
    assert _recv_all(c) == [b"resume 5"]
    assert ga36.keys() == [(a, 1), (a, 0)]
    # B, pressed asleep, is let go and pressed again: a whole new press
    ga36.release(pad, b)
    ga36.press(pad, b)
    assert ga36.keys() == [(a, 1), (a, 0), (b, 1)]
    c.close()
    assert "resume 5: " in ga36.stop()


def test_the_press_that_woke_the_console_does_not_suspend_it_again(ga36):
    c = ga36.client()
    ga36.phase("suspend 8")
    ga36.press(PWR, KEY_POWER)   # the waking press, read before the resume
    ga36.phase("resume 8")
    assert _recv_all(c) == [b"suspend 8", b"resume 8"]
    # its release, then a bounce within the guard: nothing
    ga36.release(PWR, KEY_POWER)
    _tap_power(ga36)
    time.sleep(0.2)
    assert ga36.requests() == [] and _recv_all(c) == []
    # past the guard a tap suspends again
    time.sleep(1.0)
    _tap_power(ga36)
    assert ga36.requests() == ["suspend"]
    assert _recv_all(c) == [b"power_tap"]
    c.close()


def test_a_release_dropped_asleep_does_not_eat_the_next_tap(ga36):
    # the waking tap was pressed and let go while asleep: no release comes after the resume,
    # and a tap after the guard still suspends
    c = ga36.client()
    ga36.phase("suspend 9")
    _tap_power(ga36)
    ga36.phase("resume 9")
    time.sleep(1.1)
    _tap_power(ga36)
    assert ga36.requests() == ["suspend"]
    assert _recv_all(c) == [b"suspend 9", b"resume 9", b"power_tap"]
    c.close()


def test_the_sleep_folder_may_appear_after_the_daemon(daemon_exe, tmp_path):
    d = Daemon(daemon_exe, tmp_path, "ga36", GA36_SOURCES)
    try:
        c = d.client()
        d.sleep.mkdir()
        time.sleep(0.2)
        d.phase("suspend 1")
        assert c.recv(32) == b"suspend 1"
        c.send(b"suspend_ok 1")
        assert _clients_file(d, 1, 1.0) == "suspend 1 ok 1/1\n"
        d.phase("resume 1")
        assert c.recv(32) == b"resume 1"
        # the same phase seen twice is acted on once; a broken one is only logged
        d.phase("resume 1")
        # a sleep that waits for card 2: told, and the input goes on
        d.phase("wait 77")
        assert c.recv(32) == b"wait 77"
        d.phase("stay 78")
        assert c.recv(32) == b"stay 78"
        d.phase("suspend 0")
        d.phase("hibernate 2")
        assert _recv_all(c) == []
        c.close()
    finally:
        err = d.stop()
    assert 'bad phase "suspend 0"' in err and 'bad phase "hibernate 2"' in err


def test_missing_required_source_and_bad_profile(daemon_exe, tmp_path):
    r = subprocess.run([str(daemon_exe), "--profile", str(APORT / "r36s.conf"), "--test",
                        str(tmp_path / "out"), "--socket", str(tmp_path / "s")],
                       capture_output=True, text=True, timeout=10)
    assert r.returncode == 1 and 'no input device named "gpio-keys"' in r.stderr
    bad = tmp_path / "bad.conf"
    bad.write_text("name X\nsource y\nkey BTN_A NOT_A_CODE\n")
    r = subprocess.run([str(daemon_exe), "--profile", str(bad)], capture_output=True, text=True)
    assert r.returncode == 1 and "bad.conf:3: bad line" in r.stderr
    r = subprocess.run([str(daemon_exe), "--bogus"], capture_output=True, text=True)
    assert r.returncode == 2 and "usage" in r.stderr


# ---- external pads: the central button is their Fn (P-120, game-experience-tuning 15.1) ----

R36S_SOURCES = ["gpio-keys", "adc-joystick", "volume-keys"]
# an Xbox pad as the kernel's xpad shows it (the hat is the d-pad); a pad without BTN_MODE
XBOX_CAPS = ("BTN_SOUTH BTN_EAST BTN_NORTH BTN_WEST BTN_TL BTN_TR BTN_SELECT BTN_START BTN_MODE "
             "BTN_THUMBL BTN_THUMBR")
NO_MODE_CAPS = "BTN_SOUTH BTN_EAST BTN_NORTH BTN_WEST BTN_TL BTN_TR BTN_SELECT BTN_START"
MODE = CODES["BTN_MODE"]
SOUTH, EAST, START = CODES["BTN_SOUTH"], CODES["BTN_EAST"], CODES["BTN_START"]
ABS_HAT0X, ABS_HAT0Y = 0x10, 0x11
# the same chords as the built-in Fn, without the volume keys an external pad does not have
EXT_HOLD_MSG = (b"fn_hold B=app_menu R1=save_state L1=load_state Left=slot_prev Right=slot_next "
                b"Y=screenshot X=hud Start=quit")


class Pads:
    """External pads in --external DIR: <name>.caps (the codes), the FIFO <name>.ev (the pad;
    closing the writer is the unplug) and <name>.out (its clone)."""

    def __init__(self, folder):
        self.dir = folder
        self.w = {}

    def plug(self, name: str, caps: str = XBOX_CAPS, wait: float = 2.0) -> bool:
        """True once the daemon has the pad open (it only opens the pads it takes)."""
        (self.dir / f"{name}.caps").write_text(caps + "\n")
        fifo = self.dir / f"{name}.ev"
        os.mkfifo(fifo)
        end = time.monotonic() + wait
        while time.monotonic() < end:
            try:
                self.w[name] = os.open(fifo, os.O_WRONLY | os.O_NONBLOCK)
                time.sleep(0.05)
                return True
            except OSError as e:
                if e.errno != errno.ENXIO:   # no reader yet
                    raise
                time.sleep(0.02)
        return False

    def unplug(self, name: str):
        os.close(self.w.pop(name))
        (self.dir / f"{name}.ev").unlink()
        time.sleep(0.2)

    def send(self, name: str, *events):
        os.write(self.w[name], b"".join(EVENT.pack(0, 0, *e) for e in events))
        time.sleep(0.15)

    def press(self, name: str, code: int):
        self.send(name, (EV_KEY, code, 1), SYN)

    def release(self, name: str, code: int):
        self.send(name, (EV_KEY, code, 0), SYN)

    def events(self, name: str) -> list[tuple[int, int, int]]:
        out = self.dir / f"{name}.out"
        data = out.read_bytes() if out.exists() else b""
        return [EVENT.unpack_from(data, i)[2:] for i in range(0, len(data), EVENT.size)]

    def keys(self, name: str) -> list[tuple[int, int]]:
        return [(c, v) for t, c, v in self.events(name) if t == EV_KEY]

    def close_all(self):
        for fd in self.w.values():
            os.close(fd)
        self.w.clear()


def _with_pads(daemon_exe, tmp_path, board="r36s", sources=None, profile=None):
    folder = tmp_path / "pads"
    folder.mkdir()
    d = Daemon(daemon_exe, tmp_path, board, sources or R36S_SOURCES, profile=profile,
               extra_args=["--external", str(folder)])
    return d, Pads(folder)


@pytest.fixture
def ext_r36s(daemon_exe, tmp_path):
    d, pads = _with_pads(daemon_exe, tmp_path)
    assert pads.plug("pad1")
    yield d, pads
    pads.close_all()
    d.stop()


def test_the_central_button_of_an_external_pad_opens_the_lume_menu_and_never_goes_out(ext_r36s):
    d, pads = ext_r36s
    c = d.client()
    pads.press("pad1", MODE)
    pads.release("pad1", MODE)
    assert _recv_all(c) == [b"fn_tap"]
    # only the empty reports of the button's SYN, as on the built-in pad
    assert [e for e in pads.events("pad1") if e != SYN] == [] and d.events() == []
    c.close()
    assert 'external pad "pad1" taken: its central button is its Fn' in d.stop()


def test_the_other_buttons_and_axes_of_an_external_pad_reach_its_clone(ext_r36s):
    d, pads = ext_r36s
    pads.press("pad1", SOUTH)
    pads.release("pad1", SOUTH)
    pads.send("pad1", (EV_ABS, 0, 1000), (EV_ABS, ABS_HAT0X, -1), SYN)
    assert pads.events("pad1") == [(EV_KEY, SOUTH, 1), SYN, (EV_KEY, SOUTH, 0), SYN,
                                   (EV_ABS, 0, 1000), (EV_ABS, ABS_HAT0X, -1), SYN]
    # nothing of the external pad goes to the built-in virtual gamepad (player 1)
    assert d.events() == []


@pytest.mark.parametrize("button,action", [("BTN_EAST", b"app_menu"), ("BTN_TR", b"save_state"),
                                           ("BTN_TL", b"load_state"), ("BTN_WEST", b"screenshot"),
                                           ("BTN_NORTH", b"hud"), ("BTN_START", b"quit")])
def test_central_button_chords_of_an_external_pad(ext_r36s, button, action):
    # B (BTN_EAST on an Xbox pad) opens the RetroArch menu, Start ends the game
    d, pads = ext_r36s
    c = d.client()
    code = CODES[button]
    pads.press("pad1", MODE)
    pads.press("pad1", code)
    pads.send("pad1", (EV_KEY, code, 2), SYN)   # autorepeat: swallowed too
    pads.release("pad1", code)
    pads.release("pad1", MODE)
    assert _recv_all(c) == [action]   # no fn_tap after a chord
    assert pads.keys("pad1") == [] and d.keys() == []
    # a key out of the table is reserved; let go of the central button, the keys work again
    pads.press("pad1", MODE)
    pads.press("pad1", SOUTH)
    pads.release("pad1", SOUTH)
    pads.release("pad1", MODE)
    pads.press("pad1", SOUTH)
    assert _recv_all(c) == [] and pads.keys("pad1") == [(SOUTH, 1)]
    c.close()


def test_the_hat_of_an_external_pad_changes_the_slot_with_its_central_button(ext_r36s):
    # launcher-adjustments 12.3: the hat is the d-pad of these pads; with the central button
    # held, left/right are Fn+◀▶ (the save state slot) and up/down are reserved; the hat's way
    # back to the middle never reaches the game
    d, pads = ext_r36s
    c = d.client()
    pads.press("pad1", MODE)
    for x in (-1, 0, 1, 0):
        pads.send("pad1", (EV_ABS, ABS_HAT0X, x), SYN)
    pads.send("pad1", (EV_ABS, ABS_HAT0Y, -1), SYN)
    pads.send("pad1", (EV_ABS, ABS_HAT0Y, 0), SYN)
    pads.release("pad1", MODE)
    assert _recv_all(c) == [b"slot_prev", b"slot_next"]   # no fn_tap after the chords
    assert [e for e in pads.events("pad1") if e[0] == EV_ABS] == []
    # without the central button the hat is the game's again
    pads.send("pad1", (EV_ABS, ABS_HAT0X, 1), SYN)
    assert [e for e in pads.events("pad1") if e[0] == EV_ABS] == [(EV_ABS, ABS_HAT0X, 1)]
    assert _recv_all(c) == []
    c.close()


def test_holding_the_central_button_of_an_external_pad_shows_the_hint(ext_r36s):
    d, pads = ext_r36s
    c = d.client()
    pads.press("pad1", MODE)
    time.sleep(0.6)
    pads.release("pad1", MODE)
    assert _recv_all(c) == [EXT_HOLD_MSG, b"fn_release"]
    # held, then a chord: the hint goes away first
    pads.press("pad1", MODE)
    time.sleep(0.6)
    pads.press("pad1", START)
    pads.release("pad1", START)
    pads.release("pad1", MODE)
    assert _recv_all(c) == [EXT_HOLD_MSG, b"fn_release", b"quit"]
    assert pads.keys("pad1") == []
    c.close()


def test_two_external_pads_and_the_built_in_one_each_have_their_own_fn(daemon_exe, tmp_path):
    # a long hold time, so no hint gets in the way of the overlapping gestures
    prof = tmp_path / "r36s.conf"
    prof.write_text(_profile("r36s").replace("fn_hold_ms 500", "fn_hold_ms 3000"))
    run = tmp_path / "run"
    run.mkdir()
    d, pads = _with_pads(daemon_exe, run, profile=prof)
    try:
        assert pads.plug("pad1") and pads.plug("pad2")
        c = d.client()
        d.press("gpio-keys", FN)             # the built-in Fn held all along
        pads.press("pad2", SOUTH)            # pad 2 plays on: its Fn is not held
        pads.release("pad2", SOUTH)
        pads.press("pad1", MODE)             # pad 1: central + Start ends the game
        pads.press("pad1", START)
        pads.release("pad1", START)
        pads.release("pad1", MODE)
        d.release("gpio-keys", FN)           # the built-in Fn made no chord: a tap
        assert _recv_all(c) == [b"quit", b"fn_tap"]
        assert pads.keys("pad2") == [(SOUTH, 1), (SOUTH, 0)]
        assert pads.keys("pad1") == [] and d.keys() == []
        # the central button of pad 1 held makes no chord of the built-in keys nor of pad 2's
        pads.press("pad1", MODE)
        d.press("gpio-keys", CODES["BTN_TRIGGER_HAPPY2"])
        pads.press("pad2", START)
        assert _recv_all(c) == []
        assert d.keys() == [(START, 1)] and pads.keys("pad2")[-1] == (START, 1)
        pads.release("pad1", MODE)
        assert _recv_all(c) == [b"fn_tap"]
        # the built-in chords are unchanged with the pads in
        d.release("gpio-keys", CODES["BTN_TRIGGER_HAPPY2"])
        d.press("gpio-keys", FN)
        d.press("gpio-keys", CODES["BTN_SOUTH"])
        d.release("gpio-keys", CODES["BTN_SOUTH"])
        d.release("gpio-keys", FN)
        assert _recv_all(c) == [b"app_menu"]
        c.close()
    finally:
        pads.close_all()
        d.stop()


def test_an_external_pad_unplugged_mid_gesture_leaves_nothing_stuck(ext_r36s):
    d, pads = ext_r36s
    c = d.client()
    pads.press("pad1", SOUTH)                     # held in the game
    pads.send("pad1", (EV_ABS, ABS_HAT0Y, 1), SYN)  # d-pad down held
    pads.press("pad1", MODE)
    time.sleep(0.6)                               # the hint is on the screen
    pads.unplug("pad1")
    assert _recv_all(c) == [EXT_HOLD_MSG, b"fn_release"]
    assert pads.events("pad1")[-4:] == [(EV_KEY, SOUTH, 0), SYN, (EV_ABS, ABS_HAT0Y, 0), SYN]
    time.sleep(0.6)
    assert _recv_all(c) == []                     # no timer of the gone pad
    # plugged again: a new pad, with its own Fn
    assert pads.plug("pad1")
    assert pads.events("pad1") == []
    pads.press("pad1", MODE)
    pads.release("pad1", MODE)
    assert _recv_all(c) == [b"fn_tap"]
    c.close()
    err = d.stop()
    assert 'external pad "pad1" gone' in err
    assert err.count('external pad "pad1" taken') == 2


def test_a_pad_without_a_central_button_is_left_to_the_games(daemon_exe, tmp_path):
    d, pads = _with_pads(daemon_exe, tmp_path)
    try:
        # never opened (the real one is neither grabbed nor hidden): no clone, no Fn
        assert not pads.plug("plain", NO_MODE_CAPS, wait=0.5)
        assert not (pads.dir / "plain.out").exists()
    finally:
        pads.close_all()
        err = d.stop()
    assert "plain" not in err


def test_a_capture_turns_an_external_pad_into_nav(ext_r36s):
    d, pads = ext_r36s
    c = d.client()
    pads.press("pad1", SOUTH)                         # held in the game
    pads.send("pad1", (EV_ABS, ABS_HAT0X, 1), SYN)    # d-pad right held
    c.send(b"capture on")
    time.sleep(0.15)
    # released at once on the clone: nothing stays stuck in the game
    assert pads.events("pad1")[-4:] == [(EV_KEY, SOUTH, 0), SYN, (EV_ABS, ABS_HAT0X, 0), SYN]
    before = len(pads.events("pad1"))
    pads.send("pad1", (EV_ABS, ABS_HAT0X, 0), SYN, (EV_ABS, ABS_HAT0Y, -1), SYN,
              (EV_ABS, ABS_HAT0Y, 0), SYN, (EV_ABS, 0, 900), SYN)
    pads.release("pad1", SOUTH)
    pads.press("pad1", SOUTH)
    pads.release("pad1", SOUTH)
    pads.press("pad1", EAST)
    pads.release("pad1", EAST)
    # BTN_SOUTH is BTN_A, BTN_EAST is BTN_B
    assert _recv_all(c) == [b"nav up", b"nav a", b"nav b"]
    # the central button still works: central + Start quits
    pads.press("pad1", MODE)
    pads.press("pad1", START)
    pads.release("pad1", START)
    pads.release("pad1", MODE)
    assert _recv_all(c) == [b"quit"]
    assert [e for e in pads.events("pad1")[before:] if e != SYN] == []
    c.send(b"capture off")
    time.sleep(0.1)
    pads.press("pad1", SOUTH)
    assert pads.keys("pad1")[-1] == (SOUTH, 1)
    c.close()


def test_an_external_pad_is_dropped_asleep_and_let_go_at_the_resume(ext_r36s):
    d, pads = ext_r36s
    d.sleep.mkdir()
    time.sleep(0.2)
    c = d.client()
    pads.press("pad1", SOUTH)        # held when the console goes to sleep
    d.phase("suspend 3")
    assert c.recv(32) == b"suspend 3"
    c.send(b"suspend_ok 3")
    pads.press("pad1", EAST)
    pads.press("pad1", MODE)
    pads.release("pad1", MODE)
    assert _recv_all(c) == []
    assert pads.keys("pad1") == [(SOUTH, 1)]
    d.phase("resume 3")
    assert _recv_all(c) == [b"resume 3"]
    assert pads.keys("pad1") == [(SOUTH, 1), (SOUTH, 0)]
    c.close()


def test_the_vm_keyboard_profile_gives_external_pads_the_gamepad_chords(daemon_exe, tmp_path):
    d, pads = _with_pads(daemon_exe, tmp_path, board="vm", sources=["AT Translated Set 2 keyboard"])
    try:
        assert pads.plug("pad1")
        c = d.client()
        pads.press("pad1", MODE)
        pads.press("pad1", START)
        pads.release("pad1", START)
        pads.release("pad1", MODE)
        pads.press("pad1", MODE)
        time.sleep(0.6)
        pads.release("pad1", MODE)
        assert _recv_all(c) == [b"quit", EXT_HOLD_MSG, b"fn_release"]
        c.close()
    finally:
        pads.close_all()
        d.stop()


def test_probe_takes_only_external_pads_and_the_rule_hides_them(daemon_exe, tmp_path):
    # not an input device: not taken (the real test is external_pad(), shared with the daemon)
    f = tmp_path / "f"
    f.write_text("")
    for path in (f, tmp_path / "none"):
        r = subprocess.run([str(daemon_exe), "--probe", str(path)], capture_output=True, text=True)
        assert r.returncode == 1 and r.stdout == ""
    rule = [line for line in (APORT / "61-lume-input.rules").read_text().splitlines()
            if "--probe" in line and not line.startswith("#")]
    assert len(rule) == 1
    for part in ('KERNEL=="event[0-9]*"', 'ACTION!="remove"', 'ENV{ID_INPUT_JOYSTICK}=="1"',
                 'ATTRS{id/bustype}=="0003|0005"', 'DEVPATH!="/devices/virtual/*"',
                 'PROGRAM=="/usr/bin/lume-input --probe $devnode"', 'ENV{ID_INPUT_JOYSTICK}=""'):
        assert part in rule[0], part
    # the daemon's own test: USB or Bluetooth, never one of its clones, BTN_MODE and a pad button
    assert '#define EXT_PHYS "lume-input/fn"' in SOURCE
    assert "(bus == BUS_USB || bus == BUS_BLUETOOTH) && strcmp(phys, EXT_PHYS) != 0" in SOURCE
    assert "bit_set(keys, BTN_MODE)" in SOURCE


# ---- the gptokeyb role (game-experience-tuning 18.3a, D18-a) ----
# The client (gptk.c) hands a port's .gptk to the daemon; in --test mode the keyboard of the
# mapping is the file OUT.gptk (appended across mappings).

EV_REL = 2
K = {"ESC": 1, "ENTER": 28, "SPACE": 57, "C": 46, "LEFTCTRL": 29, "W": 17, "S": 31, "Z": 44,
     "X": 45, "F4": 62, "LEFTALT": 56}
R36S_A, R36S_B = CODES["BTN_B"], CODES["BTN_A"]        # sources: BTN_EAST is A, BTN_SOUTH is B
R36S_SELECT, R36S_START = CODES["BTN_TRIGGER_HAPPY1"], CODES["BTN_TRIGGER_HAPPY2"]


@pytest.fixture(scope="module")
def gptk_exe(tmp_path_factory):
    if CC is None:
        pytest.skip("no C compiler")
    exe = tmp_path_factory.mktemp("gptk") / "gptokeyb"
    r = subprocess.run([CC, "-Wall", "-Wextra", "-Werror", "-o", str(exe), str(APORT / "gptk.c")],
                       capture_output=True, text=True)
    assert r.returncode == 0, r.stderr
    return exe


def _kbd(d: Daemon) -> list[tuple[int, int, int]]:
    f = d.dir / "out.gptk"
    if not f.exists():
        return []
    data = f.read_bytes()
    return [EVENT.unpack_from(data, i)[2:] for i in range(0, len(data), EVENT.size)]


def _kbd_keys(d: Daemon) -> list[tuple[int, int]]:
    return [(c, v) for t, c, v in _kbd(d) if t == EV_KEY]


def _load(d: Daemon, exe, text: str | None, *args: str, name: str = "port.gptk") -> subprocess.Popen:
    """Starts the client as a port script does ("$GPTOKEYB app -c file &") and waits for the
    daemon to switch the mapping on."""
    cmd = [str(exe), *args]
    if text is not None:
        f = d.dir / name
        f.write_text(text)
        cmd += ["-c", str(f)]
    proc = subprocess.Popen(cmd, env={**os.environ, "LUME_INPUT_SOCKET": str(d.sock)},
                            stderr=subprocess.PIPE, text=True)
    time.sleep(0.4)
    return proc


def _end(proc: subprocess.Popen):
    proc.terminate()
    proc.wait(timeout=5)
    time.sleep(0.2)


def test_aport_builds_and_installs_the_gptokeyb_client():
    apkbuild = (APORT / "APKBUILD").read_text()
    assert "gptk.c" in apkbuild.split("source=", 1)[1].split('"', 2)[1]
    assert "-o gptokeyb gptk.c" in apkbuild
    assert '"$pkgdir"/usr/libexec/lume/gptokeyb' in apkbuild
    digest = hashlib.sha512((APORT / "gptk.c").read_bytes()).hexdigest()
    assert f"{digest}  gptk.c" in apkbuild
    # only lume-input writes /dev/uinput: no rule opens it to the games (D18-b not needed)
    assert "uinput" not in (APORT / "61-lume-input.rules").read_text()
    assert "uinput" not in (APORT / "gptk.c").read_text().split("*/", 1)[1]


def test_a_gptk_mapping_turns_a_button_into_a_key_and_keeps_the_pad(r36s, gptk_exe):
    proc = _load(r36s, gptk_exe, "# a comment\na = space\nb = c\nb = add_ctrl\n", "-1", "game.bin")
    r36s.press("gpio-keys", R36S_A)
    r36s.release("gpio-keys", R36S_A)
    r36s.press("gpio-keys", R36S_B)
    r36s.release("gpio-keys", R36S_B)
    assert _kbd_keys(r36s) == [(K["SPACE"], 1), (K["SPACE"], 0),
                               (K["LEFTCTRL"], 1), (K["C"], 1), (K["C"], 0), (K["LEFTCTRL"], 0)]
    # the virtual gamepad still gets its buttons (gptokeyb never grabbed the pad)
    assert r36s.keys() == [(CODES["BTN_A"], 1), (CODES["BTN_A"], 0),
                           (CODES["BTN_B"], 1), (CODES["BTN_B"], 0)]
    _end(proc)
    err = r36s.stop()
    assert "gptokeyb mapping on (3 line(s), 0 ignored, kill app, hotkey back)" in err
    assert "gptokeyb mapping off (client gone, 0 key(s) released)" in err


def test_unmapped_buttons_keep_the_gptokeyb_defaults(r36s, gptk_exe):
    proc = _load(r36s, gptk_exe, "a = space\n")
    r36s.press("gpio-keys", R36S_B)      # b = z by default
    r36s.release("gpio-keys", R36S_B)
    assert _kbd_keys(r36s) == [(K["Z"], 1), (K["Z"], 0)]
    _end(proc)


def test_the_fn_and_its_chords_are_never_mapped(r36s, gptk_exe):
    c = r36s.client()
    proc = _load(r36s, gptk_exe, "start = f4\nstart = add_alt\n")
    r36s.press("gpio-keys", FN)
    r36s.press("gpio-keys", R36S_START)       # Fn+Start: the system quit, as ever
    r36s.release("gpio-keys", R36S_START)
    r36s.release("gpio-keys", FN)
    r36s.press("gpio-keys", FN)                # Fn alone: the Lume menu
    r36s.release("gpio-keys", FN)
    assert _recv_all(c) == [b"quit", b"fn_tap"]
    assert _kbd(r36s) == [] and r36s.keys() == []
    # Start alone is the port's key (no kill mode here)
    r36s.press("gpio-keys", R36S_START)
    r36s.release("gpio-keys", R36S_START)
    assert _kbd_keys(r36s) == [(K["LEFTALT"], 1), (K["F4"], 1), (K["F4"], 0), (K["LEFTALT"], 0)]
    _end(proc)
    c.close()


def test_the_mapping_goes_away_with_its_client_and_lets_go_of_held_keys(r36s, gptk_exe):
    proc = _load(r36s, gptk_exe, "a = space\n")
    r36s.press("gpio-keys", R36S_A)           # held when the port ends
    _end(proc)
    assert _kbd_keys(r36s) == [(K["SPACE"], 1), (K["SPACE"], 0)]
    r36s.release("gpio-keys", R36S_A)
    r36s.press("gpio-keys", R36S_A)
    r36s.release("gpio-keys", R36S_A)
    assert _kbd_keys(r36s) == [(K["SPACE"], 1), (K["SPACE"], 0)], "no mapping after the client"
    assert r36s.keys()[-2:] == [(CODES["BTN_A"], 1), (CODES["BTN_A"], 0)]
    assert "gptokeyb mapping off (client gone, 1 key(s) released)" in r36s.stop()


def test_two_loads_in_a_row_the_newer_one_wins(r36s, gptk_exe):
    first = _load(r36s, gptk_exe, "a = space\n", name="one.gptk")
    second = _load(r36s, gptk_exe, "a = enter\n", name="two.gptk")
    assert first.wait(timeout=3) == 0, "the replaced client ends by itself"
    r36s.press("gpio-keys", R36S_A)
    r36s.release("gpio-keys", R36S_A)
    assert _kbd_keys(r36s) == [(K["ENTER"], 1), (K["ENTER"], 0)]
    _end(second)
    # and again after the second one ended: a third port loads its own
    third = _load(r36s, gptk_exe, "a = x\n", name="three.gptk")
    r36s.press("gpio-keys", R36S_A)
    r36s.release("gpio-keys", R36S_A)
    assert _kbd_keys(r36s)[2:] == [(K["X"], 1), (K["X"], 0)]
    _end(third)
    err = r36s.stop()
    assert "gptokeyb mapping off (replaced by a newer one" in err
    assert err.count("gptokeyb mapping on") == 3


def test_hotkey_is_held_back_and_combines_and_kill_mode_quits(r36s, gptk_exe):
    # kill mode without an app name ("" as pkill -f '' ends everything): the system quit
    c = r36s.client()
    proc = _load(r36s, gptk_exe, "back = esc\na_hk = f4\nstart = enter\n", "-1", "")
    # hotkey alone: its own key, pressed and let go when it is let go
    r36s.press("gpio-keys", R36S_SELECT)
    assert _kbd_keys(r36s) == []
    r36s.release("gpio-keys", R36S_SELECT)
    assert _kbd_keys(r36s) == [(K["ESC"], 1), (K["ESC"], 0)]
    # hotkey + A: the a_hk key, and no esc
    r36s.press("gpio-keys", R36S_SELECT)
    r36s.press("gpio-keys", R36S_A)
    r36s.release("gpio-keys", R36S_A)
    r36s.release("gpio-keys", R36S_SELECT)
    assert _kbd_keys(r36s)[2:] == [(K["F4"], 1), (K["F4"], 0)]
    # Start alone in kill mode: held back too, then its key
    r36s.press("gpio-keys", R36S_START)
    r36s.release("gpio-keys", R36S_START)
    assert _kbd_keys(r36s)[4:] == [(K["ENTER"], 1), (K["ENTER"], 0)]
    assert _recv_all(c) == []
    # hotkey + Start: the system quit, no key
    r36s.press("gpio-keys", R36S_SELECT)
    r36s.press("gpio-keys", R36S_START)
    r36s.release("gpio-keys", R36S_START)
    r36s.release("gpio-keys", R36S_SELECT)
    assert _recv_all(c) == [b"quit"]
    assert len(_kbd_keys(r36s)) == 6
    _end(proc)
    c.close()
    assert "gptokeyb hotkey+start: quit" in r36s.stop()


def test_without_kill_mode_hotkey_start_is_no_quit(r36s, gptk_exe):
    c = r36s.client()
    proc = _load(r36s, gptk_exe, "back = esc\nstart = enter\n")
    r36s.press("gpio-keys", R36S_SELECT)
    r36s.press("gpio-keys", R36S_START)
    r36s.release("gpio-keys", R36S_START)
    r36s.release("gpio-keys", R36S_SELECT)
    assert _recv_all(c) == []
    assert _kbd_keys(r36s) == [(K["ENTER"], 1), (K["ENTER"], 0), (K["ESC"], 1), (K["ESC"], 0)]
    _end(proc)
    c.close()


def test_a_stick_as_keys(r36s, gptk_exe):
    proc = _load(r36s, gptk_exe, "left_analog_up = w\nleft_analog_down = s\ndeadzone = 15000\n")
    r36s.send(ADC, (EV_ABS, 1, 0), SYN)        # up, full
    r36s.send(ADC, (EV_ABS, 1, 511), SYN)      # back to the centre
    r36s.send(ADC, (EV_ABS, 1, 1023), SYN)     # down
    r36s.send(ADC, (EV_ABS, 1, 600), SYN)      # inside the dead zone: let go
    assert _kbd_keys(r36s) == [(K["W"], 1), (K["W"], 0), (K["S"], 1), (K["S"], 0)]
    # the stick still reaches the pad
    assert [v for t, c, v in r36s.events() if t == EV_ABS and c == 1] == [0, 511, 1023, 600]
    _end(proc)


def test_a_stick_as_the_mouse(r36s, gptk_exe):
    proc = _load(r36s, gptk_exe, "left_analog_up = mouse_movement_up\nmouse_scale = 64\n"
                 "mouse_delay = 20\ndeadzone_x = 1000\ndeadzone_y = 1000\n")
    r36s.send(ADC, (EV_ABS, 0, 1023), SYN)     # right, full: 32767 / 64 = 511 per tick
    time.sleep(0.2)
    r36s.send(ADC, (EV_ABS, 0, 511), SYN)
    moves = [(c, v) for t, c, v in _kbd(r36s) if t == EV_REL]
    assert len(moves) >= 4 and set(moves) == {(0, 511)}
    time.sleep(0.2)
    assert [(c, v) for t, c, v in _kbd(r36s) if t == EV_REL] == moves, "still once centred"
    assert _kbd_keys(r36s) == []               # no wasd while the stick is the mouse
    _end(proc)


def test_the_dpad_as_the_mouse_and_mouse_buttons(r36s, gptk_exe):
    proc = _load(r36s, gptk_exe, "up = mouse_movement_up\ndpad_mouse_step = 7\nmouse_delay = 20\n"
                 "a = mouse_left\n")
    r36s.press("gpio-keys", CODES["BTN_DPAD_LEFT"])
    time.sleep(0.1)
    r36s.release("gpio-keys", CODES["BTN_DPAD_LEFT"])
    r36s.press("gpio-keys", R36S_A)
    r36s.release("gpio-keys", R36S_A)
    moves = {(c, v) for t, c, v in _kbd(r36s) if t == EV_REL}
    assert moves == {(0, -7)}
    assert _kbd_keys(r36s) == [(0x110, 1), (0x110, 0)]   # BTN_LEFT; no arrow key
    _end(proc)


def test_a_capture_and_the_sleep_let_go_of_the_mapped_keys(ga36, gptk_exe):
    pad = "GA36-MB Gamepad"
    proc = _load(ga36, gptk_exe, "a = space\n")
    menu = ga36.client()
    ga36.press(pad, CODES["BTN_A"])
    menu.send(b"capture on")
    time.sleep(0.15)
    assert _kbd_keys(ga36) == [(K["SPACE"], 1), (K["SPACE"], 0)]
    ga36.release(pad, CODES["BTN_A"])
    ga36.press(pad, CODES["BTN_A"])            # captured: nav, no key
    ga36.release(pad, CODES["BTN_A"])
    menu.send(b"capture off")
    time.sleep(0.15)
    assert len(_kbd_keys(ga36)) == 2
    # the gptokeyb client answers the sleep notice like any client
    ga36.press(pad, CODES["BTN_A"])
    ga36.phase("suspend 3")
    assert b"suspend 3" in _recv_all(menu)
    menu.send(b"suspend_ok 3")
    assert _clients_file(ga36, 3) == "suspend 3 ok 2/2\n"
    ga36.phase("resume 3")
    assert _kbd_keys(ga36)[-1] == (K["SPACE"], 0)
    _end(proc)
    menu.close()


def test_the_client_without_a_daemon_or_in_xbox360_mode_loads_nothing(gptk_exe, tmp_path):
    env = {**os.environ, "LUME_INPUT_SOCKET": str(tmp_path / "none.sock")}
    r = subprocess.run([str(gptk_exe), "-1", "app", "-c", "x.gptk"], env=env, capture_output=True,
                       text=True, timeout=5)
    assert r.returncode == 1 and "no input daemon" in r.stderr
    r = subprocess.run([str(gptk_exe), "app", "xbox360"], env=env, capture_output=True, text=True,
                       timeout=5)
    assert r.returncode == 0 and "xbox360 mode is not supported" in r.stderr


def test_gptokeyb2_ini_sections_and_the_parser_limits(daemon_exe, gptk_exe, tmp_path):
    d = Daemon(daemon_exe, tmp_path, "r36s", ["gpio-keys", ADC, "volume-keys"])
    try:
        ini = ("[config]\ndeadzone = 9000\n[controls]\na = space\nb = \"enter\"\nx = repeat\n"
               "guide = esc\nnonsense line\n[controls:alt]\na = z\n")
        proc = _load(d, gptk_exe, ini, name="port.ini")
        d.press("gpio-keys", R36S_A)
        d.release("gpio-keys", R36S_A)
        d.press("gpio-keys", R36S_B)
        d.release("gpio-keys", R36S_B)
        assert _kbd_keys(d) == [(K["SPACE"], 1), (K["SPACE"], 0), (K["ENTER"], 1), (K["ENTER"], 0)]
        _end(proc)
    finally:
        err = d.stop()
    # deadzone, a, b, x=repeat, guide, nonsense: 6 lines, repeat and the line without "=" ignored
    assert "gptokeyb mapping on (6 line(s), 2 ignored" in err


def test_raw_protocol_needs_a_begin_and_a_long_line_is_safe(r36s):
    c = r36s.client()
    c.send(b"gptk_on kill")
    time.sleep(0.1)
    c.send(b"gptk_begin")
    c.send(b"gptk_line " + b"a" * 240 + b" = space")
    c.send(b"gptk_line a =")
    c.send(b"gptk_on hotkey=guide")
    time.sleep(0.2)
    r36s.press("gpio-keys", R36S_A)              # "a =" unassigned it
    r36s.release("gpio-keys", R36S_A)
    r36s.press("gpio-keys", R36S_SELECT)         # no hotkey: back is a plain key
    r36s.release("gpio-keys", R36S_SELECT)
    assert _kbd_keys(r36s) == [(K["ESC"], 1), (K["ESC"], 0)]
    c.send(b"gptk_off")
    time.sleep(0.15)
    err = r36s.stop()
    assert "gptokeyb mapping refused: no gptk_begin from this client" in err
    assert "hotkey none" in err and "gptokeyb mapping off (asked" in err


# ---- gptokeyb's kill (game-experience-tuning D19-d, task 18.7a) ----
# "-1 <app>": hotkey+start ends that app only (SIGTERM, up to 3 s, SIGKILL) and the port's
# script goes on; Fn+Start still ends the whole port.

def _kill_port(d: Daemon, exe, app_body: str) -> tuple[subprocess.Popen, object]:
    """A port in the PortMaster template: "$GPTOKEYB <app> -c port.gptk &", the app, then the
    script's own cleanup (after.txt). The app's name is unique to this test."""
    app = d.dir / f"lumekillapp{os.getpid()}"
    app.write_text("#!/bin/sh\n" + app_body)
    app.chmod(0o755)
    (d.dir / "port.gptk").write_text("start = enter\n")
    script = d.dir / "port.sh"
    script.write_text(f'"{exe}" -1 {app.name} -c "{d.dir}/port.gptk" &\n'
                      f'"{app}"\n'
                      f'echo after > "{d.dir}/after.txt"\n'
                      'wait\n')
    proc = subprocess.Popen(["sh", str(script)], cwd=d.dir, stderr=subprocess.PIPE, text=True,
                            env={**os.environ, "LUME_INPUT_SOCKET": str(d.sock)})
    time.sleep(0.5)
    return proc, d.dir / "after.txt"


APP_LOOP = "while :; do sleep 0.1; done\n"   # no long child left holding the test's pipes


def test_gptokeyb_kill_ends_only_the_app_and_the_script_goes_on(r36s, gptk_exe):
    menu = r36s.client()
    proc, after = _kill_port(r36s, gptk_exe, APP_LOOP)
    assert not after.exists()
    r36s.press("gpio-keys", R36S_SELECT)
    r36s.press("gpio-keys", R36S_START)
    r36s.release("gpio-keys", R36S_START)
    r36s.release("gpio-keys", R36S_SELECT)
    assert proc.wait(timeout=5) == 0, "the script ended by itself, after its cleanup"
    assert after.read_text() == "after\n"
    assert _recv_all(menu) == [], "no system quit: lume-run does not end the port"
    assert "[GPTK]: Killing: lumekillapp" in proc.stderr.read()
    menu.close()
    err = r36s.stop()
    assert "gptokeyb hotkey+start: the port's app is ended" in err
    assert "gptokeyb mapping on (1 line(s), 0 ignored, kill app" in err
    assert "gptokeyb mapping off (client gone" in err


def test_gptokeyb_kill_forces_an_app_that_ignores_sigterm_after_3_s(r36s, gptk_exe):
    proc, after = _kill_port(r36s, gptk_exe, "trap '' TERM\nwhile :; do sleep 0.1; done\n")
    start = time.monotonic()
    r36s.press("gpio-keys", R36S_SELECT)
    r36s.press("gpio-keys", R36S_START)
    assert proc.wait(timeout=8) == 0
    assert 2.8 <= time.monotonic() - start < 6
    assert after.exists()
    assert "[GPTK]: Forcefully Killing: lumekillapp" in proc.stderr.read()


def test_fn_start_still_ends_the_whole_port_with_a_kill_mapping(r36s, gptk_exe):
    menu = r36s.client()
    proc, after = _kill_port(r36s, gptk_exe, APP_LOOP)
    r36s.press("gpio-keys", FN)
    r36s.press("gpio-keys", R36S_START)
    r36s.release("gpio-keys", R36S_START)
    r36s.release("gpio-keys", FN)
    assert _recv_all(menu) == [b"quit"]          # lume-run ends the cgroup (not in this test)
    assert proc.poll() is None and not after.exists(), "gptokeyb killed nothing"
    # the port's own hotkey+start then ends the app, as before
    r36s.press("gpio-keys", R36S_SELECT)
    r36s.press("gpio-keys", R36S_START)
    assert proc.wait(timeout=5) == 0 and after.exists()
    menu.close()


# ---- the ArkOS persona (game-experience-tuning D19, task 18.7a) ----
# While a port's connection holds it, the built-in pad goes out as ArkOS's "GO-Super Gamepad"
# (in --test mode: OUT.persona, described in OUT.persona.dev); the board's pad comes back when
# the last holder is gone.

PERSONA_KEYS = {  # the board's code (the label) -> ArkOS's code (the R36S DTS of dArkOS)
    "BTN_A": "BTN_EAST", "BTN_B": "BTN_SOUTH", "BTN_X": "BTN_NORTH", "BTN_Y": "BTN_WEST",
    "BTN_TL": "BTN_TL", "BTN_TR": "BTN_TR", "BTN_TL2": "BTN_TL2", "BTN_TR2": "BTN_TR2",
    "BTN_DPAD_UP": "BTN_DPAD_UP", "BTN_DPAD_DOWN": "BTN_DPAD_DOWN", "BTN_DPAD_LEFT": "BTN_DPAD_LEFT",
    "BTN_DPAD_RIGHT": "BTN_DPAD_RIGHT", "BTN_SELECT": "BTN_TRIGGER_HAPPY1",
    "BTN_START": "BTN_TRIGGER_HAPPY2", "BTN_THUMBL": "BTN_TRIGGER_HAPPY3",
    "BTN_THUMBR": "BTN_TRIGGER_HAPPY4", "BTN_MODE": "BTN_TRIGGER_HAPPY5"}
PERSONA_DB = ("190000004b4800000011000000010000,GO-Super Gamepad,a:b1,b:b0,back:b12,dpdown:b9,"
              "dpleft:b10,dpright:b11,dpup:b8,guide:b16,leftshoulder:b4,leftstick:b14,"
              "lefttrigger:b6,leftx:a0,lefty:a1,rightshoulder:b5,rightstick:b15,righttrigger:b7,"
              "rightx:a2,righty:a3,start:b13,x:b2,y:b3,platform:Linux,")


@pytest.fixture(scope="module")
def persona_exe(tmp_path_factory):
    if CC is None:
        pytest.skip("no C compiler")
    exe = tmp_path_factory.mktemp("persona") / "lume-persona"
    r = subprocess.run([CC, "-Wall", "-Wextra", "-Werror", "-o", str(exe), str(APORT / "persona.c")],
                       capture_output=True, text=True)
    assert r.returncode == 0, r.stderr
    return exe


def _persona_dev(d: Daemon) -> dict:
    lines = (d.dir / "out.persona.dev").read_text().splitlines()
    dev = {"key": [], "abs": []}
    for line in lines:
        word, rest = line.split(" ", 1)
        if word in ("key", "abs"):
            dev[word].append(tuple(int(x, 0) for x in rest.split()))
        else:
            dev[word] = rest
    return dev


def _pevents(d: Daemon) -> list[tuple[int, int, int]]:
    f = d.dir / "out.persona"
    data = f.read_bytes() if f.exists() else b""
    return [EVENT.unpack_from(data, i)[2:] for i in range(0, len(data), EVENT.size)]


def _pkeys(d: Daemon) -> list[tuple[int, int]]:
    return [(c, v) for t, c, v in _pevents(d) if t == EV_KEY]


def _persona_on(d: Daemon) -> socket.socket:
    c = d.client()
    c.send(b"persona arkos")
    assert c.recv(64) == b"persona_on arkos"
    return c


def _sdl_index(keys: list[int]) -> dict[int, int]:
    """SDL's Linux joystick numbering: BTN_JOYSTICK (0x120) up to KEY_MAX, then BTN_MISC up to
    BTN_JOYSTICK."""
    order = sorted(k for k in keys if k >= 0x120) + sorted(k for k in keys if 0x100 <= k < 0x120)
    return {k: i for i, k in enumerate(order)}


def test_the_persona_is_the_arkos_pad_and_has_no_keyboard_keys(r36s):
    c = _persona_on(r36s)
    dev = _persona_dev(r36s)
    assert dev["name"] == "GO-Super Gamepad"
    assert dev["id"] == "0x19 0x484b 0x1100 0x100"           # BUS_HOST, the DTS product/revision
    assert dev["phys"] == "odroidgo3-joypad/input0"
    keys = sorted(k for (k,) in dev["key"])
    assert keys == sorted(CODES[v] for v in PERSONA_KEYS.values())
    assert all(k >= 0x100 for k in keys), "no KEY_* on the ArkOS pad"
    assert dev["abs"] == [(0, -1800, 1800, 32, 32), (1, -1800, 1800, 32, 32),
                          (3, -1800, 1800, 32, 32), (4, -1800, 1800, 32, 32)]
    # the raw SDL indices of PortMaster's line for it
    idx = _sdl_index(keys)
    db = dict(kv.split(":") for kv in PERSONA_DB.split(",")[2:-2])
    by_label = {"a": "BTN_EAST", "b": "BTN_SOUTH", "x": "BTN_NORTH", "y": "BTN_WEST",
                "leftshoulder": "BTN_TL", "rightshoulder": "BTN_TR", "lefttrigger": "BTN_TL2",
                "righttrigger": "BTN_TR2", "dpup": "BTN_DPAD_UP", "dpdown": "BTN_DPAD_DOWN",
                "dpleft": "BTN_DPAD_LEFT", "dpright": "BTN_DPAD_RIGHT", "back": "BTN_TRIGGER_HAPPY1",
                "start": "BTN_TRIGGER_HAPPY2", "leftstick": "BTN_TRIGGER_HAPPY3",
                "rightstick": "BTN_TRIGGER_HAPPY4", "guide": "BTN_TRIGGER_HAPPY5"}
    for label, code in by_label.items():
        assert db[label] == f"b{idx[CODES[code]]}", label
    assert _recv_all(c) == [], "the persona's connection is never written to"
    c.close()


def test_the_persona_sends_the_arkos_codes_by_label_and_the_board_pad_comes_back(r36s):
    c = _persona_on(r36s)
    sources = [k for k in _keymap("r36s") if k != "BTN_TRIGGER_HAPPY5"]
    for src in sources:
        r36s.press("gpio-keys", CODES[src])
        r36s.release("gpio-keys", CODES[src])
    # on the R36S the ArkOS codes are the DTS codes of the buttons themselves
    want = []
    for src in sources:
        want += [(CODES[src], 1), (CODES[src], 0)]
    assert _pkeys(r36s) == want
    assert r36s.keys() == [], "the board's pad is gone meanwhile"
    # the sticks: the board's range (0..1023 here, centre 511) scaled to -1800..1800
    r36s.send(ADC, (EV_ABS, 0, 1023), (EV_ABS, 1, 0), (EV_ABS, 3, 511), (EV_ABS, 4, 767), SYN)
    assert [(c_, v) for t, c_, v in _pevents(r36s) if t == EV_ABS] == [
        (0, 1800), (1, -1800), (3, 0), (4, 901)]
    c.close()
    time.sleep(0.2)
    r36s.press("gpio-keys", CODES["BTN_EAST"])
    assert r36s.keys() == [(CODES["BTN_A"], 1)]
    assert len(_pkeys(r36s)) == len(want)
    err = r36s.stop()
    assert 'persona arkos on ("GO-Super Gamepad" published, 0 key(s) released)' in err
    assert "persona arkos ends (client gone)" in err
    assert 'persona off ("R36S Gamepad" published' in err


def test_ga36_takes_the_same_persona_by_label(ga36):
    pad = "GA36-MB Gamepad"
    c = _persona_on(ga36)
    for lume, arkos in PERSONA_KEYS.items():
        if lume == "BTN_MODE":
            continue
        ga36.press(pad, CODES[lume])
        ga36.release(pad, CODES[lume])
        assert _pkeys(ga36)[-2:] == [(CODES[arkos], 1), (CODES[arkos], 0)], lume
    assert ga36.keys() == []
    c.close()


def test_keys_held_when_the_persona_switches_are_let_go(r36s):
    r36s.press("gpio-keys", CODES["BTN_EAST"])           # A held on the board's pad
    c = _persona_on(r36s)
    assert r36s.keys() == [(CODES["BTN_A"], 1), (CODES["BTN_A"], 0)]
    r36s.release("gpio-keys", CODES["BTN_EAST"])         # its release goes nowhere
    r36s.press("gpio-keys", CODES["BTN_SOUTH"])          # B held on the persona
    c.close()
    time.sleep(0.2)
    assert _pkeys(r36s) == [(CODES["BTN_SOUTH"], 1), (CODES["BTN_SOUTH"], 0)]
    r36s.release("gpio-keys", CODES["BTN_SOUTH"])
    assert r36s.keys() == [(CODES["BTN_A"], 1), (CODES["BTN_A"], 0)]


def test_fn_chords_volume_and_the_menu_work_under_the_persona(r36s):
    menu = r36s.client()
    holder = _persona_on(r36s)
    r36s.press("gpio-keys", FN)
    r36s.release("gpio-keys", FN)
    r36s.press("gpio-keys", FN)
    r36s.press("gpio-keys", R36S_START)
    r36s.release("gpio-keys", R36S_START)
    r36s.release("gpio-keys", FN)
    r36s.press("gpio-keys", CODES["KEY_VOLUMEUP"])
    r36s.release("gpio-keys", CODES["KEY_VOLUMEUP"])
    got = _recv_all(menu)
    assert got[:2] == [b"fn_tap", b"quit"] and got[2].startswith(b"volume")
    assert _pkeys(r36s) == [], "the Fn and its chords never go out"
    # a capture (the Lume menu over the port): nav words, nothing to the persona
    menu.send(b"capture on")
    time.sleep(0.1)
    r36s.press("gpio-keys", CODES["BTN_EAST"])
    r36s.release("gpio-keys", CODES["BTN_EAST"])
    assert _recv_all(menu) == [b"nav a"] and _pkeys(r36s) == []
    menu.send(b"capture off")
    # a tap of a keyboard key never reaches the persona (it goes to "Lume Keys", 2.16)
    menu.send(b"tap KEY_F2")
    time.sleep(0.15)
    assert [e for e in _pevents(r36s) if e != SYN] == []   # only the sources' empty reports
    assert _recv_all(holder) == []
    holder.close()
    menu.close()
    r36s.stop()


def test_a_pad_tap_reaches_the_persona_as_its_own_button(r36s):
    # psp-n64-portmaster D9: the runner action pad:BTN_MODE (Fn+B opens PPSSPP's menu): the
    # board's guide goes out as the persona's BTN_TRIGGER_HAPPY5, pressed and released
    menu = r36s.client()
    menu.send(b"tap BTN_MODE")      # no persona yet: refused
    time.sleep(0.15)
    holder = _persona_on(r36s)
    menu.send(b"tap BTN_MODE")
    time.sleep(0.2)
    assert _pkeys(r36s) == [(CODES["BTN_TRIGGER_HAPPY5"], 1), (CODES["BTN_TRIGGER_HAPPY5"], 0)]
    # a button the persona has not is refused; a keyboard key never lands on the pad
    menu.send(b"tap BTN_TRIGGER_HAPPY9")
    menu.send(b"tap KEY_ESC")
    time.sleep(0.15)
    assert _pkeys(r36s) == [(CODES["BTN_TRIGGER_HAPPY5"], 1), (CODES["BTN_TRIGGER_HAPPY5"], 0)]
    holder.close()
    menu.close()
    log = r36s.stop()
    for refused in ("BTN_MODE", "BTN_TRIGGER_HAPPY9"):
        assert f'tap refused: "{refused}"' in log


def test_key_taps_go_to_lume_keys_while_the_persona_is_on(r36s):
    # psp-n64-portmaster 2.16: the runner's key actions (PPSSPP's save state on F2) reach a game
    # under the persona through "Lume Keys", a keyboard made and removed with the persona
    keys = r36s.dir / "out.keys"
    menu = r36s.client()
    holder = _persona_on(r36s)
    dev = (r36s.dir / "out.keys.dev").read_text().splitlines()
    assert dev[0] == "name Lume Keys"
    assert f"key 0x{CODES['KEY_F2']:x}" in dev and f"key 0x{CODES['KEY_F4']:x}" in dev
    menu.send(b"tap KEY_F2")
    time.sleep(0.2)
    data = keys.read_bytes()
    events = [EVENT.unpack_from(data, i)[2:] for i in range(0, len(data), EVENT.size)]
    assert [(c, v) for t, c, v in events if t == EV_KEY] == [(CODES["KEY_F2"], 1), (CODES["KEY_F2"], 0)]
    assert _pkeys(r36s) == []                     # nothing on the pad itself
    holder.close()
    menu.close()
    log = r36s.stop()
    assert 'published for the key actions' in log
    assert 'tap refused: "KEY_F2"' not in log


def test_the_gptokeyb_role_maps_by_button_under_the_persona(r36s, gptk_exe):
    holder = _persona_on(r36s)
    proc = _load(r36s, gptk_exe, "a = space\nback = esc\n")
    r36s.press("gpio-keys", R36S_A)
    r36s.release("gpio-keys", R36S_A)
    r36s.press("gpio-keys", R36S_SELECT)
    r36s.release("gpio-keys", R36S_SELECT)
    assert _kbd_keys(r36s) == [(K["SPACE"], 1), (K["SPACE"], 0), (K["ESC"], 1), (K["ESC"], 0)]
    assert _pkeys(r36s) == [(CODES["BTN_EAST"], 1), (CODES["BTN_EAST"], 0),
                            (CODES["BTN_TRIGGER_HAPPY1"], 1), (CODES["BTN_TRIGGER_HAPPY1"], 0)]
    _end(proc)
    holder.close()


def test_the_persona_lasts_while_any_process_of_the_port_holds_it(r36s, persona_exe):
    env = {**os.environ, "LUME_INPUT_SOCKET": str(r36s.sock), "LUME_PERSONA_LINK": ""}
    # the script ends at once, a process it left behind holds the persona for 0.8 s more
    proc = subprocess.run([str(persona_exe), "arkos", "sh", "-c", "sleep 0.8 >/dev/null 2>&1 & exit 5"],
                          env=env,
                          capture_output=True, text=True, timeout=5)
    assert proc.returncode == 5, proc.stderr
    r36s.press("gpio-keys", CODES["BTN_EAST"])
    r36s.release("gpio-keys", CODES["BTN_EAST"])
    assert _pkeys(r36s) == [(CODES["BTN_EAST"], 1), (CODES["BTN_EAST"], 0)]
    time.sleep(1.0)
    r36s.press("gpio-keys", CODES["BTN_EAST"])
    assert r36s.keys() == [(CODES["BTN_A"], 1)], "the board's pad is back with the last holder gone"


def test_two_ports_in_a_row_and_a_crash_never_leave_the_persona_on(r36s, persona_exe):
    env = {**os.environ, "LUME_INPUT_SOCKET": str(r36s.sock), "LUME_PERSONA_LINK": ""}
    for script in ("exit 0", "kill -9 $$"):              # a clean end, then a crash
        r = subprocess.run([str(persona_exe), "arkos", "sh", "-c", script], env=env,
                           capture_output=True, text=True, timeout=5)
        assert r.returncode in (0, -9), r.stderr
        time.sleep(0.2)
    r36s.press("gpio-keys", CODES["BTN_EAST"])
    assert r36s.keys() == [(CODES["BTN_A"], 1)]
    err = r36s.stop()
    assert err.count("persona arkos on") == 2 and err.count("persona arkos ends (client gone)") == 2


def test_a_newer_port_takes_the_persona_over(r36s):
    old = _persona_on(r36s)
    new = _persona_on(r36s)
    old.close()                                          # the older port finishes closing
    time.sleep(0.2)
    r36s.press("gpio-keys", CODES["BTN_EAST"])
    assert _pkeys(r36s) == [(CODES["BTN_EAST"], 1)] and r36s.keys() == []
    new.send(b"persona off")
    time.sleep(0.2)
    r36s.release("gpio-keys", CODES["BTN_EAST"])
    r36s.press("gpio-keys", CODES["BTN_EAST"])
    assert r36s.keys() == [(CODES["BTN_A"], 1)]
    new.close()
    err = r36s.stop()
    assert "persona arkos kept: a newer port holds it" in err and "persona arkos ends (asked)" in err


def test_the_sleep_does_not_wait_for_the_persona_and_lets_go_of_its_keys(ga36):
    pad = "GA36-MB Gamepad"
    menu = ga36.client()
    holder = _persona_on(ga36)
    ga36.press(pad, CODES["BTN_A"])
    ga36.phase("suspend 4")
    assert b"suspend 4" in _recv_all(menu)
    menu.send(b"suspend_ok 4")
    assert _clients_file(ga36, 4) == "suspend 4 ok 1/1\n"
    ga36.phase("resume 4")
    assert _pkeys(ga36) == [(CODES["BTN_EAST"], 1), (CODES["BTN_EAST"], 0)]
    assert _recv_all(holder) == []
    holder.close()
    menu.close()


def test_external_pads_keep_their_own_identity_under_the_persona(ext_r36s):
    d, pads = ext_r36s
    holder = _persona_on(d)
    pads.press("pad1", SOUTH)
    assert pads.keys("pad1") == [(SOUTH, 1)], "the clone is the pad itself, as on ArkOS"
    assert _pkeys(d) == []
    holder.close()


def test_the_persona_is_refused_without_a_pad_or_for_another_system(daemon_exe, tmp_path, persona_exe):
    vm = Daemon(daemon_exe, tmp_path, "vm", ["AT Translated Set 2 keyboard"])
    try:
        c = vm.client()
        c.send(b"persona arkos")
        assert c.recv(64) == b"persona_refused"
        c.close()
        env = {**os.environ, "LUME_INPUT_SOCKET": str(vm.sock), "LUME_PERSONA_LINK": ""}
        r = subprocess.run([str(persona_exe), "muos", "sh", "-c", "exit 3"], env=env,
                           capture_output=True, text=True, timeout=5)
        assert r.returncode == 3 and "persona muos not on" in r.stderr
    finally:
        err = vm.stop()
    assert 'persona "arkos" refused' in err and 'persona "muos" refused' in err
    assert not (tmp_path / "out.persona.dev").exists()


def test_lume_persona_runs_the_port_without_the_daemon(persona_exe, tmp_path):
    env = {**os.environ, "LUME_INPUT_SOCKET": str(tmp_path / "none.sock")}
    r = subprocess.run([str(persona_exe), "arkos", "sh", "-c", "exit 4"], env=env,
                       capture_output=True, text=True, timeout=5)
    assert r.returncode == 4 and "no input daemon" in r.stderr
    r = subprocess.run([str(persona_exe), "arkos"], capture_output=True, text=True, timeout=5)
    assert r.returncode == 2 and "usage" in r.stderr


def test_the_persona_waits_for_its_link_then_holds_a_high_descriptor(r36s, persona_exe):
    link = r36s.dir / "by-path-link"
    env = {**os.environ, "LUME_INPUT_SOCKET": str(r36s.sock), "LUME_PERSONA_LINK": str(link)}
    start = time.monotonic()
    r = subprocess.run([str(persona_exe), "arkos", "sh", "-c", "ls /proc/$$/fd"], env=env,
                       capture_output=True, text=True, timeout=5)
    assert 0.9 <= time.monotonic() - start < 3, "up to 1 s for the udev link"
    assert "did not appear within 1 s" in r.stderr
    assert "250" in r.stdout.split()


def test_udev_rule_links_the_persona_like_arkos():
    rule = [line for line in (APORT / "61-lume-input.rules").read_text().splitlines()
            if "SYMLINK" in line and not line.startswith("#")]
    assert len(rule) == 1
    for part in ('KERNEL=="event[0-9]*"', 'ACTION!="remove"', 'DEVPATH=="/devices/virtual/*"',
                 'ATTRS{name}=="GO-Super Gamepad"', 'ATTRS{id/bustype}=="0019"',
                 'ATTRS{phys}=="odroidgo3-joypad/input0"', 'ENV{ID_INPUT_JOYSTICK}="1"',
                 'SYMLINK+="input/by-path/platform-odroidgo3-joypad-event-joystick"'):
        assert part in rule[0], part
    # the persona's values in the daemon, and the helper in the package
    for part in ('#define PERSONA_NAME "GO-Super Gamepad"', "#define PERSONA_VENDOR 0x484b",
                 "#define PERSONA_PRODUCT 0x1100", "#define PERSONA_VERSION 0x0100",
                 "#define PERSONA_ABS_MAX 1800", "setup.id.bustype = BUS_HOST;"):
        assert part in SOURCE, part
    apkbuild = (APORT / "APKBUILD").read_text()
    assert "-o lume-persona persona.c" in apkbuild
    assert '"$pkgdir"/usr/libexec/lume/lume-persona' in apkbuild
    port_run = (REPO_ROOT / "aports/lume-games/files/usr/libexec/lume/port-run").read_text()
    # the command is bash on the script, behind lume-glibc run for a glibc port (psp-n64 D7)
    assert 'set -- "${LUME_BASH:-/bin/bash}" "$rom"' in port_run
    assert 'exec "$PERSONA" arkos "$@"' in port_run
