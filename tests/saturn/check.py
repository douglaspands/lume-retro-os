"""Reads what run.sh wrote: the sound file, the speed lines, the memory and the threads.

    python tests/saturn/check.py <output folder> [<output folder to compare the sound with>]
"""

import array
import re
import sys
from pathlib import Path

RATE = 44100
CHANNELS = 2


def seconds_of_sound(path):
    """Per second: (rms, share of zero samples, largest step between two samples of a channel)."""
    data = array.array("h")
    raw = path.read_bytes()
    data.frombytes(raw[: len(raw) // 4 * 4])
    out = []
    step = RATE * CHANNELS
    for start in range(0, len(data) - step + 1, step):
        left = data[start : start + step : 2]
        rms = (sum(x * x for x in left) / len(left)) ** 0.5
        zeros = sum(1 for x in left if x == 0) / len(left)
        jump = max(abs(a - b) for a, b in zip(left, left[1:]))
        out.append((rms, zeros, jump))
    return out


def report(folder):
    log = (folder / "log.txt").read_text(errors="replace")
    stats = [
        {k: int(v) for k, v in re.findall(r"(\w+)=(-?\d+)", line)}
        for line in log.splitlines()
        if line.startswith("LUME-SATURN-STATS")
    ]
    print(f"== {folder}")
    for line in log.splitlines():
        if line.startswith(("LUME-SATURN-CORE", "PROBE thread", "EXIT", "yabasanshiro:")):
            print(line)
    if stats:
        shown = sum(s["fps"] for s in stats)
        skipped = sum(s["skip"] for s in stats)
        std = stats[-1]["std"]
        print(
            f"frames shown={shown} skipped={skipped} emulated_seconds={(shown + skipped) / std:.0f} "
            f"wall_seconds={len(stats)} underruns={stats[-1]['under']}"
        )
    rss = [int(x) for x in re.findall(r"rss_kb=(\d+)", log)]
    if rss:
        half = rss[len(rss) // 2]
        print(f"memory_kb first={rss[0]} middle={half} last={rss[-1]} peak={max(rss)}")
    sound = folder / "sound.raw"
    if sound.exists():
        rows = seconds_of_sound(sound)
        heard = [r for r in rows if r[0] > 50]
        print(f"sound seconds={len(rows)} with_signal={len(heard)}")
        if heard:
            print(
                f"  rms mean={sum(r[0] for r in heard) / len(heard):.0f} max={max(r[0] for r in heard):.0f} "
                f"zero_samples={sum(r[1] for r in heard) / len(heard):.3f}"
            )


if __name__ == "__main__":
    if len(sys.argv) < 2:
        sys.exit(__doc__)
    for name in sys.argv[1:]:
        report(Path(name))
