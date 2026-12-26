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
 * player.effect=<option>:<off>:<on>[:<on>] compares the values of an option of the core: the core is
 * loaded once for each, all get the same buttons, and only the picture of the first decides what the
 * player does. The pad is then tried on one more copy, so nothing disturbs the ones compared. Adds
 * "compare" to the JSON (compare.h) and the pictures -flick-<value>-1, -2 (the largest flicker
 * of a scene that does not scroll), -left-<value>-1, -2 (where the last value leaves the most of it) and -trail-<value>.
 * player.mix=1 is the same for a core without such an option: the pictures compared are made here
 * from the ones of the core (effects_mix): "mixed", every pixel, and "picked", only the ones that
 * alternate. Adds the pictures -sNNNNNN-1, -2 and -m (two frames in a row with flicker and, in white,
 * the pixels that flicker; one of these every SAMPLE frames at most), to see what it is that flickers.
 * player.system=<folder>: the system folder of the core.
 *
 * Writes <prefix>.json and some pictures (PPM): <prefix>-pNNNNNN or -oNNNNNN every SNAPSHOT frames
 * (play or other), -alt1, -alt2 (the two frames of the largest alternation that is not a flash) and
 * -wide (the frame of 512 columns with the most detail). The JSON has no name of the game. */
#include <dlfcn.h>
#include <stdarg.h>
#include <stdio.h>

#include "libretro.h"

#include "effects.h"

#include "compare.h"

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

#define MAX_VALUES 4

/* A copy of the core: the first one shows the picture as drawn */
static struct instance {
#define F(type, name, args) type (*name) args;
	CORE_FUNCTIONS(F)
#undef F
	const char *value;		/* of the option compared */
	char folder[64];
	uint32_t picture[MAX_PIXELS];
	unsigned w, h;
	enum retro_pixel_format format;
} instances[MAX_VALUES + 1], *now = instances;	/* the last one used: to try the pad */
#define core (*now)
#define shown now->picture
#define shown_w now->w
#define shown_h now->h

#define SEGMENT 300
#define PRESS 40
#define TRY_FRAMES 45
#define ANSWER 100		/* pixels that depend on the pad: less than half of a small sprite is chance */
#define SMALL_ANSWER 1200
#define SNAPSHOT 1200
#define SAMPLE 900
#define RUNS_EVERY 20
#define PAD(name) (1u << RETRO_DEVICE_ID_JOYPAD_##name)

enum { OTHER, PLAY, PHASES };

static struct effects effects;
static struct counts counts[PHASES];
static uint32_t right[MAX_PIXELS], alt_pair[2][MAX_PIXELS], wide_best[MAX_PIXELS];
static unsigned alt_w, alt_h, wide_h, best_alt, best_wide;
static unsigned pad, probe_frames[3];
static uint32_t noise;
static unsigned (*probe)(void);
static char **options;
static int option_count;
static const char *system_folder;
static char effect[256];		/* the option compared, or nothing */
static unsigned values, copies;	/* of the option; and of the core, but for the first */
static struct effects after[MAX_VALUES];	/* the pictures with each of the other values */
static struct comparison compared[MAX_VALUES];

static bool environment(unsigned cmd, void *data)
{
	switch (cmd) {
	case RETRO_ENVIRONMENT_SET_PIXEL_FORMAT:
		now->format = *(const enum retro_pixel_format *)data;
		return true;
	case RETRO_ENVIRONMENT_GET_SYSTEM_DIRECTORY:
		*(const char **)data = system_folder ? system_folder : now->folder;
		return true;
	case RETRO_ENVIRONMENT_GET_SAVE_DIRECTORY:
		*(const char **)data = now->folder;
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
		if (now->value && !strcmp(var->key, effect))
			var->value = now->value;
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

			if (now->format == RETRO_PIXEL_FORMAT_XRGB8888) {
				to[x] = ((const uint32_t *)line)[x] & 0xffffff;
				continue;
			}
			p = ((const uint16_t *)line)[x];
			if (now->format == RETRO_PIXEL_FORMAT_RGB565) {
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
	if (copies) {
		now = &instances[copies];
		core.unserialize(state, size);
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
	if (copies) {
		now = instances;
	} else {
		core.unserialize(state, size);
		memcpy(shown, kept, sizeof(kept));
		shown_w = w;
		shown_h = h;
	}
	free(state);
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
	if (values) {
		unsigned n;

		fputs(",\n\"compare\": {", f);
		for (n = 1; n < values; n++) {
			fprintf(f, "%s\n\"%s\": ", n > 1 ? "," : "", instances[n].value);
			comparison_write(f, &compared[n]);
		}
		fputs("}", f);
	}
	fputs("}\n", f);
	fclose(f);
}

/* player.effect=<option>:<off>:<on>...: how many copies, and the value of each */
static void read_effect(void)
{
	static char list[256];
	char *part;

	snprintf(list, sizeof(list), "%s", player_option("effect", ""));
	part = strtok(list, ":");
	if (!part && *player_option("mix", "0") == '1') {
		instances[values++].value = "disabled";
		instances[values++].value = "mixed";
		instances[values++].value = "picked";
	}
	if (!part)
		return;
	snprintf(effect, sizeof(effect), "%s", part);
	while ((part = strtok(NULL, ":")) && values < MAX_VALUES)
		instances[values++].value = part;
	instances[values].value = instances[0].value;
	copies = values;
}

/* A copy of the core of its own (the same file twice would be one core) with its own folder */
static bool open_core(const char *path, const struct retro_game_info *game)
{
	char name[96];
	static char buffer[1 << 16];
	size_t length;
	void *handle;
	FILE *from, *to;

	strcpy(now->folder, "/tmp/effects-XXXXXX");
	if (!mkdtemp(now->folder))
		return false;
	snprintf(name, sizeof(name), "%s/core.so", now->folder);
	from = fopen(path, "rb");
	to = fopen(name, "wb");
	if (!from || !to)
		return false;
	while ((length = fread(buffer, 1, sizeof(buffer), from)) > 0)
		fwrite(buffer, 1, length, to);
	fclose(from);
	if (fclose(to))
		return false;
	handle = dlopen(name, RTLD_NOW | RTLD_LOCAL);
	if (!handle) {
		fprintf(stderr, "%s\n", dlerror());
		return false;
	}
#define F(type, name, args) *(void **)&core.name = dlsym(handle, "retro_" #name);
	CORE_FUNCTIONS(F)
#undef F
	if (now == instances)
		*(void **)&probe = dlsym(handle, "retro_lume_probe");	/* only in the build of measure.sh */
	now->format = RETRO_PIXEL_FORMAT_0RGB1555;
	core.set_environment(environment);
	core.set_video_refresh(video);
	core.set_audio_sample(audio);
	core.set_audio_sample_batch(audio_batch);
	core.set_input_poll(poll_input);
	core.set_input_state(input);
	core.init();
	if (!core.load_game(game))
		return false;
	core.set_controller_port_device(0, RETRO_DEVICE_JOYPAD);
	return true;
}

/* The two last pictures of every value */
static void picture_pairs(const char *prefix, const char *name)
{
	unsigned n;

	for (n = 0; n < values; n++) {
		const struct effects *e = n ? &after[n] : &effects;

		picture(prefix, effects_frame(e, 1), e->w, e->h, "%s-%s-1", name, instances[n].value);
		picture(prefix, effects_frame(e, 0), e->w, e->h, "%s-%s-2", name, instances[n].value);
	}
}

/* The same frame on the other copies, and what their effect does to it */
static void compare(const char *prefix, bool play, unsigned frame)
{
	static uint8_t mask[MAX_PIXELS], mask_after[MAX_VALUES][MAX_PIXELS];
	static unsigned most, most_left, most_trail, sampled;
	unsigned n, flicker = 0, trail = 0, changed = 0, jumps = 0, size = instances[0].w * instances[0].h;

	if (play) {
		flicker = effects_flicker(&effects, mask);
	} else {
		memset(mask, 0, sizeof(mask));
		memset(mask_after, 0, sizeof(mask_after));
	}
	for (n = 1; n < values; n++) {
		now = &instances[n];
		if (copies) {
			core.run();
		} else {
			effects_mix(&effects, n == 2, shown);
			shown_w = effects.w;
			shown_h = effects.h;
		}
		effects_keep(&after[n], shown, shown_w, shown_h);
		if (play)
			trail = comparison_add(&compared[n], &effects, mask, flicker, &after[n],
					       effects_flicker(&after[n], mask_after[n]));
	}
	now = instances;
	if (!play || flicker > size / 2)
		return;
	if (!copies && flicker >= ALT_SPRITE && (!sampled || frame - sampled >= SAMPLE)) {
		static uint32_t marked[MAX_PIXELS];

		sampled = frame;
		for (n = 0; n < size; n++)
			marked[n] = mask[n] ? 0xffffff : 0;
		picture(prefix, marked, effects.w, effects.h, "s%06u-m", frame);
		picture(prefix, effects_frame(&effects, 1), effects.w, effects.h, "s%06u-1", frame);
		picture(prefix, effects_frame(&effects, 0), effects.w, effects.h, "s%06u-2", frame);
	}
	/* a scene where most of what changes is the flicker, not one that scrolls */
	for (n = 0; flicker && n < size; n++) {
		if (effects_frame(&effects, 0)[n] != effects_frame(&effects, 1)[n]) {
			changed++;
			jumps += mask[n];
		}
	}
	if (jumps > most && jumps >= ALT_SPRITE && jumps >= changed / 2) {
		most = jumps;
		picture_pairs(prefix, "flick");
	}
	if (compared[values - 1].last_left > most_left && flicker >= ALT_SPRITE) {
		most_left = compared[values - 1].last_left;
		picture_pairs(prefix, "left");
	}
	if (trail > most_trail && trail < size / 2) {
		most_trail = trail;
		for (n = 0; n < values; n++)
			picture(prefix, instances[n].picture, shown_w, shown_h, "trail-%s", instances[n].value);
	}
}

int main(int argc, char **argv)
{
	struct retro_game_info game = { NULL, NULL, 0, NULL };
	unsigned n, seed, frames, next = 0, since = 0, script_button = 0;
	int phase = OTHER;
	bool try_start = false, blind, start_in_play;
	const char *prefix;
	void *data;
	long size;
	FILE *f;

	if (argc < 6) {
		fprintf(stderr, "usage: effects_host <core> <game> <prefix> <seed> <frames> [option=value]...\n");
		return 2;
	}
	prefix = argv[3];
	seed = atoi(argv[4]);
	frames = atoi(argv[5]);
	options = argv + 6;
	option_count = argc - 6;
	noise = seed * 2654435761u | 1;
	read_player();
	blind = *player_option("blind", "0") == '1';
	start_in_play = *player_option("start", "1") == '1';
	system_folder = player_option("system", NULL);
	read_effect();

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

	for (now = instances; now <= &instances[copies]; now++) {
		if (!open_core(argv[1], &game)) {
			fprintf(stderr, "%s: the game does not load\n", prefix);
			return 1;
		}
	}
	now = instances;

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
		if (values)
			compare(prefix, phase == PLAY, n);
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
	for (now = instances; now <= &instances[copies]; now++) {
		core.unload_game();
		core.deinit();
	}
	return 0;
}
