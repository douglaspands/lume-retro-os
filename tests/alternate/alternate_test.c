/* lume_alternate.h of the arcade core (game-integrity-effects 2.8): a shadow drawn on every other frame,
 * with a player that walks over it, and what must stay as it is. Run by tests/alternate/run_tests.sh. */
#include <stdbool.h>
#include <stdio.h>
#include <stdlib.h>
#include <string.h>
#include <time.h>

#include "lume_alternate.h"

#define W 320
#define H 224
#define SKY    0x5D3B
#define SHADOW 0x0000
#define PLAYER 0xF9A6
#define JOINED 0x2A8D	/* half of the sky and half of black, each colour rounded down */

static uint16_t in[W * H];
static int failures;

static void check(bool ok, const char *what)
{
	printf("%s %s\n", ok ? "ok  " : "FAIL", what);
	failures += !ok;
}

static void box(int x, int y, int w, int h, uint16_t colour)
{
	for (int i = y; i < y + h; i++)
		for (int j = x; j < x + w; j++)
			in[i * W + j] = colour;
}

/* The frame n: a shadow on the even ones, a player that goes 2 pixels to the right on every frame */
static void draw(int n, bool shadow, bool player)
{
	box(0, 0, W, H, SKY);
	if (shadow && !(n & 1))
		box(100, 180, 40, 10, SHADOW);
	if (player)
		box(10 + 2 * n, 40, 30, 60, PLAYER);
}

int main(int argc, char **argv)
{
	const uint16_t *out;
	unsigned wrong = 0, trail = 0;

	if (argc > 1 && !strcmp(argv[1], "bench")) {
		struct timespec a, b;

		clock_gettime(CLOCK_MONOTONIC, &a);
		for (int n = 0; n < 2000; n++)
			lume_alternate_mix(in, W * H);
		clock_gettime(CLOCK_MONOTONIC, &b);
		printf("%.0f us a frame\n", ((b.tv_sec - a.tv_sec) * 1e9 + b.tv_nsec - a.tv_nsec) / 2e6);
		return 0;
	}
	for (int n = 0; n < 2; n++) {
		draw(n, true, false);
		wrong += lume_alternate_mix(in, W * H) != in;
	}
	check(!wrong, "the first two frames are the picture itself");
	for (int n = 2; n < 40; n++) {
		draw(n, true, false);
		out = lume_alternate_mix(in, W * H);
		for (int i = 0; i < W * H; i++) {
			bool in_shadow = i % W >= 100 && i % W < 140 && i / W >= 180 && i / W < 190;

			wrong += out[i] != (in_shadow ? JOINED : SKY);
		}
	}
	check(!wrong, "the shadow is half of the ground, the same on every frame; the rest is exact");
	lume_alternate_reset();
	for (int n = 0; n < 40; n++) {
		draw(n, false, true);
		out = lume_alternate_mix(in, W * H);
		for (int i = 0; i < W * H; i++)
			trail += out[i] != in[i];
	}
	check(!trail, "a player that walks leaves no trail");
	lume_alternate_reset();
	for (int n = 0; n < 40; n++) {	/* hit: seen for two frames, hidden for two */
		draw(0, false, false);
		if (n & 2)
			box(50, 50, 30, 60, PLAYER);
		memcpy(lume_alternate_shown, in, sizeof(in));
		out = lume_alternate_mix(in, W * H);
		trail += out[60 * W + 60] != in[60 * W + 60];
	}
	check(!trail, "a slower blink still blinks");
	draw(0, true, false);
	lume_alternate_mix(in, W * H);
	check(lume_alternate_mix(in, W * 200) == in, "another size starts again");
	check(!lume_alternate_mix(NULL, W * H), "a frame that was not drawn stays NULL");
	check(lume_alternate_mix(in, LUME_ALTERNATE_PIXELS + 1) == in, "a picture that does not fit: itself");
	for (int n = 0; n < 65536; n++) {
		uint16_t a = n, b = n * 40503u, half;

		half = ((a >> 11) + (b >> 11)) / 2 << 11 | ((a >> 5 & 63) + (b >> 5 & 63)) / 2 << 5 | ((a & 31) + (b & 31)) / 2;
		lume_alternate_reset();
		lume_alternate_mix(&a, 1);
		lume_alternate_mix(&b, 1);
		wrong += *lume_alternate_mix(&a, 1) != half;
	}
	check(!wrong, "half of two colours, for every colour");
	printf("%d failures\n", failures);
	return failures != 0;
}
