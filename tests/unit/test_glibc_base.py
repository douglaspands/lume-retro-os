"""Unit tests of the glibc base builder (psp-n64-portmaster 3.1, D4), without building."""

from __future__ import annotations

import hashlib
import re
from pathlib import Path

import pytest

from lume_tool import glibc_base as gb
from lume_tool.cli import _parser

ROOT = Path(__file__).resolve().parents[2]


def _pkgs(*names_versions: tuple[str, str]) -> list[gb.Package]:
    return [gb.Package(n, v, "armhf", "0" * 64) for n, v in names_versions]


def _full_set(libc: str = "2.41-12+deb13u5") -> list[gb.Package]:
    pairs = [(n, "1.0-1") for n in gb.PACKAGES if n != "libc6"]
    return _pkgs(("libc6", libc), ("libgcc-s1", "12.2.0-14"), *pairs)


# --- pinned inputs and paths -----------------------------------------------------------------

def test_snapshot_is_a_fixed_timestamp():
    assert re.fullmatch(r"\d{8}T\d{6}Z", gb.SNAPSHOT)
    assert gb.SNAPSHOT_URL.endswith("/archive/debian/" + gb.SNAPSHOT)
    # Debian 13 (sdl3-runtime 5.1): right after the 13.8 point release of 2026-11-21
    assert gb.SUITE == "trixie"
    assert gb.SNAPSHOT == "20261122T000000Z"
    assert gb.BASE_IMAGE == "docker.io/library/debian:trixie-slim"
    assert gb.TOOLS_SUITE == gb.SUITE


def test_package_names_are_trixie_ones():
    # the 64-bit time_t transition renamed these on every architecture (armhf has no old
    # name at all, arm64 only as a virtual package): mmdebstrap --include wants the real ones
    assert {"libasound2t64", "libglib2.0-0t64"} <= set(gb.PACKAGES)
    assert not {"libasound2", "libglib2.0-0"} & set(gb.PACKAGES)
    # names that did not change in trixie (checked in the 13.8 index, armhf and arm64)
    assert {"libc6", "libstdc++6", "libudev1", "libdrm2", "libexpat1", "zlib1g", "libzstd1",
            "libbz2-1.0", "libgomp1"} <= set(gb.PACKAGES)
    assert gb.VULKAN_PACKAGES == ("libvulkan1",)


def test_base_squashfs_path_convention(tmp_path):
    assert gb.base_squashfs_path(tmp_path, "armhf") == \
        tmp_path / "glibc/armhf/glibc-armhf.squashfs"
    assert gb.base_squashfs_path(tmp_path, "arm64") == \
        tmp_path / "glibc/arm64/glibc-arm64.squashfs"
    with pytest.raises(ValueError):
        gb.base_squashfs_path(tmp_path, "amd64")


def test_arches_match_the_consoles():
    assert gb.ARCHES["armhf"].gallium == "lima"
    assert gb.ARCHES["armhf"].console == "ga36"
    assert gb.ARCHES["armhf"].loader == "ld-linux-armhf.so.3"
    assert gb.ARCHES["arm64"].gallium == "panfrost"
    assert gb.ARCHES["arm64"].console == "r36s"
    assert gb.ARCHES["arm64"].loader == "ld-linux-aarch64.so.1"


# --- package list ----------------------------------------------------------------------------

def test_package_list_has_the_libraries_and_nothing_forbidden():
    for need in ("libc6", "libstdc++6", "libasound2t64", "libudev1", "libdrm2"):
        assert need in gb.PACKAGES
    # no glvnd: Debian's libegl1 drags its own Mesa with X11 and wayland (2026-12-02 build);
    # our Mesa ships libEGL.so.1 and libGLESv2.so.2 itself
    for glvnd in ("libglvnd0", "libegl1", "libgles2"):
        assert glvnd not in gb.PACKAGES and gb.forbidden_package(glvnd)
    assert not [p for p in gb.PACKAGES if gb.forbidden_package(p)]
    assert not [p for p in gb.PACKAGES if p.startswith("libsdl")]   # the SDL is ours


@pytest.mark.parametrize("name", ["bash", "dash", "busybox", "coreutils", "python3",
                                  "python3.11-minimal", "libpython3.11", "perl-base",
                                  "libllvm15", "libgl1-mesa-dri", "libegl-mesa0",
                                  "mesa-libgallium", "libgbm1", "libsdl2-2.0-0",
                                  "libsdl3-0", "libsdl3-dev",
                                  "libx11-6", "libxcb1", "libwayland-client0",
                                  "libpulse0", "libdbus-1-3", "libsystemd0",
                                  "libdecor-0-0", "libpipewire-0.3-0",
                                  # trixie names (t64, new LLVM and Python)
                                  "libpipewire-0.3-0t64", "libllvm19", "libpython3.13",
                                  "python3.13-minimal"])
def test_forbidden_packages(name):
    assert gb.forbidden_package(name)


def test_udev_and_alsa_are_allowed():
    assert not gb.forbidden_package("libudev1")
    assert not gb.forbidden_package("libasound2t64")
    # the rest of the trixie closure of PACKAGES (13.8 index, armhf and arm64)
    for name in ("gcc-14-base", "libasound2-data", "libatomic1", "libblkid1", "libcap2",
                 "libdrm-common", "libffi8", "libgcc-s1", "libglib2.0-0t64", "libmount1",
                 "libpcre2-8-0", "libselinux1", "libvulkan1"):
        assert not gb.forbidden_package(name), name


def test_check_packages_refuses_shell_python_llvm_and_desktop_chain():
    gb.check_packages(_full_set())
    for extra in ("bash", "python3", "libllvm15", "libegl-mesa0", "libsdl2-2.0-0",
                  "libsdl3-0", "libpulse0", "libx11-6"):
        with pytest.raises(gb.GlibcBaseError, match=extra):
            gb.check_packages(_full_set() + _pkgs((extra, "1")))


def test_check_packages_requires_the_asked_ones():
    pkgs = [p for p in _full_set() if p.name != "libasound2t64"]
    with pytest.raises(gb.GlibcBaseError, match="libasound2t64"):
        gb.check_packages(pkgs)


def test_parse_packages_sorted():
    text = "libz\t1\tarmhf\t" + "a" * 64 + "\nlibc6\t2.36-9\tarmhf\t" + "b" * 64 + "\n\n"
    names = [p.name for p in gb.parse_packages(text)]
    assert names == ["libc6", "libz"]
    with pytest.raises(gb.GlibcBaseError):
        gb.parse_packages("libc6 2.36\n")


# --- VERSION ---------------------------------------------------------------------------------

def test_glibc_version_from_libc6():
    assert gb.glibc_version(_full_set()) == "2.41"
    assert gb.glibc_version(_full_set("2.36-9+deb12u13")) == "2.36"
    assert gb.glibc_version(_full_set("1:2.37-1")) == "2.37"
    with pytest.raises(gb.GlibcBaseError, match="older"):
        gb.glibc_version(_full_set("2.31-13"))
    with pytest.raises(gb.GlibcBaseError):
        gb.glibc_version(_pkgs(("libstdc++6", "12")))


def test_write_version(tmp_path):
    path = gb.write_version(tmp_path, "2.36")
    assert path == tmp_path / "VERSION"
    assert path.read_text() == "2.36\n"


# --- Mesa ------------------------------------------------------------------------------------

def test_mesa_source_follows_aports():
    mesa = gb.mesa_source()
    apkbuild = (ROOT / "aports/mesa/APKBUILD").read_text()
    assert f"pkgver={mesa.version}\n" in apkbuild
    assert mesa.tarball == f"mesa-{mesa.version}.tar.xz"
    assert f"{mesa.sha512}  {mesa.tarball}" in apkbuild


def test_mesa_source_has_the_patch_series_of_the_aport():
    # lume-gpu D2: the glibc base builds the same tree as the images, same series, same order
    mesa = gb.mesa_source()
    apkbuild = (ROOT / "aports/mesa/APKBUILD").read_text()
    source = re.search(r'^source="([^"]*)"$', apkbuild, re.M).group(1).split()
    assert [name for name, _ in mesa.patches] == source[1:]
    assert "lume-gpu-0001-panvk-display-device-for-khr-display.patch" in source
    for name, sha512 in mesa.patches:
        assert f"{sha512}  {name}" in apkbuild
    gb.check_patches(mesa)                       # the files match their checksums


def test_the_shadow_patch_of_lima_is_for_armv7_alone():
    # lume-gpu-0008: not in the glibc base nor in the aarch64 package
    name = "lume-gpu-0008-lima-hide-the-shadow-samplers-of-es.patch"
    main, armv7 = (ROOT / "aports/mesa/APKBUILD").read_text().split('case "$CARCH" in\narmv7)\n\tsource=')
    assert name not in main and name not in dict(gb.mesa_source().patches)
    text = (ROOT / "aports/mesa" / name).read_text()
    assert f"{hashlib.sha512(text.encode()).hexdigest()}  {name}" in armv7
    assert "Generated-by: LLM" in text and "never send it\nupstream" in text


def test_mesa_source_refuses_a_patch_without_checksum(tmp_path):
    apkbuild = tmp_path / "APKBUILD"
    apkbuild.write_text('pkgver=1.0\nsource="https://x/mesa-1.0.tar.xz\n\ta.patch\n\t"\n'
                        'sha512sums="\n' + "a" * 128 + "  mesa-1.0.tar.xz\n\"\n")
    with pytest.raises(gb.GlibcBaseError, match="no sha512 for a.patch"):
        gb.mesa_source(apkbuild)


def test_check_patches_refuses_a_changed_patch(tmp_path):
    (tmp_path / "a.patch").write_text("x")
    mesa = gb.MesaSource("1.0", "mesa-1.0.tar.xz", "0" * 128, (("a.patch", "0" * 128),))
    with pytest.raises(gb.GlibcBaseError, match="sha512 differs"):
        gb.check_patches(mesa, tmp_path)
    with pytest.raises(gb.GlibcBaseError, match="missing"):
        gb.check_patches(gb.MesaSource("1.0", "t", "0", (("b.patch", "0"),)), tmp_path)


PATCHED = gb.MesaSource("26.1.6", "mesa-26.1.6.tar.xz", "0" * 128,
                        (("23575.patch", "1" * 128), ("lume-gpu-0001-x.patch", "2" * 128)))


@pytest.mark.parametrize("debarch", ["armhf", "arm64"])
def test_both_stages_patch_the_tree_in_order(debarch):
    series = "patch -p1 -i /patches/23575.patch\npatch -p1 -i /patches/lume-gpu-0001-x.patch\n"
    for script, tree in ((gb.base_script(gb.ARCHES[debarch], PATCHED, 2), "/work/build"),
                         (gb.tools_script(PATCHED, 2), "/build")):
        # after unpacking, before meson
        unpack = script.index(f"cd {tree}/mesa-26.1.6\n")
        assert script.index(series) > unpack
        assert script.index(series) < script.index("meson setup _build")
    assert "patch" in gb.build_packages(gb.ARCHES[debarch])
    assert "patch" in gb.tools_packages()


@pytest.mark.parametrize("debarch,driver", [("armhf", "lima"), ("arm64", "panfrost")])
def test_mesa_options_one_driver_no_llvm(debarch, driver):
    opts = gb.mesa_options(gb.ARCHES[debarch])
    assert f"-Dgallium-drivers={driver}" in opts
    assert "-Dllvm=disabled" in opts
    assert "-Dshared-llvm=disabled" in opts
    # PanVK for the R36S's ports (lume-gpu 4.19); the GA36's Mali-400 has no Vulkan
    vulkan = "panfrost" if debarch == "arm64" else ""
    assert f"-Dvulkan-drivers={vulkan}" in opts
    assert len([o for o in opts if o.startswith("-Dvulkan-drivers=")]) == 1
    assert "-Dglvnd=disabled" in opts
    assert "-Dgbm=enabled" in opts
    assert not [o for o in opts if "llvmpipe" in o or o == "-Dllvm=enabled"]
    assert f"--libdir=lib/{gb.ARCHES[debarch].triplet}" in opts


def test_panfrost_uses_the_host_clc_programs():
    assert "-Dmesa-clc=system" in gb.mesa_options(gb.ARCHES["arm64"])
    assert "-Dprecomp-compiler=system" in gb.mesa_options(gb.ARCHES["arm64"])
    assert not [o for o in gb.mesa_options(gb.ARCHES["armhf"]) if "clc" in o]


def test_cross_file():
    text = gb.cross_file(gb.ARCHES["armhf"])
    assert "c = 'arm-linux-gnueabihf-gcc'" in text
    assert "cpu_family = 'arm'" in text
    assert "/usr/lib/arm-linux-gnueabihf/pkgconfig" in text
    # Mesa 26.1 needs nm; trixie-slim has only the cross binutils
    assert "nm = 'arm-linux-gnueabihf-nm'" in text
    assert "cpu_family = 'aarch64'" in gb.cross_file(gb.ARCHES["arm64"])
    assert "nm = 'aarch64-linux-gnu-nm'" in gb.cross_file(gb.ARCHES["arm64"])


# --- SDL2 ------------------------------------------------------------------------------------

def test_sdl2_pinned_release():
    assert re.fullmatch(r"2\.32\.\d+", gb.SDL2_VERSION)
    assert re.fullmatch(r"[0-9a-f]{128}", gb.SDL2_SHA512)
    assert gb.SDL2_URL.endswith(f"/release-{gb.SDL2_VERSION}/SDL2-{gb.SDL2_VERSION}.tar.gz")


@pytest.mark.parametrize("debarch", ["armhf", "arm64"])
def test_sdl2_cmake_argv(debarch):
    arch = gb.ARCHES[debarch]
    argv = gb.sdl2_cmake_argv(arch, "/s", "/s/_build")
    assert argv[:7] == ["cmake", "-S", "/s", "-B", "/s/_build", "-G", "Ninja"]
    assert f"-DCMAKE_C_COMPILER={arch.triplet}-gcc" in argv
    assert f"-DCMAKE_INSTALL_LIBDIR=lib/{arch.triplet}" in argv
    assert f"-DCMAKE_LIBRARY_ARCHITECTURE={arch.triplet}" in argv
    for on in ("KMSDRM", "OPENGLES", "ALSA", "ALSA_SHARED", "LIBUDEV", "SHARED"):
        assert f"-DSDL_{on}=ON" in argv
    for off in ("X11", "WAYLAND", "WAYLAND_SHARED", "WAYLAND_LIBDECOR", "PULSEAUDIO",
                "PIPEWIRE", "JACK", "ESD", "NAS", "SNDIO", "DBUS", "IBUS",
                "OPENGL", "STATIC", "RPATH"):
        assert f"-DSDL_{off}=OFF" in argv
    # Vulkan (KMSDRM through VK_KHR_display) only in the R36S's base (lume-gpu 4.19)
    assert f"-DSDL_VULKAN={'ON' if debarch == 'arm64' else 'OFF'}" in argv
    names = [a.split("=")[0] for a in argv if a.startswith("-DSDL_")]
    assert len(names) == len(set(names))


# --- SDL3 and sdl2-compat (sdl3-runtime D8) ---------------------------------------------------

def test_sdl3_is_the_default_variant():
    assert gb.DEFAULT_SDL == "sdl3"
    assert gb.SDL_VARIANTS == ("sdl3", "sdl2")
    assert gb.sdl_releases() == (gb.SDL3, gb.SDL2_COMPAT)
    assert gb.sdl_releases("sdl2") == (gb.SDL2,)
    assert gb.sdl_sonames() == ("libSDL3.so.0", "libSDL2-2.0.so.0")
    assert gb.sdl_sonames("sdl2") == ("libSDL2-2.0.so.0",)
    with pytest.raises(ValueError, match="sdl4"):
        gb.sdl_releases("sdl4")


def test_sdl3_and_compat_pinned_releases():
    # the versions of the image (Alpine 3.25 sdl3 and sdl2-compat)
    assert gb.SDL3.version == "3.4.20" and gb.SDL2_COMPAT.version == "2.32.74"
    for rel in (gb.SDL3, gb.SDL2_COMPAT, gb.SDL2):
        assert re.fullmatch(r"[0-9a-f]{128}", rel.sha512)
        assert rel.url.startswith("https://github.com/libsdl-org/")
        assert rel.url.endswith(f"/release-{rel.version}/{rel.tarball}")
    assert gb.SDL3.srcdir == "SDL3-3.4.20"
    assert gb.SDL2_COMPAT.srcdir == "sdl2-compat-2.32.74"
    assert gb.SDL2.srcdir == f"SDL2-{gb.SDL2_VERSION}"
    assert gb.SDL2.sha512 == gb.SDL2_SHA512


# every option of SDL3_OPTIONS exists in SDL's CMakeLists.txt (3.4.10 on 2026-12-17, 3.4.20 on
# 2026-12-18;
# cmake ignores an unknown -D silently); the SDL2 names that are gone must not come back
SDL3_GONE = ("SDL_TEST", "SDL_DIRECTFB", "SDL_ESD", "SDL_ARTS", "SDL_NAS", "SDL_FUSIONSOUND",
             "SDL_LIBSAMPLERATE")


@pytest.mark.parametrize("debarch", ["armhf", "arm64"])
def test_sdl3_cmake_argv(debarch):
    arch = gb.ARCHES[debarch]
    argv = gb.sdl3_cmake_argv(arch, "/s", "/s/_build")
    assert argv[:7] == ["cmake", "-S", "/s", "-B", "/s/_build", "-G", "Ninja"]
    assert f"-DCMAKE_C_COMPILER={arch.triplet}-gcc" in argv
    assert f"-DCMAKE_INSTALL_LIBDIR=lib/{arch.triplet}" in argv
    for on in ("KMSDRM", "OPENGLES", "ALSA", "ALSA_SHARED", "LIBUDEV", "SHARED"):
        assert f"-DSDL_{on}=ON" in argv
    for off in ("X11", "WAYLAND", "WAYLAND_SHARED", "WAYLAND_LIBDECOR", "PULSEAUDIO",
                "PIPEWIRE", "JACK", "SNDIO", "OSS", "DBUS", "IBUS", "LIBURING", "ROCKCHIP",
                "OPENGL", "STATIC", "RPATH", "TESTS", "TEST_LIBRARY", "EXAMPLES",
                "HIDAPI_LIBUSB"):
        assert f"-DSDL_{off}=OFF" in argv
    assert f"-DSDL_VULKAN={'ON' if debarch == 'arm64' else 'OFF'}" in argv
    names = [a.split("=")[0].removeprefix("-D") for a in argv if a.startswith("-DSDL_")]
    assert len(names) == len(set(names))
    assert not set(names) & set(SDL3_GONE)


def test_sdl2_compat_cmake_argv():
    argv = gb.sdl2_compat_cmake_argv(gb.ARCHES["arm64"], "/c", "/c/_build")
    assert "-DCMAKE_INSTALL_LIBDIR=lib/aarch64-linux-gnu" in argv
    # X11 is on by default in sdl2-compat and find_package(X11 REQUIRED) would stop it
    assert "-DSDL2COMPAT_X11=OFF" in argv
    assert "-DSDL2COMPAT_TESTS=OFF" in argv
    # the headers of our SDL3, never an SDL3 of the build container
    assert f"-DSDL3_INCLUDE_DIRS={gb.SDL_DESTDIR}/usr/include" in argv
    assert "-DCMAKE_DISABLE_FIND_PACKAGE_SDL3=ON" in argv


def test_cmake_option_names_reads_sdl_macros():
    text = ('option(SDL_TEST_LIBRARY   "x" ON)\n'
            'set_option(SDL_RPATH "x" ${D})\n'
            '  dep_option(SDL_KMSDRM_SHARED "x" ON "SDL_KMSDRM" OFF)\n'
            'cmake_dependent_option(SDL_SHARED "x" ON ${A} OFF)\n'
            '# option(SDL_COMMENTED "x")\n'
            'cmake_dependent_option(SDL2COMPAT_INSTALL_TESTS "x" OFF "A" OFF)\n')
    assert gb.cmake_option_names(text) == {"SDL_TEST_LIBRARY", "SDL_RPATH",
                                           "SDL_KMSDRM_SHARED", "SDL_SHARED",
                                           "SDL2COMPAT_INSTALL_TESTS"}


def _distfile_text(rel: gb.SdlRelease, member: str) -> str | None:
    """A file of a pinned tarball if the distfiles have it (after a build); else None."""
    import tarfile

    from lume_tool.paths import cache_dir

    path = cache_dir() / "distfiles" / rel.tarball
    if not path.is_file() or gb.sha512_file(path) != rel.sha512:
        return None
    with tarfile.open(path) as tar:
        return tar.extractfile(f"{rel.srcdir}/{member}").read().decode()


@pytest.mark.parametrize("rel,options", [(gb.SDL3, gb.SDL3_OPTIONS),
                                         (gb.SDL2_COMPAT, gb.SDL2_COMPAT_OPTIONS)])
def test_every_option_exists_upstream(rel, options):
    text = _distfile_text(rel, "CMakeLists.txt")
    if text is None:
        pytest.skip(f"{rel.tarball} not in the distfiles (downloaded by lume build-glibc)")
    known = gb.cmake_option_names(text)
    ours = {o.removeprefix("-D").split("=")[0] for o in options}
    ours -= {"CMAKE_DISABLE_FIND_PACKAGE_SDL3", "SDL3_INCLUDE_DIRS"}   # cmake/find_path
    ours -= set(gb.SDL3_PLAIN_VARIABLES)    # read without option(); checked below
    assert ours - known == set()


def test_sdl3_plain_variables_are_read_upstream():
    """Each plain variable of SDL3_OPTIONS is read by the file that names it (a typo would
    be ignored by cmake and the configure would stop without X11 or Wayland)."""
    for name, member in gb.SDL3_PLAIN_VARIABLES.items():
        assert f"-D{name}=ON" in gb.SDL3_OPTIONS
        text = _distfile_text(gb.SDL3, member)
        if text is None:
            pytest.skip(f"{gb.SDL3.tarball} not in the distfiles")
        assert f"if(NOT {name})" in text


def test_compat_dlopens_the_soname_the_base_caches():
    text = _distfile_text(gb.SDL2_COMPAT, "src/sdl2_compat.c")
    if text is None:
        pytest.skip(f"{gb.SDL2_COMPAT.tarball} not in the distfiles")
    assert '#define SDL3_LIBNAME "libSDL3.so.0"' in text
    assert "libSDL3.so.0" in gb.sdl_sonames()


@pytest.mark.parametrize("debarch", ["armhf", "arm64"])
def test_sdl_script_builds_sdl3_then_compat_into_one_folder(debarch):
    arch = gb.ARCHES[debarch]
    script = gb.sdl_script(arch, 3)
    sdl3 = script.index(f"tar -xzf /src/{gb.SDL3.tarball} -C /work/build\n")
    sdl3_install = script.index(
        f"DESTDIR={gb.SDL_DESTDIR} cmake --install /work/build/SDL3-3.4.20/_build --strip\n")
    compat = script.index(f"tar -xzf /src/{gb.SDL2_COMPAT.tarball} -C /work/build\n")
    assert sdl3 < sdl3_install < compat       # the compat needs the installed SDL3 headers
    assert "ninja -C /work/build/sdl2-compat-2.32.74/_build -j 3\n" in script
    assert "-DSDL2COMPAT_X11=OFF" in script and "-DSDL_KMSDRM=ON" in script
    assert "SDL2-2.32" not in script
    sdl2 = gb.sdl_script(arch, 3, "sdl2")
    assert f"tar -xzf /src/{gb.SDL2_TARBALL} -C /work/build\n" in sdl2
    assert "SDL3" not in sdl2 and "sdl2-compat" not in sdl2
    assert f"DESTDIR={gb.SDL_DESTDIR} cmake --install /work/build/SDL2-{gb.SDL2_VERSION}" in sdl2


@pytest.mark.parametrize("debarch", ["armhf", "arm64"])
def test_sdl3_is_patched_after_unpacking_and_before_configuring(debarch):
    """The project's SDL patches (psp-n64-portmaster 3.6): applied in order to the pristine
    tarball, only to the library they belong to."""
    script = gb.sdl_script(gb.ARCHES[debarch], 3)
    src = "/work/build/SDL3-3.4.20"
    unpack = script.index(f"tar -xzf /src/{gb.SDL3.tarball} -C /work/build\n")
    patch = script.index(
        f"patch -p1 -d {src} -i {gb.SDL_PATCHES_GUEST}/sdl3/0001-hide-the-cursor-of-an-idle-mouse.patch\n")
    configure = script.index(f"-S {src}")
    assert unpack < patch < configure
    assert script.count("patch -p1") == len(gb.SDL_PATCHES["sdl3"])
    assert "patch -p1" not in gb.sdl_script(gb.ARCHES[debarch], 3, "sdl2")


def test_sdl_patches_are_in_git_with_their_sums(tmp_path):
    gb.check_sdl_patches("sdl3")
    gb.check_sdl_patches("sdl2")                       # no patch for SDL2: nothing to check
    # a changed or missing patch is refused
    for name, _ in gb.SDL_PATCHES["sdl3"]:
        (tmp_path / "sdl3").mkdir(exist_ok=True)
        (tmp_path / "sdl3" / name).write_text("changed\n")
    with pytest.raises(gb.GlibcBaseError, match="sha256"):
        gb.check_sdl_patches("sdl3", tmp_path)
    with pytest.raises(gb.GlibcBaseError, match="missing"):
        gb.check_sdl_patches("sdl3", tmp_path / "none")


def test_required_files_name_both_sdl_libraries():
    arch = gb.ARCHES["armhf"]
    files = gb.required_files(arch, "26.1.6")
    assert "usr/lib/arm-linux-gnueabihf/libSDL3.so.0" in files
    assert "usr/lib/arm-linux-gnueabihf/libSDL2-2.0.so.0" in files
    sdl2 = gb.required_files(arch, "26.1.6", "sdl2")
    assert "usr/lib/arm-linux-gnueabihf/libSDL2-2.0.so.0" in sdl2
    assert not [f for f in sdl2 if "SDL3" in f]


def test_check_ld_cache_needs_the_sdl_sonames_at_the_mounted_paths(tmp_path):
    arch = gb.ARCHES["arm64"]
    (tmp_path / "etc").mkdir()
    cache = tmp_path / "etc/ld.so.cache"
    lib = "/opt/lume-glibc/usr/lib/aarch64-linux-gnu/"
    # ld.so.cache: a string table of NUL-terminated sonames and paths
    cache.write_bytes(b"glibc-ld.so.cache1.1\0libSDL2-2.0.so.0\0" + lib.encode()
                      + b"libSDL2-2.0.so.0\0")
    gb.check_ld_cache(tmp_path, arch, "sdl2")
    with pytest.raises(gb.GlibcBaseError, match="libSDL3.so.0"):
        gb.check_ld_cache(tmp_path, arch)
    cache.write_bytes(cache.read_bytes() + b"libSDL3.so.0\0" + lib.encode()
                      + b"libSDL3.so.0\0")
    gb.check_ld_cache(tmp_path, arch)
    # the soname alone, without the mounted path, is not enough
    cache.write_bytes(b"libSDL3.so.0\0/usr/lib/libSDL3.so.0\0" + lib.encode()
                      + b"libSDL2-2.0.so.0\0")
    with pytest.raises(gb.GlibcBaseError, match="libSDL3.so.0"):
        gb.check_ld_cache(tmp_path, arch)
    cache.unlink()
    with pytest.raises(gb.GlibcBaseError, match="no entry"):
        gb.check_ld_cache(tmp_path, arch)


def test_variant_squashfs_path(tmp_path):
    assert gb.variant_squashfs_path(tmp_path, "armhf", "sdl2") == \
        tmp_path / "glibc/armhf/glibc-armhf-sdl2.squashfs"
    assert gb.variant_squashfs_path(tmp_path, "arm64", "sdl3") == \
        tmp_path / "glibc/arm64/glibc-arm64-sdl3.squashfs"
    with pytest.raises(ValueError):
        gb.variant_squashfs_path(tmp_path, "arm64", "sdl1")


# --- the versions of the image (Alpine index) ------------------------------------------------

def _apkindex(path: Path, description: str, packages: dict[str, str]) -> Path:
    """An APKINDEX.tar.gz as Alpine ships it: a signature gzip stream, then the index one."""
    import gzip
    import io
    import tarfile

    def stream(files: dict[str, bytes], eof: bool) -> bytes:
        buf = io.BytesIO()
        with tarfile.open(fileobj=buf, mode="w") as tar:
            for name, data in files.items():
                info = tarfile.TarInfo(name)
                info.size = len(data)
                tar.addfile(info, io.BytesIO(data))
            end = tar.offset
        raw = buf.getvalue()
        if not eof:                                  # abuild cuts the end blocks of the first
            raw = raw[:end]
        return gzip.compress(raw, mtime=0)

    index = "".join(f"C:Q1x=\nP:{n}\nV:{v}\nA:aarch64\n\n" for n, v in packages.items())
    path.parent.mkdir(parents=True, exist_ok=True)
    path.write_bytes(stream({".SIGN.RSA.x.rsa.pub": b"sig"}, False)
                     + stream({"DESCRIPTION": description.encode(),
                               "APKINDEX": index.encode()}, True))
    return path


def test_alpine_sdl_versions_reads_the_index(tmp_path):
    cache = tmp_path / "cache"
    a = _apkindex(cache / "lume-cross/aarch64/sysroot/var/cache/apk/APKINDEX.1.tar.gz",
                  "v3.25.1-333-g0e2628e9da9", {"sdl3": "3.4.20-r0", "sdl2-compat": "2.32.74-r1",
                                               "sdl2": "2.32.10-r0", "zlib": "1.3-r0"})
    b = _apkindex(cache / "lume-cross/armv7/apk-cache/APKINDEX.2.tar.gz",
                  "v3.25.1-334-ge8fbe7cf23f", {"musl": "1.2.5-r0"})
    old = _apkindex(cache / "lume-cross/armv7/apk-cache/APKINDEX.3.tar.gz",
                    "v3.24.4-1-gabc", {"sdl3": "3.4.10-r0"})
    assert gb.cached_alpine_indexes(cache) == sorted([a, b, old])
    assert gb.read_apkindex_versions(a)[0] == "v3.25.1-333-g0e2628e9da9"
    found = gb.alpine_sdl_versions(gb.cached_alpine_indexes(cache), "3.25")
    assert found == {"sdl3": {"3.4.20"}, "sdl2-compat": {"2.32.74"}}   # 3.24 left out
    gb.check_alpine_versions(found)
    with pytest.raises(gb.GlibcBaseError, match=r"sdl3 3\.4\.22.*update glibc_base\.SDL3"):
        gb.check_alpine_versions({"sdl3": {"3.4.22"}})
    with pytest.raises(gb.GlibcBaseError, match=r"SDL2_COMPAT"):
        gb.check_alpine_versions({"sdl2-compat": {"2.32.76"}})


def test_the_base_has_the_sdl_of_the_image():
    """sdl3-runtime D2, D8: the glibc base and the image never drift. Reads the Alpine indexes
    the builds cached (lume_cross sysroots); skipped when none has the SDL packages."""
    from lume_tool.container import ALPINE_VERSION
    from lume_tool.paths import cache_dir

    found = gb.alpine_sdl_versions(gb.cached_alpine_indexes(cache_dir()), ALPINE_VERSION)
    if not found:
        pytest.skip(f"no cached Alpine {ALPINE_VERSION} index with sdl3/sdl2-compat")
    assert found.get("sdl3", {gb.SDL3.version}) == {gb.SDL3.version}
    assert found.get("sdl2-compat", {gb.SDL2_COMPAT.version}) == {gb.SDL2_COMPAT.version}


# --- command lines ---------------------------------------------------------------------------

def test_mmdebstrap_argv_library_only():
    argv = gb.mmdebstrap_argv(gb.ARCHES["arm64"], "/work/root")
    assert argv[0] == "mmdebstrap"
    assert "--variant=extract" in argv     # no essential set, no maintainer scripts
    assert "--architectures=arm64" in argv
    # the .deb files stay for the package list: both skips are needed (2026-12-02 build)
    assert {"--skip=download/empty", "--skip=cleanup/apt/cache"} <= set(argv)
    include = next(a for a in argv if a.startswith("--include="))
    # the R36S's base adds the Vulkan loader; the GA36's does not
    assert include.removeprefix("--include=").split(",") == list(gb.PACKAGES) + ["libvulkan1"]
    armhf = next(a for a in gb.mmdebstrap_argv(gb.ARCHES["armhf"], "/w")
                 if a.startswith("--include="))
    assert armhf.removeprefix("--include=").split(",") == list(gb.PACKAGES)
    assert not gb.forbidden_package("libvulkan1")
    assert argv[-3:-1] == ["trixie", "/work/root"]
    assert argv[-1].endswith(" trixie main")
    assert gb.SNAPSHOT_URL in argv[-1]


def test_ldconfig_cache_names_the_mounted_paths():
    arch = gb.ARCHES["armhf"]
    argv = gb.ldconfig_argv(arch, "/x/sbin/ldconfig", "/work/stage")
    assert argv[:4] == ["/x/sbin/ldconfig", "-X", "-r", "/work/stage"]
    assert argv[argv.index("-C") + 1] == "/opt/lume-glibc/etc/ld.so.cache"
    # merged /usr: one folder, the one lume-glibc links /lib/<triplet> and /usr/lib/<triplet> to
    assert gb.ld_so_conf(arch).split() == ["/opt/lume-glibc/usr/lib/arm-linux-gnueabihf"]


def test_base_is_merged_usr_like_lume_glibc_expects():
    # the helper links the loader from usr/lib/<triplet> (BASE_LOADER in lume-glibc.c)
    helper = (gb.REPO_ROOT / "aports/lume-glibc/lume-glibc.c").read_text()
    assert '#define BASE_LIBDIR P_BASE "/usr/lib/" TRIPLET' in helper
    for debarch in ("armhf", "arm64"):
        arch = gb.ARCHES[debarch]
        script = gb.base_script(arch, gb.MesaSource("26.1.6", "mesa-26.1.6.tar.xz", "0" * 128), 4)
        base = "/work/stage/opt/lume-glibc"
        assert f"cp -a {base}/lib/{arch.triplet}/. {base}/usr/lib/{arch.triplet}/" in script
        assert f"ln -sfn usr/lib/{arch.triplet}/{arch.loader} {base}/{arch.loader}" in script
        files = gb.required_files(arch, "26.1.6")
        assert f"usr/lib/{arch.triplet}/{arch.loader}" in files
        assert not [f for f in files if f.startswith("lib/")]
        # the R36S's base keeps the PanVK ICD that port-run names (lume-gpu 4.19); without
        # usr/share/vulkan in the kept folders the loader found no driver and GZDoom fell to GL
        icd = "usr/share/vulkan/icd.d/panfrost_icd.aarch64.json"
        assert (icd in files) is (debarch == "arm64")
        assert "usr/share/vulkan" in script


def test_port_run_names_the_icd_the_base_keeps():
    """The ICD path port-run gives the Vulkan loader is the one the arm64 base must contain."""
    text = (ROOT / "aports/lume-games/files/usr/libexec/lume/port-run").read_text()
    icd = next(f for f in gb.required_files(gb.ARCHES["arm64"], "26.1.6") if f.endswith(".json"))
    assert f"GLIBC_VK_ICD=/opt/lume-glibc/{icd}\n" in text


def test_check_tree_refuses_a_split_lib_and_dangling_links(tmp_path):
    arch = gb.ARCHES["armhf"]
    t = arch.triplet
    for rel in gb.required_files(arch, "26.1.6"):
        (tmp_path / rel).parent.mkdir(parents=True, exist_ok=True)
        (tmp_path / rel).write_text("x")
    gb.check_tree(tmp_path, arch, "26.1.6")              # a good tree passes
    (tmp_path / "lib" / t).mkdir(parents=True)
    (tmp_path / f"usr/lib/{t}/libgone.so.1").symlink_to("libnothere.so.1")
    with pytest.raises(gb.GlibcBaseError) as e:
        gb.check_tree(tmp_path, arch, "26.1.6")
    assert "merged /usr" in str(e.value) and "dangling link" in str(e.value)


def test_apt_setup_pins_the_snapshot():
    text = gb.apt_setup("trixie", backports=True)
    assert f"{gb.SNAPSHOT_URL} trixie main" in text
    assert f"{gb.SNAPSHOT_URL} trixie-backports main" in text
    assert "backports" not in gb.apt_setup("trixie")
    assert "Pin-Priority: 1001" in text
    assert "--allow-downgrades" in text
    assert "deb.debian.org" not in text


@pytest.mark.parametrize("debarch", ["armhf", "arm64"])
def test_base_script(debarch):
    arch = gb.ARCHES[debarch]
    mesa = gb.MesaSource("26.1.6", "mesa-26.1.6.tar.xz", "0" * 128)
    script = gb.base_script(arch, mesa, 4)
    assert f"dpkg --add-architecture {debarch}" in script
    assert "--variant=extract" in script
    assert "--cross-file /work/cross.ini" in script
    assert "-Dllvm=disabled" in script
    assert "ninja -C _build -j 4" in script
    assert "llvm-" not in script and "libclang" not in script
    assert f"apt-get download libc-bin:{debarch}" in script
    assert f"/opt/lume-glibc/{arch.loader}" in script
    assert ("PATH=/tools/bin" in script) == (debarch == "arm64")
    assert "/work/packages.tsv" in script
    # the SDL after Mesa, against the Mesa installed in the container, then into the base:
    # SDL3 and sdl2-compat by default, SDL2 in the sdl2 variant
    for sdl, first in (("sdl3", gb.SDL3.tarball), ("sdl2", gb.SDL2_TARBALL)):
        s = gb.base_script(arch, mesa, 4, sdl)
        assert s.index("meson install -C _build --no-rebuild\n") < \
            s.index(f"tar -xzf /src/{first}") < s.index("--variant=extract")
        assert s.index("cp -a /work/sdl/. /work/root/\n") > s.index("cp -a /work/mesa/.")
        assert gb.sdl_script(arch, 4, sdl) in s
    assert script == gb.base_script(arch, mesa, 4, "sdl3")
    assert "-DSDL_KMSDRM=ON" in script
    # trixie's own meson (1.7; Mesa 26 needs 1.4): no backports any more
    assert "meson" in gb.build_packages(arch)
    assert "backports" not in script
    assert "Pin: release n=trixie" in script
    # trixie's libc-bin ships the static ldconfig in usr/sbin
    assert "/work/libc-bin/x/usr/sbin/ldconfig -X -r /work/stage" in script
    assert "libsdl2" not in script and "libsdl3" not in script


def test_tools_script_builds_only_host_programs():
    mesa = gb.MesaSource("26.1.6", "mesa-26.1.6.tar.xz", "0" * 128)
    script = gb.tools_script(mesa, 2)
    assert "trixie" in script
    for prog in gb.TOOL_PROGRAMS:
        assert prog in script
    assert "-Dinstall-mesa-clc=true" in script
    assert "-Dinstall-precomp-compiler=true" in script
    assert "ld-linux-x86-64.so.2" in script
    # -Dstatic-libclc=all reads /usr/lib/clc/spirv*-mesa3d-.spv, shipped by libclc-N only
    assert f"libclc-{gb.TOOLS_LLVM} " in script + " "


def test_squash_script_reproducible():
    script = gb.squash_script("armhf", 3)
    assert "mksquashfs /glibc/work/stage/opt/lume-glibc /glibc/glibc-armhf.squashfs" in script
    for opt in ("-mkfs-time 0", "-all-time 0", "-comp zstd", "-all-root", "-no-xattrs",
                "-noappend", "-processors 3"):
        assert opt in script


# --- tree check and manifest -----------------------------------------------------------------

def _tree(base: Path, arch: gb.Arch, version: str) -> None:
    for rel in gb.required_files(arch, version):
        p = base / rel
        p.parent.mkdir(parents=True, exist_ok=True)
        p.write_text("x")


def test_check_tree_ok_and_refusals(tmp_path):
    arch = gb.ARCHES["arm64"]
    _tree(tmp_path, arch, "26.1.6")
    gb.check_tree(tmp_path, arch, "26.1.6")

    (tmp_path / "usr/bin").mkdir(parents=True)
    with pytest.raises(gb.GlibcBaseError, match="program folder usr/bin"):
        gb.check_tree(tmp_path, arch, "26.1.6")
    (tmp_path / "usr/bin").rmdir()

    (tmp_path / "usr/lib/aarch64-linux-gnu/libLLVM-15.so.1").write_text("x")
    with pytest.raises(gb.GlibcBaseError, match="libLLVM"):
        gb.check_tree(tmp_path, arch, "26.1.6")
    (tmp_path / "usr/lib/aarch64-linux-gnu/libLLVM-15.so.1").unlink()

    for lib in ("libX11.so.6", "libpulse.so.0", "libwayland-client.so.0", "libdbus-1.so.3",
                "libsystemd.so.0", "libdecor-0.so.0", "libxcb.so.1"):
        (tmp_path / "usr/lib/aarch64-linux-gnu" / lib).write_text("x")
        with pytest.raises(gb.GlibcBaseError, match=re.escape(lib)):
            gb.check_tree(tmp_path, arch, "26.1.6")
        (tmp_path / "usr/lib/aarch64-linux-gnu" / lib).unlink()

    (tmp_path / "usr/lib/aarch64-linux-gnu/libgbm.so.1").unlink()
    with pytest.raises(gb.GlibcBaseError, match="missing usr/lib/aarch64-linux-gnu/libgbm"):
        gb.check_tree(tmp_path, arch, "26.1.6")


def test_manifest_text():
    arch = gb.ARCHES["armhf"]
    mesa = gb.MesaSource("26.1.6", "mesa-26.1.6.tar.xz", "0" * 128)
    text = gb.manifest_text(arch, mesa, "2.36", gb.parse_packages(
        "libc6\t2.36-9\tarmhf\t" + "c" * 64 + "\n"), "d" * 64, 1234)
    assert f"snapshot={gb.SNAPSHOT}\n" in text
    assert "glibc=2.36\n" in text
    assert "mesa=26.1.6 gallium=lima,kmsro llvm=no\n" in text
    assert "mesa_patches=\n" in text
    patched = gb.manifest_text(arch, PATCHED, "2.36", [], "d" * 64, 1)
    assert "mesa_patches=23575.patch lume-gpu-0001-x.patch\n" in patched
    assert "sha256=" + "d" * 64 + "\n" in text
    # the default variant: SDL3 and sdl2-compat, each with its version, sum and options
    assert "\nsdl=sdl3\n" in text
    assert f"\nsdl3=3.4.20 sha512={gb.SDL3.sha512}\n" in text
    assert "\nsdl3_options=" + " ".join(gb.SDL3_OPTIONS) + "\n" in text
    assert f"\nsdl2_compat=2.32.74 sha512={gb.SDL2_COMPAT.sha512}\n" in text
    assert "\nsdl2_compat_options=" + " ".join(gb.SDL2_COMPAT_OPTIONS) + "\n" in text
    assert "\nsdl3_patches=0001-hide-the-cursor-of-an-idle-mouse.patch\n" in text
    assert "sdl2_compat_patches" not in text
    assert "\nsdl2=" not in text
    # the sdl2 variant: the lines of the bases before sdl3-runtime, plus sdl=sdl2
    sdl2 = gb.manifest_text(arch, mesa, "2.36", [], "d" * 64, 1, "sdl2")
    assert "\nsdl=sdl2\n" in sdl2
    assert f"\nsdl2={gb.SDL2_VERSION} sha512={gb.SDL2_SHA512}\n" in sdl2
    assert "\nsdl2_options=" + " ".join(gb.SDL2_OPTIONS) + "\n" in sdl2
    assert "sdl3" not in sdl2 and "sdl2_compat" not in sdl2
    assert "libc6=2.36-9 armhf " + "c" * 64 + "\n" in text
    assert gb.manifest_path("armhf") == ROOT / "rootfs/glibc/manifest-armhf.txt"
    # the R36S's base names its Vulkan driver and its SDL with Vulkan (lume-gpu 4.19)
    for sdl in gb.SDL_VARIANTS:
        arm64 = gb.manifest_text(gb.ARCHES["arm64"], mesa, "2.36", [], "d" * 64, 1, sdl)
        assert "mesa=26.1.6 gallium=panfrost,kmsro vulkan=panfrost llvm=no\n" in arm64
        assert "-DSDL_VULKAN=ON" in arm64 and "-DSDL_VULKAN=OFF" not in arm64


@pytest.mark.parametrize("debarch", ["armhf", "arm64"])
def test_versioned_manifest_has_the_known_keys(debarch):
    """The manifest in git is one of the two variants (rebuilt by task 5.2)."""
    text = gb.manifest_path(debarch).read_text()
    keys = [line.split("=", 1)[0] for line in text.splitlines()[:16] if "=" in line]
    sdl = next((line.split("=", 1)[1] for line in text.splitlines()
                if line.startswith("sdl=")), "sdl2")          # before sdl3-runtime: sdl2
    assert sdl in gb.SDL_VARIANTS
    for rel in gb.sdl_releases(sdl):
        assert rel.name in keys and f"{rel.name}_options" in keys


def test_cli_build_glibc_arguments():
    args = _parser().parse_args(["build-glibc", "--arch", "arm64", "--jobs", "2"])
    assert (args.command, args.arch, args.jobs, args.sdl) == ("build-glibc", "arm64", 2, "sdl3")
    args = _parser().parse_args(["build-glibc", "--arch", "armhf", "--sdl", "sdl2"])
    assert args.sdl == "sdl2"
    with pytest.raises(SystemExit):
        _parser().parse_args(["build-glibc", "--arch", "amd64"])
    with pytest.raises(SystemExit):
        _parser().parse_args(["build-glibc", "--arch", "arm64", "--sdl", "sdl1"])
