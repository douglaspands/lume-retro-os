/* Two threads, each with its own GL context, draw at the same time from the same 64 vertex buffers and texture. Each
 * context keeps two pictures open and goes from one to the other, so a buffer is in several unsent jobs of the driver,
 * in a different place in each list. For the simulated GPU of Mesa with ThreadSanitizer, or for the console, where the
 * colours that come back are checked (CHECK=1).
 *
 *   glshare_race [PICTURES] */
#include <EGL/egl.h>
#include <EGL/eglext.h>
#include <GLES2/gl2.h>
#include <pthread.h>
#include <stdio.h>
#include <stdlib.h>
#include <string.h>

#define W 160
#define H 160
#define N 64
struct vertex { float pos[4]; unsigned char colour[4]; };
struct side { EGLContext c; int n, wrong; GLenum error; };

static EGLDisplay d;
static GLuint shared[N], white;
static int pictures, check;

static void colour(int i, unsigned char *rgb) { rgb[0] = i * 7 + 20; rgb[1] = i * 13; rgb[2] = i * 29; }

static void cell(struct vertex *v, int at, const unsigned char *rgb) {
  static const int c[6][2] = { {0, 0}, {1, 0}, {0, 1}, {1, 0}, {1, 1}, {0, 1} };
  for (int i = 0; i < 6; i++) {
    v[i] = (struct vertex) { { (at % 8 + c[i][0]) / 4.0f - 1, (at / 8 + c[i][1]) / 4.0f - 1, 0, 1 }, { rgb[0], rgb[1], rgb[2], 255 } };
  }
}

static GLuint shader(GLenum type, const char *text) {
  GLuint s = glCreateShader(type); GLint ok = 0;
  glShaderSource(s, 1, &text, NULL); glCompileShader(s); glGetShaderiv(s, GL_COMPILE_STATUS, &ok);
  if (!ok) { fprintf(stderr, "shader\n"); exit(2); }
  return s;
}

static void draw(GLuint buffer) {
  glBindBuffer(GL_ARRAY_BUFFER, buffer);
  glVertexAttribPointer(0, 4, GL_FLOAT, 0, sizeof(struct vertex), (void *)0);
  glVertexAttribPointer(1, 4, GL_UNSIGNED_BYTE, 1, sizeof(struct vertex), (void *)16);
  glDrawArrays(GL_TRIANGLES, 0, 6);
}

static void *run(void *arg) {
  struct side *s = arg;
  static const unsigned char wrong[3] = { 255, 0, 255 };
  struct vertex v[6];
  unsigned char *out = malloc(W * H * 4);
  GLuint tex[2], fbo[2], own[N];
  if (!eglBindAPI(EGL_OPENGL_ES_API) || !eglMakeCurrent(d, EGL_NO_SURFACE, EGL_NO_SURFACE, s->c)) { fprintf(stderr, "no context\n"); exit(2); }
  GLuint p = glCreateProgram();
  glAttachShader(p, shader(GL_VERTEX_SHADER, "attribute vec4 a, b; varying vec4 c; void main() { gl_Position = a; c = b; }"));
  glAttachShader(p, shader(GL_FRAGMENT_SHADER, "precision mediump float; varying vec4 c; uniform sampler2D s;"
    "void main() { gl_FragColor = c * texture2D(s, vec2(0.5)); }"));
  glBindAttribLocation(p, 0, "a"); glBindAttribLocation(p, 1, "b"); glLinkProgram(p); glUseProgram(p);
  glEnableVertexAttribArray(0); glEnableVertexAttribArray(1);
  glGenTextures(2, tex); glGenFramebuffers(2, fbo); glGenBuffers(N, own);
  for (int i = 0; i < 2; i++) {
    glBindTexture(GL_TEXTURE_2D, tex[i]);
    glTexParameteri(GL_TEXTURE_2D, GL_TEXTURE_MIN_FILTER, GL_NEAREST);
    glTexImage2D(GL_TEXTURE_2D, 0, GL_RGBA, W, H, 0, GL_RGBA, GL_UNSIGNED_BYTE, NULL);
    glBindFramebuffer(GL_FRAMEBUFFER, fbo[i]);
    glFramebufferTexture2D(GL_FRAMEBUFFER, GL_COLOR_ATTACHMENT0, GL_TEXTURE_2D, tex[i], 0);
  }
  glViewport(0, 0, W, H); glBindTexture(GL_TEXTURE_2D, white);
  for (int f = 0; f < pictures; f++) {
    for (int k = 0; k < 2; k++) { glBindFramebuffer(GL_FRAMEBUFFER, fbo[k]); glClearColor(0, 0, 0, 1); glClear(GL_COLOR_BUFFER_BIT); }
    for (int i = 0; i < N; i += 4) for (int k = 0; k < 2; k++) {
      /* the two pictures take turns every four cells, in another order in each thread and picture */
      glBindFramebuffer(GL_FRAMEBUFFER, fbo[k]);
      for (int j = i; j < i + 4; j++) {
        int at = (j * (s->n ? 11 : 5) + f) % N;
        if (k) at = N - 1 - at;
        if (j % 7 == 3) {   /* a buffer made now, from the list of kept ones: its old place means nothing */
          glBindBuffer(GL_ARRAY_BUFFER, own[at]);
          cell(v, at, wrong);
          glBufferData(GL_ARRAY_BUFFER, sizeof v, v, GL_STREAM_DRAW);
          draw(own[at]);
        }
        draw(shared[at]);
      }
    }
    for (int k = 0; k < 2; k++) {
      glBindFramebuffer(GL_FRAMEBUFFER, fbo[k]);
      if (!check && f % 10 != 9) { glFlush(); continue; }
      glReadPixels(0, 0, W, H, GL_RGBA, GL_UNSIGNED_BYTE, out);
      for (int i = 0; check && i < N; i++) {
        const unsigned char *o = out + ((i / 8 * 20 + 10) * W + i % 8 * 20 + 10) * 4;
        unsigned char rgb[3]; colour(i, rgb);
        for (int j = 0; j < 3; j++) if (abs(o[j] - rgb[j]) > 2) { s->wrong++; break; }
      }
    }
  }
  s->error = glGetError();
  eglMakeCurrent(d, EGL_NO_SURFACE, EGL_NO_SURFACE, EGL_NO_CONTEXT); free(out);
  return NULL;
}

int main(int argc, char **argv) {
  pictures = argc > 1 ? atoi(argv[1]) : 100; check = getenv("CHECK") != NULL;
  PFNEGLGETPLATFORMDISPLAYEXTPROC get = (PFNEGLGETPLATFORMDISPLAYEXTPROC)eglGetProcAddress("eglGetPlatformDisplayEXT");
  const EGLint want[] = { EGL_RENDERABLE_TYPE, EGL_OPENGL_ES2_BIT, EGL_SURFACE_TYPE, 0, EGL_NONE };
  const EGLint version[] = { EGL_CONTEXT_CLIENT_VERSION, 2, EGL_NONE };
  EGLConfig config; EGLint n = 0;
  d = get(EGL_PLATFORM_SURFACELESS_MESA, EGL_DEFAULT_DISPLAY, NULL);
  if (!eglInitialize(d, NULL, NULL) || !eglBindAPI(EGL_OPENGL_ES_API) || !eglChooseConfig(d, want, &config, 1, &n) || !n) return 2;
  struct side s[2] = { { .n = 0 }, { .n = 1 } };
  s[0].c = eglCreateContext(d, config, EGL_NO_CONTEXT, version);
  s[1].c = eglCreateContext(d, config, s[0].c, version);
  if (!s[0].c || !s[1].c || !eglMakeCurrent(d, EGL_NO_SURFACE, EGL_NO_SURFACE, s[0].c)) return 2;
  printf("driver %s, %s\n", glGetString(GL_RENDERER), glGetString(GL_VERSION));
  glGenBuffers(N, shared);
  for (int i = 0; i < N; i++) {
    struct vertex v[6]; unsigned char rgb[3];
    colour(i, rgb); cell(v, i, rgb);
    glBindBuffer(GL_ARRAY_BUFFER, shared[i]); glBufferData(GL_ARRAY_BUFFER, sizeof v, v, GL_STATIC_DRAW);
  }
  const unsigned char one[4] = { 255, 255, 255, 255 };
  glGenTextures(1, &white); glBindTexture(GL_TEXTURE_2D, white);
  glTexParameteri(GL_TEXTURE_2D, GL_TEXTURE_MIN_FILTER, GL_NEAREST);
  glTexImage2D(GL_TEXTURE_2D, 0, GL_RGBA, 1, 1, 0, GL_RGBA, GL_UNSIGNED_BYTE, one);
  glFlush(); eglMakeCurrent(d, EGL_NO_SURFACE, EGL_NO_SURFACE, EGL_NO_CONTEXT);
  pthread_t t[2];
  for (int i = 0; i < 2; i++) pthread_create(t + i, NULL, run, s + i);
  for (int i = 0; i < 2; i++) pthread_join(t[i], NULL);
  printf("pictures %d, wrong cells %d%s, GL error %x\n", pictures * 4, s[0].wrong + s[1].wrong, check ? "" : " (not checked)", s[0].error | s[1].error);
  return s[0].wrong || s[1].wrong || s[0].error || s[1].error;
}
