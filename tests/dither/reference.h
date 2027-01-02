/* The rules of lume_dither.h (game-integrity-effects D4, D12, D13, D18, D19) written again, as slowly and as close to the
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

/* What a pixel becomes when half of the pattern stays, or none of it (the value "full") */
static bool whole;
static uint16_t halfway(uint16_t p, uint16_t flat)
{
	return whole ? flat : average(p, flat);
}

/* The lines where close colours were joined */
static bool joined_line[720 * 576 / 256];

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
				joined_line[y] = true;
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
	memset(joined_line, 0, sizeof(joined_line));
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
			/* three strokes of a letter on a plain ground */
			if (!strong && last - first == 6 && first && last < w - 1 && line[first - 1] == line[first] && line[last + 1] == line[last])
				continue;
			for (int i = first > done ? first : done; i <= last; i++, changed++) {
				uint16_t flat = average(line[first], line[first + 1]);

				out[y * w + i] = strong ? halfway(line[i], flat) : flat;
			}
			done = last + 1;
			joined_line[y] |= !strong;
		}
		changed += reference_sparse(in, stride, w, h, y, out + y * w);
	}
	return changed;
}

/* --- the other steps of a gradient --- */

/* 8 pixels: 0 plain, 1 to 4 pixels of the other colour, never side by side (the last one is beside the
 * first one, as they repeat), or -1 for anything else. `mix` gets their average. */
static int step_of(const uint16_t *p, uint16_t *mix)
{
	uint16_t other = p[0];
	int n = 0, first = 1;
	bool is[8];

	for (int i = 0; i < 8; i++)
		if (p[i] != p[0])
			other = p[i];
	for (int i = 0; i < 8; i++) {
		if (p[i] != p[0] && p[i] != other)
			return -1;
		is[i] = p[i] != p[0];
		n += is[i];
	}
	*mix = p[0];
	if (!n)
		return 0;
	if (n > 4) {
		n = 8 - n;
		first = 0;
	}
	for (int i = 0; i < 8; i++)
		if (is[i] == first && is[(i + 1) % 8] == first)
			return -1;
	if (difference(p[0], other) >= 192)
		return -1;
	struct colour a = split(p[0]), b = split(other);
	int other_n = first ? n : 8 - n;

	for (int i = 0; i < 3; i++)
		a.part[i] = (a.part[i] * (8 - other_n) + b.part[i] * other_n) / 8;
	*mix = join(a);
	return n;
}

static bool goes_with(const uint16_t *beside, const uint16_t *p)
{
	uint16_t mix;
	int n = step_of(beside, &mix);

	return n >= 0 && (!n || memcmp(beside, p, 16)) && difference(beside[0], p[0]) < 192 && difference(beside[1], p[1]) < 192;
}

/* `shown` without gaps between the lines. Returns how many pixels it wrote. */
static unsigned reference_steps(uint16_t *shown, const uint16_t *in, unsigned stride, int w, int h)
{
	unsigned changed = 0;

	for (int y = 0; y < h; y++) {
		const uint16_t *line = in + y * stride;

		for (int x = 0; x + 16 <= w;) {
			int from = x, to, first, last, good = 0, all = 0;
			uint16_t mix;

			x += 8;
			if (memcmp(line + from, line + from + 8, 16) || step_of(line + from, &mix) < 1)
				continue;
			for (to = from + 8; to + 8 <= w && !memcmp(line + to, line + from, 16); to += 8)
				;
			x = to;
			for (last = to; last < w && line[last] == line[last - 8]; last++)
				;
			for (first = from; first > 0 && line[first - 1] == line[first + 7]; first--)
				;
			if (last - first < 24 || alternates(line, from, from + 7))
				continue;
			for (int i = from; i + 8 <= last; i += 8, all++)
				good += (!y || goes_with(line + i - (int)stride, line + from)) &&
					(y == h - 1 || goes_with(line + i + (int)stride, line + from));
			if (good * 2 < all)
				continue;
			for (int i = first; i < last; i++, changed++)
				shown[y * w + i] = mix;
			joined_line[y] = true;
		}
	}
	return changed;
}

static int brightness(uint16_t p)
{
	return difference(p, 0);
}

/* Is the line `y` lighter, or darker, than both of the lines beside it at `x`, and not by much? */
static bool stripe(const uint16_t *was, int w, int h, int x, int y)
{
	if (y < 1 || y > h - 2)
		return false;
	int up = brightness(was[y * w + x]) - brightness(was[(y - 1) * w + x]);
	int down = brightness(was[y * w + x]) - brightness(was[(y + 1) * w + x]);

	return abs(up) < 100 && abs(down) < 100 && ((up > 0 && down > 0) || (up < 0 && down < 0));
}

static unsigned reference_stripes(uint16_t *shown, const uint16_t *in, unsigned stride, int w, int h)
{
	uint16_t *was = malloc(w * h * 2 + 1);
	unsigned changed = 0;

	memcpy(was, shown, w * h * 2);
	for (int y = 2; y < h - 2; y++) {
		if (!joined_line[y - 1] && !joined_line[y] && !joined_line[y + 1])
			continue;
		for (int x = 1; x < w - 1; x++) {
			const uint16_t *p = was + y * w + x;
			bool joined = false;

			for (int n = -1; n <= 1; n++)
				joined |= p[n * w] != in[(y + n) * (int)stride + x];
			if (!joined || p[0] != p[-1] || p[0] != p[1] || !stripe(was, w, h, x, y) ||
			    (!stripe(was, w, h, x, y - 1) && !stripe(was, w, h, x, y + 1)))
				continue;
			shown[y * w + x] = average(p[0], average(p[-w], p[w]));
			changed++;
		}
	}
	free(was);
	return changed;
}

/* --- shading on round things: short groups of pixels that alternate --- */

static int five_bits(uint16_t p, int i)
{
	struct colour c = split(p);

	return c.part[i] >> (c.bits[i] - 5);
}

static int apart5(uint16_t a, uint16_t b)
{
	int sum = 0;

	for (int i = 0; i < 3; i++)
		sum += abs(five_bits(a, i) - five_bits(b, i));
	return sum;
}

/* How far the pixel is from the average of the two beside it, twice; 0 when it is no peak */
static int height(const uint16_t *line, int w, int x)
{
	int sum = 0;

	if (x < 1 || x > w - 2)
		return 0;
	for (int i = 0; i < 3; i++)
		sum += abs(2 * five_bits(line[x], i) - five_bits(line[x - 1], i) - five_bits(line[x + 1], i));
	return sum > 2 && sum > 2 * apart5(line[x - 1], line[x + 1]) ? sum : 0;
}

/* Are `x` and the next one peaks that go opposite ways? */
static bool linked(const uint16_t *line, int w, int x)
{
	int a = height(line, w, x), b = height(line, w, x + 1), sum = 0;

	if (!a || !b)
		return false;
	for (int i = 0; i < 3; i++) {
		int one = 2 * five_bits(line[x], i) - five_bits(line[x - 1], i) - five_bits(line[x + 1], i);
		int two = 2 * five_bits(line[x + 1], i) - five_bits(line[x], i) - five_bits(line[x + 2], i);

		sum += abs((one >> 1) + (two >> 1));
	}
	return sum <= (a < b ? a : b) / 2;
}

/* How many pixels the group of each peak of the line has */
static void groups(const uint16_t *line, int w, int *size)
{
	for (int x = 0, end; x < w; x = end) {
		for (end = x + 1; linked(line, w, end - 1); end++)
			;
		for (int i = x; i < end; i++)
			size[i] = end - x;
	}
}

/* The pixels across are like this one, and the one above or below is not */
static bool in_mesh(const uint16_t *in, int stride, int w, int h, int x, int y)
{
	const uint16_t *p = in + y * stride + x;
	bool sides = false, other = false;
	int across = 0;

	for (int n = -1; n <= 1; n += 2) {
		const uint16_t *q = p + n * stride;

		if (y + n < 0 || y + n >= h)
			continue;
		sides |= apart5(p[-1], *q) < 6 || apart5(p[1], *q) < 6;
		across += (apart5(*p, q[-1]) < 6) + (apart5(*p, q[1]) < 6);
		other |= apart5(*p, *q) > height(p - x, w, x) / 4;
	}
	return sides && across >= 2 && other;
}

static unsigned reference_short(uint16_t *shown, const uint16_t *in, unsigned stride, int w, int h)
{
	bool *take = calloc(w * h, 1), *more = calloc(w * h, 1), *any = calloc(h, 1);
	int *size = malloc(w * h * sizeof(*size));
	unsigned changed = 0;

	for (int y = 0; y < h; y++)
		groups(in + y * stride, w, size + y * w);
	for (int y = 0; y < h; y++)
		for (int x = 0; x < w; x++) {
			const uint16_t *line = in + y * stride;
			int high = height(line, w, x), n = size[y * w + x];
			bool mesh = high && in_mesh(in, stride, w, h, x, y);

			take[y * w + x] = high && (((high < 35 || (mesh && high < 46)) && (n == 2 || n == 4 || n > 5)) || (mesh && n > 7));
			any[y] |= take[y * w + x];
		}
	for (int y = 0; y < h; y++)
		for (int x = 0; any[y] && x < w; x++) {
			const uint16_t *line = in + y * stride;
			const bool *t = take + y * w + x;
			int high = height(line, w, x);
			bool weak = high && size[y * w + x] > 1 && (high < 35 || (high < 46 && in_mesh(in, stride, w, h, x, y)));

			more[y * w + x] = *t || (weak && (t[-1] || t[1] || (y && t[-w]) || (y < h - 1 && t[w])));
		}
	for (int y = 0; y < h; y++) {
		joined_line[y] |= any[y];
		for (int x = 1; any[y] && x < w - 1; x++) {
			const uint16_t *p = in + y * stride + x;
			int high = height(p - x, w, x);
			bool on = more[y * w + x];

			for (int n = -1; n <= 1 && high && high < 46 && apart5(p[-1], p[1]) < 3; n += 2)
				for (int s = -1; s <= 1 && y + n >= 0 && y + n < h; s++)
					on |= more[(y + n) * w + x + s] && apart5(*p, p[n * (int)stride + s]) < 3;
			if (!on || shown[y * w + x] != *p)
				continue;
			shown[y * w + x] = average(*p, average(p[-1], p[1]));
			changed++;
		}
	}
	free(take);
	free(more);
	free(any);
	free(size);
	return changed;
}

static unsigned reference_gradient(uint16_t *shown, const uint16_t *in, unsigned stride, int w, int h)
{
	unsigned changed = w < 24 ? 0 : reference_steps(shown, in, stride, w, h);

	if (w > 6)
		changed += reference_short(shown, in, stride, w, h);
	return w < 24 ? changed : changed + reference_stripes(shown, in, stride, w, h);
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

/* `shown` is what the rules above left of `in`, without gaps between the lines. The areas are looked for
 * in `in`. Changes `shown` and returns how many pixels it touched. */
static unsigned reference_columns(uint16_t *shown, const uint16_t *in, unsigned stride, int w, int h)
{
	bool *area = calloc(w * h, 1), *weak = calloc(w * h, 1);
	unsigned changed = 0;

	/* only lines with 5 peaks side by side count, and they must follow one another */
	for (int from = 0, end; w > 6 && from < h; from = end + 1) {
		for (end = from; end < h; end++) {
			int most = 0;

			for (int x = 0, n = 0; x < w; x++) {
				n = peak(in + end * (int)stride, w, x, 6) ? n + 1 : 0;
				most = n > most ? n : most;
			}
			if (most < 5)
				break;
		}
		peaks_that_last(in, stride, w, from, end, 6, 10, 7, false, area);
		peaks_that_last(in, stride, w, from, end, 6, 4, 5, true, area);
		peaks_that_last(in, stride, w, from, end, 2, 2, 3, false, weak);
		peaks_that_last(in, stride, w, from, end, 2, 2, 3, true, weak);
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
