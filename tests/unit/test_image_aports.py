"""An image build compiles only the local aports the image needs (distro-upgrade 4.2):
what the image lists install, the initramfs build inputs, and their local dependencies.
The A/B variants no list installs are built only by `lume pkg`."""

import pytest

from lume_tool import fragments as frag
from lume_tool import pkglists
from lume_tool.packages import BUILD_INPUT_APORTS, image_aports, is_test_only, local_aports
from lume_tool.paths import REPO_ROOT
from lume_tool.targets import get_target

CONSOLES = ("ga36", "r36s")


def _text(name: str) -> str:
    return (REPO_ROOT / "aports" / name / "APKBUILD").read_text()


def _owners(target) -> dict[str, str]:
    owner = {}
    for n in local_aports(target):
        for p in frag.apkbuild_packages(_text(n)) or [n]:
            owner.setdefault(p, n)
    return owner


@pytest.mark.parametrize("console", CONSOLES)
def test_every_listed_local_package_is_built(console):
    target = get_target(console)
    chosen = set(image_aports(target))
    owner = _owners(target)
    for p in pkglists.all_packages(target):
        if p in owner and not is_test_only(REPO_ROOT / "aports" / owner[p] / "APKBUILD"):
            assert owner[p] in chosen, p


@pytest.mark.parametrize("console", CONSOLES)
def test_local_dependencies_of_a_built_aport_are_built(console):
    target = get_target(console)
    chosen = set(image_aports(target))
    owner = _owners(target)
    for n in chosen:
        text = _text(n)
        for d in frag.runtime_deps(text) + frag.build_deps(text):
            if d in owner:
                assert owner[d] in chosen, f"{n} needs {d}"


@pytest.mark.parametrize("console", CONSOLES)
def test_initramfs_inputs_are_built(console):
    target = get_target(console)
    chosen = image_aports(target)
    for n in BUILD_INPUT_APORTS:
        if n in local_aports(target):
            assert n in chosen


@pytest.mark.parametrize("console", CONSOLES)
def test_unlisted_core_variants_are_left_to_lume_pkg(console):
    target = get_target(console)
    chosen = image_aports(target)
    # the image installs the PGO build of FBNeo; the other variants are A/B builds
    assert "libretro-fbneo-pgo-lume" in chosen
    for variant in ("libretro-fbneo-lto-lume", "libretro-fbneo-lume",
                    "libretro-mame2003-plus-lto-lume", "libretro-fbalpha2012-cps1-lume"):
        assert variant not in chosen
    # and the order is the one of local_aports (the build order comes from it)
    assert chosen == [n for n in local_aports(target) if n in set(chosen)]
