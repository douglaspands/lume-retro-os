/* Lume: a context driver without a screen, for the PC test of the pictures RetroArch shows.
 *
 * Built in place of gfx/drivers_context/drm_ctx.c: the same "kms" name, a pbuffer of Mesa's
 * software driver instead of the display. Each swap writes one line to RA_TEST_LOG:
 *
 *   <swap> <checksum of the 640x480 picture> uploads=<core pictures sent to the GPU> expect=<label>
 *       made=<textures made since the last line>
 *
 * With RA_TEST_SHOTS=<folder>, a picture with the label "shot-<name>" is kept there as <name>.ppm.
 *
 * The test core (picture_core.c) finds the test_* functions below in the program.
 */
#include <pthread.h>
#include <stdbool.h>
#include <stdint.h>
#include <stdio.h>
#include <stdlib.h>
#include <string.h>
#include <unistd.h>

#ifdef HAVE_CONFIG_H
#include "../../config.h"
#endif

#include <GLES2/gl2.h>

#include "../../command.h"
#include "../../configuration.h"
#include "../../runloop.h"
#include "../../verbosity.h"
#include "../common/egl_common.h"
#include "../common/gl_common.h"
#include "../video_driver.h"
#include "../video_shader_parse.h"

#define WIDTH 640
#define HEIGHT 480
#ifndef EGL_PLATFORM_SURFACELESS_MESA
#define EGL_PLATFORM_SURFACELESS_MESA 0x31DD
#endif

static egl_ctx_data_t egl;
static pthread_mutex_t lock = PTHREAD_MUTEX_INITIALIZER;
static pthread_cond_t cond  = PTHREAD_COND_INITIALIZER;
static unsigned swaps, uploads, made, core_width, core_height;
static bool held, inside;
static char label[64] = "-";
static FILE *out;

/* The program's own symbol comes before the library's: count the pictures of the core. The
 * font and the clearing of a texture have other sizes. */
void glTexSubImage2D(GLenum target, GLint level, GLint x, GLint y, GLsizei w, GLsizei h,
      GLenum format, GLenum type, const void *pixels)
{
   static void (*real)(GLenum, GLint, GLint, GLint, GLsizei, GLsizei, GLenum, GLenum, const void*);
   if (!real)
      real = (void*)eglGetProcAddress("glTexSubImage2D");
   pthread_mutex_lock(&lock);
   if ((unsigned)w == core_width && (unsigned)h == core_height)
      uploads++;
   pthread_mutex_unlock(&lock);
   real(target, level, x, y, w, h, format, type, pixels);
}

void glTexImage2D(GLenum target, GLint level, GLint internal, GLsizei w, GLsizei h, GLint border,
      GLenum format, GLenum type, const void *pixels)
{
   static void (*real)(GLenum, GLint, GLint, GLsizei, GLsizei, GLint, GLenum, GLenum, const void*);
   if (!real)
      real = (void*)eglGetProcAddress("glTexImage2D");
   pthread_mutex_lock(&lock);
   made++;
   pthread_mutex_unlock(&lock);
   real(target, level, internal, w, h, border, format, type, pixels);
}

/* ---- for the test core ---- */

unsigned test_swaps(void)
{
   unsigned n;
   pthread_mutex_lock(&lock);
   n = swaps;
   pthread_mutex_unlock(&lock);
   return n;
}

/* Waits until the video thread has shown `n` pictures in all; false after 5 s. */
bool test_wait(unsigned n)
{
   unsigned i;
   for (i = 0; i < 5000 && test_swaps() < n; i++)
      usleep(1000);
   usleep(2000); /* from the swap to the thread being free */
   return test_swaps() == n;
}

/* Waits until every frame RetroArch gave to the driver is shown, its own ones of a pause too. */
bool test_idle(void)
{
   static uint64_t first_frame;
   static unsigned first_swap, i;
   static bool begun;
   video_driver_state_t *video_st = video_state_get_ptr();

   if (!begun)
   {
      usleep(100000);
      first_frame = video_st->frame_count;
      first_swap  = test_swaps();
      begun       = true;
   }
   for (i = 0; i < 5000 && test_swaps() - first_swap < video_st->frame_count - first_frame; i++)
      usleep(1000);
   usleep(2000);
   return test_swaps() - first_swap == video_st->frame_count - first_frame;
}

/* The next swap stops half way, with the video thread busy, until it is let go. */
void test_hold(bool on)
{
   pthread_mutex_lock(&lock);
   held = on;
   pthread_cond_broadcast(&cond);
   pthread_mutex_unlock(&lock);
}

bool test_is_held(void)
{
   bool ret;
   pthread_mutex_lock(&lock);
   ret = inside;
   pthread_mutex_unlock(&lock);
   return ret;
}

void test_next(const char *text, unsigned width, unsigned height)
{
   pthread_mutex_lock(&lock);
   snprintf(label, sizeof(label), "%s", text);
   core_width  = width;
   core_height = height;
   pthread_mutex_unlock(&lock);
}

bool test_filter(const char *path)
{
   return video_shader_apply_shader(config_get_ptr(), RARCH_SHADER_GLSL, path, false);
}

void test_smooth(bool on)      { video_driver_set_filtering(1, on, false); }
void test_rotate(unsigned r)   { video_driver_set_rotation(r); }
void test_menu(void)           { command_event(CMD_EVENT_MENU_TOGGLE, NULL); }
void test_kept_picture(void)   { video_driver_cached_frame(); }

void test_message(const char *text)
{
   runloop_msg_queue_push(text, strlen(text), 1, 20, true, NULL,
         MESSAGE_QUEUE_ICON_DEFAULT, MESSAGE_QUEUE_CATEGORY_INFO);
}

void test_end(void)
{
   fclose(out);
   _exit(0);
}

/* ---- the context driver ---- */

static void *ctx_init(void *video_driver)
{
   static const EGLint attribs[] = {
      EGL_SURFACE_TYPE, EGL_PBUFFER_BIT, EGL_RED_SIZE, 8, EGL_GREEN_SIZE, 8, EGL_BLUE_SIZE, 8,
      EGL_RENDERABLE_TYPE, EGL_OPENGL_ES2_BIT, EGL_NONE };
   static const EGLint ctx[]     = { EGL_CONTEXT_CLIENT_VERSION, 2, EGL_NONE };
   static const EGLint size[]    = { EGL_WIDTH, WIDTH, EGL_HEIGHT, HEIGHT, EGL_NONE };
   EGLint major, minor, n;

   if (!out)
      out = fopen(getenv("RA_TEST_LOG"), "w");
   memset(&egl, 0, sizeof(egl));
   if (     !out
         || !egl_init_context(&egl, EGL_PLATFORM_SURFACELESS_MESA, (void*)EGL_DEFAULT_DISPLAY,
               &major, &minor, &n, attribs, NULL)
         || !egl_create_context(&egl, ctx))
      return NULL;
   egl.surf = eglCreatePbufferSurface(egl.dpy, egl.config, size);
   if (egl.surf == EGL_NO_SURFACE || !eglMakeCurrent(egl.dpy, egl.surf, egl.surf, egl.ctx))
      return NULL;
   fprintf(out, "# %s\n", (const char*)glGetString(GL_RENDERER));
   return &egl;
}

static void ctx_destroy(void *data)                   { egl_destroy(&egl); if (out) fflush(out); }
static enum gfx_ctx_api ctx_api(void *data)           { return GFX_CTX_OPENGL_ES_API; }
static bool ctx_bind_api(void *v, enum gfx_ctx_api api, unsigned major, unsigned minor)
{
   return api == GFX_CTX_OPENGL_ES_API && egl_bind_api(EGL_OPENGL_ES_API);
}
static void ctx_interval(void *data, int interval)    { }
static bool ctx_mode(void *d, unsigned w, unsigned h, bool full) { return true; }
static void ctx_size(void *data, unsigned *w, unsigned *h) { *w = WIDTH; *h = HEIGHT; }
static float ctx_rate(void *data)                     { return 60.0f; }
static void ctx_window(void *data, bool *quit, bool *resize, unsigned *w, unsigned *h)
{
   *quit = *resize = false;
}
static bool ctx_focus(void *data)                     { return true; }
static bool ctx_saver(void *data, bool enable)        { return false; }
static void ctx_input(void *d, const char *n, input_driver_t **input, void **input_data)
{
   *input      = NULL;
   *input_data = NULL;
}
static uint32_t ctx_get_flags(void *data)
{
   uint32_t flags = 0;
   BIT32_SET(flags, GFX_CTX_FLAGS_SHADERS_GLSL);
   return flags;
}
static void ctx_set_flags(void *data, uint32_t flags) { }
static void ctx_hw_render(void *data, bool enable)    { }

static void keep(const uint8_t *pixels)
{
   char path[512];
   int x, y;
   FILE *f;
   snprintf(path, sizeof(path), "%s/%s.ppm", getenv("RA_TEST_SHOTS"), label + 5);
   if (!(f = fopen(path, "wb")))
      return;
   fprintf(f, "P6 %d %d 255\n", WIDTH, HEIGHT);
   for (y = HEIGHT - 1; y >= 0; y--)
      for (x = 0; x < WIDTH; x++)
         fwrite(pixels + (y * WIDTH + x) * 4, 1, 3, f);
   fclose(f);
}

static void ctx_swap(void *data)
{
   static uint8_t pixels[WIDTH * HEIGHT * 4];
   uint64_t sum = 1469598103934665603ULL;
   size_t i;

   glReadPixels(0, 0, WIDTH, HEIGHT, GL_RGBA, GL_UNSIGNED_BYTE, pixels);
   for (i = 0; i < sizeof(pixels); i++)
      sum = (sum ^ pixels[i]) * 1099511628211ULL;
   eglSwapBuffers(egl.dpy, egl.surf);

   pthread_mutex_lock(&lock);
   fprintf(out, "%u %016llx uploads=%u expect=%s made=%u\n", swaps, (unsigned long long)sum, uploads, label, made);
   if (getenv("RA_TEST_SHOTS") && !strncmp(label, "shot-", 5))
      keep(pixels);
   uploads = made = 0;
   inside  = true;
   while (held)
      pthread_cond_wait(&cond, &lock);
   inside  = false;
   swaps++;
   pthread_mutex_unlock(&lock);
}

const gfx_ctx_driver_t gfx_ctx_drm = {
   .init = ctx_init, .destroy = ctx_destroy, .get_api = ctx_api, .bind_api = ctx_bind_api,
   .swap_interval = ctx_interval, .set_video_mode = ctx_mode, .get_video_size = ctx_size,
   .get_refresh_rate = ctx_rate, .check_window = ctx_window, .has_focus = ctx_focus,
   .suppress_screensaver = ctx_saver, .swap_buffers = ctx_swap, .input_driver = ctx_input,
   .get_proc_address = egl_get_proc_address, .ident = "kms", .get_flags = ctx_get_flags,
   .set_flags = ctx_set_flags, .bind_hw_render = ctx_hw_render,
};
