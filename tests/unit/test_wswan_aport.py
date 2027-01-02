"""wonderswan-core 1.1 (D1): the shape of the Beetle WonderSwan aport.

What the patches do is tested in C against the compiled core, by tests/wswan/run_tests.sh in the
builder.
"""

import hashlib
import re
import subprocess

import pytest

from lume_tool.packages import aport_arches, local_aports
from lume_tool.paths import REPO_ROOT
from lume_tool.targets import get_target

APORT = REPO_ROOT / "aports/libretro-mednafen-wswan"
APKBUILD = (APORT / "APKBUILD").read_text()
COMMIT = "77d26500ac23f7d30ecfd4014a9ce2bdcbe67963"
CORE = "mednafen_wswan_libretro.so"
PATCHES = ["0001-lume-orientation.patch", "0002-lume-link-cable.patch", "0003-lume-lcd-ghosting.patch",
           "0004-lume-steady-transparency.patch", "0005-lume-longer-trail.patch"]


def _run(body, *args):
    """Source the APKBUILD as abuild does and run `body`."""
    script = f'srcdir="$2/src"; pkgdir="$2/pkg"\n. "$1"\n{body}\n'
    return subprocess.run(["sh", "-c", script, "sh", str(APORT / "APKBUILD"), *args],
                          capture_output=True, text=True, check=True).stdout


def test_aport_is_pinned_and_built_for_every_target():
    assert f'_commit="{COMMIT}"' in APKBUILD
    assert "https://github.com/libretro/beetle-wswan-libretro/archive/$_commit.tar.gz" in APKBUILD
    assert 'license="GPL-2.0-or-later"' in APKBUILD
    assert aport_arches(APORT / "APKBUILD") == ["all"]
    for t in ("vm", "r36s", "ga36"):
        assert "libretro-mednafen-wswan" in local_aports(get_target(t))


def test_sources_are_pinned_by_their_checksum():
    sums = {n: h for h, n in re.findall(r"^([0-9a-f]{128})  (\S+)$", APKBUILD, re.M)}
    assert sorted(sums) == sorted([f"libretro-mednafen-wswan-{COMMIT}.tar.gz", *PATCHES])
    for name in PATCHES:
        assert hashlib.sha512((APORT / name).read_bytes()).hexdigest() == sums[name], name


def test_the_folder_holds_the_aport_and_its_patches_in_order():
    source = re.search(r'^source="([^"]*)"$', APKBUILD, re.M).group(1).split()
    assert source[1:] == PATCHES
    assert sorted(p.name for p in APORT.iterdir()) == sorted(["APKBUILD", *PATCHES])


def test_the_cable_is_the_shared_module():
    # test_serial_link.py compares the copies with the source; here, that there are copies at all
    patch = (APORT / PATCHES[1]).read_text()
    for name in ("lume_serial_link.h", "lume_serial_link.c"):
        assert f"+++ b/mednafen/wswan/{name}\n" in patch
    assert "+\t$(CORE_EMU_DIR)/lume_serial_link.c \\\n" in patch
    added = "".join(line for part in patch.split("diff --git ")[1:] if "lume_serial_link." not in part.split("\n")[0]
                    for line in part.splitlines(True) if line.startswith("+"))
    # both consoles compare this text: nothing in it may depend on the architecture or the variant
    assert '"mednafen_wswan", "ws-sio/1", MEDNAFEN_CORE_VERSION GIT_VERSION' in added
    assert "NETPACKET" not in added  # the module is the only one to set the interface


def test_the_version_is_the_pinned_commit():
    # without it the Makefile asks git, which finds the repository around the build
    out = _run('make() { printf "%s\\n" "$@"; }\nbuild', "/x").splitlines()
    assert out == ["platform=unix", f'GIT_VERSION=" {COMMIT[:7]}"']


@pytest.mark.parametrize("extra", ["readme.md", "mednafen_wswan_libretro.a"])
def test_package_holds_only_the_core(tmp_path, extra):
    build = tmp_path / "src" / f"beetle-wswan-libretro-{COMMIT}"
    build.mkdir(parents=True)
    for name in (CORE, extra):
        (build / name).write_text(name)
    _run('cd "$builddir" && package', str(tmp_path))
    files = [str(p.relative_to(tmp_path / "pkg")) for p in (tmp_path / "pkg").rglob("*")
             if p.is_file()]
    assert files == [f"usr/lib/libretro/{CORE}"]
