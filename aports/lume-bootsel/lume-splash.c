/*
 * lume-splash: the boot splash of Lume Retro OS (openspec change launcher-adjustments,
 * task 11.2, design D9, P-12; screen approved in 5.1 and 11.1, docs/lume-launcher/
 * design-das-telas.md).
 *
 * The kernel no longer writes on the panel (no console=tty1 on the command line): its log
 * stays in the ring buffer, on the serial console and in the boot log. The initramfs init
 * starts this program in the background as early as it can; it stays across switch_root
 * (every file it needs is opened through a descriptor of /dev, which the init moves into the
 * new root) and ends when the launcher has drawn its first picture.
 *
 *   - tty1 goes to KD_GRAPHICS at once, so the framebuffer console draws nothing; the splash
 *     is drawn on /dev/fb0 (the DRM fbdev emulation): the "lume" wordmark, the bar of the
 *     four boot steps and the "R2 console" hint, in the colours of the default theme. It is
 *     drawn once, then the bar and its line again when the step changes.
 *   - The bar is smooth (task 16.7): during step k of 4 it fills ((k-1) + ease(x)) / 4, with
 *     ease(x) = 0.95 (1 - e^(-2x)) and x the time since the step's mark over the time the step
 *     usually takes (lume-core's progress.rs, ease and fill_at): it slows down and never reaches
 *     k/4 before the step ends, then jumps to the next share. Never full: the launcher takes
 *     the screen. The usual times are the factory ones (lume-core's steptimes.rs) until the card
 *     is mounted, then the learned ones of ROMS/system/lume/step-times ("boot - <k> <cs>"). The
 *     step starts are the kernel log timestamps of the marks (microseconds since boot, the
 *     clock of CLOCK_MONOTONIC). While the splash shows, the bar's growing end is redrawn at
 *     most every BAR_MS, only the columns that changed: a poll timeout, no busy loop.
 *   - The steps are the kernel log lines the boot already writes (launcher-adjustments 5.2,
 *     BOOT_MARKS of lume-core's progress.rs): nothing new on the boot path (P-58). Since
 *     task 16.5 each step is the phase its text names: the system until the root is mounted,
 *     the card until the initramfs hands ROMS over, the services until the frontend.
 *   - Every record of /dev/kmsg below PANEL_LEVEL is written to tty1 as dmesg prints it, as the
 *     kernel did before. loglevel= does not count here: it is the serial's, which only shows
 *     warnings and errors unless BOOT/verbose asks for all (fast-boot D4). OpenRC writes there
 *     through rc-tee. tty1 therefore holds the same text as the old text boot, out of sight.
 *   - R2 (BTN_TR2, read by evdev at any moment, also held when the splash opens), a failure
 *     (a "lume: ERROR:" line, the emergency shell, the frontend given up), the device tree
 *     list of lume-bootsel, a framebuffer that does not come or services that never end:
 *     tty1 goes back to KD_TEXT and the console shows that text, the newest line at the
 *     bottom, and goes on until the launcher. On a step that failed (not the shell) the
 *     first error line stays fixed on the last row, white on #aa0000 (approved prototype).
 *     Only this boot: the next one opens the splash again.
 *   - The launcher has drawn when a CRTC of the card shows a framebuffer other than the
 *     fbdev one: the splash leaves the picture on the screen until then (no black between
 *     the two) and ends, tty1 left in KD_GRAPHICS (KD_TEXT under a DRM master gives the
 *     screen back to the fbdev console, see leave()).
 *   - The hand-over (task 16.9): the splash only leaves with the bar full. Right before its
 *     first frame the launcher connects to the abstract unix socket "lume-splash" (no file and
 *     no permission: the splash runs as root from the initramfs, the launcher as the user in
 *     the new root, and both reach it) and writes "finish". The bar then runs from where it
 *     is to full in FINISH_MS, a frame every FINISH_FRAME_MS, the full bar stays FULL_SHOWN_MS,
 *     and the splash answers "full": the launcher shows its first frame only then (it waits
 *     0.3 s at most, lume-core's FINISH_WAIT). Nothing to finish (the console on the screen,
 *     a failure): "none" at once.
 *
 * This program never writes to the kernel log: the boot log has the same lines with and
 * without the splash. Its own messages go to stderr (the serial console): the errors always, the
 * others once BOOT/verbose is seen (fast-boot D4), so nothing before the init mounts BOOT.
 *
 *   lume-splash [--root DIR]
 *
 * --root is for the tests: every path is read under DIR, and a "device" that is a regular
 * file is a description (tests/unit/test_lume_splash.py): dev/kmsg holds records read as they
 * are appended, dev/fb0 is the pixel memory with its mode in dev/fb0.mode ("640 480 32"),
 * dev/input/eventN holds input_event records (eventN.held: the codes held), dev/dri/card0
 * the framebuffer id of each CRTC, one a line.
 */
#define _GNU_SOURCE
#include <dirent.h>
#include <errno.h>
#include <fcntl.h>
#include <limits.h>
#include <math.h>
#include <poll.h>
#include <signal.h>
#include <stdarg.h>
#include <stddef.h>
#include <stdint.h>
#include <stdio.h>
#include <stdlib.h>
#include <string.h>
#include <sys/ioctl.h>
#include <sys/mman.h>
#include <sys/socket.h>
#include <sys/stat.h>
#include <sys/un.h>
#include <time.h>
#include <unistd.h>
#include <linux/fb.h>
#include <linux/input.h>
#include <linux/kd.h>
#include <drm/drm.h>
#include <drm/drm_mode.h>

#include "splash-assets.h"

#define PANEL_LEVEL 6		/* the console of the panel: the kernel lines up to notice (5) */
#define FB_WAIT_MS 3000	/* the panel's framebuffer, at most this long after the start */
#define SCAN_MS 1000		/* new input devices (the GA36 gamepad comes over a UART) */
#define LANG_MS 200		/* the language file, while the card is being mounted */
#define LANG_WAIT_MS 3000	/* ... and how long the step text waits for it */
#define ERROR_GRACE_MS 150	/* an ERROR line right before the emergency shell is not pinned */
#define SERVICES_MAX_MS 120000	/* the services step without the frontend: show the console */
#define LAUNCHER_POLL_MS 50	/* has the launcher drawn? (one ioctl per CRTC) */
#define LAUNCHER_MAX_MS 20000	/* ... at most this long after "frontend started" */
#define NO_DRM_MS 3000		/* without a card to ask, the wait after "frontend started" */
#define TICK_MS 50		/* test descriptions (regular files) are read again this often */
#define BAR_MS 100		/* the bar moving inside a step: its end redrawn at most this often */
#define FINISH_MS 250		/* the bar's last run to full: lume-core loading.rs FINISH_MS (the test keeps them equal) */
#define FINISH_FRAME_MS 40	/* ... a frame every (loading.rs FINISH_FRAME) */
#define FULL_SHOWN_MS 20	/* ... the full bar on the panel before "full" (loading.rs FULL_SHOWN) */
#define SPLASH_SOCKET "lume-splash"	/* abstract; lume-ui loading.rs SPLASH_SOCKET */
#define CS_MIN 5		/* the learned times kept, centiseconds (steptimes.rs MIN_CS, MAX_CS) */
#define CS_MAX 60000
#define MAX_INPUTS 16
#define MAX_SEEN 64
#define MAX_CRTCS 8

/* the boot steps: lume-core/src/progress.rs, BOOT_MARKS and BOOT_FATAL (the test keeps them equal) */
static const struct { const char *prefix; int step; } marks[] = {
	{ "console: ", 1 }, { "root: ", 2 }, { "ROMS mounted at ", 3 }, { "frontend started: ", 4 },
};
/* not a step (task 16.5): from here the card can be read for the language of the step text */
static const char disk_mark[] = "boot disk at ";
static const char *const fatal_marks[] = { "opening emergency shell", "frontend stopped after " };
static const char *const langs[SA_LANGS] = { "en", "pt", "es" };
/* the time each boot step usually takes, centiseconds: lume-core/src/steptimes.rs, DEFAULTS
 * "boot" (the test keeps them equal); the card's learned times replace them (times_read) */
static const unsigned boot_default_cs[SA_STEPS] = { 250, 420, 1270, 400 };
static unsigned expect_cs[SA_STEPS];
static long long step_us[SA_STEPS + 1];	/* when each step started, kernel log clock (us) */
static int bar_px;			/* the bar's fill on the screen, pixels (only grows) */
static int times_done, card_seen;

static const char *opt_root = "";
static int devfd = -1, ttyfd = -1, kmsgfd = -1, drmfd = -1;
static int sockfd = -1, peerfd = -1;	/* the launcher's socket, and the launcher waiting */
static long t_finish = -1;		/* when the launcher asked for the last run */
static int fin_from;			/* the fill then, pixels */
static int kmsg_file, tty_vt, drm_file;
static volatile sig_atomic_t stop_sig;

struct input {
	int fd, file;
};
static struct input inputs[MAX_INPUTS];
static int ninputs;
static char seen[MAX_SEEN][24];
static int nseen;

static enum { SPLASH, CONSOLE } mode = SPLASH;
static int graphics;		/* tty1 put in KD_GRAPHICS by us */
static int step = 1, failed, shell_seen, pinned;
static int lang = -1, lang_final;
static long t_start, t_disk = -1, t_step2 = -1, t_step4 = -1, t_error = -1, t_scan;
static char pin[512];

static struct {
	uint8_t *mem;
	size_t len;
	unsigned w, h, stride, bpp;
	struct fb_bitfield r, g, b;
	int ox, oy, drawn;
} fb;
static uint32_t crtc_start[MAX_CRTCS];
static int ncrtc_start = -1;

/* --- helpers ------------------------------------------------------------------------- */

static long until(long deadline, long now);

static const char *rp(const char *path)
{
	static char ring[4][PATH_MAX];
	static int next;
	char *out = ring[next++ % 4];

	snprintf(out, PATH_MAX, "%s%s", opt_root, path);
	return out;
}

/* an error: always on the serial */
static void complain(const char *fmt, ...)
{
	char line[600];
	va_list ap;

	va_start(ap, fmt);
	vsnprintf(line, sizeof(line), fmt, ap);
	va_end(ap);
	fprintf(stderr, "lume-splash: %s\n", line);
}

/* what the splash does: only in the verbose mode. The file is remembered once seen: BOOT moves
 * into the new root, out of sight, at the end of the initramfs */
static void say(const char *fmt, ...)
{
	static int verbose;
	char line[600];
	va_list ap;

	if (!verbose && access(rp("/boot/verbose"), F_OK))
		return;
	verbose = 1;
	va_start(ap, fmt);
	vsnprintf(line, sizeof(line), fmt, ap);
	va_end(ap);
	fprintf(stderr, "lume-splash: %s\n", line);
}

static long now_ms(void)
{
	struct timespec ts;

	clock_gettime(CLOCK_MONOTONIC, &ts);
	return ts.tv_sec * 1000L + ts.tv_nsec / 1000000L;
}

/* the clock of the kernel log timestamps, microseconds since boot */
static long long now_us(void)
{
	struct timespec ts;

	clock_gettime(CLOCK_MONOTONIC, &ts);
	return ts.tv_sec * 1000000LL + ts.tv_nsec / 1000;
}

static int fd_is_chr(int fd)
{
	struct stat st;

	return fd >= 0 && !fstat(fd, &st) && S_ISCHR(st.st_mode);
}

/* a small text file (under the root), NUL-terminated; NULL when it cannot be read */
static char *slurp(int dirfd, const char *path, char *buf, size_t size)
{
	int fd = openat(dirfd, path, O_RDONLY | O_CLOEXEC);
	ssize_t n;

	if (fd < 0)
		return NULL;
	n = read(fd, buf, size - 1);
	close(fd);
	if (n < 0)
		return NULL;
	buf[n] = 0;
	return buf;
}

static void tty_write(const char *s, size_t len)
{
	while (ttyfd >= 0 && len > 0) {
		ssize_t n = write(ttyfd, s, len);

		if (n < 0 && errno == EINTR)
			continue;
		if (n <= 0)
			return;
		s += n;
		len -= (size_t)n;
	}
}

static void kd_mode(int m)
{
	if (tty_vt && ioctl(ttyfd, KDSETMODE, m) < 0)
		complain("tty1: KDSETMODE %s failed: %s", m == KD_TEXT ? "text" : "graphics", strerror(errno));
	if (!tty_vt)
		say("tty1: %s (not a vt)", m == KD_TEXT ? "text" : "graphics");
}

/* lume-bootsel's list was laid out for the 80x30 console of VGA 8x16 (the long names of the
 * converted R36S device trees): that font again for it, the rest of this boot */
static void font_8x16(void)
{
	char name[] = "VGA8x16";
	struct console_font_op op;

	memset(&op, 0, sizeof(op));
	op.op = KD_FONT_OP_SET_DEFAULT;
	op.data = (unsigned char *)name;
	if (tty_vt && ioctl(ttyfd, KDFONTOP, &op) < 0)
		complain("tty1: font VGA8x16 failed: %s", strerror(errno));
	if (!tty_vt)
		say("tty1: font VGA8x16 (not a vt)");
}

/* --- the command line ---------------------------------------------------------------- */

/* 1 when the kernel writes on the panel itself (console=ttyN, the vm): the old text boot */
static int read_cmdline(void)
{
	char buf[4096], *tok, *save;
	int panel = 0;

	if (!slurp(AT_FDCWD, rp("/proc/cmdline"), buf, sizeof(buf)))
		return 0;
	for (tok = strtok_r(buf, " \t\n", &save); tok; tok = strtok_r(NULL, " \t\n", &save)) {
		if (!strncmp(tok, "console=tty", 11) && tok[11] >= '0' && tok[11] <= '9')
			panel = 1;
	}
	return panel;
}

/* --- drawing ------------------------------------------------------------------------- */

static uint32_t chan(unsigned v, const struct fb_bitfield *f)
{
	return f->length >= 8 ? (uint32_t)v << f->offset : (uint32_t)(v >> (8 - f->length)) << f->offset;
}

static uint32_t pixval(uint32_t rgb)
{
	return chan((rgb >> 16) & 0xff, &fb.r) | chan((rgb >> 8) & 0xff, &fb.g) | chan(rgb & 0xff, &fb.b);
}

static void put_raw(int x, int y, uint32_t v)
{
	uint8_t *p;

	x += fb.ox;
	y += fb.oy;
	if (x < 0 || y < 0 || (unsigned)x >= fb.w || (unsigned)y >= fb.h)
		return;
	p = fb.mem + (size_t)y * fb.stride + (size_t)x * (fb.bpp / 8);
	if (fb.bpp == 32)
		memcpy(p, &v, 4);
	else {
		uint16_t s = (uint16_t)v;

		memcpy(p, &s, 2);
	}
}

static void put(int x, int y, uint32_t rgb)
{
	put_raw(x, y, pixval(rgb));
}

/* a over b, alpha 0..255 */
static uint32_t blend(uint32_t b, uint32_t a, unsigned alpha)
{
	uint32_t out = 0;
	int sh;

	for (sh = 0; sh <= 16; sh += 8) {
		unsigned cb = (b >> sh) & 0xff, ca = (a >> sh) & 0xff;

		out |= ((ca * alpha + cb * (255 - alpha) + 127) / 255) << sh;
	}
	return out;
}

static void fill(int x, int y, int w, int h, uint32_t rgb)
{
	uint32_t v = pixval(rgb);
	int i, j;

	for (j = y; j < y + h; j++)
		for (i = x; i < x + w; i++)
			put_raw(i, j, v);
}

/* a pre-rendered mask in colour c over the background */
static void mask(const struct sa_mask *m, uint32_t c)
{
	unsigned stride = (m->w + 1u) / 2u, i, j;

	for (j = 0; j < m->h; j++)
		for (i = 0; i < m->w; i++) {
			uint8_t b = m->a[j * stride + i / 2];
			unsigned q = i % 2 ? b & 15u : b >> 4;

			if (q)
				put(m->x + (int)i, m->y + (int)j, blend(SA_BG, c, q * 17u));
		}
}

/* 0..16: coverage of the pixel (px, py) by a rounded box (x, y, w, h, radius r), 4x4 samples */
static unsigned rbox(int px, int py, float x, float y, float w, float h, float r)
{
	unsigned n = 0;
	int sx, sy;

	for (sy = 0; sy < 4; sy++)
		for (sx = 0; sx < 4; sx++) {
			float fx = (float)px + (sx + 0.5f) / 4, fy = (float)py + (sy + 0.5f) / 4;
			float cx = fx < x + r ? x + r : fx > x + w - r ? x + w - r : fx;
			float cy = fy < y + r ? y + r : fy > y + h - r ? y + h - r : fy;

			if (fx >= x && fy >= y && fx < x + w && fy < y + h &&
			    (fx - cx) * (fx - cx) + (fy - cy) * (fy - cy) <= r * r)
				n++;
		}
	return n;
}

/* the fill the bar should have now, pixels: ((k-1) + ease(x)) / 4 during step k (progress.rs
 * fill_at), x = the time since the step's mark over the time it usually takes */
static int bar_target(void)
{
	int k = step < 1 ? 1 : step > SA_STEPS ? SA_STEPS : step;
	long long el = now_us() - step_us[k];
	double x = el > 0 ? (double)el / ((double)expect_cs[k - 1] * 10000.0) : 0.0;
	double e = 0.95 * (1.0 - exp(-2.0 * x));

	return (int)(SA_BAR_W * ((k - 1) + e) / SA_STEPS);
}

/* columns x0..x1-1 of the bar (track muted at 30%, fill accent, fully rounded), filled to bar_px */
static void draw_bar(int x0, int x1)
{
	uint32_t track = blend(SA_BG, SA_MUTED, 77);
	float r = SA_BAR_H / 2.0f;
	int x, y;

	if (x0 < 0)
		x0 = 0;
	if (x1 > SA_BAR_W)
		x1 = SA_BAR_W;
	for (y = 0; y < SA_BAR_H; y++)
		for (x = x0; x < x1; x++) {
			unsigned t = rbox(x, y, 0, 0, SA_BAR_W, SA_BAR_H, r);
			unsigned f = bar_px ? rbox(x, y, 0, 0, (float)bar_px, SA_BAR_H, r) : 0;
			uint32_t c = blend(SA_BG, track, t * 255u / 16u);

			if (f > t)
				f = t;
			put(SA_BAR_X + x, SA_BAR_Y + y, blend(c, SA_ACCENT, f * 255u / 16u));
		}
}

/* the bar moved on inside the step: only its end again (the columns between the old rounded
 * end and the new one), and nothing when not a pixel changed */
static void bar_tick(void)
{
	int px, old = bar_px;

	if (mode != SPLASH || !fb.drawn || failed || t_finish >= 0)
		return;
	px = bar_target();
	if (px <= old)
		return;
	bar_px = px;
	draw_bar(old - SA_BAR_H, px + 2);
}

/* --- the hand-over to the launcher (task 16.9) ---------------------------------------- */

/* the abstract socket the launcher connects to before its first frame ("lume-splash"; with
 * --root the root is appended, so tests never meet each other) */
static void sock_open(void)
{
	struct sockaddr_un a;
	char name[sizeof(a.sun_path)];
	int n = snprintf(name, sizeof(name), "%s%s", SPLASH_SOCKET, opt_root);

	if (n < 0)
		return;
	if ((size_t)n > sizeof(a.sun_path) - 1)
		n = (int)sizeof(a.sun_path) - 1;
	memset(&a, 0, sizeof(a));
	a.sun_family = AF_UNIX;
	memcpy(a.sun_path + 1, name, (size_t)n);	/* sun_path[0] = 0: abstract */
	sockfd = socket(AF_UNIX, SOCK_STREAM | SOCK_NONBLOCK | SOCK_CLOEXEC, 0);
	if (sockfd < 0)
		return;
	if (bind(sockfd, (struct sockaddr *)&a, (socklen_t)(offsetof(struct sockaddr_un, sun_path) + 1 + (size_t)n)) < 0 ||
	    listen(sockfd, 4) < 0) {
		complain("no socket for the launcher: %s", strerror(errno));
		close(sockfd);
		sockfd = -1;
	}
}

/* the answer to the launcher waiting, then its connection closed */
static void answer(const char *s)
{
	ssize_t n;

	if (peerfd < 0)
		return;
	n = write(peerfd, s, strlen(s));
	(void)n;
	close(peerfd);
	peerfd = -1;
}

/* the launcher asked: the last run of the bar, or "none" when the splash is not on the screen */
static void finish_begin(void)
{
	if (mode != SPLASH || !fb.drawn || failed) {
		say("finish asked: nothing on the screen to finish");
		answer("none\n");
		return;
	}
	if (t_finish < 0) {
		t_finish = now_ms();
		fin_from = bar_px;
		say("finish asked: the bar runs to full");
	}
}

/* the launchers knocking (one in practice): "finish\n" right after connecting */
static void sock_accept(void)
{
	int fd;

	if (sockfd < 0)
		return;
	while ((fd = accept4(sockfd, NULL, NULL, SOCK_CLOEXEC)) >= 0) {
		struct pollfd p = { .fd = fd, .events = POLLIN };
		char buf[16];
		ssize_t n = poll(&p, 1, 50) > 0 ? read(fd, buf, sizeof(buf) - 1) : -1;

		if (n < 7 || memcmp(buf, "finish\n", 7)) {
			close(fd);
			continue;
		}
		if (peerfd >= 0)
			answer("none\n");	/* an older ask: the newer one waits for the run */
		peerfd = fd;
		finish_begin();
	}
}

/* ms until the next frame of the last run, or until "full" is due; -1 without a run */
static long finish_due(long now)
{
	long el;

	if (t_finish < 0 || peerfd < 0)
		return -1;
	el = now - t_finish;
	if (el < FINISH_MS)
		return FINISH_MS - el < FINISH_FRAME_MS ? FINISH_MS - el : FINISH_FRAME_MS;
	return until(t_finish + FINISH_MS + FULL_SHOWN_MS, now);
}

/* the last run: from fin_from to the whole bar in FINISH_MS (lume-core finish_fill), only the
 * columns that changed; the full bar on the panel FULL_SHOWN_MS, then "full" */
static void finish_tick(void)
{
	long el;
	int px, old = bar_px;

	if (t_finish < 0 || peerfd < 0)
		return;
	if (mode != SPLASH || failed) {
		answer("none\n");	/* the console took the screen meanwhile (R2) */
		return;
	}
	el = now_ms() - t_finish;
	px = el >= FINISH_MS ? SA_BAR_W : fin_from + (int)((long)(SA_BAR_W - fin_from) * el / FINISH_MS);
	if (px > old) {
		bar_px = px;
		draw_bar(old - SA_BAR_H, px + 2);
	}
	if (el >= FINISH_MS + FULL_SHOWN_MS) {
		say("the bar is full: the launcher may draw (%ld ms)", el);
		answer("full\n");
	}
}

/* the bar and the line under it */
static void draw_step(void)
{
	int px;

	if (!fb.drawn)
		return;
	/* only forward: a learned time read mid-step never moves the bar back */
	px = bar_target();
	if (px > bar_px)
		bar_px = px;
	draw_bar(0, SA_BAR_W);
	/* the line under the bar: step text (once the language is known) and number */
	fill(SA_BAR_X, sa_num[0].y, SA_BAR_W + 1, sa_num[0].h, SA_BG);
	if (lang >= 0)
		mask(&sa_step[lang][step - 1], SA_MUTED);
	mask(&sa_num[step - 1], SA_FG);
}

static void draw_all(void)
{
	fill(-fb.ox, -fb.oy, (int)fb.w, (int)fb.h, SA_BG);
	mask(&sa_dot, SA_ACCENT);
	mask(&sa_word, SA_FG);
	if (lang >= 0)
		mask(&sa_hint[lang], SA_MUTED);
	fb.drawn = 1;
	draw_step();
}

/* --- the card: has the launcher drawn? ----------------------------------------------- */

/* the framebuffer id of each CRTC; -1 when the card cannot tell */
static int crtc_fbs(uint32_t *out, int max)
{
	struct drm_mode_card_res res;
	uint32_t ids[MAX_CRTCS];
	int i, n;

	if (drmfd < 0)
		return -1;
	if (drm_file) {
		char buf[256], *tok, *save;
		ssize_t len = pread(drmfd, buf, sizeof(buf) - 1, 0);

		if (len < 0)
			return -1;
		buf[len] = 0;
		n = 0;
		for (tok = strtok_r(buf, " \n", &save); tok && n < max; tok = strtok_r(NULL, " \n", &save))
			out[n++] = (uint32_t)strtoul(tok, NULL, 10);
		return n;
	}
	memset(&res, 0, sizeof(res));
	if (ioctl(drmfd, DRM_IOCTL_MODE_GETRESOURCES, &res) < 0)
		return -1;
	n = res.count_crtcs < MAX_CRTCS ? (int)res.count_crtcs : MAX_CRTCS;
	memset(&res, 0, sizeof(res));
	res.count_crtcs = (uint32_t)n;
	res.crtc_id_ptr = (uint64_t)(uintptr_t)ids;
	if (ioctl(drmfd, DRM_IOCTL_MODE_GETRESOURCES, &res) < 0)
		return -1;
	if ((int)res.count_crtcs < n)
		n = (int)res.count_crtcs;
	for (i = 0; i < n && i < max; i++) {
		struct drm_mode_crtc c;

		memset(&c, 0, sizeof(c));
		c.crtc_id = ids[i];
		out[i] = ioctl(drmfd, DRM_IOCTL_MODE_GETCRTC, &c) < 0 ? 0 : c.fb_id;
	}
	return i;
}

/* a CRTC shows a framebuffer that was not on the screen when the splash was drawn */
static int launcher_drew(void)
{
	uint32_t now[MAX_CRTCS];
	int n = crtc_fbs(now, MAX_CRTCS), i, j;

	if (n < 0 || ncrtc_start < 0)
		return 0;
	for (i = 0; i < n; i++) {
		int old = 0;

		for (j = 0; j < ncrtc_start; j++)
			old |= now[i] == crtc_start[j];
		if (now[i] && !old)
			return 1;
	}
	return 0;
}

static void drm_open(void)
{
	drmfd = openat(devfd, "dri/card0", O_RDWR | O_CLOEXEC);
	if (drmfd < 0)
		return;
	drm_file = !fd_is_chr(drmfd);
	/* the first file opened on a card becomes its master: give that back at once, the
	 * launcher must get it (it only asks what is on the screen) */
	if (!drm_file)
		ioctl(drmfd, DRM_IOCTL_DROP_MASTER, 0);
}

/* --- the framebuffer ----------------------------------------------------------------- */

static void to_console(const char *why, const char *pin_text);

static int fb_open(void)
{
	struct fb_var_screeninfo var;
	struct fb_fix_screeninfo fix;
	char modebuf[64];
	int fd = openat(devfd, "fb0", O_RDWR | O_CLOEXEC);
	void *mem;

	if (fd < 0)
		return 0;
	memset(&var, 0, sizeof(var));
	memset(&fix, 0, sizeof(fix));
	if (!fd_is_chr(fd)) {
		struct stat st;

		if (!slurp(devfd, "fb0.mode", modebuf, sizeof(modebuf)) ||
		    sscanf(modebuf, "%u %u %u", &var.xres, &var.yres, &var.bits_per_pixel) != 3 ||
		    fstat(fd, &st) < 0) {
			close(fd);
			return 0;
		}
		fix.line_length = var.xres * var.bits_per_pixel / 8;
		fix.smem_len = (uint32_t)st.st_size;
		var.red = (struct fb_bitfield){ 16, 8, 0 };
		var.green = (struct fb_bitfield){ 8, 8, 0 };
		var.blue = (struct fb_bitfield){ 0, 8, 0 };
		if (var.bits_per_pixel == 16) {
			var.red = (struct fb_bitfield){ 11, 5, 0 };
			var.green = (struct fb_bitfield){ 5, 6, 0 };
			var.blue = (struct fb_bitfield){ 0, 5, 0 };
		}
	} else if (ioctl(fd, FBIOGET_VSCREENINFO, &var) < 0 || ioctl(fd, FBIOGET_FSCREENINFO, &fix) < 0) {
		complain("fb0: cannot read the mode: %s", strerror(errno));
		close(fd);
		return -1;
	}
	if ((var.bits_per_pixel != 32 && var.bits_per_pixel != 16) || var.xres < SA_W || var.yres < SA_H ||
	    (size_t)fix.line_length * (var.yoffset + var.yres) > fix.smem_len) {
		complain("fb0: %ux%u, %u bits: not a screen for the splash", var.xres, var.yres, var.bits_per_pixel);
		close(fd);
		return -1;
	}
	mem = mmap(NULL, fix.smem_len, PROT_READ | PROT_WRITE, MAP_SHARED, fd, 0);
	close(fd);
	if (mem == MAP_FAILED) {
		complain("fb0: mmap failed: %s", strerror(errno));
		return -1;
	}
	fb.mem = (uint8_t *)mem + (size_t)var.yoffset * fix.line_length + (size_t)var.xoffset * (var.bits_per_pixel / 8);
	fb.len = fix.smem_len;
	fb.w = var.xres;
	fb.h = var.yres;
	fb.stride = fix.line_length;
	fb.bpp = var.bits_per_pixel;
	fb.r = var.red;
	fb.g = var.green;
	fb.b = var.blue;
	fb.ox = (int)(fb.w - SA_W) / 2;
	fb.oy = (int)(fb.h - SA_H) / 2;
	return 1;
}

static void fb_try(void)
{
	int r;

	if (fb.mem || mode != SPLASH)
		return;
	r = fb_open();
	if (r > 0) {
		long t0 = now_ms();

		draw_all();
		ncrtc_start = crtc_fbs(crtc_start, MAX_CRTCS);
		/* the cost on the boot path, for the before/after measures (serial) */
		say("drawn (%ux%u, %u bits, step %d) in %ld ms, %ld ms after the start", fb.w, fb.h, fb.bpp,
		    step, now_ms() - t0, now_ms() - t_start);
	} else if (r < 0 || now_ms() - t_start >= FB_WAIT_MS) {
		if (r == 0)
			complain("fb0: no framebuffer in %d ms", FB_WAIT_MS);
		to_console(r < 0 ? "no usable framebuffer" : "no framebuffer", NULL);
	}
}

/* --- the console --------------------------------------------------------------------- */

/* the first error line, fixed on the last row while the log scrolls above it */
static void pin_line(const char *text)
{
	struct winsize ws;
	char buf[1024];
	int rows = 0, cols = 0, n;

	if (pinned || !text || !text[0])
		return;
	if (tty_vt && !ioctl(ttyfd, TIOCGWINSZ, &ws)) {
		rows = ws.ws_row;
		cols = ws.ws_col;
	}
	if (rows < 3 || cols < 10) {
		/* the 12x22 console of the 640x480 panel */
		rows = 21;
		cols = 53;
	}
	/* scroll region without the last row, an empty row above it, then the line on the last
	 * row (cursor saved and restored): one write, so no other writer comes in between */
	n = snprintf(buf, sizeof(buf),
		     "\033[1;%dr\033[%d;1H\n\033" "7\033[%d;1H\033[1;37;41m%.*s\033[K\033[0m\033" "8",
		     rows - 1, rows - 1, rows, cols - 1, text);
	if (n > 0)
		tty_write(buf, (size_t)n < sizeof(buf) ? (size_t)n : sizeof(buf) - 1);
	pinned = 1;
	say("error line fixed at the bottom");
}

static void to_console(const char *why, const char *pin_text)
{
	if (mode == CONSOLE) {
		pin_line(pin_text);
		return;
	}
	mode = CONSOLE;
	if (graphics)
		kd_mode(KD_TEXT);
	graphics = 0;
	say("console: %s", why);
	pin_line(pin_text);
}

/* `text`: put tty1 back in KD_TEXT. Never once the launcher has drawn: KD_TEXT makes the
 * kernel restore the fbdev picture by force (drm_fb_helper set_par), over the DRM master's;
 * the fbdev framebuffer (XR24) goes back on the primary plane and every page flip of the
 * launcher (AR24) is refused for the format change, so the screen keeps the splash (GA36,
 * boot 331, 2026-12-12). tty1 then stays in KD_GRAPHICS behind the launcher. */
static void leave(const char *why, int text)
{
	/* the fbdev picture back to the bare background (task 16.6): the kernel shows that buffer
	 * again whenever no DRM master holds the screen, and at the end of a power off (lume-menu
	 * killed by the shutdown) the GA36 showed the old "Opening the launcher 4/4" over the power
	 * screen. The launcher is on the screen by now (or the console takes it): nobody sees this. */
	if (fb.mem && fb.drawn)
		fill(-fb.ox, -fb.oy, (int)fb.w, (int)fb.h, SA_BG);
	if (mode == SPLASH && graphics) {
		/* the boot text stays out of later screens: the console is empty behind the launcher */
		tty_write("\033[2J\033[H", 7);
		if (text)
			kd_mode(KD_TEXT);
	}
	say("%s", why);
	exit(0);
}

/* --- the kernel log ------------------------------------------------------------------ */

static void lang_try(void);
static void times_read(void);

/* step n starts at the kernel log time usec */
static void set_step(int n, long long usec)
{
	long t = now_ms();

	if (n == 1 && step == 1)
		step_us[1] = usec;	/* "console:": step 1 counts from there, as steptimes.rs */
	if (n <= step || failed)
		return;
	step = n;
	step_us[n] = usec;
	if (n >= 2 && t_step2 < 0)
		t_step2 = t;
	if (n >= 4 && t_step4 < 0)
		t_step4 = t;
	/* the root is mounted after the initramfs mounted ROMS (or gave up on it) */
	if (n >= 2)
		lang_final = 1;
	lang_try();
	times_read();
	if (mode == SPLASH)
		draw_step();
	say("step %d", n);
}

/* one message (after the record header, at the kernel log time usec): a boot step, an error,
 * a stop */
static void mark(const char *msg, const char *line, long long usec)
{
	const char *m;
	size_t i;

	if (!strncmp(msg, "lume-bootsel: ", 14)) {
		/* BOOT and ROMS are mounted when the device tree is chosen */
		lang_final = 1;
		if (!strncmp(msg + 14, "list shown", 10) || !strncmp(msg + 14, "question shown", 14)) {
			font_8x16();
			to_console("device tree list on the screen", NULL);
		}
		return;
	}
	if (strncmp(msg, "lume: ", 6))
		return;
	m = msg + 6;
	for (i = 0; i < sizeof(fatal_marks) / sizeof(fatal_marks[0]); i++)
		if (!strncmp(m, fatal_marks[i], strlen(fatal_marks[i]))) {
			failed = 1;
			if (i == 0)
				shell_seen = 1;
			to_console(i == 0 ? "emergency shell" : "frontend given up", NULL);
			return;
		}
	if (!strncmp(m, "ERROR: ", 7)) {
		if (!pin[0])
			snprintf(pin, sizeof(pin), "%s", line);
		if (t_error < 0)
			t_error = now_ms();
		return;
	}
	if (!strncmp(m, disk_mark, sizeof(disk_mark) - 1) && t_disk < 0) {
		t_disk = now_ms();
		lang_try();
		times_read();
		return;
	}
	for (i = 0; i < sizeof(marks) / sizeof(marks[0]); i++)
		if (!strncmp(m, marks[i].prefix, strlen(marks[i].prefix)))
			set_step(marks[i].step, usec);
}

/* one record: "prio,seq,usec,flags;message" (or a bare line) */
static void record(char *rec)
{
	char line[1100];
	unsigned long long usec = 0;
	unsigned prio = 4, n;
	char *msg = rec, *semi;
	int len, err;

	if (rec[0] == ' ' || !rec[0])
		return;		/* a dictionary line of the record before */
	semi = strchr(rec, ';');
	if (semi && sscanf(rec, "%u,%*u,%llu", &prio, &usec) == 2)
		msg = semi + 1;
	n = (unsigned)(usec / 1000000ULL);
	len = snprintf(line, sizeof(line), "[%5u.%06u] %s", n, (unsigned)(usec % 1000000ULL), msg);
	if (len < 0)
		return;
	err = !strncmp(msg, "lume: ERROR: ", 13);
	if ((prio & 7) < PANEL_LEVEL) {
		char out[1200];
		int k = err ? snprintf(out, sizeof(out), "\033[1;37;41m%s\033[K\033[0m\n", line)
			    : snprintf(out, sizeof(out), "%s\n", line);

		if (k > 0)
			tty_write(out, (size_t)k < sizeof(out) ? (size_t)k : sizeof(out) - 1);
	}
	/* the record's own time; a bare line (no header) is taken as now */
	mark(msg, line, msg != rec ? (long long)usec : now_us());
}

static char kbuf[8192];
static size_t klen;

static void kmsg_read(void)
{
	for (;;) {
		ssize_t n = read(kmsgfd, kbuf + klen, sizeof(kbuf) - 1 - klen);
		char *nl;

		if (n < 0 && errno == EPIPE)
			continue;	/* records overwritten before we read them */
		if (n < 0 && errno == EINTR)
			continue;
		if (n <= 0)
			return;
		klen += (size_t)n;
		kbuf[klen] = 0;
		while ((nl = memchr(kbuf, '\n', klen))) {
			size_t used = (size_t)(nl - kbuf) + 1;

			*nl = 0;
			record(kbuf);
			memmove(kbuf, kbuf + used, klen - used);
			klen -= used;
			kbuf[klen] = 0;
		}
		if (klen >= sizeof(kbuf) - 1)
			klen = 0;	/* a line longer than the buffer: dropped */
	}
}

/* --- the language of the step text ---------------------------------------------------- */

static int lang_index(const char *v)
{
	int i;

	for (i = 0; i < SA_LANGS; i++)
		if (!strncmp(v, langs[i], 2) && (v[2] == 0 || v[2] == '"' || v[2] == '\n' || v[2] == ' ' ||
						 v[2] == '\r' || v[2] == '\t'))
			return i;
	return -1;
}

/* `language` of ROMS/system/lume/settings.toml, the launcher's (as ui_lang of lib.sh) */
static int lang_settings(void)
{
	char buf[8192], *line, *save, *v;
	int found = -1;

	if (!slurp(AT_FDCWD, rp("/roms/system/lume/settings.toml"), buf, sizeof(buf)))
		return -1;
	card_seen = 1;
	for (line = strtok_r(buf, "\n", &save); line; line = strtok_r(NULL, "\n", &save)) {
		while (*line == ' ' || *line == '\t')
			line++;
		if (strncmp(line, "language", 8))
			continue;
		v = line + 8;
		while (*v == ' ' || *v == '\t')
			v++;
		if (*v++ != '=')
			continue;
		while (*v == ' ' || *v == '\t' || *v == '"')
			v++;
		found = lang_index(v);
	}
	return found;
}

/* the build's language: "language: xx" of BOOT/VERSION */
static int lang_build(void)
{
	char buf[2048], *p;

	if (!slurp(AT_FDCWD, rp("/boot/VERSION"), buf, sizeof(buf)) || !(p = strstr(buf, "\nlanguage: ")))
		return -1;
	return lang_index(p + 11);
}

static void lang_try(void)
{
	int l;

	if (lang >= 0 || (t_disk < 0 && step < 2))
		return;
	if (!lang_final && t_disk >= 0 && now_ms() - t_disk >= LANG_WAIT_MS)
		lang_final = 1;
	l = lang_settings();
	if (l < 0 && lang_final)
		l = lang_build();
	if (l < 0 && lang_final)
		l = 0;
	if (l < 0)
		return;
	lang = l;
	say("language %s", langs[l]);
	if (mode == SPLASH && fb.drawn) {
		mask(&sa_hint[lang], SA_MUTED);
		draw_step();
	}
}

/* --- the learned step times ----------------------------------------------------------- */

/* "boot - <k> <cs>" lines of ROMS/system/lume/step-times (lume-core's steptimes.rs, written
 * at the end of a boot that reached the launcher) replace the factory times of the current and
 * the later steps. Read once, with the language, while the initramfs has ROMS at /roms: from
 * "boot disk at" until the root is mounted (step 2; at "ROMS mounted at" the card has moved
 * into the new root). A missing file keeps the factory times. */
static void times_read(void)
{
	static char buf[24576];
	char *line, *save;
	unsigned got[SA_STEPS] = { 0 };
	int n = 0;

	if (times_done || (t_disk < 0 && step < 2))
		return;
	if (!slurp(AT_FDCWD, rp("/roms/system/lume/step-times"), buf, sizeof(buf))) {
		if (card_seen || lang_final || step >= 2)
			times_done = 1;
		return;
	}
	times_done = 1;
	for (line = strtok_r(buf, "\n", &save); line; line = strtok_r(NULL, "\n", &save)) {
		unsigned k;
		unsigned long cs;
		int end = -1;

		if (sscanf(line, " boot - %u %lu %n", &k, &cs, &end) != 2 || end < 0 || line[end] ||
		    k < 1 || k > SA_STEPS)
			continue;
		cs = cs < CS_MIN ? CS_MIN : cs > CS_MAX ? CS_MAX : cs;
		got[k - 1] = (unsigned)cs;
	}
	for (n = 0; n < SA_STEPS; n++)
		if (got[n] && n + 1 >= step)
			expect_cs[n] = got[n];
	say("step times %u %u %u %u cs", expect_cs[0], expect_cs[1], expect_cs[2], expect_cs[3]);
}

/* --- R2 ------------------------------------------------------------------------------ */

#define BITS_LEN (KEY_MAX / 8 + 1)
#define TEST_BIT(bits, n) ((bits)[(n) / 8] & (1 << ((n) % 8)))

static int r2_held_file(const char *name)
{
	char path[64], buf[256];

	snprintf(path, sizeof(path), "input/%s.held", name);
	return slurp(devfd, path, buf, sizeof(buf)) && strstr(buf, "BTN_TR2");
}

/* new event devices with R2 (opened once; the others are remembered and skipped) */
static void scan_inputs(void)
{
	int dfd = openat(devfd, "input", O_RDONLY | O_DIRECTORY | O_CLOEXEC);
	struct dirent *e;
	DIR *d;

	t_scan = now_ms();
	if (dfd < 0)
		return;
	d = fdopendir(dfd);
	if (!d) {
		close(dfd);
		return;
	}
	while ((e = readdir(d))) {
		unsigned char bits[BITS_LEN];
		int i, fd, known = 0, file, held = 0;

		if (strncmp(e->d_name, "event", 5) || strchr(e->d_name, '.') || strlen(e->d_name) >= sizeof(seen[0]))
			continue;
		for (i = 0; i < nseen; i++)
			known |= !strcmp(seen[i], e->d_name);
		if (known || nseen >= MAX_SEEN)
			continue;
		snprintf(seen[nseen++], sizeof(seen[0]), "%s", e->d_name);
		fd = openat(dfd, e->d_name, O_RDONLY | O_NONBLOCK | O_CLOEXEC);
		if (fd < 0)
			continue;
		file = !fd_is_chr(fd);
		if (!file) {
			memset(bits, 0, sizeof(bits));
			if (ioctl(fd, EVIOCGBIT(EV_KEY, sizeof(bits)), bits) < 0 || !TEST_BIT(bits, BTN_TR2)) {
				close(fd);
				continue;
			}
			memset(bits, 0, sizeof(bits));
			held = ioctl(fd, EVIOCGKEY(sizeof(bits)), bits) >= 0 && TEST_BIT(bits, BTN_TR2);
		} else {
			held = r2_held_file(e->d_name);
		}
		if (ninputs >= MAX_INPUTS) {
			close(fd);
			continue;
		}
		inputs[ninputs].fd = fd;
		inputs[ninputs].file = file;
		ninputs++;
		if (held)
			to_console("R2 held", NULL);
	}
	closedir(d);
}

static void input_read(struct input *in)
{
	struct input_event ev[16];

	for (;;) {
		ssize_t n = read(in->fd, ev, sizeof(ev));
		size_t i;

		if (n < 0 && errno == EINTR)
			continue;
		if (n < (ssize_t)sizeof(ev[0]))
			return;
		for (i = 0; i < (size_t)n / sizeof(ev[0]); i++)
			if (ev[i].type == EV_KEY && ev[i].code == BTN_TR2 && ev[i].value == 1)
				to_console("R2", NULL);
	}
}

/* --- main ---------------------------------------------------------------------------- */

static void on_signal(int sig)
{
	stop_sig = sig;
}

static long until(long deadline, long now)
{
	return deadline > now ? deadline - now : 0;
}

int main(int argc, char **argv)
{
	struct sigaction sa;
	int i;

	for (i = 1; i < argc; i++) {
		if (!strcmp(argv[i], "--root") && i + 1 < argc)
			opt_root = argv[++i];
		else {
			fprintf(stderr, "usage: lume-splash [--root DIR]\n");
			return 2;
		}
	}
	t_start = now_ms();
	/* step 1 from here until its "console:" mark comes */
	step_us[1] = now_us();
	memcpy(expect_cs, boot_default_cs, sizeof(expect_cs));
	if (read_cmdline()) {
		say("the kernel writes on the panel (console=tty): text boot, no splash");
		return 0;
	}
	memset(&sa, 0, sizeof(sa));
	sa.sa_handler = on_signal;
	sigaction(SIGTERM, &sa, NULL);
	sigaction(SIGINT, &sa, NULL);
	sigaction(SIGHUP, &sa, NULL);
	signal(SIGPIPE, SIG_IGN);

	/* /dev through a descriptor: the init moves it into the new root at switch_root */
	devfd = open(rp("/dev"), O_PATH | O_DIRECTORY | O_CLOEXEC);
	if (devfd < 0) {
		complain("no /dev: %s", strerror(errno));
		return 1;
	}
	ttyfd = openat(devfd, "tty1", O_WRONLY | O_NOCTTY | O_CLOEXEC | (opt_root[0] ? O_APPEND : 0));
	tty_vt = fd_is_chr(ttyfd);
	if (ttyfd >= 0) {
		/* before anything is written there: the framebuffer console draws nothing */
		kd_mode(KD_GRAPHICS);
		graphics = 1;
	}
	kmsgfd = openat(devfd, "kmsg", O_RDONLY | O_NONBLOCK | O_CLOEXEC);
	if (kmsgfd < 0) {
		/* no steps and no way to know when the launcher comes: the console at once */
		complain("no kernel log: %s", strerror(errno));
		if (graphics)
			kd_mode(KD_TEXT);
		return 1;
	}
	kmsg_file = !fd_is_chr(kmsgfd);
	drm_open();
	sock_open();
	scan_inputs();
	fb_try();

	for (;;) {
		struct pollfd pfd[2 + MAX_INPUTS];
		struct input *pin_of[2 + MAX_INPUTS];
		long now = now_ms(), timeout = SCAN_MS - (now - t_scan), due;
		int n = 0, files = kmsg_file, r;

		if (!kmsg_file) {
			pfd[n].fd = kmsgfd;
			pfd[n].events = POLLIN;
			pin_of[n++] = NULL;
		}
		if (sockfd >= 0) {
			pfd[n].fd = sockfd;
			pfd[n].events = POLLIN;
			pin_of[n++] = NULL;
		}
		for (i = 0; i < ninputs; i++) {
			if (inputs[i].file) {
				files = 1;
				continue;
			}
			pfd[n].fd = inputs[i].fd;
			pfd[n].events = POLLIN;
			pin_of[n++] = &inputs[i];
		}
		if (files || (mode == SPLASH && !fb.mem))
			timeout = timeout < TICK_MS ? timeout : TICK_MS;
		if (lang < 0 && (t_disk >= 0 || step >= 2) && timeout > LANG_MS)
			timeout = LANG_MS;
		if (t_error >= 0 && timeout > until(t_error + ERROR_GRACE_MS, now))
			timeout = until(t_error + ERROR_GRACE_MS, now);
		if (t_step4 >= 0 && timeout > LAUNCHER_POLL_MS)
			timeout = LAUNCHER_POLL_MS;
		/* the bar moves inside the step while the splash shows */
		if (mode == SPLASH && fb.drawn && !failed && timeout > BAR_MS)
			timeout = BAR_MS;
		/* the last run's frames and its "full", on time (task 16.9) */
		due = finish_due(now);
		if (due >= 0 && timeout > due)
			timeout = due;
		/* from the root mounted, as before 16.5: ROMS may never be mounted */
		if (t_step2 >= 0 && t_step4 < 0 && mode == SPLASH && timeout > until(t_step2 + SERVICES_MAX_MS, now))
			timeout = until(t_step2 + SERVICES_MAX_MS, now);
		if (timeout < 0)
			timeout = 0;

		r = poll(pfd, (nfds_t)n, (int)timeout);
		if (stop_sig) {
			if (graphics)
				kd_mode(KD_TEXT);
			say("stopped by signal %d", (int)stop_sig);
			return 0;
		}
		if (r < 0 && errno != EINTR)
			usleep(TICK_MS * 1000);

		/* the inputs first: R2 pressed while a failure line arrives still counts as R2 */
		for (i = 0; i < n; i++)
			if (pfd[i].revents & POLLIN && pin_of[i])
				input_read(pin_of[i]);
		for (i = 0; i < ninputs; i++)
			if (inputs[i].file)
				input_read(&inputs[i]);
		kmsg_read();

		now = now_ms();
		if (now - t_scan >= SCAN_MS)
			scan_inputs();
		fb_try();
		if (lang < 0)
			lang_try();
		times_read();
		bar_tick();
		sock_accept();
		finish_tick();
		if (t_error >= 0 && now - t_error >= ERROR_GRACE_MS) {
			/* an ERROR line: the console with the line fixed at the bottom; right before the
			 * emergency shell, the console without it (the prototype's shell) */
			t_error = -2;
			if (!shell_seen)
				to_console("error", pin);
		}
		if (t_step2 >= 0 && t_step4 < 0 && mode == SPLASH && now - t_step2 >= SERVICES_MAX_MS)
			to_console("services still starting", NULL);
		if (t_step4 >= 0) {
			if (launcher_drew())
				leave("the launcher has drawn: done", 0);
			if (ncrtc_start < 0 && now - t_step4 >= NO_DRM_MS)
				leave("frontend started, no card to ask: done", 1);
			if (now - t_step4 >= LAUNCHER_MAX_MS)
				leave("the launcher did not draw in time: done", 1);
		}
	}
}
