"""Compare the per-frame machine hashes of a lockstep run (n64link_harness).

usage: compare.py <outdir>
Prints, for every client, how many lockstep frames it shares with the host,
how many hashes are equal, and the first frames that differ.
"""

import sys
from pathlib import Path


def load(path: Path) -> tuple[dict[tuple[int, int], str], int]:
    lock: dict[tuple[int, int], str] = {}
    free = 0
    for line in path.read_text().splitlines():
        kind, epoch, frame, h = line.split()
        if kind == "L":
            lock[(int(epoch), int(frame))] = h
        else:
            free += 1
    return lock, free


def main() -> int:
    out = Path(sys.argv[1])
    host, host_free = load(out / "trace-0.txt")
    print(f"host: {len(host)} lockstep frames, {host_free} free frames, "
          f"epochs {sorted({e for e, _ in host})}")
    bad = 0
    for trace in sorted(out.glob("trace-[1-9].txt")):
        peer, free = load(trace)
        shared = sorted(set(host) & set(peer))
        diff = [k for k in shared if host[k] != peer[k]]
        bad += len(diff)
        print(f"{trace.name}: {len(peer)} lockstep frames, {free} free frames, "
              f"{len(shared)} shared with the host, {len(shared) - len(diff)} equal, "
              f"{len(diff)} different; first different: {diff[:5]}, last: {diff[-3:]}")
    return 1 if bad else 0


if __name__ == "__main__":
    sys.exit(main())
