"""Describes the sound that host.c recorded (--wav), a line for each second.

usage: sound.py FILE.wav [--tone HZ] [--every N]

silent: samples of the second that are exactly zero, on both sides
jumps: steps between two samples of more than half of the range, as a broken buffer gives
gaps: runs of 5 ms or more of the same value between loud parts, as a lost buffer gives
With --tone, the part of the energy of each second that is that frequency.
"""

import argparse
import array
import math
import sys
import wave


def seconds(path):
    with wave.open(path) as f:
        assert (f.getnchannels(), f.getsampwidth()) == (2, 2)
        rate = f.getframerate()
        while True:
            data = array.array("h", f.readframes(rate))
            if len(data) < 2 * rate:
                return
            yield rate, data[0::2], data[1::2]


def describe(rate, left, right, tone=None):
    peak = max(max(map(abs, left)), max(map(abs, right)))
    rms = math.sqrt(sum(x * x for x in left) / rate)
    silent = sum(1 for a, b in zip(left, right) if a == 0 and b == 0)
    jumps = sum(1 for a, b in zip(left, left[1:]) if abs(b - a) > 32768)
    gaps = run = 0
    for i in range(1, rate):
        if left[i] == left[i - 1]:
            run += 1
            continue
        before = left[max(0, i - run - 45):i - run]
        if run >= rate // 200 and before and max(map(abs, before)) > 1000 and abs(left[i]) > 1000:
            gaps += 1
        run = 0
    share = None
    if tone:
        step = 2 * math.pi * tone / rate
        mean = sum(left) / rate
        re = sum((x - mean) * math.cos(i * step) for i, x in enumerate(left))
        im = sum((x - mean) * math.sin(i * step) for i, x in enumerate(left))
        energy = sum((x - mean) ** 2 for x in left)
        share = 2 * (re * re + im * im) / rate / energy if energy else 0.0
    return {"peak": peak, "rms": rms, "silent": silent, "jumps": jumps, "gaps": gaps, "tone": share}


def main():
    parser = argparse.ArgumentParser(description=__doc__.split("\n")[0])
    parser.add_argument("file")
    parser.add_argument("--tone", type=float)
    parser.add_argument("--every", type=int, default=1, help="print one second of each N")
    args = parser.parse_args()
    total = jumps = gaps = heard = 0
    for rate, left, right in seconds(args.file):
        d = describe(rate, left, right, args.tone)
        if total % args.every == 0:
            tone = "" if d["tone"] is None else f", tone {d['tone']:.3f}"
            print(f"{total:5d} s: peak {d['peak']:5d}, rms {d['rms']:7.1f}, silent {d['silent']:5d}, "
                  f"jumps {d['jumps']}, gaps {d['gaps']}{tone}")
        total += 1
        jumps += d["jumps"]
        gaps += d["gaps"]
        heard += d["peak"] > 100
    print(f"total: {total} s, {heard} s with sound, {jumps} jumps, {gaps} gaps")
    return 0


if __name__ == "__main__":
    sys.exit(main())
