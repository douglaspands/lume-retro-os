/* linkhost: a minimal libretro frontend that runs one GBA core instance as the
 * host or the client of a netpacket session over TCP on the PC, with scripted
 * buttons and PNG captures. Two of them (two processes) make a link cable test.
 *
 *   linkhost <core.so> <rom> host|client <port> <frames> <script> <outdir>
 *
 * script lines: "<frame> <button> <frames held>" (button: a b start select up
 * down left right l r) or "<frame> shot" (PNG of that frame in outdir).
 * LINKHOST_FAST=1 runs without the 60 Hz pacing. <rom> "none" starts the core
 * with no content (a GBA with no cartridge, for multiboot); <port> 0 runs one
 * GBA alone, with no session.
 *
 * Console-like conditions (all optional, in microseconds):
 * LINKHOST_LAT_US   one-way network delay: a packet is delivered that long
 *                   after it was sent (both processes share CLOCK_MONOTONIC);
 * LINKHOST_WORK_US  extra busy time per frame, as a slower CPU would spend;
 * LINKHOST_PHASE_US the frame pacing starts that much later, so the two
 *                   processes' frames are out of phase, as two displays are;
 * LINKHOST_STALL    "<frame>:<us>": one pause of that length after that
 *                   frame, as a console that hiccups (a slow card write).
 * At the end the game is unloaded (retro_unload_game, retro_deinit) and the
 * speed is printed: frames, seconds and frames per second.
 */
#include <dlfcn.h>
#include <errno.h>
#include <fcntl.h>
#include <netinet/in.h>
#include <netinet/tcp.h>
#include <stdarg.h>
#include <stdint.h>
#include <stdio.h>
#include <stdlib.h>
#include <string.h>
#include <sys/socket.h>
#include <time.h>
#include <unistd.h>
#include <arpa/inet.h>

#include "libretro.h"

static int sock = -1;
static int role_host;
static uint16_t peer_id;
static const struct retro_netpacket_callback *np;
static unsigned char rbuf[1 << 20];
static size_t rlen;
static uint16_t frame_px[240 * 160];
static unsigned fw = 240, fh = 160;
static long cur_frame;

struct ev { long frame; int id; long held; int shot; };
static struct ev evs[4096];
static int nev;
static const char *outdir;

/* ---- PNG (uncompressed deflate) ---- */
static uint32_t crc_table[256];
static void crc_init(void) {
  for (uint32_t n = 0; n < 256; n++) {
    uint32_t c = n;
    for (int k = 0; k < 8; k++) c = c & 1 ? 0xedb88320u ^ (c >> 1) : c >> 1;
    crc_table[n] = c;
  }
}
static uint32_t crc(uint32_t c, const unsigned char *b, size_t n) {
  c ^= 0xffffffffu;
  while (n--) c = crc_table[(c ^ *b++) & 0xff] ^ (c >> 8);
  return c ^ 0xffffffffu;
}
static void be32(unsigned char *p, uint32_t v) { p[0]=v>>24; p[1]=v>>16; p[2]=v>>8; p[3]=v; }
static void chunk(FILE *f, const char *type, const unsigned char *d, uint32_t n) {
  unsigned char h[8]; be32(h, n); memcpy(h + 4, type, 4);
  fwrite(h, 1, 8, f); if (n) fwrite(d, 1, n, f);
  uint32_t c = crc(0, h + 4, 4); c = crc(c, d, n);
  unsigned char t[4]; be32(t, c); fwrite(t, 1, 4, f);
}
static void write_png(const char *path) {
  size_t row = 1 + fw * 3, raw_n = row * fh;
  unsigned char *raw = malloc(raw_n);
  for (unsigned y = 0; y < fh; y++) {
    raw[y * row] = 0;
    for (unsigned x = 0; x < fw; x++) {
      uint16_t p = frame_px[y * fw + x];
      unsigned char *o = raw + y * row + 1 + x * 3;
      o[0] = ((p >> 11) & 31) * 255 / 31; o[1] = ((p >> 5) & 63) * 255 / 63; o[2] = (p & 31) * 255 / 31;
    }
  }
  size_t blocks = (raw_n + 65534) / 65535, z_n = 2 + raw_n + blocks * 5 + 4;
  unsigned char *z = malloc(z_n), *q = z;
  *q++ = 0x78; *q++ = 0x01;
  uint32_t a = 1, b = 0;
  for (size_t i = 0; i < raw_n; i++) { a = (a + raw[i]) % 65521; b = (b + a) % 65521; }
  for (size_t off = 0; off < raw_n; off += 65535) {
    size_t n = raw_n - off > 65535 ? 65535 : raw_n - off;
    *q++ = off + n >= raw_n; *q++ = n & 255; *q++ = n >> 8; *q++ = ~n & 255; *q++ = (~n >> 8) & 255;
    memcpy(q, raw + off, n); q += n;
  }
  be32(q, (b << 16) | a); q += 4;
  FILE *f = fopen(path, "wb");
  if (!f) { perror(path); exit(1); }
  fwrite("\x89PNG\r\n\x1a\n", 1, 8, f);
  unsigned char ih[13]; be32(ih, fw); be32(ih + 4, fh); ih[8] = 8; ih[9] = 2; ih[10] = ih[11] = ih[12] = 0;
  chunk(f, "IHDR", ih, 13); chunk(f, "IDAT", z, q - z); chunk(f, "IEND", NULL, 0);
  fclose(f); free(raw); free(z);
}

/* ---- netpacket over TCP: frames of [u32 len][u64 sent us][payload] ---- */
static long lat_us;
static uint64_t now_us(void) {
  struct timespec t; clock_gettime(CLOCK_MONOTONIC, &t);
  return (uint64_t)t.tv_sec * 1000000u + t.tv_nsec / 1000;
}
static void RETRO_CALLCONV np_send(int flags, const void *buf, size_t len, uint16_t to) {
  (void)flags; (void)to;
  if (sock < 0 || !buf || !len) return;
  unsigned char h[12]; uint64_t t = now_us();
  be32(h, (uint32_t)len); be32(h + 4, (uint32_t)(t >> 32)); be32(h + 8, (uint32_t)t);
  if (write(sock, h, 12) != 12 || write(sock, buf, len) != (ssize_t)len) {
    fprintf(stderr, "linkhost: send failed\n"); exit(1);
  }
}
static uint32_t rd32(const unsigned char *p) {
  return ((uint32_t)p[0] << 24) | (p[1] << 16) | (p[2] << 8) | p[3];
}
static void RETRO_CALLCONV np_poll(void) {
  if (sock < 0) return;
  for (;;) {
    ssize_t n = read(sock, rbuf + rlen, sizeof(rbuf) - rlen);
    if (n > 0) rlen += n;
    else if (n == 0) { fprintf(stderr, "linkhost: peer closed\n"); exit(0); }
    else break;
  }
  size_t off = 0;
  uint64_t now = now_us();
  while (rlen - off >= 12) {
    uint32_t n = rd32(rbuf + off);
    uint64_t sent = ((uint64_t)rd32(rbuf + off + 4) << 32) | rd32(rbuf + off + 8);
    if (rlen - off - 12 < n) break;
    if (lat_us && now < sent + (uint64_t)lat_us) break;   /* still on the wire */
    np->receive(rbuf + off + 12, n, peer_id);
    off += 12 + n;
  }
  memmove(rbuf, rbuf + off, rlen - off);
  rlen -= off;
}

/* ---- libretro callbacks ---- */
static void log_cb(enum retro_log_level l, const char *fmt, ...) {
  (void)l; va_list ap; va_start(ap, fmt); vfprintf(stderr, fmt, ap); va_end(ap);
}
static bool RETRO_CALLCONV env(unsigned cmd, void *data) {
  switch (cmd) {
  case RETRO_ENVIRONMENT_GET_LOG_INTERFACE:
    ((struct retro_log_callback *)data)->log = log_cb; return true;
  case RETRO_ENVIRONMENT_SET_PIXEL_FORMAT:
    return *(enum retro_pixel_format *)data == RETRO_PIXEL_FORMAT_RGB565;
  case RETRO_ENVIRONMENT_GET_SYSTEM_DIRECTORY:
  case RETRO_ENVIRONMENT_GET_SAVE_DIRECTORY:
    *(const char **)data = outdir; return true;
  case RETRO_ENVIRONMENT_SET_NETPACKET_INTERFACE:
    np = data; return true;
  case RETRO_ENVIRONMENT_GET_VARIABLE:
    ((struct retro_variable *)data)->value = NULL; return false;
  case RETRO_ENVIRONMENT_GET_VARIABLE_UPDATE:
    *(bool *)data = false; return true;
  case RETRO_ENVIRONMENT_GET_CORE_OPTIONS_VERSION:
    *(unsigned *)data = 0; return true;
  default:
    return false;
  }
}
static void RETRO_CALLCONV video(const void *d, unsigned w, unsigned h, size_t pitch) {
  if (!d) return;
  fw = w; fh = h;
  for (unsigned y = 0; y < h; y++) memcpy(frame_px + y * w, (const char *)d + y * pitch, w * 2);
}
static void RETRO_CALLCONV audio1(int16_t l, int16_t r) { (void)l; (void)r; }
static size_t RETRO_CALLCONV audio(const int16_t *d, size_t n) { (void)d; return n; }
static void RETRO_CALLCONV input_poll(void) {}
static int16_t RETRO_CALLCONV input_state(unsigned port, unsigned dev, unsigned idx, unsigned id) {
  (void)idx;
  if (port || dev != RETRO_DEVICE_JOYPAD) return 0;
  for (int i = 0; i < nev; i++)
    if (!evs[i].shot && evs[i].id == (int)id && cur_frame >= evs[i].frame &&
        cur_frame < evs[i].frame + evs[i].held)
      return 1;
  return 0;
}

static int button(const char *s) {
  static const struct { const char *n; int id; } t[] = {
    {"a", RETRO_DEVICE_ID_JOYPAD_A}, {"b", RETRO_DEVICE_ID_JOYPAD_B},
    {"start", RETRO_DEVICE_ID_JOYPAD_START}, {"select", RETRO_DEVICE_ID_JOYPAD_SELECT},
    {"up", RETRO_DEVICE_ID_JOYPAD_UP}, {"down", RETRO_DEVICE_ID_JOYPAD_DOWN},
    {"left", RETRO_DEVICE_ID_JOYPAD_LEFT}, {"right", RETRO_DEVICE_ID_JOYPAD_RIGHT},
    {"l", RETRO_DEVICE_ID_JOYPAD_L}, {"r", RETRO_DEVICE_ID_JOYPAD_R}};
  for (unsigned i = 0; i < sizeof(t) / sizeof(t[0]); i++)
    if (!strcmp(s, t[i].n)) return t[i].id;
  fprintf(stderr, "linkhost: unknown button %s\n", s); exit(2);
}

static void load_script(const char *path) {
  FILE *f = fopen(path, "r");
  if (!f) { perror(path); exit(2); }
  char line[256];
  while (fgets(line, sizeof line, f)) {
    long fr, held = 6; char what[32];
    int n = sscanf(line, "%ld %31s %ld", &fr, what, &held);
    if (n < 2 || line[0] == '#') continue;
    evs[nev].frame = fr;
    if (!strcmp(what, "shot")) evs[nev].shot = 1;
    else { evs[nev].id = button(what); evs[nev].held = held; }
    nev++;
  }
  fclose(f);
}

static void connect_tcp(int port) {
  struct sockaddr_in a = { .sin_family = AF_INET, .sin_port = htons(port) };
  a.sin_addr.s_addr = htonl(INADDR_LOOPBACK);
  if (role_host) {
    int l = socket(AF_INET, SOCK_STREAM, 0), one = 1;
    setsockopt(l, SOL_SOCKET, SO_REUSEADDR, &one, sizeof one);
    if (bind(l, (void *)&a, sizeof a) || listen(l, 1)) { perror("listen"); exit(1); }
    sock = accept(l, NULL, NULL);
    close(l);
  } else {
    for (int i = 0; i < 100; i++) {
      sock = socket(AF_INET, SOCK_STREAM, 0);
      if (!connect(sock, (void *)&a, sizeof a)) break;
      close(sock); sock = -1; usleep(100000);
    }
    if (sock < 0) { perror("connect"); exit(1); }
  }
  int one = 1;
  setsockopt(sock, IPPROTO_TCP, TCP_NODELAY, &one, sizeof one);
  fcntl(sock, F_SETFL, O_NONBLOCK);
}

int main(int argc, char **argv) {
  if (argc != 8) {
    fprintf(stderr, "usage: linkhost <core.so> <rom> host|client <port> <frames> <script> <outdir>\n");
    return 2;
  }
  role_host = !strcmp(argv[3], "host");
  long frames = atol(argv[5]);
  outdir = argv[7];
  int fast = getenv("LINKHOST_FAST") != NULL;
  if (getenv("LINKHOST_LOG") && !freopen(getenv("LINKHOST_LOG"), "w", stderr))
    return 1;
  crc_init();
  load_script(argv[6]);

  void *h = dlopen(argv[1], RTLD_NOW | RTLD_LOCAL);
  if (!h) { fprintf(stderr, "%s\n", dlerror()); return 1; }
#define SYM(n) void *n##_p = dlsym(h, #n); if (!n##_p) { fprintf(stderr, "no " #n "\n"); return 1; }
  SYM(retro_set_environment) SYM(retro_set_video_refresh) SYM(retro_set_audio_sample)
  SYM(retro_set_audio_sample_batch) SYM(retro_set_input_poll) SYM(retro_set_input_state)
  SYM(retro_init) SYM(retro_load_game) SYM(retro_run) SYM(retro_unload_game) SYM(retro_deinit)
  ((void (*)(retro_environment_t))retro_set_environment_p)(env);
  ((void (*)(retro_video_refresh_t))retro_set_video_refresh_p)(video);
  ((void (*)(retro_audio_sample_t))retro_set_audio_sample_p)(audio1);
  ((void (*)(retro_audio_sample_batch_t))retro_set_audio_sample_batch_p)(audio);
  ((void (*)(retro_input_poll_t))retro_set_input_poll_p)(input_poll);
  ((void (*)(retro_input_state_t))retro_set_input_state_p)(input_state);
  ((void (*)(void))retro_init_p)();
  /* "none": no content, a GBA with no cartridge (multiboot from the other). */
  struct retro_game_info gi = { .path = argv[2] };
  if (!((bool (*)(const struct retro_game_info *))retro_load_game_p)(
          strcmp(argv[2], "none") ? &gi : NULL)) {
    fprintf(stderr, "linkhost: load failed\n"); return 1;
  }
  if (!np) { fprintf(stderr, "linkhost: the core has no netpacket interface\n"); return 1; }

  /* Port 0: one GBA alone, no session (to see what a game does by itself). */
  if (atoi(argv[4])) {
    connect_tcp(atoi(argv[4]));
    peer_id = role_host ? 1 : 0;
    np->start(role_host ? 0 : 1, np_send, np_poll);
    if (role_host && np->connected && !np->connected(1)) {
      fprintf(stderr, "linkhost: the core refused the client\n"); return 1;
    }
  }

  lat_us = getenv("LINKHOST_LAT_US") ? atol(getenv("LINKHOST_LAT_US")) : 0;
  long work_us = getenv("LINKHOST_WORK_US") ? atol(getenv("LINKHOST_WORK_US")) : 0;
  long phase_us = getenv("LINKHOST_PHASE_US") ? atol(getenv("LINKHOST_PHASE_US")) : 0;
  long stall_frame = -1, stall_us = 0;
  if (getenv("LINKHOST_STALL"))
    sscanf(getenv("LINKHOST_STALL"), "%ld:%ld", &stall_frame, &stall_us);
  if (phase_us > 0) usleep(phase_us);

  struct timespec t0; clock_gettime(CLOCK_MONOTONIC, &t0);
  uint64_t start_us = now_us();
  for (cur_frame = 0; cur_frame < frames; cur_frame++) {
    np_poll();
    ((void (*)(void))retro_run_p)();
    if (work_us) {
      uint64_t until = now_us() + work_us;
      while (now_us() < until) np_poll();   /* busy, as a slower CPU; the network still moves */
    }
    if (cur_frame == stall_frame) usleep(stall_us);
    for (int i = 0; i < nev; i++)
      if (evs[i].shot && evs[i].frame == cur_frame) {
        char p[512];
        snprintf(p, sizeof p, "%s/%s-%06ld.png", outdir, role_host ? "host" : "client", cur_frame);
        write_png(p);
      }
    if (!fast) {
      struct timespec now; clock_gettime(CLOCK_MONOTONIC, &now);
      /* As a display with vsync: wait for the next refresh; a late frame
       * misses it and waits for the one after (no catching up). */
      long el_us = (now.tv_sec - t0.tv_sec) * 1000000L + (now.tv_nsec - t0.tv_nsec) / 1000;
      long due_us = (el_us / 16743L + 1) * 16743L;
      usleep(due_us - el_us);
    }
  }
  double secs = (now_us() - start_us) / 1e6;
  fprintf(stderr, "linkhost: %ld frames in %.2f s (%.2f fps)\n", frames, secs, frames / secs);
  fflush(stderr);
  ((void (*)(void))retro_unload_game_p)();
  ((void (*)(void))retro_deinit_p)();
  return 0;
}
