"""The glibc base of the PortMaster ports (psp-n64-portmaster, design D0 and D4).

One read-only squashfs per console architecture (`armhf` on the GA36, `arm64` on the R36S)
with libraries only: Debian 12 (bookworm, glibc 2.36) pinned by a snapshot.debian.org date,
plus Mesa compiled here from the tarball and the patch series of `aports/mesa` (the same tree
as the console images, lume-gpu D2), with only the console's
gallium driver (`lima` or `panfrost`, `kmsro` comes with them) and without LLVM. The helper
`lume-glibc` (D6) mounts it at `/opt/lume-glibc` while a glibc port runs; nothing else uses it.

Stages (each one a podman container, all on linux/amd64; the target binaries are never run
except the static `ldconfig`, through qemu-user binfmt):

1. tools (arm64 only): Debian 13 builds the host programs Mesa needs to precompile the
   panfrost OpenCL shaders (`mesa_clc`, `vtn_bindgen2`, `panfrost_compile`). They link LLVM,
   but only at build time; they are bundled with their library closure and their own
   loader, so they run inside the bookworm container of stage 2. `lima` needs none of them.
2. base (bookworm): cross-compiles Mesa, then SDL2 against it (KMSDRM, GLES through EGL,
   ALSA, udev; no X11, wayland or pulse: Debian's libsdl2 would drag the whole desktop
   chain), against bookworm's glibc and libraries; extracts the runtime libraries with
   `mmdebstrap --variant=extract`; overlays Mesa and SDL2; keeps only the
   library folders; generates `etc/ld.so.cache` for the folders as mounted at
   `/opt/lume-glibc`; lists the packages used.
3. host (Python): checks the tree (no shell, Python nor LLVM; the files the ports need),
   writes `VERSION` with the glibc version.
4. squash (the Alpine x86_64 builder): mksquashfs with fixed times and owners, zstd.
5. host: the manifest (snapshot, Mesa, packages, sha256 of the squashfs), versioned in
   `rootfs/glibc/manifest-<debarch>.txt`.

How dpkg's essential set is avoided: `--variant=extract` installs nothing by default (not
even the `Essential: yes` packages: no shell, coreutils, perl or dpkg) and only unpacks the
packages given with `--include` and their dependencies, without running maintainer scripts.
The tree is then cut down to the library folders, and the result is checked again for any
program (bin/sbin folders, interpreters, `libLLVM`).
"""

from __future__ import annotations

import hashlib
import re
import shlex
from dataclasses import dataclass
from pathlib import Path

from lume_tool.paths import REPO_ROOT

# --- pinned inputs ---------------------------------------------------------------------------

# The archive as it was right after the last bookworm point release (12.15, 2026-07-11).
SNAPSHOT = "20260712T000000Z"
SNAPSHOT_URL = "http://snapshot.debian.org/archive/debian/" + SNAPSHOT
SUITE = "bookworm"
TOOLS_SUITE = "trixie"            # stage 1 only: LLVM, libclc and SPIRV-Tools for mesa_clc
TOOLS_LLVM = "19"
# The images only provide apt; every package is downgraded/upgraded to the snapshot (pin 1001)
BASE_IMAGE = "docker.io/library/debian:bookworm-slim"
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
    # Debian's loader (libvulkan1, which needs only libc6) and SDL2 with Vulkan on KMSDRM
    "arm64": Arch("arm64", "aarch64-linux-gnu", "aarch64", "aarch64", "panfrost",
                  "ld-linux-aarch64.so.1", "r36s", vulkan="panfrost"),
}

# Runtime libraries asked for (their Depends come along). SDL2 and Mesa are ours, so
# Debian's libsdl2-2.0-0 (X11, wayland, pulse, dbus, systemd) and libgbm1 never come in.
PACKAGES = (
    "libc6",
    "libstdc++6",
    "libasound2",          # our SDL2 dlopens libasound.so.2
    "libudev1",            # our SDL2 dlopens libudev.so.1 (evdev input discovery)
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
    "libglib2.0-0",
)
VULKAN_PACKAGES = ("libvulkan1",)   # the Vulkan loader of the ports (Arch.vulkan)


def packages(arch: Arch) -> tuple[str, ...]:
    """The Debian packages of one base: the Vulkan loader only where the base has a driver."""
    return PACKAGES + (VULKAN_PACKAGES if arch.vulkan else ())

# SDL2 built here, the way dArkOS does (rk3326_core_builds scripts/sdl2.sh): KMSDRM, GLES
# through EGL, ALSA; no X11, wayland, pulse, desktop GL or Vulkan.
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


def sdl2_options(arch: Arch) -> tuple[str, ...]:
    """SDL2_OPTIONS of one base: Vulkan on (KMSDRM through VK_KHR_display, the loader
    dlopened) where the base has a Vulkan driver."""
    if not arch.vulkan:
        return SDL2_OPTIONS
    return tuple("-DSDL_VULKAN=ON" if o == "-DSDL_VULKAN=OFF" else o for o in SDL2_OPTIONS)

# Never in the base: programs (D0, spec glibc-ports), Debian's Mesa (pulls libLLVM,
# ~100 MiB) and Debian's SDL2 with its desktop chain (we build our own)
FORBIDDEN_PACKAGES = (
    "bash", "dash", "busybox", "coreutils", "util-linux", "findutils", "sed", "grep",
    "perl", "perl-base", "dpkg", "apt", "libc-bin", "debconf", "libgbm1",
)
FORBIDDEN_PACKAGE_PATTERNS = (
    r"python.*", r"libpython.*", r"libllvm.*", r"llvm.*", r"libclang.*",
    r"mesa-.*", r"libgl1-mesa-dri", r"libegl-mesa0", r"libglapi-mesa", r"libgles2-mesa.*",
    r"libglx-mesa0", r"libosmesa.*", r"libglvnd.*", r"libegl1", r"libgles2", r"libgl1",
    r"libglx0", r"libopengl0",
    r"libsdl2.*", r"libx11.*", r"libxcb.*", r"libwayland-.*", r"libpulse.*", r"libdbus.*",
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
    """meson cross file for bookworm's cross gcc and the target's multiarch pkg-config dirs."""
    t = arch.triplet
    return (
        "[binaries]\n"
        f"c = '{t}-gcc'\n"
        f"cpp = '{t}-g++'\n"
        f"ar = '{t}-ar'\n"
        f"strip = '{t}-strip'\n"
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


def sdl2_cmake_argv(arch: Arch, source: str, build: str) -> list[str]:
    """cmake configure of SDL2 for the target (cross gcc, multiarch libdir, our Mesa)."""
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
        *sdl2_options(arch),
    ]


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
    """Packages of the stage 2 container: cross gcc, target -dev libraries, mmdebstrap."""
    a = arch.debarch
    return [
        f"crossbuild-essential-{a}", "pkgconf", "ninja-build", "bison", "flex", "patch",
        "python3-mako", "python3-yaml", "python3-packaging", "xz-utils", "mmdebstrap",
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
        # the library closure and the loader, so bookworm can run trixie's binaries
        + "  ldd /tools/libexec/$p | awk '/=> \\// {print $3} /^\\t\\/.*ld-linux/ {print $1}'"
        + " | while read -r l; do cp -L \"$l\" /tools/lib/; done\n"
        + "  printf '#!/bin/sh\\nd=$(dirname \"$0\")/..\\n"
        + "exec \"$d/lib/ld-linux-x86-64.so.2\" --library-path \"$d/lib\" "
        + "\"$d/libexec/%s\" \"$@\"\\n' \"$p\" > /tools/bin/$p\n"
        + "  chmod 755 /tools/bin/$p\n"
        + "done\n"
    )


def base_script(arch: Arch, mesa: MesaSource, jobs: int) -> str:
    """Stage 2 (Debian 12, amd64): Mesa and SDL2 cross builds, library extraction,
    ld.so.cache.

    Volumes: /src (distfiles), /patches (aports/mesa), /work (cache/glibc/<debarch>/work),
    /tools (stage 1, arm64). Mesa is the tarball of aports/mesa with its patch series, in
    order (the same tree as the console images).
    Output: /work/stage/opt/lume-glibc/ (the base tree) and /work/packages.tsv.
    """
    a, t = arch.debarch, arch.triplet
    base = f"/work/stage{MOUNT_POINT}"
    keep = " ".join(k.format(triplet=t) for k in KEEP)
    path_tools = "export PATH=/tools/bin:$PATH\n" if arch.gallium == "panfrost" else ""
    sdl2_src = f"/work/build/SDL2-{SDL2_VERSION}"
    return (
        f"dpkg --add-architecture {a}\n"
        + apt_setup(SUITE, backports=True)
        + "apt-get -y install " + " ".join(build_packages(arch)) + "\n"
        # Mesa 26 needs meson >= 1.4: bookworm has 1.0, bookworm-backports a newer one
        # (pkg/release: the 1001 pin of bookworm would win over -t)
        + f"apt-get -y install meson/{SUITE}-backports\n"
        + path_tools
        + f"export PKG_CONFIG_LIBDIR=/usr/lib/{t}/pkgconfig:/usr/share/pkgconfig\n"
        # 1. Mesa for the target, against bookworm's glibc
        + "rm -rf /work/build /work/mesa /work/sdl2 /work/root /work/stage /work/packages.tsv\n"
        + "mkdir -p /work/build /work/mesa /work/sdl2 /work/stage\n"
        + f"tar -xJf /src/{mesa.tarball} -C /work/build\n"
        + "cat > /work/cross.ini <<'EOF'\n" + cross_file(arch) + "EOF\n"
        + f"cd /work/build/mesa-{mesa.version}\n"
        + patch_commands(mesa)
        + "meson setup _build --cross-file /work/cross.ini " + _q(mesa_options(arch)) + "\n"
        + f"ninja -C _build -j {jobs}\n"
        + "DESTDIR=/work/mesa meson install -C _build --no-rebuild --strip\n"
        # also into this throwaway container: SDL2 builds against our gbm.pc and EGL
        + "meson install -C _build --no-rebuild\n"
        # 2. SDL2 for the target (KMSDRM, GLES via EGL, ALSA, udev; no desktop chain)
        + f"tar -xzf /src/{SDL2_TARBALL} -C /work/build\n"
        + _q(sdl2_cmake_argv(arch, sdl2_src, f"{sdl2_src}/_build")) + "\n"
        + f"ninja -C {sdl2_src}/_build -j {jobs}\n"
        + f"DESTDIR=/work/sdl2 cmake --install {sdl2_src}/_build --strip\n"
        + "cd /work\n"
        # 3. the Debian libraries (extract variant: no essential set, no scripts)
        + _q(mmdebstrap_argv(arch, "/work/root")) + "\n"
        + "for d in /work/root/var/cache/apt/archives/*.deb; do\n"
        + "  printf '%s\\t%s\\t%s\\t%s\\n' \"$(dpkg-deb -f \"$d\" Package)\" "
        + "\"$(dpkg-deb -f \"$d\" Version)\" \"$(dpkg-deb -f \"$d\" Architecture)\" "
        + "\"$(sha256sum \"$d\" | cut -d' ' -f1)\"\n"
        + "done | LC_ALL=C sort > /work/packages.tsv\n"
        # 4. our Mesa and SDL2 over it, only the library folders kept
        + "cp -a /work/mesa/. /work/root/\n"
        + "cp -a /work/sdl2/. /work/root/\n"
        + f"mkdir -p {base}\n"
        + f"for k in {keep}; do\n"
        + "  if [ -e \"/work/root/$k\" ]; then\n"
        + f"    mkdir -p \"{base}/$(dirname \"$k\")\"\n"
        + f"    cp -a \"/work/root/$k\" \"{base}/$k\"\n"
        + "  fi\n"
        + "done\n"
        # merged /usr, the layout lume-glibc binds (BASE_LIBDIR = usr/lib/<triplet>): bookworm's
        # extract variant keeps libc and the loader in lib/<triplet> (no usrmerge script runs)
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
        + _q(ldconfig_argv(arch, "/work/libc-bin/x/sbin/ldconfig", "/work/stage")) + "\n"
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


def required_files(arch: Arch, mesa_version: str) -> list[str]:
    t = arch.triplet
    return [
        arch.loader,
        f"usr/lib/{t}/libc.so.6",
        f"usr/lib/{t}/{arch.loader}",   # where lume-glibc links the loader from (BASE_LOADER)
        f"usr/lib/{t}/libstdc++.so.6",
        f"usr/lib/{t}/libSDL2-2.0.so.0",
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


def check_tree(base: Path, arch: Arch, mesa_version: str) -> None:
    """The base holds the files the ports need and no program (D0, spec glibc-ports)."""
    problems = []
    for rel in required_files(arch, mesa_version):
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


def sha256_file(path: Path) -> str:
    h = hashlib.sha256()
    with path.open("rb") as f:
        for chunk in iter(lambda: f.read(1 << 20), b""):
            h.update(chunk)
    return h.hexdigest()


def manifest_text(arch: Arch, mesa: MesaSource, glibc: str, packages: list[Package],
                  squashfs_sha256: str, size: int) -> str:
    lines = [
        f"# glibc base of the PortMaster ports, {arch.debarch} ({arch.console})",
        "# generated by `lume build-glibc`; reviewed in git (psp-n64-portmaster D4)",
        f"snapshot={SNAPSHOT}",
        f"suite={SUITE}",
        f"glibc={glibc}",
        f"mesa={mesa.version} gallium={arch.gallium},kmsro"
        + (f" vulkan={arch.vulkan}" if arch.vulkan else "") + " llvm=no",
        "mesa_patches=" + " ".join(name for name, _ in mesa.patches),
        f"sdl2={SDL2_VERSION} sha512={SDL2_SHA512}",
        f"sdl2_options={' '.join(sdl2_options(arch))}",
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


def _sdl2_distfile(distfiles: Path) -> Path:
    """The pinned SDL2 release tarball in the distfiles, downloaded when missing."""
    import urllib.request

    path = distfiles / SDL2_TARBALL
    if not path.is_file():
        print(f"+ download {SDL2_URL}", flush=True)
        part = path.with_suffix(".part")
        with urllib.request.urlopen(SDL2_URL, timeout=120) as r, part.open("wb") as f:
            while chunk := r.read(1 << 20):
                f.write(chunk)
        part.replace(path)
    if sha512_file(path) != SDL2_SHA512:
        raise GlibcBaseError(f"{path}: sha512 differs from glibc_base.SDL2_SHA512")
    return path


def build_glibc_base(debarch: str, cache: Path | None = None,
                     manifest_root: Path = MANIFEST_DIR) -> Path:
    """Build `glibc-<debarch>.squashfs` and its manifest; returns the squashfs path."""
    from lume_tool import jobs
    from lume_tool.container import Container, ensure_builder
    from lume_tool.paths import cache_dir, ensure_dir
    from lume_tool.targets import TARGETS

    arch = get_arch(debarch)
    cache = Path(cache) if cache is not None else cache_dir()
    mesa = mesa_source()
    distfile = _distfile(cache, mesa)
    check_patches(mesa)
    _sdl2_distfile(distfile.parent)
    n = jobs.jobs()
    work = ensure_dir(arch_dir(cache, debarch) / "work")
    volumes = {distfile.parent: "/src", MESA_APORT: PATCHES_GUEST, work: "/work"}

    if arch.gallium == "panfrost":
        tools = ensure_dir(tools_dir(cache))
        Container(image=TOOLS_IMAGE, platform="linux/amd64",
                  volumes={distfile.parent: "/src", MESA_APORT: PATCHES_GUEST,
                           tools: "/tools"}).sh(
            tools_script(mesa, n))
        volumes[tools] = "/tools"

    Container(image=BASE_IMAGE, platform="linux/amd64", volumes=volumes).sh(
        base_script(arch, mesa, n))

    base = work / "stage" / MOUNT_POINT.lstrip("/")
    packages = parse_packages((work / "packages.tsv").read_text())
    check_packages(packages, arch)
    glibc = glibc_version(packages)
    write_version(base, glibc)
    check_tree(base, arch, mesa.version)

    # mksquashfs does not depend on the target arch: the x86_64 builder, like the slots
    Container(image=ensure_builder(TARGETS["vm"]),
              volumes={arch_dir(cache, debarch): "/glibc"}).sh(squash_script(debarch, n))

    out = base_squashfs_path(cache, debarch)
    manifest = manifest_path(debarch, manifest_root)
    manifest.parent.mkdir(parents=True, exist_ok=True)
    manifest.write_text(manifest_text(arch, mesa, glibc, packages, sha256_file(out),
                                      out.stat().st_size))
    print(f"glibc base {debarch}: {out} ({out.stat().st_size} bytes), glibc {glibc}, "
          f"manifest {manifest}", flush=True)
    return out
