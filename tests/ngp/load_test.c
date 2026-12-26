/* neogeo-pocket-core 1.1: the core loads a cartridge and runs it. The test is a small libretro
 * frontend with a cartridge of its own, made here: a header and a program for the TLCS-900h that
 * paints the background and counts in RAM.
 *
 *   load_test <core>
 *
 * Run by tests/ngp/run_tests.sh. */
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
	F(void, unload_game, (void)) \
	F(void, get_system_av_info, (struct retro_system_av_info *)) \
	F(size_t, serialize_size, (void)) \
	F(bool, serialize, (void *, size_t)) \
	F(bool, unserialize, (const void *, size_t)) \
	F(void *, get_memory_data, (unsigned))

#define F(type, name, args) static type (*core_##name) args;
CORE_FUNCTIONS(F)
#undef F

#define WIDTH 160
#define HEIGHT 152
#define ROM_SIZE 0x10000
#define CODE_AT 0x40		/* the cartridge is at 0x200000 */
#define COUNTER 0x0000		/* 0x4000, the first byte of the work RAM */
#define RED 0xf800		/* RGB565 */

/* LD (0x8118),0x80		background colour on, entry 0 of its palette
 * LDW (0x83E0),0x000F		the entry is red, 0x0BGR
 * loop: INC 1,(0x4000) ; JR loop */
static const unsigned char program[] = {
	0xf1, 0x18, 0x81, 0x00, 0x80,
	0xf1, 0xe0, 0x83, 0x02, 0x0f, 0x00,
	0xc1, 0x00, 0x40, 0x61,
	0x68, 0xfa,
};

static unsigned char rom[ROM_SIZE];
static unsigned frames, wrong_pixels, audio_frames;
static int failures;

static void check(bool ok, const char *what)
{
	printf("%s %s\n", ok ? "ok  " : "FAIL", what);
	failures += !ok;
}

static void make_cartridge(void)
{
	memset(rom, 0, sizeof(rom));
	memcpy(rom, " LICENSED BY SNK CORPORATION", 28);
	rom[0x1c] = CODE_AT;	/* start address 0x00200040 */
	rom[0x1e] = 0x20;
	rom[0x23] = 0x10;	/* colour */
	memcpy(rom + 0x24, "LUME TEST   ", 12);
	memcpy(rom + CODE_AT, program, sizeof(program));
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
	}
	return false;
}

static void video(const void *data, unsigned width, unsigned height, size_t pitch)
{
	unsigned x, y;

	frames++;
	wrong_pixels = 0;
	if (!data || width != WIDTH || height != HEIGHT) {
		wrong_pixels = WIDTH * HEIGHT;
		return;
	}
	for (y = 0; y < height; y++)
		for (x = 0; x < width; x++)
			wrong_pixels += ((const uint16_t *)((const char *)data + y * pitch))[x] != RED;
}

static size_t audio(const int16_t *data, size_t count) { (void)data; audio_frames += count; return count; }
static void poll(void) { }
static int16_t input(unsigned port, unsigned device, unsigned index, unsigned id)
{
	(void)port; (void)device; (void)index; (void)id;
	return 0;
}

static void run(unsigned count)
{
	while (count--)
		core_run();
}

int main(int argc, char **argv)
{
	struct retro_system_av_info av;
	struct retro_game_info game = { "/tmp/load_test.ngc", rom, sizeof(rom), NULL };
	unsigned char *ram, before, *state;
	void *handle;
	size_t size;

	if (argc != 2) {
		fprintf(stderr, "usage: load_test <core>\n");
		return 2;
	}
	handle = dlopen(argv[1], RTLD_NOW | RTLD_LOCAL);
	if (!handle) {
		fprintf(stderr, "%s\n", dlerror());
		return 2;
	}
#define F(type, name, args) *(void **)&core_##name = dlsym(handle, "retro_" #name);
	CORE_FUNCTIONS(F)
#undef F

	make_cartridge();
	core_set_environment(environment);
	core_set_video_refresh(video);
	core_set_audio_sample_batch(audio);
	core_set_input_poll(poll);
	core_set_input_state(input);
	core_init();
	if (!core_load_game(&game)) {
		check(false, "the cartridge loads");
		return 1;
	}
	check(true, "the cartridge loads");
	core_get_system_av_info(&av);
	check(av.geometry.base_width == WIDTH && av.geometry.base_height == HEIGHT, "160x152");

	run(60);
	check(frames == 60 && audio_frames > 0, "60 frames with sound");
	check(wrong_pixels == 0, "the program paints the background");
	ram = core_get_memory_data(RETRO_MEMORY_SYSTEM_RAM);
	before = ram[COUNTER];
	run(1);
	check(ram[COUNTER] != before, "the program keeps running");

	size = core_serialize_size();
	state = malloc(size);
	check(size && core_serialize(state, size), "a save state is written");
	before = ram[COUNTER];
	run(1);
	check(core_unserialize(state, size) && ram[COUNTER] == before, "and it loads back");

	free(state);
	core_unload_game();
	core_deinit();
	return failures != 0;
}
