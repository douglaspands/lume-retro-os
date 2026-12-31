"""The soft colors of the Game Boy Color and of the GBA (game-integrity-effects D17).

The calculation lives in lume_soft_colors.h, one copy in the Lume patch of each core. It is
checked here against the reference that the user picked, written again in double precision.
"""

import math
import re
import shutil
import struct
import subprocess
from pathlib import Path

import pytest

REPO = Path(__file__).resolve().parents[2]
PATCHES = {
    "libretro-gambatte": ("0003-libretro-soft-colors-for-the-game-boy-color.patch", "libgambatte/src"),
    "libretro-gpsp": ("0007-libretro-soft-colors.patch", "libretro"),
}
LEVELS = {"light": 0.2, "medium": 0.35, "calm": 0.5}


def _patch(aport: str) -> str:
    return (REPO / "aports/_lume_patches" / aport / PATCHES[aport][0]).read_text(encoding="latin-1")


def _header(aport: str) -> str:
    part = _patch(aport).split(f"+++ b/{PATCHES[aport][1]}/lume_soft_colors.h\n")[1]
    lines = []
    for line in part.splitlines()[1:]:
        if not line.startswith("+") or line.startswith("+++ "):
            break
        lines.append(line[1:])
    return "\n".join(lines) + "\n"


def test_both_cores_have_the_same_calculation():
    assert _header("libretro-gambatte") == _header("libretro-gpsp")
    assert _header("libretro-gpsp").rstrip().endswith("#endif /* LUME_SOFT_COLORS_H */")


@pytest.mark.parametrize("aport, key", [("libretro-gambatte", "gambatte_gbc_soft_colors"), ("libretro-gpsp", "gpsp_soft_colors")])
def test_the_option_has_the_levels_and_is_off_in_the_core(aport, key):
    text = "\n".join(line[1:] for line in _patch(aport).splitlines() if line.startswith("+"))
    option = text.split(f'      "{key}",\n')[1].split("\n   },\n")[0]
    assert re.findall(r'\{ "(\w+)",', option) == ["disabled", *LEVELS]
    assert option.rstrip().endswith('"disabled"')


def test_the_option_of_the_game_boy_color_is_translated():
    # the gpSP core has no translation of any option
    text = (_patch("libretro-gambatte")).encode("latin-1").decode("utf-8")
    assert text.count('+      "gambatte_gbc_soft_colors",') == 3
    assert '"Cores suaves"' in text and '"Colores suaves"' in text


def test_a_game_boy_game_and_the_color_correction_are_left_alone():
    text = _patch("libretro-gambatte")
    assert "softColors > 0.0f && ppu_.cgb() && !ppu_.inDmgMode()" in text
    assert "!post_process_cc && post_process_soft > 0.0f" in _patch("libretro-gpsp")


def _light(v: float) -> float:
    return v / 12.92 if v <= 0.04045 else ((v + 0.055) / 1.055) ** 2.4


def _shown(v: float) -> float:
    v = min(max(v, 0.0), 1.0)
    return 12.92 * v if v <= 0.0031308 else 1.055 * v ** (1 / 2.4) - 0.055


def _reference(r: int, g: int, b: int, k: float) -> tuple[int, int, int]:
    r, g, b = (_light(v / 31) for v in (r, g, b))
    lms = [v ** (1 / 3) for v in (0.4122214708 * r + 0.5363325363 * g + 0.0514459929 * b,
                                  0.2119034982 * r + 0.6806995451 * g + 0.1073969566 * b,
                                  0.0883024619 * r + 0.2817188376 * g + 0.6299787005 * b)]
    light = 0.2104542553 * lms[0] + 0.7936177850 * lms[1] - 0.0040720468 * lms[2]
    x = 1.9779984951 * lms[0] - 2.4285922050 * lms[1] + 0.4505937099 * lms[2]
    y = 0.0259040371 * lms[0] + 0.7827717662 * lms[1] - 0.8086757660 * lms[2]
    keep = 1 - k * math.sqrt(min(math.hypot(x, y) / 0.25, 1))
    x, y = x * keep, y * keep
    lm = (light + 0.3963377774 * x + 0.2158037573 * y) ** 3
    mm = (light - 0.1055613458 * x - 0.0638541728 * y) ** 3
    sm = (light - 0.0894841775 * x - 1.2914855480 * y) ** 3
    return tuple(round(31 * _shown(v)) for v in (4.0767416621 * lm - 3.3077115913 * mm + 0.2309699292 * sm,
                                                 -1.2684380046 * lm + 2.6097574011 * mm - 0.3413193965 * sm,
                                                 -0.0041960863 * lm - 0.7034186147 * mm + 1.7076147010 * sm))


@pytest.mark.skipif(not shutil.which("gcc"), reason="needs gcc")
def test_the_colors_are_the_ones_of_the_reference(tmp_path):
    (tmp_path / "lume_soft_colors.h").write_text(_header("libretro-gpsp"))
    (tmp_path / "t.c").write_text("""#include <stdio.h>
#include "lume_soft_colors.h"
int main(int argc, char **argv)
{
   struct soft_colors_scale five;
   unsigned c, i;
   soft_colors_scale_init(&five, 31);
   for (i = 1; i < (unsigned)argc; i++)
      for (c = 0; c < 32768; c++)
      {
         unsigned r = c >> 10, g = c >> 5 & 31, b = c & 31;
         soft_colors_apply(&five, &five, soft_colors_strength(argv[i]), &r, &g, &b);
         putchar(r); putchar(g); putchar(b);
      }
   return 0;
}
""")
    subprocess.run(["gcc", "-O2", "-Wall", "-Werror", "-o", tmp_path / "t", tmp_path / "t.c", "-lm"], check=True)
    out = subprocess.run([tmp_path / "t", "disabled", *LEVELS], capture_output=True, check=True).stdout
    colors = list(struct.iter_unpack("3B", out))
    same = [(c >> 10, c >> 5 & 31, c & 31) for c in range(32768)]
    assert colors[:32768] == same
    for n, k in enumerate(LEVELS.values(), 1):
        got = colors[n * 32768:(n + 1) * 32768]
        assert all(got[v << 10 | v << 5 | v] == (v, v, v) for v in range(32))   # grays and white
        # one color in seven is enough here: 7 has no factor of 32, so every level of each part is seen
        assert [got[c] for c in range(0, 32768, 7)] == [_reference(*same[c], k) for c in range(0, 32768, 7)]
