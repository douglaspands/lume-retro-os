"""Is the save state of a core the same on armv7 and aarch64, game by game?

    .venv/bin/python -I tools/core-ab-harness/state_scan.py <staterun dir> <core32.so> <core64.so>
        <roms folder> [<roms folder> ...] [--frames N] [--timeout S] [--out DIR]

For each game (EXTS, of each folder; a BIOS such as neogeo.zip is skipped; a core that does not open
a .zip by itself, such as Genesis Plus GX, needs the game out of it, or it runs garbage),
one clean run of each build under the QEMU, in the lume-builder:3.25-<arch> containers: an empty
system folder per run (a core writes the NVRAM of a game there and the next run would start from
it), the state at frame N, then compared byte for byte. <staterun dir> holds staterun-armv7 and
staterun-aarch64 (built from staterun.c in each container). The output names the games by their
position only; the states stay in --out (default cache/tmp/state-scan), out of git.

Verdicts: SAME, DIFF (same size, bytes differ: a pointer value in the state), SIZE (another
size: a pointer-sized field or struct), NOT OPENED (the core refuses the romset), TIMEOUT.
Used for lume-link 11.10 (fbalpha2012_lume, patches 0001-0007).
"""
from __future__ import annotations

import argparse
import shutil
import subprocess
from concurrent.futures import ThreadPoolExecutor
from pathlib import Path

ARCHES = ("armv7", "aarch64")
BIOS = {"neogeo.zip", "pgm.zip", "decocass.zip", "isgsm.zip", "nmk004.zip", "skns.zip"}
EXTS = {".zip", ".7z", ".chd", ".cue", ".md", ".sms", ".32x", ".sfc", ".nes", ".gb", ".gbc", ".gba"}


def games(folders: list[Path]) -> list[Path]:
    return [p for f in folders for p in sorted(f.iterdir())
            if p.suffix.lower() in EXTS and p.name.lower() not in BIOS]


def run(arch: str, so: Path, staterun: Path, rom: Path, out: Path, tag: str, frames: int,
        timeout: int) -> tuple[str, int]:
    sysdir = out / f"sys-{tag}-{arch}"
    shutil.rmtree(sysdir, ignore_errors=True)
    sysdir.mkdir(parents=True)
    state = out / f"{tag}-{arch}.state"
    state.unlink(missing_ok=True)
    name = f"state-scan-{tag}-{arch}"
    cmd = ["podman", "run", "--rm", "--name", name, "--security-opt", "label=disable",
           "-v", f"{out}:/out", "-v", f"{so.parent}:/core:ro", "-v", f"{staterun}:/bin2:ro",
           "-v", f"{rom.parent}:/roms:ro", f"localhost/lume-builder:3.25-{arch}",
           f"/bin2/staterun-{arch}", f"/core/{so.name}", f"/roms/{rom.name}", f"/out/{sysdir.name}",
           "save", str(frames), "60", f"/out/{state.name}"]
    try:
        res = subprocess.run(cmd, capture_output=True, text=True, timeout=timeout)
    except subprocess.TimeoutExpired:
        subprocess.run(["podman", "stop", "-t", "2", name], capture_output=True)
        return "", -2
    line = next((l for l in res.stdout.splitlines() if l.startswith("STATERUN")), "")
    return line, state.stat().st_size if state.exists() else -1


def verdict(out: Path, tag: str, a: tuple[str, int], b: tuple[str, int]) -> str:
    (la, sa), (lb, sb) = a, b
    if -2 in (sa, sb):
        return "TIMEOUT"
    if sa <= 0 or sb <= 0:
        return "NOT OPENED"
    if sa != sb:
        return f"SIZE {sa} vs {sb}"
    x = (out / f"{tag}-armv7.state").read_bytes()
    y = (out / f"{tag}-aarch64.state").read_bytes()
    diff = [i for i, (p, q) in enumerate(zip(x, y)) if p != q]
    av = "same" if la.split(" end=")[0] == lb.split(" end=")[0] else "DIFFER"
    return ("SAME" if not diff else f"DIFF {len(diff)} bytes from {diff[0]}") + f", picture+sound {av}"


def main() -> int:
    ap = argparse.ArgumentParser(description=__doc__.split("\n\n")[0])
    ap.add_argument("staterun", type=Path)
    ap.add_argument("core32", type=Path)
    ap.add_argument("core64", type=Path)
    ap.add_argument("folders", type=Path, nargs="+")
    ap.add_argument("--frames", type=int, default=300)
    ap.add_argument("--timeout", type=int, default=300)
    ap.add_argument("--out", type=Path, default=Path("cache/tmp/state-scan"))
    args = ap.parse_args()
    out = args.out.resolve()
    out.mkdir(parents=True, exist_ok=True)
    cores = {"armv7": args.core32.resolve(), "aarch64": args.core64.resolve()}
    bad = 0
    with ThreadPoolExecutor(2) as ex:
        for i, rom in enumerate(games([f.resolve() for f in args.folders]), 1):
            tag = f"game-{i}"
            jobs = [ex.submit(run, a, cores[a], args.staterun.resolve(), rom, out, tag,
                              args.frames, args.timeout) for a in ARCHES]
            v = verdict(out, tag, jobs[0].result(), jobs[1].result())
            bad += v.startswith(("SIZE", "DIFF"))
            print(f"{tag:9s} {rom.parent.name:10s} {v}", flush=True)
    return 1 if bad else 0


if __name__ == "__main__":
    raise SystemExit(main())
