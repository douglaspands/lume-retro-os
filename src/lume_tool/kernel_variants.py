"""Experiment kernels of a console (device-fixes 6.3, D12, D13; lume-gpu 5.5):
`lume build --console <console> kernel --variant <name>`.

A variant is `kernel/variants/<board>/<name>/`:

- `*.patch`: kernel patches applied after `kernel/patches/`, in name order;
- `board.dtsi` (optional): DTS overrides included at the end of every `board/<board>/dts/*.dts`;
- `kernel.config` (optional): a configuration fragment on top of board/<board>/kernel.config
  (lume-gpu 5.5: preemption model, HZ, zram backends, mitigations). The configuration
  variants are numbered by subject: 1x preemption, 2x HZ, 3x zram, 4x mitigations (the zram
  algorithm and size of the A/B are picked on the card, in ROMS/system/lume/zram.conf);
- `variant.toml`: `description`, and `video_refresh_rate` when the variant changes the panel
  mode (RetroArch must get that rate while the variant runs; the default one is in
  retroarch-<board>.cfg).

It never enters the default image:

- the kernel is compiled in the default source tree (the next default build moves the tree
  back and recompiles only the files the variant touched), but the outputs go to
  out/<board>/variants/<name>/ and nothing is published to out/repo/: lume-kernel,
  lume-dtbs and lume-modules keep the default kernel for every later build;
- a variant may only patch drivers built into the kernel image (BUILTIN_FILES), so the
  modules of the default build stay valid and are not sent;
- a configuration variant changes what every module was built against (preemption, HZ):
  it is compiled in a build folder of its own (variant_kbuild_dir, never the default one)
  and its build carries its own modules slot (a new <board>/slot/modules-<sha12> and
  <board>/SLOTS), so kernel and modules always match;
- the console build it archives is the base build (`latest`, whose kernel must be the one in
  out/<board>/kernel-pkg/) with only the kernel image, the board's DTBs, VERSION, the
  panel boot images and, for a configuration variant, the modules slot replaced, and
  `latest` stays on the base build.

Sent with `lume push --console <board> --build <id>`; undone with `lume push --console
<board>` (latest is the base build): the push sends the default kernel and the boot image
of sector 172032 back.
"""

from __future__ import annotations

import hashlib
import json
import re
import shutil
import tomllib
from dataclasses import dataclass
from pathlib import Path

from lume_tool.paths import REPO_ROOT, ensure_dir

VARIANTS_DIR = REPO_ROOT / "kernel/variants"
NAME_RE = re.compile(r"^[a-z0-9][a-z0-9-]{0,31}$")
DTSI_NAME = "board.dtsi"
STAGED_DTSI = "lume-variant.dtsi"
CONFIG_NAME = "kernel.config"
# Options a configuration variant may not change: the boot path and the module folder are
# the image's (command line, initramfs, release name), and modules stay on
FORBIDDEN_OPTIONS = frozenset({
    "CONFIG_CMDLINE", "CONFIG_CMDLINE_FORCE", "CONFIG_CMDLINE_FROM_BOOTLOADER",
    "CONFIG_CMDLINE_EXTEND", "CONFIG_INITRAMFS_SOURCE", "CONFIG_LOCALVERSION",
    "CONFIG_LOCALVERSION_AUTO", "CONFIG_MODULES",
})
_SET_RE = re.compile(r"^(CONFIG_[A-Za-z0-9_]+)=(\S.*)$")
_OFF_RE = re.compile(r"^# (CONFIG_[A-Za-z0-9_]+) is not set$")
VARIANTS_OUT = "variants"            # out/<board>/variants/<name>/
KIND = "kernel-variant"              # build.json "kind"
# Files an experiment may patch, with the option that builds each into the kernel image (a
# patched module would need the modules image too, which a variant never sends)
BUILTIN_FILES = {
    "drivers/gpu/drm/panel/panel-ga36mb-jd9366.c": "CONFIG_DRM_PANEL_GA36MB_JD9366",
    "drivers/gpu/drm/sun4i/sun6i_mipi_dsi.c": "CONFIG_DRM_SUN6I_DSI",
}


class VariantError(ValueError):
    """An experiment kernel that cannot be built (unknown, malformed, no base build)."""


@dataclass(frozen=True)
class Variant:
    board: str
    name: str
    path: Path
    description: str
    patches: tuple[Path, ...]
    dtsi: Path | None
    video_refresh_rate: str | None
    config: Path | None = None

    def as_dict(self) -> dict:
        return {"board": self.board, "name": self.name, "description": self.description,
                "patches": [p.name for p in self.patches], "dts": self.dtsi is not None,
                "config": (sorted(parse_fragment(self.config.read_text(), str(self.config)))
                           if self.config is not None else []),
                "video_refresh_rate": self.video_refresh_rate}


def parse_fragment(text: str, source: str = CONFIG_NAME) -> dict[str, str]:
    """Option -> line of a kernel configuration fragment (`CONFIG_X=v` or `# CONFIG_X is not
    set`); blank lines and other comments are skipped, anything else is an error, as is an
    option given twice."""
    out: dict[str, str] = {}
    for n, raw in enumerate(text.splitlines(), start=1):
        line = raw.strip()
        m = _SET_RE.match(line) or _OFF_RE.match(line)
        if m is None:
            if not line or line.startswith("#"):
                continue
            raise VariantError(f"{source}: line {n}: not `CONFIG_X=value` nor "
                               f"`# CONFIG_X is not set`: {line[:60]!r}")
        if m.group(1) in out:
            raise VariantError(f"{source}: line {n}: {m.group(1)} twice")
        out[m.group(1)] = line
    return out


def merge_fragments(board_text: str, variant_text: str, variant: str = "variant") -> str:
    """The fragment of a configuration variant: the board fragment without the lines of the
    options the variant sets, then the variant lines. The build checks every line of the
    result against the final .config, so a variant that leaves a choice sibling on (HZ_250
    beside HZ_1000) fails the build instead of being silently dropped."""
    own = parse_fragment(variant_text, f"{variant}/{CONFIG_NAME}")
    kept = []
    for raw in board_text.splitlines():
        m = _SET_RE.match(raw.strip()) or _OFF_RE.match(raw.strip())
        if m is not None and m.group(1) in own:
            kept.append(f"# {m.group(1)}: set by the experiment kernel {variant}")
        else:
            kept.append(raw)
    return ("\n".join(kept).rstrip("\n")
            + f"\n\n# --- experiment kernel {variant} (lume_tool.kernel_variants) ---\n"
            + "\n".join(own.values()) + "\n")


def stage_fragment(board: str, variant: "Variant", dest: Path) -> Path:
    """dest/kernel.config: the merged fragment the build mounts instead of the board one."""
    from lume_tool import kernel

    assert variant.config is not None
    ensure_dir(dest)
    target = dest / CONFIG_NAME
    target.write_text(merge_fragments(kernel.board_fragment(board).read_text(),
                                      variant.config.read_text(), variant.name))
    return target


def variant_kbuild_dir(board: str) -> Path:
    """Build folder of the configuration variants: <cache>/kbuild-variant/<arch>/, shared by
    the variants of an architecture and never the default kbuild_dir (whose objects would
    all be rebuilt twice for a changed HZ or preemption model). Outside <cache>/kbuild/ so
    the pruning of old kernel generations leaves it alone."""
    from lume_tool.paths import cache_dir
    from lume_tool.targets import TARGETS

    return cache_dir() / "kbuild-variant" / TARGETS[board].alpine_arch


def available(board: str, root: Path | None = None) -> list[str]:
    """Names of the variants of `board`."""
    base = (root or VARIANTS_DIR) / board
    return sorted(p.name for p in base.iterdir() if p.is_dir()) if base.is_dir() else []


def touched_files(patch: Path) -> set[str]:
    """Paths a patch changes (its `+++ b/<path>` lines; a deleted file by `--- a/`)."""
    out = set()
    for line in patch.read_text().splitlines():
        if line.startswith("+++ b/"):
            out.add(line[6:].split("\t")[0])
        elif line.startswith("--- a/"):
            out.add(line[6:].split("\t")[0])
    return out


def load(board: str, name: str, root: Path | None = None) -> Variant:
    """The variant `name` of `board`, checked (see the module doc)."""
    if not NAME_RE.match(name):
        raise VariantError(f"bad variant name {name!r}")
    path = (root or VARIANTS_DIR) / board / name
    if not path.is_dir():
        known = ", ".join(available(board, root)) or "none"
        raise VariantError(f"no experiment kernel {name!r} for the {board} (known: {known})")
    try:
        meta = tomllib.loads((path / "variant.toml").read_text())
    except (OSError, tomllib.TOMLDecodeError) as e:
        raise VariantError(f"{path}/variant.toml: {e}") from None
    unknown = set(meta) - {"description", "video_refresh_rate"}
    if unknown or not isinstance(meta.get("description"), str):
        raise VariantError(f"{path}/variant.toml: needs a description, and only "
                           f"description and video_refresh_rate (got {sorted(meta)})")
    rate = meta.get("video_refresh_rate")
    if rate is not None and not re.fullmatch(r"\d{2}\.\d{6}", str(rate)):
        raise VariantError(f"{path}/variant.toml: video_refresh_rate {rate!r} is not "
                           "a string like \"60.013430\"")
    patches = tuple(sorted(path.glob("*.patch")))
    for p in patches:
        outside = sorted(touched_files(p) - set(BUILTIN_FILES))
        if outside:
            raise VariantError(f"{p.name} patches {', '.join(outside)}: an experiment kernel "
                               "may only patch " + ", ".join(sorted(BUILTIN_FILES)))
    dtsi = path / DTSI_NAME if (path / DTSI_NAME).is_file() else None
    config = path / CONFIG_NAME if (path / CONFIG_NAME).is_file() else None
    extra = sorted(f.name for f in path.iterdir()
                   if f.name not in {"variant.toml", DTSI_NAME, CONFIG_NAME}
                   and f.suffix != ".patch")
    if extra:
        raise VariantError(f"{path}: unexpected files {', '.join(extra)}")
    if config is not None:
        options = parse_fragment(config.read_text(), str(config))
        if not options:
            raise VariantError(f"{config}: no option")
        forbidden = sorted(set(options) & FORBIDDEN_OPTIONS)
        if forbidden:
            raise VariantError(f"{config}: an experiment kernel may not change "
                               + ", ".join(forbidden))
    if not patches and dtsi is None and config is None:
        raise VariantError(f"{path}: no *.patch, no {DTSI_NAME} and no {CONFIG_NAME}: "
                           "nothing to try")
    return Variant(board, name, path, meta["description"], patches, dtsi, rate, config)


def stage_dts(src: Path, dtsi: Path, dest: Path) -> Path:
    """Copy the board DTS folder to `dest` and include `dtsi` at the end of every .dts."""
    shutil.rmtree(dest, ignore_errors=True)
    shutil.copytree(src, dest)
    shutil.copyfile(dtsi, dest / STAGED_DTSI)
    for dts in sorted(dest.glob("*.dts")):
        text = dts.read_text()
        dts.write_text(text + ("" if text.endswith("\n") else "\n")
                       + f"\n/* experiment kernel (lume_tool.kernel_variants) */\n"
                         f"#include \"{STAGED_DTSI}\"\n")
    return dest


def replace_boot_files(base: list[tuple[str, str]], new: dict[str, str],
                       moved: dict[str, str] | None = None) -> dict[str, str]:
    """The base BOOT list (path, sha256) with the shas of `new` (BOOT path -> sha256).
    Every replaced path must already be in the base (a variant adds no file to BOOT), and
    VERSION must be among the new ones. `moved` (old BOOT path -> new BOOT path) is the one
    exception, for the modules slot of a configuration variant, whose file is named by its
    content: the old path leaves the list and the new one must be in `new`."""
    from lume_tool import manifests

    files = dict(base)
    for old, path in (moved or {}).items():
        if old not in files:
            raise VariantError(f"the base build has no {old}")
        if path not in new:
            raise VariantError(f"{old} moves to {path}, which has no sha256")
        if path != old:
            del files[old]
            files[path] = new[path]
    missing = sorted(set(new) - set(files))
    if missing:
        raise VariantError(f"the base build has no {', '.join(missing)}")
    if manifests.VERSION_FILE not in new:
        raise VariantError("an experiment build needs its own VERSION")
    files.update(new)
    return files


def replace_modules_slot(base: "manifests.SlotSet", build_id: str, sha256: str,
                         size: int) -> "manifests.SlotSet":
    """The slot set of the base build with the modules slot of a configuration variant
    (same name and packages, new content) and the build id of the variant."""
    from lume_tool import manifests

    slots = tuple(manifests.Slot(name=s.name, sha256=sha256, size=size, lower=s.lower,
                                 packages=s.packages) if s.name == "modules" else s
                  for s in base.slots)
    if not any(s.name == "modules" for s in base.slots):
        raise VariantError(f"the slot set of {base.console} has no modules slot")
    ss = manifests.SlotSet(build=build_id, console=base.console, slots=slots)
    manifests.validate_slots(ss)
    return ss


def _sha256(path: Path) -> str:
    h = hashlib.sha256()
    with path.open("rb") as f:
        for chunk in iter(lambda: f.read(1 << 20), b""):
            h.update(chunk)
    return h.hexdigest()


def build_variant(board: str, name: str) -> Path:
    """Build the experiment kernel `name` of `board` and archive it as a console build that
    does not move `latest`. Returns the archived build folder."""
    from lume_tool import bootimg, build, image, kernel, kernel_packages, manifests, rootfs
    from lume_tool import version
    from lume_tool.archive import archive_set, images_dir, objects_dir
    from lume_tool.rootfs import target_out
    from lume_tool.targets import IMAGES, TARGETS

    if board not in kernel.KERNEL_TARGETS:
        raise VariantError(f"experiment kernels are only for the "
                           f"{', '.join(sorted(kernel.KERNEL_TARGETS))}")
    variant = load(board, name)
    console = IMAGES["console"]
    latest = images_dir(console) / "latest"
    if not latest.is_symlink():
        raise VariantError("no console build yet: run `lume build --console "
                           f"{board} kernel` (the control) first")
    base_dir = latest.resolve()
    base_list = image.read_boot_list(base_dir / image.BOOT_LIST)
    base_info = json.loads((base_dir / "build.json").read_text())
    if base_info.get("kind") == KIND:
        raise VariantError(f"latest ({base_dir.name}) is an experiment kernel")
    layer_out = target_out(TARGETS[board])
    default = kernel_packages.boot_sources(board, layer_out)
    image_path = f"{board}/{kernel_packages.image_name(board)}"
    if dict(base_list).get(image_path) != _sha256(default[image_path]):
        raise VariantError(
            f"the kernel of latest ({base_dir.name}) is not the one in {layer_out}/"
            f"{kernel_packages.PKG_DIR}: run `lume build --console {board} kernel` first")

    vout = ensure_dir(layer_out / VARIANTS_OUT / name)
    soc = image.SOC_DIR[board]
    arch, vendor = build.DTS_VENDOR[board]
    print(f"experiment kernel {board}/{name}: {variant.description}", flush=True)
    modules_image: Path | None = None
    with kernel.extra_patches(list(variant.patches)):
        if variant.config is not None:
            # its own configuration: its own build folder and its own modules
            fragment = stage_fragment(board, variant, vout / "config")
            zimage = kernel.build_kernel(board, vout / "kernel", initramfs_dir=layer_out,
                                         fragment=fragment,
                                         build_dir=variant_kbuild_dir(board))
            modules_image = rootfs.make_modules_image(vout / "kernel" / "modules.tar",
                                                      vout / "kernel" / "modules")
        elif variant.patches:
            zimage = kernel.build_kernel(board, vout / "kernel", initramfs_dir=layer_out)
        else:
            zimage = default[image_path]         # only the DTBs change
        dtbs = {p: src for p, src in default.items()
                if p.startswith(f"dtbs/{soc}/") and p.count("/") == 2}
        if variant.dtsi is not None:
            staged = stage_dts(REPO_ROOT / "board" / board / "dts", variant.dtsi, vout / "dts")
            kernel.build_dtbs(board, arch, vendor, vout / "dtbs", dts_dir=staged)
            dtbs = {f"dtbs/{soc}/{p.name}": p for p in sorted((vout / "dtbs").glob("*.dtb"))}
    android_boot = build.ANDROID_BOOT.get(board, {})
    for panel, dtb in android_boot.items():
        blob = zimage.read_bytes() + dtbs[f"dtbs/{soc}/{dtb}"].read_bytes()
        (vout / f"android-boot-{panel}.img").write_bytes(bootimg.make(blob))

    v = version.current()
    language = base_info.get("language") or "en"
    (vout / manifests.VERSION_FILE).write_text(
        version.boot_version_file("console", v) + f"language: {language}\n"
        f"kernel variant: {board} {name} (base {base_dir.name})\n")
    objects = objects_dir()
    new = {image_path: manifests.store_object(objects, zimage),
           manifests.VERSION_FILE: manifests.store_object(objects, vout / manifests.VERSION_FILE)}
    if variant.dtsi is not None:
        new.update({p: manifests.store_object(objects, src) for p, src in dtbs.items()})
    moved: dict[str, str] = {}
    if modules_image is not None:
        slots_path = f"{board}/{manifests.SLOTS_FILE}"
        base_files = dict(base_list)
        if slots_path not in base_files:
            raise VariantError(f"the base build ({base_dir.name}) has no {slots_path}")
        base_ss = manifests.read_slots(manifests.object_path(objects, base_files[slots_path]))
        ss = replace_modules_slot(base_ss, v.build_id, manifests.sha256_file(modules_image),
                                  modules_image.stat().st_size)
        manifests.write_slots(vout / manifests.SLOTS_FILE, ss)
        old_file = f"{board}/{base_ss.get('modules').file}"
        new_file = f"{board}/{ss.get('modules').file}"
        new[new_file] = manifests.store_object(objects, modules_image)
        new[slots_path] = manifests.store_object(objects, vout / manifests.SLOTS_FILE)
        moved[old_file] = new_file
    manifests.write_boot_list(vout / image.BOOT_LIST,
                              replace_boot_files(base_list, new, moved))
    parts = image.read_image_parts(base_dir / image.IMAGE_PARTS)
    if android_boot:
        parts[image.PANEL1_PART] = manifests.store_object(objects, vout / image.PANEL1_SOURCE)
    manifests._write_atomic(vout / image.IMAGE_PARTS, image.format_image_parts(parts))

    info = {k: base_info[k] for k in ("alpine", "layers", "bootloaders") if k in base_info}
    info.update(kind=KIND, base=base_dir.name, language=language, variant=variant.as_dict())
    manifest_files = {p.name: p for p in sorted(base_dir.glob("manifest*.txt"))}
    extras = {image.BOOT_LIST: vout / image.BOOT_LIST,
              image.IMAGE_PARTS: vout / image.IMAGE_PARTS}
    extras.update({f"{board}-android-boot-{panel}.img": vout / f"android-boot-{panel}.img"
                   for panel in android_boot})
    dest = archive_set(console, v, info, manifest_files, extras, latest=False)
    print(f"ok: experiment kernel {board}/{name} in build {v.build_id} (latest stays "
          f"{base_dir.name})\n"
          f"archived: {dest}\n"
          f"send it with: lume push --console {board} --build {v.build_id}\n"
          f"undo with:    lume push --console {board}   (latest, {base_dir.name})", flush=True)
    if variant.video_refresh_rate:
        print("RetroArch rate for this kernel (until the next boot): lume dev sh --console "
              f"{board} 'echo video_refresh_rate = \\\"{variant.video_refresh_rate}\\\" > "
              "/run/lume/retroarch-extra.cfg'", flush=True)
    return dest
