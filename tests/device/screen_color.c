/*
 * screen_color: read, set and clear the colour properties of the display output (CTM and
 * GAMMA_LUT of the CRTC; launcher-adjustments D14, kernel patches 0040 to 0042).
 *
 *   screen_color show
 *   screen_color set <ctm> <lut>            leave the values there
 *   screen_color try <seconds> <ctm> <lut>  the same, then clear both, whatever happens to ssh
 *
 * <ctm>: nine numbers separated by commas (rows R, G, B), "none" to clear, "-" to leave alone.
 * <lut>: gain_r,gain_g,gain_b,offset_r,offset_g,offset_b (out = gain * in + offset, 0 to 1),
 *        "none" or "-".
 *
 * Only the DRM master may set a property. While a program holds the screen it is the master, so
 * the one ioctl that needs it goes through a duplicate of the program's own file (pidfd_getfd, as
 * lume-menu does), closed right after. With nobody on the screen, our own file is the master.
 * No client capability is set on the program's file and no frame of it is touched.
 *
 * Runs as root. Exit 0: done; 1: an error; 3: the driver refused the value (EINVAL);
 * 4: the kernel has no such property.
 */
#define _GNU_SOURCE
#include <dirent.h>
#include <errno.h>
#include <fcntl.h>
#include <signal.h>
#include <stdint.h>
#include <stdio.h>
#include <stdlib.h>
#include <string.h>
#include <sys/ioctl.h>
#include <sys/stat.h>
#include <sys/syscall.h>
#include <unistd.h>

/* The kernel uapi used here (include/uapi/drm/drm.h and drm_mode.h): the builder image has no
 * kernel headers, and the ABI is fixed. */
#define DRM_MODE_OBJECT_CRTC 0xcccccccc

struct drm_auth {
	uint32_t magic;
};

struct drm_mode_modeinfo {
	uint32_t clock;
	uint16_t h[5], v[5];
	uint32_t vrefresh, flags, type;
	char name[32];
};

struct drm_mode_card_res {
	uint64_t fb_id_ptr, crtc_id_ptr, connector_id_ptr, encoder_id_ptr;
	uint32_t count_fbs, count_crtcs, count_connectors, count_encoders;
	uint32_t min_width, max_width, min_height, max_height;
};

struct drm_mode_crtc {
	uint64_t set_connectors_ptr;
	uint32_t count_connectors, crtc_id, fb_id, x, y, gamma_size, mode_valid;
	struct drm_mode_modeinfo mode;
};

struct drm_mode_get_property {
	uint64_t values_ptr, enum_blob_ptr;
	uint32_t prop_id, flags;
	char name[32];
	uint32_t count_values, count_enum_blobs;
};

struct drm_mode_obj_get_properties {
	uint64_t props_ptr, prop_values_ptr;
	uint32_t count_props, obj_id, obj_type;
};

struct drm_mode_obj_set_property {
	uint64_t value;
	uint32_t prop_id, obj_id, obj_type;
};

struct drm_mode_get_blob {
	uint32_t blob_id, length;
	uint64_t data;
};

struct drm_mode_create_blob {
	uint64_t data;
	uint32_t length, blob_id;
};

struct drm_mode_destroy_blob {
	uint32_t blob_id;
};

struct drm_color_ctm {
	uint64_t matrix[9];
};

struct drm_color_lut {
	uint16_t red, green, blue, reserved;
};

#define DRM_IOCTL_AUTH_MAGIC		_IOW('d', 0x11, struct drm_auth)
#define DRM_IOCTL_SET_MASTER		_IO('d', 0x1e)
#define DRM_IOCTL_DROP_MASTER		_IO('d', 0x1f)
#define DRM_IOCTL_MODE_GETRESOURCES	_IOWR('d', 0xa0, struct drm_mode_card_res)
#define DRM_IOCTL_MODE_GETCRTC		_IOWR('d', 0xa1, struct drm_mode_crtc)
#define DRM_IOCTL_MODE_GETPROPERTY	_IOWR('d', 0xaa, struct drm_mode_get_property)
#define DRM_IOCTL_MODE_GETPROPBLOB	_IOWR('d', 0xac, struct drm_mode_get_blob)
#define DRM_IOCTL_MODE_OBJ_GETPROPERTIES _IOWR('d', 0xb9, struct drm_mode_obj_get_properties)
#define DRM_IOCTL_MODE_OBJ_SETPROPERTY	_IOWR('d', 0xba, struct drm_mode_obj_set_property)
#define DRM_IOCTL_MODE_CREATEPROPBLOB	_IOWR('d', 0xbd, struct drm_mode_create_blob)
#define DRM_IOCTL_MODE_DESTROYPROPBLOB	_IOWR('d', 0xbe, struct drm_mode_destroy_blob)

#ifndef SYS_pidfd_open
#define SYS_pidfd_open 434
#endif
#ifndef SYS_pidfd_getfd
#define SYS_pidfd_getfd 438
#endif

#define MAX_PROPS 64
#define MAX_LUT 1024

struct color {
	uint32_t crtc;
	uint32_t ctm_prop, lut_prop;
	uint64_t ctm_blob, lut_blob, lut_size;
};

static int xioctl(int fd, unsigned long req, void *arg)
{
	int r;

	do
		r = ioctl(fd, req, arg);
	while (r < 0 && (errno == EINTR || errno == EAGAIN));
	return r;
}

/* The first CRTC in use (or the first one) and its colour properties. */
static int read_color(int fd, struct color *c)
{
	uint32_t crtcs[8] = {0}, ids[MAX_PROPS];
	uint64_t values[MAX_PROPS];
	struct drm_mode_card_res res = {0};
	struct drm_mode_obj_get_properties props = {0};
	unsigned int i;

	memset(c, 0, sizeof(*c));
	res.crtc_id_ptr = (uintptr_t)crtcs;
	res.count_crtcs = 8;
	if (xioctl(fd, DRM_IOCTL_MODE_GETRESOURCES, &res) || !res.count_crtcs)
		return -1;
	c->crtc = crtcs[0];
	for (i = 0; i < res.count_crtcs && i < 8; i++) {
		struct drm_mode_crtc crtc = { .crtc_id = crtcs[i] };

		if (!xioctl(fd, DRM_IOCTL_MODE_GETCRTC, &crtc) && crtc.mode_valid) {
			c->crtc = crtcs[i];
			break;
		}
	}

	props.obj_id = c->crtc;
	props.obj_type = DRM_MODE_OBJECT_CRTC;
	props.props_ptr = (uintptr_t)ids;
	props.prop_values_ptr = (uintptr_t)values;
	props.count_props = MAX_PROPS;
	if (xioctl(fd, DRM_IOCTL_MODE_OBJ_GETPROPERTIES, &props))
		return -1;
	for (i = 0; i < props.count_props && i < MAX_PROPS; i++) {
		struct drm_mode_get_property p = { .prop_id = ids[i] };

		if (xioctl(fd, DRM_IOCTL_MODE_GETPROPERTY, &p))
			continue;
		if (!strcmp(p.name, "CTM")) {
			c->ctm_prop = ids[i];
			c->ctm_blob = values[i];
		} else if (!strcmp(p.name, "GAMMA_LUT")) {
			c->lut_prop = ids[i];
			c->lut_blob = values[i];
		} else if (!strcmp(p.name, "GAMMA_LUT_SIZE")) {
			c->lut_size = values[i];
		}
	}
	return 0;
}

static int get_blob(int fd, uint64_t id, void *data, uint32_t size)
{
	struct drm_mode_get_blob b = {
		.blob_id = id, .length = size, .data = (uintptr_t)data,
	};

	if (xioctl(fd, DRM_IOCTL_MODE_GETPROPBLOB, &b))
		return -1;
	return b.length == size ? 0 : -1;
}

static void show(int fd, const struct color *c, int holder)
{
	static struct drm_color_lut lut[MAX_LUT];
	struct drm_color_ctm ctm;
	int i;

	printf("crtc=%u master=%d\n", c->crtc, holder);
	if (!c->ctm_prop)
		printf("ctm=unsupported\n");
	else if (!c->ctm_blob)
		printf("ctm=none\n");
	else if (get_blob(fd, c->ctm_blob, &ctm, sizeof(ctm)))
		printf("ctm=unreadable\n");
	else
		for (i = 0; i < 9; i++) {
			double v = (double)(ctm.matrix[i] & ~(1ULL << 63)) / 4294967296.0;

			printf("%s%.6f%s", i ? "," : "ctm=",
			       ctm.matrix[i] >> 63 ? -v : v, i == 8 ? "\n" : "");
		}

	if (!c->lut_prop)
		printf("lut=unsupported\n");
	else if (!c->lut_blob)
		printf("lut=none size=%u\n", (unsigned int)c->lut_size);
	else if (c->lut_size < 2 || c->lut_size > MAX_LUT ||
		 get_blob(fd, c->lut_blob, lut, c->lut_size * sizeof(lut[0])))
		printf("lut=unreadable\n");
	else
		printf("lut=%04x%04x%04x..%04x%04x%04x size=%u\n",
		       lut[0].red, lut[0].green, lut[0].blue,
		       lut[c->lut_size - 1].red, lut[c->lut_size - 1].green,
		       lut[c->lut_size - 1].blue, (unsigned int)c->lut_size);
}

/* AUTH_MAGIC is master-only: a file that is not the master gets EACCES first. */
static int is_master(int fd)
{
	struct drm_auth a = {0};

	return !xioctl(fd, DRM_IOCTL_AUTH_MAGIC, &a) || errno != EACCES;
}

/* A duplicate of the master file of the program on the screen, or -1. */
static int dup_master(dev_t card, int *holder)
{
	struct dirent *p, *f;
	DIR *proc = opendir("/proc");
	int found = -1;

	while (proc && found < 0 && (p = readdir(proc))) {
		char path[300];
		DIR *fds;
		int pid = atoi(p->d_name), pidfd;

		if (pid <= 0 || pid == getpid())
			continue;
		snprintf(path, sizeof(path), "/proc/%d/fd", pid);
		fds = opendir(path);
		if (!fds)
			continue;
		pidfd = syscall(SYS_pidfd_open, pid, 0);
		while (pidfd >= 0 && found < 0 && (f = readdir(fds))) {
			struct stat st;
			int fd;

			if (f->d_name[0] == '.')
				continue;
			snprintf(path, sizeof(path), "/proc/%d/fd/%s", pid, f->d_name);
			if (stat(path, &st) || !S_ISCHR(st.st_mode) || st.st_rdev != card)
				continue;
			fd = syscall(SYS_pidfd_getfd, pidfd, atoi(f->d_name), 0);
			if (fd < 0)
				continue;
			if (is_master(fd)) {
				found = fd;
				*holder = pid;
			} else {
				close(fd);
			}
		}
		if (pidfd >= 0)
			close(pidfd);
		closedir(fds);
	}
	if (proc)
		closedir(proc);
	return found;
}

/* Sets one property to a new blob (size 0: to none). Returns an exit code. */
static int set_blob(int own, dev_t card, const struct color *c, const char *name,
		    uint32_t prop, void *data, uint32_t size)
{
	struct drm_mode_create_blob b = { .data = (uintptr_t)data, .length = size };
	struct drm_mode_obj_set_property s = {
		.prop_id = prop, .obj_id = c->crtc, .obj_type = DRM_MODE_OBJECT_CRTC,
	};
	int fd, holder = 0, err = 0, tries;

	if (!prop) {
		fprintf(stderr, "%s: this kernel has no such property\n", name);
		return 4;
	}
	/* blobs belong to the device: ours can go on the CRTC through any file */
	if (size && xioctl(own, DRM_IOCTL_MODE_CREATEPROPBLOB, &b)) {
		fprintf(stderr, "%s: blob: %s\n", name, strerror(errno));
		return 1;
	}
	s.value = size ? b.blob_id : 0;

	/* the master changes while programs come and go: look again on EACCES */
	for (tries = 0; tries < 20; tries++) {
		fd = is_master(own) ? own : dup_master(card, &holder);
		if (fd < 0) {
			/* nobody: fails while another program is taking the screen */
			if (!xioctl(own, DRM_IOCTL_SET_MASTER, NULL))
				continue;
			err = EACCES;
		} else {
			err = xioctl(fd, DRM_IOCTL_MODE_OBJ_SETPROPERTY, &s) ? errno : 0;
			if (fd != own)
				close(fd);
		}
		if (err != EACCES && err != EBUSY)
			break;
		usleep(50000);
	}
	if (is_master(own))
		xioctl(own, DRM_IOCTL_DROP_MASTER, NULL);
	if (size) {
		struct drm_mode_destroy_blob d = { .blob_id = b.blob_id };

		/* the CRTC state keeps its own reference */
		xioctl(own, DRM_IOCTL_MODE_DESTROYPROPBLOB, &d);
	}
	if (err)
		fprintf(stderr, "%s: %s\n", name, strerror(err));
	return !err ? 0 : err == EINVAL ? 3 : 1;
}

static int parse(const char *text, double *v, int count)
{
	char *end;
	int i;

	for (i = 0; i < count; i++) {
		v[i] = strtod(text, &end);
		if (end == text || *end != (i == count - 1 ? '\0' : ','))
			return -1;
		text = end + 1;
	}
	return 0;
}

static int apply(int own, dev_t card, const struct color *c, const char *ctm_arg,
		 const char *lut_arg)
{
	static struct drm_color_lut lut[MAX_LUT];
	struct drm_color_ctm ctm;
	double v[9];
	unsigned int i, ch;
	int r = 0, r2 = 0;

	if (!strcmp(ctm_arg, "none")) {
		/* clearing what does not exist is not an error */
		r = c->ctm_prop ? set_blob(own, card, c, "CTM", c->ctm_prop, NULL, 0) : 0;
	} else if (strcmp(ctm_arg, "-")) {
		if (parse(ctm_arg, v, 9)) {
			fprintf(stderr, "bad ctm: %s\n", ctm_arg);
			return 1;
		}
		/* S31.32, sign and magnitude */
		for (i = 0; i < 9; i++)
			ctm.matrix[i] = (uint64_t)((v[i] < 0 ? -v[i] : v[i]) * 4294967296.0 + 0.5) |
					(v[i] < 0 ? 1ULL << 63 : 0);
		r = set_blob(own, card, c, "CTM", c->ctm_prop, &ctm, sizeof(ctm));
	}

	if (!strcmp(lut_arg, "none")) {
		r2 = c->lut_prop ? set_blob(own, card, c, "GAMMA_LUT", c->lut_prop, NULL, 0) : 0;
	} else if (strcmp(lut_arg, "-")) {
		if (parse(lut_arg, v, 6)) {
			fprintf(stderr, "bad lut: %s\n", lut_arg);
			return 1;
		}
		if (c->lut_prop && (c->lut_size < 2 || c->lut_size > MAX_LUT))
			return 1;
		for (i = 0; i < c->lut_size; i++) {
			uint16_t out[3];

			for (ch = 0; ch < 3; ch++) {
				double x = v[ch] * i / (c->lut_size - 1) + v[3 + ch];

				x = x < 0 ? 0 : x > 1 ? 1 : x;
				out[ch] = (uint16_t)(x * 65535.0 + 0.5);
			}
			lut[i] = (struct drm_color_lut){ .red = out[0], .green = out[1],
							 .blue = out[2] };
		}
		r2 = set_blob(own, card, c, "GAMMA_LUT", c->lut_prop, lut,
			      c->lut_size * sizeof(lut[0]));
	}
	return r ? r : r2;
}

int main(int argc, char **argv)
{
	struct color c;
	struct stat st;
	char path[32];
	int own = -1, i, r = 0, holder = 0, fd;
	unsigned int seconds = 0;
	int trying = argc == 5 && !strcmp(argv[1], "try");

	if (!(argc == 2 && !strcmp(argv[1], "show")) &&
	    !(argc == 4 && !strcmp(argv[1], "set")) && !trying) {
		fprintf(stderr, "usage: screen_color show | set <ctm> <lut> | try <seconds> <ctm> <lut>\n");
		return 1;
	}

	/* the display card: the one with a CRTC (a GPU has none) */
	for (i = 0; i < 4; i++) {
		snprintf(path, sizeof(path), "/dev/dri/card%d", i);
		own = open(path, O_RDWR | O_CLOEXEC);
		if (own < 0)
			continue;
		if (!read_color(own, &c) && !fstat(own, &st))
			break;
		close(own);
		own = -1;
	}
	if (own < 0) {
		fprintf(stderr, "no display card\n");
		return 1;
	}
	/* never stay in the way of a program that wants the screen */
	if (is_master(own))
		xioctl(own, DRM_IOCTL_DROP_MASTER, NULL);

	if (trying) {
		/* the end of the ssh session must not leave the colour behind */
		signal(SIGHUP, SIG_IGN);
		signal(SIGPIPE, SIG_IGN);
		signal(SIGINT, SIG_IGN);
		signal(SIGTERM, SIG_IGN);
		seconds = strtoul(argv[2], NULL, 10);
		if (seconds > 600)
			seconds = 600;
	}
	if (argc > 2)
		r = apply(own, st.st_rdev, &c, argv[argc - 2], argv[argc - 1]);

	fd = dup_master(st.st_rdev, &holder);
	if (fd >= 0)
		close(fd);
	if (read_color(own, &c))
		return 1;
	show(own, &c, holder);
	fflush(stdout);

	if (trying) {
		if (!r)
			while (seconds)
				seconds = sleep(seconds);
		if (apply(own, st.st_rdev, &c, "none", "none") && !r)
			r = 1;
		if (!read_color(own, &c) && (c.ctm_blob || c.lut_blob)) {
			fprintf(stderr, "the colour was not cleared\n");
			r = 1;
		}
	}
	close(own);
	return r;
}
