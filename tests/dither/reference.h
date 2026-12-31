/* The rules of lume_dither.h (game-integrity-effects D4, D12, D13) written again, as slowly and as close to the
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

/* What a pixel becomes when half of the pattern stays */
static uint16_t halfway(uint16_t p, uint16_t flat)
{
	return average(p, flat);
}

/* Is first..last of the line A B A B? */
static bool alternates(const uint16_t *line, int first, int last)
{
	for (int i = first; i <= last; i++)
		if ((i < last && line[i] == line[i + 1]) || (i + 2 <= last && line[i] != line[i + 2]))
			return false;
	return true;
}

/* One pixel of B in `period`, from `first` to `last`, the first B at `spot` */
static bool sparse(const uint16_t *line, int first, int last, int spot, int period)
{
	uint16_t a = line[spot + 1], b = line[spot];

	for (int i = first; i <= last; i++)
		if (line[i] != ((i - spot) % period ? a : b))
			return false;
	return a != b;
}

/* The runs of one B in 4 or in 8, 5 periods and 2 pixels or longer, of close colours and without B
 * at the same places above or below. They are not next to another pattern in the tests: the filter
 * takes the first one that it finds there. */
static unsigned reference_sparse(const uint16_t *in, unsigned stride, int w, int h, int y, uint16_t *out)
{
	const uint16_t *line = in + y * stride;
	unsigned changed = 0;

	for (int period = 4; period <= 8; period *= 2)
		for (int first = 0; first + 5 * period + 1 < w; first++)
			for (int spot = first; spot < first + period; spot++) {
				int last = first + 5 * period + 1;
				bool above = y > 0, below = y < h - 1;
				uint16_t mix;

				if (!sparse(line, first, last, spot, period) ||
				    (first && sparse(line, first - 1, last, spot, period)))
					continue;
				while (last + 1 < w && sparse(line, first, last + 1, spot, period))
					last++;
				for (int i = spot; i <= last; i += period) {
					above = above && line[i - (int)stride] == line[spot];
					below = below && line[i + (int)stride] == line[spot];
				}
				if (above || below || difference(line[spot], line[spot + 1]) >= 192)
					continue;
				mix = average(line[spot], line[spot + 1]);
				for (int n = period; n > 2; n /= 2)
					mix = average(line[spot + 1], mix);
				for (int i = first; i <= last; i++, changed++)
					out[i] = mix;
			}
	return changed;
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
			bool strong = difference(line[first], line[first + 1]) >= 192;

			if (!opposite[0] && !opposite[1] && strong)
				continue;
			for (int i = first > done ? first : done; i <= last; i++, changed++) {
				uint16_t flat = average(line[first], line[first + 1]);

				out[y * w + i] = strong ? halfway(line[i], flat) : flat;
			}
			done = last + 1;
		}
		changed += reference_sparse(in, stride, w, h, y, out + y * w);
	}
	return changed;
}

/* --- the columns --- */

static int light(uint16_t p)	/* 5 bits of red, 6 of green, 5 of blue */
{
	struct colour c = split(p);

	return c.part[0] + (c.bits[1] == 5 ? c.part[1] * 2 : c.part[1]) + c.part[2];
}

/* 1 brighter than both neighbours by `contrast`, -1 darker, 0 neither */
static int peak(const uint16_t *line, int w, int x, int contrast)
{
	int c, l, r;

	if (x < 1 || x > w - 2)
		return 0;
	c = light(line[x]), l = light(line[x - 1]), r = light(line[x + 1]);
	return c >= l + contrast && c >= r + contrast ? 1 : c <= l - contrast && c <= r - contrast ? -1 : 0;
}

/* Marks in `to` the pixels with a peak for `lines` lines of from..to_line (that swaps on every line
 * when `mesh`), where `run` of them are side by side */
static void peaks_that_last(const uint16_t *in, int stride, int w, int from, int end, int contrast,
			    int lines, int run, bool mesh, bool *to)
{
	bool *lasts = calloc(w * (end + 1), 1);

	for (int y = from; y + lines <= end; y++)
		for (int x = 0; x < w; x++) {
			int kind = peak(in + y * stride, w, x, contrast);
			bool all = kind != 0;

			for (int n = 1; n < lines && all; n++)
				all = peak(in + (y + n) * stride, w, x, contrast) == (mesh && n & 1 ? -kind : kind);
			for (int n = 0; n < lines && all; n++)
				lasts[(y + n) * w + x] = true;
		}
	for (int y = from; y < end; y++)
		for (int x = 0; x + run <= w; x++) {
			bool all = true;

			for (int n = 0; n < run && all; n++)
				all = lasts[y * w + x + n];
			for (int n = 0; n < run && all; n++)
				to[y * w + x + n] = true;
		}
	free(lasts);
}

static void grow(bool *area, const bool *weak, const bool *next, int w)
{
	for (int x = 0; next && x < w; x++)
		area[x] |= next[x] && weak[x];
	for (int way = 1; way >= -1; way -= 2) {
		bool *was = malloc(w);

		memcpy(was, area, w);
		for (int x = 0; x < w; x++)
			for (int n = 1; was[x] && n < 32 && x + n * way >= 0 && x + n * way < w && weak[x + n * way]; n++)
				area[x + n * way] = true;
		free(was);
	}
}

/* `shown` is what the dithering left of `in`; both without gaps for the first, with `stride` for the
 * second. Changes `shown` and returns how many pixels it touched. */
static unsigned reference_columns(uint16_t *shown, const uint16_t *in, unsigned stride, int w, int h)
{
	bool *area = calloc(w * h, 1), *weak = calloc(w * h, 1);
	unsigned changed = 0;

	/* only lines with 5 peaks side by side count, and they must follow one another */
	for (int from = 0, end; w > 6 && from < h; from = end + 1) {
		for (end = from; end < h; end++) {
			int most = 0;

			for (int x = 0, n = 0; x < w; x++) {
				n = peak(shown + end * w, w, x, 6) ? n + 1 : 0;
				most = n > most ? n : most;
			}
			if (most < 5)
				break;
		}
		peaks_that_last(shown, w, w, from, end, 6, 10, 7, false, area);
		peaks_that_last(shown, w, w, from, end, 6, 4, 5, true, area);
		peaks_that_last(shown, w, w, from, end, 2, 2, 3, false, weak);
		peaks_that_last(shown, w, w, from, end, 2, 2, 3, true, weak);
		for (int y = from; y < end; y++)
			grow(area + y * w, weak + y * w, y > from ? area + (y - 1) * w : NULL, w);
		for (int y = end - 1; y >= from; y--)
			grow(area + y * w, weak + y * w, y + 1 < end ? area + (y + 1) * w : NULL, w);
	}
	for (int y = 0; y < h; y++)
		for (int x = 0; x < w; x++) {
			const uint16_t *p = in + y * stride + x;

			if (!area[y * w + x] || shown[y * w + x] != *p)
				continue;
			shown[y * w + x] = halfway(*p, average(*p, average(p[-1], p[1])));
			changed++;
		}
	free(area);
	free(weak);
	return changed;
}

#endif
