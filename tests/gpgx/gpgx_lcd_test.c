/* The slow screen of the Game Gear (0004-lume-game-gear-lcd.patch, game-integrity-effects 2.1):
 * with genesis_plus_gx_lcd_filter = "blend" every picture is half of the frame before it, pixel by
 * pixel; "steady" (0006-lume-steady-transparency.patch, 2.4) also joins what is there for two
 * frames and not for two; on the other systems of the core the option changes nothing; the save state is the same
 * with and without the effect. The cartridges are small programs made here.
 *
 *   gpgx_lcd_test <dir for the cartridges> <core without the patch> <core> <copy of the core>
 *
 * Run by tests/gpgx/run_tests.sh. */
#include <dlfcn.h>
#include <stdio.h>
#include <stdlib.h>
#include <string.h>
#include <sys/wait.h>
#include <unistd.h>

#include "libretro.h"

#include "../flicker/reference.h"

#define CORE_FUNCTIONS(F) \
	F(void, set_environment, (retro_environment_t)) \
	F(void, set_video_refresh, (retro_video_refresh_t)) \
	F(void, set_audio_sample_batch, (retro_audio_sample_batch_t)) \
	F(void, set_input_poll, (retro_input_poll_t)) \
	F(void, set_input_state, (retro_input_state_t)) \
	F(void, init, (void)) \
	F(void, deinit, (void)) \
	F(void, run, (void)) \
	F(bool, load_game, (const struct retro_game_info *)) \
	F(void, unload_game, (void)) \
	F(size_t, serialize_size, (void)) \
	F(bool, serialize, (void *, size_t))

struct core {
#define F(type, name, args) type (*name) args;
	CORE_FUNCTIONS(F)
#undef F
};

#define FRAMES 120
#define PIXELS (400 * 300)

struct picture {
	unsigned width, height;
	bool drawn;
	uint16_t px[PIXELS];
};

static struct picture shown, reference[FRAMES];
static const char *lcd, *system_option, *gg_extra, *ntsc;
static bool updated, video_enabled = true;
static int failures;
static char rom_dir[512];

static void check(bool ok, const char *what)
{
	printf("%s %s\n", ok ? "ok  " : "FAIL", what);
	failures += !ok;
}

static void open_core(struct core *c, const char *path)
{
	void *handle = dlopen(path, RTLD_NOW | RTLD_LOCAL);

	if (!handle) {
		fprintf(stderr, "%s\n", dlerror());
		exit(2);
	}
#define F(type, name, args) *(void **)&c->name = dlsym(handle, "retro_" #name);
	CORE_FUNCTIONS(F)
#undef F
}

/* --- cartridges --- */

static unsigned char rom[0x20000];
static size_t at;

static void emit(const void *code, size_t size)
{
	memcpy(rom + at, code, size);
	at += size;
}
#define EMIT(...) do { const unsigned char b_[] = { __VA_ARGS__ }; emit(b_, sizeof(b_)); } while (0)

static void z80_port(unsigned char value, unsigned char port)
{
	EMIT(0x3E, value, 0xD3, port);			/* LD A,value ; OUT (port),A */
}

static void z80_vdp_address(unsigned address, unsigned char code)
{
	z80_port(address & 0xFF, 0xBF);
	z80_port((address >> 8) | code, 0xBF);
}

/* LD HL,address ; LD B,size ; LD C,port ; OTIR */
static void z80_block(unsigned address, unsigned char size, unsigned char port)
{
	EMIT(0x21, address & 0xFF, address >> 8, 0x06, size, 0x0E, port, 0xED, 0xB3);
}

static void save_rom(const char *name, size_t size)
{
	char path[600];
	FILE *f;

	snprintf(path, sizeof(path), "%s/%s", rom_dir, name);
	f = fopen(path, "wb");
	if (!f || fwrite(rom, 1, size, f) != size || fclose(f)) {
		perror(path);
		exit(2);
	}
}

/* A sprite that is drawn on every other frame (two frames yes, two no if two), and one that moves a pixel a frame, over a
 * background of one color. gg: the 2-byte colors of the Game Gear, else the Master System ones. */
static void make_z80(const char *name, bool gg, bool two)
{
	static const unsigned char regs[] = {
		0x04, 0x80, 0x40, 0x81, 0xFF, 0x82, 0xFF, 0x83, 0xFF, 0x84, 0xFF, 0x85,
		0xFB, 0x86, 0x00, 0x87, 0x00, 0x88, 0x00, 0x89, 0xFF, 0x8A,
	};
	size_t loop, wait, hide;

	memset(rom, 0, sizeof(rom));
	at = 0;
	EMIT(0xF3, 0x31, 0xF0, 0xDF);			/* DI ; LD SP,0xDFF0 */
	z80_block(0x1000, sizeof(regs), 0xBF);
	/* clear the VRAM */
	z80_vdp_address(0x0000, 0x40);
	EMIT(0x01, 0x00, 0x40);				/* LD BC,0x4000 */
	EMIT(0xAF, 0xD3, 0xBE, 0x0B, 0x78, 0xB1, 0x20, 0xF8);
	z80_vdp_address(0x0020, 0x40);			/* tile 1: color 1 */
	z80_block(0x1040, 32, 0xBE);
	z80_vdp_address(0x0000, 0xC0);
	z80_block(0x1080, gg ? 64 : 32, 0xBE);
	z80_vdp_address(0x3F80, 0x40);			/* X and tile of the two sprites */
	z80_block(0x1060, 4, 0xBE);
	z80_vdp_address(0x3F02, 0x40);			/* end of the sprite list */
	z80_port(0xD0, 0xBE);
	EMIT(0x16, 0x00);				/* LD D,0: frame counter */

	loop = at;
	wait = at;
	EMIT(0xDB, 0xBF, 0xE6, 0x80);			/* IN A,(BF) ; AND 0x80 */
	EMIT(0x28, (unsigned char)(wait - (at + 2)));	/* JR Z,wait */
	EMIT(0x14);					/* INC D */
	z80_vdp_address(0x3F00, 0x40);
	EMIT(0x7A, 0xE6, two ? 2 : 1, 0x3E, 0xE0);	/* LD A,D ; AND 1 ; LD A,off screen */
	hide = at;
	EMIT(0x28, 0x00);				/* JR Z,put */
	EMIT(0x3E, 60);
	rom[hide + 1] = (unsigned char)(at - (hide + 2));
	EMIT(0xD3, 0xBE);				/* sprite 0: line 60 or hidden */
	z80_port(100, 0xBE);				/* sprite 1: line 100 */
	z80_vdp_address(0x3F82, 0x40);
	EMIT(0x7A, 0xD3, 0xBE);				/* X of sprite 1 = frame */
	EMIT(0x18, (unsigned char)(loop - (at + 2)));	/* JR loop */

	memcpy(rom + 0x1000, regs, sizeof(regs));
	for (int row = 0; row < 8; row++)
		rom[0x1040 + row * 4] = 0xFF;
	memcpy(rom + 0x1060, "\x64\x01\x3C\x01", 4);
	if (gg) {
		rom[0x1080 + 1] = 0x0A;			/* backdrop and tile 0: blue */
		rom[0x1080 + 17 * 2] = 0xFF;		/* sprite color 1: yellow */
	} else {
		rom[0x1080] = 0x20;
		rom[0x1080 + 17] = 0x0F;
	}
	save_rom(name, 0x8000);
}

/* A Mega Drive program that changes the backdrop color on every frame */
static void make_md(const char *name)
{
	size_t loop;

	memset(rom, 0, sizeof(rom));
	memcpy(rom, "\x00\xFF\xFE\x00\x00\x00\x02\x00", 8);	/* stack and start */
	memcpy(rom + 0x100, "SEGA MEGA DRIVE ", 16);
	memcpy(rom + 0x1F0, "JUE             ", 16);
	at = 0x200;
	EMIT(0x41, 0xF9, 0x00, 0xC0, 0x00, 0x04);	/* lea VDP control,a0 */
	EMIT(0x43, 0xF9, 0x00, 0xC0, 0x00, 0x00);	/* lea VDP data,a1 */
	EMIT(0x30, 0x10);				/* move.w (a0),d0 */
	EMIT(0x30, 0xBC, 0x80, 0x04);
	EMIT(0x30, 0xBC, 0x81, 0x44);			/* display on, mode 5 */
	EMIT(0x30, 0xBC, 0x8C, 0x81);			/* 320 pixels */
	EMIT(0x30, 0xBC, 0x87, 0x00);
	EMIT(0x72, 0x00);				/* moveq #0,d1 */
	loop = at;
	EMIT(0x30, 0x10, 0x02, 0x40, 0x00, 0x08, 0x67, 0xF8);	/* wait for vblank */
	EMIT(0x30, 0x10, 0x02, 0x40, 0x00, 0x08, 0x66, 0xF8);	/* and for its end */
	EMIT(0x55, 0x41);				/* subq.w #2,d1: mostly darker */
	EMIT(0x20, 0xBC, 0xC0, 0x00, 0x00, 0x00);	/* CRAM write, color 0 */
	EMIT(0x32, 0x81);				/* move.w d1,(a1) */
	EMIT(0x60, (unsigned char)(loop - (at + 2)));
	save_rom(name, sizeof(rom));
}

/* --- frontend --- */

static bool environment(unsigned cmd, void *data)
{
	switch (cmd) {
	case RETRO_ENVIRONMENT_SET_PIXEL_FORMAT:
		return *(const enum retro_pixel_format *)data == RETRO_PIXEL_FORMAT_RGB565;
	case RETRO_ENVIRONMENT_GET_SYSTEM_DIRECTORY:
	case RETRO_ENVIRONMENT_GET_SAVE_DIRECTORY:
		*(const char **)data = rom_dir;
		return true;
	case RETRO_ENVIRONMENT_GET_VARIABLE_UPDATE:
		*(bool *)data = updated;
		updated = false;
		return true;
	case RETRO_ENVIRONMENT_GET_AUDIO_VIDEO_ENABLE:
		*(int *)data = video_enabled ? 3 : 2;
		return true;
	case RETRO_ENVIRONMENT_GET_VARIABLE: {
		struct retro_variable *var = data;

		var->value = NULL;
		if (!strcmp(var->key, "genesis_plus_gx_lcd_filter"))
			var->value = lcd;
		if (!strcmp(var->key, "genesis_plus_gx_system_hw"))
			var->value = system_option;
		if (!strcmp(var->key, "genesis_plus_gx_gg_extra"))
			var->value = gg_extra;
		if (!strcmp(var->key, "genesis_plus_gx_blargg_ntsc_filter"))
			var->value = ntsc;
		return var->value != NULL;
	}
	}
	return false;
}

static void video(const void *data, unsigned w, unsigned h, size_t pitch)
{
	unsigned y;

	shown.drawn = data != NULL;
	if (!data)
		return;
	if (w * h > PIXELS) {
		puts("FAIL the picture is too big for the test");
		exit(1);
	}
	shown.width = w;
	shown.height = h;
	for (y = 0; y < h; y++)
		memcpy(shown.px + y * w, (const char *)data + y * pitch, w * 2);
}

static uint64_t sound;	/* a hash of all the sound since it was set to 0 */
static size_t audio(const int16_t *data, size_t count)
{
	size_t n;

	for (n = 0; n < count * 2; n++)
		sound = (sound ^ (uint16_t)data[n]) * 1099511628211u + 1;
	return count;
}
static void poll_input(void) { }
static int16_t input(unsigned port, unsigned device, unsigned index, unsigned id)
{
	(void)port; (void)device; (void)index; (void)id;
	return 0;
}

static void start_core(struct core *c)
{
	c->set_environment(environment);
	c->set_video_refresh(video);
	c->set_audio_sample_batch(audio);
	c->set_input_poll(poll_input);
	c->set_input_state(input);
	c->init();
}

static void load(struct core *c, const char *name)
{
	char path[600];
	struct retro_game_info game = { path, NULL, 0, NULL };

	snprintf(path, sizeof(path), "%s/%s", rom_dir, name);
	if (!c->load_game(&game)) {
		printf("FAIL %s does not load\n", name);
		exit(1);
	}
}

static void stop(struct core *c)
{
	c->unload_game();
	c->deinit();
}

static void set_option(const char **option, const char *value)
{
	*option = value;
	updated = true;
}

/* --- checks --- */

/* Half of each color, a color at a time: not the arithmetic of the patch */
static uint16_t half(uint16_t a, uint16_t b)
{
	unsigned r = ((a >> 11) + (b >> 11)) / 2;
	unsigned g = ((a >> 5 & 63) + (b >> 5 & 63)) / 2;
	unsigned blue = ((a & 31) + (b & 31)) / 2;

	return r << 11 | g << 5 | blue;
}

static bool same(const struct picture *a, const struct picture *b)
{
	return a->width == b->width && a->height == b->height &&
	       !memcmp(a->px, b->px, a->width * a->height * 2);
}

/* The frames of the core without the patch, with the filter off (or as lcd says) */
static void record(struct core *plain, const char *name, const char *value)
{
	const char *was = lcd;
	unsigned n;

	lcd = value;
	start_core(plain);
	load(plain, name);
	for (n = 0; n < FRAMES; n++) {
		plain->run();
		reference[n] = shown;
	}
	stop(plain);
	lcd = was;
}

/* Runs the core from a fresh start and counts the frames that differ from the reference */
static unsigned differences(struct core *c, const char *name)
{
	unsigned n, wrong = 0;

	start_core(c);
	load(c, name);
	for (n = 0; n < FRAMES; n++) {
		c->run();
		wrong += !same(&shown, &reference[n]);
	}
	stop(c);
	return wrong;
}

/* Every picture drawn is half of the drawn frame before it (the first one of a size: alone).
 * skip: every skip-th frame is not drawn. Returns the wrong pictures. */
static unsigned blended(struct core *c, const char *name, unsigned skip, unsigned *mixed)
{
	const struct picture *before = NULL;
	unsigned n, i, wrong = 0;

	*mixed = 0;
	start_core(c);
	load(c, name);
	for (n = 0; n < FRAMES; n++) {
		const struct picture *now = &reference[n];
		bool first;

		video_enabled = !skip || n % skip != skip - 1;
		c->run();
		if (!video_enabled) {
			wrong += shown.drawn;
			continue;
		}
		first = !before || before->width != now->width || before->height != now->height;
		if (shown.width != now->width || shown.height != now->height) {
			wrong++;
		} else {
			for (i = 0; i < now->width * now->height; i++) {
				uint16_t old = first ? now->px[i] : before->px[i];

				*mixed += old != now->px[i];
				if (shown.px[i] != half(now->px[i], old)) {
					wrong++;
					break;
				}
			}
		}
		before = now;
	}
	video_enabled = true;
	stop(c);
	return wrong;
}

/* The sprite drawn on every other frame: shown as the average, the same on both frames */
static void flicker(struct core *c, const char *name)
{
	static struct picture previous;
	unsigned n, i, sprite = 0, wrong = 0;

	start_core(c);
	load(c, name);
	for (n = 0; n < FRAMES; n++) {
		previous = shown;
		c->run();
		if (n < 20)
			continue;
		for (i = 0; i < shown.width * shown.height; i++) {
			uint16_t a = reference[n].px[i], b = reference[n - 1].px[i];

			/* two colors that take turns: the sprite that stays in place */
			if (a != b && a == reference[n - 2].px[i] && b == reference[n - 3].px[i] &&
			    i / shown.width < 70) {
				sprite++;
				wrong += shown.px[i] != half(a, b) || shown.px[i] != previous.px[i];
			}
		}
	}
	stop(c);
	printf("     %u pixels of the alternating sprite, %u wrong\n", sprite, wrong);
	check(sprite >= 64 * 50 && !wrong, "the alternating sprite shows the average and does not flicker");
}

/* "steady" against the drawn frames of the core without the patch: every pixel follows the rule, and the
 * sprite that stays in place, on every other frame or two yes, two no, is the same on every frame.
 * skip: every skip-th frame is not drawn. */
static void steady(struct core *plain, struct core *c, const char *name, unsigned skip, const char *what)
{
	static struct picture previous;
	const struct picture *drawn[FRAMES];
	unsigned n, i, k, count = 0, wrong = 0, joined = 0, sprite = 0, jumps = 0;

	record(plain, name, "disabled");
	lcd = "steady";
	start_core(c);
	load(c, name);
	for (n = 0; n < FRAMES; n++) {
		video_enabled = !skip || n % skip != skip - 1;
		previous = shown;
		c->run();
		if (!video_enabled)
			continue;
		/* another size: no frame before it */
		if (count && (drawn[count - 1]->width != reference[n].width || drawn[count - 1]->height != reference[n].height))
			count = 0;
		drawn[count++] = &reference[n];
		wrong += shown.width != reference[n].width || shown.height != reference[n].height;
		for (i = 0; i < shown.width * shown.height; i++) {
			uint32_t f[REFERENCE_PAST];

			for (k = 0; k < REFERENCE_PAST; k++)
				f[k] = drawn[count > k ? count - 1 - k : 0]->px[i];
			wrong += shown.px[i] != reference_steady(f, 16);
			joined += shown.px[i] != half(f[0], f[1]);
			if (n > 20 && !skip && i / shown.width < 70 && (f[0] != f[1] || f[1] != f[2])) {
				sprite++;
				jumps += shown.px[i] != previous.px[i];
			}
		}
	}
	video_enabled = true;
	stop(c);
	printf("     %u wrong, %u joined, %u pixels of the sprite in place, %u jump\n", wrong, joined, sprite, jumps);
	check(!wrong && (strcmp(name, "slow.gg") || joined) && (skip || sprite >= 64 * 50) && !jumps, what);
}

/* "ghost" against the drawn frames of the core without the patch: the formula on every pixel.
 * skip: every skip-th frame is not drawn. */
static void ghost(struct core *plain, struct core *c, const char *name, unsigned skip, const char *what)
{
	const struct picture *drawn[FRAMES];
	unsigned n, i, k, count = 0, wrong = 0, mixed = 0;

	record(plain, name, "disabled");
	lcd = "ghost";
	start_core(c);
	load(c, name);
	for (n = 0; n < FRAMES; n++) {
		video_enabled = !skip || n % skip != skip - 1;
		c->run();
		if (!video_enabled) {
			wrong += shown.drawn;
			continue;
		}
		/* another size: no frame before it */
		if (count && (drawn[count - 1]->width != reference[n].width || drawn[count - 1]->height != reference[n].height))
			count = 0;
		drawn[count++] = &reference[n];
		wrong += shown.width != reference[n].width || shown.height != reference[n].height;
		for (i = 0; i < shown.width * shown.height; i++) {
			uint32_t f[REFERENCE_GHOST];

			for (k = 0; k < REFERENCE_GHOST; k++)
				f[k] = drawn[count > k ? count - 1 - k : 0]->px[i];
			wrong += shown.px[i] != reference_ghost(f, 16);
			mixed += shown.px[i] != f[0];
		}
	}
	video_enabled = true;
	stop(c);
	printf("     %u wrong, %u mixed\n", wrong, mixed);
	check(!wrong && mixed, what);
}

static void game_gear(struct core *plain, struct core *c, const char *name, const char *title)
{
	unsigned n, mixed, wrong, changed = 0;

	printf("%s\n", title);
	record(plain, name, "disabled");
	for (n = 1; n < FRAMES; n++)
		changed += !same(&reference[n], &reference[n - 1]);
	printf("     %ux%u, %u of %u frames change\n", reference[FRAMES - 1].width,
	       reference[FRAMES - 1].height, changed, FRAMES - 1);
	check(changed > FRAMES / 2, "the cartridge changes the picture on most frames");

	lcd = "disabled";
	check(!differences(c, name), "off: the picture of the core without the patch");
	lcd = "blend";
	wrong = blended(c, name, 0, &mixed);
	printf("     %u wrong pictures, %u mixed pixels\n", wrong, mixed);
	check(!wrong && mixed, "blend: half of the frame before, not of the mixed one");
	wrong = blended(c, name, 5, &mixed);
	check(!wrong && mixed, "blend with skipped frames: half of the last frame drawn");
	flicker(c, name);
	steady(plain, c, name, 0, "steady: the sprite on every other frame, and no new trail");
	ghost(plain, c, name, 0, "ghost: the four frames before, by the formula");
	ghost(plain, c, name, 5, "ghost with skipped frames: the formula on the frames drawn");

	record(plain, name, "enabled");
	lcd = "enabled";
	check(!differences(c, name), "enabled: the filter of the core, unchanged");
	lcd = "disabled";
	check(differences(c, name) > FRAMES / 2, "enabled changes the picture of the Game Gear");
}

/* The other systems: every value gives the picture of the unfiltered core */
static void other_system(struct core *plain, struct core *c, const char *name, const char *title)
{
	static const char *values[] = { "disabled", "blend", "enabled", "steady", "ghost" };
	unsigned n, changed = 0, filtered = 0;
	char what[80];

	printf("%s\n", title);
	record(plain, name, "enabled");
	lcd = "disabled";
	filtered = differences(plain, name);
	record(plain, name, "disabled");
	for (n = 1; n < FRAMES; n++)
		changed += !same(&reference[n], &reference[n - 1]);
	printf("     %u of %u frames change, %u with the filter of the core without the patch\n",
	       changed, FRAMES - 1, filtered);
	check(changed > FRAMES / 2 && filtered > FRAMES / 2,
	      "the unpatched filter would change this picture");
	for (n = 0; n < 5; n++) {
		lcd = values[n];
		snprintf(what, sizeof(what), "%s: the picture is untouched", values[n]);
		check(!differences(c, name), what);
	}
}

/* The same game with and without the effect. A load does not clear every byte of the state that
 * an earlier game of the same process left, so each case runs in a child of its own, forked before
 * any core is started here. */
static void save_state_case(struct core *off, struct core *on, const char *name,
			    const char *title, const char *value)
{
	unsigned n, wrong = 0, differs = 0;
	unsigned char *a, *b;
	char what[140];
	uint64_t sounds[2] = { 0, 0 };
	size_t size;

	lcd = "disabled";
	start_core(off);
	load(off, name);
	lcd = value;
	start_core(on);
	load(on, name);
	size = off->serialize_size();
	a = calloc(1, size);
	b = calloc(1, size);
	for (n = 0; n < 60; n++) {
		static struct picture first;

		sound = sounds[0];
		off->run();
		sounds[0] = sound;
		first = shown;
		sound = sounds[1];
		on->run();
		sounds[1] = sound;
		differs += !same(&first, &shown);
		memset(a, 0, size);
		memset(b, 0, size);
		wrong += !off->serialize(a, size) || !on->serialize(b, size) ||
			 memcmp(a, b, size) != 0;
	}
	snprintf(what, sizeof(what), "%s, %s: the save state is byte for byte the same (%zu bytes), and so is the sound",
		 title, value, size);
	/* the effect must be at work on the Game Gear only */
	check(!wrong && sounds[0] && sounds[0] == sounds[1] && (strstr(title, "game gear") ? differs > 30 : !differs), what);
}

static void save_states(struct core *off, struct core *on, const char *name, const char *title)
{
	static const char *values[] = { "blend", "enabled", "steady", "ghost" };
	unsigned v;

	for (v = 0; v < 4; v++) {
		int status = 0;
		pid_t child;

		fflush(stdout);
		child = fork();
		if (!child) {
			failures = 0;
			save_state_case(off, on, name, title, values[v]);
			fflush(stdout);
			_exit(failures != 0);
		}
		if (child < 0 || waitpid(child, &status, 0) != child || !WIFEXITED(status))
			check(false, "the save state case runs");
		else
			failures += WEXITSTATUS(status);
	}
}

/* The option, the game and the size of the picture changing while the core stays loaded */
static void changes_in_play(struct core *plain, struct core *c)
{
	static struct picture alone[FRAMES];
	unsigned n, i, wrong;

	puts("changes without restarting");
	gg_extra = "disabled";
	record(plain, "test.gg", "disabled");
	memcpy(alone, reference, sizeof(alone));

	/* off, on, off, on: the first picture after turning on is the frame alone */
	lcd = "disabled";
	start_core(c);
	load(c, "test.gg");
	wrong = 0;
	for (n = 0; n < 60; n++) {
		bool on = (n >= 20 && n < 30) || n >= 40;
		bool first = n == 20 || n == 40;

		if (n == 20 || n == 30 || n == 40)
			set_option(&lcd, on ? "blend" : "disabled");
		c->run();
		for (i = 0; i < shown.width * shown.height; i++) {
			uint16_t now = alone[n].px[i];

			if (shown.px[i] != half(now, on && !first ? alone[n - 1].px[i] : now)) {
				wrong++;
				break;
			}
		}
	}
	check(!wrong, "the option turned on and off during play, no old frame shows up");

	/* another game on the same core: Mega Drive untouched, then the Game Gear starts clean */
	c->unload_game();
	record(plain, "test.md", "disabled");
	lcd = "blend";
	load(c, "test.md");
	wrong = 0;
	for (n = 0; n < 30; n++) {
		c->run();
		wrong += !same(&shown, &reference[n]);
	}
	check(!wrong, "Mega Drive loaded after a Game Gear game: untouched");
	c->unload_game();
	load(c, "test.gg");
	c->run();
	check(same(&shown, &alone[0]), "the first frame after loading is the frame alone");
	c->unload_game();
	load(c, "test.gg");
	c->run();
	check(same(&shown, &alone[0]), "the same game loaded again starts with no frame before it");
	set_option(&lcd, "steady");
	c->run();
	check(same(&shown, &alone[1]), "from blend to steady: the frame alone");
	c->unload_game();
	load(c, "test.gg");
	c->run();
	check(same(&shown, &alone[0]), "loaded again with steady: no frame before it");
	set_option(&lcd, "ghost");
	c->run();
	check(same(&shown, &alone[1]), "from steady to ghost: the frame alone");
	c->unload_game();
	load(c, "test.gg");
	c->run();
	check(same(&shown, &alone[0]), "loaded again with ghost: no frame before it");
	stop(c);

	/* the extended screen turned on during play: a new size, no frame before it */
	gg_extra = "disabled";
	lcd = "disabled";
	start_core(plain);
	load(plain, "test.gg");
	for (n = 0; n < 40; n++) {
		if (n == 20)
			set_option(&gg_extra, "enabled");
		plain->run();
		reference[n] = shown;
	}
	stop(plain);
	gg_extra = "disabled";
	lcd = "blend";
	start_core(c);
	load(c, "test.gg");
	wrong = 0;
	for (n = 0; n < 40; n++) {
		bool first;

		if (n == 20)
			set_option(&gg_extra, "enabled");
		c->run();
		first = !n || reference[n].width != reference[n - 1].width ||
			reference[n].height != reference[n - 1].height;
		wrong += shown.width != reference[n].width || shown.height != reference[n].height;
		for (i = 0; !wrong && i < shown.width * shown.height; i++) {
			uint16_t now = reference[n].px[i];

			wrong += shown.px[i] != half(now, first ? now : reference[n - 1].px[i]);
		}
	}
	printf("     %ux%u then %ux%u\n", reference[19].width, reference[19].height,
	       reference[39].width, reference[39].height);
	check(!wrong && (reference[19].width != reference[39].width ||
			 reference[19].height != reference[39].height),
	      "the extended screen turned on during play");
	stop(c);
	gg_extra = NULL;
}

int main(int argc, char **argv)
{
	static struct core plain, lume, copy;
	unsigned mixed, wrong;

	if (argc != 5)
		return 2;
	snprintf(rom_dir, sizeof(rom_dir), "%s", argv[1]);
	open_core(&plain, argv[2]);
	open_core(&lume, argv[3]);
	open_core(&copy, argv[4]);
	make_z80("test.gg", true, false);
	make_z80("slow.gg", true, true);
	make_z80("test.sms", false, false);
	make_md("test.md");

	/* first: the children need cores that never ran */
	puts("save states");
	save_states(&lume, &copy, "test.gg", "game gear");
	save_states(&lume, &copy, "test.sms", "master system");
	save_states(&lume, &copy, "test.md", "mega drive");

	game_gear(&plain, &lume, "test.gg", "game gear");
	puts("game gear, a sprite two frames yes, two no");
	steady(&plain, &lume, "slow.gg", 0, "steady: one colour, the same on every frame, and no new trail");
	ghost(&plain, &lume, "slow.gg", 0, "ghost: the formula");
	steady(&plain, &lume, "slow.gg", 5, "steady with skipped frames: the rule on the frames drawn");
	system_option = "game gear";
	game_gear(&plain, &lume, "test.sms", "master system game on a game gear");

	system_option = "game gear";
	gg_extra = "enabled";
	record(&plain, "test.gg", "disabled");
	lcd = "blend";
	wrong = blended(&lume, "test.gg", 0, &mixed);
	check(!wrong && mixed, "extended screen: blend");
	gg_extra = NULL;
	system_option = NULL;
	ntsc = "composite";
	record(&plain, "test.gg", "disabled");
	wrong = blended(&lume, "test.gg", 0, &mixed);
	printf("     NTSC filter: %ux%u\n", reference[0].width, reference[0].height);
	check(!wrong && mixed, "with the NTSC filter: blend");
	ntsc = NULL;

	other_system(&plain, &lume, "test.md", "mega drive");
	other_system(&plain, &lume, "test.sms", "master system");

	changes_in_play(&plain, &lume);

	printf("%d failures\n", failures);
	return failures != 0;
}
