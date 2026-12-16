"""`lume discs chd`: disc images to CHD with zstd (psp-n64-portmaster 8.5).

The format the user picked on 2026-12-16 after the GA36 measurement (ISO, CSO, CHD zstd and CHD
lzma loaded and ran the same; CHD zstd is the smallest with the lightest decompression):

- DVD images (PSP): `.iso`, `.cso` (unpacked first with `ciso`) and DVD `.chd` become
  `chdman createdvd -c zstd`;
- CD images (PS1, Sega CD, PC Engine CD...): `.cue`, `.gdi` and CD `.chd` become
  `chdman createcd -c cdzs,cdfl` (zstd for the data, FLAC for the CD audio tracks);
- every result is checked with `chdman verify` (the SHA1 of the whole disc inside the CHD) and a
  failed one is deleted.

Readers checked in the sources the image builds: PPSSPP from 1.17 (CHD; the PSP versions before
it need the ISO or the CSO), pcsx_rearmed (PS1) and genesis_plus_gx (Sega CD), whose libchdr
carries the zstd decoder.

The tools run in a container (`localhost/lume-discs`, Debian with mame-tools and ciso), built
once on the first use: nothing is installed on the PC. Sources are never changed: the CHDs go to
--out, or, with --in-place, next to the source, which is deleted only after the CHD verified
(a `.cue` takes its `.bin` files with it). Prints sizes and counts, never reads a game.

usage: lume discs chd PATH... (--out DIR | --in-place)
"""
from __future__ import annotations

import argparse
import shlex
import subprocess
import sys
from dataclasses import dataclass
from pathlib import Path

IMAGE = "localhost/lume-discs"
BASE = "docker.io/library/debian:trixie-slim"
CONTAINERFILE = (f"FROM {BASE}\n"
                 "RUN apt-get update -qq && DEBIAN_FRONTEND=noninteractive apt-get install -y -qq "
                 "mame-tools ciso >/dev/null && rm -rf /var/lib/apt/lists/*\n")
DVD = {".iso", ".cso"}
CD = {".cue", ".gdi"}
KINDS = DVD | CD | {".chd"}


class DiscsError(Exception):
    pass


@dataclass(frozen=True)
class Job:
    src: Path     # the source on the PC
    out: Path     # the CHD to write on the PC
    replace: bool  # delete the source (and the .bin files of a .cue) once the CHD verified


def sources(paths: list[Path]) -> list[Path]:
    """The disc images named or found (one folder level) in `paths`, sorted; a `.bin` alone is
    not a disc (its `.cue` is), and the CHDs a `.cue` or `.iso` beside them already became are
    not taken twice."""
    found: list[Path] = []
    for p in paths:
        if p.is_dir():
            found += [f for f in sorted(p.iterdir()) if f.is_file() and f.suffix.lower() in KINDS]
        elif p.is_file() and p.suffix.lower() in KINDS:
            found.append(p)
        elif p.exists():
            raise DiscsError(f"{p}: not a disc image ({', '.join(sorted(KINDS))})")
        else:
            raise DiscsError(f"{p}: not found")
    stems = {(f.parent, f.stem) for f in found if f.suffix.lower() != ".chd"}
    return [f for f in dict.fromkeys(found)
            if not (f.suffix.lower() == ".chd" and (f.parent, f.stem) in stems)]


def plan(srcs: list[Path], out: Path | None, in_place: bool) -> list[Job]:
    """One job per source. With --out the CHD keeps the source's name; in place, a `.chd`
    source is rewritten through a temporary name."""
    if (out is None) == (not in_place):
        raise DiscsError("give --out DIR or --in-place")
    jobs = []
    for s in srcs:
        dest = (out / f"{s.stem}.chd") if out else s.with_suffix(".chd")
        if out and dest.resolve() == s.resolve():
            raise DiscsError(f"{s}: --out is the source's own folder; use --in-place")
        jobs.append(Job(s, dest, in_place))
    return jobs


def _q(p: str) -> str:
    return shlex.quote(p)


def job_script(src: str, tmp: str) -> str:
    """The container's shell for one source (paths inside the container): writes `tmp` and
    verifies it; exit 0 only when the CHD verified."""
    ext = Path(src).suffix.lower()
    s, t = _q(src), _q(tmp)
    if ext == ".iso":
        make = f"chdman createdvd -c zstd -i {s} -o {t} -f"
    elif ext == ".cso":
        iso = _q(tmp + ".iso")
        make = f"ciso 0 {s} {iso} >/dev/null && chdman createdvd -c zstd -i {iso} -o {t} -f ; rc=$? ; rm -f {iso} ; [ $rc = 0 ]"
    elif ext in CD:
        make = f"chdman createcd -c cdzs,cdfl -i {s} -o {t} -f"
    elif ext == ".chd":
        cue, b, iso = _q(tmp + ".cue"), _q(tmp + ".bin"), _q(tmp + ".iso")
        make = (f"if chdman info -i {s} | grep -q \"Metadata: *Tag='CH\\(T2\\|TR\\|CD\\|GD\\)'\" ; then "
                f"chdman extractcd -i {s} -o {cue} -ob {b} -f >/dev/null && "
                f"chdman createcd -c cdzs,cdfl -i {cue} -o {t} -f ; rc=$? ; rm -f {cue} {b} ; "
                f"else chdman extractdvd -i {s} -o {iso} -f >/dev/null && "
                f"chdman createdvd -c zstd -i {iso} -o {t} -f ; rc=$? ; rm -f {iso} ; fi ; [ $rc = 0 ]")
    else:
        raise DiscsError(f"{src}: not a disc image")
    return f"( {make} ) >/dev/null 2>&1 && chdman verify -i {t} 2>&1 | grep -q 'verification successful'"


def _cue_bins(cue: Path) -> list[Path]:
    """The `.bin` files a `.cue` names (FILE "x.bin" BINARY), next to it."""
    bins = []
    for line in cue.read_text(errors="replace").splitlines():
        parts = shlex.split(line, posix=True) if line.strip().upper().startswith("FILE") else []
        if len(parts) >= 2:
            bins.append(cue.parent / parts[1])
    return bins


def _ensure_image(podman: str) -> None:
    if subprocess.run([podman, "image", "exists", IMAGE]).returncode == 0:
        return
    print(f"discs: building the {IMAGE} container image (once)", flush=True)
    from lume_tool.paths import cache_dir
    context = cache_dir() / "discs-image"  # an empty build context
    context.mkdir(parents=True, exist_ok=True)
    r = subprocess.run([podman, "build", "--platform", "linux/amd64", "-t", IMAGE, "-f", "-",
                        str(context)], input=CONTAINERFILE.encode())
    if r.returncode != 0:
        raise DiscsError("could not build the container image")


def _mb(n: int) -> str:
    return f"{n / 1048576:.0f} MB"


def convert(jobs: list[Job], podman: str = "podman", threads: int = 4, out=print) -> int:
    """Runs every job in one container per job (the source folder read-only, the output folder
    writable); returns the number of failures."""
    _ensure_image(podman)
    failures = 0
    before = after = 0
    for j in jobs:
        j.out.parent.mkdir(parents=True, exist_ok=True)
        tmp_name = f".{j.out.stem}.lume-tmp.chd"
        script = job_script(f"/in/{j.src.name}", f"/out/{tmp_name}")
        r = subprocess.run([podman, "run", "--rm", "--platform", "linux/amd64", "--cpus", str(threads),
                            "-v", f"{j.src.parent.resolve()}:/in:ro,z",
                            "-v", f"{j.out.parent.resolve()}:/out:z",
                            IMAGE, "sh", "-c", script])
        tmp = j.out.parent / tmp_name
        if r.returncode != 0 or not tmp.is_file():
            tmp.unlink(missing_ok=True)
            out(f"FAIL {j.src.name}: conversion or verification failed; source kept")
            failures += 1
            continue
        size_src = j.src.stat().st_size + (sum(b.stat().st_size for b in _cue_bins(j.src) if b.is_file())
                                            if j.src.suffix.lower() == ".cue" else 0)
        if j.replace:
            extra = _cue_bins(j.src) if j.src.suffix.lower() == ".cue" else []
            tmp.replace(j.out)  # a .chd source is replaced here
            if j.src != j.out:
                j.src.unlink()
            for b in extra:
                b.unlink(missing_ok=True)
        else:
            tmp.replace(j.out)
        size_out = j.out.stat().st_size
        before, after = before + size_src, after + size_out
        out(f"OK   {j.src.name} -> {j.out.name}: {_mb(size_src)} -> {_mb(size_out)}")
    if before:
        out(f"total {_mb(before)} -> {_mb(after)} ({(after - before) * 100 / before:+.0f}%), "
            f"{len(jobs) - failures} of {len(jobs)} converted")
    return failures


def add_parser(sub: argparse._SubParsersAction) -> None:
    d = sub.add_parser("discs", help="disc images: convert to CHD with zstd (the format of the "
                                     "consoles' cards)")
    ds = d.add_subparsers(dest="discs_command", required=True, metavar="<action>")
    c = ds.add_parser("chd", help="ISO, CSO, CUE/BIN, GDI and older CHDs to CHD zstd (DVD: zstd; "
                                  "CD: zstd data, FLAC audio), each verified; PSP needs PPSSPP "
                                  "1.17 or later to read CHD")
    c.add_argument("paths", type=Path, nargs="+", metavar="PATH", help="files or folders")
    c.add_argument("--out", type=Path, metavar="DIR", help="write the CHDs here, sources untouched")
    c.add_argument("--in-place", action="store_true",
                   help="write each CHD next to its source and delete the source once verified")
    c.add_argument("--threads", type=int, default=4, help="CPU threads for chdman (default 4)")


def main_discs(args: argparse.Namespace) -> int:
    try:
        jobs = plan(sources(args.paths), args.out, args.in_place)
        if not jobs:
            print("discs: no disc image found", file=sys.stderr)
            return 1
        return 1 if convert(jobs, threads=args.threads) else 0
    except DiscsError as e:
        print(f"discs: {e}", file=sys.stderr)
        return 2
