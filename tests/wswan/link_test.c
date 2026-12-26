/* neogeo-pocket-core 4.3: the cable of 0002-lume-link-cable.patch. The test is a small libretro
 * frontend with the netpacket calls of RetroArch 1.22.2 and cartridges of its own, made here: V30MZ
 * programs that send and receive known bytes by polling or by interrupt, ask and answer with a
 * timeout, or do to the serial port what the test tells them.
 *
 *   link_test <core> <core without this patch> <scratch folder>    every check
 *   link_test --fuzz <core> <scratch folder>                       broken packets only (sanitizers)
 *   link_test --measure <core> <core without this patch>           the two modes of design D6
 *
 * Most checks have one core here and the other console played by the test, packet by packet. The
 * rest run two cores in two processes at the speed of a console, joined by a socket that delays
 * every packet. The lockstep of --measure is the one of the upstream core: the test gives it the
 * link bus it asks for (call 109), made of the same lume_serial_link. Run by run_tests.sh. */
#define _GNU_SOURCE
#include <dlfcn.h>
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

#include "libretro.h"
#include "lume_serial_link.h"

#define FRAME_NS 13250000	/* 159 lines of 256 cycles at 3.072 MHz */
#define FRAME_CYCLES (159 * 256)
#ifndef LOOKS
#define LOOKS 4		/* of the core at the network, in a frame */
#endif
#ifndef CLIENT_LATE_US
#define CLIENT_LATE_US 5000
#endif
#define FAST 0x40		/* port B3 */
#define ON 0x80
#define CLEAR 0x20

static const char *who = "host";
static int failures, checks;

static void check(bool ok, const char *format, ...)
{
	va_list args;

	checks++;
	if (ok && !getenv("VERBOSE"))
		return;
	failures += !ok;
	printf("%s %s: ", ok ? "ok" : "FAIL", who);
	va_start(args, format);
	vprintf(format, args);
	va_end(args);
	putchar('\n');
	fflush(stdout);
}

static uint64_t now_ns(clockid_t clock)
{
	struct timespec ts;

	clock_gettime(clock, &ts);
	return (uint64_t)ts.tv_sec * 1000000000 + ts.tv_nsec;
}

/* ---- the cores --------------------------------------------------------------- */

#define CORE_FUNCTIONS(F) \
	F(void, set_environment, (retro_environment_t)) \
	F(void, set_video_refresh, (retro_video_refresh_t)) \
	F(void, set_audio_sample_batch, (retro_audio_sample_batch_t)) \
	F(void, set_input_poll, (retro_input_poll_t)) \
	F(void, set_input_state, (retro_input_state_t)) \
	F(void, init, (void)) \
	F(void, deinit, (void)) \
	F(void, reset, (void)) \
	F(void, run, (void)) \
	F(bool, load_game, (const struct retro_game_info *)) \
	F(void, unload_game, (void)) \
	F(void, get_system_info, (struct retro_system_info *)) \
	F(size_t, serialize_size, (void)) \
	F(bool, serialize, (void *, size_t)) \
	F(bool, unserialize, (const void *, size_t)) \
	F(void *, get_memory_data, (unsigned))

struct core {
#define F(type, name, args) type (*name) args;
	CORE_FUNCTIONS(F)
#undef F
};

static struct core lume, before, *core = &lume;
static unsigned char *ram;

static void open_core(struct core *c, const char *path)
{
	void *handle = dlopen(path, RTLD_NOW | RTLD_LOCAL);

	if (!handle) {
		fprintf(stderr, "%s\n", dlerror());
		exit(2);
	}
#define F(type, name, args) *(void **)&c->name = dlsym(handle, "retro_" #name);
	CORE_FUNCTIONS(F)
#undef F
}

/* ---- the cartridges ------------------------------------------------------------ */

#define ROM_SIZE 0x10000
#define GO 0x1000	/* the test starts the program, or gives it an order */
#define END 0x1004	/* where the next received byte goes, from DATA on */
#define OVERRUNS 0x1006
#define SENT 0x1008
#define TIMEOUTS 0x1010
#define WRONG 0x1012
#define LONGEST 0x1014	/* the longest wait for an answer, in frames */
#define DONE 0x1016
#define SEQUENCE 0x1018
#define VBLANKS 0x1020
#define ASKED_AT 0x1022
#define STATUS 0x1030	/* port B3 as the program sees it */
#define TAKEN 0x1031
#define TO_SEND 0x1032
#define DATA 0x3000

static unsigned char rom[ROM_SIZE];
static unsigned at;

static void code(const char *bytes, unsigned length)
{
	memcpy(rom + at, bytes, length);
	at += length;
}
#define CODE(bytes) code(bytes, sizeof(bytes) - 1)

static void word(unsigned value)
{
	rom[at++] = value;
	rom[at++] = value >> 8;
}

static void out_port(int port, int value)
{
	char bytes[4] = { (char)0xB0, (char)value, (char)0xE6, (char)port };

	code(bytes, 4);
}

static void with_word(const char *opcode, unsigned length, unsigned value)
{
	code(opcode, length);
	word(value);
}
#define OP(bytes, value) with_word(bytes, sizeof(bytes) - 1, value)

static void set_vector(int irq, unsigned offset)	/* F000:offset, vectors from 40 on */
{
	OP("\xC7\x06", (0x40 + irq) * 4);
	word(offset);
	OP("\xC7\x06", (0x40 + irq) * 4 + 2);
	word(0xF000);
}

/* A jump forward is closed by here() */
static unsigned jump(int opcode)
{
	rom[at++] = opcode;
	return at++;
}
static void here(unsigned from)
{
	rom[from] = at - (from + 1);
}
static void jump_back(int opcode, unsigned to)
{
	rom[at++] = opcode;
	rom[at] = to - (at + 1);
	at++;
}
static void jump_far_back(unsigned to)
{
	OP("\xE9", to - (at + 3));
}
#define JZ 0x74
#define JNZ 0x75
#define JB 0x72
#define JAE 0x73
#define JBE 0x76
#define JMP 0xEB

/* Something to see and to hear, so that a difference in the emulation shows */
static void begin(void)
{
	unsigned i;
	uint32_t seed = 1;

	memset(rom, 0x90, sizeof(rom));
	for (i = 0x4000; i < 0x5000; i++) {
		seed = seed * 1103515245u + 12345u;
		rom[i] = seed >> 16;
	}
	at = 0;
	CODE("\xFC\xFA\x31\xC0\x8E\xC0\x8E\xD0\xBC\x00\x20\xB8\x00\xF0\x8E\xD8");	/* ds = F000 */
	CODE("\xBE\x00\x40\xBF\x00\x20\xB9\x00\x08\xF3\xA5\x31\xC0\x8E\xD8");	/* tiles; ds = 0 */
	for (i = 0x1C; i < 0x40; i++)
		out_port(i, i * 73);
	out_port(0x07, 0x54);
	out_port(0x8F, 0x80);
	out_port(0x88, 0xA7);
	out_port(0x81, 3);
	out_port(0x90, 0x01);
	out_port(0x91, 9);
	out_port(0x00, 0x03);
	memset(rom + ROM_SIZE - 16, 0, 16);
	memcpy(rom + ROM_SIZE - 16, "\xEA\x00\x00\x00\xF0", 5);
}

static uint8_t byte_of(unsigned n, int side)
{
	return (uint8_t)((n + (n >> 8)) ^ (side ? 0xA5 : 0));
}

/* al = byte_of(si, side) ; out B1 ; si++ ; [SENT] = si */
static void send_next(int side)
{
	CODE("\x89\xF0\x00\xE0\x34");
	rom[at++] = side ? 0xA5 : 0;
	CODE("\xE6\xB1\x46");
	OP("\x89\x36", SENT);
}

/* Receives always, sends count bytes after GO */
static void make_stream(int side, int speed, unsigned count)
{
	unsigned loop, no_byte, no_overrun;

	begin();
	OP("\xBF", DATA);
	OP("\xBE", 0);
	OP("\x89\x3E", END);
	out_port(0xB3, CLEAR);
	out_port(0xB3, ON | speed);
	loop = at;
	CODE("\xE4\xB3\xA8\x01");			/* a byte: [di++] = B1 */
	no_byte = jump(JZ);
	CODE("\xE4\xB1\xAA");
	OP("\x89\x3E", END);
	here(no_byte);
	CODE("\xE4\xB3\xA8\x02");			/* overrun: count it and clear it */
	no_overrun = jump(JZ);
	OP("\xFF\x06", OVERRUNS);
	out_port(0xB3, ON | CLEAR | speed);
	here(no_overrun);
	OP("\x80\x3E", GO);
	rom[at++] = 0;
	jump_back(JZ, loop);
	OP("\x81\xFE", count);
	jump_back(JAE, loop);
	CODE("\xE4\xB3\xA8\x04");
	jump_back(JZ, loop);
	send_next(side);
	jump_back(JMP, loop);
}

/* The same by interrupt: the send-ready one is turned off after the last byte */
static void make_interrupts(int side, int speed, unsigned count)
{
	unsigned loop, end;

	begin();
	OP("\xBF", DATA);
	OP("\xBE", 0);
	OP("\x89\x3E", END);
	set_vector(0, 0x400);
	set_vector(3, 0x500);
	out_port(0xB0, 0x40);
	out_port(0xB3, ON | CLEAR | speed);
	out_port(0xB2, 0x08);
	CODE("\xFB");
	loop = at;
	OP("\x80\x3E", GO);
	rom[at++] = 0;
	jump_back(JZ, loop);
	out_port(0xB2, 0x09);
	CODE("\xF4\xEB\xFD");				/* hlt ; jmp */
	at = 0x400;
	CODE("\x50");
	OP("\x81\xFE", count);
	end = jump(JAE);
	send_next(side);
	out_port(0xB6, 0x01);
	CODE("\x58\xCF");
	here(end);
	out_port(0xB2, 0x08);
	out_port(0xB6, 0x01);
	CODE("\x58\xCF");
	at = 0x500;
	CODE("\x50\xE4\xB1\xAA");
	OP("\x89\x3E", END);
	out_port(0xB6, 0x08);
	CODE("\x58\xCF");
}

/* A handshake as games have: side 0 asks and wants the answer within some frames, or asks again;
 * side 1 answers */
#define ANSWER 0x5A
static void make_handshake(int side, int speed, unsigned timeout)
{
	unsigned loop, wait, got, wrong, shorter;

	begin();
	set_vector(6, 0x400);
	out_port(0xB0, 0x40);
	out_port(0xB3, ON | CLEAR | speed);
	out_port(0xB2, 0x40);
	CODE("\xFB");
	loop = at;
	if (side) {
		CODE("\xE4\xB3\xA8\x01");
		jump_back(JZ, loop);
		CODE("\xE4\xB1\x34\x5A\xE6\xB1");
		OP("\xFF\x06", DONE);
		jump_back(JMP, loop);
	} else {
		OP("\x80\x3E", GO);
		rom[at++] = 0;
		jump_back(JZ, loop);
		CODE("\xE4\xB3\xA8\x04");
		jump_back(JZ, loop);
		OP("\xA0", SEQUENCE);
		CODE("\xE6\xB1");
		OP("\xA1", VBLANKS);
		OP("\xA3", ASKED_AT);
		wait = at;
		CODE("\xE4\xB3\xA8\x01");
		got = jump(JNZ);
		OP("\xA1", VBLANKS);
		OP("\x2B\x06", ASKED_AT);
		OP("\x3D", timeout);
		jump_back(JB, wait);
		OP("\xFF\x06", TIMEOUTS);
		jump_far_back(loop);
		here(got);
		CODE("\xE4\xB1\x34\x5A");
		OP("\x3A\x06", SEQUENCE);
		wrong = jump(JNZ);
		OP("\xA1", VBLANKS);
		OP("\x2B\x06", ASKED_AT);
		OP("\x3B\x06", LONGEST);
		shorter = jump(JBE);
		OP("\xA3", LONGEST);
		here(shorter);
		OP("\xFE\x06", SEQUENCE);
		OP("\xFF\x06", DONE);
		jump_far_back(loop);
		here(wrong);
		OP("\xFF\x06", WRONG);
		jump_far_back(loop);
	}
	at = 0x400;
	CODE("\x50");
	OP("\xFF\x06", VBLANKS);
	out_port(0xB6, 0x40);
	CODE("\x58\xCF");
}

/* [STATUS] = B3 without end, and the orders of the test in [GO] */
enum { READ = 1, WRITE, CLEAR_OVERRUN, PORT_OFF, PORT_ON, REST, BUSY };
static void make_orders(int speed)
{
	unsigned loop, skip, order;

	begin();
	out_port(0xB3, CLEAR);
	loop = at;
	OP("\x80\x3E", GO);			/* at rest the program does not touch the port */
	rom[at++] = REST;
	jump_back(JZ, loop);
	CODE("\xE4\xB3");
	OP("\xA2", STATUS);
	for (order = READ; order <= PORT_ON; order++) {
		OP("\x80\x3E", GO);
		rom[at++] = order;
		skip = jump(JNZ);
		if (order == READ) {
			CODE("\xE4\xB1");
			OP("\xA2", TAKEN);
		} else if (order == WRITE) {
			OP("\xA0", TO_SEND);
			CODE("\xE6\xB1");
		} else
			out_port(0xB3, order == PORT_OFF ? speed : ON | speed | (order == CLEAR_OVERRUN ? CLEAR : 0));
		OP("\xC6\x06", GO);
		rom[at++] = BUSY;
		here(skip);
	}
	jump_far_back(loop);
}

static unsigned get16(unsigned address)
{
	return ram[address] | (ram[address + 1] << 8);
}

static unsigned received(void)
{
	return get16(END) - DATA;
}

static bool in_order(unsigned count, int side)
{
	unsigned n;

	for (n = 0; n < count; n++)
		if (ram[DATA + n] != byte_of(n, side))
			return false;
	return true;
}

/* ---- the frontend ------------------------------------------------------------------ */

static struct retro_netpacket_callback net;
static unsigned net_offers, bus_requests;
static bool lockstep;
static uint64_t hash;

static uint64_t mix(uint64_t h, const void *data, size_t length)
{
	const unsigned char *p = data;

	while (length--)
		h = (h ^ *p++) * UINT64_C(1099511628211);
	return h;
}

static bool give_bus(struct retro_link_interface *bus);

static bool environment(unsigned cmd, void *data)
{
	switch (cmd) {
	case RETRO_ENVIRONMENT_SET_PIXEL_FORMAT:
		return *(const enum retro_pixel_format *)data == RETRO_PIXEL_FORMAT_RGB565;
	case RETRO_ENVIRONMENT_GET_LINK_INTERFACE:
		bus_requests++;
		return lockstep && give_bus(data);
	case 78: /* SET_NETPACKET_INTERFACE of RetroArch 1.22.2 */
		net_offers++;
		net = *(const struct retro_netpacket_callback *)data;
		return true;
	}
	return false;
}

static void video(const void *data, unsigned width, unsigned height, size_t pitch)
{
	unsigned y;

	for (y = 0; data && y < height; y++)
		hash = mix(hash, (const char *)data + y * pitch, width * 2);
}

static size_t audio(const int16_t *data, size_t count)
{
	hash = mix(hash, data, count * 4);
	return count;
}

static void poll(void) { }
static int16_t input(unsigned a, unsigned b, unsigned c, unsigned d) { (void)a, (void)b, (void)c, (void)d; return 0; }

static void load(void)
{
	struct retro_game_info info = { "test.ws", rom, sizeof(rom), NULL };

	if (!core->load_game(&info)) {
		puts("FAIL the cartridge does not load");
		exit(1);
	}
	ram = core->get_memory_data(RETRO_MEMORY_SYSTEM_RAM);
}

static void start(void)
{
	core->set_environment(environment);
	core->set_video_refresh(video);
	core->set_audio_sample_batch(audio);
	core->set_input_poll(poll);
	core->set_input_state(input);
	core->init();
	load();
}

static void stop(void)
{
	core->unload_game();
	core->deinit();
}

static void frames(int count)
{
	while (count--)
		core->run();
}

static unsigned char *save(size_t *size)
{
	unsigned char *state;

	*size = core->serialize_size();
	state = malloc(*size);
	check(core->serialize(state, *size), "a state is saved");
	return state;
}

/* ---- the other console, played by the test -------------------------------------------- */

enum { HELLO = 1, DATA_PACKET, ACK, GRANT, PING, PONG };

static unsigned char hello[76];		/* what the core said */
static unsigned hellos, bytes_out, last_byte, last_flags;
static uint32_t bytes_in;		/* index of the next byte to the core */
static uint32_t core_read;		/* how many it says it has taken */
static bool acknowledge = true;

static uint32_t get32(const unsigned char *p)
{
	return p[0] | (p[1] << 8) | (p[2] << 16) | ((uint32_t)p[3] << 24);
}

static void put32(unsigned char *p, uint32_t v)
{
	p[0] = v, p[1] = v >> 8, p[2] = v >> 16, p[3] = v >> 24;
}

static void from_core(int flags, const void *data, size_t length, uint16_t to)
{
	const unsigned char *p = data;

	(void)flags, (void)to;
	if (!p || length < 8)
		return;
	if (p[4] == HELLO && length == sizeof(hello)) {
		memcpy(hello, p, length);
		hellos++;
	} else if (p[4] == DATA_PACKET) {
		unsigned n = p[6] | (p[7] << 8);

		core_read = get32(p + 12);
		bytes_out += n;
		if (n) {
			last_byte = p[16 + (n - 1) * 10 + 8];
			last_flags = p[16 + (n - 1) * 10 + 9];
		}
	} else if (p[4] == ACK)
		core_read = get32(p + 8);
}

static void nothing(void) { }

static void to_core(const void *data, size_t length)
{
	net.receive(data, length, 1);
}

static void acknowledge_all(void)
{
	unsigned char p[12] = { 'L', 'S', 'L', '1', ACK };

	put32(p + 8, bytes_out);
	to_core(p, sizeof(p));
}

static void send_bytes(unsigned count, int side, int flags)
{
	static unsigned next;
	unsigned n;

	if (!bytes_in)
		next = 0;
	while (count) {
		unsigned char p[16 + 64 * 10] = { 'L', 'S', 'L', '1', DATA_PACKET };
		unsigned some = count < 64 ? count : 64;

		p[6] = some;
		put32(p + 8, bytes_in);
		put32(p + 12, acknowledge ? bytes_out : 0);
		for (n = 0; n < some; n++) {
			p[16 + n * 10 + 8] = byte_of(next++, side);
			p[16 + n * 10 + 9] = flags;
		}
		to_core(p, 16 + some * 10);
		bytes_in += some;
		count -= some;
	}
}

static void session(void)
{
	hellos = bytes_out = bytes_in = core_read = 0;
	acknowledge = true;
	net.start(0, from_core, nothing);
}

/* The cable comes up: the core speaks first and hears its own words */
static void join(void)
{
	check(net.connected(1), "the other console is taken");
	bytes_out = bytes_in = core_read = 0;
	frames(1);
	check(hellos != 0, "the core says hello");
	to_core(hello, sizeof(hello));
}

static void order(int what)
{
	ram[GO] = what;
	frames(1);
	check(ram[GO] == BUSY, "the program took order %d", what);
	frames(1);
}

/* The flags, the overrun and the port switched off are those of the port without a cable */
static void test_port(void)
{
	int speed;

	for (speed = 0; speed <= FAST; speed += FAST) {
		make_orders(speed);
		start();
		session();
		join();
		order(PORT_ON);
		check(ram[STATUS] == (ON | speed | 4), "ready to send, nothing received (%02x)", ram[STATUS]);
		send_bytes(1, 1, speed ? 1 : 0);
		frames(1);
		check(ram[STATUS] == (ON | speed | 5), "a byte is waiting (%02x)", ram[STATUS]);
		order(READ);
		check(ram[TAKEN] == byte_of(0, 1) && ram[STATUS] == (ON | speed | 4), "it is read, and the flag goes");
		send_bytes(3, 1, speed ? 1 : 0);
		frames(2);
		check(ram[STATUS] == (ON | speed | 7), "nobody reads: overrun (%02x)", ram[STATUS]);
		order(READ);
		check(ram[TAKEN] == byte_of(1, 1) && ram[STATUS] == (ON | speed | 6),
		      "the first byte was kept, the overrun stays (%02x)", ram[STATUS]);
		order(CLEAR_OVERRUN);
		check(ram[STATUS] == (ON | speed | 4), "until it is cleared");

		ram[TO_SEND] = 0xC3;
		order(WRITE);
		check(bytes_out == 1 && last_byte == 0xC3 && last_flags == (speed ? 1 : 0),
		      "a byte leaves with its baud rate (%u, %02x, %u)", bytes_out, last_byte, last_flags);
		check(ram[STATUS] == (ON | speed | 4), "and the port is ready again");

		order(PORT_OFF);
		send_bytes(100, 1, speed ? 1 : 0);
		frames(12);
		check(core_read == bytes_in, "with the port off the bytes still leave the queue (%u of %u)", core_read, bytes_in);
		order(PORT_ON);
		check(ram[STATUS] == (ON | speed | 4), "and the game never sees them (%02x)", ram[STATUS]);
		stop();
	}
}

/* Both directions keep to the baud rate, whatever the network brings at once */
static void test_pace(void)
{
	int speed;

	for (speed = 0; speed <= FAST; speed += FAST) {
		unsigned most = speed ? 51 : 13, least = speed ? 47 : 12, n, was, sent, bad_in = 0, bad_out = 0;

		make_stream(0, speed, 3000);
		start();
		session();
		join();
		ram[GO] = 1;
		send_bytes(1000, 1, speed ? 1 : 0);
		frames(2);
		for (n = 0; n < 15; n++) {
			was = received(), sent = get16(SENT);
			frames(1);
			acknowledge_all();
			bad_in += received() - was > most || received() - was < least;
			bad_out += get16(SENT) - sent > most || get16(SENT) - sent < least;
		}
		check(!bad_in, "received at %s baud (%u wrong frames)", speed ? "38400" : "9600", bad_in);
		check(!bad_out, "sent at %s baud (%u wrong frames)", speed ? "38400" : "9600", bad_out);
		check(in_order(received(), 1) && !get16(OVERRUNS), "in order, no overrun");
		check(bytes_out + 3 >= get16(SENT) && bytes_out <= get16(SENT), "every byte written went to the network");
		stop();
	}
}

/* The other console stops: the game waits a little for room, then goes on and loses bytes */
static void test_stopped(void)
{
	unsigned n, sent;

	make_stream(0, FAST, 4000);
	start();
	session();
	acknowledge = false;
	join();
	ram[GO] = 1;
	frames(60);
	sent = get16(SENT);
	check(sent >= 2 * LSL_QUEUE && sent <= 2 * LSL_QUEUE + 1 && bytes_out == LSL_QUEUE,
	      "two queues of bytes, then the port is busy (%u, %u out)", sent, bytes_out);
	for (n = 0; n < 90 && get16(SENT) == sent; n++)
		frames(1);
	check(n > 40 && n < 80, "for up to a second (%u frames)", n);
	frames(60);
	check(get16(SENT) == 4000, "then the game goes on at full speed (%u)", get16(SENT));
	stop();

	/* room comes back in time: nothing is lost */
	start();
	session();
	acknowledge = false;
	join();
	ram[GO] = 1;
	frames(70);
	for (n = 0; n < 100; n++) {
		acknowledge_all();
		frames(1);
	}
	check(bytes_out == 4000, "a shorter stop loses nothing (%u)", bytes_out);
	stop();
}

/* ---- the session and the frontend ---- */

static bool wanted(const char *folder)
{
	char path[600];

	snprintf(path, sizeof(path), "%s/lume/link-want", folder);
	return !access(path, F_OK);
}

static void test_want(const char *folder)
{
	char path[600];

	snprintf(path, sizeof(path), "%s/lume/link-want", folder);	/* of a run that was killed */
	unlink(path);
	net_offers = bus_requests = 0;
	make_orders(0);
	start();
	check(net_offers == 1 && bus_requests == 1, "one netpacket interface, and the link bus asked once (%u, %u)",
	      net_offers, bus_requests);
	order(PORT_OFF);
	check(!wanted(folder), "a port that is off wants no cable");
	order(PORT_ON);
	check(wanted(folder), "a game that polls its port wants the cable");
	ram[GO] = REST;
	frames(LSL_WANT_OFF_FRAMES - 5);
	check(wanted(folder), "it stays for a while");
	frames(10);
	check(!wanted(folder), "a port left on and not used does not count");
	ram[GO] = BUSY;
	frames(2);
	check(wanted(folder), "used again");
	core->unload_game();
	check(!wanted(folder), "closing the game takes it back");
	core->deinit();

	make_interrupts(0, 0, 10);
	start();
	frames(300);
	check(wanted(folder), "a game that waits for the interrupt of the port wants the cable");
	stop();
}

static void test_states(void)
{
	size_t size, other_size;
	unsigned char *alone, *linked, *old;

	make_stream(0, FAST, 3000);
	start();
	ram[GO] = 1;
	frames(5);
	alone = save(&size);
	session();
	check(!core->unserialize(alone, size), "no state is loaded while a session waits");
	join();
	send_bytes(200, 1, 1);
	frames(2);
	check(!core->unserialize(alone, size), "nor with the cable up");
	linked = save(&other_size);
	check(other_size == size, "the size of a state does not change");
	net.disconnected(1);
	check(!core->unserialize(alone, size), "nor after the other console left");
	net.stop();
	check(core->unserialize(alone, size), "after the session it loads");
	frames(20);
	check(received() == 0, "and no byte of the session comes into it (%u)", received());
	check(core->unserialize(linked, size), "a state of the session loads without it");
	ram[SENT] = ram[SENT + 1] = 0;
	frames(2);
	check(get16(SENT) != 0, "and the port is not stuck");
	stop();

	core = &before;
	start();
	ram[GO] = 1;
	frames(5);
	old = save(&other_size);
	check(other_size == size && !memcmp(old, alone, size), "the core without the patch saves the same state");
	check(core->unserialize(linked, size), "and loads one of a session");
	frames(5);
	stop();
	core = &lume;
	start();
	check(core->unserialize(old, size), "a state from before the patch loads");
	frames(5);
	check(get16(SENT) > 0, "and runs");
	stop();
	free(alone), free(linked), free(old);
}

static void test_reset(void)
{
	make_stream(0, 0, 2000);
	start();
	session();
	join();
	send_bytes(200, 1, 0);
	frames(3);
	core->reset();
	frames(3);
	check(received() == 0, "a reset forgets the bytes that waited (%u)", received());
	check(core_read == bytes_in, "and says they are gone");
	bytes_in = 0;	/* the test counts bytes from here on, the wire does not */
	{
		unsigned char p[26] = { 'L', 'S', 'L', '1', DATA_PACKET, 0, 1 };

		put32(p + 8, 200);
		p[24] = 0x77;
		to_core(p, sizeof(p));
	}
	frames(2);
	check(received() == 1 && ram[DATA] == 0x77, "and the cable still works");
	stop();
}

static void test_refused(void)
{
	unsigned sent;

	make_stream(0, 0, 4000);
	start();
	session();
	check(net.connected(1), "the other console is taken");
	frames(1);
	hello[8 + 32 + 1] ^= 1;	/* the version of its core */
	to_core(hello, sizeof(hello));
	ram[GO] = 1;
	bytes_in = 0;
	send_bytes(50, 1, 0);
	frames(20);
	check(received() == 0 && bytes_out == 0, "another version: no byte passes (%u, %u)", received(), bytes_out);
	sent = get16(SENT);
	frames(1);
	check(get16(SENT) - sent > 100, "and the port is as without a cable (%u bytes a frame)", get16(SENT) - sent);
	stop();
}

/* One cartridge needs values in its SRAM before a link battle: they come with the cable */
static void test_sram_seed(void)
{
	static const unsigned char seed[4] = { 0xB0, 0x09, 0xC0, 0x0A };
	unsigned char *sram, none[4] = { 0 };

	make_orders(0);
	rom[ROM_SIZE - 10] = 0x01;
	rom[ROM_SIZE - 8] = 0x29;
	rom[ROM_SIZE - 5] = 0x01;
	rom[ROM_SIZE - 2] = 0x2E;
	rom[ROM_SIZE - 1] = 0xFD;
	start();
	sram = core->get_memory_data(RETRO_MEMORY_SAVE_RAM);
	frames(3);
	session();
	frames(3);
	check(!memcmp(sram + 0x3C, none, 4), "the SRAM is left alone without a cable");
	join();
	frames(1);
	check(!memcmp(sram + 0x3C, seed, 4), "the cable brings the battle pointers");
	memset(sram + 0x3C, 0, 4);
	frames(3);
	check(!memcmp(sram + 0x3C, none, 4), "once in a connection");
	sram[0x3E] = 0x12;
	net.disconnected(1);
	join();
	frames(1);
	check(sram[0x3C] == 0 && sram[0x3E] == 0x12, "those of a used save are kept");
	stop();
	rom[ROM_SIZE - 1] = 0;
	start();
	session();
	join();
	frames(1);
	sram = core->get_memory_data(RETRO_MEMORY_SAVE_RAM);
	check(!memcmp(sram + 0x3C, none, 4), "another cartridge is left alone");
	stop();
}

/* Broken and too many packets: nothing outside the queue changes, and the game goes on */
static void test_garbage(void)
{
	static unsigned char packet[4096];
	unsigned round, n, vblanks;
	uint32_t seed = 7;

	make_handshake(0, FAST, 4);
	start();
	session();
	join();
	ram[GO] = 1;
	for (round = 0; round < 60000; round++) {
		unsigned length;

#define RANDOM() (seed = seed * 1103515245u + 12345u, seed >> 16)
		length = RANDOM() % 700;
		for (n = 0; n < length; n++)
			packet[n] = RANDOM();
		if (round % 4) {
			memcpy(packet, "LSL1", 4);
			packet[4] = RANDOM() % 8;
			packet[5] = 0;
			if (packet[4] == HELLO && round % 8 == 1) {
				memcpy(packet, hello, sizeof(hello));
				length = sizeof(hello);
			} else if (packet[4] == DATA_PACKET && round % 8 < 6) {
				packet[6] = RANDOM() % 65;	/* well formed, numbers at random */
				packet[7] = 0;
				length = 16 + packet[6] * 10;
			} else if (packet[4] == GRANT)
				length = 16;
			else if (packet[4] != DATA_PACKET)
				length = 12;
		}
		net.receive(packet, length, RANDOM() % 16 ? 1 : 2);
		if (round % 20 == 0)
			frames(1);
	}
	vblanks = get16(VBLANKS);
	frames(10);
	check(get16(VBLANKS) - vblanks == 10, "the game runs after 60000 packets, most of them broken");
	net.disconnected(1);
	core->reset();
	make_stream(0, FAST, 100);
	core->unload_game();
	load();
	session();
	join();
	send_bytes(100, 1, 1);
	frames(5);
	check(received() == 100 && in_order(100, 1), "and the next session is whole");
	stop();
}

/* ---- no session: the same as before the patch ------------------------------------------- */

#define ALONE_FRAMES 400

static void test_alone(void)
{
	static uint64_t seen[2][ALONE_FRAMES];
	int program, which, n, wrong;
	time_t second = 0;

	for (program = 0; program < 5; program++) {
		for (which = 0; which < 2; which++) {
			size_t size;
			unsigned char *state;

			if (!which)
				second = time(NULL);
			core = which ? &lume : &before;
			switch (program) {
			case 0: make_stream(0, 0, 3000); break;
			case 1: make_stream(0, FAST, 3000); break;
			case 2: make_interrupts(0, FAST, 3000); break;
			case 3: make_handshake(0, 0, 8); break;
			case 4: make_orders(0); break;
			}
			start();
			size = core->serialize_size();
			state = malloc(size);
			hash = UINT64_C(14695981039346656037);
			for (n = 0; n < ALONE_FRAMES; n++) {
				ram[GO] = program < 4 ? n > 5 : n % 7;
				core->run();
				core->serialize(state, size);
				hash = mix(hash, state, size);
				seen[which][n] = hash;
			}
			free(state);
			stop();
		}
		if (time(NULL) != second) {	/* the clock of the cartridge is in the state */
			program--;
			continue;
		}
		for (n = wrong = 0; n < ALONE_FRAMES; n++)
			wrong += seen[0][n] != seen[1][n];
		check(!wrong, "program %d alone: picture, sound and state as without the patch (%d of %d frames differ)",
		      program, wrong, ALONE_FRAMES);
	}
	core = &lume;
}

static void test_cost(void)
{
	double best[2] = { 1e9, 1e9 };
	int turn, which;

	make_stream(0, FAST, 3000);
	for (turn = 0; turn < 12; turn++) {
		uint64_t begin_ns;
		double us;

		which = turn & 1;
		core = which ? &lume : &before;
		start();
		frames(20);
		begin_ns = now_ns(CLOCK_PROCESS_CPUTIME_ID);
		frames(1500);
		us = (now_ns(CLOCK_PROCESS_CPUTIME_ID) - begin_ns) / 1500e3;
		if (us < best[which])
			best[which] = us;
		stop();
	}
	core = &lume;
	printf("cost alone: %.1f us a frame, %.1f without the patch (%+.1f%%)\n", best[1], best[0],
	       (best[1] / best[0] - 1) * 100);
	check(best[1] < best[0] * 1.05, "no session, no cost");
}

/* ---- two consoles ------------------------------------------------------------------------- */

struct head { uint32_t length, pad; uint64_t sent_ns; };

static struct {
	int fd;
	bool host, closed;
	unsigned delay_us;
	unsigned work_us;		/* what the emulation of a frame takes, spread over its looks at the network */
	unsigned char in[1 << 18];
	size_t have;
	uint64_t next_ns;		/* when the next frame starts */
	uint64_t slowest_ns, spent_ns;
	unsigned count;
	bool other_version;
	bool up;			/* the other console said hello: so did or will this one, before any byte */
} wire;

static void wire_close(void)
{
	if (wire.fd < 0)
		return;
	close(wire.fd);
	wire.fd = -1;
	wire.closed = true;
	if (wire.host)
		net.disconnected(1);
	else
		net.stop();
}

static void wire_send(int flags, const void *data, size_t length, uint16_t to)
{
	unsigned char packet[2048];
	struct head head = { (uint32_t)length, 0, now_ns(CLOCK_MONOTONIC) };

	(void)flags, (void)to;
	if (!data || !length || wire.fd < 0)
		return;
	memcpy(packet, &head, sizeof(head));
	memcpy(packet + sizeof(head), data, length);
	if (wire.other_version && packet[sizeof(head) + 4] == HELLO)
		packet[sizeof(head) + 8 + 32] ^= 1;
	if (send(wire.fd, packet, sizeof(head) + length, MSG_NOSIGNAL) != (ssize_t)(sizeof(head) + length))
		wire_close();
}

static void wire_receive(void)
{
	bool end = false;

	while (wire.fd >= 0 && wire.have < sizeof(wire.in)) {
		ssize_t n = recv(wire.fd, wire.in + wire.have, sizeof(wire.in) - wire.have, MSG_DONTWAIT);

		if (n > 0) {
			wire.have += n;
			continue;
		}
		end = !n || (errno != EAGAIN && errno != EINTR);
		break;
	}
	while (wire.fd >= 0 && wire.have >= sizeof(struct head)) {
		struct head head;
		unsigned char packet[2048];

		memcpy(&head, wire.in, sizeof(head));
		if (wire.have < sizeof(head) + head.length
		    || now_ns(CLOCK_MONOTONIC) < head.sent_ns + wire.delay_us * 1000ull)
			break;
		memcpy(packet, wire.in + sizeof(head), head.length);
		wire.have -= sizeof(head) + head.length;
		memmove(wire.in, wire.in + sizeof(head) + head.length, wire.have);
		if (wire.other_version && packet[4] == HELLO)
			packet[8 + 32] ^= 1;
		wire.up = wire.up || packet[4] == HELLO;
		net.receive(packet, head.length, wire.host ? 1 : 0);
	}
	if (end && wire.have < sizeof(struct head))
		wire_close();
}

/* The look at the network in the middle of a frame */
static void wire_poll(void)
{
	if (wire.work_us && !lockstep)
		usleep(wire.work_us / LOOKS);
	wire_receive();
}

/* A frame at the speed of the console: a late one is not made up for, as with vsync */
static void live_frame(void)
{
	struct timespec until;
	uint64_t now = now_ns(CLOCK_MONOTONIC), end;

	if (now < wire.next_ns) {
		until.tv_sec = wire.next_ns / 1000000000;
		until.tv_nsec = wire.next_ns % 1000000000;
		clock_nanosleep(CLOCK_MONOTONIC, TIMER_ABSTIME, &until, NULL);
		now = wire.next_ns;
	} else
		now = now_ns(CLOCK_MONOTONIC);
	wire_receive();
	core->run();
	if (lockstep)
		lsl_frame(false);
	end = now_ns(CLOCK_MONOTONIC);
	if (end - now > wire.slowest_ns)
		wire.slowest_ns = end - now;
	wire.spent_ns += end - now > FRAME_NS ? end - now : FRAME_NS;
	wire.count++;
	wire.next_ns = now + FRAME_NS;
}

/* The link bus of the upstream core, over the same bytes: its lockstep, unchanged */
static struct { uint64_t zero, granted; unsigned generation; bool up, fresh; } bus;

static retro_link_port_t *bus_attach(unsigned port, const char *protocol, uint64_t clock)
{
	(void)port, (void)protocol, (void)clock;
	return (retro_link_port_t *)&bus;
}
static void bus_detach(retro_link_port_t *port) { (void)port; }
static int bus_peers(retro_link_port_t *port, unsigned *count)
{
	(void)port;
	bus.up = lsl_status() == LSL_UP;
	if (bus.up && bus.generation != lsl_generation()) {
		bus.generation = lsl_generation();
		bus.fresh = true;
	}
	*count = bus.up ? 2 : 0;
	return bus.up ? !wire.host : -1;
}
static bool bus_send(retro_link_port_t *port, uint64_t tick, unsigned to, const void *data, size_t length)
{
	(void)port, (void)to, (void)length;
	return lsl_write(tick - bus.zero, *(const uint8_t *)data, 0);
}
static const void *bus_peek(retro_link_port_t *port, uint64_t *tick, unsigned *from, size_t *length)
{
	static struct lsl_byte b;

	(void)port;
	if (!lsl_peek(&b) || b.tick + bus.zero >= bus.granted)
		return NULL;
	if (tick)
		*tick = b.tick + bus.zero;
	if (from)
		*from = 1;
	if (length)
		*length = 1;
	return &b.value;
}
static bool bus_receive(retro_link_port_t *port, uint64_t *tick, unsigned *from, void *data, size_t *length)
{
	(void)port, (void)tick, (void)from, (void)data, (void)length;
	return lsl_read(NULL);
}
static uint64_t bus_advance(retro_link_port_t *port, uint64_t local, uint64_t promise, uint64_t request, uint32_t *wake)
{
	(void)port, (void)wake;
	if (!bus.up)
		return RETRO_LINK_UNBOUNDED;
	if (bus.fresh) {
		bus.fresh = false;
		bus.zero = local;
	}
	lsl_grant(promise - bus.zero);
	lsl_wait_grant(request - bus.zero, LSL_WAIT_MAX_US);
	return bus.granted = request;
}
static void bus_advance_multi(struct retro_link_wait *const *waits, unsigned count) { (void)waits, (void)count; }

static bool give_bus(struct retro_link_interface *link)
{
	link->attach = bus_attach;
	link->detach = bus_detach;
	link->peers = bus_peers;
	link->send_msg = bus_send;
	link->recv_msg = bus_receive;
	link->advance = bus_advance;
	link->advance_multi = bus_advance_multi;
	link->peek = bus_peek;
	return true;
}

/* What a console does in a test: 0 the host, 1 the client. It begins with live_start(). */
typedef void (*part_t)(int side);

static void live_start(void)
{
	static const struct lsl_config config = { "bus", "bus/1", "1" };

	start();
	if (lockstep)
		lsl_init(environment, &config);
	net.start(wire.host ? 0 : 1, wire_send, wire_poll);
	if (wire.host)
		check(net.connected(1), "the client joins");
	wire.next_ns = now_ns(CLOCK_MONOTONIC);
	/* bytes written before the cable is up are lost, as they should */
	while (!wire.up && wire.count < 400)
		live_frame();
	check(wire.up, "the two consoles meet");
	wire.slowest_ns = wire.spent_ns = 0;
	wire.count = 0;
}

/* Returns the exit status of the client */
static int two_consoles(unsigned delay_us, bool other_version, part_t part)
{
	int ends[2], status = 0;
	pid_t client;

	if (socketpair(AF_UNIX, SOCK_STREAM, 0, ends)) {
		perror("socketpair");
		exit(2);
	}
	fflush(NULL);
	client = fork();
	wire.host = client != 0;
	wire.fd = ends[client ? 0 : 1];
	close(ends[client ? 1 : 0]);
	wire.delay_us = delay_us;
	wire.other_version = other_version && !client;
	wire.have = wire.count = 0;
	wire.closed = wire.up = false;
	wire.slowest_ns = wire.spent_ns = 0;
	if (!client) {
		who = "client";
		failures = 0;
		usleep(CLIENT_LATE_US);		/* the frames of the two do not start together */
	}
	part(!client);
	if (!client) {
		stop();
		fflush(NULL);
		_exit(failures != 0);
	}
	while (!wire.closed && wire.count < 4000)
		live_frame();
	waitpid(client, &status, 0);
	stop();
	return status;
}

static struct { int speed; bool interrupts; unsigned count; int pause_ms; bool quiet; } stream;

static void stream_part(int side)
{
	unsigned n, limit = stream.quiet ? 200 : 1200;

	if (stream.interrupts)
		make_interrupts(side, stream.speed, stream.count);
	else
		make_stream(side, stream.speed, stream.count);
	live_start();
	ram[GO] = 1;
	for (n = 0; n < limit && (received() < stream.count || get16(SENT) < stream.count); n++) {
		if (side && stream.pause_ms && n == 15)
			usleep(stream.pause_ms * 1000);
		live_frame();
	}
	if (!stream.quiet)
		check(received() == stream.count && in_order(stream.count, !side) && get16(SENT) == stream.count
		      && !get16(OVERRUNS), "%s baud, %s, %u us each way: %u of %u bytes in order, %u overruns, %u frames",
		      stream.speed ? "38400" : "9600", stream.interrupts ? "by interrupt" : "by polling",
		      wire.delay_us, received(), stream.count, get16(OVERRUNS), wire.count);
	else if (!side)
		printf("  %-8s %5s baud, %2u ms each way: %4u of %u bytes%s in %3u frames, %5.1f frames/s, slowest frame %.0f ms\n",
		       lockstep ? "lockstep" : "free", stream.speed ? "38400" : "9600", wire.delay_us / 1000,
		       received(), stream.count, in_order(received(), 1) ? "" : " (WRONG)", wire.count,
		       wire.count * 1e9 / wire.spent_ns, wire.slowest_ns / 1e6);
	if (!stream.quiet && !(side && stream.pause_ms))
		check(wire.slowest_ns < 100000000, "no frame waited (slowest %u us)", (unsigned)(wire.slowest_ns / 1000));
	for (n = 0; side && n < 30; n++)
		live_frame();
}

static struct { int speed; unsigned timeout, frames; bool quiet; } shake;

static void handshake_part(int side)
{
	unsigned n;

	make_handshake(side, shake.speed, shake.timeout);
	live_start();
	ram[GO] = !side;
	for (n = 0; n < shake.frames && !wire.closed; n++)
		live_frame();
	if (side) {
		for (n = 0; n < 12; n++)	/* the last answers */
			live_frame();
		return;
	}
	if (shake.quiet)
		printf("  %-8s %5s baud, %2u ms each way: %4u answers in %u frames, longest wait %u frames, "
		       "%u timeouts, %u wrong, %5.1f frames/s\n", lockstep ? "lockstep" : "free",
		       shake.speed ? "38400" : "9600", wire.delay_us / 1000, get16(DONE), shake.frames, get16(LONGEST),
		       get16(TIMEOUTS), get16(WRONG), wire.count * 1e9 / wire.spent_ns);
	else {
		check(!get16(TIMEOUTS) && !get16(WRONG) && get16(DONE) > shake.frames / shake.timeout,
		      "handshake, %s baud, %u us each way: %u answers, %u timeouts, %u wrong, longest wait %u frames",
		      shake.speed ? "38400" : "9600", wire.delay_us, get16(DONE), get16(TIMEOUTS), get16(WRONG),
		      get16(LONGEST));
	}
	ram[GO] = 0;
}

static void drop_part(int side)
{
	unsigned n, sent, vblanks;

	if (side)
		make_stream(side, FAST, 4000);
	else
		make_handshake(side, FAST, 4);
	live_start();
	ram[GO] = 1;
	for (n = 0; n < 20; n++)
		live_frame();
	if (side)
		raise(SIGKILL);
	while (!wire.closed && wire.count < 200)
		live_frame();
	check(wire.closed, "the host sees the client go");
	sent = get16(TIMEOUTS);
	vblanks = get16(VBLANKS);
	wire.slowest_ns = 0;
	for (n = 0; n < 40; n++)
		live_frame();
	check(get16(VBLANKS) - vblanks == 40 && get16(TIMEOUTS) - sent >= 9,
	      "the game goes on and its own timeout runs (%u)", get16(TIMEOUTS) - sent);
	check(wire.slowest_ns < 50000000, "no frame waits for who left (slowest %u us)", (unsigned)(wire.slowest_ns / 1000));
}

static void refused_part(int side)
{
	unsigned n;

	make_stream(side, 0, 100);
	live_start();
	ram[GO] = 1;
	for (n = 0; n < 40; n++)
		live_frame();
	check(!received() && get16(SENT) == 100, "refused: nothing received, the game runs (%u, %u)", received(), get16(SENT));
}

static void test_two_consoles(void)
{
	static const unsigned delays[3] = { 0, 2000, 10000 };
	unsigned d;
	int speed, status;

	for (speed = 0; speed <= FAST; speed += FAST)
		for (d = 0; d < 3; d++) {
			stream.speed = speed;
			stream.count = speed ? 2500 : 700;
			stream.interrupts = false;
			check(!two_consoles(delays[d], false, stream_part), "the client passed, %u us", delays[d]);
			stream.interrupts = true;
			check(!two_consoles(delays[d], false, stream_part), "the client passed by interrupt, %u us", delays[d]);
			shake.speed = speed;
			shake.timeout = 8;
			shake.frames = 100;
			check(!two_consoles(delays[d], false, handshake_part), "the client answered, %u us", delays[d]);
		}
	stream.interrupts = false;
	stream.pause_ms = 700;
	stream.speed = 0;
	stream.count = 700;
	check(!two_consoles(2000, false, stream_part), "9600 baud: the client passed after a pause");
	stream.speed = FAST;
	stream.count = 4000;
	check(!two_consoles(2000, false, stream_part), "38400 baud: the client passed after a pause");
	stream.pause_ms = 0;
	status = two_consoles(2000, false, drop_part);
	check(WIFSIGNALED(status), "the client was killed in the middle");
	check(!two_consoles(0, true, refused_part), "the client refused too");
}

/* ---- the two modes of D6 ---------------------------------------------------------------------- */

static void measure(void)
{
	static const unsigned delays[4] = { 0, 1000, 2000, 10000 };
	unsigned d;
	int mode, speed;

	stream.quiet = shake.quiet = true;
	wire.work_us = 5000;
	for (mode = 0; mode < 2; mode++) {
		lockstep = mode;
		core = mode ? &before : &lume;
		for (speed = 0; speed <= FAST; speed += FAST)
			for (d = 0; d < 4; d++) {
				stream.speed = shake.speed = speed;
				stream.count = speed ? 2500 : 700;
				two_consoles(delays[d], false, stream_part);
				shake.timeout = 30;
				shake.frames = 150;
				two_consoles(delays[d], false, handshake_part);
			}
	}
}

int main(int argc, char **argv)
{
	/* a hang is a failure */
	alarm(argc == 4 && !strcmp(argv[1], "--measure") ? 600 : 240);
	setvbuf(stdout, NULL, _IOLBF, 0);
	if (argc == 4 && !strcmp(argv[1], "--measure")) {
		open_core(&lume, argv[2]);
		open_core(&before, argv[3]);
		measure();
		return 0;
	}
	if (argc == 4 && !strcmp(argv[1], "--fuzz")) {
		open_core(&lume, argv[2]);
		setenv("XDG_RUNTIME_DIR", argv[3], 1);
		test_garbage();
		test_port();
		test_stopped();
		printf("link, untimed part: %d checks, %d failure(s)\n", checks, failures);
		return failures != 0;
	}
	if (argc != 4) {
		fprintf(stderr, "usage: link_test <core> <core without this patch> <scratch folder>\n");
		return 2;
	}
	open_core(&lume, argv[1]);
	open_core(&before, argv[2]);
	setenv("XDG_RUNTIME_DIR", argv[3], 1);
	test_want(argv[3]);
	test_port();
	test_pace();
	test_stopped();
	test_states();
	test_reset();
	test_refused();
	test_sram_seed();
	test_garbage();
	test_alone();
	test_cost();
	test_two_consoles();
	printf("link: %d checks here, %d failure(s)\n", checks, failures);
	return failures != 0;
}
