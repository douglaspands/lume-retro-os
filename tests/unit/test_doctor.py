"""`lume doctor`: every simulated failure gives the right line and exit code."""

from __future__ import annotations

import subprocess
from collections import namedtuple
from pathlib import Path

from lume_tool import doctor, r36s_vendor
from lume_tool.doctor import FAIL, OK, WARN, Env

Usage = namedtuple("Usage", "total used free")
GB = 10**9


def _cp(rc=0, out="", err=""):
    return subprocess.CompletedProcess([], rc, out, err)


def _good(tmp_path: Path, **over) -> Env:
    repo, cache, binfmt = tmp_path / "repo", tmp_path / "cache", tmp_path / "binfmt"
    (repo / ".venv/bin").mkdir(parents=True, exist_ok=True)
    (repo / ".venv/bin/python").write_text("")
    binfmt.mkdir(exist_ok=True)
    for entry in ("qemu-arm", "qemu-aarch64"):
        (binfmt / entry).write_text("enabled\ninterpreter /usr/bin/x\n")
    vendor = cache / "vendor"
    (vendor / "r36s-boot").mkdir(parents=True, exist_ok=True)
    (vendor / "ga36-factory-128M.bin").write_text("x")
    for r in r36s_vendor.REGIONS:
        (vendor / r.cache_name).write_text("x")
    for n in r36s_vendor.BOOT_FILES:
        (vendor / "r36s-boot" / n).write_text("x")

    def run(cmd):
        return _cp(0, "true\n") if cmd[0] == "podman" else _cp(0, "")

    kw = dict(repo_root=repo, cache=cache, which=lambda n: f"/usr/bin/{n}", run=run,
              environ={}, binfmt_dir=binfmt, disk_usage=lambda p: Usage(1, 1, 100 * GB))
    kw.update(over)
    return Env(**kw)


def _lines(env: Env) -> tuple[int, list[str]]:
    out: list[str] = []
    rc = doctor.main_doctor(env, out.append)
    return rc, out


def _find(lines: list[str], text: str) -> str:
    return next(line for line in lines if text in line)


def test_all_good_exits_zero(tmp_path):
    rc, lines = _lines(_good(tmp_path))
    assert rc == 0
    assert all(line.startswith(("OK", "doctor:")) for line in lines)
    assert "0 FAIL, 0 WARN" in lines[-1]


def test_podman_missing(tmp_path):
    env = _good(tmp_path, which=lambda n: None if n == "podman" else f"/usr/bin/{n}")
    rc, lines = _lines(env)
    assert rc == 1
    assert _find(lines, "podman:").startswith("FAIL") and "dnf install podman" in lines[0]


def test_podman_not_rootless_and_broken(tmp_path):
    env = _good(tmp_path, run=lambda c: _cp(0, "false\n"))
    rc, lines = _lines(env)
    assert rc == 1 and "not running rootless" in _find(lines, "podman:")
    env = _good(tmp_path, run=lambda c: _cp(125, "", "cannot find newuidmap\n"))
    rc, lines = _lines(env)
    assert rc == 1 and "newuidmap" in _find(lines, "podman:")


def test_binfmt_missing_and_disabled(tmp_path):
    env = _good(tmp_path)
    (env.binfmt_dir / "qemu-aarch64").unlink()
    (env.binfmt_dir / "qemu-arm").write_text("disabled\n")
    rc, lines = _lines(env)
    assert rc == 1
    assert _find(lines, "binfmt aarch64").startswith("FAIL")
    assert "qemu-user-static" in _find(lines, "binfmt aarch64")
    assert "disabled" in _find(lines, "binfmt armv7")


def test_venv_and_uv(tmp_path):
    env = _good(tmp_path)
    (env.repo_root / ".venv/bin/python").unlink()
    rc, lines = _lines(env)
    assert rc == 1 and "uv sync" in _find(lines, "venv/uv")
    env = _good(tmp_path, which=lambda n: None if n == "uv" else f"/usr/bin/{n}")
    (env.repo_root / ".venv/bin/python").write_text("")
    rc, lines = _lines(env)
    assert rc == 0 and _find(lines, "venv/uv").startswith("WARN")


def test_disk_thresholds(tmp_path):
    rc, lines = _lines(_good(tmp_path, disk_usage=lambda p: Usage(1, 1, 12 * GB)))
    assert rc == 0 and _find(lines, "disk space").startswith("WARN")
    rc, lines = _lines(_good(tmp_path, disk_usage=lambda p: Usage(1, 1, 5 * GB)))
    assert rc == 1 and _find(lines, "disk space").startswith("FAIL")
    assert "LUME_CACHE" in _find(lines, "disk space")


def test_factory_missing_then_env_then_bad_env(tmp_path):
    env = _good(tmp_path)
    (env.cache / "vendor" / "ga36-factory-128M.bin").unlink()
    (env.cache / "vendor" / "r36s-boot" / next(iter(r36s_vendor.BOOT_FILES))).unlink()
    rc, lines = _lines(env)
    assert rc == 1
    assert "LUME_GA36_FACTORY" in _find(lines, "GA36 factory")
    assert "LUME_R36S_FACTORY" in _find(lines, "R36S factory")
    card = tmp_path / "card.img"
    card.write_bytes(b"x")
    env.environ.update(LUME_GA36_FACTORY=str(card), LUME_R36S_FACTORY=str(tmp_path / "nope"))
    rc, lines = _lines(env)
    assert rc == 1
    assert _find(lines, "GA36 factory").startswith("OK")
    assert "not a readable file" in _find(lines, "R36S factory")
    env.environ["LUME_R36S_FACTORY"] = str(card)
    assert _lines(env)[0] == 0


def test_git_dirty_is_only_a_warning(tmp_path):
    def run(cmd):
        if cmd[0] == "podman":
            return _cp(0, "true\n")
        return _cp(0, " M a.py\n?? b\n")

    rc, lines = _lines(_good(tmp_path, run=run))
    assert rc == 0
    assert "2 uncommitted" in _find(lines, "git tree") and "WARN" in _find(lines, "git tree")
    assert "0 FAIL, 1 WARN" in lines[-1]


def test_line_format_has_status_reason_and_fix():
    c = doctor.Check("x", FAIL, "broken", "do this")
    assert c.line() == "FAIL  x: broken -> fix: do this"
    assert doctor.Check("x", OK, "fine", "unused").line() == "OK    x: fine"
    assert WARN == "WARN"
