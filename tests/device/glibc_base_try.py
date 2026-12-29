"""Open the first port with another glibc base, without installing it (gpu-driver-tuning 1.5).

    .venv/bin/python tests/device/glibc_base_try.py --console ga36 --base glibc-armhf.squashfs --shots DIR

The new base goes to RAM and is mounted over the slot file of the installed one; the slot manifest is not
changed, so both files need the same size. The port runs on a copy of its folder in RAM: its files on the
card are not written. Runs the installed base first, then the new one. For each it says which base the
port sees, the graphics libraries it loaded, the time from Start to the program, whether it still runs
after --seconds, and takes a picture. Everything is unmounted at the end.
"""
from __future__ import annotations

import argparse
import re
import subprocess
import sys
import time
from pathlib import Path

REPO = Path(__file__).resolve().parents[2]
sys.path[:0] = [str(REPO / "src"), str(REPO / "tests/device")]
from lume_tool import dev  # noqa: E402
from lume_tool.dev_game import GameDriver  # noqa: E402

from msx_check import HOSTS  # noqa: E402

WORK = "/run/lume-glibc-try"


class Console:
    def __init__(self, host: str) -> None:
        self.host = host
        self.driver = GameDriver(self.sh, lambda keys: dev.cmd_keys(host, keys, 80, 80))

    def sh(self, script: str) -> str:
        return dev.run_capture(self.host, script)

    def send(self, data: bytes, path: str) -> None:
        subprocess.run(dev.ssh_argv(self.host, f"cat > {path} && chmod 644 {path}"), input=data, check=True)

    def mounted(self, path: str) -> bool:
        return self.sh(f"grep -c ' {path} ' /proc/mounts || true").strip() != "0"

    def bind(self, source: str, path: str) -> None:
        self.sh(f"mount --bind {source} {path}")
        if not self.mounted(path):
            raise RuntimeError(f"{path}: the mount did not take")

    def unbind(self, path: str) -> None:
        if self.mounted(path):
            self.sh(f"umount -l {path}")
        if self.mounted(path):
            raise RuntimeError(f"{path}: still mounted")


def libraries(maps: str) -> list[str]:
    """The graphics and SDL libraries that the program mapped."""
    names = {line.split("/")[-1] for line in maps.splitlines() if "/" in line}
    return sorted(n for n in names if re.match(r"lib(gallium|EGL_mesa|GLESv2|SDL|vulkan|gbm)", n))


def try_base(c: Console, name: str, program: str, seconds: int, shots: Path | None) -> bool:
    print(f"base {name}", flush=True)
    c.driver.open("ports", 1)
    start = time.monotonic()
    pid = ""
    while not pid and time.monotonic() - start < 40:
        pid = c.sh(f"pidof {program} || true").split(" ")[0].strip()
    if not pid:
        print("   the program did not start; the end of the frontend log:")
        print(c.sh("grep -aE 'port-run|lume-glibc|error|not found' /var/log/frontend.log | tail -n 8 || true"))
        return False
    print(f"   program after {time.monotonic() - start:.1f} s", flush=True)
    time.sleep(seconds)
    alive = c.sh(f"[ -d /proc/{pid} ] && echo yes || echo no").strip() == "yes"
    if alive:
        base = f"/proc/{pid}/root/opt/lume-glibc"
        print("   base: " + c.sh(f"tr '\\n' ' ' < {base}/VERSION || true").strip()[:300])
        print("   driver: " + c.sh(f"find {base}/ -name 'libgallium-*' -exec sha256sum {{}} + | cut -c 1-16 || true").strip())
        print("   loaded: " + ", ".join(libraries(c.sh(f"cat /proc/{pid}/maps"))))
        if shots:
            dev.cmd_shot(c.host, shots / f"port-{name}.png")
    print(f"   after {seconds} s: {'running' if alive else 'ENDED BY ITSELF'}", flush=True)
    c.driver.close()
    end = time.monotonic() + 30
    while time.monotonic() < end and c.sh(f"pidof {program} || true").strip():
        time.sleep(1)
    left = c.sh(f"pidof {program} || true").strip()
    print("   DID NOT CLOSE" if left else "   closed", flush=True)
    return alive and not left


def main() -> int:
    ap = argparse.ArgumentParser(description=__doc__, formatter_class=argparse.RawDescriptionHelpFormatter)
    ap.add_argument("--console", choices=("ga36", "r36s"), required=True)
    ap.add_argument("--base", type=Path, required=True)
    ap.add_argument("--port", default="apotris", help="folder of the first port of the list")
    ap.add_argument("--program", help="its program (default: Apotris of this console)")
    ap.add_argument("--seconds", type=int, default=15)
    ap.add_argument("--shots", type=Path)
    args = ap.parse_args()
    program = args.program or ("Apotris.armhf" if args.console == "ga36" else "Apotris.aarch64")
    c = Console(HOSTS[args.console])
    folder = f"/storage/roms/ports/{args.port}"
    boot = f"/boot/{args.console}"
    slot = f"{boot}/" + c.sh(f"grep -m 1 '^slot glibc ' {boot}/SLOTS").split()[2]
    if c.sh(f"pidof retroarch {program} || true").strip() or c.sh(f"[ -e {WORK} ] && echo yes || true").strip():
        raise SystemExit("the console is in use: nothing was done")
    if int(c.sh(f"stat -c %s {slot}")) != args.base.stat().st_size:
        raise SystemExit("the two bases have different sizes: the slot manifest would refuse the new one")
    if args.shots:
        args.shots.mkdir(parents=True, exist_ok=True)
    files = f"find {folder} -type f -exec stat -c '%n %s %Y' {{}} + | sort | sha256sum"
    before = c.sh(files)
    ok = False
    try:
        c.sh(f"mkdir -p {WORK} && chmod 755 {WORK} && touch {WORK}/start && cp -a {folder} {WORK}/port")
        c.send(args.base.read_bytes(), f"{WORK}/base")
        c.bind(f"{WORK}/port", folder)
        ok = try_base(c, "installed", program, args.seconds, args.shots)
        c.bind(f"{WORK}/base", slot)
        ok = try_base(c, "new", program, args.seconds, args.shots) and ok
    finally:
        c.unbind(slot)
        c.unbind(folder)
        print("the port's files on the card are the same" if c.sh(files) == before else "THE PORT'S FILES CHANGED")
        print("other files written on the card:", c.sh(
            f"find /storage -newer {WORK}/start -type f -not -path '/storage/logs/*' | head -n 20").split("\n")[:-1])
        c.sh(f"rm -rf {WORK}")
        print("mounts of the base left: " + c.sh("grep -c glibc /proc/mounts || true").strip())
    return 0 if ok else 1


if __name__ == "__main__":
    raise SystemExit(main())
