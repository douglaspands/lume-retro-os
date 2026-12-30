/* Holds contiguous memory of the display, to see what a program does when none is left.
 *
 *   cma_hold LEAVE_MB SECONDS   takes 1 MB buffers until only LEAVE_MB can still be had, then waits
 *   cma_hold try PIECE_MB       says how many pieces of 1 or 4 MB can be had now, and gives them back
 *
 * Buffers of the display device ("dumb buffers"), the same ones a frame of RetroArch uses. They go
 * back when the program ends, however it ends. Written by an AI.
 */
#include <fcntl.h>
#include <stdint.h>
#include <stdio.h>
#include <stdlib.h>
#include <string.h>
#include <sys/ioctl.h>
#include <unistd.h>

struct create_dumb { uint32_t height, width, bpp, flags, handle, pitch; uint64_t size; };
struct destroy_dumb { uint32_t handle; };
struct resources { uint64_t fbs, crtcs, connectors, encoders; uint32_t n_fbs, n_crtcs, n_connectors, n_encoders, min_w, max_w, min_h, max_h; };
#define CREATE_DUMB _IOWR('d', 0xB2, struct create_dumb)
#define DROP_MASTER _IO('d', 0x1f)
#define GET_RESOURCES _IOWR('d', 0xA0, struct resources)
#define DESTROY_DUMB _IOWR('d', 0xB4, struct destroy_dumb)
#define MOST 256

static uint32_t held[MOST];

static int take(int fd, int most, uint32_t side)
{
	int n = 0;
	while (n < most) {
		struct create_dumb c = { .height = side, .width = side, .bpp = 32 };
		if (ioctl(fd, CREATE_DUMB, &c))
			break;
		held[n++] = c.handle;
	}
	return n;
}

static void give(int fd, int from, int to)
{
	for (int i = from; i < to; i++) {
		struct destroy_dumb d = { held[i] };
		ioctl(fd, DESTROY_DUMB, &d);
	}
}

/* The display is the card with a screen. The GPU may give such a buffer too, of common memory:
 * taking all of it would fill the RAM. The emulator, not this program, has to own the screen. */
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

int main(int argc, char **argv)
{
	if (argc != 3) {
		fprintf(stderr, "usage: cma_hold LEAVE_MB SECONDS | try 1|4\n");
		return 2;
	}
	int fd = display();
	if (!strcmp(argv[1], "try")) {
		int piece = atoi(argv[2]) == 4 ? 4 : 1;
		int n = take(fd, MOST, piece == 4 ? 1024 : 512);
		give(fd, 0, n);
		printf("CAN HAVE %d x %d MB\n", n, piece);
		return 0;
	}
	int leave = atoi(argv[1]), n = take(fd, MOST, 512);
	give(fd, n > leave ? n - leave : 0, n);
	printf("HELD %d MB, LEFT %d MB\n", n > leave ? n - leave : 0, n < leave ? n : leave);
	fflush(stdout);
	sleep((unsigned)atoi(argv[2]));
	return 0;
}
