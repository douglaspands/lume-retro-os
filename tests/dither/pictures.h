/* The picture the tests draw: every kind of area the filter must join or leave alone, in 16 colours.
 * Used as it is by dither_test.c and turned into the tiles of a cartridge by core_test.c. */
#ifndef LUME_DITHER_PICTURES_H
#define LUME_DITHER_PICTURES_H

#include <stdint.h>
#include <string.h>

enum { BLACK, WHITE, SHADE1, SHADE2, SHADE3, SHADE4, RED, BLUE, GREEN, DARK, COLOURS = 16 };

/* Mega Drive colours, 0000BBB0GGG0RRR0 */
static const uint16_t md_palette[COLOURS] = {
	0x000, 0xEEE, 0x444, 0x666, 0x888, 0xAAA, 0x00E, 0xE00, 0x0E0, 0x222,
	0xE0E, 0x0EE, 0xEE0, 0x02E, 0x2E0, 0x6A2,
};

/* Letters with strokes of one pixel and one pixel between them, the worst case: MHIWNE */
static const uint8_t thin_font[6][8] = {
	{ 0xAA, 0xAA, 0xAA, 0xAA, 0xAA, 0xAA, 0xAA, 0x00 }, { 0xAA, 0xAA, 0xAA, 0xEA, 0xAA, 0xAA, 0xAA, 0x00 },
	{ 0xEA, 0x4A, 0x4A, 0x4A, 0x4A, 0x4A, 0xEA, 0x00 }, { 0xAA, 0xAA, 0xAA, 0xAA, 0xAA, 0xFE, 0x44, 0x00 },
	{ 0xAE, 0xAA, 0xAA, 0xAA, 0xAA, 0xAA, 0xEA, 0x00 }, { 0xEE, 0x8A, 0x8A, 0xCA, 0x8A, 0x8A, 0xEE, 0x00 },
};
/* Letters with strokes of two pixels: AHMNBE */
static const uint8_t normal_font[6][8] = {
	{ 0x38, 0x6C, 0xC6, 0xC6, 0xFE, 0xC6, 0xC6, 0x00 }, { 0xC6, 0xC6, 0xC6, 0xFE, 0xC6, 0xC6, 0xC6, 0x00 },
	{ 0xC6, 0xEE, 0xFE, 0xD6, 0xC6, 0xC6, 0xC6, 0x00 }, { 0xC6, 0xE6, 0xF6, 0xDE, 0xCE, 0xC6, 0xC6, 0x00 },
	{ 0xFC, 0xC6, 0xC6, 0xFC, 0xC6, 0xC6, 0xFC, 0x00 }, { 0xFE, 0xC0, 0xC0, 0xF8, 0xC0, 0xC0, 0xFE, 0x00 },
};

/* The areas, 24 lines each, from the top. JOINED: all of it changes; KEPT: none of it does. */
enum { AREA_CHECKER_HIGH, AREA_COLUMNS_LOW, AREA_COLUMNS_HIGH, AREA_THIN_TEXT, AREA_NORMAL_TEXT, AREA_GAUGE,
       AREA_GRADIENT, AREA_CHECKER_LOW, AREA_SHORT, AREAS };
#define AREA_LINES 24

static void put_text(uint8_t *p, int stride, int w, const uint8_t font[6][8], int ink, int paper)
{
	for (int y = 0; y < AREA_LINES; y++)
		for (int x = 0; x < w; x++)
			p[y * stride + x] = font[(x / 8 + y / 8) % 6][y % 8] & 0x80 >> x % 8 ? ink : paper;
}

/* w x h pixels, one colour number each; what is left under the areas is flat */
static void draw_areas(uint8_t *p, int w, int h)
{
	memset(p, DARK, w * h);
	for (int y = 0; y < AREAS * AREA_LINES && y < h; y++) {
		uint8_t *line = p + y * w;
		int row = y % AREA_LINES;

		for (int x = 0; x < w; x++) {
			switch (y / AREA_LINES) {
			case AREA_CHECKER_HIGH: line[x] = (x + y) & 1 ? WHITE : BLACK; break;
			case AREA_COLUMNS_LOW: line[x] = x & 1 ? SHADE1 : SHADE2; break;
			case AREA_COLUMNS_HIGH: line[x] = x & 1 ? BLUE : GREEN; break;
			/* bars of one pixel in a box, ending before the edges */
			case AREA_GAUGE:
				line[x] = row > 4 && row < 18 && x > 8 && x < w - 40 && x & 1 ? GREEN : BLACK;
				break;
			/* four shades, with a mesh between each two */
			case AREA_GRADIENT: {
				int step = x * 7 / w;

				line[x] = SHADE1 + step / 2 + (step & 1 && (x + y) & 1);
				break;
			}
			case AREA_CHECKER_LOW: line[x] = (x + y) & 1 ? SHADE3 : SHADE4; break;
			/* meshes six pixels wide */
			case AREA_SHORT: line[x] = x % 12 < 6 ? ((x + y) & 1 ? WHITE : RED) : BLUE; break;
			}
		}
	}
	for (int area = 0; area < AREAS && (area + 1) * AREA_LINES <= h; area++) {
		if (area == AREA_THIN_TEXT)
			put_text(p + area * AREA_LINES * w, w, w, thin_font, WHITE, BLACK);
		if (area == AREA_NORMAL_TEXT)
			put_text(p + area * AREA_LINES * w, w, w, normal_font, WHITE, BLUE);
	}
}

#endif
