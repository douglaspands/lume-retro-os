/* wonderswan-core 1.2: the orientation and the gamepad of 0001-lume-orientation.patch. The test is
 * a small libretro frontend with a cartridge of its own, made here: a program for the V30MZ that
 * draws a picture with no symmetry, lights the icons the test asks for and copies the three groups
 * of keys to RAM. Every frame is checked pixel by pixel against the orientation it should have.
 *
 *   orientation_test <core> <core without the Lume patches>
 *
 * The second core gives the save states of the upstream. Run by tests/wswan/run_tests.sh. */
#include <dlfcn.h>
#include <stdarg.h>
#include <stdio.h>
#include <stdlib.h>
#include <string.h>

#include "libretro.h"

/* ---- the cores ------------------------------------------------------------- */

#define CORE_FUNCTIONS(F) \
	F(void, set_environment, (retro_environment_t)) \
	F(void, set_video_refresh, (retro_video_refresh_t)) \
	F(void, set_audio_sample_batch, (retro_audio_sample_batch_t)) \
	F(void, set_input_poll, (retro_input_poll_t)) \
	F(void, set_input_state, (retro_input_state_t)) \
	F(void, init, (void)) \
	F(void, deinit, (void)) \
	F(void, reset, (void)) \
	F(void, run, (void)) \
	F(bool, load_game, (const struct retro_game_info *)) \
	F(void, unload_game, (void)) \
	F(void, get_system_av_info, (struct retro_system_av_info *)) \
	F(size_t, serialize_size, (void)) \
	F(bool, serialize, (void *, size_t)) \
	F(bool, unserialize, (const void *, size_t)) \
	F(void *, get_memory_data, (unsigned))

struct core {
#define F(type, name, args) type (*name) args;
	CORE_FUNCTIONS(F)
#undef F
};

static struct core lume, upstream, *core = &lume;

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

/* ---- the cartridge ----------------------------------------------------------- */

#define ROM_SIZE 0x10000
#define KEYS_X 0x1000		/* results in RAM */
#define KEYS_Y 0x1001
#define KEYS_BUTTONS 0x1002	/* Start 2, A 4, B 8 */
#define COUNTER 0x1003
#define ICONS 0x1010		/* the program copies it to port 15 */
#define VERTICAL 0x02
#define HORIZONTAL 0x04

static unsigned char rom[ROM_SIZE];
static unsigned rom_at;

static void code(const char *bytes, unsigned length)
{
	memcpy(rom + rom_at, bytes, length);
	rom_at += length;
}
#define CODE(bytes) code(bytes, sizeof(bytes) - 1)

static void out_port(int port, int value)
{
	char bytes[4] = { (char)0xB0, (char)value, (char)0xE6, (char)port };

	code(bytes, 4);
}

static void make_cartridge(bool tall, int icons)
{
	unsigned loop, sum = 0, n;

	memset(rom, 0x90, sizeof(rom));
	rom_at = 0;
	CODE("\xFC\xFA\x31\xC0\x8E\xD8\x8E\xC0\x8E\xD0");	/* cld ; cli ; ds = es = ss = 0 */
	CODE("\xC6\x06\x10\x10");				/* [ICONS] = icons */
	rom[rom_at++] = icons;
	CODE("\xBF\x10\x20\xB9\x10\x00\xB0\xFF\xF3\xAA");	/* tile 1 is solid */
	CODE("\xBF\x00\x08\xB9\x45\x00\xB8\x01\x00\xF3\xAB");	/* two rows of it and 5 more */
	out_port(0x1C, 0xF0);
	out_port(0x20, 0x00);
	out_port(0x21, 0x10);
	out_port(0x07, 0x01);
	out_port(0x00, 0x01);
	loop = rom_at;
	CODE("\xA0\x10\x10\xE6\x15");				/* port 15 = [ICONS] */
	out_port(0xB5, 0x20);
	CODE("\xE4\xB5\x24\x0F\xA2\x00\x10");			/* [KEYS_X] = in B5 & 0F */
	out_port(0xB5, 0x10);
	CODE("\xE4\xB5\x24\x0F\xA2\x01\x10");
	out_port(0xB5, 0x40);
	CODE("\xE4\xB5\x24\x0F\xA2\x02\x10");
	CODE("\xFE\x06\x03\x10\xEB");				/* inc [COUNTER] ; jmp loop */
	rom[rom_at] = loop - (rom_at + 1);

	memset(rom + ROM_SIZE - 16, 0, 16);
	memcpy(rom + ROM_SIZE - 16, "\xEA\x00\x00\x00\xF0", 5);
	rom[ROM_SIZE - 4] = 0x04 | tall;			/* 16 bit ROM, orientation */
	for (n = 0; n < ROM_SIZE - 2; n++)
		sum += rom[n];
	rom[ROM_SIZE - 2] = sum;
	rom[ROM_SIZE - 1] = sum >> 8;
}

/* ---- the frontend -------------------------------------------------------------- */

static bool can_rotate = true;		/* the answer to SET_ROTATION */
static bool has_bitmasks = true;
static const char *rotate, *keymap;	/* the options; NULL: the default of the core */
static bool options_updated;
static struct retro_core_options_v2_intl options;
static int language;

static int16_t pad;
static int left_x, left_y, right_x, right_y;
static bool analog_requested;

static struct retro_game_geometry geometry;
static unsigned rotation;
static unsigned rotations_asked;
static struct retro_input_descriptor described[64];
static unsigned described_count;
static int shown;			/* 0 landscape, 1 portrait, -1 a wrong frame */
static char wrong[160];
static int failures, checks;

static void check(bool ok, const char *format, ...)
{
	va_list args;

	checks++;
	if (ok)
		return;
	failures++;
	printf("FAIL ");
	va_start(args, format);
	vprintf(format, args);
	va_end(args);
	putchar('\n');
}

static bool environment(unsigned cmd, void *data)
{
	switch (cmd) {
	case RETRO_ENVIRONMENT_SET_ROTATION:
		rotations_asked++;
		if (can_rotate)
			rotation = *(const unsigned *)data;
		return can_rotate;
	case RETRO_ENVIRONMENT_SET_GEOMETRY:
		geometry = *(const struct retro_game_geometry *)data;
		return true;
	case RETRO_ENVIRONMENT_SET_PIXEL_FORMAT:
		return *(const enum retro_pixel_format *)data == RETRO_PIXEL_FORMAT_RGB565;
	case RETRO_ENVIRONMENT_GET_INPUT_BITMASKS:
		return has_bitmasks;
	case RETRO_ENVIRONMENT_GET_CORE_OPTIONS_VERSION:
		*(unsigned *)data = 2;
		return true;
	case RETRO_ENVIRONMENT_GET_LANGUAGE:
		*(unsigned *)data = language;
		return true;
	case RETRO_ENVIRONMENT_SET_CORE_OPTIONS_V2_INTL:
		options = *(const struct retro_core_options_v2_intl *)data;
		return true;
	case RETRO_ENVIRONMENT_GET_VARIABLE: {
		struct retro_variable *var = data;
		const struct retro_core_option_v2_definition *o = options.us->definitions;

		while (o->key && strcmp(o->key, var->key))
			o++;
		var->value = o->key ? o->default_value : NULL;
		if (rotate && !strcmp(var->key, "wswan_rotate_display"))
			var->value = rotate;
		if (keymap && !strcmp(var->key, "wswan_rotate_keymap"))
			var->value = keymap;
		return var->value != NULL;
	}
	case RETRO_ENVIRONMENT_GET_VARIABLE_UPDATE:
		*(bool *)data = options_updated;
		options_updated = false;
		return true;
	case RETRO_ENVIRONMENT_SET_INPUT_DESCRIPTORS: {
		const struct retro_input_descriptor *d = data;

		for (described_count = 0; d[described_count].description; described_count++)
			described[described_count] = d[described_count];
		return true;
	}
	}
	return false;
}

/* The picture of the cartridge: solid where the tiles are */
static bool solid(unsigned x, unsigned y)
{
	return y < 16 || (y < 24 && x < 40);
}

/* What the player sees: the frame has the size, the pixels, the geometry and the rotation of one
 * orientation. A wrong one stays wrong until the test looks. */
static void video(const void *data, unsigned width, unsigned height, size_t pitch)
{
	bool tall = can_rotate ? rotation == 1 : width < height;
	bool turned = tall && !can_rotate;
	float aspect = tall ? 9.0f / 14.0f : 14.0f / 9.0f;
	unsigned x, y, bad = 0;
	uint16_t paper = 0;

	if (shown < 0)
		return;
	shown = tall;
	if (!data)
		return;
	if (width != (turned ? 144u : 224u) || height != (turned ? 224u : 144u)) {
		snprintf(wrong, sizeof(wrong), "a frame of %ux%u", width, height);
		shown = -1;
		return;
	}
	if (geometry.base_width != width || geometry.base_height != height
	    || geometry.aspect_ratio < aspect - 0.01f || geometry.aspect_ratio > aspect + 0.01f) {
		snprintf(wrong, sizeof(wrong), "geometry %ux%u, aspect %.3f for a frame of %ux%u",
			 geometry.base_width, geometry.base_height, geometry.aspect_ratio, width, height);
		shown = -1;
		return;
	}
#define PIXEL(x, y) (turned \
	? ((const uint16_t *)((const char *)data + (223 - (x)) * pitch))[y] \
	: ((const uint16_t *)((const char *)data + (y) * pitch))[x])
	paper = PIXEL(223, 143);
	for (y = 0; y < 144; y++)
		for (x = 0; x < 224; x++)
			bad += (PIXEL(x, y) != paper) != solid(x, y);
	if (bad) {
		snprintf(wrong, sizeof(wrong), "%u wrong pixels in %s", bad, tall ? "portrait" : "landscape");
		shown = -1;
	}
}

static size_t audio(const int16_t *data, size_t count) { (void)data; return count; }
static void poll(void) { }

/* As RetroArch 1.22 with input_analog_dpad_mode 1, the factory setting: the left stick is the
 * d-pad until the core asks for a stick, and never both */
static int16_t input(unsigned port, unsigned device, unsigned index, unsigned id)
{
	int16_t mask = pad;

	if (port)
		return 0;
	if (device == RETRO_DEVICE_ANALOG) {
		bool first = !analog_requested;

		analog_requested = true;
		if (first)
			return 0;
		if (index == RETRO_DEVICE_INDEX_ANALOG_LEFT)
			return id == RETRO_DEVICE_ID_ANALOG_X ? left_x : left_y;
		return id == RETRO_DEVICE_ID_ANALOG_X ? right_x : right_y;
	}
	if (device != RETRO_DEVICE_JOYPAD)
		return 0;
	if (!analog_requested) {
		mask |= left_y < -0x4000 ? 1 << RETRO_DEVICE_ID_JOYPAD_UP : 0;
		mask |= left_y > 0x4000 ? 1 << RETRO_DEVICE_ID_JOYPAD_DOWN : 0;
		mask |= left_x < -0x4000 ? 1 << RETRO_DEVICE_ID_JOYPAD_LEFT : 0;
		mask |= left_x > 0x4000 ? 1 << RETRO_DEVICE_ID_JOYPAD_RIGHT : 0;
	}
	if (id == RETRO_DEVICE_ID_JOYPAD_MASK)
		return has_bitmasks ? mask : 0;
	return (mask >> id) & 1;
}

/* ---- helpers -------------------------------------------------------------------- */

static unsigned char *ram;

static void load(bool tall, int icons)
{
	struct retro_game_info info = { "test.ws", rom, sizeof(rom), NULL };
	struct retro_system_av_info av;

	make_cartridge(tall, icons);
	described_count = 0;
	rotations_asked = 0;
	analog_requested = false;
	shown = 0;
	if (!core->load_game(&info)) {
		puts("FAIL the cartridge does not load");
		exit(1);
	}
	core->get_system_av_info(&av);
	geometry = av.geometry;
	ram = core->get_memory_data(RETRO_MEMORY_SYSTEM_RAM);
}

static void start(bool tall, int icons)
{
	core->set_environment(environment);
	core->set_video_refresh(video);
	core->set_audio_sample_batch(audio);
	core->set_input_poll(poll);
	core->set_input_state(input);
	core->init();
	load(tall, icons);
}

static void stop(void)
{
	core->unload_game();
	core->deinit();
	pad = 0;
	left_x = left_y = right_x = right_y = 0;
	rotate = keymap = NULL;
}

static void frames(int count)
{
	while (count--)
		core->run();
}

static void expect(bool tall, const char *format, ...)
{
	char label[160];
	va_list args;

	va_start(args, format);
	vsnprintf(label, sizeof(label), format, args);
	va_end(args);
	check(shown == tall, "%s, %s: want %s, got %s", can_rotate ? "frontend rotates" : "core rotates",
	      label, tall ? "portrait" : "landscape",
	      shown < 0 ? wrong : shown ? "portrait" : "landscape");
	shown = 0;
}

static void expect_keys(int x, int y, int buttons, const char *format, ...)
{
	char label[160];
	va_list args;

	va_start(args, format);
	vsnprintf(label, sizeof(label), format, args);
	va_end(args);
	check(ram[KEYS_X] == x && ram[KEYS_Y] == y && ram[KEYS_BUTTONS] == buttons,
	      "%s: want X %x Y %x buttons %x, got %x %x %x", label, x, y, buttons,
	      ram[KEYS_X], ram[KEYS_Y], ram[KEYS_BUTTONS]);
}

static void set_rotate(const char *value)
{
	rotate = value;
	options_updated = true;
	frames(1);
}

static void light(int icons)
{
	ram[ICONS] = icons;
	frames(3);
}

#define BIT(id) ((int16_t)(1 << RETRO_DEVICE_ID_JOYPAD_##id))
#define SELECT BIT(SELECT)

static void tap_select(void)
{
	pad = SELECT;
	frames(3);
	pad = 0;
	frames(3);
}

/* ---- the tests -------------------------------------------------------------------- */

static const char *const names[2] = { "landscape", "portrait" };

static void test_option(void)
{
	static const struct { int language; const char *label; } local[] = {
		{ RETRO_LANGUAGE_SPANISH, "Selección automática" },
		{ RETRO_LANGUAGE_PORTUGUESE_BRAZIL, "Automática" },
	};
	const struct retro_core_option_v2_definition *o;
	unsigned n;

	start(false, 0);
	o = options.us->definitions;
	while (strcmp(o->key, "wswan_rotate_display"))
		o++;
	check(!strcmp(o->default_value, "auto"), "the default of the option is auto");
	check(!strcmp(o->values[0].value, "auto") && !strcmp(o->values[1].value, "manual")
	      && !strcmp(o->values[2].value, "landscape") && o->values[3].value
	      && !strcmp(o->values[3].value, "portrait") && !o->values[4].value, "the values of the option");
	stop();
	for (n = 0; n < 2; n++) {
		language = local[n].language;
		start(false, 0);
		o = options.local->definitions;
		while (strcmp(o->key, "wswan_rotate_display"))
			o++;
		check(!strcmp(o->values[0].value, "auto") && !strcmp(o->values[0].label, local[n].label),
		      "the option in language %d", language);
		stop();
	}
	language = RETRO_LANGUAGE_ENGLISH;
}

static void test_footer(void)
{
	struct retro_system_av_info av;
	int tall;

	for (tall = 0; tall < 2; tall++) {
		start(tall, 0);
		core->get_system_av_info(&av);
		check((av.geometry.aspect_ratio < 1) == tall, "%s footer: the aspect before the first frame",
		      names[tall]);
		check((av.geometry.base_width < av.geometry.base_height) == (tall && !can_rotate),
		      "%s footer: the size before the first frame", names[tall]);
		check(av.geometry.max_width >= av.geometry.base_width
		      && av.geometry.max_height >= av.geometry.base_height, "%s footer: the maximum size", names[tall]);
		check(can_rotate ? rotation == (unsigned)tall : rotations_asked == 1,
		      "%s footer: the rotation before the first frame", names[tall]);
		frames(1);
		expect(tall, "%s footer, first frame", names[tall]);
		frames(20);
		expect(tall, "%s footer, later", names[tall]);
		check(ram[COUNTER] != 0, "the program runs");
		stop();
	}
}

struct key { const char *name; int16_t pad; int left_x, left_y, right_x, right_y; int x, y, buttons; };
#define FAR 32767
static const struct key keys[2][32] = {
	{
		{ "Up", BIT(UP), 0, 0, 0, 0, 1, 0, 0 },
		{ "Right", BIT(RIGHT), 0, 0, 0, 0, 2, 0, 0 },
		{ "Down", BIT(DOWN), 0, 0, 0, 0, 4, 0, 0 },
		{ "Left", BIT(LEFT), 0, 0, 0, 0, 8, 0, 0 },
		{ "R2", BIT(R2), 0, 0, 0, 0, 0, 1, 0 },
		{ "R1", BIT(R), 0, 0, 0, 0, 0, 2, 0 },
		{ "L2", BIT(L2), 0, 0, 0, 0, 0, 4, 0 },
		{ "L1", BIT(L), 0, 0, 0, 0, 0, 8, 0 },
		{ "Start", BIT(START), 0, 0, 0, 0, 0, 0, 2 },
		{ "A", BIT(A), 0, 0, 0, 0, 0, 0, 4 },
		{ "B", BIT(B), 0, 0, 0, 0, 0, 0, 8 },
		{ "X", BIT(X), 0, 0, 0, 0, 0, 0, 0 },
		{ "Y", BIT(Y), 0, 0, 0, 0, 0, 0, 0 },
		{ "L3", BIT(L3), 0, 0, 0, 0, 0, 0, 0 },
		{ "R3", BIT(R3), 0, 0, 0, 0, 0, 0, 0 },
		{ "right stick up", 0, 0, 0, 0, -FAR, 0, 1, 0 },
		{ "right stick right", 0, 0, 0, FAR, 0, 0, 2, 0 },
		{ "right stick down", 0, 0, 0, 0, FAR, 0, 4, 0 },
		{ "right stick left", 0, 0, 0, -FAR, 0, 0, 8, 0 },
		{ "right stick up and right", 0, 0, 0, 23000, -23000, 0, 3, 0 },
		{ "right stick near the centre", 0, 0, 0, 9000, -9000, 0, 0, 0 },
		{ "left stick up", 0, 0, -FAR, 0, 0, 1, 0, 0 },
		{ "left stick right", 0, FAR, 0, 0, 0, 2, 0, 0 },
		{ "left stick down", 0, 0, FAR, 0, 0, 4, 0, 0 },
		{ "left stick left", 0, -FAR, 0, 0, 0, 8, 0, 0 },
		{ "both sticks and A", BIT(A), 0, -FAR, FAR, 0, 1, 2, 4 },
	},
	{	/* seen by the player: the first key of a cursor is at the left, then up, right, down */
		{ "Left", BIT(LEFT), 0, 0, 0, 0, 0, 1, 0 },
		{ "Up", BIT(UP), 0, 0, 0, 0, 0, 2, 0 },
		{ "Right", BIT(RIGHT), 0, 0, 0, 0, 0, 4, 0 },
		{ "Down", BIT(DOWN), 0, 0, 0, 0, 0, 8, 0 },
		{ "Y", BIT(Y), 0, 0, 0, 0, 1, 0, 0 },
		{ "X", BIT(X), 0, 0, 0, 0, 2, 0, 0 },
		{ "A", BIT(A), 0, 0, 0, 0, 4, 0, 0 },
		{ "B", BIT(B), 0, 0, 0, 0, 8, 0, 0 },
		{ "Start", BIT(START), 0, 0, 0, 0, 0, 0, 2 },
		{ "L1", BIT(L), 0, 0, 0, 0, 0, 0, 4 },
		{ "R1", BIT(R), 0, 0, 0, 0, 0, 0, 8 },
		{ "L2", BIT(L2), 0, 0, 0, 0, 0, 0, 0 },
		{ "R2", BIT(R2), 0, 0, 0, 0, 0, 0, 0 },
		{ "L3", BIT(L3), 0, 0, 0, 0, 0, 0, 0 },
		{ "R3", BIT(R3), 0, 0, 0, 0, 0, 0, 0 },
		{ "right stick left", 0, 0, 0, -FAR, 0, 1, 0, 0 },
		{ "right stick up", 0, 0, 0, 0, -FAR, 2, 0, 0 },
		{ "right stick right", 0, 0, 0, FAR, 0, 4, 0, 0 },
		{ "right stick down", 0, 0, 0, 0, FAR, 8, 0, 0 },
		{ "right stick down and left", 0, 0, 0, -23000, 23000, 9, 0, 0 },
		{ "right stick near the centre", 0, 0, 0, 9000, -9000, 0, 0, 0 },
		{ "left stick left", 0, -FAR, 0, 0, 0, 0, 1, 0 },
		{ "left stick up", 0, 0, -FAR, 0, 0, 0, 2, 0 },
		{ "left stick right", 0, FAR, 0, 0, 0, 0, 4, 0 },
		{ "left stick down", 0, 0, FAR, 0, 0, 0, 8, 0 },
		{ "both sticks and L1", BIT(L), 0, -FAR, FAR, 0, 4, 2, 4 },
	}
};

static const struct { unsigned device, id; const char *text; } texts[2][15] = {
#define JOY(id) RETRO_DEVICE_JOYPAD, RETRO_DEVICE_ID_JOYPAD_##id
#define STICK(axis) RETRO_DEVICE_ANALOG, RETRO_DEVICE_ID_ANALOG_##axis
	{ { JOY(LEFT), "X Cursor Left" }, { JOY(UP), "X Cursor Up" }, { JOY(DOWN), "X Cursor Down" },
	  { JOY(RIGHT), "X Cursor Right" }, { JOY(L), "Y Cursor Left" }, { JOY(R2), "Y Cursor Up" },
	  { JOY(L2), "Y Cursor Down" }, { JOY(R), "Y Cursor Right" }, { JOY(A), "A" }, { JOY(B), "B" },
	  { JOY(START), "Start" }, { JOY(SELECT), "Rotate Screen" }, { STICK(X), "Y Cursor Left/Right" },
	  { STICK(Y), "Y Cursor Up/Down" } },
	{ { JOY(LEFT), "Y Cursor Left" }, { JOY(UP), "Y Cursor Up" }, { JOY(DOWN), "Y Cursor Down" },
	  { JOY(RIGHT), "Y Cursor Right" }, { JOY(Y), "X Cursor Left" }, { JOY(X), "X Cursor Up" },
	  { JOY(B), "X Cursor Down" }, { JOY(A), "X Cursor Right" }, { JOY(L), "A" }, { JOY(R), "B" },
	  { JOY(START), "Start" }, { JOY(SELECT), "Rotate Screen" }, { STICK(X), "X Cursor Left/Right" },
	  { STICK(Y), "X Cursor Up/Down" } },
};

static void check_texts(int map, const char *label)
{
	unsigned n, k, found;

	check(described_count == 14, "%s: %u descriptions", label, described_count);
	for (n = 0; n < 14; n++) {
		for (k = found = 0; k < described_count; k++)
			found += described[k].device == texts[map][n].device && described[k].id == texts[map][n].id
				&& described[k].index == (texts[map][n].device == RETRO_DEVICE_ANALOG
							  ? RETRO_DEVICE_INDEX_ANALOG_RIGHT : 0)
				&& !strcmp(described[k].description, texts[map][n].text);
		check(found == 1, "%s: \"%s\" is described", label, texts[map][n].text);
	}
}

static void check_buttons(int map, const char *label)
{
	const struct key *k;

	for (k = keys[map]; k->name; k++) {
		pad = k->pad;
		left_x = k->left_x, left_y = k->left_y, right_x = k->right_x, right_y = k->right_y;
		frames(3);
		expect_keys(k->x, k->y, k->buttons, "%s, %s", label, k->name);
		pad = 0;
		left_x = left_y = right_x = right_y = 0;
		frames(3);
		expect_keys(0, 0, 0, "%s, %s released", label, k->name);
	}
	check_texts(map, label);
}

static void test_buttons(void)
{
	int tall;

	for (tall = 0; tall < 2; tall++) {
		start(tall, 0);
		check_texts(tall, "descriptions before the first frame");
		frames(2);
		check_buttons(tall, names[tall]);
		expect(tall, "after every button");
		tap_select();
		check_buttons(!tall, tall ? "landscape by hand" : "portrait by hand");
		stop();

		has_bitmasks = false;
		start(tall, 0);
		frames(2);
		check_buttons(tall, tall ? "portrait, no bitmasks" : "landscape, no bitmasks");
		stop();
		has_bitmasks = true;

		/* the buttons of one orientation with the screen in the other */
		keymap = tall ? "disabled" : "enabled";
		start(tall, 0);
		frames(2);
		check_buttons(!tall, tall ? "landscape buttons in portrait" : "portrait buttons in landscape");
		expect(tall, "fixed buttons");
		stop();
	}
}

static void test_select(void)
{
	static const char *const modes[2] = { "auto", "manual" };
	int mode, tall;

	for (mode = 0; mode < 2; mode++)
		for (tall = 0; tall < 2; tall++) {
			bool first = tall && !mode;	/* manual starts in landscape */

			rotate = modes[mode];
			start(tall, 0);
			frames(3);
			expect(first, "%s, %s footer", rotate, names[tall]);
			pad = SELECT;
			frames(30);
			expect(first, "%s: Select held", rotate);
			expect_keys(0, 0, 0, "%s: Select reaches no key", rotate);
			pad = 0;
			frames(1);
			expect(!first, "%s: Select let go", rotate);
			frames(30);
			expect(!first, "%s: later", rotate);
			tap_select();
			shown = 0;
			frames(1);
			expect(first, "%s: Select again", rotate);

			/* with another button, in both orders and let go in both */
			pad = SELECT, frames(3);
			pad = SELECT | BIT(R), frames(3);
			pad = SELECT, frames(3);
			pad = 0, frames(3);
			expect(first, "%s: Select, then R1, R1 let go first", rotate);
			pad = SELECT, frames(3);
			pad = SELECT | BIT(R), frames(3);
			pad = BIT(R), frames(3);
			pad = 0, frames(3);
			expect(first, "%s: Select, then R1, Select let go first", rotate);
			pad = BIT(L), frames(3);
			pad = SELECT | BIT(L), frames(3);
			pad = BIT(L), frames(3);
			pad = 0, frames(3);
			expect(first, "%s: L1, then Select, Select let go first", rotate);
			pad = BIT(L), frames(3);
			pad = SELECT | BIT(L), frames(3);
			pad = SELECT, frames(3);
			pad = 0, frames(3);
			expect(first, "%s: L1, then Select, L1 let go first", rotate);
			tap_select();
			shown = 0;
			frames(1);
			expect(!first, "%s: Select alone after the combinations", rotate);
			stop();
		}

	/* held since before the game: not a request of this game */
	pad = SELECT;
	start(false, 0);
	frames(3);
	pad = 0;
	frames(3);
	expect(false, "Select held since before the game");
	stop();

	for (tall = 0; tall < 2; tall++) {
		rotate = names[tall];
		start(!tall, tall ? HORIZONTAL : VERTICAL);
		frames(3);
		expect(tall, "fixed in %s", rotate);
		tap_select();
		expect(tall, "fixed in %s, Select", rotate);
		stop();
	}
}

static void test_icons(void)
{
	int tall;

	for (tall = 0; tall < 2; tall++) {
		start(tall, 0);
		frames(3);
		light(0x39);
		expect(tall, "%s footer, the other icons", names[tall]);
		light(tall ? HORIZONTAL : VERTICAL);
		shown = 0;
		frames(1);
		expect(!tall, "%s footer, the other orientation lit", names[tall]);
		check_texts(!tall, "descriptions after the icons");
		pad = BIT(UP);
		frames(3);
		expect_keys(tall ? 1 : 0, tall ? 0 : 2, 0, "Up after the icons");
		pad = 0;
		light(0);
		expect(!tall, "%s footer, no icon lit", names[tall]);
		light(VERTICAL | 0x39);
		shown = 0;
		frames(1);
		expect(true, "vertical with other icons");
		light(VERTICAL | HORIZONTAL);
		shown = 0;
		frames(1);
		expect(false, "both icons: horizontal, as in ares");
		stop();

		/* lit by the game as it starts, against the footer */
		start(tall, tall ? HORIZONTAL : VERTICAL);
		frames(4);
		expect(!tall, "%s footer, the icons of the start win", names[tall]);
		stop();

		/* by hand: the icons have no say any more */
		start(tall, 0);
		frames(3);
		tap_select();
		shown = 0;
		light(tall ? VERTICAL : HORIZONTAL);
		light(0);
		expect(!tall, "%s footer, by hand, the icons of the footer", names[tall]);
		light(tall ? HORIZONTAL : VERTICAL);
		light(tall ? VERTICAL : HORIZONTAL);
		expect(!tall, "%s footer, by hand, the icons change", names[tall]);
		stop();
	}

	rotate = "manual";
	start(true, VERTICAL);
	frames(5);
	expect(false, "manual ignores the footer and the icons");
	stop();
}

static void test_option_changes(void)
{
	start(true, 0);
	frames(3);
	set_rotate("landscape");
	expect(false, "auto to landscape");
	set_rotate("auto");
	expect(true, "landscape to auto");
	set_rotate("manual");
	expect(true, "auto to manual stays");
	set_rotate("portrait");
	expect(true, "manual to portrait");
	set_rotate("manual");
	tap_select();
	shown = 0;
	frames(1);
	expect(false, "manual, by hand");
	set_rotate("auto");
	expect(true, "manual to auto gives it back to the game");
	tap_select();
	shown = 0;
	set_rotate("auto");
	frames(2);
	expect(false, "another option changes: by hand stays");
	/* the icons are followed even while the option is fixed */
	set_rotate("portrait");
	light(HORIZONTAL);
	expect(true, "portrait ignores the icons");
	light(0);
	set_rotate("auto");
	expect(false, "auto knows the icons lit meanwhile");
	stop();
}

static void test_reset(void)
{
	start(true, 0);
	frames(3);
	light(HORIZONTAL);
	core->reset();
	shown = 0;
	frames(3);
	expect(true, "reset goes back to the footer");
	tap_select();
	core->reset();
	shown = 0;
	frames(3);
	expect(false, "reset keeps the choice by hand");
	stop();
}

static void test_two_games(void)
{
	start(true, VERTICAL);
	frames(3);
	core->unload_game();
	load(false, 0);
	frames(3);
	expect(false, "a landscape game after a portrait one");
	tap_select();
	core->unload_game();
	load(false, 0);
	frames(1);
	expect(false, "a game after one rotated by hand");
	light(VERTICAL);
	shown = 0;
	frames(1);
	expect(true, "the icons rule again in the next game");
	core->unload_game();
	load(true, 0);
	frames(1);
	expect(true, "a portrait game after another");
	check_texts(1, "descriptions of the last game");
	stop();
}

/* ---- the save states --------------------------------------------------------------- */

static unsigned char *save(size_t *size)
{
	unsigned char *state;

	*size = core->serialize_size();
	state = malloc(*size);
	check(core->serialize(state, *size), "a state is saved");
	return state;
}

static void test_states(void)
{
	unsigned char *tall, *hand, *again, *old, *new;
	size_t size, hand_size, again_size, old_size;

	start(false, 0);
	size = core->serialize_size();
	frames(3);
	light(VERTICAL);
	tall = save(&size);
	light(HORIZONTAL);
	shown = 0;
	frames(1);
	expect(false, "before the state is loaded");
	check(core->unserialize(tall, size), "the state loads");
	again = save(&again_size);
	check(again_size == size && !memcmp(again, tall, size), "saved again before a frame, the state is the same");
	free(again);
	frames(1);
	expect(true, "the first frame after the state");
	check_texts(1, "descriptions after the state");
	light(0);
	tap_select();
	shown = 0;
	frames(1);
	expect(false, "by hand after the state");
	hand = save(&hand_size);
	check(hand_size == size && core->serialize_size() == size, "the size of the state never changes");
	core->reset();
	check(core->serialize_size() == size, "nor with a reset");
	stop();

	/* the state in a new session, with the icons against it */
	start(true, 0);
	check(core->serialize_size() == size, "nor in another session");
	check(core->unserialize(hand, size), "the state by hand loads in a new session");
	frames(1);
	expect(false, "a state rotated by hand in a new session");
	light(VERTICAL);
	expect(false, "and it is still by hand");
	stop();
	start(false, 0);
	core->unserialize(tall, size);
	frames(1);
	expect(true, "a portrait state in a new session, before any frame");
	stop();

	/* a fixed option wins over the state; manual takes its orientation */
	rotate = "landscape";
	start(false, 0);
	core->unserialize(tall, size);
	frames(2);
	expect(false, "fixed in landscape, a portrait state");
	stop();
	rotate = "manual";
	start(false, 0);
	core->unserialize(tall, size);
	frames(2);
	expect(true, "manual, a portrait state");
	tap_select();
	again = save(&again_size);
	tap_select();
	core->unserialize(again, size);
	shown = 0;
	frames(1);
	expect(false, "manual, back to landscape by a state");
	free(again);
	stop();

	/* the same frames from the same state give the same state */
	start(false, 0);
	frames(1);	/* Select counts from the second frame of a session on */
	core->unserialize(tall, size);
	pad = SELECT;
	frames(2);
	pad = 0;
	frames(4);
	expect(false, "by hand before the rewind");
	again = save(&again_size);
	core->unserialize(tall, size);
	pad = SELECT;
	frames(2);
	pad = 0;
	frames(4);
	new = save(&again_size);
	check(!memcmp(again, new, size), "a rewind gives the same state");
	free(again);
	free(new);
	stop();

	/* a state of the upstream core: the orientation stays, and its icons rule in auto */
	core = &upstream;
	start(false, 0);
	frames(5);
	ram[0x2100] = 0x5A;
	old = save(&old_size);
	light(VERTICAL);
	new = save(&old_size);
	stop();
	core = &lume;
	start(true, 0);
	frames(3);
	ram[0x2100] = 0;
	check(core->unserialize(old, old_size), "a state of the upstream core loads");
	check(ram[0x2100] == 0x5A, "and it is applied");
	frames(2);
	expect(true, "a state of the upstream core leaves the orientation");
	tap_select();
	core->unserialize(new, old_size);
	shown = 0;
	frames(2);
	expect(false, "by hand stays with a state of the upstream core");
	stop();
	start(false, 0);
	core->unserialize(new, old_size);
	frames(2);
	expect(true, "the icons in a state of the upstream core");
	stop();
	free(old);
	free(new);

	/* and the other way round */
	core = &upstream;
	start(false, 0);
	check(core->unserialize(tall, size), "the upstream core loads a state of this one");
	stop();
	core = &lume;
	free(tall);
	free(hand);
}

int main(int argc, char **argv)
{
	int n;

	if (argc != 3) {
		fprintf(stderr, "usage: orientation_test <core> <core without the Lume patches>\n");
		return 2;
	}
	open_core(&lume, argv[1]);
	open_core(&upstream, argv[2]);
	test_option();
	for (n = 0; n < 2; n++) {
		can_rotate = !n;
		test_footer();
		test_buttons();
		test_select();
		test_icons();
		test_option_changes();
		test_reset();
		test_two_games();
		test_states();
	}
	printf("orientation: %d checks, %d failure(s)\n", checks, failures);
	return failures != 0;
}
