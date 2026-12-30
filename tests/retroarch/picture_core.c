/* Lume: a core that sends a fixed list of new and repeated pictures (no picture: NULL), with the
 * things that touch the textures in the middle. See no_screen_ctx.c and run.py.
 *
 *   RA_TEST_CASE=list  600 frames; every picture waits for the one before, so nothing is dropped
 *   RA_TEST_CASE=drop  the video thread is kept busy on purpose and pictures are dropped
 *   RA_TEST_CASE=player  the keys of run.py: save and load a state, rewind, fast forward, pause and
 *                      the step by one frame; the core only sends its list
 *   RA_TEST_16BIT=1    RGB565 instead of XRGB8888
 *   RA_TEST_FILTERS    folder of the filters
 */
#define _GNU_SOURCE
#include <dlfcn.h>
#include <stdbool.h>
#include <stdint.h>
#include <stdio.h>
#include <stdlib.h>
#include <string.h>
#include <time.h>
#include <unistd.h>
#include <libretro.h>

#define FRAMES 600
#define MAX_W 512
#define MAX_H 448

static retro_environment_t env;
static retro_video_refresh_t video;
static retro_input_poll_t poll_input;
static retro_audio_sample_batch_t audio;

static unsigned (*swaps)(void);
static bool (*wait_for)(unsigned), (*idle)(void), (*is_held)(void), (*filter)(const char*);
static void (*hold)(bool), (*next)(const char*, unsigned, unsigned), (*smooth)(bool), (*rotate)(unsigned),
       (*kept)(void), (*end)(void), (*message)(const char*);

static uint32_t rgb32[MAX_W * MAX_H];
static uint16_t rgb16[MAX_W * MAX_H];
static bool deep = true;
static unsigned sent, width = 320, height = 240, reinit;

/* what a state of the player case keeps */
static struct { uint32_t dice; unsigned n, id, width, height; } now = { 0x7654321, 0, 0, 320, 240 };
static unsigned loads, back, fast, calls, stops;

static void *find(const char *name)
{
   void *p = dlsym(RTLD_DEFAULT, name);
   if (!p)
   {
      fprintf(stderr, "TEST: %s is not in the program\n", name);
      exit(3);
   }
   return p;
}

static void check(bool ok, const char *what)
{
   if (ok)
      return;
   fprintf(stderr, "TEST: %s\n", what);
   exit(4);
}

static const void *paint(unsigned id)
{
   unsigned x, y;
   for (y = 0; y < height; y++)
      for (x = 0; x < width; x++)
      {
         uint32_t v = (x * 7 + id * 40503u) ^ (y * 13 + id * 977u);
         v = (v * 2654435761u) >> 8;
         if (((x >> 4) + (y >> 4)) & 1)
            v = id * 0x3b9d17u;
         rgb32[y * width + x] = v & 0xffffff;
         rgb16[y * width + x] = (uint16_t)v;
      }
   return deep ? (const void*)rgb32 : rgb16;
}

/* id 0: no picture */
static void send(unsigned id, const char *expect)
{
   size_t pitch = width * (deep ? 4 : 2);
   next(expect, width, height);
   video(id ? paint(id) : NULL, width, height, pitch);
}

static void av_info(struct retro_system_av_info *info)
{
   memset(info, 0, sizeof(*info));
   info->geometry.base_width   = 320;
   info->geometry.base_height  = 240;
   info->geometry.max_width    = reinit ? MAX_W - 8 : MAX_W;
   info->geometry.max_height   = MAX_H;
   info->geometry.aspect_ratio = 4.0f / 3.0f;
   info->timing.fps            = 60.0;
   info->timing.sample_rate    = 48000.0;
}

static void use_filter(const char *name)
{
   char path[512];
   snprintf(path, sizeof(path), "%s/%s.glslp", getenv("RA_TEST_FILTERS"), name);
   check(filter(path), path);
}

static void list_frame(unsigned n)
{
   static uint32_t dice = 0x1234567;
   static unsigned id;
   bool fresh;

   check(wait_for(sent), "a picture was dropped in the list");

   dice  = dice * 1103515245u + 12345u;
   fresh = n == 0 || ((dice >> 16) % 5) < 2;

   /* the size changes with a new picture (n % 100 == 30) and with none (60) */
   if (n % 100 == 30)
   {
      width  = 256 + (n / 100) * 32;
      height = 224;
      fresh  = true;
   }
   else if (n % 100 == 60)
   {
      width  = 320;
      height = 240;
      fresh  = false;
   }

   /* each of these is followed by frames without a picture */
   switch (n)
   {
      case 40:  smooth(true); break;
      case 70:  use_filter("previous"); break;
      case 130 + 5: message("a message over the game"); break;
      case 170: use_filter("older"); break;       /* more textures: all of them are made again */
      case 215: rotate(1); break;
      case 222: rotate(0); break;
      case 250: use_filter("feedback"); break;
      case 290: kept(); sent++; check(wait_for(sent), "the kept picture was not shown"); break;
      case 340: use_filter("previous"); break;
      case 380: smooth(false); break;
      case 420:
      {
         struct retro_system_av_info info;
         reinit = 1;
         av_info(&info);
         check(env(RETRO_ENVIRONMENT_SET_SYSTEM_AV_INFO, &info), "the video did not start again");
         break;
      }
      case 470: use_filter("older"); break;
      case 520: use_filter("feedback"); break;
   }
   if (n == 40 || (n >= 70 && n < 74) || (n >= 170 && n < 178) || n == 215 || n == 222
         || (n >= 250 && n < 254) || (n >= 290 && n < 293) || (n >= 340 && n < 344) || n == 380
         || (n >= 420 && n < 424) || (n >= 470 && n < 478) || (n >= 520 && n < 524))
      fresh = false;

   if (fresh)
      id++;
   send(fresh ? id : 0, fresh ? "new" : "repeat");
   sent++;
}

static void expect(char *s, size_t len, unsigned id)
{
   snprintf(s, len, "id%u-%ux%u", id, width, height);
}

/* A picture reaches the thread while it is busy with another, and is dropped. */
static void drop_round(unsigned n)
{
   unsigned a = n * 10 + 1, b = a + 1, c = a + 2, kind = n % 5;
   char ta[64], tb[64], tc[64];
   int i;

   check(wait_for(sent), "the round did not start clean");
   expect(ta, sizeof(ta), a);
   hold(true);
   send(a, ta);
   sent++;
   for (i = 0; i < 5000 && !is_held(); i++)
      usleep(1000);
   usleep(20000);

   if (kind == 1)        /* the dropped one has another size */
      width = 256, height = 224;
   expect(tb, sizeof(tb), b);
   expect(tc, sizeof(tc), c);
   /* dropped; the label stays the one of the picture held in the swap, already written */
   send(b, tb);
   if (kind == 2)        /* and then one more */
      send(c, tc);
   if (kind == 3)        /* and then a frame without a picture, also dropped */
      send(0, tb);
   hold(false);
   check(wait_for(sent), "the dropped picture was shown");

   if (kind == 4)        /* a new one arrives before the repeat: the dropped one is old */
   {
      send(c, tc);
      sent++;
      check(wait_for(sent), "the new picture was not shown");
   }
   for (i = 0; i < 2; i++)
   {
      send(0, kind == 2 || kind == 4 ? tc : tb);
      sent++;
      check(wait_for(sent), "the repeat was not shown");
   }
   /* the same pictures sent the plain way, for the comparison */
   send(a, kind == 1 ? "-" : ta);
   sent++;
   check(wait_for(sent), "reference");
   send(b, tb);
   sent++;
   check(wait_for(sent), "reference");
   send(c, tc);
   sent++;
   check(wait_for(sent), "reference");
   width  = 320;
   height = 240;
   send(c, "-");
   sent++;
}

static void player_frame(void)
{
   static unsigned last;
   static struct timespec before;
   struct timespec t;
   bool fresh, forward = false;

   check(idle(), "a picture was dropped with the keys");
   /* a tenth of a second since the last call: RetroArch was paused between the two */
   clock_gettime(CLOCK_MONOTONIC, &t);
   if (calls && (t.tv_sec - before.tv_sec) * 1000 + (t.tv_nsec - before.tv_nsec) / 1000000 > 100)
      stops++;
   before = t;
   calls++;
   if (now.n < last)
      back++;
   last = now.n;
   if (env(RETRO_ENVIRONMENT_GET_FASTFORWARDING, &forward) && forward)
      fast++;

   now.dice = now.dice * 1103515245u + 12345u;
   fresh    = now.n == 0 || ((now.dice >> 16) % 5) < 2;
   if (now.n % 90 == 50)
   {
      now.width = now.width == 320 ? 256 : 320;
      fresh     = true;
   }
   /* the state is saved here: the first frames after it is loaded bring no picture */
   if (now.n >= 97 && now.n < 110)
      fresh = false;
   if (fresh)
      now.id++;
   width  = now.width;
   height = now.height;
   send(fresh ? now.id : 0, fresh ? "new" : "repeat");
   now.n++;
}

void retro_run(void)
{
   static unsigned n;
   static const int16_t silence[2 * 800];
   const char *test = getenv("RA_TEST_CASE");
   bool drop        = test && !strcmp(test, "drop");

   poll_input();
   audio(silence, 800);
   if (test && !strcmp(test, "player"))
   {
      if (now.n >= FRAMES)
      {
         check(idle(), "the last picture was not shown");
         fprintf(stderr, "TEST: done, player: loads=%u back=%u fast=%u calls=%u stops=%u\n", loads, back, fast, calls, stops);
         end();
      }
      player_frame();
      return;
   }
   if (n == (drop ? 25 : FRAMES))
   {
      check(wait_for(sent), "the last picture was not shown");
      fprintf(stderr, "TEST: done, %u pictures shown\n", sent);
      end();
   }
   if (!n)
      sent = swaps();
   if (drop)
      drop_round(n);
   else
      list_frame(n);
   n++;
}

bool retro_load_game(const struct retro_game_info *game)
{
   enum retro_pixel_format format;
   deep    = !getenv("RA_TEST_16BIT");
   format  = deep ? RETRO_PIXEL_FORMAT_XRGB8888 : RETRO_PIXEL_FORMAT_RGB565;
   swaps   = find("test_swaps");
   wait_for = find("test_wait");
   is_held = find("test_is_held");
   idle    = find("test_idle");
   filter  = find("test_filter");
   hold    = find("test_hold");
   next    = find("test_next");
   smooth  = find("test_smooth");
   rotate  = find("test_rotate");
   kept    = find("test_kept_picture");
   message = find("test_message");
   end     = find("test_end");
   return env(RETRO_ENVIRONMENT_SET_PIXEL_FORMAT, &format);
}

void retro_set_environment(retro_environment_t cb)
{
   bool yes = true;
   env = cb;
   cb(RETRO_ENVIRONMENT_SET_SUPPORT_NO_GAME, &yes);
}

void retro_get_system_info(struct retro_system_info *info)
{
   memset(info, 0, sizeof(*info));
   info->library_name     = "picture test";
   info->library_version  = "1";
   info->valid_extensions = "";
}

void retro_get_system_av_info(struct retro_system_av_info *info)   { av_info(info); }
void retro_set_video_refresh(retro_video_refresh_t cb)             { video = cb; }
void retro_set_audio_sample(retro_audio_sample_t cb)               { }
void retro_set_audio_sample_batch(retro_audio_sample_batch_t cb)   { audio = cb; }
void retro_set_input_poll(retro_input_poll_t cb)                   { poll_input = cb; }
void retro_set_input_state(retro_input_state_t cb)                 { }
void retro_set_controller_port_device(unsigned port, unsigned dev) { }
void retro_init(void)                                              { }
void retro_deinit(void)                                            { }
void retro_reset(void)                                             { }
void retro_unload_game(void)                                       { }
unsigned retro_api_version(void)                                   { return RETRO_API_VERSION; }
unsigned retro_get_region(void)                                    { return RETRO_REGION_NTSC; }
size_t retro_serialize_size(void)                                  { return sizeof(now); }
bool retro_serialize(void *data, size_t size)                      { memcpy(data, &now, sizeof(now)); return true; }
bool retro_unserialize(const void *data, size_t size)
{
   memcpy(&now, data, sizeof(now));
   loads++;
   return true;
}
void *retro_get_memory_data(unsigned id)                           { return NULL; }
size_t retro_get_memory_size(unsigned id)                          { return 0; }
void retro_cheat_reset(void)                                       { }
void retro_cheat_set(unsigned i, bool on, const char *code)        { }
bool retro_load_game_special(unsigned t, const struct retro_game_info *i, size_t n) { return false; }
