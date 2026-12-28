"""The borders of the handhelds (launcher-adjustments 25): the header of the RetroArch patch 0034
compiled alone, and the art the image ships."""

import json
import re
import shutil
import subprocess
import tarfile
from pathlib import Path

import pytest

from lume_tool.paths import REPO_ROOT, cache_dir

PATCH = REPO_ROOT / "aports/retroarch/0034-lume-border-on-the-black-bars.patch"
SHARE = REPO_ROOT / "aports/lume-games/files/usr/share/lume"
SRC = cache_dir() / "distfiles/retroarch-1.22.2.tar.gz"

DRIVER = r"""
#include <stdlib.h>
#include "lume_border.h"

/* argv: x y w h -> the bars on a 640x480 screen, the path, and the screen painted */
int main(int argc, char **argv)
{
   static uint32_t art[640 * 480], cut[640 * 480];
   static unsigned char seen[640 * 480];
   lume_border_rect_t bar[LUME_BORDER_BARS];
   char path[64];
   int x = atoi(argv[1]), y = atoi(argv[2]);
   unsigned w = atoi(argv[3]), h = atoi(argv[4]), i, j, k, twice = 0, wrong = 0, painted = 0;
   unsigned n = lume_border_bars(x, y, w, h, 640, 480, bar);

   for (i = 0; i < 640 * 480; i++)
      art[i] = i;
   for (i = 0; i < n; i++)
   {
      lume_border_cut(cut, art, 640, &bar[i]);
      for (j = 0; j < bar[i].h; j++)
         for (k = 0; k < bar[i].w; k++)
         {
            unsigned at = (bar[i].y + j) * 640 + bar[i].x + k;
            wrong += cut[j * bar[i].w + k] != at;
            twice += seen[at]++ != 0;
            painted++;
         }
   }
   lume_border_path(path, sizeof(path), "/b/ws", w, h);
   printf("%u %u %u %u %s\n", n, painted, twice, wrong, path);
   return 0;
}
"""


@pytest.fixture(scope="module")
def bars(tmp_path_factory):
    cc = shutil.which("cc") or shutil.which("gcc")
    if cc is None or not SRC.exists():
        pytest.skip("needs a C compiler and the cached RetroArch tarball")
    d: Path = tmp_path_factory.mktemp("border")
    new = PATCH.read_text().split("+++ b/gfx/lume_border.h\n", 1)[1].split("\ndiff --git", 1)[0]
    (d / "lume_border.h").write_text("".join(l[1:] + "\n" for l in new.splitlines() if l.startswith("+")))
    with tarfile.open(SRC) as tar:
        (d / "retro_inline.h").write_bytes(
            tar.extractfile("RetroArch-1.22.2/libretro-common/include/retro_inline.h").read())
    (d / "driver.c").write_text(DRIVER)
    subprocess.run([cc, "-Wall", "-Werror", "-I", str(d), "-o", str(d / "driver"), str(d / "driver.c")], check=True)

    def run(*rect: int) -> list[str]:
        return subprocess.run([str(d / "driver"), *map(str, rect)], check=True, capture_output=True,
                              text=True).stdout.split()
    return run


@pytest.mark.parametrize("rect,count", [
    ((53, 0, 533, 480), 2), ((0, 26, 640, 427), 2), ((80, 0, 480, 480), 2), ((166, 0, 309, 480), 2),
    ((80, 60, 480, 360), 4), ((0, 0, 640, 479), 1)])
def test_the_bars_are_all_the_screen_but_the_picture(bars, rect, count):
    n, painted, twice, wrong, _ = bars(*rect)
    assert (int(n), int(painted), int(twice), int(wrong)) == (count, 640 * 480 - rect[2] * rect[3], 0, 0)


def test_a_full_or_odd_picture_has_no_bars(bars):
    for rect in ((0, 0, 640, 480), (-1, 0, 600, 480), (0, 0, 641, 480), (100, 0, 600, 480), (0, 9, 640, 480), (0, 0, 0, 480)):
        assert bars(*rect)[0] == "0", rect


def test_an_upright_picture_has_its_own_art(bars):
    assert bars(0, 35, 640, 411)[4] == "/b/ws.png"
    assert bars(166, 0, 309, 480)[4] == "/b/ws-up.png"


def test_every_border_of_the_catalog_has_its_art_of_the_size_of_the_screen():
    systems = json.loads((SHARE / "systems.json").read_text())["systems"]
    names = {s["border"] for s in systems if "border" in s}
    art = {p.stem for p in (SHARE / "borders").glob("*.png")}
    # the WonderSwan turns upright; the PSP runs outside of RetroArch
    assert art == names | {"wonderswan-up", "psp"}
    for name in art:
        head = (SHARE / f"borders/{name}.png").read_bytes()[:26]
        size = int.from_bytes(head[16:20], "big"), int.from_bytes(head[20:24], "big")
        assert head[:8] == b"\x89PNG\r\n\x1a\n" and size == (640, 480) and head[25] == 2, name  # RGB, opaque


def test_it_is_off_unless_asked_and_never_over_the_menu():
    text = PATCH.read_text()
    assert '"lume_border",                   settings->paths.path_lume_border, false, NULL, true);' in text
    assert "+   if (!*prefix || !video_st->data)\n+      return;" in text
    assert "show = lume_border_st.ready && !menu_is_alive;" in text
    # cleared when the video driver ends, and nothing of upstream removed
    assert "+   memset(&lume_border_st, 0, sizeof(lume_border_st));" in text
    assert not re.findall(r"^-(?!--)", text, re.M)
