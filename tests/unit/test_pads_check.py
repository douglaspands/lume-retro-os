"""The parts of tests/device/pads_check.py that need no console, and pad_read.c on a process of this PC."""
import json
import shutil
import subprocess
import sys
from pathlib import Path

import pytest

DEVICE = Path(__file__).resolve().parents[1] / "device"
sys.path.insert(0, str(DEVICE))
import pads_check as p  # noqa: E402

CATALOG = {s["id"]: s for s in json.loads(p.CATALOG.read_text())["systems"]}


def plain(system, choice, **kw):
    return {k: "+".join(sorted(v)) + ("*" if turbo else "") for k, (v, turbo) in p.expected(CATALOG[system], choice, **kw).items()}


def test_the_two_profiles_the_user_dictated():
    one, two = plain("megadrive", ("6btn", "fight")), plain("megadrive", ("6btn", "fight_block"))
    assert (one["l1"], one["r1"]) == ("Z", "C")
    assert (two["l1"], two["r1"]) == ("Y", "B")
    assert one["select"] == "Mode" and one["l2"] == ""


def test_the_automatic_pad_goes_by_the_header():
    assert [plain("megadrive", None, six=s)[b] for s in (False, True) for b in ("x", "l1", "select")] == ["", "", "", "Y", "X", "Mode"]


def test_sticks_and_turbo():
    assert plain("n64", None)["rs right"] == "C▶" and plain("n64", None)["r2"] == "Z"
    shooter = plain("n64", ("standard", "shoot_two"))
    assert (shooter["ls down"], shooter["rs down"]) == ("C▼", "stick down")
    assert plain("saturn", ("digital", "race"))["ls right"] == "Right"
    assert plain("saturn", ("3d", "race"))["ls right"] == "stick right"
    two = plain("pcengine", None)
    assert (two["y"], two["x"], two["b"], two["a"], two["l1"]) == ("II*", "I*", "II", "I", "")


def test_ports():
    up, rest = [0x7E, 0x32], [0x7F, 0x33]
    assert p.md_port(bytes(up * 4)) == {"Up"}
    # a pad of six buttons: the third time low 0000, then the other four, then 1111; X held
    assert p.md_port(bytes([*rest, *rest, 0x7F, 0x30, 0x7B, 0x3F])) == {"X", "six"}
    assert p.pce_port(bytes([0xBF, 0xBE, 0xB0, 0xB7])) == {"I", "VI", "six"}
    assert p.n64_port(bytes.fromhex("01040120080000")) == {"Z", "C▲"}
    assert p.n64_port(bytes.fromhex("0104010000" "50b0")) == {"stick right", "stick down"}
    assert p.saturn_port(bytes.fromhex("f102fff700000000")) == {"L"}
    assert p.saturn_port(bytes.fromhex("f116fff7808000ff")) == {"L", "3D"}
    assert "L without its trigger" in p.saturn_port(bytes.fromhex("f116fff780800000"))
    assert p.psx_port(bytes.fromhex("415affbf")) == {"✕"}
    assert p.PORTS["megadrive"].read(1, [p.swap(bytes(up * 4))]) == [{"Up"}]
    # the question of the kind of pad, a question with no answer yet, and the answer
    asked = [bytes.fromhex(x) for x in ("01030005000200", "010401ffffffff", "01040180000000", "01040180000001")]
    assert p.PORTS["n64"].read(0, asked) == [{"A"}]


def test_what_is_wrong_is_said():
    want = {"y": ({"II"}, True), "b": ({"II"}, False), "l2": (set(), False)}
    good = {"y": [set(), {"II"}], "b": [{"II", "six"}], "l2": [{"six"}]}
    assert p.wrong(want, good) == []
    assert p.table(good) == "Y=II (repeats), B=II, L2=-"
    bad = p.wrong(want, {"y": [{"II"}], "b": [{"I"}], "l2": [set(), {"III"}]})
    assert len(bad) == 3 and bad[1] == "b: I, want II"
    assert p.wrong({"a": ({"I"}, False)}, {}) == ["a: not read, want I"]


def test_every_case_of_the_catalog_has_an_expectation():
    for system in p.ORDER:
        for console in p.HOSTS:
            e = p.emulator_of(system, console)
            for choice in p.cases(CATALOG[system]):
                assert set(p.BUTTONS) < set(p.expected(CATALOG[system], choice))
                assert choice is None or p.pads.keys(CATALOG[system], e, *choice)


def test_names_of_files_are_not_said():
    assert p.differences({"/a/Some Game.opt": "1", "/a/retroarch.cfg": "1", "/b": "2"}, {"/a/retroarch.cfg": "2", "/b": "2"}) == "*.opt, retroarch.cfg"


@pytest.mark.skipif(not shutil.which("cc"), reason="no compiler")
def test_the_reader_finds_and_reads_another_process(tmp_path):
    tool = tmp_path / "pad_read"
    subprocess.run(["cc", "-O2", "-Wall", "-Wextra", "-Werror", "-o", tool, DEVICE / "pad_read.c"], check=True)
    # the text is put together there, so that only the bytes of the buffer have it
    code = ("import ctypes,sys; b=ctypes.create_string_buffer(b'\\x01\\x02'.ljust(32,b'\\0')+b'LUME'+b'PADS'+b'\\x7e'); "
            "print(hex(ctypes.addressof(b)),flush=True); sys.stdin.read()")
    other = subprocess.Popen([sys.executable, "-c", code], stdin=subprocess.PIPE, stdout=subprocess.PIPE, text=True)
    try:
        at = int(other.stdout.readline(), 16)
        r = subprocess.run([tool, "find", str(other.pid), "ffffffffffffff01", p.MAGIC.hex() + "??"], capture_output=True, text=True)
        if "Operation not permitted" in r.stderr or "Permission denied" in r.stderr:
            pytest.skip("this PC lets nobody read another process")
        assert f"1 {at + p.AT:x}" in r.stdout.splitlines()
        r = subprocess.run([tool, "play", str(other.pid), "2", f"{at:x}"], input="rest - 0 0 0\n", capture_output=True, text=True, check=True)
        assert p.parse_play(r.stdout) == {f"{at:x}": {"rest": [b"\x01\x02"]}}
    finally:
        other.stdin.close()
        other.wait()
