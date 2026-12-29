"""Puts a profile made by train.sh in the package of the GA36's Saturn core.

usage: pack_profile.py FOLDER_OF_GCDA

It writes aports/_pgo/libretro-yabause-armv7.tar.xz, the same bytes beside the APKBUILD, and the
checksum in it. The pkgrel is not changed.
"""

import hashlib
import re
import shutil
import sys
from pathlib import Path

ROOT = Path(__file__).resolve().parents[2]
sys.path.insert(0, str(ROOT / "src"))
from lume_tool import cores_lume as cl  # noqa: E402

UPSTREAM = "libretro-yabause"


def main():
    if len(sys.argv) != 2:
        sys.exit(__doc__)
    folder = Path(sys.argv[1])
    packed = cl.pack_profile(UPSTREAM, "armv7", folder)
    aport = cl.APORTS / UPSTREAM
    shutil.copyfile(packed, aport / packed.name)
    apkbuild = aport / "APKBUILD"
    digest = hashlib.sha512(packed.read_bytes()).hexdigest()
    text, found = re.subn(rf"^[0-9a-f]{{128}}(?=  {re.escape(packed.name)}$)", digest, apkbuild.read_text(), flags=re.M)
    if found != 1:
        sys.exit(f"{found} checksums of {packed.name} in {apkbuild}")
    apkbuild.write_text(text)
    print(f"{packed}: {packed.stat().st_size} bytes, {len(list(folder.glob('*.gcda')))} files")


if __name__ == "__main__":
    main()
