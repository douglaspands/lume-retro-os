/* tamagotchi-core D3, D4, D5: the pet is kept, and lives the time the player was away.
 *
 * keep_test CORE.so: a frontend that opens the core with a program written here (no ROM of
 * anybody): it counts the seconds of its own clock in memory and copies the buttons. The clock of
 * the console is the time() of this file. KEEP_QUICK=1: without the long absences. */
#include <dlfcn.h>
#include <stdarg.h>
#include <stdbool.h>
#include <stdint.h>
#include <stdio.h>
#include <stdlib.h>
#include <string.h>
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
};

static bool env(unsigned cmd, void *data)
{
	if (cmd == RETRO_ENVIRONMENT_GET_VARIABLE) {
		struct retro_variable *v = data;
		if (strcmp(v->key, "tamalibretro_clock") || !clock_option)
			return false;
		v->value = clock_option;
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
		0xB40, 0xEC2, 0xF88, 0xFF8, 0x019, /* loop: M8 = the buttons; HALT */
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

static void open_core(const uint8_t *save, size_t save_size, const uint8_t *rom_data, size_t rom_size)
{
	struct retro_game_info info = { "pet.b", rom_data, rom_size, NULL };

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
	c.set_env(env); c.set_video(video); c.set_audio(sample); c.set_batch(batch); c.set_poll(poll); c.set_state(state);
	c.init();
	if (!c.load(&info)) {
		printf("FAIL the program does not open\n");
		exit(1);
	}
	if (save)
		memcpy(c.mem(RETRO_MEMORY_SAVE_RAM), save, save_size);
}
static void close_core(uint8_t *save)
{
	if (save)
		memcpy(save, c.mem(RETRO_MEMORY_SAVE_RAM), c.mem_size(RETRO_MEMORY_SAVE_RAM));
	c.unload();
	c.deinit();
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
static unsigned age(void)
{
	const uint8_t *m = c.mem(RETRO_MEMORY_SYSTEM_RAM);
	unsigned v = 0;

	for (int i = 5; i >= 0; i--)
		v = v << 4 | (m[i] & 0xF);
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
static unsigned buttons(void) { return ((uint8_t *)c.mem(RETRO_MEMORY_SYSTEM_RAM))[8]; }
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
		static char name[] = "/tmp/keep_test.XXXXXX";

		close(mkstemp(name));
		mark_path = name;
		setenv("LUME_CLOCK_MARK", mark_path, 1);
	}

	open_core(NULL, 0, rom, sizeof(rom));
	size = c.mem_size(RETRO_MEMORY_SAVE_RAM);
	check(size > 0 && size <= sizeof(save), "the core has a save (%zu bytes)", size);
	run(100);
	check(near(age(), 100), "100 s with the game open: %u", age());

	/* the power goes: only what the core left in the save by itself counts */
	close_core(save);
	open_core(save, size, rom, sizeof(rom));
	void *live = c.mem(RETRO_MEMORY_SAVE_RAM);
	run(95);
	memcpy(copy, live, size);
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
	clock_option = "stop";
	open_core(save, size, rom, sizeof(rom));
	run(3);
	check(near(age(), a + 3), "the option stop: %u s", age() - a);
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
		memcpy(copy, save, size);
		if (i == 0)
			copy[500] ^= 1;
		else if (i == 1)
			memset(copy + 1000, 0, size - 1000);
		else
			copy[8]++;
		open_core(copy, size, rom, sizeof(rom));
		run(2);
		check(age() <= 2, "damaged save %d: a new pet (%u s)", i, age());
		close_core(other);
		check(!memcmp(other + size / 3, copy, size / 3), "damaged save %d: it stays in the file", i);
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
		open_core(NULL, 0, big, sizeof(big));
		c.run();
		close_core(NULL);
		open_core(NULL, 0, rom, 700);
		c.run();
		close_core(NULL);
		check(true, "ROMs of other sizes");
	}
	unlink(mark_path);
	printf("%s\n", failures ? "FAILED" : "passed");
	return failures != 0;
}
