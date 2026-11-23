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
 * hotkey+start ends that app only, as gptokeyb does (util.cpp, doKillMode): SIGTERM to every
 * process whose command line matches <app> (pkill -f, an extended regular expression), up to
 * 3 s for them to go, then SIGKILL to the ones left, and this client ends; the port's script
 * goes on, its cleanup included (D19-d). Without an app name hotkey+start is the system quit,
 * which ends the whole port like Fn+Start), -c [file] (no file: the defaults),
 * -hotkey <button> and the HOTKEY variable, xbox360 (not supported: the console pad is a game
 * controller already, so nothing is loaded), textinput (not supported, the mapping still
 * loads), -x11 and -v (ignored). A gptokeyb2 .ini file is read the same way: the lines of
 * its [config] and [controls] sections (other sections are states of gptokeyb2, skipped).
 *
 * The protocol: "gptk_begin", one "gptk_line <line>" per line, "gptk_on [kill|kill=app]
 * [hotkey=back|l3|none]"; the client answers "suspend <seq>" with "suspend_ok <seq>" (the
 * sleep protocol counts every client) and "gptk_kill" by ending the app. LUME_INPUT_SOCKET
 * replaces /run/lume/input.sock (tests).
 *
 * usage: gptokeyb [-1|-k|-sudokill APP] [-c [FILE]] [-hotkey BUTTON] [xbox360] [textinput]
 */
#define _GNU_SOURCE
#include <ctype.h>
#include <dirent.h>
#include <errno.h>
#include <fcntl.h>
#include <regex.h>
#include <signal.h>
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
#define KILL_WAIT_MS 3000	/* gptokeyb's sleep(3) between the SIGTERM and the SIGKILL */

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

/* Sends `sig` to every process (but this one) whose command line, its arguments joined by
 * spaces, matches the app as pkill -f does; the number signalled (0 only counts them). The
 * processes of other users answer EPERM and are not counted. */
static int signal_app(const char *app, int sig)
{
	DIR *proc = opendir("/proc");
	struct dirent *d;
	regex_t re;
	int literal = regcomp(&re, app, REG_EXTENDED | REG_NOSUB) != 0, n = 0;
	pid_t self = getpid();

	if (!proc) {
		if (!literal)
			regfree(&re);
		return 0;
	}
	while ((d = readdir(proc))) {
		char path[64], cmd[4096];
		ssize_t len;
		pid_t pid;
		int fd, hit;

		if (strspn(d->d_name, "0123456789") != strlen(d->d_name))
			continue;
		pid = (pid_t)atoi(d->d_name);
		if (pid == self)
			continue;
		snprintf(path, sizeof(path), "/proc/%d/cmdline", (int)pid);
		fd = open(path, O_RDONLY | O_CLOEXEC);
		if (fd < 0)
			continue;
		len = read(fd, cmd, sizeof(cmd) - 1);
		close(fd);
		if (len <= 0)
			continue;	/* a kernel thread or a zombie: no command line */
		while (len > 0 && cmd[len - 1] == 0)
			len--;
		cmd[len] = 0;
		for (ssize_t i = 0; i < len; i++)
			if (!cmd[i])
				cmd[i] = ' ';
		hit = literal ? strstr(cmd, app) != NULL : regexec(&re, cmd, 0, NULL, 0) == 0;
		if (hit && kill(pid, sig) == 0)
			n++;
	}
	closedir(proc);
	if (!literal)
		regfree(&re);
	return n;
}

/* hotkey+start with the app named: the app ends, the port's script goes on. */
static void kill_app(const char *app)
{
	fprintf(stderr, "[GPTK]: Killing: %s\n", app);
	signal_app(app, SIGTERM);
	for (int waited = 0; waited < KILL_WAIT_MS && signal_app(app, 0); waited += 100)
		usleep(100000);
	if (signal_app(app, 0)) {
		fprintf(stderr, "[GPTK]: Forcefully Killing: %s\n", app);
		signal_app(app, SIGKILL);
	}
}

int main(int argc, char **argv)
{
	const char *file = NULL, *hotkey = getenv("HOTKEY"), *path = getenv("LUME_INPUT_SOCKET");
	const char *app = NULL;
	struct sockaddr_un addr = { .sun_family = AF_UNIX };
	int kill_mode = 0, xbox = 0, lines = 0, rc;
	char on[64], buf[128];

	for (int i = 1; i < argc; i++) {
		const char *a = argv[i];

		if (!strcmp(a, "-1") || !strcmp(a, "1") || !strcmp(a, "-k") || !strcmp(a, "-sudokill")) {
			/* as gptokeyb: kill mode only with the next word, taken as the app whatever it
			 * is; an empty name (pkill -f '' would end every process of the port) is the
			 * system quit */
			if (i + 1 < argc) {
				kill_mode = 1;
				app = argv[++i];
			}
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
	if (app && !*app)
		app = NULL;
	snprintf(on, sizeof(on), "gptk_on%s hotkey=%s",
		 !kill_mode ? "" : app ? " kill=app" : " kill", hotkey_word(hotkey));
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
		if (!strcmp(buf, "gptk_kill") && app) {
			kill_app(app);
			return 0;	/* as gptokeyb: it ends after the kill, the mapping with it */
		}
		if (sscanf(buf, "suspend %lu", &seq) == 1) {
			char ok[48];

			snprintf(ok, sizeof(ok), "suspend_ok %lu", seq);
			send_msg(ok);
		}
	}
}
