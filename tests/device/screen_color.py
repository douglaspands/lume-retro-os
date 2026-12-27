"""Device test: colours of the display output (launcher-adjustments 23.1 and 23.3, D14).

Sets each case on the console, reads it back, holds it on the screen for the user's eye and clears
it, with whatever is on the screen (launcher, game, menu). Needs the kernel with patches 0040 to
0042. The console clears the colour by itself at the end of each case, even if the cable drops, and
a reboot always clears it: nothing is written to the card.

    uv run python tests/device/screen_color.py --host <addr> [--hold 8] [--case gray ...]
    uv run python tests/device/screen_color.py --host <addr> --show
    uv run python tests/device/screen_color.py --host <addr> --leave gray   # stays on the screen,
                          # to see if it survives a game, the menu or a suspend; --clear takes it off

The same look needs different properties on the two consoles: the A33 (GA36) takes any CTM and has
no GAMMA_LUT in the kernel; the RK3326 (R36S) takes only a saturation matrix as CTM and has a
GAMMA_LUT for what is per channel. `plan` picks them. Exit 0: every case was taken and read back.
"""
from __future__ import annotations

import argparse
import subprocess
import sys
from pathlib import Path

SOURCE = Path(__file__).with_suffix(".c")
REMOTE = "/run/screen_color"
BUILDERS = {"armv7l": ("armv7", "linux/arm/v7"), "aarch64": ("aarch64", "linux/arm64")}

LUMA = (0.2126, 0.7152, 0.0722)     # BT.709, the weights patch 0040 checks against
WARM = (1.0, 0.92, 0.80)            # white with less green and blue
# name -> (saturation, gain of each channel)
CASES = {
    "neutral": (1.0, (1.0, 1.0, 1.0)),
    "gray": (0.0, (1.0, 1.0, 1.0)),
    "strong": (1.4, (1.0, 1.0, 1.0)),
    "warm": (1.0, WARM),
    "strong-warm": (1.4, WARM),
}


def saturation(s: float) -> list[float]:
    """Row-major matrix: out = s * in + (1 - s) * luma."""
    return [(1 - s) * LUMA[col] + (s if row == col else 0.0)
            for row in range(3) for col in range(3)]


def scale_rows(m: list[float], gain: tuple[float, ...]) -> list[float]:
    """The gains after the matrix `m`."""
    return [m[i] * gain[i // 3] for i in range(9)]


def _text(values) -> str:
    return ",".join(f"{v:.8f}" for v in values)


def plan(case: str, has_lut: bool) -> tuple[str, str]:
    """(ctm, lut) arguments of screen_color for a case."""
    sat, gain = CASES[case]
    if has_lut:
        flat = all(g == 1.0 for g in gain)
        return _text(saturation(sat)), "none" if flat else _text([*gain, 0.0, 0.0, 0.0])
    return _text(scale_rows(saturation(sat), gain)), "none"


def parse(out: str) -> dict[str, str]:
    """The key=value words screen_color prints."""
    return dict(w.split("=", 1) for w in out.split() if "=" in w)


def verdict(got: dict[str, str], ctm: str, lut: str) -> str:
    """"" when the console holds what was asked, else why not."""
    try:
        read = [float(v) for v in got.get("ctm", "").split(",")]
    except ValueError:
        return f"ctm={got.get('ctm')}"
    want = [float(v) for v in ctm.split(",")]
    if len(read) != 9 or any(abs(a - b) > 1e-5 for a, b in zip(read, want)):
        return f"ctm read back as {got.get('ctm')}"
    if lut == "none":
        return "" if got.get("lut") in ("none", "unsupported") else "a LUT is still set"
    gains = [min(1.0, float(v)) for v in lut.split(",")[:3]]
    last = got.get("lut", "").partition("..")[2]
    if len(last) != 12:
        return f"lut={got.get('lut')}"
    read_gain = [int(last[i:i + 4], 16) / 65535 for i in (0, 4, 8)]
    if any(abs(a - b) > 1e-4 for a, b in zip(read_gain, gains)):
        return f"lut ends in {last}"
    return ""


def build(machine: str, out_dir: Path, source: Path = SOURCE) -> Path:
    """The static tool for the console, compiled in the project's builder image."""
    from lume_tool.container import ALPINE_VERSION

    arch, platform = BUILDERS[machine]
    out_dir.mkdir(parents=True, exist_ok=True)
    target = out_dir / f"{source.stem}.{arch}"
    subprocess.run(["podman", "run", "--rm", "--network=none", "--platform", platform,
                    "--security-opt", "label=disable",
                    "-v", f"{source.parent}:/src:ro", "-v", f"{out_dir}:/out",
                    f"localhost/lume-builder:{ALPINE_VERSION}-{arch}",
                    "gcc", "-Os", "-static", "-Wall", "-Wextra", "-Werror", "-o",
                    f"/out/{target.name}", f"/src/{source.name}"], check=True)
    return target


def main(argv: list[str] | None = None) -> int:
    from lume_tool.dev import ssh_argv
    from lume_tool.paths import REPO_ROOT
    from lume_tool.push import Remote

    ap = argparse.ArgumentParser(description=__doc__.splitlines()[0])
    ap.add_argument("--host", required=True)
    ap.add_argument("--hold", type=int, default=8, help="seconds of each case on the screen")
    ap.add_argument("--case", action="append", choices=CASES, help="repeatable (default: all)")
    what = ap.add_mutually_exclusive_group()
    what.add_argument("--show", action="store_true")
    what.add_argument("--leave", choices=CASES, help="set this case and leave it")
    what.add_argument("--clear", action="store_true")
    args = ap.parse_args(argv)

    remote = Remote(args.host)
    machine = remote.run("uname -m").strip()
    if machine not in BUILDERS:
        ap.error(f"unknown machine {machine}")
    tool = build(machine, REPO_ROOT / "cache/tmp/screen_color")
    remote.run(f"cat > {REMOTE}.new && chmod 755 {REMOTE}.new && mv {REMOTE}.new {REMOTE}",
               stdin=tool)

    def run(command: str) -> tuple[int, str, str]:
        r = subprocess.run(ssh_argv(args.host, f"{REMOTE} {command}"), capture_output=True,
                           text=True, stdin=subprocess.DEVNULL, timeout=args.hold + 60)
        return r.returncode, r.stdout, r.stderr.strip()

    code, out, err = run("show")
    print(out.strip() or err, flush=True)
    state = parse(out)
    if code or args.show:
        return code
    if state.get("ctm") == "unsupported":
        print("FAIL: this kernel has no CTM property (patches 0040 to 0042)")
        return 1
    has_lut = state.get("lut") != "unsupported"
    if args.clear:
        code, out, err = run("set none none")
        print(out.strip(), err)
        return code

    failed = 0
    for case in [args.leave] if args.leave else args.case or CASES:
        ctm, lut = plan(case, has_lut)
        code, out, err = run(f"set {ctm} {lut}" if args.leave else f"try {args.hold} {ctm} {lut}")
        why = err if code else verdict(parse(out), ctm, lut)
        print(f"{case}: {'FAIL: ' + why if why or code else 'PASS'}", flush=True)
        failed += bool(why or code)

    if has_lut and not args.leave:
        # the RK3326 cannot tint with the matrix and must say so instead of approximating
        code, _, err = run(f"try 0 {_text(scale_rows(saturation(1.0), WARM))} none")
        print(f"tint as CTM refused: {'PASS' if code == 3 else f'FAIL: exit {code} {err}'}")
        failed += code != 3
    return 1 if failed else 0


if __name__ == "__main__":
    sys.exit(main())
