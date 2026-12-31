/* What an OpenGL ES 2 context of this driver announces, and which of it works when it is asked for: the extensions of
 * EGL and GL, the limits, the formats, and short shaders that use an extension. It draws nothing on the screen.
 * On the PC it runs on the simulated GPU of Mesa (liblima_noop_drm_shim.so): the driver is the real one, but the
 * simulated GPU draws nothing, so there every shader says "nothing drawn"; LIMA_DEBUG=pp shows what its compiler refused.
 *
 *   gl_features > list.txt */
#include <EGL/egl.h>
#include <EGL/eglext.h>
#include <GLES2/gl2.h>
#include <GLES2/gl2ext.h>
#include <stdio.h>
#include <stdlib.h>
#include <string.h>

static void words(const char *kind, const char *text) {
  while (text && *text) {
    size_t n = strcspn(text, " ");
    if (n) printf("%s %.*s\n", kind, (int)n, text);
    text += n; text += strspn(text, " ");
  }
}

static int compiles(GLenum type, const char *text) {
  GLuint s = glCreateShader(type); GLint ok = 0;
  glShaderSource(s, 1, &text, NULL); glCompileShader(s); glGetShaderiv(s, GL_COMPILE_STATUS, &ok);
  if (!ok) { glDeleteShader(s); return 0; }
  return (int)s;
}

/* a program is only translated for the GPU at a draw: link, draw one point, read the error */
static void shader(const char *name, const char *vertex, const char *fragment) {
  int v = compiles(GL_VERTEX_SHADER, vertex), f = compiles(GL_FRAGMENT_SHADER, fragment);
  if (!v || !f) { printf("shader %s: does not compile\n", name); return; }
  GLuint p = glCreateProgram(); GLint ok = 0;
  glAttachShader(p, v); glAttachShader(p, f); glBindAttribLocation(p, 0, "a"); glLinkProgram(p); glGetProgramiv(p, GL_LINK_STATUS, &ok);
  if (!ok) { printf("shader %s: does not link\n", name); return; }
  while (glGetError()) { }
  unsigned char got[4] = { 0 };
  glUseProgram(p); glVertexAttrib4f(0, 0.1f, 0.1f, 0, 1); glViewport(0, 0, 64, 64);
  glClearColor(0, 0, 0, 0); glClear(GL_COLOR_BUFFER_BIT); glDrawArrays(GL_POINTS, 0, 1);
  GLenum e = glGetError();
  glReadPixels(35, 35, 1, 1, GL_RGBA, GL_UNSIGNED_BYTE, got);
  printf("shader %s: %s, %s\n", name, e ? "error at the draw" : "taken", got[3] == 255 ? "drawn" : "nothing drawn");
}

static void texture(const char *name, GLint internal, GLenum format, GLenum type) {
  GLuint t, fbo;
  while (glGetError()) { }
  glGenTextures(1, &t); glBindTexture(GL_TEXTURE_2D, t);
  glTexImage2D(GL_TEXTURE_2D, 0, internal, 64, 64, 0, format, type, NULL);
  GLenum e = glGetError();
  glGenFramebuffers(1, &fbo); glBindFramebuffer(GL_FRAMEBUFFER, fbo);
  glFramebufferTexture2D(GL_FRAMEBUFFER, GL_COLOR_ATTACHMENT0, GL_TEXTURE_2D, t, 0);
  int draw = glCheckFramebufferStatus(GL_FRAMEBUFFER) == GL_FRAMEBUFFER_COMPLETE;
  printf("texture %s: %s, %s\n", name, e ? "refused" : "taken", draw ? "can be drawn to" : "cannot be drawn to");
  glBindFramebuffer(GL_FRAMEBUFFER, 0); glDeleteFramebuffers(1, &fbo); glDeleteTextures(1, &t);
}

int main(void) {
  PFNEGLGETPLATFORMDISPLAYEXTPROC get = (PFNEGLGETPLATFORMDISPLAYEXTPROC)eglGetProcAddress("eglGetPlatformDisplayEXT");
  EGLDisplay d = get ? get(EGL_PLATFORM_SURFACELESS_MESA, EGL_DEFAULT_DISPLAY, NULL) : EGL_NO_DISPLAY;
  EGLConfig config; EGLint n = 0;
  const EGLint want[] = { EGL_RENDERABLE_TYPE, EGL_OPENGL_ES2_BIT, EGL_SURFACE_TYPE, 0, EGL_NONE };
  const EGLint version[] = { EGL_CONTEXT_CLIENT_VERSION, 2, EGL_NONE };
  const EGLint three[] = { EGL_CONTEXT_CLIENT_VERSION, 3, EGL_NONE };
  if (!eglInitialize(d, NULL, NULL) || !eglBindAPI(EGL_OPENGL_ES_API) || !eglChooseConfig(d, want, &config, 1, &n) || !n) {
    fprintf(stderr, "no EGL display: %x\n", eglGetError()); return 2;
  }
  EGLContext c = eglCreateContext(d, config, EGL_NO_CONTEXT, version);
  if (!c || !eglMakeCurrent(d, EGL_NO_SURFACE, EGL_NO_SURFACE, c)) { fprintf(stderr, "no context\n"); return 2; }
  printf("driver %s\nversion %s\nlanguage %s\n", glGetString(GL_RENDERER), glGetString(GL_VERSION),
         glGetString(GL_SHADING_LANGUAGE_VERSION));
  EGLContext es3 = eglCreateContext(d, config, EGL_NO_CONTEXT, three);
  printf("an OpenGL ES 3 context: %s\n", es3 ? "given" : "refused");
  words("egl", eglQueryString(d, EGL_EXTENSIONS));
  words("gl", (const char *)glGetString(GL_EXTENSIONS));

  static const struct { const char *name; GLenum what; } limits[] = {
    { "texture size", GL_MAX_TEXTURE_SIZE }, { "textures in a fragment shader", GL_MAX_TEXTURE_IMAGE_UNITS },
    { "textures in a vertex shader", GL_MAX_VERTEX_TEXTURE_IMAGE_UNITS }, { "vertex attributes", GL_MAX_VERTEX_ATTRIBS },
    { "varyings", GL_MAX_VARYING_VECTORS }, { "vertex uniforms", GL_MAX_VERTEX_UNIFORM_VECTORS },
    { "fragment uniforms", GL_MAX_FRAGMENT_UNIFORM_VECTORS }, { "samples of a renderbuffer", GL_MAX_SAMPLES_EXT },
    { "colour targets", GL_MAX_DRAW_BUFFERS_EXT }, { "program binary formats", GL_NUM_PROGRAM_BINARY_FORMATS_OES },
  };
  for (unsigned i = 0; i < sizeof limits / sizeof *limits; i++) {
    GLint v = -1; while (glGetError()) { }
    glGetIntegerv(limits[i].what, &v);
    if (glGetError()) printf("limit %s: not known\n", limits[i].name); else printf("limit %s: %d\n", limits[i].name, v);
  }

  texture("RGBA 8888", GL_RGBA, GL_RGBA, GL_UNSIGNED_BYTE);
  texture("RGB 565", GL_RGB, GL_RGB, GL_UNSIGNED_SHORT_5_6_5);
  texture("RGBA 5551", GL_RGBA, GL_RGBA, GL_UNSIGNED_SHORT_5_5_5_1);
  texture("RGBA 4444", GL_RGBA, GL_RGBA, GL_UNSIGNED_SHORT_4_4_4_4);
  texture("BGRA 8888", GL_BGRA_EXT, GL_BGRA_EXT, GL_UNSIGNED_BYTE);
  texture("BGRA 1555", GL_BGRA_EXT, GL_BGRA_EXT, GL_UNSIGNED_SHORT_1_5_5_5_REV_EXT);
  texture("one channel (LUMINANCE)", GL_LUMINANCE, GL_LUMINANCE, GL_UNSIGNED_BYTE);
  texture("one channel (RED)", GL_RED_EXT, GL_RED_EXT, GL_UNSIGNED_BYTE);
  texture("half float", GL_RGBA, GL_RGBA, GL_HALF_FLOAT_OES);
  texture("float", GL_RGBA, GL_RGBA, GL_FLOAT);
  texture("depth 16", GL_DEPTH_COMPONENT, GL_DEPTH_COMPONENT, GL_UNSIGNED_SHORT);
  texture("depth 24 with stencil", GL_DEPTH_STENCIL_OES, GL_DEPTH_STENCIL_OES, GL_UNSIGNED_INT_24_8_OES);

  static const char plain[] = "attribute vec4 a; varying vec2 t; void main() { gl_Position = a; gl_PointSize = 1.0; t = a.xy; }";
  GLuint target, fbo;
  glGenTextures(1, &target); glBindTexture(GL_TEXTURE_2D, target);
  glTexParameteri(GL_TEXTURE_2D, GL_TEXTURE_MIN_FILTER, GL_NEAREST);
  glTexImage2D(GL_TEXTURE_2D, 0, GL_RGBA, 64, 64, 0, GL_RGBA, GL_UNSIGNED_BYTE, NULL);
  glGenFramebuffers(1, &fbo); glBindFramebuffer(GL_FRAMEBUFFER, fbo);
  glFramebufferTexture2D(GL_FRAMEBUFFER, GL_COLOR_ATTACHMENT0, GL_TEXTURE_2D, target, 0);
  shader("plain", plain, "precision mediump float; varying vec2 t; void main() { gl_FragColor = t.xyxy; gl_FragColor.a = 1.0; }");
  shader("derivatives", plain, "#extension GL_OES_standard_derivatives : require\nprecision mediump float; varying vec2 t;"
         "void main() { gl_FragColor = vec4(dFdx(t), dFdy(t)); gl_FragColor.a = 1.0; }");
  shader("texture level", plain, "#extension GL_EXT_shader_texture_lod : require\nprecision mediump float; varying vec2 t;"
         "uniform sampler2D s; void main() { gl_FragColor = texture2DLodEXT(s, t, 0.0); gl_FragColor.a = 1.0; }");
  shader("own depth", plain, "#extension GL_EXT_frag_depth : require\nprecision mediump float; varying vec2 t;"
         "void main() { gl_FragColor = t.xyxy; gl_FragDepthEXT = t.x; gl_FragColor.a = 1.0; }");
  shader("point already drawn", plain, "#extension GL_EXT_shader_framebuffer_fetch : require\nprecision mediump float;"
         "varying vec2 t; void main() { gl_FragColor = gl_LastFragData[0] + t.xyxy; gl_FragColor.a = 1.0; }");
  shader("point already drawn (not coherent)", plain, "#extension GL_EXT_shader_framebuffer_fetch_non_coherent : require\n"
         "precision mediump float; varying vec2 t; layout(noncoherent) mediump vec4 gl_LastFragData[1];"
         "void main() { gl_FragColor = gl_LastFragData[0] + t.xyxy; gl_FragColor.a = 1.0; }");
  shader("shadow texture", plain, "#extension GL_EXT_shadow_samplers : require\nprecision mediump float; varying vec2 t;"
         "uniform mediump sampler2DShadow s; void main() { gl_FragColor = vec4(shadow2DEXT(s, vec3(t, 0.5))); gl_FragColor.a = 1.0; }");
  shader("second colour", plain, "#extension GL_EXT_blend_func_extended : require\nprecision mediump float; varying vec2 t;"
         "void main() { gl_FragColor = t.xyxy; gl_SecondaryFragColorEXT = t.yxyx; gl_FragColor.a = 1.0; }");
  shader("texture in a vertex shader", "attribute vec4 a; varying vec2 t; uniform sampler2D s;"
         "void main() { gl_Position = a; gl_PointSize = 1.0; t = texture2DLod(s, a.xy, 0.0).xy; }",
         "precision mediump float; varying vec2 t; void main() { gl_FragColor = t.xyxy; gl_FragColor.a = 1.0; }");
  fflush(stdout);
  return 0;
}
