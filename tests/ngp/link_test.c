/* neogeo-pocket-core 4.2 (D5): the serial port over the cable, 0002-lume-link-cable.patch.
 *
 *   link_test <core> <core of another version> <core with only the patches before> <empty folder>
 *
 * Two consoles are two processes with the core, joined by a socket that delays every packet, with
 * the netpacket calls of RetroArch 1.22.2 and frames in real time. Each runs a cartridge made here:
 * a program for the TLCS-900h that sends a table of its RAM and keeps what it receives, in one of
 * four ways: byte by byte with the BIOS calls, blocks with the BIOS calls, the serial interrupts
 * with the register of the port, and the micro DMA with that register.
 * Run by tests/ngp/run_tests.sh. */
#define _GNU_SOURCE
#include <errno.h>
#include <signal.h>
#include <stdarg.h>
#include <sys/mman.h>
#include <sys/socket.h>
#include <sys/stat.h>
#include <sys/wait.h>
#include <time.h>
#include <unistd.h>

#include "frontend.h"

#define FRAME_US 16598		/* 60.25 fps */
#define FREEZE_US 150000	/* a frame longer than this is a freeze: the PC's own noise is below */
#define A_FRAME 30		/* bytes of the port in one frame, at 19200 baud with parity: 29.1 */

/* The work RAM of the programs, as offsets from 0x4000 */
#define RAM 0x4000
#define LEFT 0x20		/* 16 bits: bytes to send */
#define FROM 0x24		/* 32 bits: the next one */
#define GOT 0x28		/* 16 bits: bytes received */
#define TO 0x2c			/* 32 bits: where the next one goes */
#define REFUSED 0x30		/* 16 bits: the BIOS said the send buffer is full */
#define ASK 0x34		/* the harness asks for RTS_OFF, RTS_ON or KICK; back to 0 when done */
#define USE 0x35		/* 0: the program leaves the port alone */
#define RESULT 0x36
#define SENDS 0x38		/* 16 bits: send interrupts, with the BIOS calls */
#define SENT_TABLE 0x400
#define GOT_TABLE 0xc00
#define GUARD 0x2000		/* nothing writes from here to the stack */
#define GUARD_SIZE 0x800
#define BYTES 2048

enum { RTS_OFF = 1, RTS_ON, KICK };
enum { BIOS, BLOCKS, INTERRUPTS, DMA, PROGRAMS };
static const char *const program_name[] = { "BIOS calls", "BIOS blocks", "interrupts", "micro DMA" };

static const char *core_path, *other_path, *before_path, *folder;
static char who[80];
static unsigned char *ram;

#define CHECK(ok, ...) do { \
		char what_[256]; \
		int n_ = snprintf(what_, sizeof(what_), "%s: ", who); \
		snprintf(what_ + n_, sizeof(what_) - n_, __VA_ARGS__); \
		check(ok, what_); \
	} while (0)

/* ---- the cartridge ---- */

static unsigned at;

static void op(unsigned count, ...)
{
	va_list ap;

	va_start(ap, count);
	while (count--)
		rom[at++] = va_arg(ap, int);
	va_end(ap);
}
#define LO(x) ((x) & 0xff)
#define HI(x) (((x) >> 8) & 0xff)
#define V(x) LO(RAM + (x)), HI(RAM + (x))

enum { Z = 6, C = 7, ALWAYS = 8, NZ = 14 };

static unsigned here(void) { return at; }
static void jump_to(unsigned cc, unsigned target) { int d = target - (at + 3); op(3, 0x70 + cc, LO(d), HI(d)); }
static unsigned jump(unsigned cc) { op(3, 0x70 + cc, 0, 0); return at; }		/* land() says where */
static void land(unsigned from) { rom[from - 2] = LO(at - from); rom[from - 1] = HI(at - from); }

static void set8(unsigned v, unsigned x) { op(5, 0xf1, V(v), 0x00, x); }		/* LD (v),x */
static void compare8(unsigned v, unsigned x) { op(5, 0xc1, V(v), 0x3f, x); }		/* CP (v),x */
static void compare16(unsigned v, unsigned x) { op(6, 0xd1, V(v), 0x3f, LO(x), HI(x)); }
static void add16(unsigned v, unsigned x) { op(6, 0xd1, V(v), 0x38, LO(x), HI(x)); }
static void sub16(unsigned v, unsigned x) { op(6, 0xd1, V(v), 0x3a, LO(x), HI(x)); }
static void store_a(unsigned v) { op(4, 0xf1, V(v), 0x41); }
static void load_xhl(unsigned v) { op(4, 0xe1, V(v), 0x23); }				/* LD XHL,(v) */
static void a_from_table(void) { op(2, 0x83, 0x21); }					/* LD A,(XHL) */
static void a_to_table(void) { op(2, 0xb3, 0x41); }					/* LD (XHL),A */
static void bios(unsigned call) { op(4, 0xc7, 0x31, 0x03, call); op(1, 0xf9); }		/* LD W3,call: SWI 1 */
static void result(void) { op(3, 0xc7, 0x30, 0x89); store_a(RESULT); }			/* LD A,A3 */
static void rb3_is_a(void) { op(3, 0xc7, 0x35, 0x99); }
static void a_is_rb3(void) { op(3, 0xc7, 0x35, 0x89); }
static void rb3_is(unsigned x) { op(4, 0xc7, 0x35, 0x03, x); }
static void xhl3_is_xhl(void) { op(3, 0xe7, 0x3c, 0x9b); }
static void vector(unsigned v, unsigned target)						/* LDW (v),target */
{
	target += ROM_AT;
	op(6, 0xf1, LO(v), HI(v), 0x02, LO(target), HI(target));
	op(6, 0xf1, LO(v + 2), HI(v + 2), 0x02, LO(target >> 16), 0);
}
static void xwa_is(unsigned x) { op(5, 0x40, LO(x), HI(x), LO(x >> 16), 0); }
static void dma(unsigned channel, unsigned from, unsigned to, unsigned count, unsigned mode)
{
	xwa_is(from), op(3, 0xe8, 0x2e, channel * 4);			/* LDC DMASn,XWA */
	xwa_is(to), op(3, 0xe8, 0x2e, 0x10 + channel * 4);
	xwa_is(count), op(3, 0xd8, 0x2e, 0x20 + channel * 4);		/* LDC DMACn,WA */
	xwa_is(mode), op(3, 0xc9, 0x2e, 0x22 + channel * 4);		/* LDC DMAMn,A */
}

static void next_to_register(void)
{
	unsigned none;

	compare16(LEFT, 0);
	none = jump(Z);
	load_xhl(FROM), a_from_table();
	op(3, 0xf0, 0x50, 0x41);		/* LD (0x50),A */
	add16(FROM, 1), sub16(LEFT, 1);
	land(none);
}

static void make_program(int kind)
{
	unsigned loop, skip, next, on_send = 0, on_receive = 0;

	at = CODE_AT + sizeof(program) + 16;
	if (kind == BIOS) {
		on_send = here();
		add16(SENDS, 1), op(1, 0x07);
	}
	if (kind == INTERRUPTS) {
		on_receive = here();
		op(2, 0x38, 0x3b);		/* PUSH XWA: PUSH XHL */
		op(3, 0xc0, 0x50, 0x21);	/* LD A,(0x50) */
		load_xhl(TO), a_to_table(), add16(TO, 1), add16(GOT, 1);
		op(3, 0x5b, 0x58, 0x07);	/* POP: POP: RETI */
		on_send = here();
		op(2, 0x38, 0x3b);
		next_to_register();
		op(3, 0x5b, 0x58, 0x07);
	}

	rom[0x1c] = LO(at), rom[0x1d] = HI(at);
	op(5, 0xf1, 0x18, 0x81, 0x00, 0x80);		/* the red background of frontend.h */
	op(6, 0xf1, 0xe0, 0x83, 0x02, 0x0f, 0x00);
	op(3, 0x08, 0xb8, 0x55);			/* the sound chip on, with a tone: LD (n),x */
	op(3, 0x08, 0xa0, 0x88), op(3, 0x08, 0xa0, 0x10), op(3, 0x08, 0xa0, 0x90);
	op(3, 0x08, 0xa1, 0x88), op(3, 0x08, 0xa1, 0x10), op(3, 0x08, 0xa1, 0x90);
	bios(0x10);					/* COMINIT */
	bios(0x15);					/* COMONRTS */
	if (kind == BIOS) {
		vector(0x6fe4, on_send);
		op(3, 0x08, 0x77, 0x05);		/* the send interrupt at level 5 */
	}
	if (kind == INTERRUPTS) {
		vector(0x6fe4, on_send), vector(0x6fe8, on_receive);
		op(3, 0x08, 0x77, 0x55);		/* LD (0x77),0x55: both at level 5 */
	}
	if (kind == DMA) {
		dma(0, 0x50, RAM + GOT_TABLE, BYTES, 0x00);
		dma(1, RAM + SENT_TABLE + 1, 0x50, BYTES - 1, 0x08);
		op(3, 0x08, 0x7c, 0x19);		/* channel 0 at each byte received */
		op(3, 0x08, 0x7d, 0x18);		/* channel 1 at each byte sent */
	}
	op(2, 0x06, 0x00);				/* EI 0 */

	loop = here();
	op(4, 0xc1, V(COUNTER), 0x61);
	compare8(ASK, RTS_OFF), skip = jump(NZ), bios(0x16), set8(ASK, 0), land(skip);
	compare8(ASK, RTS_ON), skip = jump(NZ), bios(0x15), set8(ASK, 0), land(skip);
	compare8(ASK, KICK), skip = jump(NZ);		/* the first byte: its interrupt sends the next */
	op(2, 0x06, 0x07), next_to_register(), op(2, 0x06, 0x00);
	set8(ASK, 0), land(skip);
	compare8(USE, 0), jump_to(Z, loop);

	if (kind == BIOS) {
		compare16(LEFT, 0), skip = jump(Z);
		load_xhl(FROM), a_from_table(), rb3_is_a();
		bios(0x13), result();			/* COMCREATEDATA */
		compare8(RESULT, 0), next = jump(NZ);
		add16(FROM, 1), sub16(LEFT, 1);
		land(skip), skip = jump(ALWAYS);
		land(next), add16(REFUSED, 1);
		land(skip);
		bios(0x14), result();			/* COMGETDATA */
		compare8(RESULT, 0), jump_to(NZ, loop);
		a_is_rb3(), load_xhl(TO), a_to_table();
		add16(TO, 1), add16(GOT, 1);
	}
	if (kind == BLOCKS) {
		compare16(LEFT, 0), skip = jump(Z);
		bios(0x17), result();			/* COMSENDSTATUS: only with nothing waiting */
		compare8(RESULT, 0), next = jump(NZ);
		load_xhl(FROM), xhl3_is_xhl(), rb3_is(64);
		bios(0x19);				/* COMCREATEBUFDATA */
		add16(FROM, 64), sub16(LEFT, 64);
		land(skip), land(next);
		bios(0x18), result();			/* COMRECIVESTATUS: only a whole block */
		compare8(RESULT, 16), jump_to(C, loop);
		load_xhl(TO), xhl3_is_xhl(), rb3_is(16);
		bios(0x1a);				/* COMGETBUFDATA */
		add16(TO, 16), add16(GOT, 16);
		a_is_rb3(), store_a(RESULT);
		compare8(RESULT, 0), jump_to(Z, loop);
		add16(REFUSED, 1);			/* fewer than the BIOS said it had */
	}
	jump_to(ALWAYS, loop);
}

static unsigned get16(unsigned v) { return ram[v] | ram[v + 1] << 8; }
static void put16(unsigned v, unsigned x) { ram[v] = x; ram[v + 1] = x >> 8; }

/* Never 0, which is what the RAM has before */
static unsigned char byte_of(unsigned i, unsigned side)
{
	unsigned char b = i * 167 + side * 91 + (i >> 8) * 13;
	return b ? b : 1;
}

static bool link_environment(unsigned cmd, void *data);

static void power_on(const char *path, int kind, unsigned side)
{
	unsigned i;

	if (!open_core(path))
		exit(2);
	core_set_environment(link_environment);
	make_program(kind);
	if (!load_cartridge())
		exit(2);
	ram = core_get_memory_data(RETRO_MEMORY_SYSTEM_RAM);
	for (i = 0; i < BYTES; i++)
		ram[SENT_TABLE + i] = byte_of(i, side);
	put16(FROM, RAM + SENT_TABLE);
	put16(TO, RAM + GOT_TABLE);
}

/* The right bytes received so far, in order from the first */
static unsigned received(unsigned from_side)
{
	unsigned i;

	for (i = 0; i < BYTES && ram[GOT_TABLE + i] == byte_of(i, from_side); i++)
		;
	return i;
}

/* ---- the frontend: netpacket over a socket ---- */

struct netpacket {
	void (*start)(uint16_t, void (*)(int, const void *, size_t, uint16_t), void (*)(void));
	void (*receive)(const void *, size_t, uint16_t);
	void (*stop)(void);
	void (*poll)(void);
	bool (*connected)(uint16_t);
	void (*disconnected)(uint16_t);
	const char *protocol_version;
};

static struct {
	struct netpacket cb;
	bool offered, host, up;		/* up: the other console's HELLO came */
	int fd;
	unsigned delay_us;
	unsigned bytes_in;		/* of the port, in the packets that came */
	unsigned char in[1 << 18];
	size_t in_count;
} net = { .fd = -1 };

static bool link_environment(unsigned cmd, void *data)
{
	if (cmd == 78) {	/* SET_NETPACKET_INTERFACE; the libretro.h of the core is older */
		net.cb = *(const struct netpacket *)data;
		net.offered = true;
		return true;
	}
	return environment(cmd, data);
}

static uint64_t now_us(void)
{
	struct timespec ts;

	clock_gettime(CLOCK_MONOTONIC, &ts);
	return (uint64_t)ts.tv_sec * 1000000 + ts.tv_nsec / 1000;
}

struct head { uint32_t length, pad; uint64_t sent_us; };

static void hang_up(void)
{
	if (net.fd < 0)
		return;
	close(net.fd);
	net.fd = -1;
	if (net.host)
		net.cb.disconnected(1);
	else
		net.cb.stop();
}

static void net_send(int flags, const void *data, size_t length, uint16_t to)
{
	unsigned char packet[2048];
	struct head h = { length, 0, now_us() };

	(void)flags; (void)to;
	if (net.fd < 0 || !data || length > sizeof(packet) - sizeof(h))
		return;
	memcpy(packet, &h, sizeof(h));
	memcpy(packet + sizeof(h), data, length);
	if (send(net.fd, packet, sizeof(h) + length, MSG_NOSIGNAL) < 0)
		hang_up();
}

static void net_receive(void)
{
	bool closed = false;

	while (net.fd >= 0 && !closed) {
		ssize_t n = recv(net.fd, net.in + net.in_count, sizeof(net.in) - net.in_count, MSG_DONTWAIT);

		if (n > 0)
			net.in_count += n;
		else if (n < 0)
			break;
		else
			closed = true;
	}
	while (net.fd >= 0 && net.in_count >= sizeof(struct head)) {
		struct head h;
		unsigned char packet[2048];

		memcpy(&h, net.in, sizeof(h));
		if (net.in_count < sizeof(h) + h.length || now_us() < h.sent_us + net.delay_us)
			break;
		memcpy(packet, net.in + sizeof(h), h.length);
		net.in_count -= sizeof(h) + h.length;
		memmove(net.in, net.in + sizeof(h) + h.length, net.in_count);
		if (packet[4] == 1)
			net.up = true;
		if (packet[4] == 2)
			net.bytes_in += packet[6];
		net.cb.receive(packet, h.length, net.host ? 1 : 0);
	}
	if (closed && net.in_count < sizeof(struct head))
		hang_up();
}

static uint64_t next_frame, slowest;

static void frame(void)
{
	uint64_t start = now_us();

	net_receive();
	core_run();
	if (now_us() - start > slowest)
		slowest = now_us() - start;
	if (!next_frame || next_frame + 200000 < now_us())
		next_frame = now_us();
	next_frame += FRAME_US;
	while (now_us() < next_frame)
		usleep(next_frame - now_us());
}

static void frames_for(unsigned count) { while (count--) frame(); }

static bool state_loads(void)
{
	size_t size = core_serialize_size();
	void *state = malloc(size);
	bool ok = core_serialize(state, size) && core_unserialize(state, size);

	free(state);
	return ok;
}

/* The console on, joined to the other one and the program using the port */
static void join(const char *path, int kind, unsigned bytes)
{
	int i;

	power_on(path, kind, !net.host);
	run(5);
	CHECK(net.offered, "the core offers the interface");
	CHECK(state_loads(), "a state loads before the session");
	net.cb.start(net.host ? 0 : 1, net_send, net_receive);
	if (net.host && !net.cb.connected(1))
		CHECK(false, "the client is taken");
	for (i = 0; i < 300 && !net.up; i++)
		frame();
	CHECK(net.up, "the consoles answer each other");
	put16(LEFT, bytes);
	ram[USE] = 1;
	if (kind == INTERRUPTS || kind == DMA)
		ram[ASK] = KICK;
	slowest = 0;
}

static void leave(void)
{
	core_unload_game();
	core_deinit();
}

struct pair {
	const char *name;
	int kind;
	unsigned delay_us, pause_ms;
	void (*host)(const struct pair *), (*client)(const struct pair *);
	const char *client_core;
	bool client_dies, host_dies;
};

static bool ended_well(pid_t pid, bool dies)
{
	int status = 0;

	if (waitpid(pid, &status, 0) != pid)
		return false;
	return dies ? WIFSIGNALED(status) && WTERMSIG(status) == SIGKILL
		    : WIFEXITED(status) && WEXITSTATUS(status) == 0;
}

static pid_t start_side(const struct pair *p, bool host, int fd, int other_fd)
{
	pid_t pid;

	fflush(stdout);
	pid = fork();
	if (pid)
		return pid;
	alarm(60);		/* a hang is a failure */
	close(other_fd);
	failures = 0;
	net.host = host;
	net.fd = fd;
	net.delay_us = p->delay_us;
	snprintf(who, sizeof(who), "%s, %s", p->name, host ? "host" : "client");
	(host ? p->host : p->client)(p);
	leave();
	fflush(stdout);
	_exit(failures != 0);
}

/* All of them at the same time: they sleep most of it */
static void run_pairs(const struct pair *p, unsigned count)
{
	pid_t pids[16][2];
	unsigned i;

	for (i = 0; i < count; i++) {
		int fds[2];

		if (socketpair(AF_UNIX, SOCK_STREAM, 0, fds)) {
			perror("socketpair");
			exit(2);
		}
		pids[i][0] = start_side(p + i, true, fds[0], fds[1]);
		pids[i][1] = start_side(p + i, false, fds[1], fds[0]);
		close(fds[0]);
		close(fds[1]);
	}
	for (i = 0; i < count; i++) {
		bool host = ended_well(pids[i][0], p[i].host_dies);
		bool client = ended_well(pids[i][1], p[i].client_dies);

		snprintf(who, sizeof(who), "%s", p[i].name);
		CHECK(host && client, "both consoles passed");
	}
}

/* ---- bytes both ways ---- */

static void exchange(const struct pair *p)
{
	unsigned i, before = 0, now = 0, most = 0, limit = p->kind == BLOCKS ? A_FRAME + 16 : A_FRAME;

	join(core_path, p->kind, BYTES);
	for (i = 0; i < 400 && (now < BYTES || (p->kind != DMA && get16(LEFT))); i++) {
		if (i == 40 && p->pause_ms && !net.host)
			usleep(p->pause_ms * 1000);
		frame();
		now = received(net.host);
		if (now - before > most)
			most = now - before;
		before = now;
	}
	CHECK(now == BYTES, "%u bytes of %u in order, in %u frames", now, BYTES, i);
	if (p->kind != DMA)	/* the DMA stops by itself at the end of the table */
		CHECK(get16(GOT) == BYTES, "none twice and none lost (%u taken)", get16(GOT));
	CHECK(most <= limit, "at the speed of the port: %u in a frame at most", most);
	CHECK(p->kind == BIOS || !get16(REFUSED), "the counts of the BIOS are right");
	CHECK(!state_loads(), "no state is loaded during the session");
	CHECK(slowest < FREEZE_US, "no frame waited for the other console (%u us)", (unsigned)slowest);
	frames_for(40);		/* what is still on its way to the other side */
	if (p->kind == BIOS)
		CHECK(get16(SENDS) == BYTES, "one send interrupt for each byte (%u)", get16(SENDS));
}

static void test_exchange(void)
{
	static const unsigned delays[] = { 0, 2000, 10000 };
	static char names[3][PROGRAMS][64];
	unsigned d, k;

	for (d = 0; d < 3; d++) {
		struct pair pairs[PROGRAMS];

		for (k = 0; k < PROGRAMS; k++) {
			snprintf(names[d][k], sizeof(names[d][k]), "%s, %u ms", program_name[k], delays[d] / 1000);
			pairs[k] = (struct pair){ .name = names[d][k], .kind = k, .delay_us = delays[d],
				.host = exchange, .client = exchange };
		}
		run_pairs(pairs, PROGRAMS);
	}
}

/* ---- RTS: the client says when it takes bytes ---- */

static void rts_host(const struct pair *p)
{
	join(core_path, p->kind, 200);
	frames_for(100);
	CHECK(!get16(LEFT), "the first bytes left");
	put16(LEFT, BYTES - 200 - 64);
	frames_for(210);
	CHECK(!get16(LEFT), "a port that stays closed does not hold this console (%u left)", get16(LEFT));
	frames_for(20);
	put16(LEFT, 64);
	frames_for(100);
	CHECK(slowest < FREEZE_US, "no freeze");
}

static void rts_client(const struct pair *p)
{
	unsigned i, right = 0;

	join(core_path, p->kind, 0);
	ram[ASK] = RTS_OFF;
	frames_for(30);
	CHECK(net.bytes_in >= 200 && !get16(GOT), "RTS off: %u bytes wait, the game gets none", net.bytes_in);
	ram[ASK] = RTS_ON;
	frames_for(65);
	CHECK(received(0) == 200 && get16(GOT) == 200, "RTS on: all of them come");
	ram[ASK] = RTS_OFF;
	frames_for(220);
	ram[ASK] = RTS_ON;
	frames_for(10);
	CHECK(get16(GOT) == 200, "what came while RTS was off for long is gone (%u)", get16(GOT) - 200);
	frames_for(60);
	for (i = 0; i < 64; i++)
		right += ram[GOT_TABLE + 200 + i] == byte_of(BYTES - 64 + i, 0);
	CHECK(get16(GOT) == 264 && right == 64, "and new bytes come again (%u)", get16(GOT) - 200);
}

/* ---- the cable goes in the middle ---- */

static void dies(const struct pair *p)
{
	join(core_path, p->kind, BYTES);
	frames_for(40);
	raise(SIGKILL);
}

static void left_alone(const struct pair *p)
{
	unsigned i, got, count, moved = 0;

	join(core_path, p->kind, BYTES);
	for (i = 0; i < 100 && net.fd >= 0; i++)
		frame();
	CHECK(net.fd < 0, "the cable goes");
	frames_for(20);
	got = received(net.host);
	CHECK(got > 100 && got < BYTES && (p->kind == DMA || get16(GOT) == got),
	      "%u bytes had come, all right", got);
	for (i = 0; i < 100; i++) {
		count = ram[COUNTER];
		frame();
		moved += ram[COUNTER] != count;
	}
	CHECK(moved > 95 && wrong_pixels == 0, "the game goes on");
	CHECK(received(net.host) == got, "and gets nothing more");
	CHECK(p->kind != BIOS || !get16(LEFT), "a byte sent is taken and lost, as without the cable");
	CHECK(slowest < FREEZE_US, "no freeze (%u us)", (unsigned)slowest);
	if (net.host) {
		CHECK(!state_loads(), "the session is still open: no state");
		net.cb.stop();
	}
	CHECK(state_loads(), "without the session a state loads again");
}

/* ---- a core of another version ---- */

static void refused(const struct pair *p)
{
	join(net.host ? core_path : p->client_core, p->kind, BYTES);
	frames_for(120);
	CHECK(!net.bytes_in && !get16(GOT), "no byte passes");
	CHECK(!get16(LEFT) && !get16(REFUSED), "the game sees no cable");
	CHECK(slowest < FREEZE_US, "no freeze");
	frames_for(20);
}

static void test_other_pairs(void)
{
	const struct pair pairs[] = {
		{ .name = "one stops for 500 ms", .kind = BIOS, .delay_us = 2000, .pause_ms = 500,
		  .host = exchange, .client = exchange },
		{ .name = "one stops, interrupts", .kind = INTERRUPTS, .delay_us = 2000, .pause_ms = 500,
		  .host = exchange, .client = exchange },
		{ .name = "RTS", .kind = BIOS, .delay_us = 2000, .host = rts_host, .client = rts_client },
		{ .name = "the client goes", .kind = BIOS, .delay_us = 2000, .host = left_alone,
		  .client = dies, .client_dies = true },
		{ .name = "the client goes, interrupts", .kind = INTERRUPTS, .delay_us = 2000,
		  .host = left_alone, .client = dies, .client_dies = true },
		{ .name = "the host goes", .kind = BIOS, .delay_us = 2000, .host = dies,
		  .client = left_alone, .host_dies = true },
		{ .name = "another version", .kind = BIOS, .host = refused, .client = refused,
		  .client_core = other_path },
	};

	run_pairs(pairs, sizeof(pairs) / sizeof(pairs[0]));
}

/* ---- the other side sends what it should not ---- */

static unsigned char hello[256];
static size_t hello_length;

static void keep_hello(int flags, const void *data, size_t length, uint16_t to)
{
	(void)flags; (void)to;
	if (data && length <= sizeof(hello) && ((const unsigned char *)data)[4] == 1) {
		memcpy(hello, data, length);
		hello_length = length;
	}
}
static void no_poll(void) { }

static void test_hostile(void)
{
	unsigned i, j, before, most = 0, total = 0, dirty = 0, sent = 0;
	unsigned char packet[1024];

	snprintf(who, sizeof(who), "bad packets");
	srand(1);
	power_on(core_path, BIOS, 0);
	run(5);
	ram[USE] = 1;
	net.cb.start(0, keep_hello, no_poll);
	net.cb.connected(1);
	run(2);
	CHECK(hello_length > 0, "the core says HELLO");
	net.cb.receive(hello, hello_length, 1);
	for (i = 0; i < 300; i++) {
		for (j = 0; j < 100; j++) {
			size_t length = rand() % sizeof(packet), k;

			for (k = 0; k < length; k++)
				packet[k] = rand();
			if (j & 1 && length >= 8) {
				memcpy(packet, "LSL1", 4);
				packet[4] = 2 + rand() % 6;	/* not a HELLO: that one is refused */
			}
			net.cb.receive(packet, length, rand() % 3);
		}
		/* well formed, and far more than the window allows */
		for (j = 0; j < 10; j++) {
			memset(packet, 0x5a, sizeof(packet));
			memcpy(packet, "LSL1\2\0\100\0", 8);
			packet[8] = sent, packet[9] = sent >> 8, packet[10] = sent >> 16, packet[11] = 0;
			memset(packet + 12, 0, 4);
			net.cb.receive(packet, 16 + 64 * 10, 1);
			sent += 64;
		}
		put16(TO, RAM + GOT_TABLE);
		before = get16(GOT);
		run(1);
		total += (uint16_t)(get16(GOT) - before);
		if ((uint16_t)(get16(GOT) - before) > most)
			most = (uint16_t)(get16(GOT) - before);
	}
	for (i = 0; i < GUARD_SIZE; i++)
		dirty += ram[GUARD + i] != 0;
	for (i = 64; i < BYTES; i++)
		dirty += ram[GOT_TABLE + i] != 0;
	CHECK(total > 300 * 25 && most <= A_FRAME, "%u bytes taken, %u in a frame at most", total, most);
	CHECK(!dirty && wrong_pixels == 0, "the memory and the picture are right");
	net.cb.stop();
	CHECK(state_loads(), "and a state loads after it");
	leave();
}

/* ---- link-want ---- */

static bool wanted(void)
{
	char path[600];

	snprintf(path, sizeof(path), "%s/lume/link-want", folder);
	return access(path, F_OK) == 0;
}

static void test_want(void)
{
	snprintf(who, sizeof(who), "link-want");
	power_on(core_path, BIOS, 0);
	run(120);
	CHECK(!wanted(), "a game that only starts the port does not want the cable");
	ram[USE] = 1;
	run(3);
	ram[USE] = 0;
	run(120);
	CHECK(!wanted(), "nor one that empties it once");
	ram[USE] = 1;
	run(10);
	CHECK(wanted(), "one that asks for bytes in every frame does");
	ram[USE] = 0;
	run(250);
	CHECK(!wanted(), "until it stops asking");
	ram[USE] = 1;
	run(10);
	core_unload_game();
	CHECK(!wanted(), "or is closed");
	core_deinit();
}

/* ---- without a session: the same as the core without the patch ---- */

#define COMPARED 900

struct run {
	uint64_t video[COMPARED], audio[COMPARED], state[COMPARED];
	size_t state_size;
	unsigned char last_state[1 << 18];
	bool loads_state;
	unsigned loud;			/* samples that are not 0 */
};

static uint64_t hash(uint64_t h, const void *data, size_t size)
{
	const unsigned char *p = data;

	while (size--)
		h = (h ^ *p++) * UINT64_C(0x100000001b3);
	return h;
}

static uint64_t video_hash, audio_hash;
static unsigned loud;

static void hash_video(const void *data, unsigned width, unsigned height, size_t pitch)
{
	unsigned y;

	for (y = 0; y < height; y++)
		video_hash = hash(video_hash, (const char *)data + y * pitch, width * 2);
}
static size_t hash_audio(const int16_t *data, size_t count)
{
	size_t i;

	audio_hash = hash(audio_hash, data, count * 4);
	for (i = 0; i < count * 2; i++)
		loud += data[i] != 0;
	return count;
}

static void record(struct run *r, const char *path, int kind, const struct run *other)
{
	pid_t pid;
	unsigned i;

	fflush(stdout);
	pid = fork();
	if (pid) {
		if (!ended_well(pid, false))
			CHECK(false, "the core runs");
		return;
	}
	power_on(path, kind, 0);
	core_set_video_refresh(hash_video);
	core_set_audio_sample_batch(hash_audio);
	put16(LEFT, BYTES);
	r->state_size = core_serialize_size();
	for (i = 0; i < COMPARED; i++) {
		unsigned char *state = calloc(1, sizeof(r->last_state));

		if (i == 20)
			ram[USE] = 1;
		if (i == 30 || i == 200)
			ram[ASK] = KICK;
		if (i == 300)
			ram[ASK] = RTS_OFF;
		if (i == 400)
			ram[ASK] = RTS_ON;
		if (i == 500)
			put16(FROM, RAM + SENT_TABLE), put16(LEFT, BYTES);
		core_run();
		core_serialize(state, r->state_size);
		r->video[i] = video_hash;
		r->audio[i] = audio_hash;
		r->state[i] = hash(1, state, r->state_size);
		memcpy(r->last_state, state, r->state_size);
		free(state);
	}
	if (other) {
		void *state = malloc(r->state_size);

		run(50);
		r->loads_state = core_unserialize(other->last_state, other->state_size)
			&& core_serialize(state, r->state_size)
			&& !memcmp(state, other->last_state, r->state_size);
	}
	r->loud = loud;
	leave();
	_exit(0);
}

/* The CPU time of a frame, the best of some: the PC does other things too */
static double time_core(const char *path, bool uses_port)
{
	double *best = mmap(NULL, sizeof(*best), PROT_READ | PROT_WRITE, MAP_SHARED | MAP_ANONYMOUS, -1, 0);
	int i;

	fflush(stdout);
	if (fork() == 0) {
		power_on(path, BIOS, 0);
		ram[USE] = uses_port;
		run(100);
		for (i = 0; i < 10; i++) {
			clock_t start = clock();
			double us;

			run(100);
			us = (clock() - start) * 1e6 / CLOCKS_PER_SEC / 100;
			if (!i || us < *best)
				*best = us;
		}
		_exit(0);
	}
	wait(NULL);
	return *best;
}

static void print_cost(const char *what, bool uses_port)
{
	double with = 1e9, without = 1e9, us;
	int i;

	for (i = 0; i < 10; i++) {
		if ((us = time_core(before_path, uses_port)) < without)
			without = us;
		if ((us = time_core(core_path, uses_port)) < with)
			with = us;
	}
	printf("     %s, a frame: %.1f us, %.1f us without the patch (%+.1f%%)\n",
	       what, with, without, (with / without - 1) * 100);
}

static void test_without_session(void)
{
	struct run *with = mmap(NULL, 2 * sizeof(*with), PROT_READ | PROT_WRITE, MAP_SHARED | MAP_ANONYMOUS, -1, 0);
	struct run *without = with + 1;
	int kind;

	for (kind = 0; kind < PROGRAMS; kind++) {
		snprintf(who, sizeof(who), "no session, %s", program_name[kind]);
		record(without, before_path, kind, NULL);
		record(with, core_path, kind, without);
		CHECK(with->video[10] && with->loud > COMPARED * 100 && with->state[100] != with->state[101],
		      "(there is something to compare)");
		CHECK(!memcmp(with->video, without->video, sizeof(with->video)), "the same picture");
		CHECK(!memcmp(with->audio, without->audio, sizeof(with->audio)), "the same sound");
		CHECK(with->state_size == without->state_size
		      && !memcmp(with->state, without->state, sizeof(with->state)),
		      "the same state in %u frames", COMPARED);
		CHECK(with->loads_state, "a state of the core without the patch loads");
	}
	print_cost("a game that leaves the port alone", false);
	print_cost("a game that asks for bytes all the time", true);
}

int main(int argc, char **argv)
{
	setvbuf(stdout, NULL, _IOLBF, 0);
	alarm(300);
	if (argc != 5) {
		fprintf(stderr, "usage: link_test <core> <core of another version> <core before the patch> <empty folder>\n");
		return 2;
	}
	core_path = argv[1];
	other_path = argv[2];
	before_path = argv[3];
	save_folder = folder = argv[4];
	setenv("XDG_RUNTIME_DIR", folder, 1);

	test_without_session();
	test_exchange();
	test_other_pairs();
	test_want();
	test_hostile();
	return failures != 0;
}
