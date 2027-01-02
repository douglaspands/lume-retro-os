/* Lume: a core that shows one still picture after another, for the dark lines over the picture (lines.py).
 *
 *   RA_TEST_STEPS  the pictures, with a comma between them: <name>:<width>x<height>:<quarter turns>:<aspect>
 *                  A name that starts with "menu" opens the menu for it, and "flip" sends at each frame
 *                  the height of the step or twice that.
 *
 *   RA_TEST_CORE   the name of the core it says to be
 *
 * Each picture stays for 12 frames; the label of the last one is "shot-<name>", and no_screen_ctx.c keeps it.
 */
#define _GNU_SOURCE
#include <dlfcn.h>
#include <stdbool.h>
#include <stdint.h>
#include <stdio.h>
#include <stdlib.h>
#include <string.h>
#include <libretro.h>

#define FRAMES 12
#define MAX 1024

static retro_environment_t env;
static retro_video_refresh_t video;
static retro_input_poll_t poll_input;
static retro_audio_sample_batch_t audio;
static bool (*idle)(void);
static void (*next)(const char*, unsigned, unsigned), (*end)(void), (*menu)(void);
static uint32_t picture[MAX * MAX];
static char name[48];
static unsigned width, height, turns;
static float aspect;

static void *find(const char *symbol)
{
   void *p = dlsym(RTLD_DEFAULT, symbol);
   if (!p)
   {
      fprintf(stderr, "TEST: %s is not in the program\n", symbol);
      exit(3);
   }
   return p;
}

/* a sky, a white box with fine columns, a grey one, and a striped ground */
static void paint(void)
{
   unsigned x, y;
   for (y = 0; y < height; y++)
      for (x = 0; x < width; x++)
      {
         uint32_t c = (80 + 90 * x / width) << 16 | 140 << 8 | (220 - 120 * y / height);
         if (y > height / 2)
            c = ((x + y) / 8) & 1 ? 0x3ca046 : 0x5abe5a;
         else if (y > height / 16 && y < height / 6 && x > width / 16 && x < width / 2)
            c = x < width / 4 && y > height / 12 && y < height / 8 && !(x & 2) ? 0x141414 : 0xffffff;
         else if (y > height / 4 && x > width * 5 / 8 && x < width * 7 / 8)
            c = 0x808080;
         picture[y * width + x] = c;
      }
}

static bool read_step(void)
{
   static const char *at;
   struct retro_game_geometry g;
   if (!at)
      at = getenv("RA_TEST_STEPS");
   if (!*at)
      return false;
   if (sscanf(at, "%47[^:]:%ux%u:%u:%f", name, &width, &height, &turns, &aspect) != 5 || width > MAX || height > MAX / 2)
   {
      fprintf(stderr, "TEST: bad step %s\n", at);
      exit(4);
   }
   at += strcspn(at, ",");
   at += *at == ',';
   memset(&g, 0, sizeof(g));
   g.base_width = width;
   g.base_height = height;
   g.max_width = g.max_height = MAX;
   g.aspect_ratio = aspect;
   env(RETRO_ENVIRONMENT_SET_ROTATION, &turns);
   env(RETRO_ENVIRONMENT_SET_GEOMETRY, &g);
   paint();
   return true;
}

void retro_run(void)
{
   static unsigned n;
   static const int16_t silence[2 * 800];
   char label[64] = "-";
   unsigned lines;

   poll_input();
   audio(silence, 800);
   if (!idle())
      fprintf(stderr, "TEST: a picture was dropped\n");
   if (n % FRAMES == 0 && !read_step())
   {
      fprintf(stderr, "TEST: done\n");
      end();
   }
   if (n % FRAMES == FRAMES - 1)
      snprintf(label, sizeof(label), "shot-%s", name);
   next(label, 0, 0);
   lines = !strncmp(name, "flip", 4) && (n & 1) ? height * 2 : height;
   video(picture, width, lines, width * 4);
   if (n % FRAMES == 2 && !strncmp(name, "menu", 4))
      menu();
   n++;
}

static void av_info(struct retro_system_av_info *info)
{
   memset(info, 0, sizeof(*info));
   info->geometry.base_width  = 320;
   info->geometry.base_height = 240;
   info->geometry.max_width   = info->geometry.max_height = MAX;
   info->geometry.aspect_ratio = 4.0f / 3.0f;
   info->timing.fps           = 60.0;
   info->timing.sample_rate   = 48000.0;
}

bool retro_load_game(const struct retro_game_info *game)
{
   enum retro_pixel_format format = RETRO_PIXEL_FORMAT_XRGB8888;
   idle = find("test_idle");
   next = find("test_next");
   menu = find("test_menu");
   end  = find("test_end");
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
   info->library_name     = getenv("RA_TEST_CORE") ? getenv("RA_TEST_CORE") : "lines test";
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
size_t retro_serialize_size(void)                                  { return 0; }
bool retro_serialize(void *data, size_t size)                      { return false; }
bool retro_unserialize(const void *data, size_t size)              { return false; }
void *retro_get_memory_data(unsigned id)                           { return NULL; }
size_t retro_get_memory_size(unsigned id)                          { return 0; }
void retro_cheat_reset(void)                                       { }
void retro_cheat_set(unsigned i, bool on, const char *code)        { }
bool retro_load_game_special(unsigned t, const struct retro_game_info *i, size_t n) { return false; }
