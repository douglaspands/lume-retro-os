"""Stage 3: rootfs (apk --root), package manifest and the SYSTEM squashfs.

The rootfs comes out as `out/<target>/rootfs.tar` with numeric owners, so the host does
not have to deal with rootless podman sub-UID files. `SYSTEM` is built straight from the
tar (`mksquashfs -tar`).
"""

from __future__ import annotations

from pathlib import Path

from lume_tool import catalog, jobs, lang, leiame, pkglists, version
from lume_tool.container import ALPINE_VERSION, Container, ensure_builder
from lume_tool.packages import keys_dir
from lume_tool.paths import REPO_ROOT, ensure_dir, out_dir
from lume_tool.targets import TARGETS, Target

SYSTEM_LIMIT_MIB = 768
# On the console image both systems share the 2 GiB BOOT (r36s-single-card, system-image)
CONSOLE_SYSTEM_LIMIT_MIB = 448
MIRROR = "https://dl-cdn.alpinelinux.org/alpine"
# mksquashfs options of SYSTEM (an input of its stage; -processors does not change the file)
SQUASHFS_OPTIONS = ("-comp zstd -Xcompression-level 19 -b 256K -noappend -quiet "
                    "-mkfs-time 0 -all-time 0")


class SystemTooLargeError(RuntimeError):
    pass


class ForbiddenPackageError(RuntimeError):
    pass


# Packages that must never reach an image, with the reason. The original SDL2 (sdl3-runtime
# D3): libSDL2-2.0.so.0 is sdl2-compat on top of SDL3, and apk could still pick `sdl2` as
# the provider of so:libSDL2-2.0.so.0 through a dependency.
FORBIDDEN_PACKAGES = {
    "sdl2": "the original SDL2; libSDL2-2.0.so.0 must come from sdl2-compat "
            "(sdl3-runtime D3): name sdl2-compat, or depend on it, in the package that "
            "pulled sdl2",
}


class AlpinePackageError(RuntimeError):
    """The image has Alpine's build of a package the project makes."""


def project_versions(target: Target) -> dict[str, str]:
    """Package -> version, of every package in out/repo/<arch> that a current aport makes (the
    aport itself or a subpackage of it, at the pkgver of its APKBUILD).

    apk installs the highest version of any repository, and -r100 only wins over the same pkgver:
    on 2026-12-20 Alpine's mesa 26.3.2-r0 replaced the project's 26.3.1-r100 (with the lume-gpu
    patches) in a build that only changed the kernel. So the image asks for these versions, and
    its manifest is checked against them (r36s-gpu-wake D3)."""
    from lume_tool import fragments as frag
    from lume_tool import packages
    from lume_tool.fragment_build import read_aports

    arch = target.alpine_arch
    aports = {n: a for n, a in read_aports().items() if a.builds_for(arch) and not a.test_only}
    pkgver = {n: frag.apkbuild_version((REPO_ROOT / "aports" / n / "APKBUILD").read_text(),
                                       f"{n}/APKBUILD")[0] for n in aports}
    hashes = packages.read_repo_hashes(arch).packages
    found = {}
    for name, files in frag.apk_files(packages.arch_repo_dir(arch)).items():
        # the origin abuild wrote in the package: an APKBUILD may add a subpackage for one arch
        # only (mesa-vulkan-panfrost), which no reading of `subpackages` sees
        origin = dict(packages.read_apk_pkginfo(files[0].path)).get("origin", name)
        version_ = hashes[name].version if name in hashes else files[0].version
        if origin in aports and version_.rpartition("-r")[0] == pkgver[origin]:
            found[name] = version_
    return found


def pinned(names: list[str], versions: dict[str, str]) -> list[str]:
    """The image's package list with `name=version` for what the project makes."""
    return [f"{n}={versions[n]}" if n in versions else n for n in names]


def target_out(target: Target) -> Path:
    return out_dir() / target.name


def system_limit_mib(target: Target) -> int:
    """Size limit of the SYSTEM of a hardware layer."""
    return CONSOLE_SYSTEM_LIMIT_MIB if target.is_console else SYSTEM_LIMIT_MIB


def serial_console(target: Target) -> tuple[str, str]:
    tty, baud = (REPO_ROOT / "board" / target.name / "serial").read_text().split()
    return tty, baud


_ROOTFS_SCRIPT = """
R=/rootfs
mkdir -p $R/etc/apk
cp -a /etc/apk/keys $R/etc/apk/
cp /keys/lume.rsa.pub $R/etc/apk/keys/
printf '%s/v{ver}/main\\n%s/v{ver}/community\\n' {mirror} {mirror} > $R/etc/apk/repositories
apk add --root $R --initdb --update-cache --no-progress \\
    --repositories-file $R/etc/apk/repositories -X /repo \\
    $(cat /work/packages.txt)
# the versions were for this install only (project_versions): the world keeps the names
sed -i 's/=.*$//' $R/etc/apk/world

# Mount point of the console modules image (BOOT/<console>/modules, kernel-modules-image
# D3): the modules of the cross-compiled kernel stay out of SYSTEM, so a kernel-only change
# does not change it. The VM gets its modules from the packaged kernel.
mkdir -p $R/lib/modules

cp -a /overlay/. $R/
# System version (D15); the build id stays in BOOT/VERSION, so SYSTEM does not change
if [ -f /work/os-release ]; then cp /work/os-release $R/etc/os-release; fi
# Factory menu language, chosen at build time (lume build --lang)
cfg=$R/usr/share/lume/factory/retroarch/retroarch.cfg
sed -i 's/^user_language = .*/user_language = "{retro_lang}"/' $cfg
grep -qx 'user_language = "{retro_lang}"' $cfg
mkdir -p $R/etc/lume
echo {lang} > $R/etc/lume/language
cp /work/LEIA-ME.txt $R/usr/share/lume/LEIA-ME.txt
# Versions of the glibc base of the ports, for the About item of the launcher: the base is only
# mounted while a port runs (launcher-adjustments 17.2)
ports_base='{ports_base}'
if [ -n "$ports_base" ]; then printf '%b' "$ports_base" > $R/usr/share/lume/ports-base; fi
cp /configure.sh $R/tmp/configure.sh
chroot $R /bin/sh /tmp/configure.sh {tty} {baud} {board}
rm -f $R/tmp/configure.sh

# Pictures of the RetroArch menus that Lume never shows (half of the download): wallpapers, the
# brand, the handheld ports and the themes of XMB. What stays is what the messages on the screen
# read (xmb/monochrome, ozone, pkg, fonts) and the menus that can be chosen (rgui, ozone, glui).
assets=$R/usr/share/libretro/assets
if [ -d $assets ]; then
  rm -rf $assets/wallpapers $assets/branding $assets/switch $assets/nxrgui $assets/ctr
  find $assets/xmb -mindepth 1 -maxdepth 1 -type d ! -name monochrome -exec rm -rf {{}} +
  for keep in xmb/monochrome/png/menu_info.png ozone/regular.ttf ozone/bold.ttf pkg rgui COPYING; do
    [ -e $assets/$keep ] || {{ echo "retroarch-assets: $keep is missing" >&2; exit 1; }}
  done
fi

# Manifest: name and version of each installed package, sorted.
{{
  echo "# arch: {arch}"
  awk -F: '/^P:/{{p=$2}} /^V:/{{print p, $2}}' $R/lib/apk/db/installed | sort
}} > /out/manifest.txt

# Packaged kernel (VM only): it goes to BOOT, not to SYSTEM. On the consoles out/kernel/
# belongs to stage 1 and is left alone.
if [ -n "$(ls $R/boot 2>/dev/null)" ]; then
  rm -rf /out/kernel && mkdir -p /out/kernel && cp -a $R/boot/. /out/kernel/
fi
rm -rf $R/boot/* $R/var/cache/apk/*
# Nothing that changes from one build to the next with the same packages, so that SYSTEM
# comes out the same and `lume push` skips it: the apk log (install times) and the
# machine-id made at install (random; every card shared it). The machine-id and dbus
# services make one at boot when it is missing.
rm -f $R/var/log/apk.log $R/etc/machine-id $R/var/lib/dbus/machine-id
mkdir -p $R/boot $R/storage
# where card 2 is mounted (second-card D2). Without a card it stays empty and nobody but root may
# write there: a save must never land in the RAM of the system
install -d -o 0 -g 0 -m 0555 $R/storage2

tar -C $R --numeric-owner --sort=name -cf /out/rootfs.tar .
"""


# Debian suite of the glibc base -> its release number
DEBIAN_RELEASE = {"bookworm": "12", "trixie": "13"}


def ports_base_text(target: Target, manifests: Path | None = None) -> str:
    """`debian=` and `glibc=` lines of the glibc base of a console, from its versioned manifest
    (rootfs/glibc/manifest-<debarch>.txt); "" for a target without a base (the vm)."""
    from lume_tool import glibc_base, slots

    debarch = slots.GLIBC_DEBARCH.get(target.name)
    if debarch is None:
        return ""
    path = glibc_base.manifest_path(debarch, manifests or glibc_base.MANIFEST_DIR)
    head = dict(line.split("=", 1) for line in path.read_text().split("\n\n", 1)[0].splitlines()
                if "=" in line and not line.startswith("#"))
    return f"debian={DEBIAN_RELEASE[head['suite']]}\nglibc={head['glibc']}\n"


def _rootfs_script(target: Target, language: str) -> str:
    tty, baud = serial_console(target)
    return _ROOTFS_SCRIPT.format(
        ver=ALPINE_VERSION, mirror=MIRROR, tty=tty, baud=baud, arch=target.alpine_arch,
        board=target.name, lang=language, retro_lang=lang.retro_language(language),
        ports_base=ports_base_text(target).replace("\n", "\\n"),
    )


def stage_inputs(target: Target, v: version.BuildVersion | None, language: str):
    """Inputs of the rootfs stage (build-speed D6); the build id is never one of them."""
    from lume_tool import stage_inputs

    return stage_inputs.rootfs_inputs(
        target, _rootfs_script(target, language),
        pinned(pkglists.all_packages(target), project_versions(target)), language,
        version.os_release() if v is not None else "", leiame.render(),
        stage_inputs.mirror_index_hash(ALPINE_VERSION, MIRROR, target.alpine_arch))


def build_rootfs(target: Target, v: version.BuildVersion | None = None,
                 language: str = lang.DEFAULT) -> Path:
    """Build the target rootfs; write rootfs.tar, manifest.txt and kernel/ to out/<target>/.

    With `v`, /etc/os-release is the Lume one (the system version; the build id stays in
    BOOT/VERSION). `language` is the factory menu language (default English).
    """
    retro_lang = lang.retro_language(language)
    out = ensure_dir(target_out(target))
    work = ensure_dir(out / "work")
    osr = work / "os-release"
    osr.unlink(missing_ok=True)
    if v is not None:
        osr.write_text(version.os_release())
    (work / "packages.txt").write_text("\n".join(
        pinned(pkglists.all_packages(target), project_versions(target))) + "\n")
    # The catalog and the launcher runners of the image are checked before any build step
    # (game-library: an emulator citing a missing runner stops the build)
    errs = catalog.validate(catalog.load())
    if errs:
        raise RuntimeError("invalid catalog: " + "; ".join(errs))
    (work / "LEIA-ME.txt").write_text(leiame.render())
    script = _rootfs_script(target, language)
    Container(
        image=ensure_builder(target),
        platform=target.oci_platform,
        volumes={
            out: "/out",
            work: "/work",
            out_dir() / "repo": "/repo",
            keys_dir(): "/keys",
            REPO_ROOT / "rootfs/overlay": "/overlay",
            REPO_ROOT / "rootfs/configure.sh": "/configure.sh",
        },
    ).sh(script)
    return out / "rootfs.tar"


def read_manifest(path: Path) -> dict[str, str]:
    pkgs = {}
    for line in path.read_text().splitlines():
        if line and not line.startswith("#"):
            name, ver = line.split()
            pkgs[name] = ver
    return pkgs


def forbidden_in(packages: dict[str, str]) -> list[str]:
    """The packages of a manifest (read_manifest) that FORBIDDEN_PACKAGES keeps out."""
    return sorted(n for n in packages if n in FORBIDDEN_PACKAGES)


def check_manifest(path: Path, versions: dict[str, str] | None = None) -> None:
    """Fail when the image manifest lists a forbidden package (sdl3-runtime D3) or, with the
    `project_versions` of the target, a package of the project at another version (a dependency
    is not in the package list, so only this sees it)."""
    installed = read_manifest(path)
    bad = forbidden_in(installed)
    if bad:
        raise ForbiddenPackageError(
            f"{path}: forbidden packages in the image: "
            + "; ".join(f"{n} ({FORBIDDEN_PACKAGES[n]})" for n in bad))
    foreign = [f"{n} {installed[n]} (the project's is {v})"
               for n, v in sorted((versions or {}).items()) if installed.get(n, v) != v]
    if foreign:
        raise AlpinePackageError(f"{path}: not the project's build: " + "; ".join(foreign))


def make_system(target: Target, rootfs_tar: Path, dest: Path,
                limit_mib: int = SYSTEM_LIMIT_MIB) -> Path:
    """Build the `SYSTEM` squashfs (zstd) from the tar; fail above the limit."""
    ensure_dir(dest.parent)
    volumes = {dest.parent: "/out"}
    src = f"/out/{rootfs_tar.name}"
    if rootfs_tar.parent.resolve() != dest.parent.resolve():
        volumes[rootfs_tar.parent] = "/in"
        src = f"/in/{rootfs_tar.name}"
    # mksquashfs does not depend on the target arch: always the x86_64 builder.
    Container(image=ensure_builder(TARGETS["vm"]), volumes=volumes).sh(
        f"mksquashfs - /out/{dest.name} -tar {SQUASHFS_OPTIONS} "
        f"-processors {jobs.jobs()} < {src}"
    )
    size = dest.stat().st_size
    if size > limit_mib * 1024 * 1024:
        dest.unlink()
        raise SystemTooLargeError(
            f"SYSTEM at {size / 2**20:.1f} MiB exceeds the {limit_mib} MiB limit"
        )
    return dest


# The modules image of a console (kernel-modules-image D1, D2): the content of lib/modules/
# at the root (one <release>/ folder), owned by root, with no build times, so the same
# modules.tar always gives the same file. Same compression as SYSTEM.
MODULES_SCRIPT = """
rm -rf /tmp/m
mkdir -p /tmp/m
tar -C /tmp/m -xf {src}
tar -C /tmp/m/lib/modules --numeric-owner --owner=0 --group=0 --sort=name -cf /tmp/modules.tar .
mksquashfs - /out/{dest} -tar -comp zstd -Xcompression-level 19 \\
    -b 256K -noappend -quiet -mkfs-time 0 -all-time 0 -processors {jobs} < /tmp/modules.tar
"""


def make_modules_image(modules_tar: Path, dest: Path) -> Path:
    """Build the console modules squashfs `dest` from the kernel modules.tar
    (`lib/modules/<release>/...`), with the `lib/modules/` prefix taken off."""
    ensure_dir(dest.parent)
    # one volume when both are in the same folder (out/<console>/kernel/): a dict with the
    # same path twice keeps only one of the mounts
    volumes = {dest.parent: "/out"}
    src = f"/out/{modules_tar.name}"
    if modules_tar.parent.resolve() != dest.parent.resolve():
        volumes[modules_tar.parent] = "/in"
        src = f"/in/{modules_tar.name}"
    # mksquashfs does not depend on the target arch: always the x86_64 builder.
    Container(image=ensure_builder(TARGETS["vm"]), volumes=volumes).sh(
        MODULES_SCRIPT.format(src=src, dest=dest.name, jobs=jobs.jobs()))
    return dest
