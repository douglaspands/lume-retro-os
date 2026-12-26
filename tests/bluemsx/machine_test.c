/* msx-core 1.4: the machine and the save states of the Lume patch (0002-lume-machine.patch). A
 * small libretro frontend opens a cartridge, a disk or a tape with every combination of BIOS files
 * and checks which machine starts, by the save state (its name and its slots) and by the BIOS
 * itself: each one is a fake of ours that writes who it is in the RAM of the machine, so the test
 * needs no proprietary file.
 *
 *   machine_test <seed of bios/> <config.ini of the upstream MSX2+> <work dir>
 *
 * Each case runs in a child process, with its own bios/. Run by tests/bluemsx/run_pad_test.sh. */
#include <math.h>
#include <stdarg.h>
#include <stdio.h>
#include <stdlib.h>
#include <string.h>
#include <sys/mman.h>
#include <sys/stat.h>
#include <sys/wait.h>
#include <unistd.h>

#include "libretro.h"

static const char *seed, *upstream_ini, *work;
static char bios[256], saves[256], temp[256];
static struct { int checks, failures; } *total;	/* shared with the children */
static const char *label = "";

static void check(bool ok, const char *format, ...)
{
	va_list args;

	total->checks++;
	if (ok)
		return;
	total->failures++;
	printf("FAIL [%s] ", label);
	va_start(args, format);
	vprintf(format, args);
	va_end(args);
	putchar('\n');
	fflush(stdout);
}

static void die(const char *what)
{
	printf("FAIL [%s] %s\n", label, what);
	total->failures++;
	fflush(stdout);
	_exit(1);
}

static void shell(const char *format, ...)
{
	char command[2048];
	va_list args;

	va_start(args, format);
	vsnprintf(command, sizeof(command), format, args);
	va_end(args);
	if (system(command))
		die(command);
}

static void write_file(const void *data, size_t size, const char *format, ...)
{
	char path[512];
	va_list args;
	FILE *f;

	va_start(args, format);
	vsnprintf(path, sizeof(path), format, args);
	va_end(args);
	f = fopen(path, "wb");
	if (!f || fwrite(data, 1, size, f) != size || fclose(f))
		die(path);
}

/* ---- the fake BIOS files -------------------------------------------------- */

static unsigned char image[0x20000];
static int at;

static void code(const char *bytes, int count)
{
	memcpy(image + at, bytes, count);
	at += count;
}
#define CODE(bytes) code(bytes, sizeof(bytes) - 1)

#define ID "WHOAMI:"	/* in the ROM and then at E000h: ID, the file and where it was */
#define VALUE 0x20	/* from there: the first byte of the sector, as the disk had it */
#define DONE 0x21
#define COUNTER 0x22

/* An MSX main ROM: RAM in page 3, writes who it is, sets the refresh rate of the VDP as a real
 * BIOS does and, with `disk`, reads one sector and writes it back with one more in every byte. */
static void main_rom(const char *path, const char *id, int ram_subslot, bool pal, bool disk)
{
	memset(image, 0, sizeof(image));
	at = 0;
	CODE("\xF3\xC3\x00\x01");			/* di ; jp 0100h */
	image[0x2B] = pal ? 0x80 : 0;
	snprintf((char *)image + 0x300, 32, "%s%s", ID, id);
	at = 0x100;
	CODE("\x3E\x82\xD3\xAB");			/* the slot register is an output of the PPI */
	CODE("\x3E"); image[at++] = disk ? 0xC8 : 0xC0;	/* ld a,slots */
	CODE("\xD3\xA8\x3E"); image[at++] = ram_subslot << 6;
	CODE("\x32\xFF\xFF"				/* ld (0FFFFh),a */
	     "\x21\x00\x03\x11\x00\xE0\x01\x20\x00\xED\xB0"	/* ldir from 0300h to E000h */
	     "\x3A\x2B\x00\x07\xE6\x01\x07"		/* bit 7 of (2Bh) in bit 1 of a */
	     "\xD3\x99\x3E\x89\xD3\x99");		/* VDP register 9 */
	if (disk)
		CODE("\xAF\x32\xFC\x7F\x3E\x80\x32\xFD\x7F"	/* side 0, motor and drive A */
		     "\xAF\x32\xF8\x7F"				/* restore */
		     "\x3A\xFF\x7F\xCB\x77\x20\xF9\x3A\xF8\x7F"	/* wait for the end */
		     "\xAF\x32\xF9\x7F\x3E\x03\x32\xFA\x7F"	/* track 0, sector 3 */
		     "\x3E\x80\x32\xF8\x7F\x21\x00\xE1"		/* read into E100h */
		     "\x3A\xFF\x7F\xCB\x77\x28\x0B\xCB\x7F\x20\xF5\x3A\xFB\x7F\x77\x23\x18\xEE"
		     "\x3A\xF8\x7F\x3A\x00\xE1\x32\x20\xE0\x3C\x4F"	/* c = value + 1 */
		     "\x3E\x03\x32\xFA\x7F\x3E\xA0\x32\xF8\x7F"	/* write */
		     "\x3A\xFF\x7F\xCB\x77\x28\x0A\xCB\x7F\x20\xF5\x79\x32\xFB\x7F\x18\xEF"
		     "\x3A\xF8\x7F");
	CODE("\x3E\x01\x32\x21\xE0"			/* done */
	     "\x21\x22\xE0\x34\x18\xFD");		/* loop: inc (counter) */
	write_file(image, 0x8000, "%s", path);
}

/* The ColecoVision BIOS: about 1 s with the stick selected, then the keypad for good. It always
 * copies the port of player 1 to 7020h and tells the phase in 7021h. */
static void coleco_rom(const char *path)
{
	memset(image, 0, sizeof(image));
	at = 0;
	CODE("\xF3\x31\xF0\x73\xC3\x70\x00");
	memcpy(image + 0x66, "\xED\x45", 2);
	strcpy((char *)image + 0x100, ID "coleco");
	at = 0x70;
	CODE("\x21\x00\x01\x11\x00\x70\x01\x20\x00\xED\xB0"
	     "\xD3\xC0\x11\x00\x00"
	     "\xDB\xFC\x32\x20\x70\x1B\x7A\xB3\x20\xF6"
	     "\xD3\x80\x3E\x01\x32\x21\x70"
	     "\xDB\xFC\x32\x20\x70\x21\x22\x70\x34\x18\xF5");
	write_file(image, 0x2000, "%s", path);
}

/* the BIOS files of the user, with their size; the main ones are programs */
static const struct { const char *name; int size, ram_subslot; bool pal; } files[] = {
	{ "MSX2P.rom", 0x8000, 0, false }, { "MSX2PEXT.rom", 0x4000, -1, false },
	{ "MSX2.rom", 0x8000, 2, true }, { "MSX2EXT.rom", 0x4000, -1, false },
	{ "MSX.rom", 0x8000, 0, true }, { "PANASONICDISK.rom", 0x4000, -1, false },
	{ "PHILIPSDISK.rom", 0x4000, -1, false }, { "MSX2PMUS.rom", 0x4000, -1, false },
	{ "KANJI.rom", 0x20000, -1, false }, { "MOONSOUND.rom", 0x20000, -1, false },
	{ "MSXKANJI.rom", 0x8000, -1, false }, { "XBASIC2.rom", 0x4000, -1, false },
};

enum { LOOSE = 1, FOLDER = 2 };

static void put_file(const char *name, int where)
{
	char path[512], id[64];
	unsigned n, side;

	for (n = 0; n < sizeof(files) / sizeof(files[0]) && strcmp(files[n].name, name); n++)
		;
	for (side = LOOSE; side <= FOLDER; side <<= 1) {
		if (!(where & side))
			continue;
		snprintf(path, sizeof(path), "%s/%s%s", bios, side == LOOSE ? "" : "Machines/Shared Roms/", name);
		snprintf(id, sizeof(id), "%s %s", name, side == LOOSE ? "loose" : "folder");
		if (files[n].ram_subslot >= 0)
			main_rom(path, id, files[n].ram_subslot, files[n].pal, false);
		else {
			memset(image, 0, sizeof(image));
			write_file(image, files[n].size, "%s", path);
		}
	}
}

static void put_files(const char *names, int where)
{
	char copy[256], *name;

	snprintf(copy, sizeof(copy), "%s", names);
	for (name = strtok(copy, " "); name; name = strtok(NULL, " "))
		put_file(name, where);
}

/* a new bios/, as the package seeds it */
static void new_bios(void)
{
	shell("rm -rf '%s' && cp -r '%s' '%s' && mkdir -p '%s/Machines/Shared Roms'", bios, seed, bios, bios);
}

/* ---- the frontend --------------------------------------------------------- */

static const char *machine_option;
static char message[512];
static unsigned messages, message_version = 1;
static size_t samples;
static int16_t pad;
static const struct retro_disk_control_ext_callback *disk_control;

static void logger(enum retro_log_level level, const char *format, ...)
{
	(void)level; (void)format;
}

static bool environment(unsigned cmd, void *data)
{
	static struct retro_disk_control_ext_callback disk;

	switch (cmd) {
	case RETRO_ENVIRONMENT_GET_SYSTEM_DIRECTORY:
		*(const char **)data = bios;
		return true;
	case RETRO_ENVIRONMENT_GET_SAVE_DIRECTORY:
		*(const char **)data = saves;
		return true;
	case RETRO_ENVIRONMENT_SET_PIXEL_FORMAT:
	case RETRO_ENVIRONMENT_GET_INPUT_BITMASKS:
		return true;
	case RETRO_ENVIRONMENT_GET_LOG_INTERFACE:
		((struct retro_log_callback *)data)->log = logger;
		return true;
	case RETRO_ENVIRONMENT_GET_VARIABLE: {
		struct retro_variable *var = data;

		var->value = strcmp(var->key, "bluemsx_msxtype") ? NULL : machine_option;
		return var->value != NULL;
	}
	case RETRO_ENVIRONMENT_GET_MESSAGE_INTERFACE_VERSION:
		*(unsigned *)data = message_version;
		return true;
	case RETRO_ENVIRONMENT_SET_MESSAGE_EXT:
		snprintf(message, sizeof(message), "%s", ((struct retro_message_ext *)data)->msg);
		messages++;
		return true;
	case RETRO_ENVIRONMENT_SET_MESSAGE:
		snprintf(message, sizeof(message), "%s", ((struct retro_message *)data)->msg);
		messages++;
		return true;
	case RETRO_ENVIRONMENT_GET_DISK_CONTROL_INTERFACE_VERSION:
		*(unsigned *)data = 1;
		return true;
	case RETRO_ENVIRONMENT_SET_DISK_CONTROL_EXT_INTERFACE:
		disk = *(struct retro_disk_control_ext_callback *)data;
		disk_control = &disk;
		return true;
	}
	return false;
}

static void video(const void *data, unsigned width, unsigned height, size_t pitch)
{
	(void)data; (void)width; (void)height; (void)pitch;
}
static size_t audio(const int16_t *data, size_t frames) { (void)data; samples += frames; return frames; }
static void poll(void) { }
static int16_t input(unsigned port, unsigned device, unsigned index, unsigned id)
{
	(void)index;
	if (port || device != RETRO_DEVICE_JOYPAD)
		return 0;
	return id == RETRO_DEVICE_ID_JOYPAD_MASK ? pad : (pad >> id) & 1;
}

static void frames(int count)
{
	while (count--)
		retro_run();
}

static bool load(const char *path)
{
	struct retro_game_info info = { path, NULL, 0, NULL };

	message[0] = 0;
	messages = 0;
	retro_set_environment(environment);
	retro_set_video_refresh(video);
	retro_set_audio_sample_batch(audio);
	retro_set_input_poll(poll);
	retro_set_input_state(input);
	retro_init();
	return retro_load_game(&info);
}

static void unload(void)
{
	retro_unload_game();
	retro_deinit();
}

/* the results of the fake BIOS in the RAM of the machine, or NULL */
static const unsigned char *results(void)
{
	const unsigned char *ram = retro_get_memory_data(RETRO_MEMORY_SYSTEM_RAM);
	size_t size = retro_get_memory_size(RETRO_MEMORY_SYSTEM_RAM), k;

	for (k = 0; ram && k + 0x40 <= size; k++)
		if (!memcmp(ram + k, ID, sizeof(ID) - 1))
			return ram + k;
	return NULL;
}

/* ---- save states ---------------------------------------------------------- */

#define STATE (1 << 22)
#define NAME 32		/* of the name of a section */

static unsigned word(const unsigned char *p)
{
	unsigned value;

	memcpy(&value, p, 4);
	return value;
}

static const unsigned char *section(const unsigned char *state, const char *name, unsigned *size)
{
	unsigned count = word(state);

	for (state += 4; count--; state += NAME + 4 + *size) {
		*size = word(state + NAME);
		if (!strcmp((const char *)state, name))
			return state + NAME + 4;
	}
	return NULL;
}

static const unsigned char *field(const unsigned char *data, unsigned size, const char *name)
{
	unsigned tag = 0, mod = 1, n;

	while (*name) {
		mod *= 19219;
		tag += mod * *name++;
	}
	for (n = 0; n + 8 <= size; n += 8 + (word(data + n + 4) + 3) / 4 * 4)
		if (word(data + n) == tag)
			return data + n + 8;
	return NULL;
}

/* the whole state but the date, which is the time of day */
static bool same_state(const unsigned char *a, const unsigned char *b)
{
	unsigned count = word(a), size;

	if (count != word(b))
		return false;
	for (a += 4, b += 4; count--; a += NAME + 4 + size, b += NAME + 4 + size) {
		size = word(a + NAME);
		if (strcmp((const char *)a, (const char *)b))
			return false;
		if (!strcmp((const char *)a, "date.txt") || !strcmp((const char *)a, "date.txt_00"))
			continue;
		if (word(b + NAME) != size || memcmp(a + NAME, b + NAME, size + 4)) {
			printf("     section %s differs\n", (const char *)a);
			return false;
		}
	}
	return true;
}

static unsigned char *new_state(void)
{
	unsigned char *state = calloc(1, STATE);

	check(retro_serialize_size() == STATE, "the size of a state is 4 MB");
	if (!retro_serialize(state, STATE))
		die("no save state");
	return state;
}

static const char *machine_name(void)
{
	static char name[64];
	unsigned char *state = new_state();
	const unsigned char *data;
	unsigned size;

	data = section(state, "machine_00", &size);
	memcpy(name, field(data, size, "name"), sizeof(name));
	free(state);
	return name;
}

static bool has_slot(unsigned type)
{
	unsigned char *state = new_state();
	const unsigned char *data;
	unsigned size, n;
	bool found = false;
	char tag[32];

	data = section(state, "machine_00", &size);
	for (n = 0; n < 32; n++) {
		snprintf(tag, sizeof(tag), "slotRomType%.2u", n);
		found |= word(field(data, size, tag)) == type;
	}
	free(state);
	return found;
}

/* what the core reports is what it does: the sound of a frame lasts one frame */
static void check_rate(int hertz)
{
	struct retro_system_av_info info;
	double rate;

	frames(30);
	samples = 0;
	frames(100);
	rate = 44100.0 * 100 / samples;
	retro_get_system_av_info(&info);
	check(fabs(rate - hertz) < 0.5, "it runs at %.2f Hz, want %d", rate, hertz);
	check(fabs(info.timing.fps - rate) < 0.2, "%.2f Hz reported, runs at %.2f", info.timing.fps, rate);
	check(retro_get_region() == (hertz == 50 ? RETRO_REGION_PAL : RETRO_REGION_NTSC), "the region");
}

/* ---- which machine -------------------------------------------------------- */

static char cartridge[512], disk[512], tape[512], coleco_game[512];

/* expected: the machine and the main ROM it runs, or the message (with no machine) */
static void expect(const char *game, const char *machine, const char *rom, const char *text, int hertz)
{
	const unsigned char *who;
	bool opened = load(game);

	check(opened == (machine != NULL), "opens: %d (%s)", opened, message);
	if (!machine) {
		check(!strcmp(message, text), "the message is \"%s\", want \"%s\"", message, text);
		check(messages == 1, "one message");
		retro_deinit();
		return;
	}
	if (!opened)
		return;
	check(!messages, "no message (%s)", message);
	frames(20);
	check(!strcmp(machine_name(), machine), "runs on %s, want %s", machine_name(), machine);
	who = results();
	if (rom)
		check(who && !strcmp((const char *)who + strlen(ID), rom), "BIOS %s, want %s",
		      who ? (const char *)who + strlen(ID) : "none", rom);
	else
		check(!who, "no BIOS of the user runs");
	check_rate(hertz);
	unload();
}

struct row {
	const char *name, *files;
	const char *cart;	/* the machine of a cartridge */
	const char *disk, *tape;	/* the machine, or the message after a '!' */
};

#define PLUS "MSX2P.rom MSX2PEXT.rom "
#define TWO "MSX2.rom MSX2EXT.rom "
#define NOTHING "!Missing in bios/: MSX2P.rom, MSX2PEXT.rom"
static const struct row rows[] = {
	{ "all", PLUS TWO "MSX.rom PANASONICDISK.rom PHILIPSDISK.rom MSX2PMUS.rom", "MSX2+", "MSX2+", "MSX2+" },
	{ "MSX2 only", TWO "PHILIPSDISK.rom MSX2PMUS.rom", "MSX2", "MSX2", "MSX2" },
	{ "MSX only", "MSX.rom PHILIPSDISK.rom", "MSX", "MSX", "MSX" },
	{ "no disk ROM", PLUS TWO "MSX.rom MSX2PMUS.rom", "MSX2+", "!Missing in bios/: PANASONICDISK.rom", "MSX2+" },
	{ "MSX2 without its disk ROM", TWO, "MSX2", "!Missing in bios/: PHILIPSDISK.rom", "MSX2" },
	{ "no disk ROM of the MSX2+", PLUS TWO "PHILIPSDISK.rom", "MSX2+", "MSX2", "MSX2+" },
	{ "no FM", PLUS "PANASONICDISK.rom", "MSX2+", "MSX2+", "MSX2+" },
	{ "half an MSX2+ and an MSX", "MSX2P.rom PANASONICDISK.rom MSX.rom PHILIPSDISK.rom", "MSX", "MSX", "MSX" },
	{ "half of each", "MSX2P.rom MSX2.rom", "MSX2+ - C-BIOS",
	  "!Missing in bios/: MSX2PEXT.rom, PANASONICDISK.rom", "!Missing in bios/: MSX2PEXT.rom" },
	{ "nothing", "", "MSX2+ - C-BIOS", NOTHING ", PANASONICDISK.rom", NOTHING },
};

static int hertz_of(const char *machine)
{
	/* the fake MSX2P.rom asks for 60; C-BIOS runs at 60, whatever its main ROM says */
	return !strcmp(machine, "MSX2+") || strstr(machine, "C-BIOS") ? 60 : 50;
}

static void test_row(const struct row *row, int where, int media)
{
	const char *games[] = { cartridge, disk, tape };
	const char *want = media == 0 ? row->cart : media == 1 ? row->disk : row->tape;
	bool original = want[0] != '!' && !strstr(want, "C-BIOS");
	char rom[64], path[512];

	new_bios();
	put_files(row->files, where);
	/* a file of C-BIOS loose in bios/ is never used */
	snprintf(path, sizeof(path), "%s/cbios_main_msx2+.rom", bios);
	main_rom(path, "loose C-BIOS", 0, false, false);
	if (want[0] == '!') {
		expect(games[media], NULL, NULL, want + 1, 0);
		return;
	}
	snprintf(rom, sizeof(rom), "%s.rom %s", !strcmp(want, "MSX2+") ? "MSX2P" : want,
		 where & LOOSE ? "loose" : "folder");
	expect(games[media], want, original ? rom : NULL, NULL, hertz_of(want));
}

static void test_rows(void)
{
	static const char *const media[] = { "cartridge", "disk", "tape" };
	static const char *const places[] = { "", "loose", "in the blueMSX folder", "in both" };
	char name[128];
	unsigned n;
	int where, m;

	for (n = 0; n < sizeof(rows) / sizeof(rows[0]); n++)
		for (where = LOOSE; where <= (LOOSE | FOLDER); where++)
			for (m = 0; m < 3; m++) {
				snprintf(name, sizeof(name), "%s, %s, %s", rows[n].name, places[where], media[m]);
				label = name;
				fflush(stdout);
				if (!fork()) {
					test_row(&rows[n], where, m);
					fflush(stdout);
					_exit(0);
				}
				int status;
				wait(&status);
				check(status == 0, "ended with status %x", status);
			}
}

/* the slots that the files give, on our config.ini */
static void test_slots(void)
{
	new_bios();
	put_files(PLUS, LOOSE);
	check(load(cartridge), "opens");
	check(!has_slot(57) && !has_slot(78), "no disk drive and no FM without their files");
	unload();
	put_files("PANASONICDISK.rom MSX2PMUS.rom", LOOSE);
	check(load(cartridge), "opens");
	check(has_slot(57) && has_slot(78), "disk drive and FM");
	unload();
}

/* a blueMSX folder of the user: its config.ini asks for MoonSound, Kanji and X-BASIC too */
static void test_user_folder(void)
{
	new_bios();
	shell("cp '%s' '%s/Machines/MSX2+/config.ini'", upstream_ini, bios);
	put_files(PLUS, FOLDER);
	expect(cartridge, "MSX2+", "MSX2P.rom folder", NULL, 60);
	expect(disk, NULL, NULL, "Missing in bios/: PANASONICDISK.rom", 0);
	load(cartridge);
	check(!has_slot(79) && !has_slot(24) && !has_slot(42), "none of the missing extensions");
	unload();
	put_files("PANASONICDISK.rom MSX2PMUS.rom KANJI.rom MOONSOUND.rom MSXKANJI.rom XBASIC2.rom", FOLDER);
	expect(disk, "MSX2+", "MSX2P.rom folder", NULL, 60);
	load(cartridge);
	check(has_slot(79) && has_slot(24) && has_slot(42), "all the extensions");
	unload();
}

static void test_chosen(void)
{
	new_bios();
	put_files(rows[0].files, LOOSE);
	machine_option = "MSX2";
	expect(cartridge, "MSX2", "MSX2.rom loose", NULL, 50);
	expect(disk, "MSX2", "MSX2.rom loose", NULL, 50);
	machine_option = "MSX";
	expect(cartridge, "MSX", "MSX.rom loose", NULL, 50);
	machine_option = "MSX - C-BIOS";
	expect(cartridge, "MSX - C-BIOS", NULL, NULL, 60);
	expect(disk, NULL, NULL, "The chosen machine does not open this file", 0);
	expect(tape, NULL, NULL, "The chosen machine does not open this file", 0);
	machine_option = "Auto";
	expect(cartridge, "MSX2+", "MSX2P.rom loose", NULL, 60);
	new_bios();
	machine_option = "MSX2";
	expect(cartridge, NULL, NULL, "Missing in bios/: MSX2.rom, MSX2EXT.rom", 0);
	machine_option = "MSXturboR";
	expect(cartridge, NULL, NULL, "Missing in bios/: Machines/MSXturboR/config.ini", 0);
	machine_option = NULL;
}

/* a Japanese MSX2 BIOS starts at 60 Hz: the rate comes from the file, not from the name */
static void test_rate(void)
{
	char path[512];

	new_bios();
	put_files(TWO, LOOSE);
	snprintf(path, sizeof(path), "%s/MSX2.rom", bios);
	main_rom(path, "60 Hz", 2, false, false);
	expect(cartridge, "MSX2", "60 Hz", NULL, 60);
}

static void test_coleco(void)
{
	char path[512];

	new_bios();
	put_files(rows[0].files, LOOSE);	/* an MSX BIOS does not stand in for it */
	expect(coleco_game, NULL, NULL, "Missing in bios/: coleco.rom", 0);
	setenv("LANG", "pt_BR.UTF-8", 1);
	expect(coleco_game, NULL, NULL, "Falta em bios/: coleco.rom", 0);
	setenv("LANG", "es", 1);
	expect(coleco_game, NULL, NULL, "Falta en bios/: coleco.rom", 0);
	message_version = 0;
	expect(coleco_game, NULL, NULL, "Falta en bios/: coleco.rom", 0);
	message_version = 1;
	unsetenv("LANG");
	snprintf(path, sizeof(path), "%s/Machines/COL - ColecoVision/coleco.rom", bios);
	coleco_rom(path);
	expect(coleco_game, "COL - ColecoVision", "coleco", NULL, 60);
	new_bios();
	snprintf(path, sizeof(path), "%s/coleco.rom", bios);
	coleco_rom(path);
	expect(coleco_game, "COL - ColecoVision", "coleco", NULL, 60);
}

/* the launcher takes a BIOS file in any of the three folders, for both systems; so does the core:
 * loose first, then the folder of the config.ini, then the other one */
static void test_other_folder(void)
{
	char path[512];

	new_bios();
	snprintf(path, sizeof(path), "%s/Machines/Shared Roms/coleco.rom", bios);
	coleco_rom(path);
	expect(coleco_game, "COL - ColecoVision", "coleco", NULL, 60);
	new_bios();
	put_files("MSX2EXT.rom PHILIPSDISK.rom", FOLDER);
	snprintf(path, sizeof(path), "%s/Machines/COL - ColecoVision/MSX2.rom", bios);
	main_rom(path, "other folder", 2, true, false);
	expect(cartridge, "MSX2", "other folder", NULL, 50);
	expect(disk, "MSX2", "other folder", NULL, 50);
	put_file("MSX2.rom", FOLDER);
	expect(cartridge, "MSX2", "MSX2.rom folder", NULL, 50);
	put_file("MSX2.rom", LOOSE);
	expect(cartridge, "MSX2", "MSX2.rom loose", NULL, 50);
}

static void test_languages(void)
{
	new_bios();
	setenv("LANG", "pt_BR.UTF-8", 1);
	expect(tape, NULL, NULL, "Faltam em bios/: MSX2P.rom, MSX2PEXT.rom", 0);
	setenv("LANG", "es_ES.UTF-8", 1);
	expect(tape, NULL, NULL, "Faltan en bios/: MSX2P.rom, MSX2PEXT.rom", 0);
}

/* a BIOS that the machine does not take, and then the right one, without closing the frontend */
static void test_bad_file(void)
{
	char path[512];

	new_bios();
	snprintf(path, sizeof(path), "%s/coleco.rom", bios);
	memset(image, 0, sizeof(image));
	write_file(image, sizeof(image), "%s", path);
	expect(coleco_game, NULL, NULL, "The BIOS in bios/ does not start", 0);
	write_file(image, 0, "%s", path);
	expect(coleco_game, NULL, NULL, "Missing in bios/: coleco.rom", 0);
	coleco_rom(path);
	expect(coleco_game, "COL - ColecoVision", "coleco", NULL, 60);
}

/* ---- save states ----------------------------------------------------------- */

static unsigned char *take_state(const char *game)
{
	unsigned char *state;

	if (!load(game))
		die("the game does not open");
	frames(100);
	state = new_state();
	unload();
	return state;
}

static void refused(const unsigned char *state, size_t size, const char *what, const char *text)
{
	unsigned char *before = new_state(), *after, *copy = malloc(size);

	memcpy(copy, state, size);	/* its real size, for a read past the end */
	message[0] = 0;
	check(!retro_unserialize(copy, size), "%s: refused", what);
	check(!strcmp(message, text), "%s: the message is \"%s\"", what, message);
	after = new_state();
	check(same_state(before, after), "%s: the running game did not change", what);
	free(before);
	free(after);
	free(copy);
}

#define OTHER "Not loaded: this state is from another BIOS"

static void test_states(void)
{
	unsigned char *cbios, *plus, *no_fm, *other_file, *coleco, *a, *b, *c;
	char path[512];

	/* the states, each from its own machine */
	new_bios();
	cbios = take_state(cartridge);
	snprintf(path, sizeof(path), "%s/coleco.rom", bios);
	coleco_rom(path);
	coleco = take_state(coleco_game);
	put_files(PLUS "PANASONICDISK.rom", LOOSE);
	no_fm = take_state(cartridge);
	put_file("MSX2PMUS.rom", LOOSE);
	snprintf(path, sizeof(path), "%s/MSX2P.rom", bios);
	main_rom(path, "another MSX2+", 0, false, false);
	other_file = take_state(cartridge);
	put_file("MSX2P.rom", LOOSE);
	plus = take_state(cartridge);

	/* back in the original machine: exact, now and 60 frames later */
	check(load(cartridge), "opens");
	frames(7);
	check(retro_unserialize(plus, STATE), "its own state loads (%s)", message);
	a = new_state();
	check(same_state(a, plus), "the state comes back exact");
	frames(60);
	b = new_state();
	check(memcmp(a, b, STATE), "the machine goes on after the load");
	retro_unserialize(plus, STATE);
	refused(cbios, STATE, "a state of C-BIOS", OTHER);
	refused(no_fm, STATE, "a state without the FM file", OTHER);
	refused(other_file, STATE, "a state of another MSX2P.rom", OTHER);
	refused(coleco, STATE, "a state of the ColecoVision", OTHER);
	refused(plus, 1000, "a cut state", "");
	refused(plus, 0, "an empty state", "");
	memset(a, 0xFF, STATE);
	refused(a, STATE, "noise", "");
	memset(a, 0, STATE);
	refused(a, STATE, "zeros", "");
	frames(60);
	c = new_state();
	check(same_state(b, c), "after the refusals the game runs as if they had not been");
	unload();

	/* the same files in the other place are the same machine */
	new_bios();
	put_files(PLUS "PANASONICDISK.rom MSX2PMUS.rom", FOLDER);
	main_rom(strcat(strcpy(path, bios), "/Machines/Shared Roms/MSX2P.rom"), "MSX2P.rom loose", 0, false, false);
	check(load(cartridge), "opens");
	check(retro_unserialize(plus, STATE), "a state from before the files moved loads");
	unload();

	/* and the other way: in C-BIOS and in the ColecoVision, in Portuguese */
	setenv("LANG", "pt", 1);
	new_bios();
	check(load(cartridge), "opens");
	refused(plus, STATE, "an original state in C-BIOS", "Não carregado: este estado é de outra BIOS");
	check(retro_unserialize(cbios, STATE), "the C-BIOS state loads in C-BIOS");
	unload();
	snprintf(path, sizeof(path), "%s/coleco.rom", bios);
	coleco_rom(path);
	check(load(coleco_game), "opens");
	setenv("LANG", "es", 1);
	refused(cbios, STATE, "an MSX state in the ColecoVision", "No cargado: este estado es de otra BIOS");
	unload();
}

/* the ColecoVision reads the stick or the keypad, and the state knows which */
static void test_coleco_state(void)
{
	unsigned char *stick, *a, *b;
	const unsigned char *r;
	char path[512];

	new_bios();
	snprintf(path, sizeof(path), "%s/coleco.rom", bios);
	coleco_rom(path);
	check(load(coleco_game), "opens");
	pad = 1 << RETRO_DEVICE_ID_JOYPAD_START;	/* keypad 1 */
	frames(20);
	r = results();
	if (!r)
		die("the fake BIOS does not run");
	check(r[0x21] == 0 && r[0x20] == 0x7F, "the stick is selected: %02x", r[0x20]);
	stick = new_state();
	frames(10);
	a = new_state();
	frames(200);
	check(r[0x21] == 1 && r[0x20] == 0x7D, "the keypad is selected: %02x", r[0x20]);
	check(retro_unserialize(stick, STATE), "the state loads");
	frames(10);
	check(r[0x21] == 0 && r[0x20] == 0x7F, "the stick is selected again: %02x", r[0x20]);
	b = new_state();
	check(same_state(a, b), "and the machine is exact");
	unload();
	pad = 0;
}

/* ---- disks ----------------------------------------------------------------- */

static int sector_value(void)
{
	const unsigned char *r;
	int n;

	for (n = 0; n < 400; n++) {
		retro_run();
		r = results();
		if (r && r[DONE] == 1)	/* the RAM starts with FFh */
			return r[VALUE];
	}
	return -1;
}

static void disk_bios(void)
{
	char path[512];

	new_bios();
	put_files("MSX.rom PHILIPSDISK.rom", LOOSE);
	snprintf(path, sizeof(path), "%s/MSX.rom", bios);
	main_rom(path, "disk", 0, true, true);
}

/* what a game writes in a disk that RetroArch took out of a .zip, into a folder that goes away */
static void test_disk_write(void)
{
	char path[512];
	int n, value;

	disk_bios();
	snprintf(path, sizeof(path), "%s/Game One.dsk", temp);
	for (n = 0; n < 3; n++) {
		shell("rm -rf '%s' && mkdir -p '%s' && cp '%s' '%s'", temp, temp, disk, path);
		check(load(path), "opens (%s)", message);
		value = sector_value();
		check(value == n, "session %d reads %d", n + 1, value);
		unload();	/* at once: the write is not one second old */
		shell("cmp -s '%s' '%s'", disk, path);
	}
	shell("test -s '%s/Game One.dsk.sav'", saves);
}

static unsigned crc32(const unsigned char *data, size_t size)
{
	unsigned crc = ~0u;
	int n;

	while (size--)
		for (crc ^= *data++, n = 0; n < 8; n++)
			crc = crc >> 1 ^ (crc & 1 ? 0xEDB88320 : 0);
	return ~crc;
}

/* a .zip with one stored file */
static void zip(const char *path, const char *name, const unsigned char *data, unsigned size)
{
	unsigned char head[46] = "PK\3\4", end[22] = "PK\5\6";
	unsigned crc = crc32(data, size), length = strlen(name), start = 30 + length + size, total_size = 46 + length;
	FILE *f = fopen(path, "wb");

	if (!f)
		die(path);
	head[4] = 10;
	memcpy(head + 14, &crc, 4);
	memcpy(head + 18, &size, 4);
	memcpy(head + 22, &size, 4);
	head[26] = length;
	fwrite(head, 1, 30, f);
	fwrite(name, 1, length, f);
	fwrite(data, 1, size, f);
	memmove(head + 6, head + 4, 26);
	memcpy(head, "PK\1\2\12", 6);
	memset(head + 32, 0, 14);
	fwrite(head, 1, 46, f);
	fwrite(name, 1, length, f);
	end[8] = end[10] = 1;
	memcpy(end + 12, &total_size, 4);
	memcpy(end + 16, &start, 4);
	fwrite(end, 1, 22, f);
	if (fclose(f))
		die(path);
}

/* an .m3u of two loose disks, and one of two zipped ones: the first starts, the second goes in */
static void test_m3u(void)
{
	static unsigned char data[2][737280];
	char path[512], list[128];
	int zipped, n;

	for (n = 0; n < 2; n++) {
		memset(data[n], 0x40 + 0x20 * n, sizeof(data[n]));
		write_file(data[n], sizeof(data[n]), "%s/Side %c.dsk", work, 'A' + n);
		snprintf(path, sizeof(path), "%s/Zip %c.zip", work, 'A' + n);
		zip(path, n ? "b.dsk" : "a.dsk", data[n], sizeof(data[n]));
	}
	for (zipped = 0; zipped < 2; zipped++) {
		disk_bios();
		snprintf(path, sizeof(path), "%s/list%d.m3u", work, zipped);
		snprintf(list, sizeof(list), zipped ? "Zip A.zip\nZip B.zip\n" : "Side A.dsk\nSide B.dsk\n");
		write_file(list, strlen(list), "%s", path);
		check(load(path), "opens (%s)", message);
		n = sector_value();
		check(n == 0x40, "%s: the first disk reads %02x", zipped ? "zipped" : "loose", n);
		check(disk_control && disk_control->get_num_images() == 2, "two disks");
		disk_control->set_eject_state(true);
		disk_control->set_image_index(1);
		disk_control->set_eject_state(false);
		frames(10);
		retro_reset();
		memset((void *)results(), 0, 0x40);
		n = sector_value();
		check(n == 0x60, "%s: the second disk reads %02x", zipped ? "zipped" : "loose", n);
		unload();
		check(load(path), "opens again");
		n = sector_value();
		check(n == 0x41, "%s: what was written in the first disk is back: %02x", zipped ? "zipped" : "loose", n);
		unload();
	}
}

static void run(const char *name, void (*test)(void))
{
	int status;

	label = name;
	fflush(stdout);
	if (!fork()) {
		test();
		fflush(stdout);
		_exit(0);
	}
	wait(&status);
	check(status == 0, "ended with status %x", status);
}

int main(int argc, char **argv)
{
	static unsigned char blank[737280];
	static unsigned char game[0x4000] = { 'A', 'B' };
	static const unsigned char tape_head[] = { 0x1F, 0xA6, 0xDE, 0xBA, 0xCC, 0x13, 0x7D, 0x74 };

	if (argc != 4) {
		fprintf(stderr, "usage: machine_test <seed> <config.ini of the upstream MSX2+> <work dir>\n");
		return 2;
	}
	seed = argv[1];
	upstream_ini = argv[2];
	work = argv[3];
	total = mmap(NULL, sizeof(*total), PROT_READ | PROT_WRITE, MAP_SHARED | MAP_ANONYMOUS, -1, 0);
	unsetenv("LANG");
	snprintf(bios, sizeof(bios), "%s/bios", work);
	snprintf(saves, sizeof(saves), "%s/saves", work);
	snprintf(temp, sizeof(temp), "%s/extracted", work);
	mkdir(saves, 0755);
	snprintf(cartridge, sizeof(cartridge), "%s/game.rom", work);
	write_file(game, sizeof(game), "%s", cartridge);
	snprintf(disk, sizeof(disk), "%s/game.dsk", work);
	write_file(blank, sizeof(blank), "%s", disk);
	snprintf(tape, sizeof(tape), "%s/game.cas", work);
	write_file(tape_head, sizeof(tape_head), "%s", tape);
	game[0] = 0x55;
	game[1] = 0xAA;
	snprintf(coleco_game, sizeof(coleco_game), "%s/game.col", work);
	write_file(game, sizeof(game), "%s", coleco_game);

	test_rows();
	run("slots", test_slots);
	run("blueMSX folder of the user", test_user_folder);
	run("chosen machine", test_chosen);
	run("refresh rate of the file", test_rate);
	run("ColecoVision", test_coleco);
	run("the other folder", test_other_folder);
	run("languages", test_languages);
	run("bad BIOS file", test_bad_file);
	run("save states", test_states);
	run("ColecoVision save state", test_coleco_state);
	run("disk write", test_disk_write);
	run("m3u", test_m3u);
	printf("machine: %d checks, %d failure(s)\n", total->checks, total->failures);
	return total->failures != 0;
}
