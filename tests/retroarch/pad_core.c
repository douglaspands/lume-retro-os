/* A core for pads.py that writes down what RetroArch gives it: the pad type of each port and the
 * values of its options when they come, and on every frame the buttons and the sticks. */
#include <stdio.h>
#include <stdlib.h>
#include <string.h>
#include <libretro.h>

static retro_environment_t env;
static retro_video_refresh_t video;
static retro_audio_sample_batch_t audio;
static retro_input_poll_t poll_input;
static retro_input_state_t state;
static unsigned type[2] = { 1, 1 }, frame;
static FILE *out;
static unsigned short picture[16 * 16];

/* the options of the emulators in tests/fixtures/pad-keys.txt, and one that no profile names */
static const struct retro_variable options[] = {
	{ "picodrive_input1", "Input 1; 3 button pad|6 button pad|None" },
	{ "picodrive_input2", "Input 2; 3 button pad|6 button pad|None" },
	{ "pce_fast_default_joypad_type_p1", "Pad 1; 2 Buttons|6 Buttons" },
	{ "pce_fast_default_joypad_type_p2", "Pad 2; 2 Buttons|6 Buttons" },
	{ "parallel-n64-alt-map", "Alternative map; disabled|enabled" },
	{ "probe_other", "Other; one|two" },
	{ NULL, NULL } };

static void read_options(void)
{
	const struct retro_variable *o;
	for (o = options; o->key; o++) {
		struct retro_variable v = { o->key, NULL };
		env(RETRO_ENVIRONMENT_GET_VARIABLE, &v);
		fprintf(out, "option %s=%s\n", o->key, v.value ? v.value : "(none)");
	}
	fflush(out);
}

void retro_set_environment(retro_environment_t f)
{
	static const struct retro_controller_description kinds[] = {
		{ "pad", 1 }, { "3 buttons", 257 }, { "6 buttons", 513 }, { "dualshock", 517 }, { "3d", 5 } };
	static const struct retro_controller_info ports[] = { { kinds, 5 }, { kinds, 5 }, { 0 } };
	env = f;
	env(RETRO_ENVIRONMENT_SET_CONTROLLER_INFO, (void *)ports);
	env(RETRO_ENVIRONMENT_SET_VARIABLES, (void *)options);
}
void retro_set_video_refresh(retro_video_refresh_t f) { video = f; }
void retro_set_audio_sample(retro_audio_sample_t f) { (void)f; }
void retro_set_audio_sample_batch(retro_audio_sample_batch_t f) { audio = f; }
void retro_set_input_poll(retro_input_poll_t f) { poll_input = f; }
void retro_set_input_state(retro_input_state_t f) { state = f; }
void retro_init(void)
{
	const char *p = getenv("PROBE_OUT");
	out = fopen(p ? p : "/dev/null", "w");
}
void retro_deinit(void) { if (out) fclose(out); out = NULL; }
unsigned retro_api_version(void) { return RETRO_API_VERSION; }
void retro_get_system_info(struct retro_system_info *i)
{
	memset(i, 0, sizeof(*i));
	i->library_name = "Pad Probe";
	i->library_version = "1";
	i->valid_extensions = "bin";
}
void retro_get_system_av_info(struct retro_system_av_info *i)
{
	memset(i, 0, sizeof(*i));
	i->geometry.base_width = i->geometry.max_width = i->geometry.base_height = i->geometry.max_height = 16;
	i->timing.fps = 60;
	i->timing.sample_rate = 48000;
}
void retro_set_controller_port_device(unsigned port, unsigned device)
{
	if (port >= 2)
		return;
	type[port] = device;
	fprintf(out, "type %u %u\n", port, device);
	fflush(out);
}
void retro_reset(void) { }
void retro_run(void)
{
	static short quiet[800 * 2];
	int i;
	unsigned bits = 0;
	poll_input();
	for (i = 0; i < 16; i++)
		bits |= (unsigned)(state(0, RETRO_DEVICE_JOYPAD, 0, i) != 0) << i;
	fprintf(out, "%u %x", frame++, bits);
	for (i = 0; i < 4; i++)
		fprintf(out, " %d", state(0, RETRO_DEVICE_ANALOG, i / 2, i % 2));
	fprintf(out, "\n");
	fflush(out);
	video(picture, 16, 16, 32);
	audio(quiet, 800);
}
size_t retro_serialize_size(void) { return 4; }
bool retro_serialize(void *d, size_t n) { (void)n; memcpy(d, &frame, 4); return true; }
bool retro_unserialize(const void *d, size_t n) { (void)n; memcpy(&frame, d, 4); return true; }
void retro_cheat_reset(void) { }
void retro_cheat_set(unsigned i, bool e, const char *c) { (void)i; (void)e; (void)c; }
bool retro_load_game(const struct retro_game_info *g) { (void)g; read_options(); return true; }
bool retro_load_game_special(unsigned t, const struct retro_game_info *g, size_t n) { (void)t; (void)g; (void)n; return false; }
void retro_unload_game(void) { }
unsigned retro_get_region(void) { return 0; }
void *retro_get_memory_data(unsigned i) { (void)i; return NULL; }
size_t retro_get_memory_size(unsigned i) { (void)i; return 0; }
