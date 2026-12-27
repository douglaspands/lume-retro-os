"""tamagotchi-core 1.2 (D1, D3): the shape of the Tamagotchi core's aport and of the save files.

What the patches do is tested against the compiled core, by tests/tamagotchi/run_tests.sh.
"""

import hashlib
import re

from lume_tool.packages import aport_arches, local_aports
from lume_tool.paths import REPO_ROOT
from lume_tool.targets import get_target

APORT = REPO_ROOT / "aports/libretro-tamagotchi"
APKBUILD = (APORT / "APKBUILD").read_text()
PATCHES = ["0001-lume-zip-bounds.patch", "0002-lume-keep-the-pet.patch", "0003-lume-speed.patch", "0004-lume-like-the-toy.patch"]


def test_the_core_and_its_crates_are_pinned():
    assert re.search(r'^_commit="[0-9a-f]{40}"$', APKBUILD, re.M)
    crates = re.search(r'^_crates="([^"]+)"$', APKBUILD, re.M).group(1).split()
    assert crates and all(re.search(r"-\d+\.\d+\.\d+$", c) for c in crates)
    assert all(f"/{c}.crate\n" in APKBUILD for c in crates)
    assert "offline = true" in APKBUILD, "cargo never reaches the network"
    assert aport_arches(APORT / "APKBUILD") == ["all"]
    for t in ("r36s", "ga36"):
        assert "libretro-tamagotchi" in local_aports(get_target(t))


def test_sources_have_their_checksums():
    sums = {n: h for h, n in re.findall(r"^([0-9a-f]{128})  (\S+)$", APKBUILD, re.M)}
    crates = [n for n in sums if n.endswith(".crate")]
    assert len(sums) == 1 + len(crates) + len(PATCHES)
    assert sorted(p.name for p in APORT.iterdir()) == sorted(["APKBUILD", "lume_pet_live.c", *PATCHES])
    for name in PATCHES:
        assert hashlib.sha512((APORT / name).read_bytes()).hexdigest() == sums[name], name


def test_the_core_and_the_system_agree_on_the_files_between_them():
    keep = (APORT / PATCHES[1]).read_text()
    assert '"/storage/system/clock-set"' in keep
    clock = (REPO_ROOT / "aports/lume-core/files/usr/bin/lume-clock").read_text()
    assert "CLOCK_FILE:-/storage/system/clock}" in clock and "/clock-set}" in clock
    # the pet is not lived by two at once
    lock = '"/run/user/1000/lume/pet.lock"'
    assert lock in keep and lock in (APORT / "lume_pet_live.c").read_text()


def test_the_time_away_is_lived_by_the_program_the_launcher_calls():
    called = re.search(r'"(/usr/bin/lume-pet-live)"', (REPO_ROOT / "lume/lume-ui/src/live.rs").read_text())
    assert called and f'"$pkgdir"{called.group(1)}' in APKBUILD


def test_saves_reach_the_card_while_the_game_runs():
    cfg = (REPO_ROOT / "aports/lume-retroarch-cfg/files/usr/share/lume/retroarch-lume.cfg").read_text()
    assert re.search(r'^autosave_interval = "10"$', cfg, re.M)
