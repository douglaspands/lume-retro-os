/* Small libretro host for the Saturn core: runs a disc without a screen, with
 * scripted input, and records what the core produced so that two runs can be
 * compared (dynarec or interpreter, threads on or off).
 *
 *   host CORE DISC [options]
 *     --system DIR        where the core looks for the BIOS (default: .)
 *     --save DIR          where the core keeps the backup memory (default: .)
 *     --frames N          frames to run (default: 600)
 *     --set KEY=VALUE     core option (may be repeated)
 *     --press F:BTN[:N]   hold BTN from frame F for N frames (default 6);
 *                         BTN is a libretro name: up down left right b a y x
 *                         l r l2 r2 start (may be repeated)
 *     --log FILE          one line per frame: hash of picture, sound, RAM
 *     --wav FILE          the sound
 *     --shot F:FILE       the picture of frame F, as a PNG (may be repeated)
 *     --ram FILE          both work RAMs at the end
 *     --slow MS           wait after every frame: a console that is too slow
 *     --fast FROM:TO      the frontend is in fast forward in these frames
 *     --state F           at frame F save a state, run on, load it, and require
 *                         the same state again and the same following frames
 *     --reset F           press the console's reset at frame F
 *     --reload N          unload and load the disc again N times at the end
 *     --threads           list the threads and the CPU time of each at the end
 *     --watch N           every N frames, print the speed and the memory in use
 */
#define _GNU_SOURCE
#include <dirent.h>
#include <dlfcn.h>
#include <math.h>
#include <signal.h>
#include <stdarg.h>
#include <stdbool.h>
#include <stdint.h>
#include <stdio.h>
#include <stdlib.h>
#include <string.h>
#include <time.h>
#include <ucontext.h>
#include <unistd.h>

#include "libretro.h"

#define MAX_LIST 512

static const char *system_dir = ".", *save_dir = ".";
static struct { char key[64], value[64]; } options[MAX_LIST];
static struct { unsigned frame, length, button; } presses[MAX_LIST];
static struct { unsigned frame; const char *path; } shots[MAX_LIST];
static unsigned num_options, num_presses, num_shots;

static unsigned frame;
static uint8_t *low_ram, *high_ram;
static uint16_t picture[1024 * 1024];
static unsigned width, height;
static uint32_t picture_hash, sound_hash;
static unsigned long pictures, samples, fields;
static double frame_rate, frame_samples; /* as the core announces them */
static FILE *wav, *logfile;
static bool quiet;

/* The core's calendar comes from here (link with -rdynamic), so that it is the
 * same in every run: 2000-01-01 12:00 UTC plus the emulated time. */
time_t time(time_t *result)
{
	time_t t = 946728000 + frame / 60;
	if (result) *result = t;
	return t;
}

static uint32_t hash(uint32_t h, const void *data, size_t size)
{
	const uint8_t *p = data;
	while (size--)
		h = (h ^ *p++) * 16777619u;
	return h;
}

static void die(const char *format, ...)
{
	va_list ap;
	va_start(ap, format);
	fprintf(stderr, "host: ");
	vfprintf(stderr, format, ap);
	fprintf(stderr, "\n");
	va_end(ap);
	exit(1);
}

/* ---- PNG with stored blocks: no library needed ---- */

static uint32_t crc_table[256];

static void put32(uint8_t *p, uint32_t v)
{
	p[0] = v >> 24; p[1] = v >> 16; p[2] = v >> 8; p[3] = v;
}

static void chunk(FILE *f, const char *type, const uint8_t *data, uint32_t size)
{
	uint8_t head[8], tail[4];
	uint32_t c = 0xffffffff, i;
	put32(head, size);
	memcpy(head + 4, type, 4);
	for (i = 4; i < 8; i++) c = crc_table[(c ^ head[i]) & 255] ^ (c >> 8);
	for (i = 0; i < size; i++) c = crc_table[(c ^ data[i]) & 255] ^ (c >> 8);
	put32(tail, ~c);
	fwrite(head, 1, 8, f);
	fwrite(data, 1, size, f);
	fwrite(tail, 1, 4, f);
}

static void write_png(const char *path)
{
	size_t row = 1 + width * 3, raw = row * height, pos = 0, left;
	uint8_t *data = malloc(raw), *z = malloc(raw + raw / 65535 * 5 + 16), *p = z;
	uint8_t ihdr[13] = { 0 };
	uint32_t a = 1, b = 0, i, k, x, y;
	FILE *f = fopen(path, "wb");
	if (!f) die("cannot write %s", path);
	for (i = 0; i < 256; i++) {
		uint32_t c = i;
		for (k = 0; k < 8; k++) c = c & 1 ? 0xedb88320 ^ (c >> 1) : c >> 1;
		crc_table[i] = c;
	}
	for (y = 0; y < height; y++) {
		data[pos++] = 0;
		for (x = 0; x < width; x++) {
			uint16_t c = picture[y * width + x];
			data[pos++] = (c >> 11) * 255 / 31;
			data[pos++] = ((c >> 5) & 63) * 255 / 63;
			data[pos++] = (c & 31) * 255 / 31;
		}
	}
	*p++ = 0x78; *p++ = 1;
	for (pos = 0; pos < raw; pos += k) {
		left = raw - pos;
		k = left > 65535 ? 65535 : left;
		*p++ = left == k;
		*p++ = k; *p++ = k >> 8; *p++ = ~k; *p++ = ~k >> 8;
		memcpy(p, data + pos, k);
		p += k;
	}
	for (pos = 0; pos < raw; pos++) {
		a = (a + data[pos]) % 65521;
		b = (b + a) % 65521;
	}
	put32(p, b << 16 | a);
	p += 4;
	put32(ihdr, width); put32(ihdr + 4, height);
	ihdr[8] = 8; ihdr[9] = 2;
	fwrite("\x89PNG\r\n\x1a\n", 1, 8, f);
	chunk(f, "IHDR", ihdr, 13);
	chunk(f, "IDAT", z, p - z);
	chunk(f, "IEND", ihdr, 0);
	fclose(f);
	free(data);
	free(z);
}

/* ---- callbacks ---- */

static void log_message(enum retro_log_level level, const char *format, ...)
{
	va_list ap;
	if (quiet || level < RETRO_LOG_WARN) return;
	va_start(ap, format);
	fprintf(stderr, "core: ");
	vfprintf(stderr, format, ap);
	va_end(ap);
}

static unsigned fast_from, fast_to;

static bool environment(unsigned command, void *data)
{
	switch (command) {
	case RETRO_ENVIRONMENT_GET_FASTFORWARDING:
		*(bool *)data = frame >= fast_from && frame < fast_to;
		return true;
	case RETRO_ENVIRONMENT_GET_LOG_INTERFACE:
		((struct retro_log_callback *)data)->log = log_message;
		return true;
	case RETRO_ENVIRONMENT_GET_SYSTEM_DIRECTORY:
		*(const char **)data = system_dir;
		return true;
	case RETRO_ENVIRONMENT_GET_SAVE_DIRECTORY:
		*(const char **)data = save_dir;
		return true;
	case RETRO_ENVIRONMENT_SET_PIXEL_FORMAT:
		return *(enum retro_pixel_format *)data == RETRO_PIXEL_FORMAT_RGB565;
	case RETRO_ENVIRONMENT_GET_VARIABLE: {
		struct retro_variable *v = data;
		unsigned i;
		v->value = NULL;
		for (i = 0; i < num_options; i++)
			if (!strcmp(options[i].key, v->key)) v->value = options[i].value;
		return v->value != NULL;
	}
	case RETRO_ENVIRONMENT_SET_MEMORY_MAPS: {
		const struct retro_memory_map *m = data;
		unsigned i;
		for (i = 0; i < m->num_descriptors; i++) {
			if (m->descriptors[i].start == 0x0200000) low_ram = m->descriptors[i].ptr;
			if (m->descriptors[i].start == 0x6000000) high_ram = m->descriptors[i].ptr;
		}
		return true;
	}
	}
	return false;
}

static void video(const void *data, unsigned w, unsigned h, size_t pitch)
{
	unsigned y;
	if (!data) return;
	if (w * h > sizeof(picture) / 2) die("picture of %ux%u", w, h);
	width = w;
	height = h;
	for (y = 0; y < h; y++)
		memcpy(picture + y * w, (const uint8_t *)data + y * pitch, w * 2);
	picture_hash = hash(2166136261u ^ (w << 16 | h), picture, w * h * 2);
	pictures++;
}

static size_t audio_batch(const int16_t *data, size_t count)
{
	sound_hash = hash(sound_hash, data, count * 4);
	if (wav) fwrite(data, 4, count, wav);
	samples += count;
	return count;
}

static void audio_sample(int16_t l, int16_t r)
{
	int16_t s[2] = { l, r };
	audio_batch(s, 1);
}

static void input_poll(void) { }

static int16_t input_state(unsigned port, unsigned device, unsigned index, unsigned id)
{
	unsigned i;
	(void)index;
	if (port || device != RETRO_DEVICE_JOYPAD) return 0;
	for (i = 0; i < num_presses; i++)
		if (presses[i].button == id && frame >= presses[i].frame
		    && frame < presses[i].frame + presses[i].length)
			return 1;
	return 0;
}

/* ---- the core ---- */

static struct {
	void (*set_environment)(retro_environment_t);
	void (*set_video_refresh)(retro_video_refresh_t);
	void (*set_audio_sample)(retro_audio_sample_t);
	void (*set_audio_sample_batch)(retro_audio_sample_batch_t);
	void (*set_input_poll)(retro_input_poll_t);
	void (*set_input_state)(retro_input_state_t);
	void (*init)(void);
	void (*deinit)(void);
	void (*get_system_av_info)(struct retro_system_av_info *);
	void (*set_controller_port_device)(unsigned, unsigned);
	void (*reset)(void);
	void (*run)(void);
	size_t (*serialize_size)(void);
	bool (*serialize)(void *, size_t);
	bool (*unserialize)(const void *, size_t);
	bool (*load_game)(const struct retro_game_info *);
	void (*unload_game)(void);
} core;

static void *handle;

static void open_core(const char *path)
{
	handle = dlopen(path, RTLD_NOW | RTLD_LOCAL);
	if (!handle) die("%s", dlerror());
#define SYMBOL(name) if (!(*(void **)&core.name = dlsym(handle, "retro_" #name))) die("no retro_" #name)
	SYMBOL(set_environment); SYMBOL(set_video_refresh); SYMBOL(set_audio_sample);
	SYMBOL(set_audio_sample_batch); SYMBOL(set_input_poll); SYMBOL(set_input_state);
	SYMBOL(init); SYMBOL(deinit); SYMBOL(get_system_av_info);
	SYMBOL(set_controller_port_device); SYMBOL(reset); SYMBOL(run);
	SYMBOL(serialize_size); SYMBOL(serialize); SYMBOL(unserialize);
	SYMBOL(load_game); SYMBOL(unload_game);
	core.set_environment(environment);
	core.set_video_refresh(video);
	core.set_audio_sample(audio_sample);
	core.set_audio_sample_batch(audio_batch);
	core.set_input_poll(input_poll);
	core.set_input_state(input_state);
	core.init();
}

static bool load(const char *disc)
{
	struct retro_game_info info = { .path = disc };
	struct retro_system_av_info av;
	if (!core.load_game(&info)) return false;
	core.get_system_av_info(&av);
	frame_rate = av.timing.fps;
	frame_samples = av.timing.sample_rate / av.timing.fps;
	core.set_controller_port_device(0, RETRO_DEVICE_JOYPAD);
	core.set_controller_port_device(1, RETRO_DEVICE_JOYPAD);
	return true;
}

static void close_core(void)
{
	core.deinit();
	if (dlclose(handle)) die("%s", dlerror());
}

static uint32_t ram_hash(void)
{
	return hash(hash(2166136261u, low_ram, 0x100000), high_ram, 0x100000);
}

static void run_frame(void)
{
	unsigned i;
	sound_hash = 2166136261u;
	core.run();
	frame++;
	fields++;
	if (logfile)
		fprintf(logfile, "%u %ux%u picture=%08x sound=%08x ram=%08x\n", frame, width,
			height, picture_hash, sound_hash, ram_hash());
	for (i = 0; i < num_shots; i++)
		if (shots[i].frame == frame) write_png(shots[i].path);
}

static long resident_kb(void)
{
	long pages = 0;
	FILE *f = fopen("/proc/self/statm", "r");
	if (!f || fscanf(f, "%*d %ld", &pages) != 1) pages = 0;
	if (f) fclose(f);
	return pages * (sysconf(_SC_PAGESIZE) / 1024);
}

static unsigned list_threads(bool print)
{
	DIR *d = opendir("/proc/self/task");
	struct dirent *e;
	unsigned count = 0;
	while (d && (e = readdir(d))) {
		char path[64], line[512], *p;
		unsigned long user = 0, sys = 0;
		FILE *f;
		if (e->d_name[0] == '.') continue;
		count++;
		snprintf(path, sizeof(path), "/proc/self/task/%.20s/stat", e->d_name);
		if (!print || !(f = fopen(path, "r"))) continue;
		if (fgets(line, sizeof(line), f) && (p = strrchr(line, ')'))) {
			sscanf(p + 2, "%*c %*d %*d %*d %*d %*d %*u %*u %*u %*u %*u %lu %lu", &user, &sys);
			*p = 0;
			printf("thread %-18s user %6.2f s, system %6.2f s\n", strchr(line, '(') + 1,
			       user / (double)sysconf(_SC_CLK_TCK), sys / (double)sysconf(_SC_CLK_TCK));
		}
		fclose(f);
	}
	if (d) closedir(d);
	return count;
}

/* Which part of a saved state differs, by the tags the core writes in it */
static unsigned compare_states(const char *when, const uint8_t *a, const uint8_t *b, size_t size)
{
	static const char *parts[] = { "CART", "CS2 ", "MSH2", "SSH2", "SCSP", "SCU ", "SMPC", "VDP1",
				       "VDP2", "OTHR" };
	size_t at = 20, end, k;
	unsigned total = 0, shown, p, count;
	for (p = 0; p < sizeof(parts) / sizeof(*parts); p++) {
		uint32_t length;
		if (at + 12 > size || memcmp(a + at, parts[p], 4)) die("no %s in the state", parts[p]);
		memcpy(&length, a + at + 8, 4);
		at += 12;
		end = at + length;
		for (k = at, shown = count = 0; k < end && k < size; k++) {
			if (a[k] == b[k]) continue;
			count++;
			if (shown++ < 12)
				printf("  %s: %s+%zu: %02x, then %02x\n", when, parts[p], k - at, a[k], b[k]);
		}
		if (count) printf("  %s: %s: %u bytes of %u differ\n", when, parts[p], count, length);
		total += count;
		at = end;
	}
	return total;
}

static void check_state(void)
{
	enum { AHEAD = 120 };
	static uint32_t first[AHEAD][3];
	size_t size = core.serialize_size();
	uint8_t *a = calloc(1, size), *b = calloc(1, size), *next = calloc(1, size);
	unsigned start = frame, i, bad = 0;
	if (!size || !core.serialize(a, size)) die("cannot save a state");
	for (i = 0; i < AHEAD; i++) {
		run_frame();
		first[i][0] = picture_hash; first[i][1] = sound_hash; first[i][2] = ram_hash();
		if (i == 0 && !core.serialize(next, size)) die("cannot save the next state");
	}
	if (!core.unserialize(a, size)) die("cannot load the state");
	frame = start;
	if (core.serialize_size() != size || !core.serialize(b, size)) die("cannot save again");
	i = compare_states("after the load", a, b, size);
	printf("state: %zu bytes, %u of them different after the load\n", size, i);
	for (i = 0; i < AHEAD; i++) {
		run_frame();
		if (i == 0) {
			if (!core.serialize(b, size)) die("cannot save the next state again");
			compare_states("one frame later", next, b, size);
		}
		if (first[i][0] != picture_hash || first[i][1] != sound_hash || first[i][2] != ram_hash()) {
			if (!bad++)
				printf("state: first difference %u frames later:%s%s%s\n", i + 1,
				       first[i][0] != picture_hash ? " picture" : "",
				       first[i][1] != sound_hash ? " sound" : "",
				       first[i][2] != ram_hash() ? " ram" : "");
		}
	}
	printf("state: %u of %u following frames differ\n", bad, AHEAD);
	free(a);
	free(b);
	free(next);
}

/* Says where the core died: the symbol, or the bytes of translated code */
static void crashed(int number, siginfo_t *info, void *context)
{
	Dl_info where = { 0 };
	uint32_t *at = info->si_addr;
#ifdef __arm__
	at = (uint32_t *)((ucontext_t *)context)->uc_mcontext.arm_pc;
#else
	(void)context;
#endif
	dladdr(at, &where);
	printf("crash: signal %d in frame %u at %p, %s+%#lx, address %p\n", number, frame, (void *)at,
	       where.dli_sname ? where.dli_sname : "?",
	       (unsigned long)((char *)at - (char *)where.dli_saddr), info->si_addr);
	if (number == SIGILL) {
		int i;
		for (i = -4; i < 3; i++) printf("  %p: %08x\n", (void *)(at + i), at[i]);
	}
	_exit(4);
}

static unsigned button(const char *name)
{
	static const char *names[] = { "b", "y", "select", "start", "up", "down", "left", "right",
				       "a", "x", "l", "r", "l2", "r2" };
	unsigned i;
	for (i = 0; i < sizeof(names) / sizeof(*names); i++)
		if (!strcmp(names[i], name)) return i;
	die("unknown button %s", name);
	return 0;
}

static double now(void)
{
	struct timespec t;
	clock_gettime(CLOCK_MONOTONIC, &t);
	return t.tv_sec + t.tv_nsec / 1e9;
}

int main(int argc, char **argv)
{
	unsigned frames = 600, slow = 0, watch = 0, reload = 0, state = 0, reset = 0, i;
	const char *ram_file = NULL;
	bool threads = false;
	struct sigaction action = { .sa_sigaction = crashed, .sa_flags = SA_SIGINFO };
	double begin, last;
	int n;

	if (argc < 3) die("usage: host CORE DISC [options], see the source");
	setvbuf(stdout, NULL, _IOLBF, 0);
	for (n = 3; n < argc; n++) {
		const char *o = argv[n], *v = n + 1 < argc ? argv[n + 1] : "";
		if (!strcmp(o, "--threads")) { threads = true; continue; }
		if (!strcmp(o, "--quiet")) { quiet = true; continue; }
		n++;
		if (!strcmp(o, "--system")) system_dir = v;
		else if (!strcmp(o, "--save")) save_dir = v;
		else if (!strcmp(o, "--frames")) frames = atoi(v);
		else if (!strcmp(o, "--watch")) watch = atoi(v);
		else if (!strcmp(o, "--slow")) slow = atoi(v);
		else if (!strcmp(o, "--fast")) { if (sscanf(v, "%u:%u", &fast_from, &fast_to) != 2) die("--fast FROM:TO"); }
		else if (!strcmp(o, "--reload")) reload = atoi(v);
		else if (!strcmp(o, "--state")) state = atoi(v);
		else if (!strcmp(o, "--reset")) reset = atoi(v);
		else if (!strcmp(o, "--ram")) ram_file = v;
		else if (!strcmp(o, "--log")) { if (!(logfile = fopen(v, "w"))) die("cannot write %s", v); }
		else if (!strcmp(o, "--wav")) {
			if (!(wav = fopen(v, "wb"))) die("cannot write %s", v);
			fseek(wav, 44, SEEK_SET);
		}
		else if (!strcmp(o, "--set")) {
			if (sscanf(v, "%63[^=]=%63s", options[num_options].key, options[num_options].value) != 2)
				die("--set KEY=VALUE");
			num_options++;
		}
		else if (!strcmp(o, "--press")) {
			char name[16];
			presses[num_presses].length = 6;
			if (sscanf(v, "%u:%15[^:]:%u", &presses[num_presses].frame, name,
				   &presses[num_presses].length) < 2) die("--press FRAME:BUTTON[:LENGTH]");
			presses[num_presses++].button = button(name);
		}
		else if (!strcmp(o, "--shot")) {
			shots[num_shots].frame = atoi(v);
			if (!(shots[num_shots].path = strchr(v, ':'))) die("--shot FRAME:FILE");
			shots[num_shots++].path++;
		}
		else die("unknown option %s", o);
	}

	sigaction(SIGILL, &action, NULL);
	sigaction(SIGSEGV, &action, NULL);
	sigaction(SIGBUS, &action, NULL);
	sigaction(SIGABRT, &action, NULL);
	open_core(argv[1]);
	if (!load(argv[2])) {
		printf("load: refused\n");
		close_core();
		return 3;
	}
	begin = last = now();
	while (frame < frames) {
		if (reset && frame == reset) { core.reset(); reset = 0; }
		if (state && frame == state) { state = 0; check_state(); }
		run_frame();
		if (slow && !(frame >= fast_from && frame < fast_to)) usleep(slow * 1000);
		if (watch && frame % watch == 0) {
			double t = now();
			printf("frame %u: %.1f frames/s, %ld kB resident, %u threads, %lu pictures\n", frame,
			       watch / (t - last), resident_kb(), list_threads(false), pictures);
			last = t;
		}
	}
	printf("done: %u frames in %.1f s, %lu pictures, %lu samples\n", frame, now() - begin,
	       pictures, samples);
	/* a frontend plays the game too slow or too fast when these two disagree */
	printf("rate: %.2f frames/s announced, %.1f samples a frame, %s\n", frame_rate,
	       samples / (double)fields,
	       fabs(samples / (double)fields - frame_samples) < 2 ? "right" : "WRONG");
	if (ram_file) {
		FILE *f = fopen(ram_file, "wb");
		if (!f) die("cannot write %s", ram_file);
		fwrite(low_ram, 1, 0x100000, f);
		fwrite(high_ram, 1, 0x100000, f);
		fclose(f);
	}
	if (threads) list_threads(true);
	core.unload_game();
	for (i = 0; i < reload; i++) {
		unsigned k;
		if (!load(argv[2])) die("reload %u refused", i + 1);
		for (k = 0; k < 60; k++) run_frame();
		core.unload_game();
		printf("reload %u: %ld kB resident, %u threads\n", i + 1, resident_kb(), list_threads(false));
	}
	close_core();
	usleep(300000); /* a joined thread stays in /proc for a moment */
	printf("closed: %u thread left\n", list_threads(false));
	if (wav) {
		uint8_t h[44] = "RIFF....WAVEfmt \x10\0\0\0\1\0\2\0\x44\xac\0\0\x10\xb1\2\0\4\0\x10\0data";
		uint32_t size = samples * 4, total = size + 36;
		memcpy(h + 4, &total, 4);
		memcpy(h + 40, &size, 4);
		fseek(wav, 0, SEEK_SET);
		fwrite(h, 1, 44, wav);
		fclose(wav);
	}
	if (logfile) fclose(logfile);
	return 0;
}
