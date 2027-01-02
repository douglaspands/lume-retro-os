"""neogeo-pocket-core 1.1 and 1.2 (D1, D3): the shape of the Beetle NeoPop aport.

The compiled core is tested by tests/ngp/run_tests.sh in the builder.
"""

import hashlib
import re
import subprocess

import pytest

from lume_tool.packages import aport_arches, local_aports
from lume_tool.paths import REPO_ROOT
from lume_tool.targets import get_target

APORT = REPO_ROOT / "aports/libretro-mednafen-ngp"
APKBUILD = (APORT / "APKBUILD").read_text()
COMMIT = "a50d5ac288a81f2104ddf43195a4efdd15c72227"
PATCHES = ["0001-lume-flash-save.patch", "0002-lume-link-cable.patch", "0003-lume-lcd-ghosting.patch",
           "0004-lume-steady-transparency.patch", "0005-lume-speed.patch",
           "0006-lume-longer-trail.patch"]
CORE = "mednafen_ngp_libretro.so"


def _run(body, *args):
    """Source the APKBUILD as abuild does and run `body`."""
    script = f'srcdir="$2/src"; pkgdir="$2/pkg"\n. "$1"\n{body}\n'
    return subprocess.run(["sh", "-c", script, "sh", str(APORT / "APKBUILD"), *args],
                          capture_output=True, text=True, check=True).stdout


def test_aport_is_pinned_and_built_for_every_target():
    assert f'_commit="{COMMIT}"' in APKBUILD
    assert "https://github.com/libretro/beetle-ngp-libretro/archive/$_commit.tar.gz" in APKBUILD
    assert 'license="GPL-2.0-or-later"' in APKBUILD
    assert aport_arches(APORT / "APKBUILD") == ["all"]
    for t in ("vm", "r36s", "ga36"):
        assert "libretro-mednafen-ngp" in local_aports(get_target(t))


def test_the_source_is_pinned_by_its_checksum():
    sums = {n: h for h, n in re.findall(r"^([0-9a-f]{128})  (\S+)$", APKBUILD, re.M)}
    assert list(sums) == [f"libretro-mednafen-ngp-{COMMIT}.tar.gz", *PATCHES]
    assert sorted(p.name for p in APORT.iterdir()) == [*PATCHES, "APKBUILD"]
    source = re.search(r'^source="(.*)"$', APKBUILD, re.M).group(1).split()
    assert source[1:] == PATCHES
    for name in PATCHES:
        assert hashlib.sha512((APORT / name).read_bytes()).hexdigest() == sums[name]


def test_the_version_is_the_pinned_commit():
    # without it the Makefile asks git, which finds the repository around the build
    out = _run('make() { printf "%s\\n" "$@"; }\nbuild', "/x").splitlines()
    assert out == ["platform=unix", f'GIT_VERSION=" {COMMIT[:7]}"']


@pytest.mark.parametrize("extra", ["readme.md", "mednafen_ngp_libretro.a"])
def test_package_holds_only_the_core(tmp_path, extra):
    build = tmp_path / "src" / f"beetle-ngp-libretro-{COMMIT}"
    build.mkdir(parents=True)
    for name in (CORE, extra):
        (build / name).write_text(name)
    _run('cd "$builddir" && package', str(tmp_path))
    files = [str(p.relative_to(tmp_path / "pkg")) for p in (tmp_path / "pkg").rglob("*")
             if p.is_file()]
    assert files == [f"usr/lib/libretro/{CORE}"]
