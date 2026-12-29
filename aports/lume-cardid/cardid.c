/*
 * lume-cardid (openspec game-experience-tuning D11, task 9.3): the fingerprint of the ROMS
 * card as it is on the card, read past every cache of the running kernel.
 *
 *   lume-cardid <device> [<path>]   one line: boot=<counter> at=<cluster>:<size>:<mtime>
 *                                   bitmap=<hash>
 *   lume-cardid --card2 <device>    one line for card 2, exFAT or FAT32 (below)
 *   lume-cardid --shutdown <dir>    the exFAT of <dir> refuses every write from now on
 *                                   (EXFAT_IOC_SHUTDOWN, no sync)
 *   lume-cardid --sync <dir>        writes what is pending on the file system of <dir>, and fails
 *                                   when a write was lost, now or before (below)
 *
 * Why: one card serves two consoles. A console that sleeps keeps the exFAT allocation state
 * of the card in RAM; when the card boots on the other console meanwhile and comes back, the
 * first writes after the wake land on clusters the other console gave to other files. The
 * kernel cannot tell (same card, same CID), and a read through the file system can return
 * the old directory entry from the dentry, inode or buffer cache. So lume-sleep takes this
 * fingerprint right before the suspension (ROMS already read-only, so it is final) and again
 * at the wake, and compares the two lines.
 *
 * The fingerprint is read from the block device with O_DIRECT (no page cache, no buffer
 * cache): the boot sector, the root directory, the directories of <path> (default
 * logs/.boot, the boot counter every Lume boot rewrites, lume-logd) and the first sector of
 * the file, plus a hash of the allocation bitmap, which any write that allocates or frees a
 * cluster changes (a PC copying files, a boot of another system). A normal wake reads a few
 * sectors and the bitmap (clusters / 8 bytes, 128 KiB on a 128 GB card with 128 KiB
 * clusters).
 *
 * Card 2 (openspec second-card D12) has no logs/.boot of its own, and its .lume-card (docs/
 * SERVICOS.md 9.2) only tells of the Lume consoles that mounted it as card 2. So its line has more:
 *   fs=<exfat|fat32> id=<id> count=<n>   .lume-card (`-` when it has no valid identity)
 *   vol=<hash>     the boot sector, without its dirty flag and its percent in use
 *   alloc=<hash>   which clusters are in use: the bitmap, or the first FAT and the FSInfo sector
 *   tree=<hash>    the entries (names, sizes, times, first clusters) of the root and of every folder
 *                  under saves, states, logs and system: a save written over by one of the same
 *                  size may change nothing else. TREE_DIRS folders at most.
 *
 * --sync (openspec second-card D11): `sync -f` of busybox answers 0 on a card that lost the write
 * (seen on the R36S, 2026-12-29), and syncfs(2) does tell. The kernel tells of each failure once, to
 * the first who asks, also of one from before this open: who asks has to keep the answer.
 *
 * Exit status: 0 the line was printed (boot=- when <path> is missing), 1 the device could
 * not be read or has another file system, or a write was lost (the reason on stderr), 2 usage,
 * 3 (--sync) <dir> could not be opened, and nothing is known.
 */
#define _GNU_SOURCE
#include <ctype.h>
#include <errno.h>
#include <fcntl.h>
#include <inttypes.h>
#include <stdint.h>
#include <stdio.h>
#include <stdlib.h>
#include <string.h>
#include <sys/ioctl.h>
#include <unistd.h>

/* include/uapi/linux/exfat.h (kernel 6.18), copied: the musl headers do not carry it */
#define LUME_EXFAT_IOC_SHUTDOWN _IOR('X', 125, uint32_t)
#define LUME_EXFAT_GOING_DOWN_NOSYNC 0x2

#define ALIGN 4096
/* caps: a directory or a bitmap larger than this is not one of a Lume card */
#define DIR_MAX (16u << 20)
#define BITMAP_MAX (8u << 20)
#define CLUSTER_EOC 0xFFFFFFFFu
/* card 2: the folders looked at, and how much of a FAT is read (64 MiB: 16 million clusters) */
#define TREE_DIRS 256
#define FAT_MAX (64u << 20)

static int fd = -1;
static int fat32;  /* the volume is FAT32, not exFAT */
static int io_err; /* a read of the device failed (not just an odd structure) */
static unsigned sect_bits, clus_bits;
static uint64_t fat_off, heap_off; /* in sectors */
static uint32_t clu_count, root_clu;

static int fail(const char *what)
{
	fprintf(stderr, "lume-cardid: %s\n", what);
	return 1;
}

static void *abuf(size_t n)
{
	void *p = NULL;
	if (posix_memalign(&p, ALIGN, n ? n : ALIGN))
		return NULL;
	return p;
}

/* len bytes at off; both are multiples of the sector size (512 or 4096) */
static int rd(uint64_t off, void *buf, size_t len)
{
	size_t done = 0;
	while (done < len) {
		ssize_t r = pread(fd, (char *)buf + done, len - done, (off_t)(off + done));
		if (r < 0 && errno == EINTR)
			continue;
		if (r <= 0) {
			io_err = 1;
			return -1;
		}
		done += (size_t)r;
	}
	return 0;
}

static uint16_t le16(const uint8_t *p) { return (uint16_t)(p[0] | p[1] << 8); }
static uint32_t le32(const uint8_t *p)
{
	return (uint32_t)p[0] | (uint32_t)p[1] << 8 | (uint32_t)p[2] << 16 | (uint32_t)p[3] << 24;
}
static uint64_t le64(const uint8_t *p) { return (uint64_t)le32(p) | (uint64_t)le32(p + 4) << 32; }

static int valid_cluster(uint32_t c) { return c >= 2 && c <= clu_count + 1; }

static uint64_t cluster_off(uint32_t c)
{
	return (heap_off + ((uint64_t)(c - 2) << (clus_bits - sect_bits))) << sect_bits;
}

/* the FAT entry of c: the next cluster of its chain (CLUSTER_EOC at the end), 0 on error */
static uint32_t next_cluster(uint32_t c)
{
	static uint8_t *sec;
	static uint64_t cached = UINT64_MAX;
	uint64_t byte = (fat_off << sect_bits) + (uint64_t)c * 4;
	uint64_t s = byte >> sect_bits;
	uint32_t n;
	if (!sec && !(sec = abuf((size_t)1 << sect_bits)))
		return 0;
	if (s != cached) {
		if (rd(s << sect_bits, sec, (size_t)1 << sect_bits))
			return 0;
		cached = s;
	}
	n = le32(sec + (byte & (((uint64_t)1 << sect_bits) - 1)));
	if (fat32 && (n &= 0x0FFFFFFF) >= 0x0FFFFFF8)
		return CLUSTER_EOC;
	if (n == CLUSTER_EOC)
		return CLUSTER_EOC;
	return valid_cluster(n) ? n : 0;
}

/* a directory (or any chain) into memory: contiguous when nofat (len bytes), else by the
 * FAT until its end; *size gets the bytes read */
static uint8_t *load_chain(uint32_t first, int nofat, uint64_t len, size_t *size)
{
	size_t csize = (size_t)1 << clus_bits, cap = DIR_MAX, n = 0;
	uint8_t *buf = NULL, *cl, *grown;
	uint32_t c = first;
	if (!valid_cluster(first))
		return NULL;
	if (nofat) {
		uint64_t want = (len + csize - 1) / csize * csize;
		if (want == 0 || want > cap)
			return NULL;
		cap = (size_t)want;
	}
	/* one aligned cluster for the O_DIRECT read, copied into a buffer that grows */
	if (csize > cap || !(cl = abuf(csize)))
		return NULL;
	while (n + csize <= cap) {
		if (rd(cluster_off(c), cl, csize) || !(grown = realloc(buf, n + csize)))
			goto bad;
		buf = grown;
		memcpy(buf + n, cl, csize);
		n += csize;
		if (nofat) {
			c++;
			if (n >= cap || !valid_cluster(c))
				break;
			continue;
		}
		c = next_cluster(c);
		if (c == CLUSTER_EOC)
			break;
		if (c == 0)
			goto bad;
	}
	free(cl);
	*size = n;
	return buf;
bad:
	free(cl);
	free(buf);
	return NULL;
}

struct entry {
	uint32_t first;
	uint64_t len;
	int nofat, dir;
	uint32_t mtime;
	uint8_t mtime_cs;
};

/* the entry set named name (ASCII, compared without case as exFAT does for ASCII) in the
 * directory dir/size: 0 found, 1 not there */
static int find(const uint8_t *dir, size_t size, const char *name, struct entry *e)
{
	size_t nlen = strlen(name);
	for (size_t i = 0; i + 32 <= size; i += 32) {
		const uint8_t *f = dir + i, *s;
		unsigned sec, k, got = 0, nl;
		if (f[0] == 0x00)
			return 1; /* end of the directory */
		if (f[0] != 0x85)
			continue;
		sec = f[1];
		if (sec < 2 || i + 32 * (sec + 1) > size)
			continue;
		s = f + 32;
		if (s[0] != 0xC0)
			continue;
		nl = s[3];
		if (nl != nlen)
			continue;
		for (k = 2; k <= sec && got < nl; k++) {
			const uint8_t *n = f + 32 * k;
			if (n[0] != 0xC1)
				break;
			for (unsigned j = 0; j < 15 && got < nl; j++, got++) {
				uint16_t ch = le16(n + 2 + 2 * j);
				if (ch > 127 || tolower(ch) != tolower((unsigned char)name[got]))
					goto next;
			}
		}
		if (got != nl)
			continue;
		e->first = le32(s + 20);
		e->len = le64(s + 24);
		e->nofat = (s[1] & 0x02) != 0;
		e->dir = (le16(f + 4) & 0x10) != 0;
		e->mtime = le32(f + 12);
		e->mtime_cs = f[21];
		return 0;
next:;
	}
	return 1;
}

/* FNV-1a, 64 bits */
static uint64_t fnv(uint64_t h, const uint8_t *p, size_t n)
{
	while (n--) {
		h ^= *p++;
		h *= 0x100000001b3ull;
	}
	return h;
}

static int open_dev(const char *dev)
{
	fd = open(dev, O_RDONLY | O_DIRECT | O_CLOEXEC);
	if (fd < 0 && errno == EINVAL) /* a file system without O_DIRECT (the host tests) */
		fd = open(dev, O_RDONLY | O_CLOEXEC);
	if (fd < 0)
		fprintf(stderr, "lume-cardid: %s: %s\n", dev, strerror(errno));
	return fd < 0;
}

/* the geometry of an exFAT from its boot sector; the reason when it is none */
static const char *exfat_geometry(const uint8_t *boot)
{
	if (memcmp(boot + 3, "EXFAT   ", 8) || le16(boot + 510) != 0xAA55)
		return "not an exFAT boot sector";
	sect_bits = boot[108];
	clus_bits = boot[108] + boot[109];
	fat_off = le32(boot + 80);
	heap_off = le32(boot + 88);
	clu_count = le32(boot + 92);
	root_clu = le32(boot + 96);
	if (sect_bits < 9 || sect_bits > 12 || clus_bits > 25 || !valid_cluster(root_clu))
		return "bad exFAT geometry";
	return NULL;
}

static int log2_of(unsigned v)
{
	int n = 0;
	if (!v || (v & (v - 1)))
		return -1;
	while (v >>= 1)
		n++;
	return n;
}

static const char *fat32_geometry(const uint8_t *boot, uint64_t *fat_len)
{
	int sb = log2_of(le16(boot + 11)), cb = log2_of(boot[13]);
	uint32_t total = le32(boot + 32), fat_size = le32(boot + 36);
	if (sb < 9 || sb > 12 || cb < 0 || !boot[16] || !fat_size)
		return "bad FAT32 geometry";
	sect_bits = (unsigned)sb;
	clus_bits = (unsigned)(sb + cb);
	fat_off = le16(boot + 14);
	heap_off = fat_off + (uint64_t)boot[16] * fat_size;
	root_clu = le32(boot + 44) & 0x0FFFFFFF;
	if (total <= heap_off)
		return "bad FAT32 geometry";
	clu_count = (uint32_t)((total - heap_off) >> cb);
	*fat_len = (uint64_t)fat_size << sect_bits;
	if (!valid_cluster(root_clu))
		return "bad FAT32 geometry";
	return NULL;
}

/* a directory into memory, up to its end mark: a block at a time, since a cluster may have 128 KiB
 * and a folder of saves a few entries. An odd chain ends it; NULL only when a read failed. */
static uint8_t *load_dir(uint32_t first, int nofat, uint64_t len, size_t *size)
{
	size_t csize = (size_t)1 << clus_bits, piece = csize < ALIGN ? csize : ALIGN;
	size_t n = 0, cap = 0;
	uint8_t *buf = NULL, *b = abuf(ALIGN), *grown;
	uint32_t c = first;
	int end = !b;
	while (!end && valid_cluster(c)) {
		for (size_t in = 0; in < csize && !end; in += piece) {
			if (n + piece > cap) {
				cap = cap ? cap * 2 : 4 * ALIGN;
				if (cap > DIR_MAX || !(grown = realloc(buf, cap))) {
					end = 1;
					break;
				}
				buf = grown;
			}
			if (rd(cluster_off(c) + in, b, piece)) {
				end = 1;
				break;
			}
			memcpy(buf + n, b, piece);
			for (size_t i = 0; i < piece && !end; i += 32)
				end = b[i] == 0;
			n += piece;
			if (nofat && n >= len)
				end = 1;
		}
		if (!end)
			c = nofat ? c + 1 : next_cluster(c);
	}
	free(b);
	if (io_err || !(buf || (buf = calloc(1, 32)))) {
		free(buf);
		return NULL;
	}
	*size = n;
	return buf;
}

/* one named entry of a directory of either file system, from offset *i on; 0 at the end */
struct item {
	char name[256]; /* ASCII; anything else is a '?' */
	struct entry e;
};

static int next_item_exfat(const uint8_t *dir, size_t size, size_t *i, struct item *it)
{
	for (; *i + 32 <= size && dir[*i]; *i += 32) {
		const uint8_t *f = dir + *i, *s = f + 32;
		unsigned sec = f[1], got = 0;
		if (f[0] != 0x85 || sec < 2 || *i + 32 * (sec + 1) > size || s[0] != 0xC0)
			continue;
		for (unsigned k = 2; k <= sec && got < s[3]; k++)
			for (unsigned j = 0; j < 15 && got < s[3]; j++) {
				uint16_t ch = le16(f + 32 * k + 2 + 2 * j);
				it->name[got++] = ch && ch < 128 ? (char)ch : '?';
			}
		it->name[got] = 0;
		it->e = (struct entry){ .first = le32(s + 20), .len = le64(s + 24),
			.nofat = (s[1] & 2) != 0, .dir = (le16(f + 4) & 0x10) != 0,
			.mtime = le32(f + 12), .mtime_cs = f[21] };
		*i += 32 * (sec + 1);
		return 1;
	}
	return 0;
}

static int next_item_fat(const uint8_t *dir, size_t size, size_t *i, struct item *it)
{
	static const uint8_t at[13] = { 1, 3, 5, 7, 9, 14, 16, 18, 20, 22, 24, 28, 30 };
	int lfn = 0;
	for (; *i + 32 <= size && dir[*i]; *i += 32) {
		const uint8_t *f = dir + *i;
		unsigned n = 0;
		if (f[0] == 0xE5 || ((f[11] & 0x08) && (f[11] & 0x3F) != 0x0F)) {
			lfn = 0;
			continue;
		}
		if ((f[11] & 0x3F) == 0x0F) { /* a piece of the long name, the last one first */
			unsigned seq = f[0] & 0x1F;
			if (f[0] & 0x40) {
				memset(it->name, 0, sizeof it->name);
				lfn = 1;
			}
			if (!seq || seq * 13 > 255) {
				lfn = 0;
				continue;
			}
			for (unsigned j = 0; j < 13; j++) {
				uint16_t ch = le16(f + at[j]);
				it->name[(seq - 1) * 13 + j] = ch == 0xFFFF ? 0 : ch < 128 ? (char)ch : '?';
			}
			continue;
		}
		if (!lfn) {
			for (unsigned j = 0; j < 11; j++) {
				if (j == 8 && f[8] != ' ')
					it->name[n++] = '.';
				if (f[j] != ' ')
					it->name[n++] = f[j] < 128 ? (char)f[j] : '?';
			}
			it->name[n] = 0;
		}
		it->e = (struct entry){ .first = (uint32_t)le16(f + 20) << 16 | le16(f + 26),
			.len = le32(f + 28), .dir = (f[11] & 0x10) != 0,
			.mtime = (uint32_t)le16(f + 24) << 16 | le16(f + 22) };
		*i += 32;
		return 1;
	}
	return 0;
}

static int next_item(const uint8_t *dir, size_t size, size_t *i, struct item *it)
{
	return fat32 ? next_item_fat(dir, size, i, it) : next_item_exfat(dir, size, i, it);
}

static int same_name(const char *a, const char *b)
{
	while (*a && tolower((unsigned char)*a) == tolower((unsigned char)*b))
		a++, b++;
	return !*a && !*b;
}

/* the pair of .lume-card (docs/SERVICOS.md 9.2), or `-` twice */
static void parse_mark(const uint8_t *data, size_t len, char id[17], char count[10])
{
	char text[128] = "", i[18], c[12];
	size_t n = len < sizeof text - 1 ? len : sizeof text - 1;
	strcpy(id, "-");
	strcpy(count, "-");
	memcpy(text, data, n);
	if (len > 512 || sscanf(text, "version 1\nid %17[0-9a-f]\ncount %11[0-9]", i, c) != 2)
		return;
	if (strlen(i) != 16 || c[0] == '0' || strlen(c) > 9)
		return;
	strcpy(id, i);
	strcpy(count, c);
}

/* size bytes at off into the hash, a piece at a time */
static int hash_range(uint64_t *h, uint64_t off, uint64_t size)
{
	size_t piece = 256u << 10;
	uint8_t *b = abuf(piece);
	int rc = b ? 0 : -1;
	for (uint64_t done = 0; !rc && done < size; done += piece) {
		size_t n = size - done < piece ? (size_t)(size - done) : piece;
		if (!(rc = rd(off + done, b, n)))
			*h = fnv(*h, b, n);
	}
	free(b);
	return rc;
}

static int card2(const char *dev)
{
	static const char *const top[] = { "saves", "states", "logs", "system" };
	static struct entry queue[TREE_DIRS];
	const uint64_t seed = 0xcbf29ce484222325ull;
	uint64_t vol, alloc = seed, tree = seed, fat_len = 0;
	unsigned head = 0, tail = 0;
	char id[17] = "-", count[10] = "-";
	struct item it;
	uint8_t *boot, *dir, *data;
	const char *bad;
	size_t size = 0;

	if (open_dev(dev))
		return 1;
	if (!(boot = abuf(ALIGN)) || rd(0, boot, ALIGN))
		return fail("cannot read the boot sector");
	fat32 = !memcmp(boot + 82, "FAT32   ", 8) && le16(boot + 510) == 0xAA55;
	bad = fat32 ? fat32_geometry(boot, &fat_len) : exfat_geometry(boot);
	if (bad)
		return fail(fat32 || !memcmp(boot + 3, "EXFAT   ", 8) ? bad : "neither exFAT nor FAT32");
	/* what a mount and an umount change without anything else being written */
	if (fat32)
		boot[65] = 0;
	else
		boot[106] = boot[107] = boot[112] = 0;
	vol = fnv(seed, boot, 512);

	if (!(dir = load_dir(root_clu, 0, 0, &size)))
		return fail("cannot read the root directory");
	if (fat32) {
		uint32_t info = le16(boot + 48);
		if (hash_range(&alloc, fat_off << sect_bits, fat_len < FAT_MAX ? fat_len : FAT_MAX) ||
		    (info && info < fat_off &&
		     hash_range(&alloc, (uint64_t)info << sect_bits, (uint64_t)1 << sect_bits)))
			return fail("cannot read the FAT");
	} else {
		for (size_t i = 0; i + 32 <= size && dir[i]; i += 32) {
			uint64_t len = le64(dir + i + 24);
			uint32_t first = le32(dir + i + 20);
			if (dir[i] != 0x81 || (dir[i + 1] & 1))
				continue;
			len = (len + ((1u << sect_bits) - 1)) >> sect_bits << sect_bits;
			if (len <= BITMAP_MAX && valid_cluster(first) && hash_range(&alloc, cluster_off(first), len))
				return fail("cannot read the allocation bitmap");
			break;
		}
	}

	tree = fnv(tree, dir, size);
	for (size_t i = 0; next_item(dir, size, &i, &it);) {
		if (it.e.dir) {
			for (size_t k = 0; k < sizeof top / sizeof *top; k++)
				if (same_name(it.name, top[k]) && tail < TREE_DIRS)
					queue[tail++] = it.e;
		} else if (same_name(it.name, ".lume-card") && it.e.len && valid_cluster(it.e.first)) {
			if (!(data = abuf(ALIGN)) || rd(cluster_off(it.e.first), data, (size_t)1 << sect_bits))
				return fail("cannot read .lume-card");
			parse_mark(data, it.e.len > 4096 ? 4096 : (size_t)it.e.len, id, count);
			free(data);
		}
	}
	free(dir);
	for (; head < tail; head++) {
		if (!(dir = load_dir(queue[head].first, queue[head].nofat, queue[head].len, &size)))
			return fail("cannot read a folder");
		tree = fnv(tree, dir, size);
		for (size_t i = 0; tail < TREE_DIRS && next_item(dir, size, &i, &it);)
			if (it.e.dir && it.name[0] != '.')
				queue[tail++] = it.e;
		free(dir);
	}
	printf("fs=%s id=%s count=%s vol=%016" PRIx64 " alloc=%016" PRIx64 " tree=%016" PRIx64 "\n",
	       fat32 ? "fat32" : "exfat", id, count, vol, alloc, tree);
	free(boot);
	close(fd);
	return 0;
}

static int fingerprint(const char *dev, const char *path)
{
	uint8_t *boot, *dir, *bm = NULL, *data;
	size_t size = 0;
	char comp[256], counter[33] = "-", at[64] = "-", bitmap[24] = "-";
	const char *p = path, *bad;
	struct entry e = { 0 };
	int found = 1;
	uint64_t bm_len = 0;
	uint32_t bm_first = 0;

	if (open_dev(dev))
		return 1;
	if (!(boot = abuf(ALIGN)) || rd(0, boot, ALIGN))
		return fail("cannot read the boot sector");
	if ((bad = exfat_geometry(boot)))
		return fail(bad);

	/* the root directory: the allocation bitmap, then the path */
	if (!(dir = load_chain(root_clu, 0, 0, &size)))
		return fail("cannot read the root directory");
	for (size_t i = 0; i + 32 <= size && dir[i]; i += 32) {
		if (dir[i] == 0x81 && !(dir[i + 1] & 1)) { /* the first bitmap */
			bm_first = le32(dir + i + 20);
			bm_len = le64(dir + i + 24);
			break;
		}
	}
	while (*p) {
		size_t n = strcspn(p, "/");
		uint8_t *sub;
		if (n == 0 || n >= sizeof comp) {
			p += n + (p[n] == '/');
			continue;
		}
		memcpy(comp, p, n);
		comp[n] = 0;
		p += n + (p[n] == '/');
		found = find(dir, size, comp, &e);
		if (found)
			break;
		if (!*p)
			break;
		if (!e.dir) {
			found = 1;
			break;
		}
		sub = load_chain(e.first, e.nofat, e.len, &size);
		free(dir);
		dir = sub;
		if (!dir)
			return fail("cannot read a directory of the path");
	}
	if (!found && !e.dir) {
		snprintf(at, sizeof at, "%" PRIu32 ":%" PRIu64 ":%08" PRIx32 ".%u", e.first, e.len,
			 e.mtime, e.mtime_cs);
		if (e.len && valid_cluster(e.first)) {
			size_t sl = (size_t)1 << sect_bits, k = 0;
			if (!(data = abuf(sl)) || rd(cluster_off(e.first), data, sl))
				return fail("cannot read the file");
			for (size_t j = 0; j < sl && j < e.len && k < sizeof counter - 1; j++)
				if (isdigit(data[j]))
					counter[k++] = (char)data[j];
			counter[k] = 0;
			if (!k)
				strcpy(counter, "?");
			free(data);
		}
	}
	if (bm_len && bm_len <= BITMAP_MAX && valid_cluster(bm_first)) {
		/* contiguous, as the kernel reads it (fs/exfat/balloc.c) */
		size_t sl = (size_t)1 << sect_bits;
		size_t n = (size_t)((bm_len + sl - 1) / sl * sl);
		if (!(bm = abuf(n)) || rd(cluster_off(bm_first), bm, n))
			return fail("cannot read the allocation bitmap");
		snprintf(bitmap, sizeof bitmap, "%016" PRIx64,
			 fnv(0xcbf29ce484222325ull, bm, (size_t)bm_len));
		free(bm);
	}
	printf("boot=%s at=%s bitmap=%s\n", counter, at, bitmap);
	free(dir);
	free(boot);
	close(fd);
	return 0;
}

static int shutdown_fs(const char *dir)
{
	uint32_t flags = LUME_EXFAT_GOING_DOWN_NOSYNC;
	int d = open(dir, O_RDONLY | O_DIRECTORY | O_CLOEXEC);
	if (d < 0 || ioctl(d, LUME_EXFAT_IOC_SHUTDOWN, &flags)) {
		fprintf(stderr, "lume-cardid: shutdown of %s: %s\n", dir, strerror(errno));
		return 1;
	}
	close(d);
	return 0;
}

static int sync_dir(const char *dir)
{
	int d = open(dir, O_RDONLY | O_DIRECTORY | O_CLOEXEC);
	if (d < 0) {
		int e = errno;
		fprintf(stderr, "lume-cardid: %s: %s\n", dir, strerror(e));
		return e == EIO ? 1 : 3;
	}
	if (syncfs(d)) {
		fprintf(stderr, "lume-cardid: sync of %s: %s\n", dir, strerror(errno));
		return 1;
	}
	close(d);
	return 0;
}

int main(int argc, char **argv)
{
	if (argc == 3 && !strcmp(argv[1], "--sync"))
		return sync_dir(argv[2]);
	if (argc == 3 && !strcmp(argv[1], "--shutdown"))
		return shutdown_fs(argv[2]);
	if (argc == 3 && !strcmp(argv[1], "--card2"))
		return card2(argv[2]);
	if ((argc == 2 || argc == 3) && argv[1][0] != '-')
		return fingerprint(argv[1], argc == 3 ? argv[2] : "logs/.boot");
	fprintf(stderr, "usage: lume-cardid <device> [<path>] | --card2 <device> | --shutdown <dir> | --sync <dir>\n");
	return 2;
}
