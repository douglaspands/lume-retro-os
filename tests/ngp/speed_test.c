/* neogeo-pocket-core 2.4: 0005-lume-speed.patch changes nothing but the time. Writes what the core shows,
 * plays and saves, frame by frame, from many random moments: the timers, the tiles, the sprites and the
 * colours are changed inside a save state, which the core then loads and runs.
 *
 *   speed_test <core> <output> <seed>
 *
 * tests/ngp/run_tests.sh runs it with the patch and without it and compares the two outputs. */
#include <stdint.h>
#include <time.h>

#include "frontend.h"

#define ROUNDS 400
#define FRAMES 4

/* The clock of the console asks for the time of the PC: always the same one here */
time_t time(time_t *t)
{
	if (t)
		*t = 1000000000;
	return 1000000000;
}

static uint64_t hash = 14695981039346656037u;

static void add(const void *data, size_t size)
{
	for (const unsigned char *p = data; size--; p++)
		hash = (hash ^ *p) * 1099511628211u;
}

static void hash_video(const void *data, unsigned width, unsigned height, size_t pitch)
{
	for (unsigned y = 0; data && y < height; y++)
		add((const char *)data + y * pitch, width * 2);
}

static size_t hash_audio(const int16_t *data, size_t count)
{
	add(data, count * 4);
	return count;
}

static unsigned seed;

static unsigned next(void)
{
	seed = seed * 1103515245 + 12345;
	return seed >> 16 & 0x7fff;
}

/* A field of the state: the length of its name, the name, its size in 32 bits, the data */
static unsigned char *field(unsigned char *state, size_t size, const char *name, uint32_t *length)
{
	size_t n = strlen(name);

	for (size_t i = 0; i + n + 5 < size; i++)
		if (state[i] == n && !memcmp(state + i + 1, name, n)) {
			memcpy(length, state + i + 1 + n, 4);
			if (*length && i + n + 5 + *length <= size)
				return state + i + 5 + n;
		}
	printf("FAIL the state has no field %s\n", name);
	exit(1);
}

static void scramble(unsigned char *state, size_t size, const char *name, unsigned part)
{
	uint32_t length;
	unsigned char *data = field(state, size, name, &length);

	for (uint32_t i = 0; i < length; i++)
		if (next() % 100 < part)
			data[i] = next();
}

int main(int argc, char **argv)
{
	unsigned char *state, *start;
	size_t size;
	uint32_t length;
	FILE *f;

	if (argc != 4 || !open_core(argv[1]) || !(f = fopen(argv[2], "wb")))
		return 2;
	seed = atoi(argv[3]);
	core_set_video_refresh(hash_video);
	core_set_audio_sample_batch(hash_audio);
	if (!load_cartridge())
		return 1;
	run(30);
	size = core_serialize_size();
	start = malloc(size);
	state = malloc(size);
	if (!core_serialize(start, size))
		return 1;
	for (int round = 0; round < ROUNDS; round++) {
		uint32_t clocks[4];

		/* half of the rounds go on from where the last one ended */
		if (round & 1)
			core_serialize(state, size);
		else
			memcpy(state, start, size);
		scramble(state, size, "TRUN", 80);
		scramble(state, size, "T01MOD", 80);
		scramble(state, size, "T23MOD", 80);
		scramble(state, size, "TFFCR", 50);
		scramble(state, size, "timer", 50);
		scramble(state, size, "timer_threshold", 70);
		scramble(state, size, "CharacterRAM", 60);
		scramble(state, size, "ScrollVRAM", 60);
		scramble(state, size, "SpriteVRAM", 60);
		scramble(state, size, "ColorPaletteRAM", 60);
		for (int i = 0; i < 4; i++)
			clocks[i] = next() % 3000;
		memcpy(field(state, size, "timer_clock", &length), clocks, sizeof(clocks));
		if (!core_unserialize(state, size)) {
			puts("FAIL the state loads");
			return 1;
		}
		for (int n = 0; n < FRAMES; n++) {
			core_run();
			core_serialize(state, size);
			add(state, size);
			fwrite(&hash, sizeof(hash), 1, f);
		}
	}
	fclose(f);
	core_unload_game();
	core_deinit();
	return 0;
}
