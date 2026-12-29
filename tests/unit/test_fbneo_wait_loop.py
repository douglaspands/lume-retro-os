"""The check of patch 0001 of FBNeo (deco32): only a real wait loop may be skipped.

The function is taken from the patch itself and built for the PC, with small programs made here."""
import re
import shutil
import subprocess

import pytest

from lume_tool import cores_lume
from lume_tool.paths import REPO_ROOT

PATCH = REPO_ROOT / "aports/_lume_patches/libretro-fbneo/0001-lume-deco32-wait-loop.patch"
LDRB, LDR, STR, CMP, NOP = 0xE4DC9000, 0xE59F9000, 0xE48B8000, 0xE3590000, 0xE1A00000
AT = 0x100


def branch(cond: int, words: int) -> int:
    """A branch to `words` instructions from itself."""
    return cond << 28 | 0x0A000000 | (words - 2) & 0xFFFFFF


BNE_BACK, B_BACK = branch(1, -8), branch(0xE, -8)
PROGRAMS = {
    "ldrb, cmp, bne back over it": ([LDRB, CMP, BNE_BACK], 1),
    "ldr with one more step": ([LDR, NOP, CMP, BNE_BACK], 1),
    "the branch goes to the load itself": ([LDRB, CMP, branch(1, -2)], 1),
    "no load": ([NOP, CMP, BNE_BACK], 0),
    "a store is not a load": ([STR, CMP, BNE_BACK], 0),
    "always branches": ([LDRB, CMP, B_BACK], 0),
    "branches forward": ([LDRB, CMP, branch(1, 6)], 0),
    "back, but only to after the load": ([LDRB, CMP, NOP, branch(1, -2)], 0),
    "too far back": ([LDRB, CMP, branch(1, -80)], 0),
    "the branch is too late": ([LDRB, CMP, NOP, NOP, NOP, BNE_BACK], 0),
}


def added() -> str:
    text = PATCH.read_bytes().decode("latin-1").replace("\r\n", "\n")
    return "\n".join(line[1:] for line in text.split("\n") if line.startswith("+") and not line.startswith("+++"))


def test_the_check_knows_a_wait_loop(tmp_path):
    cc = shutil.which("cc")
    if not cc:
        pytest.skip("no C compiler")
    function = re.search(r"static INT32 speedhack_is_wait_loop\(\)\n\{.*?\n\}\n", added(), re.S).group(0)
    cases = "".join(f"\tcheck({AT}, (UINT32[8]){{{', '.join(map(hex, code))}}});\n" for code, _ in PROGRAMS.values())
    source = tmp_path / "t.c"
    source.write_text(
        "#include <stdio.h>\n#include <string.h>\ntypedef int INT32; typedef unsigned UINT32; typedef unsigned char UINT8;\n"
        "#define BURN_ENDIAN_SWAP_INT32(x) (x)\nstatic _Alignas(4) UINT8 DrvARMROM[0x100000]; static INT32 speedhack_address;\n"
        + function +
        "static void check(INT32 at, const UINT32 *code) {\n\tmemset(DrvARMROM, 0, sizeof DrvARMROM);\n"
        "\tmemcpy(DrvARMROM + at, code, 32);\n\tspeedhack_address = at;\n\tprintf(\"%d\\n\", speedhack_is_wait_loop());\n}\n"
        "int main(void) {\n" + cases +
        "\tspeedhack_address = 0; printf(\"%d\\n\", speedhack_is_wait_loop());\n"
        "\tspeedhack_address = 0x100000; printf(\"%d\\n\", speedhack_is_wait_loop());\n\treturn 0;\n}\n")
    subprocess.run([cc, "-Wall", "-Werror", "-o",
                    str(tmp_path / "t"), str(source)], check=True)
    got = subprocess.run([str(tmp_path / "t")], check=True, capture_output=True, text=True).stdout.split()
    assert dict(zip([*PROGRAMS, "no address", "outside of the program"], got, strict=True)) == {
        **{name: str(want) for name, (_, want) in PROGRAMS.items()}, "no address": "0", "outside of the program": "0"}


def test_a_console_without_the_patch_cannot_join_a_match():
    """lume-link compares display_version, so the patched builds have one of their own."""
    builds = [v for v in cores_lume.VARIANTS if v.upstream == "libretro-fbneo"]
    assert builds
    for v in builds:
        text = (REPO_ROOT / "aports" / v.package / "APKBUILD").read_text()
        assert text.count('display_version = "v1.0.0.03-lume1"') == 2, v.package  # written and checked
    assert "lume1" not in (REPO_ROOT / "aports/libretro-fbneo/APKBUILD").read_text()


def test_the_switch_is_on_in_the_five_lists_of_the_board():
    assert len(re.findall(r"^\t\{0x[0-9a-f]+, 0xff, 0xff, 0x01, NULL", added(), re.M)) == 5
