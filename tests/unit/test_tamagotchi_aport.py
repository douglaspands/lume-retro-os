"""tamagotchi-core 1.1 (D1, D3): the shape of the TamaLIBretro aport and of the save files.

What the patches do is tested in C against the compiled core, by tests/tamagotchi/run_tests.sh in the
builder.
"""

import hashlib
import re

from lume_tool.packages import aport_arches, local_aports
from lume_tool.paths import REPO_ROOT
from lume_tool.targets import get_target

APORT = REPO_ROOT / "aports/libretro-tamalibretro"
APKBUILD = (APORT / "APKBUILD").read_text()
PATCHES = ["0001-lume-keep-the-pet.patch", "0002-lume-catch-up-fast.patch"]


def test_the_core_and_its_submodules_are_pinned():
    for name in ("_commit", "_tamalib", "_common"):
        assert re.search(rf'^{name}="[0-9a-f]{{40}}"$', APKBUILD, re.M), name
    assert aport_arches(APORT / "APKBUILD") == ["all"]
    for t in ("r36s", "ga36"):
        assert "libretro-tamalibretro" in local_aports(get_target(t))


def test_sources_have_their_checksums():
    sums = {n: h for h, n in re.findall(r"^([0-9a-f]{128})  (\S+)$", APKBUILD, re.M)}
    assert len(sums) == 3 + len(PATCHES)
    assert sorted(p.name for p in APORT.iterdir()) == sorted(["APKBUILD", *PATCHES])
    for name in PATCHES:
        assert hashlib.sha512((APORT / name).read_bytes()).hexdigest() == sums[name], name


def test_the_core_reads_the_mark_that_the_system_writes():
    patch = (APORT / PATCHES[0]).read_text()
    assert '"/storage/system/clock-set"' in patch
    clock = (REPO_ROOT / "aports/lume-core/files/usr/bin/lume-clock").read_text()
    assert "CLOCK_FILE:-/storage/system/clock}" in clock and "/clock-set}" in clock


def test_saves_reach_the_card_while_the_game_runs():
    cfg = (REPO_ROOT / "aports/lume-retroarch-cfg/files/usr/share/lume/retroarch-lume.cfg").read_text()
    assert re.search(r'^autosave_interval = "10"$', cfg, re.M)
