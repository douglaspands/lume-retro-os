/* Lume: a sound output for netplay_pace.py, with no sound: it takes the samples at the rate of
 * RA_TEST_AUDIO_HZ by the clock of the PC, whatever rate was asked, as the crystal of a console
 * does. Included by audio_driver.c (netplay_build.sh). Says once a second how long it had none. */
#include <time.h>

typedef struct
{
   double rate, fill, last, silence, said;   /* samples a second, samples, seconds */
   bool nonblock;
} paced_t;
#define PACED_SAMPLES 3072.0                 /* 64 ms at 48 kHz */

static double paced_now(void)
{
   struct timespec t;
   clock_gettime(CLOCK_MONOTONIC, &t);
   return t.tv_sec + t.tv_nsec * 1e-9;
}

static void paced_play(paced_t *p)
{
   double now = paced_now();
   p->fill   -= (now - p->last) * p->rate;
   p->last    = now;
   if (p->fill < 0.0)
   {
      p->silence -= p->fill / p->rate;
      p->fill     = 0.0;
   }
   if (now - p->said >= 1.0)
   {
      RARCH_LOG("[Audio] paced: %.1f ms of silence\n", p->silence * 1000.0);
      p->silence = 0.0;
      p->said    = now;
   }
}

static void *paced_init(const char *device, unsigned rate, unsigned latency,
      unsigned block_frames, unsigned *new_rate)
{
   paced_t *p      = (paced_t*)calloc(1, sizeof(*p));
   const char *env = getenv("RA_TEST_AUDIO_HZ");
   p->rate         = env ? atof(env) : rate;
   p->last         = p->said = paced_now();
   return p;
}

static ssize_t paced_write(void *data, const void *s, size_t len)
{
   paced_t *p     = (paced_t*)data;
   double samples = len / 4;
   paced_play(p);
   while (p->fill + samples > PACED_SAMPLES)
   {
      if (p->nonblock)
         return len;
      usleep(500);
      paced_play(p);
   }
   p->fill += samples;
   return len;
}

static bool paced_yes(void *data) { return true; }
static bool paced_start(void *data, bool is_shutdown) { return true; }
static void paced_nonblock(void *data, bool on) { ((paced_t*)data)->nonblock = on; }
static void paced_free(void *data) { free(data); }
static bool paced_float(void *data) { return false; }
static size_t paced_avail(void *data)
{
   paced_play((paced_t*)data);
   return (size_t)(PACED_SAMPLES - ((paced_t*)data)->fill) * 4;
}
static size_t paced_size(void *data) { return (size_t)PACED_SAMPLES * 4; }

static audio_driver_t audio_paced = {
   paced_init, paced_write, paced_yes, paced_start, paced_yes, paced_nonblock, paced_free,
   paced_float, "paced", NULL, NULL, paced_avail, paced_size
};
