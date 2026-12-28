"""X and Y as the turbo of A and B (aports/retroarch patch 0033; the user, 2026-12-27): the header of
the patch compiled alone and asked as a core asks, frame by frame."""

import re
import shutil
import subprocess
import tarfile
from pathlib import Path

import pytest

from lume_tool.paths import REPO_ROOT, cache_dir

PATCH = REPO_ROOT / "aports/retroarch/0033-lume-turbo-on-x-and-y.patch"
SRC = cache_dir() / "distfiles/retroarch-1.22.2.tar.gz"
HEADERS = ["boolean.h", "retro_inline.h", "libretro.h", "retro_common_api.h"]

DRIVER = r"""
#include <stdio.h>
#include <string.h>
#include "lume_turbo.h"

/* a pad as the frontend reads it: the mask of its buttons, one letter each */
static uint16_t bits(const char *s)
{
   uint16_t m = 0;
   for (; *s; s++)
      m |= 1 << (*s == 'B' ? 0 : *s == 'Y' ? 1 : *s == 'A' ? 8 : *s == 'X' ? 9 : *s == 'L' ? 6 : 15);
   return m;
}

/* argv: mask|single first_frame then one word of held buttons for each frame ("-" = none) */
int main(int argc, char **argv)
{
   lume_turbo_t t;
   int i, single = !strcmp(argv[1], "single");
   uint32_t frame = (uint32_t)strtoul(argv[2], NULL, 10);
   memset(&t, 0, sizeof(t));
   for (i = 3; i < argc; i++, frame++)
   {
      uint16_t in = strcmp(argv[i], "-") ? bits(argv[i]) : 0, out = 0;
      if (!single)
         out = (uint16_t)lume_turbo_apply(&t, frame, RETRO_DEVICE_ID_JOYPAD_MASK, (int16_t)in, false);
      else
      {
         unsigned id, again;
         /* a core may ask for the same button twice in a frame */
         for (again = 0; again < 2; again++)
            for (id = 0; id < 16; id++)
            {
               bool src = id == 8 ? (in >> 9) & 1 : id == 0 ? (in >> 1) & 1 : false;
               out = (out & ~(1 << id)) | (lume_turbo_apply(&t, frame, id, (in >> id) & 1, src) ? 1 << id : 0);
            }
      }
      printf("%s%s%s%s%s%s ", out & 1 ? "B" : "", out & 2 ? "Y" : "", out & 0x100 ? "A" : "",
            out & 0x200 ? "X" : "", out & 0x40 ? "L" : "", out ? (out & 0x8000 ? "R" : "") : "-");
   }
   return 0;
}
"""


@pytest.fixture(scope="module")
def ask(tmp_path_factory):
    cc = shutil.which("cc") or shutil.which("gcc")
    if cc is None or not SRC.exists():
        pytest.skip("needs a C compiler and the cached RetroArch tarball")
    d: Path = tmp_path_factory.mktemp("turbo")
    new = PATCH.read_text().split("+++ b/input/lume_turbo.h\n", 1)[1]
    (d / "lume_turbo.h").write_text("".join(l[1:] + "\n" for l in new.splitlines() if l.startswith("+")))
    with tarfile.open(SRC) as tar:
        for h in HEADERS:
            f = tar.extractfile(f"RetroArch-1.22.2/libretro-common/include/{h}")
            (d / h).write_bytes(f.read())
    (d / "driver.c").write_text("#include <stdlib.h>\n" + DRIVER)
    subprocess.run([cc, "-Wall", "-Werror", "-I", str(d), "-o", str(d / "driver"), str(d / "driver.c")], check=True)

    def run(how: str, frames: list[str], first: int = 0) -> list[str]:
        r = subprocess.run([str(d / "driver"), how, str(first), *frames], check=True, capture_output=True, text=True)
        return r.stdout.split()
    return run


@pytest.mark.parametrize("how", ["mask", "single"])
@pytest.mark.parametrize("turbo,button", [("X", "A"), ("Y", "B")])
def test_held_it_pulses_its_own_button_from_the_first_frame(ask, how, turbo, button):
    pulse = [button] * 3 + ["-"] * 3
    # from any frame of the frontend, and over the end of its counter
    for first in (0, 1, 2, 5, 2**32 - 2):
        assert ask(how, [turbo] * 12, first) == pulse * 2, first


@pytest.mark.parametrize("how", ["mask", "single"])
def test_a_tap_always_reaches_the_game(ask, how):
    for first in range(6):
        assert ask(how, ["-", "X", "-", "X", "-"], first) == ["-", "A", "-", "A", "-"]


@pytest.mark.parametrize("how", ["mask", "single"])
def test_the_core_never_sees_x_or_y_and_the_rest_is_untouched(ask, how):
    assert ask(how, ["A", "B", "AB", "L", "R", "-"]) == ["A", "B", "BA", "L", "R", "-"]
    # both turbos at once, and the button held with its turbo stays down
    assert ask(how, ["XYL"] * 6) == ["BAL"] * 3 + ["L"] * 3
    assert ask(how, ["XA"] * 6) == ["A"] * 6


def test_it_is_off_unless_asked_and_sits_before_the_netplay():
    text = PATCH.read_text()
    assert '"lume_turbo_xy",                 &settings->bools.lume_turbo_xy, true, false, false);' in text
    assert "+   if (     settings->bools.lume_turbo_xy" in text
    # in input_driver_state_wrapper, which the core and the netplay both read
    assert "@@ int16_t input_driver_state_wrapper(" in re.sub(r"@@ -\S+ \+\S+ @@", "@@", text)
    removed = [l for l in text.splitlines() if l.startswith("-") and not l.startswith("---")]
    assert removed == []
