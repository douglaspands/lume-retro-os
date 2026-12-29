"""`lume profile-check` (emulator-code-tuning): which functions lost their recorded profile (PGO).

A patch that changes a function after the training run makes GCC drop the profile of that
function, with a warning only: the recipes pass -Wno-error=coverage-mismatch. This reads the
compiler messages of a build and separates what matters from what does not:

- LOST: `control flow of function X does not match its profile data` and `number of counters in
  profile data for function X does not match`: X is compiled without its profile. Train again.
- WITHOUT ONE: `profile for function X not found in profile data`: a new function, or one that
  the training did not have. GCC says it only with -Wmissing-profile, and our recipes pass
  -Wno-missing-profile: then none is listed, which does not mean that there is none.
- MOVED: `source locations for function X have changed`: only the line numbers differ and the
  profile is used. Checked on 2026-12-29 in the machine code of one file of PPSSPP: the 32
  functions that the profile changes came out the same as with the exact profile.

The messages come from a log file (`--log`) or from the one that the recipe of a package leaves in
its $srcdir (LOG_NAME). abuild removes $srcdir after a build that worked, so that one is there
after a build that stopped, or one that kept its folder.
"""
from __future__ import annotations

import argparse
import re
import sys
from dataclasses import dataclass, field
from pathlib import Path

from lume_tool.paths import REPO_ROOT

LOG_NAME = "profile-build.log"      # $srcdir/<this>: the output of the compiler, written by build()
_Q, _E = "[‘'`\"]", "[’'\"]"       # GCC quotes by the locale
_COLOR = re.compile(r"\x1b\[[0-9;]*[mK]")
_PLACE = re.compile(r"^(?P<file>[^\s:][^:]*):\d+(?::\d+)?: (?:warning|error): (?P<text>.*)$")
KINDS = (
    ("lost", re.compile(rf"control flow of function {_Q}(.+?){_E} does not match its profile data")),
    ("lost", re.compile(rf"number of counters in profile data for function {_Q}(.+?){_E} does not match")),
    ("without", re.compile(rf"profile for function {_Q}(.+?){_E} not found in profile data")),
    ("moved", re.compile(rf"source locations for function {_Q}(.+?){_E} have changed")),
)


class ProfileCheckError(Exception):
    pass


@dataclass
class Result:
    """(file, function) of each kind; one that is lost is not counted as moved too."""
    lost: set[tuple[str, str]] = field(default_factory=set)
    without: set[tuple[str, str]] = field(default_factory=set)
    moved: set[tuple[str, str]] = field(default_factory=set)


def parse(text: str) -> Result:
    r = Result()
    for line in text.splitlines():
        m = _PLACE.match(_COLOR.sub("", line).strip())
        if not m:
            continue
        for kind, pattern in KINDS:
            f = pattern.search(m["text"])
            if f:
                getattr(r, kind).add((m["file"], f[1]))
                break
    r.moved -= r.lost
    return r


def package_log(name: str, aports: Path | None = None) -> Path:
    folder = (aports or REPO_ROOT / "aports") / name
    if not (folder / "APKBUILD").is_file():
        raise ProfileCheckError(f"no package {name} in {folder.parent}")
    if "-fprofile-use" not in (folder / "APKBUILD").read_text(encoding="utf-8"):
        raise ProfileCheckError(f"{name} is not built with a profile (-fprofile-use)")
    log = folder / "src" / LOG_NAME
    if not log.is_file():
        raise ProfileCheckError(f"no {log}: abuild removes it after a build that worked, or the recipe "
                                f"does not write it; give the output of the build with --log")
    return log


def report(title: str, r: Result) -> str:
    lines = [f"{title}: {len(r.lost)} lost, {len(r.without)} without a profile, "
             f"{len(r.moved)} moved (profile used)"]
    for kind, name in (("LOST", r.lost), ("WITHOUT", r.without)):
        lines += [f"  {kind} {file}: {function}" for file, function in sorted(name)]
    if not r.without:
        lines.append("  functions without a profile are only listed by a build with -Wmissing-profile")
    return "\n".join(lines)


def add_parser(sub: argparse._SubParsersAction) -> None:
    p = sub.add_parser("profile-check", help="functions that lost their recorded profile (PGO) in a "
                                             "build, from the compiler messages; exit 1 if any did")
    p.add_argument("packages", nargs="*", metavar="PACKAGE",
                   help=f"packages of aports/: reads src/{LOG_NAME} of each")
    p.add_argument("--log", type=Path, nargs="+", action="extend", default=[], metavar="FILE",
                   help="output of a build, instead of a package")


def main_profile_check(args: argparse.Namespace) -> int:
    """0: no profile lost; 1: at least one lost; 2: nothing to read."""
    try:
        logs = [(n, package_log(n)) for n in args.packages] + [(str(f), f) for f in args.log]
        if not logs:
            raise ProfileCheckError("give a package or --log FILE")
        results = [(title, parse(f.read_text(encoding="utf-8", errors="replace"))) for title, f in logs]
    except (ProfileCheckError, OSError) as e:
        print(f"profile-check: {e}", file=sys.stderr)
        return 2
    for title, r in results:
        print(report(title, r))
    return 1 if any(r.lost for _, r in results) else 0
