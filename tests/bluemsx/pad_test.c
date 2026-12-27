/* msx-core 1.2: the gamepad of the Lume patch (0001-lume-gamepad.patch), checked from inside
 * the emulated machine. The test is a small libretro frontend: it presses a button in the input
 * callback, runs the core and reads what a program of ours, running on the emulated Z80, saw in
 * the hardware: the 11 rows of the MSX keyboard and both joystick ports, or both controllers of
 * the ColecoVision. The program is a cartridge for the MSX (over C-BIOS) and stands in for
 * coleco.rom on the ColecoVision, so the test needs no proprietary file.
 *
 *   pad_test msx|coleco|mouse <system dir> <work dir>
 *
 * Run by tests/bluemsx/run_pad_test.sh in the builder. */
#include <stdarg.h>
#include <stdio.h>
#include <stdlib.h>
#include <string.h>

#include "libretro.h"

/* ---- the programs ------------------------------------------------------- */

#define MAGIC "LUMEPAD!"
#define MAGIC_OFFSET 0x10	/* of the magic from the start of the results in RAM */

/* at 0x4010: results at 0xE000: rows 0 to 10, joystick 1, joystick 2, a counter */
static const unsigned char msx_code[] = {
	0xF3,				/*       di */
	0x21, 0x60, 0x40,		/*       ld hl,magic */
	0x11, 0x10, 0xE0,		/*       ld de,0E010h */
	0x01, 0x08, 0x00,		/*       ld bc,8 */
	0xED, 0xB0,			/*       ldir */
	0x21, 0x00, 0xE0,		/* loop: ld hl,0E000h */
	0x06, 0x0B,			/*       ld b,11 */
	0x0E, 0x00,			/*       ld c,0 */
	0xDB, 0xAA,			/* row:  in a,(0AAh) */
	0xE6, 0xF0,			/*       and 0F0h */
	0xB1,				/*       or c */
	0xD3, 0xAA,			/*       out (0AAh),a */
	0xDB, 0xA9,			/*       in a,(0A9h) */
	0x77, 0x23, 0x0C,		/*       ld (hl),a ; inc hl ; inc c */
	0x10, 0xF2,			/*       djnz row */
	0x3E, 0x0F, 0xD3, 0xA0, 0x3E, 0x0F, 0xD3, 0xA1,	/* PSG register 15: port 1 */
	0x3E, 0x0E, 0xD3, 0xA0, 0xDB, 0xA2, 0x77, 0x23,	/* register 14 to (hl) */
	0x3E, 0x0F, 0xD3, 0xA0, 0x3E, 0x4F, 0xD3, 0xA1,	/* port 2 */
	0x3E, 0x0E, 0xD3, 0xA0, 0xDB, 0xA2, 0x77, 0x23,
	0x34,				/*       inc (hl) */
	0x18, 0xC8,			/*       jr loop */
};
#define MSX_JOY1 11
#define MSX_JOY2 12
#define MSX_COUNTER 13

/* at 0x0070: results at 0x7000: keypad 1, keypad 2, stick 1, stick 2, a counter */
static const unsigned char coleco_code[] = {
	0x21, 0xA0, 0x00,		/*       ld hl,magic */
	0x11, 0x10, 0x70,		/*       ld de,7010h */
	0x01, 0x08, 0x00,		/*       ld bc,8 */
	0xED, 0xB0,			/*       ldir */
	0x21, 0x00, 0x70,		/* loop: ld hl,7000h */
	0xD3, 0x80,			/*       out (80h),a ; the keypads and button 2 */
	0xDB, 0xFC, 0x77, 0x23, 0xDB, 0xFF, 0x77, 0x23,
	0xD3, 0xC0,			/*       out (0C0h),a ; the sticks and button 1 */
	0xDB, 0xFC, 0x77, 0x23, 0xDB, 0xFF, 0x77, 0x23,
	0x34,				/*       inc (hl) */
	0x18, 0xE6,			/*       jr loop */
};
#define COLECO_COUNTER 4

/* ---- the frontend -------------------------------------------------------- */

static const char *system_dir, *work_dir, *profile;
static bool options_updated;
static int16_t pads[2];			/* the RetroPad bitmask of each player */
static int16_t stick_x[2], stick_y[2];	/* right stick */
static int16_t left_x[2], left_y[2];
static int16_t mouse[2], mouse_next[2], mouse_buttons;	/* 1 left, 2 right */
static unsigned key_down;		/* a RETROK_* of the physical keyboard, or 0 */
static struct retro_input_descriptor described[128];
static unsigned described_count;
static const struct retro_core_option_v2_definition *options;
static unsigned long picture;		/* a hash of the last frame */
static int failures, checks;

static void logger(enum retro_log_level level, const char *format, ...)
{
	va_list args;

	if (level < RETRO_LOG_WARN)
		return;
	va_start(args, format);
	vprintf(format, args);
	va_end(args);
}

static bool environment(unsigned cmd, void *data)
{
	switch (cmd) {
	case RETRO_ENVIRONMENT_GET_SYSTEM_DIRECTORY:
		*(const char **)data = system_dir;
		return true;
	case RETRO_ENVIRONMENT_GET_SAVE_DIRECTORY:
		*(const char **)data = work_dir;
		return true;
	case RETRO_ENVIRONMENT_SET_PIXEL_FORMAT:
	case RETRO_ENVIRONMENT_GET_INPUT_BITMASKS:
		return true;
	case RETRO_ENVIRONMENT_GET_LOG_INTERFACE:
		((struct retro_log_callback *)data)->log = logger;
		return true;
	case RETRO_ENVIRONMENT_GET_CORE_OPTIONS_VERSION:
		*(unsigned *)data = 2;
		return true;
	case RETRO_ENVIRONMENT_SET_CORE_OPTIONS_V2_INTL:
		options = ((struct retro_core_options_v2_intl *)data)->us->definitions;
		return true;
	case RETRO_ENVIRONMENT_GET_VARIABLE: {
		struct retro_variable *var = data;

		var->value = strcmp(var->key, "bluemsx_lume_pad") ? NULL : profile;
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

static void video(const void *data, unsigned width, unsigned height, size_t pitch)
{
	unsigned x, y;

	picture = 5381;
	for (y = 0; y < height; y++)
		for (x = 0; x < width; x++)
			picture = picture * 33 + ((const uint16_t *)((const char *)data + y * pitch))[x];
}

static size_t audio(const int16_t *data, size_t frames) { (void)data; return frames; }

static void poll(void)
{
	memcpy(mouse, mouse_next, sizeof(mouse));
	memset(mouse_next, 0, sizeof(mouse_next));
}

static int16_t input(unsigned port, unsigned device, unsigned index, unsigned id)
{
	if (device == RETRO_DEVICE_KEYBOARD)
		return port == 0 && id && id == key_down;
	if (port > 1)
		return 0;
	if (device == RETRO_DEVICE_MOUSE && port == 0)
		return id == RETRO_DEVICE_ID_MOUSE_X ? mouse[0] : id == RETRO_DEVICE_ID_MOUSE_Y ? mouse[1]
			: id == RETRO_DEVICE_ID_MOUSE_LEFT ? mouse_buttons & 1
			: id == RETRO_DEVICE_ID_MOUSE_RIGHT ? mouse_buttons >> 1 : 0;
	if (device == RETRO_DEVICE_JOYPAD)
		return id == RETRO_DEVICE_ID_JOYPAD_MASK ? pads[port] : (pads[port] >> id) & 1;
	if (device == RETRO_DEVICE_ANALOG && index == RETRO_DEVICE_INDEX_ANALOG_RIGHT)
		return id == RETRO_DEVICE_ID_ANALOG_X ? stick_x[port] : stick_y[port];
	if (device == RETRO_DEVICE_ANALOG && index == RETRO_DEVICE_INDEX_ANALOG_LEFT)
		return id == RETRO_DEVICE_ID_ANALOG_X ? left_x[port] : left_y[port];
	return 0;
}

/* ---- helpers ------------------------------------------------------------- */

static const unsigned char *results;	/* what the program writes, in the RAM of the core */

static void frames(int count)
{
	while (count--)
		retro_run();
}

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

static void write_file(const char *path, const unsigned char *data, size_t size)
{
	FILE *f = fopen(path, "wb");

	if (!f || fwrite(data, 1, size, f) != size || fclose(f)) {
		perror(path);
		exit(2);
	}
}

static void start(const char *game, int counter)
{
	struct retro_game_info info = { game, NULL, 0, NULL };
	unsigned char before;
	int n;

	retro_set_environment(environment);
	retro_set_video_refresh(video);
	retro_set_audio_sample_batch(audio);
	retro_set_input_poll(poll);
	retro_set_input_state(input);
	retro_init();
	if (!retro_load_game(&info)) {
		puts("FAIL the game does not load");
		exit(1);
	}
	/* as RetroArch does, after the game is loaded */
	retro_set_controller_port_device(0, RETRO_DEVICE_JOYPAD);
	retro_set_controller_port_device(1, RETRO_DEVICE_JOYPAD);
	for (n = 0; n < 1200 && !results; n++) {
		const unsigned char *ram;
		size_t size, k;

		retro_run();
		ram = retro_get_memory_data(RETRO_MEMORY_SYSTEM_RAM);
		size = retro_get_memory_size(RETRO_MEMORY_SYSTEM_RAM);
		for (k = MAGIC_OFFSET; ram && k + 8 <= size; k++)
			if (!memcmp(ram + k, MAGIC, 8)) {
				results = ram + k - MAGIC_OFFSET;
				break;
			}
	}
	if (!results) {
		puts("FAIL the test program does not start");
		exit(1);
	}
	frames(5);
	before = results[counter];
	for (n = 0; n < 5 && results[counter] == before; n++)
		retro_run();
	check(results[counter] != before, "the test program runs");
}

static void set_profile(const char *name)
{
	profile = name;
	options_updated = true;
}

struct button { const char *name; int id; };
static const struct button buttons[] = {
	{ "Up", RETRO_DEVICE_ID_JOYPAD_UP }, { "Down", RETRO_DEVICE_ID_JOYPAD_DOWN },
	{ "Left", RETRO_DEVICE_ID_JOYPAD_LEFT }, { "Right", RETRO_DEVICE_ID_JOYPAD_RIGHT },
	{ "A", RETRO_DEVICE_ID_JOYPAD_A }, { "B", RETRO_DEVICE_ID_JOYPAD_B },
	{ "X", RETRO_DEVICE_ID_JOYPAD_X }, { "Y", RETRO_DEVICE_ID_JOYPAD_Y },
	{ "Start", RETRO_DEVICE_ID_JOYPAD_START }, { "L1", RETRO_DEVICE_ID_JOYPAD_L },
	{ "R1", RETRO_DEVICE_ID_JOYPAD_R }, { "L2", RETRO_DEVICE_ID_JOYPAD_L2 },
	{ "R2", RETRO_DEVICE_ID_JOYPAD_R2 }, { "L3", RETRO_DEVICE_ID_JOYPAD_L3 },
	{ "R3", RETRO_DEVICE_ID_JOYPAD_R3 }, { "Select", RETRO_DEVICE_ID_JOYPAD_SELECT },
};
#define BUTTONS 16
#define NOT_SELECT 15	/* the buttons before Select */
#define BIT(id) ((int16_t)(1 << (id)))
#define SELECT BIT(RETRO_DEVICE_ID_JOYPAD_SELECT)
#define BUTTON_A BIT(RETRO_DEVICE_ID_JOYPAD_A)

/* the descriptions: exactly one for each control of the list, and no other */
struct text { unsigned port, device, id; const char *text; };

static void check_texts(const char *name, const struct text *want, unsigned count)
{
	unsigned n, k, found;

	check(described_count == count, "%s: %u descriptions, want %u", name, described_count, count);
	for (n = 0; n < count; n++) {
		for (k = found = 0; k < described_count; k++)
			if (described[k].port == want[n].port && described[k].device == want[n].device
			    && described[k].id == want[n].id && !strcmp(described[k].description, want[n].text))
				found++;
		check(found == 1, "%s: port %u, id %u is \"%s\"", name, want[n].port, want[n].id, want[n].text);
	}
}

/* ---- MSX ----------------------------------------------------------------- */

/* the hardware matrix of the MSX (international), and the joystick ports as rows 11 and 12 */
static const struct { const char *name; int row, bit; } lines[] = {
	{ "1", 0, 1 }, { "M", 4, 2 }, { "N", 4, 3 }, { "Q", 4, 6 }, { "GRAPH", 6, 2 }, { "F1", 6, 5 },
	{ "F2", 6, 6 }, { "F3", 6, 7 }, { "F4", 7, 0 }, { "F5", 7, 1 }, { "ESC", 7, 2 }, { "ENTER", 7, 7 }, { "SPACE", 8, 0 }, { "LEFT", 8, 4 },
	{ "UP", 8, 5 }, { "DOWN", 8, 6 }, { "RIGHT", 8, 7 },
	{ "J1U", MSX_JOY1, 0 }, { "J1D", MSX_JOY1, 1 }, { "J1L", MSX_JOY1, 2 }, { "J1R", MSX_JOY1, 3 },
	{ "J1A", MSX_JOY1, 4 }, { "J1B", MSX_JOY1, 5 },
	{ "J2U", MSX_JOY2, 0 }, { "J2D", MSX_JOY2, 1 }, { "J2L", MSX_JOY2, 2 }, { "J2R", MSX_JOY2, 3 },
	{ "J2A", MSX_JOY2, 4 }, { "J2B", MSX_JOY2, 5 },
};

/* the whole keyboard and both ports hold exactly `want`, names with a space between */
static void msx_expect(const char *want, const char *format, ...)
{
	unsigned char image[MSX_COUNTER];
	char copy[128], label[160], *name;
	unsigned n, k;
	va_list args;
	bool ok = true;

	va_start(args, format);
	vsnprintf(label, sizeof(label), format, args);
	va_end(args);
	memset(image, 0xFF, sizeof(image));
	snprintf(copy, sizeof(copy), "%s", want);
	for (name = strtok(copy, " "); name; name = strtok(NULL, " ")) {
		for (k = 0; k < sizeof(lines) / sizeof(lines[0]) && strcmp(lines[k].name, name); k++)
			;
		if (k == sizeof(lines) / sizeof(lines[0])) {
			printf("unknown line %s\n", name);
			exit(2);
		}
		image[lines[k].row] &= ~(1 << lines[k].bit);
	}
	for (n = 0; n < MSX_COUNTER; n++) {
		unsigned char mask = n >= MSX_JOY1 ? 0x3F : 0xFF;

		if ((results[n] & mask) != (image[n] & mask))
			ok = false;
	}
	check(ok, "%s: want [%s]", label, want);
	if (ok)
		return;
	for (n = 0; n < MSX_COUNTER; n++)
		for (k = 0; k < (n >= MSX_JOY1 ? 6u : 8u); k++)
			if (!(results[n] & (1 << k)))
				printf("     pressed: row %u bit %u\n", n, k);
}

/* what each button drives, in the order of buttons[], by profile (D3) */
static const char *const profiles[3] = { "both", "joystick", "keyboard" };
static const char *const msx_map[BUTTONS][3] = {
	{ "J1U UP", "J1U", "UP" }, { "J1D DOWN", "J1D", "DOWN" },
	{ "J1L LEFT", "J1L", "LEFT" }, { "J1R RIGHT", "J1R", "RIGHT" },
	{ "J1A SPACE", "J1A", "SPACE" }, { "J1B", "J1B", "GRAPH" },
	{ "M", "M", "M" }, { "N", "N", "N" }, { "F1", "F1", "F1" }, { "F2", "F2", "F2" },
	{ "F3", "F3", "F3" }, { "F4", "F4", "F4" }, { "F5", "F5", "F5" },
	{ "1", "1", "1" }, { "ENTER", "ENTER", "ENTER" }, { "", "", "" },
};
static const char *const msx_map2[BUTTONS] = { "J2U", "J2D", "J2L", "J2R", "J2A", "J2B" };

static void msx_buttons(int p)
{
	int n;

	for (n = 0; n < NOT_SELECT; n++) {
		pads[0] = BIT(buttons[n].id);
		frames(3);
		msx_expect(msx_map[n][p], "%s, player 1, %s", profiles[p], buttons[n].name);
		pads[0] = 0;
		frames(3);
		msx_expect("", "%s, player 1, %s released", profiles[p], buttons[n].name);
	}
	for (n = 0; n < BUTTONS; n++) {
		pads[1] = BIT(buttons[n].id);
		frames(3);
		msx_expect(msx_map2[n] ? msx_map2[n] : "", "%s, player 2, %s", profiles[p], buttons[n].name);
		pads[1] = 0;
		frames(3);
		msx_expect("", "%s, player 2, %s released", profiles[p], buttons[n].name);
	}
	/* the physical keyboard adds to the gamepad */
	key_down = RETROK_q;
	pads[0] = BIT(RETRO_DEVICE_ID_JOYPAD_X);
	frames(3);
	msx_expect("M Q", "%s, X and the physical key Q", profiles[p]);
	pads[0] = 0;
	key_down = RETROK_m;
	frames(3);
	msx_expect("M", "%s, the physical key M", profiles[p]);
	key_down = 0;
	frames(3);
	msx_expect("", "%s, physical keys released", profiles[p]);
}

/* every button held through every change of profile */
static void msx_profile_change(void)
{
	int from, to, n;

	for (from = 0; from < 3; from++)
		for (to = 0; to < 3; to++)
			for (n = 0; n < NOT_SELECT && from != to; n++) {
				set_profile(profiles[from]);
				pads[0] = BIT(buttons[n].id);
				frames(3);
				msx_expect(msx_map[n][from], "change: %s held in %s", buttons[n].name, profiles[from]);
				set_profile(profiles[to]);
				frames(3);
				msx_expect(msx_map[n][to], "change: %s held, %s to %s", buttons[n].name,
					   profiles[from], profiles[to]);
				pads[0] = 0;
				frames(3);
				msx_expect("", "change: %s released after %s to %s", buttons[n].name,
					   profiles[from], profiles[to]);
			}
}

static void press_select(void)
{
	pads[0] = SELECT;
	frames(3);
	pads[0] = 0;
	frames(3);
}

static void msx_screen_keyboard(int p)
{
	unsigned long closed;
	int n;

	set_profile(profiles[p]);
	frames(3);
	closed = picture;

	/* held: still closed, and the other buttons still play */
	pads[0] = SELECT;
	frames(30);
	check(picture == closed, "%s: the keyboard is closed while Select is held", profiles[p]);
	msx_expect("", "%s: Select drives nothing", profiles[p]);
	pads[0] = SELECT | BUTTON_A;
	frames(3);
	msx_expect(msx_map[4][p], "%s: A plays while Select is held", profiles[p]);
	pads[0] = SELECT;
	frames(3);
	pads[0] = 0;
	frames(1);
	check(picture != closed, "%s: the keyboard opens when Select is released", profiles[p]);
	frames(2);

	/* open: no button reaches the game. The cursor starts on Esc; A comes later */
	for (n = 0; n < NOT_SELECT; n++) {
		if (buttons[n].id == RETRO_DEVICE_ID_JOYPAD_A)
			continue;
		pads[0] = BIT(buttons[n].id);
		frames(3);
		msx_expect("", "%s: %s with the keyboard open", profiles[p], buttons[n].name);
		pads[0] = 0;
		frames(3);
		msx_expect("", "%s: %s released with the keyboard open", profiles[p], buttons[n].name);
	}
	for (n = 0; n < BUTTONS; n++) {
		pads[1] = BIT(buttons[n].id);
		frames(3);
		msx_expect("", "%s: player 2, %s with the keyboard open", profiles[p], buttons[n].name);
	}
	pads[1] = 0;
	frames(3);
	/* A types the key under the cursor, for a moment, and nothing else */
	pads[0] = BUTTON_A;
	frames(3);
	msx_expect("ESC", "%s: A types the key under the cursor", profiles[p]);
	frames(9);
	msx_expect("", "%s: the typed key is released", profiles[p]);
	pads[0] = 0;
	frames(3);
	pads[0] = BIT(RETRO_DEVICE_ID_JOYPAD_RIGHT);
	frames(3);
	pads[0] = 0;
	frames(3);
	pads[0] = BUTTON_A;
	frames(3);
	msx_expect("1", "%s: A types the next key", profiles[p]);
	pads[0] = 0;
	frames(12);
	pads[0] = BIT(RETRO_DEVICE_ID_JOYPAD_LEFT);
	frames(3);
	pads[0] = 0;
	frames(3);

	/* closes on release too, with a typed key still down */
	pads[0] = SELECT;
	frames(3);
	check(picture != closed, "%s: the keyboard is open while Select is held", profiles[p]);
	pads[0] = SELECT | BUTTON_A;
	frames(2);
	pads[0] = 0;
	frames(3);
	check(picture == closed, "%s: the keyboard closes when Select is released", profiles[p]);
	msx_expect("", "%s: no key stays down after the keyboard closes", profiles[p]);
	pads[0] = BUTTON_A;
	frames(3);
	msx_expect(msx_map[4][p], "%s: A plays again", profiles[p]);
	pads[0] = 0;
	frames(3);
	msx_expect("", "%s: A released", profiles[p]);

	/* a button held while the keyboard opens does not stay down in the game */
	pads[0] = SELECT | BIT(RETRO_DEVICE_ID_JOYPAD_START) | BIT(RETRO_DEVICE_ID_JOYPAD_B);
	frames(3);
	pads[0] &= ~SELECT;
	frames(3);
	msx_expect("", "%s: buttons held while the keyboard opens", profiles[p]);
	pads[0] = 0;
	frames(3);
	press_select();
	msx_expect("", "%s: nothing down at the end", profiles[p]);
	check(picture == closed, "%s: the keyboard is closed at the end", profiles[p]);
}

#define JOY(id) 0, RETRO_DEVICE_JOYPAD, RETRO_DEVICE_ID_JOYPAD_##id
#define JOY2(id) 1, RETRO_DEVICE_JOYPAD, RETRO_DEVICE_ID_JOYPAD_##id
#define MSX_KEYS \
	{ JOY(X), "Key M" }, { JOY(Y), "Key N" }, { JOY(START), "Key F1" }, { JOY(L), "Key F2" }, \
	{ JOY(R), "Key F3" }, { JOY(L2), "Key F4" }, { JOY(R2), "Key F5" }, \
	{ JOY(L3), "Key 1" }, { JOY(R3), "Key Enter" }, \
	{ JOY(SELECT), "On-Screen Keyboard" }
#define MSX_PLAYER2 \
	{ JOY2(UP), "Joystick Up" }, { JOY2(DOWN), "Joystick Down" }, { JOY2(LEFT), "Joystick Left" }, \
	{ JOY2(RIGHT), "Joystick Right" }, { JOY2(A), "Button 1" }, { JOY2(B), "Button 2" }

static const struct text msx_texts[3][22] = {
	{ { JOY(UP), "Up" }, { JOY(DOWN), "Down" }, { JOY(LEFT), "Left" }, { JOY(RIGHT), "Right" },
	  { JOY(A), "Button 1 + Space" }, { JOY(B), "Button 2" }, MSX_KEYS, MSX_PLAYER2 },
	{ { JOY(UP), "Joystick Up" }, { JOY(DOWN), "Joystick Down" }, { JOY(LEFT), "Joystick Left" },
	  { JOY(RIGHT), "Joystick Right" }, { JOY(A), "Button 1" }, { JOY(B), "Button 2" }, MSX_KEYS,
	  MSX_PLAYER2 },
	{ { JOY(UP), "Key Up" }, { JOY(DOWN), "Key Down" }, { JOY(LEFT), "Key Left" },
	  { JOY(RIGHT), "Key Right" }, { JOY(A), "Key Space" }, { JOY(B), "Key Graph" }, MSX_KEYS,
	  MSX_PLAYER2 },
};

static void check_option(void)
{
	const struct retro_core_option_v2_definition *o = options;

	while (o && o->key && strcmp(o->key, "bluemsx_lume_pad"))
		o++;
	check(o && o->key, "the option exists");
	if (!o || !o->key)
		return;
	check(!strcmp(o->default_value, "both"), "the default of the option");
	check(!strcmp(o->values[0].value, "both") && !strcmp(o->values[1].value, "joystick")
	      && !strcmp(o->values[2].value, "keyboard") && !o->values[3].value, "the values of the option");
}

static void test_msx(void)
{
	static unsigned char rom[0x4000];
	char path[512];
	int p;

	memcpy(rom, "AB\x10\x40", 4);
	memcpy(rom + 0x10, msx_code, sizeof(msx_code));
	memcpy(rom + 0x60, MAGIC, 8);
	snprintf(path, sizeof(path), "%s/pad.rom", work_dir);
	write_file(path, rom, sizeof(rom));
	start(path, MSX_COUNTER);

	check_option();
	msx_expect("", "nothing pressed");
	/* no value from the frontend: the default profile */
	check_texts("MSX, default", msx_texts[0], 22);
	msx_buttons(0);
	for (p = 0; p < 3; p++) {
		set_profile(profiles[p]);
		frames(3);
		check_texts(profiles[p], msx_texts[p], 22);
		msx_buttons(p);
	}
	msx_profile_change();
	for (p = 0; p < 3; p++)
		msx_screen_keyboard(p);

	/* another device in port 2 leaves the list of player 1 */
	set_profile("both");
	frames(3);
	retro_set_controller_port_device(1, RETRO_DEVICE_KEYBOARD);
	check_texts("MSX, one gamepad", msx_texts[0], 16);
}

/* ---- the mouse (0012-lume-mouse.patch) ----------------------------------- */

/* A program that reads the mouse of port 1 as the MSX ones do: four halves of a byte, one for each
 * change of pin 8, then a pause that starts the mouse over. Results at 0xE000: the four halves of
 * the last turn, 8 the sum of X, 9 the sum of Y (both modulo 256), 10 the last lines, a counter */
#define HALF(strobe) \
	0x3E, 0x0F, 0xD3, 0xA0, 0x3E, strobe, 0xD3, 0xA1, \
	0x3E, 0x0E, 0xD3, 0xA0, 0xDB, 0xA2, 0x77, 0x23
#define ADD_BYTE(high, sum) \
	0x21, high, 0xE0, 0x7E, 0x07, 0x07, 0x07, 0x07, 0xE6, 0xF0, 0x47, 0x23, \
	0x7E, 0xE6, 0x0F, 0xB0, 0x21, sum, 0xE0, 0x86, 0x77
static const unsigned char mouse_code[] = {
	0xF3, 0x21, 0xF0, 0x40, 0x11, 0x10, 0xE0, 0x01, 0x08, 0x00, 0xED, 0xB0,	/* the magic */
	0xAF, 0x32, 0x08, 0xE0, 0x32, 0x09, 0xE0,	/* the sums from zero */
	0x21, 0x00, 0xE0,				/* loop: ld hl,0E000h */
	HALF(0x1F), HALF(0x0F), HALF(0x1F), HALF(0x0F),
	0x32, 0x0A, 0xE0,				/* ld (0E00Ah),a */
	ADD_BYTE(0x00, 0x08), ADD_BYTE(0x02, 0x09),
	0x21, 0x0B, 0xE0, 0x34,				/* inc (0E00Bh) */
	0x06, 0x00, 0x10, 0xFE,				/* the pause */
	0x18, 0x86,					/* jr loop */
};
#define MOUSE_X 8
#define MOUSE_Y 9
#define MOUSE_LINES 10
#define MOUSE_COUNTER 11

/* the program saw exactly this movement (in its own direction: left and up are positive) */
static unsigned char mouse_x, mouse_y;	/* the sums so far */

static void mouse_from_here(void)
{
	mouse_x = results[MOUSE_X];
	mouse_y = results[MOUSE_Y];
}

static void mouse_expect(int dx, int dy, const char *what)
{
	unsigned char x = mouse_x, y = mouse_y;

	frames(4);
	check((unsigned char)(results[MOUSE_X] - x) == (unsigned char)dx
		&& (unsigned char)(results[MOUSE_Y] - y) == (unsigned char)dy, "%s: %d,%d, want %d,%d", what,
		(signed char)(results[MOUSE_X] - x), (signed char)(results[MOUSE_Y] - y), dx, dy);
	mouse_from_here();
}

static void mouse_moves(int x, int y)
{
	mouse_next[0] = x;
	mouse_next[1] = y;
}

/* the joystick or the mouse in the port: with nothing pressed, the lines of a mouse at rest are all
 * down and the ones of a joystick are all up */
static bool mouse_in_port(void)
{
	return (results[0] & 0x0F) == 0 && (results[1] & 0x0F) == 0;
}

static void test_mouse(void)
{
	static unsigned char rom[0x4000];
	char path[512], devices[512];
	static const char none[] = "I: Bus=0019\nN: Name=\"a pad\"\nB: EV=b\nB: KEY=1 0\nB: ABS=3\n\n";
	static const char one[] = "N: Name=\"a pad\"\nB: ABS=3\n\nN: Name=\"a mouse\"\nB: EV=17\nB: REL=1 943\n\n";
	void *state;
	size_t size;
	int n;

	memcpy(rom, "AB\x10\x40", 4);
	memcpy(rom + 0x10, mouse_code, sizeof(mouse_code));
	memcpy(rom + 0xF0, MAGIC, 8);
	snprintf(path, sizeof(path), "%s/mouse.rom", work_dir);
	write_file(path, rom, sizeof(rom));
	snprintf(devices, sizeof(devices), "%s/devices", work_dir);
	setenv("LUME_INPUT_DEVICES", devices, 1);
	write_file(devices, (const unsigned char *)none, sizeof(none) - 1);
	start(path, MOUSE_COUNTER);

	frames(3);
	check(!mouse_in_port(), "no mouse there: a joystick in the port");
	pads[0] = BIT(RETRO_DEVICE_ID_JOYPAD_UP);
	frames(3);
	check((results[0] & 0x0F) == 0x0E, "the d-pad is the joystick");
	pads[0] = 0;

	/* the first movement brings the mouse */
	mouse_moves(2, 0);
	frames(3);
	check(mouse_in_port(), "the mouse moves: it is in the port");
	mouse_from_here();
	mouse_moves(20, 0);
	mouse_expect(-10, 0, "to the right");
	mouse_moves(-20, 0);
	mouse_expect(10, 0, "to the left");
	mouse_moves(0, 14);
	mouse_expect(0, -7, "down");
	mouse_moves(0, -14);
	mouse_expect(0, 7, "up");
	mouse_moves(-31, 63);
	frames(2);
	mouse_moves(-1, 1);
	mouse_expect(16, -32, "an odd count is not lost");
	mouse_moves(200, -100);
	mouse_expect(-100, 50, "fast, both axes");
	mouse_expect(0, 0, "at rest");

	mouse_buttons = 1;
	frames(3);
	check((results[MOUSE_LINES] & 0x30) == 0x20, "the left button");
	mouse_buttons = 2;
	frames(3);
	check((results[MOUSE_LINES] & 0x30) == 0x10, "the right button");
	mouse_buttons = 3;
	frames(3);
	check((results[MOUSE_LINES] & 0x30) == 0x00, "both buttons");
	mouse_buttons = 0;
	frames(3);
	check((results[MOUSE_LINES] & 0x30) == 0x30, "no button");

	/* the save state has one size with either of them in the port, and loads across */
	size = retro_serialize_size();
	state = malloc(size);
	check(retro_serialize(state, size), "a state with the mouse");

	pads[0] = BIT(RETRO_DEVICE_ID_JOYPAD_X);	/* a key: it leaves the port alone */
	frames(3);
	pads[0] = 0;
	frames(3);
	check(mouse_in_port(), "a button that is a key leaves the mouse there");
	pads[0] = BIT(RETRO_DEVICE_ID_JOYPAD_LEFT);
	frames(3);
	check((results[0] & 0x0F) == 0x0B, "the d-pad takes the port back");
	pads[0] = 0;
	frames(3);
	check(!mouse_in_port(), "and keeps it");
	check(retro_unserialize(state, size), "the state of the mouse with the joystick");
	frames(3);
	check(retro_serialize_size() <= size && retro_serialize(state, size), "a state with the joystick");
	mouse_buttons = 1;
	frames(3);
	mouse_buttons = 0;
	frames(3);
	check(mouse_in_port(), "a click brings the mouse too");
	check(retro_unserialize(state, size), "the state of the joystick with the mouse");
	frames(3);
	mouse_from_here();
	mouse_moves(40, 0);
	mouse_expect(-20, 0, "after the states");
	for (n = 0; n < 40; n++) {	/* back and forth, no crash */
		pads[0] = n % 2 ? BIT(RETRO_DEVICE_ID_JOYPAD_DOWN) : 0;
		mouse_moves(n % 2 ? 0 : 2, 0);
		frames(1);
	}
	pads[0] = 0;
	free(state);

	/* with a mouse there, the game starts with it */
	retro_unload_game();
	retro_deinit();
	results = NULL;
	write_file(devices, (const unsigned char *)one, sizeof(one) - 1);
	start(path, MOUSE_COUNTER);
	frames(3);
	check(mouse_in_port(), "a mouse there: the game starts with it");
}

/* ---- ColecoVision -------------------------------------------------------- */

/* the controller as the console reads it: the keypad code (15: none) with button 2, and the
 * stick (up, right, down, left from bit 0) with button 1; every line is 0 when pressed */
#define KEYPAD(code) (0x70 | (code))
#define STICK(lines) (0x7F & ~(lines))
#define NONE 0x7F

struct coleco { const char *name; int id; unsigned char keypad, stick; };
static const struct coleco coleco_map[] = {
	{ "Up", RETRO_DEVICE_ID_JOYPAD_UP, NONE, STICK(1) },
	{ "Right", RETRO_DEVICE_ID_JOYPAD_RIGHT, NONE, STICK(2) },
	{ "Down", RETRO_DEVICE_ID_JOYPAD_DOWN, NONE, STICK(4) },
	{ "Left", RETRO_DEVICE_ID_JOYPAD_LEFT, NONE, STICK(8) },
	{ "A (button 1)", RETRO_DEVICE_ID_JOYPAD_A, NONE, 0x3F },
	{ "B (button 2)", RETRO_DEVICE_ID_JOYPAD_B, 0x3F, NONE },
	{ "Start (1)", RETRO_DEVICE_ID_JOYPAD_START, KEYPAD(0xD), NONE },
	{ "X (2)", RETRO_DEVICE_ID_JOYPAD_X, KEYPAD(0x7), NONE },
	{ "Y (3)", RETRO_DEVICE_ID_JOYPAD_Y, KEYPAD(0xC), NONE },
	{ "L1 (4)", RETRO_DEVICE_ID_JOYPAD_L, KEYPAD(0x2), NONE },
	{ "L2 (5)", RETRO_DEVICE_ID_JOYPAD_L2, KEYPAD(0x3), NONE },
	{ "R2 (6)", RETRO_DEVICE_ID_JOYPAD_R2, KEYPAD(0xE), NONE },
	{ "Select (*)", RETRO_DEVICE_ID_JOYPAD_SELECT, KEYPAD(0x9), NONE },
	{ "R1 (#)", RETRO_DEVICE_ID_JOYPAD_R, KEYPAD(0x6), NONE },
	{ "L3 (Super Action 3)", RETRO_DEVICE_ID_JOYPAD_L3, KEYPAD(0x8), NONE },
	{ "R3 (Super Action 4)", RETRO_DEVICE_ID_JOYPAD_R3, KEYPAD(0x4), NONE },
};
#define COLECO_BUTTONS 16

static const struct { const char *name; int x, y; unsigned char keypad; } coleco_stick[] = {
	{ "stick up (7)", 0, -32767, KEYPAD(0x5) },
	{ "stick down (8)", 0, 32767, KEYPAD(0x1) },
	{ "stick left (9)", -32767, 0, KEYPAD(0xB) },
	{ "stick right (0)", 32767, 0, KEYPAD(0xA) },
	{ "stick mostly up", 12000, -30000, KEYPAD(0x5) },
	{ "stick mostly right", 30000, 12000, KEYPAD(0xA) },
	{ "stick at rest", 4000, -4000, NONE },
};

/* RetroArch gives the left stick to the core once the core reads the right one */
static const struct { const char *name; int x, y; unsigned char stick; } coleco_left[] = {
	{ "left stick up", 0, -32767, STICK(1) },
	{ "left stick right", 32767, 0, STICK(2) },
	{ "left stick down", 0, 32767, STICK(4) },
	{ "left stick left", -32767, 0, STICK(8) },
	{ "left stick up and right", 24000, -24000, STICK(3) },
	{ "left stick at rest", 9000, -9000, NONE },
};

static void coleco_expect(int player, unsigned char keypad, unsigned char stick, const char *what,
			  const char *name)
{
	int other = !player;

	check(results[player] == keypad && results[2 + player] == stick
	      && results[other] == NONE && results[2 + other] == NONE,
	      "%s, player %d, %s: keypads %02x %02x, sticks %02x %02x", what, player + 1, name,
	      results[0], results[1], results[2], results[3]);
}

#define COLECO_TEXTS(J, port) \
	{ J(UP), "Up" }, { J(DOWN), "Down" }, { J(LEFT), "Left" }, { J(RIGHT), "Right" }, \
	{ J(A), "Button 1" }, { J(B), "Button 2" }, { J(START), "Keypad 1" }, { J(X), "Keypad 2" }, \
	{ J(Y), "Keypad 3" }, { J(L), "Keypad 4" }, { J(L2), "Keypad 5" }, { J(R2), "Keypad 6" }, \
	{ J(SELECT), "Keypad *" }, { J(R), "Keypad #" }, { J(L3), "Super Action Button 3" }, \
	{ J(R3), "Super Action Button 4" }, \
	{ port, RETRO_DEVICE_ANALOG, RETRO_DEVICE_ID_ANALOG_Y, "Keypad 7(-)/8(+)" }, \
	{ port, RETRO_DEVICE_ANALOG, RETRO_DEVICE_ID_ANALOG_X, "Keypad 9(-)/0(+)" }

static const struct text coleco_texts[36] = { COLECO_TEXTS(JOY, 0), COLECO_TEXTS(JOY2, 1) };

static void test_coleco(void)
{
	static unsigned char bios[0x2000], game[0x4000] = { 0x55, 0xAA };
	char path[512];
	unsigned long closed;
	unsigned n;
	int p, player;

	memcpy(bios, "\xF3\x31\xF0\x73\xC3\x70\x00", 7);	/* di ; ld sp,73F0h ; jp 0070h */
	memcpy(bios + 0x66, "\xED\x45", 2);			/* retn */
	memcpy(bios + 0x70, coleco_code, sizeof(coleco_code));
	memcpy(bios + 0xA0, MAGIC, 8);
	snprintf(path, sizeof(path), "%s/Machines/COL - ColecoVision/coleco.rom", system_dir);
	write_file(path, bios, sizeof(bios));
	snprintf(path, sizeof(path), "%s/pad.col", work_dir);
	write_file(path, game, sizeof(game));
	start(path, COLECO_COUNTER);
	closed = picture;

	/* the profile of the MSX changes nothing here */
	for (p = 0; p < 3; p++) {
		set_profile(profiles[p]);
		frames(3);
		check_texts("ColecoVision", coleco_texts, 36);
		for (player = 0; player < 2; player++) {
			for (n = 0; n < COLECO_BUTTONS; n++) {
				pads[player] = BIT(coleco_map[n].id);
				frames(3);
				coleco_expect(player, coleco_map[n].keypad, coleco_map[n].stick, profiles[p],
					      coleco_map[n].name);
				pads[player] = 0;
				frames(3);
				coleco_expect(player, NONE, NONE, "released", coleco_map[n].name);
				check(picture == closed, "ColecoVision: no keyboard after %s", coleco_map[n].name);
			}
			for (n = 0; n < sizeof(coleco_stick) / sizeof(coleco_stick[0]); n++) {
				stick_x[player] = coleco_stick[n].x;
				stick_y[player] = coleco_stick[n].y;
				frames(3);
				coleco_expect(player, coleco_stick[n].keypad, NONE, profiles[p],
					      coleco_stick[n].name);
				stick_x[player] = stick_y[player] = 0;
				frames(3);
				coleco_expect(player, NONE, NONE, "released", coleco_stick[n].name);
			}
			for (n = 0; n < sizeof(coleco_left) / sizeof(coleco_left[0]); n++) {
				left_x[player] = coleco_left[n].x;
				left_y[player] = coleco_left[n].y;
				frames(3);
				coleco_expect(player, NONE, coleco_left[n].stick, profiles[p],
					      coleco_left[n].name);
				left_x[player] = left_y[player] = 0;
				frames(3);
				coleco_expect(player, NONE, NONE, "released", coleco_left[n].name);
			}
		}
	}
	/* both players at once */
	pads[0] = BUTTON_A;
	pads[1] = BIT(RETRO_DEVICE_ID_JOYPAD_START);
	frames(3);
	check(results[0] == NONE && results[1] == KEYPAD(0xD) && results[2] == 0x3F && results[3] == NONE,
	      "both players at once");
	pads[0] = pads[1] = 0;
	frames(3);
	coleco_expect(0, NONE, NONE, "released", "both players");
}

int main(int argc, char **argv)
{
	if (argc != 4) {
		fprintf(stderr, "usage: pad_test msx|coleco|mouse <system dir> <work dir>\n");
		return 2;
	}
	system_dir = argv[2];
	work_dir = argv[3];
	if (!strcmp(argv[1], "msx"))
		test_msx();
	else if (!strcmp(argv[1], "mouse"))
		test_mouse();
	else
		test_coleco();
	retro_unload_game();
	retro_deinit();
	printf("%s: %d checks, %d failure(s)\n", argv[1], checks, failures);
	return failures != 0;
}
