"""saturn-emulator 5.2: the VDP1's fast lines against the ones of upstream.

    lines.py SRC OUT.c    SRC: the tree of the package with its patches applied

Takes the line code of vidsoft.c as it is and makes a program that draws random lines, in every
colour mode and calculation, both ways, and compares the whole framebuffer after each one:

    gcc -O2 -w -I SRC/yabause/src -o lines OUT.c -lm && ./lines [COUNT] [SEED]
"""
import sys
from pathlib import Path

s = (Path(sys.argv[1]) / "yabause/src/vidsoft.c").read_bytes().decode("latin-1").replace("\r\n", "\n")
a = s.index("static INLINE u16  Vdp1ReadPattern16(")
b = s.index("static INLINE double interpolate(")
code = s[a:b]
if "static struct mesh_marks" in s:     # patch 0031: the points drawn with the mesh are marked (tests/yabause/mesh.py)
    code = "u8 *vdp1framebuffer[2];\n" + s[s.index("static struct mesh_marks"):s.index("static void MeshErase(")] + code
assert "DrawLineFast(" in code
HEAD = """
#include <stdio.h>
#include <stdlib.h>
#include <string.h>
#include <limits.h>
#include <math.h>
#include <time.h>
#include "core.h"
#include "memory.h"
#include "vdp1.h"
static int vdp1width, vdp1height, vdp1interlace, vdp1pixelsize, slow;
"""
code = code.replace("	if (DrawLineFast(", "	if (!slow && DrawLineFast(")
MAIN = r"""
static unsigned long long seed;
static unsigned rnd(void) { seed = seed * 6364136223846793005ULL + 1442695040888963407ULL; return seed >> 33; }
static int near_int(int lo, int hi) { return lo + (int)(rnd() % (hi - lo + 1)); }
static double now(void) { struct timespec t; clock_gettime(CLOCK_MONOTONIC, &t); return t.tv_sec + t.tv_nsec / 1e9; }

int main(int argc, char **argv)
{
	static u8 ram[0x80000 + 16], old_fb[0x40000], new_fb[0x40000];
	unsigned long n, count = argc > 1 ? strtoul(argv[1], 0, 0) : 1000000, taken = 0, drew = 0;
	unsigned long per[8][9] = {{0}}, kinds[2][2] = {{0}}; /* taken, by bytes a point and interlace */
	seed = argc > 2 ? strtoul(argv[2], 0, 0) : 1;
	for (n = 0; n < sizeof ram; n++) ram[n] = rnd() % 3 ? rnd() : (rnd() & 1 ? 0xff : 0);
	for (n = 0; n < sizeof old_fb; n++) old_fb[n] = new_fb[n] = rnd();
	for (n = 0; n < count; n++) {
		Vdp1 regs;
		vdp1cmd_struct cmd;
		COLOR_PARAMS start;
		int x1, y1, x2, y2, greedy = rnd() % 4 != 0, len, span, k;
		double step, rs, gs, bs, line;
		memset(&regs, 0, sizeof regs);
		memset(&cmd, 0, sizeof cmd);
		vdp1pixelsize = rnd() % 3 ? 2 : 1;
		vdp1width = rnd() & 1 ? 512 : 1024;
		vdp1height = vdp1pixelsize == 1 && vdp1width == 512 ? 512 : 256;
		vdp1interlace = rnd() % 4 ? 1 : 2;
		regs.FBCR = (rnd() & 4) | (vdp1interlace == 2 ? 8 : 0);
		regs.systemclipX2 = rnd() % 8 ? 319 : rnd() % 1024;
		regs.systemclipY2 = rnd() % 8 ? 223 : rnd() % 300;
		regs.userclipX1 = rnd() % 300; regs.userclipX2 = rnd() % 400;
		regs.userclipY1 = rnd() % 200; regs.userclipY2 = rnd() % 260;
		cmd.CMDPMOD = rnd() & 0xffff;
		if (rnd() % 4) cmd.CMDPMOD &= 0x7fff;
		if (rnd() % 2) cmd.CMDPMOD &= ~0x0400;
		cmd.CMDCTRL = (rnd() & 0x30) | (rnd() % 3 ? rnd() % 4 : rnd() % 8);
		cmd.CMDCOLR = rnd(); cmd.CMDSRCA = rnd();
		characterWidth = (rnd() % 64) * 8; characterHeight = rnd() % 256;
		span = rnd() % 4 ? 60 : 1100;
		x1 = near_int(-80, 420); y1 = near_int(-80, 320);
		x2 = x1 + near_int(-span, span); y2 = y1 + near_int(-span, span);
		if (rnd() % 16 == 0) x2 = x1;
		if (rnd() % 16 == 0) y2 = y1;
		if (rnd() % 16 == 0) y2 = y1 + (x2 - x1);
		len = lineLength(x2 - x1, y2 - y1);
		k = iterateOverLine(x1, y1, x2, y2, 1, NULL, NULL, &regs, &cmd, ram, old_fb);
		if (len != k) { printf("FAIL: length %d, walked %d\n", len, k); return 1; }
		step = (double)characterWidth / len;
		line = characterHeight * (rnd() % 1000) / 1000.0;
		start.r = rnd() % 32; start.g = rnd() % 3 ? rnd() % 32 : 16; start.b = rnd() % 3 ? rnd() % 32 : 16;
		rs = (rnd() % 32 - start.r) / len; gs = (rnd() % 32 - start.g) / len; bs = (rnd() % 32 - start.b) / len;
		if (rnd() % 3 == 0) gs = bs = 0;
		currentPixel = 0; currentPixelIsVisible = 0xffff;
		slow = 1; leftColumnColor = start;
		DrawLine(x1, y1, x2, y2, greedy, line, step, rs, gs, bs, &regs, &cmd, ram, old_fb);
		slow = 0; leftColumnColor = start;
		currentPixel = 0; currentPixelIsVisible = 0xffff;
		{
			DrawLineData d = { line, step, rs, gs, bs, 0, 123456789 };
			if (DrawLineFast(x1, y1, x2, y2, greedy, &d, &regs, &cmd, ram, new_fb)) {
				taken++;
				kinds[vdp1pixelsize - 1][vdp1interlace - 1]++;
				per[(cmd.CMDPMOD >> 3) & 7][cmd.CMDPMOD & 0x8000 ? 8 : cmd.CMDPMOD & 7]++;
			} else {
				DrawLine(x1, y1, x2, y2, greedy, line, step, rs, gs, bs, &regs, &cmd, ram, new_fb);
			}
		}
		if (memcmp(old_fb, new_fb, sizeof old_fb)) {
			for (k = 0; ((u16 *)old_fb)[k] == ((u16 *)new_fb)[k]; k++);
			printf("FAIL: line %lu, %d bytes a point, interlace %d, (%d,%d)-(%d,%d) greedy %d pmod %04x ctrl %04x: first word at %d,%d old %04x new %04x\n", n, vdp1pixelsize, vdp1interlace,
				x1, y1, x2, y2, greedy, cmd.CMDPMOD, cmd.CMDCTRL, k % vdp1width, k / vdp1width,
				((u16 *)old_fb)[k], ((u16 *)new_fb)[k]);
			return 1;
		}
		if (n % 5000 == 0) { for (k = 0; k < 2000; k++) { unsigned at = rnd() % 0x20000; ((u16 *)old_fb)[at] = ((u16 *)new_fb)[at] = rnd(); } }
	}
	(void)drew;
	for (n = 0; n < 8; n++) {
		int k;
		printf("colour mode %lu, lines by calculation (last: MSB):", n);
		for (k = 0; k < 9; k++) printf(" %lu", per[n][k]);
		printf("\n");
	}
	printf("lines by the new loop: 8 bits %lu, 8 bits interlaced %lu, 16 bits %lu, 16 bits interlaced %lu\n", kinds[0][0], kinds[0][1], kinds[1][0], kinds[1][1]);
	/* the common line of a 3D game: 40 points, 16 colours; the last one with 8 bits a point */
	for (n = 0; n < 4; n++) {
		Vdp1 regs; vdp1cmd_struct cmd; double t[2]; int k, calc[4] = { 0, 4, 3, 0 };
		memset(&regs, 0, sizeof regs); memset(&cmd, 0, sizeof cmd);
		regs.systemclipX2 = 351; regs.systemclipY2 = 223; vdp1width = 512; vdp1interlace = 1; vdp1pixelsize = n == 3 ? 1 : 2;
		cmd.CMDPMOD = 0x0080 | calc[n] | (n == 1 || n == 2 ? 5 << 3 : 0); cmd.CMDCTRL = 2; characterWidth = 32; characterHeight = 32;
		for (slow = 0; slow < 2; slow++) {
			t[slow] = now();
			for (k = 0; k < 200000; k++) { leftColumnColor.r = 3; leftColumnColor.g = 9; leftColumnColor.b = 30;
				DrawLine(20, 20 + k % 128, 60, 24 + k % 128, 1, k % 32, 32 / 45.0, .1, .2, -.3, &regs, &cmd, ram, new_fb); }
			t[slow] = now() - t[slow];
		}
		printf("speed, calculation %d, %d bytes a point: old %.0f ns a line, new %.0f ns, %.1f times\n", calc[n], vdp1pixelsize, t[1] * 5000, t[0] * 5000, t[1] / t[0]);
	}
	printf("PASS: %lu random lines, %lu by the new loop\n", count, taken);
	return 0;
}
"""
Path(sys.argv[2]).write_text(HEAD + code + MAIN)
