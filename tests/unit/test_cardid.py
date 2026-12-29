"""lume-cardid: the fingerprint of the ROMS card read past the kernel caches (game-experience-
tuning D11, task 9.3). Tested on synthetic exFAT images built here, byte by byte."""

import hashlib
import re
import shutil
import struct
import subprocess
from pathlib import Path

import pytest

from lume_tool.paths import REPO_ROOT

APORT = REPO_ROOT / "aports/lume-cardid"
CC = shutil.which("cc") or shutil.which("gcc")

SECT = 512
SPC_SHIFT = 3                       # 8 sectors: 4 KiB clusters
CLUSTER = SECT << SPC_SHIFT
FAT_OFF = 24                        # sectors
HEAP_OFF = 64                       # sectors
COUNT = 64                          # clusters
EOC = 0xFFFFFFFF


def _boot_sector() -> bytes:
    b = bytearray(SECT)
    b[0:3] = b"\xeb\x76\x90"
    b[3:11] = b"EXFAT   "
    struct.pack_into("<QQIIIIIIHH", b, 64, 0, HEAP_OFF + COUNT * (CLUSTER // SECT), FAT_OFF, 8,
                     HEAP_OFF, COUNT, 4, 0x1234, 0x0100, 0)
    b[108], b[109], b[110] = 9, SPC_SHIFT, 1
    b[510:512] = b"\x55\xaa"
    return bytes(b)


def _entry_set(name: str, first: int, length: int, *, directory=False, nofat=True,
               mtime=0x5A6B7C8D, mtime_cs=42, deleted=False) -> bytes:
    names = [name[i:i + 15] for i in range(0, len(name), 15)]
    f = bytearray(32)
    f[0] = 0x05 if deleted else 0x85
    f[1] = 1 + len(names)
    struct.pack_into("<H", f, 4, 0x10 if directory else 0x20)
    struct.pack_into("<I", f, 12, mtime)
    f[21] = mtime_cs
    s = bytearray(32)
    s[0] = 0x40 if deleted else 0xC0
    s[1] = 0x01 | (0x02 if nofat else 0)
    s[3] = len(name)
    struct.pack_into("<Q", s, 8, length)
    struct.pack_into("<I", s, 20, first)
    struct.pack_into("<Q", s, 24, length)
    out = bytes(f) + bytes(s)
    for part in names:
        n = bytearray(32)
        n[0] = 0x41 if deleted else 0xC1
        n[2:2 + 2 * len(part)] = part.encode("utf-16-le")
        out += bytes(n)
    return out


class Card:
    """A small exFAT volume: bitmap in cluster 2, root in 4 (chained to 9 when asked), the
    logs folder in 5, the counter file in 6."""

    def __init__(self, path: Path):
        self.path = path
        self.img = bytearray((HEAP_OFF + COUNT * (CLUSTER // SECT)) * SECT)
        self.img[0:SECT] = _boot_sector()
        self.used = set()

    def off(self, cluster: int) -> int:
        return (HEAP_OFF + (cluster - 2) * (CLUSTER // SECT)) * SECT

    def fat(self, cluster: int, value: int):
        struct.pack_into("<I", self.img, FAT_OFF * SECT + 4 * cluster, value)

    def put(self, cluster: int, data: bytes):
        self.img[self.off(cluster):self.off(cluster) + len(data)] = data
        self.used.add(cluster)

    def bitmap(self):
        bm = bytearray(COUNT // 8)
        for c in self.used:
            bm[(c - 2) // 8] |= 1 << ((c - 2) % 8)
        self.img[self.off(2):self.off(2) + len(bm)] = bm

    def standard(self, counter=b"204\n", boot_cluster=6, root_chain=False, logs_name="logs",
                 logs_nofat=True):
        bm_entry = bytearray(32)
        bm_entry[0] = 0x81
        struct.pack_into("<IQ", bm_entry, 20, 2, COUNT // 8)
        self.used.update({2, 3})
        self.fat(2, EOC)
        self.fat(3, EOC)
        logs = _entry_set(logs_name, 5, CLUSTER, directory=True, nofat=logs_nofat)
        root = bytes(bm_entry) + _entry_set("roms", 10, CLUSTER, directory=True)
        if root_chain:
            # the first cluster full of deleted entries: logs is found in the second one (FAT)
            root += _entry_set("old", 11, 0, deleted=True)
            while len(root) < CLUSTER:
                root += b"\x05" + bytes(31)                 # deleted entries up to the end

            self.put(4, root)
            self.put(9, logs)
            self.fat(4, 9)
            self.fat(9, EOC)
        else:
            self.put(4, root + logs)
            self.fat(4, EOC)
        if not logs_nofat:
            self.fat(5, EOC)
        self.put(5, _entry_set("events.log", 7, 100) + _entry_set(".boot", boot_cluster, len(counter)))
        self.put(boot_cluster, counter)
        self.bitmap()
        return self

    def save(self) -> Path:
        self.path.write_bytes(bytes(self.img))
        return self.path


def test_aport_is_built_for_every_console_listed_and_checksummed():
    apkbuild = (APORT / "APKBUILD").read_text()
    assert re.search(r'^arch="x86_64 armv7 aarch64"$', apkbuild, re.M)
    digest = hashlib.sha512((APORT / "cardid.c").read_bytes()).hexdigest()
    assert f"{digest}  cardid.c" in apkbuild
    assert "lume-cardid" in (REPO_ROOT / "rootfs/packages.txt").read_text().split()


def test_source_and_comments_are_in_english():
    text = (APORT / "cardid.c").read_text() + (APORT / "APKBUILD").read_text()
    assert not any(ord(c) > 127 for c in text)


@pytest.fixture(scope="module")
def cardid(tmp_path_factory) -> Path:
    if CC is None:
        pytest.skip("no C compiler")
    out = tmp_path_factory.mktemp("cardid") / "lume-cardid"
    r = subprocess.run([CC, "-Wall", "-Wextra", "-Werror", "-o", str(out), str(APORT / "cardid.c")],
                       capture_output=True, text=True)
    assert r.returncode == 0, r.stderr
    return out


def _run(cardid: Path, *args: str) -> subprocess.CompletedProcess:
    return subprocess.run([str(cardid), *args], capture_output=True, text=True)


def _line(cardid: Path, *args: Path | str) -> str:
    r = _run(cardid, *map(str, args))
    assert r.returncode == 0, r.stderr
    return r.stdout


def test_reads_the_counter_its_entry_and_the_bitmap(cardid, tmp_path):
    img = Card(tmp_path / "card").standard().save()
    before = img.read_bytes()
    out = _line(cardid, img)
    assert re.fullmatch(r"boot=204 at=6:4:5a6b7c8d\.42 bitmap=[0-9a-f]{16}\n", out), out
    assert img.read_bytes() == before                          # read-only


def test_the_same_card_gives_the_same_line(cardid, tmp_path):
    a = _line(cardid, Card(tmp_path / "a").standard().save())
    b = _line(cardid, Card(tmp_path / "b").standard().save())
    assert a == b


def test_a_boot_elsewhere_changes_the_line_even_with_the_old_cluster_intact(cardid, tmp_path):
    # the other console rewrote .boot by temp + rename: a new cluster with 205, the old cluster
    # freed but still holding 204 (exFAT does not clear it). A read by the old entry would say
    # "unchanged"; the tool follows the entry on the card.
    before = _line(cardid, Card(tmp_path / "a").standard().save())
    card = Card(tmp_path / "b").standard(counter=b"205\n", boot_cluster=8)
    card.put(6, b"204\n")
    card.used.discard(6)
    card.bitmap()
    after = _line(cardid, card.save())
    assert after.startswith("boot=205 at=8:4:") and after != before


def test_the_counter_alone_changes_the_line(cardid, tmp_path):
    a = _line(cardid, Card(tmp_path / "a").standard().save())
    b = _line(cardid, Card(tmp_path / "b").standard(counter=b"215\n").save())
    assert a.split()[0] == "boot=204" and b.split()[0] == "boot=215"


def test_the_bitmap_alone_changes_the_line(cardid, tmp_path):
    a = Card(tmp_path / "a").standard()
    b = Card(tmp_path / "b").standard()
    b.used.add(40)                                             # a PC copied a file
    b.bitmap()
    la, lb = _line(cardid, a.save()), _line(cardid, b.save())
    assert la.split()[:2] == lb.split()[:2] and la != lb


def test_a_root_directory_on_a_fat_chain_and_deleted_entries(cardid, tmp_path):
    out = _line(cardid, Card(tmp_path / "card").standard(root_chain=True).save())
    assert out.startswith("boot=204 at=6:4:")


def test_a_folder_on_a_fat_chain_and_names_without_case(cardid, tmp_path):
    out = _line(cardid, Card(tmp_path / "card").standard(logs_name="LOGS", logs_nofat=False).save())
    assert out.startswith("boot=204 at=6:4:")


def test_a_missing_counter_is_a_dash(cardid, tmp_path):
    img = Card(tmp_path / "card").standard().save()
    out = _line(cardid, img, "logs/.nothing")
    assert re.fullmatch(r"boot=- at=- bitmap=[0-9a-f]{16}\n", out)
    assert _line(cardid, img, "nofolder/.boot").startswith("boot=- at=- ")


def test_not_exfat_or_missing_is_status_1(cardid, tmp_path):
    junk = tmp_path / "junk"
    junk.write_bytes(bytes(8192))
    assert _run(cardid, str(junk)).returncode == 1
    assert _run(cardid, str(tmp_path / "missing")).returncode == 1
    short = tmp_path / "short"
    short.write_bytes(_boot_sector())                          # cut after the boot sector
    assert _run(cardid, str(short)).returncode == 1


# --- card 2 (second-card D12): exFAT and FAT32, with .lume-card -------------------------------

MARK = b"version 1\nid 3f9c0a17be52d846\ncount 42\n"


def _card2_exfat(path: Path, mark=MARK, save=b"old save", mtime=0x5A6B7C8D, more=(), flags=0, serial=0x1234,
                 boot=b"204\n", deep_mtime=0x5A6B7C8D) -> Path:
    c = Card(path)
    struct.pack_into("<I", c.img, 100, serial)
    struct.pack_into("<H", c.img, 106, flags)
    bm = bytearray(32)
    bm[0] = 0x81
    struct.pack_into("<IQ", bm, 20, 2, COUNT // 8)
    c.used.update({2, 3, *more})
    root = bytes(bm) + _entry_set("roms", 10, CLUSTER, directory=True)
    root += _entry_set("saves", 11, CLUSTER, directory=True) + _entry_set("logs", 14, CLUSTER, directory=True)
    if mark is not None:
        root += _entry_set(".lume-card", 6, len(mark))
        c.put(6, mark)
    c.put(4, root)
    c.fat(4, EOC)
    c.put(10, b"")
    c.put(11, _entry_set("a folder with a long name", 12, CLUSTER, directory=True))
    c.put(12, _entry_set("one.srm", 13, len(save), mtime=mtime) + _entry_set("deep", 15, CLUSTER, directory=True))
    c.put(13, save)
    c.put(14, _entry_set(".boot", 16, len(boot)))
    c.put(16, boot)
    c.put(15, _entry_set("two.srm", 17, 4, mtime=deep_mtime))
    c.put(17, b"save")
    c.bitmap()
    return c.save()


def _fat_entry(short: str, first: int, size: int, *, directory=False, long: str | None = None, mtime=0x1234) -> bytes:
    out = b""
    if long:
        units = long.encode("utf-16-le")
        units += b"\0\0" if len(long) % 13 else b""
        units += b"\xff" * (-len(units) % 26)
        parts = [units[i:i + 26] for i in range(0, len(units), 26)]
        for n in range(len(parts), 0, -1):
            e = bytearray(32)
            e[0] = n | (0x40 if n == len(parts) else 0)
            e[11] = 0x0F
            p = parts[n - 1]
            e[1:11], e[14:26], e[28:32] = p[:10], p[10:22], p[22:26]
            out += bytes(e)
    s = bytearray(32)
    s[:11] = short.encode().ljust(11)
    s[11] = 0x10 if directory else 0x20
    struct.pack_into("<HHHHI", s, 20, first >> 16, mtime, 0x5A6B, first & 0xFFFF, size)
    return out + bytes(s)


def _card2_fat32(path: Path, mark=MARK, mtime=0x1234, dirty=0, free=40, extra_fat=(), label=b"GAMES      ") -> Path:
    reserved, fat_sectors, spc = 32, 1, 2
    heap = reserved + 2 * fat_sectors
    img = bytearray((heap + 60 * spc) * SECT)
    img[82:90], img[71:82] = b"FAT32   ", label
    struct.pack_into("<HBHB", img, 11, SECT, spc, reserved, 2)
    struct.pack_into("<II", img, 32, len(img) // SECT, fat_sectors)
    struct.pack_into("<I", img, 44, 2)
    struct.pack_into("<H", img, 48, 1)
    img[65] = dirty
    img[510:512] = b"\x55\xaa"
    struct.pack_into("<I", img, SECT + 488, free)

    def put(cluster: int, data: bytes, nxt=0x0FFFFFFF):
        off = (heap + (cluster - 2) * spc) * SECT
        img[off:off + len(data)] = data
        struct.pack_into("<I", img, reserved * SECT + 4 * cluster, nxt)

    # the root takes two clusters, chained by the FAT: .lume-card and saves are in the second one
    root = _fat_entry("GAMES", 0, 0)[:11] + b"\x08" + bytes(20)
    root += (b"\xe5" + bytes(31)) * (spc * SECT // 32 - 1)
    put(2, root, 9)
    entries = _fat_entry("SAVES", 5, 0, directory=True) + _fat_entry("ROMS", 6, 0, directory=True)
    if mark is not None:
        entries += _fat_entry("LUME-C~1", 7, len(mark), long=".lume-card")
        put(7, mark)
    put(9, entries)
    dots = _fat_entry(".", 5, 0, directory=True) + _fat_entry("..", 0, 0, directory=True)
    put(5, dots + _fat_entry("NES", 8, 0, directory=True))
    put(8, dots + _fat_entry("AGAME~1 SRM", 10, 8, long="a game with a long name.srm", mtime=mtime))
    put(10, b"the save")
    for c in extra_fat:
        put(c, b"")
    path.write_bytes(bytes(img))
    return path


CARD2 = [_card2_exfat, _card2_fat32]


def _fields(cardid: Path, img: Path) -> dict[str, str]:
    return dict(f.split("=") for f in _line(cardid, "--card2", str(img)).split())


@pytest.mark.parametrize("make", CARD2)
def test_card2_line(cardid, tmp_path, make):
    img = make(tmp_path / "a")
    before = img.read_bytes()
    out = _line(cardid, "--card2", str(img))
    fs = "exfat" if make is _card2_exfat else "fat32"
    assert re.fullmatch(rf"fs={fs} id=3f9c0a17be52d846 count=42( (vol|alloc|tree)=[0-9a-f]{{16}}){{3}}\n", out), out
    assert out == _line(cardid, "--card2", str(make(tmp_path / "b")))
    assert img.read_bytes() == before


@pytest.mark.parametrize("make", CARD2)
def test_card2_mounted_by_another_lume_console(cardid, tmp_path, make):
    a = _fields(cardid, make(tmp_path / "a"))
    b = _fields(cardid, make(tmp_path / "b", mark=MARK.replace(b"42", b"43")))
    assert (a.pop("count"), b.pop("count")) == ("42", "43") and a == b


@pytest.mark.parametrize("make", CARD2)
def test_card2_a_save_written_over_with_the_same_size_and_place(cardid, tmp_path, make):
    # a PC, or a console with the card in slot 1: only the time in the folder of the save changes
    a, b = _fields(cardid, make(tmp_path / "a")), _fields(cardid, make(tmp_path / "b", mtime=0x4321))
    assert a.pop("tree") != b.pop("tree") and a == b


def test_card2_a_folder_two_levels_down_and_the_boot_counter_count(cardid, tmp_path):
    a = _fields(cardid, _card2_exfat(tmp_path / "a"))
    assert _fields(cardid, _card2_exfat(tmp_path / "b", deep_mtime=1))["tree"] != a["tree"]
    assert _fields(cardid, _card2_exfat(tmp_path / "c", boot=b"1205\n"))["tree"] != a["tree"]


def test_card2_a_file_copied_by_a_pc(cardid, tmp_path):
    for make, more in ((_card2_exfat, {"more": (40,)}), (_card2_fat32, {"extra_fat": (40,)}), (_card2_fat32, {"free": 39})):
        a, b = _fields(cardid, make(tmp_path / "a")), _fields(cardid, make(tmp_path / "b", **more))
        assert a.pop("alloc") != b.pop("alloc") and a == b


def test_card2_the_dirty_flag_alone_is_no_change_and_another_volume_is(cardid, tmp_path):
    for make, dirty, other in ((_card2_exfat, {"flags": 2}, {"serial": 9}), (_card2_fat32, {"dirty": 1}, {"label": b"OTHER      "})):
        a = _fields(cardid, make(tmp_path / "a"))
        assert _fields(cardid, make(tmp_path / "b", **dirty)) == a
        assert _fields(cardid, make(tmp_path / "c", **other))["vol"] != a["vol"]


@pytest.mark.parametrize("make", CARD2)
@pytest.mark.parametrize("mark", [None, b"", b"version 2\nid 3f9c0a17be52d846\ncount 42\n", b"version 1\nid 3f9c\ncount 42\n",
                                  b"version 1\nid 3f9c0a17be52d846\ncount 042\n", b"version 1\nid 3f9c0a17be52d846\n",
                                  b"version 1\nid 3f9c0a17be52d846\ncount 1234567890\n"])
def test_card2_without_a_valid_identity(cardid, tmp_path, make, mark):
    f = _fields(cardid, make(tmp_path / "a", mark=mark))
    assert (f["id"], f["count"]) == ("-", "-")


def test_card2_unreadable_or_another_file_system_is_status_1(cardid, tmp_path):
    junk = tmp_path / "junk"
    junk.write_bytes(bytes(8192))
    r = _run(cardid, "--card2", str(junk))
    assert (r.returncode, r.stdout) == (1, "") and "neither exFAT nor FAT32" in r.stderr
    assert _run(cardid, "--card2", str(tmp_path / "missing")).returncode == 1
    for make in CARD2:
        whole = make(tmp_path / "a").read_bytes()
        for size in (4096, 33 * SECT, 40 * SECT):
            cut = tmp_path / "cut"
            cut.write_bytes(whole[:size])
            r = _run(cardid, "--card2", str(cut))
            assert (r.returncode, r.stdout) == (1, ""), (make, size)


def test_card2_a_chain_that_loops_or_points_nowhere_ends(cardid, tmp_path):
    img = _card2_fat32(tmp_path / "a")
    data = bytearray(img.read_bytes())
    struct.pack_into("<I", data, 32 * SECT + 4 * 9, 2)          # root: 2 -> 9 -> 2 ...
    img.write_bytes(bytes(data))
    assert _run(cardid, "--card2", str(img)).returncode == 0
    struct.pack_into("<I", data, 32 * SECT + 4 * 2, 0x0ABCDEF0)
    img.write_bytes(bytes(data))
    assert _fields(cardid, img)["id"] == "-"


@pytest.mark.parametrize("args", [[], ["-x"], ["a", "b", "c"], ["--shutdown"], ["--card2"], ["--sync"]])
def test_bad_arguments_are_status_2(cardid, args):
    r = _run(cardid, *args)
    assert r.returncode == 2 and "usage" in r.stderr


def test_shutdown_outside_exfat_fails_cleanly(cardid, tmp_path):
    r = _run(cardid, "--shutdown", str(tmp_path))
    assert r.returncode == 1 and "shutdown of" in r.stderr


def test_sync_of_a_folder(cardid, tmp_path):
    assert _run(cardid, "--sync", str(tmp_path)).returncode == 0
    r = _run(cardid, "--sync", str(tmp_path / "none"))
    assert r.returncode == 3 and "none" in r.stderr


@pytest.mark.parametrize("err, text", [("EIO", "error"), ("ENOSPC", "No space left")])
def test_sync_tells_of_a_lost_write(cardid, tmp_path, err, text):
    """syncfs of the libc replaced by one that fails: the answer busybox `sync -f` drops."""
    src = tmp_path / "fail.c"
    src.write_text(f"#include <errno.h>\nint syncfs(int fd) {{ (void)fd; errno = {err}; return -1; }}\n")
    lib = tmp_path / "fail.so"
    subprocess.run([CC, "-shared", "-fPIC", "-o", str(lib), str(src)], check=True)
    r = subprocess.run([str(cardid), "--sync", str(tmp_path)], capture_output=True, text=True,
                       env={"LD_PRELOAD": str(lib), "LC_ALL": "C"})
    assert r.returncode == 1 and "sync of" in r.stderr and text in r.stderr


def test_reads_bypass_the_page_cache():
    src = (APORT / "cardid.c").read_text()
    assert "O_DIRECT" in src and "posix_memalign" in src
