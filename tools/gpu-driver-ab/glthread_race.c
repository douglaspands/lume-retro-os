/* Draw as the N64 core does (interleaved arrays in the memory of the program, one uniform per draw), plus the other
 * paths of Mesa's threaded GL: indices, buffer updates, textures, arrays over 1 MiB, a read of the picture.
 * Odd pictures are only small draws, five for each cell with the right colour last (a write that reaches the memory
 * after the GPU reads it leaves an old colour); even ones also send small textures, which make the threads meet.
 * Run on the simulated GPU of Mesa (liblima_noop_drm_shim.so) with ThreadSanitizer, or on the console, where the
 * colours that come back are checked too (CHECK=1: the simulated GPU draws nothing).
 *
 *   glthread_race [PICTURES] */
#include <EGL/egl.h>
#include <EGL/eglext.h>
#include <GLES2/gl2.h>
#include <stdio.h>
#include <stdlib.h>
#include <string.h>

#define W 320
#define H 240
struct vertex { float pos[4]; unsigned char colour[4]; float t0[2], t1[2], prim[4]; };

static GLuint shader(GLenum type, const char *text) {
  GLuint s = glCreateShader(type); GLint ok = 0;
  glShaderSource(s, 1, &text, NULL); glCompileShader(s); glGetShaderiv(s, GL_COMPILE_STATUS, &ok);
  if (!ok) { char log[1024]; glGetShaderInfoLog(s, sizeof log, NULL, log); fprintf(stderr, "%s\n", log); exit(2); }
  return s;
}

static void arrays(const struct vertex *v) {
  glVertexAttribPointer(0, 4, GL_FLOAT, 0, sizeof *v, v->pos);
  glVertexAttribPointer(1, 4, GL_UNSIGNED_BYTE, 1, sizeof *v, v->colour);
  glVertexAttribPointer(2, 2, GL_FLOAT, 0, sizeof *v, v->t0);
  glVertexAttribPointer(3, 2, GL_FLOAT, 0, sizeof *v, v->t1);
  glVertexAttribPointer(4, 4, GL_FLOAT, 0, sizeof *v, v->prim);
}

/* two triangles over a cell of a 16 x 12 grid */
static void cell(struct vertex *v, int n, const unsigned char *rgb) {
  static const int c[6][2] = { {0, 0}, {1, 0}, {0, 1}, {1, 0}, {1, 1}, {0, 1} };
  for (int i = 0; i < 6; i++) {
    memset(v + i, 0, sizeof *v);
    v[i].pos[0] = (n % 16 + c[i][0]) / 8.0f - 1; v[i].pos[1] = (n / 16 + c[i][1]) / 6.0f - 1; v[i].pos[3] = 1;
    memcpy(v[i].colour, rgb, 3); v[i].colour[3] = 255;
    for (int k = 0; k < 4; k++) v[i].prim[k] = 1;
  }
}

int main(int argc, char **argv) {
  int pictures = argc > 1 ? atoi(argv[1]) : 200, check = getenv("CHECK") != NULL, wrong = 0;
  PFNEGLGETPLATFORMDISPLAYEXTPROC get = (PFNEGLGETPLATFORMDISPLAYEXTPROC)eglGetProcAddress("eglGetPlatformDisplayEXT");
  EGLDisplay d = get(EGL_PLATFORM_SURFACELESS_MESA, EGL_DEFAULT_DISPLAY, NULL);
  EGLConfig config; EGLint n = 0;
  const EGLint want[] = { EGL_RENDERABLE_TYPE, EGL_OPENGL_ES2_BIT, EGL_SURFACE_TYPE, 0, EGL_NONE };
  const EGLint version[] = { EGL_CONTEXT_CLIENT_VERSION, 2, EGL_NONE };
  if (!eglInitialize(d, NULL, NULL) || !eglBindAPI(EGL_OPENGL_ES_API) || !eglChooseConfig(d, want, &config, 1, &n) || !n) {
    fprintf(stderr, "no EGL display: %x\n", eglGetError()); return 2;
  }
  EGLContext c = eglCreateContext(d, config, EGL_NO_CONTEXT, version);
  if (!c || !eglMakeCurrent(d, EGL_NO_SURFACE, EGL_NO_SURFACE, c)) { fprintf(stderr, "no context\n"); return 2; }
  printf("driver %s, %s\n", glGetString(GL_RENDERER), glGetString(GL_VERSION));

  GLuint p = glCreateProgram();
  glAttachShader(p, shader(GL_VERTEX_SHADER, "attribute vec4 a, b, e; attribute vec2 c, d; varying vec4 col; varying vec2 t;"
    "void main() { gl_Position = a; col = b * e; t = c + d; }"));
  glAttachShader(p, shader(GL_FRAGMENT_SHADER, "precision mediump float; varying vec4 col; varying vec2 t; uniform vec4 u;"
    "uniform sampler2D s; void main() { gl_FragColor = col * u * texture2D(s, t); }"));
  glBindAttribLocation(p, 0, "a"); glBindAttribLocation(p, 1, "b"); glBindAttribLocation(p, 2, "c");
  glBindAttribLocation(p, 3, "d"); glBindAttribLocation(p, 4, "e");
  glLinkProgram(p); glUseProgram(p);
  GLint u = glGetUniformLocation(p, "u");
  for (int i = 0; i < 5; i++) glEnableVertexAttribArray(i);

  GLuint tex[3], fbo, vbo;
  static unsigned char white[64 * 64 * 4], out[W * H * 4];
  memset(white, 255, sizeof white);
  glGenTextures(3, tex);
  for (int i = 0; i < 3; i++) {
    glBindTexture(GL_TEXTURE_2D, tex[i]);
    glTexParameteri(GL_TEXTURE_2D, GL_TEXTURE_MIN_FILTER, GL_NEAREST);
    glTexImage2D(GL_TEXTURE_2D, 0, GL_RGBA, i == 2 ? 8 : i ? 64 : W, i == 2 ? 8 : i ? 64 : H, 0, GL_RGBA, GL_UNSIGNED_BYTE, i ? white : NULL);
  }
  glGenFramebuffers(1, &fbo); glBindFramebuffer(GL_FRAMEBUFFER, fbo);
  glFramebufferTexture2D(GL_FRAMEBUFFER, GL_COLOR_ATTACHMENT0, GL_TEXTURE_2D, tex[0], 0);
  if (glCheckFramebufferStatus(GL_FRAMEBUFFER) != GL_FRAMEBUFFER_COMPLETE) { fprintf(stderr, "no picture\n"); return 2; }
  glViewport(0, 0, W, H);

  const int many = 1536 * 1024 / (int)sizeof(struct vertex) / 6 * 6;   /* over the 1 MiB of an upload buffer */
  struct vertex v[6], *big = malloc(many * sizeof *big);
  const unsigned short index[6] = { 5, 4, 3, 2, 1, 0 };
  glGenBuffers(1, &vbo); glBindBuffer(GL_ARRAY_BUFFER, vbo);
  glBufferData(GL_ARRAY_BUFFER, 16 * sizeof v, NULL, GL_DYNAMIC_DRAW);
  glBindBuffer(GL_ARRAY_BUFFER, 0);

  for (int f = 0; f < pictures; f++) {
    unsigned char rgb[192][3];
    glBindFramebuffer(GL_FRAMEBUFFER, fbo); glBindTexture(GL_TEXTURE_2D, tex[1]);
    glClearColor(0, 0, 0, 1); glClear(GL_COLOR_BUFFER_BIT);
    if (f % 8 == 0) glTexSubImage2D(GL_TEXTURE_2D, 0, f % 32, 0, 32, 32, GL_RGBA, GL_UNSIGNED_BYTE, white);
    for (int i = 0; i < 192; i++) {
      rgb[i][0] = (i * 7 + f) & 255; rgb[i][1] = (i * 13 + f * 3) & 255; rgb[i][2] = (i * 29 + f * 5) & 255;
      glUniform4f(u, 1, 1, 1, 1 - i / 1000.0f);
      if (i == 100 && f % 16 == 0) {   /* a big array: the last six vertices are the ones to see */
        for (int k = 0; k < many; k += 6) cell(big + k, i, rgb[i]);
        arrays(big); glDrawArrays(GL_TRIANGLES, 0, many); continue;
      }
      if (f % 2) for (int k = 1; k < 5; k++) {
        const unsigned char old[3] = { rgb[i][0] ^ 128, rgb[i][1] ^ 128, rgb[i][2] ^ 128 };
        cell(v, i, old); arrays(v); glDrawArrays(GL_TRIANGLES, 0, 6);
      }
      if (f % 2 == 0 && i % 16 == 3) { /* the colour comes from a small texture sent now */
        static const unsigned char one[3] = { 255, 255, 255 };
        unsigned char small[8 * 8 * 4];
        for (int k = 0; k < 64; k++) { memcpy(small + k * 4, rgb[i], 3); small[k * 4 + 3] = 255; }
        glBindTexture(GL_TEXTURE_2D, tex[2]);
        glTexSubImage2D(GL_TEXTURE_2D, 0, 0, 0, 8, 8, GL_RGBA, GL_UNSIGNED_BYTE, small);
        cell(v, i, one); arrays(v); glDrawArrays(GL_TRIANGLES, 0, 6);
        glBindTexture(GL_TEXTURE_2D, tex[1]); continue;
      }
      cell(v, i, rgb[i]);
      if (i % 24 == 5) {               /* a buffer object, updated in place */
        int at = i / 24 * (int)sizeof v;
        glBindBuffer(GL_ARRAY_BUFFER, vbo); glBufferSubData(GL_ARRAY_BUFFER, at, sizeof v, v);
        arrays((const struct vertex *)(size_t)at); glDrawArrays(GL_TRIANGLES, 0, 6);
        glBindBuffer(GL_ARRAY_BUFFER, 0); continue;
      }
      arrays(v);
      if (i % 24 == 11) glDrawElements(GL_TRIANGLES, 6, GL_UNSIGNED_SHORT, index);
      else glDrawArrays(GL_TRIANGLES, 0, 6);
      memset(v, 0x7f, sizeof v);       /* the memory is the program's again: a late read shows */
    }
    glFlush();
    if (check || f % 10 == 9) glReadPixels(0, 0, W, H, GL_RGBA, GL_UNSIGNED_BYTE, out);
    for (int i = 0; check && i < 192; i++) {
      const unsigned char *o = out + ((i / 16 * 20 + 10) * W + i % 16 * 20 + 10) * 4;
      for (int k = 0; k < 3; k++) if (abs(o[k] - rgb[i][k]) > 2) { wrong++; break; }
    }
  }
  GLenum e = glGetError();
  eglMakeCurrent(d, EGL_NO_SURFACE, EGL_NO_SURFACE, EGL_NO_CONTEXT); eglDestroyContext(d, c); eglTerminate(d);
  printf("pictures %d, wrong cells %d%s, GL error %x\n", pictures, wrong, check ? "" : " (not checked)", e);
  free(big);
  return wrong || e;
}
