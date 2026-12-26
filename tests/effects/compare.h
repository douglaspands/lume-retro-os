/* What an effect of the core does to the picture: the same frames as drawn and as shown with it on.
 *
 * Flicker is wider than the alternation of effects.h: a pixel that changes in at least FLICKER_CHANGES
 * of the last 8 steps, that is not motion, and that repeats every 2, 3 or 4 frames; or that goes
 * between two colours with BROKEN_CHANGES of them, which is one frame yes, one no with some frame
 * missing: the 75 frames a second of the WonderSwan shown at 60. A picture of few colours that scrolls
 * also changes that often, but does not repeat. How much of it is left is how far the colour still jumps, against how far it jumped. */
#ifndef LUME_COMPARE_H
#define LUME_COMPARE_H

#include <stdio.h>

#include "effects.h"

#define FLICKER_CHANGES 4
#define BROKEN_CHANGES 6

enum { CYCLE_2, CYCLE_3, CYCLE_4, CYCLE_BROKEN, CYCLES };

struct comparison {
	uint64_t frames;
	uint64_t flicker_frames, after_frames;	/* with ALT_SPRITE pixels that flicker: as drawn, as shown */
	uint64_t flicker_px, after_px;
	uint64_t flicker[CYCLES], left[CYCLES];	/* how far those pixels jump: as drawn, as shown */
	/* frames where less than ALT_SMALL pixels flicker: what the effect changes is a trail */
	uint64_t calm_frames, calm_px, trail_px, trail_jump;
	uint64_t late_px;		/* the pixel had stopped, and what is shown still differs */
	uint64_t trail_frames;		/* 5% of the picture or more */
	unsigned last_left;
};

/* The cycle of a pixel that changes, or CYCLES */
static int effects_cycle(const struct effects *e, unsigned n)
{
	uint32_t f[RING];
	unsigned cycle, back, other, changes = 0;
	bool two = true;

	for (back = 0; back < RING; back++) {
		f[back] = effects_frame(e, back)[n];
		changes += back && f[back] != f[back - 1];
	}
	if (changes < FLICKER_CHANGES)
		return CYCLES;
	for (cycle = 2; cycle <= 4; cycle++) {
		for (back = 0; back + cycle < RING && f[back] == f[back + cycle]; back++)
			;
		if (back + cycle == RING)
			return CYCLE_2 + cycle - 2;
	}
	for (other = 1; f[other] == f[0]; other++)
		;
	for (back = other + 1; back < RING; back++)
		two = two && (f[back] == f[0] || f[back] == f[other]);
	return two && changes >= BROKEN_CHANGES ? CYCLE_BROKEN : CYCLES;
}

/* Marks the pixels that flicker and counts them. `mask` is the one of the frame before: a pixel that
 * did not change now keeps its mark while it still changes enough. */
static unsigned effects_flicker(const struct effects *e, uint8_t *mask)
{
	const uint32_t *f0 = effects_frame(e, 0), *f1 = effects_frame(e, 1);
	unsigned n, count = 0, size = e->w * e->h;

	if (e->valid < RING) {
		memset(mask, 0, size);
		return 0;
	}
	for (n = 0; n < size; n++) {
		if (f0[n] == f1[n] && !mask[n])
			continue;
		mask[n] = effects_cycle(e, n) < CYCLES &&
			  (f0[n] == f1[n] || !effects_motion(e, 1, n % e->w, n / e->w));
		count += mask[n];
	}
	return count;
}

/* The effects that a core could have, made here from the pictures as drawn, to know what they would give
 * before any is written: half of the last picture and half of the one before, in every pixel, or only
 * where the pixel is back to what it was two frames ago (`picked`), which leaves alone most of what
 * moves. */
static inline void effects_mix(const struct effects *e, bool picked, uint32_t *to)
{
	const uint32_t *f0 = effects_frame(e, 0), *f1 = effects_frame(e, 1), *f2 = effects_frame(e, 2);
	unsigned n, size = e->w * e->h;

	for (n = 0; n < size; n++) {
		bool mixed = picked ? e->valid >= 3 && f0[n] == f2[n] : e->valid >= 2;

		to[n] = mixed ? (f0[n] & f1[n]) + ((f0[n] ^ f1[n]) >> 1 & 0x7f7f7f) : f0[n];
	}
}

/* The last frame: as drawn, with its mask and count of flicker, and as shown with its count. Returns
 * the pixels of the trail. */
static unsigned comparison_add(struct comparison *c, const struct effects *raw, const uint8_t *mask,
			       unsigned flicker, const struct effects *after, unsigned flicker_after)
{
	const uint32_t *r0 = effects_frame(raw, 0), *r1 = effects_frame(raw, 1);
	const uint32_t *a0 = effects_frame(after, 0), *a1 = effects_frame(after, 1);
	unsigned n, size = raw->w * raw->h, trail = 0;

	c->last_left = 0;
	if (after->w != raw->w || after->h != raw->h)
		return 0;
	c->frames++;
	c->flicker_frames += flicker >= ALT_SPRITE;
	c->after_frames += flicker_after >= ALT_SPRITE;
	c->flicker_px += flicker;
	c->after_px += flicker_after;
	for (n = 0; flicker && n < size; n++) {
		if (mask[n]) {
			int cycle = effects_cycle(raw, n);
			unsigned jump = effects_difference(a0[n], a1[n]);

			c->flicker[cycle] += effects_difference(r0[n], r1[n]);
			c->left[cycle] += jump;
			c->last_left += jump;
		}
	}
	if (flicker >= ALT_SMALL)
		return 0;
	for (n = 0; n < size; n++) {
		if (r0[n] == a0[n])
			continue;
		trail++;
		c->trail_jump += effects_difference(r0[n], a0[n]);
		c->late_px += raw->valid >= 2 && r0[n] == r1[n];
	}
	c->calm_frames++;
	c->calm_px += size;
	c->trail_px += trail;
	c->trail_frames += trail >= size / 20;
	return trail;
}

static inline void comparison_write(FILE *f, const struct comparison *c)
{
	static const char *const cycles[] = { "2", "3", "4", "broken" };
	int n;

	fputs("{", f);
#define N(name) fprintf(f, "\"" #name "\": %lu, ", (unsigned long)c->name);
	N(frames) N(flicker_frames) N(after_frames) N(flicker_px) N(after_px) N(calm_frames) N(calm_px)
	N(trail_px) N(trail_jump) N(late_px) N(trail_frames)
#undef N
	for (n = 0; n < CYCLES; n++)
		fprintf(f, "\"flicker_%s\": %lu, \"left_%s\": %lu%s", cycles[n], (unsigned long)c->flicker[n],
			cycles[n], (unsigned long)c->left[n], n + 1 < CYCLES ? ", " : "}");
}

#endif
