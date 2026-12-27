"""Colours of the display output (launcher-adjustments D14): kernel patches 0040 to 0042 and the
device test tests/device/screen_color.py."""
import re
import shutil
import subprocess
import sys

import pytest

from lume_tool import kpatch
from lume_tool.kernel import OWN_DRIVER_FILES
from lume_tool.paths import REPO_ROOT

sys.path.insert(0, str(REPO_ROOT / "tests/device"))

import screen_color as sc  # noqa: E402

CC = shutil.which("cc") or shutil.which("gcc")
VOP = "drivers/gpu/drm/rockchip/rockchip_drm_vop.c"
BACKEND = "drivers/gpu/drm/sun4i/sun4i_backend.c"

# just enough of the kernel around vop_ctm_to_saturation()
SHIM = """
#include <errno.h>
#include <stdint.h>
#include <stdio.h>
#include <stdlib.h>
#define abs(x) llabs(x)
#define BIT_ULL(n) (1ULL << (n))
#define BCSH_ONE 0x100
typedef int32_t s32; typedef int64_t s64; typedef uint64_t u64;
struct drm_property_blob { void *data; };
struct drm_color_ctm { u64 matrix[9]; };
struct vop_reg { uint32_t mask; };
struct vop_bcsh { struct vop_reg sat_con; };
struct vop_data { const struct vop_bcsh *bcsh; };
struct vop { const struct vop_data *data; };
"""
MAIN = """
int main(int argc, char **argv)
{
    struct vop_bcsh bcsh = { { 0x3ff } };
    struct vop_data data = { &bcsh };
    struct vop vop = { &data };
    struct drm_color_ctm ctm;
    struct drm_property_blob blob = { &ctm };
    int i;
    for (i = 0; i < 9; i++) {
        double v = atof(argv[1 + i]);
        ctm.matrix[i] = (u64)((v < 0 ? -v : v) * 4294967296.0) | (v < 0 ? BIT_ULL(63) : 0);
    }
    printf("%d", vop_ctm_to_saturation(&vop, &blob));
    return argc != 10;
}
"""


@pytest.fixture(scope="module")
def vop_saturation(tmp_path_factory):
    if not CC:
        pytest.skip("no C compiler")
    added = "\n".join(kpatch.added_lines(kpatch.find("0040-"), VOP))
    body = re.search(r"^static int vop_ctm_to_saturation\(.*?^}$", added, re.M | re.S).group(0)
    tmp = tmp_path_factory.mktemp("vop")
    (tmp / "t.c").write_text(SHIM + body + MAIN)
    # an overflow stops the program (no runtime library needed)
    subprocess.run([CC, "-fsanitize=undefined", "-fsanitize-trap=undefined", "-o", tmp / "t",
                    tmp / "t.c"], check=True)

    def run(matrix):
        r = subprocess.run([tmp / "t", *(repr(float(v)) for v in matrix)], check=True,
                           capture_output=True, text=True)
        return int(r.stdout)
    return run


@pytest.mark.parametrize("s", [0.0, 0.25, 0.5, 0.997, 1.0, 1.003, 1.3, 2.0, 1023 / 256])
def test_the_vop_takes_every_saturation(vop_saturation, s):
    assert vop_saturation(sc.saturation(s)) == round(s * 256)


@pytest.mark.parametrize("matrix", [
    sc.scale_rows(sc.saturation(1.0), sc.WARM),             # tint
    sc.scale_rows(sc.saturation(1.0), (0.9, 0.9, 0.9)),     # gain
    [0, 1, 0, 1, 0, 0, 0, 0, 1],                            # red and green swapped
    [0.299, 0.587, 0.114] * 3,                              # BT.601 gray
    sc.saturation(-0.1), sc.saturation(4.1),
    [1e9, 0, 0, 0, -1e9, 0, 0, 0, 1],
])
def test_the_vop_refuses_what_it_cannot_do(vop_saturation, matrix):
    assert vop_saturation(matrix) < 0


def test_warnings_of_the_patched_drivers_fail_the_build():
    for name in ("rockchip_drm_vop.c", "rockchip_vop_reg.c", "sun4i_backend.c", "sun4i_crtc.c"):
        assert name in OWN_DRIVER_FILES


def test_nothing_is_written_without_a_ctm():
    backend = "\n".join(kpatch.added_lines(kpatch.find("0042-"), BACKEND))
    off = backend.split("if (!crtc_state->ctm) {", 1)[1].split("return;", 1)[0]
    assert "if (backend->ctm_enabled)\n\t\t\tsun4i_backend_disable_color_correction(engine);" in off
    assert "regmap_write" not in off
    vop = "\n".join(kpatch.added_lines(kpatch.find("0040-"), VOP))
    assert "if (vop->bcsh_enabled) {\n\t\t\tVOP_REG_SET(vop, bcsh, en, 0);" in vop


def test_only_the_a33_backend_gets_the_ctm():
    patch = kpatch.find("0042-").read_text()
    assert patch.count("+\t.supports_ctm = true,") == 1
    hunk = patch.split("+\t.supports_ctm = true,", 1)[0].rsplit("@@", 1)[1]
    assert "sun8i_a33_backend_quirks" in hunk


def test_a_tint_goes_to_the_lut_only_where_there_is_one():
    ctm, lut = sc.plan("warm", has_lut=True)
    assert [float(v) for v in ctm.split(",")] == [1, 0, 0, 0, 1, 0, 0, 0, 1]
    assert [float(v) for v in lut.split(",")] == [*sc.WARM, 0, 0, 0]
    ctm, lut = sc.plan("warm", has_lut=False)
    assert [float(v) for v in ctm.split(",")][::4] == list(sc.WARM)
    assert lut == "none"


def test_verdict():
    ctm, lut = sc.plan("strong-warm", has_lut=True)
    last = "".join(f"{round(g * 65535):04x}" for g in sc.WARM)
    got = sc.parse(f"crtc=51 master=812\nctm={ctm}\nlut=000000000000..{last} size=256\n")
    assert sc.verdict(got, ctm, lut) == ""
    assert "ctm=none" in sc.verdict({"ctm": "none"}, ctm, lut)
    assert "lut=none" in sc.verdict({**got, "lut": "none"}, ctm, lut)
    assert sc.verdict({**got, "lut": "none"}, ctm, "none") == ""
    assert "still set" in sc.verdict(got, ctm, "none")
