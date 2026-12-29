/* framelog: runs a libretro core with a scripted input and logs a hash of every frame, for the
 * proof that an optimised build of a core is still the same emulator, and times it.
 *
 *   framelog <core.so> <rom> <frames> [options...]
 *
 * options:
 *   -I script         input script (see below); without it no button is pressed
 *   -R seed           random buttons instead (a new set every 4 to 35 frames)
 *   -l in.state       load this state before the first frame
 *   -w out.state      write the state after the last frame
 *   -l0 N             with -l, number of the first frame (so the script goes on from there)
 *   -h out.log        one line per frame: <frame> <video hash> <audio hash>, and every -k frames
 *                     the hash of the save state
 *   -k N              frames between two hashes of the save state (default 60, 0 = never)
 *   -T                time only: no hash of any frame (the number of new pictures is not counted)
 *   -s N:out.ppm      picture of frame N (repeatable)
 *   -o key=value      core option (the others have the default the core declares)
 *   -S folder         folder of the BIOS files (default: none). A core may write in it, and MAME
 *                     2003-Plus crashes when it cannot: give a copy, never the folder of the card
 *   -D folder         folder of the saves (default: none)
 *   -N parts          video, audio or video,audio: ask the core to skip them (what each part costs;
 *                     the core may ignore it, and the game may answer in another way)
 *   -V                the log of the core, on the error output
 *   -c out.csv        CPU time of every frame in microseconds
 *   -p out.txt        profile: the program counter every millisecond of CPU time, as offsets in
 *                     the core (addr2line and nm read them; - is outside of the core)
 *
 * The script has one line per rule, `#` starts a comment:
 *   <from> <to> <period> <on> <buttons>
 * from frame <from> to <to>, the buttons (names joined by +) are held in the first <on> frames of
 * each <period>. Rules add up.
 *
 * Prints one line "FRAMELOG key=value ...": the CPU time of retro_run alone (thread clock), its
 * percentiles, how many frames went over the 60 Hz budget, how many pictures differ from the one
 * before (what the player sees as the frame rate of the game) and the total hashes.
 * Build: gcc -O2 -Wall -o framelog framelog.c -I<core>/libretro-common/include -ldl
 */
#define _GNU_SOURCE
#include <dlfcn.h>
#include <signal.h>
#include <stdarg.h>
#include <stdint.h>
#include <stdio.h>
#include <stdlib.h>
#include <string.h>
#include <sys/time.h>
#include <time.h>
#include <ucontext.h>

#include "libretro.h"

#define MAXOPT 64
#define MAXRULE 256
#define MAXSHOT 64

static struct { const char *key, *val; } opts[MAXOPT];
static int nopt;

/* The defaults the core declares: without them some cores run with no sound or with wrong colors */
#define MAXDEFAULT 1024
static struct { char *key, *val; } defaults[MAXDEFAULT];
static int ndefault;

static void set_default(const char *key, const char *val, size_t n)
{
   int i;
   for (i = 0; i < ndefault && strcmp(defaults[i].key, key); i++) {}
   if (i == MAXDEFAULT) return;
   if (i == ndefault) defaults[ndefault++].key = strdup(key);
   else free(defaults[i].val);
   defaults[i].val = strndup(val, n);
}

static void set_variables(const struct retro_variable *v)
{
   for (; v && v->key; v++) {
      /* "Description; first|second|third": the first is the default */
      const char *s = v->value ? strchr(v->value, ';') : NULL;
      if (!s) continue;
      for (s++; *s == ' '; s++) {}
      set_default(v->key, s, strcspn(s, "|"));
   }
}

#define SET_DEFINITIONS(d) \
   for (; d && d->key; d++) { \
      const char *s = d->default_value ? d->default_value : d->values[0].value; \
      if (s) set_default(d->key, s, strlen(s)); \
   }

static void set_options(const struct retro_core_option_definition *d) { SET_DEFINITIONS(d) }

static void set_options_v2(const struct retro_core_options_v2 *o)
{
   const struct retro_core_option_v2_definition *d = o ? o->definitions : NULL;
   SET_DEFINITIONS(d)
}

static struct { long from, to, period, on; unsigned mask; } rules[MAXRULE];
static int nrule;
static struct { long at; const char *path; } shots[MAXSHOT];
static int nshot;
static uint32_t rnd;
static unsigned rnd_mask;
static long rnd_left;
static long frame;
static unsigned pad;
static int hashing = 1;
static uint64_t hv, ha, last_hv;
static long pictures;
static enum retro_pixel_format pixfmt = RETRO_PIXEL_FORMAT_0RGB1555;
static const char *shot_path;
/* FBNeo copies a fixed number of bytes from the system folder: the names have room after them */
static char system_dir[8192] = "/nonexistent", save_dir[8192] = "/nonexistent";

static uint64_t mix(uint64_t h, const void *data, size_t n)
{
   const unsigned char *p = data;
   uint64_t v;
   for (; n >= 8; n -= 8, p += 8) {
      memcpy(&v, p, 8);
      h = (h ^ v) * 0x9e3779b97f4a7c15ull;
      h ^= h >> 29;
   }
   for (; n; n--, p++)
      h = (h ^ *p) * 0x100000001b3ull;
   return h;
}

static const char *const names[16] = { "b", "y", "select", "start", "up", "down", "left", "right",
                                       "a", "x", "l", "r", "l2", "r2", "l3", "r3" };

static unsigned parse_buttons(char *s)
{
   unsigned m = 0;
   for (char *t = strtok(s, "+\n "); t; t = strtok(NULL, "+\n ")) {
      int i;
      for (i = 0; i < 16; i++)
         if (!strcmp(t, names[i])) { m |= 1u << i; break; }
      if (i == 16) { fprintf(stderr, "unknown button %s\n", t); exit(2); }
   }
   return m;
}

static void load_script(const char *path)
{
   char line[256], b[128];
   FILE *f = fopen(path, "r");
   if (!f) { perror(path); exit(2); }
   while (fgets(line, sizeof line, f)) {
      if (line[0] == '#' || line[0] == '\n') continue;
      if (nrule == MAXRULE || sscanf(line, "%ld %ld %ld %ld %127s", &rules[nrule].from,
          &rules[nrule].to, &rules[nrule].period, &rules[nrule].on, b) != 5) {
         fprintf(stderr, "bad rule: %s", line); exit(2);
      }
      rules[nrule++].mask = parse_buttons(b);
   }
   fclose(f);
}

static unsigned next_rnd(void) { rnd ^= rnd << 13; rnd ^= rnd >> 17; rnd ^= rnd << 5; return rnd; }

static unsigned buttons(void)
{
   unsigned m = 0;
   if (rnd) {
      if (rnd_left-- <= 0) {
         rnd_left = 4 + next_rnd() % 32;
         rnd_mask = next_rnd() & next_rnd() & 0xff3;     /* no select, start only at times */
         if (next_rnd() % 12 == 0) rnd_mask |= 1u << RETRO_DEVICE_ID_JOYPAD_START;
      }
      m = rnd_mask;
   }
   for (int i = 0; i < nrule; i++)
      if (frame >= rules[i].from && frame < rules[i].to &&
          (frame - rules[i].from) % rules[i].period < rules[i].on)
         m |= rules[i].mask;
   return m;
}

static int verbose;
static int av_enable = -1;                /* -1: the core is told that there is no such call */

static void RETRO_CALLCONV log_cb(enum retro_log_level l, const char *fmt, ...)
{
   va_list ap;
   (void)l;
   if (!verbose) return;
   va_start(ap, fmt);
   vfprintf(stderr, fmt, ap);
   va_end(ap);
}

static bool RETRO_CALLCONV env_cb(unsigned cmd, void *data)
{
   switch (cmd & ~RETRO_ENVIRONMENT_EXPERIMENTAL) {
   case RETRO_ENVIRONMENT_GET_SYSTEM_DIRECTORY: *(const char **)data = system_dir; return true;
   case RETRO_ENVIRONMENT_GET_SAVE_DIRECTORY: *(const char **)data = save_dir; return true;
   case RETRO_ENVIRONMENT_SET_PIXEL_FORMAT: pixfmt = *(const enum retro_pixel_format *)data; return true;
   case RETRO_ENVIRONMENT_GET_LOG_INTERFACE: ((struct retro_log_callback *)data)->log = log_cb; return true;
   case RETRO_ENVIRONMENT_GET_VARIABLE: {
      struct retro_variable *v = data;
      v->value = NULL;
      for (int i = 0; i < nopt; i++)
         if (!strcmp(opts[i].key, v->key)) { v->value = opts[i].val; return true; }
      for (int i = 0; i < ndefault; i++)
         if (!strcmp(defaults[i].key, v->key)) { v->value = defaults[i].val; return true; }
      return false;
   }
   case RETRO_ENVIRONMENT_GET_CORE_OPTIONS_VERSION: *(unsigned *)data = 2; return true;
   case RETRO_ENVIRONMENT_SET_VARIABLES: set_variables(data); return true;
   case RETRO_ENVIRONMENT_SET_CORE_OPTIONS: set_options(data); return true;
   case RETRO_ENVIRONMENT_SET_CORE_OPTIONS_INTL:
      set_options(((const struct retro_core_options_intl *)data)->us); return true;
   case RETRO_ENVIRONMENT_SET_CORE_OPTIONS_V2: set_options_v2(data); return true;
   case RETRO_ENVIRONMENT_SET_CORE_OPTIONS_V2_INTL:
      set_options_v2(((const struct retro_core_options_v2_intl *)data)->us); return true;
   case RETRO_ENVIRONMENT_GET_AUDIO_VIDEO_ENABLE & ~RETRO_ENVIRONMENT_EXPERIMENTAL:
      if (av_enable < 0) return false;
      *(int *)data = av_enable; return true;
   case RETRO_ENVIRONMENT_GET_VARIABLE_UPDATE: *(bool *)data = false; return true;
   case RETRO_ENVIRONMENT_GET_INPUT_BITMASKS: return true;
   default: return false;
   }
}

static void write_ppm(const char *path, const void *data, unsigned w, unsigned h, size_t pitch)
{
   FILE *f = fopen(path, "wb");
   if (!f) { perror(path); return; }
   fprintf(f, "P6\n%u %u\n255\n", w, h);
   for (unsigned y = 0; y < h; y++)
      for (unsigned x = 0; x < w; x++) {
         const unsigned char *row = (const unsigned char *)data + y * pitch;
         unsigned char c[3];
         if (pixfmt == RETRO_PIXEL_FORMAT_XRGB8888) {
            uint32_t p = ((const uint32_t *)row)[x];
            c[0] = p >> 16; c[1] = p >> 8; c[2] = p;
         } else if (pixfmt == RETRO_PIXEL_FORMAT_RGB565) {
            uint16_t p = ((const uint16_t *)row)[x];
            c[0] = (p >> 11) << 3; c[1] = ((p >> 5) & 63) << 2; c[2] = (p & 31) << 3;
         } else {
            uint16_t p = ((const uint16_t *)row)[x];
            c[0] = ((p >> 10) & 31) << 3; c[1] = ((p >> 5) & 31) << 3; c[2] = (p & 31) << 3;
         }
         fwrite(c, 1, 3, f);
      }
   fclose(f);
}

static void RETRO_CALLCONV video_cb(const void *data, unsigned w, unsigned h, size_t pitch)
{
   if (!data) return;                      /* a repeated frame: the picture stays */
   if (shot_path) { write_ppm(shot_path, data, w, h, pitch); shot_path = NULL; }
   if (!hashing) return;
   uint64_t v = mix(1469598103934665603ull, &w, sizeof w);
   v = mix(v, &h, sizeof h);
   for (unsigned y = 0; y < h; y++)
      v = mix(v, (const unsigned char *)data + y * pitch, w * (pixfmt == RETRO_PIXEL_FORMAT_XRGB8888 ? 4 : 2));
   hv = v;
}

static size_t RETRO_CALLCONV batch_cb(const int16_t *d, size_t n)
{
   if (hashing) ha = mix(ha, d, n * 4);
   return n;
}
static void RETRO_CALLCONV sample_cb(int16_t l, int16_t r) { int16_t s[2] = { l, r }; batch_cb(s, 1); }
static void RETRO_CALLCONV poll_cb(void) {}
static int16_t RETRO_CALLCONV state_cb(unsigned port, unsigned dev, unsigned idx, unsigned id)
{
   (void)idx;
   if (port || (dev & 0xff) != RETRO_DEVICE_JOYPAD) return 0;
   return id == RETRO_DEVICE_ID_JOYPAD_MASK ? (int16_t)pad : (int16_t)((pad >> id) & 1);
}

static void *read_file(const char *path, size_t *n)
{
   FILE *f = fopen(path, "rb");
   if (!f) { perror(path); exit(2); }
   fseek(f, 0, SEEK_END); *n = (size_t)ftell(f); fseek(f, 0, SEEK_SET);
   void *p = malloc(*n + 1);
   if (fread(p, 1, *n, f) != *n) exit(2);
   fclose(f);
   return p;
}

static double now(void)
{
   struct timespec t;
   clock_gettime(CLOCK_THREAD_CPUTIME_ID, &t);
   return (double)t.tv_sec * 1e6 + (double)t.tv_nsec / 1e3;
}

/* The state of a core may grow while the game runs (Stella): the size is asked for again every time */
static void *room(void *state, size_t *size, size_t wanted)
{
   if (wanted != *size) {
      state = realloc(state, wanted);
      *size = wanted;
   }
   memset(state, 0, wanted);
   return state;
}

static int by_value(const void *a, const void *b)
{
   float x = *(const float *)a, y = *(const float *)b;
   return x < y ? -1 : x > y;
}

static uintptr_t *samples;
static volatile size_t nsample;
#define MAXSAMPLE (1u << 20)

static void on_prof(int sig, siginfo_t *si, void *uc)
{
   const mcontext_t *m = &((const ucontext_t *)uc)->uc_mcontext;
   (void)sig; (void)si;
   if (nsample == MAXSAMPLE) return;
#if defined(__aarch64__)
   samples[nsample] = m->pc;
#elif defined(__arm__)
   samples[nsample] = m->arm_pc;
#else
   samples[nsample] = (uintptr_t)m->gregs[REG_RIP];
#endif
   nsample = nsample + 1;
}

static void write_profile(const char *path, void *symbol)
{
   Dl_info base, at;
   FILE *f = fopen(path, "w");
   if (!f || !dladdr(symbol, &base)) { perror(path); return; }
   for (size_t i = 0; i < nsample; i++)
      if (dladdr((void *)samples[i], &at) && at.dli_fbase == base.dli_fbase)
         fprintf(f, "%lx\n", (unsigned long)(samples[i] - (uintptr_t)base.dli_fbase));
      else
         fputs("-\n", f);
   fclose(f);
}

#define SYM(ret, name, args) ret (*p_##name) args = (ret (*) args) dlsym(so, #name); \
   if (!p_##name) { fprintf(stderr, "missing %s\n", #name); return 2; }

int main(int argc, char **argv)
{
   const char *in = NULL, *out = NULL, *log_path = NULL, *csv = NULL, *prof = NULL;
   long first = 0, every = 60;
   if (argc < 4) { fprintf(stderr, "usage: framelog core.so rom frames [options]\n"); return 2; }
   long frames = atol(argv[3]);
   for (int i = 4; i < argc; i++) {
      if (!strcmp(argv[i], "-T")) { hashing = 0; continue; }
      if (!strcmp(argv[i], "-V")) { verbose = 1; continue; }
      if (i + 1 >= argc) { fprintf(stderr, "no value for %s\n", argv[i]); return 2; }
      char *v = argv[i + 1];
      if (!strcmp(argv[i], "-I")) load_script(v);
      else if (!strcmp(argv[i], "-R")) rnd = (uint32_t)atol(v);
      else if (!strcmp(argv[i], "-l")) in = v;
      else if (!strcmp(argv[i], "-l0")) first = atol(v);
      else if (!strcmp(argv[i], "-w")) out = v;
      else if (!strcmp(argv[i], "-h")) log_path = v;
      else if (!strcmp(argv[i], "-k")) every = atol(v);
      else if (!strcmp(argv[i], "-c")) csv = v;
      else if (!strcmp(argv[i], "-p")) prof = v;
      else if (!strcmp(argv[i], "-S")) snprintf(system_dir, sizeof system_dir, "%s", v);
      else if (!strcmp(argv[i], "-N"))   /* 1 video, 2 audio, 8 no audio at all */
         av_enable = (strstr(v, "video") ? 0 : 1) | (strstr(v, "audio") ? 8 : 2);
      else if (!strcmp(argv[i], "-D")) snprintf(save_dir, sizeof save_dir, "%s", v);
      else if (!strcmp(argv[i], "-o") && nopt < MAXOPT && strchr(v, '=')) {
         opts[nopt].key = v; *strchr(v, '=') = 0; opts[nopt].val = v + strlen(v) + 1; nopt++;
      } else if (!strcmp(argv[i], "-s") && nshot < MAXSHOT && strchr(v, ':')) {
         shots[nshot].at = atol(v); shots[nshot++].path = strchr(v, ':') + 1;
      } else { fprintf(stderr, "bad option %s\n", argv[i]); return 2; }
      i++;
   }
   void *so = dlopen(argv[1], RTLD_NOW | RTLD_LOCAL);
   if (!so) { fprintf(stderr, "%s\n", dlerror()); return 2; }
   SYM(void, retro_set_environment, (retro_environment_t));
   SYM(void, retro_set_video_refresh, (retro_video_refresh_t));
   SYM(void, retro_set_audio_sample, (retro_audio_sample_t));
   SYM(void, retro_set_audio_sample_batch, (retro_audio_sample_batch_t));
   SYM(void, retro_set_input_poll, (retro_input_poll_t));
   SYM(void, retro_set_input_state, (retro_input_state_t));
   SYM(void, retro_init, (void));
   SYM(bool, retro_load_game, (const struct retro_game_info *));
   SYM(void, retro_get_system_av_info, (struct retro_system_av_info *));
   SYM(void, retro_run, (void));
   SYM(size_t, retro_serialize_size, (void));
   SYM(bool, retro_serialize, (void *, size_t));
   SYM(bool, retro_unserialize, (const void *, size_t));
   SYM(void, retro_unload_game, (void));
   SYM(void, retro_deinit, (void));
   p_retro_set_environment(env_cb);
   p_retro_set_video_refresh(video_cb);
   p_retro_set_audio_sample(sample_cb);
   p_retro_set_audio_sample_batch(batch_cb);
   p_retro_set_input_poll(poll_cb);
   p_retro_set_input_state(state_cb);
   p_retro_init();

   struct retro_game_info gi = { .path = argv[2] }; /* some cores open the file by its name */
   size_t n;
   void *rom = read_file(argv[2], &n);
   gi.data = rom; gi.size = n;
   if (!p_retro_load_game(&gi)) { fprintf(stderr, "load failed\n"); return 1; }
   struct retro_system_av_info av;
   p_retro_get_system_av_info(&av);
   if (in) {
      void *st = read_file(in, &n);
      if (!p_retro_unserialize(st, n)) { fprintf(stderr, "unserialize failed\n"); return 1; }
      free(st);
   }
   size_t size = p_retro_serialize_size();
   void *state = calloc(1, size);
   FILE *lf = log_path ? fopen(log_path, "w") : NULL;
   float *us = malloc(sizeof(float) * (size_t)(frames + 1));
   uint64_t tv = 0, ta = 0, ts = 0;
   double total = 0, budget = 1e6 / av.timing.fps;
   long over = 0;

   if (prof) {
      struct sigaction sa = { .sa_sigaction = on_prof, .sa_flags = SA_SIGINFO | SA_RESTART };
      struct itimerval it = { { 0, 1000 }, { 0, 1000 } };
      samples = malloc(sizeof *samples * MAXSAMPLE);
      sigaction(SIGPROF, &sa, NULL);
      setitimer(ITIMER_PROF, &it, NULL);
   }
   for (long i = 0; i < frames; i++) {
      frame = first + i;
      pad = buttons();
      for (int s = 0; s < nshot; s++)
         if (shots[s].at == frame) shot_path = shots[s].path;
      ha = 0;
      double t0 = now();
      p_retro_run();
      /* the hashes are made in the callbacks, inside the measured time: time with -T */
      double dt = now() - t0;
      us[i] = (float)dt;
      total += dt;
      over += dt > budget;
      if (!hashing) continue;
      pictures += hv != last_hv;
      last_hv = hv;
      tv = mix(tv, &hv, 8);
      ta = mix(ta, &ha, 8);
      if (lf) fprintf(lf, "%ld %016llx %016llx", frame, (unsigned long long)hv, (unsigned long long)ha);
      if (every && frame % every == every - 1) {
         state = room(state, &size, p_retro_serialize_size());
         if (!p_retro_serialize(state, size)) { fprintf(stderr, "serialize failed\n"); return 1; }
         uint64_t h = mix(0, state, size);
         ts = mix(ts, &h, 8);
         if (lf) fprintf(lf, " %016llx", (unsigned long long)h);
      }
      if (lf) fputc('\n', lf);
   }
   if (prof) {
      struct itimerval it = { { 0, 0 }, { 0, 0 } };
      setitimer(ITIMER_PROF, &it, NULL);
      write_profile(prof, (void *)p_retro_run);
   }
   if (lf) fclose(lf);
   if (out) {
      state = room(state, &size, p_retro_serialize_size());
      if (!p_retro_serialize(state, size)) { fprintf(stderr, "serialize failed\n"); return 1; }
      FILE *f = fopen(out, "wb");
      if (!f || fwrite(state, 1, size, f) != size) { perror(out); return 1; }
      fclose(f);
   }
   if (csv) {
      FILE *f = fopen(csv, "w");
      if (f) { for (long i = 0; i < frames; i++) fprintf(f, "%.1f\n", us[i]); fclose(f); }
   }
   qsort(us, (size_t)frames, sizeof *us, by_value);
   printf("FRAMELOG frames=%ld ms=%.3f p50=%.3f p95=%.3f p99=%.3f max=%.3f over=%.1f%% speed=%.1f%% ",
          frames, total / frames / 1e3, us[frames / 2] / 1e3, us[frames * 95 / 100] / 1e3,
          us[frames * 99 / 100] / 1e3, us[frames - 1] / 1e3, 100.0 * over / frames,
          100.0 * budget * frames / total);
   if (hashing)
      printf("pictures=%.1f/s video=%016llx audio=%016llx state=%016llx",
             pictures * av.timing.fps / frames, (unsigned long long)tv, (unsigned long long)ta,
             (unsigned long long)ts);
   printf(" size=%zu\n", size);
   p_retro_unload_game();
   p_retro_deinit();
   return 0;
}
