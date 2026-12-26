/* The slow screen of the Neo Geo Pocket and of the WonderSwan (0003-lume-lcd-ghosting.patch): with
 * the option on, every picture is half of the frame before it, pixel by pixel; with it off, the
 * core shows the frame alone. The cartridge is made here and changes the picture all the time.
 *
 *   lcd_test ngp|wswan <core> <copy of the same core>
 *
 * The copy runs with the option off and gives every frame of the game. Run by tests/lcd/run_tests.sh. */
#include <dlfcn.h>
#include <stdio.h>
#include <stdlib.h>
#include <string.h>

#include "libretro.h"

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
	F(void, unload_game, (void))

struct core {
#define F(type, name, args) type (*name) args;
	CORE_FUNCTIONS(F)
#undef F
};

#define FRAMES 400
#define PIXELS (224 * 144)

static uint16_t reference[FRAMES * 2][PIXELS], frame[PIXELS];
static unsigned width, height, frames;
static const char *ghosting, *mode_60hz, *rotate;
static bool updated;
static unsigned char rom[0x40000];
static size_t rom_size;
static const char *rom_name;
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

/* A program that counts in the red of the background colour */
static void make_ngp(void)
{
	static const unsigned char program[] = {
		0xf1, 0x18, 0x81, 0x00, 0x80,		/* LD (0x8118),0x80: background colour on */
		0xc1, 0xe0, 0x83, 0x61,			/* loop: INC 1,(0x83E0) */
		0x68, 0xfa,				/* JR loop */
	};

	rom_size = 0x40000;
	rom_name = "test.ngc";
	memcpy(rom, " LICENSED BY SNK CORPORATION", 28);
	rom[0x1c] = 0x40;
	rom[0x1e] = 0x20;
	rom[0x23] = 0x10;
	memcpy(rom + 0x24, "LUME TEST   ", 12);
	memcpy(rom + 0x40, program, sizeof(program));
}

/* A program that counts in the shade of the background */
static void make_wswan(void)
{
	unsigned sum = 0, n;

	rom_size = 0x10000;
	rom_name = "test.ws";
	memset(rom, 0x90, rom_size);
	/* cld ; cli ; loop: inc bx ; mov al, bh ; out 1C, al ; jmp loop */
	memcpy(rom, "\xFC\xFA\x43\x88\xF8\xE6\x1C\xEB\xF9", 9);
	memset(rom + rom_size - 16, 0, 16);
	memcpy(rom + rom_size - 16, "\xEA\x00\x00\x00\xF0", 5);
	rom[rom_size - 4] = 0x04;
	for (n = 0; n < rom_size - 2; n++)
		sum += rom[n];
	rom[rom_size - 2] = sum;
	rom[rom_size - 1] = sum >> 8;
}

static bool environment(unsigned cmd, void *data)
{
	switch (cmd) {
	case RETRO_ENVIRONMENT_SET_PIXEL_FORMAT:
		return *(const enum retro_pixel_format *)data == RETRO_PIXEL_FORMAT_RGB565;
	case RETRO_ENVIRONMENT_GET_SYSTEM_DIRECTORY:
	case RETRO_ENVIRONMENT_GET_SAVE_DIRECTORY:
		*(const char **)data = "/tmp";
		return true;
	case RETRO_ENVIRONMENT_GET_VARIABLE_UPDATE:
		*(bool *)data = updated;
		updated = false;
		return true;
	case RETRO_ENVIRONMENT_GET_VARIABLE: {
		struct retro_variable *var = data;

		var->value = NULL;
		if (strstr(var->key, "_lcd_ghosting"))
			var->value = ghosting;
		if (!strcmp(var->key, "wswan_60hz_mode"))
			var->value = mode_60hz;
		if (!strcmp(var->key, "wswan_rotate_display"))
			var->value = rotate;
		return var->value != NULL;
	}
	}
	return false;	/* no rotation by the frontend: the core turns the portrait picture */
}

static void video(const void *data, unsigned w, unsigned h, size_t pitch)
{
	unsigned y;

	frames++;
	if (!data || w * h > PIXELS)
		return;
	width = w;
	height = h;
	for (y = 0; y < h; y++)
		memcpy(frame + y * w, (const char *)data + y * pitch, w * 2);
}

static size_t audio(const int16_t *data, size_t count) { (void)data; return count; }
static void poll_input(void) { }
static int16_t input(unsigned port, unsigned device, unsigned index, unsigned id)
{
	(void)port; (void)device; (void)index; (void)id;
	return 0;
}

static void start(struct core *c)
{
	struct retro_game_info game = { rom_name, rom, rom_size, NULL };

	c->set_environment(environment);
	c->set_video_refresh(video);
	c->set_audio_sample_batch(audio);
	c->set_input_poll(poll_input);
	c->set_input_state(input);
	c->init();
	if (!c->load_game(&game)) {
		puts("FAIL the cartridge does not load");
		exit(1);
	}
}

/* Half of each color, a color at a time: not the arithmetic of the patch */
static uint16_t half(uint16_t a, uint16_t b)
{
	unsigned r = ((a >> 11) + (b >> 11)) / 2;
	unsigned g = ((a >> 5 & 63) + (b >> 5 & 63)) / 2;
	unsigned blue = ((a & 31) + (b & 31)) / 2;

	return r << 11 | g << 5 | blue;
}

/* Runs the core and counts the wrong pixels; at 60 Hz one run in four has two frames in it */
static void compare(struct core *c, bool on, bool at_60hz, const char *what)
{
	unsigned run, n, at = 0, wrong = 0, mixed = 0;

	for (run = 0; run < FRAMES; run++, at++) {
		at += at_60hz && run % 4 == 0;
		c->run();
		for (n = 0; n < width * height; n++) {
			uint16_t now = reference[at][n];
			uint16_t before = at && on ? reference[at - 1][n] : now;

			mixed += now != before;
			wrong += frame[n] != half(now, before);
		}
	}
	printf("     %u wrong pixels, %u mixed\n", wrong, mixed);
	check(!wrong && (mixed > 0) == on, what);
}

int main(int argc, char **argv)
{
	static struct core lume, plain;
	bool wswan;
	unsigned n, turn, changed = 0;

	if (argc != 4)
		return 2;
	wswan = !strcmp(argv[1], "wswan");
	open_core(&lume, argv[2]);
	open_core(&plain, argv[3]);
	(wswan ? make_wswan : make_ngp)();

	for (turn = 0; turn < (wswan ? 2u : 1u); turn++) {
		rotate = turn ? "portrait" : "landscape";
		printf("%s\n", wswan ? rotate : "neo geo pocket");
		ghosting = "disabled";
		mode_60hz = "disabled";
		start(&plain);
		for (n = 0; n < FRAMES * 2; n++) {
			plain.run();
			memcpy(reference[n], frame, sizeof(frame));
			changed += n && memcmp(reference[n], reference[n - 1], sizeof(frame));
		}
		plain.unload_game();
		plain.deinit();
		check(changed > FRAMES, "the cartridge changes the picture on most frames");

		start(&lume);
		compare(&lume, false, false, "off: the frame alone");
		lume.unload_game();
		lume.deinit();
		ghosting = "enabled";
		start(&lume);
		compare(&lume, true, false, "on: half of the frame before");
		lume.unload_game();
		lume.deinit();
		if (wswan) {
			mode_60hz = "enabled";
			start(&lume);
			compare(&lume, true, true, "on at 60 Hz: the frame that is not shown is mixed too");
			lume.unload_game();
			lume.deinit();
			ghosting = "disabled";
			start(&lume);
			compare(&lume, false, true, "off at 60 Hz: the frame alone");
			lume.unload_game();
			lume.deinit();
		}
	}

	/* Turned on and off in the middle of the game: the first picture is the frame alone */
	mode_60hz = "disabled";
	rotate = "landscape";
	ghosting = "disabled";
	start(&lume);
	lume.run();
	ghosting = "enabled";
	updated = true;
	lume.run();
	lume.run();
	ghosting = "disabled";
	updated = true;
	lume.run();
	ghosting = "enabled";
	updated = true;
	lume.run();
	check(frames > 0, "the option changes in the middle of the game");
	lume.unload_game();
	lume.deinit();

	printf("%d failures\n", failures);
	return failures != 0;
}
