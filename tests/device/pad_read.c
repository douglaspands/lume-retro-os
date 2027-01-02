/* Device test helper: what an emulated pad port holds while a button of the console is down
 * (controller-profiles 4.2). Built static and run from RAM by tests/device/pads_check.py.
 *
 *   pad_read find PID HEX...          the addresses where the emulator's memory has one of the patterns
 *                                     ("??" is any byte), a line each, as "<number of the pattern> <address>"
 *   pad_read play PID LEN ADDRESS...  reads steps from the standard input, a line each:
 *       NAME DEVICE TYPE CODE VALUE
 *     puts the event in the device (TYPE 1: a key, VALUE 1; TYPE 3: an axis, VALUE 1 or -1 for its end,
 *     DEVICE "-": nothing), and while it is held reads LEN bytes of each address, SAMPLES times; then lets it go:
 *       NAME ADDRESS BYTES...   one for each different reading
 *
 * It only reads the memory of the emulator. */
#include <errno.h>
#include <fcntl.h>
#include <stdint.h>
#include <stdio.h>
#include <stdlib.h>
#include <string.h>
#include <sys/ioctl.h>
#include <time.h>
#include <unistd.h>

enum { SAMPLES = 14, EVERY_MS = 21, BEFORE_MS = 170, AFTER_MS = 130, MOST = 4000, CHUNK = 1 << 20, LONGEST = 32 };
enum { EV_SYN, EV_KEY, EV_ABS = 3 };

/* the time of an event is two longs for the kernel, whatever the libc has */
struct input_event { unsigned long sec, usec; uint16_t type, code; int32_t value; };
struct input_absinfo { int32_t value, minimum, maximum, fuzz, flat, resolution; };
#define GET_AXIS(a) (0x80184540u + (a))

struct pattern { int len; unsigned char byte[LONGEST], known[LONGEST]; };

static void nap(int ms)
{
	struct timespec t = { ms / 1000, ms % 1000 * 1000000L };

	while (nanosleep(&t, &t) && errno == EINTR)
		;
}

static int parse(const char *hex, struct pattern *p)
{
	memset(p, 0, sizeof(*p));
	for (; hex[0] && hex[1] && p->len < LONGEST; hex += 2, p->len++) {
		unsigned v;

		if (hex[0] == '?')
			continue;
		if (sscanf(hex, "%2x", &v) != 1)
			return 0;
		p->byte[p->len] = v;
		p->known[p->len] = 1;
	}
	return p->len && !*hex;
}

static int memory(const char *pid)
{
	char path[64];
	int fd;

	snprintf(path, sizeof(path), "/proc/%s/mem", pid);
	fd = open(path, O_RDONLY | O_CLOEXEC);
	if (fd < 0)
		perror(path);
	return fd;
}

static int find(const char *pid, int n, char **hex)
{
	static unsigned char buf[CHUNK + LONGEST];
	struct pattern *p = calloc(n, sizeof(*p));
	char path[64], line[512];
	int fd = memory(pid), found = 0, i;
	FILE *maps;

	snprintf(path, sizeof(path), "/proc/%s/maps", pid);
	maps = fopen(path, "r");
	if (!p || fd < 0 || !maps)
		return 1;
	for (i = 0; i < n; i++)
		if (!parse(hex[i], &p[i]))
			return 2;
	while (fgets(line, sizeof(line), maps)) {
		unsigned long long from, to, at;
		char mode[8];

		if (sscanf(line, "%llx-%llx %7s", &from, &to, mode) != 3 || mode[0] != 'r' || mode[1] != 'w')
			continue;
		if (strstr(line, " /dev/") && !strstr(line, " /dev/shm/") && !strstr(line, " /dev/zero"))
			continue;	/* the buffers of the GPU */
		for (at = from; at < to; at += CHUNK) {
			size_t want = to - at < sizeof(buf) ? to - at : sizeof(buf);
			ssize_t got = pread(fd, buf, want, (off_t)at);
			ssize_t k;

			for (i = 0; i < n; i++)
				for (k = 0; k + p[i].len <= got && k < CHUNK; k++) {
					int j = 0;

					while (j < p[i].len && (!p[i].known[j] || buf[k + j] == p[i].byte[j]))
						j++;
					if (j < p[i].len)
						continue;
					printf("%d %llx\n", i, at + k);
					if (++found == MOST)
						return 3;
				}
		}
	}
	return 0;
}

static int put(int fd, int type, int code, int value)
{
	struct input_event e[2];

	memset(e, 0, sizeof(e));
	e[0].type = type;
	e[0].code = code;
	e[0].value = value;
	e[1].type = EV_SYN;
	return write(fd, e, sizeof(e)) == sizeof(e);
}

static int play(const char *pid, int len, int n, char **address)
{
	unsigned char *seen = calloc((size_t)n * SAMPLES, LONGEST);
	int *kinds = calloc(n, sizeof(int)), fd = memory(pid), type, code, value, i, k, s, bad = 0;
	char line[256], name[64], device[64];

	if (!seen || !kinds || fd < 0 || len < 1 || len > LONGEST)
		return 1;
	while (!bad && fgets(line, sizeof(line), stdin)) {
		int pad = -1, rest = 0;

		if (sscanf(line, "%63s %63s %d %d %d", name, device, &type, &code, &value) != 5)
			return 2;
		if (strcmp(device, "-")) {
			pad = open(device, O_RDWR | O_CLOEXEC);	/* never makes a file: no O_CREAT */
			if (pad < 0) {
				perror(device);
				return 1;
			}
			if (type == EV_ABS) {
				struct input_absinfo a;

				if (ioctl(pad, GET_AXIS(code), &a) < 0) {
					perror("axis");
					return 1;
				}
				rest = a.minimum < 0 ? 0 : (a.minimum + a.maximum) / 2;
				value = value > 0 ? a.maximum : a.minimum;
			}
			bad = !put(pad, type, code, value);
		}
		nap(BEFORE_MS);
		memset(kinds, 0, n * sizeof(int));
		for (s = 0; s < SAMPLES; s++) {
			for (i = 0; i < n; i++) {
				unsigned char now[LONGEST], *mine = seen + (size_t)i * SAMPLES * LONGEST;

				if (pread(fd, now, len, (off_t)strtoull(address[i], NULL, 16)) != len)
					continue;
				for (k = 0; k < kinds[i] && memcmp(mine + k * LONGEST, now, len); k++)
					;
				if (k == kinds[i])
					memcpy(mine + kinds[i]++ * LONGEST, now, len);
			}
			nap(EVERY_MS);
		}
		if (pad >= 0) {
			bad |= !put(pad, type, code, rest);
			close(pad);
		}
		for (i = 0; i < n; i++) {
			printf("%s %s", name, address[i]);
			for (k = 0; k < kinds[i]; k++) {
				putchar(' ');
				for (s = 0; s < len; s++)
					printf("%02x", seen[((size_t)i * SAMPLES + k) * LONGEST + s]);
			}
			putchar('\n');
		}
		fflush(stdout);
		nap(AFTER_MS);
	}
	if (bad)
		fprintf(stderr, "an event was not taken\n");
	return bad;
}

int main(int argc, char **argv)
{
	if (argc > 3 && !strcmp(argv[1], "find"))
		return find(argv[2], argc - 3, argv + 3);
	if (argc > 4 && !strcmp(argv[1], "play"))
		return play(argv[2], atoi(argv[3]), argc - 4, argv + 4);
	fprintf(stderr, "pad_read find PID HEX... | pad_read play PID LEN ADDRESS...\n");
	return 2;
}
