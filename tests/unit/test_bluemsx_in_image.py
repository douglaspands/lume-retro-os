"""msx-core 1.3 (D1, D5, D7): the three builds of the blueMSX core and the one in the image.

Every target builds the upstream, _lume and LTO aports. The image has the _lume one until the A/B
of the three (tests/device/tuning/bluemsx-cores.toml) decides. All of them hold the same closed
list of seed files, so no build carries a proprietary BIOS, and they replace each other in it, so
any two install together.
"""

import re
import shutil
import subprocess

import pytest

from lume_tool import catalog, cores_lume, tuning
from lume_tool.packages import aport_arches, local_aports
from lume_tool.paths import REPO_ROOT
from lume_tool.targets import get_target

from test_bluemsx_aport import APORT, EXPECTED, MACHINES, PROPRIETARY, SEED, UPSTREAM, COMMIT

IMAGE = "libretro-bluemsx-lume"
BUILDS = ("libretro-bluemsx", "libretro-bluemsx-lume", "libretro-bluemsx-lto-lume")
IDS = ("bluemsx", "bluemsx_lume", "bluemsx_lto_lume")


def _apkbuild(pkg: str) -> str:
    return (REPO_ROOT / "aports" / pkg / "APKBUILD").read_text()


def test_one_bluemsx_package_in_the_common_list():
    text = (REPO_ROOT / "rootfs/packages.txt").read_text()
    assert re.search(rf"^{re.escape(IMAGE)}$", text, re.M)
    for pkg in set(BUILDS) - {IMAGE}:
        assert not re.search(rf"^{re.escape(pkg)}$", text, re.M), pkg


def test_msx_and_colecovision_run_on_the_build_of_the_image():
    cat = catalog.load()
    assert catalog.validate(cat) == []
    assert cat["cores"]["bluemsx_lume"] == {"package": IMAGE, "file": "bluemsx_lume_libretro.so"}
    assert "bluemsx" not in cat["cores"] and "bluemsx_lto_lume" not in cat["cores"]
    for ident in ("msx", "colecovision"):
        system = next(s for s in cat["systems"] if s["id"] == ident)
        assert system["core"] == "bluemsx_lume" and system["alt_cores"] == [], ident


def test_every_target_builds_the_three_and_the_lto_one_stays_a_console_build():
    for pkg in BUILDS[:2]:
        assert aport_arches(REPO_ROOT / "aports" / pkg / "APKBUILD") == ["all"]
    assert aport_arches(REPO_ROOT / "aports" / BUILDS[2] / "APKBUILD") == ["armv7", "aarch64"]
    for t in ("r36s", "ga36"):
        names = local_aports(get_target(t))
        assert all(p in names for p in BUILDS), t


@pytest.mark.parametrize("pkg", BUILDS)
def test_every_build_replaces_the_other_two(pkg):
    m = re.search(r'^replaces="([^"]*)"$', _apkbuild(pkg), re.M)
    assert m, pkg
    assert set(m.group(1).split()) == set(BUILDS) - {pkg}


def test_generated_aports_are_current_and_the_lume_build_adopted():
    assert "libretro-bluemsx" in cores_lume.CORES
    assert IMAGE in cores_lume.ADOPTED
    assert BUILDS[2] not in cores_lume.ADOPTED
    assert "libretro-bluemsx" not in cores_lume.UPSTREAM_ALSO_IN_IMAGE
    for v in cores_lume.VARIANTS:
        if v.upstream == "libretro-bluemsx":
            assert cores_lume.generate(v) == _apkbuild(v.package), v.package


@pytest.mark.parametrize("pkg", BUILDS)
def test_every_build_has_the_same_patches_and_our_machine_files(pkg):
    names = sorted(p.name for p in (REPO_ROOT / "aports" / pkg).iterdir())
    assert names == sorted(p.name for p in APORT.iterdir())
    for name in set(names) - {"APKBUILD"}:
        assert (REPO_ROOT / "aports" / pkg / name).read_bytes() == (APORT / name).read_bytes(), name


def _package(tmp_path, pkg, extra=None):
    """Run the real package() of one build, up to the point before the _lume wrapper renames the
    library, on a stub of the upstream tree that also has files that must stay out."""
    build = tmp_path / "src" / f"blueMSX-libretro-{COMMIT}"
    for name in [*UPSTREAM, *PROPRIETARY]:
        path = build / "system/bluemsx" / name
        path.parent.mkdir(parents=True, exist_ok=True)
        path.write_text(f"upstream {name}")
    (build / "bluemsx_libretro.so").write_text("core")
    for name in MACHINES.values():
        shutil.copy(APORT / name, tmp_path / "src")
    (tmp_path / "pkg").mkdir()
    if extra:
        path = tmp_path / "pkg" / extra
        path.parent.mkdir(parents=True)
        path.write_text("proprietary")
    function = "package" if pkg == "libretro-bluemsx" else "_upstream_package"
    script = ('srcdir="$1/src"; pkgdir="$1/pkg"; CARCH=armv7\n'
              'error() { echo "ERROR: $*" >&2; }\n'
              f'. "$2"\ncd "$builddir" || exit 9\n{function}\necho done\n')
    return subprocess.run(["sh", "-c", script, "sh", str(tmp_path),
                           str(REPO_ROOT / "aports" / pkg / "APKBUILD")],
                          capture_output=True, text=True)


@pytest.mark.parametrize("pkg", BUILDS)
def test_every_build_seeds_only_the_closed_list(tmp_path, pkg):
    r = _package(tmp_path, pkg)
    assert r.returncode == 0, r.stderr
    files = sorted(str(p.relative_to(tmp_path / "pkg"))
                   for p in (tmp_path / "pkg").rglob("*") if not p.is_dir())
    assert files == EXPECTED


@pytest.mark.parametrize("pkg", BUILDS)
def test_every_build_refuses_a_proprietary_bios(tmp_path, pkg):
    r = _package(tmp_path, pkg, extra=f"{SEED}/Machines/Shared Roms/MSX2P.rom")
    assert r.returncode != 0 and "closed list" in r.stderr
    assert "done" not in r.stdout


@pytest.mark.parametrize("pkg", BUILDS[1:])
@pytest.mark.parametrize("carch,cpu", [("armv7", "-mcpu=cortex-a7"),
                                       ("aarch64", "-mcpu=cortex-a35")])
def test_the_flags_of_the_build_reach_the_make_command_line_and_the_link(tmp_path, pkg, carch,
                                                                         cpu):
    # the Makefile drops CFLAGS and CXXFLAGS of the environment: the compiler gets the flags
    # through PLATFORM_DEFINES, and the link ($(CXX) ... $(LDFLAGS)) through LDFLAGS
    (tmp_path / "work").mkdir()
    (tmp_path / "work" / "a.o").write_text("o")
    script = ('make() { printf "ARG=%s\\n" "$@"; echo "LDFLAGS=$LDFLAGS"; }\n'
              'readelf() { echo ".gnu.lto_.symtab"; }\n'
              'CFLAGS=-Os; CXXFLAGS=-Os; LDFLAGS=-Wl,--as-needed; srcdir=/x\n. "$1"\nbuild\n')
    out = subprocess.run(["sh", "-c", script, "sh", str(REPO_ROOT / "aports" / pkg / "APKBUILD")],
                         cwd=tmp_path / "work", env={"CARCH": carch, "PATH": "/usr/bin:/bin"},
                         capture_output=True, text=True, check=True).stdout.splitlines()
    defines = next(x for x in out if x.startswith("ARG=PLATFORM_DEFINES=")).split()
    ldflags = next(x for x in out if x.startswith("LDFLAGS=")).split()
    for flags in (defines, ldflags):
        assert cpu in flags
        assert ("-flto=auto" in flags) is (pkg == BUILDS[2])
    assert defines[-1] == "-O2"


def test_the_ab_plan_compares_the_three_builds_on_both_systems():
    path = REPO_ROOT / "tests/device/tuning/bluemsx-cores.toml"
    plan = tuning.load_plan(path)
    assert set(plan.consoles) == {"ga36", "r36s"}
    assert {c.system for c in plan.cores} == {"msx", "colecovision"}
    for c in plan.cores:
        assert c.core == "bluemsx_lume"
        assert {c.core, *(v.core for v in c.variants)} == set(IDS)
    assert not any(w in path.read_text().lower() for w in (".zip", ".rom", ".dsk", ".col"))
    for console in plan.consoles:
        assert tuning.build_sequences(plan, console, set(), False, None)
