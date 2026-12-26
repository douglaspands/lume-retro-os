/* neogeo-pocket-core 1.2 (D3): the save of the cartridge, 0001-lume-flash-save.patch.
 *
 *   flash_test <core> <core without the patch> <empty folder>
 *
 * The core without the patch writes and reads saves of the upstream format, and shows that the
 * failure injected here does damage a save that is not protected. Link with -rdynamic: fsync() and
 * rename() of the core come here first. Run by tests/ngp/run_tests.sh. */
#define _GNU_SOURCE
#include <errno.h>
#include <fcntl.h>
#include <signal.h>
#include <sys/inotify.h>
#include <sys/resource.h>
#include <sys/stat.h>
#include <sys/syscall.h>
#include <sys/wait.h>
#include <unistd.h>

#include "frontend.h"

#define A (ROM_AT + 0x10000)
#define B (A + 0x100)
#define C (A + 0x200)
#define FAR (ROM_AT + 0x32000)

enum { NOTHING, FAIL, POWER_CUT };

static int at_fsync, at_rename;			/* what happens there */
static unsigned file_syncs, folder_syncs, renames, unsynced_renames;
static const char *core_path, *upstream_path;
static char save_file[512], temporary[512];
static int watch;
static unsigned char *ram;

struct save { unsigned char data[0x20000]; size_t size; };

int fsync(int fd)
{
	struct stat st;

	if (at_fsync == POWER_CUT)
		_exit(0);
	if (at_fsync == FAIL) {
		errno = EIO;
		return -1;
	}
	if (fstat(fd, &st) == 0 && S_ISDIR(st.st_mode))
		folder_syncs++;
	else
		file_syncs++;
	return syscall(SYS_fsync, fd);
}

int rename(const char *from, const char *to)
{
	if (at_rename == POWER_CUT)
		_exit(0);
	if (at_rename == FAIL) {
		errno = EIO;
		return -1;
	}
	renames++;
	unsynced_renames += file_syncs != renames;
	return renameat(AT_FDCWD, from, AT_FDCWD, to);
}

/* How many times the save folder was touched since the last call */
static unsigned accesses(void)
{
	char buf[4096] __attribute__((aligned(8)));
	unsigned count = 0;
	ssize_t n, at;

	while ((n = read(watch, buf, sizeof(buf))) > 0)
		for (at = 0; at < n; at += sizeof(struct inotify_event) + ((struct inotify_event *)(buf + at))->len)
			count++;
	return count;
}

static bool exists(const char *path) { return access(path, F_OK) == 0; }

static struct save read_save(void)
{
	struct save s = { .size = 0 };
	FILE *f = fopen(save_file, "rb");

	if (f) {
		s.size = fread(s.data, 1, sizeof(s.data), f);
		fclose(f);
	}
	accesses();
	return s;
}

static void write_save(const void *data, size_t size)
{
	FILE *f = fopen(save_file, "wb");

	if (!f || fwrite(data, 1, size, f) != size || fclose(f) != 0) {
		perror(save_file);
		exit(2);
	}
}

static bool same(const struct save *a, const struct save *b)
{
	return a->size && a->size == b->size && !memcmp(a->data, b->data, a->size);
}

static void open_game(const char *path)
{
	if (!open_core(path) || !load_cartridge())
		exit(2);
	ram = core_get_memory_data(RETRO_MEMORY_SYSTEM_RAM);
	run(5);
	accesses();
}

static void close_game(void)
{
	core_unload_game();
	core_deinit();
}

static void set_address(unsigned address)
{
	ram[FLASH_ADDRESS] = address;
	ram[FLASH_ADDRESS + 1] = address >> 8;
	ram[FLASH_ADDRESS + 2] = address >> 16;
	ram[FLASH_ADDRESS + 3] = 0;
}

/* One frame: the program writes the byte */
static void flash(unsigned address, unsigned char value)
{
	set_address(address);
	ram[FLASH_VALUE] = value;
	ram[FLASH_ASK] = 1;
	run(1);
	if (ram[FLASH_ASK])
		check(false, "the program writes to the cartridge");
}

/* One frame: the byte the program sees */
static unsigned char seen(unsigned address)
{
	set_address(address);
	run(1);
	return ram[FLASH_SEEN];
}

static void start_empty(void)
{
	unlink(save_file);
	unlink(temporary);
	open_game(core_path);
}

static void test_when(void)
{
	struct save first;

	start_empty();
	run(300);
	close_game();
	check(accesses() == 0 && !exists(save_file), "without a write: no file and no access, closing included");

	start_empty();
	flash(A, 0x11);
	run(100);
	flash(B, 0x22);
	run(115);
	check(accesses() == 0, "no access up to 115 frames after the last write");
	file_syncs = folder_syncs = renames = unsynced_renames = 0;
	run(10);
	check(exists(save_file) && !exists(temporary), "saved 125 frames after it, with the game open");
	check(file_syncs == 1 && renames == 1 && !unsynced_renames && folder_syncs == 1,
	      "the file reaches the card before the new name, and the name after it");
	first = read_save();
	run(300);
	flash(A, 0x11);
	run(130);
	check(accesses() == 0, "the same content again: no access");
	close_game();
	check(accesses() == 0, "nothing new to save: no access when closing");

	open_game(core_path);
	check(seen(A) == 0x11 && seen(B) == 0x22, "the save opens again");
	run(300);
	close_game();
	check(accesses() == 0, "a game with a save and no write: no access");

	open_game(core_path);
	flash(A, 0x33);
	close_game();
	open_game(core_path);
	check(seen(A) == 0x33 && seen(B) == 0x22 && first.size == read_save().size,
	      "closing right after a write saves");
	close_game();
}

static void limit_file_size(rlim_t bytes)
{
	struct rlimit limit;

	getrlimit(RLIMIT_FSIZE, &limit);
	limit.rlim_cur = bytes;
	setrlimit(RLIMIT_FSIZE, &limit);
}

static void check_failure(const char *what, const struct save *before)
{
	struct save now = read_save();

	check(same(before, &now) && !exists(temporary), what);
}

static void test_failures(void)
{
	struct save before, now;
	int where, status;

	start_empty();
	flash(A, 0x11);
	run(125);
	before = read_save();

	flash(A, 0x22);
	limit_file_size(100);
	run(125);
	limit_file_size(RLIM_INFINITY);
	check_failure("the card fills up in the middle: the previous save stays, no temporary", &before);

	flash(A, 0x33);
	at_fsync = FAIL;
	run(125);
	check_failure("the card fails to take the data: the previous save stays", &before);
	at_fsync = NOTHING;

	flash(A, 0x44);
	at_rename = FAIL;
	run(125);
	check_failure("the new name fails: the previous save stays", &before);
	at_rename = NOTHING;
	run(300);
	check(accesses() == 0, "no new try at every frame");
	close_game();
	open_game(core_path);
	check(seen(A) == 0x44, "closing tries again");
	close_game();

	before = read_save();
	for (where = 0; where < 2; where++) {
		pid_t child = fork();

		if (child == 0) {
			open_game(core_path);
			flash(A, 0x55);
			*(where ? &at_rename : &at_fsync) = POWER_CUT;
			run(125);
			_exit(1);
		}
		waitpid(child, &status, 0);
		check(WIFEXITED(status) && WEXITSTATUS(status) == 0, "(the power is cut)");
		now = read_save();
		check(same(&before, &now) && exists(temporary),
		      where ? "power cut before the new name: the previous save stays"
			    : "power cut before the data is on the card: the previous save stays");
	}
	open_game(core_path);
	check(seen(A) == 0x44, "and it opens");
	flash(A, 0x66);
	run(125);
	check(!exists(temporary) && exists(save_file), "the next save takes the temporary away");
	close_game();

	/* the same full card, without the patch */
	open_game(upstream_path);
	before = read_save();
	flash(A, 0x77);
	limit_file_size(100);
	close_game();
	limit_file_size(RLIM_INFINITY);
	now = read_save();
	check(!same(&before, &now), "(the full card does damage the save of the core without the patch)");
}

static void test_upstream_format(void)
{
	struct save theirs, ours;

	unlink(save_file);
	open_game(upstream_path);
	flash(A, 0x11);
	flash(FAR, 0x22);
	run(300);
	check(!exists(save_file), "(the core without the patch does not save with the game open)");
	close_game();
	theirs = read_save();
	open_game(core_path);
	check(seen(A) == 0x11 && seen(FAR) == 0x22, "a save of the upstream core opens");
	close_game();

	start_empty();
	flash(A, 0x11);
	flash(FAR, 0x22);
	run(125);
	ours = read_save();
	check(same(&theirs, &ours), "the same writes give the same file");
	close_game();
	open_game(upstream_path);
	check(seen(A) == 0x11 && seen(FAR) == 0x22, "a save of this core opens upstream");
	close_game();
}

static void test_states(void)
{
	struct save first, now;
	unsigned char *empty, *state;
	size_t empty_size, size;
	unsigned i;

	start_empty();
	empty_size = core_serialize_size();
	empty = malloc(empty_size);
	core_serialize(empty, empty_size);

	flash(A, 0x11);
	size = core_serialize_size();
	state = malloc(size);
	core_serialize(state, size);
	run(125);
	first = read_save();

	core_unserialize(state, size);
	check(seen(A) == 0x11, "a state with the same cartridge content loads");
	run(130);
	check(accesses() == 0, "and there is nothing to save");

	flash(A, 0x22);
	flash(FAR, 0x33);
	run(125);
	now = read_save();
	check(!same(&first, &now), "the game saves over it");
	core_unserialize(state, size);
	check(seen(A) == 0x11 && seen(FAR) == 0, "a state brings its cartridge content back");
	run(125);
	now = read_save();
	check(same(&first, &now), "and that content is saved");

	flash(A, 0x44);
	for (i = 0; i < 125; i++) {
		core_serialize(state, size);
		core_unserialize(state, size);
		run(1);
	}
	now = read_save();
	check(!same(&first, &now), "a state loaded at every frame does not put the save off");
	check(seen(A) == 0x44, "with the content of the game");

	core_unserialize(empty, empty_size);
	run(130);
	check(seen(A) == 0x44 && accesses() == 0, "a state from before the first save keeps the save");
	core_unserialize(state, size - 64);
	run(130);
	check(seen(A) == 0x44 && accesses() == 0, "a cut state leaves the cartridge and the save alone");
	close_game();
	free(state);
	free(empty);
}

static void put16(unsigned char *at, unsigned value) { at[0] = value; at[1] = value >> 8; }

static void put_block(struct save *s, unsigned address, unsigned length, unsigned char value)
{
	unsigned char *at = s->data + s->size;

	put16(at, address);
	put16(at + 2, address >> 16);
	put16(at + 4, length);
	memset(at + 8, value, length);
	s->size += 8 + length;
}

static void put_header(struct save *s, unsigned count)
{
	put16(s->data, 0x53);
	put16(s->data + 2, count);
	put16(s->data + 4, s->size);
	put16(s->data + 6, s->size >> 16);
}

static void test_blocks(void)
{
	struct save s = { .size = 8 };

	start_empty();
	flash(A, 0x11);
	flash(B, 0x22);
	flash(C, 0x33);
	run(125);
	flash(B, 0x44);
	run(125);
	close_game();
	open_game(core_path);
	check(seen(A) == 0x11 && seen(B) == 0x44 && seen(C) == 0x33,
	      "a write in the middle of a saved area keeps the end of the area");
	close_game();

	put_block(&s, A, 0x8000, 0x5a);
	put_block(&s, A + 0x8000, 0x8000, 0x6b);
	put_header(&s, 2);
	write_save(s.data, s.size);
	open_game(core_path);
	flash(FAR, 0x11);
	close_game();
	open_game(core_path);
	check(seen(A) == 0x5a && seen(A + 0xffff) == 0x6b && seen(FAR) == 0x11,
	      "64 KB in a row stay in the save");
	close_game();
}

static void check_refused(const struct save *s, size_t size, const char *what)
{
	write_save(s->data, size);
	open_game(core_path);
	check(seen(A) == 0 && seen(FAR) == 0, what);
	close_game();
}

/* The game left the flash in its status mode, where the first read of 0x220000 gives the status:
 * set in a state, by its name there, as the test program cannot stay in that mode */
static void test_status_mode(void)
{
	static const char name[] = "FlashStatusEnable";
	struct save s = { .size = 8 };
	unsigned char *before, *after, *flag;
	size_t size;

	put_block(&s, ROM_AT + 0x20000, 0x100, 0x5a);
	put_header(&s, 1);
	write_save(s.data, s.size);
	open_game(core_path);
	size = core_serialize_size();
	before = malloc(size);
	after = malloc(size);
	core_serialize(before, size);
	flag = memmem(before, size, name, sizeof(name) - 1);
	if (!flag) {
		check(false, "the state has the status mode");
		return;
	}
	flag[sizeof(name) - 1 + 4] = 1;		/* after the name and a 32 bit size */
	core_unserialize(before, size);
	core_serialize(after, size);
	check(!memcmp(before, after, size), "in the status mode the data is saved, not the status");
	core_serialize(after, size);
	check(!memcmp(before, after, size), "and saving does not end the mode");
	close_game();
	free(before);
	free(after);
}

static void test_malformed(void)
{
	struct save s = { .size = 8 };

	put_block(&s, A, 0x100, 0x5a);
	put_header(&s, 1);
	check_refused(&s, 0, "an empty file is not a save");
	check_refused(&s, 6, "a cut header is not a save");
	check_refused(&s, s.size - 1, "a cut block is not a save");
	put_header(&s, 2);
	check_refused(&s, s.size, "more blocks than the file has");
	put_header(&s, 0xffff);
	check_refused(&s, s.size, "more blocks than the core has");
	put_header(&s, 1);
	put16(s.data + 4, 4);
	put16(s.data + 6, 0);
	check_refused(&s, s.size, "a length shorter than the header");
}

int main(int argc, char **argv)
{
	if (argc != 4) {
		fprintf(stderr, "usage: flash_test <core> <core without the patch> <empty folder>\n");
		return 2;
	}
	core_path = argv[1];
	upstream_path = argv[2];
	save_folder = argv[3];
	snprintf(save_file, sizeof(save_file), "%s/test.flash", save_folder);
	snprintf(temporary, sizeof(temporary), "%s.tmp", save_file);
	signal(SIGXFSZ, SIG_IGN);
	watch = inotify_init1(IN_NONBLOCK | IN_CLOEXEC);
	if (watch < 0 || inotify_add_watch(watch, save_folder, IN_ALL_EVENTS) < 0) {
		perror("inotify");
		return 2;
	}

	test_when();
	test_failures();
	test_upstream_format();
	test_states();
	test_blocks();
	test_status_mode();
	test_malformed();
	return failures != 0;
}
