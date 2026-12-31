"""The copies between cards on real exFAT and FAT32 (openspec second-card 6.9), without a console.

A small virtual machine with the kernel of this PC, a busybox and the Rust tests. Its two cards are image
files made here: no device of the PC is opened, and nothing needs privileges.

    .venv/bin/python tests/card/realfs_vm.py WORK_DIR SHELL_DIR TEST_BINARY...

SHELL_DIR has `busybox` and `ld-musl-x86_64.so.1`. The binary `realfs-*` also runs with the power cut at
each step of a move and of a removal.
"""

import re
import shutil
import subprocess
import sys
from pathlib import Path

REPO = Path(__file__).resolve().parents[2]
RELEASE = subprocess.run(["uname", "-r"], capture_output=True, text=True, check=True).stdout.strip()
MODULES = Path("/lib/modules") / RELEASE / "kernel/fs"
MOUNT = "uid=0,gid=0,fmask=0022,dmask=0022,noatime,errors=remount-ro"

INIT = """#!/bin/busybox sh
B=/bin/busybox
$B mount -t proc p /proc
$B mount -t sysfs s /sys
$B mount -t devtmpfs d /dev
$B mount -t tmpfs t /tmp
for m in exfat fat vfat; do $B insmod /mod/$m.ko; done
for n in 1 2; do
	d=/dev/vda; [ $n = 1 ] || d=/dev/vdb
	$B mount -t exfat -o MOUNT $d /cards/$n 2>/dev/null || $B mount -t vfat -o MOUNT,utf8 $d /cards/$n || echo "VM: card $n not mounted"
done
$B grep /cards /proc/mounts
export LUME_TEST_CARDS=/cards TMPDIR=/cards/1/tmp PATH=/bin
$B mkdir -p $TMPDIR
for w in $($B cat /proc/cmdline); do case $w in LUME_*) export "$w" ;; esac; done
cd REPO/lume/lume-index
for t in /t/*; do
	case "$($B basename $t):${LUME_TEST_CUT:-}" in
	realfs*:?*) set -- a_real_cut ;;
	*:?*) continue ;;
	lume_core*) set -- cardjob savecopy states gamefiles --skip delete_refuses_anything_outside ;; # links, which no card has
	*) set -- ;;
	esac
	$t --nocapture --test-threads=1 "$@"
	echo "VM: $($B basename $t) exit $?"
done
$B umount /cards/1 /cards/2 || echo "VM: not unmounted"
$B poweroff -f
""".replace("MOUNT", MOUNT).replace("REPO", str(REPO))


def libraries(binary: Path) -> set[Path]:
    out = subprocess.run(["ldd", str(binary)], capture_output=True, text=True, check=True).stdout
    return {Path(p) for p in re.findall(r"(/\S+) \(0x", out)}


def make_initramfs(work: Path, shell: Path, tests: list[Path]) -> Path:
    root = work / "initramfs"
    shutil.rmtree(root, ignore_errors=True)
    for d in ["bin", "lib", "mod", "t", "proc", "sys", "dev", "tmp", "cards/1", "cards/2"]:
        (root / d).mkdir(parents=True)
    shutil.copy(shell / "busybox", root / "bin/busybox")
    shutil.copy(shell / "ld-musl-x86_64.so.1", root / "lib/ld-musl-x86_64.so.1")
    for m in ["exfat/exfat", "fat/fat", "fat/vfat"]:
        data = subprocess.run(["xz", "-dc", str(MODULES / f"{m}.ko.xz")], capture_output=True, check=True).stdout
        (root / "mod" / f"{Path(m).name}.ko").write_bytes(data)
    for t in tests:
        shutil.copy(t, root / "t" / t.name)
        for lib in libraries(t):
            to = root / str(lib).lstrip("/")
            to.parent.mkdir(parents=True, exist_ok=True)
            shutil.copy(lib, to)
    share = "aports/lume-games/files/usr/share/lume"
    shutil.copytree(REPO / share, root / str(REPO).lstrip("/") / share, symlinks=True)
    (root / str(REPO).lstrip("/") / "lume/lume-index").mkdir(parents=True)
    # the path of the tests goes through the crate of the catalog
    (root / str(REPO).lstrip("/") / "lume/lume-core").mkdir(parents=True)
    (root / "init").write_text(INIT)
    (root / "init").chmod(0o755)
    names = b"\0".join(str(p.relative_to(root)).encode() for p in sorted(root.rglob("*")))
    out = work / "initramfs.cpio"
    with out.open("wb") as f:
        subprocess.run(["cpio", "--null", "-o", "-H", "newc", "--quiet"], cwd=root, input=names, stdout=f, check=True)
    return out


def make_card(path: Path, fs: str, mib: int) -> None:
    path.unlink(missing_ok=True)
    with path.open("wb") as f:
        f.truncate(mib << 20)
    tool = ["mkfs.exfat", "-q", "-L", "ROMS"] if fs == "exfat" else ["mkfs.vfat", "-F", "32", "-n", "ROMS"]
    subprocess.run([*tool, str(path)], check=True, stdout=subprocess.DEVNULL)


def boot(work: Path, cards: list[Path], *words: str) -> str:
    drives = [w for c in cards for w in ("-drive", f"file={c},format=raw,if=virtio,cache=writeback")]
    cmd = ["qemu-system-x86_64", "-enable-kvm", "-cpu", "host", "-m", "1024", "-smp", "2", "-nographic", "-no-reboot", "-nic", "none",
           "-kernel", f"/boot/vmlinuz-{RELEASE}", "-initrd", str(work / "initramfs.cpio"),
           "-append", " ".join(["console=ttyS0", "quiet", "panic=-1", *words]), *drives]
    out = subprocess.run(cmd, capture_output=True, text=True, errors="replace", timeout=600, stdin=subprocess.DEVNULL)
    return out.stdout + out.stderr


def checked(card: Path, fs: str) -> bool:
    tool = ["fsck.exfat", "-n"] if fs == "exfat" else ["fsck.vfat", "-n"]
    return subprocess.run([*tool, str(card)], capture_output=True).returncode == 0


def main() -> int:
    work, shell, tests = Path(sys.argv[1]).resolve(), Path(sys.argv[2]).resolve(), [Path(t).resolve() for t in sys.argv[3:]]
    work.mkdir(parents=True, exist_ok=True)
    make_initramfs(work, shell, tests)
    bad = 0
    for kinds in [("exfat", "exfat"), ("exfat", "vfat"), ("vfat", "exfat")]:
        cards = [work / f"card{n}.img" for n in (1, 2)]
        for c, k in zip(cards, kinds):
            make_card(c, k, 256)
        out = boot(work, cards)
        (work / f"suite-{'-'.join(kinds)}.log").write_text(out)
        ok = "FAILED" not in out and out.count("exit 0") == len(tests) and "not mounted" not in out
        clean = all(checked(c, k) for c, k in zip(cards, kinds))
        print(f"{'/'.join(kinds)}: tests {'ok' if ok else 'FAILED'}, file systems {'clean' if clean else 'DIRTY'}")
        bad += not (ok and clean)
        for c, k in zip(cards, kinds):
            make_card(c, k, 64 if k == "exfat" else 128)
        first = boot(work, cards, "LUME_TEST_CUT=now", "LUME_TEST_COPY=1")
        after = boot(work, cards, "LUME_TEST_CUT=after", "LUME_TEST_COPY=1")
        ok = "sysrq: Resetting" in first and "exit 0" in after
        if not ok:
            bad += 1
            (work / f"copy-{'-'.join(kinds)}.log").write_text(first + "\n=====\n" + after)
        print(f"  a kept copy with folders, cut right after it: {'ok' if ok else 'FAILED'}")
        for mode in [(), ("LUME_TEST_REMOVE=1",)]:
            at = repaired = 0
            while True:
                for c, k in zip(cards, kinds):
                    make_card(c, k, 64 if k == "exfat" else 128)
                first = boot(work, cards, f"LUME_TEST_CUT={at}", *mode)
                after = boot(work, cards, "LUME_TEST_CUT=after", *mode)
                if "Later(ReadOnlyFilesystem)" in after and "vfat" in kinds:
                    # a FAT32 that was cut is mounted without a check, and the kernel may close it: nothing is
                    # lost, and the job ends after the card is repaired (on a PC)
                    repaired += 1
                    for c, k in zip(cards, kinds):
                        if k == "vfat":
                            subprocess.run(["fsck.vfat", "-a", str(c)], capture_output=True)
                    after += "\n===== repaired\n" + (again := boot(work, cards, "LUME_TEST_CUT=after", *mode))
                    lost = "whole on one card" in after
                    after = after if lost else again
                good = "exit 0" in after and ("ALL DONE" in first or "sysrq: Resetting" in first)
                if not good:
                    bad += 1
                    (work / f"cut-{'-'.join(kinds)}-{len(mode)}-{at}.log").write_text(first + "\n=====\n" + after)
                    print(f"  {'removal' if mode else 'move'} cut at {at}: FAILED")
                if "ALL DONE" in first or at > 80:
                    break
                at += 1
            print(f"  {'removal' if mode else 'move'}: {at} real cuts" + (f", {repaired} ended after a repair of the FAT32" if repaired else ""))
    print("ok" if not bad else f"{bad} FAILED")
    return bad != 0


if __name__ == "__main__":
    raise SystemExit(main())
