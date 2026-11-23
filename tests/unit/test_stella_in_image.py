"""game-experience-tuning 16.3: the Stella core (Atari 2600, P-132) is in the image and the catalog.

Replaces the 16.1 test that kept it out. The user decided on 2026-11-23 that the Atari 2600
enters the image now: both packages are in the common list (every console and the vm), the
catalog has the system, and every target builds the aports.
"""

import re

from lume_tool import catalog
from lume_tool.packages import aport_arches, local_aports
from lume_tool.paths import REPO_ROOT
from lume_tool.targets import get_target

PACKAGES = ("libretro-stella", "libretro-stella-lume")


def test_stella_packages_are_in_the_common_list():
    text = (REPO_ROOT / "rootfs/packages.txt").read_text()
    for pkg in PACKAGES:
        assert re.search(rf"^{re.escape(pkg)}$", text, re.M), pkg


def test_stella_is_in_the_catalog_with_both_packages():
    cat = catalog.load()
    assert catalog.validate(cat) == []
    assert {cat["cores"][c]["package"] for c in ("stella", "stella_lume")} == set(PACKAGES)
    system = next(s for s in cat["systems"] if s["id"] == "atari2600")
    assert system["core"] == "stella_lume" and system["alt_cores"] == ["stella"]


def test_stella_aports_exist_for_every_arch_and_every_target_builds_them():
    for pkg in PACKAGES:
        assert (REPO_ROOT / "aports" / pkg / "APKBUILD").is_file()
        assert aport_arches(REPO_ROOT / "aports" / pkg / "APKBUILD") == aport_arches(
            REPO_ROOT / "aports/libretro-stella/APKBUILD")
    for t in ("vm", "r36s", "ga36"):
        names = local_aports(get_target(t))
        assert all(p in names for p in PACKAGES), t
