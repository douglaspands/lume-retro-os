"""The game signals of `/run/user/<uid>/lume/` on the side of the cores and of usb-gadget
(openspec lume-integration 3.1, D3; docs/SERVICOS.md section 6).

The Rust side (lume-core's signals.rs) writes and reads the sample lines of
`lume/lume-core/samples/`; here the other side, which cannot run on the PC, is held to the same
samples: the core patches that write `link-want` and read `link-cable`, and the shell lines of
usb-gadget that read `link-auto` and `link-search`. The usb-gadget suite
(tests/usb/test_usb_gadget.sh) writes `link-search` from the same sample.
"""

from __future__ import annotations

import re

from lume_tool.paths import REPO_ROOT

SAMPLES = REPO_ROOT / "lume" / "lume-core" / "samples"
GADGET = REPO_ROOT / "aports" / "lume-usb" / "files" / "usr" / "libexec" / "lume" / "usb-gadget"
WANT_PATCHES = {
    "gpsp": "0002-serial-link-want-file-for-the-system.patch",
    "gambatte": "0002-libretro-link-want-and-the-cable-set-while-the-game-runs.patch",
}


def copies(core: str) -> list:
    """The patch in `_lume_patches` and its copies in the packages of the core."""
    name = WANT_PATCHES[core]
    found = [REPO_ROOT / "aports" / "_lume_patches" / f"libretro-{core}" / name]
    found += sorted(REPO_ROOT.glob(f"aports/libretro-{core}*-lume/{name}"))
    return found


def added(patch) -> str:
    """The lines a patch adds, without the `+`."""
    return "\n".join(l[1:] for l in patch.read_text(encoding="utf-8").splitlines() if l.startswith("+") and not l.startswith("+++"))


def scan(fmt: str, line: str) -> list[str] | None:
    """C `sscanf` of `%<n>s` and `%d` conversions separated by spaces: the values, or None
    when fewer convert (what the patch refuses)."""
    out: list[str] = []
    rest = line
    for conv in fmt.split():
        rest = rest.lstrip()
        m = re.fullmatch(r"%(\d*)([sd])", conv)
        assert m, conv
        word = re.match(r"\S+" if m.group(2) == "s" else r"[+-]?\d+", rest)
        if not word:
            return None
        value = word.group(0)
        if m.group(1):
            value = value[: int(m.group(1))]
        out.append(value)
        rest = rest[len(value):]
    return out


def test_the_cores_write_link_want_as_the_sample():
    sample = (SAMPLES / "link-flag").read_text(encoding="utf-8")
    assert re.fullmatch(r"\d+\n", sample)
    for core in WANT_PATCHES:
        patches = copies(core)
        assert len(patches) >= 2, core
        texts = {p.read_text(encoding="utf-8") for p in patches}
        assert len(texts) == 1, f"{core}: the copies of the patch differ"
        body = added(patches[0])
        # the pid and an end of line, nothing else
        assert re.search(r'fprintf\(f, "%d\\n", \(int\)getpid\(\)\)', body), core
        assert '"%s/link-want"' in body or '"/link-want"' in body, core


def test_gambatte_reads_link_cable_as_the_sample():
    sample = (SAMPLES / "link-cable").read_text(encoding="utf-8")
    body = added(copies("gambatte")[0])
    m = re.search(r'sscanf\(line, "([^"]+)", role, addr, &p\) != 3', body)
    assert m, "the line of link-cable is read with one sscanf"
    role, addr, port = scan(m.group(1), sample)
    # the checks of the patch: the role, the port range and an IPv4 address
    assert re.search(r'strcmp\(role, "server"\) && strcmp\(role, "client"\)', body)
    assert role in ("server", "client")
    assert "p < 1024 || p > 65535" in body and 1024 <= int(port) <= 65535
    assert "inet_pton(AF_INET, addr" in body and re.fullmatch(r"\d+(\.\d+){3}", addr)
    assert '"/link-cable"' in body
    # a line out of the format is refused, as the patch does
    assert scan(m.group(1), "server 10.55.237.17\n") is None


def test_usb_gadget_reads_the_flags_as_the_sample():
    sample = (SAMPLES / "link-flag").read_text(encoding="utf-8")
    text = GADGET.read_text(encoding="utf-8")
    # one `read -r pid` of the file, then the pid must be a living process
    for var in ("LINK_AUTO", "LINK_SEARCH"):
        assert re.search(r'read -r pid 2>/dev/null <"\$' + var + '"', text), var
    assert 'kill -0 "$pid"' in text
    # what `read -r pid` takes from the sample: the whole line, digits only
    assert sample.split("\n", 1)[0].isdigit() and sample.count("\n") == 1
