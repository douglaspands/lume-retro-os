/* The Game Link cable of Gambatte between two consoles, on this PC: link_test CORE.so [FRAMES] [PHASE_MS] [CORE2.so] [MODE]
 *
 * Two processes run the core with a small cartridge made here: one side sends a byte in every
 * frame and waits for the answer, the other waits for it with its own byte ready. Each keeps the
 * time of a screen of its own (59.73 Hz, the second one PHASE_MS after the first), as two consoles
 * do: it runs a frame, then sleeps until the next picture. A side that is late loses a picture.
 * CORE2 is another build for the side that answers.
 *
 * Prints for each side the frames a second, the pictures lost and the longest frame. Exit code 1
 * if a byte did not arrive, in order, in both directions, or if a frame of the side that sends
 * took more than 4 ms in the mean: it waits for the other screen again.
 *
 * MODE, instead of that check:
 *   bits:SEED  another cartridge looks at SB all through each transfer. The serial port is a shift
 *              register (Pan Docs, Serial Data Transfer): after k clocks SB is its own byte moved
 *              left k times with the first k bits of the other one behind. Every look has to be
 *              one of those values, k never goes back or over one, and ends in 8. 30 transfers from
 *              the byte SEED on, the two sides with opposite bytes.
 *   trouble    the cable goes and comes back, the game stops for a while (menu, sleep), a state is
 *              loaded, the console is reset, and one side closes before the other. It has to end;
 *              for a build with the thread sanitizer.
 *   alone      no cable: the core must not start a thread.
 */
#include <dirent.h>
#include <dlfcn.h>
#include <stdarg.h>
#include <stdbool.h>
#include <stdint.h>
#include <stdio.h>
#include <stdlib.h>
#include <string.h>
#include <sys/wait.h>
#include <time.h>
#include <unistd.h>
#include <libretro.h>

#define PERIOD (1.0 / 59.7275)
#define JOIN 90 /* frames for the connection before the master starts to send */

static bool master;
static long frame;
static uint8_t rom[32768];
static enum { BYTES, BITS, TROUBLE, ALONE } mode;
static bool cable = true, cable_changed;

static const uint8_t program[] = {
    0xF3, 0x31, 0xFE, 0xFF,             /* di ; ld sp,FFFE */
    0x3E, 0x10, 0xE0, 0x00,             /* the A button: wait for Start or A to choose the role */
    0xF0, 0x00, 0xF0, 0x00, 0xE6, 0x09, /* A (bit 0) or Start (bit 3) */
    0xFE, 0x09, 0x28, 0xF6,             /* none: read again */
    0xE6, 0x01, 0x4F,                   /* c = 0 for the master (A held) */
    0x21, 0x00, 0xC0, 0x06, 0x00,       /* hl = C000, b = 0 */
    0x79, 0xB7, 0x28, 0x13,             /* master: over the slave loop */
    /* slave: its byte, wait, keep the one that came */
    0x78, 0xE0, 0x01, 0x3E, 0x80, 0xE0, 0x02, 0xF0, 0x02, 0xCB, 0x7F, 0x20, 0xFA, 0xF0, 0x01, 0x22, 0x04, 0x18, 0xED,
    /* master: at line 144, send, wait, keep the answer, wait for another line */
    0xF0, 0x44, 0xFE, 0x90, 0x20, 0xFA, 0x78, 0xE0, 0x01, 0x3E, 0x81, 0xE0, 0x02, 0xF0, 0x02, 0xCB, 0x7F, 0x20, 0xFA,
    0xF0, 0x01, 0x22, 0x04, 0xF0, 0x44, 0xFE, 0x90, 0x28, 0xFA, 0x18, 0xE1,
};

/* As above, but each side keeps SB at every look, in a page of its own for each transfer (the last
 * 256 looks), and in DFxx, xx the number of the transfer, where the page ends. */
static const uint8_t bits_program[] = {
    0xF3, 0x31, 0xFE, 0xFF, 0x3E, 0x10, 0xE0, 0x00, 0xF0, 0x00, 0xF0, 0x00, 0xE6, 0x09, 0xFE, 0x09, 0x28, 0xF6,
    0xE6, 0x01, 0x4F, 0x21, 0x00, 0xC0, 0x06, 0x00 /* the seed */,
    /* next: page DF ends it */
    0x7C, 0xFE, 0xDF, 0x28, 0xFE,       /* ld a,h ; cp DF ; jr z,here */
    0x79, 0xB7, 0x28, 0x09,             /* the master goes on below */
    0x78, 0xE0, 0x01, 0x3E, 0x80, 0xE0, 0x02, 0x18, 0x0E, /* slave: SB = b, armed ; jr look */
    0xF0, 0x44, 0xFE, 0x90, 0x20, 0xFA, 0x78, 0x2F, 0xE0, 0x01, 0x3E, 0x81, 0xE0, 0x02, /* master: line 144, SB = ~b */
    /* look: */
    0xF0, 0x01, 0x77, 0x2C, 0xF0, 0x02, 0xCB, 0x7F, 0x20, 0xF6, /* SB to (hl), inc l, until SC says done */
    0xF0, 0x01, 0x77, 0x2C,             /* the whole byte */
    0x7D, 0x16, 0xDF, 0x5C, 0x12,       /* (DF00 + h) = l */
    0x04, 0x24, 0x2E, 0x00,             /* inc b ; inc h ; l = 0 */
    0xF0, 0x44, 0xFE, 0x90, 0x28, 0xFA, /* another line */
    0x18, 0xC1,                         /* next */
};

static double now(void) {
  struct timespec t;
  clock_gettime(CLOCK_MONOTONIC, &t);
  return t.tv_sec + t.tv_nsec / 1e9;
}

static void until(double t) {
  double left = t - now();
  if (left > 0) nanosleep(&(struct timespec){(time_t)left, (long)((left - (time_t)left) * 1e9)}, NULL);
}

static void log_cb(enum retro_log_level level, const char *fmt, ...) { (void)level; (void)fmt; }

static bool environment(unsigned cmd, void *data) {
  switch (cmd) {
  case RETRO_ENVIRONMENT_GET_LOG_INTERFACE: ((struct retro_log_callback *)data)->log = log_cb; return true;
  case RETRO_ENVIRONMENT_SET_PIXEL_FORMAT: return true;
  case RETRO_ENVIRONMENT_GET_CAN_DUPE: *(bool *)data = true; return true;
  case RETRO_ENVIRONMENT_GET_VARIABLE: {
    static const char *digits[] = {"1", "2", "7", "0", "0", "0", "0", "0", "0", "0", "0", "1"};
    struct retro_variable *v = data;
    v->value = NULL;
    if (!cable) return false;
    if (!strcmp(v->key, "gambatte_gb_link_mode")) v->value = master ? "Network Server" : "Network Client";
    else if (!strcmp(v->key, "gambatte_gb_link_network_port")) v->value = "56400";
    else if (!strncmp(v->key, "gambatte_gb_link_network_server_ip_", 35)) v->value = digits[atoi(v->key + 35) - 1];
    return v->value != NULL;
  }
  case RETRO_ENVIRONMENT_GET_VARIABLE_UPDATE:
    *(bool *)data = cable_changed;
    cable_changed = false;
    return true;
  default: return false;
  }
}

static void video(const void *d, unsigned w, unsigned h, size_t p) { (void)d; (void)w; (void)h; (void)p; }
static void audio(int16_t l, int16_t r) { (void)l; (void)r; }
static size_t audio_batch(const int16_t *d, size_t n) { (void)d; return n; }
static void input_poll(void) {}
static int16_t input_state(unsigned port, unsigned device, unsigned index, unsigned id) {
  (void)device; (void)index;
  if (port || frame < (master ? JOIN : 5)) return 0;
  if (id == RETRO_DEVICE_ID_JOYPAD_MASK) return 1 << (master ? RETRO_DEVICE_ID_JOYPAD_A : RETRO_DEVICE_ID_JOYPAD_START);
  return id == (master ? RETRO_DEVICE_ID_JOYPAD_A : RETRO_DEVICE_ID_JOYPAD_START);
}

#define SYM(name) __typeof__(name) *p_##name = (__typeof__(name) *)dlsym(so, #name)

static int side(const char *core, long frames, double start, uint8_t *got) {
  void *so = dlopen(core, RTLD_NOW | RTLD_LOCAL);
  if (!so) { fprintf(stderr, "%s\n", dlerror()); return 2; }
  SYM(retro_set_environment); SYM(retro_set_video_refresh); SYM(retro_set_audio_sample);
  SYM(retro_set_audio_sample_batch); SYM(retro_set_input_poll); SYM(retro_set_input_state);
  SYM(retro_init); SYM(retro_load_game); SYM(retro_run); SYM(retro_get_memory_data);
  SYM(retro_unload_game); SYM(retro_deinit);
  SYM(retro_serialize_size); SYM(retro_serialize); SYM(retro_unserialize); SYM(retro_reset);
  p_retro_set_environment(environment);
  p_retro_set_video_refresh(video);
  p_retro_set_audio_sample(audio);
  p_retro_set_audio_sample_batch(audio_batch);
  p_retro_set_input_poll(input_poll);
  p_retro_set_input_state(input_state);
  p_retro_init();
  struct retro_game_info game = {"link.gb", rom, sizeof rom, NULL};
  if (!p_retro_load_game(&game)) { fprintf(stderr, "load failed\n"); return 2; }
  size_t state_size = p_retro_serialize_size();
  void *state = malloc(state_size);
  double next = start, longest = 0, spent = 0, began = 0;
  long lost = 0;
  for (frame = 0; frame < frames; frame++) {
    until(next);
    double t = now();
    if (frame == JOIN) { began = t; lost = 0; longest = spent = 0; }
    if (mode == TROUBLE) {
      long at = frame - JOIN - (master ? 0 : 40);
      if (at == 60 || at == 120) { cable = at == 120; cable_changed = true; }
      if (at == 240) { usleep(700000); next = now(); }
      if (at == 300) p_retro_serialize(state, state_size);
      if (at == 330) p_retro_unserialize(state, state_size);
      if (at == 400) p_retro_reset();
    }
    p_retro_run();
    double took = now() - t;
    spent += took;
    if (took > longest) longest = took;
    next += PERIOD;
    while (next < now()) { next += PERIOD; lost++; } /* the picture went by without it */
  }
  double fps = (frames - JOIN) / (now() - began);
  memcpy(got, p_retro_get_memory_data(RETRO_MEMORY_SYSTEM_RAM), 8192);
  printf("%s: %.1f fps, %ld pictures lost, frame mean %.2f ms, longest %.1f ms\n", master ? "sends  " : "answers", fps, lost,
         1000 * spent / (frames - JOIN), 1000 * longest);
  fflush(stdout);
  bool waited = mode == BYTES && master && spent / (frames - JOIN) > 0.004;
  /* both stay until the other has done its frames */
  double end = now() + 1.0;
  if (mode == TROUBLE && master) end = 0; /* closes first */
  while (now() < end) { p_retro_run(); usleep(10000); }
  p_retro_unload_game();
  p_retro_deinit();
  free(state);
  if (mode == ALONE) {
    int threads = 0;
    DIR *d = opendir("/proc/self/task");
    for (struct dirent *e; d && (e = readdir(d));) threads += e->d_name[0] != '.';
    if (d) closedir(d);
    printf("threads: %d\n", threads);
    return threads != 1;
  }
  dlclose(so);
  return waited;
}

/* one page of a side: `own` went out, `other` came in */
static bool shifts(const uint8_t *page, uint8_t end, uint8_t own, uint8_t other) {
  int k = 0;
  bool got_one = false;
  /* the page is a ring: from its oldest look on (before the first turn it has old memory) */
  int first = 0;
  for (int i = 0; i < 256; i++) if (page[(uint8_t)(end - 1 - i)] == own) { first = i; break; }
  for (int i = first; i >= 0; i--) {
    uint8_t v = page[(uint8_t)(end - 1 - i)];
    int now_k = k;
    while (now_k <= 8 && v != (uint8_t)(own << now_k | other >> (8 - now_k))) now_k++;
    if (now_k > 8 || now_k > k + 1) return false;
    k = now_k;
    got_one = true;
  }
  return got_one && k == 8;
}

static int check_bits(uint8_t got[2][8192], int seed) {
  int wrong = 0, count = 0;
  for (int t = 0; t < 30; t++) {
    uint8_t b = (uint8_t)(seed + t), h = (uint8_t)(0xC0 + t);
    for (int i = 0; i < 2; i++) {
      uint8_t own = i ? b : (uint8_t)~b;
      count++;
      if (!shifts(got[i] + 256 * t, got[i][0x1F00 + h], own, (uint8_t)~own)) wrong++;
    }
  }
  printf("%s: %d of %d transfers do not shift as the hardware (bytes %02x on)\n", wrong ? "FAIL" : "PASS", wrong, count, seed);
  return wrong != 0;
}

int main(int argc, char **argv) {
  if (argc < 2) { fprintf(stderr, "usage: link_test CORE.so [FRAMES] [PHASE_MS] [CORE2.so] [bits:SEED|trouble|alone]\n"); return 2; }
  const char *what = argc > 5 ? argv[5] : "";
  int seed = 0;
  if (!strncmp(what, "bits:", 5)) { mode = BITS; seed = atoi(what + 5) & 0xFF; }
  else if (!strcmp(what, "trouble")) mode = TROUBLE;
  else if (!strcmp(what, "alone")) { mode = ALONE; cable = false; }
  else if (*what) return 2;
  long frames = argc > 2 ? atol(argv[2]) : 1200;
  double phase = argc > 3 ? atof(argv[3]) / 1000 : 0.008;
  if (frames <= JOIN || frames > 8000) return 2;
  memcpy(rom + 0x100, (uint8_t[]){0x00, 0xC3, 0x50, 0x01}, 4);
  memcpy(rom + 0x150, program, sizeof program);
  if (mode == BITS) { memcpy(rom + 0x150, bits_program, sizeof bits_program); rom[0x150 + 25] = (uint8_t)seed; }
  for (int i = 0x134; i < 0x14D; i++) rom[0x14D] = rom[0x14D] - rom[i] - 1;
  int out[2][2];
  double start = now() + 0.2;
  for (int i = 0; i < 2; i++) {
    if (pipe(out[i])) return 2;
    if (fork() == 0) {
      static uint8_t got[8192];
      master = i == 0;
      int rc = side(i && argc > 4 ? argv[4] : argv[1], frames, start + i * phase, got);
      if (write(out[i][1], got, sizeof got) != sizeof got) rc = 2;
      _exit(rc);
    }
    close(out[i][1]);
  }
  static uint8_t got[2][8192];
  for (int i = 0; i < 2; i++)
    for (size_t at = 0; at < sizeof got[i];) {
      ssize_t n = read(out[i][0], got[i] + at, sizeof got[i] - at);
      if (n <= 0) break;
      at += n;
    }
  int bad = 0, status;
  while (wait(&status) > 0) bad |= status;
  if (mode == BITS) return check_bits(got, seed) | bad;
  if (mode != BYTES) { printf("%s\n", bad ? "FAIL" : "PASS"); return bad != 0; }
  long sent = 0, wrong = 0;
  while (sent < 8192 && got[0][sent] == (uint8_t)sent && got[1][sent] == (uint8_t)sent && sent < frames - JOIN - 10) sent++;
  for (long i = 0; i < (frames - JOIN) * 3 / 4 && i < 8192; i++) wrong += got[0][i] != (uint8_t)i || got[1][i] != (uint8_t)i;
  printf("%s: %ld transfers right in a row, %ld wrong in the first three quarters\n", wrong || bad ? "FAIL" : "PASS", sent, wrong);
  return wrong || bad ? 1 : 0;
}
