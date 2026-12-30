"""Host test of the buttons of the GA36: ga36mb-gamepad-keys.h, taken from kernel patch 0006 (the source the kernel
compiles), built with tests/kernel/gamepad_keys_test.c in the cross container."""

import shutil
import subprocess

import pytest

from lume_tool import kpatch
from lume_tool.container import Container, ensure_cross
from lume_tool.paths import REPO_ROOT

pytestmark = pytest.mark.skipif(shutil.which("podman") is None, reason="no podman")


def test_gamepad_keys(tmp_path):
    keys = kpatch.new_file(kpatch.find("0006-"), "drivers/input/joystick/ga36mb-gamepad-keys.h")
    (tmp_path / "ga36mb-gamepad-keys.h").write_text(keys)
    shutil.copy(REPO_ROOT / "tests/kernel/gamepad_keys_test.c", tmp_path)
    cmd = Container(image=ensure_cross(), volumes={tmp_path: "/t"}, workdir="/t").argv(
        "gcc -std=c99 -O1 -Wall -Wextra -Werror -o /tmp/keys gamepad_keys_test.c && /tmp/keys")
    r = subprocess.run(cmd, capture_output=True, text=True)
    print(r.stdout, r.stderr)
    assert r.returncode == 0 and r.stdout.strip().endswith("ok"), r.stdout + r.stderr
