/*
 * gptokeyb (Lume): the gptokeyb command of the PortMaster port scripts, played by lume-input
 * (game-experience-tuning 18.3a, decision D18-a). Installed as /usr/libexec/lume/gptokeyb;
 * the Lume control folder of the ports links it as gptokeyb and gptokeyb2.
 *
 * A port script runs "$GPTOKEYB <app> -c <port>.gptk &" (GPTOKEYB is "<this> -1"): this
 * program reads the .gptk file as the game user, hands its lines to lume-input over the input
 * socket and then stays connected, doing nothing else, for as long as the port wants the
 * mapping. lume-input turns the built-in pad into keys and mouse moves while this client is
 * connected and drops the mapping when it goes away: killed by the port's pm_finish
 * ("pkill -f gptokeyb"), by the cgroup at the end of the port, or by a newer mapping
 * ("gptk_replaced"). No uinput here: only lume-input (root) creates input devices.
 *
 * The command line of gptokeyb is understood: -1 / 1 / -k / -sudokill <app> (kill mode:
 * hotkey+start ends the port, through the system quit), -c [file] (no file: the defaults),
 * -hotkey <button> and the HOTKEY variable, xbox360 (not supported: the console pad is a game
 * controller already, so nothing is loaded), textinput (not supported, the mapping still
 * loads), -x11 and -v (ignored). A gptokeyb2 .ini file is read the same way: the lines of
 * its [config] and [controls] sections (other sections are states of gptokeyb2, skipped).
 *
 * The protocol: "gptk_begin", one "gptk_line <line>" per line, "gptk_on [kill]
 * [hotkey=back|l3|none]"; the client answers "suspend <seq>" with "suspend_ok <seq>" (the
 * sleep protocol counts every client). LUME_INPUT_SOCKET replaces /run/lume/input.sock (tests).
 *
 * usage: gptokeyb [-1|-k|-sudokill APP] [-c [FILE]] [-hotkey BUTTON] [xbox360] [textinput]
 */
#define _GNU_SOURCE
#include <ctype.h>
#include <errno.h>
#include <stdio.h>
#include <stdlib.h>
#include <string.h>
#include <strings.h>
#include <sys/socket.h>
#include <sys/un.h>
#include <unistd.h>

#define PROG "gptokeyb (Lume)"
#define DEFAULT_SOCKET "/run/lume/input.sock"
#define LINE_MAX_LEN 200

static int sock = -1;

static void say(const char *fmt, const char *arg)
{
	fprintf(stderr, "[GPTK]: " PROG ": ");
	fprintf(stderr, fmt, arg);
	fputc('\n', stderr);
}

static int send_msg(const char *msg)
{
	size_t len = strlen(msg);

	return send(sock, msg, len, MSG_NOSIGNAL) == (ssize_t)len ? 0 : -1;
}

/* The hotkey word of the protocol for a gptokeyb button name. */
static const char *hotkey_word(const char *name)
{
	if (!name || !*name || !strcasecmp(name, "back") || !strcasecmp(name, "select"))
		return "back";
	if (!strcasecmp(name, "l3"))
		return "l3";
	return "none";	/* guide: it is the Fn of the console, never a hotkey of a port */
}

/* Sends the lines of a .gptk (or a gptokeyb2 .ini). -1 when it cannot be read. */
static int send_file(const char *path, int *lines)
{
	char line[1024], msg[LINE_MAX_LEN + 16];
	int section_ok = 1;
	FILE *f = fopen(path, "re");

	if (!f)
		return -1;
	while (fgets(line, sizeof(line), f)) {
		char *s = line, *e;

		while (isspace((unsigned char)*s))
			s++;
		e = s + strlen(s);
		while (e > s && isspace((unsigned char)e[-1]))
			*--e = 0;
		if (!*s || *s == '#' || *s == ';')
			continue;
		if (*s == '[') {
			section_ok = !strcasecmp(s, "[controls]") || !strcasecmp(s, "[config]");
			continue;
		}
		if (!section_ok)
			continue;
		snprintf(msg, sizeof(msg), "gptk_line %.*s", LINE_MAX_LEN, s);
		if (send_msg(msg) < 0) {
			fclose(f);
			return -2;
		}
		(*lines)++;
	}
	fclose(f);
	return 0;
}

int main(int argc, char **argv)
{
	const char *file = NULL, *hotkey = getenv("HOTKEY"), *path = getenv("LUME_INPUT_SOCKET");
	struct sockaddr_un addr = { .sun_family = AF_UNIX };
	int kill_mode = 0, xbox = 0, lines = 0, rc;
	char on[64], buf[128];

	for (int i = 1; i < argc; i++) {
		const char *a = argv[i];

		if (!strcmp(a, "-1") || !strcmp(a, "1") || !strcmp(a, "-k") || !strcmp(a, "-sudokill")) {
			kill_mode = 1;
			if (i + 1 < argc)
				i++;	/* the name of the app: the cgroup of the port ends it all */
		} else if (!strcmp(a, "-c")) {
			if (i + 1 < argc)
				file = argv[++i];
		} else if (!strcmp(a, "-hotkey")) {
			if (i + 1 < argc && !(hotkey && *hotkey))
				hotkey = argv[++i];
			else if (i + 1 < argc)
				i++;
		} else if (!strcmp(a, "xbox360")) {
			xbox = 1;
		} else if (!strcmp(a, "textinput")) {
			say("%s mode is not supported: the mapping is loaded without it", a);
		}
		/* -x11, -v and the app given without kill mode: nothing to do */
	}
	if (getenv("TEXTINPUTPRESET") || getenv("TEXTINPUTINTERACTIVE"))
		say("%s: the text input modes are not supported", "TEXTINPUT*");
	if (xbox) {
		say("%s mode is not supported: the console pad is a game controller already", "xbox360");
		return 0;
	}
	if (!path || !*path)
		path = DEFAULT_SOCKET;
	if (strlen(path) >= sizeof(addr.sun_path))
		return 1;
	strcpy(addr.sun_path, path);
	sock = socket(AF_UNIX, SOCK_SEQPACKET | SOCK_CLOEXEC, 0);
	if (sock < 0 || connect(sock, (struct sockaddr *)&addr, sizeof(addr)) < 0) {
		say("no input daemon at %s: the pad is not mapped", path);
		return 1;
	}
	if (send_msg("gptk_begin") < 0)
		return 1;
	if (file) {
		rc = send_file(file, &lines);
		if (rc == -1)
			say("cannot read %s: the default mapping is used", file);
		else if (rc < 0)
			return 1;
	}
	snprintf(on, sizeof(on), "gptk_on%s hotkey=%s", kill_mode ? " kill" : "", hotkey_word(hotkey));
	if (send_msg(on) < 0)
		return 1;
	fprintf(stderr, "[GPTK]: " PROG ": %d line(s) handed to lume-input\n", lines);
	/* stay connected: the mapping lives as long as this process */
	for (;;) {
		ssize_t n = recv(sock, buf, sizeof(buf) - 1, 0);
		unsigned long seq;

		if (n < 0 && errno == EINTR)
			continue;
		if (n <= 0)
			return 0;	/* lume-input went away: nothing left to keep */
		buf[n] = 0;
		if (!strcmp(buf, "gptk_replaced"))
			return 0;
		if (sscanf(buf, "suspend %lu", &seq) == 1) {
			char ok[48];

			snprintf(ok, sizeof(ok), "suspend_ok %lu", seq);
			send_msg(ok);
		}
	}
}
