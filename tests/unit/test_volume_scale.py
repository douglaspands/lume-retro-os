"""The per-output volume scale (device-fixes D9, D10, task 3.4): the C header of lume-input
and its Rust mirror in lume-ui hold the same curve, and the conversions behave."""
import re
import shutil
import subprocess

import pytest

from lume_tool.paths import REPO_ROOT

HEADER = REPO_ROOT / "aports/lume-input/volume.h"
RUST = REPO_ROOT / "lume/lume-ui/src/volume.rs"
DOC = REPO_ROOT / "docs/LAUNCHER.md"
CC = shutil.which("cc") or shutil.which("gcc")

HARNESS = r"""
#include <stdio.h>
#include <stdlib.h>
#include <string.h>
#include "volume.h"
int main(int argc, char **argv)
{
	const struct vol_control *c = !strcmp(argv[1], "r36s-speaker") ? &VOL_R36S_SPEAKER :
		!strcmp(argv[1], "r36s-headphones") ? &VOL_R36S_HEADPHONES : &VOL_GA36_HEADPHONE;
	int p;

	for (p = 0; p <= 100; p++)
		printf("%d %d %d %d\n", p, vol_db(vol_curve_of(c), p), vol_raw(c, p), vol_pct_from_raw(c, vol_raw(c, p)));
	if (!strcmp(argv[1], "steps")) {
		for (p = 0; p <= 100; p++)
			printf("step %d %d %d\n", p, vol_step(p, 1, 5), vol_step(p, 0, 5));
		return 0;
	}
	if (!strcmp(argv[1], "convert")) {
		for (p = 0; p <= 192; p++)
			printf("conv %d %d\n", p, vol_convert_old(&VOL_GA36_DAC_OLD, p));
		return 0;
	}
	printf("old");
	for (int i = 2; i < argc; i++)
		printf(" %d", vol_convert_old(&VOL_GA36_DAC_OLD, atoi(argv[i])));
	printf("\n");
	return 0;
}
"""

SHELL_LIB = REPO_ROOT / "aports/lume-audio/files/usr/libexec/lume/volume.sh"
# the shell services print the raw of every percent on both controls and the conversion of
# every old DAC raw, as the C harness does
SHELL_HARNESS = r"""
. "$1"
p=0
while [ $p -le 100 ]; do
	echo "raw $p $(vol_raw 0 54 1000 $p) $(vol_raw 0 215 373 $p "$CURVE_R36S_SPEAKER") $(vol_raw 0 231 373 $p "$CURVE_R36S_HEADPHONES")"
	p=$((p + 1))
done
r=0
while [ $r -le 192 ]; do
	echo "conv $r $(vol_pct_from_raw 0 160 750 $r)"
	r=$((r + 1))
done
"""


def _table(text: str, r36s: str = "") -> list[int]:
    """The curve table of a source: the GA36 one, or an R36S one ("speaker" or "headphones")."""
    if r36s:
        pat = (rf"CURVE_R36S_{r36s.upper()}_MDB[^=]*=\s*\[(.*?)\];|"
               rf"vol_curve_r36s_{r36s}_mdb\[[^\]]*\]\s*=\s*\{{(.*?)\}};")
    else:
        pat = r"\bCURVE_MDB[^=]*=\s*\[(.*?)\];|\bvol_curve_mdb\[[^\]]*\]\s*=\s*\{(.*?)\};"
    body = re.search(pat, text, re.S)
    nums = body.group(1) or body.group(2)
    return [int(n) for n in re.findall(r"-?\d+", nums)]


@pytest.fixture(scope="module")
def run(tmp_path_factory):
    if CC is None:
        pytest.skip("no C compiler")
    d = tmp_path_factory.mktemp("vol")
    (d / "h.c").write_text(HARNESS)
    exe = d / "h"
    r = subprocess.run([CC, "-Wall", "-Wextra", "-Werror", "-I", str(HEADER.parent), "-o", str(exe), str(d / "h.c")],
                       capture_output=True, text=True)
    assert r.returncode == 0, r.stderr

    def go(console, *old):
        out = subprocess.run([str(exe), console, *map(str, old)], capture_output=True, text=True, check=True).stdout
        lines = [l.split() for l in out.splitlines()]
        rows = {int(l[0]): tuple(map(int, l[1:])) for l in lines if l[0] != "old"}
        return rows, [int(x) for x in lines[-1][1:]]
    return go


def test_c_and_rust_curves_agree():
    c, rs = _table(HEADER.read_text()), _table(RUST.read_text())
    assert c == rs and len(c) == 21
    # the R36S curves (tasks 13.2, 13.4: one per output) agree in C, Rust and the shell library
    for out in ("speaker", "headphones"):
        cr, rr = _table(HEADER.read_text(), out), _table(RUST.read_text(), out)
        assert cr == rr and len(cr) == 21, out
        shell_r36s = re.search(rf'^CURVE_R36S_{out.upper()}="([^"]*)"$', SHELL_LIB.read_text(), re.M).group(1)
        assert [int(n) for n in shell_r36s.split()] == cr, out
    # the exact tables of 2026-11-22 (by ear on the R36S)
    assert _table(HEADER.read_text(), "speaker") == [
        -96000, -45000, -41500, -38500, -35500, -32500, -30000, -27500, -25000, -22500, -20000,
        -17500, -15000, -13000, -11000, -9000, -7000, -5000, -3000, -1500, 0]
    assert _table(HEADER.read_text(), "headphones") == [
        -96000, -47000, -43500, -40000, -36500, -33000, -30000, -27500, -25000, -22500, -20000,
        -17500, -15000, -13000, -11000, -9000, -7000, -5000, -3000, -1500, 0]
    # the GA36 table did not move with task 13.2 (bit for bit)
    assert c == [-96000, -39000, -36000, -33000, -30000, -28000, -26000, -24000, -22000, -20000, -18000,
                 -16000, -14000, -12000, -10000, -8000, -6000, -4500, -3000, -1500, 0]
    # the doc shows the same numbers (dB = mdB / 1000)
    doc = DOC.read_text()
    for i in range(1, 21):
        assert f"| {i * 5} | {c[i] / 1000:.1f}".replace(".", ",") in doc, i * 5


@pytest.mark.parametrize("console,ref,lo", [("ga36", 54, 0), ("r36s-speaker", 215, 0), ("r36s-headphones", 231, 0)])
def test_scale_ends_and_monotonic(run, console, ref, lo):
    rows, _ = run(console)
    assert rows[0][1] == lo                    # 0 is mute: the control minimum
    assert rows[100][0] == 0 and rows[100][1] == ref  # 100 is the loudest clean position
    assert all(rows[p][1] > lo for p in range(1, 101))
    assert all(rows[p][0] >= rows[p - 1][0] for p in range(1, 101))   # dB never falls with the percent up
    assert all(rows[p][1] >= rows[p - 1][1] for p in range(1, 101))   # nor the raw position
    assert rows[100][0] - rows[95][0] <= 2000   # the first step down from 100 is small
    steps = [rows[p][0] - rows[p - 5][0] for p in range(10, 101, 5)]   # dB of each 5% step, bottom up
    if console == "ga36":
        # every 5% step is 1.5 to 3 dB from 100 down to 5%; the useful end is near -40 dB
        assert all(1500 <= s <= 3000 for s in steps)
        assert -42000 <= rows[5][0] <= -38000
    else:
        # tasks 13.2 and 13.4 (measured 2026-11-22): speaker 100% is raw 215 (-15 dB) and 5% is
        # -45 dB under it = raw 94 (-60 dB absolute); headphones 100% is raw 231 (-9 dB) and
        # 5% is -47 dB under it = raw 105 (-56 dB absolute); each within one raw step; no 5%
        # step above 3.5 dB at the bottom or 4 dB anywhere, none under 1.5 dB, growing
        # towards the bottom
        end_db, end_raw = (-45000, 94) if console == "r36s-speaker" else (-47000, 105)
        assert abs(rows[5][1] - end_raw) <= 1 and rows[5][0] == end_db
        assert all(1500 <= s <= 4000 for s in steps)
        assert all(a >= b for a, b in zip(steps, steps[1:]))   # steps grow towards the bottom
    assert all(rows[p][2] == p or abs(rows[p][2] - p) <= 5 for p in range(5, 101))  # read back near the percent


def test_ga36_headphone_raw_values(run):
    rows, _ = run("ga36")
    # 1 dB per step (the driver's TLV), 100% is 54 (-9 dB), the loudest clean one (2026-11-18)
    assert rows[100][1] == 54 and rows[95][1] == 52 and rows[50][1] == 36 and rows[5][1] == 15


def test_r36s_raw_per_5_percent_on_each_output(run):
    """Tasks 13.2 and 13.4 (by ear on the R36S, 2026-11-22): the raw of every 5% on the Master."""
    speaker = [94, 104, 112, 120, 128, 135, 141, 148, 155, 161, 168, 175, 180, 186, 191, 196, 202, 207, 211, 215]
    headphones = [105, 114, 124, 133, 143, 151, 157, 164, 171, 177, 184, 191, 196, 202, 207, 212, 218, 223, 227, 231]
    for console, want in (("r36s-speaker", speaker), ("r36s-headphones", headphones)):
        rows, _ = run(console)
        assert [rows[p][1] for p in range(5, 101, 5)] == want, console
        assert all(rows[p][1] == want[0] for p in range(1, 5)), console   # 1-4% hold the 5% gain
        assert rows[0][1] == 0, console


@pytest.fixture(scope="module")
def harness_exe(run, tmp_path_factory):
    # the run fixture compiled it; find it again by building a second copy (cheap)
    d = tmp_path_factory.mktemp("vol2")
    (d / "h.c").write_text(HARNESS)
    exe = d / "h"
    subprocess.run([CC, "-I", str(HEADER.parent), "-o", str(exe), str(d / "h.c")], check=True)
    return exe


def _lines(exe, mode, prefix):
    out = subprocess.run([str(exe), mode], capture_output=True, text=True, check=True).stdout
    return [list(map(int, l.split()[1:])) for l in out.splitlines() if l.startswith(prefix + " ")]


def test_key_steps_stay_on_the_5_percent_grid(harness_exe):
    steps = {p: (up, down) for p, up, down in _lines(harness_exe, "steps", "step")}
    assert steps[0] == (5, 0) and steps[100] == (100, 95)
    assert steps[87] == (90, 85) and steps[85] == (90, 80) and steps[3] == (5, 0)
    for p, (up, down) in steps.items():
        assert up == min(100, (p // 5 + 1) * 5) and down == max(0, -(-p // 5) * 5 - 5), p


def test_shell_services_use_the_same_scale(harness_exe):
    """mixer and jack (lume-audio) source volume.sh: the same table, raw positions and
    conversion of the old DAC as volume.h."""
    sh = shutil.which("busybox") or shutil.which("dash") or shutil.which("sh")
    if sh is None:
        pytest.skip("no shell")
    curve = re.search(r'^CURVE="([^"]*)"$', SHELL_LIB.read_text(), re.M).group(1)
    assert [int(n) for n in curve.split()] == _table(HEADER.read_text())
    args = [sh, "sh", "-c", SHELL_HARNESS, "x", str(SHELL_LIB)] if sh.endswith("busybox") else \
        [sh, "-c", SHELL_HARNESS, "x", str(SHELL_LIB)]
    out = subprocess.run(args, capture_output=True, text=True, check=True).stdout.splitlines()
    shell_raw = {int(l.split()[1]): tuple(map(int, l.split()[2:])) for l in out if l.startswith("raw ")}
    shell_conv = {int(l.split()[1]): int(l.split()[2]) for l in out if l.startswith("conv ")}
    out = subprocess.run([str(harness_exe), "ga36"], capture_output=True, text=True, check=True).stdout
    ga36 = {int(l.split()[0]): int(l.split()[2]) for l in out.splitlines() if l[0].isdigit()}
    out = subprocess.run([str(harness_exe), "r36s-speaker"], capture_output=True, text=True, check=True).stdout
    r36s_sp = {int(l.split()[0]): int(l.split()[2]) for l in out.splitlines() if l[0].isdigit()}
    out = subprocess.run([str(harness_exe), "r36s-headphones"], capture_output=True, text=True, check=True).stdout
    r36s_hp = {int(l.split()[0]): int(l.split()[2]) for l in out.splitlines() if l[0].isdigit()}
    assert shell_raw == {p: (ga36[p], r36s_sp[p], r36s_hp[p]) for p in range(101)}
    assert shell_conv == {r: c for r, c in _lines(harness_exe, "convert", "conv")}


def test_old_digital_level_converts_to_the_nearest_position(run):
    _, old = run("ga36", 160, 166, 154, 130, 0, 1)
    assert old[0] == 100 and old[1] == 100     # 0 dB (and the old +4.5 dB) is the max clean
    assert old[2] == 85                        # 154 = -4.5 dB
    assert old[4] == 0                         # raw 0 is mute
    assert old[5] == 1                         # the lowest non-mute raw is not mute
    assert 35 <= old[3] <= 40                  # 130 = -22.5 dB, between the 40% and 35% points
