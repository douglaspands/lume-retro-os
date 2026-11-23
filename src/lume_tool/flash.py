"""Writing the card: `lume flash <image> <device> [--update] [--build <timestamp>] [--eject]`.

Two modes:

- full (default): writes the whole image. Erases the card, including the ROMS partition,
  then creates ROMS (exFAT) on all the remaining space of the card, with the default
  folders (roms/<system> for every system of the catalog, bios, saves, states,
  screenshots, system) and the factory RetroArch config, so games can be copied before
  the first boot. The console's first boot finds ROMS ready and only checks it (the
  initramfs creates it only when it is missing);
- `--update`: writes only the boot area (from 8 KiB to BOOT) and the BOOT partition.
  Sector 0 (the partition table) and ROMS (games, saves, settings, logs) are not
  touched. It only accepts a card whose partition 1 has the same start, size and disk
  signature as the image, that is, a card written before with an image of this layout.
  The console image has a 2 GiB BOOT partition, so a card written before with a 1 GiB
  BOOT (the older ga36 image) is refused and needs a full write. BOOT is written whole,
  so an old card (<console>/SYSTEM and <console>/modules) comes out with the slot layout
  of the build (<console>/SLOTS and <console>/slot/*, build-speed D9) and nothing of the
  old one: no SYSTEM, no SLOTS.old.

Pass `--eject` to safely unmount and power off the device after writing and verification.


The image comes from out/images/<image>/<timestamp>/ (default: `latest`): its .img.zst, or,
for a console build archived without one, the image assembled again from the build's
objects in out/images/objects/ (build-speed D10; checked against its BOOT list). Before
writing, the command checks that the device is a removable disk, unmounts its partitions
and asks for confirmation; after writing, it reads back and compares the SHA256 of what
was written. Writing uses `sudo dd`, so run it in a terminal (sudo asks for the password).
"""

from __future__ import annotations

import hashlib
import json
import os
import re
import shutil
import struct
import subprocess
import sys
import time
from dataclasses import dataclass
from pathlib import Path

from lume_tool import lang
from lume_tool.archive import images_dir
from lume_tool.image import boot_sectors, boot_start
from lume_tool.paths import REPO_ROOT, cache_dir, ensure_dir
from lume_tool.targets import ImageTarget

_ENV = dict(os.environ, LC_ALL="C", LANG="C")


SECTOR = 512
BOOTLOADER_START = 8192             # sector 0 (MBR) is never written in update mode
CHUNK = 1 << 22
ALIGN = 2048                        # 1 MiB, as the initramfs (initramfs/lib/storage.sh)
MIN_ROMS = 131072                   # 64 MiB, as the initramfs
# shipped by the lume-games and lume-retroarch-cfg fragments
CATALOG = REPO_ROOT / "aports/lume-games/files/usr/share/lume/systems.json"
FACTORY = REPO_ROOT / "aports/lume-retroarch-cfg/files/usr/share/lume/factory"
BASE_FOLDERS = ("bios", "saves", "states", "screenshots", "system")
# systems whose roms/<id>/ comes ready for the games: an empty gamelist.xml and images/
# (game-experience-tuning 18.1); the same list as GAMELIST_SYSTEMS in initramfs/lib/storage.sh
GAMELIST_SYSTEMS = ("ports",)
# EMPTY of lume-index (lume/lume-index/src/gamelist.rs), the format the launcher reads
EMPTY_GAMELIST = '<?xml version="1.0"?>\n<gameList>\n</gameList>\n'


class FlashError(RuntimeError):
    pass


@dataclass(frozen=True)
class Mbr:
    disk_id: int
    p1_start: int     # sectors
    p1_sectors: int
    p1_type: int
    has_p2: bool

    @classmethod
    def parse(cls, sector0: bytes) -> "Mbr":
        if len(sector0) < SECTOR or sector0[510:512] != b"\x55\xaa":
            raise FlashError("sector 0 has no valid MBR partition table")
        disk_id = struct.unpack_from("<I", sector0, 440)[0]
        p1 = sector0[446:462]
        p2 = sector0[462:478]
        start, size = struct.unpack_from("<II", p1, 8)
        return cls(disk_id, start, size, p1[4], p2[4] != 0)


FULL_WRITE_HINT = ("this card needs a full write (without --update), which erases ROMS: "
                   "copy your games and saves to the PC first")


def check_update(image: Mbr, card: Mbr) -> None:
    """Update mode only works on a card whose partition 1 matches the image."""
    if card.disk_id != image.disk_id:
        raise FlashError(f"disk signature {card.disk_id:08x} differs from the image "
                         f"({image.disk_id:08x}), so the card has another layout; "
                         f"{FULL_WRITE_HINT}")
    if (card.p1_start, card.p1_sectors) != (image.p1_start, image.p1_sectors):
        raise FlashError(f"card partition 1 at {card.p1_start}+{card.p1_sectors} sectors, "
                         f"the image uses {image.p1_start}+{image.p1_sectors}; "
                         f"{FULL_WRITE_HINT}")


def update_regions(target: ImageTarget | str) -> list[tuple[int, int]]:
    """(offset, bytes) written in update mode: boot area and BOOT. Never sector 0.

    The boot area goes from 8 KiB to the start of BOOT: the bootloader (16 MiB on the vm)
    or, on the console, the 128 MiB of both factory chains with the Android boot image.
    """
    boot_offset = boot_start(target) * SECTOR
    return [(BOOTLOADER_START, boot_offset - BOOTLOADER_START),
            (boot_offset, boot_sectors(target) * SECTOR)]


def roms_layout(card_sectors: int, image: Mbr) -> tuple[int, int]:
    """(start, sectors) of ROMS: from the first 1 MiB boundary after BOOT to the card end.

    The same rule as the initramfs (free_start in initramfs/lib/storage.sh), so a card
    prepared here looks to the console exactly like one it prepared itself.
    """
    start = (image.p1_start + image.p1_sectors + ALIGN - 1) // ALIGN * ALIGN
    sectors = card_sectors - start
    if sectors < MIN_ROMS:
        raise FlashError(f"only {sectors * SECTOR // 2**20} MiB left after BOOT, "
                         f"ROMS needs at least {MIN_ROMS * SECTOR // 2**20} MiB")
    return start, sectors


def build_language(zst: Path) -> str:
    """Factory menu language of the build (build.json next to the image), default English."""
    return build_language_of(zst.parent)


def populate_roms(root: Path, language: str = lang.DEFAULT) -> None:
    """Default folders and factory config on a mounted ROMS, as the first boot makes them.

    roms/<id> for every system of the catalog and the base folders (make_folders in the
    initramfs), and system/retroarch/ from the factory config with the build's language
    (what lume-persist seeds on a card without system/retroarch/). The gamelists come
    after the games are copied: ready_gamelists.
    """
    ids = [s["id"] for s in json.loads(CATALOG.read_text())["systems"]]
    for sid in ids:
        (root / "roms" / sid).mkdir(parents=True, exist_ok=True)
    for name in BASE_FOLDERS:
        (root / name).mkdir(parents=True, exist_ok=True)
    retro = lang.retro_language(language)
    for src in sorted(FACTORY.rglob("*")):
        dest = root / "system" / src.relative_to(FACTORY)
        if src.is_dir():
            dest.mkdir(parents=True, exist_ok=True)
            continue
        dest.parent.mkdir(parents=True, exist_ok=True)
        text = src.read_text()
        if src.name == "retroarch.cfg":
            text = re.sub(r'^user_language = .*$', f'user_language = "{retro}"', text,
                          flags=re.M)
        dest.write_text(text)


def ready_gamelists(root: Path) -> None:
    """An empty gamelist.xml and images/ in roms/<id>/ of the GAMELIST_SYSTEMS of the catalog,
    as the first boot makes them (make_folders in the initramfs). Never over what is there,
    so it runs after copy_roms: a gamelist of the copied set wins."""
    ids = {s["id"] for s in json.loads(CATALOG.read_text())["systems"]}
    for sid in GAMELIST_SYSTEMS:
        folder = root / "roms" / sid
        if sid not in ids:
            continue
        (folder / "images").mkdir(parents=True, exist_ok=True)
        gamelist = folder / "gamelist.xml"
        if not gamelist.exists():
            gamelist.write_text(EMPTY_GAMELIST)


def copy_roms(src: Path, root: Path) -> int:
    """Merge the folder `src` (roms/<system>/, bios/, ... as in var/roms_default/) into a
    mounted ROMS. Never overwrites or deletes; returns the number of files copied."""
    copied = 0
    for path in sorted(src.rglob("*")):
        dest = root / path.relative_to(src)
        if path.is_dir():
            dest.mkdir(parents=True, exist_ok=True)
        elif path.is_file() and not dest.exists():
            dest.parent.mkdir(parents=True, exist_ok=True)
            shutil.copyfile(path, dest)
            copied += 1
    return copied


def _part_node(device: str, n: int) -> str:
    return f"{device}p{n}" if device[-1].isdigit() else f"{device}{n}"


def _mountpoint(node: str) -> str | None:
    for line in Path("/proc/mounts").read_text().splitlines():
        fields = line.split()
        if fields[0] == node:
            return fields[1].replace("\\040", " ")
    return None


def _mount_roms(node: str, wait: float = 5.0) -> str:
    """Mount point of the new ROMS, mounting it if the desktop did not.

    Right after formatting, the desktop (udisks) often automounts the new partition by
    itself; a mount of ours racing with it fails with "already mounted". So: let udev
    settle, take the automount if it shows up, and only then mount it ourselves (a failed
    mount is fine if the automount won the race meanwhile).
    """
    subprocess.run(["udevadm", "settle", "--timeout=10"], check=False, env=_ENV,
                   stdout=subprocess.DEVNULL, stderr=subprocess.DEVNULL)
    deadline = time.monotonic() + wait
    while (mp := _mountpoint(node)) is None and time.monotonic() < deadline:
        time.sleep(0.2)
    if mp is not None:
        return mp
    r = subprocess.run(["udisksctl", "mount", "-b", node, "--no-user-interaction"],
                       capture_output=True, text=True, env=_ENV)
    for _ in range(25):
        if (mp := _mountpoint(node)) is not None:
            return mp
        time.sleep(0.2)
    raise FlashError(f"could not mount {node} to create the folders: "
                     f"{(r.stdout + r.stderr).strip() or 'not mounted'}")


def _create_roms(device: str, img: Path, language: str, roms: Path | None = None) -> None:
    """Partition 2 (exFAT, label ROMS) on the rest of the card, with folders and config."""
    with img.open("rb") as f:
        image_mbr = Mbr.parse(f.read(SECTOR))
    card_sectors = int((Path("/sys/block") / Path(device).name / "size").read_text())
    start, sectors = roms_layout(card_sectors, image_mbr)
    print(f"ROMS: {sectors * SECTOR / 1e9:.1f} GB (sectors {start}+{sectors})")
    subprocess.run(["sudo", "sfdisk", "--append", "--no-reread", "-q", device],
                   input=f"start={start}, size={sectors}, type=7\n", text=True,
                   check=True, env=_ENV)
    _rereadpt(device)
    node = _part_node(device, 2)
    for _ in range(50):
        if Path(node).is_block_device():
            break
        time.sleep(0.1)
    else:
        raise FlashError(f"{node} did not appear after writing the partition table")
    # the desktop may automount the new partition: it must be free while it is formatted
    _unmount(device)
    subprocess.run(["sudo", "mkfs.exfat", "-L", "ROMS", node], check=True,
                   stdout=subprocess.DEVNULL, env=_ENV)
    mp = _mount_roms(node)
    populate_roms(Path(mp), language)
    if roms is not None:
        print(f"ROMS: copied {copy_roms(roms, Path(mp))} file(s) from {roms}")
    ready_gamelists(Path(mp))
    subprocess.run(["sync", "-f", mp], check=False, env=_ENV)
    subprocess.run(["udisksctl", "unmount", "-b", node], check=True,
                   stdout=subprocess.DEVNULL, env=_ENV)
    # read-only check of what was written (the USB reader 14cd:125d once corrupted small
    # writes: a problem shows here, not on the console)
    r = subprocess.run(["sudo", "fsck.exfat", "-n", node], capture_output=True, text=True,
                       env=_ENV)
    if r.returncode != 0:
        raise FlashError(f"ROMS check failed after creating it (fsck.exfat exit "
                         f"{r.returncode}): {r.stdout.strip()} {r.stderr.strip()}")


def find_image(target: ImageTarget, build: str = "latest") -> Path:
    d = images_dir(target) / build
    found = sorted(d.glob(f"{target.name}-*.img.zst")) if d.is_dir() else []
    if len(found) != 1:
        raise FlashError(f"no image in {d} (build it with: uv run lume build {target.name})")
    return found[0]


def find_build(target: ImageTarget, build: str = "latest") -> tuple[Path, Path | None]:
    """(build folder, its .img.zst or None). A console build without .img.zst is written
    from its objects (build-speed D10) when it has the BOOT list and the image parts."""
    from lume_tool import image

    d = images_dir(target) / build
    found = sorted(d.glob(f"{target.name}-*.img.zst")) if d.is_dir() else []
    if len(found) == 1:
        return d.resolve(), d.resolve() / found[0].name
    if (not found and target.name == "console" and (d / image.BOOT_LIST).is_file()
            and (d / image.IMAGE_PARTS).is_file()):
        return d.resolve(), None
    raise FlashError(f"no image in {d} (build it with: uv run lume build {target.name})")


def image_file(build_dir: Path, zst: Path | None) -> Path:
    """The uncompressed image in the cache: the .img.zst unpacked, or the console image
    assembled from the objects of the build."""
    if zst is not None:
        return _decompress(zst)
    from lume_tool import image

    dest = ensure_dir(cache_dir() / "flash") / f"console-{build_dir.name}.img"
    if not dest.exists() or dest.stat().st_mtime < (build_dir / image.BOOT_LIST).stat().st_mtime:
        for old in dest.parent.glob("*.img"):
            old.unlink()
        print(f"assembling the image of {build_dir.name} from its objects")
        try:
            image.assemble_console_image(build_dir, dest.with_suffix(".part"))
        except image.ConsoleImageError as e:
            raise FlashError(str(e)) from None
        dest.with_suffix(".part").replace(dest)
    return dest


def build_language_of(build_dir: Path) -> str:
    """Factory menu language of the build (its build.json), default English."""
    try:
        return json.loads((build_dir / "build.json").read_text()).get("language") or lang.DEFAULT
    except (OSError, ValueError):
        return lang.DEFAULT


def mark_flashed(build_dir: Path) -> None:
    """Point out/images/<image>/flashed at the build just written to a card (`clean` keeps it)."""
    # `latest` is itself a link: resolve it so `flashed` names the real build (P-50)
    real = build_dir.resolve()
    link = real.parent / "flashed"
    link.unlink(missing_ok=True)
    link.symlink_to(real.name)


def sudo_warning(environ=None, euid: int | None = None) -> str | None:
    """A warning when `flash` itself runs under sudo (it already calls sudo for the card)."""
    env = os.environ if environ is None else environ
    euid = os.geteuid() if euid is None else euid
    if euid != 0 and not env.get("SUDO_USER"):
        return None
    return ("warning: running under sudo. Do not put sudo in front of lume flash: it asks "
            "for sudo itself, only for the card. As root, the cache files and the `flashed` "
            "link end up owned by root, which breaks the podman :z relabel in the test "
            "suites and later runs as your user.")


class Progress:
    """One line per stage on the terminal, rewritten in place:

        writing    1.24 / 2.13 GiB   58%   9.8 MB/s   1:31 left

    The count is what really got through (with direct I/O, what reached the card), against
    one total for the whole stage, so it neither freezes on a hidden fsync nor goes past
    the total. Without a terminal (a log), a line every 10 s instead.
    """

    def __init__(self, label: str, total: int, out=None, interval: float = 0.5):
        self.label, self.total, self.count = label, max(total, 1), 0
        self.out = out if out is not None else sys.stderr
        self.tty = hasattr(self.out, "isatty") and self.out.isatty()
        self.interval = interval if self.tty else 10.0
        self.t0 = time.monotonic()
        self.last = 0.0

    def add(self, n: int) -> None:
        self.set(self.count + n)

    def set(self, count: int) -> None:
        self.count = count
        now = time.monotonic()
        if now - self.last >= self.interval:
            self.last = now
            self._show(now)

    def line(self, now: float) -> str:
        unit, div = ("GiB", 2**30) if self.total >= 2**30 else ("MiB", 2**20)
        elapsed = max(now - self.t0, 1e-6)
        rate = self.count / elapsed
        pct = min(100, self.count * 100 // self.total)
        if self.count >= self.total:
            left = f"{int(elapsed) // 60}:{int(elapsed) % 60:02d} total"
        elif rate > 0:
            secs = int((self.total - self.count) / rate)
            left = f"{secs // 60}:{secs % 60:02d} left"
        else:
            left = "-:-- left"
        return (f"{self.label:<11}{self.count / div:6.2f} / {self.total / div:.2f} {unit}"
                f"  {pct:3d}%  {rate / 1e6:5.1f} MB/s  {left}")

    def _show(self, now: float) -> None:
        if self.tty:
            self.out.write("\r" + self.line(now) + "\x1b[K")
        else:
            self.out.write(self.line(now) + "\n")
        self.out.flush()

    def finish(self) -> None:
        now = time.monotonic()
        self.out.write(("\r" if self.tty else "") + self.line(now) + ("\x1b[K\n" if self.tty else "\n"))
        self.out.flush()


def _decompress(zst: Path) -> Path:
    """Decompress into the cache (reused if the same build is already there)."""
    from compression import zstd

    dest = ensure_dir(cache_dir() / "flash") / zst.name.removesuffix(".zst")
    if not dest.exists() or dest.stat().st_mtime < zst.stat().st_mtime:
        for old in dest.parent.glob("*.img"):
            old.unlink()
        tmp = dest.with_suffix(".part")
        # progress over the compressed file: the decompressed size is not known before
        bar = Progress("unpacking", zst.stat().st_size)
        with zst.open("rb") as raw, zstd.open(raw, "rb") as fin, tmp.open("wb") as fout:
            while chunk := fin.read(CHUNK):
                fout.write(chunk)
                bar.set(raw.tell())
        bar.finish()
        tmp.replace(dest)
    return dest


# Direct I/O on the card, both ways (offsets and lengths are whole 512-byte sectors):
# - writing through the page cache filled the global dirty limit (vm.dirty_bytes, 256 MiB on
#   the user's PC for its slow SSD) with pages of a slow USB card, and the kernel then held
#   every process that writes, on any disk (Chrome froze first);
# - reading back through the page cache returned what had just been written, still cached,
#   so the SHA256 check did not read the card (the 14cd:125d reader corrupts writes).
def read_cmd(device: str, offset: int, length: int) -> list[str]:
    return ["sudo", "dd", f"if={device}", "bs=4M", "iflag=direct,skip_bytes,count_bytes",
            f"skip={offset}", f"count={length}", "status=none"]


def write_cmd(device: str, offset: int) -> list[str]:
    """dd that writes its stdin to the card at `offset`: the image goes through a pipe from
    _sudo_write, which counts it for the progress bar (fullblock: whole 4 MiB blocks out of
    the pipe, as direct I/O wants)."""
    return ["sudo", "dd", f"of={device}", "bs=4M", "iflag=fullblock",
            "oflag=direct,seek_bytes", f"seek={offset}", "conv=notrunc,fsync",
            "status=none"]


def _sudo_read(device: str, offset: int, length: int,
               progress: Progress | None = None) -> bytes | str:
    """Read from the device with sudo; return the bytes (short) or the sha256 (long)."""
    cmd = read_cmd(device, offset, length)
    if length <= SECTOR:
        return subprocess.run(cmd, check=True, capture_output=True, env=_ENV).stdout
    h = hashlib.sha256()
    bytes_read = 0
    with subprocess.Popen(cmd, stdout=subprocess.PIPE, env=_ENV) as p:
        assert p.stdout is not None
        while chunk := p.stdout.read(CHUNK):
            bytes_read += len(chunk)
            h.update(chunk)
            if progress is not None:
                progress.add(len(chunk))
    if p.returncode != 0:
        raise FlashError(f"failed to read {device} at {offset}+{length} (exit code {p.returncode})")
    if bytes_read != length:
        raise FlashError(f"read {bytes_read} bytes from {device} at {offset}, expected {length}")
    return h.hexdigest()


def _sudo_write(img: Path, device: str, offset: int, length: int,
                progress: Progress | None = None) -> str:
    """Write [offset, offset + length) of the image to the card; return the sha256 of what
    was sent, so the check needs no second read of the image."""
    h = hashlib.sha256()
    with img.open("rb") as f, subprocess.Popen(write_cmd(device, offset), stdin=subprocess.PIPE,
                                               env=_ENV) as p:
        assert p.stdin is not None
        f.seek(offset)
        left = length
        try:
            while left:
                chunk = f.read(min(CHUNK, left))
                if not chunk:
                    raise FlashError(f"{img} ends before {offset}+{length}")
                p.stdin.write(chunk)
                h.update(chunk)
                left -= len(chunk)
                if progress is not None:
                    progress.add(len(chunk))
        except BrokenPipeError:
            pass                                 # dd stopped: its exit code says why
        finally:
            try:
                p.stdin.close()
            except BrokenPipeError:
                pass
    if p.returncode != 0 or left:
        raise FlashError(f"writing {device} at {offset}+{length} failed (dd exit code "
                         f"{p.returncode}, {left} bytes not written)")
    return h.hexdigest()


# USB card readers known to corrupt cards: the 14cd:125d ("Mass Storage Device") wrote
# its own USB command blocks ("USBC") into small writes (ROMS boot sector, BOOT FSINFO).
BAD_READERS = {("14cd", "125d"): "writes USB commands (\"USBC\") into small writes"}


def usb_reader_ids(device: str, sys_root: Path = Path("/sys")) -> tuple[str, str] | None:
    """(idVendor, idProduct) of the USB device behind a block device, or None (not USB)."""
    node = (sys_root / "block" / Path(device).name / "device").resolve()
    for parent in [node, *node.parents]:
        vendor, product = parent / "idVendor", parent / "idProduct"
        if vendor.is_file() and product.is_file():
            return vendor.read_text().strip().lower(), product.read_text().strip().lower()
        if parent == sys_root:
            break
    return None


def reader_warning(device: str, sys_root: Path = Path("/sys")) -> str | None:
    """Warning text when the card sits in a reader known to corrupt cards."""
    ids = usb_reader_ids(device, sys_root)
    if ids in BAD_READERS:
        return (f"warning: the card reader {ids[0]}:{ids[1]} is known to corrupt cards "
                f"({BAD_READERS[ids]}); use another reader if you can, and check the card "
                f"afterwards (sudo fsck.exfat -n {_part_node(device, 2)})")
    return None


def _check_device(device: str) -> str:
    """A whole, removable disk; return a description for the confirmation."""
    name = Path(device).name
    sys_block = Path("/sys/block") / name
    if not Path(device).is_block_device() or not sys_block.exists():
        raise FlashError(f"{device} is not a whole disk (use /dev/sdX, not /dev/sdX1)")
    if (sys_block / "removable").read_text().strip() != "1":
        raise FlashError(f"{device} is not removable: for safety, only cards and USB readers")
    size = int((sys_block / "size").read_text()) * SECTOR
    model = (sys_block / "device/model").read_text().strip() if (sys_block / "device/model").exists() else "?"
    return f"{device} ({model}, {size / 1e9:.1f} GB)"


def _unmount(device: str) -> None:
    mounted = [line.split()[0] for line in Path("/proc/mounts").read_text().splitlines()
               if line.startswith(device)]
    for part in mounted:
        subprocess.run(["udisksctl", "unmount", "-b", part], check=True, env=_ENV)


def _eject(device: str) -> bool:
    """Safely flush, unmount and power off the device (udisksctl power-off or eject).

    Returns True when the device was powered off or ejected.
    """
    try:
        mounts = [line.split()[1] for line in Path("/proc/mounts").read_text().splitlines()
                  if line.startswith(device)]
        for mp in mounts:
            subprocess.run(["sync", "-f", mp], env=_ENV, check=False)
    except OSError:
        pass
    _unmount(device)
    # extra flush only if sudo needs no password (cached by a flash just before): never
    # prompts. Unmounting and udisksctl power-off already flush everything without root.
    subprocess.run(["sudo", "-n", "blockdev", "--flushbufs", device],
                   stdout=subprocess.DEVNULL, stderr=subprocess.DEVNULL,
                   env=_ENV, check=False)
    subprocess.run(["sync"], env=_ENV, check=False)
    rc = subprocess.run(["udisksctl", "power-off", "-b", device],
                        stdout=subprocess.DEVNULL, stderr=subprocess.DEVNULL,
                        env=_ENV).returncode
    if rc != 0:
        rc = subprocess.run(["eject", device], stdout=subprocess.DEVNULL,
                            stderr=subprocess.DEVNULL, check=False, env=_ENV).returncode
    return rc == 0



def _wipe_disk(device: str, img_size: int) -> None:
    """Wipe old partition tables and stale signatures beyond the image."""
    subprocess.run(["sudo", "wipefs", "-a", device],
                   stdout=subprocess.DEVNULL, stderr=subprocess.DEVNULL,
                   env=_ENV, check=False)
    subprocess.run(
        ["sudo", "dd", "if=/dev/zero", f"of={device}", "bs=4M", "count=4",
         f"seek={img_size}", "oflag=seek_bytes", "conv=notrunc"],
        stdout=subprocess.DEVNULL, stderr=subprocess.DEVNULL,
        env=_ENV, check=False)


def _rereadpt(device: str) -> None:
    """Inform the kernel that the partition table has changed."""
    subprocess.run(["sudo", "blockdev", "--rereadpt", device],
                   stdout=subprocess.DEVNULL, stderr=subprocess.DEVNULL,
                   env=_ENV, check=False)


def flash(target: ImageTarget, device: str, update: bool = False, build: str = "latest",
          yes: bool = False, eject: bool = False, roms: Path | None = None) -> int:
    if roms is not None and update:
        raise FlashError("a folder of games is copied only on a full write (not --update)")
    if warning := sudo_warning():
        print(warning, file=sys.stderr)
    build_dir, zst = find_build(target, build)
    desc = _check_device(device)
    mode = "UPDATE (boot area + BOOT; ROMS kept)" if update else \
        "FULL (erases the whole card, including ROMS, then creates an empty ROMS)"
    source = zst if zst is not None else f"{build_dir} (assembled from out/images/objects)"
    print(f"image: {source}\ncard:  {desc}\nmode:  {mode}")
    if warning := reader_warning(device):
        print(warning)
    if not yes:
        answer = input(f"Type the device name ({Path(device).name}) to confirm: ")
        if answer.strip() != Path(device).name:
            print("cancelled")
            return 1
    img = image_file(build_dir, zst)
    _unmount(device)

    if update:
        with img.open("rb") as f:
            image_mbr = Mbr.parse(f.read(SECTOR))
        card_mbr = Mbr.parse(_sudo_read(device, 0, SECTOR))
        check_update(image_mbr, card_mbr)
        if not card_mbr.has_p2:
            print("note: the card has no ROMS partition yet (it is created on the next boot)")
        regions = update_regions(target)
    else:
        _wipe_disk(device, img.stat().st_size)
        regions = [(0, img.stat().st_size)]

    # sudo asks for the password now, not in the middle of the progress line
    subprocess.run(["sudo", "-v"], check=True, env=_ENV)
    total = sum(length for _, length in regions)
    bar = Progress("writing", total)
    expected = [_sudo_write(img, device, offset, length, bar) for offset, length in regions]
    bar.finish()
    subprocess.run(["sync"], check=True, env=_ENV)

    if not update:
        _rereadpt(device)

    bar = Progress("checking", total)
    for (offset, length), expected_hash in zip(regions, expected):
        actual_hash = _sudo_read(device, offset, length, bar)
        if actual_hash != expected_hash:
            bar.finish()
            raise FlashError(
                f"verification failed at {offset}+{length}: "
                f"expected {expected_hash[:16]}..., got {actual_hash[:16]}...: write it again"
            )
    bar.finish()

    if not update:
        _create_roms(device, img, build_language_of(build_dir), roms)
    mark_flashed(build_dir)

    if eject:
        _eject(device)
        print(f"ok: written, verified and safely ejected ({build_dir.name}).")
    else:
        print(f"ok: written and verified ({build_dir.name}). You can remove the card.")
    return 0


def main_eject(device: str) -> int:
    """`lume eject <device>`: the safe eject of `flash --eject`, on its own (after copying
    games, for example). Only whole removable disks, as `flash`."""
    try:
        desc = _check_device(device)
        if _eject(device):
            print(f"ok: {desc} flushed, unmounted and powered off; you can remove the card.")
            return 0
        print(f"error: {desc} was flushed and unmounted, but could not be powered off "
              f"(udisksctl power-off and eject failed); wait a few seconds before removing it",
              file=sys.stderr)
        return 1
    except (FlashError, subprocess.CalledProcessError) as e:
        print(f"error: {e}", file=sys.stderr)
        return 1


def main_flash(target: ImageTarget, device: str, update: bool, build: str, yes: bool,
               eject: bool = False, roms: Path | None = None) -> int:
    try:
        return flash(target, device, update, build, yes, eject, roms)
    except (FlashError, subprocess.CalledProcessError) as e:
        print(f"error: {e}", file=sys.stderr)
        return 1

