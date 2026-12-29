/* The phosphor of the Atari 2600 (0001-lume-auto-phosphor.patch): with stella_phosphor at auto, a
 * cartridge marked in the property table has it from the first frame, and any other one has it only
 * while the picture alternates. And 0002-lume-hold-flicker.patch: an object drawn in one of three or
 * four frames is shown in all of them. And 0003-lume-run-ahead.patch: the TIA goes over the clocks in
 * which nothing happens at once, and picture, sound and state are the ones of upstream in every frame.
 * The cartridges are made here; no real game is used.
 *
 *   stella_test marked-rom                     writes the cartridge that run_tests.sh puts in the table
 *   stella_test run <upstream core> <core>     the checks
 *   stella_test time <core> auto|off|on moving|flashing|alternating     CPU time of a frame, in microseconds
 *
 * Every run of a core is a process of its own, so no run sees what another one left behind. */
#include <dlfcn.h>
#include <stdarg.h>
#include <stdint.h>
#include <stdio.h>
#include <stdlib.h>
#include <string.h>
#include <sys/mman.h>
#include <sys/wait.h>
#include <time.h>
#include <unistd.h>

#include "libretro.h"

#define CORE_FUNCTIONS(F) \
	F(void, set_environment, (retro_environment_t)) \
	F(void, set_video_refresh, (retro_video_refresh_t)) \
	F(void, set_audio_sample_batch, (retro_audio_sample_batch_t)) \
	F(void, set_input_poll, (retro_input_poll_t)) \
	F(void, set_input_state, (retro_input_state_t)) \
	F(void, init, (void)) \
	F(void, reset, (void)) \
	F(void, run, (void)) \
	F(size_t, serialize_size, (void)) \
	F(bool, serialize, (void *, size_t)) \
	F(bool, unserialize, (const void *, size_t)) \
	F(bool, load_game, (const struct retro_game_info *))

struct core {
#define F(type, name, args) type (*name) args;
	CORE_FUNCTIONS(F)
#undef F
};

#define FRAMES 250	/* the tables of a cartridge have 256: at the end of one everything jumps */
#define WIDTH 160
#define PIXELS (WIDTH * 312)
#define STATE_SIZE 0x10000

/* What a run leaves for the checks, in memory shared with its process */
struct record {
	uint32_t picture[FRAMES][PIXELS];
	uint64_t state[FRAMES], sound[FRAMES];
	unsigned width, height, pictures;
	unsigned char saved[STATE_SIZE];	/* the state before the frame SAVE_AT */
	size_t saved_size;
	unsigned char base[STATE_SIZE];		/* the state before the first frame */
	size_t base_size;
	char first_value[16];			/* the default of stella_phosphor */
	bool done;
};
#define SAVE_AT 100

/* Something to do before a frame; the ones of frame -1 are the options the core starts with */
struct step {
	int frame;
	const char *phosphor, *blend;
	bool reset;
	const struct record *load;
};

static struct record *now;
static unsigned at;
static const char *phosphor, *blend;
static bool updated;
static int failures;

/* A console starts with random memory and registers, so every run of a cartridge goes on from the
 * state that its first run had before the first frame */
static unsigned char base[STATE_SIZE];
static size_t base_size;

static void check(bool ok, const char *what, ...)
{
	va_list args;

	printf("%s ", ok ? "ok  " : "FAIL");
	va_start(args, what);
	vprintf(what, args);
	va_end(args);
	putchar('\n');
	failures += !ok;
}

/* ---- the cartridges ---------------------------------------------------------------------- */

/* One program for all: it reads what to draw from these tables, by the number of the frame */
enum { X_PLAYER0, X_PLAYER1, X_MISSILE, Y_PLAYER0, SHAPE0, SHAPE1, MISSILE_ON, PLAYFIELD,
	COPIES, BACKGROUND };
#define TABLE_PAGE 0x400
static unsigned char rom[0x1000];
static unsigned pc;

static unsigned char *table(int which) { return rom + TABLE_PAGE + which * 0x100; }

static void emit(int count, ...)
{
	va_list args;

	va_start(args, count);
	while (count--)
		rom[pc++] = va_arg(args, int);
	va_end(args);
}

static void lda_table(int which) { emit(3, 0xB9, 0x00, 0xF0 + (TABLE_PAGE >> 8) + which); }

static void wait_lines(int lines)
{
	emit(7, 0xA2, lines, 0x85, 0x02, 0xCA, 0xD0, 0xFB);	/* LDX #lines ; STA WSYNC ; DEX ; BNE */
}

static void make_program(void)
{
	unsigned frame, position, calls[3], n;

	memset(rom, 0, sizeof(rom));
	pc = 0;
	base_size = 0;
	emit(13, 0x78, 0xD8, 0xA2, 0xFF, 0x9A, 0xA9, 0x00, 0xAA,	/* SEI CLD, stack, clear all */
		0x95, 0x00, 0xE8, 0xD0, 0xFB);
	emit(4, 0xA9, 0x0E, 0x85, 0x06);		/* COLUP0 white */
	emit(4, 0xA9, 0x1E, 0x85, 0x07);		/* COLUP1 yellow */
	emit(4, 0xA9, 0x36, 0x85, 0x08);		/* COLUPF red, on black */
	frame = pc;
	emit(6, 0xA9, 0x02, 0x85, 0x01, 0x85, 0x02);	/* VBLANK on */
	emit(2, 0x85, 0x00);				/* VSYNC, three lines */
	wait_lines(3);
	emit(4, 0xA9, 0x00, 0x85, 0x00);
	emit(5, 0xA9, 0x2B, 0x8D, 0x96, 0x02);		/* TIM64T: the lines of the vertical blank */
	emit(2, 0xA4, 0x80);				/* LDY frame */
	for (n = 0; n < 3; n++) {
		lda_table(X_PLAYER0 + n);
		emit(3, 0xA2, n, 0x20);			/* LDX #object ; JSR position */
		calls[n] = pc;
		pc += 2;
	}
	emit(4, 0x85, 0x02, 0x85, 0x2A);		/* WSYNC ; HMOVE */
	lda_table(Y_PLAYER0);
	emit(2, 0x85, 0x81);
	lda_table(SHAPE0);
	emit(2, 0x85, 0x82);
	lda_table(SHAPE1);
	emit(2, 0x85, 0x83);
	lda_table(MISSILE_ON);
	emit(2, 0x85, 0x1D);				/* ENAM0 */
	lda_table(PLAYFIELD);
	emit(2, 0x85, 0x0E);				/* PF1 */
	lda_table(COPIES);
	emit(2, 0x85, 0x04);				/* NUSIZ0 */
	lda_table(BACKGROUND);
	emit(2, 0x85, 0x09);				/* COLUBK */
	emit(7, 0xAD, 0x84, 0x02, 0xD0, 0xFB, 0x85, 0x02);	/* until INTIM is 0 ; WSYNC */
	emit(4, 0xA9, 0x00, 0x85, 0x01);		/* VBLANK off */
	emit(2, 0xA2, 192);
	emit(34, 0x85, 0x02,				/* line: WSYNC */
		0x8A, 0x38, 0xE5, 0x81, 0xC9, 0x10,	/* 16 lines of player 0 from its line on */
		0xA9, 0x00, 0xB0, 0x02, 0xA5, 0x82, 0x85, 0x1B,
		0x8A, 0x29, 0x20, 0xF0, 0x02, 0xA5, 0x83, 0x85, 0x1C,	/* player 1: 32 yes, 32 no */
		0xCA, 0xD0, 0xE4,
		0xA9, 0x02, 0x85, 0x02, 0x85, 0x01);	/* VBLANK on */
	wait_lines(29);
	emit(2, 0xE6, 0x80);				/* INC frame */
	emit(3, 0x4C, frame & 0xFF, 0xF0 | frame >> 8);
	position = pc;
	emit(16, 0x38, 0x85, 0x02, 0xE9, 0x0F, 0xB0, 0xFC,	/* SEC ; WSYNC ; SBC #15 ; BCS */
		0x49, 0x07, 0x0A, 0x0A, 0x0A, 0x0A, 0x95, 0x20, 0x95);
	emit(2, 0x10, 0x60);				/* HMP0,X ; RESP0,X ; RTS */
	for (n = 0; n < 3; n++) {
		rom[calls[n]] = position;
		rom[calls[n] + 1] = 0xF0 | position >> 8;
	}
	for (n = 0xFFB; n < 0x1000; n += 2)
		rom[n] = 0xF0;
}

enum cartridge {
	MOVING,		/* everything moves, nothing alternates */
	ALTERNATING,	/* one player, two places, a frame each */
	BOTH,		/* the same, and the two places move */
	HIDDEN,		/* as ALTERNATING with an empty shape, and another player that moves */
	SOMETIMES,	/* alternates for 64 frames, then moves for 64 */
	STOPS,		/* the same with nothing that moves */
	LATE,		/* moves for 128 frames, then alternates */
	STAGES,		/* alternates for 32 frames, then moves for 32 */
	THREE_PLACES,	/* one player, three places */
	SAME_PLACE,	/* one player, one place, two shapes */
	ON_AND_OFF,	/* one player, one place, drawn every other frame */
	MISSILES,	/* one missile, two places */
	COMBS,		/* players of thin bars, with copies, that move by a bar a frame */
	STRIPES,	/* playfield stripes that scroll, a cycle of four frames */
	SCROLL,		/* a playfield without a short cycle that scrolls */
	BLINK,		/* objects that blink, two frames or more at a time */
	SCORE,		/* shapes that change every few frames */
	FLASH,		/* the background flashes and changes its color */
	THREE_MISSILES,	/* one missile, three places */
	ONE_IN_THREE,	/* one player, one place, drawn every third frame */
	FOUR_PLACES,	/* one player, four places, until frame 128 */
	FOUR_GHOSTS,	/* one player, four places, that walk a pixel every 12 frames */
	PELLET,		/* ALTERNATING, and an object of two colors that is on for 8 frames and off for 8 */
	CARTRIDGES
};

static void make_cartridge(enum cartridge kind)
{
	int n;

	make_program();
	for (n = 0; n < 256; n++) {
		bool odd = n & 1, alternates = false;

		table(X_PLAYER0)[n] = 20 + n / 2 % 100;
		table(X_PLAYER1)[n] = n * 7 % 160;
		table(X_MISSILE)[n] = n * 3 % 160;
		table(Y_PLAYER0)[n] = 20 + n % 150;
		table(SHAPE0)[n] = 0xFF;
		table(SHAPE1)[n] = 0xFF;
		table(MISSILE_ON)[n] = 2;
		table(PLAYFIELD)[n] = 0x80 >> n / 4 % 8;
		table(COPIES)[n] = 0x30;		/* one player, and a missile of 8 pixels */
		table(BACKGROUND)[n] = 0;
		if (kind == SAME_PLACE || kind == ON_AND_OFF || kind == ONE_IN_THREE ||
				kind == COMBS || kind == SCORE) {
			table(X_PLAYER0)[n] = 60;
			table(Y_PLAYER0)[n] = 100;
		}
		switch (kind) {
		case ALTERNATING:
			alternates = true;
			break;
		case STOPS:
			table(X_PLAYER0)[n] = 40;
			table(Y_PLAYER0)[n] = 100;
			table(SHAPE1)[n] = table(MISSILE_ON)[n] = table(PLAYFIELD)[n] = 0;
			/* fall through */
		case SOMETIMES:
			alternates = !(n & 64);
			break;
		case STAGES:
			alternates = !(n & 32);
			break;
		case LATE:
			alternates = n >= 128;
			break;
		case HIDDEN:
			alternates = true;
			table(SHAPE0)[n] = 0;
			break;
		case THREE_PLACES:
			table(X_PLAYER0)[n] = 20 + n % 3 * 40;
			table(Y_PLAYER0)[n] = 100;
			break;
		case SAME_PLACE:
			table(SHAPE0)[n] = odd ? 0xF0 : 0x0F;
			break;
		case ON_AND_OFF:
			table(SHAPE0)[n] = odd ? 0xFF : 0;
			break;
		case MISSILES:
			table(X_MISSILE)[n] = odd ? 40 : 100;
			break;
		case THREE_MISSILES:
			table(X_MISSILE)[n] = 20 + n % 3 * 40;
			break;
		case ONE_IN_THREE:
			table(SHAPE0)[n] = n % 3 ? 0 : 0xFF;
			break;
		case FOUR_PLACES:
			table(X_PLAYER0)[n] = 10 + n % 4 * 30;
			table(Y_PLAYER0)[n] = 100;
			table(SHAPE0)[n] = n >= 128 ? 0 : 0xFF;
			table(SHAPE1)[n] = table(MISSILE_ON)[n] = table(PLAYFIELD)[n] = 0;
			break;
		case FOUR_GHOSTS:
			table(X_PLAYER0)[n] = 10 + n % 4 * 30 + n / 12;
			table(Y_PLAYER0)[n] = 100;
			table(SHAPE1)[n] = table(MISSILE_ON)[n] = table(PLAYFIELD)[n] = 0;
			break;
		case PELLET:
			alternates = true;
			table(PLAYFIELD)[n] = 0;
			table(X_PLAYER1)[n] = table(X_MISSILE)[n] = 130;
			table(SHAPE1)[n] = n & 8 ? 0 : 0xFF;
			table(MISSILE_ON)[n] = n % 16 == 2 || n % 16 == 6 ? 2 : 0;
			break;
		case COMBS:
			table(COPIES)[n] = 0x33;
			table(X_PLAYER0)[n] = n % 160;
			table(SHAPE0)[n] = 0xAA;
			table(X_PLAYER1)[n] = n * 2 % 160;
			table(SHAPE1)[n] = 0xCC;
			break;
		case SCROLL:
			table(PLAYFIELD)[n] = 0xE8 >> n % 8 | 0xE8 << (8 - n % 8);
			break;
		case BLINK:
			table(SHAPE0)[n] = n & 8 ? 0xFF : 0;
			table(SHAPE1)[n] = n & 2 ? 0xFF : 0;
			table(X_PLAYER1)[n] = 120;
			table(MISSILE_ON)[n] = n % 5 ? 2 : 0;
			table(X_MISSILE)[n] = 30;
			break;
		case SCORE:
			table(SHAPE0)[n] = n / 2 * 37;
			table(SHAPE1)[n] = n / 7 * 91;
			table(X_PLAYER1)[n] = 90;
			break;
		case FLASH:
			if (n < 64)
				table(BACKGROUND)[n] = n % 16 ? 0 : 0x0E;	/* one frame */
			else if (n < 128)
				table(BACKGROUND)[n] = n % 32 < 6 && odd ? 0x0E : 0;	/* six in turn */
			else
				table(BACKGROUND)[n] = n * 2;	/* another color every frame */
			break;
		case STRIPES:
			table(PLAYFIELD)[n] = 0xCC >> n % 4 | 0xCC << (4 - n % 4);
			break;
		default:
			break;
		}
		if (kind == BOTH)
			table(X_PLAYER0)[n] = ((odd ? 40 : 100) + n) % 160;
		if (alternates) {
			table(X_PLAYER0)[n] = odd ? 40 : 100;
			table(Y_PLAYER0)[n] = 100;
		}
	}
}

/* Only one player, at so many pixels a frame */
static void make_speed(int speed)
{
	int n;

	make_cartridge(MOVING);
	for (n = 0; n < 256; n++) {
		table(X_PLAYER0)[n] = n * speed % 160;
		table(Y_PLAYER0)[n] = 100;
		table(SHAPE1)[n] = table(MISSILE_ON)[n] = table(PLAYFIELD)[n] = 0;
	}
}

/* The moving cartridge again, with a byte that gives it an MD5 of its own */
static void make_marked(void)
{
	make_cartridge(MOVING);
	rom[0xF00] = 1;
}

/* A program that writes anything to the TIA at any time: sprites, their positions, HMOVE and RSYNC in
 * the middle of a line, colors, sound, and what the collisions say goes back into the registers. A
 * seed always gives the same one. */
static uint32_t random_state;

static unsigned chance(unsigned limit)
{
	random_state ^= random_state << 13;
	random_state ^= random_state >> 17;
	random_state ^= random_state << 5;
	return random_state % limit;
}

static void random_write(void)
{
	/* NUSIZ to CXCLR, the ones that make a picture more often than the rest */
	static const unsigned char often[] = { 0x04, 0x05, 0x0A, 0x0D, 0x0E, 0x0F, 0x10, 0x11, 0x12, 0x13,
		0x14, 0x1B, 0x1C, 0x1D, 0x1E, 0x1F, 0x20, 0x21, 0x22, 0x23, 0x24, 0x2A, 0x2B };
	unsigned address = chance(3) ? often[chance(sizeof(often))] : 0x04 + chance(0x29);

	switch (chance(6)) {
	case 0:
		emit(2, 0xA5, 0x80);			/* LDA frame */
		break;
	case 1:
		emit(1, 0x8A);				/* TXA, the line */
		break;
	case 2:
		emit(4, 0xA5, 0x30 + chance(8), 0x45, 0x80);	/* LDA collision ; EOR frame */
		break;
	case 3:
		break;					/* what is there already */
	default:
		emit(2, 0xA9, chance(256));
	}
	if (!chance(200))
		address = 0x03;				/* RSYNC */
	if (!chance(200))
		emit(4, 0xA9, chance(2) * 2, 0x85, 0x01);	/* VBLANK in the picture */
	emit(2, 0x85, address);
}

static void make_random(unsigned seed)
{
	unsigned frame, block, blocks, writes, loop;

	random_state = seed * 2654435761u + 1;
	memset(rom, 0, sizeof(rom));
	pc = 0;
	base_size = 0;
	emit(13, 0x78, 0xD8, 0xA2, 0xFF, 0x9A, 0xA9, 0x00, 0xAA, 0x95, 0x00, 0xE8, 0xD0, 0xFB);
	frame = pc;
	emit(6, 0xA9, 0x02, 0x85, 0x01, 0x85, 0x02);
	emit(2, 0x85, 0x00);
	wait_lines(3);
	emit(4, 0xA9, 0x00, 0x85, 0x00);
	for (writes = chance(12); writes--; )
		random_write();
	wait_lines(34);
	emit(4, 0xA9, 0x00, 0x85, 0x01);
	blocks = 4 + chance(12);
	for (block = 0; block < blocks; block++) {
		emit(2, 0xA2, 192 / blocks);		/* LDX #lines */
		loop = pc;
		if (chance(8))
			emit(2, 0x85, 0x02);		/* WSYNC, now and then not */
		for (writes = chance(4) ? chance(8) : 0; writes--; ) {
			unsigned wait = chance(6);

			while (wait--)
				emit(1, 0xEA);		/* NOP */
			random_write();
		}
		emit(3, 0xCA, 0xF0, 0x03);		/* DEX ; BEQ over the JMP */
		emit(3, 0x4C, loop & 0xFF, 0xF0 | loop >> 8);
	}
	emit(4, 0xA9, 0x02, 0x85, 0x01);
	wait_lines(29);
	emit(2, 0xE6, 0x80);
	emit(3, 0x4C, frame & 0xFF, 0xF0 | frame >> 8);
	if (pc > 0xF00) {
		fprintf(stderr, "a random program is too long\n");
		exit(2);
	}
	for (writes = 0xFFB; writes < 0x1000; writes += 2)
		rom[writes] = 0xF0;
}

/* ---- the frontend ------------------------------------------------------------------------ */

static bool environment(unsigned cmd, void *data)
{
	switch (cmd) {
	case RETRO_ENVIRONMENT_SET_PIXEL_FORMAT:
		return *(const enum retro_pixel_format *)data == RETRO_PIXEL_FORMAT_XRGB8888;
	case RETRO_ENVIRONMENT_SET_VARIABLES: {
		const struct retro_variable *var;

		for (var = data; var->key; var++)
			if (!strcmp(var->key, "stella_phosphor") && now)
				sscanf(var->value, "%*[^;]; %15[^|]", now->first_value);
		return true;
	}
	case RETRO_ENVIRONMENT_GET_VARIABLE_UPDATE:
		*(bool *)data = updated;
		updated = false;
		return true;
	case RETRO_ENVIRONMENT_GET_VARIABLE: {
		struct retro_variable *var = data;

		var->value = NULL;
		if (!strcmp(var->key, "stella_phosphor"))
			var->value = phosphor;
		if (!strcmp(var->key, "stella_phosphor_blend"))
			var->value = blend;
		return var->value != NULL;
	}
	}
	return false;
}

static uint64_t hash(uint64_t h, const void *data, size_t size)
{
	const unsigned char *byte = data;

	while (size--)
		h = (h ^ *byte++) * 0x100000001B3u;
	return h;
}

static void video(const void *data, unsigned w, unsigned h, size_t pitch)
{
	unsigned y;

	if (!now || !data || w != WIDTH || w * h > PIXELS)
		return;
	now->width = w;
	now->height = h;
	now->pictures++;
	for (y = 0; y < h; y++)
		memcpy(now->picture[at] + y * w, (const char *)data + y * pitch, w * 4);
}

static size_t audio(const int16_t *data, size_t count)
{
	if (now)
		now->sound[at] = hash(now->sound[at], data, count * 4);
	return count;
}

static void poll_input(void) { }
static int16_t input(unsigned port, unsigned device, unsigned index, unsigned id)
{
	(void)port; (void)device; (void)index; (void)id;
	return 0;
}

static void start(struct core *c, const char *path)
{
	struct retro_game_info game = { "lume-test.a26", rom, sizeof(rom), NULL };
	void *handle = dlopen(path, RTLD_NOW | RTLD_LOCAL);

	if (!handle) {
		fprintf(stderr, "%s\n", dlerror());
		_exit(2);
	}
#define F(type, name, args) *(void **)&c->name = dlsym(handle, "retro_" #name);
	CORE_FUNCTIONS(F)
#undef F
	c->set_environment(environment);
	c->set_video_refresh(video);
	c->set_audio_sample_batch(audio);
	c->set_input_poll(poll_input);
	c->set_input_state(input);
	c->init();
	if (!c->load_game(&game)) {
		fprintf(stderr, "the cartridge does not load\n");
		_exit(2);
	}
}

static void do_steps(struct core *c, const struct step *steps, int count, int frame)
{
	for (; count--; steps++) {
		if (steps->frame != frame)
			continue;
		if (steps->phosphor)
			phosphor = steps->phosphor;
		if (steps->blend)
			blend = steps->blend;
		updated = c && (steps->phosphor || steps->blend);
		if (steps->reset)
			c->reset();
		if (steps->load && !c->unserialize(steps->load->saved, steps->load->saved_size))
			_exit(3);
	}
}

/* Runs the cartridge that is in rom[] on a core, in another process */
static struct record *run(const char *path, const struct step *steps, int count)
{
	struct record *r = mmap(NULL, sizeof(*r), PROT_READ | PROT_WRITE, MAP_SHARED | MAP_ANONYMOUS, -1, 0);
	static unsigned char state[STATE_SIZE];
	struct core c;
	pid_t child;

	if (r == MAP_FAILED)
		exit(2);
	fflush(stdout);
	child = fork();
	if (!child) {
		now = r;
		/* the core writes there that the cartridge has no .pro file next to it */
		if (!freopen("/dev/null", "w", stdout))
			_exit(2);
		phosphor = "auto";
		blend = "60";
		do_steps(NULL, steps, count, -1);
		start(&c, path);
		r->base_size = c.serialize_size();
		if (base_size ? !c.unserialize(base, base_size) :
				r->base_size > STATE_SIZE || !c.serialize(r->base, r->base_size))
			_exit(3);
		for (at = 0; at < FRAMES; at++) {
			size_t size = c.serialize_size();

			if (at == SAVE_AT && size <= STATE_SIZE && c.serialize(r->saved, size))
				r->saved_size = size;
			do_steps(&c, steps, count, at);
			c.run();
			size = c.serialize_size();
			if (size <= STATE_SIZE && c.serialize(state, size))
				r->state[at] = hash(size, state, size);
		}
		r->done = true;
		_exit(0);
	}
	waitpid(child, NULL, 0);
	if (!r->done || r->pictures != FRAMES) {
		printf("FAIL the core stopped or skipped a picture (%u of %u)\n", r->pictures, FRAMES);
		exit(1);
	}
	if (!base_size) {
		base_size = r->base_size;
		memcpy(base, r->base, base_size);
	}
	return r;
}

#define RUN(core, ...) run(core, (const struct step[]){ __VA_ARGS__ }, \
	sizeof((const struct step[]){ __VA_ARGS__ }) / sizeof(struct step))
#define START(value) { .frame = -1, .phosphor = value }

static void drop(struct record *r) { munmap(r, sizeof(*r)); }

/* ---- the checks -------------------------------------------------------------------------- */

static unsigned different(const struct record *a, const struct record *b, int from, int to)
{
	unsigned frames = 0;

	for (; from < to; from++)
		frames += memcmp(a->picture[from], b->picture[from], sizeof(a->picture[0])) != 0;
	return frames;
}

static unsigned same_game(const struct record *a, const struct record *b)
{
	unsigned n, frames = 0;

	for (n = 0; n < FRAMES; n++)
		frames += a->state[n] && a->state[n] == b->state[n] && a->sound[n] == b->sound[n];
	return frames;
}

/* A color at a time: the brighter of the frame and of what is left of the picture before it */
static uint32_t glow(uint32_t frame, uint32_t before, int percent)
{
	uint32_t result = 0;
	int shift;

	for (shift = 0; shift < 24; shift += 8) {
		uint32_t f = frame >> shift & 0xFF;
		uint32_t left = (before >> shift & 0xFF) * (percent / 100.F);

		result |= (f > left ? f : left) << shift;
	}
	return result;
}

/* Where many things cross, a pixel may be lit in one frame of four by chance, and then it is held as
 * an object is. So many pixels of a frame may differ from the blend alone */
#define BY_CHANCE 16

/* Reads from the pictures when the phosphor was on, given the frames without it */
struct glowing {
	unsigned on, wrong;	/* frames with a trail; frames that are neither with nor without */
	int first, last;	/* the first and the last frame with a trail */
	unsigned step;		/* the biggest jump of a color when it went off */
};

static struct glowing glowing(const struct record *r, const struct record *plain, int percent, int from, int to)
{
	struct glowing g = { 0, 0, -1, -1, 0 };
	static uint32_t before[PIXELS];
	unsigned p, size = r->width * r->height;
	int n;

	memset(before, 0, sizeof(before));
	for (n = from; n < to; n++) {
		bool with, without = true;
		unsigned jump = 0, held = 0;

		for (p = 0; p < size; p++) {
			uint32_t frame = plain->picture[n][p] & 0xFFFFFF, shown = r->picture[n][p] & 0xFFFFFF;
			uint32_t expected = glow(frame, before[p], percent);
			int shift;

			held += shown != expected;
			without &= shown == frame;
			for (shift = 0; shift < 24; shift += 8) {
				unsigned d = (expected >> shift & 0xFF) - (frame >> shift & 0xFF);

				if (d > jump)
					jump = d;
			}
			before[p] = shown;
		}
		with = held <= BY_CHANCE;
		if (with && !without) {
			if (g.first < 0)
				g.first = n;
			g.last = n;
			g.on++;
		} else if (!with && !without) {
			g.wrong++;
		} else if (!with && n > from && g.last == n - 1 && jump > g.step) {
			g.step = jump;
		}
	}
	return g;
}

/* Pixels that lose more than half of their light from a frame to the next one */
static unsigned flicker(const struct record *r, int n)
{
	unsigned p, count = 0;

	for (p = 0; p < r->width * r->height; p++)
		count += (r->picture[n - 1][p] & 0xFF) > 32 &&
			(r->picture[n][p] & 0xFF) < (r->picture[n - 1][p] & 0xFF) / 2;
	return count;
}

/* The brightest light of each pixel in the frames of one cycle, against the darkest one */
static unsigned unsteady(const struct record *r, int from, int to)
{
	unsigned p, count = 0;
	int n;

	for (p = 0; p < r->width * r->height; p++) {
		unsigned low = 255, high = 0;

		for (n = from; n < to; n++) {
			unsigned light = r->picture[n][p] & 0xFF;

			low = light < low ? light : low;
			high = light > high ? light : high;
		}
		count += high != low;
	}
	return count;
}

static unsigned lit(const struct record *r, int n)
{
	unsigned p, count = 0;

	for (p = 0; p < r->width * r->height; p++)
		count += (r->picture[n][p] & 0xFF) > 150;
	return count;
}

static void held_checks(const char *core)
{
	struct record *off, *a;
	unsigned p, n, worst = 0, back = 0;

	puts("an object drawn in one of three or four frames");
	make_cartridge(FOUR_PLACES);
	off = RUN(core, START("off"));
	a = RUN(core, START("auto"));
	check(unsteady(off, 60, 68) >= 128 && !unsteady(a, 60, 124), "one frame in four: the same in every frame (%u pixels change with off, %u with auto)",
		unsteady(off, 60, 68), unsteady(a, 60, 124));
	for (p = 0; p < a->width * a->height; p++) {
		uint32_t all = 0;

		for (n = 0; n < 4; n++)	/* one place in each frame, on black */
			all |= off->picture[60 + n][p];
		back += (all ^ a->picture[60][p]) & 0xFFFFFF ? 1 : 0;
	}
	check(!back, "and the four are as drawn, not a mix (%u)", back);
	check(!lit(a, 134), "gone within a cycle and a half");
	check(same_game(off, a) == FRAMES && !memcmp(a->saved, off->saved, a->saved_size), "same states and sound as off");
	drop(a);
	a = RUN(core, START("on"));
	check(unsteady(a, 60, 68) >= 128, "on: the blend of upstream, without this");
	drop(a);
	drop(off);
	make_cartridge(THREE_PLACES);
	for (n = 0; n < 256; n++)
		table(SHAPE1)[n] = table(MISSILE_ON)[n] = table(PLAYFIELD)[n] = 0;
	off = RUN(core, START("off"));
	a = RUN(core, START("auto"));
	for (p = 0, back = 0; p < a->width * a->height; p++)
		if ((off->picture[180][p] & 0xFF) + (off->picture[181][p] & 0xFF) + (off->picture[182][p] & 0xFF) > 32)
			back += (a->picture[180][p] & 0xFF) < 150 || (a->picture[181][p] & 0xFF) < 150 || (a->picture[182][p] & 0xFF) < 150;
	check(lit(off, 180) > 100 && !back, "one frame in three: held too (%u pixels go dark)", back);
	drop(a);
	drop(off);
	make_cartridge(FOUR_GHOSTS);
	off = RUN(core, START("off"));
	a = RUN(core, START("auto"));
	for (n = 40; n < FRAMES; n++)
		worst = lit(a, n) > worst ? lit(a, n) : worst;
	for (n = 40, back = ~0u; n < FRAMES; n++)
		back = lit(a, n) < back ? lit(a, n) : back;
	check(back >= 4 * lit(off, 45) * 8 / 10, "four that walk: always at least 80%% of the four are lit (%u of %u)", back, 4 * lit(off, 45));
	check(worst <= 4 * lit(off, 45) * 13 / 10, "and what they leave behind is a pixel or two (%u)", worst);
	drop(a);
	drop(off);
	make_cartridge(PELLET);
	a = RUN(core, START("auto"));
	for (n = 40, back = 0; n < FRAMES; n++)
		for (p = 0; n % 16 >= 10 && p < a->width * a->height; p++)
			if (p % WIDTH > 115)
				back += (a->picture[n][p] & 0xFF) > (a->picture[n - 1][p] & 0xFF);
	check(!back, "a slow blink does not light up again when it goes off (%u)", back);
	drop(a);
}

/* Every frame of the core against the one of upstream, and a state of each one in the other */
static void random_checks(const char *upstream, const char *core)
{
	const char *count = getenv("STELLA_RANDOM");
	unsigned seed, seeds = count ? atoi(count) : 40, wrong = 0, wrong_states = 0, alike = 0;

	for (seed = 1; seed <= seeds; seed++) {
		struct record *a, *b, *c, *d;

		make_random(seed);
		a = RUN(upstream, START("off"));
		b = RUN(core, START("off"));
		alike += !different(a, a, 0, 1) && !memcmp(a->picture[60], a->picture[61], sizeof(a->picture[0]));
		if (different(a, b, 0, FRAMES) || same_game(a, b) != FRAMES) {
			wrong++;
			printf("note program %u: %u pictures differ, %u states and sounds of %d are the same\n", seed,
				different(a, b, 0, FRAMES), same_game(a, b), FRAMES);
		}
		c = RUN(upstream, START("off"), { .frame = SAVE_AT, .load = b });
		d = RUN(core, START("off"), { .frame = SAVE_AT, .load = a });
		wrong_states += !a->saved_size || different(c, d, 0, FRAMES) || same_game(c, d) != FRAMES;
		drop(a);
		drop(b);
		drop(c);
		drop(d);
	}
	check(!wrong, "%u random programs: picture, sound and state of upstream in every frame", seeds);
	check(!wrong_states, "and a state of each core goes on in the other one");
	check(alike < seeds / 2, "most of them move (%u stand still)", alike);
}

static void checks(const char *upstream, const char *core)
{
	static const char *const names[CARTRIDGES] = { "moving", "alternating", "alternating and moving",
		"hidden alternation", "sometimes", "stops", "late", "stages", "three places",
		"same place, two shapes", "same place, on and off", "missiles", "thin bars that move",
		"stripes that scroll", "playfield that scrolls", "blinking", "score", "flashes",
		"missile in three places", "one frame in three", "four places", "four that walk",
		"slow blink" };
	struct record *plain, *off, *a, *b;
	struct glowing g;
	int kind, speed, trails = 0;
	unsigned p, held;

	puts("off is the core of upstream");
	for (kind = MOVING; kind < CARTRIDGES; kind++) {
		make_cartridge(kind);
		plain = RUN(upstream, START("off"));
		off = RUN(core, START("off"));
		check(!different(plain, off, 0, FRAMES) && same_game(plain, off) == FRAMES, "%s", names[kind]);
		drop(plain);
		drop(off);
	}

	random_checks(upstream, core);

	puts("a cartridge that does not alternate");
	make_cartridge(MOVING);
	off = RUN(core, START("off"));
	a = RUN(core, START("auto"));
	check(!strcmp(a->first_value, "auto"), "auto is the default of the core");
	check(different(off, off, 0, 1) == 0 && memcmp(off->picture[50], off->picture[51], sizeof(off->picture[0])),
		"the picture moves");
	check(!different(off, a, 0, FRAMES), "auto is the picture of off, every frame");
	check(same_game(off, a) == FRAMES, "auto: same states and sound as off");
	drop(a);
	a = RUN(core, START("on"));
	g = glowing(a, off, 60, 0, FRAMES);
	check(!g.wrong && g.on >= FRAMES - 2, "on forces the phosphor (%u frames)", g.on);
	check(same_game(off, a) == FRAMES, "on: same states and sound as off");
	drop(a);
	drop(off);

	make_cartridge(HIDDEN);
	off = RUN(core, START("off"));
	a = RUN(core, START("auto"));
	check(!different(off, a, 0, FRAMES), "an object nobody sees alternates: auto is off (%u frames differ)",
		different(off, a, 0, FRAMES));
	drop(a);
	drop(off);
	for (kind = COMBS; kind <= FLASH; kind++) {
		make_cartridge(kind);
		off = RUN(core, START("off"));
		a = RUN(core, START("auto"));
		check(!different(off, a, 0, FRAMES), "%s: auto is off (%u frames differ)", names[kind],
			different(off, a, 0, FRAMES));
		drop(a);
		drop(off);
	}

	puts("a cartridge that alternates and is not in the table");
	for (kind = SAME_PLACE; kind <= MISSILES; kind++) {
		make_cartridge(kind);
		off = RUN(core, START("off"));
		a = RUN(core, START("auto"));
		g = glowing(a, off, 60, 0, FRAMES);
		/* the other player and the missile cross the first one until frame 22, and the count starts again */
		check(!g.wrong && g.first > 0 && g.first < 40 && g.on == (unsigned)(FRAMES - g.first),
			"%s: joined from frame %d to the end", names[kind], g.first);
		check(same_game(off, a) == FRAMES && !memcmp(a->saved, off->saved, a->saved_size),
			"%s: same states and sound as off", names[kind]);
		drop(a);
		drop(off);
	}
	make_cartridge(ALTERNATING);
	off = RUN(core, START("off"));
	plain = RUN(upstream, START("auto"));
	check(!different(off, plain, 0, FRAMES), "upstream: auto does nothing");
	drop(plain);
	a = RUN(core, START("auto"));
	g = glowing(a, off, 60, 0, FRAMES);
	check(!g.wrong && g.first > 0 && g.first < 15 && g.last == FRAMES - 1 && g.on == (unsigned)(FRAMES - g.first),
		"auto joins the frames from frame %d to the end, at 60%%", g.first);
	check(flicker(off, 60) > 100 && !flicker(a, 60) && !flicker(a, 61),
		"no pixel goes dark between frames (%u with off, %u with auto)", flicker(off, 60), flicker(a, 60));
	check(same_game(off, a) == FRAMES, "same states and sound as off");
	b = RUN(core, START("auto"));
	check(!different(a, b, 0, FRAMES), "two runs give the same pictures");
	drop(b);
	make_cartridge(BOTH);
	plain = RUN(core, START("off"));
	b = RUN(core, START("auto"));
	g = glowing(b, plain, 60, 0, FRAMES);
	check(!g.wrong && g.first < 15 && g.on == (unsigned)(FRAMES - g.first), "the same while the two places move (from frame %d)", g.first);
	drop(b);
	drop(plain);
	make_cartridge(ALTERNATING);
	drop(off);
	drop(a);
	off = RUN(core, START("off"));
	a = RUN(core, START("auto"));
	/* What a console sends to the other one: a state of a side with the effect, on one without it.
	 * A load changes the sound for a moment in this core, so the pair is a load of its own state. */
	check(a->saved_size && a->saved_size == off->saved_size && !memcmp(a->saved, off->saved, a->saved_size),
		"the saved states are the same, byte by byte (%zu)", a->saved_size);
	plain = RUN(upstream, START("off"), { .frame = SAVE_AT, .load = off });
	b = RUN(core, START("off"), { .frame = SAVE_AT, .load = a });
	check(same_game(plain, b) == FRAMES && !different(plain, b, 0, FRAMES), "a state of auto continues with off");
	drop(b);
	b = RUN(core, START("auto"), { .frame = SAVE_AT, .load = plain });
	g = glowing(b, plain, 60, 0, FRAMES);
	check(same_game(plain, b) == FRAMES && !g.wrong && g.first < 15 && g.on == (unsigned)(FRAMES - g.first),
		"a state of upstream continues with auto, the phosphor stays on");
	drop(b);
	drop(plain);

	puts("options in the middle of the game");
	b = RUN(core, START("auto"), { .frame = 50, .phosphor = "off" }, { .frame = 100, .phosphor = "auto" });
	check(!different(off, b, 50, 100), "auto to off");
	g = glowing(b, off, 60, 100, FRAMES);
	check(!g.wrong && g.first >= 100 && g.first < 115 && g.last == FRAMES - 1, "off to auto (from frame %d)", g.first);
	drop(b);
	b = RUN(core, START("auto"), { .frame = 51, .blend = "80" });
	g = glowing(b, off, 80, 51, FRAMES);
	check(!g.wrong && g.first > 0 && g.first < 65 && g.last == FRAMES - 1, "blend with the phosphor on (from frame %d)", g.first);
	drop(b);
	b = RUN(core, START("auto"), { .frame = 1, .blend = "80" });
	g = glowing(b, off, 80, 1, FRAMES);
	check(!g.wrong && g.first > 0 && g.first < 15 && g.last == FRAMES - 1, "blend before the detection (from frame %d)", g.first);
	drop(b);
	drop(a);
	drop(off);
	make_cartridge(MOVING);
	off = RUN(core, START("off"));
	b = RUN(core, START("on"), { .frame = 50, .phosphor = "auto" });
	check(different(off, b, 0, 50) && !different(off, b, 50, FRAMES), "started with on, then auto: no trail");
	drop(b);
	drop(off);

	puts("reset and detection that comes and goes");
	make_cartridge(LATE);
	off = RUN(core, START("off"), { .frame = 200, .reset = true });
	a = RUN(core, START("auto"), { .frame = 200, .reset = true });
	g = glowing(a, off, 60, 0, 200);
	check(!g.wrong && g.first > 128 && g.last == 199, "on before the reset (from frame %d)", g.first);
	check(!different(off, a, 200, FRAMES), "off after it");
	drop(a);
	drop(off);
	make_cartridge(ALTERNATING);
	off = RUN(core, START("off"), { .frame = 201, .reset = true });
	a = RUN(core, START("auto"), { .frame = 201, .reset = true });
	g = glowing(a, off, 60, 201, FRAMES);
	check(!g.wrong && g.first > 201 && g.first < 216 && g.last == FRAMES - 1, "found again after a reset (frame %d)", g.first);
	drop(a);
	drop(off);
	make_cartridge(SOMETIMES);
	off = RUN(core, START("off"));
	a = RUN(core, START("auto"));
	g = glowing(a, off, 60, 0, 128);
	check(!g.wrong && g.last > 118 && g.last < 127, "alternation ends at frame 64, the trails a second later (%d)", g.last);
	printf("note it goes off over objects that move: a color jumps by %u of 255\n", g.step);
	g = glowing(a, off, 60, 128, FRAMES);
	check(!g.wrong && g.first > 128 && g.first < 143, "back at frame 128, found at %d", g.first);
	drop(a);
	drop(off);
	make_cartridge(STAGES);
	off = RUN(core, START("off"));
	a = RUN(core, START("auto"));
	g = glowing(a, off, 60, 0, FRAMES);
	check(!g.wrong && g.first < 15 && g.on == (unsigned)(FRAMES - g.first), "half a second without alternation does not turn it off");
	drop(a);
	drop(off);
	make_cartridge(STOPS);
	off = RUN(core, START("off"));
	a = RUN(core, START("auto"));
	g = glowing(a, off, 60, 0, 128);
	check(!g.wrong && g.last > 64 && g.step <= 8, "it goes off after the last trail is gone: no color jumps by more than 8 of 255 (%u)", g.step);
	drop(a);
	/* No frame here is without alternation, so the count of the detection never goes down alone */
	a = RUN(core, START("auto"), { .frame = 31, .blend = "80" });
	g = glowing(a, off, 80, 31, 64);
	check(!g.wrong && g.first > 31 && g.first < 46 && g.last == 63, "turned on again in a steady alternation (from frame %d)", g.first);
	drop(a);
	drop(off);

	puts("a cartridge marked in the table");
	make_cartridge(MOVING);
	plain = RUN(core, START("off"));
	make_marked();
	off = RUN(core, START("off"));
	check(!different(off, plain, 0, FRAMES), "off at the start turns the mark off");
	drop(plain);
	a = RUN(core, START("auto"));
	g = glowing(a, off, 50, 0, FRAMES);
	check(!g.wrong && g.first >= 0 && g.first <= 2 && g.last == FRAMES - 1, "auto: on from the start (trail at frame %d)", g.first);
	plain = RUN(upstream, START("auto"));
	for (kind = 0, held = 0; kind < FRAMES; kind++)
		for (p = 0; p < a->width * a->height; p++)
			held += plain->picture[kind][p] != a->picture[kind][p];
	check(held < 4 * FRAMES, "auto is the auto of upstream, but for a few pixels a frame (%u in %d frames)", held, FRAMES);
	drop(plain);
	check(same_game(off, a) == FRAMES, "same states and sound as off");
	drop(a);
	a = RUN(core, START("auto"), { .frame = 100, .reset = true }, { .frame = 150, .phosphor = "off" },
		{ .frame = 200, .phosphor = "auto" });
	b = RUN(core, START("off"), { .frame = 100, .reset = true });
	g = glowing(a, b, 50, 100, 150);
	check(g.last == 149 && different(a, b, 100, 150) >= 48, "still on after a reset");
	check(!different(b, a, 150, 200) && different(b, a, 200, FRAMES) >= FRAMES - 202, "off and auto again");
	drop(a);
	drop(b);
	drop(off);

	held_checks(core);

	puts("notes: what the detection sees (not checks)");
	for (kind = THREE_MISSILES; kind <= ONE_IN_THREE; kind++) {
		make_cartridge(kind);
		off = RUN(core, START("off"));
		a = RUN(core, START("auto"));
		g = glowing(a, off, 60, 0, FRAMES);
		printf("note %s: %u of %d frames joined\n", names[kind], g.on, FRAMES);
		drop(a);
		drop(off);
	}
	printf("note a player drawn every other frame that moves, half pixels a frame: joined at");
	for (speed = 0; speed < 8; speed++) {
		int n;

		make_speed(0);
		for (n = 0; n < 256; n++) {
			table(X_PLAYER0)[n] = 20 + n * speed / 2 % 120;
			table(SHAPE0)[n] = n & 1 ? 0xFF : 0;
		}
		off = RUN(core, START("off"));
		a = RUN(core, START("auto"));
		g = glowing(a, off, 60, 0, FRAMES);
		if (g.on)
			printf(" %d", speed);
		drop(a);
		drop(off);
	}
	putchar('\n');
	printf("note one object, speeds with a trail (pixels a frame):");
	for (speed = 1; speed < 80; speed++) {
		make_speed(speed);
		off = RUN(core, START("off"));
		a = RUN(core, START("auto"));
		g = glowing(a, off, 60, 0, FRAMES);
		if (g.on) {
			printf(" %d", speed);
			trails += speed < 32;
		}
		drop(a);
		drop(off);
	}
	putchar('\n');
	check(!trails, "an object that moves less than a fifth of the screen a frame leaves no trail");
}

static double cpu_time(void)
{
	struct timespec t;

	clock_gettime(CLOCK_PROCESS_CPUTIME_ID, &t);
	return t.tv_sec * 1e6 + t.tv_nsec / 1e3;
}

int main(int argc, char **argv)
{
	if (argc == 2 && !strcmp(argv[1], "marked-rom")) {
		make_marked();
		return fwrite(rom, sizeof(rom), 1, stdout) != 1;
	}
	if (argc == 5 && !strcmp(argv[1], "time")) {
		struct core c;
		double begin;
		int n;

		phosphor = argv[3];
		blend = "60";
		make_cartridge(!strcmp(argv[4], "moving") ? MOVING : !strcmp(argv[4], "flashing") ? FLASH : ALTERNATING);
		start(&c, argv[2]);
		for (n = 0; n < 300; n++)
			c.run();
		begin = cpu_time();
		for (n = 0; n < 3000; n++)
			c.run();
		/* the core writes on stdout */
		fprintf(stderr, "%.2f\n", (cpu_time() - begin) / 3000);
		return 0;
	}
	if (argc != 4 || strcmp(argv[1], "run"))
		return 2;
	checks(argv[2], argv[3]);
	printf("%d failures\n", failures);
	return failures != 0;
}
