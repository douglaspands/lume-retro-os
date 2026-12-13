"""doom-core 1.2 and 2.1: the PrBoom core (Doom) is in the image and the catalog.

Both packages are in the common list (every console and the vm), the catalog has the system
with the CPU-flag build as default and the upstream build as alternative, every target builds
the aports, and the three builds (upstream, _lume, LTO) ship the factory prboom.wad of the
bios seed and replace each other in it, so any two install together.
"""

import re

import pytest

from lume_tool import catalog, cores_lume
from lume_tool.packages import aport_arches, local_aports
from lume_tool.paths import REPO_ROOT
from lume_tool.targets import get_target

PACKAGES = ("libretro-prboom", "libretro-prboom-lume")
BUILDS = ("libretro-prboom", "libretro-prboom-lume", "libretro-prboom-lto-lume")
SEED = "/usr/share/lume/bios-seed/prboom.wad"


def _apkbuild(pkg: str) -> str:
    return (REPO_ROOT / "aports" / pkg / "APKBUILD").read_text()


def test_prboom_packages_are_in_the_common_list():
    text = (REPO_ROOT / "rootfs/packages.txt").read_text()
    for pkg in PACKAGES:
        assert re.search(rf"^{re.escape(pkg)}$", text, re.M), pkg
    assert not re.search(r"^libretro-prboom-lto-lume$", text, re.M)


def test_prboom_is_in_the_catalog_with_both_packages():
    cat = catalog.load()
    assert catalog.validate(cat) == []
    assert {cat["cores"][c]["package"] for c in ("prboom", "prboom_lume")} == set(PACKAGES)
    system = next(s for s in cat["systems"] if s["id"] == "doom")
    assert system["core"] == "prboom_lume" and system["alt_cores"] == ["prboom"]
    assert system["core_by_arch"] == {} and system["bios"] == []
    assert system["extensions"] == ["wad"]


def test_prboom_aports_exist_for_every_arch_and_every_target_builds_them():
    for pkg in PACKAGES:
        assert aport_arches(REPO_ROOT / "aports" / pkg / "APKBUILD") == aport_arches(
            REPO_ROOT / "aports/libretro-prboom/APKBUILD")
    for t in ("vm", "r36s", "ga36"):
        names = local_aports(get_target(t))
        assert all(p in names for p in PACKAGES), t


def test_upstream_aport_is_pinned_and_seeds_the_engine_data():
    text = _apkbuild("libretro-prboom")
    assert re.search(r'^_commit="[0-9a-f]{40}"$', text, re.M)
    assert re.search(r"^\s+make -f Makefile platform=unix$", text, re.M)
    assert "prboom_libretro.so \"$pkgdir\"/usr/lib/libretro/prboom_libretro.so" in text
    assert f'prboom.wad "$pkgdir"{SEED}' in text


@pytest.mark.parametrize("pkg", BUILDS)
def test_every_build_replaces_the_other_two(pkg):
    m = re.search(r'^replaces="([^"]*)"$', _apkbuild(pkg), re.M)
    assert m, pkg
    assert set(m.group(1).split()) == set(BUILDS) - {pkg}


def test_generated_aports_are_current_and_adopted():
    assert "libretro-prboom" in cores_lume.CORES
    assert "libretro-prboom-lume" in cores_lume.ADOPTED
    assert "libretro-prboom" in cores_lume.UPSTREAM_ALSO_IN_IMAGE
    for v in cores_lume.VARIANTS:
        if v.upstream == "libretro-prboom":
            assert cores_lume.generate(v) == _apkbuild(v.package), v.package


def test_replaces_is_left_alone_for_cores_without_a_shared_file():
    for v in cores_lume.VARIANTS:
        if "\nreplaces=" not in cores_lume.upstream_path(v.upstream).read_text():
            assert "\nreplaces=" not in cores_lume.generate(v), v.package
