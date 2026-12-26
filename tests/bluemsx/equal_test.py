"""neogeo-pocket-core 5.1: the blueMSX core on 32-bit and 64-bit ARM, frame by frame.

Builds the core in the builder image of each architecture (the ARM ones under qemu-user), runs
tests/bluemsx/equal_test.c in each and compares the traces. No console, no proprietary file.

    .venv/bin/python tests/bluemsx/equal_test.py --tarball <blueMSX source> [--out cache/tmp/equal]
        [--frames 3000] [--cases "msx2 coleco"] [--stages build,run,cross,checks] [--patch <file>]

The stages are the ones of equal_test.sh; `run` also prints the comparison. It takes about half an
hour, most of it under qemu. The exit status is 0 only when everything is equal.
"""

import argparse
import subprocess
import sys
import zlib
from pathlib import Path

REPO = Path(__file__).resolve().parents[2]
ARCHES = ("armv7", "aarch64", "x86_64")
CASES = "cbios-msx cbios-msx2 cbios-msx2+ msx msx2 msx2+ coleco msx-disk"


def container(arch, stage, args):
    command = ["podman", "run", "--rm", "--network=none", "-v", f"{REPO}:/repo:ro,z",
               "-v", f"{args.out}:/out:z", "-v", f"{args.tarball.parent}:/dist:ro",
               "-e", f"TARBALL=/dist/{args.tarball.name}", "-e", f"FRAMES={args.frames}",
               "-e", f"CASES={args.cases}"]
    if args.patch:
        command += ["-e", f"EXTRA_PATCH=/repo/{args.patch.resolve().relative_to(REPO)}"]
    command += [f"localhost/lume-builder:3.25-{arch}", "sh", "/repo/tests/bluemsx/equal_test.sh", stage]
    print(f"== {arch}: {stage}", flush=True)
    return subprocess.run(command).returncode


def compare(args):
    """The traces of the three architectures, and the size of the states."""
    failed = 0
    for case in args.cases.split():
        traces = {a: (args.out / a / f"{case}.trace").read_text().splitlines() for a in ARCHES}
        for arch in ("aarch64", "x86_64"):
            pairs = [(one.split(), two.split()) for one, two in zip(traces["armv7"], traces[arch])]
            wrong = [sum(one[k] != two[k] for one, two in pairs) for k in (1, 2, 3)]
            states = sum(one[3] != "0" * 16 for one, _ in pairs)
            pictures = len({one[1] for one, _ in pairs})
            bad = any(wrong) or len(pairs) != args.frames
            failed |= bad
            print(f"{'FAIL' if bad else 'ok  '} {case}: armv7 and {arch}: {len(pairs)} frames ({pictures} "
                  f"different pictures), {states} states; picture {wrong[0]}, sound {wrong[1]}, "
                  f"state {wrong[2]} differ")
        end = (args.out / "armv7" / f"{case}.end").read_bytes()
        print(f"     state: {len(end)} bytes used of {1 << 22}, {len(zlib.compress(end, 1))} compressed (zlib 1)")
    return failed


def main():
    parser = argparse.ArgumentParser(description=__doc__.splitlines()[0])
    parser.add_argument("--tarball", type=Path, required=True)
    parser.add_argument("--out", type=Path, default=REPO / "cache/tmp/equal")
    parser.add_argument("--frames", type=int, default=3000)
    parser.add_argument("--cases", default=CASES)
    parser.add_argument("--stages", default="build,run,cross,checks")
    parser.add_argument("--patch", type=Path, help="one more patch, after the ones of the aport")
    args = parser.parse_args()
    args.out = args.out.resolve()
    args.tarball = args.tarball.resolve()
    args.out.mkdir(parents=True, exist_ok=True)
    failed = 0
    for stage in args.stages.split(","):
        for arch in ("x86_64",) if stage == "checks" else ARCHES:
            status = container(arch, stage, args)
            if status and stage in ("build", "run"):
                sys.exit(f"{stage} failed on {arch}")
            failed |= status
        if stage == "run":
            failed |= compare(args)
    print("DIFFERENT" if failed else "EQUAL")
    sys.exit(bool(failed))


if __name__ == "__main__":
    main()
