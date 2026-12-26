/* neogeo-pocket-core: what the C tests of the core share, a small libretro frontend and a cartridge
 * of its own, made here: a header and a program for the TLCS-900h that paints the background,
 * counts in RAM, shows a byte of the cartridge and writes one to its flash when asked to. */
#ifndef LUME_NGP_FRONTEND_H
#define LUME_NGP_FRONTEND_H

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
#define ROM_SIZE 0x40000
#define ROM_AT 0x200000		/* where the console sees the cartridge */
#define CODE_AT 0x40
#define RED 0xf800		/* RGB565 */

/* The work RAM, from 0x4000 */
#define COUNTER 0
#define FLASH_ASK 1		/* not 0: write FLASH_VALUE at FLASH_ADDRESS, then back to 0 */
#define FLASH_VALUE 2
#define FLASH_SEEN 3		/* the byte at FLASH_ADDRESS */
#define FLASH_ADDRESS 4		/* 32 bits, little endian */

static const unsigned char program[] = {
	0xf1, 0x18, 0x81, 0x00, 0x80,		/* LD (0x8118),0x80: background colour on, entry 0 */
	0xf1, 0xe0, 0x83, 0x02, 0x0f, 0x00,	/* LDW (0x83E0),0x000F: the entry is red, 0x0BGR */
	0xc1, 0x00, 0x40, 0x61,			/* loop: INC 1,(0x4000) */
	0xe1, 0x04, 0x40, 0x23,			/* LD XHL,(0x4004) */
	0x83, 0x21,				/* LD A,(XHL) */
	0xf1, 0x03, 0x40, 0x41,			/* LD (0x4003),A */
	0xc1, 0x01, 0x40, 0x3f, 0x00,		/* CP (0x4001),0 */
	0x66, 0xeb,				/* JR Z,loop */
	0xf2, 0xaa, 0x2a, 0x20, 0x00, 0xaa,	/* LD (0x202AAA),0xAA: the flash takes a write */
	0xc1, 0x02, 0x40, 0x21,			/* LD A,(0x4002) */
	0xe1, 0x04, 0x40, 0x23,			/* LD XHL,(0x4004) */
	0xb3, 0x41,				/* LD (XHL),A */
	0xf1, 0x01, 0x40, 0x00, 0x00,		/* LD (0x4001),0 */
	0x68, 0xd4,				/* JR loop */
};

static unsigned char rom[ROM_SIZE];
static const char *save_folder = "/tmp";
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
		*(const char **)data = save_folder;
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
static void poll_input(void) { }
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

static bool open_core(const char *path)
{
	void *handle = dlopen(path, RTLD_NOW | RTLD_LOCAL);

	if (!handle) {
		fprintf(stderr, "%s\n", dlerror());
		return false;
	}
#define F(type, name, args) *(void **)&core_##name = dlsym(handle, "retro_" #name);
	CORE_FUNCTIONS(F)
#undef F
	make_cartridge();
	core_set_environment(environment);
	core_set_video_refresh(video);
	core_set_audio_sample_batch(audio);
	core_set_input_poll(poll_input);
	core_set_input_state(input);
	core_init();
	return true;
}

static bool load_cartridge(void)
{
	struct retro_game_info game = { "/games/test.ngc", rom, sizeof(rom), NULL };

	return core_load_game(&game);
}

#endif
