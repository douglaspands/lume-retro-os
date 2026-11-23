/*
 * lume-persona: runs a command with the built-in pad dressed as another system's pad
 * (game-experience-tuning D19, task 18.7a). Installed as /usr/libexec/lume/lume-persona;
 * port-run starts every port through it: "lume-persona arkos /bin/bash <script>".
 *
 *  1. connects to lume-input (LUME_INPUT_SOCKET, default /run/lume/input.sock) and sends
 *     "persona <name>";
 *  2. waits up to 2 s for "persona_on <name>" (a "suspend <seq>" meanwhile is answered), then
 *     up to 1 s for the persona's node link (LUME_PERSONA_LINK, default
 *     /dev/input/by-path/platform-odroidgo3-joypad-event-joystick; empty: no wait), so the port
 *     finds the pad when it starts;
 *  3. execs the command with that connection still open (not close-on-exec, moved to a high
 *     descriptor out of the scripts' way): lume-input keeps the persona while any process of
 *     the port holds it, and brings the board's pad back when the last one is gone (the end of
 *     the port, the cgroup killed, a crash). lume-input never writes to it again.
 *
 * Without lume-input, or with a refusal, the command runs all the same with the board's pad
 * (one line on stderr). Exit 127 when the command cannot be run.
 *
 * usage: lume-persona NAME COMMAND [ARG...]
 */
#define _GNU_SOURCE
#include <errno.h>
#include <fcntl.h>
#include <poll.h>
#include <stdio.h>
#include <stdlib.h>
#include <string.h>
#include <sys/socket.h>
#include <sys/stat.h>
#include <sys/un.h>
#include <time.h>
#include <unistd.h>

#define PROG "lume-persona"
#define DEFAULT_SOCKET "/run/lume/input.sock"
#define DEFAULT_LINK "/dev/input/by-path/platform-odroidgo3-joypad-event-joystick"
#define ANSWER_MS 2000
#define LINK_MS 1000
#define HOLD_FD 250	/* above what a script opens by number; bash keeps its own at 255 */

static long long now_ms(void)
{
	struct timespec ts;

	clock_gettime(CLOCK_MONOTONIC, &ts);
	return (long long)ts.tv_sec * 1000 + ts.tv_nsec / 1000000;
}

/* The persona asked and answered: 1 when it is on, 0 when not (refused, no daemon). */
static int ask(int sock, const char *name)
{
	char msg[64], want[64], buf[128];
	long long end = now_ms() + ANSWER_MS;

	snprintf(msg, sizeof(msg), "persona %s", name);
	snprintf(want, sizeof(want), "persona_on %s", name);
	if (send(sock, msg, strlen(msg), MSG_NOSIGNAL) != (ssize_t)strlen(msg))
		return 0;
	for (;;) {
		struct pollfd pfd = { .fd = sock, .events = POLLIN };
		long long left = end - now_ms();
		unsigned long seq;
		ssize_t n;

		if (left <= 0 || poll(&pfd, 1, (int)left) <= 0)
			return 0;
		n = recv(sock, buf, sizeof(buf) - 1, 0);
		if (n <= 0)
			return 0;
		buf[n] = 0;
		if (!strcmp(buf, want))
			return 1;
		if (!strcmp(buf, "persona_refused"))
			return 0;
		if (sscanf(buf, "suspend %lu", &seq) == 1) {
			char ok[48];

			snprintf(ok, sizeof(ok), "suspend_ok %lu", seq);
			send(sock, ok, strlen(ok), MSG_NOSIGNAL);
		}
		/* anything else went to every client before the persona: not for us */
	}
}

int main(int argc, char **argv)
{
	const char *path = getenv("LUME_INPUT_SOCKET"), *link = getenv("LUME_PERSONA_LINK");
	struct sockaddr_un addr = { .sun_family = AF_UNIX };
	int sock;

	if (argc < 3) {
		fprintf(stderr, "usage: " PROG " NAME COMMAND [ARG...]\n");
		return 2;
	}
	if (!path || !*path)
		path = DEFAULT_SOCKET;
	if (!link)
		link = DEFAULT_LINK;
	sock = strlen(path) < sizeof(addr.sun_path) ? socket(AF_UNIX, SOCK_SEQPACKET, 0) : -1;
	if (sock >= 0) {
		strcpy(addr.sun_path, path);
		if (connect(sock, (struct sockaddr *)&addr, sizeof(addr)) < 0) {
			close(sock);
			sock = -1;
		}
	}
	if (sock < 0) {
		fprintf(stderr, PROG ": no input daemon at %s: the board's pad stays\n", path);
	} else if (!ask(sock, argv[1])) {
		fprintf(stderr, PROG ": persona %s not on: the board's pad stays\n", argv[1]);
		close(sock);
	} else {
		long long end = now_ms() + LINK_MS;
		struct stat st;
		int fd = fcntl(sock, F_DUPFD, HOLD_FD);

		if (fd >= 0) {
			close(sock);
			sock = fd;
		}
		while (*link && stat(link, &st) < 0 && now_ms() < end)
			usleep(20000);
		if (*link && stat(link, &st) < 0)
			fprintf(stderr, PROG ": %s did not appear within 1 s\n", link);
	}
	execvp(argv[2], argv + 2);
	fprintf(stderr, PROG ": cannot run %s: %s\n", argv[2], strerror(errno));
	return 127;
}
