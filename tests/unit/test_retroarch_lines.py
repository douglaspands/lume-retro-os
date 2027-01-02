"""The dark lines over the picture (game-integrity-effects D22): the header of the RetroArch patch 0047
compiled alone. What RetroArch draws with it: tests/retroarch/lines.py."""

import re
import shutil
import subprocess
import tarfile
from pathlib import Path

import pytest

from lume_tool.paths import REPO_ROOT, cache_dir

PATCH = REPO_ROOT / "aports/retroarch/0047-lume-dark-lines-over-the-picture.patch"
SRC = cache_dir() / "distfiles/retroarch-1.22.2.tar.gz"
GAMMA = 2.2
LOSS = 1 - (1 - 0.1875) ** GAMMA   # the part of its light a pixel under a line loses

DRIVER = r"""
#include <stdio.h>
#include <stdlib.h>
#include "lume_lines.h"

/* argv: mode, width and height of the game, quarter turns, width and height on the screen
 *       [the core, and 1 for its enhanced resolution]
 * -> the columns and rows with a line, and how opaque each pixel of the two directions is */
int main(int argc, char **argv)
{
   static uint8_t across[4096], down[4096];
   static uint32_t out[4096 * 4];
   unsigned w = atoi(argv[5]), h = atoi(argv[6]), cols = 0, rows = 0, i, bad = 0;
   unsigned width = atoi(argv[2]), height = atoi(argv[3]);

   if (lume_lines_original(argc > 7 ? argv[7] : "", argc > 8, &width, &height))
      lume_lines_layout(lume_lines_mode(argv[1]), width, height, atoi(argv[4]), w, h, &cols, &rows);
   lume_lines_fill(across, w, cols);
   lume_lines_fill(down, h, rows);
   lume_lines_draw(out, across, w, down, 4);
   for (i = 0; i < w * 4; i++)
      bad += out[i] != (uint32_t)(across[i % w] > down[i / w] ? across[i % w] : down[i / w]) << 24;
   printf("%u %u %u\n", cols, rows, bad);
   for (i = 0; i < w; i++)
      printf("%u ", across[i]);
   printf("\n");
   for (i = 0; i < h; i++)
      printf("%u ", down[i]);
   printf("\n");
   return 0;
}
"""


@pytest.fixture(scope="module")
def lines(tmp_path_factory):
    cc = shutil.which("cc") or shutil.which("gcc")
    if cc is None or not SRC.exists():
        pytest.skip("needs a C compiler and the cached RetroArch tarball")
    d: Path = tmp_path_factory.mktemp("lines")
    new = PATCH.read_text().split("+++ b/gfx/lume_lines.h\n", 1)[1].split("\ndiff --git", 1)[0]
    (d / "lume_lines.h").write_text("".join(x[1:] + "\n" for x in new.splitlines() if x.startswith("+")))
    with tarfile.open(SRC) as tar:
        for name in ("retro_inline.h", "boolean.h"):
            (d / name).write_bytes(tar.extractfile(f"RetroArch-1.22.2/libretro-common/include/{name}").read())
    (d / "driver.c").write_text(DRIVER)
    subprocess.run([cc, "-Wall", "-Werror", "-I", str(d), "-o", str(d / "driver"), str(d / "driver.c"), "-lm"], check=True)

    def run(mode: str, w: int, h: int, turns: int, vp_w: int, vp_h: int, *core: str) -> tuple[int, int, list[int], list[int]]:
        out = subprocess.run([str(d / "driver"), mode, *map(str, (w, h, turns, vp_w, vp_h)), *core], check=True,
                             capture_output=True, text=True).stdout.splitlines()
        cols, rows, bad = map(int, out[0].split())
        assert bad == 0
        return cols, rows, [int(x) for x in out[1].split()], [int(x) for x in out[2].split()]
    return run


def light_lost(levels):
    return [1 - (1 - a / 255) ** GAMMA for a in levels]


def rows_of(px, n):
    """The pixels of each row of the game, as a picture that is not smoothed shows them."""
    where = [(2 * i + 1) * n // (2 * px) for i in range(px)]
    return [[i for i in range(px) if where[i] == r] for r in range(n)]


PICTURES = [("rows", 256, 224, 640, 480), ("rows", 320, 224, 640, 480), ("rows", 320, 240, 640, 480),
            ("rows", 384, 224, 640, 480), ("rows", 256, 192, 640, 480), ("rows", 160, 210, 640, 480),
            ("rows", 256, 256, 640, 480), ("grid", 160, 144, 533, 480), ("grid", 240, 160, 640, 427),
            ("grid", 160, 144, 640, 480), ("grid", 224, 144, 640, 411), ("grid", 160, 152, 505, 480),
            ("cols", 160, 144, 640, 480), ("cols", 320, 224, 640, 480), ("cols", 256, 224, 640, 480)]


@pytest.mark.parametrize("mode,w,h,vp_w,vp_h", PICTURES)
def test_each_row_of_the_game_has_its_line_and_loses_the_same_light(lines, mode, w, h, vp_w, vp_h):
    cols, rows, across, down = lines(mode, w, h, 0, vp_w, vp_h)
    assert (cols, rows) == (0 if mode == "rows" else w, 0 if mode == "cols" else h)
    for n, px, levels in ((cols, vp_w, across), (rows, vp_h, down)):
        if not n:
            assert set(levels) == {0}
            continue
        lost = light_lost(levels)
        for row in rows_of(px, n):
            # the same part of its light
            assert sum(lost[i] for i in row) / len(row) == pytest.approx(LOSS * n / px, abs=0.005)
            # one line, its last pixel; only the one before may be a little darker too
            assert lost[row[-1]] == max(lost[i] for i in row) and lost[row[-1]] <= LOSS + 0.005
            assert all(levels[i] == 0 for i in row[:-2])
        # no row without its line: the lightest line is over half of the darkest
        ends = [lost[row[-1]] for row in rows_of(px, n)]
        assert min(ends) > 0.5 * max(ends)


def test_a_whole_scale_has_all_its_lines_equal(lines):
    _, _, _, down = lines("rows", 320, 240, 0, 640, 480)
    assert down == [0, 48] * 240   # 18.75% of the signal, 37% of the light


def test_a_picture_on_its_side_has_its_lines_on_its_rows(lines):
    for turns in (1, 3):
        cols, rows, across, down = lines("rows", 320, 192, turns, 360, 480)
        assert (cols, rows) == (192, 0) and set(down) == {0} and any(across)
        assert lines("cols", 320, 192, turns, 360, 576)[:2] == (0, 320)
        assert lines("grid", 224, 144, turns, 309, 480)[:2] == (144, 224)
    assert lines("rows", 320, 192, 2, 640, 480)[:2] == (0, 192)


def test_nothing_where_the_rows_are_too_small_or_not_of_a_game(lines):
    # 480 lines, twice the size of a console and of a handheld, a European picture of 288 lines
    for w, h in ((640, 480), (640, 448), (320, 288), (512, 288), (4, 4)):
        assert lines("rows", w, h, 0, 640, 480)[:2] == (0, 0), (w, h)
    # each direction by itself: 512 columns have no line, their 144 rows do
    assert lines("grid", 512, 144, 0, 640, 480)[:2] == (0, 144)
    # an upright arcade game: 224 rows across 360 pixels
    assert lines("rows", 320, 224, 1, 360, 480)[:2] == (0, 0)


def test_twice_the_columns_change_nothing_in_the_rows(lines):
    assert lines("rows", 256, 224, 0, 640, 480) == lines("rows", 512, 224, 0, 640, 480)


@pytest.mark.parametrize("core,w,h,wanted", [
    # cores that draw at a larger size than the machine
    ("PrBoom", 640, 400, (320, 200)), ("PrBoom", 320, 200, (320, 200)), ("PrBoom", 960, 600, (320, 200)),
    ("ParaLLEl N64", 320, 240, (320, 240)), ("ParaLLEl N64", 640, 480, (320, 240)), ("Mupen64Plus-Next", 960, 720, (320, 240)),
    ("PCSX-ReARMed", 320, 240, (320, 240)), ("PCSX-ReARMed", 640, 480, (0, 0)),
    ("Tamagotchi", 128, 128, (128, 128)), ("Tamagotchi", 144, 144, (36, 36)), ("Tamagotchi", 192, 160, (0, 0)),
    # the filters of the TV signal
    ("Genesis Plus GX", 640, 224, (320, 224)), ("Genesis Plus GX", 512, 224, (256, 224)), ("Genesis Plus GX", 602, 192, (256, 192)),
    ("Genesis Plus GX", 590, 192, (248, 192)), ("Genesis Plus GX", 378, 144, (160, 144)), ("FCEUmm", 602, 240, (256, 240)),
    ("FCEUmm", 581, 224, (248, 224)), ("Nestopia", 602, 240, (256, 240)), ("Stella", 568, 210, (160, 210)),
    # really that wide: no room for a line for each column
    ("Snes9x 2005 Plus", 512, 224, (0, 224)), ("Beetle PCE Fast", 512, 232, (0, 232)), ("Genesis Plus GX", 320, 224, (320, 224))])
def test_the_lines_are_the_ones_of_the_machine(lines, core, w, h, wanted):
    assert lines("grid", w, h, 0, 640, 480, core)[:2] == wanted


def test_the_enhanced_resolution_of_the_playstation(lines):
    for w, h, wanted in ((640, 480, (320, 240)), (512, 448, (256, 224)), (320, 240, (320, 240)), (1024, 480, (0, 240))):
        assert lines("grid", w, h, 0, 640, 480, "PCSX-ReARMed", "1")[:2] == wanted
    assert lines("grid", 640, 480, 0, 640, 480, "Yabause", "1")[:2] == (0, 0)


def test_off_empty_or_unknown_is_nothing(lines):
    for mode in ("", "Rows", "true", "columns", "colsx"):
        cols, rows, across, down = lines(mode, 256, 224, 0, 640, 480)
        assert (cols, rows) == (0, 0) and not any(across) and not any(down), mode


def test_it_is_off_unless_asked_and_never_over_the_menu():
    text = PATCH.read_text()
    assert 'SETTING_ARRAY("lume_lines",                   settings->arrays.lume_lines, true, "", true);' in text
    assert "+   if ((!*prefix && !lines) || !video_st->data)\n       return;" in text
    assert "+   show = !menu_is_alive;" in text
    # the files it touches, and nothing in the video drivers
    assert re.findall(r"^diff --git a/(\S+)", text, re.M) == [
        "configuration.c", "configuration.h", "gfx/lume_lines.h", "gfx/video_driver.c"]
