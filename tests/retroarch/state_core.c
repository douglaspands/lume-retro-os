/* Lume: a core for a netplay match (netplay.py): a state of RA_TEST_STATE_KB, all of it changed by
 * the buttons of the two players over time. A button lost or taken at another frame leaves another
 * state for good, which the checks of the netplay see. */
#include <stdbool.h>
#include <stdint.h>
#include <stdlib.h>
#include <string.h>
#include <libretro.h>

static retro_video_refresh_t video;
static retro_input_poll_t poll_input;
static retro_input_state_t buttons;
static retro_audio_sample_batch_t audio;
static uint32_t *state;      /* [0] frame, [1] hash of all the buttons so far, then the memory */
static size_t words;
static uint32_t screen[64 * 64];

void retro_run(void)
{
   static const int16_t silence[2 * 800];
   uint32_t pads = 0, h;
   size_t i, at;
   unsigned port, id;

   poll_input();
   for (port = 0; port < 2; port++)
      for (id = 0; id < 16; id++)
         if (buttons(port, RETRO_DEVICE_JOYPAD, 0, id))
            pads |= 1u << (port * 16 + id);
   h  = (state[1] ^ pads) * 2654435761u + state[0];
   h ^= h >> 15;
   at = 2 + (size_t)state[0] * 4096 % (words - 2);
   for (i = 0; i < 4096; i++)
   {
      state[at] = (state[at] ^ h) * 1103515245u + 12345u;
      if (++at == words)
         at = 2;
   }
   state[0]++;
   state[1] = h;
   screen[0] = h;
   video(screen, 64, 64, 64 * 4);
   audio(silence, 800);
}

void retro_init(void)
{
   const char *kb = getenv("RA_TEST_STATE_KB");
   words = (kb ? strtoul(kb, NULL, 10) : 4352) * 256;
   state = calloc(words, 4);
}

void retro_set_environment(retro_environment_t cb)
{
   bool yes = true;
   enum retro_pixel_format format = RETRO_PIXEL_FORMAT_XRGB8888;
   cb(RETRO_ENVIRONMENT_SET_SUPPORT_NO_GAME, &yes);
   cb(RETRO_ENVIRONMENT_SET_PIXEL_FORMAT, &format);
}

void retro_get_system_info(struct retro_system_info *info)
{
   memset(info, 0, sizeof(*info));
   info->library_name     = "state test";
   info->library_version  = "1";
   info->valid_extensions = "";
}

void retro_get_system_av_info(struct retro_system_av_info *info)
{
   memset(info, 0, sizeof(*info));
   info->geometry.base_width  = info->geometry.max_width  = 64;
   info->geometry.base_height = info->geometry.max_height = 64;
   info->timing.fps           = 60.0;
   info->timing.sample_rate   = 48000.0;
}

size_t retro_serialize_size(void)                                  { return words * 4; }
bool retro_serialize(void *data, size_t size)                      { memcpy(data, state, words * 4); return true; }
bool retro_unserialize(const void *data, size_t size)              { memcpy(state, data, words * 4); return true; }
void retro_reset(void)                                             { memset(state, 0, words * 4); }
void retro_deinit(void)                                            { free(state); }
bool retro_load_game(const struct retro_game_info *game)           { return true; }
void retro_unload_game(void)                                       { }
void retro_set_video_refresh(retro_video_refresh_t cb)             { video = cb; }
void retro_set_audio_sample(retro_audio_sample_t cb)               { }
void retro_set_audio_sample_batch(retro_audio_sample_batch_t cb)   { audio = cb; }
void retro_set_input_poll(retro_input_poll_t cb)                   { poll_input = cb; }
void retro_set_input_state(retro_input_state_t cb)                 { buttons = cb; }
void retro_set_controller_port_device(unsigned port, unsigned dev) { }
unsigned retro_api_version(void)                                   { return RETRO_API_VERSION; }
unsigned retro_get_region(void)                                    { return RETRO_REGION_NTSC; }
void *retro_get_memory_data(unsigned id)                           { return NULL; }
size_t retro_get_memory_size(unsigned id)                          { return 0; }
void retro_cheat_reset(void)                                       { }
void retro_cheat_set(unsigned i, bool on, const char *code)        { }
bool retro_load_game_special(unsigned t, const struct retro_game_info *i, size_t n) { return false; }
