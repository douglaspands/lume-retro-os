/* picture-smoothing 1.2: draws pictures through shader presets the way RetroArch's GLES 2.0 driver
 * does (gfx/drivers/gl2.c, 1.22.2), on Mesa's software renderer without a display.
 *
 *   cc -O2 -o render render.c -lEGL -lm && ./render <script>
 *
 * The script is written by sharp_test.py, one command a line:
 *   picture <raw> <w> <h> <texture size> <8888|565>   the core's frame, in a square texture
 *   panel <w> <h> <x> <y> <vw> <vh> <rotation>        panel, viewport and quarter turns
 *   lut <uniform> <raw> <w> <h> <linear>              a repeating texture of the preset
 *   pass <file> <linear> <scale>                      scale 0: draws on the panel
 *   render <raw>                                      runs the passes, writes the panel (RGBA)
 *
 * The part of the texture outside the picture is magenta, so a bleed at the border shows.
 */
#define GL_GLEXT_PROTOTYPES
#include <EGL/egl.h>
#include <EGL/eglext.h>
#include <GL/gl.h>
#include <GL/glext.h>
#include <math.h>
#include <stdint.h>
#include <stdio.h>
#include <stdlib.h>
#include <string.h>

#define MAX_PASSES 4
#define DEFINES "#define PARAMETER_UNIFORM\n#define _HAS_ORIGINALASPECT_UNIFORMS\n#define _HAS_FRAMETIME_UNIFORMS\n"

/* The image has no libGLESv2: every function comes from EGL. */
#define FUNCTIONS \
   F(ActiveTexture) F(AttachShader) F(BindFramebuffer) F(BindTexture) F(CheckFramebufferStatus) \
   F(Clear) F(ClearColor) F(CompileShader) F(CreateProgram) F(CreateShader) F(DeleteFramebuffers) \
   F(DeleteProgram) F(DeleteTextures) F(DrawArrays) F(EnableVertexAttribArray) \
   F(FramebufferTexture2D) F(GenFramebuffers) F(GenTextures) F(GetAttribLocation) F(GetError) \
   F(GetProgramInfoLog) F(GetProgramiv) F(GetShaderInfoLog) F(GetShaderiv) F(GetString) \
   F(GetUniformLocation) F(LinkProgram) F(ReadPixels) F(ShaderSource) F(TexImage2D) \
   F(TexParameteri) F(Uniform1i) F(Uniform2f) F(UniformMatrix4fv) F(UseProgram) \
   F(VertexAttribPointer) F(Viewport)
#define F(name) __typeof__(gl##name) *name;
static struct { FUNCTIONS } gl;
#undef F

struct pass { GLuint program; int linear, scale; };

static void die(const char *what, const char *detail)
{
   fprintf(stderr, "render: %s: %s\n", what, detail);
   exit(1);
}

static void *load(const char *path, long *size)
{
   FILE *f = fopen(path, "rb");
   char *data;
   if (!f)
      die("cannot open", path);
   fseek(f, 0, SEEK_END);
   *size = ftell(f);
   rewind(f);
   data = calloc(1, *size + 1);
   if (fread(data, 1, *size, f) != (size_t)*size)
      die("cannot read", path);
   fclose(f);
   return data;
}

static GLuint compile(GLenum type, const char *stage, const char *source)
{
   const char *parts[3] = { stage, DEFINES, source };
   char log[4096];
   GLint ok;
   GLuint shader = gl.CreateShader(type);
   gl.ShaderSource(shader, 3, parts, NULL);
   gl.CompileShader(shader);
   gl.GetShaderiv(shader, GL_COMPILE_STATUS, &ok);
   gl.GetShaderInfoLog(shader, sizeof(log), NULL, log);
   if (!ok)
      die("compile", log);
   return shader;
}

static GLuint build(const char *path)
{
   long size;
   char log[4096];
   GLint ok;
   char *source = load(path, &size);
   GLuint program = gl.CreateProgram();
   gl.AttachShader(program, compile(GL_VERTEX_SHADER, "#define VERTEX\n", source));
   gl.AttachShader(program, compile(GL_FRAGMENT_SHADER, "#define FRAGMENT\n", source));
   gl.LinkProgram(program);
   gl.GetProgramiv(program, GL_LINK_STATUS, &ok);
   gl.GetProgramInfoLog(program, sizeof(log), NULL, log);
   if (!ok)
      die("link", log);
   free(source);
   return program;
}

static void set_filter(GLuint texture, int linear, GLenum wrap)
{
   gl.BindTexture(GL_TEXTURE_2D, texture);
   gl.TexParameteri(GL_TEXTURE_2D, GL_TEXTURE_MIN_FILTER, linear ? GL_LINEAR : GL_NEAREST);
   gl.TexParameteri(GL_TEXTURE_2D, GL_TEXTURE_MAG_FILTER, linear ? GL_LINEAR : GL_NEAREST);
   gl.TexParameteri(GL_TEXTURE_2D, GL_TEXTURE_WRAP_S, wrap);
   gl.TexParameteri(GL_TEXTURE_2D, GL_TEXTURE_WRAP_T, wrap);
}

static GLuint target(int w, int h, GLuint *texture)
{
   GLuint fbo;
   gl.GenTextures(1, texture);
   gl.BindTexture(GL_TEXTURE_2D, *texture);
   gl.TexImage2D(GL_TEXTURE_2D, 0, GL_RGBA, w, h, 0, GL_RGBA, GL_UNSIGNED_BYTE, NULL);
   gl.GenFramebuffers(1, &fbo);
   gl.BindFramebuffer(GL_FRAMEBUFFER, fbo);
   gl.FramebufferTexture2D(GL_FRAMEBUFFER, GL_COLOR_ATTACHMENT0, GL_TEXTURE_2D, *texture, 0);
   if (gl.CheckFramebufferStatus(GL_FRAMEBUFFER) != GL_FRAMEBUFFER_COMPLETE)
      die("framebuffer", "incomplete");
   return fbo;
}

/* gl2_set_projection: ortho(0,1,0,1,-1,1), then the rotation */
static void projection(float *m, int quarters)
{
   float radians = M_PI * (90 * quarters) / 180.0f, c = cosf(radians), s = sinf(radians);
   memset(m, 0, 16 * sizeof(float));
   m[0] = 2 * c;  m[1] = 2 * s;
   m[4] = -2 * s; m[5] = 2 * c;
   m[10] = -1;
   m[12] = -c + s; m[13] = -s - c;
   m[15] = 1;
}

static void draw(GLuint program, int w, int h, int tex_w, int tex_h, int out_w, int out_h, int quarters,
                 int flipped)
{
   static const float up[8] = { 0, 0, 1, 0, 0, 1, 1, 1 }, down[8] = { 0, 1, 1, 1, 0, 0, 1, 0 };
   float x = (float)w / tex_w, y = (float)h / tex_h, mvp[16];
   float coords[8] = { 0, 0, x, 0, 0, y, x, y };
   GLint vertex = gl.GetAttribLocation(program, "VertexCoord"), coord = gl.GetAttribLocation(program, "TexCoord");
   projection(mvp, quarters);
   gl.UniformMatrix4fv(gl.GetUniformLocation(program, "MVPMatrix"), 1, GL_FALSE, mvp);
   gl.Uniform2f(gl.GetUniformLocation(program, "InputSize"), w, h);
   gl.Uniform2f(gl.GetUniformLocation(program, "TextureSize"), tex_w, tex_h);
   gl.Uniform2f(gl.GetUniformLocation(program, "OutputSize"), out_w, out_h);
   gl.Uniform1i(gl.GetUniformLocation(program, "Texture"), 0);
   gl.EnableVertexAttribArray(vertex);
   gl.EnableVertexAttribArray(coord);
   gl.VertexAttribPointer(vertex, 2, GL_FLOAT, GL_FALSE, 0, flipped ? down : up);
   gl.VertexAttribPointer(coord, 2, GL_FLOAT, GL_FALSE, 0, coords);
   gl.DrawArrays(GL_TRIANGLE_STRIP, 0, 4);
}

static int next_pow2(int v)
{
   int p = 1;
   while (p < v)
      p *= 2;
   return p;
}

static void start(void)
{
   static const EGLint attribs[] = { EGL_CONTEXT_CLIENT_VERSION, 2, EGL_NONE };
   EGLDisplay display = eglGetPlatformDisplay(EGL_PLATFORM_SURFACELESS_MESA, EGL_DEFAULT_DISPLAY, NULL);
   EGLContext context;
   if (!eglInitialize(display, NULL, NULL) || !eglBindAPI(EGL_OPENGL_ES_API))
      die("EGL", "no surfaceless display");
   context = eglCreateContext(display, EGL_NO_CONFIG_KHR, EGL_NO_CONTEXT, attribs);
   if (!context || !eglMakeCurrent(display, EGL_NO_SURFACE, EGL_NO_SURFACE, context))
      die("EGL", "no context");
#define F(name) gl.name = (__typeof__(gl.name))eglGetProcAddress("gl" #name);
   FUNCTIONS
#undef F
   printf("renderer: %s, %s\n", gl.GetString(GL_RENDERER), gl.GetString(GL_VERSION));
}

static GLuint upload_picture(const char *path, int w, int h, int side, int depth)
{
   static const uint8_t outside[4] = { 255, 0, 255, 255 };
   long size;
   uint8_t *px = load(path, &size), *all = malloc(side * side * 4);
   uint16_t *small = malloc(side * side * 2);
   GLuint texture;
   if (size != 4L * w * h)
      die("picture size", path);
   for (int i = 0; i < side * side; i++)
   {
      int x = i % side, y = i / side;
      const uint8_t *p = x < w && y < h ? px + 4 * (y * w + x) : outside;
      memcpy(all + 4 * i, p, 4);
      small[i] = (p[0] >> 3) << 11 | (p[1] >> 2) << 5 | p[2] >> 3;
   }
   gl.GenTextures(1, &texture);
   gl.BindTexture(GL_TEXTURE_2D, texture);
   if (depth == 565)
      gl.TexImage2D(GL_TEXTURE_2D, 0, GL_RGB, side, side, 0, GL_RGB, GL_UNSIGNED_SHORT_5_6_5, small);
   else
      gl.TexImage2D(GL_TEXTURE_2D, 0, GL_RGBA, side, side, 0, GL_RGBA, GL_UNSIGNED_BYTE, all);
   free(px);
   free(all);
   free(small);
   return texture;
}

static void save_panel(const char *path, int w, int h)
{
   uint8_t *px = malloc(w * h * 4);
   FILE *out = fopen(path, "wb");
   if (!out)
      die("cannot write", path);
   gl.ReadPixels(0, 0, w, h, GL_RGBA, GL_UNSIGNED_BYTE, px);
   if (gl.GetError() != GL_NO_ERROR)
      die("OpenGL error", path);
   for (int y = h - 1; y >= 0; y--)
      fwrite(px + 4 * y * w, 4, w, out);
   fclose(out);
   free(px);
}

int main(int argc, char **argv)
{
   char line[2048], a[512], b[512], lut_name[512] = "";
   struct pass passes[MAX_PASSES];
   int count = 0, w = 0, h = 0, side = 0, pw = 0, ph = 0, vx = 0, vy = 0, vw = 0, vh = 0, quarters = 0;
   GLuint picture = 0, lut = 0;
   FILE *script = argc == 2 ? fopen(argv[1], "r") : NULL;
   if (!script)
      die("usage", "render <script>");
   start();
   while (fgets(line, sizeof(line), script))
   {
      int n1, n2, n3;
      long size;
      if (sscanf(line, "picture %511s %d %d %d %d", a, &w, &h, &side, &n1) == 5)
      {
         gl.DeleteTextures(1, &picture);
         gl.DeleteTextures(1, &lut);
         picture = upload_picture(a, w, h, side, n1);
         while (count)
            gl.DeleteProgram(passes[--count].program);
         lut = 0;
         lut_name[0] = 0;
      }
      else if (sscanf(line, "panel %d %d %d %d %d %d %d", &pw, &ph, &vx, &vy, &vw, &vh, &quarters) == 7)
         continue;
      else if (sscanf(line, "lut %511s %511s %d %d %d", lut_name, b, &n1, &n2, &n3) == 5)
      {
         void *px = load(b, &size);
         if (size != 4L * n1 * n2)
            die("lut size", b);
         gl.GenTextures(1, &lut);
         set_filter(lut, n3, GL_REPEAT);
         gl.TexImage2D(GL_TEXTURE_2D, 0, GL_RGBA, n1, n2, 0, GL_RGBA, GL_UNSIGNED_BYTE, px);
         free(px);
      }
      else if (sscanf(line, "pass %511s %d %d", a, &n1, &n2) == 3 && count < MAX_PASSES)
      {
         passes[count].program = build(a);
         passes[count].linear = n1;
         passes[count++].scale = n2;
      }
      else if (sscanf(line, "render %511s", a) == 1)
      {
         GLuint source = picture, textures[MAX_PASSES], buffers[MAX_PASSES];
         int iw = w, ih = h, tw = side, th = side;
         for (int i = 0; i < count; i++)
         {
            int scale = passes[i].scale, ow = iw * scale, oh = ih * scale;
            /* the buffer is sized for the core's largest picture: the whole texture */
            int bw = scale ? next_pow2(tw * scale) : pw, bh = scale ? next_pow2(th * scale) : ph;
            buffers[i] = target(bw, bh, &textures[i]);
            gl.UseProgram(passes[i].program);
            if (lut_name[0])
            {
               gl.ActiveTexture(GL_TEXTURE1);
               gl.BindTexture(GL_TEXTURE_2D, lut);
               gl.Uniform1i(gl.GetUniformLocation(passes[i].program, lut_name), 1);
               gl.ActiveTexture(GL_TEXTURE0);
            }
            set_filter(source, passes[i].linear, GL_CLAMP_TO_EDGE);
            gl.ClearColor(0, 0, 0, 0);
            gl.Clear(GL_COLOR_BUFFER_BIT);
            if (scale)
            {
               gl.Viewport(0, 0, ow, oh);
               draw(passes[i].program, iw, ih, tw, th, ow, oh, 0, 0);
            }
            else
            {
               gl.Viewport(vx, vy, vw, vh);
               draw(passes[i].program, iw, ih, tw, th, vw, vh, quarters, 1);
            }
            source = textures[i];
            iw = ow;
            ih = oh;
            tw = bw;
            th = bh;
         }
         save_panel(a, pw, ph);
         gl.DeleteFramebuffers(count, buffers);
         gl.DeleteTextures(count, textures);
      }
      else
         die("script line", line);
   }
   return 0;
}
