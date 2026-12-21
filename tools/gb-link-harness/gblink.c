/* The system side of the GB/GBC link cable of gambatte_lume, on the PC (Lume
 * Retro OS, lume-link 8.3): a minimal libretro frontend that runs the core
 * with a tiny ROM built here (no game needed) and checks, against the core's
 * patches 0001 and 0002:
 *
 *  1. a game that arms a transfer on the external clock writes link-want
 *     (this process's pid) at its first frame, and keeps it;
 *  2. link-cable "server 127.0.0.1 <port>" brings the cable up while the game
 *     runs: this program connects, sends a transfer frame and gets the answer
 *     frame of the armed side (second byte 128);
 *  3. link-cable removed: the cable goes (the connection closes);
 *  4. link-cable "client 127.0.0.1 <port>": the core connects to this program;
 *  5. a link-cable that is not valid takes the cable away too;
 *  6. unloading the game removes link-want;
 *  7. a game that starts one transfer on the internal clock writes link-want
 *     and removes it ~3 s (180 frames) after it stopped using the port, and
 *     never reads link-cable after that.
 *
 * Build and run (README.md): gblink <core.so> <scratch folder> <port>
 * Exit 0 when every check passed. */
#define _GNU_SOURCE
#include <dlfcn.h>
#include <errno.h>
#include <fcntl.h>
#include <netinet/in.h>
#include <arpa/inet.h>
#include <stdarg.h>
#include <stdbool.h>
#include <stdint.h>
#include <stdio.h>
#include <stdlib.h>
#include <string.h>
#include <sys/socket.h>
#include <sys/stat.h>
#include <unistd.h>

/* the libretro calls this program uses (libretro.h, API version 1) */
struct retro_game_info { const char *path; const void *data; size_t size; const char *meta; };
typedef bool (*env_t)(unsigned, void *);
#define ENV_GET_CAN_DUPE 3
#define ENV_GET_SYSTEM_DIRECTORY 9
#define ENV_SET_PIXEL_FORMAT 10
#define ENV_GET_SAVE_DIRECTORY 31

static void (*r_set_environment)(env_t);
static void (*r_set_video)(void (*)(const void *, unsigned, unsigned, size_t));
static void (*r_set_audio)(void (*)(int16_t, int16_t));
static void (*r_set_audio_batch)(size_t (*)(const int16_t *, size_t));
static void (*r_set_input_poll)(void (*)(void));
static void (*r_set_input_state)(int16_t (*)(unsigned, unsigned, unsigned, unsigned));
static void (*r_init)(void);
static void (*r_deinit)(void);
static bool (*r_load_game)(const struct retro_game_info *);
static void (*r_unload_game)(void);
static void (*r_run)(void);

static char g_dir[512];
static int g_failed;

static bool env(unsigned cmd, void *data)
{
	switch (cmd) {
	case ENV_GET_CAN_DUPE:
		*(bool *)data = true;
		return true;
	case ENV_SET_PIXEL_FORMAT:
		return true;
	case ENV_GET_SYSTEM_DIRECTORY:
	case ENV_GET_SAVE_DIRECTORY:
		*(const char **)data = g_dir;
		return true;
	}
	return false;
}
static void video(const void *d, unsigned w, unsigned h, size_t p) { (void)d; (void)w; (void)h; (void)p; }
static void audio(int16_t l, int16_t r) { (void)l; (void)r; }
static size_t audio_batch(const int16_t *d, size_t n) { (void)d; return n; }
static void input_poll(void) {}
static int16_t input_state(unsigned a, unsigned b, unsigned c, unsigned d) { (void)a; (void)b; (void)c; (void)d; return 0; }

static void check(bool ok, const char *fmt, ...)
{
	va_list ap;
	va_start(ap, fmt);
	fprintf(stderr, "gblink: %s: ", ok ? "ok" : "FAILED");
	vfprintf(stderr, fmt, ap);
	fputc('\n', stderr);
	va_end(ap);
	if (!ok)
		g_failed++;
}

/* A 32 KiB ROM-only cartridge: at 0x150 it writes `sc` to SC (FF02) once,
 * then reads SC forever, as a game waiting for the other side does (the core
 * looks at the cable when the game touches the serial registers). 0x80 arms a
 * transfer on the external clock (it stays armed until the other side clocks
 * it); 0x81 starts one on the internal clock (done in about 1 ms). */
static unsigned char *make_rom(unsigned char sc)
{
	unsigned char *rom = calloc(1, 0x8000);
	const unsigned char entry[] = { 0x00, 0xC3, 0x50, 0x01 };  /* nop; jp 0x150 */
	/* ld a,sc; ldh (02),a; loop: ldh a,(02); jr loop */
	const unsigned char code[] = { 0x3E, sc, 0xE0, 0x02, 0xF0, 0x02, 0x18, 0xFC };
	unsigned char x = 0;
	memcpy(rom + 0x100, entry, sizeof(entry));
	memcpy(rom + 0x150, code, sizeof(code));
	memcpy(rom + 0x134, "LUMELINK", 8);
	for (int i = 0x134; i <= 0x14C; i++)
		x = x - rom[i] - 1;
	rom[0x14D] = x;
	return rom;
}

static void path_of(char *out, size_t n, const char *name)
{
	snprintf(out, n, "%s/lume/%s", g_dir, name);
}

static long want_pid(void)
{
	char p[600], buf[32] = "";
	path_of(p, sizeof(p), "link-want");
	FILE *f = fopen(p, "r");
	if (!f)
		return -1;
	if (!fgets(buf, sizeof(buf), f))
		buf[0] = 0;
	fclose(f);
	return strtol(buf, NULL, 10);
}

static void write_cable(const char *line)
{
	char p[600];
	path_of(p, sizeof(p), "link-cable");
	FILE *f = fopen(p, "w");
	if (f) {
		fputs(line, f);
		fclose(f);
	}
}

static void remove_cable(void)
{
	char p[600];
	path_of(p, sizeof(p), "link-cable");
	unlink(p);
}

static void frames(int n)
{
	while (n-- > 0)
		r_run();
}

/* runs frames at 60 Hz (the core looks at its sockets a few times a second of
 * real time) until `fd` is readable with `want` bytes, at most `max` frames */
static int frames_until_bytes(int fd, unsigned char *buf, int want, int max)
{
	int got = 0;
	for (int i = 0; i < max && got < want; i++) {
		r_run();
		usleep(16667);
		ssize_t n = recv(fd, buf + got, want - got, MSG_DONTWAIT);
		if (n == 0)
			return -1;
		if (n > 0)
			got += (int)n;
	}
	return got;
}

/* runs frames until the other side closed `fd`, at most `max` frames */
static bool frames_until_closed(int fd, int max)
{
	unsigned char b;
	for (int i = 0; i < max; i++) {
		r_run();
		ssize_t n = recv(fd, &b, 1, MSG_DONTWAIT);
		if (n == 0 || (n < 0 && errno != EAGAIN && errno != EWOULDBLOCK))
			return true;
	}
	return false;
}

static bool load(unsigned char sc)
{
	static unsigned char *rom;
	free(rom);
	rom = make_rom(sc);
	struct retro_game_info info = { NULL, rom, 0x8000, NULL };
	return r_load_game(&info);
}

#define SYM(v, name) do { *(void **)&v = dlsym(core, name); if (!v) { fprintf(stderr, "gblink: %s missing\n", name); return 2; } } while (0)

int main(int argc, char **argv)
{
	if (argc != 4) {
		fprintf(stderr, "usage: gblink <core.so> <scratch folder> <port>\n");
		return 2;
	}
	int port = atoi(argv[3]);
	snprintf(g_dir, sizeof(g_dir), "%s", argv[2]);
	char lume[600];
	path_of(lume, sizeof(lume), "");
	mkdir(g_dir, 0700);
	mkdir(lume, 0700);
	setenv("XDG_RUNTIME_DIR", g_dir, 1);
	remove_cable();

	void *core = dlopen(argv[1], RTLD_NOW | RTLD_LOCAL);
	if (!core) {
		fprintf(stderr, "gblink: %s\n", dlerror());
		return 2;
	}
	SYM(r_set_environment, "retro_set_environment");
	SYM(r_set_video, "retro_set_video_refresh");
	SYM(r_set_audio, "retro_set_audio_sample");
	SYM(r_set_audio_batch, "retro_set_audio_sample_batch");
	SYM(r_set_input_poll, "retro_set_input_poll");
	SYM(r_set_input_state, "retro_set_input_state");
	SYM(r_init, "retro_init");
	SYM(r_deinit, "retro_deinit");
	SYM(r_load_game, "retro_load_game");
	SYM(r_unload_game, "retro_unload_game");
	SYM(r_run, "retro_run");
	r_set_environment(env);
	r_set_video(video);
	r_set_audio(audio);
	r_set_audio_batch(audio_batch);
	r_set_input_poll(input_poll);
	r_set_input_state(input_state);
	r_init();

	/* 1. armed on the external clock: link-want at once */
	if (!load(0x80)) {
		fprintf(stderr, "gblink: the ROM did not load\n");
		return 2;
	}
	frames(2);
	check(want_pid() == (long)getpid(), "an armed transfer writes link-want with the pid (%ld)", want_pid());

	/* 2. the system sets the cable as the server, while the game runs */
	char line[96];
	snprintf(line, sizeof(line), "server 127.0.0.1 %d\n", port);
	write_cable(line);
	frames(65);
	int c = socket(AF_INET, SOCK_STREAM, 0);
	struct sockaddr_in a;
	memset(&a, 0, sizeof(a));
	a.sin_family = AF_INET;
	a.sin_port = htons(port);
	a.sin_addr.s_addr = htonl(INADDR_LOOPBACK);
	bool conn = connect(c, (struct sockaddr *)&a, sizeof(a)) == 0;
	check(conn, "link-cable makes the running game a server on port %d", port);
	unsigned char tx[2] = { 0x42, 0 }, rx[2] = { 0, 0 };
	if (conn && send(c, tx, 2, 0) == 2) {
		int got = frames_until_bytes(c, rx, 2, 120);
		check(got == 2 && rx[1] == 128, "the armed game answers a transfer (got %d bytes, second %d)", got, rx[1]);
	} else
		check(false, "a transfer frame was not sent");

	/* 3. link-cable removed: the cable goes */
	remove_cable();
	check(frames_until_closed(c, 130), "removing link-cable closes the cable");
	close(c);

	/* 4. the system sets the cable as the client */
	int l = socket(AF_INET, SOCK_STREAM, 0);
	int one = 1;
	setsockopt(l, SOL_SOCKET, SO_REUSEADDR, &one, sizeof(one));
	a.sin_port = htons(port + 1);
	bool listening = bind(l, (struct sockaddr *)&a, sizeof(a)) == 0 && listen(l, 1) == 0;
	fcntl(l, F_SETFL, O_NONBLOCK);
	snprintf(line, sizeof(line), "client 127.0.0.1 %d\n", port + 1);
	write_cable(line);
	int s = -1;
	for (int i = 0; listening && i < 200 && s < 0; i++) {
		r_run();
		s = accept(l, NULL, NULL);
	}
	check(s >= 0, "link-cable makes the running game a client of port %d", port + 1);

	/* 5. a link-cable that is not valid takes the cable away */
	write_cable("garbage\n");
	check(s >= 0 && frames_until_closed(s, 130), "a link-cable that is not valid takes the cable away");
	if (s >= 0)
		close(s);
	close(l);
	remove_cable();

	/* 6. unloading the game removes link-want */
	r_unload_game();
	check(want_pid() == -1, "unloading the game removes link-want");

	/* 7. one transfer on the internal clock: link-want, then gone after ~3 s */
	if (!load(0x81)) {
		fprintf(stderr, "gblink: the ROM did not load\n");
		return 2;
	}
	frames(2);
	check(want_pid() == (long)getpid(), "a transfer on the internal clock writes link-want");
	frames(170);
	check(want_pid() == (long)getpid(), "link-want stays while the port was used less than 3 s ago");
	frames(20);
	check(want_pid() == -1, "link-want goes ~3 s after the last use of the port");
	/* nothing reads link-cable now: a cable written after that never comes up */
	snprintf(line, sizeof(line), "server 127.0.0.1 %d\n", port + 2);
	write_cable(line);
	frames(130);
	c = socket(AF_INET, SOCK_STREAM, 0);
	a.sin_port = htons(port + 2);
	check(connect(c, (struct sockaddr *)&a, sizeof(a)) != 0, "without link-want, link-cable is not read");
	close(c);
	remove_cable();
	r_unload_game();
	r_deinit();

	fprintf(stderr, "gblink: %s\n", g_failed ? "FAILED" : "all checks passed");
	return g_failed ? 1 : 0;
}
