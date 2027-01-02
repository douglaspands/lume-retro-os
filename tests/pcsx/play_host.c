/* Plays a game in a libretro core with fixed buttons and says what came out: play_host CORE GAME FRAMES SAVES [option=value]...
 *
 * Every STEP frames: the hash of all the pictures and of all the sound so far, the number of sound samples and
 * how many colours the last picture had (a black screen is no proof). Two builds of a core that do the same print
 * the same lines. Start, A and B are pressed in turns, then the pad: no saved state, no clock, nothing of chance. */
#include <dlfcn.h>
#include <stdarg.h>
#include <stdint.h>
#include <stdio.h>
#include <stdlib.h>
#include <string.h>

#include "libretro.h"

#define STEP 300

static char **options;
static int option_count;
static const char *folder;
static uint64_t picture = 14695981039346656037ull, sound = 14695981039346656037ull;
static unsigned long samples, frame, shown;
static enum retro_pixel_format format = RETRO_PIXEL_FORMAT_0RGB1555;
static unsigned colours;

static void hash(uint64_t *h, const void *data, size_t n)
{
	const uint8_t *p = data;

	while (n--)
		*h = (*h ^ *p++) * 1099511628211ull;
}

static void say(enum retro_log_level level, const char *f, ...)
{
	va_list a;

	if (level < RETRO_LOG_ERROR)
		return;
	va_start(a, f);
	vfprintf(stderr, f, a);
	va_end(a);
}

static bool environment(unsigned cmd, void *data)
{
	switch (cmd) {
	case RETRO_ENVIRONMENT_GET_VARIABLE: {
		struct retro_variable *v = data;
		size_t n = strlen(v->key);

		v->value = NULL;
		for (int i = 0; i < option_count; i++)
			if (!strncmp(options[i], v->key, n) && options[i][n] == '=')
				v->value = options[i] + n + 1;
		return v->value != NULL;
	}
	case RETRO_ENVIRONMENT_SET_PIXEL_FORMAT:
		format = *(const enum retro_pixel_format *)data;
		return true;
	case RETRO_ENVIRONMENT_GET_SYSTEM_DIRECTORY:
	case RETRO_ENVIRONMENT_GET_SAVE_DIRECTORY:
		*(const char **)data = folder;
		return true;
	case RETRO_ENVIRONMENT_GET_CAN_DUPE:
		*(bool *)data = true;
		return true;
	case RETRO_ENVIRONMENT_GET_LOG_INTERFACE:
		((struct retro_log_callback *)data)->log = say;
		return true;
	case RETRO_ENVIRONMENT_SET_GEOMETRY:
	case RETRO_ENVIRONMENT_SET_SYSTEM_AV_INFO:
		return true;
	default:
		return false;
	}
}

static void video(const void *data, unsigned w, unsigned h, size_t pitch)
{
	size_t bytes = format == RETRO_PIXEL_FORMAT_XRGB8888 ? 4 : 2;
	static uint8_t seen[8192];

	hash(&picture, &w, sizeof w);
	hash(&picture, &h, sizeof h);
	if (!data)
		return;
	shown++;
	memset(seen, 0, sizeof seen);
	colours = 0;
	for (unsigned y = 0; y < h; y++) {
		const uint8_t *row = (const uint8_t *)data + y * pitch;

		hash(&picture, row, w * bytes);
		for (unsigned x = 0; x < w; x++) {
			unsigned c = row[x * bytes] | row[x * bytes + 1] << 8;

			colours += !(seen[c >> 3] >> (c & 7) & 1);
			seen[c >> 3] |= 1 << (c & 7);
		}
	}
}

static size_t batch(const int16_t *data, size_t frames)
{
	hash(&sound, data, frames * 4);
	samples += frames;
	return frames;
}

static void sample(int16_t l, int16_t r)
{
	int16_t both[2] = { l, r };

	batch(both, 1);
}

static void poll(void)
{
}

static int16_t state(unsigned port, unsigned device, unsigned index, unsigned id)
{
	static const unsigned menu[] = { RETRO_DEVICE_ID_JOYPAD_START, RETRO_DEVICE_ID_JOYPAD_B, RETRO_DEVICE_ID_JOYPAD_A };
	static const unsigned play[] = { RETRO_DEVICE_ID_JOYPAD_RIGHT, RETRO_DEVICE_ID_JOYPAD_UP, RETRO_DEVICE_ID_JOYPAD_B, RETRO_DEVICE_ID_JOYPAD_LEFT };
	unsigned turn = frame / 40;

	(void)index;
	if (port || device != RETRO_DEVICE_JOYPAD || id == RETRO_DEVICE_ID_JOYPAD_MASK || frame % 40 >= 8 + (frame > 3600) * 24)
		return 0;
	return id == (frame > 3600 && turn % 8 ? play[turn % 4] : menu[turn % 3]);
}

int main(int argc, char **argv)
{
	void *core;
	long frames;
	struct retro_game_info game = { 0 };

	if (argc < 5 || !(core = dlopen(argv[1], RTLD_NOW | RTLD_LOCAL))) {
		fprintf(stderr, "%s\n", argc < 5 ? "play_host CORE GAME FRAMES SAVES [option=value]..." : dlerror());
		return 2;
	}
	game.path = argv[2];
	frames = atol(argv[3]);
	folder = argv[4];
	options = argv + 5;
	option_count = argc - 5;
	((void (*)(retro_environment_t))dlsym(core, "retro_set_environment"))(environment);
	((void (*)(retro_video_refresh_t))dlsym(core, "retro_set_video_refresh"))(video);
	((void (*)(retro_audio_sample_t))dlsym(core, "retro_set_audio_sample"))(sample);
	((void (*)(retro_audio_sample_batch_t))dlsym(core, "retro_set_audio_sample_batch"))(batch);
	((void (*)(retro_input_poll_t))dlsym(core, "retro_set_input_poll"))(poll);
	((void (*)(retro_input_state_t))dlsym(core, "retro_set_input_state"))(state);
	((void (*)(void))dlsym(core, "retro_init"))();
	if (!((bool (*)(const struct retro_game_info *))dlsym(core, "retro_load_game"))(&game)) {
		fprintf(stderr, "the game did not load\n");
		return 1;
	}
	for (frame = 1; frame <= (unsigned long)frames; frame++) {
		((void (*)(void))dlsym(core, "retro_run"))();
		if (frame % STEP == 0) {
			printf("%lu picture %016llx sound %016llx samples %lu shown %lu colours %u\n", frame, (unsigned long long)picture,
			       (unsigned long long)sound, samples, shown, colours);
			fflush(stdout);
		}
	}
	((void (*)(void))dlsym(core, "retro_unload_game"))();
	((void (*)(void))dlsym(core, "retro_deinit"))();
	return 0;
}
