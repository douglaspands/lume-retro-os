/* msx-core 3.3: the picture of the Lume patch (0004-lume-picture.patch). A cartridge of ours, over
 * C-BIOS, paints a whole MSX2 screen white with a black border: the frame the core delivers must
 * be all white, that is with no border and with no line of the game cut away, in the 256-pixel
 * and in the 512-pixel modes. The shape is always the one of a TV, 4:3. On the ColecoVision only
 * the size is checked. No proprietary file is needed: coleco.rom is a stand-in.
 *
 *   picture_test msx|coleco <system dir> <work dir>
 *
 * Run by tests/bluemsx/run_pad_test.sh in the builder. */
#include <math.h>
#include <stdio.h>
#include <stdlib.h>
#include <string.h>
#include <time.h>
#include <sys/mman.h>
#include <sys/wait.h>
#include <unistd.h>

#include "libretro.h"

#include "../flicker/reference.h"

/* at 0x4010: white on white, black border, screen mode at 0x4080, then rest */
static const unsigned char msx_code[] = {
	0x3E, 0x0F, 0x32, 0xE9, 0xF3,	/* ld a,15 ; ld (FORCLR),a */
	0x32, 0xEA, 0xF3,		/* ld (BAKCLR),a */
	0x3E, 0x01, 0x32, 0xEB, 0xF3,	/* ld a,1 ; ld (BDRCLR),a */
	0x3A, 0x80, 0x40,		/* ld a,(4080h) */
	0xCD, 0x5F, 0x00,		/* call CHGMOD */
	0xAF, 0xCD, 0xC3, 0x00,		/* xor a ; call CLS */
	0x18, 0xFE,			/* jr $ */
};
#define MODE_OFFSET 0x80
#define STATE_LIMIT (4 << 20)
#define WHITE_LIMIT 0xE71C	/* the top bits of each channel in RGB565 */

/* The clock of the core and the date in its save state: one time for every run */
time_t time(time_t *now)
{
	if (now)
		*now = 1000000000;
	return 1000000000;
}

static const char *system_dir, *work_dir, *overscan, *persistence;
static uint16_t frame[272 * 240];	/* the last one, if it is this small */
static bool options_updated;
static unsigned shown_w, shown_h, white, white_x0, white_y0;
static struct retro_game_geometry announced;
static int checks, failures;

static bool environment(unsigned cmd, void *data)
{
	switch (cmd) {
	case RETRO_ENVIRONMENT_GET_SYSTEM_DIRECTORY:
		*(const char **)data = system_dir;
		return true;
	case RETRO_ENVIRONMENT_GET_SAVE_DIRECTORY:
		*(const char **)data = work_dir;
		return true;
	case RETRO_ENVIRONMENT_SET_PIXEL_FORMAT:
		return true;
	case RETRO_ENVIRONMENT_GET_VARIABLE: {
		struct retro_variable *var = data;

		var->value = strcmp(var->key, "bluemsx_overscan") ? NULL : overscan;
		if (!strcmp(var->key, "bluemsx_tv_persistence"))
			var->value = persistence;
		return var->value != NULL;
	}
	case RETRO_ENVIRONMENT_GET_VARIABLE_UPDATE:
		*(bool *)data = options_updated;
		options_updated = false;
		return true;
	case RETRO_ENVIRONMENT_SET_GEOMETRY:
		announced = *(const struct retro_game_geometry *)data;
		return true;
	}
	return false;
}

static void video(const void *data, unsigned width, unsigned height, size_t pitch)
{
	unsigned x, y;

	shown_w = width;
	shown_h = height;
	white = 0;
	for (y = 0; y < height && width * height <= 272 * 240; y++)
		memcpy(frame + y * width, (const char *)data + y * pitch, width * 2);
	for (y = 0; y < height; y++)
		for (x = 0; x < width; x++) {
			uint16_t p = ((const uint16_t *)((const char *)data + y * pitch))[x];

			if ((p & WHITE_LIMIT) != WHITE_LIMIT)
				continue;
			if (!white++) {
				white_x0 = x;
				white_y0 = y;
			}
		}
}

static size_t audio(const int16_t *data, size_t frames) { (void)data; return frames; }
static void poll(void) { }
static int16_t input(unsigned port, unsigned device, unsigned index, unsigned id)
{
	(void)port; (void)device; (void)index; (void)id;
	return 0;
}

static void check(bool ok, const char *name, const char *what)
{
	checks++;
	if (ok)
		return;
	failures++;
	printf("FAIL %s: %s (shown %ux%u, white %u from %u,%u, announced %ux%u %.3f)\n", name, what, shown_w,
	       shown_h, white, white_x0, white_y0, announced.base_width, announced.base_height,
	       announced.aspect_ratio);
}

static void frames(int count)
{
	while (count--)
		retro_run();
}

static void write_file(const char *path, const unsigned char *data, size_t size)
{
	FILE *f = fopen(path, "wb");

	if (!f || fwrite(data, 1, size, f) != size || fclose(f)) {
		perror(path);
		exit(2);
	}
}

static void start(const char *game)
{
	struct retro_game_info info = { game, NULL, 0, NULL };
	struct retro_system_av_info av;

	retro_set_environment(environment);
	retro_set_video_refresh(video);
	retro_set_audio_sample_batch(audio);
	retro_set_input_poll(poll);
	retro_set_input_state(input);
	retro_init();
	if (!retro_load_game(&info)) {
		puts("FAIL the game does not load");
		exit(1);
	}
	retro_get_system_av_info(&av);
	announced = av.geometry;
}

static void set_overscan(const char *value)
{
	overscan = value;
	options_updated = true;
	frames(3);
}

static void size_is(const char *name, unsigned w, unsigned h, unsigned scale)
{
	check(shown_w == w * scale && shown_h == h, name, "the size of the frame");
	check(announced.base_width == w && announced.base_height == h, name, "the announced size");
	check(fabsf(announced.aspect_ratio - 4.0f / 3.0f) < 0.001f, name, "the shape is 4:3");
}

static void msx_mode(int mode, unsigned scale)
{
	static unsigned char rom[0x4000];
	char path[512], name[32];

	memset(rom, 0, sizeof(rom));
	memcpy(rom, "AB\x10\x40", 4);
	memcpy(rom + 0x10, msx_code, sizeof(msx_code));
	rom[MODE_OFFSET] = mode;
	if (mode == 8)		/* 8 bits per pixel, not the palette: all of them for white */
		rom[0x11] = 0xFF;
	snprintf(path, sizeof(path), "%s/picture%d.rom", work_dir, mode);
	write_file(path, rom, sizeof(rom));
	snprintf(name, sizeof(name), "screen %d", mode);

	overscan = NULL;	/* no value from the frontend: the default, auto */
	start(path);
	frames(900);
	size_is(name, 256, 212, scale);
	check(white == 256 * scale * 212, name, "the whole frame is the game's screen");
	set_overscan("disabled");
	size_is(name, 272, 240, scale);
	check(white == 256 * scale * 212, name, "with the border the screen is whole too");
	set_overscan("MSX2");
	size_is(name, 256, 212, scale);
	check(white == 256 * scale * 212, name, "MSX2 is the crop of auto");
	set_overscan("enabled");
	size_is(name, 256, 192, scale);
	check(white == 256 * scale * 192, name, "enabled keeps 192 lines, all of the screen");
	set_overscan("auto");
	size_is(name, 256, 212, scale);
	retro_unload_game();
	retro_deinit();
}

/* 0008-lume-tv-persistence.patch: the border changes colour all the time; with the option on each
 * picture is half of the frame before it, which a run with it off gives. */
static void tv_persistence(void)
{
	static const unsigned char code[] = {
		0x3E, 0x05, 0xCD, 0x5F, 0x00,	/* ld a,5 ; call CHGMOD */
		0xF3,				/* di */
		0x03, 0x78, 0xD3, 0x99,		/* loop: inc bc ; ld a,b ; out (99h),a */
		0x3E, 0x87, 0xD3, 0x99,		/* ld a,87h ; out (99h),a: the border */
		0x18, 0xF6,			/* jr loop */
	};
	static unsigned char rom[0x4000];
	static uint16_t alone[60][272 * 240];
	unsigned run, n, wrong = 0, mixed = 0;
	char path[512];

	memset(rom, 0, sizeof(rom));
	memcpy(rom, "AB\x10\x40", 4);
	memcpy(rom + 0x10, code, sizeof(code));
	snprintf(path, sizeof(path), "%s/persistence.rom", work_dir);
	write_file(path, rom, sizeof(rom));
	overscan = "disabled";
	persistence = "disabled";
	start(path);
	frames(840);
	for (run = 0; run < 60; run++) {
		frames(1);
		memcpy(alone[run], frame, sizeof(frame));
	}
	retro_unload_game();
	retro_deinit();
	persistence = "enabled";
	start(path);
	frames(841);
	for (run = 1; run < 60; run++) {
		frames(1);
		for (n = 0; n < 272 * 240; n++) {
			unsigned a = alone[run][n], b = alone[run - 1][n];
			unsigned half = ((a >> 11) + (b >> 11)) / 2 << 11
				| ((a >> 5 & 63) + (b >> 5 & 63)) / 2 << 5 | ((a & 31) + (b & 31)) / 2;

			mixed += a != b;
			wrong += frame[n] != half;
		}
	}
	printf("persistence: %u wrong pixels, %u mixed\n", wrong, mixed);
	check(mixed > 100000 && !wrong, "persistence", "each picture is half of the frame before it");
	retro_unload_game();
	retro_deinit();
	persistence = overscan = NULL;
}

/* 0009-lume-steady-transparency.patch: the border is white for two frames and black for two; with
 * "steady" it is one colour. The state is the one of the same frames without the effect. */
static void steady_transparency(void)
{
	static const unsigned char code[] = {
		0x3E, 0x05, 0xCD, 0x5F, 0x00,	/* ld a,5 ; call CHGMOD */
		0xFB,				/* ei */
		0x76, 0x04,			/* loop: halt ; inc b */
		0x3E, 0x01, 0xCB, 0x48,		/* ld a,1 ; bit 1,b */
		0x28, 0x02, 0x3E, 0x0F,		/* jr z,+2 ; ld a,15 */
		0xF3, 0xD3, 0x99,		/* di ; out (99h),a */
		0x3E, 0x87, 0xD3, 0x99, 0xFB,	/* ld a,87h ; out (99h),a ; ei: the border */
		0x18, 0xEC,			/* jr loop */
	};
	static unsigned char rom[0x4000];
	unsigned run, n, k, value, wrong = 0, joined = 0, jumps = 0, other_states = 0;
	struct run {
		uint16_t frames[60][272 * 240];
		size_t size;
		unsigned char states[60][STATE_LIMIT];
	} *runs = mmap(NULL, 2 * sizeof(*runs), PROT_READ | PROT_WRITE, MAP_SHARED | MAP_ANONYMOUS, -1, 0);
	char path[512];

	memset(rom, 0, sizeof(rom));
	memcpy(rom, "AB\x10\x40", 4);
	memcpy(rom + 0x10, code, sizeof(code));
	snprintf(path, sizeof(path), "%s/steady.rom", work_dir);
	write_file(path, rom, sizeof(rom));
	overscan = "disabled";
	/* each in a child of its own: a game leaves things in the memory of the core */
	for (value = 0; value < 2; value++) {
		int status = 1;
		pid_t child;

		fflush(stdout);
		child = fork();
		if (!child) {
			persistence = value ? "steady" : "disabled";
			start(path);
			frames(840);
			for (run = 0; run < 60; run++) {
				frames(1);
				memcpy(runs[value].frames[run], frame, sizeof(frame));
				runs[value].size = retro_serialize_size();
				if (!runs[value].size || runs[value].size > STATE_LIMIT ||
				    !retro_serialize(runs[value].states[run], runs[value].size))
					_exit(1);
			}
			_exit(0);
		}
		waitpid(child, &status, 0);
		check(!status, "steady", "the core runs and gives its state");
	}
	for (run = 0; run < 60; run++) {
		other_states += runs[0].size != runs[1].size ||
				memcmp(runs[0].states[run], runs[1].states[run], runs[0].size);
		for (n = 0; run >= REFERENCE_PAST && n < 272 * 240; n++) {
			uint32_t f[REFERENCE_PAST];
			uint16_t shown = runs[1].frames[run][n];

			for (k = 0; k < REFERENCE_PAST; k++)
				f[k] = runs[0].frames[run - k][n];
			wrong += shown != reference_steady(f, 16);
			joined += shown != reference_half(f[0], f[1], 16);
			/* a line may get its new colour a frame later: not two and two there */
			if (f[0] != f[2] && f[0] == f[4] && f[1] == f[5] && f[2] == f[6] && f[1] != f[3])
				jumps += shown != reference_half(f[0], f[2], 16);
		}
	}
	printf("steady: %u wrong pixels, %u joined, %u jump, %u states of %zu bytes differ\n", wrong, joined, jumps,
	       other_states, runs[0].size);
	check(joined > 100000 && !wrong, "steady", "every pixel follows the rule");
	check(!jumps, "steady", "two frames yes, two no: half of each, on every frame");
	check(!other_states, "steady", "the save state is the same with and without the effect");
	munmap(runs, 2 * sizeof(*runs));
	overscan = NULL;
}

static void coleco(void)
{
	static unsigned char bios[0x2000] = { 0xF3, 0x18, 0xFE }, game[0x4000] = { 0x55, 0xAA };
	char path[512];

	snprintf(path, sizeof(path), "%s/Machines/COL - ColecoVision/coleco.rom", system_dir);
	write_file(path, bios, sizeof(bios));
	snprintf(path, sizeof(path), "%s/picture.col", work_dir);
	write_file(path, game, sizeof(game));
	start(path);
	frames(10);
	size_is("ColecoVision", 256, 192, 1);
	set_overscan("disabled");
	size_is("ColecoVision, with the border", 272, 240, 1);
	set_overscan("auto");
	size_is("ColecoVision, back to auto", 256, 192, 1);
	retro_unload_game();
	retro_deinit();
}

int main(int argc, char **argv)
{
	if (argc != 4) {
		fprintf(stderr, "usage: picture_test msx|coleco <system dir> <work dir>\n");
		return 2;
	}
	system_dir = argv[2];
	work_dir = argv[3];
	if (!strcmp(argv[1], "msx")) {
		msx_mode(5, 1);
		msx_mode(8, 1);
		msx_mode(7, 2);
		tv_persistence();
		steady_transparency();
	} else {
		coleco();
	}
	printf("picture %s: %d checks, %d failure(s)\n", argv[1], checks, failures);
	return failures != 0;
}
