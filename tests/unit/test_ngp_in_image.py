"""neogeo-pocket-core 1.3 (D1, D9): the three Neo Geo Pocket builds and the one of the image.

The upstream build, the CPU-flag one (`_lume`) and its LTO variant are built for the A/B
(tests/device/tuning/ngp-cores.toml); one of them is in the image and in the catalog.
"""

import re

from lume_tool import catalog, cores_lume, tuning
from lume_tool.packages import local_aports
from lume_tool.paths import REPO_ROOT
from lume_tool.targets import get_target

UPSTREAM = "libretro-mednafen-ngp"
BUILDS = (UPSTREAM, f"{UPSTREAM}-lume", f"{UPSTREAM}-lto-lume")
IDS = ("mednafen_ngp", "mednafen_ngp_lume", "mednafen_ngp_lto_lume")
IMAGE = BUILDS[2]


def test_one_ngp_package_in_the_common_list():
    lines = (REPO_ROOT / "rootfs/packages.txt").read_text().splitlines()
    assert [p for p in BUILDS if p in lines] == [IMAGE]
    assert [p for p in BUILDS if p in cores_lume.ADOPTED] == [IMAGE]


def test_ngp_runs_on_the_build_of_the_image():
    cat = catalog.load()
    assert catalog.validate(cat) == []
    core = IDS[BUILDS.index(IMAGE)]
    assert [i for i in IDS if i in cat["cores"]] == [core]
    systems = [s for s in cat["systems"] if s["id"] in ("ngp", "ngpc")]
    assert [(s["core"], s["alt_cores"]) for s in systems] == [(core, [])] * 2


def test_the_consoles_build_the_three_with_the_same_patches():
    for t in ("r36s", "ga36"):
        assert set(BUILDS) <= set(local_aports(get_target(t))), t
    patches = {p.name: p.read_bytes() for p in (REPO_ROOT / "aports" / UPSTREAM).glob("*.patch")}
    assert patches
    for pkg in BUILDS[1:]:
        assert {p.name: p.read_bytes()
                for p in (REPO_ROOT / "aports" / pkg).glob("*.patch")} == patches, pkg


def test_the_ab_plan_compares_the_three_builds():
    path = REPO_ROOT / "tests/device/tuning/ngp-cores.toml"
    plan = tuning.load_plan(path)
    assert set(plan.consoles) == {"ga36", "r36s"}
    assert {c.system for c in plan.cores} == {"ngpc"}
    for c in plan.cores:
        assert {c.core, *(v.core for v in c.variants)} == set(IDS)
    assert not re.search(r"\.(zip|wsc?)\b", path.read_text().lower())
    for console in plan.consoles:
        assert tuning.build_sequences(plan, console, set(), False, None)
