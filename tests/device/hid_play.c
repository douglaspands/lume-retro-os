/* Device test helper: a virtual keyboard and a virtual mouse, for the checks that need one on a
 * console with nothing plugged in (msx-core 5.7).
 *
 *   hid_play FIFO
 *
 * It makes both devices, then obeys the lines written to the FIFO, one at a time:
 *   key CODE MS       holds the key (a KEY_* number) for MS milliseconds
 *   move DX DY STEPS  moves the mouse by DX,DY, STEPS times, one every 16 ms
 *   click CODE MS     holds a mouse button (272 left, 273 right)
 *   quit
 * Built static in the builder image by tests/device/keyboard_check.py; nothing goes to the card. */
#include <fcntl.h>
#include <stdint.h>
#include <stdio.h>
#include <stdlib.h>
#include <string.h>
#include <sys/ioctl.h>
#include <sys/stat.h>
#include <time.h>
#include <unistd.h>

/* linux/uinput.h and linux/input.h, which the builder image does not have: only what is used. The time
 * of an event is two longs for the kernel, whatever the libc has. */
struct input_event { unsigned long sec, usec; uint16_t type, code; int32_t value; };
struct uinput_setup {
	struct { uint16_t bustype, vendor, product, version; } id;
	char name[80];
	uint32_t ff_effects_max;
};
enum { EV_SYN, EV_KEY, EV_REL };
enum { SYN_REPORT, REL_X = 0, REL_Y, REL_WHEEL = 8, KEY_ESC = 1, KEY_DELETE = 111 };
enum { BTN_LEFT = 0x110, BTN_MIDDLE = 0x112, BUS_USB = 3 };
#define UI_DEV_CREATE 0x5501
#define UI_DEV_SETUP 0x405c5503 /* the size of uinput_setup, 92 bytes, is in it */
#define UI_SET_EVBIT 0x40045564
#define UI_SET_KEYBIT 0x40045565
#define UI_SET_RELBIT 0x40045566
_Static_assert(sizeof(struct uinput_setup) == 92, "uinput_setup");

static void nap(int ms)
{
	struct timespec t = { ms / 1000, ms % 1000 * 1000000L };

	nanosleep(&t, NULL);
}

static void emit(int fd, int type, int code, int value)
{
	struct input_event e = { 0 };

	e.type = type;
	e.code = code;
	e.value = value;
	if (write(fd, &e, sizeof(e)) != sizeof(e))
		perror("event");
}

static int device(const char *name, int product, int mouse)
{
	struct uinput_setup setup = { .id = { .bustype = BUS_USB, .vendor = 0x1d6b, .version = 1 } };
	int fd = open("/dev/uinput", O_WRONLY | O_NONBLOCK | O_CLOEXEC), code;

	if (fd < 0)
		return -1;
	setup.id.product = product;
	snprintf(setup.name, sizeof(setup.name), "%s", name);
	ioctl(fd, UI_SET_EVBIT, EV_KEY);
	if (mouse) {
		ioctl(fd, UI_SET_EVBIT, EV_REL);
		ioctl(fd, UI_SET_RELBIT, REL_X);
		ioctl(fd, UI_SET_RELBIT, REL_Y);
		ioctl(fd, UI_SET_RELBIT, REL_WHEEL);
		for (code = BTN_LEFT; code <= BTN_MIDDLE; code++)
			ioctl(fd, UI_SET_KEYBIT, code);
	} else {
		for (code = KEY_ESC; code <= KEY_DELETE; code++)
			ioctl(fd, UI_SET_KEYBIT, code);
	}
	if (ioctl(fd, UI_DEV_SETUP, &setup) < 0 || ioctl(fd, UI_DEV_CREATE) < 0) {
		close(fd);
		return -1;
	}
	return fd;
}

int main(int argc, char **argv)
{
	int keyboard, mouse, x, y, n;
	char line[128];
	FILE *f;

	if (argc != 2)
		return 2;
	keyboard = device("Check Keyboard", 0x0101, 0);
	mouse = device("Check Mouse", 0x0102, 1);
	if (keyboard < 0 || mouse < 0) {
		perror("uinput");
		return 1;
	}
	unlink(argv[1]);
	if (mkfifo(argv[1], 0600) < 0 || !(f = fopen(argv[1], "r+"))) {
		perror(argv[1]);
		return 1;
	}
	while (fgets(line, sizeof(line), f)) {
		if (sscanf(line, "key %d %d", &x, &n) == 2 || sscanf(line, "click %d %d", &x, &n) == 2) {
			int fd = line[0] == 'k' ? keyboard : mouse;

			emit(fd, EV_KEY, x, 1);
			emit(fd, EV_SYN, SYN_REPORT, 0);
			nap(n);
			emit(fd, EV_KEY, x, 0);
			emit(fd, EV_SYN, SYN_REPORT, 0);
		} else if (sscanf(line, "move %d %d %d", &x, &y, &n) == 3) {
			while (n-- > 0) {
				emit(mouse, EV_REL, REL_X, x);
				emit(mouse, EV_REL, REL_Y, y);
				emit(mouse, EV_SYN, SYN_REPORT, 0);
				nap(16);
			}
		} else if (!strncmp(line, "quit", 4)) {
			break;
		}
	}
	unlink(argv[1]);
	return 0;
}
