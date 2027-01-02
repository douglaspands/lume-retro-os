/* The dithering option inside a core (game-integrity-effects 2.3), the same test for Genesis Plus GX and
 * PicoDrive: every frame of the patched core is compared with the frame of the core without the patch,
 * as it is (option off, another system) or after the slow reference (option on). The programs that the
 * core runs, the boot program of the Sega CD and the disc are made here.
 *
 *   core_test <folder for the programs> <prefix of the options> <core without the patch> <core> [bench]
 *
 * Run by tests/dither/run_tests.sh. */
#include <dirent.h>
#include <dlfcn.h>
#include <stdio.h>
#include <sys/mman.h>
#include <sys/wait.h>
#include <time.h>
#include <unistd.h>

#include "libretro.h"
#include "pictures.h"
#include "reference.h"

#define CORE_FUNCTIONS(F) \
	F(void, set_environment, (retro_environment_t)) \
	F(void, set_video_refresh, (retro_video_refresh_t)) \
	F(void, set_audio_sample, (retro_audio_sample_t)) \
	F(void, set_audio_sample_batch, (retro_audio_sample_batch_t)) \
	F(void, set_input_poll, (retro_input_poll_t)) \
	F(void, set_input_state, (retro_input_state_t)) \
	F(void, init, (void)) \
	F(void, deinit, (void)) \
	F(void, run, (void)) \
	F(bool, load_game, (const struct retro_game_info *)) \
	F(void, unload_game, (void)) \
	F(size_t, serialize_size, (void)) \
	F(bool, serialize, (void *, size_t)) \
	F(bool, unserialize, (const void *, size_t))

struct core {
#define F(type, name, args) type (*name) args;
	CORE_FUNCTIONS(F)
#undef F
};

#define FRAMES 90
#define PIXELS (720 * 576)

struct picture {
	unsigned width, height;
	bool drawn;
	uint16_t px[PIXELS];
};

static struct picture shown, wanted, reference_frames[FRAMES];
static char dir[512], dither_key[80], prefix[64];
static struct { char key[80]; const char *value; } options[8];
static unsigned option_count, language;
static bool updated, video_enabled = true, video_known = true, keep_picture = true;
static const struct retro_core_options_v2 *local_options, *us_options;
static retro_audio_buffer_status_callback_t buffer_status;
static int failures;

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

/* --- programs --- */

static uint8_t rom[0x20000];
static size_t at;

static void word(unsigned v) { rom[at++] = v >> 8; rom[at++] = v; }
static void words(const uint16_t *v, int n) { while (n--) word(*v++); }
#define WORDS(...) do { const uint16_t w_[] = { __VA_ARGS__ }; words(w_, sizeof(w_) / 2); } while (0)

static void save(const char *name, const void *data, size_t size)
{
	char path[600];
	FILE *f;

	snprintf(path, sizeof(path), "%s/%s", dir, name);
	f = fopen(path, "wb");
	if (!f || fwrite(data, 1, size, f) != size || fclose(f)) {
		perror(path);
		exit(2);
	}
}

/* The areas as tiles (each different one once), 40 x 30 of them */
static uint8_t tiles[1024][32];
static uint16_t map[64 * 32];
static unsigned tile_count;

static void make_tiles(void)
{
	static uint8_t indexed[320 * 240];

	draw_areas(indexed, 320, 240);
	memset(tiles, 0, sizeof(tiles));
	memset(map, 0, sizeof(map));
	tile_count = 1;		/* 0: empty, for the other plane */
	for (int ty = 0; ty < 30; ty++)
		for (int tx = 0; tx < 40; tx++) {
			uint8_t t[32];
			unsigned n = 0;

			for (int y = 0; y < 8; y++)
				for (int x = 0; x < 8; x += 2)
					t[y * 4 + x / 2] = indexed[(ty * 8 + y) * 320 + tx * 8 + x] << 4 |
							   indexed[(ty * 8 + y) * 320 + tx * 8 + x + 1];
			while (n < tile_count && memcmp(tiles[n], t, 32))
				n++;
			if (n == tile_count)
				memcpy(tiles[tile_count++], t, 32);
			map[ty * 64 + tx] = n;
		}
	if (tile_count > 1024 * 45 / 64) {
		fprintf(stderr, "too many tiles: %u\n", tile_count);
		exit(2);
	}
}

enum { TILES = 0x4000, MAP = 0xC000, PALETTE = 0xD000, SCENES = 0x1000, CODE = 0x400 };

static void address(uint32_t a) { word(a >> 16); word(a); }

/* A 68000 program that shows a list of scenes: the registers of the VDP with the screen off, the
 * tiles, the map and the colours, the screen on, and some frames. base: where the cartridge is. */
static void make_md(const char *name, const char *country, const uint16_t scenes[][3], int count,
		    uint32_t base, bool is_32x)
{
	size_t loop, wait;

	make_tiles();
	memset(rom, 0, sizeof(rom));
	at = 0;
	address(0x00FFFE00);
	address(0x200);
	memset(rom + 0x100, ' ', 0x100);
	memcpy(rom + 0x100, "SEGA MEGA DRIVE ", 16);
	memcpy(rom + 0x120, "PATTERNS", 8);
	memset(rom + 0x1A0, 0, 0x10);
	memcpy(rom + 0x1F0, country, strlen(country));

	at = 0x200;
	WORDS(0x46FC, 0x2700);				/* move #0x2700,sr */
	if (is_32x) {
		/* The cartridge moves when the 32X goes on, so that part runs from the RAM */
		WORDS(0x41F9, 0x0000, 0x0300);		/* lea stub,a0 */
		WORDS(0x43F9, 0x00FF, 0x0000);		/* lea RAM,a1 */
		WORDS(0x700F, 0x32D8, 0x51C8, 0xFFFC);	/* moveq #15,d0 ; move.w (a0)+,(a1)+ ; dbra d0 */
		WORDS(0x4EF9, 0x00FF, 0x0000);		/* jmp RAM */
		at = 0x300;
		WORDS(0x33FC, 0x0001, 0x00A1, 0x5100);	/* move.w #1,adapter control: 32X on */
	}
	WORDS(0x4EF9);
	address(base + CODE);				/* jmp code */

	at = CODE;
	WORDS(0x41F9, 0x00C0, 0x0004, 0x43F9, 0x00C0, 0x0000);	/* lea control,a0 ; lea data,a1 */
	if (is_32x) {
		uint32_t frame = 0x840000, picture = base + 0x10000;

		WORDS(0x47F9);			/* lea colours,a3 ; lea 32X palette,a4 ; 256 of them */
		address(base + 0xD800);
		WORDS(0x49F9, 0x00A1, 0x5200, 0x303C, 0x00FF, 0x38DB, 0x51C8, 0xFFFC);
		WORDS(0x33FC, 0x0001, 0x00A1, 0x5180);	/* packed pixels */
		WORDS(0x49F9);				/* lea frame buffer,a4 */
		address(frame);
		WORDS(0x47F9);				/* lea picture,a3 */
		address(picture);
		WORDS(0x303C, 0x7FFF, 0x38DB, 0x51C8, 0xFFFC);	/* 64 KB */
		WORDS(0x33FC, 0x0001, 0x00A1, 0x518A);	/* show that buffer */
	}
	WORDS(0x45F9);					/* lea scenes,a2 */
	address(base + SCENES);
	loop = at;
	WORDS(0x301A, 0x6B00);				/* move.w (a2)+,d0 ; bmi end */
	wait = at;
	WORDS(0);
	WORDS(0x309A, 0x51C8, 0xFFFC);			/* move.w (a2)+,(a0) ; dbra d0 */
	WORDS(0x301A);					/* blocks: move.w (a2)+,d0 */
	WORDS(0x209A, 0x265A, 0x321A);			/* VDP command, source in a3, words in d1 */
	WORDS(0x329B, 0x51C9, 0xFFFC);			/* move.w (a3)+,(a1) ; dbra d1 */
	WORDS(0x51C8, 0xFFF2);				/* dbra d0,block */
	WORDS(0x309A);					/* the screen on */
	WORDS(0x301A);					/* frames: move.w (a2)+,d0 */
	WORDS(0x3410, 0x0242, 0x0008, 0x67F8);		/* wait for the vertical blank */
	WORDS(0x3410, 0x0242, 0x0008, 0x66F8);		/* and for its end */
	WORDS(0x51C8, 0xFFEE);
	WORDS(0x6000, (uint16_t)(loop - (at + 2)));	/* bra loop */
	rom[wait] = (at - wait) >> 8;
	rom[wait + 1] = at - wait;
	WORDS(0x60FE);					/* end: bra end */

	at = SCENES;
	for (int n = 0; n < count; n++) {
		const uint16_t regs[] = {
			0x8004, 0x8104 | (scenes[n][1] & 8), 0x8230, 0x8407, 0x855C, 0x8700, 0x8B00,
			0x8C00 | scenes[n][0], 0x8D2D, 0x8F02, 0x9001, 0x9100, 0x9200,
		};

		word(sizeof(regs) / 2 - 1);
		words(regs, sizeof(regs) / 2);
		if (is_32x) {				/* only the colours: the 32X draws */
			word(0);
		} else {
			word(2);
			address(0x40000000);		/* VRAM 0 */
			address(base + TILES);
			word(tile_count * 16 - 1);
			address(0x40000003);		/* VRAM 0xC000 */
			address(base + MAP);
			word(64 * 32 - 1);
		}
		address(0xC0000000);			/* CRAM 0 */
		address(base + PALETTE);
		word(COLOURS - 1);
		word(0x8144 | (scenes[n][1] & 8));
		word(scenes[n][2]);
	}
	word(0xFFFF);
	memcpy(rom + TILES, tiles, tile_count * 32);
	at = MAP;
	words(map, 64 * 32);
	at = PALETTE;
	words(md_palette, COLOURS);
	if (is_32x) {
		static uint8_t indexed[320 * 224];

		at = 0xD800;
		for (int i = 0; i < 256; i++) {		/* 0BBBBBGGGGGRRRRR */
			unsigned c = i < COLOURS ? md_palette[i] : 0;

			word((c >> 9 & 7) << 12 | (c >> 5 & 7) << 7 | (c >> 1 & 7) << 2);
		}
		draw_areas(indexed, 320, 224);
		for (int i = 0; i < 320 * 224; i++)	/* colour 0 shows the picture under it */
			indexed[i] += indexed[i] == BLACK ? DARK : 0;
		at = 0x10000;
		for (int y = 0; y < 256; y++)		/* the table of the lines: 203 fit */
			word(0x100 + (y % 203) * 160);
		memcpy(rom + at, indexed, 203 * 320);
	}
	save(name, rom, sizeof(rom));
}

/* A Master System or Game Gear program that fills the screen with a black and white mesh */
static void make_z80(const char *name)
{
	static const uint8_t regs[] = { 0x04, 0x80, 0x40, 0x81, 0xFF, 0x82, 0xFF, 0x85, 0xFB, 0x86, 0x00, 0x87,
					0x00, 0x88, 0x00, 0x89 };
	const uint8_t code[] = {
		0xF3, 0x21, 0x00, 0x01, 0x06, sizeof(regs), 0x0E, 0xBF, 0xED, 0xB3,	/* DI ; the registers */
		0xAF, 0xD3, 0xBF, 0x3E, 0x40, 0xD3, 0xBF,				/* VRAM 0 */
		0x21, 0x40, 0x01, 0x06, 32, 0x0E, 0xBE, 0xED, 0xB3,			/* tile 0 */
		0xAF, 0xD3, 0xBF, 0x3E, 0xC0, 0xD3, 0xBF,				/* the colours */
		0x21, 0x80, 0x01, 0x06, 32, 0x0E, 0xBE, 0xED, 0xB3,
		0x18, 0xFE,
	};

	memset(rom, 0, sizeof(rom));
	memcpy(rom, code, sizeof(code));
	memcpy(rom + 0x100, regs, sizeof(regs));
	for (int y = 0; y < 8; y++)
		rom[0x140 + y * 4] = y & 1 ? 0x55 : 0xAA;
	memset(rom + 0x182, 0xFF, 2);			/* colour 1: white (GG), and 2 and 3 on the SMS */
	rom[0x181] = strstr(name, ".gg") ? 0 : 0x3F;
	memcpy(rom + 0x7FF0, "TMR SEGA", 8);
	save(name, rom, 0x8000);
}

static void make_disc(void)
{
	static uint8_t disc[2048 * 400];

	memset(disc, 0, sizeof(disc));
	memset(disc + 0x100, ' ', 0x100);
	memcpy(disc, "SEGADISCSYSTEM  ", 16);
	memcpy(disc + 0x100, "SEGA MEGA DRIVE ", 16);
	memcpy(disc + 0x1F0, "U", 1);
	disc[0x20B] = 0x7A;				/* United States */
	save("test.iso", disc, sizeof(disc));
}

static void make_programs(void)
{
	/* register 12 (256 or 320 pixels, interlace), register 1 (240 lines), frames - 1 */
	static const uint16_t sizes[][3] = {
		{ 0x81, 0, 8 }, { 0x00, 0, 8 }, { 0x81, 0, 5 }, { 0x83, 0, 8 }, { 0x87, 0, 8 }, { 0x81, 0, 4 },
	};
	static const uint16_t pal[][3] = { { 0x81, 8, 8 }, { 0x00, 8, 8 }, { 0x81, 0, 8 } };
	static const uint16_t one[][3] = { { 0x81, 0, 8 } };

	make_md("test.md", "JUE", sizes, 6, 0, false);
	make_md("pal.md", "E", pal, 3, 0, false);
	make_md("test.32x", "JUE", one, 1, 0x880000, true);
	make_md("bios_CD_U.bin", "U", sizes, 6, 0, false);
	make_disc();
	make_z80("test.sms");
	make_z80("test.gg");
}

/* --- frontend --- */

/* PicoDrive writes to the log without asking if there is one */
static void no_log(enum retro_log_level level, const char *format, ...) { (void)level; (void)format; }

static void set(const char *key, const char *value)
{
	unsigned n = 0;
	char full[80];

	snprintf(full, sizeof(full), "%s_%s", prefix, key);
	while (n < option_count && strcmp(options[n].key, full))
		n++;
	if (n == option_count)
		option_count++;
	strcpy(options[n].key, full);
	options[n].value = value;
	updated = true;
}

static bool environment(unsigned cmd, void *data)
{
	switch (cmd) {
	case RETRO_ENVIRONMENT_GET_LOG_INTERFACE:
		((struct retro_log_callback *)data)->log = no_log;
		return true;
	case RETRO_ENVIRONMENT_SET_PIXEL_FORMAT:
		return *(const enum retro_pixel_format *)data == RETRO_PIXEL_FORMAT_RGB565;
	case RETRO_ENVIRONMENT_GET_SYSTEM_DIRECTORY:
	case RETRO_ENVIRONMENT_GET_SAVE_DIRECTORY:
		*(const char **)data = dir;
		return true;
	case RETRO_ENVIRONMENT_GET_VARIABLE_UPDATE:
		*(bool *)data = updated;
		updated = false;
		return true;
	case RETRO_ENVIRONMENT_GET_AUDIO_VIDEO_ENABLE:
		if (video_known)
			*(int *)data = video_enabled ? 3 : 2;
		return video_known;
	case RETRO_ENVIRONMENT_SET_AUDIO_BUFFER_STATUS_CALLBACK:
		buffer_status = data ? ((const struct retro_audio_buffer_status_callback *)data)->callback : NULL;
		return true;
	case RETRO_ENVIRONMENT_GET_CORE_OPTIONS_VERSION:
		*(unsigned *)data = 2;
		return true;
	case RETRO_ENVIRONMENT_GET_LANGUAGE:
		*(unsigned *)data = language;
		return true;
	case RETRO_ENVIRONMENT_SET_CORE_OPTIONS_V2_INTL:
		us_options = ((const struct retro_core_options_v2_intl *)data)->us;
		local_options = ((const struct retro_core_options_v2_intl *)data)->local;
		return true;
	case RETRO_ENVIRONMENT_GET_VARIABLE: {
		struct retro_variable *var = data;

		var->value = NULL;
		for (unsigned n = 0; n < option_count; n++)
			if (!strcmp(var->key, options[n].key))
				var->value = options[n].value;
		return var->value != NULL;
	}
	}
	return false;
}

static void video(const void *data, unsigned w, unsigned h, size_t pitch)
{
	shown.drawn = data != NULL;
	shown.width = w;
	shown.height = h;
	if (!data || !keep_picture)
		return;
	if (w * h > PIXELS) {
		puts("FAIL the picture is too big for the test");
		exit(1);
	}
	for (unsigned y = 0; y < h; y++)
		memcpy(shown.px + y * w, (const char *)data + y * pitch, w * 2);
}

static void audio(int16_t l, int16_t r) { (void)l; (void)r; }
static size_t audio_batch(const int16_t *data, size_t count) { (void)data; return count; }
static void poll_input(void) { }
static int16_t input(unsigned port, unsigned device, unsigned index, unsigned id)
{
	(void)port; (void)device; (void)index; (void)id;
	return 0;
}

static void start(struct core *c, const char *name)
{
	char path[600];
	struct retro_game_info game = { path, NULL, 0, NULL };
	static uint8_t data[sizeof(rom)];
	FILE *f;

	srand(1);	/* both cores start a game at a random moment of the frame */
	c->set_environment(environment);
	c->set_video_refresh(video);
	c->set_audio_sample(audio);
	c->set_audio_sample_batch(audio_batch);
	c->set_input_poll(poll_input);
	c->set_input_state(input);
	c->init();
	snprintf(path, sizeof(path), "%s/%s", dir, name);
	f = strstr(name, ".iso") ? NULL : fopen(path, "rb");
	if (f) {
		game.size = fread(data, 1, sizeof(data), f);
		game.data = data;
		fclose(f);
	}
	if (!c->load_game(&game)) {
		printf("FAIL %s does not load\n", name);
		exit(1);
	}
}

static unsigned most_threads, threads_left;

static unsigned threads(void)
{
	DIR *d = opendir("/proc/self/task");
	unsigned n = 0;

	for (struct dirent *e; d && (e = readdir(d));)
		n += e->d_name[0] != '.';
	if (d)
		closedir(d);
	return n;
}

/* The frontend unloads the code of the core after this: no thread of the filter may stay in it */
static void stop(struct core *c)
{
	unsigned now = threads();

	if (now > most_threads)
		most_threads = now;
	c->unload_game();
	c->deinit();
	for (int wait = 0; threads() > 1 && wait < 100; wait++) /* the kernel lists a thread a little after its end */
		usleep(10000);
	threads_left += threads() - 1;
}

/* --- checks --- */

/* The frames of the core without the patch. Returns how many pixels the filter must change. */
static unsigned record(struct core *plain, const char *name)
{
	unsigned changed = 0;

	start(plain, name);
	for (int n = 0; n < FRAMES; n++) {
		plain->run();
		reference_frames[n] = shown;
		changed += reference(shown.px, shown.width, shown.width, shown.height, wanted.px, NULL);
		changed += reference_gradient(wanted.px, shown.px, shown.width, shown.width, shown.height);
		changed += reference_columns(wanted.px, shown.px, shown.width, shown.width, shown.height);
	}
	stop(plain);
	return changed;
}

/* Is the picture shown the one of the frame n, joined or not? */
static bool right(int n, bool joined)
{
	const struct picture *r = &reference_frames[n];

	if (!shown.drawn || shown.width != r->width || shown.height != r->height)
		return false;
	if (joined) {
		reference(r->px, r->width, r->width, r->height, wanted.px, NULL);
		reference_gradient(wanted.px, r->px, r->width, r->width, r->height);
		reference_columns(wanted.px, r->px, r->width, r->width, r->height);
	} else
		memcpy(wanted.px, r->px, r->width * r->height * 2);
	return !memcmp(wanted.px, shown.px, r->width * r->height * 2);
}

static unsigned wrong_frames(struct core *c, const char *name, bool joined)
{
	unsigned wrong = 0;

	start(c, name);
	for (int n = 0; n < FRAMES; n++) {
		c->run();
		wrong += !right(n, joined);
	}
	stop(c);
	return wrong;
}

/* What the picture must have had: sizes seen, for the log */
static void sizes_seen(void)
{
	unsigned w = 0, h = 0;

	printf("     sizes:");
	for (int n = 0; n < FRAMES; n++)
		if (reference_frames[n].width != w || reference_frames[n].height != h)
			printf(" %ux%u", w = reference_frames[n].width, h = reference_frames[n].height);
	puts("");
}

static void system_case(struct core *plain, struct core *c, const char *name, const char *title, bool joined)
{
	char what[160];
	unsigned changed = record(plain, name), wrong;

	printf("%s\n     %u pixels of %u frames in a pattern to join\n", title, changed, FRAMES);
	sizes_seen();
	snprintf(what, sizeof(what), "%s: the program draws the patterns", title);
	check(changed > 20000, what);
	set("dither_blend", NULL);
	wrong = wrong_frames(c, name, joined);
	snprintf(what, sizeof(what), joined ? "%s: on when nobody set the option, as the reference (%u wrong)" :
		 "%s: untouched when nobody set the option (%u wrong)", title, wrong);
	check(!wrong, what);
	set("dither_blend", "enabled");
	wrong = wrong_frames(c, name, joined);
	snprintf(what, sizeof(what), "%s: enabled (%u wrong)", title, wrong);
	check(!wrong, what);
	set("dither_blend", "half");
	whole = false;
	wrong = wrong_frames(c, name, joined);
	whole = true;
	snprintf(what, sizeof(what), "%s: half (%u wrong)", title, wrong);
	check(!wrong, what);
	set("dither_blend", "disabled");
	wrong = wrong_frames(c, name, false);
	snprintf(what, sizeof(what), "%s: disabled, the picture of the core without the patch (%u wrong)", title, wrong);
	check(!wrong, what);
}

static void with_option(struct core *plain, struct core *c, const char *name, const char *key,
			const char *value, bool joined)
{
	char what[160];
	unsigned changed, wrong;

	set(key, value);
	changed = record(plain, name);
	set("dither_blend", "enabled");
	wrong = wrong_frames(c, name, joined);
	snprintf(what, sizeof(what), "%s, %s = %s: %s, %ux%u (%u pixels, %u wrong)", name, key, value,
		 joined ? "joined" : "untouched", reference_frames[8].width, reference_frames[8].height, changed, wrong);
	check(!wrong && (!joined || changed > 20000), what);
	sizes_seen();
	set(key, NULL);
}

/* Turned off and on during play, skipped frames, and frames that nobody sees */
static void during_play(struct core *plain, struct core *c, const char *name)
{
	unsigned wrong = 0, skipped = 0, hidden = 0;
	uint8_t *state;
	size_t size;

	record(plain, name);
	set("dither_blend", "enabled");
	start(c, name);
	for (int n = 0; n < FRAMES; n++) {
		bool on = n % 20 < 10;

		if (n % 10 == 0)
			set("dither_blend", on ? "enabled" : "disabled");
		c->run();
		wrong += !right(n, on);
	}
	stop(c);
	check(!wrong, "turned off and on during play");

	wrong = 0;
	set("dither_blend", "enabled");
	set("frameskip", "auto");
	start(c, name);
	for (int n = 0; n < FRAMES; n++) {
		if (buffer_status)
			buffer_status(true, 50, n % 3 == 2);
		c->run();
		skipped += !shown.drawn;
		wrong += shown.drawn && !right(n, true);
	}
	stop(c);
	set("frameskip", NULL);
	printf("     %u frames skipped, %u wrong\n", skipped, wrong);
	check(skipped > 10 && !wrong, "skipped frames stay NULL");

	/* what netplay does: a state, frames nobody sees, the state again */
	wrong = 0;
	start(c, name);
	size = c->serialize_size();
	state = calloc(1, size);
	for (int n = 0; n < FRAMES; n++) {
		if (n == 6) {
			wrong += !c->serialize(state, size);
			video_enabled = false;
			for (int i = 0; i < 2; i++) {
				c->run();
				hidden += !shown.drawn || right(n + i, false);
			}
			video_enabled = true;
			wrong += !c->unserialize(state, size);
		}
		c->run();
		wrong += !right(n, true);
	}
	stop(c);
	free(state);
	check(!wrong && hidden == 2, "frames run again with the video off are not filtered, and the next ones are right");
}

/* --- save states --- */

enum { PLAIN, OFF, ON, RUNS };
struct run { uint64_t state[FRAMES], picture[FRAMES]; size_t size; bool ok; };

static uint64_t hash(const void *data, size_t size)
{
	const uint8_t *p = data;
	uint64_t h = 0xCBF29CE484222325;

	while (size--)
		h = (h ^ *p++) * 0x100000001B3;
	return h;
}

/* In a child, forked before a core ran here: every run starts from the same memory */
static void state_run(struct core *c, const char *name, struct run *run)
{
	pid_t child;
	int status;

	fflush(stdout);
	child = fork();
	if (!child) {
		uint8_t *state;

		run->ok = true;
		start(c, name);
		run->size = c->serialize_size();
		state = calloc(1, run->size);
		for (int n = 0; n < FRAMES; n++) {
			c->run();
			memset(state, 0, run->size);
			run->ok = run->ok && c->serialize(state, run->size);
			run->state[n] = hash(state, run->size);
			run->picture[n] = hash(shown.px, shown.width * shown.height * 2);
		}
		_exit(0);
	}
	if (child < 0 || waitpid(child, &status, 0) != child || status)
		run->ok = false;
}

static void states(struct core *plain, struct core *c, const char *name, bool has_pointer)
{
	struct run *run = mmap(NULL, RUNS * sizeof(*run), PROT_READ | PROT_WRITE, MAP_SHARED | MAP_ANONYMOUS, -1, 0);
	unsigned pictures = 0, moving = 0;
	char what[160];

	state_run(plain, name, &run[PLAIN]);
	set("dither_blend", "disabled");
	state_run(c, name, &run[OFF]);
	set("dither_blend", "enabled");
	state_run(c, name, &run[ON]);
	for (int n = 0; n < FRAMES; n++) {
		pictures += run[ON].picture[n] != run[OFF].picture[n];
		moving += n && run[ON].state[n] != run[ON].state[n - 1];
	}
	snprintf(what, sizeof(what), "%s: the same save state on and off (%zu bytes, %u of %u pictures differ)", name,
		 run[ON].size, pictures, FRAMES);
	check(run[OFF].ok && run[ON].ok && run[ON].size == run[OFF].size && pictures > FRAMES / 2 && moving > FRAMES / 2 &&
	      !memcmp(run[ON].state, run[OFF].state, sizeof(run->state)), what);
	if (has_pointer) {
		/* where the library was loaded is in this state, without the patch too */
		printf("     %s: the state holds an address, not compared with the core without the patch\n", name);
	} else {
		snprintf(what, sizeof(what), "%s: and the one of the core without the patch", name);
		check(run[PLAIN].ok && run[PLAIN].size == run[ON].size &&
		      !memcmp(run[PLAIN].state, run[ON].state, sizeof(run->state)), what);
	}
	munmap(run, RUNS * sizeof(*run));
}

static const struct retro_core_option_v2_definition *find_option(const struct retro_core_options_v2 *o)
{
	for (const struct retro_core_option_v2_definition *d = o ? o->definitions : NULL; d && d->key; d++)
		if (!strcmp(d->key, dither_key))
			return d;
	return NULL;
}

static void texts(struct core *c)
{
	static const unsigned languages[] = { RETRO_LANGUAGE_PORTUGUESE_BRAZIL, RETRO_LANGUAGE_SPANISH };
	const struct retro_core_option_v2_definition *us, *local;

	for (int n = 0; n < 2; n++) {
		us_options = local_options = NULL;
		language = languages[n];
		c->set_environment(environment);
		us = find_option(us_options);
		local = find_option(local_options);
		check(us && !strcmp(us->default_value, "enabled") && !strcmp(us->category_key, "video") &&
		      !strcmp(us->values[0].value, "enabled") && !strcmp(us->values[1].value, "half") &&
		      !strcmp(us->values[2].value, "disabled") && !us->values[3].value,
		      "the option is offered, on by default");
		check(us && local && strcmp(us->desc, local->desc) && strcmp(us->info, local->info) &&
		      !strcmp(local->default_value, "enabled"), n ? "with text in Spanish" : "with text in Portuguese");
	}
	language = RETRO_LANGUAGE_ENGLISH;
}

/* Time of a whole frame of the core with the option off and on. The programs only wait, so the frame is
 * lighter than the one of a game and the share of the filter is larger. */
static double frame_time(struct core *c, const char *name, const char *value)
{
	double best = 1e9;

	set("dither_blend", value);
	start(c, name);
	for (int n = 0; n < 20; n++)
		c->run();
	keep_picture = false;
	for (int turn = 0; turn < 30; turn++) {
		struct timespec a, b;

		clock_gettime(CLOCK_MONOTONIC, &a);
		for (int n = 0; n < 40; n++)
			c->run();
		clock_gettime(CLOCK_MONOTONIC, &b);
		double t = ((b.tv_sec - a.tv_sec) * 1e6 + (b.tv_nsec - a.tv_nsec) / 1e3) / 40;
		best = t < best ? t : best;
	}
	keep_picture = true;
	stop(c);
	return best;
}

static void bench(struct core *c, const char *name)
{
	double off = frame_time(c, name, "disabled"), on = frame_time(c, name, "enabled");

	printf("     %-9s frame of the core %7.1f us, with the filter %7.1f us (+%.1f us, +%.1f%%)\n", name, off, on,
	       on - off, (on - off) * 100 / off);
}

int main(int argc, char **argv)
{
	static struct core plain, patched;
	bool pico;

	whole = true;	/* as the option is from the start */
	if (argc < 5)
		return 2;
	snprintf(dir, sizeof(dir), "%s", argv[1]);
	snprintf(prefix, sizeof(prefix), "%s", argv[2]);
	snprintf(dither_key, sizeof(dither_key), "%s_dither_blend", prefix);
	pico = !strcmp(prefix, "picodrive");
	open_core(&plain, argv[3]);
	open_core(&patched, argv[4]);
	make_programs();
	if (argc > 5) {
		bench(&patched, "test.md");
		if (pico)
			bench(&patched, "test.32x");
		return 0;
	}

	puts("save states");
	states(&plain, &patched, "test.md", false);
	states(&plain, &patched, "test.iso", !pico);
	if (pico)
		states(&plain, &patched, "test.32x", false);

	texts(&patched);
	system_case(&plain, &patched, "test.md", "mega drive", true);
	system_case(&plain, &patched, "pal.md", "mega drive, 240 lines", true);
	system_case(&plain, &patched, "test.iso", "sega cd", true);
	if (pico)
		system_case(&plain, &patched, "test.32x", "32x", true);
	system_case(&plain, &patched, "test.sms", "master system", !pico);
	system_case(&plain, &patched, "test.gg", "game gear", false);

	puts("other options");
	if (pico) {
		with_option(&plain, &patched, "test.md", "renderer", "accurate", true);
		with_option(&plain, &patched, "test.md", "renderer", "good", true);
		with_option(&plain, &patched, "test.md", "renderer", "fast", true);
		with_option(&plain, &patched, "test.32x", "renderer", "good", true);
		with_option(&plain, &patched, "test.32x", "renderer", "fast", true);
	} else {
		with_option(&plain, &patched, "test.md", "render", "double field", true);
		with_option(&plain, &patched, "test.md", "overscan", "full", true);
		with_option(&plain, &patched, "test.md", "blargg_ntsc_filter", "composite", false);
		with_option(&plain, &patched, "test.md", "blargg_ntsc_filter", "rgb", false);
	}
	puts("during play");
	during_play(&plain, &patched, "test.md");

	printf("     threads in a game: up to %u, left after it: %u\n", most_threads, threads_left);
	check(most_threads > 1 && !threads_left, "the threads of the filter end with the core");
	printf("%d failures\n", failures);
	return failures != 0;
}
