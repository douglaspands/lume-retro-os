/* neogeo-pocket-core 5.2: two blueMSX cores in lockstep over a fake netpacket.
 *
 * The games, the BIOS files and the frontend are the ones of equal_test.c, included below: nothing
 * proprietary. Each console is a process with its own folders; a socket pair with a delay stands in
 * for RetroArch's netpacket. The binary is linked with the objects of the core, so an ARM one is
 * static and runs beside any other under qemu-user.
 *
 *   link_test files <system dir> <work dir> <case>
 *   link_test alone <case> <system dir> <work dir> <frames> <player>     play, close, leave the saves
 *   link_test pair <seconds> <peer 1...> -- <peer 2...>                  two commands, joined
 *   link_test peer <case> <system dir> <work dir> <frames> <player> <trace> [option]...
 *   link_test pack <case> <system dir> <work dir> <rounds>               damaged machines
 *
 * options of a peer: -join <frame>, -delay <ms>, -jitter <ms>, -hz <rate>, -set <option>=<value>,
 *   -damage bad (extra packets that are never valid) or any (also valid ones with other contents),
 *   -version <n> (of the messages it sends), -locked <n> (ends after n frames in lockstep),
 *   -keys <button>=<key>;... (the key map of this console for the game, 0011-lume-key-map.patch),
 *   -at <frame>:<action>, with the frame counted in calls of retro_run and one of the actions
 *   reset, save, load, disk1, eject, stop, die, pause=<ms>, poke (one byte of the RAM changes),
 *   osk (types with the on-screen keyboard), set <option>=<value>, keys <button>=<key>;...
 *
 * The trace has one line per frame played in lockstep: sync, frame, picture, sound, machine (every
 * 10 frames, else 0). tests/bluemsx/link_test.py runs the cases and compares the traces. */
#define _GNU_SOURCE
#define main equal_test_main
#define poll poll_nothing		/* its input_poll callback, not the system call */
#include "equal_test.c"
#undef main
#undef poll

#include <errno.h>
#include <fcntl.h>
#include <poll.h>
#include <signal.h>
#include <sys/socket.h>
#include <sys/stat.h>
#include <sys/wait.h>
#include <time.h>
#include <unistd.h>

/* of the core, for the pack test and for what the save state does not have */
uint8_t *lume_core_pack(size_t *size);
bool lume_core_unpack(const uint8_t *data, size_t size);
int sramTracked(int index, unsigned char **sram);
extern int eventMap[256];		/* what the machine reads: the keys and both controllers */

/* two more: a list of disks, and a cartridge with a save memory that the save state does not have */
static const struct test_case link_cases[] = {
	{ "msx-disks", "MSX", "game.m3u", "Auto", true },
	{ "msx2-sram", "MSX2", "msx2.rom", "ASCII8SRAM", false },
};

static int player;			/* 0 host, 1 guest */
static uint32_t run_number, played;	/* calls of retro_run; frames emulated */
static bool emulated;

static uint64_t now_us(void)
{
	struct timespec ts;

	clock_gettime(CLOCK_MONOTONIC, &ts);
	return (uint64_t)ts.tv_sec * 1000000 + ts.tv_nsec / 1000;
}

static uint32_t random_state = 1;
static uint32_t random_number(void)
{
	random_state ^= random_state << 13;
	random_state ^= random_state >> 17;
	random_state ^= random_state << 5;
	return random_state;
}

/* ---- the transport: [length][kind][release time][data] ------------------------------- */

#define CHANNEL 3			/* the descriptor that `pair` leaves open */
enum { DATA, CONNECT, DISCONNECT };
struct packet_head { uint32_t length, kind; uint64_t release; };

static struct retro_netpacket_callback net;
static bool started, peer_there, gone;
static uint32_t delay_us, jitter_us;
static uint64_t last_release;
static const char *damage;
static int version = -1;
static unsigned char arrived[1 << 22];
static size_t arrived_size;

/* what the packets tell about the match */
static uint32_t sent_epoch, sent_frame, frame_delay = 2;
static uint32_t traced_epoch, traced_frame = ~0u;
static unsigned long bytes_sent, packets_sent, biggest;

static void write_all(const void *data, size_t size)
{
	const char *p = data;

	while (size) {
		ssize_t n = write(CHANNEL, p, size);

		if (n > 0) {
			p += n;
			size -= n;
		} else if (n < 0 && (errno == EAGAIN || errno == EINTR)) {
			struct pollfd wait = { CHANNEL, POLLOUT, 0 };

			poll(&wait, 1, 100);
		} else
			return;		/* the other process ended */
	}
}

static void send_kind(uint32_t kind, const void *data, size_t size)
{
	struct packet_head head = { size, kind, now_us() + delay_us + (jitter_us ? random_number() % jitter_us : 0) };

	if (head.release < last_release)
		head.release = last_release;
	last_release = head.release;
	write_all(&head, sizeof(head));
	write_all(data, size);
}

static void net_send(int flags, const void *data, size_t size, uint16_t to)
{
	const unsigned char *p = data;

	(void)flags;
	(void)to;
	if (!p || !size)
		return;
	if (size > 65535)
		die("a packet larger than the netpacket allows");
	if (size >= 16 && p[4] == 3)
		frame_delay = p[12 + 40];
	if (size >= 16 && p[4] == 5) {
		sent_epoch = word(p + 8);
		sent_frame = word(p + 12);
	}
	bytes_sent += size;
	packets_sent++;
	if (size > biggest)
		biggest = size;
	if (version >= 0) {
		unsigned char *copy = malloc(size);

		memcpy(copy, data, size);
		copy[5] = version;
		send_kind(DATA, copy, size);
		free(copy);
	} else
		send_kind(DATA, data, size);
}

/* packets that nobody sent, or that a broken console sends */
static void deliver_damaged(const unsigned char *data, size_t size)
{
	static unsigned char copy[70000];
	bool any = !strcmp(damage, "any");
	size_t cut = random_number() % (size + 1);
	uint16_t from = player ? 0 : 1;
	unsigned n;

	/* from its own allocation, so the sanitizer sees a read past the end */
	unsigned char *exact = malloc(cut ? cut : 1);

	memcpy(exact, data, cut);
	if (cut != size && (data[4] != 4 || cut <= 16))	/* a shorter piece of the machine is valid too */
		net.receive(exact, cut, from);
	free(exact);
	net.receive(NULL, 0, from);
	memcpy(copy, data, size);
	if (size < sizeof(copy) - 40) {
		memset(copy + size, random_number(), 40);
		if (copy[4] != 4)			/* and a longer one */
			net.receive(copy, size + 1 + random_number() % 39, from);
	}
	copy[random_number() % 4] ^= 1 + random_number() % 255;		/* not ours */
	net.receive(copy, size, from);
	memcpy(copy, data, size);
	copy[4] = 8 + random_number() % 248;				/* no such message */
	net.receive(copy, size, from);
	copy[4] = data[4];
	if (size > 16 && (data[4] == 5 || data[4] == 6)) {		/* frames far away */
		unsigned far = 1000000 + random_number() % 0x7FFFFFFF;

		memcpy(copy + 12, &far, 4);
		net.receive(copy, size, from);
	}
	if (any && random_number() % 8 == 0) {
		memcpy(copy, data, size);
		for (n = 0; n < 1 + random_number() % 4; n++)
			copy[4 + random_number() % (size - 4)] = random_number();
		net.receive(copy, size, from);
	}
}

static void net_receive(void)
{
	size_t at = 0;

	while (!gone) {
		ssize_t n = read(CHANNEL, arrived + arrived_size, sizeof(arrived) - arrived_size);

		if (n == 0 && started) {		/* the other process ended: RetroArch sees it too */
			gone = true;
			if (player)
				net.stop();
			else
				net.disconnected(1);
		}
		if (n <= 0)
			break;
		arrived_size += n;
	}
	while (arrived_size - at >= sizeof(struct packet_head)) {
		struct packet_head head;

		memcpy(&head, arrived + at, sizeof(head));
		if (arrived_size - at < sizeof(head) + head.length || head.release > now_us())
			break;
		at += sizeof(head);
		if (head.kind == CONNECT)
			peer_there = !started || net.connected(1);
		else if (head.kind == DISCONNECT && started) {
			if (player)
				net.stop();
			else
				net.disconnected(1);
		} else if (started && head.kind == DATA) {
			if (damage)
				deliver_damaged(arrived + at, head.length);
			if (head.length >= 12 && arrived[at + 4] == 3)
				frame_delay = arrived[at + 12 + 40];
			net.receive(arrived + at, head.length, player ? 0 : 1);
		}
		at += head.length;
	}
	memmove(arrived, arrived + at, arrived_size - at);
	arrived_size -= at;
}

/* ---- the frontend: the one of equal_test.c, with one gamepad and the netpacket ---------- */

static struct { char key[64], value[64]; } chosen[16];
static int chosen_count;
static bool options_changed;
static struct retro_disk_control_ext_callback disks;

static void choose(const char *assignment)
{
	const char *equal = strchr(assignment, '=');

	if (!equal || chosen_count == 16)
		die("bad -set");
	snprintf(chosen[chosen_count].key, 64, "%.*s", (int)(equal - assignment), assignment);
	snprintf(chosen[chosen_count++].value, 64, "%s", equal + 1);
	options_changed = true;
}

static bool link_environment(unsigned cmd, void *data)
{
	int n;

	if (cmd == RETRO_ENVIRONMENT_SET_NETPACKET_INTERFACE) {
		net = *(const struct retro_netpacket_callback *)data;
		return true;
	}
	if (cmd == RETRO_ENVIRONMENT_GET_DISK_CONTROL_INTERFACE_VERSION) {
		*(unsigned *)data = 1;
		return true;
	}
	if (cmd == RETRO_ENVIRONMENT_SET_DISK_CONTROL_EXT_INTERFACE) {
		disks = *(const struct retro_disk_control_ext_callback *)data;
		return true;
	}
	if (cmd == RETRO_ENVIRONMENT_GET_VARIABLE_UPDATE) {
		*(bool *)data = options_changed;
		options_changed = false;
		return true;
	}
	if (cmd == RETRO_ENVIRONMENT_GET_VARIABLE)
		for (n = chosen_count - 1; n >= 0; n--)
			if (!strcmp(chosen[n].key, ((struct retro_variable *)data)->key)) {
				((struct retro_variable *)data)->value = chosen[n].value;
				return true;
			}
	return environment(cmd, data);
}

/* the user's key map of the game: the code is CRC-32 and size (test->game is never a list here) */
static void key_map(const char *map)
{
	static unsigned char block[1 << 20];
	char path[600], part[640], *p;
	uint32_t crc = ~0u;
	size_t size, n;
	int k;
	FILE *f;

	snprintf(path, sizeof(path), "%s/%s", work_dir, test->game);
	f = fopen(path, "rb");
	size = f ? fread(block, 1, sizeof(block), f) : 0;
	if (!size)
		die(path);
	fclose(f);
	for (n = 0; n < size; n++)
		for (crc ^= block[n], k = 0; k < 8; k++)
			crc = crc >> 1 ^ (crc & 1 ? 0xEDB88320u : 0);
	snprintf(path, sizeof(path), "%s/keys/%08x-%zu.keys", work_dir, ~crc, size);
	snprintf(part, sizeof(part), "%s.part", path);
	f = fopen(part, "w");
	if (!f)
		die(part);
	for (p = (char *)map; *p; p++)
		fputc(*p == ';' ? '\n' : *p, f);
	fclose(f);
	rename(part, path);
}

/* in how many frames in lockstep each key and joystick line was down, by its EC_* number */
static uint32_t down[152];

static uint32_t osk_from = ~0u;		/* the frame in which it is opened */

static bool osk_presses(unsigned id)
{
	uint32_t t = run_number - osk_from;

	if (id == RETRO_DEVICE_ID_JOYPAD_SELECT)
		return t < 3 || (t >= 400 && t < 403);
	if (id == RETRO_DEVICE_ID_JOYPAD_RIGHT)
		return t % 24 < 3;
	if (id == RETRO_DEVICE_ID_JOYPAD_DOWN)
		return t % 72 > 60 && t % 72 < 64;
	return id == RETRO_DEVICE_ID_JOYPAD_A && t % 24 > 11 && t % 24 < 15;
}

/* every console has one gamepad, in its port 1: the script of its player */
static int16_t link_input(unsigned port, unsigned device, unsigned index, unsigned id)
{
	if (port)
		return 0;
	if (run_number >= osk_from && run_number < osk_from + 410 && device != RETRO_DEVICE_ANALOG)
		return device == RETRO_DEVICE_JOYPAD && osk_presses(id);
	if (device == RETRO_DEVICE_KEYBOARD)
		return id && id == key_down;
	return input(player, device, index, id);
}

static size_t link_audio(const int16_t *data, size_t frames)
{
	emulated = true;
	return audio(data, frames);
}

static void link_open(void)
{
	static char path[512];
	struct retro_game_info info = { path, NULL, 0, NULL };

	snprintf(path, sizeof(path), "%s/%s", work_dir, test->game);
	retro_set_environment(link_environment);
	retro_set_video_refresh(video);
	retro_set_audio_sample_batch(link_audio);
	retro_set_input_poll(poll_nothing);
	retro_set_input_state(link_input);
	retro_init();
	if (!retro_load_game(&info))
		die("the game does not load");
	retro_set_controller_port_device(0, RETRO_DEVICE_JOYPAD);
	retro_set_controller_port_device(1, RETRO_DEVICE_JOYPAD);
	options_changed = false;
}

static void link_frame(void)
{
	press(run_number + (player ? 5003 : 0));
	if (player)
		key_down = key_down == RETROK_a ? RETROK_z : 0;
	sound = 1469598103934665603ULL;
	emulated = false;
	retro_run();
	played += emulated;
	run_number++;
}

/* the state without the date and the paths of the files, which each console has, and the picture */
static uint64_t machine_hash(void)
{
	const unsigned char *state = take_state(), *p = state + 4, *x;
	unsigned count = word(state), size;
	uint64_t h = 1469598103934665603ULL;
	unsigned char *sram;
	int n;

	for (; count--; p += NAME + 4 + size) {
		size = word(p + NAME);
		if (is_date(p) || is_picture(p) || !strncmp((const char *)p, "machine", 7))
			continue;
		h = hash(h, p, strlen((const char *)p));
		if (strncmp((const char *)p, "board_00", 8)) {
			h = hash(h, p + NAME, size + 4);
			continue;
		}
		for (x = p + NAME + 4; x + 8 <= p + NAME + 4 + size; x += 8 + (word(x + 4) + 3) / 4 * 4)
			if (word(x + 4) == 4)
				h = hash(h, x, 12);
	}
	for (n = 0; n < 16; n++) {
		int length = sramTracked(n, &sram);

		h = hash(h, sram, length);
	}
	return h;
}

/* ---- one console ---------------------------------------------------------------------- */

static struct { uint32_t frame; const char *what; } actions[16];
static int action_count;
static unsigned char *kept_state;

static void act(const char *what)
{
	const char *value = strchr(what, '=');

	printf("run %u, played %u: %s", run_number, played, what);
	if (!strcmp(what, "reset"))
		retro_reset();
	else if (!strcmp(what, "save")) {
		kept_state = malloc(STATE);
		memcpy(kept_state, take_state(), STATE);
	} else if (!strcmp(what, "load"))
		printf(": %d", retro_unserialize(kept_state, STATE));
	else if (!strcmp(what, "disk1") || !strcmp(what, "eject")) {
		disks.set_eject_state(true);
		printf(": %d", disks.set_image_index(!strcmp(what, "eject") ? disks.get_num_images() : 1));
		disks.set_eject_state(false);
	} else if (!strcmp(what, "stop")) {
		send_kind(DISCONNECT, "", 0);
		net.stop();
		started = false;
	} else if (!strcmp(what, "die")) {
		printf("\n");
		fflush(stdout);
		_exit(0);
	} else if (!strncmp(what, "pause=", 6))
		usleep(atoi(value + 1) * 1000);
	else if (!strcmp(what, "poke")) {
		unsigned char *ram = retro_get_memory_data(RETRO_MEMORY_SYSTEM_RAM);
		size_t size = retro_get_memory_size(RETRO_MEMORY_SYSTEM_RAM), k = 0;

		while (k + 0x100 <= size && memcmp(ram + k, MAGIC, 8))
			k++;
		ram[k + SEED] ^= 0x55;	/* the program may be about to write it again */
		ram[k + 8] ^= 0x55;	/* nothing writes this one */
	} else if (!strcmp(what, "osk"))
		osk_from = run_number;
	else if (!strncmp(what, "set ", 4))
		choose(what + 4);
	else if (!strncmp(what, "keys ", 5))
		key_map(what + 5);
	else
		die(what);
	printf("\n");
}

static int peer(int argc, char **argv)
{
	uint32_t frames = atoi(argv[5]), join = 0, hz = 0, longest_us = 0, locked = 0, count = 0, n;
	FILE *trace = fopen(argv[7], "w");
	uint64_t next = 0, joined_at = 0;
	long first_locked = -1;
	int k;

	player = atoi(argv[6]) - 1;
	random_state = 77 + player;
	{	/* no key map but the ones of this test */
		char keys[600];

		snprintf(keys, sizeof(keys), "%s/keys", work_dir);
		mkdir(keys, 0755);
		setenv("LUME_KEYS_DIR", keys, 1);
		setenv("LUME_KEYS_TABLE", "/none", 1);
		setenv("LUME_KEYS_CARD_TABLE", "/none", 1);
	}
	for (k = 8; k + 1 < argc; k += 2) {
		const char *value = argv[k + 1];

		if (!strcmp(argv[k], "-join"))
			join = atoi(value);
		else if (!strcmp(argv[k], "-delay"))
			delay_us = atof(value) * 1000;
		else if (!strcmp(argv[k], "-jitter"))
			jitter_us = atof(value) * 1000;
		else if (!strcmp(argv[k], "-hz"))
			hz = atoi(value);
		else if (!strcmp(argv[k], "-set"))
			choose(value);
		else if (!strcmp(argv[k], "-keys"))
			key_map(value);
		else if (!strcmp(argv[k], "-version"))
			version = atoi(value);
		else if (!strcmp(argv[k], "-locked"))
			locked = atoi(value);
		else if (!strcmp(argv[k], "-damage"))
			damage = value;
		else if (!strcmp(argv[k], "-at") && strchr(value, ':') && action_count < 16) {
			actions[action_count].frame = atoi(value);
			actions[action_count++].what = strchr(value, ':') + 1;
		} else
			die(argv[k]);
	}
	if (!trace)
		die(argv[7]);
	signal(SIGPIPE, SIG_IGN);
	fcntl(CHANNEL, F_SETFL, O_NONBLOCK);
	link_open();
	if (!net.start)
		die("the core has no netpacket interface");
	for (n = 0; n < frames && !(locked && (count >= locked || gone)); n++) {
		uint64_t before;

		if (n == join) {
			started = true;
			joined_at = now_us();
			if (player)
				send_kind(CONNECT, "", 0);
			net.start(player, net_send, net_receive);
			if (!player && peer_there)
				net.connected(1);
		}
		for (k = 0; k < action_count; k++)
			if (actions[k].frame == n)
				act(actions[k].what);
		net_receive();
		if (hz) {
			if (!next)
				next = now_us();
			while (now_us() < next)
				usleep(200);
			next += 1000000 / hz;
			if (next + 200000 < now_us())
				next = now_us();
		}
		before = now_us();
		link_frame();
		if (now_us() - before > longest_us)
			longest_us = now_us() - before;
		if (emulated && sent_epoch && (sent_epoch != traced_epoch || sent_frame - frame_delay != traced_frame)) {
			traced_epoch = sent_epoch;
			traced_frame = sent_frame - frame_delay;
			if (first_locked < 0) {
				first_locked = played - 1;
				printf("in lockstep after %ld frames alone, %u ms after the start\n", first_locked,
				       (unsigned)((now_us() - joined_at) / 1000));
			}
			fprintf(trace, "%u %u %016llx %016llx %016llx\n", traced_epoch, traced_frame,
				(unsigned long long)picture, (unsigned long long)sound,
				(unsigned long long)(traced_frame % 10 ? 0 : machine_hash()));
			count++;
			for (k = 0; k < 152; k++)
				down[k] += eventMap[k] != 0;
		}
	}
	fclose(trace);
	printf("down in lockstep:");
	for (k = 0; k < 152; k++)
		if (down[k])
			printf(" %d=%u", k, down[k]);
	printf("\n");
	printf("%u calls, %u played, %lu packets and %lu bytes sent, biggest %lu, longest call %u ms\n", n, played,
	       packets_sent, bytes_sent, biggest, longest_us / 1000);
	if (!getenv("LUME_NO_PROGRAM_CHECK"))
		check_program();
	/* the order of RetroArch: the core goes first, then the network */
	retro_unload_game();
	if (started && !gone)
		net.stop();
	retro_deinit();
	return 0;
}

/* ---- two consoles ------------------------------------------------------------------------ */

static int pair(int argc, char **argv)
{
	int ends[2], k, status, failed = 0, limit = atoi(argv[2]);
	pid_t children[2];
	char **commands[2] = { argv + 3, NULL };

	for (k = 3; k < argc; k++)
		if (!strcmp(argv[k], "--")) {
			argv[k] = NULL;
			commands[1] = argv + k + 1;
		}
	if (!commands[1] || socketpair(AF_UNIX, SOCK_STREAM, 0, ends))
		die("pair");
	fflush(stdout);
	for (k = 0; k < 2; k++) {
		children[k] = fork();
		if (!children[k]) {
			int mine = fcntl(ends[k], F_DUPFD, 10);

			close(ends[0]);
			close(ends[1]);
			dup2(mine, CHANNEL);
			if (mine != CHANNEL)
				close(mine);
			alarm(limit);		/* a hang fails the test */
			execv(commands[k][0], commands[k]);
			_exit(127);
		}
	}
	close(ends[0]);
	close(ends[1]);
	for (k = 0; k < 2; k++) {
		waitpid(children[k], &status, 0);
		if (!WIFEXITED(status) || WEXITSTATUS(status)) {
			printf("player %d ended with status 0x%x\n", k + 1, status);
			failed = 1;
		}
	}
	return failed;
}

/* ---- damaged machines ---------------------------------------------------------------------- */

static int pack(char **argv)
{
	int rounds = atoi(argv[5]), n, refused = 0, taken = 0;
	size_t size, k;
	uint8_t *good, *bad;

	link_open();
	for (n = 0; n < 100; n++)
		link_frame();
	good = lume_core_pack(&size);
	if (!good)
		die("no pack");
	if (!lume_core_unpack(good, size))
		die("a good machine is refused");
	for (k = 0; k < size; k += 1 + size / 997) {	/* cut anywhere */
		bad = malloc(k ? k : 1);
		memcpy(bad, good, k);
		if (lume_core_unpack(bad, k))
			die("a cut machine is taken");
		free(bad);
	}
	for (n = 0; n < rounds; n++) {
		bad = malloc(size);
		memcpy(bad, good, size);
		for (k = 0; k < 1 + random_number() % 6; k++) {
			size_t where = random_number() % (random_number() & 1 ? size : 4096);

			if (random_number() & 1)
				bad[where] = random_number();
			else if (where + 4 <= size)
				memset(bad + where, random_number() & 1 ? 0xFF : 0x7F, 4);
		}
		if (lume_core_unpack(bad, size))
			taken++;
		else
			refused++;
		free(bad);
		for (k = 0; k < 3; k++)
			link_frame();
	}
	if (!lume_core_unpack(good, size))
		die("the good machine is refused at the end");
	printf("ok   %s: %zu bytes; %d damaged machines refused, %d taken and run\n", test->name, size, refused, taken);
	free(good);
	retro_unload_game();
	retro_deinit();
	return 0;
}

int main(int argc, char **argv)
{
	unsigned n;

	setvbuf(stdout, NULL, _IOLBF, 0);
	if (argc == 5 && !strcmp(argv[1], "files"))
		return equal_test_main(argc, argv);
	if (argc > 5 && !strcmp(argv[1], "pair"))
		return pair(argc, argv);
	if (argc < 6)
		die("wrong arguments, see the head of link_test.c");
	for (n = 0; n < sizeof(cases) / sizeof(cases[0]); n++)
		if (!strcmp(cases[n].name, argv[2]))
			test = &cases[n];
	for (n = 0; n < 2; n++)
		if (!strcmp(link_cases[n].name, argv[2]))
			test = &link_cases[n];
	if (!test)
		die("no such case");
	system_dir = argv[3];
	work_dir = argv[4];
	if (!strcmp(argv[1], "peer") && argc >= 8)
		return peer(argc, argv);
	if (!strcmp(argv[1], "pack"))
		return pack(argv);
	if (!strcmp(argv[1], "alone") && argc == 7) {
		player = atoi(argv[6]) - 1;
		link_open();
		for (n = 0; n < (unsigned)atoi(argv[5]); n++)
			link_frame();
		retro_unload_game();
		retro_deinit();
		return 0;
	}
	die("wrong arguments, see the head of link_test.c");
	return 2;
}
