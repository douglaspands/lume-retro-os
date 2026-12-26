/* The shared serial cable of the cores (aports/_lume_shared/serial-link), on
 * the PC (Lume Retro OS, neogeo-pocket-core 4.1): this program plays the
 * frontend, with the netpacket calls of RetroArch 1.22.2, and two emulated
 * serial ports that write and read known bytes. No core and no game is needed.
 *
 * Most tests run two processes, the host here and the client in a child, joined
 * by a socket that delays every packet by a given time. As in RetroArch, what a
 * console sends goes through a buffer of 128 KiB, and a send with the buffer
 * full blocks: a module that floods a stopped console hangs here too.
 *
 * Build and run: README.md. seriallink <scratch folder> [other build of it]
 * With the second argument the child runs that program: a build for another
 * architecture checks the two against each other.
 * Exit 0 when every check passed. */
#define _GNU_SOURCE
#include "lume_serial_link.h"

#include <errno.h>
#include <signal.h>
#include <stdarg.h>
#include <stdio.h>
#include <stdlib.h>
#include <string.h>
#include <sys/socket.h>
#include <sys/stat.h>
#include <sys/wait.h>
#include <time.h>
#include <unistd.h>

#ifdef HAVE_LIBRETRO_H
#include <libretro.h> /* RetroArch's own: checks the copy inside the module */
#else
#define RETRO_ENVIRONMENT_SET_NETPACKET_INTERFACE 78
#define RETRO_NETPACKET_FLUSH_HINT (1 << 2)
typedef void (*retro_netpacket_send_t)(int, const void *, size_t, uint16_t);
typedef void (*retro_netpacket_poll_receive_t)(void);
struct retro_netpacket_callback {
	void (*start)(uint16_t, retro_netpacket_send_t, retro_netpacket_poll_receive_t);
	void (*receive)(const void *, size_t, uint16_t);
	void (*stop)(void);
	void (*poll)(void);
	bool (*connected)(uint16_t);
	void (*disconnected)(uint16_t);
	const char *protocol_version;
};
#endif

#define FRAME_US 1000      /* the tests run faster than a console */
#define SLOW_FRAME_US 200000 /* a frame longer than this is a freeze (PC noise is far below) */

static int g_failed;
static const char *g_who = "host";
static const char *g_dir, *g_peer_program;

static void check(bool ok, const char *fmt, ...)
{
	va_list ap;
	va_start(ap, fmt);
	fprintf(stderr, "seriallink: %s: %s: ", ok ? "ok" : "FAILED", g_who);
	vfprintf(stderr, fmt, ap);
	fputc('\n', stderr);
	va_end(ap);
	if (!ok)
		g_failed++;
}

static uint64_t now_us(void)
{
	struct timespec ts;
	clock_gettime(CLOCK_MONOTONIC, &ts);
	return (uint64_t)ts.tv_sec * 1000000 + ts.tv_nsec / 1000;
}

/* ---- the frontend ---- */

struct head { uint32_t len, pad; uint64_t sent_us; };

static struct {
	struct retro_netpacket_callback cb;
	bool have_cb, refuse;
	int fd;                 /* -1: no connection */
	bool host, playing;     /* playing: the host sends to the client */
	unsigned lat_us;
	unsigned char out[128 << 10], in[1 << 20];
	size_t out_n, in_n;
	bool eof;
	uint64_t blocked_us;    /* time spent in blocking sends */
	uint64_t slowest_us;    /* the longest frame */
} fe = { .fd = -1 };

static bool env(unsigned cmd, void *data)
{
	if (cmd != RETRO_ENVIRONMENT_SET_NETPACKET_INTERFACE || fe.refuse)
		return false;
	fe.cb = *(const struct retro_netpacket_callback *)data;
	fe.have_cb = true;
	return true;
}

static void fe_hangup(void)
{
	bool was_playing = fe.playing;
	if (fe.fd < 0)
		return;
	close(fe.fd);
	fe.fd = -1;
	fe.playing = false;
	fe.out_n = fe.in_n = 0;
	fe.eof = false;
	if (!fe.host)
		fe.cb.stop();
	else if (was_playing)
		fe.cb.disconnected(1);
}

static bool fe_flush(bool block)
{
	size_t done = 0;
	uint64_t start = now_us();
	while (done < fe.out_n) {
		ssize_t n = send(fe.fd, fe.out + done, fe.out_n - done, MSG_NOSIGNAL | (block ? 0 : MSG_DONTWAIT));
		if (n < 0 && errno == EINTR)
			continue;
		if (n < 0 && (errno == EAGAIN || errno == EWOULDBLOCK))
			break;
		if (n <= 0)
			return false;
		done += (size_t)n;
	}
	memmove(fe.out, fe.out + done, fe.out_n - done);
	fe.out_n -= done;
	if (block)
		fe.blocked_us += now_us() - start + 1;
	return true;
}

static void fe_send(int flags, const void *buf, size_t len, uint16_t to)
{
	(void)to;
	if (fe.fd < 0 || !fe.playing)
		return;         /* RetroArch drops it */
	if (buf && len) {
		struct head h = { (uint32_t)len, 0, now_us() };
		if (sizeof(fe.out) - fe.out_n < sizeof(h) + len && !fe_flush(true)) {
			fe_hangup();
			return;
		}
		memcpy(fe.out + fe.out_n, &h, sizeof(h));
		memcpy(fe.out + fe.out_n + sizeof(h), buf, len);
		fe.out_n += sizeof(h) + len;
	}
	if ((flags & RETRO_NETPACKET_FLUSH_HINT) && !fe_flush(false))
		fe_hangup();
}

/* delivers what is due; the end of the connection comes after its last packet */
static void fe_receive(void)
{
	while (fe.fd >= 0 && !fe.eof && fe.in_n < sizeof(fe.in)) {
		ssize_t n = recv(fe.fd, fe.in + fe.in_n, sizeof(fe.in) - fe.in_n, MSG_DONTWAIT);
		if (n > 0)
			fe.in_n += (size_t)n;
		else if (n < 0 && (errno == EAGAIN || errno == EWOULDBLOCK || errno == EINTR))
			break;
		else
			fe.eof = true;
	}
	while (fe.fd >= 0 && fe.in_n >= sizeof(struct head)) {
		struct head h;
		unsigned char pkt[4096];
		memcpy(&h, fe.in, sizeof(h));
		if (h.len > sizeof(pkt) || fe.in_n < sizeof(h) + h.len || now_us() < h.sent_us + fe.lat_us)
			break;
		memcpy(pkt, fe.in + sizeof(h), h.len);
		fe.in_n -= sizeof(h) + h.len;
		memmove(fe.in, fe.in + sizeof(h) + h.len, fe.in_n);
		fe.cb.receive(pkt, h.len, fe.host ? 1 : 0);
	}
	if (fe.fd >= 0 && fe.eof && fe.in_n < sizeof(struct head))
		fe_hangup();
}

/* one frame of the console: the frontend's network, then the core's */
static void frame_with(void (*core)(void), bool wants)
{
	uint64_t start = now_us(), t;
	fe_receive();
	if (core)
		core();
	lsl_frame(wants);
	t = now_us() - start;
	if (t > fe.slowest_us)
		fe.slowest_us = t;
	usleep(FRAME_US);
}
static void frame(void) { frame_with(NULL, false); }

static bool frames_until(enum lsl_status want, int max)
{
	while (lsl_status() != want && max-- > 0)
		frame();
	return lsl_status() == want;
}

/* ---- the two processes ---- */

static pid_t spawn_client(const char *test, unsigned lat_us)
{
	int sv[2];
	pid_t pid;
	char fd[16], lat[16];
	if (socketpair(AF_UNIX, SOCK_STREAM, 0, sv)) {
		perror("socketpair");
		exit(2);
	}
	snprintf(fd, sizeof(fd), "%d", sv[1]);
	snprintf(lat, sizeof(lat), "%u", lat_us);
	fflush(NULL);
	pid = fork();
	if (!pid) {
		close(sv[0]);
		execl(g_peer_program, g_peer_program, "--client", test, fd, lat, g_dir, (char *)NULL);
		perror(g_peer_program);
		_exit(2);
	}
	close(sv[1]);
	fe.fd = sv[0];
	fe.lat_us = lat_us;
	fe.playing = true;
	fe.slowest_us = fe.blocked_us = 0;
	return pid;
}

static void host_init(const char *core_version)
{
	struct lsl_config c = { "host", "test-sio/1", core_version };
	fe.host = true;
	check(lsl_init(env, &c), "the frontend takes the interface");
	fe.cb.start(0, fe_send, fe_receive);
}

static pid_t host_start(const char *test, unsigned lat_us, const char *core_version)
{
	pid_t pid;
	host_init(core_version);
	pid = spawn_client(test, lat_us);
	check(fe.cb.connected(1), "%s: the client joins", test);
	return pid;
}

static void host_end(const char *test, pid_t pid)
{
	int st = 0;
	/* the client leaves by itself: its last packets are for us */
	for (int i = 0; i < 5000 && fe.fd >= 0; i++)
		frame();
	check(waitpid(pid, &st, 0) == pid && WIFEXITED(st) && !WEXITSTATUS(st), "%s: the client passed", test);
	check(!fe.blocked_us, "%s: no send ever blocked", test);
	fe_hangup();
	fe.cb.stop();
	lsl_close();
}

/* ---- order: known bytes both ways, at uneven pace ---- */

#define ORDER_BYTES 12000

static uint8_t byte_of(unsigned i, unsigned side) { return (uint8_t)((i * 167 + side * 91 + (i >> 8)) & 0xFF); }
static uint64_t tick_of(unsigned i, unsigned side) { return ((uint64_t)(side + 1) << 40) + (uint64_t)i * 0x10001; }

static struct { unsigned wrote, read, wrong, side; int frame, pause_at, pause_us; } order;

static void order_core(void)
{
	struct lsl_byte b;
	unsigned burst = (unsigned)(order.frame * 7 % 23), pace = 5 + (unsigned)(order.frame * 5 % 19);
	if (order.frame++ == order.pause_at)
		usleep((useconds_t)order.pause_us);
	if (lsl_status() != LSL_UP)
		return;
	while (burst-- && order.wrote < ORDER_BYTES && lsl_tx_free()) {
		unsigned i = order.wrote;
		if (!lsl_write(tick_of(i, order.side), byte_of(i, order.side), (uint8_t)(i % 5)))
			order.wrong++;
		order.wrote++;
		if (i % 11 == 0)
			lsl_flush();
	}
	if (order.frame % 3 == 0)
		lsl_poll();
	while (pace-- && lsl_peek(&b)) {
		unsigned i = order.read++;
		struct lsl_byte r;
		if (!lsl_read(&r) || r.tick != b.tick || r.value != b.value || r.flags != b.flags
				|| b.value != byte_of(i, !order.side) || b.tick != tick_of(i, !order.side) || b.flags != i % 5)
			order.wrong++;
	}
}

static void run_order(unsigned side, int pause_at, int pause_ms)
{
	struct lsl_stats st;
	memset(&order, 0, sizeof(order));
	order.side = side;
	order.pause_at = pause_at;
	order.pause_us = pause_ms * 1000;
	check(frames_until(LSL_UP, 5000), "the cable comes up");
	for (int i = 0; i < 20000 && (order.wrote < ORDER_BYTES || order.read < ORDER_BYTES) && lsl_status() == LSL_UP; i++)
		frame_with(order_core, false);
	lsl_get_stats(&st);
	check(order.read == ORDER_BYTES && !order.wrong, "%u bytes in order with their ticks and flags (%u wrong), round trip %u us",
	      order.read, order.wrong, (unsigned)st.rtt_us);
	check(!st.dropped && !st.bad, "nothing dropped, no bad packet");
	/* what is left goes, and the other side reads it */
	for (int i = 0; i < 300 && lsl_status() == LSL_UP; i++)
		frame();
}

static void test_order(unsigned lat_us)
{
	pid_t pid = host_start("order", lat_us, "v1");
	fprintf(stderr, "seriallink: -- order, %u us each way\n", lat_us);
	run_order(0, -1, 0);
	check(fe.slowest_us < SLOW_FRAME_US, "the slowest frame took %u us", (unsigned)fe.slowest_us);
	host_end("order", pid);
}
static void client_order(void) { run_order(1, -1, 0); }

static void test_pause(void)
{
	pid_t pid = host_start("pause", 2000, "v1");
	fprintf(stderr, "seriallink: -- pause: the client stops for 700 ms, the host goes on\n");
	run_order(0, -1, 0);
	check(fe.slowest_us < SLOW_FRAME_US, "the host kept running, slowest frame %u us", (unsigned)fe.slowest_us);
	host_end("pause", pid);
}
static void client_pause(void) { run_order(1, 200, 700); }

/* ---- drop: the client dies in the middle, another one comes ---- */

static void drop_core(void)
{
	static unsigned n;
	lsl_write(n, (uint8_t)n, 0);
	n++;
}

static void test_drop(void)
{
	unsigned gen, left, n, wrong = 0;
	struct lsl_byte b;
	int st;
	pid_t pid;
	fprintf(stderr, "seriallink: -- drop: the client is killed, then a new one joins\n");
	pid = host_start("die", 2000, "v1");
	check(frames_until(LSL_UP, 5000), "the cable comes up");
	gen = lsl_generation();
	for (int i = 0; i < 5000 && lsl_status() == LSL_UP; i++)
		frame_with(drop_core, false);
	waitpid(pid, &st, 0);
	check(lsl_status() == LSL_WAITING, "the drop is seen");
	check(!lsl_write(0, 1, 0) && !lsl_tx_free(), "a byte for nobody is gone, not queued");
	left = lsl_rx_count();
	/* the last packets are lost when a failed send finds the drop first */
	for (n = 0; lsl_read(&b); n++)
		wrong += b.value != (n < 10 ? n : n - 10);
	check(left >= 10 && left <= 110 && n == left && !wrong, "the %u bytes that had arrived can still be read, in order", left);
	check(!lsl_wait_grant(1000, 20000), "nothing waits for a console that left");
	for (int i = 0; i < 100; i++)
		frame_with(drop_core, false);
	check(fe.slowest_us < SLOW_FRAME_US && !fe.blocked_us, "no freeze, slowest frame %u us", (unsigned)fe.slowest_us);

	pid = spawn_client("order", 0);
	check(fe.cb.connected(1), "a new client joins the same session");
	run_order(0, -1, 0);
	check(lsl_generation() == gen + 1, "the generation changed once");
	host_end("drop", pid);
}
static void client_die(void)
{
	check(frames_until(LSL_UP, 5000), "the cable comes up");
	for (int i = 0; i < 10; i++)
		lsl_write(0, (uint8_t)i, 0);
	for (int i = 0; i < 100; i++)
		frame_with(drop_core, false);
	raise(SIGKILL);
}

/* the other way: the host goes, the client's frontend stops the session */
static void test_host_leaves(void)
{
	int st = 0;
	pid_t pid = host_start("orphan", 0, "v1");
	fprintf(stderr, "seriallink: -- the host leaves\n");
	check(frames_until(LSL_UP, 5000), "the cable comes up");
	for (int i = 0; i < 50; i++)
		frame_with(drop_core, false);
	fe_hangup();
	check(waitpid(pid, &st, 0) == pid && WIFEXITED(st) && !WEXITSTATUS(st), "the client passed");
	fe.cb.stop();
	lsl_close();
}
static void client_orphan(void)
{
	check(frames_until(LSL_UP, 5000), "the cable comes up");
	for (int i = 0; i < 5000 && lsl_status() != LSL_OFF; i++)
		frame_with(drop_core, false);
	check(lsl_status() == LSL_OFF, "the session ended here");
	for (int i = 0; i < 50; i++)
		frame_with(drop_core, false);
	check(fe.slowest_us < SLOW_FRAME_US, "no freeze, slowest frame %u us", (unsigned)fe.slowest_us);
}

/* ---- a different core or protocol ---- */

static void refused(void)
{
	struct lsl_stats st;
	check(frames_until(LSL_REFUSED, 5000), "a different version is refused");
	check(!lsl_write(0, 1, 0), "no byte is taken");
	for (int i = 0; i < 100; i++)
		frame();
	lsl_get_stats(&st);
	check(!st.sent && !st.received && !lsl_rx_count(), "no byte passed");
}
static void test_mismatch(const char *test)
{
	pid_t pid = host_start(test, 0, "v1");
	fprintf(stderr, "seriallink: -- %s\n", test);
	refused();
	host_end(test, pid);
}

/* ---- overflow: the client stops, the host writes too much ---- */

static void test_overflow(void)
{
	unsigned took = 0;
	struct lsl_stats st;
	pid_t pid = host_start("overflow", 0, "v1");
	fprintf(stderr, "seriallink: -- overflow: the client stops for 1 s, the host writes 6000 bytes\n");
	check(frames_until(LSL_UP, 5000), "the cable comes up");
	while (!lsl_rx_count())         /* the client says when it stops */
		frame();
	lsl_rx_clear();
	usleep(20000);
	/* grants to a stopped console must not fill the frontend's buffer: these
	 * would be 640 KB on their way */
	for (unsigned i = 1; i <= 20000; i++)
		lsl_grant(i);
	check(!fe.blocked_us, "20000 grants to a stopped console do not block");
	for (unsigned i = 0; i < 6000; i++) {
		if (lsl_write(took, (uint8_t)took, 0))
			took++;
		if (i % 50 == 0)
			frame();
	}
	lsl_get_stats(&st);
	check(took == 2 * LSL_QUEUE, "%u bytes taken: one queue on its way, one here", took);
	check(st.dropped == 6000 - took && st.sent == LSL_QUEUE, "%u dropped and counted", (unsigned)st.dropped);
	check(fe.slowest_us < SLOW_FRAME_US && !fe.blocked_us, "no freeze, slowest frame %u us", (unsigned)fe.slowest_us);
	host_end("overflow", pid);
}
static void client_overflow(void)
{
	struct lsl_byte b;
	unsigned n = 0, wrong = 0;
	check(frames_until(LSL_UP, 5000), "the cable comes up");
	lsl_write(0, 1, 0);
	frame();
	usleep(1000000);
	for (int i = 0; i < 3000 && (n < 2 * LSL_QUEUE || lsl_peer_grant() < 20000); i++) {
		frame();
		while (lsl_read(&b))
			wrong += b.tick != n++;
	}
	check(n == 2 * LSL_QUEUE && !wrong, "the %u bytes taken arrive in order, no other", n);
	check(lsl_peer_grant() == 20000, "the newest grant arrives after them");
}

/* ---- lockstep: the shape of the WonderSwan's port ---- */

#define STEP 800
#define LOCK_FRAMES 60
#define FRAME_TICKS 40704

static struct { uint64_t now, next_send; unsigned late, got, wrong, timeouts, sent; bool stop_waiting; } lock;

static void lock_core(void)
{
	uint64_t end = lock.now + FRAME_TICKS;
	struct lsl_byte b;
	while (lock.now < end) {
		/* a byte takes at least STEP ticks to leave: that is the promise */
		uint64_t to = lock.now + STEP < end ? lock.now + STEP : end;
		if (lock.now >= lock.next_send) {
			lsl_write(lock.now + STEP, (uint8_t)lock.sent++, 0);
			lock.next_send = lock.now + 4 * STEP;
		}
		lsl_grant(lock.now + STEP);
		if (!lsl_wait_grant(to, 20000))
			lock.timeouts++;
		lock.now = to;
		while (lsl_peek(&b) && b.tick <= lock.now) {
			lsl_read(NULL);
			if (b.tick + STEP < lock.now)
				lock.late++;
			lock.wrong += b.value != (uint8_t)lock.got++;
		}
	}
}

static void run_lockstep(void)
{
	memset(&lock, 0, sizeof(lock));
	check(frames_until(LSL_UP, 5000), "the cable comes up");
	for (int i = 0; i < LOCK_FRAMES; i++)
		frame_with(lock_core, false);
	check(!lock.timeouts && !lock.late && !lock.wrong && lock.got + 2 >= lock.sent,
	      "%u frames in step, %u bytes on their tick (%u late, %u wrong, %u waits without the grant)",
	      LOCK_FRAMES, lock.got, lock.late, lock.wrong, lock.timeouts);
}
static void test_lockstep(void)
{
	uint64_t first, rest;
	pid_t pid = host_start("lockstep", 0, "v1");
	fprintf(stderr, "seriallink: -- lockstep, then the client stops answering for 1 s\n");
	run_lockstep();
	/* the client sleeps now: one slow frame, then full speed */
	fe.slowest_us = 0;
	frame_with(lock_core, false);
	first = fe.slowest_us;
	fe.slowest_us = 0;
	for (int i = 0; i < 100; i++)
		frame_with(lock_core, false);
	rest = fe.slowest_us;
	check(first >= 40000 && first < SLOW_FRAME_US, "the first frame waits its limit (%u us)", (unsigned)first);
	check(rest < 20000, "the next ones do not wait (slowest %u us)", (unsigned)rest);
	host_end("lockstep", pid);
}
static void client_lockstep(void)
{
	run_lockstep();
	usleep(1000000);
}

/* ---- one process: the wire, the third console, link-want ---- */

static unsigned char w_buf[64][1024];
static size_t w_len[64];
static uint16_t w_to[64];
static unsigned w_n;
static void w_send(int flags, const void *buf, size_t len, uint16_t to)
{
	(void)flags;
	if (!buf || w_n >= 64 || len > sizeof(w_buf[0]))
		return;
	memcpy(w_buf[w_n], buf, len);
	w_len[w_n] = len;
	w_to[w_n++] = to;
}
static void w_poll(void) {}

static void hello_of(unsigned char *p, const char *protocol, const char *core, unsigned wire)
{
	memset(p, 0, 76);
	memcpy(p, "LSL1\1\0", 6);
	p[6] = (unsigned char)wire;
	memcpy(p + 8, protocol, strlen(protocol));
	memcpy(p + 40, core, strlen(core));
	p[73] = 4;              /* a queue of 1024 */
}

static void test_wire(void)
{
	struct lsl_config c = { "wire", "test-sio/1", "v1" };
	unsigned char hello[76];
	static const unsigned char data[26] = { 'L', 'S', 'L', '1', 2, 0, 1, 0, 0, 0, 0, 0, 0, 0, 0, 0,
		0x88, 0x77, 0x66, 0x55, 0x44, 0x33, 0x22, 0x11, 0xA5, 0x03 };
	static const unsigned char grant[16] = { 'L', 'S', 'L', '1', 4, 0, 0, 0, 0xEF, 0xCD, 0xAB, 0x89, 0x67, 0x45, 0x23, 0x01 };
	struct lsl_byte b;
	struct lsl_stats st;

	fprintf(stderr, "seriallink: -- the wire format and packets that are not right\n");
	fe.host = true;
	check(lsl_init(env, &c), "the frontend takes the interface");
	check(!strcmp(fe.cb.protocol_version, "test-sio/1 v1"), "the frontend knows the version too");
	fe.cb.start(0, w_send, w_poll);
	check(lsl_is_host() && lsl_status() == LSL_WAITING, "the host waits");
	check(fe.cb.connected(3) && !w_n, "a client joins, nothing is sent inside the callback");
	check(!fe.cb.connected(4), "a third console is refused");
	fe.cb.disconnected(4);
	check(lsl_init(env, &c) && lsl_status() == LSL_WAITING, "init again leaves the session alone");
	lsl_frame(false);
	hello_of(hello, "test-sio/1", "v1", 1);
	check(w_n == 1 && w_to[0] == 3 && w_len[0] == 76 && !memcmp(w_buf[0], hello, 76), "HELLO, byte for byte");
	hello_of(hello, "test-sio/1", "v1", 2);
	fe.cb.receive(hello, 76, 3);
	check(lsl_status() == LSL_REFUSED, "another wire version is refused");
	hello_of(hello, "test-sio/1", "v1", 1);
	fe.cb.receive(hello, 76, 4);
	check(lsl_status() == LSL_REFUSED, "a packet of another player is ignored");
	fe.cb.receive(hello, 76, 3);
	check(lsl_status() == LSL_UP, "the same version is taken");
	w_n = 0;
	lsl_write(UINT64_C(0x1122334455667788), 0xA5, 3);
	check(!w_n, "a write only queues");
	lsl_flush();
	check(w_n == 1 && w_len[0] == sizeof(data) && !memcmp(w_buf[0], data, sizeof(data)), "DATA, byte for byte");
	w_n = 0;
	lsl_grant(UINT64_C(0x0123456789ABCDEF));
	lsl_grant(5);
	check(w_n == 1 && w_len[0] == 16 && !memcmp(w_buf[0], grant, 16), "GRANT, byte for byte, and never back");
	fe.cb.receive(grant, 16, 3);
	check(lsl_peer_grant() == UINT64_C(0x0123456789ABCDEF), "a grant is read");
	lsl_get_stats(&st);
	{
		unsigned bad = st.bad;
		unsigned char broken[26];
		for (unsigned n = 0; n < sizeof(data); n++)
			fe.cb.receive(data, n, 3);
		fe.cb.receive(NULL, 0, 3);
		memcpy(broken, data, sizeof(data));
		broken[4] = 99;
		fe.cb.receive(broken, sizeof(broken), 3);
		memcpy(broken, data, sizeof(data));
		broken[6] = 200;
		fe.cb.receive(broken, sizeof(broken), 3);
		lsl_get_stats(&st);
		check(st.bad == bad + 29 && !lsl_rx_count(), "%u broken packets ignored", (unsigned)st.bad - bad);
	}
	fe.cb.receive(data, sizeof(data), 3);
	check(lsl_rx_count() == 1 && lsl_read(&b) && b.tick == UINT64_C(0x1122334455667788) && b.value == 0xA5 && b.flags == 3,
	      "a byte is read with its tick and flags");
	check(!lsl_read(&b) && !lsl_peek(NULL), "then the queue is empty");
	usleep(3100000);
	check(fe.cb.connected(4) && lsl_status() == LSL_WAITING, "a console silent for 3 s gives its place to a new one");
	fe.cb.disconnected(3);
	w_n = 0;
	lsl_frame(false);
	check(w_n == 1 && w_to[0] == 4, "the new one gets the HELLO");
	fe.cb.stop();
	check(lsl_status() == LSL_OFF && !lsl_is_host(), "stop ends the session");
	lsl_close();

	fe.refuse = true;
	check(!lsl_init(env, &c), "a frontend without netpacket is told");
	fe.refuse = false;
}

static long want_pid(void)
{
	char p[600], buf[32] = "", exact[32];
	FILE *f;
	size_t n;
	snprintf(p, sizeof(p), "%s/lume/link-want", g_dir);
	f = fopen(p, "r");
	if (!f)
		return -1;
	n = fread(buf, 1, sizeof(buf) - 1, f);
	buf[n] = 0;
	fclose(f);
	snprintf(exact, sizeof(exact), "%ld\n", strtol(buf, NULL, 10));
	return strcmp(buf, exact) ? -2 : strtol(buf, NULL, 10);
}

static void test_want(void)
{
	char p[600];
	uint64_t start;
	fprintf(stderr, "seriallink: -- link-want, without a session\n");
	snprintf(p, sizeof(p), "%s/lume", g_dir);
	rmdir(p);
	lsl_frame(false);
	check(want_pid() == -1, "a game that does not use the port writes nothing");
	lsl_frame(true);
	check(want_pid() == (long)getpid(), "the first frame with the port in use writes the pid, and the folder");
	for (int i = 0; i < LSL_WANT_OFF_FRAMES - 1; i++)
		lsl_frame(false);
	check(want_pid() == (long)getpid(), "it stays for %d frames without the port", LSL_WANT_OFF_FRAMES - 1);
	lsl_frame(true);
	for (int i = 0; i < LSL_WANT_OFF_FRAMES - 1; i++)
		lsl_frame(false);
	check(want_pid() == (long)getpid(), "one frame with the port starts the count again");
	lsl_frame(false);
	check(want_pid() == -1, "then it goes");
	lsl_frame(true);
	lsl_close();
	check(want_pid() == -1, "closing the game removes it");
	lsl_close();
	start = now_us();
	for (int i = 0; i < 10000000; i++)
		lsl_frame(false);
	fprintf(stderr, "seriallink: without a session a frame costs %.1f ns\n", (double)(now_us() - start) / 10000.0);
}

/* ---- main ---- */

static int client_main(char **a)
{
	const char *test = a[2];
	struct lsl_config c = { "client", "test-sio/1", "v1" };
	g_who = "client";
	fe.fd = atoi(a[3]);
	fe.lat_us = (unsigned)atoi(a[4]);
	g_dir = a[5];
	fe.playing = true;
	if (!strcmp(test, "other core"))
		c.core_version = "v2";
	if (!strcmp(test, "other protocol"))
		c.protocol = "test-sio/2";
	check(lsl_init(env, &c), "the frontend takes the interface");
	fe.cb.start(1, fe_send, fe_receive);
	check(!lsl_is_host(), "a client is not the host");
	if (!strcmp(test, "order")) client_order();
	else if (!strcmp(test, "pause")) client_pause();
	else if (!strcmp(test, "die")) client_die();
	else if (!strcmp(test, "orphan")) client_orphan();
	else if (!strcmp(test, "overflow")) client_overflow();
	else if (!strcmp(test, "lockstep")) client_lockstep();
	else refused();
	check(!fe.blocked_us, "no send ever blocked");
	lsl_close();
	return g_failed ? 1 : 0;
}

int main(int argc, char **argv)
{
	alarm(120);             /* a hang is a failure */
	if (argc == 6 && !strcmp(argv[1], "--client"))
		return client_main(argv);
	if (argc != 2 && argc != 3) {
		fprintf(stderr, "usage: seriallink <scratch folder> [other build of it]\n");
		return 2;
	}
	g_dir = argv[1];
	g_peer_program = argc == 3 ? argv[2] : argv[0];
	mkdir(g_dir, 0700);
	setenv("XDG_RUNTIME_DIR", g_dir, 1);

	test_wire();
	test_want();
	test_order(0);
	test_order(2000);
	test_order(10000);
	test_pause();
	test_drop();
	test_host_leaves();
	test_mismatch("other core");
	test_mismatch("other protocol");
	test_overflow();
	test_lockstep();

	fprintf(stderr, "seriallink: %s\n", g_failed ? "FAILED" : "all checks passed");
	return g_failed ? 1 : 0;
}
