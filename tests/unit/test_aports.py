import hashlib
import io
import os
import re
import subprocess
import tarfile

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
    # its aport stays to measure it again. fbalpha2012 ships as its Lume build (the QSound state
    # patch, lume-link, 2026-12-21), which replaces the upstream one in the image
    assert (name in packages) is (name not in ("libretro-mame2000", "libretro-fbalpha2012"))
    if name == "libretro-fbalpha2012":
        assert "libretro-fbalpha2012-lume" in packages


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


# --- the _lume cores and their LTO variants (P-10, P-114, lume-gpu 5.2) ---

LUME_CORE_APORTS = sorted(p.parent.name for p in (REPO_ROOT / "aports").glob("libretro-*-lume/APKBUILD"))
LUME_CPU_FLAGS = {"armv7": "-marm -mcpu=cortex-a7 -mfpu=neon-vfpv4 -mfloat-abi=hard",
                  "aarch64": "-mcpu=cortex-a35"}


def _lume_block_code(text: str) -> str:
    """The code (comments dropped) of the generated Lume block of a _lume aport."""
    block = text.split("\n# --- Lume build", 1)[1].split("\nsha512sums=", 1)[0]
    return "\n".join(line.split("#", 1)[0] for line in block.splitlines())


def test_every_lume_core_has_an_lto_variant():
    plain = [n for n in LUME_CORE_APORTS
             if not n.endswith(("-lto-lume", "-cyclone-lume", "-pgo-lume", "-pgogen-lume"))]
    lto = [n for n in LUME_CORE_APORTS if n.endswith("-lto-lume")]
    assert plain and lto == sorted(n.removesuffix("-lume") + "-lto-lume" for n in plain)


@pytest.mark.parametrize("name", LUME_CORE_APORTS)
def test_lume_core_suffix_flags_and_lto(name):
    text = _apkbuild(name)
    lto = name.endswith("-lto-lume")
    # the _lume suffix in the package, the core id and so the .so and .info names
    assert re.search(rf"^pkgname={re.escape(name)}$", text, re.M)
    ident = name.removeprefix("libretro-").replace("-", "_")
    assert ident.endswith("_lto_lume" if lto else "_lume")
    assert f'_lume_id="{ident}"' in text
    assert 'mv "$_libdir/${_lume_core}_libretro.so" "$_so"' in text
    # the CPU flags of each console
    code = _lume_block_code(text)
    for carch, flags in LUME_CPU_FLAGS.items():
        assert f'{carch}) _lume_flags="{flags}" ;;' in code
    # LTO only in the LTO variant, and that one only for the consoles
    assert ("-flto" in code) is lto
    arches = re.search(r'^arch="([^"]*)"$', text, re.M).group(1).split()
    if lto:
        # fat objects only for the core whose build reads an object back (mupen64plus-next)
        fat = " -ffat-lto-objects" if name == "libretro-mupen64plus-next-lto-lume" else ""
        assert code.count(f'_lume_flags="$_lume_flags -flto=auto{fat}"') == 1
        # the consoles only, except an adopted one (the image's core: doom-core 4.8), which
        # builds for every architecture of its upstream
        from lume_tool import cores_lume
        if name in cores_lume.ADOPTED:
            assert arches
        else:
            assert arches and set(arches) <= {"armv7", "aarch64"}
        assert "no LTO bytecode" in code


# lume-gpu 5.11: the recompilers the upstream build leaves off, per console, in the _lume and
# -lto-lume builds only (the upstream aport stays the baseline)
LUME_RECOMPILERS = {
    "libretro-picodrive": ({"armv7": "use_sh2drc=1"}, "sh2_execute_drc"),
    "libretro-gpsp": ({"armv7": "HAVE_DYNAREC=1 CPU_ARCH=arm",
                       "aarch64": "HAVE_DYNAREC=1 CPU_ARCH=arm64"},
                      "execute_arm_translate_internal"),
}


@pytest.mark.parametrize("name", LUME_CORE_APORTS)
def test_lume_core_recompiler_per_arch(name):
    code = _lume_block_code(_apkbuild(name))
    base = (name.removesuffix("-lume").removesuffix("-lto").removesuffix("-pgogen").removesuffix("-pgo")
            .removesuffix("-cyclone"))
    if base not in LUME_RECOMPILERS or name.endswith("-cyclone-lume"):
        assert "_lume_make" not in code and "the recompiler is off" not in code
        return
    args, symbol = LUME_RECOMPILERS[base]
    for carch, value in args.items():
        assert f'{carch}) _lume_make="{value}" ;;' in code
    assert '*) _lume_make="" ;;' in code
    assert code.count("_lume_make=") == len(args) + 1          # x86_64: the upstream build
    assert 'command make "$@" $_lume_make' in code
    # package() checks the dynarec symbol on both consoles
    assert "armv7|aarch64)" in code and f"grep -qw {symbol} " in code


def test_picodrive_upstream_aport_keeps_the_sh2_interpreter_on_armv7():
    # the plain aport is the baseline of the A/B: no recompiler variable of its own
    text = _apkbuild("libretro-picodrive")
    assert "use_sh2drc" not in text.split("build() {", 1)[1]
    assert not (REPO_ROOT / "aports/libretro-gpsp").exists()   # gpsp: Alpine's build


# --- PSP: the PPSSPP standalone app (psp-n64-portmaster D9) ---

PPSSPP = "ppsspp-standalone"
PPSSPP_VERSION = "1.20.4"
PPSSPP_LUME_FLAGS = {"armv7": "-marm -mcpu=cortex-a7 -mfpu=neon-vfpv4 -mfloat-abi=hard",
                     "aarch64": "-mcpu=cortex-a35", "x86_64": ""}


# emulator-code-tuning 2.1: patch -> what keeps it to the driver it was measured on
PPSSPP_SPEED_PATCHES = {
    "0004-vulkan-draws-without-index-buffers.patch": "driverID == VK_DRIVER_ID_MESA_PANVK",
    "0005-gles2-indices-in-client-memory.patch": "gl_extensions.IsGLES && !gl_extensions.GLES3",
    "0006-lima-shorter-jobs.patch": '!strcmp(gl_extensions.model, "Mali400")',
    "0007-vulkan-matrices-in-push-constants.patch": "maxPushConstantsSize >= sizeof(DrawConstants)",
    "0008-vulkan-command-buffer-per-pass.patch": "driverID == VK_DRIVER_ID_MESA_PANVK",
}


# the CPU side: patch -> a line of its change
PPSSPP_CPU_PATCHES = {
    "0010-recycled-command-list-memory.patch": "namespace RecycledMemory",
    "0011-neon-decoder-without-integer-registers.patch": "PPSSPP_ARCH(ARM_NEON)",
    "0012-arm-jumps-with-their-own-branch.patch": "each of these jumps has its own indirect branch",
    "0013-arm-vector-compares-compiled.patch": "case 7:  // vslt",
    "0014-prefetch-commands-and-vertices.patch": "PrefetchRange(Memory::base + list.pc + 128, 1);",
    "0016-build-flags-of-the-profile.patch": "if(LUME_PGO_FLAGS)",
    "0017-arm-vertices-reuse-the-bone-matrix.patch": "Jit_SkipSameWeights(2)",
    "0018-gpu-made-on-the-emulator-thread.patch": "std::lock_guard<std::mutex> lock(pushBufferMutex_);",
    "0019-arm64-vertices-reuse-the-bone-matrix.patch": "Arm64Gen::FixupBranch Jit_SkipSameWeights(int weightSize);",
    "0020-draws-off-the-screen-are-dropped.patch": "bool DrawEngineCommon::CullDeferredDraws()",
    "0022-frame-skip-waits-for-a-real-delay.patch": "static constexpr double autoFrameSkipSlack = 0.5;",
}


@pytest.mark.parametrize("name", [*PPSSPP_SPEED_PATCHES, *PPSSPP_CPU_PATCHES])
def test_ppsspp_speed_patches_say_what_they_gain_and_how_to_check_them(name):
    text = (REPO_ROOT / "aports" / PPSSPP / name).read_text()
    header, diff = text.split("\n--- ", 1)
    for part in ("Why: ", "What: ", "Gain (", "Picture: ", "Origin: ", "After an upgrade: "):
        assert f"\n{part}" in header, part
    assert "@" not in header   # no blank left to fill in
    assert {**PPSSPP_SPEED_PATCHES, **PPSSPP_CPU_PATCHES}[name] in diff
    assert "lume-psp-" not in diff and "LumeVariant" not in diff   # nothing of the test builds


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
    assert re.search(r'^makedepends="[^"]*\bsdl2-compat-dev\b[^"]*\bzlib-dev\b', text, re.M)
    assert not re.search(r"\bsdl2-dev\b", text.split('sha512sums="', 1)[0].split("source=", 1)[0])
    for t in ("vm", "r36s", "ga36"):
        assert PPSSPP in local_aports(get_target(t))
    # one sha512 per source, in the source order: the release tarball (it carries the git
    # submodules, the FFmpeg copy among them), then the numbered patches of the folder (the
    # opaque back buffer of the A33, D9)
    sums = re.findall(r"^(\S+)  (\S+)$", text.split('sha512sums="', 1)[1], re.M)
    assert all(re.fullmatch(r"[0-9a-f]{128}", h) for h, _ in sums)
    names = [n for _, n in sums]
    assert names[0] == f"ppsspp-{PPSSPP_VERSION}.tar.xz"
    patches = [n for n in names[1:] if n.endswith(".patch")]
    assert patches == ["0001-sdl-opaque-alpha-before-swap.patch", "0002-lume-state-slots.patch",
                       "0003-lume-border-on-the-black-bars.patch", *PPSSPP_SPEED_PATCHES,
                       "0009-sound-after-a-crash.patch", *PPSSPP_CPU_PATCHES]
    # the PGO profiles, one per architecture that has one, byte copies of aports/_pgo; only names of sources
    profiles = [n for n in names[1:] if n.endswith(".tar.xz")]
    arches = re.search(r'^_lume_pgo_arches="([^"]*)"$', text, re.M).group(1).split()
    assert profiles == [f"{PPSSPP}-{a}.tar.xz" for a in arches]
    for a, n in zip(arches, profiles):
        data = (REPO_ROOT / "aports/_pgo" / n).read_bytes()
        assert data == (REPO_ROOT / "aports" / PPSSPP / n).read_bytes()
        with tarfile.open(fileobj=io.BytesIO(data)) as tar:
            inside = tar.getnames()
        assert len(inside) > 400
        assert all(re.match(rf"pgo-profile-{a}/build#CMakeFiles#(Core|Common)\.dir#.*\.gcda$", i) for i in inside)
    # 0009: a copy that died does not count as open, the next one would have no sound
    crash = (REPO_ROOT / "aports" / PPSSPP / patches[8]).read_text()
    assert re.findall(r"^\+\+\+ (\S+)$", crash, re.M) == ["b/Core/Instance.cpp"]
    assert "flock(hIDMapFile, LOCK_EX | LOCK_NB) == 0" in crash
    # 0003: the border on the black bars, off without LUME_BORDER; one dot of the art for each dot
    # of the screen, though the SDL build counts the width one too many (launcher-adjustments 25.3)
    border = (REPO_ROOT / "aports" / PPSSPP / patches[2]).read_text()
    assert re.findall(r"^\+\+\+ (\S+)$", border, re.M) == [
        "b/GPU/Common/PresentationCommon.cpp", "b/GPU/Common/PresentationCommon.h"]
    assert '+	const char *borderPath = getenv("LUME_BORDER");' in border
    assert "px / artW, py / artH" in border and "&samplerNearest_" in border
    # 0002: the state info written at boot, the slot read before save and load (2.16)
    states = (REPO_ROOT / "aports" / PPSSPP / patches[1]).read_text()
    assert re.findall(r"^\+\+\+ (\S+)$", states, re.M) == ["b/UI/EmuScreen.cpp"]
    assert states.count("+\t\t\tLumeReadStateSlot();") == 2
    assert '"LUME_STATE_INFO"' in states and '"LUME_STATE_SLOT"' in states
    source = re.search(r'^source="([^"]*)"$', text, re.M).group(1).split()
    assert source[1:] == names[1:]
    assert source[0] == ("ppsspp-$pkgver.tar.xz::https://github.com/hrydgard/ppsspp/"
                         "releases/download/v$pkgver/ppsspp-$pkgver.tar.xz")
    folder = REPO_ROOT / "aports" / PPSSPP
    assert sorted(p.name for p in folder.iterdir()) == sorted(["APKBUILD", *names[1:]])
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
    # PanVK from the project's Mesa (lume-gpu 3.1), with the display-device patch
    # (lume-gpu-0001, formerly the mesa-panvk-lume aport of psp-n64-portmaster 2.15)
    assert {"vulkan-loader", "mesa-vulkan-panfrost"} <= set(r36s)
    assert not {"vulkan-loader", "mesa-vulkan-panfrost"} & set(ga36)


# --- Mesa: the project's Mesa on every target (lume-gpu D2, task 3.1) ---

# Alpine v3.25's series for Mesa 26.3.1 (llvm22-armhf is in 26.2.0, distro-upgrade 3.1)
MESA_ALPINE_PATCHES = ["23575.patch", "riscv64-tls.patch"]
# the vm's meson options before lume-gpu: its driver set and behaviour stay the same
MESA_VM_OPTIONS = {
    "-Db_ndebug=true", "-Db_lto=false", "-Dallow-kcmp=enabled", "-Dexpat=enabled",
    "-Dshader-cache=enabled", "-Dxmlconfig=enabled", "-Dzstd=enabled",
    "-Dbackend_max_links=2", "-Dbuild-tests=false", "-Ddri-drivers-path=/usr/lib/dri",
    "-Dgallium-drivers=llvmpipe,virgl", "-Dvulkan-drivers=", "-Dplatforms=",
    "-Dllvm=enabled", "-Dshared-llvm=enabled", "-Dgbm=enabled", "-Dglx=disabled",
    "-Dopengl=true", "-Dgles1=disabled", "-Dgles2=enabled", "-Degl=enabled",
    "-Dgallium-rusticl=false", "-Dgallium-va=disabled", "-Dvideo-codecs=",
}
MESA_CLC_TARGETS = ["src/compiler/clc/mesa_clc", "src/compiler/spirv/vtn_bindgen2",
                    "src/panfrost/clc/panfrost_compile"]


def _mesa_run(tmp_path, carch: str, body: str) -> str:
    """Source the Mesa APKBUILD for CARCH (srcdir in tmp_path) and run `body`; stdout."""
    script = f'srcdir="{tmp_path}/src"\n. "$1"\n' + body
    out = subprocess.run(["sh", "-c", script, "sh", str(REPO_ROOT / "aports/mesa/APKBUILD")],
                         env={"CARCH": carch, "PATH": f"{tmp_path}/bin:/usr/bin:/bin"},
                         capture_output=True, text=True, check=True)
    return out.stdout


def _mesa_build(tmp_path, carch: str) -> list[list[str]]:
    """Run build() of the Mesa aport with fake abuild-meson and meson; the calls, in order."""
    bin_dir = tmp_path / "bin"
    bin_dir.mkdir()
    log = tmp_path / "calls"
    for tool in ("abuild-meson", "meson"):
        stub = bin_dir / tool
        stub.write_text(f'#!/bin/sh\nprintf "%s" "{tool}" >> "{log}"\n'
                        f'for a in "$@"; do printf "\\037%s" "$a" >> "{log}"; done\n'
                        f'echo >> "{log}"\n')
        stub.chmod(0o755)
    _mesa_run(tmp_path, carch, 'mkdir -p "$builddir"\ncd "$builddir"\nbuild\n')
    return [line.split("\x1f") for line in log.read_text().splitlines()]


def _setup_options(call: list[str]) -> list[str]:
    assert call[0] == "abuild-meson" and call[-2] == "."
    return call[1:-2]


def test_mesa_for_every_target():
    text = _apkbuild("mesa")
    assert re.search(r'^arch="x86_64 armv7 aarch64"$', text, re.M)
    for t in ("vm", "r36s", "ga36"):
        assert "mesa" in local_aports(get_target(t))
    # the local repository wins over Alpine's mesa (26.3.1-r0 in v3.25)
    assert int(re.search(r"^pkgrel=(\d+)$", text, re.M).group(1)) >= 100
    assert not (REPO_ROOT / "aports/mesa-panvk-lume").exists()


def test_eudev_is_alpines_release_with_the_crash_fix():
    # udevd 3.2.15 dies at the coldplug of the boot (eudev pull request 304): Alpine's release
    # and patches plus that one; only the main package, so nothing that builds against libudev
    # (mesa, retroarch) is rebuilt
    text = _apkbuild("eudev")
    folder = REPO_ROOT / "aports/eudev"
    assert re.search(r"^pkgver=3\.2\.15$", text, re.M)
    assert int(re.search(r"^pkgrel=(\d+)$", text, re.M).group(1)) >= 100
    assert "subpackages=" not in text
    source = re.search(r'^source="([^"]*)"$', text, re.M).group(1).split()
    assert source[1:] == ["load-fbcon.patch", "no-sgx.patch",
                          "lume-0001-udevd-keep-a-copy-of-the-event-devnode.patch"]
    assert sorted(p.name for p in folder.iterdir() if p.name not in ("src", "tmp")) == sorted(
        ["APKBUILD", "eudev.trigger", *source[1:]])
    for t in ("r36s", "ga36"):
        assert "eudev" in local_aports(get_target(t))


def test_umtprd_is_alpines_release_with_our_patch():
    # card 2 as a second storage that comes and goes (second-card 2.6)
    text = _apkbuild("umtprd")
    folder = REPO_ROOT / "aports/umtprd"
    assert re.search(r"^pkgver=1\.8\.1$", text, re.M)
    assert int(re.search(r"^pkgrel=(\d+)$", text, re.M).group(1)) >= 100
    assert "subpackages=" not in text
    patch = folder / "lume-0001-guarded-storages-and-events.patch"
    assert f"{hashlib.sha512(patch.read_bytes()).hexdigest()}  {patch.name}" in text
    for t in ("r36s", "ga36"):
        assert "umtprd" in local_aports(get_target(t))


def test_mesa_vm_keeps_its_set(tmp_path):
    calls = _mesa_build(tmp_path, "x86_64")
    setups = [c for c in calls if c[0] == "abuild-meson"]
    assert len(setups) == 1 and setups[0][-1] == "output"
    assert set(_setup_options(setups[0])) == MESA_VM_OPTIONS
    assert calls[-1] == ["meson", "compile", "-C", "output"]


@pytest.mark.parametrize("carch,gallium,vulkan", [("armv7", "lima", ""),
                                                  ("aarch64", "panfrost", "panfrost")])
def test_mesa_console_drivers_without_llvm(tmp_path, carch, gallium, vulkan):
    calls = _mesa_build(tmp_path, carch)
    main = next(c for c in calls if c[0] == "abuild-meson" and c[-1] == "output")
    opts = _setup_options(main)
    assert len(opts) == len(set(opts))
    # one gallium driver (kmsro is enabled by meson with it); PanVK only on aarch64
    assert [o for o in opts if o.startswith("-Dgallium-drivers=")] == [f"-Dgallium-drivers={gallium}"]
    assert [o for o in opts if o.startswith("-Dvulkan-drivers=")] == [f"-Dvulkan-drivers={vulkan}"]
    for o in ("-Dllvm=disabled", "-Dshared-llvm=disabled", "-Ddraw-use-llvm=false",
              "-Dspirv-tools=disabled", "-Dplatforms=", "-Dglx=disabled", "-Degl=enabled",
              "-Dgbm=enabled", "-Dgles2=enabled", "-Dgallium-rusticl=false"):
        assert o in opts, o
    assert not [o for o in opts if "llvmpipe" in o or "virgl" in o or o == "-Dllvm=enabled"]
    # the rest is the vm's, so the consoles and the vm differ only in drivers and LLVM
    common = {o for o in MESA_VM_OPTIONS
              if not o.startswith(("-Dgallium-drivers=", "-Dvulkan-drivers=", "-Dllvm=",
                                   "-Dshared-llvm="))}
    assert common <= set(opts)
    assert calls[-1] == ["meson", "compile", "-C", "output"]


def test_mesa_armv7_needs_no_clc_programs(tmp_path):
    calls = _mesa_build(tmp_path, "armv7")
    assert [c for c in calls if c[0] == "abuild-meson"][0][-1] == "output"
    assert not [c for c in calls if "output-clc" in c]
    opts = _setup_options(calls[0])
    assert not [o for o in opts if "clc" in o or "precomp" in o]


def test_mesa_aarch64_host_programs_first(tmp_path):
    # panfrost and PanVK precompile OpenCL C shaders: mesa_clc, vtn_bindgen2 and
    # panfrost_compile (LLVM, build time only) come first from the same tree, then the
    # packaged build takes them as system programs, without LLVM
    calls = _mesa_build(tmp_path, "aarch64")
    clc = _setup_options(calls[0])
    assert calls[0][-1] == "output-clc"
    assert {"-Dllvm=enabled", "-Dmesa-clc=enabled", "-Dprecomp-compiler=enabled",
            "-Dvulkan-drivers=panfrost", "-Dgallium-drivers="} <= set(clc)
    assert calls[1] == ["meson", "compile", "-C", "output-clc", *MESA_CLC_TARGETS]
    main = _setup_options(calls[2])
    assert calls[2][-1] == "output"
    assert {"-Dmesa-clc=system", "-Dprecomp-compiler=system"} <= set(main)
    links = tmp_path / "src/clc-bin"
    builddir = tmp_path / "src/mesa-26.3.1"
    for target in MESA_CLC_TARGETS:
        link = links / target.rsplit("/", 1)[1]
        assert link.is_symlink() and link.readlink() == builddir / "output-clc" / target


@pytest.mark.parametrize("carch", ["x86_64", "armv7", "aarch64"])
def test_mesa_llvm_only_where_it_belongs(tmp_path, carch):
    out = _mesa_run(tmp_path, carch, 'echo "$makedepends"\necho "--"\necho $subpackages\n')
    makedepends, subpackages = out.split("--\n")
    makedepends = set(makedepends.split())
    # Alpine v3.25's LLVM for this Mesa, with the libclc of the same LLVM
    llvm = {"llvm23-dev", "clang23-dev", "libclc-dev~23", "spirv-llvm-translator-dev"}
    # x86_64: llvmpipe; aarch64: the build-time host programs only; armv7: nothing of LLVM
    expected = {"x86_64": {"llvm23-dev"}, "armv7": set(), "aarch64": llvm}[carch]
    assert makedepends & llvm == expected
    names = [s.split(":")[0] for s in subpackages.split()]
    assert names[:5] == ["mesa-dev", "mesa-dri-gallium", "mesa-egl", "mesa-gles", "mesa-gbm"]
    # the Vulkan driver only on the R36S's architecture; the Mali-400 has no Vulkan
    assert ("mesa-vulkan-panfrost" in names) is (carch == "aarch64")
    assert len(names) == 5 + (carch == "aarch64")


@pytest.mark.parametrize("carch", ["x86_64", "armv7", "aarch64"])
def test_mesa_dev_subpackage_keeps_dev_files_out_of_the_images(tmp_path, carch):
    # lume-gpu 3.5: without a -dev subpackage abuild left the .pc files in mesa and its
    # pkg-config dependencies (libdrm-dev, linux-headers, pkgconf) reached the base slot
    out = _mesa_run(tmp_path, carch, 'echo $subpackages\necho "--"\necho $depends_dev\n')
    subpackages, depends_dev = out.split("--\n")
    names = [s.split(":")[0] for s in subpackages.split()]
    # first, with abuild's default split: it takes the unversioned .so links before
    # egl() and gles() move libEGL.so* and libGLES*.so*
    assert subpackages.split()[0] == "mesa-dev"
    assert names.count("mesa-dev") == 1
    assert depends_dev.split() == ["libdrm-dev"]
    text = _apkbuild("mesa")
    assert not re.search(r"^dev\(\)", text, re.M)
    # what the images install: the runtime subpackages only, never mesa-dev
    lists = [REPO_ROOT / "rootfs/packages.txt",
             *sorted((REPO_ROOT / "board").glob("*/hw-packages.txt"))]
    for path in lists:
        listed = {ln.split("#", 1)[0].strip() for ln in path.read_text().splitlines()}
        assert "mesa-dev" not in listed, path
    # the builds that link GLES/EGL still find it as a build dependency
    for name in ("retroarch", "ppsspp-standalone", "libretro-parallel-n64-lume",
                 "libretro-mupen64plus-next-lume"):
        makedepends = re.search(r'^makedepends="([^"]*)"', _apkbuild(name), re.M).group(1)
        assert "mesa-dev" in makedepends.split(), name


@pytest.mark.parametrize("carch", ["x86_64", "armv7", "aarch64"])
def test_retroarch_vulkan_only_on_aarch64(carch):
    """lume-gpu 4.16: the R36S's RetroArch gets Vulkan (khr_display on KMS) for the PanVK; the
    GA36 (armv7, Mali-400) and the vm stay GLES only (glslang comes with Vulkan: the configure
    refuses Vulkan without it)."""
    path = REPO_ROOT / "aports/retroarch/APKBUILD"
    out = subprocess.run(["sh", "-c", f'CARCH={carch}; . "{path}"; '
                                      'printf "%s\\n%s\\n%s\\n" "$_vulkan" "$makedepends" "$depends"'],
                         capture_output=True, text=True, check=True).stdout.splitlines()
    flags, makedepends, depends = out[0].split(), " ".join(out[1:-1]).split(), out[-1].split()
    if carch == "aarch64":
        assert {"--enable-vulkan", "--enable-vulkan_display"} <= set(flags)
        assert not [f for f in flags if "glslang" in f]
        assert "vulkan-loader-dev" in makedepends and "vulkan-loader" in depends
    else:
        assert flags == ["--disable-vulkan"]
        assert "vulkan-loader-dev" not in makedepends and "vulkan-loader" not in depends
    assert '$_vulkan \\' in path.read_text() and "--disable-vulkan \\" not in path.read_text()


@pytest.mark.parametrize("name", ["libretro-parallel-n64", "libretro-parallel-n64-lume"])
@pytest.mark.parametrize("carch", ["x86_64", "armv7", "aarch64"])
def test_parallel_rdp_on_no_arch(name, carch):
    """lume-gpu 4.18 (P-140): ParaLLEl-RDP faults the R36S's Mali-G31 through PanVK, so no arch
    builds it (the user, 2026-12-13: only the efficient core); the build line takes
    HAVE_PARALLEL from the arch's options, never a fixed value."""
    path = REPO_ROOT / "aports" / name / "APKBUILD"
    opts = subprocess.run(["sh", "-c", f'CARCH={carch}; . "{path}"; printf "%s" "$_make_opts"'],
                          capture_output=True, text=True, check=True).stdout.split()
    assert "HAVE_PARALLEL=0" in opts
    text = path.read_text()
    assert "HAVE_PARALLEL=0 HAVE_PARALLEL_RSP" not in text and "HAVE_PARALLEL_RSP=0" in text


@pytest.mark.parametrize("carch", ["x86_64", "armv7", "aarch64"])
def test_mesa_classic_tls_dialect_on_armv7(tmp_path, carch):
    # lume-gpu 3.5: with gnu2 TLS descriptors (R_ARM_TLS_DESC) the GL entry points read a
    # garbage current context on the GA36 and lume-ui died with SIGBUS. Alpine's APKBUILD
    # forces the classic dialect on 32-bit ARM; an -mtls-dialect in CFLAGS also makes
    # Mesa's meson skip its own gnu2 probe
    bin_dir = tmp_path / "bin"
    bin_dir.mkdir()
    log = tmp_path / "flags"
    (bin_dir / "abuild-meson").write_text(f'#!/bin/sh\necho "$CFLAGS|$CXXFLAGS" >> "{log}"\n')
    (bin_dir / "meson").write_text("#!/bin/sh\n")
    for tool in bin_dir.iterdir():
        tool.chmod(0o755)
    _mesa_run(tmp_path, carch, 'mkdir -p "$builddir"\ncd "$builddir"\nbuild\n')
    lines = log.read_text().splitlines()
    assert lines
    for line in lines:
        for flags in line.split("|"):
            dialects = [f for f in flags.split() if f.startswith("-mtls-dialect=")]
            assert dialects == (["-mtls-dialect=gnu"] if carch == "armv7" else [])


def test_mesa_packages_never_link_llvm():
    text = _apkbuild("mesa")
    vulkan = text.split("_vulkan_panfrost() {", 1)[1].split("\n}", 1)[0]
    assert "amove usr/lib/libvulkan_panfrost.so" in vulkan
    assert "amove usr/share/vulkan/icd.d/panfrost_icd.*.json" in vulkan
    # the host programs stay in their build folder: only the packaged build is installed
    package = text.split("package() {", 1)[1].split("\n}", 1)[0]
    assert "-C output\n" in package and "output-clc" not in package


# lume-gpu patches of one architecture, added to source= after the common series
MESA_ARCH_PATCHES = {"armv7": ["lume-gpu-0008-lima-hide-the-shadow-samplers-of-es.patch"], "aarch64": [], "x86_64": []}
# numbers that are not in the package and are not used again: 0007 is kept as a document (gpu-driver-tuning)
MESA_NUMBERS_LEFT_OUT = {7}


def test_mesa_patch_series():
    # the pinned tarball, Alpine's patches, the project's numbered lume-gpu series, then the
    # ones of a single architecture, as the shell of abuild reads them
    text = _apkbuild("mesa")
    folder = REPO_ROOT / "aports/mesa"
    common = re.search(r'^source="([^"]*)"$', text, re.M).group(1).split()
    assert common[0] == "https://mesa.freedesktop.org/archive/mesa-${pkgver/_/-}.tar.xz"
    patches = common[1:]
    assert patches[:len(MESA_ALPINE_PATCHES)] == MESA_ALPINE_PATCHES
    lume = patches[len(MESA_ALPINE_PATCHES):]
    assert lume, "the lume-gpu series starts with the PanVK display device"
    assert lume[0] == "lume-gpu-0001-panvk-display-device-for-khr-display.patch"
    for carch, own in MESA_ARCH_PATCHES.items():
        out = subprocess.run(["bash", "-c", '. ./APKBUILD && printf "%s\\n@@\\n%s\\n" "$source" "$sha512sums"'], cwd=folder,
                             env={"PATH": os.environ["PATH"], "CARCH": carch}, check=True, capture_output=True, text=True).stdout
        source, sums = (x.split() for x in out.split("@@"))
        assert source[1:] == [*patches, *own], carch
        # one sha512 per source, in the source order; the tarball's is the pinned one
        assert sums[1::2] == ["mesa-26.3.1.tar.xz", *patches, *own], carch
        assert all(re.fullmatch(r"[0-9a-f]{128}", h) for h in sums[::2])
        assert sums[0].startswith("9d56fe98a0b3199f")
        for h, name in zip(sums[2::2], sums[3::2], strict=True):
            assert hashlib.sha512((folder / name).read_bytes()).hexdigest() == h, name
    # every file of the folder is used once, and no number is skipped or used twice
    alone = [name for own in MESA_ARCH_PATCHES.values() for name in own]
    assert sorted(x.name for x in folder.iterdir()) == sorted(["APKBUILD", *patches, *alone])
    for name in lume + alone:
        assert re.fullmatch(r"lume-gpu-\d{4}-[a-z0-9-]+\.patch", name), name
    numbers = [int(name.split("-")[2]) for name in lume + alone]
    assert numbers == [n for n in range(1, max(numbers) + 1) if n not in MESA_NUMBERS_LEFT_OUT]


def test_mesa_panvk_display_patch():
    # lume-gpu-0001: VK_KHR_display gets the KMS device of the display (rockchip-drm on the
    # RK3326, another DRM device than panfrost), as v3dv does; only PanVK's WSI is touched
    patch = (REPO_ROOT / "aports/mesa/lume-gpu-0001-panvk-display-device-for-khr-display.patch"
             ).read_text()
    assert re.findall(r"^\+\+\+ (\S+)$", patch, re.M) == [
        "b/src/panfrost/vulkan/panvk_physical_device.h", "b/src/panfrost/vulkan/panvk_wsi.c"]
    assert "panvk_find_display_fd" in patch and "DRM_MODE_CONNECTED" in patch
    assert "physical_device->display_fd," in patch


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
    # GLES2 (GLideN64 off), no ParaLLEl RSP, dynarec named (the Makefile takes it from uname -m
    # otherwise), the default unix platform (the board platforms add their own CPU flags);
    # no ParaLLEl-RDP (Vulkan) on any arch (lume-gpu 4.18, P-140)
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


def test_mimalloc_aport_is_pinned_and_never_in_an_image():
    # lume-gpu 5.3 (D11 item 3): an A/B preload, test only
    text = _apkbuild("mimalloc")
    assert re.search(r'^pkgver=2\.5\.2$', text, re.M)
    assert re.search(r'^arch="armv7 aarch64"$', text, re.M)
    assert "github.com/microsoft/mimalloc/archive/v$pkgver.tar.gz" in text
    sums = re.findall(r"^([0-9a-f]{128})  (\S+)$", text, re.M)
    assert sums == [(sums[0][0], "mimalloc-2.5.2.tar.gz")]
    assert "-DMI_NO_OPT_ARCH=ON" in text and "-DMI_SECURE=OFF" in text
    for t in ("r36s", "ga36"):
        assert "mimalloc" in local_aports(get_target(t))
    # in no package list of the images, nor as a dependency of a local aport
    lists = [REPO_ROOT / "rootfs/packages.txt", *(REPO_ROOT / "board").glob("*/*packages*.txt")]
    for path in lists:
        assert "mimalloc" not in path.read_text().split(), path
    for apkbuild in (REPO_ROOT / "aports").glob("*/APKBUILD"):
        if apkbuild.parent.name != "mimalloc":
            assert not re.search(r"^\s*(depends|makedepends)=.*\bmimalloc\b", apkbuild.read_text(),
                                 re.M), apkbuild


# --- lume-gpu 4.5: the conformance suites (test packages, never in an image) ---

DEQP = {
    # aport -> (pkgver, arch, upstream tarball, externals: folder under external/ -> commit)
    "deqp-gles": ("3.2.14.0", "armv7 aarch64", "VK-GL-CTS-opengl-es-cts-3.2.14.0.tar.gz", {
        "spirv-tools": "65b2ace21293057714b7fa1e87bd764d3dcef305",
        "glslang": "7881226269b1596feb604515743f528f02041375",
        "spirv-headers": "babee77020ff82b571d723ce2c0262e2ec0ee3f1",
        "amber": "83c140b6f67f45220956b1971e83a53588b4c426",
        "jsoncpp": "9059f5cad030ba11d37818847443a53918c327b1"}),
    "deqp-vk": ("1.4.4.2", "aarch64", "VK-GL-CTS-vulkan-cts-1.4.4.2.tar.gz", {
        "spirv-tools": "b8b90dba56eb8c75050a712188d662fd51c953df",
        "glslang": "38f6708b6b6f213010c51ffa8f577a7751e12ce7",
        "spirv-headers": "97e96f9e9defeb4bba3cfbd034dec516671dd7a3",
        "amber": "57ba1ca211b6f4890c013dcf42cb16069ae916dd",
        "jsoncpp": "9059f5cad030ba11d37818847443a53918c327b1",
        "vulkan-video-samples": "0.3.4",
        "video_generator": "426300e12a5cc5d4676807039a1be237a2b68187"}),
}
DEQP_TEST_PACKAGES = ("deqp-runner", "deqp-gles", "deqp-vk")
# the tarball top folder of each external (GitHub archives: <repo>-<commit or tag>)
DEQP_EXTERNAL_DIRS = {"spirv-tools": "SPIRV-Tools", "glslang": "glslang",
                      "spirv-headers": "SPIRV-Headers", "amber": "amber", "jsoncpp": "jsoncpp",
                      "vulkan-video-samples": "Vulkan-Video-Samples",
                      "video_generator": "video_generator"}


def _sums(text: str) -> list[tuple[str, str]]:
    return re.findall(r"^(\S+)  (\S+)$", text.split('sha512sums="', 1)[1], re.M)


@pytest.mark.parametrize("name", (*DEQP_TEST_PACKAGES, "fossilize"))
def test_deqp_packages_are_test_only(name):
    from lume_tool.packages import image_aports, is_test_only

    apkbuild = REPO_ROOT / "aports" / name / "APKBUILD"
    assert is_test_only(apkbuild)
    for t in ("r36s", "ga36"):
        target = get_target(t)
        assert name not in image_aports(target)
    # in no package list of the images, nor a dependency of an aport
    lists = [REPO_ROOT / "rootfs/packages.txt", *(REPO_ROOT / "board").glob("*/*packages*.txt")]
    for path in lists:
        assert name not in path.read_text().split(), path
    for other in (REPO_ROOT / "aports").glob("*/APKBUILD"):
        if other.parent.name != name:
            assert not re.search(rf"^\s*(depends|makedepends)=.*\b{name}\b", other.read_text(),
                                 re.M), other
    # pinned: one sha512 per source, in the source order, the local files checked
    text = apkbuild.read_text()
    sums = _sums(text)
    assert sums and all(re.fullmatch(r"[0-9a-f]{128}", h) for h, _ in sums)
    out = subprocess.run(["sh", "-c", 'startdir=/s\n. "$1"\necho $source', "sh", str(apkbuild)],
                         env={"CARCH": "aarch64", "PATH": "/usr/bin:/bin"},
                         capture_output=True, text=True, check=True).stdout
    source = out.split()
    assert [n for _, n in sums] == [s.split("::")[0].rsplit("/", 1)[-1] for s in source]
    folder = REPO_ROOT / "aports" / name
    local = [s for s in source if "::" not in s]
    assert sorted(p.name for p in folder.iterdir() if p.name != "stage") == sorted(
        ["APKBUILD", *local])
    for h, n in sums:
        if n in local:
            assert hashlib.sha512((folder / n).read_bytes()).hexdigest() == h, n


def test_deqp_runner_is_the_pinned_crate_built_offline():
    text = _apkbuild("deqp-runner")
    # Mesa 26.1.6's CI version, the immutable crates.io file (it carries the Cargo.lock)
    assert re.search(r"^pkgver=0\.23\.2$", text, re.M)
    assert re.search(r'^arch="armv7 aarch64"$', text, re.M)
    assert ('source="$pkgname-$pkgver.tar.gz::https://static.crates.io/crates/deqp-runner/'
            'deqp-runner-$pkgver.crate"') in text
    assert [n for _, n in _sums(text)] == ["deqp-runner-0.23.2.tar.gz"]
    assert _sums(text)[0][0].startswith("4be11bb55630ce9b")
    # the vendored crates of lume_tool.deqp_stage, for this Cargo.lock only, no network
    prepare = text.split("prepare() {", 1)[1].split("\n}", 1)[0]
    assert "stage/vendor.lock" in prepare and "sha256sum Cargo.lock" in prepare
    assert 'replace-with = "vendored-sources"' in prepare
    build = text.split("build() {", 1)[1].split("\n}", 1)[0]
    assert "cargo build --release --frozen --bin deqp-runner" in build
    package = text.split("package() {", 1)[1].split("\n}", 1)[0]
    assert "target/release/deqp-runner \"$pkgdir\"/usr/bin/deqp-runner" in package


@pytest.mark.parametrize("name", sorted(DEQP))
def test_deqp_suites_pin_the_sources_of_fetch_sources(name):
    version, arch, tarball, externals = DEQP[name]
    text = _apkbuild(name)
    assert re.search(rf"^pkgver={re.escape(version)}$", text, re.M)
    assert re.search(rf'^arch="{arch}"$', text, re.M)
    names = [n for _, n in _sums(text)]
    assert names[0] == tarball
    # each external at its commit, moved where external/fetch_sources.py puts it
    prepare = text.split("prepare() {", 1)[1].split("\n}", 1)[0]
    moved = re.findall(r"^\t_external (\S+) (\S+)$", prepare, re.M)
    assert [m[0] for m in moved] == list(externals)
    for folder, (dest, src) in zip(externals, moved):
        top = DEQP_EXTERNAL_DIRS[folder]
        ref = externals[folder]
        assert src.split("-$")[0] == top, folder
        assert f"{top}-{ref}.tar.gz" in names, folder
    assert len(names) == 1 + len(externals) + (name == "deqp-gles")


def _deqp_run(tmp_path, name: str, body: str, carch: str = "aarch64") -> list[str]:
    """Source the aport with stub cmake/zstd and run `body` in tmp_path; the calls."""
    log = tmp_path / "calls"
    script = (f'srcdir="{tmp_path}/src"\npkgdir="{tmp_path}/pkg"\n'
              f'cmake() {{ echo "cmake $*" >> "{log}"; }}\n'
              f'default_prepare() {{ echo "default_prepare" >> "{log}"; }}\n'
              # zstd -q --rm -r <dir>: each file gets its .zst
              'zstd() { find "$4" -type f -exec mv {} {}.zst \\; ; }\n'
              '. "$1"\n' + body)
    subprocess.run(["sh", "-c", script, "sh", str(REPO_ROOT / "aports" / name / "APKBUILD")],
                   env={"CARCH": carch, "PATH": "/usr/bin:/bin"}, check=True)
    return log.read_text().splitlines() if log.exists() else []


@pytest.mark.parametrize("name", sorted(DEQP))
def test_deqp_prepare_puts_the_externals_in_place(tmp_path, name):
    _, _, tarball, externals = DEQP[name]
    src = tmp_path / "src"
    builddir = src / tarball.removesuffix(".tar.gz")
    (builddir / "external").mkdir(parents=True)
    for folder, ref in externals.items():
        (src / f"{DEQP_EXTERNAL_DIRS[folder]}-{ref}").mkdir(parents=True)
        (src / f"{DEQP_EXTERNAL_DIRS[folder]}-{ref}" / "marker").write_text(folder)
    calls = _deqp_run(tmp_path, name, 'cd "$builddir"\nprepare\n')
    assert calls == ["default_prepare"]
    for folder in externals:
        assert (builddir / "external" / folder / "src" / "marker").read_text() == folder


def test_deqp_gles_build_is_mesa_cis_surfaceless_gles(tmp_path):
    calls = _deqp_run(tmp_path, "deqp-gles", "build\n", carch="armv7")
    configure, build = calls
    for opt in ("-B build", "-G Ninja", "-DCMAKE_BUILD_TYPE=Release", "-DDEQP_TARGET=surfaceless",
                "-DDEQP_DISABLE_VK_VIDEO_TESTS=ON",
                "-DSELECTED_BUILD_TARGETS=deqp-gles2 deqp-gles3 deqp-gles31"):
        assert opt in configure, opt
    assert build == "cmake --build build --target deqp-gles2 deqp-gles3 deqp-gles31"
    text = _apkbuild("deqp-gles")
    # the GLES and EGL of the project's Mesa: its own mesa-dev (headers and pkg-config files,
    # split out of mesa in lume-gpu 3.5) and the runtime subpackages
    assert re.search(r'^makedepends="[^"]*\bmesa-dev mesa mesa-egl mesa-gles\b', text, re.M)
    # Mesa CI's patch, verbatim: the GL modules without the Vulkan utilities
    patch = (REPO_ROOT / "aports/deqp-gles/0001-build-dont-build-vulkan-utilities-for-gl-builds.patch"
             ).read_text()
    assert "Subject: [PATCH] Build: Don't build Vulkan utilities for GL builds" in patch
    assert "framework/platform/surfaceless/tcuSurfacelessPlatform.cpp" in patch


def test_deqp_vk_build_and_runtime(tmp_path):
    calls = _deqp_run(tmp_path, "deqp-vk", "build\n")
    assert "-DDEQP_TARGET=surfaceless" in calls[0]
    assert "-DSELECTED_BUILD_TARGETS=deqp-vk" in calls[0]
    assert calls[1] == "cmake --build build --target deqp-vk"
    text = _apkbuild("deqp-vk")
    # the loader opens PanVK through its ICD file (in the R36S image)
    assert re.search(r'^depends="vulkan-loader"$', text, re.M)
    assert "mesa-vulkan-panfrost" in (REPO_ROOT / "board/r36s/hw-packages.txt").read_text()


def _fake_build_tree(builddir: Path, files: list[str]) -> None:
    for f in files:
        (builddir / f).parent.mkdir(parents=True, exist_ok=True)
        (builddir / f).write_text(f)


def _installed(pkgdir: Path) -> list[str]:
    return sorted(str(p.relative_to(pkgdir)) for p in pkgdir.rglob("*") if p.is_file())


def test_deqp_packages_hold_what_lume_gpu_conformance_runs(tmp_path):
    from lume_tool import gpu_conformance as gc

    gles = tmp_path / "gles" / "src" / "VK-GL-CTS-opengl-es-cts-3.2.14.0"
    mp = "external/openglcts/data/gl_cts/data/mustpass/gles/aosp_mustpass/main"
    _fake_build_tree(gles, ["LICENSE"] + [f for m in ("gles2", "gles3", "gles31") for f in (
        f"build/modules/{m}/deqp-{m}", f"build/modules/{m}/{m}/data/x.png",
        f"build/modules/{m}/{m}/shaders/y.test", f"{mp}/{m}-main.txt")])
    _deqp_run(tmp_path / "gles", "deqp-gles", 'cd "$builddir"\npackage\n')
    vk = tmp_path / "vk" / "src" / "VK-GL-CTS-vulkan-cts-1.4.4.2"
    mod = "external/vulkancts/modules/vulkan"
    _fake_build_tree(vk, ["LICENSE", f"build/{mod}/deqp-vk", f"build/{mod}/vulkan/data/z.bin",
                          "external/vulkancts/mustpass/main/vk-default.txt",
                          "external/vulkancts/mustpass/main/vk-default/api.txt",
                          "external/vulkancts/mustpass/main/vk-default/image/store.txt"])
    _deqp_run(tmp_path / "vk", "deqp-vk", 'cd "$builddir"\npackage\n')
    gles_files = _installed(tmp_path / "gles" / "pkg")
    vk_files = _installed(tmp_path / "vk" / "pkg")
    assert "usr/lib/deqp-gles/modules/gles2/gles2/data/x.png" in gles_files
    assert "usr/share/licenses/deqp-gles/LICENSE" in gles_files
    # the sub-lists compressed (deqp-runner reads <name>.zst), the top list plain
    assert "usr/lib/deqp-vk/mustpass/vk-default/image/store.txt.zst" in vk_files
    assert "usr/lib/deqp-vk/mustpass/vk-default.txt" in vk_files
    assert "usr/lib/deqp-vk/external/vulkancts/modules/vulkan/vulkan/data/z.bin" in vk_files
    files = {"deqp-gles": gles_files, "deqp-vk": vk_files}
    for suite in gc.SUITES.values():
        assert suite.deqp in files[suite.package], suite.name
        for c in suite.caselists:
            assert c in files[suite.package], c


# --- lume-gpu 4.11: Fossilize (test package, never in an image) ---

# the git submodules of Fossilize at the pinned commit: folder -> (tarball top folder, commit);
# cli/dirent is Windows only and not fetched
FOSSILIZE_SUBMODULES = {
    "rapidjson": ("rapidjson", "8f4c021fa2f1e001d2376095928fc0532adf2ae6"),
    "cli/volk": ("volk", "8a2387afabdf1336f132e0a8bf38701df9838130"),
    "cli/SPIRV-Cross": ("SPIRV-Cross", "a0fba56c34a6700f1724bf9b751da5b488a3775c"),
    "cli/SPIRV-Tools": ("SPIRV-Tools", "d7ca4efbbe36709fc49e1a102cdbe1d970d5eb7e"),
    "cli/SPIRV-Headers": ("SPIRV-Headers", "496543121ce6419f23d6fa5d7194ba66c36212d2"),
}


def test_fossilize_is_pinned_at_the_shaderdb_commit_for_aarch64_only():
    from lume_tool.gpu_shaderdb import FOSSILIZE_COMMIT

    text = _apkbuild("fossilize")
    # no upstream releases: a git snapshot at the commit of the shader-db container (4.1)
    assert re.search(r"^pkgver=0_git\d{8}$", text, re.M)
    assert re.search(rf"^_commit={FOSSILIZE_COMMIT}$", text, re.M)
    # the R36S only (the Mali-400 has no Vulkan), the layer opened by the system loader
    assert re.search(r'^arch="aarch64"$', text, re.M)
    assert re.search(r'^depends="vulkan-loader"$', text, re.M)
    assert re.search(r"^_lume_test_only=1$", text, re.M)
    names = [n for _, n in _sums(text)]
    assert names[0] == f"Fossilize-{FOSSILIZE_COMMIT}.tar.gz"
    assert sorted(names[1:]) == sorted(f"{top}-{ref}.tar.gz"
                                       for top, ref in FOSSILIZE_SUBMODULES.values())
    # source untouched: no patch in the aport
    assert not list((REPO_ROOT / "aports/fossilize").glob("*.patch"))


def test_fossilize_prepare_puts_the_submodules_in_place(tmp_path):
    from lume_tool.gpu_shaderdb import FOSSILIZE_COMMIT

    src = tmp_path / "src"
    builddir = src / f"Fossilize-{FOSSILIZE_COMMIT}"
    (builddir / "cli/volk").mkdir(parents=True)  # the empty submodule folders of the tarball
    (builddir / "rapidjson").mkdir()
    for folder, (top, ref) in FOSSILIZE_SUBMODULES.items():
        (src / f"{top}-{ref}").mkdir(parents=True)
        (src / f"{top}-{ref}" / "marker").write_text(folder)
    calls = _deqp_run(tmp_path, "fossilize", 'cd "$builddir"\nprepare\n')
    assert calls == ["default_prepare"]
    for folder in FOSSILIZE_SUBMODULES:
        assert (builddir / folder / "marker").read_text() == folder


def test_fossilize_builds_only_the_layer_and_the_replayer(tmp_path):
    configure, build = _deqp_run(tmp_path, "fossilize", "build\n")
    for opt in ("-B build", "-G Ninja", "-DCMAKE_BUILD_TYPE=Release", "-DCMAKE_INSTALL_PREFIX=/usr",
                "-DFOSSILIZE_TESTS=OFF", "-DFOSSILIZE_REPLAYER_SPIRV_VAL=OFF"):
        assert opt in configure, opt
    assert build == "cmake --build build --target VkLayer_fossilize fossilize-replay"


def test_fossilize_package_has_a_relative_implicit_layer_manifest(tmp_path):
    import json

    from lume_tool.gpu_shaderdb import FOSSILIZE_COMMIT

    builddir = tmp_path / "src" / f"Fossilize-{FOSSILIZE_COMMIT}"
    _fake_build_tree(builddir, ["LICENSE", "build/layer/libVkLayer_fossilize.so",
                                "build/cli/fossilize-replay"])
    # the manifest CMake configures for the install (layer/VkLayer_fossilize.json.in)
    (builddir / "build/VkLayer_fossilize.json").write_text(json.dumps({
        "file_format_version": "1.0.0",
        "layer": {"name": "VK_LAYER_fossilize", "type": "GLOBAL",
                  "library_path": "/usr/lib/libVkLayer_fossilize.so",
                  "enable_environment": {"FOSSILIZE": "1"},
                  "disable_environment": {"DISABLE_FOSSILIZE": "1"}}}, indent=4))
    _deqp_run(tmp_path, "fossilize", 'cd "$builddir"\npackage\n')
    pkg = tmp_path / "pkg"
    manifest = "usr/share/vulkan/implicit_layer.d/VkLayer_fossilize.json"
    assert _installed(pkg) == sorted(["usr/bin/fossilize-replay", "usr/lib/libVkLayer_fossilize.so",
                                      manifest, "usr/share/licenses/fossilize/LICENSE"])
    layer = json.loads((pkg / manifest).read_text())["layer"]
    # relative to the manifest: the same files work at / and unpacked on the card
    assert layer["library_path"] == "../../../lib/libVkLayer_fossilize.so"
    assert (pkg / manifest).parent.joinpath(layer["library_path"]).resolve() == (
        pkg / "usr/lib/libVkLayer_fossilize.so").resolve()
    # inert unless FOSSILIZE=1 (only lume-run's capture switch sets it)
    assert layer["enable_environment"] == {"FOSSILIZE": "1"}


def test_mesa_takes_every_lume_gpu_patch_with_its_checksum():
    """gpu-driver-tuning: a patch in the folder and not in the APKBUILD would be left out in silence."""
    folder = REPO_ROOT / "aports/mesa"
    text = (folder / "APKBUILD").read_text()
    source = re.findall(r"^\t(lume-gpu-\S+\.patch)$", text, re.M)
    sums = dict(reversed(x) for x in re.findall(r"^([0-9a-f]{128})  (lume-gpu-\S+\.patch)$", text, re.M))
    files = sorted(p.name for p in folder.glob("lume-gpu-*.patch"))
    assert source == files == list(sums)
    for name in files:
        assert hashlib.sha512((folder / name).read_bytes()).hexdigest() == sums[name], name
    # the GL thread of the N64: each console's driver says a second thread may map its buffers
    for name, driver in (("0005-lima", "lima/lima_screen.c"), ("0006-panfrost", "panfrost/pan_screen.c")):
        patch = next(folder.glob(f"lume-gpu-{name}-*.patch")).read_text()
        assert f"+++ b/src/gallium/drivers/{driver}" in patch
        assert "\n+   caps->map_unsynchronized_thread_safe = true;\n" in patch
        assert "Generated-by: LLM" in patch
