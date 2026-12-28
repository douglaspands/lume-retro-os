// LD_PRELOAD probe for a headless run of the Saturn emulator: counts the frames shown, saves
// some of them as PNG, presses keys from a script, stands in for the sound card and reports
// threads and memory.
//
//   PROBE_DIR     folder of the pictures and of sound.raw (S16LE, stereo, 44100 Hz)
//   PROBE_EVERY   a picture every N frames (0 = none)
//   PROBE_LAST    ask the emulator to quit at this frame, as closing its window does
//   PROBE_KEYS    "key:first:hold[:every[:until]],...", in frames; key as SDL names it
//                 (Return, Z, X, C, Up...). Example: "Return:600:8,Z:900:8:60:3000"
//   PROBE_CARD_BY_FRAME=1  the sound card follows the frames shown and not the clock. With
//                 SATURN_THREADS=0 and -nf the sound is then right at any speed, as under QEMU.
#define _GNU_SOURCE
#include <GLES3/gl3.h>
#include <SDL2/SDL.h>
#include <dirent.h>
#include <dlfcn.h>
#include <png.h>
#include <pthread.h>
#include <stdio.h>
#include <stdlib.h>
#include <string.h>
#include <time.h>
#include <unistd.h>

#define MAX_KEYS 64

struct key { SDL_Keycode sym; int first, hold, every, until; };

static int number(const char *name, int fallback) {
	const char *v = getenv(name);
	return v ? atoi(v) : fallback;
}

static double now(void) {
	struct timespec t;
	clock_gettime(CLOCK_MONOTONIC, &t);
	return t.tv_sec + t.tv_nsec / 1e9;
}

static void picture(int frame, int w, int h) {
	unsigned char *pixels = malloc((size_t)w * h * 4);
	char name[512];
	png_image image;
	if (!pixels) return;
	glPixelStorei(GL_PACK_ALIGNMENT, 1);
	glReadPixels(0, 0, w, h, GL_RGBA, GL_UNSIGNED_BYTE, pixels);
	for (long i = 3; i < (long)w * h * 4; i += 4) pixels[i] = 255;
	snprintf(name, sizeof name, "%s/f%06d.png", getenv("PROBE_DIR"), frame);
	memset(&image, 0, sizeof image);
	image.version = PNG_IMAGE_VERSION;
	image.width = w;
	image.height = h;
	image.format = PNG_FORMAT_RGBA;
	png_image_write_to_file(&image, name, 0, pixels, -w * 4, NULL);
	free(pixels);
}

static void memory(int frame, double seconds) {
	char line[256];
	long rss = 0;
	FILE *f = fopen("/proc/self/status", "r");
	while (f && fgets(line, sizeof line, f))
		if (sscanf(line, "VmRSS: %ld", &rss) == 1) break;
	if (f) fclose(f);
	fprintf(stderr, "PROBE frame=%d seconds=%.1f rss_kb=%ld\n", frame, seconds, rss);
}

static void threads(void) {
	DIR *d = opendir("/proc/self/task");
	struct dirent *e;
	const double tick = sysconf(_SC_CLK_TCK);
	while (d && (e = readdir(d))) {
		char path[300], line[600];
		FILE *f;
		if (e->d_name[0] == '.') continue;
		snprintf(path, sizeof path, "/proc/self/task/%s/stat", e->d_name);
		f = fopen(path, "r");
		if (!f) continue;
		if (fgets(line, sizeof line, f)) {
			char *name = strchr(line, '('), *end = strrchr(line, ')');
			unsigned long user = 0, sys = 0;
			sscanf(end + 2, "%*c %*d %*d %*d %*d %*d %*u %*u %*u %*u %*u %lu %lu", &user, &sys);
			*end = 0;
			fprintf(stderr, "PROBE thread=%s cpu=%.2f\n", name + 1, (user + sys) / tick);
		}
		fclose(f);
	}
	if (d) closedir(d);
}

static int read_keys(struct key *keys) {
	const char *v = getenv("PROBE_KEYS");
	char *text, *item, *rest = NULL;
	int n = 0;
	if (!v) return 0;
	text = strdup(v);
	for (item = strtok_r(text, ",", &rest); item && n < MAX_KEYS; item = strtok_r(NULL, ",", &rest)) {
		char name[32];
		struct key k = { 0, 0, 8, 0, 1 << 30 };
		if (sscanf(item, "%31[^:]:%d:%d:%d:%d", name, &k.first, &k.hold, &k.every, &k.until) >= 2) {
			k.sym = SDL_GetKeyFromName(name);
			keys[n++] = k;
		}
	}
	free(text);
	return n;
}

static void press(SDL_Keycode sym, int down) {
	SDL_Event e;
	memset(&e, 0, sizeof e);
	e.type = down ? SDL_KEYDOWN : SDL_KEYUP;
	e.key.state = down ? SDL_PRESSED : SDL_RELEASED;
	e.key.keysym.sym = sym;
	e.key.keysym.scancode = SDL_GetScancodeFromKey(sym);
	SDL_PushEvent(&e);
}

// The sound card: asks for one block of samples every block of time, to the nanosecond, and
// writes them to a file. SDL's own disk driver counts whole milliseconds, empties the buffer of
// the emulator about 5% too fast and leaves gaps no real card would.
static volatile int frame;
static SDL_AudioSpec card;
static pthread_mutex_t card_lock;
static volatile int card_paused = 1, card_open;
static pthread_t card_thread;

static void *play(void *unused) {
	const int bytes = card.samples * card.channels * 2;
	const long long step = 1000000000LL * card.samples / card.freq;
	unsigned char *block = malloc(bytes);
	char name[512];
	struct timespec next;
	const int by_frame = number("PROBE_CARD_BY_FRAME", 0);
	long long blocks = 0;
	(void)unused;
	pthread_setname_np(pthread_self(), "probe-card");
	snprintf(name, sizeof name, "%s/sound.raw", getenv("PROBE_DIR"));
	FILE *out = fopen(name, "wb");
	clock_gettime(CLOCK_MONOTONIC, &next);
	while (card_open) {
		if (by_frame) {
			while (card_open && (blocks + 1) * card.samples > (long long)frame * card.freq / 60) usleep(500);
			blocks++;
		} else {
			long long at = next.tv_nsec + step;
			next.tv_sec += at / 1000000000LL;
			next.tv_nsec = at % 1000000000LL;
			clock_nanosleep(CLOCK_MONOTONIC, TIMER_ABSTIME, &next, NULL);
		}
		memset(block, 0, bytes);
		if (!card_paused) {
			pthread_mutex_lock(&card_lock);
			card.callback(card.userdata, block, bytes);
			pthread_mutex_unlock(&card_lock);
		}
		if (out) fwrite(block, 1, bytes, out);
	}
	if (out) fclose(out);
	return NULL;
}

int SDL_OpenAudio(SDL_AudioSpec *desired, SDL_AudioSpec *obtained) {
	pthread_mutexattr_t recursive;
	pthread_mutexattr_init(&recursive);
	pthread_mutexattr_settype(&recursive, PTHREAD_MUTEX_RECURSIVE);
	pthread_mutex_init(&card_lock, &recursive);
	desired->size = desired->samples * desired->channels * 2;
	card = *desired;
	if (obtained) *obtained = card;
	card_open = 1;
	return pthread_create(&card_thread, NULL, play, NULL) ? -1 : 0;
}

void SDL_PauseAudio(int pause) { card_paused = pause; }
void SDL_LockAudio(void) { pthread_mutex_lock(&card_lock); }
void SDL_UnlockAudio(void) { pthread_mutex_unlock(&card_lock); }
void SDL_CloseAudio(void) {
	if (!card_open) return;
	card_open = 0;
	pthread_join(card_thread, NULL);
}

void SDL_GL_SwapWindow(SDL_Window *window) {
	static void (*real)(SDL_Window *);
	static struct key keys[MAX_KEYS];
	static int key_count, every, last;
	static double start;
	if (!real) {
		real = (void (*)(SDL_Window *))dlsym(RTLD_NEXT, "SDL_GL_SwapWindow");
		start = now();
		key_count = read_keys(keys);
		every = number("PROBE_EVERY", 0);
		last = number("PROBE_LAST", 600);
		fprintf(stderr, "PROBE gl=%s\n", glGetString(GL_RENDERER));
	}
	frame++;
	if (every && frame % every == 0) {
		int w, h;
		SDL_GetWindowSize(window, &w, &h);
		picture(frame, w, h);
	}
	if (frame % 300 == 0) memory(frame, now() - start);
	for (int i = 0; i < key_count; i++) {
		const struct key *k = &keys[i];
		int at = frame - k->first;
		if (at < 0 || frame > k->until + k->hold) continue;
		if (k->every) at %= k->every;
		if (at == 0 && frame <= k->until) press(k->sym, 1);
		if (at == k->hold) press(k->sym, 0);
	}
	if (frame == last) {
		SDL_Event e;
		memory(frame, now() - start);
		threads();
		memset(&e, 0, sizeof e);
		e.type = SDL_QUIT;
		SDL_PushEvent(&e);
	}
	real(window);
}
