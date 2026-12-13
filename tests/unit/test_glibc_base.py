"""Unit tests of the glibc base builder (psp-n64-portmaster 3.1, D4), without building."""

from __future__ import annotations

import re
from pathlib import Path

import pytest

from lume_tool import glibc_base as gb
from lume_tool.cli import _parser

ROOT = Path(__file__).resolve().parents[2]


def _pkgs(*names_versions: tuple[str, str]) -> list[gb.Package]:
    return [gb.Package(n, v, "armhf", "0" * 64) for n, v in names_versions]


def _full_set(libc: str = "2.36-9+deb12u13") -> list[gb.Package]:
    pairs = [(n, "1.0-1") for n in gb.PACKAGES if n != "libc6"]
    return _pkgs(("libc6", libc), ("libgcc-s1", "12.2.0-14"), *pairs)


# --- pinned inputs and paths -----------------------------------------------------------------

def test_snapshot_is_a_fixed_timestamp():
    assert re.fullmatch(r"\d{8}T\d{6}Z", gb.SNAPSHOT)
    assert gb.SNAPSHOT_URL.endswith("/archive/debian/" + gb.SNAPSHOT)
    assert gb.SUITE == "bookworm"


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
    for need in ("libc6", "libstdc++6", "libasound2", "libudev1", "libdrm2"):
        assert need in gb.PACKAGES
    # no glvnd: Debian's libegl1 drags its own Mesa with X11 and wayland (2026-12-02 build);
    # our Mesa ships libEGL.so.1 and libGLESv2.so.2 itself
    for glvnd in ("libglvnd0", "libegl1", "libgles2"):
        assert glvnd not in gb.PACKAGES and gb.forbidden_package(glvnd)
    assert not [p for p in gb.PACKAGES if gb.forbidden_package(p)]
    assert not [p for p in gb.PACKAGES if p.startswith("libsdl")]   # SDL2 is ours


@pytest.mark.parametrize("name", ["bash", "dash", "busybox", "coreutils", "python3",
                                  "python3.11-minimal", "libpython3.11", "perl-base",
                                  "libllvm15", "libgl1-mesa-dri", "libegl-mesa0",
                                  "mesa-libgallium", "libgbm1", "libsdl2-2.0-0",
                                  "libx11-6", "libxcb1", "libwayland-client0",
                                  "libpulse0", "libdbus-1-3", "libsystemd0",
                                  "libdecor-0-0", "libpipewire-0.3-0"])
def test_forbidden_packages(name):
    assert gb.forbidden_package(name)


def test_udev_and_alsa_are_allowed():
    assert not gb.forbidden_package("libudev1")
    assert not gb.forbidden_package("libasound2")


def test_check_packages_refuses_shell_python_llvm_and_desktop_chain():
    gb.check_packages(_full_set())
    for extra in ("bash", "python3", "libllvm15", "libegl-mesa0", "libsdl2-2.0-0",
                  "libpulse0", "libx11-6"):
        with pytest.raises(gb.GlibcBaseError, match=extra):
            gb.check_packages(_full_set() + _pkgs((extra, "1")))


def test_check_packages_requires_the_asked_ones():
    pkgs = [p for p in _full_set() if p.name != "libasound2"]
    with pytest.raises(gb.GlibcBaseError, match="libasound2"):
        gb.check_packages(pkgs)


def test_parse_packages_sorted():
    text = "libz\t1\tarmhf\t" + "a" * 64 + "\nlibc6\t2.36-9\tarmhf\t" + "b" * 64 + "\n\n"
    names = [p.name for p in gb.parse_packages(text)]
    assert names == ["libc6", "libz"]
    with pytest.raises(gb.GlibcBaseError):
        gb.parse_packages("libc6 2.36\n")


# --- VERSION ---------------------------------------------------------------------------------

def test_glibc_version_from_libc6():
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
    assert "cpu_family = 'aarch64'" in gb.cross_file(gb.ARCHES["arm64"])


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
    assert argv[-3:-1] == ["bookworm", "/work/root"]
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
    text = gb.apt_setup("bookworm", backports=True)
    assert f"{gb.SNAPSHOT_URL} bookworm main" in text
    assert f"{gb.SNAPSHOT_URL} bookworm-backports main" in text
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
    # SDL2 after Mesa, against the Mesa installed in the container, then into the base
    assert script.index("meson install -C _build --no-rebuild\n") < \
        script.index(f"tar -xzf /src/{gb.SDL2_TARBALL}")
    assert "-DSDL_KMSDRM=ON" in script
    assert "cp -a /work/sdl2/. /work/root/" in script
    assert f"meson/{gb.SUITE}-backports" in script
    assert "libsdl2" not in script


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
    assert f"sdl2={gb.SDL2_VERSION} sha512={gb.SDL2_SHA512}\n" in text
    assert "sdl2_options=" + " ".join(gb.SDL2_OPTIONS) + "\n" in text
    assert "libc6=2.36-9 armhf " + "c" * 64 + "\n" in text
    assert gb.manifest_path("armhf") == ROOT / "rootfs/glibc/manifest-armhf.txt"
    # the R36S's base names its Vulkan driver and its SDL2 with Vulkan (lume-gpu 4.19)
    arm64 = gb.manifest_text(gb.ARCHES["arm64"], mesa, "2.36", [], "d" * 64, 1)
    assert "mesa=26.1.6 gallium=panfrost,kmsro vulkan=panfrost llvm=no\n" in arm64
    assert "-DSDL_VULKAN=ON" in arm64 and "-DSDL_VULKAN=OFF" not in arm64


def test_cli_build_glibc_arguments():
    args = _parser().parse_args(["build-glibc", "--arch", "arm64", "--jobs", "2"])
    assert (args.command, args.arch, args.jobs) == ("build-glibc", "arm64", 2)
    with pytest.raises(SystemExit):
        _parser().parse_args(["build-glibc", "--arch", "amd64"])
