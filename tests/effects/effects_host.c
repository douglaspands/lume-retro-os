/* Opens a libretro core, plays a game by itself and counts the screen effects of effects.h.
 *
 *   effects_host <core> <game> <output prefix> <seed> <frames> [option=value]...
 *
 * The player: Start, A and B until the picture answers to the pad, then a player that prefers to
 * walk right, jumps and fires. Every SEGMENT frames of play, and after every button of the titles,
 * the host tries the pad on a copy of the state (left against right): when the pictures differ, the
 * next frames count as "play", else as "other"
 * (titles, stories, attract mode, black screens). A menu that answers to left and right also passes,
 * so the pictures saved on the way have to be looked at. For a game that does not get into play:
 * player.script=START,-,A,... (one button every PRESS frames, first of all), player.mash=... (the
 * buttons of the titles), player.keys=... (the ones of play), player.hold=<button> and
 * player.blind=1 (never try on a copy of the state: after the script it is all "play").
 * player.start=0: no Start in play when the pad changes little, which may be a menu.
 *
 * Writes <prefix>.json and some pictures (PPM): <prefix>-pNNNNNN or -oNNNNNN every SNAPSHOT frames
 * (play or other), -alt1, -alt2 (the two frames of the largest alternation that is not a flash) and
 * -wide (the frame of 512 columns with the most detail). The JSON has no name of the game. */
#include <dlfcn.h>
#include <stdarg.h>
#include <stdio.h>

#include "libretro.h"

#include "effects.h"

#define CORE_FUNCTIONS(F) \
	F(void, set_environment, (retro_environment_t)) \
	F(void, set_video_refresh, (retro_video_refresh_t)) \
	F(void, set_audio_sample, (retro_audio_sample_t)) \
	F(void, set_audio_sample_batch, (retro_audio_sample_batch_t)) \
	F(void, set_input_poll, (retro_input_poll_t)) \
	F(void, set_input_state, (retro_input_state_t)) \
	F(void, set_controller_port_device, (unsigned, unsigned)) \
	F(void, init, (void)) \
	F(void, deinit, (void)) \
	F(void, run, (void)) \
	F(size_t, serialize_size, (void)) \
	F(bool, serialize, (void *, size_t)) \
	F(bool, unserialize, (const void *, size_t)) \
	F(bool, load_game, (const struct retro_game_info *)) \
	F(void, unload_game, (void))

static struct {
#define F(type, name, args) type (*name) args;
	CORE_FUNCTIONS(F)
#undef F
} core;

#define SEGMENT 300
#define PRESS 40
#define TRY_FRAMES 45
#define ANSWER 100		/* pixels that depend on the pad: less than half of a small sprite is chance */
#define SMALL_ANSWER 1200
#define SNAPSHOT 1200
#define RUNS_EVERY 20
#define PAD(name) (1u << RETRO_DEVICE_ID_JOYPAD_##name)

enum { OTHER, PLAY, PHASES };

static struct effects effects;
static struct counts counts[PHASES];
static uint32_t shown[MAX_PIXELS], right[MAX_PIXELS], alt_pair[2][MAX_PIXELS], wide_best[MAX_PIXELS];
static unsigned shown_w, shown_h, alt_w, alt_h, wide_h, best_alt, best_wide;
static enum retro_pixel_format format = RETRO_PIXEL_FORMAT_0RGB1555;
static unsigned pad, probe_frames[3];
static uint32_t noise;
static char **options;
static int option_count;
static const char *folder = "/tmp";

static bool environment(unsigned cmd, void *data)
{
	switch (cmd) {
	case RETRO_ENVIRONMENT_SET_PIXEL_FORMAT:
		format = *(const enum retro_pixel_format *)data;
		return true;
	case RETRO_ENVIRONMENT_GET_SYSTEM_DIRECTORY:
	case RETRO_ENVIRONMENT_GET_SAVE_DIRECTORY:
		*(const char **)data = folder;
		return true;
	case RETRO_ENVIRONMENT_GET_VARIABLE: {
		struct retro_variable *var = data;
		int n;

		var->value = NULL;
		for (n = 0; n < option_count; n++) {
			size_t length = strlen(var->key);

			if (!strncmp(options[n], var->key, length) && options[n][length] == '=')
				var->value = options[n] + length + 1;
		}
		return var->value != NULL;
	}
	}
	return false;
}

static void video(const void *data, unsigned w, unsigned h, size_t pitch)
{
	unsigned x, y;

	if (!data || !w || !h || w > MAX_W || h > MAX_H)
		return;		/* shown again */
	shown_w = w;
	shown_h = h;
	for (y = 0; y < h; y++) {
		const char *line = (const char *)data + y * pitch;
		uint32_t *to = shown + y * w;

		for (x = 0; x < w; x++) {
			unsigned p, r, g, b;

			if (format == RETRO_PIXEL_FORMAT_XRGB8888) {
				to[x] = ((const uint32_t *)line)[x] & 0xffffff;
				continue;
			}
			p = ((const uint16_t *)line)[x];
			if (format == RETRO_PIXEL_FORMAT_RGB565) {
				r = p >> 11;
				g = p >> 5 & 63;
				g = g << 2 | g >> 4;
			} else {
				r = p >> 10 & 31;
				g = p >> 5 & 31;
				g = g << 3 | g >> 2;
			}
			b = p & 31;
			to[x] = (r << 3 | r >> 2) << 16 | g << 8 | (b << 3 | b >> 2);
		}
	}
}

static void audio(int16_t left, int16_t r) { (void)left; (void)r; }
static size_t audio_batch(const int16_t *data, size_t count) { (void)data; return count; }
static void poll_input(void) { }
static int16_t input(unsigned port, unsigned device, unsigned index, unsigned id)
{
	(void)index;
	if (port || device != RETRO_DEVICE_JOYPAD)
		return 0;
	return id < 16 ? pad >> id & 1 : 0;
}

static unsigned roll(unsigned sides)
{
	noise ^= noise << 13;
	noise ^= noise >> 17;
	noise ^= noise << 5;
	return noise % sides;
}

static void picture(const char *prefix, const uint32_t *p, unsigned w, unsigned h, const char *tail, ...)
{
	char path[4096], name[64];
	va_list args;
	unsigned n;
	FILE *f;

	va_start(args, tail);
	vsnprintf(name, sizeof(name), tail, args);
	va_end(args);
	snprintf(path, sizeof(path), "%s-%s.ppm", prefix, name);
	f = fopen(path, "wb");
	if (!f) {
		perror(path);
		exit(2);
	}
	fprintf(f, "P6 %u %u 255\n", w, h);
	for (n = 0; n < w * h; n++) {
		const unsigned char rgb[] = { p[n] >> 16, p[n] >> 8, p[n] };

		fwrite(rgb, 3, 1, f);
	}
	fclose(f);
}

/* Does the picture depend on the pad? Tried on a copy of the state, which comes back at the end. */
static unsigned answers(void)
{
	static uint32_t kept[MAX_PIXELS];
	unsigned n, w = shown_w, h = shown_h, before = pad, differ = 0;
	size_t size = core.serialize_size();
	void *state = calloc(1, size + 1);
	bool same_size;

	memcpy(kept, shown, sizeof(kept));
	if (!state || !size || !core.serialize(state, size)) {
		free(state);
		return 0;
	}
	pad = PAD(RIGHT);
	for (n = 0; n < TRY_FRAMES; n++)
		core.run();
	memcpy(right, shown, sizeof(right));
	same_size = shown_w == w;
	core.unserialize(state, size);
	pad = PAD(LEFT);
	for (n = 0; n < TRY_FRAMES; n++)
		core.run();
	same_size = same_size && shown_w == w && shown_h == h;
	for (n = 0; same_size && n < w * h; n++)
		differ += shown[n] != right[n];
	core.unserialize(state, size);
	free(state);
	memcpy(shown, kept, sizeof(shown));
	shown_w = w;
	shown_h = h;
	pad = before;
	return differ;
}

/* The value of an option of the player, "player.<name>=...", or the default */
static const char *player_option(const char *name, const char *value)
{
	size_t length = strlen(name);
	int n;

	for (n = 0; n < option_count; n++)
		if (!strncmp(options[n], "player.", 7) && !strncmp(options[n] + 7, name, length) &&
		    options[n][7 + length] == '=')
			value = options[n] + 8 + length;
	return value;
}

/* The next button of a list "START,A,B"; *list goes to the one after it. "-" is no button. */
static unsigned next_button(const char **list)
{
	static const struct { const char *name; unsigned bit; } buttons[] = {
		{ "START", PAD(START) }, { "SELECT", PAD(SELECT) }, { "A", PAD(A) }, { "B", PAD(B) },
		{ "X", PAD(X) }, { "Y", PAD(Y) }, { "L", PAD(L) }, { "R", PAD(R) }, { "UP", PAD(UP) },
		{ "DOWN", PAD(DOWN) }, { "LEFT", PAD(LEFT) }, { "RIGHT", PAD(RIGHT) }, { "-", 0 },
	};
	size_t length = strcspn(*list, ","), n;
	unsigned bit = 0;

	for (n = 0; n < sizeof(buttons) / sizeof(*buttons); n++)
		if (strlen(buttons[n].name) == length && !strncmp(buttons[n].name, *list, length))
			bit = buttons[n].bit;
	*list += length + ((*list)[length] == ',');
	return bit;
}

static unsigned mash[16], keys[16], mash_count, key_count, hold;
static const char *script;

static void read_player(void)
{
	const char *list = player_option("mash", "START,B,START,A,START,Y");

	while (*list && mash_count < 16)
		mash[mash_count++] = next_button(&list);
	list = player_option("keys", "A,B,Y,X,B,Y,-,-");
	while (*list && key_count < 16)
		keys[key_count++] = next_button(&list);
	list = player_option("hold", "-");
	hold = next_button(&list);
	script = player_option("script", "");
}

static void press(int phase, unsigned frame)
{
	static unsigned way, action, at;

	if (phase == OTHER) {
		at += frame == 0;
		pad = frame < 6 ? mash[at % mash_count] : 0;
		return;
	}
	if (frame % 24 == 0) {
		unsigned n = roll(20);

		way = n < 11 ? PAD(RIGHT) : n < 14 ? PAD(LEFT) : n < 16 ? PAD(UP) :
		      n < 18 ? PAD(DOWN) : n < 19 ? PAD(RIGHT) | PAD(UP) : 0;
	}
	if (frame % 8 == 0)
		action = keys[roll(key_count)];
	pad = way | hold | (frame % 8 < 6 ? action : 0);
}

static void write_histogram(FILE *f, const uint64_t *bars)
{
	unsigned n;

	for (n = 0; n <= MAX_RUN; n++)
		fprintf(f, "%s%lu", n ? ", " : "[", (unsigned long)bars[n]);
	fputs("]", f);
}

static void write_json(const char *prefix, unsigned seed)
{
	static const char *const phases[] = { "other", "play" }, *const kinds[] = { "checker", "columns", "alone" };
	static const char *const contrasts[] = { "low", "high" };
	char path[4096];
	FILE *f;
	int phase, kind, contrast;

	snprintf(path, sizeof(path), "%s.json", prefix);
	f = fopen(path, "w");
	if (!f) {
		perror(path);
		exit(2);
	}
	fprintf(f, "{\"seed\": %u, \"probe_pseudo\": %u, \"probe_mode56\": %u, \"probe_interlace\": %u", seed,
		probe_frames[0], probe_frames[1], probe_frames[2]);
	for (phase = 0; phase < PHASES; phase++) {
		const struct counts *c = &counts[phase];

		fprintf(f, ",\n\"%s\": {", phases[phase]);
#define N(name) fprintf(f, "\"" #name "\": %lu, ", (unsigned long)c->name);
		N(frames) N(blank) N(still) N(wide) N(wide_detail) N(raw_alt_px) N(alt_px) N(motion_px) N(pair_px)
		N(moved_px) N(alt_frames_small) N(alt_frames_sprite) N(alt_frames_flash) N(pair_frames)
		N(run_frames) N(run_pixels_read)
#undef N
		for (kind = 0; kind < KINDS; kind++)
			for (contrast = 0; contrast < CONTRASTS; contrast++) {
				fprintf(f, "\n\"%s_%s\": ", kinds[kind], contrasts[contrast]);
				write_histogram(f, c->runs[kind][contrast]);
				fputs(",", f);
			}
		fputs("\n\"mesh\": ", f);
		write_histogram(f, c->mesh);
		fputs(",\n\"run_frames_with\": ", f);
		write_histogram(f, c->run_frames_with);
		fputs(",\n\"checker_frames_with\": ", f);
		write_histogram(f, c->checker_frames_with);
		fputs("}", f);
	}
	fputs("}\n", f);
	fclose(f);
}

int main(int argc, char **argv)
{
	struct retro_game_info game = { NULL, NULL, 0, NULL };
	unsigned n, seed, frames, next = 0, since = 0, script_button = 0;
	int phase = OTHER;
	bool try_start = false, blind, start_in_play;
	unsigned (*probe)(void);
	const char *prefix;
	void *handle, *data;
	long size;
	FILE *f;

	if (argc < 6) {
		fprintf(stderr, "usage: effects_host <core> <game> <prefix> <seed> <frames> [option=value]...\n");
		return 2;
	}
	handle = dlopen(argv[1], RTLD_NOW | RTLD_LOCAL);
	if (!handle) {
		fprintf(stderr, "%s\n", dlerror());
		return 2;
	}
#define F(type, name, args) *(void **)&core.name = dlsym(handle, "retro_" #name);
	CORE_FUNCTIONS(F)
#undef F
	*(void **)&probe = dlsym(handle, "retro_lume_probe");	/* only in the build of measure.sh */
	prefix = argv[3];
	seed = atoi(argv[4]);
	frames = atoi(argv[5]);
	options = argv + 6;
	option_count = argc - 6;
	noise = seed * 2654435761u | 1;
	read_player();
	blind = *player_option("blind", "0") == '1';
	start_in_play = *player_option("start", "1") == '1';

	f = fopen(argv[2], "rb");
	if (!f || fseek(f, 0, SEEK_END) || (size = ftell(f)) <= 0)
		return 2;
	rewind(f);
	data = malloc(size);
	if (!data || fread(data, size, 1, f) != 1)
		return 2;
	fclose(f);
	game.path = argv[2];
	game.data = data;
	game.size = size;

	core.set_environment(environment);
	core.set_video_refresh(video);
	core.set_audio_sample(audio);
	core.set_audio_sample_batch(audio_batch);
	core.set_input_poll(poll_input);
	core.set_input_state(input);
	core.init();
	if (!core.load_game(&game)) {
		fprintf(stderr, "%s: the game does not load\n", prefix);
		return 1;
	}
	core.set_controller_port_device(0, RETRO_DEVICE_JOYPAD);

	for (n = 0; n < frames; n++) {
		if (n >= next && *script) {
			/* the way in that this game asks for: one button after the other, untried */
			script_button = next_button(&script);
			next = n + PRESS;
			since = n;
		} else if (n >= next) {
			/* after every button of the titles: a Start more would pause the game that began */
			unsigned differ = !n ? 0 : blind ? shown_w * shown_h : answers();

			script_button = 0;
			phase = differ >= ANSWER ? PLAY : OTHER;
			/* so small a change may be the cursor of a menu: sometimes try to go on */
			try_start = phase == PLAY && differ < SMALL_ANSWER && roll(4) == 0 && start_in_play;
			next = n + (phase == PLAY && !try_start ? SEGMENT : PRESS);
			since = n;
		}
		if (script_button || *script)
			pad = n - since < 6 ? script_button : 0;
		else if (try_start)
			pad = n - since < 6 ? PAD(START) : 0;
		else
			press(phase, n - since);
		core.run();
		if (!shown_w)
			continue;
		if (probe) {
			unsigned bits = probe();

			probe_frames[0] += bits & 1;
			probe_frames[1] += bits >> 1 & 1;
			probe_frames[2] += bits >> 2 & 1;
		}
		effects_add(&effects, shown, shown_w, shown_h, n % RUNS_EVERY == 0, &counts[phase]);
		if (effects.last_alt > best_alt && !effects.last_flash) {
			best_alt = effects.last_alt;
			alt_w = shown_w;
			alt_h = shown_h;
			memcpy(alt_pair[0], effects_frame(&effects, 1), sizeof(alt_pair[0]));
			memcpy(alt_pair[1], effects_frame(&effects, 0), sizeof(alt_pair[1]));
		}
		if (effects.last_wide_detail > best_wide) {
			best_wide = effects.last_wide_detail;
			wide_h = shown_h;
			memcpy(wide_best, shown, sizeof(wide_best));
		}
		if (n && n % SNAPSHOT == 0)
			picture(prefix, shown, shown_w, shown_h, "%c%06u", phase == PLAY ? 'p' : 'o', n);
	}
	if (best_alt >= ALT_SPRITE) {
		picture(prefix, alt_pair[0], alt_w, alt_h, "alt1");
		picture(prefix, alt_pair[1], alt_w, alt_h, "alt2");
	}
	if (best_wide)
		picture(prefix, wide_best, 512, wide_h, "wide");
	write_json(prefix, seed);
	core.unload_game();
	core.deinit();
	return 0;
}
