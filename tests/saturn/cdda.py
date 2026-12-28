"""Looks for the audio tracks of the disc (written by cdda.c) in the sound of a run.

    python tests/saturn/cdda.py <sound.raw> <folder of the tracks> [step in seconds, default 5]

For a fifth of a second of the recording every step, prints the track and the place in it that match
best, with the correlation: near 1 the CD audio is played as it is on the disc, sound effects
bring it down, and noise or swapped bytes stay near 0.
"""

import sys
from pathlib import Path

import numpy as np

RATE = 44100
CUT = 4  # samples averaged, enough for music and 4 times faster


def load(path):
    data = np.fromfile(path, dtype="<i2")
    left = data[: len(data) // 2 * 2 : 2].astype(np.float64)
    left = left[: len(left) // CUT * CUT].reshape(-1, CUT).mean(axis=1)
    return left


def best_match(window, track):
    """Highest normalised correlation of window anywhere in track, and its position."""
    n = len(window)
    size = 1 << int(np.ceil(np.log2(len(track) + n)))
    w = window - window.mean()
    corr = np.fft.irfft(np.fft.rfft(track, size) * np.conj(np.fft.rfft(w, size)), size)[: len(track) - n + 1]
    ones = np.concatenate(([0.0], np.cumsum(track)))
    squares = np.concatenate(([0.0], np.cumsum(track * track)))
    mean = (ones[n:] - ones[:-n]) / n
    energy = np.maximum(squares[n:] - squares[:-n] - n * mean * mean, 1e-9)
    norm = np.sqrt(energy) * np.sqrt((w * w).sum())
    score = np.where(energy > n * 100, corr / np.maximum(norm, 1e-9), 0)
    at = int(score.argmax())
    return float(score[at]), at


def main():
    if len(sys.argv) < 3:
        sys.exit(__doc__)
    sound = load(sys.argv[1])
    tracks = {p.stem: load(p) for p in sorted(Path(sys.argv[2]).glob("track*.raw"))}
    step = float(sys.argv[3]) if len(sys.argv) > 3 else 5
    rate = RATE // CUT
    n = rate // 5
    for start in range(0, len(sound) - n, int(step * rate)):
        window = sound[start : start + n]
        if window.std() < 30:
            continue
        found = [(*best_match(window, t), name) for name, t in tracks.items() if len(t) > n]
        score, at, name = max(found)
        print(f"{start / rate:7.1f} s  {name} at {at / rate:6.1f} s  correlation {score:.2f}")


if __name__ == "__main__":
    main()
