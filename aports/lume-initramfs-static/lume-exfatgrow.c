/*
 * lume-exfatgrow: grows an exFAT volume in place (launcher-adjustments 15.11, P-135). Linux and
 * exfatprogs have no exFAT resize. No data moves: the volume grows only into the room its tables
 * already have, the FAT up to the cluster heap and the allocation bitmap up to the end of its own
 * clusters.
 *
 *   lume-exfatgrow --plan [--mounted] <partition> <free sectors after it>
 *       prints "all|part|none <bytes gained> <new partition size in sectors>": all = the volume
 *       reaches the end of the free space, part = its tables end before. --mounted accepts the
 *       dirty flag, which the kernel sets while a volume is mounted (only for the panel).
 *   lume-exfatgrow --grow <partition> <backup file>
 *       grows to what the partition (already extended) allows; the sectors it changes go to the
 *       backup file first.
 *   lume-exfatgrow --restore <partition> <backup file>
 *       puts those sectors back, byte by byte.
 *   lume-exfatgrow --fix-boot <partition>
 *       a damaged main boot region (a power cut in its write) comes back from its copy; refused
 *       when the region is good or the copy is bad.
 *
 * Exit: 0 done, 1 refused or failed before any write ("refused: <reason>" on stderr), 2 failed
 * after the first write (restore it).
 *
 * Order of the writes, each flushed before the next, so that a power cut never leaves a volume
 * that loses data: the dirty flag (the next boot checks the volume), the new FAT entries and the
 * new bitmap bits (both outside the old volume), the backup boot region, the bitmap size (the
 * kernel accepts one larger than needed), and last the main boot region with the new size.
 */
#define _GNU_SOURCE
#define _FILE_OFFSET_BITS 64
#include <errno.h>
#include <fcntl.h>
#include <inttypes.h>
#include <stdarg.h>
#include <stdio.h>
#include <stdlib.h>
#include <string.h>
#include <unistd.h>

#define SECTOR 512u
#define BOOT_SECTORS 12u
#define DIRTY 0x0002u
#define MEDIA_FAILURE 0x0004u
#define MAX_CLUSTERS 0xFFFFFFF5u
#define MAGIC "LUMEXFG1"

struct vol {
	int fd;
	uint64_t part;                  /* partition size, sectors */
	uint8_t boot[BOOT_SECTORS * SECTOR];
	uint32_t fat_off, fat_len, heap_off, clusters, root;
	uint16_t flags;
	unsigned shift;                 /* sectors per cluster, log2 */
	uint64_t entry;                 /* byte offset of the bitmap's directory entry */
	uint32_t map_clu, map_alloc;    /* bitmap: first cluster, clusters it owns */
	uint64_t map_len;               /* bitmap: DataLength */
};

struct plan {
	const char *kind;
	uint32_t clusters;
	uint64_t length, part, bytes;
};

struct region {
	uint64_t off;
	uint32_t len;
	uint8_t *old, *new;
};

static int written;                     /* a write was made: a failure is exit 2 */
static long fail_after = -1;            /* test hook: stop after this many writes */

static void die(const char *fmt, ...)
{
	va_list ap;

	va_start(ap, fmt);
	fputs(written ? "failed: " : "refused: ", stderr);
	vfprintf(stderr, fmt, ap);
	fputc('\n', stderr);
	va_end(ap);
	exit(written ? 2 : 1);
}

static uint16_t get16(const uint8_t *p) { return (uint16_t)(p[0] | p[1] << 8); }
static uint32_t get32(const uint8_t *p) { return get16(p) | (uint32_t)get16(p + 2) << 16; }
static uint64_t get64(const uint8_t *p) { return get32(p) | (uint64_t)get32(p + 4) << 32; }
static void put32(uint8_t *p, uint32_t v) { for (int i = 0; i < 4; i++) p[i] = (uint8_t)(v >> (8 * i)); }
static void put64(uint8_t *p, uint64_t v) { put32(p, (uint32_t)v); put32(p + 4, (uint32_t)(v >> 32)); }

static void *alloc(size_t n)
{
	void *p = calloc(1, n ? n : 1);

	if (!p)
		die("out of memory");
	return p;
}

static void read_at(int fd, void *buf, size_t len, uint64_t off)
{
	uint8_t *p = buf;

	while (len) {
		ssize_t n = pread(fd, p, len, (off_t)off);

		if (n < 0 && errno == EINTR)
			continue;
		if (n <= 0)
			die("read error at byte %" PRIu64, off);
		p += n;
		off += (uint64_t)n;
		len -= (size_t)n;
	}
}

/* one write, on the medium when this returns */
static void write_at(int fd, const void *buf, size_t len, uint64_t off)
{
	const uint8_t *p = buf;

	if (fail_after >= 0 && fail_after-- == 0) {
		written = 1;
		die("test stop");
	}
	written = 1;
	while (len) {
		ssize_t n = pwrite(fd, p, len, (off_t)off);

		if (n < 0 && errno == EINTR)
			continue;
		if (n <= 0)
			die("write error at byte %" PRIu64, off);
		p += n;
		off += (uint64_t)n;
		len -= (size_t)n;
	}
	if (fsync(fd))
		die("flush error");
}

/* checksum of the boot region: sectors 0 to 10, without VolumeFlags and PercentInUse */
static uint32_t boot_sum(const uint8_t *b)
{
	uint32_t sum = 0;

	for (unsigned i = 0; i < 11 * SECTOR; i++)
		if (i != 106 && i != 107 && i != 112)
			sum = (sum << 31 | sum >> 1) + b[i];
	return sum;
}

static uint64_t cluster_off(const struct vol *v, uint32_t c)
{
	return ((uint64_t)v->heap_off + ((uint64_t)(c - 2) << v->shift)) * SECTOR;
}

static uint32_t fat_entry(const struct vol *v, uint32_t c)
{
	uint8_t e[4];

	read_at(v->fd, e, 4, (uint64_t)v->fat_off * SECTOR + (uint64_t)c * 4);
	return get32(e);
}

static void check_cluster(const struct vol *v, uint32_t c, const char *what)
{
	if (c < 2 || c - 2 >= v->clusters)
		die("bad cluster of the %s", what);
}

/* the allocation bitmap's entry in the root directory */
static void find_bitmap(struct vol *v)
{
	size_t size = (size_t)SECTOR << v->shift;
	uint8_t *buf = alloc(size);
	uint32_t c = v->root, steps = 0;

	for (;;) {
		check_cluster(v, c, "root directory");
		read_at(v->fd, buf, size, cluster_off(v, c));
		for (size_t i = 0; i < size; i += 32) {
			if (buf[i] == 0)
				die("no allocation bitmap");
			if (buf[i] == 0x81 && !(buf[i + 1] & 1)) {
				v->entry = cluster_off(v, c) + i;
				v->map_clu = get32(buf + i + 20);
				v->map_len = get64(buf + i + 24);
				free(buf);
				return;
			}
		}
		c = fat_entry(v, c);
		if (c == 0xFFFFFFFFu || ++steps > 4096)
			die("no allocation bitmap");
	}
}

static void open_vol(struct vol *v, const char *path, int rw, int mounted)
{
	const uint8_t *b = v->boot;
	uint64_t size, clu;
	off_t end;

	memset(v, 0, sizeof *v);
	v->fd = open(path, (rw ? O_RDWR : O_RDONLY) | O_CLOEXEC);
	if (v->fd < 0)
		die("cannot open %s: %s", path, strerror(errno));
	end = lseek(v->fd, 0, SEEK_END);
	if (end < (off_t)(24 * SECTOR))
		die("too small");
	v->part = (uint64_t)end / SECTOR;
	read_at(v->fd, v->boot, sizeof v->boot, 0);
	if (memcmp(b + 3, "EXFAT   ", 8) || b[510] != 0x55 || b[511] != 0xAA)
		die("not exFAT");
	if (b[108] != 9)
		die("sector size is not 512");
	if (b[110] != 1)
		die("%u FATs (TexFAT)", b[110]);
	if (b[109] > 16)
		die("bad cluster size");
	for (unsigned i = 0; i < SECTOR; i += 4)
		if (get32(b + 11 * SECTOR + i) != boot_sum(b))
			die("bad boot checksum");
	v->flags = get16(b + 106);
	if ((v->flags & DIRTY) && !mounted)
		die("the volume is dirty");
	if (v->flags & MEDIA_FAILURE)
		die("the volume reports a media failure");
	size = get64(b + 72);
	v->fat_off = get32(b + 80);
	v->fat_len = get32(b + 84);
	v->heap_off = get32(b + 88);
	v->clusters = get32(b + 92);
	v->root = get32(b + 96);
	v->shift = b[109];
	if (v->fat_off < 24 || !v->clusters || v->clusters > MAX_CLUSTERS || size > v->part ||
	    (uint64_t)v->fat_off + v->fat_len > v->heap_off ||
	    ((uint64_t)v->clusters + 2) * 4 > (uint64_t)v->fat_len * SECTOR ||
	    v->heap_off + ((uint64_t)v->clusters << v->shift) > size)
		die("inconsistent sizes");

	find_bitmap(v);
	clu = (uint64_t)SECTOR << v->shift;
	if (v->map_len < ((uint64_t)v->clusters + 7) / 8)
		die("the allocation bitmap is too short");
	if (v->map_len > (uint64_t)v->clusters * clu)
		die("inconsistent allocation bitmap");
	v->map_alloc = (uint32_t)((v->map_len + clu - 1) / clu);
	/* the kernel reads the bitmap as one run of clusters */
	for (uint32_t i = 0; i < v->map_alloc; i++) {
		uint32_t c = v->map_clu + i, next;

		check_cluster(v, c, "allocation bitmap");
		next = fat_entry(v, c);
		if (next != (i + 1 == v->map_alloc ? 0xFFFFFFFFu : c + 1))
			die("the allocation bitmap is not contiguous");
	}
}

static struct plan make_plan(const struct vol *v, uint64_t free_sectors)
{
	uint64_t avail = v->part + free_sectors, clu = (uint64_t)SECTOR << v->shift, space, tables;
	struct plan p = { "none", v->clusters, get64(v->boot + 72), v->part, 0 };

	if (avail > 0xFFFFFFFFu)        /* the size field of the MBR */
		avail = 0xFFFFFFFFu;
	if (avail <= v->heap_off)
		return p;
	space = (avail - v->heap_off) >> v->shift;
	tables = (uint64_t)(v->heap_off - v->fat_off) * (SECTOR / 4) - 2;
	if (tables > v->map_alloc * clu * 8)
		tables = v->map_alloc * clu * 8;
	if (tables > MAX_CLUSTERS)
		tables = MAX_CLUSTERS;
	if (space <= v->clusters || tables <= v->clusters)
		return p;
	if (space <= tables) {
		p.kind = "all";
		p.clusters = (uint32_t)space;
		p.length = avail;
	} else {
		p.kind = "part";
		p.clusters = (uint32_t)tables;
		p.length = v->heap_off + (tables << v->shift);
	}
	if (p.length > p.part)
		p.part = p.length;
	p.bytes = (uint64_t)(p.clusters - v->clusters) * clu;
	return p;
}

static void load_region(const struct vol *v, struct region *r, uint64_t off, uint64_t len)
{
	if (len > UINT32_MAX)
		die("region too large");
	r->off = off;
	r->len = (uint32_t)len;
	r->old = alloc(len);
	r->new = alloc(len);
	read_at(v->fd, r->old, len, off);
	memcpy(r->new, r->old, len);
}

static uint32_t sum_bytes(uint32_t h, const void *data, size_t n)
{
	const uint8_t *p = data;

	while (n--)
		h = (h ^ *p++) * 16777619u;
	return h;
}

static void save_backup(const char *path, const struct region *r, unsigned n)
{
	uint8_t head[12];
	uint32_t h = 2166136261u;
	FILE *f = fopen(path, "wb");

	if (!f)
		die("cannot write the backup: %s", strerror(errno));
	put32(head, n);
	fwrite(MAGIC, 1, 8, f);
	fwrite(head, 1, 4, f);
	for (unsigned i = 0; i < n; i++) {
		put64(head, r[i].off);
		put32(head + 8, r[i].len);
		fwrite(head, 1, 12, f);
		fwrite(r[i].old, 1, r[i].len, f);
		h = sum_bytes(sum_bytes(h, head, 12), r[i].old, r[i].len);
	}
	put32(head, h);
	fwrite(head, 1, 4, f);
	if (fflush(f) || ferror(f) || fsync(fileno(f)) || fclose(f))
		die("cannot write the backup");
}

enum { R_FAT, R_MAP, R_BOOT2, R_ENTRY, R_BOOT, R_COUNT };

static int grow(const char *dev, const char *backup)
{
	struct region r[R_COUNT];
	struct vol v;
	struct plan p;
	uint64_t first, last, need, fat_need, off;
	uint8_t sector[SECTOR], *b;
	uint32_t sum, in;

	open_vol(&v, dev, 1, 0);
	p = make_plan(&v, 0);
	if (!strcmp(p.kind, "none")) {
		printf("none 0 %" PRIu64 "\n", p.part);
		return 0;
	}

	/* the FAT: entries of the new clusters are free (0), and the table covers them */
	fat_need = (((uint64_t)p.clusters + 2) * 4 + SECTOR - 1) / SECTOR;
	if (fat_need < v.fat_len)
		fat_need = v.fat_len;
	first = ((uint64_t)v.clusters + 2) * 4;
	last = fat_need * SECTOR;
	off = first / SECTOR * SECTOR;
	if (off == last)                /* the old table was exactly full and does not grow */
		off -= SECTOR;
	load_region(&v, &r[R_FAT], (uint64_t)v.fat_off * SECTOR + off, last - off);
	if (first > off)
		memset(r[R_FAT].new + (first - off), 0, last - first);
	else
		memset(r[R_FAT].new, 0, last - off);

	/* the bitmap: bits of the new clusters are free (0) */
	need = ((uint64_t)p.clusters + 7) / 8;
	first = v.clusters / 8;
	off = first / SECTOR * SECTOR;
	last = (need + SECTOR - 1) / SECTOR * SECTOR;
	load_region(&v, &r[R_MAP], cluster_off(&v, v.map_clu) + off, last - off);
	in = (uint32_t)(first - off);
	if (first < last) {
		r[R_MAP].new[in] &= (uint8_t)((1u << (v.clusters % 8)) - 1);
		memset(r[R_MAP].new + in + 1, 0, last - first - 1);
	}

	/* the bitmap's size in the root directory */
	off = v.entry / SECTOR * SECTOR;
	load_region(&v, &r[R_ENTRY], off, SECTOR);
	put64(r[R_ENTRY].new + (v.entry - off) + 24, need);

	/* the boot regions */
	load_region(&v, &r[R_BOOT], 0, BOOT_SECTORS * SECTOR);
	load_region(&v, &r[R_BOOT2], BOOT_SECTORS * SECTOR, BOOT_SECTORS * SECTOR);
	b = r[R_BOOT].new;
	put64(b + 72, p.length);
	put32(b + 84, (uint32_t)fat_need);
	put32(b + 92, p.clusters);
	b[112] = 0xFF;                  /* PercentInUse: not available */
	sum = boot_sum(b);
	for (unsigned i = 0; i < SECTOR; i += 4)
		put32(b + 11 * SECTOR + i, sum);
	memcpy(r[R_BOOT2].new, b, BOOT_SECTORS * SECTOR);

	save_backup(backup, r, R_COUNT);

	memcpy(sector, r[R_BOOT].old, SECTOR);
	sector[106] |= DIRTY;
	write_at(v.fd, sector, SECTOR, 0);
	for (unsigned i = 0; i < R_COUNT; i++)
		write_at(v.fd, r[i].new, r[i].len, r[i].off);
	if (close(v.fd))
		die("close error");
	printf("%s %" PRIu64 " %" PRIu64 "\n", p.kind, p.bytes, p.part);
	return 0;
}

/* the backup is read and checked whole before the first write; the regions go back in the
 * reverse order, the main boot region first */
static int restore(const char *dev, const char *backup)
{
	struct region r[R_COUNT];
	uint8_t head[12], magic[8];
	uint32_t n, h = 2166136261u;
	FILE *f = fopen(backup, "rb");
	int fd;

	if (!f)
		die("cannot read the backup: %s", strerror(errno));
	if (fread(magic, 1, 8, f) != 8 || memcmp(magic, MAGIC, 8) || fread(head, 1, 4, f) != 4)
		die("bad backup");
	n = get32(head);
	if (n != R_COUNT)
		die("bad backup");
	for (unsigned i = 0; i < n; i++) {
		if (fread(head, 1, 12, f) != 12)
			die("bad backup");
		r[i].off = get64(head);
		r[i].len = get32(head + 8);
		if (!r[i].len || r[i].len > (256u << 20))
			die("bad backup");
		r[i].old = alloc(r[i].len);
		if (fread(r[i].old, 1, r[i].len, f) != r[i].len)
			die("bad backup");
		h = sum_bytes(sum_bytes(h, head, 12), r[i].old, r[i].len);
	}
	if (fread(head, 1, 4, f) != 4 || get32(head) != h)
		die("bad backup");
	fclose(f);
	fd = open(dev, O_RDWR | O_CLOEXEC);
	if (fd < 0)
		die("cannot open %s: %s", dev, strerror(errno));
	for (unsigned i = n; i-- > 0;)
		write_at(fd, r[i].old, r[i].len, r[i].off);
	if (close(fd))
		die("close error");
	return 0;
}

static int boot_ok(const uint8_t *b)
{
	uint32_t sum = boot_sum(b);

	if (memcmp(b + 3, "EXFAT   ", 8) || b[510] != 0x55 || b[511] != 0xAA)
		return 0;
	for (unsigned i = 0; i < SECTOR; i += 4)
		if (get32(b + 11 * SECTOR + i) != sum)
			return 0;
	return 1;
}

/* a main boot region cut in the middle of its write: its copy, when that one is whole, with the
 * dirty flag so that the volume is checked. fsck.exfat -p does not do it */
static int fix_boot(const char *dev)
{
	uint8_t b[2 * BOOT_SECTORS * SECTOR], *copy = b + BOOT_SECTORS * SECTOR;
	int fd = open(dev, O_RDWR | O_CLOEXEC);

	if (fd < 0)
		die("cannot open %s: %s", dev, strerror(errno));
	read_at(fd, b, sizeof b, 0);
	if (boot_ok(b))
		die("the boot region is good");
	if (!boot_ok(copy))
		die("the copy of the boot region is bad too");
	copy[106] |= DIRTY;
	write_at(fd, copy, BOOT_SECTORS * SECTOR, 0);
	if (close(fd))
		die("close error");
	return 0;
}

int main(int argc, char **argv)
{
	const char *hook = getenv("LUME_EXFATGROW_STOP_AFTER");
	int mounted = argc > 2 && !strcmp(argv[2], "--mounted");

	if (hook)
		fail_after = atol(hook);
	if (argc == 4 + mounted && !strcmp(argv[1], "--plan")) {
		struct vol v;
		struct plan p;
		char *end;
		unsigned long long room;

		errno = 0;
		room = strtoull(argv[3 + mounted], &end, 10);
		if (errno || end == argv[3 + mounted] || *end || room > UINT32_MAX)
			die("bad number of sectors");
		open_vol(&v, argv[2 + mounted], 0, mounted);
		p = make_plan(&v, room);
		printf("%s %" PRIu64 " %" PRIu64 "\n", p.kind, p.bytes, p.part);
		return 0;
	}
	if (argc == 4 && !strcmp(argv[1], "--grow"))
		return grow(argv[2], argv[3]);
	if (argc == 4 && !strcmp(argv[1], "--restore"))
		return restore(argv[2], argv[3]);
	if (argc == 3 && !strcmp(argv[1], "--fix-boot"))
		return fix_boot(argv[2]);
	fputs("usage: lume-exfatgrow --plan [--mounted] <partition> <free sectors>\n"
	      "       lume-exfatgrow --grow|--restore <partition> <backup file>\n"
	      "       lume-exfatgrow --fix-boot <partition>\n", stderr);
	return 1;
}
