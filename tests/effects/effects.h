/* Counts, frame by frame, the tricks that a game draws for the screen of its time
 * (game-integrity-effects 1.1, design D5). Shared by the libretro host and by its test.
 *
 * Alternation: a pixel that goes A B A B... for ALT_FRAMES frames. One flash or the edge of
 * something that moves gives A B A once, so it is not enough; and a striped background that
 * scrolls does alternate on a fixed pixel, so a pixel whose neighbourhood was near it in the last two
 * steps is counted apart, as motion. So is a screen that shakes.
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
#define RING 9
#define ALT_FRAMES 4		/* times in a row f[n]==f[n-2] && f[n]!=f[n-1]: 6 frames, A B A B A B */
#define PAIR_FRAMES 8		/* the same for A A B B: 12 frames */
#define ALT_SMALL 16		/* pixels: less than this is not a sprite */
#define ALT_SPRITE 64		/* pixels: an 8x8 sprite */
#define SHIFT 16		/* the largest shift, in pixels a frame, taken as motion */
#define MAX_RUN 64		/* the last bar of the histogram: this long or longer */

/* What is above or below the run, along all of it (but for its two ends, from 5 on): the same two
 * colours in the opposite phase (a chequered area), in the same phase (columns), or something else */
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
	uint64_t checker_frames_with[MAX_RUN + 1];	/* the same, only the ones of KIND_CHECKER */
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

/* Is the block of f0 around x,y in f1, dx,dy away? */
static bool effects_block_at(const uint32_t *f0, const uint32_t *f1, int w, int h, int x, int y, int dx, int dy)
{
	int bx, by, seen = 0;

	for (by = y - 2; by <= y + 2; by++) {
		for (bx = x - 3; bx <= x + 3; bx++) {
			int x1 = bx + dx, y1 = by + dy;

			if (bx < 0 || by < 0 || bx >= w || by >= h || x1 < 0 || y1 < 0 || x1 >= w || y1 >= h)
				continue;
			seen++;
			if (f0[by * w + bx] != f1[y1 * w + x1])
				return false;
		}
	}
	return seen >= 12;		/* what is left of the block in a corner */
}

/* Is the block around x,y in the picture `now` somewhere near, but not in the same place, in the
 * picture `step` frames before? */
static bool effects_moved(const struct effects *e, unsigned now, unsigned step, int x, int y)
{
	static int last_dx[RING], last_dy[RING];	/* most of a picture moves together: try it first */
	const uint32_t *f0 = effects_frame(e, now), *f1 = effects_frame(e, now + step);
	int dx, dy, w = e->w, h = e->h;

	if ((last_dx[now] || last_dy[now]) &&
	    effects_block_at(f0, f1, w, h, x, y, last_dx[now], last_dy[now]))
		return true;
	for (dy = -SHIFT; dy <= SHIFT; dy++) {
		for (dx = -SHIFT; dx <= SHIFT; dx++) {
			if ((dx || dy) && effects_block_at(f0, f1, w, h, x, y, dx, dy)) {
				last_dx[now] = dx;
				last_dy[now] = dy;
				return true;
			}
		}
	}
	return false;
}

/* Motion explains the pixel: what is there now was near it before, and so was what was there before.
 * Asked of two pictures in a row, because where something blinks over a plain background the picture
 * without it is plain and any shift explains it. The two shifts may differ: a speed of one pixel and a
 * half is 1, 2, 1, 2, and a screen that shakes goes and comes back. */
static bool effects_motion(const struct effects *e, unsigned step, int x, int y)
{
	return effects_moved(e, 0, step, x, y) && effects_moved(e, step, step, x, y);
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
	unsigned x, y, end, n, in_runs[MAX_RUN + 1] = { 0 }, in_checkers[MAX_RUN + 1] = { 0 };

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
			unsigned length, kind = KIND_ALONE, contrast;
			int side;

			end = x + 1;
			if (!start[y * w + x])
				continue;
			while (end < w && start[y * w + end] == start[y * w + x])
				end++;
			length = end - (start[y * w + x] - 1u);
			for (side = -1; side <= 1; side += 2) {
				const uint32_t *l = p + y * w, *o = l + side * (int)w;
				bool opposite = true, same = true;
				unsigned first = end - length, ends = length >= 5;

				if ((!y && side < 0) || (y == h - 1 && side > 0))
					continue;
				for (n = first + ends; n < end - ends; n++) {
					opposite = opposite && o[n] == l[first + !((n - first) & 1)];
					same = same && o[n] == l[n];
				}
				if (opposite)
					kind = KIND_CHECKER;
				else if (kind != KIND_CHECKER && same)
					kind = KIND_COLUMNS;
			}
			contrast = effects_difference(p[y * w + x], p[y * w + x + 1]);
			length = length > MAX_RUN ? MAX_RUN : length;
			c->runs[kind][contrast >= CONTRAST_LIMIT][length]++;
			for (n = 3; n <= length; n++) {
				in_runs[n] += end - x;
				in_checkers[n] += kind == KIND_CHECKER ? end - x : 0;
			}
		}
	}
	c->run_frames++;
	c->run_pixels_read += w * h;
	for (n = 3; n <= MAX_RUN; n++) {
		c->run_frames_with[n] += in_runs[n] >= ALT_SPRITE;
		c->checker_frames_with[n] += in_checkers[n] >= ALT_SPRITE;
	}
}

/* Forget the frames before: the size changed, or the game jumped */
static void effects_reset(struct effects *e)
{
	e->valid = 0;
	memset(e->alt, 0, sizeof(e->alt));
	memset(e->pair, 0, sizeof(e->pair));
}

/* The next frame, w x h pixels of 0xRRGGBB, only kept: enough for effects_flicker */
static void effects_keep(struct effects *e, const uint32_t *pixels, unsigned w, unsigned h)
{
	if (w != e->w || h != e->h) {
		e->w = w;
		e->h = h;
		effects_reset(e);
	}
	e->at = (e->at + 1) % RING;
	memcpy(e->ring[e->at], pixels, w * h * sizeof(*pixels));
	e->valid += e->valid < RING;
}

/* The next frame, kept and counted. `read_runs`: also read the lines. */
static void effects_add(struct effects *e, const uint32_t *pixels, unsigned w, unsigned h,
			bool read_runs, struct counts *c)
{
	const uint32_t *f0, *f1, *f2, *f3, *f4;
	unsigned n, size = w * h, changed = 0, alt = 0, pair = 0, motion = 0;
	bool blank = true;

	effects_keep(e, pixels, w, h);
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
			is_alt = !effects_motion(e, 1, n % w, n / w);
			alt += is_alt;
			motion += !is_alt;
		} else if (e->pair[n] >= PAIR_FRAMES && !effects_motion(e, 2, n % w, n / w)) {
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
