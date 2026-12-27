"""msx-core 1.1 (D1, D5): the blueMSX aport and the closed list of what it seeds.

The upstream tree carries proprietary BIOS files, so package() of the aport installs a closed
list and fails when the package holds anything else. The tests run the real package() on a
stub of the upstream tree that has some of those files too.
"""

import hashlib
import re
import shutil
import subprocess

import pytest

from lume_tool.packages import aport_arches, local_aports
from lume_tool.paths import REPO_ROOT
from lume_tool.targets import get_target

APORT = REPO_ROOT / "aports/libretro-bluemsx"
APKBUILD = (APORT / "APKBUILD").read_text()
COMMIT = "75de53a3c851e1e951f09add6b59314cdf06b46b"
SEED = "usr/share/lume/bios-seed"
MACHINES = {"MSX2+": "machine-msx2p.ini", "MSX2": "machine-msx2.ini", "MSX": "machine-msx.ini",
            "COL - ColecoVision": "machine-coleco.ini"}
PATCHES = ["0001-lume-gamepad.patch", "0002-lume-machine.patch",
           "0003-lume-fmopl-tables.patch", "0004-lume-picture.patch",
           "0005-lume-left-stick.patch", "0006-lume-same-state.patch", "0007-lume-link-lockstep.patch", "0008-lume-tv-persistence.patch",
           "0009-lume-steady-transparency.patch",
           "0010-lume-function-keys.patch", "0011-lume-key-map.patch",
           "0012-lume-mouse.patch"]

CBIOS = {
    "MSX - C-BIOS": ["cbios_logo_msx1.rom", "cbios_main_msx1.rom"],
    "MSX2 - C-BIOS": ["cbios_logo_msx2.rom", "cbios_main_msx2.rom", "cbios_sub.rom"],
    "MSX2+ - C-BIOS": ["cbios_logo_msx2+.rom", "cbios_main_msx2+.rom", "cbios_music.rom",
                       "cbios_sub.rom"],
}
UPSTREAM = sorted(
    [f"Databases/{n}.xml" for n in ("colecodb", "msxcaswavdb", "msxromdb", "msxsysromdb")]
    + [f"Machines/{m}/{f}" for m, roms in CBIOS.items() for f in [*roms, "cbios.txt", "config.ini"]])
EXPECTED = sorted(["usr/lib/libretro/bluemsx_libretro.so"] + [f"{SEED}/{f}" for f in UPSTREAM]
                  + [f"{SEED}/Machines/{m}/config.ini" for m in MACHINES])
# upstream files that must stay out
PROPRIETARY = ["Machines/Shared Roms/MSX2P.rom", "Machines/MSX2+/config.ini",
               "Machines/COL - ColecoVision/coleco.rom", "Machines/COL - ColecoVision/config.ini",
               "Machines/MSX2 - C-BIOS/extra.rom", "Databases/segadb.xml"]


@pytest.fixture
def tree(tmp_path):
    """srcdir with the stub upstream tree and our machine files, and an empty pkgdir."""
    build = tmp_path / "src" / f"blueMSX-libretro-{COMMIT}"
    for name in [*UPSTREAM, *PROPRIETARY]:
        path = build / "system/bluemsx" / name
        path.parent.mkdir(parents=True, exist_ok=True)
        path.write_text(f"upstream {name}")
    (build / "bluemsx_libretro.so").write_text("core")
    for name in MACHINES.values():
        shutil.copy(APORT / name, tmp_path / "src")
    (tmp_path / "pkg").mkdir()
    return tmp_path


def _package(tree, text=APKBUILD, call="package"):
    """Source the APKBUILD as abuild does and run package() in builddir."""
    (tree / "APKBUILD").write_text(text)
    script = ('srcdir="$1/src"; pkgdir="$1/pkg"\nerror() { echo "ERROR: $*" >&2; }\n'
              f'. "$1/APKBUILD"\ncd "$builddir" || exit 9\n{call}\n')
    return subprocess.run(["sh", "-c", script, "sh", str(tree)], capture_output=True, text=True)


def _files(tree):
    return sorted(str(p.relative_to(tree / "pkg")) for p in (tree / "pkg").rglob("*")
                  if not p.is_dir())


def test_aport_is_pinned_and_built_for_every_target():
    assert f'_commit="{COMMIT}"' in APKBUILD
    assert "https://github.com/libretro/blueMSX-libretro/archive/$_commit.tar.gz" in APKBUILD
    assert aport_arches(APORT / "APKBUILD") == ["all"]
    for t in ("vm", "r36s", "ga36"):
        assert "libretro-bluemsx" in local_aports(get_target(t))


def test_sources_are_pinned_by_their_checksum():
    sums = {n: h for h, n in re.findall(r"^([0-9a-f]{128})  (\S+)$", APKBUILD, re.M)}
    local = PATCHES + list(MACHINES.values())
    assert sorted(sums) == sorted([f"libretro-bluemsx-{COMMIT}.tar.gz", *local])
    for name in local:
        assert hashlib.sha512((APORT / name).read_bytes()).hexdigest() == sums[name], name


def test_the_patches_are_applied_in_order():
    # abuild applies the patches of source= in its order; their behaviour is tested in C
    # (pad_test.c and machine_test.c, run by tests/bluemsx/run_pad_test.sh in the builder)
    source = re.search(r'^source="([^"]*)"$', APKBUILD, re.M).group(1).split()
    assert [s for s in source if s.endswith(".patch")] == PATCHES
    assert sorted(p.name for p in APORT.glob("*.patch")) == PATCHES


def test_the_gamepad_profile_is_in_both_option_lists():
    # RetroArch reads the v2 list, an older frontend the v1 one
    patch = (APORT / PATCHES[0]).read_text()
    assert patch.count('+      "bluemsx_lume_pad",\n') == 2
    assert patch.count('+      "both"\n') == 2


def test_no_bios_file_in_the_repository_folder():
    assert sorted(p.name for p in APORT.iterdir()) == sorted(
        ["APKBUILD", *PATCHES, *MACHINES.values()])


def test_the_flags_of_the_environment_reach_both_compilers():
    # the Makefile drops CFLAGS and CXXFLAGS of the environment (`:=`)
    script = ('CFLAGS="-Os -mcpu=x"; srcdir=/x; make() { printf "%s\\n" "$@"; }\n'
              '. "$1"\nbuild\n')
    out = subprocess.run(["sh", "-c", script, "sh", str(APORT / "APKBUILD")],
                         capture_output=True, text=True, check=True).stdout.splitlines()
    assert out == ["platform=unix", "PLATFORM_DEFINES=-Os -mcpu=x -O2",
                   f'GIT_VERSION=" {COMMIT[:7]}"']


def test_package_holds_only_the_closed_list(tree):
    r = _package(tree)
    assert r.returncode == 0, r.stderr
    assert _files(tree) == EXPECTED
    for machine, name in MACHINES.items():
        assert (tree / "pkg" / SEED / "Machines" / machine / "config.ini").read_bytes() == (
            APORT / name).read_bytes()


@pytest.mark.parametrize("extra", [
    f"{SEED}/Machines/Shared Roms/MSX2P.rom",
    f"{SEED}/Machines/MSX2 - C-BIOS/extra.rom",
    f"{SEED}/MSX2PEXT.ROM",
    f"{SEED}/Machines/COL - ColecoVision/coleco.rom",
    f"{SEED}/coleco.rom",
    "usr/share/other/bios.bin",
])
def test_package_with_one_extra_bios_file_is_refused(tree, extra):
    path = tree / "pkg" / extra
    path.parent.mkdir(parents=True)
    path.write_text("proprietary")
    r = _package(tree)
    assert r.returncode != 0
    assert "closed list" in r.stderr and extra in r.stderr


def test_an_extra_bios_file_in_the_list_of_the_aport_is_seen_by_this_test(tree):
    # the list itself grows by one BIOS file: package() accepts it, the list above does not
    text = APKBUILD.replace('_seed_upstream="', '_seed_upstream="Machines/Shared Roms/MSX2P.rom\n', 1)
    assert _package(tree, text).returncode == 0
    assert _files(tree) != EXPECTED


def test_a_missing_file_is_refused(tree):
    (tree / "src" / f"blueMSX-libretro-{COMMIT}" / "system/bluemsx/Machines/MSX - C-BIOS/cbios.txt"
     ).unlink()
    assert _package(tree).returncode != 0


def test_the_refusal_stops_a_caller_that_ignores_the_status(tree):
    # the package() that cores_lume generates calls this one with no `|| return 1`
    (tree / "pkg/bios.rom").write_text("proprietary")
    r = _package(tree, call="wrapper() { package; echo continued; }\nwrapper || true")
    assert r.returncode != 0 and "continued" not in r.stdout


def _slots(machine):
    text = (APORT / MACHINES[machine]).read_text()
    # the parser of the core drops a last line without a newline and stops at a blank line
    assert text.endswith("\n") and text.isascii()
    body = text.split("\n[Slots]\n", 1)[1]
    lines = body.splitlines()
    assert all(re.fullmatch(r'\d \d \d \d+ \d+ "[^"]*" ""', x) for x in lines), lines
    return [(int(x.split()[4]), x.split('"')[1]) for x in lines]


def _check_machine_head(machine, names):
    """The comment at the top of our machine file tells the files it asks for."""
    head = (APORT / MACHINES[machine]).read_text().split("[CMOS]", 1)[0]
    for name in names:
        assert name in head


@pytest.mark.parametrize("machine,required,optional", [
    ("MSX2+", {"MSX2P.rom", "MSX2PEXT.rom"}, {57: "PANASONICDISK.rom", 78: "MSX2PMUS.rom"}),
    ("MSX2", {"MSX2.rom", "MSX2EXT.rom"}, {65: "PHILIPSDISK.rom", 78: "MSX2PMUS.rom"}),
    ("MSX", {"MSX.rom"}, {65: "PHILIPSDISK.rom"}),
])
def test_our_machines_ask_for_the_fewest_files(machine, required, optional):
    slots = _slots(machine)
    named = {(t, n.removeprefix("Machines/Shared Roms/")) for t, n in slots if n}
    assert {(t, n) for t, n in named if t in (57, 65, 78)} == set(optional.items())
    assert {n for t, n in named if t not in (57, 65, 78)} == required
    _check_machine_head(machine, required | set(optional.values()))
    # no MoonSound (79) and no MSX-AUDIO (80)
    assert not {t for t, _ in slots} & {79, 80}


def test_our_colecovision_asks_only_for_its_bios():
    machine = "COL - ColecoVision"
    # the BIOS (normal ROM) and the 1 kB of RAM of the console
    assert _slots(machine) == [(20, f"Machines/{machine}/coleco.rom"), (93, "")]
    assert "\n[Board]\ntype=ColecoVision\n" in (APORT / MACHINES[machine]).read_text()
    _check_machine_head(machine, {"coleco.rom"})
