/* The slow screen of the Neo Geo Pocket and of the WonderSwan (0003-lume-lcd-ghosting.patch): with
 * the option on, every picture is half of the frame before it, pixel by pixel; with it off, the
 * core shows the frame alone. "steady" (0004-lume-steady-transparency.patch) also joins what is
 * there for two frames and not for two; "ghost" (lume-longer-trail.patch) mixes the four frames
 * before. The cartridges are made here: one changes the picture all
 * the time, the other every two frames.
 *
 *   lcd_test ngp|wswan <core> <copy of the same core>
 *
 * The copy runs with the option off and gives every frame of the game. Run by tests/lcd/run_tests.sh. */
#include <dlfcn.h>
#include <stdio.h>
#include <stdlib.h>
#include <string.h>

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

/* A program that counts in the red of the background colour, or one that changes it every two frames */
static void make_ngp(bool flicker)
{
	static const unsigned char two_frames[] = {
		0xf1, 0x00, 0x40, 0x00, 0x00,		/* LD (0x4000),0: the memory outlives a cartridge */
		0xf1, 0x18, 0x81, 0x00, 0x80,		/* LD (0x8118),0x80: background colour on */
		0xf1, 0x10, 0x80, 0xce, 0x66, 0xfa,	/* loop: BIT 6,(0x8010) ; JR Z: wait for the blank */
		0xc1, 0x00, 0x40, 0x61,			/* INC 1,(0x4000) */
		0xf1, 0x00, 0x40, 0xc9, 0x66, 0x07,	/* BIT 1,(0x4000) ; JR Z */
		0xf1, 0xe0, 0x83, 0x00, 0x0f, 0x68, 0x05,	/* LD (0x83E0),0x0F ; JR */
		0xf1, 0xe0, 0x83, 0x00, 0x00,		/* LD (0x83E0),0 */
		0xf1, 0x10, 0x80, 0xce, 0x6e, 0xfa,	/* BIT 6,(0x8010) ; JR NZ: and for its end */
		0x68, 0xdc,				/* JR loop */
	};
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
	if (flicker)
		memcpy(rom + 0x40, two_frames, sizeof(two_frames));
}

/* A program that counts in the shade of the background, or one that changes it every two frames */
static void make_wswan(bool flicker)
{
	static const unsigned char two_frames[] = {
		0xFC, 0xFA,				/* cld ; cli */
		0xE4, 0x02, 0x3C, 0x90, 0x75, 0xFA,	/* loop: in al,2 ; cmp al,144 ; jne: wait for the line */
		0x43, 0x88, 0xD8,			/* inc bx ; mov al,bl */
		0xD0, 0xE8, 0x24, 0x01, 0xF6, 0xD8,	/* shr al,1 ; and al,1 ; neg al */
		0xE6, 0x1C,				/* out 1C,al */
		0xE4, 0x02, 0x3C, 0x90, 0x74, 0xFA,	/* in al,2 ; cmp al,144 ; je: and for its end */
		0xEB, 0xE7,				/* jmp loop */
	};
	unsigned sum = 0, n;

	rom_size = 0x10000;
	rom_name = "test.ws";
	memset(rom, 0x90, rom_size);
	/* cld ; cli ; loop: inc bx ; mov al, bh ; out 1C, al ; jmp loop */
	memcpy(rom, "\xFC\xFA\x43\x88\xF8\xE6\x1C\xEB\xF9", 9);
	if (flicker)
		memcpy(rom, two_frames, sizeof(two_frames));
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

/* The value "steady" against the frames of the game; the frames after the first ones are all equal if
 * the game changes every two frames */
static void compare_steady(struct core *c, bool at_60hz, bool flicker, const char *what)
{
	static uint16_t previous[PIXELS];
	unsigned run, n, k, at = 0, wrong = 0, joined = 0, jumps = 0;

	for (run = 0; run < FRAMES; run++, at++) {
		at += at_60hz && run % 4 == 0;
		memcpy(previous, frame, sizeof(frame));
		c->run();
		for (n = 0; n < width * height; n++) {
			uint32_t f[REFERENCE_PAST];

			for (k = 0; k < REFERENCE_PAST; k++)
				f[k] = reference[at >= k ? at - k : 0][n];
			wrong += frame[n] != reference_steady(f, 16);
			joined += frame[n] != half(f[0], f[1]);
			jumps += run > 20 && frame[n] != previous[n];
		}
	}
	printf("     %u wrong pixels, %u joined, %u jump\n", wrong, joined, jumps);
	check(!wrong && (!flicker || (joined > 100000 && !jumps)), what);
}

/* The value "ghost" against the frames of the game */
static void compare_ghost(struct core *c, bool at_60hz, const char *what)
{
	unsigned run, n, k, at = 0, wrong = 0, mixed = 0;

	for (run = 0; run < FRAMES; run++, at++) {
		at += at_60hz && run % 4 == 0;
		c->run();
		for (n = 0; n < width * height; n++) {
			uint32_t f[REFERENCE_GHOST];

			for (k = 0; k < REFERENCE_GHOST; k++)
				f[k] = reference[at >= k ? at - k : 0][n];
			wrong += frame[n] != reference_ghost(f, 16);
			mixed += frame[n] != f[0];
		}
	}
	printf("     %u wrong pixels, %u mixed\n", wrong, mixed);
	check(!wrong && mixed > 100000, what);
}

/* The save state and the sound with the effect are the ones without it */
static void compare_states(struct core *off, struct core *on, const char *value, const char *what)
{
	unsigned run, wrong = 0, differ = 0;
	static uint16_t first[PIXELS];
	unsigned char *a, *b;
	uint64_t sounds[2] = { 0, 0 };
	size_t size;

	ghosting = "disabled";
	start(off);
	ghosting = value;
	start(on);
	size = off->serialize_size();
	a = calloc(1, size);
	b = calloc(1, size);
	for (run = 0; run < 60; run++) {
		sound = sounds[0];
		off->run();
		sounds[0] = sound;
		memcpy(first, frame, sizeof(frame));
		sound = sounds[1];
		on->run();
		sounds[1] = sound;
		differ += memcmp(first, frame, sizeof(frame)) != 0;
		wrong += !size || !off->serialize(a, size) || !on->serialize(b, size) || memcmp(a, b, size);
	}
	check(!wrong && differ > 30 && sounds[0] && sounds[0] == sounds[1], what);
	free(a);
	free(b);
	off->unload_game();
	off->deinit();
	on->unload_game();
	on->deinit();
}

/* Every frame of the game in reference[] */
static unsigned record(struct core *plain)
{
	unsigned n, changed = 0;

	ghosting = "disabled";
	mode_60hz = "disabled";
	start(plain);
	for (n = 0; n < FRAMES * 2; n++) {
		plain->run();
		memcpy(reference[n], frame, sizeof(frame));
		changed += n && memcmp(reference[n], reference[n - 1], sizeof(frame));
	}
	plain->unload_game();
	plain->deinit();
	return changed;
}

static void ghost(struct core *lume, bool at_60hz, const char *what)
{
	ghosting = "ghost";
	mode_60hz = at_60hz ? "enabled" : "disabled";
	start(lume);
	compare_ghost(lume, at_60hz, what);
	lume->unload_game();
	lume->deinit();
}

static void steady(struct core *lume, bool at_60hz, bool flicker, const char *what)
{
	ghosting = "steady";
	mode_60hz = at_60hz ? "enabled" : "disabled";
	start(lume);
	compare_steady(lume, at_60hz, flicker, what);
	lume->unload_game();
	lume->deinit();
}

int main(int argc, char **argv)
{
	static struct core lume, plain;
	bool wswan;
	unsigned turn, changed;

	if (argc != 4)
		return 2;
	wswan = !strcmp(argv[1], "wswan");
	open_core(&lume, argv[2]);
	open_core(&plain, argv[3]);
	(wswan ? make_wswan : make_ngp)(true);
	rotate = "landscape";
	mode_60hz = "disabled";
	compare_states(&plain, &lume, "steady", "steady: the save state and the sound are the same with and without it");
	compare_states(&plain, &lume, "ghost", "ghost: the save state and the sound are the same with and without it");

	for (turn = 0; turn < (wswan ? 2u : 1u); turn++) {
		rotate = turn ? "portrait" : "landscape";
		printf("%s\n", wswan ? rotate : "neo geo pocket");
		(wswan ? make_wswan : make_ngp)(true);
		changed = record(&plain);
		check(changed > FRAMES - 10 && changed < FRAMES + 10, "a cartridge that changes the picture every two frames");
		steady(&lume, false, true, "steady: one colour, the same on every frame");
		if (wswan)
			steady(&lume, true, true, "steady at 60 Hz: the same, with the frame that is not shown");
		ghost(&lume, false, "ghost: the four frames before, by the formula");
		if (wswan)
			ghost(&lume, true, "ghost at 60 Hz: the frame that is not shown is mixed too");

		(wswan ? make_wswan : make_ngp)(false);
		changed = record(&plain);
		check(changed > FRAMES, "the cartridge changes the picture on most frames");
		steady(&lume, false, false, "steady, a picture that is always new: the rule");
		if (wswan)
			steady(&lume, true, false, "steady at 60 Hz, always new: the rule");
		ghost(&lume, false, "ghost, a picture that is always new: the formula");

		ghosting = mode_60hz = "disabled";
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
	rotate = "landscape";
	record(&plain);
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
	/* from one effect to the other, the first picture is the frame alone too: off gives it at once */
	ghosting = "steady";
	updated = true;
	lume.run();
	check(frame[0] == reference[5][0], "from one effect to the other: the frame alone");
	lume.run();
	check(frame[0] == half(reference[6][0], reference[5][0]), "and then the frame before it counts");
	ghosting = "ghost";
	updated = true;
	lume.run();
	check(frame[0] == reference[7][0], "to the longer trail: the frame alone");
	lume.run();
	{
		uint32_t f[REFERENCE_GHOST] = { reference[8][0], reference[7][0], reference[7][0], reference[7][0],
						reference[7][0] };

		check(frame[0] == reference_ghost(f, 16), "and then the frames since the change count");
	}
	lume.unload_game();
	lume.deinit();

	printf("%d failures\n", failures);
	return failures != 0;
}
