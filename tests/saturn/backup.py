"""Lists the saves in the backup memory file of the emulator (.yabasanshiro/backup.bin).

    python tests/saturn/backup.py <backup.bin>

The memory is on the odd bytes only. Blocks of 64 bytes: the first one is the signature, a save
starts with 80 00 00 00, then 11 bytes of name, language, 10 of comment, date and size.
"""

import hashlib
import sys
from pathlib import Path

SIGNATURE = b"BackUpRam Format"


def saves(raw):
    data = raw[1::2]
    if data[: len(SIGNATURE)] != SIGNATURE:
        raise ValueError("not formatted")
    # the internal memory has blocks of 64 bytes, a larger one has them larger
    size = 64
    while data[size : size + 16] == SIGNATURE:
        size *= 2
    found = []
    for at in range(0, len(data), 64):
        if data[at : at + 4] == b"\x80\x00\x00\x00":
            name = data[at + 4 : at + 15].rstrip(b"\0").decode("ascii", "replace")
            length = int.from_bytes(data[at + 30 : at + 34], "big")
            found.append((name, length))
    return found


if __name__ == "__main__":
    if len(sys.argv) != 2:
        sys.exit(__doc__)
    raw = Path(sys.argv[1]).read_bytes()
    print(f"bytes={len(raw)} sha256={hashlib.sha256(raw).hexdigest()[:16]}")
    for name, length in saves(raw):
        print(f"save {name} bytes={length}")
