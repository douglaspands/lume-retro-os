/* Holds contiguous memory of the display, to see what a program does when none is left.
 *
 *   cma_hold LEAVE_MB SECONDS   takes 1 MB buffers until only LEAVE_MB can still be had, then waits
 *   cma_hold try PIECE_MB       says how many pieces of 1 or 4 MB can be had now, and gives them back
 *
 * Buffers of the display device ("dumb buffers"), the same ones a frame of RetroArch uses. They go
 * back when the program ends, however it ends.
 *
 * The brakes, checked before each piece. On 2026-12-30 a version without them could ask for 1 GB, and
 * the R36S went down with it (its display has an IOMMU and takes common memory, not contiguous one):
 *   - never more than the contiguous memory of the console less a margin, nor more than HARD_MB;
 *   - nothing when less than MIN_FREE_MB of memory would stay available;
 *   - the kernel kills this program first when memory ends.
 * Written by an AI.
 */
#include <fcntl.h>
#include <stdint.h>
#include <stdio.h>
#include <stdlib.h>
#include <string.h>
#include <sys/ioctl.h>
#include <unistd.h>

#define HARD_MB 60
#define MARGIN_MB 4
#define MIN_FREE_MB 150

#ifndef MEMINFO
#define MEMINFO "/proc/meminfo"
#endif

static uint32_t held[HARD_MB];
static const char *why = "refused";

/* MB of a line of /proc/meminfo, rounded down; 0 when it is not there, and nothing is taken then */
static int memory(const char *key)
{
	char line[128];
	long kb = 0;
	size_t n = strlen(key);
	FILE *f = fopen(MEMINFO, "r");
	while (f && fgets(line, sizeof line, f))
		if (!strncmp(line, key, n) && line[n] == ':')
			kb = atol(line + n + 1);
	if (f)
		fclose(f);
	return (int)(kb / 1024);
}

#ifdef FAKE_DISPLAY	/* the test on the PC: a display that never refuses, and memory that goes down */
static int faked;
static int available(void) { return memory("MemAvailable") - faked; }
static int make(int fd, int mb, uint32_t *handle) { (void)fd; faked += mb; *handle = (uint32_t)mb; return 0; }
static void drop(int fd, uint32_t handle) { (void)fd; faked -= (int)handle; }
static int display(void) { return 0; }
#else
struct create_dumb { uint32_t height, width, bpp, flags, handle, pitch; uint64_t size; };
struct destroy_dumb { uint32_t handle; };
struct resources { uint64_t fbs, crtcs, connectors, encoders; uint32_t n_fbs, n_crtcs, n_connectors, n_encoders, min_w, max_w, min_h, max_h; };
#define CREATE_DUMB _IOWR('d', 0xB2, struct create_dumb)
#define DROP_MASTER _IO('d', 0x1f)
#define GET_RESOURCES _IOWR('d', 0xA0, struct resources)
#define DESTROY_DUMB _IOWR('d', 0xB4, struct destroy_dumb)

static int available(void) { return memory("MemAvailable"); }

static int make(int fd, int mb, uint32_t *handle)
{
	uint32_t side = mb == 4 ? 1024 : 512;
	struct create_dumb c = { .height = side, .width = side, .bpp = 32 };
	if (ioctl(fd, CREATE_DUMB, &c))
		return -1;
	*handle = c.handle;
	return 0;
}

static void drop(int fd, uint32_t handle)
{
	struct destroy_dumb d = { handle };
	ioctl(fd, DESTROY_DUMB, &d);
}

/* The display is the card with a screen. The emulator, not this program, has to own the screen. */
static int display(void)
{
	char path[32];
	for (int i = 0; i < 4; i++) {
		snprintf(path, sizeof path, "/dev/dri/card%d", i);
		int fd = open(path, O_RDWR | O_CLOEXEC);
		struct resources r = { 0 };
		if (fd >= 0 && !ioctl(fd, GET_RESOURCES, &r) && r.n_connectors) {
			ioctl(fd, DROP_MASTER, 0);
			return fd;
		}
		if (fd >= 0)
			close(fd);
	}
	fprintf(stderr, "no display\n");
	exit(1);
}
#endif

static int take(int fd, int mb)
{
	int most = memory("CmaTotal") - MARGIN_MB, n = 0;
	if (most > HARD_MB)
		most = HARD_MB;
	for (;;) {
		if ((n + 1) * mb > most) {
			why = "limit";
			break;
		}
		if (available() - mb < MIN_FREE_MB) {
			why = "little memory";
			break;
		}
		if (make(fd, mb, &held[n])) {
			why = "refused";
			break;
		}
		n++;
	}
	return n;
}

static void give(int fd, int from, int to)
{
	for (int i = from; i < to; i++)
		drop(fd, held[i]);
}

static int killed_first(void)
{
	int fd = open("/proc/self/oom_score_adj", O_WRONLY | O_CLOEXEC);
	int ok = fd >= 0 && write(fd, "1000", 4) == 4;
	if (fd >= 0)
		close(fd);
	return ok;
}

int main(int argc, char **argv)
{
	if (argc != 3) {
		fprintf(stderr, "usage: cma_hold LEAVE_MB SECONDS | try 1|4\n");
		return 2;
	}
	if (!killed_first()) {
		fprintf(stderr, "oom_score_adj was not taken: nothing was done\n");
		return 1;
	}
	int fd = display();
	if (!strcmp(argv[1], "try")) {
		int mb = atoi(argv[2]) == 4 ? 4 : 1;
		int n = take(fd, mb);
		give(fd, 0, n);
		printf("CAN HAVE %d x %d MB\nSTOPPED BY %s\n", n, mb, why);
		return 0;
	}
	int leave = atoi(argv[1]), n = take(fd, 1);
	if (leave < 0)
		leave = 0;
	give(fd, n > leave ? n - leave : 0, n);
	printf("HELD %d MB, LEFT %d MB\nSTOPPED BY %s\n", n > leave ? n - leave : 0, n < leave ? n : leave, why);
	fflush(stdout);
	sleep((unsigned)atoi(argv[2]));
	return 0;
}
