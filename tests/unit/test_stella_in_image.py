"""game-experience-tuning 16.3: the Stella core (Atari 2600, P-132) is in the image and the catalog.

Replaces the 16.1 test that kept it out. The user decided on 2026-11-23 that the Atari 2600
enters the image now; on 2026-12-21 (one core per system outside the arcade) the upstream
build left the image and the catalog: only libretro-stella-lume is in the common list (every
console and the vm), the catalog has the system, and every target still builds both aports
(the upstream one is the model of the generator).
"""

import hashlib
import re

from lume_tool import catalog
from lume_tool.packages import aport_arches, local_aports
from lume_tool.paths import REPO_ROOT
from lume_tool.targets import get_target

PACKAGES = ("libretro-stella", "libretro-stella-lume")
PATCHES = ("0001-lume-auto-phosphor.patch", "0002-lume-hold-flicker.patch",
           "0003-lume-run-ahead.patch")


def test_only_the_stella_lume_package_is_in_the_common_list():
    text = (REPO_ROOT / "rootfs/packages.txt").read_text()
    assert re.search(r"^libretro-stella-lume$", text, re.M)
    assert not re.search(r"^libretro-stella$", text, re.M)


def test_stella_is_in_the_catalog_with_the_lume_build_only():
    cat = catalog.load()
    assert catalog.validate(cat) == []
    assert "stella" not in cat["cores"]
    assert cat["cores"]["stella_lume"]["package"] == "libretro-stella-lume"
    system = next(s for s in cat["systems"] if s["id"] == "atari2600")
    assert system["core"] == "stella_lume" and system["alt_cores"] == []


def test_stella_aports_exist_for_every_arch_and_every_target_builds_them():
    for pkg in PACKAGES:
        assert (REPO_ROOT / "aports" / pkg / "APKBUILD").is_file()
        assert aport_arches(REPO_ROOT / "aports" / pkg / "APKBUILD") == aport_arches(
            REPO_ROOT / "aports/libretro-stella/APKBUILD")
    for t in ("vm", "r36s", "ga36"):
        names = local_aports(get_target(t))
        assert all(p in names for p in PACKAGES), t


def test_the_lume_patches_are_in_every_stella_build():
    # game-integrity-effects 2.2 and 2.5, emulator-code-tuning 7.5; what they do is proved by
    # tests/stella/run_tests.sh
    for pkg in (*PACKAGES, "libretro-stella-lto-lume"):
        folder = REPO_ROOT / "aports" / pkg
        text = (folder / "APKBUILD").read_text()
        source = re.search(r'^source="([^"]*)"$', text, re.M).group(1).split()
        assert source[-len(PATCHES):] == list(PATCHES), pkg
        for name in PATCHES:
            digest = hashlib.sha512((folder / name).read_bytes()).hexdigest()
            assert f"{digest}  {name}\n" in text, pkg
        # the patches name files from the root of the source, and abuild applies them in builddir
        assert 'builddir="$srcdir/stella-$_commit"\n' in text, pkg
