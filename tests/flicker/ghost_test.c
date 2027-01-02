/* lume_ghost.h alone (game-integrity-effects, the longer trail): every pixel is the one of the formula of
 * Gambatte's "lcd_ghosting", worked out in floating point from the frames themselves, in 15, 16 and 24
 * bits; what does not change is exact; the input is only read.
 *
 *   ghost_test                the checks
 *   ghost_test bench          microseconds a frame, beside half of the frame before
 *   ghost_test count E K N    effect E (0: half of the frame before, 1: this one), scene K, N frames, and
 *                             leaves: to count instructions
 *
 * Run by tests/flicker/run_tests.sh. */
#include <stdio.h>
#include <stdlib.h>
#include <time.h>

#define LUME_FLICKER_BYTES (720 * 576 * 2)
#include "lume_flicker.h"
#define LUME_GHOST_BYTES LUME_FLICKER_BYTES
#include "lume_ghost.h"
#define LUME_LCD_BYTES LUME_FLICKER_BYTES
#include "lume_lcd.h"
#include "reference.h"

static int failures;

static void check(bool ok, const char *what)
{
	printf("%s %s\n", ok ? "ok  " : "FAIL", what);
	failures += !ok;
}

static unsigned next(void)	/* 16 random bits */
{
	static unsigned seed = 1;

	seed = seed * 1103515245 + 12345;
	return seed >> 16;
}

static void parts(void)
{
	unsigned i;
	uint64_t sum = 0;

	for (i = 0; i <= LUME_GHOST_PAST; i++)
		sum += lume_ghost_part[i];
	check(sum == 1u << 24, "the parts of the five frames add up to one");
}

/* --- whole pictures against the formula --- */

#define W 64
#define H 24

static uint32_t frames[REFERENCE_GHOST][W * H];
static uint32_t wide[W * H], wide_before[W * H];
static uint16_t narrow[W * H], narrow_before[W * H];

/* One step of 8 bits away in one color: a sum that is a half but for the last digits of 2^24 */
static bool near(uint32_t a, uint32_t b)
{
	uint32_t apart = a > b ? a - b : b - a;

	return apart == 1 || apart == 1 << 8 || apart == 1 << 16;
}

/* Shows frames[0]: the pixels that are not the ones of the formula */
static unsigned halves;
static unsigned wrong_pixels(unsigned w, unsigned h, int depth, unsigned *mixed)
{
	const size_t bytes = depth == 24 ? 4 : 2;
	const void *in = depth == 24 ? (const void *)wide : narrow, *out;
	unsigned n, k, wrong = 0;

	for (n = 0; n < w * h; n++) {
		wide[n] = wide_before[n] = frames[0][n];
		narrow[n] = narrow_before[n] = frames[0][n];
	}
	out = lume_ghost_mix(in, w * bytes, h, w * bytes, w * bytes, depth);
	wrong += memcmp(wide, wide_before, sizeof(wide)) || memcmp(narrow, narrow_before, sizeof(narrow));
	for (n = 0; n < w * h; n++) {
		uint32_t f[REFERENCE_GHOST], got = depth == 24 ? ((const uint32_t *)out)[n] : ((const uint16_t *)out)[n];

		for (k = 0; k < REFERENCE_GHOST; k++)
			f[k] = frames[k][n];
		if (depth == 24 && near(got, reference_ghost(f, depth)))
			halves++;
		else
			wrong += got != reference_ghost(f, depth);
		*mixed += got != f[0];
	}
	return wrong;
}

static void random_pictures(void)
{
	static const int depths[] = { 15, 16, 24 };
	static const char *const names[] = { "15 bits: the formula", "16 bits: the formula", "24 bits: the formula" };
	unsigned d, n, i, k;

	for (d = 0; d < 3; d++) {
		unsigned wrong = 0, mixed = 0, noise = 100;
		uint32_t mask = depths[d] == 24 ? 0xFFFFFF : (1u << depths[d]) - 1;

		lume_ghost_reset();
		for (n = 0; n < 4000; n++) {
			if (n % 50 == 0)
				noise = n % 100 ? 1 + next() % 5 : 100;	/* quiet rows come and go */
			memmove(frames + 1, frames, sizeof(frames[0]) * (REFERENCE_GHOST - 1));
			for (i = 0; i < W * H; i++)
				if (next() % 100 < noise && !(i / W % 3 == 1 && n % 50 > 5) &&
				    (noise == 100 || next() % 16 == 0))
					frames[0][i] = (next() << 16 | next()) & mask;
			for (k = 1; !n && k < REFERENCE_GHOST; k++)
				memcpy(frames[k], frames[0], sizeof(frames[0]));
			wrong += wrong_pixels(W, H, depths[d], &mixed);
		}
		printf("     %u pixels mixed, %u wrong, %u halves rounded the other way\n", mixed, wrong, halves);
		check(!wrong && mixed > 100000 && halves <= mixed / 100000, names[d]);
	}
}

static uint16_t step(uint16_t colour)
{
	static uint16_t picture[3 * 16];

	picture[16 + 5] = colour;
	return ((const uint16_t *)lume_ghost_mix(picture, 32, 3, 32, 32, 16))[16 + 5];
}

static void over_time(void)
{
	unsigned n, moves = 0;

	lume_ghost_reset();
	step(0);
	step(0xFFFF);
	for (n = 0; n < 4; n++)
		moves += step(0) != 0;
	check(moves == 4 && step(0) == 0 && step(0) == 0, "one frame of white: a trail that ends, then exact black");
	check(step(0x1234) != 0x1234, "a change is seen after the row was still");
	lume_ghost_reset();
	check(step(0x5678) == 0x5678, "after a reset the first picture is the frame alone");
}

static void sizes(void)
{
	static uint16_t big[720 * 576];
	const uint16_t *out;
	uint32_t f[REFERENCE_GHOST];
	unsigned n;

	lume_ghost_reset();
	step(0xFFFF);
	out = lume_ghost_mix(big, 32, 4, 32, 32, 16);
	check(out[16 + 5] == 0, "another height: the first picture is the frame alone");
	check(lume_ghost_mix(big, 1440, 577, 1440, 1440, 16) == big && lume_ghost_mix(big, 0, 0, 0, 0, 16) == big &&
	      lume_ghost_mix(big, 40, 2, 40, 48, 16) == big, "a size that does not fit: the picture itself");
	for (n = 0; n < 720 * 576; n++)
		big[n] = n;
	lume_ghost_mix(big, 320, 144, 1440, 1440, 16);
	for (n = 0; n < REFERENCE_GHOST; n++)
		f[n] = big[720 * 143 + 159];
	f[0] = big[720 * 143 + 159] = 0;
	out = lume_ghost_mix(big, 320, 144, 1440, 1440, 16);
	check(out[720 * 143 + 159] == reference_ghost(f, 16) && out[720 * 143 + 158] == big[720 * 143 + 158],
	      "a picture inside of a wider one, as in Genesis Plus GX");
}

/* --- cost --- */

static const struct { const char *name; unsigned w, h; } screens[] = {
	{ "Neo Geo Pocket", 160, 152 }, { "WonderSwan", 224, 144 }, { "Game Gear", 160, 144 },
};
static const char *const scenes[] = { "still", "a sprite of 32x32 that flickers", "all of it moves" };
static uint16_t scene_frames[8][224 * 152];

static void make_scene(unsigned scene, unsigned w, unsigned h)
{
	unsigned n, i;

	for (n = 0; n < 8; n++)
		for (i = 0; i < w * h; i++) {
			unsigned x = i % w, y = i / w, still = x * 2503 + y * 7919;
			bool sprite = scene == 1 && x - 40 < 32 && y - 40 < 32;

			scene_frames[n][i] = scene == 2 ? (x + n) * 2503 + y * 7919 : sprite && n & 2 ? ~still : still;
		}
}

static void show_scene(bool ghost, unsigned w, unsigned h, unsigned count)
{
	unsigned n;

	for (n = 0; n < count; n++) {
		const uint16_t *in = scene_frames[n & 7];

		if (ghost)
			lume_ghost_mix(in, w * 2, h, w * 2, w * 2, 16);
		else
			lume_lcd_mix(in, w * 2, h, w * 2, lume_lcd_mask(16));
		__asm__ volatile("" ::: "memory");
	}
}

static void bench(void)
{
	unsigned s, scene, ghost, turn;

	for (s = 0; s < 3; s++)
		for (scene = 0; scene < 3; scene++) {
			double best[2] = { 1e9, 1e9 };

			make_scene(scene, screens[s].w, screens[s].h);
			for (ghost = 0; ghost < 2; ghost++)
				for (turn = 0; turn < 30; turn++) {
					struct timespec a, b;
					double t;

					clock_gettime(CLOCK_MONOTONIC, &a);
					show_scene(ghost, screens[s].w, screens[s].h, 80);
					clock_gettime(CLOCK_MONOTONIC, &b);
					t = ((b.tv_sec - a.tv_sec) * 1e6 + (b.tv_nsec - a.tv_nsec) / 1e3) / 80;
					best[ghost] = t < best[ghost] ? t : best[ghost];
				}
			printf("     %-15s %-32s half %6.1f us, longer trail %6.1f us\n", screens[s].name, scenes[scene],
			       best[0], best[1]);
		}
}

int main(int argc, char **argv)
{
	lume_flicker_on = lume_ghost_on = lume_lcd_on = true;	/* for the cores: not read here */
	if (argc > 1 && !strcmp(argv[1], "bench")) {
		bench();
		return 0;
	}
	if (argc > 4 && !strcmp(argv[1], "count")) {
		unsigned k = atoi(argv[3]);

		if (k >= 9)
			return 1;
		make_scene(k % 3, screens[k / 3].w, screens[k / 3].h);
		show_scene(atoi(argv[2]), screens[k / 3].w, screens[k / 3].h, atoi(argv[4]));
		return 0;
	}
	(void)lume_flicker_mix;	/* only its comparison of rows is used here */
	parts();
	random_pictures();
	over_time();
	sizes();
	printf("%d failures\n", failures);
	return failures != 0;
}
