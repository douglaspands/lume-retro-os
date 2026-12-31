/*
 * lume-input: the input daemon of Lume Retro OS (lume-launcher D8; it grew out of
 * lume-padmerge, r36s-single-card D8).
 *
 * One process per console, as root, before the frontend:
 *  - reads the board profile (/usr/share/lume/input/<board>.conf): the source devices by
 *    name, the code map and the mixer control;
 *  - grabs every source device (EVIOCGRAB), so programs only see the virtual one;
 *  - publishes through uinput the virtual gamepad with the same name as before ("GA36-MB
 *    Gamepad", "R36S Gamepad"), so the RetroArch autoconfig does not change;
 *  - the Fn key is the system button (lume-hud-actions D1, D13) and never goes out: alone it
 *    is a gesture, "fn_tap" (let go before fn_hold_ms) or "fn_hold <table>" then
 *    "fn_release" (held); Fn with a key of the profile's chord table sends that action's
 *    name and swallows the key; Fn with any other key swallows it and sends nothing
 *    (reserved chords). A Fn that made a chord never gives a gesture;
 *  - the sticks are calibrated at start (device-fixes D17): the rest of each axis is the
 *    median of its first samples over 150 ms (the axes are held back meanwhile, nothing else
 *    waits) and every value goes out as value - rest + centre, the centre being the middle of
 *    the source's range, with the profile's "deadzone <percent of the span>" around it (the
 *    flat of the source when absent). A rest farther than 20% of the span from the centre is a
 *    stick held at start: the centre is the rest and a warning is logged. The resume reads
 *    the sticks again through the same correction;
 *  - volume keys change the ALSA mixer in fixed steps and are not forwarded; "volume <pct>"
 *    then goes to the clients of the socket (the launcher shows the level, lume-run asks
 *    lume-menu for the line over a game that is not RetroArch; a bare "volume" when the
 *    level could not be read). With "mixer_scale"
 *    (device-fixes D9, task 7.2) the step is 5% of the user scale of volume.h on the
 *    active output (the "output" file of the jack service, "speaker" without it): the level
 *    is kept in <level dir>/level-<output>, 0% turns the control's switch off
 *    ("mixer_switch"), any other level turns it on, and "mixer_keep" re-applies a fixed
 *    control at every step (GA36: the DAC at 0 dB and on). While the active output is
 *    "bluetooth" (a headset, launcher-adjustments 7.2) the level is level-bluetooth and
 *    "btaudio volume <pct>" applies it to the headset; no control of the board changes;
 *  - Fn+volume keys change the screen backlight in steps of 5% instead (never below 5%), and
 *    "brightness <pct>" goes to the clients; each change of the user, from here or from the
 *    launcher's Settings, is one line of the events log (P-95);
 *  - after either, "LUME_LEVEL" asks RetroArch (127.0.0.1:55355, patch 0011) to draw the
 *    launcher's level line over a running game; with "backlight_warn" in the profile the
 *    brightness line also carries its risk zone (patch 0019, launcher-adjustments 2.4);
 *  - a client may send "tap KEY_<name>" (a press and, 50 ms later, a release on the virtual
 *    device, which declares those keys) and "capture on" / "capture off" (D11: the held keys
 *    are released, nothing is forwarded and the client gets "nav up|down|left|right|a|b|x";
 *    "capture off", the end of that client's connection or 2 s without a message from it
 *    end the capture). The Fn gestures and chords keep working during a capture;
 *  - the power button (device-fixes D11, task 8.2; the protocol is frozen in
 *    lume_core::sleep and docs/LAUNCHER.md, "Protocolo do sono") is read from the profile's
 *    "power" source and never goes out: let go before 1 s it creates the request
 *    <sleep dir>/suspend (O_EXCL) and sends "power_tap"; held 2 s it creates
 *    <sleep dir>/poweroff and sends "power_hold", once per hold; let go between 1 s and 2 s
 *    it does nothing. Without the folder (lume-sleep not up) a request is one kernel log line
 *    and no notice;
 *  - the sleep folder is watched (inotify) for "phase", written by lume-sleep: on
 *    "suspend <seq>" the clients connected then get "suspend <seq>" and their
 *    "suspend_ok <seq>" are collected for 2 s, then "clients" is written by rename
 *    ("suspend <seq> ok <n>/<n>" or "suspend <seq> timeout <a>/<n>"); until "resume <seq>"
 *    nothing is forwarded (no key, no axis, no gesture, no request, no client tap). On
 *    "resume <seq>" the queued input of every source is read and dropped, the keys held on
 *    the virtual device are released, the sticks are read again, the power button is ignored
 *    until it is seen let go (a press within 1 s of the resume is still the waking one, and a
 *    tap begun within that 1 s makes no request; a hold still powers off), and then the
 *    clients get "resume <seq>". With no "resume" within 60 s of awake time, the input comes back on
 *    its own (a stuck or dead lume-sleep must not leave the console without controls);
 *  - external pads (P-120, game-experience-tuning 15.1): a pad on USB or Bluetooth with a
 *    central button (BTN_MODE: Xbox, Home, PS) is taken when it appears (inotify on
 *    /dev/input, and a scan at start): grabbed and re-sent to the games through a clone of its
 *    own (uinput, same name, ids and capabilities, phys "lume-input/fn", force feedback passed
 *    back to the pad), so RetroArch's autoconfig and button indices stay those of the pad and
 *    it keeps its own player port. Its central button never goes out: it is a Fn of that pad,
 *    with the same gestures and the gamepad chords of the profile (each pad its own; the
 *    built-in Fn does not change). During a capture its buttons and its hat give the "nav"
 *    words; asleep it is read and dropped. A pad that goes away mid-gesture takes the hint
 *    away and releases what its clone held. The udev rule hides the real node from the games
 *    (--probe tells it which pads are taken); a pad without a central button is left alone;
 *  - the gptokeyb role (game-experience-tuning 18.3a, D18-a): the gptokeyb client of a port
 *    (gptk.c) loads the port's .gptk; while it stays connected the built-in pad also goes out
 *    as keys and mouse moves on a keyboard of its own (see "the gptokeyb role" below);
 *  - the ArkOS persona (game-experience-tuning D19, task 18.7a): while a port runs, the
 *    built-in pad is published as the "GO-Super Gamepad" of ArkOS and its derivatives
 *    instead of the board's own (see "the ArkOS persona" below).
 *
 * The socket protocol (SOCK_SEQPACKET, one message per packet, lume_core::input mirrors it):
 *   daemon -> client: quit | app_menu | save_state | load_state | screenshot | hud |
 *                     slot_prev | slot_next (Fn+Left/Right: the save state slot, 12.3) |
 *                     fn_tap | fn_hold <button>=<action>... | fn_release |
 *                     volume [<pct>] | brightness [<pct>] | nav up|down|left|right|a|b|x |
 *                     power_tap | power_hold | suspend <seq> | resume <seq> |
 *                     gptk_replaced (only to the client whose mapping a newer one replaced) |
 *                     gptk_kill (only to the gptokeyb client: hotkey+start, kill=app) |
 *                     persona_on <name> | persona_refused (only to the asking client)
 *   client -> daemon: tap KEY_<name> | capture on | capture off | suspend_ok <seq> |
 *                     gptk_begin | gptk_line <line> |
 *                     gptk_on [kill|kill=app] [hotkey=back|l3|none] | gptk_off |
 *                     persona arkos | persona off
 *
 * Profile lines of the chords: "fn <code>", "fn_hold_ms <ms>" (default 500) and
 * "chord <code> <action>" in output codes; the older "quit <code>" reads as "chord <code> quit".
 * "power <device name>": the optional source of the power button (only its KEY_POWER is
 * read); a KEY_POWER of any other source is the power button too and never goes out.
 *
 * usage: lume-input --profile FILE [--socket PATH] [--timeout SECONDS]
 *        lume-input --profile FILE --test OUT --source NAME=PATH... [--socket PATH]
 *                   [--external DIR]
 *        lume-input --probe DEVICE
 *        lume-input --list
 *
 * --probe exits 0 when lume-input takes that event device as an external pad (the udev rule
 * hides it from the games then), 1 otherwise.
 *
 * --test runs the same loop with files or FIFOs as sources and a file as the output, with no
 * input device and no uinput (the host tests use it). With --external DIR the external pads
 * are the FIFOs DIR/<name>.ev that appear there (a writer closing it is the pad going away),
 * their capabilities the code names in DIR/<name>.caps (written first), their clones the
 * files DIR/<name>.out; /dev/input is not watched. The ArkOS persona goes to OUT.persona,
 * described in OUT.persona.dev (name, ids, phys, keys and axes). LUME_INPUT_AMIXER replaces amixer,
 * LUME_INPUT_BACKLIGHT replaces /sys/class/backlight, LUME_SLEEP_DIR replaces the sleep
 * folder /run/lume/sleep, LUME_INPUT_LEVEL_DIR the level folder /storage/system/audio and
 * LUME_INPUT_AUDIO_OUTPUT the audio state /run/lume/audio/state (its key "output") and
 * LUME_INPUT_BTAUDIO the headset's level program /usr/libexec/lume/btaudio. LUME_INPUT_SYS
 * replaces /sys for the temperature and the battery of the brightness event, LUME_INPUT_LOGS the
 * folder of the events, /run/lume/logs.
 */
#define _GNU_SOURCE
#include <ctype.h>
#include <dirent.h>
#include <errno.h>
#include <fcntl.h>
#include <grp.h>
#include <linux/input.h>
#include <linux/uinput.h>
#include <netinet/in.h>
#include <poll.h>
#include <signal.h>
#include <stdarg.h>
#include <stdio.h>
#include <stdlib.h>
#include <string.h>
#include <sys/inotify.h>
#include <sys/socket.h>
#include <sys/stat.h>
#include <sys/un.h>
#include <sys/wait.h>
#include <time.h>
#include <unistd.h>

#include "volume.h"

#define PROG "lume-input"
#define ARRAY_SIZE(a) (sizeof(a) / sizeof((a)[0]))
#define MAX_SOURCES 6
#define MAX_KEYS 64
#define MAX_AXES 8
#define MAX_CLIENTS 8
#define MAX_CHORDS 16
#define DEFAULT_SOCKET "/run/lume/input.sock"
#define DEFAULT_SLEEP_DIR "/run/lume/sleep"
#define FN_HOLD_MS 500		/* default of fn_hold_ms */
#define TAP_MS 50		/* press to release of a client's "tap" */
#define CAPTURE_IDLE_MS 2000	/* a capture ends after this long without a message */
/* the sleep protocol (lume_core::sleep: TAP_MAX, HOLD, CLIENT_REPLY, WAKE_GUARD) */
#define POWER_TAP_MS 1000	/* a power press let go before this is a tap */
#define POWER_HOLD_MS 2000	/* held this long it is the shutdown */
#define CLIENT_REPLY_MS 2000	/* the wait for "suspend_ok <seq>" */
#define WAKE_GUARD_MS 1000	/* a press this soon after the resume is the waking one */
#define SLEEP_STUCK_MS 60000	/* awake time without "resume": the input comes back */
#define WATCH_RETRY_MS 1000	/* no folder to watch yet: try again */

struct code_name {
	const char *name;
	unsigned short code;
};

/* the names a profile may use (numbers are accepted too: 0x13c) */
static const struct code_name NAMES[] = {
	{ "BTN_A", BTN_A },           { "BTN_B", BTN_B },           { "BTN_X", BTN_X },
	{ "BTN_Y", BTN_Y },           { "BTN_SOUTH", BTN_SOUTH },   { "BTN_EAST", BTN_EAST },
	{ "BTN_NORTH", BTN_NORTH },   { "BTN_WEST", BTN_WEST },     { "BTN_TL", BTN_TL },
	{ "BTN_TR", BTN_TR },         { "BTN_TL2", BTN_TL2 },       { "BTN_TR2", BTN_TR2 },
	{ "BTN_SELECT", BTN_SELECT }, { "BTN_START", BTN_START },   { "BTN_MODE", BTN_MODE },
	{ "BTN_THUMBL", BTN_THUMBL }, { "BTN_THUMBR", BTN_THUMBR },
	{ "BTN_DPAD_UP", BTN_DPAD_UP },       { "BTN_DPAD_DOWN", BTN_DPAD_DOWN },
	{ "BTN_DPAD_LEFT", BTN_DPAD_LEFT },   { "BTN_DPAD_RIGHT", BTN_DPAD_RIGHT },
	{ "BTN_TRIGGER_HAPPY1", BTN_TRIGGER_HAPPY1 }, { "BTN_TRIGGER_HAPPY2", BTN_TRIGGER_HAPPY2 },
	{ "BTN_TRIGGER_HAPPY3", BTN_TRIGGER_HAPPY3 }, { "BTN_TRIGGER_HAPPY4", BTN_TRIGGER_HAPPY4 },
	{ "BTN_TRIGGER_HAPPY5", BTN_TRIGGER_HAPPY5 },
	{ "KEY_VOLUMEUP", KEY_VOLUMEUP }, { "KEY_VOLUMEDOWN", KEY_VOLUMEDOWN },
	/* keyboard keys: the VM profile, and the keys a client may "tap" (the virtual device
	 * declares every KEY_ of this table, the volume keys aside) */
	{ "KEY_ESC", KEY_ESC },       { "KEY_ENTER", KEY_ENTER },   { "KEY_SPACE", KEY_SPACE },
	{ "KEY_TAB", KEY_TAB },       { "KEY_BACKSPACE", KEY_BACKSPACE },
	{ "KEY_LEFTSHIFT", KEY_LEFTSHIFT }, { "KEY_RIGHTSHIFT", KEY_RIGHTSHIFT },
	{ "KEY_LEFTCTRL", KEY_LEFTCTRL },   { "KEY_LEFTALT", KEY_LEFTALT },
	{ "KEY_UP", KEY_UP },         { "KEY_DOWN", KEY_DOWN },     { "KEY_LEFT", KEY_LEFT },
	{ "KEY_RIGHT", KEY_RIGHT },   { "KEY_MINUS", KEY_MINUS },   { "KEY_EQUAL", KEY_EQUAL },
	{ "KEY_F1", KEY_F1 },   { "KEY_F2", KEY_F2 },   { "KEY_F3", KEY_F3 },   { "KEY_F4", KEY_F4 },
	{ "KEY_F5", KEY_F5 },   { "KEY_F6", KEY_F6 },   { "KEY_F7", KEY_F7 },   { "KEY_F8", KEY_F8 },
	{ "KEY_F9", KEY_F9 },   { "KEY_F10", KEY_F10 }, { "KEY_F11", KEY_F11 }, { "KEY_F12", KEY_F12 },
	{ "KEY_0", KEY_0 }, { "KEY_1", KEY_1 }, { "KEY_2", KEY_2 }, { "KEY_3", KEY_3 },
	{ "KEY_4", KEY_4 }, { "KEY_5", KEY_5 }, { "KEY_6", KEY_6 }, { "KEY_7", KEY_7 },
	{ "KEY_8", KEY_8 }, { "KEY_9", KEY_9 },
	{ "KEY_A", KEY_A }, { "KEY_B", KEY_B }, { "KEY_C", KEY_C }, { "KEY_D", KEY_D },
	{ "KEY_E", KEY_E }, { "KEY_F", KEY_F }, { "KEY_G", KEY_G }, { "KEY_H", KEY_H },
	{ "KEY_I", KEY_I }, { "KEY_J", KEY_J }, { "KEY_K", KEY_K }, { "KEY_L", KEY_L },
	{ "KEY_M", KEY_M }, { "KEY_N", KEY_N }, { "KEY_O", KEY_O }, { "KEY_P", KEY_P },
	{ "KEY_Q", KEY_Q }, { "KEY_R", KEY_R }, { "KEY_S", KEY_S }, { "KEY_T", KEY_T },
	{ "KEY_U", KEY_U }, { "KEY_V", KEY_V }, { "KEY_W", KEY_W }, { "KEY_X", KEY_X },
	{ "KEY_Y", KEY_Y }, { "KEY_Z", KEY_Z },
	{ "ABS_X", ABS_X },           { "ABS_Y", ABS_Y },           { "ABS_RX", ABS_RX },
	{ "ABS_RY", ABS_RY },         { "ABS_Z", ABS_Z },           { "ABS_RZ", ABS_RZ },
};

struct source {
	char name[128];
	int optional;
	int power;	/* the power button: only its KEY_POWER is read */
	int fd;
};

struct keymap {
	unsigned short from, to;
};

/* Fn + code (an output code) gives the action's name to the clients */
struct chord_entry {
	unsigned short code;
	char action[24];
};

struct profile {
	char name[UINPUT_MAX_NAME_SIZE];
	unsigned short vendor, product;
	struct source src[MAX_SOURCES];
	int nsrc;
	struct keymap keys[MAX_KEYS];
	int nkeys;
	unsigned short axes[MAX_AXES];
	int naxes;
	int passthrough;
	int fn;		/* output code, -1 if none */
	int fn_hold_ms;
	struct chord_entry chords[MAX_CHORDS];
	int nchords;
	char hold_msg[320];	/* "fn_hold B=app_menu ... Vol=brightness" */
	/* the chords of an external pad's central button: the gamepad ones of the table (the
	 * default gamepad table when it has none, the vm keyboard) */
	struct chord_entry ext_chords[MAX_CHORDS];
	int next_chords;
	char ext_hold_msg[320];	/* "fn_hold B=app_menu ... Start=quit" (no volume keys) */
	char mixer_card[64], mixer_ctl[64];
	int mixer_step;	/* % of the user scale with a scale, else amixer's own percent */
	int has_scale;	/* "mixer_scale": the control on the perceptual scale of volume.h */
	struct vol_control scale;
	int has_scale_hp;	/* "mixer_scale_headphones": its own control description while the
				 * active output is the headphones (R36S, task 13.4); else `scale` */
	struct vol_control scale_hp;
	int mixer_switch;	/* "mixer_switch": 0% turns the control's switch off */
	char keep_ctl[64], keep_val[64];	/* "mixer_keep <control> <values>" ("" none) */
	char amp_ctl[64];	/* "mixer_amp <control>": the amplifier switch, off at 0% ("" none) */
	int has_old;	/* "mixer_old": the control of the old volume, for the conversion */
	char old_ctl[64];
	struct vol_control old;
	int backlight_max;	/* raw ceiling of the backlight (0: none): 100% of the launcher */
	int backlight_boot;	/* raw level the start brings a higher one down to, with no saved
				 * brightness (0: none); the keys still reach the top */
	int backlight_warn;	/* raw level from which the panel may break (P-95, 0: none): the
				 * brightness line shows the levels from it up as a risk zone */
	int deadzone_pct;	/* sticks: dead zone around the centre, % of the axis span */
	int has_deadzone;	/* "deadzone" given; else the flat of the source axis is used */
};

static volatile sig_atomic_t stop;
static int clients[MAX_CLIENTS];
static int nclients;
/* D11: the client that holds the capture (-1: none) and when it last spoke */
static int capture_fd = -1;
static long long capture_seen;
/* a client's "tap": the release still to send (-1: none) and when */
static int tap_code = -1;
static long long tap_at;
/* psp-n64-portmaster 2.16: the keyboard of the runners' key actions while the persona is on
 * (the persona has no keys): "Lume Keys", made and removed with the persona; tap_keys says the
 * pending release is one of its keys */
static int keys_fd = -1;
static int tap_keys;
static void keys_emit(unsigned short code, int value);
/* D11: between "phase suspend" and "phase resume" nothing is forwarded */
static int asleep;
/* a client that asked for the persona never reads again (its connection is only held by the
 * port's processes): nothing is sent to it and the sleep does not wait for it */
static int client_quiet[MAX_CLIENTS];
/* the ArkOS persona (D19): on while persona_fd (the port's connection) is open */
static int persona_on;
static int persona_fd = -1;
static int pad_out = -1;		/* the virtual gamepad, whichever is published */
static const struct profile *prof;	/* the board profile, for the persona's axes */
static void reply_gone(int fd);
static void gptk_gone(int fd);
static int gptk_release(void);
static void persona_gone(int fd);
static int persona_event(struct input_event *ev);

static long long now_ms(void)
{
	struct timespec ts;

	clock_gettime(CLOCK_MONOTONIC, &ts);
	return (long long)ts.tv_sec * 1000 + ts.tv_nsec / 1000000;
}

static void on_signal(int sig)
{
	(void)sig;
	stop = 1;
}

/* One line on stderr and in the kernel log (the boot log keeps it); English only. */
static void logline(const char *fmt, ...) __attribute__((format(printf, 1, 2)));
static void logline(const char *fmt, ...)
{
	char msg[300];
	va_list ap;
	int k;

	va_start(ap, fmt);
	vsnprintf(msg, sizeof(msg), fmt, ap);
	va_end(ap);
	fprintf(stderr, PROG ": %s\n", msg);
	k = open("/dev/kmsg", O_WRONLY | O_CLOEXEC);
	if (k >= 0) {
		dprintf(k, "<5>" PROG ": %s\n", msg);
		close(k);
	}
}

static int parse_code(const char *s)
{
	char *end;
	long v;

	for (size_t i = 0; i < ARRAY_SIZE(NAMES); i++)
		if (!strcmp(NAMES[i].name, s))
			return NAMES[i].code;
	v = strtol(s, &end, 0);
	if (*s && !*end && v >= 0 && v <= KEY_MAX)
		return (int)v;
	return -1;
}

static const char *code_name(int code)
{
	for (size_t i = 0; i < ARRAY_SIZE(NAMES); i++)
		if (NAMES[i].code == code)
			return NAMES[i].name;
	return NULL;
}

/* A key a client may "tap": a keyboard key of the table, not a volume key, and none of
 * KEY_UP..KEY_DOWN: RetroArch's udev joypad driver numbers that range before BTN_MISC, so
 * declaring it would shift every button index of the autoconfig. */
static int tappable(int code)
{
	const char *n = code_name(code);

	return n && !strncmp(n, "KEY_", 4) && code != KEY_VOLUMEUP && code != KEY_VOLUMEDOWN &&
	       (code < KEY_UP || code > KEY_DOWN);
}

/* The short name of a button for the chord hint (the glyph on the screen): the gamepad
 * buttons, and the VM keyboard keys that play them (lume-ui's input.rs layout). */
static const char *button_label(int code, char *buf, size_t size)
{
	static const struct code_name LABELS[] = {
		{ "A", BTN_A }, { "A", KEY_X }, { "B", BTN_B }, { "B", KEY_Z },
		{ "X", BTN_X }, { "X", KEY_S }, { "Y", BTN_Y }, { "Y", KEY_A },
		{ "L1", BTN_TL }, { "L1", KEY_Q }, { "R1", BTN_TR }, { "R1", KEY_W },
		{ "L2", BTN_TL2 }, { "R2", BTN_TR2 }, { "L3", BTN_THUMBL }, { "R3", BTN_THUMBR },
		{ "Select", BTN_SELECT }, { "Select", KEY_RIGHTSHIFT },
		{ "Start", BTN_START }, { "Start", KEY_ENTER },
		{ "Up", BTN_DPAD_UP }, { "Down", BTN_DPAD_DOWN },
		{ "Left", BTN_DPAD_LEFT }, { "Right", BTN_DPAD_RIGHT },
		{ "Left", KEY_LEFT }, { "Right", KEY_RIGHT },
	};
	const char *n;

	for (size_t i = 0; i < ARRAY_SIZE(LABELS); i++)
		if (LABELS[i].code == code)
			return LABELS[i].name;
	n = code_name(code);
	if (n && strchr(n, '_'))
		return strchr(n, '_') + 1;
	snprintf(buf, size, "0x%x", code);
	return buf;
}

static int valid_action(const char *s)
{
	size_t n = strlen(s);

	if (!n || n >= sizeof(((struct chord_entry *)0)->action))
		return 0;
	return strspn(s, "abcdefghijklmnopqrstuvwxyz_") == n;
}

static int add_chord(struct profile *p, int code, const char *action)
{
	for (int i = 0; i < p->nchords; i++)
		if (p->chords[i].code == code) {
			snprintf(p->chords[i].action, sizeof(p->chords[i].action), "%s", action);
			return 0;
		}
	if (p->nchords == MAX_CHORDS || !valid_action(action))
		return -1;
	p->chords[p->nchords].code = (unsigned short)code;
	snprintf(p->chords[p->nchords++].action, sizeof(p->chords[0].action), "%s", action);
	return 0;
}

static const char *chord_action(const struct chord_entry *chords, int n, int code)
{
	for (int i = 0; i < n; i++)
		if (chords[i].code == code)
			return chords[i].action;
	return NULL;
}

/* "fn_hold B=app_menu R1=save_state ... Vol=brightness": the chord table, so the hint on
 * the screen never keeps a second copy of it (D13). An external pad has no volume keys. */
static void build_hold_msg(const struct chord_entry *chords, int n, char *msg, size_t size, int vol)
{
	size_t len = (size_t)snprintf(msg, size, "fn_hold");

	for (int i = 0; i < n && len < size; i++) {
		char buf[16];

		len += (size_t)snprintf(msg + len, size - len, " %s=%s",
					button_label(chords[i].code, buf, sizeof(buf)), chords[i].action);
	}
	if (vol && len < size)
		snprintf(msg + len, size - len, " Vol=brightness");
}

/* The chords of an external pad (P-120): the gamepad chords of the profile, in its order;
 * a profile without any (the vm keyboard) gets the gamepad table of the consoles. */
static void build_ext_chords(struct profile *p)
{
	static const struct chord_entry DEFAULT[] = {
		{ BTN_B, "app_menu" }, { BTN_TR, "save_state" }, { BTN_TL, "load_state" },
		{ BTN_DPAD_LEFT, "slot_prev" }, { BTN_DPAD_RIGHT, "slot_next" },
		{ BTN_Y, "screenshot" }, { BTN_X, "hud" }, { BTN_START, "quit" },
	};

	p->next_chords = 0;
	for (int i = 0; i < p->nchords; i++)
		if (p->chords[i].code >= BTN_MISC && p->chords[i].code != BTN_MODE)
			p->ext_chords[p->next_chords++] = p->chords[i];
	if (!p->next_chords)
		for (size_t i = 0; i < ARRAY_SIZE(DEFAULT); i++)
			p->ext_chords[p->next_chords++] = DEFAULT[i];
	build_hold_msg(p->ext_chords, p->next_chords, p->ext_hold_msg, sizeof(p->ext_hold_msg), 0);
}

static char *trim(char *s)
{
	char *e;

	while (isspace((unsigned char)*s))
		s++;
	e = s + strlen(s);
	while (e > s && isspace((unsigned char)e[-1]))
		*--e = 0;
	return s;
}

/* "<lo> <hi> <ref> <mdB per step> [curve]": the curve word is optional (none is the GA36
 * curve) and is "r36s-speaker" or "r36s-headphones" (tasks 13.2, 13.4). 0 or -1. */
static int parse_scale(const char *arg, struct vol_control *c)
{
	char word[24];
	int got = sscanf(arg, "%d %d %d %d %23s", &c->lo, &c->hi, &c->ref, &c->mdb_step, word);

	c->curve = NULL;
	if (got < 4 || c->lo >= c->ref || c->ref > c->hi || c->mdb_step < 1)
		return -1;
	if (got == 5) {
		if (!strcmp(word, "r36s-speaker"))
			c->curve = vol_curve_r36s_speaker_mdb;
		else if (!strcmp(word, "r36s-headphones"))
			c->curve = vol_curve_r36s_headphones_mdb;
		else
			return -1;
	}
	return 0;
}

/* The control description of the active output: the headphones one when the profile has it. */
static const struct vol_control *scale_for(const struct profile *p, const char *out)
{
	return p->has_scale_hp && !strcmp(out, "headphones") ? &p->scale_hp : &p->scale;
}

/* Reads a profile; prints the offending line and returns -1 on error. */
static int load_profile(const char *path, struct profile *p)
{
	FILE *f = fopen(path, "r");
	char line[256];
	int n = 0;

	memset(p, 0, sizeof(*p));
	p->fn = -1;
	p->fn_hold_ms = FN_HOLD_MS;
	p->vendor = 0x1209;	/* pid.codes */
	if (!f) {
		perror(path);
		return -1;
	}
	while (fgets(line, sizeof(line), f)) {
		char *s, *arg, *hash;
		int a, b;

		n++;
		hash = strchr(line, '#');
		if (hash)
			*hash = 0;
		s = trim(line);
		if (!*s)
			continue;
		arg = s;
		while (*arg && !isspace((unsigned char)*arg))
			arg++;
		if (*arg)
			*arg++ = 0;
		arg = trim(arg);
		if (!strcmp(s, "name") && *arg) {
			snprintf(p->name, sizeof(p->name), "%s", arg);
		} else if (!strcmp(s, "id") && sscanf(arg, "%i %i", &a, &b) == 2) {
			p->vendor = (unsigned short)a;
			p->product = (unsigned short)b;
		} else if ((!strcmp(s, "source") || !strcmp(s, "source-optional")) && *arg &&
			   p->nsrc < MAX_SOURCES) {
			snprintf(p->src[p->nsrc].name, sizeof(p->src[0].name), "%s", arg);
			p->src[p->nsrc].optional = !strcmp(s, "source-optional");
			p->src[p->nsrc++].fd = -1;
		} else if (!strcmp(s, "power") && *arg && p->nsrc < MAX_SOURCES) {
			/* optional: without it the console still plays, only the button is gone */
			snprintf(p->src[p->nsrc].name, sizeof(p->src[0].name), "%s", arg);
			p->src[p->nsrc].optional = 1;
			p->src[p->nsrc].power = 1;
			p->src[p->nsrc++].fd = -1;
		} else if (!strcmp(s, "key") && p->nkeys < MAX_KEYS) {
			char from[64], to[64];

			if (sscanf(arg, "%63s %63s", from, to) != 2 || (a = parse_code(from)) < 0 ||
			    (b = parse_code(to)) < 0)
				goto bad;
			p->keys[p->nkeys].from = (unsigned short)a;
			p->keys[p->nkeys++].to = (unsigned short)b;
		} else if (!strcmp(s, "axis") && p->naxes < MAX_AXES && (a = parse_code(arg)) >= 0) {
			p->axes[p->naxes++] = (unsigned short)a;
		} else if (!strcmp(s, "passthrough") && !*arg) {
			p->passthrough = 1;
		} else if (!strcmp(s, "fn") && (a = parse_code(arg)) >= 0) {
			p->fn = a;
		} else if (!strcmp(s, "quit") && (a = parse_code(arg)) >= 0) {
			/* the line of older profiles on the card */
			if (add_chord(p, a, "quit") < 0)
				goto bad;
		} else if (!strcmp(s, "chord")) {
			char code[64], action[64];

			if (sscanf(arg, "%63s %63s", code, action) != 2 || (a = parse_code(code)) < 0 ||
			    add_chord(p, a, action) < 0)
				goto bad;
		} else if (!strcmp(s, "fn_hold_ms") && sscanf(arg, "%d", &a) == 1) {
			if (a < 100 || a > 5000)
				goto bad;
			p->fn_hold_ms = a;
		} else if (!strcmp(s, "mixer") &&
			   sscanf(arg, "%63s %63[^0-9] %d", p->mixer_card, p->mixer_ctl, &p->mixer_step) == 3) {
			char *c = trim(p->mixer_ctl);

			memmove(p->mixer_ctl, c, strlen(c) + 1);
			if (p->mixer_step < 1 || p->mixer_step > 25)
				goto bad;
		} else if (!strcmp(s, "mixer_scale") && parse_scale(arg, &p->scale) == 0) {
			p->has_scale = 1;
		} else if (!strcmp(s, "mixer_scale_headphones") && parse_scale(arg, &p->scale_hp) == 0) {
			p->has_scale_hp = 1;
		} else if (!strcmp(s, "mixer_switch") && !*arg) {
			p->mixer_switch = 1;
		} else if (!strcmp(s, "mixer_keep") &&
			   sscanf(arg, "%63[^0-9] %63[^\n]", p->keep_ctl, p->keep_val) == 2) {
			char *c = trim(p->keep_ctl);

			memmove(p->keep_ctl, c, strlen(c) + 1);
			if (!*p->keep_ctl)
				goto bad;
		} else if (!strcmp(s, "mixer_amp") && *arg) {
			snprintf(p->amp_ctl, sizeof(p->amp_ctl), "%s", arg);
		} else if (!strcmp(s, "mixer_old") &&
			   sscanf(arg, "%63[^0-9] %d %d %d %d", p->old_ctl, &p->old.lo, &p->old.hi, &p->old.ref,
				  &p->old.mdb_step) == 5) {
			char *c = trim(p->old_ctl);

			memmove(p->old_ctl, c, strlen(c) + 1);
			if (!*p->old_ctl || p->old.lo >= p->old.ref || p->old.ref > p->old.hi || p->old.mdb_step < 1)
				goto bad;
			p->has_old = 1;
		} else if (!strcmp(s, "deadzone") && sscanf(arg, "%d", &p->deadzone_pct) == 1) {
			if (p->deadzone_pct < 0 || p->deadzone_pct > 40)
				goto bad;
			p->has_deadzone = 1;
		} else if (!strcmp(s, "backlight_max") && sscanf(arg, "%d", &p->backlight_max) == 1) {
			if (p->backlight_max < 1)
				goto bad;
		} else if (!strcmp(s, "backlight_boot") && sscanf(arg, "%d", &p->backlight_boot) == 1) {
			if (p->backlight_boot < 1)
				goto bad;
		} else if (!strcmp(s, "backlight_warn") && sscanf(arg, "%d", &p->backlight_warn) == 1) {
			if (p->backlight_warn < 1)
				goto bad;
		} else {
			goto bad;
		}
	}
	fclose(f);
	if (!*p->name || !p->nsrc || (!p->nkeys && !p->passthrough)) {
		fprintf(stderr, PROG ": %s: needs name, a source and keys (or passthrough)\n", path);
		return -1;
	}
	build_hold_msg(p->chords, p->nchords, p->hold_msg, sizeof(p->hold_msg), 1);
	build_ext_chords(p);
	return 0;
bad:
	fprintf(stderr, PROG ": %s:%d: bad line\n", path, n);
	fclose(f);
	return -1;
}

static int map_key(const struct profile *p, unsigned short code)
{
	if (code == KEY_VOLUMEUP || code == KEY_VOLUMEDOWN || code == KEY_POWER)
		return code;	/* handled by the daemon, never forwarded */
	for (int i = 0; i < p->nkeys; i++)
		if (p->keys[i].from == code)
			return p->keys[i].to;
	return p->passthrough ? code : -1;
}

static int is_axis(const struct profile *p, unsigned short code)
{
	for (int i = 0; i < p->naxes; i++)
		if (p->axes[i] == code)
			return 1;
	return 0;
}

/* Open the event device named `name`, skipping virtual ones (our own output has the same
 * name as the GA36 source); -1 if there is none. */
static int open_by_name(const char *name)
{
	DIR *dir = opendir("/dev/input");
	struct dirent *e;
	int found = -1;

	if (!dir)
		return -1;
	while (found < 0 && (e = readdir(dir))) {
		char path[300], dev_name[256] = "";
		struct input_id id;
		int fd;

		if (strncmp(e->d_name, "event", 5))
			continue;
		snprintf(path, sizeof(path), "/dev/input/%s", e->d_name);
		fd = open(path, O_RDONLY | O_NONBLOCK | O_CLOEXEC);
		if (fd < 0)
			continue;
		if (ioctl(fd, EVIOCGNAME(sizeof(dev_name) - 1), dev_name) >= 0 &&
		    !strcmp(dev_name, name) && ioctl(fd, EVIOCGID, &id) >= 0 &&
		    id.bustype != BUS_VIRTUAL)
			found = fd;
		else
			close(fd);
	}
	closedir(dir);
	return found;
}

static int wait_for(const char *name, int timeout_s)
{
	for (int i = 0; i <= timeout_s * 10; i++) {
		int fd = open_by_name(name);

		if (fd >= 0 || stop)
			return fd;
		usleep(100000);
	}
	return -1;
}

static void list_devices(void)
{
	DIR *dir = opendir("/dev/input");
	struct dirent *e;

	if (!dir)
		return;
	while ((e = readdir(dir))) {
		char path[300], dev_name[256] = "";
		struct input_id id = { 0 };
		int fd;

		if (strncmp(e->d_name, "event", 5))
			continue;
		snprintf(path, sizeof(path), "/dev/input/%s", e->d_name);
		fd = open(path, O_RDONLY | O_CLOEXEC);
		if (fd < 0)
			continue;
		ioctl(fd, EVIOCGNAME(sizeof(dev_name) - 1), dev_name);
		ioctl(fd, EVIOCGID, &id);
		printf("%s\t%s\tbus=0x%x\n", path, dev_name, id.bustype);
		close(fd);
	}
	closedir(dir);
}

static int create_device(const struct profile *p)
{
	struct uinput_setup setup;
	int fd = open("/dev/uinput", O_WRONLY | O_NONBLOCK | O_CLOEXEC);

	if (fd < 0) {
		perror(PROG ": /dev/uinput");
		return -1;
	}
	ioctl(fd, UI_SET_EVBIT, EV_SYN);
	ioctl(fd, UI_SET_EVBIT, EV_KEY);
	if (p->passthrough)
		for (int c = 1; c < 256; c++)
			if (c != KEY_VOLUMEUP && c != KEY_VOLUMEDOWN && c != KEY_POWER)
				ioctl(fd, UI_SET_KEYBIT, c);
	for (int i = 0; i < p->nkeys; i++)
		ioctl(fd, UI_SET_KEYBIT, p->keys[i].to);
	/* the keys a client may tap (a runner action "key:KEY_F2", D3) */
	for (size_t i = 0; i < ARRAY_SIZE(NAMES); i++)
		if (tappable(NAMES[i].code))
			ioctl(fd, UI_SET_KEYBIT, NAMES[i].code);
	if (p->naxes)
		ioctl(fd, UI_SET_EVBIT, EV_ABS);
	for (int i = 0; i < p->naxes; i++) {
		struct uinput_abs_setup abs = { .code = p->axes[i] };
		int got = 0;

		/* the ranges of the source (the board DTS or the kernel driver) */
		for (int s = 0; s < p->nsrc && !got; s++)
			got = p->src[s].fd >= 0 &&
			      ioctl(p->src[s].fd, EVIOCGABS(p->axes[i]), &abs.absinfo) >= 0 &&
			      abs.absinfo.maximum > abs.absinfo.minimum;
		if (!got)
			abs.absinfo = (struct input_absinfo){ .minimum = 0, .maximum = 1023 };
		ioctl(fd, UI_ABS_SETUP, &abs);
	}
	memset(&setup, 0, sizeof(setup));
	setup.id.bustype = BUS_VIRTUAL;
	setup.id.vendor = p->vendor;
	setup.id.product = p->product;
	setup.id.version = 1;
	snprintf(setup.name, sizeof(setup.name), "%s", p->name);
	if (ioctl(fd, UI_DEV_SETUP, &setup) < 0 || ioctl(fd, UI_DEV_CREATE) < 0) {
		perror(PROG ": uinput setup");
		close(fd);
		return -1;
	}
	return fd;
}

/* the keys the virtual device shows as held (a capture releases them) */
static unsigned char out_down[KEY_MAX + 1];

/* One event to a device whose held keys are `down` (the virtual gamepad, or the clone of an
 * external pad). The virtual gamepad keeps its held keys by the board's own codes; with the
 * persona on, what goes out is the persona's code and range (a key it does not have is
 * dropped). */
static void emit_to(int out, unsigned char *down, unsigned short type, unsigned short code, int value)
{
	struct input_event ev = { .type = type, .code = code, .value = value };

	if (down == out_down && persona_on && !persona_event(&ev))
		return;
	if (type == EV_KEY && code <= KEY_MAX)
		down[code] = value != 0;
	if (write(out, &ev, sizeof(ev)) != (ssize_t)sizeof(ev))
		return;	/* a full uinput queue drops the event, like the kernel would */
}

static void emit(int out, unsigned short type, unsigned short code, int value)
{
	emit_to(out, out_down, type, code, value);
}

static void emit_key(int out, unsigned short code, int value)
{
	emit(out, EV_KEY, code, value);
	emit(out, EV_SYN, SYN_REPORT, 0);
}

/* ---- the input socket (lume-run is the client) ---- */

static int open_socket(const char *path)
{
	struct sockaddr_un addr = { .sun_family = AF_UNIX };
	struct group *g;
	int fd;

	if (strlen(path) >= sizeof(addr.sun_path))
		return -1;
	strcpy(addr.sun_path, path);
	fd = socket(AF_UNIX, SOCK_SEQPACKET | SOCK_NONBLOCK | SOCK_CLOEXEC, 0);
	if (fd < 0)
		return -1;
	unlink(path);
	if (bind(fd, (struct sockaddr *)&addr, sizeof(addr)) < 0 || listen(fd, 4) < 0) {
		perror(PROG ": socket");
		close(fd);
		return -1;
	}
	/* the frontend runs as game */
	g = getgrnam("game");
	if (g && chown(path, 0, g->gr_gid) == 0)
		chmod(path, 0660);
	return fd;
}

static void accept_client(int lfd)
{
	int c = accept4(lfd, NULL, NULL, SOCK_NONBLOCK | SOCK_CLOEXEC);

	if (c < 0)
		return;
	if (nclients == MAX_CLIENTS) {
		close(c);
		return;
	}
	client_quiet[nclients] = 0;
	clients[nclients++] = c;
}

/* The slot of a connected client; -1 when it is not one. */
static int client_slot(int fd)
{
	for (int i = 0; i < nclients; i++)
		if (clients[i] == fd)
			return i;
	return -1;
}

static void capture_end(const char *why)
{
	if (capture_fd < 0)
		return;
	capture_fd = -1;
	logline("capture off (%s)", why);
}

static void drop_client(int i)
{
	if (clients[i] == capture_fd)
		capture_end("client gone");
	reply_gone(clients[i]);
	gptk_gone(clients[i]);
	persona_gone(clients[i]);
	close(clients[i]);
	clients[i] = clients[--nclients];
	client_quiet[i] = client_quiet[nclients];
}

/* A message to every client: an action of a chord ("quit" for Fn+Start; with no client the
 * chord does nothing), a Fn gesture, "volume" after a volume key. Clients ignore what they
 * do not know. A client that cannot take it is dropped (only in the main process: a child
 * just skips it). */
static void send_all(const char *msg, int drop)
{
	size_t len = strlen(msg);

	for (int i = 0; i < nclients;) {
		if (client_quiet[i])
			i++;	/* the persona's connection: nobody reads it */
		else if (send(clients[i], msg, len, MSG_NOSIGNAL | MSG_DONTWAIT) != (ssize_t)len && drop)
			drop_client(i);
		else
			i++;
	}
}

/* ---- the level line over a game ---- */

/* Asks RetroArch for the launcher's level line (patch 0011, "LUME_LEVEL"): the right edge
 * for the volume, the left one for the brightness, in the colors of the launcher's theme
 * (written by lume-ui to level-colors on the card: "volume=rrggbb" and
 * "brightness=rrggbb", and "caution=rrggbb" for the risk zone). A datagram to 127.0.0.1:
 * with no game of RetroArch open, nobody reads it. `zone` (>= 0, the brightness only) is the
 * percent where the risk zone starts (launcher-adjustments 2.4, patch 0019): it goes after the
 * color with the risk color. LUME_INPUT_RA_PORT and LUME_INPUT_LEVEL_COLORS change for the
 * tests. */
static void ra_level(int left, long pct, long zone)
{
	const char *port = getenv("LUME_INPUT_RA_PORT");
	const char *colors = getenv("LUME_INPUT_LEVEL_COLORS");
	const char *key = left ? "brightness=" : "volume=";
	char rgb[7], risk[7], line[64], msg[80];
	struct sockaddr_in to = { .sin_family = AF_INET };
	FILE *f;
	int fd;

	strcpy(rgb, left ? "ffffff" : "4db3ff");
	strcpy(risk, "ffb74d");	/* the Lume theme's `caution` */
	if (!colors)
		colors = "/storage/system/lume/level-colors";
	f = fopen(colors, "re");
	if (f) {
		while (fgets(line, sizeof(line), f)) {
			size_t k = strlen(key);

			if (!strncmp(line, key, k) && strspn(line + k, "0123456789abcdefABCDEF") >= 6) {
				memcpy(rgb, line + k, 6);
				rgb[6] = 0;
			} else if (!strncmp(line, "caution=", 8) && strspn(line + 8, "0123456789abcdefABCDEF") >= 6) {
				memcpy(risk, line + 8, 6);
				risk[6] = 0;
			}
		}
		fclose(f);
	}
	if (pct < 0)
		pct = 0;
	if (pct > 100)
		pct = 100;
	to.sin_port = htons(port ? (unsigned short)atoi(port) : 55355);
	to.sin_addr.s_addr = htonl(INADDR_LOOPBACK);
	if (left && zone >= 0 && zone <= 100)
		snprintf(msg, sizeof(msg), "LUME_LEVEL left %ld %s %ld %s", pct, rgb, zone, risk);
	else
		snprintf(msg, sizeof(msg), "LUME_LEVEL %s %ld %s", left ? "left" : "right", pct, rgb);
	fd = socket(AF_INET, SOCK_DGRAM | SOCK_CLOEXEC, 0);
	if (fd < 0)
		return;
	sendto(fd, msg, strlen(msg), MSG_DONTWAIT, (struct sockaddr *)&to, sizeof(to));
	close(fd);
}

/* "volume <pct>" / "brightness <pct>" to the clients (task 18.5): lume-run draws the same
 * line through lume-menu over a game that is not RetroArch. A level that could not be read
 * (pct < 0) goes as the bare word, as before. */
static void send_level(const char *what, long pct, int drop)
{
	char msg[32];

	if (pct < 0) {
		send_all(what, drop);
		return;
	}
	if (pct > 100)
		pct = 100;
	snprintf(msg, sizeof(msg), "%s %ld", what, pct);
	send_all(msg, drop);
}

/* ---- volume ---- */

/* "amixer sget" of a control: the raw limits and the first channel's raw value. 0 if read. */
static int mixer_get(const char *amixer, const char *card, const char *ctl, int *lo, int *hi, int *cur)
{
	char buf[4096], *l;
	size_t n = 0;
	ssize_t r;
	int fds[2], have_lim = 0, have_cur = 0;
	pid_t pid;

	if (pipe(fds) < 0)
		return -1;
	pid = fork();
	if (pid == 0) {
		dup2(fds[1], 1);
		close(fds[0]);
		close(fds[1]);
		execlp(amixer, "amixer", "-c", card, "sget", ctl, (char *)NULL);
		_exit(127);
	}
	close(fds[1]);
	while (pid > 0 && n < sizeof(buf) - 1 && (r = read(fds[0], buf + n, sizeof(buf) - 1 - n)) > 0)
		n += (size_t)r;
	close(fds[0]);
	buf[n] = 0;
	if (pid > 0)
		waitpid(pid, NULL, 0);
	/* "  Limits: Playback 0 - 192" and "  Front Left: Playback 160 [83%] [0.00dB] [on]" */
	for (l = strtok(buf, "\n"); l; l = strtok(NULL, "\n")) {
		char *pb = strstr(l, "Playback ");

		if (!pb)
			continue;
		if (strstr(l, "Limits:"))
			have_lim = sscanf(pb, "Playback %d - %d", lo, hi) == 2;
		else if (!have_cur && strchr(pb, '['))
			have_cur = sscanf(pb, "Playback %d", cur) == 1;
	}
	return have_lim && have_cur && *hi > *lo ? 0 : -1;
}

/* "amixer sset" of a control to the space-separated `values` (at most 4), waited for. */
static void mixer_set(const char *amixer, const char *card, const char *ctl, const char *values)
{
	char buf[64], *argv[12], *v, *save = NULL;
	int n = 0;
	pid_t pid;

	snprintf(buf, sizeof(buf), "%s", values);
	argv[n++] = "amixer";
	argv[n++] = "-c";
	argv[n++] = (char *)card;
	argv[n++] = "-q";
	argv[n++] = "sset";
	argv[n++] = (char *)ctl;
	for (v = strtok_r(buf, " \t", &save); v && n < 10; v = strtok_r(NULL, " \t", &save))
		argv[n++] = v;
	argv[n] = NULL;
	pid = fork();
	if (pid == 0) {
		int null = open("/dev/null", O_RDWR);

		if (null >= 0)
			dup2(null, 1);
		execvp(amixer, argv);
		_exit(127);
	}
	if (pid > 0)
		waitpid(pid, NULL, 0);
}

/* The active output, the key "output" of the audio state /run/lume/audio/state (the contract
 * of docs/SERVICOS.md, section 19; lume-core's audio.rs reads the same text): "headphones" when
 * the jack service wrote it (R36S, device-fixes D10), "bluetooth" while a Bluetooth headset is
 * the output (the btaudio service, launcher-adjustments 7.2), else "speaker": no state (the GA36
 * has one wired level, its jack switch is mechanical, and has no state without a headset), a
 * state of another version, or any other word. The state:
 *   version 1
 *   output headphones
 *   wired headphones */
static const char *audio_output(void)
{
	const char *path = getenv("LUME_INPUT_AUDIO_OUTPUT");
	char buf[256];
	const char *out = "speaker";
	int first = 1;
	FILE *f = fopen(path ? path : "/run/lume/audio/state", "re");

	if (!f)
		return "speaker";
	while (fgets(buf, sizeof(buf), f)) {
		char *line;

		/* a line longer than the buffer is none of ours: the rest of it is skipped */
		if (!strchr(buf, '\n')) {
			int c;

			while ((c = fgetc(f)) != EOF && c != '\n')
				;
			if (first)
				break;
			continue;
		}
		line = trim(buf);
		if (first) {
			if (strcmp(line, "version 1"))
				break;
			first = 0;
			continue;
		}
		if (strncmp(line, "output ", 7))
			continue;
		line = trim(line + 7);
		if (!strcmp(line, "headphones"))
			out = "headphones";
		else if (!strcmp(line, "bluetooth"))
			out = "bluetooth";
		break;
	}
	fclose(f);
	return out;
}

/* The level of the Bluetooth headset (launcher-adjustments 7.2): "btaudio volume <pct>"
 * converts the user scale to the headset's control (bluealsa CTL plugin, in dB) and applies it; no
 * control of the board is touched. Waited for (this runs in the volume child).
 * LUME_INPUT_BTAUDIO changes the program for the tests. */
static void bt_level_apply(int pct)
{
	const char *bt = getenv("LUME_INPUT_BTAUDIO");
	char v[16];
	pid_t pid;

	snprintf(v, sizeof(v), "%d", pct);
	pid = fork();
	if (pid == 0) {
		int null = open("/dev/null", O_RDWR);

		if (null >= 0)
			dup2(null, 1);
		execl(bt ? bt : "/usr/libexec/lume/btaudio", "btaudio", "volume", v, (char *)NULL);
		_exit(127);
	}
	if (pid > 0)
		waitpid(pid, NULL, 0);
}

static const char *level_dir(void)
{
	const char *d = getenv("LUME_INPUT_LEVEL_DIR");

	return d ? d : "/storage/system/audio";
}

/* The saved level of an output (0-100), -1 without a valid file. */
static int level_read(const char *out)
{
	char path[512], buf[16] = "", *t, *end;
	FILE *f;
	long v;

	snprintf(path, sizeof(path), "%s/level-%s", level_dir(), out);
	f = fopen(path, "re");
	if (!f)
		return -1;
	if (!fgets(buf, sizeof(buf), f))
		buf[0] = 0;
	fclose(f);
	t = trim(buf);
	v = strtol(t, &end, 10);
	return *t && !*end && v >= 0 && v <= 100 ? (int)v : -1;
}

/* Saves the level of an output: a hidden file renamed over level-<output>. */
static void level_save(const char *out, int pct)
{
	char path[512], tmp[512];
	FILE *f;

	mkdir(level_dir(), 0755);
	snprintf(path, sizeof(path), "%s/level-%s", level_dir(), out);
	snprintf(tmp, sizeof(tmp), "%s/.level-%s.tmp", level_dir(), out);
	f = fopen(tmp, "we");
	if (f) {
		int ok = fprintf(f, "%d\n", pct) > 0;

		if (fclose(f) == 0 && ok && rename(tmp, path) == 0)
			return;
	}
	logline("volume: cannot save %s (%s)", path, strerror(errno));
}

/* The level when level-<output> does not exist yet (the one-time conversion of task 3.4):
 * the old control while it still holds a level of the old system (not at its 0 dB), else
 * the position of the control itself; 70% when neither can be read. */
static int level_unsaved(const char *amixer, const struct profile *p, const char *out)
{
	int lo, hi, cur;

	if (p->has_old && mixer_get(amixer, p->mixer_card, p->old_ctl, &lo, &hi, &cur) == 0 &&
	    cur != p->old.ref)
		return vol_convert_old(&p->old, cur);
	if (mixer_get(amixer, p->mixer_card, p->mixer_ctl, &lo, &hi, &cur) == 0)
		return vol_pct_from_raw(scale_for(p, out), cur);
	return VOL_DEFAULT_PCT;
}

/* Applies a user level to the control: the raw position of the scale and, with
 * mixer_switch, the switch off at 0% (the DAPM then powers the output down) and on at any
 * other level; then the mixer_keep control (GA36: DAC 160 on). Both switches are set at
 * every step, so a switch found off (J1, 2026-11-18) comes back on with the next key. */
static void level_apply(const char *amixer, const struct profile *p, int pct, const char *out)
{
	char v[32];

	snprintf(v, sizeof(v), "%d%s", vol_raw(scale_for(p, out), pct),
		 p->mixer_switch ? (pct > 0 ? " on" : " off") : "");
	mixer_set(amixer, p->mixer_card, p->mixer_ctl, v);
	if (*p->keep_ctl)
		mixer_set(amixer, p->mixer_card, p->keep_ctl, p->keep_val);
	/* the amplifier switch (GA36 "Speaker"): off at 0%, or it hisses with the gain at the
	 * minimum (measured 2026-11-18); on at any other level. On the R36S ("Internal
	 * Speakers", measured 2026-11-22) the amplifier also stays off while the active output
	 * is the headphones: the jack service owns that, we never switch it on then. */
	if (*p->amp_ctl)
		mixer_set(amixer, p->mixer_card, p->amp_ctl,
			  pct > 0 && !strcmp(out, "speaker") ? "on" : "off");
}

/* One volume step. With a scale (device-fixes D9): 5% of the user scale on the active
 * output, from its saved level, applied, saved, and that percent drawn over a game. Without
 * one (the vm): amixer's own percent. Then "volume <pct>" goes to the clients (the launcher shows
 * the level), also when the level was already at a limit. Runs in a child: the input loop
 * never waits. */
static void volume(const struct profile *p, int up)
{
	const char *amixer = getenv("LUME_INPUT_AMIXER");
	pid_t pid;

	if (!p->mixer_step)
		return;
	if (!amixer)
		amixer = "amixer";
	pid = fork();
	if (pid == 0) {
		int null = open("/dev/null", O_RDWR);
		long pct = -1;

		signal(SIGCHLD, SIG_DFL);	/* this child waits for its own amixer */
		if (null >= 0)
			dup2(null, 2);
		if (!strcmp(audio_output(), "bluetooth")) {
			/* a Bluetooth headset (7.2): its own level, on the same 5% grid; 70%
			 * the first time, as the wired outputs without a file */
			int saved = level_read("bluetooth");
			int v = vol_step(saved >= 0 ? saved : VOL_DEFAULT_PCT, up, p->mixer_step);

			bt_level_apply(v);
			if (v != saved)
				level_save("bluetooth", v);
			pct = v;
		} else if (p->has_scale) {
			const char *out = audio_output();
			int saved = level_read(out);
			int v = vol_step(saved >= 0 ? saved : level_unsaved(amixer, p, out), up, p->mixer_step);

			level_apply(amixer, p, v, out);
			if (v != saved)
				level_save(out, v);
			pct = v;
		} else {
			char step[16];
			int lo, hi, cur;

			snprintf(step, sizeof(step), "%d%%%c", p->mixer_step, up ? '+' : '-');
			mixer_set(amixer, p->mixer_card, p->mixer_ctl, step);
			if (mixer_get(amixer, p->mixer_card, p->mixer_ctl, &lo, &hi, &cur) == 0 && hi > lo)
				pct = ((long)(cur - lo) * 100 + (hi - lo) / 2) / (hi - lo);
		}
		if (pct >= 0)
			ra_level(0, pct, -1);
		send_level("volume", pct, 0);
		_exit(0);
	}
}

/* ---- brightness ---- */

/* A number from a sysfs file; -1 when it cannot be read. */
static long read_long(const char *dir, const char *name)
{
	char path[512], buf[32];
	long v = -1;
	ssize_t n;
	int fd;

	snprintf(path, sizeof(path), "%s/%s", dir, name);
	fd = open(path, O_RDONLY | O_CLOEXEC);
	if (fd < 0)
		return -1;
	n = read(fd, buf, sizeof(buf) - 1);
	close(fd);
	if (n > 0) {
		buf[n] = 0;
		v = strtol(buf, NULL, 10);
	}
	return v;
}

/* The folder of the first backlight in dir; 0 when found. */
static int find_backlight(char *dir, size_t size)
{
	const char *root = getenv("LUME_INPUT_BACKLIGHT");
	struct dirent *e;
	DIR *d;

	if (!root)
		root = "/sys/class/backlight";
	d = opendir(root);
	if (!d)
		return -1;
	dir[0] = 0;
	while ((e = readdir(d))) {
		if (e->d_name[0] != '.') {
			snprintf(dir, size, "%s/%s", root, e->d_name);
			break;
		}
	}
	closedir(d);
	return dir[0] ? 0 : -1;
}

static void write_backlight(const char *dir, long v)
{
	char path[420], value[24];
	int fd, len;

	snprintf(path, sizeof(path), "%s/brightness", dir);
	fd = open(path, O_WRONLY | O_TRUNC | O_CLOEXEC);
	if (fd < 0)
		return;
	len = snprintf(value, sizeof(value), "%ld", v);
	if (write(fd, value, (size_t)len) != len)
		logline("backlight not written: %s", strerror(errno));
	close(fd);
}

/* ---- the saved brightness (device-fixes 9.15) ---- */

static const char *brightness_file(void)
{
	const char *f = getenv("LUME_INPUT_BRIGHTNESS_FILE");

	return f ? f : "/storage/system/display/brightness";
}

/* The saved brightness in percent of the launcher's scale (the ceiling is 100%), 0-100;
 * -1 without a valid file (a bad one is logged). */
static int brightness_read(void)
{
	char buf[16] = "", *t, *end;
	FILE *f = fopen(brightness_file(), "re");
	long v;

	if (!f)
		return -1;
	if (!fgets(buf, sizeof(buf), f))
		buf[0] = 0;
	fclose(f);
	t = trim(buf);
	v = strtol(t, &end, 10);
	if (!*t || *end || v < 0 || v > 100) {
		logline("brightness: ignoring the bad file %s", brightness_file());
		return -1;
	}
	return (int)v;
}

/* Saves the brightness percent: a hidden file renamed over the file, as the volume level. */
static void brightness_save(int pct)
{
	char tmp[600], dir[512], *slash;
	const char *path = brightness_file();
	FILE *f;

	snprintf(dir, sizeof(dir), "%s", path);
	slash = strrchr(dir, '/');
	if (slash) {
		*slash = 0;
		mkdir(dir, 0755);
		snprintf(tmp, sizeof(tmp), "%s/.brightness.tmp", dir);
	} else {
		snprintf(tmp, sizeof(tmp), ".brightness.tmp");
	}
	f = fopen(tmp, "we");
	if (f) {
		int ok = fprintf(f, "%d\n", pct) > 0;

		if (fclose(f) == 0 && ok && rename(tmp, path) == 0)
			return;
	}
	logline("brightness: cannot save %s (%s)", path, strerror(errno));
}

/* The raw level of a percent with `top` as 100%: rounded, never below the 5% floor nor
 * level 1, never above top. */
static long backlight_raw(long top, long pct)
{
	long v, floor_v = (top * 5 + 50) / 100;

	if (floor_v < 1)
		floor_v = 1;
	v = (top * pct + 50) / 100;
	if (v < floor_v)
		v = floor_v;
	return v > top ? top : v;
}

/* At start, with no saved brightness: a backlight above the profile's boot level (or its
 * ceiling) comes down to it (a kernel older than device-fixes 9.16 starts the GA36 at level 8
 * from its device tree, now at 7, and the initramfs applies a saved brightness first; from
 * level 7 up this GA36 can show a broken picture, P-95). */
static void clamp_backlight(const struct profile *p)
{
	char dir[400];
	long cur;
	int limit = p->backlight_boot > 0 ? p->backlight_boot : p->backlight_max;

	if (p->backlight_max > 0 && p->backlight_max < limit)
		limit = p->backlight_max;
	if (limit <= 0 || find_backlight(dir, sizeof(dir)) < 0)
		return;
	cur = read_long(dir, "brightness");
	if (cur > limit) {
		write_backlight(dir, limit);
		logline("backlight %ld above the start level, set to %d", cur, limit);
	}
}

/* At start: the saved brightness is applied (never above the profile's ceiling, never below
 * the 5% floor); without a valid file the ceiling clamp of today. */
static void restore_backlight(const struct profile *p)
{
	char dir[400];
	long max, cur, v;
	int pct = brightness_read();

	if (pct < 0) {
		clamp_backlight(p);
		return;
	}
	if (find_backlight(dir, sizeof(dir)) < 0)
		return;
	max = read_long(dir, "max_brightness");
	if (max <= 0)
		return;
	if (p->backlight_max > 0 && p->backlight_max < max)
		max = p->backlight_max;
	v = backlight_raw(max, pct);
	cur = read_long(dir, "brightness");
	if (v != cur) {
		write_backlight(dir, v);
		logline("backlight %ld set to the saved %d%% (%ld)", cur, pct, v);
	}
}

/* Where the brightness line's risk zone starts (launcher-adjustments 2.4, P-95): the percent
 * of the level under the profile's backlight_warn, with `top` as 100% (each level is a band
 * of the line, so the zone is the bands of the levels from backlight_warn up; GA36: level 8 of
 * 10 starts at 70%). -1 without backlight_warn or when it is above the top. lume-ui computes
 * the same (system::brightness_zone) for its own line and for lume-menu's. */
static long backlight_zone(const struct profile *p, long top)
{
	if (p->backlight_warn < 1 || top <= 0 || p->backlight_warn > top)
		return -1;
	return ((long)(p->backlight_warn - 1) * 100 + top / 2) / top;
}

/* One brightness step of 5% on the first backlight (the launcher's Settings use the same
 * steps and floor: never fully dark, the screen would look off). With a ceiling in the
 * profile (backlight_max) that level is 100% and nothing goes above it (GA36: above level 7
 * the panel flickers and shows broken parts, seen 2026-11-15). Then "brightness <pct>" goes to the
 * clients, also at a limit. A sysfs write is quick: done in the main process. */
static void brightness(const struct profile *p, int up)
{
	char dir[400];
	long max, cur, pct, v, floor_v;

	if (find_backlight(dir, sizeof(dir)) < 0)
		return;
	max = read_long(dir, "max_brightness");
	cur = read_long(dir, "brightness");
	if (max <= 0 || cur < 0)
		return;
	if (p->backlight_max > 0 && p->backlight_max < max)
		max = p->backlight_max;	/* the ceiling is 100% from here on */
	pct = (cur * 100 + max / 2) / max + (up ? 5 : -5);
	if (pct > 100)
		pct = 100;
	if (pct < 5)
		pct = 5;
	v = (max * pct + 50) / 100;
	/* a coarse backlight (GA36: 0-10) can round 5% back to the same level: then one level */
	if (v == cur)
		v = up ? cur + 1 : cur - 1;
	if (v > max)
		v = max;
	floor_v = (max * 5 + 50) / 100;
	if (floor_v < 1)
		floor_v = 1;
	if (v < floor_v)
		v = floor_v;
	if (v != cur)
		write_backlight(dir, v);
	pct = (v * 100 + max / 2) / max;
	brightness_save((int)pct);
	ra_level(1, pct, backlight_zone(p, max));
	send_level("brightness", pct, 1);
}

/* ---- the Fn key: gestures and chords (D1, D13) ---- */

struct chord {
	int fn_down;		/* Fn held */
	int fn_used;		/* a chord or Fn+volume happened: no gesture on release */
	int fn_held;		/* "fn_hold" went out: "fn_release" is due */
	long long fn_since;	/* when Fn went down */
	unsigned char swallow[KEY_MAX + 1];	/* keys whose repeats and release are dropped */
};

/* Milliseconds until "fn_hold" is due; -1 when no gesture is pending. */
static long long hold_due(const struct profile *p, const struct chord *c, long long now)
{
	long long left;

	if (!c->fn_down || c->fn_used || c->fn_held)
		return -1;
	left = c->fn_since + p->fn_hold_ms - now;
	return left > 0 ? left : 0;
}

/* Fn held long enough without another key: the hint of the chords (`msg`). */
static void hold_check(const struct profile *p, struct chord *c, long long now, const char *msg)
{
	if (hold_due(p, c, now) == 0) {
		c->fn_held = 1;
		send_all(msg, 1);
	}
}

/* Fn was used in a chord: the hint goes away first, and no gesture follows. */
static void fn_used(struct chord *c)
{
	c->fn_used = 1;
	if (c->fn_held) {
		c->fn_held = 0;
		send_all("fn_release", 1);
	}
}

/* The Fn key itself (it never goes out; repeats are dropped): the tap and the end of a hold. */
static void fn_key(struct chord *c, int value)
{
	if (value == 1) {
		c->fn_down = 1;
		c->fn_used = c->fn_held = 0;
		c->fn_since = now_ms();
	} else if (value == 0 && c->fn_down) {
		if (c->fn_held)
			send_all("fn_release", 1);
		else if (!c->fn_used)
			send_all("fn_tap", 1);
		c->fn_down = c->fn_used = c->fn_held = 0;
	}
}

/* Another key while the Fn rules: the repeats and release of a chord's key are swallowed, a
 * press with the Fn held is a chord (its action, or nothing for a key out of the table). 1
 * when the key was taken here. */
static int chord_key(const struct profile *p, struct chord *c, int code, int value,
		     const struct chord_entry *chords, int n, const char *hold_msg)
{
	const char *action;

	if (code < 0 || code > KEY_MAX)
		return 0;
	if (value != 1 && c->swallow[code]) {
		if (value == 0)
			c->swallow[code] = 0;
		return 1;
	}
	if (!c->fn_down || value != 1)
		return 0;
	/* hold_check runs first: a Fn held past fn_hold_ms shows the hint, then the chord takes
	 * it away */
	hold_check(p, c, now_ms(), hold_msg);
	fn_used(c);
	c->swallow[code] = 1;
	action = chord_action(chords, n, code);
	if (action)
		send_all(action, 1);
	return 1;	/* a chord out of the table is reserved: nothing */
}

/* ---- external pads (P-120): a Fn of their own on the central button ---- */

#define MAX_EXTERNALS 8
#define EXT_PHYS "lume-input/fn"	/* the phys of a clone: never taken, never hidden */
#define EXT_FF_MAX 16			/* force feedback effects a clone offers */

struct external {
	int fd;		/* the pad, grabbed; -1: a free slot */
	int out;	/* its clone (uinput; in the tests a file) */
	int ff;		/* the clone passes force feedback back to the pad */
	dev_t rdev;	/* the node (a test FIFO: its inode) */
	ino_t ino;
	char name[128];
	struct chord c;
	unsigned char down[KEY_MAX + 1];	/* keys the clone shows as held */
	int hat_out[2];	/* ABS_HAT0X/Y as the clone shows them */
	int hat_in[2];	/* their direction as read (the nav of a capture) */
	int ff_id[EXT_FF_MAX];	/* effect of the clone -> effect of the pad (-1: none) */
};

static struct external ext[MAX_EXTERNALS];
static const char *ext_dir = "/dev/input";
static int ext_test;	/* --external DIR: FIFOs and files instead of devices and uinput */
static int ext_ino = -1;	/* inotify on ext_dir */

/* The "nav" word of a key during a capture (the gamepad codes and the VM keyboard of
 * lume-ui's input.rs); NULL for a key that navigates nothing. */
static const char *nav_word(int code)
{
	switch (code) {
	case BTN_DPAD_UP: case KEY_UP: return "nav up";
	case BTN_DPAD_DOWN: case KEY_DOWN: return "nav down";
	case BTN_DPAD_LEFT: case KEY_LEFT: return "nav left";
	case BTN_DPAD_RIGHT: case KEY_RIGHT: return "nav right";
	case BTN_A: case KEY_X: return "nav a";
	case BTN_B: case KEY_Z: case KEY_ESC: case KEY_BACKSPACE: return "nav b";
	case BTN_X: case KEY_S: return "nav x";
	}
	return NULL;
}

static void capture_send(const char *msg)
{
	size_t len = strlen(msg);

	if (capture_fd >= 0 && send(capture_fd, msg, len, MSG_NOSIGNAL | MSG_DONTWAIT) != (ssize_t)len)
		logline("nav not delivered: %s", strerror(errno));
}

/* ---- the power button and the sleep protocol (device-fixes D11, lume_core::sleep) ---- */

static const char *sleep_dir = DEFAULT_SLEEP_DIR;
static unsigned int asleep_seq;
static long long asleep_since;

/* the power button: down since, the hold already sent, ignored until let go (after a resume) */
static struct {
	int down, held, ignore;
	long long since;
} pw;
static long long resumed_at = -WAKE_GUARD_MS;	/* no resume yet: no guard */

/* the wait for the answers to "suspend <seq>" (wait_seq 0: none); the clients awaited are
 * the ones connected when the notice went out */
static unsigned int wait_seq;
static long long wait_deadline;
static int waiting[MAX_CLIENTS], nwaiting, wait_answered, wait_total;

/* inotify on the sleep folder, and on its parent until the folder appears (lume-sleep
 * starts after the frontend, this daemon before it) */
static int ino_fd = -1, ino_dir_wd = -1, ino_parent_wd = -1;
static long long ino_retry_at;
static char last_phase[32];

/* A sequence number: a positive decimal integer that fits in 32 bits; 0 if it is not one. */
static unsigned int parse_seq(const char *s)
{
	size_t n = strlen(s);
	unsigned long long v;

	if (!n || n > 10 || strspn(s, "0123456789") != n)
		return 0;
	v = strtoull(s, NULL, 10);
	return v > 0xffffffffULL ? 0 : (unsigned int)v;
}

/* Text of a file as it may go in a log line: printable ASCII, the rest as '?'. */
static void log_safe(char *s)
{
	for (; *s; s++)
		if ((unsigned char)*s < 0x20 || (unsigned char)*s > 0x7e)
			*s = '?';
}

/* Creates the request `name` in the sleep folder, never twice (O_EXCL); 1 when made. Its content says
 * that a person asked: a tap cancels a sleep that waits for card 2, a request of the idle launcher
 * does not. */
static int sleep_request(const char *name)
{
	char path[512];
	int fd;

	snprintf(path, sizeof(path), "%s/%s", sleep_dir, name);
	fd = open(path, O_WRONLY | O_CREAT | O_EXCL | O_NOFOLLOW | O_CLOEXEC, 0600);
	if (fd >= 0) {
		if (write(fd, "button\n", 7) != 7)
			logline("%s request made without its origin", name);
		close(fd);
		return 1;
	}
	if (errno == EEXIST)
		logline("%s request already pending", name);
	else if (errno == ENOENT)
		logline("no sleep service (%s missing): power button request dropped", sleep_dir);
	else
		logline("power button request %s not made: %s", name, strerror(errno));
	return 0;
}

/* A gesture of the power button: the request, then the notice (only for a new request). */
static void power_gesture(const char *request, const char *notice)
{
	if (sleep_request(request))
		send_all(notice, 1);
}

/* Milliseconds until the hold is due; -1 when none is pending. */
static long long power_hold_due(long long now)
{
	long long left;

	if (!pw.down || pw.held || asleep)
		return -1;
	left = pw.since + POWER_HOLD_MS - now;
	return left > 0 ? left : 0;
}

static void power_check(long long now)
{
	if (power_hold_due(now) == 0) {
		pw.held = 1;
		power_gesture("poweroff", "power_hold");
	}
}

/* A KEY_POWER event: the tap and the hold; the button never goes out. */
static void power_key(int value)
{
	long long now = now_ms();

	if (asleep || value == 2)
		return;
	if (pw.ignore) {
		/* the press that woke the console: wait for its release; a press within the
		 * guard is that one too, a later one is new (its release was dropped asleep) */
		if (value == 0)
			pw.ignore = 0;
		if (value == 0 || now - resumed_at < WAKE_GUARD_MS)
			return;
		pw.ignore = 0;
	}
	if (value == 1) {
		pw.down = 1;
		pw.held = 0;
		pw.since = now;
		return;
	}
	if (!pw.down)
		return;
	power_check(now);	/* a release read late must not turn a hold into nothing */
	if (!pw.held && now - pw.since < POWER_TAP_MS) {
		/* a tap begun within the guard is the waking press bouncing: no request (lume-sleep
		 * drops it too); a hold still powers off */
		if (pw.since - resumed_at < WAKE_GUARD_MS)
			logline("power tap within 1 s of the resume dropped: the press that woke the console");
		else
			power_gesture("suspend", "power_tap");
	}
	pw.down = pw.held = 0;
}

/* "clients", written by rename: how the clients answered "suspend <seq>". */
static void write_clients(void)
{
	char tmp[512], path[512], line[64];
	int fd, len, ok, err = 0;

	len = snprintf(line, sizeof(line), "suspend %u %s %d/%d\n", wait_seq,
		       nwaiting ? "timeout" : "ok", wait_answered, wait_total);
	snprintf(tmp, sizeof(tmp), "%s/.clients.tmp", sleep_dir);
	snprintf(path, sizeof(path), "%s/clients", sleep_dir);
	unlink(tmp);
	fd = open(tmp, O_WRONLY | O_CREAT | O_EXCL | O_NOFOLLOW | O_CLOEXEC, 0644);
	ok = fd >= 0 && write(fd, line, (size_t)len) == len;
	if (!ok)
		err = errno;
	if (fd >= 0)
		close(fd);
	if (ok && rename(tmp, path) < 0) {
		ok = 0;
		err = errno;
	}
	if (!ok) {
		logline("clients not written: %s", strerror(err));
		unlink(tmp);
	}
}

/* The wait is over (everyone answered, the deadline, or a newer phase): "clients" goes out. */
static void reply_finish(void)
{
	if (!wait_seq)
		return;
	if (nwaiting)
		logline("suspend %u: %d of %d client(s) answered within 2 s", wait_seq, wait_answered,
			wait_total);
	write_clients();
	wait_seq = 0;
	nwaiting = 0;
}

/* `fd` is no longer awaited: it answered, or it hung up (then it does not count at all). */
static void reply_take(int fd, int answered)
{
	for (int i = 0; i < nwaiting; i++)
		if (waiting[i] == fd) {
			waiting[i] = waiting[--nwaiting];
			if (answered)
				wait_answered++;
			else
				wait_total--;
			if (!nwaiting)
				reply_finish();
			return;
		}
}

static void reply_gone(int fd)
{
	if (wait_seq)
		reply_take(fd, 0);
}

/* "suspend_ok <seq>": another sequence, a second answer or a client not asked is ignored. */
static void reply_answer(int fd, unsigned int seq)
{
	if (wait_seq && seq == wait_seq)
		reply_take(fd, 1);
}

static void reply_start(unsigned int seq)
{
	char msg[32];

	reply_finish();	/* an older wait still open answers now */
	snprintf(msg, sizeof(msg), "suspend %u", seq);
	send_all(msg, 1);
	nwaiting = 0;
	for (int i = 0; i < nclients; i++)
		if (!client_quiet[i])
			waiting[nwaiting++] = clients[i];
	wait_total = nwaiting;
	wait_answered = 0;
	wait_deadline = now_ms() + CLIENT_REPLY_MS;
	wait_seq = seq;
	if (!nwaiting)
		reply_finish();
}

/* Releases every key a device shows as held; the number released. */
static int release_held_to(int out, unsigned char *down)
{
	int released = 0;

	for (int k = 0; k <= KEY_MAX; k++)
		if (down[k]) {
			emit_to(out, down, EV_KEY, (unsigned short)k, 0);
			released++;
		}
	if (released)
		emit_to(out, down, EV_SYN, SYN_REPORT, 0);
	return released;
}

static int release_held(int out)
{
	return release_held_to(out, out_down);
}

/* Nothing stays held on an external pad's clone: its keys up and its hat centred. The number
 * of keys released. */
static int ext_release(struct external *e)
{
	int released = release_held_to(e->out, e->down), moved = 0;

	for (int a = 0; a < 2; a++)
		if (e->hat_out[a]) {
			emit_to(e->out, e->down, EV_ABS, (unsigned short)(ABS_HAT0X + a), 0);
			e->hat_out[a] = 0;
			moved = 1;
		}
	if (moved)
		emit_to(e->out, e->down, EV_SYN, SYN_REPORT, 0);
	return released;
}

/* Reads and drops everything queued on the external pads; the number of events dropped. */
static int ext_drain(void)
{
	struct input_event ev[64];
	int dropped = 0;

	for (int i = 0; i < MAX_EXTERNALS; i++) {
		ssize_t n;

		if (ext[i].fd < 0)
			continue;
		for (int k = 0; k < 256 && (n = read(ext[i].fd, ev, sizeof(ev))) > 0; k++)
			dropped += (int)((size_t)n / sizeof(ev[0]));
	}
	return dropped;
}

/* Fn back to rest; a hint on the screen goes away first. */
static void chord_reset(struct chord *c)
{
	if (c->fn_held)
		send_all("fn_release", 1);
	c->fn_down = c->fn_used = c->fn_held = 0;
	memset(c->swallow, 0, sizeof(c->swallow));
}

/* Reads and drops everything queued on the sources; the number of events dropped. */
static int drain(const struct profile *p)
{
	struct input_event ev[64];
	int dropped = 0;

	for (int s = 0; s < p->nsrc; s++) {
		ssize_t n;

		if (p->src[s].fd < 0)
			continue;
		for (int k = 0; k < 256 && (n = read(p->src[s].fd, ev, sizeof(ev))) > 0; k++)
			dropped += (int)((size_t)n / sizeof(ev[0]));
	}
	return dropped;
}

/* ---- the sticks: rest read at start (device-fixes D17, P-47 6.8) ---- */

/* The rest of each axis is read from its first samples (the median over CAL_MS, sampled with
 * EVIOCGABS every CAL_SAMPLE_MS and from the events themselves, so a source that only has
 * events works too). Until the window ends the axes are held back; nothing else waits.
 * Then every value goes out as "value - rest + centre", the centre being the middle of the
 * source's range (the DTS or the driver), with the dead zone of the profile around it. A rest
 * farther than CAL_BAND_PCT of the span from the centre is a stick held at start: that axis
 * keeps the centre of the range as its rest and a warning goes to the log. */
#define CAL_MS 150
#define CAL_FIRST_DIV 5		/* first sample after CAL_MS / this */
#define CAL_SAMPLE_MS 10
#define CAL_MAX 32
#define CAL_BAND_PCT 20		/* plausible rest: centre +- this % of the span */

static struct axis_cal {
	int min, max, centre, dz;
	int rest;
	int n, samples[CAL_MAX];
	int last, seen;
} cal[MAX_AXES];
static int cal_active;
static long long cal_until, cal_next;

static int axis_index(const struct profile *p, unsigned short code)
{
	for (int i = 0; i < p->naxes; i++)
		if (p->axes[i] == code)
			return i;
	return -1;
}

/* The range of axis i as the first source that has it reports it; 0..1023 for a test FIFO. */
static void axis_info(const struct profile *p, int i, struct input_absinfo *abs)
{
	for (int s = 0; s < p->nsrc; s++)
		if (p->src[s].fd >= 0 && !p->src[s].power &&
		    ioctl(p->src[s].fd, EVIOCGABS(p->axes[i]), abs) >= 0 && abs->maximum > abs->minimum)
			return;
	*abs = (struct input_absinfo){ .minimum = 0, .maximum = 1023 };
}

/* One value as the game gets it. */
static int cal_value(int i, int raw)
{
	const struct axis_cal *a = &cal[i];
	int v = raw - a->rest + a->centre;

	if (v < a->min)
		v = a->min;
	if (v > a->max)
		v = a->max;
	if (v - a->centre <= a->dz && a->centre - v <= a->dz)
		v = a->centre;
	return v;
}

static void cal_add(int i, int v)
{
	if (cal[i].n < CAL_MAX)
		cal[i].samples[cal[i].n++] = v;
	cal[i].last = v;
	cal[i].seen = 1;
}

static void cal_sample(const struct profile *p)
{
	for (int i = 0; i < p->naxes; i++)
		for (int s = 0; s < p->nsrc; s++) {
			struct input_absinfo abs;

			if (p->src[s].fd < 0 || p->src[s].power ||
			    ioctl(p->src[s].fd, EVIOCGABS(p->axes[i]), &abs) < 0 || abs.maximum <= abs.minimum)
				continue;
			cal_add(i, abs.value);
			break;
		}
}

static const char *axis_name(int code)
{
	/* code_name() would find KEY_ESC for ABS_Y: only the ABS_ names count here */
	for (size_t i = 0; i < ARRAY_SIZE(NAMES); i++)
		if (NAMES[i].code == code && !strncmp(NAMES[i].name, "ABS_", 4))
			return NAMES[i].name;
	return "ABS_?";
}

static void cal_finish(const struct profile *p, int out)
{
	int sent = 0;

	cal_active = 0;
	for (int i = 0; i < p->naxes; i++) {
		struct axis_cal *a = &cal[i];
		int m = 0, band = (a->max - a->min) * CAL_BAND_PCT / 100;

		if (!a->n) {
			logline("%s: no sample at start, rest is the centre %d", axis_name(p->axes[i]), a->centre);
			continue;
		}
		for (int k = 1; k < a->n; k++)	/* insertion sort, the median is in the middle */
			for (int j = k; j > 0 && a->samples[j - 1] > a->samples[j]; j--) {
				int t = a->samples[j];

				a->samples[j] = a->samples[j - 1];
				a->samples[j - 1] = t;
			}
		m = a->samples[a->n / 2];
		if (m < a->centre - band || m > a->centre + band) {
			logline("warning: %s rest %d is outside %d..%d (stick held at start?), using the centre %d",
				axis_name(p->axes[i]), m, a->centre - band, a->centre + band, a->centre);
			a->rest = a->centre;
		} else {
			a->rest = m;
			logline("%s rest %d, centre %d (%d sample(s))", axis_name(p->axes[i]), m, a->centre,
				a->n);
		}
	}
	/* the sticks as they are now, held back until here; asleep, the resume sends them */
	for (int i = 0; i < p->naxes && !asleep; i++)
		if (cal[i].seen) {
			emit(out, EV_ABS, p->axes[i], cal_value(i, cal[i].last));
			sent = 1;
		}
	if (sent)
		emit(out, EV_SYN, SYN_REPORT, 0);
}

static void cal_start(const struct profile *p)
{
	const char *env = getenv("LUME_INPUT_CAL_MS");	/* the tests; 0 is no window */
	int ms = env ? atoi(env) : CAL_MS;
	long long now = now_ms();

	for (int i = 0; i < p->naxes; i++) {
		struct input_absinfo abs;

		axis_info(p, i, &abs);
		memset(&cal[i], 0, sizeof(cal[i]));
		cal[i].min = abs.minimum;
		cal[i].max = abs.maximum;
		cal[i].centre = cal[i].rest = (abs.minimum + abs.maximum) / 2;
		cal[i].dz = p->has_deadzone ? (abs.maximum - abs.minimum) * p->deadzone_pct / 100 : abs.flat;
	}
	if (ms <= 0 || !p->naxes)
		return;
	cal_active = 1;
	cal_until = now + ms;
	cal_next = now + ms / CAL_FIRST_DIV;
}

static void cal_tick(const struct profile *p, int out, long long now)
{
	if (!cal_active)
		return;
	if (now >= cal_until) {
		cal_finish(p, out);
		return;
	}
	if (now >= cal_next) {
		cal_sample(p);
		cal_next = now + CAL_SAMPLE_MS;
	}
}

/* The sticks as they are now (the moves made asleep were dropped, and the kernel only
 * reports changes); a source that cannot tell (a test FIFO) is skipped. */
static void sync_axes(const struct profile *p, int out)
{
	int sent = 0;

	for (int i = 0; i < p->naxes; i++)
		for (int s = 0; s < p->nsrc; s++) {
			struct input_absinfo abs;

			if (p->src[s].fd < 0 || p->src[s].power ||
			    ioctl(p->src[s].fd, EVIOCGABS(p->axes[i]), &abs) < 0 || abs.maximum <= abs.minimum)
				continue;
			emit(out, EV_ABS, p->axes[i], cal_value(i, abs.value));
			sent = 1;
			break;
		}
	if (sent)
		emit(out, EV_SYN, SYN_REPORT, 0);
}

/* May the power button be down right now? The key state of each power source; one that
 * cannot tell (a test FIFO) counts as down. */
static int power_maybe_down(const struct profile *p)
{
	for (int s = 0; s < p->nsrc; s++) {
		unsigned char bits[KEY_MAX / 8 + 1];

		if (!p->src[s].power || p->src[s].fd < 0)
			continue;
		memset(bits, 0, sizeof(bits));
		if (ioctl(p->src[s].fd, EVIOCGKEY(sizeof(bits)), bits) < 0 ||
		    (bits[KEY_POWER / 8] & (1 << (KEY_POWER % 8))))
			return 1;
	}
	return 0;
}

/* "phase suspend <seq>": tell the clients and stop forwarding. */
static void sleep_begin(unsigned int seq, struct chord *c)
{
	chord_reset(c);
	for (int i = 0; i < MAX_EXTERNALS; i++)
		if (ext[i].fd >= 0)
			chord_reset(&ext[i].c);
	pw.down = pw.held = pw.ignore = 0;
	asleep = 1;
	asleep_seq = seq;
	asleep_since = now_ms();
	reply_start(seq);
}

/* "phase resume <seq>" (or the input coming back on its own): drop the queued input,
 * release the held keys, then tell the clients. */
static void sleep_end(unsigned int seq, const struct profile *p, struct chord *c, int out)
{
	char msg[32];
	int dropped, released;

	reply_finish();
	dropped = drain(p) + ext_drain();
	released = release_held(out) + gptk_release();
	if (tap_code >= 0 && tap_keys)
		keys_emit((unsigned short)tap_code, 0);
	tap_code = -1;	/* released above */
	sync_axes(p, out);
	chord_reset(c);
	for (int i = 0; i < MAX_EXTERNALS; i++)
		if (ext[i].fd >= 0) {
			released += ext_release(&ext[i]);
			chord_reset(&ext[i].c);
		}
	pw.down = pw.held = 0;
	pw.ignore = power_maybe_down(p);
	resumed_at = now_ms();
	if (capture_fd >= 0)
		capture_seen = resumed_at;	/* the menu could not renew it asleep */
	asleep = 0;
	logline("resume %u: %d queued event(s) dropped, %d key(s) released", seq, dropped, released);
	snprintf(msg, sizeof(msg), "resume %u", seq);
	send_all(msg, 1);
}

/* Reads "phase" (root's only; the owner of the daemon in the tests). */
static void read_phase(const struct profile *p, struct chord *c, int out)
{
	char path[512], buf[32], *word, *rest;
	struct stat st = { 0 };
	unsigned int seq = 0;
	ssize_t n;
	int fd;

	snprintf(path, sizeof(path), "%s/phase", sleep_dir);
	fd = open(path, O_RDONLY | O_NOFOLLOW | O_NONBLOCK | O_CLOEXEC);
	if (fd < 0)
		return;
	if (fstat(fd, &st) < 0 || !S_ISREG(st.st_mode) || (st.st_uid != 0 && st.st_uid != geteuid())) {
		close(fd);
		logline("phase not trusted (owner %u)", (unsigned int)st.st_uid);
		return;
	}
	n = read(fd, buf, sizeof(buf) - 1);
	close(fd);
	if (n <= 0)
		return;
	buf[n] = 0;
	word = trim(buf);
	if (!strcmp(word, last_phase))
		return;	/* the same phase seen twice (written, then renamed) */
	snprintf(last_phase, sizeof(last_phase), "%s", word);
	rest = strchr(word, ' ');
	if (rest) {
		*rest++ = 0;
		seq = parse_seq(trim(rest));
	}
	if (seq && !strcmp(word, "suspend")) {
		sleep_begin(seq, c);
	} else if (seq && !strcmp(word, "resume")) {
		sleep_end(seq, p, c, out);
	} else if (seq && (!strcmp(word, "wait") || !strcmp(word, "stay"))) {
		/* the sleep comes when card 2 is free, or a tap cancelled it: the clients say so, nothing
		 * else changes */
		char msg[32];

		snprintf(msg, sizeof(msg), "%s %u", word, seq);
		send_all(msg, 1);
	} else {
		char shown[32];

		snprintf(shown, sizeof(shown), "%s", last_phase);
		log_safe(shown);
		logline("bad phase \"%s\"", shown);
	}
}

/* Watches the sleep folder (or its parent until the folder appears). */
static void sleep_watch(void)
{
	char parent[512], *slash;

	if (ino_fd < 0)
		ino_fd = inotify_init1(IN_NONBLOCK | IN_CLOEXEC);
	if (ino_fd < 0)
		return;
	if (ino_parent_wd < 0) {
		snprintf(parent, sizeof(parent), "%s", sleep_dir);
		slash = strrchr(parent, '/');
		if (!slash)
			snprintf(parent, sizeof(parent), ".");
		else if (slash == parent)
			slash[1] = 0;
		else
			*slash = 0;
		ino_parent_wd = inotify_add_watch(ino_fd, parent, IN_CREATE | IN_MOVED_TO | IN_ONLYDIR);
	}
	if (ino_dir_wd < 0) {
		ino_dir_wd = inotify_add_watch(ino_fd, sleep_dir, IN_CLOSE_WRITE | IN_MOVED_TO |
					       IN_DELETE_SELF | IN_MOVE_SELF | IN_ONLYDIR);
		if (ino_dir_wd >= 0)
			last_phase[0] = 0;	/* a phase left there before is not acted on */
	}
	if (ino_dir_wd < 0 && ino_parent_wd < 0)
		ino_retry_at = now_ms() + WATCH_RETRY_MS;
}

/* ---- the brightness changes in the events log (P-95) ----
 *
 * The Fn + volume keys and the launcher's Settings save the brightness by renaming a file over
 * brightness_file(), and nothing else does (the idle dimming saves nothing): the renames are the
 * user's changes, wherever they come from. The steps of one gesture make one line, written
 * BRIGHT_QUIET_MS after the last one: the level before and after it, and the temperature, the
 * battery and the time since the start at its first step, when the user saw what made them
 * change it. The line goes to the RAM buffer of the events (docs/LOGS.md), never to the card. */
#define BRIGHT_QUIET_MS 3000

static int bright_wd = -1;
static long bright_level = -1;		/* the raw level the user has now */
static long bright_from, bright_low, bright_high;	/* of the open gesture */
static long long bright_due;		/* when the open gesture ends (0: none is open) */
static char bright_state[160];		/* the console at its first step */

/* The raw level of the saved brightness, and the level that is 100%; -1 without one. */
static long bright_saved(const struct profile *p, long *top)
{
	char dir[400];
	int pct = brightness_read();

	if (pct < 0 || find_backlight(dir, sizeof(dir)) < 0)
		return -1;
	*top = read_long(dir, "max_brightness");
	if (p->backlight_max > 0 && p->backlight_max < *top)
		*top = p->backlight_max;
	return *top > 0 ? backlight_raw(*top, pct) : -1;
}

static void read_word(const char *dir, const char *name, char *out, size_t size)
{
	char path[600];
	FILE *f;

	out[0] = 0;
	snprintf(path, sizeof(path), "%s/%s", dir, name);
	f = fopen(path, "re");
	if (!f)
		return;
	if (fgets(out, (int)size, f))
		out[strcspn(out, " \n")] = 0;
	else
		out[0] = 0;
	fclose(f);
}

/* "cpu=66.2C battery=3.98V current=-410mA charger=off up=42min"; what cannot be read is "?". */
static void bright_console(char *out, size_t size)
{
	const char *sys = getenv("LUME_INPUT_SYS");
	char root[300], dir[600], word[32], temp[24] = "?", volt[24] = "?", cur[24] = "?";
	const char *charger = "?";
	struct timespec up;
	struct dirent *e;
	long v;
	DIR *d;

	snprintf(root, sizeof(root), "%s/class/thermal", sys ? sys : "/sys");
	d = opendir(root);
	while (d && (e = readdir(d))) {
		if (strncmp(e->d_name, "thermal_zone", 12))
			continue;
		snprintf(dir, sizeof(dir), "%s/%s", root, e->d_name);
		read_word(dir, "type", word, sizeof(word));
		/* cpu-thermal (GA36), soc-thermal (R36S) */
		v = strstr(word, "cpu") || strstr(word, "soc") ? read_long(dir, "temp") : -1;
		if (v >= 0)
			snprintf(temp, sizeof(temp), "%.1fC", (double)v / 1000);
	}
	if (d)
		closedir(d);
	snprintf(root, sizeof(root), "%s/class/power_supply", sys ? sys : "/sys");
	d = opendir(root);
	while (d && (e = readdir(d))) {
		if (e->d_name[0] == '.')
			continue;
		snprintf(dir, sizeof(dir), "%s/%s", root, e->d_name);
		read_word(dir, "type", word, sizeof(word));
		if (strcmp(word, "Battery")) {
			v = read_long(dir, "online");
			if (v > 0)
				charger = "on";
			else if (v == 0 && *charger == '?')
				charger = "off";
			continue;
		}
		/* the RK817 of the R36S has only the averages */
		read_word(dir, "voltage_now", word, sizeof(word));
		if (!*word)
			read_word(dir, "voltage_avg", word, sizeof(word));
		if (*word)
			snprintf(volt, sizeof(volt), "%.2fV", (double)strtol(word, NULL, 10) / 1e6);
		read_word(dir, "current_now", word, sizeof(word));
		if (!*word)
			read_word(dir, "current_avg", word, sizeof(word));
		if (*word)
			snprintf(cur, sizeof(cur), "%ldmA", strtol(word, NULL, 10) / 1000);
	}
	if (d)
		closedir(d);
	clock_gettime(CLOCK_BOOTTIME, &up);
	snprintf(out, size, "cpu=%s battery=%s current=%s charger=%s up=%ldmin", temp, volt, cur, charger,
		 (long)(up.tv_sec / 60));
}

/* One line of the events log, as `event` of logs.sh writes it. */
static void event_line(const char *category, const char *detail)
{
	const char *logs = getenv("LUME_INPUT_LOGS");
	char path[600], boot[32], when[32], line[400];
	time_t now = time(NULL);
	struct tm tm;
	mode_t mask;
	int fd, len;

	if (!logs)
		logs = "/run/lume/logs";
	read_word(logs, "boot-n", boot, sizeof(boot));
	localtime_r(&now, &tm);
	strftime(when, sizeof(when), "%Y-%m-%dT%H:%M:%S", &tm);
	len = snprintf(line, sizeof(line), "%s %s %s OK %s\n", when, *boot ? boot : "0", category, detail);
	snprintf(path, sizeof(path), "%s/events.pending", logs);
	/* the programs of the game user append to it too */
	mask = umask(0);
	fd = open(path, O_WRONLY | O_CREAT | O_APPEND | O_CLOEXEC, 0666);
	umask(mask);
	if (fd < 0)
		return;
	if (write(fd, line, (size_t)len) != len)
		logline("event not written: %s", strerror(errno));
	close(fd);
}

/* Follows the saved brightness from the level of now on. A new card has no folder yet. */
static void bright_watch(const struct profile *p)
{
	char dir[512], *slash;
	long top;

	bright_level = bright_saved(p, &top);
	if (bright_level < 0 && find_backlight(dir, sizeof(dir)) == 0)
		bright_level = read_long(dir, "brightness");
	snprintf(dir, sizeof(dir), "%s", brightness_file());
	slash = strrchr(dir, '/');
	if (ino_fd < 0 || !slash)
		return;
	*slash = 0;
	mkdir(dir, 0755);
	bright_wd = inotify_add_watch(ino_fd, dir, IN_MOVED_TO | IN_ONLYDIR);
}

/* The saved brightness was written again: a step of a gesture, when the level is another. */
static void bright_step(const struct profile *p)
{
	long top, v = bright_saved(p, &top);

	if (v < 0 || (v == bright_level && !bright_due))
		return;
	if (!bright_due) {
		bright_from = bright_low = bright_high = bright_level;
		bright_console(bright_state, sizeof(bright_state));
	}
	if (v < bright_low)
		bright_low = v;
	if (v > bright_high)
		bright_high = v;
	bright_level = v;
	bright_due = now_ms() + BRIGHT_QUIET_MS;
}

/* The gesture is over: its line. The lowest and the highest level when it went past both ends. */
static void bright_end(const struct profile *p)
{
	char detail[320], past[64] = "";
	long top = 0, low = bright_from < bright_level ? bright_from : bright_level;
	long high = bright_from < bright_level ? bright_level : bright_from;

	bright_due = 0;
	bright_saved(p, &top);
	if (bright_low < low)
		snprintf(past, sizeof(past), " low=%ld", bright_low);
	if (bright_high > high)
		snprintf(past + strlen(past), sizeof(past) - strlen(past), " high=%ld", bright_high);
	snprintf(detail, sizeof(detail), "brightness %ld -> %ld of %ld%s %s", bright_from, bright_level, top, past,
		 bright_state);
	event_line("display", detail);
}

static void sleep_events(const struct profile *p, struct chord *c, int out)
{
	char buf[4096] __attribute__((aligned(__alignof__(struct inotify_event))));
	const char *base = strrchr(sleep_dir, '/');
	int phase = 0, appeared = 0, gone = 0, bright = 0;
	ssize_t n;

	base = base ? base + 1 : sleep_dir;
	while ((n = read(ino_fd, buf, sizeof(buf))) > 0) {
		for (char *at = buf; at < buf + n;) {
			const struct inotify_event *ev = (const struct inotify_event *)(void *)at;

			at += sizeof(*ev) + ev->len;
			if (ino_dir_wd >= 0 && ev->wd == ino_dir_wd) {
				if (ev->mask & (IN_DELETE_SELF | IN_MOVE_SELF | IN_IGNORED))
					gone = 1;
				else if (ev->len && !strcmp(ev->name, "phase"))
					phase = 1;
			} else if (ino_parent_wd >= 0 && ev->wd == ino_parent_wd && ev->len &&
				   !strcmp(ev->name, base)) {
				appeared = 1;
			} else if (bright_wd >= 0 && ev->wd == bright_wd && ev->len &&
				   !strcmp(ev->name, strrchr(brightness_file(), '/') + 1)) {
				bright = 1;
			}
		}
	}
	if (bright)
		bright_step(p);
	if (gone) {
		inotify_rm_watch(ino_fd, ino_dir_wd);
		ino_dir_wd = -1;
		phase = 0;
		appeared = 1;	/* it may be there again already */
		if (asleep) {
			logline("sleep folder gone while asleep: input back");
			sleep_end(asleep_seq, p, c, out);
		}
	}
	if (appeared)
		sleep_watch();
	if (phase)
		read_phase(p, c, out);
}

/* ---- the gptokeyb role (game-experience-tuning 18.3a, D18-a) ----
 *
 * The PortMaster scripts start "$GPTOKEYB <app> -c <port>.gptk &" so a game that only reads
 * the keyboard and the mouse can be played with the pad. On Lume that command is the small
 * client gptokeyb (gptk.c): it reads the .gptk file as the game user and hands its lines to
 * this daemon over the input socket ("gptk_begin", "gptk_line <line>"..., "gptk_on [kill]
 * [hotkey=<button>]"). From then on, while that client stays connected, the buttons and the
 * sticks of the built-in pad also go out as keys and mouse moves on a keyboard of their own
 * ("Lume gptokeyb", created then); the pad itself still reaches the game, as with gptokeyb,
 * which never grabbed it. The client going away (pm_finish, the end of the port, the cgroup
 * kill), "gptk_off" or a newer client loading its own mapping drops it: the held keys are
 * let go and the keyboard is destroyed. The Fn, its chords, the volume and power keys are
 * taken before this point and are never mapped; a capture (the Lume menu) and the sleep let
 * go of everything here too.
 *
 * Supported of the .gptk format (our own parser of the "<button> = <value>" lines of
 * gptokeyb, GPL-2.0, by its documentation; no code of it): the buttons back, start, a, b,
 * x, y, l1, l2, l3, r1, r2, r3, up, down, left, right, the hotkey combos a_hk..r2_hk, the
 * sticks left_analog_* and right_analog_* as keys or as the mouse (mouse_movement_up), the
 * d-pad as the mouse, mouse_left / mouse_right / mouse_middle, add_alt / add_ctrl /
 * add_shift, mouse_slow, deadzone, deadzone_x, deadzone_y, deadzone_mode (default or any
 * scaled mode), deadzone_scale, mouse_scale, mouse_delay (deadzone_delay), dpad_mouse_step,
 * mouse_slow_scale; the hotkey (back by default, or l3) is held back until it is let go
 * without a combo; with kill mode, hotkey+start ends the app the client named (D19-d), or is
 * the system quit (the same as Fn+Start) when no app was named. The mapping works on the
 * board's own codes, before the persona's translation, so it is the same with the persona on.
 * Not supported (ignored): "repeat", the guide button (it is the Fn), analog triggers (the
 * consoles' L2/R2 are buttons), the text input modes, the xbox360 mode, external pads. */

#define GPTK_NAME "Lume gptokeyb"
#define GPTK_MOD_ALT 1
#define GPTK_MOD_CTRL 2
#define GPTK_MOD_SHIFT 4

enum {
	G_BACK, G_START, G_GUIDE, G_A, G_B, G_X, G_Y, G_L1, G_L2, G_L3, G_R1, G_R2, G_R3,
	G_UP, G_DOWN, G_LEFT, G_RIGHT,
	G_LA_UP, G_LA_DOWN, G_LA_LEFT, G_LA_RIGHT, G_RA_UP, G_RA_DOWN, G_RA_LEFT, G_RA_RIGHT,
	G_A_HK, G_B_HK, G_X_HK, G_Y_HK, G_L1_HK, G_L2_HK, G_R1_HK, G_R2_HK,
	G_SLOTS
};

static const char *const GPTK_SLOT[G_SLOTS] = {
	"back", "start", "guide", "a", "b", "x", "y", "l1", "l2", "l3", "r1", "r2", "r3",
	"up", "down", "left", "right",
	"left_analog_up", "left_analog_down", "left_analog_left", "left_analog_right",
	"right_analog_up", "right_analog_down", "right_analog_left", "right_analog_right",
	"a_hk", "b_hk", "x_hk", "y_hk", "l1_hk", "l2_hk", "r1_hk", "r2_hk",
};

/* the key names of the .gptk values (lowercase, as gptokeyb writes them) */
static const struct code_name GPTK_KEYS[] = {
	{ "up", KEY_UP }, { "down", KEY_DOWN }, { "left", KEY_LEFT }, { "right", KEY_RIGHT },
	{ "mouse_left", BTN_LEFT }, { "mouse_right", BTN_RIGHT }, { "mouse_middle", BTN_MIDDLE },
	{ "space", KEY_SPACE }, { "esc", KEY_ESC }, { "end", KEY_END }, { "home", KEY_HOME },
	{ "shift", KEY_LEFTSHIFT }, { "leftshift", KEY_LEFTSHIFT }, { "rightshift", KEY_RIGHTSHIFT },
	{ "ctrl", KEY_LEFTCTRL }, { "leftctrl", KEY_LEFTCTRL }, { "rightctrl", KEY_RIGHTCTRL },
	{ "alt", KEY_LEFTALT }, { "leftalt", KEY_LEFTALT }, { "rightalt", KEY_RIGHTALT },
	{ "backspace", KEY_BACKSPACE }, { "enter", KEY_ENTER }, { "pageup", KEY_PAGEUP },
	{ "pagedown", KEY_PAGEDOWN }, { "insert", KEY_INSERT }, { "delete", KEY_DELETE },
	{ "capslock", KEY_CAPSLOCK }, { "tab", KEY_TAB }, { "pause", KEY_PAUSE }, { "menu", KEY_MENU },
	{ "a", KEY_A }, { "b", KEY_B }, { "c", KEY_C }, { "d", KEY_D }, { "e", KEY_E }, { "f", KEY_F },
	{ "g", KEY_G }, { "h", KEY_H }, { "i", KEY_I }, { "j", KEY_J }, { "k", KEY_K }, { "l", KEY_L },
	{ "m", KEY_M }, { "n", KEY_N }, { "o", KEY_O }, { "p", KEY_P }, { "q", KEY_Q }, { "r", KEY_R },
	{ "s", KEY_S }, { "t", KEY_T }, { "u", KEY_U }, { "v", KEY_V }, { "w", KEY_W }, { "x", KEY_X },
	{ "y", KEY_Y }, { "z", KEY_Z },
	{ "0", KEY_0 }, { "1", KEY_1 }, { "2", KEY_2 }, { "3", KEY_3 }, { "4", KEY_4 },
	{ "5", KEY_5 }, { "6", KEY_6 }, { "7", KEY_7 }, { "8", KEY_8 }, { "9", KEY_9 },
	{ "numpad0", KEY_KP0 }, { "numpad1", KEY_KP1 }, { "numpad2", KEY_KP2 }, { "numpad3", KEY_KP3 },
	{ "numpad4", KEY_KP4 }, { "numpad5", KEY_KP5 }, { "numpad6", KEY_KP6 }, { "numpad7", KEY_KP7 },
	{ "numpad8", KEY_KP8 }, { "numpad9", KEY_KP9 }, { "numpad*", KEY_KPASTERISK },
	{ "numpad/", KEY_KPSLASH }, { "numpad+", KEY_KPPLUS }, { "numpad-", KEY_KPMINUS },
	{ "numpad,", KEY_KPCOMMA }, { "numpad.", KEY_KPDOT }, { "numpadenter", KEY_KPENTER },
	{ "f1", KEY_F1 }, { "f2", KEY_F2 }, { "f3", KEY_F3 }, { "f4", KEY_F4 }, { "f5", KEY_F5 },
	{ "f6", KEY_F6 }, { "f7", KEY_F7 }, { "f8", KEY_F8 }, { "f9", KEY_F9 }, { "f10", KEY_F10 },
	{ "f11", KEY_F11 }, { "f12", KEY_F12 },
	/* symbols: the key that types them on a US layout (the shift is not added) */
	{ "@", KEY_2 }, { "#", KEY_3 }, { "%", KEY_5 }, { "&", KEY_7 }, { "*", KEY_8 },
	{ "-", KEY_MINUS }, { "+", KEY_EQUAL }, { "(", KEY_9 }, { ")", KEY_0 }, { "!", KEY_1 },
	{ "\"", KEY_APOSTROPHE }, { "'", KEY_APOSTROPHE }, { ":", KEY_SEMICOLON },
	{ ";", KEY_SEMICOLON }, { "/", KEY_SLASH }, { "?", KEY_SLASH }, { ".", KEY_DOT },
	{ ",", KEY_COMMA }, { "~", KEY_GRAVE }, { "`", KEY_GRAVE }, { "|", KEY_BACKSLASH },
	{ "{", KEY_LEFTBRACE }, { "}", KEY_RIGHTBRACE }, { "$", KEY_4 }, { "^", KEY_6 },
	{ "_", KEY_MINUS }, { "=", KEY_EQUAL }, { "[", KEY_LEFTBRACE }, { "]", KEY_RIGHTBRACE },
	{ "\\", KEY_BACKSLASH }, { "<", KEY_COMMA }, { ">", KEY_DOT },
};

struct gptk_cfg {
	short key[G_SLOTS];
	unsigned char mod[G_SLOTS];
	int stick_mouse[2];	/* the left / right stick moves the mouse */
	int dpad_mouse;
	int slow_slot;		/* the button of mouse_slow, -1 none */
	int deadzone, deadzone_x, deadzone_y, deadzone_scale, scaled;
	int mouse_scale, mouse_delay, dpad_step, slow_scale;
	int kill;		/* hotkey + start is the quit */
	int hotkey;		/* slot of the hotkey (back by default), -1 none */
	int lines, ignored;
};

static struct gptk_cfg gptk_stage, gptk;
static int gptk_stage_fd = -1;	/* the client whose lines are being read */
static int gptk_fd = -1;	/* the client whose mapping is on (-1: none) */
static int gptk_out = -1;	/* its keyboard (uinput; in the tests a file) */
static unsigned char gptk_down[KEY_MAX + 1];
static const char *test_out_path;	/* --test OUT: the keyboard goes to OUT.gptk */
static struct {
	int pressed[G_SLOTS];	/* per button slot: the slot whose key went out, -1 none */
	int hk_down, hk_combo, start_down, start_combo, slow;
	int dpad[4];
	int axis[4];		/* ABS_X, ABS_Y, ABS_RX, ABS_RY as -32768..32767 */
	int dir[2][4];		/* a stick as keys: up, down, left, right held */
	long long mouse_next;
} gst;

static void gptk_defaults(struct gptk_cfg *g)
{
	static const struct { int slot; short key; } DEF[] = {
		{ G_BACK, KEY_ESC }, { G_START, KEY_ENTER }, { G_GUIDE, KEY_ENTER }, { G_A, KEY_X },
		{ G_B, KEY_Z }, { G_X, KEY_C }, { G_Y, KEY_A }, { G_L1, KEY_RIGHTSHIFT },
		{ G_L2, KEY_HOME }, { G_L3, BTN_LEFT }, { G_R1, KEY_LEFTSHIFT }, { G_R2, KEY_END },
		{ G_R3, BTN_RIGHT }, { G_UP, KEY_UP }, { G_DOWN, KEY_DOWN }, { G_LEFT, KEY_LEFT },
		{ G_RIGHT, KEY_RIGHT }, { G_LA_UP, KEY_W }, { G_LA_DOWN, KEY_S }, { G_LA_LEFT, KEY_A },
		{ G_LA_RIGHT, KEY_D }, { G_RA_UP, KEY_END }, { G_RA_DOWN, KEY_HOME },
		{ G_RA_LEFT, KEY_LEFT }, { G_RA_RIGHT, KEY_RIGHT }, { G_A_HK, KEY_ENTER },
		{ G_B_HK, KEY_ESC }, { G_X_HK, KEY_C }, { G_Y_HK, KEY_A }, { G_L1_HK, KEY_ESC },
		{ G_L2_HK, KEY_HOME }, { G_R1_HK, KEY_ENTER }, { G_R2_HK, KEY_END },
	};

	memset(g, 0, sizeof(*g));
	for (size_t i = 0; i < ARRAY_SIZE(DEF); i++)
		g->key[DEF[i].slot] = DEF[i].key;
	g->slow_slot = -1;
	g->deadzone = g->deadzone_x = g->deadzone_y = 15000;
	g->deadzone_scale = 512;
	g->mouse_scale = 512;
	g->mouse_delay = 16;
	g->dpad_step = 5;
	g->slow_scale = 50;
	g->hotkey = G_BACK;
}

static int gptk_slot(const char *name)
{
	for (int i = 0; i < G_SLOTS; i++)
		if (!strcmp(GPTK_SLOT[i], name))
			return i;
	return -1;
}

static int gptk_keycode(const char *name)
{
	for (size_t i = 0; i < ARRAY_SIZE(GPTK_KEYS); i++)
		if (!strcmp(GPTK_KEYS[i].name, name))
			return GPTK_KEYS[i].code;
	return 0;
}

static int clamp_int(int v, int lo, int hi)
{
	return v < lo ? lo : v > hi ? hi : v;
}

/* One "<name> = <value>" line of a .gptk (only the first word of the value counts, as in
 * gptokeyb); comments, section headers and anything not understood are skipped. */
static void gptk_line(struct gptk_cfg *g, char *line)
{
	char *eq, *name, *value, *end;
	int s, v;

	line = trim(line);
	if (!*line || *line == '#' || *line == '[')
		return;
	g->lines++;
	eq = strchr(line, '=');
	if (!eq) {
		g->ignored++;
		return;
	}
	*eq = 0;
	name = trim(line);
	value = trim(eq + 1);
	for (end = value; *end && !isspace((unsigned char)*end); end++)
		;
	*end = 0;
	if (*value == '"' && value[1] && value[strlen(value) - 1] == '"' && strlen(value) > 2) {
		value[strlen(value) - 1] = 0;	/* a quoted value of gptokeyb2 */
		value++;
	}
	v = atoi(value);
	if (!strcmp(name, "deadzone"))
		g->deadzone = clamp_int(v, 0, 32767);
	else if (!strcmp(name, "deadzone_x"))
		g->deadzone_x = clamp_int(v, 0, 32767);
	else if (!strcmp(name, "deadzone_y"))
		g->deadzone_y = clamp_int(v, 0, 32767);
	else if (!strcmp(name, "deadzone_scale"))
		g->deadzone_scale = clamp_int(v, 0, 4096);
	else if (!strcmp(name, "deadzone_mode"))
		g->scaled = strcmp(value, "default") != 0 && *value;
	else if (!strcmp(name, "mouse_scale"))
		g->mouse_scale = clamp_int(v, 1, 65536);
	else if (!strcmp(name, "mouse_delay") || !strcmp(name, "deadzone_delay"))
		g->mouse_delay = clamp_int(v, 1, 1000);
	else if (!strcmp(name, "dpad_mouse_step"))
		g->dpad_step = clamp_int(v, 0, 1000);
	else if (!strcmp(name, "mouse_slow_scale"))
		g->slow_scale = clamp_int(v, 1, 100);
	else if ((s = gptk_slot(name)) < 0)
		g->ignored++;	/* deadzone_triggers, repeat_delay, gptokeyb2 words... */
	else if (!strcmp(value, "add_alt"))
		g->mod[s] |= GPTK_MOD_ALT;
	else if (!strcmp(value, "add_ctrl"))
		g->mod[s] |= GPTK_MOD_CTRL;
	else if (!strcmp(value, "add_shift"))
		g->mod[s] |= GPTK_MOD_SHIFT;
	else if (!strcmp(value, "repeat"))
		g->ignored++;
	else if (!strcmp(value, "mouse_slow")) {
		g->key[s] = 0;
		g->slow_slot = s;
	} else if (!strncmp(value, "mouse_movement_", 15)) {
		/* only the "up" line of a stick or the d-pad turns it into the mouse */
		if (s == G_UP)
			g->dpad_mouse = 1;
		else if (s == G_LA_UP)
			g->stick_mouse[0] = 1;
		else if (s == G_RA_UP)
			g->stick_mouse[1] = 1;
		g->key[s] = 0;
	} else
		g->key[s] = (short)gptk_keycode(value);	/* unknown or "\"": unassigned */
}

/* The keyboard of a mapping: the keys of the value names, three mouse buttons, X and Y. */
static int gptk_create(const struct profile *p)
{
	struct uinput_setup setup;
	int fd;

	if (test_out_path) {
		char path[512];

		snprintf(path, sizeof(path), "%s.gptk", test_out_path);
		return open(path, O_WRONLY | O_CREAT | O_APPEND | O_CLOEXEC, 0644);
	}
	fd = open("/dev/uinput", O_WRONLY | O_NONBLOCK | O_CLOEXEC);
	if (fd < 0)
		return -1;
	ioctl(fd, UI_SET_EVBIT, EV_SYN);
	ioctl(fd, UI_SET_EVBIT, EV_KEY);
	ioctl(fd, UI_SET_EVBIT, EV_REL);
	ioctl(fd, UI_SET_RELBIT, REL_X);
	ioctl(fd, UI_SET_RELBIT, REL_Y);
	for (size_t i = 0; i < ARRAY_SIZE(GPTK_KEYS); i++)
		ioctl(fd, UI_SET_KEYBIT, GPTK_KEYS[i].code);
	ioctl(fd, UI_SET_KEYBIT, KEY_LEFTALT);
	ioctl(fd, UI_SET_KEYBIT, KEY_LEFTCTRL);
	ioctl(fd, UI_SET_KEYBIT, KEY_LEFTSHIFT);
	memset(&setup, 0, sizeof(setup));
	setup.id.bustype = BUS_VIRTUAL;
	setup.id.vendor = p->vendor;
	setup.id.product = 0x6b62;	/* "kb" */
	setup.id.version = 1;
	snprintf(setup.name, sizeof(setup.name), "%s", GPTK_NAME);
	if (ioctl(fd, UI_DEV_SETUP, &setup) < 0 || ioctl(fd, UI_DEV_CREATE) < 0) {
		close(fd);
		return -1;
	}
	return fd;
}

static void gptk_emit(unsigned short type, unsigned short code, int value)
{
	if (gptk_out >= 0)
		emit_to(gptk_out, gptk_down, type, code, value);
}

/* The key of a slot pressed (1) or let go (0), with its modifiers around it. */
static void gptk_key(int slot, int value)
{
	static const struct { unsigned char bit; unsigned short code; } MODS[] = {
		{ GPTK_MOD_CTRL, KEY_LEFTCTRL }, { GPTK_MOD_ALT, KEY_LEFTALT },
		{ GPTK_MOD_SHIFT, KEY_LEFTSHIFT },
	};
	int key = gptk.key[slot];

	if (key <= 0 || key > KEY_MAX)
		return;
	if (value) {
		for (size_t i = 0; i < ARRAY_SIZE(MODS); i++)
			if (gptk.mod[slot] & MODS[i].bit)
				gptk_emit(EV_KEY, MODS[i].code, 1);
		gptk_emit(EV_KEY, (unsigned short)key, 1);
	} else {
		gptk_emit(EV_KEY, (unsigned short)key, 0);
		for (size_t i = 0; i < ARRAY_SIZE(MODS); i++)
			if (gptk.mod[slot] & MODS[i].bit)
				gptk_emit(EV_KEY, MODS[i].code, 0);
	}
	gptk_emit(EV_SYN, SYN_REPORT, 0);
}

/* Nothing stays held on the keyboard, the sticks and the combos back at rest. */
static int gptk_release(void)
{
	int released = 0;

	if (gptk_out >= 0)
		released = release_held_to(gptk_out, gptk_down);
	memset(&gst, 0, sizeof(gst));
	for (int i = 0; i < G_SLOTS; i++)
		gst.pressed[i] = -1;
	return released;
}

static void gptk_drop(const char *why)
{
	int released;

	if (gptk_fd < 0)
		return;
	released = gptk_release();
	if (gptk_out >= 0) {
		if (!test_out_path)
			ioctl(gptk_out, UI_DEV_DESTROY);
		close(gptk_out);
	}
	gptk_out = gptk_fd = -1;
	logline("gptokeyb mapping off (%s, %d key(s) released)", why, released);
}

/* A client hung up: its mapping (or the lines it was sending) goes with it. */
static void gptk_gone(int fd)
{
	if (fd == gptk_stage_fd)
		gptk_stage_fd = -1;
	if (fd == gptk_fd)
		gptk_drop("client gone");
}

static void gptk_on(const struct profile *p, int fd, char *opts)
{
	char *w, *save = NULL;

	if (gptk_stage_fd != fd) {
		logline("gptokeyb mapping refused: no gptk_begin from this client");
		return;
	}
	for (w = strtok_r(opts, " ", &save); w; w = strtok_r(NULL, " ", &save)) {
		if (!strcmp(w, "kill"))
			gptk_stage.kill = 1;
		else if (!strcmp(w, "kill=app"))
			gptk_stage.kill = 2;
		else if (!strncmp(w, "hotkey=", 7))
			gptk_stage.hotkey = !strcmp(w + 7, "back") ? G_BACK : !strcmp(w + 7, "l3") ? G_L3 : -1;
	}
	if (gptk_fd >= 0 && gptk_fd != fd) {
		const char *msg = "gptk_replaced";

		if (send(gptk_fd, msg, strlen(msg), MSG_NOSIGNAL | MSG_DONTWAIT) < 0)
			logline("gptk_replaced not delivered: %s", strerror(errno));
		gptk_drop("replaced by a newer one");
	} else if (gptk_fd == fd) {
		gptk_drop("loaded again");
	}
	gptk = gptk_stage;
	gptk_stage_fd = -1;
	if (gptk.dpad_mouse)
		gptk.key[G_UP] = gptk.key[G_DOWN] = gptk.key[G_LEFT] = gptk.key[G_RIGHT] = 0;
	if (gptk.stick_mouse[0])
		gptk.stick_mouse[1] = 0;	/* both: the left one, as gptokeyb */
	memset(gptk_down, 0, sizeof(gptk_down));
	gptk_out = gptk_create(p);
	if (gptk_out < 0) {
		logline("gptokeyb mapping refused: no keyboard (%s)", strerror(errno));
		return;
	}
	gptk_fd = fd;
	gptk_release();
	logline("gptokeyb mapping on (%d line(s), %d ignored, kill %s, hotkey %s)", gptk.lines,
		gptk.ignored, gptk.kill == 2 ? "app" : gptk.kill ? "on" : "off",
		gptk.hotkey == G_BACK ? "back" : gptk.hotkey == G_L3 ? "l3" : "none");
}

/* The slot of a button of the virtual gamepad (output codes); -1 for any other key. */
static int gptk_button_slot(int code)
{
	switch (code) {
	case BTN_A: return G_A;
	case BTN_B: return G_B;
	case BTN_X: return G_X;
	case BTN_Y: return G_Y;
	case BTN_TL: return G_L1;
	case BTN_TR: return G_R1;
	case BTN_TL2: return G_L2;
	case BTN_TR2: return G_R2;
	case BTN_SELECT: return G_BACK;
	case BTN_START: return G_START;
	case BTN_THUMBL: return G_L3;
	case BTN_THUMBR: return G_R3;
	case BTN_DPAD_UP: return G_UP;
	case BTN_DPAD_DOWN: return G_DOWN;
	case BTN_DPAD_LEFT: return G_LEFT;
	case BTN_DPAD_RIGHT: return G_RIGHT;
	}
	return -1;
}

static int gptk_hk_slot(int s)
{
	switch (s) {
	case G_A: return G_A_HK;
	case G_B: return G_B_HK;
	case G_X: return G_X_HK;
	case G_Y: return G_Y_HK;
	case G_L1: return G_L1_HK;
	case G_L2: return G_L2_HK;
	case G_R1: return G_R1_HK;
	case G_R2: return G_R2_HK;
	}
	return -1;
}

/* Hotkey + start in kill mode. With the app named (D19-d, as gptokeyb's -1/-k/-sudokill): the
 * client ends that app only ("gptk_kill": SIGTERM, 3 s, SIGKILL) and the port's script goes
 * on, its cleanup included. Without a name: the quit of the system (lume-run ends the port's
 * cgroup, as Fn+Start does). */
static void gptk_kill(void)
{
	gst.hk_combo = gst.start_combo = 1;
	if (gptk.kill == 2) {
		const char *msg = "gptk_kill";

		logline("gptokeyb hotkey+start: the port's app is ended");
		if (send(gptk_fd, msg, strlen(msg), MSG_NOSIGNAL | MSG_DONTWAIT) < 0)
			logline("gptk_kill not delivered: %s", strerror(errno));
		return;
	}
	logline("gptokeyb hotkey+start: quit");
	send_all("quit", 1);
}

/* A button of the virtual gamepad while a mapping is on (it still goes to the pad too). */
static void gptk_button(int code, int value)
{
	int s = gptk_button_slot(code), hk;

	if (gptk_fd < 0 || s < 0 || value == 2)
		return;
	if (gptk.dpad_mouse && s >= G_UP && s <= G_RIGHT) {
		gst.dpad[s - G_UP] = value != 0;
		return;
	}
	if (s == gptk.slow_slot) {
		gst.slow = value != 0;
		return;
	}
	if (s == gptk.hotkey) {
		/* held back: a combo, or its own key (pressed and let go) when let go alone */
		if (value) {
			gst.hk_down = 1;
			gst.hk_combo = 0;
			if (gptk.kill && gst.start_down)
				gptk_kill();
		} else if (gst.hk_down) {
			gst.hk_down = 0;
			if (!gst.hk_combo) {
				gptk_key(s, 1);
				gptk_key(s, 0);
			}
			gst.hk_combo = 0;
		}
		return;
	}
	if (s == G_START && gptk.kill) {
		if (value) {
			gst.start_down = 1;
			gst.start_combo = 0;
			if (gst.hk_down)
				gptk_kill();
		} else if (gst.start_down) {
			gst.start_down = 0;
			if (!gst.start_combo) {
				gptk_key(s, 1);
				gptk_key(s, 0);
			}
			gst.start_combo = 0;
		}
		return;
	}
	if (value) {
		int use = s;

		hk = gptk_hk_slot(s);
		if (gst.hk_down && hk >= 0) {
			use = hk;	/* hotkey + button: the _hk key (or nothing) */
			gst.hk_combo = 1;
		}
		if (gst.pressed[s] >= 0)
			gptk_key(gst.pressed[s], 0);
		gst.pressed[s] = use;
		gptk_key(use, 1);
	} else if (gst.pressed[s] >= 0) {
		gptk_key(gst.pressed[s], 0);
		gst.pressed[s] = -1;
	}
}

/* An axis of the virtual gamepad as the game got it (axis i of the profile). */
static void gptk_axis(const struct profile *p, int i, int value)
{
	const struct axis_cal *a = &cal[i];
	int half = (a->max - a->min) / 2, k, stick, *dir;
	long long v;

	if (gptk_fd < 0 || half <= 0)
		return;
	switch (p->axes[i]) {
	case ABS_X: k = 0; break;
	case ABS_Y: k = 1; break;
	case ABS_RX: k = 2; break;
	case ABS_RY: k = 3; break;
	default: return;
	}
	v = (long long)(value - a->centre) * 32767 / half;
	gst.axis[k] = (int)(v < -32768 ? -32768 : v > 32767 ? 32767 : v);
	stick = k / 2;
	if (gptk.stick_mouse[stick])
		return;	/* the mouse timer reads it */
	dir = gst.dir[stick];
	{
		int x = gst.axis[stick * 2], y = gst.axis[stick * 2 + 1], dz = gptk.deadzone;
		int want[4] = { y < -dz, y > dz, x < -dz, x > dz };
		int base = stick ? G_RA_UP : G_LA_UP;

		for (int d = 0; d < 4; d++)
			if (want[d] != dir[d]) {
				dir[d] = want[d];
				gptk_key(base + d, want[d]);
			}
	}
}

static long long isqrt_ll(long long n)
{
	long long r = 0, b = 1LL << 40;

	while (b > n)
		b >>= 2;
	while (b) {
		if (n >= r + b) {
			n -= r + b;
			r = (r >> 1) + b;
		} else {
			r >>= 1;
		}
		b >>= 2;
	}
	return r;
}

/* The mouse move of one tick (dx, dy); 0 when nothing moves it. */
static int gptk_mouse(int *dx, int *dy)
{
	int stick = gptk.stick_mouse[0] ? 0 : gptk.stick_mouse[1] ? 1 : -1;

	*dx = *dy = 0;
	if (gptk_fd < 0 || capture_fd >= 0 || asleep)
		return 0;
	if (stick >= 0) {
		long long x = gst.axis[stick * 2], y = gst.axis[stick * 2 + 1];

		if (gptk.scaled) {
			long long mag = isqrt_ll(x * x + y * y), dz = gptk.deadzone;

			if (mag > dz && mag > 0 && dz < 32768) {
				*dx = (int)(x * (mag - dz) * gptk.deadzone_scale / (mag * (32768 - dz)));
				*dy = (int)(y * (mag - dz) * gptk.deadzone_scale / (mag * (32768 - dz)));
			}
		} else {
			*dx = (int)((x > -gptk.deadzone_x && x < gptk.deadzone_x ? 0 : x) / gptk.mouse_scale);
			*dy = (int)((y > -gptk.deadzone_y && y < gptk.deadzone_y ? 0 : y) / gptk.mouse_scale);
		}
	}
	if (gptk.dpad_mouse) {
		*dx += (gst.dpad[3] - gst.dpad[2]) * gptk.dpad_step;
		*dy += (gst.dpad[1] - gst.dpad[0]) * gptk.dpad_step;
	}
	if (gst.slow) {
		*dx = *dx * gptk.slow_scale / 100;
		*dy = *dy * gptk.slow_scale / 100;
	}
	return *dx || *dy;
}

/* Milliseconds until the next mouse move; -1 when the mouse is still. */
static long long gptk_mouse_due(long long now)
{
	int dx, dy;

	if (!gptk_mouse(&dx, &dy))
		return -1;
	return gst.mouse_next > now ? gst.mouse_next - now : 0;
}

static void gptk_mouse_tick(long long now)
{
	int dx, dy;

	if (!gptk_mouse(&dx, &dy) || now < gst.mouse_next)
		return;
	if (dx)
		gptk_emit(EV_REL, REL_X, dx);
	if (dy)
		gptk_emit(EV_REL, REL_Y, dy);
	gptk_emit(EV_SYN, SYN_REPORT, 0);
	gst.mouse_next = now + gptk.mouse_delay;
}

static void key_event(const struct profile *p, struct chord *c, int out, int code, int value)
{
	if (code == KEY_POWER) {
		power_key(value);
		return;
	}
	if (code == KEY_VOLUMEUP || code == KEY_VOLUMEDOWN) {
		if (value != 1)
			return;
		if (c->fn_down) {
			/* Fn+volume: the backlight */
			fn_used(c);
			brightness(p, code == KEY_VOLUMEUP);
		} else {
			volume(p, code == KEY_VOLUMEUP);
		}
		return;
	}
	if (p->fn >= 0 && code == p->fn) {
		fn_key(c, value);
		return;
	}
	if (chord_key(p, c, code, value, p->chords, p->nchords, p->hold_msg))
		return;
	if (capture_fd >= 0) {
		/* D11: nothing reaches the game; the menu gets the navigation */
		const char *nav = nav_word(code);

		if (nav && value != 0)
			capture_send(nav);
		return;
	}
	gptk_button(code, value);	/* a mapping of a port (18.3a): keys too, the pad as ever */
	if (value != 1 && code <= KEY_MAX && !out_down[code])
		return;	/* the repeat or release of a press the game never got (asleep, a capture) */
	emit(out, EV_KEY, code, value);
}

/* ---- the ArkOS persona (game-experience-tuning D19, task 18.7a) ----
 *
 * Ports made or tested on ArkOS, dArkOS and their derivatives (AmberELEC, ROCKNIX, arkos4clone
 * on the RK3326) expect the built-in pad of the R36S as those systems publish it: the
 * "GO-Super Gamepad" of the odroidgo3-joypad driver. While a port runs, lume-input publishes
 * the pad exactly so, on both consoles (D19-a, D19-b), and the board's own pad ("R36S
 * Gamepad", "GA36-MB Gamepad") is gone meanwhile; RetroArch, lume-ui and the boot never see
 * the persona. The values, from the official sources, no factory card read:
 *  - name "GO-Super Gamepad", product 0x1100, version 0x0100: the joypad node of the R36S DTS
 *    of dArkOS for the clones (djparentx/dArkOSen-R36S, rk3326-r36s-linux.dts: joypad-name,
 *    joypad-product, joypad-revision);
 *  - BUS_HOST (0x19) and vendor 0x484B: odroidgo3-joypad.c (AmberELEC/kernel_rg351,
 *    joypad_input_setup: input->id.bustype, input->id.vendor);
 *  - the keys: the linux,code of each button of that DTS (A is BTN_EAST, B BTN_SOUTH, X
 *    BTN_NORTH, Y BTN_WEST, L1/R1/L2/R2 BTN_TL..BTN_TR2, the d-pad BTN_DPAD_*, F1..F5 =
 *    Select, Start, L3, R3 and the guide BTN_TRIGGER_HAPPY1..5), and nothing else (no KEY_*);
 *  - the sticks ABS_X, ABS_Y, ABS_RX, ABS_RY from -1800 to 1800 (ADC_MAX_VOLTAGE / 2 times
 *    button-adc-scale 2), fuzz and flat 32 (button-adc-fuzz, button-adc-flat), no hat;
 *  - phys "odroidgo3-joypad/input0" (DRV_NAME"/input0"); the udev rule gives the node the
 *    link /dev/input/by-path/platform-odroidgo3-joypad-event-joystick the ports look for;
 *  - PortMaster's gamecontrollerdb.txt line for it: GUID 190000004b4800000011000000010000.
 * Not copied: the rumble (EV_FF; the R36S has no motor, and a game's upload would wait on
 * the daemon) and the guide reaching the games: F5 is the Fn of the console, the system's
 * button, so BTN_TRIGGER_HAPPY5 is declared (the SDL indices stay those of ArkOS) and never
 * pressed by the pad; only a runner's action taps it ("tap BTN_MODE", psp-n64-portmaster D9:
 * Fn+B opens PPSSPP's menu, which the guide does).
 *
 * Everything before the output keeps the board's own codes (the Fn and its chords, the
 * volume, the power, a capture, the sleep, the gptokeyb role): only what goes out to the
 * virtual gamepad is translated (emit_to), by the button's label, the same on both consoles.
 * The external pads keep their own identity: ArkOS has only the built-in pad, and a pad
 * plugged into it shows up as itself, which the clones already are.
 *
 * The switch: the port runner (port-run, through lume-persona) connects, sends
 * "persona arkos" and gets "persona_on arkos" once the persona exists; then it execs the
 * port with that connection still open, so it lasts while any process of the port holds it.
 * The last holder gone (the script's end, the cgroup killed, a crash), "persona off" or this
 * daemon's end bring the board's pad back: nothing can leave the persona on. The connection
 * is never written to again (client_quiet). A newer port's connection takes the persona over
 * from an older one still closing. */

#define PERSONA_NAME "GO-Super Gamepad"
#define PERSONA_PHYS "odroidgo3-joypad/input0"
#define PERSONA_VENDOR 0x484b
#define PERSONA_PRODUCT 0x1100
#define PERSONA_VERSION 0x0100
#define PERSONA_ABS_MAX 1800
#define PERSONA_FUZZ 32
#define PERSONA_FLAT 32

/* the board's code (the label) -> the persona's code */
static const struct keymap PERSONA_KEYS[] = {
	{ BTN_A, BTN_EAST }, { BTN_B, BTN_SOUTH }, { BTN_X, BTN_NORTH }, { BTN_Y, BTN_WEST },
	{ BTN_TL, BTN_TL }, { BTN_TR, BTN_TR }, { BTN_TL2, BTN_TL2 }, { BTN_TR2, BTN_TR2 },
	{ BTN_DPAD_UP, BTN_DPAD_UP }, { BTN_DPAD_DOWN, BTN_DPAD_DOWN },
	{ BTN_DPAD_LEFT, BTN_DPAD_LEFT }, { BTN_DPAD_RIGHT, BTN_DPAD_RIGHT },
	{ BTN_SELECT, BTN_TRIGGER_HAPPY1 }, { BTN_START, BTN_TRIGGER_HAPPY2 },
	{ BTN_THUMBL, BTN_TRIGGER_HAPPY3 }, { BTN_THUMBR, BTN_TRIGGER_HAPPY4 },
	{ BTN_MODE, BTN_TRIGGER_HAPPY5 },
};
static const unsigned short PERSONA_AXES[] = { ABS_X, ABS_Y, ABS_RX, ABS_RY };

/* 1 when the board's button `code` has a button of the persona (a client may tap it) */
static int persona_button(int code)
{
	for (size_t i = 0; i < ARRAY_SIZE(PERSONA_KEYS); i++)
		if (PERSONA_KEYS[i].from == code)
			return 1;
	return 0;
}

/* An event of the virtual gamepad as the persona sends it; 0 when the persona has no such
 * key or axis (it is dropped). The sticks: the calibrated value of the board's range, scaled
 * around its centre to -1800..1800. */
static int persona_event(struct input_event *ev)
{
	if (ev->type == EV_KEY) {
		for (size_t i = 0; i < ARRAY_SIZE(PERSONA_KEYS); i++)
			if (PERSONA_KEYS[i].from == ev->code) {
				ev->code = PERSONA_KEYS[i].to;
				return 1;
			}
		return 0;
	}
	if (ev->type == EV_ABS) {
		int i = prof ? axis_index(prof, ev->code) : -1, half;
		long long v;

		if (i < 0)
			return 0;
		half = (cal[i].max - cal[i].min) / 2;
		if (half <= 0)
			return 0;
		v = (long long)(ev->value - cal[i].centre) * PERSONA_ABS_MAX / half;
		ev->value = (int)(v < -PERSONA_ABS_MAX ? -PERSONA_ABS_MAX : v > PERSONA_ABS_MAX ? PERSONA_ABS_MAX : v);
		return 1;
	}
	return 1;	/* EV_SYN */
}

/* The persona's device: uinput, or in the tests OUT.persona with OUT.persona.dev telling
 * what a real one would declare. */
static int persona_create(void)
{
	struct uinput_setup setup;
	int fd;

	if (test_out_path) {
		char path[512];
		FILE *f;

		snprintf(path, sizeof(path), "%s.persona.dev", test_out_path);
		f = fopen(path, "we");
		if (!f)
			return -1;
		fprintf(f, "name %s\nid 0x%x 0x%x 0x%x 0x%x\nphys %s\n", PERSONA_NAME, BUS_HOST,
			PERSONA_VENDOR, PERSONA_PRODUCT, PERSONA_VERSION, PERSONA_PHYS);
		for (size_t i = 0; i < ARRAY_SIZE(PERSONA_KEYS); i++)
			fprintf(f, "key 0x%x\n", PERSONA_KEYS[i].to);
		for (size_t i = 0; i < ARRAY_SIZE(PERSONA_AXES); i++)
			fprintf(f, "abs 0x%x %d %d %d %d\n", PERSONA_AXES[i], -PERSONA_ABS_MAX,
				PERSONA_ABS_MAX, PERSONA_FUZZ, PERSONA_FLAT);
		fclose(f);
		snprintf(path, sizeof(path), "%s.persona", test_out_path);
		return open(path, O_WRONLY | O_CREAT | O_APPEND | O_CLOEXEC, 0644);
	}
	fd = open("/dev/uinput", O_WRONLY | O_NONBLOCK | O_CLOEXEC);
	if (fd < 0)
		return -1;
	ioctl(fd, UI_SET_EVBIT, EV_SYN);
	ioctl(fd, UI_SET_EVBIT, EV_KEY);
	for (size_t i = 0; i < ARRAY_SIZE(PERSONA_KEYS); i++)
		ioctl(fd, UI_SET_KEYBIT, PERSONA_KEYS[i].to);
	ioctl(fd, UI_SET_EVBIT, EV_ABS);
	for (size_t i = 0; i < ARRAY_SIZE(PERSONA_AXES); i++) {
		struct uinput_abs_setup abs = {
			.code = PERSONA_AXES[i],
			.absinfo = { .minimum = -PERSONA_ABS_MAX, .maximum = PERSONA_ABS_MAX,
				     .fuzz = PERSONA_FUZZ, .flat = PERSONA_FLAT },
		};

		ioctl(fd, UI_ABS_SETUP, &abs);
	}
	ioctl(fd, UI_SET_PHYS, PERSONA_PHYS);
	memset(&setup, 0, sizeof(setup));
	setup.id.bustype = BUS_HOST;
	setup.id.vendor = PERSONA_VENDOR;
	setup.id.product = PERSONA_PRODUCT;
	setup.id.version = PERSONA_VERSION;
	snprintf(setup.name, sizeof(setup.name), "%s", PERSONA_NAME);
	if (ioctl(fd, UI_DEV_SETUP, &setup) < 0 || ioctl(fd, UI_DEV_CREATE) < 0) {
		close(fd);
		return -1;
	}
	return fd;
}

/* "Lume Keys" (psp-n64-portmaster 2.16): a keyboard with the keys a client may tap, published
 * next to the persona, so a runner's key action (PPSSPP's save state on F2, load on F4) reaches
 * a game that runs under the persona, which has no keys (ArkOS's pad has none). Nothing but a
 * tap ever goes out on it. In the tests: OUT.keys, with OUT.keys.dev listing the keys. */
#define KEYS_NAME "Lume Keys"

static int keys_create(void)
{
	struct uinput_setup setup;
	int fd;

	if (test_out_path) {
		char path[512];
		FILE *f;

		snprintf(path, sizeof(path), "%s.keys.dev", test_out_path);
		f = fopen(path, "we");
		if (!f)
			return -1;
		fprintf(f, "name %s\n", KEYS_NAME);
		for (size_t i = 0; i < ARRAY_SIZE(NAMES); i++)
			if (tappable(NAMES[i].code))
				fprintf(f, "key 0x%x\n", NAMES[i].code);
		fclose(f);
		snprintf(path, sizeof(path), "%s.keys", test_out_path);
		return open(path, O_WRONLY | O_CREAT | O_APPEND | O_CLOEXEC, 0644);
	}
	fd = open("/dev/uinput", O_WRONLY | O_NONBLOCK | O_CLOEXEC);
	if (fd < 0)
		return -1;
	ioctl(fd, UI_SET_EVBIT, EV_SYN);
	ioctl(fd, UI_SET_EVBIT, EV_KEY);
	for (size_t i = 0; i < ARRAY_SIZE(NAMES); i++)
		if (tappable(NAMES[i].code))
			ioctl(fd, UI_SET_KEYBIT, NAMES[i].code);
	memset(&setup, 0, sizeof(setup));
	setup.id.bustype = BUS_VIRTUAL;
	snprintf(setup.name, sizeof(setup.name), "%s", KEYS_NAME);
	if (ioctl(fd, UI_DEV_SETUP, &setup) < 0 || ioctl(fd, UI_DEV_CREATE) < 0) {
		close(fd);
		return -1;
	}
	return fd;
}

static void keys_emit(unsigned short code, int value)
{
	struct input_event ev[2] = {
		{ .type = EV_KEY, .code = code, .value = value },
		{ .type = EV_SYN, .code = SYN_REPORT, .value = 0 },
	};

	if (keys_fd >= 0 && write(keys_fd, ev, sizeof(ev)) != (ssize_t)sizeof(ev))
		return;	/* a full uinput queue drops the events, like the kernel would */
}

/* The keyboard follows the persona: made when it goes on, removed (a held key with it) when
 * it goes off. A keyboard that could not be made only costs the key actions. */
static void keys_switch(int on)
{
	if (on && keys_fd < 0) {
		keys_fd = keys_create();
		logline(keys_fd >= 0 ? "\"%s\" published for the key actions"
				     : "\"%s\" not published: no key actions under the persona", KEYS_NAME);
	} else if (!on && keys_fd >= 0) {
		if (tap_code >= 0 && tap_keys)
			tap_code = -1;	/* the device goes away with its held key */
		if (!test_out_path)
			ioctl(keys_fd, UI_DEV_DESTROY);
		close(keys_fd);
		keys_fd = -1;
	}
}

/* The board's source nodes hidden from the port while the persona is on (1) and given their
 * mode back after (0). The grab keeps their events from anyone else, but a game still lists
 * them: SDL counts the raw "GA36-MB Gamepad" as joystick 0, and a port that opens only the
 * first controller (Apotris) gets a silent pad instead of the persona. ArkOS has only the
 * GO-Super pad, so the persona is the only pad a port must see. Only root (this daemon, which
 * holds the nodes open) can open them meanwhile. */
static mode_t src_mode[MAX_SOURCES];
static int src_hidden;

static void sources_hide(int hide)
{
	struct stat st;
	int n = 0;

	if (test_out_path || !prof || hide == src_hidden)
		return;
	for (int s = 0; s < prof->nsrc; s++) {
		int fd = prof->src[s].fd;

		if (fd < 0)
			continue;
		if (hide) {
			if (fstat(fd, &st) < 0 || !S_ISCHR(st.st_mode)) {
				src_mode[s] = 0;
				continue;
			}
			src_mode[s] = st.st_mode & 07777;
			if (fchmod(fd, src_mode[s] & 0700) == 0)
				n++;
		} else if (src_mode[s] && fchmod(fd, src_mode[s]) == 0) {
			n++;
		}
	}
	src_hidden = hide;
	logline("board source(s) %s: %d", hide ? "hidden from the port" : "shown again", n);
}

/* Publishes the persona (1) or the board's pad (0) in place of the other, under the same
 * descriptor: the new device is made first, so a failure keeps the old one (the console never
 * stays without a pad). Nothing stays held on the old one; the sticks are sent as they are. */
static int pad_switch(int to)
{
	int fd, old, released;

	if (to == persona_on)
		return 0;
	fd = to ? persona_create()
		: test_out_path ? open(test_out_path, O_WRONLY | O_APPEND | O_CLOEXEC) : create_device(prof);
	old = fd >= 0 ? fcntl(pad_out, F_DUPFD_CLOEXEC, 0) : -1;
	if (fd < 0 || old < 0) {
		logline("persona %s: no %s device (%s)", to ? "on refused" : "off failed",
			to ? "persona" : "board", strerror(errno));
		if (fd >= 0) {
			if (!test_out_path)
				ioctl(fd, UI_DEV_DESTROY);
			close(fd);
		}
		return -1;
	}
	released = release_held(pad_out);
	if (tap_code >= 0 && tap_keys)
		keys_emit((unsigned short)tap_code, 0);
	tap_code = -1;	/* released above */
	if (dup3(fd, pad_out, O_CLOEXEC) < 0) {
		/* the old pad stays as it was */
		logline("persona: dup3 failed (%s)", strerror(errno));
		if (!test_out_path)
			ioctl(fd, UI_DEV_DESTROY);
		close(fd);
		close(old);
		return -1;
	}
	/* the same descriptor is the new device now: the old one goes away */
	if (!test_out_path)
		ioctl(old, UI_DEV_DESTROY);
	close(old);
	close(fd);
	persona_on = to;
	sources_hide(to);
	keys_switch(to);
	sync_axes(prof, pad_out);
	logline("persona %s (\"%s\" published, %d key(s) released)", to ? "arkos on" : "off",
		to ? PERSONA_NAME : prof->name, released);
	return 0;
}

static void persona_reply(int fd, const char *msg)
{
	if (send(fd, msg, strlen(msg), MSG_NOSIGNAL | MSG_DONTWAIT) < 0)
		logline("%s not delivered: %s", msg, strerror(errno));
}

/* "persona arkos" from a port's runner: the client is quiet from now on (whatever the
 * answer, it execs the port and never reads again). */
static void persona_ask(int fd, const char *name)
{
	int slot = client_slot(fd);

	if (slot >= 0)
		client_quiet[slot] = 1;
	reply_gone(fd);		/* a sleep notice it got does not wait for it */
	if (strcmp(name, "arkos") != 0 || prof->passthrough) {
		/* the vm keyboard has no pad to dress */
		logline("persona \"%.32s\" refused", name);
		persona_reply(fd, "persona_refused");
		return;
	}
	if (!persona_on && pad_switch(1) < 0) {
		persona_reply(fd, "persona_refused");
		return;
	}
	if (persona_fd >= 0 && persona_fd != fd)
		logline("persona arkos kept: a newer port holds it");
	persona_fd = fd;
	persona_reply(fd, "persona_on arkos");
}

/* The holder of the persona hung up or asked "persona off": the board's pad comes back. */
static void persona_end(const char *why)
{
	persona_fd = -1;
	if (!persona_on)
		return;
	logline("persona arkos ends (%s)", why);
	if (pad_switch(0) < 0)
		logline("warning: the board's pad could not come back; the persona stays");
}

static void persona_gone(int fd)
{
	if (fd == persona_fd)
		persona_end("client gone");
}

/* ---- the client messages: tap and capture (D2, D11) ---- */

static void capture_start(int fd, int out)
{
	int released;

	capture_seen = now_ms();
	if (capture_fd == fd)
		return;	/* the renewal of every second */
	/* nothing stays held in the game, on any pad nor on the keyboard of a port */
	released = release_held(out) + gptk_release();
	for (int i = 0; i < MAX_EXTERNALS; i++)
		if (ext[i].fd >= 0)
			released += ext_release(&ext[i]);
	capture_fd = fd;
	logline("capture on (%d key(s) released)", released);
}

static void client_message(const struct profile *p, int fd, char *msg, int out)
{
	char *m = trim(msg);
	int code;

	if (fd == capture_fd)
		capture_seen = now_ms();
	if (!strcmp(m, "gptk_begin")) {
		gptk_defaults(&gptk_stage);
		gptk_stage_fd = fd;
	} else if (!strncmp(m, "gptk_line ", 10)) {
		if (fd == gptk_stage_fd)
			gptk_line(&gptk_stage, m + 10);
	} else if (!strcmp(m, "gptk_on") || !strncmp(m, "gptk_on ", 8)) {
		gptk_on(p, fd, m + 7);
	} else if (!strcmp(m, "gptk_off")) {
		if (fd == gptk_fd)
			gptk_drop("asked");
	} else if (!strcmp(m, "persona off")) {
		if (fd == persona_fd)
			persona_end("asked");
	} else if (!strncmp(m, "persona ", 8)) {
		persona_ask(fd, trim(m + 8));
	} else if (!strcmp(m, "capture on")) {
		capture_start(fd, out);
	} else if (!strcmp(m, "capture off")) {
		if (fd == capture_fd)
			capture_end("asked");
	} else if (!strncmp(m, "suspend_ok ", 11)) {
		reply_answer(fd, parse_seq(trim(m + 11)));
	} else if (!strncmp(m, "tap ", 4)) {
		if (asleep)
			return;	/* D11: nothing reaches the game until the resume */
		const char *name = trim(m + 4);
		int pad = !strncmp(name, "BTN_", 4);

		code = parse_code(name);
		/* a keyboard key of the table: on the virtual pad, or with the persona on (ArkOS's
		 * pad has no keys) on "Lume Keys" (psp-n64-portmaster 2.16, PPSSPP's save state);
		 * a pad button (psp-n64-portmaster D9, the runner action pad:BTN_MODE that opens
		 * PPSSPP's menu) only with the persona on and only one it has, by the board's code:
		 * emit() gives it the persona's code (BTN_MODE goes out as its guide) */
		if (code < 0 || (pad ? !persona_on || !persona_button(code)
				     : strncmp(name, "KEY_", 4) || !tappable(code) ||
				       (persona_on && keys_fd < 0))) {
			logline("tap refused: \"%s\"", m + 4);
			return;
		}
		if (tap_code >= 0) {
			if (tap_keys)
				keys_emit((unsigned short)tap_code, 0);
			else
				emit_key(out, (unsigned short)tap_code, 0);
		}
		tap_keys = !pad && persona_on;
		if (tap_keys)
			keys_emit((unsigned short)code, 1);
		else
			emit_key(out, (unsigned short)code, 1);
		tap_code = code;
		tap_at = now_ms() + TAP_MS;
	}
	/* anything else: a newer client, ignored */
}

/* The timers of the loop: fn_hold, the power hold, the release of a tap, the idle end of a
 * capture, the deadline of the clients' answers, a suspension without resume, the watch of
 * the sleep folder, the end of a brightness gesture. */
static void timers(const struct profile *p, struct chord *c, int out)
{
	long long now = now_ms();

	hold_check(p, c, now, p->hold_msg);
	for (int i = 0; i < MAX_EXTERNALS; i++)
		if (ext[i].fd >= 0)
			hold_check(p, &ext[i].c, now, p->ext_hold_msg);
	power_check(now);
	cal_tick(p, out, now);
	if (wait_seq && now >= wait_deadline)
		reply_finish();
	if (asleep && now - asleep_since >= SLEEP_STUCK_MS) {
		logline("no resume within %d s of suspend %u: input back", SLEEP_STUCK_MS / 1000, asleep_seq);
		sleep_end(asleep_seq, p, c, out);
	}
	if (ino_dir_wd < 0 && ino_parent_wd < 0 && now >= ino_retry_at)
		sleep_watch();
	if (bright_due && now >= bright_due)
		bright_end(p);
	if (tap_code >= 0 && now >= tap_at) {
		if (tap_keys)
			keys_emit((unsigned short)tap_code, 0);
		else
			emit_key(out, (unsigned short)tap_code, 0);
		tap_code = -1;
	}
	if (capture_fd >= 0 && now - capture_seen >= CAPTURE_IDLE_MS)
		capture_end("no message in 2 s");
	gptk_mouse_tick(now);
}

/* The poll timeout in ms (-1: none) for the next timer. */
static int next_timer(const struct profile *p, const struct chord *c, int base)
{
	long long now = now_ms(), t = base, d;

	d = hold_due(p, c, now);
	if (d >= 0 && (t < 0 || d < t))
		t = d;
	for (int i = 0; i < MAX_EXTERNALS; i++) {
		d = ext[i].fd >= 0 ? hold_due(p, &ext[i].c, now) : -1;
		if (d >= 0 && (t < 0 || d < t))
			t = d;
	}
	if (tap_code >= 0) {
		d = tap_at > now ? tap_at - now : 0;
		if (t < 0 || d < t)
			t = d;
	}
	if (capture_fd >= 0) {
		d = capture_seen + CAPTURE_IDLE_MS - now;
		d = d > 0 ? d : 0;
		if (t < 0 || d < t)
			t = d;
	}
	d = power_hold_due(now);
	if (d >= 0 && (t < 0 || d < t))
		t = d;
	if (cal_active) {
		d = (cal_next < cal_until ? cal_next : cal_until) - now;
		d = d > 0 ? d : 0;
		if (t < 0 || d < t)
			t = d;
	}
	if (wait_seq) {
		d = wait_deadline > now ? wait_deadline - now : 0;
		if (t < 0 || d < t)
			t = d;
	}
	if (asleep) {
		d = asleep_since + SLEEP_STUCK_MS - now;
		d = d > 0 ? d : 0;
		if (t < 0 || d < t)
			t = d;
	}
	if (ino_dir_wd < 0 && ino_parent_wd < 0) {
		d = ino_retry_at > now ? ino_retry_at - now : 0;
		if (t < 0 || d < t)
			t = d;
	}
	if (bright_due) {
		d = bright_due > now ? bright_due - now : 0;
		if (t < 0 || d < t)
			t = d;
	}
	d = gptk_mouse_due(now);
	if (d >= 0 && (t < 0 || d < t))
		t = d;
	return (int)t;
}

/* Forward the events of one source; -1 when the device is gone (or a file ended). */
static int forward(const struct profile *p, struct chord *c, const struct source *src, int out)
{
	struct input_event ev[64];
	ssize_t n = read(src->fd, ev, sizeof(ev));

	if (n < 0)
		return errno == EAGAIN || errno == EINTR ? 0 : -1;
	if (n == 0)
		return -1;
	if (asleep)
		return 0;	/* D11: read and dropped until the resume */
	for (size_t i = 0; i < (size_t)n / sizeof(ev[0]); i++) {
		int code;

		if (src->power) {
			/* only the button: its SYN and anything else never reach the game */
			if (ev[i].type == EV_KEY && ev[i].code == KEY_POWER)
				key_event(p, c, out, KEY_POWER, ev[i].value);
			continue;
		}
		switch (ev[i].type) {
		case EV_KEY:
			code = map_key(p, ev[i].code);
			if (code >= 0)
				key_event(p, c, out, code, ev[i].value);
			break;
		case EV_ABS:
			if (is_axis(p, ev[i].code) && capture_fd < 0) {
				int ai = axis_index(p, ev[i].code);

				if (cal_active) {
					cal_add(ai, ev[i].value);	/* held back until the rest is known */
				} else {
					int v = cal_value(ai, ev[i].value);

					emit(out, EV_ABS, ev[i].code, v);
					gptk_axis(p, ai, v);
				}
			}
			break;
		case EV_SYN:
			if (ev[i].code == SYN_REPORT)
				emit(out, EV_SYN, SYN_REPORT, 0);
			break;
		}
	}
	return 0;
}

/* ---- external pads: found, taken, re-sent and let go (P-120) ---- */

static int bit_set(const unsigned char *bits, int n)
{
	return (bits[n / 8] >> (n % 8)) & 1;
}

/* The pads lume-input takes: on USB or Bluetooth (the built-in controls are on the host bus,
 * the virtual gamepad on the virtual one), not a clone of ours, with the central button and a
 * gamepad button. A pad without the central button is left to the games as it is. */
static int external_pad(int bus, const char *phys, const unsigned char *keys)
{
	return (bus == BUS_USB || bus == BUS_BLUETOOTH) && strcmp(phys, EXT_PHYS) != 0 &&
	       bit_set(keys, BTN_MODE) && (bit_set(keys, BTN_SOUTH) || bit_set(keys, BTN_TRIGGER));
}

/* What a device is: its bus, name, phys and keys. 0 when it could be read. */
static int device_caps(int fd, int *bus, char *name, size_t name_size, char *phys, size_t phys_size,
		       unsigned char *keys, size_t keys_size)
{
	struct input_id id;

	memset(keys, 0, keys_size);
	name[0] = phys[0] = 0;
	if (ioctl(fd, EVIOCGID, &id) < 0 || ioctl(fd, EVIOCGBIT(EV_KEY, keys_size), keys) < 0)
		return -1;
	*bus = id.bustype;
	if (ioctl(fd, EVIOCGNAME(name_size - 1), name) < 0)
		name[0] = 0;
	if (ioctl(fd, EVIOCGPHYS(phys_size - 1), phys) < 0)
		phys[0] = 0;
	name[name_size - 1] = phys[phys_size - 1] = 0;
	return 0;
}

/* --probe: the udev rule asks whether a node is a pad we take (exit 0) or not (1). */
static int probe(const char *path)
{
	unsigned char keys[KEY_MAX / 8 + 1];
	char name[128], phys[64];
	int bus, fd = open(path, O_RDONLY | O_NONBLOCK | O_CLOEXEC), take;

	if (fd < 0)
		return 1;
	take = device_caps(fd, &bus, name, sizeof(name), phys, sizeof(phys), keys, sizeof(keys)) == 0 &&
	       external_pad(bus, phys, keys);
	close(fd);
	return take ? 0 : 1;
}

/* The clone of a pad: the same name, ids, keys (the central button too, or RetroArch's
 * button indices of the pad would shift), axes with their ranges, relative axes and
 * properties; force feedback when the pad has it and could be opened for writing. */
static int ext_clone(int fd, const char *name, int *ff)
{
	unsigned char evb[EV_MAX / 8 + 1] = { 0 }, keyb[KEY_MAX / 8 + 1] = { 0 };
	unsigned char absb[ABS_MAX / 8 + 1] = { 0 }, relb[REL_MAX / 8 + 1] = { 0 };
	unsigned char propb[INPUT_PROP_MAX / 8 + 1] = { 0 }, ffb[FF_MAX / 8 + 1] = { 0 };
	struct uinput_setup setup;
	struct input_id id;
	int u, effects = 0;

	*ff = 0;
	if (ioctl(fd, EVIOCGID, &id) < 0 || ioctl(fd, EVIOCGBIT(0, sizeof(evb)), evb) < 0)
		return -1;
	u = open("/dev/uinput", O_RDWR | O_NONBLOCK | O_CLOEXEC);
	if (u < 0)
		return -1;
	ioctl(u, UI_SET_EVBIT, EV_SYN);
	if (bit_set(evb, EV_KEY) && ioctl(fd, EVIOCGBIT(EV_KEY, sizeof(keyb)), keyb) >= 0) {
		ioctl(u, UI_SET_EVBIT, EV_KEY);
		for (int k = 0; k <= KEY_MAX; k++)
			if (bit_set(keyb, k))
				ioctl(u, UI_SET_KEYBIT, k);
	}
	if (bit_set(evb, EV_ABS) && ioctl(fd, EVIOCGBIT(EV_ABS, sizeof(absb)), absb) >= 0) {
		ioctl(u, UI_SET_EVBIT, EV_ABS);
		for (int a = 0; a <= ABS_MAX; a++) {
			struct uinput_abs_setup abs = { .code = (unsigned short)a };

			if (bit_set(absb, a) && ioctl(fd, EVIOCGABS(a), &abs.absinfo) >= 0)
				ioctl(u, UI_ABS_SETUP, &abs);
		}
	}
	if (bit_set(evb, EV_REL) && ioctl(fd, EVIOCGBIT(EV_REL, sizeof(relb)), relb) >= 0) {
		ioctl(u, UI_SET_EVBIT, EV_REL);
		for (int r = 0; r <= REL_MAX; r++)
			if (bit_set(relb, r))
				ioctl(u, UI_SET_RELBIT, r);
	}
	if (ioctl(fd, EVIOCGPROP(sizeof(propb)), propb) >= 0)
		for (int q = 0; q <= INPUT_PROP_MAX; q++)
			if (bit_set(propb, q))
				ioctl(u, UI_SET_PROPBIT, q);
	if (bit_set(evb, EV_FF) && (fcntl(fd, F_GETFL) & O_ACCMODE) == O_RDWR &&
	    ioctl(fd, EVIOCGBIT(EV_FF, sizeof(ffb)), ffb) >= 0 && ioctl(fd, EVIOCGEFFECTS, &effects) >= 0 &&
	    effects > 0) {
		ioctl(u, UI_SET_EVBIT, EV_FF);
		for (int f = 0; f <= FF_MAX; f++)
			if (bit_set(ffb, f))
				ioctl(u, UI_SET_FFBIT, f);
		*ff = 1;
	}
	ioctl(u, UI_SET_PHYS, EXT_PHYS);
	memset(&setup, 0, sizeof(setup));
	setup.id = id;
	memcpy(setup.name, name, strnlen(name, sizeof(setup.name) - 1));	/* uinput's limit */
	setup.ff_effects_max = *ff ? (unsigned int)(effects < EXT_FF_MAX ? effects : EXT_FF_MAX) : 0;
	if (ioctl(u, UI_DEV_SETUP, &setup) < 0 || ioctl(u, UI_DEV_CREATE) < 0) {
		close(u);
		*ff = 0;
		return -1;
	}
	return u;
}

/* The capabilities of a test pad: the code names in DIR/<name>.caps. */
static int test_caps(const char *name, unsigned char *keys, size_t size)
{
	char path[512], word[64];
	FILE *f;

	memset(keys, 0, size);
	snprintf(path, sizeof(path), "%s/%s.caps", ext_dir, name);
	f = fopen(path, "re");
	if (!f)
		return -1;
	while (fscanf(f, "%63s", word) == 1) {
		int code = parse_code(word);

		if (code >= 0 && (size_t)code / 8 < size)
			keys[code / 8] |= (unsigned char)(1 << (code % 8));
	}
	fclose(f);
	return 0;
}

/* The pad is gone (or the daemon ends): the hint goes away, nothing stays held in the game,
 * the clone goes away. */
static void ext_close(struct external *e, const char *why)
{
	chord_reset(&e->c);
	ext_release(e);
	if (!ext_test)
		ioctl(e->out, UI_DEV_DESTROY);
	close(e->out);
	close(e->fd);
	logline("external pad \"%s\" %s", e->name, why);
	e->fd = e->out = -1;
	e->ff = 0;
}

/* A node that appeared (or changed): taken when it is an external pad not taken yet. */
static void ext_open(const char *file)
{
	unsigned char keys[KEY_MAX / 8 + 1];
	char path[512], name[128], phys[64] = "";
	struct external *e = NULL;
	struct stat st;
	int fd, bus = BUS_USB, out, ff = 0;

	snprintf(path, sizeof(path), "%s/%s", ext_dir, file);
	if (stat(path, &st) < 0)
		return;
	for (int i = 0; i < MAX_EXTERNALS; i++) {
		struct input_id id;

		if (ext[i].fd < 0) {
			if (!e)
				e = &ext[i];
			continue;
		}
		if (ext_test ? ext[i].ino != st.st_ino : ext[i].rdev != st.st_rdev)
			continue;
		/* the same node: ours already, unless the pad behind it went away unseen */
		if (ext_test || ioctl(ext[i].fd, EVIOCGID, &id) >= 0)
			return;
		ext_close(&ext[i], "gone");
		if (!e)
			e = &ext[i];
	}
	if (ext_test) {
		snprintf(name, sizeof(name), "%.*s", (int)(strlen(file) - 3), file);
		if (test_caps(name, keys, sizeof(keys)) < 0)
			return;
		fd = open(path, O_RDONLY | O_NONBLOCK | O_CLOEXEC);
	} else {
		/* read-write: the force feedback goes back to the pad */
		fd = open(path, O_RDWR | O_NONBLOCK | O_CLOEXEC);
		if (fd < 0)
			fd = open(path, O_RDONLY | O_NONBLOCK | O_CLOEXEC);
	}
	if (fd < 0)
		return;
	if (!ext_test && device_caps(fd, &bus, name, sizeof(name), phys, sizeof(phys), keys, sizeof(keys)) < 0) {
		close(fd);
		return;
	}
	if (!external_pad(bus, phys, keys)) {
		close(fd);
		return;
	}
	if (!e) {
		logline("external pad \"%s\" not taken: %d pads already", name, MAX_EXTERNALS);
		close(fd);
		return;
	}
	if (!ext_test && ioctl(fd, EVIOCGRAB, 1) < 0) {
		logline("external pad \"%s\" not taken: cannot grab it (%s)", name, strerror(errno));
		close(fd);
		return;
	}
	if (ext_test) {
		char out_path[512];

		snprintf(out_path, sizeof(out_path), "%s/%s.out", ext_dir, name);
		out = open(out_path, O_WRONLY | O_CREAT | O_TRUNC | O_CLOEXEC, 0644);
	} else {
		out = ext_clone(fd, name, &ff);
	}
	if (out < 0) {
		logline("external pad \"%s\" not taken: no clone (%s)", name, strerror(errno));
		close(fd);	/* the grab ends with it */
		return;
	}
	memset(e, 0, sizeof(*e));
	e->fd = fd;
	e->out = out;
	e->ff = ff;
	e->rdev = st.st_rdev;
	e->ino = st.st_ino;
	snprintf(e->name, sizeof(e->name), "%s", name);
	for (int k = 0; k < EXT_FF_MAX; k++)
		e->ff_id[k] = -1;
	logline("external pad \"%s\" taken: its central button is its Fn%s", name,
		ff ? ", force feedback passed on" : "");
}

/* The events of an external pad: everything to its clone but the central button, its Fn; a
 * capture turns the buttons and the hat into "nav". -1 when the pad is gone. */
static int ext_forward(const struct profile *p, struct external *e)
{
	struct input_event ev[64];
	ssize_t n = read(e->fd, ev, sizeof(ev));

	if (n < 0)
		return errno == EAGAIN || errno == EINTR ? 0 : -1;
	if (n == 0)
		return -1;
	if (asleep)
		return 0;	/* D11: read and dropped until the resume */
	for (size_t i = 0; i < (size_t)n / sizeof(ev[0]) && e->fd >= 0; i++) {
		int code = ev[i].code, value = ev[i].value;

		switch (ev[i].type) {
		case EV_KEY:
			if (code == BTN_MODE) {
				fn_key(&e->c, value);
				break;
			}
			if (chord_key(p, &e->c, code, value, p->ext_chords, p->next_chords, p->ext_hold_msg))
				break;
			if (capture_fd >= 0) {
				const char *nav = nav_word(code);

				if (nav && value != 0)
					capture_send(nav);
				break;
			}
			if (value != 1 && code <= KEY_MAX && !e->down[code])
				break;	/* the repeat or release of a press the game never got */
			emit_to(e->out, e->down, EV_KEY, (unsigned short)code, value);
			break;
		case EV_ABS:
			if (code == ABS_HAT0X || code == ABS_HAT0Y) {
				int a = code - ABS_HAT0X, dir = value > 0 ? 1 : value < 0 ? -1 : 0;
				int neg = a ? BTN_DPAD_UP : BTN_DPAD_LEFT, pos = a ? BTN_DPAD_DOWN : BTN_DPAD_RIGHT;

				/* the hat is the d-pad of these pads: with the central button held a
				 * direction is a chord, as the d-pad's buttons are (Fn+Left/Right: the save
				 * state slot, 12.3); its way back to the middle is swallowed with it */
				if (e->c.fn_down && dir && dir != e->hat_in[a]) {
					chord_key(p, &e->c, dir < 0 ? neg : pos, 1, p->ext_chords, p->next_chords,
						  p->ext_hold_msg);
					e->hat_in[a] = dir;
					break;
				}
				if (!dir && (e->c.swallow[neg] || e->c.swallow[pos])) {
					chord_key(p, &e->c, neg, 0, p->ext_chords, p->next_chords, p->ext_hold_msg);
					chord_key(p, &e->c, pos, 0, p->ext_chords, p->next_chords, p->ext_hold_msg);
					e->hat_in[a] = 0;
					break;
				}
				if (capture_fd >= 0 && dir && dir != e->hat_in[a])
					capture_send(a ? (dir < 0 ? "nav up" : "nav down")
						       : (dir < 0 ? "nav left" : "nav right"));
				e->hat_in[a] = dir;
				if (capture_fd >= 0)
					break;
				e->hat_out[a] = value;
			}
			if (capture_fd < 0)
				emit_to(e->out, e->down, EV_ABS, (unsigned short)code, value);
			break;
		case EV_REL:
			if (capture_fd < 0)
				emit_to(e->out, e->down, EV_REL, (unsigned short)code, value);
			break;
		case EV_SYN:
			if (code == SYN_REPORT)
				emit_to(e->out, e->down, EV_SYN, SYN_REPORT, 0);
			break;
		}
	}
	return 0;
}

/* The force feedback a game asks of a clone, passed on to the pad: the upload and erase
 * requests of uinput (the clone's effect ids mapped to the pad's) and the play events. */
static void ext_ff(struct external *e)
{
	struct input_event ev;

	while (read(e->out, &ev, sizeof(ev)) == (ssize_t)sizeof(ev)) {
		if (ev.type == EV_UINPUT && ev.code == UI_FF_UPLOAD) {
			struct uinput_ff_upload up = { .request_id = (unsigned int)ev.value };
			struct ff_effect effect;
			int id;

			if (ioctl(e->out, UI_BEGIN_FF_UPLOAD, &up) < 0)
				continue;
			id = up.effect.id;
			effect = up.effect;
			effect.id = id >= 0 && id < EXT_FF_MAX ? (short)e->ff_id[id] : -1;
			if (id < 0 || id >= EXT_FF_MAX) {
				up.retval = -EINVAL;
			} else if (ioctl(e->fd, EVIOCSFF, &effect) < 0) {
				up.retval = -errno;
			} else {
				up.retval = 0;
				e->ff_id[id] = effect.id;
			}
			ioctl(e->out, UI_END_FF_UPLOAD, &up);
		} else if (ev.type == EV_UINPUT && ev.code == UI_FF_ERASE) {
			struct uinput_ff_erase er = { .request_id = (unsigned int)ev.value };

			if (ioctl(e->out, UI_BEGIN_FF_ERASE, &er) < 0)
				continue;
			er.retval = 0;
			if (er.effect_id < EXT_FF_MAX && e->ff_id[er.effect_id] >= 0) {
				if (ioctl(e->fd, EVIOCRMFF, e->ff_id[er.effect_id]) < 0)
					er.retval = -errno;
				e->ff_id[er.effect_id] = -1;
			}
			ioctl(e->out, UI_END_FF_ERASE, &er);
		} else if (ev.type == EV_FF) {
			/* play/stop an effect (its id mapped), or the gain and autocenter as they are */
			struct input_event to = { .type = EV_FF, .code = ev.code, .value = ev.value };

			if (ev.code < FF_GAIN) {
				if (ev.code >= EXT_FF_MAX || e->ff_id[ev.code] < 0)
					continue;
				to.code = (unsigned short)e->ff_id[ev.code];
			}
			if (write(e->fd, &to, sizeof(to)) != (ssize_t)sizeof(to))
				continue;	/* the pad is going away: the next read says so */
		}
	}
}

/* Does a name in the watched folder look like a pad node? */
static int ext_candidate(const char *file)
{
	size_t n = strlen(file);

	return ext_test ? n > 3 && !strcmp(file + n - 3, ".ev") : !strncmp(file, "event", 5);
}

/* The nodes already there (at start). */
static void ext_scan(void)
{
	DIR *dir = opendir(ext_dir);
	struct dirent *d;

	if (!dir)
		return;
	while ((d = readdir(dir)))
		if (ext_candidate(d->d_name))
			ext_open(d->d_name);
	closedir(dir);
}

/* Watch the folder of the nodes: a node created, or its owner changed by udev right after. */
static void ext_watch(void)
{
	ext_ino = inotify_init1(IN_NONBLOCK | IN_CLOEXEC);
	if (ext_ino < 0 || inotify_add_watch(ext_ino, ext_dir, IN_CREATE | IN_ATTRIB | IN_MOVED_TO) < 0) {
		logline("no watch on %s: external pads are not taken (%s)", ext_dir, strerror(errno));
		if (ext_ino >= 0)
			close(ext_ino);
		ext_ino = -1;
		return;
	}
	ext_scan();
}

static void ext_events(void)
{
	char buf[4096] __attribute__((aligned(__alignof__(struct inotify_event))));
	ssize_t n;

	while ((n = read(ext_ino, buf, sizeof(buf))) > 0)
		for (char *at = buf; at < buf + n;) {
			const struct inotify_event *ev = (const struct inotify_event *)(void *)at;

			at += sizeof(*ev) + ev->len;
			if (ev->len && ext_candidate(ev->name))
				ext_open(ev->name);
		}
}

static void usage(void)
{
	fprintf(stderr,
		"usage: " PROG " --profile FILE [--socket PATH] [--timeout SECONDS]\n"
		"       " PROG " --profile FILE --test OUT --source NAME=PATH... [--socket PATH]\n"
		"                  [--external DIR]\n"
		"       " PROG " --probe DEVICE\n"
		"       " PROG " --list\n");
}

int main(int argc, char **argv)
{
	const char *profile_path = NULL, *sock_path = DEFAULT_SOCKET, *test_out = NULL;
	const char *test_src[MAX_SOURCES * 2];
	int ntest_src = 0, timeout_s = 10, out, lfd, rc = 0;
	struct sigaction sa = { .sa_handler = on_signal };
	struct sigaction chld = { .sa_handler = SIG_IGN, .sa_flags = SA_NOCLDWAIT };
	struct profile p;
	static struct chord chord;

	for (int i = 1; i < argc; i++) {
		if (!strcmp(argv[i], "--list")) {
			list_devices();
			return 0;
		} else if (i + 1 < argc && !strcmp(argv[i], "--probe")) {
			return probe(argv[i + 1]);
		} else if (i + 1 < argc && !strcmp(argv[i], "--external")) {
			ext_dir = argv[++i];
			ext_test = 1;
		} else if (i + 1 < argc && !strcmp(argv[i], "--profile")) {
			profile_path = argv[++i];
		} else if (i + 1 < argc && !strcmp(argv[i], "--socket")) {
			sock_path = argv[++i];
		} else if (i + 1 < argc && !strcmp(argv[i], "--timeout")) {
			timeout_s = atoi(argv[++i]);
		} else if (i + 1 < argc && !strcmp(argv[i], "--test")) {
			test_out = argv[++i];
		} else if (i + 1 < argc && !strcmp(argv[i], "--source") &&
			   ntest_src < (int)ARRAY_SIZE(test_src)) {
			test_src[ntest_src++] = argv[++i];
		} else {
			usage();
			return 2;
		}
	}
	if (!profile_path || (ext_test && !test_out)) {
		usage();
		return 2;
	}
	for (int i = 0; i < MAX_EXTERNALS; i++)
		ext[i].fd = ext[i].out = -1;
	if (load_profile(profile_path, &p) < 0)
		return 1;
	test_out_path = test_out;
	for (int i = 0; i < G_SLOTS; i++)
		gst.pressed[i] = -1;
	sigaction(SIGTERM, &sa, NULL);
	sigaction(SIGINT, &sa, NULL);
	sigaction(SIGCHLD, &chld, NULL);
	signal(SIGPIPE, SIG_IGN);

	for (int s = 0; s < p.nsrc; s++) {
		if (test_out) {
			/* --source NAME=PATH: a file or FIFO instead of the device NAME */
			for (int t = 0; t < ntest_src; t++) {
				size_t len = strlen(p.src[s].name);

				if (!strncmp(test_src[t], p.src[s].name, len) && test_src[t][len] == '=')
					p.src[s].fd = open(test_src[t] + len + 1, O_RDONLY | O_NONBLOCK | O_CLOEXEC);
			}
		} else {
			p.src[s].fd = wait_for(p.src[s].name, p.src[s].optional ? 1 : timeout_s);
		}
		if (p.src[s].fd < 0) {
			logline("no input device named \"%s\"%s", p.src[s].name,
				p.src[s].optional ? " (optional)" : "");
			if (!p.src[s].optional)
				return 1;
		}
	}
	out = test_out ? open(test_out, O_WRONLY | O_CREAT | O_TRUNC | O_CLOEXEC, 0644)
		       : create_device(&p);
	if (out < 0)
		return 1;
	/* the persona swaps the device behind this same descriptor (pad_switch) */
	pad_out = out;
	prof = &p;
	for (int s = 0; s < p.nsrc; s++)
		if (p.src[s].fd >= 0 && !test_out)
			ioctl(p.src[s].fd, EVIOCGRAB, 1);
	lfd = open_socket(sock_path);
	if (lfd < 0)
		logline("no socket at %s: the Fn chords do nothing", sock_path);
	if (getenv("LUME_SLEEP_DIR") && *getenv("LUME_SLEEP_DIR"))
		sleep_dir = getenv("LUME_SLEEP_DIR");
	sleep_watch();
	restore_backlight(&p);
	bright_watch(&p);
	cal_start(&p);
	{
		int found = 0;

		for (int s = 0; s < p.nsrc; s++)
			found += p.src[s].fd >= 0;
		logline("\"%s\" from %d of %d source(s), socket %s, volume %s", p.name, found, p.nsrc,
			sock_path, p.mixer_step ? p.mixer_ctl : "off");
	}
	/* the external pads after the virtual gamepad: it is there before any clone */
	if (!test_out || ext_test)
		ext_watch();

	while (!stop) {
		struct pollfd fds[MAX_SOURCES + 3 + MAX_CLIENTS + 2 * MAX_EXTERNALS];
		int src_idx[MAX_SOURCES], ext_at[MAX_EXTERNALS], ext_ff_at[MAX_EXTERNALS];
		int n = 0, live = 0, cl_start, cl_end, ext_watch_at = -1;

		for (int s = 0; s < p.nsrc; s++) {
			if (p.src[s].fd < 0)
				continue;
			src_idx[n] = s;
			fds[n++] = (struct pollfd){ .fd = p.src[s].fd, .events = POLLIN };
			live++;
		}
		if (!live)
			break;
		fds[n++] = (struct pollfd){ .fd = lfd, .events = POLLIN };
		fds[n++] = (struct pollfd){ .fd = ino_fd, .events = POLLIN };
		cl_start = n;
		for (int i = 0; i < nclients; i++)
			fds[n++] = (struct pollfd){ .fd = clients[i], .events = POLLIN };
		cl_end = n;
		if (ext_ino >= 0) {
			ext_watch_at = n;
			fds[n++] = (struct pollfd){ .fd = ext_ino, .events = POLLIN };
		}
		for (int i = 0; i < MAX_EXTERNALS; i++) {
			ext_at[i] = ext_ff_at[i] = -1;
			if (ext[i].fd < 0)
				continue;
			ext_at[i] = n;
			fds[n++] = (struct pollfd){ .fd = ext[i].fd, .events = POLLIN };
			if (ext[i].ff) {
				ext_ff_at[i] = n;
				fds[n++] = (struct pollfd){ .fd = ext[i].out, .events = POLLIN };
			}
		}
		/* a timeout only while a timer runs (Fn held, a tap, a capture) */
		if (poll(fds, n, next_timer(&p, &chord, test_out ? 50 : -1)) < 0) {
			if (errno == EINTR)
				continue;
			rc = 1;
			break;
		}
		timers(&p, &chord, out);
		for (int i = 0; i < live; i++) {
			struct source *src = &p.src[src_idx[i]];

			if ((fds[i].revents & POLLIN) && forward(&p, &chord, src, out) == 0)
				continue;
			if (!(fds[i].revents & (POLLIN | POLLERR | POLLHUP | POLLNVAL)))
				continue;
			if (test_out) {
				/* a test FIFO between two writers: wait for the next one */
				usleep(20000);
				continue;
			}
			logline("source device \"%s\" gone", src->name);
			rc = 1;
			stop = 1;
		}
		/* the phases of lume-sleep */
		if (ino_fd >= 0 && (fds[live + 1].revents & POLLIN))
			sleep_events(&p, &chord, out);
		/* the external pads: their events, the force feedback asked of their clones, the
		 * ones gone, then the new ones */
		for (int i = 0; i < MAX_EXTERNALS; i++) {
			short r;

			if (ext_at[i] < 0 || ext[i].fd < 0)
				continue;
			r = fds[ext_at[i]].revents;
			if (!((r & POLLIN) && ext_forward(&p, &ext[i]) == 0) &&
			    (r & (POLLIN | POLLERR | POLLHUP | POLLNVAL))) {
				ext_close(&ext[i], "gone");
				continue;
			}
			if (ext_ff_at[i] >= 0 && (fds[ext_ff_at[i]].revents & POLLIN))
				ext_ff(&ext[i]);
		}
		if (ext_watch_at >= 0 && (fds[ext_watch_at].revents & POLLIN))
			ext_events();
		/* the clients' messages; a client that hung up (lume-run between two games). A
		 * message above may have dropped a client and moved the others: each polled slot
		 * is looked up again by its descriptor */
		for (int at = cl_start; at < cl_end; at++) {
			char buf[256];	/* a "gptk_line" of a port's .gptk is the longest */
			ssize_t got;
			int i;

			if (!(fds[at].revents & (POLLHUP | POLLERR | POLLIN)))
				continue;
			for (i = 0; i < nclients && clients[i] != fds[at].fd; i++)
				;
			if (i == nclients)
				continue;
			got = recv(clients[i], buf, sizeof(buf) - 1, MSG_DONTWAIT);
			if (got < 0 && (errno == EAGAIN || errno == EINTR))
				continue;
			if (got <= 0) {
				drop_client(i);
				continue;
			}
			buf[got] = 0;
			client_message(&p, clients[i], buf, out);
		}
		/* new clients last: the ones polled above keep their slots */
		if (lfd >= 0 && (fds[live].revents & POLLIN))
			accept_client(lfd);
	}
	if (bright_due)
		bright_end(&p);
	for (int i = 0; i < MAX_EXTERNALS; i++)
		if (ext[i].fd >= 0)
			ext_close(&ext[i], "let go (lume-input ends)");
	gptk_drop("lume-input ends");
	sources_hide(0);	/* the persona ends with the daemon: the nodes as they were */
	if (!test_out)
		ioctl(out, UI_DEV_DESTROY);
	close(out);
	if (lfd >= 0) {
		close(lfd);
		unlink(sock_path);
	}
	for (int s = 0; s < p.nsrc; s++)
		if (p.src[s].fd >= 0)
			close(p.src[s].fd);
	return rc;
}
