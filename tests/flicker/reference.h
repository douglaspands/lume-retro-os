/* What lume_flicker.h must show for one pixel, said with the frames themselves and a colour at a time:
 * not the arithmetic of the header. Shared by the test of the header and the ones of the cores
 * (game-integrity-effects 2.4). */
#ifndef FLICKER_REFERENCE_H
#define FLICKER_REFERENCE_H

#include <stdint.h>

#define REFERENCE_PAST 7	/* the frame of now and the six before it */

/* Half of each. depth: 15, 16 or 24 bits of colour */
static uint32_t reference_half(uint32_t a, uint32_t b, int depth)
{
	static const int bits[3][3] = { { 5, 5, 5 }, { 5, 6, 5 }, { 8, 8, 8 } };
	const int *widths = bits[depth == 24 ? 2 : depth - 15];
	uint32_t out = 0;
	int n, at = 0;

	for (n = 2; n >= 0; at += widths[n--]) {
		uint32_t mask = (1u << widths[n]) - 1;

		out |= ((a >> at & mask) + (b >> at & mask)) / 2 << at;
	}
	return out;
}

/* f[0] is now, f[k] was k frames ago; before the first frame, the first frame. Three changes or more
 * between two colours in the last six frames, the last change now or a frame ago: half of each of the
 * two. If not, half of the frame before. */
__attribute__((unused)) static uint32_t reference_steady(const uint32_t f[REFERENCE_PAST], int depth)
{
	uint32_t other = f[1];
	int k, changes = 0, last = 0;

	for (k = 0; k + 1 < REFERENCE_PAST; k++) {
		if (f[k] == f[k + 1])
			continue;
		if (!changes) {
			other = f[k + 1];
			last = k;
		} else if (!((f[k] == f[0] && f[k + 1] == other) || (f[k] == other && f[k + 1] == f[0]))) {
			break;
		}
		changes++;
	}
	return reference_half(f[0], changes >= 3 && last <= 1 ? other : f[1], depth);
}

/* What lume_ghost.h must show: the steps of "lcd_ghosting" of Gambatte, one after the other, in floating
 * point. f as above */
#define REFERENCE_GHOST 5	/* the frame of now and the four before it */

__attribute__((unused)) static uint32_t reference_ghost(const uint32_t f[REFERENCE_GHOST], int depth)
{
	static const int bits[3][3] = { { 5, 5, 5 }, { 5, 6, 5 }, { 8, 8, 8 } };
	const int *widths = bits[depth == 24 ? 2 : depth - 15];
	uint32_t out = 0;
	int n, k, at = 0;

	for (n = 2; n >= 0; at += widths[n--]) {
		uint32_t mask = (1u << widths[n]) - 1;
		double c = f[0] >> at & mask, step = 1;

		for (k = 1; k < REFERENCE_GHOST; k++) {
			step *= 0.333;
			c += ((double)(f[k] >> at & mask) - c) * step;
		}
		out |= (uint32_t)(c + 0.5) << at;
	}
	return out;
}

#endif
