/* The counters of effects.h on pictures made here, whose result is known. With a folder as the
 * argument, it also writes there two small Super Nintendo programs made here, for the host:
 * wide.sfc (background mode 5, 512 columns) and pseudo.sfc (one half of the columns from each
 * screen, the "pseudo 512"). Run by tests/effects/run_tests.sh. */
#include <stdio.h>

#include "effects.h"
#include "compare.h"

#define W 320
#define H 224
#define FRAMES 60
#define WHITE 0xffffffu
#define GREY 0x808080u
#define BLUE 0x2040a0u

static struct effects e;
static struct counts c;
static uint32_t frame[MAX_PIXELS];
static int failures;

static void check(bool ok, const char *what)
{
	printf("%s %s\n", ok ? "ok  " : "FAIL", what);
	failures += !ok;
}

static void restart(void)
{
	memset(&e, 0, sizeof(e));
	memset(&c, 0, sizeof(c));
}

/* A picture with no pattern of two colours; `x` moves it */
static uint32_t scenery(int x, int y)
{
	uint32_t n = (uint32_t)(x / 5 * 7919 + y / 3 * 104729);

	n ^= n >> 7;
	return (n * 2654435761u >> 8 & 0xf0f0f0) | 0x050505;
}

static void draw_scenery(int left, int top)
{
	int x, y;

	for (y = 0; y < H; y++)
		for (x = 0; x < W; x++)
			frame[y * W + x] = scenery(x + left, y + top);
}

static void box(int left, int top, int w, int h, uint32_t color)
{
	int x, y;

	for (y = top; y < top + h; y++)
		for (x = left; x < left + w; x++)
			frame[y * W + x] = color;
}

static void add(bool runs)
{
	effects_add(&e, frame, W, H, runs, &c);
}

static void test_alternation(void)
{
	unsigned n, settled = FRAMES - (ALT_FRAMES + 1);

	restart();
	draw_scenery(0, 0);
	for (n = 0; n < FRAMES; n++)
		add(false);
	check(!c.raw_alt_px && !c.alt_px && !c.pair_px && c.still == FRAMES - 1,
	      "a still picture does not alternate");

	for (int step = 1; step <= 8; step++) {
		char what[80];

		restart();
		for (n = 0; n < FRAMES; n++) {
			draw_scenery(n * step, n * (step / 2));
			add(false);
		}
		snprintf(what, sizeof(what), "a picture that scrolls %d pixels a frame does not alternate", step);
		check(!c.alt_px && !c.pair_px && c.moved_px, what);
	}

	/* stripes that scroll do go A B A B on every pixel: it is motion */
	restart();
	for (n = 0; n < FRAMES; n++) {
		for (unsigned i = 0; i < W * H; i++)
			frame[i] = (i % W + n) & 1 ? WHITE : BLUE;
		add(false);
	}
	check(!c.alt_px && c.motion_px > (uint64_t)settled * W * H * 9 / 10,
	      "stripes that scroll one pixel a frame are motion");

	/* tiles of 3 pixels at one pixel and a half a frame: 1, 2, 1, 2 */
	restart();
	for (n = 0; n < FRAMES; n++) {
		for (unsigned i = 0; i < W * H; i++)
			frame[i] = (i % W + n * 3 / 2) % 3 ? BLUE : WHITE;
		add(false);
	}
	check(!c.alt_px && c.motion_px, "tiles that scroll one pixel and a half a frame are motion");

	restart();
	for (n = 0; n < FRAMES; n++) {
		draw_scenery(0, n & 1 ? 2 : 0);
		add(false);
	}
	check(c.alt_px < c.motion_px / 100, "a screen that shakes is motion");

	restart();
	for (n = 0; n < FRAMES; n++) {
		draw_scenery(0, 0);
		if (n & 1)
			box(100, 80, 16, 16, WHITE);
		add(false);
	}
	printf("     %lu alternating pixels, %u expected\n", (unsigned long)c.alt_px, 256 * settled);
	check(c.alt_px == 256 * settled, "a 16x16 sprite, one frame yes, one no: every pixel, every frame");
	check(c.alt_frames_sprite == settled && !c.alt_frames_flash, "and every frame of it has a sprite that alternates");
	check(!c.moved_px || c.moved_px == 256 * (ALT_FRAMES), "and nothing else moved");

	restart();
	for (n = 0; n < FRAMES; n++) {
		box(0, 0, W, H, BLUE);
		if (n & 1)
			box(100, 80, 16, 16, WHITE);
		add(false);
	}
	check(c.alt_px == 256 * settled && !c.motion_px, "and over a plain background too");

	restart();
	for (n = 0; n < FRAMES; n++) {
		draw_scenery(n, 0);
		if (n & 1)
			box(100, 80, 16, 16, WHITE);
		add(false);
	}
	printf("     %lu alternating pixels, %u drawn\n", (unsigned long)c.alt_px, 256 * settled);
	check(c.alt_px && c.alt_px < 256 * settled,
	      "a sprite that blinks over a picture that scrolls is counted in part (limit)");

	restart();
	for (n = 0; n < FRAMES; n++) {
		draw_scenery(0, 0);
		box(20 + n * 2, 80, 16, 16, WHITE);
		add(false);
	}
	check(!c.alt_px, "a sprite that walks does not alternate");

	restart();
	for (n = 0; n < FRAMES; n++) {
		draw_scenery(0, 0);
		if (n / 8 & 1)
			box(100, 80, 16, 16, WHITE);
		add(false);
	}
	check(!c.alt_px && !c.pair_px, "a cursor that blinks every 8 frames does not alternate");

	restart();
	for (n = 0; n < FRAMES; n++) {
		draw_scenery(0, 0);
		if (n % 12 == 0)
			box(0, 0, W, H, WHITE);
		add(false);
	}
	check(c.raw_alt_px && !c.alt_px, "a flash of one frame is A B A once: not alternation");

	restart();
	for (n = 0; n < FRAMES; n++) {
		box(0, 0, W, H, n & 1 ? WHITE : BLUE);
		add(false);
	}
	check(c.alt_frames_flash == settled, "the whole screen in turns is a flash");

	restart();
	for (n = 0; n < FRAMES; n++) {
		draw_scenery(0, 0);
		if (n / 2 & 1)
			box(100, 80, 16, 16, WHITE);
		add(false);
	}
	check(!c.alt_px && c.pair_px == 256 * (FRAMES - (4 + PAIR_FRAMES - 1)),
	      "two frames yes, two no: pairs, and not alternation");
}

static uint64_t runs_of(int kind, unsigned length)
{
	return c.runs[kind][CONTRAST_LOW][length] + c.runs[kind][CONTRAST_HIGH][length];
}

static uint64_t all_runs(unsigned from)
{
	uint64_t sum = 0;

	for (int kind = 0; kind < KINDS; kind++)
		for (unsigned n = from; n <= MAX_RUN; n++)
			sum += runs_of(kind, n);
	return sum;
}

static void test_runs(void)
{
	static const char *const letter_m[] = { "1000001", "1100011", "1010101", "1001001", "1000001" };
	int x, y, n;

	restart();
	draw_scenery(0, 0);
	add(true);
	check(!all_runs(3), "a picture with no pattern has no run");

	restart();
	box(0, 0, W, H, BLUE);
	for (y = 40; y < 60; y++)
		for (x = 50; x < 70; x++)
			if ((x + y) & 1)
				frame[y * W + x] = WHITE;
	add(true);
	/* 20 columns, and the plain pixel next to the first or to the last one makes one more */
	check(runs_of(KIND_CHECKER, 21) == 20 && all_runs(3) == 20, "a chequered box of 20x20: 20 runs of 21");

	restart();
	box(0, 0, W, H, BLUE);
	for (y = 40; y < 60; y++)
		for (x = 50; x < 70; x += 2)
			frame[y * W + x] = GREY;
	add(true);
	check(runs_of(KIND_COLUMNS, 21) == 20 && all_runs(3) == 20, "columns, one yes, one no: 20 runs of 21");
	check(c.runs[KIND_COLUMNS][CONTRAST_HIGH][21] == 20, "white on blue is high contrast");

	restart();
	box(0, 0, W, H, 0x404040);
	for (x = 50; x < 59; x += 2)
		frame[40 * W + x] = 0x505050;
	add(true);
	check(c.runs[KIND_ALONE][CONTRAST_LOW][11] == 1 && all_runs(3) == 1, "one line of close colours: alone, low contrast");

	restart();
	box(0, 0, W, H, BLUE);
	box(100, 40, 1, 20, WHITE);
	add(true);
	check(runs_of(KIND_COLUMNS, 3) == 20 && !all_runs(4), "a line of one pixel is a run of 3");

	restart();
	box(0, 0, W, H, BLUE);
	for (n = 0; n < 4; n++)
		for (y = 0; y < 5; y++)
			for (x = 0; x < 7; x++)
				if (letter_m[y][x] == '1')
					frame[(40 + y) * W + 60 + n * 8 + x] = WHITE;
	add(true);
	/* 1010101 0 1010101 0 ...: four letters of 7 columns with one column between them */
	check(runs_of(KIND_ALONE, 33) + runs_of(KIND_COLUMNS, 33) == 1,
	      "letters M of 7 columns side by side join in one long run");

	/* the letter alone: its lines are not a chequered area, though they touch it here and there */
	check(!runs_of(KIND_CHECKER, 5) && !runs_of(KIND_CHECKER, 7) && !runs_of(KIND_CHECKER, 9) &&
	      !runs_of(KIND_CHECKER, 33), "and letters M are not taken for a chequered area");

	restart();
	box(0, 0, W, H, BLUE);
	for (x = 0; x < W; x += 2)
		box(x, 40, 1, 20, WHITE);
	add(true);
	check(runs_of(KIND_COLUMNS, MAX_RUN) == 20, "a run of the whole line goes to the last bar");

	/* white, blue, white, grey: two runs that share a pixel keep their own length */
	restart();
	box(0, 0, W, H, BLUE);
	for (x = 0; x < 9; x++)
		frame[40 * W + 100 + x] = (uint32_t[]){ WHITE, 1, WHITE, 1, WHITE, 2, WHITE, 2, WHITE }[x];
	add(true);
	check(runs_of(KIND_ALONE, 5) == 2 && all_runs(4) == 2, "two runs that share a pixel: 5 and 5");

	restart();
	draw_scenery(0, 0);
	for (y = 40; y < 60; y++)
		for (x = 50; x < 90; x += 2)
			frame[y * W + x] = 0;
	add(true);
	for (n = 7, x = 0; n <= MAX_RUN; n++)
		x += c.mesh[n];
	check(x == 20 && c.mesh[39] == 20, "one colour in every other pixel of a picture: 20 lines of 39");
}

static void test_wide(void)
{
	unsigned n;

	restart();
	for (n = 0; n < 512 * H; n++)
		frame[n] = scenery(n % 512 / 2, n / 512);
	effects_add(&e, frame, 512, H, false, &c);
	check(c.wide == 1 && !c.wide_detail, "512 columns that are 256 twice: wide, no detail");
	for (n = 0; n < 512 * H; n++)
		frame[n] = n & 1 ? WHITE : BLUE;
	effects_add(&e, frame, 512, H, false, &c);
	check(c.wide == 2 && c.wide_detail == 1, "512 columns of their own: wide with detail");
	draw_scenery(0, 0);
	add(false);
	check(c.wide == 2 && c.frames == 3, "320 columns are not wide");
}

enum { MIX, FADE, EVERY, PICKED };	/* the two last: effects_mix */

static int skip;		/* one frame of so many is drawn and not shown */

static uint32_t mix(uint32_t a, uint32_t b) { return (a & b) + ((a ^ b) >> 1 & 0x7f7f7f); }

/* A box that is there `on` frames of every `cycle`, or walks (cycle 0), and the same pictures with
 * the frame before mixed in, or with a slow fade to dark */
static struct comparison compare_box(int cycle, int on, int kind)
{
	static struct effects raw, after;
	static uint32_t before[MAX_PIXELS], drawn[MAX_PIXELS];
	static uint8_t mask[MAX_PIXELS], mask_after[MAX_PIXELS];
	struct comparison result;
	int n, i, shown = 0;

	memset(&raw, 0, sizeof(raw));
	memset(&after, 0, sizeof(after));
	memset(&result, 0, sizeof(result));
	memset(mask, 0, sizeof(mask));
	memset(mask_after, 0, sizeof(mask_after));
	for (n = 0; shown < FRAMES; n++) {
		unsigned flicker;

		draw_scenery(0, 0);
		if (!cycle || n % cycle < on)
			box(cycle ? 100 : 20 + n * 2, 80, 16, 16, WHITE);
		memcpy(drawn, frame, sizeof(drawn));
		if (skip && n % skip == skip - 1) {
			memcpy(before, drawn, sizeof(before));
			continue;
		}
		shown++;
		effects_add(&raw, drawn, W, H, false, &c);
		if (kind >= EVERY)
			effects_mix(&raw, kind == PICKED, frame);
		for (i = 0; i < W * H && n && kind < EVERY; i++) {
			int shift;

			if (kind == MIX) {
				frame[i] = mix(drawn[i], before[i]);
				continue;
			}
			for (frame[i] = 0, shift = 0; shift < 24; shift += 8) {
				uint32_t now = drawn[i] >> shift & 255, old = (before[i] >> shift & 255) * 4 / 5;

				frame[i] |= (now > old ? now : old) << shift;
			}
		}
		memcpy(before, kind != FADE ? drawn : frame, sizeof(before));
		effects_add(&after, frame, W, H, false, &c);
		flicker = effects_flicker(&raw, mask);
		comparison_add(&result, &raw, mask, flicker, &after, effects_flicker(&after, mask_after));
	}
	return result;
}

static unsigned left(const struct comparison *r, int cycle)
{
	return r->flicker[cycle] ? 100 * r->left[cycle] / r->flicker[cycle] : 0;
}

static void test_compare(void)
{
	struct comparison r = compare_box(2, 1, MIX);

	check(r.flicker_frames == FRAMES - 8 && r.flicker[CYCLE_2] && !r.left[CYCLE_2] && !r.after_frames,
	      "one frame yes, one no: half of each frame leaves no flicker");
	check(!r.flicker[CYCLE_3] && !r.flicker[CYCLE_4] && !r.flicker[CYCLE_BROKEN], "and it is a cycle of 2");
	r = compare_box(3, 1, MIX);
	printf("     cycle of 3: %u%% of the flicker is left\n", left(&r, CYCLE_3));
	check(r.flicker[CYCLE_3] && !r.flicker[CYCLE_2] && left(&r, CYCLE_3) > 30 && left(&r, CYCLE_3) < 70 &&
	      r.after_frames, "one frame of three: half of each frame leaves about half of it");
	r = compare_box(4, 2, MIX);
	printf("     cycle of 4: %u%% of the flicker is left\n", left(&r, CYCLE_4));
	check(r.flicker[CYCLE_4] && !r.flicker[CYCLE_2] && left(&r, CYCLE_4) > 30, "two frames yes, two no: some is left");
	r = compare_box(2, 1, FADE);
	printf("     slow fade: %u%% of the flicker is left\n", left(&r, CYCLE_2));
	check(left(&r, CYCLE_2) > 5 && left(&r, CYCLE_2) < 40 && r.after_frames, "a slow fade leaves a part of it");

	skip = 5;
	r = compare_box(2, 1, MIX);
	printf("     %lu of %d frames flicker\n", (unsigned long)r.flicker_frames, FRAMES);
	/* one frame later than the others when the ninth is the same as the eighth */
	check(r.flicker[CYCLE_BROKEN] && !r.left[CYCLE_BROKEN] && !r.left[CYCLE_2] && r.flicker_frames >= FRAMES - 9,
	      "one frame yes, one no with every fifth missing: seen, and half of each frame joins it");
	skip = 0;
	r = compare_box(0, 0, MIX);
	check(!r.flicker_frames && r.calm_frames == FRAMES, "a box that walks does not flicker");
	/* 2 columns that it leaves and 2 that it takes, 16 lines; the first frame has none before it */
	check(r.trail_px == 64 * (FRAMES - 1) && !r.late_px, "and the mix changes only the edges that moved, for one frame");
	r = compare_box(0, 0, EVERY);
	check(r.trail_px == 64 * (FRAMES - 1) && !r.late_px, "the mix made by effects_mix does the same");
	r = compare_box(2, 1, EVERY);
	check(r.flicker[CYCLE_2] && !r.left[CYCLE_2] && !r.after_frames, "and joins one frame yes, one no");
	r = compare_box(2, 1, PICKED);
	check(r.flicker[CYCLE_2] && !r.left[CYCLE_2] && !r.after_frames, "so does the one of chosen pixels");
	r = compare_box(4, 2, PICKED);
	check(left(&r, CYCLE_4) == 100, "which does nothing to two frames yes, two no");
	r = compare_box(0, 0, PICKED);
	check(!r.trail_px, "nor to a box that walks");
	r = compare_box(0, 0, FADE);
	check(r.late_px > 0, "a slow fade stays for more than one frame");
}

/* A program that shows two plain backgrounds, red and blue, and stops */
static void write_sfc(const char *folder, const char *name, unsigned char mode, unsigned char setini)
{
	static unsigned char rom[0x8000];
	unsigned at = 0, n, sum = 0;
	char path[4096];
	FILE *f;
#define PUT(value, reg) do { \
		const unsigned char code[] = { 0xa9, (value) & 255, 0x8d, (reg) & 255, (reg) >> 8 }; \
		memcpy(rom + at, code, 5); at += 5; } while (0)
/* 256 words of one value, by X */
#define FILL(low, high) do { \
		const unsigned char code[] = { 0xa2, 0, 0xa9, low, 0x8d, 0x18, 0x21, 0xa9, high, \
			0x8d, 0x19, 0x21, 0xca, 0xd0, 0xf3 }; \
		memcpy(rom + at, code, sizeof(code)); at += sizeof(code); } while (0)

	memset(rom, 0, sizeof(rom));
	rom[at++] = 0x78;			/* SEI */
	PUT(0x8f, 0x2100);			/* screen off */
	PUT(0x80, 0x2115);
	PUT(0, 0x2116); PUT(0, 0x2117);		/* tiles 0 to 15: every pixel of colour 1 */
	for (n = 0; n < 16; n++) {
		unsigned i;

		for (i = 0; i < 8; i++) { PUT(0xff, 0x2118); PUT(0, 0x2119); }
		for (i = 0; i < 8; i++) { PUT(0, 0x2118); PUT(0, 0x2119); }
	}
	PUT(0, 0x2116); PUT(0x10, 0x2117);	/* map of the background 1: palette 1 */
	for (n = 0; n < 4; n++)
		FILL(0, 0x04);
	PUT(0, 0x2116); PUT(0x18, 0x2117);	/* and of the background 2: palette 0 */
	for (n = 0; n < 4; n++)
		FILL(0, 0);
	PUT(1, 0x2121); PUT(0x1f, 0x2122); PUT(0, 0x2122);	/* red */
	PUT(17, 0x2121); PUT(0, 0x2122); PUT(0x7c, 0x2122);	/* blue */
	PUT(mode, 0x2105);
	PUT(0x10, 0x2107); PUT(0x18, 0x2108);
	PUT(0, 0x210b);
	PUT(2, 0x212c);				/* main screen: the red one */
	PUT(3, 0x212d);				/* sub screen: the blue one over it */
	PUT(0, 0x2130); PUT(0, 0x2131);
	PUT(setini, 0x2133);
	PUT(0x0f, 0x2100);			/* screen on */
	rom[at++] = 0x80;			/* BRA to itself */
	rom[at++] = 0xfe;
	memcpy(rom + 0x7fc0, "LUME TEST            ", 21);
	rom[0x7fd5] = 0x20;
	rom[0x7fd7] = 5;
	rom[0x7fd9] = 1;
	rom[0x7ffd] = 0x80;			/* starts at 8000 */
	rom[0x7fdc] = rom[0x7fdd] = 0xff;
	for (n = 0; n < sizeof(rom); n++)
		sum += rom[n];
	rom[0x7fde] = sum;
	rom[0x7fdf] = sum >> 8;
	rom[0x7fdc] = ~rom[0x7fde];
	rom[0x7fdd] = ~rom[0x7fdf];
	snprintf(path, sizeof(path), "%s/%s", folder, name);
	f = fopen(path, "wb");
	if (!f || fwrite(rom, sizeof(rom), 1, f) != 1 || fclose(f)) {
		perror(path);
		exit(2);
	}
}

int main(int argc, char **argv)
{
	test_alternation();
	test_runs();
	test_wide();
	test_compare();
	if (argc > 1) {
		write_sfc(argv[1], "wide.sfc", 5, 0);
		write_sfc(argv[1], "pseudo.sfc", 1, 8);
	}
	printf("%d failures\n", failures);
	return failures != 0;
}
