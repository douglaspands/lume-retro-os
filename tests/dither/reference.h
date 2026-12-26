/* The rule of lume_dither.h (game-integrity-effects D4) written again, as slowly and as close to the
 * text as it can be: what the tests compare the filter with. Pixels of RGB565, or 0RGB1555 with
 * USE_15BPP_RENDERING. */
#ifndef LUME_DITHER_REFERENCE_H
#define LUME_DITHER_REFERENCE_H

#include <stdbool.h>
#include <stdint.h>
#include <stdlib.h>
#include <string.h>

struct colour { int part[3], bits[3]; };

static struct colour split(uint16_t p)
{
#ifdef USE_15BPP_RENDERING
	return (struct colour){ { p >> 10 & 31, p >> 5 & 31, p & 31 }, { 5, 5, 5 } };
#else
	return (struct colour){ { p >> 11, p >> 5 & 63, p & 31 }, { 5, 6, 5 } };
#endif
}

static uint16_t join(struct colour c)
{
	return (c.part[0] << c.bits[1] | c.part[1]) << 5 | c.part[2];
}

static uint16_t average(uint16_t a, uint16_t b)
{
	struct colour x = split(a), y = split(b);

	for (int i = 0; i < 3; i++)
		x.part[i] = (x.part[i] + y.part[i]) / 2;
	return join(x);
}

/* |dR| + |dG| + |dB| with 8 bits for each, the high bits repeated in the low ones */
static int difference(uint16_t a, uint16_t b)
{
	struct colour x = split(a), y = split(b);
	int sum = 0;

	for (int i = 0; i < 3; i++) {
		int n = x.bits[i];

		sum += abs((x.part[i] << (8 - n) | x.part[i] >> (2 * n - 8)) -
			   (y.part[i] << (8 - n) | y.part[i] >> (2 * n - 8)));
	}
	return sum;
}

/* Is first..last of the line A B A B? */
static bool alternates(const uint16_t *line, int first, int last)
{
	for (int i = first; i <= last; i++)
		if ((i < last && line[i] == line[i + 1]) || (i + 2 <= last && line[i] != line[i + 2]))
			return false;
	return true;
}

/* Writes to `out` (no gaps between the lines) what must be shown and returns how many pixels belong
 * to a run that changes. `long_runs`, if there is one, gets how many runs of 7 or more there are. */
static unsigned reference(const uint16_t *in, unsigned stride, int w, int h, uint16_t *out,
			  unsigned *long_runs)
{
	unsigned changed = 0;

	if (long_runs)
		*long_runs = 0;
	for (int y = 0; y < h; y++) {
		const uint16_t *line = in + y * stride;
		int done = 0, last;

		memcpy(out + y * w, line, w * sizeof(*line));
		for (int first = 0; first + 6 < w; first++) {
			bool opposite[2] = { y > 0, y < h - 1 };

			/* the longest: it does not go on to the left */
			if (!alternates(line, first, first + 6) ||
			    (first && alternates(line, first - 1, first + 1)))
				continue;
			for (last = first + 6; last + 1 < w && alternates(line, last - 1, last + 1); last++)
				;
			if (long_runs)
				++*long_runs;
			for (int i = first + 1; i < last; i++) {
				uint16_t other = line[i] == line[first] ? line[first + 1] : line[first];

				opposite[0] = opposite[0] && line[i - (int)stride] == other;
				opposite[1] = opposite[1] && line[i + (int)stride] == other;
			}
			if (!opposite[0] && !opposite[1] && difference(line[first], line[first + 1]) >= 192)
				continue;
			for (int i = first > done ? first : done; i <= last; i++, changed++)
				out[y * w + i] = average(line[first], line[first + 1]);
			done = last + 1;
		}
	}
	return changed;
}

#endif
