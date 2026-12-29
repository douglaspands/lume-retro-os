/* screendelay: time from a request to RetroArch until the picture on the screen changes.
 *
 *   screendelay <times>
 *
 * RetroArch reads its network commands where it reads the pad, once per picture, so a driver that keeps one
 * more picture in line shows here as one more refresh. It asks for MENU_TOGGLE on UDP 55355 (the menu opens and
 * closes in turn; the game is paused under it), watches the framebuffer of the CRTC about every half millisecond
 * and reads a grid of its pixels when it changes. Prints, in ms: OPEN and CLOSE with each time, and MEAN lines.
 * Runs as root; the screen is only read. With an odd count the menu would stay open: it asks once more. */
#define _GNU_SOURCE
#include <arpa/inet.h>
#include <errno.h>
#include <fcntl.h>
#include <stdint.h>
#include <stdio.h>
#include <stdlib.h>
#include <string.h>
#include <sys/ioctl.h>
#include <sys/mman.h>
#include <sys/socket.h>
#include <time.h>
#include <unistd.h>

/* include/uapi/drm: the builder has no kernel headers and the ABI is fixed */
struct mode { uint32_t clock; uint16_t h[5], v[5]; uint32_t vrefresh, flags, type; char name[32]; };
struct card_res { uint64_t fb, crtc, conn, enc; uint32_t nfb, ncrtc, nconn, nenc, minw, maxw, minh, maxh; };
struct crtc { uint64_t conns; uint32_t nconns, id, fb, x, y, gamma, valid; struct mode m; };
struct fb2 { uint32_t id, w, h, format, flags, handles[4], pitches[4], offsets[4]; uint64_t modifier[4]; };
struct prime { uint32_t handle, flags; int32_t fd; };
struct gem_close { uint32_t handle, pad; };
#define GETRESOURCES _IOWR('d', 0xa0, struct card_res)
#define GETCRTC _IOWR('d', 0xa1, struct crtc)
#define GETFB2 _IOWR('d', 0xce, struct fb2)
#define TO_FD _IOWR('d', 0x2d, struct prime)
#define GEM_CLOSE _IOW('d', 0x09, struct gem_close)

#define GX 24
#define GY 18
static double now(void) { struct timespec t; clock_gettime(CLOCK_MONOTONIC, &t); return t.tv_sec * 1e3 + t.tv_nsec / 1e6; }
static int card, sock; static uint32_t crtc_id; static struct sockaddr_in to;

static uint32_t shown(void) { struct crtc c = { .id = crtc_id }; return ioctl(card, GETCRTC, &c) ? 0 : c.fb; }

static int grid(uint32_t id, unsigned char *out) {
  struct fb2 f = { .id = id };
  if (ioctl(card, GETFB2, &f) || !f.handles[0]) return -1;
  struct prime p = { .handle = f.handles[0], .flags = O_CLOEXEC };
  int r = -1;
  if (!f.modifier[0] && !ioctl(card, TO_FD, &p)) {
    size_t size = f.offsets[0] + (size_t)f.pitches[0] * f.h;
    unsigned char *m = mmap(NULL, size, PROT_READ, MAP_SHARED, p.fd, 0);
    if (m != MAP_FAILED) {
      int bytes = f.pitches[0] / f.w >= 4 ? 4 : 2;
      for (int y = 0; y < GY; y++) for (int x = 0; x < GX; x++)
        memcpy(out + (y * GX + x) * 4, m + f.offsets[0] + (size_t)f.pitches[0] * (f.h * (2 * y + 1) / (2 * GY)) + (size_t)bytes * (f.w * (2 * x + 1) / (2 * GX)), bytes);
      munmap(m, size); r = 0;
    }
    close(p.fd);
  }
  for (int i = 0; i < 4; i++) {
    int seen = 0;
    for (int k = 0; k < i; k++) seen |= f.handles[k] == f.handles[i];
    if (f.handles[i] && !seen) { struct gem_close c = { f.handles[i], 0 }; ioctl(card, GEM_CLOSE, &c); }
  }
  return r;
}

/* how many of the points are far from what they were */
static int changed(const unsigned char *a, const unsigned char *b) {
  int n = 0;
  for (int i = 0; i < GX * GY; i++) { int d = 0; for (int k = 0; k < 3; k++) d += abs(a[i * 4 + k] - b[i * 4 + k]); n += d > 24; }
  return n;
}

/* ms until a picture with at least 40% of the points changed; -1 in two seconds without one */
static double ask(void) {
  static unsigned char before[GX * GY * 4], after[GX * GY * 4];
  uint32_t fb = shown();
  if (grid(fb, before)) return -2;
  double t0 = now();
  sendto(sock, "MENU_TOGGLE", 11, 0, (void *)&to, sizeof to);
  while (now() - t0 < 2000) {
    uint32_t n = shown();
    if (n && n != fb) {
      double t = now() - t0;
      fb = n;
      if (!grid(fb, after) && changed(before, after) * 10 >= GX * GY * 4) return t;
    }
    usleep(500);
  }
  return -1;
}

int main(int argc, char **argv) {
  int times = argc > 1 ? atoi(argv[1]) : 10;
  uint32_t ids[8] = { 0 };
  for (int i = 0; i < 4 && !crtc_id; i++) {
    char p[32]; snprintf(p, sizeof p, "/dev/dri/card%d", i);
    if ((card = open(p, O_RDWR | O_CLOEXEC)) < 0) continue;
    ioctl(card, _IO('d', 0x1f), 0);              /* never the master of the screen */
    struct card_res r = { .crtc = (uintptr_t)ids, .ncrtc = 8 };
    if (!ioctl(card, GETRESOURCES, &r)) for (unsigned k = 0; k < r.ncrtc && k < 8 && !crtc_id; k++) {
      struct crtc c = { .id = ids[k] };
      if (!ioctl(card, GETCRTC, &c) && c.valid && c.fb) crtc_id = ids[k];
    }
    if (!crtc_id) close(card);
  }
  if (!crtc_id) { puts("ERROR no picture on a screen"); return 1; }
  sock = socket(AF_INET, SOCK_DGRAM, 0);
  to.sin_family = AF_INET; to.sin_port = htons(55355); to.sin_addr.s_addr = htonl(INADDR_LOOPBACK);
  double sum[2] = { 0, 0 }; int n[2] = { 0, 0 };
  ask(); usleep(700000); ask(); usleep(700000);  /* the first opening loads the menu */
  for (int i = 0; i < times * 2; i++) {
    double t = ask();
    if (t == -2) { puts("ERROR the framebuffer cannot be read"); if (i & 1) ask(); return 1; }
    printf("%s %.1f\n", i & 1 ? "CLOSE" : "OPEN", t);
    if (t >= 0) { sum[i & 1] += t; n[i & 1]++; }
    usleep(400000 + (i * 7919 % 16) * 1000);     /* not in step with the screen */
  }
  for (int k = 0; k < 2; k++) printf("MEAN %s %.1f of %d\n", k ? "CLOSE" : "OPEN", n[k] ? sum[k] / n[k] : -1, n[k]);
  return 0;
}
