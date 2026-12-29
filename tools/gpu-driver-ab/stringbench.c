/* Check and time memcpy, memset and memcmp of two libraries on the console.
 *
 *   stringbench check <lib.so>      every size 0..300 and offset 0..17 against plain loops
 *   stringbench time  <lib.so>      ns per call, musl's and the library's */
#include <dlfcn.h>
#include <stdint.h>
#include <stdio.h>
#include <stdlib.h>
#include <string.h>
#include <time.h>

typedef void *(*cpy_t)(void *, const void *, size_t);
typedef void *(*set_t)(void *, int, size_t);
typedef int (*cmp_t)(const void *, const void *, size_t);

static double now(void) {
  struct timespec t; clock_gettime(CLOCK_MONOTONIC, &t); return t.tv_sec * 1e9 + t.tv_nsec;
}
static int sign(int v) { return (v > 0) - (v < 0); }
static int slow_cmp(const uint8_t *a, const uint8_t *b, size_t n) {
  for (size_t i = 0; i < n; i++) if (a[i] != b[i]) return a[i] < b[i] ? -1 : 1;
  return 0;
}

static int check(cpy_t cpy, set_t set, cmp_t cmp) {
  static uint8_t src[512], dst[512];
  long bad = 0, done = 0;
  for (size_t i = 0; i < sizeof src; i++) src[i] = rand();
  for (size_t n = 0; n <= 300; n++) for (int so = 0; so < 18; so++) for (int dof = 0; dof < 18; dof++) {
    uint8_t *d = dst + 32 + dof, *s = src + 32 + so;
    for (size_t i = 0; i < sizeof dst; i++) dst[i] = 0xa5;
    if (cpy(d, s, n) != d) bad++;
    for (size_t i = 0; i < sizeof dst; i++) {
      uint8_t want = (&dst[i] >= d && &dst[i] < d + n) ? s[&dst[i] - d] : 0xa5;
      if (dst[i] != want) { bad++; break; }
    }
    if (cmp(d, s, n) != 0) bad++;
    if (n) {
      size_t at = rand() % n; d[at] ^= 1 + rand() % 255;
      if (n > 1 && rand() % 2) d[at + rand() % (n - at)] ^= 1 + rand() % 255;
      if (sign(cmp(d, s, n)) != slow_cmp(d, s, n)) bad++;
    }
    for (size_t i = 0; i < sizeof dst; i++) dst[i] = 0xa5;
    if (set(d, 0x100 + so, n) != d) bad++;
    for (size_t i = 0; i < sizeof dst; i++) {
      uint8_t want = (&dst[i] >= d && &dst[i] < d + n) ? so : 0xa5;
      if (dst[i] != want) { bad++; break; }
    }
    done++;
  }
  printf("checked %ld cases, %ld wrong\n", done, bad);
  return bad != 0;
}

int main(int argc, char **argv) {
  if (argc < 3) return 2;
  void *h = dlopen(argv[2], RTLD_NOW | RTLD_LOCAL), *c = dlopen("libc.so", RTLD_NOW);
  if (!h) { puts(dlerror()); return 1; }
  cpy_t cpy[2] = { c ? (cpy_t)dlsym(c, "memcpy") : memcpy, (cpy_t)dlsym(h, "memcpy") };
  set_t set[2] = { c ? (set_t)dlsym(c, "memset") : memset, (set_t)dlsym(h, "memset") };
  cmp_t cmp[2] = { c ? (cmp_t)dlsym(c, "memcmp") : memcmp, (cmp_t)dlsym(h, "memcmp") };
  if (!cpy[1] || !set[1] || !cmp[1]) { puts("a function is missing"); return 1; }
  if (!strcmp(argv[1], "check")) return check(cpy[1], set[1], cmp[1]);
  static const size_t sizes[] = { 4, 12, 16, 24, 32, 48, 64, 100, 128, 256, 512, 1024, 4096, 16384, 131072, 614400 };
  uint8_t *a = aligned_alloc(64, 1 << 20), *b = aligned_alloc(64, 1 << 20);
  memset(a, 1, 1 << 20); memset(b, 1, 1 << 20);
  puts("size  offset  memcpy musl/new  memset musl/new  memcmp musl/new  (ns per call)");
  volatile int sink = 0;
  for (int off = 0; off < 4; off += 3) for (size_t k = 0; k < sizeof sizes / sizeof *sizes; k++) {
    size_t n = sizes[k]; long loops = 20000000 / (n + 60) + 1; double t[3][2];
    for (int w = 0; w < 2; w++) {
      double s = now(); for (long i = 0; i < loops; i++) cpy[w](a, b + off, n); t[0][w] = (now() - s) / loops;
      s = now(); for (long i = 0; i < loops; i++) set[w](a + off, 1, n); t[1][w] = (now() - s) / loops;
      s = now(); for (long i = 0; i < loops; i++) sink += cmp[w](a, b + off, n); t[2][w] = (now() - s) / loops;
    }
    printf("%6zu %d  %9.1f %9.1f  %9.1f %9.1f  %9.1f %9.1f\n", n, off, t[0][0], t[0][1], t[1][0], t[1][1], t[2][0], t[2][1]);
  }
  return 0;
}
