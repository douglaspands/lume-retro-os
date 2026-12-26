/* lume_flicker.h alone (game-integrity-effects 2.4): what flickers comes out steady, what moves or
 * blinks slowly comes out as with half of the frame before, and random pictures agree with a slow
 * reference that looks at the last frames themselves.
 *
 *   flicker_test              the checks
 *   flicker_test bench        microseconds a frame, beside the effect of half of the frame before
 *   flicker_test count E K N  effect E (0: half of the frame before, 1: this one), scene K, N frames,
 *                             and leaves: to count instructions
 *
 * Run by tests/flicker/run_tests.sh. */
#include <stdio.h>
#include <stdlib.h>
#include <time.h>

#define LUME_FLICKER_BYTES (720 * 576 * 2)
#include "lume_flicker.h"
#define LUME_LCD_BYTES LUME_FLICKER_BYTES
#include "lume_lcd.h"
#include "reference.h"

#define PAST REFERENCE_PAST
#define A 0x1234
#define B 0xF7C1
#define C 0x07E0

static int failures;

static void check(bool ok, const char *what)
{
	printf("%s %s\n", ok ? "ok  " : "FAIL", what);
	failures += !ok;
}

/* --- one pixel over time, in the middle of a small picture --- */

static uint16_t shown_pixel;

static void start(void)
{
	lume_flicker_reset();
}

static uint16_t step(uint16_t colour)
{
	static uint16_t picture[3 * 16];
	unsigned n;

	for (n = 0; n < 3 * 16; n++)
		picture[n] = A;
	picture[16 + 5] = colour;
	shown_pixel = ((const uint16_t *)lume_flicker_mix(picture, 32, 3, 32, 32, 16))[16 + 5];
	return shown_pixel;
}

/* The pattern over and over, after a while of A: steady, from which frame on? */
static int steady_from(const char *pattern, uint16_t colour)
{
	int n, since = 0, length = strlen(pattern);

	start();
	for (n = 0; n < 10; n++)
		step(A);
	for (n = 0; n < 60; n++)
		if (step(pattern[n % length] == 'B' ? B : A) != colour)
			since = n + 1;
	return since;
}

static void flickers(void)
{
	static const struct { const char *pattern; int from; } cases[] = {
		{ "BA", 0 }, { "BBAA", 4 }, { "BBA", 3 }, { "BAA", 3 }, { "BABBA", 2 }, { "BBAABAA", 4 }, { "BABAA", 4 },
	};
	const uint16_t half = reference_half(A, B, 16);
	unsigned n, count;
	char what[96];

	for (n = 0; n < sizeof(cases) / sizeof(*cases); n++) {
		int from = steady_from(cases[n].pattern, half);

		snprintf(what, sizeof(what), "%s over and over: half of each, the same on every frame (after %d)",
			 cases[n].pattern, from);
		check(from <= cases[n].from, what);
	}
	/* the end of a flicker: one frame later than with half of the frame before, then exact */
	for (count = 0; count < 2; count++) {
		steady_from(count ? "BA" : "BBAA", half);
		step(A);
		step(A);
		step(A);
		check(step(A) == A, count ? "BA stops: exact again" : "BBAA stops: exact again");
	}
}

/* Every pattern of A and B given shows what half of the frame before shows */
static bool same_as_half(const char *pattern, int times)
{
	int n, length = strlen(pattern), wrong = 0;
	uint16_t before = A;

	start();
	for (n = 0; n < 10; n++)
		step(A);
	for (n = 0; n < length * times + 20; n++) {
		char letter = n < length * times ? pattern[n % length] : 'A';
		uint16_t now = letter == 'B' ? B : letter == 'C' ? C : A;

		wrong += step(now) != reference_half(now, before, 16);
		before = now;
	}
	return !wrong;
}

static void untouched(void)
{
	check(same_as_half("B", 1) && same_as_half("BB", 1) && same_as_half("BBB", 1) && same_as_half("BBBBBB", 1),
	      "what passes once over a pixel: no new trail");
	check(same_as_half("BBAAAA", 9) && same_as_half("BBAAAAAA", 9), "and what passes again a moment later");
	check(same_as_half("BBBAAA", 9) && same_as_half("BBBBAAAA", 9) && same_as_half("BBBBBAAAAA", 9),
	      "a blink of three frames or more yes, as many no: unchanged");
	check(same_as_half("BBCCAA", 9) && same_as_half("ABC", 9) && same_as_half("AABBCC", 9),
	      "three colours in turns are an animation: unchanged");
}

/* --- whole pictures --- */

static uint32_t frames[PAST][64 * 48];
static uint16_t narrow[64 * 48 + 1];

static unsigned next(void)	/* 16 random bits */
{
	static unsigned seed = 1;

	seed = seed * 1103515245 + 12345;
	return seed >> 16;
}

/* Shows frames[0] and counts the pixels that are not the ones of the rule, and the ones that are not
 * half of the frame before */
static unsigned wrong_pixels(unsigned w, unsigned h, int depth, unsigned *joined)
{
	static uint32_t before[64 * 48];
	unsigned n, k, wrong = 0;
	size_t bytes = depth == 24 ? 4 : 2;
	const void *in = depth == 24 ? (const void *)frames[0] : narrow, *out;

	for (n = 0; n < w * h; n++)
		narrow[n] = frames[0][n];
	memcpy(before, in, w * h * bytes);
	out = lume_flicker_mix(in, w * bytes, h, w * bytes, w * bytes, depth);
	wrong += memcmp(before, in, w * h * bytes) != 0;
	for (n = 0; n < w * h; n++) {
		uint32_t f[PAST], got = depth == 24 ? ((const uint32_t *)out)[n] : ((const uint16_t *)out)[n];

		for (k = 0; k < PAST; k++)
			f[k] = frames[k][n];
		wrong += got != reference_steady(f, depth);
		*joined += reference_steady(f, depth) != reference_half(f[0], f[1], depth);
	}
	return wrong;
}

static void random_pictures(void)
{
	static const int depths[] = { 15, 16, 24 };
	unsigned d, n, i, k, wrong = 0, joined = 0;

	for (d = 0; d < 3; d++) {
		unsigned w = 16 * (1 + d), h = 9, noise = 10;
		uint32_t colours[3], mask = depths[d] == 24 ? 0xFFFFFF : (1u << depths[d]) - 1;

		start();
		for (n = 0; n < 6000; n++) {
			if (n % 200 == 0) {
				for (i = 0; i < 3; i++)
					colours[i] = (next() << 16 | next()) & mask;
				/* pixels of 32 bits that differ in one half only */
				colours[1] = n % 400 ? colours[1] : colours[0] ^ 1;
				noise = 1 + next() % 60;
			}
			memmove(frames + 1, frames, sizeof(frames[0]) * (PAST - 1));
			for (i = 0; i < w * h; i++)	/* some rows stay for long */
				if (next() % 100 < noise && !(i / w % 3 == 1 && n % 50 > 5))
					frames[0][i] = colours[next() % 100 < 90 ? next() & 1 : 2];
			if (!n)
				for (k = 1; k < PAST; k++)
					memcpy(frames[k], frames[0], sizeof(frames[0]));
			wrong += wrong_pixels(w, h, depths[d], &joined);
		}
	}
	printf("     %u pixels joined, %u wrong\n", joined, wrong);
	check(!wrong && joined > 10000, "random pictures of 15, 16 and 24 bits: the rule, the input untouched");
}

/* A sprite of 8x8 with a drawing of its own that moves over a background, a picture every `hold` frames */
static void moving(void)
{
	unsigned speed, hold, plain, n, i, wrong = 0, joined = 0;

	for (plain = 0; plain < 2; plain++)
		for (hold = 1; hold <= 2; hold++)
			for (speed = 1; speed <= 8; speed++) {
				start();
				for (n = 0; n < 40; n++) {
					unsigned at = n / hold * speed;

					memmove(frames + 1, frames, sizeof(frames[0]) * (PAST - 1));
					for (i = 0; i < 64 * 48; i++) {
						unsigned x = i % 64 - at, y = i / 64 - 20;

						frames[0][i] = x < 8 && y < 8 ? (plain ? B : 0x8000 + y * 8 + x) :
							       plain ? A : i;
					}
					for (i = 1; !n && i < PAST; i++)
						memcpy(frames[i], frames[0], sizeof(frames[0]));
					wrong += wrong_pixels(64, 48, 16, &joined);
				}
			}
	check(!wrong && !joined, "a sprite that moves 1 to 8 pixels, every frame or every two: no new trail");
}

static void sizes(void)
{
	static uint16_t big[720 * 576];
	const uint16_t *out;
	unsigned n;

	start();
	for (n = 0; n < 12; n++)
		step(n & 2 ? B : A);
	for (n = 0; n < 4 * 16; n++)
		big[n] = C;
	out = lume_flicker_mix(big, 32, 4, 32, 32, 16);
	check(out[16 + 5] == C && out[0] == C, "another height: the first picture is the frame alone");
	big[0] = A;
	out = lume_flicker_mix(big, 32, 4, 32, 32, 16);
	check(out[0] == reference_half(A, C, 16) && out[1] == C, "and the next one has it before it");
	lume_flicker_reset();
	out = lume_flicker_mix(big, 32, 4, 32, 32, 16);
	check(out[0] == A, "after a reset the first picture is the frame alone");
	check(lume_flicker_mix(big, 1440, 577, 1440, 1440, 16) == big && lume_flicker_mix(big, 0, 0, 0, 0, 16) == big &&
	      lume_flicker_mix(big, 40, 2, 40, 48, 16) == big, "a size that does not fit: the picture itself");
	for (n = 0; n < 720 * 576; n++)
		big[n] = n;
	lume_flicker_mix(big, 320, 144, 1440, 1440, 16);
	big[720 * 143 + 159] = 0;
	out = lume_flicker_mix(big, 320, 144, 1440, 1440, 16);
	check(out[720 * 143 + 159] == reference_half(0, (uint16_t)(720 * 143 + 159), 16) && out[720 * 143 + 158] == big[720 * 143 + 158],
	      "a picture inside of a wider one, as in Genesis Plus GX");
}

/* --- cost --- */

static const struct { const char *name; unsigned w, h; } screens[] = {
	{ "Neo Geo Pocket", 160, 152 }, { "WonderSwan", 224, 144 }, { "MSX2, 512 columns", 512, 212 },
};
static const char *const scenes[] = { "still", "a sprite of 32x32 that flickers", "all of it moves", "all of it flickers" };
static uint16_t scene_frames[8][512 * 212];

static void make_scene(unsigned scene, unsigned w, unsigned h)
{
	unsigned n, i;

	for (n = 0; n < 8; n++)
		for (i = 0; i < w * h; i++) {
			unsigned x = i % w, y = i / w, still = x * 2503 + y * 7919;
			bool sprite = scene == 3 || (scene == 1 && x - 40 < 32 && y - 40 < 32);

			scene_frames[n][i] = scene == 2 ? (x + n) * 2503 + y * 7919 : sprite && n & 2 ? ~still : still;
		}
}

static void show_scene(bool steady, unsigned w, unsigned h, unsigned count)
{
	unsigned n;

	for (n = 0; n < count; n++) {
		const uint16_t *in = scene_frames[n & 7];

		if (steady)
			lume_flicker_mix(in, w * 2, h, w * 2, w * 2, 16);
		else
			lume_lcd_mix(in, w * 2, h, w * 2, lume_lcd_mask(16));
		__asm__ volatile("" ::: "memory");
	}
}

static void bench(void)
{
	unsigned s, scene, steady, turn;

	for (s = 0; s < 3; s++)
		for (scene = 0; scene < 4; scene++) {
			double best[2] = { 1e9, 1e9 };

			make_scene(scene, screens[s].w, screens[s].h);
			for (steady = 0; steady < 2; steady++)
				for (turn = 0; turn < 30; turn++) {
					struct timespec a, b;
					double t;

					clock_gettime(CLOCK_MONOTONIC, &a);
					show_scene(steady, screens[s].w, screens[s].h, 80);
					clock_gettime(CLOCK_MONOTONIC, &b);
					t = ((b.tv_sec - a.tv_sec) * 1e6 + (b.tv_nsec - a.tv_nsec) / 1e3) / 80;
					best[steady] = t < best[steady] ? t : best[steady];
				}
			printf("     %-18s %-32s half %6.1f us, steady %6.1f us\n", screens[s].name, scenes[scene],
			       best[0], best[1]);
		}
}

int main(int argc, char **argv)
{
	lume_flicker_on = lume_lcd_on = true;	/* for the cores: not read here */
	if (argc > 1 && !strcmp(argv[1], "bench")) {
		bench();
		return 0;
	}
	if (argc > 4 && !strcmp(argv[1], "count")) {
		unsigned k = atoi(argv[3]);

		if (k >= 12)
			return 1;
		make_scene(k % 4, screens[k / 4].w, screens[k / 4].h);
		show_scene(atoi(argv[2]), screens[k / 4].w, screens[k / 4].h, atoi(argv[4]));
		return 0;
	}
	flickers();
	untouched();
	moving();
	random_pictures();
	sizes();
	printf("%d failures\n", failures);
	return failures != 0;
}
