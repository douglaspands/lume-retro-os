/* msx-core 5.2: the key map of each game (0011-lume-key-map.patch), seen from inside the emulated
 * machine. The frontend, the programs and the tables of the default map are the ones of
 * pad_test.c, included below: nothing proprietary.
 *
 *   keys_test msx|coleco <system dir> <work dir>
 *
 * Each case opens the game in a process of its own. The clock of the core and its stat() come
 * from here: a second passes at once, and the looks at the user file are counted. Run by
 * tests/bluemsx/run_pad_test.sh in the builder. */
#define _GNU_SOURCE
#define main pad_test_main
#include "pad_test.c"
#undef main

#include <fcntl.h>
#include <sys/mman.h>
#include <sys/stat.h>
#include <sys/syscall.h>
#include <sys/wait.h>
#include <time.h>
#include <unistd.h>

/* ---- the clock and the files of the core --------------------------------- */

static long clock_offset;	/* seconds */
static int looks;		/* stat() calls for a user file */

int clock_gettime(clockid_t id, struct timespec *ts)
{
	int status = syscall(SYS_clock_gettime, id, ts);

	if (id == CLOCK_MONOTONIC)
		ts->tv_sec += clock_offset;
	return status;
}

int stat(const char *restrict path, struct stat *restrict st)
{
	size_t length = strlen(path);

	looks += length > 5 && !strcmp(path + length - 5, ".keys");
	return fstatat(AT_FDCWD, path, st, 0);
}

static char keys_dir[256], card_table[300], image_table[300], log_file[300], game[300], game_id[32];

static void next_second(void)
{
	clock_offset += 2;
	frames(3);
}

/* CRC-32 bit by bit, not the one of the core */
static void code_of(const unsigned char *data, size_t size, char *code)
{
	uint32_t crc = ~0u;
	size_t n;
	int k;

	for (n = 0; n < size; n++)
		for (crc ^= data[n], k = 0; k < 8; k++)
			crc = crc >> 1 ^ (crc & 1 ? 0xEDB88320u : 0);
	sprintf(code, "%08x-%zu", ~crc, size);
}

static void put_text(const char *path, const char *text)
{
	char part[320];

	snprintf(part, sizeof(part), "%s.part", path);
	write_file(part, (const unsigned char *)text, strlen(text));
	if (rename(part, path)) {
		perror(path);
		exit(2);
	}
}

static const char *user_path(void)
{
	static char path[300];

	snprintf(path, sizeof(path), "%s/%s.keys", keys_dir, game_id);
	return path;
}

static void user_file(const char *text)
{
	put_text(user_path(), text);
}

/* the lines of the log with this text */
static int told(const char *text)
{
	static char all[1 << 20];
	FILE *f = fopen(log_file, "r");
	size_t size = f ? fread(all, 1, sizeof(all) - 1, f) : 0;
	const char *p = all;
	int count = 0;

	all[size] = '\0';
	if (f)
		fclose(f);
	while ((p = strstr(p, text))) {
		p++;
		count++;
	}
	return count;
}

static const char *text_of(unsigned port, unsigned device, unsigned id)
{
	unsigned n;

	for (n = 0; n < described_count; n++)
		if (described[n].port == port && described[n].device == device && described[n].id == id)
			return described[n].description;
	return "";
}

static void check_text(unsigned device, unsigned id, const char *want)
{
	const char *have = text_of(0, device, id);

	check(!strcmp(have, want), "description of %u: \"%s\", want \"%s\"", id, have, want);
}

/* ---- the machines ---------------------------------------------------------- */

static unsigned char msx_rom[0x4000];

static void make_msx(void)
{
	memcpy(msx_rom, "AB\x10\x40", 4);
	memcpy(msx_rom + 0x10, msx_code, sizeof(msx_code));
	memcpy(msx_rom + 0x60, MAGIC, 8);
	snprintf(game, sizeof(game), "%s/keys.rom", work_dir);
	write_file(game, msx_rom, sizeof(msx_rom));
	code_of(msx_rom, sizeof(msx_rom), game_id);
}

static void make_coleco(void)
{
	static unsigned char bios[0x2000], cartridge[0x4000] = { 0x55, 0xAA };
	char path[512];

	memcpy(bios, "\xF3\x31\xF0\x73\xC3\x70\x00", 7);
	memcpy(bios + 0x66, "\xED\x45", 2);
	memcpy(bios + 0x70, coleco_code, sizeof(coleco_code));
	memcpy(bios + 0xA0, MAGIC, 8);
	snprintf(path, sizeof(path), "%s/Machines/COL - ColecoVision/coleco.rom", system_dir);
	write_file(path, bios, sizeof(bios));
	snprintf(game, sizeof(game), "%s/keys.col", work_dir);
	write_file(game, cartridge, sizeof(cartridge));
	code_of(cartridge, sizeof(cartridge), game_id);
}

/* the buttons that a file can change, with the names of the files */
static const struct { const char *name; int id; } changes[] = {
	{ "a", RETRO_DEVICE_ID_JOYPAD_A }, { "b", RETRO_DEVICE_ID_JOYPAD_B },
	{ "x", RETRO_DEVICE_ID_JOYPAD_X }, { "y", RETRO_DEVICE_ID_JOYPAD_Y },
	{ "start", RETRO_DEVICE_ID_JOYPAD_START }, { "l1", RETRO_DEVICE_ID_JOYPAD_L },
	{ "r1", RETRO_DEVICE_ID_JOYPAD_R }, { "l2", RETRO_DEVICE_ID_JOYPAD_L2 },
	{ "r2", RETRO_DEVICE_ID_JOYPAD_R2 }, { "l3", RETRO_DEVICE_ID_JOYPAD_L3 },
	{ "r3", RETRO_DEVICE_ID_JOYPAD_R3 },
	{ "select", RETRO_DEVICE_ID_JOYPAD_SELECT },	/* from here on, only the ColecoVision */
	{ "rs_up", -1 }, { "rs_down", -1 }, { "rs_left", -1 }, { "rs_right", -1 },
};
#define MSX_CHANGES 11
#define COLECO_CHANGES 16

static void hold(int player, int change, bool down)
{
	pads[player] = down && changes[change].id >= 0 ? BIT(changes[change].id) : 0;
	stick_x[player] = !down ? 0 : change == 14 ? -32767 : change == 15 ? 32767 : 0;
	stick_y[player] = !down ? 0 : change == 12 ? -32767 : change == 13 ? 32767 : 0;
}

/* ---- MSX --------------------------------------------------------------------- */

/* every key by its place in the matrix of the international MSX, row by row */
static const char *const matrix[11][8] = {
	{ "0", "1", "2", "3", "4", "5", "6", "7" },
	{ "8", "9", "minus", "equals", "backslash", "lbracket", "rbracket", "semicolon" },
	{ "quote", "backquote", "comma", "period", "slash", "accent", "a", "b" },
	{ "c", "d", "e", "f", "g", "h", "i", "j" },
	{ "k", "l", "m", "n", "o", "p", "q", "r" },
	{ "s", "t", "u", "v", "w", "x", "y", "z" },
	{ "shift", "ctrl", "graph", "caps", "code", "f1", "f2", "f3" },
	{ "f4", "f5", "esc", "tab", "stop", "bs", "select", "enter" },
	{ "space", "home", "ins", "del", "left", "up", "down", "right" },
	{ "nummul", "numadd", "numdiv", "num0", "num1", "num2", "num3", "num4" },
	{ "num5", "num6", "num7", "num8", "num9", "numsub", "numcomma", "numperiod" },
};

/* the keyboard and both ports hold exactly the key of this name (with the other names of the files) */
static void expect_key(int player, const char *key, const char *what)
{
	unsigned char image[MSX_COUNTER];
	int row, bit, n;
	bool ok = true, known = !strcmp(key, "none");

	memset(image, 0xFF, sizeof(image));
	for (row = 0; row < 11; row++)
		for (bit = 0; bit < 8; bit++)
			if (!strcmp(matrix[row][bit], key) || (!strcmp(key, "joy1+space") && row == 8 && !bit)) {
				image[row] &= ~(1 << bit);
				known = true;
			}
	if (!strncmp(key, "joy", 3)) {
		image[MSX_JOY1 + player] &= key[3] == '1' ? ~0x10 : ~0x20;
		known = true;
	}
	check(known, "the test knows the key %s", key);
	for (n = 0; n < MSX_COUNTER; n++)
		ok = ok && !((results[n] ^ image[n]) & (n >= MSX_JOY1 ? 0x3F : 0xFF));
	check(ok, "%s: want only the key %s", what, key);
}

/* the default of each button, by its name in the files */
static const char *const msx_defaults[MSX_CHANGES] = {
	"joy1+space", "joy2", "m", "n", "f1", "f2", "f3", "f4", "f5", "1", "enter"
};

static void expect_map(const char *const *map, const char *what)
{
	char label[100];
	int n;

	for (n = 0; n < MSX_CHANGES; n++) {
		snprintf(label, sizeof(label), "%s, %s", what, changes[n].name);
		hold(0, n, true);
		frames(3);
		expect_key(0, map[n], label);
		hold(0, n, false);
		frames(3);
		expect_key(0, "none", label);
	}
}

static void msx_no_files(void)
{
	int first;

	start(game, MSX_COUNTER);
	msx_buttons(0);
	next_second();
	msx_buttons(0);
	check_texts("no files", msx_texts[0], 22);
	check(!told("keys:"), "no line in the log without files");
	/* the cost: one look per second, whatever the number of frames */
	clock_offset += 2;
	first = looks;
	frames(200);
	check(looks == first + 1, "%d looks at the user file in 200 frames of one second", looks - first);
}

static void msx_every_key(void)
{
	static const char *names[88 + 4] = { "none", "joy1", "joy2", "joy1+space" };
	const char *map[MSX_CHANGES];
	char text[1000];
	int turn, n, row;

	for (row = 0; row < 11; row++)
		for (n = 0; n < 8; n++)
			names[4 + row * 8 + n] = matrix[row][n];
	start(game, MSX_COUNTER);
	for (turn = 0; turn < 9; turn++) {
		for (*text = n = 0; n < MSX_CHANGES; n++) {
			map[n] = names[(turn * MSX_CHANGES + n) % 92];
			sprintf(text + strlen(text), "%s = %s\n", changes[n].name, map[n]);
		}
		user_file(text);
		next_second();
		expect_map(map, "every key");
	}
	/* the direction and Select stay, and so does the gamepad of player 2 */
	pads[0] = BIT(RETRO_DEVICE_ID_JOYPAD_UP);
	frames(3);
	msx_expect("J1U UP", "the direction with a map");
	pads[0] = 0;
	pads[1] = BUTTON_A;
	frames(3);
	msx_expect("J2A", "player 2 with a map");
	pads[1] = 0;
	user_file("x = space\ny = joy1\n");
	next_second();
	pads[0] = BIT(RETRO_DEVICE_ID_JOYPAD_X) | BIT(RETRO_DEVICE_ID_JOYPAD_Y) | BUTTON_A;
	frames(3);
	msx_expect("J1A SPACE", "three buttons on the same key");
	pads[0] = BIT(RETRO_DEVICE_ID_JOYPAD_X);
	frames(3);
	msx_expect("SPACE", "one of the three still down");
}

/* the two keys of the Japanese keyboards are in row 11, which another program reads */
static void msx_japanese(void)
{
	msx_rom[0x10 + 16] = 12;
	check(msx_code[15] == 0x06 && msx_code[16] == 0x0B, "the program counts its rows here");
	write_file(game, msx_rom, sizeof(msx_rom));
	code_of(msx_rom, sizeof(msx_rom), game_id);
	user_file("x = torikeshi\ny = jikkou\n");
	start(game, MSX_COUNTER + 1);
	pads[0] = BIT(RETRO_DEVICE_ID_JOYPAD_X);
	frames(3);
	check(results[11] == 0xF7, "torikeshi: row 11 is %02x", results[11]);
	pads[0] = BIT(RETRO_DEVICE_ID_JOYPAD_Y);
	frames(3);
	check(results[11] == 0xFD, "jikkou: row 11 is %02x", results[11]);
}

static void msx_layers(void)
{
	static const char *const three[MSX_CHANGES] = {
		"joy2", "w", "f1", "e", "f1", "f2", "f3", "f4", "none", "z", "enter" };
	static const char *const two[MSX_CHANGES] = {
		"joy2", "f5", "f1", "e", "f1", "f2", "f3", "f4", "r", "z", "enter" };
	char text[1000];

	/* image: b, x, y, r2, l3; card: b, x, r2; user: b, r2. By CRC and by SHA-1 */
	snprintf(text, sizeof(text),
		 "# image\n[00000000-1]\nx = 9\n\n[%s]\na = joy2  # comment\nb = q\nx = q\ny = e\nr2 = q\nl3 = z\n"
		 "profile = joystick\n[11111111-1]\na = 8\nl3 = 8\n", game_id);
	put_text(image_table, text);
	snprintf(text, sizeof(text), "[%s]\n[00000000-1]\n# of both\nb = f5\nx = f1\n\nr2 = r\n[00000000-2]\nb = 8\n", game_id);
	put_text(card_table, text);
	user_file("b = w\r\nr2=none\r\n");
	start(game, MSX_COUNTER);
	expect_map(three, "three layers");
	pads[0] = BIT(RETRO_DEVICE_ID_JOYPAD_LEFT);
	frames(3);
	msx_expect("J1L", "the profile of the table");
	set_profile("keyboard");
	frames(3);
	msx_expect("LEFT", "the option of the player wins over the profile of the table");
	set_profile("both");
	pads[0] = 0;
	frames(3);
	check_text(RETRO_DEVICE_JOYPAD, RETRO_DEVICE_ID_JOYPAD_B, "Key W");
	check_text(RETRO_DEVICE_JOYPAD, RETRO_DEVICE_ID_JOYPAD_X, "Key F1");
	check_text(RETRO_DEVICE_JOYPAD, RETRO_DEVICE_ID_JOYPAD_A, "Button 2");
	check_text(RETRO_DEVICE_JOYPAD, RETRO_DEVICE_ID_JOYPAD_R2, "");
	/* the user gives up: back to the tables, which are read only at the load */
	unlink(card_table);
	put_text(image_table, "");
	unlink(user_path());
	next_second();
	expect_map(two, "without the user file");
	check_text(RETRO_DEVICE_JOYPAD, RETRO_DEVICE_ID_JOYPAD_B, "Key F5");
}

/* the sections by SHA-1, with the sum of the sha1sum program */
static void msx_sha1(void)
{
	const char *map[MSX_CHANGES];
	char text[1000], sha1[41] = "";
	FILE *sum;

	memcpy(map, msx_defaults, sizeof(map));
	snprintf(text, sizeof(text), "sha1sum '%s'", game);
	sum = popen(text, "r");
	check(sum && fread(sha1, 1, 40, sum) == 40 && !pclose(sum), "sha1sum");
	/* a row of three sections shares its lines; one of its own after an empty line has none */
	snprintf(text, sizeof(text), "[00000000-1]\n[sha1:%s]\n# between\n[00000000-2]\nx = q\n\n"
		 "[sha1:%s]\n\n[00000000-3]\nx = 9\ny = 9\n[sha1:%.39s]\ny = 9\n", sha1, sha1, sha1);
	put_text(image_table, text);
	snprintf(text, sizeof(text), "[sha1:%s]\nstart = p\n", sha1);
	put_text(card_table, text);
	start(game, MSX_COUNTER);
	map[2] = "q";
	map[4] = "p";
	expect_map(map, "by SHA-1");
}

static void msx_profiles(void)
{
	char text[300];

	snprintf(text, sizeof(text), "[%s]\nprofile = joystick\n", game_id);
	put_text(image_table, text);
	snprintf(text, sizeof(text), "[%s]\nprofile = keyboard\na = joy1\n", game_id);
	put_text(card_table, text);
	start(game, MSX_COUNTER);
	pads[0] = BIT(RETRO_DEVICE_ID_JOYPAD_UP);
	frames(3);
	msx_expect("UP", "the profile of the card");
	pads[0] = BIT(RETRO_DEVICE_ID_JOYPAD_B);
	frames(3);
	msx_expect("GRAPH", "B in the profile of the card");
	pads[0] = BUTTON_A;
	frames(3);
	msx_expect("J1A", "a changed button in a profile");
	pads[0] = 0;
	check_text(RETRO_DEVICE_JOYPAD, RETRO_DEVICE_ID_JOYPAD_UP, "Key Up");
	check_text(RETRO_DEVICE_JOYPAD, RETRO_DEVICE_ID_JOYPAD_A, "Button 1");
}

/* each button held through each kind of change */
static void msx_held(void)
{
	static const char *const steps[] = { "q", "none", "joy1", "joy1+space", "joy2", "graph", "" };
	char text[100], label[100];
	unsigned s;
	int n;

	start(game, MSX_COUNTER);
	for (n = 0; n < MSX_CHANGES; n++) {
		hold(0, n, true);
		frames(3);
		expect_key(0, msx_defaults[n], "held, before");
		for (s = 0; s < sizeof(steps) / sizeof(steps[0]); s++) {
			snprintf(label, sizeof(label), "%s held, to \"%s\"", changes[n].name, steps[s]);
			snprintf(text, sizeof(text), "%s = %s\n", changes[n].name, steps[s]);
			if (*steps[s])
				user_file(text);
			else
				unlink(user_path());
			next_second();
			expect_key(0, *steps[s] ? steps[s] : msx_defaults[n], label);
			if (s % 2) {	/* and let go after it */
				hold(0, n, false);
				frames(3);
				expect_key(0, "none", label);
				hold(0, n, true);
				frames(3);
			}
		}
		hold(0, n, false);
		frames(3);
		expect_key(0, "none", "let go");
	}
}

/* the file appears, changes, changes with the same size, disappears, comes back */
static void msx_during(void)
{
	const char *map[MSX_CHANGES];
	struct timespec same[2] = { { 1000000000, 0 }, { 1000000000, 0 } };
	int fd, n;

	memcpy(map, msx_defaults, sizeof(map));
	start(game, MSX_COUNTER);
	expect_map(map, "before the file");
	check_text(RETRO_DEVICE_JOYPAD, RETRO_DEVICE_ID_JOYPAD_X, "Key M");
	user_file("x = q\n");
	frames(20);
	expect_map(map, "not looked at yet");
	next_second();
	map[2] = "q";
	expect_map(map, "the file appears");
	check_text(RETRO_DEVICE_JOYPAD, RETRO_DEVICE_ID_JOYPAD_X, "Key Q");
	user_file("y = w\n");
	next_second();
	map[2] = "m";
	map[3] = "w";
	expect_map(map, "the file changes");
	check_text(RETRO_DEVICE_JOYPAD, RETRO_DEVICE_ID_JOYPAD_X, "Key M");
	check_text(RETRO_DEVICE_JOYPAD, RETRO_DEVICE_ID_JOYPAD_Y, "Key W");
	/* the same size, date and inode, as on a card with a coarse clock, right after a change */
	utimensat(AT_FDCWD, user_path(), same, 0);
	next_second();
	fd = open(user_path(), O_WRONLY);
	check(write(fd, "y = p\n", 6) == 6, "write");
	close(fd);
	utimensat(AT_FDCWD, user_path(), same, 0);
	next_second();
	map[3] = "p";
	expect_map(map, "the file changes with the same date");
	unlink(user_path());
	next_second();
	map[3] = "n";
	expect_map(map, "the file goes away");
	check_text(RETRO_DEVICE_JOYPAD, RETRO_DEVICE_ID_JOYPAD_Y, "Key N");
	user_file("y = w\n");
	next_second();
	map[3] = "w";
	expect_map(map, "the file comes back");
	/* at rest it is only looked at, not read, and the descriptions are not sent again */
	for (n = 0; n < 5; n++)
		next_second();
	described_count = 0;
	for (n = 0; n < 5; n++)
		next_second();
	check(!described_count, "no descriptions without a change");
}

static void msx_bad_lines(void)
{
	const char *map[MSX_CHANGES];
	char text[2000];
	int n;

	memcpy(map, msx_defaults, sizeof(map));
	user_file("x = q\nselect = w\nup = w\nrs_up = w\ny = fire1\ny = Q\njust text\n= w\n\n# comment\n  y\t=\te  # why\n");
	start(game, MSX_COUNTER);
	map[2] = "q";
	map[3] = "e";
	expect_map(map, "the good lines count");
	check(told("ignored") == 7, "%d lines told, want 7", told("ignored"));
	check(told("line 2 ignored: this button does not change on the MSX") == 1, "the line of Select");
	check(told("line 7 ignored: no \"button = key\"") == 1, "the line without a key");
	for (n = 0; n < 5; n++)
		next_second();
	check(told("ignored") == 7, "each bad line once: %d", told("ignored"));

	user_file("profile = keyboard\n[x]\ny = w\n");
	next_second();
	map[2] = "m";
	map[3] = "w";
	expect_map(map, "no profile and no section in a user file");
	check(told("ignored") == 9, "their lines are told");

	/* a line that is too long, a file of zeros, one with no end */
	memset(text, 'x', sizeof(text));
	strcpy(text + 1500, "\nx = r");
	user_file(text);
	next_second();
	map[2] = "r";
	map[3] = "n";
	expect_map(map, "a long line, and one without its end");
	check(told("ignored: not a text line") == 1, "the long line is told");
	write_file(user_path(), (const unsigned char *)"\0\0\0\nx = q\0\ny = t\n", 16);
	next_second();
	map[2] = "m";
	map[3] = "t";
	expect_map(map, "lines with a zero");
	for (*text = n = 0; n < 200; n++)
		strcat(text, "zz = z\n");
	n = told("ignored");
	user_file(text);
	next_second();
	check(told("ignored") == n + 8, "many bad lines: %d told", told("ignored") - n);
}

static void msx_unreadable(void)
{
	static char huge[70000];
	char text[300];

	/* a folder in the place of each file */
	check(!mkdir(image_table, 0755) && !mkdir(card_table, 0755) && !mkdir(user_path(), 0755), "folders");
	start(game, MSX_COUNTER);
	expect_map(msx_defaults, "folders instead of files");
	check(told("cannot be read") == 3, "%d files told", told("cannot be read"));
	next_second();
	next_second();
	check(told("cannot be read") == 3, "told once");
	rmdir(user_path());
	memset(huge, '#', sizeof(huge) - 1);
	memcpy(huge, "x = q\n", 6);
	user_file(huge);
	next_second();
	expect_map(msx_defaults, "a file of 70 KB");
	check(told("cannot be read") == 4, "the large file is told");
	snprintf(text, sizeof(text), "%s.none", user_path());
	check(!unlink(user_path()) && !symlink(text, user_path()), "a link");
	next_second();
	expect_map(msx_defaults, "a link to nothing");
	unlink(user_path());
	user_file("x = q\n");
	next_second();
	pads[0] = BIT(RETRO_DEVICE_ID_JOYPAD_X);
	frames(3);
	msx_expect("Q", "a good file after them");
}

static void msx_renamed(void)
{
	char other[400];
	const char *map[MSX_CHANGES];

	memcpy(map, msx_defaults, sizeof(map));
	map[2] = "q";
	user_file("x = q\n");
	/* as RetroArch leaves a game that was in a .zip, too: the same bytes, elsewhere */
	snprintf(other, sizeof(other), "%s/other", work_dir);
	mkdir(other, 0755);
	strcat(other, "/another name.mx1");
	if (rename(game, other))
		check(false, "rename");
	start(other, MSX_COUNTER);
	expect_map(map, "a renamed game");
	unlink(other);
}

static void msx_other_game(void)
{
	user_file("x = q\n");
	msx_rom[0x3000] = 1;
	write_file(game, msx_rom, sizeof(msx_rom));
	start(game, MSX_COUNTER);
	expect_map(msx_defaults, "a game with one other byte");
}

/* the on-screen keyboard takes every button, also with a map */
static void msx_keyboard(void)
{
	int n;

	user_file("x = q\ny = joy1\nstart = space\nr1 = joy2\n");
	start(game, MSX_COUNTER);
	press_select();
	for (n = 1; n < MSX_CHANGES; n++) {
		hold(0, n, true);
		frames(3);
		expect_key(0, "none", "the on-screen keyboard is open");
	}
	hold(0, 0, true);
	frames(3);
	expect_key(0, "esc", "A types");
	hold(0, 0, false);
	frames(12);
	press_select();
	hold(0, 2, true);
	frames(3);
	expect_key(0, "q", "closed again");
}

/* ---- ColecoVision --------------------------------------------------------------- */

static const struct { const char *name; unsigned char keypad, stick; const char *text; } coleco_names[] = {
	{ "none", NONE, NONE, "" },
	{ "0", KEYPAD(0xA), NONE, "Keypad 0" }, { "1", KEYPAD(0xD), NONE, "Keypad 1" },
	{ "2", KEYPAD(0x7), NONE, "Keypad 2" }, { "3", KEYPAD(0xC), NONE, "Keypad 3" },
	{ "4", KEYPAD(0x2), NONE, "Keypad 4" }, { "5", KEYPAD(0x3), NONE, "Keypad 5" },
	{ "6", KEYPAD(0xE), NONE, "Keypad 6" }, { "7", KEYPAD(0x5), NONE, "Keypad 7" },
	{ "8", KEYPAD(0x1), NONE, "Keypad 8" }, { "9", KEYPAD(0xB), NONE, "Keypad 9" },
	{ "star", KEYPAD(0x9), NONE, "Keypad *" }, { "hash", KEYPAD(0x6), NONE, "Keypad #" },
	{ "fire1", NONE, 0x3F, "Button 1" }, { "fire2", 0x3F, NONE, "Button 2" },
	{ "fire3", KEYPAD(0x8), NONE, "Super Action Button 3" }, { "fire4", KEYPAD(0x4), NONE, "Super Action Button 4" },
};
#define COLECO_NAMES 17

static const char *const coleco_defaults[COLECO_CHANGES] = {
	"fire1", "fire2", "2", "3", "1", "4", "hash", "5", "6", "fire3", "fire4", "star", "7", "8", "9", "0"
};

static void coleco_key(int player, const char *key, const char *what, const char *name)
{
	int n;

	for (n = 0; n < COLECO_NAMES && strcmp(coleco_names[n].name, key); n++)
		;
	check(n < COLECO_NAMES, "the test knows the key %s", key);
	coleco_expect(player, coleco_names[n].keypad, coleco_names[n].stick, what, name);
}

static void coleco_map_is(const char *const *map, const char *what)
{
	int player, n, k;

	for (player = 0; player < 2; player++)
		for (n = 0; n < COLECO_CHANGES; n++) {
			hold(player, n, true);
			frames(3);
			coleco_key(player, map[n], what, changes[n].name);
			hold(player, n, false);
			frames(3);
			coleco_key(player, "none", what, "released");
			for (k = 0; k < COLECO_NAMES && strcmp(coleco_names[k].name, map[n]); k++)
				;
			if (n < 12)
				check(!strcmp(text_of(player, RETRO_DEVICE_JOYPAD, changes[n].id), coleco_names[k].text),
				      "%s: description of %s", what, changes[n].name);
		}
}

static void coleco_every_key(void)
{
	const char *map[COLECO_CHANGES];
	char text[1000];
	int turn, n;

	start(game, COLECO_COUNTER);
	coleco_map_is(coleco_defaults, "no files");
	check_texts("no files", coleco_texts, 36);
	check(!told("keys:"), "no line in the log without files");
	for (turn = 0; turn < COLECO_NAMES; turn++) {	/* every key on every button */
		for (*text = n = 0; n < COLECO_CHANGES; n++) {
			map[n] = coleco_names[(turn + n) % COLECO_NAMES].name;
			sprintf(text + strlen(text), "%s = %s\n", changes[n].name, map[n]);
		}
		user_file(text);
		next_second();
		coleco_map_is(map, "every key");
	}
	/* the direction and the left stick stay */
	left_y[0] = -32767;
	frames(3);
	coleco_expect(0, NONE, STICK(1), "with a map", "left stick");
}

static void coleco_layers(void)
{
	const char *map[COLECO_CHANGES];
	char text[1000];
	int n;

	memcpy(map, coleco_defaults, sizeof(map));
	snprintf(text, sizeof(text), "[%s]\nx = 9\ny = 9\nselect = fire1\nrs_up = hash\nrs_left = fire2\n", game_id);
	put_text(image_table, text);
	snprintf(text, sizeof(text), "[%s]\ny = 8\nrs_up = star\n", game_id);
	put_text(card_table, text);
	user_file("rs_up = none\nstart = hash # not a comment sign\nl1 = joy1\nl2 = #\nr2 = 7\n");
	start(game, COLECO_COUNTER);
	map[2] = "9";
	map[3] = "8";
	map[4] = "hash";
	map[8] = "7";
	map[11] = "fire1";
	map[12] = "none";
	map[14] = "fire2";
	coleco_map_is(map, "layers");
	check(told("ignored: unknown key") == 2, "a key of the MSX and an empty one");
	check_text(RETRO_DEVICE_ANALOG, RETRO_DEVICE_ID_ANALOG_Y, "None(-)/Keypad 8(+)");
	check_text(RETRO_DEVICE_ANALOG, RETRO_DEVICE_ID_ANALOG_X, "Button 2(-)/Keypad 0(+)");
	/* each button held through a change, and back to the tables */
	for (n = 0; n < COLECO_CHANGES; n++) {
		snprintf(text, sizeof(text), "%s = 5\n", changes[n].name);
		hold(0, n, true);
		frames(3);
		user_file(text);
		next_second();
		coleco_key(0, "5", "held through a change", changes[n].name);
		unlink(user_path());
		next_second();
		map[4] = "1";
		map[8] = "6";
		map[12] = "star";
		coleco_key(0, map[n], "held, back to the tables", changes[n].name);
		hold(0, n, false);
		frames(3);
		coleco_key(0, "none", "let go", changes[n].name);
	}
	user_file("rs_up = none\nrs_down = none\n");
	next_second();
	check_text(RETRO_DEVICE_ANALOG, RETRO_DEVICE_ID_ANALOG_Y, "");
}

/* ---- the cases ------------------------------------------------------------------ */

static const struct { const char *name; void (*run)(void); } msx_cases[] = {
	{ "no files", msx_no_files }, { "every key", msx_every_key }, { "Japanese keys", msx_japanese },
	{ "layers", msx_layers }, { "SHA-1", msx_sha1 }, { "profiles", msx_profiles }, { "held", msx_held },
	{ "during the game", msx_during }, { "bad lines", msx_bad_lines }, { "unreadable", msx_unreadable },
	{ "renamed", msx_renamed }, { "another game", msx_other_game }, { "on-screen keyboard", msx_keyboard },
	{ NULL, NULL }
}, coleco_cases[] = {
	{ "every key", coleco_every_key }, { "layers", coleco_layers }, { NULL, NULL }
};

int main(int argc, char **argv)
{
	bool msx = argc == 4 && !strcmp(argv[1], "msx");
	int *shared, n, status, before;

	if (argc != 4) {
		fprintf(stderr, "usage: keys_test msx|coleco <system dir> <work dir>\n");
		return 2;
	}
	setvbuf(stdout, NULL, _IOLBF, 0);
	system_dir = argv[2];
	work_dir = argv[3];
	shared = mmap(NULL, 4096, PROT_READ | PROT_WRITE, MAP_SHARED | MAP_ANONYMOUS, -1, 0);
	for (n = 0; (msx ? msx_cases : coleco_cases)[n].name; n++) {
		const char *name = (msx ? msx_cases : coleco_cases)[n].name;

		snprintf(keys_dir, sizeof(keys_dir), "%s/keys-%s-%d", work_dir, argv[1], n);
		snprintf(card_table, sizeof(card_table), "%s/table.txt", keys_dir);
		snprintf(image_table, sizeof(image_table), "%s/image.txt", keys_dir);
		snprintf(log_file, sizeof(log_file), "%s/log", keys_dir);
		if (mkdir(keys_dir, 0755)) {
			perror(keys_dir);
			return 2;
		}
		setenv("LUME_KEYS_DIR", keys_dir, 1);
		setenv("LUME_KEYS_CARD_TABLE", card_table, 1);
		setenv("LUME_KEYS_TABLE", image_table, 1);
		before = shared[1];
		if (!fork()) {
			int fd = open(log_file, O_WRONLY | O_CREAT | O_APPEND, 0644);

			dup2(fd, 2);
			if (msx)
				make_msx();
			else
				make_coleco();
			(msx ? msx_cases : coleco_cases)[n].run();
			retro_unload_game();
			retro_deinit();
			shared[0] += checks;
			shared[1] += failures;
			fflush(stdout);
			_exit(failures != 0);
		}
		wait(&status);
		if (status) {
			printf("FAIL the case \"%s\" of keys, status 0x%x\n", name, status);
			shared[1] += shared[1] == before;	/* it ended before it could count */
		}
	}
	printf("keys, %s: %d cases, %d checks, %d failure(s)\n", argv[1], n, shared[0], shared[1]);
	return shared[1] != 0;
}
