// SPDX-License-Identifier: GPL-2.0-or-later
/*
 * lume-glibc: the entry into the glibc environment of the PortMaster ports of Lume Retro OS
 * (openspec psp-n64-portmaster, design D6). A static, setuid root helper with a fixed
 * behaviour, called by port-run as the game user.
 *
 * CLI contract (stable; port-run and the control folder's funcs.txt rely on it):
 *
 *   lume-glibc run [--runtime NAME]... PORT_DIR -- COMMAND [ARG]...
 *       PORT_DIR must resolve (symlinks followed) to a directory strictly under
 *       /storage/roms/ports/, given as an absolute path with no "." or ".." component.
 *       Opens a private mount namespace in which the glibc base of the console (the `glibc`
 *       slot of BOOT/<console>/SLOTS) is mounted read-only at /opt/lume-glibc, the glibc
 *       loader appears at /lib/<loader>, the base's ld.so.cache at /etc/ld.so.cache and the
 *       base's library folder at /lib/<triplet> and /usr/lib/<triplet>; mounts each listed
 *       runtime (see `runtime`); then drops to the game user for good (its groups, its gid,
 *       its uid, no capabilities, PR_SET_NO_NEW_PRIVS) and execs COMMAND (PATH lookup as
 *       game) in the same process: same pid, same cgroup, same cwd, same environment minus
 *       the dynamic loader variables (LD_* and the rest of glibc's unsecure list).
 *
 *   lume-glibc runtime NAME
 *       NAME is one of a fixed list (RUNTIMES below). Run as root (setuid honoured) inside
 *       a namespace opened by `lume-glibc run`: mounts the runtime's squashfs read-only at
 *       its fixed place (frt_* at /home/game/godot, where the PortMaster scripts expect it).
 *       Run without root (the normal case inside the port: NO_NEW_PRIVS ignores the setuid
 *       bit): succeeds only when the runtime is already mounted there (by run --runtime),
 *       so funcs.txt can call it in place of the scripts' `$ESUDO mount` either way.
 *
 * Runtime squashfs files are looked for in the control folder
 * (/usr/share/lume/ports/control/libs/NAME.squashfs) and then on the card
 * (/storage/roms/ports/PortMaster/libs/NAME.squashfs).
 *
 * Exit codes: 0 done; 64 usage; 65 not running as root; 66 caller is not game nor root;
 * 67 the game user is unknown; 68 bad port folder; 69 already inside a lume-glibc
 * namespace; 70 no glibc slot on BOOT; 71 namespace or mount setup failed; 72 the base is
 * incomplete; 73 privilege drop failed; 74 exec failed; 75 unknown runtime; 76 runtime
 * asked outside a lume-glibc namespace; 77 runtime file missing; 78 bad runtime mount
 * point or already mounted; 79 runtime not mounted (unprivileged call); 80 gcompat test
 * detour on, but its files are missing or unsafe (see below).
 * Every refusal writes one English line to stderr ("lume-glibc: ...") and to the system log
 * (tag lume-glibc). No port, game or command name is ever logged.
 *
 * Security notes: no environment variable is read before the privileges are dropped; every
 * path is fixed at compile time (LUME_GLIBC_TEST_ROOT prefixes them for the host tests; it
 * is never set in the aport); no PATH lookup as root; every syscall return is checked; the
 * namespace dies with its last process, and the loop devices are set to autoclear, so
 * nothing is left behind and nothing is visible outside the namespace.
 *
 * Mount strategy: /lib, /usr/lib and /etc of Alpine have no room for the Debian names and
 * the root is read-only for this purpose (a squashfs set under a RAM layer shared with the
 * whole system). Inside the private namespace each of them gets an overlay whose lower layer
 * is the folder itself and whose upper layer is a small tmpfs; the new names are symlinks
 * created in that upper layer, pointing into the base at /opt/lume-glibc. Mounts below those
 * folders (the kernel modules slot on /lib/modules) are moved aside before the overlay and
 * moved back on top of it. The tmpfs staging area is mounted on /opt/lume-glibc (an empty
 * folder this package ships), detached once the overlays hold it, and the base is mounted
 * there. Everything lives only in this namespace.
 *
 * Alpine libraries hidden from the glibc loader (openspec glibc-port-isolation, D1 and D2):
 * the Debian loader searches its built-in /lib and /usr/lib when a library is not in the
 * base's ld.so.cache, and would load an Alpine musl library of the same name there. So,
 * before the overlays, the original /lib and /usr/lib are bind-mounted read-only (nosuid,
 * nodev) on /opt/lume-musl/lib and /opt/lume-musl/usr-lib (empty folders this package ships),
 * and the upper layer of the /lib and /usr/lib overlays gets an overlayfs whiteout (char
 * device 0/0) for every top-level regular file or symlink named *.so or *.so.* of the Alpine
 * folder, except the musl loader (ld-musl-*.so.1, the interpreter of every musl program), its
 * libc.musl-*.so.1 link and the names of the base's links. Subfolders (dri/, ...) stay as
 * they are. The musl programs of the port (shell, tools) find their libraries through
 * /etc/ld-musl-<arch>.path, written in the /etc upper layer: the two copies first, then the
 * other folders of Alpine's own .path (or of musl's default /lib:/usr/local/lib:/usr/lib when
 * there is none), /lib and /usr/lib replaced by their copies, duplicates dropped.
 *
 * gcompat test detour (openspec sdl3-runtime D6, task 3.1; TEMPORARY, removed in task 4.2):
 * when /run/lume/port-glibc-gcompat exists as a regular file of root (lstat: no symlink),
 * `run` opens the glibc program through Alpine's gcompat instead of the glibc base, for the
 * native-against-gcompat A/B. The slot is not looked up nor mounted; /run/lume-gcompat (a
 * folder of root, not writable by group or others, filled by `lume dev gcompat push`) must
 * hold the gcompat loader (LOADER), libgcompat.so.0, libucontext.so.1 and libobstack.so.1 as
 * regular files of root, not writable by group or others (else exit 80, before any
 * namespace). In the namespace: that folder is bind-mounted read-only, nosuid, nodev (exec
 * allowed, /run may be noexec) on /opt/lume-glibc; /lib gets an overlay WITHOUT whiteouts
 * (the glibc program must see the Alpine libraries) with links to the four files, gcompat's
 * soname links (libc.so.6, libm.so.6, ... -> libgcompat.so.0, as its package has them) and,
 * on armv7, ld-musl-arm.so.1 -> ld-musl-armhf.so.1 (gcompat 1.1.0-r4 of Alpine armv7 execs
 * /lib/ld-musl-arm.so.1, a name musl does not install there); /etc gets its overlay for the
 * namespace marker only; /usr/lib, the musl copies and the musl path are left as they are.
 * Runtimes mount as without the detour. After the drop, VK_DRIVER_FILES is unset when it
 * names a file of the base (port-run points it at the base's PanVK on the R36S): the image's
 * Vulkan driver is the one under test. Every other variable passes as without the detour.
 * A flag file that is not root's, or a symlink, is ignored (logged): the path is today's.
 */
#define _GNU_SOURCE
#include <dirent.h>
#include <errno.h>
#include <fcntl.h>
#include <grp.h>
#include <limits.h>
#include <sched.h>
#include <stdarg.h>
#include <stdio.h>
#include <stdlib.h>
#include <string.h>
#include <syslog.h>
#include <unistd.h>
#include <linux/capability.h>
#include <linux/loop.h>
#include <sys/ioctl.h>
#include <sys/mount.h>
#include <sys/prctl.h>
#include <sys/stat.h>
#include <sys/statfs.h>
#include <sys/syscall.h>
#include <sys/sysmacros.h>
#include <sys/types.h>

/* ---- Fixed paths (a compile-time prefix for the host tests only) ---------------------- */

#ifdef LUME_GLIBC_TEST_ROOT
#define ROOT LUME_GLIBC_TEST_ROOT
#else
#define ROOT ""
#endif

#define P_BOARD ROOT "/etc/lume/board"
#define P_BOOT ROOT "/boot"
#define P_PORTS ROOT "/storage/roms/ports"
#define P_PASSWD ROOT "/etc/passwd"
#define P_GROUP ROOT "/etc/group"
#define P_BASE ROOT "/opt/lume-glibc"
#define P_LIB ROOT "/lib"
#define P_USRLIB ROOT "/usr/lib"
#define P_ETC ROOT "/etc"
#define P_MARKER ROOT "/etc/.lume-glibc-ns"
#define P_RT_SYSTEM ROOT "/usr/share/lume/ports/control/libs"
#define P_RT_CARD ROOT "/storage/roms/ports/PortMaster/libs"
#define P_GAME_HOME ROOT "/home/game"
#define P_USRLOCALLIB ROOT "/usr/local/lib"
#define P_MUSL_LIB ROOT "/opt/lume-musl/lib"
#define P_MUSL_USRLIB ROOT "/opt/lume-musl/usr-lib"
#define GAME_USER "game"
/* the gcompat test detour (sdl3-runtime D6, removed in task 4.2) */
#define P_DETOUR ROOT "/run/lume/port-glibc-gcompat"
#define P_GCOMPAT ROOT "/run/lume-gcompat"

/* TRIPLET and LOADER: the Debian names; MUSL_ARCH: musl's LDSO_ARCH (ld-musl-<arch>.so.1) */
#if defined(__aarch64__)
#define TRIPLET "aarch64-linux-gnu"
#define LOADER "ld-linux-aarch64.so.1"
#define MUSL_ARCH "aarch64"
#elif defined(__arm__)
#define TRIPLET "arm-linux-gnueabihf"
#define LOADER "ld-linux-armhf.so.3"
#define MUSL_ARCH "armhf"
#elif defined(__x86_64__) && defined(LUME_GLIBC_TEST_ROOT)
#define TRIPLET "x86_64-linux-gnu"
#define LOADER "ld-linux-x86-64.so.2"
#define MUSL_ARCH "x86_64"
#else
#error "lume-glibc is built only for armv7 and aarch64 (x86_64 only for the host tests)"
#endif

/* Layout of the base (node 3.1 builds it): a merged-/usr Debian root. */
#define BASE_LIBDIR P_BASE "/usr/lib/" TRIPLET
#define BASE_LOADER BASE_LIBDIR "/" LOADER
#define BASE_LDCACHE P_BASE "/etc/ld.so.cache"

#define P_MUSL_PATH P_ETC "/ld-musl-" MUSL_ARCH ".path"
#define MUSL_LOADER "ld-musl-" MUSL_ARCH ".so.1"

/* gcompat test detour: the files of /run/lume-gcompat, and gcompat's soname links */
static const char *const GCOMPAT_FILES[] = {
	LOADER, "libgcompat.so.0", "libucontext.so.1", "libobstack.so.1",
};
static const char *const GCOMPAT_SONAMES[] = {
	"libc.so.6", "libcrypt.so.1", "libm.so.6", "libpthread.so.0", "libresolv.so.2",
	"librt.so.1", "libutil.so.1",
};
#define NGCOMPAT_FILES (sizeof(GCOMPAT_FILES) / sizeof(GCOMPAT_FILES[0]))
#define NGCOMPAT_SONAMES (sizeof(GCOMPAT_SONAMES) / sizeof(GCOMPAT_SONAMES[0]))
/* the musl loader name gcompat's armv7 build execs (the host tests use it too) */
#if defined(__arm__) || defined(LUME_GLIBC_TEST_ROOT)
#define GCOMPAT_MUSL_ALIAS "ld-musl-arm.so.1"
#endif

/* The runtimes of PortMaster this helper mounts, and where (a folder of the game's home). */
static const struct runtime {
	const char *name;
	const char *dir;
} RUNTIMES[] = {
	{ "frt_3.5.2", "godot" },
};
#define NRUNTIMES (sizeof(RUNTIMES) / sizeof(RUNTIMES[0]))

enum {
	E_OK = 0,
	E_USAGE = 64,
	E_NOTROOT = 65,
	E_CALLER = 66,
	E_NOUSER = 67,
	E_PORTDIR = 68,
	E_NESTED = 69,
	E_NOSLOT = 70,
	E_SETUP = 71,
	E_BASE = 72,
	E_DROP = 73,
	E_EXEC = 74,
	E_RT_UNKNOWN = 75,
	E_RT_OUTSIDE = 76,
	E_RT_MISSING = 77,
	E_RT_TARGET = 78,
	E_RT_NOTMOUNTED = 79,
	E_GCOMPAT = 80,
};

#define OVERLAYFS_MAGIC 0x794c7630
#define SQUASHFS_MAGIC_LE "hsqs"
#define MAX_GROUPS 32
#define MAX_SUBMOUNTS 32
#define MAX_RT_ARGS 4

/* ---- Logging ---------------------------------------------------------------------------- */

static void say(const char *fmt, ...) __attribute__((format(printf, 1, 2)));
static void say(const char *fmt, ...)
{
	char msg[512];
	va_list ap;

	va_start(ap, fmt);
	vsnprintf(msg, sizeof(msg), fmt, ap);
	va_end(ap);
	dprintf(STDERR_FILENO, "lume-glibc: %s\n", msg);
#ifndef LUME_GLIBC_TEST_ROOT
	syslog(LOG_ERR, "%s", msg);
#endif
}

static void die(int code, const char *fmt, ...) __attribute__((format(printf, 2, 3), noreturn));
static void die(int code, const char *fmt, ...)
{
	char msg[512];
	va_list ap;

	va_start(ap, fmt);
	vsnprintf(msg, sizeof(msg), fmt, ap);
	va_end(ap);
	say("%s", msg);
	_exit(code);
}

/* snprintf that dies on truncation (every path here is built from fixed parts) */
static void fmt(char *buf, size_t cap, const char *f, ...) __attribute__((format(printf, 3, 4)));
static void fmt(char *buf, size_t cap, const char *f, ...)
{
	va_list ap;
	int n;

	va_start(ap, f);
	n = vsnprintf(buf, cap, f, ap);
	va_end(ap);
	if (n < 0 || (size_t)n >= cap)
		die(E_SETUP, "internal path too long");
}

/* ---- Small helpers -------------------------------------------------------------------- */

/* fd 0, 1 and 2 open (a setuid program must not write its messages into a file opened later) */
static void sane_fds(void)
{
	int fd;

	for (fd = 0; fd < 3; fd++) {
		if (fcntl(fd, F_GETFD) != -1 || errno != EBADF)
			continue;
		int n = open("/dev/null", O_RDWR);
		if (n != fd)
			_exit(E_SETUP);
	}
}

/* Read a small regular file (no symlink) into buf, NUL-terminated. -1 when it cannot. */
static ssize_t read_small(const char *path, char *buf, size_t cap)
{
	struct stat st;
	size_t len = 0;
	int fd = open(path, O_RDONLY | O_NOFOLLOW | O_CLOEXEC);

	if (fd < 0)
		return -1;
	if (fstat(fd, &st) || !S_ISREG(st.st_mode) || (size_t)st.st_size >= cap) {
		close(fd);
		return -1;
	}
	while (len < cap - 1) {
		ssize_t n = read(fd, buf + len, cap - 1 - len);
		if (n < 0 && errno == EINTR)
			continue;
		if (n < 0) {
			close(fd);
			return -1;
		}
		if (n == 0)
			break;
		len += (size_t)n;
	}
	close(fd);
	buf[len] = '\0';
	return (ssize_t)len;
}

static int parse_id(const char *s, size_t n, unsigned long *out)
{
	unsigned long v = 0;
	size_t i;

	if (n == 0 || n > 9)
		return -1;
	for (i = 0; i < n; i++) {
		if (s[i] < '0' || s[i] > '9')
			return -1;
		v = v * 10 + (unsigned long)(s[i] - '0');
	}
	*out = v;
	return 0;
}

/* Field k (0-based) of a ':'-separated line [s, e): start and length, -1 when missing. */
static int field(const char *s, const char *e, int k, const char **fs, size_t *fl)
{
	const char *p = s;

	while (k > 0) {
		const char *c = memchr(p, ':', (size_t)(e - p));
		if (!c)
			return -1;
		p = c + 1;
		k--;
	}
	const char *c = memchr(p, ':', (size_t)(e - p));
	*fs = p;
	*fl = (size_t)((c ? c : e) - p);
	return 0;
}

/* ---- The game user (parsed from the fixed passwd/group files, no NSS) ------------------ */

struct user {
	uid_t uid;
	gid_t gid;
	gid_t groups[MAX_GROUPS];
	int ngroups;
};

static void lookup_game(struct user *u)
{
	static char buf[65536];
	const char *p, *e;
	unsigned long v;
	int found = 0;
	size_t ul = strlen(GAME_USER);

	if (read_small(P_PASSWD, buf, sizeof(buf)) < 0)
		die(E_NOUSER, "cannot read the user database");
	for (p = buf; *p; p = *e ? e + 1 : e) {
		const char *fs;
		size_t fl;

		e = strchr(p, '\n');
		if (!e)
			e = p + strlen(p);
		if (field(p, e, 0, &fs, &fl) || fl != ul || memcmp(fs, GAME_USER, ul))
			continue;
		if (field(p, e, 2, &fs, &fl) || parse_id(fs, fl, &v) || v == 0)
			die(E_NOUSER, "bad uid of the game user");
		u->uid = (uid_t)v;
		if (field(p, e, 3, &fs, &fl) || parse_id(fs, fl, &v) || v == 0)
			die(E_NOUSER, "bad gid of the game user");
		u->gid = (gid_t)v;
		found = 1;
		break;
	}
	if (!found)
		die(E_NOUSER, "the game user is unknown");

	u->groups[0] = u->gid;
	u->ngroups = 1;
	if (read_small(P_GROUP, buf, sizeof(buf)) < 0)
		die(E_NOUSER, "cannot read the group database");
	for (p = buf; *p; p = *e ? e + 1 : e) {
		const char *fs, *m, *me;
		size_t fl;

		e = strchr(p, '\n');
		if (!e)
			e = p + strlen(p);
		if (field(p, e, 2, &fs, &fl) || parse_id(fs, fl, &v) || v == 0)
			continue;
		if (field(p, e, 3, &m, &fl))
			continue;
		me = m + fl;
		while (m < me) {
			const char *c = memchr(m, ',', (size_t)(me - m));
			size_t ml = (size_t)((c ? c : me) - m);
			if (ml == ul && !memcmp(m, GAME_USER, ul) && (gid_t)v != u->gid) {
				if (u->ngroups == MAX_GROUPS)
					die(E_NOUSER, "the game user has too many groups");
				u->groups[u->ngroups++] = (gid_t)v;
			}
			m = c ? c + 1 : me;
		}
	}
	/* ascending, as the kernel keeps them (getgroups after the drop is compared to this) */
	for (int i = 1; i < u->ngroups; i++) {
		gid_t g = u->groups[i];
		int j = i;
		while (j > 0 && u->groups[j - 1] > g) {
			u->groups[j] = u->groups[j - 1];
			j--;
		}
		u->groups[j] = g;
	}
}

static void check_root(void)
{
	if (geteuid() != 0)
		die(E_NOTROOT, "not running as root (setuid bit ignored: nosuid, NO_NEW_PRIVS or not installed setuid)");
}

static void check_caller(const struct user *u)
{
	uid_t r = getuid();

	if (r != 0 && r != u->uid)
		die(E_CALLER, "refused: caller uid %u is neither game nor root", (unsigned)r);
}

/* ---- The mount namespace marker ------------------------------------------------------- */

static int ns_id(char *out, size_t cap)
{
	struct stat st;

	if (stat("/proc/self/ns/mnt", &st))
		return -1;
	fmt(out, cap, "mnt:%llu:%llu\n", (unsigned long long)st.st_dev, (unsigned long long)st.st_ino);
	return 0;
}

/*
 * Is this process inside a namespace opened by lume-glibc run? The marker is a root-only
 * file (0400) that run writes into its private overlay of /etc, holding the inode of the
 * mount namespace it was written in. Only root can write there, the overlay exists only in
 * that namespace, and a copy of the namespace (CLONE_NEWNS from inside it) has another inode.
 * Returns 1 inside, 0 outside, -1 when a marker is there but does not match.
 */
static int in_our_ns(void)
{
	char want[64], have[64];
	struct stat st;
	struct statfs sf;
	ssize_t n;
	int fd = open(P_MARKER, O_RDONLY | O_NOFOLLOW | O_CLOEXEC);

	if (fd < 0)
		return errno == ENOENT ? 0 : -1;
	if (fstat(fd, &st) || !S_ISREG(st.st_mode) || st.st_uid != 0 || (st.st_mode & 077) ||
	    fstatfs(fd, &sf) || (unsigned long)sf.f_type != OVERLAYFS_MAGIC) {
		close(fd);
		return -1;
	}
	n = read(fd, have, sizeof(have) - 1);
	close(fd);
	if (n <= 0)
		return -1;
	have[n] = '\0';
	if (ns_id(want, sizeof(want)))
		return -1;
	return strcmp(want, have) ? -1 : 1;
}

/* ---- Port folder ------------------------------------------------------------------------ */

static void check_port_dir(const char *arg)
{
	char proc[64], real[PATH_MAX];
	const char *p = arg;
	size_t pl = strlen(P_PORTS);
	ssize_t n;
	int fd;

	if (arg[0] != '/' || strlen(arg) >= PATH_MAX)
		die(E_PORTDIR, "refused: the port folder is not an absolute path");
	while (*p) {
		const char *s = strchr(p, '/');
		size_t l = s ? (size_t)(s - p) : strlen(p);
		if ((l == 1 && p[0] == '.') || (l == 2 && p[0] == '.' && p[1] == '.'))
			die(E_PORTDIR, "refused: the port folder has a . or .. component");
		p += l;
		if (*p == '/')
			p++;
	}
	/* lexically under the ports folder before root opens anything (no existence oracle) */
	if (strncmp(arg, P_PORTS "/", pl + 1) || arg[pl + 1] == '\0')
		die(E_PORTDIR, "refused: the port folder is not under " P_PORTS "/");
	fd = open(arg, O_PATH | O_DIRECTORY | O_CLOEXEC);
	if (fd < 0)
		die(E_PORTDIR, "refused: the port folder is not a folder");
	fmt(proc, sizeof(proc), "/proc/self/fd/%d", fd);
	n = readlink(proc, real, sizeof(real) - 1);
	close(fd);
	if (n < 0)
		die(E_PORTDIR, "refused: cannot resolve the port folder (%s)", strerror(errno));
	real[n] = '\0';
	if ((size_t)n <= pl + 1 || strncmp(real, P_PORTS, pl) || real[pl] != '/')
		die(E_PORTDIR, "refused: the port folder is not under " P_PORTS "/");
}

/* ---- The glibc slot on BOOT (same manifest as the init's slots.sh) --------------------- */

static int is_hex(const char *s, size_t n)
{
	size_t i;

	for (i = 0; i < n; i++)
		if (!((s[i] >= '0' && s[i] <= '9') || (s[i] >= 'a' && s[i] <= 'f')))
			return 0;
	return 1;
}

/*
 * The BOOT path of the glibc slot file and its size, from BOOT/<console>/SLOTS (or
 * SLOTS.old when SLOTS has no usable glibc line), lines as in initramfs/lib/slots.sh:
 *   slot glibc slot/glibc-<sha12> <sha256> <bytes> <lower|->
 * This is the one place that knows the runtime path of the slot (node 3.2 adds it).
 */
static int glibc_slot_path(char *path, size_t cap, unsigned long long *size)
{
	static char buf[1 << 20];
	static const char *const manifests[] = { "SLOTS", "SLOTS.old" };
	char console[40], mpath[PATH_MAX], want[48];
	ssize_t n;
	size_t i;

	n = read_small(P_BOARD, console, sizeof(console));
	while (n > 0 && console[n - 1] == '\n')
		console[--n] = '\0';
	if (n <= 0)
		return -1;
	for (i = 0; i < (size_t)n; i++)
		if (!((console[i] >= 'a' && console[i] <= 'z') || (console[i] >= '0' && console[i] <= '9')))
			return -1;
	fmt(want, sizeof(want), "console %s", console);

	for (i = 0; i < sizeof(manifests) / sizeof(manifests[0]); i++) {
		char *line, *save = NULL, *last = NULL;
		int nr = 0, ok_head = 1, got = 0;
		char file[64] = "";
		unsigned long long sz = 0;

		fmt(mpath, sizeof(mpath), P_BOOT "/%s/%s", console, manifests[i]);
		n = read_small(mpath, buf, sizeof(buf));
		if (n <= 0 || buf[n - 1] != '\n')
			continue;
		for (line = strtok_r(buf, "\n", &save); line; line = strtok_r(NULL, "\n", &save)) {
			char *t[7], *sp = NULL, *w;
			int k = 0;

			nr++;
			last = line;
			if (nr == 1 && strcmp(line, "lume-slots 1"))
				ok_head = 0;
			if (nr == 3 && strcmp(line, want))
				ok_head = 0;
			if (strncmp(line, "slot glibc ", 11))
				continue;
			for (w = strtok_r(line, " ", &sp); w && k < 7; w = strtok_r(NULL, " ", &sp))
				t[k++] = w;
			if (k != 6 || strlen(t[3]) != 64 || !is_hex(t[3], 64) || strlen(t[4]) > 15)
				continue;
			char expect[40];
			fmt(expect, sizeof(expect), "slot/glibc-%.12s", t[3]);
			if (strcmp(t[2], expect) || t[4][0] == '\0' || strspn(t[4], "0123456789") != strlen(t[4]))
				continue;
			memcpy(file, t[2], strlen(t[2]) + 1);
			sz = strtoull(t[4], NULL, 10);
			got = 1;
		}
		if (!ok_head || !got || !last || strncmp(last, "end ", 4))
			continue;
		fmt(path, cap, P_BOOT "/%s/%s", console, file);
		*size = sz;
		return 0;
	}
	return -1;
}

/* An open squashfs file: regular, the size the manifest says (when known), squashfs magic. */
static int open_squashfs(const char *path, unsigned long long size, int need_root_owner)
{
	struct stat st;
	char magic[4];
	int fd = open(path, O_RDONLY | O_NOFOLLOW | O_CLOEXEC);

	if (fd < 0)
		return -1;
	if (fstat(fd, &st) || !S_ISREG(st.st_mode) ||
	    (size && (unsigned long long)st.st_size != size) ||
	    (need_root_owner && (st.st_uid != 0 || (st.st_mode & (S_IWGRP | S_IWOTH)))) ||
	    pread(fd, magic, 4, 0) != 4 || memcmp(magic, SQUASHFS_MAGIC_LE, 4)) {
		close(fd);
		errno = EINVAL;
		return -1;
	}
	return fd;
}

/* ---- Loop devices and squashfs mounts --------------------------------------------------- */

#if !defined(LUME_GLIBC_TEST_ROOT) || defined(LUME_GLIBC_TEST_REAL_LOOP)
/* Attach backing fd read-only and autoclear; returns the open loop fd, its path in dev. */
static int loop_attach(int backing, char *dev, size_t cap)
{
	int tries;

	for (tries = 0; tries < 8; tries++) {
		struct loop_config cfg;
		struct stat st;
		int ctl, nr, fd;

		ctl = open("/dev/loop-control", O_RDWR | O_CLOEXEC);
		if (ctl < 0)
			return -1;
		nr = ioctl(ctl, LOOP_CTL_GET_FREE);
		close(ctl);
		if (nr < 0)
			return -1;
		fmt(dev, cap, "/dev/loop%d", nr);
		fd = open(dev, O_RDONLY | O_CLOEXEC);
		if (fd < 0)
			return -1;
		if (fstat(fd, &st) || !S_ISBLK(st.st_mode) || major(st.st_rdev) != 7) {
			close(fd);
			errno = ENODEV;
			return -1;
		}
		memset(&cfg, 0, sizeof(cfg));
		cfg.fd = (unsigned)backing;
		cfg.info.lo_flags = LO_FLAGS_READ_ONLY | LO_FLAGS_AUTOCLEAR;
		if (ioctl(fd, LOOP_CONFIGURE, &cfg) == 0)
			return fd;
		if (errno == EBUSY) {
			close(fd);
			continue;	/* taken between GET_FREE and CONFIGURE: next one */
		}
		if (errno != EINVAL && errno != ENOTTY) {
			close(fd);
			return -1;
		}
		/* kernel before 5.8: LOOP_SET_FD then LOOP_SET_STATUS64 */
		if (ioctl(fd, LOOP_SET_FD, backing)) {
			int e = errno;
			close(fd);
			if (e == EBUSY)
				continue;
			errno = e;
			return -1;
		}
		if (ioctl(fd, LOOP_SET_STATUS64, &cfg.info)) {
			int e = errno;
			if (ioctl(fd, LOOP_CLR_FD, 0))
				say("failed to release %s after a failed setup", dev);
			close(fd);
			errno = e;
			return -1;
		}
		return fd;
	}
	errno = EBUSY;
	return -1;
}

/* Mount squashfs file fd (path only for the messages) read-only on target. */
static int mount_squashfs(int backing, const char *path, const char *target)
{
	char dev[32];
	int lfd, rc;

	(void)path;
	lfd = loop_attach(backing, dev, sizeof(dev));
	if (lfd < 0)
		return -1;
	rc = mount(dev, target, "squashfs", MS_RDONLY | MS_NOSUID | MS_NODEV, NULL);
	int e = errno;
	close(lfd);	/* autoclear: the loop goes away with the mount (or now, on failure) */
	errno = e;
	return rc;
}
#else
/*
 * Test hook (host tests run in a user namespace, where neither the loop devices nor squashfs
 * can be mounted; LUME_GLIBC_TEST_REAL_LOOP keeps the real code, for a compile check only):
 * the squashfs is checked as above, then its extracted copy "<path>.d"
 * (unsquashfs) is bind-mounted read-only, nosuid, nodev in its place.
 */
static int mount_squashfs(int backing, const char *path, const char *target)
{
	char d[PATH_MAX], real[PATH_MAX];
	ssize_t n;

	(void)backing;
	fmt(d, sizeof(d), "%s.d", path);
	if (mount(d, target, NULL, MS_BIND, NULL))
		return -1;
	/* the remount needs the new mount's own path, not the fd of the folder under it */
	if (!strncmp(target, "/proc/self/fd/", 14)) {
		n = readlink(target, real, sizeof(real) - 1);
		if (n < 0)
			return -1;
		real[n] = '\0';
		target = real;
	}
	return mount(NULL, target, NULL, MS_REMOUNT | MS_BIND | MS_RDONLY | MS_NOSUID | MS_NODEV, NULL);
}
#endif

/* ---- mountinfo -------------------------------------------------------------------------- */

static char *read_mountinfo(void)
{
	size_t cap = 65536, len = 0;
	char *buf = malloc(cap);
	int fd = open("/proc/self/mountinfo", O_RDONLY | O_CLOEXEC);

	if (!buf || fd < 0)
		die(E_SETUP, "cannot read the mount table");
	for (;;) {
		ssize_t n;
		if (len + 1 >= cap) {
			char *nb;
			if (cap >= (8u << 20))
				die(E_SETUP, "mount table too large");
			nb = realloc(buf, cap * 2);
			if (!nb)
				die(E_SETUP, "out of memory");
			buf = nb;
			cap *= 2;
		}
		n = read(fd, buf + len, cap - 1 - len);
		if (n < 0 && errno == EINTR)
			continue;
		if (n < 0)
			die(E_SETUP, "cannot read the mount table");
		if (n == 0)
			break;
		len += (size_t)n;
	}
	close(fd);
	buf[len] = '\0';
	return buf;
}

/* The mount point (5th field, \ooo decoded) of mountinfo line l into out. */
static int mount_point(const char *l, char *out, size_t cap)
{
	const char *p = l;
	size_t o = 0;
	int k;

	for (k = 0; k < 4; k++) {
		p = strchr(p, ' ');
		if (!p)
			return -1;
		p++;
	}
	while (*p && *p != ' ' && *p != '\n') {
		char c = *p;
		if (c == '\\' && p[1] >= '0' && p[1] <= '3' && p[2] >= '0' && p[2] <= '7' && p[3] >= '0' && p[3] <= '7') {
			c = (char)(((p[1] - '0') << 6) | ((p[2] - '0') << 3) | (p[3] - '0'));
			p += 3;
		}
		if (o + 1 >= cap)
			return -1;
		out[o++] = c;
		p++;
	}
	out[o] = '\0';
	return 0;
}

static int is_mount_point(const char *path)
{
	char *mi = read_mountinfo(), *l, mp[PATH_MAX];
	int hit = 0;

	for (l = mi; *l; ) {
		char *e = strchr(l, '\n');
		if (mount_point(l, mp, sizeof(mp)) == 0 && !strcmp(mp, path))
			hit = 1;
		if (!e)
			break;
		l = e + 1;
	}
	free(mi);
	return hit;
}

/* Top-level mounts strictly below dir (none nested in another of the list). */
static int submounts(const char *dir, char (*out)[PATH_MAX], int max)
{
	char *mi = read_mountinfo(), *l, mp[PATH_MAX];
	size_t dl = strlen(dir);
	int n = 0, i, j;

	for (l = mi; *l; ) {
		char *e = strchr(l, '\n');
		if (mount_point(l, mp, sizeof(mp)) == 0 && !strncmp(mp, dir, dl) && mp[dl] == '/') {
			for (i = 0; i < n && strcmp(out[i], mp); i++)
				;
			if (i == n) {
				if (n == max)
					die(E_SETUP, "too many mounts below %s", dir);
				memcpy(out[n++], mp, strlen(mp) + 1);
			}
		}
		if (!e)
			break;
		l = e + 1;
	}
	free(mi);
	/* keep only the top-level ones: a nested mount moves with its parent */
	for (i = 0; i < n; i++) {
		for (j = 0; j < n; j++) {
			size_t jl = strlen(out[j]);
			if (i != j && !strncmp(out[i], out[j], jl) && out[i][jl] == '/') {
				memmove(out[i], out[n - 1], PATH_MAX);
				n--;
				i--;
				break;
			}
		}
	}
	return n;
}

/* ---- Building the namespace ------------------------------------------------------------- */

static void mkdir_or_die(const char *p, mode_t m)
{
	if (mkdir(p, m) && errno != EEXIST)
		die(E_SETUP, "cannot create %s (%s)", p, strerror(errno));
}

/* The original folder src bind-mounted on dst, read-only, nosuid, nodev (not recursive). */
static void bind_ro(const char *src, const char *dst)
{
	struct stat st;

	if (lstat(dst, &st) || !S_ISDIR(st.st_mode))
		die(E_SETUP, "%s is not a folder", dst);
	if (mount(src, dst, NULL, MS_BIND, NULL))
		die(E_SETUP, "cannot bind %s on %s (%s)", src, dst, strerror(errno));
	if (mount(NULL, dst, NULL, MS_REMOUNT | MS_BIND | MS_RDONLY | MS_NOSUID | MS_NODEV, NULL))
		die(E_SETUP, "cannot make %s read-only (%s)", dst, strerror(errno));
}

static int ends_with(const char *s, size_t l, const char *suffix)
{
	size_t n = strlen(suffix);

	return l >= n && !memcmp(s + l - n, suffix, n);
}

/*
 * Is name (top level of /lib or /usr/lib) an Alpine library the glibc loader must not see?
 * Every *.so and *.so.* except the musl loader, its libc.musl link and the base's link names.
 */
static int hidden_lib(const char *name)
{
	size_t l = strlen(name);

	if (!(l > 3 && ends_with(name, l, ".so")) && !strstr(name, ".so."))
		return 0;
	if (l > 13 && !strncmp(name, "ld-musl-", 8) && ends_with(name, l, ".so.1"))
		return 0;
	if (l > 15 && !strncmp(name, "libc.musl-", 10) && ends_with(name, l, ".so.1"))
		return 0;
	if (!strcmp(name, LOADER) || !strcmp(name, TRIPLET))
		return 0;
	return 1;
}

/*
 * A whiteout (char device 0/0) in the overlay's upper folder up for every Alpine library of
 * dir that hidden_lib() names, regular files and symlinks only (subfolders stay visible).
 */
static void hide_alpine_libs(const char *dir, const char *up)
{
	struct dirent *e;
	DIR *d;
	int ufd;

	ufd = open(up, O_RDONLY | O_DIRECTORY | O_NOFOLLOW | O_CLOEXEC);
	if (ufd < 0)
		die(E_SETUP, "cannot open %s (%s)", up, strerror(errno));
	d = opendir(dir);
	if (!d)
		die(E_SETUP, "cannot list %s (%s)", dir, strerror(errno));
	for (;;) {
		unsigned char type;

		errno = 0;
		e = readdir(d);
		if (!e) {
			if (errno)
				die(E_SETUP, "cannot list %s (%s)", dir, strerror(errno));
			break;
		}
		if (!hidden_lib(e->d_name))
			continue;
		type = e->d_type;
		if (type == DT_UNKNOWN) {
			struct stat st;
			if (fstatat(dirfd(d), e->d_name, &st, AT_SYMLINK_NOFOLLOW))
				die(E_SETUP, "cannot stat %s/%s (%s)", dir, e->d_name, strerror(errno));
			type = S_ISREG(st.st_mode) ? DT_REG : S_ISLNK(st.st_mode) ? DT_LNK : DT_UNKNOWN;
		}
		if (type != DT_REG && type != DT_LNK)
			continue;
		if (mknodat(ufd, e->d_name, S_IFCHR | 0000, makedev(0, 0)))
			die(E_SETUP, "cannot hide %s/%s from the glibc loader: overlay whiteout failed (%s)",
			    dir, e->d_name, strerror(errno));
	}
	if (closedir(d) || close(ufd))
		die(E_SETUP, "cannot list %s (%s)", dir, strerror(errno));
}

/* Overlay with a tmpfs upper on dir, the mounts below it kept on top; hide_libs: see above. */
static void overlay_dir(const char *dir, const char *tag, const char *staging, int hide_libs)
{
	static char subs[MAX_SUBMOUNTS][PATH_MAX];
	char keep[PATH_MAX], up[PATH_MAX], work[PATH_MAX], base[PATH_MAX], opts[3 * PATH_MAX + 64];
	struct stat st;
	int n, i;

	if (lstat(dir, &st) || !S_ISDIR(st.st_mode))
		die(E_SETUP, "%s is not a folder", dir);
	fmt(base, sizeof(base), "%s/%s", staging, tag);
	fmt(up, sizeof(up), "%s/upper", base);
	fmt(work, sizeof(work), "%s/work", base);
	mkdir_or_die(base, 0700);
	mkdir_or_die(up, 0755);
	mkdir_or_die(work, 0700);
	if (hide_libs)
		hide_alpine_libs(dir, up);

	n = submounts(dir, subs, MAX_SUBMOUNTS);
	for (i = 0; i < n; i++) {
		fmt(keep, sizeof(keep), "%s/keep-%s-%d", staging, tag, i);
		if (stat(subs[i], &st))
			die(E_SETUP, "cannot stat the mount %s (%s)", subs[i], strerror(errno));
		if (S_ISDIR(st.st_mode)) {
			mkdir_or_die(keep, 0700);
		} else {
			int fd = open(keep, O_WRONLY | O_CREAT | O_EXCL | O_NOFOLLOW | O_CLOEXEC, 0600);
			if (fd < 0)
				die(E_SETUP, "cannot create %s (%s)", keep, strerror(errno));
			close(fd);
		}
		if (mount(subs[i], keep, NULL, MS_MOVE, NULL))
			die(E_SETUP, "cannot move the mount %s aside (%s)", subs[i], strerror(errno));
	}

	fmt(opts, sizeof(opts), "lowerdir=%s,upperdir=%s,workdir=%s", dir, up, work);
	if (mount("overlay", dir, "overlay", MS_NOSUID | MS_NODEV, opts))
		die(E_SETUP, "cannot mount the overlay on %s (%s)", dir, strerror(errno));

	for (i = 0; i < n; i++) {
		fmt(keep, sizeof(keep), "%s/keep-%s-%d", staging, tag, i);
		if (mount(keep, subs[i], NULL, MS_MOVE, NULL))
			die(E_SETUP, "cannot move the mount %s back (%s)", subs[i], strerror(errno));
	}
}

/* A symlink at link pointing to target, replacing a file or symlink already there. */
static void put_link(const char *target, const char *link)
{
	struct stat st;

	if (lstat(link, &st) == 0) {
		if (S_ISDIR(st.st_mode))
			die(E_SETUP, "%s already exists as a folder", link);
		if (unlink(link))
			die(E_SETUP, "cannot replace %s (%s)", link, strerror(errno));
	}
	if (symlink(target, link))
		die(E_SETUP, "cannot create %s (%s)", link, strerror(errno));
}

static void write_marker(void)
{
	char id[64];
	size_t len;
	int fd;

	if (ns_id(id, sizeof(id)))
		die(E_SETUP, "cannot read the mount namespace id");
	fd = open(P_MARKER, O_WRONLY | O_CREAT | O_EXCL | O_NOFOLLOW | O_CLOEXEC, 0400);
	if (fd < 0)
		die(E_SETUP, "cannot write the namespace marker (%s)", strerror(errno));
	len = strlen(id);
	if (write(fd, id, len) != (ssize_t)len || fchmod(fd, 0400) || close(fd))
		die(E_SETUP, "cannot write the namespace marker (%s)", strerror(errno));
}

/* Append folder s (n bytes) as a line of out unless it is there already. */
static void path_add(char *out, size_t cap, const char *s, size_t n)
{
	const char *p = out;
	size_t len = strlen(out);

	while (*p) {
		const char *e = strchr(p, '\n');
		if ((size_t)(e - p) == n && !memcmp(p, s, n))
			return;
		p = e + 1;
	}
	if (len + n + 2 > cap)
		die(E_SETUP, "the musl library path is too long");
	memcpy(out + len, s, n);
	out[len + n] = '\n';
	out[len + n + 1] = '\0';
}

/*
 * /etc/ld-musl-<arch>.path (in the /etc overlay): the copies of /lib and /usr/lib first, then
 * the folders of Alpine's own file (musl's default when there is none), /lib and /usr/lib
 * replaced by their copies, duplicates dropped. musl separates the folders by ':' or newline.
 */
static void write_musl_path(void)
{
	static char old[8192], out[16384];
	const size_t ll = strlen(P_LIB), ul = strlen(P_USRLIB);
	struct stat st;
	const char *p;
	size_t len;
	int fd;

	out[0] = '\0';
	path_add(out, sizeof(out), P_MUSL_LIB, strlen(P_MUSL_LIB));
	path_add(out, sizeof(out), P_MUSL_USRLIB, strlen(P_MUSL_USRLIB));
	if (lstat(P_MUSL_PATH, &st) == 0) {
		if (read_small(P_MUSL_PATH, old, sizeof(old)) < 0)
			die(E_SETUP, "cannot read " P_MUSL_PATH " (not a small regular file)");
		if (unlink(P_MUSL_PATH))
			die(E_SETUP, "cannot replace " P_MUSL_PATH " (%s)", strerror(errno));
	} else if (errno == ENOENT) {
		fmt(old, sizeof(old), "%s:%s:%s", P_LIB, P_USRLOCALLIB, P_USRLIB);
	} else {
		die(E_SETUP, "cannot stat " P_MUSL_PATH " (%s)", strerror(errno));
	}
	for (p = old; *p; ) {
		size_t n = strcspn(p, ":\n");

		if (n == ll && !memcmp(p, P_LIB, n))
			path_add(out, sizeof(out), P_MUSL_LIB, strlen(P_MUSL_LIB));
		else if (n == ul && !memcmp(p, P_USRLIB, n))
			path_add(out, sizeof(out), P_MUSL_USRLIB, strlen(P_MUSL_USRLIB));
		else if (n > 0)
			path_add(out, sizeof(out), p, n);
		p += n;
		if (*p)
			p++;
	}
	fd = open(P_MUSL_PATH, O_WRONLY | O_CREAT | O_EXCL | O_NOFOLLOW | O_CLOEXEC, 0644);
	if (fd < 0)
		die(E_SETUP, "cannot write " P_MUSL_PATH " (%s)", strerror(errno));
	len = strlen(out);
	if (write(fd, out, len) != (ssize_t)len || fchmod(fd, 0644) || close(fd))
		die(E_SETUP, "cannot write " P_MUSL_PATH " (%s)", strerror(errno));
}

static void check_base(void)
{
	struct stat st;

	if (lstat(BASE_LIBDIR, &st) || !S_ISDIR(st.st_mode))
		die(E_BASE, "the glibc base has no " TRIPLET " library folder");
	if (stat(P_LIB "/" LOADER, &st) || !S_ISREG(st.st_mode))
		die(E_BASE, "the glibc base has no loader " LOADER);
	if (stat(P_ETC "/ld.so.cache", &st) || !S_ISREG(st.st_mode))
		die(E_BASE, "the glibc base has no ld.so.cache");
}

/* ---- gcompat test detour (sdl3-runtime D6; TEMPORARY, removed in task 4.2) -------------- */

/* 1 when the flag file is a regular file of root (never followed); else 0, today's path. */
static int gcompat_detour(void)
{
	struct stat st;

	if (lstat(P_DETOUR, &st)) {
		if (errno != ENOENT && errno != ENOTDIR)
			say("ignoring the gcompat detour flag (%s)", strerror(errno));
		return 0;
	}
	if (!S_ISREG(st.st_mode) || st.st_uid != 0) {
		say("ignoring the gcompat detour flag: not a regular file of root");
		return 0;
	}
	return 1;
}

static int root_only(const struct stat *st)
{
	return st->st_uid == 0 && !(st->st_mode & (S_IWGRP | S_IWOTH));
}

/*
 * The gcompat folder as an O_PATH fd (no symlink as its last component; its parent /run is
 * root's), checked with its files: root's, not writable by group or others, the files
 * regular (no symlink followed). Only root can change any of it after the check.
 */
static int open_gcompat(void)
{
	struct stat st;
	size_t i;
	int fd = open(P_GCOMPAT, O_PATH | O_DIRECTORY | O_NOFOLLOW | O_CLOEXEC);

	if (fd < 0)
		die(E_GCOMPAT, "gcompat detour on, but " P_GCOMPAT " is not a folder (%s)", strerror(errno));
	if (fstat(fd, &st) || !S_ISDIR(st.st_mode) || !root_only(&st))
		die(E_GCOMPAT, "gcompat detour on, but " P_GCOMPAT " is not root's or is writable by others");
	for (i = 0; i < NGCOMPAT_FILES; i++) {
		if (fstatat(fd, GCOMPAT_FILES[i], &st, AT_SYMLINK_NOFOLLOW) || !S_ISREG(st.st_mode) ||
		    !root_only(&st))
			die(E_GCOMPAT, "gcompat detour on, but " P_GCOMPAT "/%s is missing, not a regular "
			    "file of root or writable by others", GCOMPAT_FILES[i]);
	}
	return fd;
}

/* In the /lib overlay: the gcompat files (from P_BASE, where the folder is bound later). */
static void gcompat_links(void)
{
	char target[PATH_MAX], link[PATH_MAX];
	size_t i;

	for (i = 0; i < NGCOMPAT_FILES; i++) {
		fmt(target, sizeof(target), P_BASE "/%s", GCOMPAT_FILES[i]);
		fmt(link, sizeof(link), P_LIB "/%s", GCOMPAT_FILES[i]);
		put_link(target, link);
	}
	for (i = 0; i < NGCOMPAT_SONAMES; i++) {
		fmt(link, sizeof(link), P_LIB "/%s", GCOMPAT_SONAMES[i]);
		put_link("libgcompat.so.0", link);
	}
#ifdef GCOMPAT_MUSL_ALIAS
	struct stat st;

	if (lstat(P_LIB "/" GCOMPAT_MUSL_ALIAS, &st)) {
		if (errno != ENOENT)
			die(E_SETUP, "cannot stat " P_LIB "/" GCOMPAT_MUSL_ALIAS " (%s)", strerror(errno));
		put_link(MUSL_LOADER, P_LIB "/" GCOMPAT_MUSL_ALIAS);
	}
#endif
}

/* The checked gcompat folder bound on P_BASE: read-only, nosuid, nodev, exec allowed. */
static void bind_gcompat(int fd)
{
	char proc[64];
	struct stat st;

	fmt(proc, sizeof(proc), "/proc/self/fd/%d", fd);
	if (mount(proc, P_BASE, NULL, MS_BIND, NULL))
		die(E_SETUP, "cannot bind " P_GCOMPAT " (%s)", strerror(errno));
	if (mount(NULL, P_BASE, NULL, MS_REMOUNT | MS_BIND | MS_RDONLY | MS_NOSUID | MS_NODEV, NULL))
		die(E_SETUP, "cannot make the gcompat folder read-only (%s)", strerror(errno));
	close(fd);
	if (stat(P_LIB "/" LOADER, &st) || !S_ISREG(st.st_mode))
		die(E_GCOMPAT, "the gcompat loader " LOADER " is not reachable in /lib");
}

/* After the drop: the base's Vulkan driver file (port-run's, R36S) does not exist here. */
static void gcompat_env(void)
{
	const char *vk = getenv("VK_DRIVER_FILES");

	if (vk && !strncmp(vk, P_BASE "/", strlen(P_BASE) + 1) && unsetenv("VK_DRIVER_FILES"))
		die(E_EXEC, "cannot clean the environment");
}

/* ---- Runtimes ----------------------------------------------------------------------------- */

static const struct runtime *find_runtime(const char *name)
{
	size_t i;

	for (i = 0; i < NRUNTIMES; i++)
		if (!strcmp(RUNTIMES[i].name, name))
			return &RUNTIMES[i];
	return NULL;
}

static void unknown_runtime(const char *name)
{
	size_t i, l = strlen(name);
	int clean = l > 0 && l <= 64;

	for (i = 0; clean && i < l; i++)
		if (!strchr("abcdefghijklmnopqrstuvwxyzABCDEFGHIJKLMNOPQRSTUVWXYZ0123456789._-", name[i]))
			clean = 0;
	die(E_RT_UNKNOWN, "refused: runtime %s is not in the list", clean ? name : "(invalid name)");
}

/*
 * The runtime's mount point P_GAME_HOME/<dir> as an O_PATH fd, every component opened with
 * O_NOFOLLOW (no symlink anywhere), created as the game user's when missing.
 */
static int runtime_target(const struct runtime *rt, const struct user *u, char *real, size_t cap)
{
	char comp[PATH_MAX], proc[64];
	const char *p = P_GAME_HOME;
	struct stat st;
	ssize_t n;
	int fd, nfd;

	fd = open("/", O_PATH | O_DIRECTORY | O_CLOEXEC);
	if (fd < 0)
		return -1;
	while (*p) {
		const char *s;
		size_t l;

		while (*p == '/')
			p++;
		if (!*p)
			break;
		s = strchr(p, '/');
		l = s ? (size_t)(s - p) : strlen(p);
		if (l >= sizeof(comp)) {
			close(fd);
			return -1;
		}
		memcpy(comp, p, l);
		comp[l] = '\0';
		nfd = openat(fd, comp, O_PATH | O_DIRECTORY | O_NOFOLLOW | O_CLOEXEC);
		close(fd);
		if (nfd < 0)
			return -1;
		fd = nfd;
		p += l;
	}
	if (fstat(fd, &st) || (st.st_uid != 0 && st.st_uid != u->uid)) {
		close(fd);
		errno = EPERM;
		return -1;
	}
	nfd = openat(fd, rt->dir, O_PATH | O_DIRECTORY | O_NOFOLLOW | O_CLOEXEC);
	if (nfd < 0 && errno == ENOENT) {
		if (mkdirat(fd, rt->dir, 0755) ||
		    fchownat(fd, rt->dir, u->uid, u->gid, AT_SYMLINK_NOFOLLOW)) {
			close(fd);
			return -1;
		}
		nfd = openat(fd, rt->dir, O_PATH | O_DIRECTORY | O_NOFOLLOW | O_CLOEXEC);
	}
	close(fd);
	if (nfd < 0)
		return -1;
	if (fstat(nfd, &st) || (st.st_uid != 0 && st.st_uid != u->uid)) {
		close(nfd);
		errno = EPERM;
		return -1;
	}
	fmt(proc, sizeof(proc), "/proc/self/fd/%d", nfd);
	n = readlink(proc, real, cap - 1);
	if (n < 0) {
		close(nfd);
		return -1;
	}
	real[n] = '\0';
	return nfd;
}

/* Mount runtime rt (as root, inside our namespace) on its folder of the game's home. */
static void mount_runtime(const struct runtime *rt, const struct user *u)
{
	char src[PATH_MAX], real[PATH_MAX], proc[64];
	int sfd, tfd;

	fmt(src, sizeof(src), P_RT_SYSTEM "/%s.squashfs", rt->name);
	sfd = open_squashfs(src, 0, 0);
	if (sfd < 0) {
		fmt(src, sizeof(src), P_RT_CARD "/%s.squashfs", rt->name);
		sfd = open_squashfs(src, 0, 0);
	}
	if (sfd < 0)
		die(E_RT_MISSING, "runtime %s is not on the card nor in the system", rt->name);
	tfd = runtime_target(rt, u, real, sizeof(real));
	if (tfd < 0)
		die(E_RT_TARGET, "refused: bad mount point for runtime %s (%s)", rt->name, strerror(errno));
	if (is_mount_point(real))
		die(E_RT_TARGET, "refused: runtime %s is already mounted", rt->name);
	fmt(proc, sizeof(proc), "/proc/self/fd/%d", tfd);
	if (mount_squashfs(sfd, src, proc))
		die(E_SETUP, "cannot mount runtime %s (%s)", rt->name, strerror(errno));
	close(tfd);
	close(sfd);
}

/* ---- Privilege drop ------------------------------------------------------------------------ */

static void drop_to(const struct user *u)
{
	struct __user_cap_header_struct hdr = { _LINUX_CAPABILITY_VERSION_3, 0 };
	struct __user_cap_data_struct cap[2];
	gid_t gl[MAX_GROUPS + 1];
	uid_t ru, eu, su;
	gid_t rg, eg, sg;
	int n, i;

	if (prctl(PR_CAP_AMBIENT, PR_CAP_AMBIENT_CLEAR_ALL, 0, 0, 0) && errno != EINVAL)
		die(E_DROP, "cannot clear the ambient capabilities (%s)", strerror(errno));
	if (setgroups((size_t)u->ngroups, u->groups))
		die(E_DROP, "setgroups failed (%s)", strerror(errno));
	if (setresgid(u->gid, u->gid, u->gid))
		die(E_DROP, "setresgid failed (%s)", strerror(errno));
	if (setresuid(u->uid, u->uid, u->uid))
		die(E_DROP, "setresuid failed (%s)", strerror(errno));
	if (prctl(PR_SET_NO_NEW_PRIVS, 1, 0, 0, 0))
		die(E_DROP, "cannot set NO_NEW_PRIVS (%s)", strerror(errno));

	/* verify: the ids, the groups, no capability, and root cannot come back */
	if (getresuid(&ru, &eu, &su) || ru != u->uid || eu != u->uid || su != u->uid ||
	    getresgid(&rg, &eg, &sg) || rg != u->gid || eg != u->gid || sg != u->gid)
		die(E_DROP, "the ids are not the game user's after the drop");
	n = getgroups(MAX_GROUPS + 1, gl);
	if (n != u->ngroups)
		die(E_DROP, "the groups are not the game user's after the drop");
	for (i = 0; i < n; i++)
		if (gl[i] != u->groups[i])
			die(E_DROP, "the groups are not the game user's after the drop");
	if (syscall(SYS_capget, &hdr, cap))
		die(E_DROP, "capget failed (%s)", strerror(errno));
	for (i = 0; i < 2; i++)
		if (cap[i].effective || cap[i].permitted || cap[i].inheritable)
			die(E_DROP, "capabilities left after the drop");
	if (setresuid(0, 0, 0) == 0 || setresgid(0, 0, 0) == 0 || prctl(PR_GET_NO_NEW_PRIVS, 0, 0, 0, 0) != 1)
		die(E_DROP, "root can be regained after the drop");
}

/* glibc's unsecure environment list (sysdeps/generic/unsecvars.h) and every LD_* name */
static void clean_env(void)
{
	static const char *const bad[] = {
		"GCONV_PATH", "GETCONF_DIR", "GLIBC_TUNABLES", "HOSTALIASES", "LOCALDOMAIN",
		"LOCPATH", "MALLOC_TRACE", "NIS_PATH", "NLSPATH", "RESOLV_HOST_CONF",
		"RES_OPTIONS", "TZDIR",
	};
	extern char **environ;
	size_t i;
	int again = 1;

	for (i = 0; i < sizeof(bad) / sizeof(bad[0]); i++)
		if (unsetenv(bad[i]))
			die(E_EXEC, "cannot clean the environment");
	while (again) {
		char **e;
		again = 0;
		for (e = environ; e && *e; e++) {
			if (!strncmp(*e, "LD_", 3)) {
				char name[256];
				const char *eq = strchr(*e, '=');
				size_t l = eq ? (size_t)(eq - *e) : strlen(*e);
				if (l >= sizeof(name))
					die(E_EXEC, "cannot clean the environment");
				memcpy(name, *e, l);
				name[l] = '\0';
				if (unsetenv(name))
					die(E_EXEC, "cannot clean the environment");
				again = 1;
				break;
			}
		}
	}
}

/* ---- Subcommands ---------------------------------------------------------------------------- */

static void usage(void)
{
	die(E_USAGE, "usage: lume-glibc run [--runtime NAME]... PORT_DIR -- COMMAND [ARG]... | lume-glibc runtime NAME");
}

static int cmd_run(int argc, char **argv)
{
	const struct runtime *rts[MAX_RT_ARGS];
	char slot[PATH_MAX], staging[] = P_BASE;
	unsigned long long size;
	struct user u;
	int nrt = 0, i = 2, sfd = -1, gfd = -1, gc, cmd;
	const char *dir;

	while (i < argc && !strcmp(argv[i], "--runtime")) {
		if (i + 1 >= argc || nrt == MAX_RT_ARGS)
			usage();
		rts[nrt] = find_runtime(argv[i + 1]);
		if (!rts[nrt])
			unknown_runtime(argv[i + 1]);
		nrt++;
		i += 2;
	}
	if (i + 2 >= argc || strcmp(argv[i + 1], "--") || argv[i + 2][0] == '\0')
		usage();
	dir = argv[i];
	cmd = i + 2;

	check_root();
	lookup_game(&u);
	check_caller(&u);
	check_port_dir(dir);
	if (in_our_ns() != 0)
		die(E_NESTED, "refused: already inside a lume-glibc namespace");
	gc = gcompat_detour();
	if (gc) {
		/* checked here to refuse before any namespace; opened again inside it (a bind
		 * source must be a mount of the caller's namespace) */
		close(open_gcompat());
		say("gcompat test detour on (sdl3-runtime D6): the glibc base is not used");
	} else {
		if (glibc_slot_path(slot, sizeof(slot), &size))
			die(E_NOSLOT, "no glibc slot in the slot manifest of this console");
		sfd = open_squashfs(slot, size, 1);
		if (sfd < 0)
			die(E_NOSLOT, "the glibc slot file is missing or not a squashfs of the size in the manifest");
	}

	if (unshare(CLONE_NEWNS))
		die(E_SETUP, "unshare of the mount namespace failed (%s)", strerror(errno));
	if (mount(NULL, "/", NULL, MS_REC | MS_PRIVATE, NULL))
		die(E_SETUP, "cannot make the mounts private (%s)", strerror(errno));

	/* staging tmpfs on the base's mount point; the overlays hold it once it is detached */
	if (mount("tmpfs", staging, "tmpfs", MS_NOSUID | MS_NODEV | MS_NOEXEC, "size=1m,mode=0700"))
		die(E_SETUP, "cannot mount the staging tmpfs (%s)", strerror(errno));
	if (gc) {
		/* gcompat test detour: the Alpine libraries stay visible, no glibc names */
		overlay_dir(P_LIB, "lib", staging, 0);
		overlay_dir(P_ETC, "etc", staging, 0);
		gcompat_links();
	} else {
		/* the musl programs' view of the Alpine folders, taken before the overlays hide them */
		bind_ro(P_LIB, P_MUSL_LIB);
		bind_ro(P_USRLIB, P_MUSL_USRLIB);
		overlay_dir(P_LIB, "lib", staging, 1);
		overlay_dir(P_USRLIB, "usrlib", staging, 1);
		overlay_dir(P_ETC, "etc", staging, 0);
		put_link(BASE_LOADER, P_LIB "/" LOADER);
		put_link(BASE_LIBDIR, P_LIB "/" TRIPLET);
		put_link(BASE_LIBDIR, P_USRLIB "/" TRIPLET);
		put_link(BASE_LDCACHE, P_ETC "/ld.so.cache");
		write_musl_path();
	}
	write_marker();
	if (umount2(staging, MNT_DETACH))
		die(E_SETUP, "cannot detach the staging tmpfs (%s)", strerror(errno));

	if (gc) {
		gfd = open_gcompat();
		bind_gcompat(gfd);
	} else {
		if (mount_squashfs(sfd, slot, P_BASE))
			die(E_SETUP, "cannot mount the glibc slot (%s)", strerror(errno));
		close(sfd);
		check_base();
	}
	for (i = 0; i < nrt; i++)
		mount_runtime(rts[i], &u);

	drop_to(&u);
	/* from here on: the game user, for good */
	clean_env();
	if (gc)
		gcompat_env();
	execvp(argv[cmd], &argv[cmd]);
	die(E_EXEC, "exec of the port command failed (%s)", strerror(errno));
}

static int cmd_runtime(int argc, char **argv)
{
	const struct runtime *rt;
	struct user u;

	if (argc != 3)
		usage();
	rt = find_runtime(argv[2]);
	if (!rt)
		unknown_runtime(argv[2]);
	if (geteuid() != 0) {
		/* no privilege (NO_NEW_PRIVS inside the port): only tell whether run mounted it */
		char path[PATH_MAX];
		fmt(path, sizeof(path), P_GAME_HOME "/%s", rt->dir);
		if (is_mount_point(path))
			return E_OK;
		die(E_RT_NOTMOUNTED, "runtime %s is not mounted (port-run passes it to lume-glibc run --runtime)", rt->name);
	}
	lookup_game(&u);
	check_caller(&u);
	if (in_our_ns() != 1)
		die(E_RT_OUTSIDE, "refused: runtime %s asked outside a lume-glibc namespace", rt->name);
	mount_runtime(rt, &u);
	return E_OK;
}

int main(int argc, char **argv)
{
	sane_fds();
	umask(022);
#ifndef LUME_GLIBC_TEST_ROOT
	openlog("lume-glibc", LOG_PID, LOG_USER);
#endif
	if (argc < 2)
		usage();
	if (!strcmp(argv[1], "run"))
		return cmd_run(argc, argv);
	if (!strcmp(argv[1], "runtime"))
		return cmd_runtime(argc, argv);
	usage();
}
