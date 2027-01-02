"""The button profile and the pad of one game (aports/retroarch patch 0045, controller-profiles 2.2): the
header of the patch compiled alone and given the keys that the launcher sends. The whole RetroArch with
them: tests/retroarch/pads.py."""

import re
import shutil
import subprocess
import tarfile
from pathlib import Path

import pytest

from lume_tool.paths import REPO_ROOT, cache_dir

PATCH = REPO_ROOT / "aports/retroarch/0045-lume-the-button-profile-of-a-game.patch"
SRC = cache_dir() / "distfiles/retroarch-1.22.2.tar.gz"
# the order of the libretro buttons, then of the half axes in input_remap_ids
IDS = ("b y select start up down left right a x l r l2 r2 l3 r3 "
       "l_x+ l_x- l_y+ l_y- r_x+ r_x- r_y+ r_y-").split()
DRIVER = r"""
#include <stdio.h>
#include "lume_pad.h"

/* map <text> | type <text> | option <text> <name> <size> */
int main(int argc, char **argv)
{
   unsigned i, to[LUME_PAD_IDS];
   char s[256];
   if (!strcmp(argv[1], "type"))
      printf("%u", lume_pad_parse_type(argv[2]));
   else if (!strcmp(argv[1], "option"))
      printf("%s", lume_core_option(argv[2], argv[3], s, (size_t)atoi(argv[4])) ? s : "(none)");
   else if (!lume_pad_parse(argv[2], to))
      printf("refused");
   else
      for (i = 0; i < LUME_PAD_IDS; i++)
         printf("%u ", to[i]);
   return argc < 3;
}
"""


@pytest.fixture(scope="module")
def ask(tmp_path_factory):
    cc = shutil.which("cc") or shutil.which("gcc")
    if cc is None or not SRC.exists():
        pytest.skip("needs a C compiler and the cached RetroArch tarball")
    d: Path = tmp_path_factory.mktemp("pads")
    new = PATCH.read_text().split("+++ b/input/lume_pad.h\n", 1)[1].split("\ndiff --git", 1)[0]
    (d / "lume_pad.h").write_text("".join(l[1:] + "\n" for l in new.splitlines() if l.startswith("+")))
    with tarfile.open(SRC) as tar:
        for h in ("boolean.h", "retro_inline.h"):
            (d / h).write_bytes(tar.extractfile(f"RetroArch-1.22.2/libretro-common/include/{h}").read())
    (d / "driver.c").write_text(DRIVER)
    subprocess.run([cc, "-Wall", "-Werror", "-I", d, "-o", d / "driver", d / "driver.c"], check=True)
    return lambda *args: subprocess.run([d / "driver", *map(str, args)], check=True, capture_output=True, text=True).stdout


def table(text: str) -> list[str]:
    return [(IDS + ["-"])[int(n)] for n in text.split()]


def test_every_frozen_key_is_understood(ask):
    lines = [l.split("=", 1) for l in (REPO_ROOT / "tests/fixtures/pad-keys.txt").read_text().splitlines()
             if l.startswith("lume_")]
    assert {k for k, _ in lines} == {"lume_pad_map", "lume_pad_type_p1", "lume_pad_type_p2", "lume_core_options"}
    for key, value in lines:
        if key == "lume_pad_map":
            to = dict(pair.split(":") for pair in value.split(","))
            assert table(ask("map", value)) == [to.get(i, i) for i in IDS], value
        elif key == "lume_core_options":
            for option in value.split(";"):
                name, wanted = option.split("=", 1)
                assert ask("option", value, name, 256) == wanted
        else:
            assert ask("type", value) == value


def test_half_a_map_is_no_map(ask):
    for text in ("", ",", "y", "y:", ":l", "y:l,", ",y:l", "y:l,,x:x", "y:l,y:x", "y:q", "q:y", "y: l", "y:l ", "Y:l",
                 "-:y", "y:--", "y:-l", "y:l:x", "l_x:r_x", "y:l;x:x"):
        assert ask("map", text) == "refused", text
    assert table(ask("map", "y:l"))[:2] == ["b", "l"]
    assert table(ask("map", ",".join(f"{i}:-" for i in IDS))) == ["-"] * 24


def test_types_and_options_at_the_edges(ask):
    for text in ("", "-1", "5x", " 5", "+5", "0x5", "65536", "99999999999999999999"):
        assert ask("type", text) == "0", text
    both = "a_b=1;a=two words=x;c="
    assert [ask("option", both, k, 256) for k in ("a", "a_b", "b", "c", "a=two words")] == ["two words=x", "1", "(none)", "(none)", "x"]
    assert ask("option", "a=12345", "a", 6) == "12345" and ask("option", "a=12345", "a", 5) == "(none)"


def test_nothing_is_saved_and_off_without_the_keys():
    text = PATCH.read_text()
    assert set(re.findall(r"^\+\+\+ b/(\S+)", text, re.M)) == {
        "command.c", "command.h", "configuration.c", "input/input_driver.c", "input/input_remapping.h",
        "input/lume_pad.h", "runloop.c"}
    added = [l[1:] for l in text.splitlines() if l.startswith("+") and not l.startswith("+++")]
    # a setting of RetroArch would be written by config_save_file
    assert not [l for l in added if re.search(r"\bSETTING_|\bconfig_set_", l)]
    for key in ("lume_pad_map", "lume_pad_type_p", "lume_core_options"):
        assert any(f'"{key}' in l for l in added), key
    assert '   { "LUME_PAD_MAP",     command_lume_pad_map,' in "\n".join(added)
