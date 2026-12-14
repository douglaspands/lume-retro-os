"""doom-core 1.2, 2.1 and 4.8: the PrBoom core (Doom) is in the image and the catalog.

Since 4.8 (the user, 2026-12-14: "only one core on the console, the best of the three") the
image has one Doom core, the LTO build, which won the A/B on the GA36; it is the system's core
in the catalog with no alternative. Every target builds the three aports, and the three
builds (upstream, _lume, LTO) ship the factory prboom.wad of the bios seed and replace each
other in it, so any two install together.
"""

import re

import pytest

from lume_tool import catalog, cores_lume
from lume_tool.packages import aport_arches, local_aports
from lume_tool.paths import REPO_ROOT
from lume_tool.targets import get_target

IMAGE = "libretro-prboom-lto-lume"
BUILDS = ("libretro-prboom", "libretro-prboom-lume", "libretro-prboom-lto-lume")
SEED = "/usr/share/lume/bios-seed/prboom.wad"


def _apkbuild(pkg: str) -> str:
    return (REPO_ROOT / "aports" / pkg / "APKBUILD").read_text()


def test_one_prboom_package_in_the_common_list():
    text = (REPO_ROOT / "rootfs/packages.txt").read_text()
    assert re.search(rf"^{re.escape(IMAGE)}$", text, re.M)
    for pkg in set(BUILDS) - {IMAGE}:
        assert not re.search(rf"^{re.escape(pkg)}$", text, re.M), pkg


def test_prboom_is_in_the_catalog_with_one_core():
    cat = catalog.load()
    assert catalog.validate(cat) == []
    assert cat["cores"]["prboom_lto_lume"] == {
        "package": IMAGE, "file": "prboom_lto_lume_libretro.so"}
    assert "prboom" not in cat["cores"] and "prboom_lume" not in cat["cores"]
    system = next(s for s in cat["systems"] if s["id"] == "doom")
    assert system["core"] == "prboom_lto_lume" and system["alt_cores"] == []
    assert system["core_by_arch"] == {} and system["bios"] == []
    assert system["extensions"] == ["wad"]


def test_prboom_aports_exist_for_every_arch_and_every_target_builds_them():
    for pkg in BUILDS:
        assert aport_arches(REPO_ROOT / "aports" / pkg / "APKBUILD") == aport_arches(
            REPO_ROOT / "aports/libretro-prboom/APKBUILD")
    for t in ("vm", "r36s", "ga36"):
        names = local_aports(get_target(t))
        assert all(p in names for p in BUILDS), t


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


def test_generated_aports_are_current_and_the_lto_build_adopted():
    assert "libretro-prboom" in cores_lume.CORES
    assert IMAGE in cores_lume.ADOPTED
    assert "libretro-prboom-lume" not in cores_lume.ADOPTED
    assert "libretro-prboom" not in cores_lume.UPSTREAM_ALSO_IN_IMAGE
    for v in cores_lume.VARIANTS:
        if v.upstream == "libretro-prboom":
            assert cores_lume.generate(v) == _apkbuild(v.package), v.package


def test_replaces_is_left_alone_for_cores_without_a_shared_file():
    for v in cores_lume.VARIANTS:
        if "\nreplaces=" not in cores_lume.upstream_path(v.upstream).read_text():
            assert "\nreplaces=" not in cores_lume.generate(v), v.package
