/* drmcalls: counts the calls a program makes to the GPU and display drivers, and their time.
 *
 *   LUME_DRM_CALLS=<file> LD_PRELOAD=drmcalls.so <program>
 *
 * The file must exist with at least sizeof(struct table) bytes; it is shared memory, so another program
 * reads it at any moment (tests/device/driver_ab.py --calls does, before and after the frames).
 * One row per DRM ioctl number (0x00 to 0xff), then mmap and munmap of a DRM file:
 *   count, wall time (ns), CPU time of the calling thread (ns)
 * lima asks whether a block is free with the call it also waits with. A call that may wait is counted
 * again in row 0xff (no DRM call has that number), so the time the program stood still is seen by itself.
 * The last row is the price of the measurement itself, taken at the start: 1000 empty measures. Take its
 * mean out of each call. The CPU time is the caller's: work the kernel does in its own threads and in
 * interrupts is not here, and neither is the CPU the driver library spends outside the calls. */
#define _GNU_SOURCE
#include <dlfcn.h>
#include <errno.h>
#include <fcntl.h>
#include <stdarg.h>
#include <stdint.h>
#include <stdlib.h>
#include <sys/ioctl.h>
#include <sys/mman.h>
#include <sys/stat.h>
#include <sys/syscall.h>
#include <sys/sysmacros.h>
#include <time.h>
#include <unistd.h>

enum { LIMA_WAITED = 255, MMAP, MUNMAP, EMPTY, ROWS };
struct lima_wait { uint32_t handle, op; int64_t timeout_ns; }; /* struct drm_lima_gem_wait */
#define LIMA_WAIT _IOW('d', 0x44, struct lima_wait)
struct row { uint64_t count, wall, cpu; };
struct table { struct row row[ROWS]; };

static struct table *table;
static int (*real_ioctl)(int, unsigned long, void *);
static void *(*real_mmap)(void *, size_t, int, int, int, off_t);
static int (*real_munmap)(void *, size_t);

/* The mapped DRM blocks, to know which munmap is of the driver. */
enum { BLOCKS = 16384 };
static uintptr_t block[BLOCKS];

static uint64_t ns(clockid_t c) { struct timespec t; clock_gettime(c, &t); return t.tv_sec * 1000000000ull + t.tv_nsec; }

static void add(int i, uint64_t wall, uint64_t cpu) {
  __atomic_fetch_add(&table->row[i].count, 1, __ATOMIC_RELAXED);
  __atomic_fetch_add(&table->row[i].wall, wall, __ATOMIC_RELAXED);
  __atomic_fetch_add(&table->row[i].cpu, cpu, __ATOMIC_RELAXED);
}

static int is_drm(int fd) {
  struct stat s;
  return fd >= 0 && !fstat(fd, &s) && S_ISCHR(s.st_mode) && major(s.st_rdev) == 226;
}

static int keep(uintptr_t from, uintptr_t to) {
  for (unsigned i = 0, h = (unsigned)((from ? from : to) >> 12); i < 64; i++) {
    uintptr_t want = from;
    if (__atomic_compare_exchange_n(&block[(h + i) % BLOCKS], &want, to, 0, __ATOMIC_RELAXED, __ATOMIC_RELAXED)) return 1;
  }
  return 0;
}

__attribute__((constructor)) static void start(void) {
  real_ioctl = (int (*)(int, unsigned long, void *))dlsym(RTLD_NEXT, "ioctl");
  real_mmap = (void *(*)(void *, size_t, int, int, int, off_t))dlsym(RTLD_NEXT, "mmap");
  real_munmap = (int (*)(void *, size_t))dlsym(RTLD_NEXT, "munmap");
  const char *path = getenv("LUME_DRM_CALLS");
  int fd = path ? open(path, O_RDWR | O_CLOEXEC) : -1;
  struct stat s;
  if (fd < 0) return;
  if (!fstat(fd, &s) && s.st_size >= (off_t)sizeof *table) {
    void *p = real_mmap(NULL, sizeof *table, PROT_READ | PROT_WRITE, MAP_SHARED, fd, 0);
    if (p != MAP_FAILED) {
      table = p;
      for (int i = 0; i < 1000; i++) {
        uint64_t w = ns(CLOCK_MONOTONIC), c = ns(CLOCK_THREAD_CPUTIME_ID);
        c = ns(CLOCK_THREAD_CPUTIME_ID) - c;
        add(EMPTY, ns(CLOCK_MONOTONIC) - w, c);
      }
    }
  }
  close(fd);
}

#ifdef __GLIBC__
int ioctl(int fd, unsigned long request, ...)
#else
int ioctl(int fd, int request, ...)
#endif
{
  va_list a;
  va_start(a, request);
  void *arg = va_arg(a, void *);
  va_end(a);
  if (!real_ioctl) return syscall(SYS_ioctl, fd, request, arg);
  if (!table || (((unsigned)request >> 8) & 0xff) != 'd') return real_ioctl(fd, request, arg);
  uint64_t w = ns(CLOCK_MONOTONIC), c = ns(CLOCK_THREAD_CPUTIME_ID);
  int r = real_ioctl(fd, request, arg), e = errno;
  c = ns(CLOCK_THREAD_CPUTIME_ID) - c;
  w = ns(CLOCK_MONOTONIC) - w;
  add((unsigned)request & 0xff, w, c);
  if ((unsigned)request == LIMA_WAIT && ((struct lima_wait *)arg)->timeout_ns) add(LIMA_WAITED, w, c);
  errno = e;
  return r;
}

void *mmap(void *at, size_t size, int prot, int flags, int fd, off_t offset) {
  if (!real_mmap) real_mmap = (void *(*)(void *, size_t, int, int, int, off_t))dlsym(RTLD_NEXT, "mmap");
  if (!table || !is_drm(fd)) return real_mmap(at, size, prot, flags, fd, offset);
  uint64_t w = ns(CLOCK_MONOTONIC), c = ns(CLOCK_THREAD_CPUTIME_ID);
  void *p = real_mmap(at, size, prot, flags, fd, offset);
  int e = errno;
  c = ns(CLOCK_THREAD_CPUTIME_ID) - c;
  add(MMAP, ns(CLOCK_MONOTONIC) - w, c);
  if (p != MAP_FAILED) keep(0, (uintptr_t)p);
  errno = e;
  return p;
}

int munmap(void *p, size_t size) {
  if (!real_munmap) real_munmap = (int (*)(void *, size_t))dlsym(RTLD_NEXT, "munmap");
  if (!table || !p || !keep((uintptr_t)p, 0)) return real_munmap(p, size);
  uint64_t w = ns(CLOCK_MONOTONIC), c = ns(CLOCK_THREAD_CPUTIME_ID);
  int r = real_munmap(p, size), e = errno;
  c = ns(CLOCK_THREAD_CPUTIME_ID) - c;
  add(MUNMAP, ns(CLOCK_MONOTONIC) - w, c);
  errno = e;
  return r;
}
