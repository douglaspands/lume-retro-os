"""Vendored crates of the deqp-runner package (aports/deqp-runner, lume-gpu task 4.5).

abuild only sees `aports/` in its container and the Rust build is offline, as for
lume-launcher (launcher_stage). Before the package is built, `stage()`:

1. takes the pinned crate (the `source=` of the APKBUILD, checked against its sha512sums) from
   the distfiles cache, downloading it when missing;
2. vendors every crate of the Cargo.lock it carries into the distfiles tarball
   `deqp-runner-vendor-<lock hash>.tar.gz` (`cargo vendor` on the PC, once; checked by its
   `.sha512` on every use; launcher_stage.ensure_vendor_tarball);
3. extracts it into `aports/deqp-runner/stage/vendor` (ignored by git) and writes the sha256 of
   that Cargo.lock in `stage/vendor.lock`, which prepare() compares with the crate's own.

Cargo then checks each vendored crate against the checksum in the Cargo.lock (`--frozen`).
"""

from __future__ import annotations

import hashlib
import re
import shutil
import tarfile
import tempfile
import urllib.request
from pathlib import Path

from lume_tool import fragments as frag
from lume_tool import launcher_stage
from lume_tool.paths import REPO_ROOT, cache_dir, ensure_dir

APORT = REPO_ROOT / "aports" / "deqp-runner"
LOCK_MARKER = "vendor.lock"


class StageError(RuntimeError):
    pass


def crate_source(text: str) -> tuple[str, str, str]:
    """(file name, URL, sha512) of the crate in the APKBUILD text."""
    pkgname, pkgver = frag._assignment(text, "pkgname"), frag._assignment(text, "pkgver")
    source = (frag._assignment(text, "source") or "").split()
    if len(source) != 1 or "::" not in source[0] or not pkgname or not pkgver:
        raise StageError("deqp-runner APKBUILD: one source `<file>::<url>` expected")

    def expand(s: str) -> str:
        return s.replace("$pkgname", pkgname).replace("$pkgver", pkgver)

    name, url = (expand(s) for s in source[0].split("::", 1))
    sums = dict((n, h) for h, n in re.findall(r"^([0-9a-f]{128})  (\S+)$", text, re.M))
    if name not in sums:
        raise StageError(f"deqp-runner APKBUILD: no sha512sums line for {name}")
    return name, url, sums[name]


def _download(url: str, dest: Path) -> None:
    req = urllib.request.Request(url, headers={"User-Agent": "lume-tool"})
    tmp = dest.with_name(dest.name + ".part")
    with urllib.request.urlopen(req, timeout=60) as r, tmp.open("wb") as f:
        shutil.copyfileobj(r, f)
    tmp.replace(dest)


def ensure_crate(text: str, distfiles: Path, fetch=None) -> Path:
    """The crate in `distfiles`, downloaded when missing, checked against the APKBUILD."""
    name, url, sha512 = crate_source(text)
    path = ensure_dir(distfiles) / name
    if not path.exists():
        (fetch or _download)(url, path)
    got = hashlib.sha512(path.read_bytes()).hexdigest()
    if got != sha512:
        raise StageError(f"{path}: sha512 does not match the APKBUILD (delete it and retry)")
    return path


def stage(aport: Path = APORT, distfiles: Path | None = None, run=None, fetch=None) -> Path:
    """Fills `<aport>/stage/vendor` with the crates of the pinned Cargo.lock; the stage."""
    text = (aport / "APKBUILD").read_text()
    distfiles = distfiles or cache_dir() / "distfiles"
    crate = ensure_crate(text, distfiles, fetch)
    dest = aport / "stage"
    with tempfile.TemporaryDirectory() as tmp:
        with tarfile.open(crate) as tar:
            tar.extractall(tmp, filter="data")
        tops = [p for p in Path(tmp).iterdir() if (p / "Cargo.lock").is_file()]
        if len(tops) != 1:
            raise StageError(f"{crate.name}: one top folder with a Cargo.lock expected")
        lock = hashlib.sha256((tops[0] / "Cargo.lock").read_bytes()).hexdigest()
        tarball = distfiles / f"deqp-runner-vendor-{lock[:16]}.tar.gz"
        launcher_stage.ensure_vendor_tarball(tops[0] / "Cargo.toml", tarball, run=run)
    marker = dest / LOCK_MARKER
    if marker.is_file() and marker.read_text().strip() == lock and (dest / "vendor").is_dir():
        return dest
    shutil.rmtree(dest / "vendor", ignore_errors=True)
    marker.unlink(missing_ok=True)
    dest.mkdir(parents=True, exist_ok=True)
    with tarfile.open(tarball) as tar:
        tar.extractall(dest, filter="data")
    marker.write_text(lock + "\n")
    return dest
