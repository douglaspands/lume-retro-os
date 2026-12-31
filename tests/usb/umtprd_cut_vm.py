"""A file sent by MTP over one of the same name, with the power cut at each step (openspec second-card 2.6).

A small virtual machine with the kernel of this PC and a card that is an image file made here: no device of
the PC is opened, and nothing needs privileges. `guard-cut` comes from tests/usb/test_umtprd.sh with a
folder mounted at /cut.

    .venv/bin/python tests/usb/umtprd_cut_vm.py WORK_DIR BUSYBOX_DIR GUARD_CUT
"""

import shutil
import subprocess
import sys
from pathlib import Path

REPO = Path(__file__).resolve().parents[2]
sys.path.insert(0, str(REPO / "tests/card"))
from realfs_vm import MODULES, MOUNT, boot, make_card  # noqa: E402

INIT = f"""#!/bin/busybox sh
B=/bin/busybox
$B mount -t proc p /proc
$B mount -t sysfs s /sys
$B mount -t devtmpfs d /dev
$B mount -t tmpfs t /run
for m in exfat fat vfat; do $B insmod /mod/$m.ko; done
$B mount -t exfat -o {MOUNT} /dev/vda /card 2>/dev/null || $B mount -t vfat -o {MOUNT},utf8 /dev/vda /card || echo "VM: not mounted"
for w in $($B cat /proc/cmdline); do case $w in CUT=*) /bin/guard-cut "${{w#CUT=}}"; echo "VM: exit $?" ;; esac; done
$B poweroff -f
"""


def make_initramfs(work: Path, shell: Path, guard: Path) -> None:
    root = work / "initramfs"
    shutil.rmtree(root, ignore_errors=True)
    for d in ["bin", "lib", "mod", "proc", "sys", "dev", "run", "roms", "card"]:
        (root / d).mkdir(parents=True)
    shutil.copy(shell / "busybox", root / "bin/busybox")
    shutil.copy(shell / "ld-musl-x86_64.so.1", root / "lib/ld-musl-x86_64.so.1")
    shutil.copy(guard, root / "bin/guard-cut")
    for m in ["exfat/exfat", "fat/fat", "fat/vfat"]:
        data = subprocess.run(["xz", "-dc", str(MODULES / f"{m}.ko.xz")], capture_output=True, check=True).stdout
        (root / "mod" / f"{Path(m).name}.ko").write_bytes(data)
    (root / "init").write_text(INIT)
    (root / "init").chmod(0o755)
    names = b"\0".join(str(p.relative_to(root)).encode() for p in sorted(root.rglob("*")))
    with (work / "initramfs.cpio").open("wb") as f:
        subprocess.run(["cpio", "--null", "-o", "-H", "newc", "--quiet"], cwd=root, input=names, stdout=f, check=True)


def main() -> int:
    work, shell, guard = (Path(a).resolve() for a in sys.argv[1:4])
    work.mkdir(parents=True, exist_ok=True)
    make_initramfs(work, shell, guard)
    card, bad = work / "card.img", 0
    for fs in ("exfat", "vfat"):
        for at in ("folder", *range(20)):
            make_card(card, fs, 64 if fs == "exfat" else 128)
            first = boot(work, [card], f"CUT={at}")
            after = boot(work, [card], "CUT=after")
            answered = "ANSWERED 2001" in first
            found = next((ln.split()[1] for ln in after.splitlines() if ln.startswith("AFTER ")), "nothing said")
            ok = "sysrq: Resetting" in first and (found == "new" if answered else at != "folder" and found in ("old", "new"))
            when = "after a file in new folders" if at == "folder" else "after the answer" if answered else f"at step {at}"
            print(f"{'ok  ' if ok else 'FAIL'} {fs}, cut {when}: the file is {found}", flush=True)
            if not ok:
                bad += 1
                (work / f"cut-{fs}-{at}.log").write_text(first + "\n=====\n" + after)
            if answered and at != "folder":
                break
        else:
            bad += 1
            print(f"FAIL {fs}: the copy never ended")
    print("all passed" if not bad else f"{bad} FAILED")
    return bad != 0


if __name__ == "__main__":
    raise SystemExit(main())
