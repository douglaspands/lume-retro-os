"""`lume dev gcompat push|on|off|status`: the gcompat test detour of lume-glibc (openspec
sdl3-runtime D6, task 3.1). TEMPORARY: it exists only for the native-against-gcompat proof
(tasks 3.2 and 3.3) and goes away with the detour in task 4.2.

- `push`: download `gcompat`, `libucontext` and `musl-obstack` of Alpine (ALPINE_VERSION, repo
  `main`) for the architecture of the console on the cable (GA36 armv7, R36S aarch64) into the
  build cache, check each .apk against the APKINDEX (the SHA1 of its control segment is the
  index's `C:` checksum, and the SHA256 of its data segment is the `datahash` of its
  .PKGINFO), take the four files lume-glibc needs (the gcompat loader, libgcompat.so.0,
  libucontext.so.1, libobstack.so.1; links inside a package are resolved), and send them over
  ssh to /run/lume-gcompat/ on the console: written to a new folder, owned by root, mode 0755,
  their SHA256 checked there before the folder replaces the old one, and read back after.
  Nothing is written to the card: /run is lost at the next boot.
- `on` / `off`: create or remove the flag /run/lume/port-glibc-gcompat (a regular file of
  root): with it, a glibc port opens through gcompat (B); without it, through the glibc base
  (A). `on` refuses when the files are not on the console.
- `status`: whether the flag is on and the SHA256 of the files on the console.

The APKINDEX comes over HTTPS from the Alpine mirror; its signature is not checked here.
"""

from __future__ import annotations

import base64
import hashlib
import io
import shlex
import subprocess
import sys
import tarfile
import urllib.request
from dataclasses import dataclass
from pathlib import Path
from typing import Callable

from lume_tool.container import ALPINE_VERSION
from lume_tool.fragments import FragmentError, _members, apk_segments
from lume_tool.paths import cache_dir, ensure_dir

MIRROR = "https://dl-cdn.alpinelinux.org/alpine"
REPO = "main"
REMOTE_DIR = "/run/lume-gcompat"
FLAG = "/run/lume/port-glibc-gcompat"

# the console on the cable -> Alpine's architecture; the glibc loader name gcompat provides
CONSOLE_ARCH = {"ga36": "armv7", "r36s": "aarch64"}
LOADER = {"armv7": "ld-linux-armhf.so.3", "aarch64": "ld-linux-aarch64.so.1"}
PACKAGES = ("gcompat", "libucontext", "musl-obstack")


class GcompatError(RuntimeError):
    pass


def wanted_files(arch: str) -> dict[str, tuple[str, str]]:
    """The files lume-glibc's detour binds (name in /run/lume-gcompat -> package, path in its
    data segment), as Alpine installs them."""
    loader = LOADER[arch]
    return {
        loader: ("gcompat", f"lib/{loader}"),
        "libgcompat.so.0": ("gcompat", "lib/libgcompat.so.0"),
        "libucontext.so.1": ("libucontext", "usr/lib/libucontext.so.1"),
        "libobstack.so.1": ("musl-obstack", "usr/lib/libobstack.so.1"),
    }


# --- APKINDEX and .apk checks ------------------------------------------------------------

@dataclass(frozen=True)
class IndexEntry:
    name: str
    version: str
    arch: str
    checksum: str            # `C:`: "Q1" + base64 of the SHA1 of the control segment


def parse_apkindex(text: str) -> dict[str, IndexEntry]:
    """The entries of an APKINDEX (blank-line separated `K:value` records) by package name."""
    out: dict[str, IndexEntry] = {}
    for record in text.split("\n\n"):
        fields: dict[str, str] = {}
        for line in record.splitlines():
            if len(line) > 2 and line[1] == ":":
                fields.setdefault(line[0], line[2:])
        if {"P", "V", "A", "C"} <= fields.keys():
            out[fields["P"]] = IndexEntry(fields["P"], fields["V"], fields["A"], fields["C"])
    return out


def read_apkindex(archive: bytes) -> dict[str, IndexEntry]:
    """The APKINDEX file of an APKINDEX.tar.gz (signature segment first, then the index)."""
    for seg in apk_segments(archive):
        for m, data in _members(seg):
            if m.name == "APKINDEX":
                return parse_apkindex(data.decode("utf-8"))
    raise GcompatError("no APKINDEX in the index archive")


def control_checksum(control: bytes) -> str:
    return "Q1" + base64.b64encode(hashlib.sha1(control).digest()).decode("ascii")


def verified_data(apk: bytes, entry: IndexEntry) -> bytes:
    """The data segment (gzip) of `apk`, after checking it against the index entry: the
    control segment's checksum, the .PKGINFO name, version and arch, and its datahash."""
    try:
        segs = apk_segments(apk)
    except FragmentError as e:
        raise GcompatError(f"{entry.name}: not an .apk ({e})") from None
    if len(segs) < 3:
        raise GcompatError(f"{entry.name}: an .apk has signature, control and data segments")
    control, data = segs[-2], segs[-1]
    if control_checksum(control) != entry.checksum:
        raise GcompatError(f"{entry.name}: control checksum differs from the APKINDEX")
    info = {m.name: d for m, d in _members(control)}.get(".PKGINFO")
    if info is None:
        raise GcompatError(f"{entry.name}: no .PKGINFO")
    pkginfo: dict[str, str] = {}
    for line in info.decode("utf-8").splitlines():
        key, sep, value = line.partition(" = ")
        if sep:
            pkginfo.setdefault(key, value)
    for key, want in (("pkgname", entry.name), ("pkgver", entry.version), ("arch", entry.arch)):
        if pkginfo.get(key) != want:
            raise GcompatError(f"{entry.name}: .PKGINFO {key} is {pkginfo.get(key)!r}, "
                               f"the APKINDEX says {want!r}")
    if pkginfo.get("datahash") != hashlib.sha256(data).hexdigest():
        raise GcompatError(f"{entry.name}: the data segment does not match its datahash")
    return data


def extract(data: bytes, path: str) -> bytes:
    """Regular file `path` of a data segment, a symlink in the same package followed (relative
    targets only, a few levels)."""
    members = {m.name: (m, d) for m, d in _members(data)}
    for _ in range(4):
        if path not in members:
            raise GcompatError(f"{path} is not in the package")
        m, content = members[path]
        if m.isreg():
            return content
        if not m.issym() or m.linkname.startswith("/") or ".." in m.linkname.split("/"):
            raise GcompatError(f"{path} is neither a file nor a link inside its folder")
        path = f"{path.rsplit('/', 1)[0]}/{m.linkname}" if "/" in path else m.linkname
    raise GcompatError(f"{path}: too many links")


# --- download --------------------------------------------------------------------------

def arch_cache(arch: str) -> Path:
    return cache_dir() / "gcompat-detour" / f"alpine-{ALPINE_VERSION}" / arch


def _download(url: str) -> bytes:
    req = urllib.request.Request(url, headers={"User-Agent": "lume-tool"})
    with urllib.request.urlopen(req, timeout=60) as r:
        return r.read()


def collect(arch: str, download: Callable[[str], bytes] = _download,
            cache: Path | None = None) -> dict[str, bytes]:
    """The files of wanted_files(arch), from verified packages. The index is fetched every
    time (it changes); a cached .apk is used only while it still matches the index."""
    if arch not in LOADER:
        raise GcompatError(f"no gcompat files for {arch}")
    base = f"{MIRROR}/v{ALPINE_VERSION}/{REPO}/{arch}"
    index = read_apkindex(download(f"{base}/APKINDEX.tar.gz"))
    cache = cache or arch_cache(arch)
    data: dict[str, bytes] = {}
    for name in PACKAGES:
        entry = index.get(name)
        if entry is None:
            raise GcompatError(f"{name} is not in the {REPO}/{arch} APKINDEX")
        if entry.arch != arch:
            raise GcompatError(f"{name}: the APKINDEX says arch {entry.arch}, not {arch}")
        file = cache / f"{name}-{entry.version}.apk"
        apk = file.read_bytes() if file.is_file() else None
        try:
            if apk is None:
                raise GcompatError("not cached")
            data[name] = verified_data(apk, entry)
        except GcompatError:
            apk = download(f"{base}/{file.name}")
            data[name] = verified_data(apk, entry)
            ensure_dir(cache)
            part = file.with_suffix(".apk.part")
            part.write_bytes(apk)
            part.replace(file)
        print(f"{name} {entry.version} ({arch}): checked against the APKINDEX", file=sys.stderr)
    return {dest: extract(data[pkg], path) for dest, (pkg, path) in wanted_files(arch).items()}


# --- the console -----------------------------------------------------------------------

def payload(files: dict[str, bytes]) -> bytes:
    """A tar of the files, flat, root's, mode 0755."""
    buf = io.BytesIO()
    with tarfile.open(fileobj=buf, mode="w", format=tarfile.USTAR_FORMAT) as tf:
        for name in sorted(files):
            info = tarfile.TarInfo(name)
            info.size = len(files[name])
            info.mode = 0o755
            info.uid = info.gid = 0
            info.uname = info.gname = "root"
            tf.addfile(info, io.BytesIO(files[name]))
    return buf.getvalue()


def push_script(sums: dict[str, str]) -> str:
    """Console side of `push`: the tar on stdin into a new folder, each SHA256 checked, then
    the folder replaces REMOTE_DIR. Prints `ok`, or `bad <name>` and changes nothing."""
    d = shlex.quote(REMOTE_DIR)
    t = shlex.quote(REMOTE_DIR + ".new")
    checks = "".join(
        f'[ "$(sha256sum < {t}/{shlex.quote(n)} | cut -c1-64)" = {s} ] || '
        f'{{ rm -rf {t}; echo bad {shlex.quote(n)}; exit 1; }}; '
        for n, s in sorted(sums.items()))
    return (f"set -e; umask 022; rm -rf {t}; mkdir -m 0755 {t}; tar -xf - -C {t}; "
            f"chown -R 0:0 {t}; chmod 0755 {t}; chmod 0755 {t}/*; set +e; {checks}"
            f"rm -rf {d}; mv {t} {d}; sync; echo ok")


def sums_script() -> str:
    """One `<sha256>  <name>` line per file of REMOTE_DIR (nothing when it is missing)."""
    d = shlex.quote(REMOTE_DIR)
    return f'cd {d} 2>/dev/null || exit 0; for f in *; do [ -f "$f" ] && sha256sum "$f"; done; true'


def parse_sums(text: str) -> dict[str, str]:
    out = {}
    for line in text.splitlines():
        parts = line.split()
        if len(parts) == 2 and len(parts[0]) == 64:
            out[parts[1]] = parts[0]
    return out


def on_script(loader: str) -> str:
    d, f = shlex.quote(REMOTE_DIR), shlex.quote(FLAG)
    return (f"[ -f {d}/{shlex.quote(loader)} ] || {{ echo missing; exit 3; }}; "
            f"mkdir -p /run/lume; rm -f {f}; : > {f}; chown 0:0 {f}; chmod 0644 {f}; echo on")


def off_script() -> str:
    return f"rm -f {shlex.quote(FLAG)}; echo off"


def flag_script() -> str:
    f = shlex.quote(FLAG)
    return f"if [ -f {f} ] && [ ! -L {f} ]; then echo on; else echo off; fi"


Send = Callable[..., tuple[int, str]]


def cmd_push(console: str, send: Send, collect_files=collect) -> int:
    arch = CONSOLE_ARCH.get(console)
    if arch is None:
        raise GcompatError(f"the gcompat detour is only for the GA36 and the R36S, not {console}")
    files = collect_files(arch)
    want = {n: hashlib.sha256(b).hexdigest() for n, b in files.items()}
    rc, out = send(push_script(want), payload(files))
    if rc != 0 or out.strip().splitlines()[-1:] != ["ok"]:
        raise GcompatError(f"the copy to {REMOTE_DIR} failed: {out.strip()}")
    rc, out = send(sums_script())
    got = parse_sums(out)
    if rc != 0 or got != want:
        raise GcompatError(f"{REMOTE_DIR} on the console does not match: {out.strip()}")
    for n in sorted(want):
        print(f"{want[n]}  {REMOTE_DIR}/{n}")
    print(f"gcompat files in {REMOTE_DIR} ({arch}), SHA256 checked; "
          f"`lume dev gcompat on` switches glibc ports to them", file=sys.stderr)
    return 0


def cmd_switch(console: str, action: str, send: Send) -> int:
    arch = CONSOLE_ARCH.get(console)
    if arch is None:
        raise GcompatError(f"the gcompat detour is only for the GA36 and the R36S, not {console}")
    if action == "on":
        rc, out = send(on_script(LOADER[arch]))
        if rc != 0:
            raise GcompatError(f"the gcompat files are not on the console (`lume dev gcompat "
                               f"push` first): {out.strip()}")
    elif action == "off":
        rc, out = send(off_script())
        if rc != 0:
            raise GcompatError(f"could not remove {FLAG}: {out.strip()}")
    rc, flag = send(flag_script())
    rc2, sums = send(sums_script())
    if rc != 0 or rc2 != 0:
        raise GcompatError("could not read the detour state on the console")
    print(f"gcompat detour: {flag.strip()}")
    for name, sha in sorted(parse_sums(sums).items()):
        print(f"{sha}  {REMOTE_DIR}/{name}")
    return 0


def cmd_gcompat(console: str, action: str, send: Send) -> int:
    if action == "push":
        return cmd_push(console, send)
    return cmd_switch(console, action, send)


def _ssh_send(argv_for: Callable[[str], list[str]]) -> Send:
    def send(cmd: str, data: bytes | None = None) -> tuple[int, str]:
        r = subprocess.run(argv_for(cmd), input=data if data is not None else b"",
                           capture_output=True)
        if r.returncode == 255:
            raise GcompatError("ssh to the console failed: "
                               f"{r.stderr.decode(errors='replace').strip() or 'no answer'}")
        return r.returncode, (r.stdout + r.stderr).decode(errors="replace")
    return send
