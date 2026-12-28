"""Looks for each picture of a run in a denser series of another run of the same script.

    python tests/saturn/same_picture.py <run> <denser run> [frames around, default 150]

Two runs do not show the same emulated frame at the same count, so pictures of equal number
differ by the phase of the animation. A picture that is in the other run, a few frames before or
after, was drawn from the same state. Prints the smallest share of pixels that differ by more
than 8 levels, and the distance in frames where it was found.
"""

import sys
from pathlib import Path

import numpy as np
from PIL import Image


def load(path):
    # one sample per Saturn pixel is enough: the output is an enlarged 320x224 or 352x240
    return np.asarray(Image.open(path).convert("RGB"))[1::3, 1::3].astype(np.int16)


def main():
    if len(sys.argv) < 3:
        sys.exit(__doc__)
    around = int(sys.argv[3]) if len(sys.argv) > 3 else 150
    dense = {int(p.stem[1:]): p for p in Path(sys.argv[2]).glob("f*.png")}
    cache = {}
    last = max(dense)
    for path in sorted(Path(sys.argv[1]).glob("f*.png")):
        frame = int(path.stem[1:])
        if frame > last:
            break
        picture = load(path)
        best = (101.0, 0)
        for n in sorted((n for n in dense if abs(n - frame) <= around), key=lambda n: abs(n - frame)):
            if n not in cache:
                cache[n] = load(dense[n])
            diff = float((np.abs(picture - cache[n]).max(axis=2) > 8).mean() * 100)
            best = min(best, (diff, n - frame))
            if diff == 0:
                break
        print(f"frame {frame}: {best[0]:.2f}% differs, {best[1]:+d} frames, spread {picture.std():.0f}")


if __name__ == "__main__":
    main()
