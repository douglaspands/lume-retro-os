/* staterun: minimal headless libretro frontend for save state checks between builds
 * (for example a 32-bit and a 64-bit build of the same core, lume-link 11.7).
 *
 *   staterun <core.so> <rom> <sysdir> save <N> <K> <out.state> [-o key=value]... [-e end.state]
 *   staterun <core.so> <rom> <sysdir> load <in.state> <N> <K> [-o key=value]... [-e end.state]
 *
 * save: runs N frames, writes the state (retro_serialize, the whole buffer) to out.state,
 *       then runs K frames more.
 * load: loads the game, loads in.state (a state made at frame N, passed at the size of the
 *       file, as RetroArch does) and runs K frames.
 * Both print "STATERUN video=<hash> audio=<hash> end=<hash of the state after the K frames>
 * quirks=<serialization quirks>", so a save on one build and a load on another give the
 * same line when the state carries over. The buttons follow the frame number (the same
 * pattern as runner.c), so the K frames get the same input in both runs. -e writes the state
 * after the K frames too.
 *
 *   staterun <core.so> <rom> <sysdir> bench <N> <K> [-o key=value]...
 *
 * bench: runs N frames, then K frames timing each retro_run, a retro_serialize after it (what
 *       the netplay centre does every frame), a copy of the state and a retro_unserialize, and
 *       prints "BENCH size=<bytes> run=<mean>/<p95> serialize=... copy=... unserialize=..." in
 *       microseconds, on the console itself (lume-link 11.11: the cost of the centre).
 *
 *   staterun <core.so> <rom> <sysdir> rollback <N> <K> <B> [-s STEP] [-v PREFIX] [-o key=value]...
 *
 * rollback: the member of a RetroArch netplay match against its centre. The centre runs N + K
 *       frames. The member takes the centre's state of frame N and runs the same K frames, but
 *       every 7 frames it runs B frames with other buttons, goes back and runs them again without
 *       sound and picture. States are asked for as netplay does (fast savestates, the rollback
 *       context). Every STEP frames (default 10) both states are compared; prints
 *       "ROLLBACK compared=<n> different=<n> first=<frame> bytes=<ranges>" and ends with 1 when
 *       one differs. The pictures of the member's frames that are shown and not run again are compared
 *       too: "PICTURE shown=<n> different=<n> first=<frame> guessed=<n> wrong=<n>", for information (a core that draws
 *       over the picture before may differ); wrong: the frames with the other buttons whose picture was
 *       another, without which the rollbacks prove nothing about a filter that keeps the frames before). B = 0: only the state taken at the start. -v writes the two states
 *       of the first different frame to PREFIX.centre and PREFIX.member.
 * -p: keeps the pictures of the centre (up to a few hundred MB) and also prints "PIXELS mean=<n> most=<n> of=<n>",
 *       how many pixels are not the same in the frames of PICTURE that differ.
 * -c: the player of an arcade board: a coin and the start every 5 s, and a stick and buttons that change
 *       every few frames, so that the frames with the other buttons are seen on the screen.
 * Build: gcc -O2 -Wall -o staterun staterun.c -I<core>/libretro-common/include -ldl
 */
#define _GNU_SOURCE
#include <dlfcn.h>
#include <link.h>
#include <stdarg.h>
#include <stdint.h>
#include <stdio.h>
#include <stdlib.h>
#include <string.h>
#include <time.h>

#include "libretro.h"

static double now_us(void) {
  struct timespec t;
  clock_gettime(CLOCK_MONOTONIC, &t);
  return t.tv_sec * 1e6 + t.tv_nsec / 1e3;
}

static int cmp_double(const void *a, const void *b) {
  double x = *(const double *)a, y = *(const double *)b;
  return (x > y) - (x < y);
}

/* "<mean>/<p95>" of k samples, in microseconds; sorts the samples */
static void print_stat(const char *name, double *s, long k) {
  double sum = 0;
  for (long i = 0; i < k; i++) sum += s[i];
  qsort(s, k, sizeof *s, cmp_double);
  printf(" %s=%.0f/%.0f", name, sum / k, s[(long)(k * 0.95)]);
}

#define MAXOPT 256
static struct { char key[128]; char val[128]; int user; } opts[MAXOPT];
static int nopt;
static const char *sysdir;
static enum retro_pixel_format pixfmt = RETRO_PIXEL_FORMAT_0RGB1555;
static long cur_frame;
static int hashing;
static unsigned char sram_now[32768];
static int keep_sram; /* rollback -r: the save RAM goes back with each state, which RetroArch does not do */
static int in_match, fast_state, replaying; /* rollback: netplay on, a state of its own asked for, frames run again */
static uint64_t hash_video = 1469598103934665603ULL, hash_audio = 1469598103934665603ULL;
static unsigned long long quirks;

static void hash_bytes(uint64_t *h, const void *p, size_t n) {
  const unsigned char *b = p;
  for (size_t i = 0; i < n; i++) { *h ^= b[i]; *h *= 1099511628211ULL; }
}

/* a faster hash for big buffers (a 16 MB state per frame on a Cortex-A7): 8 bytes at a time,
   the tail byte by byte; not the same value as hash_bytes */
static uint64_t hash_words(const void *p, size_t n) {
  const unsigned char *b = p;
  uint64_t h = 1469598103934665603ULL, w;
  size_t i = 0;
  for (; i + 8 <= n; i += 8) {
    memcpy(&w, b + i, 8);
    h = (h ^ w) * 1099511628211ULL;
    h ^= h >> 29;
  }
  for (; i < n; i++) h = (h ^ b[i]) * 1099511628211ULL;
  return h;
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
  if (level < RETRO_LOG_WARN) return;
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
  case RETRO_ENVIRONMENT_GET_VARIABLE: {
    struct retro_variable *v = data;
    for (int i = 0; i < nopt; i++)
      if (!strcmp(opts[i].key, v->key)) { v->value = opts[i].val; return true; }
    v->value = NULL; return false;
  }
  case RETRO_ENVIRONMENT_GET_CAN_DUPE:
    *(bool *)data = true; return true;
  case RETRO_ENVIRONMENT_GET_VARIABLE_UPDATE:
    *(bool *)data = false; return true;
  case RETRO_ENVIRONMENT_SET_SERIALIZATION_QUIRKS:
    quirks = *(uint64_t *)data; return true;
  case RETRO_ENVIRONMENT_GET_INPUT_BITMASKS:
  case RETRO_ENVIRONMENT_SET_SYSTEM_AV_INFO:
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
  case RETRO_ENVIRONMENT_GET_AUDIO_VIDEO_ENABLE & ~RETRO_ENVIRONMENT_EXPERIMENTAL:
    if (!in_match) return false;
    *(int *)data = (replaying ? 0 : 3) | (fast_state ? 4 : 0); return true;
#ifdef RETRO_ENVIRONMENT_GET_SAVESTATE_CONTEXT
  case RETRO_ENVIRONMENT_GET_SAVESTATE_CONTEXT & ~RETRO_ENVIRONMENT_EXPERIMENTAL:
    if (!in_match) return false;
    *(int *)data = fast_state ? RETRO_SAVESTATE_CONTEXT_ROLLBACK_NETPLAY : RETRO_SAVESTATE_CONTEXT_NORMAL; return true;
#endif
  case RETRO_ENVIRONMENT_GET_LANGUAGE:
    *(unsigned *)data = RETRO_LANGUAGE_ENGLISH; return true;
  default:
    return false;
  }
}

static uint8_t *keep_to;       /* -p: the picture of this frame goes here, without gaps */
static size_t keep_size, keep_max;

static void RETRO_CALLCONV video_cb(const void *data, unsigned w, unsigned h, size_t pitch) {
  if (keep_to && data) {
    size_t line = w * (pixfmt == RETRO_PIXEL_FORMAT_XRGB8888 ? 4 : 2);
    keep_size = line * h <= keep_max ? line * h : 0;
    for (unsigned y = 0; keep_size && y < h; y++) memcpy(keep_to + y * line, (const uint8_t *)data + y * pitch, line);
  }
  if (!hashing || !data) return;
  for (unsigned y = 0; y < h; y++)
    hash_bytes(&hash_video, (const unsigned char *)data + y * pitch,
               w * (pixfmt == RETRO_PIXEL_FORMAT_XRGB8888 ? 4 : 2));
}
static void RETRO_CALLCONV audio_cb(int16_t l, int16_t r) {
  int16_t s[2] = { l, r };
  if (hashing) hash_bytes(&hash_audio, s, 4);
}
static size_t RETRO_CALLCONV audio_batch_cb(const int16_t *d, size_t frames) {
  if (hashing) hash_bytes(&hash_audio, d, frames * 4);
  return frames;
}
static void RETRO_CALLCONV input_poll_cb(void) {}

static int coins;   /* -c */

static int16_t arcade_buttons(long f) {
  static const unsigned char stick[4] = { RETRO_DEVICE_ID_JOYPAD_RIGHT, RETRO_DEVICE_ID_JOYPAD_LEFT,
                                          RETRO_DEVICE_ID_JOYPAD_UP, RETRO_DEVICE_ID_JOYPAD_DOWN };
  uint32_t n = (uint32_t)(f / 5) * 2654435761u;
  int16_t m = (1 << stick[n >> 30]) | ((n >> 20 & 3) == 0) << RETRO_DEVICE_ID_JOYPAD_B |
              ((n >> 16 & 3) == 0) << RETRO_DEVICE_ID_JOYPAD_A | ((n >> 12 & 7) == 0) << RETRO_DEVICE_ID_JOYPAD_Y;
  if (f % 300 < 6) m = 1 << RETRO_DEVICE_ID_JOYPAD_SELECT;
  else if (f % 300 >= 60 && f % 300 < 66) m = 1 << RETRO_DEVICE_ID_JOYPAD_START;
  return m;
}

/* the button pattern of runner.c: past the title screens, then move and act */
static int16_t buttons(long f) {
  int16_t m = 0;
  if (coins) return arcade_buttons(f);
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
static long seed; /* -j: both players press anything, other buttons 8 times a second, as in a match of two people */
static int16_t any_buttons(unsigned port, long f) {
  int16_t m = 0;
  for (unsigned id = 0; id < 16; id++) {
    uint32_t h = (uint32_t)(f / 8) * 16 + id;
    h = (h ^ (uint32_t)(seed + port * 18)) * 2654435761u;
    if (((h ^ (h >> 13)) >> 7) % 4 == 0) m |= 1 << id;
  }
  return m;
}
static int16_t RETRO_CALLCONV input_state_cb(unsigned port, unsigned device, unsigned index, unsigned id) {
  (void)index;
  if (port > (seed != 0) || device != RETRO_DEVICE_JOYPAD) return 0;
  int16_t m = seed ? any_buttons(port, cur_frame) : buttons(cur_frame);
  if (id == RETRO_DEVICE_ID_JOYPAD_MASK) return m;
  return (m >> id) & 1;
}

/* rollback -l FRAME: what a load does not put back. The variables of the core (its writable segments) as they were
 * when the state was taken, against the same after the frames of a wrong guess and the load. The heap is not seen. */
static long left_frame = -1;
static struct { unsigned char *at, *then; size_t size, offset; } segment[8];
static int segments;
static int find_segments(struct dl_phdr_info *info, size_t size, void *core) {
  (void)size;
  const char *name = strrchr(core, '/');
  if (!info->dlpi_name || !strstr(info->dlpi_name, name ? name : core)) return 0;
  for (int i = 0; i < info->dlpi_phnum && segments < 8; i++) {
    if (info->dlpi_phdr[i].p_type != PT_LOAD || !(info->dlpi_phdr[i].p_flags & PF_W)) continue;
    segment[segments].at = (unsigned char *)info->dlpi_addr + info->dlpi_phdr[i].p_vaddr;
    segment[segments].offset = info->dlpi_phdr[i].p_vaddr;
    segment[segments].size = info->dlpi_phdr[i].p_memsz;
    segment[segments].then = malloc(segment[segments].size);
    segments++;
  }
  return 1;
}
static void variables_then(const char *core) {
  if (!segments) dl_iterate_phdr(find_segments, (void *)core);
  if (!segments) fprintf(stderr, "the variables of the core were not found\n");
  for (int i = 0; i < segments; i++) memcpy(segment[i].then, segment[i].at, segment[i].size);
}
static void variables_left(void) {
  for (int i = 0; i < segments; i++)
    for (size_t j = 0; j < segment[i].size; j++)
      if (segment[i].at[j] != segment[i].then[j]) printf("LEFT %zx %02x %02x\n", segment[i].offset + j, segment[i].then[j], segment[i].at[j]);
}

/* both states of a frame to PREFIX.centre and PREFIX.member */
static void write_pair(const char *prefix, const unsigned char *centre, const unsigned char *member, size_t size) {
  const unsigned char *state[2] = {centre, member};
  char path[1024];
  for (int i = 0; i < 2; i++) {
    snprintf(path, sizeof path, "%s.%s", prefix, i ? "member" : "centre");
    FILE *f = fopen(path, "wb");
    if (!f || fwrite(state[i], 1, size, f) != size) perror(path);
    if (f) fclose(f);
  }
}

/* the byte ranges where two states differ, joined when 8 bytes or less apart; false: the same */
static int print_ranges(const unsigned char *map, size_t size) {
  int shown = 0;
  for (size_t i = 0; i < size; i++) {
    if (!map[i]) continue;
    size_t first = i, last = i;
    for (; i < size && i <= last + 8; i++) if (map[i]) last = i;
    if (shown++ < 24) printf("%s%zu-%zu", shown > 1 ? "," : "", first, last);
    i = last;
  }
  if (shown > 24) printf(",(%d more)", shown - 24);
  return shown;
}

#define SYM(name) do { *(void **)&p_##name = dlsym(h, #name); if (!p_##name) { fprintf(stderr, "missing %s\n", #name); return 1; } } while (0)

int main(int argc, char **argv) {
  int bench = argc >= 7 && !strcmp(argv[4], "bench");
  int trace = argc >= 6 && !strcmp(argv[4], "trace");
  int rollback = argc >= 8 && !strcmp(argv[4], "rollback");
  long back = 0;
  if (argc < 8 && !bench && !trace) {
    fprintf(stderr, "usage: staterun core.so rom sysdir save N K out.state | load in.state N K | bench N K | rollback N K B [-s STEP] [-v PREFIX]"
                    " | trace N [-l in.state] [-d F out.state]... [-q] [-s STEP] [-o k=v]...\n");
    return 2;
  }
  const char *core = argv[1], *rom = argv[2], *mode = argv[4], *state_path = NULL;
  long n, k;
  sysdir = argv[3];
  int saving = !strcmp(mode, "save");
  int first_opt = 8;
  const char *trace_load = NULL, *dump_path[4];
  long dump_frame[4];
  int ndump = 0, quiet = 0;
  const char *differ_path = NULL;
  long step = 1;
  if (trace) { n = atol(argv[5]); k = 0; first_opt = 6; }
  else if (bench) { n = atol(argv[5]); k = atol(argv[6]); first_opt = 7; if (k < 1) return 2; }
  else if (rollback) {
    n = atol(argv[5]); k = atol(argv[6]); back = atol(argv[7]); step = 10;
    if (k < 1 || back < 0 || back > 30) return 2;
  } else if (saving) { n = atol(argv[5]); k = atol(argv[6]); state_path = argv[7]; }
  else if (!strcmp(mode, "load")) { state_path = argv[5]; n = atol(argv[6]); k = atol(argv[7]); }
  else return 2;
  const char *end_path = NULL;
  int match = 0;
  long pad = -1;
  for (int i = first_opt; i < argc; i++) {
    if (!strcmp(argv[i], "-o") && i + 1 < argc) {
      char *kv = argv[++i], *eq = strchr(kv, '=');
      if (!eq) return 2;
      *eq = 0; set_opt(kv, eq + 1, 1);
    } else if (!strcmp(argv[i], "-e") && i + 1 < argc) end_path = argv[++i];
    else if (trace && !strcmp(argv[i], "-l") && i + 1 < argc) trace_load = argv[++i];
    else if (trace && !strcmp(argv[i], "-d") && i + 2 < argc && ndump < 4) {
      dump_frame[ndump] = atol(argv[++i]); dump_path[ndump++] = argv[++i];
    } else if (trace && !strcmp(argv[i], "-q")) quiet = 1;
    else if (rollback && !strcmp(argv[i], "-v") && i + 1 < argc) differ_path = argv[++i];
    else if (rollback && !strcmp(argv[i], "-r")) keep_sram = 1;
    else if (rollback && !strcmp(argv[i], "-l") && i + 1 < argc) left_frame = atol(argv[++i]);
    else if (!trace && !bench && !rollback && !strcmp(argv[i], "-m")) match = in_match = 1;
    else if (!trace && !bench && !strcmp(argv[i], "-c")) coins = 1;
    else if (!trace && !bench && !strcmp(argv[i], "-t") && i + 1 < argc) pad = atol(argv[++i]); /* a retro_set_controller_port_device for both players */
    else if (!trace && !bench && !strcmp(argv[i], "-j") && i + 1 < argc) { seed = atol(argv[++i]); if (!seed) return 2; }
    else if (rollback && !strcmp(argv[i], "-p")) keep_max = 512 * 256 * 2;
    else if ((trace || rollback) && !strcmp(argv[i], "-s") && i + 1 < argc) { step = atol(argv[++i]); if (step < 1) return 2; }
    else { fprintf(stderr, "unknown argument %s\n", argv[i]); return 2; }
  }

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
  void (*p_retro_get_system_info)(struct retro_system_info *);
  void (*p_retro_run)(void);
  size_t (*p_retro_serialize_size)(void);
  bool (*p_retro_serialize)(void *, size_t);
  bool (*p_retro_unserialize)(const void *, size_t);
  void (*p_retro_unload_game)(void);
  void (*p_retro_deinit)(void);
  SYM(retro_set_environment); SYM(retro_set_video_refresh); SYM(retro_set_audio_sample);
  SYM(retro_set_audio_sample_batch); SYM(retro_set_input_poll); SYM(retro_set_input_state);
  SYM(retro_init); SYM(retro_load_game); SYM(retro_get_system_info);
  SYM(retro_run); SYM(retro_serialize_size); SYM(retro_serialize); SYM(retro_unserialize);
  SYM(retro_unload_game); SYM(retro_deinit);
  void *(*p_retro_get_memory_data)(unsigned);
  size_t (*p_retro_get_memory_size)(unsigned);
  SYM(retro_get_memory_data); SYM(retro_get_memory_size);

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
  if (!si.need_fullpath) {
    FILE *f = fopen(rom, "rb");
    if (!f) { perror(rom); return 1; }
    fseek(f, 0, SEEK_END); long len = ftell(f); fseek(f, 0, SEEK_SET);
    void *romdata = malloc(len);
    if (fread(romdata, 1, len, f) != (size_t)len) return 1;
    fclose(f);
    gi.data = romdata; gi.size = len;
  }
  if (!p_retro_load_game(&gi)) { fprintf(stderr, "load failed\n"); return 1; }
  if (pad >= 0) {
    void (*p_retro_set_controller_port_device)(unsigned, unsigned);
    SYM(retro_set_controller_port_device);
    for (unsigned i = 0; i < 2; i++) p_retro_set_controller_port_device(i, pad);
  }

  size_t size = p_retro_serialize_size();
  unsigned char *st = calloc(1, size);
  if (trace) {
    /* "TRACE <frame> <hash of the system RAM after it, or of the whole state when the core does
       not give its RAM>" per frame, from the boot or from -l;
       -d F path (up to 4 times) writes the whole state after frame F (two builds that drift
       apart: the first frame whose line differs, then the states around it, byte by byte);
       -q skips the hash, to reach a far frame sooner;
       -s STEP hashes one frame in STEP, and adds the hashes of all the sound and of all the
       pictures so far */
    if (trace_load) {
      FILE *f = fopen(trace_load, "rb");
      if (!f) { perror(trace_load); return 1; }
      fseek(f, 0, SEEK_END); long len = ftell(f); fseek(f, 0, SEEK_SET);
      unsigned char *in = calloc(1, len > 0 ? (size_t)len : 1);
      if (len <= 0 || fread(in, 1, len, f) != (size_t)len) { fprintf(stderr, "%s: cannot read\n", trace_load); return 1; }
      fclose(f);
      if (!p_retro_unserialize(in, (size_t)len)) { fprintf(stderr, "unserialize failed\n"); return 1; }
      free(in);
    }
    const unsigned char *ram = p_retro_get_memory_data(RETRO_MEMORY_SYSTEM_RAM);
    size_t ram_size = p_retro_get_memory_size(RETRO_MEMORY_SYSTEM_RAM);
    hashing = step > 1;
    for (cur_frame = 0; cur_frame < n; cur_frame++) {
      p_retro_run();
      if (!quiet && (cur_frame + 1) % step == 0) {
        uint64_t hr;
        if (ram && ram_size) hr = hash_words(ram, ram_size);
        else {
          /* a core that does not give its RAM (parallel_n64): the whole state */
          if (!p_retro_serialize(st, size)) { fprintf(stderr, "serialize failed\n"); return 1; }
          hr = hash_words(st, size);
        }
        printf("TRACE %ld %016llx", cur_frame, (unsigned long long)hr);
        if (step > 1) printf(" %016llx %016llx", (unsigned long long)hash_audio, (unsigned long long)hash_video);
        printf("\n");
        fflush(stdout);
      }
      for (int d = 0; d < ndump; d++) {
        if (cur_frame != dump_frame[d]) continue;
        if (!p_retro_serialize(st, size)) { fprintf(stderr, "serialize failed\n"); return 1; }
        FILE *f = fopen(dump_path[d], "wb");
        if (!f || fwrite(st, 1, size, f) != size) { perror(dump_path[d]); return 1; }
        fclose(f);
      }
    }
    fflush(stdout);
    p_retro_unload_game();
    p_retro_deinit();
    return 0;
  }
  if (rollback) {
    long count = k / step, compared = 0, different = 0, first = -1;
    unsigned char **centre = calloc(count + 1, sizeof *centre), *map = calloc(1, size), *point = calloc(1, size);
#define STATE_OUT(to) do { memset(to, 0, size); fast_state = 1; bool ok_ = p_retro_serialize(to, size); fast_state = 0; \
    if (!ok_) { fprintf(stderr, "serialize failed\n"); return 1; } } while (0)
#define STATE_IN(from) do { fast_state = 1; bool ok_ = p_retro_unserialize(from, size); fast_state = 0; \
    if (!ok_) { fprintf(stderr, "unserialize failed\n"); return 1; } } while (0)
    size_t sram_len = p_retro_get_memory_size(RETRO_MEMORY_SAVE_RAM); /* before a frame PicoDrive says all of it */
    if (sram_len > sizeof sram_now) sram_len = sizeof sram_now;
    double again_us = 0;
    long again = 0;
    uint64_t *drawn = calloc(k + 1, sizeof *drawn);   /* the picture of each frame of the centre */
    const uint64_t hash_start = hash_video;
    uint8_t *pictures = keep_max ? malloc(keep_max * (k + 1)) : NULL, *picture = keep_max ? malloc(keep_max) : NULL;
    size_t *picture_size = calloc(k + 1, sizeof *picture_size), pixels = 0, most = 0, of = 0;
    if (keep_max && (!pictures || !picture)) { fprintf(stderr, "no memory for the pictures\n"); return 1; }
    long shown = 0, other = 0, other_first = -1, guessed = 0, wrong = 0;
    in_match = 1;
    for (cur_frame = 0; cur_frame < n; cur_frame++) p_retro_run();
    hashing = 1;
    centre[0] = malloc(size);
    STATE_OUT(centre[0]);
    /* the save RAM is not in the state: without this the second pass starts with what the game
       wrote in the first one, K frames ahead, which no match does */
    unsigned char *sram = p_retro_get_memory_data(RETRO_MEMORY_SAVE_RAM), *sram_then = NULL;
    size_t sram_size = p_retro_get_memory_size(RETRO_MEMORY_SAVE_RAM);
    if (sram && sram_size) { sram_then = malloc(sram_size); memcpy(sram_then, sram, sram_size); }
    for (long i = 1; i <= k; i++) {
      hash_video = hash_start;
      if (keep_max) keep_to = pictures + keep_max * i;
      p_retro_run(); cur_frame++;
      drawn[i] = hash_video;
      picture_size[i] = keep_size;
      keep_to = NULL;
      STATE_OUT(st);       /* netplay takes one after each frame */
      if (i % step) continue;
      centre[i / step] = malloc(size);
      memcpy(centre[i / step], st, size);
    }
    cur_frame = n;
    STATE_IN(centre[0]);
    if (sram_then) memcpy(sram, sram_then, sram_size);
    else if (sram) memset(sram, 0, p_retro_get_memory_size(RETRO_MEMORY_SAVE_RAM)); /* PicoDrive: size 0 while it is all 0 */
    for (long i = 1; i <= k; i++) {
      if (back && i % 7 == 0 && i + back <= k) {
        long now = cur_frame;
        STATE_OUT(point);
        if (i == left_frame) variables_then(core);
        if (keep_sram && sram) memcpy(sram_now, sram, sram_len);
        for (long b = 0; b < back; b++) {
          cur_frame = now + 60 + b;
          hash_video = hash_start;
          p_retro_run();
          guessed++; wrong += hash_video != drawn[i + b];
          STATE_OUT(st);
        }
        STATE_IN(point);
        if (i == left_frame) variables_left();
        if (keep_sram && sram) memcpy(sram, sram_now, sram_len);
        replaying = 1;
        for (long b = 0; b < back; b++) {
          double t0 = now_us();
          cur_frame = now + b; p_retro_run();
          again_us += now_us() - t0; again++;
          STATE_OUT(st);
          if ((i + b) % step == 0) {
            int d = 0;
            for (size_t j = 0; j < size; j++) if (st[j] != centre[(i + b) / step][j]) d = map[j] = 1;
            if (d && first < 0 && differ_path) write_pair(differ_path, centre[(i + b) / step], st, size);
            compared++; different += d;
            if (d && first < 0) first = i + b;
          }
        }
        replaying = 0;
        cur_frame = now + back;
        i += back - 1;
        continue;
      }
      hash_video = hash_start;
      keep_to = picture;
      p_retro_run(); cur_frame++;
      keep_to = NULL;
      shown++;
      if (hash_video != drawn[i]) {
        other++;
        if (other_first < 0) other_first = i;
        if (keep_max && keep_size == picture_size[i]) {
          const size_t bytes = pixfmt == RETRO_PIXEL_FORMAT_XRGB8888 ? 4 : 2;
          size_t here = 0;
          of = keep_size / bytes;
          for (size_t j = 0; j < keep_size; j += bytes)
            here += memcmp(picture + j, pictures + keep_max * i + j, bytes) != 0;
          if (i > 3) { pixels += here; if (here > most) most = here; } /* before, the centre had drawn the frames before the first */
        }
      }
      STATE_OUT(st);
      if (i % step) continue;
      int d = 0;
      for (size_t j = 0; j < size; j++) if (st[j] != centre[i / step][j]) d = map[j] = 1;
      if (d && first < 0 && differ_path) write_pair(differ_path, centre[i / step], st, size);
      compared++; different += d;
      if (d && first < 0) first = i;
    }
    printf("ROLLBACK size=%zu compared=%ld different=%ld first=%ld bytes=", size, compared, different, first);
    if (!print_ranges(map, size)) printf("none");
    printf("\n");
    printf("PICTURE shown=%ld different=%ld first=%ld guessed=%ld wrong=%ld\n", shown, other, other_first, guessed, wrong);
    if (keep_max) printf("PIXELS mean=%.0f most=%zu of=%zu\n", other ? (double)pixels / other : 0.0, most, of);
    if (again) printf("AGAIN frames=%ld mean=%.0f us\n", again, again_us / again);
    p_retro_unload_game();
    p_retro_deinit();
    return different != 0;
  }
  if (bench) {
    unsigned char *copy = calloc(1, size);
    double *t_run = calloc(k, sizeof *t_run), *t_ser = calloc(k, sizeof *t_ser);
    double *t_copy = calloc(k, sizeof *t_copy), *t_unser = calloc(k, sizeof *t_unser);
    for (cur_frame = 0; cur_frame < n; cur_frame++) p_retro_run();
    for (long i = 0; i < k; i++, cur_frame++) {
      double t0 = now_us();
      p_retro_run();
      double t1 = now_us();
      if (!p_retro_serialize(st, size)) { fprintf(stderr, "serialize failed\n"); return 1; }
      double t2 = now_us();
      memcpy(copy, st, size);
      double t3 = now_us();
      if (!p_retro_unserialize(copy, size)) { fprintf(stderr, "unserialize failed\n"); return 1; }
      double t4 = now_us();
      t_run[i] = t1 - t0; t_ser[i] = t2 - t1; t_copy[i] = t3 - t2; t_unser[i] = t4 - t3;
    }
    printf("BENCH size=%zu frames=%ld", size, k);
    print_stat("run", t_run, k);
    print_stat("serialize", t_ser, k);
    print_stat("copy", t_copy, k);
    print_stat("unserialize", t_unser, k);
    printf("\n");
    p_retro_unload_game();
    p_retro_deinit();
    return 0;
  }
  if (saving) {
    for (cur_frame = 0; cur_frame < n; cur_frame++) p_retro_run();
    fast_state = match;
    if (!p_retro_serialize(st, size)) { fprintf(stderr, "serialize failed\n"); return 1; }
    fast_state = 0;
    FILE *f = fopen(state_path, "wb");
    if (!f || fwrite(st, 1, size, f) != size) { perror(state_path); return 1; }
    fclose(f);
  } else {
    /* the whole file, at its own size, as RetroArch passes a state file: a core that also
       reads an older layout of another size gets it, and one that does not refuses it */
    FILE *f = fopen(state_path, "rb");
    if (!f) { perror(state_path); return 1; }
    fseek(f, 0, SEEK_END); long len = ftell(f); fseek(f, 0, SEEK_SET);
    unsigned char *in = calloc(1, len > 0 ? (size_t)len : 1);
    if (len <= 0 || fread(in, 1, len, f) != (size_t)len) { fprintf(stderr, "%s: cannot read\n", state_path); return 1; }
    fclose(f);
    fast_state = match;
    if (!p_retro_unserialize(in, (size_t)len)) {
      /* parallel_n64 starts its machine in the first frame and takes no state before it */
      p_retro_run();
      if (!p_retro_unserialize(in, (size_t)len)) {
        fprintf(stderr, "unserialize failed (%ld bytes, the core makes %zu)\n", len, size);
        return 1;
      }
    }
    fast_state = 0;
    free(in);
  }
  hashing = 1;
  for (cur_frame = n; cur_frame < n + k; cur_frame++) {
    p_retro_run();
    if (match) { fast_state = 1; p_retro_serialize(st, size); fast_state = 0; }  /* as netplay does after each frame */
  }
  hashing = 0;
  memset(st, 0, size);
  fast_state = match;
  if (!p_retro_serialize(st, size)) { fprintf(stderr, "serialize failed\n"); return 1; }
  fast_state = 0;
  uint64_t hash_end = 1469598103934665603ULL;
  hash_bytes(&hash_end, st, size);
  if (end_path) {
    FILE *f = fopen(end_path, "wb");
    if (!f || fwrite(st, 1, size, f) != size) { perror(end_path); return 1; }
    fclose(f);
  }
  printf("STATERUN video=%016llx audio=%016llx end=%016llx quirks=%llx\n",
         (unsigned long long)hash_video, (unsigned long long)hash_audio,
         (unsigned long long)hash_end, quirks);
  p_retro_unload_game();
  p_retro_deinit();
  return 0;
}
