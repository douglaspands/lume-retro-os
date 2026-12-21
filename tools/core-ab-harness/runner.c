/* runner: minimal headless libretro frontend for core A/B on the PC.
 *
 *   runner <core.so> <rom> <frames> <sysdir> [options...]
 *
 * options:
 *   -o key=value      core option (others take the core's declared default, like RetroArch)
 *   -w out.wav        write the audio of frames [wav_from, frames) as 16-bit stereo WAV
 *   -f N              first frame written to the WAV (default 0)
 *   -m out.srm        write the battery save (RETRO_MEMORY_SAVE_RAM) at the end
 *   -s N:out.png      PNG of frame N (repeatable)
 *   -x N              print "FRAMEHASH N <rgb hash> WxH shape <hash>" for frame N (repeatable;
 *                     the shape hash ignores how a core scales colour levels)
 *   -d N:K            determinism check: state at frame N, run K frames, load, run K again,
 *                     compare the hashes of audio and video (and of the state at the end).
 *                     The frames of the check are not in the CPU time: do not time with -d
 *   -L                with -d, load the state before the first pass too (two replays, as a
 *                     netplay rollback does), instead of live run against replay
 *   -H video|audio    with -d, hash only the pictures or only the sound
 *   -D dir            with -d, write both end states to dir when they differ
 *   -i none|play      input script (default play: a fixed button pattern, same for every core)
 *   -q                quiet core log
 *
 * Prints one line "RESULT key=value ..." with the CPU time of retro_run only.
 * Build: gcc -O2 -Wall -o runner runner.c -I<core>/libretro-common/include -ldl
 */
#define _GNU_SOURCE
#include <dlfcn.h>
#include <stdarg.h>
#include <stdint.h>
#include <stdio.h>
#include <stdlib.h>
#include <string.h>
#include <time.h>

#include "libretro.h"

#define MAXOPT 256
static struct { char key[128]; char val[128]; int user; } opts[MAXOPT];
static int nopt;
static const char *sysdir;
static int quiet;
static enum retro_pixel_format pixfmt = RETRO_PIXEL_FORMAT_0RGB1555;
static double sample_rate;
static double fps;
static long cur_frame;
static int input_mode = 1;

static int16_t *wav;
static size_t wav_n, wav_cap;
static long wav_from;
static int recording = 1;

static uint64_t hash_av = 1469598103934665603ULL;
static int hashing;
static int det_load_first;   /* -L: load the state before the first pass too */
static int det_what;         /* -H video|audio|both */
static const char *dump_dir; /* -D dir: write both end states there when they differ */

static uint32_t *frame_rgb;
static unsigned fw, fh;

static void hash_bytes(const void *p, size_t n) {
  const unsigned char *b = p;
  for (size_t i = 0; i < n; i++) { hash_av ^= b[i]; hash_av *= 1099511628211ULL; }
}

static void set_opt(const char *key, const char *val, int user) {
  for (int i = 0; i < nopt; i++)
    if (!strcmp(opts[i].key, key)) {
      if (user || !opts[i].user) { snprintf(opts[i].val, sizeof opts[i].val, "%s", val); opts[i].user |= user; }
      return;
    }
  if (nopt == MAXOPT) return;
  snprintf(opts[nopt].key, sizeof opts[nopt].key, "%s", key);
  snprintf(opts[nopt].val, sizeof opts[nopt].val, "%s", val);
  opts[nopt].user = user;
  nopt++;
}

static void RETRO_CALLCONV log_cb(enum retro_log_level level, const char *fmt, ...) {
  if (quiet && level < RETRO_LOG_WARN) return;
  va_list ap; va_start(ap, fmt);
  fprintf(stderr, "[core] "); vfprintf(stderr, fmt, ap);
  va_end(ap);
}

static bool RETRO_CALLCONV env_cb(unsigned cmd, void *data) {
  switch (cmd & ~RETRO_ENVIRONMENT_EXPERIMENTAL) {
  case RETRO_ENVIRONMENT_GET_SYSTEM_DIRECTORY:
  case RETRO_ENVIRONMENT_GET_SAVE_DIRECTORY:
    *(const char **)data = sysdir; return true;
  case RETRO_ENVIRONMENT_SET_PIXEL_FORMAT:
    pixfmt = *(const enum retro_pixel_format *)data; return true;
  case RETRO_ENVIRONMENT_GET_LOG_INTERFACE:
    ((struct retro_log_callback *)data)->log = log_cb; return true;
  case RETRO_ENVIRONMENT_GET_CORE_OPTIONS_VERSION:
    *(unsigned *)data = 2; return true;
  case RETRO_ENVIRONMENT_SET_CORE_OPTIONS_V2: {
    const struct retro_core_options_v2 *o = data;
    for (const struct retro_core_option_v2_definition *d = o->definitions; d && d->key; d++)
      if (d->default_value) set_opt(d->key, d->default_value, 0);
    return true;
  }
  case RETRO_ENVIRONMENT_SET_CORE_OPTIONS_V2_INTL: {
    const struct retro_core_options_v2_intl *o = data;
    for (const struct retro_core_option_v2_definition *d = o->us->definitions; d && d->key; d++)
      if (d->default_value) set_opt(d->key, d->default_value, 0);
    return true;
  }
  case RETRO_ENVIRONMENT_SET_CORE_OPTIONS: {
    for (const struct retro_core_option_definition *d = data; d && d->key; d++)
      if (d->default_value) set_opt(d->key, d->default_value, 0);
    return true;
  }
  case RETRO_ENVIRONMENT_SET_CORE_OPTIONS_INTL: {
    const struct retro_core_options_intl *o = data;
    for (const struct retro_core_option_definition *d = o->us; d && d->key; d++)
      if (d->default_value) set_opt(d->key, d->default_value, 0);
    return true;
  }
  case RETRO_ENVIRONMENT_GET_VARIABLE: {
    struct retro_variable *v = data;
    for (int i = 0; i < nopt; i++)
      if (!strcmp(opts[i].key, v->key)) { v->value = opts[i].val; return true; }
    v->value = NULL; return false;
  }
  case RETRO_ENVIRONMENT_GET_VARIABLE_UPDATE:
    *(bool *)data = false; return true;
  case RETRO_ENVIRONMENT_SET_SYSTEM_AV_INFO: {
    const struct retro_system_av_info *av = data;
    if (av->timing.sample_rate != sample_rate)
      fprintf(stderr, "runner: sample rate %.1f -> %.1f at frame %ld\n", sample_rate, av->timing.sample_rate, cur_frame);
    sample_rate = av->timing.sample_rate; fps = av->timing.fps;
    return true;
  }
  case RETRO_ENVIRONMENT_GET_INPUT_BITMASKS:
    return true;
  case RETRO_ENVIRONMENT_GET_LANGUAGE:
    *(unsigned *)data = RETRO_LANGUAGE_ENGLISH; return true;
  case RETRO_ENVIRONMENT_SET_GEOMETRY:
  case RETRO_ENVIRONMENT_SET_MEMORY_MAPS:
  case RETRO_ENVIRONMENT_SET_SUPPORT_NO_GAME:
  case RETRO_ENVIRONMENT_SET_PERFORMANCE_LEVEL:
  case RETRO_ENVIRONMENT_SET_INPUT_DESCRIPTORS:
  case RETRO_ENVIRONMENT_SET_CONTROLLER_INFO:
  case RETRO_ENVIRONMENT_SET_SUBSYSTEM_INFO:
  case RETRO_ENVIRONMENT_SET_CORE_OPTIONS_DISPLAY:
  case RETRO_ENVIRONMENT_SET_CORE_OPTIONS_UPDATE_DISPLAY_CALLBACK:
  case RETRO_ENVIRONMENT_SET_DISK_CONTROL_INTERFACE:
  case RETRO_ENVIRONMENT_SET_DISK_CONTROL_EXT_INTERFACE:
  case RETRO_ENVIRONMENT_SET_CONTENT_INFO_OVERRIDE:
    return true;
  case RETRO_ENVIRONMENT_SET_SERIALIZATION_QUIRKS:
    fprintf(stderr, "runner: serialization quirks 0x%llx\n", (unsigned long long)*(uint64_t *)data);
    return true;
  default:
    return false;
  }
}

static void store_frame(const void *data, unsigned w, unsigned h, size_t pitch) {
  if (!data) return;
  if (w * h > fw * fh || !frame_rgb) frame_rgb = realloc(frame_rgb, (size_t)w * h * 4);
  fw = w; fh = h;
  for (unsigned y = 0; y < h; y++) {
    const unsigned char *row = (const unsigned char *)data + y * pitch;
    for (unsigned x = 0; x < w; x++) {
      unsigned r, g, b;
      if (pixfmt == RETRO_PIXEL_FORMAT_XRGB8888) {
        uint32_t p = ((const uint32_t *)row)[x];
        r = (p >> 16) & 255; g = (p >> 8) & 255; b = p & 255;
      } else if (pixfmt == RETRO_PIXEL_FORMAT_RGB565) {
        uint16_t p = ((const uint16_t *)row)[x];
        r = ((p >> 11) & 31) * 255 / 31; g = ((p >> 5) & 63) * 255 / 63; b = (p & 31) * 255 / 31;
      } else {
        uint16_t p = ((const uint16_t *)row)[x];
        r = ((p >> 10) & 31) * 255 / 31; g = ((p >> 5) & 31) * 255 / 31; b = (p & 31) * 255 / 31;
      }
      frame_rgb[y * w + x] = (r << 16) | (g << 8) | b;
    }
  }
}

static void RETRO_CALLCONV video_cb(const void *data, unsigned w, unsigned h, size_t pitch) {
  if (hashing && data && det_what != 2)
    for (unsigned y = 0; y < h; y++)
      hash_bytes((const unsigned char *)data + y * pitch, w * (pixfmt == RETRO_PIXEL_FORMAT_XRGB8888 ? 4 : 2));
  store_frame(data, w, h, pitch);
}

static void push_audio(const int16_t *d, size_t frames) {
  if (hashing && det_what != 1) hash_bytes(d, frames * 4);
  if (!wav || !recording || cur_frame < wav_from) return;
  if (wav_n + frames * 2 > wav_cap) {
    wav_cap = (wav_n + frames * 2) * 2;
    wav = realloc(wav, wav_cap * 2);
  }
  memcpy(wav + wav_n, d, frames * 4);
  wav_n += frames * 2;
}
static void RETRO_CALLCONV audio_cb(int16_t l, int16_t r) { int16_t s[2] = { l, r }; push_audio(s, 1); }
static size_t RETRO_CALLCONV audio_batch_cb(const int16_t *d, size_t frames) { push_audio(d, frames); return frames; }
static void RETRO_CALLCONV input_poll_cb(void) {}

/* the same button pattern for every core: past the title screens, then move and act */
static int16_t buttons(long f) {
  int16_t m = 0;
  if (input_mode == 0) return 0;
  if (f >= 200 && f % 300 < 6) m |= 1 << RETRO_DEVICE_ID_JOYPAD_START;
  if (f >= 900) {
    if ((f / 120) % 3 != 0) m |= 1 << RETRO_DEVICE_ID_JOYPAD_RIGHT;
    else m |= 1 << RETRO_DEVICE_ID_JOYPAD_LEFT;
    if (f % 45 < 8) m |= 1 << RETRO_DEVICE_ID_JOYPAD_B;
    if (f % 90 >= 20 && f % 90 < 26) m |= 1 << RETRO_DEVICE_ID_JOYPAD_A;
    if (f % 150 >= 60 && f % 150 < 64) m |= 1 << RETRO_DEVICE_ID_JOYPAD_Y;
  }
  return m;
}
static int16_t RETRO_CALLCONV input_state_cb(unsigned port, unsigned device, unsigned index, unsigned id) {
  (void)index;
  if (port != 0 || device != RETRO_DEVICE_JOYPAD) return 0;
  int16_t m = buttons(cur_frame);
  if (id == RETRO_DEVICE_ID_JOYPAD_MASK) return m;
  return (m >> id) & 1;
}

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
  if (!frame_rgb) return;
  size_t row = 1 + fw * 3, raw_n = row * fh;
  unsigned char *raw = malloc(raw_n);
  for (unsigned y = 0; y < fh; y++) {
    raw[y * row] = 0;
    for (unsigned x = 0; x < fw; x++) {
      uint32_t p = frame_rgb[y * fw + x];
      unsigned char *o = raw + y * row + 1 + x * 3;
      o[0] = p >> 16; o[1] = p >> 8; o[2] = p;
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

/* hash of the picture in RGB, the same for cores with different pixel formats */
static void print_frame_hash(long n) {
  /* exact RGB, and the shape only (each channel above half), which does not depend on how a
   * core scales the console's 3-bit colour levels to RGB565 */
  uint64_t h = 1469598103934665603ULL, s = h;
  for (size_t i = 0; frame_rgb && i < (size_t)fw * fh; i++) {
    unsigned char b[3] = { frame_rgb[i] >> 16, frame_rgb[i] >> 8, frame_rgb[i] };
    for (int k = 0; k < 3; k++) {
      h ^= b[k]; h *= 1099511628211ULL;
      s ^= b[k] >= 0x80; s *= 1099511628211ULL;
    }
  }
  printf("FRAMEHASH %ld %016llx %ux%u shape %016llx\n", n, (unsigned long long)h, fw, fh,
         (unsigned long long)s);
}

static void write_wav(const char *path) {
  FILE *f = fopen(path, "wb");
  if (!f) { perror(path); exit(1); }
  uint32_t rate = (uint32_t)(sample_rate + 0.5), bytes = (uint32_t)(wav_n * 2);
  unsigned char h[44];
  memcpy(h, "RIFF", 4); uint32_t v = 36 + bytes; memcpy(h + 4, &v, 4);
  memcpy(h + 8, "WAVEfmt ", 8); v = 16; memcpy(h + 16, &v, 4);
  uint16_t s = 1; memcpy(h + 20, &s, 2); s = 2; memcpy(h + 22, &s, 2);
  memcpy(h + 24, &rate, 4); v = rate * 4; memcpy(h + 28, &v, 4);
  s = 4; memcpy(h + 32, &s, 2); s = 16; memcpy(h + 34, &s, 2);
  memcpy(h + 36, "data", 4); memcpy(h + 40, &bytes, 4);
  fwrite(h, 1, 44, f); fwrite(wav, 2, wav_n, f); fclose(f);
}

static double now_cpu(void) {
  struct timespec t; clock_gettime(CLOCK_THREAD_CPUTIME_ID, &t);
  return t.tv_sec + t.tv_nsec / 1e9;
}

#define SYM(name) do { *(void **)&p_##name = dlsym(h, #name); if (!p_##name) { fprintf(stderr, "missing %s\n", #name); return 1; } } while (0)

int main(int argc, char **argv) {
  if (argc < 5) { fprintf(stderr, "usage: runner core.so rom frames sysdir [-o k=v] [-w wav] [-f N] [-s N:png] [-d N:K] [-i none|play] [-q]\n"); return 2; }
  const char *core = argv[1], *rom = argv[2];
  long frames = atol(argv[3]);
  sysdir = argv[4];
  const char *wav_path = NULL, *sram_path = NULL;
  long shot_at[32]; const char *shot_path[32]; int nshot = 0;
  long det_at = -1, det_len = 0;
  long fh_at[32]; int nfh = 0;
  for (int i = 5; i < argc; i++) {
    if (!strcmp(argv[i], "-o") && i + 1 < argc) {
      char *kv = argv[++i], *eq = strchr(kv, '=');
      if (!eq) return 2;
      *eq = 0; set_opt(kv, eq + 1, 1);
    } else if (!strcmp(argv[i], "-w") && i + 1 < argc) wav_path = argv[++i];
    else if (!strcmp(argv[i], "-f") && i + 1 < argc) wav_from = atol(argv[++i]);
    else if (!strcmp(argv[i], "-m") && i + 1 < argc) sram_path = argv[++i];
    else if (!strcmp(argv[i], "-s") && i + 1 < argc && nshot < 32) {
      char *a = argv[++i], *c = strchr(a, ':');
      if (!c) return 2;
      *c = 0; shot_at[nshot] = atol(a); shot_path[nshot++] = c + 1;
    } else if (!strcmp(argv[i], "-d") && i + 1 < argc) {
      char *a = argv[++i], *c = strchr(a, ':');
      if (!c) return 2;
      *c = 0; det_at = atol(a); det_len = atol(c + 1);
    } else if (!strcmp(argv[i], "-i") && i + 1 < argc) input_mode = strcmp(argv[++i], "none") != 0;
    else if (!strcmp(argv[i], "-q")) quiet = 1;
    else if (!strcmp(argv[i], "-x") && i + 1 < argc && nfh < 32) fh_at[nfh++] = atol(argv[++i]);
    else if (!strcmp(argv[i], "-L")) det_load_first = 1;
    else if (!strcmp(argv[i], "-D") && i + 1 < argc) dump_dir = argv[++i];
    else if (!strcmp(argv[i], "-H") && i + 1 < argc) {
      const char *w = argv[++i];
      det_what = !strcmp(w, "video") ? 1 : !strcmp(w, "audio") ? 2 : 0;
    }
    else { fprintf(stderr, "unknown argument %s\n", argv[i]); return 2; }
  }
  if (wav_path) { wav_cap = 1 << 20; wav = malloc(wav_cap * 2); }
  crc_init();

  void *h = dlopen(core, RTLD_NOW | RTLD_LOCAL);
  if (!h) { fprintf(stderr, "%s\n", dlerror()); return 1; }
  void (*p_retro_set_environment)(retro_environment_t);
  void (*p_retro_set_video_refresh)(retro_video_refresh_t);
  void (*p_retro_set_audio_sample)(retro_audio_sample_t);
  void (*p_retro_set_audio_sample_batch)(retro_audio_sample_batch_t);
  void (*p_retro_set_input_poll)(retro_input_poll_t);
  void (*p_retro_set_input_state)(retro_input_state_t);
  void (*p_retro_init)(void);
  bool (*p_retro_load_game)(const struct retro_game_info *);
  void (*p_retro_get_system_av_info)(struct retro_system_av_info *);
  void (*p_retro_get_system_info)(struct retro_system_info *);
  void (*p_retro_run)(void);
  size_t (*p_retro_serialize_size)(void);
  bool (*p_retro_serialize)(void *, size_t);
  bool (*p_retro_unserialize)(const void *, size_t);
  void (*p_retro_unload_game)(void);
  void (*p_retro_deinit)(void);
  SYM(retro_set_environment); SYM(retro_set_video_refresh); SYM(retro_set_audio_sample);
  SYM(retro_set_audio_sample_batch); SYM(retro_set_input_poll); SYM(retro_set_input_state);
  SYM(retro_init); SYM(retro_load_game); SYM(retro_get_system_av_info); SYM(retro_get_system_info);
  SYM(retro_run); SYM(retro_serialize_size); SYM(retro_serialize); SYM(retro_unserialize);
  SYM(retro_unload_game); SYM(retro_deinit);

  p_retro_set_environment(env_cb);
  p_retro_set_video_refresh(video_cb);
  p_retro_set_audio_sample(audio_cb);
  p_retro_set_audio_sample_batch(audio_batch_cb);
  p_retro_set_input_poll(input_poll_cb);
  p_retro_set_input_state(input_state_cb);
  p_retro_init();

  struct retro_system_info si; memset(&si, 0, sizeof si);
  p_retro_get_system_info(&si);
  struct retro_game_info gi; memset(&gi, 0, sizeof gi);
  gi.path = rom;
  void *romdata = NULL;
  if (!si.need_fullpath) {
    FILE *f = fopen(rom, "rb");
    if (!f) { perror(rom); return 1; }
    fseek(f, 0, SEEK_END); long n = ftell(f); fseek(f, 0, SEEK_SET);
    romdata = malloc(n);
    if (fread(romdata, 1, n, f) != (size_t)n) return 1;
    fclose(f);
    gi.data = romdata; gi.size = n;
  }
  if (!p_retro_load_game(&gi)) { fprintf(stderr, "load failed\n"); return 1; }
  struct retro_system_av_info av; p_retro_get_system_av_info(&av);
  sample_rate = av.timing.sample_rate; fps = av.timing.fps;

  double cpu = 0;
  int det_ok = -1;
  size_t state_size = p_retro_serialize_size();
  for (cur_frame = 0; cur_frame < frames; cur_frame++) {
    for (int s = 0; s < nshot; s++)
      if (shot_at[s] == cur_frame - 1) write_png(shot_path[s]);
    for (int s = 0; s < nfh; s++)
      if (fh_at[s] == cur_frame - 1) print_frame_hash(fh_at[s]);
    if (cur_frame == det_at) {
      size_t n = p_retro_serialize_size();
      void *st = malloc(n), *end1 = malloc(n), *end2 = malloc(n);
      if (!p_retro_serialize(st, n)) { fprintf(stderr, "serialize failed\n"); return 1; }
      long base = cur_frame;
      recording = 0;
      if (det_load_first) p_retro_unserialize(st, n);
      hashing = 1; hash_av = 1469598103934665603ULL;
      for (long k = 0; k < det_len; k++) { cur_frame = base + k; p_retro_run(); }
      uint64_t h1 = hash_av; p_retro_serialize(end1, n);
      if (!p_retro_unserialize(st, n)) { fprintf(stderr, "unserialize failed\n"); return 1; }
      hash_av = 1469598103934665603ULL;
      for (long k = 0; k < det_len; k++) { cur_frame = base + k; p_retro_run(); }
      uint64_t h2 = hash_av; p_retro_serialize(end2, n);
      hashing = 0;
      int same_state = memcmp(end1, end2, n) == 0;
      det_ok = h1 == h2 && same_state;
      fprintf(stderr, "runner: determinism av %016llx %016llx state %s\n",
              (unsigned long long)h1, (unsigned long long)h2, same_state ? "same" : "DIFFERENT");
      if (!same_state) {
        size_t first = 0, diff = 0;
        for (size_t i = 0; i < n; i++) if (((unsigned char *)end1)[i] != ((unsigned char *)end2)[i]) { if (!diff) first = i; diff++; }
        fprintf(stderr, "runner: state differs in %zu bytes, first at offset %zu of %zu\n", diff, first, n);
        fprintf(stderr, "runner: offsets:");
        for (size_t i = 0, k = 0; i < n && k < 64; i++)
          if (((unsigned char *)end1)[i] != ((unsigned char *)end2)[i]) { fprintf(stderr, " %zu", i); k++; }
        fprintf(stderr, "\n");
        if (dump_dir) {
          char p[1024]; FILE *f;
          snprintf(p, sizeof p, "%s/state-pass1.bin", dump_dir);
          if ((f = fopen(p, "wb"))) { fwrite(end1, 1, n, f); fclose(f); }
          snprintf(p, sizeof p, "%s/state-pass2.bin", dump_dir);
          if ((f = fopen(p, "wb"))) { fwrite(end2, 1, n, f); fclose(f); }
        }
      }
      /* continue from the end of the second pass, as if the replay were the real run */
      cur_frame = base + det_len;
      recording = 1;
      free(st); free(end1); free(end2);
      if (cur_frame >= frames) break;
    }
    double t0 = now_cpu();
    p_retro_run();
    cpu += now_cpu() - t0;
  }
  for (int s = 0; s < nshot; s++)
    if (shot_at[s] >= frames - 1) write_png(shot_path[s]);
  if (wav_path) write_wav(wav_path);
  double per = cpu / frames * 1000.0;
  /* the battery save the frontend writes as .srm (its size tells two cores' formats apart) */
  size_t (*p_mem_size)(unsigned) = (size_t (*)(unsigned))dlsym(h, "retro_get_memory_size");
  void *(*p_mem_data)(unsigned) = (void *(*)(unsigned))dlsym(h, "retro_get_memory_data");
  size_t sram = p_mem_size ? p_mem_size(RETRO_MEMORY_SAVE_RAM) : 0;
  if (sram_path && p_mem_data && sram) {
    FILE *f = fopen(sram_path, "wb");
    if (f) { fwrite(p_mem_data(RETRO_MEMORY_SAVE_RAM), 1, sram, f); fclose(f); }
  }
  printf("RESULT core=%s frames=%ld cpu_s=%.3f ms_per_frame=%.3f pct_of_frame=%.1f fps=%.3f rate=%.0f state=%zu sram=%zu det=%s\n",
         si.library_name, frames, cpu, per, per / (1000.0 / fps) * 100.0, fps, sample_rate, state_size,
         sram, det_ok < 0 ? "-" : det_ok ? "ok" : "FAIL");
  p_retro_unload_game();
  p_retro_deinit();
  return 0;
}
