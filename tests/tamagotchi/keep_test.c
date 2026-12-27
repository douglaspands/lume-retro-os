/* tamagotchi-core D3, D4, D5: the pet is kept, and lives the time the player was away.
 *
 * keep_test CORE.so: a frontend that opens the core with a program written here (no ROM of
 * anybody): it counts the seconds of its own clock in memory and copies the buttons. The clock of
 * the console is the time() of this file. KEEP_QUICK=1: without the long absences. */
#define _GNU_SOURCE
#include <dlfcn.h>
#include <fcntl.h>
#include <signal.h>
#include <stdarg.h>
#include <stdbool.h>
#include <stdint.h>
#include <stdio.h>
#include <stdlib.h>
#include <string.h>
#include <sys/file.h>
#include <sys/stat.h>
#include <sys/wait.h>
#include <time.h>
#include <unistd.h>

#include <libretro.h>

#define FPS 60
#define HOUR 3600
#define DAY 86400
#define T0 1800000000

static int64_t fake_now = T0;
static const char *clock_option;
static bool option_updated;
static unsigned held;
static int failures;
static unsigned audio_loud;

time_t time(time_t *t)
{
	if (t)
		*t = (time_t)fake_now;
	return (time_t)fake_now;
}

static void check(bool ok, const char *fmt, ...)
{
	va_list ap;

	printf("%s ", ok ? "ok  " : "FAIL");
	va_start(ap, fmt);
	vprintf(fmt, ap);
	va_end(ap);
	printf("\n");
	failures += !ok;
}

struct core {
	void *so;
	void (*init)(void), (*deinit)(void), (*run)(void), (*unload)(void), (*reset)(void);
	void (*set_env)(retro_environment_t);
	void (*set_video)(retro_video_refresh_t);
	void (*set_audio)(retro_audio_sample_t);
	void (*set_batch)(retro_audio_sample_batch_t);
	void (*set_poll)(retro_input_poll_t);
	void (*set_state)(retro_input_state_t);
	bool (*load)(const struct retro_game_info *);
	size_t (*state_size)(void);
	bool (*serialize)(void *, size_t), (*unserialize)(const void *, size_t);
	void *(*mem)(unsigned);
	size_t (*mem_size)(unsigned);
	int64_t (*live)(int64_t);
};

static char dir[] = "/tmp/keep_test.XXXXXX";

static bool env(unsigned cmd, void *data)
{
	if (cmd == RETRO_ENVIRONMENT_GET_VARIABLE) {
		struct retro_variable *v = data;
		if (strcmp(v->key, "tama_keep_time") || !clock_option)
			return false;
		v->value = clock_option;
		return true;
	}
	if (cmd == RETRO_ENVIRONMENT_SET_PIXEL_FORMAT)
		return true;
	if (cmd == RETRO_ENVIRONMENT_GET_SAVE_DIRECTORY) {
		*(const char **)data = dir;
		return true;
	}
	if (cmd == RETRO_ENVIRONMENT_GET_VARIABLE_UPDATE) {
		*(bool *)data = option_updated;
		option_updated = false;
		return true;
	}
	return false;
}
static void video(const void *d, unsigned w, unsigned h, size_t p) { (void)d; (void)w; (void)h; (void)p; }
static void sample(int16_t l, int16_t r) { (void)l; (void)r; }
static size_t batch(const int16_t *d, size_t n)
{
	for (size_t i = 0; i < n * 2; i++)
		audio_loud += d[i] != 0;
	return n;
}
static void poll(void) {}
static int16_t state(unsigned port, unsigned dev, unsigned index, unsigned id)
{
	(void)index;
	return !port && dev == RETRO_DEVICE_JOYPAD && (held >> id & 1);
}

/* The program, in the 12-bit words of the chip; it starts at 0x100, the clock interrupt at 0x102. */
static uint8_t rom[12288];
static void word(unsigned at, unsigned w)
{
	rom[at * 2] = w >> 8;
	rom[at * 2 + 1] = w & 0xFF;
}
static void make_rom(void)
{
	static const uint16_t start[] = {
		0xE0F, 0xFE0, 0xE00, 0xFF0,        /* SP = 0xF0 */
		0xE0F, 0xE80, 0xB10, 0xE68, 0xF48, /* the 1 Hz interrupt on */
		0xB40, 0xEC2, 0xF88, 0xFFB, 0x019, /* loop: M8 = the buttons, with no rest */
	};
	static const uint16_t tick[] = {
		0xFC0, 0xE0F, 0xE90, 0x800, 0xEC3, /* the interrupt is seen */
		0xF60, 0x350, 0xF61, 0x350, 0xF62, 0x350, 0xF63, 0x350, 0xF64, 0x350, 0xF65, /* M0..5 + 1 */
		0xE0E, 0xE90, 0xFA0, 0xECC,        /* the low digit on the screen */
		0xFD0, 0xF48, 0xFDF,
	};
	for (unsigned i = 0; i < sizeof(rom) / 2; i++)
		word(i, 0xFFB);
	word(0x100, 0x010);
	word(0x102, 0x040);
	for (unsigned i = 0; i < sizeof(start) / 2; i++)
		word(0x110 + i, start[i]);
	for (unsigned i = 0; i < sizeof(tick) / 2; i++)
		word(0x140 + i, tick[i]);
}

static const char *path;
static struct core c;

/* the files of the pet */
static const char *in_dir(const char *name)
{
	static char full[4][256];
	static int n;

	n = (n + 1) % 4;
	snprintf(full[n], sizeof(full[n]), "%s/%s", dir, name);
	return full[n];
}
static size_t get(const char *name, void *out, size_t max)
{
	FILE *f = fopen(in_dir(name), "rb");
	size_t n;

	if (!f)
		return 0;
	n = fread(out, 1, max, f);
	fclose(f);
	return n;
}
static void put(const char *name, const void *data, size_t n)
{
	FILE *f = fopen(in_dir(name), "wb");

	fwrite(data, 1, n, f);
	fclose(f);
}
static const char *content = "pet.b";

static void open_core(const uint8_t *save, size_t save_size, const uint8_t *rom_data, size_t rom_size)
{
	struct retro_game_info info = { content, rom_data, rom_size, NULL };

	if (save)
		put("pet.tama", save, save_size);
	else
		unlink(in_dir("pet.tama"));

	c.so = dlopen(path, RTLD_NOW | RTLD_LOCAL);
	if (!c.so) {
		printf("FAIL %s\n", dlerror());
		exit(1);
	}
#define SYM(field, name) *(void **)&c.field = dlsym(c.so, "retro_" name)
	SYM(init, "init"); SYM(deinit, "deinit"); SYM(run, "run"); SYM(unload, "unload_game"); SYM(reset, "reset");
	SYM(set_env, "set_environment"); SYM(set_video, "set_video_refresh"); SYM(set_audio, "set_audio_sample");
	SYM(set_batch, "set_audio_sample_batch"); SYM(set_poll, "set_input_poll"); SYM(set_state, "set_input_state");
	SYM(load, "load_game"); SYM(state_size, "serialize_size"); SYM(serialize, "serialize");
	SYM(unserialize, "unserialize"); SYM(mem, "get_memory_data"); SYM(mem_size, "get_memory_size");
	SYM(live, "tama_live");
	c.set_env(env); c.set_video(video); c.set_audio(sample); c.set_batch(batch); c.set_poll(poll); c.set_state(state);
	c.init();
	if (!c.load(&info)) {
		printf("FAIL the program does not open\n");
		exit(1);
	}
}
static void close_core(uint8_t *save)
{
	c.unload();
	c.deinit();
	if (save)
		get("pet.tama", save, 65536);
	dlclose(c.so);
#ifdef __GLIBC__ /* musl keeps it: the next opening finds what this one left, as it should not matter */
	check(!dlopen(path, RTLD_NOW | RTLD_NOLOAD), "the core leaves the memory");
#endif
}
static void run(unsigned seconds)
{
	for (unsigned i = 0; i < seconds * FPS; i++) {
		c.run();
		if (i % FPS == FPS - 1)
			fake_now++;
	}
}
static unsigned nibble(unsigned n)
{
	return ((const uint8_t *)c.mem(RETRO_MEMORY_SYSTEM_RAM))[n >> 1] >> (n & 1) * 4 & 0xF;
}
static unsigned age(void)
{
	unsigned v = 0;

	for (int i = 5; i >= 0; i--)
		v = v << 4 | nibble(i);
	return v;
}
/* What the system does each time somebody sets the clock */
static const char *mark_path;
static void set_mark(const char *source)
{
	FILE *f = fopen(mark_path, "w");

	fprintf(f, "%s %lld\n", source, (long long)fake_now);
	fclose(f);
}
static unsigned buttons(void) { return nibble(8); }
/* Runs until the pet lives at the normal speed again: ten frames within one second. */
static double catch_up(void)
{
	struct timespec a, b;
	unsigned last, i;

	clock_gettime(CLOCK_MONOTONIC, &a);
	do {
		last = age();
		for (i = 0; i < 10; i++)
			c.run();
	} while (age() - last > 1);
	clock_gettime(CLOCK_MONOTONIC, &b);
	return b.tv_sec - a.tv_sec + (b.tv_nsec - a.tv_nsec) / 1e9;
}
static bool near(unsigned got, unsigned want) { return got + 2 >= want && got <= want + 2; }

int main(int argc, char **argv)
{
	static uint8_t save[65536], other[65536], copy[65536], st[65536];
	uint8_t rom2[sizeof(rom)];
	size_t size, st_size;
	unsigned a;
	double took;

	if (argc != 2)
		return 2;
	path = argv[1];
	setvbuf(stdout, NULL, _IOLBF, 0);
	make_rom();
	{
		static char mark[64], lock[64];

		if (!mkdtemp(dir))
			return 2;
		snprintf(mark, sizeof(mark), "%s/clock-set", dir);
		snprintf(lock, sizeof(lock), "%s/pet.lock", dir);
		mark_path = mark;
		setenv("LUME_CLOCK_MARK", mark, 1);
		setenv("LUME_PET_LOCK", lock, 1);
	}

	open_core(NULL, 0, rom, sizeof(rom));
	run(100);
	check(near(age(), 100), "100 s with the game open: %u", age());

	/* the power goes: only what the core left in the save by itself counts */
	close_core(save);
	size = get("pet.tama", save, sizeof(save));
	check(size > 0, "the core has a save (%zu bytes)", size);
	open_core(save, size, rom, sizeof(rom));
	run(95);
	usleep(200000); /* it is written on the side */
	get("pet.tama", copy, sizeof(copy));
	a = age();
	close_core(NULL);
	open_core(copy, size, rom, sizeof(rom));
	c.run();
	check(age() + 35 >= a, "the power goes: %u of %u s are in the save", age(), a);
	close_core(NULL);

	/* back at once: the same point, to the last bit */
	open_core(save, size, rom, sizeof(rom));
	fake_now = T0 + 100;
	c.run();
	run(7);
	st_size = c.state_size();
	c.serialize(st, st_size);
	close_core(other);
	open_core(other, size, rom, sizeof(rom));
	/* the state is given back before the first frame, which then runs as the next one did */
	c.unserialize(st, st_size);
	c.run();
	c.serialize(st, st_size);
	close_core(NULL);
	open_core(other, size, rom, sizeof(rom));
	c.run();
	c.serialize(copy, st_size);
	check(!memcmp(st, copy, st_size), "back at once: the next frame is the same as without closing");

	/* one hour away */
	a = age();
	close_core(save);
	fake_now += HOUR;
	open_core(save, size, rom, sizeof(rom));
	audio_loud = 0;
	took = catch_up();
	check(near(age(), a + HOUR), "one hour away: %u s lived (%.2f s to catch up)", age() - a, took);
	a = age();
	run(10);
	check(near(age(), a + 10), "after it, the normal speed: %u s in 10", age() - a);

	/* paused, or the console asleep, with the game open */
	a = age();
	fake_now += 600;
	run(5);	/* the core waits to know who moved the clock */
	catch_up();
	check(near(age(), a + 605), "ten minutes paused: %u s lived", age() - a);

	if (getenv("KEEP_QUICK"))
		goto quick;

	/* closed in the middle of the way: paused for ten hours, which are lived with the game open */
	a = age();
	fake_now += 10 * HOUR;
	for (int i = 0; i < 4 * 60 + 3; i++)
		c.run();
	check(age() < a + 10 * HOUR, "still on the way: %u s", age() - a);
	close_core(save);
	open_core(save, size, rom, sizeof(rom));
	catch_up();
	check(near(age(), a + 10 * HOUR), "closed on the way, the rest is lived later: %u s", age() - a);

	/* nine days and five hours: one day and five hours */
	a = age();
	close_core(save);
	fake_now += 9 * DAY + 5 * HOUR;
	open_core(save, size, rom, sizeof(rom));
	took = catch_up();
	check(near(age(), a + DAY + 5 * HOUR), "nine days and 5 h: %u s lived (%.1f s to catch up)", age() - a, took);

quick:
	/* the clock goes back a little: nothing */
	a = age();
	fake_now -= 300;
	run(5);
	check(near(age(), a + 5), "the clock 5 min back: %u s in 5", age() - a);

	/* ---- the battery runs out ---- */
	set_mark("ntp");
	run(10);	/* a jump is looked at for a while; this only reads the mark at the next one */
	close_core(save);
	fake_now += 60;
	open_core(save, size, rom, sizeof(rom));
	catch_up();

	/* the console starts with a time before the save, and gets the right one with the game open */
	for (int64_t wrong = 1000; wrong; wrong = wrong == 1000 ? fake_now - 3 * HOUR : 0) {
		a = age();
		close_core(save);
		int64_t real = fake_now + 2 * HOUR;
		fake_now = wrong;
		open_core(save, size, rom, sizeof(rom));
		run(20);
		check(near(age(), a + 20), "no time on the console: %u s in 20", age() - a);
		fake_now = real + 20;
		run(1);
		set_mark("ntp");	/* it comes after the time */
		run(5);
		catch_up();
		check(near(age(), a + 2 * HOUR + 26), "the time comes: %u s lived, not twice", age() - a);
	}

	/* the same with the game closed when the time comes, and an absence measured before it */
	a = age();
	close_core(save);
	int64_t real = fake_now;
	fake_now -= 5 * HOUR;
	open_core(save, size, rom, sizeof(rom));
	run(10);
	close_core(save);
	fake_now += HOUR;
	open_core(save, size, rom, sizeof(rom));
	catch_up();
	check(near(age(), a + HOUR + 10), "still wrong, but running: %u s lived in an absence of one hour", age() - a);
	close_core(save);
	fake_now = real + 4 * HOUR;
	set_mark("pc");
	open_core(save, size, rom, sizeof(rom));
	catch_up();
	check(near(age(), a + 4 * HOUR), "the time came with the game closed: %u s in all", age() - a);

	/* a year too far, then right: the pet did not live it */
	if (!getenv("KEEP_QUICK")) {
		a = age();
		close_core(save);
		real = fake_now + 600;
		fake_now = real + 365 * (int64_t)DAY;
		set_mark("manual");
		open_core(save, size, rom, sizeof(rom));
		catch_up();
		check(age() > a + DAY - 5, "a time a year ahead: %u s lived", age() - a);
		close_core(save);
		fake_now = real + 300;
		set_mark("manual");
		open_core(save, size, rom, sizeof(rom));
		catch_up();
		check(near(age(), a + 900), "set right: back to the pet before it, %u s lived", age() - a);
		run(10);
		check(near(age(), a + 910), "and it goes on: %u s", age() - a);
	}

	/* small corrections do nothing */
	a = age();
	fake_now -= 40;
	set_mark("pc");
	run(10);
	check(near(age(), a + 10), "corrected by 40 s: %u s in 10", age() - a);

	/* a save state at the start does not hide the absence */
	a = age();
	c.serialize(st, st_size);
	close_core(save);
	fake_now += HOUR;
	open_core(save, size, rom, sizeof(rom));
	c.unserialize(st, st_size);
	catch_up();
	check(near(age(), a + HOUR), "a save state loaded at the start: %u s lived", age() - a);

	/* the option */
	a = age();
	close_core(save);
	fake_now += HOUR;
	clock_option = "disabled";
	open_core(save, size, rom, sizeof(rom));
	run(3);
	check(near(age(), a + 3), "the option off: %u s", age() - a);
	clock_option = NULL;

	/* buttons: active low, on the face buttons and on the d-pad */
	{
		static const unsigned pairs[3][2] = {
			{ RETRO_DEVICE_ID_JOYPAD_Y, RETRO_DEVICE_ID_JOYPAD_LEFT },
			{ RETRO_DEVICE_ID_JOYPAD_B, RETRO_DEVICE_ID_JOYPAD_DOWN },
			{ RETRO_DEVICE_ID_JOYPAD_A, RETRO_DEVICE_ID_JOYPAD_RIGHT },
		};
		unsigned none, got[3];

		c.run(); c.run();
		none = buttons();
		for (int i = 0; i < 3; i++) {
			held = 1u << pairs[i][0];
			c.run(); c.run();
			got[i] = buttons();
			held = 1u << pairs[i][1];
			c.run(); c.run();
			check(got[i] != none && buttons() == got[i], "button %c: 0x%X, none 0x%X", 'A' + i, got[i], none);
			held = 0;
			c.run(); c.run();
		}
		check(got[0] != got[1] && got[1] != got[2] && got[0] != got[2], "three different buttons");
	}

	/* damaged: a new pet, and the file stays */
	close_core(save);
	for (int i = 0; i < 3; i++) {
		char name[64];

		memcpy(copy, save, size);
		if (i == 0)
			copy[size / 3] ^= 1;
		else if (i == 1)
			memset(copy + size / 2, 0, size - size / 2);
		else
			copy[8]++;
		open_core(copy, size, rom, sizeof(rom));
		run(2);
		check(age() <= 2, "damaged save %d: a new pet (%u s)", i, age());
		close_core(NULL);
		snprintf(name, sizeof(name), "pet.tama.damaged%d", i + 1);
		check(get(name, other, sizeof(other)) == size && !memcmp(other, copy, size), "damaged save %d: it stays in a file", i);
	}
	memcpy(rom2, rom, sizeof(rom));
	rom2[sizeof(rom2) - 1] ^= 1;
	open_core(save, size, rom2, sizeof(rom2));
	run(2);
	check(age() <= 2, "the save of another ROM: a new pet");
	close_core(NULL);

	/* any state at all: no crash */
	srand(1);
	open_core(NULL, 0, rom, sizeof(rom));
	for (int i = 0; i < 300; i++) {
		for (size_t j = 0; j < st_size; j++)
			st[j] = rand();
		c.unserialize(st, st_size);
		c.run();
	}
	check(true, "300 states of noise");
	close_core(NULL);
	{
		static uint8_t big[40001];

		memset(big, 0xFF, sizeof(big));
		open_core(NULL, 0, rom, sizeof(rom));
		c.unload();
		check(!c.load(&(struct retro_game_info){ "pet.b", big, sizeof(big), NULL })
			&& !c.load(&(struct retro_game_info){ "pet.b", rom, 700, NULL }), "ROMs of other sizes do not open");
		c.deinit();
		dlclose(c.so);
	}
	/* ---- the system lives the time ahead, with the player in the menu ---- */
	open_core(NULL, 0, rom, sizeof(rom));
	run(50);
	a = age();
	st_size = c.state_size();
	c.serialize(st, st_size); /* what the frontend keeps when the player leaves */
	close_core(save);
	fake_now += 5 * HOUR;
	setenv("LUME_PET_LIVE", "1", 1);
	open_core(save, size, rom, sizeof(rom));
	{
		int slices = 0;

		while (c.live(2000) > 0 && slices++ < 100000)
			;
		check(slices > 1 && near(age(), a + 5 * HOUR), "in the background: %u s lived in %d slices", age() - a, slices);
	}
	close_core(save);
	fake_now += 60;
	open_core(save, size, rom, sizeof(rom));
	put("pet.tama", "same", 4);
	check(c.live(1000000) == 0, "a minute later there is nothing worth doing");
	c.unload();
	check(get("pet.tama", copy, sizeof(copy)) == 4, "and the card is not written");
	c.deinit();
	dlclose(c.so);
	unsetenv("LUME_PET_LIVE");
	open_core(save, size, rom, sizeof(rom));
	c.unserialize(st, st_size);
	for (int i = 0; i < 5; i++)
		c.run();
	check(near(age(), a + 5 * HOUR + 60), "opened after it, with the state of the exit: %u s lived, not twice nor lost", age() - a);
	/* a state of another moment is what the player asked for */
	run(100);
	c.serialize(st, st_size);
	run(200);
	close_core(save);
	open_core(save, size, rom, sizeof(rom));
	c.unserialize(st, st_size);
	c.run();
	check(near(age(), a + 5 * HOUR + 160), "a state of the player's choice: %u s", age() - a);
	close_core(save);

	/* half way when the game opens: the rest is lived by it */
	open_core(save, size, rom, sizeof(rom));
	c.run();
	a = age();
	close_core(save);
	fake_now += 8 * HOUR;
	setenv("LUME_PET_LIVE", "1", 1);
	open_core(save, size, rom, sizeof(rom));
	c.live(3000);
	check(age() > a && age() < a + 8 * HOUR, "stopped half way: %u s", age() - a);
	close_core(save);
	unsetenv("LUME_PET_LIVE");
	open_core(save, size, rom, sizeof(rom));
	catch_up();
	check(near(age(), a + 8 * HOUR), "the rest when the game opens: %u s in all", age() - a);
	close_core(save);

	/* the option off: nothing in the background either */
	clock_option = "disabled";
	open_core(save, size, rom, sizeof(rom));
	c.run();
	a = age();
	close_core(save);
	clock_option = NULL;
	fake_now += HOUR;
	setenv("LUME_PET_LIVE", "1", 1);
	open_core(save, size, rom, sizeof(rom));
	c.live(1000000);
	check(age() == a, "the option off: nothing in the background");
	close_core(NULL);
	unsetenv("LUME_PET_LIVE");

	/* the game opens while the system is at it: it asks for the save and waits */
	{
		int lock = open(in_dir("pet.lock"), O_RDWR | O_CREAT, 0644), ready[2];
		char word = 0;
		pid_t kid;

		if (pipe(ready))
			return 2;
		kid = fork();
		if (!kid) {
			sigset_t term;
			int sig;

			sigemptyset(&term);
			sigaddset(&term, SIGTERM);
			sigprocmask(SIG_BLOCK, &term, NULL);
			close(lock);
			lock = open(in_dir("pet.lock"), O_RDWR);
			flock(lock, LOCK_EX);
			dprintf(lock, "%d\n", getpid());
			if (write(ready[1], "x", 1) != 1)
				_exit(1);
			sigwait(&term, &sig);
			usleep(100000);
			put("pet.tama", save, size);
			_exit(0);
		}
		if (read(ready[0], &word, 1) != 1)
			return 2;
		open_core(copy, 4, rom, sizeof(rom));
		c.run();
		check(near(age(), a) || age() >= a, "opened meanwhile: it waited for the save (%u s)", age());
		close_core(NULL);
		waitpid(kid, NULL, 0);
		close(lock);
	}

	/* an archive: the save has its name */
	content = "/roms/pet.zip#some name.b";
	open_core(save, size, rom, sizeof(rom));
	c.run();
	check(age() >= a, "a game in an archive finds the save by the name of the archive");
	close_core(NULL);
	content = "pet.b";
	printf("%s\n", failures ? "FAILED" : "passed");
	return failures != 0;
}
