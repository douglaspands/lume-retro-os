"""RetroArch 0023, run on the PC: its functions, taken from the patch, over a display that counts what it gives."""

import re
import shutil
import subprocess
from pathlib import Path

import pytest

PATCH = Path(__file__).resolve().parents[2] / "aports/retroarch/0023-kms-frame-dmabuf.patch"
pytestmark = pytest.mark.skipif(not shutil.which("cc"), reason="no C compiler")

BEFORE = r"""
#include <stdbool.h>
#include <stdint.h>
#include <stdio.h>
#include <stdlib.h>
#include <string.h>
#include <sys/types.h>
typedef void *EGLImageKHR; typedef void *EGLSyncKHR; typedef void *EGLDisplay; typedef void *EGLClientBuffer; typedef int EGLint;
#define EGL_NO_IMAGE_KHR ((EGLImageKHR)0)
#define EGL_NO_SYNC_KHR ((EGLSyncKHR)0)
#define EGL_NO_CONTEXT ((void *)0)
enum { EGL_WIDTH = 1, EGL_HEIGHT, EGL_LINUX_DRM_FOURCC_EXT, EGL_DMA_BUF_PLANE0_FD_EXT, EGL_DMA_BUF_PLANE0_OFFSET_EXT,
       EGL_DMA_BUF_PLANE0_PITCH_EXT, EGL_NONE, EGL_LINUX_DMA_BUF_EXT, EGL_EXTENSIONS, EGL_SYNC_FENCE_KHR, EGL_SYNC_FLUSH_COMMANDS_BIT_KHR,
       GBM_FORMAT_XRGB8888, GBM_FORMAT_RGB565, DRM_CLOEXEC, DRM_IOCTL_MODE_CREATE_DUMB, DRM_IOCTL_MODE_MAP_DUMB, DRM_IOCTL_MODE_DESTROY_DUMB,
       PROT_READ, PROT_WRITE = 32, MAP_SHARED, GFX_CTX_OPENGL_ES_API };
#define MAP_FAILED ((void *)-1)
#define RARCH_SCALE_BASE 256
#define RARCH_LOG(...) printf("LOG " __VA_ARGS__)
#define RARCH_WARN(...) printf("WARN " __VA_ARGS__)
#define RARCH_ERR(...) printf("ERR " __VA_ARGS__)
#define string_is_equal(a, b) (!strcmp(a, b))
struct drm_mode_create_dumb { uint32_t height, width, bpp, flags, handle, pitch; uint64_t size; };
struct drm_mode_map_dumb { uint32_t handle, pad; uint64_t offset; };
struct drm_mode_destroy_dumb { uint32_t handle; };
typedef EGLImageKHR (*PFNEGLCREATEIMAGEKHRPROC)(EGLDisplay, void *, int, EGLClientBuffer, const EGLint *);
typedef int (*PFNEGLDESTROYIMAGEKHRPROC)(EGLDisplay, EGLImageKHR);
typedef EGLSyncKHR (*PFNEGLCREATESYNCKHRPROC)(EGLDisplay, int, const EGLint *);
typedef int (*PFNEGLCLIENTWAITSYNCKHRPROC)(EGLDisplay, EGLSyncKHR, int, uint64_t);
typedef int (*PFNEGLDESTROYSYNCKHRPROC)(EGLDisplay, EGLSyncKHR);
typedef struct { unsigned input_scale; bool rgb32; } video_info_t;
static int g_drm_fd = 3, drm_api = GFX_CTX_OPENGL_ES_API;
static int buffers, maps, images, syncs, fds, asked, no_dumb, no_map, no_image;
static uint64_t bytes, most;
static size_t size_of[64];
static int drmIoctl(int fd, int what, void *arg)
{
   (void)fd;
   if (what == DRM_IOCTL_MODE_CREATE_DUMB) {
      struct drm_mode_create_dumb *c = arg;
      if (++asked == no_dumb) return -1;
      c->handle = asked; c->pitch = c->width * c->bpp / 8; c->size = (uint64_t)c->pitch * c->height;
      size_of[asked] = c->size; bytes += c->size; buffers++;
      if (bytes > most) most = bytes;
   } else if (what == DRM_IOCTL_MODE_DESTROY_DUMB) {
      bytes -= size_of[((struct drm_mode_destroy_dumb *)arg)->handle]; buffers--;
   }
   return 0;
}
static void *fake_mmap(size_t n) { if (asked == no_map) return MAP_FAILED; maps++; return malloc(n); }
#define mmap(a, n, p, f, fd, o) fake_mmap(n)
static int munmap(void *p, size_t n) { (void)n; free(p); maps--; return 0; }
static int drmPrimeHandleToFD(int fd, uint32_t h, int f, int *out) { (void)fd; (void)h; (void)f; *out = 9; fds++; return 0; }
static int close(int fd) { (void)fd; fds--; return 0; }
static EGLImageKHR make_image(EGLDisplay d, void *c, int t, EGLClientBuffer b, const EGLint *a)
{ (void)d; (void)c; (void)t; (void)b; (void)a; if (asked == no_image) return EGL_NO_IMAGE_KHR; images++; return malloc(1); }
static int drop_image(EGLDisplay d, EGLImageKHR i) { (void)d; free(i); images--; return 1; }
static EGLSyncKHR make_sync(EGLDisplay d, int t, const EGLint *a) { (void)d; (void)t; (void)a; syncs++; return malloc(1); }
static int wait_sync(EGLDisplay d, EGLSyncKHR s, int f, uint64_t t) { (void)d; (void)s; (void)f; (void)t; return 0; }
static int drop_sync(EGLDisplay d, EGLSyncKHR s) { (void)d; free(s); syncs--; return 1; }
static const char *eglQueryString(EGLDisplay d, int w) { (void)d; (void)w; return "EGL_EXT_image_dma_buf_import EGL_KHR_fence_sync"; }
static void *egl_get_proc_address(const char *n)
{
   return !strcmp(n, "eglCreateImageKHR") ? (void *)make_image : !strcmp(n, "eglDestroyImageKHR") ? (void *)drop_image
        : !strcmp(n, "eglCreateSyncKHR") ? (void *)make_sync : !strcmp(n, "eglClientWaitSyncKHR") ? (void *)wait_sync : (void *)drop_sync;
}
"""

STATE = """
typedef struct { struct { EGLDisplay dpy; } egl;
"""

AFTER = r"""
/* scale, bytes of a point, buffer refused (dumb, map, image), frames */
int main(int argc, char **argv)
{
   gfx_ctx_drm_data_t drm = { 0 };
   video_info_t video = { (unsigned)atoi(argv[1]), atoi(argv[2]) == 4 };
   static uint8_t frame[2048 * 2048];
   int fresh = 0, none = 0, bad = 0, k;
   unsigned x, y;
   (void)argc;
   no_dumb = atoi(argv[3]); no_map = atoi(argv[4]); no_image = atoi(argv[5]);
   for (k = 0; k < (int)sizeof(frame); k++)
      frame[k] = (uint8_t)(k * 7 + 1);
   for (int round = 0; round < 3; round++) {
      bool on = gfx_ctx_drm_image_buffer_init(&drm, &video);
      printf("ROUND %d: %s, buffers %d, maps %d, images %d, fds %d\n", round, on ? "linear" : "copy", buffers, maps, images, fds);
      for (k = 0; on && k < 40; k++) {
         void *img;
         unsigned w = k < 20 ? 256 : 640, h = k < 20 ? 240 : 480, bpp = video.rgb32 ? 4 : 2;
         if (w > drm.lume_res) { w = 256; h = 200; }
         fresh += gfx_ctx_drm_image_buffer_write(&drm, frame, w, h, w * bpp, video.rgb32, k % 4, &img);
         none += !img;
         struct lume_frame_buf *b = &drm.lume_frames[k % 4];
         for (y = 0; y < drm.lume_res; y += 7)
            for (x = 0; x < b->pitch; x++)
               bad += b->map[y * b->pitch + x] != (y < h && x < w * bpp ? frame[y * w * bpp + x] : 0);
      }
      printf("BUFFERS WHILE IT PLAYS %d\n", buffers);
      lume_frames_free(&drm);
      asked = 0;
      no_dumb = no_map = no_image = 0;         /* the next opening finds memory again */
      unsetenv("LUME_FRAME_DMABUF_REFUSE");
   }
   printf("FRESH %d, WITHOUT IMAGE %d, WRONG BYTES %d, MOST %llu MB\n", fresh, none, bad, (unsigned long long)(most >> 20));
   printf("LEFT %d %d %d %d %d %llu\n", buffers, maps, images, syncs, fds, (unsigned long long)bytes);
   return 0;
}
"""


@pytest.fixture(scope="module")
def tool(tmp_path_factory):
    added = "".join(ln[1:] + "\n" for ln in PATCH.read_text().split("diff --git a/gfx/drivers_context/drm_ctx.c", 1)[1].splitlines()
                    if ln.startswith("+") and not ln.startswith("+++"))
    types = added[added.index("#define LUME_FRAME_BUFFERS"):added.index("#endif")]
    fields = added[added.index("   struct lume_frame_buf lume_frames["):]
    fields = fields[:fields.index("#endif")] if "#endif" in fields[:900] else fields[:fields.index("   bool lume_frames_on;\n") + 24]
    body = added[added.index("static void lume_frame_release("):added.index("   return fresh;\n}\n") + 18]
    folder = tmp_path_factory.mktemp("dmabuf")
    (folder / "t.c").write_text(BEFORE + types + STATE + fields + "} gfx_ctx_drm_data_t;\n" + body + AFTER)
    subprocess.run(["cc", "-O1", "-Wall", "-Werror", "-Wno-unused-function", "-o", str(folder / "t"), str(folder / "t.c")], check=True)
    return folder / "t"


def play(tool, scale=4, point=4, dumb=0, mapped=0, image=0, refuse="", on="1"):
    env = ({"LUME_FRAME_DMABUF": on} if on else {}) | ({"LUME_FRAME_DMABUF_REFUSE": refuse} if refuse else {})
    out = subprocess.run([str(tool), *map(str, (scale, point, dumb, mapped, image))], env=env, capture_output=True, text=True, timeout=60)
    assert out.returncode == 0, out.stderr
    assert "LEFT 0 0 0 0 0 0\n" in out.stdout                    # nothing is kept, whatever happened
    assert "WITHOUT IMAGE 0, WRONG BYTES 0" in out.stdout        # every frame has an image, and the right one
    return out.stdout


@pytest.mark.parametrize("scale,point,most", [(4, 4, 16), (4, 2, 8), (2, 4, 4), (1, 2, 0)])
def test_four_buffers_of_the_largest_picture_and_no_more(tool, scale, point, most):
    out = play(tool, scale, point)
    assert out.count(": linear, buffers 4, maps 4, images 4, fds 0") == 3
    assert out.count("BUFFERS WHILE IT PLAYS 4") == 3            # a new size of the picture asks for nothing
    assert "FRESH 12," in out and f"MOST {most} MB" in out       # bound once each, in each of the three openings


@pytest.mark.parametrize("scale,point", [(8, 2), (8, 4), (16, 4)])
def test_a_very_large_picture_does_not_even_ask(tool, scale, point):
    out = play(tool, scale, point)
    assert out.count(": copy, buffers 0") == 3 and "MOST 0 MB" in out and "LOG" not in out
    assert "WARN [KMS] LUME_FRAME_DMABUF: too large, frames go through glTexSubImage." in out


@pytest.mark.parametrize("how", ["dumb", "mapped", "image"])
@pytest.mark.parametrize("n", [1, 2, 3, 4])
def test_one_refused_gives_all_back_and_the_next_opening_works(tool, how, n):
    out = play(tool, **{how: n})
    assert "ROUND 0: copy, buffers 0, maps 0, images 0, fds 0" in out
    assert "WARN [KMS] LUME_FRAME_DMABUF: frames go through glTexSubImage." in out
    assert out.count(": linear, buffers 4") == 2


@pytest.mark.parametrize("n", ["1", "4"])
def test_the_refusal_of_the_test_takes_the_same_way(tool, n):
    out = play(tool, refuse=n)
    assert "ROUND 0: copy, buffers 0, maps 0, images 0, fds 0" in out
    assert out.count(": linear, buffers 4") == 2


def test_the_refusal_is_only_for_a_number_of_a_buffer(tool):
    assert play(tool, refuse="0").count(": linear, buffers 4") == 3
    # nothing in the image sets it, and it is read only after the linear frames were asked for
    assert not [f for f in PATCH.parents[1].rglob("files/**/*") if f.is_file() and b"LUME_FRAME_DMABUF_REFUSE" in f.read_bytes()]
    text = PATCH.read_text()
    assert text.index('!string_is_equal(want, "1")') < text.index('getenv("LUME_FRAME_DMABUF_REFUSE")')


@pytest.mark.parametrize("refuse", ["", "1"])
def test_without_the_switch_nothing_is_asked(tool, refuse):
    out = play(tool, refuse=refuse, on="")
    assert out.count(": copy, buffers 0") == 3 and "WARN" not in out and "LOG" not in out and "MOST 0 MB" in out
