"""game-experience-tuning 16.1: the Stella core is packaged but NOT in the image.

P-132 (Atari 2600 on the device) is open: there are no ROMs to prove the core yet, so neither
package may reach the image lists nor the catalog. When P-132 is done (the catalog entry, the
packages.txt line and the device proof), delete this test with it.
"""

import json
import re

from lume_tool.packages import aport_arches, local_aports
from lume_tool.paths import REPO_ROOT
from lume_tool.targets import get_target

PACKAGES = ("libretro-stella", "libretro-stella-lume")
LISTS = ("rootfs/packages.txt", "board/ga36/hw-packages.txt", "board/r36s/hw-packages.txt")


def test_stella_packages_are_not_in_the_image_lists_while_p132_is_open():
    for rel in LISTS:
        text = (REPO_ROOT / rel).read_text()
        for pkg in PACKAGES:
            # not even commented out: a commented line is how a suspended package is kept
            assert not re.search(rf"(?<![\w-]){re.escape(pkg)}(?![\w-])", text), (rel, pkg)


def test_stella_is_not_in_the_catalog_while_p132_is_open():
    text = (REPO_ROOT / "aports/lume-games/files/usr/share/lume/systems.json").read_text()
    json.loads(text)
    assert "stella" not in text.lower()
    assert "atari2600" not in text.lower()


def test_stella_aports_exist_for_every_arch_and_every_target_builds_them():
    for pkg in PACKAGES:
        assert (REPO_ROOT / "aports" / pkg / "APKBUILD").is_file()
        assert aport_arches(REPO_ROOT / "aports" / pkg / "APKBUILD") == aport_arches(
            REPO_ROOT / "aports/libretro-stella/APKBUILD")
    for t in ("vm", "r36s", "ga36"):
        names = local_aports(get_target(t))
        assert all(p in names for p in PACKAGES), t
