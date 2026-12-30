"""A texture sent in part again and again shows the right picture (lume-gpu-0007), on a console.

    .venv/bin/python tests/device/texture_stream.py --console ga36 [--lib FILE] [--rounds N] [--env K=V]

Runs texture_stream.c with the driver of FILE (the installed one without it), once as it comes and once
with LIMA_DEBUG=nostream. Every picture must be right, and the same in both. Then it prints the time of
each upload in both and, with --draw, the time of the GPU for a screen. --env compares another switch
of the driver, e.g. LIMA_DEBUG=notiling, with the driver without it. Everything stays in RAM; nothing is mounted and no game is touched.
"""

from __future__ import annotations

import argparse
import re
import sys
from pathlib import Path

sys.path.insert(0, str(Path(__file__).resolve().parents[2] / "src"))
sys.path.insert(0, str(Path(__file__).resolve().parent))

SOURCE = Path(__file__).with_suffix(".c")
CONSOLES = {"ga36": ("10.55.8.213", "arm/v7", "armv7"), "r36s": ("10.55.237.17", "arm64", "aarch64")}
DIR = "/run/lume-texture"


def pictures(text: str) -> dict[tuple[str, str, str], str]:
    """{(case, step, what): hash} of a run."""
    return {(m[1], m[2], m[3]): m[4] for m in re.finditer(r"^(\S+) (\d+) (\S+) ([0-9a-f]{16})$", text, re.M)}


def verdict(new: str, old: str) -> list[str]:
    """What is wrong in the run with the change, against the run without it."""
    bad = [f"{who}: {ln}" for who, text in (("new", new), ("old", old)) for ln in text.splitlines() if ln.startswith("WRONG")]
    a, b = pictures(new), pictures(old)
    if not a or a.keys() != b.keys():
        return bad + [f"the runs have {len(a)} and {len(b)} pictures"]
    return bad + [f"different picture: {' '.join(k)}" for k in a if a[k] != b[k]]


def build(platform: str, arch: str, out: Path) -> Path:
    import subprocess

    from lume_tool.container import ALPINE_VERSION

    out.mkdir(parents=True, exist_ok=True)
    subprocess.run(["podman", "run", "--rm", "--network=none", "--platform", f"linux/{platform}", "--security-opt", "label=disable",
                    "-v", f"{SOURCE.parent}:/src:ro", "-v", f"{out}:/out", f"localhost/lume-builder:{ALPINE_VERSION}-{arch}",
                    "gcc", "-O2", "-Wall", "-Wextra", "-Werror", "-o", f"/out/texture_stream.{arch}", f"/src/{SOURCE.name}"], check=True)
    return out / f"texture_stream.{arch}"


def main() -> int:
    from lume_tool.paths import REPO_ROOT
    from lume_tool.push import Remote

    ap = argparse.ArgumentParser(description=__doc__.splitlines()[0])
    ap.add_argument("--console", choices=tuple(CONSOLES), required=True)
    ap.add_argument("--lib", type=Path, help="libgallium of a test build")
    ap.add_argument("--rounds", type=int, default=1)
    ap.add_argument("--env", metavar="K=V", help="the first run has this variable and the second one has none")
    ap.add_argument("--draw", action="store_true")
    args = ap.parse_args()
    host, platform, arch = CONSOLES[args.console]
    tool = build(platform, arch, REPO_ROOT / "cache/tmp/texture-stream")
    r = Remote(host)
    if r.run("pidof retroarch PPSSPPSDL || true").strip():
        sys.exit("a game is open")
    failed = 0
    try:
        r.run(f"mkdir -p {DIR}/lib && cat > {DIR}/tool && chmod 755 {DIR}/tool", stdin=tool)
        if args.lib:
            name = r.run("basename /usr/lib/libgallium-*.so").strip()
            r.run(f"cat > {DIR}/lib/{name}", stdin=args.lib)
        start = f"cd {DIR} && MESA_SHADER_CACHE_DISABLE=true LD_LIBRARY_PATH={DIR}/lib"
        first, second = (f" {args.env}", "") if args.env else ("", " LIMA_DEBUG=nostream")
        for n in range(args.rounds):
            new = r.run(f"{start}{first} ./tool 2>/dev/null || true")
            old = r.run(f"{start}{second} ./tool 2>/dev/null || true")
            wrong = verdict(new, old)
            failed += bool(wrong)
            print(f"round {n + 1}: {len(pictures(new))} pictures, {len(wrong)} problems")
            for ln in wrong[:20]:
                print("  ", ln)
        for name, env in ((first.strip() or "new", first), (second.strip() or "without it", second)):
            times = re.findall(r"upload \d+: ([\d.]+) ms", r.run(f"{start}{env} ./tool time 2>/dev/null || true"))
            print(f"640x480 in 1024x1024, ms of each upload, {name}: {' '.join(times)}")
        if args.draw:
            for name, env in ((first.strip() or "new", first), (second.strip() or "without it", second)) * 2:
                print(f"GPU, {name}:")
                print(r.run(f"{start}{env} ./tool draw 2>/dev/null || true").rstrip())
    finally:
        r.run(f"rm -rf {DIR}")
    return 1 if failed else 0


if __name__ == "__main__":
    raise SystemExit(main())
