/* tamagotchi-core: the dial of the Paradise family turned with the right stick (src/lume_dial.h). */
#include <stdio.h>

#include "lume_dial.h"

static int failures;

static void check(const char *name, int ok)
{
	printf("%s %s\n", ok ? "ok  " : "FAIL", name);
	failures += !ok;
}

/* The steps to each side while the stick goes from one angle to another (degrees, clockwise). */
static void sweep(dial_stick_t *d, float from, float to, int frames, float reach, int *left, int *right)
{
	for (int i = 0; i <= frames; i++) {
		float a = (from + (to - from) * i / frames) * 0.017453293f;
		int step = dial_stick(d, (int)(cosf(a) * reach), (int)(sinf(a) * reach));
		*left += step < 0;
		*right += step > 0;
	}
}

int main(void)
{
	int l, r;
	dial_stick_t d = { 0 };

	l = r = 0;
	sweep(&d, 0, 360 * 3 + 5, 360, 32000, &l, &r);
	check("three turns clockwise are 36 steps to the right", r == 36 && l == 0);
	d = (dial_stick_t){ 0 };
	l = r = 0;
	sweep(&d, 0, -360 * 3 - 5, 360, 32000, &l, &r);
	check("three turns the other way are 36 steps to the left", l == 36 && r == 0);
	d = (dial_stick_t){ 0 };
	l = r = 0;
	sweep(&d, 0, 720, 120, 12000, &l, &r);
	check("near the centre nothing turns", l == 0 && r == 0);
	d = (dial_stick_t){ 0 };
	l = r = 0;
	for (int i = 0; i < 20; i++) {
		sweep(&d, 90.0f * i, 90.0f * i, 10, 32000, &l, &r);
		dial_stick(&d, 0, 0);
	}
	check("pushing it to a side and letting go turns nothing", l == 0 && r == 0);
	d = (dial_stick_t){ 0 };
	l = r = 0;
	for (int i = 0; i < 100; i++)
		sweep(&d, 100, 112, 4, 32000, &l, &r), sweep(&d, 112, 100, 4, 32000, &l, &r);
	check("a hand that shakes turns nothing", l == 0 && r == 0);
	d = (dial_stick_t){ 0 };
	l = r = 0;
	sweep(&d, 0, 360 * 6, 60, 32000, &l, &r);
	check("as fast as the machine takes them, no more", r >= 11 && r <= 13 && l == 0);
	l = r = 0;
	sweep(&d, 0, 0, 60, 32000, &l, &r);
	check("and it stops with the hand", r + l <= 1);
	return failures != 0;
}
