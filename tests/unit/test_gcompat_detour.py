"""The gcompat test detour of lume-glibc (openspec sdl3-runtime D6, task 3.1; TEMPORARY,
removed in task 4.2): the dev recipe that sends Alpine's gcompat files to the console, and its
agreement with the helper. The helper itself is tested by tests/glibc/test_lume_glibc.sh."""

import gzip
import hashlib
import io
import re
import tarfile

import pytest

from lume_tool import gcompat_detour as gd
from lume_tool.paths import REPO_ROOT

HELPER = REPO_ROOT / "aports/lume-glibc/lume-glibc.c"


def _tar(entries, end=True) -> bytes:
    buf = io.BytesIO()
    tf = tarfile.open(fileobj=buf, mode="w", format=tarfile.PAX_FORMAT)
    for name, content, link in entries:
        info = tarfile.TarInfo(name)
        if link is not None:
            info.type = tarfile.SYMTYPE
            info.linkname = link
        else:
            info.size = len(content)
        tf.addfile(info, io.BytesIO(content) if link is None else None)
    tf.close()
    return buf.getvalue()


def _apk(name, version, arch, files, datahash=None):
    """A synthetic .apk v2: signature, control (.PKGINFO), data segments, each gzip."""
    data = gzip.compress(_tar(files), mtime=0)
    info = (f"pkgname = {name}\npkgver = {version}\narch = {arch}\n"
            f"datahash = {datahash or hashlib.sha256(data).hexdigest()}\n").encode()
    control = gzip.compress(_tar([(".PKGINFO", info, None)]), mtime=0)
    sig = gzip.compress(_tar([(".SIGN.RSA.test.rsa.pub", b"x" * 16, None)]), mtime=0)
    return sig + control + data, control


def _index(entries) -> bytes:
    text = "".join(f"C:{c}\nP:{n}\nV:{v}\nA:{a}\nS:1\n\n" for n, v, a, c in entries)
    sig = gzip.compress(_tar([(".SIGN.RSA.test.rsa.pub", b"x" * 16, None)]), mtime=0)
    return sig + gzip.compress(_tar([("DESCRIPTION", b"v3.24", None),
                                     ("APKINDEX", text.encode(), None)]), mtime=0)


def _mirror(arch="armv7"):
    loader = gd.LOADER[arch]
    pkgs = {
        "gcompat": ("1.1.0-r4", [("lib/", b"", None), (f"lib/{loader}", b"LOADER", None),
                                 ("lib/libgcompat.so.0", b"GCOMPAT", None),
                                 ("lib/libc.so.6", b"", "libgcompat.so.0")]),
        "libucontext": ("1.5.1-r0", [("usr/lib/libucontext.so.1", b"UCONTEXT", None),
                                     ("usr/lib/libucontext_posix.so.1", b"P", None)]),
        "musl-obstack": ("1.2.3-r2", [("usr/lib/libobstack.so.1", b"", "libobstack.so.1.0.0"),
                                      ("usr/lib/libobstack.so.1.0.0", b"OBSTACK", None)]),
        "other": ("1-r0", [("usr/bin/x", b"x", None)]),
    }
    files, index = {}, []
    for name, (ver, content) in pkgs.items():
        apk, control = _apk(name, ver, arch, content)
        files[f"{name}-{ver}.apk"] = apk
        index.append((name, ver, arch, gd.control_checksum(control)))
    base = f"{gd.MIRROR}/v3.24/main/{arch}"
    urls = {f"{base}/{k}": v for k, v in files.items()}
    urls[f"{base}/APKINDEX.tar.gz"] = _index(index)
    return urls


def test_collect_takes_the_four_files_from_checked_packages(tmp_path):
    urls = _mirror("armv7")
    got = []

    def download(url):
        got.append(url)
        return urls[url]

    files = gd.collect("armv7", download=download, cache=tmp_path)
    assert files == {"ld-linux-armhf.so.3": b"LOADER", "libgcompat.so.0": b"GCOMPAT",
                     "libucontext.so.1": b"UCONTEXT", "libobstack.so.1": b"OBSTACK"}
    assert sorted(p.name for p in tmp_path.iterdir()) == [
        "gcompat-1.1.0-r4.apk", "libucontext-1.5.1-r0.apk", "musl-obstack-1.2.3-r2.apk"]
    # second run: only the index is downloaded again, the cached packages still match it
    got.clear()
    assert gd.collect("armv7", download=download, cache=tmp_path) == files
    assert [u.rsplit("/", 1)[-1] for u in got] == ["APKINDEX.tar.gz"]


def test_collect_aarch64_loader(tmp_path):
    urls = _mirror("aarch64")
    files = gd.collect("aarch64", download=urls.__getitem__, cache=tmp_path)
    assert files["ld-linux-aarch64.so.1"] == b"LOADER"


def test_a_cached_package_that_no_longer_matches_is_downloaded_again(tmp_path):
    urls = _mirror("armv7")
    (tmp_path / "gcompat-1.1.0-r4.apk").write_bytes(b"stale")
    files = gd.collect("armv7", download=urls.__getitem__, cache=tmp_path)
    assert files["libgcompat.so.0"] == b"GCOMPAT"
    assert (tmp_path / "gcompat-1.1.0-r4.apk").read_bytes() != b"stale"


def test_control_checksum_must_match_the_index():
    apk, control = _apk("gcompat", "1.1.0-r4", "armv7", [("lib/a", b"a", None)])
    entry = gd.IndexEntry("gcompat", "1.1.0-r4", "armv7", gd.control_checksum(control))
    assert gd.verified_data(apk, entry)
    bad = gd.IndexEntry("gcompat", "1.1.0-r4", "armv7", "Q1" + "A" * 28)
    with pytest.raises(gd.GcompatError, match="control checksum"):
        gd.verified_data(apk, bad)


def test_datahash_must_match_the_data_segment():
    apk, control = _apk("gcompat", "1.1.0-r4", "armv7", [("lib/a", b"a", None)],
                        datahash="0" * 64)
    entry = gd.IndexEntry("gcompat", "1.1.0-r4", "armv7", gd.control_checksum(control))
    with pytest.raises(gd.GcompatError, match="datahash"):
        gd.verified_data(apk, entry)


def test_pkginfo_must_name_the_indexed_package_and_arch():
    apk, control = _apk("gcompat", "1.1.0-r4", "aarch64", [("lib/a", b"a", None)])
    entry = gd.IndexEntry("gcompat", "1.1.0-r4", "armv7", gd.control_checksum(control))
    with pytest.raises(gd.GcompatError, match="arch"):
        gd.verified_data(apk, entry)


def test_extract_refuses_links_out_of_the_folder():
    data = gzip.compress(_tar([("lib/x", b"", "../etc/shadow"), ("lib/y", b"", "/etc/shadow")]))
    for path in ("lib/x", "lib/y"):
        with pytest.raises(gd.GcompatError):
            gd.extract(data, path)


def test_parse_apkindex_reads_real_record_shape():
    text = ("C:Q1zmR63U4WBS2vITT+ryYz4AIcObQ=\nP:gcompat\nV:1.1.0-r4\nA:armv7\nS:29822\n"
            "D:so:libc.musl-armv7.so.1 so:libobstack.so.1 so:libucontext.so.1\n"
            "p:libc6-compat=1.1.0-r4 so:ld-linux-armhf.so.3=3 so:libgcompat.so.0=0\n\n")
    e = gd.parse_apkindex(text)["gcompat"]
    assert (e.version, e.arch, e.checksum) == ("1.1.0-r4", "armv7", "Q1zmR63U4WBS2vITT+ryYz4AIcObQ=")


def test_payload_is_flat_root_owned_executable():
    tf = tarfile.open(fileobj=io.BytesIO(gd.payload({"b": b"2", "a": b"1"})))
    members = tf.getmembers()
    assert [m.name for m in members] == ["a", "b"]
    assert all(m.uid == 0 and m.gid == 0 and m.mode == 0o755 and m.isreg() for m in members)


def test_push_checks_every_sum_and_reads_them_back():
    files = {"ld-linux-armhf.so.3": b"L", "libgcompat.so.0": b"G",
             "libucontext.so.1": b"U", "libobstack.so.1": b"O"}
    sums = {n: hashlib.sha256(b).hexdigest() for n, b in files.items()}
    calls = []

    def send(cmd, data=None):
        calls.append((cmd, data))
        if cmd == gd.sums_script():
            return 0, "".join(f"{s}  {n}\n" for n, s in sums.items())
        return 0, "ok\n"

    assert gd.cmd_push("ga36", send, collect_files=lambda arch: files) == 0
    script, data = calls[0]
    for n, s in sums.items():
        assert f"/run/lume-gcompat.new/{n} | cut -c1-64)\" = {s} ]" in script
    assert script.index("rm -rf /run/lume-gcompat;") > script.index(sums["libgcompat.so.0"])
    assert "chown -R 0:0" in script and "chmod 0755" in script
    assert data == gd.payload(files)

    def bad_readback(cmd, data=None):
        return (0, "0" * 64 + "  libgcompat.so.0\n") if cmd == gd.sums_script() else (0, "ok\n")

    with pytest.raises(gd.GcompatError, match="does not match"):
        gd.cmd_push("ga36", bad_readback, collect_files=lambda arch: files)
    with pytest.raises(gd.GcompatError, match="failed"):
        gd.cmd_push("ga36", lambda cmd, data=None: (1, "bad libgcompat.so.0\n"),
                    collect_files=lambda arch: files)


def test_push_picks_the_arch_of_the_console_and_refuses_the_vm():
    seen = []

    def collect_files(arch):
        seen.append(arch)
        raise gd.GcompatError("stop")

    for console in ("ga36", "r36s"):
        with pytest.raises(gd.GcompatError, match="stop"):
            gd.cmd_push(console, lambda *a: (0, ""), collect_files=collect_files)
    assert seen == ["armv7", "aarch64"]
    with pytest.raises(gd.GcompatError, match="only for the GA36 and the R36S"):
        gd.cmd_gcompat("vm", "push", lambda *a: (0, ""))


def test_on_off_scripts():
    on = gd.on_script("ld-linux-armhf.so.3")
    assert on.startswith("[ -f /run/lume-gcompat/ld-linux-armhf.so.3 ] || { echo missing; exit 3; }")
    assert ": > /run/lume/port-glibc-gcompat; chown 0:0 /run/lume/port-glibc-gcompat" in on
    assert gd.off_script() == "rm -f /run/lume/port-glibc-gcompat; echo off"
    with pytest.raises(gd.GcompatError, match="push"):
        gd.cmd_switch("ga36", "on", lambda cmd, data=None: (3, "missing"))


def test_the_helper_and_the_recipe_agree():
    text = HELPER.read_text()
    assert f'#define P_DETOUR ROOT "{gd.FLAG}"' in text
    assert f'#define P_GCOMPAT ROOT "{gd.REMOTE_DIR}"' in text
    block = re.search(r"GCOMPAT_FILES\[\] = \{(.*?)\};", text, re.S).group(1)
    names = [n.strip() for n in block.replace("\n", " ").split(",") if n.strip()]
    for arch in ("armv7", "aarch64"):
        wanted = sorted(gd.wanted_files(arch))
        assert sorted(gd.LOADER[arch] if n == "LOADER" else n.strip('"') for n in names) == wanted
    # the helper's loader names per arch are gcompat's
    assert '#define LOADER "ld-linux-armhf.so.3"' in text
    assert '#define LOADER "ld-linux-aarch64.so.1"' in text
    assert gd.CONSOLE_ARCH == {"ga36": "armv7", "r36s": "aarch64"}


def test_no_image_list_names_gcompat():
    # the detour is a test of the running image only: gcompat never enters an image list here
    lists = [REPO_ROOT / "rootfs/packages.txt", REPO_ROOT / "rootfs/slots.toml",
             *(REPO_ROOT / "board").glob("*/*packages*.txt")]
    for path in lists:
        if path.exists():
            assert not re.search(r"\b(gcompat|libucontext|musl-obstack)\b", path.read_text()), path
