/* lume_dither.h alone (game-integrity-effects 2.3): the areas it must join or leave alone, runs of every
 * length at every place, and random pictures against the slow reference. Built twice, for RGB565 and
 * for 15 bits (USE_15BPP_RENDERING).
 *
 *   dither_test               the checks
 *   dither_test bench         nanoseconds a picture, for the pictures below
 *   dither_test count K N     filters picture K N times and leaves: to count instructions
 *
 * Run by tests/dither/run_tests.sh. */
#include <stdio.h>
#include <time.h>

#include "lume_dither.h"
#include "pictures.h"
#include "reference.h"

#define W 320
#define H 224
#define PAPER 0x1082

static uint16_t in[720 * 576 + 1], before[720 * 576 + 1], expected[720 * 576];
static int failures;

static void check(bool ok, const char *what)
{
	printf("%s %s\n", ok ? "ok  " : "FAIL", what);
	failures += !ok;
}

/* Filters `in` and compares it with the reference. The input must stay as it was, and a picture where
 * nothing changes must come back itself. */
static bool agrees(unsigned stride, int w, int h, unsigned *changed)
{
	const uint16_t *out;
	unsigned n;

	memcpy(before, in, stride * h * sizeof(*in));
	memset(lume_dither_shown, 0xA5, sizeof(lume_dither_shown));	/* what an old picture leaves */
	n = reference(in, stride, w, h, expected, NULL);
	out = lume_dither(in, w, h, stride);
	if (changed)
		*changed = n;
	if (memcmp(before, in, stride * h * sizeof(*in)) || (out == in) != !n)
		return false;
	for (int y = 0; y < h; y++)
		if (memcmp(out + y * stride, expected + y * w, w * sizeof(*in)))
			return false;
	return true;
}

/* The same for both filters, one after the other. `touched` gets the pixels of the columns. */
static bool both_agree(unsigned stride, int w, int h, unsigned *touched)
{
	const uint16_t *out;
	unsigned n;

	if (!agrees(stride, w, h, NULL))
		return false;
	n = reference_columns(expected, in, stride, w, h);
	if (touched)
		*touched = n;
	out = lume_columns(lume_dither(in, w, h, stride), in, w, h, stride);
	if (memcmp(before, in, stride * h * sizeof(*in)))
		return false;
	for (int y = 0; y < h; y++)
		if (memcmp(out + y * stride, expected + y * w, w * sizeof(*in)))
			return false;
	return true;
}

static uint16_t rgb(int r, int g, int b)	/* 8 bits each */
{
	struct colour c = split(0);

	c.part[0] = r >> (8 - c.bits[0]);
	c.part[1] = g >> (8 - c.bits[1]);
	c.part[2] = b >> (8 - c.bits[2]);
	return join(c);
}

static uint16_t md_colour(unsigned c)
{
	return rgb((c >> 1 & 7) * 36, (c >> 5 & 7) * 36, (c >> 9 & 7) * 36);
}

static void draw(void)
{
	static uint8_t indexed[W * H];

	draw_areas(indexed, W, H);
	for (int i = 0; i < W * H; i++)
		in[i] = md_colour(md_palette[indexed[i]]);
}

static void areas(void)
{
	static const struct { const char *name; int joined; } area[AREAS] = {
		[AREA_CHECKER_HIGH] = { "checkerboard of black and white: half of the pattern stays", 3 },
		[AREA_COLUMNS_LOW] = { "columns of close colours: all of it joined", 1 },
		[AREA_COLUMNS_HIGH] = { "columns of strong colours: untouched", 0 },
		[AREA_THIN_TEXT] = { "letters with strokes of one pixel: untouched", 0 },
		[AREA_NORMAL_TEXT] = { "letters with strokes of two pixels: untouched", 0 },
		[AREA_GAUGE] = { "gauge of thin bars: untouched", 0 },
		[AREA_GRADIENT] = { "gradient: the meshes joined, the flat steps untouched", 2 },
		[AREA_CHECKER_LOW] = { "checkerboard of close colours: all of it joined", 1 },
		[AREA_SHORT] = { "meshes of six pixels: untouched", 0 },
	};
	const uint16_t *out;
	unsigned runs, changed;

	draw();
	check(agrees(W, W, H, NULL), "the picture is the one of the reference");
	out = lume_dither(in, W, H, W);
	for (int a = 0; a < AREAS; a++) {
		unsigned same = 0, mean = 0, bad = 0;

		for (int i = a * AREA_LINES * W; i < (a + 1) * AREA_LINES * W; i++) {
			int x = i % W, step = x * 7 / W;
			uint16_t other = x + 1 < W && in[i + 1] != in[i] ? in[i + 1] : in[i ? i - 1 : 1];

			same += out[i] == in[i];
			mean += out[i] == (area[a].joined == 3 ? average(in[i], average(in[i], other)) :
					   average(in[i], other));
			/* a step of the gradient may share its last pixel with the mesh */
			if (area[a].joined == 2 && step & 1 && (x + 1) * 7 / W == step && x && (x - 1) * 7 / W == step)
				bad += out[i] != average(in[i], other);
			else if (area[a].joined == 2 && !(step & 1) && (x + 1) * 7 / W == step &&
				 (!x || (x - 1) * 7 / W == step))
				bad += out[i] != in[i];
		}
		check(!bad && (area[a].joined == 2 || (area[a].joined ? mean : same) == AREA_LINES * W),
		      area[a].name);
	}
	/* the text and the gauge are a real trial: they have long runs */
	for (int a = AREA_COLUMNS_HIGH; a <= AREA_GAUGE; a++) {
		if (a == AREA_NORMAL_TEXT)
			continue;
		changed = reference(in + a * AREA_LINES * W, W, W, AREA_LINES, expected, &runs);
		check(runs >= 12 && !changed, "that area has runs of 7 pixels or more");
	}
}

/* One run of every length at every place of one line, first and last line included */
static void lengths(void)
{
	uint16_t a = rgb(255, 255, 255), b = 0, c = rgb(80, 80, 80), d = rgb(120, 120, 120);
	unsigned wrong = 0, changed, edges = 0;

	for (int w = 1; w <= 24; w++)
		for (int length = 1; length <= w; length++)
			for (int first = 0; first + length <= w; first++)
				for (int kind = 0; kind < 6; kind++) {
					int h = kind == 5 ? 1 : 3, line = kind % 3;
					bool mesh = kind < 3, low = kind == 3 || kind == 5;

					if (h == 1)
						line = 0;
					for (int i = 0; i < w * h; i++)
						in[i] = PAPER;
					for (int x = first; x < first + length; x++) {
						in[line * w + x] = x & 1 ? (low ? c : a) : (low ? d : b);
						if (mesh)
							in[(line ? line - 1 : 1) * w + x] = x & 1 ? b : a;
					}
					wrong += !agrees(w, w, h, &changed);
					if (length < 7 || (!mesh && !low))
						wrong += changed != 0;
					else
						wrong += changed != (unsigned)length * (mesh ? 2 : 1);
					edges += length == 7 && (!first || first + length == w) && changed;
				}
	printf("     %u wrong\n", wrong);
	check(!wrong && edges, "7 pixels change and 6 do not, at every place, both edges and the first and last line");
}

/* The opposite phase is asked of all of the run but its two ends */
static void phase(void)
{
	uint16_t a = rgb(255, 255, 255), b = 0;
	unsigned wrong = 0, changed;

	for (int side = 0; side < 3; side += 2)
		for (int broken = -1; broken < 20; broken++) {
			for (int i = 0; i < 3 * 20; i++)
				in[i] = PAPER;
			for (int x = 0; x < 20; x++) {
				in[20 + x] = x & 1 ? a : b;
				in[side * 20 + x] = x == broken ? PAPER : x & 1 ? b : a;
			}
			wrong += !agrees(20, 20, 3, &changed);
			/* the other line has two shorter runs then, which change by themselves */
			lume_dither(in, 20, 3, 20);
			wrong += (lume_dither_shown[20] == average(b, average(a, b))) !=
				 (broken <= 0 || broken == 19);
		}
	check(!wrong, "the opposite phase along the run but for its two ends");
}

static void two_runs(void)
{
	uint16_t a = rgb(80, 80, 80), b = rgb(120, 120, 120), c = rgb(104, 104, 104), d = 0;
	const uint16_t *out;

	for (int x = 0; x < 15; x++)	/* a b a b a b a, then the last a is the first of a c a c... */
		in[x] = x < 7 ? (x & 1 ? b : a) : (x & 1 ? c : a);
	check(agrees(15, 15, 1, NULL), "two runs that share a pixel");
	out = lume_dither(in, 15, 1, 15);
	check(out[6] == average(a, b) && out[7] == average(a, c), "the shared pixel takes the first colour");
	for (int x = 0; x < 15; x++)	/* the first one has strong colours: it stays */
		in[x] = x < 7 ? (x & 1 ? rgb(255, 255, 255) : d) : (x & 1 ? rgb(40, 40, 40) : d);
	check(agrees(15, 15, 1, NULL), "two runs, only the second changes");
	out = lume_dither(in, 15, 1, 15);
	check(out[5] == in[5] && out[6] == average(d, in[7]), "and takes the shared pixel");
}

/* The lighter steps of a gradient: every length and place, one pixel in 4 and in 8 */
static void sparse_runs(void)
{
	uint16_t a = rgb(80, 80, 80), b = rgb(120, 120, 120), white = rgb(255, 255, 255);
	unsigned wrong = 0, changed;

	for (int period = 4; period <= 8; period *= 2)
		for (int length = 5 * period - 2; length < 6 * period + 4; length++)
			for (int first = 0; first < 6; first++)
				for (int phase = 0; phase < period; phase++)
					for (int kind = 0; kind < 4; kind++) {
						int w = first + length + (phase & 1 ? 3 : 0);

						for (int i = 0; i < 3 * w; i++)
							in[i] = PAPER + i % w * 2;	/* no pattern */
						for (int x = 0; x < length; x++) {
							bool spot = (x + phase) % period == 0;

							in[w + first + x] = !spot ? a : kind == 3 ? white : b;
							if (kind == 1 || kind == 2)	/* a grille: the same above or below */
								in[(kind == 1 ? 0 : 2 * w) + first + x] = spot ? b : PAPER;
						}
						wrong += !agrees(w, w, 3, &changed);
						wrong += changed != (kind || length < 5 * period + 2 ? 0 : (unsigned)length);
					}
	printf("     %u wrong\n", wrong);
	check(!wrong, "one pixel in 4 and in 8, from 5 periods and 2 pixels, and no grille");
}

static unsigned next(void)	/* 16 random bits */
{
	static unsigned seed = 1;

	seed = seed * 1103515245 + 12345;
	return seed >> 16;
}

/* Every pair of a colour and black, and random pairs: the limit is the one of 8 bits per colour */
static void contrast(void)
{
	unsigned wrong = 0, joined = 0;

	for (int n = 0; n < 200000; n++) {
		uint16_t a = n, b = 0;

		if (n >= 65536) {
			a = next();
			b = next();
		}
#ifdef USE_15BPP_RENDERING
		a &= 0x7FFF;
		b &= 0x7FFF;
#endif
		wrong += lume_dither_close(a, b) != (difference(a, b) < 192);
		joined += lume_dither_close(a, b);
	}
	check(!wrong && joined > 1000, "close colours: the limit of 192, 8 bits per colour");
}

static void random_pictures(void)
{
	unsigned wrong = 0, changed, some = 0;

	for (int n = 0; n < 60000; n++) {
		uint16_t colours[4];
		int w = 1 + n % 41, h = 1 + n % 7, stride = w + n % 3, noise;

		for (int i = 0; i < 4; i++) {
			colours[i] = next();
#ifdef USE_15BPP_RENDERING
			colours[i] &= 0x7FFF;
#endif
		}
		noise = next() % 40;
		for (int i = 0; i < stride * h; i++)
			in[i] = colours[next() % 100 < (unsigned)noise ? next() % 4 :
					((i % stride) + (n & 1 ? i / stride : 0)) & 1];
		wrong += !agrees(stride, w, h, &changed);
		some += changed != 0;
	}
	printf("     %u of 60000 pictures change, %u wrong\n", some, wrong);
	check(!wrong && some > 10000 && some < 59000, "random pictures: the same as the reference");
}

/* --- the columns --- */

/* What is behind the water: a different colour in each block of 3 x 2 */
static uint16_t behind(int x, int y)
{
	unsigned n = (x / 3 * 7 + y / 2 * 13) % 5;

	return rgb(24 + n * 16, 40 + n * 8, 24);
}

/* A strip of water, `lines` lines high and `run` pixels wide, over that */
static void water(int w, int h, int left, int top, int run, int lines, bool mesh)
{
	for (int i = 0; i < w * h; i++)
		in[i] = behind(i % w, i / w);
	for (int y = top; y < top + lines; y++)
		for (int x = left; x < left + run; x++)
			if (!((x + (mesh ? y : 0)) & 1))
				in[y * w + x] = rgb(160, 200, 255);
}

static void columns(void)
{
	const uint16_t *out;
	unsigned touched, wrong = 0, outside = 0;

	water(64, 40, 10, 8, 40, 20, false);
	check(both_agree(64, 64, 40, &touched) && touched > 38 * 19, "water over a background: all of it");
	out = lume_columns(lume_dither(in, 64, 40, 64), in, 64, 40, 64);
	for (int i = 0; i < 64 * 40; i++)
		if (i % 64 < 9 || i % 64 > 50 || i / 64 < 8 || i / 64 > 27)
			outside += out[i] != in[i];
	check(!outside, "and nothing outside of it");
	check(out[20 * 64 + 20] == average(in[20 * 64 + 20], average(in[20 * 64 + 20],
	      average(in[20 * 64 + 19], in[20 * 64 + 21]))), "half of the pattern stays");
	water(64, 40, 10, 8, 40, 20, true);
	check(both_agree(64, 64, 40, &touched) && touched > 38 * 19, "a mesh over a background: all of it");
	for (int mesh = 0; mesh < 2; mesh++)
		for (int lines = 1; lines < 14; lines++)
			for (int run = 1; run < 13; run++) {
				water(40, 24, 9, 5, run, lines, mesh);
				wrong += !both_agree(40, 40, 24, &touched);
				if (lines < (mesh ? 4 : 10))
					wrong += touched != 0;
			}
	check(!wrong, "columns of 10 lines, meshes of 4; not less");
	water(64, 9, 0, 0, 64, 9, false);
	check(both_agree(64, 64, 9, &touched) && !touched, "a gauge, 9 lines high, over a background: untouched");
	for (int i = 0; i < 720 * 576; i++)
		in[i] = i & 1 ? behind(i % 720, i / 720) : 0x7FFF;
	check(both_agree(720, 720, 576, &touched) && touched > 718 * 570, "the largest picture");
}

static void random_columns(void)
{
	unsigned wrong = 0, touched, some = 0;

	for (int n = 0; n < 20000; n++) {
		int w = 5 + next() % 100, h = 1 + next() % 40, stride = w + n % 3, noise = next() % 12;

		for (int i = 0; i < stride * h; i++)
			in[i] = next() % 100 < (unsigned)noise ? rgb(next() & 255, next() & 255, next() & 255) :
				behind(i % stride, i / stride);
		for (int strips = next() % 4; strips; strips--) {
			int left = next() % w, top = next() % h, run = next() % 50, lines = next() % 30;
			bool mesh = next() & 1;
			uint16_t c = rgb(next() & 255, next() & 255, next() & 255);

			for (int y = top; y < top + lines && y < h; y++)
				for (int x = left; x < left + run && x < w; x++)
					if ((x + (mesh ? y : 0)) & 1 && next() % 100 >= (unsigned)noise)
						in[y * stride + x] = c;
		}
		wrong += !both_agree(stride, w, h, &touched);
		some += touched != 0;
	}
	printf("     %u of 20000 pictures change, %u wrong\n", some, wrong);
	check(!wrong && some > 4000 && some < 19000, "random water and meshes: the same as the reference");
}

/* --- the frame function --- */

static const char *option;
static int enabled = 3;
static bool knows_enable = true;

static bool environment(unsigned cmd, void *data)
{
	if (cmd == RETRO_ENVIRONMENT_GET_VARIABLE) {
		((struct retro_variable *)data)->value = option;
		return option != NULL;
	}
	if (cmd == RETRO_ENVIRONMENT_GET_AUDIO_VIDEO_ENABLE && knows_enable) {
		*(int *)data = enabled;
		return true;
	}
	return false;
}

static const void *got;
static bool right_size;

static void video(const void *data, unsigned w, unsigned h, size_t pitch)
{
	got = data;
	right_size = w == W && h == H && pitch == W * 2;
}

/* What reaches the video callback of the frontend for this frame */
static const void *given(const void *picture, bool tv)
{
	got = &got;
	lume_dither_show(video, environment, picture, W, H, W, tv);
	return right_size ? got : &got;
}

static void frames(void)
{
	draw();
	lume_dither_option(environment, "x");
	check(given(in, true) == lume_dither_shown, "on when nobody set the option");
	check(given(in, false) == in, "another system: the picture itself");
	check(!given(NULL, true), "a frame that was not drawn stays NULL");
	enabled = 2;
	check(given(in, true) == in, "video off (a replay): no work");
	knows_enable = false;
	check(given(in, true) == lume_dither_shown, "a frontend that does not say");
	knows_enable = true;
	enabled = 3;
	option = "disabled";
	lume_dither_option(environment, "x");
	check(given(in, true) == in, "off: the picture itself");
	option = "enabled";
	lume_dither_option(environment, "x");
	check(given(in, true) == lume_dither_shown, "on again");
	check(lume_dither(in, 720, 577, 720) == in && lume_dither(in, 0, 0, 0) == in && lume_dither(in, 9, 9, 8) == in,
	      "a size that does not fit: the picture itself");
	for (int i = 0; i < 720 * 576; i++)
		in[i] = (i + i / 720) & 1 ? 0 : 0x7FFF;
	check(agrees(720, 720, 576, NULL), "the largest picture");
}

/* --- cost --- */

/* The scan looks at one pixel in 5: the patterns that make it work the most */
static const char *const bench_names[] = {
	"flat", "smooth art (no two pixels alike)", "noise of 2 colours", "scene: art, 1/4 of it mesh",
	"scene: the areas of the test", "mesh, whole screen", "columns of close colours, whole screen",
	"strong columns, whole screen (nothing changes)", "strong runs of 6", "strong runs of 7",
	"close runs of 7", "mesh of runs of 7", "water over a background, whole screen",
};
#define PICTURES (sizeof(bench_names) / sizeof(*bench_names))

static void bench_picture(unsigned kind)
{
	uint16_t white = rgb(255, 255, 255), low = rgb(40, 40, 40);
	unsigned seed = 3;

	if (kind == 4) {
		draw();
		return;
	}
	for (int i = 0; i < W * H; i++) {
		int x = i % W, y = i / W, mesh = (x + y) & 1;
		uint16_t art = (uint16_t)(x * 2503 + y * 7919);

		seed = seed * 1103515245 + 12345;
		switch (kind) {
		case 0: in[i] = PAPER; break;
		case 1: in[i] = art; break;
		case 2: in[i] = seed >> 20 & 1 ? white : 0; break;
		case 3: in[i] = y > 84 && y < 196 && x > 80 && x < 240 && mesh ? 0 : art; break;
		case 5: in[i] = mesh ? white : 0; break;
		case 6: in[i] = x & 1 ? low : 0; break;
		case 7: in[i] = x & 1 ? white : 0; break;
		case 8: in[i] = x % 6 == 0 ? (x / 6 & 1 ? PAPER : 0x3333) : x & 1 ? white : 0; break;
		case 9: in[i] = x % 8 == 7 ? PAPER : x & 1 ? white : 0; break;
		case 10: in[i] = x % 8 == 7 ? white : x & 1 ? low : 0; break;
		case 11: in[i] = x % 8 == 7 ? PAPER : mesh ? white : 0; break;
		case 12: in[i] = x & 1 ? behind(x, y) : rgb(160, 200, 255); break;
		}
	}
}

static void bench(void)
{
	for (unsigned kind = 0; kind < PICTURES; kind++) {
		double best = 1e9;

		bench_picture(kind);
		for (int turn = 0; turn < 20; turn++) {
			struct timespec a, b;

			clock_gettime(CLOCK_MONOTONIC, &a);
			for (int n = 0; n < 50; n++) {
				lume_columns(lume_dither(in, W, H, W), in, W, H, W);
				__asm__ volatile("" ::: "memory");
			}
			clock_gettime(CLOCK_MONOTONIC, &b);
			double t = ((b.tv_sec - a.tv_sec) * 1e9 + (b.tv_nsec - a.tv_nsec)) / 50;
			best = t < best ? t : best;
		}
		printf("     %8.1f us  %s\n", best / 1000, bench_names[kind]);
	}
}

int main(int argc, char **argv)
{
	if (argc > 1 && !strcmp(argv[1], "bench")) {
		bench();
		return 0;
	}
	if (argc > 3 && !strcmp(argv[1], "count")) {
		unsigned kind = atoi(argv[2]);

		if (kind >= PICTURES)
			return 1;
		bench_picture(kind);
		for (int n = atoi(argv[3]); n; n--)
			lume_columns(lume_dither(in, W, H, W), in, W, H, W);
		return 0;
	}
	areas();
	lengths();
	phase();
	two_runs();
	sparse_runs();
	contrast();
	random_pictures();
	columns();
	random_columns();
	frames();
	printf("%d failures\n", failures);
	return failures != 0;
}
