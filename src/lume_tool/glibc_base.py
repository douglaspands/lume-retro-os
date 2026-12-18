"""The glibc base of the PortMaster ports (psp-n64-portmaster, design D0 and D4).

One read-only squashfs per console architecture (`armhf` on the GA36, `arm64` on the R36S)
with libraries only: Debian 13 (trixie, glibc 2.41) pinned by a snapshot.debian.org date,
plus Mesa compiled here from the tarball and the patch series of `aports/mesa` (the same tree
as the console images, lume-gpu D2), with only the console's
gallium driver (`lima` or `panfrost`, `kmsro` comes with them) and without LLVM. The helper
`lume-glibc` (D6) mounts it at `/opt/lume-glibc` while a glibc port runs; nothing else uses it.

Stages (each one a podman container, all on linux/amd64; the target binaries are never run
except the static `ldconfig`, through qemu-user binfmt):

1. tools (arm64 only): Debian 13 builds the host programs Mesa needs to precompile the
   panfrost OpenCL shaders (`mesa_clc`, `vtn_bindgen2`, `panfrost_compile`). They link LLVM,
   but only at build time; they are bundled with their library closure and their own
   loader, so they run inside the container of stage 2. `lima` needs none of them.
2. base (trixie): cross-compiles Mesa, then the SDL against it (KMSDRM, GLES through EGL,
   ALSA, udev; no X11, wayland or pulse: Debian's libsdl would drag the whole desktop
   chain), against trixie's glibc and libraries; extracts the runtime libraries with
   `mmdebstrap --variant=extract`; overlays Mesa and the SDL; keeps only the
   library folders; generates `etc/ld.so.cache` for the folders as mounted at
   `/opt/lume-glibc`; lists the packages used.
3. host (Python): checks the tree (no shell, Python nor LLVM; the files the ports need; the
   SDL sonames in the ld.so.cache), writes `VERSION` with the glibc version.
4. squash (the Alpine x86_64 builder): mksquashfs with fixed times and owners, zstd.
5. host: the manifest (snapshot, Mesa, packages, sha256 of the squashfs), versioned in
   `rootfs/glibc/manifest-<debarch>.txt`.

How dpkg's essential set is avoided: `--variant=extract` installs nothing by default (not
even the `Essential: yes` packages: no shell, coreutils, perl or dpkg) and only unpacks the
packages given with `--include` and their dependencies, without running maintainer scripts.
The tree is then cut down to the library folders, and the result is checked again for any
program (bin/sbin folders, interpreters, `libLLVM`).

The SDL of the base (sdl3-runtime D8), chosen per build with `lume build-glibc --sdl`:

- `sdl3` (default): SDL3 and sdl2-compat, the same versions as the console images (Alpine's
  `sdl3` and `sdl2-compat`; a unit test compares them with the cached Alpine index). The SDL2
  ports load `libSDL2-2.0.so.0` from sdl2-compat, which dlopens `libSDL3.so.0` through the
  base's ld.so.cache. `lume build-glibc --arch <debarch>`.
- `sdl2`: the original SDL2 2.32.10, the base before sdl3-runtime, kept for the A/B of task 5.3
  and as the way back. `lume build-glibc --arch <debarch> --sdl sdl2`.

Both write the same slot input (`glibc-<debarch>.squashfs`) and manifest; the manifest names
the variant (`sdl=`). A copy `glibc-<debarch>-<sdl>.squashfs` stays next to it, so an A/B can
put either one back as the slot input without building again.

Debian 13 (sdl3-runtime 5.1, user, 2026-12-17; the base was Debian 12, glibc 2.36, before):
trixie finished the 64-bit time_t transition, so libraries whose ABI carries a time_t were
renamed with a `t64` suffix (`libasound2t64`, `libglib2.0-0t64`), on every architecture
(arm64 keeps the old names only as virtual packages, its ABI did not change). On armhf the
ABI did change: an old armhf port built against `libasound2`/GLib with a 32-bit time_t may
misbehave where a time_t crosses the library boundary (ALSA timestamps, GLib time calls).
The device A/B of task 5.3 on the GA36 must check the test ports for it; if one breaks, the
choice is a non-t64 copy of the library in the base or bookworm for the armhf base only.
"""

from __future__ import annotations

import hashlib
import re
import shlex
from dataclasses import dataclass
from pathlib import Path

from lume_tool.paths import REPO_ROOT

# --- pinned inputs ---------------------------------------------------------------------------

# The archive as it was right after the last trixie point release (13.8, 2026-11-21; its
# Release file at this snapshot says Version: 13.8). Stage 1 uses the same snapshot.
SNAPSHOT = "20261122T000000Z"
SNAPSHOT_URL = "http://snapshot.debian.org/archive/debian/" + SNAPSHOT
SUITE = "trixie"
TOOLS_SUITE = "trixie"            # stage 1 only: LLVM, libclc and SPIRV-Tools for mesa_clc
TOOLS_LLVM = "19"
# The images only provide apt; every package is downgraded/upgraded to the snapshot (pin 1001)
BASE_IMAGE = "docker.io/library/debian:trixie-slim"
TOOLS_IMAGE = "docker.io/library/debian:trixie-slim"
GLIBC_MIN = (2, 35)               # spec glibc-ports: "glibc 2.35 or newer"

MOUNT_POINT = "/opt/lume-glibc"
MESA_APORT = REPO_ROOT / "aports/mesa"
MESA_APKBUILD = MESA_APORT / "APKBUILD"
PATCHES_GUEST = "/patches"        # aports/mesa in the containers: the patch series
MANIFEST_DIR = REPO_ROOT / "rootfs/glibc"


@dataclass(frozen=True)
class Arch:
    debarch: str          # Debian architecture name
    triplet: str          # Debian multiarch folder
    cpu_family: str       # meson host_machine
    cpu: str
    gallium: str          # the console's GPU driver (kmsro is enabled by meson with it)
    loader: str           # file name of the glibc dynamic loader
    console: str
    vulkan: str = ""      # Mesa's Vulkan driver for the ports (none: GLES only)


ARCHES: dict[str, Arch] = {
    "armhf": Arch("armhf", "arm-linux-gnueabihf", "arm", "armv7", "lima",
                  "ld-linux-armhf.so.3", "ga36"),
    # the R36S's ports get Vulkan too (lume-gpu 4.19, user, 2026-12-13): PanVK in our Mesa,
    # Debian's loader (libvulkan1, which needs only libc6) and the SDL with Vulkan on KMSDRM
    "arm64": Arch("arm64", "aarch64-linux-gnu", "aarch64", "aarch64", "panfrost",
                  "ld-linux-aarch64.so.1", "r36s", vulkan="panfrost"),
}

# Runtime libraries asked for (their Depends come along). The SDL and Mesa are ours, so
# Debian's libsdl2-2.0-0/libsdl3-0 (X11, wayland, pulse, dbus, systemd) and libgbm1 never
# come in.
PACKAGES = (
    "libc6",
    "libstdc++6",
    # trixie's t64 names (see the module doc) on both architectures: armhf has no libasound2
    # nor libglib2.0-0 at all, arm64 has them only as virtual packages
    "libasound2t64",       # our SDL dlopens libasound.so.2
    "libudev1",            # our SDL dlopens libudev.so.1 (evdev input discovery)
    "libdrm2",
    # no libglvnd0/libegl1/libgles2: Debian's libegl1 depends on its own Mesa (libegl-mesa0,
    # with X11, xcb and wayland; first build, 2026-12-02); our Mesa is built without glvnd and
    # ships libEGL.so.1 and libGLESv2.so.2 itself
    "libexpat1",           # what our Mesa links besides libdrm
    "zlib1g",
    "libzstd1",
    # what ports built on the CFWs' systems link and do not bring (PortMaster's GZDoom of Doom
    # Engines: libbz2.so.1.0, libgomp.so.1; lume-gpu 4.19, 2026-12-13)
    "libbz2-1.0",
    "libgomp1",
    # the same port's libfluidsynth links GLib; without it the glibc loader went on to the
    # system's /usr/lib and loaded Alpine's musl GLib into the port: SIGSEGV (2026-12-13)
    "libglib2.0-0t64",
)
VULKAN_PACKAGES = ("libvulkan1",)   # the Vulkan loader of the ports (Arch.vulkan)


def packages(arch: Arch) -> tuple[str, ...]:
    """The Debian packages of one base: the Vulkan loader only where the base has a driver."""
    return PACKAGES + (VULKAN_PACKAGES if arch.vulkan else ())

# --- the SDL of the base (sdl3-runtime D8) ----------------------------------------------------

SDL_VARIANTS = ("sdl3", "sdl2")
DEFAULT_SDL = "sdl3"


@dataclass(frozen=True)
class SdlRelease:
    """One pinned release tarball of the SDL of the base."""
    name: str             # manifest key: sdl2, sdl3, sdl2_compat
    alpine: str           # the Alpine package of the same library ("" for none in the image)
    version: str
    tarball: str
    url: str
    sha512: str

    @property
    def srcdir(self) -> str:
        """The top folder of the tarball (`SDL3-3.4.20`, `sdl2-compat-2.32.74`)."""
        return self.tarball.removesuffix(".tar.gz")


# SDL2 built here, the way dArkOS does (rk3326_core_builds scripts/sdl2.sh): KMSDRM, GLES
# through EGL, ALSA; no X11, wayland, pulse, desktop GL or Vulkan. The `sdl2` variant: the base
# before sdl3-runtime, kept for the A/B (task 5.3) and the way back.
SDL2_VERSION = "2.32.10"
SDL2_TARBALL = f"SDL2-{SDL2_VERSION}.tar.gz"
SDL2_URL = (f"https://github.com/libsdl-org/SDL/releases/download/release-{SDL2_VERSION}/"
            f"{SDL2_TARBALL}")
SDL2_SHA512 = ("b67ebdb46bc3b41c974113937e15445e47a6e115692761e2812c3965e85b9ca4"
               "d804633de6369fa3dd36cc77f5d08655570c1707245b2c46f88114aa3238fd1b")
SDL2_OPTIONS = (
    "-DSDL_SHARED=ON", "-DSDL_STATIC=OFF", "-DSDL_TEST=OFF", "-DSDL_RPATH=OFF",
    "-DSDL_CCACHE=OFF",
    # video: KMSDRM with GLES 1/2 through EGL (our Mesa, no glvnd); nothing else
    "-DSDL_KMSDRM=ON", "-DSDL_OPENGLES=ON", "-DSDL_OPENGL=OFF", "-DSDL_VULKAN=OFF",
    "-DSDL_X11=OFF", "-DSDL_WAYLAND=OFF", "-DSDL_WAYLAND_SHARED=OFF",
    "-DSDL_WAYLAND_LIBDECOR=OFF", "-DSDL_RPI=OFF", "-DSDL_VIVANTE=OFF", "-DSDL_DIRECTFB=OFF",
    # audio: ALSA only, dlopened
    "-DSDL_ALSA=ON", "-DSDL_ALSA_SHARED=ON", "-DSDL_PULSEAUDIO=OFF", "-DSDL_PIPEWIRE=OFF",
    "-DSDL_JACK=OFF", "-DSDL_ESD=OFF", "-DSDL_ARTS=OFF", "-DSDL_NAS=OFF", "-DSDL_SNDIO=OFF",
    "-DSDL_OSS=OFF", "-DSDL_FUSIONSOUND=OFF", "-DSDL_LIBSAMPLERATE=OFF",
    # desktop services
    "-DSDL_DBUS=OFF", "-DSDL_IBUS=OFF",
    # input: evdev devices found through libudev (dlopened; eudev runs on the console)
    "-DSDL_LIBUDEV=ON", "-DSDL_HIDAPI_LIBUSB=OFF",
)


SDL2 = SdlRelease("sdl2", "sdl2", SDL2_VERSION, SDL2_TARBALL, SDL2_URL, SDL2_SHA512)

# The `sdl3` variant (default): the same versions as the image (Alpine 3.25 `sdl3` and
# `sdl2-compat`; they always follow Alpine stable; test_glibc_base compares them with the
# cached Alpine index). The sums are the ones of Alpine's APKBUILDs (3.25-stable
# community/sdl3, community/sdl2-compat), checked on download.
SDL3_VERSION = "3.4.20"
SDL3 = SdlRelease(
    "sdl3", "sdl3", SDL3_VERSION, f"SDL3-{SDL3_VERSION}.tar.gz",
    f"https://github.com/libsdl-org/SDL/releases/download/release-{SDL3_VERSION}/"
    f"SDL3-{SDL3_VERSION}.tar.gz",
    "6ac2566e58f4db58112dcf328ee829f855f5f3c00329ebb358be706f8958fa98"
    "0d0e0d7247678b76a8bc6e9137fc4a17424d84105f39de178af3a99680559d63")
SDL2_COMPAT_VERSION = "2.32.74"
SDL2_COMPAT = SdlRelease(
    "sdl2_compat", "sdl2-compat", SDL2_COMPAT_VERSION,
    f"sdl2-compat-{SDL2_COMPAT_VERSION}.tar.gz",
    f"https://github.com/libsdl-org/sdl2-compat/releases/download/"
    f"release-{SDL2_COMPAT_VERSION}/sdl2-compat-{SDL2_COMPAT_VERSION}.tar.gz",
    "9130719dc57137c22fe9d553fdae0400e6d9ad4fa55592dc942b4d79e3654478"
    "c494b932eebcfbe2f89da2f43bf37ea7705dcaea94c9bb5b01c655802cbd3b12")

# The project's patches of the SDL of the base (changes as patches: the tarball stays
# pristine), by manifest key, applied in order with `patch -p1` after unpacking: (file name in
# rootfs/glibc/patches/<key>/, sha256). Lume only, never sent upstream.
SDL_PATCH_DIR = REPO_ROOT / "rootfs/glibc/patches"
SDL_PATCHES_GUEST = "/sdl-patches"   # SDL_PATCH_DIR in the stage 2 container
SDL_PATCHES: dict[str, tuple[tuple[str, str], ...]] = {
    # the cursor of an idle mouse (psp-n64-portmaster 3.6, user, 2026-12-18): hidden until a
    # mouse moves, again after LUME_CURSOR_IDLE_MS without motion; port-run sets the variable
    "sdl3": (("0001-hide-the-cursor-of-an-idle-mouse.patch",
              "7f3b4f6f1725d5a337ef652f90cfb634a2f56eb5b512745755ac2538b2cdd7d1"),),
}


def check_sdl_patches(sdl: str = DEFAULT_SDL, root: Path | None = None) -> None:
    """Every SDL patch of a variant is in rootfs/glibc/patches/<key>/ with its sha256."""
    import hashlib

    root = SDL_PATCH_DIR if root is None else root
    for rel in sdl_releases(sdl):
        for name, sha256 in SDL_PATCHES.get(rel.name, ()):
            f = root / rel.name / name
            if not f.is_file():
                raise GlibcBaseError(f"SDL patch missing: {f}")
            got = hashlib.sha256(f.read_bytes()).hexdigest()
            if got != sha256:
                raise GlibcBaseError(f"SDL patch {f.name}: sha256 {got}, glibc_base pins {sha256}")


# SDL2_OPTIONS in SDL3 names, every one checked against its CMakeLists.txt (3.4.10, again on
# 3.4.20: the same option list; cmake ignores an unknown -D silently). Changed from SDL2: SDL_TEST is SDL_TEST_LIBRARY plus
# SDL_TESTS (and SDL_EXAMPLES); SDL_DIRECTFB, SDL_ESD, SDL_ARTS, SDL_NAS, SDL_FUSIONSOUND and
# SDL_LIBSAMPLERATE are gone (SDL3 has no such drivers and resamples itself). New in SDL3 and
# off here: SDL_ROCKCHIP (on by default on ARM; needs a `mali` pkg-config), SDL_OPENVR and
# SDL_LIBURING (async I/O through liburing).
SDL3_OPTIONS = (
    "-DSDL_SHARED=ON", "-DSDL_STATIC=OFF", "-DSDL_TEST_LIBRARY=OFF", "-DSDL_TESTS=OFF",
    "-DSDL_EXAMPLES=OFF", "-DSDL_RPATH=OFF", "-DSDL_CCACHE=OFF",
    # video: KMSDRM with GLES 1/2 through EGL (our Mesa, no glvnd); nothing else
    "-DSDL_KMSDRM=ON", "-DSDL_OPENGLES=ON", "-DSDL_OPENGL=OFF", "-DSDL_VULKAN=OFF",
    "-DSDL_X11=OFF", "-DSDL_WAYLAND=OFF", "-DSDL_WAYLAND_SHARED=OFF",
    "-DSDL_WAYLAND_LIBDECOR=OFF", "-DSDL_RPI=OFF", "-DSDL_ROCKCHIP=OFF", "-DSDL_VIVANTE=OFF",
    "-DSDL_OPENVR=OFF",
    # audio: ALSA only, dlopened
    "-DSDL_ALSA=ON", "-DSDL_ALSA_SHARED=ON", "-DSDL_PULSEAUDIO=OFF", "-DSDL_PIPEWIRE=OFF",
    "-DSDL_JACK=OFF", "-DSDL_SNDIO=OFF", "-DSDL_OSS=OFF",
    # desktop services
    "-DSDL_DBUS=OFF", "-DSDL_IBUS=OFF", "-DSDL_LIBURING=OFF",
    # input: evdev devices found through libudev (dlopened; eudev runs on the console)
    "-DSDL_LIBUDEV=ON", "-DSDL_HIDAPI_LIBUSB=OFF",
    # no X11 nor Wayland on purpose (KMSDRM only): SDL3's configure refuses that unless told
    # so (cmake/macros.cmake, README-cmake.md "fails to build without X11 or Wayland"); a
    # plain cache variable, not an option(), so the upstream check reads macros.cmake for it
    "-DSDL_UNIX_CONSOLE_BUILD=ON",
)

# Variables of SDL3_OPTIONS that SDL3 reads without declaring them as options (cmake ignores
# an unknown -D silently, so each one is checked in the file that reads it).
SDL3_PLAIN_VARIABLES = {"SDL_UNIX_CONSOLE_BUILD": "cmake/macros.cmake"}

# sdl2-compat 2.32.74 (its CMakeLists.txt; the same options as 2.32.68): only the headers of
# SDL3 at build time (SDL3 is dlopened at run time as libSDL3.so.0), taken from the SDL3 just
# built; X11 is on by default and `find_package(X11 REQUIRED)` would stop the configure.
SDL_DESTDIR = "/work/sdl"          # SDL3 (or SDL2) and sdl2-compat installed for the base
SDL2_COMPAT_OPTIONS = (
    "-DSDL2COMPAT_TESTS=OFF", "-DSDL2COMPAT_STATIC=OFF", "-DSDL2COMPAT_X11=OFF",
    "-DSDL2COMPAT_WERROR=OFF",
    # never an SDL3 of the build container: the headers of ours, explicitly
    "-DCMAKE_DISABLE_FIND_PACKAGE_SDL3=ON", f"-DSDL3_INCLUDE_DIRS={SDL_DESTDIR}/usr/include",
)


def _with_vulkan(options: tuple[str, ...], arch: Arch) -> tuple[str, ...]:
    """Vulkan on (KMSDRM through VK_KHR_display, the loader dlopened) where the base has a
    Vulkan driver."""
    if not arch.vulkan:
        return options
    return tuple("-DSDL_VULKAN=ON" if o == "-DSDL_VULKAN=OFF" else o for o in options)


def sdl2_options(arch: Arch) -> tuple[str, ...]:
    """SDL2_OPTIONS of one base (the `sdl2` variant)."""
    return _with_vulkan(SDL2_OPTIONS, arch)


def sdl3_options(arch: Arch) -> tuple[str, ...]:
    """SDL3_OPTIONS of one base (the `sdl3` variant)."""
    return _with_vulkan(SDL3_OPTIONS, arch)


def check_sdl(sdl: str) -> str:
    if sdl not in SDL_VARIANTS:
        raise ValueError(f"unknown SDL variant {sdl!r}: use {', '.join(SDL_VARIANTS)}")
    return sdl


def sdl_releases(sdl: str = DEFAULT_SDL) -> tuple[SdlRelease, ...]:
    """The tarballs of one variant, in build order."""
    return (SDL3, SDL2_COMPAT) if check_sdl(sdl) == "sdl3" else (SDL2,)


def sdl_sonames(sdl: str = DEFAULT_SDL) -> tuple[str, ...]:
    """The SDL libraries the ports load from the base (and its ld.so.cache must name)."""
    return (("libSDL3.so.0", "libSDL2-2.0.so.0") if check_sdl(sdl) == "sdl3"
            else ("libSDL2-2.0.so.0",))


def cmake_option_names(cmakelists: str) -> set[str]:
    """The cache options a CMakeLists.txt declares (`option`, `cmake_dependent_option` and
    SDL's `set_option`/`dep_option` macros): to check that no -D of ours is unknown."""
    return set(re.findall(r"^\s*(?:option|cmake_dependent_option|set_option|dep_option)"
                          r"\(\s*\"?([A-Za-z0-9_]+)", cmakelists, re.M))

# Never in the base: programs (D0, spec glibc-ports), Debian's Mesa (pulls libLLVM,
# ~100 MiB) and Debian's SDL2/SDL3 with their desktop chain (we build our own)
FORBIDDEN_PACKAGES = (
    "bash", "dash", "busybox", "coreutils", "util-linux", "findutils", "sed", "grep",
    "perl", "perl-base", "dpkg", "apt", "libc-bin", "debconf", "libgbm1",
)
FORBIDDEN_PACKAGE_PATTERNS = (
    r"python.*", r"libpython.*", r"libllvm.*", r"llvm.*", r"libclang.*",
    r"mesa-.*", r"libgl1-mesa-dri", r"libegl-mesa0", r"libglapi-mesa", r"libgles2-mesa.*",
    r"libglx-mesa0", r"libosmesa.*", r"libglvnd.*", r"libegl1", r"libgles2", r"libgl1",
    r"libglx0", r"libopengl0",
    r"libsdl2.*", r"libsdl3.*", r"libx11.*", r"libxcb.*", r"libwayland-.*", r"libpulse.*", r"libdbus.*",
    r"libsystemd.*", r"libdecor.*", r"libpipewire.*", r"libjack.*", r"libsndio.*",
)
# File names that must not be in the result, whatever brought them
FORBIDDEN_FILES = (r"libLLVM.*", r"libclang.*", r"libpython.*", r"python[0-9.]*",
                   r"bash", r"dash", r"sh", r"busybox", r"perl", r"ldconfig.*",
                   r"libX11.*", r"libxcb.*", r"libwayland-.*", r"libpulse.*",
                   r"libdbus-.*", r"libsystemd.*", r"libdecor-.*")
PROGRAM_DIRS = ("bin", "sbin", "usr/bin", "usr/sbin", "usr/libexec", "usr/games")

# What the base keeps of the extracted tree (relative to its root), besides the loader link
# usr/share/vulkan: the PanVK ICD file of the R36S's base (lume-gpu 4.19); port-run hands it to
# the loader with VK_DRIVER_FILES (without it the loader had no driver and GZDoom fell back to GL)
KEEP = ("lib/{triplet}", "usr/lib/{triplet}", "usr/share/drirc.d", "usr/share/alsa",
        "usr/share/vulkan")


class GlibcBaseError(RuntimeError):
    pass


def get_arch(debarch: str) -> Arch:
    try:
        return ARCHES[debarch]
    except KeyError:
        raise ValueError(f"unknown glibc base architecture {debarch!r}: use "
                         f"{', '.join(ARCHES)}") from None


# --- paths -----------------------------------------------------------------------------------

def arch_dir(cache_dir: Path, debarch: str) -> Path:
    """<cache>/glibc/<debarch>/"""
    return Path(cache_dir) / "glibc" / debarch


def base_squashfs_path(cache_dir: Path, debarch: str) -> Path:
    """<cache>/glibc/<debarch>/glibc-<debarch>.squashfs (the input of the `glibc` slot)."""
    get_arch(debarch)
    return arch_dir(cache_dir, debarch) / f"glibc-{debarch}.squashfs"


def variant_squashfs_path(cache_dir: Path, debarch: str, sdl: str) -> Path:
    """<cache>/glibc/<debarch>/glibc-<debarch>-<sdl>.squashfs: the copy of the last build of
    one SDL variant (copy it over base_squashfs_path to switch the slot input)."""
    get_arch(debarch)
    return arch_dir(cache_dir, debarch) / f"glibc-{debarch}-{check_sdl(sdl)}.squashfs"


def tools_dir(cache_dir: Path) -> Path:
    """<cache>/glibc/tools/: the bundled mesa_clc, vtn_bindgen2 and panfrost_compile."""
    return Path(cache_dir) / "glibc" / "tools"


def manifest_path(debarch: str, root: Path = MANIFEST_DIR) -> Path:
    return root / f"manifest-{debarch}.txt"


# --- Mesa ------------------------------------------------------------------------------------

@dataclass(frozen=True)
class MesaSource:
    version: str
    tarball: str
    sha512: str
    # (file name, sha512) of each patch of `aports/mesa`, in the APKBUILD source= order:
    # Alpine's patches, then the lume-gpu series (lume-gpu D2: the same tree as the images)
    patches: tuple[tuple[str, str], ...] = ()


def _sha512_of(text: str, name: str, apkbuild: Path) -> str:
    m = re.search(r"^([0-9a-f]{128})\s+" + re.escape(name) + r"$", text, re.M)
    if not m:
        raise GlibcBaseError(f"{apkbuild}: no sha512 for {name}")
    return m.group(1)


def mesa_source(apkbuild: Path = MESA_APKBUILD) -> MesaSource:
    """Version, tarball checksum and patch series of `aports/mesa`: the glibc base builds the
    same Mesa tree as the console images (psp-n64-portmaster D4, lume-gpu D2)."""
    text = apkbuild.read_text()
    m = re.search(r"^pkgver=(\S+)$", text, re.M)
    if not m:
        raise GlibcBaseError(f"{apkbuild}: no pkgver")
    version = m.group(1)
    tarball = f"mesa-{version}.tar.xz"
    sha512 = _sha512_of(text, tarball, apkbuild)
    m = re.search(r'^source="([^"]*)"', text, re.M)
    if not m:
        raise GlibcBaseError(f"{apkbuild}: no source")
    patches = []
    for entry in m.group(1).split():
        if "://" in entry:              # the release tarball
            continue
        if not entry.endswith(".patch"):
            raise GlibcBaseError(f"{apkbuild}: source {entry!r} is neither the tarball nor "
                                 "a patch")
        patches.append((entry, _sha512_of(text, entry, apkbuild)))
    return MesaSource(version, tarball, sha512, tuple(patches))


def patch_commands(mesa: MesaSource) -> str:
    """Shell that applies the patch series in order, in the unpacked Mesa tree (as abuild's
    default_prepare does: patch -p1)."""
    return "".join(f"patch -p1 -i {PATCHES_GUEST}/{name}\n" for name, _ in mesa.patches)


def check_patches(mesa: MesaSource, aport: Path = MESA_APORT) -> None:
    """Every patch of the series is in `aports/mesa` with the checksum of the APKBUILD."""
    for name, sha512 in mesa.patches:
        path = aport / name
        if not path.is_file():
            raise GlibcBaseError(f"{path} is missing (named in aports/mesa/APKBUILD)")
        if sha512_file(path) != sha512:
            raise GlibcBaseError(f"{path}: sha512 differs from aports/mesa/APKBUILD")


def mesa_options(arch: Arch) -> list[str]:
    """meson options of the target Mesa: one gallium driver, EGL/GBM/GLES, no glvnd, no LLVM."""
    opts = [
        "--prefix=/usr",
        f"--libdir=lib/{arch.triplet}",
        "--buildtype=release",
        "-Db_ndebug=true",
        "-Db_lto=false",
        f"-Dgallium-drivers={arch.gallium}",
        f"-Dvulkan-drivers={arch.vulkan}",
        "-Dplatforms=",
        "-Dglx=disabled",
        "-Degl=enabled",
        "-Dgbm=enabled",
        "-Dglvnd=disabled",            # Mesa's own libEGL.so.1/libGLESv2.so.2 (see PACKAGES)
        "-Dopengl=true",
        "-Dgles1=disabled",
        "-Dgles2=enabled",
        "-Dllvm=disabled",
        "-Dshared-llvm=disabled",
        "-Ddraw-use-llvm=false",
        "-Dgallium-rusticl=false",
        "-Dgallium-va=disabled",
        "-Dvideo-codecs=",
        "-Dlibunwind=disabled",
        "-Dlmsensors=disabled",
        "-Dvalgrind=disabled",
        "-Dallow-kcmp=enabled",
        "-Dexpat=enabled",
        "-Dxmlconfig=enabled",
        "-Dzstd=enabled",
        "-Dshader-cache=enabled",
        "-Dbuild-tests=false",
        "-Dtools=",
    ]
    if arch.gallium == "panfrost":
        # panfrost precompiles OpenCL shaders: use the stage 1 programs, not an LLVM here
        opts += ["-Dmesa-clc=system", "-Dprecomp-compiler=system"]
    return opts


def tools_options() -> list[str]:
    """meson options of the stage 1 build (host programs only, amd64, LLVM allowed)."""
    return [
        "--prefix=/usr",
        "--buildtype=release",
        "-Db_ndebug=true",
        "-Dgallium-drivers=panfrost",
        "-Dvulkan-drivers=",
        "-Dplatforms=",
        "-Dglx=disabled",
        "-Dllvm=enabled",
        "-Dshared-llvm=enabled",
        "-Ddraw-use-llvm=false",
        "-Dmesa-clc=enabled",
        "-Dinstall-mesa-clc=true",
        "-Dprecomp-compiler=enabled",
        "-Dinstall-precomp-compiler=true",
        "-Dmesa-clc-bundle-headers=enabled",
        "-Dstatic-libclc=all",
        "-Dgallium-rusticl=false",
        "-Dgallium-va=disabled",
        "-Dvideo-codecs=",
        "-Dbuild-tests=false",
    ]


TOOL_PROGRAMS = ("mesa_clc", "vtn_bindgen2", "panfrost_compile")


def cross_file(arch: Arch) -> str:
    """meson cross file for trixie's cross gcc and the target's multiarch pkg-config dirs."""
    t = arch.triplet
    return (
        "[binaries]\n"
        f"c = '{t}-gcc'\n"
        f"cpp = '{t}-g++'\n"
        f"ar = '{t}-ar'\n"
        f"strip = '{t}-strip'\n"
        # Mesa 26.1 calls find_program('nm') for the host; trixie-slim has no native
        # binutils (bookworm's image pulled them in), and the target's nm is the right one
        f"nm = '{t}-nm'\n"
        "pkg-config = 'pkg-config'\n"
        "\n"
        "[properties]\n"
        f"pkg_config_libdir = ['/usr/lib/{t}/pkgconfig', '/usr/share/pkgconfig']\n"
        "\n"
        "[host_machine]\n"
        "system = 'linux'\n"
        f"cpu_family = '{arch.cpu_family}'\n"
        f"cpu = '{arch.cpu}'\n"
        "endian = 'little'\n"
    )


def _cmake_cross_argv(arch: Arch, source: str, build: str,
                      options: tuple[str, ...]) -> list[str]:
    """cmake configure for the target (cross gcc, multiarch libdir, our Mesa)."""
    t = arch.triplet
    return [
        "cmake", "-S", source, "-B", build, "-G", "Ninja",
        "-DCMAKE_BUILD_TYPE=Release",
        "-DCMAKE_SYSTEM_NAME=Linux",
        f"-DCMAKE_SYSTEM_PROCESSOR={arch.cpu_family}",
        f"-DCMAKE_C_COMPILER={t}-gcc",
        f"-DCMAKE_CXX_COMPILER={t}-g++",
        f"-DCMAKE_LIBRARY_ARCHITECTURE={t}",
        "-DCMAKE_INSTALL_PREFIX=/usr",
        f"-DCMAKE_INSTALL_LIBDIR=lib/{t}",
        *options,
    ]


def sdl2_cmake_argv(arch: Arch, source: str, build: str) -> list[str]:
    """cmake configure of SDL2 for the target (the `sdl2` variant)."""
    return _cmake_cross_argv(arch, source, build, sdl2_options(arch))


def sdl3_cmake_argv(arch: Arch, source: str, build: str) -> list[str]:
    """cmake configure of SDL3 for the target (the `sdl3` variant)."""
    return _cmake_cross_argv(arch, source, build, sdl3_options(arch))


def sdl2_compat_cmake_argv(arch: Arch, source: str, build: str) -> list[str]:
    """cmake configure of sdl2-compat for the target, against the headers of our SDL3."""
    return _cmake_cross_argv(arch, source, build, SDL2_COMPAT_OPTIONS)


def sdl_cmake_options(arch: Arch, sdl: str = DEFAULT_SDL) -> dict[str, tuple[str, ...]]:
    """The cmake options of each library of a variant, by manifest key."""
    if check_sdl(sdl) == "sdl3":
        return {"sdl3": sdl3_options(arch), "sdl2_compat": SDL2_COMPAT_OPTIONS}
    return {"sdl2": sdl2_options(arch)}


def sdl_script(arch: Arch, jobs: int, sdl: str = DEFAULT_SDL) -> str:
    """Shell of stage 2 that builds the SDL of a variant into SDL_DESTDIR (after Mesa, which
    is installed in the container: the SDL builds against our gbm.pc and EGL)."""
    argv = {"sdl2": sdl2_cmake_argv, "sdl3": sdl3_cmake_argv,
            "sdl2_compat": sdl2_compat_cmake_argv}
    out = ""
    for rel in sdl_releases(sdl):
        src = f"/work/build/{rel.srcdir}"
        out += (f"tar -xzf /src/{rel.tarball} -C /work/build\n"
                + "".join(f"patch -p1 -d {src} -i {SDL_PATCHES_GUEST}/{rel.name}/{name}\n"
                          for name, _ in SDL_PATCHES.get(rel.name, ()))
                + _q(argv[rel.name](arch, src, f"{src}/_build")) + "\n"
                + f"ninja -C {src}/_build -j {jobs}\n"
                + f"DESTDIR={SDL_DESTDIR} cmake --install {src}/_build --strip\n")
    return out


# --- apt and mmdebstrap ----------------------------------------------------------------------

def apt_setup(suite: str, components: str = "main", backports: bool = False) -> str:
    """Shell that points apt at the snapshot only and moves every package to its version."""
    lines = [f"deb [check-valid-until=no] {SNAPSHOT_URL} {suite} {components}"]
    if backports:
        lines.append(f"deb [check-valid-until=no] {SNAPSHOT_URL} {suite}-backports "
                     f"{components}")
    sources = "\\n".join(lines)
    return (
        "rm -f /etc/apt/sources.list.d/*\n"
        f"printf '{sources}\\n' > /etc/apt/sources.list\n"
        "printf 'Acquire::Check-Valid-Until \"false\";\\n"
        "APT::Install-Recommends \"false\";\\nAPT::Install-Suggests \"false\";\\n'"
        " > /etc/apt/apt.conf.d/90lume\n"
        # pin 1001: the image may be newer than the snapshot; everything goes to the snapshot
        f"printf 'Package: *\\nPin: release n={suite}\\nPin-Priority: 1001\\n'"
        " > /etc/apt/preferences.d/90lume\n"
        "apt-get update\n"
        "apt-get -y --allow-downgrades dist-upgrade\n"
    )


def build_packages(arch: Arch) -> list[str]:
    """Packages of the stage 2 container: cross gcc, target -dev libraries, mmdebstrap.
    (trixie's meson, 1.7, is new enough for Mesa 26, which needs 1.4: no backports.)"""
    a = arch.debarch
    return [
        f"crossbuild-essential-{a}", "pkgconf", "meson", "ninja-build", "bison", "flex",
        "patch", "python3-mako", "python3-yaml", "python3-packaging", "xz-utils", "mmdebstrap",
        f"libdrm-dev:{a}", f"libexpat1-dev:{a}", f"zlib1g-dev:{a}", f"libzstd-dev:{a}",
        "cmake", f"libasound2-dev:{a}", f"libudev-dev:{a}",
    ]


def tools_packages() -> list[str]:
    v = TOOLS_LLVM
    return [
        "build-essential", "pkgconf", "meson", "ninja-build", "bison", "flex", "patch",
        "python3-mako", "python3-yaml", "python3-packaging", "xz-utils",
        f"llvm-{v}-dev", f"libclang-{v}-dev", f"libclang-cpp{v}-dev", f"libclc-{v}-dev",
        # the SPIR-V libraries Mesa bundles (/usr/lib/clc/spirv*-mesa3d-.spv) are in libclc-N,
        # not in its -dev (the first arm64 build stopped there, 2026-12-02)
        f"libclc-{v}",
        f"libllvmspirvlib-{v}-dev", "spirv-tools", "libdrm-dev", "libexpat1-dev",
        "zlib1g-dev", "libzstd-dev",
    ]


def mmdebstrap_argv(arch: Arch, target: str) -> list[str]:
    """Library-only extraction: no essential set, no maintainer scripts (see module doc)."""
    return [
        "mmdebstrap",
        "--variant=extract",
        f"--architectures={arch.debarch}",
        "--include=" + ",".join(packages(arch)),
        "--aptopt=Acquire::Check-Valid-Until \"false\"",
        "--aptopt=APT::Install-Recommends \"false\"",
        # keep the .deb files: the package list comes from them (download/empty alone is not
        # enough, the final cleanup still empties var/cache/apt/archives; seen 2026-12-02)
        "--skip=download/empty",
        "--skip=cleanup/apt/cache",
        SUITE,
        target,
        f"deb [check-valid-until=no] {SNAPSHOT_URL} {SUITE} main",
    ]


def ldconfig_argv(arch: Arch, ldconfig: str, stage: str) -> list[str]:
    """The target's static ldconfig (qemu-user) in a root where the base sits at MOUNT_POINT:
    the cache names the libraries by their mounted paths."""
    return [ldconfig, "-X", "-r", stage, "-f", "/etc/ld.so.conf",
            "-C", f"{MOUNT_POINT}/etc/ld.so.cache"]


LDCONFIG_GUEST = "/work/libc-bin/x/usr/sbin/ldconfig"   # from the target's libc-bin .deb


def ld_so_conf(arch: Arch) -> str:
    # merged /usr: every library of the base is in usr/lib/<triplet> (see base_script)
    return f"{MOUNT_POINT}/usr/lib/{arch.triplet}\n"


# --- container scripts -----------------------------------------------------------------------

def _q(argv: list[str]) -> str:
    return " ".join(shlex.quote(a) for a in argv)


def tools_script(mesa: MesaSource, jobs: int) -> str:
    """Stage 1 (Debian 13, amd64): build and bundle mesa_clc, vtn_bindgen2, panfrost_compile.

    Volumes: /src (distfiles, read only use), /patches (aports/mesa, read only use), /tools
    (output: bin/ wrappers, libexec/, lib/). The programs come from the patched tree: a
    lume-gpu patch to the Bifrost compiler changes the shaders panfrost_compile precompiles.
    """
    progs = " ".join(TOOL_PROGRAMS)
    return (
        apt_setup(TOOLS_SUITE)
        + "apt-get -y install " + " ".join(tools_packages()) + "\n"
        + "rm -rf /build /inst\nmkdir -p /build /inst\n"
        + f"tar -xJf /src/{mesa.tarball} -C /build\n"
        + f"cd /build/mesa-{mesa.version}\n"
        + patch_commands(mesa)
        + "meson setup _build " + _q(tools_options()) + "\n"
        + f"ninja -C _build -j {jobs}\n"
        + "DESTDIR=/inst meson install -C _build --no-rebuild\n"
        + "rm -rf /tools/bin /tools/libexec /tools/lib\n"
        + "mkdir -p /tools/bin /tools/libexec /tools/lib\n"
        + f"for p in {progs}; do\n"
        + "  cp /inst/usr/bin/$p /tools/libexec/$p\n"
        # the library closure and the loader, so stage 2 runs them whatever its own libraries
        + "  ldd /tools/libexec/$p | awk '/=> \\// {print $3} /^\\t\\/.*ld-linux/ {print $1}'"
        + " | while read -r l; do cp -L \"$l\" /tools/lib/; done\n"
        + "  printf '#!/bin/sh\\nd=$(dirname \"$0\")/..\\n"
        + "exec \"$d/lib/ld-linux-x86-64.so.2\" --library-path \"$d/lib\" "
        + "\"$d/libexec/%s\" \"$@\"\\n' \"$p\" > /tools/bin/$p\n"
        + "  chmod 755 /tools/bin/$p\n"
        + "done\n"
    )


def base_script(arch: Arch, mesa: MesaSource, jobs: int, sdl: str = DEFAULT_SDL) -> str:
    """Stage 2 (Debian 13, amd64): Mesa and SDL (SDL3 and sdl2-compat, or SDL2) cross builds,
    library extraction, ld.so.cache.

    Volumes: /src (distfiles), /patches (aports/mesa), /work (cache/glibc/<debarch>/work),
    /tools (stage 1, arm64). Mesa is the tarball of aports/mesa with its patch series, in
    order (the same tree as the console images).
    Output: /work/stage/opt/lume-glibc/ (the base tree) and /work/packages.tsv.
    """
    a, t = arch.debarch, arch.triplet
    base = f"/work/stage{MOUNT_POINT}"
    keep = " ".join(k.format(triplet=t) for k in KEEP)
    path_tools = "export PATH=/tools/bin:$PATH\n" if arch.gallium == "panfrost" else ""
    return (
        f"dpkg --add-architecture {a}\n"
        + apt_setup(SUITE)
        + "apt-get -y install " + " ".join(build_packages(arch)) + "\n"
        + path_tools
        + f"export PKG_CONFIG_LIBDIR=/usr/lib/{t}/pkgconfig:/usr/share/pkgconfig\n"
        # 1. Mesa for the target, against trixie's glibc
        # (/work/sdl2: the SDL folder of the bases before sdl3-runtime)
        + f"rm -rf /work/build /work/mesa /work/sdl2 {SDL_DESTDIR} /work/root /work/stage "
        + "/work/packages.tsv\n"
        + f"mkdir -p /work/build /work/mesa {SDL_DESTDIR} /work/stage\n"
        + f"tar -xJf /src/{mesa.tarball} -C /work/build\n"
        + "cat > /work/cross.ini <<'EOF'\n" + cross_file(arch) + "EOF\n"
        + f"cd /work/build/mesa-{mesa.version}\n"
        + patch_commands(mesa)
        + "meson setup _build --cross-file /work/cross.ini " + _q(mesa_options(arch)) + "\n"
        + f"ninja -C _build -j {jobs}\n"
        + "DESTDIR=/work/mesa meson install -C _build --no-rebuild --strip\n"
        # also into this throwaway container: the SDL builds against our gbm.pc and EGL
        + "meson install -C _build --no-rebuild\n"
        # 2. the SDL for the target (KMSDRM, GLES via EGL, ALSA, udev; no desktop chain)
        + sdl_script(arch, jobs, sdl)
        + "cd /work\n"
        # 3. the Debian libraries (extract variant: no essential set, no scripts)
        + _q(mmdebstrap_argv(arch, "/work/root")) + "\n"
        + "for d in /work/root/var/cache/apt/archives/*.deb; do\n"
        + "  printf '%s\\t%s\\t%s\\t%s\\n' \"$(dpkg-deb -f \"$d\" Package)\" "
        + "\"$(dpkg-deb -f \"$d\" Version)\" \"$(dpkg-deb -f \"$d\" Architecture)\" "
        + "\"$(sha256sum \"$d\" | cut -d' ' -f1)\"\n"
        + "done | LC_ALL=C sort > /work/packages.tsv\n"
        # 4. our Mesa and SDL over it, only the library folders kept
        + "cp -a /work/mesa/. /work/root/\n"
        + f"cp -a {SDL_DESTDIR}/. /work/root/\n"
        + f"mkdir -p {base}\n"
        + f"for k in {keep}; do\n"
        + "  if [ -e \"/work/root/$k\" ]; then\n"
        + f"    mkdir -p \"{base}/$(dirname \"$k\")\"\n"
        + f"    cp -a \"/work/root/$k\" \"{base}/$k\"\n"
        + "  fi\n"
        + "done\n"
        # merged /usr, the layout lume-glibc binds (BASE_LIBDIR = usr/lib/<triplet>): trixie's
        # packages already ship there (DEP17; libc6 has usr/lib/<triplet>/<loader>); a package
        # that still ships lib/<triplet> is merged here (bookworm's libc6 did)
        + f"if [ -d {base}/lib/{t} ]; then\n"
        + f"  mkdir -p {base}/usr/lib/{t}\n"
        + f"  cp -a {base}/lib/{t}/. {base}/usr/lib/{t}/\n"
        + f"  rm -rf {base}/lib\n"
        + "fi\n"
        + f"rm -rf {base}/usr/lib/{t}/pkgconfig {base}/usr/lib/{t}/cmake\n"
        + f"find {base} -name '*.a' -delete\n"
        + f"find {base} -name '*.la' -delete\n"
        # absolute links would leave the mount: make them relative inside the base
        + f"find {base} -type l | while read -r l; do\n"
        + "  d=$(readlink \"$l\")\n"
        # (a link into /lib/... now lands in usr/lib/..., the merged folder)
        + "  case \"$d\" in /lib/*) d=\"/usr$d\" ;; esac\n"
        + "  case \"$d\" in /*) ln -sfn \"$(realpath -sm --relative-to=\"$(dirname \"$l\")\" "
        + f"\"{base}$d\")\" \"$l\" ;; esac\n"
        + "done\n"
        # the loader at the root of the base, for the helper's bind mount (D6)
        + f"ln -sfn usr/lib/{t}/{arch.loader} {base}/{arch.loader}\n"
        # 5. ld.so.cache with the mounted paths, by the target's static ldconfig
        + "rm -rf /work/libc-bin\nmkdir -p /work/libc-bin\n"
        + f"cd /work/libc-bin\napt-get download libc-bin:{a}\n"
        + "dpkg-deb -x libc-bin_*.deb /work/libc-bin/x\ncd /work\n"
        + "mkdir -p /work/stage/etc\n"
        + "printf '" + ld_so_conf(arch).replace("\n", "\\n") + "' > /work/stage/etc/ld.so.conf\n"
        + f"mkdir -p {base}/etc\n"
        # (trixie's libc-bin: usr/sbin/ldconfig, static; bookworm's was sbin/ldconfig)
        + _q(ldconfig_argv(arch, LDCONFIG_GUEST, "/work/stage")) + "\n"
    )


SQUASH_OPTIONS_EXTRA = "-all-root -no-xattrs"


def squash_options() -> str:
    from lume_tool.rootfs import SQUASHFS_OPTIONS

    return f"{SQUASHFS_OPTIONS} {SQUASH_OPTIONS_EXTRA}"


def squash_script(debarch: str, jobs: int) -> str:
    """Stage 4 (Alpine builder): the base tree into a reproducible squashfs.

    Volume: /glibc (cache/glibc/<debarch>). Directory input: mksquashfs sorts the entries.
    """
    return (
        f"rm -f /glibc/glibc-{debarch}.squashfs\n"
        f"mksquashfs /glibc/work/stage{MOUNT_POINT} /glibc/glibc-{debarch}.squashfs "
        f"{squash_options()} -processors {jobs}\n"
    )


# --- host checks, VERSION and manifest -------------------------------------------------------

@dataclass(frozen=True)
class Package:
    name: str
    version: str
    arch: str
    sha256: str


def parse_packages(text: str) -> list[Package]:
    out = []
    for line in text.splitlines():
        if not line.strip():
            continue
        parts = line.split("\t")
        if len(parts) != 4:
            raise GlibcBaseError(f"bad package line: {line!r}")
        out.append(Package(*parts))
    return sorted(out, key=lambda p: p.name)


def forbidden_package(name: str) -> bool:
    return name in FORBIDDEN_PACKAGES or any(
        re.fullmatch(p, name) for p in FORBIDDEN_PACKAGE_PATTERNS)


def check_packages(pkgs: list[Package], arch: Arch | None = None) -> None:
    names = {p.name for p in pkgs}
    bad = sorted(n for n in names if forbidden_package(n))
    if bad:
        raise GlibcBaseError("forbidden packages in the glibc base: " + ", ".join(bad))
    missing = sorted(set(packages(arch) if arch else PACKAGES) - names)
    if missing:
        raise GlibcBaseError("packages missing from the glibc base: " + ", ".join(missing))


def glibc_version(packages: list[Package]) -> str:
    """Upstream glibc version of the libc6 package (`2.36-9+deb12u13` -> `2.36`)."""
    for p in packages:
        if p.name == "libc6":
            upstream = p.version.split(":", 1)[-1].split("-", 1)[0]
            if not re.fullmatch(r"\d+\.\d+(\.\d+)?", upstream):
                raise GlibcBaseError(f"libc6 version {p.version!r} not understood")
            if tuple(int(x) for x in upstream.split(".")[:2]) < GLIBC_MIN:
                raise GlibcBaseError(f"glibc {upstream} older than "
                                     f"{'.'.join(map(str, GLIBC_MIN))}")
            return upstream
    raise GlibcBaseError("libc6 is not in the glibc base")


def write_version(base: Path, version: str) -> Path:
    """`VERSION` at the root of the base (read by port-run for CFW_GLIBC, D7)."""
    path = base / "VERSION"
    path.write_text(version + "\n")
    return path


def required_files(arch: Arch, mesa_version: str, sdl: str = DEFAULT_SDL) -> list[str]:
    t = arch.triplet
    return [
        arch.loader,
        f"usr/lib/{t}/libc.so.6",
        f"usr/lib/{t}/{arch.loader}",   # where lume-glibc links the loader from (BASE_LOADER)
        f"usr/lib/{t}/libstdc++.so.6",
        *(f"usr/lib/{t}/{so}" for so in sdl_sonames(sdl)),
        f"usr/lib/{t}/libasound.so.2",
        f"usr/lib/{t}/libdrm.so.2",
        f"usr/lib/{t}/libEGL.so.1",
        f"usr/lib/{t}/libGLESv2.so.2",
        f"usr/lib/{t}/libgbm.so.1",
        f"usr/lib/{t}/libgallium-{mesa_version}.so",
        "etc/ld.so.cache",
    ] + ([f"usr/lib/{t}/libvulkan.so.1", f"usr/lib/{t}/libvulkan_{arch.vulkan}.so",
          # the ICD port-run names (GLIBC_VK_ICD); its library path is the one above
          f"usr/share/vulkan/icd.d/{arch.vulkan}_icd.{arch.cpu}.json"] if arch.vulkan else [])


def check_tree(base: Path, arch: Arch, mesa_version: str, sdl: str = DEFAULT_SDL) -> None:
    """The base holds the files the ports need and no program (D0, spec glibc-ports)."""
    problems = []
    for rel in required_files(arch, mesa_version, sdl):
        if not (base / rel).exists():          # a link must resolve inside the base too
            problems.append(f"missing {rel}")
    for d in PROGRAM_DIRS:
        if (base / d).exists():
            problems.append(f"program folder {d}")
    # merged /usr: lume-glibc links /lib/<triplet> to usr/lib/<triplet>, a lib/ here is lost
    if (base / "lib").exists():
        problems.append("lib/ outside usr/lib (the base must be merged /usr)")
    for path in sorted(base.rglob("*")):
        if any(re.fullmatch(p, path.name) for p in FORBIDDEN_FILES):
            problems.append(f"forbidden file {path.relative_to(base)}")
        if path.is_symlink() and not path.exists():
            problems.append(f"dangling link {path.relative_to(base)}")
    if problems:
        raise GlibcBaseError("glibc base check failed: " + "; ".join(problems))


def check_ld_cache(base: Path, arch: Arch, sdl: str = DEFAULT_SDL) -> None:
    """The base's ld.so.cache names each SDL library at its mounted path: sdl2-compat finds
    libSDL3.so.0 by dlopen, through the cache (the base sets no rpath)."""
    cache = base / "etc/ld.so.cache"
    data = cache.read_bytes() if cache.is_file() else b""
    missing = [so for so in sdl_sonames(sdl)
               if f"{MOUNT_POINT}/usr/lib/{arch.triplet}/{so}\0".encode() not in data]
    if missing:
        raise GlibcBaseError(f"{cache}: no entry for " + ", ".join(missing))


def sha256_file(path: Path) -> str:
    h = hashlib.sha256()
    with path.open("rb") as f:
        for chunk in iter(lambda: f.read(1 << 20), b""):
            h.update(chunk)
    return h.hexdigest()


def manifest_text(arch: Arch, mesa: MesaSource, glibc: str, packages: list[Package],
                  squashfs_sha256: str, size: int, sdl: str = DEFAULT_SDL) -> str:
    """The manifest; the SDL part names the variant, then per library
    `<key>=<version> sha512=<tarball sum>` and `<key>_options=<cmake options>`."""
    options = sdl_cmake_options(arch, sdl)
    sdl_lines = [f"sdl={sdl}"]
    for rel in sdl_releases(sdl):
        sdl_lines += [f"{rel.name}={rel.version} sha512={rel.sha512}",
                      f"{rel.name}_options={' '.join(options[rel.name])}"]
        if SDL_PATCHES.get(rel.name):
            sdl_lines.append(f"{rel.name}_patches="
                             + " ".join(name for name, _ in SDL_PATCHES[rel.name]))
    lines = [
        f"# glibc base of the PortMaster ports, {arch.debarch} ({arch.console})",
        "# generated by `lume build-glibc`; reviewed in git (psp-n64-portmaster D4)",
        f"snapshot={SNAPSHOT}",
        f"suite={SUITE}",
        f"glibc={glibc}",
        f"mesa={mesa.version} gallium={arch.gallium},kmsro"
        + (f" vulkan={arch.vulkan}" if arch.vulkan else "") + " llvm=no",
        "mesa_patches=" + " ".join(name for name, _ in mesa.patches),
        *sdl_lines,
        f"squashfs=glibc-{arch.debarch}.squashfs",
        f"size={size}",
        f"sha256={squashfs_sha256}",
        "",
        "# package=version arch sha256(.deb)",
    ]
    lines += [f"{p.name}={p.version} {p.arch} {p.sha256}" for p in packages]
    return "\n".join(lines) + "\n"


# --- the build -------------------------------------------------------------------------------

def sha512_file(path: Path) -> str:
    h = hashlib.sha512()
    with path.open("rb") as f:
        for chunk in iter(lambda: f.read(1 << 20), b""):
            h.update(chunk)
    return h.hexdigest()


def _distfile(cache: Path, mesa: MesaSource) -> Path:
    path = cache / "distfiles" / mesa.tarball
    if not path.is_file():
        raise GlibcBaseError(f"{path} is missing: fetch it with `lume pkg <target> mesa "
                             "--checksum` or copy the Mesa release tarball there")
    if sha512_file(path) != mesa.sha512:
        raise GlibcBaseError(f"{path}: sha512 differs from aports/mesa/APKBUILD")
    return path


def _sdl_distfile(distfiles: Path, rel: SdlRelease) -> Path:
    """A pinned SDL release tarball in the distfiles, downloaded when missing."""
    import urllib.request

    path = distfiles / rel.tarball
    if not path.is_file():
        print(f"+ download {rel.url}", flush=True)
        part = path.with_suffix(".part")
        with urllib.request.urlopen(rel.url, timeout=120) as r, part.open("wb") as f:
            while chunk := r.read(1 << 20):
                f.write(chunk)
        part.replace(path)
    if sha512_file(path) != rel.sha512:
        raise GlibcBaseError(f"{path}: sha512 differs from the one pinned in glibc_base "
                             f"({rel.name})")
    return path


# --- the versions of the image (Alpine index) ------------------------------------------------

def read_apkindex_versions(archive: Path) -> tuple[str, dict[str, str]]:
    """(DESCRIPTION, {package: version}) of an APKINDEX.tar.gz (signature and index are
    concatenated gzip streams; DESCRIPTION is the repository's `v3.25.1-...`)."""
    import gzip
    import io
    import tarfile

    raw = gzip.decompress(archive.read_bytes())
    description, index = "", ""
    with tarfile.open(fileobj=io.BytesIO(raw)) as tar:
        for m in tar.getmembers():
            f = tar.extractfile(m) if m.isfile() else None
            if f is None:
                continue
            if m.name == "DESCRIPTION":
                description = f.read().decode("utf-8", "replace").strip()
            elif m.name == "APKINDEX":
                index = f.read().decode("utf-8", "replace")
    versions: dict[str, str] = {}
    for record in index.split("\n\n"):
        fields = dict((line[0], line[2:]) for line in record.splitlines()
                      if len(line) > 2 and line[1] == ":")
        if "P" in fields and "V" in fields:
            versions[fields["P"]] = fields["V"]
    return description, versions


def cached_alpine_indexes(cache: Path) -> list[Path]:
    """The Alpine APKINDEX files the builds left in the cache (the cross sysroots of
    lume_cross: <cache>/lume-cross/<arch>/{sysroot/var/cache/apk,apk-cache})."""
    root = Path(cache) / "lume-cross"
    return sorted([*root.glob("*/sysroot/var/cache/apk/APKINDEX.*.tar.gz"),
                   *root.glob("*/apk-cache/APKINDEX.*.tar.gz")])


def alpine_sdl_versions(indexes: list[Path], alpine_version: str | None = None
                        ) -> dict[str, set[str]]:
    """Upstream versions (`-rN` dropped) of the image's SDL packages in the indexes of the
    Alpine release the image is built from: {alpine package: {versions}}."""
    if alpine_version is None:
        from lume_tool.container import ALPINE_VERSION as alpine_version
    names = {rel.alpine for rel in (SDL3, SDL2_COMPAT)}
    out: dict[str, set[str]] = {}
    for path in indexes:
        description, versions = read_apkindex_versions(path)
        if not description.startswith(f"v{alpine_version}."):
            continue
        for name in names & versions.keys():
            out.setdefault(name, set()).add(re.sub(r"-r\d+$", "", versions[name]))
    return out


def check_alpine_versions(found: dict[str, set[str]]) -> None:
    """The `sdl3` base has the SDL3 and sdl2-compat of the image (sdl3-runtime D2, D8)."""
    for rel in (SDL3, SDL2_COMPAT):
        other = found.get(rel.alpine, set()) - {rel.version}
        if other:
            raise GlibcBaseError(
                f"the image's Alpine has {rel.alpine} {', '.join(sorted(other))}, the glibc "
                f"base pins {rel.version}: update glibc_base.{rel.name.upper()}")


def build_glibc_base(debarch: str, cache: Path | None = None,
                     manifest_root: Path = MANIFEST_DIR, sdl: str = DEFAULT_SDL) -> Path:
    """Build `glibc-<debarch>.squashfs` and its manifest; returns the squashfs path.

    `sdl`: "sdl3" (SDL3 and sdl2-compat, the default) or "sdl2" (the base before sdl3-runtime,
    for the A/B and the way back)."""
    import shutil

    from lume_tool import jobs
    from lume_tool.container import Container, ensure_builder
    from lume_tool.paths import cache_dir, ensure_dir
    from lume_tool.targets import TARGETS

    arch = get_arch(debarch)
    check_sdl(sdl)
    cache = Path(cache) if cache is not None else cache_dir()
    if sdl == "sdl3":
        found = alpine_sdl_versions(cached_alpine_indexes(cache))
        check_alpine_versions(found)
        if not found:
            print("warning: no cached Alpine index with sdl3/sdl2-compat; the versions are "
                  "not compared with the image's", flush=True)
    mesa = mesa_source()
    distfile = _distfile(cache, mesa)
    check_patches(mesa)
    check_sdl_patches(sdl)
    for rel in sdl_releases(sdl):
        _sdl_distfile(distfile.parent, rel)
    n = jobs.jobs()
    work = ensure_dir(arch_dir(cache, debarch) / "work")
    volumes = {distfile.parent: "/src", MESA_APORT: PATCHES_GUEST, work: "/work",
               SDL_PATCH_DIR: SDL_PATCHES_GUEST}

    if arch.gallium == "panfrost":
        tools = ensure_dir(tools_dir(cache))
        Container(image=TOOLS_IMAGE, platform="linux/amd64",
                  volumes={distfile.parent: "/src", MESA_APORT: PATCHES_GUEST,
                           tools: "/tools"}).sh(
            tools_script(mesa, n))
        volumes[tools] = "/tools"

    Container(image=BASE_IMAGE, platform="linux/amd64", volumes=volumes).sh(
        base_script(arch, mesa, n, sdl))

    base = work / "stage" / MOUNT_POINT.lstrip("/")
    packages = parse_packages((work / "packages.tsv").read_text())
    check_packages(packages, arch)
    glibc = glibc_version(packages)
    write_version(base, glibc)
    check_tree(base, arch, mesa.version, sdl)
    check_ld_cache(base, arch, sdl)

    # mksquashfs does not depend on the target arch: the x86_64 builder, like the slots
    Container(image=ensure_builder(TARGETS["vm"]),
              volumes={arch_dir(cache, debarch): "/glibc"}).sh(squash_script(debarch, n))

    out = base_squashfs_path(cache, debarch)
    # the variant's copy, to put it back as the slot input in an A/B without a build (5.3)
    shutil.copy2(out, variant_squashfs_path(cache, debarch, sdl))
    manifest = manifest_path(debarch, manifest_root)
    manifest.parent.mkdir(parents=True, exist_ok=True)
    manifest.write_text(manifest_text(arch, mesa, glibc, packages, sha256_file(out),
                                      out.stat().st_size, sdl))
    print(f"glibc base {debarch} ({sdl}): {out} ({out.stat().st_size} bytes), glibc {glibc}, "
          f"manifest {manifest}", flush=True)
    return out
