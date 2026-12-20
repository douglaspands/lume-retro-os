"""tests/device/gpu_wake.py (r36s-gpu-wake 1.3): the console script and the verdict."""
import subprocess
import sys
from pathlib import Path

import pytest

REPO_ROOT = Path(__file__).resolve().parents[2]
sys.path.insert(0, str(REPO_ROOT / "tests/device"))

import gpu_wake  # noqa: E402


@pytest.mark.parametrize("arm", gpu_wake.ARMS)
def test_the_console_script_is_valid_shell(arm):
    r = subprocess.run(["/bin/sh", "-n"], input=gpu_wake.script(arm, 100), text=True,
                       capture_output=True)
    assert r.returncode == 0, r.stderr


def test_only_the_control_holds_the_gpu_awake():
    assert "power/control" not in gpu_wake.script("asleep480", 10)
    assert "echo on > " in gpu_wake.script("awake480", 10)
    assert "520000000 > " in gpu_wake.script("asleep520", 10)


@pytest.mark.parametrize("lines,passed,text", [
    (["wakes=60 acks=0\n", "wakes=120 acks=0\n", "finished\n"], True, "120 wakes"),
    (["wakes=60 acks=0\n", "wakes=64 acks=4\n", "finished\n"], False, "4 missing"),
    (["wakes=60 acks=0\n"], False, "stopped answering after 60"),
    ([], False, "stopped answering after 0"),
    (["game\n"], False, "a game is open"),
    (["wakes=60 acks=0\n", "finished\n"], False, "only 60 of 100"),
])
def test_the_verdict(lines, passed, text):
    ok, why = gpu_wake.verdict(lines, 100)
    assert ok == passed and text in why


def test_it_refuses_without_the_consent():
    with pytest.raises(SystemExit):
        gpu_wake.main(["--host", "10.55.0.1"])


def test_the_panfrost_patch_keeps_the_rate_for_the_resume():
    patch = next((REPO_ROOT / "kernel/patches").glob("0038-*.patch")).read_text()
    assert "deferred_rate = *freq;" in patch and "panfrost_devfreq_resume" in patch
