/* The sprites the NES games draw by turns (lume_sprites.h of the FCEUmm patch), on lists of sprites
 * made here: what is put together, and above all what is not. Built by run_nes_sprites.sh, with the
 * header of the patched core in the include path. */
#include <stdint.h>
#include <stdio.h>
#include <stdlib.h>
#include <string.h>

/* What ppu.c has where it includes the header */
typedef uint8_t uint8;
typedef uint32_t uint32;
typedef struct { uint8 y, no, atr, x; } SPR;
#define V_FLIP 0x80
#define H_FLIP 0x40
#define SP_BACK 0x20
static uint8 PPU[4], PALRAM[0x20], SPRAM[0x100], vram[0x2000];
static int scanline, maxsprites = 8, rendis, MMC5Hack, geniestage;
#define Sprite16 (PPU[0] & 0x20)
#define VRAMADR(V) (&vram[V])
#define MMC5SPRVRAMADR(V) (&vram[V])
#include "lume_sprites.h"

#define BACK (0x80 | 0x40 | 0x0f)	/* the background: transparent there */
static uint8 shown[240][256], other[240][256];
static int failures;

static void check(int ok, const char *what)
{
	printf("%s %s\n", ok ? "ok  " : "FAIL", what);
	failures += !ok;
}

static void clear(void) { memset(SPRAM, 0xff, sizeof(SPRAM)); }

static void sprite(int n, int x, int y, int no, int atr)
{
	SPR *s = (SPR *)SPRAM + n;

	s->x = x; s->y = y; s->no = no; s->atr = atr;
}

/* A frame, in the order of DoLine() */
static void frame(void)
{
	uint8 line[256 + 8];
	int drawn = 0;

	lume_begin_frame();
	for (scanline = 0; scanline < 240; scanline++) {
		uint8 *to = shown[scanline];
		int n, count = 0;

		memset(to, BACK, 256);
		lume_second_half(to);
		for (n = 0; n < 256 && drawn; n++)
			if (!(line[n] & 0x80))
				to[n] = 0x80 | line[n];
		for (n = 0; n < 64 && count < maxsprites; n++)
			if ((uint32)(scanline - ((SPR *)SPRAM)[n].y) < 8)
				lume_index[count++] = n;
		lume_fetch_line(count);
		memset(line, 0x80, sizeof(line));
		for (n = 0; n < count; n++)
			lume_draw(line, (SPR *)SPRAM + lume_index[n]);
		drawn = count > 0;
		lume_add_more(line, &drawn);
	}
	for (scanline = 0; scanline < 240; scanline++)
		memcpy(other[scanline], lume_mixed[scanline] ? lume_mix + scanline * 256 : shown[scanline], 256);
}

enum { NONE, HALF, WHOLE };
/* The sprite of the colors `atr` at x, y (the line after its y is the first one with it) */
static int seen(int x, int y, int atr)
{
	int color = 0x80 | PALRAM[0x10 + atr * 4 + 3];

	return (shown[y + 1][x] == color) + (other[y + 1][x] == color);
}

static int mixed(void)
{
	int n, count = 0;

	for (n = 0; n < 240; n++)
		count += lume_mixed[n];
	return count;
}

int main(void)
{
	int t, n, ok;

	memset(vram + 16, 0xff, 16 * 200);	/* tile 0 is empty, the others are full */
	for (n = 0; n < 16; n++)
		PALRAM[0x10 + n] = n + 1;
	PPU[1] = 0x1e;
	lume_steady_sprites = 1;

	/* One frame yes, one no, moving two pixels a frame */
	for (t = 0, ok = 1; t < 34; t++) {
		clear();
		sprite(5, 100, 50, 1, 1);
		if (t % 2 == 0)
			sprite(0, 20 + 2 * t, 50, 2, 0);
		frame();
		if (t >= 6)
			ok &= seen(20 + 2 * t, 50, 0) == HALF && seen(27 + 2 * t, 50, 0) == HALF &&
			      seen(19 + 2 * t, 50, 0) == NONE && seen(28 + 2 * t, 50, 0) == NONE &&
			      seen(100, 50, 1) == WHOLE;
	}
	check(ok, "a sprite of every other frame is see-through in all of them, where it moves to, with no trail");
	clear();
	for (t = 0; t < 2; t++)
		frame();
	check(!mixed() && seen(98, 50, 0) == NONE, "and is gone two frames after the last one");

	/* Two sprites of other colors take turns in the same place */
	for (t = 0, ok = 1; t < 20; t++) {
		clear();
		sprite(t % 2, 40, 60, 2, t % 2);
		frame();
		if (t >= 6)
			ok &= seen(40, 60, 0) == HALF && seen(40, 60, 1) == HALF;
	}
	check(ok, "two colors by turns are half of each");

	/* What only moves, changes its tile or blinks slowly is as it was */
	for (n = 0; n <= 20; n++) {
		clear();
		for (t = 0; t < LUME_FRAMES; t++)
			frame();
		for (t = 0, ok = 1; t < 12; t++) {
			clear();
			sprite(0, 10 + n * t, 70, 3, 0);
			sprite(1, 100, 100, 4 + t % 2, 1);
			sprite(2, 150, 100, 5, 1 | (t % 2 ? H_FLIP : 0));
			if (t % 4 < 2)
				sprite(3, 180, 100, 6, 2);
			if (t % 8 == 0)
				sprite(4, 210, 100, 6, 2);
			frame();
			ok &= !mixed() && seen(10 + n * t, 70, 0) == WHOLE;
		}
		if (!ok)
			printf("     at %d pixels a frame\n", n);
		failures += !ok;
	}
	check(ok, "a sprite that moves, one that changes and a slower blink are untouched");

	/* Twelve in a line, rotated by the game */
	for (t = 0, ok = 1; t < 30; t++) {
		clear();
		for (n = 0; n < 12; n++)
			sprite((n + t * 5) % 12, 10 + 20 * n, 80, 1 + n, 0);
		frame();
		for (n = 0; n < 12 && t >= 4; n++)
			ok &= seen(10 + 20 * n, 80, 0) == WHOLE;
		ok &= !mixed();
	}
	check(ok, "twelve sprites in a line, rotated, are all there");

	/* Hidden on purpose behind eight empty ones, while it goes down into them */
	for (t = 0, ok = 1; t < 34; t++) {
		clear();
		for (n = 0; n < 8; n++)
			sprite(n, 60, 120 + 8, 0, 0);
		sprite(9, 60, 100 + t, 7, 0);
		frame();
		for (n = 0; n < 8; n++)
			ok &= seen(60, 128 + n, 0) == NONE;
	}
	check(ok, "a sprite hidden by the limit stays hidden");

	/* More than 64: the game draws half of them in each frame */
	for (t = 0, ok = 1; t < 30; t++) {
		clear();
		for (n = 0; n < 40; n++)
			sprite(n, 8 + 24 * (n % 8) + 12 * (t % 2), 10 + 20 * (n / 8), 1 + n, t % 2);
		frame();
		if (t >= 6)
			for (n = 0; n < 40; n++)
				ok &= seen(8 + 24 * (n % 8), 10 + 20 * (n / 8), 0) == WHOLE &&
				      seen(20 + 24 * (n % 8), 10 + 20 * (n / 8), 1) == WHOLE;
	}
	check(ok, "eighty sprites that take turns for the lack of room are all whole");

	/* Off */
	lume_steady_sprites = 0;
	for (t = 0, ok = 1; t < 12; t++) {
		clear();
		if (t % 2)
			sprite(0, 40, 60, 2, 0);
		frame();
		ok &= !mixed() && seen(40, 60, 0) == (t % 2 ? WHOLE : NONE);
	}
	check(ok, "with the option off the picture is the one of the console");
	return failures != 0;
}
