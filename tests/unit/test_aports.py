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
        # PPSSPP builds its FFmpeg copy first (test_ppsspp_ffmpeg_configure covers it)
        "_ffmpeg_build() { :; }\n"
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


# --- PSP: the PPSSPP standalone app (psp-n64-portmaster D9) ---

PPSSPP = "ppsspp-standalone"
PPSSPP_VERSION = "1.20.4"
PPSSPP_LUME_FLAGS = {"armv7": "-marm -mcpu=cortex-a7 -mfpu=neon-vfpv4 -mfloat-abi=hard",
                     "aarch64": "-mcpu=cortex-a35", "x86_64": ""}


def test_ppsspp_aport():
    text = _apkbuild(PPSSPP)
    assert re.search(r'^arch="armv7 aarch64 x86_64"$', text, re.M)
    assert re.search(rf"^pkgver={re.escape(PPSSPP_VERSION)}$", text, re.M)
    # the SDL2 app (no libretro core), GLES2 through the context SDL creates; Vulkan only on
    # aarch64 (the R36S's PanVK, 2.14), through VK_KHR_display
    for flag in ("-DLIBRETRO=OFF", "-DUSING_GLES2=ON", "-DUSING_EGL=OFF",
                 "-DUSE_SYSTEM_LIBSDL2=ON", "--target PPSSPPSDL"):
        assert flag in text, flag
    # its own static FFmpeg (the copy in the tarball, 2.7), no FFmpeg package of the distro
    assert "-DUSE_FFMPEG=ON" in text and "-DUSE_SYSTEM_FFMPEG=OFF" in text
    assert '-DFFMPEG_DIR="$srcdir"/ffmpeg-static' in text
    for key in ("depends", "makedepends", "depends_dev", "checkdepends"):
        value = re.search(rf'^{key}="([^"]*)"$', text, re.M)
        assert value is None or "ffmpeg" not in value.group(1), key
    assert re.search(r'^makedepends="[^"]*\bsdl2-dev\b[^"]*\bzlib-dev\b', text, re.M)
    for t in ("vm", "r36s", "ga36"):
        assert PPSSPP in local_aports(get_target(t))
    # one sha512 per source, in the source order: the release tarball (it carries the git
    # submodules, the FFmpeg copy among them), then the numbered patches of the folder (the
    # opaque back buffer of the A33, D9)
    sums = re.findall(r"^(\S+)  (\S+)$", text.split('sha512sums="', 1)[1], re.M)
    assert all(re.fullmatch(r"[0-9a-f]{128}", h) for h, _ in sums)
    names = [n for _, n in sums]
    assert names[0] == f"ppsspp-{PPSSPP_VERSION}.tar.xz"
    patches = names[1:]
    assert patches == ["0001-sdl-opaque-alpha-before-swap.patch", "0002-lume-state-slots.patch"]
    # 0002: the state info written at boot, the slot read before save and load (2.16)
    states = (REPO_ROOT / "aports" / PPSSPP / patches[1]).read_text()
    assert re.findall(r"^\+\+\+ (\S+)$", states, re.M) == ["b/UI/EmuScreen.cpp"]
    assert states.count("+\t\t\tLumeReadStateSlot();") == 2
    assert '"LUME_STATE_INFO"' in states and '"LUME_STATE_SLOT"' in states
    source = re.search(r'^source="([^"]*)"$', text, re.M).group(1).split()
    assert source[1:] == patches
    assert source[0] == ("ppsspp-$pkgver.tar.xz::https://github.com/hrydgard/ppsspp/"
                         "releases/download/v$pkgver/ppsspp-$pkgver.tar.xz")
    folder = REPO_ROOT / "aports" / PPSSPP
    assert sorted(p.name for p in folder.iterdir()) == sorted(["APKBUILD", *patches])
    for h, p in sums[1:]:
        assert hashlib.sha512((folder / p).read_bytes()).hexdigest() == h, p
    # 0001 only touches the swap of the SDL GL context, with the GL state given back
    patch = (folder / patches[0]).read_text()
    assert re.findall(r"^\+\+\+ (\S+)$", patch, re.M) == ["b/SDL/SDLGLGraphicsContext.cpp"]
    assert "glColorMask(GL_FALSE, GL_FALSE, GL_FALSE, GL_TRUE)" in patch
    assert "glColorMask(mask[0], mask[1], mask[2], mask[3])" in patch


@pytest.mark.parametrize("carch", ["armv7", "aarch64", "x86_64"])
def test_ppsspp_vulkan_only_on_aarch64(tmp_path, carch):
    _, calls = _ppsspp_ffmpeg_configure(tmp_path, carch)
    configure = next(c for c in calls if c.startswith("cmake -B build"))
    on = carch == "aarch64"
    assert ("-DVULKAN=ON" in configure) is on and ("-DVULKAN=OFF" in configure) is not on
    assert ("-DUSE_VULKAN_DISPLAY_KHR=ON" in configure) is on
    # the R36S image carries the driver and the loader; the GA36 has no Vulkan
    def packages(board):
        lines = (REPO_ROOT / f"board/{board}/hw-packages.txt").read_text().splitlines()
        return [ln.strip() for ln in lines if ln.strip() and not ln.startswith("#")]
    r36s, ga36 = packages("r36s"), packages("ga36")
    assert {"vulkan-loader", "mesa-panvk-lume"} <= set(r36s)
    assert "mesa-vulkan-panfrost" not in r36s    # Alpine's PanVK finds no display (2.15)
    assert not {"vulkan-loader", "mesa-panvk-lume"} & set(ga36)


def test_panvk_lume_aport():
    # 2.15: PanVK alone, the image's Mesa version, the display-device patch, only the driver
    # and its ICD file in the package
    text = _apkbuild("mesa-panvk-lume")
    mesa = _apkbuild("mesa")
    version = re.search(r"^pkgver=(\S+)$", mesa, re.M).group(1)
    assert re.search(rf"^pkgver={re.escape(version)}$", text, re.M)
    assert re.search(r'^arch="aarch64"$', text, re.M)
    for flag in ("-Dvulkan-drivers=panfrost", "-Dgallium-drivers= ", "-Dplatforms= ",
                 "-Dmesa-clc=enabled"):
        assert flag in text, flag
    assert re.search(r'^replaces="mesa-vulkan-panfrost"$', text, re.M)
    folder = REPO_ROOT / "aports/mesa-panvk-lume"
    sums = dict((n, h) for h, n in re.findall(r"^([0-9a-f]{128})  (\S+)$", text, re.M))
    patch = "0001-panvk-display-device-for-khr-display.patch"
    assert hashlib.sha512((folder / patch).read_bytes()).hexdigest() == sums[patch]
    assert sums[f"mesa-{version}.tar.xz"] == re.search(
        rf"^([0-9a-f]{{128}})  mesa-{re.escape(version)}\.tar\.xz$", mesa, re.M).group(1)
    package = text.split("package() {", 1)[1]
    assert "usr/lib/libvulkan_panfrost.so" in package
    assert "usr/share/vulkan/icd.d/panfrost_icd.aarch64.json" in package


@pytest.mark.parametrize("carch", ["armv7", "aarch64", "x86_64"])
def test_ppsspp_gets_the_cpu_flags(carch):
    # the flags of the _lume cores (P-114); -marm on armv7, as picodrive (the JIT calls C
    # functions in ARM mode)
    cflags = _build_env(PPSSPP, carch).split()
    assert cflags[:2] == ["-Os", "-fstack-clash-protection"]
    assert cflags[2:] == PPSSPP_LUME_FLAGS[carch].split()


# psp-n64-portmaster 2.7: the FFmpeg components of upstream's ffmpeg/linux_arm.sh and
# linux_arm64.sh (the encoders and the AVI muxer, used only by the frame dump, left out)
PPSSPP_FFMPEG = {
    "decoder": {"h264", "mpeg4", "mpeg2video", "mjpeg", "mjpegb", "aac", "aac_latm", "atrac3",
                "atrac3p", "mp3", "pcm_s16le", "pcm_s8"},
    "demuxer": {"h264", "m4v", "mpegvideo", "mpegps", "mp3", "avi", "aac", "pmp", "oma",
                "pcm_s16le", "pcm_s8", "wav"},
    "parser": {"h264", "mpeg4video", "mpegaudio", "mpegvideo", "aac", "aac_latm"},
}
PPSSPP_FFMPEG_OFF = (
    "--disable-shared", "--disable-debug", "--disable-doc", "--disable-programs",
    "--disable-avdevice", "--disable-avfilter", "--disable-postproc", "--disable-network",
    "--disable-encoders", "--disable-muxers", "--disable-protocols", "--disable-filters",
    "--disable-hwaccels", "--disable-vaapi", "--disable-vdpau", "--disable-xlib",
    "--disable-sdl", "--disable-iconv", "--disable-lzma", "--disable-bzlib")


def _ppsspp_ffmpeg_configure(tmp_path, carch: str) -> tuple[list[str], list[str]]:
    """Run build() of the PPSSPP aport with a fake FFmpeg configure, make and cmake.

    Returns the configure arguments and the make/cmake calls, in order."""
    srcdir = tmp_path / "src"
    ffmpeg = srcdir / f"ppsspp-{PPSSPP_VERSION}" / "ffmpeg"
    ffmpeg.mkdir(parents=True)
    log = tmp_path / "calls"
    configure = ffmpeg / "configure"
    configure.write_text(f'#!/bin/sh\npwd > "{tmp_path}/cwd"\n'
                         f'for a in "$@"; do printf "%s\\n" "$a"; done > "{tmp_path}/args"\n')
    configure.chmod(0o755)
    script = (
        'CFLAGS="-Os -fstack-clash-protection"\n'
        f'srcdir="{srcdir}"\n'
        f'make() {{ echo "make $*" >> "{log}"; }}\n'
        f'cmake() {{ echo "cmake $*" >> "{log}"; }}\n'
        '. "$1"\n'
        'cd "$builddir"\n'
        "build\n"
    )
    subprocess.run(["sh", "-c", script, "sh", str(REPO_ROOT / "aports" / PPSSPP / "APKBUILD")],
                   env={"CARCH": carch, "PATH": "/usr/bin:/bin"}, check=True)
    assert (tmp_path / "cwd").read_text().strip() == str(srcdir / "ffmpeg-build")
    return (tmp_path / "args").read_text().splitlines(), log.read_text().splitlines()


@pytest.mark.parametrize("carch", ["armv7", "aarch64", "x86_64"])
def test_ppsspp_ffmpeg_configure(tmp_path, carch):
    args, calls = _ppsspp_ffmpeg_configure(tmp_path, carch)
    srcdir = tmp_path / "src"
    # FFmpeg first (configure, make, make install), then the PPSSPP build pointing at it
    assert calls[:2] == ["make ", "make install"]
    assert calls[2].startswith("cmake -B build")
    assert calls[-1] == "cmake --build build --target PPSSPPSDL"
    assert f"--prefix={srcdir}/ffmpeg-static" in args
    assert {"--target-os=linux", "--enable-static", "--enable-pic", "--enable-zlib"} <= set(args)
    assert set(PPSSPP_FFMPEG_OFF) <= set(args)
    # --disable-everything before every component switched on, and only the listed ones
    first_on = min(i for i, a in enumerate(args) if a.startswith("--enable-") and "=" in a)
    assert args.index("--disable-everything") < first_on
    on = [a for a in args if re.fullmatch(r"--enable-\w+=\w+", a)]
    for kind, wanted in PPSSPP_FFMPEG.items():
        assert {a.split("=")[1] for a in on if a.startswith(f"--enable-{kind}=")} == wanted, kind
    assert all(a.split("=")[0] in ("--enable-decoder", "--enable-demuxer", "--enable-parser")
               for a in on)
    assert not any(re.match(r"--enable-(encoder|muxer|protocol|filter|indev|outdev|bsf|hwaccel)",
                            a) for a in args)
    # x86_64 (vm image): no assembly (FFmpeg 3.0 wants yasm, its inline asm fails on new binutils)
    assert ("--disable-asm" in args) is (carch == "x86_64")
    # the compiler flags: the distro CFLAGS, after the ARM mode and NEON on armv7, and with the
    # CPU flags of the Lume build at the end (they win over -mfpu=neon)
    extra = next(a for a in args if a.startswith("--extra-cflags=")).split("=", 1)[1].split()
    arch = {"armv7": ["-marm", "-mfpu=neon"]}.get(carch, [])
    lume = PPSSPP_LUME_FLAGS[carch].split()
    assert extra == arch + ["-Os", "-fstack-clash-protection"] + lume


def test_ppsspp_installs_the_app_and_its_assets(tmp_path):
    work = tmp_path / "src"
    (work / "build").mkdir(parents=True)
    (work / "build/PPSSPPSDL").write_text("app")
    for f in ("assets/flash0/font/ltn0.pgf", "assets/lang/en_US.ini", "assets/compat.ini"):
        (work / f).parent.mkdir(parents=True, exist_ok=True)
        (work / f).write_text(f)
    # upstream's line for the ArkOS persona (assets/gamecontrollerdb.txt of v1.20.4) and another
    other = "030000005e0400008e02000010010000,Xbox,a:b0,b:b1,x:b2,y:b3,platform:Linux,"
    persona = ("190000004b4800000011000000010000,GO-Super Controller,a:b1,b:b0,back:b12,"
               "dpdown:b9,dpleft:b10,dpright:b11,dpup:b8,guide:b16,leftshoulder:b4,leftstick:b14,"
               "lefttrigger:b6,leftx:a0,lefty:a1,rightshoulder:b5,rightstick:b15,righttrigger:b7,"
               "rightx:a2,righty:a3,start:b13,x:b2,y:b3,platform:Linux,")
    (work / "assets/gamecontrollerdb.txt").write_text(f"{other}\n{persona}\n")
    pkgdir = tmp_path / "pkg"
    script = f'pkgdir="{pkgdir}"\n. "$1"\ncd "{work}"\npackage\n'
    subprocess.run(["sh", "-c", script, "sh", str(REPO_ROOT / "aports" / PPSSPP / "APKBUILD")],
                   env={"CARCH": "aarch64", "PATH": "/usr/bin:/bin"}, check=True)
    files = sorted(str(p.relative_to(pkgdir)) for p in pkgdir.rglob("*") if p.is_file())
    # the app reads assets/ next to its binary (flash0 too): nothing seeded into bios/
    app = "usr/lib/ppsspp-standalone"
    assert files == sorted([f"{app}/PPSSPPSDL", f"{app}/assets/flash0/font/ltn0.pgf",
                            f"{app}/assets/lang/en_US.ini", f"{app}/assets/gamecontrollerdb.txt",
                            f"{app}/assets/compat.ini"])
    assert (pkgdir / app / "PPSSPPSDL").stat().st_mode & 0o777 == 0o755
    # the buttons by position (the user, 2026-12-02): bottom (B, b0) Cross, right (A, b1)
    # Circle, left (Y, b3) Square, top (X, b2) Triangle; the other lines untouched
    db = (pkgdir / app / "assets/gamecontrollerdb.txt").read_text().splitlines()
    assert db[0] == other
    assert db[1] == (persona.replace("a:b1,b:b0,", "a:b0,b:b1,")
                     .replace("x:b2,y:b3,", "x:b3,y:b2,"))


# --- psp-n64-portmaster 2.3: ParaLLEl N64, the N64 core (Glide64) ---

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
    # starting options, keys and values of the pinned commit (libretro/libretro_core_options.h):
    # Glide64 through GL (GLES2: RetroArch has no Vulkan). Measured on the GA36 on 2026-12-02
    # (a CPU-bound N64 game): Rice ~53 fps with 161 audio underruns in 10 s, Glide64 and glN64
    # full speed with 16, and Rice drew wrong materials; the shared shader against first-use
    # stutter, HLE RSP, dynarec, 320x240. Highest performance (the user, 2026-12-02): low
    # accuracy, and the bilinear filter of the GPU instead of the N64 3-point one in a shader
    lines = PARALLEL_N64_OPT.read_text().splitlines()
    assert lines == [
        'parallel-n64-gfxplugin = "glide64"',
        'parallel-n64-glide64-API = "opengl"',
        'parallel-n64-gfxplugin-accuracy = "low"',
        'parallel-n64-filtering = "bilinear"',
        'parallel-n64-glide64-shared-shader = "enabled"',
        'parallel-n64-rspplugin = "hle"',
        'parallel-n64-cpucore = "dynamic_recompiler"',
        'parallel-n64-screensize = "320x240"',
    ]
    # the folder is the library_name the core reports, also the corename of its .info
    corenames = (REPO_ROOT / "tests/fixtures/libretro-corenames.txt").read_text()
    assert 'parallel_n64 = "ParaLLEl N64"' in corenames
