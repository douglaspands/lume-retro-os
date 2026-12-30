"""ga36img.sh (second-card D24) makes the GA36 boot image byte for byte as the build does."""

import struct
import subprocess

import pytest

from lume_tool import bootimg
from lume_tool.paths import REPO_ROOT

LIB = REPO_ROOT / "aports/lume-saves/files/usr/libexec/lume/ga36img.sh"
PANEL1 = "sun8i-a33-ga36-mb-v1.2-panel1.dtb"
SECTOR = 8


def zimage(body: bytes) -> bytes:
    """A kernel that tells its size at 0x28 and 0x2c, as a zImage."""
    return bytes(40) + struct.pack("<II", 0, 48 + len(body)) + body


def sh(script: str, *args) -> subprocess.CompletedProcess:
    return subprocess.run(["sh", "-c", f'. "{LIB}"\n{script}', "sh", *map(str, args)],
                          capture_output=True, text=True)


@pytest.mark.parametrize("extra", [0, 1, 2047, 5000])
def test_the_image_is_the_one_of_the_build(tmp_path, extra):
    z, dtb = zimage(bytes(range(256)) * 8 + b"k" * extra), b"\xd0\x0d\xfe\xed" + bytes(700)
    (tmp_path / "z").write_bytes(z)
    (tmp_path / "d").write_bytes(dtb)
    r = sh('ga36_make "$1" "$2" "$3"', tmp_path / "z", tmp_path / "d", tmp_path / "img")
    assert r.returncode == 0, r.stderr
    assert (tmp_path / "img").read_bytes() == bootimg.make(z + dtb)
    assert not (tmp_path / "img.k").exists()


def test_a_missing_file_makes_no_image(tmp_path):
    (tmp_path / "z").write_bytes(zimage(b"k"))
    assert sh('ga36_make "$1" "$2" "$3"', tmp_path / "z", tmp_path / "none",
              tmp_path / "img").returncode != 0


@pytest.mark.parametrize("carried, want", [
    ("panel1", PANEL1), ("panel2", "panel2.dtb"), ("gone", PANEL1), (None, PANEL1), ("huge", PANEL1)])
def test_the_panel_of_the_card_is_kept_when_boot_has_it(tmp_path, carried, want):
    trees = {"panel1": b"tree one" * 90, "panel2": b"tree two, longer" * 90}
    boot = tmp_path / "boot"
    (boot / "dtbs/a33").mkdir(parents=True)
    (boot / "dtbs/a33" / PANEL1).write_bytes(trees["panel1"])
    (boot / "dtbs/a33/panel2.dtb").write_bytes(trees["panel2"])
    image = bytes(4096) if carried is None else bootimg.make(
        zimage(b"an older kernel" * 77) + trees.get(carried, b"another" * (300000 if carried == "huge" else 90)))
    (tmp_path / "disk").write_bytes(b"\xaa" * SECTOR * 512 + image)
    r = sh('ga36_dtb "$1" "$2" "$3" "$4"', tmp_path / "disk", SECTOR, boot, tmp_path / "t")
    assert (r.returncode, r.stdout.strip()) == (0, str(boot / "dtbs/a33" / want))
    assert not (tmp_path / "t").exists()


def test_no_tree_on_boot_is_an_error(tmp_path):
    (tmp_path / "disk").write_bytes(bytes(8192))
    assert sh('ga36_dtb "$1" 8 "$2" "$3"', tmp_path / "disk", tmp_path, tmp_path / "t").returncode != 0


def test_the_name_of_the_panel_is_the_one_of_the_build():
    from lume_tool import build
    assert build.ANDROID_BOOT["ga36"]["panel1"] == PANEL1
    assert f"GA36_PANEL1={PANEL1} " in LIB.read_text()
