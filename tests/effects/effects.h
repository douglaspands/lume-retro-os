/* Counts, frame by frame, the tricks that a game draws for the screen of its time
 * (game-integrity-effects 1.1, design D5). Shared by the libretro host and by its test.
 *
 * Alternation: a pixel that goes A B A B... for ALT_FRAMES frames. One flash or the edge of
 * something that moves gives A B A once, so it is not enough; and a striped background that
 * scrolls does alternate on a fixed pixel, so a pixel whose neighbourhood is explained by the same
 * small shift in the last two steps is counted apart, as motion.
 *
 * Pairs: the same with every picture shown twice (A A B B), what a game that thinks at half of the
 * rate gives. Mixing one frame with the one before does not join these.
 *
 * Runs: the longest stretches of a line with A B A B..., with the length and what is around them. */
#ifndef LUME_EFFECTS_H
#define LUME_EFFECTS_H

#include <stdbool.h>
#include <stdint.h>
#include <stdlib.h>
#include <string.h>

#define MAX_W 720
#define MAX_H 576
#define MAX_PIXELS (MAX_W * MAX_H)
#define RING 5
#define ALT_FRAMES 4		/* times in a row f[n]==f[n-2] && f[n]!=f[n-1]: 6 frames, A B A B A B */
#define PAIR_FRAMES 8		/* the same for A A B B: 12 frames */
#define ALT_SMALL 16		/* pixels: less than this is not a sprite */
#define ALT_SPRITE 64		/* pixels: an 8x8 sprite */
#define SHIFT 8			/* the largest shift, in pixels a frame, taken as motion */
#define MAX_RUN 64		/* the last bar of the histogram: this long or longer */

/* What is above or below the middle of the run: the same two colours in the opposite phase (a
 * chequered area), in the same phase (columns), or something else */
enum { KIND_CHECKER, KIND_COLUMNS, KIND_ALONE, KINDS };
/* How different the two colours are, by the sum of the differences of R, G and B (0 to 765) */
enum { CONTRAST_LOW, CONTRAST_HIGH, CONTRASTS };
#define CONTRAST_LIMIT 192

struct counts {
	uint64_t frames, blank, still, wide, wide_detail;
	uint64_t raw_alt_px;		/* f[n]==f[n-2] && f[n]!=f[n-1], once */
	uint64_t alt_px, motion_px, pair_px;
	uint64_t moved_px;		/* changed since the last frame and not alternation */
	uint64_t alt_frames_small, alt_frames_sprite, alt_frames_flash, pair_frames;
	uint64_t run_frames;		/* frames whose lines were read */
	uint64_t run_pixels_read;
	uint64_t runs[KINDS][CONTRASTS][MAX_RUN + 1];
	uint64_t mesh[MAX_RUN + 1];	/* one pixel yes, one no of ONE colour over a picture */
	uint64_t run_frames_with[MAX_RUN + 1];	/* frames with ALT_SPRITE pixels in runs this long or longer */
};

struct effects {
	uint32_t ring[RING][MAX_PIXELS];
	unsigned at, valid, w, h;
	uint8_t alt[MAX_PIXELS], pair[MAX_PIXELS];
	/* of the last frame */
	unsigned last_alt, last_pair, last_wide_detail;
	bool last_flash;
};

static inline const uint32_t *effects_frame(const struct effects *e, unsigned back)
{
	return e->ring[(e->at + RING - back) % RING];
}

/* Is the block around x,y in `now` the one of `before` moved, and that one the one of `earlier`
 * moved by the same? */
static bool effects_motion(const struct effects *e, const uint32_t *now, const uint32_t *before,
			   const uint32_t *earlier, int x, int y)
{
	int dx, dy, bx, by;

	for (dy = -SHIFT; dy <= SHIFT; dy++) {
		for (dx = -SHIFT; dx <= SHIFT; dx++) {
			unsigned seen = 0;
			bool same = dx || dy;

			for (by = y - 2; same && by <= y + 2; by++) {
				for (bx = x - 3; same && bx <= x + 3; bx++) {
					int x2 = bx + 2 * dx, y2 = by + 2 * dy;

					if (bx < 0 || by < 0 || bx >= (int)e->w || by >= (int)e->h ||
					    x2 < 0 || y2 < 0 || x2 >= (int)e->w || y2 >= (int)e->h)
						continue;
					seen++;
					same = now[by * e->w + bx] == before[(by + dy) * e->w + bx + dx] &&
					       before[(by + dy) * e->w + bx + dx] == earlier[y2 * e->w + x2];
				}
			}
			if (same && seen >= 12)		/* what is left of the block in a corner */
				return true;
		}
	}
	return false;
}

static unsigned effects_difference(uint32_t a, uint32_t b)
{
	return abs((int)(a >> 16 & 255) - (int)(b >> 16 & 255)) +
	       abs((int)(a >> 8 & 255) - (int)(b >> 8 & 255)) + abs((int)(a & 255) - (int)(b & 255));
}

/* The runs of one picture. A run is as long as it can be: A B A B A is one of 5. */
static void effects_runs(const uint32_t *p, unsigned w, unsigned h, struct counts *c)
{
	static uint16_t start[MAX_PIXELS];	/* 1 + where the run over this pixel starts; 0: none */
	unsigned x, y, end, n, in_runs[MAX_RUN + 1] = { 0 };

	memset(start, 0, w * h * sizeof(*start));
	for (y = 0; y < h; y++) {
		const uint32_t *l = p + y * w;

		for (x = 0; x + 2 < w; x = end > x + 2 ? end - 1 : x + 1) {
			for (end = x + 1; end < w && l[end] != l[end - 1] &&
			     (end == x + 1 || l[end] == l[end - 2]); end++)
				;
			if (end - x >= 3)
				/* two runs may share a pixel: it stays with the first */
				for (n = x + !!start[y * w + x]; n < end; n++)
					start[y * w + n] = x + 1;
		}
		/* one colour in every other pixel, over pixels that are not all the same */
		for (x = 0; x + 6 < w; x++) {
			bool plain = true;

			if (x >= 2 && l[x - 2] == l[x] && l[x - 1] != l[x])
				continue;
			for (end = x + 2; end < w && l[end] == l[x] && l[end - 1] != l[x]; end += 2)
				plain = plain && l[end - 1] == l[x + 1];
			end--;		/* one past the last pixel of the colour */
			if (!plain && end - x >= 7)
				c->mesh[end - x > MAX_RUN ? MAX_RUN : end - x]++;
		}
	}
	for (y = 0; y < h; y++) {
		for (x = 0; x < w; x = end) {
			unsigned length, middle, kind = KIND_ALONE, contrast;
			int side;

			end = x + 1;
			if (!start[y * w + x])
				continue;
			while (end < w && start[y * w + end] == start[y * w + x])
				end++;
			length = end - (start[y * w + x] - 1u);
			middle = x + (end - x - 1) / 2;		/* never the last: there are 2 or more */
			for (side = -1; side <= 1; side += 2) {
				const uint32_t *l = p + y * w + middle, *o = l + side * (int)w;

				if ((!y && side < 0) || (y == h - 1 && side > 0) ||
				    !start[(y + side) * w + middle])
					continue;
				if (o[0] == l[1] && o[1] == l[0])
					kind = KIND_CHECKER;
				else if (kind != KIND_CHECKER && o[0] == l[0] && o[1] == l[1])
					kind = KIND_COLUMNS;
			}
			contrast = effects_difference(p[y * w + x], p[y * w + x + 1]);
			length = length > MAX_RUN ? MAX_RUN : length;
			c->runs[kind][contrast >= CONTRAST_LIMIT][length]++;
			for (n = 3; n <= length; n++)
				in_runs[n] += end - x;
		}
	}
	c->run_frames++;
	c->run_pixels_read += w * h;
	for (n = 3; n <= MAX_RUN; n++)
		c->run_frames_with[n] += in_runs[n] >= ALT_SPRITE;
}

/* Forget the frames before: the size changed, or the game jumped */
static void effects_reset(struct effects *e)
{
	e->valid = 0;
	memset(e->alt, 0, sizeof(e->alt));
	memset(e->pair, 0, sizeof(e->pair));
}

/* The next frame, w x h pixels of 0xRRGGBB. `read_runs`: also read the lines. */
static void effects_add(struct effects *e, const uint32_t *pixels, unsigned w, unsigned h,
			bool read_runs, struct counts *c)
{
	const uint32_t *f0, *f1, *f2, *f3, *f4;
	unsigned n, size = w * h, changed = 0, alt = 0, pair = 0, motion = 0;
	bool blank = true;

	if (w != e->w || h != e->h) {
		e->w = w;
		e->h = h;
		effects_reset(e);
	}
	e->at = (e->at + 1) % RING;
	memcpy(e->ring[e->at], pixels, size * sizeof(*pixels));
	e->valid += e->valid < RING;
	f0 = effects_frame(e, 0);
	f1 = effects_frame(e, 1);
	f2 = effects_frame(e, 2);
	f3 = effects_frame(e, 3);
	f4 = effects_frame(e, 4);

	for (n = 1; blank && n < size; n++)
		blank = f0[n] == f0[0];
	for (n = 0; n < size; n++) {
		bool now = e->valid >= 3 && f0[n] == f2[n] && f0[n] != f1[n];
		bool two = e->valid >= 5 && f0[n] == f4[n] && f0[n] != f2[n] &&
			   (f0[n] == f1[n]) != (f0[n] == f3[n]);
		bool is_alt = false;

		c->raw_alt_px += now;
		e->alt[n] = now ? e->alt[n] + (e->alt[n] < 255) : 0;
		e->pair[n] = two ? e->pair[n] + (e->pair[n] < 255) : 0;
		if (e->alt[n] >= ALT_FRAMES) {
			is_alt = !effects_motion(e, f0, f1, f2, n % w, n / w);
			alt += is_alt;
			motion += !is_alt;
		} else if (e->pair[n] >= PAIR_FRAMES && !effects_motion(e, f0, f2, f4, n % w, n / w)) {
			pair++;
		}
		if (e->valid >= 2 && f0[n] != f1[n]) {
			changed++;
			c->moved_px += !is_alt;
		}
	}
	e->last_alt = alt;
	e->last_pair = pair;
	e->last_flash = alt > size / 2;
	e->last_wide_detail = 0;
	if (w == 512)
		for (n = 0; n < size; n += 2)
			e->last_wide_detail += f0[n] != f0[n + 1];

	c->frames++;
	c->blank += blank;
	c->still += e->valid >= 2 && !changed;
	c->wide += w == 512;
	c->wide_detail += e->last_wide_detail >= ALT_SPRITE;
	c->alt_px += alt;
	c->motion_px += motion;
	c->pair_px += pair;
	c->alt_frames_small += alt >= ALT_SMALL;
	c->alt_frames_sprite += alt >= ALT_SPRITE;
	c->alt_frames_flash += e->last_flash;
	c->pair_frames += pair >= ALT_SPRITE;
	if (read_runs && !blank)
		effects_runs(f0, w, h, c);
}

#endif
