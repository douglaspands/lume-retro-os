import hashlib
import re
import subprocess

import pytest

from lume_tool.packages import local_aports
from lume_tool.paths import REPO_ROOT
from lume_tool.targets import get_target

FBALPHA = {
    "cps1": "5542c1848ef81e92db311193b01dc349bc29d7cc",
    "cps2": "e3f3ae46f120228b74d41e2b2862f1fbf1d7eb5b",
    "neogeo": "e092097037d494c50d17c5144a2758d68538061b",
}


def _apkbuild(name: str) -> str:
    return (REPO_ROOT / "aports" / name / "APKBUILD").read_text()


def test_mesa_only_for_vm():
    assert "mesa" in local_aports(get_target("vm"))
    assert "mesa" not in local_aports(get_target("r36s"))
    assert "mesa" not in local_aports(get_target("ga36"))


def test_cores_for_all_targets():
    for t in ("vm", "r36s", "ga36"):
        assert "libretro-pcsx-rearmed" in local_aports(get_target(t))
        assert "retroarch" in local_aports(get_target(t))


@pytest.mark.parametrize("board", sorted(FBALPHA))
def test_fbalpha2012_aport(board):
    # catalog-arcade-sega, D3: one aport per board, pinned commit, license installed
    name = f"libretro-fbalpha2012-{board}"
    text = _apkbuild(name)
    commit = FBALPHA[board]
    assert re.search(r'^arch="all"$', text, re.M)              # armv7, aarch64 and x86_64 (VM)
    assert re.search(r'^license="custom"$', text, re.M)
    assert f'_commit="{commit}"' in text
    assert f"libretro/fbalpha2012_{board}/archive/$_commit.tar.gz" in text
    # one sha512 for the one source tarball, named after the source file
    sums = re.findall(r"^([0-9a-f]{128})  (\S+)$", text, re.M)
    assert sums == [(sums[0][0], f"{name}-{commit}.tar.gz")]
    # the .so goes to /usr/lib/libretro and the FB Alpha license text travels with it
    package = text.split("package() {", 1)[1].split("\n}", 1)[0]
    assert f"fbalpha2012_{board}_libretro.so" in package and "/usr/lib/libretro/" in package
    assert "src/license.txt" in package
    assert "/usr/share/licenses/$pkgname/license.txt" in package
    for t in ("vm", "r36s", "ga36"):
        assert name in local_aports(get_target(t))


# game-experience-tuning 10.1: alternative arcade cores under measurement against fbneo
# aport -> (commit, upstream repo, .so, license file in the source, installed license name)
ALT_ARCADE = {
    "libretro-fbalpha2012": ("0ce31536bef3162fe7e69ff5f555334ec4913cef", "libretro/fbalpha2012",
                             "fbalpha2012_libretro.so", "src/license.txt", "license.txt"),
    "libretro-mame2003-plus": ("2a60eda71ae0fea543a76a43b5d58086a5485256",
                               "libretro/mame2003-plus-libretro", "mame2003_plus_libretro.so",
                               "LICENSE.md", "LICENSE.md"),
    "libretro-mame2000": ("181b42e5da0d2f0c7a2e59244f23633ed594de2e", "libretro/mame2000-libretro",
                          "mame2000_libretro.so", "readme.txt", "readme.txt"),
}


@pytest.mark.parametrize("name", sorted(ALT_ARCADE))
def test_alternative_arcade_aport(name):
    commit, repo, so, src_license, license_name = ALT_ARCADE[name]
    text = _apkbuild(name)
    assert re.search(r'^arch="all"$', text, re.M)              # armv7, aarch64 and x86_64 (VM)
    assert f'_commit="{commit}"' in text
    assert f"https://github.com/{repo}/archive/$_commit.tar.gz" in text
    sums = re.findall(r"^([0-9a-f]{128})  (\S+)$", text, re.M)
    assert sums == [(sums[0][0], f"{name}-{commit}.tar.gz")]
    # non-commercial licenses: declared as custom, the text travels with the binary
    assert re.search(r'^license="custom(:MAME)?"$', text, re.M)
    package = text.split("package() {", 1)[1].split("\n}", 1)[0]
    assert f"/usr/lib/libretro/{so}" in package
    assert f"{src_license} " in package
    assert f"/usr/share/licenses/$pkgname/{license_name}" in package
    # default upstream build, no per-CPU flags (P-10)
    build = text.split("build() {", 1)[1].split("\n}", 1)[0]
    assert not re.search(r"-m(arm|thumb|cpu|tune|arch|fpu)\b|platform=|ARM=|-O[0-3s]", build)
    for t in ("vm", "r36s", "ga36"):
        assert name in local_aports(get_target(t))
    packages = (REPO_ROOT / "rootfs/packages.txt").read_text().split()
    # 10.5 (the user, 2026-11-20): mame2000 lost on every board but one and left the image;
    # its aport stays to measure it again
    assert (name in packages) is (name != "libretro-mame2000")


def test_mame2003_plus_drops_the_initial_exec_tls():
    # musl refuses initial-exec TLS in a dlopen'ed core: prepare() removes the attribute
    text = _apkbuild("libretro-mame2003-plus")
    assert "src/vidhrdw/stvvid.c" in text and 'tls_model("initial-exec")' in text


def _build_env(name: str, carch: str) -> str:
    """Source the APKBUILD for CARCH with a stub make; return the CFLAGS make sees."""
    apkbuild = REPO_ROOT / "aports" / name / "APKBUILD"
    script = (
        'CFLAGS="-Os -fstack-clash-protection"\n'
        'make() { printf "%s\\n" "$CFLAGS"; }\n'
        'cmake() { printf "%s\\n" "$CFLAGS"; }\n'
        '. "$1"\n'
        "build\n"
    )
    out = subprocess.run(["sh", "-c", script, "sh", str(apkbuild)],
                         env={"CARCH": carch, "PATH": "/usr/bin:/bin"},
                         capture_output=True, text=True, check=True)
    return out.stdout.splitlines()[0]


@pytest.mark.parametrize("carch,marm", [("armv7", True), ("aarch64", False), ("x86_64", False)])
def test_picodrive_arm_mode_on_armv7(carch, marm):
    # device-fixes D14 / P-30: picodrive stores handlers as (addr >> 1) in its memory maps,
    # so on armv7 it must be built in ARM mode (Thumb pointers are odd); only on armv7
    cflags = _build_env("libretro-picodrive", carch).split()
    assert ("-marm" in cflags) is marm
    assert "-mthumb" not in cflags
    # the distro flags still reach the build (environment, not a make override)
    assert cflags[:2] == ["-Os", "-fstack-clash-protection"]
    text = _apkbuild("libretro-picodrive")
    # passed through the environment: a make command-line CFLAGS would drop the
    # Makefile's own CFLAGS += lines
    assert re.search(r'^\tCFLAGS="\$CFLAGS \$_cflags" make -f Makefile\.libretro$', text, re.M)
    assert int(re.search(r"^pkgrel=(\d+)$", text, re.M).group(1)) >= 1


def test_ppsspp_arm_mode_on_armv7():
    # same reason and same pattern as picodrive (the JIT calls C functions in ARM mode)
    assert "-marm" in _build_env("libretro-ppsspp", "armv7").split()
    assert "-marm" not in _build_env("libretro-ppsspp", "aarch64").split()
    assert "-marm" not in _build_env("libretro-ppsspp", "x86_64").split()


# --- PSP: PPSSPP (psp-n64-portmaster 2.1) ---

PPSSPP_VERSION = "1.20.4"
PPSSPP_SEED = "/usr/share/lume/bios-seed/PPSSPP"
PPSSPP_OPT = (REPO_ROOT / "aports/lume-retroarch-cfg/files/usr/share/lume/factory/retroarch"
              / "config/PPSSPP/PPSSPP.opt")
# the core options of PPSSPP 1.20.4 the factory file may set, with the values the core
# accepts (libretro/libretro_core_options.h of the v1.20.4 tag)
PPSSPP_OPTION_VALUES = {
    "ppsspp_internal_resolution": {"480x272", "960x544", "1440x816", "1920x1088"},
    "ppsspp_skip_buffer_effects": {"disabled", "enabled"},
    "ppsspp_lazy_texture_caching": {"disabled", "enabled"},
    "ppsspp_spline_quality": {"Low", "Medium", "High"},
    "ppsspp_auto_frameskip": {"disabled", "enabled"},
    "ppsspp_frameskip": {"disabled", *map(str, range(1, 9))},
}


@pytest.mark.parametrize("name", ["libretro-ppsspp", "libretro-ppsspp-lume"])
def test_ppsspp_aport(name):
    text = _apkbuild(name)
    assert re.search(r'^arch="armv7 aarch64 x86_64"$', text, re.M)
    assert re.search(rf"^pkgver={re.escape(PPSSPP_VERSION)}$", text, re.M)
    # GLES2 build (it picks GLES3 at run time where the GPU has it), system FFmpeg 6
    assert "-DUSING_GLES2=ON" in text and "-DUSE_SYSTEM_FFMPEG=ON" in text
    assert re.search(r'^makedepends="[^"]*\bffmpeg6-dev\b', text, re.M)
    for t in ("vm", "r36s", "ga36"):
        assert name in local_aports(get_target(t))
    # one sha512 per source, in the source order: the release tarball (it carries the git
    # submodules) named after the package, then the numbered patches of the folder
    sums = re.findall(r"^(\S+)  (\S+)$", text.split('sha512sums="', 1)[1], re.M)
    assert all(re.fullmatch(r"[0-9a-f]{128}", h) for h, _ in sums)
    names = [n for _, n in sums]
    assert names[0] == f"{name}-{PPSSPP_VERSION}.tar.xz"
    patches = names[1:]
    assert patches == sorted(patches) and all(re.fullmatch(r"\d{4}-[\w.-]+\.patch", p)
                                              for p in patches)
    source = re.search(r'^source="([^"]*)"$', text, re.M).group(1).split()
    assert source[1:] == patches
    assert source[0] == ("$pkgname-$pkgver.tar.xz::https://github.com/hrydgard/ppsspp/"
                         "releases/download/v$pkgver/ppsspp-$pkgver.tar.xz")
    folder = REPO_ROOT / "aports" / name
    assert sorted(p.name for p in folder.iterdir()) == sorted(["APKBUILD", *patches])
    for h, p in sums[1:]:
        assert hashlib.sha512((folder / p).read_bytes()).hexdigest() == h, p
    # both packages ship the same assets and may replace each other's files
    assert re.search(r'^replaces="libretro-ppsspp libretro-ppsspp-lume"$', text, re.M)


def test_ppsspp_tarball_checksum_is_the_same_in_both_aports():
    up = re.search(r"^([0-9a-f]{128})  libretro-ppsspp-\S+\.tar\.xz$",
                   _apkbuild("libretro-ppsspp"), re.M).group(1)
    lume = re.search(r"^([0-9a-f]{128})  libretro-ppsspp-lume-\S+\.tar\.xz$",
                     _apkbuild("libretro-ppsspp-lume"), re.M).group(1)
    assert up == lume


@pytest.mark.parametrize("carch,flags", [
    ("armv7", "-marm -mcpu=cortex-a7 -mfpu=neon-vfpv4 -mfloat-abi=hard"),
    ("aarch64", "-mcpu=cortex-a35"), ("x86_64", "")])
def test_ppsspp_lume_gets_the_cpu_flags(carch, flags):
    cflags = _build_env("libretro-ppsspp-lume", carch).split()
    assert cflags[:2] == ["-Os", "-fstack-clash-protection"]
    assert cflags[2:] == flags.split()


def _ppsspp_package(tmp_path) -> list[str]:
    """Run package() of the upstream aport over a fake build and assets tree."""
    work = tmp_path / "src"
    (work / "build/lib").mkdir(parents=True)
    (work / "build/lib/ppsspp_libretro.so").write_text("so")
    assets = work / "assets"
    for d in ("flash0/font", "lang", "vfpu", "shaders", "ui_images"):
        (assets / d).mkdir(parents=True)
    for f in ("flash0/font/ltn0.pgf", "lang/en_US.ini", "vfpu/vfpu_rcp_lut.dat", "compat.ini",
              "knownfuncs.ini", "langregion.ini", "ppge_atlas.meta", "ppge_atlas.zim",
              "redump.csv", "font_atlas.zim", "shaders/x.fsh", "ui_images/x.png"):
        (assets / f).write_text(f)
    pkgdir = tmp_path / "pkg"
    script = f'pkgdir="{pkgdir}"\n. "$1"\ncd "{work}"\npackage\n'
    subprocess.run(["sh", "-c", script, "sh", str(REPO_ROOT / "aports/libretro-ppsspp/APKBUILD")],
                   env={"CARCH": "aarch64", "PATH": "/usr/bin:/bin"}, check=True)
    return sorted(str(p.relative_to(pkgdir)) for p in pkgdir.rglob("*") if p.is_file())


def test_ppsspp_installs_the_assets_into_the_bios_seed(tmp_path):
    seed = PPSSPP_SEED.lstrip("/")
    assert _ppsspp_package(tmp_path) == sorted([
        "usr/lib/libretro/ppsspp_libretro.so",
        f"{seed}/flash0/font/ltn0.pgf", f"{seed}/lang/en_US.ini",
        f"{seed}/vfpu/vfpu_rcp_lut.dat", f"{seed}/compat.ini", f"{seed}/knownfuncs.ini",
        f"{seed}/langregion.ini", f"{seed}/ppge_atlas.meta", f"{seed}/ppge_atlas.zim"])


def test_ppsspp_factory_options():
    lines = PPSSPP_OPT.read_text().splitlines()
    opts = dict(re.fullmatch(r'(\w+) = "([^"]*)"', line).groups() for line in lines)
    assert len(opts) == len(lines)
    for key, value in opts.items():
        assert value in PPSSPP_OPTION_VALUES[key], (key, value)
    # light defaults for the A33 and the RK3326: native resolution, no framebuffer effects,
    # lazy texture cache, low curve quality
    assert opts == {
        "ppsspp_internal_resolution": "480x272",
        "ppsspp_skip_buffer_effects": "enabled",
        "ppsspp_lazy_texture_caching": "enabled",
        "ppsspp_spline_quality": "Low",
    }
    # PPSSPP 1.20 ignores the auto frameskip while the buffer effects are skipped
    # (Core/HLE/sceDisplay.cpp UseAutoFrameSkip), so the file does not set it
    assert "ppsspp_auto_frameskip" not in opts


# --- Mupen64Plus-Next (psp-n64-portmaster 2.2) ---

MUPEN_COMMIT = "8623e490a8773fcb6c10f424cebbdb0ac44e88ea"
MUPEN_SHA512 = ("878966c5932b4e969c989f2d0b03a0311e5a9fff1c396dc7723e29c13c637e55"
                "1970eaddb2855865698739928fa42705d487bf7ed3bb25c533dd32ea2b2b7b45")
# CARCH -> (make variables, -marm): GLES 3 where the GPU has it (panfrost, the vm), GLES 2
# on the Mali-400 (lima); the dynarec of the architecture; nothing heavy or Vulkan
MUPEN_MAKE = {
    "armv7": ({"ARCH": "arm", "WITH_DYNAREC": "arm", "FORCE_GLES": "1"}, True),
    "aarch64": ({"ARCH": "aarch64", "WITH_DYNAREC": "aarch64", "FORCE_GLES3": "1"}, False),
    "x86_64": ({"ARCH": "x86_64", "WITH_DYNAREC": "x86_64", "FORCE_GLES3": "1"}, False),
}


def _mupen_make(name: str, carch: str) -> tuple[list[str], dict[str, str]]:
    """Source the APKBUILD for CARCH with a stub make; return (CFLAGS, make variables)."""
    apkbuild = REPO_ROOT / "aports" / name / "APKBUILD"
    script = (
        'CFLAGS="-Os"\nCXXFLAGS="-Os"\nexport CFLAGS CXXFLAGS\n'
        'make() { printf "%s\\n" "$CFLAGS"; printf "%s\\n" "$CXXFLAGS"; '
        'for a; do printf "%s\\n" "$a"; done; }\n'
        '. "$1"\n'
        "build\n"
    )
    out = subprocess.run(["sh", "-c", script, "sh", str(apkbuild)],
                         env={"CARCH": carch, "PATH": "/usr/bin:/bin"},
                         capture_output=True, text=True, check=True).stdout.splitlines()
    assert out[0] == out[1]                        # C and C++ get the same flags
    return out[0].split(), dict(a.split("=", 1) for a in out[2:])


@pytest.mark.parametrize("carch", sorted(MUPEN_MAKE))
def test_mupen64plus_next_flags_per_arch(carch):
    expected, marm = MUPEN_MAKE[carch]
    cflags, make = _mupen_make("libretro-mupen64plus-next", carch)
    assert {k: make[k] for k in expected} == expected
    assert not {"FORCE_GLES", "FORCE_GLES3"} - set(expected) & set(make)  # one GLES only
    # the Makefile's own Linux target, with the heavy plugins off
    assert make["platform"] == "unix"
    assert [make[k] for k in ("HAVE_PARALLEL_RSP", "HAVE_PARALLEL_RDP", "HAVE_THR_AL", "LLE")] == ["0"] * 4
    # version pinned (the default runs git in the builder)
    assert make["GIT_VERSION"] == " " + MUPEN_COMMIT[:7]
    assert ("-marm" in cflags) is marm and "-mthumb" not in cflags
    assert cflags[0] == "-Os"                      # distro flags kept (environment, not make)
    # the _lume build: same make variables, the CPU flags of the console instead
    lume_cflags, lume_make = _mupen_make("libretro-mupen64plus-next-lume", carch)
    assert lume_make == make
    assert ("-mcpu=cortex-a7" in lume_cflags) is (carch == "armv7")
    assert ("-mcpu=cortex-a35" in lume_cflags) is (carch == "aarch64")


def test_mupen64plus_next_aport():
    name = "libretro-mupen64plus-next"
    text = _apkbuild(name)
    assert re.search(r'^arch="armv7 aarch64 x86_64"$', text, re.M)
    assert f'_commit="{MUPEN_COMMIT}"' in text
    assert "https://github.com/libretro/mupen64plus-libretro-nx/archive/$_commit.tar.gz" in text
    assert re.findall(r"^([0-9a-f]{128})  (\S+)$", text, re.M) == [
        (MUPEN_SHA512, f"{name}-{MUPEN_COMMIT}.tar.gz")]
    # the x86_64 dynarec is NASM assembly; GLES and EGL from mesa-dev
    assert "mesa-dev" in re.search(r'^makedepends="([^"]*)"$', text, re.M).group(1)
    assert re.search(r'^x86_64\).*makedepends="\$makedepends nasm"', text, re.M)
    package = text.split("package() {", 1)[1].split("\n}", 1)[0]
    assert "/usr/lib/libretro/mupen64plus_next_libretro.so" in package
    # upstream pristine: no patch yet (a change goes in a numbered patch in source=)
    assert not list((REPO_ROOT / "aports" / name).glob("*.patch"))
    for t in ("vm", "r36s", "ga36"):
        assert name in local_aports(get_target(t))
        assert f"{name}-lume" in local_aports(get_target(t))


# --- psp-n64-portmaster 2.3: ParaLLEl N64, the alternative N64 core ---

PARALLEL_N64_COMMIT = "cb83dd0a2b4e18c8a0168e5b0f0b8094046cea3d"
PARALLEL_N64_OPT = (REPO_ROOT / "aports/lume-retroarch-cfg/files/usr/share/lume/factory/retroarch"
                    / "config/ParaLLEl N64/ParaLLEl N64.opt")


def _parallel_n64_make(carch: str) -> tuple[list[str], list[str], list[str]]:
    """Source the aport for CARCH with a stub make; return (CFLAGS, CXXFLAGS, make args)."""
    apkbuild = REPO_ROOT / "aports/libretro-parallel-n64/APKBUILD"
    script = (
        'CFLAGS="-Os -fstack-clash-protection"\nCXXFLAGS="-Os -fstack-clash-protection"\n'
        'make() { printf "%s\\n" "$CFLAGS" "$CXXFLAGS"; for a in "$@"; do printf "%s\\n" "$a"; done; }\n'
        '. "$1"\nbuild\n'
    )
    out = subprocess.run(["sh", "-c", script, "sh", str(apkbuild)],
                         env={"CARCH": carch, "PATH": "/usr/bin:/bin"},
                         capture_output=True, text=True, check=True).stdout.splitlines()
    return out[0].split(), out[1].split(), out[2:]


def test_parallel_n64_aport_pinned():
    text = _apkbuild("libretro-parallel-n64")
    assert re.search(r'^arch="armv7 aarch64 x86_64"$', text, re.M)
    assert f'_commit="{PARALLEL_N64_COMMIT}"' in text
    assert "https://github.com/libretro/parallel-n64/archive/$_commit.tar.gz" in text
    sums = re.findall(r"^([0-9a-f]{128})  (\S+)$", text, re.M)
    assert sums == [(sums[0][0], f"libretro-parallel-n64-{PARALLEL_N64_COMMIT}.tar.gz")]
    package = text.split("package() {", 1)[1].split("\n}", 1)[0]
    assert "/usr/lib/libretro/parallel_n64_libretro.so" in package
    # upstream stays pristine: a change would be a numbered patch in source=
    source = re.search(r'^source="([^"]*)"$', text, re.M | re.S).group(1).split()
    assert all(re.match(r"^\d{4}-[\w.-]+\.patch$", s) for s in source[1:])
    for t in ("vm", "r36s", "ga36"):
        names = local_aports(get_target(t))
        assert "libretro-parallel-n64" in names and "libretro-parallel-n64-lume" in names


@pytest.mark.parametrize("carch,dynarec,cflags", [
    ("armv7", "arm", ["-marm", "-mfpu=neon"]),
    ("aarch64", "aarch64", []),
    ("x86_64", "x86_64", []),
])
def test_parallel_n64_gles2_without_parallel_rdp(carch, dynarec, cflags):
    cf, cxxf, args = _parallel_n64_make(carch)
    # the distro flags first; -marm (and NEON) only on armv7, in C and C++ alike
    for got in (cf, cxxf):
        assert got[:2] == ["-Os", "-fstack-clash-protection"] and got[2:] == cflags
    # GLES2 (GLideN64 off), no ParaLLEl-RDP (Vulkan) nor ParaLLEl RSP, dynarec named
    # (the Makefile takes it from uname -m otherwise), the default unix platform (the board
    # platforms add their own CPU flags)
    assert {"FORCE_GLES=1", "HAVE_PARALLEL=0", "HAVE_PARALLEL_RSP=0",
            f"WITH_DYNAREC={dynarec}"} <= set(args)
    assert not [a for a in args if a.startswith(("platform=", "GLES3=", "HAVE_PARALLEL=1",
                                                 "CFLAGS=", "CXXFLAGS=", "NATIVE_MARCH"))]
    assert ("HAVE_NEON=1" in args) is (carch == "armv7")
    # the upstream commit in the core's version string, not the project's (git rev-parse)
    assert f'GIT_VERSION=" {PARALLEL_N64_COMMIT[:7]}"' in args
    text = _apkbuild("libretro-parallel-n64")
    assert ("nasm" in text) and re.search(r'^x86_64\).*makedepends="\$makedepends nasm"', text, re.M)


def test_parallel_n64_factory_options():
    # light starting options, keys and values of the pinned commit
    # (libretro/libretro_core_options.h): glN64 through GL (GLES2), HLE RSP, dynarec, 320x240
    lines = PARALLEL_N64_OPT.read_text().splitlines()
    assert lines == [
        'parallel-n64-gfxplugin = "gln64"',
        'parallel-n64-gln64-API = "opengl"',
        'parallel-n64-rspplugin = "hle"',
        'parallel-n64-cpucore = "dynamic_recompiler"',
        'parallel-n64-screensize = "320x240"',
    ]
    # the folder is the library_name the core reports, also the corename of its .info
    corenames = (REPO_ROOT / "tests/fixtures/libretro-corenames.txt").read_text()
    assert 'parallel_n64 = "ParaLLEl N64"' in corenames
