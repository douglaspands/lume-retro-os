"""Conformance gate of lume-gpu (task 4.5, design D8): `lume gpu conformance`.

A patch of the `lume-gpu` series enters only if dEQP (GLES) and dEQP-VK (Vulkan) show no
regression against Mesa without the patch, same Mesa version, same console. The suites come
from three test packages (aports/deqp-runner, deqp-gles, deqp-vk, `_lume_test_only`): never in
an image, sent to the card only for the proof.

- `install`: the data files of the newest published packages of the console's arch
  (out/repo/<arch>/hashes.json) go to `<dir>/root/` on the card, with the skip and flake
  lists of Mesa CI for the closest GPU (`MESA_CI`) in `<dir>/lists/`. `<dir>` defaults to
  /storage/.lume-gpu/conformance: ROMS is exFAT mounted with fmask=0022, so the binaries run
  from there, and the RAM layer of / is too small for dEQP-VK.
- `run`: deqp-runner on the console, detached (a dropped cable does not stop it), over the
  plan: the suites, a fraction (1 = the whole suite; N = every Nth test of its fixed shuffle,
  the per-patch fraction) and the groups the patch touches (regexes, run whole, as tests with
  the `group-` prefix). It waits for the end and fetches the results (or `fetch` later).
  `--driver` tries a libgallium that is not the installed one: it goes to a folder in RAM that
  dEQP looks in first, nothing is mounted or replaced. `--env` sets a variable of the driver.
  The run ends by itself below LOWEST_BATTERY or above HOTTEST.
- `compare BASE RUN`: two runs of the same plan on the same console. A test that passed and now
  fails, a new crash or timeout (hang), a pass that became a skip, a test missing from the run,
  or a failing test without a baseline fail the gate (exit 1); fixed tests and flakes are
  reported only. Mesa CI's expected failures annotate each test: reference, not the gate.

Results on the PC (out of git): var/lume-gpu/conformance/<board>/<label>/ of the main
repository: results.csv and failures.csv of deqp-runner, runner.log, meta.json (plan, package
versions, the console's Mesa).
"""
from __future__ import annotations

import argparse
import hashlib
import io
import json
import re
import shlex
import sys
import tarfile
import time
from dataclasses import asdict, dataclass, field
from datetime import datetime, timezone
from pathlib import Path

DEVICE_DIR = "/storage/.lume-gpu/conformance"
GROUP_PREFIX = "group-"
DEFAULT_JOBS = 2       # the R36S has 1 GiB: a dEQP-VK process each per core is too much
DEQP_LIB_DIR = "/run/lume-deqp/lib"  # tmpfs: the unversioned library links dEQP opens
RESULT_FILES = ("paused", "results.csv", "failures.csv", "runner.log", "driver", "opened", "stopped")
LOWEST_BATTERY = 5     # percent: the development limit (the user, 2027-01-01)
HOTTEST = 80           # degrees C
# above PAUSE_AT the tests are frozen where they are until RESUME_AT: four of them took the R36S from
# 56 to 80 C in 80 s (2026-12-30). The time of a pause counts in the time of the test under way
PAUSE_AT, RESUME_AT = 75, 62
DEFAULT_TIMEOUT = 60.0  # per test, seconds (deqp-runner's default, Mesa CI's)

# the arguments of Mesa CI's GLES suites (deqp-panfrost-g52.toml, deqp-lima-mali450-deqp.toml)
GLES_ARGS = ("--deqp-surface-width=256", "--deqp-surface-height=256",
             "--deqp-surface-type=pbuffer", "--deqp-visibility=hidden",
             "--deqp-gl-config-name=rgba8888d24s8ms0")


@dataclass(frozen=True)
class Suite:
    name: str
    package: str
    deqp: str               # the binary, relative to the root of the packages
    caselists: tuple[str, ...]
    args: tuple[str, ...]
    prefix: str             # the test names start with it
    # tests a dEQP process runs before deqp-runner starts a fresh one (0: the runner's
    # default). dEQP-VK's default of 5000 grew one process to 378 MB on the R36S (1 GB) and the
    # kernel killed the runner itself (2026-12-12): smaller groups bound that growth
    tests_per_group: int = 0


def _gles(m: str, prefix: str) -> Suite:
    return Suite(m, "deqp-gles", f"usr/lib/deqp-gles/modules/{m}/deqp-{m}",
                 (f"usr/lib/deqp-gles/mustpass/{m}-main.txt",), GLES_ARGS, prefix)


SUITES = {
    "gles2": _gles("gles2", "dEQP-GLES2"),
    "gles3": _gles("gles3", "dEQP-GLES3"),
    "gles31": _gles("gles31", "dEQP-GLES31"),
    "vk": Suite("vk", "deqp-vk", "usr/lib/deqp-vk/external/vulkancts/modules/vulkan/deqp-vk",
                ("usr/lib/deqp-vk/mustpass/vk-default.txt",), (), "dEQP-VK", 250),
}


@dataclass(frozen=True)
class MesaCi:
    """The lists of Mesa CI (paths in the Mesa tarball) for the closest GPU it tests."""
    gpu: str
    fails: tuple[str, ...]
    flakes: tuple[str, ...]
    skips: tuple[str, ...]


@dataclass(frozen=True)
class Board:
    name: str
    arch: str
    suites: tuple[str, ...]
    mesa_ci: MesaCi

    @property
    def packages(self) -> tuple[str, ...]:
        return ("deqp-runner", *dict.fromkeys(SUITES[s].package for s in self.suites))


# D8: dEQP-GLES2/3 and dEQP-VK on the R36S (Mali-G31, Bifrost: Mesa CI tests the G52), dEQP-GLES2
# on the GA36 (Mali-400, Utgard: Mesa CI tests the Mali-450)
BOARDS = {
    "r36s": Board("r36s", "aarch64", ("gles2", "gles3", "gles31", "vk"), MesaCi(
        "Mali-G52 (panfrost)",
        fails=("src/panfrost/ci/panfrost-g52-fails.txt",),
        flakes=("src/panfrost/ci/panfrost-g52-flakes.txt",),
        skips=(".gitlab-ci/all-skips.txt", "src/panfrost/ci/panfrost-g52-skips.txt",
               "src/panfrost/ci/panvk-skips.txt"))),
    "ga36": Board("ga36", "armv7", ("gles2",), MesaCi(
        "Mali-450 (lima)",
        fails=("src/gallium/drivers/lima/ci/lima-fails.txt",),
        flakes=("src/gallium/drivers/lima/ci/lima-flakes.txt",),
        skips=(".gitlab-ci/all-skips.txt", "src/gallium/drivers/lima/ci/lima-skips.txt"))),
}

_LABEL_RE = re.compile(r"^[a-z0-9][a-z0-9._-]{0,63}$")
_DIR_RE = re.compile(r"^/[A-Za-z0-9/_.-]+$")
_ENV_RE = re.compile(r"^[A-Za-z_][A-Za-z0-9_]*=[A-Za-z0-9_.,:/-]*$")
_DRIVER_RE = re.compile(r"^libgallium-[0-9.]+\.so$")


class ConformanceError(ValueError):
    """A plan, a run or a result the gate cannot use."""


# ---------------------------------------------------------------------------------------------
# Plan


@dataclass(frozen=True)
class Plan:
    board: str
    suites: tuple[str, ...]
    fraction: int = 1
    includes: tuple[str, ...] = ()

    def check(self) -> "Plan":
        b = BOARDS.get(self.board)
        if b is None:
            raise ConformanceError(f"board {self.board!r}: expected {', '.join(BOARDS)}")
        if not self.suites:
            raise ConformanceError("no suite")
        for s in self.suites:
            if s not in b.suites:
                raise ConformanceError(f"suite {s!r} is not run on the {b.name} "
                                       f"(its suites: {', '.join(b.suites)})")
        if len(set(self.suites)) != len(self.suites):
            raise ConformanceError("a suite is named twice")
        if not isinstance(self.fraction, int) or self.fraction < 1:
            raise ConformanceError("the fraction is a whole number >= 1")
        for r in self.includes:
            try:
                re.compile(r)
            except re.error as e:
                raise ConformanceError(f"group {r!r}: not a regex ({e})") from None
            if '"' in r or "\n" in r:
                raise ConformanceError(f"group {r!r}: no quotes or line breaks")
        return self

    @property
    def packages(self) -> tuple[str, ...]:
        return ("deqp-runner", *dict.fromkeys(SUITES[s].package for s in self.suites))

    def as_dict(self) -> dict:
        return {"board": self.board, "suites": list(self.suites), "fraction": self.fraction,
                "includes": list(self.includes)}

    @classmethod
    def from_dict(cls, d: dict) -> "Plan":
        return cls(d["board"], tuple(d["suites"]), int(d["fraction"]),
                   tuple(d.get("includes", ()))).check()


def _toml_list(items) -> str:
    return "[" + ", ".join(json.dumps(i) for i in items) + "]"


def _caselist_lines(files: dict[str, bytes], path: str) -> list[str]:
    """The test names of a caselist of a package (`files`: path in the package -> bytes). A
    caselist whose lines all name `.txt` files is an index (dEQP-VK's vk-default.txt), read
    through; a file may be shipped zstd-compressed as `<name>.zst`."""
    if path in files:
        data = files[path]
    elif path + ".zst" in files:
        from compression import zstd

        data = zstd.decompress(files[path + ".zst"])
    else:
        raise ConformanceError(f"{path}: not in the package")
    lines = [ln.strip() for ln in data.decode().splitlines() if ln.strip()]
    if lines and all(ln.endswith(".txt") for ln in lines):
        folder = path.rsplit("/", 1)[0]
        return [t for ln in lines for t in _caselist_lines(files, f"{folder}/{ln}")]
    return lines


def thinned_caselist(suite: Suite, fraction: int, members) -> str:
    """Every `fraction`-th test of the suite, in the package's order, as a caselist.

    deqp-runner applies `fraction` only after it has every name in memory: dEQP-VK has
    1.57 million, and the runner alone took 424 MB on the R36S (1 GB) until the kernel killed
    it (2026-12-12). A thinned list keeps it small. The tests differ from the runner's own
    fraction (it steps over a shuffle), so every run of a suite with a fraction uses this one:
    the same fraction always gives the same tests."""
    files = {m.name.lstrip("./"): data for m, data in members if m.isreg()}
    names = [t for c in suite.caselists for t in _caselist_lines(files, c)]
    return "".join(f"{t}\n" for t in names[::fraction])


def suite_toml(plan: Plan, root: str, thinned: dict[str, str] | None = None) -> str:
    """The deqp-runner suite of the plan; `root` holds the packages' files on the console.

    Per suite, one entry over the fraction (with the groups as a filter when the fraction is
    1), and with a fraction above 1 and groups, a second entry with only the groups, whole,
    their tests named with GROUP_PREFIX. `thinned` maps a suite to its thinned caselist on the
    console (thinned_caselist): that entry reads it, with no fraction of the runner."""
    plan.check()
    thinned = thinned or {}
    out = ["# written by `lume gpu conformance run` (lume-gpu 4.5); do not edit", ""]

    def entry(s: Suite, fraction: int, includes: tuple[str, ...], prefix: str | None):
        lists = [f"{root}/{c}" for c in s.caselists]
        if fraction > 1 and s.name in thinned:
            lists, fraction = [thinned[s.name]], 1
        lines = ["[[deqp]]",
                 f"deqp = {json.dumps(f'{root}/{s.deqp}')}",
                 f"caselists = {_toml_list(lists)}"]
        if s.args:
            lines.append(f"deqp_args = {_toml_list(s.args)}")
        if fraction > 1:
            lines.append(f"fraction = {fraction}")
        if s.tests_per_group:
            lines.append(f"tests_per_group = {s.tests_per_group}")
        if includes:
            lines.append(f"include = {_toml_list(includes)}")
        if prefix:
            lines.append(f"prefix = {json.dumps(prefix)}")
        out.extend(lines + [""])

    for name in plan.suites:
        s = SUITES[name]
        if plan.fraction > 1:
            entry(s, plan.fraction, (), None)
            if plan.includes:
                entry(s, 1, plan.includes, GROUP_PREFIX)
        else:
            entry(s, 1, plan.includes, None)
    return "\n".join(out)


def check_label(label: str) -> str:
    if not _LABEL_RE.match(label):
        raise ConformanceError(f"label {label!r}: lowercase letters, digits, '.', '_', '-'")
    return label


def check_dir(d: str) -> str:
    if not _DIR_RE.match(d) or ".." in d.split("/") or d.rstrip("/") in ("", "/storage"):
        raise ConformanceError(f"{d!r}: an absolute plain folder under the card expected")
    return d.rstrip("/")


def list_files(board: str) -> dict[str, list[str]]:
    """The skip and flake files on the console (`lists/`), as named by `install`."""
    ci = BOARDS[board].mesa_ci
    return {"skips": [f"skips-{i}.txt" for i in range(len(ci.skips))],
            "flakes": [f"flakes-{i}.txt" for i in range(len(ci.flakes))]}


def run_script(plan: Plan, label: str, base: str = DEVICE_DIR, jobs: int = DEFAULT_JOBS,
               timeout: float = DEFAULT_TIMEOUT, lists: dict[str, list[str]] | None = None,
               driver: str = "", env: tuple[str, ...] = ()) -> str:
    """The script the console runs, detached: deqp-runner over `runs/<label>.toml`, its
    output in `runs/<label>/out`, its log, and the exit code in `runs/<label>/exit` at the end.

    No shader cache, so both sides of a comparison compile every shader with their own Mesa;
    EGL without a window system (the suites were built for the surfaceless target)."""
    plan.check()
    check_label(label)
    b = shlex.quote(check_dir(base))
    if jobs < 1:
        raise ConformanceError("jobs >= 1")
    if driver and not _DRIVER_RE.match(driver):
        raise ConformanceError(f"{driver!r}: a libgallium-<version>.so expected")
    for e in env:
        if not _ENV_RE.match(e):
            raise ConformanceError(f"{e!r}: KEY=VALUE with plain characters expected")
    lists = list_files(plan.board) if lists is None else lists
    extra = "".join(f" --skips \"$B/lists/{f}\"" for f in lists.get("skips", ())
                    ) + "".join(f" --flakes \"$B/lists/{f}\"" for f in lists.get("flakes", ()))
    return "\n".join([
        "#!/bin/sh",
        "# written by `lume gpu conformance run` (lume-gpu 4.5)",
        "set -u",
        f"B={b}",
        f"OUT=\"$B/runs/{label}\"",
        "rm -rf \"$OUT\"",
        "mkdir -p \"$OUT\"",
        # a test that needs more memory than the console has must not take the launcher with it
        "echo 900 > /proc/self/oom_score_adj",
        "export EGL_PLATFORM=surfaceless",
        "export MESA_SHADER_CACHE_DISABLE=true",
        # PanVK refuses the R36S's Mali-G31 (Bifrost v7, "not well-tested") unless asked, as
        # ppsspp-run does: without it dEQP-VK stops at enumeratePhysicalDevices (2026-12-12)
        *(["export PAN_I_WANT_A_BROKEN_VULKAN_DRIVER=1"] if "vk" in plan.suites else []),
        # dEQP dlopens the unversioned names (libEGL.so), which only mesa-dev ships and the
        # image leaves out; links to the image's libraries in tmpfs (the card is exFAT)
        f"L={shlex.quote(DEQP_LIB_DIR)}",
        "mkdir -p \"$L\"",
        # a driver of an earlier run must not be found by this one
        f"for f in \"$L\"/libgallium-*.so; do [ \"$f\" = \"$L/{driver}\" ] || rm -f \"$f\"; done",
        "for n in libEGL.so.1 libGLESv2.so.2 libGLESv1_CM.so.1 libvulkan.so.1; do",
        "  [ -e \"/usr/lib/$n\" ] && ln -sf \"/usr/lib/$n\" \"$L/${n%.*}\"",
        "done",
        "export LD_LIBRARY_PATH=\"$L${LD_LIBRARY_PATH:+:$LD_LIBRARY_PATH}\"",
        *(f"export {e}" for e in env),
        # which driver the programs of this run open
        "D=$(ldd /usr/lib/libEGL.so.1 2>/dev/null | sed -n 's/.*=> \\(.*libgallium[^ ]*\\).*/\\1/p' | head -n 1)",
        "sha256sum \"$D\" > \"$OUT/driver\" 2>&1",
        *([f"[ \"$D\" = \"$L/{driver}\" ] || {{ echo 'the driver to try is not the one that opens' "
           "> \"$OUT/runner.log\"; echo 3 > \"$OUT/exit\"; exit 3; }"] if driver else []),
        f"\"$B/root/usr/bin/deqp-runner\" suite --suite \"$B/runs/{label}.toml\" "
        f"--output \"$OUT/out\" --jobs {jobs} --timeout {timeout:g}{extra} "
        "> \"$OUT/runner.log\" 2>&1 &",
        "P=$!",
        "tests() { pidof deqp-gles2 deqp-gles3 deqp-gles31 deqp-vk; }",
        "heat() { cat /sys/class/thermal/thermal_zone0/temp 2>/dev/null || echo 0; }",
        "while kill -0 $P 2>/dev/null; do",
        # the driver the tests have open, and whether Mesa draws from a second thread
        "  for p in $(pidof deqp-gles2 deqp-gles3 deqp-gles31); do",
        "    m=$(sed -n 's/.* \\(\\/.*libgallium.*\\)/\\1/p' /proc/$p/maps 2>/dev/null | head -n 1)",
        "    g=$(cat /proc/$p/task/*/comm 2>/dev/null | grep -c ':gl0$')",
        "    [ -n \"$m\" ] && echo \"$m gl-threads=$g\" >> \"$OUT/opened\"",
        "  done",
        "  for i in 1 2 3 4 5; do",
        f"    if [ \"$(heat)\" -gt {PAUSE_AT * 1000} ]; then",
        # the runner first, or it starts another test meanwhile
        "      kill -STOP $P; kill -STOP $(tests) 2>/dev/null",
        "      echo \"paused: $(heat) mC\" >> \"$OUT/paused\"",
        "      n=0",
        f"      while [ \"$(heat)\" -gt {RESUME_AT * 1000} ] && [ $n -lt 150 ]; do sleep 2; n=$((n + 1)); done",
        "      kill -CONT $(tests) 2>/dev/null; kill -CONT $P",
        "    fi",
        "    sleep 2",
        "  done",
        "  C=$(cat /sys/class/power_supply/*/capacity 2>/dev/null | head -n 1)",
        "  T=$(cat /sys/class/thermal/thermal_zone0/temp 2>/dev/null)",
        f"  if [ \"${{C:-100}}\" -lt {LOWEST_BATTERY} ] || [ \"${{T:-0}}\" -gt {HOTTEST * 1000} ]; then",
        "    echo \"stopped: battery ${C:-?}%, ${T:-?} mC\" > \"$OUT/stopped\"",
        "    kill $P",
        "    break",
        "  fi",
        "done",
        "wait $P",
        "echo $? > \"$OUT/exit.tmp\"",
        "[ -f \"$OUT/opened\" ] && sort \"$OUT/opened\" | uniq -c > \"$OUT/opened.tmp\" && mv -f \"$OUT/opened.tmp\" \"$OUT/opened\"",
        *([f"rm -f \"$L/{driver}\""] if driver else []),
        "sync",
        "mv -f \"$OUT/exit.tmp\" \"$OUT/exit\"",
        "",
    ])


# ---------------------------------------------------------------------------------------------
# Results and comparison

# deqp-runner's statuses (runner_results.rs) by kind; ExpectedFail and UnexpectedImprovement(X)
# only appear with a --baseline, which the gate does not give it, and are read as Fail and X
KINDS = {"Pass": "pass", "Warn": "pass", "Fail": "fail", "Crash": "hang", "Timeout": "hang",
         "Missing": "hang", "Skip": "skip", "Flake": "flake", "KnownFlake": "flake"}
_IMPROVEMENT_RE = re.compile(r"^UnexpectedImprovement\((\w+)\)$")


def normalize_status(status: str) -> str:
    if status == "ExpectedFail":
        return "Fail"
    m = _IMPROVEMENT_RE.match(status)
    if m:
        status = m.group(1)
    if status not in KINDS:
        raise ConformanceError(f"unknown deqp-runner status {status!r}")
    return status


def kind(status: str) -> str:
    return KINDS[normalize_status(status)]


def parse_results(text: str, where: str = "results.csv") -> dict[str, str]:
    """`test,status[,duration]` lines (results.csv or failures.csv) -> {test: status}."""
    out: dict[str, str] = {}
    for n, line in enumerate(text.splitlines(), 1):
        line = line.strip()
        if not line or line.startswith("#"):
            continue
        parts = line.split(",")
        if len(parts) < 2 or not parts[0]:
            raise ConformanceError(f"{where}:{n}: not a test,status line")
        name, status = parts[0], normalize_status(parts[1])
        if name in out:
            raise ConformanceError(f"{where}:{n}: {name} twice")
        out[name] = status
    return out


def parse_expectations(text: str) -> dict[str, str]:
    """Mesa CI's `<test>,<status>` list (names may hold spaces and commas: the status is
    after the last comma); comments and blank lines ignored."""
    out = {}
    for line in text.splitlines():
        line = line.strip()
        if not line or line.startswith("#") or "," not in line:
            continue
        name, _, status = line.rpartition(",")
        out[name.strip()] = status.strip()
    return out


@dataclass
class Change:
    test: str
    base: str | None
    run: str | None
    mesa_ci: str | None = None   # the status Mesa CI expects, when it lists the test

    def line(self) -> str:
        ci = f"  [Mesa CI: {self.mesa_ci}]" if self.mesa_ci else ""
        return f"{self.test}: {self.base or '-'} -> {self.run or '-'}{ci}"


@dataclass
class Comparison:
    regressions: list[Change] = field(default_factory=list)   # pass (or skip) -> fail
    hangs: list[Change] = field(default_factory=list)         # new crash, timeout, missing
    lost: list[Change] = field(default_factory=list)          # pass -> skip
    missing: list[Change] = field(default_factory=list)       # in the baseline, not run
    unbaselined: list[Change] = field(default_factory=list)   # failing, no baseline
    fixed: list[Change] = field(default_factory=list)         # fail/hang -> pass, hang -> fail
    flaky: list[Change] = field(default_factory=list)         # flake on either side
    still_failing: int = 0
    unchanged: int = 0
    new_passing: int = 0

    GATING = ("regressions", "hangs", "lost", "missing", "unbaselined")

    @property
    def ok(self) -> bool:
        return not any(getattr(self, k) for k in self.GATING)


def _ci_name(test: str) -> str:
    return test[len(GROUP_PREFIX):] if test.startswith(GROUP_PREFIX) else test


def compare(base: dict[str, str], run: dict[str, str],
            mesa_fails: dict[str, str] | None = None) -> Comparison:
    """The run against the baseline of the same plan on the same console (see the module)."""
    mesa_fails = mesa_fails or {}
    c = Comparison()
    for test in sorted(set(base) | set(run)):
        b, r = base.get(test), run.get(test)
        ch = Change(test, b, r, mesa_fails.get(_ci_name(test)))
        if r is None:
            c.missing.append(ch)
            continue
        kr = kind(r)
        kb = kind(b) if b is not None else None
        if kr == "flake" or kb == "flake":
            c.flaky.append(ch)
        elif kb is None:
            if kr in ("fail", "hang"):
                c.unbaselined.append(ch)
            else:
                c.new_passing += kr == "pass"
        elif kr == "hang" and kb != "hang":
            c.hangs.append(ch)
        elif kr == "fail" and kb in ("pass", "skip"):
            c.regressions.append(ch)
        elif kr == "skip" and kb == "pass":
            c.lost.append(ch)
        elif (kb in ("fail", "hang") and kr == "pass") or (kb == "hang" and kr == "fail"):
            c.fixed.append(ch)
        elif kb in ("fail", "hang") and kb == kr:
            c.still_failing += 1
        else:
            c.unchanged += 1
    return c


def report(c: Comparison, limit: int = 50, ci_note: str = "") -> str:
    titles = {"regressions": "REGRESSION (passed, now fails)",
              "hangs": "NEW CRASH OR TIMEOUT",
              "lost": "PASS BECAME SKIP",
              "missing": "MISSING FROM THE RUN",
              "unbaselined": "FAILS WITHOUT A BASELINE",
              "fixed": "fixed",
              "flaky": "flaky (not gating)"}
    lines = [f"gate: {'PASS' if c.ok else 'FAIL'}",
             "counts: " + ", ".join(f"{k} {len(getattr(c, k))}" for k in titles)
             + f", still failing {c.still_failing}, unchanged {c.unchanged}, "
               f"new passing {c.new_passing}"]
    if ci_note:
        lines.append(ci_note)
    for key, title in titles.items():
        changes = getattr(c, key)
        if not changes:
            continue
        lines.append(f"{title}: {len(changes)}")
        lines += [f"  {ch.line()}" for ch in changes[:limit]]
        if len(changes) > limit:
            lines.append(f"  ... {len(changes) - limit} more")
    return "\n".join(lines)


# ---------------------------------------------------------------------------------------------
# Mesa CI lists (from the Mesa tarball of aports/mesa, in the distfiles cache)


def mesa_version() -> str:
    from lume_tool import fragments as frag
    from lume_tool.paths import REPO_ROOT

    text = (REPO_ROOT / "aports/mesa/APKBUILD").read_text()
    return frag._assignment(text, "pkgver") or ""


def mesa_tarball(version: str | None = None) -> Path:
    from lume_tool.paths import cache_dir

    return cache_dir() / "distfiles" / f"mesa-{version or mesa_version()}.tar.xz"


def read_mesa_ci(paths, tarball: Path, version: str) -> dict[str, str]:
    """The text of each of `paths` (relative to the Mesa tree) found in the tarball."""
    want = {f"mesa-{version}/{p}": p for p in paths}
    out = {}
    with tarfile.open(tarball) as tar:
        for m in tar:
            if m.name in want and m.isfile():
                out[want[m.name]] = tar.extractfile(m).read().decode("utf-8", "replace")
    return out


def mesa_ci_fails(board: str, tarball: Path | None = None,
                  version: str | None = None) -> tuple[dict[str, str] | None, str]:
    """Mesa CI's expected failures for the board and a note for the report."""
    ci = BOARDS[board].mesa_ci
    version = version or mesa_version()
    tarball = tarball or mesa_tarball(version)
    if not tarball.is_file():
        return None, f"Mesa CI lists: not annotated (no {tarball})"
    texts = read_mesa_ci(ci.fails, tarball, version)
    fails: dict[str, str] = {}
    for t in texts.values():
        fails.update(parse_expectations(t))
    return fails, (f"Mesa CI lists: {ci.gpu} of Mesa {version} (reference only: another GPU "
                   "than the console's)")


# ---------------------------------------------------------------------------------------------
# Results on the PC


def results_root() -> Path:
    """var/lume-gpu/conformance/ of the main repository (a worktree shares it), out of git."""
    from lume_tool.paths import REPO_ROOT, _main_repo_root

    return _main_repo_root(REPO_ROOT) / "var" / "lume-gpu" / "conformance"


def run_dir(board: str, label: str, root: Path | None = None) -> Path:
    return (root or results_root()) / board / check_label(label)


@dataclass
class RunRecord:
    plan: dict
    label: str
    packages: dict[str, str] = field(default_factory=dict)
    mesa: str = ""
    started: str = ""
    driver: str = ""        # sha256 of the driver tried, when it is not the installed one
    env: list[str] = field(default_factory=list)


def load_run(path: Path) -> tuple[dict[str, str], RunRecord | None]:
    """results.csv of a fetched run (a label folder) and its meta.json, when there."""
    results = path / "results.csv"
    if not results.is_file():
        raise ConformanceError(f"{path}: no results.csv (run not fetched yet?)")
    meta = path / "meta.json"
    record = RunRecord(**json.loads(meta.read_text())) if meta.is_file() else None
    return parse_results(results.read_text(), str(results)), record


def compare_runs(base_dir: Path, run_dir_: Path, mesa_fails: dict[str, str] | None = None,
                 out=print) -> Comparison:
    base, b_rec = load_run(base_dir)
    run, r_rec = load_run(run_dir_)
    if b_rec and r_rec:
        if b_rec.plan != r_rec.plan:
            raise ConformanceError(
                f"different plans ({b_rec.plan} and {r_rec.plan}): the comparison needs the "
                "same console, suites, fraction and groups")
        if b_rec.mesa.split("-r")[0] != r_rec.mesa.split("-r")[0]:
            out(f"warning: Mesa {b_rec.mesa or '?'} against {r_rec.mesa or '?'}: D8 compares "
                "the same Mesa version with and without the patch")
    else:
        out("warning: a run without meta.json: the plans were not checked")
    return compare(base, run, mesa_fails)


# ---------------------------------------------------------------------------------------------
# The console


def _remote(host: str | None):
    from lume_tool.push import Remote, cable_host

    return Remote(host or cable_host())


def check_console(remote, board: str) -> None:
    """One card moves between the GA36 and the R36S: the console on the cable must be `board`."""
    got = remote.run("cat /etc/lume/board 2>/dev/null || true").strip()
    if got != board:
        raise ConformanceError(f"the console on the cable is {got or 'unknown'!r}, not {board}")


def _send_text(remote, path: str, text: str) -> None:
    from lume_tool.paths import cache_dir, ensure_dir

    local = ensure_dir(cache_dir() / "gpu-conformance") / Path(path).name
    local.write_text(text)
    q = shlex.quote(path)
    remote.run(f"mkdir -p {shlex.quote(str(Path(path).parent))} && cat > {q}.tmp && "
               f"mv -f {q}.tmp {q}", stdin=local)


def install(board: str, remote, base: str = DEVICE_DIR, out=print,
            find=None, tar_of=None, ci_texts: dict[str, str] | None = None,
            suites: tuple[str, ...] | None = None) -> dict[str, str]:
    """The test packages of the suites (default: all of the board) and Mesa CI's lists on the
    card; {package: version}. It returns with everything written to the card (sync): a console
    that restarts right after must not find half of it."""
    from lume_tool import push_hot

    b = BOARDS[board]
    base = check_dir(base)
    find = find or push_hot.find_package
    tar_of = tar_of or push_hot.hot_tar
    check_console(remote, board)
    names_ = Plan(board, suites).check().packages if suites else b.packages
    pkgs = [find(n, b.arch) for n in names_]
    # df answers nothing for a folder that is not there, and the check of the space would be skipped
    remote.run(f"mkdir -p {shlex.quote(str(Path(base).parent))}")
    need = sum(m.size for p in pkgs for m, _ in p.members if m.isreg())
    free = remote.run(f"df -Pk {shlex.quote(str(Path(base).parent))} 2>/dev/null "
                      "| awk 'NR==2{print $4}'").strip()
    if free.isdigit() and int(free) * 1024 < need + (64 << 20):
        raise ConformanceError(f"{int(free) >> 10} MiB free on the card, the suites need "
                               f"{need >> 20} MiB (plus 64 MiB)")
    root = shlex.quote(f"{base}/root")
    remote.run(f"rm -rf {root} && mkdir -p {root}")
    versions = {}
    for p in pkgs:
        out(f"send: {p.name} {p.version} ({len(p.files)} files)")
        # -o: ROMS is exFAT, no owners
        remote.run(f"tar -xof - -C {root}", stdin=tar_of(p))
        versions[p.name] = p.version
    _send_text(remote, f"{base}/root/VERSIONS",
               "".join(f"{n} {v}\n" for n, v in versions.items()))
    ci = b.mesa_ci
    if ci_texts is None:
        version = mesa_version()
        tarball = mesa_tarball(version)
        if not tarball.is_file():
            raise ConformanceError(f"no {tarball}: the skips and flakes of Mesa CI come from it "
                                   "(`lume pkg <console> mesa` downloads it)")
        ci_texts = read_mesa_ci((*ci.skips, *ci.flakes), tarball, version)
    remote.run(f"rm -rf {shlex.quote(base + '/lists')}")
    names = list_files(board)
    for kind_, paths in (("skips", ci.skips), ("flakes", ci.flakes)):
        for path, name in zip(paths, names[kind_]):
            _send_text(remote, f"{base}/lists/{name}", ci_texts.get(path, ""))
    remote.run("sync")
    out(f"lists: Mesa CI {ci.gpu}: {len(ci.skips)} skip and {len(ci.flakes)} flake files")
    return versions


_MESA_ON_CONSOLE = ("awk '/^P:/{p=substr($0,3)} /^V:/{if(p==\"mesa\")print substr($0,3)}' "
                    "/lib/apk/db/installed 2>/dev/null || true")


def start(plan: Plan, label: str, remote, base: str = DEVICE_DIR, jobs: int = DEFAULT_JOBS,
          timeout: float = DEFAULT_TIMEOUT, results: Path | None = None,
          force: bool = False, find=None, driver: Path | None = None,
          env: tuple[str, ...] = ()) -> RunRecord:
    """Writes the suite and the script on the card and starts them detached; the record."""
    plan.check()
    base = check_dir(base)
    dest = run_dir(plan.board, label, results)
    if (dest / "results.csv").exists() and not force:
        raise ConformanceError(f"{dest} already has results: another label, or --force")
    check_console(remote, plan.board)
    q = shlex.quote
    for s in plan.suites:
        if remote.run(f"test -x {q(base + '/root/' + SUITES[s].deqp)} && echo ok || true"
                      ).strip() != "ok":
            raise ConformanceError(f"{SUITES[s].package} is not on the card: "
                                   f"`lume gpu conformance install --board {plan.board}`")
    if remote.run("pidof deqp-runner || true").strip():
        raise ConformanceError("deqp-runner is already running on the console")
    versions = dict(ln.split(" ", 1) for ln in remote.run(
        f"cat {q(base + '/root/VERSIONS')} 2>/dev/null || true").splitlines() if " " in ln)
    record = RunRecord(plan=plan.as_dict(), label=label, packages=versions,
                       mesa=remote.run(_MESA_ON_CONSOLE).strip(),
                       started=datetime.now(timezone.utc).isoformat(timespec="seconds"),
                       driver=hashlib.sha256(driver.read_bytes()).hexdigest() if driver else "",
                       env=list(env))
    script = run_script(plan, label, base, jobs, timeout, driver=driver.name if driver else "",
                        env=env)
    if driver:
        to = f"{DEQP_LIB_DIR}/{driver.name}"
        remote.run(f"mkdir -p {DEQP_LIB_DIR} && cat > {to}", stdin=driver)
        if record.driver not in remote.run(f"sha256sum {to}"):
            raise ConformanceError("the driver did not arrive whole")
    thinned = {}
    if plan.fraction > 1:
        # the thinned caselists come from the packages on the PC (out/repo), the same build as
        # the card's (VERSIONS)
        from lume_tool import push_hot

        find = find or push_hot.find_package
        arch = BOARDS[plan.board].arch
        for s in plan.suites:
            suite = SUITES[s]
            pkg = find(suite.package, arch)
            if versions.get(pkg.name) not in (None, pkg.version):
                raise ConformanceError(f"{pkg.name}: {pkg.version} in out/repo, "
                                       f"{versions[pkg.name]} on the card: install again")
            thinned[s] = f"{base}/runs/{label}.{s}.txt"
            _send_text(remote, thinned[s], thinned_caselist(suite, plan.fraction, pkg.members))
    _send_text(remote, f"{base}/runs/{label}.toml", suite_toml(plan, f"{base}/root", thinned))
    _send_text(remote, f"{base}/runs/{label}.sh", script)
    dest.mkdir(parents=True, exist_ok=True)
    for old in RESULT_FILES:
        (dest / old).unlink(missing_ok=True)
    (dest / "meta.json").write_text(json.dumps(asdict(record), indent=2) + "\n")
    remote.run(f"nohup sh {q(base + '/runs/' + label + '.sh')} </dev/null >/dev/null 2>&1 &")
    return record


def status(label: str, remote, base: str = DEVICE_DIR) -> tuple[int | None, str]:
    """(exit code, None while running; the last line of the runner's log)."""
    out = shlex.quote(f"{check_dir(base)}/runs/{check_label(label)}")
    text = remote.run(f"cat {out}/exit 2>/dev/null || echo running ; "
                      f"tail -n 1 {out}/runner.log 2>/dev/null || true").splitlines()
    first = text[0].strip() if text else "running"
    last = text[1].strip() if len(text) > 1 else ""
    return (int(first) if first.lstrip("-").isdigit() else None), last


def fetch(board: str, label: str, remote, base: str = DEVICE_DIR,
          results: Path | None = None, run=None) -> Path:
    """results.csv, failures.csv and runner.log of a finished run, into its label folder."""
    import subprocess

    out = f"{check_dir(base)}/runs/{check_label(label)}"
    cmd = (f"cd {shlex.quote(out)} && test -f exit && set -- && "
           "for f in runner.log driver opened stopped paused out/results.csv out/failures.csv; do "
           "if [ -f \"$f\" ]; then set -- \"$@\" \"$f\"; fi; done && tar -czf - \"$@\"")
    r = (run or subprocess.run)([*remote.base, cmd], stdin=subprocess.DEVNULL,
                                capture_output=True)
    if r.returncode != 0 or not r.stdout:
        raise ConformanceError(f"no finished run {label!r} on the console "
                               f"({r.stderr.decode(errors='replace').strip() or 'not done'})")
    dest = run_dir(board, label, results)
    dest.mkdir(parents=True, exist_ok=True)
    with tarfile.open(fileobj=io.BytesIO(r.stdout), mode="r:gz") as tar:
        for m in tar:
            name = Path(m.name).name
            if m.isfile() and name in RESULT_FILES:
                (dest / name).write_bytes(tar.extractfile(m).read())
    if not (dest / "results.csv").is_file():
        raise ConformanceError(f"run {label!r} ended without results.csv (see "
                               f"{dest / 'runner.log'})")
    return dest


# ---------------------------------------------------------------------------------------------
# CLI


def add_parser(gs: argparse._SubParsersAction) -> None:
    """`lume gpu conformance <action>` under the `lume gpu` parser of gpu_corpus."""
    c = gs.add_parser("conformance", help="dEQP and VK-CTS against the baseline of the same "
                                          "console (the gate of each patch, D8)")
    cs = c.add_subparsers(dest="conformance_command", required=True, metavar="<action>")

    def common(p, host: bool = True):
        p.add_argument("--board", required=True, choices=sorted(BOARDS))
        if host:
            p.add_argument("--host", help="the console's address (default: the USB network)")
            p.add_argument("--dir", default=DEVICE_DIR,
                           help=f"folder on the card (default {DEVICE_DIR})")

    i = cs.add_parser("install", help="send deqp-runner and the dEQP suites (out/repo) and "
                                      "Mesa CI's skips and flakes to the card")
    common(i)
    i.add_argument("--suites", help="comma-separated: send only what these need (default: all of the board)")
    r = cs.add_parser("run", help="run the plan on the console and fetch the results")
    common(r)
    r.add_argument("--label", required=True,
                   help="name of the run, e.g. base or the patch (var/lume-gpu/conformance/)")
    r.add_argument("--suites", help="comma-separated (default: all of the board)")
    r.add_argument("--fraction", type=int, default=1,
                   help="every Nth test (1 = the whole suite, the default)")
    r.add_argument("--include", action="append", default=[], metavar="REGEX",
                   help="a group the patch touches, run whole (repeatable)")
    r.add_argument("--jobs", type=int, default=DEFAULT_JOBS)
    r.add_argument("--timeout", type=float, default=DEFAULT_TIMEOUT, help="per test, seconds")
    r.add_argument("--driver", type=Path, metavar="LIBGALLIUM",
                   help="a driver to try from a folder in RAM (default: the installed one)")
    r.add_argument("--env", action="append", default=[], metavar="KEY=VALUE",
                   help="a variable for the driver, e.g. mesa_glthread=true (repeatable)")
    r.add_argument("--no-wait", action="store_true", help="start it and return (`fetch` later)")
    r.add_argument("--force", action="store_true", help="replace the results of the label")
    f = cs.add_parser("fetch", help="fetch the results of a finished run")
    common(f)
    f.add_argument("--label", required=True)
    m = cs.add_parser("compare", help="compare a run with the baseline (exit 1: gate failed)")
    common(m, host=False)
    m.add_argument("base", help="label (or folder) of the baseline, Mesa without the patch")
    m.add_argument("run", help="label (or folder) of the run with the patch")
    m.add_argument("--limit", type=int, default=50, help="tests listed per class")
    m.add_argument("--mesa-tarball", type=Path,
                   help="Mesa tarball for Mesa CI's expected failures (default: distfiles)")


def _label_or_dir(board: str, value: str) -> Path:
    """A folder when the value has a '/', else a label of the board."""
    return Path(value) if "/" in value else run_dir(board, value)


def _plan_from_args(args) -> Plan:
    suites = (tuple(s.strip() for s in args.suites.split(",") if s.strip()) if args.suites
              else BOARDS[args.board].suites)
    return Plan(args.board, suites, args.fraction, tuple(args.include)).check()


def main_conformance(args: argparse.Namespace, sleep=time.sleep, poll: float = 30.0) -> int:
    from lume_tool.push import PushError

    try:
        cmd = args.conformance_command
        if cmd == "compare":
            fails, note = mesa_ci_fails(args.board, args.mesa_tarball)
            c = compare_runs(_label_or_dir(args.board, args.base),
                             _label_or_dir(args.board, args.run), fails)
            print(report(c, args.limit, note))
            return 0 if c.ok else 1
        remote = _remote(args.host)
        if cmd == "install":
            suites = tuple(s.strip() for s in (args.suites or "").split(",") if s.strip())
            versions = install(args.board, remote, args.dir, suites=suites or None)
            print("ok: " + ", ".join(f"{n} {v}" for n, v in versions.items()))
            return 0
        if cmd == "run":
            plan = _plan_from_args(args)
            start(plan, args.label, remote, args.dir, args.jobs, args.timeout,
                  force=args.force, driver=args.driver, env=tuple(args.env))
            print(f"started: {args.label} ({', '.join(plan.suites)}, fraction {plan.fraction}"
                  f"{', groups ' + ' '.join(plan.includes) if plan.includes else ''})")
            if args.no_wait:
                return 0
            while True:
                code, last = status(args.label, remote, args.dir)
                if code is not None:
                    break
                if last:
                    print(f"  {last}", flush=True)
                sleep(poll)
            dest = fetch(args.board, args.label, remote, args.dir)
            print(f"done: deqp-runner exit {code}; results in {dest}")
            for name in ("driver", "opened", "stopped"):
                if (dest / name).is_file():
                    print(f"  {name}: {(dest / name).read_text().strip()}")
            return 0
        if cmd == "fetch":
            print(f"results in {fetch(args.board, args.label, remote, args.dir)}")
            return 0
        return 2
    except (ConformanceError, PushError) as e:
        print(f"error: {e}", file=sys.stderr)
        return 2
