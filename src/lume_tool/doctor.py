"""`lume doctor`: checks what a full build needs and says how to fix what is missing.

One line per check: `OK`, `WARN` or `FAIL`, the reason and (when not OK) the exact fix.
Exit code 0 only when nothing FAILs (a WARN does not stop a build). `lume release` runs
this first. Every input is injectable (`Env`), so the tests need no podman, no /proc and
no real disk.
"""

from __future__ import annotations

import os
import shutil
import subprocess
from dataclasses import dataclass, field
from pathlib import Path
from typing import Callable

OK, WARN, FAIL = "OK", "WARN", "FAIL"

# The README says ~17 GB for a cache with the layers built. Below that, a build may still
# work (a warm cache needs less), so it is a warning. Below 8 GB it cannot work from an
# empty cache: the kernel sources and build trees, the two Alpine builder images and the
# package repositories of one layer already take about that much, so the build would die
# in the middle with "no space left on device".
DISK_WARN_GB = 17
DISK_FAIL_GB = 8

BINFMT_DIR = Path("/proc/sys/fs/binfmt_misc")
# the binfmt_misc entries the armv7 and aarch64 builders (podman --platform) run through
BINFMT_ENTRIES = (("armv7", "qemu-arm"), ("aarch64", "qemu-aarch64"))


@dataclass
class Check:
    name: str
    status: str
    message: str
    fix: str = ""

    def line(self) -> str:
        text = f"{self.status:<4}  {self.name}: {self.message}"
        if self.fix and self.status != OK:
            text += f" -> fix: {self.fix}"
        return text


def _default_run(cmd: list[str]) -> subprocess.CompletedProcess:
    return subprocess.run(cmd, capture_output=True, text=True, timeout=30, check=False)


@dataclass
class Env:
    """Everything the checks read from the machine."""

    repo_root: Path
    cache: Path
    which: Callable[[str], str | None] = shutil.which
    run: Callable[[list[str]], subprocess.CompletedProcess] = _default_run
    environ: dict = field(default_factory=lambda: dict(os.environ))
    binfmt_dir: Path = BINFMT_DIR
    disk_usage: Callable[[Path], object] = shutil.disk_usage
    # other checkouts whose .venv counts (a git worktree uses the main repository's)
    extra_venv_roots: tuple[Path, ...] = ()


def check_podman(env: Env) -> Check:
    name = "podman"
    if not env.which("podman"):
        return Check(name, FAIL, "not installed",
                     "install it, e.g. `sudo dnf install podman` or `sudo apt install podman`")
    try:
        r = env.run(["podman", "info", "--format", "{{.Host.Security.Rootless}}"])
    except (OSError, subprocess.SubprocessError) as e:
        return Check(name, FAIL, f"`podman info` failed ({e})",
                     "run `podman info` and fix what it reports")
    if r.returncode != 0:
        detail = (r.stderr or r.stdout).strip().splitlines()
        return Check(name, FAIL, "`podman info` failed" + (f" ({detail[-1]})" if detail else ""),
                     "run it as your user (not root) and fix what `podman info` reports; "
                     "rootless needs subuid/subgid: `sudo usermod --add-subuids "
                     "100000-165535 --add-subgids 100000-165535 $USER`")
    if r.stdout.strip().lower() != "true":
        return Check(name, FAIL, "not running rootless",
                     "run lume as your normal user, without sudo")
    return Check(name, OK, "installed and rootless")


def check_binfmt(env: Env) -> list[Check]:
    checks = []
    fix = ("install qemu-user-static (`sudo dnf install qemu-user-static` or `sudo apt "
           "install qemu-user-static binfmt-support`), then `sudo systemctl restart "
           "systemd-binfmt`")
    for arch, entry in BINFMT_ENTRIES:
        name = f"binfmt {arch}"
        path = env.binfmt_dir / entry
        try:
            first = path.read_text().splitlines()[0].strip()
        except (OSError, IndexError):
            checks.append(Check(name, FAIL, f"{entry} is not registered in binfmt_misc", fix))
            continue
        if first != "enabled":
            checks.append(Check(name, FAIL, f"{entry} is registered but {first or 'empty'}",
                                "enable it: `sudo systemctl restart systemd-binfmt`"))
        else:
            checks.append(Check(name, OK, f"{entry} registered and enabled"))
    return checks


def check_venv(env: Env) -> Check:
    name = "venv/uv"
    venv = any((root / ".venv" / "bin" / "python").exists()
               for root in (env.repo_root, *env.extra_venv_roots))
    uv = bool(env.which("uv"))
    if not uv and not venv:
        return Check(name, FAIL, "uv is not installed and there is no .venv",
                     "install uv (https://docs.astral.sh/uv/), then `uv sync` in the "
                     "repository")
    if not venv:
        return Check(name, FAIL, ".venv is missing", "run `uv sync` in the repository")
    if not uv:
        return Check(name, WARN, ".venv exists but uv is not in the PATH",
                     "install uv (https://docs.astral.sh/uv/) to use `uv run lume ...`")
    return Check(name, OK, ".venv and uv present")


def _existing_parent(path: Path) -> Path:
    while not path.exists() and path != path.parent:
        path = path.parent
    return path


def check_disk(env: Env) -> Check:
    name = "disk space"
    where = _existing_parent(env.cache)
    try:
        free = env.disk_usage(where).free
    except OSError as e:
        return Check(name, WARN, f"could not read the free space of {where} ({e})",
                     "check it with `df -h`")
    gb = free / 1e9
    detail = f"{gb:.1f} GB free where the cache is ({env.cache})"
    if gb < DISK_FAIL_GB:
        return Check(name, FAIL, f"{detail}, below the {DISK_FAIL_GB} GB a build needs from an "
                     "empty cache",
                     f"free space, or point LUME_CACHE to a bigger disk; `uv run lume clean` "
                     f"lists what a build redoes by itself")
    if gb < DISK_WARN_GB:
        return Check(name, WARN, f"{detail}, below the ~{DISK_WARN_GB} GB of a full cache",
                     "free space (`uv run lume clean --yes`) or set LUME_CACHE to a bigger "
                     "disk, unless the cache is already built")
    return Check(name, OK, detail)


def _readable_file(env: Env, var: str) -> tuple[str, str | None]:
    """('unset'|'ok'|'bad', path) for an environment variable that points to a file."""
    value = env.environ.get(var)
    if not value:
        return "unset", None
    p = Path(value)
    return ("ok" if p.is_file() and os.access(p, os.R_OK) else "bad"), value


def check_factory(env: Env) -> list[Check]:
    from lume_tool import r36s_vendor, vendor

    vendor_dir = env.cache / "vendor"
    out = []
    for label, var, cached in (
        ("GA36 factory boot area", vendor.ENV_VAR,
         [vendor_dir / "ga36-factory-128M.bin"]),
        ("R36S factory boot chain", r36s_vendor.ENV_VAR,
         [vendor_dir / r.cache_name for r in r36s_vendor.REGIONS]
         + [vendor_dir / "r36s-boot" / n for n in r36s_vendor.BOOT_FILES]),
    ):
        state, value = _readable_file(env, var)
        if all(p.is_file() for p in cached):
            out.append(Check(label, OK, f"already extracted in {vendor_dir}"))
        elif state == "ok":
            out.append(Check(label, OK, f"{var}={value} will be extracted on the first build"))
        elif state == "bad":
            out.append(Check(label, FAIL, f"{var}={value} is not a readable file",
                             f"fix the path, or copy the original card again (see README, "
                             f"\"Bootloaders dos aparelhos\")"))
        else:
            out.append(Check(label, FAIL, f"not in {vendor_dir} and {var} is not set",
                             f"copy the first MiB of the device's original card and run with "
                             f"{var}=<file> (see README, \"Bootloaders dos aparelhos\")"))
    return out


def check_git(env: Env) -> Check:
    name = "git tree"
    try:
        r = env.run(["git", "-C", str(env.repo_root), "status", "--porcelain"])
    except (OSError, subprocess.SubprocessError) as e:
        return Check(name, WARN, f"could not run git ({e})", "install git")
    if r.returncode != 0:
        return Check(name, WARN, "not a git checkout, so build.json cannot name the commit",
                     "use a clone of the repository")
    n = len([line for line in r.stdout.splitlines() if line.strip()])
    if n:
        return Check(name, WARN, f"{n} uncommitted change(s): the image will not match any "
                     "commit", "commit or stash them (`git status -s`)")
    return Check(name, OK, "clean")


def run_checks(env: Env) -> list[Check]:
    return [check_podman(env), *check_binfmt(env), check_venv(env), check_disk(env),
            *check_factory(env), check_git(env)]


def default_env() -> Env:
    from lume_tool.paths import REPO_ROOT, _main_repo_root, cache_dir

    return Env(repo_root=REPO_ROOT, cache=cache_dir(),
               extra_venv_roots=(_main_repo_root(REPO_ROOT),))


def main_doctor(env: Env | None = None, out: Callable[[str], None] = print) -> int:
    """Print one line per check; 0 when nothing FAILs."""
    checks = run_checks(env or default_env())
    for c in checks:
        out(c.line())
    fails = sum(c.status == FAIL for c in checks)
    warns = sum(c.status == WARN for c in checks)
    out(f"doctor: {len(checks)} checks, {fails} FAIL, {warns} WARN"
        + (" -- fix the FAIL lines and run it again" if fails else ""))
    return 1 if fails else 0
