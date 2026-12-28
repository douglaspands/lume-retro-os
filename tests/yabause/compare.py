"""Compares the frame logs of two runs of the host (host.c, --log).

usage: compare.py LOG_A LOG_B [--need picture,sound,ram]

Prints, for each column, how many frames differ and the first one. Exits with 1
if a column named in --need (default: all) differs or the runs have different
lengths.
"""

import argparse
import sys

COLUMNS = ("size", "picture", "sound", "ram")


def read(path):
    frames = []
    with open(path, encoding="ascii") as log:
        for line in log:
            number, size, *values = line.split()
            frames.append((int(number), size, *(v.split("=")[1] for v in values)))
    return frames


def compare(a, b):
    """{column: [frames that differ]}"""
    result = {}
    for i, column in enumerate(COLUMNS, start=1):
        result[column] = [x[0] for x, y in zip(a, b) if x[i] != y[i]]
    return result


def main(argv=None):
    parser = argparse.ArgumentParser()
    parser.add_argument("a")
    parser.add_argument("b")
    parser.add_argument("--need", default=",".join(COLUMNS))
    args = parser.parse_args(argv)
    a, b = read(args.a), read(args.b)
    bad = len(a) != len(b)
    if bad:
        print(f"lengths differ: {len(a)} and {len(b)} frames")
    for column, frames in compare(a, b).items():
        if not frames:
            print(f"{column}: the same in {min(len(a), len(b))} frames")
            continue
        print(f"{column}: {len(frames)} frames differ, the first is {frames[0]}")
        bad |= column in args.need.split(",")
    return int(bad)


if __name__ == "__main__":
    sys.exit(main())
