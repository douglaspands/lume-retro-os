"""Task 11.2 (and 6.5 of r36s-single-card): the vm, ga36 and r36s systems of a build carry
the same userland.

Reads the latest archived images: out/images/vm/latest/manifest.txt and, for the two
systems of the console image, out/images/console/latest/manifest-<layer>.txt; skipped
when one is missing. Only the hardware layer may differ: the kernel and the packages of
board/<layer>/hw-packages.txt (with their dependencies). Mesa is the project's build on every
target (aports/mesa, lume-gpu D2: the drivers differ per architecture, the version does not).
"""

import json
import re

import pytest

from lume_tool import packages
from lume_tool.paths import REPO_ROOT, out_dir


def _targets() -> tuple[str, ...]:
    """The systems to compare. The vm image is out of the build cycle since build-speed D13:
    it only takes part when its latest image is of the same build as the console one."""
    images = out_dir() / "images"
    vm, console = images / "vm" / "latest", images / "console" / "latest"
    if vm.exists() and console.exists() and vm.resolve().name == console.resolve().name:
        return ("vm", "ga36", "r36s")
    return ("ga36", "r36s")


TARGETS = _targets()


def _manifest(target: str) -> dict[str, str]:
    images = out_dir() / "images"
    if target == "vm":
        path = images / "vm" / "latest" / "manifest.txt"
    else:
        path = images / "console" / "latest" / f"manifest-{target}.txt"
    if not path.exists():
        pytest.skip(f"no {target} image built ({path})")
    pkgs = {}
    for line in path.read_text().splitlines():
        if line.startswith("#") or not line.strip():
            continue
        name, version = line.split()
        pkgs[name] = version
    return pkgs


def _listed(path) -> list[str]:
    return [line.split("#", 1)[0].strip() for line in path.read_text().splitlines()
            if line.split("#", 1)[0].strip()]


def test_mesa_is_the_local_build_on_every_target():
    # lume-gpu 3.1: one aport for the vm and both consoles, compared like any arch fragment
    apkbuild = (REPO_ROOT / "aports/mesa/APKBUILD").read_text()
    assert re.search(r'^arch="x86_64 armv7 aarch64"$', apkbuild, re.M)
    assert _arch_fragment("mesa")


def _arch_fragment(name: str) -> bool:
    """A package of ours built per architecture (not noarch): its pkgrel counts the builds of
    that architecture, and a fragment build of one console moves only its own counter, so the
    same source can be r47 on aarch64 and r62 on armv7. A subpackage of Mesa follows Mesa."""
    apkbuild = REPO_ROOT / "aports" / ("mesa" if name.startswith("mesa-") else name) / "APKBUILD"
    return apkbuild.exists() and not packages.is_noarch_aport(apkbuild)


def test_userland_packages_match_in_name_and_version():
    manifests = {t: _manifest(t) for t in TARGETS}
    for name in _listed(REPO_ROOT / "rootfs/packages.txt"):
        versions = {t: m.get(name) for t, m in manifests.items()}
        assert all(versions.values()), f"{name} missing: {versions}"
        if _arch_fragment(name):
            versions = {t: re.sub(r"-r\d+$", "", v) for t, v in versions.items()}
        assert len(set(versions.values())) == 1, f"{name} differs: {versions}"


def test_arch_fragment_compares_pkgver_only():
    assert _arch_fragment("lume-launcher") and _arch_fragment("retroarch") and _arch_fragment("mesa-dri-gallium")
    assert not _arch_fragment("lume-games")      # noarch: one .apk for every console
    assert not _arch_fragment("busybox-openrc")  # Alpine's


def test_every_catalog_core_is_in_both_images():
    catalog = json.loads((REPO_ROOT / "aports/lume-games/files/usr/share/lume/systems.json").read_text())
    used = set()
    for system in catalog["systems"]:
        if system["core"] is not None:  # love and ports have no libretro core
            used |= {system["core"], *system["core_by_arch"].values(), *system["alt_cores"]}
    packages = {catalog["cores"][core]["package"] for core in used}
    for target in TARGETS:
        manifest = _manifest(target)
        missing = sorted(p for p in packages if p not in manifest)
        assert not missing, f"{target} lacks {missing}"


def test_hardware_packages_are_in_their_own_image_only():
    # a hardware package may be listed by several layers (the dongle firmware of both
    # consoles, usb-device-access D9), but never shows up in a layer that does not list it
    manifests = {t: _manifest(t) for t in TARGETS}
    listed = {t: _listed(REPO_ROOT / f"board/{t}/hw-packages.txt") for t in TARGETS}
    for target in TARGETS:
        for name in listed[target]:
            assert name in manifests[target], f"{name} not in the {target} image"
            others = [t for t in TARGETS if name not in listed[t]]
            assert not any(name in manifests[o] for o in others), f"{name} leaked out of {target}"
