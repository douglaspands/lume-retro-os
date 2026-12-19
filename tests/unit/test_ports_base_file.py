"""The version file of the glibc base of the ports (launcher-adjustments 17.2): written into the
image from the versioned manifest, so the launcher shows it without mounting the base."""

import subprocess

import pytest

from lume_tool import glibc_base, rootfs, slots
from lume_tool.targets import get_target


@pytest.mark.parametrize("console", sorted(slots.GLIBC_DEBARCH))
def test_text_matches_the_manifest_of_the_console(console):
    text = rootfs.ports_base_text(get_target(console))
    manifest = glibc_base.manifest_path(slots.GLIBC_DEBARCH[console]).read_text()
    release, glibc = (line.split("=")[1] for line in text.splitlines())
    assert f"\nglibc={glibc}\n" in manifest
    suite = next(s for s, n in rootfs.DEBIAN_RELEASE.items() if n == release)
    assert f"\nsuite={suite}\n" in manifest


def test_a_target_without_a_base_writes_no_file():
    assert rootfs.ports_base_text(get_target("vm")) == ""


def test_an_unknown_suite_stops_the_build(tmp_path):
    (tmp_path / "manifest-arm64.txt").write_text("# x\nsuite=sid\nglibc=9.9\n\na=1 all 0\n")
    with pytest.raises(KeyError):
        rootfs.ports_base_text(get_target("r36s"), tmp_path)


@pytest.mark.parametrize("console", ["ga36", "r36s", "vm"])
def test_the_build_script_writes_the_lines(console, tmp_path):
    script = rootfs._rootfs_script(get_target(console), "en")
    start = script.index("ports_base='")
    part = script[start:script.index("\n", script.index("ports-base; fi"))]
    (tmp_path / "usr/share/lume").mkdir(parents=True)
    subprocess.run(["sh", "-ec", f"R={tmp_path}\n{part}"], check=True)
    out = tmp_path / "usr/share/lume/ports-base"
    expected = rootfs.ports_base_text(get_target(console))
    assert (out.read_text() if out.exists() else "") == expected
