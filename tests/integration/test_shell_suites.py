"""Suítes em shell (busybox) que rodam no container do builder."""

import shutil
import subprocess

import pytest

from lume_tool.container import Container, ensure_builder
from lume_tool.paths import REPO_ROOT
from lume_tool.targets import get_target

pytestmark = pytest.mark.skipif(shutil.which("podman") is None, reason="sem podman")


@pytest.mark.parametrize("script", [
    "tests/initramfs/test_storage.sh",   # 4.1-4.3
    "tests/initramfs/test_expand.sh",    # launcher-adjustments 15.11
    "tests/initramfs/test_bootcheck.sh",  # launcher-adjustments 15.12
    "tests/initramfs/test_slots.sh",     # build-speed 4.0
    "tests/initramfs/test_find_disk.sh",  # P-119 (slot 1 wins)
    "tests/initramfs/test_brightness.sh",  # device-fixes 9.16
    "tests/initramfs/test_folders.sh",   # game-experience-tuning 18.1
    "tests/initramfs/test_splash.sh",    # launcher-adjustments 11.2
    "tests/initramfs/test_seed.sh",      # fast-boot 2.2
    "tests/playlists/test_playlists.sh",  # 6.2
    "tests/logs/test_logs.sh",            # 5.5
    "tests/logs/test_bootlog.sh",         # fast-boot 1.1
    "tests/audio/test_mixer.sh",          # 9.8
    "tests/audio/test_jack.sh",           # r36s-single-card 6.6
    "tests/audio/test_audiotest.sh",      # r36s-single-card 4.6 (bring-up)
    "tests/audio/test_btaudio.sh",        # launcher-adjustments 7.2
    "tests/usb/test_usb_gadget.sh",       # usb-device-access 3.2, 3.3
    "tests/usb/test_usb_storage.sh",      # usb-device-access 7.3
    "tests/session/test_session.sh",      # lume-launcher 6.1
    "tests/net/test_ssh_wifi.sh",         # lume-launcher 12.5, game-governor 7.2
    "tests/net/test_netd.sh",             # launcher-adjustments 6.2
    "tests/net/test_btd.sh",              # launcher-adjustments 7.4
    "tests/saves/test_persist.sh",        # game-governor 7.2
    "tests/saves/test_savesync.sh",       # game-governor 7.2
    "tests/saves/test_bios_seed.sh",      # psp-n64-portmaster 2.5
    "tests/selftest/test_selftest_device.sh",  # build-speed 3.2
    "tests/card/test_card.sh",            # device-fixes 5.3
    "tests/card/test_card2.sh",           # launcher-adjustments 20.2
    "tests/card/test_slot2.sh",           # second-card 2.2
    "tests/card/test_card2_fake.sh",      # second-card 2.11
    "tests/clock/test_clock.sh",          # device-fixes 9.1
    "tests/clock/test_clock_request.sh",  # launcher-adjustments 3.2
    "tests/sleep/test_sleep.sh",          # device-fixes 8.3
    "tests/progress/test_progress.sh",    # launcher-adjustments 5.2
    "tests/power/test_power_kernel_files.sh",  # emulator-code-tuning 7.17
])
def test_shell_suite(script):
    cmd = Container(
        image=ensure_builder(get_target("vm")), volumes={REPO_ROOT: "/src"}, workdir="/src"
    ).argv(f"busybox sh {script}")
    r = subprocess.run(cmd, capture_output=True, text=True)
    print(r.stdout)
    assert "FAIL" not in r.stdout
    assert r.returncode == 0, r.stdout + r.stderr
