"""tests/device/link_direct.sh: the order of its measures, and the driver's value put back."""
import subprocess
from pathlib import Path

SCRIPT = Path(__file__).resolve().parents[2] / "tests/device/link_direct.sh"


def _run(tmp_path, with_console=True, ping="exit 0"):
    (tmp_path / "bin").mkdir()
    (tmp_path / "usb").mkdir()
    knob = tmp_path / "net/usb0/cdc_ncm/tx_timer_usecs"
    knob.parent.mkdir(parents=True)
    knob.write_text("400\n")
    if with_console:
        (tmp_path / "usb/host.usb0").write_text("10.0.0.2 10.0.0.1\n")
    for name, text in {"ping": f'echo "$*" at "$(cat {knob})" >> {tmp_path}/pings ; echo a ; echo "x ms" ; echo "round-trip 1 ms" ; {ping}',
                       "sleep": "exit 0"}.items():
        (tmp_path / "bin" / name).write_text(f"#!/bin/sh\n{text}\n")
        (tmp_path / "bin" / name).chmod(0o755)
    r = subprocess.run(["sh", str(SCRIPT)], env={
        "PATH": f"{tmp_path}/bin:/usr/bin:/bin", "LUME_NET_CLASS": str(tmp_path / "net"), "LUME_USB_RUN": str(tmp_path / "usb"),
        "LUME_LINK_DIRECT_OUT": str(tmp_path / "out"), "LUME_LINK_DIRECT_WAIT": "3"}, capture_output=True, text=True)
    assert r.stderr == ""
    return r.returncode, (tmp_path / "out").read_text().splitlines(), knob.read_text().strip()


def test_it_measures_with_and_without_the_wait_and_puts_the_value_back(tmp_path):
    code, out, left = _run(tmp_path)
    assert code == 0 and left == "400" and out[-1] == "done"
    assert [line.split()[-1] for line in (tmp_path / "pings").read_text().splitlines()] == ["400", "0", "0", "400"]
    assert all("10.0.0.1" in line for line in (tmp_path / "pings").read_text().splitlines())
    assert out[1] == "wait 400 us: x ms round-trip 1 ms "


def test_without_the_other_console_it_changes_nothing(tmp_path):
    code, out, left = _run(tmp_path, with_console=False)
    assert code == 1 and out == ["no console came in 3 s"] and left == "400"
